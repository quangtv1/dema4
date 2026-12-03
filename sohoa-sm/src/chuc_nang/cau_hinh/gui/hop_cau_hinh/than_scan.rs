//! Thân chức năng Scan Canon trong trang Cấu hình, xếp thành các thẻ một cột: "Mặc định khi quét" (cùng giá trị với các ô
//! Tùy chỉnh ở màn đầu), "Nơi lưu" (một thư mục ở máy + đích tải lên MinIO / S3 / GCS), "Đặt tên và chia file",
//! "Trang trắng" và "Nâng cao".
//!
//! Chỉ hồ sơ mặc định (`ho_so_chon`) được sửa ở đây vì màn đầu Scan Canon không cho đổi hồ sơ; các hồ sơ khác trong
//! cấu hình cũ vẫn được giữ nguyên khi ghi lại. Thư mục lưu thuộc nơi lưu, dùng chung với màn đầu và hộp Lưu; thư mục
//! trong hồ sơ cũ chỉ còn được đọc để chuyển sang nơi lưu khi nơi lưu chưa có thư mục.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use super::super::{dong, goi_y, the};
use super::super::thanh_nguong::Mep;
use super::than_tach::ve_thanh_khoang;
use super::{HopCauHinh, Keo};
use crate::chuc_nang::scan_canon::core::bi_mat::{self, KhoBiMat};
use crate::chuc_nang::scan_canon::core::ho_so::{ChiaFile, HoSoQuet, KhaNangMay, DPI_HOP_LE, JPEG_Q_LON_NHAT, JPEG_Q_NHO_NHAT};
use crate::chuc_nang::scan_canon::core::luu_tru::{CauHinhLuuTru, LoaiLuuTru};
use crate::chuc_nang::scan_canon::core::may_quet::{KhoGiay, Mat, Mau, ThietBi};
use crate::chuc_nang::scan_canon::core::s3::KhachS3;
use crate::chuc_nang::scan_canon::gui::doc_ds_ho_so;
use crate::chung::cau_hinh::CauHinhScanCanon;
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de::{CHU_PHU, DO};
use crate::giao_dien::khung_hop as kh;

/// Rộng chung của ô nhập và ô chọn trong các thẻ (ô số, ô dpi hẹp hơn).
const RONG_O: f32 = 260.0;
const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xa3, 0x4a);

/// Trạng thái vẽ của tab (danh sách hồ sơ, thanh ngưỡng, danh sách máy, ô khoá đang nhập).
#[derive(Default)]
pub struct TrangThaiScan {
    ds: Vec<HoSoQuet>,
    /// Chuỗi JSON `ds` được đọc từ / ghi ra lần gần nhất; khác với cấu hình thì đọc lại (Huỷ, Khôi phục mặc định).
    nguon: Option<String>,
    /// Vị trí hồ sơ mặc định đang sửa.
    sua: usize,
    may: Vec<ThietBi>,
    kha_nang: KhaNangMay,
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

    #[cfg(test)]
    pub fn luu(&self) -> &CauHinhLuuTru {
        &self.luu
    }
}

/// Một dòng của thẻ: nhãn bên trái (cột chung của các tab), ô bên phải, gợi ý ngắn dưới dòng.
/// `o` nhận id của nhãn để đặt tên cho ô (`labelled_by`).
fn hang(ui: &mut egui::Ui, dau: bool, nhan: &str, goi_y_chu: &str, o: impl FnOnce(&mut egui::Ui, egui::Id)) {
    let id = Cell::new(egui::Id::NULL);
    dong(
        ui,
        dau,
        |ui| {
            id.set(ui.label(nhan).id);
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            o(ui, id.get());
        },
    );
    if !goi_y_chu.is_empty() {
        goi_y(ui, goi_y_chu, None);
    }
}

fn khong_ho_tro(ui: &mut egui::Ui) {
    ui.label(RichText::new("Máy không hỗ trợ").size(crate::giao_dien::chu_de::co(11.0)).color(Color32::from_rgb(0xB8, 0x5F, 0x00)));
}

impl HopCauHinh {
    pub(super) fn tab_scan(&mut self, ui: &mut egui::Ui) {
        let cfg = &mut self.nhap.scan_canon;
        let st = &mut self.scan;
        if st.nguon.as_deref() != Some(cfg.ho_so_json.as_str()) {
            st.ds = doc_ds_ho_so(&cfg.ho_so_json);
            st.nguon = Some(cfg.ho_so_json.clone());
        }
        st.sua = cfg.ho_so_chon.min(st.ds.len() - 1);
        if st.luu_nguon.as_deref() != Some(cfg.luu_tru_json.as_str()) {
            st.luu = CauHinhLuuTru::doc_json(&cfg.luu_tru_json);
            st.luu_nguon = Some(cfg.luu_tru_json.clone());
            // Cấu hình cũ chưa có thư mục ở nơi lưu: hiện thư mục của hồ sơ cũ, ghi vào cấu hình khi người dùng sửa nơi lưu
            st.luu.nhan_thu_muc_cu(&st.ds[st.sua].thu_muc_dich);
        }
        if let Some(n) = &st.chon_tm {
            match n.try_recv() {
                Ok(p) => {
                    st.chon_tm = None;
                    if let Some(p) = p {
                        st.luu.thu_muc = p.display().to_string();
                        cfg.luu_tru_json = st.luu.ghi_json();
                        st.luu_nguon = Some(cfg.luu_tru_json.clone());
                    }
                }
                Err(TryRecvError::Empty) => ui.ctx().request_repaint_after(std::time::Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => st.chon_tm = None,
            }
        }
        let mut doi = ve_mac_dinh(ui, st);
        if ve_noi_luu(ui, st) {
            cfg.luu_tru_json = st.luu.ghi_json();
            st.luu_nguon = Some(cfg.luu_tru_json.clone());
        }
        doi |= ve_dat_ten(ui, st);
        doi |= ve_trang_trang(ui, st, cfg);
        doi |= ve_nang_cao(ui, st);
        if doi {
            cfg.ho_so_json = serde_json::to_string(&st.ds).unwrap_or_default();
            st.nguon = Some(cfg.ho_so_json.clone());
        }
    }
}

fn nut(ui: &mut egui::Ui, chu: &str, bat: bool) -> bool {
    ui.add_enabled(bat, kh::nut_chan(chu).min_size(egui::vec2(0.0, crate::giao_dien::chu_de::khung(24.0)))).clicked()
}

fn o_chon<T: PartialEq + Clone>(ui: &mut egui::Ui, id: &str, hien_tai: &mut T, ds: &[(T, String)], rong: f32) -> bool {
    crate::giao_dien::o_dieu_khien::combo(ui, id, hien_tai, ds, id, rong)
}

/// Thẻ "Mặc định khi quét": cùng bộ giá trị với hàng Tùy chỉnh ở màn đầu.
fn ve_mac_dinh(ui: &mut egui::Ui, st: &mut TrangThaiScan) -> bool {
    let mut doi = false;
    let may = st.may.clone();
    let h = &mut st.ds[st.sua];
    the(ui, "Mặc định khi quét", Some("Cùng giá trị với các ô Tùy chỉnh ở màn đầu Scan Canon: sửa ở đâu cũng được."), None, |ui| {
        hang(ui, true, "Máy", "Trống = dùng máy đầu tiên tìm thấy.", |ui, _| {
            let mut ds: Vec<(String, String)> = vec![(String::new(), "Máy đầu tiên tìm thấy".into())];
            ds.extend(may.iter().map(|t| (t.ma.clone(), t.ten.clone())));
            if !h.thiet_bi.is_empty() && !ds.iter().any(|(m, _)| *m == h.thiet_bi) {
                ds.push((h.thiet_bi.clone(), format!("{} (chưa thấy)", h.thiet_bi)));
            }
            doi |= o_chon(ui, "Máy", &mut h.thiet_bi, &ds, RONG_O);
        });
        hang(ui, false, "Độ phân giải", "300 dpi đủ cho lưu trữ, OCR.", |ui, _| {
            let ds: Vec<(u32, String)> = DPI_HOP_LE.iter().map(|d| (*d, format!("{d} dpi"))).collect();
            doi |= o_chon(ui, "Độ phân giải", &mut h.dpi, &ds, crate::giao_dien::chu_de::khung(110.0));
        });
        hang(ui, false, "Chất lượng JPEG", "100 = giữ nguyên nét; thấp hơn = file nhỏ hơn.", |ui, id| {
            doi |= crate::giao_dien::o_dieu_khien::o_so(ui, &mut h.jpeg_q, JPEG_Q_NHO_NHAT..=JPEG_Q_LON_NHAT, "%", crate::giao_dien::chu_de::khung(70.0)).labelled_by(id).changed();
        });
        hang(ui, false, "Mặt", "", |ui, _| {
            doi |= kh::o_radio(ui, &mut h.mat, Mat::HaiMat, "Hai mặt").changed();
            doi |= kh::o_radio(ui, &mut h.mat, Mat::MotMat, "Một mặt").changed();
        });
        hang(ui, false, "Màu", "Màu giữ dấu đỏ, chữ ký xanh; Đen trắng cho file nhỏ.", |ui, _| {
            doi |= kh::o_radio(ui, &mut h.mau, Mau::Mau, "Màu").changed();
            doi |= kh::o_radio(ui, &mut h.mau, Mau::DenTrang, "Đen trắng").changed();
        });
        hang(ui, false, "Khổ giấy", "", |ui, _| {
            let ds: Vec<(KhoGiay, String)> = KhoGiay::TAT_CA.iter().map(|k| (*k, k.ten().to_string())).collect();
            doi |= o_chon(ui, "Khổ giấy", &mut h.kho_giay, &ds, crate::giao_dien::chu_de::khung(140.0));
        });
    });
    doi
}

/// Thẻ "Đặt tên và chia file": tên file và cách chia PDF của hồ sơ mặc định.
fn ve_dat_ten(ui: &mut egui::Ui, st: &mut TrangThaiScan) -> bool {
    let mut doi = false;
    let h = &mut st.ds[st.sua];
    the(ui, "Đặt tên và chia file", None, None, |ui| {
        hang(ui, true, "Tiền tố tên file", "Tên file: <tiền tố>_NNNN.pdf", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut h.tien_to).desired_width(150.0)).labelled_by(id).changed();
        });
        hang(ui, false, "Chia file", "", |ui, _| {
            let ds: Vec<(ChiaFile, String)> = vec![(ChiaFile::MoiLanNap, "Mỗi lần nạp = 1 PDF".into()), (ChiaFile::GopToiKhiLuu, "Gộp đến khi Lưu".into())];
            doi |= o_chon(ui, "Chia file", &mut h.chia, &ds, crate::giao_dien::chu_de::khung(190.0));
        });
        hang(ui, false, "Mở Bóc tách sau khi lưu", "", |ui, id| {
            doi |= super::super::cong_tac(ui, &mut h.mo_boc_tach, "").labelled_by(id).changed();
        });
    });
    doi
}

/// Thẻ "Trang trắng": bật dò và hai ngưỡng dùng chung với Tách văn bản. Trả về `true` khi hồ sơ đổi (ngưỡng ghi thẳng vào cấu hình).
fn ve_trang_trang(ui: &mut egui::Ui, st: &mut TrangThaiScan, cfg: &mut CauHinhScanCanon) -> bool {
    let mut doi = false;
    let TrangThaiScan { ds, sua, keo, mep_chon, .. } = st;
    let h = &mut ds[*sua];
    the(ui, "Trang trắng", None, None, |ui| {
        hang(ui, true, "Dò trang trắng", "Trang trắng không bị bỏ ngay, mà vào tab Nghi trắng để bạn xác nhận.", |ui, id| {
            doi |= super::super::cong_tac(ui, &mut h.do_trang, "").labelled_by(id).changed();
        });
        ui.add_enabled_ui(h.do_trang, |ui| {
            hang(ui, false, "Ngưỡng Trắng / Nghi trắng", "Dưới mức Trắng: máy chắc là trắng; giữa hai mức: hỏi bạn. Cùng ngưỡng mặc định với Tách văn bản.", |ui, _| {
                let mut gt = (cfg.nguong_trang, cfg.nguong_nghi);
                let md = CauHinhScanCanon::default();
                if ve_thanh_khoang(ui, false, RONG_O + 60.0, "thanh_nguong_scan", &mut gt, (md.nguong_trang, md.nguong_nghi), keo, mep_chon) {
                    (cfg.nguong_trang, cfg.nguong_nghi) = gt;
                }
            });
        });
    });
    doi
}

/// Thẻ "Nâng cao": ba tính năng của máy, ô nào máy không có thì mờ kèm ghi chú.
fn ve_nang_cao(ui: &mut egui::Ui, st: &mut TrangThaiScan) -> bool {
    let mut doi = false;
    let kn = st.kha_nang;
    let h = &mut st.ds[st.sua];
    the(ui, "Nâng cao", None, None, |ui| {
        let muc = [("Chỉnh nghiêng", "Máy tự xoay thẳng tờ lệch.", &mut h.nghieng, kn.nghieng), ("Tự cắt khổ giấy", "Bỏ viền đen quanh tờ.", &mut h.tu_kho, kn.tu_kho), ("Phát hiện nạp chồng", "Siêu âm; dừng khi 2 tờ dính nhau.", &mut h.trung_nap, kn.trung_nap)];
        for (i, (nhan, goi_y_chu, gia_tri, ho_tro)) in muc.into_iter().enumerate() {
            hang(ui, i == 0, nhan, goi_y_chu, |ui, id| {
                ui.add_enabled_ui(ho_tro, |ui| {
                    let mut b = *gia_tri;
                    if super::super::cong_tac(ui, &mut b, "").labelled_by(id).changed() {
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

/// Thẻ "Nơi lưu": đích lưu, thư mục ở máy (một giá trị chung với màn đầu), và với đích đám mây thì địa chỉ / bucket
/// (cấu hình), khoá truy cập (kho bí mật) và kiểm tra kết nối. Trả về `true` khi phần cấu hình không bí mật đổi.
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
    let TrangThaiScan { luu, chon_tm, nhap_access, nhap_bi_mat, co_khoa, .. } = st;
    the(ui, "Nơi lưu", Some("Cùng giá trị với ô Lưu vào ở màn đầu Scan Canon: sửa ở đâu cũng được."), None, |ui| {
        hang(ui, true, "Lưu vào", "PDF luôn được ghi ở máy trước; MinIO, Amazon S3, Google Cloud Storage tải thêm lên máy chủ sau khi lưu.", |ui, _| {
            let ds: Vec<(LoaiLuuTru, String)> = LoaiLuuTru::TAT_CA.iter().map(|l| (*l, l.ten().to_string())).collect();
            doi |= o_chon(ui, "Lưu vào", &mut luu.loai, &ds, RONG_O);
        });
        hang(ui, false, "Thư mục ở máy", "", |ui, id| {
            let rong = RONG_O - 80.0;
            doi |= ui.add(kh::o_nhap(&mut luu.thu_muc).desired_width(rong).hint_text("Chưa chọn thư mục")).labelled_by(id).changed();
            if ui.add(kh::nut_chan("Chọn…").min_size(egui::vec2(0.0, crate::giao_dien::chu_de::khung(24.0)))).clicked() && chon_tm.is_none() {
                *chon_tm = Some(chon_thu_muc_nen(&luu.thu_muc, ui.ctx()));
            }
        });
        let Some(d) = luu.dich_mut(loai) else { return };
        if loai == LoaiLuuTru::MinIo {
            hang(ui, false, "Địa chỉ máy chủ", "http được phép trong mạng LAN.", |ui, id| {
                doi |= ui.add(kh::o_nhap(&mut d.endpoint).desired_width(RONG_O).hint_text("http://192.168.1.10:9000")).labelled_by(id).changed();
            });
        }
        if loai == LoaiLuuTru::Gcs {
            hang(ui, false, "Địa chỉ máy chủ", "API XML tương thích S3, cố định.", |ui, _| {
                ui.label(RichText::new(&d.endpoint).size(crate::giao_dien::chu_de::co(12.0)).color(CHU_PHU));
            });
        } else {
            hang(ui, false, "Vùng (region)", if loai == LoaiLuuTru::MinIo { "Thường để us-east-1." } else { "Ví dụ ap-southeast-1." }, |ui, id| {
                doi |= ui.add(kh::o_nhap(&mut d.vung).desired_width(RONG_O)).labelled_by(id).changed();
            });
        }
        hang(ui, false, "Bucket", "", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut d.bucket).desired_width(RONG_O)).labelled_by(id).changed();
        });
        hang(ui, false, "Thư mục con", "Tiền tố trong bucket, có thể trống.", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut d.tien_to).desired_width(RONG_O).hint_text("vd quet/2026")).labelled_by(id).changed();
        });
        let (ten_khoa_truy_cap, ten_khoa_bi_mat) = if loai == LoaiLuuTru::Gcs { ("Khoá HMAC (Access key)", "Khoá HMAC bí mật (Secret)") } else { ("Khoá truy cập (Access key)", "Khoá bí mật (Secret key)") };
        hang(ui, false, ten_khoa_truy_cap, "Lưu trong Keychain / DPAPI, không ghi vào file cấu hình.", |ui, id| {
            ui.add(kh::o_nhap(nhap_access).desired_width(RONG_O)).labelled_by(id);
        });
        hang(ui, false, ten_khoa_bi_mat, "", |ui, id| {
            let goi_y = if *co_khoa { "Đã lưu — nhập để thay" } else { "Chưa có khoá" };
            ui.add(kh::o_nhap(nhap_bi_mat).password(true).desired_width(RONG_O).hint_text(goi_y)).labelled_by(id);
        });
    });
    // Nút khoá và kiểm tra nằm cuối thẻ, ngoài `the` để dùng được `st` nguyên vẹn
    if loai.la_may_chu() {
        ui.add_space(-6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(16.0);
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
            Some(Ok(c)) => ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.add(egui::Label::new(RichText::new(c).size(crate::giao_dien::chu_de::co(11.5)).color(XANH_LA)).wrap());
            }),
            Some(Err(c)) => ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.add(egui::Label::new(RichText::new(c).size(crate::giao_dien::chu_de::co(11.5)).color(DO)).wrap());
            }),
            None => ui.horizontal(|_| {}),
        };
        ui.add_space(crate::chuc_nang::cau_hinh::gui::KHE_THE);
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
