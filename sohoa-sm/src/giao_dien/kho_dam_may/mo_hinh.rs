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
use crate::chuc_nang::boc_tach::core::ocr_document_ai::{self as ocr, BoDocCo};
use crate::chuc_nang::boc_tach::core::profile::{self as pf, LoaiMoHinh, MoHinhKho};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::chu_de::khung as kh_co;
use crate::giao_dien::hang_ds as hd;

/// Thứ tự loại ở bộ lọc / hộp thêm.
pub const CAC_LOAI: [LoaiMoHinh; 5] = [LoaiMoHinh::NoiBo, LoaiMoHinh::Gemini, LoaiMoHinh::Claude, LoaiMoHinh::Gpt, LoaiMoHinh::OpenRouter];

pub fn ten_loai(l: LoaiMoHinh) -> &'static str {
    match l {
        LoaiMoHinh::NoiBo => "Máy chủ nội bộ",
        LoaiMoHinh::Gemini => "Gemini",
        LoaiMoHinh::Claude => "Claude",
        LoaiMoHinh::Gpt => "GPT",
        LoaiMoHinh::OpenRouter => "OpenRouter",
    }
}

pub fn icon_loai(l: LoaiMoHinh) -> BieuTuong {
    match l {
        LoaiMoHinh::NoiBo => BieuTuong::MayChu,
        LoaiMoHinh::Gemini => BieuTuong::NccGemini,
        LoaiMoHinh::Claude => BieuTuong::NccClaude,
        LoaiMoHinh::Gpt => BieuTuong::NccOpenAi,
        LoaiMoHinh::OpenRouter => BieuTuong::NccOpenRouter,
    }
}

/// Dòng phụ: "http://10.20.0.36:8001/v1 · Vintern-1B" / "bucket · vùng · model".
pub fn mo_ta(m: &MoHinhKho) -> String {
    let dia_chi: String = match m.loai {
        LoaiMoHinh::Gemini if m.xac_thuc_json => "service account".into(),
        _ if m.dia_chi.trim().is_empty() => "địa chỉ mặc định".into(),
        _ => m.dia_chi.trim().into(),
    };
    let ocr = if m.ocr.bat && m.ly_do_khong_ocr().is_none() { " · đối chiếu OCR" } else { "" };
    format!("{dia_chi} · {}{ocr}", m.model_dung())
}

type KetQuaTimOcr = Result<Vec<BoDocCo>, String>;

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
    /// Đang tìm bộ đọc OCR trên project của khoá / kết quả tìm.
    tim_ocr: Option<Receiver<KetQuaTimOcr>>,
    ds_ocr: Option<KetQuaTimOcr>,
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
            vertex: loai == LoaiMoHinh::Gemini,
            lo_vung: String::new(),
            lo_file_khoa: String::new(),
            xac_thuc_json: false,
            gui_anh: None,
            ocr: Default::default(),
            tat_suy_nghi: false,
        };
        Self { sua: None, m, khoa: String::new(), ds_model: Vec::new(), thu: None, kq_thu: None, loi: None, mo_luc: Instant::now(), tim_ocr: None, ds_ocr: None }
    }

    pub fn sua(m: &MoHinhKho, khoa: &BTreeMap<String, String>) -> Self {
        Self { sua: Some(m.ma.clone()), m: m.clone(), khoa: pf::khoa_mo_hinh(khoa, m).to_string(), ds_model: Vec::new(), thu: None, kq_thu: None, loi: None, mo_luc: Instant::now(), tim_ocr: None, ds_ocr: None }
    }

    fn thu_ket_noi(&mut self, ctx: &egui::Context) {
        let (m, khoa, ctx) = (self.m.clone(), self.khoa.clone(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            let kq = {
                m.ket_noi(&pf::GioiHan::default(), &khoa).liet_ke_model().map(|ds| (format!("Kết nối được · {} model · {:.1} s", ds.len(), t.elapsed().as_secs_f32()).replace('.', ","), ds)).map_err(|e| e.to_string())
            };
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.kq_thu = None;
        self.thu = Some(nhan);
    }

    /// Liệt kê bộ đọc OCR có sẵn trên project của file khoá (không tạo mới).
    fn tim_bo_doc(&mut self, ctx: &egui::Context) {
        let (khoa, ctx) = (self.m.lo_file_khoa.clone(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = gui.send(ocr::BoDocOcr::moi(&khoa, "").liet_ke());
            ctx.request_repaint();
        });
        self.ds_ocr = None;
        self.tim_ocr = Some(nhan);
    }

    fn nhan_tim_ocr(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.tim_ocr else { return };
        match n.try_recv() {
            Ok(kq) => {
                self.tim_ocr = None;
                // Chưa nhập và chỉ có 1 bộ đọc đang bật → chọn luôn
                if let Ok(ds) = &kq {
                    let bat: Vec<&BoDocCo> = ds.iter().filter(|b| b.bat).collect();
                    if self.m.ocr.bo_doc.trim().is_empty() && bat.len() == 1 {
                        self.m.ocr.bo_doc = bat[0].gia_tri();
                    }
                }
                self.ds_ocr = Some(kq);
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => self.tim_ocr = None,
        }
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

    /// Kết quả Test kết nối trong hộp để bảng ngoài hiện theo: (mã mô hình, kết quả rút gọn "x s").
    /// `ma_luu` = mã vừa lưu (mô hình mới chưa có mã trước khi Lưu).
    pub fn ket_qua_thu(&self, ma_luu: Option<&str>) -> Option<(String, Result<String, String>)> {
        let ma = ma_luu.or(self.sua.as_deref())?.to_string();
        // "Kết nối được · 12 model · 1,2 s" → "1,2 s" (bảng chỉ cần thời gian, chấm xanh là đủ biết gọi được)
        let kq = self.kq_thu.clone()?.map(|c| c.rsplit(" · ").next().unwrap_or(&c).to_string());
        Some((ma, kq))
    }

    fn kiem(&self) -> Option<String> {
        if self.m.ten.trim().is_empty() {
            return Some("Nhập tên mô hình".into());
        }
        match self.m.loai {
            LoaiMoHinh::NoiBo if self.m.dia_chi.trim().is_empty() => Some("Nhập địa chỉ máy chủ".into()),
            LoaiMoHinh::Gemini if self.m.xac_thuc_json && self.m.lo_file_khoa.trim().is_empty() => Some("Chọn file khoá JSON (service account)".into()),
            LoaiMoHinh::Gemini if self.m.dung_json() && self.m.ocr.bat && self.m.ocr.bo_doc.trim().is_empty() => Some("Nhập Bộ đọc OCR hoặc bấm Tìm bộ đọc".into()),
            LoaiMoHinh::Gemini if self.m.dung_json() && self.m.ocr.bat => ocr::ten_bo_doc(&self.m.ocr.bo_doc, "du-an").err(),
            l if l != LoaiMoHinh::NoiBo && !self.m.xac_thuc_json && !self.m.dia_chi.trim().is_empty() && !self.m.dia_chi.trim().starts_with("https://") => Some("Địa chỉ riêng của dịch vụ đám mây phải bắt đầu bằng https://".into()),
            _ => None,
        }
    }
}

/// Vẽ hộp; trả mã mô hình vừa lưu (thêm hoặc sửa). `Some(None)` = đóng không lưu.
pub fn ve_hop(ctx: &egui::Context, hop: &mut HopMoHinh, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> Option<Option<String>> {
    hop.nhan_thu(ctx);
    hop.nhan_tim_ocr(ctx);
    let tieu_de = if hop.sua.is_some() { format!("Sửa mô hình · {}", ten_loai(hop.m.loai)) } else { format!("Thêm mô hình · {}", ten_loai(hop.m.loai)) };
    let dang_thu = hop.thu.is_some();
    let dang_tim = hop.tim_ocr.is_some();
    let mut thu = false;
    let mut tim = false;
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
                // Gemini: xác thực bằng khoá API hoặc file JSON service account (gửi theo lô cần file JSON)
                LoaiMoHinh::Gemini if m.xac_thuc_json => {
                    o_xac_thuc(ui, rh, m);
                    o_file_khoa(ui, rh, m);
                    o_vung(ui, rh, m);
                }
                _ => {
                    if m.loai == LoaiMoHinh::Gemini {
                        o_xac_thuc(ui, rh, m);
                    }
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
            o_du_lieu_gui(ui, rh, m);
            if m.loai == LoaiMoHinh::Gemini {
                o_lay_vung(ui, rh, m);
                o_suy_nghi(ui, rh, m);
                tim = o_doi_chieu_ocr(ui, rh, m, hop.ds_ocr.as_ref(), dang_tim);
            }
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
    if tim {
        hop.tim_bo_doc(ctx);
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

/// Ô dữ liệu gửi mô hình: PDF (cả file / dải trang, 1 yêu cầu) hay chỉ ảnh 1 trang (máy chủ không nhận PDF, vd Vintern).
fn o_du_lieu_gui(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
    khung::truong(ui, rh, "Dữ liệu gửi", |ui| {
        let mut anh = m.chi_anh();
        ui.horizontal(|ui| {
            let a = ui.radio_value(&mut anh, false, "PDF").on_hover_text("Gửi cả file PDF (hoặc dải trang chọn ở Nâng cao của đầu vào) trong 1 yêu cầu");
            let b = ui.radio_value(&mut anh, true, "Ảnh (1 trang)").on_hover_text("Máy chủ chỉ đọc ảnh: mỗi file gửi ảnh trang đầu (hoặc trang chọn ở Nâng cao của đầu vào)");
            if a.changed() || b.changed() {
                m.gui_anh = Some(anh);
            }
        });
    });
}

/// Đối chiếu OCR (Document AI): công tắc (khoá khi không phải service account, kèm lý do), ô Bộ đọc OCR + nút Tìm bộ đọc
/// (chỉ liệt kê bộ đọc có sẵn trên project của khoá), chi phí / thời gian. Trả `true` khi bấm Tìm bộ đọc.
/// Tuỳ chọn "Lấy vùng giá trị để tô khi rà soát" (mặc định bật; chỉ Gemini đời 3 trở lên).
/// Gemini: tick "Suy nghĩ trước khi trả lời" (mặc định bật). Tắt rẻ hơn nhiều, có thể kém chính xác ở ô khó.
fn o_suy_nghi(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
    if m.loai != LoaiMoHinh::Gemini {
        return;
    }
    khung::truong(ui, rh, "Suy nghĩ", |ui| {
        ui.vertical(|ui| {
            let mut bat = !m.tat_suy_nghi;
            if crate::giao_dien::khung_hop::o_tick(ui, &mut bat, "Suy nghĩ trước khi trả lời")
                .on_hover_text("Mô hình suy luận trước khi điền mẫu. Token suy nghĩ tính giá như token trả lời: với gemini-2.5-flash chiếm ~90% phần trả lời (~2/3 chi phí). Tắt: 2.x Flash không suy nghĩ, 2.x Pro và đời 3 suy nghĩ ít nhất.")
                .changed()
            {
                m.tat_suy_nghi = !bat;
            }
            khung::ghi_chu(ui, rh, "Tắt: rẻ hơn khoảng 2/3 · có thể kém chính xác ở ô khó — chạy thử vài chục file trước", khung::mau_phu(rh));
        });
    });
}

fn o_lay_vung(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
    let ly_do = m.ly_do_khong_khung();
    khung::truong(ui, rh, "Vùng giá trị", |ui| {
        ui.vertical(|ui| {
            let mut bat = !m.ocr.tat_khung;
            ui.add_enabled_ui(ly_do.is_none(), |ui| {
                if crate::giao_dien::khung_hop::o_tick(ui, &mut bat, "Lấy vùng giá trị để tô khi rà soát")
                    .on_hover_text("Mô hình trả thêm khung (và số trang) chứa giá trị từng trường; bấm 1 ô trong bảng Kết quả bóc thì tô vùng đó trên PDF. Khung chỉ dùng để tô, không ghi vào Excel / Sheet.")
                    .changed()
                {
                    m.ocr.tat_khung = !bat;
                }
            });
            match ly_do {
                Some(l) => khung::ghi_chu(ui, rh, l, khung::mau_phu(rh)),
                None => khung::ghi_chu(ui, rh, "Thêm khoảng 200 token trả lời mỗi file · có đối chiếu OCR thì ưu tiên vùng theo OCR", khung::mau_phu(rh)),
            }
        });
    });
}

fn o_doi_chieu_ocr(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho, ds: Option<&KetQuaTimOcr>, dang_tim: bool) -> bool {
    let mut tim = false;
    let ly_do = m.ly_do_khong_ocr();
    khung::truong(ui, rh, "Đối chiếu OCR", |ui| {
        ui.vertical(|ui| {
            ui.add_enabled_ui(ly_do.is_none(), |ui| {
                crate::giao_dien::khung_hop::o_tick(ui, &mut m.ocr.bat, "Đối chiếu OCR (Document AI)")
                    .on_hover_text("Sau khi đọc mỗi file, OCR đúng các trang đã gửi mô hình rồi so từng ô với chữ OCR: chấm điểm tin cậy, ghi gợi ý sửa vào ghi chú ô (\"OCR đọc: …\")");
            });
            match ly_do {
                Some(l) => khung::ghi_chu(ui, rh, l, khung::mau_phu(rh)),
                None => khung::ghi_chu(ui, rh, &format!("{} · không tính lượt riêng · gửi theo lô: OCR lúc nhận kết quả lô", ocr::CHI_PHI), khung::mau_phu(rh)),
            }
        });
    });
    if ly_do.is_some() || !m.ocr.bat {
        return false;
    }
    khung::truong(ui, rh, "Bộ đọc OCR", |ui| {
        ui.horizontal(|ui| {
            ui.add(khung::o_nhap(rh, &mut m.ocr.bo_doc).desired_width(ui.available_width() - kh_co(96.0)).hint_text("us/<mã bộ đọc> hoặc projects/…/locations/us/processors/…"));
            let co_khoa = !m.lo_file_khoa.trim().is_empty();
            if ui.add_enabled(co_khoa && !dang_tim, egui::Button::new(if dang_tim { "Đang tìm…" } else { "Tìm bộ đọc" })).on_hover_text("Liệt kê bộ đọc OCR có sẵn trên project của file khoá (vùng us, eu). App không tự tạo bộ đọc.").clicked() {
                tim = true;
            }
        });
    });
    match ds {
        Some(Ok(ds)) if ds.is_empty() => khung::truong(ui, rh, "", |ui| {
            khung::ghi_chu(ui, rh, "Project của khoá chưa có bộ đọc OCR nào — tạo trong Google Cloud (Document AI › Enterprise Document OCR) rồi bấm Tìm lại", khung::mau_loi(rh));
        }),
        Some(Ok(ds)) => khung::truong(ui, rh, "", |ui| {
            ui.vertical(|ui| {
                for b in ds {
                    let chu = format!("{} · {}{}", b.ten_hien, b.vung, if b.bat { "" } else { " (đang tắt)" });
                    if ui.selectable_label(m.ocr.bo_doc.trim() == b.gia_tri(), chu).clicked() {
                        m.ocr.bo_doc = b.gia_tri();
                    }
                }
            });
        }),
        Some(Err(e)) => khung::truong(ui, rh, "", |ui| khung::ghi_chu(ui, rh, &format!("Không tìm được bộ đọc: {e}"), khung::mau_loi(rh))),
        None => {}
    }
    tim
}

/// Ô chọn xác thực của Gemini gửi luôn: khoá API / file JSON service account.
fn o_xac_thuc(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
    khung::truong(ui, rh, "Xác thực", |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut m.xac_thuc_json, false, "Khoá API");
            ui.radio_value(&mut m.xac_thuc_json, true, "File JSON (service account)");
        });
    });
}

/// Ô file khoá JSON service account + nút Chọn….
fn o_file_khoa(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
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
}

/// Ô vùng Vertex (trống = global).
fn o_vung(ui: &mut egui::Ui, rh: bool, m: &mut MoHinhKho) {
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
    if hop.khoa.trim().is_empty() || m.dung_json() {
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
    /// Hộp chọn loại khi bấm "Thêm mô hình".
    chon_loai: bool,
    thu: KiemTraMoHinh,
}

/// Kết quả "Kiểm tra" theo mã mô hình (chạy nền, nhận ở khung hình sau).
#[derive(Default)]
pub struct KiemTraMoHinh {
    cho: Vec<(String, Receiver<Result<String, String>>)>,
    pub kq: std::collections::HashMap<String, Result<String, String>>,
}

impl KiemTraMoHinh {
    pub fn dang(&self, ma: &str) -> bool {
        self.cho.iter().any(|(m, _)| m == ma)
    }

    pub fn dang_bat_ky(&self) -> bool {
        !self.cho.is_empty()
    }

    /// Gọi thử mô hình `k` (liệt kê model) với giới hạn `g`.
    pub fn chay(&mut self, ctx: &egui::Context, k: &MoHinhKho, g: &pf::GioiHan, khoa: &BTreeMap<String, String>) {
        let (k, g, khoa_api, ctx) = (k.clone(), *g, pf::khoa_mo_hinh(khoa, k).to_string(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        let ma = k.ma.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            let kq = {
                k.ket_noi(&g, &khoa_api).liet_ke_model().map(|_| format!("{:.1} s", t.elapsed().as_secs_f32()).replace('.', ",")).map_err(|e| e.to_string())
            };
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.kq.remove(&ma);
        self.cho.retain(|(m, _)| *m != ma);
        self.cho.push((ma, nhan));
    }

    /// Ghi kết quả thử từ nơi khác (Test kết nối trong hộp sửa mô hình); đang kiểm tra thì giữ lượt đang chạy.
    pub fn dat(&mut self, ma: String, kq: Result<String, String>) {
        if !self.dang(&ma) {
            self.kq.insert(ma, kq);
        }
    }

    pub fn nhan(&mut self, ctx: &egui::Context) {
        let mut con = Vec::new();
        for (ma, n) in self.cho.drain(..) {
            match n.try_recv() {
                Ok(kq) => {
                    self.kq.insert(ma, kq);
                }
                Err(TryRecvError::Empty) => con.push((ma, n)),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if !con.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.cho = con;
    }

    /// Chữ + màu trạng thái của mô hình `k`: đang thử / kết quả lần thử / thiếu khoá / chưa kiểm tra.
    pub fn trang_thai(&self, k: &MoHinhKho, khoa: &BTreeMap<String, String>) -> (String, Option<bool>) {
        if self.dang(&k.ma) {
            return ("Đang kiểm tra…".into(), None);
        }
        match self.kq.get(&k.ma) {
            Some(Ok(c)) => (c.clone(), Some(true)),
            Some(Err(e)) => (e.clone(), Some(false)),
            None if !k.da_cai(pf::khoa_mo_hinh(khoa, k)) => (
                match k.loai {
                    LoaiMoHinh::NoiBo => "Thiếu địa chỉ",
                    _ if k.xac_thuc_json => "Thiếu khoá JSON",
                    _ => "Chưa có khoá",
                }
                .into(),
                Some(false),
            ),
            None => ("Chưa kiểm tra".into(), None),
        }
    }
}

/// Tên ngắn của loại (nhãn loại, nhóm menu).
pub fn ten_ngan(l: LoaiMoHinh) -> &'static str {
    match l {
        LoaiMoHinh::NoiBo => "Nội bộ",
        LoaiMoHinh::Gemini => "Gemini",
        LoaiMoHinh::Claude => "Claude",
        LoaiMoHinh::Gpt => "GPT",
        LoaiMoHinh::OpenRouter => "OpenRouter",
    }
}

/// (màu chữ / icon, màu nền, icon) của loại.
pub fn mau_loai(l: LoaiMoHinh) -> (egui::Color32, egui::Color32, &'static str) {
    use egui::Color32 as C;
    match l {
        LoaiMoHinh::NoiBo => (C::from_rgb(0x14, 0x78, 0x78), C::from_rgb(0xda, 0xf2, 0xf2), "pf_may"),
        LoaiMoHinh::Gemini => (C::from_rgb(0x00, 0x66, 0xcc), C::from_rgb(0xe0, 0xf0, 0xff), "pf_sao4"),
        LoaiMoHinh::Claude => (C::from_rgb(0xca, 0x6c, 0x0f), C::from_rgb(0xff, 0xe8, 0xcc), "pf_hoa"),
        LoaiMoHinh::Gpt => (C::from_rgb(0x3e, 0x86, 0x35), C::from_rgb(0xe9, 0xf7, 0xdf), "pf_vong"),
        LoaiMoHinh::OpenRouter => (C::from_rgb(0x6a, 0x6e, 0x73), C::from_rgb(0xed, 0xed, 0xed), "pf_re"),
    }
}

/// Ô icon 32 màu theo loại.
pub fn o_loai(ui: &mut egui::Ui, l: LoaiMoHinh) {
    let (m, n, ic) = mau_loai(l);
    hd::o_icon(ui, ic, n, m);
}

/// Dòng phụ ngắn: địa chỉ (máy chủ nội bộ, địa chỉ riêng) / "bucket · vùng" (theo lô) / "API mặc định".
pub fn dia_chi_ngan(m: &MoHinhKho) -> String {
    match m.loai {
        LoaiMoHinh::Gemini if m.xac_thuc_json => format!("Service account · {}", if m.lo_vung.trim().is_empty() { "global" } else { m.lo_vung.trim() }),
        _ if m.dia_chi.trim().is_empty() => "API mặc định".into(),
        _ => m.dia_chi.trim().into(),
    }
}

/// Mô hình trong Kho sắp theo loại (thứ tự `CAC_LOAI`) rồi tên.
pub fn sap_xep(ds: &[MoHinhKho]) -> Vec<MoHinhKho> {
    let mut v = ds.to_vec();
    v.sort_by(|a, b| CAC_LOAI.iter().position(|l| *l == a.loai).cmp(&CAC_LOAI.iter().position(|l| *l == b.loai)).then_with(|| a.ten.cmp(&b.ten)));
    v
}

/// Hộp chọn loại khi thêm mô hình mới: `Some(Some(l))` = chọn, `Some(None)` = đóng.
pub fn ve_chon_loai(ctx: &egui::Context) -> Option<Option<LoaiMoHinh>> {
    let mut dong = false;
    let mut chon = None;
    let ph = crate::giao_dien::rh::hop(ctx, "kho_mh_chon_loai", egui::vec2(520.0, 0.0), "Thêm mô hình đọc", &mut dong, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 18 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("Chọn loại mô hình. Mô hình được lưu vào Kho đám mây, profile nào cũng chọn lại được.").font(crate::giao_dien::rh::chu(13.0)).color(crate::giao_dien::rh::CHU_PHU));
            ui.add_space(8.0);
            for l in CAC_LOAI {
                let (r, bam) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::click());
                if bam.hovered() {
                    ui.painter().rect_filled(r, 12.0, crate::giao_dien::rh::NEN);
                }
                let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(10.0, 10.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                con.spacing_mut().item_spacing.x = 12.0;
                o_loai(&mut con, l);
                hd::ten2(&mut con, ten_loai(l), mo_ta_loai(l), None, false);
                if bam.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chon = Some(l);
                }
            }
        });
    });
    if let Some(l) = chon {
        return Some(Some(l));
    }
    (dong || ph.should_close()).then_some(None)
}

fn mo_ta_loai(l: LoaiMoHinh) -> &'static str {
    match l {
        LoaiMoHinh::NoiBo => "Máy chủ OpenAI-compatible trong mạng nội bộ (vLLM, Ollama…)",
        LoaiMoHinh::Gemini => "Google Gemini — khoá API hoặc file JSON service account (gửi theo lô)",
        LoaiMoHinh::Claude => "Anthropic Claude (API key)",
        LoaiMoHinh::Gpt => "OpenAI GPT (API key)",
        LoaiMoHinh::OpenRouter => "OpenRouter — nhiều mô hình qua một khoá",
    }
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

/// Thẻ "Mô hình đọc (n)" trong Cấu hình › Kho đám mây: lọc theo loại (nút bo tròn có màu), bảng Tên · Loại · Model ·
/// Trạng thái (Kiểm tra, ✎, ⋯ Xoá), ghi chú cuối thẻ.
pub fn ve_the(ui: &mut egui::Ui, st: &mut TrangThaiMoHinh, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
    if let Some(hop) = &mut st.hop {
        let kq = ve_hop(ui.ctx(), hop, ch, khoa);
        if let Some((ma, k)) = hop.ket_qua_thu(kq.clone().flatten().as_deref()) {
            st.thu.dat(ma, k);
        }
        if kq.is_some() {
            st.hop = None;
        }
    }
    if st.chon_loai {
        if let Some(kq) = ve_chon_loai(ui.ctx()) {
            st.chon_loai = false;
            if let Some(l) = kq {
                st.hop = Some(HopMoHinh::them(l));
            }
        }
    }
    st.thu.nhan(ui.ctx());
    let mut them = false;
    let mut viec: Option<(String, u8)> = None;
    let tong = ch.ds_mo_hinh.len();
    crate::chuc_nang::cau_hinh::gui::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Kho mô hình OCR").font(crate::giao_dien::rh::dam(16.0)).color(crate::giao_dien::rh::CHU));
            ui.label(RichText::new(format!("({tong})")).font(crate::giao_dien::rh::chu(13.0)).color(crate::giao_dien::rh::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                them = hd::pill(ui, "Thêm mô hình", Some("pf_cong"), false, hd::KieuPill::VienXanh, true, true).clicked();
            });
        },
        |ui| {
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                let xanh = crate::giao_dien::chu_de::nhan(ui.ctx());
                if hd::chip(ui, &format!("Tất cả · {tong}"), None, st.loc.is_none(), xanh.chinh, xanh.nhat).clicked() {
                    st.loc = None;
                }
                for l in CAC_LOAI {
                    let dem = ch.ds_mo_hinh.iter().filter(|m| m.loai == l).count();
                    if dem == 0 {
                        continue;
                    }
                    let (m, n, ic) = mau_loai(l);
                    if hd::chip(ui, &format!("{} · {dem}", ten_ngan(l)), Some(ic), st.loc == Some(l), m, n).clicked() {
                        st.loc = Some(l);
                    }
                }
            });
            ui.add_space(8.0);
            let cot = [hd::cot(32.0, true, ""), hd::cot_gian("Tên"), hd::cot(110.0, false, "Loại"), hd::cot(150.0, false, "Model"), hd::cot(200.0, false, "Trạng thái"), hd::cot(100.0, false, "Hành động")];
            let ds: Vec<MoHinhKho> = sap_xep(&ch.ds_mo_hinh).into_iter().filter(|m| st.loc.is_none_or(|l| m.loai == l)).collect();
            if ds.is_empty() {
                hd::trong(ui, "Chưa có mô hình nào — bấm Thêm mô hình.");
            } else {
                hd::dau_cot(ui, &cot);
            }
            for (i, m) in ds.iter().enumerate() {
                let (tt, ok) = st.thu.trang_thai(m, khoa);
                let dang = st.thu.dang(&m.ma);
                hd::dong(ui, &cot, i == 0, |c, ui| match c {
                    // Bấm icon / tên = mở sửa
                    0 => {
                        o_loai(ui, m.loai);
                        if hd::bam_sua(ui, ui.min_rect(), ("mh_ic", &m.ma), "Sửa mô hình") {
                            viec = Some((m.ma.clone(), 0));
                        }
                    }
                    1 => {
                        let r = hd::ten2(ui, &m.ten, &dia_chi_ngan(m), None, false);
                        if hd::bam_sua(ui, r.rect, ("mh_ten", &m.ma), "Sửa mô hình") {
                            viec = Some((m.ma.clone(), 0));
                        }
                    }
                    2 => {
                        let (mm, n, _) = mau_loai(m.loai);
                        hd::nhan_loai(ui, ten_ngan(m.loai), mm, n);
                    }
                    3 => {
                        hd::chu(ui, &m.model_dung(), crate::giao_dien::rh::CHU_VUA);
                    }
                    4 => {
                        hd::cham(ui, &tt, ok);
                    }
                    _ => {
                        if !dang && hd::link(ui, "Kiểm tra").on_hover_text("Gọi thử mô hình (liệt kê model)").clicked() {
                            viec = Some((m.ma.clone(), 2));
                        }
                        if hd::nut_ic(ui, "pf_rac", "Xoá mô hình", true).clicked() {
                            viec = Some((m.ma.clone(), 1));
                        }
                    }
                });
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Máy chủ nội bộ và tài khoản API chung một bảng, sắp theo loại (icon + màu). Profile nào cũng chọn lại từ đây.").font(crate::giao_dien::rh::chu(12.5)).color(crate::giao_dien::rh::CHU_PHU));
            ui.add_space(6.0);
        },
    );
    // Xoá: popup xác nhận (kèm các profile sẽ bị gỡ mô hình)
    if let Some(ma) = st.hoi_xoa.clone() {
        let ten = ch.ds_mo_hinh.iter().find(|m| m.ma == ma).map_or_else(|| ma.clone(), |m| m.ten.clone());
        let dung = profile_dung(ch, &ma);
        let cau = if dung.is_empty() { format!("Xoá mô hình {ten} khỏi Kho đám mây?") } else { format!("Xoá mô hình {ten}? Sẽ gỡ khỏi profile: {}", dung.join(", ")) };
        match crate::giao_dien::kho_dam_may::xac_nhan_xoa(ui.ctx(), "Xoá mô hình", &cau) {
            Some(true) => {
                xoa(ch, khoa, &ma);
                st.hoi_xoa = None;
            }
            Some(false) => st.hoi_xoa = None,
            None => {}
        }
    }
    if them {
        st.chon_loai = true;
    }
    match viec {
        Some((ma, 0)) => {
            if let Some(m) = ch.ds_mo_hinh.iter().find(|m| m.ma == ma) {
                st.hop = Some(HopMoHinh::sua(m, khoa));
            }
        }
        Some((ma, 1)) => st.hoi_xoa = Some(ma),
        Some((ma, _)) => {
            if let Some(m) = ch.ds_mo_hinh.iter().find(|m| m.ma == ma).cloned() {
                let g = pf::GioiHan::tu_mau(&ch.nang_cao, m.loai);
                st.thu.chay(ui.ctx(), &m, &g, khoa);
            }
        }
        None => {}
    }
}
