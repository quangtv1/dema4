//! Màn đầu của một chức năng (chưa mở đầu vào), kiểu đã duyệt: dải đầu (icon màu nhấn, tên, mô tả, "Hướng dẫn") →
//! hàng "Đầu vào:" (ô giả + nút mở; Ctrl+V dán đường dẫn) → "Gần đây" (≤ 10 mục) | cột "Cách làm" 3 bước, thanh đáy
//! chung ở dưới và lớp phủ khi kéo file vào cửa sổ. Chức năng đang phát triển: nút tắt, cột mờ, ô ghi chú thay
//! "Gần đây". Chỉ vẽ và báo việc người dùng bấm (`BamManDau`); mở đầu vào là việc của chức năng.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::chu_de::{ChuDam, MauNhan, HO_FONT_DAM, MD_CHAM_DAI, MD_CHU, MD_CHU_PHU, MD_LINK, MD_NEN_DAI, MD_VIEN, MD_XANH, NHAN_BOC_TACH, NHAN_DANG_PHAT_TRIEN, NHAN_DEM, NHAN_DONG_GOI, NHAN_KY_SO, NHAN_MUC_LUC, NHAN_SCAN_CANON, NHAN_TACH, NHAN_XOA_GHIM};
use crate::giao_dien::gan_day::ChucNang;
use crate::giao_dien::{icon_svg, lich_su_mo};

const CAO_DAI: f32 = 78.0;
const RONG_TOI_DA: f32 = 1040.0;
const RONG_COT_PHAI: f32 = 230.0;
const KHE_COT: f32 = 36.0;
/// Khoảng từ khối đầu cột phải tới "Cách làm" (kẻ ngang ở giữa).
const KHE_DAU_COT: f32 = 24.0;
const CAO_O: f32 = 30.0;
const CAO_NUT: f32 = 28.0;
const BUOC_CAO: f32 = 74.0;
const VIEN_DAI: Color32 = Color32::from_rgb(0xdc, 0xe5, 0xf5);
const VIEN_O: Color32 = Color32::from_rgb(0xc9, 0xcc, 0xd1);
const NEN_NUT: Color32 = Color32::from_rgb(0xf6, 0xf7, 0xf8);
const NEN_NUT_RE: Color32 = Color32::from_rgb(0xec, 0xee, 0xf0);
const VIEN_NUT: Color32 = Color32::from_rgb(0xd5, 0xd8, 0xdc);
const VANG_THU_MUC: Color32 = Color32::from_rgb(0xE5, 0xA8, 0x2B);
const CAM_LOI: Color32 = Color32::from_rgb(0xc2, 0x41, 0x0c);
const NHAN_DEV_NEN: Color32 = Color32::from_rgb(0xfe, 0xf3, 0xc7);
const NHAN_DEV_CHU: Color32 = Color32::from_rgb(0x92, 0x40, 0x0e);
const NEN_GHI_CHU: Color32 = Color32::from_rgb(0xff, 0xfb, 0xeb);
const VIEN_GHI_CHU: Color32 = Color32::from_rgb(0xf3, 0xe3, 0xb0);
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
    pub icon: &'static str,
    pub ten: &'static str,
    pub goi_y: &'static str,
}

/// Dữ liệu chữ và kiểu của màn đầu một chức năng.
#[derive(Debug, Clone, Copy)]
pub struct ManDau {
    pub ten: &'static str,
    pub mo_ta: &'static str,
    pub icon: &'static str,
    pub mau: MauNhan,
    /// `None` = chức năng đang phát triển (không có lịch sử, không mở được đầu vào).
    pub cn: Option<ChucNang>,
    pub vao: &'static [NutVao],
    pub nhan: NhanVao,
    /// Chữ gợi ý trong ô giả.
    pub goi_y: &'static str,
    pub buoc: [BuocDau; 3],
    pub dang_phat_trien: bool,
    /// Link ở ô ghi chú của màn đang phát triển: các chức năng đang phát triển còn lại.
    pub cung_dang_phat_trien: &'static [(&'static str, ChonChucNang)],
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

const NHAN_THU_MUC: NhanVao = NhanVao { thu_muc: true, pdf: false, bien_muc: false };

pub const DEM: ManDau = ManDau {
    ten: "Đếm trang A4",
    mo_ta: "Đếm trang mọi PDF trong thư mục (cả thư mục con), phân loại khổ giấy và quy ra trang A4; cảnh báo trang sát ngưỡng khổ, DPI bất thường, file đã ký số.",
    icon: "dem",
    mau: NHAN_DEM,
    cn: Some(ChucNang::Dem),
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    goi_y: "Chọn hoặc kéo thả thư mục vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Chọn thư mục", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { icon: "bang", ten: "Đếm, xem theo khổ", goi_y: "Bảng từng trang, lọc A0–A7, bấm tên file để mở." },
        BuocDau { icon: "file_xuong", ten: "Lấy kết quả", goi_y: "Tự lưu _dem.txt; copy dán thẳng vào Excel." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const TACH: ManDau = ManDau {
    ten: "Tách văn bản",
    mo_ta: "Tách hồ sơ PDF scan thành từng văn bản theo tờ index (mã vạch), tự bỏ trang trắng, gợi ý trang xoay. Người duyệt nhãn trước khi tách; file gốc giữ nguyên.",
    icon: "keo",
    mau: NHAN_TACH,
    cn: Some(ChucNang::Tach),
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    goi_y: "Chọn hoặc kéo thả thư mục vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Chọn thư mục hồ sơ", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { icon: "duyet", ten: "Duyệt nhãn", goi_y: "Xem Index · Trắng · Split; duyệt Nghi trắng, Nghi xoay." },
        BuocDau { icon: "moi_trang", ten: "Tách văn bản", goi_y: "Mỗi hồ sơ một thư mục, kèm log kết quả." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const MUC_LUC: ManDau = ManDau {
    ten: "Sinh mục lục hồ sơ",
    mo_ta: "Sinh mục lục văn bản cho từng hồ sơ từ file biên mục Excel / CSV theo mẫu DOCX của đơn vị; xem mẫu, xem trước từng hồ sơ rồi xuất hàng loạt.",
    icon: "muc_luc",
    mau: NHAN_MUC_LUC,
    cn: Some(ChucNang::MucLuc),
    vao: &[NutVao::FileBienMuc],
    nhan: NhanVao { thu_muc: false, pdf: false, bien_muc: true },
    goi_y: "Chọn hoặc kéo thả file .xlsx, .csv vào đây…",
    buoc: [
        BuocDau { icon: "bang_tinh", ten: "Mở file biên mục", goi_y: "Bấm nút hoặc kéo thả file .xlsx, .csv." },
        BuocDau { icon: "noi", ten: "Chọn mẫu, ghép biến", goi_y: "Biến tự khớp tên cột; sửa ở ô Lấy từ." },
        BuocDau { icon: "file_xuong", ten: "Sinh mục lục", goi_y: "Xem từng hồ sơ; mỗi hồ sơ một file DOCX." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const BOC_TACH: ManDau = ManDau {
    ten: "Bóc tách dữ liệu",
    mo_ta: "Đọc văn bản PDF bằng AI để lấy số ký hiệu, ngày tháng, trích yếu, cơ quan ban hành, người ký…; ghi ra Excel / Google Sheet, dùng làm file biên mục cho Sinh mục lục.",
    icon: "boc",
    mau: NHAN_BOC_TACH,
    cn: Some(ChucNang::BocTach),
    vao: &[NutVao::ThuMuc("Chọn thư mục"), NutVao::NguonKhac],
    nhan: NHAN_THU_MUC,
    goi_y: "Chọn hoặc kéo thả thư mục vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Chọn nguồn văn bản", goi_y: "Bấm nút hoặc kéo thả thư mục." },
        BuocDau { icon: "ai", ten: "Chọn mô hình đọc", goi_y: "Máy chủ nội bộ, Gemini, Claude, GPT…" },
        BuocDau { icon: "chay_net", ten: "Chọn loại, Bắt đầu", goi_y: "Thử đọc ở tab Trường dữ liệu rồi bấm Bắt đầu." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const XOA_GHIM: ManDau = ManDau {
    ten: "Xóa ghim",
    mo_ta: "Xoá vết ghim, lỗ bấm, vết bẩn ở mép trang PDF scan; Crop khung giữ, xoay, chỉnh nghiêng, bỏ trang trắng. Ghi ra thư mục <nguồn>_xoaghim — file gốc giữ nguyên.",
    icon: "tab_xoa",
    mau: NHAN_XOA_GHIM,
    cn: Some(ChucNang::XoaGhim),
    vao: &[NutVao::ThuMuc("Mở thư mục"), NutVao::FilePdf],
    nhan: NhanVao { thu_muc: true, pdf: true, bien_muc: false },
    goi_y: "Chọn hoặc kéo thả thư mục, file PDF vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Mở thư mục / file", goi_y: "Bấm nút hoặc kéo thả thư mục, file PDF." },
        BuocDau { icon: "tab_crop", ten: "Chọn vùng · Crop", goi_y: "Bật góc, mép hoặc vẽ vùng; Crop theo khổ giấy." },
        BuocDau { icon: "chay_net", ten: "Thực hiện", goi_y: "Trang B bị bỏ; kiểm kết quả ở khung Đích." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const DOI_TEN: ManDau = ManDau {
    ten: "Đổi tên (Bàn giao)",
    mo_ta: "Đổi tên hàng loạt file và thư mục theo quy tắc bàn giao của đơn vị, lấy thông tin từ kết quả Bóc tách; bỏ ký tự không hợp lệ, xem trước rồi mới đổi.",
    icon: "ten",
    mau: NHAN_DANG_PHAT_TRIEN,
    cn: None,
    vao: &[NutVao::ThuMuc("Chọn thư mục")],
    nhan: NHAN_THU_MUC,
    goi_y: "",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Chọn thư mục", goi_y: "Kèm file kết quả Bóc tách tương ứng." },
        BuocDau { icon: "ngoac", ten: "Chọn quy tắc bàn giao", goi_y: "Ghép biến, vd {so_ky_hieu}_{ngay_thang}." },
        BuocDau { icon: "chay_net", ten: "Xem trước, đổi tên", goi_y: "Tên cũ → tên mới; có log để hoàn tác." },
    ],
    dang_phat_trien: true,
    cung_dang_phat_trien: &[],
};

pub const KY_SO: ManDau = ManDau {
    ten: "Ký số",
    mo_ta: "Ký số văn bản PDF bằng USB token của đơn vị (chuẩn PAdES, có dấu thời gian của Ban Cơ yếu); khung chữ ký hiện trên trang, ký cả thư mục con một lần nhập PIN. Ghi ra <nguồn>_DaKySo — file gốc giữ nguyên.",
    icon: "ky",
    mau: NHAN_KY_SO,
    cn: Some(ChucNang::KySo),
    vao: &[NutVao::ThuMuc("Mở thư mục"), NutVao::FilePdf],
    nhan: NhanVao { thu_muc: true, pdf: true, bien_muc: false },
    goi_y: "Chọn hoặc kéo thả thư mục, file PDF vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Mở thư mục / file", goi_y: "Bấm nút hoặc kéo thả thư mục, file PDF." },
        BuocDau { icon: "token", ten: "Chọn chứng thư", goi_y: "Cắm USB token; chọn chứng thư, đặt khung chữ ký trên trang." },
        BuocDau { icon: "ky", ten: "Ký số", goi_y: "Nhập PIN một lần, ký cả lô; kiểm lại ở tab Kiểm tra." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const AIP: ManDau = ManDau {
    ten: "Đóng gói SIP",
    mo_ta: "Đóng gói hồ sơ thành gói thông tin nộp lưu (SIP) theo Thông tư 05/2025/TT-BNV: mỗi hồ sơ một file ZIP gồm văn bản PDF, siêu dữ liệu EAD từ file Excel biên mục, METS và mã SHA-256 kiểm tra toàn vẹn. Ghi ra <nguồn>_SIP — file gốc giữ nguyên.",
    icon: "goi",
    mau: NHAN_DONG_GOI,
    cn: Some(ChucNang::DongGoi),
    vao: &[NutVao::ThuMuc("Mở thư mục")],
    nhan: NHAN_THU_MUC,
    goi_y: "Chọn hoặc kéo thả thư mục hồ sơ (PDF + Excel biên mục) vào đây…",
    buoc: [
        BuocDau { icon: "thu_muc", ten: "Mở thư mục hồ sơ", goi_y: "PDF đặt tên theo mã định danh, kèm file Excel biên mục." },
        BuocDau { icon: "duyet", ten: "Kiểm tra", goi_y: "Tự đối chiếu siêu dữ liệu, số trang, PDF/A, chữ ký số." },
        BuocDau { icon: "goi", ten: "Đóng gói", goi_y: "Nhập mã phông, bấm Đóng gói — ra ZIP + báo cáo Excel." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

pub const SCAN_CANON: ManDau = ManDau {
    ten: "Scan Canon",
    mo_ta: "Quét tài liệu từ máy scan Canon (dòng DR) ra PDF.",
    icon: "may_quet",
    mau: NHAN_SCAN_CANON,
    cn: Some(ChucNang::ScanCanon),
    vao: &[NutVao::Lenh("Quét")],
    nhan: NhanVao::KHONG,
    goi_y: "Chưa có máy quét",
    buoc: [
        BuocDau { icon: "may", ten: "Chọn máy, tùy chỉnh, nơi lưu", goi_y: "Độ phân giải, 2 mặt, màu, ổ cứng hay máy chủ." },
        BuocDau { icon: "quet", ten: "Đặt giấy, bấm Quét", goi_y: "Máy nạp từng tờ, trang hiện dần khi quét." },
        BuocDau { icon: "duyet", ten: "Duyệt trang trắng, Lưu PDF", goi_y: "Trang trắng chỉ bị bỏ khi bạn xác nhận." },
    ],
    dang_phat_trien: false,
    cung_dang_phat_trien: &[],
};

/// (bề ngang khối nội dung, có cột "Cách làm" không): khối rộng ≤ 1040, trừ lề 2 bên; hẹp hơn 900 thì ẩn cột.
pub(crate) fn bo_cuc(rong_vung: f32) -> (f32, bool) {
    let rong = (rong_vung - 40.0).clamp(0.0, RONG_TOI_DA);
    (rong, rong >= 900.0)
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

fn font(co: f32, dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(co, egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

fn id_loi_dan() -> egui::Id {
    egui::Id::NULL.with("man_dau_loi_dan")
}

fn mo_mau(c: Color32, mo: bool) -> Color32 {
    if mo { c.gamma_multiply(0.5) } else { c }
}

/// Phần riêng của một chức năng: thay hàng "Đầu vào:" bằng widget của nó, chèn một khối trước "Gần đây" và đổi
/// tiêu đề "Gần đây". Chức năng tự vẽ trong vùng được giao, bằng painter hoặc `ui.interact`.
pub trait PhanRieng {
    /// Chiều cao vùng thay hàng "Đầu vào:" (lấy theo bề ngang của cột trái khi vẽ).
    fn cao_dau_vao(&self) -> f32;
    fn ve_dau_vao(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau>;
    /// Chiều cao khối chèn trước "Gần đây" (0 = không có).
    fn cao_khoi(&self) -> f32;
    fn ve_khoi(&mut self, ui: &mut egui::Ui, vung: Rect);
    /// (tiêu đề, gợi ý sau số mục) của khối lịch sử.
    fn tieu_de_gan_day(&self) -> (&'static str, &'static str);
    /// Nhãn nhỏ cạnh tên chức năng (vd "THỬ NGHIỆM").
    fn nhan_phu(&self) -> Option<&'static str>;
    /// Chiều cao khối đặt trên cùng cột phải, trên "Cách làm" (0 = không có; mặc định không có). Khung hẹp không có cột
    /// phải thì khối nằm ngay dưới vùng đầu vào.
    fn cao_dau_cot_phai(&self) -> f32 {
        0.0
    }
    /// Vẽ khối đó trong `vung` (rộng bằng cột phải).
    fn ve_dau_cot_phai(&mut self, _ui: &mut egui::Ui, _vung: Rect) -> Option<BamManDau> {
        None
    }
}

/// Khối của chức năng chèn giữa hàng "Đầu vào:" và "Gần đây" (ví dụ ô ghi chú vàng): `cao` điểm, tự vẽ trong `Rect` cấp.
pub struct KhoiPhu<'a> {
    pub cao: f32,
    pub ve: &'a mut dyn FnMut(&mut egui::Ui, Rect),
}

/// Khoảng cách trên / dưới khối phụ.
const KHE_KHOI_PHU: f32 = 12.0;

/// Vẽ cả vùng dưới thanh menu: thanh đáy + nội dung. Trả về việc bấm nút mở hoặc đường dẫn vừa dán.
pub fn ve(ui: &mut egui::Ui, md: &ManDau) -> Option<BamManDau> {
    ve_voi(ui, md, None, None)
}

/// Như `ve`, kèm phần riêng của chức năng (xem `PhanRieng`) và/hoặc một khối phụ dưới hàng "Đầu vào:".
pub fn ve_voi(ui: &mut egui::Ui, md: &ManDau, rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>) -> Option<BamManDau> {
    let dan = xu_ly_dan(ui.ctx(), md);
    chan_trang::ve(ui, false);
    let mut kq = None;
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| kq = ve_noi_dung(ui, md, rieng, khoi));
    dan.or(kq)
}

/// Ctrl+V (Cmd+V trên macOS) ở màn đầu: đường dẫn trong clipboard hợp lệ → mở; sai → ghi lại để báo ở dòng nhắc. Không nhận khi
/// đang gõ vào ô chữ khác (hộp Cấu hình…). egui-winit phát `Event::Paste` cả khi không ô nào có focus.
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

/// Nhãn một dòng căn trái trong `r` (có accesskit Label).
fn nhan_trai(ui: &mut egui::Ui, r: Rect, chu: impl Into<egui::WidgetText>) -> egui::Response {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| ui.add(egui::Label::new(chu))).inner
}

fn ve_noi_dung(ui: &mut egui::Ui, md: &ManDau, mut rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let (rong, co_cot) = bo_cuc(vung.width());
    let x0 = vung.center().x - rong / 2.0;
    let dai_duoi = vung.top() + CAO_DAI;
    ve_dai(ui, md, vung, x0, rong, rieng.as_deref().and_then(|r| r.nhan_phu()));
    let rong_trai = if co_cot { rong - RONG_COT_PHAI - KHE_COT } else { rong };
    let y_vao = dai_duoi + 18.0;
    let mut dy_cot = 0.0;
    let (kq, mut y_gd) = if let Some(r) = rieng.as_deref_mut() {
        let vung_vao = Rect::from_min_size(egui::pos2(x0, y_vao), egui::vec2(rong_trai, r.cao_dau_vao()));
        let kq = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_vao), |ui| r.ve_dau_vao(ui, vung_vao)).inner;
        let mut y = vung_vao.bottom();
        let cao_dau = r.cao_dau_cot_phai();
        let mut kq = kq;
        if cao_dau > 0.0 {
            if co_cot {
                let vung_dau = Rect::from_min_size(egui::pos2(x0 + rong_trai + KHE_COT + 18.0, y_vao), egui::vec2(RONG_COT_PHAI - 18.0, cao_dau));
                let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
                kq = kq.or(k);
                dy_cot = cao_dau + KHE_DAU_COT;
            } else {
                let vung_dau = Rect::from_min_size(egui::pos2(x0, y + 12.0), egui::vec2(RONG_COT_PHAI - 18.0, cao_dau));
                let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
                kq = kq.or(k);
                y = vung_dau.bottom();
            }
        }
        if r.cao_khoi() > 0.0 {
            let vung_khoi = Rect::from_min_size(egui::pos2(x0, y + 16.0), egui::vec2(rong_trai, r.cao_khoi()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(vung_khoi), |ui| r.ve_khoi(ui, vung_khoi));
            y = vung_khoi.bottom();
        }
        (kq, y + 22.0)
    } else {
        let kq = ve_hang_vao(ui, md, x0, rong_trai, y_vao);
        // Dòng nhắc dán (chỉ chức năng mở được)
        let y_nhac = y_vao + CAO_O + 6.0;
        if !md.dang_phat_trien && md.nhan.co_nhan() {
            ve_nhac_dan(ui, md, egui::pos2(x0, y_nhac), rong_trai);
        }
        (kq, y_nhac + 16.0 + 14.0)
    };
    if let Some(k) = khoi {
        let r = Rect::from_min_size(egui::pos2(x0, y_gd - 14.0 + KHE_KHOI_PHU), egui::vec2(rong_trai, k.cao));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| (k.ve)(ui, r));
        y_gd += KHE_KHOI_PHU + k.cao;
    }
    let vung_gd = Rect::from_min_max(egui::pos2(x0, y_gd), egui::pos2(x0 + rong_trai, (vung.bottom() - 10.0).max(y_gd + 60.0)));
    if let Some(cn) = md.cn {
        let tieu = rieng.as_deref().map(|r| r.tieu_de_gan_day());
        ui.scope_builder(egui::UiBuilder::new().max_rect(vung_gd), |ui| lich_su_mo::ve(ui, cn, md.ten, tieu));
    } else {
        ve_ghi_chu_dang_phat_trien(ui, md, vung_gd);
    }
    if co_cot {
        ve_cach_lam(ui, md, egui::pos2(x0 + rong_trai + KHE_COT, y_vao), dy_cot, vung.bottom());
    }
    ve_lop_phu(ui, md, Rect::from_min_max(egui::pos2(vung.left() + 16.0, dai_duoi + 12.0), vung.right_bottom() - egui::vec2(16.0, 10.0)));
    kq
}

/// Dải đầu: nền xanh nhạt + lưới chấm, ô icon màu nhấn, tên, mô tả (≤ 2 dòng), link "Hướng dẫn".
fn ve_dai(ui: &mut egui::Ui, md: &ManDau, vung: Rect, x0: f32, rong: f32, nhan_phu: Option<&str>) {
    let dai = Rect::from_min_size(vung.min, egui::vec2(vung.width(), CAO_DAI));
    let p = ui.painter_at(dai);
    p.rect_filled(dai, 0.0, MD_NEN_DAI);
    let mut y = dai.top() + 7.0;
    while y < dai.bottom() {
        let mut x = dai.left() + 7.0;
        while x < dai.right() {
            p.circle_filled(egui::pos2(x, y), 0.9, MD_CHAM_DAI);
            x += 14.0;
        }
        y += 14.0;
    }
    p.hline(dai.x_range(), dai.bottom() - 0.5, Stroke::new(1.0, VIEN_DAI));
    // Ô icon 40×40 (cùng tỉ lệ ô Trang chủ)
    let o = Rect::from_min_size(egui::pos2(x0, dai.top() + 14.0), egui::vec2(40.0, 40.0));
    let (nen, vien, net) = if md.dang_phat_trien { (Color32::WHITE, MD_VIEN, MD_CHU_PHU) } else { (md.mau.nen_16(), md.mau.vien_28(), md.mau.dam) };
    p.rect(o, 8.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(22.0, 22.0)), md.icon, Some(net), 1.4);
    // Tên (painter: không thêm nhãn trùng với menu) + nhãn đang phát triển
    let x_chu = o.right() + 12.0;
    let ten = p.layout_no_wrap(md.ten.into(), font(17.0, true), MD_CHU);
    let cao_ten = ten.size().y;
    let rong_ten = ten.size().x;
    let y_ten = o.top() - 2.0;
    p.galley(egui::pos2(x_chu, y_ten), ten, MD_CHU);
    if md.dang_phat_trien {
        let nhan = RichText::new("ĐANG PHÁT TRIỂN").size(10.0).color(NHAN_DEV_CHU).dam();
        let rong_nhan = ui.painter().layout_no_wrap("ĐANG PHÁT TRIỂN".into(), font(10.0, true), NHAN_DEV_CHU).size().x + 16.0;
        let r = Rect::from_min_size(egui::pos2(x_chu + rong_ten + 12.0, y_ten + cao_ten / 2.0 - 9.0), egui::vec2(rong_nhan, 18.0));
        p.rect_filled(r, 9.0, NHAN_DEV_NEN);
        nhan_trai(ui, r.shrink2(egui::vec2(8.0, 0.0)), nhan);
    }
    if let Some(chu) = nhan_phu {
        let chu_nhan = RichText::new(chu).size(10.0).color(Color32::from_rgb(0x43, 0x38, 0xca)).dam();
        let rong_nhan = ui.painter().layout_no_wrap(chu.into(), font(10.0, true), MD_CHU).size().x + 16.0;
        let r = Rect::from_min_size(egui::pos2(x_chu + rong_ten + 12.0, y_ten + cao_ten / 2.0 - 9.0), egui::vec2(rong_nhan, 18.0));
        p.rect(r, 9.0, Color32::from_rgb(0xe0, 0xe7, 0xff), Stroke::new(1.0, Color32::from_rgb(0xc7, 0xd2, 0xfe)), StrokeKind::Inside);
        nhan_trai(ui, r.shrink2(egui::vec2(8.0, 0.0)), chu_nhan);
    }
    // Mô tả ≤ 2 dòng, chừa chỗ cho link Hướng dẫn
    let rong_mo_ta = (rong - 40.0 - 12.0 - 130.0).max(120.0);
    let mut job = egui::text::LayoutJob::single_section(md.mo_ta.into(), egui::TextFormat { font_id: font(12.0, false), color: Color32::from_rgb(0x5b, 0x62, 0x6b), ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: rong_mo_ta, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
    let r_mo_ta = Rect::from_min_size(egui::pos2(x_chu, y_ten + cao_ten + 1.0), egui::vec2(rong_mo_ta, 32.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r_mo_ta), |ui| ui.add(egui::Label::new(job)));
    ve_link_huong_dan(ui, egui::pos2(x0 + rong, o.center().y));
}

/// Link "Hướng dẫn" (icon + chữ) căn mép phải tại `phai` (giữa dọc).
fn ve_link_huong_dan(ui: &mut egui::Ui, phai: egui::Pos2) {
    let g = ui.painter().layout_no_wrap("Hướng dẫn".into(), font(13.0, false), MD_LINK);
    let rong = 15.0 + 6.0 + g.size().x;
    let r = Rect::from_min_size(egui::pos2(phai.x - rong, phai.y - 11.0), egui::vec2(rong, 22.0));
    let ph = ui.interact(r, ui.scope_id().with("md_huong_dan"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Hướng dẫn"));
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 7.5, r.center().y), egui::vec2(15.0, 15.0)), "menu_tro_giup", Some(MD_LINK), 1.5);
    let p = ui.painter();
    let x_chu = r.left() + 21.0;
    p.galley(egui::pos2(x_chu, r.center().y - g.size().y / 2.0), g.clone(), MD_LINK);
    if ph.hovered() {
        p.hline(egui::Rangef::new(x_chu, x_chu + g.size().x), r.center().y + g.size().y / 2.0, Stroke::new(1.0, MD_LINK));
    }
    if ph.has_focus() {
        p.rect_stroke(r.expand(2.0), 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        chan_trang::dat_viec(ui.ctx(), ViecChung::HuongDan);
    }
}

#[derive(Clone, Copy)]
enum IconNut {
    ThuMuc,
    Pdf,
    BangTinh(Color32),
    May,
    Quet,
}

struct NutHang {
    nhan: &'static str,
    icon: IconNut,
    caret: bool,
    bam: Option<BamManDau>,
}

fn nut_cua(v: NutVao, mau: MauNhan) -> NutHang {
    match v {
        NutVao::ThuMuc(t) => NutHang { nhan: t, icon: IconNut::ThuMuc, caret: false, bam: Some(BamManDau::MoThuMuc) },
        NutVao::FilePdf => NutHang { nhan: "Mở file PDF", icon: IconNut::Pdf, caret: false, bam: Some(BamManDau::MoFile) },
        NutVao::FileBienMuc => NutHang { nhan: "Mở file biên mục", icon: IconNut::BangTinh(mau.dam), caret: false, bam: Some(BamManDau::MoFile) },
        NutVao::NguonKhac => NutHang { nhan: "Nguồn khác", icon: IconNut::May, caret: true, bam: None },
        NutVao::Lenh(t) => NutHang { nhan: t, icon: IconNut::Quet, caret: false, bam: Some(BamManDau::Lenh(t)) },
    }
}

/// Hàng "Đầu vào:": ô giả (bấm = nút thứ nhất) + các nút mở căn mép phải của cột trái.
fn ve_hang_vao(ui: &mut egui::Ui, md: &ManDau, x0: f32, rong: f32, y: f32) -> Option<BamManDau> {
    let bat = !md.dang_phat_trien;
    nhan_trai(ui, Rect::from_min_size(egui::pos2(x0, y), egui::vec2(58.0, CAO_O)), RichText::new("Đầu vào:").size(12.5).color(Color32::from_gray(0x33)));
    let nut: Vec<NutHang> = md.vao.iter().map(|v| nut_cua(*v, md.mau)).collect();
    let rong_nut: Vec<f32> = nut.iter().map(|n| 14.0 + 15.0 + 6.0 + ui.painter().layout_no_wrap(n.nhan.into(), font(12.5, false), MD_CHU).size().x + if n.caret { 6.0 + 8.0 } else { 0.0 } + 14.0).collect();
    let tong: f32 = rong_nut.iter().sum::<f32>() + 8.0 * rong_nut.len() as f32;
    let o_gia = Rect::from_min_max(egui::pos2(x0 + 66.0, y), egui::pos2((x0 + rong - tong).max(x0 + 120.0), y + CAO_O));
    let mut kq = None;
    let chu_goi_y = if bat { md.goi_y } else { "Chưa mở được — chức năng đang phát triển" };
    let ph = ui.interact(o_gia, ui.scope_id().with("md_o_gia"), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu_goi_y));
    let p = ui.painter().clone();
    p.rect(o_gia, 3.0, Color32::WHITE, Stroke::new(1.0, if ph.hovered() && bat { Color32::from_rgb(0x9a, 0xa0, 0xa6) } else { VIEN_O }), StrokeKind::Inside);
    icon_svg::ve(ui, Rect::from_center_size(egui::pos2(o_gia.left() + 19.0, o_gia.center().y), egui::vec2(16.0, 16.0)), "thu_muc", Some(mo_mau(VANG_THU_MUC, !bat)));
    let g = crate::app::trang_chu::cat(&p, chu_goi_y, font(12.5, false), Color32::from_rgb(0x8a, 0x8f, 0x96), (o_gia.width() - 44.0).max(20.0), false);
    p.galley(egui::pos2(o_gia.left() + 36.0, o_gia.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    if ph.has_focus() {
        p.rect_stroke(o_gia, 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    if bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        kq = nut.first().and_then(|n| n.bam.clone());
    }
    let mut x = o_gia.right() + 8.0;
    for (i, (n, w)) in nut.iter().zip(&rong_nut).enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, y + (CAO_O - CAO_NUT) / 2.0), egui::vec2(*w, CAO_NUT));
        x += w + 8.0;
        let ph = ui.interact(r, ui.scope_id().with(("md_nut", i)), if bat { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, n.nhan));
        ve_nut(ui, r, n, bat, ph.hovered());
        if ph.has_focus() {
            p.rect_stroke(r, 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        let ph = ph.on_hover_cursor(egui::CursorIcon::PointingHand);
        if n.caret {
            egui::Popup::menu(&ph).show(|ui| {
                for ten in ["Google Drive", "Google Cloud Storage", "Kho S3"] {
                    ui.add_enabled(false, egui::Button::selectable(false, ten)).on_disabled_hover_text("Có ở bản sau");
                }
            });
        } else if ph.clicked() {
            kq = n.bam.clone();
        }
    }
    kq
}

fn ve_nut(ui: &egui::Ui, r: Rect, n: &NutHang, bat: bool, re: bool) {
    let p = ui.painter();
    p.rect(r, 3.0, if re && bat { NEN_NUT_RE } else { NEN_NUT }, Stroke::new(1.0, VIEN_NUT), StrokeKind::Inside);
    let mo = !bat;
    let o_icon = Rect::from_center_size(egui::pos2(r.left() + 14.0 + 7.5, r.center().y), egui::vec2(15.0, 15.0));
    match n.icon {
        IconNut::ThuMuc => icon_svg::ve_net(ui, o_icon, "thu_muc", Some(mo_mau(VANG_THU_MUC, mo)), 1.5),
        IconNut::Pdf => lich_su_mo::ve_to_giay(p, o_icon, "PDF", Color32::from_rgb(0xC0, 0x39, 0x2B), |c| mo_mau(c, mo)),
        IconNut::BangTinh(c) => icon_svg::ve_net(ui, o_icon, "bang_tinh", Some(mo_mau(c, mo)), 1.5),
        IconNut::May => icon_svg::ve_net(ui, o_icon, "may", Some(mo_mau(Color32::from_rgb(0x4b, 0x55, 0x63), mo)), 1.5),
        IconNut::Quet => icon_svg::ve_net(ui, o_icon, "quet", Some(mo_mau(Color32::from_rgb(0x4b, 0x55, 0x63), mo)), 1.5),
    }
    let g = p.layout_no_wrap(n.nhan.into(), font(12.5, false), mo_mau(MD_CHU, mo));
    let x_chu = r.left() + 14.0 + 15.0 + 6.0;
    p.galley(egui::pos2(x_chu, r.center().y - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
    if n.caret {
        icon_svg::ve(ui, Rect::from_center_size(egui::pos2(x_chu + g.size().x + 6.0 + 4.0, r.center().y), egui::vec2(8.0, 8.0)), "caret", Some(mo_mau(Color32::from_rgb(0x4b, 0x55, 0x63), mo)));
    }
}

/// "Ctrl+V để dán đường dẫn" (macOS: Cmd+V; font app không có ký hiệu ⌘), hoặc câu báo dán sai (chữ cam, 4 giây).
fn ve_nhac_dan(ui: &mut egui::Ui, md: &ManDau, goc: egui::Pos2, rong: f32) {
    let loi = ui.ctx().data(|d| d.get_temp::<(String, f64)>(id_loi_dan()));
    let bay_gio = ui.input(|i| i.time);
    let chu = match loi {
        Some((chu, luc)) if bay_gio - luc < THOI_GIAN_BAO_LOI => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(THOI_GIAN_BAO_LOI - (bay_gio - luc) + 0.05));
            RichText::new(format!("Không phải {} có trên máy: {chu}", md.nhan.ten_loai())).size(11.5).color(CAM_LOI)
        }
        _ => {
            let phim = if cfg!(target_os = "macos") { "Cmd+V" } else { "Ctrl+V" };
            RichText::new(format!("{phim} để dán đường dẫn")).size(11.5).color(MD_CHU_PHU)
        }
    };
    nhan_trai(ui, Rect::from_min_size(egui::pos2(goc.x + 66.0, goc.y), egui::vec2((rong - 66.0).max(60.0), 16.0)), chu);
}

/// Màn đang phát triển: ô ghi chú thay cho "Gần đây", kèm link sang các chức năng đang phát triển còn lại và Bóc tách.
fn ve_ghi_chu_dang_phat_trien(ui: &mut egui::Ui, md: &ManDau, vung: Rect) {
    let r = Rect::from_min_size(vung.min, egui::vec2(vung.width(), 92.0));
    let p = ui.painter().clone();
    p.rect(r, 6.0, NEN_GHI_CHU, Stroke::new(1.0, VIEN_GHI_CHU), StrokeKind::Inside);
    icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.left() + 28.0, r.top() + 30.0), egui::vec2(20.0, 20.0)), "dong_ho", Some(Color32::from_rgb(0xb4, 0x53, 0x09)));
    let trong = Rect::from_min_max(egui::pos2(r.left() + 48.0, r.top() + 12.0), egui::pos2(r.right() - 14.0, r.bottom() - 8.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(trong), |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new("Chức năng đang phát triển. Các bước là cách làm khi ra mắt; hiện chưa mở được thư mục.").size(12.5).color(MD_CHU));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let phu = |t: &str| RichText::new(t.to_string()).size(12.0).color(MD_CHU_PHU);
            if !md.cung_dang_phat_trien.is_empty() {
                ui.label(phu("Cũng đang phát triển: "));
                for (i, (ten, cn)) in md.cung_dang_phat_trien.iter().enumerate() {
                    if i > 0 {
                        ui.label(phu(", "));
                    }
                    if ui.add(egui::Link::new(RichText::new(*ten).size(12.0).color(MD_LINK))).clicked() {
                        chan_trang::dat_viec(ui.ctx(), ViecChung::MoChucNang(*cn));
                    }
                }
                ui.label(phu(". "));
            }
            ui.label(phu("Thông tin văn bản lấy trước được ở "));
            if ui.add(egui::Link::new(RichText::new("Bóc tách dữ liệu").size(12.0).color(MD_LINK))).clicked() {
                chan_trang::dat_viec(ui.ctx(), ViecChung::MoChucNang(ChonChucNang::BocTach));
            }
            ui.label(phu("."));
        });
    });
}

/// Cột phải "Cách làm": 3 bước dọc, số tròn nối nhau bằng vạch; mờ 50 % ở màn đang phát triển.
fn ve_cach_lam(ui: &mut egui::Ui, md: &ManDau, goc_cot: egui::Pos2, dy: f32, day: f32) {
    let mo = md.dang_phat_trien;
    let p = ui.painter().clone();
    let cao_cot = dy + 34.0 + 3.0 * BUOC_CAO;
    p.vline(goc_cot.x - 0.5, egui::Rangef::new(goc_cot.y, (goc_cot.y + cao_cot).min(day - 6.0)), Stroke::new(1.0, Color32::from_rgb(0xec, 0xee, 0xf1)));
    if dy > 0.0 {
        let y_ke = goc_cot.y + dy - KHE_DAU_COT / 2.0;
        p.hline(egui::Rangef::new(goc_cot.x + 18.0, goc_cot.x + RONG_COT_PHAI), y_ke, Stroke::new(1.0, Color32::from_rgb(0xec, 0xee, 0xf1)));
    }
    let goc = egui::pos2(goc_cot.x, goc_cot.y + dy);
    let x = goc.x + 18.0;
    nhan_trai(ui, Rect::from_min_size(egui::pos2(x, goc.y), egui::vec2(RONG_COT_PHAI - 18.0, 20.0)), RichText::new("Cách làm").size(12.5).color(mo_mau(MD_CHU_PHU, mo)).dam());
    for (i, b) in md.buoc.iter().enumerate() {
        let y = goc.y + 34.0 + i as f32 * BUOC_CAO;
        let tam = egui::pos2(x + 10.0, y + 10.0);
        if i + 1 < md.buoc.len() {
            p.vline(tam.x, egui::Rangef::new(tam.y + 12.0, tam.y + BUOC_CAO - 12.0), Stroke::new(1.0, mo_mau(MD_VIEN, mo)));
        }
        p.circle(tam, 10.0, Color32::WHITE, Stroke::new(1.0, mo_mau(Color32::from_rgb(0xc4, 0xc8, 0xce), mo)));
        let so = p.layout_no_wrap((i + 1).to_string(), font(11.0, false), mo_mau(MD_CHU_PHU, mo));
        p.galley(tam - so.size() / 2.0, so, Color32::PLACEHOLDER);
        let x_ten = x + 28.0;
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x_ten + 7.0, tam.y), egui::vec2(14.0, 14.0)), b.icon, Some(mo_mau(Color32::from_rgb(0x4b, 0x55, 0x63), mo)), 1.5);
        nhan_trai(ui, Rect::from_min_size(egui::pos2(x_ten + 20.0, y), egui::vec2(RONG_COT_PHAI - 70.0, 20.0)), RichText::new(b.ten).size(12.5).color(mo_mau(MD_CHU, mo)).dam());
        let rong_goi = RONG_COT_PHAI - 50.0;
        let mut job = egui::text::LayoutJob::single_section(b.goi_y.into(), egui::TextFormat { font_id: font(12.0, false), color: mo_mau(MD_CHU_PHU, mo), ..Default::default() });
        job.wrap = egui::text::TextWrapping { max_width: rong_goi, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x_ten, y + 22.0), egui::vec2(rong_goi, 34.0))), |ui| ui.add(egui::Label::new(job)));
    }
}

/// Lớp phủ khi kéo file vào cửa sổ (chỉ chức năng nhận đầu vào): viền đứt xanh + chữ theo loại. Việc mở khi thả do
/// chức năng làm; lớp phủ chỉ để báo.
fn ve_lop_phu(ui: &egui::Ui, md: &ManDau, vung: Rect) {
    if md.dang_phat_trien || !md.nhan.co_nhan() || ui.ctx().input(|i| i.raw.hovered_files.is_empty()) {
        return;
    }
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::NULL.with("man_dau_keo_tha")));
    p.rect_filled(vung, 8.0, Color32::from_rgba_unmultiplied(0x25, 0x63, 0xeb, 0x10));
    lich_su_mo::khung_net_dut(&p, vung.shrink(2.0), Stroke::new(2.0, MD_XANH));
    p.text(vung.center(), egui::Align2::CENTER_CENTER, md.nhan.chu_keo_tha(), font(18.0, true), MD_XANH);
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
        assert_eq!(bo_cuc(1600.0), (1040.0, true));
        assert_eq!(bo_cuc(940.0), (900.0, true));
        assert!(!bo_cuc(939.0).1, "khối hẹp hơn 900 thì ẩn cột");
        assert_eq!(bo_cuc(800.0), (760.0, false));
        assert_eq!(bo_cuc(10.0).0, 0.0, "vùng rất hẹp không âm");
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
        t.h.get_by_label("Đầu vào:");
        t.h.get_by_label("Cách làm");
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
        t.h.get_by_role_and_label(Role::Button, "Chọn hoặc kéo thả thư mục, file PDF vào đây…").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoThuMuc));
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
        t.h.get_by_role_and_label(Role::Button, "Nguồn khác").click();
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
        t.h.get_by_label_contains("để dán đường dẫn");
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
        t.h.get_by_label("Đầu vào:");
        t.h.get_by_label("Cách làm");
        assert!(t.h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
        assert!(t.h.query_by_label_contains("để dán đường dẫn").is_none());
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
        t.h.get_by_label("ĐANG PHÁT TRIỂN");
        t.h.get_by_label("Chưa mở được — chức năng đang phát triển");
        assert!(t.h.query_by_label_contains("để dán đường dẫn").is_none(), "không nhận dán");
        assert!(t.h.query_by_label_contains("Cũng đang phát triển").is_none(), "không còn chức năng đang phát triển nào khác");
        assert!(t.h.query_by_role_and_label(Role::Link, "Đóng gói SIP").is_none(), "Đóng gói SIP đã có màn thật");
        assert!(t.h.query_by_role_and_label(Role::Link, "Ký số").is_none(), "Ký số đã có màn thật, không còn trong danh sách đang phát triển");
        assert!(!AIP.dang_phat_trien && AIP.cn == Some(ChucNang::DongGoi) && AIP.mau == NHAN_DONG_GOI && AIP.nhan.thu_muc);
        t.h.get_by_role_and_label(Role::Link, "Bóc tách dữ liệu").click();
        t.h.run();
        assert_eq!(chan_trang::lay_viec(&t.h.ctx), Some(ViecChung::MoChucNang(ChonChucNang::BocTach)));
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
        t.h.get_by_label("Đầu vào:");
        t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
        t.h.get_by_role_and_label(Role::Button, "Mở file PDF").click();
        t.h.run();
        assert_eq!(t.bam.borrow_mut().take(), Some(BamManDau::MoFile));
        t.h.get_by_role_and_label(Role::Label, "Chọn chứng thư");
        t.h.get_by_role_and_label(Role::Link, "Trang chủ");
        assert!(t.h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
        assert!(!KY_SO.dang_phat_trien && KY_SO.cn == Some(ChucNang::KySo) && KY_SO.mau == NHAN_KY_SO);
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
        h.get_by_label("Đầu vào:");
        assert!(h.query_by_label("Cách làm").is_none());
    }
}
