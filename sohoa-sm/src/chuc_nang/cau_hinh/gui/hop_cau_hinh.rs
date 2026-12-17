//! Trạng thái trang Cấu hình (bản nháp, chức năng đang xem, phần gốc để biết thay đổi chưa lưu). Thân từng chức năng
//! ở module con `than_dem` / `than_tach` / `than_muc_luc`; Bóc tách và Xóa ghim vẽ thân trong cây chức năng của mình.
//! Khung trang (sidebar, tiêu đề, cửa sổ) ở `crate::chuc_nang::cau_hinh::gui::khung`.

use eframe::egui::{self, Color32};

use super::thanh_nguong::Mep;
use crate::chung::cau_hinh::{A0Lon, CauHinh, LoaiMa, LoiCauHinh};

const RONG_NUT_CHON: f32 = 36.0;
const VIEN_THUOC: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x9A);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabCauHinh {
    Dem,
    Tach,
    MucLuc,
    BocTach,
    XoaGhim,
    KySo,
    ScanCanon,
    /// Cấu hình chung: phần Giao diện (phông, cỡ chữ, màu, mật độ, hiệu ứng, thu phóng, cửa sổ — chọn là áp và ghi ngay)
    /// rồi phần Dữ liệu ứng dụng (thư mục dữ liệu, xoá cache, dọn dữ liệu cũ). Không có tuỳ chọn chờ Lưu.
    Chung,
    /// Kho đám mây: danh sách kho đã đăng nhập dùng chung cho Bóc tách và Scan Canon.
    KhoDamMay,
}

impl TabCauHinh {
    /// Thứ tự sidebar.
    pub const CHUC_NANG: [TabCauHinh; 7] = [TabCauHinh::Dem, TabCauHinh::Tach, TabCauHinh::MucLuc, TabCauHinh::BocTach, TabCauHinh::XoaGhim, TabCauHinh::KySo, TabCauHinh::ScanCanon];

    pub fn ten(self) -> &'static str {
        match self {
            TabCauHinh::Dem => "Đếm trang A4",
            TabCauHinh::Tach => "Tách văn bản",
            TabCauHinh::MucLuc => "Sinh mục lục",
            TabCauHinh::BocTach => "Bóc tách dữ liệu",
            TabCauHinh::XoaGhim => "Xóa ghim",
            TabCauHinh::KySo => "Ký số",
            TabCauHinh::ScanCanon => "Scan Canon",
            TabCauHinh::Chung => "Cấu hình chung",
            TabCauHinh::KhoDamMay => "Kho đám mây",
        }
    }

    pub fn mo_ta(self) -> &'static str {
        match self {
            TabCauHinh::Dem => "Hệ số quy đổi khổ giấy ra A4 và ranh giới nhận khổ theo cạnh dài.",
            TabCauHinh::Tach => "Tự động nhận dạng khi Phân tích và cách ghi kết quả tách.",
            TabCauHinh::MucLuc => "Nơi ghi và tên file mục lục.",
            TabCauHinh::BocTach => "Nguồn văn bản → mô hình đọc → nơi ghi kết quả.",
            TabCauHinh::XoaGhim => "Nhận diện, xuất file, hiệu năng và hiển thị.",
            TabCauHinh::KySo => "Dấu thời gian, font và nội dung chữ ký, số file ký song song, mã PIN đã lưu.",
            TabCauHinh::ScanCanon => "Hồ sơ quét và ngưỡng dò trang trắng.",
            TabCauHinh::Chung => "Giao diện (phông, cỡ chữ, màu, cửa sổ) và dữ liệu ứng dụng (thư mục dữ liệu, cache, dọn dữ liệu cũ) — dùng chung mọi chức năng.",
            TabCauHinh::KhoDamMay => "Kho RustFS / MinIO, Amazon S3, Google Cloud Storage đã đăng nhập — Bóc tách và Scan Canon dùng chung.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Keo {
    Mep(Mep),
    /// Kéo cả khung: giá trị tại chỗ bắt đầu + 2 ngưỡng lúc đó.
    Khung { v0: f32, t0: f32, n0: f32 },
}

pub struct HopCauHinh {
    pub tab: TabCauHinh,
    pub nhap: CauHinh,
    o_trang: String,
    o_nghi: String,
    o_tin_cay: String,
    keo: Option<Keo>,
    mep_chon: Option<Mep>,
    o_he_so: [String; 8],
    o_a0_he_so: String,
    o_thu: String,
    /// Tay đang kéo / đang chọn trên thước khổ (0..7 ranh giới, 7 = ngưỡng A0).
    keo_tay: Option<usize>,
    tay_chon: Option<usize>,
    /// Thư mục đang mở còn cache phân tích (bật nút Xoá cache); `xoa_cache` = vừa bấm, app xoá rồi cập nhật `co_cache`.
    pub co_cache: bool,
    pub xoa_cache: bool,
    /// Vừa bấm "Dọn dữ liệu cũ" (PDF không thấy lại quá 12 tháng).
    pub don_cu: bool,
    pub bt: crate::chuc_nang::boc_tach::gui::cau_hinh::TabBocTach,
    /// Khoá API / bí mật Bóc tách đang sửa (app nạp vào khi mở, lấy ra khi Lưu; không nằm trong `CauHinh`).
    pub khoa: std::collections::BTreeMap<String, String>,
    /// Tab Xóa ghim: tuỳ chọn thư mục đang mở + việc tải mô hình AI (app nạp vào khi mở, lấy ra khi đóng).
    pub xg: crate::chuc_nang::xoa_ghim::gui::TabXoaGhim,
    /// Kho mã PIN đã lưu (nút "Xoá PIN đã lưu" của tab Ký số); test thay bằng kho trong bộ nhớ.
    pub kho_pin: Box<dyn crate::chuc_nang::ky_so::core::pin::KhoPin>,
    /// Tab Scan Canon: danh sách hồ sơ đang sửa, ô đổi tên, thanh ngưỡng, danh sách máy (app nạp khi mở).
    pub scan: than_scan::TrangThaiScan,
    /// Mục Kho đám mây: hộp đăng nhập / xem kho, kiểm tra kết nối, đổi tên, đăng xuất.
    pub kho: than_kho::TrangThaiKho,
    /// Mục Kho đám mây › Mô hình đọc / Google Sheet: hộp thêm / sửa, dòng hỏi xoá, bộ lọc.
    pub kho_mh: crate::giao_dien::kho_dam_may::mo_hinh::TrangThaiMoHinh,
    pub kho_sheet: crate::giao_dien::kho_dam_may::sheet::TrangThaiSheet,
    /// Trang Dữ liệu ứng dụng (app tạo khi mở Cấu hình; chưa có thì tạo lúc vẽ, không biết thư mục Tách).
    pub du_lieu: Option<super::du_lieu::TrangDuLieu>,
    /// Bản đang dùng (đã lưu) — so với `nhap` để biết chức năng nào còn thay đổi.
    pub goc: CauHinh,
    khoa_goc: std::collections::BTreeMap<String, String>,
    xg_goc: Option<crate::chuc_nang::xoa_ghim::gui::CauHinhThuMuc>,
    /// Tên màn sẽ quay lại ("Quay lại <màn>").
    pub tu: &'static str,
    /// Dạng hiển thị (nhớ trong cấu hình app, đổi là ghi ngay — không qua Lưu).
    pub cua_so_nho: bool,
    pub thu_ds: bool,
    pub doi_giao_dien: bool,
    /// Vừa đổi ở mục Giao diện (`nhap.giao_dien`): app áp vào cấu hình đang dùng và ghi ngay.
    pub doi_gd: bool,
    /// Vừa đổi danh sách kho đám mây: app áp vào cấu hình đang dùng và ghi ngay.
    pub doi_kho: bool,
    /// Bấm lại nút Cấu hình trên menu khi trang đang mở: rời như Quay lại (còn thay đổi chưa lưu thì hỏi).
    pub xin_roi: bool,
    /// Đang hỏi "Lưu thay đổi trước khi quay lại?".
    pub(crate) hoi_roi: bool,
    pub(crate) toast: Option<(String, std::time::Instant)>,
}

/// Khoá có giá trị (ô khoá trống thân Bóc tách tự thêm khi vẽ không tính là thay đổi; app cũng bỏ chúng khi lưu).
/// `cua_kho`: khoá của mô hình / Sheet trong Kho (`mh:`, `sh:`) thuộc mục Kho đám mây; còn lại thuộc Bóc tách.
fn khoa_co_gia_tri(k: &std::collections::BTreeMap<String, String>, cua_kho: bool) -> Vec<(&String, &String)> {
    k.iter().filter(|(t, v)| !v.trim().is_empty() && (t.starts_with("mh:") || t.starts_with("sh:")) == cua_kho).collect()
}

fn so_o(v: f32) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Hệ số giữ đủ f64 (0,1 không thành 0,10000000149).
fn doc_so64(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

fn doc_so(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Đưa các mục Tách PDF về mặc định (giữ phần Đếm và trạng thái giao diện).
pub fn mac_dinh_tach(c: &CauHinh) -> CauHinh {
    let md = CauHinh::default();
    CauHinh {
        quet_trang: md.quet_trang,
        quet_ma: md.quet_ma,
        quet_xoay: md.quet_xoay,
        quet_tach: md.quet_tach,
        tu_nghi_tach: md.tu_nghi_tach,
        nguong_trang: md.nguong_trang,
        nguong_nghi: md.nguong_nghi,
        loai_ma: md.loai_ma,
        ma_index: md.ma_index,
        tin_cay_xoay: md.tin_cay_xoay,
        thu_muc_ra: md.thu_muc_ra,
        mau_ten: md.mau_ten,
        luu_nhan: md.luu_nhan,
        nen: md.nen,
        ..c.clone()
    }
}

/// Mặc định tab Sinh mục lục: chỉ phần kết quả (thư mục ra, mẫu tên, ghi đè); giữ lựa chọn gần nhất (file, mẫu, biến).
pub fn mac_dinh_muc_luc(c: &CauHinh) -> CauHinh {
    let md = crate::chung::cau_hinh::CauHinhMucLuc::default();
    CauHinh { muc_luc: crate::chung::cau_hinh::CauHinhMucLuc { thu_muc_ra: md.thu_muc_ra, mau_ten: md.mau_ten, ghi_de: md.ghi_de, ..c.muc_luc.clone() }, ..c.clone() }
}

/// Đưa các mục Đếm trang A4 về mặc định.
pub fn mac_dinh_dem(c: &CauHinh) -> CauHinh {
    let md = CauHinh::default();
    CauHinh { he_so: md.he_so, ranh_gioi: md.ranh_gioi, a0_lon: md.a0_lon, a0_lon_he_so: md.a0_lon_he_so, a0_nguong_mm: md.a0_nguong_mm, ..c.clone() }
}

/// Dòng ước tốc độ theo tổ hợp loại quét đang bật (cụm ký tự chưa hỗ trợ = như tắt mã). Bool: còn loại trang phải gán tay.
pub fn uoc_toc_do(c: &CauHinh) -> (String, bool) {
    let ma = c.quet_ma && c.loai_ma != LoaiMa::Chu;
    let mut s = match (c.quet_trang, ma) {
        (true, true) => "Quét cả hai: ~120 ms/trang/lõi (100.000 trang ≈ 25 phút trên 8 lõi)",
        (true, false) => "Chỉ trang trắng: nhanh hơn ~3 lần (100.000 trang ≈ 8 phút) · trang index gán tay (I)",
        (false, true) => "Chỉ mã index: gần như không nhanh hơn (đọc mã cần ảnh 150 dpi) · trang trắng gán tay (B)",
        (false, false) => "Không quét: chỉ đọc dung lượng + ảnh nhỏ, vài giây · mọi nhãn gán tay",
    }
    .to_string();
    if c.quet_xoay {
        s += " · chiều trang +~15 ms/trang";
    }
    if c.quet_tach {
        s += " · nghi cắt +~200 ms/trang";
    }
    (s, !c.quet_trang || !ma)
}

impl HopCauHinh {
    pub fn moi(cfg: &CauHinh, tab: TabCauHinh) -> Self {
        let mut h = Self {
            tab,
            nhap: cfg.clone(),
            o_trang: String::new(),
            o_nghi: String::new(),
            o_tin_cay: String::new(),
            keo: None,
            mep_chon: None,
            o_he_so: Default::default(),
            o_a0_he_so: String::new(),
            o_thu: String::new(),
            keo_tay: None,
            tay_chon: None,
            co_cache: false,
            xoa_cache: false,
            don_cu: false,
            bt: crate::chuc_nang::boc_tach::gui::cau_hinh::TabBocTach::moi(&cfg.boc_tach),
            khoa: Default::default(),
            xg: Default::default(),
            kho_pin: crate::chuc_nang::ky_so::core::pin::kho_pin(),
            scan: Default::default(),
            kho: Default::default(),
            kho_mh: Default::default(),
            kho_sheet: Default::default(),
            du_lieu: None,
            goc: cfg.clone(),
            khoa_goc: Default::default(),
            xg_goc: None,
            tu: "",
            cua_so_nho: cfg.ch_cua_so_nho,
            thu_ds: cfg.ch_thu_ds,
            doi_giao_dien: false,
            doi_gd: false,
            doi_kho: false,
            xin_roi: false,
            hoi_roi: false,
            toast: None,
        };
        h.dong_bo_o();
        h
    }

    /// Chốt phần gốc của khoá Bóc tách / tuỳ chọn thư mục Xóa ghim sau khi app nạp vào (gọi ngay sau khi tạo).
    pub fn chot_goc(&mut self) {
        self.khoa_goc = self.khoa.clone();
        self.xg_goc = self.xg.thu_muc.clone();
    }

    /// Chức năng `tab` còn thay đổi chưa lưu.
    pub fn doi(&self, tab: TabCauHinh) -> bool {
        super::phan::khac(tab, &self.nhap, &self.goc)
            || (tab == TabCauHinh::BocTach && khoa_co_gia_tri(&self.khoa, false) != khoa_co_gia_tri(&self.khoa_goc, false))
            || (tab == TabCauHinh::KhoDamMay && khoa_co_gia_tri(&self.khoa, true) != khoa_co_gia_tri(&self.khoa_goc, true))
            || (tab == TabCauHinh::XoaGhim && self.xg.thu_muc != self.xg_goc)
    }

    /// Các chức năng còn thay đổi chưa lưu (thứ tự sidebar).
    pub fn ds_doi(&self) -> Vec<TabCauHinh> {
        TabCauHinh::CHUC_NANG.into_iter().chain([TabCauHinh::KhoDamMay]).filter(|t| self.doi(*t)).collect()
    }

    /// Huỷ mọi thay đổi: nháp = bản đang dùng.
    pub fn huy_thay_doi(&mut self) {
        self.nhap = self.goc.clone();
        self.khoa = self.khoa_goc.clone();
        self.xg.thu_muc = self.xg_goc.clone();
        self.bt = crate::chuc_nang::boc_tach::gui::cau_hinh::TabBocTach::moi(&self.goc.boc_tach);
        self.dong_bo_o();
    }

    /// App đã áp bản `cfg` vừa lưu → thành gốc mới.
    pub fn da_luu(&mut self, cfg: &CauHinh) {
        self.goc = cfg.clone();
        self.chot_goc();
    }

    /// Đưa chức năng đang xem về mặc định (chưa lưu).
    pub fn mac_dinh_tab(&mut self) {
        self.nhap = match self.tab {
            TabCauHinh::Tach => mac_dinh_tach(&self.nhap),
            TabCauHinh::Dem => mac_dinh_dem(&self.nhap),
            TabCauHinh::MucLuc => mac_dinh_muc_luc(&self.nhap),
            TabCauHinh::BocTach => crate::chuc_nang::boc_tach::gui::cau_hinh::mac_dinh(&self.nhap),
            TabCauHinh::XoaGhim => {
                let mut n = self.nhap.clone();
                self.xg.mac_dinh(&mut n.xoa_ghim);
                n
            }
            TabCauHinh::KySo => {
                let mut n = self.nhap.clone();
                n.ky_so.mac_dinh_phan_cau_hinh();
                n
            }
            TabCauHinh::ScanCanon => CauHinh { scan_canon: Default::default(), ..self.nhap.clone() },
            // Cấu hình chung: chỉ phần Giao diện có mặc định, áp ngay (không chờ Lưu), giữ vị trí cửa sổ đã nhớ
            TabCauHinh::Chung => {
                let gd = crate::chung::cau_hinh::CauHinhGiaoDien { cua_so: self.nhap.giao_dien.cua_so, ..Default::default() };
                self.ap_giao_dien(gd);
                return;
            }
            // Danh sách kho đã đăng nhập không có "mặc định": khôi phục sẽ xoá kho của người dùng
            TabCauHinh::KhoDamMay => return,
        };
        self.dong_bo_o();
    }

    #[cfg(test)]
    pub fn dat_o_thu(&mut self, s: &str) {
        self.o_thu = s.into();
    }

    fn dong_bo_o(&mut self) {
        self.o_trang = so_o(self.nhap.nguong_trang);
        self.o_nghi = so_o(self.nhap.nguong_nghi);
        self.o_tin_cay = so_o(self.nhap.tin_cay_xoay);
        self.o_he_so = self.nhap.he_so.map(|h| h.to_string().replace('.', ","));
        self.o_a0_he_so = self.nhap.a0_lon_he_so.to_string().replace('.', ",");
    }

    /// Lỗi hiện tại (gồm ô gõ không ra số) → khoá Lưu.
    pub fn loi(&self) -> Vec<LoiCauHinh> {
        let mut l = self.nhap.kiem_tra();
        if (doc_so(&self.o_trang).is_none() || doc_so(&self.o_nghi).is_none()) && !l.contains(&LoiCauHinh::Nguong) {
            l.push(LoiCauHinh::Nguong);
        }
        if doc_so(&self.o_tin_cay).is_none() && !l.contains(&LoiCauHinh::TinCay) {
            l.push(LoiCauHinh::TinCay);
        }
        for (i, o) in self.o_he_so.iter().enumerate() {
            if doc_so64(o).is_none_or(|v| v <= 0.0) && !l.contains(&LoiCauHinh::HeSo(i)) {
                l.push(LoiCauHinh::HeSo(i));
            }
        }
        // Hệ số cố định chỉ chặn Lưu khi đang chọn
        l.retain(|e| *e != LoiCauHinh::A0LonHeSo || self.nhap.a0_lon == A0Lon::CoDinh);
        if self.nhap.a0_lon == A0Lon::CoDinh && doc_so64(&self.o_a0_he_so).is_none() && !l.contains(&LoiCauHinh::A0LonHeSo) {
            l.push(LoiCauHinh::A0LonHeSo);
        }
        l
    }

    /// Thân chức năng đang xem (trong cột nội dung của trang).
    pub fn ve_than(&mut self, ui: &mut egui::Ui) {
        match self.tab {
            TabCauHinh::Tach => self.tab_tach(ui),
            TabCauHinh::Dem => self.tab_dem(ui),
            TabCauHinh::MucLuc => self.tab_muc_luc(ui),
            TabCauHinh::BocTach => {
                self.bt.ve(ui, &mut self.nhap.boc_tach, &mut self.khoa);
                if std::mem::take(&mut self.bt.sang_kho) {
                    self.tab = TabCauHinh::KhoDamMay;
                }
            }
            TabCauHinh::XoaGhim => self.xg.ve(ui, &mut self.nhap.xoa_ghim),
            TabCauHinh::KySo => self.tab_ky_so(ui),
            TabCauHinh::ScanCanon => {
                self.tab_scan(ui);
                if std::mem::take(&mut self.scan.sang_kho) {
                    self.tab = TabCauHinh::KhoDamMay;
                }
            }
            TabCauHinh::KhoDamMay => self.tab_kho(ui),
            // Phần Giao diện trên, phần Dữ liệu ứng dụng dưới
            TabCauHinh::Chung => {
                use super::du_lieu::ViecDuLieu;
                self.tab_giao_dien(ui);
                let trang = self.du_lieu.get_or_insert_with(|| super::du_lieu::TrangDuLieu::moi(ui.ctx(), crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), None));
                match trang.ve(ui) {
                    ViecDuLieu::XoaCache => self.xoa_cache = true,
                    ViecDuLieu::DonCu => self.don_cu = true,
                    ViecDuLieu::Khong => {}
                }
            }
        }
        // Đăng nhập / đổi tên / xoá kho: danh sách kho (và khoá của nó) lưu ngay, Huỷ bản nháp không làm mất kho
        if std::mem::take(&mut self.kho.doi) | std::mem::take(&mut self.scan.kho_doi) {
            self.ap_kho_ngay();
        }
    }

    /// Danh sách kho trong bản nháp thành bản đang dùng (không đụng phần nháp khác); app ghi cấu hình khi thấy `doi_kho`.
    fn ap_kho_ngay(&mut self) {
        self.goc.boc_tach.kho = self.nhap.boc_tach.kho.clone();
        self.doi_kho = true;
    }
}

mod than_dem;
mod than_giao_dien;
mod than_kho;
mod than_ky_so;
mod than_muc_luc;
pub mod than_scan;
mod than_tach;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_dinh_tach_giu_phan_dem_va_giao_dien() {
        let c = CauHinh { he_so: [1.0; 8], rong_cot_trai: 300.0, nguong_trang: 2.0, mau_ten: "{n}".into(), ..Default::default() };
        let m = mac_dinh_tach(&c);
        assert_eq!((m.he_so, m.rong_cot_trai), ([1.0; 8], 300.0));
        assert_eq!((m.nguong_trang, m.mau_ten.as_str()), (1.0, "{hoso}.{n}"));
    }

    #[test]
    fn mac_dinh_muc_luc_giu_lua_chon_gan_nhat() {
        use crate::chung::cau_hinh::CauHinhMucLuc;
        let c = CauHinh { nguong_trang: 2.0, muc_luc: CauHinhMucLuc { thu_muc_ra: "/ra".into(), mau_ten: "X_{so_ho_so}".into(), ghi_de: false, file: "/a.xlsx".into(), bien: "{}".into(), ..Default::default() }, ..Default::default() };
        let m = mac_dinh_muc_luc(&c);
        assert_eq!((m.muc_luc.thu_muc_ra.as_str(), m.muc_luc.mau_ten.as_str(), m.muc_luc.ghi_de), ("", "MLHS_{so_ho_so}", true));
        assert_eq!((m.muc_luc.file.as_str(), m.muc_luc.bien.as_str(), m.nguong_trang), ("/a.xlsx", "{}", 2.0), "giữ file / biến / tab khác");
        let mut h = HopCauHinh::moi(&CauHinh::default(), TabCauHinh::MucLuc);
        h.nhap.muc_luc.mau_ten = "  ".into();
        assert_eq!(h.loi(), [LoiCauHinh::MauTenMucLuc], "mẫu tên trống → khoá Lưu");
    }

    #[test]
    fn mac_dinh_dem_va_o_he_so_sai() {
        let c = CauHinh { he_so: [2.0; 8], nguong_trang: 2.0, ..Default::default() };
        let m = mac_dinh_dem(&c);
        assert_eq!((m.he_so, m.nguong_trang), (crate::chung::pdf::dem::HE_SO_MAC_DINH, 2.0));
        let mut h = HopCauHinh::moi(&CauHinh::default(), TabCauHinh::Dem);
        assert_eq!(h.o_he_so[5], "0,5");
        h.o_he_so[5] = "x".into();
        assert_eq!(h.loi(), [LoiCauHinh::HeSo(5)]);
        h.o_he_so[5] = "0,5".into();
        // Hệ số cố định < A0 chỉ lỗi khi đang chọn "Hệ số cố định"
        h.nhap.a0_lon_he_so = 10.0;
        assert!(h.loi().is_empty());
        h.nhap.a0_lon = A0Lon::CoDinh;
        assert_eq!(h.loi(), [LoiCauHinh::A0LonHeSo]);
    }

    #[test]
    fn o_go_sai_khoa_luu() {
        let mut h = HopCauHinh::moi(&CauHinh::default(), TabCauHinh::Tach);
        assert!(h.loi().is_empty());
        h.o_trang = "abc".into();
        assert_eq!(h.loi(), [LoiCauHinh::Nguong]);
        h.o_trang = "1,00".into();
        h.nhap.tin_cay_xoay = 0.3;
        assert_eq!(h.loi(), [LoiCauHinh::TinCay]);
    }

    #[test]
    fn uoc_toc_do_theo_to_hop() {
        assert_eq!(uoc_toc_do(&CauHinh::default()), ("Quét cả hai: ~120 ms/trang/lõi (100.000 trang ≈ 25 phút trên 8 lõi) · chiều trang +~15 ms/trang · nghi cắt +~200 ms/trang".to_string(), false));
        let (s, thieu) = uoc_toc_do(&CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() });
        assert!(s.starts_with("Chỉ trang trắng") && thieu);
        assert!(!uoc_toc_do(&CauHinh { loai_ma: LoaiMa::Qr, ..Default::default() }).1, "QR đọc được như Code 128");
        assert!(uoc_toc_do(&CauHinh { loai_ma: LoaiMa::Chu, ..Default::default() }).1, "cụm ký tự chưa hỗ trợ");
    }

    /// Dựng thân một tab trong cột 880 px nền xám như trang Cấu hình.
    fn harness_than(tab: TabCauHinh, cao: f32) -> egui_kittest::Harness<'static, HopCauHinh> {
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(920.0, cao)).build_ui_state(
            move |ui, h: &mut HopCauHinh| {
                if !std::mem::replace(&mut da_cai, true) {
                    crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
                }
                egui::Frame::new().fill(crate::chuc_nang::cau_hinh::gui::NEN_TRANG).inner_margin(egui::Margin::same(20)).show(ui, |ui| {
                    ui.set_width(crate::chuc_nang::cau_hinh::gui::RONG_COT);
                    match h.tab {
                        TabCauHinh::Dem => h.tab_dem(ui),
                        TabCauHinh::Tach => h.tab_tach(ui),
                        TabCauHinh::KySo => h.tab_ky_so(ui),
                        _ => h.tab_muc_luc(ui),
                    }
                });
            },
            HopCauHinh::moi(&CauHinh::default(), tab),
        )
    }

    #[test]
    fn than_dem_co_o_thu_va_ket_qua_theo_ranh_gioi() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_than(TabCauHinh::Dem, 560.0);
        h.state_mut().dat_o_thu("370");
        h.run();
        h.get_by_label("Thử cạnh dài");
        h.get_by_label("Theo diện tích ÷ A4");
        h.get_by_label_contains("Vd trang 1500 × 900 mm");
        assert!(h.state().loi().is_empty());
    }

    #[test]
    fn than_tach_bao_loi_mau_ten_va_giu_nhan() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_than(TabCauHinh::Tach, 640.0);
        h.state_mut().nhap.mau_ten = "{hoso}".into();
        h.run();
        h.get_by_label_contains("Mẫu phải có");
        for nhan in ["Trang trắng", "Mã index", "Chiều trang", "Lưu kết quả", "Tên văn bản", "Lưu nhãn", "Tự động", "Bằng tay (Ctrl+S)"] {
            h.get_by_label(nhan);
        }
    }

    #[test]
    fn than_muc_luc_co_du_dong() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_than(TabCauHinh::MucLuc, 420.0);
        h.run();
        for nhan in ["File kết quả", "Thư mục ra", "Mẫu tên file", "File đã có", "Định dạng", "DOCX", "Kèm PDF", "Ghi đè", "Bỏ qua"] {
            h.get_by_label(nhan);
        }
        h.get_by_label_contains("Vd: MLHS_HS-01.docx");
    }

    #[test]
    fn than_ky_so_co_o_tsa_nut_mac_dinh_va_xoa_pin() {
        use crate::chuc_nang::ky_so::core::cau_hinh::TSA_MAC_DINH;
        use crate::chuc_nang::ky_so::core::pin::{KhoPin, KhoPinBoNho};
        use egui_kittest::kittest::Queryable;
        // Đủ cao để thẻ cuối trang (Mã PIN) nằm trong khung nhìn
        let mut h = harness_than(TabCauHinh::KySo, 1700.0);
        let kho = KhoPinBoNho::default();
        kho.luu("AB12", "123456").unwrap();
        kho.luu("CD34", "654321").unwrap();
        h.state_mut().kho_pin = Box::new(kho);
        h.state_mut().nhap.ky_so.tsa = "http://khac.example.vn/".into();
        h.run();
        for nhan in ["Ghi ra", "Trang ký", "Vị trí dấu", "Áp dụng", "Hiển thị", "Cỡ chữ", "Máy chủ TSA", "Font", "Lý do ký", "Nơi ký", "Số file song song", "Nhớ mã PIN", "Xoá PIN đã lưu"] {
            assert!(h.get_all_by_label(nhan).next().is_some(), "thiếu {nhan}");
        }
        h.get_by_label("Mặc định").click();
        h.run();
        assert_eq!(h.state().nhap.ky_so.tsa, TSA_MAC_DINH, "Mặc định đưa TSA về Ban Cơ yếu");
        h.get_by_label("Xoá PIN đã lưu").click();
        h.run();
        assert!(!h.state().kho_pin.co("AB12") && !h.state().kho_pin.co("CD34"));
        assert!(h.state().toast.as_ref().is_some_and(|(t, _)| t.contains("Đã xoá 2")), "{:?}", h.state().toast);
        // Không còn gì để xoá: báo rõ, không lỗi.
        h.get_by_label("Xoá PIN đã lưu").click();
        h.run();
        assert!(h.state().toast.as_ref().is_some_and(|(t, _)| t.contains("Không có mã PIN")));
    }

    #[test]
    fn tab_ky_so_chi_bao_doi_khi_sua_truong_cua_trang() {
        let mut h = HopCauHinh::moi(&CauHinh::default(), TabCauHinh::KySo);
        assert!(h.ds_doi().is_empty());
        // Trường do màn Ký số ghi (ảnh dấu) không làm tab báo thay đổi.
        h.nhap.ky_so.anh = "/a.png".into();
        assert!(h.ds_doi().is_empty());
        h.nhap.ky_so.ly_do = "Phê duyệt".into();
        assert_eq!(h.ds_doi(), [TabCauHinh::KySo]);
        h.mac_dinh_tab();
        assert!(h.ds_doi().is_empty());
        assert_eq!(h.nhap.ky_so.anh, "/a.png", "Mặc định không đụng phần màn Ký số tự ghi");
        // Nhớ mã PIN và các mặc định khi ký thuộc trang này
        h.nhap.ky_so.nho_pin = false;
        assert_eq!(h.ds_doi(), [TabCauHinh::KySo]);
        h.mac_dinh_tab();
        h.nhap.ky_so.dau_rieng = false;
        assert_eq!(h.ds_doi(), [TabCauHinh::KySo]);
    }

    /// Chụp 3 thân tab ra PNG để so với prototype: `DEMA4_ANH=<thư mục> cargo test --release chup_than_cau_hinh -- --ignored`.
    #[test]
    #[ignore]
    fn chup_than_cau_hinh() {
        let Some(thu_muc) = std::env::var_os("DEMA4_ANH") else { return };
        let thu_muc = std::path::PathBuf::from(thu_muc);
        std::fs::create_dir_all(&thu_muc).unwrap();
        for (ten, tab, cao) in [("dem", TabCauHinh::Dem, 560.0), ("tach", TabCauHinh::Tach, 640.0), ("muc_luc", TabCauHinh::MucLuc, 420.0)] {
            let mut h = harness_than(tab, cao);
            h.run_steps(3);
            h.render().unwrap().save(thu_muc.join(format!("than_{ten}.png"))).unwrap();
        }
    }

    /// Chụp tab Scan Canon (Ổ cứng, MinIO) ra PNG: `DEMA4_ANH=<thư mục> cargo test --release chup_tab_scan -- --ignored`.
    #[test]
    #[ignore = "cần GPU"]
    fn chup_tab_scan() {
        let Some(thu_muc) = std::env::var_os("DEMA4_ANH") else { return };
        let thu_muc = std::path::PathBuf::from(thu_muc);
        std::fs::create_dir_all(&thu_muc).unwrap();
        for (ten, luu) in [("o-cung", r#"{"loai":"OCung","thu_muc":"/Users/ten/Desktop/Scan"}"#), ("minio", r#"{"loai":"MinIo","thu_muc":"/Users/ten/Desktop/Scan","minio":{"endpoint":"http://192.168.1.10:9000","vung":"us-east-1","bucket":"kho","tien_to":"quet/2026"}}"#)] {
            let mut cfg = CauHinh::default();
            cfg.scan_canon.luu_tru_json = luu.into();
            let mut h = harness_scan(cfg);
            h.run_steps(3);
            h.render().unwrap().save(thu_muc.join(format!("cau-hinh-scan-{ten}.png"))).unwrap();
        }
    }

    fn harness_scan(cfg: CauHinh) -> egui_kittest::Harness<'static, HopCauHinh> {
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(1180.0, 1850.0)).build_ui_state(
            move |ui, h: &mut HopCauHinh| {
                if !std::mem::replace(&mut da_cai, true) {
                    crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
                }
                egui::Frame::new().fill(crate::chuc_nang::cau_hinh::gui::NEN_TRANG).inner_margin(egui::Margin::same(16)).show(ui, |ui| h.tab_scan(ui));
            },
            {
                let mut h = HopCauHinh::moi(&cfg, TabCauHinh::ScanCanon);
                h.chot_goc();
                h
            },
        )
    }

    fn cfg_hai_ho_so() -> CauHinh {
        let json = r#"[{"ten":"Màu 300","dpi":300},{"ten":"Đen trắng 300","dpi":300,"mau":"DenTrang"}]"#;
        CauHinh { scan_canon: crate::chung::cau_hinh::CauHinhScanCanon { ho_so_json: json.into(), ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn than_scan_co_cac_the_va_tuy_chon_khong_con_danh_sach_ho_so_hay_thu_muc_thu_hai() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut h = harness_scan(CauHinh::default());
        h.run();
        for nhan in ["Mặc định khi quét", "Nơi lưu", "Đặt tên và chia file", "Trang trắng", "Nâng cao", "Chất lượng JPEG", "Dò trang trắng", "Chỉnh nghiêng", "Tự cắt khổ giấy", "Phát hiện nạp chồng", "Tiền tố tên file", "Mở Bóc tách sau khi lưu"] {
            h.get_by_label(nhan);
        }
        h.get_by_label_contains("không bị bỏ ngay, mà vào tab Nghi trắng");
        h.get_by_role_and_label(Role::ComboBox, "Khổ giấy");
        h.get_by_role_and_label(Role::RadioButton, "Màu");
        h.get_by_role_and_label(Role::RadioButton, "Đen trắng");
        assert!(h.query_by_role_and_label(Role::RadioButton, "Xám").is_none(), "Xám bị ẩn");
        assert!(h.query_by_label("Hồ sơ quét").is_none(), "không còn danh sách hồ sơ");
        for b in ["Thêm", "Nhân bản", "Đổi tên", "Đặt mặc định", "Xoá"] {
            assert!(h.query_by_role_and_label(Role::Button, b).is_none(), "{b}");
        }
        assert_eq!(h.get_all_by_role(Role::TextInput).filter(|n| n.accesskit_node().label().is_some_and(|l| l.contains("Thư mục") && !l.contains("con"))).count(), 1, "đúng một ô thư mục lưu");
        assert!(h.query_by_label("Thư mục đích").is_none() && h.query_by_label("Lưu").is_none(), "không còn thẻ Lưu riêng của hồ sơ");
        assert!(!h.state().doi(TabCauHinh::ScanCanon), "chưa sửa gì thì không có chấm cam");
    }

    #[test]
    fn than_scan_chi_sua_ho_so_mac_dinh_va_giu_nguyen_ho_so_khac() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable;
        use crate::chuc_nang::scan_canon::core::may_quet::Mat;
        let mut cfg = cfg_hai_ho_so();
        cfg.scan_canon.ho_so_chon = 1;
        let mut h = harness_scan(cfg);
        h.run();
        assert_eq!(h.state().scan.ho_so_dang_sua().map(|x| x.ten.as_str()), Some("Đen trắng 300"));
        h.get_by_role_and_label(Role::RadioButton, "Một mặt").click();
        h.run();
        assert!(h.state().doi(TabCauHinh::ScanCanon));
        let ds = crate::chuc_nang::scan_canon::gui::doc_ds_ho_so(&h.state().nhap.scan_canon.ho_so_json);
        assert_eq!((ds.len(), ds[0].mat, ds[1].mat), (2, Mat::HaiMat, Mat::MotMat));
        h.state_mut().huy_thay_doi();
        h.run();
        assert!(!h.state().doi(TabCauHinh::ScanCanon));
        assert_eq!(h.state().scan.ho_so_dang_sua().map(|x| x.mat), Some(Mat::HaiMat), "huỷ: đọc lại từ cấu hình");
    }

    #[test]
    fn than_scan_thu_muc_luu_nam_o_noi_luu_va_khong_ghi_vao_ho_so() {
        use egui::accesskit::Role;
        let mut cfg = CauHinh::default();
        cfg.scan_canon.luu_tru_json = r#"{"loai":"OCung","thu_muc":"/a"}"#.into();
        let mut h = harness_scan(cfg);
        h.run();
        go(&mut h, Role::TextInput, "Thư mục ở máy", "/quet");
        let cfg = &h.state().nhap.scan_canon;
        let thu_muc = CauHinhLuuTru::doc_json(&cfg.luu_tru_json).thu_muc;
        assert!(thu_muc.contains("/quet") && thu_muc != "/a", "{}", cfg.luu_tru_json);
        assert_eq!(cfg.ho_so_json, "", "thư mục không đi vào hồ sơ");
        assert!(h.state().doi(TabCauHinh::ScanCanon));
    }

    #[test]
    fn than_scan_thu_muc_cu_cua_ho_so_chuyen_sang_noi_luu_khi_chua_co() {
        let mut cfg = CauHinh::default();
        cfg.scan_canon.ho_so_json = r#"[{"ten":"Cũ","thu_muc_dich":"/thu/muc/cu"}]"#.into();
        let mut h = harness_scan(cfg.clone());
        h.run();
        assert_eq!(h.state().scan.luu().thu_muc, "/thu/muc/cu");
        assert!(!h.state().doi(TabCauHinh::ScanCanon), "chỉ hiển thị, chưa ghi khi chưa sửa");
        // Nơi lưu đã có thư mục thì thư mục trong hồ sơ cũ bị bỏ qua
        cfg.scan_canon.luu_tru_json = r#"{"loai":"OCung","thu_muc":"/moi"}"#.into();
        let mut h = harness_scan(cfg);
        h.run();
        assert_eq!(h.state().scan.luu().thu_muc, "/moi");
    }

    #[test]
    fn than_scan_khoi_phuc_mac_dinh_ve_ho_so_co_san() {
        let mut h = harness_scan(cfg_hai_ho_so());
        h.run();
        h.state_mut().mac_dinh_tab();
        h.run();
        assert_eq!(h.state().nhap.scan_canon, crate::chung::cau_hinh::CauHinhScanCanon::default());
        assert_eq!(h.state().scan.ho_so_dang_sua().map(|x| x.ten.as_str()), Some("Mặc định"));
        assert_eq!(h.state().nhap.scan_canon.luu_tru_json, "");
    }

    #[test]
    fn than_scan_tuy_chon_may_khong_ho_tro_hien_mo_kem_ghi_chu() {
        use egui_kittest::kittest::Queryable;
        use crate::chuc_nang::scan_canon::core::ho_so::KhaNangMay;
        let mut h = harness_scan(CauHinh::default());
        h.run();
        assert!(h.query_by_label("Máy không hỗ trợ").is_none());
        h.state_mut().scan.dat_kha_nang(KhaNangMay { trung_nap: false, ..Default::default() });
        h.run();
        h.get_by_label("Máy không hỗ trợ");
    }

    use crate::chuc_nang::scan_canon::core::bi_mat::KhoBoNho;
    use crate::chuc_nang::scan_canon::core::luu_tru::{CauHinhLuuTru, LoaiLuuTru};
    use crate::chuc_nang::scan_canon::core::s3::may_chu_gia::MayChuGia;
    use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;

    fn chon_luu_vao(h: &mut egui_kittest::Harness<'static, HopCauHinh>, muc: &str) {
        use egui_kittest::kittest::Queryable;
        let vai_tro = egui::accesskit::Role::ComboBox;
        // Rê chuột tới trước rồi mới bấm (egui xác định đích bấm theo vùng widget của khung hình trước). Chọn xong có thể
        // mở hộp duyệt kho tải nền, bảng vẽ lại liên tục tới khi tải xong: chạy số khung cố định, chờ điều kiện ở `cho_hop`.
        h.get_by_role_and_label(vai_tro, "Lưu vào").hover();
        h.step();
        h.get_by_role_and_label(vai_tro, "Lưu vào").click();
        h.run_steps(3);
        h.get_by_label(muc).hover();
        h.step();
        h.get_by_label(muc).click();
        h.run_steps(3);
    }

    fn go(h: &mut egui_kittest::Harness<'static, HopCauHinh>, vai_tro: egui::accesskit::Role, nhan: &str, chu: &str) {
        use egui_kittest::kittest::Queryable;
        h.get_by_role_and_label(vai_tro, nhan).click();
        h.run();
        h.get_by_role_and_label(vai_tro, nhan).type_text(chu);
        h.run();
    }

    /// Cấu hình có một kho RustFS trỏ vào máy chủ giả (bucket "kho" duy nhất), khoá nằm trong kho bí mật giả.
    fn cfg_co_kho(may_chu: &MayChuGia) -> (CauHinh, std::sync::Arc<KhoBoNho>) {
        let mut cfg = CauHinh::default();
        cfg.boc_tach.kho = vec![KhoDangNhap { ma: "k1".into(), ten: "RustFS thu".into(), loai: LoaiLuuTru::MinIo, dia_chi: may_chu.dia_chi(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }];
        let kho = std::sync::Arc::new(KhoBoNho::default());
        crate::chung::luu_tru_s3::bi_mat::luu_truy_cap_ma(&*kho, "k1", "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
        (cfg, kho)
    }

    fn may_chu_mot_bucket() -> MayChuGia {
        MayChuGia::chay(std::sync::Arc::new(|y, _| {
            if y.phuong_thuc != "GET" {
                (200, String::new())
            } else if y.duong_dan == "/" {
                (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into())
            } else {
                (200, "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>".into())
            }
        }))
    }

    fn cho_hop(h: &mut egui_kittest::Harness<'static, HopCauHinh>, dk: impl Fn(&HopCauHinh) -> bool) {
        let het = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !dk(h.state()) {
            assert!(std::time::Instant::now() < het, "hết thời gian chờ");
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.step();
    }

    #[test]
    fn than_scan_noi_luu_la_o_cung_hoac_kho_chung_chon_thu_muc_tren_kho_bang_hop() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::Queryable;
        let may_chu = may_chu_mot_bucket();
        let (cfg, kho) = cfg_co_kho(&may_chu);
        let mut h = harness_scan(cfg);
        h.state_mut().scan.dat_kho(kho);
        h.run();
        let co = |h: &egui_kittest::Harness<'static, HopCauHinh>, nhan: &str| h.query_by_label(nhan).is_some();
        for nhan in ["Địa chỉ máy chủ", "Vùng (region)", "Bucket", "Khoá truy cập (Access key)", "Kiểm tra kết nối"] {
            assert!(!co(&h, nhan), "form khai địa chỉ / bucket / khoá không còn: {nhan}");
        }
        assert!(co(&h, "Thư mục ở máy") && !co(&h, "Thư mục trên kho"), "ổ cứng: chỉ thư mục ở máy");
        // Chọn kho đã đăng nhập: mở hộp chọn nơi lưu; xác nhận thì ghi vào bản nháp
        chon_luu_vao(&mut h, "RustFS thu");
        assert_eq!(h.state().scan.ten_hop(), "noi_luu");
        assert_eq!(h.state().scan.luu().loai, LoaiLuuTru::OCung, "chưa xác nhận thì chưa đổi");
        cho_hop(&mut h, |h| h.scan.hop_san_sang());
        h.get_by_role_and_label(Role::Button, "Lưu vào thư mục này").click();
        cho_hop(&mut h, |h| h.scan.ten_hop().is_empty());
        let cfg = &h.state().nhap.scan_canon;
        let luu = CauHinhLuuTru::doc_json(&cfg.luu_tru_json);
        assert_eq!((luu.loai, luu.kho_ma.as_str(), luu.vi_tri.bucket.as_str()), (LoaiLuuTru::MinIo, "k1", "kho"));
        assert!(!cfg.luu_tru_json.contains("SECRET-KHONG-DUOC-LO") && !cfg.luu_tru_json.contains("AKIAEXAMPLE"), "khoá không vào cấu hình");
        assert!(h.state().doi(TabCauHinh::ScanCanon));
        assert!(!h.state().doi(TabCauHinh::KhoDamMay), "chọn nơi lưu không đụng danh sách kho");
        h.run();
        assert!(co(&h, "Thư mục trên kho") && co(&h, "s3://kho"), "hiện s3://bucket/thư-mục");
        h.get_by_role_and_label(Role::Button, "Chọn thư mục…");
        // Quản lý kho: chuyển sang mục Kho đám mây
        h.get_by_role_and_label(Role::Button, "Quản lý kho…").click();
        h.run();
        assert!(h.state().scan.sang_kho);
        // Về Ổ cứng
        chon_luu_vao(&mut h, "Ổ cứng");
        assert!(!co(&h, "Thư mục trên kho") && co(&h, "Thư mục ở máy"));
        assert_eq!(CauHinhLuuTru::doc_json(&h.state().nhap.scan_canon.luu_tru_json).loai, LoaiLuuTru::OCung);
        // "+ Đăng nhập kho…" mở hộp đăng nhập
        chon_luu_vao(&mut h, "+ Đăng nhập kho…");
        assert_eq!(h.state().scan.ten_hop(), "dang_nhap");
        assert!(h.query_all_by_label("Access key").count() >= 1, "hộp đăng nhập hiện ra");
    }

    #[test]
    fn than_scan_kho_da_dang_xuat_thi_hien_ro_va_khong_the_chon_thu_muc() {
        use egui_kittest::kittest::Queryable;
        let mut cfg = CauHinh::default();
        cfg.scan_canon.luu_tru_json = CauHinhLuuTru { loai: LoaiLuuTru::MinIo, kho_ma: "da-xoa".into(), ..Default::default() }.ghi_json();
        let mut h = harness_scan(cfg);
        h.run();
        h.get_by_label("Kho này đã đăng xuất");
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, "Chọn thư mục…").is_none());
    }
}
