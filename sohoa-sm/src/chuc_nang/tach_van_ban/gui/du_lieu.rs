//! Mở / phân tích thư mục nền, lưu nhãn vào kho, phiên làm việc và cache của màn Tách.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::chung::phan_tich::hang_doi::{self, HangDoi, SuKienPhanTich, ViecTrang};
use crate::chuc_nang::tach_van_ban::core::dem_thao_tac::{self, DemThaoTac};
use crate::chuc_nang::tach_van_ban::core::nhan;
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{self, LanXoa};
use crate::chuc_nang::tach_van_ban::core::phan_tich::gan_nhan;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich;
use crate::chung::cau_hinh::CauHinh;
use crate::chung::du_lieu_an::thu_muc_an;
use crate::giao_dien::dinh_dang::gio_phut_giay;

use super::{cot_trai, kem_duoi, ten_hien_ho_so, Chay, KetQuaVe, ManTach, Tab, XemTruoc, SU_KIEN_MOI_KHUNG};
use super::anh_nho::KhoaAnh;
use super::bang_trang::{BangTrang, Loc};
use super::chon::BoChon;

/// Gom các lần lưu tự động của lần xoá ghim.
pub(super) const GOM_LUU: std::time::Duration = std::time::Duration::from_millis(1000);

impl ManTach {
    /// Giả lập đang đọc thư mục (kênh không bao giờ trả) — cho test khoá menu.
    #[cfg(test)]
    pub fn gia_dang_chay(&mut self) {
        let (gui, nhan) = mpsc::channel();
        std::mem::forget(gui);
        self.chay = Some(Chay::Mo { nhan, dung: Arc::new(AtomicBool::new(false)) });
    }

    #[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
    pub fn thu_tu_hien(&self) -> &[u32] {
        &self.thu_tu
    }

    /// Đang phân tích hoặc đang tách (khoá menu, Cấu hình, nút Phân tích).
    pub fn dang_chay(&self) -> bool {
        self.chay.is_some() || self.tach.is_some()
    }

    pub fn da_phan_tich(&self) -> bool {
        self.bang.is_some()
    }

    pub(super) fn bao(&mut self, s: impl Into<String>) {
        self.bao = Some((s.into(), Instant::now()));
    }

    /// Có sửa tay (nhãn, góc, cờ duyệt, thứ tự trang) → Phân tích lại phải hỏi.
    pub(super) fn co_sua_tay(&self) -> bool {
        self.bang.as_ref().is_some_and(|b| b.trang.iter().any(|t| t.sua != Default::default()) || b.co_doi_thu_tu())
    }

    /// Có lần xoá ghim (vùng xoá / nét bút) ở bất kỳ hồ sơ nào.
    pub(super) fn co_xoa_ghim(&self) -> bool {
        self.bang.as_ref().is_some_and(|b| (0..b.ho_so.len()).any(|h| !b.xoa_ghim(h).is_empty()))
    }

    /// Phân tích lại phải hỏi: đã có thao tác đếm, sửa tay hoặc lần xoá ghim.
    pub(super) fn can_hoi_phan_tich_lai(&self) -> bool {
        self.dem.tong > 0 || self.co_sua_tay() || self.co_xoa_ghim()
    }

    /// Một thao tác sửa của người dùng (không tính hoàn tác / làm lại, không tính thao tác chỉ xem): +1, ghi kho ở
    /// lần lưu kế (cùng nhịp lưu nhãn).
    pub(super) fn dem_them(&mut self) {
        self.dem.them(dem_thao_tac::bay_gio_giay());
        self.dem_doi = true;
    }

    // ---- Phân tích ----

    pub(crate) fn bam_phan_tich(&mut self, ch: &CauHinhPhanTich) {
        if let Some(chay) = &self.chay {
            match chay {
                Chay::Mo { dung, .. } => dung.store(true, std::sync::atomic::Ordering::Relaxed),
                Chay::PhanTich { hang, .. } => hang.dung(),
            }
            return;
        }
        // Đã dừng giữa chừng: chạy nốt trang còn thiếu, không xoá kết quả / nhãn
        if self.pt_do_dang && self.da_phan_tich() {
            self.pt_do_dang = false;
            self.bat_dau_pt = Some(Instant::now());
            self.chay_phan_con_thieu(ch);
            return;
        }
        if self.da_phan_tich() && self.can_hoi_phan_tich_lai() {
            self.hoi_phan_tich_lai = true;
            return;
        }
        let lam_lai = self.da_phan_tich();
        self.bat_dau(ch, lam_lai);
    }

    /// Nút Cập nhật (thư mục đã chọn): quét lại cả cây thư mục. Chưa Phân tích → chỉ làm mới danh sách cột trái.
    /// Đã Phân tích → lưu nhãn rồi mở lại thư mục: hồ sơ cũ giữ nguyên kết quả / nhãn / duyệt (theo id nội dung
    /// trong kho), chỉ phân tích file mới thêm, file đã xoá khỏi thư mục rơi khỏi danh sách và mọi tổng tính lại.
    pub(crate) fn bam_cap_nhat(&mut self, ch: &CauHinhPhanTich) {
        if self.chay.is_some() || self.tach.is_some() {
            return;
        }
        if !self.da_phan_tich() {
            self.xem_truoc.thu_muc.clear(); // khung sau quét lại xem trước
            return;
        }
        if self.hoi_truoc_khi_roi(super::ViecChoLuu::CapNhat) {
            return;
        }
        self.ghi_cache();
        // Ô đường dẫn đã sửa sang thư mục khác (chưa rời ô) → mở thư mục mới như bình thường, không so thêm / bớt
        let cung_thu_muc = self.phien.as_ref().is_some_and(|p| p.goc == Path::new(self.thu_muc.trim()));
        self.cap_nhat_tu = cung_thu_muc.then(|| self.bang.as_ref().map(|b| b.ho_so.clone())).flatten();
        self.bat_dau(ch, false);
    }

    /// Mở thư mục (dùng cache + nhãn đã lưu) hoặc làm lại từ đầu (bỏ cache, nhãn, góc xoay).
    pub(super) fn bat_dau(&mut self, ch: &CauHinhPhanTich, lam_lai: bool) {
        let goc = PathBuf::from(self.thu_muc.trim());
        self.pt_do_dang = false;
        if !goc.is_dir() {
            self.trang_thai = "Thư mục không tồn tại".into();
            self.cap_nhat_tu = None; // không mở được: lần mở sau không phải Cập nhật
            return;
        }
        self.bang = None;
        self.dat_lai_cat();
        self.phien = None;
        self.anh = None;
        self.dat_lai_anh_sua();
        self.vi_tri_loc.clear();
        self.chon = BoChon::default();
        self.loc = Loc::TatCa;
        self.loc_menu = Loc::TatCa;
        self.ho_so_loc = None;
        self.khoa_thu_tu = None;
        self.loc_hs.dat_lai();
        self.tab = Tab::HoSo;
        self.nhay_het = false;
        self.trang_thai = "Đang đọc thư mục…".into();
        self.bat_dau_pt = Some(Instant::now());
        self.khong_ghi_cache = false;
        self.da_tach = None;
        self.hoi_phien_dang_do = None;
        if lam_lai {
            // Luồng nền xoá lần xoá ghim + đặt bộ đếm trong kho; bộ nhớ đặt lại ngay
            self.dem = DemThaoTac { tong: 0, luc_cuoi: dem_thao_tac::bay_gio_giay() };
            self.dem_doi = false;
        }
        let (gui, nhan) = mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let dung2 = dung.clone();
        let _ = ch;
        // Luôn duyệt lại cả cây thư mục lúc bấm Phân tích (không dùng danh sách xem trước): file / thư mục con chép
        // thêm hay Google Drive tải về sau lúc chọn thư mục vẫn được tính.
        // Phân tích lại: bỏ kết quả phân tích + bia mộ nhãn trong kho (theo id các PDF) ở luồng nền, trước khi đọc
        std::thread::spawn(move || {
            let _ = gui.send(PhienPhanTich::mo_lam_lai(&goc, &dung2, lam_lai));
        });
        self.chay = Some(Chay::Mo { nhan, dung });
    }

    pub(super) fn da_mo(&mut self, mut phien: PhienPhanTich, ch: &CauHinhPhanTich) {
        // Nhãn, góc xoay, cờ duyệt, mốc của từng PDF từ kho (theo id nội dung). PDF trùng id mà khác số trang → bỏ qua
        // (không gắn nhãn của file khác).
        let (mut nf, mut xf) = (nhan::BangNhan::new(), nhan::BangXoay::new());
        let mut thu_tu_luu: Vec<(usize, Vec<u32>)> = Vec::new();
        let dem_kho: DemThaoTac;
        let mut xoa_ghim_luu: Vec<(usize, Vec<LanXoa>)> = Vec::new();
        self.moc_kho.clear();
        self.id_bo_qua.clear();
        {
            let mut k = crate::chung::kho::kho();
            dem_kho = dem_thao_tac::doc(&mut k, &phien.goc);
            for (i, h) in phien.ho_so.iter_mut().enumerate() {
                h.trang.iter_mut().for_each(|t| t.trang_thai = 0);
                let Some(id) = h.id else { continue };
                // Lần xoá ghim theo id nội dung, độc lập với nhãn (không mất khi Phân tích lại)
                if h.loi.is_none() {
                    let d = xoa_ghim_trang::doc_kho(&mut k, id);
                    if !d.lan.is_empty() {
                        xoa_ghim_luu.push((i, d.lan));
                    }
                }
                let Some(bt) = k.tach(id) else { continue };
                // Khác số trang → file khác trùng id: không gắn nhãn, không ghi đè
                if h.loi.is_none() && bt.so_trang != 0 && bt.so_trang as usize != h.trang.len() {
                    self.id_bo_qua.insert(id);
                    continue;
                }
                self.moc_kho.insert(id, (bt.luc, bt.chu_ky));
                // Bia mộ (Phân tích lại) → nhãn tự động
                if bt.bia_mo || h.loi.is_some() {
                    continue;
                }
                for (so, d) in &bt.duyet {
                    if let Some(t) = h.trang.get_mut(so.wrapping_sub(1)) {
                        t.trang_thai = *d;
                    }
                }
                if !bt.thu_tu.is_empty() {
                    thu_tu_luu.push((i, bt.thu_tu));
                }
                nf.insert(h.tuong_doi.clone(), bt.nhan);
                xf.insert(h.tuong_doi.clone(), bt.xoay);
            }
        }
        let mut bang = BangTrang::tu_phien(&phien, ch, &nf, &xf);
        // Thứ tự trang đã lưu: chỉ nhận hoán vị đủ trang của hồ sơ (PDF bị thay bản khác đã có id khác nên không tới đây)
        for (h, ds) in &thu_tu_luu {
            bang.nap_thu_tu(*h, ds);
        }
        for (h, lan) in xoa_ghim_luu {
            bang.nap_xoa_ghim(h, lan);
        }
        self.ck_xoa_da_ghi = (0..bang.ho_so.len()).map(|h| (bang.ho_so[h].clone(), bang.chu_ky_xoa_ghim(h))).collect();
        // Chữ ký lúc mở (nhãn đang hiện, kể cả tự động): lần lưu sau chỉ ghi PDF có chữ ký khác
        let ck = bang.chu_ky_ho_so(false);
        self.ck_da_ghi = ck.into_iter().collect();
        self.ten_hien = ten_hien_ho_so(&bang.ho_so);
        self.ten_cot = kem_duoi(&self.ten_hien, &bang.ho_so);
        self.bang = Some(bang);
        self.dat_lai_cat();
        self.phien = Some(phien);
        self.chay = None;
        // Thư mục làm dở: bộ đếm đã lưu > 0 → hỏi làm tiếp hay làm lại (sau Phân tích lại bộ đếm là 0 nên không hỏi)
        self.dem = dem_kho;
        self.dem_doi = false;
        self.hoi_phien_dang_do = (dem_kho.tong > 0).then_some(dem_kho);
        if let Some(n) = self.phien.as_ref().map(|p| p.giu_nhan_trung).filter(|&n| n > 0) {
            self.bao(format!("Phân tích lại: giữ nhãn sửa tay của {n} file giống hệt file ở thư mục khác (dùng chung dữ liệu) — muốn làm lại các file đó thì gán lại nhãn tay"));
        }
        // Cập nhật: đang làm dở chính thư mục này nên không hỏi làm tiếp / làm lại; báo số file thêm / bớt
        if let Some(cu) = self.cap_nhat_tu.take() {
            self.hoi_phien_dang_do = None;
            if let Some(b) = &self.bang {
                let cu: std::collections::HashSet<&String> = cu.iter().collect();
                let moi: std::collections::HashSet<&String> = b.ho_so.iter().collect();
                let (them, bot) = (moi.difference(&cu).count(), cu.difference(&moi).count());
                self.bao(if them + bot == 0 { "Cập nhật: thư mục không có file mới / file bị xoá".to_string() } else { format!("Cập nhật: thêm {them} file mới, bỏ {bot} file đã xoá") });
            }
        }
        self.chay_phan_con_thieu(ch);
    }

    /// Phân tích nền các trang còn thiếu kết quả theo Cấu hình `ch` (mở thư mục, hoặc vừa bật thêm loại quét /
    /// tăng độ tin cậy hướng trang).
    pub(super) fn chay_phan_con_thieu(&mut self, ch: &CauHinhPhanTich) {
        let Some(phien) = &self.phien else { return };
        let viec = phien.viec_con_thieu(ch);
        let tong = viec.len();
        let bat_dau = self.bat_dau_pt.take().unwrap_or_else(Instant::now);
        if tong == 0 {
            self.trang_thai = format!("Phân tích xong ({}){}", gio_phut_giay(bat_dau.elapsed()), self.chu_ho_so_loi());
            return;
        }
        let so_luong = hang_doi::so_luong_mac_dinh();
        let (gui, nhan) = mpsc::channel();
        self.tien_do_hs = cot_trai::TienDoHoSo::moi(phien.ho_so.len(), viec.iter().map(|v| v.file));
        self.hs_pt_cuon = None;
        let xep = hang_doi::XepThuTu::moi(viec.clone());
        let hang = HangDoi::moi(viec);
        hang_doi::chay(hang.clone(), Arc::new(phien.duong_dan_pdf()), ch.clone(), so_luong, gui);
        self.chay = Some(Chay::PhanTich { nhan, hang, tong, xong: 0, loi: 0, bat_dau, xep, ghi_luc: Instant::now() });
    }

    pub(super) fn nhan_su_kien(&mut self, ch: &CauHinhPhanTich, ctx: Option<&egui::Context>) {
        match &mut self.chay {
            None => {}
            Some(Chay::Mo { nhan, dung }) => match nhan.try_recv() {
                Ok(_) if dung.load(std::sync::atomic::Ordering::Relaxed) => {
                    // Dừng giữa lúc duyệt cây: danh sách chưa đủ → không mở (file chưa duyệt tới sẽ bị bỏ khi tách)
                    self.chay = None;
                    self.cap_nhat_tu = None;
                    self.bat_dau_pt = None;
                    self.trang_thai = "Đã dừng đọc thư mục — bấm Phân tích để đọc lại".into();
                }
                Ok(phien) => self.da_mo(phien, ch),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.chay = None;
                    self.trang_thai = "Không đọc được thư mục".into();
                }
            },
            Some(Chay::PhanTich { nhan, hang, tong, xong, loi, bat_dau, xep, ghi_luc }) => {
                let (Some(phien), Some(bang)) = (self.phien.as_mut(), self.bang.as_mut()) else { return };
                let mut ket_thuc = false;
                let mut toi_luot: Vec<(ViecTrang, KetQuaVe)> = Vec::new();
                for _ in 0..SU_KIEN_MOI_KHUNG {
                    match nhan.try_recv() {
                        Ok(SuKienPhanTich::Trang { viec, kq, anh_nho, .. }) => toi_luot.extend(xep.nhan(viec, KetQuaVe::Trang(kq, anh_nho))),
                        Ok(SuKienPhanTich::Loi { viec, .. }) => toi_luot.extend(xep.nhan(viec, KetQuaVe::Loi)),
                        Ok(SuKienPhanTich::Xong) | Err(TryRecvError::Disconnected) => {
                            ket_thuc = true;
                            toi_luot.extend(xep.het());
                            break;
                        }
                        Err(TryRecvError::Empty) => break,
                    }
                }
                // Nhiều luồng phân tích song song, nhưng nhãn / tiến độ hiện lần lượt theo thứ tự hồ sơ, trang
                for (viec, kq) in toi_luot {
                    *xong += 1;
                    self.tien_do_hs.nhan(viec.file);
                    match kq {
                        KetQuaVe::Trang(kq, anh_nho) => {
                            let k = bang.chi_so(viec.file, viec.trang);
                            // Ảnh xám của phân tích: dùng luôn cho ô đang hiện (đỡ render lại)
                            if let (Some(a), Some(anh), Some(ctx)) = (anh_nho, self.anh.as_mut(), ctx) {
                                if a.kenh == 1 && self.dang_xem.contains(&k) {
                                    anh.them_anh_xam(ctx, KhoaAnh { trang: k, bac: 0 }, a.rong, a.cao, &a.du_lieu);
                                }
                            }
                            bang.dat_tu_dong(k, gan_nhan(&kq, ch));
                            phien.nhan_ket_qua(viec, kq);
                        }
                        KetQuaVe::Loi => *loi += 1,
                    }
                }
                // Kết quả phân tích ghi vào kho ~mỗi giây (tắt máy giữa chừng chỉ mất phần chưa ghi)
                if !ket_thuc && ghi_luc.elapsed() >= Duration::from_secs(1) {
                    phien.ghi_cache();
                    *ghi_luc = Instant::now();
                    self.cho_luu_kho = true;
                }
                if ket_thuc {
                    let (da_dung, phan_tram, loi, tg) = (hang.da_dung(), *xong * 100 / (*tong).max(1), *loi, gio_phut_giay(bat_dau.elapsed()));
                    phien.ghi_cache();
                    self.cho_luu_kho = true;
                    self.chay = None;
                    self.tien_do_hs.ket_thuc();
                    self.nhay_het = !da_dung;
                    self.pt_do_dang = da_dung;
                    self.trang_thai = if da_dung { format!("Đã dừng ở {phan_tram}% ({tg})") } else { format!("Phân tích xong ({tg})") };
                    if loi > 0 {
                        self.trang_thai += &format!(" · {loi} trang lỗi");
                    }
                    self.trang_thai += &self.chu_ho_so_loi();
                }
            }
        }
        // Nhãn tự động của trang vừa phân tích → kho cùng kết quả phân tích (không có sửa tay chưa lưu)
        if std::mem::take(&mut self.cho_luu_kho) && !self.chua_luu() {
            let _ = self.luu_vao_kho(false);
        }
    }

    /// Màn đầu: chưa có đầu vào đã chốt (thư mục, bảng phân tích, đang chạy) và ô thư mục không đang được gõ.
    /// Không dựa vào chữ trong ô, để xoá hết đường dẫn ở màn làm việc không đẩy người dùng về màn đầu.
    pub(crate) fn man_dau(&self) -> bool {
        self.thu_muc.trim().is_empty() && !self.dang_go_tm && self.bang.is_none() && self.chay.is_none() && self.xem_truoc.thu_muc.is_empty()
    }

    /// Mở một đường dẫn kéo thả / dán / chọn từ màn đầu: chỉ nhận thư mục (như nút Chọn: điền thư mục, cột trái quét
    /// tên PDF; Phân tích do người bấm). `false` = sai loại.
    pub(crate) fn mo_duong_dan(&mut self, p: std::path::PathBuf) -> bool {
        if !p.is_dir() {
            return false;
        }
        self.thu_muc = p.display().to_string();
        true
    }

    /// Chọn / gõ thư mục khi chưa Phân tích: quét nền tên các PDF (+ số trang nếu đã có cache) để hiện ngay ở cột trái.
    pub(super) fn cap_nhat_xem_truoc(&mut self) {
        if let Some(nhan) = &self.chon_tm {
            match nhan.try_recv() {
                Ok(p) => {
                    self.chon_tm = None;
                    if let Some(p) = p {
                        self.thu_muc = p.display().to_string();
                    }
                }
                Err(TryRecvError::Disconnected) => self.chon_tm = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Đổi sang thư mục khác (gõ xong / chọn xong) khi đang mở thư mục cũ: lưu nhãn + cache rồi bỏ phiên cũ
        if !self.dang_go_tm && self.chay.is_none() && self.tach.is_none() {
            if let Some(goc) = self.phien.as_ref().map(|p| p.goc.clone()) {
                if Path::new(self.thu_muc.trim()) != goc && !self.hoi_truoc_khi_roi(super::ViecChoLuu::DoiThuMuc) {
                    self.ghi_cache();
                    self.bang = None;
                    self.dat_lai_cat();
                    self.phien = None;
                    self.anh = None;
                    self.dat_lai_anh_sua();
                    self.vi_tri_loc.clear();
                    self.chon = BoChon::default();
                    self.chon_vb = BoChon::default();
                    self.loc = Loc::TatCa;
                    self.loc_menu = Loc::TatCa;
                    self.ho_so_loc = None;
                    self.khoa_thu_tu = None;
                    self.khoa_ds_vb = None;
                    self.ds_vb.clear();
                    self.trang_thai.clear();
                    self.xem_truoc.thu_muc.clear();
                }
            }
        }
        if self.dang_go_tm {
            return;
        }
        let x = &mut self.xem_truoc;
        if let Some(nhan) = &x.nhan {
            use crate::chuc_nang::tach_van_ban::core::phien::XemTruocSuKien;
            let goc = PathBuf::from(&x.thu_muc);
            let mut moi = false;
            loop {
                match nhan.try_recv() {
                    Ok(XemTruocSuKien::Them(ds)) => {
                        x.tuong_doi.extend(ds.iter().map(|p| nhan::duong_dan_ghi(&goc, p)));
                        x.so_trang.extend(ds.iter().map(|_| None));
                        x.pdf.extend(ds);
                        moi = true;
                    }
                    Ok(XemTruocSuKien::DaDuyet) => {
                        x.da_duyet = true;
                        moi = true;
                        x.luc_tinh_ten = None;
                    }
                    Ok(XemTruocSuKien::SoTrang(so)) => {
                        if so.len() == x.so_trang.len() {
                            x.so_trang = so;
                        }
                        x.nhan = None;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        x.nhan = None;
                        break;
                    }
                }
            }
            if moi && (x.da_duyet || x.luc_tinh_ten.is_none_or(|t| t.elapsed() > Duration::from_millis(200))) {
                x.ten = kem_duoi(&ten_hien_ho_so(&x.tuong_doi), &x.tuong_doi);
                x.luc_tinh_ten = Some(Instant::now());
            }
        }
        let tm = self.thu_muc.trim();
        if self.bang.is_some() || self.chay.is_some() || tm == x.thu_muc {
            return;
        }
        *x = XemTruoc { thu_muc: tm.to_string(), ..Default::default() };
        let goc = PathBuf::from(tm);
        if tm.is_empty() || !goc.is_dir() {
            return;
        }
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || PhienPhanTich::xem_truoc(&goc, &AtomicBool::new(false), &gui));
        x.nhan = Some(nhan);
    }

    /// Hồ sơ vừa phân tích xong → lưới cuộn tới ảnh cuối của hồ sơ đó (giữa vùng nhìn), trừ khi người dùng vừa
    /// chạm lưới trong 5 s hoặc đang lọc hồ sơ khác. Mỗi hồ sơ 1 lần nên nhẹ (lưới chỉ vẽ ô đang hiện).
    /// Đuôi dòng trạng thái: số hồ sơ không mở được (lý do hiện khi di chuột vào tên ở cột trái).
    pub(super) fn chu_ho_so_loi(&self) -> String {
        let n = self.phien.as_ref().map_or(0, |p| p.ho_so.iter().filter(|h| h.loi.is_some()).count());
        if n > 0 { format!(" · {n} hồ sơ không mở được (di chuột vào tên đỏ)") } else { String::new() }
    }

    pub(super) fn nhay_trang_cuoi(&mut self) {
        let xong = self.tien_do_hs.lay_vua_xong();
        let het = std::mem::take(&mut self.nhay_het);
        let Some(b) = &self.bang else { return };
        if self.tab != Tab::HoSo || self.luoi_cham.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return;
        }
        // Xong hết: trang cuối của lưới; không thì trang cuối của hồ sơ vừa xong (nếu đang hiện trong lưới)
        let k = if het {
            self.thu_tu.last().copied()
        } else {
            let Some(&h) = xong.last() else { return };
            if self.ho_so_loc.is_some_and(|x| x != h) {
                return;
            }
            self.thu_tu.iter().rev().find(|&&k| b.trang[k as usize].ho_so == h).copied()
        };
        if let Some(k) = k {
            self.chon.chon_rieng(k);
            self.cuon_toi = Some(k);
            self.cuon_giua = true;
        }
    }

    /// Đổi thư mục / phiên: bỏ ảnh đã sửa, khối AI và vùng bảo vệ (chỉ số hồ sơ đổi nghĩa).
    pub(super) fn dat_lai_anh_sua(&mut self) {
        self.anh_sua = None;
        self.ai_trang = None;
        self.xg = Default::default();
        self.luu_cho = None;
    }

    // ---- Lưu ----

    /// Lưu tự động gom: lần xoá ghim trong hộp Xem lớn chỉ ghi kho sau `GOM_LUU` kể từ lần xoá cuối (không ghi từng nét).
    pub(super) fn luu_gom(&mut self, ctx: &eframe::egui::Context, cfg: &crate::chung::cau_hinh::CauHinh) {
        self.luu_tay = cfg.luu_nhan != crate::chung::cau_hinh::LuuNhan::TuDong;
        let Some(t) = self.luu_cho else { return };
        if cfg.luu_nhan != crate::chung::cau_hinh::LuuNhan::TuDong {
            self.luu_cho = None;
            return;
        }
        let da = t.elapsed();
        if da >= GOM_LUU {
            self.luu_cho = None;
            self.luu_nhan();
        } else {
            ctx.request_repaint_after(GOM_LUU - da);
        }
    }

    pub fn luu_nhan(&mut self) {
        if self.bang.is_none() {
            return;
        }
        match self.luu_vao_kho(false) {
            Ok(()) => {
                if let Some(b) = &mut self.bang {
                    b.chua_luu = false;
                }
            }
            Err(e) => self.trang_thai = format!("Không ghi được nhãn: {e}"),
        }
    }

    /// Ghi phần Tách (nhãn, góc xoay, cờ duyệt) vào kho cho **hồ sơ có thay đổi** (chữ ký khác bản trong kho) —
    /// mỗi hồ sơ 1 bản ghi nhỏ, mốc sửa = bây giờ (không lùi). Hồ sơ lỗi đọc / chưa có id không đụng.
    /// `bo_co_duyet`: sau Xoá cache (cờ duyệt đi cùng kết quả phân tích).
    pub(super) fn luu_vao_kho(&mut self, bo_co_duyet: bool) -> std::io::Result<()> {
        use crate::chung::kho::BanTach;
        #[cfg(test)]
        if super::tests::GIA_LOI_LUU.with(|g| g.get()) {
            return Err(std::io::Error::other("lỗi ghi giả lập"));
        }
        use crate::chung::moc_sua::{bay_gio_ms, CHU_KY_RONG};
        let (Some(b), Some(p)) = (&self.bang, &self.phien) else { return Ok(()) };
        let (nhan_b, xoay_b, chu_ky) = (b.bang_nhan(), b.bang_xoay(), b.chu_ky_ho_so(bo_co_duyet));
        let mut duyet: Vec<std::collections::BTreeMap<usize, u8>> = vec![Default::default(); p.ho_so.len()];
        if !bo_co_duyet {
            for t in &b.trang {
                if t.trang_thai_cache() != 0 {
                    duyet[t.ho_so as usize].insert(t.so as usize, t.trang_thai_cache());
                }
            }
        }
        let bay_gio = bay_gio_ms();
        // Mỗi id 1 bản ghi: PDF có chữ ký khác lần ghi trước (2 PDF giống hệt trong thư mục: chỉ bản vừa sửa)
        let mut chon: Vec<(usize, crate::chung::kho::Id, u64)> = Vec::new();
        let mut da: std::collections::HashSet<crate::chung::kho::Id> = Default::default();
        for (i, h) in p.ho_so.iter().enumerate() {
            let (Some(id), None) = (h.id, &h.loi) else { continue };
            let ck = chu_ky.get(&h.tuong_doi).copied().unwrap_or(CHU_KY_RONG);
            if self.id_bo_qua.contains(&id) || self.ck_da_ghi.get(&h.tuong_doi) == Some(&ck) || da.contains(&id) {
                continue;
            }
            da.insert(id);
            chon.push((i, id, ck));
        }
        let mut k = crate::chung::kho::kho();
        for (i, id, ck) in chon {
            let h = &p.ho_so[i];
            let luc = self.moc_kho.get(&id).map_or(bay_gio, |c| bay_gio.max(c.0 + 1));
            let bt = BanTach {
                so_trang: h.trang.len() as u32,
                nhan: nhan_b.get(&h.tuong_doi).cloned().unwrap_or_default(),
                xoay: xoay_b.get(&h.tuong_doi).cloned().unwrap_or_default(),
                thu_tu: b.thu_tu_luu(i),
                duyet: std::mem::take(&mut duyet[i]),
                luc,
                chu_ky: ck,
                bia_mo: false,
            };
            k.them_tach(id, &bt);
            self.moc_kho.insert(id, (luc, ck));
            self.ck_da_ghi.insert(h.tuong_doi.clone(), ck);
        }
        // Lần xoá ghim: mỗi id 1 bản ghi riêng (mốc sửa tăng dần); PDF trùng id chỉ ghi bản vừa đổi
        let mut da_xoa: std::collections::HashSet<crate::chung::kho::Id> = Default::default();
        for (i, h) in p.ho_so.iter().enumerate() {
            let (Some(id), None) = (h.id, &h.loi) else { continue };
            let ck = b.chu_ky_xoa_ghim(i);
            if self.id_bo_qua.contains(&id) || self.ck_xoa_da_ghi.get(&h.tuong_doi).copied().unwrap_or(0) == ck || da_xoa.contains(&id) {
                continue;
            }
            da_xoa.insert(id);
            let luc_cu = k.khac(xoa_ghim_trang::XOA_GHIM_TACH, id).and_then(|nd| xoa_ghim_trang::luc_cua(&nd)).unwrap_or(0);
            let d = xoa_ghim_trang::DuLieuXoaGhim { luc: bay_gio.max(luc_cu + 1), lan: b.xoa_ghim(i).to_vec() };
            xoa_ghim_trang::ghi_kho(&mut k, id, &d);
            self.ck_xoa_da_ghi.insert(h.tuong_doi.clone(), ck);
        }
        if self.dem_doi {
            dem_thao_tac::ghi(&mut k, &p.goc, &self.dem);
        }
        let kq = k.day();
        // Ghi lỗi: kho giữ bản gom, lần lưu sau thử lại — để cờ đổi cho lần sau ghi lại bộ đếm
        if kq.is_ok() {
            self.dem_doi = false;
        }
        kq
    }

    /// Trước Xuất / Nhập phiên: ghi nhãn chưa lưu, cờ duyệt (cache) và mốc sửa xuống đĩa.
    pub fn ghi_het_xuong_dia(&mut self) {
        if self.chua_luu() {
            self.luu_nhan();
        }
        self.ghi_cache();
    }

    /// Trước khi Nhập phiên ghi vào thư mục: bỏ phiên đang mở **không lưu** — không đường nào (đóng app, đổi thư mục, ⓧ)
    /// ghi bản cũ trong bộ nhớ đè lên dữ liệu vừa nhập.
    pub fn bo_phien_khong_luu(&mut self) {
        self.bang = None;
        self.dat_lai_cat();
        self.phien = None;
        self.khong_ghi_cache = true;
    }

    /// Thư mục dữ liệu màn Tách đang ghi vào (phiên đang mở, chưa có phiên thì ô thư mục) có trùng thư mục dữ liệu
    /// của `goc` không — so cùng khoá với nơi ghi (chuẩn hoá đường dẫn, NFC, hoa/thường trên Windows), không so chữ thô.
    pub fn cung_du_lieu(&self, goc: &Path) -> bool {
        let dang = self.phien.as_ref().map_or_else(|| PathBuf::from(self.thu_muc.trim()), |p| p.goc.clone());
        !dang.as_os_str().is_empty() && thu_muc_an(&dang) == thu_muc_an(goc)
    }

    /// Dòng Làm tiếp gần đây của thư mục đang mở (chỉ khi đã Phân tích): số hồ sơ đã duyệt hết trang nghi, hoặc kết quả tách.
    pub fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        let (phien, bang) = (self.phien.as_ref()?, self.bang.as_ref()?);
        let tong = bang.ho_so.len();
        let tinh = match self.da_tach {
            Some((hs, vb)) => TinhTrang { chu: format!("Đã tách {} hồ sơ → {} văn bản", so(hs), so(vb)), xong: tong as u32, tong: tong as u32, loi: false },
            None => {
                let xong = (0..tong as u32).filter(|&h| {
                    let d = bang.dem_ho_so(h);
                    d.nghi_trang == 0 && d.nghi_xoay == 0 && d.nghi_tach == 0
                });
                let xong = xong.count();
                let mut chu = format!("{}/{} hồ sơ đã duyệt", so(xong), so(tong));
                let (t, x, c) = (bang.tong.nghi_trang, bang.tong.nghi_xoay, bang.tong.nghi_tach);
                if t + x + c > 0 {
                    chu += &format!(" · {t} nghi trắng, {x} xoay, {c} nghi cắt");
                }
                TinhTrang { chu, xong: xong as u32, tong: tong as u32, loi: false }
            }
        };
        Some(MucGanDay::moi(ChucNang::Tach, phien.goc.display().to_string(), tinh))
    }

    /// Mở thư mục từ Làm tiếp gần đây: đang mở đúng thư mục → giữ nguyên; thư mục khác đang mở → ghi xuống đĩa trước,
    /// rồi mở thư mục mới (nhãn + cache đã lưu) ở lần vẽ tới. Nhãn chưa lưu ghi lỗi → giữ thư mục cũ (lỗi ở dòng
    /// trạng thái), trả `false`.
    pub fn mo_tu_gan_day(&mut self, thu_muc: &str) -> bool {
        if self.co_phien() && self.cung_du_lieu(Path::new(thu_muc)) {
            return true;
        }
        if self.co_phien() {
            let bo = self.bo_luu;
            if self.hoi_truoc_khi_roi(super::ViecChoLuu::GanDay(thu_muc.to_string())) {
                return true; // trả lời hộp "Nhãn chưa lưu" xong mới mở
            }
            self.ghi_cache();
            if self.chua_luu() && !bo {
                return false; // lưu lỗi
            }
        }
        self.thu_muc = thu_muc.to_string();
        self.cho_mo_lai = true;
        true
    }

    /// Đang mở thư mục (đã Phân tích) — sau Nhập phiên cần mở lại từ đĩa.
    pub fn co_phien(&self) -> bool {
        self.phien.is_some()
    }

    /// Sau Nhập phiên: mở lại thư mục từ đĩa (nhãn, cache, mốc vừa gộp), không bước lưu — chạy khi màn Tách được vẽ
    /// (sự kiện Phân tích chỉ nhận trong `ve`; mở lúc đang ở màn khác thì kẹt "đang phân tích").
    pub fn mo_lai_tu_dia(&mut self) {
        self.cho_mo_lai = true;
    }

    /// Cấu hình vừa lưu: đổi ngưỡng / mã index / độ tin cậy → gán lại nhãn tự động ngay (không render lại,
    /// nhãn người đã sửa giữ nguyên).
    pub fn ap_cau_hinh(&mut self, cu: &CauHinh, moi: &CauHinh) {
        let ch = moi.cau_hinh_phan_tich();
        if cu.cau_hinh_phan_tich() == ch {
            return;
        }
        if let (Some(b), Some(p)) = (&mut self.bang, &self.phien) {
            b.gan_lai_tu_dong(p, &ch);
        }
        if self.chay.is_none() {
            self.chay_phan_con_thieu(&ch);
        }
    }

    /// Trước khi rời thư mục đang mở: chế độ lưu tay còn nhãn chưa lưu → mở hộp hỏi (trả `true`, việc chờ trả lời);
    /// chế độ tự lưu → lưu luôn. Đã chọn Bỏ → không lưu (nhãn chưa lưu không ghi vào kho).
    pub(super) fn hoi_truoc_khi_roi(&mut self, viec: super::ViecChoLuu) -> bool {
        if !self.chua_luu() || std::mem::take(&mut self.bo_luu) {
            return false;
        }
        if self.luu_tay {
            if self.hoi_luu.is_none() {
                self.hoi_luu = Some(viec);
            }
            return true;
        }
        self.luu_nhan();
        false
    }

    /// Còn nhãn chưa ghi ra file (chế độ lưu bằng tay).
    pub fn chua_luu(&self) -> bool {
        self.bang.as_ref().is_some_and(|b| b.chua_luu)
    }

    /// Thông báo nổi ngắn ở màn Tách.
    #[allow(dead_code)] // chưa dùng
    pub fn bao_tin(&mut self, chu: String) {
        self.bao = Some((chu, Instant::now()));
    }

    /// Thư mục đang mở còn kết quả phân tích trong kho (để bật nút Xoá cache).
    pub fn co_cache(&self) -> bool {
        let Some(p) = &self.phien else { return false };
        let k = crate::chung::kho::kho();
        p.ho_so.iter().any(|h| h.id.is_some_and(|id| k.co_phan_tich(id)))
    }

    /// Thư mục đang mở + id nội dung các PDF của nó trong kho (trang Dữ liệu ứng dụng tính dung lượng cache từ đây);
    /// `None` = chưa mở thư mục.
    pub fn cache_dang_mo(&self) -> Option<(PathBuf, Vec<crate::chung::kho::Id>)> {
        let p = self.phien.as_ref()?;
        Some((p.goc.clone(), p.ho_so.iter().filter_map(|h| h.id).collect()))
    }

    /// Xoá kết quả phân tích (kèm cờ duyệt) của thư mục đang mở; không ghi lại bản trong bộ nhớ khi đóng / đổi thư mục.
    pub fn xoa_cache(&mut self) {
        if let Some(p) = &self.phien {
            let mut k = crate::chung::kho::kho();
            for id in p.ho_so.iter().filter_map(|h| h.id) {
                k.bo_phan_tich(id);
            }
            if let Err(e) = k.day() {
                self.trang_thai = format!("Không xoá được cache: {e}");
                return;
            }
        }
        self.khong_ghi_cache = true;
        if let Some(b) = &mut self.bang {
            b.bo_co_duyet();
        }
        let _ = self.luu_vao_kho(true);
        self.bao = Some(("Đã xoá cache — lần Phân tích sau sẽ phân tích lại mọi trang".into(), Instant::now()));
    }

    /// Ghi kết quả phân tích mới + (khi không còn nhãn chưa lưu) cờ duyệt — gọi khi đóng app / đổi thư mục.
    pub fn ghi_cache(&mut self) {
        if self.khong_ghi_cache {
            return;
        }
        if let Some(p) = &mut self.phien {
            p.ghi_cache();
        }
        // Còn nhãn chưa lưu (vừa chọn Bỏ khi đóng, hoặc chế độ lưu tay): không ghi nhãn chưa được lưu
        if !self.chua_luu() {
            let _ = self.luu_vao_kho(false);
        }
    }
}
