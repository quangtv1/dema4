//! Cột ảnh nhỏ bên trái hộp Xem lớn: mọi trang đang hiện của danh sách đang xem (mọi bộ lọc, cả tab Văn bản).
//! Viền theo nhãn như ô lưới (Index liền xanh, Trắng đứt xanh, Split cam, Nghi trắng đứt vàng, Nghi xoay đứt cam),
//! trang đang xem nền xanh nhạt viền 2 px, bấm để chuyển; chỉ dựng các ô đang thấy.

use eframe::egui::{self, Align, Color32, Rect, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::gui::bang_trang::{BangTrang, TrangMeta};
use crate::chuc_nang::tach_van_ban::gui::{ve_net_dut, CAM};
use crate::chuc_nang::tach_van_ban::gui::anh_da_sua::{lay_anh, ve_dau_xoa, AnhSua, UU_TIEN_COT};
use crate::giao_dien::anh_nho::{self, bac_cho, AnhNho, YeuCau};
use crate::giao_dien::chu_de::{self, CHU_PHU, VIEN_NHAT, XANH_COBALT};

pub const RONG_COT: f32 = 104.0;
const VANG: Color32 = Color32::from_rgb(0xD4, 0xA0, 0x00);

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

/// Kiểu viền của 1 trang trên cột ảnh nhỏ: (màu, nét đứt?, dày).
pub fn kieu_vien(t: &TrangMeta) -> (Color32, bool) {
    match t.nhan() {
        Nhan::Index => (XANH_COBALT, false),
        Nhan::Trang => (XANH_COBALT, true),
        Nhan::Split => (CAM, false),
        Nhan::NoiDung if t.nghi_trang() => (VANG, true),
        Nhan::NoiDung if t.nghi_xoay().is_some() => (CAM, true),
        Nhan::NoiDung => (VIEN_NHAT, false),
    }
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
                if i == i_dang {
                    ui.painter().rect(o.shrink(1.0), 3.0, Color32::from_rgb(0xEA, 0xF2, 0xFC), Stroke::new(2.0, XANH_COBALT), StrokeKind::Inside);
                }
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
                let (mau, dut) = kieu_vien(tk);
                let p = ui.painter();
                if dut {
                    ve_net_dut(p, ve_r.expand(1.0), Stroke::new(1.2, mau), 4.0);
                } else {
                    let day = if tk.nhan() == Nhan::NoiDung && !tk.nghi_trang() && tk.nghi_xoay().is_none() { 1.0 } else if tk.nhan() == Nhan::Split { 1.5 } else { 2.0 };
                    p.rect_stroke(ve_r, 0.0, Stroke::new(day, mau), StrokeKind::Outside);
                }
                p.text(egui::pos2(o.center().x, o.bottom() - chu_de::khung(8.0)), egui::Align2::CENTER_CENTER, format!("{}.{}", ten_hien[tk.ho_so as usize], b.vi_tri_trang(kk)), egui::FontId::proportional(chu_de::co(10.5)), CHU_PHU);
                if ph.on_hover_text("Xem trang này").clicked() {
                    bam = Some(i);
                }
            }
        });
    });
    bam
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::Sua;

    fn t(nhan: Nhan, nghi_trang: bool, nghi_xoay: Option<u16>, tay: Option<Nhan>) -> TrangMeta {
        TrangMeta { ho_so: 0, so: 1, dung_luong: 1, rong: 595.0, cao: 842.0, tu_dong: Some(NhanTuDong { nhan, nghi_trang, nghi_xoay }), sua: Sua { tay, ..Sua::default() } }
    }

    #[test]
    fn vien_theo_nhan_nhu_o_luoi() {
        assert_eq!(kieu_vien(&t(Nhan::Index, false, None, None)), (XANH_COBALT, false));
        assert_eq!(kieu_vien(&t(Nhan::Trang, false, None, None)), (XANH_COBALT, true));
        assert_eq!(kieu_vien(&t(Nhan::NoiDung, false, None, Some(Nhan::Split))), (CAM, false));
        assert_eq!(kieu_vien(&t(Nhan::NoiDung, true, None, None)), (VANG, true));
        assert_eq!(kieu_vien(&t(Nhan::NoiDung, false, Some(90), None)), (CAM, true));
        assert_eq!(kieu_vien(&t(Nhan::NoiDung, false, None, None)), (VIEN_NHAT, false));
    }
}
