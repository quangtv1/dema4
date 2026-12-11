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
    /// Gemini (Vertex): gửi PDF các trang cần đọc trong 1 yêu cầu thay ảnh JPEG từng trang.
    pub gui_pdf: bool,
}

/// Cạnh tối đa của ảnh gửi máy chủ nội bộ: mô hình nhỏ có ngữ cảnh ngắn, ảnh A3 300 DPI vượt ngữ cảnh.
pub const CANH_NOI_BO: u32 = 2048;

impl Default for GioiHan {
    /// Mẫu Nâng cao mặc định: ảnh A3 @ 300 DPI (cạnh dài 4961 px), JPEG 90.
    fn default() -> Self {
        Self { yeu_cau_phut: 60, cho_s: 60, song_song: Some(8), max_tokens: 8192, dpi: 300, canh_toi_da: 4961, jpeg: 90, gui_pdf: false }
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
            // Gemini (Vertex: quota chia sẻ, đo được > 1.800 yêu cầu / phút không gặp 429): không giới hạn nhịp — gặp 429
            // thì tự hạ — và tự tính số luồng
            LoaiMoHinh::Gemini => {
                g.song_song = None;
                g.yeu_cau_phut = 0;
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
    /// Mã Sheet trong Kho.
    pub ma: String,
    /// Tab; trống = tên thư mục nguồn (1 nguồn) / tên profile (nhiều nguồn).
    #[serde(default)]
    pub tab: String,
    #[serde(default = "co")]
    pub bat: bool,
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
}

/// Mã của profile chế độ "Mặc định" ở màn Bóc tách (1 nguồn + 1 mô hình, chọn ngay trên màn) — không nằm trong danh sách profile.
pub const MA_NHANH: &str = "__mac_dinh_nhanh";

impl ProfileBocTach {
    /// Profile chế độ Mặc định lúc chưa chọn gì.
    pub fn nhanh() -> Self {
        Self { ma: MA_NHANH.into(), ten: "Mặc định".into(), dung: true, nguon: Vec::new(), mo_hinh: Vec::new(), sheet: Vec::new(), thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: false }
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
        k.cho_toi_da = std::time::Duration::from_secs(g.cho_s as u64);
        k.max_tokens = g.max_tokens;
        k.nhip = std::sync::Arc::new(super::mo_hinh::NhipGoi::moi(g.yeu_cau_phut));
        k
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
        super::anh::CauHinhAnh { dpi: self.dpi as f32, canh_toi_da: self.canh_toi_da, chat_luong: self.jpeg as u8, gui_pdf: self.gui_pdf }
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
    use super::*;

    fn mh(ma: &str, loai: LoaiMoHinh) -> MoHinhKho {
        MoHinhKho { ma: ma.into(), ten: ma.into(), loai, dia_chi: String::new(), model: String::new(), vertex: false, lo_vung: String::new(), lo_file_khoa: String::new(), xac_thuc_json: false }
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
                NguonProfile { vi_tri: ViTriNguon::May { thu_muc: "/a".into() }, bat: true },
                NguonProfile { vi_tri: ViTriNguon::Kho(NguonKho { ma_kho: "k1".into(), bucket: "b".into(), tien_to: "ho-tich/".into(), vung: String::new() }), bat: false },
            ],
            mo_hinh: vec![MoHinhProfile { ma: "noi_bo".into(), trong_so: 3, bat: true, gioi_han: GioiHan::default() }],
            sheet: vec![SheetProfile { ma: "sheet".into(), tab: String::new(), bat: true }],
            thu_muc_excel: String::new(),
            noi_ket_qua: None,
            excel: true,
            lo: false,
        };
        let s = serde_json::to_string(&vec![p.clone()]).unwrap();
        assert_eq!(serde_json::from_str::<Vec<ProfileBocTach>>(&s).unwrap(), vec![p]);
    }
}
