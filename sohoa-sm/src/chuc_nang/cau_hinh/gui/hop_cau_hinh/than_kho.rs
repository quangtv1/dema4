//! Cấu hình › Kho đám mây: danh sách kho đã đăng nhập dùng chung cho cả ứng dụng (Bóc tách lấy văn bản và đẩy kết quả,
//! Scan Canon lưu PDF), chia nhóm theo loại ("RustFS / MinIO (2)", "Amazon S3 (1)"…). Mỗi kho là một thẻ hai dòng: biểu
//! tượng loại + tên (bấm vào để sửa: hộp đăng nhập điền sẵn), cột Thông tin = thư mục sẽ đọc (rê chuột xem đủ), trạng thái
//! kết nối ("Sẵn sàng" / "Lỗi kết nối" / "Chưa kiểm tra" / "Chưa có khoá"), cột Hành động: link "Kết nối" (có khoá:
//! kiểm tra rồi mở kho; chưa có: hộp nhập khoá) và icon xoá (popup hỏi lại). Đổi tên, bỏ nhớ khoá ở hộp sửa. Kèm
//! "+ Đăng nhập kho…". Mọi thay đổi danh sách kho lưu vào cấu hình ngay (không chờ nút Lưu: khoá đã nằm ở kho khoá nên
//! kho không được mất khi Huỷ bản nháp). Phần không bí mật nằm trong cấu hình; khoá truy cập chỉ ở kho khoá của app — không
//! vào file cấu hình, log hay thông báo lỗi.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, RichText};

use super::super::the_tuy_bien;
use super::HopCauHinh;
use crate::chung::luu_tru_s3::bi_mat::{self, KhoBiMat};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, TrangThaiKhoa};
use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
use crate::chung::luu_tru_s3::s3::LoiS3;
use crate::giao_dien::{hang_ds as hd, rh};
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::duyet::{HopDuyet, KetQuaDuyet};

enum Viec {
    /// Bấm icon xoá: mở popup hỏi lại.
    HoiXoa(String),
    /// Kiểm tra kết nối rồi mở duyệt kho.
    Dung(KhoDangNhap),
    /// Mở hộp đăng nhập điền sẵn (sửa tên, nhập lại khoá, bỏ nhớ khoá).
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
            match h.ve(ctx) {
                KetQuaDuyet::Mo => self.duyet = Some(h),
                // Lưu: thư mục vừa mở thành thư mục của kho (lần mở sau vào thẳng đây)
                KetQuaDuyet::Chon(nk) => {
                    if let Some(x) = ds.iter_mut().find(|x| x.ma == nk.ma_kho) {
                        x.lan_cuoi = Some(nk.vi_tri());
                        self.doi = true;
                    }
                }
                _ => {}
            }
        }
    }
}

impl HopCauHinh {
    pub(super) fn tab_kho(&mut self, ui: &mut egui::Ui) {
        let ds = &mut self.nhap.boc_tach.kho;
        ve(ui, &mut self.kho, ds);
        // Mô hình đọc + Tài khoản Google: qua bản nháp, bấm Lưu mới ghi (khác danh sách kho lưu trữ lưu ngay)
        ui.add_space(super::super::KHE_THE);
        crate::giao_dien::kho_dam_may::mo_hinh::ve_the(ui, &mut self.kho_mh, &mut self.nhap.boc_tach, &mut self.khoa);
        ui.add_space(super::super::KHE_THE);
        crate::giao_dien::kho_dam_may::sheet::ve_the(ui, &mut self.kho_sheet, &mut self.nhap.boc_tach, &mut self.khoa);
    }
}

/// Thân mục Kho đám mây: thẻ "Kho lưu trữ (n)" — mỗi kho một dòng (icon loại, tên + mô tả, thư mục sẽ đọc, trạng thái
/// kết nối, Kết nối · xoá), kho cùng loại đứng liền nhau.
pub fn ve(ui: &mut egui::Ui, st: &mut TrangThaiKho, ds_kho: &mut Vec<KhoDangNhap>) {
    st.nhan_kiem_tra(ui.ctx());
    st.ve_hop(ui.ctx(), ds_kho);
    // Đọc trạng thái khoá (một lần mỗi kho) trước khi vẽ: kho cũ chưa có gợi ý khoá được điền lúc này
    let tt: HashMap<String, TrangThaiKhoa> = ds_kho.iter_mut().map(|k| (k.ma.clone(), st.trang_thai(k))).collect();
    let mut dang_nhap = false;
    let tong = ds_kho.len();
    let ranh = st.dang_nhap.is_none();
    the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Kho lưu trữ").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new(format!("({tong})")).font(rh::chu(13.0)).color(rh::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                dang_nhap = hd::pill(ui, "Đăng nhập kho", Some("pf_cong"), false, hd::KieuPill::VienXanh, true, ranh)
                    .on_hover_text("Dùng chung cho cả ứng dụng: Bóc tách lấy văn bản từ kho; Scan Canon tải PDF lên kho")
                    .clicked();
            });
        },
        |ui| {
            if ds_kho.is_empty() {
                hd::trong(ui, "Chưa đăng nhập kho nào — bấm Đăng nhập kho.");
            }
            let ds: Vec<KhoDangNhap> = ds_kho.clone();
            if !ds_kho.is_empty() {
                hd::dau_cot(ui, &COT_KHO);
            }
            let mut viec = None;
            let mut dau = true;
            for (_, nhom) in kdn::nhom_theo_loai(&ds) {
                for k in nhom {
                    let t = tt.get(&k.ma).copied().unwrap_or(TrangThaiKhoa::Chua);
                    the_kho(ui, st, k, t, dau, &mut viec);
                    dau = false;
                }
            }
            match viec {
                Some(Viec::HoiXoa(ma)) => st.xac_nhan_xoa = Some(ma),
                Some(Viec::Dung(k)) => {
                    st.dung_cho = Some(k.clone());
                    st.bat_dau_kiem_tra(ui.ctx(), &k);
                }
                Some(Viec::KetNoi(ma)) => st.mo_ket_noi(ds_kho, &ma),
                None => {}
            }
            match &st.thong_bao {
                Some(Ok(c)) => dong_thong_bao(ui, c, hd::CHU_OK),
                Some(Err(c)) => dong_thong_bao(ui, c, hd::CHU_LOI),
                None => {}
            }
            ui.add_space(4.0);
        },
    );
    // Xoá kho: popup xác nhận
    if let Some(ma) = st.xac_nhan_xoa.clone() {
        let ten = ds_kho.iter().find(|k| k.ma == ma).map_or_else(|| ma.clone(), |k| k.ten.clone());
        match crate::giao_dien::kho_dam_may::xac_nhan_xoa(ui.ctx(), "Xoá kho", &format!("Xoá kho {ten} và khoá đã lưu?")) {
            Some(true) => {
                st.xac_nhan_xoa = None;
                st.xoa_kho(ds_kho, &ma);
            }
            Some(false) => st.xac_nhan_xoa = None,
            None => {}
        }
    }
    if dang_nhap {
        st.mo_dang_nhap();
    }
}

/// Cột bảng Kho lưu trữ: icon · tên · thông tin (thư mục sẽ đọc) · trạng thái · hành động.
const COT_KHO: [hd::Cot; 5] = [hd::cot(32.0, true, ""), hd::cot_gian("Tên"), hd::cot(200.0, false, "Thông tin"), hd::cot(140.0, false, "Trạng thái"), hd::cot(100.0, false, "Hành động")];

/// Icon ô vuông theo loại kho: Google Cloud = đám mây, kho S3 / MinIO = máy chủ.
fn icon_kho(loai: LoaiLuuTru) -> &'static str {
    match loai {
        LoaiLuuTru::Gcs => "pf_kho",
        _ => "pf_may",
    }
}

/// Một dòng kho, dưới là ô đổi tên / dòng hỏi xoá nếu đang mở, rồi kết quả kiểm tra kết nối.
fn the_kho(ui: &mut egui::Ui, st: &mut TrangThaiKho, k: &KhoDangNhap, tt: TrangThaiKhoa, dau: bool, viec: &mut Option<Viec>) {
    let dang_kt = matches!(st.kiem_tra.get(&k.ma), Some(KiemTra::Dang(_)));
    let hop_ranh = st.duyet.is_none() && st.dang_nhap.is_none();
    let cot = COT_KHO;
    // Thư mục sẽ đọc: thư mục duyệt lần trước của kho (bucket/thư-mục)
    let thong_tin = k.lan_cuoi.as_ref().filter(|v| !v.bucket.trim().is_empty()).map(|v| {
        let tt = v.tien_to.trim().trim_end_matches('/');
        if tt.is_empty() { v.bucket.trim().to_string() } else { format!("{}/{tt}", v.bucket.trim()) }
    });
    hd::dong(ui, &cot, dau, |c, ui| match c {
        // Bấm icon / tên = mở sửa (nhập lại khoá, đổi tên trong hộp)
        0 => {
            hd::o_icon_xam(ui, icon_kho(k.loai));
            if hop_ranh && hd::bam_sua(ui, ui.min_rect(), ("kho_ic", &k.ma), "Sửa kho") {
                *viec = Some(Viec::KetNoi(k.ma.clone()));
            }
        }
        1 => {
            let r = hd::ten2(ui, &k.ten, &k.mo_ta_ngan(None), None, false);
            if hop_ranh && hd::bam_sua(ui, r.rect, ("kho_ten", &k.ma), "Sửa kho") {
                *viec = Some(Viec::KetNoi(k.ma.clone()));
            }
        }
        2 => match &thong_tin {
            Some(t) => {
                hd::chu(ui, t, rh::CHU_VUA).on_hover_text(t);
            }
            None => {
                hd::chu(ui, "Chưa chọn thư mục", rh::CHU_PHU);
            }
        },
        3 => match st.kiem_tra.get(&k.ma) {
            Some(KiemTra::Dang(_)) => {
                hd::cham(ui, "Đang kiểm tra…", None);
            }
            Some(KiemTra::Xong(Ok(d))) => {
                hd::cham(ui, "Sẵn sàng", Some(true)).on_hover_text(kdn::tom_tat_ket_noi(d.as_deref()));
            }
            Some(KiemTra::Xong(Err(e))) => {
                hd::cham(ui, "Lỗi kết nối", Some(false)).on_hover_text(e);
            }
            None if tt.co() => {
                hd::cham(ui, "Chưa kiểm tra", None).on_hover_text(tt.nhan());
            }
            None => {
                hd::cham(ui, "Chưa có khoá", None);
            }
        },
        _ => {
            // Hành động: Kết nối (có khoá: kiểm tra rồi mở kho; chưa có: hộp nhập khoá) · xoá
            let bam = hop_ranh && !dang_kt && hd::link(ui, "Kết nối").on_hover_text(if tt.co() { "Kiểm tra kết nối rồi mở kho (xem thư mục và file)" } else { "Nhập khoá truy cập của kho này" }).clicked();
            if bam {
                *viec = Some(if tt.co() { Viec::Dung(k.clone()) } else { Viec::KetNoi(k.ma.clone()) });
            }
            if hd::nut_ic(ui, "pf_rac", "Xoá kho", true).clicked() {
                *viec = Some(Viec::HoiXoa(k.ma.clone()));
            }
        }
    });
    if let Some(KiemTra::Xong(Err(e))) = st.kiem_tra.get(&k.ma) {
        dong_thong_bao(ui, e, hd::CHU_LOI);
    }
}

fn dong_thong_bao(ui: &mut egui::Ui, chu: &str, mau: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_space(46.0);
        ui.add(egui::Label::new(RichText::new(chu).font(rh::chu(12.5)).color(mau)).wrap());
    });
    ui.add_space(6.0);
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
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            ve(ui, st, ds);
        }, (st, ds))
    }

    /// Kho cùng loại đứng liền nhau; cột Hành động: Kết nối + icon xoá, không còn menu "⋯"; chữ dài không đè lên nút.
    #[test]
    fn danh_sach_xep_theo_loai_nut_chinh_va_chu_dai_khong_de_len_nut() {
        use egui_kittest::kittest::Queryable;
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIAEXAMPLE", "BI-MAT").unwrap();
        let dai = "Kho lưu trữ số hoá của phòng lưu trữ tầng ba toà nhà A rất dài";
        let s3 = KhoDangNhap { loai: LoaiLuuTru::S3, dia_chi: String::new(), ..kho("k3", "Amazon S3 · …7XQ2") };
        let mut h = harness_ds(vec![s3, kho("k1", "RustFS a"), kho("k2", dai)], bm, 900.0);
        h.run();
        assert!(h.query_by_label("Chưa kiểm tra").is_some(), "kho có khoá chưa kiểm tra");
        assert_eq!(h.query_all_by_label("Kết nối").count(), 3, "mỗi kho một link Kết nối");
        assert_eq!(h.query_all_by_label("Xoá kho").count(), 3, "icon xoá ở từng dòng");
        assert_eq!(h.query_all_by_label("Thao tác khác").count(), 0, "không còn menu ⋯");
        // Kho RustFS / MinIO đứng trước Amazon S3 dù S3 đăng nhập trước
        assert!(h.get_by_label("RustFS a").rect().top() < h.get_by_label("Amazon S3 · …7XQ2").rect().top());
        // Tên dài bị cắt trước cột nút
        let nut_trai = h.query_all_by_label("Kết nối").map(|n| n.rect().left()).fold(f32::INFINITY, f32::min);
        let ten = h.get_by_label(dai).rect().right();
        assert!(ten > 0.0 && ten <= nut_trai, "tên dài ({ten}) phải dừng trước nút ({nut_trai})");
    }

    /// Icon xoá chỉ mở popup hỏi lại; Huỷ giữ kho, Xoá mới xoá kho và khoá.
    #[test]
    fn xoa_kho_phai_xac_nhan() {
        use egui_kittest::kittest::Queryable;
        let bm = Arc::new(KhoBoNho::default());
        bi_mat::luu_truy_cap_ma(&*bm, "k1", "AKIAEXAMPLE", "BI-MAT").unwrap();
        let mut h = harness_ds(vec![kho("k1", "RustFS a")], bm.clone(), 900.0);
        h.run();
        let chon_xoa = |h: &mut egui_kittest::Harness<'static, TrangThaiThu>| {
            h.get_by_label("Xoá kho").click();
            h.run();
            h.run();
        };
        chon_xoa(&mut h);
        assert_eq!(h.state().1.len(), 1, "chưa xác nhận thì chưa xoá");
        assert!(h.query_by_label("Xoá kho RustFS a và khoá đã lưu?").is_some(), "popup hỏi lại");
        h.get_by_label("Huỷ").click();
        h.run();
        h.run();
        assert!(h.query_by_label("Xoá kho RustFS a và khoá đã lưu?").is_none() && h.state().1.len() == 1);
        chon_xoa(&mut h);
        h.get_by_label("Xoá").click();
        h.run();
        h.run();
        assert!(h.state().1.is_empty() && h.state().0.doi, "xác nhận rồi mới xoá, lưu ngay");
        assert!(bi_mat::doc_truy_cap_ma(&*bm, "k1").is_none(), "khoá cũng đã xoá");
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
