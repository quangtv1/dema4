//! Lưới trang tab Hồ sơ: vẽ ô, chọn bằng chuột kiểu Explorer, menu chuột phải.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chung::cau_hinh::CauHinh;
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{self, CHU, CHU_MO, CHU_PHU, XANH_COBALT};
use crate::giao_dien::dinh_dang::so_nguyen;

use super::{co_vua_khung, cot_trai, nen_chan, vien_trang, CAM, CAO_CHU, DEM_O, KHE_X, KHE_Y, LE, ManTach, NEN_ANH_CHO, NEN_CON_TRO, NEN_HOVER, NEN_O_CAT, NEN_TRANG_NHAN, VANG, VIEN_CHON, VIEN_CON_TRO, XANH_CAT, Viec};
use crate::giao_dien::anh_nho::{self, bac_cho};
use super::anh_da_sua::{lay_anh, ve_dau_xoa, UU_TIEN_LUOI};
use super::bang_trang::{ten_nhan, BangTrang, KhoiVanBan, Loc};
use super::phong_to::nen_loai_trang::{self, LoaiNen};
use super::sap_xep;
use crate::giao_dien::bo_chon::{BoChon, BoCucLuoi};
use crate::giao_dien::luoi_chon::{chuot_luoi, ChuotLuoi, SuKienKeo};

/// Chiều cao hàng tiêu đề khối văn bản (Lát văn bản).
/// Thời gian nháy ô vừa chèn / di chuyển.
const NHAY_O: std::time::Duration = std::time::Duration::from_millis(600);
const CAO_TIEU_DE_KHOI: f32 = 28.0;
/// Chữ tím của tiêu đề khối và vạch nét đứt phía trên (như prototype).
const TIM_KHOI: Color32 = Color32::from_rgb(0x3D, 0x27, 0x85);
const VIEN_TIM_KHOI: Color32 = Color32::from_rgb(0xC9, 0xBF, 0xF0);
/// Dòng nhắc khi mọi trang của phạm vi đang xem đều bị ẩn bởi Hiển thị.
pub(super) const CHU_AN_HET: &str = "Mọi trang đang ẩn — bỏ tick trong Sắp xếp › Hiển thị";

/// Nhãn tiêu đề khối: "VB2 · 4 tr" (kèm tên file khi lưới gộp nhiều hồ sơ), "Ngoài văn bản · 1 tr" cho đoạn trang
/// không thuộc văn bản nào. Có chip Cắt nâng cao (`lay` = số trang chip lấy của văn bản) → thêm " → lấy N".
pub(super) fn nhan_khoi(k: &KhoiVanBan, ten_file: Option<&str>, lay: Option<usize>) -> String {
    let goc = match k.so_vb {
        Some(so) => match lay {
            Some(n) => format!("VB{so} · {} tr → lấy {n}", k.so_trang),
            None => format!("VB{so} · {} tr", k.so_trang),
        },
        None => format!("Ngoài văn bản · {} tr", k.so_trang),
    };
    match ten_file {
        Some(f) => format!("{f} · {goc}"),
        None => goc,
    }
}

/// Hàng tiêu đề khối toàn bề ngang: vạch nét đứt tím phía trên (trừ khối đầu), nhãn tím sát dưới vạch.
fn ve_tieu_de_khoi(painter: &egui::Painter, trai: f32, phai: f32, y: f32, cao: f32, chu: &str, co_vach: bool) {
    if co_vach {
        let diem = [egui::pos2(trai, y + 2.0), egui::pos2(phai, y + 2.0)];
        painter.extend(egui::Shape::dashed_line(&diem, Stroke::new(2.0, VIEN_TIM_KHOI), 6.0, 4.0));
    }
    painter.text(egui::pos2(trai, y + cao * 0.55), egui::Align2::LEFT_CENTER, chu, egui::FontId::proportional(chu_de::co(12.0)), TIM_KHOI);
}

impl ManTach {
    pub(super) fn luoi(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        let Some(b) = &self.bang else {
            // Chưa phân tích
            if self.chay.is_none() {
                // Đã chọn thư mục: bỏ màn giới thiệu, nhắc bước tiếp (danh sách PDF hiện ở cột trái)
                if !self.xem_truoc.thu_muc.is_empty() {
                    self.goi_y_phan_tich(ui, cfg);
                    return;
                }
                ui.add_space((ui.available_height() * 0.4).max(24.0));
                ui.vertical_centered(|ui| ui.label(RichText::new("Chưa đọc được thư mục — kiểm tra đường dẫn, hoặc bấm × rồi Chọn lại").color(CHU_PHU)));
            }
            return;
        };
        let co = co_vua_khung(cfg.co_anh_hs, ui.available_width());
        let mut dau_hs: std::collections::HashMap<usize, Option<u32>> = std::collections::HashMap::new();
        let (cao_anh, cao_o) = (co * 1.414, co * 1.414 + chu_de::khung(CAO_CHU));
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
        let khoi_vb = &self.khoi_vb;
        let (an, loc) = (self.an, self.loc);
        let hien_ten_file = self.ho_so_loc.is_none() && b.ho_so.len() > 1;
        let dem_pham_vi = self.ho_so_loc.map_or(b.tong, |h| b.dem_ho_so(h));
        let chon = &mut self.chon;
        let anh_nho = &mut self.anh;
        let anh_sua = &mut self.anh_sua;
        // Lưới hiện nhiều ô cùng lúc: tối đa bậc 240 px (ảnh lớn có LRU nhỏ, không đủ cho cả màn)
        let bac = bac_cho(co * ui.ctx().pixels_per_point()).min(if co > 230.0 { 3 } else { 1 });
        let yeu_cau = &mut self.yeu_cau_anh;
        let ten_hien = &self.ten_hien;
        let mut keo_tu = self.keo_tu;
        // Kéo trang đổi thứ tự chỉ ở bộ lọc Tất cả, sắp theo thứ tự (lọc / sắp theo dung lượng thì vị trí không còn nghĩa)
        let cho_keo_trang = self.loc == Loc::TatCa && self.sap.theo_thu_tu();
        let mut giu = self.giu_trang.filter(|_| cho_keo_trang);
        let mut cuon_toi = self.cuon_toi.take();
        let mut dang_xem = Vec::new();
        // Nháy ô vừa di chuyển: (danh sách, tiến độ 0..1 trong 600 ms)
        if self.nhay_o.as_ref().is_some_and(|(_, t)| t.elapsed() >= NHAY_O) {
            self.nhay_o = None;
        }
        let nhay_o: Option<(&[u32], f32)> = self.nhay_o.as_ref().map(|(ds, t)| (ds.as_slice(), t.elapsed().as_secs_f32() / NHAY_O.as_secs_f32()));
        if nhay_o.is_some() {
            ui.ctx().request_repaint();
        }
        let huy_hieu = self.huy_hieu.as_ref().map(|h| &h.trang);
        let mut so_cot = 1;
        let mut so_hang_nhin = 1;
        egui::ScrollArea::vertical().id_salt("luoi_ho_so").auto_shrink(false).show_viewport(ui, |ui, vp| {
            let rong = ui.available_width();
            let mut bc = BoCucLuoi::deu(rong - 2.0 * LE, co, cao_o, DEM_O, KHE_X, KHE_Y);
            bc.le_trai += LE;
            so_cot = bc.so_cot;
            if !khoi_vb.is_empty() {
                let so_o: Vec<usize> = khoi_vb.iter().map(|k| k.so_o).collect();
                bc.dat_khoi(&so_o, chu_de::khung(CAO_TIEU_DE_KHOI));
            }
            let cao_noi_dung = bc.cao_noi_dung(n) + LE;
            ui.set_min_size(egui::vec2(rong, cao_noi_dung));
            let goc = ui.max_rect().min + egui::vec2(0.0, LE);
            let vung_nhin = Rect::from_min_size(ui.max_rect().min + vp.min.to_vec2(), vp.size());
            so_hang_nhin = ((vp.height() / bc.cao_hang()).floor() as usize).max(1);
            let phan_hoi = ui.interact(vung_nhin, ui.scope_id().with("luoi"), Sense::click_and_drag());
            let ChuotLuoi { hover, nhan, vi_tri, bam_dup, keo } = chuot_luoi(ui, &phan_hoi, &bc, goc, vung_nhin, thu_tu, chon, &mut keo_tu, cho_keo_trang.then_some(&mut giu));
            // Trang đang kéo (cả nhóm đã chọn cùng hồ sơ): mờ đi trong lưới
            let dang_keo: Vec<u32> = match keo {
                Some(SuKienKeo::Dang(k)) => sap_xep::nhom_keo(b, &chon.theo_thu_tu(thu_tu), k),
                _ => Vec::new(),
            };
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
            let (y_tren, y_duoi) = (vp.min.y - LE, vp.max.y - LE);
            let painter = ui.painter_at(vung_nhin);
            let font = egui::TextStyle::Small.resolve(ui.style());
            for ik in bc.khoi_trong(y_tren, y_duoi) {
                let (kh, vb) = (&bc.khoi[ik], &khoi_vb[ik]);
                let ten_file = hien_ten_file.then(|| ten_hien[vb.ho_so as usize].as_str());
                ve_tieu_de_khoi(&painter, goc.x + LE, ui.max_rect().right() - LE, goc.y + kh.y, kh.tieu_de, &nhan_khoi(vb, ten_file, vb.so_vb.and_then(|_| b.cat().so_trang_lay(vb.so_trang))), ik > 0);
            }
            for i in bc.o_trong(y_tren, y_duoi, n) {
                let k = thu_tu[i];
                dang_xem.push(k);
                let t = &b.trang[k as usize];
                let o = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                let nen_o = o.expand(4.0);
                let nhan_t = t.nhan();
                let nghi_t = t.nghi_trang();
                let nghi_x = t.nghi_xoay();
                let nghi_c = t.nghi_tach();
                // Điểm cắt và Nghi cắt nổi hẳn lên: nền xanh lá nhạt bao quanh cả ô
                let la_cat = matches!(nhan_t, Nhan::Split | Nhan::Dau) || nghi_c;
                if chon.tieu_diem == Some(k) {
                    // Con trỏ: nền riêng + viền liền mảnh, đè lên mọi nền khác
                    painter.rect(nen_o, 2.0, NEN_CON_TRO, Stroke::new(1.0, VIEN_CON_TRO), StrokeKind::Inside);
                } else if chon.co(k) {
                    // Ô đang chọn: nền hoạ tiết theo loại trang (thu nhỏ) như vùng ảnh hộp Xem lớn, viền chọn giữ nguyên
                    nen_loai_trang::ve_nen(&painter, nen_o, LoaiNen::tu_trang(t), 0.5);
                    painter.rect_stroke(nen_o, 2.0, Stroke::new(1.0, VIEN_CHON), StrokeKind::Inside);
                } else if la_cat {
                    painter.rect_filled(nen_o, 2.0, NEN_O_CAT);
                } else if hover == Some(k) {
                    painter.rect_filled(nen_o, 2.0, NEN_HOVER);
                }
                // Chân ô luôn tô theo loại trang (chừa viền ô 1 px để viền chọn / con trỏ còn thấy)
                let chan = Rect::from_min_max(egui::pos2(nen_o.left() + 1.0, o.top() + cao_anh + 2.0), nen_o.max - egui::vec2(1.0, 1.0));
                painter.rect_filled(chan, 2.0, nen_chan(t));
                if let Some((_, p)) = nhay_o.filter(|(ds, _)| ds.contains(&k)) {
                    // 2 nhịp sáng tắt dần
                    let mo = (1.0 - p) * (0.5 + 0.5 * (p * std::f32::consts::TAU * 2.0).cos());
                    painter.rect(nen_o, 2.0, Color32::from_rgba_unmultiplied(0x2E, 0x9D, 0x4F, (70.0 * mo) as u8), Stroke::new(2.0, Color32::from_rgba_unmultiplied(0x2E, 0x9D, 0x4F, (200.0 * mo) as u8)), StrokeKind::Inside);
                }
                let dang_bi_keo = dang_keo.contains(&k);
                // Ảnh (chờ texture: khung xám); xoay 90/270 thì đổi chiều cho vừa ô
                let hop = Rect::from_min_size(o.min, egui::vec2(co, cao_anh));
                let at = lay_anh(anh_nho, yeu_cau, anh_sua, b, k, bac, UU_TIEN_LUOI);
                let tex = at.tex.clone();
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
                // Viền nét liền mảnh theo loại trang
                let (mau_vien, day_vien) = vien_trang(t);
                painter.rect_stroke(anh, 0.0, Stroke::new(day_vien, mau_vien), StrokeKind::Outside);
                ve_dau_xoa(&painter, anh, &at);
                // Điểm đầu của hồ sơ (đặt tay, hoặc mặc định là trang đầu tiên): nhãn góc trên trái; các trang đứng
                // trước điểm đầu bị bỏ khi tách → làm mờ
                let vt_dau = *dau_hs.entry(t.ho_so as usize).or_insert_with(|| b.vi_tri_dau(t.ho_so as usize));
                let vt = b.vi_tri_trang(k);
                let bi_bo = vt_dau.is_some_and(|d| vt < d);
                if bi_bo {
                    painter.rect_filled(anh, 0.0, Color32::from_white_alpha(170));
                }
                if vt_dau.map_or(vt == 1, |d| d == vt) {
                    let goc_trai = egui::pos2(anh.left() + 3.0, anh.top() + 3.0);
                    let r = painter.text(goc_trai, egui::Align2::LEFT_TOP, "Điểm đầu", font.clone(), Color32::WHITE);
                    painter.rect_filled(r.expand(2.0), 2.0, XANH_CAT);
                    painter.text(goc_trai, egui::Align2::LEFT_TOP, "Điểm đầu", font.clone(), Color32::WHITE);
                }
                // Cắt nâng cao: trang được lấy viền tím + "số file·nhãn chip"; trang giữ lại mà không lấy thì mờ
                if let Some(hh) = huy_hieu {
                    match hh.get(&k) {
                        Some((so, nhan_chip)) => super::cat_nang_cao::ve_huy_hieu(&painter, anh, &format!("{so}·{nhan_chip}"), font.clone()),
                        None if matches!(nhan_t, Nhan::NoiDung | Nhan::Split | Nhan::Dau) => {
                            painter.rect_filled(anh, 0.0, Color32::from_white_alpha(150));
                        }
                        None => {}
                    }
                }
                if t.tu_dong.is_none() {
                    painter.text(anh.center(), egui::Align2::CENTER_CENTER, "…", font.clone(), CHU_MO);
                }
                if dang_bi_keo {
                    painter.rect_filled(anh, 0.0, Color32::from_white_alpha(150));
                }
                // Nhãn góc trên phải: góc đang xoay / đề xuất Nghi xoay / "Trắng?" / "Cắt?"
                let goc_tren = egui::pos2(anh.right() - 3.0, anh.top() + 3.0);
                let nhan_goc = if nghi_t {
                    Some(("Trắng?".to_string(), VANG, Loc::NghiTrang))
                } else {
                    nghi_x.map(|g| (format!("{g}°?"), CAM, Loc::NghiXoay)).or(nghi_c.then(|| ("Cắt?".to_string(), XANH_CAT, Loc::NghiTach)))
                };
                if let Some((chu, mau, l)) = nhan_goc {
                    let r = painter.text(goc_tren, egui::Align2::RIGHT_TOP, &chu, font.clone(), Color32::WHITE);
                    painter.rect_filled(r.expand(2.0), 2.0, mau);
                    painter.text(goc_tren, egui::Align2::RIGHT_TOP, &chu, font.clone(), Color32::WHITE);
                    if nhan && vi_tri.is_some_and(|p| r.expand(2.0).contains(p)) {
                        // Nghi trắng: nhãn "Trắng?" chỉ chọn sẵn Trắng, Enter mới áp (bấm đúp để mở hộp phóng to
                        // không được duyệt nhầm trang ngay lần nhấn đầu)
                        viec.push(if self.loc == l {
                            match l {
                                Loc::NghiTrang => Viec::ChonNghi(Nhan::Trang),
                                Loc::NghiTach => Viec::Gan(Nhan::Split),
                                _ => Viec::XoayDeXuat,
                            }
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
                // Số hiện là vị trí trong hồ sơ; trang đã dời khỏi chỗ gốc có thêm chú thích trang gốc
                painter.text(egui::pos2(o.center().x, y), egui::Align2::CENTER_TOP, format!("{}.{}", ten_hien[t.ho_so as usize], b.vi_tri_trang(k)), font.clone(), CHU);
                let dong_2 = match nhan_t {
                    _ if bi_bo => Some(("Bỏ · trước điểm đầu".to_string(), CHU_MO)),
                    Nhan::Dau => Some(("Điểm đầu".to_string(), XANH_CAT)),
                    Nhan::NoiDung if nghi_t => Some(("Nghi trắng".to_string(), VANG)),
                    Nhan::NoiDung | Nhan::Split if nghi_x.is_some() && t.da_chinh() => Some((format!("Đang {}° · chờ xác nhận", t.sua.goc), CAM)),
                    Nhan::NoiDung if nghi_x.is_some() => Some(("Nghi xoay".to_string(), CAM)),
                    Nhan::NoiDung if nghi_c => Some(("Nghi cắt?".to_string(), XANH_CAT)),
                    Nhan::NoiDung => None,
                    Nhan::Split => Some(("Điểm cắt".to_string(), XANH_CAT)),
                    n => Some((ten_nhan(n).to_string(), XANH_COBALT)),
                };
                let mut dong_ke = y + 14.0;
                if let Some((chu, mau)) = dong_2 {
                    painter.text(egui::pos2(o.center().x, dong_ke), egui::Align2::CENTER_TOP, chu, font.clone(), mau);
                    dong_ke += 14.0;
                }
                if b.da_doi_vi_tri(k) {
                    painter.text(egui::pos2(o.center().x, dong_ke), egui::Align2::CENTER_TOP, format!("tr. gốc {}", t.so), font.clone(), CHU_PHU);
                }
            }
            if let Some(ev) = keo {
                let k = match ev {
                    SuKienKeo::Dang(k) | SuKienKeo::Tha(k) => k,
                };
                let tex = anh_nho.as_mut().and_then(|a| a.lay(k, bac));
                if let Some((k, Some(dich))) = sap_xep::xu_ly(ui, &painter, b, ev, &bc, goc, vung_nhin, thu_tu, chon, vi_tri, cao_anh, tex.as_ref(), false) {
                    viec.push(Viec::KeoTha(k, dich));
                }
            }
            if n == 0 {
                let chu = if an.co_an() && dem_pham_vi.theo_loc(loc) > 0 { CHU_AN_HET } else { "Không có trang nào" };
                painter.text(vung_nhin.center(), egui::Align2::CENTER_CENTER, chu, egui::TextStyle::Body.resolve(ui.style()), CHU_PHU);
            }
            phan_hoi.context_menu(|ui| menu_phai(ui, b, chon, thu_tu, self.loc, viec));
        });
        self.keo_tu = keo_tu;
        self.giu_trang = giu;
        self.so_cot = so_cot;
        self.so_hang_nhin = so_hang_nhin;
        // Phân tích đi lần lượt từ hồ sơ đầu danh sách tới cuối (không ưu tiên trang đang hiện nữa)
        self.dang_xem = dang_xem;
    }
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
        ui.label(RichText::new(format!("{} trang đang chọn", so_nguyen(ds.len()))).size(chu_de::co(11.5)).color(CHU_PHU));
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
    muc(ui, BieuTuong::Keo, "Split tách ở đây", "S", Viec::Gan(Nhan::Split), co_noi_dung, tat(Nhan::Split));
    muc(ui, BieuTuong::Keo, "Điểm đầu cắt", "D", Viec::Gan(Nhan::Dau), true, tat(Nhan::Dau));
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
    // Đảo riêng trong từng hồ sơ: cần ít nhất 1 hồ sơ có từ 2 trang đang chọn
    let co_dao = {
        let mut dem = std::collections::HashMap::new();
        ds.iter().for_each(|&k| *dem.entry(b.trang[k as usize].ho_so).or_insert(0usize) += 1);
        dem.values().any(|&n| n >= 2)
    };
    muc(ui, BieuTuong::SapXep, "Đảo ngược thứ tự đã chọn", "", Viec::DaoNguoc, co_dao, false);
    ui.separator();
    muc(ui, BieuTuong::ThungRac, "Xoá khỏi lưới", "Del", Viec::Xoa, true, false);
    ui.separator();
    muc(ui, BieuTuong::ChonTat, "Chọn tất cả", "Ctrl+A", Viec::ChonTat, true, false);
    muc(ui, BieuTuong::BoChon, "Bỏ chọn", "Esc", Viec::BoChon, true, false);
}
