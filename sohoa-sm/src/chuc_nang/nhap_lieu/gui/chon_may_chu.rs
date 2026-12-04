//! Khung chọn máy chủ của màn Nhaplieu.com: bản online, máy chủ nội bộ (nhập IP hoặc chọn máy tự dò được trong LAN),
//! hoặc máy này làm máy chủ (tải / cài gói, bật / tắt, xem tài khoản quản trị ban đầu). Khung web ẩn trong lúc mở.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui::{self, Color32};

use super::{danh_thuc, ManNhapLieu, MD_CHU, MD_CHU_PHU};
use crate::chuc_nang::nhap_lieu::core::do_tim::{self, MayChuTimThay};
use crate::chuc_nang::nhap_lieu::core::may_chu::{self, CaiDat};
use crate::chuc_nang::nhap_lieu::core::may_chu_noi_bo::ip_lan;
use crate::chuc_nang::nhap_lieu::core::quan_ly::TrangThai;
use crate::giao_dien::widget::nut;

const XANH: Color32 = Color32::from_rgb(0x1e, 0x7e, 0x34);
const DO: Color32 = Color32::from_rgb(0xc9, 0x19, 0x0b);
/// Thời gian chờ trả lời khi dò máy chủ.
const CHO_DO: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CheDo {
    Online,
    NoiBo,
    MayNay,
}

/// Khung chọn máy chủ đang mở.
pub(crate) struct SuaMayChu {
    pub(super) che_do: CheDo,
    pub(super) dia_chi: String,
    /// Lỗi địa chỉ hoặc kết quả kiểm tra kết nối (Ok = thông báo thành công).
    pub(super) kq: Option<Result<String, String>>,
    /// Đang kiểm tra kết nối ở luồng nền.
    dang_kiem: Option<Receiver<Result<(), String>>>,
    /// Đang dò máy chủ trong LAN.
    dang_do: Option<Receiver<Vec<MayChuTimThay>>>,
    /// Kết quả lần dò gần nhất (None = chưa dò).
    tim_thay: Option<Vec<MayChuTimThay>>,
}

impl SuaMayChu {
    pub(super) fn tu(cd: &CaiDat) -> Self {
        let che_do = if cd.lam_may_chu {
            CheDo::MayNay
        } else if cd.la_noi_bo() {
            CheDo::NoiBo
        } else {
            CheDo::Online
        };
        let dia_chi = if cd.la_noi_bo() { cd.nhan() } else { String::new() };
        Self { che_do, dia_chi, kq: None, dang_kiem: None, dang_do: None, tim_thay: None }
    }

    fn bat_dau_do(&mut self, ctx: &egui::Context) {
        if self.dang_do.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(do_tim::do_tim(CHO_DO));
            ctx.request_repaint();
        });
        self.dang_do = Some(rx);
    }

    /// Nhận kết quả các việc nền (kiểm tra kết nối, dò máy chủ).
    fn nhan_ket_qua(&mut self, ctx: &egui::Context) {
        if let Some(kq) = self.dang_kiem.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.dang_kiem = None;
            self.kq = Some(kq.map(|()| "Kết nối được máy chủ.".to_string()));
        }
        if let Some(ds) = self.dang_do.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.dang_do = None;
            // Chưa gõ địa chỉ mà tìm thấy đúng một máy chủ → điền sẵn
            if self.dia_chi.trim().is_empty() && ds.len() == 1 {
                self.dia_chi = ds[0].dia_chi();
            }
            self.tim_thay = Some(ds);
        }
        if self.dang_kiem.is_some() || self.dang_do.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

impl ManNhapLieu {
    /// Khung chọn máy chủ (thay chỗ khung web trong lúc mở).
    pub(super) fn ve_chon_may_chu(&mut self, ui: &mut egui::Ui, vung: egui::Rect) {
        let ctx = ui.ctx().clone();
        let Some(s) = &mut self.sua else { return };
        s.nhan_ket_qua(&ctx);
        let mut bam_luu = false;
        let mut bam_huy = false;
        let o = egui::Rect::from_center_size(vung.center(), egui::vec2(vung.width().min(640.0), vung.height().min(560.0)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                ui.label(egui::RichText::new("Máy chủ Nhaplieu.com").strong().size(16.0).color(MD_CHU));
                ui.add_space(8.0);
                let s = self.sua.as_mut().expect("đang mở khung chọn");
                ui.radio_value(&mut s.che_do, CheDo::Online, "Bản online (v2.nhaplieu.com)");
                if ui.radio_value(&mut s.che_do, CheDo::NoiBo, "Máy chủ nội bộ trong mạng LAN").clicked() && s.tim_thay.is_none() {
                    s.bat_dau_do(&ctx);
                }
                if s.che_do == CheDo::NoiBo {
                    ve_noi_bo(ui, s, &ctx);
                }
                let duoc_lam_may_chu = cfg!(windows);
                ui.add_enabled_ui(duoc_lam_may_chu, |ui| {
                    ui.radio_value(&mut s.che_do, CheDo::MayNay, "Máy này làm máy chủ (cài Nhập liệu trên máy này)")
                        .on_disabled_hover_text("Gói máy chủ hiện chỉ có cho Windows");
                });
                let may_nay = s.che_do == CheDo::MayNay;
                if may_nay {
                    ui.add_space(4.0);
                    ui.indent("may_nay", |ui| self.ve_may_nay(ui));
                }
                let s = self.sua.as_mut().expect("đang mở khung chọn");
                ui.add_space(6.0);
                match &s.kq {
                    Some(Ok(t)) => {
                        ui.label(egui::RichText::new(t).color(XANH));
                    }
                    Some(Err(e)) => {
                        ui.label(egui::RichText::new(e).color(DO));
                    }
                    None => {}
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    bam_luu = ui.add(nut("Lưu và mở").min_size(egui::vec2(130.0, 28.0))).clicked();
                    bam_huy = ui.add(nut("Huỷ").min_size(egui::vec2(100.0, 28.0))).clicked();
                });
            });
        });
        if bam_huy {
            self.sua = None;
        } else if bam_luu {
            let Some(s) = &mut self.sua else { return };
            match s.che_do {
                CheDo::Online => self.dung_may_chu(CaiDat::default(), &ctx),
                CheDo::NoiBo => match may_chu::chuan_hoa(&s.dia_chi) {
                    Ok(goc) => self.dung_may_chu(CaiDat { may_chu: goc, lam_may_chu: false }, &ctx),
                    Err(e) => s.kq = Some(Err(e)),
                },
                CheDo::MayNay => {
                    let cd = CaiDat { may_chu: self.cd.may_chu.clone(), lam_may_chu: true };
                    self.dung_may_chu(cd, &ctx);
                }
            }
        }
    }

    /// Máy này làm máy chủ nhưng máy chủ chưa chạy: bảng trạng thái thay chỗ khung web.
    pub(super) fn ve_bang_may_nay(&mut self, ui: &mut egui::Ui, vung: egui::Rect) {
        let o = egui::Rect::from_center_size(vung.center(), egui::vec2(vung.width().min(640.0), vung.height().min(480.0)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.label(egui::RichText::new("Máy chủ Nhập liệu trên máy này").strong().size(16.0).color(MD_CHU));
            ui.add_space(8.0);
            self.ve_may_nay(ui);
            ui.add_space(12.0);
            if ui.add(nut("Chọn máy chủ khác")).clicked() {
                self.mo_chon_may_chu();
            }
        });
    }

    /// Phần "máy này làm máy chủ": trạng thái, cài gói, bật / tắt, địa chỉ cho máy khác, tài khoản quản trị.
    fn ve_may_nay(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(p) = self.chon_zip.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.chon_zip = None;
            if let Some(p) = p {
                self.ql.cai_tu_file(p, danh_thuc(&ctx));
            }
        }
        let cd = self.cd_may.get_or_insert_with(|| self.ql.cau_hinh()).clone();
        let tt = self.ql.trang_thai();
        let ban = tt.dang_ban() || self.chon_zip.is_some();

        // Trạng thái
        let (chu, mau) = match &tt {
            TrangThai::ChuaCai => ("Chưa cài gói máy chủ.".to_string(), MD_CHU_PHU),
            TrangThai::DangTai { da, tong } => (format!("Đang tải gói… {}", tien_do_byte(*da, *tong)), MD_CHU),
            TrangThai::DangGiaiNen { da, tong } => (format!("Đang cài… {da}/{tong} file"), MD_CHU),
            TrangThai::DaCai { phien_ban } => (format!("Đã cài bản {phien_ban} — máy chủ đang tắt."), MD_CHU_PHU),
            TrangThai::DangKhoiDong { phien_ban } => (format!("Đang bật máy chủ (bản {phien_ban})… lần đầu có thể mất vài chục giây."), MD_CHU),
            TrangThai::DangDung => ("Đang tắt máy chủ…".to_string(), MD_CHU),
            TrangThai::DangChay { phien_ban, cong } => (format!("Đang chạy (bản {phien_ban}, cổng {cong})."), XANH),
            TrangThai::Loi { loi, .. } => (format!("Lỗi: {loi}"), DO),
        };
        ui.label(egui::RichText::new(chu).color(mau));
        match &tt {
            TrangThai::DangTai { da, tong: Some(t) } if *t > 0 => {
                ui.add(egui::ProgressBar::new(*da as f32 / *t as f32).desired_width(360.0));
            }
            TrangThai::DangGiaiNen { da, tong } if *tong > 0 => {
                ui.add(egui::ProgressBar::new(*da as f32 / *tong as f32).desired_width(360.0));
            }
            _ => {}
        }
        if ban {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        ui.add_space(6.0);

        // Bật / tắt
        ui.horizontal(|ui| {
            if let Some(_cong) = tt.dang_chay() {
                if ui.add_enabled(!ban, nut("Tắt máy chủ")).clicked() {
                    self.ql.dung(danh_thuc(&ctx));
                }
            } else if ui.add_enabled(!ban && tt.da_cai(), nut("Bật máy chủ")).clicked() {
                self.ql.bat_dau(danh_thuc(&ctx));
            }
            if ui.add_enabled(!ban, nut(if tt.da_cai() { "Cập nhật từ file .zip…" } else { "Cài từ file .zip…" })).clicked() {
                self.chon_zip = Some(chon_file_zip(&ctx));
            }
            if ui.add(nut("Mở thư mục máy chủ")).on_hover_text("Chương trình, dữ liệu, file Sheet và nhật ký").clicked() {
                let _ = std::fs::create_dir_all(&self.ql.thu_muc().0);
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&self.ql.thu_muc().0);
            }
        });

        // Tải gói qua mạng
        ui.horizontal(|ui| {
            let nhan = ui.label("Địa chỉ tải gói");
            let mut nguon = cd.nguon().to_string();
            let o = ui
                .add(egui::TextEdit::singleline(&mut nguon).hint_text("https://…/nhaplieu-may-chu-win-x64.zip").desired_width(300.0))
                .labelled_by(nhan.id)
                .on_hover_text("Mặc định: bản phát hành nhaplieu-may-chu trên GitHub dema4. Xoá trắng để về mặc định.");
            if o.changed() {
                if let Some(c) = &mut self.cd_may {
                    c.dat_nguon(&nguon);
                    c.ghi(self.ql.thu_muc());
                }
            }
            let co_nguon = nguon.trim().starts_with("http");
            if ui.add_enabled(!ban && co_nguon, nut(if tt.da_cai() { "Tải bản mới" } else { "Tải và cài đặt" })).clicked() {
                self.ql.tai_va_cai(nguon.trim().to_string(), danh_thuc(&ctx));
            }
        });

        // Cách vào cho máy khác + tài khoản quản trị
        if let Some(cong) = tt.dang_chay() {
            ui.add_space(6.0);
            let ip = ip_lan().unwrap_or_else(|| "<IP máy này>".into());
            ui.label(format!("Máy khác trong mạng: mở http://{ip}:{cong} bằng trình duyệt, hoặc trong dema4 chọn Máy chủ nội bộ → máy này sẽ hiện trong danh sách dò."));
            ui.label(
                egui::RichText::new("Lần đầu bật, Windows có thể hỏi cho phép Node.js qua tường lửa — chọn Cho phép (mạng riêng) để máy khác vào được.")
                    .color(MD_CHU_PHU),
            );
        }
        if tt.da_cai() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(format!("Tài khoản quản trị ban đầu: {} / {}", cd.admin_ten, cd.admin_mat_khau));
                if ui.add(nut("Sao chép mật khẩu")).clicked() {
                    ui.ctx().copy_text(cd.admin_mat_khau.clone());
                }
            });
            ui.label(egui::RichText::new("Đăng nhập rồi đổi mật khẩu; tạo tài khoản cho người nhập liệu trong phần Quản lý người dùng.").color(MD_CHU_PHU));
        }
    }
}

/// Phần "máy chủ nội bộ": ô địa chỉ, kiểm tra kết nối, danh sách máy chủ dò được.
fn ve_noi_bo(ui: &mut egui::Ui, s: &mut SuaMayChu, ctx: &egui::Context) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        let nhan = ui.label("Địa chỉ");
        let o_nhap = ui.add(egui::TextEdit::singleline(&mut s.dia_chi).hint_text("192.168.1.10:3000").desired_width(220.0)).labelled_by(nhan.id);
        if o_nhap.changed() {
            s.kq = None;
        }
        let kiem = ui.add_enabled(s.dang_kiem.is_none(), nut(if s.dang_kiem.is_some() { "Đang kiểm tra…" } else { "Kiểm tra kết nối" }));
        if kiem.clicked() {
            match may_chu::chuan_hoa(&s.dia_chi) {
                Ok(goc) => {
                    let (tx, rx) = mpsc::channel();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(may_chu::kiem_tra(&goc));
                        ctx.request_repaint();
                    });
                    s.dang_kiem = Some(rx);
                    s.kq = None;
                }
                Err(e) => s.kq = Some(Err(e)),
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        let dang_do = s.dang_do.is_some();
        if ui.add_enabled(!dang_do, nut(if dang_do { "Đang dò…" } else { "Dò máy chủ" })).on_hover_text("Tìm máy chủ Nhập liệu đang chạy trong cùng mạng").clicked() {
            s.bat_dau_do(ctx);
        }
        match &s.tim_thay {
            Some(ds) if ds.is_empty() && !dang_do => {
                ui.label(egui::RichText::new("Không thấy máy chủ nào — nhập IP:cổng của máy chủ.").color(MD_CHU_PHU));
            }
            _ => {}
        }
    });
    if let Some(ds) = s.tim_thay.clone() {
        for m in ds {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                let chu = format!("{} — {}", if m.ten.is_empty() { "Máy chủ" } else { &m.ten }, m.dia_chi());
                if ui.selectable_label(s.dia_chi == m.dia_chi(), chu).clicked() {
                    s.dia_chi = m.dia_chi();
                    s.kq = None;
                }
            });
        }
    }
}

fn tien_do_byte(da: u64, tong: Option<u64>) -> String {
    let mb = |b: u64| b as f64 / 1_048_576.0;
    match tong {
        Some(t) if t > 0 => format!("{:.0}/{:.0} MB", mb(da), mb(t)),
        _ => format!("{:.0} MB", mb(da)),
    }
}

/// Hộp chọn gói .zip ở luồng riêng (Windows) để cửa sổ app không đứng hình.
fn chon_file_zip(ctx: &egui::Context) -> Receiver<Option<std::path::PathBuf>> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let mo = move || {
        let p = rfd::FileDialog::new().set_title("Chọn gói máy chủ Nhập liệu").add_filter("Gói máy chủ", &["zip"]).pick_file();
        let _ = tx.send(p);
        ctx.request_repaint();
    };
    if cfg!(windows) {
        std::thread::spawn(mo);
    } else {
        mo();
    }
    rx
}

