//! Tab Trường dữ liệu (prototype `#boc-tach-truong-b`, `-b-thu`): bảng trường chỉ xem (2/3) | PDF (1/3) có thanh
//! ‹ file › · Thử đọc · thu phóng; dải "Kết quả đọc thử" ngang toàn bề rộng ở đáy. Thử đọc không trừ lượt chạy.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke};

use super::xem_pdf::XemPdf;
use super::{hop_loai, FilePdf, Hop, ManBocTach};
use crate::chuc_nang::boc_tach::core::chay::{doc_file, KetQua};
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::{ChuanHoa, LoaiTaiLieu};
use crate::chung::cau_hinh::CauHinhBocTach;
use super::kieu_red_hat::{mau_noi, the};
use crate::giao_dien::bang_kieu::BangKieu;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, NUT_HOVER, VIEN_NHAT, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::rh::{self, KieuNut};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};

fn cao_dau() -> f32 { chu_de::khung(30.0) }
fn rong_so() -> f32 { chu_de::khung(34.0) }
fn cao_dong_thu() -> f32 { chu_de::khung(28.0) }
const NEN_CHIP: Color32 = Color32::from_rgb(0xEF, 0xEF, 0xEF);

/// Bề rộng mặc định cột của dải Kết quả đọc thử (như prototype; Trích yếu rộng nhất).
fn rong_mac_dinh(bien: &str) -> f32 {
    match bien {
        "ten_file" => 140.0,
        "so_trang" => 82.0,
        "loai_van_ban" => 110.0,
        "so_ky_hieu" => 130.0,
        "ngay_thang" | "ngay_ky" => 100.0,
        "tac_gia" => 190.0,
        "trich_yeu" | "noi_dung" => 340.0,
        _ => 140.0,
    }
}

/// Bề rộng mặc định cột bảng Kết quả bóc (thêm cột #).
pub(crate) fn rong_mac_dinh_kq(bien: &str) -> f32 {
    match bien {
        "stt" => 44.0,
        super::ket_qua::COT_THOI_GIAN | super::ket_qua::COT_TOKEN_VAO | super::ket_qua::COT_TOKEN_RA | super::ket_qua::COT_DO_TIN_CAY => 92.0,
        _ => rong_mac_dinh(bien),
    }
}

struct DangThu {
    i_file: usize,
    nhan: Receiver<Result<KetQua, String>>,
    bat_dau: Instant,
}

pub(crate) struct TabTruong {
    /// Trường đang chọn (dòng bảng / cột dải đọc thử).
    pub chon: usize,
    pub i_file: usize,
    rong_ten: f32,
    rong_chuan: f32,
    pub xem: XemPdf,
    thu: Option<DangThu>,
    kq_thu: Option<(usize, Result<KetQua, String>)>,
    pub gon_thu: bool,
    rong_cot_thu: BTreeMap<String, f32>,
}

impl Default for TabTruong {
    fn default() -> Self {
        Self { chon: 0, i_file: 0, rong_ten: 190.0, rong_chuan: 170.0, xem: XemPdf::moi(), thu: None, kq_thu: None, gon_thu: false, rong_cot_thu: BTreeMap::new() }
    }
}

impl TabTruong {
    /// Đổi thư mục / danh sách file: về file đầu, bỏ kết quả thử.
    pub fn dat_lai_file(&mut self) {
        self.i_file = 0;
        self.bo_ket_qua_thu();
    }

    /// Đổi loại tài liệu / mô hình: kết quả thử cũ không còn đúng.
    pub fn bo_ket_qua_thu(&mut self) {
        self.thu = None;
        self.kq_thu = None;
    }

    pub fn file_xem<'a>(&self, files: &'a [FilePdf]) -> Option<&'a FilePdf> {
        files.get(self.i_file.min(files.len().saturating_sub(1)))
    }

    /// Giây đọc 1 trang theo lần Thử đọc gần nhất (ước tính ở dòng đáy).
    pub fn giay_moi_trang(&self) -> Option<f32> {
        match &self.kq_thu {
            Some((_, Ok(kq))) if !kq.tho.is_empty() => Some(kq.thoi_gian.as_secs_f32() / kq.tho.len() as f32),
            _ => None,
        }
    }

    fn nhan_thu(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.thu else { return };
        match t.nhan.try_recv() {
            Ok(kq) => {
                self.kq_thu = Some((t.i_file, kq));
                self.thu = None;
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => self.thu = None,
        }
    }

    fn thu_doc(&mut self, ctx: &egui::Context, f: &FilePdf, loai: &LoaiTaiLieu, anh: crate::chuc_nang::boc_tach::core::anh::CauHinhAnh, kn: crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi) {
        let (gui, nhan) = mpsc::channel();
        let (pdf, loai, ctx2) = (f.duong_dan.clone(), loai.clone(), ctx.clone());
        std::thread::spawn(move || {
            let kq = doc_file(&pdf, &loai, &anh, &kn, &AtomicBool::new(false)).map_err(|e| e.to_string());
            let _ = gui.send(kq);
            ctx2.request_repaint();
        });
        self.kq_thu = None;
        self.thu = Some(DangThu { i_file: self.i_file, nhan, bat_dau: Instant::now() });
    }
}

pub(crate) fn ve(m: &mut ManBocTach, ui: &mut egui::Ui, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
    m.truong.nhan_thu(ui.ctx());
    let Some(loai) = m.loai_chon().cloned() else { return };
    m.truong.chon = m.truong.chon.min(loai.truong.len().saturating_sub(1));
    m.truong.i_file = m.truong.i_file.min(m.files.len().saturating_sub(1));
    let file = m.truong.file_xem(&m.files).cloned();
    let cao_thu = if m.truong.gon_thu { cao_dong_thu() } else { 150.0 };
    let mut p_thu = egui::Panel::bottom("bt_thu").frame(egui::Frame::new().fill(Color32::WHITE)).resizable(!m.truong.gon_thu).size_range(60.0..=360.0).default_size(cao_thu);
    if m.truong.gon_thu {
        p_thu = p_thu.exact_size(cao_dong_thu());
    }
    p_thu.show(ui, |ui| dai_thu(m, ui, &loai, file.as_ref()));
    let rong_pdf = (ui.available_width() / 3.0).round();
    egui::Panel::right("bt_pdf").resizable(true).default_size(rong_pdf).size_range(240.0..=ui.available_width() * 0.7).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
        let r = ui.max_rect();
        ui.painter().vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        khung_pdf(m, ui, &loai, file.as_ref(), cfg, khoa);
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| bang(m, ui, &loai));
}

/// Tab Trường dữ liệu ở mẫu Red Hat: bảng trường, PDF và dải đọc thử, mỗi khối một tấm trắng bo góc cách nhau `khe`.
pub(crate) fn ve_rh(m: &mut ManBocTach, ui: &mut egui::Ui, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, bk: &BangKieu, sp: egui::Vec2) {
    m.truong.nhan_thu(ui.ctx());
    let Some(loai) = m.loai_chon().cloned() else { return };
    m.truong.chon = m.truong.chon.min(loai.truong.len().saturating_sub(1));
    m.truong.i_file = m.truong.i_file.min(m.files.len().saturating_sub(1));
    let file = m.truong.file_xem(&m.files).cloned();
    let khe = bk.khe;
    // `khe` nằm trong panel nên mép kéo rơi đúng vào khe giữa hai khối
    let cao_thu = if m.truong.gon_thu { cao_dong_thu() } else { 150.0 };
    let khung_duoi = egui::Frame::new().inner_margin(egui::Margin { top: khe as i8, ..egui::Margin::ZERO });
    let mut p_thu = egui::Panel::bottom("bt_thu_rh").show_separator_line(false).frame(khung_duoi).resizable(!m.truong.gon_thu).size_range(60.0 + khe..=360.0 + khe).default_size(cao_thu + khe);
    if m.truong.gon_thu {
        p_thu = p_thu.exact_size(cao_dong_thu() + khe);
    }
    p_thu.show(ui, |ui| {
        the(ui, bk, egui::Margin::ZERO, true, |ui| {
            ui.spacing_mut().item_spacing = sp;
            dai_thu(m, ui, &loai, file.as_ref());
        });
    });
    let rong_pdf = (ui.available_width() / 3.0).round();
    egui::Panel::right("bt_pdf_rh")
        .show_separator_line(false)
        .resizable(true)
        .default_size(rong_pdf + khe)
        .size_range(240.0 + khe..=ui.available_width() * 0.7 + khe)
        .frame(egui::Frame::new().inner_margin(egui::Margin { left: khe as i8, ..egui::Margin::ZERO }))
        .show(ui, |ui| {
            the(ui, bk, egui::Margin::ZERO, true, |ui| {
                ui.spacing_mut().item_spacing = sp;
                khung_pdf(m, ui, &loai, file.as_ref(), cfg, khoa);
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
        the(ui, bk, egui::Margin::ZERO, true, |ui| {
            ui.spacing_mut().item_spacing = sp;
            bang(m, ui, &loai);
        });
    });
}

/// Bảng trường chỉ xem: # | Tên cột + chip biến | Mô tả (Câu lệnh) | Chuẩn hoá ✎.
fn bang(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu) {
    let dang_chay = m.dang_chay();
    let mau = mau_noi(ui.ctx());
    let t = &mut m.truong;
    let khung = ui.available_rect_before_wrap();
    let rong_mo_ta = (khung.width() - rong_so() - t.rong_ten - t.rong_chuan).max(120.0);
    let x = [khung.left(), khung.left() + rong_so(), khung.left() + rong_so() + t.rong_ten, khung.left() + rong_so() + t.rong_ten + rong_mo_ta];
    // Tiêu đề
    let dau = Rect::from_min_size(khung.min, egui::vec2(khung.width(), cao_dau()));
    ui.allocate_rect(dau, Sense::hover());
    let p = ui.painter().clone();
    p.hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let f = egui::FontId::proportional(chu_de::co(12.0));
    for (i, ten) in ["#", "Tên cột"].iter().enumerate() {
        p.text(egui::pos2(x[i] + 12.0, dau.center().y), egui::Align2::LEFT_CENTER, *ten, f.clone(), CHU_PHU);
    }
    // "Mô tả (Câu lệnh)": link mở popup Câu lệnh
    let g1 = p.layout_no_wrap("Mô tả (".into(), f.clone(), CHU_PHU);
    let g2 = p.layout_no_wrap("Câu lệnh".into(), f.clone(), mau.lien_ket);
    let x_link = x[2] + 12.0 + g1.size().x;
    let r_link = Rect::from_min_size(egui::pos2(x_link, dau.center().y - g2.size().y / 2.0), g2.size());
    p.galley(egui::pos2(x[2] + 12.0, dau.center().y - g1.size().y / 2.0), g1, CHU_PHU);
    p.text(egui::pos2(r_link.right(), dau.center().y), egui::Align2::LEFT_CENTER, ")", f.clone(), CHU_PHU);
    let link = ui.interact(r_link, ui.scope_id().with("bt_link_cau_lenh"), Sense::click());
    link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Câu lệnh"));
    if link.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        p.hline(r_link.x_range(), r_link.bottom() - 1.0, Stroke::new(1.0, mau.lien_ket));
    }
    p.galley(r_link.min, g2, mau.lien_ket);
    let mo_cau_lenh = link.on_hover_text("Xem toàn văn câu lệnh gửi mô hình đọc").clicked();
    p.text(egui::pos2(x[3] + 12.0, dau.center().y), egui::Align2::LEFT_CENTER, "Chuẩn hoá", f.clone(), CHU_PHU);
    // ✎ mở popup Chỉnh sửa loại tài liệu
    let o_but = Rect::from_center_size(egui::pos2(dau.right() - 18.0, dau.center().y), egui::vec2(22.0, 22.0));
    let but = ui.interact(o_but, ui.scope_id().with("bt_sua_loai"), Sense::click());
    but.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Chỉnh sửa loại tài liệu"));
    if but.hovered() {
        p.rect_filled(o_but, 3.0, NUT_HOVER);
    }
    bt::ve(&p, o_but.shrink(4.0), BieuTuong::But, CHU_PHU);
    let mut mo_sua = but.on_hover_text(if dang_chay { "Đang bóc tách — chờ xong để sửa loại tài liệu" } else { "Chỉnh sửa loại tài liệu: tên cột, mô tả, chuẩn hoá, thứ tự" }).clicked();
    // Kéo ranh giới cột ở mép tiêu đề
    for (k, xx) in [(0usize, x[2]), (1, x[3])] {
        let o = Rect::from_center_size(egui::pos2(xx, dau.center().y), egui::vec2(8.0, cao_dau()));
        let keo = ui.interact(o, ui.scope_id().with(("bt_keo_cot", k)), Sense::drag());
        if keo.hovered() || keo.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            p.vline(xx, dau.y_range(), Stroke::new(1.0, mau.lien_ket));
        }
        let dx = keo.drag_delta().x;
        if dx != 0.0 {
            if k == 0 {
                t.rong_ten = (t.rong_ten + dx).clamp(120.0, 360.0);
            } else {
                t.rong_chuan = (t.rong_chuan - dx).clamp(130.0, 320.0);
            }
        }
    }
    // Các dòng
    let than = Rect::from_min_max(egui::pos2(khung.left(), dau.bottom()), khung.max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than));
    egui::ScrollArea::vertical().id_salt("bt_bang_truong").auto_shrink([false, false]).show(&mut con, |ui| {
        let f13 = egui::FontId::proportional(chu_de::co(13.0));
        for (i, tr) in loai.truong.iter().enumerate() {
            let mut job = egui::text::LayoutJob::simple(tr.mo_ta.clone(), f13.clone(), CHU, rong_mo_ta - 24.0);
            job.wrap.max_width = rong_mo_ta - 24.0;
            let g_mo_ta = ui.fonts_mut(|fo| fo.layout_job(job));
            let cao = (g_mo_ta.size().y + 22.0).max(chu_de::khung(56.0));
            let (r, ph) = ui.allocate_exact_size(egui::vec2(than.width(), cao), Sense::click());
            let p = ui.painter();
            if t.chon == i {
                p.rect_filled(r, 0.0, mau.nen_chon);
            } else if ph.hovered() {
                p.rect_filled(r, 0.0, mau.nen_re);
            }
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
            p.text(egui::pos2(x[0] + 12.0, r.top() + 11.0), egui::Align2::LEFT_TOP, (i + 1).to_string(), f13.clone(), CHU_PHU);
            p.text(egui::pos2(x[1] + 12.0, r.top() + 10.0), egui::Align2::LEFT_TOP, &tr.ten_cot, f13.clone(), CHU);
            // Chip biến {bien}
            let g = p.layout_no_wrap(format!("{{{}}}", tr.bien), egui::FontId::monospace(chu_de::co(11.0)), CHU_PHU);
            let chip = Rect::from_min_size(egui::pos2(x[1] + 10.0, r.top() + chu_de::khung(30.0)), g.size() + egui::vec2(10.0, 6.0));
            p.rect_filled(chip, CornerRadius::same(3), NEN_CHIP);
            p.galley(chip.min + egui::vec2(5.0, 3.0), g, CHU_PHU);
            p.galley(egui::pos2(x[2] + 12.0, r.top() + 10.0), g_mo_ta, CHU);
            let ten_ch = if tr.chuan_hoa == ChuanHoa::DanhSach { format!("Danh sách ({})", tr.danh_sach.len()) } else { tr.chuan_hoa.ten().to_string() };
            p.text(egui::pos2(x[3] + 12.0, r.top() + 10.0), egui::Align2::LEFT_TOP, ten_ch, f13.clone(), CHU);
            if tr.chuan_hoa == ChuanHoa::DanhSach {
                let mut job = egui::text::LayoutJob::single_section(tr.danh_sach.join(", "), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(11.0)), color: CHU_PHU, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width(t.rong_chuan - 24.0);
                let g = ui.fonts_mut(|fo| fo.layout_job(job));
                ui.painter().galley(egui::pos2(x[3] + 12.0, r.top() + chu_de::khung(30.0)), g, CHU_PHU);
            }
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, t.chon == i, &tr.ten_cot));
            if ph.clicked() {
                t.chon = i;
            }
            if ph.double_clicked() {
                mo_sua = true;
            }
        }
    });
    if mo_cau_lenh {
        m.hop = Some(Hop::CauLenh(false));
    }
    // Đang chạy / đang đọc lại: không sửa loại tài liệu (bộ trường phải giữ nguyên tới hết lần chạy)
    if mo_sua && !m.dang_chay() {
        if let Some(i) = m.loai {
            m.hop = Some(Hop::Sua(hop_loai::BanSua::moi(&m.ds_loai[i], i)));
        }
    }
}

/// Khung PDF: thanh 30 px "‹ tên file ›" · Thử đọc · − 100% +, dưới là các trang.
fn khung_pdf(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, file: Option<&FilePdf>, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
    let n_file = m.files.len();
    let dang_thu = m.truong.thu.is_some();
    let la_rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
    let thanh = Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), if la_rh { chu_de::khung(44.0) } else { cao_dau() }));
    ui.painter().hline(thanh.x_range(), thanh.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(thanh.shrink2(egui::vec2(8.0, 3.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    con.spacing_mut().item_spacing.x = 2.0;
    if bt::nut(&mut con, BieuTuong::TraiChevron, "File trước", m.truong.i_file > 0).clicked() {
        m.truong.i_file -= 1;
    }
    let ten = file.map_or(String::new(), |f| f.ten.clone());
    // Chỗ cho tên file = phần còn lại sau nút ›, nút Thử đọc (đo theo chữ dài nhất của nút ở mẫu đang dùng) và cụm thu phóng
    let rong_nut_thu = if la_rh { rh::rong_nut(con.painter(), "Đang đọc…", &rh::dam(13.0), Some(15.0), 14.0) } else { chu_de::khung(76.0) };
    let rong_ten = (con.available_width() - 24.0 - 6.0 - rong_nut_thu - 3.0 * 24.0 - chu_de::khung(44.0) - 24.0).max(40.0);
    let mut job = egui::text::LayoutJob::single_section(ten.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.5)), color: CHU, ..Default::default() });
    job.wrap = egui::text::TextWrapping::truncate_at_width(rong_ten);
    let g = con.fonts_mut(|fo| fo.layout_job(job));
    con.add(egui::Label::new(g).sense(Sense::hover())).on_hover_text(&ten);
    if bt::nut(&mut con, BieuTuong::PhaiChevron, "File sau", m.truong.i_file + 1 < n_file).clicked() {
        m.truong.i_file += 1;
    }
    con.add_space(6.0);
    // Thử đọc bằng mô hình thường đầu tiên của profile (profile chỉ có lô: Gemini thường trong Kho)
    let mo_hinh_thu = m.mo_hinh_don(cfg, khoa);
    let co_mo_hinh = mo_hinh_thu.is_some();
    let duoc_thu = co_mo_hinh && !dang_thu && file.is_some();
    let nhan_thu = if dang_thu { "Đang đọc…" } else { "Thử đọc" };
    let (goi_y, goi_y_tat) = ("Đọc thử file đang xem bằng mô hình đã chọn — không trừ lượt chạy", if dang_thu { "Đang đọc thử" } else { "Profile chưa có mô hình đọc thường dùng được" });
    let bam = if la_rh {
        rh::nut_xep(&mut con, nhan_thu, Some("chay_net"), KieuNut::Chinh, duoc_thu, 28.0).on_hover_text(if duoc_thu { goi_y } else { goi_y_tat }).clicked()
    } else {
        let nut = egui::Button::new(egui::RichText::new(nhan_thu).color(Color32::WHITE).size(chu_de::co(12.0))).fill(if co_mo_hinh && !dang_thu { XANH_LA } else { Color32::from_gray(0xB8) }).min_size(egui::vec2(chu_de::khung(76.0), chu_de::khung(22.0)));
        con.add_enabled(duoc_thu, nut).on_hover_text(goi_y).on_disabled_hover_text(goi_y_tat).clicked()
    };
    if bam {
        if let (Some(f), Some((_, kn, anh))) = (file, mo_hinh_thu) {
            m.truong.thu_doc(ui.ctx(), f, loai, anh, kn);
        }
    }
    con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let x = &mut m.truong.xem;
        // Bên phải nút +: trang vừa chiều cao khung (bố cục phải → trái)
        let vua = bt::nut(ui, BieuTuong::VuaCao, "Vừa chiều cao: cả trang nằm gọn trong khung", true);
        if x.dang_vua_cao() {
            ui.painter().rect_stroke(vua.rect.shrink(1.0), 3.0, Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_TAB_CHON), egui::StrokeKind::Inside);
        }
        if vua.clicked() {
            x.vua_chieu_cao();
        }
        if bt::nut(ui, BieuTuong::KinhCong, "Phóng to", x.co_the_to()).clicked() {
            x.phong_to();
        }
        ui.add_sized(egui::vec2(chu_de::khung(44.0), chu_de::khung(22.0)), egui::Label::new(egui::RichText::new(format!("{}%", x.ty_le())).size(chu_de::co(12.0))));
        if bt::nut(ui, BieuTuong::KinhTru, "Thu nhỏ", x.co_the_nho()).clicked() {
            x.thu_nho();
        }
    });
    ui.allocate_rect(thanh, Sense::hover());
    m.truong.xem.mo(file.map(|f| f.duong_dan.as_path()));
    let vung = Rect::from_min_max(egui::pos2(thanh.left() + 1.0, thanh.bottom()), ui.max_rect().max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
    m.truong.xem.ve(&mut con);
}

/// Dải "Kết quả đọc thử": tiêu đề + trạng thái, bảng 2 dòng (tên cột | giá trị); bấm cột → chọn trường.
fn dai_thu(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, file: Option<&FilePdf>) {
    let mn = mau_noi(ui.ctx());
    let t = &mut m.truong;
    let khung = ui.max_rect();
    let dau = Rect::from_min_size(khung.min, egui::vec2(khung.width(), cao_dong_thu()));
    let ph_dau = ui.interact(dau, ui.scope_id().with("bt_dau_thu"), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(dau, 0.0, mn.nen_tieu_de);
    p.hline(dau.x_range(), dau.top() + 0.5, Stroke::new(1.0, VIEN_NHAT));
    p.hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let gd = p.layout_no_wrap("Kết quả đọc thử".into(), egui::FontId::proportional(chu_de::co(12.5)), CHU);
    let x_tt = dau.left() + 12.0 + gd.size().x + 10.0;
    p.galley(egui::pos2(dau.left() + 12.0, dau.center().y - gd.size().y / 2.0), gd, CHU);
    let (tt, mau) = match (&t.thu, &t.kq_thu) {
        (Some(d), _) => (format!("Đang đọc {} · {} s", file.map_or("", |f| f.ten.as_str()), giay(d.bat_dau.elapsed())), CHU_PHU),
        (_, Some((i, Ok(kq)))) => {
            let ten = m.files.get(*i).map_or("", |f| f.ten.as_str());
            (format!("{ten} · {}/{} trường · đọc {} trang · {} s", kq.so_co(), loai.truong.len(), kq.tho.len(), giay(kq.thoi_gian)), CHU_PHU)
        }
        (_, Some((_, Err(e)))) => (format!("Lỗi: {e}"), DO),
        _ => ("Chưa đọc — bấm Thử đọc".into(), CHU_PHU),
    };
    let mut job = egui::text::LayoutJob::single_section(tt.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.0)), color: mau, ..Default::default() });
    job.wrap = egui::text::TextWrapping::truncate_at_width((dau.right() - 40.0 - x_tt).max(40.0));
    let g = ui.fonts_mut(|fo| fo.layout_job(job));
    p.galley(egui::pos2(x_tt, dau.center().y - g.size().y / 2.0), g, mau);
    if t.thu.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    // Thu / mở: icon gạch + mũi tên góc phải; bấm cả thanh cũng được
    bt::ve(&p, Rect::from_center_size(egui::pos2(dau.right() - 18.0, dau.center().y), egui::vec2(14.0, 14.0)), if t.gon_thu { BieuTuong::HienDong } else { BieuTuong::AnDong }, CHU);
    ph_dau.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if t.gon_thu { "Mở Kết quả đọc thử" } else { "Thu gọn Kết quả đọc thử" }));
    // "Xuống dòng" dùng chung với bảng Kết quả bóc; đặt trước nút thu gọn (vẽ sau nên bấm được trên thanh tiêu đề)
    let o_xd = Rect::from_min_max(egui::pos2(dau.right() - 140.0, dau.top()), egui::pos2(dau.right() - 34.0, dau.bottom()));
    let mut ui_xd = ui.new_child(egui::UiBuilder::new().max_rect(o_xd).layout(egui::Layout::right_to_left(egui::Align::Center)));
    crate::giao_dien::khung_hop::o_tick(&mut ui_xd, &mut m.kq.xuong_dong, "Xuống dòng").on_hover_text("Chữ dài xuống dòng trong ô (tắt: cắt \"…\", rê chuột xem đủ)");
    let xuong_dong = m.kq.xuong_dong;
    if ph_dau.on_hover_text(&tt).clicked() {
        t.gon_thu = !t.gon_thu;
    }
    if t.gon_thu {
        return;
    }
    // Bảng: Tên file | Số trang | Thời gian | Token vào | Token ra | các trường; giá trị "-" khi chưa thử
    const SO_CO_DINH: usize = 5;
    let co_dinh = [("ten_file", "Tên file"), ("so_trang", "Số trang"), (super::ket_qua::COT_THOI_GIAN, "Thời gian"), (super::ket_qua::COT_TOKEN_VAO, "Token vào"), (super::ket_qua::COT_TOKEN_RA, "Token ra")];
    let cot: Vec<(String, String)> = co_dinh.iter().map(|(b, t)| (b.to_string(), t.to_string())).chain(loai.truong.iter().map(|tr| (tr.bien.clone(), tr.ten_cot.clone()))).collect();
    let kq_dung = t.kq_thu.as_ref().filter(|(i, _)| *i == t.i_file);
    let kq_ok = match kq_dung {
        Some((_, Ok(kq))) => Some(kq),
        _ => None,
    };
    let so = |x: u64| if x == 0 { "-".to_string() } else { so_nguyen(x as usize) };
    let gia_tri: Vec<String> = cot
        .iter()
        .enumerate()
        .map(|(k, _)| match k {
            0 => file.map_or(String::new(), |f| f.ten.clone()),
            1 => file.map_or(String::new(), |f| f.so_trang.to_string()),
            2 => kq_ok.map_or_else(|| "-".into(), |kq| format!("{} s", giay(kq.thoi_gian))),
            3 => kq_ok.map_or_else(|| "-".into(), |kq| so(kq.token.0)),
            4 => kq_ok.map_or_else(|| "-".into(), |kq| so(kq.token.1)),
            _ => kq_ok.and_then(|kq| kq.gia_tri.get(k - SO_CO_DINH)).filter(|g| !g.is_empty()).cloned().unwrap_or_else(|| "-".into()),
        })
        .collect();
    let vung = Rect::from_min_max(egui::pos2(khung.left(), dau.bottom()), khung.max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
    egui::ScrollArea::both().id_salt("bt_bang_thu").auto_shrink([false, false]).show(&mut con, |ui| {
        let rong: Vec<f32> = cot.iter().map(|(b, _)| *t.rong_cot_thu.get(b).unwrap_or(&rong_mac_dinh_kq(b))).collect();
        let tong: f32 = rong.iter().sum();
        // Chữ dòng giá trị: xuống dòng thì dòng cao theo ô dài nhất
        let g_gt: Vec<_> = gia_tri
            .iter()
            .zip(&rong)
            .map(|(chu, w)| {
                let mau = if chu == "-" { CHU_MO } else { CHU };
                let mut job = egui::text::LayoutJob::single_section(chu.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.5)), color: mau, ..Default::default() });
                job.wrap = if xuong_dong { egui::text::TextWrapping::wrap_at_width((w - 20.0).max(10.0)) } else { egui::text::TextWrapping::truncate_at_width(w - 20.0) };
                (ui.fonts_mut(|fo| fo.layout_job(job)), mau)
            })
            .collect();
        let cao_gt = if xuong_dong { (g_gt.iter().map(|(g, _)| g.size().y).fold(0.0, f32::max) + 12.0).max(cao_dong_thu()) } else { cao_dong_thu() };
        let (r, _) = ui.allocate_exact_size(egui::vec2(tong.max(vung.width()), cao_dong_thu() + cao_gt), Sense::hover());
        let p = ui.painter_at(Rect::from_min_max(r.min, egui::pos2(r.right(), r.bottom().max(vung.bottom()))));
        p.rect_filled(Rect::from_min_size(r.min, egui::vec2(r.width(), cao_dong_thu())), 0.0, mn.nen_dau_bang);
        let mut xx = r.left();
        for (k, ((bien, ten), w)) in cot.iter().zip(&rong).enumerate() {
            let o = Rect::from_min_size(egui::pos2(xx, r.top()), egui::vec2(*w, cao_dong_thu() + cao_gt));
            let la_chon = k >= SO_CO_DINH && k - SO_CO_DINH == t.chon;
            if la_chon {
                p.rect_filled(o, 0.0, mn.nen_chon);
            }
            let ph = ui.interact(o, ui.scope_id().with(("bt_cot_thu", k)), if k >= SO_CO_DINH { Sense::click() } else { Sense::hover() });
            if k >= SO_CO_DINH {
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, la_chon, format!("Cột {ten}")));
                if ph.clicked() {
                    t.chon = k - SO_CO_DINH;
                }
            }
            let mut job = egui::text::LayoutJob::single_section(ten.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.5)), color: CHU_PHU, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 20.0);
            let g = ui.fonts_mut(|fo| fo.layout_job(job));
            p.galley(egui::pos2(o.left() + 12.0, o.top() + (cao_dong_thu() - g.size().y) / 2.0), g, CHU_PHU);
            let (g, mau) = g_gt[k].clone();
            let y = if xuong_dong { o.top() + cao_dong_thu() + 6.0 } else { o.top() + cao_dong_thu() + (cao_dong_thu() - g.size().y) / 2.0 };
            p.galley(egui::pos2(o.left() + 12.0, y), g, mau);
            if !xuong_dong && gia_tri[k].len() > 20 {
                ph.on_hover_text(&gia_tri[k]);
            }
            // Kéo mép phải tiêu đề đổi độ rộng cột
            let mep = Rect::from_center_size(egui::pos2(o.right(), r.top() + cao_dong_thu() / 2.0), egui::vec2(8.0, cao_dong_thu()));
            let keo = ui.interact(mep, ui.scope_id().with(("bt_keo_thu", k)), Sense::drag());
            if keo.hovered() || keo.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            }
            if keo.drag_delta().x != 0.0 {
                t.rong_cot_thu.insert(bien.clone(), (w + keo.drag_delta().x).clamp(60.0, 600.0));
            }
            xx += w;
        }
        p.hline(r.x_range(), r.top() + cao_dong_thu() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    });
    // Giữ chiều cao panel (kéo mép trên đổi được), không co theo nội dung
    ui.allocate_rect(khung, Sense::hover());
}

/// Giây 1 chữ số thập phân, dấu phẩy: 2,1.
fn giay(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f32()).replace('.', ",")
}
