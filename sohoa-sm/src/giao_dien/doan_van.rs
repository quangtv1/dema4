//! Đoạn chữ có định dạng nhẹ dùng chung (hướng dẫn, hộp thoại): `*đậm*`, `~nghiêng~`, `[phím]`, `` `mã` ``.

use eframe::egui::{self, Align, Color32, Rect, Stroke};

use crate::giao_dien::chu_de::CHU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KieuDoan {
    Thuong,
    Dam,
    Nghieng,
    Phim,
    Ma,
}

/// Tách chuỗi thành đoạn (chữ, kiểu). Trong `[phím]` và `` `mã` `` không hiểu dấu định dạng khác.
pub fn tach_doan(s: &str) -> Vec<(String, KieuDoan)> {
    let mut kq = Vec::new();
    let mut hien = String::new();
    let mut kieu = KieuDoan::Thuong;
    let mut chu = s.chars();
    let day = |hien: &mut String, kieu: KieuDoan, kq: &mut Vec<(String, KieuDoan)>| {
        if !hien.is_empty() {
            kq.push((std::mem::take(hien), kieu));
        }
    };
    while let Some(c) = chu.next() {
        match c {
            '*' | '~' => {
                day(&mut hien, kieu, &mut kq);
                let k = if c == '*' { KieuDoan::Dam } else { KieuDoan::Nghieng };
                kieu = if kieu == k { KieuDoan::Thuong } else { k };
            }
            '[' | '`' => {
                day(&mut hien, kieu, &mut kq);
                let dong = if c == '[' { ']' } else { '`' };
                let trong: String = chu.by_ref().take_while(|&x| x != dong).collect();
                kq.push((trong, if c == '[' { KieuDoan::Phim } else { KieuDoan::Ma }));
            }
            c => hien.push(c),
        }
    }
    day(&mut hien, kieu, &mut kq);
    kq
}

/// 1 đoạn tự xuống dòng; phím vẽ khung viền (đáy dày 2 px), mã nền xám — tính vị trí theo glyph sau khi dàn trang.
pub(crate) fn ve_doan(ui: &mut egui::Ui, s: &str, co: f32, mau: Color32) {
    use egui::text::{LayoutJob, TextFormat};
    let co = crate::giao_dien::chu_de::co(co);
    let cao_dong = co * 1.6;
    let dam = egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into());
    let mut job = LayoutJob { wrap: egui::text::TextWrapping { max_width: ui.available_width(), ..Default::default() }, ..Default::default() };
    // (chỉ số ký tự đầu, số ký tự, kiểu) của các đoạn cần vẽ nền
    let mut nen: Vec<(usize, usize, KieuDoan)> = Vec::new();
    let (mut so_ky_tu, mut cach_truoc) = (0usize, 0.0f32);
    for (chu, kieu) in tach_doan(s) {
        let dinh_dang = match kieu {
            KieuDoan::Phim => TextFormat { font_id: egui::FontId::proportional(crate::giao_dien::chu_de::co(10.5)), color: CHU, line_height: Some(cao_dong), valign: Align::Center, ..Default::default() },
            KieuDoan::Ma => TextFormat { font_id: egui::FontId::monospace(crate::giao_dien::chu_de::co(11.5)), color: CHU, line_height: Some(cao_dong), valign: Align::Center, ..Default::default() },
            KieuDoan::Dam => TextFormat { font_id: egui::FontId::new(co, dam.clone()), color: CHU, line_height: Some(cao_dong), ..Default::default() },
            KieuDoan::Nghieng => TextFormat { font_id: egui::FontId::proportional(co), color: mau, italics: true, line_height: Some(cao_dong), ..Default::default() },
            KieuDoan::Thuong => TextFormat { font_id: egui::FontId::proportional(co), color: mau, line_height: Some(cao_dong), ..Default::default() },
        };
        let n = chu.chars().count();
        let le = match kieu {
            KieuDoan::Phim => 10.0,
            KieuDoan::Ma => 4.0,
            _ => 0.0,
        };
        if le > 0.0 {
            nen.push((so_ky_tu, n, kieu));
        }
        job.append(&chu, cach_truoc + le, dinh_dang);
        cach_truoc = le;
        so_ky_tu += n;
    }
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (r, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    // Vị trí từng ký tự: đếm glyph tuần tự qua các dòng (chỉ dùng khi khớp số ký tự)
    let mut vi_tri: Vec<(f32, f32, f32)> = Vec::new(); // (x trái, x phải, tâm y)
    for dong in &galley.rows {
        let cy = r.top() + dong.pos.y + dong.row.size.y / 2.0;
        for g in &dong.row.glyphs {
            let x = r.left() + dong.pos.x + g.pos.x;
            vi_tri.push((x, x + g.advance_width, cy));
        }
    }
    let p = ui.painter();
    if vi_tri.len() == so_ky_tu {
        for (dau, n, kieu) in nen {
            // Đoạn có thể bị ngắt dòng: vẽ từng mảnh theo dòng
            let mut i = dau;
            while i < dau + n {
                let cy = vi_tri[i].2;
                let mut j = i;
                while j + 1 < dau + n && vi_tri[j + 1].2 == cy {
                    j += 1;
                }
                let (x0, x1) = (vi_tri[i].0, vi_tri[j].1);
                match kieu {
                    KieuDoan::Phim => {
                        // min-width 12 + padding 5 mỗi bên + viền; đáy viền dày 2 px
                        let (giua, rong) = ((x0 + x1) / 2.0, (x1 - x0).max(12.0) + 12.0);
                        let o = Rect::from_x_y_ranges((giua - rong / 2.0)..=(giua + rong / 2.0), (cy - 8.0)..=(cy + 9.0));
                        p.rect(o, 3.0, Color32::from_gray(0xFA), Stroke::new(1.0, Color32::from_gray(0xCF)), egui::StrokeKind::Inside);
                        p.hline(o.x_range().shrink(2.0), o.bottom() - 1.5, Stroke::new(1.0, Color32::from_gray(0xCF)));
                    }
                    _ => {
                        p.rect_filled(Rect::from_x_y_ranges((x0 - 4.0)..=(x1 + 4.0), (cy - 8.0)..=(cy + 8.0)), 2.0, Color32::from_gray(0xF2));
                    }
                }
                i = j + 1;
            }
        }
    }
    p.galley(r.min, galley, CHU);
}
