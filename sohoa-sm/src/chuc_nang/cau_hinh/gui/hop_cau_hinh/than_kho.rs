//! Cấu hình › Kho đám mây: danh sách kho đã đăng nhập dùng chung cho cả ứng dụng (Bóc tách lấy văn bản và đẩy kết quả,
//! Scan Canon lưu PDF), chia nhóm theo loại ("RustFS / MinIO (2)", "Amazon S3 (1)"…). Mỗi kho là một thẻ hai dòng: biểu
//! tượng loại + tên + trạng thái khoá ("Đã lưu khoá" / "Chưa lưu khoá" / "Đã kết nối (phiên này)"), dòng phụ "máy chủ ·
//! tài khoản …7XQ2 · lần trước: bucket/thư-mục". Bên phải một nút chính — "Mở kho" (kiểm tra kết nối rồi mở duyệt kho)
//! khi có khoá, "Kết nối" (hộp đăng nhập điền sẵn) khi chưa — và nút "⋯" mở menu Kiểm tra, Đổi tên, Quên khoá, Xoá kho
//! (hỏi lại ngay trong thẻ). Cột nút được giữ chỗ trước nên chữ dài xuống dòng trong cột chữ (hiện đủ tên), không chui xuống dưới nút. Kèm
//! "+ Đăng nhập kho…". Mọi thay đổi danh sách kho lưu vào cấu hình ngay (không chờ nút Lưu: khoá đã nằm ở kho khoá nên
//! kho không được mất khi Huỷ bản nháp). Phần không bí mật nằm trong cấu hình; khoá truy cập chỉ ở kho khoá của app — không
//! vào file cấu hình, log hay thông báo lỗi.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, Margin, RichText, Stroke};

use super::super::{co_dien, dong, the, KE_DONG};
use super::HopCauHinh;
use crate::chung::luu_tru_s3::bi_mat::{self, KhoBiMat};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, TrangThaiKhoa};
use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
use crate::chung::luu_tru_s3::s3::LoiS3;
use crate::giao_dien::chu_de::{self, co, khung, la_co_dien, CHU, CHU_PHU, DO, XANH_LA};
use crate::giao_dien::kho_dam_may::{bieu_tuong_kho, mau_trang_thai};
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::duyet::{HopDuyet, KetQuaDuyet};
use crate::giao_dien::khung_hop as kh;

enum Viec {
    LuuTen(String, String),
    HuySua,
    BatDauSua(String, String),
    /// Chọn "Xoá kho" ở menu: thẻ hiện dòng hỏi lại.
    HoiXoa(String),
    HuyXoa,
    XoaKho(String),
    KiemTra(KhoDangNhap),
    /// Kiểm tra kết nối rồi mở duyệt kho.
    Dung(KhoDangNhap),
    QuenKhoa(String),
    KetNoi(String),
}

type KetQuaThu = Result<Option<Vec<String>>, LoiS3>;

/// Lần kiểm tra kết nối gần nhất của một kho.
enum KiemTra {
    Dang(Receiver<KetQuaThu>),
    /// `Ok(None)` = nối được nhưng khoá không liệt kê được bucket.
    Xong(Result<Option<Vec<String>>, String>),
}

/// Trạng thái của mục: hộp đăng nhập đang mở, tên đang sửa, thông báo, và kho nào đang có khoá (đọc kho bí mật một lần).
#[derive(Default)]
pub struct TrangThaiKho {
    kho: Option<Arc<dyn KhoBiMat>>,
    dang_nhap: Option<HopDangNhap>,
    /// Hộp xem nội dung kho (chế độ xem, không chọn nguồn).
    duyet: Option<HopDuyet>,
    /// Kết quả kiểm tra kết nối theo mã kho.
    kiem_tra: HashMap<String, KiemTra>,
    /// (mã kho, tên đang gõ)
    doi_ten: Option<(String, String)>,
    thong_bao: Option<Result<String, String>>,
    /// Trạng thái khoá theo mã kho (đọc kho khoá một lần, không đọc mỗi khung hình).
    trang_thai: HashMap<String, TrangThaiKhoa>,
    /// Mã kho đang hỏi lại trước khi xoá.
    xac_nhan_xoa: Option<String>,
    /// Kho bấm "Mở kho" đang chờ kết quả kiểm tra để mở duyệt.
    dung_cho: Option<KhoDangNhap>,
    /// Danh sách kho vừa đổi: trang Cấu hình lưu ngay (lấy bằng `take`).
    pub doi: bool,
}

impl TrangThaiKho {
    fn kho(&mut self) -> Arc<dyn KhoBiMat> {
        Arc::clone(self.kho.get_or_insert_with(bi_mat::kho_he_thong))
    }

    #[cfg(test)]
    pub fn dat_kho(&mut self, kho: Arc<dyn KhoBiMat>) {
        self.kho = Some(kho);
    }

    /// Mở hộp đăng nhập kho (từ nơi khác trong Cấu hình).
    pub fn mo_dang_nhap(&mut self) {
        if self.dang_nhap.is_none() {
            self.dang_nhap = Some(HopDangNhap::moi());
            self.thong_bao = None;
        }
    }

    /// Trạng thái khoá của kho `k` (nhớ kết quả: không đọc file kho khoá mỗi khung hình). Lần đọc khoá đầu tiên cũng
    /// điền gợi ý khoá ("…7XQ2") cho kho chưa có (kho đăng nhập từ bản cũ) và đánh dấu danh sách đổi để lưu.
    fn trang_thai(&mut self, k: &mut KhoDangNhap) -> TrangThaiKhoa {
        if let Some(c) = self.trang_thai.get(&k.ma) {
            return *c;
        }
        let kho = self.kho();
        let (c, goi_y) = kdn::trang_thai_va_goi_y(&*kho, k);
        self.trang_thai.insert(k.ma.clone(), c);
        if let Some(g) = goi_y.filter(|g| *g != k.goi_y_khoa) {
            k.goi_y_khoa = g;
            self.doi = true;
        }
        c
    }

    #[cfg(test)]
    fn con_khoa(&mut self, k: &KhoDangNhap) -> bool {
        self.trang_thai(&mut k.clone()).co()
    }

    /// Kiểm tra kết nối của kho `k` ở luồng nền (liệt kê bucket bằng khoá trong kho bí mật).
    fn bat_dau_kiem_tra(&mut self, ctx: &egui::Context, k: &KhoDangNhap) {
        if matches!(self.kiem_tra.get(&k.ma), Some(KiemTra::Dang(_))) {
            return;
        }
        let bm = self.kho();
        let Some(khoa) = kdn::doc_khoa(&*bm, k) else {
            self.kiem_tra.insert(k.ma.clone(), KiemTra::Xong(Err("Chưa có khoá của kho này: đăng nhập lại.".into())));
            return;
        };
        let (gui, nhan) = channel();
        let (kho, ctx) = (k.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = gui.send(kdn::kiem_tra_ket_noi(&kho, &khoa));
            ctx.request_repaint();
        });
        self.kiem_tra.insert(k.ma.clone(), KiemTra::Dang(nhan));
    }

    /// Nhận kết quả các lần kiểm tra đang chạy.
    fn nhan_kiem_tra(&mut self, ctx: &egui::Context) {
        for t in self.kiem_tra.values_mut() {
            let KiemTra::Dang(n) = t else { continue };
            match n.try_recv() {
                Ok(kq) => *t = KiemTra::Xong(kq.map_err(|e| e.chu())),
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => *t = KiemTra::Xong(Err("Luồng kiểm tra bị ngắt, thử lại.".into())),
            }
        }
        // "Dùng": nối được thì mở duyệt kho, lỗi thì dừng (lỗi hiện ở dòng kho)
        let Some(ma) = self.dung_cho.as_ref().map(|k| k.ma.clone()) else { return };
        match self.kiem_tra.get(&ma) {
            Some(KiemTra::Xong(Ok(_))) => {
                if let Some(k) = self.dung_cho.take() {
                    self.mo_duyet_kho(k);
                }
            }
            Some(KiemTra::Xong(Err(_))) | None => self.dung_cho = None,
            Some(KiemTra::Dang(_)) => {}
        }
    }

    /// Mở hộp xem nội dung kho mã `ma` (kho không còn thì không làm gì).
    fn mo_duyet(&mut self, ds: &[KhoDangNhap], ma: &str) {
        let Some(k) = ds.iter().find(|k| k.ma == ma).cloned() else { return };
        self.mo_duyet_kho(k);
    }

    fn mo_duyet_kho(&mut self, k: KhoDangNhap) {
        let bm = self.kho();
        let khoa = kdn::doc_khoa(&*bm, &k);
        self.duyet = Some(HopDuyet::moi_xem(k, khoa));
    }

    /// Mở hộp "Kết nối" điền sẵn địa chỉ + Access key của kho `ma`.
    fn mo_ket_noi(&mut self, ds: &[KhoDangNhap], ma: &str) {
        let Some(k) = ds.iter().find(|k| k.ma == ma) else { return };
        if self.dang_nhap.is_none() {
            let bm = self.kho();
            self.dang_nhap = Some(HopDangNhap::ket_noi(k, &*bm));
            self.thong_bao = None;
        }
    }

    /// Xoá kho: xoá khoá khỏi kho bí mật rồi xoá kho khỏi danh sách. Xoá khoá lỗi thì giữ kho để thử lại.
    fn xoa_kho(&mut self, ds: &mut Vec<KhoDangNhap>, ma: &str) {
        let Some(i) = ds.iter().position(|k| k.ma == ma) else { return };
        let kho = self.kho();
        match kdn::xoa_khoa(&*kho, &ds[i]) {
            Ok(()) => {
                let k = ds.remove(i);
                self.trang_thai.remove(&k.ma);
                self.kiem_tra.remove(&k.ma);
                self.doi = true;
                self.thong_bao = Some(Ok(format!("Đã xoá kho {}: khoá cũng đã xoá khỏi kho khoá của app.", k.ten)));
            }
            Err(e) => self.thong_bao = Some(Err(format!("Không xoá được khoá: {e}"))),
        }
    }

    /// Quên khoá: xoá khoá đã lưu (và khoá trong phiên) của kho, giữ kho trong danh sách để kết nối lại.
    fn quen_khoa(&mut self, ds: &[KhoDangNhap], ma: &str) {
        let Some(k) = ds.iter().find(|k| k.ma == ma) else { return };
        let kho = self.kho();
        match kdn::xoa_khoa(&*kho, k) {
            Ok(()) => {
                self.trang_thai.remove(&k.ma);
                self.kiem_tra.remove(&k.ma);
                self.thong_bao = Some(Ok(format!("Đã quên khoá của {}. Kho vẫn còn: bấm Kết nối để nhập khoá lại.", k.ten)));
            }
            Err(e) => self.thong_bao = Some(Err(format!("Không xoá được khoá: {e}"))),
        }
    }

    /// Đổi tên hiển thị; tên rỗng thì giữ tên cũ, trùng kho khác thì thêm "(2)", "(3)"…. `true` khi tên đổi.
    fn luu_ten(ds: &mut [KhoDangNhap], ma: &str, ten: &str) -> bool {
        let ten = kdn::ten_khong_trung(ten, ds, Some(ma));
        match ds.iter_mut().find(|k| k.ma == ma) {
            Some(k) if !ten.is_empty() && k.ten != ten => {
                k.ten = ten;
                true
            }
            _ => false,
        }
    }

    /// Hộp đăng nhập / xem kho (nếu đang mở) vẽ ở lớp riêng phía trên.
    fn ve_hop(&mut self, ctx: &egui::Context, ds: &mut Vec<KhoDangNhap>) {
        if let Some(mut h) = self.dang_nhap.take() {
            let kho = self.kho();
            match h.ve(ctx, &kho, ds) {
                KetQuaDangNhap::Mo => self.dang_nhap = Some(h),
                KetQuaDangNhap::Huy | KetQuaDangNhap::Xong => {}
                KetQuaDangNhap::DaLuu(k) => {
                    self.thong_bao = Some(Ok(format!("Đã đăng nhập {}. Bóc tách và Scan Canon chọn kho này ở ô nơi lưu / nguồn văn bản.", k.ten)));
                    self.trang_thai.remove(&k.ma);
                    self.kiem_tra.remove(&k.ma);
                    self.doi = true;
                    match ds.iter_mut().find(|x| x.ma == k.ma) {
                        Some(x) => *x = k,
                        None => ds.push(k),
                    }
                    self.dang_nhap = Some(h);
                }
                KetQuaDangNhap::Duyet(ma) => self.mo_duyet(ds, &ma),
            }
        }
        if let Some(mut h) = self.duyet.take() {
            if matches!(h.ve(ctx), KetQuaDuyet::Mo) {
                self.duyet = Some(h);
            }
        }
    }
}

impl HopCauHinh {
    pub(super) fn tab_kho(&mut self, ui: &mut egui::Ui) {
        let ds = &mut self.nhap.boc_tach.kho;
        ve(ui, &mut self.kho, ds);
        // Mô hình đọc + Google Sheet: qua bản nháp, bấm Lưu mới ghi (khác danh sách kho lưu trữ lưu ngay)
        ui.add_space(super::super::KHE_THE);
        crate::giao_dien::kho_dam_may::mo_hinh::ve_the(ui, &mut self.kho_mh, &mut self.nhap.boc_tach, &mut self.khoa);
        ui.add_space(super::super::KHE_THE);
        crate::giao_dien::kho_dam_may::sheet::ve_the(ui, &mut self.kho_sheet, &mut self.nhap.boc_tach, &mut self.khoa);
    }
}

/// Thân mục Kho đám mây: thẻ danh sách kho đã đăng nhập, chia nhóm theo loại.
pub fn ve(ui: &mut egui::Ui, st: &mut TrangThaiKho, ds_kho: &mut Vec<KhoDangNhap>) {
    st.nhan_kiem_tra(ui.ctx());
    st.ve_hop(ui.ctx(), ds_kho);
    // Đọc trạng thái khoá (một lần mỗi kho) trước khi vẽ: kho cũ chưa có gợi ý khoá được điền lúc này
    let tt: HashMap<String, TrangThaiKhoa> = ds_kho.iter_mut().map(|k| (k.ma.clone(), st.trang_thai(k))).collect();
    the(ui, "Kho đã đăng nhập", Some("Dùng chung cho cả ứng dụng: Bóc tách lấy văn bản từ kho và đẩy kết quả lên kho; Scan Canon tải PDF lên kho. Chọn thư mục trên kho bằng chuột ở từng chức năng."), None, |ui| {
        if ds_kho.is_empty() {
            dong(ui, true, |ui| {
                ui.label("Kho");
            }, |ui| {
                ui.label(RichText::new("Chưa đăng nhập kho nào.").color(CHU_PHU));
            });
        }
        let ds: Vec<KhoDangNhap> = ds_kho.clone();
        let mut viec = None;
        for (i, (loai, nhom)) in kdn::nhom_theo_loai(&ds).into_iter().enumerate() {
            tieu_de_nhom(ui, loai, nhom.len(), i == 0);
            for k in nhom {
                let t = tt.get(&k.ma).copied().unwrap_or(TrangThaiKhoa::Chua);
                the_kho(ui, st, k, t, &mut viec);
            }
        }
        match viec {
            Some(Viec::LuuTen(ma, ten)) => {
                st.doi |= TrangThaiKho::luu_ten(ds_kho, &ma, &ten);
                st.doi_ten = None;
            }
            Some(Viec::HuySua) => st.doi_ten = None,
            Some(Viec::BatDauSua(ma, ten)) => {
                st.xac_nhan_xoa = None;
                st.doi_ten = Some((ma, ten));
            }
            Some(Viec::HoiXoa(ma)) => {
                st.doi_ten = None;
                st.xac_nhan_xoa = Some(ma);
            }
            Some(Viec::HuyXoa) => st.xac_nhan_xoa = None,
            Some(Viec::XoaKho(ma)) => {
                st.xac_nhan_xoa = None;
                st.xoa_kho(ds_kho, &ma);
            }
            Some(Viec::KiemTra(k)) => st.bat_dau_kiem_tra(ui.ctx(), &k),
            Some(Viec::Dung(k)) => {
                st.dung_cho = Some(k.clone());
                st.bat_dau_kiem_tra(ui.ctx(), &k);
            }
            Some(Viec::QuenKhoa(ma)) => st.quen_khoa(ds_kho, &ma),
            Some(Viec::KetNoi(ma)) => st.mo_ket_noi(ds_kho, &ma),
            None => {}
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(st.dang_nhap.is_none(), kh::nut_chan("+ Đăng nhập kho…")).clicked() {
                st.mo_dang_nhap();
            }
        });
        match &st.thong_bao {
            Some(Ok(c)) => dong_thong_bao(ui, c, XANH_LA),
            Some(Err(c)) => dong_thong_bao(ui, c, DO),
            None => {}
        }
    });
}

/// Màu chữ chính / phụ theo mẫu giao diện.
fn mau_chu(ui: &egui::Ui) -> (Color32, Color32) {
    if la_co_dien(ui.ctx()) { (co_dien::CHU, co_dien::CHU_PHU) } else { (CHU, CHU_PHU) }
}

/// Tiêu đề nhóm: "RustFS / MinIO (2)".
fn tieu_de_nhom(ui: &mut egui::Ui, loai: LoaiLuuTru, so: usize, dau: bool) {
    let (_, chu_phu) = mau_chu(ui);
    ui.add_space(if dau { 4.0 } else { 14.0 });
    ui.label(RichText::new(format!("{} ({so})", kdn::ten_loai_ngan(loai))).size(co(12.0)).color(chu_phu).strong());
}

/// Thẻ một kho: hai dòng chữ bên trái, cột nút bên phải (giữ chỗ trước), dưới là ô đổi tên / dòng hỏi xoá nếu đang mở,
/// rồi kết quả kiểm tra kết nối.
fn the_kho(ui: &mut egui::Ui, st: &mut TrangThaiKho, k: &KhoDangNhap, tt: TrangThaiKhoa, viec: &mut Option<Viec>) {
    let cd = la_co_dien(ui.ctx());
    let (chu, chu_phu) = mau_chu(ui);
    let dang_kt = matches!(st.kiem_tra.get(&k.ma), Some(KiemTra::Dang(_)));
    let hop_ranh = st.duyet.is_none() && st.dang_nhap.is_none();
    let hoi_xoa = st.xac_nhan_xoa.as_deref() == Some(k.ma.as_str());
    let khung_the = egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, if cd { co_dien::VIEN_THE } else { KE_DONG }))
        .corner_radius(if cd { 3 } else { 8 })
        .inner_margin(Margin { left: 12, right: 10, top: 8, bottom: 8 });
    ui.add_space(6.0);
    khung_the.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let cao = (co(13.0) * 1.45 + co(11.5) * 1.4 + 2.0).max(khung(26.0));
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), cao), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Cột nút đặt trước (từ phải sang): phần chữ bên trái chỉ lấy chỗ còn lại
            let them = nut_them(ui);
            egui::Popup::menu(&them).show(|ui| {
                ui.set_min_width(150.0);
                if ui.add_enabled(tt.co() && !dang_kt, egui::Button::new("Kiểm tra")).on_hover_text("Thử nối tới kho và liệt kê bucket").clicked() {
                    *viec = Some(Viec::KiemTra(k.clone()));
                }
                if ui.button("Đổi tên").clicked() {
                    *viec = Some(Viec::BatDauSua(k.ma.clone(), k.ten.clone()));
                }
                if tt.co() && ui.button("Quên khoá").on_hover_text("Xoá khoá đã lưu của kho này (kho vẫn còn)").clicked() {
                    *viec = Some(Viec::QuenKhoa(k.ma.clone()));
                }
                ui.separator();
                if ui.add(egui::Button::new(RichText::new("Xoá kho").color(DO))).on_hover_text("Xoá kho này và khoá đã lưu của nó").clicked() {
                    *viec = Some(Viec::HoiXoa(k.ma.clone()));
                }
            });
            let rong_nut = egui::vec2(co(76.0), khung(24.0));
            if tt.co() {
                if ui.add_enabled(hop_ranh && !dang_kt, kh::nut_chan_mau("Mở kho", chu_de::XANH_COBALT).min_size(rong_nut)).on_hover_text("Kiểm tra kết nối rồi mở kho để xem thư mục và file").clicked() {
                    *viec = Some(Viec::Dung(k.clone()));
                }
            } else if ui.add_enabled(hop_ranh, kh::nut_chan_mau("Kết nối", chu_de::XANH_COBALT).min_size(rong_nut)).on_hover_text("Nhập khoá truy cập của kho này").clicked() {
                *viec = Some(Viec::KetNoi(k.ma.clone()));
            }
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), cao), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                dong_ten(ui, k, tt, chu, chu_phu);
                let mo_ta = k.mo_ta_day_du();
                if !mo_ta.is_empty() {
                    ui.add(egui::Label::new(RichText::new(mo_ta).size(co(11.5)).color(chu_phu)).wrap());
                }
            });
        });
        if let Some((_, ten)) = st.doi_ten.as_mut().filter(|(ma, _)| *ma == k.ma) {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let rong = (ui.available_width() - co(64.0) * 2.0 - 16.0).clamp(80.0, 320.0);
                let r = ui.add(kh::o_nhap(ten).desired_width(rong));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên kho mới"));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add(kh::nut_chan("Lưu")).clicked() || enter {
                    *viec = Some(Viec::LuuTen(k.ma.clone(), ten.clone()));
                } else if ui.add(kh::nut_chan("Huỷ")).clicked() {
                    *viec = Some(Viec::HuySua);
                }
            });
        }
        if hoi_xoa {
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), khung(26.0)), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.add(kh::nut_chan("Huỷ")).clicked() {
                    *viec = Some(Viec::HuyXoa);
                }
                if ui.add(kh::nut_chan_mau("Xoá", DO)).clicked() {
                    *viec = Some(Viec::XoaKho(k.ma.clone()));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(format!("Xoá kho {} và khoá đã lưu?", k.ten)).size(co(12.0)).color(DO)).truncate());
                });
            });
        }
    });
    match st.kiem_tra.get(&k.ma) {
        Some(KiemTra::Dang(_)) => dong_thong_bao(ui, "Đang kiểm tra…", chu_phu),
        Some(KiemTra::Xong(Ok(d))) => dong_thong_bao(ui, &kdn::tom_tat_ket_noi(d.as_deref()), XANH_LA),
        Some(KiemTra::Xong(Err(e))) => dong_thong_bao(ui, e, DO),
        None => {}
    }
}

/// Dòng đầu của thẻ: biểu tượng loại, tên (đậm, dài thì xuống dòng — hiện đủ) và nhãn trạng thái khoá.
fn dong_ten(ui: &mut egui::Ui, k: &KhoDangNhap, tt: TrangThaiKhoa, chu: Color32, chu_phu: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        bieu_tuong_kho(ui, k.loai, chu_phu, co(16.0));
        let mau = mau_trang_thai(tt);
        let font = egui::FontId::proportional(co(11.0));
        let rong_nhan = ui.painter().layout_no_wrap(tt.nhan().to_string(), font.clone(), mau).size().x + 12.0;
        let rong_ten = (ui.available_width() - rong_nhan - 6.0).max(24.0);
        ui.scope(|ui| {
            ui.set_max_width(rong_ten);
            ui.add(egui::Label::new(RichText::new(&k.ten).size(co(13.0)).color(chu).strong()).wrap());
        });
        egui::Frame::new().fill(mau.gamma_multiply(0.1)).corner_radius(8).inner_margin(Margin::symmetric(6, 1)).show(ui, |ui| {
            ui.label(RichText::new(tt.nhan()).font(font).color(mau));
        });
    });
}

/// Nút "⋯" (ba chấm vẽ tay, không phụ thuộc phông có ký tự này): mở menu thao tác khác của kho.
fn nut_them(ui: &mut egui::Ui) -> egui::Response {
    let bat = ui.is_enabled();
    let (o, r) = ui.allocate_exact_size(egui::vec2(khung(28.0), khung(24.0)), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, "Thao tác khác"));
    if ui.is_rect_visible(o) {
        let v = ui.style().interact(&r);
        ui.painter().rect(o, v.corner_radius, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
        for dx in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(o.center() + egui::vec2(dx, 0.0), 1.7, v.fg_stroke.color);
        }
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Kiểm tra, đổi tên, quên khoá, xoá kho")
}

fn dong_thong_bao(ui: &mut egui::Ui, chu: &str, mau: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.add(egui::Label::new(RichText::new(chu).size(chu_de::co(11.5)).color(mau)).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::luu_tru_s3::bi_mat::KhoBoNho;
    use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;

    fn kho(ma: &str, ten: &str) -> KhoDangNhap {
        KhoDangNhap { ma: ma.into(), ten: ten.into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.20.0.36:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }
   }

    #[test]
    fn xoa_kho_xoa_khoa_khoi_kho_bi_mat_va_kho_khoi_danh_sach() {
        let bm = Arc::new(KhoBoNho::default());
        let mut st = TrangThaiKho::default();
        st.dat_kho(bm.clone());
        let mut ds = vec![kho("k1", "RustFS a"), kho("k2", "RustFS b")];
        for m in ["k1", "k2"] {
            bi_mat::luu_truy_cap_ma(&*bm, m, "AKIA", "BI-MAT").unwrap();
        }
        assert!(st.con_khoa(&ds[0].clone()));
        st.xoa_kho(&mut ds, "k1");
        assert_eq!(ds.iter().map(|k| k.ma.as_str()).collect::<Vec<_>>(), ["k2"]);
        assert!(bi_mat::doc_truy_cap_ma(&*bm, "k1").is_none(), "khoá đã xoá");
        assert!(bi_mat::doc_truy_cap_ma(&*bm, "k2").is_some(), "kho khác không bị ảnh hưởng");
        assert!(matches!(&st.thong_bao, Some(Ok(c)) if c.contains("RustFS a") && !c.contains("BI-MAT")));
        st.xoa_kho(&mut ds, "khong-co");
        assert_eq!(ds.len(), 1);
    }

    #[test]
    fn doi_ten_giu_ten_cu_khi_de_trong_va_khong_trung_kho_khac() {
        let mut ds = vec![kho("k1", "RustFS a"), kho("k2", "Kho chung")];
        TrangThaiKho::luu_ten(&mut ds, "k1", "  Kho nội bộ  ");
        assert_eq!(ds[0].ten, "Kho nội bộ");
        TrangThaiKho::luu_ten(&mut ds, "k1", "   ");
        assert_eq!(ds[0].ten, "Kho nội bộ");
        assert!(TrangThaiKho::luu_ten(&mut ds, "k1", "KHO CHUNG"));
        assert_eq!(ds[0].ten, "KHO CHUNG (2)", "trùng tên kho khác thì thêm số");
        assert!(!TrangThaiKho::luu_ten(&mut ds, "k2", "Kho chung"), "giữ đúng tên của chính nó không tính là trùng");
    }

    #[test]
    fn kho_cu_chua_co_goi_y_khoa_duoc_dien_lan_doc_dau_va_danh_dau_luu() {
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIAEXAMPLE7XQ2", "BI-MAT-KHONG-LO").unwrap();
        let mut st = TrangThaiKho::default();
        st.dat_kho(bm);
        let mut ds = vec![kho("k1", "a"), kho("k2", "b")];
        assert_eq!(st.trang_thai(&mut ds[0]), TrangThaiKhoa::DaLuu);
        assert_eq!(st.trang_thai(&mut ds[1]), TrangThaiKhoa::Chua);
        assert_eq!((ds[0].goi_y_khoa.as_str(), ds[1].goi_y_khoa.as_str()), ("7XQ2", ""));
        assert!(st.doi, "điền gợi ý thì lưu danh sách kho");
        let json = kdn::ghi_ds_json(&ds);
        assert!(json.contains("\"goi_y_khoa\":\"7XQ2\"") && !json.contains("AKIAEXAMPLE") && !json.contains("BI-MAT-KHONG-LO"), "chỉ bốn ký tự cuối vào cấu hình");
        st.doi = false;
        assert_eq!(st.trang_thai(&mut ds[0]), TrangThaiKhoa::DaLuu);
        assert!(!st.doi, "đã có thì không đánh dấu lại");
    }

    type TrangThaiThu = (TrangThaiKho, Vec<KhoDangNhap>);

    fn harness_ds(ds: Vec<KhoDangNhap>, bm: Arc<KhoBoNho>, rong: f32) -> egui_kittest::Harness<'static, TrangThaiThu> {
        let mut st = TrangThaiKho::default();
        st.dat_kho(bm);
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(rong, 640.0)).build_ui_state(move |ui, (st, ds): &mut TrangThaiThu| {
            if !std::mem::replace(&mut da_cai, true) {
                chu_de::cai_giao_dien(ui.ctx());
            }
            ve(ui, st, ds);
        }, (st, ds))
    }

    /// Danh sách chia nhóm theo loại, mỗi kho một nút chính (Mở kho / Kết nối) và nút "⋯"; chữ dài không đè lên nút.
    #[test]
    fn danh_sach_chia_nhom_nut_chinh_va_chu_dai_khong_de_len_nut() {
        use egui_kittest::kittest::Queryable;
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIAEXAMPLE", "BI-MAT").unwrap();
        let dai = "Kho lưu trữ số hoá của phòng lưu trữ tầng ba toà nhà A rất dài";
        let s3 = KhoDangNhap { loai: LoaiLuuTru::S3, dia_chi: String::new(), ..kho("k3", "Amazon S3 · …7XQ2") };
        let mut h = harness_ds(vec![s3, kho("k1", "RustFS a"), kho("k2", dai)], bm, 460.0);
        h.run();
        for nhan in ["RustFS / MinIO (2)", "Amazon S3 (1)", "Mở kho", "Đã lưu khoá"] {
            assert!(h.query_by_label(nhan).is_some(), "thiếu {nhan}");
        }
        assert!(h.query_by_label("Google Cloud (0)").is_none(), "nhóm rỗng không hiện");
        assert_eq!(h.query_all_by_label("Kết nối").count(), 2, "kho chưa có khoá: nút Kết nối");
        assert_eq!(h.query_all_by_label("Thao tác khác").count(), 3);
        for nhan in ["Kiểm tra", "Đổi tên", "Xoá kho", "Dùng"] {
            assert!(h.query_by_label(nhan).is_none(), "{nhan} nằm trong menu ⋯, không ở thẻ");
        }
        // Nhóm RustFS / MinIO đứng trước Amazon S3 dù S3 đăng nhập trước
        assert!(h.get_by_label("RustFS / MinIO (2)").rect().top() < h.get_by_label("Amazon S3 (1)").rect().top());
        // Tên dài bị cắt trước cột nút
        let nut_trai = h.query_all_by_label("Kết nối").map(|n| n.rect().left()).fold(f32::INFINITY, f32::min);
        let ten = h.get_by_label(dai).rect().right();
        assert!(ten > 0.0 && ten <= nut_trai, "tên dài ({ten}) phải dừng trước nút ({nut_trai})");
    }

    /// "Xoá kho" ở menu ⋯ chỉ hỏi lại; Huỷ giữ kho, Xoá mới xoá kho và khoá.
    #[test]
    fn xoa_kho_o_menu_phai_xac_nhan() {
        use egui_kittest::kittest::Queryable;
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIAEXAMPLE", "BI-MAT").unwrap();
        let mut h = harness_ds(vec![kho("k1", "RustFS a")], bm.clone(), 640.0);
        h.run();
        let chon_xoa = |h: &mut egui_kittest::Harness<'static, TrangThaiThu>| {
            h.get_by_label("Thao tác khác").click();
            h.run();
            for nhan in ["Kiểm tra", "Đổi tên", "Quên khoá"] {
                assert!(h.query_by_label(nhan).is_some(), "menu thiếu {nhan}");
            }
            h.get_by_label("Xoá kho").click();
            h.run();
        };
        chon_xoa(&mut h);
        assert_eq!(h.state().1.len(), 1, "chưa xác nhận thì chưa xoá");
        assert!(h.query_by_label("Xoá kho RustFS a và khoá đã lưu?").is_some(), "thẻ hỏi lại");
        h.get_by_label("Huỷ").click();
        h.run();
        assert!(h.query_by_label("Xoá kho RustFS a và khoá đã lưu?").is_none() && h.state().1.len() == 1);
        chon_xoa(&mut h);
        h.get_by_label("Xoá").click();
        h.run();
        assert!(h.state().1.is_empty() && h.state().0.doi, "xác nhận rồi mới xoá, lưu ngay");
        assert!(bi_mat::doc_truy_cap_ma(&*bm, "k1").is_none(), "khoá cũng đã xoá");
    }

    /// Đổi tên trong thẻ: ô nhập + Lưu, trùng kho khác thì thêm số.
    #[test]
    fn doi_ten_trong_the() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_ds(vec![kho("k1", "RustFS a"), kho("k2", "Kho B")], Arc::new(KhoBoNho::default()), 640.0);
        h.run();
        h.get_all_by_label("Thao tác khác").next().unwrap().click();
        h.run();
        h.get_by_label("Đổi tên").click();
        h.run();
        h.state_mut().0.doi_ten.as_mut().unwrap().1 = "kho b".into();
        h.run();
        assert!(h.query_by_label("Tên kho mới").is_some());
        h.get_by_label("Lưu").click();
        h.run();
        assert_eq!(h.state().1[0].ten, "kho b (2)");
        assert!(h.state().0.doi && h.state().0.doi_ten.is_none());
    }

    fn cho_kiem_tra(st: &mut TrangThaiKho, ma: &str) -> Result<Option<Vec<String>>, String> {
        let ctx = egui::Context::default();
        let t = std::time::Instant::now();
        loop {
            st.nhan_kiem_tra(&ctx);
            if matches!(st.kiem_tra.get(ma), Some(KiemTra::Xong(_))) {
                let Some(KiemTra::Xong(kq)) = st.kiem_tra.remove(ma) else { unreachable!() };
                return kq;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn kiem_tra_bao_so_bucket_khong_quyen_va_loi_ma_khong_lo_khoa() {
        use crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia;
        let ctx = egui::Context::default();
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIA", "BI-MAT-KHONG-LO").unwrap();
        let mut st = TrangThaiKho::default();
        st.dat_kho(bm);
        let thu = |st: &mut TrangThaiKho, ma: u16, than: &'static str| {
            let m = MayChuGia::chay(Arc::new(move |_, _| (ma, than.to_string())));
            let k = KhoDangNhap { dia_chi: m.dia_chi(), ..kho("k1", "RustFS a") };
            st.bat_dau_kiem_tra(&ctx, &k);
            assert!(matches!(st.kiem_tra.get("k1"), Some(KiemTra::Dang(_))), "đang kiểm tra ngay sau khi bấm");
            cho_kiem_tra(st, "k1")
        };
        let ok = "<ListAllMyBucketsResult><Buckets><Bucket><Name>b</Name></Bucket><Bucket><Name>a</Name></Bucket></Buckets></ListAllMyBucketsResult>";
        assert_eq!(thu(&mut st, 200, ok), Ok(Some(vec!["a".to_string(), "b".to_string()])));
        assert_eq!(thu(&mut st, 403, "<Error><Code>AccessDenied</Code></Error>"), Ok(None));
        let loi = thu(&mut st, 403, "<Error><Code>InvalidAccessKeyId</Code></Error>").unwrap_err();
        assert!(loi.contains("Sai khoá") && !loi.contains("BI-MAT-KHONG-LO"), "{loi}");
    }

    #[test]
    fn kiem_tra_kho_mat_khoa_bao_dang_nhap_lai_va_khong_goi_mang() {
        let mut st = TrangThaiKho::default();
        st.dat_kho(Arc::new(KhoBoNho::default()));
        st.bat_dau_kiem_tra(&egui::Context::default(), &kho("k1", "a"));
        assert!(matches!(st.kiem_tra.get("k1"), Some(KiemTra::Xong(Err(e))) if e.contains("đăng nhập lại")));
    }

    #[test]
    fn kho_mat_khoa_duoc_nhan_ra() {
        let mut st = TrangThaiKho::default();
        st.dat_kho(Arc::new(KhoBoNho::default()));
        assert!(!st.con_khoa(&kho("k1", "a")));
    }

    #[test]
    fn kho_cu_cua_scan_canon_con_khoa_theo_nhom_cu() {
        use crate::chung::luu_tru_s3::kho_dang_nhap::ma_kho_scan_cu;
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_nhom(&*bm, bi_mat::NHOM_SCAN_CANON, LoaiLuuTru::MinIo, "scan-user", "scan-pass").unwrap();
        let mut st = TrangThaiKho::default();
        st.dat_kho(bm.clone());
        let mut ds = vec![kho(&ma_kho_scan_cu(LoaiLuuTru::MinIo), "RustFS cũ")];
        assert!(st.con_khoa(&ds[0].clone()), "khoá đã lưu ở nhóm cũ vẫn đọc được, không hỏi lại");
        st.xoa_kho(&mut ds, "sc-minio");
        assert!(ds.is_empty() && bi_mat::doc_truy_cap_nhom(&*bm, bi_mat::NHOM_SCAN_CANON, LoaiLuuTru::MinIo).is_none(), "xoá kho xoá cả khoá nhóm cũ");
    }
}
