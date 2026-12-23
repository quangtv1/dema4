//! Cấu hình người dùng `.sohoa-sm.cfg` (file ẩn; dạng `khoá=giá trị`, mỗi dòng 1 khoá): hệ số quy A4, ranh giới khổ,
//! tuỳ chọn Tách PDF và trạng thái giao diện.
//!
//! Đặt trong thư mục người dùng của app (`%LOCALAPPDATA%\sohoa-sm\`, macOS `~/Library/Application Support/sohoa-sm/`),
//! không phụ thuộc chỗ đặt file chạy. Khoá thiếu / sai → giá trị mặc định, không báo lỗi.

use crate::chuc_nang::boc_tach::core::mo_hinh::NhaCungCap;
use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
use crate::chung::pdf::dem::HE_SO_MAC_DINH;
use crate::chuc_nang::tach_van_ban::core::tach::MAU_TEN_MAC_DINH;
use std::path::{Path, PathBuf};

/// Cùng tên ứng dụng, ẩn: dấu chấm đầu (macOS / Linux) + thuộc tính Hidden khi ghi (Windows).
pub const TEN_FILE: &str = ".sohoa-sm.cfg";
/// Ranh giới khổ mặc định (mm, cạnh dài): điểm giữa 2 khổ liền kề A0|A1 … A6|A7.
pub const RANH_GIOI_MAC_DINH: [f64; 7] = [1015.0, 717.5, 507.0, 358.5, 253.5, 179.0, 126.5];
/// Cạnh dài chuẩn (mm) A0 … A7.
pub const CANH_CHUAN_MM: [f64; 8] = [1189.0, 841.0, 594.0, 420.0, 297.0, 210.0, 148.0, 105.0];
/// Trang A0 dài hơn mức này (mm) quy A4 theo cách chọn ở `a0_lon`.
pub const A0_NGUONG_MAC_DINH: f64 = 1399.0;
pub const A0_NGUONG_KHOANG: (f64, f64) = (1189.0, 2500.0);
/// Các mức độ phân giải Phân tích cho chọn; mặc định 150 (đọc mã + hướng ổn định).
pub const DPI_PHAN_TICH: [u32; 3] = [72, 100, 150];
pub const DPI_PHAN_TICH_MAC_DINH: u32 = 150;
pub const TIN_CAY_KHOANG: (f32, f32) = (0.50, 0.95);
/// Số nấc cỡ ảnh lưới (xem `gui_tach::NAC_ANH`).
pub const SO_NAC_ANH: u8 = 12;
/// Nấc mặc định: 110 px = 26 %.
pub const NAC_ANH_MAC_DINH: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A0Lon {
    /// Diện tích thật ÷ A4, không thấp hơn hệ số A0 (cách tính từ trước tới nay).
    DienTich,
    /// Hệ số cố định `a0_lon_he_so`.
    CoDinh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiMa {
    Code128,
    /// Mã QR: nội dung khớp mã index như Code 128.
    Qr,
    /// Giữ chỗ: chưa hỗ trợ đọc.
    Chu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuuNhan {
    TuDong,
    BangTay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheDoVb {
    Luoi,
    MotTrang,
    HaiTrang,
}

/// Mẫu giao diện chọn ở Cấu hình › Giao diện. Red Hat Console là mặc định; Cổ điển là giao diện bản 2.11 trở về trước
/// (tông xám trắng, khối sát nhau, menu sáng).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MauGiaoDien {
    #[default]
    RedHat,
    CoDien,
}

/// Phông chữ chọn được (tên lưu ở cấu hình); rỗng = mặc định theo mẫu.
pub const DS_PHONG: [&str; 6] = ["Red Hat Text", "Consolas", "Google Sans Flex", "Segoe UI", "Roboto", "Arial"];
/// Cỡ chữ chọn được (px): Nhỏ / Vừa / Lớn / Rất lớn — mỗi bậc 2 px (~14 %) để nhìn ra khác biệt.
pub const DS_CO_CHU: [u8; 4] = [12, 14, 16, 18];
/// Bo góc tấm chọn được (px): Tròn / Vừa / Vuông. Chỉ áp cho Red Hat Console (Cổ điển luôn góc vuông).
pub const DS_BO_TAM: [u8; 3] = [16, 8, 0];
pub const CO_CHU_MAC_DINH: u8 = 14;
/// Số màu nhấn (0 = Xanh dương mặc định).
pub const SO_MAU_NHAN: u8 = 6;
/// Mức thu phóng giao diện chọn được (%).
pub const DS_THU_PHONG: [u16; 5] = [90, 100, 110, 125, 150];
/// Khoảng thu phóng chấp nhận khi đọc file (Ctrl +/− đi qua các mức ngoài `DS_THU_PHONG`).
pub const THU_PHONG_TOI_THIEU: u16 = 50;
pub const THU_PHONG_TOI_DA: u16 = 300;
/// Cỡ cửa sổ nhỏ nhất khi khôi phục kích thước đã nhớ (khớp cỡ tối thiểu của cửa sổ chính).
pub const CUA_SO_TOI_THIEU: (f32, f32) = (800.0, 420.0);

/// Vị trí + kích thước cửa sổ chính lần trước (điểm logic, chưa nhân thu phóng giao diện): x, y, rộng, cao.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CuaSoNho {
    pub x: f32,
    pub y: f32,
    pub rong: f32,
    pub cao: f32,
}

impl CuaSoNho {
    /// Còn hợp lý để mở lại: số hữu hạn, đủ lớn, không quá khổ, vị trí không lệch xa mọi màn hình thường gặp.
    pub fn hop_le(&self) -> bool {
        let ok = |v: f32| v.is_finite();
        ok(self.x) && ok(self.y) && ok(self.rong) && ok(self.cao)
            && (CUA_SO_TOI_THIEU.0..=16_000.0).contains(&self.rong)
            && (CUA_SO_TOI_THIEU.1..=16_000.0).contains(&self.cao)
            && (-16_000.0..=16_000.0).contains(&self.x)
            && (-16_000.0..=16_000.0).contains(&self.y)
            // Thanh tiêu đề phải còn với tới được: không nằm trên mép màn hình, và còn một mảng đủ rộng ở trong khoảng x
            && self.y >= -20.0
            && self.x + self.rong >= 120.0
    }
}

/// Giao diện: mẫu, phông, cỡ chữ, màu, mật độ, hiệu ứng, thu phóng, cửa sổ. Chọn là áp và ghi ngay (không qua nút Lưu).
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhGiaoDien {
    pub mau: MauGiaoDien,
    /// Tên phông trong `DS_PHONG`; rỗng = mặc định theo mẫu (Red Hat → Red Hat Text, Cổ điển → Google Sans Flex).
    pub phong: String,
    /// Cỡ chữ cơ sở (px) trong `DS_CO_CHU`.
    pub co_chu: u8,
    /// Chỉ số màu nhấn 0..SO_MAU_NHAN.
    pub mau_nhan: u8,
    /// Mỗi chức năng một màu; tắt thì icon, nhãn menu, mục đang chọn về một màu xám.
    pub mau_chuc_nang: bool,
    /// Bo góc tấm (px) trong `DS_BO_TAM`.
    pub bo_tam: u8,
    /// Mật độ Gọn (false = Thoáng).
    pub gon: bool,
    /// Hiệu ứng khi rê chuột (nước dâng, chuyển động).
    pub hieu_ung: bool,
    /// Thu phóng giao diện (%): thường là một mức của `DS_THU_PHONG`, Ctrl +/− có thể đặt mức khác.
    pub thu_phong: u16,
    /// Mở lại app giữ kích thước + vị trí cửa sổ lần trước.
    pub nho_cua_so: bool,
    pub cua_so: Option<CuaSoNho>,
}

impl Default for CauHinhGiaoDien {
    fn default() -> Self {
        Self { mau: MauGiaoDien::RedHat, phong: String::new(), co_chu: CO_CHU_MAC_DINH, mau_nhan: 0, mau_chuc_nang: true, bo_tam: 16, gon: false, hieu_ung: true, thu_phong: 100, nho_cua_so: false, cua_so: None }
    }
}

impl CauHinhGiaoDien {
    /// Đọc 1 khoá `gd_*` (đã bỏ tiền tố `gd_`); khoá lạ hoặc giá trị sai thì bỏ qua.
    fn doc_khoa(&mut self, k: &str, v: &str) {
        let bool_ = || match v {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        match k {
            "mau" => match v {
                "red_hat" => self.mau = MauGiaoDien::RedHat,
                "co_dien" => self.mau = MauGiaoDien::CoDien,
                _ => {}
            },
            "phong" => {
                if let Some(p) = DS_PHONG.iter().find(|p| p.eq_ignore_ascii_case(v)) {
                    self.phong = (*p).to_string();
                }
            }
            // Cỡ ngoài thang (vd bậc 13 / 15 của bản thử) → bậc gần nhất
            "co_chu" => self.co_chu = v.parse::<u8>().ok().filter(|c| (11..=19).contains(c)).map(|c| {
                // bậc gần nhất; cách đều hai bậc thì lấy bậc xa cỡ Vừa hơn (13 → 12, 15 → 16)
                let (c, vua) = (i16::from(c), i16::from(CO_CHU_MAC_DINH));
                *DS_CO_CHU.iter().min_by_key(|d| { let d = i16::from(**d); (d - c).abs() * 2 + i16::from((d - vua).abs() < (c - vua).abs()) }).unwrap()
            }).unwrap_or(self.co_chu),
            "bo_tam" => self.bo_tam = v.parse::<u8>().ok().filter(|b| DS_BO_TAM.contains(b)).unwrap_or(self.bo_tam),
            "mau_nhan" => self.mau_nhan = v.parse::<u8>().ok().filter(|m| *m < SO_MAU_NHAN).unwrap_or(self.mau_nhan),
            "mau_cn" => self.mau_chuc_nang = bool_().unwrap_or(self.mau_chuc_nang),
            "gon" => self.gon = bool_().unwrap_or(self.gon),
            "hieu_ung" => self.hieu_ung = bool_().unwrap_or(self.hieu_ung),
            "thu_phong" => self.thu_phong = v.parse::<u16>().ok().filter(|t| (THU_PHONG_TOI_THIEU..=THU_PHONG_TOI_DA).contains(t)).unwrap_or(self.thu_phong),
            "nho_cua_so" => self.nho_cua_so = bool_().unwrap_or(self.nho_cua_so),
            "cua_so" => {
                let so: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
                if let [x, y, rong, cao] = so[..] {
                    self.cua_so = Some(CuaSoNho { x, y, rong, cao }).filter(CuaSoNho::hop_le);
                }
            }
            _ => {}
        }
    }

    /// Ghi các khoá khác mặc định (mặc định thì không ghi: file cũ và file mới giống nhau).
    fn ghi_khoa(&self) -> String {
        let md = Self::default();
        let bool_ = |b: bool| if b { "1" } else { "0" };
        let mut s = String::new();
        if self.mau != md.mau {
            s += "gd_mau=co_dien\n";
        }
        if !self.phong.is_empty() {
            s += &format!("gd_phong={}\n", self.phong);
        }
        if self.co_chu != md.co_chu {
            s += &format!("gd_co_chu={}\n", self.co_chu);
        }
        if self.mau_nhan != md.mau_nhan {
            s += &format!("gd_mau_nhan={}\n", self.mau_nhan);
        }
        if self.bo_tam != md.bo_tam {
            s += &format!("gd_bo_tam={}\n", self.bo_tam);
        }
        if self.mau_chuc_nang != md.mau_chuc_nang {
            s += &format!("gd_mau_cn={}\n", bool_(self.mau_chuc_nang));
        }
        if self.gon != md.gon {
            s += &format!("gd_gon={}\n", bool_(self.gon));
        }
        if self.hieu_ung != md.hieu_ung {
            s += &format!("gd_hieu_ung={}\n", bool_(self.hieu_ung));
        }
        if self.thu_phong != md.thu_phong {
            s += &format!("gd_thu_phong={}\n", self.thu_phong);
        }
        if self.nho_cua_so {
            s += "gd_nho_cua_so=1\n";
            if let Some(c) = self.cua_so.filter(CuaSoNho::hop_le) {
                s += &format!("gd_cua_so={},{},{},{}\n", c.x.round(), c.y.round(), c.rong.round(), c.cao.round());
            }
        }
        s
    }
}

/// Từ khoá Nghi cắt mặc định: quốc hiệu và dòng ngày tháng ở đầu văn bản hành chính (các cụm cách nhau `;`).
pub const TU_NGHI_TACH_MAC_DINH: &str = "{CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM}+{Độc lập - Tự do - Hạnh phúc; TỜ TRÌNH; QUYẾT ĐỊNH; GIẤY KHAI SINH; TỜ KHAI; Ngày * tháng * năm}";

#[derive(Debug, Clone, PartialEq)]
pub struct CauHinh {
    pub he_so: [f64; 8],
    pub ranh_gioi: [f64; 7],
    pub a0_lon: A0Lon,
    pub a0_lon_he_so: f64,
    pub a0_nguong_mm: f64,
    pub quet_trang: bool,
    pub quet_ma: bool,
    pub quet_xoay: bool,
    /// Đọc chữ đầu trang để gợi ý trang đầu văn bản vào bộ lọc Nghi cắt.
    pub quet_tach: bool,
    /// Cụm từ khoá Nghi cắt, cách nhau `;` (cú pháp ở `phan_tich::khop_tu`).
    pub tu_nghi_tach: String,
    /// Phần trăm (1.0 = 1 %).
    pub nguong_trang: f32,
    pub nguong_nghi: f32,
    pub loai_ma: LoaiMa,
    pub ma_index: String,
    pub tin_cay_xoay: f32,
    /// Độ phân giải render trang khi Phân tích (72 / 100 / 150 dpi): thấp hơn nhanh hơn, ít RAM hơn nhưng mã nhỏ có thể
    /// không đọc được.
    pub dpi_phan_tich: u32,
    /// Thư mục cha chứa `<nguồn>_vanban`; trống = cạnh thư mục nguồn.
    pub thu_muc_ra: String,
    /// Thư mục đích đặt hẳn (không theo tên nguồn); trống = `<thu_muc_ra>/<nguồn>_vanban`.
    pub thu_muc_dich: String,
    pub mau_ten: String,
    /// Nơi ghi văn bản tách ra (popup Kết quả tách).
    pub ghi_ra: crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa,
    /// Số văn bản đầu tiên của mỗi hồ sơ.
    pub so_bat_dau: usize,
    /// Hồ sơ 1 văn bản giữ tên gốc.
    pub giu_ten_1vb: bool,
    /// Tách ra PDF 2 lớp: trang scan bỏ lớp chữ cũ, đọc lại bằng gói đọc chữ tiếng Việt; trang sinh từ máy giữ nguyên.
    pub tao_pdf_2_lop: bool,
    /// Nút PDF/A ở hộp Xem lớn đang bật (giữ cho mọi trang, mọi file, qua các lần mở app; tắt khi bấm lại).
    pub xem_pdfa: bool,
    /// Người dùng đã tự chọn và lưu Kiểu lưu (popup Vị trí lưu hoặc ô Kiểu lưu). Chưa thì luôn dùng Cạnh file gốc.
    pub da_chon_dau_ra: bool,
    pub luu_nhan: LuuNhan,
    pub rong_cot_trai: f32,
    /// Nấc cỡ ảnh 0..SO_NAC_ANH.
    pub co_anh_hs: u8,
    pub co_anh_vb: u8,
    /// Tỷ lệ % chế độ 1/2 trang tab Văn bản.
    pub ty_le_vb: u16,
    pub che_do_vb: CheDoVb,
    pub an_dong_thu_muc: bool,
    /// Trang Cấu hình ở dạng cửa sổ thu nhỏ (không phủ toàn cửa sổ).
    pub ch_cua_so_nho: bool,
    /// Sidebar trang Cấu hình thu thành dải biểu tượng.
    pub ch_thu_ds: bool,
    /// Mở app thì tự hỏi GitHub có bản mới không (ô tick ở hộp Kiểm tra cập nhật). Chỉ báo, không tự tải.
    pub tu_kiem_cap_nhat: bool,
    /// Thứ tự ô chức năng ở Trang chủ (khoá ô); rỗng = thứ tự gốc. Mô-đun này không kiểm khoá nào hợp lệ.
    pub tc_thu_tu: Vec<String>,
    /// Số ô chức năng mỗi hàng ở Trang chủ Hiện đại (`TC_SO_COT`, mặc định 5); lưới cố định 2 hàng nên ô ngoài
    /// 2 × số cột bị ẩn khỏi Trang chủ (vẫn mở được ở menu Chức năng).
    pub tc_so_cot: u8,
    /// Khoá `gd_*`: mẫu, phông, cỡ chữ, màu, mật độ, hiệu ứng, thu phóng, cửa sổ.
    pub giao_dien: CauHinhGiaoDien,
    pub muc_luc: CauHinhMucLuc,
    pub boc_tach: CauHinhBocTach,
    pub xoa_ghim: CauHinhXoaGhim,
    /// Nén ảnh scan khi Tách (khoá `nen_*`).
    pub nen: CauHinhNen,
    pub scan_canon: CauHinhScanCanon,
    /// Khoá `ky_so.*`: phân tích / ghi ở `ky_so::core::cau_hinh`.
    pub ky_so: CauHinhKySo,
}

/// Cấu hình Scan Canon (khoá `sc_*` trong file).
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhScanCanon {
    /// Danh sách hồ sơ quét dạng JSON một dòng; rỗng = dùng hồ sơ mặc định.
    pub ho_so_json: String,
    /// Hồ sơ đang chọn (chỉ số trong danh sách).
    pub ho_so_chon: usize,
    /// Ngưỡng dò trang trắng / nghi trắng (phần trăm, như Tách).
    pub nguong_trang: f32,
    pub nguong_nghi: f32,
    /// Nơi lưu PDF (ổ cứng / MinIO / S3 / GCS) dạng JSON một dòng, không chứa khoá bí mật; rỗng = ổ cứng.
    pub luu_tru_json: String,
}

impl Default for CauHinhScanCanon {
    fn default() -> Self {
        CauHinhScanCanon { ho_so_json: String::new(), ho_so_chon: 0, nguong_trang: 1.0, nguong_nghi: 3.2, luu_tru_json: String::new() }
    }
}

/// Tuỳ chọn **chung** của màn Xóa ghim (mọi thư mục): hiệu năng, tự lưu, hiển thị. Tuỳ chọn theo thư mục (vùng,
/// bảo vệ, xuất file, kiểu ghi) nằm trong kho Xóa ghim.
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhXoaGhim {
    /// Xử lý song song tối đa 10 trang / file (nhanh hơn, tốn RAM hơn).
    pub lo_10: bool,
    /// Gom thay đổi vùng, ghi kho mỗi N phút (0 = ghi ngay).
    pub tu_luu_phut: u16,
    pub tung_trang: bool,
    pub thu_nho: bool,
    pub khung_dich: bool,
    pub cuon_cung: bool,
    pub rong_ds: f32,
    /// Kiểu tô phần bị bỏ (dải cắt) khi xem trước Crop.
    pub kieu_bo: KieuBo,
    /// Lựa chọn ở hộp Thực hiện khi bấm "Nhớ lựa chọn này": (kiểu ghi, ghi đè file gốc). Chỉ **chọn sẵn** ở lần mở
    /// hộp sau — hộp vẫn luôn hiện. `None` = chưa nhớ (hộp chọn sẵn theo nơi lưu của thư mục).
    pub nho_thuc_hien: Option<(KieuGhi, bool)>,
}

/// Kiểu đặt file kết quả của Xóa ghim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KieuGhi {
    /// Thư mục nhân bản cây nguồn (`<nguồn>_xoaghim/` hoặc thư mục chọn), giữ thư mục con và tên file.
    #[default]
    NhanBan,
    /// Cạnh file nguồn, tên `<tên>_xoaghim.pdf`.
    CanhFile,
}

/// Kiểu tô phần bị cắt bỏ trên trang Gốc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KieuBo {
    /// Lưới ô vuông.
    #[default]
    LuoiO,
    /// Sọc caro chéo.
    CaroCheo,
}

impl Default for CauHinhXoaGhim {
    fn default() -> Self {
        CauHinhXoaGhim { lo_10: true, tu_luu_phut: 0, tung_trang: false, thu_nho: true, khung_dich: true, cuon_cung: true, rong_ds: 282.0, kieu_bo: KieuBo::default(), nho_thuc_hien: None }
    }
}

/// Nén ảnh scan khi Tách (giữ nguyên số điểm ảnh / dpi). Tắt cả hai → chép nguyên luồng ảnh như trước.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CauHinhNen {
    /// Mã lại Huffman tối ưu cho luồng JPEG: điểm ảnh giải mã ra giống hệt, dung lượng không tăng.
    pub toi_uu_khong_mat: bool,
    /// Trang thực chất không màu: xám → JPEG xám, chữ đen trắng → CCITT G4. **Có mất** (bỏ màu nhạt, nhị phân hoá).
    pub tu_nhan_xam_den_trang: bool,
}

impl CauHinhNen {
    /// Không đổi luồng ảnh nào.
    pub const TAT: CauHinhNen = CauHinhNen { toi_uu_khong_mat: false, tu_nhan_xam_den_trang: false };

    pub fn dang_tat(&self) -> bool {
        !self.toi_uu_khong_mat && !self.tu_nhan_xam_den_trang
    }
}

impl Default for CauHinhNen {
    fn default() -> Self {
        CauHinhNen { toi_uu_khong_mat: true, tu_nhan_xam_den_trang: false }
    }
}

/// Cấu hình + lựa chọn gần nhất của màn Sinh mục lục (khoá `ml_*` trong file).
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhMucLuc {
    /// Thư mục ra; trống = `<thư mục dữ liệu app>/muc_luc/<tên file dữ liệu>` (xem `tach_vb::du_lieu_an::goc_du_lieu`).
    pub thu_muc_ra: String,
    pub mau_ten: String,
    /// File đã có: ghi đè (`true`) hay bỏ qua.
    pub ghi_de: bool,
    /// Sinh mục lục xong thì chuyển thêm DOCX sang PDF (Word / LibreOffice có sẵn trên máy).
    pub kem_pdf: bool,
    pub rong_trai: f32,
    pub file: String,
    pub sheet: String,
    /// Số dòng vật lý (1-based) của hàng tiêu đề.
    pub dong_tieu_de: u32,
    /// "1".."4" = mẫu nhúng sẵn; còn lại = đường dẫn DOCX riêng.
    pub mau: String,
    /// Ràng buộc biến gần nhất (JSON một dòng, xem `RangBuoc::json`) của mẫu `mau`.
    pub bien: String,
}

pub const RONG_TRAI_ML: (f32, f32) = (220.0, 600.0);

/// Số ô mỗi hàng ở Trang chủ Hiện đại: (ít nhất, mặc định, nhiều nhất).
pub const TC_SO_COT: (u8, u8, u8) = (3, 5, 7);

/// Thông số 1 nhà cung cấp mô hình đọc (khoá `bt_<mã>_*`). Khoá API không ở đây: lưu mã hoá trong `chung::khoa_cache`.
#[derive(Debug, Clone, PartialEq)]
pub struct MoHinhBocTach {
    /// Trống = địa chỉ mặc định của dịch vụ đám mây (Nội bộ bắt buộc nhập). Sửa được (proxy / cổng riêng của đơn vị);
    /// dịch vụ đám mây chỉ nhận `https://` (khoá API không đi qua kết nối không mã hoá).
    pub dia_chi: String,
    pub model: String,
    pub song_song: u32,
    pub cho_s: u32,
    /// Số token trả lời tối đa — riêng từng nhà cung cấp (mô hình nội bộ nhỏ có ngữ cảnh ngắn).
    pub max_tokens: u32,
    /// Gemini: Vertex AI express mode (mặc định) thay vì AI Studio.
    pub vertex: bool,
    /// Tối đa bao nhiêu yêu cầu / phút, gửi cách đều nhau (0 = không giới hạn) — tránh lỗi 429 của dịch vụ đám mây.
    pub yeu_cau_phut: u32,
}

impl MoHinhBocTach {
    /// Dịch vụ đám mây có sẵn model mặc định → người dùng chỉ cần dán khoá API. Máy chủ nội bộ có sẵn địa chỉ và model của đơn vị.
    pub fn mac_dinh(n: NhaCungCap) -> Self {
        Self {
            dia_chi: if n == NhaCungCap::NoiBo { n.dia_chi_mac_dinh().into() } else { String::new() },
            model: n.ds_model().first().map_or_else(String::new, |m| m.to_string()),
            song_song: n.song_song_mac_dinh() as u32,
            cho_s: n.cho_mac_dinh_s() as u32,
            max_tokens: n.max_tokens_mac_dinh(),
            vertex: n == NhaCungCap::Gemini,
            // Gemini gửi luôn: bắt đầu ở mức quota thường gặp, chạm 429 thì tự hạ dần
            yeu_cau_phut: if n == NhaCungCap::Gemini { 60 } else { 0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CachGhiSheet {
    ServiceAccount,
    AppsScript,
}

pub const SONG_SONG_KHOANG: (u32, u32) = (1, 256);
pub const CHO_KHOANG: (u32, u32) = (10, 600);
pub const DPI_KHOANG: (u32, u32) = (72, 400);
/// Tối đa = cạnh dài A3 ở 300 DPI.
pub const CANH_KHOANG: (u32, u32) = (512, 4961);
pub const JPEG_KHOANG: (u32, u32) = (30, 100);
pub const TOKEN_KHOANG: (u32, u32) = (256, 16384);
pub const YEU_CAU_PHUT_KHOANG: (u32, u32) = (0, 2000);

/// Cấu hình + lựa chọn gần nhất của màn Bóc tách (khoá `bt_*` trong file).
#[derive(Debug, Clone, PartialEq)]
pub struct CauHinhBocTach {
    /// Kho đã đăng nhập, DÙNG CHUNG cho cả ứng dụng (Bóc tách, Scan Canon, mục Kho đám mây ở Cấu hình): không bí mật (tên,
    /// loại, địa chỉ, thư mục dùng lần trước); khoá truy cập ở kho bí mật hệ điều hành. Giữ ở nhóm này và khoá `bt_kho`
    /// để file cấu hình cũ đọc được nguyên; chức năng khác đọc qua `CauHinh::kho` / `kho_mut`.
    /// Nguồn đang dùng ở màn Bóc tách (Máy tính hay một thư mục trong kho) là trạng thái của màn, không lưu ở đây.
    pub kho: Vec<crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap>,
    /// Nơi đẩy kết quả bóc tách lên kho do người dùng chọn thay cho mặc định `<tiền tố nguồn>/ket_qua/`; `None` = mặc định.
    pub noi_ket_qua: Option<crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho>,
    /// Theo thứ tự `NhaCungCap::TAT_CA`.
    pub mo_hinh: [MoHinhBocTach; 5],
    /// ★ Mặc định: chọn sẵn và đứng đầu danh sách Mô hình đọc ở màn Bóc tách.
    pub mac_dinh: Option<NhaCungCap>,
    /// Mặc định là "Gemini theo lô" (cùng `mac_dinh` = Gemini).
    pub mac_dinh_lo: bool,
    pub dpi: u32,
    pub canh_toi_da: u32,
    pub jpeg: u32,
    /// Thư mục ghi Excel; trống = cạnh thư mục nguồn.
    pub thu_muc_excel: String,
    pub sheet_link: String,
    /// Tab Google Sheet; trống = tên thư mục nguồn.
    pub sheet_tab: String,
    pub sheet_cach: CachGhiSheet,
    /// File khoá JSON service account (đường dẫn; nội dung không chép vào cấu hình).
    pub sheet_file_khoa: String,
    /// Ô "Google Sheet" ở dòng Ghi ra (Excel luôn tạo).
    pub ghi_sheet: bool,
    /// Model của "Gemini theo lô" (Vertex AI batch: rẻ ~50%, chờ vài phút tới 24 giờ); trống = model mặc định của Gemini.
    pub lo_model: String,
    /// File khoá JSON service account cho lô; trống = dùng file khoá của Google Sheet.
    pub lo_file_khoa: String,
    /// Bucket Cloud Storage chứa file vào / ra của lô.
    pub lo_bucket: String,
    /// Vùng Vertex; trống = global.
    pub lo_vung: String,
    /// Kho mô hình đọc (chỉ kết nối), dùng chung mọi profile.
    pub ds_mo_hinh: Vec<crate::chuc_nang::boc_tach::core::profile::MoHinhKho>,
    /// Kho Google Sheet.
    pub ds_sheet: Vec<crate::chuc_nang::boc_tach::core::profile::SheetKho>,
    /// Thư mục Drive chứa Sheet tạo mới của profile.
    pub drive_sheet: crate::chuc_nang::boc_tach::core::profile::ThuMucDrive,
    /// Sheet đã ghi gần đây theo profile (chọn lại ở màn Bóc tách).
    pub sheet_gan_day: Vec<crate::chuc_nang::boc_tach::core::profile::SheetGanDay>,
    pub ds_profile: Vec<crate::chuc_nang::boc_tach::core::profile::ProfileBocTach>,
    /// Mã profile chọn lần gần nhất ở màn Bóc tách (nhớ qua các lần mở app); trống / không còn dùng được → profile đầu.
    pub profile_chon: String,
    /// Chế độ "Mặc định" của màn Bóc tách: 1 nguồn + 1 mô hình + nơi ghi chọn ngay trên màn (nhớ qua các lần mở).
    pub profile_nhanh: crate::chuc_nang::boc_tach::core::profile::ProfileBocTach,
    /// Mẫu Nâng cao: chép vào từng mô hình khi tạo profile / thêm mô hình vào profile.
    pub nang_cao: crate::chuc_nang::boc_tach::core::profile::GioiHan,
    /// Tên file Excel 1 nguồn: `{nguon}`, `{profile}`, `{ngay}`.
    pub mau_ten_excel: String,
    /// Thư mục ghi Excel mặc định cho profile không chọn thư mục riêng; trống = cạnh thư mục nguồn (nguồn kho /
    /// nhiều nguồn: Desktop).
    pub thu_muc_mac_dinh: String,
    /// Đã có danh sách profile (file ghi `bt_da_chuyen=1`); chưa → chuyển từ thông số cũ khi đọc.
    pub da_chuyen: bool,
    /// Bộ đếm cấp mã mới cho mô hình / Sheet / profile (không tái dùng mã đã xoá).
    pub ma_tiep: u32,
    /// Model Pro để đọc lại các dòng chưa OK (cùng kết nối Gemini của profile); trống = `MODEL_PRO_MAC_DINH`.
    pub model_pro: String,
    /// Cỡ chữ khối "Kết quả" (nhãn, ô giá trị, điểm) theo %, nút A- / A+; 100 = mặc định.
    pub co_chu_kq: u16,
}

/// Mẫu tên Excel mặc định (giữ như bản trước: `<nguồn>_boc_tach.xlsx`).
pub const MAU_TEN_EXCEL_MAC_DINH: &str = "{nguon}_boc_tach";

impl Default for CauHinhBocTach {
    fn default() -> Self {
        let mut b = Self {
            kho: Vec::new(),
            noi_ket_qua: None,
            mo_hinh: NhaCungCap::TAT_CA.map(MoHinhBocTach::mac_dinh),
            // Máy chủ nội bộ chọn sẵn (đã có địa chỉ và model mặc định)
            mac_dinh: Some(NhaCungCap::NoiBo),
            mac_dinh_lo: false,
            dpi: 200,
            canh_toi_da: 2048,
            jpeg: 90,
            thu_muc_excel: String::new(),
            sheet_link: String::new(),
            sheet_tab: String::new(),
            sheet_cach: CachGhiSheet::ServiceAccount,
            sheet_file_khoa: String::new(),
            ghi_sheet: false,
            lo_model: String::new(),
            lo_file_khoa: String::new(),
            lo_bucket: String::new(),
            lo_vung: String::new(),
            ds_mo_hinh: Vec::new(),
            ds_sheet: Vec::new(),
            drive_sheet: Default::default(),
            sheet_gan_day: Vec::new(),
            ds_profile: Vec::new(),
            profile_chon: String::new(),
            profile_nhanh: crate::chuc_nang::boc_tach::core::profile::ProfileBocTach::nhanh(),
            nang_cao: Default::default(),
            mau_ten_excel: MAU_TEN_EXCEL_MAC_DINH.into(),
            thu_muc_mac_dinh: String::new(),
            da_chuyen: false,
            ma_tiep: 0,
            model_pro: String::new(),
            co_chu_kq: 100,
        };
        // Máy cài mới: 1 profile "Mặc định" (ổ cứng + máy chủ nội bộ)
        b.chuyen_cau_hinh_cu(false);
        b
    }
}

impl CauHinhBocTach {
    /// Model Pro dùng để đọc lại dòng chưa OK: người dùng ghi ở menu Kết quả, trống = mặc định.
    pub fn model_pro_dung(&self) -> String {
        Some(self.model_pro.trim()).filter(|m| !m.is_empty()).unwrap_or(crate::chuc_nang::boc_tach::core::mo_hinh::MODEL_PRO_MAC_DINH).to_string()
    }

    /// Cách ghi Google Sheet chung (Tài khoản Google): tài khoản đã đăng nhập, không thì khoá service account.
    pub fn cach_ghi_drive(&self) -> Result<crate::chuc_nang::boc_tach::core::sheet::CachGhi, String> {
        use crate::chuc_nang::boc_tach::core::sheet;
        let d = &self.drive_sheet;
        if !d.email.trim().is_empty() {
            return Ok(sheet::CachGhi::Google { email: d.email.trim().to_string() });
        }
        let f = Some(d.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| self.khoa_sa_co_san()).ok_or("Chưa đăng nhập Google (Cấu hình › Kho đám mây › Tài khoản Google)")?;
        sheet::cach_sa(&f)
    }

    /// File khoá service account đã khai ở đâu đó (Sheet, mô hình Gemini JSON, lô cũ) và còn trên máy — dùng lại cho Sheet mới.
    pub fn khoa_sa_co_san(&self) -> Option<String> {
        let sheet = self.ds_sheet.iter().map(|s| s.file_khoa.as_str());
        let mo_hinh = self.ds_mo_hinh.iter().filter(|m| m.xac_thuc_json).map(|m| m.lo_file_khoa.as_str());
        sheet.chain(mo_hinh).chain([self.drive_sheet.file_khoa.as_str(), self.lo_file_khoa.as_str(), self.sheet_file_khoa.as_str()]).map(str::trim).find(|f| !f.is_empty() && std::path::Path::new(f).is_file()).map(str::to_string)
    }

    /// Dựng Kho mô hình / Sheet + profile "Mặc định" từ thông số theo nhà cung cấp (bản trước chưa có profile).
    /// `co_cu`: file cấu hình có thông số Bóc tách cũ → chuyển cả 5 nhà cung cấp (không dựa vào khoá API: file khoá có thể
    /// chưa giải mã được ở bản build này), lô, Sheet; máy cài mới chỉ có máy chủ nội bộ.
    /// Mã cố định = mã nhà cung cấp / `gemini_lo` / `sheet` để khoá API cũ vẫn tìm được (`profile::khoa_mo_hinh`).
    /// Kho đám mây không còn danh sách Google Sheet: Sheet service account trong Kho mà profile đang dùng chuyển thành
    /// "Sheet chỉ định" của chính profile (link + tab), khoá service account chuyển sang Tài khoản Google; rồi bỏ khỏi Kho.
    /// Sheet Apps Script (URL / mã bí mật nằm trong khoá) không chuyển được: giữ để profile cũ vẫn ghi.
    pub fn chuyen_sheet_kho(&mut self) {
        use crate::chung::cau_hinh::CachGhiSheet as C;
        let kho: Vec<_> = self.ds_sheet.iter().filter(|k| k.cach == C::ServiceAccount && !k.link.trim().is_empty()).cloned().collect();
        if kho.is_empty() {
            return;
        }
        if self.drive_sheet.file_khoa.trim().is_empty() {
            if let Some(f) = kho.iter().map(|k| k.file_khoa.trim()).find(|f| !f.is_empty()) {
                self.drive_sheet.file_khoa = f.to_string();
            }
        }
        let doi = |s: &mut crate::chuc_nang::boc_tach::core::profile::SheetProfile| {
            if let Some(k) = kho.iter().find(|k| s.la_cu() && k.ma == s.ma) {
                s.link = k.link.trim().to_string();
                if s.tab.trim().is_empty() {
                    s.tab = k.tab.clone();
                }
                s.ma.clear();
            }
        };
        self.ds_profile.iter_mut().flat_map(|p| p.sheet.iter_mut()).for_each(doi);
        self.profile_nhanh.sheet.iter_mut().for_each(doi);
        self.ds_sheet.retain(|k| !(k.cach == C::ServiceAccount && !k.link.trim().is_empty()));
    }

    pub fn chuyen_cau_hinh_cu(&mut self, co_cu: bool) {
        use crate::chuc_nang::boc_tach::core::profile::*;
        let mut ds_mh = Vec::new();
        for n in NhaCungCap::TAT_CA.into_iter().filter(|n| *n == NhaCungCap::NoiBo || co_cu) {
            let m = self.mo_hinh(n);
            ds_mh.push(MoHinhKho { ma: n.ma().into(), ten: n.ten().into(), loai: LoaiMoHinh::tu_ncc(n), dia_chi: m.dia_chi.clone(), model: m.model.clone(), vertex: m.vertex, lo_vung: String::new(), lo_file_khoa: String::new(), xac_thuc_json: false, gui_anh: None, ocr: Default::default(), tat_suy_nghi: false });
        }
        let co_lo = co_cu && self.da_cai_lo();
        if co_lo {
            // File khoá lô trống ở bản cũ = dùng file khoá của Google Sheet → chép đường dẫn thật vào mô hình lô
            let c = self.cau_hinh_lo();
            ds_mh.push(MoHinhKho { ma: MA_LO_CU.into(), ten: "Gemini (JSON)".into(), loai: LoaiMoHinh::Gemini, dia_chi: String::new(), model: self.lo_model.clone(), vertex: true, lo_vung: c.vung, lo_file_khoa: c.file_khoa, xac_thuc_json: true, gui_anh: None, ocr: Default::default(), tat_suy_nghi: false });
        }
        let mut ds_sheet = Vec::new();
        if co_cu && (!self.sheet_link.trim().is_empty() || self.sheet_cach == CachGhiSheet::AppsScript) {
            ds_sheet.push(SheetKho { ma: MA_SHEET_CU.into(), ten: "Google Sheet".into(), link: self.sheet_link.clone(), cach: self.sheet_cach, file_khoa: self.sheet_file_khoa.clone(), tab: String::new(), ds_tab: Vec::new() });
        }
        // Mô hình của profile = ★ mặc định cũ, giữ nguyên thông số cũ để chạy ra cùng kết quả
        let ncc = self.mac_dinh.unwrap_or(NhaCungCap::NoiBo);
        let lo = co_lo && self.mac_dinh_lo;
        let (ma, loai) = if lo { (MA_LO_CU.to_string(), LoaiMoHinh::Gemini) } else if co_cu { (ncc.ma().to_string(), LoaiMoHinh::tu_ncc(ncc)) } else { (NhaCungCap::NoiBo.ma().to_string(), LoaiMoHinh::NoiBo) };
        let gioi_han = if co_cu {
            let m = self.mo_hinh(loai.ncc());
            let mut g = GioiHan { yeu_cau_phut: m.yeu_cau_phut, cho_s: m.cho_s, song_song: Some(m.song_song), max_tokens: m.max_tokens, dpi: self.dpi, canh_toi_da: self.canh_toi_da, jpeg: self.jpeg };
            if loai == LoaiMoHinh::Gemini {
                g.song_song = None;
            }
            g
        } else {
            GioiHan::tu_mau(&self.nang_cao, loai)
        };
        let sheet = ds_sheet.iter().map(|s| SheetProfile { tab: self.sheet_tab.clone(), bat: self.ghi_sheet, ..SheetProfile::co_san(s.ma.clone()) }).collect();
        self.ds_profile = vec![ProfileBocTach {
            ma: MA_PROFILE_MAC_DINH.into(),
            ten: "Mặc định".into(),
            dung: true,
            // Thư mục nguồn chưa biết (bản cũ chọn mỗi lần chạy) → màn Bóc tách nhắc sửa profile
            nguon: vec![NguonProfile::moi(ViTriNguon::May { thu_muc: String::new() })],
            mo_hinh: vec![MoHinhProfile { ma, trong_so: 1, bat: true, gioi_han }],
            sheet,
            thu_muc_excel: self.thu_muc_excel.clone(),
            noi_ket_qua: self.noi_ket_qua.clone(),
            excel: true,
            lo,
            ten_excel: String::new(),
        }];
        self.ds_mo_hinh = ds_mh;
        self.ds_sheet = ds_sheet;
        self.profile_chon = MA_PROFILE_MAC_DINH.into();
        self.da_chuyen = true;
    }

    /// Kho mô hình bản trước có loại "Gemini theo lô" riêng (đã đọc thành Gemini): chuyển thành Gemini xác thực JSON, và
    /// profile đang bật mô hình đó thì bật gửi theo lô. `ds_mo_hinh_tho`: dòng JSON Kho mô hình như trong file.
    pub fn chuyen_gemini_lo(&mut self, ds_mo_hinh_tho: &str) {
        let Ok(serde_json::Value::Array(tho)) = serde_json::from_str(ds_mo_hinh_tho) else { return };
        let ma_lo: Vec<&str> = tho.iter().filter(|m| m["loai"] == "gemini_lo").filter_map(|m| m["ma"].as_str()).collect();
        if ma_lo.is_empty() {
            return;
        }
        for k in self.ds_mo_hinh.iter_mut().filter(|k| ma_lo.contains(&k.ma.as_str())) {
            k.xac_thuc_json = true;
            k.vertex = true;
        }
        for p in self.ds_profile.iter_mut().chain(std::iter::once(&mut self.profile_nhanh)) {
            if p.mo_hinh.iter().any(|m| m.bat && ma_lo.contains(&m.ma.as_str())) {
                p.lo = true;
            }
        }
    }

    /// Thông số gọi theo lô (file khoá trống → dùng file khoá service account của Google Sheet).
    pub fn cau_hinh_lo(&self) -> crate::chuc_nang::boc_tach::core::lo_vertex::CauHinhLo {
        let file_khoa = if self.lo_file_khoa.trim().is_empty() { &self.sheet_file_khoa } else { &self.lo_file_khoa };
        crate::chuc_nang::boc_tach::core::lo_vertex::CauHinhLo { file_khoa: file_khoa.trim().into(), bucket: self.lo_bucket.clone(), vung: self.lo_vung.clone() }
    }

    /// Model gửi theo lô (trống → model đầu danh sách Gemini).
    pub fn model_lo(&self) -> String {
        Some(self.lo_model.trim()).filter(|m| !m.is_empty()).map_or_else(|| NhaCungCap::Gemini.ds_model()[0].to_string(), str::to_string)
    }

    /// Đủ thông số gửi theo lô: file khoá service account (riêng hoặc của Google Sheet) + bucket. Không cần khoá API.
    pub fn da_cai_lo(&self) -> bool {
        let c = self.cau_hinh_lo();
        !c.file_khoa.is_empty() && !c.bucket.trim().is_empty()
    }

    /// Ô mặc định (★) ở màn Bóc tách.
    pub fn lua_chon_mac_dinh(&self) -> Option<crate::chuc_nang::boc_tach::core::mo_hinh::LuaChon> {
        self.mac_dinh.map(|ncc| crate::chuc_nang::boc_tach::core::mo_hinh::LuaChon { ncc, lo: ncc == NhaCungCap::Gemini && self.mac_dinh_lo })
    }

    pub fn dat_mac_dinh(&mut self, c: Option<crate::chuc_nang::boc_tach::core::mo_hinh::LuaChon>) {
        self.mac_dinh = c.map(|c| c.ncc);
        self.mac_dinh_lo = c.is_some_and(|c| c.lo);
    }

    /// Ô `c` đã khai đủ để dùng.
    pub fn da_cai_chon(&self, c: crate::chuc_nang::boc_tach::core::mo_hinh::LuaChon, khoa: &str) -> bool {
        if c.lo { self.da_cai_lo() } else { self.da_cai(c.ncc, khoa) }
    }

    /// Kết nối dựng yêu cầu cho lô (model lô, Vertex, số token của Gemini); không dùng khoá API.
    pub fn ket_noi_lo(&self) -> crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi {
        let mut k = crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi::moi(NhaCungCap::Gemini, "", "", &self.model_lo()).vertex();
        k.max_tokens = self.mo_hinh(NhaCungCap::Gemini).max_tokens;
        k
    }

    /// Số luồng gọi song song khi chạy. Gemini gửi luôn chỉ khai yêu cầu / phút: đủ luồng để giữ nhịp đó khi mỗi yêu cầu
    /// mất ~10 giây (nhịp mới là giới hạn thật).
    pub fn song_song_chay(&self, n: NhaCungCap) -> usize {
        let m = self.mo_hinh(n);
        if n != NhaCungCap::Gemini {
            return m.song_song.max(1) as usize;
        }
        match m.yeu_cau_phut {
            0 => SONG_SONG_KHOANG.1 as usize,
            r => r.div_ceil(6).clamp(1, SONG_SONG_KHOANG.1) as usize,
        }
    }

    pub fn mo_hinh(&self, n: NhaCungCap) -> &MoHinhBocTach {
        &self.mo_hinh[n.chi_so()]
    }

    pub fn mo_hinh_mut(&mut self, n: NhaCungCap) -> &mut MoHinhBocTach {
        &mut self.mo_hinh[n.chi_so()]
    }

    /// Đủ thông số để gọi: có model; Nội bộ có địa chỉ; dịch vụ đám mây có khoá.
    pub fn da_cai(&self, n: NhaCungCap, khoa: &str) -> bool {
        let m = self.mo_hinh(n);
        !m.model.trim().is_empty() && if n.la_dam_may() { !khoa.trim().is_empty() } else { !m.dia_chi.trim().is_empty() }
    }

    pub fn anh(&self) -> crate::chuc_nang::boc_tach::core::anh::CauHinhAnh {
        crate::chuc_nang::boc_tach::core::anh::CauHinhAnh { dpi: self.dpi as f32, canh_toi_da: self.canh_toi_da, chat_luong: self.jpeg as u8, gui_pdf: false, trang: String::new() }
    }

    /// Địa chỉ trống → mặc định của nhà cung cấp (Gemini: Vertex AI hoặc AI Studio theo kiểu khoá).
    pub fn ket_noi(&self, n: NhaCungCap, khoa: &str) -> crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi {
        let m = self.mo_hinh(n);
        let dia_chi = if dia_chi_hop_le(n, &m.dia_chi) { m.dia_chi.as_str() } else { "" };
        let mut k = crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi::moi(n, dia_chi, khoa, &m.model);
        if n == NhaCungCap::Gemini && m.vertex {
            k = k.vertex();
        }
        k.cho_toi_da = std::time::Duration::from_secs(m.cho_s as u64);
        k.max_tokens = m.max_tokens;
        k.nhip = std::sync::Arc::new(crate::chuc_nang::boc_tach::core::mo_hinh::NhipGoi::moi(m.yeu_cau_phut));
        k
    }
}

impl Default for CauHinhMucLuc {
    fn default() -> Self {
        Self {
            thu_muc_ra: String::new(),
            mau_ten: crate::chuc_nang::muc_luc::core::ten_file::MAU_MAC_DINH.into(),
            ghi_de: true,
            kem_pdf: false,
            rong_trai: 290.0,
            file: String::new(),
            sheet: String::new(),
            dong_tieu_de: 1,
            // Trống = chưa chọn mẫu (người dùng tự chọn)
            mau: String::new(),
            bien: String::new(),
        }
    }
}

impl Default for CauHinh {
    fn default() -> Self {
        Self {
            he_so: HE_SO_MAC_DINH,
            ranh_gioi: RANH_GIOI_MAC_DINH,
            a0_lon: A0Lon::DienTich,
            a0_lon_he_so: HE_SO_MAC_DINH[0],
            a0_nguong_mm: A0_NGUONG_MAC_DINH,
            quet_trang: true,
            quet_ma: true,
            quet_xoay: true,
            quet_tach: true,
            tu_nghi_tach: TU_NGHI_TACH_MAC_DINH.into(),
            nguong_trang: 1.0,
            nguong_nghi: 3.2,
            loai_ma: LoaiMa::Code128,
            ma_index: "NAMSAO-TACH".into(),
            tin_cay_xoay: 0.8,
            dpi_phan_tich: DPI_PHAN_TICH_MAC_DINH,
            thu_muc_ra: String::new(),
            thu_muc_dich: String::new(),
            mau_ten: MAU_TEN_MAC_DINH.into(),
            // Mặc định ghi cạnh file gốc (mỗi hồ sơ một thư mục); đổi ở Kiểu lưu thì lưu lại
            ghi_ra: crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::CanhGocThuMuc,
            so_bat_dau: 1,
            giu_ten_1vb: false,
            tao_pdf_2_lop: false,
            xem_pdfa: false,
            da_chon_dau_ra: false,
            luu_nhan: LuuNhan::TuDong,
            rong_cot_trai: 290.0,
            co_anh_hs: NAC_ANH_MAC_DINH,
            co_anh_vb: NAC_ANH_MAC_DINH,
            ty_le_vb: 100,
            che_do_vb: CheDoVb::Luoi,
            an_dong_thu_muc: false,
            ch_cua_so_nho: false,
            ch_thu_ds: false,
            tu_kiem_cap_nhat: true,
            tc_thu_tu: Vec::new(),
            tc_so_cot: TC_SO_COT.1,
            giao_dien: CauHinhGiaoDien::default(),
            muc_luc: CauHinhMucLuc::default(),
            boc_tach: CauHinhBocTach::default(),
            xoa_ghim: CauHinhXoaGhim::default(),
            nen: CauHinhNen::default(),
            scan_canon: CauHinhScanCanon::default(),
            ky_so: CauHinhKySo::default(),
        }
    }
}

fn doc_boc_tach(b: &mut CauHinhBocTach, k: &str, v: &str) {
    let so = |(tu, den): (u32, u32)| v.parse::<u32>().ok().filter(|x| (tu..=den).contains(x));
    let bool_ = || match v {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    };
    match k {
        // Chưa chọn (cấu hình bản cũ ghi "khong_co") → máy chủ nội bộ, luôn có sẵn địa chỉ và model
        "mac_dinh" => b.mac_dinh = NhaCungCap::tu_ma(v).or(Some(NhaCungCap::NoiBo)),
        "dpi" => b.dpi = so(DPI_KHOANG).unwrap_or(b.dpi),
        "canh_toi_da" => b.canh_toi_da = so(CANH_KHOANG).unwrap_or(b.canh_toi_da),
        "jpeg" => b.jpeg = so(JPEG_KHOANG).unwrap_or(b.jpeg),
        "thu_muc_excel" => b.thu_muc_excel = v.into(),
        "sheet_link" => b.sheet_link = v.into(),
        "sheet_tab" => b.sheet_tab = v.into(),
        "sheet_cach" => b.sheet_cach = if v == "apps_script" { CachGhiSheet::AppsScript } else { CachGhiSheet::ServiceAccount },
        "sheet_file_khoa" => b.sheet_file_khoa = v.into(),
        "ghi_sheet" => b.ghi_sheet = bool_().unwrap_or(b.ghi_sheet),
        // Bản cũ: ô tick "gửi theo lô" của Gemini → nay là ô "Gemini theo lô" làm mặc định
        "lo_bat" | "mac_dinh_lo" => b.mac_dinh_lo = bool_().unwrap_or(b.mac_dinh_lo),
        "lo_model" => b.lo_model = v.trim().into(),
        "model_pro" => b.model_pro = v.trim().into(),
        "co_chu_kq" => b.co_chu_kq = v.trim().parse::<u16>().map_or(b.co_chu_kq, crate::chuc_nang::boc_tach::gui::kep_co_chu),
        "lo_file_khoa" => b.lo_file_khoa = v.into(),
        "lo_bucket" => b.lo_bucket = v.into(),
        "lo_vung" => b.lo_vung = v.into(),
        "kho" => b.kho = crate::chung::luu_tru_s3::kho_dang_nhap::doc_ds_json(v),
        // JSON hỏng → giữ danh sách đang có (không làm hỏng cả file)
        "ds_mo_hinh" => b.ds_mo_hinh = serde_json::from_str(v).unwrap_or_else(|_| b.ds_mo_hinh.clone()),
        "ds_sheet" => b.ds_sheet = serde_json::from_str(v).unwrap_or_else(|_| b.ds_sheet.clone()),
        "drive_sheet" => b.drive_sheet = serde_json::from_str(v).unwrap_or_default(),
        "sheet_gan_day" => b.sheet_gan_day = serde_json::from_str(v).unwrap_or_default(),
        "ds_profile" => {
            if let Ok(mut ds) = serde_json::from_str::<Vec<crate::chuc_nang::boc_tach::core::profile::ProfileBocTach>>(v) {
                ds.iter_mut().flat_map(|p| p.mo_hinh.iter_mut()).for_each(|m| {
                    m.gioi_han.kep();
                    m.trong_so = m.trong_so.max(1);
                });
                // Chỉ mô hình còn tick Dùng; profile, nguồn, nơi ghi có trong danh sách là dùng
                for p in &mut ds {
                    p.dung = true;
                    p.nguon.iter_mut().for_each(|n| n.bat = true);
                    p.sheet.iter_mut().for_each(|s| s.bat = true);
                }
                b.ds_profile = ds;
            }
        }
        "profile_chon" => b.profile_chon = v.into(),
        "profile_nhanh" => {
            if let Ok(mut p) = serde_json::from_str::<crate::chuc_nang::boc_tach::core::profile::ProfileBocTach>(v) {
                p.ma = crate::chuc_nang::boc_tach::core::profile::MA_NHANH.into();
                p.mo_hinh.iter_mut().for_each(|m| m.gioi_han.kep());
                b.profile_nhanh = p;
            }
        }
        "nang_cao" => {
            if let Ok(mut g) = serde_json::from_str::<crate::chuc_nang::boc_tach::core::profile::GioiHan>(v) {
                g.kep();
                b.nang_cao = g;
            }
        }
        "mau_ten_excel" if !v.trim().is_empty() => b.mau_ten_excel = v.into(),
        "thu_muc_mac_dinh" => b.thu_muc_mac_dinh = v.into(),
        "da_chuyen" => b.da_chuyen = bool_().unwrap_or(b.da_chuyen),
        "ma_tiep" => b.ma_tiep = v.parse().unwrap_or(b.ma_tiep),
        "noi_ket_qua" => b.noi_ket_qua = serde_json::from_str::<crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho>(v).ok().filter(|n| !n.ma_kho.trim().is_empty() && !n.bucket.trim().is_empty()),
        // Cấu hình bản cũ khai ba đích cố định: chuyển thành kho đã đăng nhập (một lần; đã có kho thì thôi).
        // `bt_nguon` cũ (nguồn đang chọn) bỏ qua: nguồn mặc định là Máy tính.
        "nguon_kho" if b.kho.is_empty() => b.kho = crate::chung::luu_tru_s3::kho_dang_nhap::tu_cau_hinh_cu(v),
        _ => {
            // bt_<mã nhà cung cấp>_<thông số>
            let Some(n) = NhaCungCap::TAT_CA.into_iter().find(|n| k.starts_with(n.ma()) && k[n.ma().len()..].starts_with('_')) else { return };
            let m = b.mo_hinh_mut(n);
            match &k[n.ma().len() + 1..] {
                // Trống → giữ địa chỉ mặc định (máy chủ nội bộ: địa chỉ của đơn vị; dịch vụ đám mây: vốn trống)
                "dia_chi" if !v.trim().is_empty() => m.dia_chi = v.into(),
                // Trống (cấu hình bản cũ) → giữ model mặc định có sẵn của nhà cung cấp
                "model" if !v.trim().is_empty() => m.model = v.trim().into(),
                "song_song" => m.song_song = so(SONG_SONG_KHOANG).unwrap_or(m.song_song),
                "cho" => m.cho_s = so(CHO_KHOANG).unwrap_or(m.cho_s),
                "max_tokens" => m.max_tokens = so(TOKEN_KHOANG).unwrap_or(m.max_tokens),
                "vertex" => m.vertex = bool_().unwrap_or(m.vertex),
                "yeu_cau_phut" => m.yeu_cau_phut = so(YEU_CAU_PHUT_KHOANG).unwrap_or(m.yeu_cau_phut),
                _ => {}
            }
        }
    }
}

/// Địa chỉ người dùng nhập có dùng được không: Nội bộ thì mọi địa chỉ; dịch vụ đám mây phải `https://` (khoá API).
pub fn dia_chi_hop_le(n: NhaCungCap, dia_chi: &str) -> bool {
    let d = dia_chi.trim();
    !d.is_empty() && (!n.la_dam_may() || d.starts_with("https://"))
}

fn ghi_boc_tach(b: &CauHinhBocTach) -> String {
    let bool_ = |x: bool| if x { "1" } else { "0" };
    let ma = |n: Option<NhaCungCap>| n.map_or("", NhaCungCap::ma);
    let mut s = format!("bt_mac_dinh={}\nbt_mac_dinh_lo={}\nbt_dpi={}\nbt_canh_toi_da={}\nbt_jpeg={}\n", ma(b.mac_dinh), bool_(b.mac_dinh_lo), b.dpi, b.canh_toi_da, b.jpeg);
    for n in NhaCungCap::TAT_CA {
        let m = b.mo_hinh(n);
        s += &format!("bt_{0}_dia_chi={1}\n", n.ma(), m.dia_chi);
        s += &format!("bt_{0}_model={1}\nbt_{0}_song_song={2}\nbt_{0}_cho={3}\nbt_{0}_max_tokens={4}\nbt_{0}_yeu_cau_phut={5}\n", n.ma(), m.model, m.song_song, m.cho_s, m.max_tokens, m.yeu_cau_phut);
        if n == NhaCungCap::Gemini {
            s += &format!("bt_{}_vertex={}\n", n.ma(), bool_(m.vertex));
        }
    }
    let cach = if b.sheet_cach == CachGhiSheet::AppsScript { "apps_script" } else { "service_account" };
    s += &format!("bt_thu_muc_excel={}\nbt_sheet_link={}\nbt_sheet_tab={}\nbt_sheet_cach={cach}\nbt_sheet_file_khoa={}\n", b.thu_muc_excel, b.sheet_link, b.sheet_tab, b.sheet_file_khoa);
    s += &format!("bt_ghi_sheet={}\n", bool_(b.ghi_sheet));
    s += &format!("bt_lo_model={}\nbt_lo_file_khoa={}\nbt_lo_bucket={}\nbt_lo_vung={}\n", b.lo_model, b.lo_file_khoa, b.lo_bucket, b.lo_vung);
    s += &format!("bt_model_pro={}\n", b.model_pro.replace(['\r', '\n'], ""));
    s += &format!("bt_co_chu_kq={}\n", b.co_chu_kq);
    s += &format!("bt_kho={}\n", crate::chung::luu_tru_s3::kho_dang_nhap::ghi_ds_json(&b.kho).replace(['\r', '\n'], ""));
    if let Some(n) = &b.noi_ket_qua {
        s += &format!("bt_noi_ket_qua={}\n", serde_json::to_string(n).unwrap_or_default().replace(['\r', '\n'], ""));
    }
    // Profile + Kho mô hình / Sheet (JSON một dòng). Khoá `bt_<ncc>_*` cũ ở trên vẫn ghi để lùi về bản trước còn chạy.
    s += &format!("bt_da_chuyen={}\nbt_ma_tiep={}\nbt_profile_chon={}\nbt_mau_ten_excel={}\n", bool_(b.da_chuyen), b.ma_tiep, b.profile_chon.replace(['\r', '\n'], ""), b.mau_ten_excel);
    s += &format!("bt_nang_cao={}\nbt_ds_mo_hinh={}\nbt_ds_sheet={}\nbt_ds_profile={}\n", json_mot_dong(&b.nang_cao), json_mot_dong(&b.ds_mo_hinh), json_mot_dong(&b.ds_sheet), json_mot_dong(&b.ds_profile));
    s += &format!("bt_profile_nhanh={}\n", json_mot_dong(&b.profile_nhanh));
    if !b.thu_muc_mac_dinh.trim().is_empty() {
        s += &format!("bt_thu_muc_mac_dinh={}\n", b.thu_muc_mac_dinh.replace(['\r', '\n'], ""));
    }
    if !b.sheet_gan_day.is_empty() {
        s += &format!("bt_sheet_gan_day={}\n", json_mot_dong(&b.sheet_gan_day));
    }
    if !b.drive_sheet.link.trim().is_empty() || !b.drive_sheet.email.trim().is_empty() {
        s += &format!("bt_drive_sheet={}\n", json_mot_dong(&b.drive_sheet));
    }
    s
}

/// JSON một dòng (giá trị trong file khoá=giá trị không được xuống dòng).
fn json_mot_dong<T: serde::Serialize>(x: &T) -> String {
    serde_json::to_string(x).unwrap_or_default().replace(['\r', '\n'], "")
}

/// Giá trị không hợp lệ: hộp Cấu hình hiện đỏ và khoá Lưu; lúc đọc file thì nhóm đó về mặc định.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoiCauHinh {
    HeSo(usize),
    RanhGioi,
    A0LonHeSo,
    A0Nguong,
    Nguong,
    TinCay,
    MauTen,
    MauTenMucLuc,
}

impl CauHinh {
    pub fn kiem_tra(&self) -> Vec<LoiCauHinh> {
        let mut loi = Vec::new();
        for (i, h) in self.he_so.iter().enumerate() {
            if !(h.is_finite() && *h > 0.0) {
                loi.push(LoiCauHinh::HeSo(i));
            }
        }
        // Mỗi ranh giới nằm giữa 2 cạnh chuẩn kề bên (nên tự tăng dần)
        if self.ranh_gioi.iter().enumerate().any(|(i, r)| !(*r < CANH_CHUAN_MM[i] && *r > CANH_CHUAN_MM[i + 1])) {
            loi.push(LoiCauHinh::RanhGioi);
        }
        if !(self.a0_lon_he_so.is_finite() && self.a0_lon_he_so >= self.he_so[0]) {
            loi.push(LoiCauHinh::A0LonHeSo);
        }
        if !(A0_NGUONG_KHOANG.0..=A0_NGUONG_KHOANG.1).contains(&self.a0_nguong_mm) {
            loi.push(LoiCauHinh::A0Nguong);
        }
        if !(0.0 <= self.nguong_trang && self.nguong_trang <= self.nguong_nghi && self.nguong_nghi <= 10.0) {
            loi.push(LoiCauHinh::Nguong);
        }
        // Sai số dấu phẩy động khi gõ 0,95
        if !(TIN_CAY_KHOANG.0 - 1e-6..=TIN_CAY_KHOANG.1 + 1e-6).contains(&self.tin_cay_xoay) {
            loi.push(LoiCauHinh::TinCay);
        }
        if crate::chuc_nang::tach_van_ban::core::tach::kiem_mau_ten(&self.mau_ten).is_err() {
            loi.push(LoiCauHinh::MauTen);
        }
        if self.muc_luc.mau_ten.trim().is_empty() {
            loi.push(LoiCauHinh::MauTenMucLuc);
        }
        loi
    }

    /// Đọc từ nội dung file; khoá lạ bỏ qua, giá trị sai hoặc nhóm không hợp lệ → mặc định.
    pub fn phan_tich(noi_dung: &str) -> Self {
        let md = Self::default();
        let mut c = md.clone();
        // Chỉ file có `bt_da_chuyen=1` mới giữ danh sách profile đọc được; còn lại chuyển từ thông số cũ ở cuối
        c.boc_tach.da_chuyen = false;
        for dong in noi_dung.lines().map(str::trim).filter(|d| !d.is_empty() && !d.starts_with('#')) {
            let Some((k, v)) = dong.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let so = || v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite());
            let bool_ = || match v {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
            match k {
                _ if k.starts_with("he_so_a") => {
                    if let (Some(i), Some(x)) = (k["he_so_a".len()..].parse::<usize>().ok().filter(|i| *i < 8), so()) {
                        c.he_so[i] = x;
                    }
                }
                "ranh_gioi" => {
                    let ds: Vec<f64> = v.split(';').filter_map(|s| s.trim().replace(',', ".").parse().ok()).collect();
                    if let Ok(mang) = <[f64; 7]>::try_from(ds) {
                        c.ranh_gioi = mang;
                    }
                }
                "a0_lon" => match v {
                    "dien_tich" => c.a0_lon = A0Lon::DienTich,
                    "co_dinh" => c.a0_lon = A0Lon::CoDinh,
                    _ => {}
                },
                "a0_lon_he_so" => c.a0_lon_he_so = so().unwrap_or(c.a0_lon_he_so),
                "a0_nguong_mm" => c.a0_nguong_mm = so().unwrap_or(c.a0_nguong_mm),
                "quet_trang" => c.quet_trang = bool_().unwrap_or(c.quet_trang),
                "quet_ma" => c.quet_ma = bool_().unwrap_or(c.quet_ma),
                "quet_xoay" => c.quet_xoay = bool_().unwrap_or(c.quet_xoay),
                "quet_tach" => c.quet_tach = bool_().unwrap_or(c.quet_tach),
                "tu_nghi_tach" => c.tu_nghi_tach = v.to_string(),
                "nguong_trang" => c.nguong_trang = so().map_or(c.nguong_trang, |x| x as f32),
                "nguong_nghi" => c.nguong_nghi = so().map_or(c.nguong_nghi, |x| x as f32),
                "loai_ma" => match v {
                    "code128" => c.loai_ma = LoaiMa::Code128,
                    "qr" => c.loai_ma = LoaiMa::Qr,
                    "chu" => c.loai_ma = LoaiMa::Chu,
                    _ => {}
                },
                "ma_index" => c.ma_index = v.to_string(),
                "tin_cay_xoay" => c.tin_cay_xoay = so().map_or(c.tin_cay_xoay, |x| x as f32),
                "dpi_phan_tich" => c.dpi_phan_tich = v.parse().ok().filter(|d| DPI_PHAN_TICH.contains(d)).unwrap_or(DPI_PHAN_TICH_MAC_DINH),
                "thu_muc_ra" => c.thu_muc_ra = v.to_string(),
                "mau_ten" => c.mau_ten = if v == "{hoso}_part{n}" { MAU_TEN_MAC_DINH.to_string() } else { v.to_string() },
                "thu_muc_dich" => c.thu_muc_dich = v.to_string(),
                "ghi_ra" => c.ghi_ra = crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::tu_khoa(v).unwrap_or(c.ghi_ra),
                "so_bat_dau" => c.so_bat_dau = v.trim().parse().ok().filter(|n| *n <= 999_999).unwrap_or(c.so_bat_dau),
                "giu_ten_1vb" => c.giu_ten_1vb = bool_().unwrap_or(c.giu_ten_1vb),
                "tao_pdf_2_lop" => c.tao_pdf_2_lop = bool_().unwrap_or(c.tao_pdf_2_lop),
                "xem_pdfa" => c.xem_pdfa = bool_().unwrap_or(c.xem_pdfa),
                "da_chon_dau_ra" => c.da_chon_dau_ra = bool_().unwrap_or(false),
                "luu_nhan" => match v {
                    "tu_dong" => c.luu_nhan = LuuNhan::TuDong,
                    "bang_tay" => c.luu_nhan = LuuNhan::BangTay,
                    _ => {}
                },
                "rong_cot_trai" => c.rong_cot_trai = so().map_or(c.rong_cot_trai, |x| (x as f32).clamp(160.0, 520.0)),
                "nac_anh_hs" => c.co_anh_hs = so().map_or(c.co_anh_hs, |x| (x as u8).min(SO_NAC_ANH - 1)),
                "nac_anh_vb" => c.co_anh_vb = so().map_or(c.co_anh_vb, |x| (x as u8).min(SO_NAC_ANH - 1)),
                "ty_le_vb" => c.ty_le_vb = so().filter(|x| (10.0..=400.0).contains(x)).map_or(c.ty_le_vb, |x| x as u16),
                "che_do_vb" => match v {
                    "luoi" => c.che_do_vb = CheDoVb::Luoi,
                    "mot_trang" => c.che_do_vb = CheDoVb::MotTrang,
                    "hai_trang" => c.che_do_vb = CheDoVb::HaiTrang,
                    _ => {}
                },
                "an_dong_thu_muc" => c.an_dong_thu_muc = bool_().unwrap_or(c.an_dong_thu_muc),
                "ch_cua_so_nho" => c.ch_cua_so_nho = bool_().unwrap_or(c.ch_cua_so_nho),
                "ch_thu_ds" => c.ch_thu_ds = bool_().unwrap_or(c.ch_thu_ds),
                "tu_kiem_cap_nhat" => c.tu_kiem_cap_nhat = bool_().unwrap_or(c.tu_kiem_cap_nhat),
                "tc_so_cot" => c.tc_so_cot = v.trim().parse::<u8>().ok().filter(|n| (TC_SO_COT.0..=TC_SO_COT.2).contains(n)).unwrap_or(c.tc_so_cot),
                "tc_thu_tu" => c.tc_thu_tu = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect(),
                "nen_toi_uu" => c.nen.toi_uu_khong_mat = bool_().unwrap_or(c.nen.toi_uu_khong_mat),
                "nen_xam" => c.nen.tu_nhan_xam_den_trang = bool_().unwrap_or(c.nen.tu_nhan_xam_den_trang),
                "xg_lo_10" => c.xoa_ghim.lo_10 = bool_().unwrap_or(c.xoa_ghim.lo_10),
                "xg_tu_luu" => c.xoa_ghim.tu_luu_phut = so().map_or(c.xoa_ghim.tu_luu_phut, |x| (x as u16).min(120)),
                "xg_tung_trang" => c.xoa_ghim.tung_trang = bool_().unwrap_or(c.xoa_ghim.tung_trang),
                "xg_thu_nho" => c.xoa_ghim.thu_nho = bool_().unwrap_or(c.xoa_ghim.thu_nho),
                "xg_khung_dich" => c.xoa_ghim.khung_dich = bool_().unwrap_or(c.xoa_ghim.khung_dich),
                "xg_cuon_cung" => c.xoa_ghim.cuon_cung = bool_().unwrap_or(c.xoa_ghim.cuon_cung),
                "xg_kieu_bo" => match v {
                    "luoi_o" => c.xoa_ghim.kieu_bo = KieuBo::LuoiO,
                    "caro_cheo" => c.xoa_ghim.kieu_bo = KieuBo::CaroCheo,
                    _ => {}
                },
                "xg_nho_thuc_hien" => {
                    match v {
                        "nhan_ban" => c.xoa_ghim.nho_thuc_hien = Some((KieuGhi::NhanBan, false)),
                        "canh_file" => c.xoa_ghim.nho_thuc_hien = Some((KieuGhi::CanhFile, false)),
                        "ghi_de" => c.xoa_ghim.nho_thuc_hien = Some((KieuGhi::NhanBan, true)),
                        _ => {}
                    }
                }
                "xg_rong_ds" => c.xoa_ghim.rong_ds = so().map_or(c.xoa_ghim.rong_ds, |x| (x as f32).clamp(200.0, 520.0)),
                "sc_ho_so" => c.scan_canon.ho_so_json = v.to_string(),
                "sc_chon" => c.scan_canon.ho_so_chon = so().filter(|x| (0.0..=1000.0).contains(x)).map_or(c.scan_canon.ho_so_chon, |x| x as usize),
                "sc_luu" => c.scan_canon.luu_tru_json = v.to_string(),
                "sc_nguong_trang" => c.scan_canon.nguong_trang = so().filter(|x| (0.0..=100.0).contains(x)).map_or(c.scan_canon.nguong_trang, |x| x as f32),
                "sc_nguong_nghi" => c.scan_canon.nguong_nghi = so().filter(|x| (0.0..=100.0).contains(x)).map_or(c.scan_canon.nguong_nghi, |x| x as f32),
                "ml_thu_muc_ra" => c.muc_luc.thu_muc_ra = v.to_string(),
                "ml_mau_ten" => c.muc_luc.mau_ten = v.to_string(),
                "ml_ghi_de" => c.muc_luc.ghi_de = bool_().unwrap_or(c.muc_luc.ghi_de),
                "ml_kem_pdf" => c.muc_luc.kem_pdf = bool_().unwrap_or(c.muc_luc.kem_pdf),
                "ml_rong_trai" => c.muc_luc.rong_trai = so().map_or(c.muc_luc.rong_trai, |x| (x as f32).clamp(RONG_TRAI_ML.0, RONG_TRAI_ML.1)),
                "ml_file" => c.muc_luc.file = v.to_string(),
                "ml_sheet" => c.muc_luc.sheet = v.to_string(),
                "ml_dong_tieu_de" => c.muc_luc.dong_tieu_de = so().filter(|x| (1.0..=100_000.0).contains(x)).map_or(c.muc_luc.dong_tieu_de, |x| x as u32),
                "ml_mau" => c.muc_luc.mau = v.to_string(),
                "ml_bien" => c.muc_luc.bien = v.to_string(),
                _ if k.starts_with("gd_") => c.giao_dien.doc_khoa(&k[3..], v),
                _ if k.starts_with("bt_") => doc_boc_tach(&mut c.boc_tach, &k[3..], v),
                _ if k.starts_with(crate::chuc_nang::ky_so::core::cau_hinh::TIEN_TO) => c.ky_so.doc_khoa(&k[crate::chuc_nang::ky_so::core::cau_hinh::TIEN_TO.len()..], v),
                _ => {}
            }
        }
        c.ky_so.lam_sach();
        for loi in c.kiem_tra() {
            match loi {
                LoiCauHinh::HeSo(i) => c.he_so[i] = md.he_so[i],
                LoiCauHinh::RanhGioi => c.ranh_gioi = md.ranh_gioi,
                LoiCauHinh::A0Nguong => c.a0_nguong_mm = md.a0_nguong_mm,
                LoiCauHinh::Nguong => (c.nguong_trang, c.nguong_nghi) = (md.nguong_trang, md.nguong_nghi),
                LoiCauHinh::TinCay => c.tin_cay_xoay = md.tin_cay_xoay,
                LoiCauHinh::MauTen => c.mau_ten = md.mau_ten.clone(),
                LoiCauHinh::MauTenMucLuc => c.muc_luc.mau_ten = md.muc_luc.mau_ten.clone(),
                LoiCauHinh::A0LonHeSo => {}
            }
        }
        // Ngưỡng nghi trắng thấp hơn ngưỡng trắng là vô nghĩa: về mặc định cả hai
        if c.scan_canon.nguong_nghi < c.scan_canon.nguong_trang {
            (c.scan_canon.nguong_trang, c.scan_canon.nguong_nghi) = (md.scan_canon.nguong_trang, md.scan_canon.nguong_nghi);
        }
        // Sửa hệ số A0 có thể làm hệ số cố định thấp hơn → kiểm lại sau cùng
        if c.kiem_tra().contains(&LoiCauHinh::A0LonHeSo) {
            c.a0_lon_he_so = c.he_so[0];
        }
        // Nơi lưu Scan Canon bản cũ khai ba đích cố định: chuyển thành kho đã đăng nhập (một lần)
        if !c.scan_canon.luu_tru_json.trim().is_empty() {
            let mut luu = crate::chung::luu_tru_s3::luu_tru::CauHinhLuuTru::doc_json(&c.scan_canon.luu_tru_json);
            if crate::chung::luu_tru_s3::kho_dang_nhap::chuyen_luu_tru_scan_cu(&mut luu, &mut c.boc_tach.kho) {
                c.scan_canon.luu_tru_json = luu.ghi_json();
            }
        }
        // Sau khi đọc đủ mọi khoá `bt_*` (thứ tự dòng trong file không quan trọng)
        if let Some(d) = noi_dung.lines().find_map(|d| d.trim_start().strip_prefix("bt_ds_mo_hinh=")) {
            c.boc_tach.chuyen_gemini_lo(d);
        }
        if !c.boc_tach.da_chuyen {
            let co_cu = noi_dung.lines().any(|d| d.trim_start().starts_with("bt_"));
            c.boc_tach.chuyen_cau_hinh_cu(co_cu);
        }
        c.boc_tach.chuyen_sheet_kho();
        // Chưa từng tự chọn Kiểu lưu: bỏ giá trị ghi sẵn từ bản trước, dùng Cạnh file gốc
        if !c.da_chon_dau_ra {
            c.ghi_ra = crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::CanhGocThuMuc;
            c.giu_ten_1vb = false;
        }
        c
    }

    pub fn noi_dung(&self) -> String {
        let bool_ = |b: bool| if b { "1" } else { "0" };
        let mut s = String::from("# Cấu hình sohoa-sm (sửa trong app: menu Cấu hình)\n");
        for (i, h) in self.he_so.iter().enumerate() {
            s += &format!("he_so_a{i}={h}\n");
        }
        s += &format!("ranh_gioi={}\n", self.ranh_gioi.iter().map(f64::to_string).collect::<Vec<_>>().join(";"));
        s += &format!("a0_lon={}\n", if self.a0_lon == A0Lon::DienTich { "dien_tich" } else { "co_dinh" });
        s += &format!("a0_lon_he_so={}\na0_nguong_mm={}\n", self.a0_lon_he_so, self.a0_nguong_mm);
        s += &format!("quet_trang={}\nquet_ma={}\nquet_xoay={}\n", bool_(self.quet_trang), bool_(self.quet_ma), bool_(self.quet_xoay));
        s += &format!("quet_tach={}\ntu_nghi_tach={}\n", bool_(self.quet_tach), self.tu_nghi_tach);
        s += &format!("nguong_trang={:.2}\nnguong_nghi={:.2}\n", self.nguong_trang, self.nguong_nghi);
        s += &format!(
            "loai_ma={}\n",
            match self.loai_ma {
                LoaiMa::Code128 => "code128",
                LoaiMa::Qr => "qr",
                LoaiMa::Chu => "chu",
            }
        );
        s += &format!("ma_index={}\ntin_cay_xoay={:.2}\ndpi_phan_tich={}\n", self.ma_index, self.tin_cay_xoay, self.dpi_phan_tich);
        s += &format!("thu_muc_ra={}\nmau_ten={}\n", self.thu_muc_ra, self.mau_ten);
        s += &format!("thu_muc_dich={}\nghi_ra={}\nso_bat_dau={}\ngiu_ten_1vb={}\nda_chon_dau_ra={}\ntao_pdf_2_lop={}\nxem_pdfa={}\n", self.thu_muc_dich, self.ghi_ra.khoa(), self.so_bat_dau, bool_(self.giu_ten_1vb), bool_(self.da_chon_dau_ra), bool_(self.tao_pdf_2_lop), bool_(self.xem_pdfa));
        s += &format!("luu_nhan={}\n", if self.luu_nhan == LuuNhan::TuDong { "tu_dong" } else { "bang_tay" });
        s += &format!("rong_cot_trai={}\nnac_anh_hs={}\nnac_anh_vb={}\nty_le_vb={}\n", self.rong_cot_trai, self.co_anh_hs, self.co_anh_vb, self.ty_le_vb);
        s += &format!(
            "che_do_vb={}\n",
            match self.che_do_vb {
                CheDoVb::Luoi => "luoi",
                CheDoVb::MotTrang => "mot_trang",
                CheDoVb::HaiTrang => "hai_trang",
            }
        );
        s += &format!("an_dong_thu_muc={}\n", bool_(self.an_dong_thu_muc));
        s += &format!("ch_cua_so_nho={}\nch_thu_ds={}\n", bool_(self.ch_cua_so_nho), bool_(self.ch_thu_ds));
        if !self.tu_kiem_cap_nhat {
            s += "tu_kiem_cap_nhat=0\n";
        }
        if !self.tc_thu_tu.is_empty() {
            s += &format!("tc_thu_tu={}\n", self.tc_thu_tu.join(","));
        }
        if self.tc_so_cot != TC_SO_COT.1 {
            s += &format!("tc_so_cot={}\n", self.tc_so_cot);
        }
        s += &self.giao_dien.ghi_khoa();
        s += &format!("nen_toi_uu={}\nnen_xam={}\n", bool_(self.nen.toi_uu_khong_mat), bool_(self.nen.tu_nhan_xam_den_trang));
        let x = &self.xoa_ghim;
        s += &format!(
            "xg_lo_10={}\nxg_tu_luu={}\nxg_tung_trang={}\nxg_thu_nho={}\nxg_khung_dich={}\nxg_cuon_cung={}\nxg_rong_ds={}\nxg_kieu_bo={}\n",
            bool_(x.lo_10),
            x.tu_luu_phut,
            bool_(x.tung_trang),
            bool_(x.thu_nho),
            bool_(x.khung_dich),
            bool_(x.cuon_cung),
            x.rong_ds,
            match x.kieu_bo {
                KieuBo::LuoiO => "luoi_o",
                KieuBo::CaroCheo => "caro_cheo",
            }
        );
        if let Some((kieu, ghi_de)) = x.nho_thuc_hien {
            let v = match (ghi_de, kieu) {
                (true, _) => "ghi_de",
                (false, KieuGhi::CanhFile) => "canh_file",
                (false, KieuGhi::NhanBan) => "nhan_ban",
            };
            s += &format!("xg_nho_thuc_hien={v}\n");
        }
        let m = &self.muc_luc;
        s += &format!("ml_thu_muc_ra={}\nml_mau_ten={}\nml_ghi_de={}\nml_kem_pdf={}\nml_rong_trai={}\n", m.thu_muc_ra, m.mau_ten, bool_(m.ghi_de), bool_(m.kem_pdf), m.rong_trai);
        s += &format!("ml_file={}\nml_sheet={}\nml_dong_tieu_de={}\nml_mau={}\nml_bien={}\n", m.file, m.sheet, m.dong_tieu_de, m.mau, m.bien);
        s += &ghi_boc_tach(&self.boc_tach);
        let sc = &self.scan_canon;
        // Hồ sơ là JSON một dòng; ký tự xuống dòng (nếu lọt vào) bỏ đi để không làm hỏng định dạng khoá=giá trị
        s += &format!("sc_ho_so={}\nsc_luu={}\nsc_chon={}\nsc_nguong_trang={:.2}\nsc_nguong_nghi={:.2}\n", sc.ho_so_json.replace(['\r', '\n'], ""), sc.luu_tru_json.replace(['\r', '\n'], ""), sc.ho_so_chon, sc.nguong_trang, sc.nguong_nghi);
        s += &self.ky_so.ghi_khoa();
        s
    }

    /// Quy tắc xếp khổ / quy A4 cho màn Đếm và CLI đếm. Giá trị mặc định → đúng công thức cũ (kết quả giống hệt).
    /// Đầu ra khi tách (kiểu Ghi ra, số bắt đầu, giữ tên gốc).
    pub fn dau_ra(&self) -> crate::chuc_nang::tach_van_ban::core::dau_ra::DauRa {
        crate::chuc_nang::tach_van_ban::core::dau_ra::DauRa { ghi_ra: self.ghi_ra, so_bat_dau: self.so_bat_dau, giu_ten: self.giu_ten_1vb }
    }

    /// Thư mục đích khi tách thư mục `nguon` (kiểu cạnh gốc: chính thư mục nguồn).
    pub fn thu_muc_dich_tach(&self, nguon: &std::path::Path) -> Result<std::path::PathBuf, String> {
        crate::chuc_nang::tach_van_ban::core::dau_ra::thu_muc_dich(nguon, &self.thu_muc_ra, &self.thu_muc_dich, self.ghi_ra)
    }

    pub fn quy_tac(&self) -> crate::chung::pdf::dem::QuyTac {
        use crate::chung::pdf::dem::{A0Lon as A0, QuyTac, NGUONG_A0_THEO_DIEN_TICH, PT_MOI_MM};
        QuyTac {
            he_so: self.he_so,
            ranh_gioi_mm: (self.ranh_gioi != RANH_GIOI_MAC_DINH).then_some(self.ranh_gioi),
            a0_nguong_pt: if self.a0_nguong_mm == A0_NGUONG_MAC_DINH { NGUONG_A0_THEO_DIEN_TICH } else { self.a0_nguong_mm * PT_MOI_MM },
            a0_lon: match self.a0_lon {
                A0Lon::DienTich => A0::DienTich,
                A0Lon::CoDinh => A0::CoDinh(self.a0_lon_he_so),
            },
        }
    }

    /// Cấu hình phân tích trang (ngưỡng % → tỷ lệ). Cụm ký tự (chưa hỗ trợ) → không đọc mã.
    pub fn cau_hinh_phan_tich(&self) -> crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich {
        crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich {
            quet_trang: self.quet_trang,
            quet_ma: self.quet_ma && self.loai_ma != LoaiMa::Chu,
            loai_ma: self.loai_ma,
            quet_xoay: self.quet_xoay,
            quet_chu: self.quet_tach,
            tu_nghi_tach: crate::chung::phan_tich::khop_tu::tach_cum(&self.tu_nghi_tach),
            ma_index: self.ma_index.clone(),
            nguong_trang: self.nguong_trang / 100.0,
            nguong_nghi: self.nguong_nghi / 100.0,
            tin_cay_xoay: self.tin_cay_xoay,
            dpi: self.dpi_phan_tich as f32,
        }
    }
}

/// File cấu hình: chỉ 1 chỗ, cùng gốc với dữ liệu app (thư mục người dùng; không ghi được thì thư mục tạm dự phòng),
/// không phụ thuộc chỗ đặt file chạy. Bản trước 2.3 đặt cạnh file chạy — không đọc nữa (cài mới bắt đầu bằng mặc định).
fn file_cau_hinh() -> Option<PathBuf> {
    Some(crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeDieuHanh {
    Windows,
    MacOs,
    Linux,
}

/// Thư mục dữ liệu + cấu hình của app trên máy này. Windows dùng `%LOCALAPPDATA%` (không phải `%APPDATA%` = Roaming:
/// khoá API mã hoá theo máy sẽ hỏng khi profile đi theo người sang máy khác, cache làm phình profile).
fn thu_muc_nguoi_dung_tu(he: HeDieuHanh, bien: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let goc = match he {
        HeDieuHanh::Windows => PathBuf::from(bien("LOCALAPPDATA")?),
        HeDieuHanh::MacOs => PathBuf::from(bien("HOME")?).join("Library/Application Support"),
        HeDieuHanh::Linux => bien("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(bien("HOME")?).join(".config")))?,
    };
    Some(goc.join("sohoa-sm"))
}

/// Test: thư mục tạm riêng của tiến trình test — không bao giờ chạm dữ liệu / cấu hình / license thật của máy dev.
pub(crate) fn thu_muc_nguoi_dung() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("dema4_test_{}", std::process::id())).join("sohoa-sm"));
    }
    let he = if cfg!(windows) {
        HeDieuHanh::Windows
    } else if cfg!(target_os = "macos") {
        HeDieuHanh::MacOs
    } else {
        HeDieuHanh::Linux
    };
    thu_muc_nguoi_dung_tu(he, |k| std::env::var_os(k))
}

/// Đọc file đầu tiên có trong danh sách; không có file nào → mặc định.
pub fn doc_tu(cho: &[PathBuf]) -> CauHinh {
    cho.iter().find_map(|p| std::fs::read_to_string(p).ok()).map(|s| CauHinh::phan_tich(&s)).unwrap_or_default()
}

pub fn doc() -> CauHinh {
    doc_tu(&file_cau_hinh().into_iter().collect::<Vec<_>>())
}

fn ghi_file(p: &Path, noi_dung: &str) -> std::io::Result<()> {
    if let Some(cha) = p.parent() {
        std::fs::create_dir_all(cha)?;
    }
    let tam = p.with_extension("cfg.tmp");
    std::fs::write(&tam, noi_dung)?;
    an_hien(p, false); // Windows không cho thay file đang ẩn → bỏ ẩn bản cũ trước khi đổi tên đè
    std::fs::rename(&tam, p).inspect_err(|_| {
        let _ = std::fs::remove_file(&tam);
    })?;
    an_hien(p, true);
    Ok(())
}

/// Bật / tắt thuộc tính Hidden (chỉ Windows; macOS / Linux ẩn nhờ dấu chấm đầu tên). Lỗi bỏ qua.
#[cfg(windows)]
fn an_hien(p: &Path, an: bool) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, INVALID_FILE_ATTRIBUTES};
    let ten: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let tt = GetFileAttributesW(ten.as_ptr());
        if tt != INVALID_FILE_ATTRIBUTES {
            SetFileAttributesW(ten.as_ptr(), if an { tt | FILE_ATTRIBUTE_HIDDEN } else { tt & !FILE_ATTRIBUTE_HIDDEN });
        }
    }
}

#[cfg(not(windows))]
fn an_hien(_p: &Path, _an: bool) {}

/// Ghi vào chỗ đầu tiên ghi được; trả đường dẫn đã ghi. Ghi được chỗ sau thì xoá bản cũ ở chỗ trước
/// (nếu xoá được) để lần đọc sau không lấy nhầm bản cũ.
pub fn ghi_vao(c: &CauHinh, cho: &[PathBuf]) -> std::io::Result<PathBuf> {
    let noi_dung = c.noi_dung();
    let mut loi = std::io::Error::other("không có chỗ ghi cấu hình");
    for (i, p) in cho.iter().enumerate() {
        match ghi_file(p, &noi_dung) {
            Ok(()) => {
                for cu in &cho[..i] {
                    let _ = std::fs::remove_file(cu);
                }
                return Ok(p.clone());
            }
            Err(e) => loi = e,
        }
    }
    Err(loi)
}

pub fn ghi(c: &CauHinh) -> std::io::Result<PathBuf> {
    ghi_vao(c, &file_cau_hinh().into_iter().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_cfg_{}_{ten}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn mau_ten_mac_dinh_cu_doi_sang_moi() {
        assert_eq!(CauHinh::phan_tich("mau_ten={hoso}_part{n}\n").mau_ten, MAU_TEN_MAC_DINH);
        assert_eq!(CauHinh::phan_tich("mau_ten={hoso}-{n3}\n").mau_ten, "{hoso}-{n3}", "mẫu người dùng tự đặt giữ nguyên");
    }

    #[test]
    fn mac_dinh_hop_le_va_khu_hoi_moi_khoa() {
        assert!(CauHinh::default().kiem_tra().is_empty());
        assert_eq!(CauHinh::phan_tich(&CauHinh::default().noi_dung()), CauHinh::default());
        let c = CauHinh {
            he_so: [20.0, 9.0, 4.5, 2.0, 1.0, 0.5, 0.25, 0.1],
            ranh_gioi: [1100.0, 700.0, 500.0, 380.0, 250.0, 180.0, 120.0],
            a0_lon: A0Lon::CoDinh,
            a0_lon_he_so: 24.0,
            a0_nguong_mm: 1500.0,
            quet_trang: false,
            quet_ma: true,
            quet_xoay: false,
            quet_tach: true,
            tu_nghi_tach: "=QUYẾT ĐỊNH; Số: */QĐ".into(),
            nguong_trang: 0.75,
            nguong_nghi: 4.0,
            loai_ma: LoaiMa::Qr,
            ma_index: String::new(),
            tin_cay_xoay: 0.95,
            dpi_phan_tich: 100,
            thu_muc_ra: r"D:\Kết quả".into(),
            thu_muc_dich: r"E:\Văn bản tách".into(),
            mau_ten: "{hoso}-{n3}".into(),
            ghi_ra: crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::CanhGocThuMuc,
            so_bat_dau: 0,
            giu_ten_1vb: true,
            tao_pdf_2_lop: true,
            xem_pdfa: true,
            da_chon_dau_ra: true,
            luu_nhan: LuuNhan::BangTay,
            rong_cot_trai: 333.0,
            co_anh_hs: 6,
            co_anh_vb: 0,
            ty_le_vb: 150,
            che_do_vb: CheDoVb::HaiTrang,
            an_dong_thu_muc: true,
            ch_cua_so_nho: true,
            ch_thu_ds: true,
            tu_kiem_cap_nhat: false,
            tc_thu_tu: vec!["xoa_ghim".into(), "dem".into()],
            tc_so_cot: 6,
            giao_dien: CauHinhGiaoDien { mau: MauGiaoDien::CoDien, mau_nhan: 2, gon: true, ..Default::default() },
            muc_luc: CauHinhMucLuc {
                thu_muc_ra: r"E:\Mục lục".into(),
                mau_ten: "ML-{so_ho_so}".into(),
                ghi_de: false,
                kem_pdf: true,
                rong_trai: 412.0,
                file: r"G:\Biên mục=1.xlsx".into(),
                sheet: "Sheet 2".into(),
                dong_tieu_de: 4,
                mau: r"D:\Mẫu riêng.docx".into(),
                bien: crate::chuc_nang::muc_luc::core::RangBuoc { cot_nhom: "Số HS".into(), bien: vec![("a".into(), crate::chuc_nang::muc_luc::core::Nguon::Hang("x=y".into()))] }.json(),
            },
            boc_tach: {
                let mut b = CauHinhBocTach { mac_dinh: Some(NhaCungCap::Gemini), dpi: 150, canh_toi_da: 1600, jpeg: 85, ..Default::default() };
                *b.mo_hinh_mut(NhaCungCap::NoiBo) = MoHinhBocTach { dia_chi: "http://192.168.1.5:8001/v1".into(), model: "5CD-AI/Vintern-1B-v3_5".into(), song_song: 1, cho_s: 300, max_tokens: 768, vertex: false, yeu_cau_phut: 0 };
                b.mo_hinh_mut(NhaCungCap::Gemini).model = "gemini-2.5-pro".into();
                b.mo_hinh_mut(NhaCungCap::Gemini).vertex = false;
                b.sheet_cach = CachGhiSheet::AppsScript;
                (b.ghi_sheet, b.sheet_file_khoa) = (true, r"D:\khoa=1.json".into());
                use crate::chung::luu_tru_s3::kho_dang_nhap::{KhoDangNhap, ViTriKho};
                use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
                b.kho = vec![
                    KhoDangNhap { ma: "a1b2c3d4".into(), ten: "RustFS 10.20.0.36=1".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.20.0.36:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: Some(ViTriKho { bucket: "kho=1".into(), tien_to: "boc/2026/".into(), vung: String::new() }), goi_y_khoa: String::new() },
                    KhoDangNhap { ma: "e5f6a7b8".into(), ten: "Amazon S3 – AKIA…".into(), loai: LoaiLuuTru::S3, dia_chi: String::new(), khong_liet_ke_bucket: true, lan_cuoi: None, goi_y_khoa: String::new() },
                ];
                b
            },
            scan_canon: CauHinhScanCanon { ho_so_json: r#"[{"ten":"Hồ sơ A=1","dpi":300}]"#.into(), ho_so_chon: 2, nguong_trang: 0.5, nguong_nghi: 2.5, luu_tru_json: r#"{"loai":"S3","kho_ma":"k=1","vi_tri":{"bucket":"b=1","tien_to":"x/","vung":"ap-southeast-1"}}"#.into() },
            xoa_ghim: CauHinhXoaGhim { lo_10: false, tu_luu_phut: 5, tung_trang: true, thu_nho: false, khung_dich: false, cuon_cung: false, rong_ds: 360.0, kieu_bo: KieuBo::CaroCheo, nho_thuc_hien: Some((KieuGhi::CanhFile, false)) },
            nen: CauHinhNen { toi_uu_khong_mat: false, tu_nhan_xam_den_trang: true },
            ky_so: CauHinhKySo { ly_do: "Phê duyệt".into(), tsa: "https://tsa.example.vn/x".into(), nho_pin: true, ..Default::default() },
        };
        assert!(c.kiem_tra().is_empty(), "{:?}", c.kiem_tra());
        assert_eq!(CauHinh::phan_tich(&c.noi_dung()), c);
        for loai in [LoaiMa::Code128, LoaiMa::Chu] {
            let c = CauHinh { loai_ma: loai, ..Default::default() };
            assert_eq!(CauHinh::phan_tich(&c.noi_dung()).loai_ma, loai);
        }
    }

    #[test]
    fn kho_da_dang_nhap_mac_dinh_rong_va_khong_chua_khoa_bi_mat() {
        use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;
        use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
        assert!(CauHinh::phan_tich("dem=1\n").boc_tach.kho.is_empty());
        let mut c = CauHinh::default();
        c.boc_tach.kho = vec![KhoDangNhap { ma: "k1".into(), ten: "RustFS a".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.0.0.5:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }];
        let nd = c.noi_dung();
        assert!(nd.contains("bt_kho=[{"));
        assert!(!nd.contains("secret") && !nd.contains("access") && !nd.contains("bt_nguon"), "khoá truy cập không vào file cấu hình");
        assert_eq!(CauHinh::phan_tich(&nd).boc_tach.kho, c.boc_tach.kho);
        assert!(CauHinh::phan_tich("bt_kho=hong\n").boc_tach.kho.is_empty(), "JSON hỏng không làm hỏng file");
    }

    #[test]
    fn cau_hinh_cu_ba_dich_chuyen_thanh_kho_mot_lan() {
        use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
        let cu = "bt_nguon=kho_s3\nbt_nguon_kho={\"loai\":\"Gcs\",\"thu_muc\":\"/x\",\"minio\":{\"endpoint\":\"http://10.0.0.5:9000\",\"bucket\":\"b\",\"tien_to\":\"boc\"},\"gcs\":{\"bucket\":\"gk\"}}\ndem=1\n";
        let c = CauHinh::phan_tich(cu);
        let ma: Vec<_> = c.boc_tach.kho.iter().map(|k| (k.ma.as_str(), k.loai)).collect();
        assert_eq!(ma, [("minio", LoaiLuuTru::MinIo), ("gcs", LoaiLuuTru::Gcs)]);
        assert_eq!(c.boc_tach.kho[0].dia_chi, "http://10.0.0.5:9000");
        assert_eq!(c.boc_tach.kho[0].lan_cuoi.as_ref().map(|v| (v.bucket.as_str(), v.tien_to.as_str())), Some(("b", "boc/")));
        // Ghi lại ở dạng mới; đọc lại không nhân đôi
        let nd = c.noi_dung();
        assert!(nd.contains("bt_kho=") && !nd.contains("bt_nguon"));
        assert_eq!(CauHinh::phan_tich(&nd).boc_tach.kho, c.boc_tach.kho);
        // File có cả hai dạng: dạng mới thắng, dù đứng trước hay sau
        let moi = "bt_kho=[{\"ma\":\"k9\",\"loai\":\"S3\",\"ten\":\"Amazon S3\"}]\n";
        for gop in [format!("{moi}{cu}"), format!("{cu}{moi}")] {
            let k = CauHinh::phan_tich(&gop).boc_tach.kho;
            assert_eq!(k.iter().map(|x| x.ma.as_str()).collect::<Vec<_>>(), ["k9"], "{gop}");
        }
        assert!(CauHinh::phan_tich("bt_nguon_kho=hong\nbt_nguon=gcs\n").boc_tach.kho.is_empty());
    }

    #[test]
    fn noi_luu_scan_canon_cu_chuyen_thanh_kho_chung_mot_lan_khong_lam_hong_file() {
        use crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho;
        use crate::chung::luu_tru_s3::luu_tru::{CauHinhLuuTru, LoaiLuuTru};
        let cu = "dem=1\nsc_luu={\"loai\":\"MinIo\",\"thu_muc\":\"/quet\",\"minio\":{\"endpoint\":\"http://10.0.0.5:9000\",\"vung\":\"us-east-1\",\"bucket\":\"kho\",\"tien_to\":\"scan\"}}\nbt_kho=[{\"ma\":\"k9\",\"loai\":\"S3\",\"ten\":\"Amazon S3\"}]\n";
        let c = CauHinh::phan_tich(cu);
        assert_eq!(c.boc_tach.kho.iter().map(|k| k.ma.as_str()).collect::<Vec<_>>(), ["k9", "sc-minio"], "kho của Scan Canon vào danh sách chung, không đè kho đã có");
        assert_eq!(c.boc_tach.kho[1].dia_chi, "http://10.0.0.5:9000");
        let luu = CauHinhLuuTru::doc_json(&c.scan_canon.luu_tru_json);
        assert_eq!((luu.loai, luu.kho_ma.as_str(), luu.thu_muc.as_str()), (LoaiLuuTru::MinIo, "sc-minio", "/quet"));
        assert_eq!(luu.vi_tri, ViTriKho { bucket: "kho".into(), tien_to: "scan/".into(), vung: String::new() });
        assert!(luu.minio.endpoint.is_empty(), "đích cũ đã để trống");
        // Ghi rồi đọc lại: không nhân đôi, không đổi
        let nd = c.noi_dung();
        assert!(!nd.contains("secret") && !nd.contains("access"));
        let lai = CauHinh::phan_tich(&nd);
        assert_eq!((lai.boc_tach.kho.clone(), lai.scan_canon.luu_tru_json.clone()), (c.boc_tach.kho.clone(), c.scan_canon.luu_tru_json.clone()));
        // Đăng xuất kho đó rồi đọc lại: không bị chuyển lại
        let mut sau = lai;
        sau.boc_tach.kho.retain(|k| k.ma != "sc-minio");
        assert_eq!(CauHinh::phan_tich(&sau.noi_dung()).boc_tach.kho.len(), 1);
        // JSON hỏng / cấu hình mới không bị đụng
        for hong in ["sc_luu=hong\n", "sc_luu=\n", "sc_luu={\"loai\":\"OCung\"}\n"] {
            assert!(CauHinh::phan_tich(hong).boc_tach.kho.is_empty(), "{hong:?}");
        }
        assert_eq!(CauHinh::phan_tich("sc_luu=hong\n").scan_canon.luu_tru_json, "hong");
    }

    #[test]
    fn noi_ket_qua_boc_tach_di_roi_ve_va_hong_thi_bo() {
        use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;
        assert_eq!(CauHinh::phan_tich("dem=1\n").boc_tach.noi_ket_qua, None);
        let mut c = CauHinh::default();
        c.boc_tach.noi_ket_qua = Some(NguonKho { ma_kho: "k1".into(), bucket: "ket=qua".into(), tien_to: "a/b/".into(), vung: "us-east-1".into() });
        let nd = c.noi_dung();
        assert!(nd.contains("bt_noi_ket_qua={"));
        assert_eq!(CauHinh::phan_tich(&nd).boc_tach.noi_ket_qua, c.boc_tach.noi_ket_qua);
        assert!(!CauHinh::default().noi_dung().contains("bt_noi_ket_qua"), "mặc định thì không ghi");
        for hong in ["bt_noi_ket_qua=hong\n", "bt_noi_ket_qua={\"ma_kho\":\"\",\"bucket\":\"b\"}\n", "bt_noi_ket_qua={\"ma_kho\":\"k\",\"bucket\":\" \"}\n"] {
            assert_eq!(CauHinh::phan_tich(hong).boc_tach.noi_ket_qua, None, "{hong:?}");
        }
    }

    #[test]
    fn khoa_scan_canon_di_roi_ve_va_thieu_thi_mac_dinh() {
        let md = CauHinhScanCanon::default();
        assert_eq!(CauHinh::phan_tich("dem=1\n").scan_canon, md, "khoá thiếu → mặc định");
        let c = CauHinh::phan_tich("sc_ho_so=[{\"ten\":\"a=b\"}]\nsc_luu={\"loai\":\"OCung\"}\nsc_chon=3\nsc_nguong_trang=0.8\nsc_nguong_nghi=2.9\n");
        assert_eq!(c.scan_canon, CauHinhScanCanon { ho_so_json: "[{\"ten\":\"a=b\"}]".into(), ho_so_chon: 3, nguong_trang: 0.8, nguong_nghi: 2.9, luu_tru_json: "{\"loai\":\"OCung\"}".into() });
        assert_eq!(CauHinh::phan_tich(&c.noi_dung()).scan_canon, c.scan_canon, "ghi rồi đọc lại");
        assert_eq!(CauHinh::phan_tich("sc_nguong_trang=abc\nsc_nguong_nghi=500\nsc_chon=-1\n").scan_canon, md, "giá trị sai / ngoài khoảng bị bỏ");
        let nguoc = CauHinh::phan_tich("sc_nguong_trang=5\nsc_nguong_nghi=2\n").scan_canon;
        assert_eq!((nguoc.nguong_trang, nguoc.nguong_nghi), (md.nguong_trang, md.nguong_nghi), "nghi < trắng → mặc định");
    }

    #[test]
    fn ky_so_mac_dinh_khong_ghi_khoa_va_file_cu_van_doc_duoc() {
        assert!(!CauHinh::default().noi_dung().contains("ky_so."));
        // File của bản 2.9.0 (không có khoá ky_so.*) → cấu hình Ký số mặc định
        assert_eq!(CauHinh::phan_tich("he_so_a0=20\nxg_lo_10=0\n").ky_so, CauHinhKySo::default());
        // Khoá lạ của nhóm bị bỏ qua, không ảnh hưởng khoá khác
        let c = CauHinh::phan_tich("ky_so.xyz=1\nky_so.nho_pin=1\nxg_lo_10=0\n");
        assert!(c.ky_so.nho_pin && !c.xoa_ghim.lo_10);
    }

    #[test]
    fn ky_so_ghi_doc_lai_va_json_mau_co_dau_bang() {
        use crate::chuc_nang::ky_so::core::cau_hinh::SignatureProfile;
        let mau = SignatureProfile { name: "Mẫu a=b".into(), scale: 90, ..Default::default() };
        let c = CauHinh { ky_so: CauHinhKySo { tsa: "https://tsa.example.vn/x".into(), mau: vec![mau], nho_pin: true, pkcs11_them: "/a.dylib;/b.dylib".into(), ..Default::default() }, ..Default::default() };
        let nd = c.noi_dung();
        assert!(nd.lines().any(|d| d.starts_with("ky_so.mau=[")), "{nd}");
        assert_eq!(CauHinh::phan_tich(&nd), c);
        // Giá trị sai bị làm sạch khi đọc
        let sai = CauHinh::phan_tich("ky_so.tsa=ftp://x\nky_so.mau=hong\nky_so.song_song=99\n").ky_so;
        assert_eq!(sai.tsa, "http://tsa.ca.gov.vn/");
        assert_eq!(sai.mau, crate::chuc_nang::ky_so::core::cau_hinh::default_profiles());
        assert_eq!(sai.song_song, 8);
    }

    #[test]
    fn giao_dien_mac_dinh_khong_ghi_khoa_va_file_cu_la_red_hat() {
        assert!(!CauHinh::default().noi_dung().contains("gd_"));
        let c = CauHinh::phan_tich("he_so_a0=20\nch_thu_ds=1\n");
        assert_eq!(c.giao_dien, CauHinhGiaoDien::default());
        assert_eq!(c.giao_dien.mau, MauGiaoDien::RedHat);
        assert_eq!((c.giao_dien.co_chu, c.giao_dien.thu_phong, c.giao_dien.mau_nhan), (14, 100, 0));
        assert!(c.giao_dien.mau_chuc_nang && c.giao_dien.hieu_ung && !c.giao_dien.gon && !c.giao_dien.nho_cua_so);
    }

    #[test]
    fn giao_dien_ghi_doc_lai() {
        let gd = CauHinhGiaoDien {
            mau: MauGiaoDien::CoDien,
            phong: "Roboto".into(),
            co_chu: 18,
            mau_nhan: 3,
            mau_chuc_nang: false,
            bo_tam: 8,
            gon: true,
            hieu_ung: false,
            thu_phong: 125,
            nho_cua_so: true,
            cua_so: Some(CuaSoNho { x: 40.0, y: 60.0, rong: 1100.0, cao: 780.0 }),
        };
        let c = CauHinh { giao_dien: gd.clone(), ..Default::default() };
        assert_eq!(CauHinh::phan_tich(&c.noi_dung()).giao_dien, gd);
    }

    #[test]
    fn giao_dien_gia_tri_sai_ve_mac_dinh() {
        let c = CauHinh::phan_tich("gd_mau=la\ngd_phong=Comic\ngd_co_chu=20\ngd_mau_nhan=9\ngd_thu_phong=500\ngd_gon=x\ngd_nho_cua_so=1\ngd_cua_so=1,2,3\n");
        assert_eq!(c.giao_dien, CauHinhGiaoDien { nho_cua_so: true, ..Default::default() });
        // Cỡ chữ bậc cũ (13 / 15) về bậc gần nhất của thang 12 / 14 / 16 / 18; bo góc ngoài danh sách bỏ
        assert_eq!(CauHinh::phan_tich("gd_co_chu=13\n").giao_dien.co_chu, 12);
        assert_eq!(CauHinh::phan_tich("gd_co_chu=15\n").giao_dien.co_chu, 16);
        assert_eq!(CauHinh::phan_tich("gd_bo_tam=5\n").giao_dien.bo_tam, 16);
        // Cửa sổ lệch khỏi màn hình hoặc quá nhỏ: bỏ, mở như lần đầu
        for sai in ["gd_cua_so=0,-500,1000,700", "gd_cua_so=-3000,10,1000,700", "gd_cua_so=0,0,100,100", "gd_cua_so=nan,0,1000,700"] {
            assert_eq!(CauHinh::phan_tich(&format!("gd_nho_cua_so=1\n{sai}\n")).giao_dien.cua_so, None, "{sai}");
        }
        // Tắt nhớ cửa sổ thì không ghi vị trí
        let c = CauHinh { giao_dien: CauHinhGiaoDien { cua_so: Some(CuaSoNho { x: 0.0, y: 0.0, rong: 900.0, cao: 600.0 }), ..Default::default() }, ..Default::default() };
        assert!(!c.noi_dung().contains("gd_"));
    }

    #[test]
    fn tc_thu_tu_ghi_doc_lai_va_mac_dinh_khong_ghi_khoa() {
        assert!(!CauHinh::default().noi_dung().contains("tc_thu_tu"));
        let c = CauHinh { tc_thu_tu: vec!["xoa_ghim".into(), "dem".into(), "tach".into()], ..Default::default() };
        assert!(c.noi_dung().contains("tc_thu_tu=xoa_ghim,dem,tach\n"));
        assert_eq!(CauHinh::phan_tich(&c.noi_dung()).tc_thu_tu, c.tc_thu_tu);
        assert_eq!(CauHinh::phan_tich("tc_thu_tu= dem , ,tach,\n").tc_thu_tu, ["dem", "tach"]);
    }

    #[test]
    fn file_cu_khong_co_tc_thu_tu_la_rong() {
        assert!(CauHinh::phan_tich("loai_ma=qr\nch_thu_ds=1\n").tc_thu_tu.is_empty());
    }

    #[test]
    fn boc_tach_gia_tri_ngoai_khoang_ve_mac_dinh() {
        let c = CauHinh::phan_tich("bt_dpi=9999\nbt_noi_bo_song_song=0\nbt_gemini_cho=5\nbt_mac_dinh=khong_co\nbt_claude_model=claude-haiku-4-5\nbt_open_router_x=1");
        assert_eq!(c.boc_tach.dpi, 200);
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::NoiBo).song_song, 1);
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::Gemini).cho_s, 60);
        assert_eq!(c.boc_tach.mac_dinh, Some(NhaCungCap::NoiBo), "chưa chọn → máy chủ nội bộ");
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::NoiBo).dia_chi, "http://10.20.0.36:8001/v1");
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::NoiBo).model, "5CD-AI/Vintern-1B-v3_5");
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::Claude).model, "claude-haiku-4-5");
        assert!(!c.noi_dung().to_lowercase().contains("khoa_api"), "khoá API không bao giờ nằm trong file cấu hình");
        // Địa chỉ dịch vụ đám mây sửa được nhưng phải https (khoá API không đi kết nối không mã hoá)
        let c = CauHinh::phan_tich("bt_gemini_dia_chi=https://proxy.example/v1/publishers/google/models\nbt_claude_dia_chi=http://ke-gian.example\n");
        assert_eq!(c.boc_tach.ket_noi(NhaCungCap::Claude, "k").dia_chi, "https://api.anthropic.com/v1", "http → bỏ, dùng mặc định");
        assert_eq!(c.boc_tach.ket_noi(NhaCungCap::Gemini, "k").dia_chi, "https://proxy.example/v1/publishers/google/models");
        assert!(c.noi_dung().contains("bt_gemini_dia_chi=https://proxy.example"), "địa chỉ dịch vụ đám mây được lưu");
        assert_eq!(CauHinh::default().boc_tach.ket_noi(NhaCungCap::Gemini, "k").dia_chi, crate::chuc_nang::boc_tach::core::mo_hinh::DIA_CHI_VERTEX, "Gemini mặc định Vertex AI");
        assert_eq!(c.boc_tach.mo_hinh(NhaCungCap::Claude).model, "claude-haiku-4-5", "có sẵn model mặc định");
        assert_eq!(CauHinh::phan_tich("bt_gemini_model=\n").boc_tach.mo_hinh(NhaCungCap::Gemini).model, "gemini-3.7-flash", "model trống → mặc định");
    }

    #[test]
    fn nho_thuc_hien_khu_hoi_gia_tri_la_va_file_cu_la_chua_nho() {
        assert_eq!(CauHinh::phan_tich("xg_lo_10=0\n").xoa_ghim.nho_thuc_hien, None, "file cũ không có khoá → chưa nhớ");
        for (v, mong) in [("nhan_ban", (KieuGhi::NhanBan, false)), ("canh_file", (KieuGhi::CanhFile, false)), ("ghi_de", (KieuGhi::NhanBan, true))] {
            let c = CauHinh::phan_tich(&format!("xg_nho_thuc_hien={v}\n"));
            assert_eq!(c.xoa_ghim.nho_thuc_hien, Some(mong));
            assert_eq!(CauHinh::phan_tich(&c.noi_dung()).xoa_ghim.nho_thuc_hien, Some(mong), "ghi rồi đọc lại");
        }
        assert_eq!(CauHinh::phan_tich("xg_nho_thuc_hien=khac\n").xoa_ghim.nho_thuc_hien, None, "giá trị lạ → chưa nhớ");
        assert!(!CauHinh::default().noi_dung().contains("xg_nho_thuc_hien"), "chưa nhớ thì không ghi khoá");
    }

    #[test]
    fn kieu_bo_file_cu_va_gia_tri_la_ve_mac_dinh() {
        assert_eq!(CauHinh::phan_tich("xg_lo_10=0\n").xoa_ghim.kieu_bo, KieuBo::LuoiO, "file cũ không có khoá → lưới ô");
        assert_eq!(CauHinh::phan_tich("xg_kieu_bo=caro_cheo\n").xoa_ghim.kieu_bo, KieuBo::CaroCheo);
        assert_eq!(CauHinh::phan_tich("xg_kieu_bo=khac\n").xoa_ghim.kieu_bo, KieuBo::LuoiO, "giá trị lạ → giữ mặc định");
    }

    #[test]
    fn file_hong_hoac_thieu_khoa_dung_mac_dinh() {
        assert_eq!(CauHinh::phan_tich(""), CauHinh::default());
        assert_eq!(CauHinh::phan_tich("rác\n\0\u{FFFD}=\n==\nhe_so_a9=3\nhe_so_a=1"), CauHinh::default());
        let c = CauHinh::phan_tich("he_so_a2=abc\nquet_ma=có\nnguong_trang=x\nloai_ma=pdf417\nranh_gioi=1;2\nnguong_nghi=3,5");
        assert_eq!(c, CauHinh { nguong_nghi: 3.5, ..Default::default() }, "dấu phẩy thập phân vẫn đọc được");
    }

    #[test]
    fn gia_tri_sai_bi_tu_choi_luc_kiem_va_ve_mac_dinh_luc_doc() {
        let kiem = |c: CauHinh| c.kiem_tra();
        let md = CauHinh::default;
        assert_eq!(kiem(CauHinh { mau_ten: "{hoso}".into(), ..md() }), [LoiCauHinh::MauTen]);
        assert_eq!(kiem(CauHinh { muc_luc: CauHinhMucLuc { mau_ten: " ".into(), ..Default::default() }, ..md() }), [LoiCauHinh::MauTenMucLuc]);
        let ml = CauHinh::phan_tich("ml_mau_ten=\nml_rong_trai=9999\nml_dong_tieu_de=0\nml_ghi_de=x").muc_luc;
        assert_eq!(ml, CauHinhMucLuc { rong_trai: RONG_TRAI_ML.1, ..Default::default() }, "mẫu tên trống / dòng 0 / bool sai → mặc định; độ rộng kẹp");
        assert_eq!(kiem(CauHinh { nguong_trang: 3.5, ..md() }), [LoiCauHinh::Nguong]);
        assert_eq!(kiem(CauHinh { nguong_nghi: 10.5, ..md() }), [LoiCauHinh::Nguong]);
        assert_eq!(kiem(CauHinh { nguong_trang: -0.1, ..md() }), [LoiCauHinh::Nguong]);
        assert_eq!(kiem(CauHinh { tin_cay_xoay: 0.45, ..md() }), [LoiCauHinh::TinCay]);
        assert_eq!(kiem(CauHinh { tin_cay_xoay: 0.96, ..md() }), [LoiCauHinh::TinCay]);
        assert_eq!(kiem(CauHinh { a0_lon_he_so: 15.0, ..md() }), [LoiCauHinh::A0LonHeSo]);
        assert_eq!(kiem(CauHinh { a0_nguong_mm: 1100.0, ..md() }), [LoiCauHinh::A0Nguong]);
        assert_eq!(kiem(CauHinh { he_so: [16.0, 8.0, 0.0, 2.0, 1.0, 0.5, 0.25, 0.125], ..md() }), [LoiCauHinh::HeSo(2)]);
        assert_eq!(kiem(CauHinh { ranh_gioi: [1015.0, 717.5, 507.0, 430.0, 253.5, 179.0, 126.5], ..md() }), [LoiCauHinh::RanhGioi]);

        let doc = CauHinh::phan_tich("mau_ten={hoso}\nnguong_trang=5\nnguong_nghi=4\ntin_cay_xoay=0.3\nranh_gioi=1015;717.5;507;430;253.5;179;126.5\nhe_so_a0=30\na0_lon_he_so=20\nquet_xoay=0");
        assert_eq!(doc.mau_ten, MAU_TEN_MAC_DINH);
        assert_eq!((doc.nguong_trang, doc.nguong_nghi), (1.0, 3.2));
        assert_eq!(doc.tin_cay_xoay, 0.8);
        assert_eq!(doc.ranh_gioi, RANH_GIOI_MAC_DINH);
        assert_eq!(doc.he_so[0], 30.0);
        assert_eq!(doc.a0_lon_he_so, 30.0, "hệ số cố định < hệ số A0 → lấy hệ số A0");
        assert!(!doc.quet_xoay, "khoá hợp lệ khác vẫn giữ");
    }

    #[test]
    fn ghi_vao_cho_dau_tien_ghi_duoc_va_doc_lai() {
        let d = tam("ghi");
        // Chỗ 1 là file thường nên không tạo được thư mục con → rơi xuống chỗ 2
        std::fs::write(d.join("khong_phai_thu_muc"), "").unwrap();
        let cho = vec![d.join("khong_phai_thu_muc/sohoa-sm.cfg"), d.join("nguoi_dung/sohoa-sm.cfg")];
        let c = CauHinh { an_dong_thu_muc: true, rong_cot_trai: 300.0, ..Default::default() };
        assert_eq!(ghi_vao(&c, &cho).unwrap(), cho[1]);
        assert_eq!(doc_tu(&cho), c);
        assert_eq!(doc_tu(&[d.join("khong_co.cfg")]), CauHinh::default());
        // Ghi được chỗ 1 → chỗ 1 được ưu tiên khi đọc
        let cho2 = vec![d.join("canh_exe.cfg"), cho[1].clone()];
        ghi_vao(&CauHinh::default(), &cho2).unwrap();
        assert_eq!(doc_tu(&cho2), CauHinh::default());
        assert!(!d.join("canh_exe.cfg.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cau_hinh_chi_o_thu_muc_nguoi_dung_khong_doc_canh_exe() {
        assert!(TEN_FILE.starts_with('.') && TEN_FILE.contains("sohoa-sm"), "ẩn trên macOS / Linux, cùng tên ứng dụng");
        let f = file_cau_hinh().unwrap();
        assert_eq!(f, crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE), "cùng gốc với dữ liệu (cả khi rơi về thư mục tạm)");
        let exe = std::env::current_exe().unwrap();
        assert!(!f.starts_with(exe.parent().unwrap()), "không đặt cạnh file chạy");
        // doc() / ghi() chỉ dùng đúng file này (không còn danh sách chỗ cạnh exe / tên cũ) — đọc ghi thử ở test ghi_vao_cho_dau_tien_ghi_duoc_va_doc_lai
    }

    #[test]
    fn thu_muc_nguoi_dung_windows_la_localappdata_khong_phai_roaming() {
        let bien = |k: &str| match k {
            "LOCALAPPDATA" => Some(std::ffi::OsString::from("C:/Users/u/AppData/Local")),
            "APPDATA" => Some("C:/Users/u/AppData/Roaming".into()),
            "HOME" => Some("/Users/u".into()),
            _ => None,
        };
        assert_eq!(thu_muc_nguoi_dung_tu(HeDieuHanh::Windows, bien), Some(PathBuf::from("C:/Users/u/AppData/Local/sohoa-sm")));
        assert_eq!(thu_muc_nguoi_dung_tu(HeDieuHanh::MacOs, bien), Some(PathBuf::from("/Users/u/Library/Application Support/sohoa-sm")));
        assert_eq!(thu_muc_nguoi_dung_tu(HeDieuHanh::Linux, bien), Some(PathBuf::from("/Users/u/.config/sohoa-sm")));
    }

    #[test]
    fn quy_tac_dem_theo_cau_hinh() {
        use crate::chung::pdf::dem::{A0Lon as A0, QuyTac, PT_MOI_MM};
        assert_eq!(CauHinh::default().quy_tac(), QuyTac::default(), "mặc định → đúng công thức cũ");
        // Dời ranh giới A3|A4 lên 380 mm → trang cạnh dài 370 mm thành A4
        let mut c = CauHinh::default();
        c.ranh_gioi[3] = 380.0;
        let q = c.quy_tac();
        assert_eq!(QuyTac::default().kho(250.0 * PT_MOI_MM, 370.0 * PT_MOI_MM), 3);
        assert_eq!(q.kho(250.0 * PT_MOI_MM, 370.0 * PT_MOI_MM), 4);
        assert_eq!(q.kho(250.0 * PT_MOI_MM, 381.0 * PT_MOI_MM), 3);
        // Sát ngưỡng tính theo ranh giới mới: A4 297 → ranh 380, trang 363,4 mm = 80 %
        let (ty_le, ke) = q.sat_nguong(200.0 * PT_MOI_MM, 363.4 * PT_MOI_MM, 4);
        assert_eq!(ke, Some(3));
        assert!((ty_le - 0.8).abs() < 1e-3, "{ty_le}");
        // A0 lớn: 1500 × 900 mm → diện tích 21,64 (A4 tính theo pt như lõi đếm cũ) / cố định 20
        let (w, h) = (900.0 * PT_MOI_MM, 1500.0 * PT_MOI_MM);
        assert_eq!(CauHinh::default().quy_tac().quy_a4(0, w, h), 21.64);
        let c = CauHinh { a0_lon: A0Lon::CoDinh, a0_lon_he_so: 20.0, ..Default::default() };
        assert_eq!(c.quy_tac().a0_lon, A0::CoDinh(20.0));
        assert_eq!(c.quy_tac().quy_a4(0, w, h), 20.0);
        assert_eq!(c.quy_tac().quy_a4(0, 841.0 * PT_MOI_MM, 1189.0 * PT_MOI_MM), 16.0, "A0 chuẩn vẫn theo hệ số");
        // Nâng ngưỡng A0 lớn lên 1600 mm → trang 1500 mm tính theo hệ số A0
        let c = CauHinh { a0_nguong_mm: 1600.0, ..Default::default() };
        assert_eq!(c.quy_tac().quy_a4(0, w, h), 16.0);
        assert!(c.quy_tac().dong_tuy_chinh().contains("1600 mm"));
        assert_eq!(CauHinh::default().quy_tac().dong_tuy_chinh(), "");
        let mut c = CauHinh::default();
        c.ranh_gioi[3] = 380.0;
        assert_eq!(c.quy_tac().dong_tuy_chinh(), "Ranh giới khổ (mm): 1015 · 717,5 · 507 · 380 · 253,5 · 179 · 126,5\n");
    }

    #[test]
    fn qr_va_code128_deu_doc_ma_cum_ky_tu_khong() {
        let c = CauHinh { loai_ma: LoaiMa::Qr, nguong_trang: 0.5, ..Default::default() };
        let ch = c.cau_hinh_phan_tich();
        assert!(ch.quet_ma && ch.quet_trang && ch.loai_ma == LoaiMa::Qr);
        assert!((ch.nguong_trang - 0.005).abs() < 1e-7 && (ch.nguong_nghi - 0.032).abs() < 1e-7);
        assert!(!CauHinh { loai_ma: LoaiMa::Chu, ..Default::default() }.cau_hinh_phan_tich().quet_ma, "cụm ký tự chưa đọc mã");
    }
}
