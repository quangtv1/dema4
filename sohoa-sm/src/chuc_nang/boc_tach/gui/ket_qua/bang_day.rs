//! Tab Kết quả bóc — bảng "Kết quả bóc" ở đáy (tiêu đề Mở Excel · Mở GSheet, thu / mở).

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke};

use super::{cao_dong_bang, TrangThai, COT_THOI_GIAN, COT_TOKEN_RA, COT_TOKEN_VAO, NAU, XANH_DOC};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::chuc_nang::boc_tach::gui::ManBocTach;
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, VIEN_NHAT};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};

/// Bảng "Kết quả bóc" ở đáy: # | Tên file | Thời gian | Token vào | Token ra | Số trang | các trường; tiêu đề "Mở Excel ·
/// Mở GSheet · Xuống dòng"; thu / mở.
pub(super) fn bang_day(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, hien: &[usize], cfg: &CauHinhBocTach) {
    let khung = ui.max_rect();
    let dau = Rect::from_min_size(khung.min, egui::vec2(khung.width(), cao_dong_bang()));
    let ph_dau = ui.interact(Rect::from_min_max(dau.min, egui::pos2(dau.right() - 440.0, dau.bottom())), ui.scope_id().with("bt_kq_dau"), Sense::click());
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
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(dau.right() - 440.0, dau.top()), egui::pos2(o_dong.left() - 8.0, dau.bottom()))).layout(egui::Layout::right_to_left(egui::Align::Center)));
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
    let mau_sheet = if m.loi_sheet.is_some() || tt_sheet.as_ref().is_some_and(|t| t.loi.is_some()) { DO } else { CHU };
    if lien_ket(&mut con, "Mở GSheet", co_sheet, mau_sheet).on_hover_text(&goi_sheet).on_disabled_hover_text("Chưa khai link Google Sheet ở Cấu hình › Bóc tách").clicked() {
        con.ctx().open_url(egui::OpenUrl::new_tab(link_sheet.clone()));
    }
    con.label(RichText::new("·").size(chu_de::co(12.0)).color(CHU_PHU));
    match &m.excel {
        Some(Ok(p)) => {
            let ten = p.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            if lien_ket(&mut con, &format!("Mở Excel: {ten}"), p.exists(), CHU).on_hover_text(p.display().to_string()).clicked() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(p);
            }
        }
        Some(Err(e)) => {
            lien_ket(&mut con, "Mở Excel", false, DO).on_disabled_hover_text(format!("Không ghi được Excel: {e}"));
        }
        None => {
            lien_ket(&mut con, "Mở Excel", false, CHU).on_disabled_hover_text("File Excel tạo khi bóc xong");
        }
    }
    con.add_space(10.0);
    crate::giao_dien::khung_hop::o_tick(&mut con, &mut m.kq.xuong_dong, "Xuống dòng").on_hover_text("Chữ dài xuống dòng trong ô, dòng cao theo nội dung (tắt: cắt \"…\", rê chuột xem đủ)");
    if m.kq.co_bang == super::CoBang::Gon {
        ui.allocate_rect(khung, Sense::hover());
        return;
    }
    // Bảng: tiêu đề cố định, cuộn ngang chung, cuộn dọc riêng phần dòng
    let co_dinh = [("stt", "#"), ("ten_file", "Tên file"), (COT_THOI_GIAN, "Thời gian"), (COT_TOKEN_VAO, "Token vào"), (COT_TOKEN_RA, "Token ra"), ("so_trang", "Số trang")];
    let so_co_dinh = co_dinh.len();
    let cot: Vec<(String, String)> = co_dinh.iter().map(|(b, t)| (b.to_string(), t.to_string())).chain(loai.truong.iter().map(|t| (t.bien.clone(), t.ten_cot.clone()))).collect();
    let rong: Vec<f32> = cot.iter().map(|(b, _)| *m.kq.rong_cot.get(b).unwrap_or(&crate::chuc_nang::boc_tach::gui::truong::rong_mac_dinh_kq(b))).collect();
    let tong: f32 = rong.iter().sum();
    let vung = Rect::from_min_max(egui::pos2(khung.left(), dau.bottom()), khung.max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
    let mut bam = None;
    let xuong_dong = m.kq.xuong_dong;
    let font = egui::FontId::proportional(chu_de::co(12.5));
    // Chữ từng ô của dòng file `i`: (chữ, màu, nghiêng, bề rộng ô — lỗi tràn sang các cột trường sau)
    let o_dong = |m: &ManBocTach, i: usize| -> Vec<(String, Color32, bool, f32)> {
        let fp = &m.files[i];
        let tt = m.tt.get(i).cloned().unwrap_or(TrangThai::Cho);
        let ban_ghi = if let TrangThai::Xong(b) = &tt { Some(b) } else { None };
        let so = |x: u64| if x == 0 { "-".to_string() } else { so_nguyen(x as usize) };
        cot.iter()
            .zip(&rong)
            .enumerate()
            .map(|(c, ((bien, _), w))| {
                let (chu, mau, nghieng) = match c {
                    0 => ((i + 1).to_string(), CHU_PHU, false),
                    1 => (fp.ten.clone(), CHU, false),
                    2 => (ban_ghi.filter(|b| b.giay > 0.0).map_or_else(|| "-".to_string(), |b| format!("{:.1} s", b.giay).replace('.', ",")), CHU, false),
                    3 => (ban_ghi.map_or_else(|| "-".to_string(), |b| so(b.token_vao)), CHU, false),
                    4 => (ban_ghi.map_or_else(|| "-".to_string(), |b| so(b.token_ra)), CHU, false),
                    5 => (fp.so_trang.to_string(), CHU, false),
                    _ => match &tt {
                        TrangThai::Cho => ("-".into(), CHU_MO, false),
                        TrangThai::Dang if c == so_co_dinh => ("Đang bóc…".into(), CHU_MO, true),
                        TrangThai::Dang => (String::new(), CHU_MO, false),
                        TrangThai::Loi(e) if c == so_co_dinh => (format!("Lỗi: {e}"), DO, false),
                        TrangThai::Loi(_) => (String::new(), DO, false),
                        TrangThai::Xong(b) => match b.gia_tri.get(bien).filter(|g| !g.is_empty()) {
                            Some(g) => (g.clone(), if b.sua.contains(bien) { NAU } else { CHU }, false),
                            None => ("Trống".into(), CHU_MO, true),
                        },
                    },
                };
                let rong_o = if c == so_co_dinh && matches!(tt, TrangThai::Loi(_)) { rong.iter().skip(so_co_dinh).sum::<f32>() } else { *w };
                (chu, mau, nghieng, rong_o)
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
        let mut ve_dong = |ui: &mut egui::Ui, k: usize, o: Vec<(std::sync::Arc<egui::Galley>, Color32)>, cao: f32| {
            let i = hien[k];
            let (r, ph) = ui.allocate_exact_size(egui::vec2(rong_bang, cao), Sense::click());
            let p = ui.painter();
            if i == m.kq.i_xem {
                p.rect_filled(r, 0.0, mau.nen_chon);
            }
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::from_gray(0xEC)));
            let mut xx = r.left();
            for ((g, mau_chu), w) in o.into_iter().zip(&rong) {
                let y = if xuong_dong { r.top() + 6.0 } else { r.center().y - g.size().y / 2.0 };
                p.galley(egui::pos2(xx + 12.0, y), g, mau_chu);
                xx += w;
            }
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == m.kq.i_xem, format!("Dòng {}", m.files[i].ten)));
            if ph.clicked() {
                bam = Some(i);
            }
        };
        if xuong_dong {
            // Dòng cao theo nội dung: dựng chữ mọi dòng rồi vẽ (bảng vài nghìn dòng vẫn nhẹ — egui nhớ sẵn chữ đã dựng)
            let dong: Vec<_> = (0..hien.len()).map(|k| o_dong(m, hien[k]).into_iter().map(|(chu, mau_chu, ng, w)| (bo_chu(ui, chu, mau_chu, ng, w), mau_chu)).collect::<Vec<_>>()).collect();
            let cao: Vec<f32> = dong.iter().map(|d| (d.iter().map(|(g, _)| g.size().y).fold(0.0, f32::max) + 12.0).max(cao_dong_bang())).collect();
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
                    let d = o_dong(m, hien[k]).into_iter().map(|(chu, mau_chu, ng, w)| (bo_chu(ui, chu, mau_chu, ng, w), mau_chu)).collect();
                    ve_dong(ui, k, d, cao_dong_bang());
                }
            });
        }
    });
    if let Some(i) = bam {
        m.kq.i_xem = i;
    }
    // Giữ chiều cao panel (kéo mép trên đổi được), không co theo nội dung
    ui.allocate_rect(khung, Sense::hover());
}

/// Link chữ ở tiêu đề bảng: rê → gạch chân, con trỏ tay; tắt → chữ mờ.
fn lien_ket(ui: &mut egui::Ui, chu: &str, bat: bool, mau: Color32) -> egui::Response {
    let ph = ui.add_enabled(bat, egui::Label::new(RichText::new(chu).size(chu_de::co(12.0)).color(if bat { mau } else { CHU_MO })).sense(Sense::click()));
    if bat && ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().hline(ph.rect.x_range(), ph.rect.bottom() - 1.0, Stroke::new(1.0, mau));
    }
    ph
}
