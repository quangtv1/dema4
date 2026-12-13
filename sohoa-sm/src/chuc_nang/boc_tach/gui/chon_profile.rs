//! Màn Bóc tách chọn PROFILE thay cho chọn mô hình: profile gói sẵn nguồn (Đầu vào) → mô hình (có trọng số) → Excel / Sheet.
//! Màn không duyệt chọn thư mục: mỗi nguồn của profile là một thư mục làm việc riêng — thư mục máy mở ngay, thư mục kho
//! đồng bộ về bộ đệm (dùng lại `nguon_kho`), các nguồn nạp lần lượt. Kết quả đọc, sao lưu, "Gần đây" vẫn theo từng thư mục;
//! chỉ lúc chạy cả profile mới gộp (`ket_qua/chay.rs`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui::{self, Color32, Rect, RichText, Sense};

use super::nguon_kho::KetQuaKho;
use super::{FilePdf, ManBocTach};

/// Nơi mở khi bấm "Xem kết quả".
pub(crate) enum NoiXem {
    Sheet(String),
    Excel(PathBuf),
}

use crate::chuc_nang::boc_tach::core::lan_chay;
use crate::chuc_nang::boc_tach::core::profile::{khoa_mo_hinh, tim, GioiHan, LoaiMoHinh, MoHinhKho, ProfileBocTach, ViTriNguon, MA_NHANH};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;

/// Tình trạng nạp một nguồn của profile.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TinhTrangNguon {
    Cho,
    Dang,
    San,
    Loi(String),
}

/// Một nguồn của profile đang mở trên màn: thư mục máy (với nguồn kho là bộ đệm đã đồng bộ) + danh sách file đã quét.
pub(crate) struct NguonLam {
    pub vi_tri: ViTriNguon,
    /// Tên ngắn: cột "Nguồn" của Excel / Sheet và chữ ở ô chọn nguồn (khác nhau giữa các nguồn của cùng profile).
    pub nhan: String,
    /// Thư mục máy làm việc; trống khi chưa nạp được.
    pub thu_muc: String,
    pub files: Vec<FilePdf>,
    pub tinh_trang: TinhTrangNguon,
    /// Mở thẳng thư mục máy `thu_muc` (bộ đệm kho đã tải trước đó, từ "Gần đây") mà không đồng bộ lại.
    pub khong_dong_bo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GiaiDoanNap {
    DongBo,
    Quet,
}

/// Đang nạp nguồn thứ `i` của profile.
pub(crate) struct NapNguon {
    i: usize,
    giai_doan: GiaiDoanNap,
}

/// Yêu cầu mở một thư mục từ ngoài (Gần đây, kéo thả, Scan Canon): chạy bằng profile mặc định, thư mục đó thay nguồn của
/// profile cho lần này (không sửa profile).
pub(crate) struct MoNgoai {
    pub thu_muc: String,
    /// Thư mục là bộ đệm của thư mục này trên kho.
    pub kho: Option<NguonKho>,
}

type KetQuaTungMo = Vec<(String, Result<(), String>)>;

/// Kết quả Kiểm tra kết nối: thử từng mô hình đang bật của profile.
pub(crate) enum KetNoi {
    Dang { nhan: Receiver<(String, Result<(), String>)>, tong: usize, da: KetQuaTungMo },
    Xong(KetQuaTungMo),
}

/// Màu / phông của 2 mẫu giao diện cho các ô của khối đầu vào.
pub(crate) struct KieuO {
    pub font: Option<egui::FontId>,
    pub xanh: Color32,
    pub do_: Color32,
    pub mo: Color32,
}

impl KieuO {
    pub(crate) fn chu(&self, s: impl Into<String>) -> RichText {
        let t = RichText::new(s);
        match &self.font {
            Some(f) => t.font(f.clone()),
            None => t,
        }
    }
}

/// Tên ngắn của nguồn: thư mục máy → tên thư mục; thư mục kho → đoạn cuối của tiền tố (không có → tên bucket).
/// Profile theo mã: profile trong danh sách hoặc profile chế độ Mặc định.
pub(crate) fn tim_profile<'a>(cfg: &'a CauHinhBocTach, ma: &str) -> Option<&'a ProfileBocTach> {
    if ma == MA_NHANH {
        return Some(&cfg.profile_nhanh);
    }
    cfg.ds_profile.iter().find(|p| p.ma == ma)
}

fn nhan_nguon(v: &ViTriNguon) -> String {
    match v {
        ViTriNguon::May { thu_muc } => Path::new(thu_muc.trim()).file_name().map_or_else(|| thu_muc.trim().to_string(), |s| s.to_string_lossy().into_owned()),
        ViTriNguon::Kho(k) => k.tien_to.split('/').rfind(|d| !d.is_empty()).map_or_else(|| k.bucket.clone(), str::to_string),
    }
}

/// Các nguồn đang bật của profile thành danh sách nguồn làm việc; trùng tên thì thêm số thứ tự để cột "Nguồn" không lẫn.
fn nguon_tu_profile(p: &ProfileBocTach) -> Vec<NguonLam> {
    let mut ds: Vec<NguonLam> = p
        .nguon
        .iter()
        .filter(|n| n.bat)
        .map(|n| {
            let thu_muc = match &n.vi_tri {
                ViTriNguon::May { thu_muc } => thu_muc.trim().to_string(),
                ViTriNguon::Kho(_) => String::new(),
            };
            NguonLam { vi_tri: n.vi_tri.clone(), nhan: nhan_nguon(&n.vi_tri), thu_muc, files: Vec::new(), tinh_trang: TinhTrangNguon::Cho, khong_dong_bo: false }
        })
        .collect();
    lam_nhan_duy_nhat(&mut ds);
    ds
}

fn lam_nhan_duy_nhat(ds: &mut [NguonLam]) {
    for i in 1..ds.len() {
        let da_co = ds[..i].iter().filter(|n| n.nhan == ds[i].nhan).count();
        if da_co > 0 {
            ds[i].nhan = format!("{} ({})", ds[i].nhan, da_co + 1);
        }
    }
}

impl ManBocTach {
    /// Các profile đang Dùng, ★ mặc định đứng đầu.
    pub(crate) fn ds_profile_dung(cfg: &CauHinhBocTach) -> Vec<&ProfileBocTach> {
        let mut ds: Vec<&ProfileBocTach> = cfg.ds_profile.iter().collect();
        ds.sort_by_key(|p| p.ma != cfg.profile_mac_dinh);
        ds
    }

    pub(crate) fn profile_hien_tai<'a>(&self, cfg: &'a CauHinhBocTach) -> Option<&'a ProfileBocTach> {
        tim_profile(cfg, self.profile.as_deref()?)
    }

    /// Đang ở chế độ Mặc định (1 nguồn + 1 mô hình chọn ngay trên màn).
    pub(crate) fn che_do_nhanh(&self) -> bool {
        self.profile.as_deref() == Some(MA_NHANH)
    }

    /// Profile gần nhất đã chọn (kể cả chế độ Mặc định) → ★ mặc định → profile Dùng đầu tiên.
    fn ma_profile_ban_dau(cfg: &CauHinhBocTach) -> Option<String> {
        let dung = |ma: &str| tim_profile(cfg, ma).is_some();
        [cfg.profile_chon.as_str(), cfg.profile_mac_dinh.as_str()].into_iter().find(|m| dung(m)).map(str::to_string).or_else(|| cfg.ds_profile.first().map(|p| p.ma.clone()))
    }

    /// Mở màn: chọn sẵn profile rồi nạp nguồn của nó.
    pub(crate) fn tu_chon_profile(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        // Người dùng vừa bấm ✕ bỏ lựa chọn: để trống cho chọn lại
        if self.bo_chon {
            self.profile = None;
            return;
        }
        match Self::ma_profile_ban_dau(cfg) {
            Some(ma) => self.dat_profile(&ma, cfg, ctx),
            None => self.profile = None,
        }
    }

    /// Người dùng chọn profile ở ô Profile: nhớ lại cho lần mở sau. Trả `true` khi Cấu hình đổi (cần ghi).
    pub(crate) fn chon_profile(&mut self, ma: &str, cfg: &mut CauHinhBocTach, ctx: &egui::Context) -> bool {
        if self.dang_chay() || (self.profile.as_deref() == Some(ma) && !self.ghi_de) {
            return false;
        }
        self.dat_profile(ma, cfg, ctx);
        let doi = cfg.profile_chon != ma;
        cfg.profile_chon = ma.to_string();
        doi
    }

    fn dat_profile(&mut self, ma: &str, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let Some(p) = tim_profile(cfg, ma) else { return };
        // Sang profile khác: Sheet chọn lúc chạy và Sheet đang đồng bộ là của profile cũ — ghi nốt rồi bỏ, để không ghi
        // nhầm sang Sheet đó và không nhớ nó vào "Sheet lần trước" của profile mới
        if self.profile.as_deref() != Some(ma) {
            self.chot_sheet(None);
            self.sheet.clear();
            self.sheet_dich = None;
            self.khong_sheet = false;
            self.tab_excel = None;
            self.excel_chon = None;
            self.sheet_tt = None;
        }
        self.bo_chon = false;
        self.profile = Some(ma.to_string());
        self.ghi_de = false;
        self.ket_noi = None;
        self.truong.bo_ket_qua_thu();
        self.nguon_da_nap = p.nguon.iter().filter(|n| n.bat).map(|n| n.vi_tri.clone()).collect();
        let nguon = nguon_tu_profile(p);
        self.nap_nguon(nguon, cfg, ctx);
    }

    /// Nạp lại các nguồn của profile đang chọn (đồng bộ lại nguồn kho để lấy file mới).
    pub(crate) fn nap_lai_nguon(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if self.dang_chay() {
            return;
        }
        if self.ghi_de {
            // Thư mục mở từ ngoài: chỉ quét lại (không đồng bộ lại kho)
            let nguon: Vec<NguonLam> = self.nguon_lam.drain(..).map(|n| NguonLam { files: Vec::new(), tinh_trang: TinhTrangNguon::Cho, ..n }).collect();
            self.nap_nguon(nguon, cfg, ctx);
        } else if let Some(p) = self.profile_hien_tai(cfg) {
            let nguon = nguon_tu_profile(p);
            self.nap_nguon(nguon, cfg, ctx);
        }
        self.doc_lai_sheet_tt(cfg, ctx);
    }

    /// Thay nút "Nạp lại": F5 quét lại mọi nguồn; quay lại cửa sổ app (vừa chép thêm PDF ở Finder / Explorer) thì tự quét
    /// lại khi mọi nguồn nằm trên máy và chỉ có 1 nguồn (nguồn kho phải gọi mạng, nhiều nguồn thì nạp lại làm mất nguồn
    /// đang xem — hai trường hợp này dùng F5). Không quét khi đang chạy / đang nạp.
    pub(crate) fn tu_nap_lai(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let focus = ctx.input(|i| i.viewport().focused);
        let quay_lai = focus == Some(true) && self.focus_truoc == Some(false);
        if focus.is_some() {
            self.focus_truoc = focus;
        }
        if self.dang_chay() || self.dang_nap() || self.profile.is_none() || self.nguon_lam.is_empty() {
            return;
        }
        // Quay lại app (thường là vừa sửa Sheet trên trình duyệt): đếm lại file chưa OK theo Sheet
        if quay_lai {
            self.doc_lai_sheet_tt(cfg, ctx);
        }
        let f5 = !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::F5));
        let mot_nguon_may = self.nguon_lam.len() == 1 && matches!(self.nguon_lam[0].vi_tri, ViTriNguon::May { .. });
        if f5 || (quay_lai && mot_nguon_may) {
            self.nap_lai_nguon(cfg, ctx);
        }
    }

    /// Mở thư mục từ ngoài bằng profile mặc định (thư mục đó là nguồn duy nhất của lần này).
    pub(crate) fn mo_ngoai(&mut self, m: MoNgoai, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        self.da_mac_dinh = true;
        let ma = [cfg.profile_mac_dinh.as_str(), self.profile.as_deref().unwrap_or("")].into_iter().find(|m| cfg.ds_profile.iter().any(|p| p.ma == *m)).map(str::to_string).or_else(|| Self::ma_profile_ban_dau(cfg));
        self.profile = ma;
        self.ghi_de = true;
        self.ket_noi = None;
        self.truong.bo_ket_qua_thu();
        self.nguon_da_nap = Vec::new();
        let vi_tri = match m.kho.filter(|k| cfg.kho.iter().any(|x| x.ma == k.ma_kho)) {
            Some(k) => ViTriNguon::Kho(k),
            None => ViTriNguon::May { thu_muc: m.thu_muc.clone() },
        };
        let nguon = NguonLam { nhan: nhan_nguon(&ViTriNguon::May { thu_muc: m.thu_muc.clone() }), vi_tri, thu_muc: m.thu_muc, files: Vec::new(), tinh_trang: TinhTrangNguon::Cho, khong_dong_bo: true };
        self.nap_nguon(vec![nguon], cfg, ctx);
    }

    /// Mỗi khung hình: profile bị tắt / xoá ở Cấu hình → về profile mặc định; nguồn của profile đổi (Sửa profile rồi quay lại)
    /// → nạp lại nguồn. Không làm gì khi đang chạy, đang nạp hay đang mở thư mục từ ngoài.
    pub(crate) fn theo_doi_profile(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if self.dang_chay() || self.nap.is_some() || self.ghi_de {
            return;
        }
        match self.profile_hien_tai(cfg) {
            Some(p) => {
                // Chỉ đổi vị trí nguồn mới nạp lại (sửa Nâng cao của đầu vào thì không)
                let nguon: Vec<ViTriNguon> = p.nguon.iter().filter(|n| n.bat).map(|n| n.vi_tri.clone()).collect();
                if nguon != self.nguon_da_nap {
                    let ma = p.ma.clone();
                    self.dat_profile(&ma, cfg, ctx);
                }
            }
            _ => {
                let cu = self.profile.clone();
                self.tu_chon_profile(cfg, ctx);
                if self.profile.is_none() && cu.is_some() {
                    self.nap_nguon(Vec::new(), cfg, ctx);
                }
            }
        }
    }

    /// Bỏ nguồn cũ, đặt danh sách nguồn mới và bắt đầu nạp từ nguồn đầu.
    pub(crate) fn nap_nguon(&mut self, nguon: Vec<NguonLam>, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if let Some(d) = self.dong_bo.take() {
            d.huy();
        }
        self.nap = None;
        self.nguon_lam = nguon;
        self.i_nguon = 0;
        self.nguon = None;
        self.la_kho = false;
        self.ket_qua_kho = None;
        self.excel = None;
        self.tong_ket = None;
        self.quet_thu_muc(String::new(), ctx);
        if !self.nguon_lam.is_empty() {
            self.bat_dau_nap(0, cfg, ctx);
        }
    }

    fn bat_dau_nap(&mut self, i: usize, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let (vi_tri, thu_muc, khong_dong_bo) = {
            let n = &mut self.nguon_lam[i];
            n.tinh_trang = TinhTrangNguon::Dang;
            (n.vi_tri.clone(), n.thu_muc.clone(), n.khong_dong_bo)
        };
        match vi_tri {
            ViTriNguon::May { .. } if thu_muc.trim().is_empty() => self.nap_loi(i, "Profile chưa có thư mục".into(), cfg, ctx),
            ViTriNguon::May { .. } => {
                self.nguon = None;
                self.ket_qua_kho = None;
                self.quet_thu_muc(thu_muc, ctx);
                self.nap = Some(NapNguon { i, giai_doan: GiaiDoanNap::Quet });
            }
            ViTriNguon::Kho(k) if khong_dong_bo => {
                self.nguon = Some(k);
                self.ket_qua_kho = None;
                self.quet_thu_muc(thu_muc, ctx);
                self.nap = Some(NapNguon { i, giai_doan: GiaiDoanNap::Quet });
            }
            ViTriNguon::Kho(k) => {
                self.nguon = Some(k);
                self.ket_qua_kho = None;
                self.quet_thu_muc(String::new(), ctx);
                self.nap = Some(NapNguon { i, giai_doan: GiaiDoanNap::DongBo });
                self.bam_dong_bo(cfg, ctx);
            }
        }
    }

    fn nap_loi(&mut self, i: usize, loi: String, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        self.nguon_lam[i].tinh_trang = TinhTrangNguon::Loi(loi);
        self.nap = Some(NapNguon { i, giai_doan: GiaiDoanNap::Quet });
        self.nap_tiep(cfg, ctx);
    }

    /// Mỗi khung hình (sau khi nhận kết quả quét / đồng bộ): nguồn đang nạp xong thì chuyển sang nguồn kế.
    pub(crate) fn tien_nap(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let Some((i, giai_doan)) = self.nap.as_ref().map(|n| (n.i, n.giai_doan)) else { return };
        match giai_doan {
            GiaiDoanNap::DongBo => {
                if self.dong_bo.is_some() {
                    return;
                }
                if self.quet.is_some() {
                    if let Some(n) = &mut self.nap {
                        n.giai_doan = GiaiDoanNap::Quet;
                    }
                    return;
                }
                // Đồng bộ xong mà không mở được bộ đệm (sai khoá, mất mạng khi chưa có bản tải trước, bấm Dừng)
                let loi = match &self.ket_qua_kho {
                    Some(KetQuaKho::Loi(e)) => e.clone(),
                    _ => "Không đồng bộ được nguồn trên kho".to_string(),
                };
                self.nap_loi(i, loi, cfg, ctx);
            }
            GiaiDoanNap::Quet => {
                if self.quet.is_some() {
                    return;
                }
                let loi = self.loi_quet.clone();
                let (thu_muc, files) = (self.thu_muc.clone(), self.files.clone());
                let n = &mut self.nguon_lam[i];
                n.tinh_trang = match loi {
                    Some(e) => TinhTrangNguon::Loi(e),
                    None => TinhTrangNguon::San,
                };
                n.thu_muc = thu_muc;
                n.files = files;
                self.nap_tiep(cfg, ctx);
            }
        }
    }

    fn nap_tiep(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let Some(nap) = self.nap.take() else { return };
        if nap.i + 1 < self.nguon_lam.len() {
            self.bat_dau_nap(nap.i + 1, cfg, ctx);
            return;
        }
        // Nạp hết: mở nguồn dùng được đầu tiên (đã quét sẵn, không quét lại)
        match self.nguon_lam.iter().position(|n| n.tinh_trang == TinhTrangNguon::San) {
            Some(j) => self.chuyen_nguon(j),
            None => self.quet_thu_muc(String::new(), ctx),
        }
    }

    /// Mở nguồn `j` làm thư mục đang xem (danh sách file lấy từ bản đã quét, kết quả đọc nạp lại từ thư mục đó).
    pub(crate) fn chuyen_nguon(&mut self, j: usize) {
        let Some(n) = self.nguon_lam.get(j) else { return };
        self.nguon = match &n.vi_tri {
            ViTriNguon::Kho(k) => Some(k.clone()),
            ViTriNguon::May { .. } => None,
        };
        self.la_kho = self.nguon.is_some();
        self.thu_muc = n.thu_muc.clone();
        self.files = n.files.clone();
        self.i_nguon = j;
        self.quet = None;
        self.loi_quet = None;
        self.truong.dat_lai_file();
        self.kq.i_xem = 0;
        self.excel = None;
        self.nap_ket_qua();
    }

    pub(crate) fn dang_nap(&self) -> bool {
        self.nap.is_some()
    }

    /// Profile đang chọn có nhiều hơn 1 nguồn (kết quả gộp vào 1 Excel / 1 tab Sheet có cột "Nguồn").
    pub(crate) fn nhieu_nguon(&self) -> bool {
        self.nguon_lam.len() >= 2
    }

    // ----- Kiểm tra kết nối -----

    /// Thử kết nối mọi mô hình đang bật của profile (mỗi mô hình 1 luồng).
    pub(crate) fn kiem_tra_ket_noi(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach, khoa: &std::collections::BTreeMap<String, String>) {
        let Some(p) = self.profile_hien_tai(cfg) else { return };
        let ds: Vec<(MoHinhKho, GioiHan, String)> = p.mo_hinh.iter().filter(|m| m.bat).filter_map(|m| tim(&cfg.ds_mo_hinh, &m.ma).map(|k| (k.clone(), m.gioi_han, khoa_mo_hinh(khoa, k).to_string()))).collect();
        if ds.is_empty() {
            self.thong_bao_ngan("Profile chưa bật mô hình đọc nào");
            return;
        }
        let (gui, nhan) = mpsc::channel();
        let tong = ds.len();
        for (k, gh, khoa) in ds {
            let (gui, ctx) = (gui.clone(), ctx.clone());
            std::thread::spawn(move || {
                let kq = if !k.da_cai(&khoa) {
                    Err("Chưa khai đủ thông số hoặc khoá (Cấu hình › Kho đám mây)".to_string())
                } else {
                    k.ket_noi(&gh, &khoa).liet_ke_model().map(|_| ()).map_err(|e| e.to_string())
                };
                let _ = gui.send((k.ten.clone(), kq));
                ctx.request_repaint();
            });
        }
        self.ket_noi = Some(KetNoi::Dang { nhan, tong, da: Vec::new() });
    }

    pub(crate) fn nhan_ket_noi(&mut self, ctx: &egui::Context) {
        let Some(KetNoi::Dang { nhan, tong, da }) = &mut self.ket_noi else { return };
        loop {
            match nhan.try_recv() {
                Ok(kq) => da.push(kq),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Luồng nào chết trước khi báo: coi là lỗi để không treo ở "Đang thử…"
                    while da.len() < *tong {
                        da.push(("Mô hình".into(), Err("luồng kiểm tra bị ngắt".into())));
                    }
                    break;
                }
            }
        }
        if da.len() >= *tong {
            let xong = std::mem::take(da);
            self.ket_noi = Some(KetNoi::Xong(xong));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub(crate) fn dang_thu_ket_noi(&self) -> bool {
        matches!(self.ket_noi, Some(KetNoi::Dang { .. }))
    }

    /// Nâng cao của đầu vào đang xem (profile đang chọn, theo vị trí nguồn); không tìm thấy → mặc định.
    pub(crate) fn nang_cao_nguon(&self, cfg: &CauHinhBocTach) -> crate::chuc_nang::boc_tach::core::profile::NangCaoNguon {
        let Some(vt) = self.nguon_lam.get(self.i_nguon).map(|n| &n.vi_tri) else { return Default::default() };
        self.profile_hien_tai(cfg).and_then(|p| p.nguon.iter().find(|n| &n.vi_tri == vt)).map(|n| n.nang_cao.clone()).unwrap_or_default()
    }

    /// Cách gửi file của đầu vào đang xem cho mô hình (trang, PDF / ảnh).
    pub(crate) fn anh_nguon(&self, cfg: &CauHinhBocTach) -> crate::chuc_nang::boc_tach::core::anh::CauHinhAnh {
        self.nang_cao_nguon(cfg).anh()
    }

    /// Nâng cao (sửa được) của đầu vào trên máy đang xem: profile đang chọn, nguồn cùng vị trí.
    pub(crate) fn nang_cao_nguon_mut<'a>(&self, cfg: &'a mut CauHinhBocTach) -> Option<&'a mut crate::chuc_nang::boc_tach::core::profile::NangCaoNguon> {
        let vt = self.nguon_lam.get(self.i_nguon).map(|n| n.vi_tri.clone())?;
        if !matches!(vt, ViTriNguon::May { .. }) {
            return None;
        }
        let ma = self.profile.as_deref()?;
        let p = if ma == MA_NHANH { &mut cfg.profile_nhanh } else { cfg.ds_profile.iter_mut().find(|p| p.ma == ma)? };
        p.nguon.iter_mut().find(|n| n.vi_tri == vt).map(|n| &mut n.nang_cao)
    }

    /// Có ít nhất một mô hình đang bật dùng được (hoặc profile lô đã khai đủ).
    pub(crate) fn co_mo_hinh(&self, cfg: &CauHinhBocTach, khoa: &std::collections::BTreeMap<String, String>) -> bool {
        let Some(p) = self.profile_hien_tai(cfg) else { return false };
        !lan_chay::mo_hinh_chay(p, &cfg.ds_mo_hinh, khoa).is_empty() || lan_chay::mo_hinh_lo(p, &cfg.ds_mo_hinh).is_some_and(|(k, _)| k.da_cai(""))
    }

    /// Profile đang chọn gửi theo lô (Gemini lô đang bật): chỉ chạy lô, không trộn mô hình khác.
    pub(crate) fn lo_bat(&self, cfg: &CauHinhBocTach) -> bool {
        self.profile_hien_tai(cfg).is_some_and(|p| p.la_lo(&cfg.ds_mo_hinh))
    }

    /// Mô hình đọc 1 file (Thử đọc / ReOCR): mô hình thường đầu tiên đang bật của profile; profile chỉ có lô → mô hình Gemini
    /// thường đầu tiên trong Kho. Trả (tên, kết nối, ảnh).
    pub(crate) fn mo_hinh_don(&self, cfg: &CauHinhBocTach, khoa: &std::collections::BTreeMap<String, String>) -> Option<(String, crate::chuc_nang::boc_tach::core::mo_hinh::KetNoi, crate::chuc_nang::boc_tach::core::anh::CauHinhAnh)> {
        let p = self.profile_hien_tai(cfg)?;
        if let Some(m) = lan_chay::mo_hinh_chay(p, &cfg.ds_mo_hinh, khoa).first() {
            return Some((m.kho.ten.clone(), m.kho.ket_noi(&m.ct.gioi_han, m.khoa), self.anh_nguon(cfg)));
        }
        if !p.la_lo(&cfg.ds_mo_hinh) {
            return None;
        }
        let k = cfg.ds_mo_hinh.iter().find(|k| k.loai == LoaiMoHinh::Gemini && k.da_cai(khoa_mo_hinh(khoa, k)))?;
        let gh = GioiHan::tu_mau(&cfg.nang_cao, LoaiMoHinh::Gemini);
        Some((k.ten.clone(), k.ket_noi(&gh, khoa_mo_hinh(khoa, k)), self.anh_nguon(cfg)))
    }

    /// Chữ tóm tắt mô hình đang bật của profile ("GPU-01 ×3 · Gemini ×1").
    pub(crate) fn ten_mo_hinh_profile(&self, cfg: &CauHinhBocTach) -> String {
        let Some(p) = self.profile_hien_tai(cfg) else { return "—".into() };
        let ds: Vec<String> = p.mo_hinh.iter().filter(|m| m.bat).filter_map(|m| tim(&cfg.ds_mo_hinh, &m.ma).map(|k| (k, m))).map(|(k, m)| if p.mo_hinh.iter().filter(|x| x.bat).count() > 1 { format!("{} ×{}", k.ten, m.trong_so) } else { k.ten.clone() }).collect();
        if ds.is_empty() { "—".into() } else { ds.join(" · ") }
    }

    /// Tóm tắt nơi ghi cho hộp xác nhận: Excel (theo số nguồn) và các Sheet đang bật.
    pub(crate) fn tom_tat_ghi_ra(&self, cfg: &CauHinhBocTach) -> String {
        let Some(p) = self.profile_hien_tai(cfg) else { return "—".into() };
        let excel = if self.nhieu_nguon() {
            let ten = if p.ten_excel.trim().is_empty() { format!("{}_<ngày giờ>", p.ten.trim()) } else { p.ten_excel.trim().to_string() };
            format!("{} · {ten}.xlsx", self.thu_muc_excel(cfg).display())
        } else {
            self.duong_dan_excel_mot_nguon(cfg).map_or_else(|| "—".to_string(), |f| f.display().to_string())
        };
        let n_sheet = p.sheet.iter().filter(|s| s.bat).count();
        if n_sheet > 0 { format!("{excel} · {n_sheet} Google Sheet") } else { excel }
    }

    /// Chữ hiện trong ô Kết quả (cả chế độ Mặc định lẫn profile): có Google Sheet → url Sheet (Sheet tạo mới chưa có url →
    /// "Google Sheet mới"); chọn Đường dẫn → thư mục ghi Excel; Cạnh gốc → thư mục cạnh nguồn + quy luật đặt tên file.
    pub(crate) fn noi_ghi_hien(&self, cfg: &CauHinhBocTach) -> String {
        let excel = self.noi_ghi_excel(cfg);
        // Giống prototype: "Google Sheet › tên › tab" khi ghi Sheet (Excel vẫn ghi kèm), không thì "Excel › file › tab"
        let Some((link, tab)) = self.sheet_co_san(cfg) else {
            return format!("Excel › {} › {}", Self::ten_file_cuoi(&excel), self.tab_excel_ghi());
        };
        let ten = match &self.sheet_dich {
            Some(c) if !c.ten.trim().is_empty() => c.ten.trim().to_string(),
            _ if link.trim().is_empty() => "Google Sheet mới".to_string(),
            _ => link.trim().to_string(),
        };
        format!("Google Sheet › {ten} › {tab} + Excel")
    }

    /// Phần tên file cuối của chữ đường dẫn Excel.
    fn ten_file_cuoi(duong_dan: &str) -> String {
        if !duong_dan.ends_with(".xlsx") {
            return duong_dan.to_string();
        }
        duong_dan.rsplit(['/', '\\']).next().unwrap_or(duong_dan).to_string()
    }

    /// Nơi ghi Excel dạng chữ: thư mục Đường dẫn của profile, hoặc Cạnh gốc theo mẫu tên.
    fn noi_ghi_excel(&self, cfg: &CauHinhBocTach) -> String {
        let Some(p) = self.profile_hien_tai(cfg) else { return "—".into() };
        if !p.thu_muc_excel.trim().is_empty() {
            return p.thu_muc_excel.trim().to_string();
        }
        let tach = std::path::MAIN_SEPARATOR;
        if self.nhieu_nguon() {
            let ten = if p.ten_excel.trim().is_empty() { format!("{}_<ngày giờ>", p.ten.trim()) } else { p.ten_excel.trim().to_string() };
            return format!("{}{tach}{ten}.xlsx", self.thu_muc_excel(cfg).display());
        }
        let mau = p.mau_excel(&cfg.mau_ten_excel);
        let cha = if self.thu_muc.trim().is_empty() {
            "Cạnh thư mục PDF".to_string()
        } else if self.nguon.is_some() || !cfg.thu_muc_mac_dinh.trim().is_empty() {
            self.thu_muc_excel(cfg).display().to_string()
        } else {
            Path::new(self.thu_muc.trim()).parent().map_or_else(|| self.thu_muc.trim().to_string(), |c| c.display().to_string())
        };
        format!("{cha}{tach}{mau}.xlsx")
    }

    /// Thư mục chứa file Excel sẽ ghi (lệnh "Mở thư mục Excel" trong ô Kết quả); chưa biết → `None`.
    pub(crate) fn thu_muc_ghi_excel(&self, cfg: &CauHinhBocTach) -> Option<PathBuf> {
        let p = self.profile_hien_tai(cfg)?;
        if !p.thu_muc_excel.trim().is_empty() {
            return Some(PathBuf::from(p.thu_muc_excel.trim()));
        }
        if self.nhieu_nguon() {
            return Some(self.thu_muc_excel(cfg));
        }
        self.duong_dan_excel_mot_nguon(cfg).and_then(|f| f.parent().map(Path::to_path_buf))
    }

    /// (Tên mô hình, nơi ghi) cho hộp xác nhận chạy.
    pub(crate) fn mo_hinh_va_ghi_ra(&self, cfg: &CauHinhBocTach) -> (String, String) {
        (self.ten_mo_hinh_profile(cfg), self.tom_tat_ghi_ra(cfg))
    }

    /// Link của Google Sheet đầu tiên đang bật trong profile (nút "Mở GSheet"); trống khi không có.
    pub(crate) fn link_sheet(&self, cfg: &CauHinhBocTach) -> String {
        if self.khong_sheet {
            return String::new();
        }
        // Đang / vừa ghi: link thật của lần chạy (gồm Sheet tạo mới trong thư mục Drive)
        if let Some(l) = self.sheet.iter().map(|s| s.link.lock().unwrap().clone()).find(|l| !l.is_empty()) {
            return l;
        }
        if let Some(c) = &self.sheet_dich {
            return c.link.clone();
        }
        let Some(p) = self.profile_hien_tai(cfg) else { return String::new() };
        p.sheet
            .iter()
            .filter(|s| s.bat)
            .map(|s| if s.la_cu() { cfg.ds_sheet.iter().find(|k| k.ma == s.ma).map_or_else(String::new, |k| k.link.trim().to_string()) } else { s.link.trim().to_string() })
            .find(|l| !l.is_empty())
            .unwrap_or_default()
    }

    /// Nơi xem lại kết quả khi chưa tắt app: Google Sheet nếu có link, không thì file Excel đã ghi. `None` khi chưa có kết quả
    /// nào hoặc chưa có nơi nào để mở.
    pub(crate) fn noi_xem_ket_qua(&self, cfg: &CauHinhBocTach) -> Option<NoiXem> {
        if !self.tt.iter().any(|t| matches!(t, super::ket_qua::TrangThai::Xong(_))) {
            return None;
        }
        let link = self.link_sheet(cfg);
        if !link.is_empty() {
            return Some(NoiXem::Sheet(link));
        }
        match &self.excel {
            Some(Ok(p)) if p.exists() => Some(NoiXem::Excel(p.clone())),
            _ => None,
        }
    }

    /// Mở nơi xem kết quả: Sheet trên trình duyệt, Excel bằng app mặc định của máy.
    pub(crate) fn mo_noi_xem(ctx: &egui::Context, noi: &NoiXem) {
        match noi {
            NoiXem::Sheet(link) => ctx.open_url(egui::OpenUrl::new_tab(link)),
            NoiXem::Excel(p) => crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(p),
        }
    }

    // ----- Giao diện dùng chung 2 mẫu -----

    /// Ô chọn Profile (mặc định đứng đầu) + trạng thái kiểm tra kết nối nằm trong ô. Trả mã profile vừa chọn.
    pub(crate) fn o_profile(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach, rong: f32, kieu: &KieuO) -> Option<String> {
        let ds = Self::ds_profile_dung(cfg);
        let mut chon = None;
        let mut mo_ch = false;
        let hien = self.profile_hien_tai(cfg).map_or_else(|| kieu.chu("— Chọn đầu vào: Mặc định hoặc profile —").color(kieu.mo), |p| kieu.chu(ten_profile(p, cfg)));
        ui.set_max_width(rong + 1.0);
        let ph = egui::ComboBox::from_id_salt("bt_profile").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong + 1.0).selected_text(hien).show_ui(ui, |ui| {
            if ui.selectable_label(self.che_do_nhanh(), "Mặc định — chọn 1 nguồn + 1 mô hình").clicked() {
                chon = Some(MA_NHANH.to_string());
            }
            ui.separator();
            for p in &ds {
                let ten = ten_profile(p, cfg);
                let mut r = ui.selectable_label(self.profile.as_deref() == Some(p.ma.as_str()), ten);
                if p.la_lo(&cfg.ds_mo_hinh) {
                    crate::giao_dien::hang_ds::ve_icon_lo(ui.painter(), egui::pos2(r.rect.right() - 12.0, r.rect.center().y));
                    r = r.on_hover_text(crate::giao_dien::hang_ds::CHU_LO);
                }
                if r.clicked() {
                    chon = Some(p.ma.clone());
                }
            }
            if ds.is_empty() {
                ui.label(kieu.chu("Chưa có profile nào đang Dùng").color(kieu.mo));
            }
            ui.separator();
            if ui.selectable_label(false, "Cấu hình profile…").clicked() {
                mo_ch = true;
            }
        });
        ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Profile"));
        let o = ph.response.rect;
        // Gửi theo lô hiện bằng ô tick "Theo lô" cạnh ô mô hình: không vẽ thêm đồng hồ trong ô
        self.ve_trang_thai_ket_noi(ui, o, kieu);
        if mo_ch {
            self.mo_cau_hinh = true;
        }
        chon
    }

    /// Trạng thái kiểm tra kết nối nằm bên phải trong ô Profile: "Đã kết nối" / "Lỗi kết nối (k/n)"; rê chuột xem từng mô hình.
    fn ve_trang_thai_ket_noi(&self, ui: &egui::Ui, o: Rect, kieu: &KieuO) {
        let Some(KetNoi::Xong(kq)) = &self.ket_noi else { return };
        let loi = kq.iter().filter(|(_, r)| r.is_err()).count();
        let (chu, mau) = if loi == 0 { ("Đã kết nối".to_string(), kieu.xanh) } else { (format!("Lỗi kết nối ({loi}/{})", kq.len()), kieu.do_) };
        let g = ui.painter().layout_no_wrap(chu, kieu.font.clone().unwrap_or_else(|| egui::FontId::proportional(12.0)), mau);
        // Chừa chỗ cho ✕ và mũi tên ở cuối ô
        let x = o.right() - 56.0 - g.size().x;
        ui.painter().circle_filled(egui::pos2(x - 8.0, o.center().y), 3.5, mau);
        let r = Rect::from_min_size(egui::pos2(x, o.center().y - g.size().y / 2.0), g.size());
        ui.painter().galley(r.min, g, mau);
        let chi_tiet: Vec<String> = kq.iter().map(|(ten, r)| match r {
            Ok(()) => format!("{ten}: kết nối được"),
            Err(e) => format!("{ten}: {e}"),
        }).collect();
        ui.interact(r.expand(4.0), ui.scope_id().with("bt_chi_tiet_kn"), Sense::hover()).on_hover_text(chi_tiet.join("\n"));
    }

    /// Chữ ô chọn nguồn: tên nguồn đang xem + số file; đang nạp / lỗi thì nói rõ.
    pub(crate) fn chu_o_nguon(&self) -> (String, bool) {
        if self.nguon_lam.is_empty() {
            return ("Profile chưa có nguồn".into(), true);
        }
        if let Some(n) = &self.nap {
            let ten = &self.nguon_lam[n.i].nhan;
            return (format!("Đang nạp {ten} ({}/{})…", n.i + 1, self.nguon_lam.len()), false);
        }
        match self.nguon_lam.get(self.i_nguon) {
            Some(n) if n.tinh_trang == TinhTrangNguon::San => (self.chu_nguon(self.i_nguon), false),
            Some(n) => (format!("{} — {}", n.nhan, chu_tinh_trang(&n.tinh_trang)), true),
            None => ("—".into(), true),
        }
    }

    fn chu_nguon(&self, j: usize) -> String {
        let n = &self.nguon_lam[j];
        let so = if j == self.i_nguon && n.tinh_trang == TinhTrangNguon::San { self.files.len() } else { n.files.len() };
        match &n.tinh_trang {
            TinhTrangNguon::San => format!("{} ({} file)", n.nhan, crate::giao_dien::dinh_dang::so_nguyen(so)),
            t => format!("{} — {}", n.nhan, chu_tinh_trang(t)),
        }
    }

    /// Ô chọn nguồn đang xem trong các nguồn của profile (nhiều nguồn = thanh chọn nguồn). Trả nguồn vừa chọn.
    pub(crate) fn o_nguon(&mut self, ui: &mut egui::Ui, rong: f32, kieu: &KieuO) -> Option<usize> {
        let (chu, loi) = self.chu_o_nguon();
        let mut chon = None;
        let khoa = self.dang_chay() || self.nap.is_some();
        let hien = if loi { kieu.chu(chu).color(kieu.do_) } else { kieu.chu(chu) };
        ui.set_max_width(rong + 1.0);
        let ph = ui.add_enabled_ui(!khoa, |ui| {
            egui::ComboBox::from_id_salt("bt_nguon_lam").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong + 1.0).selected_text(hien).show_ui(ui, |ui| {
                for j in 0..self.nguon_lam.len() {
                    let ok = self.nguon_lam[j].tinh_trang == TinhTrangNguon::San;
                    if ui.add_enabled(ok, egui::Button::selectable(j == self.i_nguon, self.chu_nguon(j))).on_disabled_hover_text("Nguồn này chưa nạp được").clicked() {
                        chon = Some(j);
                    }
                }
            })
        });
        let ten = if self.nguon_lam.is_empty() { String::new() } else { self.thu_muc.clone() };
        ph.inner.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Nguồn"));
        if !ten.is_empty() {
            ph.inner.response.on_hover_text(ten);
        }
        chon.filter(|&j| j != self.i_nguon)
    }
}

fn chu_tinh_trang(t: &TinhTrangNguon) -> String {
    match t {
        TinhTrangNguon::Cho => "chờ nạp".into(),
        TinhTrangNguon::Dang => "đang nạp".into(),
        TinhTrangNguon::San => "sẵn sàng".into(),
        TinhTrangNguon::Loi(e) => e.clone(),
    }
}

impl ManBocTach {
    /// Lý do màn chưa có thư mục nào để làm việc (profile không có nguồn / thư mục trống / nguồn lỗi), kèm việc cần làm.
    /// `None` khi đã có nguồn dùng được hoặc đang nạp.
    pub(crate) fn thieu_nguon(&self, cfg: &CauHinhBocTach) -> Option<String> {
        if self.nap.is_some() || self.quet.is_some() || self.nguon_lam.iter().any(|n| n.tinh_trang == TinhTrangNguon::San) {
            return None;
        }
        if self.profile_hien_tai(cfg).is_none() {
            return Some("Chưa có profile nào đang Dùng".to_string());
        }
        if self.nguon_lam.is_empty() {
            return Some("Profile chưa có nguồn nào đang bật".to_string());
        }
        let loi = self.nguon_lam.iter().find_map(|n| match &n.tinh_trang {
            TinhTrangNguon::Loi(e) => Some(e.clone()),
            _ => None,
        });
        Some(loi.unwrap_or_else(|| "Chưa nạp được nguồn nào của profile".to_string()))
    }
}

/// Tên profile trong ô chọn; profile mặc định ghi chữ (font giao diện không có ký tự ★).
fn ten_profile(p: &crate::chuc_nang::boc_tach::core::profile::ProfileBocTach, cfg: &CauHinhBocTach) -> String {
    if p.ma == cfg.profile_mac_dinh { format!("{} (mặc định)", p.ten) } else { p.ten.clone() }
}
