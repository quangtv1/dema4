//! Lưới trang tab Hồ sơ: vẽ ô, chọn bằng chuột kiểu Explorer, menu chuột phải.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::loi::nhan::Nhan;
use crate::chung::cau_hinh::CauHinh;
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::dinh_dang::so_nguyen;

use super::{anh_nho, co_vua_khung, cot_trai, CAM, CAO_CHU, DEM_O, KHE_X, KHE_Y, LE, ManTach, NEN_ANH_CHO, NEN_CHON, NEN_HOVER, NEN_TRANG_NHAN, VANG, VIEN_CHON, Viec, XANH_NUT};
use super::anh_nho::{bac_cho, KhoaAnh, YeuCau};
use super::bang_trang::{ten_nhan, BangTrang, Loc};
use super::chon::{BoChon, BoCucLuoi, PhimPhu};
use super::thanh_cong_cu::ve_net_dut;

impl ManTach {
    pub(super) fn luoi(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        let Some(b) = &self.bang else {
            // Chưa phân tích: giới thiệu chức năng; link Chọn / Phân tích làm đúng việc của nút
            if self.chay.is_none() {
                // Đã chọn thư mục: bỏ màn giới thiệu, nhắc bước tiếp (danh sách PDF hiện ở cột trái)
                if !self.xem_truoc.thu_muc.is_empty() {
                    self.goi_y_phan_tich(ui, cfg);
                    return;
                }
                match crate::app::gioi_thieu::ve(ui, &crate::app::gioi_thieu::TACH) {
                    Some(crate::app::gioi_thieu::Bam::Chon) if self.chon_tm.is_none() => self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ui.ctx())),
                    Some(crate::app::gioi_thieu::Bam::PhanTich) => self.bam_phan_tich(&cfg.cau_hinh_phan_tich()),
                    _ => {}
                }
            }
            return;
        };
        let co = co_vua_khung(cfg.co_anh_hs, ui.available_width());
        let (cao_anh, cao_o) = (co * 1.414, co * 1.414 + CAO_CHU);
        let n = self.thu_tu.len();
        // Ctrl + cuộn (Mac: chụm 2 ngón) đổi cỡ ảnh khi con trỏ trên lưới
        let vung = ui.available_rect_before_wrap();
        if cot_trai::vua_cham(ui, vung) {
            self.luoi_cham = Some(Instant::now());
        }
        let cuon_giua = std::mem::take(&mut self.cuon_giua);
        if ui.rect_contains_pointer(vung) {
            let zoom = ui.input(|i| i.zoom_delta());
            if zoom > 1.05 {
                viec.push(Viec::CoAnh(1));
            } else if zoom < 0.95 {
                viec.push(Viec::CoAnh(-1));
            }
        }
        let thu_tu = &self.thu_tu;
        let chon = &mut self.chon;
        let mut anh_nho = self.anh.as_mut();
        // Lưới hiện nhiều ô cùng lúc: tối đa bậc 240 px (ảnh lớn có LRU nhỏ, không đủ cho cả màn)
        let bac = bac_cho(co * ui.ctx().pixels_per_point()).min(if co > 230.0 { 3 } else { 1 });
        let yeu_cau = &mut self.yeu_cau_anh;
        let ten_hien = &self.ten_hien;
        let mut keo_tu = self.keo_tu;
        let mut cuon_toi = self.cuon_toi.take();
        let mut dang_xem = Vec::new();
        let mut so_cot = 1;
        let mut so_hang_nhin = 1;
        egui::ScrollArea::vertical().id_salt("luoi_ho_so").auto_shrink(false).show_viewport(ui, |ui, vp| {
            let rong = ui.available_width();
            let mut bc = BoCucLuoi::deu(rong - 2.0 * LE, co, cao_o, DEM_O, KHE_X, KHE_Y);
            bc.le_trai += LE;
            so_cot = bc.so_cot;
            let cao_noi_dung = bc.so_hang(n) as f32 * bc.cao_hang() + LE;
            ui.set_min_size(egui::vec2(rong, cao_noi_dung));
            let goc = ui.max_rect().min + egui::vec2(0.0, LE);
            let vung_nhin = Rect::from_min_size(ui.max_rect().min + vp.min.to_vec2(), vp.size());
            so_hang_nhin = ((vp.height() / bc.cao_hang()).floor() as usize).max(1);
            let phan_hoi = ui.interact(vung_nhin, ui.scope_id().with("luoi"), Sense::click_and_drag());
            let ChuotLuoi { hover, nhan, vi_tri, bam_dup } = chuot_luoi(ui, &phan_hoi, &bc, goc, vung_nhin, thu_tu, chon, &mut keo_tu);
            if let Some(k) = bam_dup {
                viec.push(Viec::PhongTo(k));
            }
            // Cuộn tới ô tiêu điểm
            if let Some(k) = cuon_toi.take() {
                if let Some(i) = thu_tu.iter().position(|&x| x == k) {
                    let r = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    ui.scroll_to_rect(r, if cuon_giua { Some(Align::Center) } else { None });
                }
            }
            // Chỉ vẽ hàng đang hiện
            let hang_dau = ((vp.min.y - LE) / bc.cao_hang()).floor().max(0.0) as usize;
            let hang_cuoi = ((vp.max.y / bc.cao_hang()).ceil() as usize).min(bc.so_hang(n));
            let painter = ui.painter_at(vung_nhin);
            let font = egui::TextStyle::Small.resolve(ui.style());
            for hang in hang_dau..hang_cuoi {
                for cot in 0..bc.so_cot {
                    let i = hang * bc.so_cot + cot;
                    if i >= n {
                        break;
                    }
                    let k = thu_tu[i];
                    dang_xem.push(k);
                    let t = &b.trang[k as usize];
                    let o = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    let nen_o = o.expand(4.0);
                    if chon.co(k) {
                        painter.rect(nen_o, 2.0, NEN_CHON, Stroke::new(1.0, VIEN_CHON), StrokeKind::Inside);
                    } else if hover == Some(k) {
                        painter.rect_filled(nen_o, 2.0, NEN_HOVER);
                    }
                    if chon.tieu_diem == Some(k) {
                        ve_net_dut(&painter, nen_o.shrink(1.0), Stroke::new(1.0, CHU_PHU), 2.0);
                    }
                    // Ảnh (chờ texture: khung xám); xoay 90/270 thì đổi chiều cho vừa ô
                    let hop = Rect::from_min_size(o.min, egui::vec2(co, cao_anh));
                    let nhan_t = t.nhan();
                    let nghi_t = t.nghi_trang();
                    let nghi_x = t.nghi_xoay();
                    let tex = anh_nho.as_mut().and_then(|a| {
                        let khoa = KhoaAnh { trang: k, bac };
                        if !a.co(&khoa) {
                            yeu_cau.push(YeuCau { khoa, file: t.ho_so as usize, so: t.so as usize });
                        }
                        a.lay(k, bac)
                    });
                    let anh = match &tex {
                        Some(tex) => {
                            let r = anh_nho::ve_xoay(&painter, hop, tex, t.sua.goc);
                            if nhan_t == Nhan::Trang {
                                painter.rect_filled(r, 0.0, NEN_TRANG_NHAN.gamma_multiply(0.45));
                            }
                            r
                        }
                        None => {
                            let (rw, rh) = if t.sua.goc % 180 == 90 { (co, co / 1.414) } else { (co, cao_anh) };
                            let r = Rect::from_center_size(hop.center(), egui::vec2(rw, rh));
                            painter.rect_filled(r, 0.0, if nhan_t == Nhan::Trang { NEN_TRANG_NHAN } else { NEN_ANH_CHO });
                            r
                        }
                    };
                    match nhan_t {
                        Nhan::Index => {
                            painter.rect_stroke(anh, 0.0, Stroke::new(2.0, XANH_COBALT), StrokeKind::Outside);
                        }
                        Nhan::Trang => ve_net_dut(&painter, anh, Stroke::new(1.5, XANH_COBALT), 4.0),
                        Nhan::Split => {
                            painter.rect_stroke(anh, 0.0, Stroke::new(1.5, CAM), StrokeKind::Outside);
                            painter.rect_filled(Rect::from_min_size(anh.min - egui::vec2(5.0, 0.0), egui::vec2(3.0, anh.height())), 0.0, CAM);
                        }
                        Nhan::NoiDung if nghi_t => ve_net_dut(&painter, anh, Stroke::new(1.5, VANG), 4.0),
                        Nhan::NoiDung if nghi_x.is_some() => ve_net_dut(&painter, anh, Stroke::new(1.5, CAM), 4.0),
                        Nhan::NoiDung => {
                            painter.rect_stroke(anh, 0.0, Stroke::new(1.0, VIEN_NHAT), StrokeKind::Outside);
                        }
                    }
                    if t.tu_dong.is_none() {
                        painter.text(anh.center(), egui::Align2::CENTER_CENTER, "…", font.clone(), CHU_MO);
                    }
                    // Nhãn góc trên phải: góc đang xoay / đề xuất Nghi xoay / "Trắng?"
                    let goc_tren = egui::pos2(anh.right() - 3.0, anh.top() + 3.0);
                    let nhan_goc = if nghi_t {
                        Some(("Trắng?".to_string(), VANG, Loc::NghiTrang))
                    } else if let Some(g) = nghi_x {
                        Some((format!("{g}°?"), CAM, Loc::NghiXoay))
                    } else {
                        None
                    };
                    if let Some((chu, mau, l)) = nhan_goc {
                        let r = painter.text(goc_tren, egui::Align2::RIGHT_TOP, &chu, font.clone(), Color32::WHITE);
                        painter.rect_filled(r.expand(2.0), 2.0, mau);
                        painter.text(goc_tren, egui::Align2::RIGHT_TOP, &chu, font.clone(), Color32::WHITE);
                        if nhan && vi_tri.is_some_and(|p| r.expand(2.0).contains(p)) {
                            // Nghi trắng: nhãn "Trắng?" chỉ chọn sẵn Trắng, Enter mới áp (bấm đúp để mở hộp phóng to
                            // không được duyệt nhầm trang ngay lần nhấn đầu)
                            viec.push(if self.loc == l {
                                if l == Loc::NghiTrang { Viec::ChonNghi(Nhan::Trang) } else { Viec::XoayDeXuat }
                            } else {
                                Viec::MoLoc(l, k)
                            });
                        }
                    } else if t.sua.goc != 0 {
                        let r = painter.text(goc_tren, egui::Align2::RIGHT_TOP, format!("{}°", t.sua.goc), font.clone(), CHU);
                        painter.rect_filled(r.expand(2.0), 2.0, Color32::from_white_alpha(220));
                        painter.text(goc_tren, egui::Align2::RIGHT_TOP, format!("{}°", t.sua.goc), font.clone(), CHU);
                    }
                    // 2 dòng chữ dưới ảnh
                    let y = o.top() + cao_anh + 3.0;
                    painter.text(egui::pos2(o.center().x, y), egui::Align2::CENTER_TOP, format!("{}.{}", ten_hien[t.ho_so as usize], t.so), font.clone(), CHU);
                    let dong_2 = match nhan_t {
                        Nhan::NoiDung if nghi_t => Some(("Nghi trắng".to_string(), VANG)),
                        Nhan::NoiDung | Nhan::Split if nghi_x.is_some() && t.da_chinh() => Some((format!("Đang {}° · chờ xác nhận", t.sua.goc), CAM)),
                        Nhan::NoiDung if nghi_x.is_some() => Some(("Nghi xoay".to_string(), CAM)),
                        Nhan::NoiDung => None,
                        n => Some((ten_nhan(n).to_string(), if n == Nhan::Split { CAM } else { XANH_COBALT })),
                    };
                    if let Some((chu, mau)) = dong_2 {
                        painter.text(egui::pos2(o.center().x, y + 14.0), egui::Align2::CENTER_TOP, chu, font.clone(), mau);
                    }
                }
            }
            if n == 0 {
                painter.text(vung_nhin.center(), egui::Align2::CENTER_CENTER, "Không có trang nào", egui::TextStyle::Body.resolve(ui.style()), CHU_PHU);
            }
            phan_hoi.context_menu(|ui| menu_phai(ui, b, chon, thu_tu, self.loc, viec));
        });
        self.keo_tu = keo_tu;
        self.so_cot = so_cot;
        self.so_hang_nhin = so_hang_nhin;
        // Phân tích đi lần lượt từ hồ sơ đầu danh sách tới cuối (không ưu tiên trang đang hiện nữa)
        self.dang_xem = dang_xem;
    }
}

impl BoChon {
    /// Thêm 1 trang vào vùng chọn (khôi phục vùng chọn khi hoàn tác).
    pub(super) fn dao_tieu_diem_k(&mut self, k: u32) {
        self.tieu_diem = Some(k);
        self.dao_tieu_diem();
    }
}

/// Kết quả xử lý chuột 1 khung trên lưới ô đều.
pub(crate) struct ChuotLuoi {
    pub hover: Option<u32>,
    /// Vừa nhấn chuột trái (để các nút nhỏ trên ô xử lý tiếp).
    pub nhan: bool,
    pub vi_tri: Option<Pos2>,
    pub bam_dup: Option<u32>,
}

/// Chọn kiểu Explorer trên lưới ô đều (dùng chung tab Hồ sơ và tab Văn bản): nhấn chọn ngay, kéo khung
/// (sát mép tự cuộn), thả, bấm phải chọn riêng ô chưa chọn, bấm đúp. `goc` = gốc toạ độ nội dung trên màn.
pub(crate) fn chuot_luoi(ui: &egui::Ui, phan_hoi: &egui::Response, bc: &BoCucLuoi, goc: Pos2, vung_nhin: Rect, thu_tu: &[u32], chon: &mut BoChon, keo_tu: &mut Option<Pos2>) -> ChuotLuoi {
    let n = thu_tu.len();
    let toa_do = |p: Pos2| p - goc.to_vec2();
    let o_tai = |p: Pos2| {
        let q = toa_do(p);
        bc.o_tai(q.x, q.y, n).map(|i| thu_tu[i])
    };
    let (nhan, giu, tha, vi_tri, phu) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), PhimPhu { ctrl: i.modifiers.command, shift: i.modifiers.shift }));
    if nhan && phan_hoi.hovered() {
        if let Some(p) = vi_tri {
            chon.nhan(o_tai(p), phu, thu_tu);
            *keo_tu = Some(toa_do(p));
        }
    }
    if let (Some(dau), true, Some(p)) = (*keo_tu, giu, vi_tri) {
        let cuoi = toa_do(p);
        if (cuoi - dau).length() > 5.0 {
            let ds: Vec<u32> = bc.o_giao_khung((dau.x, dau.y), (cuoi.x, cuoi.y), n).into_iter().map(|i| thu_tu[i]).collect();
            chon.keo(&ds);
            let khung = Rect::from_two_pos(dau + goc.to_vec2(), p);
            ui.painter().rect(khung, 0.0, NEN_CHON.gamma_multiply(0.4), Stroke::new(1.0, XANH_NUT), StrokeKind::Inside);
            if p.y > vung_nhin.bottom() - 28.0 {
                ui.scroll_with_delta(egui::vec2(0.0, -16.0));
            } else if p.y < vung_nhin.top() + 28.0 {
                ui.scroll_with_delta(egui::vec2(0.0, 16.0));
            }
            ui.ctx().request_repaint();
        }
    }
    if tha && keo_tu.is_some() {
        chon.tha();
        *keo_tu = None;
    }
    if phan_hoi.secondary_clicked() {
        if let Some(k) = phan_hoi.interact_pointer_pos().and_then(o_tai) {
            chon.bam_phai(k);
        }
    }
    let bam_dup = if phan_hoi.double_clicked() { phan_hoi.interact_pointer_pos().and_then(o_tai) } else { None };
    ChuotLuoi { hover: phan_hoi.hover_pos().and_then(o_tai), nhan, vi_tri, bam_dup }
}

/// Menu chuột phải của lưới: áp cho cả vùng chọn.
pub(super) fn menu_phai(ui: &mut egui::Ui, b: &BangTrang, chon: &mut BoChon, thu_tu: &[u32], loc: Loc, viec: &mut Vec<Viec>) {
    bieu_tuong::menu_gon(ui);
    let ds = chon.theo_thu_tu(thu_tu);
    let mut muc = |ui: &mut egui::Ui, icon: BieuTuong, chu: &str, phim: &str, v: Viec, bat: bool, dau: bool| {
        if bieu_tuong::muc_menu_phai(ui, icon, chu, phim, dau, bat).clicked() {
            viec.push(v);
            ui.close();
        }
    };
    if ds.is_empty() {
        muc(ui, BieuTuong::ChonTat, "Chọn tất cả", "Ctrl+A", Viec::ChonTat, true, false);
        muc(ui, BieuTuong::KhoiPhuc, "Khôi phục trang đã xoá", "", Viec::KhoiPhuc, b.tong.da_xoa > 0, false);
        return;
    }
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new(format!("{} trang đang chọn", so_nguyen(ds.len()))).size(11.5).color(CHU_PHU));
    });
    ui.add_space(3.0);
    let dem = |n: Nhan| ds.iter().filter(|&&k| b.trang[k as usize].nhan() == n).count();
    let tat = |n: Nhan| dem(n) == ds.len();
    let co_xoay = loc == Loc::NghiXoay && ds.iter().any(|&k| b.trang[k as usize].nghi_xoay().is_some());
    let co_nghi = loc == Loc::NghiTrang && ds.iter().any(|&k| b.trang[k as usize].nghi_trang());
    if co_xoay {
        muc(ui, BieuTuong::XoayPhai, "Xoay đề xuất", "", Viec::XoayDeXuat, true, false);
        muc(ui, BieuTuong::HoanTac, "Về chiều gốc", "C", Viec::VeGoc, true, false);
        muc(ui, BieuTuong::Dau, "Xác nhận và tiếp", "Enter", Viec::XacNhanXoay, true, false);
    }
    if let Some(k) = chon.tieu_diem.or(ds.first().copied()) {
        muc(ui, BieuTuong::KinhCong, "Xem lớn", if co_xoay || co_nghi { "bấm đúp" } else { "Enter" }, Viec::PhongTo(k), true, false);
    }
    ui.separator();
    let co_noi_dung = dem(Nhan::NoiDung) + dem(Nhan::Split) > 0;
    muc(ui, BieuTuong::Keo, "Split — văn bản mới từ trang này", "S", Viec::Gan(Nhan::Split), co_noi_dung, tat(Nhan::Split));
    muc(ui, BieuTuong::MaVach, "Index", "I", if co_nghi { Viec::DuyetNghiTrang(Nhan::Index) } else { Viec::Gan(Nhan::Index) }, true, tat(Nhan::Index));
    muc(ui, BieuTuong::TrangTrong, "Trắng", if co_nghi { "B · Enter" } else { "B" }, if co_nghi { Viec::DuyetNghiTrang(Nhan::Trang) } else { Viec::Gan(Nhan::Trang) }, true, tat(Nhan::Trang));
    if co_nghi {
        muc(ui, BieuTuong::BoNhan, "Giữ nội dung (bỏ cờ nghi trắng)", "C", Viec::DuyetNghiTrang(Nhan::NoiDung), true, false);
    } else {
        muc(ui, BieuTuong::BoNhan, "Bỏ nhãn (nội dung)", "C", Viec::Gan(Nhan::NoiDung), !tat(Nhan::NoiDung), false);
    }
    ui.separator();
    muc(ui, BieuTuong::XoayPhai, "Xoay phải 90°", "R", Viec::Xoay(90), true, false);
    muc(ui, BieuTuong::Xoay180, "Xoay 180°", "Shift+R", Viec::Xoay(180), true, false);
    ui.separator();
    muc(ui, BieuTuong::ThungRac, "Xoá khỏi lưới", "Del", Viec::Xoa, true, false);
    ui.separator();
    muc(ui, BieuTuong::ChonTat, "Chọn tất cả", "Ctrl+A", Viec::ChonTat, true, false);
    muc(ui, BieuTuong::BoChon, "Bỏ chọn", "Esc", Viec::BoChon, true, false);
}
