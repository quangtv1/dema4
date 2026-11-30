//! Thân chức năng Scan Canon trong trang Cấu hình: danh sách hồ sơ quét (thêm, nhân bản, đổi tên, đặt mặc định, xoá),
//! form sửa hồ sơ đang chọn, ngưỡng Trắng / Nghi trắng (thanh như Tách), phần Lưu và Nơi lưu PDF (ổ cứng / MinIO / S3 / GCS).
//! Hồ sơ mặc định chính là bộ giá trị mà các ô Tùy chỉnh ở màn đầu Scan Canon đang sửa.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use super::super::the;
use super::than_tach::ve_thanh_khoang;
use super::super::thanh_nguong::Mep;
use super::{HopCauHinh, Keo};
use crate::chuc_nang::scan_canon::gui::doc_ds_ho_so;
use crate::chuc_nang::scan_canon::loi::bi_mat::{self, KhoBiMat};
use crate::chuc_nang::scan_canon::loi::ho_so::{self, ChiaFile, HoSoQuet, KhaNangMay, DPI_HOP_LE, JPEG_Q_LON_NHAT, JPEG_Q_NHO_NHAT};
use crate::chuc_nang::scan_canon::loi::luu_tru::{CauHinhLuuTru, LoaiLuuTru};
use crate::chuc_nang::scan_canon::loi::s3::KhachS3;
use crate::chuc_nang::scan_canon::loi::may_quet::{Mat, Mau, ThietBi};
use crate::chung::cau_hinh::CauHinhScanCanon;
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de::{CHU, CHU_PHU, DO};
use crate::giao_dien::khung_hop as kh;

const RONG_NHAN: f32 = 150.0;

/// Trạng thái vẽ của tab (danh sách hồ sơ đang sửa, ô đổi tên, thanh ngưỡng, danh sách máy).
#[derive(Default)]
pub struct TrangThaiScan {
    ds: Vec<HoSoQuet>,
    /// Chuỗi JSON `ds` được đọc từ / ghi ra lần gần nhất; khác với cấu hình thì đọc lại (Huỷ, Khôi phục mặc định).
    nguon: Option<String>,
    /// Hồ sơ đang sửa (khác hồ sơ mặc định).
    sua: usize,
    may: Vec<ThietBi>,
    kha_nang: KhaNangMay,
    pub(super) doi_ten: Option<String>,
    loi: Option<String>,
    keo: Option<Keo>,
    mep_chon: Option<Mep>,
    chon_tm: Option<Receiver<Option<PathBuf>>>,
    luu: CauHinhLuuTru,
    /// Chuỗi JSON của `luu` đọc từ / ghi ra lần gần nhất.
    luu_nguon: Option<String>,
    kho: Option<Arc<dyn KhoBiMat>>,
    /// Đích đám mây mà các ô khoá bên dưới đang nhập cho.
    nhap_cho: Option<LoaiLuuTru>,
    nhap_access: String,
    nhap_bi_mat: String,
    /// Đích này đã có khoá trong kho bí mật.
    co_khoa: bool,
    /// Kết quả "Lưu khoá" / "Xoá khoá" / "Kiểm tra kết nối": `Ok` chữ xanh, `Err` chữ đỏ.
    thong_bao_luu: Option<Result<String, String>>,
    kiem_tra_luu: Option<Receiver<Result<String, String>>>,
}

impl TrangThaiScan {
    pub fn dat_may(&mut self, may: Vec<ThietBi>) {
        self.may = may;
    }

    fn kho(&mut self) -> Arc<dyn KhoBiMat> {
        Arc::clone(self.kho.get_or_insert_with(bi_mat::kho_he_thong))
    }

    /// Thay kho bí mật (test dùng kho trong bộ nhớ có sẵn để kiểm tra nội dung).
    #[cfg(test)]
    pub fn dat_kho(&mut self, kho: Arc<dyn KhoBiMat>) {
        self.kho = Some(kho);
    }

    #[cfg(test)]
    pub fn dat_kha_nang(&mut self, k: KhaNangMay) {
        self.kha_nang = k;
    }

    #[cfg(test)]
    pub fn ho_so_dang_sua(&self) -> Option<&HoSoQuet> {
        self.ds.get(self.sua)
    }
}

/// Một dòng của form: nhãn bên trái, ô bên phải, gợi ý ngắn dưới nhãn.
/// `o` nhận id của nhãn để đặt tên cho ô (`labelled_by`).
fn hang(ui: &mut egui::Ui, nhan: &str, goi_y: &str, o: impl FnOnce(&mut egui::Ui, egui::Id)) {
    ui.add_space(5.0);
    let mut id = egui::Id::NULL;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(RONG_NHAN, 30.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(RONG_NHAN);
            ui.spacing_mut().item_spacing.y = 0.0;
            id = ui.label(RichText::new(nhan).size(12.5).color(CHU)).id;
            if !goi_y.is_empty() {
                ui.add(egui::Label::new(RichText::new(goi_y).size(11.0).color(CHU_PHU)).wrap());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| o(ui, id));
    });
    ui.add_space(5.0);
}

fn khong_ho_tro(ui: &mut egui::Ui) {
    ui.label(RichText::new("Máy không hỗ trợ").size(11.0).color(Color32::from_rgb(0xB8, 0x5F, 0x00)));
}

impl HopCauHinh {
    pub(super) fn tab_scan(&mut self, ui: &mut egui::Ui) {
        let cfg = &mut self.nhap.scan_canon;
        let st = &mut self.scan;
        if st.nguon.as_deref() != Some(cfg.ho_so_json.as_str()) {
            st.ds = doc_ds_ho_so(&cfg.ho_so_json);
            st.nguon = Some(cfg.ho_so_json.clone());
        }
        if st.luu_nguon.as_deref() != Some(cfg.luu_tru_json.as_str()) {
            st.luu = CauHinhLuuTru::doc_json(&cfg.luu_tru_json);
            st.luu_nguon = Some(cfg.luu_tru_json.clone());
        }
        st.sua = st.sua.min(st.ds.len() - 1);
        cfg.ho_so_chon = cfg.ho_so_chon.min(st.ds.len() - 1);
        if let Some(n) = &st.chon_tm {
            match n.try_recv() {
                Ok(p) => {
                    st.chon_tm = None;
                    if let Some(p) = p {
                        st.ds[st.sua].thu_muc_dich = p.display().to_string();
                        st.nguon = None;
                        cfg.ho_so_json = serde_json::to_string(&st.ds).unwrap_or_default();
                        st.nguon = Some(cfg.ho_so_json.clone());
                    }
                }
                Err(TryRecvError::Empty) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => st.chon_tm = None,
            }
        }
        let mut doi = false;
        let rong = ui.available_width();
        let (w1, w3) = ((rong * 0.27).max(220.0), (rong * 0.30).max(260.0));
        let w2 = (rong - w1 - w3 - 24.0).max(280.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.allocate_ui_with_layout(egui::vec2(w1, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w1);
                doi |= ve_danh_sach(ui, st, cfg);
            });
            ui.allocate_ui_with_layout(egui::vec2(w2, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w2);
                doi |= ve_may_va_anh(ui, st);
            });
            ui.allocate_ui_with_layout(egui::vec2(w3, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w3);
                doi |= ve_trang_trang_va_luu(ui, st, cfg);
            });
        });
        if doi {
            cfg.ho_so_json = serde_json::to_string(&st.ds).unwrap_or_default();
            st.nguon = Some(cfg.ho_so_json.clone());
        }
        ui.add_space(8.0);
        if ve_noi_luu(ui, st) {
            cfg.luu_tru_json = st.luu.ghi_json();
            st.luu_nguon = Some(cfg.luu_tru_json.clone());
        }
    }
}

fn nut(ui: &mut egui::Ui, chu: &str, bat: bool) -> bool {
    ui.add_enabled(bat, kh::nut_chan(chu).min_size(egui::vec2(0.0, 24.0))).clicked()
}

fn ve_danh_sach(ui: &mut egui::Ui, st: &mut TrangThaiScan, cfg: &mut CauHinhScanCanon) -> bool {
    let mut doi = false;
    the(ui, "Hồ sơ quét", None, None, |ui| {
        for i in 0..st.ds.len() {
            let la_mac_dinh = i == cfg.ho_so_chon;
            let ten = st.ds[i].ten.clone();
            let chu = if la_mac_dinh { format!("{ten} (mặc định)") } else { ten.clone() };
            let r = ui.add_sized([ui.available_width(), 26.0], egui::Button::selectable(st.sua == i, RichText::new(chu).size(12.0)).truncate());
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, st.sua == i, &ten));
            if r.clicked() {
                st.sua = i;
                st.doi_ten = None;
                st.loi = None;
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if nut(ui, "Thêm", true) {
                st.sua = ho_so::them(&mut st.ds);
                doi = true;
            }
            if nut(ui, "Nhân bản", true) {
                if let Some(k) = ho_so::nhan_ban(&mut st.ds, st.sua) {
                    if cfg.ho_so_chon > st.sua {
                        cfg.ho_so_chon += 1;
                    }
                    st.sua = k;
                    doi = true;
                }
            }
            if nut(ui, "Đổi tên", true) {
                st.doi_ten = Some(st.ds[st.sua].ten.clone());
                st.loi = None;
            }
            if nut(ui, "Đặt mặc định", st.sua != cfg.ho_so_chon) {
                cfg.ho_so_chon = st.sua;
                doi = true;
            }
            if nut(ui, "Xoá", st.ds.len() > 1) {
                match ho_so::xoa(&mut st.ds, st.sua) {
                    Ok(()) => {
                        cfg.ho_so_chon = ho_so::chi_so_sau_xoa(cfg.ho_so_chon, st.sua, st.ds.len());
                        st.sua = st.sua.min(st.ds.len() - 1);
                        doi = true;
                    }
                    Err(e) => st.loi = Some(e),
                }
            }
        });
        if let Some(mut t) = st.doi_ten.take() {
            ui.add_space(8.0);
            let lab = ui.label(RichText::new("Tên mới").size(11.5).color(CHU_PHU));
            let r = ui.add(kh::o_nhap(&mut t).desired_width(ui.available_width())).labelled_by(lab.id);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let (mut ok, mut huy) = (enter, false);
            ui.horizontal(|ui| {
                ok |= nut(ui, "Đổi", true);
                huy = nut(ui, "Huỷ", true);
            });
            if ok {
                match ho_so::doi_ten(&mut st.ds, st.sua, &t) {
                    Ok(()) => {
                        st.loi = None;
                        doi = true;
                    }
                    Err(e) => {
                        st.loi = Some(e);
                        st.doi_ten = Some(t);
                    }
                }
            } else if huy {
                st.loi = None;
            } else {
                st.doi_ten = Some(t);
            }
        }
        if let Some(e) = &st.loi {
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(e).size(11.5).color(DO)).wrap());
        }
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new("Hồ sơ mặc định hiện ở màn đầu Scan Canon. Không xoá được hồ sơ cuối cùng.").size(11.0).color(CHU_PHU)).wrap());
    });
    doi
}

fn o_chon<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, hien_tai: &mut T, ds: &[(T, String)], rong: f32) -> bool {
    let mut doi = false;
    let chu = ds.iter().find(|(v, _)| v == hien_tai).map(|(_, t)| t.clone()).unwrap_or_default();
    let r = egui::ComboBox::from_id_salt(id).width(rong).selected_text(chu).show_ui(ui, |ui| {
        for (v, t) in ds {
            if ui.selectable_label(v == hien_tai, t).clicked() && v != hien_tai {
                *hien_tai = v.clone();
                doi = true;
            }
        }
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, id));
    doi
}

fn ve_may_va_anh(ui: &mut egui::Ui, st: &mut TrangThaiScan) -> bool {
    let mut doi = false;
    let (may, kn) = (st.may.clone(), st.kha_nang);
    let h = &mut st.ds[st.sua];
    the(ui, "Máy và ảnh", None, None, |ui| {
        hang(ui, "Máy", "", |ui, _| {
            let mut ds: Vec<(String, String)> = vec![(String::new(), "Máy đầu tiên tìm thấy".into())];
            ds.extend(may.iter().map(|t| (t.ma.clone(), t.ten.clone())));
            if !h.thiet_bi.is_empty() && !ds.iter().any(|(m, _)| *m == h.thiet_bi) {
                ds.push((h.thiet_bi.clone(), format!("{} (chưa thấy)", h.thiet_bi)));
            }
            doi |= o_chon(ui, "Máy", &mut h.thiet_bi, &ds, 190.0);
        });
        hang(ui, "Độ phân giải", "300 dpi đủ cho lưu trữ, OCR", |ui, _| {
            let ds: Vec<(u32, String)> = DPI_HOP_LE.iter().map(|d| (*d, format!("{d} dpi"))).collect();
            doi |= o_chon(ui, "Độ phân giải", &mut h.dpi, &ds, 90.0);
        });
        hang(ui, "Màu", "Màu giữ dấu đỏ, chữ ký xanh; Đen trắng cho file nhỏ", |ui, _| {
            ui.horizontal(|ui| {
                // Hàng nằm trong bố cục phải-sang-trái nên gọi ngược thứ tự để hiện đúng "Màu, Đen trắng"
                doi |= kh::o_radio(ui, &mut h.mau, Mau::DenTrang, "Đen trắng").changed();
                doi |= kh::o_radio(ui, &mut h.mau, Mau::Mau, "Màu").changed();
            });
        });
        hang(ui, "Mặt", "", |ui, _| {
            ui.horizontal(|ui| {
                doi |= kh::o_radio(ui, &mut h.mat, Mat::HaiMat, "Hai mặt").changed();
                doi |= kh::o_radio(ui, &mut h.mat, Mat::MotMat, "Một mặt").changed();
            });
        });
        hang(ui, "Chất lượng JPEG", "100 = giữ nguyên nét; thấp hơn = file nhỏ hơn", |ui, id| {
            ui.label(RichText::new(h.jpeg_q.to_string()).size(12.0).color(CHU));
            doi |= ui.add(egui::Slider::new(&mut h.jpeg_q, JPEG_Q_NHO_NHAT..=JPEG_Q_LON_NHAT).show_value(false)).labelled_by(id).changed();
        });
        for (nhan, goi_y, gia_tri, ho_tro) in [("Chỉnh nghiêng", "Máy tự xoay thẳng tờ lệch", &mut h.nghieng, kn.nghieng), ("Tự cắt khổ giấy", "Bỏ viền đen quanh tờ", &mut h.tu_kho, kn.tu_kho), ("Phát hiện nạp chồng", "Siêu âm; dừng khi 2 tờ dính nhau", &mut h.trung_nap, kn.trung_nap)] {
            hang(ui, nhan, goi_y, |ui, id| {
                ui.add_enabled_ui(ho_tro, |ui| {
                    let mut b = *gia_tri;
                    if kh::o_tick(ui, &mut b, "").labelled_by(id).changed() {
                        *gia_tri = b;
                        doi = true;
                    }
                });
                if !ho_tro {
                    khong_ho_tro(ui);
                }
            });
        }
    });
    doi
}

fn ve_trang_trang_va_luu(ui: &mut egui::Ui, st: &mut TrangThaiScan, cfg: &mut CauHinhScanCanon) -> bool {
    let mut doi = false;
    let TrangThaiScan { ds, sua, keo, mep_chon, chon_tm, .. } = st;
    let h = &mut ds[*sua];
    the(ui, "Trang trắng", None, None, |ui| {
        hang(ui, "Dò trang trắng", "Trang trắng không bị bỏ ngay, mà vào tab Nghi trắng để bạn xác nhận", |ui, id| {
            doi |= kh::o_tick(ui, &mut h.do_trang, "").labelled_by(id).changed();
        });
    });
    let _ = doi;
    let mut cfg_doi = false;
    ui.add_enabled_ui(h.do_trang, |ui| {
        ui.label(RichText::new("Ngưỡng Trắng (dưới mức này: máy chắc là trắng)").size(11.5).color(CHU_PHU));
        let rong = ui.available_width().min(380.0);
        let mut gt = (cfg.nguong_trang, cfg.nguong_nghi);
        let md = CauHinhScanCanon::default();
        if ve_thanh_khoang(ui, false, rong, "thanh_nguong_scan", &mut gt, (md.nguong_trang, md.nguong_nghi), keo, mep_chon) {
            (cfg.nguong_trang, cfg.nguong_nghi) = gt;
            cfg_doi = true;
        }
        ui.label(RichText::new("Dưới mức Trắng: máy chắc là trắng · giữa hai mức: hỏi bạn. Cùng ngưỡng mặc định với Tách văn bản.").size(11.0).color(CHU_PHU));
    });
    ui.add_space(8.0);
    the(ui, "Lưu", None, None, |ui| {
        let mut id_thu_muc = egui::Id::NULL;
        hang(ui, "Thư mục đích", "", |ui, id| {
            id_thu_muc = id;
            if ui.add(kh::nut_chan("Chọn…")).clicked() && chon_tm.is_none() {
                *chon_tm = Some(chon_thu_muc_nen(&h.thu_muc_dich, ui.ctx()));
            }
        });
        ui.add_space(-4.0);
        let rong = ui.available_width();
        doi |= ui.add(kh::o_nhap(&mut h.thu_muc_dich).desired_width(rong).hint_text("Chưa chọn thư mục")).labelled_by(id_thu_muc).changed();
        ui.add_space(4.0);
        hang(ui, "Tiền tố tên file", "Tên: <tiền tố>_NNNN.pdf", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut h.tien_to).desired_width(140.0)).labelled_by(id).changed();
        });
        hang(ui, "Chia file", "", |ui, _| {
            let ds: Vec<(ChiaFile, String)> = vec![(ChiaFile::MoiLanNap, "Mỗi lần nạp = 1 PDF".into()), (ChiaFile::GopToiKhiLuu, "Gộp đến khi Lưu".into())];
            doi |= o_chon(ui, "Chia file", &mut h.chia, &ds, 160.0);
        });
        hang(ui, "Mở Bóc tách sau khi lưu", "Nhớ theo hồ sơ này", |ui, id| {
            doi |= kh::o_tick(ui, &mut h.mo_boc_tach, "").labelled_by(id).changed();
        });
    });
    doi || cfg_doi
}

/// Nơi lưu PDF: chọn đích, nhập địa chỉ / bucket / tiền tố (cấu hình), khoá truy cập (kho bí mật) và kiểm tra kết nối.
/// Trả về `true` khi phần cấu hình không bí mật đổi.
fn ve_noi_luu(ui: &mut egui::Ui, st: &mut TrangThaiScan) -> bool {
    let mut doi = false;
    let loai = st.luu.loai;
    if loai.la_may_chu() && st.nhap_cho != Some(loai) {
        // Đổi đích: nạp khoá đã lưu (khoá truy cập hiện ra, khoá bí mật không bao giờ hiện lại)
        let kho = st.kho();
        let k = bi_mat::doc_truy_cap(&*kho, loai);
        st.co_khoa = k.is_some();
        st.nhap_access = k.map(|k| k.access).unwrap_or_default();
        st.nhap_bi_mat.clear();
        st.thong_bao_luu = None;
        st.nhap_cho = Some(loai);
    }
    if let Some(n) = &st.kiem_tra_luu {
        match n.try_recv() {
            Ok(kq) => {
                st.kiem_tra_luu = None;
                st.thong_bao_luu = Some(kq);
            }
            Err(TryRecvError::Empty) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(150)),
            Err(TryRecvError::Disconnected) => st.kiem_tra_luu = None,
        }
    }
    the(ui, "Nơi lưu PDF", None, None, |ui| {
        hang(ui, "Lưu vào", "PDF luôn được ghi ở máy trước", |ui, _| {
            let ds: Vec<(LoaiLuuTru, String)> = LoaiLuuTru::TAT_CA.iter().map(|l| (*l, l.ten().to_string())).collect();
            doi |= o_chon(ui, "Lưu vào", &mut st.luu.loai, &ds, 230.0);
        });
        if !loai.la_may_chu() {
            ui.add(egui::Label::new(RichText::new("PDF lưu vào thư mục của hồ sơ (ô Thư mục đích ở trên). Chọn MinIO, Amazon S3 hoặc Google Cloud Storage để tải thêm lên máy chủ sau khi lưu.").size(11.5).color(CHU_PHU)).wrap());
            return;
        }
        let TrangThaiScan { luu, nhap_access, nhap_bi_mat, co_khoa, .. } = st;
        let Some(d) = luu.dich_mut(loai) else { return };
        if loai == LoaiLuuTru::MinIo {
            hang(ui, "Địa chỉ máy chủ", "http được phép trong mạng LAN", |ui, id| {
                doi |= ui.add(kh::o_nhap(&mut d.endpoint).desired_width(230.0).hint_text("http://192.168.1.10:9000")).labelled_by(id).changed();
            });
        }
        if loai == LoaiLuuTru::Gcs {
            hang(ui, "Địa chỉ máy chủ", "API XML tương thích S3, cố định", |ui, _| {
                ui.label(RichText::new(&d.endpoint).size(12.0).color(CHU));
            });
        } else {
            hang(ui, "Vùng (region)", if loai == LoaiLuuTru::MinIo { "Thường để us-east-1" } else { "Ví dụ ap-southeast-1" }, |ui, id| {
                doi |= ui.add(kh::o_nhap(&mut d.vung).desired_width(230.0)).labelled_by(id).changed();
            });
        }
        hang(ui, "Bucket", "", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut d.bucket).desired_width(230.0)).labelled_by(id).changed();
        });
        hang(ui, "Thư mục con", "Tiền tố trong bucket, có thể trống", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut d.tien_to).desired_width(230.0).hint_text("vd quet/2026")).labelled_by(id).changed();
        });
        let (ten_khoa_truy_cap, ten_khoa_bi_mat) = if loai == LoaiLuuTru::Gcs { ("Khoá HMAC (Access key)", "Khoá HMAC bí mật (Secret)") } else { ("Khoá truy cập (Access key)", "Khoá bí mật (Secret key)") };
        hang(ui, ten_khoa_truy_cap, "Lưu trong Keychain / DPAPI, không ghi vào file cấu hình", |ui, id| {
            ui.add(kh::o_nhap(nhap_access).desired_width(230.0)).labelled_by(id);
        });
        hang(ui, ten_khoa_bi_mat, "", |ui, id| {
            let goi_y = if *co_khoa { "Đã lưu — nhập để thay" } else { "Chưa có khoá" };
            ui.add(kh::o_nhap(nhap_bi_mat).password(true).desired_width(230.0).hint_text(goi_y)).labelled_by(id);
        });
    });
    // Các nút và thông báo nằm ngoài `the` để dùng được `st` nguyên vẹn
    if loai.la_may_chu() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let ca_hai = !st.nhap_access.trim().is_empty() && !st.nhap_bi_mat.trim().is_empty();
            if nut(ui, "Lưu khoá", ca_hai) {
                let kho = st.kho();
                st.thong_bao_luu = Some(match bi_mat::luu_truy_cap(&*kho, loai, &st.nhap_access, &st.nhap_bi_mat) {
                    Ok(()) => {
                        st.co_khoa = true;
                        st.nhap_bi_mat.clear();
                        Ok("Đã lưu khoá vào kho bí mật của hệ điều hành.".into())
                    }
                    Err(e) => Err(e),
                });
            }
            if nut(ui, "Xoá khoá", st.co_khoa) {
                let kho = st.kho();
                st.thong_bao_luu = Some(match bi_mat::luu_truy_cap(&*kho, loai, "", "") {
                    Ok(()) => {
                        st.co_khoa = false;
                        st.nhap_access.clear();
                        st.nhap_bi_mat.clear();
                        Ok("Đã xoá khoá khỏi kho bí mật.".into())
                    }
                    Err(e) => Err(e),
                });
            }
            if nut(ui, if st.kiem_tra_luu.is_some() { "Đang kiểm…" } else { "Kiểm tra kết nối" }, st.kiem_tra_luu.is_none()) {
                kiem_tra_ket_noi(st, loai, ui.ctx());
            }
        });
        match &st.thong_bao_luu {
            Some(Ok(c)) => ui.add(egui::Label::new(RichText::new(c).size(11.5).color(Color32::from_rgb(0x16, 0xa3, 0x4a))).wrap()),
            Some(Err(c)) => ui.add(egui::Label::new(RichText::new(c).size(11.5).color(DO)).wrap()),
            None => ui.label(""),
        };
    }
    doi
}

/// Kiểm tra kết nối ở luồng nền. Hai ô khoá đang nhập đủ thì lưu vào kho trước, để thử đúng cái đang thấy trên màn hình.
fn kiem_tra_ket_noi(st: &mut TrangThaiScan, loai: LoaiLuuTru, ctx: &egui::Context) {
    let kho = st.kho();
    if !st.nhap_access.trim().is_empty() && !st.nhap_bi_mat.trim().is_empty() {
        match bi_mat::luu_truy_cap(&*kho, loai, &st.nhap_access, &st.nhap_bi_mat) {
            Ok(()) => {
                st.co_khoa = true;
                st.nhap_bi_mat.clear();
            }
            Err(e) => {
                st.thong_bao_luu = Some(Err(e));
                return;
            }
        }
    }
    let Some(d) = st.luu.dich(loai).cloned() else { return };
    let Some(k) = bi_mat::doc_truy_cap(&*kho, loai) else {
        st.thong_bao_luu = Some(Err("Chưa có khoá truy cập: nhập hai ô khoá rồi bấm Lưu khoá.".into()));
        return;
    };
    let khach = match KhachS3::tu_cau_hinh(loai, &d, &k, true) {
        Ok(k) => k,
        Err(e) => {
            st.thong_bao_luu = Some(Err(e.chu()));
            return;
        }
    };
    st.thong_bao_luu = None;
    let (gui, nhan) = channel();
    st.kiem_tra_luu = Some(nhan);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = gui.send(khach.kiem_tra().map(|m| format!("Kết nối tốt: ghi được vào {m}")).map_err(|e| e.chu()));
        ctx.request_repaint();
    });
}
