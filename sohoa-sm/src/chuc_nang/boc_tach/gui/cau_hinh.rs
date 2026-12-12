//! Cấu hình › Bóc tách (prototype `#cau-hinh-boc-tach`, `-gemini`, `-nguon`): sơ đồ luồng Nguồn văn bản → Mô hình đọc
//! → Ghi kết quả là thanh chuyển mục; Mô hình đọc = 3 bước (chọn nhà cung cấp · địa chỉ / khoá · model + kiểm tra).

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::boc_tach::core::mo_hinh::{LuaChon, NhaCungCap};
use crate::chung::cau_hinh::{CachGhiSheet, CauHinh, CauHinhBocTach, MoHinhBocTach, CANH_KHOANG, CHO_KHOANG, DPI_KHOANG, JPEG_KHOANG, SONG_SONG_KHOANG, TOKEN_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_MO, CHU_PHU, DO, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::chuc_nang::cau_hinh::gui as gc;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::khung_hop as kh;

mod hop_profile;
mod kiem_tra_profile;
mod nguon;
mod profile;

/// Cao nút bước.
fn cao_buoc() -> f32 { chu_de::khung(46.0) }
const NEN_CHON: Color32 = Color32::from_rgb(0xEE, 0xF5, 0xFE);
const NAU: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
/// Khoá Apps Script nằm cùng kho khoá API (URL Web app ghi được vào Sheet nên coi như bí mật).
pub const KHOA_APPS_SCRIPT: &str = "apps_script";
/// Mã bí mật chung với script Apps Script (chống người có URL ghi bừa vào Sheet).
pub const KHOA_APPS_SCRIPT_BI_MAT: &str = "apps_script_bi_mat";
/// Script mẫu cho cách ghi Apps Script (nút "Chép script mẫu").
pub(crate) const SCRIPT_MAU: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/apps-script-mau/boc_tach.gs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muc {
    Nguon,
    MoHinh,
    Ghi,
}

type KetQuaKiemTra = Result<(Vec<String>, Duration), String>;
type DsBucket = Vec<(String, Result<Vec<String>, String>)>;

pub struct TabBocTach {
    pub muc: Muc,
    /// Hộp đặt thư mục Drive mặc định (thẻ Cấu hình mặc định).
    hop_drive: Option<crate::giao_dien::kho_dam_may::thu_muc_drive::HopDrive>,
    /// Nhà cung cấp đang sửa ở bước 1.
    pub ncc: NhaCungCap,
    /// Đang sửa ô "Gemini theo lô" (cùng `ncc` = Gemini).
    pub lo: bool,
    nang_cao: bool,
    dang_kiem_tra: Option<(NhaCungCap, mpsc::Receiver<KetQuaKiemTra>)>,
    kq_kiem_tra: HashMap<NhaCungCap, Result<(usize, Duration), String>>,
    ds_model: HashMap<NhaCungCap, Vec<String>>,
    /// Lần kiểm tra gần nhất của mỗi nhà cung cấp ứng với (địa chỉ, khoá, kiểu khoá) nào: đổi thì tự kiểm tra lại.
    da_thu: HashMap<NhaCungCap, u64>,
    /// Vừa đổi địa chỉ / khoá: chờ người dùng gõ xong (nhà cung cấp, dấu, lúc đổi) rồi mới tự kiểm tra.
    cho_tu_thu: Option<(NhaCungCap, u64, Instant)>,
    /// Model đang chọn không còn trên máy chủ, đã tự đổi: (model cũ, model mới).
    doi_model: HashMap<NhaCungCap, (String, String)>,
    /// (đường dẫn file khoá service account, email đọc được trong file).
    email_sa: (String, Option<String>),
    ghi_thu: Option<mpsc::Receiver<Result<String, String>>>,
    kq_ghi_thu: Option<Result<String, String>>,
    /// Nút "Test kết nối" của lô (Gemini gọi theo lô): đang chạy / kết quả.
    kiem_lo: Option<mpsc::Receiver<Result<String, String>>>,
    kq_kiem_lo: Option<Result<String, String>>,
    /// Danh sách bucket cho lô: đang lấy / (nhóm "Khoá JSON · project", "Kho …") → bucket hoặc lỗi.
    ds_bucket: Option<mpsc::Receiver<DsBucket>>,
    kq_bucket: Option<DsBucket>,
    da_chep_script: bool,
    /// Bấm "Quản lý kho đám mây…": trang Cấu hình chuyển sang mục Kho đám mây (lấy bằng `take`).
    pub sang_kho: bool,
    /// Kho bí mật của hệ điều hành (nạp lần đầu dùng): khoá của kho khi duyệt chọn nơi đẩy kết quả.
    kho_bi_mat: Option<std::sync::Arc<dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat>>,
    /// Hộp "Chọn nơi lưu" của mục Ghi kết quả đang mở.
    hop_noi_ket_qua: Option<crate::giao_dien::kho_dam_may::duyet::HopDuyet>,
    /// Bảng profile (dòng hỏi xoá) + popup thêm / sửa profile đang mở.
    ds_profile: profile::TrangThaiDs,
    hop_profile: Option<hop_profile::HopProfile>,
}

/// Mặc định tab Bóc tách: chỉ phần Nâng cao (ảnh gửi đi, token, song song, chờ); giữ nhà cung cấp, model, Sheet, lựa chọn gần nhất.
pub fn mac_dinh(c: &CauHinh) -> CauHinh {
    let md = CauHinhBocTach::default();
    let mut b = CauHinhBocTach { dpi: md.dpi, canh_toi_da: md.canh_toi_da, jpeg: md.jpeg, nang_cao: md.nang_cao, mau_ten_excel: md.mau_ten_excel.clone(), ..c.boc_tach.clone() };
    for n in NhaCungCap::TAT_CA {
        let m = b.mo_hinh_mut(n);
        let d = MoHinhBocTach::mac_dinh(n);
        (m.song_song, m.cho_s, m.max_tokens) = (d.song_song, d.cho_s, d.max_tokens);
    }
    CauHinh { boc_tach: b, ..c.clone() }
}

/// "Máy chủ nội bộ · qwen2.5-vl-7b" / "Gemini theo lô · gemini-3.7-flash" cho ô Mô hình đọc của sơ đồ luồng / ô chọn ở
/// màn chính.
pub fn ten_mo_hinh(ch: &CauHinhBocTach, c: LuaChon) -> String {
    let ten = if c.ncc == NhaCungCap::NoiBo { "Máy chủ nội bộ" } else { c.ten() };
    let m = if c.lo { ch.model_lo() } else { ch.mo_hinh(c.ncc).model.clone() };
    if m.is_empty() { ten.into() } else { format!("{ten} · {m}") }
}

/// Các hãng gộp trong ô "API khác" của thẻ Chọn nhà cung cấp.
const NHOM_KHAC: [NhaCungCap; 3] = [NhaCungCap::Claude, NhaCungCap::ChatGpt, NhaCungCap::OpenRouter];

fn icon_ncc(n: NhaCungCap) -> BieuTuong {
    match n {
        NhaCungCap::NoiBo => BieuTuong::MayChu,
        NhaCungCap::ChatGpt => BieuTuong::NccOpenAi,
        NhaCungCap::Gemini => BieuTuong::NccGemini,
        NhaCungCap::Claude => BieuTuong::NccClaude,
        NhaCungCap::OpenRouter => BieuTuong::NccOpenRouter,
    }
}

fn khoa_cua(khoa: &BTreeMap<String, String>, n: NhaCungCap) -> &str {
    khoa.get(n.ma()).map_or("", String::as_str)
}

impl TabBocTach {
    pub fn moi(ch: &CauHinhBocTach) -> Self {
        Self {
            muc: Muc::MoHinh,
            hop_drive: None,
            ncc: ch.mac_dinh.unwrap_or(NhaCungCap::NoiBo),
            lo: ch.mac_dinh == Some(NhaCungCap::Gemini) && ch.mac_dinh_lo,
            nang_cao: false,
            dang_kiem_tra: None,
            kq_kiem_tra: HashMap::new(),
            ds_model: HashMap::new(),
            da_thu: HashMap::new(),
            cho_tu_thu: None,
            doi_model: HashMap::new(),
            email_sa: (String::new(), None),
            ghi_thu: None,
            kq_ghi_thu: None,
            kiem_lo: None,
            kq_kiem_lo: None,
            ds_bucket: None,
            kq_bucket: None,
            da_chep_script: false,
            sang_kho: false,
            kho_bi_mat: None,
            hop_noi_ket_qua: None,
            ds_profile: Default::default(),
            hop_profile: None,
        }
    }

    /// Mở sẵn popup sửa profile thứ `i` ở bước `buoc` (1–3) — dùng khi chụp ảnh đối chiếu.
    #[cfg(test)]
    pub fn mo_profile_thu(&mut self, ch: &CauHinhBocTach, i: usize, buoc: u8) {
        let mut h = hop_profile::HopProfile::sua(&ch.ds_profile[i]);
        h.dat_buoc(buoc);
        self.hop_profile = Some(h);
    }

    /// Như `mo_profile_thu`, mở sẵn cả ô Nâng cao của nguồn / mô hình đầu tiên.
    #[cfg(test)]
    pub fn mo_profile_mo_rong(&mut self, ch: &CauHinhBocTach, i: usize, buoc: u8) {
        let mut h = hop_profile::HopProfile::sua(&ch.ds_profile[i]);
        h.dat_buoc(buoc);
        h.mo_nang_cao_thu();
        self.hop_profile = Some(h);
    }

    #[cfg(test)]
    pub fn mo_nang_cao(&mut self) {
        self.nang_cao = true;
    }

    /// Thân tab trong cột nội dung: 3 nút bước rồi các thẻ của bước đang chọn.
    pub fn ve(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        profile::ve(ui, &mut self.ds_profile, &mut self.hop_profile, ch, khoa);
        ui.add_space(gc::KHE_THE);
        profile::ve_nang_cao(ui, ch, &mut self.hop_drive);
    }

    /// 3 nút bước rộng đều nối mũi tên; nút là chuyển mục, dòng phụ tóm tắt lựa chọn.
    fn so_do(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        let mo_hinh = match ch.lua_chon_mac_dinh().filter(|c| ch.da_cai_chon(*c, khoa_cua(khoa, c.ncc))) {
            Some(c) => ten_mo_hinh(ch, c),
            None => "Chưa chọn mô hình mặc định".into(),
        };
        let ghi = if ch.ghi_sheet || !ch.sheet_link.trim().is_empty() { "Excel + Google Sheet" } else { "Excel" };
        let o = [(Muc::Nguon, BieuTuong::ThuMuc, "Nguồn văn bản", nguon::tom_tat(ch)), (Muc::MoHinh, BieuTuong::MoHinhDoc, "Mô hình đọc", mo_hinh), (Muc::Ghi, BieuTuong::BangKetQua, "Ghi kết quả", ghi.into())];
        let mui = 24.0;
        let rong = (ui.available_width() - 2.0 * mui) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (muc, icon, ten, phu)) in o.into_iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(mui, cao_buoc()), Sense::hover());
                    let (a, b) = (egui::pos2(r.left() + 7.0, r.center().y), egui::pos2(r.right() - 7.0, r.center().y));
                    ui.painter().line_segment([a, b], Stroke::new(1.0, VIEN));
                    ui.painter().add(egui::Shape::convex_polygon(vec![b, b + egui::vec2(-5.0, -3.5), b + egui::vec2(-5.0, 3.5)], VIEN, Stroke::NONE));
                }
                let (r, p) = ui.allocate_exact_size(egui::vec2(rong, cao_buoc()), Sense::click());
                let chon = self.muc == muc;
                o_chon(ui, r, &p, chon, true, 6);
                bt::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.left() + 26.0, r.center().y), egui::vec2(20.0, 20.0)), icon, CHU);
                hai_dong(ui, egui::pos2(r.left() + 48.0, r.top() + 9.0), r.width() - 58.0, ten, &phu, false, 13.0);
                p.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, ten));
                if p.clicked() {
                    self.muc = muc;
                }
            }
        });
    }

    fn muc_mo_hinh(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        let n = self.ncc;
        let dang = LuaChon { ncc: n, lo: self.lo && n == NhaCungCap::Gemini };
        // Thẻ 1: 4 ô 1 hàng (Gemini 2 ô: gửi luôn / theo lô; Claude / GPT / OpenRouter gộp ô API khác); tiêu đề có Xoá · ★ Mặc định / Đặt làm mặc định (áp sau khi vẽ thẻ)
        let (mut dat_mac_dinh, mut xoa) = (false, false);
        let la_mac_dinh = ch.lua_chon_mac_dinh() == Some(dang);
        gc::the_tuy_bien(
            ui,
            |ui| {
                buoc(ui, 1, "Chọn nhà cung cấp");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    // ★ của ô mặc định vẽ ở góc phải trên của ô đó (thân thẻ); tiêu đề chỉ ghi chữ
                    if la_mac_dinh {
                        ui.label(RichText::new("Mặc định").size(chu_de::co(12.0)).color(NAU));
                    } else if lien_ket(ui, "Đặt làm mặc định", VIEN_TAB_CHON).on_hover_text("Chọn sẵn mô hình này ở màn Bóc tách").clicked() {
                        dat_mac_dinh = true;
                    }
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if lien_ket(ui, "Xoá", DO).on_hover_text(if dang.lo { "Xoá model, file khoá, bucket, vùng đã khai cho lô" } else { "Xoá địa chỉ, khoá, model đã khai của nhà cung cấp này" }).clicked() {
                        xoa = true;
                    }
                });
            },
            |ui| {
                // 4 ô: Nội bộ · Gemini gửi luôn · Gemini theo lô · API khác (Claude / GPT / OpenRouter gộp, chọn trong danh sách thả xuống của ô)
                let mac_dinh = ch.lua_chon_mac_dinh();
                let phu_cua = |x: LuaChon| match (ch.da_cai_chon(x, khoa_cua(khoa, x.ncc)), x.lo) {
                    (false, _) => "Chưa cài đặt".to_string(),
                    (true, true) => ch.model_lo(),
                    (true, false) => ch.mo_hinh(x.ncc).model.clone(),
                };
                let o: [(Option<LuaChon>, &str, BieuTuong); 4] = [
                    (Some(LuaChon::ngay(NhaCungCap::NoiBo)), LuaChon::ngay(NhaCungCap::NoiBo).ten(), icon_ncc(NhaCungCap::NoiBo)),
                    (Some(LuaChon::ngay(NhaCungCap::Gemini)), LuaChon::ngay(NhaCungCap::Gemini).ten(), icon_ncc(NhaCungCap::Gemini)),
                    (Some(LuaChon::LO_GEMINI), LuaChon::LO_GEMINI.ten(), icon_ncc(NhaCungCap::Gemini)),
                    (None, "API khác", BieuTuong::MoHinhDoc),
                ];
                let rong = (ui.available_width() - 3.0 * 8.0) / 4.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (x, ten, icon) in o {
                        // Ô gộp: đại diện là hãng đang mở nếu thuộc nhóm, rồi hãng mặc định, rồi hãng đã cài đầu tiên, rồi Claude
                        let (dai_dien, chon, cai, phu, la_md) = match x {
                            Some(x) => (x, x == dang, ch.da_cai_chon(x, khoa_cua(khoa, x.ncc)), phu_cua(x), mac_dinh == Some(x)),
                            None => {
                                let d = if NHOM_KHAC.contains(&n) {
                                    LuaChon::ngay(n)
                                } else {
                                    mac_dinh.filter(|m| NHOM_KHAC.contains(&m.ncc)).or_else(|| NHOM_KHAC.into_iter().map(LuaChon::ngay).find(|c| ch.da_cai_chon(*c, khoa_cua(khoa, c.ncc)))).unwrap_or(LuaChon::ngay(NhaCungCap::Claude))
                                };
                                let cai = NHOM_KHAC.iter().any(|c| ch.da_cai_chon(LuaChon::ngay(*c), khoa_cua(khoa, *c)));
                                let phu = if ch.da_cai_chon(d, khoa_cua(khoa, d.ncc)) { format!("{} · {}", d.ten(), ch.mo_hinh(d.ncc).model) } else if cai { d.ten().to_string() } else { "Claude · GPT · OpenRouter".to_string() };
                                (d, NHOM_KHAC.contains(&n), cai, phu, mac_dinh.is_some_and(|m| NHOM_KHAC.contains(&m.ncc)))
                            }
                        };
                        let (r, p) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(42.0)), Sense::click());
                        o_chon(ui, r, &p, chon, true, 5);
                        bt::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), egui::vec2(15.0, 15.0)), icon, CHU);
                        hai_dong(ui, egui::pos2(r.left() + 34.0, r.top() + 6.0), r.width() - 48.0, ten, &phu, !cai, 12.5);
                        if la_md {
                            sao(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 9.0, r.top() + 9.0), egui::vec2(11.0, 11.0)), NAU);
                        }
                        p.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, ten));
                        if p.clicked() {
                            (self.ncc, self.lo) = (dai_dien.ncc, dai_dien.lo);
                        }
                        // Ô API khác: ▾ ở đáy phải, bấm ô mở danh sách Claude / GPT / OpenRouter (ít dùng nên không bày ra ngoài)
                        if x.is_none() {
                            bt::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 10.0, r.bottom() - 11.0), egui::vec2(11.0, 11.0)), BieuTuong::ChevronXuong, CHU_PHU);
                            egui::Popup::menu(&p).show(|ui| {
                                ui.set_min_width(r.width());
                                for c in NHOM_KHAC {
                                    let lc = LuaChon::ngay(c);
                                    let cai = ch.da_cai_chon(lc, khoa_cua(khoa, c));
                                    let sao_md = if mac_dinh == Some(lc) { "  ★" } else { "" };
                                    let chu = if cai { format!("{} · {}{sao_md}", c.ten(), ch.mo_hinh(c).model) } else { format!("{} · chưa cài{sao_md}", c.ten()) };
                                    if ui.add(egui::Button::selectable(c == n, chu)).clicked() {
                                        (self.ncc, self.lo) = (c, false);
                                    }
                                }
                            });
                        }
                    }
                });
                ui.add_space(4.0);
            },
        );
        if dat_mac_dinh {
            ch.dat_mac_dinh(Some(dang));
        }
        if xoa && dang.lo {
            (ch.lo_model, ch.lo_file_khoa, ch.lo_bucket, ch.lo_vung) = Default::default();
            self.kq_kiem_lo = None;
            self.kq_bucket = None;
            if la_mac_dinh {
                ch.dat_mac_dinh(None);
            }
        } else if xoa {
            *ch.mo_hinh_mut(n) = MoHinhBocTach::mac_dinh(n);
            khoa.remove(n.ma());
            self.kq_kiem_tra.remove(&n);
            self.ds_model.remove(&n);
            self.da_thu.remove(&n);
            self.doi_model.remove(&n);
            if la_mac_dinh {
                ch.dat_mac_dinh(None);
            }
        }
        if dang.lo {
            gc::the_tuy_bien(ui, |ui| buoc(ui, 2, "Khoá service account và bucket"), |ui| self.the_lo(ui, ch));
            gc::the_tuy_bien(ui, |ui| buoc(ui, 3, "Chọn model, kiểm tra"), |ui| self.the_model_lo(ui, ch));
            return;
        }
        // Thẻ 2: địa chỉ (dịch vụ đám mây tự điền, khoá ô) + khoá API
        gc::the_tuy_bien(
            ui,
            |ui| buoc(ui, 2, if n.la_dam_may() { "Dán khoá API" } else { "Máy chủ nội bộ" }),
            |ui| {
                // Máy chủ nội bộ: địa chỉ là thông tin chính. Dịch vụ đám mây: địa chỉ mặc định, ô sửa nằm ở Nâng cao
                if !n.la_dam_may() {
                    o_dia_chi(ui, ch, n);
                }
                dong(ui, "Khoá API", |ui| {
                    let k = khoa.entry(n.ma().to_string()).or_default();
                    let goi = if n.la_dam_may() { "Dán khoá API" } else { "Không bắt buộc" };
                    let r = ui.add(kh::o_nhap(k).password(true).desired_width(ui.available_width()).hint_text(goi));
                    // Gemini: nhận kiểu khoá theo tiền tố khi dán / sửa (AIza… = AI Studio, AQ.… = Vertex AI)
                    if r.changed() && n == NhaCungCap::Gemini {
                        if let Some(v) = crate::chuc_nang::boc_tach::core::mo_hinh::khoa_vertex(k) {
                            ch.mo_hinh_mut(n).vertex = v;
                        }
                    }
                });
                if n == NhaCungCap::Gemini {
                    dong(ui, "Kiểu khoá", |ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        kh::o_radio(ui, &mut ch.mo_hinh_mut(n).vertex, true, "Vertex AI (express)");
                        kh::o_radio(ui, &mut ch.mo_hinh_mut(n).vertex, false, "AI Studio");
                    });
                    goi_y(ui, "Tự chọn theo khoá vừa dán: AIza… = AI Studio, AQ.… = Vertex AI");
                }
                if n.la_dam_may() {
                    let vertex = n == NhaCungCap::Gemini && ch.mo_hinh(n).vertex;
                    hang_phu(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new("Lấy khoá:").size(chu_de::co(11.5)).color(CHU_PHU));
                        let url = n.url_lay_khoa(vertex);
                        let ten = if vertex { "console.cloud.google.com › APIs & Services › Credentials" } else { n.noi_lay_khoa() };
                        if lien_ket(ui, ten, VIEN_TAB_CHON).on_hover_text(url).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                        }
                    });
                    // Địa chỉ riêng đang dùng mà Nâng cao đóng: vẫn nhắc để không quên khoá gửi đi đâu
                    if !self.nang_cao && !ch.mo_hinh(n).dia_chi.trim().is_empty() {
                        goi_y_mau(ui, &format!("Đang dùng địa chỉ riêng {} — sửa ở Nâng cao", ch.mo_hinh(n).dia_chi.trim()), NAU);
                    }
                }
            },
        );
        // Thẻ 3: model + kiểm tra kết nối (+ Nâng cao)
        gc::the_tuy_bien(ui, |ui| buoc(ui, 3, "Chọn model, kiểm tra"), |ui| self.the_model(ui, ch, khoa, n));
    }

    /// Gemini theo lô (Vertex AI batch): rẻ ~50%, chờ vài phút tới 24 giờ; cần service account + bucket, không cần khoá API.
    fn the_lo(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach) {
        goi_y(ui, "Gửi cả thư mục 1 lần, Google xử lý trong vài phút tới 24 giờ, giá khoảng 50% gửi luôn. Cần file khoá JSON service account (vai trò Vertex AI User + Storage Object Admin) và 1 bucket Cloud Storage.");
        dong(ui, "File khoá JSON", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let goi = if ch.sheet_file_khoa.trim().is_empty() { "File khoá service account (.json)".to_string() } else { "Trống = dùng file khoá của Google Sheet".to_string() };
            if ui.add(kh::o_nhap(&mut ch.lo_file_khoa).desired_width(ui.available_width() - 64.0).hint_text(goi)).changed() {
                self.kq_bucket = None;
            }
            if ui.add(egui::Button::new("Chọn").min_size(egui::vec2(chu_de::khung(60.0), chu_de::khung(24.0)))).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                    ch.lo_file_khoa = p.display().to_string();
                    self.kq_bucket = None;
                }
            }
        });
        self.nhan_ds_bucket(ui.ctx());
        dong(ui, "Bucket", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dang = self.ds_bucket.is_some();
                let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new(if dang { "Đang lấy…" } else { "Chọn bucket" }).min_size(egui::vec2(chu_de::khung(96.0), chu_de::khung(24.0)))).ui(ui, |ui| {
                    ui.set_min_width(240.0);
                    match &self.kq_bucket {
                        None => {
                            ui.label(RichText::new("Đang lấy danh sách bucket…").color(CHU_PHU));
                        }
                        Some(nhom) => {
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                for (ten, kq) in nhom {
                                    ui.label(RichText::new(ten).size(chu_de::co(11.5)).color(CHU_PHU).strong());
                                    match kq {
                                        Ok(ds) if ds.is_empty() => {
                                            ui.label(RichText::new("  (không có bucket)").color(CHU_MO));
                                        }
                                        Ok(ds) => {
                                            for b in ds {
                                                if ui.selectable_label(ch.lo_bucket.trim() == b, b).clicked() {
                                                    ch.lo_bucket = b.clone();
                                                    self.kq_kiem_lo = None;
                                                    ui.close();
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            ui.add(egui::Label::new(RichText::new(e).size(chu_de::co(11.5)).color(DO)).wrap());
                                        }
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                        }
                    }
                });
                if nut.clicked() && !dang && self.kq_bucket.is_none() {
                    self.lay_ds_bucket(ui.ctx(), ch);
                }
                nut.on_hover_text("Bucket lấy từ project của file khoá JSON, và từ các kho Google Cloud Storage đã đăng nhập");
                ui.add(kh::o_nhap(&mut ch.lo_bucket).desired_width(ui.available_width()).hint_text("Tên bucket Cloud Storage, hoặc bấm Chọn bucket"));
            });
        });
        dong(ui, "Vùng", |ui| {
            // Mặc định global (giá trị trống); vùng riêng chỉ chọn khi thả xuống
            const VUNG: [&str; 9] = ["global", "us-central1", "us-east1", "us-east4", "us-west1", "europe-west1", "europe-west4", "asia-southeast1", "asia-northeast1"];
            let hien = if ch.lo_vung.trim().is_empty() { "global".to_string() } else { ch.lo_vung.trim().to_string() };
            egui::ComboBox::from_id_salt("bt_lo_vung").width(chu_de::khung(160.0)).selected_text(&hien).show_ui(ui, |ui| {
                for v in VUNG {
                    if ui.selectable_label(hien == v, v).clicked() {
                        ch.lo_vung = if v == "global" { String::new() } else { v.to_string() };
                    }
                }
            });
            ui.label(RichText::new("global có model mới nhất").size(chu_de::co(11.5)).color(CHU_PHU));
        });
    }

    /// Lấy danh sách bucket ở luồng nền: từ project của file khoá JSON và từ các kho Google Cloud Storage đã đăng nhập.
    fn lay_ds_bucket(&mut self, ctx: &egui::Context, ch: &CauHinhBocTach) {
        use crate::chung::luu_tru_s3::kho_dang_nhap as kdn;
        let bm = self.kho_bi_mat();
        let kho: Vec<_> = ch.kho.iter().filter(|k| k.loai == crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru::Gcs).map(|k| (k.clone(), kdn::doc_khoa(&*bm, k))).collect();
        let file_khoa = ch.cau_hinh_lo().file_khoa;
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut ds: DsBucket = Vec::new();
            if !file_khoa.is_empty() {
                match crate::chuc_nang::boc_tach::core::lo_vertex::ds_bucket(&file_khoa) {
                    Ok((du_an, b)) => ds.push((format!("Khoá JSON · project {du_an}"), Ok(b))),
                    Err(e) => ds.push(("Khoá JSON".into(), Err(e))),
                }
            }
            for (k, khoa) in kho {
                let kq = match khoa {
                    Some(khoa) => kdn::liet_ke_bucket(&k, &khoa).map_err(|e| e.chu()),
                    None => Err("Kho chưa có khoá: kết nối lại ở Cấu hình › Kho đám mây".into()),
                };
                ds.push((format!("Kho {}", k.ten), kq));
            }
            if ds.is_empty() {
                ds.push(("Chưa có nguồn".into(), Err("Chọn file khoá JSON, hoặc đăng nhập kho Google Cloud Storage ở Cấu hình › Kho đám mây".into())));
            }
            let _ = gui.send(ds);
            ctx.request_repaint();
        });
        self.ds_bucket = Some(nhan);
    }

    fn nhan_ds_bucket(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.ds_bucket else { return };
        match n.try_recv() {
            Ok(ds) => {
                self.kq_bucket = Some(ds);
                self.ds_bucket = None;
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(mpsc::TryRecvError::Disconnected) => self.ds_bucket = None,
        }
    }

    /// Thẻ 3 của "Gemini theo lô": model (danh sách Gemini + danh mục của trạm) và nút Test kết nối.
    fn the_model_lo(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach) {
        let n = NhaCungCap::Gemini;
        dong(ui, "Model", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let ds = self.ds_model.get(&n).cloned().filter(|d| !d.is_empty()).unwrap_or_else(|| n.ds_model().iter().map(|s| s.to_string()).collect());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new(bt::atom_mau(BieuTuong::ChevronXuong, 13.0, CHU)).min_size(egui::vec2(24.0, 24.0))).ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for m in &ds {
                            if ui.selectable_label(ch.model_lo() == *m, m).clicked() {
                                ch.lo_model = m.clone();
                                ui.close();
                            }
                        }
                    });
                });
                nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Chọn model"));
                ui.add(kh::o_nhap(&mut ch.lo_model).desired_width(ui.available_width()).hint_text(n.ds_model()[0]));
            });
        });
        if let Some(nhan) = &self.kiem_lo {
            match nhan.try_recv() {
                Ok(kq) => {
                    self.kq_kiem_lo = Some(kq);
                    self.kiem_lo = None;
                }
                Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
                Err(mpsc::TryRecvError::Disconnected) => self.kiem_lo = None,
            }
        }
        dong(ui, "", |ui| {
            let dang = self.kiem_lo.is_some();
            if ui.add_enabled(!dang, egui::Button::new(if dang { "Đang kiểm tra…" } else { "Test kết nối" }).min_size(egui::vec2(chu_de::khung(0.0), chu_de::khung(24.0)))).on_hover_text("Thử ghi / xoá 1 file nhỏ trên bucket, quyền xem lô Vertex và gọi thử model ở vùng đã chọn (vài token)").clicked() {
                let (gui, nhan) = mpsc::channel();
                let (cfg_lo, model, ctx) = (ch.cau_hinh_lo(), ch.model_lo(), ui.ctx().clone());
                std::thread::spawn(move || {
                    let _ = gui.send(crate::chuc_nang::boc_tach::core::lo_vertex::kiem_tra(&cfg_lo, &model));
                    ctx.request_repaint();
                });
                self.kq_kiem_lo = None;
                self.kiem_lo = Some(nhan);
            }
            match &self.kq_kiem_lo {
                Some(Ok(chu)) => {
                    ui.add(egui::Label::new(RichText::new(chu).size(chu_de::co(12.0)).color(XANH_LA)).wrap());
                }
                Some(Err(e)) => {
                    ui.add(egui::Label::new(RichText::new(e).size(chu_de::co(12.0)).color(DO)).wrap());
                }
                None => {}
            }
        });
        goi_y(ui, "Ở màn Bóc tách chọn \"Gemini theo lô\" rồi bấm Gửi lô; app tự hỏi Google mỗi phút, lô xong thì tự nhận và ghi kết quả như chạy thường. Ảnh trang lưu trên bucket (sohoa-sm/anh/): gửi lại cùng file không phải tải lên lần nữa. Tắt app cũng không mất lô: mở lại đúng thư mục nguồn đó, app nhận tiếp.");
    }

    fn the_model(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>, n: NhaCungCap) {
        self.tu_kiem_tra(ui.ctx(), ch, khoa, n);
        let dang = self.dang_kiem_tra.as_ref().is_some_and(|(x, _)| *x == n);
        dong(ui, "Model", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Danh sách lấy từ máy chủ (Kiểm tra kết nối); chưa có thì dùng danh sách sẵn của nhà cung cấp
            let ds = self.ds_model.get(&n).cloned().filter(|d| !d.is_empty()).unwrap_or_else(|| n.ds_model().iter().map(|s| s.to_string()).collect());
            // Phải → trái: nút Kiểm tra, nút ▾ danh sách model, ô model lấp phần còn lại
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let co_dia_chi = n.la_dam_may() || !ch.mo_hinh(n).dia_chi.trim().is_empty();
                let nut = ui.add_enabled(!dang && co_dia_chi, egui::Button::new("Kiểm tra kết nối").min_size(egui::vec2(chu_de::khung(120.0), chu_de::khung(24.0)))).on_hover_text("Lấy lại danh sách model đang dùng được (tự chạy khi dán khoá / đổi địa chỉ)").on_disabled_hover_text("Nhập địa chỉ máy chủ trước");
                if nut.clicked() {
                    self.kiem_tra(ui.ctx(), ch, n, khoa_cua(khoa, n));
                }
                ui.add_enabled_ui(!ds.is_empty(), |ui| {
                    let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new(bt::atom_mau(BieuTuong::ChevronXuong, 13.0, CHU)).min_size(egui::vec2(24.0, 24.0))).ui(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for m in &ds {
                                if ui.selectable_label(ch.mo_hinh(n).model == *m, m).clicked() {
                                    ch.mo_hinh_mut(n).model = m.clone();
                                    ui.close();
                                }
                            }
                        });
                    });
                    nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Chọn model"));
                })
                .response
                .on_disabled_hover_text("Bấm Kiểm tra kết nối để lấy danh sách model");
                if ui.add(kh::o_nhap(&mut ch.mo_hinh_mut(n).model).desired_width(ui.available_width()).hint_text("Tên model, hoặc Kiểm tra kết nối để lấy danh sách")).changed() {
                    self.doi_model.remove(&n);
                }
            });
        });
        let (chu, mau, dau) = match (dang, self.kq_kiem_tra.get(&n)) {
            (true, _) => ("Đang kiểm tra…".to_string(), CHU_PHU, None),
            (_, Some(Ok((so, t)))) => (format!("Kết nối được · {so} model · {:.1} s", t.as_secs_f32()).replace('.', ","), XANH_LA, Some(true)),
            (_, Some(Err(e))) => (e.clone(), DO, Some(false)),
            _ => (if n.la_dam_may() { "Chưa kiểm tra — dán khoá API rồi bấm Kiểm tra kết nối" } else { "Chưa kiểm tra — nhập địa chỉ rồi bấm Kiểm tra kết nối" }.to_string(), CHU_PHU, None),
        };
        hang_phu(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if let Some(ok) = dau {
                let (r, _) = ui.allocate_exact_size(egui::vec2(11.0, 14.0), Sense::hover());
                dau_ket_qua(ui.painter(), r, ok, mau);
            }
            ui.add(egui::Label::new(RichText::new(chu).size(chu_de::co(11.5)).color(mau)).wrap());
        });
        if let Some((cu, moi)) = self.doi_model.get(&n).filter(|_| !dang) {
            let chu = if cu.is_empty() { format!("Đã chọn model {moi}") } else { format!("Model {cu} không còn trên máy chủ (đã ngừng hoặc không có quyền) — đã chuyển sang {moi}") };
            hang_phu(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(chu).size(chu_de::co(11.5)).color(NAU)).wrap());
            });
        }
        if n == NhaCungCap::Gemini {
            // Gửi luôn: chỉ khai số yêu cầu / phút theo quota; số luồng app tự tính
            let m = ch.mo_hinh_mut(n);
            dong(ui, "Yêu cầu / phút", |ui| {
                so(ui, &mut m.yeu_cau_phut, YEU_CAU_PHUT_KHOANG);
                ui.label(RichText::new(if m.yeu_cau_phut == 0 { "0 = không giới hạn".to_string() } else { format!("tối đa {} trang / phút, 1 trang mỗi {} giây", m.yeu_cau_phut, super::ket_qua::giay_cach(m.yeu_cau_phut)) }).color(CHU_PHU));
            });
            goi_y(ui, "Số trang gửi tối đa trong 1 phút, theo quota Google của project (console.cloud.google.com › IAM & Admin › Quotas, mục \"generate content requests per minute\" của Vertex AI). Đặt cao một chút cũng được: lúc chạy gặp lỗi 429 (vượt quota) app tự hạ 20% mỗi lần cho tới khi hết 429 rồi giữ mức đó; thanh đáy hiện nhịp đang dùng, chỉnh tay được.");
            ui.add_space(4.0);
        }
        let mui = if self.nang_cao { BieuTuong::ChevronXuong } else { BieuTuong::PhaiChevron };
        let nut = ui.add(egui::Button::new((bt::atom_mau(mui, 12.0, CHU), RichText::new(if n == NhaCungCap::Gemini { "Nâng cao: địa chỉ riêng, thời gian chờ, ảnh gửi đi" } else if n.la_dam_may() { "Nâng cao: địa chỉ riêng, song song, thời gian chờ, ảnh gửi đi" } else { "Nâng cao: song song, thời gian chờ, ảnh gửi đi" }).size(chu_de::co(12.5)))).frame(false));
        if nut.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if nut.clicked() {
            self.nang_cao = !self.nang_cao;
        }
        if self.nang_cao {
            if n.la_dam_may() {
                o_dia_chi(ui, ch, n);
            }
            let m = ch.mo_hinh_mut(n);
            if n == NhaCungCap::Gemini {
                dong(ui, "Chờ tối đa", |ui| {
                    so(ui, &mut m.cho_s, CHO_KHOANG);
                    ui.label("giây mỗi trang, thử lại 1 lần");
                });
            } else {
                dong(ui, "Chạy song song", |ui| {
                    so(ui, &mut m.song_song, SONG_SONG_KHOANG);
                    ui.label("yêu cầu");
                    ui.add_space(12.0);
                    ui.label(RichText::new("Chờ tối đa").color(CHU_PHU));
                    so(ui, &mut m.cho_s, CHO_KHOANG);
                    ui.label("giây, thử lại 1 lần");
                });
                dong(ui, "Nhịp gửi", |ui| {
                    so(ui, &mut m.yeu_cau_phut, YEU_CAU_PHUT_KHOANG);
                    ui.label("yêu cầu / phút");
                    ui.label(RichText::new(if m.yeu_cau_phut == 0 { "0 = không giới hạn".to_string() } else { format!("gửi cách đều {} giây; bị 429 tự giảm", super::ket_qua::giay_cach(m.yeu_cau_phut)) }).color(CHU_PHU));
                });
            }
            dong(ui, "Ảnh gửi đi", |ui| {
                so(ui, &mut ch.dpi, DPI_KHOANG);
                ui.label("DPI");
                ui.add_space(12.0);
                ui.label(RichText::new("cạnh tối đa").color(CHU_PHU));
                so(ui, &mut ch.canh_toi_da, CANH_KHOANG);
                ui.label("px");
                ui.add_space(12.0);
                ui.label(RichText::new("JPEG").color(CHU_PHU));
                so(ui, &mut ch.jpeg, JPEG_KHOANG);
            });
            dong(ui, "Số token tối đa", |ui| {
                so(ui, &mut ch.mo_hinh_mut(n).max_tokens, TOKEN_KHOANG);
                ui.label(RichText::new("mỗi câu trả lời; tăng khi mô hình trả lời bị cụt").color(CHU_PHU));
            });
            goi_y(ui, "Song song, thời gian chờ, số token riêng cho từng nhà cung cấp (mô hình nội bộ nhỏ: giữ ≤ 1024 token); ảnh gửi đi dùng chung. Mỗi yêu cầu gửi 1 trang.");
        }
    }

    /// Dấu của thông số kết nối (địa chỉ, khoá, kiểu khoá): đổi dấu = cần kiểm tra lại.
    fn dau_ket_noi(ch: &CauHinhBocTach, n: NhaCungCap, khoa: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let kn = ch.ket_noi(n, khoa);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (kn.dia_chi, kn.khoa, kn.vertex).hash(&mut h);
        h.finish()
    }

    /// Tự kiểm tra kết nối (lấy danh sách model) khi mở nhà cung cấp đã có khoá / địa chỉ, hoặc 0,8 s sau lần sửa
    /// khoá / địa chỉ cuối — người dùng không phải bấm Kiểm tra.
    fn tu_kiem_tra(&mut self, ctx: &egui::Context, ch: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>, n: NhaCungCap) {
        let k = khoa_cua(khoa, n);
        let du = if n.la_dam_may() { !k.trim().is_empty() } else { !ch.mo_hinh(n).dia_chi.trim().is_empty() };
        if !du || self.dang_kiem_tra.is_some() {
            return;
        }
        let dau = Self::dau_ket_noi(ch, n, k);
        if self.da_thu.get(&n) == Some(&dau) {
            self.cho_tu_thu = None;
            return;
        }
        // Lần đầu mở (chưa kiểm tra lần nào) thì chạy ngay; vừa sửa thì chờ gõ xong
        let cho = if self.da_thu.contains_key(&n) { Duration::from_millis(800) } else { Duration::ZERO };
        match self.cho_tu_thu {
            Some((x, d, luc)) if x == n && d == dau => {
                if luc.elapsed() >= cho {
                    self.cho_tu_thu = None;
                    self.kiem_tra(ctx, ch, n, k);
                } else {
                    ctx.request_repaint_after(cho - luc.elapsed());
                }
            }
            _ => {
                self.cho_tu_thu = Some((n, dau, Instant::now()));
                ctx.request_repaint_after(cho);
            }
        }
    }

    fn kiem_tra(&mut self, ctx: &egui::Context, ch: &CauHinhBocTach, n: NhaCungCap, khoa: &str) {
        self.da_thu.insert(n, Self::dau_ket_noi(ch, n, khoa));
        let kn = ch.ket_noi(n, khoa);
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            let _ = gui.send(kn.liet_ke_model().map(|ds| (ds, t.elapsed())).map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.kq_kiem_tra.remove(&n);
        self.dang_kiem_tra = Some((n, nhan));
    }

    fn nhan_kiem_tra(&mut self, ctx: &egui::Context, ch: &mut CauHinhBocTach) {
        let Some((n, nhan)) = &self.dang_kiem_tra else { return };
        let n = *n;
        match nhan.try_recv() {
            Ok(kq) => {
                self.dang_kiem_tra = None;
                match kq {
                    Ok((ds, t)) => {
                        // Chưa có model, hoặc model đang chọn không còn trên máy chủ (ngừng hoạt động) → model đầu danh sách
                        let m = ch.mo_hinh_mut(n);
                        if let Some(moi) = crate::chuc_nang::boc_tach::core::mo_hinh::model_thay_the(&m.model, &ds) {
                            self.doi_model.insert(n, (std::mem::replace(&mut m.model, moi.clone()).trim().to_string(), moi));
                        }
                        self.kq_kiem_tra.insert(n, Ok((ds.len(), t)));
                        self.ds_model.insert(n, ds);
                    }
                    Err(e) => {
                        self.kq_kiem_tra.insert(n, Err(e));
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(mpsc::TryRecvError::Disconnected) => self.dang_kiem_tra = None,
        }
    }

    fn muc_ghi(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        gc::the_tuy_bien(
            ui,
            |ui| tieu_de_phu(ui, "File Excel", "— luôn tạo"),
            |ui| {
                dong(ui, "Thư mục ghi", |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add(kh::o_nhap(&mut ch.thu_muc_excel).desired_width(ui.available_width() - 34.0).hint_text("Để trống = cạnh thư mục nguồn"));
                    if ui.add(egui::Button::new("…").min_size(egui::vec2(chu_de::khung(30.0), chu_de::khung(24.0)))).on_hover_text("Chọn thư mục").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            ch.thu_muc_excel = p.display().to_string();
                        }
                    }
                });
            },
        );
        gc::the_tuy_bien(ui, |ui| tieu_de_phu(ui, "Google Sheet", "— ghi thêm 1 dòng sau mỗi file"), |ui| self.the_sheet(ui, ch, khoa));
        gc::the_tuy_bien(ui, |ui| tieu_de_phu(ui, "Kho đám mây", "— khi nguồn văn bản là kho"), |ui| self.the_noi_ket_qua(ui, ch));
    }

    #[cfg(test)]
    pub(crate) fn dat_kho_bi_mat(&mut self, kho: std::sync::Arc<dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat>) {
        self.kho_bi_mat = Some(kho);
    }

    fn kho_bi_mat(&mut self) -> std::sync::Arc<dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat> {
        std::sync::Arc::clone(self.kho_bi_mat.get_or_insert_with(crate::chung::luu_tru_s3::bi_mat::kho_he_thong))
    }

    /// Thẻ "Kho đám mây" của mục Ghi kết quả: nơi đẩy Excel + JSONL lên kho (mặc định `<tiền tố nguồn>/ket_qua/`).
    fn the_noi_ket_qua(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach) {
        use crate::giao_dien::kho_dam_may::duyet::KetQuaDuyet;
        use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
        if let Some(mut h) = self.hop_noi_ket_qua.take() {
            match h.ve(ui.ctx()) {
                KetQuaDuyet::NoiLuu(n) => ch.noi_ket_qua = Some(n),
                KetQuaDuyet::Mo => self.hop_noi_ket_qua = Some(h),
                KetQuaDuyet::Huy | KetQuaDuyet::Chon(_) => {}
            }
        }
        let hien = match &ch.noi_ket_qua {
            Some(n) => match ch.kho.iter().find(|k| k.ma == n.ma_kho) {
                Some(k) => format!("{} · {}", k.ten, k.duong_dan(&n.vi_tri())),
                None => "Kho đã đăng xuất: đang dùng mặc định".to_string(),
            },
            None => "Mặc định: thư mục ket_qua trong thư mục nguồn trên kho".to_string(),
        };
        let mut viec = None;
        let bm_menu = self.kho_bi_mat();
        dong(ui, "Đẩy kết quả lên", |ui| {
            ui.add(egui::Label::new(RichText::new(&hien).color(CHU)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = ui.add(kh::nut_chan("Đổi…")).on_hover_text("Chọn kho, bucket và thư mục khác để đẩy kết quả lên");
                viec = kho_dam_may::menu_noi_luu(&r, Some(("Mặc định (cạnh thư mục nguồn)", ch.noi_ket_qua.is_none())), &ch.kho, ch.noi_ket_qua.as_ref().map(|n| n.ma_kho.as_str()), &*bm_menu);
            });
        });
        goi_y(ui, "Chỉ áp dụng khi nguồn văn bản là kho đám mây: Excel và file JSONL lên đúng thư mục này. Kết quả trên máy luôn được ghi trước.");
        match viec {
            Some(LuaChonNoi::MucDau) => ch.noi_ket_qua = None,
            Some(LuaChonNoi::Kho(ma)) => {
                let vi_tri = ch.noi_ket_qua.as_ref().filter(|n| n.ma_kho == ma).map(crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho::vi_tri);
                let bm = self.kho_bi_mat();
                match kho_dam_may::mo_hop_cho_kho(&*bm, &ch.kho, &ma, vi_tri) {
                    Some(kho_dam_may::HopChoKho::NoiLuu(h)) => self.hop_noi_ket_qua = Some(h),
                    // Kho chưa có khoá: sang mục Kho đám mây để kết nối
                    Some(kho_dam_may::HopChoKho::KetNoi(_)) => self.sang_kho = true,
                    None => {}
                }
            }
            Some(LuaChonNoi::DangNhap) => self.sang_kho = true,
            None => {}
        }
    }

    fn the_sheet(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        dong(ui, "Link Sheet", |ui| {
            ui.add(kh::o_nhap(&mut ch.sheet_link).desired_width(ui.available_width()).hint_text("https://docs.google.com/spreadsheets/d/…/edit"));
        });
        dong(ui, "Tab", |ui| {
            ui.add(kh::o_nhap(&mut ch.sheet_tab).desired_width(180.0).hint_text("Trống = tên thư mục nguồn"));
        });
        dong(ui, "Cách ghi", |ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            kh::o_radio(ui, &mut ch.sheet_cach, CachGhiSheet::ServiceAccount, "Khoá service account");
            kh::o_radio(ui, &mut ch.sheet_cach, CachGhiSheet::AppsScript, "Apps Script");
        });
        match ch.sheet_cach {
            CachGhiSheet::ServiceAccount => {
                dong(ui, "File khoá JSON", |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add(kh::o_nhap(&mut ch.sheet_file_khoa).desired_width(ui.available_width() - 64.0).hint_text("File khoá service account (.json)"));
                    if ui.add(egui::Button::new("Chọn").min_size(egui::vec2(chu_de::khung(60.0), chu_de::khung(24.0)))).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                            ch.sheet_file_khoa = p.display().to_string();
                        }
                    }
                });
                if self.email_sa.0 != ch.sheet_file_khoa {
                    self.email_sa = (ch.sheet_file_khoa.clone(), email_service_account(&ch.sheet_file_khoa));
                }
                match &self.email_sa.1 {
                    Some(email) => {
                        hang_phu(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(RichText::new("Chia sẻ Sheet cho").size(chu_de::co(11.5)).color(CHU_PHU));
                            ui.label(RichText::new(email).size(chu_de::co(11.5)));
                            ui.label(RichText::new("quyền Biên tập ·").size(chu_de::co(11.5)).color(CHU_PHU));
                            if lien_ket(ui, "Chép email", VIEN_TAB_CHON).clicked() {
                                ui.ctx().copy_text(email.clone());
                            }
                        });
                    }
                    None if !ch.sheet_file_khoa.trim().is_empty() => goi_y_mau(ui, "Không đọc được email trong file khoá (cần file JSON service account)", DO),
                    None => goi_y(ui, "Tạo service account trong Google Cloud, tải khoá JSON, rồi chia sẻ Sheet cho email của nó"),
                }
            }
            CachGhiSheet::AppsScript => {
                dong(ui, "URL Web app", |ui| {
                    let url = khoa.entry(KHOA_APPS_SCRIPT.to_string()).or_default();
                    ui.add(kh::o_nhap(url).desired_width(ui.available_width()).hint_text("https://script.google.com/macros/s/…/exec"));
                });
                dong(ui, "Mã bí mật", |ui| {
                    let bm = khoa.entry(KHOA_APPS_SCRIPT_BI_MAT.to_string()).or_default();
                    ui.add(kh::o_nhap(bm).password(true).desired_width(ui.available_width()).hint_text("Trùng BI_MAT trong script (ai có URL cũng không ghi được nếu thiếu mã)"));
                });
                hang_phu(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new("Dán script mẫu vào Sheet (Tiện ích › Apps Script), triển khai Web app rồi dán URL ·").size(chu_de::co(11.5)).color(CHU_PHU));
                    if lien_ket(ui, if self.da_chep_script { "Đã chép" } else { "Chép script mẫu" }, VIEN_TAB_CHON).on_hover_text("Chép script Apps Script mẫu vào clipboard").clicked() {
                        ui.ctx().copy_text(SCRIPT_MAU.to_string());
                        self.da_chep_script = true;
                    }
                });
            }
        }
        // Ghi thử 1 dòng (luồng nền) vào tab đã khai
        if let Some(n) = &self.ghi_thu {
            match n.try_recv() {
                Ok(kq) => {
                    self.kq_ghi_thu = Some(kq);
                    self.ghi_thu = None;
                }
                Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
                Err(mpsc::TryRecvError::Disconnected) => self.ghi_thu = None,
            }
        }
        dong(ui, "", |ui| {
            let dang = self.ghi_thu.is_some();
            if ui.add_enabled(!dang, egui::Button::new(if dang { "Đang ghi…" } else { "Ghi thử 1 dòng" }).min_size(egui::vec2(chu_de::khung(0.0), chu_de::khung(24.0)))).on_hover_text("Ghi 1 dòng thử vào tab đã khai để kiểm tra quyền ghi").clicked() {
                let (gui, nhan) = mpsc::channel();
                let (ch2, khoa2, ctx) = (ch.clone(), khoa.clone(), ui.ctx().clone());
                std::thread::spawn(move || {
                    let kq = super::ket_qua::tao_dich_sheet(&ch2, &khoa2, crate::chuc_nang::boc_tach::core::excel::TAB).and_then(|d| {
                        let loai = &crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san()[0];
                        let mut dong = vec![String::new(); crate::chuc_nang::boc_tach::core::excel::tieu_de(loai, true).len()];
                        dong[0] = format!("Ghi thử sohoa-sm · {}", chrono::Local::now().format("%d/%m/%Y %H:%M"));
                        d.them(&crate::chuc_nang::boc_tach::core::excel::tieu_de(loai, true), &[dong]).map(|_| if ch2.sheet_tab.trim().is_empty() { crate::chuc_nang::boc_tach::core::excel::TAB.to_string() } else { ch2.sheet_tab.trim().to_string() })
                    });
                    let _ = gui.send(kq);
                    ctx.request_repaint();
                });
                self.kq_ghi_thu = None;
                self.ghi_thu = Some(nhan);
            }
            match &self.kq_ghi_thu {
                Some(Ok(tab)) => {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(11.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, XANH_LA);
                    ui.label(RichText::new(format!("Đã ghi vào tab {tab}")).size(chu_de::co(12.0)).color(XANH_LA));
                }
                Some(Err(e)) => {
                    ui.add(egui::Label::new(RichText::new(e).size(chu_de::co(12.0)).color(DO)).wrap());
                }
                None => {}
            }
        });
    }
}

/// Dòng Địa chỉ + gợi ý. Dịch vụ đám mây: trống = địa chỉ mặc định (hiện mờ trong ô), sửa được để đi qua proxy / cổng
/// riêng của đơn vị.
fn o_dia_chi(ui: &mut egui::Ui, ch: &mut CauHinhBocTach, n: NhaCungCap) {
    let mac_dinh = if n == NhaCungCap::Gemini && ch.mo_hinh(n).vertex { crate::chuc_nang::boc_tach::core::mo_hinh::DIA_CHI_VERTEX } else { n.dia_chi_mac_dinh() };
    dong(ui, "Địa chỉ", |ui| {
        let goi = if n.la_dam_may() { mac_dinh } else { "http://máy-chủ:cổng/v1" };
        ui.add(kh::o_nhap(&mut ch.mo_hinh_mut(n).dia_chi).desired_width(ui.available_width()).hint_text(goi));
    });
    let dc = ch.mo_hinh(n).dia_chi.trim().to_string();
    if !n.la_dam_may() {
        goi_y(ui, "vLLM: cổng 8000 · Ollama: 11434 · LM Studio: 1234 — địa chỉ kết thúc bằng /v1");
    } else if dc.is_empty() || dc == mac_dinh {
        goi_y(ui, "Để trống = địa chỉ mặc định của nhà cung cấp");
    } else if !crate::chung::cau_hinh::dia_chi_hop_le(n, &dc) {
        goi_y_mau(ui, "Địa chỉ dịch vụ đám mây phải bắt đầu bằng https:// — đang dùng địa chỉ mặc định", DO);
    } else {
        goi_y_mau(ui, "Địa chỉ tự nhập: khoá API và ảnh văn bản sẽ gửi tới địa chỉ này — xoá trống để về mặc định", DO);
    }
}

/// Email `client_email` trong file khoá service account.
pub(crate) fn email_service_account(duong_dan: &str) -> Option<String> {
    if duong_dan.trim().is_empty() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(duong_dan.trim()).ok()?).ok()?;
    v["client_email"].as_str().filter(|e| e.contains('@')).map(str::to_string)
}

/// Ô chọn (sơ đồ luồng, nhà cung cấp, nguồn): chọn = viền xanh nền xanh nhạt; rê = viền đậm hơn.
fn o_chon(ui: &egui::Ui, r: Rect, p: &egui::Response, chon: bool, bat: bool, bo_goc: u8) {
    if bat && p.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let (nen, vien) = if chon { (NEN_CHON, VIEN_TAB_CHON) } else if bat && p.hovered() { (Color32::WHITE, VIEN) } else { (Color32::WHITE, VIEN_NHAT) };
    ui.painter().rect(r, CornerRadius::same(bo_goc), nen, Stroke::new(1.0, vien), StrokeKind::Inside);
}

/// Tên + dòng phụ nhỏ (xám nghiêng khi `mo`), cắt bằng "…" khi dài.
fn hai_dong(ui: &egui::Ui, goc: egui::Pos2, rong: f32, ten: &str, phu: &str, mo: bool, co: f32) {
    let ve = |chu: RichText, y: f32| {
        let mut job = egui::text::LayoutJob::default();
        chu.append_to(&mut job, ui.style(), egui::FontSelection::Default, egui::Align::LEFT);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rong);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(egui::pos2(goc.x, goc.y + y), g, CHU);
    };
    ve(RichText::new(ten).size(chu_de::co(co)).color(CHU), 0.0);
    let phu = RichText::new(phu).size(chu_de::co(11.0)).color(if mo { CHU_MO } else { CHU_PHU });
    ve(if mo { phu.italics() } else { phu }, chu_de::co(co) + 4.0);
}

/// Ngôi sao 5 cánh (font giao diện không có ký tự ★).
pub(crate) fn sao(p: &egui::Painter, r: Rect, mau: Color32) {
    let (c, ngoai) = (r.center(), r.width() / 2.0);
    let dinh: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let goc = std::f32::consts::PI * (i as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
            let k = if i % 2 == 0 { ngoai } else { ngoai * 0.45 };
            c + egui::vec2(goc.cos(), goc.sin()) * k
        })
        .collect();
    // Hình sao lõm: vẽ 5 tam giác cánh + ngũ giác giữa
    for i in 0..5 {
        p.add(egui::Shape::convex_polygon(vec![dinh[2 * i], dinh[(2 * i + 1) % 10], c, dinh[(2 * i + 9) % 10]], mau, Stroke::NONE));
    }
}

/// Dấu ✓ (đúng) / ✗ (lỗi) vẽ nét.
fn dau_ket_qua(p: &egui::Painter, r: Rect, ok: bool, mau: Color32) {
    let s = Stroke::new(1.6, mau);
    let c = r.center();
    if ok {
        p.line(vec![c + egui::vec2(-4.5, 0.0), c + egui::vec2(-1.5, 3.0), c + egui::vec2(4.5, -3.5)], s);
    } else {
        p.line_segment([c + egui::vec2(-3.5, -3.5), c + egui::vec2(3.5, 3.5)], s);
        p.line_segment([c + egui::vec2(3.5, -3.5), c + egui::vec2(-3.5, 3.5)], s);
    }
}

/// Đầu bước trong dòng tiêu đề thẻ: vòng tròn xanh số trắng + chữ đậm.
fn buoc(ui: &mut egui::Ui, so: u8, chu: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 10.0, VIEN_TAB_CHON);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, so.to_string(), egui::FontId::new(chu_de::co(11.0), egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())), Color32::WHITE);
    ui.label(RichText::new(chu).size(chu_de::co(13.5)).dam());
}

/// Tiêu đề thẻ: tên đậm + chú thích xám.
fn tieu_de_phu(ui: &mut egui::Ui, chu: &str, phu: &str) {
    ui.label(RichText::new(chu).size(chu_de::co(13.5)).dam());
    ui.label(RichText::new(phu).size(chu_de::co(13.0)).color(CHU_PHU));
}

/// Dòng `nhãn | nội dung` (lưới chung của các thẻ cấu hình), có kẻ mảnh phía trên.
fn dong(ui: &mut egui::Ui, nhan: &str, f: impl FnOnce(&mut egui::Ui)) {
    gc::dong(ui, false, |ui| {
        ui.label(RichText::new(nhan).color(CHU));
    }, f);
}

/// Hàng phụ thẳng cột ô, ngay dưới dòng `nhãn | ô`.
fn hang_phu(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(-4.0);
    ui.horizontal_wrapped(|ui| {
        let khe = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
        ui.add_space(gc::rong_nhan() + 12.0);
        ui.spacing_mut().item_spacing.x = khe;
        f(ui);
    });
    ui.add_space(8.0);
}

fn goi_y(ui: &mut egui::Ui, chu: &str) {
    gc::goi_y(ui, chu, None);
}

fn goi_y_mau(ui: &mut egui::Ui, chu: &str, mau: Color32) {
    gc::goi_y(ui, chu, Some(mau));
}

fn lien_ket(ui: &mut egui::Ui, chu: &str, mau: Color32) -> egui::Response {
    let p = ui.add(egui::Label::new(RichText::new(chu).size(chu_de::co(12.5)).color(mau)).sense(Sense::click()));
    if p.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    p
}

fn so(ui: &mut egui::Ui, v: &mut u32, (tu, den): (u32, u32)) {
    ui.add(egui::DragValue::new(v).range(tu..=den).speed(1.0)).on_hover_text(format!("{tu} – {den}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_dinh_giu_nha_cung_cap_va_sheet() {
        let mut c = CauHinh::default();
        c.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).model = "m".into();
        c.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).song_song = 8;
        c.boc_tach.dpi = 120;
        c.boc_tach.sheet_link = "https://docs.google.com/x".into();
        let m = mac_dinh(&c).boc_tach;
        assert_eq!((m.dpi, m.mo_hinh(NhaCungCap::NoiBo).song_song), (200, 1));
        assert_eq!(m.mo_hinh(NhaCungCap::NoiBo).model, "m");
        assert_eq!(m.sheet_link, "https://docs.google.com/x");
    }

    #[test]
    fn doc_email_service_account() {
        let d = std::env::temp_dir().join(format!("dema4_bt_sa_{}.json", std::process::id()));
        std::fs::write(&d, r#"{"type":"service_account","client_email":"dema4@du-an.iam.gserviceaccount.com"}"#).unwrap();
        assert_eq!(email_service_account(&d.display().to_string()).as_deref(), Some("dema4@du-an.iam.gserviceaccount.com"));
        std::fs::write(&d, "không phải json").unwrap();
        assert_eq!(email_service_account(&d.display().to_string()), None);
        let _ = std::fs::remove_file(&d);
    }
}
