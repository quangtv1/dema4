//! Hộp phụ màn Xóa ghim (như prototype): xác nhận **Xóa n vùng vẽ?** (liệt kê tối đa 8 vùng, nút đỏ) và bảng
//! **thao tác nhanh** (F1).

use eframe::egui::{self, Align, Color32, Rect, Sense};

use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::{ten_pham_vi, ManXoaGhim};
use crate::giao_dien::khung_hop as kh;
use crate::chuc_nang::xoa_ghim::loi::vung::LoaiVung;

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
    ("Crop", "Mép trên / dưới / trái / phải: bật = cắt dải 3 % mép đó (mặc định không cắt) · Khung giữ: bấm rồi kéo trên trang Gốc, áp theo phạm vi đang chọn (Trang chọn > Lẻ / Chẵn > Mọi trang) · Frame ▾: khổ giấy cho khung giữ"),
    (
        "Scan hướng",
        "nút sau Xoá vẽ: quét hướng trang và trang trắng của các file đã tick (hộp tiến độ, dùng lại kết quả đã có, Dừng được); xong tự chuyển sang bộ lọc Nghi đầu tiên còn trang. Mô hình hướng có sẵn trong app, không cần tải",
    ),
    (
        "Bộ lọc trang",
        "tab đầu trái khung Gốc: Tất cả (x/y) · Nghi trắng (N) · Nghi xoay (N); hai mục Nghi mờ khi chưa Scan hướng. Bộ lọc Nghi thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick (Ctrl + cuộn: cỡ ảnh · ← → ↑ ↓ Home End: di chuyển)",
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
    ("Alt+←  ·  Alt+→", "file trước / sau trong Danh sách"),
    ("Ctrl+A", "chọn mọi vùng (ở cột trang thu nhỏ: chọn mọi trang)"),
    ("Esc", "thôi vẽ / bỏ chọn vùng / về trang đang xem / đóng hộp"),
    ("PageUp / PageDown", "trang trước / sau"),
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
        if n == 0 {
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
        let ph = kh::hop(ctx, "xg_xac_nhan_xoa", 420.0, egui::RichText::new(format!("Xóa {n} vùng vẽ?")).font(font_dam(13.0)), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 10 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let mut job = egui::text::LayoutJob::default();
                // Biểu tượng cảnh báo vẽ bằng SVG (phông chữ không có ⚠)
                let (o_cb, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::hover());
                super::bieu_tuong::ve(ui, "canh_bao", o_cb);
                job.append("Sẽ xoá ", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
                job.append("tất cả ", 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
                job.append(&n.to_string(), 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
                job.append(" vùng vẽ Tùy biến:", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::CHU));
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
                ui.label(egui::RichText::new("Vùng cạnh, góc giữ nguyên. Có thể hoàn tác bằng Ctrl+Z.").font(font(12.0)).color(tk::CHU_PHU));
            });
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    xoa = ui.add(kh::nut_chan_mau(&format!("Xóa {n} vùng"), tk::DO_NUT)).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
                    huy = ui.add(kh::nut_chan("Hủy")).clicked();
                });
            });
        });
        if xoa {
            let da = self.bo.xoa(&ds);
            self.bao(format!("Đã xoá {da} vùng vẽ · Ctrl+Z để hoàn tác"));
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
        let ph = kh::hop(ctx, "xg_tro_giup", 560.0, egui::RichText::new("Xóa ghim — thao tác nhanh").font(font_dam(13.0)), |ui| {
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
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    dong = ui.add(kh::nut_chan("Đóng")).clicked();
                });
            });
        });
        if dong || ph.should_close() {
            self.tro_giup = false;
        }
    }
}
