//! Thân chức năng Scan Canon trong trang Cấu hình, xếp thành các thẻ một cột: "Mặc định khi quét" (cùng giá trị với các ô
//! Tùy chỉnh ở màn đầu), "Nơi lưu" (một thư mục ở máy + kho đã đăng nhập nhận bản tải lên), "Đặt tên và chia file",
//! "Trang trắng" và "Nâng cao".
//!
//! Chỉ hồ sơ mặc định (`ho_so_chon`) được sửa ở đây vì màn đầu Scan Canon không cho đổi hồ sơ; các hồ sơ khác trong
//! cấu hình cũ vẫn được giữ nguyên khi ghi lại. Thư mục lưu thuộc nơi lưu, dùng chung với màn đầu và hộp Lưu; thư mục
//! trong hồ sơ cũ chỉ còn được đọc để chuyển sang nơi lưu khi nơi lưu chưa có thư mục.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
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
use crate::chuc_nang::scan_canon::gui::doc_ds_ho_so;
use crate::chung::cau_hinh::CauHinhScanCanon;
use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de::CHU_PHU;
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::duyet::{HopDuyet, KetQuaDuyet};
use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
use crate::giao_dien::khung_hop as kh;

/// Rộng chung của ô nhập và ô chọn trong các thẻ (ô số, ô dpi hẹp hơn).
const RONG_O: f32 = 260.0;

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
    /// Hộp đăng nhập kho / chọn thư mục trên kho đang mở.
    hop: Option<HopKho>,
    /// Bấm "Quản lý kho…": trang Cấu hình chuyển sang mục Kho đám mây (lấy bằng `take`).
    pub sang_kho: bool,
    /// Danh sách kho vừa đổi (đăng nhập): trang Cấu hình lưu ngay (lấy bằng `take`).
    pub kho_doi: bool,
}

/// Hộp về kho đang mở trong mục Scan Canon.
enum HopKho {
    DangNhap(HopDangNhap),
    NoiLuu(HopDuyet),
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

    /// Hộp về kho đang mở: "dang_nhap", "noi_luu" hoặc "" (cho test giao diện).
    #[cfg(test)]
    pub fn ten_hop(&self) -> &'static str {
        match &self.hop {
            Some(HopKho::DangNhap(_)) => "dang_nhap",
            Some(HopKho::NoiLuu(_)) => "noi_luu",
            None => "",
        }
    }

    /// Hộp chọn nơi lưu đã tải xong thư mục (nút xác nhận bật).
    #[cfg(test)]
    pub fn hop_san_sang(&self) -> bool {
        matches!(&self.hop, Some(HopKho::NoiLuu(h)) if h.san_sang())
    }

    /// Mở hộp chọn thư mục trên kho `ma` ở chỗ đã lưu lần trước (nếu cùng kho).
    fn chon_kho(&mut self, ds: &[KhoDangNhap], ma: &str) {
        let vi_tri = (self.luu.kho_ma == ma).then(|| self.luu.vi_tri.clone());
        let bm = self.kho();
        match kho_dam_may::mo_hop_cho_kho(&*bm, ds, ma, vi_tri) {
            Some(kho_dam_may::HopChoKho::NoiLuu(h)) => self.hop = Some(HopKho::NoiLuu(h)),
            Some(kho_dam_may::HopChoKho::KetNoi(h)) => self.hop = Some(HopKho::DangNhap(h)),
            None => {}
        }
    }

    /// Vẽ hộp về kho đang mở. Đăng nhập thêm kho vào `ds`; chọn xong nơi lưu thì đặt vào `luu`. `true` khi `luu` đổi.
    fn ve_hop(&mut self, ctx: &egui::Context, ds: &mut Vec<KhoDangNhap>) -> bool {
        let Some(hop) = self.hop.take() else { return false };
        let mut doi = false;
        let tiep = match hop {
            HopKho::DangNhap(mut h) => {
                let bm = self.kho();
                match h.ve(ctx, &bm, ds) {
                    KetQuaDangNhap::Mo => Some(HopKho::DangNhap(h)),
                    KetQuaDangNhap::Huy | KetQuaDangNhap::Xong => None,
                    KetQuaDangNhap::DaLuu(k) => {
                        match ds.iter_mut().find(|x| x.ma == k.ma) {
                            Some(x) => *x = k,
                            None => ds.push(k),
                        }
                        // Kho đã đăng nhập (khoá đã vào kho khoá) lưu vào cấu hình ngay, không chờ nút Lưu của Cấu hình
                        self.kho_doi = true;
                        Some(HopKho::DangNhap(h))
                    }
                    KetQuaDangNhap::Duyet(ma) => {
                        self.chon_kho(ds, &ma);
                        self.hop.take()
                    }
                }
            }
            HopKho::NoiLuu(mut h) => match h.ve(ctx) {
                KetQuaDuyet::Mo => Some(HopKho::NoiLuu(h)),
                KetQuaDuyet::NoiLuu(n) => {
                    if let Some(k) = ds.iter().find(|k| k.ma == n.ma_kho) {
                        self.luu.loai = k.loai;
                        self.luu.vi_tri = n.vi_tri();
                        self.luu.kho_ma = n.ma_kho;
                        doi = true;
                    }
                    None
                }
                KetQuaDuyet::Huy | KetQuaDuyet::Chon(_) => None,
            },
        };
        if self.hop.is_none() {
            self.hop = tiep;
        }
        doi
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
        let ds_kho = &mut self.nhap.boc_tach.kho;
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
            st.luu.nhan_thu_muc_cu(&st.ds[st.sua].thu_muc_dich, &crate::chuc_nang::scan_canon::core::ho_so::thu_muc_desktop());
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
        if ve_noi_luu(ui, st, ds_kho) {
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

/// Thẻ "Nơi lưu": ô Lưu vào (Ổ cứng / kho đã đăng nhập), thư mục ở máy (một giá trị chung với màn đầu) và, với kho, bucket
/// + thư mục trên kho chọn bằng chuột. Kho do mục Kho đám mây quản lý. Trả về `true` khi nơi lưu đổi.
fn ve_noi_luu(ui: &mut egui::Ui, st: &mut TrangThaiScan, ds_kho: &mut Vec<KhoDangNhap>) -> bool {
    let mut doi = st.ve_hop(ui.ctx(), ds_kho);
    let la_o_cung = st.luu.loai == LoaiLuuTru::OCung;
    let bm = st.kho();
    let (khoa_hien, muc) = kho_dam_may::muc_noi_luu(ds_kho, la_o_cung, &st.luu.kho_ma, &*bm);
    let mut chon = khoa_hien.clone();
    let kho_hien = if la_o_cung { None } else { ds_kho.iter().find(|k| k.ma == st.luu.kho_ma).cloned() };
    let (mut mo_chon_kho, mut sang_kho) = (None, false);
    let TrangThaiScan { luu, chon_tm, .. } = &mut *st;
    the(ui, "Nơi lưu", Some("Cùng giá trị với ô Lưu vào ở màn đầu Scan Canon: sửa ở đâu cũng được."), None, |ui| {
        hang(ui, true, "Lưu vào", "PDF luôn được ghi ở máy trước; chọn một kho đã đăng nhập để tải thêm lên sau khi lưu. Kho dùng chung với Bóc tách.", |ui, _| {
            o_chon(ui, "Lưu vào", &mut chon, &muc, RONG_O);
        });
        hang(ui, false, "Thư mục ở máy", "", |ui, id| {
            doi |= ui.add(kh::o_nhap(&mut luu.thu_muc).desired_width(RONG_O - 80.0).hint_text("Chưa chọn thư mục")).labelled_by(id).changed();
            if ui.add(kh::nut_chan("Chọn…").min_size(egui::vec2(0.0, crate::giao_dien::chu_de::khung(24.0)))).clicked() && chon_tm.is_none() {
                *chon_tm = Some(chon_thu_muc_nen(&luu.thu_muc, ui.ctx()));
            }
        });
        if !la_o_cung {
            hang(ui, false, "Thư mục trên kho", "Bucket và thư mục nhận PDF; chọn bằng chuột, có thể tạo thư mục mới.", |ui, _| {
                let chu = match (&kho_hien, luu.vi_tri.bucket.trim().is_empty()) {
                    (Some(k), false) => k.duong_dan(&luu.vi_tri),
                    (Some(_), true) => "Chưa chọn".to_string(),
                    (None, _) => "Kho này đã đăng xuất".to_string(),
                };
                ui.add(egui::Label::new(RichText::new(&chu).color(CHU_PHU)).truncate()).on_hover_text(&chu);
                if let Some(k) = &kho_hien {
                    if nut(ui, "Chọn thư mục…", true) {
                        mo_chon_kho = Some(k.ma.clone());
                    }
                }
                if nut(ui, "Quản lý kho…", true) {
                    sang_kho = true;
                }
            });
        }
    });
    if chon != khoa_hien {
        match kho_dam_may::lua_chon_tu_khoa(&chon) {
            Some(LuaChonNoi::MucDau) => {
                st.luu.loai = LoaiLuuTru::OCung;
                doi = true;
            }
            Some(LuaChonNoi::DangNhap) => {
                if st.hop.is_none() {
                    st.hop = Some(HopKho::DangNhap(HopDangNhap::moi()));
                }
            }
            Some(LuaChonNoi::Kho(ma)) => st.chon_kho(ds_kho, &ma),
            None => {}
        }
    }
    if let Some(ma) = mo_chon_kho {
        st.chon_kho(ds_kho, &ma);
    }
    st.sang_kho |= sang_kho;
    doi
}
