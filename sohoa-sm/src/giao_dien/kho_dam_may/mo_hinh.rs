//! Cấu hình › Kho đám mây › Mô hình đọc: danh sách mô hình dùng chung mọi profile Bóc tách (máy chủ nội bộ, Gemini,
//! Gemini theo lô, Claude, GPT, OpenRouter), lọc theo loại, thêm / sửa / xoá qua hộp riêng. Kho chỉ giữ KẾT NỐI
//! (địa chỉ, model, khoá); giới hạn gọi nằm ở từng profile. Khoá API vào `khoa_cache` theo mã mô hình (`mh:<mã>`).
//! Hộp thêm / sửa dùng chung với popup profile (bước 2 "+ Thêm mô hình mới").

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use super::khung::{self, NutKho, Viec};
use crate::chuc_nang::boc_tach::core::mo_hinh::model_thay_the;
use crate::chuc_nang::boc_tach::core::profile::{self as pf, LoaiMoHinh, MoHinhKho};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::chu_de::{co, khung as kh_co};

/// Thứ tự loại ở bộ lọc / hộp thêm.
pub const CAC_LOAI: [LoaiMoHinh; 6] = [LoaiMoHinh::NoiBo, LoaiMoHinh::Gemini, LoaiMoHinh::GeminiLo, LoaiMoHinh::Claude, LoaiMoHinh::Gpt, LoaiMoHinh::OpenRouter];

pub fn ten_loai(l: LoaiMoHinh) -> &'static str {
    match l {
        LoaiMoHinh::NoiBo => "Máy chủ nội bộ",
        LoaiMoHinh::Gemini => "Gemini gửi luôn",
        LoaiMoHinh::GeminiLo => "Gemini theo lô",
        LoaiMoHinh::Claude => "Claude",
        LoaiMoHinh::Gpt => "GPT",
        LoaiMoHinh::OpenRouter => "OpenRouter",
    }
}

pub fn icon_loai(l: LoaiMoHinh) -> BieuTuong {
    match l {
        LoaiMoHinh::NoiBo => BieuTuong::MayChu,
        LoaiMoHinh::Gemini | LoaiMoHinh::GeminiLo => BieuTuong::NccGemini,
        LoaiMoHinh::Claude => BieuTuong::NccClaude,
        LoaiMoHinh::Gpt => BieuTuong::NccOpenAi,
        LoaiMoHinh::OpenRouter => BieuTuong::NccOpenRouter,
    }
}

/// Dòng phụ: "http://10.20.0.36:8001/v1 · Vintern-1B" / "bucket · vùng · model".
pub fn mo_ta(m: &MoHinhKho) -> String {
    let dia_chi = match m.loai {
        LoaiMoHinh::GeminiLo => [m.lo_bucket.trim(), if m.lo_vung.trim().is_empty() { "global" } else { m.lo_vung.trim() }].join(" · "),
        _ if m.dia_chi.trim().is_empty() => "địa chỉ mặc định".into(),
        _ => m.dia_chi.trim().into(),
    };
    format!("{dia_chi} · {}", m.model_dung())
}

type KetQuaThu = Result<(String, Vec<String>), String>;

/// Hộp thêm / sửa 1 mô hình (bản nháp; chỉ ghi vào Kho khi Lưu).
pub struct HopMoHinh {
    /// Mã đang sửa; `None` = thêm mới.
    sua: Option<String>,
    m: MoHinhKho,
    khoa: String,
    ds_model: Vec<String>,
    thu: Option<Receiver<KetQuaThu>>,
    kq_thu: Option<Result<String, String>>,
    loi: Option<String>,
    mo_luc: Instant,
}

impl HopMoHinh {
    pub fn them(loai: LoaiMoHinh) -> Self {
        let n = loai.ncc();
        let m = MoHinhKho {
            ma: String::new(),
            ten: ten_loai(loai).into(),
            loai,
            dia_chi: if loai == LoaiMoHinh::NoiBo { n.dia_chi_mac_dinh().into() } else { String::new() },
            model: n.ds_model().first().map_or_else(String::new, |m| m.to_string()),
            vertex: matches!(loai, LoaiMoHinh::Gemini | LoaiMoHinh::GeminiLo),
            lo_bucket: String::new(),
            lo_vung: String::new(),
            lo_file_khoa: String::new(),
        };
        Self { sua: None, m, khoa: String::new(), ds_model: Vec::new(), thu: None, kq_thu: None, loi: None, mo_luc: Instant::now() }
    }

    pub fn sua(m: &MoHinhKho, khoa: &BTreeMap<String, String>) -> Self {
        Self { sua: Some(m.ma.clone()), m: m.clone(), khoa: pf::khoa_mo_hinh(khoa, m).to_string(), ds_model: Vec::new(), thu: None, kq_thu: None, loi: None, mo_luc: Instant::now() }
    }

    fn thu_ket_noi(&mut self, ctx: &egui::Context) {
        let (m, khoa, ctx) = (self.m.clone(), self.khoa.clone(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            let kq = if m.loai == LoaiMoHinh::GeminiLo {
                crate::chuc_nang::boc_tach::core::lo_vertex::kiem_tra(&m.cau_hinh_lo(), &m.model_dung()).map(|c| (c, Vec::new()))
            } else {
                m.ket_noi(&pf::GioiHan::default(), &khoa).liet_ke_model().map(|ds| (format!("Kết nối được · {} model · {:.1} s", ds.len(), t.elapsed().as_secs_f32()).replace('.', ","), ds)).map_err(|e| e.to_string())
            };
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.kq_thu = None;
        self.thu = Some(nhan);
    }

    fn nhan_thu(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.thu else { return };
        match n.try_recv() {
            Ok(kq) => {
                self.thu = None;
                self.kq_thu = Some(kq.map(|(chu, ds)| {
                    if !ds.is_empty() {
                        if let Some(moi) = model_thay_the(&self.m.model, &ds) {
                            self.m.model = moi;
                        }
                        self.ds_model = ds;
                    }
                    chu
                }));
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => self.thu = None,
        }
    }

    fn kiem(&self) -> Option<String> {
        if self.m.ten.trim().is_empty() {
            return Some("Nhập tên mô hình".into());
        }
        match self.m.loai {
            LoaiMoHinh::NoiBo if self.m.dia_chi.trim().is_empty() => Some("Nhập địa chỉ máy chủ".into()),
            LoaiMoHinh::GeminiLo if self.m.lo_file_khoa.trim().is_empty() || self.m.lo_bucket.trim().is_empty() => Some("Chọn file khoá JSON và nhập bucket".into()),
            l if l != LoaiMoHinh::NoiBo && l != LoaiMoHinh::GeminiLo && !self.m.dia_chi.trim().is_empty() && !self.m.dia_chi.trim().starts_with("https://") => Some("Địa chỉ riêng của dịch vụ đám mây phải bắt đầu bằng https://".into()),
            _ => None,
        }
    }
}

/// Vẽ hộp; trả mã mô hình vừa lưu (thêm hoặc sửa). `Some(None)` = đóng không lưu.
pub fn ve_hop(ctx: &egui::Context, hop: &mut HopMoHinh, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> Option<Option<String>> {
    hop.nhan_thu(ctx);
    let tieu_de = if hop.sua.is_some() { format!("Sửa mô hình · {}", ten_loai(hop.m.loai)) } else { format!("Thêm mô hình · {}", ten_loai(hop.m.loai)) };
    let dang_thu = hop.thu.is_some();
    let mut thu = false;
    let viec = khung::hop(
        ctx,
        "kho_mo_hinh_hop",
        &tieu_de,
        |ui, rh| {
            let m = &mut hop.m;
            khung::truong(ui, rh, "Tên", |ui| {
                ui.add(khung::o_nhap(rh, &mut m.ten).desired_width(ui.available_width()));
            });
            match m.loai {
                LoaiMoHinh::NoiBo => khung::truong(ui, rh, "Địa chỉ", |ui| {
                    ui.add(khung::o_nhap(rh, &mut m.dia_chi).desired_width(ui.available_width()).hint_text("http://máy-chủ:8001/v1"));
                }),
                LoaiMoHinh::GeminiLo => {
                    khung::truong(ui, rh, "File khoá JSON", |ui| {
                        ui.horizontal(|ui| {
                            ui.add(khung::o_nhap(rh, &mut m.lo_file_khoa).desired_width(ui.available_width() - kh_co(64.0)).hint_text("Service account (.json)"));
                            if ui.button("Chọn…").clicked() {
                                if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                                    m.lo_file_khoa = p.display().to_string();
                                }
                            }
                        });
                    });
                    khung::truong(ui, rh, "Bucket", |ui| {
                        ui.add(khung::o_nhap(rh, &mut m.lo_bucket).desired_width(ui.available_width()).hint_text("Tên bucket Cloud Storage"));
                    });
                    khung::truong(ui, rh, "Vùng", |ui| {
                        const VUNG: [&str; 9] = ["global", "us-central1", "us-east1", "us-east4", "us-west1", "europe-west1", "europe-west4", "asia-southeast1", "asia-northeast1"];
                        let hien = if m.lo_vung.trim().is_empty() { "global".to_string() } else { m.lo_vung.trim().to_string() };
                        egui::ComboBox::from_id_salt("kho_mh_vung").width(kh_co(160.0)).selected_text(&hien).show_ui(ui, |ui| {
                            for v in VUNG {
                                if ui.selectable_label(hien == v, v).clicked() {
                                    m.lo_vung = if v == "global" { String::new() } else { v.to_string() };
                                }
                            }
                        });
                    });
                }
                _ => {
                    khung::truong(ui, rh, "Khoá API", |ui| {
                        ui.add(khung::o_nhap(rh, &mut hop.khoa).password(true).desired_width(ui.available_width()).hint_text(m.loai.ncc().noi_lay_khoa()));
                    });
                    if m.loai == LoaiMoHinh::Gemini {
                        khung::truong(ui, rh, "Kiểu khoá", |ui| {
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut m.vertex, true, "Vertex AI (Google Cloud)");
                                ui.radio_value(&mut m.vertex, false, "AI Studio");
                            });
                        });
                    }
                    khung::truong(ui, rh, "Địa chỉ riêng", |ui| {
                        ui.add(khung::o_nhap(rh, &mut m.dia_chi).desired_width(ui.available_width()).hint_text("Trống = địa chỉ mặc định của dịch vụ"));
                    });
                }
            }
            khung::truong(ui, rh, "Model", |ui| {
                ui.horizontal(|ui| {
                    let ds: Vec<String> = if hop.ds_model.is_empty() { m.loai.ncc().ds_model().iter().map(|s| s.to_string()).collect() } else { hop.ds_model.clone() };
                    ui.add(khung::o_nhap(rh, &mut m.model).desired_width(ui.available_width() - kh_co(32.0)).hint_text(m.loai.ncc().ds_model().first().copied().unwrap_or("")));
                    let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new(bt::atom_mau(BieuTuong::ChevronXuong, 13.0, khung::mau_chinh(rh))).min_size(egui::vec2(24.0, 24.0))).ui(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for x in &ds {
                                if ui.selectable_label(m.model == *x, x).clicked() {
                                    m.model = x.clone();
                                    ui.close();
                                }
                            }
                        });
                    });
                    nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Chọn model"));
                });
            });
            khung::truong(ui, rh, "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!dang_thu, egui::Button::new(if dang_thu { "Đang kiểm tra…" } else { "Test kết nối" })).clicked() {
                        thu = true;
                    }
                    match &hop.kq_thu {
                        Some(Ok(c)) => khung::ghi_chu(ui, rh, c, khung::mau_ok(rh)),
                        Some(Err(e)) => khung::ghi_chu(ui, rh, e, khung::mau_loi(rh)),
                        None => {}
                    }
                });
            });
            if let Some(l) = &hop.loi {
                khung::ghi_chu(ui, rh, l, khung::mau_loi(rh));
            }
        },
        "Giới hạn gọi (yêu cầu / phút, song song, token, ảnh) đặt ở từng profile.",
        &[NutKho::phu("Huỷ"), NutKho::chinh("Lưu", !dang_thu)],
    );
    if thu {
        hop.thu_ket_noi(ctx);
    }
    // Esc / ✕ ngay khi vừa mở (cú bấm mở hộp) không tính
    match viec {
        Some(Viec::Dong | Viec::Nut(0)) if hop.mo_luc.elapsed() > Duration::from_millis(150) => Some(None),
        Some(Viec::Nut(1)) => {
            if let Some(l) = hop.kiem() {
                hop.loi = Some(l);
                return None;
            }
            Some(Some(luu(hop, ch, khoa)))
        }
        _ => None,
    }
}

/// Ghi bản nháp vào Kho (+ khoá); trả mã.
fn luu(hop: &HopMoHinh, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> String {
    let mut m = hop.m.clone();
    m.ten = m.ten.trim().into();
    m.model = m.model.trim().into();
    m.ma = match &hop.sua {
        Some(ma) => ma.clone(),
        None => pf::ma_moi("m", &mut ch.ma_tiep),
    };
    match ch.ds_mo_hinh.iter_mut().find(|x| x.ma == m.ma) {
        Some(x) => *x = m.clone(),
        None => ch.ds_mo_hinh.push(m.clone()),
    }
    let ten_khoa = pf::ten_khoa_mo_hinh(&m.ma);
    if hop.khoa.trim().is_empty() || m.loai == LoaiMoHinh::GeminiLo {
        khoa.remove(&ten_khoa);
        // Mô hình chuyển từ bản cũ còn đọc khoá theo nhà cung cấp: xoá luôn để "xoá khoá" có tác dụng
        if m.ma == m.loai.ncc().ma() {
            khoa.remove(m.loai.ncc().ma());
        }
    } else {
        khoa.insert(ten_khoa, hop.khoa.trim().into());
    }
    m.ma
}

/// Trạng thái thẻ Mô hình đọc trong Cấu hình › Kho đám mây.
#[derive(Default)]
pub struct TrangThaiMoHinh {
    pub hop: Option<HopMoHinh>,
    loc: Option<LoaiMoHinh>,
    hoi_xoa: Option<String>,
}

/// Mã profile đang dùng mô hình `ma`.
pub fn profile_dung(ch: &CauHinhBocTach, ma: &str) -> Vec<String> {
    ch.ds_profile.iter().filter(|p| p.mo_hinh.iter().any(|m| m.ma == ma)).map(|p| p.ten.clone()).collect()
}

/// Xoá mô hình khỏi Kho và khỏi mọi profile; xoá khoá của nó.
pub fn xoa(ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>, ma: &str) {
    ch.ds_mo_hinh.retain(|m| m.ma != ma);
    for p in &mut ch.ds_profile {
        p.mo_hinh.retain(|m| m.ma != ma);
    }
    khoa.remove(&pf::ten_khoa_mo_hinh(ma));
}

/// Thẻ danh sách mô hình (nằm trong mục Kho đám mây).
pub fn ve_the(ui: &mut egui::Ui, st: &mut TrangThaiMoHinh, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
    if let Some(hop) = &mut st.hop {
        if ve_hop(ui.ctx(), hop, ch, khoa).is_some() {
            st.hop = None;
        }
    }
    let rh = khung::la_red_hat(ui.ctx());
    let mut them = None;
    let mut viec_dong: Option<(String, bool)> = None;
    // Bộ lọc: thân thẻ vẽ theo giá trị đầu khung hình, ô chọn sửa bản sao rồi ghi lại sau
    let (loc_ve, mut loc) = (st.loc, st.loc);
    crate::chuc_nang::cau_hinh::gui::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Mô hình đọc").size(co(14.0)).strong().color(khung::mau_chinh(rh)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new("+ Thêm mô hình ▾")).ui(ui, |ui| {
                    for l in CAC_LOAI {
                        if ui.add(egui::Button::new((bt::atom_mau(icon_loai(l), 14.0, khung::mau_chinh(rh)), ten_loai(l)))).clicked() {
                            them = Some(l);
                            ui.close();
                        }
                    }
                });
                nut.on_hover_text("Máy chủ nội bộ, Gemini, Claude, GPT, OpenRouter");
                let hien = loc.map_or("Tất cả loại", ten_loai);
                egui::ComboBox::from_id_salt("kho_mh_loc").width(kh_co(150.0)).selected_text(hien).show_ui(ui, |ui| {
                    ui.selectable_value(&mut loc, None, "Tất cả loại");
                    for l in CAC_LOAI {
                        ui.selectable_value(&mut loc, Some(l), ten_loai(l));
                    }
                });
            });
        },
        |ui| {
            let ds: Vec<MoHinhKho> = ch.ds_mo_hinh.iter().filter(|m| loc_ve.is_none_or(|l| m.loai == l)).cloned().collect();
            if ds.is_empty() {
                khung::ghi_chu(ui, rh, "Chưa có mô hình nào. Bấm + Thêm mô hình.", khung::mau_phu(rh));
            }
            for m in &ds {
                let co_khoa = m.da_cai(pf::khoa_mo_hinh(khoa, m));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    bt::ve(ui.painter(), r, icon_loai(m.loai), khung::mau_chinh(rh));
                    let rong_chu = (ui.available_width() - kh_co(190.0)).max(120.0);
                    ui.allocate_ui_with_layout(egui::vec2(rong_chu, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(rong_chu);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(RichText::new(&m.ten).strong().color(khung::mau_chinh(rh))).truncate());
                        ui.add(egui::Label::new(RichText::new(mo_ta(m)).size(co(11.5)).color(khung::mau_phu(rh))).truncate());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new("⋯").min_size(egui::vec2(26.0, 24.0))).ui(ui, |ui| {
                            if ui.button("Sửa…").clicked() {
                                viec_dong = Some((m.ma.clone(), false));
                                ui.close();
                            }
                            if ui.button(RichText::new("Xoá mô hình…").color(khung::mau_loi(rh))).clicked() {
                                viec_dong = Some((m.ma.clone(), true));
                                ui.close();
                            }
                        });
                        nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hành động"));
                        if ui.add(egui::Button::new("✎").min_size(egui::vec2(26.0, 24.0))).on_hover_text("Sửa").clicked() {
                            viec_dong = Some((m.ma.clone(), false));
                        }
                        let (chu, mau) = match (m.loai, co_khoa) {
                            (_, true) => ("Sẵn sàng", khung::mau_ok(rh)),
                            (LoaiMoHinh::NoiBo, false) => ("Thiếu địa chỉ", khung::mau_loi(rh)),
                            (LoaiMoHinh::GeminiLo, false) => ("Thiếu khoá JSON / bucket", khung::mau_loi(rh)),
                            _ => ("Chưa có khoá", khung::mau_loi(rh)),
                        };
                        ui.label(RichText::new(chu).size(co(12.0)).color(mau));
                    });
                });
                if st.hoi_xoa.as_deref() == Some(m.ma.as_str()) {
                    let dung = profile_dung(ch, &m.ma);
                    ui.horizontal_wrapped(|ui| {
                        let chu = if dung.is_empty() { format!("Xoá mô hình {}?", m.ten) } else { format!("Xoá mô hình {}? Sẽ gỡ khỏi profile: {}", m.ten, dung.join(", ")) };
                        ui.label(RichText::new(chu).size(co(12.0)).color(khung::mau_loi(rh)));
                        if ui.button(RichText::new("Xoá").color(khung::mau_loi(rh))).clicked() {
                            xoa(ch, khoa, &m.ma);
                            st.hoi_xoa = None;
                        }
                        if ui.button("Huỷ").clicked() {
                            st.hoi_xoa = None;
                        }
                    });
                }
                ui.add_space(4.0);
            }
        },
    );
    st.loc = loc;
    if let Some(l) = them {
        st.hop = Some(HopMoHinh::them(l));
    }
    match viec_dong {
        Some((ma, false)) => {
            if let Some(m) = ch.ds_mo_hinh.iter().find(|m| m.ma == ma) {
                st.hop = Some(HopMoHinh::sua(m, khoa));
            }
        }
        Some((ma, true)) => st.hoi_xoa = Some(ma),
        None => {}
    }
}
