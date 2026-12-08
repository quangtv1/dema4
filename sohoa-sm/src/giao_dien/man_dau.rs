//! Trang chính (màn đầu) của một chức năng khi chưa mở đầu vào, kiểu Red Hat đã duyệt. Tấm trái: icon + tên + mô tả +
//! nhãn tóm tắt → vùng kéo thả có các nút mở (Ctrl+V dán đường dẫn) → "Gần đây" (≤ 10 mục), cạnh đó là danh sách phụ
//! của chức năng nếu có (chứng thư, mẫu mục lục). Cột phải 380: tấm "Hướng dẫn" 3 bước + phím tắt, và tấm bước kế tiếp.
//! Thanh đáy chung ở dưới, lớp phủ khi kéo file vào cửa sổ. Chức năng đang phát triển: thẻ vàng thay vùng kéo thả, không
//! có "Gần đây". Chỉ vẽ và báo việc người dùng bấm (`BamManDau`); mở đầu vào là việc của chức năng.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::gan_day::ChucNang;
use crate::giao_dien::{chu_de, rh};

mod co_dien;
mod red_hat;

pub(crate) use red_hat::tieu_de_khoi;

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
    /// Cây thư mục mẫu hiện ngay dưới bước 1: (tên tab, cây, chú thích). Rỗng = không có.
    pub cay_mau: &'static [(&'static str, &'static str, &'static str)],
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
    /// Mục kho thứ `i` trong menu "Nguồn khác" (xem `dat_kho_nguon_khac`).
    Kho(usize),
    /// Mục "+ Đăng nhập kho…" của menu "Nguồn khác".
    DangNhapKho,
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: &[],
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
    cay_mau: CAY_MAU_SIP,
    the_duoi: TheDuoi::Lenh { icon: "bang_tinh", tieu_de: "Chưa có file Excel biên mục?", mo_ta: "Tải file mẫu đúng TT 05: sheet Hồ sơ, Văn bản và danh mục mã.", nut: NUT_EXCEL_MAU },
};

/// Cây thư mục mẫu của Đóng gói SIP (tab Hồ sơ mặc định).
const CAY_MAU_SIP: &[(&str, &str, &str)] = &[
    (
        "Hồ sơ",
        r"Lo_nop_2024/
├─ bien_muc.xlsx
├─ HS 160/
│  ├─ H49.2001.160.1.pdf
│  └─ H49.2001.160.2.pdf
└─ HS 161/
   └─ H49.2001.161.1.pdf",
        "Excel: sheet Hồ sơ (1 dòng = 1 ZIP) + Văn bản. Tên PDF = mã hồ sơ + . + số thứ tự.",
    ),
    (
        "Tài liệu rời lẻ",
        r"Lo_tai_lieu_2024/
├─ Goi 01/
│  ├─ bien_muc.xlsx
│  └─ VB001.pdf
└─ Goi 02/
   ├─ bien_muc.xlsx
   └─ VB002.pdf",
        "Mỗi thư mục 1 gói: Excel có sheet Tài liệu rời lẻ (1 dòng) + Văn bản.",
    ),
];

/// Chiều cao khối cây mẫu (tab + khung cây + chú thích) ở bề ngang `rong`; 0 nếu chức năng không có cây mẫu.
pub(crate) fn cao_cay_mau(ui: &egui::Ui, md: &ManDau, rong: f32) -> f32 {
    md.cay_mau.iter().map(|(_, cay, ghi)| {
        let h_cay = ui.painter().layout_no_wrap((*cay).into(), font_cay(), rh::CHU).size().y;
        let h_ghi = doan(ui, ghi, rh::chu(11.5), rh::CHU_PHU, rong, chu_de::co(15.0), 2).size().y;
        chu_de::khung(22.0) + 6.0 + h_cay + 14.0 + 4.0 + h_ghi
    }).fold(0.0, f32::max)
}

fn font_cay() -> egui::FontId {
    egui::FontId::monospace(chu_de::co(11.5))
}

/// Vẽ cây mẫu từ `goc`, rộng `rong`: hàng tab (nhớ tab đang chọn theo chức năng), khung chữ đều nét, chú thích.
/// `mau` = màu tab đang chọn. Trả chiều cao đã vẽ.
pub(crate) fn ve_cay_mau(ui: &mut egui::Ui, md: &ManDau, goc: egui::Pos2, rong: f32, mau: Color32) -> f32 {
    if md.cay_mau.is_empty() {
        return 0.0;
    }
    let id = egui::Id::unique(("md_cay_mau", md.ten));
    let mut chon = ui.ctx().data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(md.cay_mau.len() - 1);
    let p = ui.painter().clone();
    let h_tab = chu_de::khung(22.0);
    let mut x = goc.x;
    for (i, (ten, _, _)) in md.cay_mau.iter().enumerate() {
        let w = p.layout_no_wrap((*ten).into(), rh::chu(12.0), rh::CHU).size().x + 22.0;
        let o = Rect::from_min_size(egui::pos2(x, goc.y), egui::vec2(w, h_tab));
        let ph = ui.interact(o, id.with(i), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if ph.clicked() {
            chon = i;
            ui.ctx().data_mut(|d| d.insert_temp(id, i));
        }
        let dang = i == chon;
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, *ten));
        let (nen, chu) = if dang { (mau, Color32::WHITE) } else if ph.hovered() { (rh::XAM, rh::CHU) } else { (Color32::WHITE, rh::CHU_VUA) };
        p.rect(o, h_tab / 2.0, nen, Stroke::new(1.0, if dang { mau } else { rh::VIEN }), egui::StrokeKind::Inside);
        let g = p.layout_no_wrap((*ten).into(), if dang { rh::dam(12.0) } else { rh::chu(12.0) }, chu);
        p.galley(o.center() - g.size() / 2.0, g, chu);
        x = o.right() + 6.0;
    }
    let (_, cay, ghi) = md.cay_mau[chon];
    let g = p.layout_no_wrap(cay.into(), font_cay(), rh::CHU);
    let khung = Rect::from_min_size(egui::pos2(goc.x, goc.y + h_tab + 6.0), egui::vec2(rong, g.size().y + 14.0));
    p.rect(khung, 8.0, rh::XAM, Stroke::new(1.0, rh::VIEN_NHAT), egui::StrokeKind::Inside);
    p.with_clip_rect(khung.shrink(1.0)).galley(khung.min + egui::vec2(12.0, 7.0), g, rh::CHU);
    ui.interact(khung, id.with("cay"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, cay));
    let g_ghi = doan(ui, ghi, rh::chu(11.5), rh::CHU_PHU, rong, chu_de::co(15.0), 2);
    let y_ghi = khung.bottom() + 4.0;
    let h_ghi = g_ghi.size().y;
    chu_nhan(ui, id.with("ghi"), egui::pos2(goc.x, y_ghi), g_ghi, ghi);
    y_ghi + h_ghi - goc.y
}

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
    cay_mau: &[],
    the_duoi: TheDuoi::KeTiep(ChonChucNang::XoaGhim),
};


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

fn id_kho_nguon_khac() -> egui::Id {
    egui::Id::NULL.with("man_dau_kho_nguon_khac")
}

/// Tên các kho đã đăng nhập cho menu "Nguồn khác…" của màn đầu (gọi trước khi vẽ màn đầu mỗi khung hình).
pub fn dat_kho_nguon_khac(ctx: &egui::Context, ten: Vec<String>) {
    ctx.data_mut(|d| d.insert_temp(id_kho_nguon_khac(), ten));
}

/// Menu của nút "Nguồn khác…": các kho đã đăng nhập, "+ Đăng nhập kho…", Google Drive (chưa có).
fn menu_nguon_khac(nut: &egui::Response) -> Option<BamManDau> {
    let ds = nut.ctx.data(|d| d.get_temp::<Vec<String>>(id_kho_nguon_khac())).unwrap_or_default();
    let mut kq = None;
    egui::Popup::menu(nut).show(|ui| {
        for (i, ten) in ds.iter().enumerate() {
            if ui.button(ten).clicked() {
                kq = Some(BamManDau::Kho(i));
            }
        }
        if !ds.is_empty() {
            ui.separator();
        }
        if ui.button("+ Đăng nhập kho…").clicked() {
            kq = Some(BamManDau::DangNhapKho);
        }
        ui.add_enabled(false, egui::Button::selectable(false, "Google Drive (Sắp có)")).on_disabled_hover_text("Có ở bản sau");
    });
    kq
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

/// Như `ve_voi`, kèm danh sách phụ cạnh "Gần đây" (chỉ kiểu Red Hat vẽ danh sách phụ).
pub fn ve_day_du(ui: &mut egui::Ui, md: &ManDau, rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>, cot: Option<&CotPhu>) -> Option<BamManDau> {
    let dan = xu_ly_dan(ui.ctx(), md);
    chan_trang::ve(ui, false);
    let mut kq = None;
    if chu_de::la_co_dien(ui.ctx()) && co_dien::ap_dung(md) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| kq = co_dien::ve_noi_dung(ui, md, rieng, khoi));
    } else {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(rh::NEN)).show(ui, |ui| kq = red_hat::ve_noi_dung(ui, md, rieng, khoi, cot));
    }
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


/// Vẽ `g` tại `goc` và ghi nhãn trợ năng `nhan` cho vùng chữ.
pub(crate) fn chu_nhan(ui: &egui::Ui, id: impl egui::AsIdSalt, goc: egui::Pos2, g: std::sync::Arc<egui::Galley>, nhan: &str) -> Rect {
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
    use super::red_hat::bo_cuc;
    use super::*;
    use crate::giao_dien::lich_su_mo;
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
        dung_voi(md, ds, false)
    }

    fn dung_voi(md: &'static ManDau, ds: Rc<RefCell<(Vec<MucGanDay>, Vec<bool>)>>, co_dien: bool) -> Th {
        let bam = Rc::new(RefCell::new(None));
        let viec = Rc::new(Cell::new(None));
        let (b2, v2) = (bam.clone(), viec.clone());
        let mut da_cai = false;
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            if co_dien {
                chu_de::dat(ui.ctx(), chu_de::ChuDe { mau: chu_de::MauGiaoDien::CoDien, ..Default::default() });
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
    fn man_dau_co_dien_tra_cung_viec_bam_nhu_red_hat() {
        let mut t = dung_voi(&XOA_GHIM, rong(), true);
        t.h.run();
        t.h.get_by_role_and_label(Role::Label, "Cách làm");
        t.h.get_by_role_and_label(Role::Label, "Chọn vùng · Crop");
        t.h.get_by_role_and_label(Role::Label, "Đầu vào:");
        t.h.get_by_role_and_label(Role::Button, "Mở file PDF").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoFile));
        t.h.get_by_role_and_label(Role::Button, "Mở thư mục").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoThuMuc));
        t.h.get_by_role_and_label(Role::Link, "Hướng dẫn").click();
        t.h.run();
        assert_eq!(chan_trang::lay_viec(&t.h.ctx), Some(ViecChung::HuongDan));
        // Chưa có lịch sử: khung trống báo bằng chữ, không có bộ lọc
        t.h.get_by_role_and_label(Role::Label, "Chưa có thư mục hay file nào");
    }

    #[test]
    fn man_dau_co_dien_nguon_khac_mo_menu_va_ky_so_cung_ve_co_dien() {
        let mut t = dung_voi(&BOC_TACH, rong(), true);
        t.h.run();
        t.h.get_by_role_and_label(Role::Button, "Nguồn khác…").click();
        t.h.run();
        t.h.get_by_label("Google Drive (Sắp có)");
        t.h.get_by_label("+ Đăng nhập kho…");
        assert!(co_dien::ap_dung(&KY_SO) && !co_dien::ap_dung(&DOI_TEN) && co_dien::ap_dung(&MUC_LUC));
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
        t.h.get_by_label("Google Drive (Sắp có)");
        t.h.get_by_label("+ Đăng nhập kho…");
    }

    #[test]
    fn nguon_khac_liet_ke_kho_da_dang_nhap_va_tra_dung_viec_bam() {
        for co_dien in [false, true] {
            let mut t = dung_voi(&BOC_TACH, rong(), co_dien);
            dat_kho_nguon_khac(&t.h.ctx, vec!["RustFS 10.20.0.36".into(), "Amazon S3 – AKIA…".into()]);
            t.h.run();
            t.h.get_by_role_and_label(Role::Button, "Nguồn khác…").click();
            t.h.run();
            t.h.get_by_label("Amazon S3 – AKIA…");
            t.h.get_by_label("RustFS 10.20.0.36").click();
            t.h.run();
            assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::Kho(0)), "cổ điển = {co_dien}");
            t.h.get_by_role_and_label(Role::Button, "Nguồn khác…").click();
            t.h.run();
            t.h.get_by_label("+ Đăng nhập kho…").click();
            t.h.run();
            assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::DangNhapKho), "cổ điển = {co_dien}");
        }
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

    #[test]
    fn sip_hien_cay_mau_duoi_buoc_1_mac_dinh_tab_ho_so() {
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 750.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            let _ = ve_voi(ui, &AIP, None, None);
        });
        h.run();
        assert!(h.query_by_label("Tài liệu rời lẻ").is_some(), "có tab Tài liệu rời lẻ");
        assert!(h.query_by_label_contains("H49.2001.160.1.pdf").is_some(), "mặc định hiện cây Hồ sơ");
        h.get_by_label("Tài liệu rời lẻ").click();
        h.run();
        assert!(h.query_by_label_contains("VB001.pdf").is_some(), "bấm tab đổi sang cây Tài liệu rời lẻ");
    }
}
