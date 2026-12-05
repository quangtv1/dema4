//! Khung chọn máy chủ của màn Nhaplieu.com: bản online, máy chủ nội bộ (nhập IP hoặc chọn máy tự dò được trong LAN),
//! hoặc máy này làm máy chủ (cài / cập nhật bằng Docker, bật / tắt, xem tài khoản quản trị ban đầu). Khung web ẩn
//! trong lúc mở.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui::{self, Color32};

use super::{danh_thuc, ManNhapLieu, MD_CHU, MD_CHU_PHU};
use crate::chuc_nang::nhap_lieu::core::do_tim::{self, MayChuTimThay};
use crate::chuc_nang::nhap_lieu::core::may_chu::{self, CaiDat};
use crate::chuc_nang::nhap_lieu::core::may_chu_noi_bo::{
    self as mc, ip_lan, CauHinhMayChu, ThuMuc, BUCKET, CONG_DO, NHANH_MAC_DINH, REPO_MAC_DINH, TRANG_TAI_DOCKER, VOLUME_MONGO, VOLUME_RUSTFS,
};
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

    /// Phần "máy này làm máy chủ" (Docker): trạng thái, cài đặt / cập nhật, bật / tắt, địa chỉ cho máy khác, tài
    /// khoản quản trị, nguồn mã nguồn.
    fn ve_may_nay(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.kiem_tra_lan_dau(&ctx);
        let cd = self.cd_may.get_or_insert_with(|| self.ql.cau_hinh()).clone();
        let tt = self.ql.trang_thai();
        let ban = tt.dang_ban();

        // Trạng thái
        let (chu, mau) = match &tt {
            TrangThai::DangKiemTra => ("Đang kiểm tra máy chủ…".to_string(), MD_CHU),
            TrangThai::ChuaCai => (
                "Chưa cài máy chủ. Bấm \"Cài đặt\": dema4 tải mã nguồn từ GitHub rồi Docker Desktop dựng và chạy máy chủ.".to_string(),
                MD_CHU_PHU,
            ),
            TrangThai::KhongCoDocker => ("Máy này chưa có Docker Desktop. Máy chủ Nhập liệu chạy bằng Docker.".to_string(), DO),
            TrangThai::DockerChuaChay { .. } => ("Docker Desktop chưa chạy.".to_string(), DO),
            TrangThai::DangMoDocker => ("Đang mở Docker Desktop… (có thể mất 1–2 phút)".to_string(), MD_CHU),
            TrangThai::DangTai { da, tong } => (format!("Đang tải mã nguồn… {}", tien_do_byte(*da, *tong)), MD_CHU),
            TrangThai::DangBat { phien_ban, .. } => (format!("Đang bật máy chủ (bản {phien_ban})…"), MD_CHU),
            TrangThai::DangDung => ("Đang tắt máy chủ…".to_string(), MD_CHU),
            TrangThai::DangChuyen { .. } => ("Đang chuyển thư mục máy chủ…".to_string(), MD_CHU),
            TrangThai::DaCai { phien_ban } => (format!("Đã cài bản {phien_ban}. Máy chủ đang tắt."), MD_CHU_PHU),
            TrangThai::ChuaSanSang { phien_ban, ly_do } => (format!("Máy chủ (bản {phien_ban}) đang khởi động hoặc gặp lỗi: {ly_do}"), MD_CHU),
            TrangThai::DangChay { phien_ban, cong } => (format!("Đang chạy (bản {phien_ban}, cổng {cong}). Tắt dema4 thì máy chủ vẫn chạy."), XANH),
            TrangThai::Loi { loi, .. } => (format!("Lỗi: {loi}"), DO),
        };
        ui.horizontal(|ui| {
            if ban {
                ui.spinner();
            }
            ui.label(egui::RichText::new(chu).color(mau));
        });
        match &tt {
            TrangThai::DangTai { da, tong: Some(t) } if *t > 0 => {
                ui.add(egui::ProgressBar::new(*da as f32 / *t as f32).desired_width(360.0));
            }
            TrangThai::DangBat { dong, .. } | TrangThai::DangChuyen { dong } => {
                ui.label(egui::RichText::new(dong).monospace().size(11.0).color(MD_CHU_PHU));
            }
            _ => {}
        }
        if ban {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Docker Desktop chưa có / chưa chạy
        match &tt {
            TrangThai::KhongCoDocker => {
                ui.label(
                    egui::RichText::new(
                        "Cài Docker Desktop (cần quyền quản trị, bật WSL 2; có thể phải khởi động lại máy), mở nó lên một lần rồi bấm \"Kiểm tra lại\".",
                    )
                    .color(MD_CHU_PHU),
                );
                ui.horizontal(|ui| {
                    if ui.add(nut("Tải Docker Desktop")).on_hover_text(TRANG_TAI_DOCKER).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(TRANG_TAI_DOCKER));
                    }
                    if ui.add(nut("Kiểm tra lại")).clicked() {
                        self.ql.kiem_tra(danh_thuc(&ctx));
                    }
                });
            }
            TrangThai::DockerChuaChay { .. } => {
                ui.horizontal(|ui| {
                    if ui.add(nut("Mở Docker Desktop")).clicked() {
                        self.ql.mo_docker(danh_thuc(&ctx));
                    }
                    if ui.add(nut("Kiểm tra lại")).clicked() {
                        self.ql.kiem_tra(danh_thuc(&ctx));
                    }
                });
            }
            _ => {}
        }
        ui.add_space(6.0);

        // Bật / tắt, cài đặt / cập nhật
        ui.horizontal(|ui| {
            if tt.container_dang_chay() {
                if ui.add_enabled(!ban, nut("Tắt máy chủ")).on_hover_text("Dừng các container; dữ liệu giữ nguyên").clicked() {
                    self.ql.dung(danh_thuc(&ctx));
                }
            } else if ui.add_enabled(!ban && tt.da_cai(), nut("Bật máy chủ")).clicked() {
                self.ql.bat_dau(danh_thuc(&ctx));
            }
            let (nhan, goi_y) = if tt.da_cai() {
                ("Cập nhật", "Tải mã nguồn mới nhất từ GitHub, dựng lại và chạy. Dữ liệu giữ nguyên.")
            } else {
                ("Cài đặt", "Tải mã nguồn từ GitHub, Docker dựng và chạy máy chủ (lần đầu 10–20 phút, tải vài GB).")
            };
            if ui.add_enabled(!ban, nut(nhan)).on_hover_text(goi_y).clicked() {
                self.ql.cai_dat(danh_thuc(&ctx));
            }
            if ui.add(nut("Xem nhật ký")).on_hover_text("Nhật ký các container (backend, AI, MongoDB, RustFS) và các lần cài / bật / tắt").clicked() {
                self.ql.xem_nhat_ky(danh_thuc(&ctx));
            }
            if ui.add(nut("Mở thư mục máy chủ")).on_hover_text("Mã nguồn, file upload, Sheet, cấu hình và nhật ký").clicked() {
                let _ = std::fs::create_dir_all(&self.ql.thu_muc().0);
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&self.ql.thu_muc().0);
            }
        });
        // Terminal: gõ lệnh docker compose của máy chủ (đã đặt sẵn khoá, thư mục)
        ui.horizontal(|ui| {
            let goi_y = "Mở PowerShell ở thư mục mã nguồn máy chủ. Lệnh nl = docker compose của máy chủ: nl ps, nl logs -f rustfs, nl restart backend…";
            if ui.add_enabled(tt.da_cai(), nut("Mở terminal")).on_hover_text(goi_y).clicked() {
                let _ = self.ql.mo_terminal(false);
            }
            let goi_y = "Mở PowerShell chạy nl logs -f: log mọi dịch vụ, cập nhật liên tục (Ctrl+C để dừng)";
            if ui.add_enabled(tt.da_cai(), nut("Xem log trực tiếp")).on_hover_text(goi_y).clicked() {
                let _ = self.ql.mo_terminal(true);
            }
        });

        // Thư mục lưu trữ (chọn được; đổi thì chuyển toàn bộ dữ liệu sang)
        let td = self.ql.thu_muc();
        ui.horizontal(|ui| {
            ui.label("Thư mục lưu trữ:");
            ui.label(egui::RichText::new(td.0.display().to_string()).monospace().size(11.0));
            let goi_y = "File upload, Sheet, mã nguồn, cấu hình và nhật ký nằm ở đây. \
                         Đổi thì dema4 tắt máy chủ, chuyển toàn bộ sang thư mục mới rồi bật lại. \
                         Cơ sở dữ liệu MongoDB và kho file RustFS vẫn nằm trong Docker (volume).";
            if ui.add_enabled(!ban, nut("Đổi thư mục…")).on_hover_text(goi_y).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục lưu dữ liệu máy chủ Nhập liệu").pick_folder() {
                    self.ql.doi_thu_muc(p, danh_thuc(&ctx));
                }
            }
        });

        // Cách vào cho máy khác + tài khoản quản trị
        if let Some(cong) = tt.dang_chay() {
            ui.add_space(6.0);
            let ip = ip_lan().unwrap_or_else(|| "<IP máy này>".into());
            ui.label(format!("Máy khác trong mạng: mở http://{ip}:{cong} bằng trình duyệt, hoặc trong dema4 chọn Máy chủ nội bộ → máy này sẽ hiện trong danh sách dò."));
            ui.label(
                egui::RichText::new(format!(
                    "Cơ sở dữ liệu và file PDF/ảnh (RustFS) nằm trong volume Docker {VOLUME_MONGO}, {VOLUME_RUSTFS}; file upload và Sheet nằm trong thư mục lưu trữ (du_lieu)."
                ))
                .color(MD_CHU_PHU),
            );
            ui.label(
                egui::RichText::new(format!(
                    "Máy khác không vào được: cho phép Docker Desktop qua tường lửa Windows (mạng riêng), cổng {cong}/TCP và {CONG_DO}/UDP."
                ))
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

        if tt.da_cai() {
            ui.add_space(4.0);
            egui::CollapsingHeader::new("Thông tin truy cập (cơ sở dữ liệu, kho file) — chỉ trên máy này")
                .id_salt("truy_cap")
                .show(ui, |ui| ve_truy_cap(ui, &td, &cd));
        }

        // Nguồn mã nguồn (đổi khi dùng fork / nhánh khác hoặc repo riêng tư)
        ui.add_space(4.0);
        egui::CollapsingHeader::new(format!("Nguồn mã: {} (nhánh {})", cd.repo(), cd.nhanh())).id_salt("nguon_ma").show(ui, |ui| {
            let mut sua = cd.clone();
            let mut doi = false;
            egui::Grid::new("nguon_ma_luoi").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let n = ui.label("Repo GitHub");
                doi |= ui.add_enabled(!ban, egui::TextEdit::singleline(&mut sua.repo).hint_text(REPO_MAC_DINH).desired_width(260.0)).labelled_by(n.id).changed();
                ui.end_row();
                let n = ui.label("Nhánh");
                doi |= ui.add_enabled(!ban, egui::TextEdit::singleline(&mut sua.nhanh).hint_text(NHANH_MAC_DINH).desired_width(260.0)).labelled_by(n.id).changed();
                ui.end_row();
                let n = ui.label("Token GitHub");
                doi |= ui
                    .add_enabled(!ban, egui::TextEdit::singleline(&mut sua.github_token).password(true).hint_text("chỉ cần khi repo riêng tư").desired_width(260.0))
                    .labelled_by(n.id)
                    .on_hover_text("Fine-grained token, quyền Contents: Read-only cho repo này. Lưu trong cau_hinh.json trên máy này.")
                    .changed();
                ui.end_row();
            });
            ui.label(egui::RichText::new("Để trống = mặc định. Đổi xong bấm \"Cập nhật\" để tải mã nguồn theo nguồn mới.").color(MD_CHU_PHU));
            if doi {
                sua.ghi(&self.ql.thu_muc());
                self.cd_may = Some(sua);
            }
        });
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

/// Địa chỉ, tài khoản và thư mục để người quản trị xem cơ sở dữ liệu (MongoDB Compass) và kho file (trang quản trị
/// RustFS) ngay trên máy chủ. Các cổng chỉ mở ở 127.0.0.1.
fn ve_truy_cap(ui: &mut egui::Ui, td: &ThuMuc, cd: &CauHinhMayChu) {
    if !mc::nguon_co_truy_cap(td) {
        ui.label(
            egui::RichText::new("Bản máy chủ đang cài chưa mở cổng cơ sở dữ liệu / kho file và còn giữ file trong Docker. Bấm \"Cập nhật\" để dùng phần này.")
                .color(DO),
        );
    }
    let web = format!("http://127.0.0.1:{}", cd.cong());
    let rustfs_web = cd.trang_rustfs();
    let s3 = format!("http://127.0.0.1:{}", cd.cong_s3());
    let mongo = cd.chuoi_mongo();
    egui::Grid::new("truy_cap_luoi").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        let dong = |ui: &mut egui::Ui, nhan: &str, hien: &str, chep: Option<&str>, mo: Option<&str>, goi_y: &str| {
            ui.label(nhan).on_hover_text(goi_y);
            ui.label(egui::RichText::new(hien).monospace().size(11.0));
            ui.horizontal(|ui| {
                if let Some(c) = chep {
                    if ui.add(nut("Sao chép")).on_hover_text(format!("Sao chép {nhan}")).clicked() {
                        ui.ctx().copy_text(c.to_string());
                    }
                }
                if let Some(m) = mo {
                    if ui.add(nut("Mở")).on_hover_text(format!("Mở {nhan}")).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(m));
                    }
                }
            });
            ui.end_row();
        };
        dong(ui, "Web", &web, Some(&web), Some(&web), "Giao diện web Nhập liệu trên máy này");
        dong(ui, "MongoDB", &mongo, Some(&mongo), None, "Dán vào MongoDB Compass (hoặc mongosh). Không cần mật khẩu; chỉ máy này kết nối được.");
        dong(ui, "Volume CSDL", VOLUME_MONGO, None, None, "Volume Docker chứa cơ sở dữ liệu");
        dong(ui, "Volume kho file", VOLUME_RUSTFS, None, None, "Volume Docker chứa kho file RustFS (xem file qua trang quản trị RustFS)");
        dong(ui, "RustFS quản trị", &rustfs_web, Some(&rustfs_web), Some(&rustfs_web), "Trang quản trị kho file: đăng nhập bằng Access key / Secret key bên dưới");
        dong(ui, "RustFS S3", &format!("{s3}  (bucket {BUCKET})"), Some(&s3), None, "Địa chỉ S3 cho công cụ như S3 Browser, rclone, aws cli");
        dong(ui, "Access key", &cd.s3_access_key, Some(&cd.s3_access_key), None, "Tài khoản RustFS");
        dong(ui, "Secret key", "••••••••••••", Some(&cd.s3_secret_key), None, "Mật khẩu RustFS");
        for (nhan, p) in [("Thư mục upload", td.uploads()), ("Thư mục Sheet", td.sheet())] {
            ui.label(nhan);
            ui.label(egui::RichText::new(p.display().to_string()).monospace().size(11.0));
            if ui.add(nut("Mở")).on_hover_text(format!("Mở {nhan}")).clicked() {
                let _ = std::fs::create_dir_all(&p);
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
            }
            ui.end_row();
        }
    });
    ui.label(
        egui::RichText::new(
            "Các cổng trên chỉ mở ở 127.0.0.1: máy khác trong mạng LAN không vào được. Xem và tải file PDF/ảnh qua trang quản trị \
             RustFS. Trang quản trị báo \"Service not ready\" thì RustFS đang khởi động: chờ vài giây, hoặc bấm \"Xem log trực tiếp\". Đổi cổng: sửa cong_mongo, \
             cong_s3, cong_rustfs_web trong cau_hinh.json rồi bật lại máy chủ.",
        )
        .color(MD_CHU_PHU),
    );
}

fn tien_do_byte(da: u64, tong: Option<u64>) -> String {
    let mb = |b: u64| b as f64 / 1_048_576.0;
    match tong {
        Some(t) if t > 0 => format!("{:.0}/{:.0} MB", mb(da), mb(t)),
        _ => format!("{:.0} MB", mb(da)),
    }
}
