//! Bộ trường siêu dữ liệu SIP theo Thông tư 05 (Phụ lục III `SIP_hoso`, Phụ lục IV `SIP_tailieu`, `EAD_doc` văn bản)
//! và các bảng mã dùng chung. Chép đúng cấu hình đã chốt ở `kssm.be` (DongGoiSeedData) để gói của app desktop và gói
//! của bản web giống nhau.

/// Loại gói SIP: cấp gói mô tả một hồ sơ hay một lô tài liệu rời lẻ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum LoaiGoi {
    /// `SIP_hoso` (Phụ lục III): `EAD.xml` 18 trường, `mets/@TYPE="Mixed"`.
    #[default]
    HoSo,
    /// `SIP_tailieu` (Phụ lục IV): `EAD.xml` 5 trường (có `source`), `mets/@TYPE="Collection"`.
    TaiLieuRoiLe,
}

impl LoaiGoi {
    pub fn ten(self) -> &'static str {
        match self {
            LoaiGoi::HoSo => "Hồ sơ (SIP_hoso)",
            LoaiGoi::TaiLieuRoiLe => "Tài liệu rời lẻ (SIP_tailieu)",
        }
    }

    /// Tên sheet cấp gói trong file Excel biên mục.
    pub fn ten_sheet(self) -> &'static str {
        match self {
            LoaiGoi::HoSo => "Hồ sơ",
            LoaiGoi::TaiLieuRoiLe => "Tài liệu rời lẻ",
        }
    }

    pub fn mets_type(self) -> &'static str {
        match self {
            LoaiGoi::HoSo => "Mixed",
            LoaiGoi::TaiLieuRoiLe => "Collection",
        }
    }

    pub fn truong(self) -> &'static [Truong] {
        match self {
            LoaiGoi::HoSo => TRUONG_HO_SO,
            LoaiGoi::TaiLieuRoiLe => TRUONG_TAI_LIEU_ROI_LE,
        }
    }
}

/// Tên sheet văn bản (cấp tài liệu).
pub const SHEET_VAN_BAN: &str = "Văn bản";
/// Tên sheet danh mục mã trong file Excel mẫu (không đọc khi kiểm).
pub const SHEET_DANH_MUC: &str = "Danh mục mã";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KieuDuLieu {
    Chu,
    So,
    /// `DD/MM/YYYY`.
    Ngay,
    /// `1` / `0`.
    DungSai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YeuCau {
    BatBuoc,
    TuyChon,
    /// Bắt buộc khi trường `truong` (đã tách mã) thuộc `gia_tri`.
    CoDieuKien { truong: &'static str, gia_tri: &'static [&'static str] },
}

/// Một trường siêu dữ liệu: khoá = tên phần tử trong XML (`fileCode`…), tên = tiêu đề cột Excel chuẩn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Truong {
    pub khoa: &'static str,
    pub ten: &'static str,
    /// Tên khác người dùng hay đặt cho cột (ghép tên cột so cả với các tên này).
    pub ten_khac: &'static [&'static str],
    pub kieu: KieuDuLieu,
    pub do_dai: Option<usize>,
    pub nhom_ma: Option<&'static str>,
    pub yeu_cau: YeuCau,
    /// Gợi ý ghi ở dòng chú thích của file Excel mẫu.
    pub goi_y: &'static str,
}

const fn t(khoa: &'static str, ten: &'static str, kieu: KieuDuLieu, do_dai: Option<usize>, nhom_ma: Option<&'static str>, yeu_cau: YeuCau) -> Truong {
    Truong { khoa, ten, ten_khac: &[], kieu, do_dai, nhom_ma, yeu_cau, goi_y: "" }
}

impl Truong {
    const fn khac(mut self, ten_khac: &'static [&'static str]) -> Self {
        self.ten_khac = ten_khac;
        self
    }

    const fn goi_y(mut self, goi_y: &'static str) -> Self {
        self.goi_y = goi_y;
        self
    }

    pub fn bat_buoc(&self) -> bool {
        self.yeu_cau == YeuCau::BatBuoc
    }

    /// Trường nhận nhiều mã (`01, 02`).
    pub fn nhieu_gia_tri(&self) -> bool {
        self.khoa == "language"
    }
}

use KieuDuLieu::{Chu, DungSai, Ngay, So};
use YeuCau::{BatBuoc, TuyChon};

const DK_SO_HOA: YeuCau = YeuCau::CoDieuKien { truong: "confidenceLevel", gia_tri: &["02"] };
const DK_DU_PHONG: YeuCau = YeuCau::CoDieuKien { truong: "riskRecovery", gia_tri: &["1"] };
const DK_QUY_TRINH: YeuCau = YeuCau::CoDieuKien { truong: "confidenceLevel", gia_tri: &["01", "03"] };

/// `SIP_hoso` — 18 trường, đúng thứ tự khung XML của gói mẫu.
pub const TRUONG_HO_SO: &[Truong] = &[
    t("fileCode", "Mã hồ sơ", Chu, Some(100), None, BatBuoc).goi_y("Mã định danh cơ quan + năm hình thành hồ sơ + số và ký hiệu hồ sơ"),
    t("title", "Tiêu đề hồ sơ", Chu, Some(1000), None, BatBuoc),
    t("maintenance", "Thời hạn bảo quản", Chu, Some(100), Some("maintenance"), BatBuoc).khac(&["Thời hạn lưu trữ"]).goi_y("Nguồn nộp lưu chỉ nhận 01 Vĩnh viễn"),
    t("mode", "Chế độ sử dụng", Chu, Some(30), Some("mode"), BatBuoc),
    t("language", "Ngôn ngữ", Chu, Some(100), Some("language"), BatBuoc).goi_y("Một hoặc nhiều mã, cách nhau dấu phẩy: 01, 02"),
    t("startDate", "Thời gian bắt đầu", Ngay, None, None, BatBuoc).goi_y("DD/MM/YYYY"),
    t("endDate", "Thời gian kết thúc", Ngay, None, None, BatBuoc).goi_y("DD/MM/YYYY"),
    t("keyword", "Từ khóa", Chu, Some(100), None, TuyChon),
    t("totalDoc", "Tổng số tài liệu trong hồ sơ", So, Some(10), None, BatBuoc).khac(&["Tổng số tài liệu", "Số lượng tài liệu"]),
    t("numberOfPaper", "Số lượng tờ", So, Some(10), None, BatBuoc).goi_y("Dành cho tài liệu giấy đã số hoá"),
    t("numberOfPage", "Số lượng trang", So, Some(10), None, BatBuoc),
    t("format", "Tình trạng vật lý", Chu, Some(50), Some("format"), TuyChon),
    t("inforSign", "Ký hiệu thông tin", Chu, Some(30), None, TuyChon),
    t("confidenceLevel", "Mức độ tin cậy", Chu, Some(40), Some("confidenceLevel"), TuyChon),
    t("paperFileCode", "Mã hồ sơ gốc giấy", Chu, Some(100), None, DK_SO_HOA).goi_y("Bắt buộc khi Mức độ tin cậy = 02 (số hoá)"),
    t("riskRecovery", "Chế độ dự phòng", DungSai, Some(1), Some("riskRecovery"), BatBuoc),
    t("riskRecoveryStatus", "Tình trạng dự phòng", Chu, Some(2), Some("riskRecoveryStatus"), DK_DU_PHONG).goi_y("Bắt buộc khi Chế độ dự phòng = 1"),
    t("description", "Ghi chú", Chu, Some(2000), None, TuyChon),
];

/// `SIP_tailieu` — 5 trường đầu lô.
pub const TRUONG_TAI_LIEU_ROI_LE: &[Truong] = &[
    t("fileCode", "Mã gói tin", Chu, Some(100), None, BatBuoc).khac(&["Mã hồ sơ", "Mã gói tin SIP_tailieu"]).goi_y("Mã cơ quan + năm + số lần nộp (2 ký tự) + số thứ tự trong lần nộp (7 ký tự)"),
    t("title", "Tiêu đề gói tin", Chu, Some(1000), None, BatBuoc).khac(&["Tiêu đề"]),
    t("source", "Nguồn gốc", DungSai, Some(1), None, BatBuoc).goi_y("0 = văn bản đi, 1 = văn bản đến"),
    t("totalDoc", "Tổng số tài liệu trong gói tin", So, Some(10), None, BatBuoc).khac(&["Tổng số tài liệu"]),
    t("description", "Ghi chú", Chu, Some(2000), None, TuyChon),
];

/// `EAD_doc` — 21 trường của một văn bản (cả hai loại SIP).
pub const TRUONG_VAN_BAN: &[Truong] = &[
    t("docId", "Mã định danh tài liệu", Chu, Some(25), None, BatBuoc).khac(&["Mã định danh"]).goi_y("Trùng tên file PDF (không đuôi), vd H49.64.33.2001.160.1"),
    t("docCode", "Mã lưu trữ của tài liệu", Chu, Some(100), None, BatBuoc).khac(&["Mã lưu trữ"]).goi_y("Mã hồ sơ + . + số thứ tự 7 ký tự, vd ….0000001"),
    t("maintenance", "Thời hạn bảo quản", Chu, Some(100), Some("maintenance"), BatBuoc).khac(&["Thời hạn lưu trữ"]),
    t("typeName", "Tên loại tài liệu", Chu, Some(10), Some("typeName"), BatBuoc).khac(&["Tên loại văn bản", "Loại văn bản"]),
    t("codeNumber", "Số của tài liệu", Chu, Some(11), None, TuyChon).khac(&["Số văn bản"]),
    t("codeNotation", "Ký hiệu của tài liệu", Chu, Some(30), None, TuyChon).khac(&["Ký hiệu văn bản"]),
    t("issuedDate", "Ngày, tháng, năm tài liệu", Ngay, None, None, BatBuoc).khac(&["Ngày văn bản", "Ngày ban hành"]).goi_y("DD/MM/YYYY"),
    t("organName", "Tên cơ quan, tổ chức, cá nhân ban hành tài liệu", Chu, Some(200), None, BatBuoc).khac(&["Cơ quan ban hành", "Tác giả"]),
    t("subject", "Trích yếu nội dung", Chu, Some(500), None, BatBuoc).khac(&["Trích yếu"]),
    t("language", "Ngôn ngữ", Chu, Some(100), Some("language"), BatBuoc),
    t("numberOfPage", "Số lượng trang", So, Some(4), None, BatBuoc).khac(&["Số trang"]),
    t("inforSign", "Ký hiệu thông tin", Chu, Some(30), None, TuyChon),
    t("keyword", "Từ khóa", Chu, Some(100), None, TuyChon),
    t("mode", "Chế độ sử dụng", Chu, Some(20), Some("mode"), BatBuoc),
    t("confidenceLevel", "Mức độ tin cậy", Chu, Some(30), Some("confidenceLevel"), TuyChon),
    t("autograph", "Bút tích", Chu, Some(2000), None, TuyChon),
    t("format", "Tình trạng vật lý", Chu, Some(50), Some("format"), TuyChon),
    t("process", "Đường dẫn tài liệu Quy trình xử lý", DungSai, Some(1), None, DK_QUY_TRINH).khac(&["Quy trình xử lý"]).goi_y("1 = có tệp luồng xử lý; bắt buộc khi Mức độ tin cậy 01 / 03"),
    t("riskRecovery", "Chế độ dự phòng", DungSai, Some(1), Some("riskRecovery"), BatBuoc),
    t("riskRecoveryStatus", "Tình trạng dự phòng", Chu, Some(2), Some("riskRecoveryStatus"), DK_DU_PHONG),
    t("description", "Ghi chú", Chu, Some(500), None, TuyChon),
];

/// Bảng mã: (nhóm, mã, tên).
pub const BANG_MA: &[(&str, &str, &str)] = &[
    ("maintenance", "01", "Vĩnh viễn"),
    ("maintenance", "02", "70 năm"),
    ("maintenance", "03", "50 năm"),
    ("maintenance", "04", "30 năm"),
    ("maintenance", "05", "20 năm"),
    ("maintenance", "06", "10 năm"),
    ("maintenance", "07", "Khác"),
    ("mode", "01", "Công khai"),
    ("mode", "02", "Sử dụng có điều kiện"),
    ("mode", "03", "Mật"),
    ("language", "01", "Tiếng Việt"),
    ("language", "02", "Tiếng Anh"),
    ("language", "03", "Tiếng Pháp"),
    ("language", "04", "Tiếng Nga"),
    ("language", "05", "Tiếng Trung"),
    ("language", "06", "Việt Anh"),
    ("language", "07", "Việt Nga"),
    ("language", "08", "Việt Pháp"),
    ("language", "09", "Hán Nôm"),
    ("language", "10", "Việt Trung"),
    ("language", "11", "Khác"),
    ("confidenceLevel", "01", "Gốc điện tử"),
    ("confidenceLevel", "02", "Số hóa"),
    ("confidenceLevel", "03", "Hỗn hợp"),
    ("format", "01", "Tốt"),
    ("format", "02", "Bình thường"),
    ("format", "03", "Hỏng"),
    ("riskRecovery", "1", "Có"),
    ("riskRecovery", "0", "Không"),
    ("riskRecoveryStatus", "01", "Đã dự phòng"),
    ("riskRecoveryStatus", "02", "Chưa dự phòng"),
    ("typeName", "01", "Nghị quyết"),
    ("typeName", "02", "Quyết định"),
    ("typeName", "03", "Chỉ thị"),
    ("typeName", "04", "Quy chế"),
    ("typeName", "05", "Quy định"),
    ("typeName", "06", "Thông cáo"),
    ("typeName", "07", "Thông báo"),
    ("typeName", "08", "Hướng dẫn"),
    ("typeName", "09", "Chương trình"),
    ("typeName", "10", "Kế hoạch"),
    ("typeName", "11", "Phương án"),
    ("typeName", "12", "Đề án"),
    ("typeName", "13", "Dự án"),
    ("typeName", "14", "Báo cáo"),
    ("typeName", "15", "Tờ trình"),
    ("typeName", "16", "Giấy ủy quyền"),
    ("typeName", "17", "Phiếu gửi"),
    ("typeName", "18", "Phiếu chuyển"),
    ("typeName", "19", "Phiếu báo"),
    ("typeName", "20", "Biên bản"),
    ("typeName", "21", "Hợp đồng"),
    ("typeName", "22", "Công văn"),
    ("typeName", "23", "Công điện"),
    ("typeName", "24", "Bản ghi nhớ"),
    ("typeName", "25", "Bản thỏa thuận"),
    ("typeName", "26", "Giấy mời"),
    ("typeName", "27", "Giấy giới thiệu"),
    ("typeName", "28", "Giấy nghỉ phép"),
    ("typeName", "29", "Thư công"),
    ("typeName", "30", "Bản đồ"),
    ("typeName", "31", "Bản vẽ kỹ thuật"),
    ("typeName", "32", "Khác"),
];

/// Các mã của một nhóm.
pub fn ma_cua(nhom: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    BANG_MA.iter().filter(move |(n, _, _)| *n == nhom).map(|(_, m, t)| (*m, *t))
}

/// Tên các nhóm mã theo thứ tự xuất hiện.
pub fn cac_nhom_ma() -> Vec<&'static str> {
    let mut ds: Vec<&'static str> = Vec::new();
    for (n, _, _) in BANG_MA {
        if !ds.contains(n) {
            ds.push(n);
        }
    }
    ds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_truong_dung_phu_luc() {
        assert_eq!(TRUONG_HO_SO.len(), 18, "SIP_hoso: đủ 18 trường như gói mẫu");
        assert_eq!(TRUONG_TAI_LIEU_ROI_LE.len(), 5);
        assert_eq!(TRUONG_VAN_BAN.len(), 21);
        assert!(TRUONG_TAI_LIEU_ROI_LE.iter().any(|t| t.khoa == "source"), "source chỉ có ở SIP_tailieu");
        assert!(!TRUONG_HO_SO.iter().any(|t| t.khoa == "source"));
    }

    #[test]
    fn moi_nhom_ma_co_trong_bang_va_dieu_kien_tro_dung_truong() {
        for ds in [TRUONG_HO_SO, TRUONG_TAI_LIEU_ROI_LE, TRUONG_VAN_BAN] {
            for tr in ds {
                if let Some(n) = tr.nhom_ma {
                    assert!(ma_cua(n).count() > 0, "nhóm {n}");
                }
                if let YeuCau::CoDieuKien { truong, .. } = tr.yeu_cau {
                    assert!(ds.iter().any(|x| x.khoa == truong), "{} phụ thuộc {truong}", tr.khoa);
                }
            }
        }
    }
}
