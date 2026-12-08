//! Hộp phụ màn Xóa ghim (như prototype): xác nhận **Xóa n vùng vẽ?** (liệt kê tối đa 8 vùng, nút đỏ) và bảng
//! **thao tác nhanh** (F1).

use eframe::egui::{self, Align, Color32, Rect, Sense};

use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::{ten_pham_vi, ManXoaGhim};
use crate::chuc_nang::xoa_ghim::core::vung::LoaiVung;

/// Bảng thao tác nhanh (phím / thao tác, việc).
pub const THAO_TAC: &[(&str, &str)] = &[
    ("Công cụ", "◉ Xóa ghim ○ Crop ở đầu thanh: chọn công cụ ở đầu thanh (hoặc phím Tab để đổi); mỗi công cụ nhớ phạm vi trang riêng"),
    (
        "Phạm vi trang",
        "Mọi trang · Trang lẻ · Trang chẵn · Trang chọn — Mọi trang / Lẻ / Chẵn áp cho mọi file đã tick; \"Trang chọn (N)\" áp cho các trang đang chọn của file đang xem: góc / mép, vùng vẽ, dải cắt, khung giữ, xoay, nghiêng. Vô đối chỉ hiện khi vẽ vùng xoá",
    ),
    (
        "Chọn trang",
        "bấm trang thu nhỏ hoặc chỗ trống trên trang Gốc = chỉ trang đó · Ctrl/Cmd + bấm = thêm / bỏ trang · Shift + bấm = dải từ trang bấm trước · Ctrl+A (ở cột trang thu nhỏ) = mọi trang · Esc = về trang đang xem",
    ),
    ("Thanh công cụ", "Góc TT / TP / DT / DP · Mép trên / dưới / trái / phải: thêm / bỏ vùng · Vùng xoá / Bảo vệ: vẽ · phạm vi trang · AI layout · Nền trắng · Trái / Phải 90° · Nghiêng · Xoá vẽ · Hoàn tác · Cấu hình — rê chuột để xem giải thích"),
    ("Xóa ghim", "Góc / Mép trên thanh công cụ: thêm / bỏ vùng xoá · Vùng xoá (−) / Bảo vệ (+) rồi kéo trên trang Gốc: vẽ vùng"),
    ("Crop", "Mép trên / dưới / trái / phải: bật = cắt dải 3 % mép đó (mặc định không cắt) · Khung giữ: bấm rồi kéo trên trang Gốc, áp theo phạm vi đang chọn (Trang chọn > Lẻ / Chẵn > Mọi trang); chọn khung để gõ số mm (Rộng × Cao hoặc 4 lề) ở thanh nổi hoặc dời bằng phím mũi tên · Frame ▾: khổ giấy cho khung giữ · khung cắt mất nội dung đã dò: ⚠ đỏ ở trang thu nhỏ, phần bị cắt phủ đỏ ở trang Gốc"),
    (
        "Scan hướng",
        "nút sau Xoá vẽ: quét hướng trang và trang trắng của các file đã tick (mỗi lần bấm phân tích lại mọi trang; hộp tiến độ có Dừng; file tick đã quét có nhãn tay thì hỏi trước khi bỏ nhãn); xong tự chuyển sang bộ lọc Nghi đầu tiên còn trang. Mô hình hướng có sẵn trong app, không cần tải",
    ),
    (
        "Bộ lọc trang",
        "tab đầu trái khung Gốc: Tất cả (x/y) · Trắng (n) · Nghi trắng (N) · Nghi xoay (N); Trắng mờ khi chưa có trang B, hai mục Nghi mờ khi chưa Scan hướng. Các bộ lọc thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick (Ctrl + cuộn: cỡ ảnh · ← → ↑ ↓ Home End: di chuyển)",
    ),
    (
        "B  ·  C  (Gốc | Đích)",
        "B Trắng (bỏ khi xuất) · C Nội dung (giữ) cho các trang chọn ở cột trang thu nhỏ (không chọn thì trang đang xem); dùng được cả khi chưa Scan hướng, kể cả file chưa tick",
    ),
    (
        "Lưới Trắng · Nghi",
        "B Trắng · C Nội dung · R xoay phải 90° · Shift+R 180° · Enter áp / xác nhận rồi sang trang kế · Space xem lớn · Ctrl+Z hoàn tác · Ctrl+Shift+Z (hoặc Ctrl+Y) làm lại · Ctrl+A chọn mọi ô · Esc bỏ chọn · + − cỡ ảnh",
    ),
    ("Nghi trắng", "trang dưới ngưỡng vào Nghi trắng, chọn sẵn Trắng: B Trắng (bỏ khi xuất) · C Nội dung (giữ) chỉ chọn, Enter / Xong mới áp rồi sang trang kế · Ctrl+Z hoàn tác · còn trang Nghi thì chưa Thực hiện được"),
    ("Nghi xoay", "1. Xoay thử (Enter) xoay theo đề xuất → 2. Đúng rồi, tiếp (Enter) xác nhận · R / Shift+R xoay tay · C về như cũ · Ctrl+Z hoàn tác"),
    ("Xem lớn", "bấm đúp trang Gốc / ảnh nhỏ / ô lưới, nút phóng to ở góc trang, hoặc Space: ← → trang trước / sau (Tất cả: trong file; Nghi: trong bộ lọc) · + − phóng 60–200 % · Esc đóng · ở bộ lọc Nghi có thanh hỏi duyệt như lưới"),
    ("Kéo → phải", "khi không vẽ: chọn vùng nằm trọn trong khung"),
    ("Kéo ← trái", "chọn mọi vùng chạm vào khung"),
    ("Shift + bấm", "chọn thêm / bỏ bớt vùng"),
    ("Bấm vùng", "chọn · kéo thân: di chuyển · kéo mép: đổi cỡ"),
    ("Chuột phải", "xoá vùng, đổi xoá ↔ bảo vệ, nhân bản, phạm vi trang"),
    ("Delete", "xoá vùng vẽ đang chọn (cạnh, góc giữ nguyên)"),
    ("Ctrl+Z", "hoàn tác"),
    ("R  ·  Shift+R", "xoay phải 90° · 180° theo phạm vi trang đang chọn (Mọi trang / Lẻ / Chẵn / Trang chọn)"),
    ("[  ]  ·  0", "nghiêng −0,1° / +0,1° (Shift 1°, Alt 5°) · 0 = đưa nghiêng về 0°"),
    ("Nghiêng", "thanh −45…+45° phi tuyến (giữa thanh chỉnh mịn; kéo trái = ngược chiều kim, phải = xuôi), nút − / + bước 0,1°, ô số gõ được, 0° hoặc bấm đúp thanh = về 0"),
    ("Alt+←  ·  Alt+→", "file trước / sau trong Danh sách (Crop đang chọn khung giữ: Alt + mũi tên dời cạnh khung, không đổi file)"),
    ("Ctrl+A", "chọn mọi vùng (ở cột trang thu nhỏ: chọn mọi trang)"),
    ("Esc", "thôi vẽ / bỏ chọn vùng / về trang đang xem / đóng hộp"),
    ("← ↑ PageUp / → ↓ PageDown", "trang trước / sau (Crop đang chọn khung giữ: ← → ↑ ↓ dời khung 1 mm, Shift 5 mm; Alt + ← → ↑ ↓ dời cạnh phải / dưới 1 mm, Shift 5 mm; Esc bỏ chọn để lại chuyển trang bằng mũi tên)"),
    ("Home / End", "trang đầu / cuối file"),
    ("+  −  =", "phóng to, thu nhỏ, vừa bề ngang · Ctrl + cuộn chuột: phóng"),
    ("Ctrl+O · Ctrl+Shift+O", "mở 1 file PDF · mở thư mục (hoặc menu Tệp tin)"),
    ("▶ Thực hiện (N)", "thanh dưới: chạy cho các file đã tick · ▾: chạy lại mọi file đã tick"),
];

impl ManXoaGhim {
    pub(super) fn hop_phu(&mut self, ctx: &egui::Context) {
        self.hop_xac_nhan_xoa(ctx);
        self.hop_tro_giup(ctx);
    }

    fn hop_xac_nhan_xoa(&mut self, ctx: &egui::Context) {
        let Some(ds) = self.xac_nhan_xoa.clone() else { return };
        let ds: Vec<_> = ds.into_iter().filter(|c| self.bo.lay(*c).is_some()).collect();
        let n = ds.len();
        // Xóa ghim: xoá hết gồm cả nét bút lông
        let n_net = if self.cong_cu == super::sua_vung::CongCu::XoaGhim { self.bo.so_net() } else { 0 };
        if n == 0 && n_net == 0 {
            self.xac_nhan_xoa = None;
            return;
        }
        let dong: Vec<(Color32, String, String)> = ds
            .iter()
            .take(8)
            .map(|c| {
                let z = self.bo.lay(*c).expect("đã lọc");
                let mau = match z.loai {
                    LoaiVung::BaoVe => tk::VUNG_BAO_VE_VIEN,
                    LoaiVung::VoDoi => tk::VUNG_VO_DOI_VIEN,
                    LoaiVung::Xoa | LoaiVung::Cat | LoaiVung::Giu => tk::VUNG_VE_VIEN,
                };
                (mau, self.ten_vung(*c), ten_pham_vi(z.ap_trang))
            })
            .collect();
        let (mut huy, mut xoa) = (false, false);
        let them_net = if n_net > 0 { format!(" + {n_net} nét bút") } else { String::new() };
        let tieu_de = format!("Xóa hết {n} vùng{them_net} {}?", if self.cong_cu == super::sua_vung::CongCu::Crop { "Crop" } else { "Xóa ghim" });
        let ph = hop_xg(ctx, "xg_xac_nhan_xoa", 420.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, &tieu_de, tk::CHU), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 10 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let mut job = egui::text::LayoutJob::default();
                // Biểu tượng cảnh báo vẽ bằng SVG (phông chữ không có ⚠)
                let (o_cb, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                super::icon_svg::ve(ui, o_cb, "canh_bao", None);
                job.append("Sẽ xoá ", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
                job.append("tất cả ", 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
                job.append(&n.to_string(), 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
                job.append(" vùng (vẽ tay, cạnh, góc)", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
                if n_net > 0 {
                    job.append(" và ", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
                    job.append(&format!("{n_net} nét bút lông"), 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
                }
                job.append(" — như chưa vẽ gì:", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
                ui.label(job);
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (mau, ten, pham_vi) in &dong {
                        ui.horizontal(|ui| {
                            let (o, _) = ui.allocate_exact_size(egui::vec2(9.0, 9.0), Sense::hover());
                            ui.painter().rect_filled(Rect::from_center_size(o.center(), egui::vec2(9.0, 9.0)), 2.0, *mau);
                            ui.label(egui::RichText::new(ten).font(font(tk::CHU_CO)).color(tk::CHU));
                            ui.label(egui::RichText::new(format!("· {pham_vi}")).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
                        });
                    }
                    if n > 8 {
                        ui.label(egui::RichText::new(format!("… và {} vùng khác", n - 8)).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
                    }
                });
                ui.label(egui::RichText::new("Có thể hoàn tác bằng Ctrl+Z.").font(font(12.0)).color(tk::CHU_PHU));
            });
            chan_xg(ui, |ui| {
                xoa = nut_hop(ui, &format!("Xóa {}", if n_net > 0 { format!("{n} vùng + {n_net} nét") } else { format!("{n} vùng") }), Some(tk::DO_NUT)).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                huy = nut_hop(ui, "Hủy", None).clicked();
            });
        });
        if xoa {
            let da = self.bo.xoa(&ds);
            let da_net = self.bo.xoa_moi_net(da == 0);
            let them = if da_net > 0 { format!(" + {da_net} nét bút") } else { String::new() };
            self.bao(format!("Đã xoá {da} vùng{them} · Ctrl+Z để hoàn tác"));
        }
        if xoa || huy || ph.should_close() {
            self.xac_nhan_xoa = None;
        }
    }

    fn hop_tro_giup(&mut self, ctx: &egui::Context) {
        if !self.tro_giup {
            return;
        }
        let mut dong = false;
        let ph = hop_xg(ctx, "xg_tro_giup", 560.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, "Xóa ghim — thao tác nhanh", tk::CHU), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 12, bottom: 10 }).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(460.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("xg_bang_phim").num_columns(2).spacing(egui::vec2(14.0, 8.0)).show(ui, |ui| {
                    for &(phim, viec) in THAO_TAC {
                        let g = ui.painter().layout_no_wrap(phim.to_string(), font(11.5), tk::CHU);
                        let (o, _) = ui.allocate_exact_size(g.size() + egui::vec2(12.0, 5.0), Sense::hover());
                        ui.painter().rect(o, 4.0, Color32::from_rgb(0xF3, 0xF4, 0xF6), egui::Stroke::new(1.0, Color32::from_rgb(0xD1, 0xD5, 0xDB)), egui::StrokeKind::Inside);
                        ui.painter().hline(o.x_range().shrink(2.0), o.bottom() - 1.0, egui::Stroke::new(1.0, Color32::from_rgb(0xD1, 0xD5, 0xDB)));
                        ui.painter().galley(o.min + egui::vec2(6.0, 2.0), g, tk::CHU);
                        ui.add(egui::Label::new(egui::RichText::new(viec).font(font(tk::CHU_CO)).color(tk::CHU)).wrap());
                        ui.end_row();
                    }
                });
                });
            });
            chan_xg(ui, |ui| {
                dong = nut_hop(ui, "Đóng", None).clicked();
            });
        });
        if dong || ph.should_close() {
            self.tro_giup = false;
        }
    }
}

// ---------------------------------------------------------------- khung hộp riêng của Xóa ghim

/// Viền dưới tiêu đề / trên chân hộp.
const VIEN_HOP: Color32 = Color32::from_rgb(0xE3, 0xE5, 0xE8);
/// Nút `.btn` của prototype: cao 26, đệm ngang 10, viền xám, bo 3.
const NEN_NUT: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const NEN_NUT_HOVER: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
const VIEN_NUT: Color32 = Color32::from_rgb(0xC9, 0xCC, 0xD1);
/// Tiêu đề hộp cao 42 (hộp nhỏ 40, hộp phóng to 38).
pub(super) const CAO_TIEU_DE_HOP: f32 = 42.0;

/// Hộp modal kiểu prototype của màn Xóa ghim (`.modal` + `.dlg`): nền mờ `rgba(0,0,0,.28)`, hộp trắng bo 6, bóng
/// `0 12 40 rgba(0,0,0,.3)`; dải tiêu đề cao `cao_td` nền `nen_td` (thường trắng), đệm ngang 16, viền dưới `#e3e5e8`.
/// `tieu_de` vẽ trong hàng tiêu đề (trái → phải, canh giữa dọc), `noi_dung` vẽ thân + chân.
pub(super) fn hop_xg<R>(ctx: &egui::Context, id: &'static str, rong: f32, cao_td: f32, nen_td: Color32, tieu_de: impl FnOnce(&mut egui::Ui), noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> egui::ModalResponse<R> {
    let khung = egui::Frame::new().fill(Color32::WHITE).corner_radius(6).shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(77) });
    egui::Modal::new(egui::Id::unique(id)).frame(khung).backdrop_color(Color32::from_black_alpha(71)).show(ctx, |ui| {
        ui.set_width(rong);
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
        // Hàng chữ chỉ cao theo dòng chữ (như trình duyệt), không theo chiều cao nút mặc định
        ui.spacing_mut().interact_size.y = tk::cc(16.0);
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, font(tk::CHU_CO));
        ui.style_mut().text_styles.insert(egui::TextStyle::Button, font(tk::CHU_CO));
        let (r, _) = ui.allocate_exact_size(egui::vec2(rong, tk::kh(cao_td)), Sense::hover());
        if nen_td != Color32::WHITE {
            ui.painter().rect_filled(r, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, nen_td);
        }
        let mut hang = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(16.0, 0.0))).layout(egui::Layout::left_to_right(Align::Center)));
        hang.spacing_mut().item_spacing.x = 0.0;
        tieu_de(&mut hang);
        ke_hop(ui);
        noi_dung(ui)
    })
}

/// Chữ tiêu đề hộp: đậm 12.5, cắt "…" khi dài.
pub(super) fn chu_tieu_de(ui: &mut egui::Ui, chu: &str, mau: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(chu).font(font_dam(tk::CHU_CO)).color(mau)).truncate());
}

/// Vạch ngang 1 px `#e3e5e8` hết bề ngang hộp.
pub(super) fn ke_hop(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, VIEN_HOP);
}

/// Chân hộp: viền trên, nền trắng, đệm 10 16, nút canh phải cách nhau 8 (`f` thêm nút từ phải sang trái).
pub(super) fn chan_xg(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    ke_hop(ui);
    egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            f(ui);
        });
    });
}

/// Nút vẽ tay cao `cao` (viết theo cỡ Vừa, nhân khung), đệm ngang 10, bo 3; `mau` = nút chính (nền màu, chữ trắng đậm), không thì nền xám nhạt.
pub(super) fn nut_phang(ui: &mut egui::Ui, chu: &str, cao: f32, nen_thuong: Color32, mau: Option<Color32>) -> egui::Response {
    let (f, c) = if mau.is_some() { (font(tk::CHU_CO), Color32::WHITE) } else { (font(tk::CHU_CO), tk::CHU) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), f, c);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x + 20.0, tk::kh(cao)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), chu));
    let (nen, vien) = match mau {
        Some(m) => (m, m),
        None if ph.hovered() => (NEN_NUT_HOVER, VIEN_NUT),
        None => (nen_thuong, VIEN_NUT),
    };
    ui.painter().rect(r, 3.0, nen, egui::Stroke::new(1.0, vien), egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, c);
    if ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ph
}

/// Nút chân hộp `.btn` (cao 26); `mau` = nút chính.
pub(super) fn nut_hop(ui: &mut egui::Ui, chu: &str, mau: Option<Color32>) -> egui::Response {
    nut_phang(ui, chu, 26.0, NEN_NUT, mau)
}

/// Đoạn chữ 12.5, giãn dòng 1.5; `*…*` in đậm.
pub(super) fn doan_dam(ui: &mut egui::Ui, chu: &str) {
    let cao = tk::cc(tk::CHU_CO * 1.5);
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping { max_width: ui.available_width(), ..Default::default() }, ..Default::default() };
    for (i, doan) in chu.split('*').enumerate() {
        let f = if i % 2 == 1 { font_dam(tk::CHU_CO) } else { font(tk::CHU_CO) };
        job.append(doan, 0.0, egui::TextFormat { font_id: f, color: tk::CHU, line_height: Some(cao), ..Default::default() });
    }
    ui.label(job);
}
