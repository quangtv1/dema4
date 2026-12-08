//! Trang chính kiểu Cổ điển: dải đầu xám trơn cao 84 (icon nét đen trắng trên ô trắng viền mảnh, tên cỡ 17, mô tả, liên kết
//! "Hướng dẫn" bên phải), hàng "Đầu vào:" (ô chọn + nút mở), danh sách "Gần đây" một cột bên trái và cột "Cách làm" (bước
//! đánh số nối nét dọc) bên phải. Dữ liệu và việc bấm dùng chung với bản Red Hat (`ManDau`, `BamManDau`); danh sách phụ
//! (`CotPhu`) không có ở kiểu này. Riêng Ký số và Đóng gói SIP giữ thêm nhãn tính năng cạnh tên, phím tắt và ô "Chỉ cần kiểm tra chữ ký?"
//! dưới các bước.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use super::{menu_nguon_khac, chu_nhan, doan, id_loi_dan, BamManDau, KhoiPhu, ManDau, NutVao, PhanRieng, TheDuoi, CAM_LOI, THOI_GIAN_BAO_LOI};
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::chu_de::{co, khung, MD_LINK};
use crate::giao_dien::gan_day::ChucNang;
use crate::giao_dien::{icon_svg, lich_su_mo, rh};

const NEN_DAU: Color32 = Color32::from_rgb(0xf1, 0xf2, 0xf4);
const VIEN_DAU: Color32 = Color32::from_rgb(0xdf, 0xe2, 0xe6);
const VIEN_ICON: Color32 = Color32::from_rgb(0xc9, 0xcd, 0xd3);
const VIEN_O: Color32 = Color32::from_rgb(0xc4, 0xc9, 0xd0);
const NEN_NUT: Color32 = Color32::from_rgb(0xf6, 0xf7, 0xf8);
const NEN_NUT_RE: Color32 = Color32::from_rgb(0xe9, 0xeb, 0xee);
const KE: Color32 = Color32::from_rgb(0xe5, 0xe7, 0xeb);
const NOI_BUOC: Color32 = Color32::from_rgb(0xdf, 0xe3, 0xe8);
const VIEN_SO: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xa8);
const CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
const CHU_MO_TA: Color32 = Color32::from_rgb(0x4b, 0x52, 0x5c);
const CHU_PHU: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
const CHU_O: Color32 = Color32::from_rgb(0x8a, 0x90, 0x99);

const CAO_DAU: f32 = 84.0;
/// Bề rộng khối nội dung (cột trái + khe + cột "Cách làm") khi cửa sổ đủ rộng.
const RONG_NOI_DUNG: f32 = 1050.0;
const RONG_COT: f32 = 240.0;
/// Khe giữa cột trái và vạch dọc của cột "Cách làm".
const KHE_COT: f32 = 32.0;
/// Khối nội dung hẹp hơn mức này thì ẩn cột "Cách làm".
const RONG_CO_COT: f32 = 760.0;
const CAO_O: f32 = 30.0;

/// Cao hàng "Đầu vào:" theo cỡ chữ đang chọn.
fn cao_o() -> f32 {
    khung(CAO_O)
}

/// Bề rộng cột "Cách làm" theo cỡ chữ đang chọn (chữ trong cột tự xuống dòng, không cắt).
fn rong_cot() -> f32 {
    khung(RONG_COT)
}

/// Chức năng nào vẽ bằng kiểu này: mọi chức năng đã làm xong (chưa gồm chức năng đang phát triển).
pub(super) fn ap_dung(md: &ManDau) -> bool {
    !md.dang_phat_trien
}

/// Chức năng giữ nhãn tính năng cạnh tên, phím tắt và ô lời mời dưới các bước (Ký số, Đóng gói SIP).
fn co_phan_phu(md: &ManDau) -> bool {
    matches!(md.cn, Some(ChucNang::KySo | ChucNang::DongGoi))
}

fn icon_chuc_nang(cn: Option<ChucNang>) -> &'static str {
    match cn {
        Some(ChucNang::Dem) => "cd_dem",
        Some(ChucNang::Tach) => "cd_tach",
        Some(ChucNang::MucLuc) => "cd_muc_luc",
        Some(ChucNang::BocTach) => "cd_boc",
        Some(ChucNang::XoaGhim) => "cd_ghim",
        Some(ChucNang::ScanCanon) => "cd_scan",
        Some(ChucNang::KySo) => "cd_ky",
        Some(ChucNang::DongGoi) => "cd_goi",
        None => "cd_doi_ten",
    }
}

/// (bề ngang khối nội dung, x trái khối, có cột "Cách làm", bề ngang cột trái).
fn bo_cuc(vung: Rect) -> (f32, f32, bool, f32) {
    let rong = (vung.width() - 32.0).clamp(0.0, RONG_NOI_DUNG);
    let x0 = vung.center().x - rong / 2.0;
    let co_cot = rong >= RONG_CO_COT;
    let trai = if co_cot { rong - rong_cot() - KHE_COT } else { rong };
    (rong, x0, co_cot, trai)
}

pub(super) fn ve_noi_dung(ui: &mut egui::Ui, md: &ManDau, mut rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let (rong, x0, co_cot, rong_trai) = bo_cuc(vung);
    let dau = Rect::from_min_size(vung.min, egui::vec2(vung.width(), khung(CAO_DAU)));
    ve_dau(ui, md, dau, x0, rong, co_cot.then_some(rong_trai));
    let cao_dau_cot = rieng.as_deref().map_or(0.0, |r| r.cao_dau_cot_phai());
    let mut kq = None;
    let mut y = dau.bottom() + 23.0;
    // Đầu vào: hàng "Đầu vào:" chuẩn, hoặc vùng của chức năng thay vào
    if let Some(r) = rieng.as_deref_mut() {
        let cao = r.cao_dau_vao();
        if cao > 0.0 {
            let o = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong_trai, cao));
            kq = ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| r.ve_dau_vao(ui, o)).inner;
            y = o.bottom() + 16.0;
        }
        if cao_dau_cot > 0.0 && !co_cot {
            let o = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong_cot(), cao_dau_cot));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| r.ve_dau_cot_phai(ui, o)).inner;
            kq = kq.or(k);
            y = o.bottom() + 16.0;
        }
        if r.cao_khoi() > 0.0 {
            let o = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong_trai, r.cao_khoi()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| r.ve_khoi(ui, o));
            y = o.bottom() + 16.0;
        }
    } else {
        kq = ve_hang_vao(ui, md, egui::pos2(x0, y), rong_trai);
        y += cao_o() + 22.0;
    }
    if let Some(k) = khoi {
        let o = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong_trai, k.cao));
        ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| (k.ve)(ui, o));
        y += k.cao + 16.0;
    }
    if let Some(cn) = md.cn {
        let o = Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x0 + rong_trai, (vung.bottom() - 8.0).max(y + khung(120.0))));
        let tieu = rieng.as_deref().map(|r| r.tieu_de_gan_day());
        ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| lich_su_mo::ve_co_dien(ui, cn, md.ten, tieu));
    }
    if co_cot {
        let x_cot = x0 + rong_trai + KHE_COT;
        let o = Rect::from_min_max(egui::pos2(x_cot, dau.bottom()), egui::pos2(x_cot + rong_cot(), vung.bottom()));
        let k = ve_cach_lam(ui, md, o, rieng, cao_dau_cot);
        kq = kq.or(k);
    }
    super::ve_lop_phu(ui, md, vung.shrink(12.0));
    kq
}

/// Dải đầu: ô icon 52 trắng viền mảnh, tên (cỡ 17), mô tả ≤ 2 dòng, liên kết "Hướng dẫn" ở mép phải khối nội dung.
fn ve_dau(ui: &mut egui::Ui, md: &ManDau, dau: Rect, x0: f32, rong: f32, rong_trai: Option<f32>) {
    let p = ui.painter().clone();
    p.rect_filled(dau, 0.0, NEN_DAU);
    p.hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_DAU));
    let o = Rect::from_min_size(egui::pos2(x0, dau.center().y - 26.0), egui::vec2(52.0, 52.0));
    p.rect(o, 8.0, Color32::WHITE, Stroke::new(1.0, VIEN_ICON), egui::StrokeKind::Inside);
    icon_svg::ve(ui, Rect::from_center_size(o.center(), egui::vec2(34.0, 32.0)), icon_chuc_nang(md.cn), Some(CHU));
    // Liên kết "Hướng dẫn": biểu tượng ? trong vòng tròn + chữ xanh, căn phải
    let g_lk = p.layout_no_wrap("Hướng dẫn".into(), rh::chu(13.0), MD_LINK);
    let w_lk = 15.0 + 6.0 + g_lk.size().x;
    let x_lk = x0 + rong - 6.0 - w_lk;
    let vung_lk = Rect::from_min_size(egui::pos2(x_lk, dau.center().y - khung(20.0) / 2.0), egui::vec2(w_lk, khung(20.0)));
    let ph = ui.interact(vung_lk.expand2(egui::vec2(4.0, 2.0)), ui.scope_id().with("md_cd_huong_dan"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Hướng dẫn"));
    let tam = egui::pos2(x_lk + 7.5, vung_lk.center().y);
    p.circle_stroke(tam, 7.0, Stroke::new(1.3, MD_LINK));
    p.text(tam, egui::Align2::CENTER_CENTER, "?", rh::dam(10.5), MD_LINK);
    let h_lk = g_lk.size().y;
    p.galley(egui::pos2(x_lk + 21.0, vung_lk.center().y - h_lk / 2.0), g_lk, MD_LINK);
    if ph.hovered() || ph.has_focus() {
        p.hline(egui::Rangef::new(x_lk + 21.0, vung_lk.right()), vung_lk.center().y + h_lk / 2.0 - 1.0, Stroke::new(1.0, MD_LINK));
    }
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        chan_trang::dat_viec(ui.ctx(), ViecChung::HuongDan);
    }
    // Tên + mô tả, căn giữa dọc dải đầu
    let x = o.right() + 18.0;
    // Có cột "Cách làm": mô tả dừng ở mép cột trái; không có thì dừng trước liên kết
    let ben_phai = rong_trai.map_or(x_lk - 24.0, |t| x0 + t);
    let rong_chu = (ben_phai - x).max(120.0);
    let ten = p.layout_no_wrap(md.ten.into(), rh::dam(17.0), CHU);
    let mo_ta = doan(ui, md.mo_ta, rh::chu(13.0), CHU_MO_TA, rong_chu, co(18.2), 2);
    let (h_ten, h_mo_ta) = (ten.size().y, mo_ta.size().y);
    let w_ten = ten.size().x;
    // Có nhãn tính năng: hàng tên cao đủ chứa nhãn
    let h_hang = if co_phan_phu(md) { h_ten.max(khung(20.0)) } else { h_ten };
    let y = dau.center().y - (h_hang + 2.0 + h_mo_ta) / 2.0;
    chu_nhan(ui, "md_cd_ten", egui::pos2(x, y + (h_hang - h_ten) / 2.0), ten, md.ten);
    if co_phan_phu(md) {
        // Nhãn tính năng cùng dòng với tên: nền trắng, viền mảnh, góc 3; nhãn nào vượt mép chữ thì bỏ
        let mut xn = x + w_ten + 14.0;
        for t in md.the {
            let g = p.layout_no_wrap((*t).into(), rh::chu(11.5), CHU_MO_TA);
            let o = Rect::from_min_size(egui::pos2(xn, y + h_hang / 2.0 - khung(20.0) / 2.0), egui::vec2(g.size().x + 18.0, khung(20.0)));
            if o.right() > ben_phai {
                break;
            }
            p.rect(o, 3.0, Color32::WHITE, Stroke::new(1.0, VIEN_ICON), egui::StrokeKind::Inside);
            chu_nhan(ui, ("md_cd_nhan", *t), egui::pos2(o.left() + 9.0, o.center().y - g.size().y / 2.0), g, t);
            xn = o.right() + 6.0;
        }
    }
    chu_nhan(ui, "md_cd_mo_ta", egui::pos2(x, y + h_hang + 2.0), mo_ta, md.mo_ta);
}

/// Câu gợi ý trong ô chọn theo loại đầu vào chức năng nhận.
fn goi_y_o(md: &ManDau) -> String {
    let n = md.nhan;
    let loai = match (n.thu_muc, n.pdf, n.bien_muc) {
        (true, true, _) => "thư mục, file PDF",
        (true, false, _) => "thư mục",
        (false, _, true) => "file .xlsx, .csv",
        _ => "file",
    };
    format!("Chọn hoặc kéo thả {loai} vào đây…")
}

/// Icon, nhãn và việc bấm của một nút mở.
fn nut_cua(v: NutVao) -> (&'static str, Option<&'static str>, Option<BamManDau>) {
    match v {
        NutVao::ThuMuc(t) => (t, Some("cd_thu_muc"), Some(BamManDau::MoThuMuc)),
        NutVao::FilePdf => ("Mở file PDF", Some("cd_pdf"), Some(BamManDau::MoFile)),
        NutVao::FileBienMuc => ("Mở file biên mục", Some("cd_bang"), Some(BamManDau::MoFile)),
        NutVao::NguonKhac => ("Nguồn khác", None, None),
        NutVao::Lenh(t) => (t, None, Some(BamManDau::Lenh(t))),
    }
}

/// Hàng "Đầu vào:" tại `goc` rộng `rong`: nhãn, ô chọn (chỉ báo, nhận kéo thả / dán) và các nút mở xếp từ mép phải.
fn ve_hang_vao(ui: &mut egui::Ui, md: &ManDau, goc: egui::Pos2, rong: f32) -> Option<BamManDau> {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap("Đầu vào:".into(), rh::chu(13.0), CHU);
    let h = g.size().y;
    chu_nhan(ui, "md_cd_dau_vao", egui::pos2(goc.x, goc.y + cao_o() / 2.0 - h / 2.0), g, "Đầu vào:");
    let f_nut = rh::dam(13.0);
    let nut: Vec<_> = md.vao.iter().map(|v| (*v, nut_cua(*v))).collect();
    // Bề rộng nút: đệm 12, icon 18 + khe 7; "Nguồn khác" có mây 16 và mũi tên
    let rong_nut: Vec<f32> = nut
        .iter()
        .map(|(v, (t, ic, _))| {
            let chu = p.layout_no_wrap((*t).into(), f_nut.clone(), CHU).size().x;
            match (v, ic) {
                (NutVao::NguonKhac, _) => 12.0 + 16.0 + 7.0 + chu + 7.0 + 10.0 + 12.0,
                (_, Some(_)) => 12.0 + 18.0 + 7.0 + chu + 12.0,
                _ => 12.0 + chu + 12.0,
            }
        })
        .collect();
    let tong: f32 = rong_nut.iter().sum::<f32>() + 8.0 * nut.len().saturating_sub(1) as f32;
    let x_vao = goc.x + khung(66.0);
    let x_nut0 = if md.nhan.co_nhan() { goc.x + rong - tong } else { x_vao };
    if md.nhan.co_nhan() {
        ve_o_chon(ui, md, Rect::from_min_max(egui::pos2(x_vao, goc.y), egui::pos2((x_nut0 - 8.0).max(x_vao + 60.0), goc.y + cao_o())));
    }
    let mut kq = None;
    let mut x = x_nut0;
    for (i, ((v, (ten, icon, bam)), w)) in nut.iter().zip(&rong_nut).enumerate() {
        let o = Rect::from_min_size(egui::pos2(x, goc.y), egui::vec2(*w, cao_o()));
        x += w + 8.0;
        let ph = ui.interact(o, ui.scope_id().with(("md_cd_nut", i)), Sense::click());
        let nhan = if *v == NutVao::NguonKhac { "Nguồn khác…" } else { *ten };
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nhan));
        p.rect(o, 3.0, if ph.hovered() { NEN_NUT_RE } else { NEN_NUT }, Stroke::new(1.0, VIEN_O), egui::StrokeKind::Inside);
        let gt = p.layout_no_wrap((*ten).into(), f_nut.clone(), CHU);
        let mut xc = o.left() + 12.0;
        if let Some(khoa) = icon {
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(xc + 9.0, o.center().y), egui::vec2(18.0, 18.0)), khoa, None);
            xc += 18.0 + 7.0;
        } else if *v == NutVao::NguonKhac {
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(xc + 8.0, o.center().y), egui::vec2(16.0, 16.0)), "may", Some(CHU));
            xc += 16.0 + 7.0;
        }
        let w_chu = gt.size().x;
        p.galley(egui::pos2(xc, o.center().y - gt.size().y / 2.0), gt, CHU);
        if *v == NutVao::NguonKhac {
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(xc + w_chu + 7.0 + 5.0, o.center().y), egui::vec2(10.0, 10.0)), "chev_xuong", Some(CHU));
        }
        let ph = ph.on_hover_cursor(egui::CursorIcon::PointingHand);
        if bam.is_none() {
            if let Some(b) = menu_nguon_khac(&ph) {
                kq = Some(b);
            }
        } else if ph.clicked() {
            kq = bam.clone();
        }
    }
    kq
}

/// Ô chọn `o`: chỉ báo đầu vào (icon + câu gợi ý hoặc câu báo dán sai 4 giây); đang kéo file vào thì viền xanh.
fn ve_o_chon(ui: &mut egui::Ui, md: &ManDau, o: Rect) {
    let p = ui.painter().clone();
    let dang_keo = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    p.rect_filled(o, 3.0, Color32::WHITE);
    p.rect_stroke(o, 3.0, if dang_keo { Stroke::new(2.0, rh::XANH) } else { Stroke::new(1.0, VIEN_O) }, egui::StrokeKind::Inside);
    let khoa = if md.nhan.thu_muc {
        "cd_thu_muc"
    } else if md.nhan.pdf {
        "cd_pdf"
    } else {
        "cd_bang"
    };
    icon_svg::ve(ui, Rect::from_center_size(egui::pos2(o.left() + 19.0, o.center().y), egui::vec2(18.0, 18.0)), khoa, None);
    let loi = ui.ctx().data(|d| d.get_temp::<(String, f64)>(id_loi_dan()));
    let bay_gio = ui.input(|i| i.time);
    let (chu, mau) = match loi {
        Some((chu, luc)) if bay_gio - luc < THOI_GIAN_BAO_LOI => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(THOI_GIAN_BAO_LOI - (bay_gio - luc) + 0.05));
            (format!("Không phải {} có trên máy: {chu}", md.nhan.ten_loai()), CAM_LOI)
        }
        _ => (goi_y_o(md), CHU_O),
    };
    let g = rh::cat(&p, &chu, rh::chu(13.0), mau, (o.width() - 46.0).max(40.0), false);
    chu_nhan(ui, "md_cd_o_chon", egui::pos2(o.left() + 36.0, o.center().y - g.size().y / 2.0), g, &chu);
}

/// Cột "Cách làm" trong `vung`: vạch dọc bên trái, tiêu đề, rồi 3 bước (số trong vòng tròn viền mảnh nối bằng nét dọc).
fn ve_cach_lam(ui: &mut egui::Ui, md: &ManDau, vung: Rect, rieng: Option<&mut (dyn PhanRieng + '_)>, cao_dau_cot: f32) -> Option<BamManDau> {
    let p = ui.painter().clone();
    p.vline(vung.left(), egui::Rangef::new(vung.top() + 13.0, vung.bottom() - 8.0), Stroke::new(1.0, KE));
    let x = vung.left() + 21.0;
    let rong = vung.right() - x - 2.0;
    let tieu = p.layout_no_wrap("Cách làm".into(), rh::dam(12.5), CHU_PHU);
    let h_tieu = tieu.size().y;
    chu_nhan(ui, "md_cd_cach_lam", egui::pos2(x, vung.top() + khung(32.0) - h_tieu / 2.0), tieu, "Cách làm");
    let mut y = vung.top() + khung(44.0);
    let mut kq = None;
    if let Some(r) = rieng {
        if cao_dau_cot > 0.0 {
            let o = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong, cao_dau_cot));
            kq = ui.scope_builder(egui::UiBuilder::new().max_rect(o), |ui| r.ve_dau_cot_phai(ui, o)).inner;
            y = o.bottom() + 16.0;
        }
    }
    let n = md.buoc.len();
    for (i, b) in md.buoc.iter().enumerate() {
        let ten = p.layout_no_wrap(b.ten.into(), rh::dam(13.0), CHU);
        let goi_y = doan(ui, b.goi_y, rh::chu(12.0), CHU_PHU, rong - 28.0, co(17.0), 3);
        let (h_ten, h_goi_y) = (ten.size().y, goi_y.size().y);
        let tam = egui::pos2(x + 10.0, y + 5.0 + h_ten / 2.0 - 1.0);
        p.circle(tam, khung(10.0), Color32::WHITE, Stroke::new(1.0, VIEN_SO));
        let so = p.layout_no_wrap((i + 1).to_string(), rh::chu(11.5), CHU);
        p.galley(tam - so.size() / 2.0, so, CHU);
        chu_nhan(ui, ("md_cd_buoc", i), egui::pos2(x + 28.0, y + 5.0), ten, b.ten);
        chu_nhan(ui, ("md_cd_buoc_goi_y", i), egui::pos2(x + 28.0, y + 5.0 + h_ten + 1.0), goi_y, b.goi_y);
        let mut cao = 5.0 + (h_ten + 1.0 + h_goi_y).max(khung(20.0)) + 5.0 + 9.0;
        // Cây thư mục mẫu dưới bước 1 — chỉ khi cột còn chỗ cho các bước sau
        if i == 0 {
            let c = super::cao_cay_mau(ui, md, rong - 28.0);
            if c > 0.0 && y + cao + c + 200.0 <= vung.bottom() {
                cao += super::ve_cay_mau(ui, md, egui::pos2(x + 28.0, y + cao - 4.0), rong - 28.0, CHU) + 10.0;
            }
        }
        if i + 1 < n {
            p.vline(tam.x, egui::Rangef::new(tam.y + khung(13.0), y + cao + 5.0), Stroke::new(1.0, NOI_BUOC));
        }
        y += cao;
    }
    if co_phan_phu(md) {
        let k = ve_phim_va_the(ui, md, x, rong, y);
        kq = kq.or(k);
    }
    kq
}

/// Dưới các bước: kẻ ngang, mỗi phím tắt một dòng (phím trong ô viền mảnh + việc), kẻ ngang, rồi ô lời mời của chức năng
/// (icon, tiêu đề đậm, mô tả nhỏ, nút xám ở mép phải). `y` là mép trên phần này.
fn ve_phim_va_the(ui: &mut egui::Ui, md: &ManDau, x: f32, rong: f32, mut y: f32) -> Option<BamManDau> {
    let p = ui.painter().clone();
    y += 4.0;
    p.hline(egui::Rangef::new(x, x + rong), y, Stroke::new(1.0, KE));
    y += 10.0;
    for (phim, viec) in md.phim {
        let ten_phim: Vec<&str> = phim.iter().map(|k| if *k == "Ctrl" && cfg!(target_os = "macos") { "Cmd" } else { *k }).collect();
        let mut xk = x;
        for k in ten_phim {
            let g = p.layout_no_wrap(k.to_string(), rh::chu(11.0), CHU);
            let o = Rect::from_min_size(egui::pos2(xk, y), egui::vec2(g.size().x + 12.0, khung(19.0)));
            p.rect(o, 3.0, NEN_NUT, Stroke::new(1.0, VIEN_O), egui::StrokeKind::Inside);
            p.galley(egui::pos2(o.left() + 6.0, o.center().y - g.size().y / 2.0), g, CHU);
            xk = o.right() + 4.0;
        }
        let g_viec = p.layout_no_wrap((*viec).into(), rh::chu(12.0), CHU);
        chu_nhan(ui, ("md_cd_phim", *viec), egui::pos2(xk + 2.0, y + khung(19.0) / 2.0 - g_viec.size().y / 2.0), g_viec, viec);
        y += khung(22.0);
    }
    y += 3.0;
    p.hline(egui::Rangef::new(x, x + rong), y, Stroke::new(1.0, KE));
    y += 14.0;
    // Ô lời mời: chỉ dạng lệnh mới có (bước kế tiếp thì Cổ điển không vẽ)
    let TheDuoi::Lenh { icon, tieu_de, mo_ta, nut } = md.the_duoi else {
        return None;
    };
    let f_nut = rh::chu(13.0);
    let w_nut = p.layout_no_wrap(nut.into(), f_nut.clone(), CHU).size().x + 24.0;
    let x_chu = x + 34.0;
    let rong_chu = (x + rong - w_nut - 8.0 - x_chu).max(60.0);
    let g_tieu = doan(ui, tieu_de, rh::dam(13.0), CHU, rong_chu, co(17.0), 3);
    let g_mo_ta = doan(ui, mo_ta, rh::chu(11.5), CHU_PHU, rong_chu, co(17.0), 4);
    let (h_tieu, h_mo_ta) = (g_tieu.size().y, g_mo_ta.size().y);
    let cao = (h_tieu + h_mo_ta).max(khung(30.0));
    let tam_y = y + cao / 2.0;
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 12.0, tam_y), egui::vec2(17.0, 17.0)), icon, Some(Color32::from_rgb(0x15, 0x80, 0x3d)), 1.5);
    chu_nhan(ui, "md_cd_the_tieu", egui::pos2(x_chu, y), g_tieu, tieu_de);
    p.galley(egui::pos2(x_chu, y + h_tieu), g_mo_ta, CHU_PHU);
    let o_nut = Rect::from_min_size(egui::pos2(x + rong - w_nut, tam_y - khung(28.0) / 2.0), egui::vec2(w_nut, khung(28.0)));
    let ph = ui.interact(o_nut, ui.scope_id().with("md_cd_the_nut"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nut));
    p.rect(o_nut, 3.0, if ph.hovered() { NEN_NUT_RE } else { NEN_NUT_RE.gamma_multiply(0.85) }, Stroke::new(1.0, VIEN_O), egui::StrokeKind::Inside);
    let g = p.layout_no_wrap(nut.into(), f_nut, CHU);
    p.galley(o_nut.center() - g.size() / 2.0, g, CHU);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked().then(|| BamManDau::Lenh(nut))
}
