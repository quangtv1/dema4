//! Trang chính (màn đầu) của một chức năng khi chưa mở đầu vào, kiểu Red Hat đã duyệt. Tấm trái: icon + tên + mô tả +
//! nhãn tóm tắt → vùng kéo thả có các nút mở (Ctrl+V dán đường dẫn) → "Gần đây" (≤ 10 mục), cạnh đó là danh sách phụ
//! của chức năng nếu có (chứng thư, mẫu mục lục). Cột phải 380: tấm "Hướng dẫn" 3 bước + phím tắt, và tấm bước kế tiếp.
//! Thanh đáy chung ở dưới, lớp phủ khi kéo file vào cửa sổ. Chức năng đang phát triển: thẻ vàng thay vùng kéo thả, không
//! có "Gần đây". Chỉ vẽ và báo việc người dùng bấm (`BamManDau`); mở đầu vào là việc của chức năng.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::gan_day::ChucNang;
use crate::giao_dien::{icon_svg, lich_su_mo, rh};

/// Bề rộng cột phải (Hướng dẫn, bước kế tiếp).
const RONG_COT_PHAI: f32 = 380.0;
/// Cửa sổ hẹp hơn mức này thì ẩn cột phải.
const RONG_CO_COT: f32 = 1000.0;
const CAO_THA: f32 = 148.0;
const CAM_LOI: Color32 = Color32::from_rgb(0xc2, 0x41, 0x0c);
const THOI_GIAN_BAO_LOI: f64 = 4.0;

/// Nút mở đầu vào ở hàng "Đầu vào:".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NutVao {
    /// Chọn thư mục, chữ nút do chức năng đặt ("Chọn thư mục", "Mở thư mục").
    ThuMuc(&'static str),
    FilePdf,
    FileBienMuc,
    /// Menu "Nguồn khác ▾" (Drive, Cloud Storage, S3 — chưa có).
    NguonKhac,
    /// Nút lệnh của chức năng (không chọn thư mục / file), chữ nút do chức năng đặt.
    Lenh(&'static str),
}

/// Loại đầu vào chức năng nhận: dùng cho dán đường dẫn và lớp phủ kéo thả.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NhanVao {
    pub thu_muc: bool,
    pub pdf: bool,
    pub bien_muc: bool,
}

impl NhanVao {
    /// Chức năng không nhận đường dẫn (không dán, không kéo thả).
    pub const KHONG: NhanVao = NhanVao { thu_muc: false, pdf: false, bien_muc: false };

    fn co_nhan(self) -> bool {
        self.thu_muc || self.pdf || self.bien_muc
    }

    /// "thư mục", "thư mục hoặc file PDF", "file biên mục" — dùng trong câu báo dán sai.
    fn ten_loai(self) -> &'static str {
        match (self.thu_muc, self.pdf, self.bien_muc) {
            (true, true, _) => "thư mục hoặc file PDF",
            (true, false, _) => "thư mục",
            (false, true, _) => "file PDF",
            (false, false, _) => "file biên mục",
        }
    }

    fn chu_keo_tha(self) -> &'static str {
        match (self.thu_muc, self.pdf, self.bien_muc) {
            (true, true, _) => "Thả thư mục hoặc file PDF để mở",
            (true, false, _) => "Thả thư mục để mở",
            (false, _, true) => "Thả file Excel / CSV để mở",
            _ => "Thả file để mở",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BuocDau {
    pub ten: &'static str,
    pub goi_y: &'static str,
}

/// Dữ liệu chữ và kiểu của màn đầu một chức năng.
#[derive(Debug, Clone, Copy)]
pub struct ManDau {
    pub ten: &'static str,
    pub mo_ta: &'static str,
    /// `None` = chức năng đang phát triển (không có lịch sử, không mở được đầu vào).
    pub cn: Option<ChucNang>,
    pub vao: &'static [NutVao],
    pub nhan: NhanVao,
    pub buoc: [BuocDau; 3],
    pub dang_phat_trien: bool,
    /// Icon bộ nét tròn và màu riêng (ô icon, số bước, viền vùng kéo thả khi rê chuột).
    pub rh_icon: &'static str,
    pub rh: rh::Mau,
    /// Nhãn tóm tắt dưới mô tả.
    pub the: &'static [&'static str],
    /// Tiêu đề và dòng nhỏ trong vùng kéo thả.
    pub tha: &'static str,
    pub ghi: &'static str,
    /// Phím tắt ở cuối tấm Hướng dẫn: (các phím, việc). "Ctrl" hiện thành "Cmd" trên macOS.
    pub phim: &'static [(&'static [&'static str], &'static str)],
    pub the_duoi: TheDuoi,
}

/// Tấm nhỏ dưới "Hướng dẫn" ở cột phải.
#[derive(Debug, Clone, Copy)]
pub enum TheDuoi {
    /// "Bước kế tiếp: <chức năng>" (hoặc "Cùng đang phát triển: …") + nút Mở.
    KeTiep(ChonChucNang),
    /// Lời mời riêng của chức năng + nút lệnh (bấm → `BamManDau::Lenh(nut)`).
    Lenh { icon: &'static str, tieu_de: &'static str, mo_ta: &'static str, nut: &'static str },
}

/// Việc người dùng bấm ở màn đầu (cửa sổ chính / chức năng xử lý).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BamManDau {
    /// Nút mở thư mục (hoặc ô giả) — chức năng hiện hộp chọn thư mục.
    MoThuMuc,
    /// Nút mở file — hộp chọn file PDF / biên mục.
    MoFile,
    /// Dán đường dẫn hợp lệ (có thật, đúng loại chức năng nhận).
    Dan(PathBuf),
    /// Nút lệnh `NutVao::Lenh`: mang chữ của nút.
    Lenh(&'static str),
}

/// Chữ nút ở tấm "Chỉ cần kiểm tra chữ ký?" của Ký số.
pub const NUT_KIEM_TRA: &str = "Kiểm tra";
/// Chữ nút đầu danh sách chứng thư của Ký số.
pub const NUT_QUET_LAI: &str = "Quét lại";
/// Chữ nút ở tấm "Chưa có file Excel biên mục?" của Đóng gói SIP.
pub const NUT_EXCEL_MAU: &str = "Tải file mẫu";

const NHAN_THU_MUC: NhanVao = NhanVao { thu_muc: true, pdf: false, bien_muc: false };

pub const DEM: ManDau = ManDau {
    ten: "Đếm trang A4",
    mo_ta: "Đếm trang mọi PDF trong thư mục (cả thư mục con), phân loại khổ giấy và quy ra trang A4; cảnh báo trang sát ngưỡng khổ, DPI bất thường, file đã ký số.",
    cn: Some(ChucNang::Dem),
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    buoc: [
        BuocDau { ten: "Chọn thư mục", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { ten: "Đếm, xem theo khổ", goi_y: "Bảng từng trang, lọc A0–A7, bấm tên file để mở." },
        BuocDau { ten: "Lấy kết quả", goi_y: "Tự lưu _dem.txt; copy dán thẳng vào Excel." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_dem",
    rh: rh::M_DEM,
    the: &["Quy đổi A0–A7 ra A4", "Cả thư mục con", "Tự lưu _dem.txt", "Dán thẳng vào Excel"],
    tha: "Kéo thả thư mục vào đây",
    ghi: "Đếm mọi file PDF trong thư mục và các thư mục con",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::Tach),
};

pub const TACH: ManDau = ManDau {
    ten: "Tách văn bản",
    mo_ta: "Tách hồ sơ PDF scan thành từng văn bản theo tờ index (mã vạch), tự bỏ trang trắng, gợi ý trang xoay. Người duyệt nhãn trước khi tách; file gốc giữ nguyên.",
    cn: Some(ChucNang::Tach),
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    buoc: [
        BuocDau { ten: "Chọn thư mục hồ sơ", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { ten: "Duyệt nhãn", goi_y: "Xem Index · Trắng · Split; duyệt Nghi trắng, Nghi xoay." },
        BuocDau { ten: "Tách văn bản", goi_y: "Mỗi hồ sơ một thư mục, kèm log kết quả." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_tach",
    rh: rh::M_TACH,
    the: &["Tờ index mã vạch / QR", "Bỏ trang trắng", "Gợi ý trang xoay", "File gốc giữ nguyên"],
    tha: "Kéo thả thư mục hồ sơ vào đây",
    ghi: "Mỗi hồ sơ một thư mục văn bản, kèm log kết quả",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::BocTach),
};

pub const MUC_LUC: ManDau = ManDau {
    ten: "Sinh mục lục",
    mo_ta: "Sinh mục lục văn bản cho từng hồ sơ từ file biên mục Excel / CSV theo mẫu DOCX của đơn vị; xem mẫu, xem trước từng hồ sơ rồi xuất hàng loạt.",
    cn: Some(ChucNang::MucLuc),
    vao: &[NutVao::FileBienMuc],
    nhan: NhanVao { thu_muc: false, pdf: false, bien_muc: true },
    buoc: [
        BuocDau { ten: "Mở file biên mục", goi_y: "Bấm nút hoặc kéo thả file .xlsx, .csv." },
        BuocDau { ten: "Chọn mẫu, ghép biến", goi_y: "Biến tự khớp tên cột; sửa ở ô Lấy từ." },
        BuocDau { ten: "Sinh mục lục", goi_y: "Xem từng hồ sơ; mỗi hồ sơ một file DOCX." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_muc_luc",
    rh: rh::M_MUC_LUC,
    the: &["Excel / CSV", "Mẫu DOCX của đơn vị", "Xem trước từng hồ sơ", "Xuất hàng loạt"],
    tha: "Kéo thả file biên mục .xlsx, .csv vào đây",
    ghi: "Mỗi hồ sơ một file mục lục DOCX",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::ChuanTen),
};

pub const BOC_TACH: ManDau = ManDau {
    ten: "Bóc tách dữ liệu",
    mo_ta: "Đọc văn bản PDF bằng AI để lấy số ký hiệu, ngày tháng, trích yếu, cơ quan ban hành, người ký…; ghi ra Excel / Google Sheet, dùng làm file biên mục cho Sinh mục lục.",
    cn: Some(ChucNang::BocTach),
    vao: &[NutVao::ThuMuc("Chọn thư mục"), NutVao::NguonKhac],
    nhan: NHAN_THU_MUC,
    buoc: [
        BuocDau { ten: "Chọn nguồn văn bản", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { ten: "Chọn mô hình đọc", goi_y: "Máy chủ nội bộ, Gemini, Claude, GPT…" },
        BuocDau { ten: "Chọn loại, Bắt đầu", goi_y: "Thử đọc ở tab Trường dữ liệu rồi bấm Bắt đầu." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_boc",
    rh: rh::M_BOC,
    the: &["Số ký hiệu · ngày · trích yếu", "Excel / Google Sheet", "Chọn mô hình đọc", "Làm file biên mục"],
    tha: "Kéo thả thư mục văn bản vào đây",
    ghi: "Thử đọc vài văn bản ở tab Trường dữ liệu trước khi chạy cả lô",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::MucLuc),
};

pub const XOA_GHIM: ManDau = ManDau {
    ten: "Xóa ghim",
    mo_ta: "Xoá vết ghim, lỗ bấm, vết bẩn ở mép trang PDF scan; Crop khung giữ, xoay, chỉnh nghiêng, bỏ trang trắng. Ghi ra thư mục <nguồn>_xoaghim — file gốc giữ nguyên.",
    cn: Some(ChucNang::XoaGhim),
    vao: &[NutVao::ThuMuc("Mở thư mục"), NutVao::FilePdf],
    nhan: NhanVao { thu_muc: true, pdf: true, bien_muc: false },
    buoc: [
        BuocDau { ten: "Mở thư mục / file", goi_y: "Bấm nút hoặc kéo thả thư mục, file PDF." },
        BuocDau { ten: "Chọn vùng · Crop", goi_y: "Bật góc, mép hoặc vẽ vùng; Crop theo khổ giấy." },
        BuocDau { ten: "Thực hiện", goi_y: "Trang B bị bỏ; kiểm kết quả ở khung Đích." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_ghim",
    rh: rh::M_GHIM,
    the: &["Xoá vết ghim, lỗ bấm", "Crop · xoay · chỉnh nghiêng", "Bỏ trang trắng", "File gốc giữ nguyên"],
    tha: "Kéo thả thư mục hoặc file PDF vào đây",
    ghi: "Kết quả ghi ra thư mục <nguồn>_xoaghim cạnh nguồn",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::Dem),
};

pub const DOI_TEN: ManDau = ManDau {
    ten: "Đổi tên (Bàn giao)",
    mo_ta: "Đổi tên hàng loạt file và thư mục theo quy tắc bàn giao của đơn vị, lấy thông tin từ kết quả Bóc tách; bỏ ký tự không hợp lệ, xem trước rồi mới đổi.",
    cn: None,
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    buoc: [
        BuocDau { ten: "Chọn thư mục", goi_y: "Kèm file kết quả Bóc tách tương ứng." },
        BuocDau { ten: "Chọn quy tắc bàn giao", goi_y: "Ghép biến, vd {so_ky_hieu}_{ngay_thang}." },
        BuocDau { ten: "Xem trước, đổi tên", goi_y: "Tên cũ → tên mới; có log để hoàn tác." },
    ],
    dang_phat_trien: true,
    rh_icon: "rh_ten",
    rh: rh::M_DANG_PHAT_TRIEN,
    the: &["Theo quy tắc bàn giao", "Lấy từ kết quả Bóc tách", "Xem trước", "Có log để hoàn tác"],
    tha: "",
    ghi: "",
    phim: &[(&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::Aip),
};

pub const KY_SO: ManDau = ManDau {
    ten: "Ký số",
    mo_ta: "Ký số văn bản PDF bằng USB token của đơn vị, chuẩn PAdES, có dấu thời gian của Ban Cơ yếu. Khung chữ ký hiện ngay trên trang; ký cả thư mục con với một lần nhập mã PIN. File gốc giữ nguyên.",
    cn: Some(ChucNang::KySo),
    vao: &[NutVao::ThuMuc("Mở thư mục"), NutVao::FilePdf],
    nhan: NhanVao { thu_muc: true, pdf: true, bien_muc: false },
    buoc: [
        BuocDau { ten: "Mở thư mục / file", goi_y: "Bấm nút hoặc kéo thả thư mục, file PDF." },
        BuocDau { ten: "Chọn chứng thư, đặt dấu", goi_y: "Cắm USB token; chọn chứng thư, đặt khung chữ ký trên trang." },
        BuocDau { ten: "Ký số", goi_y: "Nhập PIN một lần, ký cả lô; kiểm lại ở tab Kiểm tra." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_ky",
    rh: rh::Mau { m: rh::XANH, n: rh::XANH_NHAT },
    the: &["Chuẩn PAdES", "Dấu thời gian Ban Cơ yếu", "Ký cả thư mục", "Kiểm tra chữ ký"],
    tha: "Kéo thả thư mục hoặc file PDF vào đây",
    ghi: "Thư mục con được ký luôn · bản đã ký ghi cạnh file gốc với tên *_signed.pdf",
    phim: &[(&["R"], "xoay trang"), (&["Delete"], "bỏ trang / xoá dấu"), (&["Ctrl", "Z"], "hoàn tác"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::Lenh { icon: "khien_dung", tieu_de: "Chỉ cần kiểm tra chữ ký?", mo_ta: "Xem văn bản đã ký có hợp lệ, có bị sửa sau khi ký không.", nut: NUT_KIEM_TRA },
};

pub const AIP: ManDau = ManDau {
    ten: "Đóng gói SIP",
    mo_ta: "Đóng gói hồ sơ thành gói thông tin nộp lưu (SIP) theo Thông tư 05/2025/TT-BNV: mỗi hồ sơ một file ZIP gồm văn bản PDF, siêu dữ liệu EAD từ file Excel biên mục, METS và mã SHA-256 kiểm tra toàn vẹn. File gốc giữ nguyên.",
    cn: Some(ChucNang::DongGoi),
    vao: &[NutVao::ThuMuc("Mở thư mục")],
    nhan: NHAN_THU_MUC,
    buoc: [
        BuocDau { ten: "Mở thư mục hồ sơ", goi_y: "PDF đặt tên theo mã định danh, kèm file Excel biên mục." },
        BuocDau { ten: "Kiểm tra", goi_y: "Tự đối chiếu siêu dữ liệu, số trang, PDF/A, chữ ký số." },
        BuocDau { ten: "Đóng gói", goi_y: "Nhập mã phông, bấm Đóng gói — ra ZIP + báo cáo Excel." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_goi",
    rh: rh::M_GOI,
    the: &["Theo TT 05/2025/TT-BNV", "METS + EAD + schema", "Mã SHA-256", "File gốc giữ nguyên"],
    tha: "Kéo thả thư mục hồ sơ vào đây",
    ghi: "Thư mục gồm PDF (tên file = mã định danh) và file Excel biên mục · gói ZIP ghi ra <nguồn>_SIP",
    phim: &[(&["Ctrl", "V"], "dán đường dẫn"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::Lenh { icon: "bang_tinh", tieu_de: "Chưa có file Excel biên mục?", mo_ta: "Tải file mẫu đúng TT 05: sheet Hồ sơ, Văn bản và danh mục mã.", nut: NUT_EXCEL_MAU },
};

pub const SCAN_CANON: ManDau = ManDau {
    ten: "Scan Canon",
    mo_ta: "Quét tài liệu từ máy scan Canon (dòng DR) ra PDF: chọn máy, độ phân giải, 2 mặt, màu; trang hiện dần khi quét, duyệt trang trắng rồi lưu.",
    cn: Some(ChucNang::ScanCanon),
    vao: &[NutVao::Lenh("Quét")],
    nhan: NhanVao::KHONG,
    buoc: [
        BuocDau { ten: "Chọn máy, tùy chỉnh, nơi lưu", goi_y: "Độ phân giải, 2 mặt, màu, ổ cứng hay máy chủ." },
        BuocDau { ten: "Đặt giấy, bấm Quét", goi_y: "Máy nạp từng tờ, trang hiện dần khi quét." },
        BuocDau { ten: "Duyệt trang trắng, Lưu PDF", goi_y: "Trang trắng chỉ bị bỏ khi bạn xác nhận." },
    ],
    dang_phat_trien: false,
    rh_icon: "rh_scan",
    rh: rh::M_SCAN,
    the: &["Canon dòng DR", "2 mặt · màu / xám", "Duyệt trang trắng", "Lưu ổ cứng hoặc máy chủ"],
    tha: "Đặt giấy vào khay rồi bấm Quét",
    ghi: "Trang hiện dần khi máy nạp; trang trắng chỉ bị bỏ khi bạn xác nhận",
    phim: &[(&["F5"], "quét"), (&["F1"], "hướng dẫn")],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::XoaGhim),
};

/// (bề ngang tấm trái, có cột phải không): cửa sổ rộng từ 1000 thì có cột phải 380 cách tấm trái 8; lề 8 hai bên.
pub(crate) fn bo_cuc(rong_vung: f32) -> (f32, bool) {
    let co_cot = rong_vung >= RONG_CO_COT;
    let rong = rong_vung - 2.0 * rh::KHE_TAM - if co_cot { RONG_COT_PHAI + rh::KHE_TAM } else { 0.0 };
    (rong.max(0.0), co_cot)
}

/// Dán đường dẫn: lấy dòng đầu, bỏ khoảng trắng và dấu nháy bao quanh (Windows "Copy as path"), rồi kiểm có thật và
/// đúng loại chức năng nhận (thư mục / file PDF / file biên mục).
pub(crate) fn duong_dan_dan(chu: &str, nhan: NhanVao) -> Result<PathBuf, ()> {
    let dong = chu.lines().next().unwrap_or("").trim();
    let dong = ['"', '\''].iter().find_map(|q| dong.strip_prefix(*q).and_then(|s| s.strip_suffix(*q))).unwrap_or(dong).trim();
    if dong.is_empty() {
        return Err(());
    }
    let p = PathBuf::from(dong);
    if nhan.thu_muc && p.is_dir() {
        return Ok(p);
    }
    if p.is_file() {
        let duoi = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let pdf = nhan.pdf && duoi == "pdf";
        let bien_muc = nhan.bien_muc && crate::chuc_nang::muc_luc::gui::DUOI_BIEN_MUC.contains(&duoi.as_str());
        if pdf || bien_muc {
            return Ok(p);
        }
    }
    Err(())
}

fn id_loi_dan() -> egui::Id {
    egui::Id::NULL.with("man_dau_loi_dan")
}

/// Phần riêng của một chức năng: thay vùng kéo thả bằng widget của nó, chèn một khối trước "Gần đây" và đổi tiêu đề
/// "Gần đây". Chức năng tự vẽ trong vùng được giao, bằng painter hoặc `ui.interact`.
pub trait PhanRieng {
    /// Chiều cao vùng thay vùng kéo thả (lấy theo bề ngang phần trong của tấm trái khi vẽ).
    fn cao_dau_vao(&self) -> f32;
    fn ve_dau_vao(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau>;
    /// Chiều cao khối chèn trước "Gần đây" (0 = không có).
    fn cao_khoi(&self) -> f32;
    fn ve_khoi(&mut self, ui: &mut egui::Ui, vung: Rect);
    /// (tiêu đề, gợi ý) của khối lịch sử.
    fn tieu_de_gan_day(&self) -> (&'static str, &'static str);
    /// Nhãn nhỏ cạnh tên chức năng (vd "THỬ NGHIỆM").
    fn nhan_phu(&self) -> Option<&'static str>;
    /// Chiều cao khối đặt đầu tấm "Hướng dẫn" ở cột phải (0 = không có; mặc định không có). Cửa sổ hẹp không có cột phải
    /// thì khối nằm ngay dưới vùng đầu vào.
    fn cao_dau_cot_phai(&self) -> f32 {
        0.0
    }
    /// Vẽ khối đó trong `vung`.
    fn ve_dau_cot_phai(&mut self, _ui: &mut egui::Ui, _vung: Rect) -> Option<BamManDau> {
        None
    }
}

/// Khối của chức năng chèn giữa vùng kéo thả và "Gần đây" (ví dụ ô ghi chú vàng): `cao` điểm, tự vẽ trong `Rect` cấp.
pub struct KhoiPhu<'a> {
    pub cao: f32,
    pub ve: &'a mut dyn FnMut(&mut egui::Ui, Rect),
}

/// Một dòng của danh sách phụ: chấm trạng thái, tên, các dòng nhỏ, nhãn trạng thái.
#[derive(Debug, Clone, Default)]
pub struct DongPhu {
    pub ten: String,
    pub phu: Vec<String>,
    pub trang_thai: String,
    /// Chấm và nhãn xanh lá (sẵn sàng); không thì xám.
    pub tot: bool,
}

/// Danh sách phụ cạnh "Gần đây" (chứng thư của Ký số, mẫu của Sinh mục lục). Bấm `nut` → `BamManDau::Lenh(nut)`.
#[derive(Debug, Clone, Default)]
pub struct CotPhu {
    pub tieu_de: &'static str,
    pub nut: Option<&'static str>,
    pub dong: Vec<DongPhu>,
    /// Câu hiện khi không có dòng nào.
    pub trong: String,
}

/// Vẽ cả vùng dưới thanh menu: thanh đáy + nội dung. Trả về việc bấm nút mở hoặc đường dẫn vừa dán.
pub fn ve(ui: &mut egui::Ui, md: &ManDau) -> Option<BamManDau> {
    ve_day_du(ui, md, None, None, None)
}

/// Như `ve`, kèm phần riêng của chức năng (xem `PhanRieng`) và/hoặc một khối phụ dưới vùng kéo thả.
pub fn ve_voi(ui: &mut egui::Ui, md: &ManDau, rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>) -> Option<BamManDau> {
    ve_day_du(ui, md, rieng, khoi, None)
}

/// Như `ve_voi`, kèm danh sách phụ cạnh "Gần đây".
pub fn ve_day_du(ui: &mut egui::Ui, md: &ManDau, rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>, cot: Option<&CotPhu>) -> Option<BamManDau> {
    let dan = xu_ly_dan(ui.ctx(), md);
    chan_trang::ve(ui, false);
    let mut kq = None;
    egui::CentralPanel::default().frame(egui::Frame::new().fill(rh::NEN)).show(ui, |ui| kq = ve_noi_dung(ui, md, rieng, khoi, cot));
    dan.or(kq)
}

/// Ctrl+V (Cmd+V trên macOS) ở màn đầu: đường dẫn trong clipboard hợp lệ → mở; sai → ghi lại để báo ở vùng kéo thả. Không
/// nhận khi đang gõ vào ô chữ khác (hộp Cấu hình…). egui-winit phát `Event::Paste` cả khi không ô nào có focus.
fn xu_ly_dan(ctx: &egui::Context, md: &ManDau) -> Option<BamManDau> {
    if md.dang_phat_trien || !md.nhan.co_nhan() || ctx.text_edit_focused() {
        return None;
    }
    let chu = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(s) = e { Some(s.clone()) } else { None }))?;
    match duong_dan_dan(&chu, md.nhan) {
        Ok(p) => {
            ctx.data_mut(|d| d.remove_temp::<(String, f64)>(id_loi_dan()));
            Some(BamManDau::Dan(p))
        }
        Err(()) => {
            let dong = chu.lines().next().unwrap_or("").trim();
            let ngan: String = if dong.chars().count() > 60 { dong.chars().take(60).chain(std::iter::once('…')).collect() } else { dong.to_string() };
            let luc = ctx.input(|i| i.time);
            ctx.data_mut(|d| d.insert_temp(id_loi_dan(), (ngan, luc)));
            None
        }
    }
}

/// (tên, icon bộ nét tròn, màu, đang phát triển) của một chức năng — cho tấm "Bước kế tiếp".
fn thong_tin_cn(cn: ChonChucNang) -> (&'static str, &'static str, rh::Mau, bool) {
    match cn {
        ChonChucNang::Dem => ("Đếm trang A4", "rh_dem", rh::M_DEM, false),
        ChonChucNang::Tach => ("Tách văn bản", "rh_tach", rh::M_TACH, false),
        ChonChucNang::MucLuc => ("Sinh mục lục", "rh_muc_luc", rh::M_MUC_LUC, false),
        ChonChucNang::BocTach => ("Bóc tách dữ liệu", "rh_boc", rh::M_BOC, false),
        ChonChucNang::XoaGhim => ("Xóa ghim", "rh_ghim", rh::M_GHIM, false),
        ChonChucNang::ScanCanon => ("Scan Canon", "rh_scan", rh::M_SCAN, false),
        ChonChucNang::Ky => ("Ký số", "rh_ky", rh::M_KY, false),
        ChonChucNang::ChuanTen => ("Đổi tên (Bàn giao)", "rh_ten", rh::M_DANG_PHAT_TRIEN, true),
        ChonChucNang::Aip => ("Đóng gói SIP", "rh_goi", rh::M_GOI, false),
        ChonChucNang::NhapLieu => ("Nhaplieu.com", "rh_web", rh::M_NHAP_LIEU, false),
    }
}

/// Vẽ `g` tại `goc` và ghi nhãn trợ năng `nhan` cho vùng chữ.
fn chu_nhan(ui: &egui::Ui, id: impl egui::AsIdSalt, goc: egui::Pos2, g: std::sync::Arc<egui::Galley>, nhan: &str) -> Rect {
    let r = Rect::from_min_size(goc, g.size());
    ui.interact(r, ui.scope_id().with(id), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, nhan));
    ui.painter().galley(goc, g, Color32::PLACEHOLDER);
    r
}

/// Chữ xuống dòng trong bề rộng `rong`, cao dòng `cao_dong`, tối đa `so_dong` dòng (thừa thì "…").
fn doan(ui: &egui::Ui, chu: &str, f: egui::FontId, mau: Color32, rong: f32, cao_dong: f32, so_dong: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(chu.into(), egui::TextFormat { font_id: f, color: mau, line_height: Some(cao_dong), ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: rong, max_rows: so_dong, break_anywhere: false, overflow_character: Some('…') };
    ui.fonts_mut(|fo| fo.layout_job(job))
}

fn ve_noi_dung(ui: &mut egui::Ui, md: &ManDau, mut rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>, cot: Option<&CotPhu>) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let (rong_trai, co_cot) = bo_cuc(vung.width());
    let tam_trai = Rect::from_min_size(egui::pos2(vung.left() + rh::KHE_TAM, vung.top() + rh::KHE_TAM), egui::vec2(rong_trai, (vung.height() - rh::KHE_TAM).max(0.0)));
    rh::tam(ui.painter(), tam_trai);
    // Phần trong của tấm trái: đệm 24 / 36 / 18, các khối cách nhau 16
    let (x0, rong) = (tam_trai.left() + 36.0, (tam_trai.width() - 72.0).max(120.0));
    let day = tam_trai.bottom() - 18.0;
    let mut kq = None;
    let mut y = ve_dau(ui, md, egui::pos2(x0, tam_trai.top() + 24.0), rong, rieng.as_deref().and_then(|r| r.nhan_phu())) + 16.0;
    // Tấm Hướng dẫn cần biết khối đầu cột phải của chức năng (nút Quét của Scan Canon)
    let cao_dau_cot = rieng.as_deref().map_or(0.0, |r| r.cao_dau_cot_phai());
    if md.dang_phat_trien {
        y = ve_the_dang_phat_trien(ui, md, Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, 0.0)));
    } else if let Some(r) = rieng.as_deref_mut() {
        let cao = r.cao_dau_vao();
        if cao > 0.0 {
            let vung_vao = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, cao));
            kq = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_vao), |ui| r.ve_dau_vao(ui, vung_vao)).inner;
            y = vung_vao.bottom() + 16.0;
        }
        if cao_dau_cot > 0.0 && !co_cot {
            let vung_dau = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(RONG_COT_PHAI - 48.0, cao_dau_cot));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
            kq = kq.or(k);
            y = vung_dau.bottom() + 16.0;
        }
        if r.cao_khoi() > 0.0 {
            let vung_khoi = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, r.cao_khoi()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(vung_khoi), |ui| r.ve_khoi(ui, vung_khoi));
            y = vung_khoi.bottom() + 16.0;
        }
    } else {
        kq = ve_vung_tha(ui, md, Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, CAO_THA)));
        y += CAO_THA + 16.0;
    }
    if let Some(k) = khoi {
        let r = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, k.cao));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| (k.ve)(ui, r));
        y += k.cao + 16.0;
    }
    // "Gần đây" (và danh sách phụ bên phải nó, cách 24 + vạch dọc)
    if let Some(cn) = md.cn.filter(|_| !md.dang_phat_trien) {
        let day_ds = day.max(y + 120.0);
        let rong_gd = if cot.is_some() { (rong - 24.0) / 2.0 } else { rong };
        let vung_gd = Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x0 + rong_gd, day_ds));
        let tieu = rieng.as_deref().map(|r| r.tieu_de_gan_day());
        ui.scope_builder(egui::UiBuilder::new().max_rect(vung_gd), |ui| lich_su_mo::ve(ui, cn, md.ten, tieu, md.rh));
        if let Some(c) = cot {
            let x_cot = x0 + rong_gd + 24.0;
            ui.painter().vline(x_cot - 0.5, egui::Rangef::new(y, day_ds), Stroke::new(1.0, rh::VIEN_NHAT));
            let vung_cot = Rect::from_min_max(egui::pos2(x_cot + 24.0, y), egui::pos2(x0 + rong, day_ds));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_cot), |ui| ve_cot_phu(ui, c)).inner;
            kq = kq.or(k);
        }
    }
    if co_cot {
        let x_phai = tam_trai.right() + rh::KHE_TAM;
        let k = ve_cot_phai(ui, md, Rect::from_min_max(egui::pos2(x_phai, tam_trai.top()), egui::pos2(x_phai + RONG_COT_PHAI, tam_trai.bottom())), rieng, cao_dau_cot);
        kq = kq.or(k);
    }
    ve_lop_phu(ui, md, tam_trai.shrink(12.0));
    kq
}

/// Đầu tấm trái tại `goc`: ô icon 60 bo 16 (nền / nét màu của chức năng), tên cỡ 30, mô tả (≤ 3 dòng), hàng nhãn tóm
/// tắt. Trả về y đáy.
fn ve_dau(ui: &mut egui::Ui, md: &ManDau, goc: egui::Pos2, rong: f32, nhan_phu: Option<&str>) -> f32 {
    let p = ui.painter().clone();
    let o = Rect::from_min_size(goc, egui::vec2(60.0, 60.0));
    p.rect_filled(o, 16.0, md.rh.n);
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(30.0, 30.0)), md.rh_icon, Some(md.rh.m), 1.7);
    let x = o.right() + 18.0;
    let rong_chu = (rong - 78.0).max(100.0);
    // Tên vẽ bằng painter: không thêm nhãn trùng với menu
    let ten = p.layout_no_wrap(md.ten.into(), rh::dam(30.0), rh::CHU);
    let (w_ten, h_ten) = (ten.size().x, ten.size().y);
    p.galley(egui::pos2(x, goc.y), ten, rh::CHU);
    let mut x_nhan = x + w_ten + 12.0;
    let mut nhan = |chu: &str, mau: Color32, nen: Color32| {
        let g = p.layout_no_wrap(chu.into(), rh::dam(10.5), mau);
        let r = Rect::from_min_size(egui::pos2(x_nhan, goc.y + h_ten / 2.0 - 10.0), egui::vec2(g.size().x + 18.0, 20.0));
        p.rect_filled(r, 10.0, nen);
        chu_nhan(ui, ("md_nhan_ten", chu), egui::pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, chu);
        x_nhan = r.right() + 8.0;
    };
    if let Some(chu) = nhan_phu {
        nhan(chu, rh::XANH_DAM, rh::XANH_NHAT);
    }
    let mo_ta = doan(ui, md.mo_ta, rh::chu(14.5), rh::CHU_VUA, rong_chu.min(760.0), 22.5, 3);
    let mut y = goc.y + h_ten + 6.0;
    let h_mo_ta = mo_ta.size().y;
    chu_nhan(ui, "md_mo_ta", egui::pos2(x, y), mo_ta, md.mo_ta);
    y += h_mo_ta + 12.0;
    // Nhãn tóm tắt: viên cao 26, đệm 12, cách nhau 8, tự xuống hàng
    let mut xn = x;
    for t in md.the {
        let w = p.layout_no_wrap((*t).into(), rh::chu(12.5), rh::CHU_VUA).size().x + 24.0;
        if xn + w > x + rong_chu && xn > x {
            xn = x;
            y += 26.0 + 8.0;
        }
        rh::nhan_vien(&p, egui::pos2(xn, y), t, rh::chu(12.5), rh::CHU_VUA, rh::XAM, 26.0, 12.0);
        xn += w + 8.0;
    }
    (y + 26.0).max(o.bottom())
}

/// Icon và kiểu của một nút mở trong vùng kéo thả.
fn nut_cua(v: NutVao) -> (&'static str, Option<&'static str>, Option<BamManDau>) {
    match v {
        NutVao::ThuMuc(t) => (t, Some("rh_thu_muc"), Some(BamManDau::MoThuMuc)),
        NutVao::FilePdf => ("Mở file PDF", Some("rh_file"), Some(BamManDau::MoFile)),
        NutVao::FileBienMuc => ("Mở file biên mục", Some("rh_file"), Some(BamManDau::MoFile)),
        NutVao::NguonKhac => ("Nguồn khác…", None, None),
        NutVao::Lenh(t) => (t, Some("rh_quet"), Some(BamManDau::Lenh(t))),
    }
}

/// Vùng kéo thả `r`: viền đứt 2 px bo 16 nền #fafafa (rê chuột / đang kéo file vào: viền màu của chức năng, nền nhạt),
/// tiêu đề, dòng nhỏ (hoặc câu báo dán sai, chữ cam, 4 giây), hàng nút mở — nút đầu nền xanh, nút sau viền xanh.
fn ve_vung_tha(ui: &mut egui::Ui, md: &ManDau, r: Rect) -> Option<BamManDau> {
    let p = ui.painter().clone();
    let dang_keo = md.nhan.co_nhan() && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let re = dang_keo || ui.rect_contains_pointer(r);
    let (nen, vien) = if re { (rh::tron(md.rh.n, Color32::WHITE, 0.45), md.rh.m) } else { (rh::XAM_NEN, rh::VIEN_DUT) };
    p.rect_filled(r, 16.0, nen);
    rh::vien_dut(&p, r.shrink(1.0), 15.0, Stroke::new(2.0, vien), 7.0, 5.0);
    let tieu = p.layout_no_wrap(md.tha.into(), rh::dam(18.0), rh::CHU);
    // Dòng nhỏ: ghi chú của chức năng, hoặc câu báo dán sai
    let loi = ui.ctx().data(|d| d.get_temp::<(String, f64)>(id_loi_dan()));
    let bay_gio = ui.input(|i| i.time);
    let (chu_nho, mau_nho) = match loi {
        Some((chu, luc)) if bay_gio - luc < THOI_GIAN_BAO_LOI => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(THOI_GIAN_BAO_LOI - (bay_gio - luc) + 0.05));
            (format!("Không phải {} có trên máy: {chu}", md.nhan.ten_loai()), CAM_LOI)
        }
        _ => (md.ghi.to_string(), rh::CHU_PHU),
    };
    let nho = rh::cat(&p, &chu_nho, rh::chu(13.0), mau_nho, r.width() - 40.0, false);
    let f_nut = rh::dam(14.5);
    let nut: Vec<_> = md.vao.iter().map(|v| nut_cua(*v)).collect();
    let rong_nut: Vec<f32> = nut.iter().map(|(t, ic, _)| rh::rong_nut(&p, t, &f_nut, ic.map(|_| 17.0), 24.0)).collect();
    let tong_nut = rong_nut.iter().sum::<f32>() + 10.0 * (nut.len().saturating_sub(1)) as f32;
    let cao = tieu.size().y + 6.0 + nho.size().y + 14.0 + 40.0;
    let mut y = r.center().y - cao / 2.0;
    let h_tieu = tieu.size().y;
    chu_nhan(ui, "md_tha", egui::pos2(r.center().x - tieu.size().x / 2.0, y), tieu, md.tha);
    y += h_tieu + 6.0;
    let h_nho = nho.size().y;
    chu_nhan(ui, "md_ghi", egui::pos2(r.center().x - nho.size().x / 2.0, y), nho, &chu_nho);
    y += h_nho + 14.0;
    let mut kq = None;
    let mut x = r.center().x - tong_nut / 2.0;
    for (i, ((ten, icon, bam), w)) in nut.iter().zip(&rong_nut).enumerate() {
        let o = Rect::from_min_size(egui::pos2(x, y), egui::vec2(*w, 40.0));
        x += w + 10.0;
        let kieu = if i == 0 { rh::KieuNut::Chinh } else { rh::KieuNut::VienXanh };
        let ph = rh::nut(ui, o, ui.scope_id().with(("md_nut", i)), ten, icon.map(|k| (k, 17.0)), f_nut.clone(), kieu, true);
        if bam.is_none() {
            egui::Popup::menu(&ph).show(|ui| {
                for nguon in ["Google Drive", "Google Cloud Storage", "Kho S3"] {
                    ui.add_enabled(false, egui::Button::selectable(false, nguon)).on_disabled_hover_text("Có ở bản sau");
                }
            });
        } else if ph.clicked() {
            kq = bam.clone();
        }
    }
    kq
}

/// Thẻ vàng của chức năng đang phát triển (thay vùng kéo thả), bắt đầu tại `r.min`, rộng `r.width()`. Trả về y đáy.
fn ve_the_dang_phat_trien(ui: &mut egui::Ui, md: &ManDau, r: Rect) -> f32 {
    let p = ui.painter().clone();
    let nhan = p.layout_no_wrap("Đang phát triển".into(), rh::chu(12.0), rh::VANG_CHU);
    let rong_nhan = nhan.size().x + 24.0;
    let x_chu = r.left() + 26.0 + rong_nhan + 16.0;
    let rong_chu = (r.right() - 26.0 - x_chu).max(80.0);
    let tieu = p.layout_no_wrap("Chức năng này chưa dùng được".into(), rh::dam(18.0), rh::CHU);
    let chu = format!("Sao Mai đang hoàn thiện {}. Phần mô tả và các bước bên phải cho biết nó sẽ làm gì. Trong lúc chờ, bạn có thể dùng các chức năng khác ở Trang chủ.", md.ten);
    let than = doan(ui, &chu, rh::chu(14.0), rh::CHU_VUA, rong_chu, 21.0, 4);
    let cao = 22.0 + tieu.size().y + 4.0 + than.size().y + 22.0;
    let the = Rect::from_min_size(r.min, egui::vec2(r.width(), cao));
    p.rect_filled(the, 16.0, rh::CAM_NEN);
    rh::vien_dut(&p, the.shrink(0.5), 15.5, Stroke::new(1.0, Color32::from_rgb(0xd2, 0xa9, 0x4a)), 4.0, 3.0);
    let o_nhan = Rect::from_min_size(egui::pos2(the.left() + 26.0, the.center().y - 11.0), egui::vec2(rong_nhan, 22.0));
    p.rect(o_nhan, 11.0, Color32::WHITE, Stroke::new(1.0, rh::VANG_VIEN), StrokeKind::Inside);
    p.galley(egui::pos2(o_nhan.left() + 12.0, o_nhan.center().y - nhan.size().y / 2.0), nhan, rh::VANG_CHU);
    let h_tieu = tieu.size().y;
    chu_nhan(ui, "md_dpt_tieu", egui::pos2(x_chu, the.top() + 22.0), tieu, "Chức năng này chưa dùng được");
    chu_nhan(ui, "md_dpt_than", egui::pos2(x_chu, the.top() + 22.0 + h_tieu + 4.0), than, &chu);
    the.bottom()
}

/// Tiêu đề khối (cỡ 16) + số mục trong viên xám; trả về mép phải của viên.
pub(crate) fn tieu_de_khoi(ui: &egui::Ui, goc: egui::Pos2, tieu: &str, so: Option<usize>) -> f32 {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(tieu.into(), rh::dam(16.0), rh::CHU);
    let r = chu_nhan(ui, ("md_tieu_de", tieu), egui::pos2(goc.x, goc.y + 12.0 - g.size().y / 2.0), g, tieu);
    match so {
        Some(n) => rh::nhan_vien(&p, egui::pos2(r.right() + 8.0, goc.y + 12.0 - 9.5), &n.to_string(), rh::chu(12.0), rh::CHU_PHU, rh::XAM, 19.0, 9.0).right(),
        None => r.right(),
    }
}

/// Danh sách phụ trong vùng còn trống của `ui`: tiêu đề + số dòng + nút viên nhỏ bên phải; mỗi dòng: chấm trạng thái,
/// tên, các dòng nhỏ, nhãn trạng thái bên phải; dòng cách nhau bằng vạch mờ. Thiếu chỗ thì cuộn.
fn ve_cot_phu(ui: &mut egui::Ui, c: &CotPhu) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let mut kq = None;
    tieu_de_khoi(ui, vung.min, c.tieu_de, Some(c.dong.len()));
    if let Some(nut) = c.nut {
        let f = rh::chu(12.5);
        let w = rh::rong_nut(ui.painter(), nut, &f, None, 12.0);
        let o = Rect::from_min_size(egui::pos2(vung.right() - w, vung.top() - 2.0), egui::vec2(w, 28.0));
        if rh::nut(ui, o, ui.scope_id().with("md_cot_nut"), nut, None, f, rh::KieuNut::Vien, true).clicked() {
            kq = Some(BamManDau::Lenh(nut));
        }
    }
    let than = Rect::from_min_max(egui::pos2(vung.left(), vung.top() + 34.0), vung.max);
    if c.dong.is_empty() {
        let g = doan(ui, &c.trong, rh::chu(13.0), rh::CHU_PHU, than.width(), 19.0, 4);
        chu_nhan(ui, "md_cot_trong", egui::pos2(than.left(), than.top() + 8.0), g, &c.trong);
        return kq;
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(than), |ui| {
        egui::ScrollArea::vertical().id_salt("md_cot_phu").auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, d) in c.dong.iter().enumerate() {
                let cao = 10.0 + 20.0 + d.phu.len() as f32 * 19.0 + 10.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
                let p = ui.painter().clone();
                if i > 0 {
                    p.hline(r.x_range(), r.top(), Stroke::new(1.0, Color32::from_rgb(0xed, 0xed, 0xed)));
                }
                let tam = egui::pos2(r.left() + 9.0, r.top() + 20.0);
                if d.tot {
                    p.circle_filled(tam, 9.0, Color32::from_rgb(0xe3, 0xf3, 0xe1));
                    p.circle_filled(tam, 5.0, rh::XANH_LA);
                } else {
                    p.circle(tam, 4.0, Color32::WHITE, Stroke::new(2.0, rh::CHU_MO));
                }
                let (mau_tt, nen_tt) = if d.tot { (rh::XANH_LA, rh::XANH_LA_NEN) } else { (rh::CHU_PHU, rh::NEN) };
                let w_tt = if d.trang_thai.is_empty() { 0.0 } else { p.layout_no_wrap(d.trang_thai.clone(), rh::chu(11.5), mau_tt).size().x + 18.0 };
                if w_tt > 0.0 {
                    rh::nhan_vien(&p, egui::pos2(r.right() - w_tt - 4.0, r.top() + 10.0), &d.trang_thai, rh::chu(11.5), mau_tt, nen_tt, 20.0, 9.0);
                }
                let x = r.left() + 30.0;
                let rong_chu = (r.right() - w_tt - 12.0 - x).max(40.0);
                let ten = rh::cat(&p, &d.ten, rh::dam(14.0), rh::CHU, rong_chu, false);
                chu_nhan(ui, ("md_cot_dong", i), egui::pos2(x, r.top() + 10.0), ten, &d.ten);
                for (k, dong) in d.phu.iter().enumerate() {
                    let g = rh::cat(&p, dong, rh::chu(12.5), rh::CHU_PHU, (r.right() - x).max(40.0), false);
                    p.galley(egui::pos2(x, r.top() + 30.0 + k as f32 * 19.0), g, rh::CHU_PHU);
                }
            }
        });
    });
    kq
}

/// Cột phải `vung`: tấm "Hướng dẫn" (3 bước đánh số, phím tắt) chiếm hết phần trên, tấm bước kế tiếp ở dưới.
fn ve_cot_phai(ui: &mut egui::Ui, md: &ManDau, vung: Rect, rieng: Option<&mut (dyn PhanRieng + '_)>, cao_dau_cot: f32) -> Option<BamManDau> {
    let p = ui.painter().clone();
    let mut kq = None;
    // Tấm dưới: đệm 20 / 24, cao theo chữ
    let (x, rong) = (vung.left() + 24.0, vung.width() - 48.0);
    let (icon_duoi, mau_duoi, tieu_duoi, mo_ta_duoi, nut_duoi) = match md.the_duoi {
        TheDuoi::KeTiep(cn) => {
            let (ten, icon, mau, dpt) = thong_tin_cn(cn);
            let (dau, mo_ta) = match (md.dang_phat_trien, dpt) {
                (true, true) => ("Cùng đang phát triển", "Xem chức năng này sẽ làm gì."),
                (false, true) => ("Bước kế tiếp", "Đang phát triển — xem chức năng này sẽ làm gì."),
                _ => ("Bước kế tiếp", "Làm xong ở đây thì chuyển sang bước này."),
            };
            (icon, mau, format!("{dau}: {ten}"), mo_ta, "Mở")
        }
        TheDuoi::Lenh { icon, tieu_de, mo_ta, nut } => (icon, rh::Mau { m: rh::XANH_LA, n: rh::XANH_LA_NEN }, tieu_de.to_string(), mo_ta, nut),
    };
    let f_nut = rh::chu(13.0);
    let w_nut = rh::rong_nut(&p, nut_duoi, &f_nut, None, 16.0);
    let rong_chu = (rong - 38.0 - 12.0 - 12.0 - w_nut).max(60.0);
    let g_tieu = doan(ui, &tieu_duoi, rh::dam(14.0), rh::CHU, rong_chu, 19.0, 2);
    let g_mo_ta = doan(ui, mo_ta_duoi, rh::chu(12.5), rh::CHU_PHU, rong_chu, 18.0, 3);
    let cao_chu = g_tieu.size().y + g_mo_ta.size().y;
    let tam_duoi = Rect::from_min_max(egui::pos2(vung.left(), vung.bottom() - (40.0 + cao_chu.max(38.0))), vung.max);
    rh::tam(&p, tam_duoi);
    let o_icon = Rect::from_min_size(egui::pos2(x, tam_duoi.center().y - 19.0), egui::vec2(38.0, 38.0));
    p.rect_filled(o_icon, 10.0, mau_duoi.n);
    icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), egui::vec2(20.0, 20.0)), icon_duoi, Some(mau_duoi.m), 1.8);
    let y_chu = tam_duoi.center().y - cao_chu / 2.0;
    let h_tieu = g_tieu.size().y;
    chu_nhan(ui, "md_duoi_tieu", egui::pos2(o_icon.right() + 12.0, y_chu), g_tieu, &tieu_duoi);
    p.galley(egui::pos2(o_icon.right() + 12.0, y_chu + h_tieu), g_mo_ta, rh::CHU_PHU);
    let o_nut = Rect::from_min_size(egui::pos2(tam_duoi.right() - 24.0 - w_nut, tam_duoi.center().y - 16.0), egui::vec2(w_nut, 32.0));
    if rh::nut(ui, o_nut, ui.scope_id().with("md_duoi_nut"), nut_duoi, None, f_nut, rh::KieuNut::VienXanh, true).clicked() {
        match md.the_duoi {
            TheDuoi::KeTiep(cn) => chan_trang::dat_viec(ui.ctx(), ViecChung::MoChucNang(cn)),
            TheDuoi::Lenh { nut, .. } => kq = Some(BamManDau::Lenh(nut)),
        }
    }

    // Tấm Hướng dẫn
    let tam_hd = Rect::from_min_max(vung.min, egui::pos2(vung.right(), tam_duoi.top() - rh::KHE_TAM));
    rh::tam(&p, tam_hd);
    let mut y = tam_hd.top() + 20.0;
    let tieu = if md.dang_phat_trien { "Sẽ làm gì" } else { "Hướng dẫn" };
    tieu_de_khoi(ui, egui::pos2(x, y), tieu, None);
    let f_lk = rh::chu(12.5);
    let w_lk = p.layout_no_wrap("Xem đầy đủ (F1)".into(), f_lk.clone(), rh::XANH).size();
    // Nhãn trợ năng của link là "Hướng dẫn" (chữ hiện: "Xem đầy đủ (F1)")
    let goc_lk = egui::pos2(x + rong - w_lk.x, y + 12.0 - w_lk.y / 2.0);
    let ph = rh::link(ui, goc_lk, ui.scope_id().with("md_huong_dan"), "Xem đầy đủ (F1)", f_lk);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Hướng dẫn"));
    if ph.clicked() {
        chan_trang::dat_viec(ui.ctx(), ViecChung::HuongDan);
    }
    y += 24.0 + 12.0;
    if let Some(r) = rieng {
        if cao_dau_cot > 0.0 {
            let vung_dau = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong, cao_dau_cot));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
            kq = kq.or(k);
            y = vung_dau.bottom() + 16.0;
        }
    }
    // Ký số: số bước nền đen như bản đã duyệt; chức năng khác: màu riêng
    let mau_so = if md.cn == Some(ChucNang::KySo) { rh::CHU } else { md.rh.m };
    for (i, b) in md.buoc.iter().enumerate() {
        y += 7.0;
        let tam_so = egui::pos2(x + 13.0, y + 13.0);
        p.circle_filled(tam_so, 13.0, mau_so);
        let so = p.layout_no_wrap((i + 1).to_string(), rh::dam(13.0), Color32::WHITE);
        p.galley(tam_so - so.size() / 2.0, so, Color32::WHITE);
        let x_chu = x + 26.0 + 12.0;
        let ten = p.layout_no_wrap(b.ten.into(), rh::dam(14.5), rh::CHU);
        let h_ten = ten.size().y;
        chu_nhan(ui, ("md_buoc", i), egui::pos2(x_chu, y), ten, b.ten);
        let goi_y = doan(ui, b.goi_y, rh::chu(13.0), rh::CHU_PHU, rong - 38.0, 19.0, 3);
        let h_goi_y = goi_y.size().y;
        p.galley(egui::pos2(x_chu, y + h_ten + 1.0), goi_y, rh::CHU_PHU);
        y += (h_ten + 1.0 + h_goi_y).max(26.0) + 7.0 + 2.0;
    }
    // Phím tắt: kẻ ngang phía trên, mỗi mục [phím] việc, tự xuống hàng
    y += 8.0;
    p.hline(egui::Rangef::new(x, x + rong), y, Stroke::new(1.0, rh::VIEN_NHAT));
    y += 12.0;
    let mut xp = x;
    for (phim, viec) in md.phim {
        let ten_phim: Vec<&str> = phim.iter().map(|k| if *k == "Ctrl" && cfg!(target_os = "macos") { "Cmd" } else { *k }).collect();
        let g_phim: Vec<_> = ten_phim.iter().map(|k| p.layout_no_wrap((*k).to_string(), rh::chu(11.5), rh::CHU)).collect();
        let g_viec = p.layout_no_wrap((*viec).into(), rh::chu(12.5), rh::CHU_VUA);
        let w = g_phim.iter().map(|g| g.size().x + 12.0 + 4.0).sum::<f32>() + g_viec.size().x;
        if xp + w > x + rong && xp > x {
            xp = x;
            y += 26.0;
        }
        let mut xk = xp;
        for g in g_phim {
            let o = Rect::from_min_size(egui::pos2(xk, y), egui::vec2(g.size().x + 12.0, 20.0));
            p.rect(o, 5.0, rh::XAM, Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
            p.hline(egui::Rangef::new(o.left() + 4.0, o.right() - 4.0), o.bottom() - 1.0, Stroke::new(1.0, rh::VIEN));
            p.galley(egui::pos2(o.left() + 6.0, o.center().y - g.size().y / 2.0), g, rh::CHU);
            xk = o.right() + 4.0;
        }
        chu_nhan(ui, ("md_phim", *viec), egui::pos2(xk, y + 10.0 - g_viec.size().y / 2.0), g_viec, viec);
        xp += w + 14.0;
    }
    kq
}

/// Lớp phủ khi kéo file vào cửa sổ (chỉ chức năng nhận đầu vào): viền đứt xanh + chữ theo loại. Việc mở khi thả do
/// chức năng làm; lớp phủ chỉ để báo.
fn ve_lop_phu(ui: &egui::Ui, md: &ManDau, vung: Rect) {
    if md.dang_phat_trien || !md.nhan.co_nhan() || ui.ctx().input(|i| i.raw.hovered_files.is_empty()) {
        return;
    }
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::NULL.with("man_dau_keo_tha")));
    p.rect_filled(vung, 12.0, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xcc, 0x10));
    rh::vien_dut(&p, vung.shrink(2.0), 12.0, Stroke::new(2.0, rh::XANH), 7.0, 5.0);
    p.text(vung.center(), egui::Align2::CENTER_CENTER, md.nhan.chu_keo_tha(), rh::dam(18.0), rh::XANH);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::giao_dien::gan_day::{MucGanDay, TinhTrang};
    use crate::giao_dien::lich_su_mo::Viec;
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_man_dau_{ten}_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn bo_cuc_an_cot_cach_lam_khi_hep() {
        assert_eq!(bo_cuc(1600.0), (1196.0, true), "tấm trái = cửa sổ trừ lề 8 hai bên, cột phải 380 và khe 8");
        assert_eq!(bo_cuc(1000.0), (596.0, true));
        assert_eq!(bo_cuc(999.0), (983.0, false), "cửa sổ hẹp hơn 1000 thì ẩn cột phải");
        assert_eq!(bo_cuc(10.0), (0.0, false), "vùng rất hẹp không âm");
    }

    #[test]
    fn duong_dan_dan_bo_ngoac_dong_dau_va_kiem_dung_loai() {
        let d = thu_muc_tam("dan");
        let pdf = d.join("a b.pdf");
        let xlsx = d.join("bm.XLSX");
        let txt = d.join("x.txt");
        for f in [&pdf, &xlsx, &txt] {
            std::fs::write(f, b"x").unwrap();
        }
        let tm = NhanVao { thu_muc: true, pdf: false, bien_muc: false };
        let ca_hai = NhanVao { thu_muc: true, pdf: true, bien_muc: false };
        let bm = NhanVao { thu_muc: false, pdf: false, bien_muc: true };
        assert_eq!(duong_dan_dan(&d.display().to_string(), tm), Ok(d.clone()));
        assert_eq!(duong_dan_dan(&format!("\"{}\"", pdf.display()), ca_hai), Ok(pdf.clone()), "bỏ ngoặc kép (Copy as path), đường dẫn có dấu cách");
        assert_eq!(duong_dan_dan(&format!("'{}'", d.display()), tm), Ok(d.clone()), "ngoặc đơn");
        assert_eq!(duong_dan_dan(&format!("  {}  \nrác dòng 2", d.display()), tm), Ok(d.clone()), "chỉ lấy dòng đầu, trim");
        assert_eq!(duong_dan_dan(&d.display().to_string(), bm), Err(()), "thư mục khi chỉ nhận biên mục");
        assert_eq!(duong_dan_dan(&pdf.display().to_string(), tm), Err(()), "file khi chỉ nhận thư mục");
        assert_eq!(duong_dan_dan(&xlsx.display().to_string(), bm), Ok(xlsx.clone()), "đuôi hoa");
        assert_eq!(duong_dan_dan(&xlsx.display().to_string(), ca_hai), Err(()), "xlsx không phải PDF");
        assert_eq!(duong_dan_dan(&txt.display().to_string(), ca_hai), Err(()));
        assert_eq!(duong_dan_dan(&d.join("khong_co").display().to_string(), ca_hai), Err(()));
        assert_eq!(duong_dan_dan("", ca_hai), Err(()));
        assert_eq!(duong_dan_dan("\"\"", ca_hai), Err(()));
        let _ = std::fs::remove_dir_all(&d);
    }

    struct Th {
        h: egui_kittest::Harness<'static>,
        bam: Rc<RefCell<Option<BamManDau>>>,
        viec: Rc<Cell<Option<Viec>>>,
    }

    fn dung(md: &'static ManDau, ds: Rc<RefCell<(Vec<MucGanDay>, Vec<bool>)>>) -> Th {
        let bam = Rc::new(RefCell::new(None));
        let viec = Rc::new(Cell::new(None));
        let (b2, v2) = (bam.clone(), viec.clone());
        let mut da_cai = false;
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            chan_trang::dat_thong_tin(ui.ctx(), chan_trang::ThongTinMay { ten_pc: "PC-SOHOA-01".into(), mac: "A4:5E:60:12:9C:0F".into(), ip: "192.168.1.25".into() });
            {
                let d = ds.borrow();
                lich_su_mo::dat_du_lieu(ui.ctx(), &d.0, &d.1);
            }
            if let Some(k) = ve(ui, md) {
                *b2.borrow_mut() = Some(k);
            }
            if let Some(v) = lich_su_mo::lay_viec(ui.ctx()) {
                v2.set(Some(v));
            }
        });
        Th { h, bam, viec }
    }

    fn rong() -> Rc<RefCell<(Vec<MucGanDay>, Vec<bool>)>> {
        Rc::new(RefCell::new((vec![], vec![])))
    }

    #[test]
    fn man_dau_co_dau_vao_nut_va_cach_lam() {
        let mut t = dung(&XOA_GHIM, rong());
        t.h.run();
        t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
        t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
        t.h.get_by_role_and_label(Role::Link, "Hướng dẫn");
        t.h.get_by_role_and_label(Role::Link, "Trang chủ");
        // Tên bước là Label, khác nút cùng chữ
        t.h.get_by_role_and_label(Role::Label, "Chọn vùng · Crop");
        // Màn làm việc không lẫn vào
        assert!(t.h.query_by_label("Thư mục hồ sơ PDF:").is_none());
        t.h.get_by_role_and_label(Role::Button, "Mở file PDF").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoFile));
        t.h.get_by_role_and_label(Role::Label, "Kéo thả thư mục hoặc file PDF vào đây");
        t.h.get_by_role_and_label(Role::Label, "Bước kế tiếp: Đếm trang A4");
        t.h.get_by_role_and_label(Role::Button, "Mở thư mục").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoThuMuc));
        t.h.get_by_role_and_label(Role::Link, "Hướng dẫn").click();
        t.h.run();
        assert_eq!(chan_trang::lay_viec(&t.h.ctx), Some(ViecChung::HuongDan));
    }

    #[test]
    fn nut_dung_voi_tung_chuc_nang() {
        let mut t = dung(&DEM, rong());
        t.h.run();
        t.h.get_by_role_and_label(Role::Button, "Chọn thư mục");
        t.h.get_by_role_and_label(Role::Label, "Chọn thư mục");
        let mut t = dung(&MUC_LUC, rong());
        t.h.run();
        t.h.get_by_role_and_label(Role::Button, "Mở file biên mục").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoFile));
        let mut t = dung(&BOC_TACH, rong());
        t.h.run();
        t.h.get_by_role_and_label(Role::Button, "Chọn thư mục");
        t.h.get_by_role_and_label(Role::Button, "Nguồn khác…").click();
        t.h.run();
        t.h.get_by_label("Google Drive");
        t.h.get_by_label("Kho S3");
    }

    #[test]
    fn dan_duong_dan_tra_dan_hoac_bao_sai_loai() {
        let d = thu_muc_tam("dan_ui");
        let mut t = dung(&DEM, rong());
        t.h.run();
        t.h.event(egui::Event::Paste(d.display().to_string()));
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::Dan(d.clone())));
        // Mục lục chỉ nhận file biên mục: thư mục → không mở, báo sai
        let mut t = dung(&MUC_LUC, rong());
        t.h.run();
        t.h.get_by_label("dán đường dẫn");
        t.h.event(egui::Event::Paste(d.display().to_string()));
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), None);
        t.h.run();
        t.h.get_by_label_contains("Không phải file biên mục có trên máy");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn muc(cn: ChucNang, duong: &str, tt: &str) -> MucGanDay {
        MucGanDay::moi(cn, duong, TinhTrang { chu: tt.into(), ..Default::default() })
    }

    #[test]
    fn gan_day_10_dong_moi_nhat_bo_loc_va_dong_mat() {
        // 12 mục Xóa ghim, mới nhất trước: 7 thư mục + 5 file; mục thứ 12 (cũ nhất) không hiện
        let mut ds = Vec::new();
        for i in 0..12 {
            let duong = if i % 2 == 0 { format!("/d/TM_{i:02}") } else { format!("/d/F_{i:02}.pdf") };
            ds.push(muc(ChucNang::XoaGhim, &duong, "18 file"));
        }
        let mut mat = vec![false; 12];
        mat[3] = true; // F_03.pdf
        let nguon = Rc::new(RefCell::new((ds, mat)));
        let mut t = dung(&XOA_GHIM, nguon.clone());
        t.h.run();
        // 10 dòng đầu: TM_00..TM_08 (5 thư mục: 0,2,4,6,8) + F_01..F_09 (5 file: 1,3,5,7,9)
        for i in 0..10 {
            let ten = if i % 2 == 0 { format!("TM_{i:02}") } else if i == 3 { "F_03.pdf — Không còn trên máy".to_string() } else { format!("F_{i:02}.pdf") };
            t.h.get_by_role_and_label(Role::Button, &ten);
        }
        assert!(t.h.query_by_label("TM_10").is_none() && t.h.query_by_label("F_11.pdf").is_none(), "chỉ 10 dòng");
        t.h.get_by_role_and_label(Role::Button, "Tất cả 10");
        t.h.get_by_role_and_label(Role::Button, "Thư mục 5");
        t.h.get_by_role_and_label(Role::Button, "File 5").click();
        t.h.run();
        assert!(t.h.query_by_label("TM_00").is_none(), "lọc File: không còn thư mục");
        t.h.get_by_role_and_label(Role::Button, "F_01.pdf");
        // Dòng mất: bấm không có việc, × vẫn bỏ được
        t.h.get_by_role_and_label(Role::Button, "F_03.pdf — Không còn trên máy").click();
        t.h.run();
        assert_eq!(t.viec.take(), None);
        t.h.get_by_role_and_label(Role::Button, "Bỏ F_03.pdf khỏi lịch sử").click();
        t.h.run();
        assert_eq!(t.viec.take(), Some(Viec::Xoa(3)));
        // Dòng còn: bấm → mở
        t.h.get_by_role_and_label(Role::Button, "F_01.pdf").click();
        t.h.run();
        assert_eq!(t.viec.take(), Some(Viec::Mo(1)));
        // Đang nhớ "File" mà dữ liệu chỉ còn thư mục → về "Tất cả", đủ dòng
        *nguon.borrow_mut() = ((0..4).map(|i| muc(ChucNang::XoaGhim, &format!("/d/Chi_TM_{i}"), "")).collect(), vec![]);
        t.h.run();
        t.h.run();
        for i in 0..4 {
            t.h.get_by_role_and_label(Role::Button, &format!("Chi_TM_{i}"));
        }
        assert!(t.h.query_by_label("Tất cả 4").is_none(), "một loại thì không có bộ lọc");
    }

    #[test]
    fn gan_day_chi_hien_dong_cua_chuc_nang_va_khong_loc_khi_mot_loai() {
        let ds = vec![muc(ChucNang::Dem, "/a/Dem_1", "3 file"), muc(ChucNang::Tach, "/a/Tach_1", "")];
        let mut t = dung(&DEM, Rc::new(RefCell::new((ds, vec![]))));
        t.h.run();
        t.h.get_by_role_and_label(Role::Button, "Dem_1");
        assert!(t.h.query_by_label("Tach_1").is_none());
        assert!(t.h.query_by_role_and_label(Role::Button, "Thư mục 1").is_none());
    }

    #[test]
    fn gan_day_trong_hien_khung_huong_dan() {
        let mut t = dung(&XOA_GHIM, rong());
        t.h.run();
        t.h.get_by_label("Chưa có thư mục hay file nào");
        t.h.get_by_label_contains("Thư mục, file bạn mở ở Xóa ghim sẽ hiện ở đây");
    }

    #[test]
    fn man_scan_canon_nut_lenh_khong_nhan_duong_dan() {
        let mut t = dung(&SCAN_CANON, rong());
        t.h.run();
        t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
        assert!(t.h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
        assert!(t.h.query_by_label("dán đường dẫn").is_none());
        t.h.get_by_role_and_label(Role::Button, "Quét").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::Lenh("Quét")));
        let d = thu_muc_tam("sc_dan");
        t.h.event(egui::Event::Paste(d.display().to_string()));
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), None, "không nhận dán đường dẫn");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn man_dang_phat_trien_nut_tat_va_link_chuc_nang() {
        let mut t = dung(&DOI_TEN, rong());
        t.h.run();
        t.h.get_by_label("Chức năng này chưa dùng được");
        t.h.get_by_role_and_label(Role::Label, "Sẽ làm gì");
        assert!(t.h.query_by_label("dán đường dẫn").is_none(), "không nhận dán");
        assert!(t.h.query_by_role_and_label(Role::Button, "Chọn thư mục").is_none(), "không có nút mở đầu vào");
        assert!(t.h.query_by_role_and_label(Role::Label, "Gần đây").is_none(), "không có lịch sử");
        // Tấm dưới cột phải dẫn sang bước kế tiếp (Đóng gói SIP đã dùng được)
        t.h.get_by_role_and_label(Role::Label, "Bước kế tiếp: Đóng gói SIP");
        t.h.get_by_role_and_label(Role::Button, "Mở").click();
        t.h.run();
        assert_eq!(chan_trang::lay_viec(&t.h.ctx), Some(ViecChung::MoChucNang(ChonChucNang::Aip)));
        let d = thu_muc_tam("dev");
        t.h.event(egui::Event::Paste(d.display().to_string()));
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), None, "màn đang phát triển không nhận dán");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn man_dau_ky_so_nut_dung_mau_nhan_moi_va_khong_dang_phat_trien() {
        let mut t = dung(&KY_SO, rong());
        t.h.run();
        t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
        t.h.get_by_role_and_label(Role::Button, "Mở file PDF").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoFile));
        t.h.get_by_role_and_label(Role::Label, "Chọn chứng thư, đặt dấu");
        t.h.get_by_role_and_label(Role::Button, NUT_KIEM_TRA).click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::Lenh(NUT_KIEM_TRA)));
        t.h.get_by_role_and_label(Role::Link, "Trang chủ");
        assert!(t.h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
        assert!(!KY_SO.dang_phat_trien && KY_SO.cn == Some(ChucNang::KySo));
        assert!(KY_SO.nhan.thu_muc && KY_SO.nhan.pdf, "nhận thư mục và file PDF");
    }

    #[test]
    fn khoi_phu_day_gan_day_xuong_va_ve_trong_vung_cap() {
        let da_ve = Rc::new(Cell::new(None::<Rect>));
        let d2 = da_ve.clone();
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            let mut ve_khoi = |ui: &mut egui::Ui, r: Rect| {
                d2.set(Some(r));
                ui.label("KHOI-PHU");
            };
            let _ = ve_voi(ui, &KY_SO, None, Some(KhoiPhu { cao: 100.0, ve: &mut ve_khoi }));
        });
        h.run();
        h.get_by_label("KHOI-PHU");
        let r = da_ve.get().expect("khối phụ được vẽ");
        assert_eq!(r.height(), 100.0);
    }

    #[test]
    fn man_dau_vua_cua_so_nho_khong_cot_cach_lam() {
        let bam = Rc::new(RefCell::new(None::<BamManDau>));
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(800.0, 420.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            *bam.borrow_mut() = ve(ui, &TACH);
        });
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn").is_none());
    }

    /// Chụp trang chính của từng chức năng ra `<DEMA4_ANH>/md-<tên>.png` để so với prototype:
    /// `DEMA4_ANH=<thư mục> cargo test --release chup_man_dau -- --ignored`.
    #[test]
    #[ignore]
    fn chup_man_dau() {
        let Some(thu_muc) = std::env::var_os("DEMA4_ANH") else { return };
        let thu_muc = PathBuf::from(thu_muc);
        let tt = |chu: &str, xong, tong| TinhTrang { chu: chu.into(), xong, tong, loi: false };
        for (ten, md, cn) in [("dem", &DEM, ChucNang::Dem), ("tach", &TACH, ChucNang::Tach), ("muc-luc", &MUC_LUC, ChucNang::MucLuc), ("boc-tach", &BOC_TACH, ChucNang::BocTach), ("xoa-ghim", &XOA_GHIM, ChucNang::XoaGhim), ("scan", &SCAN_CANON, ChucNang::ScanCanon), ("ky-so", &KY_SO, ChucNang::KySo), ("doi-ten", &DOI_TEN, ChucNang::Dem), ("sip", &AIP, ChucNang::DongGoi)] {
            let duoi = if cn == ChucNang::MucLuc { ".xlsx" } else { "" };
            let ds = vec![
                MucGanDay::moi(cn, format!("D:\\HoSo\\HoSo_2026_Q4{duoi}"), tt("Đã xong 48/48 file", 48, 48)),
                MucGanDay::moi(cn, format!("\\\\may-chu\\luu-tru\\So_hoa\\Phong_Noi_vu_2018{duoi}"), tt("Đã làm 30/96 file", 30, 96)),
                MucGanDay::moi(cn, format!("C:\\Users\\Admin\\Desktop\\Mau_thu{duoi}"), tt("Chưa làm", 0, 0)),
            ];
            let cot = (cn == ChucNang::KySo).then(|| CotPhu {
                tieu_de: "Danh sách chứng thư",
                nut: Some(NUT_QUET_LAI),
                dong: vec![
                    DongPhu { ten: "NGUYỄN VĂN AN".into(), phu: vec!["UBND xã Nông Hạ".into(), "USB 1 · hạn dùng tới 12/2027".into()], trang_thai: "Ký được".into(), tot: true },
                    DongPhu { ten: "TRẦN THỊ BÌNH".into(), phu: vec!["Văn phòng UBND xã Nông Hạ".into(), "USB 2 · hạn dùng tới 03/2027".into()], trang_thai: "Không ký được".into(), tot: false },
                ],
                trong: String::new(),
            });
            let mut da_cai = false;
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1366.0, 726.0)).build_ui(move |ui| {
                if !std::mem::replace(&mut da_cai, true) {
                    crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
                }
                chan_trang::dat_thong_tin(ui.ctx(), chan_trang::ThongTinMay { ten_pc: "PC-SOHOA-01".into(), mac: "A4:5E:60:12:9C:0F".into(), ip: "192.168.1.24".into() });
                lich_su_mo::dat_du_lieu(ui.ctx(), &ds, &[false, false, true]);
                ve_day_du(ui, md, None, None, cot.as_ref());
            });
            h.run_steps(4);
            h.render().unwrap().save(thu_muc.join(format!("md-{ten}.png"))).unwrap();
        }
    }
}
