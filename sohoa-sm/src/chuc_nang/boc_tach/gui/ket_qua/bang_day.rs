//! Tab Kết quả bóc — bảng "Kết quả bóc" ở đáy (tiêu đề Mở Excel · Mở GSheet, thu / mở).

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke};

use super::{cao_dong_bang, TrangThai, COT_DO_TIN_CAY, COT_THOI_GIAN, COT_TOKEN_RA, COT_TOKEN_VAO, NAU, XANH_DOC};
use crate::chuc_nang::boc_tach::core::diem_tin_cay::{self, Bac};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::chuc_nang::boc_tach::gui::ManBocTach;
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, VIEN_NHAT};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::chuc_nang::boc_tach::core::diem_tin_cay::DiemO;
use crate::chuc_nang::boc_tach::core::doi_chieu_ocr::VungOcr;
use crate::chuc_nang::boc_tach::gui::xem_pdf::{NetVung, ToVung, GOI_Y_KHONG_VUNG};

/// Nền ô theo bậc điểm tin cậy (trắng = không tô).
fn nen_bac(diem: Option<u8>) -> Option<Color32> {
    Bac::cua(diem).mau().map(|m| Color32::from_rgb((m >> 16) as u8, (m >> 8) as u8, m as u8))
}

/// Viền vùng tô theo bậc tin cậy của ô (trắng / không điểm = xanh lá để thấy được trên trang).
fn mau_vien(diem: Option<u8>) -> Color32 {
    match Bac::cua(diem) {
        Bac::Trang => Color32::from_rgb(0x1E, 0x8E, 0x3E),
        Bac::VangNhat => Color32::from_rgb(0xC9, 0xA2, 0x27),
        Bac::Vang => Color32::from_rgb(0xE6, 0x8A, 0x00),
        Bac::Cam => Color32::from_rgb(0xE0, 0x4E, 0x0C),
    }
}

/// Tiêu đề nhãn vùng: tên trường kèm độ tin cậy nếu có, vd "Trích yếu (98%)".
fn tieu_de_diem(ten: &str, d: Option<&DiemO>) -> String {
    d.map_or_else(|| ten.to_string(), |d| format!("{ten} ({}%)", d.diem))
}

/// Vùng tô của 1 ô từ vùng đã lưu + điểm: nét liền = khớp OCR, nét đứt + "OCR đọc: …" = gần đúng, nét chấm = mô hình
/// ước lượng.
fn to_vung_cua(v: &VungOcr, d: Option<&DiemO>, ten: &str) -> ToVung {
    let (net, nhan) = if v.uoc_luong {
        (NetVung::Cham, "Vùng do mô hình ước lượng".to_string())
    } else if v.gan_dung {
        let doc = d.and_then(|d| d.ly_do.find("OCR đọc: ").map(|p| d.ly_do[p..].split(';').next().unwrap_or_default().trim().to_string()));
        let doc = doc.unwrap_or_else(|| "OCR khớp gần đúng".into());
        (NetVung::Dut, if doc.chars().count() > 70 { format!("{}…", doc.chars().take(70).collect::<String>()) } else { doc })
    } else {
        (NetVung::Lien, String::new())
    };
    ToVung { trang: v.trang.saturating_sub(1) as usize, khung: v.khung_01(), mau: mau_vien(d.map(|d| d.diem)), net, nhan, tieu_de: tieu_de_diem(ten, d) }
}

/// Chọn ô (file `i`, biến `bien`): mở file đó trên khung xem, tô vùng của ô (không có vùng → lời báo).
pub(super) fn chon_o(m: &mut ManBocTach, i: usize, bien: &str, ten: &str) {
    let Some(fp) = m.files.get(i) else { return };
    let duong = fp.duong_dan.clone();
    m.kq.i_xem = i;
    m.kq.xem.mo(Some(&duong));
    m.kq.o_chon = Some((i, bien.to_string()));
    let Some(TrangThai::Xong(b)) = m.tt.get(i) else {
        m.kq.xem.bo_to();
        return;
    };
    if b.gia_tri.get(bien).is_none_or(|g| g.trim().is_empty()) {
        m.kq.xem.bo_to();
        return;
    }
    match b.vung.get(bien).filter(|v| !v.khung.is_empty()) {
        Some(v) => {
            let t = to_vung_cua(v, b.diem.get(bien), ten);
            m.kq.xem.to(Some(t), None);
        }
        None => m.kq.xem.to(None, Some(GOI_Y_KHONG_VUNG.into())),
    }
}

/// Tên cột của trường `bien` (không thấy → chính tên biến).
fn ten_truong(loai: &LoaiTaiLieu, bien: &str) -> String {
    loai.truong.iter().find(|t| t.bien == bien).map_or_else(|| bien.to_string(), |t| t.ten_cot.clone())
}

/// Ô cần kiểm (điểm dưới mức trắng) theo thứ tự dòng đang hiện rồi thứ tự trường.
fn o_can_kiem(m: &ManBocTach, loai: &LoaiTaiLieu, hien: &[usize]) -> Vec<(usize, String)> {
    hien.iter()
        .filter_map(|&i| if let Some(TrangThai::Xong(b)) = m.tt.get(i) { Some((i, b)) } else { None })
        .flat_map(|(i, b)| loai.truong.iter().filter(|t| b.diem.get(&t.bien).is_some_and(|d| d.diem < diem_tin_cay::MOC_TRANG)).map(move |t| (i, t.bien.clone())))
        .collect()
}

/// Ô cần kiểm kế tiếp (`lui` = trước đó) so với ô đang chọn, vòng lại đầu / cuối; ô đang chọn không trong danh sách →
/// ô đầu tiên sau nó theo thứ tự (dòng, trường).
fn o_ke(ds: &[(usize, String)], hien_tai: Option<&(usize, String)>, lui: bool, thu_tu: impl Fn(&(usize, String)) -> (usize, usize)) -> Option<(usize, String)> {
    if ds.is_empty() {
        return None;
    }
    let vi = hien_tai.map(&thu_tu);
    let k = match (vi, lui) {
        (None, false) => 0,
        (None, true) => ds.len() - 1,
        (Some(v), false) => ds.iter().position(|o| thu_tu(o) > v).unwrap_or(0),
        (Some(v), true) => ds.iter().rposition(|o| thu_tu(o) < v).unwrap_or(ds.len() - 1),
    };
    ds.get(k).cloned()
}

/// Bảng "Kết quả bóc" ở đáy: # | Tên file | Thời gian | Token vào | Token ra | Số trang | Độ tin cậy | các trường; tiêu đề "Mở Excel ·
/// Mở GSheet · Xuống dòng"; thu / mở.
pub(super) fn bang_day(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, hien: &[usize], cfg: &CauHinhBocTach) {
    // F8 / Shift+F8: tới ô cần kiểm kế tiếp / trước đó (mở file, tô vùng); không lấy phím khi đang gõ chữ
    let f8 = ui.input(|i| i.key_pressed(egui::Key::F8).then_some(i.modifiers.shift));
    if let Some(lui) = f8.filter(|_| !ui.ctx().egui_wants_keyboard_input()) {
        let thu_tu = |o: &(usize, String)| (hien.iter().position(|&i| i == o.0).unwrap_or(usize::MAX), loai.truong.iter().position(|t| t.bien == o.1).unwrap_or(0));
        if let Some((i, bien)) = o_ke(&o_can_kiem(m, loai, hien), m.kq.o_chon.as_ref(), lui, thu_tu) {
            let ten = ten_truong(loai, &bien);
            chon_o(m, i, &bien, &ten);
            m.kq.cuon_toi = true;
        }
    }
    let khung = ui.max_rect();
    let dau = Rect::from_min_size(khung.min, egui::vec2(khung.width(), cao_dong_bang()));
    let ph_dau = ui.interact(Rect::from_min_max(dau.min, egui::pos2(dau.right() - 640.0, dau.bottom())), ui.scope_id().with("bt_kq_dau"), Sense::click());
    let p = ui.painter().clone();
    let mau = crate::chuc_nang::boc_tach::gui::kieu_red_hat::mau_noi(ui.ctx());
    let la_rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
    p.rect_filled(dau, 0.0, mau.nen_tieu_de);
    p.hline(dau.x_range(), dau.top() + 0.5, Stroke::new(1.0, VIEN_NHAT));
    p.hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let f_tieu_de = if la_rh { crate::giao_dien::rh::dam(13.5) } else { egui::FontId::proportional(chu_de::co(12.5)) };
    let gd = p.layout_no_wrap("Kết quả bóc".into(), f_tieu_de, CHU);
    let mut x = dau.left() + 12.0;
    p.galley(egui::pos2(x, dau.center().y - gd.size().y / 2.0), gd.clone(), CHU);
    x += gd.size().x + 10.0;
    let (ok, loi) = m.tt.iter().fold((0, 0), |(o, l), t| match t {
        TrangThai::Xong(_) => (o + 1, l),
        TrangThai::Loi(_) => (o, l + 1),
        _ => (o, l),
    });
    let tt = match &m.chay {
        Some(c) => format!("Đang bóc {}/{}", c.xong.min(c.ds.len()), c.ds.len()),
        None if ok + loi > 0 => format!("{}/{} file{}", ok, m.files.len(), if loi > 0 { format!(" · {loi} lỗi") } else { String::new() }),
        None => "Chưa bóc — bấm Bắt đầu".into(),
    };
    let g = p.layout_no_wrap(tt, egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
    p.galley(egui::pos2(x, dau.center().y - g.size().y / 2.0), g.clone(), CHU_PHU);
    x += g.size().x + 8.0;
    if !m.kq.loc.trim().is_empty() {
        p.text(egui::pos2(x, dau.center().y), egui::Align2::LEFT_CENTER, format!("Lọc \"{}\": {}/{} file", m.kq.loc.trim(), hien.len(), m.files.len()), egui::FontId::proportional(chu_de::co(12.0)), XANH_DOC);
    }
    // Phải: Mở Excel (xám khi chưa có) · Mở GSheet · thu / mở
    let o_dong = Rect::from_center_size(egui::pos2(dau.right() - 18.0, dau.center().y), egui::vec2(22.0, 22.0));
    let ph_dong = ui.interact(o_dong, ui.scope_id().with("bt_kq_gon"), Sense::click());
    // Icon báo việc của lần bấm tới: Giữa → mở đầy, Đầy → thu gọn, Gọn → mở giữa
    let (icon, goi) = match m.kq.co_bang {
        super::CoBang::Giua => (BieuTuong::PhongTo, "Mở đầy bảng Kết quả bóc"),
        super::CoBang::Day => (BieuTuong::AnDong, "Thu gọn bảng Kết quả bóc"),
        super::CoBang::Gon => (BieuTuong::HienDong, "Mở bảng Kết quả bóc ở giữa"),
    };
    bt::ve(&p, o_dong.shrink(4.0), icon, CHU);
    let ph_dong = ph_dong.on_hover_text(goi);
    ph_dong.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Thu / mở bảng Kết quả bóc"));
    if ph_dong.clicked() || ph_dau.clicked() {
        m.kq.co_bang = m.kq.co_bang.tiep();
        m.kq.ve_giua = m.kq.co_bang == super::CoBang::Giua;
    }
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(dau.right() - 640.0, dau.top()), egui::pos2(o_dong.left() - 8.0, dau.bottom()))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    con.spacing_mut().item_spacing.x = 4.0;
    let link_sheet = m.link_sheet(cfg);
    let co_sheet = !link_sheet.is_empty();
    let tt_sheet = m.trang_thai_sheet();
    let goi_sheet = match (&tt_sheet, &m.loi_sheet) {
        (_, Some(e)) => format!("Không ghi được Google Sheet: {e}"),
        (Some(t), _) => {
            let lan = t.lan_ghi.map_or_else(|| "Chưa ghi lên Google Sheet".to_string(), |l| format!("Đã ghi {} dòng lên tab {} lúc {}", t.so_dong, m.tab_sheet, chrono::DateTime::<chrono::Local>::from(l).format("%H:%M:%S")));
            let doi = if t.con_doi { "\nCó thay đổi — tự ghi lại cả tab trong ≤ 1 phút" } else { "" };
            let loi = t.loi.as_deref().map_or_else(String::new, |e| format!("\nLần ghi gần nhất lỗi (sẽ thử lại): {e}"));
            format!("{lan}{doi}{loi}")
        }
        _ => "Mở Google Sheet trên trình duyệt".into(),
    };
    // Mở GSheet: xanh khi Sheet còn dùng được; xám khi mất kết nối (vẫn bấm mở được); đã xoá → không bấm được
    let song = m.kq.sheet_song.as_ref().filter(|(l, _, _)| *l == link_sheet).map(|(_, kq, _)| kq.clone());
    let da_xoa = matches!(song, Some(Ok(false)));
    let mat_ket_noi = matches!(song, Some(Err(_)));
    let mau_sheet = if m.loi_sheet.is_some() || tt_sheet.as_ref().is_some_and(|t| t.loi.is_some()) { DO } else if mat_ket_noi { CHU_MO } else { XANH_DOC };
    let goi_sheet = match &song {
        Some(Err(e)) => format!("{goi_sheet}\nMất kết nối: {e}"),
        _ => goi_sheet,
    };
    if lien_ket(&mut con, "Mở GSheet", co_sheet && !da_xoa, mau_sheet).on_hover_text(&goi_sheet).on_disabled_hover_text(if da_xoa { "Google Sheet đã bị xoá (hoặc nằm trong Thùng rác)" } else { "Chưa có Google Sheet" }).clicked() {
        con.ctx().open_url(egui::OpenUrl::new_tab(link_sheet.clone()));
    }
    con.label(RichText::new("·").size(chu_de::co(12.0)).color(CHU_PHU));
    // Mở Excel: file đã ghi (cả khi mở lại từ Gần đây); xanh khi file còn, xám khi đã đổi tên / xoá
    // Chưa biết file đã ghi (mở lại thư mục bằng profile): dùng file theo mẫu tên nếu đang có trên máy
    // Mẫu tên có {ngay} mà mở lại sang ngày khác: tìm file cùng mẫu của ngày gần nhất
    let excel_ghi = m.excel_da_ghi().or_else(|| m.duong_dan_excel(cfg).and_then(|p| if p.is_file() { Some(p) } else { ban_ngay_khac_nho(&p) }));
    match (&m.excel, excel_ghi) {
        // Lần ghi gần nhất lỗi nhưng file cũ vẫn còn: vẫn cho mở bản cũ (chữ đỏ báo lỗi)
        (Some(Err(e)), Some(p)) if p.is_file() => {
            if lien_ket(&mut con, "Mở Excel", true, DO).on_hover_text(format!("Không ghi được Excel: {e}\nMở bản đã ghi trước đó: {}", p.display())).clicked() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
            }
        }
        (Some(Err(e)), _) => {
            lien_ket(&mut con, "Mở Excel", false, DO).on_disabled_hover_text(format!("Không ghi được Excel: {e}"));
        }
        (_, Some(p)) => {
            let con_file = p.exists();
            if lien_ket(&mut con, "Mở Excel", con_file, XANH_DOC).on_hover_text(p.display().to_string()).on_disabled_hover_text(format!("Không thấy file (đã đổi tên hoặc xoá): {}", p.display())).clicked() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
            }
        }
        _ => {
            lien_ket(&mut con, "Mở Excel", false, CHU).on_disabled_hover_text("File Excel tạo khi bóc xong");
        }
    }
    // Đồng bộ tay: Kéo về (Sheet → app + Excel) luôn bấm được · Đẩy lên chỉ hiện khi có trường đã sửa chờ đẩy
    con.label(RichText::new("·").size(chu_de::co(12.0)).color(CHU_PHU));
    // Đang so với Sheet (Kéo về) hoặc đang ghi Sheet (Đẩy lên): khoá cả hai nút tới khi xong
    let dang_so = m.kq.doc_sheet.is_some() || m.kq.dang_day.is_some();
    // Đang chạy bóc tách: kết quả còn đổ về → không kéo Sheet đè lên (giống Đẩy lên)
    let ranh_keo = m.chay.is_none();
    if lien_ket(&mut con, if dang_so { "Đang so sánh…" } else { "Kéo về" }, !dang_so && ranh_keo, XANH_DOC)
        .on_hover_text("So với Google Sheet rồi lấy dữ liệu mới nhất về app và Excel (hỏi lại trước khi làm)")
        .on_disabled_hover_text(if dang_so { "Đang đọc Google Sheet" } else { "Đang chạy bóc tách" })
        .clicked()
    {
        m.kq.yc_keo = true;
    }
    mui_ten(&mut con, false, if dang_so || !ranh_keo { CHU_MO } else { XANH_DOC });
    // Đẩy lên: có sửa chờ đẩy → so với Sheet rồi ghi các file đó; không có → ghi lại cả bảng kèm tô màu
    let n_day = m.so_chua_day();
    {
        con.label(RichText::new("·").size(chu_de::co(12.0)).color(CHU_PHU));
        let ranh = m.chay.is_none() && !m.files.is_empty();
        let chu = if n_day > 0 { format!("Đẩy lên ({n_day})") } else { "Đẩy lên".to_string() };
        let goi_y = "Xoá toàn bộ tab Google Sheet rồi ghi lại đúng bảng đang hiện (kèm tô màu độ tin cậy) và ghi lại Excel — hỏi lại trước khi làm";
        if lien_ket(&mut con, &chu, ranh && !dang_so, XANH_DOC).on_hover_text(goi_y).on_disabled_hover_text(if m.files.is_empty() { "Chưa có file" } else { "Đang chạy bóc tách" }).clicked() {
            m.kq.yc_day = true;
        }
        mui_ten(&mut con, true, if ranh && !dang_so { XANH_DOC } else { CHU_MO });
    }
    con.add_space(10.0);
    crate::giao_dien::khung_hop::o_tick(&mut con, &mut m.kq.xuong_dong, "Xuống dòng").on_hover_text("Chữ dài xuống dòng trong ô, dòng cao theo nội dung (tắt: cắt \"…\", rê chuột xem đủ)");
    if m.kq.co_bang == super::CoBang::Gon {
        ui.allocate_rect(khung, Sense::hover());
        return;
    }
    // Bảng: tiêu đề cố định, cuộn ngang chung, cuộn dọc riêng phần dòng
    let co_dinh = [("stt", "#"), ("ten_file", "Tên file"), (COT_THOI_GIAN, "Thời gian"), (COT_TOKEN_VAO, "Token vào"), (COT_TOKEN_RA, "Token ra"), ("so_trang", "Số trang"), (COT_DO_TIN_CAY, "Độ tin cậy")];
    let so_co_dinh = co_dinh.len();
    let cot: Vec<(String, String)> = co_dinh.iter().map(|(b, t)| (b.to_string(), t.to_string())).chain(loai.truong.iter().map(|t| (t.bien.clone(), t.ten_cot.clone()))).collect();
    let rong: Vec<f32> = cot.iter().map(|(b, _)| *m.kq.rong_cot.get(b).unwrap_or(&crate::chuc_nang::boc_tach::gui::truong::rong_mac_dinh_kq(b))).collect();
    let tong: f32 = rong.iter().sum();
    let vung = Rect::from_min_max(egui::pos2(khung.left(), dau.bottom()), khung.max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
    let mut bam = None;
    let xuong_dong = m.kq.xuong_dong;
    let font = egui::FontId::proportional(chu_de::co(12.5));
    // Chữ từng ô của dòng file `i`: (chữ, màu, nghiêng, bề rộng ô — lỗi tràn sang các cột trường sau, nền theo điểm tin
    // cậy, chữ hiện khi rê chuột)
    #[allow(clippy::type_complexity)]
    let o_dong = |m: &ManBocTach, i: usize| -> Vec<(String, Color32, bool, f32, Option<Color32>, Option<String>)> {
        let fp = &m.files[i];
        let tt = m.tt.get(i).cloned().unwrap_or(TrangThai::Cho);
        let ban_ghi = if let TrangThai::Xong(b) = &tt { Some(b) } else { None };
        let so = |x: u64| if x == 0 { "-".to_string() } else { so_nguyen(x as usize) };
        cot.iter()
            .zip(&rong)
            .enumerate()
            .map(|(c, ((bien, _), w))| {
                let mut nen = None;
                let mut goi = None;
                let (chu, mau, nghieng) = match c {
                    0 => ((i + 1).to_string(), CHU_PHU, false),
                    1 => (fp.ten.clone(), CHU, false),
                    2 => (ban_ghi.filter(|b| b.giay > 0.0).map_or_else(|| "-".to_string(), |b| format!("{:.1} s", b.giay).replace('.', ",")), CHU, false),
                    3 => (ban_ghi.map_or_else(|| "-".to_string(), |b| so(b.token_vao)), CHU, false),
                    4 => (ban_ghi.map_or_else(|| "-".to_string(), |b| so(b.token_ra)), CHU, false),
                    5 => (fp.so_trang.to_string(), CHU, false),
                    6 => match ban_ghi.and_then(|b| diem_tin_cay::diem_dong(b.diem.values())) {
                        Some(d) => {
                            nen = nen_bac(Some(d));
                            let can: Vec<&str> = loai.truong.iter().filter(|t| ban_ghi.and_then(|b| b.diem.get(&t.bien)).is_some_and(|x| x.diem < diem_tin_cay::MOC_TRANG)).map(|t| t.ten_cot.as_str()).collect();
                            goi = Some(format!("Độ tin cậy dòng {d}% (điểm ô thấp nhất){}\nMàu chỉ giúp ưu tiên kiểm — màu trắng không có nghĩa chắc chắn đúng.{}\nBấm 1 ô để tô vùng giá trị trên PDF · F8 / Shift+F8: ô cần kiểm kế tiếp / trước đó.", if can.is_empty() { String::new() } else { format!("\nÔ cần kiểm: {}", can.join(", ")) }, ban_ghi.and_then(|b| b.canh_bao.as_deref()).map_or_else(String::new, |c| format!("\n{c}"))));
                            (d.to_string(), CHU, false)
                        }
                        None => {
                            if matches!(tt, TrangThai::Xong(_)) {
                                goi = Some(format!("Chưa có điểm tin cậy: mô hình không trả xác suất chữ (hiện chỉ gemini-2.5-flash có), không bật đối chiếu OCR và mọi ô qua quy tắc kiểm.{}", ban_ghi.and_then(|b| b.canh_bao.as_deref()).map_or_else(String::new, |c| format!("\n{c}"))));
                            }
                            ("-".into(), CHU_MO, false)
                        }
                    },
                    _ => match &tt {
                        TrangThai::Cho => ("-".into(), CHU_MO, false),
                        TrangThai::Dang if c == so_co_dinh => ("Đang bóc…".into(), CHU_MO, true),
                        TrangThai::Dang => (String::new(), CHU_MO, false),
                        TrangThai::Loi(e) if c == so_co_dinh => (format!("Lỗi: {e}"), DO, false),
                        TrangThai::Loi(_) => (String::new(), DO, false),
                        TrangThai::Xong(b) => {
                            if let Some(d) = b.diem.get(bien) {
                                nen = nen_bac(Some(d.diem));
                                goi = Some(d.ghi_chu());
                            }
                            match b.gia_tri.get(bien).filter(|g| !g.is_empty()) {
                                Some(g) => (g.clone(), if b.sua.contains(bien) { NAU } else { CHU }, false),
                                None => ("Trống".into(), CHU_MO, true),
                            }
                        }
                    },
                };
                let rong_o = if c == so_co_dinh && matches!(tt, TrangThai::Loi(_)) { rong.iter().skip(so_co_dinh).sum::<f32>() } else { *w };
                (chu, mau, nghieng, rong_o, nen, goi)
            })
            .collect()
    };
    let bo_chu = |ui: &egui::Ui, chu: String, mau: Color32, nghieng: bool, rong_o: f32| {
        let mut f = egui::TextFormat { font_id: font.clone(), color: mau, ..Default::default() };
        f.italics = nghieng;
        let mut job = egui::text::LayoutJob::single_section(chu, f);
        job.wrap = if xuong_dong { egui::text::TextWrapping::wrap_at_width((rong_o - 20.0).max(10.0)) } else { egui::text::TextWrapping::truncate_at_width(rong_o - 20.0) };
        ui.fonts_mut(|fo| fo.layout_job(job))
    };
    egui::ScrollArea::horizontal().id_salt("bt_kq_ngang").auto_shrink([false, false]).show(&mut con, |ui| {
        let rong_bang = tong.max(vung.width());
        let (r_dau, _) = ui.allocate_exact_size(egui::vec2(rong_bang, cao_dong_bang()), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r_dau, 0.0, mau.nen_dau_bang);
        p.hline(r_dau.x_range(), r_dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut xx = r_dau.left();
        for (k, ((b, ten), w)) in cot.iter().zip(&rong).enumerate() {
            p.text(egui::pos2(xx + 12.0, r_dau.center().y), egui::Align2::LEFT_CENTER, ten, egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
            let mep = Rect::from_center_size(egui::pos2(xx + w, r_dau.center().y), egui::vec2(8.0, cao_dong_bang()));
            let keo = ui.interact(mep, ui.scope_id().with(("bt_kq_keo", k)), Sense::drag());
            if keo.hovered() || keo.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
            }
            if keo.drag_delta().x != 0.0 {
                m.kq.rong_cot.insert(b.clone(), (w + keo.drag_delta().x).clamp(36.0, 600.0));
            }
            xx += w;
        }
        let cao_than = (vung.bottom() - r_dau.bottom()).max(0.0);
        let mut sa = egui::ScrollArea::vertical().id_salt("bt_kq_doc").max_height(cao_than).auto_shrink([false, false]);
        // Ve 1 dòng cao `cao` (chữ canh giữa dọc; xuống dòng thì canh trên)
        #[allow(clippy::type_complexity)]
        let mut ve_dong = |ui: &mut egui::Ui, k: usize, o: Vec<(std::sync::Arc<egui::Galley>, Color32, Option<Color32>, Option<String>)>, cao: f32| {
            let i = hien[k];
            let (r, ph) = ui.allocate_exact_size(egui::vec2(rong_bang, cao), Sense::click());
            let p = ui.painter();
            if i == m.kq.i_xem {
                p.rect_filled(r, 0.0, mau.nen_chon);
            }
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::from_gray(0xEC)));
            let tro = ph.hover_pos();
            let mut goi_o = None;
            let mut cot_bam = None;
            let mut xx = r.left();
            for (c, ((g, mau_chu, nen, goi), w)) in o.into_iter().zip(&rong).enumerate() {
                let o_r = Rect::from_min_max(egui::pos2(xx, r.top()), egui::pos2(xx + w, r.bottom() - 1.0));
                if let Some(n) = nen {
                    p.rect_filled(o_r.shrink2(egui::vec2(1.0, 1.0)), 2.0, n);
                }
                if m.kq.o_chon.as_ref().is_some_and(|(j, b)| *j == i && c >= so_co_dinh && cot[c].0 == *b) {
                    p.rect_stroke(o_r.shrink(1.0), 2.0, Stroke::new(1.5, XANH_DOC), egui::StrokeKind::Inside);
                }
                if ph.clicked() && ph.interact_pointer_pos().is_some_and(|t| o_r.x_range().contains(t.x)) {
                    cot_bam = Some(c);
                }
                if tro.is_some_and(|t| o_r.x_range().contains(t.x)) {
                    goi_o = goi;
                }
                let y = if xuong_dong { r.top() + 6.0 } else { r.center().y - g.size().y / 2.0 };
                p.galley(egui::pos2(xx + 12.0, y), g, mau_chu);
                xx += w;
            }
            // Rê chuột vào ô có điểm: điểm + lý do
            let ph = match goi_o {
                Some(t) => ph.on_hover_text(t),
                None => ph,
            };
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == m.kq.i_xem, format!("Dòng {}", m.files[i].ten)));
            if ph.clicked() {
                bam = Some((i, cot_bam.filter(|c| *c >= so_co_dinh).map(|c| cot[c].0.clone())));
            }
        };
        if xuong_dong {
            // Dòng cao theo nội dung: dựng chữ mọi dòng rồi vẽ (bảng vài nghìn dòng vẫn nhẹ — egui nhớ sẵn chữ đã dựng)
            let dong: Vec<_> = (0..hien.len()).map(|k| o_dong(m, hien[k]).into_iter().map(|(chu, mau_chu, ng, w, nen, goi)| (bo_chu(ui, chu, mau_chu, ng, w), mau_chu, nen, goi)).collect::<Vec<_>>()).collect();
            let cao: Vec<f32> = dong.iter().map(|d| (d.iter().map(|(g, ..)| g.size().y).fold(0.0, f32::max) + 12.0).max(cao_dong_bang())).collect();
            if m.kq.cuon_toi {
                if let Some(k) = hien.iter().position(|&i| i == m.kq.i_xem) {
                    sa = sa.vertical_scroll_offset((cao[..k].iter().sum::<f32>() - cao_than / 2.0).max(0.0));
                }
            }
            sa.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, (d, c)) in dong.into_iter().zip(cao).enumerate() {
                    ve_dong(ui, k, d, c);
                }
            });
        } else {
            if m.kq.cuon_toi {
                if let Some(k) = hien.iter().position(|&i| i == m.kq.i_xem) {
                    sa = sa.vertical_scroll_offset((k as f32 * cao_dong_bang() - cao_than / 2.0 + cao_dong_bang() / 2.0).max(0.0));
                }
            }
            sa.show_rows(ui, cao_dong_bang(), hien.len(), |ui, pham_vi| {
                for k in pham_vi {
                    let d = o_dong(m, hien[k]).into_iter().map(|(chu, mau_chu, ng, w, nen, goi)| (bo_chu(ui, chu, mau_chu, ng, w), mau_chu, nen, goi)).collect();
                    ve_dong(ui, k, d, cao_dong_bang());
                }
            });
        }
    });
    // Bấm ô trường: mở file, tô vùng giá trị; bấm cột khác: chọn dòng, bỏ tô
    match bam {
        Some((i, Some(bien))) => {
            let ten = ten_truong(loai, &bien);
            chon_o(m, i, &bien, &ten);
        }
        Some((i, None)) => {
            m.kq.i_xem = i;
            m.kq.o_chon = None;
            m.kq.xem.bo_to();
        }
        None => {}
    }
    // Giữ chiều cao panel (kéo mép trên đổi được), không co theo nội dung
    ui.allocate_rect(khung, Sense::hover());
}

/// Link chữ ở tiêu đề bảng: rê → gạch chân, con trỏ tay; tắt → chữ mờ.
/// Mũi tên nhỏ vẽ tay trước chữ Đẩy lên (lên) / Kéo về (xuống).
fn mui_ten(ui: &mut egui::Ui, len: bool, mau: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), Sense::hover());
    let (x, net) = (r.center().x, Stroke::new(1.5, mau));
    let (dau, cuoi) = if len { (r.top() + 2.0, r.bottom() - 2.0) } else { (r.bottom() - 2.0, r.top() + 2.0) };
    let p = ui.painter();
    p.line_segment([egui::pos2(x, dau), egui::pos2(x, cuoi)], net);
    let h = if len { 4.0 } else { -4.0 };
    p.line_segment([egui::pos2(x, dau), egui::pos2(x - 4.0, dau + h)], net);
    p.line_segment([egui::pos2(x, dau), egui::pos2(x + 4.0, dau + h)], net);
}

fn lien_ket(ui: &mut egui::Ui, chu: &str, bat: bool, mau: Color32) -> egui::Response {
    let ph = ui.add_enabled(bat, egui::Label::new(RichText::new(chu).size(chu_de::co(12.0)).color(if bat { mau } else { CHU_MO })).sense(Sense::click()));
    if bat && ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().hline(ph.rect.x_range(), ph.rect.bottom() - 1.0, Stroke::new(1.0, mau));
    }
    ph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vung_to_theo_nguon_khung() {
        let v = VungOcr { trang: 2, khung: vec![[1000, 2000, 3000, 2500]], gan_dung: false, uoc_luong: false };
        let t = to_vung_cua(&v, Some(&DiemO { diem: 99, ly_do: String::new() }), "Số");
        assert_eq!((t.trang, t.net, t.nhan.as_str(), t.khung.clone()), (1, NetVung::Lien, "", vec![[0.1, 0.2, 0.3, 0.25]]));
        let g = to_vung_cua(&VungOcr { gan_dung: true, ..v.clone() }, Some(&DiemO { diem: 30, ly_do: "OCR đọc: 236; khác".into() }), "Số");
        assert_eq!((g.net, g.nhan.as_str(), g.mau), (NetVung::Dut, "OCR đọc: 236", mau_vien(Some(30))));
        let u = to_vung_cua(&VungOcr { uoc_luong: true, ..v }, None, "Số");
        assert_eq!((u.net, u.nhan.as_str()), (NetVung::Cham, "Vùng do mô hình ước lượng"));
    }

    #[test]
    fn o_can_kiem_ke_tiep_va_truoc_vong_lai() {
        let ds: Vec<(usize, String)> = vec![(0, "so".into()), (0, "ngay".into()), (3, "so".into())];
        let thu_tu = |o: &(usize, String)| (o.0, if o.1 == "so" { 0 } else { 1 });
        assert_eq!(o_ke(&ds, None, false, thu_tu), Some((0, "so".into())));
        assert_eq!(o_ke(&ds, None, true, thu_tu), Some((3, "so".into())));
        assert_eq!(o_ke(&ds, Some(&(0, "ngay".into())), false, thu_tu), Some((3, "so".into())));
        assert_eq!(o_ke(&ds, Some(&(3, "so".into())), false, thu_tu), Some((0, "so".into())), "vòng lại đầu");
        assert_eq!(o_ke(&ds, Some(&(0, "so".into())), true, thu_tu), Some((3, "so".into())), "vòng lại cuối");
        assert_eq!(o_ke(&ds, Some(&(1, "so".into())), false, thu_tu), Some((3, "so".into())), "ô đang chọn không cần kiểm");
        assert_eq!(o_ke(&[], None, false, thu_tu), None);
    }
}

/// `ban_ngay_khac` có duyệt thư mục: nhớ kết quả 3 giây để không đọc đĩa mỗi khung hình.
fn ban_ngay_khac_nho(hom_nay: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};
    thread_local!(static NHO: RefCell<Option<(std::path::PathBuf, Instant, Option<std::path::PathBuf>)>> = const { RefCell::new(None) });
    NHO.with(|n| {
        let mut n = n.borrow_mut();
        if let Some((p, luc, kq)) = n.as_ref() {
            if p == hom_nay && luc.elapsed() < Duration::from_secs(3) {
                return kq.clone();
            }
        }
        let kq = crate::chuc_nang::boc_tach::core::lan_chay::ban_ngay_khac(hom_nay);
        *n = Some((hom_nay.to_path_buf(), Instant::now(), kq.clone()));
        kq
    })
}
