//! Gọi mô hình đọc ảnh — 5 nhà cung cấp (Nội bộ, Gemini, Claude, GPT, OpenRouter), 3 giao thức:
//! - chuẩn OpenAI `POST {địa chỉ}/chat/completions` (Nội bộ vLLM / Ollama…, GPT, OpenRouter, Gemini AI Studio);
//! - Gemini Vertex AI (express mode, khoá API) `POST …/publishers/google/models/{model}:generateContent`;
//! - Anthropic `POST {địa chỉ}/messages` (Claude).
//!
//! Mỗi yêu cầu đúng 1 ảnh trang (máy chủ vLLM nhỏ chỉ nhận 1 ảnh / yêu cầu).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NhaCungCap {
    NoiBo,
    ChatGpt,
    Gemini,
    Claude,
    OpenRouter,
}

/// Một ô ở "Chọn nhà cung cấp" / ô Mô hình đọc: nhà cung cấp và cách gửi. Gemini có 2 ô: gửi luôn từng trang (khoá API)
/// và gửi theo lô (Vertex AI batch, service account + bucket).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LuaChon {
    pub ncc: NhaCungCap,
    /// Gửi theo lô (chỉ Gemini).
    pub lo: bool,
}

impl LuaChon {
    pub const fn ngay(ncc: NhaCungCap) -> Self {
        Self { ncc, lo: false }
    }

    pub const LO_GEMINI: LuaChon = LuaChon { ncc: NhaCungCap::Gemini, lo: true };

    /// Thứ tự ô trong Cấu hình › Bóc tách và ô Mô hình đọc.
    pub const TAT_CA: [LuaChon; 6] = [
        LuaChon::ngay(NhaCungCap::NoiBo),
        LuaChon::ngay(NhaCungCap::Gemini),
        LuaChon::LO_GEMINI,
        LuaChon::ngay(NhaCungCap::Claude),
        LuaChon::ngay(NhaCungCap::ChatGpt),
        LuaChon::ngay(NhaCungCap::OpenRouter),
    ];

    pub fn ten(self) -> &'static str {
        match (self.ncc, self.lo) {
            (NhaCungCap::Gemini, false) => "Gemini gửi luôn",
            (NhaCungCap::Gemini, true) => "Gemini theo lô",
            (n, _) => n.ten(),
        }
    }
}

/// Máy chủ mô hình nội bộ của đơn vị: địa chỉ và model chọn sẵn ở Bóc tách (sửa được ở Cấu hình).
pub const DIA_CHI_NOI_BO: &str = "http://10.20.0.36:8001/v1";
pub const MODEL_NOI_BO: &str = "5CD-AI/Vintern-1B-v3_5";

impl NhaCungCap {
    /// Thứ tự ô trong Cấu hình › Bóc tách.
    pub const TAT_CA: [NhaCungCap; 5] = [NhaCungCap::NoiBo, NhaCungCap::Gemini, NhaCungCap::Claude, NhaCungCap::ChatGpt, NhaCungCap::OpenRouter];

    pub fn ten(self) -> &'static str {
        match self {
            NhaCungCap::NoiBo => "Nội bộ",
            NhaCungCap::ChatGpt => "GPT",
            NhaCungCap::Gemini => "Gemini",
            NhaCungCap::Claude => "Claude",
            NhaCungCap::OpenRouter => "OpenRouter",
        }
    }

    /// Model đọc được ảnh có sẵn (ô Model gợi ý; model đầu = mặc định) — người dùng chỉ cần dán khoá API.
    pub fn ds_model(self) -> &'static [&'static str] {
        match self {
            NhaCungCap::NoiBo => &[MODEL_NOI_BO],
            // Đã chạy thật trên Vertex AI (express); 3.7-flash nhanh nhất, đủ trường → mặc định
            NhaCungCap::Gemini => &["gemini-3.7-flash", "gemini-3.5-flash", "gemini-2.5-flash", "gemini-3.6-flash", "gemini-3.8-flash", "gemini-4-argon", "gemini-3.1-pro-preview", "gemini-3-flash-preview", "gemini-4-carbon", "gemini-4-hydrogen", "gemini-4-neon"],
            NhaCungCap::Claude => &["claude-haiku-4-5", "claude-sonnet-4-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
            NhaCungCap::ChatGpt => &["gpt-4.1-mini", "gpt-4.1", "gpt-4o", "gpt-5-mini"],
            NhaCungCap::OpenRouter => &["google/gemini-2.5-flash", "qwen/qwen2.5-vl-72b-instruct", "openai/gpt-4.1-mini", "anthropic/claude-haiku-4.5"],
        }
    }

    /// Mã dùng trong file cấu hình / file khoá.
    pub fn ma(self) -> &'static str {
        match self {
            NhaCungCap::NoiBo => "noi_bo",
            NhaCungCap::ChatGpt => "chat_gpt",
            NhaCungCap::Gemini => "gemini",
            NhaCungCap::Claude => "claude",
            NhaCungCap::OpenRouter => "open_router",
        }
    }

    pub fn tu_ma(ma: &str) -> Option<Self> {
        Self::TAT_CA.into_iter().find(|n| n.ma() == ma)
    }

    pub fn chi_so(self) -> usize {
        Self::TAT_CA.iter().position(|n| *n == self).unwrap_or(0)
    }

    /// Nơi lấy khoá API (dòng gợi ý dưới ô Khoá API).
    pub fn noi_lay_khoa(self) -> &'static str {
        match self {
            NhaCungCap::NoiBo => "",
            NhaCungCap::ChatGpt => "platform.openai.com › API keys",
            NhaCungCap::Gemini => "aistudio.google.com › Get API key",
            NhaCungCap::Claude => "console.anthropic.com › API keys",
            NhaCungCap::OpenRouter => "openrouter.ai › Keys",
        }
    }

    /// Trang lấy khoá API (liên kết dưới ô Khoá API); `vertex` = Gemini qua Vertex AI.
    pub fn url_lay_khoa(self, vertex: bool) -> &'static str {
        match self {
            NhaCungCap::NoiBo => "",
            NhaCungCap::Gemini if vertex => "https://console.cloud.google.com/apis/credentials",
            NhaCungCap::Gemini => "https://aistudio.google.com/apikey",
            NhaCungCap::ChatGpt => "https://platform.openai.com/api-keys",
            NhaCungCap::Claude => "https://console.anthropic.com/settings/keys",
            NhaCungCap::OpenRouter => "https://openrouter.ai/keys",
        }
    }

    /// Địa chỉ cố định của dịch vụ đám mây; Nội bộ do người dùng nhập (`http://<ip máy GPU>:<cổng>/v1`).
    pub fn dia_chi_mac_dinh(self) -> &'static str {
        match self {
            NhaCungCap::NoiBo => DIA_CHI_NOI_BO,
            NhaCungCap::ChatGpt => "https://api.openai.com/v1",
            NhaCungCap::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            NhaCungCap::Claude => "https://api.anthropic.com/v1",
            NhaCungCap::OpenRouter => "https://openrouter.ai/api/v1",
        }
    }

    pub fn la_dam_may(self) -> bool {
        self != NhaCungCap::NoiBo
    }

    /// Số yêu cầu song song mặc định: máy nội bộ thử nghiệm yếu → 1; dịch vụ đám mây 2 (gói miễn phí giới hạn yêu cầu / phút).
    pub fn song_song_mac_dinh(self) -> usize {
        if self.la_dam_may() { 2 } else { 1 }
    }

    pub fn cho_mac_dinh_s(self) -> u64 {
        if self.la_dam_may() { 60 } else { 120 }
    }

    /// Số token trả lời tối đa mặc định: mô hình nội bộ nhỏ (vd ngữ cảnh 8192) chỉ cần đủ cho 1 JSON ngắn;
    /// Gemini suy luận (thinking) tính cả token suy nghĩ vào giới hạn này → rộng hơn.
    pub fn max_tokens_mac_dinh(self) -> u32 {
        match self {
            NhaCungCap::NoiBo => 1024,
            NhaCungCap::Gemini => 8192,
            _ => 2048,
        }
    }
}

const TAT_LOC_AN_TOAN: [&str; 4] = ["HARM_CATEGORY_HATE_SPEECH", "HARM_CATEGORY_DANGEROUS_CONTENT", "HARM_CATEGORY_SEXUALLY_EXPLICIT", "HARM_CATEGORY_HARASSMENT"];

/// Địa chỉ Gemini qua Vertex AI express mode (khoá API, không cần service account).
/// Phạm vi OAuth của service account khi gọi Vertex AI.
pub(crate) const PHAM_VI_CLOUD: &str = "https://www.googleapis.com/auth/cloud-platform";

pub const DIA_CHI_VERTEX: &str = "https://aiplatform.googleapis.com/v1/publishers/google/models";

/// Mô hình Pro mặc định để đọc lại các dòng chưa OK (cùng kết nối Gemini); người dùng đổi được ở menu Kết quả.
pub const MODEL_PRO_MAC_DINH: &str = "gemini-3.1-pro-preview";

thread_local! {
    /// Token (vào, ra) của luồng đang đọc 1 file (xem `DemToken::lay_cua_luong`).
    static TOKEN_LUONG: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
    /// Logprobs của câu trả lời `generateContent` gần nhất trên luồng này (xem `lay_logprobs_luong`).
    static LOGPROBS_LUONG: std::cell::RefCell<Option<Vec<super::diem_tin_cay::TokenLp>>> = const { std::cell::RefCell::new(None) };
}

/// Lấy (và xoá) logprobs của câu trả lời Gemini gần nhất trên luồng này: mỗi file đọc trọn trên 1 luồng nên gọi ngay sau
/// lần gọi mô hình ra đúng logprobs của câu trả lời đó. Nhà cung cấp khác / không có → `None`.
pub fn lay_logprobs_luong() -> Option<Vec<super::diem_tin_cay::TokenLp>> {
    LOGPROBS_LUONG.with(|l| l.borrow_mut().take())
}

/// Cờ dùng chung giữa các bản sao kết nối (vd model không nhận logprobs → thôi xin).
#[derive(Debug, Default)]
pub struct Co(AtomicBool);

impl Co {
    pub fn bat(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn dang_bat(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for Co {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Bộ đếm token của một lượt chạy (cộng dồn qua mọi luồng song song): số liệu để tính tiền dịch vụ đám mây.
#[derive(Debug, Default)]
pub struct DemToken {
    pub vao: AtomicU64,
    /// Token trả lời, gồm cả token suy luận (thinking) — nhà cung cấp tính tiền như token ra.
    pub ra: AtomicU64,
    /// Số yêu cầu máy chủ trả lời thành công.
    pub lan: AtomicU64,
}

impl DemToken {
    /// Cộng phần `usage` trong câu trả lời (OpenAI / vLLM: `usage.prompt_tokens`; Anthropic: `usage.input_tokens`;
    /// Gemini: `usageMetadata`). Máy chủ không trả `usage` → chỉ đếm số yêu cầu.
    pub(crate) fn cong(&self, v: &Value) {
        let so = |x: &Value| x.as_u64().unwrap_or(0);
        let (u, g) = (&v["usage"], &v["usageMetadata"]);
        let vao = so(&u["prompt_tokens"]) + so(&u["input_tokens"]) + so(&u["cache_read_input_tokens"]) + so(&u["cache_creation_input_tokens"]) + so(&g["promptTokenCount"]);
        let ra = so(&u["completion_tokens"]) + so(&u["output_tokens"]) + so(&g["candidatesTokenCount"]) + so(&g["thoughtsTokenCount"]);
        self.vao.fetch_add(vao, Ordering::Relaxed);
        self.ra.fetch_add(ra, Ordering::Relaxed);
        self.lan.fetch_add(1, Ordering::Relaxed);
        TOKEN_LUONG.with(|t| {
            let (a, b) = t.get();
            t.set((a + vao, b + ra));
        });
    }

    /// Token (vào, ra) luồng này đã dùng từ lần gọi trước (rồi đặt lại 0): mỗi file đọc trọn trên 1 luồng của hàng đợi
    /// nên gọi đầu và cuối lần đọc 1 file ra đúng token của file đó.
    pub fn lay_cua_luong() -> (u64, u64) {
        TOKEN_LUONG.with(|t| t.replace((0, 0)))
    }

    /// (token vào, token ra, số yêu cầu).
    pub fn doc(&self) -> (u64, u64, u64) {
        (self.vao.load(Ordering::Relaxed), self.ra.load(Ordering::Relaxed), self.lan.load(Ordering::Relaxed))
    }
}

/// Nhịp gửi yêu cầu: tối đa `yeu_cau_phut` yêu cầu / phút, các yêu cầu cách đều nhau 60 / n giây (dùng chung mọi luồng
/// song song) để không chạm hạn mức của dịch vụ (lỗi 429). 0 = không giới hạn. Đổi được trong lúc chạy.
#[derive(Debug, Default)]
pub struct NhipGoi {
    yeu_cau_phut: AtomicU32,
    /// Thời điểm sớm nhất được gửi yêu cầu kế tiếp.
    ke_tiep: Mutex<Option<Instant>>,
    /// Người dùng bấm Dừng: thôi chờ lượt.
    huy: AtomicBool,
    /// Lúc tự hạ nhịp gần nhất: các 429 về sát nhau (yêu cầu đã gửi trước khi hạ) chỉ tính 1 lần.
    lan_ha: Mutex<Option<Instant>>,
    /// Các lần gửi trong 1 phút gần nhất (đo nhịp thật khi chưa giới hạn).
    da_gui: Mutex<std::collections::VecDeque<Instant>>,
    /// Số lần đã tự hạ vì quota (hiện cho người dùng biết nhịp đang tự chỉnh).
    so_lan_ha: AtomicU32,
}

/// Sau 1 lần tự hạ, bỏ qua 429 trong chừng này (các yêu cầu đang bay vẫn có thể bị 429 theo nhịp cũ).
const KHOANG_HA: Duration = Duration::from_secs(15);

impl NhipGoi {
    pub fn moi(yeu_cau_phut: u32) -> Self {
        Self { yeu_cau_phut: AtomicU32::new(yeu_cau_phut), ..Default::default() }
    }

    pub fn yeu_cau_phut(&self) -> u32 {
        self.yeu_cau_phut.load(Ordering::Relaxed)
    }

    pub fn dat(&self, n: u32) {
        self.yeu_cau_phut.store(n, Ordering::Relaxed);
    }

    pub fn huy(&self) {
        self.huy.store(true, Ordering::Relaxed);
    }

    /// Số lần đã tự hạ nhịp vì quota trong lần chạy này.
    pub fn so_lan_ha(&self) -> u32 {
        self.so_lan_ha.load(Ordering::Relaxed)
    }

    fn ghi_gui(&self) {
        let bay_gio = Instant::now();
        let mut d = self.da_gui.lock().unwrap_or_else(|e| e.into_inner());
        while d.front().is_some_and(|t| bay_gio.duration_since(*t) > Duration::from_secs(60)) {
            d.pop_front();
        }
        d.push_back(bay_gio);
    }

    /// Chờ tới lượt của mình rồi giữ chỗ lượt sau. Trả `false` khi đã bấm Dừng trong lúc chờ.
    fn cho_luot(&self) -> bool {
        self.ghi_gui();
        let n = self.yeu_cau_phut();
        if n == 0 {
            return true;
        }
        let luot = {
            let mut k = self.ke_tiep.lock().unwrap_or_else(|e| e.into_inner());
            let luot = k.map_or_else(Instant::now, |t| t.max(Instant::now()));
            *k = Some(luot + Duration::from_secs_f64(60.0 / n as f64));
            luot
        };
        while Instant::now() < luot {
            if self.huy.load(Ordering::Relaxed) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100).min(luot - Instant::now()));
        }
        true
    }

    /// Dịch vụ báo quá tải (429): hạ nhịp 20% (ít nhất 1 / phút) rồi giữ ở đó — chạm quota thì hạ dần tới mức không còn
    /// 429. Chưa giới hạn thì lấy 80% nhịp thật của phút vừa qua làm giới hạn. Các 429 về trong `KHOANG_HA` sau 1 lần
    /// hạ chỉ tính 1 lần.
    fn giam(&self) {
        {
            let mut l = self.lan_ha.lock().unwrap_or_else(|e| e.into_inner());
            if l.is_some_and(|t| t.elapsed() < KHOANG_HA) {
                return;
            }
            *l = Some(Instant::now());
        }
        let that = self.da_gui.lock().unwrap_or_else(|e| e.into_inner()).len() as u32;
        let cu = self.yeu_cau_phut();
        let moi = if cu == 0 { (that * 4 / 5).max(1) } else { (cu * 4 / 5).max(1) };
        if moi != cu {
            self.yeu_cau_phut.store(moi, Ordering::Relaxed);
            self.so_lan_ha.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Bộ đếm không thuộc thông số kết nối: hai kết nối cùng địa chỉ / khoá / model là như nhau dù đã đếm bao nhiêu.
impl PartialEq for DemToken {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl PartialEq for NhipGoi {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Thông số gọi 1 mô hình (lấy từ Cấu hình › Bóc tách).
#[derive(Clone, PartialEq)]
pub struct KetNoi {
    pub ncc: NhaCungCap,
    pub dia_chi: String,
    pub khoa: String,
    pub model: String,
    pub cho_toi_da: Duration,
    pub max_tokens: u32,
    /// Gemini qua Vertex AI (generateContent) thay vì AI Studio (chuẩn OpenAI).
    pub vertex: bool,
    /// Token đã dùng qua kết nối này (bản sao kết nối dùng chung bộ đếm).
    pub dem: Arc<DemToken>,
    /// Nhịp gửi yêu cầu (bản sao kết nối dùng chung).
    pub nhip: Arc<NhipGoi>,
    /// Gemini Vertex xác thực bằng file khoá service account (token OAuth, endpoint theo project) thay khoá API.
    pub file_khoa: String,
    /// Vùng Vertex khi dùng service account; trống = global.
    pub vung: String,
    /// Mô hình chỉ đọc ảnh (máy chủ không nhận PDF, vd Vintern): mỗi file chỉ gửi ảnh 1 trang.
    pub chi_anh: bool,
    /// Model báo không nhận logprobs: các lần gọi sau không xin nữa (bản sao kết nối dùng chung).
    pub khong_logprobs: Arc<Co>,
    /// Đối chiếu OCR (Document AI) sau khi đọc mỗi file; `None` = tắt.
    pub ocr: Option<super::ocr_document_ai::BoDocOcr>,
    /// Xin mô hình trả thêm khung vùng giá trị từng trường (`<biến>_box_2d`) để tô khi rà soát.
    pub xin_khung: bool,
    /// Gemini: tắt / hạ suy nghĩ (2.x Flash: `thinkingBudget` 0; 2.x Pro: mức thấp nhất 128; đời 3 trở lên: `LOW`).
    pub tat_suy_nghi: bool,
}

/// Không in khoá API khi debug / log.
impl std::fmt::Debug for KetNoi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KetNoi").field("ncc", &self.ncc).field("dia_chi", &self.dia_chi).field("model", &self.model).field("vertex", &self.vertex).field("khoa", &if self.khoa.is_empty() { "" } else { "***" }).finish()
    }
}

impl KetNoi {
    pub fn moi(ncc: NhaCungCap, dia_chi: &str, khoa: &str, model: &str) -> Self {
        let dia_chi = if dia_chi.trim().is_empty() { ncc.dia_chi_mac_dinh() } else { dia_chi.trim() };
        Self { ncc, dia_chi: dia_chi.into(), khoa: khoa.trim().into(), model: model.trim().into(), cho_toi_da: Duration::from_secs(ncc.cho_mac_dinh_s()), max_tokens: ncc.max_tokens_mac_dinh(), vertex: false, dem: Arc::default(), nhip: Arc::default(), file_khoa: String::new(), vung: String::new(), chi_anh: false, khong_logprobs: Arc::default(), ocr: None, xin_khung: false, tat_suy_nghi: false }
    }

    /// Gemini qua Vertex AI express mode (địa chỉ mặc định AI Studio → địa chỉ Vertex; địa chỉ tự nhập giữ nguyên).
    pub fn vertex(mut self) -> Self {
        self.vertex = true;
        if self.dia_chi == self.ncc.dia_chi_mac_dinh() {
            self.dia_chi = DIA_CHI_VERTEX.into();
        }
        self
    }

    /// Thế hệ Gemini theo tên model ("gemini-2.5-flash" → 2); tên khác → `None`.
    fn the_he(&self) -> Option<u32> {
        self.model.trim_start_matches("models/").strip_prefix("gemini-").and_then(|s| s.split(['.', '-']).next()).and_then(|s| s.parse::<u32>().ok())
    }

    /// Model trả logprobs: đã đo trên Vertex chỉ Gemini 2.x (gemini-2.5-flash); 3.x / 4.x báo 400 "Logprobs is not
    /// supported" → không xin, khỏi tốn 1 lượt lỗi mỗi file.
    pub fn co_logprobs(&self) -> bool {
        self.ncc == NhaCungCap::Gemini && self.the_he().is_some_and(|t| t <= 2) && !self.khong_logprobs.dang_bat()
    }

    /// generationConfig Vertex: Gemini từ thế hệ 3 suy luận mức MEDIUM như mẫu Vertex AI Studio (1.x / 2.x không nhận
    /// `thinkingLevel`).
    fn cau_hinh_vertex(&self) -> Value {
        // Ép trả JSON: bớt câu trả lời lẫn chữ / khối ```json làm hỏng bóc tách
        let mut c = json!({ "temperature": 0, "maxOutputTokens": self.max_tokens, "responseMimeType": "application/json" });
        match self.the_he() {
            Some(t) if t >= 3 => c["thinkingConfig"] = json!({ "thinkingLevel": if self.tat_suy_nghi { "LOW" } else { "MEDIUM" } }),
            // 2.5 Pro không tắt hẳn được: ngân sách nhỏ nhất 128
            Some(_) if self.tat_suy_nghi => c["thinkingConfig"] = json!({ "thinkingBudget": if self.model.contains("pro") { 128 } else { 0 } }),
            _ => {}
        }
        c
    }

    /// Thân yêu cầu `generateContent` của Vertex (gọi trực tiếp và từng dòng của lô batch dùng chung).
    pub(crate) fn than_vertex(&self, cau_lenh: &str, jpeg: &[u8]) -> Value {
        json!({
            "contents": [{ "role": "user", "parts": [
                { "text": cau_lenh },
                { "inline_data": { "mime_type": "image/jpeg", "data": super::anh::base64(jpeg) } },
            ]}],
            "generationConfig": self.cau_hinh_vertex(),
            // Văn bản hành chính: tắt bộ lọc an toàn để không bị chặn nhầm nội dung (như mẫu Vertex AI Studio)
            "safetySettings": TAT_LOC_AN_TOAN.map(|c| json!({ "category": c, "threshold": "OFF" })),
        })
    }

    /// Thân `generateContent` đọc cả file PDF ở `url` (Vertex đọc thẳng `gs://`; lô dùng chung).
    /// Thân yêu cầu Vertex đọc 1 PDF gửi kèm (các trang cần đọc của file trên máy).
    pub(crate) fn than_vertex_pdf(&self, cau_lenh: &str, pdf: &[u8]) -> Value {
        let mut v = self.than_vertex(cau_lenh, &[]);
        v["contents"][0]["parts"][1] = json!({ "inline_data": { "mime_type": "application/pdf", "data": super::anh::base64(pdf) } });
        v
    }

    pub(crate) fn than_vertex_url(&self, cau_lenh: &str, url: &str) -> Value {
        let mut v = self.than_vertex(cau_lenh, &[]);
        v["contents"][0]["parts"][1] = json!({ "fileData": { "mimeType": "application/pdf", "fileUri": uri_gcs(url) } });
        v
    }

    /// Gọi `generateContent` (Vertex / cổng gốc AI Studio) kèm xin logprobs để chấm điểm tin cậy từng ô: phải đặt cả
    /// `responseLogprobs` và `logprobs` (thiếu 1 cái thì API im lặng không trả). Model báo lỗi vì logprobs → gọi lại không
    /// xin, nhớ để lần sau khỏi thử. Lô (batch) không đi đường này.
    fn goi_generate(&self, mut than: Value, gui: impl Fn(&Value) -> Result<Value, LoiDoc>) -> Result<String, LoiDoc> {
        if self.co_logprobs() {
            than["generationConfig"]["responseLogprobs"] = json!(true);
            than["generationConfig"]["logprobs"] = json!(super::diem_tin_cay::SO_PHUONG_AN);
            match gui(&than) {
                Err(LoiDoc::May(400, m) | LoiDoc::AnhKhongNhan(m)) if m.to_lowercase().contains("logprob") => {
                    self.khong_logprobs.bat();
                    if let Some(c) = than["generationConfig"].as_object_mut() {
                        c.remove("responseLogprobs");
                        c.remove("logprobs");
                    }
                }
                kq => return noi_dung_vertex(&kq?),
            }
        }
        noi_dung_vertex(&gui(&than)?)
    }

    fn post_generate(&self, than: Value) -> Result<String, LoiDoc> {
        let duoi = format!("{}:generateContent", self.model);
        self.goi_generate(than, |t| self.post(&duoi, t))
    }

    /// Gửi 1 yêu cầu đọc cả file PDF ở `url`, theo đúng kiểu của từng nhà cung cấp.
    fn doc_url_ngay(&self, cau_lenh: &str, url: &str) -> Result<String, LoiDoc> {
        if self.vertex {
            return self.post_generate(self.than_vertex_url(cau_lenh, url));
        }
        match self.ncc {
            NhaCungCap::Claude => {
                let than = json!({
                    "model": self.model, "max_tokens": self.max_tokens, "temperature": 0,
                    "messages": [{ "role": "user", "content": [
                        { "type": "document", "source": { "type": "url", "url": url } },
                        { "type": "text", "text": cau_lenh },
                    ]}],
                });
                noi_dung_anthropic(&self.post("messages", &than)?)
            }
            // OpenAI chỉ nhận PDF qua URL ở Responses API (`input_file.file_url`)
            NhaCungCap::ChatGpt => {
                let than = json!({
                    "model": self.model, "max_output_tokens": self.max_tokens,
                    "input": [{ "role": "user", "content": [
                        { "type": "input_text", "text": cau_lenh },
                        { "type": "input_file", "file_url": url },
                    ]}],
                });
                noi_dung_responses(&self.post("responses", &than)?)
            }
            // Máy chủ tương thích OpenAI (GPU nội bộ, OpenRouter…): phần `file` trỏ URL PDF — máy chủ phải hỗ trợ đọc PDF
            _ => {
                let than = json!({
                    "model": self.model, "temperature": 0, "max_tokens": self.max_tokens,
                    "messages": [{ "role": "user", "content": [
                        { "type": "text", "text": cau_lenh },
                        { "type": "file", "file": { "file_url": url, "filename": url.rsplit('/').next().unwrap_or("van_ban.pdf") } },
                    ]}],
                });
                noi_dung_openai(&self.post("chat/completions", &than)?)
            }
        }
    }

    /// (token, project) khi gọi Vertex bằng file khoá service account (token nhớ 50 phút); `None` = dùng khoá API.
    fn sa(&self) -> Result<Option<(String, String)>, LoiDoc> {
        if !self.vertex || self.file_khoa.trim().is_empty() {
            return Ok(None);
        }
        super::sheet::token_sa(&self.file_khoa, PHAM_VI_CLOUD).map(Some).map_err(LoiDoc::Khoa)
    }

    /// Gemini khoá AI Studio đi qua cổng kiểu OpenAI (`…/v1beta/openai`): trả gốc API `…/v1beta` để gửi PDF qua
    /// `generateContent`. Địa chỉ tự nhập khác (proxy) / Vertex / chưa có khoá → `None` (gửi ảnh từng trang như cũ).
    fn cong_goc_ai_studio(&self) -> Option<String> {
        if self.ncc != NhaCungCap::Gemini || self.vertex || self.khoa.is_empty() {
            return None;
        }
        let d = self.dia_chi.trim().trim_end_matches('/');
        d.strip_suffix("/openai").filter(|g| g.contains("generativelanguage.googleapis.com")).map(str::to_string)
    }

    fn url(&self, duoi: &str) -> String {
        format!("{}/{duoi}", self.dia_chi.trim_end_matches('/'))
    }

    /// Không theo chuyển hướng: API mô hình không redirect, và redirect sang host khác sẽ mang theo khoá (`x-api-key`).
    fn agent(&self) -> ureq::Agent {
        ureq::Agent::config_builder().timeout_global(Some(self.cho_toi_da)).http_status_as_error(false).max_redirects(0).build().into()
    }

    fn header<B>(&self, mut rq: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        if self.ncc == NhaCungCap::Claude {
            rq = rq.header("x-api-key", &self.khoa).header("anthropic-version", "2023-06-01");
        } else if self.vertex {
            rq = rq.header("x-goog-api-key", &self.khoa);
        } else if !self.khoa.is_empty() {
            rq = rq.header("Authorization", &format!("Bearer {}", self.khoa));
        }
        rq
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoiDoc {
    /// Không kết nối được / hết thời gian chờ.
    Mang(String),
    /// 401 / 403: dừng cả hàng đợi.
    Khoa(String),
    /// 429 / 503 / 529: chờ rồi thử lại (`cho` từ header `Retry-After`).
    QuaTai { cho: Option<Duration> },
    /// 400 nhắc tới ảnh: model / máy chủ không nhận ảnh này.
    AnhKhongNhan(String),
    /// Mã HTTP khác.
    May(u16, String),
    /// Trả lời không đọc được (không có nội dung, không có JSON…).
    TraLoi(String),
    /// Lỗi của chính file PDF (không mở / không render được) — xảy ra trước khi gọi mô hình, không do mô hình.
    File(String),
    /// Người dùng bấm Dừng giữa lúc chờ / gọi.
    DaDung,
}

impl std::fmt::Display for LoiDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoiDoc::Mang(e) => write!(f, "Không kết nối được mô hình đọc: {e}"),
            LoiDoc::Khoa(e) => write!(f, "Khoá API sai hoặc hết quyền ({e})"),
            LoiDoc::QuaTai { .. } => write!(f, "Dịch vụ đang quá tải / vượt giới hạn yêu cầu, thử lại sau"),
            LoiDoc::AnhKhongNhan(e) => write!(f, "Máy chủ / model không nhận ảnh này: {e}"),
            LoiDoc::May(404, e) => write!(f, "Máy chủ báo lỗi 404: {e} — model có thể đã ngừng hoạt động: vào Cấu hình › Bóc tách, bấm Kiểm tra kết nối để chọn model khác"),
            LoiDoc::May(m, e) => write!(f, "Máy chủ báo lỗi {m}: {e}"),
            LoiDoc::TraLoi(e) | LoiDoc::File(e) => write!(f, "{e}"),
            LoiDoc::DaDung => write!(f, "Đã dừng"),
        }
    }
}

/// Mô hình đọc 1 ảnh trang + câu lệnh → câu trả lời chữ (thường là JSON). Test thay bằng mô hình giả.
pub trait MoHinhDoc: Send + Sync {
    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc>;
    /// Đọc cả file PDF ở `url` (public, `https://storage.googleapis.com/…`) trong 1 yêu cầu — mô hình tự tải file.
    fn doc_url(&self, _cau_lenh: &str, _url: &str) -> Result<String, LoiDoc> {
        Err(LoiDoc::TraLoi("Mô hình này không đọc thẳng file qua URL".into()))
    }
    /// Nhận PDF gửi kèm (thay ảnh trang).
    fn nhan_pdf(&self) -> bool {
        false
    }
    /// Chỉ đọc ảnh: file trên kho cũng phải tải về, gửi ảnh 1 trang (không gửi URL / PDF).
    fn chi_anh(&self) -> bool {
        false
    }
    /// Đọc 1 PDF gửi kèm (các trang cần đọc) trong 1 yêu cầu.
    fn doc_pdf(&self, _cau_lenh: &str, _pdf: &[u8]) -> Result<String, LoiDoc> {
        Err(LoiDoc::TraLoi("Mô hình này không nhận PDF gửi kèm".into()))
    }
    /// Bộ đọc OCR để đối chiếu kết quả từng file; `None` = không đối chiếu.
    fn bo_doc_ocr(&self) -> Option<&super::ocr_document_ai::BoDocOcr> {
        None
    }
    /// Xin thêm khung vùng giá trị từng trường trong câu trả lời (chỉ để tô khi rà soát).
    fn xin_khung(&self) -> bool {
        false
    }
}

/// `gs://bucket/khoá` của URL public Google Cloud Storage (Vertex đọc thẳng bucket); URL khác giữ nguyên.
pub fn uri_gcs(url: &str) -> String {
    match url.strip_prefix("https://storage.googleapis.com/") {
        // URL mã hoá từng đoạn (tên tiếng Việt, dấu cách…); gs:// dùng tên gốc của đối tượng
        Some(con) => format!("gs://{}", giai_ma_url(con)),
        None => url.to_string(),
    }
}

/// Giải mã `%XX` (UTF-8) của đường dẫn URL.
fn giai_ma_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut ra = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                ra.push(x);
                i += 3;
                continue;
            }
        }
        ra.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&ra).into_owned()
}

impl MoHinhDoc for KetNoi {
    fn bo_doc_ocr(&self) -> Option<&super::ocr_document_ai::BoDocOcr> {
        self.ocr.as_ref()
    }

    fn xin_khung(&self) -> bool {
        self.xin_khung
    }

    /// Chờ tới lượt theo nhịp gửi rồi mới gọi; bị 429 thì tự giảm nhịp.
    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        if !self.nhip.cho_luot() {
            return Err(LoiDoc::QuaTai { cho: None });
        }
        let kq = self.doc_ngay(cau_lenh, jpeg);
        if matches!(kq, Err(LoiDoc::QuaTai { .. })) {
            self.nhip.giam();
        }
        kq
    }

    fn doc_url(&self, cau_lenh: &str, url: &str) -> Result<String, LoiDoc> {
        if !self.nhip.cho_luot() {
            return Err(LoiDoc::QuaTai { cho: None });
        }
        let kq = self.doc_url_ngay(cau_lenh, url);
        if matches!(kq, Err(LoiDoc::QuaTai { .. })) {
            self.nhip.giam();
        }
        kq
    }

    /// Mọi dịch vụ nhận PDF gửi kèm; Gemini qua địa chỉ riêng (proxy kiểu OpenAI) thì không chắc → gửi ảnh.
    fn nhan_pdf(&self) -> bool {
        !self.chi_anh && (self.ncc != NhaCungCap::Gemini || self.vertex || self.cong_goc_ai_studio().is_some())
    }

    fn chi_anh(&self) -> bool {
        self.chi_anh
    }

    fn doc_pdf(&self, cau_lenh: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
        if !self.nhan_pdf() {
            return Err(LoiDoc::TraLoi("Mô hình này không nhận PDF gửi kèm".into()));
        }
        if !self.nhip.cho_luot() {
            return Err(LoiDoc::QuaTai { cho: None });
        }
        let kq = self.doc_pdf_ngay(cau_lenh, pdf);
        if matches!(kq, Err(LoiDoc::QuaTai { .. })) {
            self.nhip.giam();
        }
        kq
    }
}

impl KetNoi {
    fn doc_ngay(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        if self.vertex {
            return self.post_generate(self.than_vertex(cau_lenh, jpeg));
        }
        let b64 = super::anh::base64(jpeg);
        if self.ncc == NhaCungCap::Claude {
            let than = json!({
                "model": self.model, "max_tokens": self.max_tokens, "temperature": 0,
                "messages": [{ "role": "user", "content": [
                    { "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": b64 } },
                    { "type": "text", "text": cau_lenh },
                ]}],
            });
            return noi_dung_anthropic(&self.post("messages", &than)?);
        }
        self.post_chat(cau_lenh, json!({ "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{b64}") } }))
    }

    /// Gửi 1 PDF gửi kèm theo kiểu của từng nhà cung cấp (đã kiểm `nhan_pdf`).
    fn doc_pdf_ngay(&self, cau_lenh: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
        let than_g = || self.than_vertex_pdf(cau_lenh, pdf);
        if self.vertex {
            return self.post_generate(than_g());
        }
        // Khoá AI Studio: cổng kiểu OpenAI chỉ nhận ảnh → PDF đi cổng gốc `generateContent` (cùng thân như Vertex)
        if let Some(goc) = self.cong_goc_ai_studio() {
            let url = format!("{goc}/models/{}:generateContent", self.model.trim_start_matches("models/"));
            return self.goi_generate(than_g(), |t| {
                let rq = self.agent().post(&url).header("Content-Type", "application/json").header("x-goog-api-key", &self.khoa);
                let v = tra_loi(rq.send(t.to_string()))?;
                self.dem.cong(&v);
                Ok(v)
            });
        }
        let b64 = super::anh::base64(pdf);
        if self.ncc == NhaCungCap::Claude {
            let than = json!({
                "model": self.model, "max_tokens": self.max_tokens, "temperature": 0,
                "messages": [{ "role": "user", "content": [
                    { "type": "document", "source": { "type": "base64", "media_type": "application/pdf", "data": b64 } },
                    { "type": "text", "text": cau_lenh },
                ]}],
            });
            return noi_dung_anthropic(&self.post("messages", &than)?);
        }
        // OpenAI / OpenRouter / máy chủ tương thích: phần `file` kèm dữ liệu base64
        self.post_chat(cau_lenh, json!({ "type": "file", "file": { "filename": "van_ban.pdf", "file_data": format!("data:application/pdf;base64,{b64}") } }))
    }

    /// `chat/completions` kiểu OpenAI: câu lệnh + 1 phần dữ liệu (ảnh / file).
    fn post_chat(&self, cau_lenh: &str, phan: Value) -> Result<String, LoiDoc> {
        let mut than = json!({
            "model": self.model, "temperature": 0,
            "messages": [{ "role": "user", "content": [{ "type": "text", "text": cau_lenh }, phan] }],
        });
        // Model OpenAI đời mới chỉ nhận max_completion_tokens; các máy chủ tương thích khác dùng max_tokens
        let khoa_token = if self.ncc == NhaCungCap::ChatGpt { "max_completion_tokens" } else { "max_tokens" };
        than[khoa_token] = json!(self.max_tokens);
        match self.post("chat/completions", &than) {
            // Một số model (GPT-5, o-series) chỉ nhận temperature mặc định → gửi lại không có temperature
            Err(LoiDoc::May(400, e)) if e.contains("temperature") => {
                than.as_object_mut().map(|o| o.remove("temperature"));
                noi_dung_openai(&self.post("chat/completions", &than)?)
            }
            kq => noi_dung_openai(&kq?),
        }
    }
}

impl KetNoi {
    fn post(&self, duoi: &str, than: &Value) -> Result<Value, LoiDoc> {
        let rq = match self.sa()? {
            // Service account: endpoint theo project + vùng, token OAuth
            Some((token, du_an)) => {
                let vung = Some(self.vung.trim()).filter(|v| !v.is_empty()).unwrap_or("global");
                let may = if vung == "global" { "aiplatform.googleapis.com".to_string() } else { format!("{vung}-aiplatform.googleapis.com") };
                let url = format!("https://{may}/v1/projects/{du_an}/locations/{vung}/publishers/google/models/{duoi}");
                self.agent().post(&url).header("Content-Type", "application/json").header("Authorization", &format!("Bearer {token}"))
            }
            None => self.header(self.agent().post(&self.url(duoi)).header("Content-Type", "application/json")),
        };
        let v = tra_loi(rq.send(than.to_string()))?;
        self.dem.cong(&v);
        Ok(v)
    }

    /// Danh sách model dùng được (ô chọn Model, Kiểm tra kết nối): đã lọc bỏ model không đọc ảnh (embedding, âm thanh,
    /// tạo ảnh…), model gợi ý sẵn đứng đầu theo thứ tự ưu tiên, còn lại mới trước cũ.
    /// Vertex express mode không có API liệt kê: thử `countTokens` (miễn phí) song song cho từng model trong danh mục của
    /// trạm license + danh sách có sẵn + model đang chọn, bỏ model máy chủ báo 404 (đã ngừng / không có quyền).
    pub fn liet_ke_model(&self) -> Result<Vec<String>, LoiDoc> {
        if self.vertex {
            return self.model_vertex_con_dung();
        }
        let v = tra_loi(self.header(self.agent().get(&self.url("models"))).call())?;
        let ds = v["data"]
            .as_array()
            .or(v["models"].as_array())
            .map(|a| {
                a.iter()
                    .filter(|m| doc_duoc_anh(m))
                    .filter_map(|m| m["id"].as_str().or(m["name"].as_str()))
                    .map(|s| s.trim_start_matches("models/").to_string())
                    .filter(|id| model_hop_le(self.ncc, id))
                    .collect()
            })
            .unwrap_or_default();
        Ok(sap_xep_model(self.ncc, ds))
    }

    fn model_vertex_con_dung(&self) -> Result<Vec<String>, LoiDoc> {
        let mut ung_vien = uu_tien(self.ncc);
        if !self.model.is_empty() && !ung_vien.contains(&self.model) {
            ung_vien.insert(0, self.model.clone());
        }
        let than = json!({ "contents": [{ "role": "user", "parts": [{ "text": "OK" }] }] });
        let kq: Vec<(String, Result<Value, LoiDoc>)> = std::thread::scope(|s| {
            let viec: Vec<_> = ung_vien.iter().map(|m| { let than = &than; s.spawn(move || (m.clone(), self.post(&format!("{m}:countTokens"), than))) }).collect();
            viec.into_iter().filter_map(|v| v.join().ok()).collect()
        });
        if let Some((_, Err(e))) = kq.iter().find(|(_, r)| matches!(r, Err(LoiDoc::Khoa(_)))) {
            return Err(e.clone());
        }
        if !kq.iter().any(|(_, r)| r.is_ok()) {
            // Không model nào trả lời được: báo lỗi đầu tiên không phải 404 (mạng, quá tải…), không có thì báo hết model
            let loi = kq.into_iter().filter_map(|(_, r)| r.err()).find(|e| !matches!(e, LoiDoc::May(404, _)));
            return Err(loi.unwrap_or_else(|| LoiDoc::TraLoi("Không model Gemini nào trong danh sách còn dùng được với khoá này — gõ tên model mới vào ô Model".into())));
        }
        let con = kq.into_iter().filter(|(_, r)| !matches!(r, Err(LoiDoc::May(404, _)))).map(|(m, _)| m).collect();
        Ok(sap_xep_model(self.ncc, con))
    }
}

/// OpenRouter ghi rõ kiểu đầu vào của model: chỉ giữ model nhận ảnh. Máy chủ khác không ghi → giữ.
fn doc_duoc_anh(m: &Value) -> bool {
    m["architecture"]["input_modalities"].as_array().is_none_or(|a| a.iter().any(|x| x == "image"))
}

/// Bỏ model không dùng để đọc ảnh trang (danh sách GPT / Gemini trả về cả embedding, giọng nói, tạo ảnh, video…).
fn model_hop_le(ncc: NhaCungCap, id: &str) -> bool {
    let id = id.to_lowercase();
    let co = |ds: &[&str]| ds.iter().any(|x| id.contains(x));
    match ncc {
        NhaCungCap::Gemini => id.contains("gemini") && !co(&["embedding", "tts", "audio", "live", "-image", "imagen", "veo", "robotics", "computer-use"]),
        NhaCungCap::ChatGpt => {
            let ho = id.starts_with("gpt-") || id.starts_with("chatgpt") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()));
            ho && !id.starts_with("gpt-3.5") && !co(&["audio", "realtime", "tts", "transcribe", "search", "embedding", "image", "instruct", "codex", "moderation"])
        }
        _ => true,
    }
}

/// Model gợi ý theo thứ tự ưu tiên: danh mục trên trạm license (quản trị cập nhật khi có model mới / model ngừng), thêm
/// các model có sẵn trong app chưa có trong danh mục.
fn uu_tien(ncc: NhaCungCap) -> Vec<String> {
    let mut ds = crate::chung::tram::danh_muc_model(ncc.ma());
    for m in ncc.ds_model() {
        if !ds.iter().any(|d| d == m) {
            ds.push(m.to_string());
        }
    }
    ds
}

/// Model gợi ý (theo thứ tự ưu tiên) đứng đầu, còn lại xếp ngược tên (bản mới thường đứng trước).
fn sap_xep_model(ncc: NhaCungCap, mut ds: Vec<String>) -> Vec<String> {
    ds.sort();
    ds.dedup();
    let uu: Vec<String> = uu_tien(ncc).into_iter().filter(|m| ds.contains(m)).collect();
    let con: Vec<String> = ds.into_iter().rev().filter(|d| !uu.contains(d)).collect();
    uu.into_iter().chain(con).collect()
}

/// Kiểu khoá Gemini theo tiền tố: `AIza…` = khoá AI Studio / khoá API thường (`Some(false)`), `AQ.…` = khoá Vertex AI
/// gắn service account (`Some(true)`); tiền tố khác → không đoán.
pub fn khoa_vertex(khoa: &str) -> Option<bool> {
    let k = khoa.trim();
    if k.starts_with("AIza") {
        Some(false)
    } else if k.starts_with("AQ.") {
        Some(true)
    } else {
        None
    }
}

/// Model cần đổi sau khi lấy danh sách: model đang chọn trống hoặc không còn trên máy chủ (ngừng hoạt động) → model
/// đầu danh sách. `None` = giữ nguyên.
pub fn model_thay_the(hien: &str, ds: &[String]) -> Option<String> {
    let hien = hien.trim();
    if ds.is_empty() || (!hien.is_empty() && ds.iter().any(|m| m == hien)) {
        return None;
    }
    Some(ds[0].clone())
}

/// Mã HTTP → lỗi / JSON trả về.
pub(crate) fn tra_loi(kq: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, LoiDoc> {
    let mut ph = kq.map_err(|e| LoiDoc::Mang(e.to_string()))?;
    let ma = ph.status().as_u16();
    let cho = ph.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok()).map(Duration::from_secs);
    let than = ph.body_mut().read_to_string().map_err(|e| LoiDoc::Mang(e.to_string()))?;
    let v: Value = serde_json::from_str(&than).unwrap_or(Value::Null);
    let thong_bao = || {
        let m = v["error"]["message"].as_str().or(v["message"].as_str()).or(v["error"].as_str()).map(str::to_string);
        m.unwrap_or_else(|| than.chars().take(200).collect())
    };
    match ma {
        200..=299 if !v.is_null() => Ok(v),
        200..=299 => Err(LoiDoc::TraLoi("Máy chủ trả về không phải JSON".into())),
        401 | 403 => Err(LoiDoc::Khoa(thong_bao())),
        429 | 503 | 529 => Err(LoiDoc::QuaTai { cho }),
        400 | 422 if thong_bao().to_lowercase().contains("image") => Err(LoiDoc::AnhKhongNhan(thong_bao())),
        _ => Err(LoiDoc::May(ma, thong_bao())),
    }
}

fn noi_dung_openai(v: &Value) -> Result<String, LoiDoc> {
    let c = &v["choices"][0];
    let nd = &c["message"]["content"];
    let s = match nd {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(""),
        _ => String::new(),
    };
    het_token(s, c["finish_reason"].as_str() == Some("length"))
}

/// Trả lời Responses API (OpenAI): ghép mọi đoạn `output_text`.
fn noi_dung_responses(v: &Value) -> Result<String, LoiDoc> {
    let s = v["output"]
        .as_array()
        .map(|a| a.iter().filter_map(|o| o["content"].as_array()).flatten().filter(|p| p["type"] == "output_text").filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(""))
        .unwrap_or_default();
    het_token(s, v["incomplete_details"]["reason"].as_str() == Some("max_output_tokens"))
}

/// Chữ trả lời của `generateContent`; logprobs (nếu có) để lại cho luồng này lấy bằng `lay_logprobs_luong`.
pub(crate) fn noi_dung_vertex(v: &Value) -> Result<String, LoiDoc> {
    let c = &v["candidates"][0];
    let s = c["content"]["parts"].as_array().map(|a| a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
    LOGPROBS_LUONG.with(|l| *l.borrow_mut() = super::diem_tin_cay::doc_logprobs(v));
    het_token(s, c["finishReason"].as_str() == Some("MAX_TOKENS"))
}

fn noi_dung_anthropic(v: &Value) -> Result<String, LoiDoc> {
    let s = v["content"].as_array().map(|a| a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
    het_token(s, v["stop_reason"].as_str() == Some("max_tokens"))
}

fn het_token(s: String, het: bool) -> Result<String, LoiDoc> {
    if !s.trim().is_empty() {
        Ok(s)
    } else if het {
        Err(LoiDoc::TraLoi("Mô hình dùng hết số token tối đa trước khi trả lời — tăng Số token tối đa trong Cấu hình".into()))
    } else {
        Err(LoiDoc::TraLoi("Mô hình không trả nội dung".into()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::mpsc;

    /// Máy chủ HTTP giả: trả lần lượt các phản hồi (mã, header, thân), gửi lại nội dung mỗi yêu cầu nhận được.
    pub(crate) fn may_chu_gia(phan_hoi: Vec<(u16, Vec<(&'static str, &'static str)>, String)>) -> (String, mpsc::Receiver<String>) {
        let nghe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let dia_chi = format!("http://{}/v1", nghe.local_addr().unwrap());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            for (ma, header, than) in phan_hoi {
                let Ok((mut k, _)) = nghe.accept() else { return };
                let mut r = BufReader::new(k.try_clone().unwrap());
                let (mut yc, mut dai) = (String::new(), 0usize);
                loop {
                    let mut dong = String::new();
                    if r.read_line(&mut dong).unwrap_or(0) == 0 || dong == "\r\n" {
                        break;
                    }
                    if let Some(v) = dong.to_lowercase().strip_prefix("content-length:") {
                        dai = v.trim().parse().unwrap_or(0);
                    }
                    yc += &dong;
                }
                let mut b = vec![0; dai];
                r.read_exact(&mut b).unwrap();
                yc += "\r\n";
                yc += &String::from_utf8_lossy(&b);
                let _ = gui.send(yc);
                let them: String = header.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
                let _ = write!(k, "HTTP/1.1 {ma} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{them}\r\n{than}", than.len());
            }
        });
        (dia_chi, nhan)
    }

    fn openai_ok(noi_dung: &str) -> String {
        json!({ "choices": [{ "message": { "content": noi_dung }, "finish_reason": "stop" }] }).to_string()
    }

    #[test]
    fn noi_bo_gui_1_anh_khong_khoa() {
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], openai_ok("{\"a\":\"1\"}"))]);
        let kn = KetNoi::moi(NhaCungCap::NoiBo, &dc, "", "5CD-AI/Vintern-1B-v3_5");
        assert_eq!(kn.doc("Câu lệnh", &[0xFF, 0xD8, 1]).unwrap(), "{\"a\":\"1\"}");
        let yc = nhan.recv().unwrap();
        assert!(yc.starts_with("POST /v1/chat/completions"));
        assert!(!yc.to_lowercase().contains("authorization:"), "không khoá → không gửi Authorization");
        let than: Value = serde_json::from_str(&yc[yc.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        let nd = than["messages"][0]["content"].as_array().unwrap();
        assert_eq!(nd.iter().filter(|p| p["type"] == "image_url").count(), 1);
        assert!(nd[1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/jpeg;base64,/9gB"));
        assert_eq!(than["temperature"], 0);
        assert_eq!(than["max_tokens"], 1024, "mô hình nội bộ nhỏ: mặc định 1024 token (ngữ cảnh 8192)");
    }

    #[test]
    fn claude_dung_giao_thuc_anthropic() {
        let tl = json!({ "content": [{ "type": "text", "text": "{\"b\":\"2\"}" }], "stop_reason": "end_turn" }).to_string();
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], tl)]);
        let kn = KetNoi::moi(NhaCungCap::Claude, &dc, "khoa-thu", "claude-haiku-4-5");
        assert_eq!(kn.doc("CL", &[1, 2]).unwrap(), "{\"b\":\"2\"}");
        let yc = nhan.recv().unwrap();
        assert!(yc.starts_with("POST /v1/messages"));
        assert!(yc.contains("x-api-key: khoa-thu") && yc.contains("anthropic-version: 2023-06-01"));
        assert!(yc.contains("\"media_type\":\"image/jpeg\""));
    }

    #[test]
    fn chatgpt_bo_temperature_khi_model_khong_nhan() {
        let loi = json!({ "error": { "message": "Unsupported value: 'temperature' does not support 0" } }).to_string();
        let (dc, nhan) = may_chu_gia(vec![(400, vec![], loi), (200, vec![], openai_ok("ok"))]);
        let kn = KetNoi::moi(NhaCungCap::ChatGpt, &dc, "k", "gpt-5-mini");
        assert_eq!(kn.doc("CL", &[1]).unwrap(), "ok");
        let (y1, y2) = (nhan.recv().unwrap(), nhan.recv().unwrap());
        assert!(y1.to_lowercase().contains("authorization: bearer k") && y1.contains("max_completion_tokens") && y1.contains("temperature"));
        assert!(!y2.contains("temperature"));
    }

    #[test]
    fn ma_loi_thanh_loai_loi() {
        let (dc, _n) = may_chu_gia(vec![
            (401, vec![], json!({ "error": { "message": "API key not valid" } }).to_string()),
            (429, vec![("Retry-After", "7")], "{}".into()),
            (400, vec![], json!({ "object": "error", "message": "At most 1 image(s) may be provided in one request." }).to_string()),
            (500, vec![], "lỗi máy".into()),
            (200, vec![], json!({ "choices": [{ "message": { "content": "" }, "finish_reason": "length" }] }).to_string()),
        ]);
        let kn = KetNoi::moi(NhaCungCap::Gemini, &dc, "k", "gemini-2.5-flash");
        assert_eq!(kn.doc("", &[]), Err(LoiDoc::Khoa("API key not valid".into())));
        assert_eq!(kn.doc("", &[]), Err(LoiDoc::QuaTai { cho: Some(Duration::from_secs(7)) }));
        assert!(matches!(kn.doc("", &[]), Err(LoiDoc::AnhKhongNhan(e)) if e.contains("At most 1 image")));
        assert_eq!(kn.doc("", &[]), Err(LoiDoc::May(500, "lỗi máy".into())));
        assert!(matches!(kn.doc("", &[]), Err(LoiDoc::TraLoi(e)) if e.contains("token")));
    }

    #[test]
    fn liet_ke_model_bo_tien_to_gemini() {
        let ds = json!({ "data": [{ "id": "models/gemini-2.5-flash" }, { "id": "models/gemini-2.5-pro" }] }).to_string();
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], ds)]);
        let kn = KetNoi::moi(NhaCungCap::Gemini, &dc, "k", "");
        assert_eq!(kn.liet_ke_model().unwrap(), ["gemini-2.5-flash", "gemini-2.5-pro"]);
        assert!(nhan.recv().unwrap().starts_with("GET /v1/models"));
    }

    #[test]
    fn tat_suy_nghi_theo_doi_gemini() {
        let cau_hinh = |m: &str| {
            let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "k", m);
            kn.tat_suy_nghi = true;
            kn.cau_hinh_vertex()["thinkingConfig"].clone()
        };
        assert_eq!(cau_hinh("gemini-2.5-flash"), json!({ "thinkingBudget": 0 }));
        assert_eq!(cau_hinh("gemini-2.5-pro"), json!({ "thinkingBudget": 128 }), "2.5 Pro không tắt hẳn được");
        assert_eq!(cau_hinh("gemini-3.7-flash"), json!({ "thinkingLevel": "LOW" }));
    }

    #[test]
    fn gemini_vertex_generate_content_khoa_trong_header() {
        let tl = json!({ "candidates": [{ "content": { "parts": [{ "text": "{\"a\":\"1\"}" }] }, "finishReason": "STOP" }] }).to_string();
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], tl)]);
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "khoa-vertex", "gemini-2.5-flash").vertex();
        kn.dia_chi = format!("{dc}/publishers/google/models");
        assert_eq!(kn.doc("CL", &[1, 2]).unwrap(), "{\"a\":\"1\"}");
        let yc = nhan.recv().unwrap();
        assert!(yc.starts_with("POST /v1/publishers/google/models/gemini-2.5-flash:generateContent "), "{yc}");
        assert!(yc.to_lowercase().contains("x-goog-api-key: khoa-vertex") && !yc.contains("key=khoa"), "khoá trong header, không trong URL");
        assert!(yc.contains("\"inline_data\"") && yc.contains("\"maxOutputTokens\":8192"));
        assert!(yc.contains("\"threshold\":\"OFF\"") && yc.contains("HARM_CATEGORY_HARASSMENT"), "tắt bộ lọc an toàn");
        assert!(!yc.contains("thinkingConfig"), "Gemini 2.x không nhận thinkingLevel");
        for (m, co) in [("gemini-1.5-flash", false), ("gemini-2.0-flash", false), ("gemini-3.5-flash", true), ("gemini-3.8-flash", true)] {
            assert_eq!(KetNoi::moi(NhaCungCap::Gemini, "", "k", m).cau_hinh_vertex().get("thinkingConfig").is_some(), co, "{m}");
        }
        assert!(!format!("{kn:?}").contains("khoa-vertex"), "Debug không in khoá");
        // Gemini thế hệ mới (vd gemini-4-argon): suy luận MEDIUM như mẫu Vertex AI Studio
        let kn4 = KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-4-argon").vertex();
        assert_eq!(kn4.cau_hinh_vertex()["thinkingConfig"]["thinkingLevel"], "MEDIUM");
        assert_eq!(kn4.dia_chi, DIA_CHI_VERTEX);
        assert_eq!(KetNoi::moi(NhaCungCap::Gemini, "https://proxy.example/m", "k", "x").vertex().dia_chi, "https://proxy.example/m", "địa chỉ tự nhập giữ nguyên");
        assert_eq!(NhaCungCap::Gemini.ds_model()[0], "gemini-3.7-flash", "model mặc định");
    }

    #[test]
    fn gemini_xin_logprobs_va_goi_lai_khong_xin_khi_model_khong_nhan() {
        let tl = json!({ "candidates": [{ "content": { "parts": [{ "text": "{}" }] }, "finishReason": "STOP",
            "logprobsResult": { "chosenCandidates": [{ "token": "{}", "logProbability": -0.01 }], "topCandidates": [] } }] }).to_string();
        let loi = json!({ "error": { "message": "Logprobs is not supported for this model" } }).to_string();
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], tl.clone()), (400, vec![], loi), (200, vec![], tl.clone()), (200, vec![], tl)]);
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-2.5-flash").vertex();
        kn.dia_chi = format!("{dc}/publishers/google/models");
        assert_eq!(kn.doc("CL", &[1]).unwrap(), "{}");
        let lp = lay_logprobs_luong().unwrap();
        assert_eq!(lp[0].token, "{}");
        assert!(lay_logprobs_luong().is_none(), "lấy 1 lần");
        let y1 = nhan.recv().unwrap();
        assert!(y1.contains("\"responseLogprobs\":true") && y1.contains("\"logprobs\":5"), "phải có cả hai");
        // Model không nhận logprobs: gọi lại không xin, lần sau không xin nữa (bản sao dùng chung cờ)
        assert_eq!(kn.doc("CL", &[1]).unwrap(), "{}");
        let (_, y3) = (nhan.recv().unwrap(), nhan.recv().unwrap());
        assert!(!y3.contains("responseLogprobs"));
        assert_eq!(kn.clone().doc("CL", &[1]).unwrap(), "{}");
        assert!(!nhan.recv().unwrap().contains("logprobs"));
        // Gemini 3.x / 4.x không hỗ trợ logprobs: không xin
        let (dc, nhan) = may_chu_gia(vec![(200, vec![], json!({ "candidates": [{ "content": { "parts": [{ "text": "x" }] } }] }).to_string())]);
        let mut k3 = KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-3.7-flash").vertex();
        k3.dia_chi = format!("{dc}/publishers/google/models");
        assert!(!k3.co_logprobs() && !kn.co_logprobs() && KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-2.5-flash").co_logprobs());
        k3.doc("CL", &[1]).unwrap();
        assert!(!nhan.recv().unwrap().contains("logprobs"));
        // Nhà cung cấp kiểu OpenAI: không có logprobs
        lay_logprobs_luong();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], openai_ok("x"))]);
        KetNoi::moi(NhaCungCap::NoiBo, &dc, "", "m").doc("", &[1]).unwrap();
        assert!(lay_logprobs_luong().is_none());
    }

    #[test]
    fn liet_ke_model_loc_model_khong_doc_anh_va_xep_goi_y_truoc() {
        let ds = json!({ "data": [{ "id": "gpt-4o" }, { "id": "text-embedding-3-small" }, { "id": "gpt-4o-audio-preview" }, { "id": "gpt-4.1-mini" }, { "id": "o4-mini" }, { "id": "dall-e-3" }, { "id": "gpt-6" }] }).to_string();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], ds)]);
        assert_eq!(KetNoi::moi(NhaCungCap::ChatGpt, &dc, "k", "").liet_ke_model().unwrap(), ["gpt-4.1-mini", "gpt-4o", "o4-mini", "gpt-6"]);
        let ds = json!({ "data": [{ "id": "a/chu", "architecture": { "input_modalities": ["text"] } }, { "id": "b/anh", "architecture": { "input_modalities": ["text", "image"] } }] }).to_string();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], ds)]);
        assert_eq!(KetNoi::moi(NhaCungCap::OpenRouter, &dc, "k", "").liet_ke_model().unwrap(), ["b/anh"]);
    }

    #[test]
    fn vertex_bo_model_404_bao_loi_khoa() {
        let n = NhaCungCap::Gemini.ds_model().len() + 1;
        // Model đang chọn đã ngừng (404), các model gợi ý còn
        let mut ph: Vec<_> = (0..n).map(|_| (200, vec![], json!({ "totalTokens": 1 }).to_string())).collect();
        ph[0] = (404, vec![], json!({ "error": { "message": "Publisher Model was not found" } }).to_string());
        let (dc, nhan) = may_chu_gia(ph);
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-1.0-cu").vertex();
        kn.dia_chi = format!("{dc}/publishers/google/models");
        // Yêu cầu chạy song song: không biết model nào nhận 404 → chỉ kiểm tổng
        let ds = kn.liet_ke_model().unwrap();
        assert_eq!(ds.len(), n - 1);
        let yc: Vec<String> = (0..n).map(|_| nhan.recv().unwrap()).collect();
        assert!(yc.iter().all(|y| y.contains(":countTokens ")));
        let (dc, _n) = may_chu_gia((0..n).map(|_| (403, vec![], json!({ "error": { "message": "denied" } }).to_string())).collect());
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "k", "").vertex();
        kn.dia_chi = format!("{dc}/publishers/google/models");
        assert_eq!(kn.liet_ke_model(), Err(LoiDoc::Khoa("denied".into())));
    }

    #[test]
    fn dem_token_vao_ra_theo_tung_giao_thuc() {
        let oa = json!({ "choices": [{ "message": { "content": "x" }, "finish_reason": "stop" }], "usage": { "prompt_tokens": 100, "completion_tokens": 20 } }).to_string();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], oa.clone()), (200, vec![], oa)]);
        let kn = KetNoi::moi(NhaCungCap::NoiBo, &dc, "", "m");
        let ban_sao = kn.clone();
        kn.doc("", &[1]).unwrap();
        ban_sao.doc("", &[1]).unwrap();
        assert_eq!(kn.dem.doc(), (200, 40, 2), "bản sao kết nối dùng chung bộ đếm");
        let vx = json!({ "candidates": [{ "content": { "parts": [{ "text": "x" }] } }], "usageMetadata": { "promptTokenCount": 300, "candidatesTokenCount": 30, "thoughtsTokenCount": 70 } }).to_string();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], vx)]);
        let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "k", "gemini-2.5-flash").vertex();
        kn.dia_chi = format!("{dc}/publishers/google/models");
        kn.doc("", &[1]).unwrap();
        assert_eq!(kn.dem.doc(), (300, 100, 1), "token suy luận tính vào token ra");
        let cl = json!({ "content": [{ "type": "text", "text": "x" }], "usage": { "input_tokens": 50, "output_tokens": 5 } }).to_string();
        let (dc, _n) = may_chu_gia(vec![(200, vec![], cl)]);
        let kn = KetNoi::moi(NhaCungCap::Claude, &dc, "k", "m");
        kn.doc("", &[1]).unwrap();
        assert_eq!(kn.dem.doc(), (50, 5, 1));
    }

    #[test]
    fn nhip_goi_cach_deu_va_giam_khi_qua_tai() {
        let nhip = NhipGoi::moi(600); // 0,1 s / yêu cầu
        let t = Instant::now();
        for _ in 0..4 {
            assert!(nhip.cho_luot());
        }
        assert!(t.elapsed() >= Duration::from_millis(290), "4 yêu cầu cách đều 0,1 s: {:?}", t.elapsed());
        nhip.giam();
        assert_eq!(nhip.yeu_cau_phut(), 480);
        nhip.giam();
        assert_eq!(nhip.yeu_cau_phut(), 480, "429 về sát nhau chỉ hạ 1 lần");
        assert_eq!(nhip.so_lan_ha(), 1);
        let ko = NhipGoi::moi(0);
        for _ in 0..10 {
            assert!(ko.cho_luot());
        }
        ko.giam();
        assert_eq!(ko.yeu_cau_phut(), 8, "chưa giới hạn: lấy 80% nhịp thật của phút vừa qua");
        let mot = NhipGoi::moi(1);
        mot.giam();
        assert_eq!(mot.yeu_cau_phut(), 1);
        let cham = NhipGoi::moi(1);
        assert!(cham.cho_luot());
        cham.huy();
        assert!(!cham.cho_luot(), "bấm Dừng thì thôi chờ lượt");
    }

    #[test]
    fn nhan_kieu_khoa_gemini_theo_tien_to() {
        assert_eq!(khoa_vertex(" AIzaSyX "), Some(false));
        assert_eq!(khoa_vertex("AQ.Ab8RN6"), Some(true));
        assert_eq!(khoa_vertex("khac"), None);
    }

    #[test]
    fn doi_model_khi_khong_con_tren_may_chu() {
        let ds = vec!["a".to_string(), "b".to_string()];
        assert_eq!(model_thay_the("b", &ds), None);
        assert_eq!(model_thay_the("cu", &ds).as_deref(), Some("a"));
        assert_eq!(model_thay_the("", &ds).as_deref(), Some("a"));
        assert_eq!(model_thay_the("cu", &[]), None, "máy chủ không trả danh sách: giữ model đã gõ");
    }

    #[test]
    fn khong_theo_chuyen_huong() {
        let (dc, _n) = may_chu_gia(vec![(302, vec![("Location", "http://127.0.0.1:9/khac")], "{}".into())]);
        let kn = KetNoi::moi(NhaCungCap::Claude, &dc, "k", "m");
        assert!(matches!(kn.doc("", &[]), Err(LoiDoc::May(302, _))), "redirect không được theo (sẽ mang x-api-key sang host khác)");
    }

    #[test]
    fn khong_ket_noi_duoc() {
        let mut kn = KetNoi::moi(NhaCungCap::NoiBo, "http://127.0.0.1:9/v1", "", "m");
        kn.cho_toi_da = Duration::from_secs(2);
        assert!(matches!(kn.doc("", &[]), Err(LoiDoc::Mang(_))));
    }

    #[test]
    fn dia_chi_mac_dinh_dich_vu_dam_may() {
        assert_eq!(KetNoi::moi(NhaCungCap::Gemini, "", "k", "m").dia_chi, "https://generativelanguage.googleapis.com/v1beta/openai");
        // Khoá AI Studio qua địa chỉ mặc định: gửi được PDF (cổng gốc); chưa có khoá / nhà cung cấp khác thì không
        let ai = KetNoi::moi(NhaCungCap::Gemini, "", "AIzaX", "gemini-2.5-flash");
        assert!(ai.nhan_pdf());
        assert_eq!(ai.cong_goc_ai_studio().as_deref(), Some("https://generativelanguage.googleapis.com/v1beta"));
        assert!(!KetNoi::moi(NhaCungCap::Gemini, "https://proxy.local/v1", "k", "m").nhan_pdf(), "proxy Gemini: gửi ảnh");
        for n in [NhaCungCap::Claude, NhaCungCap::ChatGpt, NhaCungCap::OpenRouter, NhaCungCap::NoiBo] {
            assert!(KetNoi::moi(n, "", "k", "m").nhan_pdf(), "{n:?} nhận PDF");
        }
        let mut gpu = KetNoi::moi(NhaCungCap::NoiBo, "http://10.0.0.1:8000/v1", "", "5CD-AI/Vintern-1B-v3_5");
        gpu.chi_anh = true;
        assert!(!gpu.nhan_pdf() && gpu.chi_anh(), "mô hình chỉ đọc ảnh");
        assert_eq!(KetNoi::moi(NhaCungCap::NoiBo, " http://may:8001/v1/ ", "", "m").url("models"), "http://may:8001/v1/models");
    }
}
