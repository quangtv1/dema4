//! Cấu hình › Bóc tách (prototype `#cau-hinh-boc-tach`, `-gemini`, `-nguon`): sơ đồ luồng Nguồn văn bản → Mô hình đọc
//! → Ghi kết quả là thanh chuyển mục; Mô hình đọc = 3 bước (chọn nhà cung cấp · địa chỉ / khoá · model + kiểm tra).

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::boc_tach::core::mo_hinh::NhaCungCap;
use crate::chung::cau_hinh::{CachGhiSheet, CauHinh, CauHinhBocTach, MoHinhBocTach, CANH_KHOANG, CHO_KHOANG, DPI_KHOANG, JPEG_KHOANG, SONG_SONG_KHOANG, TOKEN_KHOANG};
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_MO, CHU_PHU, DO, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::chuc_nang::cau_hinh::gui as gc;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::khung_hop as kh;

mod nguon;

/// Cao nút bước.
fn cao_buoc() -> f32 { chu_de::khung(46.0) }
const NEN_CHON: Color32 = Color32::from_rgb(0xEE, 0xF5, 0xFE);
const NAU: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
const NEN_CANH_BAO: Color32 = Color32::from_rgb(0xFF, 0xF8, 0xE5);
const VIEN_CANH_BAO: Color32 = Color32::from_rgb(0xF0, 0xD8, 0x9A);
/// Khoá Apps Script nằm cùng kho khoá API (URL Web app ghi được vào Sheet nên coi như bí mật).
pub const KHOA_APPS_SCRIPT: &str = "apps_script";
/// Mã bí mật chung với script Apps Script (chống người có URL ghi bừa vào Sheet).
pub const KHOA_APPS_SCRIPT_BI_MAT: &str = "apps_script_bi_mat";
/// Script mẫu cho cách ghi Apps Script (nút "Chép script mẫu").
const SCRIPT_MAU: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/apps-script-mau/boc_tach.gs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muc {
    Nguon,
    MoHinh,
    Ghi,
}

type KetQuaKiemTra = Result<(Vec<String>, Duration), String>;

pub struct TabBocTach {
    pub muc: Muc,
    /// Nhà cung cấp đang sửa ở bước 1.
    pub ncc: NhaCungCap,
    nang_cao: bool,
    dang_kiem_tra: Option<(NhaCungCap, mpsc::Receiver<KetQuaKiemTra>)>,
    kq_kiem_tra: HashMap<NhaCungCap, Result<(usize, Duration), String>>,
    ds_model: HashMap<NhaCungCap, Vec<String>>,
    /// (đường dẫn file khoá service account, email đọc được trong file).
    email_sa: (String, Option<String>),
    ghi_thu: Option<mpsc::Receiver<Result<String, String>>>,
    kq_ghi_thu: Option<Result<String, String>>,
    da_chep_script: bool,
    /// Bấm "Quản lý kho đám mây…": trang Cấu hình chuyển sang mục Kho đám mây (lấy bằng `take`).
    pub sang_kho: bool,
    /// Kho bí mật của hệ điều hành (nạp lần đầu dùng): khoá của kho khi duyệt chọn nơi đẩy kết quả.
    kho_bi_mat: Option<std::sync::Arc<dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat>>,
    /// Hộp "Chọn nơi lưu" của mục Ghi kết quả đang mở.
    hop_noi_ket_qua: Option<crate::giao_dien::kho_dam_may::duyet::HopDuyet>,
}

/// Mặc định tab Bóc tách: chỉ phần Nâng cao (ảnh gửi đi, token, song song, chờ); giữ nhà cung cấp, model, Sheet, lựa chọn gần nhất.
pub fn mac_dinh(c: &CauHinh) -> CauHinh {
    let md = CauHinhBocTach::default();
    let mut b = CauHinhBocTach { dpi: md.dpi, canh_toi_da: md.canh_toi_da, jpeg: md.jpeg, ..c.boc_tach.clone() };
    for n in NhaCungCap::TAT_CA {
        let m = b.mo_hinh_mut(n);
        let d = MoHinhBocTach::mac_dinh(n);
        (m.song_song, m.cho_s, m.max_tokens) = (d.song_song, d.cho_s, d.max_tokens);
    }
    CauHinh { boc_tach: b, ..c.clone() }
}

/// "Máy chủ nội bộ · qwen2.5-vl-7b" cho ô Mô hình đọc của sơ đồ luồng / ô chọn ở màn chính.
pub fn ten_mo_hinh(ch: &CauHinhBocTach, n: NhaCungCap) -> String {
    let ten = if n == NhaCungCap::NoiBo { "Máy chủ nội bộ" } else { n.ten() };
    let m = &ch.mo_hinh(n).model;
    if m.is_empty() { ten.into() } else { format!("{ten} · {m}") }
}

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
            ncc: ch.mac_dinh.unwrap_or(NhaCungCap::NoiBo),
            nang_cao: false,
            dang_kiem_tra: None,
            kq_kiem_tra: HashMap::new(),
            ds_model: HashMap::new(),
            email_sa: (String::new(), None),
            ghi_thu: None,
            kq_ghi_thu: None,
            da_chep_script: false,
            sang_kho: false,
            kho_bi_mat: None,
            hop_noi_ket_qua: None,
        }
    }

    #[cfg(test)]
    pub fn mo_nang_cao(&mut self) {
        self.nang_cao = true;
    }

    /// Thân tab trong cột nội dung: 3 nút bước rồi các thẻ của bước đang chọn.
    pub fn ve(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        self.nhan_kiem_tra(ui.ctx(), ch);
        self.so_do(ui, ch, khoa);
        ui.add_space(gc::KHE_THE);
        match self.muc {
            Muc::MoHinh => self.muc_mo_hinh(ui, ch, khoa),
            Muc::Nguon => self.sang_kho |= nguon::ve(ui, ch),
            Muc::Ghi => self.muc_ghi(ui, ch, khoa),
        }
    }

    /// 3 nút bước rộng đều nối mũi tên; nút là chuyển mục, dòng phụ tóm tắt lựa chọn.
    fn so_do(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        let mo_hinh = match ch.mac_dinh.filter(|n| ch.da_cai(*n, khoa_cua(khoa, *n))) {
            Some(n) => ten_mo_hinh(ch, n),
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
        // Thẻ 1: 5 ô nhà cung cấp 1 hàng; tiêu đề có Xoá · ★ Mặc định / Đặt làm mặc định (áp sau khi vẽ thẻ)
        let (mut dat_mac_dinh, mut xoa) = (false, false);
        let la_mac_dinh = ch.mac_dinh == Some(n);
        gc::the_tuy_bien(
            ui,
            |ui| {
                buoc(ui, 1, "Chọn nhà cung cấp");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if la_mac_dinh {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new("Mặc định").size(chu_de::co(12.0)).color(NAU));
                        let (r, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), Sense::hover());
                        sao(ui.painter(), r, NAU);
                    } else if lien_ket(ui, "Đặt làm mặc định", VIEN_TAB_CHON).on_hover_text("Chọn sẵn mô hình này ở màn Bóc tách").clicked() {
                        dat_mac_dinh = true;
                    }
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if lien_ket(ui, "Xoá", DO).on_hover_text("Xoá địa chỉ, khoá, model đã khai của nhà cung cấp này").clicked() {
                        xoa = true;
                    }
                });
            },
            |ui| {
                let rong = (ui.available_width() - 4.0 * 8.0) / 5.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for x in NhaCungCap::TAT_CA {
                        let cai = ch.da_cai(x, khoa_cua(khoa, x));
                        let phu = if cai { ch.mo_hinh(x).model.clone() } else { "Chưa cài đặt".into() };
                        let (r, p) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(42.0)), Sense::click());
                        o_chon(ui, r, &p, x == n, true, 5);
                        bt::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), egui::vec2(15.0, 15.0)), icon_ncc(x), CHU);
                        hai_dong(ui, egui::pos2(r.left() + 34.0, r.top() + 6.0), r.width() - 40.0, x.ten(), &phu, !cai, 12.5);
                        p.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, x == n, x.ten()));
                        if p.clicked() {
                            self.ncc = x;
                        }
                    }
                });
                ui.add_space(4.0);
            },
        );
        if dat_mac_dinh {
            ch.mac_dinh = Some(n);
        }
        if xoa {
            *ch.mo_hinh_mut(n) = MoHinhBocTach::mac_dinh(n);
            khoa.remove(n.ma());
            self.kq_kiem_tra.remove(&n);
            if ch.mac_dinh == Some(n) {
                ch.mac_dinh = None;
            }
        }
        // Thẻ 2: địa chỉ (dịch vụ đám mây tự điền, khoá ô) + khoá API
        gc::the_tuy_bien(
            ui,
            |ui| buoc(ui, 2, if n.la_dam_may() { "Dán khoá API" } else { "Máy chủ nội bộ" }),
            |ui| {
                if n == NhaCungCap::Gemini {
                    dong(ui, "Kiểu khoá", |ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        kh::o_radio(ui, &mut ch.mo_hinh_mut(n).vertex, true, "Vertex AI (express)");
                        kh::o_radio(ui, &mut ch.mo_hinh_mut(n).vertex, false, "AI Studio");
                    });
                }
                // Dịch vụ đám mây: trống = địa chỉ mặc định (hiện mờ trong ô); sửa được để đi qua proxy / cổng riêng của đơn vị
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
                dong(ui, "Khoá API", |ui| {
                    let k = khoa.entry(n.ma().to_string()).or_default();
                    let goi = if n.la_dam_may() { "Dán khoá API" } else { "Không bắt buộc" };
                    ui.add(kh::o_nhap(k).password(true).desired_width(ui.available_width()).hint_text(goi));
                });
                if n.la_dam_may() {
                    let noi = if n == NhaCungCap::Gemini && ch.mo_hinh(n).vertex { "console.cloud.google.com › Vertex AI › API keys (express mode)" } else { n.noi_lay_khoa() };
                    goi_y(ui, &format!("Lấy khoá: {noi}"));
                }
                if !crate::chuc_nang::boc_tach::core::khoa_cache::co_luu() {
                    goi_y_mau(ui, "Bản chạy này không lưu khoá ra đĩa — khoá chỉ dùng trong phiên làm việc", NAU);
                }
            },
        );
        // Thẻ 3: model + kiểm tra kết nối (+ Nâng cao)
        gc::the_tuy_bien(ui, |ui| buoc(ui, 3, "Chọn model, kiểm tra"), |ui| self.the_model(ui, ch, khoa, n));
    }

    fn the_model(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>, n: NhaCungCap) {
        let dang = self.dang_kiem_tra.as_ref().is_some_and(|(x, _)| *x == n);
        dong(ui, "Model", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Danh sách lấy từ máy chủ (Kiểm tra kết nối); chưa có thì dùng danh sách sẵn của nhà cung cấp
            let ds = self.ds_model.get(&n).cloned().filter(|d| !d.is_empty()).unwrap_or_else(|| n.ds_model().iter().map(|s| s.to_string()).collect());
            // Phải → trái: nút Kiểm tra, nút ▾ danh sách model, ô model lấp phần còn lại
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let co_dia_chi = n.la_dam_may() || !ch.mo_hinh(n).dia_chi.trim().is_empty();
                let nut = ui.add_enabled(!dang && co_dia_chi, egui::Button::new("Kiểm tra kết nối").min_size(egui::vec2(chu_de::khung(120.0), chu_de::khung(24.0)))).on_hover_text("Gửi 1 yêu cầu lấy danh sách model").on_disabled_hover_text("Nhập địa chỉ máy chủ trước");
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
                ui.add(kh::o_nhap(&mut ch.mo_hinh_mut(n).model).desired_width(ui.available_width()).hint_text("Tên model, hoặc Kiểm tra kết nối để lấy danh sách"));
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
        if n.la_dam_may() {
            egui::Frame::new().fill(NEN_CANH_BAO).stroke(Stroke::new(1.0, VIEN_CANH_BAO)).corner_radius(4).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                    canh_bao(ui.painter(), r, NAU);
                    ui.label(RichText::new(format!("Ảnh trang PDF gửi tới máy chủ của {}. Không dùng cho tài liệu mật.", n.cong_ty())).size(chu_de::co(12.0)).color(NAU));
                });
            });
            ui.add_space(6.0);
        }
        let mui = if self.nang_cao { BieuTuong::ChevronXuong } else { BieuTuong::PhaiChevron };
        let nut = ui.add(egui::Button::new((bt::atom_mau(mui, 12.0, CHU), RichText::new("Nâng cao: song song, thời gian chờ, ảnh gửi đi").size(chu_de::co(12.5)))).frame(false));
        if nut.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if nut.clicked() {
            self.nang_cao = !self.nang_cao;
        }
        if self.nang_cao {
            let m = ch.mo_hinh_mut(n);
            dong(ui, "Chạy song song", |ui| {
                so(ui, &mut m.song_song, SONG_SONG_KHOANG);
                ui.label("yêu cầu");
                ui.add_space(12.0);
                ui.label(RichText::new("Chờ tối đa").color(CHU_PHU));
                so(ui, &mut m.cho_s, CHO_KHOANG);
                ui.label("giây, thử lại 1 lần");
            });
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

    fn kiem_tra(&mut self, ctx: &egui::Context, ch: &CauHinhBocTach, n: NhaCungCap, khoa: &str) {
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
                        // Chưa có model → điền model đầu tiên của máy chủ (máy chủ nội bộ thường chỉ chạy 1 model)
                        let m = ch.mo_hinh_mut(n);
                        if m.model.trim().is_empty() {
                            m.model = ds.first().cloned().unwrap_or_default();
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

/// Email `client_email` trong file khoá service account.
fn email_service_account(duong_dan: &str) -> Option<String> {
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
fn sao(p: &egui::Painter, r: Rect, mau: Color32) {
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

/// Tam giác cảnh báo có dấu "!".
fn canh_bao(p: &egui::Painter, r: Rect, mau: Color32) {
    let (t, l, rr) = (egui::pos2(r.center().x, r.top() + 1.0), egui::pos2(r.left(), r.bottom() - 1.0), egui::pos2(r.right(), r.bottom() - 1.0));
    p.add(egui::Shape::closed_line(vec![t, rr, l], Stroke::new(1.3, mau)));
    p.line_segment([r.center() + egui::vec2(0.0, -2.0), r.center() + egui::vec2(0.0, 2.0)], Stroke::new(1.4, mau));
    p.circle_filled(r.center() + egui::vec2(0.0, 4.2), 0.9, mau);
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
