//! Nâng cao của 1 đầu vào trên máy: gửi PDF hay ảnh 1 trang (DPI, cạnh dài, JPEG) và trang cần đọc. PDF: trang đọc gõ
//! theo cú pháp chip của Cắt nâng cao (Tách văn bản): `đầu`, `cuối`, `6`, `3-4`, `5-cuối`, `cuối-2`, nhiều mục cách
//! nhau bởi dấu phẩy; trống = cả file. Ảnh: chỉ 1 trang (đầu / cuối / số n; dải gõ sẵn → trang đầu của dải). Mô hình
//! chỉ đọc ảnh (Kho mô hình) luôn gửi ảnh 1 trang. Nguồn trên kho không có phần này: gửi thẳng cả file PDF qua URL.

use eframe::egui::{self, RichText};

use crate::chuc_nang::boc_tach::core::profile::NangCaoNguon;
use crate::chuc_nang::tach_van_ban::core::cat_nang_cao::{tach_chuoi_chip, CatNangCao};
use crate::chung::cau_hinh::{CANH_KHOANG, DPI_KHOANG, JPEG_KHOANG};
use crate::giao_dien::{hang_ds as hd, rh};

/// Mẫu chọn nhanh trang đọc: (nhãn, chuỗi chip).
const MAU_TRANG: [(&str, &str); 4] = [("Cả file", ""), ("Đầu", "đầu"), ("Cuối", "cuối"), ("Đầu + cuối", "đầu, cuối")];

/// Tóm tắt 1 dòng: "PDF · cả file" / "Ảnh 300 DPI · đầu + cuối".
pub(crate) fn tom_tat(nc: &NangCaoNguon) -> String {
    if nc.gui_anh {
        return format!("Ảnh {} DPI · {}", nc.dpi, tom_tat_trang_anh(&nc.trang));
    }
    format!("PDF · {}", tom_tat_trang(&nc.trang))
}

/// Trang gửi ảnh: "trang đầu" / "trang cuối" / "trang 3" / "đầu dải 3-5".
fn tom_tat_trang_anh(trang: &str) -> String {
    match TrangAnh::doc(trang) {
        TrangAnh::Dau => "trang đầu".into(),
        TrangAnh::Cuoi => "trang cuối".into(),
        TrangAnh::So(n) => format!("trang {n}"),
        TrangAnh::Dai => format!("đầu dải {}", trang.trim()),
    }
}

/// Lựa chọn 1 trang khi gửi ảnh, đọc từ chuỗi trang đọc.
#[derive(Clone, Copy, PartialEq)]
enum TrangAnh {
    Dau,
    Cuoi,
    So(u32),
    /// Chuỗi nhiều trang (gõ lúc gửi PDF): ảnh lấy trang đầu của dải.
    Dai,
}

impl TrangAnh {
    fn doc(trang: &str) -> Self {
        match trang.trim().to_lowercase().as_str() {
            "" | "đầu" | "1" => Self::Dau,
            "cuối" => Self::Cuoi,
            t => t.parse().map_or(Self::Dai, Self::So),
        }
    }
}

fn tom_tat_trang(trang: &str) -> String {
    let chip = tach_chuoi_chip(trang);
    if chip.is_empty() {
        "cả file".into()
    } else {
        CatNangCao::moi(chip).tom_tat()
    }
}

/// Vẽ ô sửa (mỗi thông số một dòng, mô tả để ở chỗ rê chuột); trả `true` khi có thay đổi.
pub(crate) fn ve(ui: &mut egui::Ui, nc: &mut NangCaoNguon) -> bool {
    let truoc = nc.clone();
    let nhan = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.0)).color(rh::CHU));
    };
    let don_vi = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(12.5)).color(rh::CHU_PHU));
    };
    let so = |ui: &mut egui::Ui, v: &mut u32, (a, b): (u32, u32), ten: &str| {
        let r = ui.add_sized(egui::vec2(72.0, 26.0), egui::DragValue::new(v).range(a..=b).speed(1.0));
        hd::dat_ten(&r, ten);
    };
    egui::Grid::new(ui.next_auto_id()).num_columns(2).min_col_width(110.0).spacing([12.0, 8.0]).show(ui, |ui| {
        nhan(ui, "Gửi cho mô hình");
        ui.horizontal(|ui| {
            ui.radio_value(&mut nc.gui_anh, false, "PDF").on_hover_text("PDF các trang cần đọc (trống = cả file), 1 yêu cầu mỗi file. Mô hình chỉ đọc ảnh tự gửi ảnh 1 trang.");
            ui.radio_value(&mut nc.gui_anh, true, "Ảnh 1 trang").on_hover_text("Mỗi file gửi ảnh 1 trang chọn bên dưới, 1 yêu cầu");
        });
        ui.end_row();
        if nc.gui_anh {
            nhan(ui, "Độ phân giải");
            ui.horizontal(|ui| {
                so(ui, &mut nc.dpi, DPI_KHOANG, "DPI");
                don_vi(ui, "DPI");
            });
            ui.end_row();
            nhan(ui, "Cạnh dài tối đa");
            ui.horizontal(|ui| {
                so(ui, &mut nc.canh_toi_da, CANH_KHOANG, "Cạnh tối đa (px)");
                don_vi(ui, "px");
            });
            ui.end_row();
            nhan(ui, "Chất lượng JPEG");
            so(ui, &mut nc.jpeg, JPEG_KHOANG, "Chất lượng JPEG");
            ui.end_row();
        }
        nhan(ui, "Trang đọc");
        if nc.gui_anh {
            ve_trang_anh(ui, &mut nc.trang);
        } else {
            ve_trang_pdf(ui, &mut nc.trang);
        }
        ui.end_row();
    });
    *nc != truoc
}

/// Trang đọc khi gửi PDF: ô gõ chip + mẫu nhanh.
fn ve_trang_pdf(ui: &mut egui::Ui, trang: &mut String) {
    ui.vertical(|ui| {
        let r = ui.add(egui::TextEdit::singleline(trang).desired_width(200.0).hint_text("trống = cả file"));
        hd::dat_ten(&r, "Trang đọc");
        r.on_hover_text("Ví dụ: đầu, cuối, 6, 3-4, 5-cuối, cuối-2 — cách nhau bởi dấu phẩy");
        ui.horizontal_wrapped(|ui| {
            for (ten, mau) in MAU_TRANG {
                if ui.selectable_label(trang.trim() == mau, ten).clicked() {
                    *trang = mau.into();
                }
            }
        });
        if let Some(e) = CatNangCao::moi(tach_chuoi_chip(trang)).loi() {
            ui.label(RichText::new(e).font(rh::chu(12.5)).color(rh::DO));
        }
    });
}

/// Trang đọc khi gửi ảnh: đúng 1 trang — đầu / cuối / số n.
fn ve_trang_anh(ui: &mut egui::Ui, trang: &mut String) {
    let hien = TrangAnh::doc(trang);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if ui.radio(hien == TrangAnh::Dau, "Trang đầu").clicked() {
                trang.clear();
            }
            if ui.radio(hien == TrangAnh::Cuoi, "Trang cuối").clicked() {
                *trang = "cuối".into();
            }
            let mut n = if let TrangAnh::So(n) = hien { n } else { 2 };
            if ui.radio(matches!(hien, TrangAnh::So(_)), "Trang số").clicked() {
                *trang = n.to_string();
            }
            let r = ui.add_sized(egui::vec2(56.0, 24.0), egui::DragValue::new(&mut n).range(1..=9999).speed(1.0));
            hd::dat_ten(&r, "Trang số");
            if r.changed() {
                *trang = n.to_string();
            }
        });
        if hien == TrangAnh::Dai {
            ui.label(RichText::new(format!("Đang đặt \"{}\" → gửi ảnh trang đầu của dải", trang.trim())).font(rh::chu(12.5)).color(rh::CHU_PHU));
        }
    });
}
