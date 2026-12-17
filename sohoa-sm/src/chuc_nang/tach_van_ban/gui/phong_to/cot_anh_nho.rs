//! Cột ảnh nhỏ bên trái hộp Xem lớn: mọi trang đang hiện của danh sách đang xem (mọi bộ lọc, cả tab Văn bản).
//! Viền, nền chân ô và nền Điểm cắt / Nghi cắt y như ô lưới; trang đang xem mang nền con trỏ. Bấm để chuyển; chỉ dựng
//! các ô đang thấy.

use eframe::egui::{self, Align, Color32, Rect, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::gui::bang_trang::BangTrang;
use crate::chuc_nang::tach_van_ban::gui::{nen_chan, vien_trang, NEN_CON_TRO, NEN_O_CAT, VIEN_CON_TRO};
use crate::chuc_nang::tach_van_ban::gui::anh_da_sua::{lay_anh, ve_dau_xoa, AnhSua, UU_TIEN_COT};
use crate::giao_dien::anh_nho::{self, bac_cho, AnhNho, YeuCau};
use crate::giao_dien::chu_de::{self, CHU_PHU};

pub const RONG_COT: f32 = 104.0;

pub struct DauVao<'a> {
    pub ctx: &'a egui::Context,
    pub b: &'a BangTrang,
    pub ten_hien: &'a [String],
    /// Danh sách đầy đủ của hộp và vị trí các trang đang hiện trong đó.
    pub ds: &'a [u32],
    pub hien: &'a [usize],
    /// Vị trí (trong `ds`) trang đang xem.
    pub i_dang: usize,
    pub cao: f32,
    /// Cuộn tới trang đang xem.
    pub cuon: bool,
}

/// Vẽ cột; trả về vị trí (trong `ds`) của ô vừa được bấm.
pub fn ve(ui: &mut egui::Ui, dv: DauVao, anh: &mut Option<AnhNho>, yeu_cau: &mut Vec<YeuCau>, sua: &mut Option<AnhSua>) -> Option<usize> {
    let DauVao { ctx, b, ten_hien, ds, hien, i_dang, cao, cuon } = dv;
    let mut bam = None;
    ui.allocate_ui_with_layout(egui::vec2(RONG_COT, cao), egui::Layout::top_down(Align::Min), |ui| {
        ui.painter().rect_filled(ui.max_rect(), 3.0, Color32::WHITE);
        let o_w = RONG_COT - 16.0;
        let cao_o = o_w * 1.414 + chu_de::khung(24.0);
        let ppp = ctx.pixels_per_point();
        let mut vung = egui::ScrollArea::vertical().id_salt("phong_to_cot_anh").max_height(cao).auto_shrink([false, false]);
        // Cuộn tới trang đang xem (tính thẳng vị trí: show_rows chỉ dựng các ô đang hiện), trượt mượt ~250 ms; bấm liên
        // tiếp thì đích mới thay đích cũ ngay. Hết hiệu ứng thì trả cuộn cho người dùng.
        let id_dich = egui::Id::NULL.with("phong_to_cot_dich");
        if cuon {
            let vt = hien.iter().position(|&j| j == i_dang).unwrap_or(0);
            let buoc = cao_o + ui.spacing().item_spacing.y;
            ctx.data_mut(|d| d.insert_temp(id_dich, ((vt as f32 + 0.5) * buoc - cao / 2.0).max(0.0)));
        }
        if let Some(dich) = ctx.data(|d| d.get_temp::<f32>(id_dich)) {
            let nay = ctx.animate_value_with_time(egui::Id::NULL.with("phong_to_cot_cuon"), dich, 0.25);
            vung = vung.vertical_scroll_offset(nay);
            if (nay - dich).abs() <= 0.5 {
                ctx.data_mut(|d| d.remove_temp::<f32>(id_dich));
            } else {
                ctx.request_repaint();
            }
        }
        vung.show_rows(ui, cao_o, hien.len(), |ui, hang| {
            for h in hang {
                let i = hien[h];
                let kk = ds[i];
                let tk = &b.trang[kk as usize];
                let (o, ph) = ui.allocate_exact_size(egui::vec2(RONG_COT - 4.0, cao_o), egui::Sense::click());
                let la_cat = matches!(tk.nhan(), Nhan::Split | Nhan::Dau) || tk.nghi_tach();
                if i == i_dang {
                    ui.painter().rect(o.shrink(1.0), 3.0, NEN_CON_TRO, Stroke::new(1.0, VIEN_CON_TRO), StrokeKind::Inside);
                } else if la_cat {
                    ui.painter().rect_filled(o.shrink(1.0), 3.0, NEN_O_CAT);
                }
                // Chân ô luôn tô theo loại trang
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(o.left() + 2.0, o.top() + 4.0 + o_w * 1.414 + 3.0), o.max - egui::vec2(2.0, 2.0)), 2.0, nen_chan(tk));
                let r_anh = Rect::from_min_size(o.min + egui::vec2(6.0, 4.0), egui::vec2(o_w, o_w * 1.414));
                let bac = bac_cho(o_w * ppp);
                let at = lay_anh(anh, yeu_cau, sua, b, kk, bac, UU_TIEN_COT);
                let ve_r = match &at.tex {
                    Some(tex) => anh_nho::ve_xoay(ui.painter(), r_anh, tex, tk.sua.goc),
                    None => {
                        ui.painter().rect_filled(r_anh, 0.0, Color32::from_gray(232));
                        r_anh
                    }
                };
                ve_dau_xoa(ui.painter(), ve_r, &at);
                let (mau, day) = vien_trang(tk);
                let p = ui.painter();
                p.rect_stroke(ve_r, 0.0, Stroke::new(day, mau), StrokeKind::Outside);
                p.text(egui::pos2(o.center().x, o.bottom() - chu_de::khung(8.0)), egui::Align2::CENTER_CENTER, format!("{}.{}", ten_hien[tk.ho_so as usize], b.vi_tri_trang(kk)), egui::FontId::proportional(chu_de::co(10.5)), CHU_PHU);
                if ph.on_hover_text("Xem trang này").clicked() {
                    bam = Some(i);
                }
            }
        });
    });
    bam
}
