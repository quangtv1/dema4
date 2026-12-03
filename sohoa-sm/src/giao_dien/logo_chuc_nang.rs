//! Logo lớn của từng chức năng (màn giới thiệu): nét mảnh một màu kiểu cổ điển, không nền —
//! Đếm trang A4 (chồng trang + "A4"), Tách văn bản (một văn bản rẽ nhánh thành hai),
//! Sinh mục lục (trang danh sách đánh số), Bóc tách dữ liệu (văn bản → bảng), Đổi tên (Bàn giao) (văn bản + ô tên có con trỏ),
//! Ký số (trang có chữ ký + bút), Đóng gói SIP (hộp gói), Xóa ghim (trang + kẹp ghim + dấu ✕), Scan Canon (máy quét nạp tờ giấy).
//! Các nét không chồng lên nhau nên không cần tô nền che (đặt được trên nền trắng hay xám).

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logo {
    MucLuc,
    BocTach,
}

/// Màu nét chung của mọi logo.
const MAU: Color32 = Color32::from_rgb(0x3C, 0x48, 0x58);

/// Viền trang giấy góc gấp phải trên (`gap` = cạnh góc gấp).
fn trang(p: &egui::Painter, r: Rect, gap: f32, net: Stroke) {
    let vien = vec![r.left_top(), egui::pos2(r.right() - gap, r.top()), egui::pos2(r.right(), r.top() + gap), r.right_bottom(), r.left_bottom()];
    p.add(Shape::closed_line(vien, net));
    p.add(Shape::line(vec![egui::pos2(r.right() - gap, r.top()), egui::pos2(r.right() - gap, r.top() + gap), egui::pos2(r.right(), r.top() + gap)], net));
}

/// Vẽ logo vào ô vuông `o` (màu nét chung).
pub fn ve(p: &egui::Painter, o: Rect, logo: Logo) {
    ve_mau(p, o, logo, MAU);
}

/// Như `ve`, màu nét tuỳ chọn (Trang chủ: rê chuột → xanh, chức năng chưa dùng được → mờ).
pub fn ve_mau(p: &egui::Painter, o: Rect, logo: Logo, mau: Color32) {
    let s = o.width();
    let q = |x: f32, y: f32| -> Pos2 { egui::pos2(o.left() + x * s, o.top() + y * s) };
    let hcn = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(q(x0, y0), q(x1, y1));
    let net = Stroke::new((s * 0.03).max(1.5), mau);
    let net_manh = Stroke::new((s * 0.022).max(1.2), mau);
    let dam = |co: f32| egui::FontId::new(s * co, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into()));
    match logo {
        Logo::MucLuc => {
            // Trang danh sách: tiêu đề, 3 dòng có ô số 1-2-3, vạch chữ, chấm dẫn tới số trang
            trang(p, hcn(0.20, 0.12, 0.80, 0.88), s * 0.12, net);
            p.line_segment([q(0.33, 0.26), q(0.57, 0.26)], net);
            for (i, y) in [0.42, 0.57, 0.72].into_iter().enumerate() {
                let o_so = Rect::from_center_size(q(0.34, y), egui::vec2(s * 0.11, s * 0.11));
                p.rect_stroke(o_so, 1.5, net_manh, egui::StrokeKind::Middle);
                p.text(o_so.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), dam(0.075), mau);
                p.line_segment([q(0.44, y), q(0.57, y)], net_manh);
                for k in 0..3 {
                    p.circle_filled(q(0.61 + k as f32 * 0.035, y), s * 0.009, mau);
                }
            }
        }
        Logo::BocTach => {
            // Văn bản có dòng chữ → mũi tên → bảng 3 hàng 2 cột
            trang(p, hcn(0.12, 0.14, 0.50, 0.86), s * 0.10, net);
            for (y, x1) in [(0.36, 0.40), (0.46, 0.43), (0.56, 0.36), (0.66, 0.42)] {
                p.line_segment([q(0.19, y), q(x1, y)], net_manh);
            }
            p.line_segment([q(0.54, 0.50), q(0.62, 0.50)], net);
            p.add(Shape::line(vec![q(0.58, 0.45), q(0.63, 0.50), q(0.58, 0.55)], net));
            p.rect_stroke(hcn(0.67, 0.30, 0.92, 0.70), 1.5, net, egui::StrokeKind::Middle);
            for y in [0.433, 0.566] {
                p.line_segment([q(0.67, y), q(0.92, y)], net_manh);
            }
            p.line_segment([q(0.77, 0.30), q(0.77, 0.70)], net_manh);
        }
    }
}
