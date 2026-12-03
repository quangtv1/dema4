//! Hộp Thực hiện ở mẫu Red Hat Console: chọn nơi lưu + tóm tắt việc sắp làm (xác nhận), hộp chặn khi còn trang Nghi và
//! hộp "Đang kiểm tra…". Vẽ bằng hộp chung `giao_dien::hop_thuc_hien`; lựa chọn trả về như hộp Cổ điển nên phần còn lại
//! của luồng (kiểm Nghi → xác nhận → chạy) không đổi.

use eframe::egui::{self, RichText, Sense, Stroke};

use super::{CheDoLuu, Chon, ChonChua, ConNghi, HoiThucHien, YeuCauDuyet};
use crate::giao_dien::chu_de;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

/// Thẻ chọn cách lưu: bo 12, tên đậm + mô tả; đang chọn viền + nền màu nhấn (Ghi đè: đỏ nhạt). Bấm cả thẻ để chọn.
/// `doi` = thêm liên kết "Đổi…" bên phải. `true` khi bấm "Đổi…".
fn the_luu(ui: &mut egui::Ui, luu: &mut CheDoLuu, gia_tri: CheDoLuu, mo_ta: &str, doi: bool) -> bool {
    let sac = chu_de::nhan(ui.ctx());
    let do_nguy = gia_tri == CheDoLuu::GhiDe;
    let rong = ui.available_width();
    let on = *luu == gia_tri;
    let p = ui.painter().clone();
    let g_ten = p.layout_no_wrap(gia_tri.ten().to_owned(), rh::chu(13.5), rh::CHU);
    let g_doi = doi.then(|| p.layout_no_wrap("Đổi…".to_owned(), rh::chu(13.0), sac.chinh));
    let rong_doi = g_doi.as_ref().map_or(0.0, |g| g.size().x + 10.0);
    let mau_mo_ta = if do_nguy { rh::DO } else { rh::CHU_PHU };
    let mut job = egui::text::LayoutJob::simple_singleline(mo_ta.to_owned(), rh::chu(12.5), mau_mo_ta);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rong - 14.0 - 22.0 - 14.0 - rong_doi).max(10.0));
    let g_mo_ta = p.layout_job(job);
    let cao = 10.0 + g_ten.size().y + 2.0 + g_mo_ta.size().y + 10.0;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, gia_tri.ten()));
    let (vien, nen) = match (on, do_nguy) {
        (true, true) => (rh::DO, egui::Color32::from_rgb(0xfc, 0xe3, 0xe3)),
        (true, false) => (sac.chinh, sac.nhat),
        (false, _) => (if ph.hovered() { rh::CHU_MO } else { rh::VIEN }, egui::Color32::WHITE),
    };
    p.rect(r, 12.0, nen, Stroke::new(if on { 1.5 } else { 1.0 }, vien), egui::StrokeKind::Inside);
    // Vòng chọn 16 bên trái
    let tam = egui::pos2(r.left() + 14.0 + 8.0, r.top() + 10.0 + g_ten.size().y / 2.0);
    p.circle_filled(tam, 8.0, egui::Color32::WHITE);
    p.circle_stroke(tam, 7.5, Stroke::new(1.0, if on { vien } else { rh::CHU_MO }));
    if on {
        p.circle_filled(tam, 4.5, vien);
    }
    let x = r.left() + 14.0 + 16.0 + 8.0;
    p.galley(egui::pos2(x, r.top() + 10.0), g_ten.clone(), rh::CHU);
    p.galley(egui::pos2(x, r.top() + 10.0 + g_ten.size().y + 2.0), g_mo_ta, mau_mo_ta);
    let mut bam_doi = false;
    if let Some(g) = g_doi {
        let o = egui::Rect::from_min_size(egui::pos2(r.right() - 14.0 - g.size().x, r.top() + 10.0 + (g_ten.size().y - g.size().y) / 2.0), g.size());
        let pd = ui.interact(o, ui.scope_id().with(("xg_doi_thu_muc_rh", gia_tri.ten())), Sense::click());
        pd.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Đổi…"));
        let pd = pd.on_hover_text("Chọn thư mục kết quả khác").on_hover_cursor(egui::CursorIcon::PointingHand);
        p.galley(o.min, g, sac.chinh);
        if pd.hovered() {
            p.hline(o.x_range(), o.bottom() - 1.0, Stroke::new(1.0, sac.chinh));
        }
        bam_doi = pd.clicked();
    }
    if ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ph.clicked() && !bam_doi {
        *luu = gia_tri;
    }
    bam_doi
}

/// Nút chọn một trong nhiều (radio) kiểu Red Hat: vòng 16 + chữ.
fn o_chon(ui: &mut egui::Ui, dang: bool, nhan: &str) -> egui::Response {
    let xanh = chu_de::nhan(ui.ctx()).chinh;
    let g = ui.painter().layout_no_wrap(nhan.to_owned(), rh::chu(13.5), rh::CHU);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(16.0 + 8.0 + g.size().x, chu_de::khung(22.0)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, dang, nhan));
    let p = ui.painter();
    let tam = egui::pos2(r.left() + 8.0, r.center().y);
    p.circle_filled(tam, 8.0, egui::Color32::WHITE);
    p.circle_stroke(tam, 7.5, Stroke::new(1.0, if dang { xanh } else { rh::CHU_MO }));
    if dang {
        p.circle_filled(tam, 4.5, xanh);
    }
    p.galley(egui::pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, rh::CHU);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Hộp xác nhận Thực hiện: nơi lưu (3 thẻ), phạm vi xử lý (khi có cả file có sửa lẫn không sửa), tóm tắt, Nhớ lựa chọn.
/// Enter = Thực hiện, Esc / ✕ = Huỷ.
pub(super) fn ve_hop_thuc_hien_rh(ctx: &egui::Context, h: &mut HoiThucHien, thu_muc_ra: &str, ten_goc: &str, so_vung: usize) -> Chon {
    let (n, m, k) = (h.so_tick(), h.sua.len(), h.khong_sua.len());
    let so = so_nguyen(h.viec().len());
    let nhan_chinh = if h.ghi_de { format!("Ghi đè & thực hiện ({so})") } else { format!("Thực hiện ({so})") };
    let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi(&nhan_chinh, if h.ghi_de { KieuNutHop::Do } else { KieuNutHop::Chinh }).icon("chay_net")];
    let mut luu = h.che_do();
    let mut doi_thu_muc = false;
    let co_ca_hai = h.co_ca_hai();
    let (mut tat_ca, mut nho) = (h.tat_ca, h.nho);
    let kq = ht::hop(
        ctx,
        "xg_thuc_hien_rh",
        "Thực hiện Xóa ghim",
        |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(RichText::new("Lưu kết quả").font(rh::dam(13.5)).color(rh::CHU));
                doi_thu_muc = the_luu(ui, &mut luu, CheDoLuu::ThuMucRieng, thu_muc_ra, true);
                the_luu(ui, &mut luu, CheDoLuu::CanhFileGoc, &format!("Ghi {ten_goc}_xoaghim.pdf cạnh từng file gốc"), false);
                the_luu(ui, &mut luu, CheDoLuu::GhiDe, "Thay thẳng file nguồn, không hoàn tác được", false);
            });
            if luu == CheDoLuu::GhiDe {
                ht::bao(ui, KieuBao::Do, "*Không hoàn tác được* — nên sao lưu thư mục nguồn trước.");
            }
            if co_ca_hai {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    ui.label(RichText::new("Xử lý").font(rh::dam(13.5)).color(rh::CHU));
                    if o_chon(ui, !tat_ca, &format!("Chỉ file có sửa ({})", so_nguyen(m))).clicked() {
                        tat_ca = false;
                    }
                    if o_chon(ui, tat_ca, &format!("Tất cả file đã tick ({})", so_nguyen(n))).clicked() {
                        tat_ca = true;
                    }
                });
            }
            let noi_luu = match luu {
                CheDoLuu::ThuMucRieng => format!("*{thu_muc_ra}*"),
                CheDoLuu::CanhFileGoc => "Cùng thư mục với từng file gốc".to_string(),
                CheDoLuu::GhiDe => "*Ghi đè lên file gốc*".to_string(),
            };
            ht::kv(
                ui,
                &[
                    ("File", format!("*{}* file đã tick · *{}* có chỉnh sửa · *{}* không sửa", so_nguyen(n), so_nguyen(m), so_nguyen(k))),
                    ("Vùng xoá", format!("*{}* vùng chung", so_nguyen(so_vung))),
                    ("Lưu vào", noi_luu),
                ],
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                rh::cong_tac(ui, &mut nho, "Nhớ lựa chọn này");
                ui.label(RichText::new("Nhớ lựa chọn này (chỉ chọn sẵn lần sau, hộp vẫn hiện)").font(rh::chu(13.0)).color(rh::CHU_PHU));
            });
        },
        "",
        &nut,
    );
    h.dat_che_do(luu);
    h.tat_ca = tat_ca;
    h.nho = nho;
    if doi_thu_muc {
        return Chon::DoiThuMuc;
    }
    match kq {
        Some(KetQuaHop::Nut(1)) => Chon::Ok,
        Some(_) => Chon::Huy,
        None if ctx.input(|i| i.key_pressed(egui::Key::Enter)) => Chon::Ok,
        None => Chon::DangMo,
    }
}

/// Hộp "Chưa thực hiện được": còn trang Nghi trắng / Nghi xoay chưa duyệt trong file đã tick.
pub(super) fn ve_hop_chua_rh(ctx: &egui::Context, c: ConNghi) -> ChonChua {
    let mut con = Vec::new();
    if c.trang > 0 {
        con.push(format!("*{}* trang *Nghi trắng*", so_nguyen(c.trang)));
    }
    if c.xoay > 0 {
        con.push(format!("*{}* trang *Nghi xoay*", so_nguyen(c.xoay)));
    }
    let noi_dung = format!("Còn {} chưa duyệt. Duyệt hết (Nghi trắng: Enter / B / C · Nghi xoay: Xoay thử → Đúng rồi, tiếp) rồi bấm Thực hiện lại.", con.join(" và "));
    let mut ds = vec![(NutHop::moi("Đóng", KieuNutHop::Vien), ChonChua::Dong)];
    if c.xoay > 0 {
        ds.push((NutHop::moi("Duyệt Nghi xoay", KieuNutHop::Vien), ChonChua::Duyet(YeuCauDuyet::NghiXoay)));
    }
    if c.trang > 0 {
        ds.push((NutHop::moi("Duyệt Nghi trắng", KieuNutHop::Chinh), ChonChua::Duyet(YeuCauDuyet::NghiTrang)));
    }
    let nut: Vec<NutHop> = ds.iter().map(|d| d.0).collect();
    match ht::hop(ctx, "xg_chua_thuc_hien_rh", "Chưa thực hiện được", |ui| ht::bao(ui, KieuBao::Vang, &noi_dung), "", &nut) {
        Some(KetQuaHop::Nut(i)) => ds[i].1,
        Some(KetQuaHop::Dong) => ChonChua::Dong,
        None => ChonChua::DangMo,
    }
}

/// Hộp "Đang kiểm tra…" trong lúc đọc trang Nghi ở luồng nền. `true` khi người dùng đóng (huỷ lượt bấm).
pub(super) fn hop_kiem_nghi_rh(ctx: &egui::Context) -> bool {
    ht::hop(ctx, "xg_kiem_nghi_rh", "Đang kiểm tra…", |ui| ht::doan(ui, "Đang kiểm tra các trang *Nghi trắng* / *Nghi xoay* của file đã tick…"), "", &[]).is_some()
}
