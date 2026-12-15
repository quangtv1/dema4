//! Profile bóc tách: gói sẵn Đầu vào (nguồn) → Mô hình đọc (nhiều mô hình, có trọng số) → Đầu ra (Excel + Google Sheet).
//! Kho chung (`CauHinhBocTach::ds_mo_hinh`, `ds_sheet`, kho lưu trữ) chỉ giữ thông tin KẾT NỐI; giới hạn gọi (yêu cầu/phút,
//! chờ, song song, token, ảnh) nằm ở từng mô hình TRONG profile, chép từ mẫu Nâng cao lúc thêm.
//! Khoá API / bí mật không nằm ở đây: lưu mã hoá trong `khoa_cache` theo mã mô hình (`mh:<mã>`) và mã Sheet (`sh:<mã>`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::mo_hinh::NhaCungCap;
use crate::chung::cau_hinh::{CachGhiSheet, CANH_KHOANG, CHO_KHOANG, DPI_KHOANG, JPEG_KHOANG, SONG_SONG_KHOANG, TOKEN_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;

/// Loại mô hình trong Kho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoaiMoHinh {
    NoiBo,
    /// Gemini: gọi trực tiếp hoặc theo lô (lô bật ở profile). Cấu hình cũ còn loại "Gemini theo lô" riêng — đọc vào thành
    /// Gemini (xác thực JSON + profile bật lô, xem `CauHinhBocTach::chuyen_gemini_lo`).
    #[serde(alias = "gemini_lo")]
    Gemini,
    Claude,
    Gpt,
    OpenRouter,
}

impl LoaiMoHinh {
    pub fn ncc(self) -> NhaCungCap {
        match self {
            LoaiMoHinh::NoiBo => NhaCungCap::NoiBo,
            LoaiMoHinh::Gemini => NhaCungCap::Gemini,
            LoaiMoHinh::Claude => NhaCungCap::Claude,
            LoaiMoHinh::Gpt => NhaCungCap::ChatGpt,
            LoaiMoHinh::OpenRouter => NhaCungCap::OpenRouter,
        }
    }

    pub fn tu_ncc(n: NhaCungCap) -> Self {
        match n {
            NhaCungCap::NoiBo => LoaiMoHinh::NoiBo,
            NhaCungCap::Gemini => LoaiMoHinh::Gemini,
            NhaCungCap::Claude => LoaiMoHinh::Claude,
            NhaCungCap::ChatGpt => LoaiMoHinh::Gpt,
            NhaCungCap::OpenRouter => LoaiMoHinh::OpenRouter,
        }
    }
}

/// Mã cố định của mô hình "Gemini theo lô" chuyển từ cấu hình cũ (mô hình thường chuyển sang giữ mã = `NhaCungCap::ma`).
pub const MA_LO_CU: &str = "gemini_lo";
/// Mã cố định của Google Sheet chuyển từ cấu hình cũ.
pub const MA_SHEET_CU: &str = "sheet";
/// Mã cố định của profile chuyển từ cấu hình cũ / tạo sẵn ở máy cài mới.
pub const MA_PROFILE_MAC_DINH: &str = "mac_dinh";

/// Một mô hình đọc trong Kho: chỉ thông tin kết nối, dùng chung mọi profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoHinhKho {
    pub ma: String,
    pub ten: String,
    pub loai: LoaiMoHinh,
    /// Trống = địa chỉ mặc định của dịch vụ (Nội bộ bắt buộc nhập).
    #[serde(default)]
    pub dia_chi: String,
    #[serde(default)]
    pub model: String,
    /// Gemini: Vertex AI express mode thay vì AI Studio.
    #[serde(default)]
    pub vertex: bool,
    /// Gemini xác thực JSON: vùng Vertex; trống = global.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lo_vung: String,
    /// Gemini xác thực JSON: đường dẫn file khoá service account (nội dung không chép vào cấu hình). Gọi theo lô bắt buộc
    /// có (khoá API không tạo được lệnh batch).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lo_file_khoa: String,
    /// Gemini: xác thực bằng file khoá service account (Vertex theo project) thay khoá API.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub xac_thuc_json: bool,
    /// Kiểu dữ liệu gửi mô hình: `Some(true)` = chỉ ảnh (1 trang mỗi file), `Some(false)` = PDF; `None` = theo loại
    /// (Nội bộ → ảnh, dịch vụ đám mây → PDF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gui_anh: Option<bool>,
    /// Đối chiếu OCR (Document AI) sau khi đọc mỗi file — chỉ dùng được với Gemini xác thực service account.
    #[serde(default, skip_serializing_if = "DoiChieuOcr::la_mac_dinh")]
    pub ocr: DoiChieuOcr,
    /// Gemini: tắt suy nghĩ trước khi trả lời (token suy nghĩ tính giá như token trả lời, ~90% phần ra khi bóc tách).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tat_suy_nghi: bool,
}

/// Tuỳ chọn "Đối chiếu OCR (Document AI)" của 1 mô hình Gemini service account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DoiChieuOcr {
    #[serde(default)]
    pub bat: bool,
    /// Bộ đọc OCR có sẵn trên project của khoá: `us/<mã>`, `<mã>` (vùng us) hoặc `projects/…/locations/…/processors/…`.
    #[serde(default)]
    pub bo_doc: String,
    /// Tắt "Lấy vùng giá trị để tô khi rà soát" (mặc định bật: Gemini đời 3 trở lên trả thêm khung từng trường).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tat_khung: bool,
}

/// Đời của model Gemini (`gemini-3.7-flash` → 3, `gemini-2.5-pro` → 2); không đọc được → `None`.
pub fn gemini_doi(model: &str) -> Option<u32> {
    let m = model.trim().to_lowercase();
    let sau = &m[m.find("gemini-")? + "gemini-".len()..];
    sau.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

impl DoiChieuOcr {
    fn la_mac_dinh(&self) -> bool {
        *self == Self::default()
    }
}

/// Một Google Sheet trong Kho. URL Web app + mã bí mật của Apps Script ở `khoa_cache` (`sh:<mã>`, `sh:<mã>:bi_mat`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetKho {
    pub ma: String,
    pub ten: String,
    #[serde(default)]
    pub link: String,
    pub cach: CachGhiSheet,
    /// Service account: đường dẫn file khoá JSON.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file_khoa: String,
    /// Tab ghi mặc định (profile không chọn tab riêng); trống = tên thư mục nguồn / tên profile.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tab: String,
    /// Các tab đọc được lần Kiểm tra gần nhất (để chọn tab không cần mạng).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ds_tab: Vec<String>,
}

impl SheetKho {
    /// Tab ghi: tab riêng của profile → tab mặc định của Sheet → `mac_dinh` (tên thư mục / profile).
    pub fn tab_ghi(&self, tab_profile: &str, mac_dinh: &str) -> String {
        [tab_profile.trim(), self.tab.trim()].into_iter().find(|t| !t.is_empty()).unwrap_or(mac_dinh).to_string()
    }
}

/// Giới hạn gọi + ảnh gửi đi của 1 mô hình trong 1 profile; thẻ Nâng cao dùng cùng kiểu làm mẫu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GioiHan {
    /// Yêu cầu / phút, gửi cách đều (0 = không giới hạn).
    pub yeu_cau_phut: u32,
    /// Chờ tối đa mỗi yêu cầu (giây).
    pub cho_s: u32,
    /// Số luồng gọi song song; `None` = tự tính theo yêu cầu / phút (Gemini gửi luôn).
    pub song_song: Option<u32>,
    pub max_tokens: u32,
    pub dpi: u32,
    pub canh_toi_da: u32,
    pub jpeg: u32,
}

/// Cạnh tối đa của ảnh gửi máy chủ nội bộ: mô hình nhỏ có ngữ cảnh ngắn, ảnh A3 300 DPI vượt ngữ cảnh.
pub const CANH_NOI_BO: u32 = 2048;

impl Default for GioiHan {
    /// Mẫu Nâng cao mặc định: ảnh A3 @ 300 DPI (cạnh dài 4961 px), JPEG 90.
    fn default() -> Self {
        Self { yeu_cau_phut: 60, cho_s: 60, song_song: Some(8), max_tokens: 8192, dpi: 300, canh_toi_da: 4961, jpeg: 90 }
    }
}

impl GioiHan {
    /// Chép mẫu Nâng cao vào 1 mô hình loại `loai`: Nội bộ kẹp ảnh + token cho vừa ngữ cảnh, không giới hạn nhịp;
    /// Gemini gửi luôn tự tính số luồng theo yêu cầu / phút.
    pub fn tu_mau(mau: &GioiHan, loai: LoaiMoHinh) -> Self {
        let mut g = *mau;
        match loai {
            LoaiMoHinh::NoiBo => {
                g.canh_toi_da = g.canh_toi_da.min(CANH_NOI_BO);
                g.max_tokens = g.max_tokens.min(NhaCungCap::NoiBo.max_tokens_mac_dinh());
                g.cho_s = g.cho_s.max(NhaCungCap::NoiBo.cho_mac_dinh_s() as u32);
                g.yeu_cau_phut = 0;
            }
            // Gemini (Vertex: quota chia sẻ, đo được 1.890 yêu cầu / phút không gặp 429): trần 2.000 yêu cầu / phút — gặp
            // 429 thì tự hạ — số luồng tự tính theo nhịp
            LoaiMoHinh::Gemini => {
                g.song_song = None;
                g.yeu_cau_phut = YEU_CAU_PHUT_GEMINI;
            }
            _ => {}
        }
        g
    }

    /// Đưa mọi giá trị về khoảng hợp lệ (đọc từ file có thể sai / bản khác ghi).
    pub fn kep(&mut self) {
        let k = |x: u32, (a, b): (u32, u32)| x.clamp(a, b);
        self.yeu_cau_phut = k(self.yeu_cau_phut, YEU_CAU_PHUT_KHOANG);
        self.cho_s = k(self.cho_s, CHO_KHOANG);
        self.song_song = self.song_song.map(|s| k(s, SONG_SONG_KHOANG));
        self.max_tokens = k(self.max_tokens, TOKEN_KHOANG);
        self.dpi = k(self.dpi, DPI_KHOANG);
        self.canh_toi_da = k(self.canh_toi_da, CANH_KHOANG);
        self.jpeg = k(self.jpeg, JPEG_KHOANG);
    }
}

/// Nơi lấy văn bản của 1 nguồn: thư mục trên máy này, hoặc thư mục gốc trong 1 kho đã đăng nhập (đồng bộ về bộ đệm).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "loai", rename_all = "snake_case")]
pub enum ViTriNguon {
    May { thu_muc: String },
    Kho(NguonKho),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NguonProfile {
    pub vi_tri: ViTriNguon,
    #[serde(default = "co")]
    pub bat: bool,
    /// Nâng cao của đầu vào (chỉ thư mục trên máy; nguồn kho luôn gửi thẳng cả file PDF qua URL).
    #[serde(default, skip_serializing_if = "NangCaoNguon::la_mac_dinh")]
    pub nang_cao: NangCaoNguon,
}

impl NguonProfile {
    pub fn moi(vi_tri: ViTriNguon) -> Self {
        Self { vi_tri, bat: true, nang_cao: NangCaoNguon::default() }
    }
}

/// Nâng cao của 1 đầu vào trên máy: gửi PDF hay ảnh, thông số ảnh, trang cần đọc.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NangCaoNguon {
    /// Gửi ảnh JPEG từng trang thay PDF (mặc định gửi PDF; mô hình không nhận PDF thì luôn gửi ảnh).
    pub gui_anh: bool,
    pub dpi: u32,
    pub canh_toi_da: u32,
    pub jpeg: u32,
    /// Trang cần đọc: chip như Cắt nâng cao của Tách văn bản (`đầu, cuối`, `1-3`, `5-cuối`); trống = cả file.
    pub trang: String,
}

impl Default for NangCaoNguon {
    fn default() -> Self {
        let g = GioiHan::default();
        Self { gui_anh: false, dpi: g.dpi, canh_toi_da: g.canh_toi_da, jpeg: g.jpeg, trang: String::new() }
    }
}

impl NangCaoNguon {
    pub fn la_mac_dinh(&self) -> bool {
        *self == Self::default()
    }

    pub fn anh(&self) -> super::anh::CauHinhAnh {
        super::anh::CauHinhAnh { dpi: self.dpi as f32, canh_toi_da: self.canh_toi_da, chat_luong: self.jpeg as u8, gui_pdf: !self.gui_anh, trang: self.trang.trim().to_string() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoHinhProfile {
    /// Mã mô hình trong Kho.
    pub ma: String,
    /// Số file mỗi vòng chia (≥ 1).
    #[serde(default = "mot")]
    pub trong_so: u32,
    #[serde(default = "co")]
    pub bat: bool,
    #[serde(default)]
    pub gioi_han: GioiHan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetProfile {
    /// Mã Sheet trong Kho (cách cũ: Sheet lưu ở Kho đám mây) — vẫn ghi được, giao diện chỉ còn cho bỏ.
    #[serde(default)]
    pub ma: String,
    /// Tab; trống = tên thư mục nguồn (1 nguồn) / tên profile (nhiều nguồn).
    #[serde(default)]
    pub tab: String,
    #[serde(default = "co")]
    pub bat: bool,
    /// Mỗi lần chạy app tạo Sheet mới trong thư mục Drive mặc định (tên theo `ten_moi`); Sheet cùng tên đã có thì
    /// ghi tiếp vào đó.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tao_moi: bool,
    /// Tên Sheet tạo mới; trống = `{profile}_{ngaygio}`. Ghép được {profile}, {nguon}, {ngay}, {ngaygio}.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ten_moi: String,
    /// Sheet chỉ định (link đã chia sẻ cho service account): luôn ghi vào Sheet này thay vì tạo mới.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
}

/// Mẫu tên Sheet tạo mới mặc định.
pub const MAU_TEN_SHEET: &str = "{profile}_{ngaygio}";

impl SheetProfile {
    /// Ghi vào Sheet có sẵn trong Kho (cách cũ).
    pub fn co_san(ma: String) -> Self {
        Self { ma, tab: String::new(), bat: true, tao_moi: false, ten_moi: String::new(), link: String::new() }
    }

    /// Mặc định: mỗi lần chạy tạo Sheet mới trong thư mục Drive mặc định.
    pub fn moi() -> Self {
        Self { tao_moi: true, ..Self::co_san(String::new()) }
    }

    /// Sheet theo cách cũ (tham chiếu Sheet trong Kho), không phải tạo mới / chỉ định.
    pub fn la_cu(&self) -> bool {
        !self.tao_moi && self.link.trim().is_empty() && !self.ma.trim().is_empty()
    }

    /// Tên Sheet tạo mới sau khi ghép mẫu theo thời điểm chạy `t`.
    pub fn ten_sheet_moi(&self, profile: &str, nguon: &str, t: chrono::NaiveDateTime) -> String {
        let mau = if self.ten_moi.trim().is_empty() { MAU_TEN_SHEET } else { self.ten_moi.trim() };
        let ten = mau
            .replace("{profile}", profile.trim())
            .replace("{nguon}", nguon.trim())
            .replace("{ngaygio}", &t.format("%Y%m%d_%H%M").to_string())
            .replace("{ngay}", &t.format("%Y%m%d").to_string())
            .trim_matches(|c: char| c == '_' || c.is_whitespace())
            .to_string();
        if ten.is_empty() { "Bóc tách".into() } else { ten }
    }
}

/// Sheet app đã ghi gần đây cho một profile (màn Bóc tách chọn lại để đọc lại file chưa OK).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetGanDay {
    pub profile: String,
    pub ten: String,
    pub link: String,
}

/// Ghi nhớ Sheet vừa ghi của profile (mới nhất lên đầu, mỗi profile tối đa 10). `true` khi danh sách đổi.
pub fn nho_sheet(ds: &mut Vec<SheetGanDay>, profile: &str, ten: &str, link: &str) -> bool {
    if ds.first().is_some_and(|s| s.profile == profile && s.link == link) {
        return false;
    }
    ds.retain(|s| !(s.profile == profile && s.link == link));
    ds.insert(0, SheetGanDay { profile: profile.into(), ten: ten.into(), link: link.into() });
    let mut dem = 0;
    ds.retain(|s| s.profile != profile || {
        dem += 1;
        dem <= 10
    });
    true
}

/// Thư mục Drive chứa các Google Sheet app tạo mới cho profile. Ghi bằng tài khoản Google đã đăng nhập (`email`) hoặc,
/// cấu hình cũ, khoá service account (thư mục phải trong Drive dùng chung).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThuMucDrive {
    /// Tài khoản Google đăng nhập qua trình duyệt; trống = dùng khoá service account.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub email: String,
    pub link: String,
    /// Tên thư mục đọc được lần Kiểm tra gần nhất.
    pub ten: String,
    /// Đường dẫn file khoá JSON service account.
    pub file_khoa: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileBocTach {
    pub ma: String,
    pub ten: String,
    /// Hiện ở dropdown màn Bóc tách.
    #[serde(default = "co")]
    pub dung: bool,
    #[serde(default)]
    pub nguon: Vec<NguonProfile>,
    #[serde(default)]
    pub mo_hinh: Vec<MoHinhProfile>,
    #[serde(default)]
    pub sheet: Vec<SheetProfile>,
    /// Thư mục ghi Excel; trống = cạnh thư mục nguồn (chỉ khi 1 nguồn trên máy).
    #[serde(default)]
    pub thu_muc_excel: String,
    /// Nơi đẩy kết quả lên kho thay mặc định `<tiền tố nguồn>/ket_qua/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noi_ket_qua: Option<NguonKho>,
    /// Ghi file Excel. Profile thường luôn bật; chế độ Mặc định cho tắt khi đã ghi Google Sheet.
    #[serde(default = "co")]
    pub excel: bool,
    /// Gửi theo lô (Vertex AI batch) với mô hình Gemini đang bật: rẻ khoảng 50%, trả kết quả sau. Chỉ nhận thư mục PDF trên
    /// bucket Google Cloud Storage; file lô ghi vào chính bucket đó.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lo: bool,
    /// Tên file Excel riêng của profile (mẫu, nhận `{nguon}` `{profile}` `{ngay}`); trống = mẫu chung ở Cấu hình.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ten_excel: String,
}

/// Mã của profile chế độ "Mặc định" ở màn Bóc tách (1 nguồn + 1 mô hình, chọn ngay trên màn) — không nằm trong danh sách profile.
pub const MA_NHANH: &str = "__mac_dinh_nhanh";

impl ProfileBocTach {
    /// Mẫu tên file Excel đang dùng: tên riêng của profile, trống → mẫu chung.
    pub fn mau_excel<'a>(&'a self, mau_chung: &'a str) -> &'a str {
        if self.ten_excel.trim().is_empty() { mau_chung } else { &self.ten_excel }
    }

    /// Profile chế độ Mặc định lúc chưa chọn gì.
    pub fn nhanh() -> Self {
        Self { ma: MA_NHANH.into(), ten: "Mặc định".into(), dung: true, nguon: Vec::new(), mo_hinh: Vec::new(), sheet: Vec::new(), thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: false, ten_excel: String::new() }
    }
}

fn co() -> bool {
    true
}

fn mot() -> u32 {
    1
}

impl ProfileBocTach {
    /// Profile bật gửi theo lô và có mô hình Gemini đang bật (lô dùng riêng, không trộn mô hình khác).
    pub fn la_lo(&self, kho: &[MoHinhKho]) -> bool {
        self.lo && self.mo_hinh.iter().filter(|m| m.bat).any(|m| tim(kho, &m.ma).is_some_and(|k| k.loai == LoaiMoHinh::Gemini))
    }

    pub fn so_nguon_bat(&self) -> usize {
        self.nguon.iter().filter(|n| n.bat).count()
    }
}

impl MoHinhKho {
    /// Kết nối gọi mô hình (địa chỉ trống / sai giao thức → mặc định của dịch vụ) với giới hạn `g` của profile.
    pub fn ket_noi(&self, g: &GioiHan, khoa: &str) -> super::mo_hinh::KetNoi {
        let n = self.loai.ncc();
        let dia_chi = if crate::chung::cau_hinh::dia_chi_hop_le(n, &self.dia_chi) { self.dia_chi.as_str() } else { "" };
        let mut k = super::mo_hinh::KetNoi::moi(n, dia_chi, if self.dung_json() { "" } else { khoa }, &self.model_dung());
        if n == NhaCungCap::Gemini && (self.vertex || self.dung_json()) {
            k = k.vertex();
        }
        if self.dung_json() {
            k.file_khoa = self.lo_file_khoa.trim().into();
            k.vung = self.lo_vung.trim().into();
        }
        if self.ly_do_khong_ocr().is_none() && self.ocr.bat && !self.ocr.bo_doc.trim().is_empty() {
            k.ocr = Some(super::ocr_document_ai::BoDocOcr::moi(&self.lo_file_khoa, &self.ocr.bo_doc));
        }
        k.xin_khung = self.ly_do_khong_khung().is_none() && !self.ocr.tat_khung;
        k.chi_anh = self.chi_anh();
        k.tat_suy_nghi = n == NhaCungCap::Gemini && self.tat_suy_nghi;
        k.cho_toi_da = std::time::Duration::from_secs(g.cho_s as u64);
        k.max_tokens = g.max_tokens;
        k.nhip = std::sync::Arc::new(super::mo_hinh::NhipGoi::moi(g.yeu_cau_phut));
        k
    }

    /// Mô hình chỉ nhận ảnh: mỗi file gửi ảnh 1 trang (mặc định với máy GPU nội bộ).
    pub fn chi_anh(&self) -> bool {
        self.gui_anh.unwrap_or(self.loai == LoaiMoHinh::NoiBo)
    }

    /// Lý do không lấy được vùng giá trị do mô hình ước lượng; `None` = lấy được (Gemini đời 3 trở lên: đời 2.x trả
    /// khung rất lệch nên không xin).
    pub fn ly_do_khong_khung(&self) -> Option<&'static str> {
        match self.loai {
            LoaiMoHinh::Gemini if gemini_doi(&self.model_dung()).is_some_and(|d| d >= 3) => None,
            LoaiMoHinh::Gemini => Some("Chỉ Gemini đời 3 trở lên ước lượng được vùng (đời 2.x khung rất lệch)"),
            _ => Some("Chỉ dùng với Gemini đời 3 trở lên"),
        }
    }

    /// Lý do không bật được đối chiếu OCR; `None` = bật được (Gemini xác thực service account).
    pub fn ly_do_khong_ocr(&self) -> Option<&'static str> {
        match self.loai {
            LoaiMoHinh::Gemini if self.xac_thuc_json => None,
            LoaiMoHinh::Gemini => Some("Cần xác thực bằng File JSON (service account): Document AI không nhận khoá API"),
            _ => Some("Chỉ dùng với Gemini xác thực bằng File JSON (service account)"),
        }
    }

    /// Gemini gọi Vertex bằng file khoá service account.
    pub fn dung_json(&self) -> bool {
        self.loai == LoaiMoHinh::Gemini && self.xac_thuc_json
    }

    /// Model đã khai; trống → model đầu danh sách của nhà cung cấp.
    pub fn model_dung(&self) -> String {
        Some(self.model.trim()).filter(|m| !m.is_empty()).map_or_else(|| self.loai.ncc().ds_model().first().map_or_else(String::new, |m| m.to_string()), str::to_string)
    }

    /// Thông số lô của mô hình Gemini xác thực JSON; file lô ghi vào `bucket` (bucket của thư mục PDF nguồn).
    pub fn cau_hinh_lo(&self, bucket: &str) -> super::lo_vertex::CauHinhLo {
        super::lo_vertex::CauHinhLo { file_khoa: self.lo_file_khoa.trim().into(), bucket: bucket.trim().into(), vung: self.lo_vung.trim().into() }
    }

    /// Đủ thông số để gọi: Nội bộ có địa chỉ; đám mây có khoá; lô có file khoá + bucket.
    pub fn da_cai(&self, khoa: &str) -> bool {
        match self.loai {
            LoaiMoHinh::NoiBo => !self.dia_chi.trim().is_empty(),
            LoaiMoHinh::Gemini if self.xac_thuc_json => !self.lo_file_khoa.trim().is_empty(),
            _ => !khoa.trim().is_empty(),
        }
    }
}

impl GioiHan {
    pub fn anh(&self) -> super::anh::CauHinhAnh {
        super::anh::CauHinhAnh { dpi: self.dpi as f32, canh_toi_da: self.canh_toi_da, chat_luong: self.jpeg as u8, gui_pdf: true, trang: String::new() }
    }

    /// Số luồng song song khi chạy: `None` (Gemini gửi luôn) → đủ luồng giữ nhịp yêu cầu / phút khi mỗi yêu cầu ~10 giây.
    pub fn song_song_chay(&self) -> usize {
        match (self.song_song, self.yeu_cau_phut) {
            (Some(s), _) => s.max(1) as usize,
            (None, 0) => SONG_SONG_GUI_LUON.min(SONG_SONG_KHOANG.1) as usize,
            (None, r) => r.div_ceil(6).clamp(1, SONG_SONG_KHOANG.1) as usize,
        }
    }
}

/// Nhịp mặc định của Gemini: ~1 yêu cầu mất 7–8 giây → tự tính ra ~256 luồng.
pub const YEU_CAU_PHUT_GEMINI: u32 = 2000;

/// Số luồng khi không giới hạn nhịp và không đặt số luồng (Gemini gửi luôn).
pub const SONG_SONG_GUI_LUON: u32 = 32;

pub fn tim<'a>(kho: &'a [MoHinhKho], ma: &str) -> Option<&'a MoHinhKho> {
    kho.iter().find(|m| m.ma == ma)
}

/// Mã mới không tái dùng (`<tiền tố><số>`), tăng bộ đếm: mục mới không thừa hưởng khoá của mục đã xoá.
pub fn ma_moi(tien_to: &str, dem: &mut u32) -> String {
    *dem += 1;
    format!("{tien_to}{dem}")
}

/// Khoá API của mô hình: `mh:<mã>`; mô hình chuyển từ bản cũ (mã = mã nhà cung cấp) còn đọc khoá cũ theo nhà cung cấp.
pub fn khoa_mo_hinh<'a>(khoa: &'a BTreeMap<String, String>, m: &MoHinhKho) -> &'a str {
    khoa.get(&ten_khoa_mo_hinh(&m.ma))
        .or_else(|| khoa.get(m.loai.ncc().ma()).filter(|_| m.ma == m.loai.ncc().ma() && !m.dung_json()))
        .map_or("", String::as_str)
}

pub fn ten_khoa_mo_hinh(ma: &str) -> String {
    format!("mh:{ma}")
}

/// URL Web app + mã bí mật Apps Script của Sheet `ma`; Sheet chuyển từ bản cũ còn đọc cặp khoá chung cũ.
pub fn khoa_sheet<'a>(khoa: &'a BTreeMap<String, String>, ma: &str) -> (&'a str, &'a str) {
    let lay = |moi: String, cu: &str| khoa.get(&moi).or_else(|| khoa.get(cu).filter(|_| ma == MA_SHEET_CU)).map_or("", String::as_str);
    (lay(ten_khoa_sheet(ma), KHOA_AS_CU), lay(ten_khoa_sheet_bi_mat(ma), KHOA_AS_BI_MAT_CU))
}

pub fn ten_khoa_sheet(ma: &str) -> String {
    format!("sh:{ma}")
}

pub fn ten_khoa_sheet_bi_mat(ma: &str) -> String {
    format!("sh:{ma}:bi_mat")
}

/// Khoá chung của Apps Script ở bản cũ (một Sheet duy nhất).
const KHOA_AS_CU: &str = "apps_script";
const KHOA_AS_BI_MAT_CU: &str = "apps_script_bi_mat";

#[cfg(test)]
mod tests {

    #[test]
    fn ten_sheet_tao_moi_ghep_mau() {
        let mut s = SheetProfile::moi();
        let t = chrono::NaiveDate::from_ymd_opt(2026, 12, 12).unwrap().and_hms_opt(17, 5, 0).unwrap();
        assert_eq!(s.ten_sheet_moi("Văn bản", "610", t), "Văn bản_20261212_1705", "trống = mẫu tên mặc định");
        s.ten_moi = "{profile}_{nguon}_{ngay}".into();
        assert_eq!(s.ten_sheet_moi("Văn bản", "610", t), "Văn bản_610_20261212");
    }

    use super::*;

    fn mh(ma: &str, loai: LoaiMoHinh) -> MoHinhKho {
        MoHinhKho { ma: ma.into(), ten: ma.into(), loai, dia_chi: String::new(), model: String::new(), vertex: false, lo_vung: String::new(), lo_file_khoa: String::new(), xac_thuc_json: false, gui_anh: None, ocr: Default::default(), tat_suy_nghi: false }
    }

    #[test]
    fn ket_noi_doi_chieu_ocr_va_xin_khung_theo_cau_hinh() {
        let g = GioiHan::default();
        let mut m = mh("m1", LoaiMoHinh::Gemini);
        m.ocr.bo_doc = "us/abc".into();
        m.ocr.bat = true;
        assert!(m.ket_noi(&g, "k").ocr.is_none(), "khoá API: không gọi OCR");
        m.xac_thuc_json = true;
        m.lo_file_khoa = "/x/khoa.json".into();
        assert!(m.ket_noi(&g, "").ocr.is_some());
        m.ocr.bat = false;
        assert!(m.ket_noi(&g, "").ocr.is_none(), "tắt: không gọi OCR");
        // Khung mô hình ước lượng: mặc định bật với Gemini đời ≥ 3 (model mặc định 3.7-flash), không xin với 2.x
        assert!(m.ket_noi(&g, "").xin_khung);
        m.model = "gemini-2.5-flash".into();
        assert!(!m.ket_noi(&g, "").xin_khung);
        m.model = "gemini-4-neon".into();
        assert!(m.ket_noi(&g, "").xin_khung);
        m.ocr.tat_khung = true;
        assert!(!m.ket_noi(&g, "").xin_khung);
        assert!(!mh("c", LoaiMoHinh::Claude).ket_noi(&g, "k").xin_khung);
        assert_eq!((gemini_doi("gemini-3.7-flash"), gemini_doi("google/gemini-2.5-flash"), gemini_doi("gpt-4o")), (Some(3), Some(2), None));
        // Mặc định không ghi gì thêm vào cấu hình
        assert!(DoiChieuOcr::default().la_mac_dinh());
        assert_eq!(serde_json::to_string(&DoiChieuOcr { tat_khung: true, ..Default::default() }).unwrap(), r#"{"bat":false,"bo_doc":"","tat_khung":true}"#);
    }

    #[test]
    fn khoa_moi_truoc_khoa_cu_chi_cho_ma_chuyen_doi() {
        let khoa = BTreeMap::from([("gemini".to_string(), "cu".to_string()), ("mh:m7".to_string(), "moi".to_string())]);
        assert_eq!(khoa_mo_hinh(&khoa, &mh("gemini", LoaiMoHinh::Gemini)), "cu", "mô hình chuyển từ bản cũ đọc khoá cũ");
        assert_eq!(khoa_mo_hinh(&khoa, &mh("m7", LoaiMoHinh::Gemini)), "moi");
        assert_eq!(khoa_mo_hinh(&khoa, &mh("m8", LoaiMoHinh::Gemini)), "", "mô hình mới không mượn khoá cũ");
        let mut k2 = khoa.clone();
        k2.insert("mh:gemini".into(), "da_sua".into());
        assert_eq!(khoa_mo_hinh(&k2, &mh("gemini", LoaiMoHinh::Gemini)), "da_sua");
    }

    #[test]
    fn sheet_cu_doc_khoa_apps_script_chung() {
        let khoa = BTreeMap::from([("apps_script".to_string(), "https://x/exec".to_string()), ("apps_script_bi_mat".to_string(), "bm".to_string())]);
        assert_eq!(khoa_sheet(&khoa, MA_SHEET_CU), ("https://x/exec", "bm"));
        assert_eq!(khoa_sheet(&khoa, "s3"), ("", ""));
    }

    #[test]
    fn mau_nang_cao_kep_theo_loai() {
        let m = GioiHan::default();
        let nb = GioiHan::tu_mau(&m, LoaiMoHinh::NoiBo);
        assert_eq!((nb.canh_toi_da, nb.max_tokens, nb.yeu_cau_phut), (CANH_NOI_BO, 1024, 0));
        assert_eq!(GioiHan::tu_mau(&m, LoaiMoHinh::Gemini).song_song, None);
        assert_eq!(GioiHan::tu_mau(&m, LoaiMoHinh::Claude), m);
        let mut x = GioiHan { canh_toi_da: 99_999, dpi: 1, ..m };
        x.kep();
        assert_eq!((x.canh_toi_da, x.dpi), (CANH_KHOANG.1, DPI_KHOANG.0));
    }

    #[test]
    fn json_profile_doc_lai_duoc() {
        let p = ProfileBocTach {
            ma: "p1".into(),
            ten: "Hộ tịch".into(),
            dung: true,
            nguon: vec![
                NguonProfile { nang_cao: NangCaoNguon { gui_anh: true, trang: "đầu, cuối".into(), ..Default::default() }, ..NguonProfile::moi(ViTriNguon::May { thu_muc: "/a".into() }) },
                NguonProfile { bat: false, ..NguonProfile::moi(ViTriNguon::Kho(NguonKho { ma_kho: "k1".into(), bucket: "b".into(), tien_to: "ho-tich/".into(), vung: String::new() })) },
            ],
            mo_hinh: vec![MoHinhProfile { ma: "noi_bo".into(), trong_so: 3, bat: true, gioi_han: GioiHan::default() }],
            sheet: vec![SheetProfile::co_san("sheet".into())],
            thu_muc_excel: String::new(),
            noi_ket_qua: None,
            excel: true,
            lo: false, ten_excel: String::new(),
        };
        let s = serde_json::to_string(&vec![p.clone()]).unwrap();
        assert_eq!(serde_json::from_str::<Vec<ProfileBocTach>>(&s).unwrap(), vec![p]);
    }
}
