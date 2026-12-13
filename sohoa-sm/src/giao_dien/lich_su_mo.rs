//! Khối "Gần đây" ở màn đầu của từng chức năng (chưa mở đầu vào): tối đa 10 thư mục / file mở gần nhất của đúng
//! chức năng đó, một danh sách gộp mới nhất trước; chức năng có cả hai loại thì có bộ lọc Tất cả / Thư mục / File.
//! Dữ liệu là danh sách `gan_day` của cửa sổ chính, đặt vào `ctx` mỗi khung hình (`dat_du_lieu`); việc bấm (mở /
//! bỏ khỏi lịch sử) để lại ở `ctx` cho cửa sổ chính lấy bằng `lay_viec` — màn chức năng chỉ gọi `ve`.

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::giao_dien::chu_de::khung;
use crate::giao_dien::{icon_svg, rh};
use crate::giao_dien::gan_day::{self, dem_loai, dong_cua, loc_loai, ChucNang, DongGan, Loai, MucGanDay, TinhTrang};

const CAO_DONG: f32 = 43.0;
const RONG_X: f32 = 26.0;

/// Việc người dùng bấm ở khối "Gần đây" (chỉ số trong danh sách chung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viec {
    Mo(usize),
    Xoa(usize),
}

/// Bộ lọc loại dòng ở đầu khối.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Loc {
    #[default]
    TatCa,
    ThuMuc,
    File,
}

/// Cách vẽ cột tình trạng của một dòng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KieuTinh {
    /// Xong hết, không lỗi: dấu ✓ + chữ, không vẽ thanh.
    Xong,
    /// Có tiến độ mà chưa xong (hoặc xong mà có lỗi): chữ + thanh mảnh, tô cam khi có lỗi.
    TienDo { ty_le: f32, loi: bool },
    Chu,
}

pub fn trang_thai_dong(t: &TinhTrang) -> KieuTinh {
    if t.tong == 0 {
        KieuTinh::Chu
    } else if t.xong >= t.tong && !t.loi {
        KieuTinh::Xong
    } else {
        KieuTinh::TienDo { ty_le: (t.xong as f32 / t.tong as f32).clamp(0.0, 1.0), loi: t.loi }
    }
}

/// Chỉ cần bộ lọc khi chức năng có cả thư mục lẫn file.
pub fn can_bo_loc(n_thu_muc: usize, n_file: usize) -> bool {
    n_thu_muc > 0 && n_file > 0
}

/// Bộ lọc đang nhớ → bộ lọc thực dùng: không cần bộ lọc, hoặc loại đang lọc không còn mục nào, thì về "Tất cả"
/// (không để danh sách rỗng mà không có lối thoát).
pub fn loc_hieu_luc(nho: Loc, n_thu_muc: usize, n_file: usize) -> Loc {
    match nho {
        _ if !can_bo_loc(n_thu_muc, n_file) => Loc::TatCa,
        Loc::ThuMuc if n_thu_muc == 0 => Loc::TatCa,
        Loc::File if n_file == 0 => Loc::TatCa,
        l => l,
    }
}

struct DuLieu {
    ds: Vec<MucGanDay>,
    mat: Vec<bool>,
}

fn id_du_lieu() -> egui::Id {
    egui::Id::NULL.with("lich_su_mo_du_lieu")
}

fn id_viec() -> egui::Id {
    egui::Id::NULL.with("lich_su_mo_viec")
}

fn id_loc(cn: ChucNang) -> egui::Id {
    egui::Id::NULL.with(("lich_su_mo_loc", cn as u8))
}

/// Cửa sổ chính gọi mỗi khung hình trước khi vẽ màn chức năng.
pub fn dat_du_lieu(ctx: &egui::Context, ds: &[MucGanDay], mat: &[bool]) {
    let dl = Arc::new(DuLieu { ds: ds.to_vec(), mat: mat.to_vec() });
    ctx.data_mut(|d| d.insert_temp(id_du_lieu(), dl));
}

/// Cửa sổ chính gọi sau khi vẽ màn chức năng.
pub fn lay_viec(ctx: &egui::Context) -> Option<Viec> {
    ctx.data_mut(|d| d.remove_temp::<Option<Viec>>(id_viec())).flatten()
}

/// Đường viền đứt bao `r` (khung trống, lớp phủ kéo thả).
pub(crate) fn khung_net_dut(p: &egui::Painter, r: Rect, net: Stroke) {
    let duong = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&duong, net, 5.0, 4.0));
}

/// Các dòng của một chức năng cùng bộ lọc đang áp, dùng chung cho hai kiểu vẽ.
struct Chon {
    dl: Arc<DuLieu>,
    dong: Vec<DongGan>,
    hien: Vec<DongGan>,
    n_tm: usize,
    n_file: usize,
    loc: Loc,
}

impl Chon {
    fn moi(ctx: &egui::Context, cn: ChucNang) -> Self {
        let dl = ctx.data(|d| d.get_temp::<Arc<DuLieu>>(id_du_lieu())).unwrap_or_else(|| Arc::new(DuLieu { ds: vec![], mat: vec![] }));
        let dong = dong_cua(&dl.ds, &dl.mat, cn);
        let (n_tm, n_file) = dem_loai(&dong, &dl.ds);
        let nho = ctx.data(|d| d.get_temp::<Loc>(id_loc(cn))).unwrap_or_default();
        let loc = loc_hieu_luc(nho, n_tm, n_file);
        let hien = match loc {
            Loc::TatCa => dong.clone(),
            Loc::ThuMuc => loc_loai(&dong, &dl.ds, Some(Loai::ThuMuc)),
            Loc::File => loc_loai(&dong, &dl.ds, Some(Loai::File)),
        };
        Chon { dl, dong, hien, n_tm, n_file, loc }
    }

    fn bo_loc(&self) -> Option<(usize, usize)> {
        can_bo_loc(self.n_tm, self.n_file).then_some((self.n_tm, self.n_file))
    }
}

fn nho_loc(ctx: &egui::Context, cn: ChucNang, moi: Option<Loc>) {
    if let Some(l) = moi {
        ctx.data_mut(|d| d.insert_temp(id_loc(cn), l));
    }
}

fn dat_viec(ctx: &egui::Context, v: Viec) {
    ctx.data_mut(|d| d.insert_temp(id_viec(), Some(v)));
}

/// Vẽ khối trong vùng còn trống của `ui`: tiêu đề + số mục + bộ lọc, rồi danh sách (cuộn khi thiếu chỗ) hoặc khung
/// trống. `ten_cn` chỉ để ghi vào câu hướng dẫn khi chưa có dòng nào. `tieu` đổi tiêu đề (`None` = "Gần đây"). `mau` =
/// màu riêng của chức năng (ô icon của dòng đang rê chuột).
pub fn ve(ui: &mut egui::Ui, cn: ChucNang, ten_cn: &str, tieu: Option<(&'static str, &'static str)>, mau: rh::Mau) {
    let c = Chon::moi(ui.ctx(), cn);
    let moi = ve_tieu_de(ui, c.dong.len(), c.bo_loc(), c.loc, tieu.map_or("Gần đây", |t| t.0));
    nho_loc(ui.ctx(), cn, moi);
    if c.dong.is_empty() {
        ve_trong(ui, ten_cn);
        return;
    }
    let bay_gio = gan_day::bay_gio_ms();
    let cao = ui.available_height().max(khung(CAO_DONG) * 2.0);
    egui::ScrollArea::vertical().id_salt(("lich_su_mo_ds", cn as u8)).max_height(cao).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for d in &c.hien {
            if let Some(v) = ve_dong(ui, &c.dl.ds[d.i], *d, bay_gio, mau) {
                dat_viec(ui.ctx(), v);
            }
        }
    });
}

/// Danh sách "Gần đây" gọn cho cột trái của màn làm việc (chưa có nguồn): mỗi dòng tên + đường dẫn rút gọn (rê chuột xem đủ),
/// bấm mở lại nguồn đó. Không có bộ lọc và nút bỏ; cột trái thu gọn thì không gọi.
pub fn ve_cot_trai(ui: &mut egui::Ui, cn: ChucNang) {
    let c = Chon::moi(ui.ctx(), cn);
    egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 8, top: 12, bottom: 0 }).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Gần đây").font(rh::dam(14.0)).color(rh::CHU));
            if !c.dong.is_empty() {
                ui.label(RichText::new(gan_day::so(c.dong.len())).font(rh::chu(12.0)).color(rh::CHU_PHU));
            }
        });
        ui.add_space(6.0);
        if c.dong.is_empty() {
            ui.label(RichText::new("Chưa mở thư mục nào").font(rh::chu(12.5)).color(rh::CHU_PHU));
            return;
        }
        egui::ScrollArea::vertical().id_salt(("lich_su_mo_cot_trai", cn as u8)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for d in &c.dong {
                if let Some(v) = ve_dong_gon(ui, &c.dl.ds[d.i], *d) {
                    dat_viec(ui.ctx(), v);
                }
            }
        });
    });
}

/// Một dòng của `ve_cot_trai`: tên (đậm) trên, đường dẫn rút gọn bên dưới; dòng không còn trên máy thì mờ, không bấm được.
fn ve_dong_gon(ui: &mut egui::Ui, m: &MucGanDay, d: DongGan) -> Option<Viec> {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(46.0)), Sense::click());
    let ten = m.ten();
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, if d.mat { format!("{ten} — Không còn trên máy") } else { ten.clone() }));
    let p = ui.painter().clone();
    if ph.hovered() && !d.mat {
        p.rect_filled(r, 8.0, rh::XAM);
    }
    let mo = |c: Color32| if d.mat { rh::tron(c, Color32::WHITE, 0.5) } else { c };
    let rong = (r.width() - 16.0).max(40.0);
    let g_ten = rh::cat(&p, &ten, rh::dam(13.5), mo(rh::CHU), rong, false);
    let g_duong = rh::cat(&p, &m.duong_dan, rh::chu(12.0), mo(rh::CHU_PHU), rong, true);
    let tong = g_ten.size().y + 1.0 + g_duong.size().y;
    let y = r.center().y - tong / 2.0;
    let cao_ten = g_ten.size().y;
    p.galley(egui::pos2(r.left() + 8.0, y), g_ten, Color32::PLACEHOLDER);
    p.galley(egui::pos2(r.left() + 8.0, y + cao_ten + 1.0), g_duong, Color32::PLACEHOLDER);
    if d.mat {
        ph.on_hover_text(format!("{} — không còn trên máy", m.duong_dan));
        None
    } else if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
        Some(Viec::Mo(d.i))
    } else {
        None
    }
}

/// Tiêu đề (cỡ 16) + số mục trong viên xám + bộ lọc dạng viên ở bên phải (khi `bo_loc = Some((số thư mục, số file))`).
/// Chiếm 36 điểm chiều cao. Trả về bộ lọc vừa được bấm.
fn ve_tieu_de(ui: &mut egui::Ui, n: usize, bo_loc: Option<(usize, usize)>, loc: Loc, tieu: &str) -> Option<Loc> {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(36.0)), Sense::hover());
    crate::giao_dien::man_dau::tieu_de_khoi(ui, r.min, tieu, (n > 0).then_some(n));
    let mut chon = None;
    if let Some((n_tm, n_file)) = bo_loc {
        // Từ phải sang trái: File, Thư mục, Tất cả
        let mut x = r.right();
        for (l, ten, so) in [(Loc::File, "File", n_file), (Loc::ThuMuc, "Thư mục", n_tm), (Loc::TatCa, "Tất cả", n_tm + n_file)] {
            let chu = format!("{ten} {so}");
            let f = rh::chu(12.5);
            let w = rh::rong_nut(ui.painter(), &chu, &f, None, 12.0);
            let o = Rect::from_min_size(egui::pos2(x - w, r.top() - 1.0), egui::vec2(w, khung(26.0)));
            x = o.left() - 6.0;
            let kieu = if l == loc { rh::KieuNut::VienXanh } else { rh::KieuNut::Vien };
            if rh::nut(ui, o, ui.scope_id().with(("lsm_loc", l as u8)), &chu, None, f, kieu, true).clicked() {
                chon = Some(l);
            }
        }
    }
    chon
}

/// Chưa có dòng nào: khung viền đứt bo 12, đồng hồ, câu hướng dẫn.
fn ve_trong(ui: &mut egui::Ui, ten_cn: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(150.0)), Sense::hover());
    rh::vien_dut(ui.painter(), r.shrink(0.5), 12.0, Stroke::new(1.0, rh::VIEN), 5.0, 4.0);
    crate::giao_dien::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.center().x, r.top() + khung(36.0)), egui::vec2(28.0, 28.0)), "dong_ho", Some(rh::CHU_MO));
    let tieu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + khung(76.0)), egui::vec2(r.width() - 24.0, khung(22.0)));
    ui.put(tieu, egui::Label::new(RichText::new("Chưa có thư mục hay file nào").font(rh::dam(14.5)).color(rh::CHU)));
    let phu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + khung(104.0)), egui::vec2(r.width() - 24.0, khung(38.0)));
    ui.put(phu, egui::Label::new(RichText::new(format!("Thư mục, file bạn mở ở {ten_cn} sẽ hiện ở đây (tối đa 10 mục gần nhất).")).font(rh::chu(13.0)).color(rh::CHU_PHU)));
}

/// 1 dòng: ô icon 34 bo 10 (thư mục / file), tên + dòng nhỏ "đường dẫn · thời gian", nhãn tình trạng bên phải, ✕ khi rê.
fn ve_dong(ui: &mut egui::Ui, m: &MucGanDay, d: DongGan, bay_gio: u64, mau: rh::Mau) -> Option<Viec> {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(CAO_DONG)), Sense::click());
    let ten_day_du = m.ten();
    ph.widget_info(|| {
        let nhan = if d.mat { format!("{ten_day_du} — Không còn trên máy") } else { ten_day_du.clone() };
        egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, nhan)
    });
    let p = ui.painter().clone();
    let re = ph.hovered() && !d.mat;
    if re {
        p.rect_filled(r, 10.0, rh::XAM);
    }
    let mo = |c: Color32| if d.mat { rh::tron(c, Color32::WHITE, 0.5) } else { c };
    let o_icon = Rect::from_min_size(egui::pos2(r.left() + 12.0, r.center().y - 17.0), egui::vec2(34.0, 34.0));
    let (nen_icon, net_icon) = if re { (mau.n, mau.m) } else { (if ph.hovered() { Color32::WHITE } else { rh::XAM }, mo(rh::CHU_VUA)) };
    p.rect_filled(o_icon, 10.0, nen_icon);
    let khoa = if m.loai() == Loai::File { "rh_file" } else { "rh_thu_muc" };
    crate::giao_dien::icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), egui::vec2(17.0, 17.0)), khoa, Some(net_icon), 1.7);
    // ✕ ở mép phải, chỉ hiện khi rê / focus dòng; tạo sau dòng nên nhận bấm trước dòng
    let o_x = Rect::from_center_size(egui::pos2(r.right() - 12.0 - RONG_X / 2.0, r.center().y), egui::vec2(RONG_X, RONG_X));
    let px = ui.interact(o_x, ph.id.with("xoa"), Sense::click());
    px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {ten_day_du} khỏi lịch sử")));
    let hien_x = ph.hovered() || ph.has_focus() || px.hovered() || px.has_focus();
    // Nhãn tình trạng (căn phải, trước ✕)
    let (chu_tt, mau_tt, nen_tt) = if d.mat {
        ("Không còn trên máy".to_string(), rh::CHU_PHU, rh::NEN)
    } else {
        match trang_thai_dong(&m.tinh) {
            KieuTinh::Xong => (m.tinh.chu.trim().to_string(), rh::XANH_LA, rh::XANH_LA_NEN),
            KieuTinh::TienDo { .. } => (m.tinh.chu.trim().to_string(), rh::CAM, rh::CAM_NEN),
            KieuTinh::Chu => (m.tinh.chu.trim().to_string(), rh::CHU_PHU, rh::XAM),
        }
    };
    let phai = o_x.left() - 8.0;
    let rong_tt_toi_da = (r.width() * 0.42).max(80.0);
    let mut x_het_chu = phai;
    if !chu_tt.is_empty() {
        let g = rh::cat(&p, &chu_tt, rh::chu(11.5), mau_tt, rong_tt_toi_da - 18.0, false);
        let cao_tt = khung(20.0);
        let o = Rect::from_min_size(egui::pos2(phai - g.size().x - 18.0, r.center().y - cao_tt / 2.0), egui::vec2(g.size().x + 18.0, cao_tt));
        p.rect_filled(o, cao_tt / 2.0, nen_tt);
        p.galley(egui::pos2(o.left() + 9.0, o.center().y - g.size().y / 2.0), g, mau_tt);
        x_het_chu = o.left() - 12.0;
    }
    let x = o_icon.right() + 12.0;
    let rong_chu = (x_het_chu - x).max(60.0);
    let mau_ten = mo(rh::CHU);
    let ten = rh::cat(&p, &ten_day_du, rh::dam(14.0), mau_ten, rong_chu, false);
    let luc = gan_day::thoi_gian_tuong_doi(m.luc, bay_gio);
    let g_luc = p.layout_no_wrap(format!(" · {luc}"), rh::chu(12.5), mo(rh::CHU_PHU));
    let duong = rh::cat(&p, &m.duong_dan, rh::chu(12.5), mo(rh::CHU_PHU), (rong_chu - g_luc.size().x).max(40.0), true);
    let cao_ten = ten.size().y;
    let y_ten = r.center().y - (cao_ten + 1.0 + duong.size().y) / 2.0;
    p.galley(egui::pos2(x, y_ten), ten, mau_ten);
    let w_duong = duong.size().x;
    p.galley(egui::pos2(x, y_ten + cao_ten + 1.0), duong, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x + w_duong, y_ten + cao_ten + 1.0), g_luc, Color32::PLACEHOLDER);
    if hien_x {
        if px.hovered() {
            p.circle_filled(o_x.center(), RONG_X / 2.0, rh::VIEN_NHAT);
        }
        let net = Stroke::new(1.6, if px.hovered() { rh::CHU } else { rh::CHU_MO });
        let (c, k) = (o_x.center(), 4.0);
        p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
        p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
    }
    if ph.has_focus() {
        p.rect_stroke(r, 10.0, Stroke::new(2.0, rh::XANH), StrokeKind::Inside);
    }
    if px.on_hover_text("Bỏ khỏi lịch sử").clicked() {
        Some(Viec::Xoa(d.i))
    } else if d.mat {
        ph.on_hover_text("Không còn trên máy");
        None
    } else if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
        Some(Viec::Mo(d.i))
    } else {
        None
    }
}

// ---- Kiểu Cổ điển: danh sách một cột kẻ mảnh, icon thư mục vàng / file, tình trạng và thời gian cùng hàng ----

mod co_dien_mau {
    use eframe::egui::Color32;
    pub const CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
    pub const CHU_PHU: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
    pub const CHU_TT: Color32 = Color32::from_rgb(0x37, 0x41, 0x51);
    pub const VIEN_O: Color32 = Color32::from_rgb(0xc4, 0xc9, 0xd0);
    pub const KE: Color32 = Color32::from_rgb(0xe5, 0xe7, 0xeb);
    pub const NEN_RE: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf6);
    pub const NEN_CHON: Color32 = Color32::from_rgb(0xe8, 0xea, 0xed);
    pub const XANH_TICK: Color32 = Color32::from_rgb(0x15, 0x80, 0x3d);
    pub const XANH_BAR: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);
    pub const CAM_BAR: Color32 = Color32::from_rgb(0xe0, 0x7b, 0x00);
}
use co_dien_mau as cd;

const CAO_DONG_CD: f32 = 42.0;
const RONG_TINH_CD: f32 = 220.0;

/// Khối "Gần đây" kiểu Cổ điển trong vùng còn trống của `ui`: hàng tiêu đề (tên, số mục · gợi ý, bộ lọc dạng nhóm ô)
/// kẻ dưới, rồi danh sách (cuộn khi thiếu chỗ) hoặc câu báo chưa có mục nào. Cùng dữ liệu và việc bấm với `ve`.
pub fn ve_co_dien(ui: &mut egui::Ui, cn: ChucNang, ten_cn: &str, tieu: Option<(&'static str, &'static str)>) {
    let c = Chon::moi(ui.ctx(), cn);
    let moi = ve_tieu_de_co_dien(ui, &c, tieu);
    nho_loc(ui.ctx(), cn, moi);
    if c.dong.is_empty() {
        ve_trong_co_dien(ui, ten_cn);
        return;
    }
    let bay_gio = gan_day::bay_gio_ms();
    let cao = ui.available_height().max(khung(CAO_DONG_CD) * 2.0);
    egui::ScrollArea::vertical().id_salt(("lich_su_mo_ds_cd", cn as u8)).max_height(cao).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(6.0);
        for d in &c.hien {
            if let Some(v) = ve_dong_co_dien(ui, &c.dl.ds[d.i], *d, bay_gio) {
                dat_viec(ui.ctx(), v);
            }
        }
    });
}

/// Hàng tiêu đề cao 24 + vạch kẻ dưới (tổng 26). Trả về bộ lọc vừa được bấm.
fn ve_tieu_de_co_dien(ui: &mut egui::Ui, c: &Chon, tieu: Option<(&'static str, &'static str)>) -> Option<Loc> {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(26.0)), Sense::hover());
    let p = ui.painter().clone();
    let (ten, goi_y) = match tieu {
        Some((t, g)) => (t.to_string(), g.to_string()),
        None => ("Gần đây".to_string(), if c.dong.is_empty() { String::new() } else { format!("{} mục · bấm một dòng để làm tiếp", c.dong.len()) }),
    };
    let tam_y = r.top() + khung(12.0);
    let g = p.layout_no_wrap(ten.clone(), rh::dam(15.0), cd::CHU);
    let h = g.size().y;
    let o = crate::giao_dien::man_dau::chu_nhan(ui, ("lsm_cd_tieu", ten.as_str()), egui::pos2(r.left(), tam_y - h / 2.0), g, &ten);
    let mut chon = None;
    let mut x_trai_loc = r.right();
    if let Some((n_tm, n_file)) = c.bo_loc() {
        // Nhóm ô liền nhau: Tất cả | Thư mục | File, viền ngoài bo 3, ô đang chọn nền xám đậm chữ đậm
        let o_loc = [(Loc::TatCa, "Tất cả", n_tm + n_file), (Loc::ThuMuc, "Thư mục", n_tm), (Loc::File, "File", n_file)];
        let gs: Vec<_> = o_loc
            .iter()
            .map(|(l, ten, so)| {
                let dam = *l == c.loc;
                let a = p.layout_no_wrap((*ten).into(), if dam { rh::dam(12.5) } else { rh::chu(12.5) }, cd::CHU);
                let b = p.layout_no_wrap(so.to_string(), rh::chu(12.5), cd::CHU_PHU);
                (a, b)
            })
            .collect();
        let rong: Vec<f32> = gs.iter().map(|(a, b)| a.size().x + 5.0 + b.size().x + 20.0).collect();
        let tong: f32 = rong.iter().sum();
        let o_nhom = Rect::from_min_size(egui::pos2(r.right() - tong, tam_y - khung(12.0)), egui::vec2(tong, khung(24.0)));
        x_trai_loc = o_nhom.left();
        let mut x = o_nhom.left();
        for (i, (((l, ten, so), (a, b)), w)) in o_loc.iter().zip(gs).zip(&rong).enumerate() {
            let ob = Rect::from_min_size(egui::pos2(x, o_nhom.top()), egui::vec2(*w, khung(24.0)));
            let ph = ui.interact(ob, ui.scope_id().with(("lsm_cd_loc", *l as u8)), Sense::click());
            let nhan = format!("{ten} {so}");
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nhan.clone()));
            if *l == c.loc {
                p.rect_filled(ob.shrink(1.0), 0.0, cd::NEN_CHON);
            } else if ph.hovered() {
                p.rect_filled(ob.shrink(1.0), 0.0, cd::NEN_RE);
            }
            let (wa, ha) = (a.size().x, a.size().y);
            p.galley(egui::pos2(ob.left() + 10.0, ob.center().y - ha / 2.0), a, cd::CHU);
            p.galley(egui::pos2(ob.left() + 10.0 + wa + 5.0, ob.center().y - b.size().y / 2.0), b, cd::CHU_PHU);
            if i > 0 {
                p.vline(ob.left(), ob.y_range(), Stroke::new(1.0, cd::VIEN_O));
            }
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chon = Some(*l);
            }
            x += w;
        }
        p.rect_stroke(o_nhom, 3.0, Stroke::new(1.0, cd::VIEN_O), StrokeKind::Inside);
    }
    if !goi_y.is_empty() {
        let rong = (x_trai_loc - o.right() - 10.0 - 12.0).max(40.0);
        let gg = rh::cat(&p, &goi_y, rh::chu(12.0), cd::CHU_PHU, rong, false);
        crate::giao_dien::man_dau::chu_nhan(ui, ("lsm_cd_goi_y", goi_y.as_str()), egui::pos2(o.right() + 10.0, tam_y - gg.size().y / 2.0 + 1.0), gg, &goi_y);
    }
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, cd::KE));
    chon
}

/// Chưa có dòng nào: khung viền đứt bo 3 nền trắng, câu chính và câu phụ.
fn ve_trong_co_dien(ui: &mut egui::Ui, ten_cn: &str) {
    ui.add_space(10.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(96.0)), Sense::hover());
    let p = ui.painter().clone();
    rh::vien_dut(&p, r.shrink(0.5), 3.0, Stroke::new(1.0, cd::VIEN_O), 5.0, 4.0);
    let chinh = "Chưa có thư mục hay file nào";
    let g = p.layout_no_wrap(chinh.into(), rh::dam(13.5), cd::CHU);
    let h = g.size().y;
    crate::giao_dien::man_dau::chu_nhan(ui, "lsm_cd_trong", egui::pos2(r.center().x - g.size().x / 2.0, r.top() + khung(30.0)), g, chinh);
    let phu = format!("Thư mục, file bạn mở ở {ten_cn} sẽ hiện ở đây (tối đa 10 mục gần nhất).");
    let gp = rh::cat(&p, &phu, rh::chu(12.5), cd::CHU_PHU, r.width() - 24.0, false);
    crate::giao_dien::man_dau::chu_nhan(ui, "lsm_cd_trong_phu", egui::pos2(r.center().x - gp.size().x / 2.0, r.top() + khung(30.0) + h + 6.0), gp, &phu);
}

/// Icon theo loại dòng: thư mục vàng, file PDF, hoặc file bảng biên mục (xlsx / csv).
fn icon_dong(m: &MucGanDay) -> &'static str {
    if m.loai() == Loai::ThuMuc {
        "cd_thu_muc"
    } else if m.duong_dan.trim().to_lowercase().ends_with(".pdf") {
        "cd_pdf"
    } else {
        "cd_bang"
    }
}

/// 1 dòng cao 42: icon 22, tên đậm + đường dẫn bên dưới, tình trạng (✓ hoặc chữ + thanh mảnh), thời gian căn phải, ✕ khi rê.
fn ve_dong_co_dien(ui: &mut egui::Ui, m: &MucGanDay, d: DongGan, bay_gio: u64) -> Option<Viec> {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(CAO_DONG_CD)), Sense::click());
    let ten_day_du = m.ten();
    ph.widget_info(|| {
        let nhan = if d.mat { format!("{ten_day_du} — Không còn trên máy") } else { ten_day_du.clone() };
        egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, nhan)
    });
    let p = ui.painter().clone();
    if ph.hovered() && !d.mat {
        p.rect_filled(r, 0.0, cd::NEN_RE);
    }
    let mo = |c: Color32| if d.mat { rh::tron(c, Color32::WHITE, 0.45) } else { c };
    let o_icon = Rect::from_center_size(egui::pos2(r.left() + 20.0, r.center().y), egui::vec2(22.0, 22.0));
    let anh = icon_svg::anh(ui.ctx(), icon_dong(m), None, o_icon.size());
    (if d.mat { anh.tint(Color32::from_white_alpha(110)) } else { anh }).paint_at(ui, o_icon);
    // ✕ ở mép phải, chỉ hiện khi rê / focus dòng
    let o_x = Rect::from_center_size(egui::pos2(r.right() - 8.0 - RONG_X / 2.0, r.center().y), egui::vec2(RONG_X, RONG_X));
    let px = ui.interact(o_x, ph.id.with("xoa"), Sense::click());
    px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {ten_day_du} khỏi lịch sử")));
    // Cột tình trạng và cột thời gian
    let x_tt = (r.right() - khung(354.0)).max(r.left() + khung(200.0));
    let rong_tt = khung(RONG_TINH_CD).min((r.right() - khung(134.0) - x_tt).max(60.0));
    let luc = gan_day::thoi_gian_tuong_doi(m.luc, bay_gio);
    let g_luc = p.layout_no_wrap(luc, rh::chu(12.5), mo(cd::CHU_PHU));
    let x_luc = r.right() - khung(40.0) - g_luc.size().x;
    let y_luc = r.center().y - g_luc.size().y / 2.0;
    p.galley(egui::pos2(x_luc, y_luc), g_luc, Color32::PLACEHOLDER);
    let tt = m.tinh.chu.trim();
    if d.mat {
        let g = rh::cat(&p, "Không còn trên máy", rh::chu(12.5), mo(cd::CHU_PHU), rong_tt, false);
        p.galley(egui::pos2(x_tt, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    } else {
        match trang_thai_dong(&m.tinh) {
            KieuTinh::Xong => {
                let (c, k) = (egui::pos2(x_tt + 5.0, r.center().y), 1.0);
                p.add(egui::Shape::line(vec![c + egui::vec2(-4.0, 0.5) * k, c + egui::vec2(-1.2, 3.4) * k, c + egui::vec2(4.2, -3.2) * k], Stroke::new(1.8, cd::XANH_TICK)));
                let g = rh::cat(&p, tt, rh::chu(12.5), cd::CHU_TT, (rong_tt - 16.0).max(40.0), false);
                p.galley(egui::pos2(x_tt + 16.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            }
            KieuTinh::TienDo { ty_le, loi } => {
                let g = rh::cat(&p, tt, rh::chu(12.5), cd::CHU_TT, rong_tt, false);
                p.galley(egui::pos2(x_tt, r.center().y - khung(7.0) - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                let thanh = Rect::from_min_size(egui::pos2(x_tt, r.center().y + khung(7.0)), egui::vec2(rong_tt, 3.0));
                p.rect_filled(thanh, 1.5, cd::KE);
                p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2(thanh.width() * ty_le, 3.0)), 1.5, if loi { cd::CAM_BAR } else { cd::XANH_BAR });
            }
            KieuTinh::Chu => {
                let g = rh::cat(&p, tt, rh::chu(12.5), cd::CHU_TT, rong_tt, false);
                p.galley(egui::pos2(x_tt, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            }
        }
    }
    // Tên + đường dẫn
    let x = r.left() + 40.0;
    let rong_chu = (x_tt - 12.0 - x).max(60.0);
    let mau_ten = mo(cd::CHU);
    let ten = rh::cat(&p, &ten_day_du, rh::dam(13.5), mau_ten, rong_chu, false);
    let duong = rh::cat(&p, &m.duong_dan, rh::chu(12.0), mo(cd::CHU_PHU), rong_chu, true);
    let h_ten = ten.size().y;
    let y_ten = r.center().y - (h_ten + 1.0 + duong.size().y) / 2.0;
    p.galley(egui::pos2(x, y_ten), ten, mau_ten);
    p.galley(egui::pos2(x, y_ten + h_ten + 1.0), duong, Color32::PLACEHOLDER);
    if ph.hovered() || ph.has_focus() || px.hovered() || px.has_focus() {
        if px.hovered() {
            p.circle_filled(o_x.center(), RONG_X / 2.0, cd::KE);
        }
        let net = Stroke::new(1.5, if px.hovered() { cd::CHU } else { cd::CHU_PHU });
        let (c, k) = (o_x.center(), 4.0);
        p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
        p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
    }
    if ph.has_focus() {
        p.rect_stroke(r, 0.0, Stroke::new(2.0, rh::XANH), StrokeKind::Inside);
    }
    if px.on_hover_text("Bỏ khỏi lịch sử").clicked() {
        Some(Viec::Xoa(d.i))
    } else if d.mat {
        ph.on_hover_text("Không còn trên máy");
        None
    } else if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
        Some(Viec::Mo(d.i))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(chu: &str, xong: u32, tong: u32, loi: bool) -> TinhTrang {
        TinhTrang { chu: chu.into(), xong, tong, loi }
    }

    #[test]
    fn trang_thai_dong_xong_tien_do_chu_va_bien() {
        assert_eq!(trang_thai_dong(&t("18 file", 0, 0, false)), KieuTinh::Chu, "tong = 0: chỉ chữ");
        assert_eq!(trang_thai_dong(&t("", 64, 64, false)), KieuTinh::Xong);
        assert_eq!(trang_thai_dong(&t("", 9, 3, false)), KieuTinh::Xong, "xong > tong vẫn là xong");
        assert_eq!(trang_thai_dong(&t("", 5, 7, false)), KieuTinh::TienDo { ty_le: 5.0 / 7.0, loi: false });
        assert_eq!(trang_thai_dong(&t("", 5, 7, true)), KieuTinh::TienDo { ty_le: 5.0 / 7.0, loi: true });
        assert_eq!(trang_thai_dong(&t("", 7, 7, true)), KieuTinh::TienDo { ty_le: 1.0, loi: true }, "xong hết mà có lỗi: vẫn vẽ thanh cam");
        assert_eq!(trang_thai_dong(&t("", 0, 4, false)), KieuTinh::TienDo { ty_le: 0.0, loi: false });
    }

    #[test]
    fn bo_loc_chi_khi_co_ca_hai_loai_va_ve_tat_ca_khi_loai_rong() {
        assert!(can_bo_loc(3, 2));
        assert!(!can_bo_loc(3, 0) && !can_bo_loc(0, 2) && !can_bo_loc(0, 0));
        assert_eq!(loc_hieu_luc(Loc::File, 4, 3), Loc::File);
        assert_eq!(loc_hieu_luc(Loc::ThuMuc, 4, 3), Loc::ThuMuc);
        assert_eq!(loc_hieu_luc(Loc::File, 4, 0), Loc::TatCa, "nhớ File mà không còn file");
        assert_eq!(loc_hieu_luc(Loc::ThuMuc, 0, 3), Loc::TatCa);
        assert_eq!(loc_hieu_luc(Loc::File, 0, 0), Loc::TatCa);
        assert_eq!(loc_hieu_luc(Loc::TatCa, 4, 3), Loc::TatCa);
    }
}
