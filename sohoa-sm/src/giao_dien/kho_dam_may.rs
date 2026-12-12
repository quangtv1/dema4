//! Kho đám mây dùng chung (RustFS / MinIO, Amazon S3, Google Cloud Storage): hộp đăng nhập kho và hộp duyệt kho (chọn thư
//! mục nguồn, xem, chọn nơi lưu), menu chọn kho. Bóc tách, Scan Canon và Cấu hình cùng dùng; khung hộp theo hai mẫu giao diện.

use eframe::egui;

use crate::chung::luu_tru_s3::bi_mat::KhoBiMat;
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, TrangThaiKhoa, ViTriKho};
use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;

pub(crate) mod dang_nhap;
pub(crate) mod duyet;
mod khung;
pub(crate) mod mo_hinh;
pub(crate) mod sheet;
pub(crate) mod thu_muc_drive;

/// Việc người dùng chọn trong menu nơi lưu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LuaChonNoi {
    /// Mục đầu menu (vd "Ổ cứng", "Về mặc định").
    MucDau,
    /// Kho mã này.
    Kho(String),
    /// "+ Đăng nhập kho…".
    DangNhap,
}

/// Menu thả từ `nut`: mục đầu tuỳ chọn (`muc_dau` = chữ, `dau_dang_chon` = đang chọn), các kho đã đăng nhập (kho mã
/// `ma_dang_chon` đánh dấu, kèm trạng thái khoá và link "Quên khoá" khi rê chuột), "+ Đăng nhập kho…". Chọn xong menu tự
/// đóng. Chọn kho chưa có khoá vẫn trả `Kho(ma)`: nơi gọi mở hộp "Kết nối" (`mo_hop_cho_kho`).
pub(crate) fn menu_noi_luu(nut: &egui::Response, muc_dau: Option<(&str, bool)>, ds: &[KhoDangNhap], ma_dang_chon: Option<&str>, bm: &dyn KhoBiMat) -> Option<LuaChonNoi> {
    let mut kq = None;
    egui::Popup::menu(nut).show(|ui| {
        loi_quen_khoa_cho_hien(ui);
        if let Some((chu, chon)) = muc_dau {
            if ui.add(egui::Button::selectable(chon, chu)).clicked() {
                kq = Some(LuaChonNoi::MucDau);
            }
            if !ds.is_empty() {
                ui.separator();
            }
        }
        if let Some(ma) = danh_sach_menu_kho(ui, ds, ma_dang_chon, true, bm) {
            kq = Some(LuaChonNoi::Kho(ma));
        }
        ui.separator();
        if ui.button("+ Đăng nhập kho…").clicked() {
            kq = Some(LuaChonNoi::DangNhap);
        }
    });
    kq
}

fn id_loi_quen_khoa() -> egui::Id {
    egui::Id::NULL.with("kho_dam_may_loi_quen_khoa")
}

/// Lần "Quên khoá" trước ở menu bị lỗi: hiện lỗi đỏ đầu menu lần mở sau cho tới khi quên được.
fn loi_quen_khoa_cho_hien(ui: &mut egui::Ui) {
    if let Some(l) = ui.ctx().data(|d| d.get_temp::<String>(id_loi_quen_khoa())) {
        ui.add(egui::Label::new(egui::RichText::new(l).color(crate::giao_dien::chu_de::DO)).wrap());
    }
}

/// Các kho trong menu, chia nhóm theo loại (tiêu đề nhóm nhỏ: "RustFS / MinIO", "Amazon S3", "Google Cloud"). Trả mã
/// kho vừa bấm.
pub(crate) fn danh_sach_menu_kho(ui: &mut egui::Ui, ds: &[KhoDangNhap], ma_dang_chon: Option<&str>, bat: bool, bm: &dyn KhoBiMat) -> Option<String> {
    let mut chon = None;
    for (i, (loai, nhom)) in kdn::nhom_theo_loai(ds).into_iter().enumerate() {
        if i > 0 {
            ui.add_space(4.0);
        }
        ui.label(egui::RichText::new(kdn::ten_loai_ngan(loai)).size(crate::giao_dien::chu_de::co(11.0)).color(ui.visuals().weak_text_color()));
        for k in nhom {
            if dong_menu_kho(ui, k, ma_dang_chon == Some(k.ma.as_str()), bat, bm) {
                chon = Some(k.ma.clone());
            }
        }
    }
    chon
}

/// Một dòng kho trong menu: biểu tượng loại + tên, dòng phụ nhỏ "máy chủ · …7XQ2 · trạng thái khoá" ("Đã lưu khoá" /
/// "Chưa lưu khoá" / "Đã kết nối (phiên này)"). Bấm = dùng kho (trả `true`). Có khoá thì rê chuột hiện link "Quên khoá"
/// (xoá khoá, giữ kho). `bat` = false: dòng bị khoá.
pub(crate) fn dong_menu_kho(ui: &mut egui::Ui, k: &KhoDangNhap, dang_chon: bool, bat: bool, bm: &dyn KhoBiMat) -> bool {
    let (tt, goi_y) = kdn::trang_thai_va_goi_y(bm, k);
    let mut dung = false;
    ui.horizontal(|ui| {
        let re = ui.rect_contains_pointer(ui.max_rect());
        if o_kho_menu(ui, k, dang_chon, bat, tt, goi_y.as_deref()).clicked() {
            dung = true;
        }
        if tt.co() && re && bat && ui.link("Quên khoá").on_hover_text("Xoá khoá đã lưu của kho này (kho vẫn còn)").clicked() {
            match kdn::xoa_khoa(bm, k) {
                Ok(()) => ui.ctx().data_mut(|d| {
                    d.remove::<String>(id_loi_quen_khoa());
                }),
                Err(e) => ui.ctx().data_mut(|d| {
                    d.insert_temp(id_loi_quen_khoa(), format!("Không xoá được khoá của {}: {e}", k.ten));
                }),
            }
        }
    });
    dung
}

/// Màu chữ của trạng thái khoá.
pub(crate) fn mau_trang_thai(tt: TrangThaiKhoa) -> egui::Color32 {
    if tt.co() { crate::giao_dien::chu_de::XANH_LA } else { crate::giao_dien::chu_de::DO }
}

/// Ô bấm hai dòng của một kho trong menu (vẽ tay): nền chọn / rê theo kiểu của giao diện đang dùng, tên trợ năng là tên kho.
fn o_kho_menu(ui: &mut egui::Ui, k: &KhoDangNhap, dang_chon: bool, bat: bool, tt: TrangThaiKhoa, goi_y: Option<&str>) -> egui::Response {
    use crate::giao_dien::chu_de::co;
    const TOI_DA: f32 = 340.0;
    let vis = ui.visuals().clone();
    let mau_ten = if dang_chon { vis.selection.stroke.color } else { vis.text_color() };
    let pt = ui.painter().clone();
    let (le, khe, rong_bt) = (6.0, 6.0, 18.0);
    let mut ten = egui::text::LayoutJob::simple_singleline(k.ten.clone(), egui::FontId::proportional(co(13.0)), mau_ten);
    ten.wrap = egui::text::TextWrapping::truncate_at_width(TOI_DA);
    let g_ten = pt.layout_job(ten);
    let mut phu = egui::text::LayoutJob::default();
    let font_phu = egui::FontId::proportional(co(11.0));
    let mo_ta = k.mo_ta_ngan(goi_y);
    if !mo_ta.is_empty() {
        phu.append(&format!("{mo_ta} · "), 0.0, egui::TextFormat::simple(font_phu.clone(), vis.weak_text_color()));
    }
    phu.append(tt.nhan(), 0.0, egui::TextFormat::simple(font_phu, mau_trang_thai(tt)));
    phu.wrap = egui::text::TextWrapping::truncate_at_width(TOI_DA);
    let g_phu = pt.layout_job(phu);
    let rong = (le + rong_bt + khe + g_ten.size().x.max(g_phu.size().x) + le).max(ui.available_width().min(TOI_DA));
    let cao = g_ten.size().y + g_phu.size().y + 8.0;
    let (o, r) = ui.allocate_exact_size(egui::vec2(rong, cao), if bat { egui::Sense::click() } else { egui::Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, dang_chon, k.ten.as_str()));
    if ui.is_rect_visible(o) {
        let mo = if bat { 1.0 } else { 0.5 };
        if dang_chon {
            pt.rect_filled(o, vis.widgets.hovered.corner_radius, vis.selection.bg_fill);
        } else if bat && r.hovered() {
            pt.rect_filled(o, vis.widgets.hovered.corner_radius, vis.widgets.hovered.weak_bg_fill);
        }
        let y0 = o.top() + 4.0;
        ve_bieu_tuong(&pt, egui::pos2(o.left() + le + rong_bt / 2.0, y0 + g_ten.size().y / 2.0 + 1.0), k.loai, mau_ten.gamma_multiply(0.85 * mo), 0.7);
        let x = o.left() + le + rong_bt + khe;
        let h_ten = g_ten.size().y;
        pt.galley_with_override_text_color(egui::pos2(x, y0), g_ten, mau_ten.gamma_multiply(mo));
        pt.galley(egui::pos2(x, y0 + h_ten), g_phu, egui::Color32::PLACEHOLDER);
    }
    r.on_hover_text(format!("{} · {}", k.ten_loai(), k.dia_chi_hien()))
}

/// Biểu tượng nét đơn giản (không phải logo thương hiệu) của loại kho, tâm `t`, màu `mau`, cỡ gốc khoảng 20 × 18 nhân
/// `ty_le`: máy chủ (RustFS / MinIO), thùng chứa (Amazon S3), đám mây (Google Cloud).
pub(crate) fn ve_bieu_tuong(p: &egui::Painter, t: egui::Pos2, loai: LoaiLuuTru, mau: egui::Color32, ty_le: f32) {
    let net = egui::Stroke::new((1.6 * ty_le).max(1.2), mau);
    let v = |x: f32, y: f32| t + egui::vec2(x, y) * ty_le;
    match loai {
        LoaiLuuTru::MinIo => {
            for dy in [-6.0, 5.0] {
                p.rect_stroke(egui::Rect::from_center_size(v(0.0, dy), egui::vec2(20.0, 9.0) * ty_le), 2.0 * ty_le, net, egui::StrokeKind::Inside);
                p.circle_filled(v(-6.0, dy), 1.4 * ty_le, mau);
            }
        }
        LoaiLuuTru::S3 => {
            let elip: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let g = i as f32 / 24.0 * std::f32::consts::TAU;
                    v(9.0 * g.cos(), -6.0 + 3.0 * g.sin())
                })
                .collect();
            p.add(egui::Shape::line(elip, net));
            p.add(egui::Shape::line(vec![v(-9.0, -6.0), v(-7.0, 9.0), v(7.0, 9.0), v(9.0, -6.0)], net));
        }
        _ => {
            for (x, y, r) in [(-6.0, 2.0, 5.0), (-0.5, -2.0, 6.5), (6.0, 2.0, 5.0)] {
                p.circle_filled(v(x, y), r * ty_le, mau);
            }
            p.rect_filled(egui::Rect::from_min_max(v(-6.0, 1.0), v(6.0, 7.0)), 0.0, mau);
        }
    }
}

/// Ô vuông `canh` chứa biểu tượng loại kho (để đặt cạnh chữ trong dòng).
pub(crate) fn bieu_tuong_kho(ui: &mut egui::Ui, loai: LoaiLuuTru, mau: egui::Color32, canh: f32) -> egui::Response {
    let (o, r) = ui.allocate_exact_size(egui::vec2(canh, canh), egui::Sense::hover());
    if ui.is_rect_visible(o) {
        ve_bieu_tuong(ui.painter(), o.center(), loai, mau, canh / 24.0);
    }
    r
}

/// Hộp mở khi chọn kho `ma`: kho còn khoá thì hộp chọn nơi lưu (vào đúng `vi_tri` lần trước), chưa có khoá thì hộp "Kết nối"
/// điền sẵn thay vì báo lỗi. Kho không còn trong `ds`: `None`.
pub(crate) enum HopChoKho {
    NoiLuu(duyet::HopDuyet),
    KetNoi(dang_nhap::HopDangNhap),
}

pub(crate) fn mo_hop_cho_kho(bm: &dyn KhoBiMat, ds: &[KhoDangNhap], ma: &str, vi_tri: Option<ViTriKho>) -> Option<HopChoKho> {
    let kho = ds.iter().find(|k| k.ma == ma)?;
    if kdn::trang_thai_khoa(bm, kho).co() {
        mo_hop_noi_luu(bm, ds, ma, vi_tri).map(HopChoKho::NoiLuu)
    } else {
        Some(HopChoKho::KetNoi(dang_nhap::HopDangNhap::ket_noi(kho, bm)))
    }
}

/// Mở hộp "Chọn nơi lưu" cho kho mã `ma` trong `ds`, vào đúng `vi_tri` đã lưu lần trước (nếu có). Kho không còn: `None`.
pub(crate) fn mo_hop_noi_luu(bm: &dyn KhoBiMat, ds: &[KhoDangNhap], ma: &str, vi_tri: Option<ViTriKho>) -> Option<duyet::HopDuyet> {
    let kho = ds.iter().find(|k| k.ma == ma)?.clone();
    let khoa = kdn::doc_khoa(bm, &kho);
    Some(duyet::HopDuyet::moi_noi_luu(kho, khoa, vi_tri))
}

const KHOA_O_CUNG: &str = "o_cung";
const KHOA_KHO: &str = "kho:";
const KHOA_KHO_MAT: &str = "kho_mat";
const KHOA_DANG_NHAP: &str = "dang_nhap";

/// Các mục của ô chọn "Lưu vào" (Ổ cứng, các kho đã đăng nhập, "+ Đăng nhập kho…") và khoá mục đang chọn. `kho_ma` là kho
/// đang là nơi lưu (bỏ qua khi `la_o_cung`); kho đã đăng xuất thì thêm một mục "Kho đã đăng xuất" để ô còn hiện đúng.
/// Dùng với `o_dieu_khien::combo` rồi đổi kết quả bằng `lua_chon_tu_khoa`.
pub(crate) fn muc_noi_luu(ds: &[KhoDangNhap], la_o_cung: bool, kho_ma: &str, bm: &dyn KhoBiMat) -> (String, Vec<(String, String)>) {
    let con = ds.iter().any(|k| k.ma == kho_ma);
    let hien = match (la_o_cung, con) {
        (true, _) => KHOA_O_CUNG.to_string(),
        (false, true) => format!("{KHOA_KHO}{kho_ma}"),
        (false, false) => KHOA_KHO_MAT.to_string(),
    };
    let mut muc: Vec<(String, String)> = vec![(KHOA_O_CUNG.into(), "Ổ cứng".into())];
    // Kho theo nhóm loại (cùng thứ tự với menu và danh sách kho)
    let theo_nhom = kdn::nhom_theo_loai(ds).into_iter().flat_map(|(_, nhom)| nhom);
    muc.extend(theo_nhom.map(|k| (format!("{KHOA_KHO}{}", k.ma), if kdn::trang_thai_khoa(bm, k).co() { k.ten.clone() } else { format!("{} · chưa lưu khoá", k.ten) })));
    if hien == KHOA_KHO_MAT {
        muc.push((KHOA_KHO_MAT.into(), "Kho đã đăng xuất".into()));
    }
    muc.push((KHOA_DANG_NHAP.into(), "+ Đăng nhập kho…".into()));
    (hien, muc)
}

/// Việc ứng với mục vừa chọn ở ô `muc_noi_luu`; mục "Kho đã đăng xuất" không làm gì.
pub(crate) fn lua_chon_tu_khoa(khoa: &str) -> Option<LuaChonNoi> {
    match khoa {
        KHOA_O_CUNG => Some(LuaChonNoi::MucDau),
        KHOA_DANG_NHAP => Some(LuaChonNoi::DangNhap),
        k => k.strip_prefix(KHOA_KHO).map(|ma| LuaChonNoi::Kho(ma.to_string())),
    }
}

/// Popup xác nhận xoá dùng chung các bảng Kho đám mây (kho, mô hình, Google Sheet). `Some(true)` = Xoá,
/// `Some(false)` = Huỷ / đóng, `None` = còn mở.
pub(crate) fn xac_nhan_xoa(ctx: &eframe::egui::Context, tieu_de: &str, cau: &str) -> Option<bool> {
    use khung::{NutKho, Viec};
    let viec = khung::hop(ctx, "kho_xac_nhan_xoa", tieu_de, |ui, rh| khung::ghi_chu(ui, rh, cau, khung::mau_loi(rh)), "", &[NutKho::phu("Huỷ"), NutKho::chinh("Xoá", true)])?;
    Some(matches!(viec, Viec::Nut(1)))
}
