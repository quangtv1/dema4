//! Đo nhịp trong app (ẩn): đặt biến môi trường `SOHOA_DO_NHIP=1` rồi mở app → góc dưới trái màn Tách hiện thời gian khung
//! (trung bình / lớn nhất 120 khung gần nhất), thả chuột → ảnh đúng, mở hộp → ảnh đầu tiên, thời gian dựng ảnh đã sửa.
//! Chỉ đo và hiển thị tại chỗ; không ghi file, không gửi mạng.

use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::Duration;

use eframe::egui::{self, Align2, Color32, FontId};

const SO_KHUNG: usize = 120;

/// Biến môi trường bật đo.
pub const BIEN_MOI_TRUONG: &str = "SOHOA_DO_NHIP";

fn dang_bat() -> bool {
    static BAT: OnceLock<bool> = OnceLock::new();
    *BAT.get_or_init(|| std::env::var(BIEN_MOI_TRUONG).is_ok_and(|v| v == "1"))
}

#[derive(Default)]
pub struct DoNhip {
    khung: VecDeque<f32>,
}

impl DoNhip {
    pub fn bat(&self) -> bool {
        dang_bat()
    }

    /// Ghi thời gian dựng 1 khung màn Tách (ms).
    pub fn ghi(&mut self, d: Duration) {
        if !dang_bat() {
            return;
        }
        self.khung.push_back(d.as_secs_f32() * 1000.0);
        while self.khung.len() > SO_KHUNG {
            self.khung.pop_front();
        }
    }

    /// (trung bình, lớn nhất) ms.
    pub fn tong(&self) -> (f32, f32) {
        let n = self.khung.len().max(1) as f32;
        (self.khung.iter().sum::<f32>() / n, self.khung.iter().copied().fold(0.0, f32::max))
    }

    /// Lớp chữ nhỏ góc dưới trái; `thoi_gian` = các số đo khác (nhãn, ms).
    pub fn ve(&self, ctx: &egui::Context, thoi_gian: &[(&str, Option<f32>)]) {
        if !dang_bat() {
            return;
        }
        let (tb, max) = self.tong();
        let mut chu = format!("khung {tb:.1} ms (max {max:.1})");
        for (ten, v) in thoi_gian {
            if let Some(v) = v {
                chu.push_str(&format!(" · {ten} {v:.0} ms"));
            }
        }
        let man = ctx.content_rect();
        egui::Area::new(egui::Id::unique("do_nhip")).order(egui::Order::Tooltip).interactable(false).pivot(Align2::LEFT_BOTTOM).fixed_pos(man.left_bottom() + egui::vec2(8.0, -8.0)).show(ctx, |ui| {
            let g = ui.painter().layout_no_wrap(chu, FontId::monospace(11.0), Color32::WHITE);
            let (r, _) = ui.allocate_exact_size(g.size() + egui::vec2(10.0, 4.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 3.0, Color32::from_black_alpha(190));
            ui.painter().galley(r.min + egui::vec2(5.0, 2.0), g, Color32::WHITE);
        });
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn khong_bat_thi_khong_ghi() {
        // Biến môi trường không đặt trong test → tắt: không giữ số đo, không vẽ
        let mut d = DoNhip::default();
        d.ghi(Duration::from_millis(5));
        assert!(d.khung.is_empty() || dang_bat());
        assert_eq!(DoNhip::default().tong(), (0.0, 0.0));
    }

    #[test]
    fn tong_tinh_tb_va_max() {
        let mut d = DoNhip::default();
        d.khung.extend([2.0, 4.0, 9.0]);
        assert_eq!(d.tong(), (5.0, 9.0));
    }
}
