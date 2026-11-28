//! Icon SVG của prototype màn Xóa ghim, dùng **nguyên văn** (tách bằng script từ `prototype-xoa-ghim.html` sang
//! `assets/icon_xg/<khoá>.svg`): bộ mặc định Lucide mảnh (nét 1,25), các icon dựng bằng hàm của prototype (bánh răng, Scan
//! hướng, −/+, xoay 90°) và mọi icon vẽ sẵn (menu, danh sách, thanh dưới, màn trống, hộp Cấu hình…). Nguồn, giấy phép:
//! `assets/icon_xg/LICENSE.md`.
//!
//! Vẽ: `ve(ui, o, "goc_tt", Some(mau))` hoặc `anh(ui.ctx(), "goc_tt", Some(mau), cỡ)` → `egui::Image`.
//! `mau = Some(c)`: thay `currentColor` bằng `c`; icon màu cố định (không có `currentColor`) thì mọi màu nét / tô trừ trắng
//! đổi sang `c` (icon một màu như caret, mũi tên). `None`: giữ màu gốc của prototype. Ảnh dựng bằng bộ đọc SVG của
//! `egui_extras` đúng cỡ hiển thị × `pixels_per_point` (nét sắc trên Retina), lưu đệm theo (khoá, màu, cỡ).
//! Chữ `<text>` trong SVG (`lon_pdf` "PDF", `trang_le` "1·3", `trang_chan` "2·4") không được vẽ vì bộ đọc không nạp phông:
//! nơi dùng tự in chữ đó bằng painter.

use eframe::egui::{self, Color32, Rect};
use std::collections::HashSet;

macro_rules! ds_icon {
    ($($k:literal,)*) => {
        &[$(($k, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon_xg/", $k, ".svg"))),)*]
    };
}

/// (khoá, SVG).
pub(crate) const DS: &[(&str, &str)] = ds_icon!(
    "ai",
    "an_dich",
    "bao_ve",
    "canh_bao",
    "caret",
    "cau_hinh",
    "cfg_dau",
    "cfg_den_trang",
    "cfg_dong_ho",
    "cfg_dpi",
    "cfg_ghi_de",
    "cfg_hai_khung",
    "cfg_hieu_nang",
    "cfg_khien",
    "cfg_kieu_xem",
    "cfg_layout",
    "cfg_lop",
    "cfg_luoi",
    "cfg_mat",
    "cfg_muc_luc",
    "cfg_nen",
    "cfg_nen_trang",
    "cfg_net_den",
    "cfg_noi",
    "cfg_tab_boc",
    "cfg_tab_dem",
    "cfg_tab_tach",
    "cfg_tab_xoa_ghim",
    "cfg_xuat",
    "chay",
    "chev_phai",
    "chev_trai",
    "chev_xuong",
    "cong",
    "dau_xanh",
    "frame",
    "goc_dp",
    "goc_dt",
    "goc_tp",
    "goc_tt",
    "hh_cat",
    "hoan_tac",
    "khung_giu",
    "kinh_lup",
    "lon_pdf",
    "lon_thu_muc",
    "menu_cau_hinh",
    "menu_chuc_nang",
    "menu_crop",
    "menu_tep",
    "menu_tro_giup",
    "mep_duoi",
    "mep_phai",
    "mep_trai",
    "mep_tren",
    "mo_dich",
    "mo_ds",
    "moi_trang",
    "mui_xuong",
    "scan_huong",
    "tab_crop",
    "tab_xoa",
    "tai",
    "thu_ds",
    "thu_gon",
    "trang_chan",
    "trang_le",
    "trang_nay",
    "tru",
    "tt_chua",
    "tt_doi",
    "tt_mat",
    "tt_xong",
    "vua_cao",
    "vua_ngang",
    "vung_xoa",
    "xoa_ve",
    "xoay_phai",
    "xoay_trai",
);

fn svg_cua(khoa: &str) -> &'static str {
    match DS.iter().find(|(k, _)| *k == khoa) {
        Some((_, s)) => s,
        None => {
            debug_assert!(false, "thiếu icon {khoa}");
            DS[0].1
        }
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// SVG của `khoa` tô màu `mau` (xem chú thích mô-đun).
pub(crate) fn svg_mau(khoa: &str, mau: Option<Color32>) -> String {
    let goc = svg_cua(khoa);
    let Some(c) = mau else { return goc.to_string() };
    let h = hex(c);
    if goc.contains("currentColor") {
        return goc.replace("currentColor", &h);
    }
    let mut ra = String::with_capacity(goc.len());
    let mut con = goc;
    while let Some(i) = con.find("=\"#") {
        let (truoc, sau) = con.split_at(i + 3);
        let het = sau.find('"').unwrap_or(sau.len());
        let gia_tri = &sau[..het];
        let la_mau = truoc.ends_with("stroke=\"#") || truoc.ends_with("fill=\"#");
        ra.push_str(&truoc[..truoc.len() - 1]);
        if la_mau && !matches!(gia_tri.to_ascii_lowercase().as_str(), "fff" | "ffffff") {
            ra.push_str(&h);
        } else {
            ra.push('#');
            ra.push_str(gia_tri);
        }
        con = &sau[het..];
    }
    ra.push_str(con);
    ra
}

/// Đăng ký (1 lần mỗi khoá + màu) và trả URI ảnh.
fn uri(ctx: &egui::Context, khoa: &str, mau: Option<Color32>) -> String {
    let u = format!("bytes://xg_icon/{khoa}/{}.svg", mau.map_or("goc".to_string(), |c| hex(c)[1..].to_string()));
    let id = egui::Id::unique("xg_icon_svg_da_dang_ky");
    let moi = ctx.data_mut(|d| d.get_temp_mut_or_default::<HashSet<String>>(id).insert(u.clone()));
    if moi {
        ctx.include_bytes(u.clone(), svg_mau(khoa, mau).into_bytes());
    }
    u
}

/// Ảnh icon `khoa` cỡ `kich` điểm; alpha của `mau` áp bằng tint.
pub(crate) fn anh(ctx: &egui::Context, khoa: &str, mau: Option<Color32>, kich: egui::Vec2) -> egui::Image<'static> {
    let img = egui::Image::new(uri(ctx, khoa, mau)).fit_to_exact_size(kich);
    match mau {
        Some(c) if c.a() < 255 => img.tint(Color32::from_white_alpha(c.a())),
        _ => img,
    }
}

/// Vẽ icon `khoa` lấp đầy khung `o` (không tạo widget).
pub(crate) fn ve(ui: &egui::Ui, o: Rect, khoa: &str, mau: Option<Color32>) {
    anh(ui.ctx(), khoa, mau, o.size()).paint_at(ui, o);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moi_icon_la_svg_va_khoa_khong_trung() {
        let mut da = HashSet::new();
        for (k, s) in DS {
            assert!(da.insert(*k), "trùng khoá {k}");
            assert!(s.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" ") && s.trim_end().ends_with("</svg>"), "{k}");
            assert!(s.contains("viewBox="), "{k}");
        }
    }

    #[test]
    fn to_mau_thay_currentcolor_hoac_mau_co_dinh() {
        let c = Color32::from_rgb(0x25, 0x63, 0xEB);
        let s = svg_mau("goc_tt", Some(c));
        assert!(!s.contains("currentColor") && s.contains("#2563eb") && s.contains("fill-opacity=\"0.18\""));
        assert!(svg_mau("caret", Some(c)).contains("stroke=\"#2563eb\""));
        // Trắng giữ nguyên (chấm than trắng trên nền đỏ)
        let m = svg_mau("tt_mat", Some(c));
        assert!(m.contains("fill=\"#fff\"") && !m.contains("#dc2626"));
        assert_eq!(svg_mau("caret", None), svg_cua("caret"));
    }

    #[test]
    fn moi_icon_doc_duoc_bang_bo_doc_svg() {
        for (k, s) in DS {
            let anh = egui_extras::image::load_svg_bytes_with_size(s.as_bytes(), egui::load::SizeHint::Size { width: 48, height: 48, maintain_aspect_ratio: true }, &Default::default());
            assert!(anh.is_ok(), "{k}: {:?}", anh.err());
        }
    }
}
