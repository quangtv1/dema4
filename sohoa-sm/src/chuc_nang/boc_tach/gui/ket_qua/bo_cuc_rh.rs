//! Tab Kết quả bóc ở mẫu Red Hat Console: cột file | PDF | các trường của file, bảng "Kết quả bóc" ở đáy, mỗi khối một
//! tấm trắng bo góc cách nhau `khe`. Việc xử lý giống bản Cổ điển (`ve` / `chi_tiet`); chỉ phần vẽ khung và nút khác.

use std::collections::BTreeMap;

use eframe::egui::{self, Color32, Margin, Rect, RichText, Sense, Stroke};

use super::GOI_Y_LUU;
use super::{ap_dung_viec, bang_day, chu_trang_thai, chuan_bi_sua, cao_dong_bang, form, sidebar, VietThanh, RONG_GON};
use crate::chuc_nang::boc_tach::gui::kieu_red_hat::{kieu_o, the};
use crate::chuc_nang::boc_tach::gui::ManBocTach;
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::bang_kieu::BangKieu;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::chu_de;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh::{self, KieuNut};

/// Khung tab Kết quả bóc: bảng đáy, cột file ở trái (kéo rộng / hẹp, thu gọn thành dải), rồi PDF và các trường.
pub(crate) fn ve_rh(m: &mut ManBocTach, ui: &mut egui::Ui, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, bk: &BangKieu, sp: egui::Vec2) {
    let Some(loai) = m.loai_chon().cloned() else { return };
    let hien = m.hien();
    if m.kq.i_xem >= m.files.len() {
        m.kq.i_xem = 0;
    }
    let khe = bk.khe;
    // Nguồn đọc thẳng qua URL: không có PDF trên máy để xem — chỉ bảng kết quả, chiếm cả vùng
    if m.nguon_url() || m.kq.co_bang == super::CoBang::Day {
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            the(ui, bk, Margin::ZERO, true, |ui| {
                ui.spacing_mut().item_spacing = sp;
                bang_day(m, ui, &loai, &hien, cfg);
            });
        });
        m.kq.cuon_toi = false;
        return;
    }
    // `khe` nằm trong panel nên mép kéo rơi đúng vào khe giữa hai khối
    // Giữa: mặc định chia đôi vùng Kết quả; kéo mép trên để mở rộng / thu hẹp (chừa tối thiểu 120 cho PDF và trường)
    let tong = ui.available_height();
    let nua = (tong / 2.0).max(60.0 + khe);
    let khung_duoi = egui::Frame::new().inner_margin(Margin { top: khe as i8, ..Margin::ZERO });
    let mut p = egui::Panel::bottom("bt_kq_bang_rh_doi").show_separator_line(false).frame(khung_duoi).resizable(m.kq.co_bang != super::CoBang::Gon).size_range(60.0 + khe..=(tong - 120.0).max(60.0 + khe)).default_size(nua);
    if m.kq.co_bang == super::CoBang::Gon {
        p = p.exact_size(cao_dong_bang() + 1.0 + khe);
    } else if std::mem::take(&mut m.kq.ve_giua) {
        p = p.exact_size(nua);
    }
    p.show(ui, |ui| {
        the(ui, bk, Margin::ZERO, true, |ui| {
            ui.spacing_mut().item_spacing = sp;
            bang_day(m, ui, &loai, &hien, cfg);
        });
    });
    let khung_trai = egui::Frame::new().inner_margin(Margin { right: khe as i8, ..Margin::ZERO });
    let trai = if m.kq.gon_trai {
        egui::Panel::left("bt_kq_trai_gon_rh").resizable(false).exact_size(RONG_GON + khe)
    } else {
        egui::Panel::left("bt_kq_trai_rh").resizable(true).default_size(chu_de::khung(300.0) + khe).size_range(200.0 + khe..=520.0 + khe)
    };
    trai.show_separator_line(false).frame(khung_trai).show(ui, |ui| {
        the(ui, bk, Margin::ZERO, true, |ui| {
            ui.spacing_mut().item_spacing = sp;
            sidebar(m, ui, &loai, &hien, chu_de::khung(36.0));
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| chi_tiet_rh(m, ui, &loai, cfg, khoa, bk, sp));
    m.kq.cuon_toi = false;
}

/// Nút icon có ô chọn: đang chọn thì nền và viền màu chức năng.
fn nut_chon(ui: &mut egui::Ui, icon: BieuTuong, ten: &str, chon: bool) -> egui::Response {
    let ph = bt::nut(ui, icon, ten, true);
    if chon {
        let mau = rh::mau_cn(ui.ctx(), rh::M_BOC);
        ui.painter().rect(ph.rect.shrink(1.0), 8.0, mau.n, Stroke::new(1.0, mau.m), egui::StrokeKind::Inside);
        bt::ve(ui.painter(), ph.rect.shrink(5.0), icon, rh::CHU);
    }
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, ten));
    ph
}

/// Chi tiết file: khối PDF (chuyển file, thu phóng, cách xem) và khối các trường (ReOCR, Lưu) cạnh nhau.
fn chi_tiet_rh(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, bk: &BangKieu, sp: egui::Vec2) {
    super::giu_file_dang_sua(m, ui.ctx(), loai);
    let i = m.kq.i_xem;
    let n_file = m.files.len();
    let Some(fp) = m.files.get(i).cloned() else { return };
    let (tt, doi) = chuan_bi_sua(m, loai, i);
    let khe = bk.khe;
    let mut viec = VietThanh { luu: false, ocr_lai: false, toi: None };
    let co_mo_hinh = m.mo_hinh_don(cfg, khoa).is_some();
    let ranh = m.chay.is_none() && m.kq.doc_lai.is_none();
    let dang_lai = m.kq.doc_lai.as_ref().is_some_and(|(j, _)| *j == i);
    let rong_toi_da = (ui.available_width() * 0.7).max(300.0);
    egui::Panel::right("bt_kq_form_rh")
        .show_separator_line(false)
        .resizable(true)
        .default_size(chu_de::khung(380.0) + khe)
        .size_range(260.0 + khe..=rong_toi_da + khe)
        .frame(egui::Frame::new().inner_margin(Margin { left: khe as i8, ..Margin::ZERO }))
        .show(ui, |ui| {
            the(ui, bk, Margin::ZERO, true, |ui| {
                ui.spacing_mut().item_spacing = sp;
                // Đầu khối: tiêu đề + ReOCR, Lưu
                // Cao bằng đầu bảng file (sidebar) và thanh công cụ PDF
                let (dau, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(36.0)), Sense::hover());
                ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
                let tieu_de = ui.painter().text(egui::pos2(dau.left() + 16.0, dau.center().y), egui::Align2::LEFT_CENTER, "Kết quả", rh::chu(13.0), rh::CHU);
                // A- A+: cỡ chữ và chiều cao ô giá trị theo tỉ lệ (mặc định 100%)
                {
                    use crate::chuc_nang::boc_tach::gui::{BUOC_CO_CHU, CO_CHU_LON, CO_CHU_NHO};
                    let co = if m.kq.co_chu == 0 { 100 } else { m.kq.co_chu };
                    let o = |x: f32, rong: f32| Rect::from_min_size(egui::pos2(x, dau.center().y - 11.0), egui::vec2(rong, 22.0));
                    let x0 = tieu_de.right() + 8.0;
                    let f = rh::chu(12.0);
                    if rh::nut(ui, o(x0, 26.0), ui.id().with("bt_kq_chu_nho"), "A-", None, f.clone(), KieuNut::Phang, co > CO_CHU_NHO).on_hover_text(format!("Thu nhỏ chữ và ô giá trị (đang {co}%)")).clicked() {
                        m.kq.co_chu = co.saturating_sub(BUOC_CO_CHU).max(CO_CHU_NHO);
                    }
                    if rh::nut(ui, o(x0 + 28.0, 26.0), ui.id().with("bt_kq_chu_to"), "A+", None, f, KieuNut::Phang, co < CO_CHU_LON).on_hover_text(format!("Phóng to chữ và ô giá trị (đang {co}%)")).clicked() {
                        m.kq.co_chu = (co + BUOC_CO_CHU).min(CO_CHU_LON);
                    }
                }
                let mut con = ui.new_child(egui::UiBuilder::new().max_rect(dau.shrink2(egui::vec2(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
                con.spacing_mut().item_spacing.x = 6.0;
                viec.luu = rh::nut_xep_co(&mut con, "Lưu", Some("luu"), if doi { KieuNut::Chinh } else { KieuNut::Vien }, doi, 26.0, 12.0).on_hover_text(GOI_Y_LUU).clicked();
                let goi_y_ocr = if dang_lai {
                    "Đang đọc lại file này"
                } else if !co_mo_hinh {
                    "Chọn mô hình đọc trước"
                } else if m.chay.is_some() {
                    "Đang chạy hàng loạt"
                } else if m.kq.doc_lai.is_some() {
                    "Đang đọc lại file khác"
                } else {
                    "Đọc lại file này bằng mô hình đang chọn; cập nhật bảng, chi tiết, Excel và Sheet (bỏ giá trị sửa tay chưa Lưu)"
                };
                viec.ocr_lai = rh::nut_xep_co(&mut con, if dang_lai { "Đang đọc…" } else { "ReOCR" }, Some("lam_moi"), KieuNut::Phang, ranh && co_mo_hinh, 26.0, 12.0).on_hover_text(goi_y_ocr).clicked();
                egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 8 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    kieu_o(ui, chu_de::khung(30.0));
                    form(m, ui, loai, &tt);
                });
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
        the(ui, bk, Margin::ZERO, true, |ui| {
            ui.spacing_mut().item_spacing = sp;
            let cao = chu_de::khung(36.0);
            let (tb, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
            ui.painter().hline(tb.x_range(), tb.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(tb.shrink2(egui::vec2(12.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            con.spacing_mut().item_spacing.x = 6.0;
            if bt::nut(&mut con, BieuTuong::TraiChevron, "File trước", i > 0).clicked() {
                viec.toi = Some(i - 1);
            }
            let o = con
                .scope(|ui| {
                    kieu_o(ui, chu_de::khung(30.0));
                    // Ô số thứ tự file không viền; bấm vào (đang gõ) mới hiện viền
                    let ph = ui.add(kh::o_so(&mut m.kq.o_so).frame(egui::Frame::NONE).font(rh::chu(13.0)).min_size(egui::vec2(0.0, chu_de::khung(30.0))).desired_width(chu_de::khung(48.0)).align(egui::Align2::CENTER_CENTER));
                    if ph.has_focus() {
                        ui.painter().rect_stroke(ph.rect, 6.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                    }
                    ph
                })
                .inner;
            if o.lost_focus() {
                match m.kq.o_so.trim().parse::<usize>() {
                    Ok(k) if (1..=n_file).contains(&k) => viec.toi = Some(k - 1),
                    _ => m.kq.o_so = (i + 1).to_string(),
                }
            }
            o.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Số thứ tự file"));
            con.label(RichText::new(format!("/ {}", so_nguyen(n_file))).font(rh::chu(13.0)).color(rh::CHU_PHU));
            if bt::nut(&mut con, BieuTuong::PhaiChevron, "File sau", i + 1 < n_file).clicked() {
                viec.toi = Some(i + 1);
            }
            con.add_space(8.0);
            // Phải: thu phóng và cách xem; còn lại là tên file · trạng thái
            let rong_phai = chu_de::khung(48.0) + 3.0 * 32.0 + chu_de::khung(56.0) + 24.0;
            let (tt_chu, tt_mau) = chu_trang_thai(m, i, &tt);
            let dinh_dang = |mau: Color32| egui::TextFormat { font_id: rh::chu(13.0), color: mau, ..Default::default() };
            let mut job = egui::text::LayoutJob::default();
            job.append(&fp.ten, 0.0, dinh_dang(rh::CHU));
            job.append(" · ", 0.0, dinh_dang(rh::CHU_PHU));
            job.append(&tt_chu, 0.0, dinh_dang(tt_mau));
            job.wrap = egui::text::TextWrapping::truncate_at_width((con.available_width() - rong_phai).max(60.0));
            let g = con.fonts_mut(|f| f.layout_job(job));
            con.add(egui::Label::new(g).sense(Sense::hover())).on_hover_text(format!("{} · {tt_chu}", fp.ten));
            con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let hai = m.kq.xem.hai_trang;
                for (la_hai, icon, ten) in [(true, BieuTuong::HaiTrang, "2 trang cạnh nhau, vừa bề ngang khung"), (false, BieuTuong::MotTrang, "1 trang mỗi hàng, cuộn dọc")] {
                    if nut_chon(ui, icon, ten, hai == la_hai).clicked() {
                        m.kq.xem.hai_trang = la_hai;
                        m.kq.xem.nac = 3;
                    }
                }
                ui.add_space(8.0);
                let x = &mut m.kq.xem;
                // Bên phải nút +: trang vừa chiều cao khung (bố cục phải → trái)
                let vua = bt::nut(ui, BieuTuong::VuaCao, "Vừa chiều cao: cả trang nằm gọn trong khung", true);
                if x.dang_vua_cao() {
                    ui.painter().rect_stroke(vua.rect.shrink(1.0), 3.0, Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_TAB_CHON), egui::StrokeKind::Inside);
                }
                if vua.clicked() {
                    x.vua_chieu_cao();
                }
                if bt::nut(ui, BieuTuong::KinhCong, "Phóng to", x.co_the_to()).clicked() {
                    x.phong_to();
                }
                ui.add_sized(egui::vec2(chu_de::khung(48.0), chu_de::khung(22.0)), egui::Label::new(RichText::new(format!("{}%", x.ty_le())).font(rh::chu(13.0))));
                if bt::nut(ui, BieuTuong::KinhTru, "Thu nhỏ", x.co_the_nho()).clicked() {
                    x.thu_nho();
                }
            });
            let vung = Rect::from_min_max(egui::pos2(tb.left(), tb.bottom()), ui.max_rect().max);
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
            m.kq.xem.mo(Some(fp.duong_dan.as_path()));
            m.kq.xem.ve(&mut con);
        });
    });
    ap_dung_viec(m, ui.ctx(), loai, cfg, khoa, i, &fp, viec);
}
