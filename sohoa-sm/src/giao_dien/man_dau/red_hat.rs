//! Trang chính kiểu Red Hat Console: tấm trái (icon, tên, mô tả, vùng kéo thả, "Gần đây"), cột phải 380 (Hướng dẫn, bước
//! kế tiếp). Dữ liệu và việc bấm dùng chung với bản Cổ điển (`ManDau`, `BamManDau`).

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use super::{menu_nguon_khac, chu_nhan, doan, BamManDau, CotPhu, KhoiPhu, ManDau, NutVao, PhanRieng, TheDuoi, CAM_LOI, THOI_GIAN_BAO_LOI, id_loi_dan, ve_lop_phu};
use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::gan_day::ChucNang;
use crate::giao_dien::chu_de::{co, khung};
use crate::giao_dien::{icon_svg, lich_su_mo, rh};

/// Bề rộng cột phải (Hướng dẫn, bước kế tiếp).
const RONG_COT_PHAI: f32 = 380.0;
/// Cửa sổ hẹp hơn mức này thì ẩn cột phải.
const RONG_CO_COT: f32 = 1000.0;
const CAO_THA: f32 = 148.0;

/// (bề ngang tấm trái, có cột phải không): cửa sổ rộng từ 1000 thì có cột phải 380 cách tấm trái 8; lề 8 hai bên.
pub(crate) fn bo_cuc(rong_vung: f32) -> (f32, bool) {
    let co_cot = rong_vung >= RONG_CO_COT;
    let rong = rong_vung - 2.0 * rh::KHE_TAM - if co_cot { RONG_COT_PHAI + rh::KHE_TAM } else { 0.0 };
    (rong.max(0.0), co_cot)
}

/// (tên, icon bộ nét tròn, màu, đang phát triển) của một chức năng — cho tấm "Bước kế tiếp".
fn thong_tin_cn(cn: ChonChucNang) -> (&'static str, &'static str, rh::Mau, bool) {
    match cn {
        ChonChucNang::Dem => ("Đếm trang A4", "rh_dem", rh::M_DEM, false),
        ChonChucNang::Tach => ("Tách văn bản", "rh_tach", rh::M_TACH, false),
        ChonChucNang::MucLuc => ("Sinh mục lục", "rh_muc_luc", rh::M_MUC_LUC, false),
        ChonChucNang::BocTach => ("Bóc tách dữ liệu", "rh_boc", rh::M_BOC, false),
        ChonChucNang::XoaGhim => ("Xóa ghim", "rh_ghim", rh::M_GHIM, false),
        ChonChucNang::ScanCanon => ("Scan Canon", "rh_scan", rh::M_SCAN, false),
        ChonChucNang::Ky => ("Ký số", "rh_ky", rh::M_KY, false),
        ChonChucNang::ChuanTen => ("Đổi tên (Bàn giao)", "rh_ten", rh::M_DANG_PHAT_TRIEN, true),
        ChonChucNang::Aip => ("Đóng gói SIP", "rh_goi", rh::M_GOI, false),
    }
}

pub(super) fn ve_noi_dung(ui: &mut egui::Ui, md: &ManDau, mut rieng: Option<&mut (dyn PhanRieng + '_)>, khoi: Option<KhoiPhu>, cot: Option<&CotPhu>) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let (rong_trai, co_cot) = bo_cuc(vung.width());
    let tam_trai = Rect::from_min_size(egui::pos2(vung.left() + rh::KHE_TAM, vung.top() + rh::KHE_TAM), egui::vec2(rong_trai, (vung.height() - rh::KHE_TAM).max(0.0)));
    rh::tam(ui.painter(), tam_trai);
    // Phần trong của tấm trái: đệm 24 / 36 / 18, các khối cách nhau 16
    let (x0, rong) = (tam_trai.left() + 36.0, (tam_trai.width() - 72.0).max(120.0));
    let day = tam_trai.bottom() - 18.0;
    let mut kq = None;
    let mut y = ve_dau(ui, md, egui::pos2(x0, tam_trai.top() + 24.0), rong, rieng.as_deref().and_then(|r| r.nhan_phu())) + 16.0;
    // Tấm Hướng dẫn cần biết khối đầu cột phải của chức năng (nút Quét của Scan Canon)
    let cao_dau_cot = rieng.as_deref().map_or(0.0, |r| r.cao_dau_cot_phai());
    if md.dang_phat_trien {
        y = ve_the_dang_phat_trien(ui, md, Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, 0.0)));
    } else if let Some(r) = rieng.as_deref_mut() {
        let cao = r.cao_dau_vao();
        if cao > 0.0 {
            let vung_vao = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, cao));
            kq = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_vao), |ui| r.ve_dau_vao(ui, vung_vao)).inner;
            y = vung_vao.bottom() + 16.0;
        }
        if cao_dau_cot > 0.0 && !co_cot {
            let vung_dau = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(RONG_COT_PHAI - 48.0, cao_dau_cot));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
            kq = kq.or(k);
            y = vung_dau.bottom() + 16.0;
        }
        if r.cao_khoi() > 0.0 {
            let vung_khoi = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, r.cao_khoi()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(vung_khoi), |ui| r.ve_khoi(ui, vung_khoi));
            y = vung_khoi.bottom() + 16.0;
        }
    } else {
        kq = ve_vung_tha(ui, md, Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, khung(CAO_THA))));
        y += khung(CAO_THA) + 16.0;
    }
    if let Some(k) = khoi {
        let r = Rect::from_min_size(egui::pos2(x0, y), egui::vec2(rong, k.cao));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| (k.ve)(ui, r));
        y += k.cao + 16.0;
    }
    // "Gần đây" (và danh sách phụ bên phải nó, cách 24 + vạch dọc)
    if let Some(cn) = md.cn.filter(|_| !md.dang_phat_trien) {
        let day_ds = day.max(y + khung(120.0));
        let rong_gd = if cot.is_some() { (rong - 24.0) / 2.0 } else { rong };
        let vung_gd = Rect::from_min_max(egui::pos2(x0, y), egui::pos2(x0 + rong_gd, day_ds));
        let tieu = rieng.as_deref().map(|r| r.tieu_de_gan_day());
        ui.scope_builder(egui::UiBuilder::new().max_rect(vung_gd), |ui| lich_su_mo::ve(ui, cn, md.ten, tieu, md.rh));
        if let Some(c) = cot {
            let x_cot = x0 + rong_gd + 24.0;
            ui.painter().vline(x_cot - 0.5, egui::Rangef::new(y, day_ds), Stroke::new(1.0, rh::VIEN_NHAT));
            let vung_cot = Rect::from_min_max(egui::pos2(x_cot + 24.0, y), egui::pos2(x0 + rong, day_ds));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_cot), |ui| ve_cot_phu(ui, c)).inner;
            kq = kq.or(k);
        }
    }
    if co_cot {
        let x_phai = tam_trai.right() + rh::KHE_TAM;
        let k = ve_cot_phai(ui, md, Rect::from_min_max(egui::pos2(x_phai, tam_trai.top()), egui::pos2(x_phai + RONG_COT_PHAI, tam_trai.bottom())), rieng, cao_dau_cot);
        kq = kq.or(k);
    }
    ve_lop_phu(ui, md, tam_trai.shrink(12.0));
    kq
}

/// Đầu tấm trái tại `goc`: ô icon 60 bo 16 (nền / nét màu của chức năng), tên cỡ 30, mô tả (≤ 3 dòng), hàng nhãn tóm
/// tắt. Trả về y đáy.
fn ve_dau(ui: &mut egui::Ui, md: &ManDau, goc: egui::Pos2, rong: f32, nhan_phu: Option<&str>) -> f32 {
    let p = ui.painter().clone();
    let o = Rect::from_min_size(goc, egui::vec2(60.0, 60.0));
    p.rect_filled(o, 16.0, md.rh.n);
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(30.0, 30.0)), md.rh_icon, Some(md.rh.m), 1.7);
    let x = o.right() + 18.0;
    let rong_chu = (rong - 78.0).max(100.0);
    // Tên vẽ bằng painter: không thêm nhãn trùng với menu
    let ten = p.layout_no_wrap(md.ten.into(), rh::dam(30.0), rh::CHU);
    let (w_ten, h_ten) = (ten.size().x, ten.size().y);
    p.galley(egui::pos2(x, goc.y), ten, rh::CHU);
    let mut x_nhan = x + w_ten + 12.0;
    let mut nhan = |chu: &str, mau: Color32, nen: Color32| {
        let g = p.layout_no_wrap(chu.into(), rh::dam(10.5), mau);
        let cao_nhan = khung(20.0);
        let r = Rect::from_min_size(egui::pos2(x_nhan, goc.y + h_ten / 2.0 - cao_nhan / 2.0), egui::vec2(g.size().x + 18.0, cao_nhan));
        p.rect_filled(r, cao_nhan / 2.0, nen);
        chu_nhan(ui, ("md_nhan_ten", chu), egui::pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, chu);
        x_nhan = r.right() + 8.0;
    };
    if let Some(chu) = nhan_phu {
        nhan(chu, rh::XANH_DAM, rh::XANH_NHAT);
    }
    let mo_ta = doan(ui, md.mo_ta, rh::chu(14.5), rh::CHU_VUA, rong_chu.min(760.0), co(22.5), 3);
    let mut y = goc.y + h_ten + 6.0;
    let h_mo_ta = mo_ta.size().y;
    chu_nhan(ui, "md_mo_ta", egui::pos2(x, y), mo_ta, md.mo_ta);
    y += h_mo_ta + 12.0;
    // Nhãn tóm tắt: viên cao 26, đệm 12, cách nhau 8, tự xuống hàng
    let mut xn = x;
    for t in md.the {
        let w = p.layout_no_wrap((*t).into(), rh::chu(12.5), rh::CHU_VUA).size().x + 24.0;
        if xn + w > x + rong_chu && xn > x {
            xn = x;
            y += khung(26.0) + 8.0;
        }
        rh::nhan_vien(&p, egui::pos2(xn, y), t, rh::chu(12.5), rh::CHU_VUA, rh::XAM, khung(26.0), 12.0);
        xn += w + 8.0;
    }
    (y + khung(26.0)).max(o.bottom())
}

/// Icon và kiểu của một nút mở trong vùng kéo thả.
fn nut_cua(v: NutVao) -> (&'static str, Option<&'static str>, Option<BamManDau>) {
    match v {
        NutVao::ThuMuc(t) => (t, Some("rh_thu_muc"), Some(BamManDau::MoThuMuc)),
        NutVao::FilePdf => ("Mở file PDF", Some("rh_file"), Some(BamManDau::MoFile)),
        NutVao::FileBienMuc => ("Mở file biên mục", Some("rh_file"), Some(BamManDau::MoFile)),
        NutVao::NguonKhac => ("Nguồn khác…", None, None),
        NutVao::Lenh(t) => (t, Some("rh_quet"), Some(BamManDau::Lenh(t))),
    }
}

/// Vùng kéo thả `r`: viền đứt 2 px bo 16 nền #fafafa (rê chuột / đang kéo file vào: viền màu của chức năng, nền nhạt),
/// tiêu đề, dòng nhỏ (hoặc câu báo dán sai, chữ cam, 4 giây), hàng nút mở — nút đầu nền xanh, nút sau viền xanh.
fn ve_vung_tha(ui: &mut egui::Ui, md: &ManDau, r: Rect) -> Option<BamManDau> {
    let p = ui.painter().clone();
    let dang_keo = md.nhan.co_nhan() && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let re = dang_keo || ui.rect_contains_pointer(r);
    let (nen, vien) = if re { (rh::tron(md.rh.n, Color32::WHITE, 0.45), md.rh.m) } else { (rh::XAM_NEN, rh::VIEN_DUT) };
    p.rect_filled(r, 16.0, nen);
    rh::vien_dut(&p, r.shrink(1.0), 15.0, Stroke::new(2.0, vien), 7.0, 5.0);
    let tieu = p.layout_no_wrap(md.tha.into(), rh::dam(18.0), rh::CHU);
    // Dòng nhỏ: ghi chú của chức năng, hoặc câu báo dán sai
    let loi = ui.ctx().data(|d| d.get_temp::<(String, f64)>(id_loi_dan()));
    let bay_gio = ui.input(|i| i.time);
    let (chu_nho, mau_nho) = match loi {
        Some((chu, luc)) if bay_gio - luc < THOI_GIAN_BAO_LOI => {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(THOI_GIAN_BAO_LOI - (bay_gio - luc) + 0.05));
            (format!("Không phải {} có trên máy: {chu}", md.nhan.ten_loai()), CAM_LOI)
        }
        _ => (md.ghi.to_string(), rh::CHU_PHU),
    };
    let nho = rh::cat(&p, &chu_nho, rh::chu(13.0), mau_nho, r.width() - 40.0, false);
    let f_nut = rh::dam(14.5);
    let nut: Vec<_> = md.vao.iter().map(|v| nut_cua(*v)).collect();
    let rong_nut: Vec<f32> = nut.iter().map(|(t, ic, _)| rh::rong_nut(&p, t, &f_nut, ic.map(|_| 17.0), 24.0)).collect();
    let tong_nut = rong_nut.iter().sum::<f32>() + 10.0 * (nut.len().saturating_sub(1)) as f32;
    let cao_nut = khung(40.0);
    let cao = tieu.size().y + 6.0 + nho.size().y + 14.0 + cao_nut;
    let mut y = r.center().y - cao / 2.0;
    let h_tieu = tieu.size().y;
    chu_nhan(ui, "md_tha", egui::pos2(r.center().x - tieu.size().x / 2.0, y), tieu, md.tha);
    y += h_tieu + 6.0;
    let h_nho = nho.size().y;
    chu_nhan(ui, "md_ghi", egui::pos2(r.center().x - nho.size().x / 2.0, y), nho, &chu_nho);
    y += h_nho + 14.0;
    let mut kq = None;
    let mut x = r.center().x - tong_nut / 2.0;
    for (i, ((ten, icon, bam), w)) in nut.iter().zip(&rong_nut).enumerate() {
        let o = Rect::from_min_size(egui::pos2(x, y), egui::vec2(*w, cao_nut));
        x += w + 10.0;
        let kieu = if i == 0 { rh::KieuNut::Chinh } else { rh::KieuNut::VienXanh };
        let ph = rh::nut(ui, o, ui.scope_id().with(("md_nut", i)), ten, icon.map(|k| (k, 17.0)), f_nut.clone(), kieu, true);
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

/// Thẻ vàng của chức năng đang phát triển (thay vùng kéo thả), bắt đầu tại `r.min`, rộng `r.width()`. Trả về y đáy.
fn ve_the_dang_phat_trien(ui: &mut egui::Ui, md: &ManDau, r: Rect) -> f32 {
    let p = ui.painter().clone();
    let nhan = p.layout_no_wrap("Đang phát triển".into(), rh::chu(12.0), rh::VANG_CHU);
    let rong_nhan = nhan.size().x + 24.0;
    let x_chu = r.left() + 26.0 + rong_nhan + 16.0;
    let rong_chu = (r.right() - 26.0 - x_chu).max(80.0);
    let tieu = p.layout_no_wrap("Chức năng này chưa dùng được".into(), rh::dam(18.0), rh::CHU);
    let chu = format!("Sao Mai đang hoàn thiện {}. Phần mô tả và các bước bên phải cho biết nó sẽ làm gì. Trong lúc chờ, bạn có thể dùng các chức năng khác ở Trang chủ.", md.ten);
    let than = doan(ui, &chu, rh::chu(14.0), rh::CHU_VUA, rong_chu, co(21.0), 4);
    let cao = 22.0 + tieu.size().y + 4.0 + than.size().y + 22.0;
    let the = Rect::from_min_size(r.min, egui::vec2(r.width(), cao));
    p.rect_filled(the, 16.0, rh::CAM_NEN);
    rh::vien_dut(&p, the.shrink(0.5), 15.5, Stroke::new(1.0, Color32::from_rgb(0xd2, 0xa9, 0x4a)), 4.0, 3.0);
    let cao_nhan = khung(22.0);
    let o_nhan = Rect::from_min_size(egui::pos2(the.left() + 26.0, the.center().y - cao_nhan / 2.0), egui::vec2(rong_nhan, cao_nhan));
    p.rect(o_nhan, cao_nhan / 2.0, Color32::WHITE, Stroke::new(1.0, rh::VANG_VIEN), StrokeKind::Inside);
    p.galley(egui::pos2(o_nhan.left() + 12.0, o_nhan.center().y - nhan.size().y / 2.0), nhan, rh::VANG_CHU);
    let h_tieu = tieu.size().y;
    chu_nhan(ui, "md_dpt_tieu", egui::pos2(x_chu, the.top() + 22.0), tieu, "Chức năng này chưa dùng được");
    chu_nhan(ui, "md_dpt_than", egui::pos2(x_chu, the.top() + 22.0 + h_tieu + 4.0), than, &chu);
    the.bottom()
}

/// Tiêu đề khối (cỡ 16) + số mục trong viên xám; trả về mép phải của viên.
pub(crate) fn tieu_de_khoi(ui: &egui::Ui, goc: egui::Pos2, tieu: &str, so: Option<usize>) -> f32 {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(tieu.into(), rh::dam(16.0), rh::CHU);
    let r = chu_nhan(ui, ("md_tieu_de", tieu), egui::pos2(goc.x, goc.y + khung(12.0) - g.size().y / 2.0), g, tieu);
    match so {
        Some(n) => rh::nhan_vien(&p, egui::pos2(r.right() + 8.0, goc.y + khung(12.0) - khung(19.0) / 2.0), &n.to_string(), rh::chu(12.0), rh::CHU_PHU, rh::XAM, khung(19.0), 9.0).right(),
        None => r.right(),
    }
}

/// Danh sách phụ trong vùng còn trống của `ui`: tiêu đề + số dòng + nút viên nhỏ bên phải; mỗi dòng: chấm trạng thái,
/// tên, các dòng nhỏ, nhãn trạng thái bên phải; dòng cách nhau bằng vạch mờ. Thiếu chỗ thì cuộn.
fn ve_cot_phu(ui: &mut egui::Ui, c: &CotPhu) -> Option<BamManDau> {
    let vung = ui.max_rect();
    let mut kq = None;
    tieu_de_khoi(ui, vung.min, c.tieu_de, Some(c.dong.len()));
    if let Some(nut) = c.nut {
        let f = rh::chu(12.5);
        let w = rh::rong_nut(ui.painter(), nut, &f, None, 12.0);
        let o = Rect::from_min_size(egui::pos2(vung.right() - w, vung.top() - 2.0), egui::vec2(w, khung(28.0)));
        if rh::nut(ui, o, ui.scope_id().with("md_cot_nut"), nut, None, f, rh::KieuNut::Vien, true).clicked() {
            kq = Some(BamManDau::Lenh(nut));
        }
    }
    let than = Rect::from_min_max(egui::pos2(vung.left(), vung.top() + khung(34.0)), vung.max);
    if c.dong.is_empty() {
        let g = doan(ui, &c.trong, rh::chu(13.0), rh::CHU_PHU, than.width(), co(19.0), 4);
        chu_nhan(ui, "md_cot_trong", egui::pos2(than.left(), than.top() + 8.0), g, &c.trong);
        return kq;
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(than), |ui| {
        egui::ScrollArea::vertical().id_salt("md_cot_phu").auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, d) in c.dong.iter().enumerate() {
                let (k_ten, k_dong) = (khung(20.0), khung(19.0));
                let cao = 10.0 + k_ten + d.phu.len() as f32 * k_dong + 10.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
                let p = ui.painter().clone();
                if i > 0 {
                    p.hline(r.x_range(), r.top(), Stroke::new(1.0, Color32::from_rgb(0xed, 0xed, 0xed)));
                }
                let tam = egui::pos2(r.left() + 9.0, r.top() + 10.0 + k_ten / 2.0);
                if d.tot {
                    p.circle_filled(tam, 9.0, Color32::from_rgb(0xe3, 0xf3, 0xe1));
                    p.circle_filled(tam, 5.0, rh::XANH_LA);
                } else {
                    p.circle(tam, 4.0, Color32::WHITE, Stroke::new(2.0, rh::CHU_MO));
                }
                let (mau_tt, nen_tt) = if d.tot { (rh::XANH_LA, rh::XANH_LA_NEN) } else { (rh::CHU_PHU, rh::NEN) };
                let w_tt = if d.trang_thai.is_empty() { 0.0 } else { p.layout_no_wrap(d.trang_thai.clone(), rh::chu(11.5), mau_tt).size().x + 18.0 };
                if w_tt > 0.0 {
                    rh::nhan_vien(&p, egui::pos2(r.right() - w_tt - 4.0, r.top() + 10.0), &d.trang_thai, rh::chu(11.5), mau_tt, nen_tt, k_ten, 9.0);
                }
                let x = r.left() + 30.0;
                let rong_chu = (r.right() - w_tt - 12.0 - x).max(40.0);
                let ten = rh::cat(&p, &d.ten, rh::dam(14.0), rh::CHU, rong_chu, false);
                chu_nhan(ui, ("md_cot_dong", i), egui::pos2(x, r.top() + 10.0), ten, &d.ten);
                for (k, dong) in d.phu.iter().enumerate() {
                    let g = rh::cat(&p, dong, rh::chu(12.5), rh::CHU_PHU, (r.right() - x).max(40.0), false);
                    p.galley(egui::pos2(x, r.top() + 10.0 + k_ten + k as f32 * k_dong), g, rh::CHU_PHU);
                }
            }
        });
    });
    kq
}

/// Cột phải `vung`: tấm "Hướng dẫn" (3 bước đánh số, phím tắt) chiếm hết phần trên, tấm bước kế tiếp ở dưới.
fn ve_cot_phai(ui: &mut egui::Ui, md: &ManDau, vung: Rect, rieng: Option<&mut (dyn PhanRieng + '_)>, cao_dau_cot: f32) -> Option<BamManDau> {
    let p = ui.painter().clone();
    let mut kq = None;
    // Tấm dưới: đệm 20 / 24, cao theo chữ
    let (x, rong) = (vung.left() + 24.0, vung.width() - 48.0);
    let (icon_duoi, mau_duoi, tieu_duoi, mo_ta_duoi, nut_duoi) = match md.the_duoi {
        TheDuoi::KeTiep(cn) => {
            let (ten, icon, mau, dpt) = thong_tin_cn(cn);
            let (dau, mo_ta) = match (md.dang_phat_trien, dpt) {
                (true, true) => ("Cùng đang phát triển", "Xem chức năng này sẽ làm gì."),
                (false, true) => ("Bước kế tiếp", "Đang phát triển — xem chức năng này sẽ làm gì."),
                _ => ("Bước kế tiếp", "Làm xong ở đây thì chuyển sang bước này."),
            };
            (icon, mau, format!("{dau}: {ten}"), mo_ta, "Mở")
        }
        TheDuoi::Lenh { icon, tieu_de, mo_ta, nut } => (icon, rh::Mau { m: rh::XANH_LA, n: rh::XANH_LA_NEN }, tieu_de.to_string(), mo_ta, nut),
    };
    let f_nut = rh::chu(13.0);
    let w_nut = rh::rong_nut(&p, nut_duoi, &f_nut, None, 16.0);
    let rong_chu = (rong - 38.0 - 12.0 - 12.0 - w_nut).max(60.0);
    let g_tieu = doan(ui, &tieu_duoi, rh::dam(14.0), rh::CHU, rong_chu, co(19.0), 2);
    let g_mo_ta = doan(ui, mo_ta_duoi, rh::chu(12.5), rh::CHU_PHU, rong_chu, co(18.0), 3);
    let cao_chu = g_tieu.size().y + g_mo_ta.size().y;
    let tam_duoi = Rect::from_min_max(egui::pos2(vung.left(), vung.bottom() - (40.0 + cao_chu.max(38.0))), vung.max);
    rh::tam(&p, tam_duoi);
    let o_icon = Rect::from_min_size(egui::pos2(x, tam_duoi.center().y - 19.0), egui::vec2(38.0, 38.0));
    p.rect_filled(o_icon, 10.0, mau_duoi.n);
    icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), egui::vec2(20.0, 20.0)), icon_duoi, Some(mau_duoi.m), 1.8);
    let y_chu = tam_duoi.center().y - cao_chu / 2.0;
    let h_tieu = g_tieu.size().y;
    chu_nhan(ui, "md_duoi_tieu", egui::pos2(o_icon.right() + 12.0, y_chu), g_tieu, &tieu_duoi);
    p.galley(egui::pos2(o_icon.right() + 12.0, y_chu + h_tieu), g_mo_ta, rh::CHU_PHU);
    let o_nut = Rect::from_min_size(egui::pos2(tam_duoi.right() - 24.0 - w_nut, tam_duoi.center().y - khung(32.0) / 2.0), egui::vec2(w_nut, khung(32.0)));
    if rh::nut(ui, o_nut, ui.scope_id().with("md_duoi_nut"), nut_duoi, None, f_nut, rh::KieuNut::VienXanh, true).clicked() {
        match md.the_duoi {
            TheDuoi::KeTiep(cn) => chan_trang::dat_viec(ui.ctx(), ViecChung::MoChucNang(cn)),
            TheDuoi::Lenh { nut, .. } => kq = Some(BamManDau::Lenh(nut)),
        }
    }

    // Tấm Hướng dẫn
    let tam_hd = Rect::from_min_max(vung.min, egui::pos2(vung.right(), tam_duoi.top() - rh::KHE_TAM));
    rh::tam(&p, tam_hd);
    let mut y = tam_hd.top() + 20.0;
    let tieu = if md.dang_phat_trien { "Sẽ làm gì" } else { "Hướng dẫn" };
    tieu_de_khoi(ui, egui::pos2(x, y), tieu, None);
    let f_lk = rh::chu(12.5);
    let w_lk = p.layout_no_wrap("Xem đầy đủ (F1)".into(), f_lk.clone(), rh::XANH).size();
    // Nhãn trợ năng của link là "Hướng dẫn" (chữ hiện: "Xem đầy đủ (F1)")
    let goc_lk = egui::pos2(x + rong - w_lk.x, y + khung(12.0) - w_lk.y / 2.0);
    let ph = rh::link(ui, goc_lk, ui.scope_id().with("md_huong_dan"), "Xem đầy đủ (F1)", f_lk);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Hướng dẫn"));
    if ph.clicked() {
        chan_trang::dat_viec(ui.ctx(), ViecChung::HuongDan);
    }
    y += khung(24.0) + 12.0;
    if let Some(r) = rieng {
        if cao_dau_cot > 0.0 {
            let vung_dau = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong, cao_dau_cot));
            let k = ui.scope_builder(egui::UiBuilder::new().max_rect(vung_dau), |ui| r.ve_dau_cot_phai(ui, vung_dau)).inner;
            kq = kq.or(k);
            y = vung_dau.bottom() + 16.0;
        }
    }
    // Ký số: số bước nền đen như bản đã duyệt; chức năng khác: màu riêng
    let mau_so = if md.cn == Some(ChucNang::KySo) { rh::CHU } else { md.rh.m };
    for (i, b) in md.buoc.iter().enumerate() {
        y += 7.0;
        let tam_so = egui::pos2(x + 13.0, y + 13.0);
        p.circle_filled(tam_so, 13.0, mau_so);
        let so = p.layout_no_wrap((i + 1).to_string(), rh::dam(13.0), Color32::WHITE);
        p.galley(tam_so - so.size() / 2.0, so, Color32::WHITE);
        let x_chu = x + 26.0 + 12.0;
        let ten = p.layout_no_wrap(b.ten.into(), rh::dam(14.5), rh::CHU);
        let h_ten = ten.size().y;
        chu_nhan(ui, ("md_buoc", i), egui::pos2(x_chu, y), ten, b.ten);
        let goi_y = doan(ui, b.goi_y, rh::chu(13.0), rh::CHU_PHU, rong - 38.0, co(19.0), 3);
        let h_goi_y = goi_y.size().y;
        p.galley(egui::pos2(x_chu, y + h_ten + 1.0), goi_y, rh::CHU_PHU);
        y += (h_ten + 1.0 + h_goi_y).max(26.0) + 7.0 + 2.0;
        // Cây thư mục mẫu dưới bước 1 — chỉ khi tấm còn chỗ cho 2 bước sau và phím tắt
        if i == 0 && md.cn.is_some() {
            let cao = super::cao_cay_mau(ui, md, rong - 38.0);
            // Chỗ cần cho các bước còn lại (đo đúng chữ) + một hàng phím tắt
            let con_lai: f32 = md.buoc[1..].iter().map(|b| {
                let h_ten = p.layout_no_wrap(b.ten.into(), rh::dam(14.5), rh::CHU).size().y;
                let h_goi_y = doan(ui, b.goi_y, rh::chu(13.0), rh::CHU_PHU, rong - 38.0, co(19.0), 3).size().y;
                7.0 + (h_ten + 1.0 + h_goi_y).max(26.0) + 9.0
            }).sum::<f32>() + 8.0 + 12.0 + khung(26.0);
            if cao > 0.0 && y + cao + 12.0 + con_lai <= tam_hd.bottom() {
                y += super::ve_cay_mau(ui, md, egui::pos2(x + 38.0, y + 2.0), rong - 38.0, md.rh.m) + 12.0;
            }
        }
    }
    // Phím tắt: kẻ ngang phía trên, mỗi mục [phím] việc, tự xuống hàng
    y += 8.0;
    p.hline(egui::Rangef::new(x, x + rong), y, Stroke::new(1.0, rh::VIEN_NHAT));
    y += 12.0;
    let mut xp = x;
    for (phim, viec) in md.phim {
        let ten_phim: Vec<&str> = phim.iter().map(|k| if *k == "Ctrl" && cfg!(target_os = "macos") { "Cmd" } else { *k }).collect();
        let g_phim: Vec<_> = ten_phim.iter().map(|k| p.layout_no_wrap((*k).to_string(), rh::chu(11.5), rh::CHU)).collect();
        let g_viec = p.layout_no_wrap((*viec).into(), rh::chu(12.5), rh::CHU_VUA);
        let w = g_phim.iter().map(|g| g.size().x + 12.0 + 4.0).sum::<f32>() + g_viec.size().x;
        if xp + w > x + rong && xp > x {
            xp = x;
            y += khung(26.0);
        }
        let mut xk = xp;
        for g in g_phim {
            let o = Rect::from_min_size(egui::pos2(xk, y), egui::vec2(g.size().x + 12.0, khung(20.0)));
            p.rect(o, 5.0, rh::XAM, Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
            p.hline(egui::Rangef::new(o.left() + 4.0, o.right() - 4.0), o.bottom() - 1.0, Stroke::new(1.0, rh::VIEN));
            p.galley(egui::pos2(o.left() + 6.0, o.center().y - g.size().y / 2.0), g, rh::CHU);
            xk = o.right() + 4.0;
        }
        chu_nhan(ui, ("md_phim", *viec), egui::pos2(xk, y + khung(10.0) - g_viec.size().y / 2.0), g_viec, viec);
        xp += w + 14.0;
    }
    kq
}
