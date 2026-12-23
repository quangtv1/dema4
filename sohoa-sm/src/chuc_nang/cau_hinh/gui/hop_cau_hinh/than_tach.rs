//! Thân chức năng Tách văn bản trong trang Cấu hình: nhận dạng tự động (thanh 2 ngưỡng trắng, mã index, chiều trang) + kết quả tách.

use std::cell::Cell;

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind};

use super::super::thanh_nguong::{self as tn, Mep};
use super::super::{dong, goi_y, the};
use super::{doc_so, so_o, uoc_toc_do, HopCauHinh, Keo, RONG_NUT_CHON, VIEN_THUOC};
use crate::chung::cau_hinh::{CauHinh, LoaiMa, LoiCauHinh, LuuNhan, TIN_CAY_KHOANG};
use crate::giao_dien::bieu_tuong::thong_tin;
use crate::giao_dien::chu_de::{CHU, CHU_PHU, DO, HO_FONT_DAM, VIEN_TAB_CHON};
use crate::giao_dien::khung_hop as kh;

/// Thanh ngưỡng trắng và ô mã index giữ cỡ như prototype dù cột nội dung rộng hơn.
const RONG_THANH_NGUONG: f32 = 540.0;
const RONG_O_MA: f32 = 360.0;
const VANG_CHU: Color32 = Color32::from_rgb(0x9A, 0x6A, 0x00);

impl HopCauHinh {
    pub(super) fn tab_tach(&mut self, ui: &mut egui::Ui) {
        let loi = self.loi();
        the(ui, "1. Tự động nhận dạng khi Phân tích", Some("Tắt bớt để Phân tích nhanh hơn khi máy chậm hoặc hồ sơ quá nhiều trang; trang không quét thì gán nhãn bằng tay (I / B)."), None, |ui| {
            // Ô tick nằm ở cột nhãn, ô nhập ở cột phải: 2 bên mượn chung giá trị qua Cell
            let quet_trang = Cell::new(self.nhap.quet_trang);
            let goi_y_vung = tn::goi_y(self.nhap.nguong_trang, self.nhap.nguong_nghi);
            let sai = loi.contains(&LoiCauHinh::Nguong);
            let mut focus_nguong = false;
            // Trang trắng: 2 ô số + chú thích 3 vùng, thanh khoảng ngay dưới
            dong(
                ui,
                true,
                |ui| {
                    let mut b = quet_trang.get();
                    kh::o_tick(ui, &mut b, "Trang trắng");
                    quet_trang.set(b);
                    thong_tin(ui, &goi_y_vung);
                },
                |ui| {
                    ui.vertical(|ui| {
                        ui.add_enabled_ui(quet_trang.get(), |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let r1 = ui.add(kh::o_so(&mut self.o_trang).desired_width(80.0)).on_hover_text("Ngưỡng trắng (%)");
                                ui.label(RichText::new("–").color(CHU_PHU));
                                let r2 = ui.add(kh::o_so(&mut self.o_nghi).desired_width(80.0)).on_hover_text("Ngưỡng nghi trắng (%)");
                                ui.label(RichText::new("%").color(CHU_PHU));
                                if r1.changed() || r2.changed() {
                                    if let (Some(t), Some(n)) = (doc_so(&self.o_trang), doc_so(&self.o_nghi)) {
                                        (self.nhap.nguong_trang, self.nhap.nguong_nghi) = (t, n);
                                    }
                                }
                                focus_nguong = r1.has_focus() || r2.has_focus();
                                ui.add_space(8.0);
                                chu_thich_vung(ui);
                            });
                            ui.add_space(4.0);
                            let rong = ui.available_width().min(RONG_THANH_NGUONG);
                            self.thanh_khoang(ui, sai, rong);
                        });
                    });
                },
            );
            self.nhap.quet_trang = quet_trang.get();
            if sai {
                goi_y(ui, "Số thứ hai phải ≥ số thứ nhất, trong 0–10 %", Some(DO));
            } else if focus_nguong {
                let (t, n) = (tn::so_vn(self.nhap.nguong_trang), tn::so_vn(self.nhap.nguong_nghi));
                goi_y(ui, &format!("Dưới {t} % là Trắng · {t}–{n} % hoặc có dấu/mực màu là Nghi trắng"), None);
            }
            let quet_ma = Cell::new(self.nhap.quet_ma);
            let mut focus_ma = false;
            dong(
                ui,
                false,
                |ui| {
                    let mut b = quet_ma.get();
                    kh::o_tick(ui, &mut b, "Mã index");
                    quet_ma.set(b);
                    thong_tin(ui, "Trang có mã này là tờ index (điểm cắt, bỏ khi tách). Code 128 và QR: chấp nhận đọc lệch ≤ 3 ký tự; để trống = mọi mã đọc được (mọi Code 128 / mọi QR) đều là index. Đổi giá trị → index gán lại ngay, không phân tích lại. Cụm ký tự: chưa hỗ trợ.");
                },
                |ui| {
                    ui.add_enabled_ui(quet_ma.get(), |ui| {
                        o_chon_loai_ma(ui, &mut self.nhap.loai_ma);
                        let hint = match self.nhap.loai_ma {
                            LoaiMa::Code128 => "mọi mã Code 128",
                            LoaiMa::Qr => "mọi mã QR",
                            LoaiMa::Chu => "cụm ký tự trên trang index",
                        };
                        let rong = ui.available_width().min(RONG_O_MA);
                        let r = ui.add(kh::o_nhap(&mut self.nhap.ma_index).desired_width(rong).hint_text(hint)).on_hover_text("Giá trị mã index");
                        focus_ma = r.has_focus();
                    });
                },
            );
            self.nhap.quet_ma = quet_ma.get();
            if self.nhap.quet_ma && self.nhap.loai_ma == LoaiMa::Chu {
                goi_y(ui, "Chưa hỗ trợ — Phân tích sẽ không tự tìm trang index (vẫn gán tay được)", Some(VANG_CHU));
            } else if self.nhap.quet_ma && self.nhap.ma_index.trim().is_empty() {
                // Trống: mọi mã đọc được đều là index — nhắc rõ vì trang nội dung có in sẵn mã cũng bị cắt
                let loai = if self.nhap.loai_ma == LoaiMa::Qr { "QR" } else { "Code 128" };
                goi_y(ui, &format!("Để trống: mọi mã {loai} trên trang đều tính là index — trang nội dung có in sẵn mã {loai} cũng sẽ bị cắt"), Some(VANG_CHU));
            } else if focus_ma {
                goi_y(ui, "Lệch ≤ 3 ký tự vẫn nhận · trống = mọi mã", None);
            }
            let quet_xoay = Cell::new(self.nhap.quet_xoay);
            dong(
                ui,
                false,
                |ui| {
                    let mut b = quet_xoay.get();
                    kh::o_tick(ui, &mut b, "Chiều trang");
                    quet_xoay.set(b);
                    thong_tin(
                        ui,
                        "Mô hình nhận hướng trang gợi ý trang scan bị xoay 90/180/270° vào bộ lọc Nghi xoay; không tự xoay (Enter để xoay theo gợi ý). Độ tin cậy 0–1 mô hình chấm cho mỗi trang: từ mức này trở lên thì kết luận ngay; thấp hơn thì chạy thêm 4 góc xoay, đạt 0,5 mới gắn cờ, còn lại bỏ qua. Tăng: ít cờ hơn, chắc hơn, Phân tích chậm hơn chút. Giảm: nhiều cờ hơn, dễ gợi ý sai. Mẫu 2: 0,8 không sai trang nào.",
                    );
                },
                |ui| {
                    ui.add_enabled_ui(quet_xoay.get(), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let nhan = ui.label(RichText::new("Độ tin cậy ≥").color(CHU_PHU));
                        let khac = (self.nhap.tin_cay_xoay - CauHinh::default().tin_cay_xoay).abs() > 1e-4;
                        let sai = loi.contains(&LoiCauHinh::TinCay);
                        let o = kh::o_so(&mut self.o_tin_cay).desired_width(80.0).text_color(if sai { DO } else if khac { VIEN_TAB_CHON } else { CHU });
                        if ui.add(o).labelled_by(nhan.id).changed() {
                            if let Some(v) = doc_so(&self.o_tin_cay) {
                                self.nhap.tin_cay_xoay = v;
                            }
                        }
                    });
                },
            );
            self.nhap.quet_xoay = quet_xoay.get();
            if loi.contains(&LoiCauHinh::TinCay) {
                goi_y(ui, &format!("Nhập từ {} đến {}", so_o(TIN_CAY_KHOANG.0), so_o(TIN_CAY_KHOANG.1)), Some(DO));
            }
            let quet_tach = Cell::new(self.nhap.quet_tach);
            let mut focus_tu = false;
            dong(
                ui,
                false,
                |ui| {
                    let mut b = quet_tach.get();
                    kh::o_tick(ui, &mut b, "Nghi cắt");
                    quet_tach.set(b);
                    thong_tin(
                        ui,
                        "Mô hình đọc chữ in ở 30 % đầu trang nội dung; trang khớp biểu thức này được đưa vào bộ lọc Nghi cắt (gợi ý trang đầu văn bản) — không tự cắt: S là điểm cắt, C là không cắt. Dấu ; là hoặc, dấu + là và, {…} gom nhóm: {A}+{B; C} = trang có A và có B hoặc C · không phân biệt hoa thường và dấu, đọc lệch tới 1/4 số ký tự vẫn nhận · * thay cho phần thay đổi (Ngày * tháng * năm) · = ở đầu: dòng chỉ gồm cụm đó (=QUYẾT ĐỊNH). Đổi cụm từ → gán lại ngay, không phân tích lại. Trang đang nằm ngang / ngược không đọc được.",
                    );
                },
                |ui| {
                    ui.add_enabled_ui(quet_tach.get(), |ui| {
                        // Ô nhiều dòng, rộng hết phần còn lại: biểu thức dài tự xuống dòng. Enter không tạo dòng mới
                        // (tệp cấu hình mỗi khoá 1 dòng) nên ký tự xuống dòng dán vào được đổi thành dấu cách.
                        let rong = ui.available_width();
                        let o = egui::TextEdit::multiline(&mut self.nhap.tu_nghi_tach).font(egui::FontId::proportional(crate::giao_dien::chu_de::co(12.0))).margin(egui::Margin::symmetric(6, 4)).desired_rows(2);
                        let r = ui.add(o.desired_width(rong).hint_text("{cụm từ}+{cụm từ; cụm từ…}")).on_hover_text("Cụm từ ở đầu trang đầu văn bản. Dấu ; là hoặc, dấu + là và: {A}+{B; C} = trang có A và có B hoặc C");
                        if r.changed() && self.nhap.tu_nghi_tach.contains(['\n', '\r']) {
                            self.nhap.tu_nghi_tach = self.nhap.tu_nghi_tach.replace(['\n', '\r'], " ");
                        }
                        focus_tu = r.has_focus();
                    });
                },
            );
            self.nhap.quet_tach = quet_tach.get();
            if self.nhap.quet_tach && crate::chung::phan_tich::khop_tu::tach_cum(&self.nhap.tu_nghi_tach).iter().flatten().all(|c| crate::chung::phan_tich::khop_tu::TuKhoa::doc(c).is_none()) {
                goi_y(ui, "Chưa có cụm từ nào — không trang nào được gợi ý", Some(VANG_CHU));
            } else if focus_tu {
                goi_y(ui, "; = hoặc · + = và, gom nhóm bằng {…}: {A}+{B; C} · * = phần thay đổi · = ở đầu: cả dòng chỉ gồm cụm đó", None);
            }
            // Độ phân giải Phân tích: thấp hơn → nhanh hơn, ít RAM hơn (mã nhỏ / mờ có thể không đọc được)
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Độ phân giải");
                    thong_tin(ui, "Độ phân giải render trang khi Phân tích. Thấp hơn: nhanh hơn, ít RAM hơn, nhưng mã vạch nhỏ hoặc mờ có thể không đọc được. Áp cho trang phân tích sau khi đổi. Mặc định 150.");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for d in crate::chung::cau_hinh::DPI_PHAN_TICH {
                        let chu = if d == crate::chung::cau_hinh::DPI_PHAN_TICH_MAC_DINH { format!("{d} dpi (mặc định)") } else { format!("{d} dpi") };
                        if ui.selectable_label(self.nhap.dpi_phan_tich == d, chu).clicked() {
                            self.nhap.dpi_phan_tich = d;
                        }
                    }
                },
            );
            let (toc_do, thieu) = uoc_toc_do(&self.nhap);
            goi_y(ui, &toc_do, Some(if thieu { VANG_CHU } else { CHU_PHU }));
        });
        the(ui, "2. Kết quả tách", None, None, |ui| {
            let mut focus_ra = false;
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Lưu kết quả");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let r = ui.add(kh::o_nhap(&mut self.nhap.thu_muc_ra).desired_width(ui.available_width() - RONG_NUT_CHON - 8.0).hint_text("cạnh thư mục gốc")).on_hover_text("Thư mục cha chứa <gốc>_vanban");
                    focus_ra = r.has_focus();
                    if ui.add(egui::Button::new("…").min_size(egui::vec2(RONG_NUT_CHON, crate::giao_dien::chu_de::khung(24.0)))).on_hover_text("Chọn thư mục").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.nhap.thu_muc_ra = p.display().to_string();
                        }
                    }
                },
            );
            if focus_ra {
                let cha = if self.nhap.thu_muc_ra.trim().is_empty() { "…".to_string() } else { self.nhap.thu_muc_ra.trim_end_matches(['/', '\\']).to_string() };
                goi_y(ui, &format!("Vd: {cha}{}<gốc>_vanban (không được nằm trong thư mục gốc)", std::path::MAIN_SEPARATOR), None);
            }
            let mut focus_ten = false;
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Tên văn bản");
                    thong_tin(ui, "{hoso} tên hồ sơ · {n} số thứ tự · {n3} đệm 0 cho đủ 3 chữ số (001), {n7} đủ 7 chữ số (0000001)… Phải có {n} hoặc {nK}.");
                },
                |ui| {
                    let r = ui.add(kh::o_nhap(&mut self.nhap.mau_ten).desired_width(ui.available_width())).on_hover_text("Mẫu tên văn bản");
                    focus_ten = r.has_focus();
                },
            );
            if loi.contains(&LoiCauHinh::MauTen) {
                goi_y(ui, "Mẫu phải có {n} hoặc {n3} / {n7}…", Some(DO));
            } else if focus_ten {
                let vd = |n| crate::chuc_nang::tach_van_ban::core::tach::ten_van_ban(&self.nhap.mau_ten, "HS001", n);
                goi_y(ui, &format!("Vd: {}, {}", vd(1), vd(2)), None);
            }
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Lưu nhãn");
                    thong_tin(ui, "Ghi index_and_blank.txt (thư mục dữ liệu của ứng dụng) sau mỗi thay đổi, hoặc khi bấm Lưu nhãn / Ctrl+S.");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    kh::o_radio(ui, &mut self.nhap.luu_nhan, LuuNhan::TuDong, "Tự động");
                    kh::o_radio(ui, &mut self.nhap.luu_nhan, LuuNhan::BangTay, "Bằng tay (Ctrl+S)");
                },
            );
        });
        the(ui, "3. Nén ảnh scan khi tách", Some("Giảm dung lượng file văn bản mà giữ nguyên số điểm ảnh (300 dpi). Hồ sơ chép nguyên (không nhãn, không xoay) vẫn chép từng byte."), None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    kh::o_tick(ui, &mut self.nhap.nen.toi_uu_khong_mat, "Tối ưu không mất");
                    thong_tin(ui, "Mã lại bảng Huffman của ảnh JPEG (như jpegtran -optimize): điểm ảnh giống hệt từng bit, dung lượng giảm khoảng 5–15 %. Chỉ áp cho ảnh JPEG; ảnh dạng khác giữ nguyên.");
                },
                |ui| {
                    ui.label(RichText::new("Không làm đổi hình ảnh").color(CHU_PHU));
                },
            );
            dong(
                ui,
                false,
                |ui| {
                    kh::o_tick(ui, &mut self.nhap.nen.tu_nhan_xam_den_trang, "Tự nhận xám / đen trắng");
                    thong_tin(ui, "Trang scan màu nhưng thực chất không có màu: trang xám đổi sang JPEG xám (giảm 20–35 %), trang chữ đen trắng đổi sang CCITT G4 (giảm 80–95 %, nét chữ nhị phân hoá). Trang có dấu đỏ / chữ ký xanh giữ màu. Có mất thông tin màu nhạt và mức xám.");
                },
                |ui| {
                    ui.label(RichText::new("Có mất — mặc định tắt").color(CHU_PHU));
                },
            );
        });
        the(ui, "4. PDF 2 lớp", Some("Chỉ áp cho trang scan (1 ảnh phủ kín trang); trang sinh từ máy giữ nguyên."), None, |ui| {
            // Cột phải đọc giá trị khung trước (bấm ô thì khung sau vẽ lại)
            let bat = self.nhap.tao_pdf_2_lop;
            dong(
                ui,
                false,
                |ui| {
                    kh::o_tick(ui, &mut self.nhap.tao_pdf_2_lop, "Tạo PDF 2 lớp");
                    thong_tin(ui, "Trang scan: xoá lớp chữ cũ (nếu có), đọc lại cả trang bằng mô hình tiếng Việt (PP-OCRv5 mobile tiếng Việt) và ghi lớp chữ ẩn mới — file ra tìm / chọn / chép được chữ có dấu. Trang sinh từ máy giữ nguyên. Chậm hơn khoảng 1–2 giây mỗi trang scan.");
                },
                |ui| {
                    if !bat {
                        ui.label(RichText::new("Tắt: giữ lớp chữ sẵn có").color(CHU_PHU));
                    } else if crate::giao_dien::goi_doc_chu::co_goi() {
                        ui.label(RichText::new("Mô hình tiếng Việt đã có").color(CHU_PHU));
                    } else {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Cần tải mô hình tiếng Việt (~8 MB) trước khi tách").color(CHU_PHU));
                            crate::giao_dien::goi_doc_chu::hang_tai(ui, 180.0);
                        });
                    }
                },
            );
        });
    }

    /// Thanh khoảng ngưỡng của Tách.
    fn thanh_khoang(&mut self, ui: &mut egui::Ui, sai: bool, rong: f32) {
        let md = CauHinh::default();
        let mut gt = (self.nhap.nguong_trang, self.nhap.nguong_nghi);
        if ve_thanh_khoang(ui, sai, rong, "thanh_nguong", &mut gt, (md.nguong_trang, md.nguong_nghi), &mut self.keo, &mut self.mep_chon) {
            (self.nhap.nguong_trang, self.nhap.nguong_nghi) = gt;
            self.dong_bo_o();
        }
    }
}

/// Thanh khoảng 2 ngưỡng: kéo mép, kéo cả khung, bấm thước, ←/→ (Shift = 0,1). `gt` = (trắng, nghi trắng) đang sửa,
/// `mac_dinh` = giá trị mặc định (số đậm khi khác). Trả về `true` khi giá trị vừa đổi.
#[allow(clippy::too_many_arguments)]
pub(super) fn ve_thanh_khoang(ui: &mut egui::Ui, sai: bool, rong: f32, id_salt: &str, gt: &mut (f32, f32), mac_dinh: (f32, f32), keo: &mut Option<Keo>, mep_chon: &mut Option<Mep>) -> bool {
    let mut doi = false;
    let (vung, _) = ui.allocate_exact_size(egui::vec2(rong, crate::giao_dien::chu_de::khung(44.0)), Sense::hover());
    let thuoc = Rect::from_min_size(vung.min + egui::vec2(0.0, 16.0), egui::vec2(rong, 12.0));
    let x_cua = |v: f32| thuoc.left() + tn::vi_tri(v) * thuoc.width();
    let v_tai = |x: f32| tn::gia_tri((x - thuoc.left()) / thuoc.width());
    let (t, n) = *gt;
    let id = ui.make_persistent_id(id_salt);
    let p_thuoc = ui.interact(thuoc.expand2(egui::vec2(0.0, 4.0)), id.with("thuoc"), Sense::click());
    let khung = Rect::from_x_y_ranges(x_cua(t)..=x_cua(n), (thuoc.top() - 3.0)..=(thuoc.bottom() + 3.0));
    let p_khung = ui.interact(khung.shrink2(egui::vec2(5.0, 0.0)), id.with("khung"), Sense::drag());
    let p_trai = ui.interact(Rect::from_center_size(egui::pos2(x_cua(t), thuoc.center().y), egui::vec2(10.0, 22.0)), id.with("trai"), Sense::click_and_drag());
    let p_phai = ui.interact(Rect::from_center_size(egui::pos2(x_cua(n), thuoc.center().y), egui::vec2(10.0, 22.0)), id.with("phai"), Sense::click_and_drag());
    let vi_tri = ui.input(|i| i.pointer.interact_pos());
    // Bắt đầu kéo
    if p_trai.drag_started() || p_trai.clicked() {
        *keo = p_trai.drag_started().then_some(Keo::Mep(Mep::Trai));
        *mep_chon = Some(Mep::Trai);
    } else if p_phai.drag_started() || p_phai.clicked() {
        *keo = p_phai.drag_started().then_some(Keo::Mep(Mep::Phai));
        *mep_chon = Some(Mep::Phai);
    } else if p_khung.drag_started() {
        if let Some(p) = vi_tri {
            *keo = Some(Keo::Khung { v0: v_tai(p.x), t0: t, n0: n });
        }
    } else if p_thuoc.clicked() {
        if let Some(p) = vi_tri {
            *gt = tn::bam_thuoc(t, n, (p.x - thuoc.left()) / thuoc.width());
            doi = true;
        }
    }
    if let (Some(k), Some(p)) = (*keo, vi_tri) {
        if ui.input(|i| i.pointer.primary_down()) {
            let moi = match k {
                Keo::Mep(m) => tn::dat_mep(t, n, m, v_tai(p.x)),
                Keo::Khung { v0, t0, n0 } => tn::doi_khung(t0, n0, v_tai(p.x) - v0),
            };
            *gt = moi;
            doi = true;
        } else {
            *keo = None;
        }
    }
    // Phím ←/→ trên mép đang chọn (khi không gõ trong ô chữ)
    if let Some(m) = *mep_chon {
        if !ui.ctx().egui_wants_keyboard_input() {
            let (trai, phai, lon) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.modifiers.shift));
            if trai || phai {
                *gt = tn::phim(gt.0, gt.1, m, phai, lon);
                doi = true;
            }
        }
    }
    // Vẽ: mốc + vạch nhỏ, 3 vùng (trắng · caro · xám), khung kính, 2 mép, 2 số
    let (t, n) = *gt;
    let mo = if sai || !ui.is_enabled() { 0.4 } else { 1.0 };
    let p = ui.painter();
    for m in tn::MOC {
        let x = x_cua(m);
        p.text(egui::pos2(x, vung.top()), egui::Align2::CENTER_TOP, tn::so_vn(m), egui::FontId::proportional(crate::giao_dien::chu_de::co(9.0)), Color32::from_gray(0x99).gamma_multiply(mo));
        p.vline(x, (vung.top() + 11.0)..=(vung.top() + 15.0), Stroke::new(1.0, Color32::from_gray(0xC8).gamma_multiply(mo)));
    }
    let (xt, xn) = (x_cua(t), x_cua(n));
    let vien = Stroke::new(1.0, Color32::from_gray(0xBD).gamma_multiply(mo));
    p.rect_filled(Rect::from_x_y_ranges(thuoc.left()..=xt, thuoc.y_range()), CornerRadius { nw: 2, sw: 2, ne: 0, se: 0 }, Color32::WHITE);
    ve_caro(p, Rect::from_x_y_ranges(xt..=xn, thuoc.y_range()), 4.0, Color32::from_gray(0xA8).gamma_multiply(mo));
    p.rect_filled(Rect::from_x_y_ranges(xn..=thuoc.right(), thuoc.y_range()), CornerRadius { nw: 0, sw: 0, ne: 2, se: 2 }, Color32::from_gray(0x8C).gamma_multiply(mo));
    p.hline(thuoc.left()..=xn, thuoc.top(), vien);
    p.hline(thuoc.left()..=xn, thuoc.bottom(), vien);
    p.vline(thuoc.left(), thuoc.y_range(), vien);
    p.rect_stroke(Rect::from_x_y_ranges(xt..=xn, (vung.top() + 13.0)..=(vung.top() + 31.0)), 2.0, Stroke::new(1.0, Color32::from_gray(0x5A).gamma_multiply(mo)), StrokeKind::Inside);
    for (x, pr, mep) in [(xt, &p_trai, Mep::Trai), (xn, &p_phai, Mep::Phai)] {
        let sang = pr.hovered() || pr.dragged() || *mep_chon == Some(mep);
        let mau = if sang { VIEN_TAB_CHON } else { Color32::from_rgba_unmultiplied(70, 70, 70, 140) };
        p.vline(x, (vung.top() + 13.0)..=(vung.top() + 31.0), Stroke::new(2.0, mau.gamma_multiply(mo)));
    }
    let so = |v: f32, v_md: f32, x: f32, duoi: &str| {
        let doi = (v - v_md).abs() > 1e-4;
        let chu = if doi { egui::FontId::new(crate::giao_dien::chu_de::co(10.0), egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(crate::giao_dien::chu_de::co(10.0)) };
        p.text(egui::pos2(x, vung.top() + 33.0), egui::Align2::CENTER_TOP, format!("{}{duoi}", so_o(v)), chu, (if doi { VIEN_TAB_CHON } else { CHU }).gamma_multiply(mo));
    };
    so(t, mac_dinh.0, xt, "");
    // Số thứ hai cách số đầu ít nhất 15 % bề ngang để không đè nhau
    so(n, mac_dinh.1, xn.max(xt + 0.15 * thuoc.width()), " %");
    if pr_hover(&p_trai, &p_phai, &p_khung) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    doi
}

fn pr_hover(a: &egui::Response, b: &egui::Response, c: &egui::Response) -> bool {
    a.hovered() || b.hovered() || a.dragged() || b.dragged() || c.dragged() || c.hovered()
}

/// Ô chọn loại mã: nền trắng, mũi tên ⌄ như ô select của prototype.
fn o_chon_loai_ma(ui: &mut egui::Ui, loai: &mut LoaiMa) {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            v.weak_bg_fill = Color32::WHITE;
            v.bg_fill = Color32::WHITE;
        }
        egui::ComboBox::from_id_salt("loai_ma")
            .width(crate::giao_dien::chu_de::khung(130.0))
            .selected_text(match loai {
                LoaiMa::Code128 => "Code 128",
                LoaiMa::Qr => "QR code",
                LoaiMa::Chu => "Cụm ký tự",
            })
            .icon(|ui, r, _, _| {
                let c = r.center();
                let mau = if ui.is_enabled() { CHU } else { CHU_PHU };
                ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(0.0, 2.0), c + egui::vec2(4.0, -2.0)], Stroke::new(1.5, mau)));
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(loai, LoaiMa::Code128, "Code 128");
                ui.selectable_value(loai, LoaiMa::Qr, "QR code");
                ui.selectable_value(loai, LoaiMa::Chu, "Cụm ký tự");
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Loại mã index"));
    });
}

/// Caro ô vuông `o` px: ô chẵn màu `mau`, ô lẻ trắng.
fn ve_caro(p: &egui::Painter, r: Rect, o: f32, mau: Color32) {
    p.rect_filled(r, 0.0, Color32::WHITE);
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let (mut cot, mut x) = (0, r.left());
    while x < r.right() {
        let mut hang = 0;
        let mut y = r.top();
        while y < r.bottom() {
            if (cot + hang) % 2 == 1 {
                p.rect_filled(Rect::from_min_size(egui::pos2(x, y), egui::vec2(o, o)), 0.0, mau);
            }
            y += o;
            hang += 1;
        }
        x += o;
        cot += 1;
    }
}

/// 3 ô mẫu: Trắng · Nghi trắng · Có chữ (trái → phải, ngăn bằng chấm giữa).
fn chu_thich_vung(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = 5.0;
    for (i, (ten, kieu)) in [("Trắng", 0), ("Nghi trắng", 1), ("Có chữ", 2)].into_iter().enumerate() {
        if i > 0 {
            ui.label(RichText::new("·").size(crate::giao_dien::chu_de::co(11.5)).color(CHU_PHU));
        }
        let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 11.0), Sense::hover());
        let p = ui.painter();
        match kieu {
            0 => {
                p.rect_filled(r, 1.0, Color32::WHITE);
            }
            1 => ve_caro(p, r, 4.0, Color32::from_gray(0xA8)),
            _ => {
                p.rect_filled(r, 1.0, Color32::from_gray(0x8C));
            }
        }
        p.rect_stroke(r, 1.0, Stroke::new(1.0, if kieu == 2 { Color32::from_gray(0x8C) } else { VIEN_THUOC }), StrokeKind::Inside);
        ui.label(RichText::new(ten).size(crate::giao_dien::chu_de::co(11.5)).color(CHU_PHU));
    }
}
