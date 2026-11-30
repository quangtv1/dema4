//! Việc và phím của lưới trang (bộ lọc Nghi trắng / Nghi xoay): phím di chuyển / duyệt, áp việc vào bảng nhãn rồi ghi kho.

use eframe::egui;

use super::luoi_trang::{BUOC_CO_ANH, CO_ANH_MAX, CO_ANH_MIN};
use super::loc_trang::{BoLoc, MucNghi};
use super::luoi_trang::khoa;
use super::ManXoaGhim;
use super::DA_GHI_DE_THONG_BAO;
use crate::chuc_nang::xoa_ghim::core::bang_nhan::KhoaTrang;
use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
use crate::giao_dien::bo_chon::{PhimDiChuyen, PhimPhu};

/// Việc người dùng yêu cầu ở lưới / thanh hỏi / hộp phóng to (gom lại rồi áp sau khi vẽ xong).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ViecLuoi {
    ChonNhan(NhanDuyet),
    /// Lưới Trắng: gán ngay (B bật / tắt, C giữ nội dung), trang rời lưới khi không còn Trắng.
    Gan(NhanDuyet),
    /// Hộp phóng to ở Tất cả / Trắng: chọn nhãn cho trang đang xem; `ApNhanHop` áp rồi sang trang kế.
    ChonNhanHop(NhanDuyet),
    ApNhanHop,
    /// Nghi trắng: áp nhãn đang chọn, sang trang kế.
    Xong,
    XoayThu,
    XacNhanXoay,
    XoayTay(i16),
    /// Hộp phóng to ở Tất cả: xoay riêng trang đang xem.
    XoayHop(i16),
    VeNhuCu,
    HoanTac,
    LamLai,
    ChonTat,
    BoChon,
    MoPhongTo(u32),
    DoiCoAnh(i8),
}

impl ManXoaGhim {
    /// Sau khi ghi: chọn trang còn cờ kế tiếp (`sang_ke`) và cập nhật hộp phóng to. `truoc` = danh sách lưới trước khi sửa,
    /// `da_ap` = khoá các trang vừa duyệt.
    fn sau_duyet(&mut self, truoc: &[u32], da_ap: &[u32], sang_ke: bool) {
        if !sang_ke {
            return;
        }
        let moi = self.loc_nhan.thu_tu().to_vec();
        let ke = self.loc_nghi.chon_ke(&moi, truoc, da_ap);
        if let Some(p) = &mut self.phong_to {
            match ke {
                Some(k) => p.k = k,
                None => self.phong_to = None,
            }
        }
    }

    /// Hoàn tác (hoặc làm lại, `lam_lai`) lần duyệt gần nhất của bộ lọc: đổi các trang của bước mà giá trị còn đúng giá
    /// trị bước đã đặt (trang đã sửa tiếp bị bỏ qua, có báo), rồi chọn lại các trang của bước.
    fn hoan_tac_duyet(&mut self, lam_lai: bool) {
        let nhom = self.loc_nhan.loc.nhom();
        let kq = if lam_lai { self.loc_nhan.bang.lam_lai(nhom) } else { self.loc_nhan.bang.hoan_tac(nhom) };
        let Some(kq) = kq else {
            self.bao(if lam_lai { "Không còn bước duyệt để làm lại" } else { "Không còn bước duyệt để hoàn tác" });
            return;
        };
        // Làm lại là một sửa mới của màn chính (có bước hoàn tác); hoàn tác bỏ bước đã ghi ở màn chính
        self.ghi_sua(&kq.doi, lam_lai);
        if kq.bo_qua > 0 {
            self.bao(format!("{} trang đã sửa tiếp — không {}", kq.bo_qua, if lam_lai { "làm lại" } else { "hoàn tác" }));
        }
        let ks: Vec<u32> = kq.chon.iter().map(|k| khoa(k.vao as usize, k.trang)).filter(|k| self.loc_nhan.thu_tu().contains(k)).collect();
        if let Some(&dau) = ks.first() {
            self.loc_nghi.chon.chon_rieng(dau);
            for &k in &ks[1..] {
                self.loc_nghi.chon.dao_tieu_diem_k(k);
            }
            self.loc_nghi.chon.tieu_diem = Some(dau);
            self.loc_nghi.cuon_toi = Some(dau);
            if let Some(p) = &mut self.phong_to {
                p.k = dau;
            }
        }
    }

    /// Áp 1 việc của thanh hỏi / phím / hộp phóng to.
    pub(super) fn lam_viec_luoi(&mut self, v: ViecLuoi) {
        let muc = self.muc_dang_duyet(self.phong_to.is_some());
        let nhom = self.loc_nhan.loc.nhom();
        let truoc = self.loc_nhan.thu_tu().to_vec();
        let ks: Vec<KhoaTrang> = muc.iter().map(MucNghi::khoa_trang).collect();
        let da_ap: Vec<u32> = muc.iter().map(MucNghi::khoa).collect();
        if matches!(v, ViecLuoi::XoayThu | ViecLuoi::XacNhanXoay | ViecLuoi::XoayTay(_) | ViecLuoi::VeNhuCu) {
            self.dong_bo_goc_file(muc.iter().map(|m| m.vao));
        }
        match v {
            ViecLuoi::ChonNhan(n) => self.loc_nghi.chon_nhan = n,
            ViecLuoi::Xong => {
                let n = self.loc_nghi.chon_nhan;
                let (duoc, chan): (Vec<MucNghi>, Vec<MucNghi>) = muc.iter().copied().partition(|m| n != NhanDuyet::Trang || !self.da_ghi_de_file(m.vao));
                if !chan.is_empty() {
                    self.bao(DA_GHI_DE_THONG_BAO);
                }
                let ds: Vec<KhoaTrang> = duoc.iter().map(MucNghi::khoa_trang).collect();
                let doi = self.loc_nhan.bang.duyet_nghi_trang(&ds, &ks, n);
                if let Some(m) = duoc.first().filter(|_| !doi.is_empty()) {
                    let chu = if duoc.len() == 1 { self.ten_trang_nghi(m.vao, m.trang) } else { format!("{} trang", duoc.len()) };
                    self.bao_da_gan(&chu, n);
                }
                self.ghi_sua(&doi, true);
                self.sau_duyet(&truoc, &da_ap, true);
            }
            ViecLuoi::XoayThu => {
                let doi = self.loc_nhan.bang.xoay_de_xuat(nhom, &ks, &ks);
                self.ghi_sua(&doi, true);
            }
            ViecLuoi::XacNhanXoay => {
                let doi = self.loc_nhan.bang.xac_nhan_xoay(nhom, &ks, &ks);
                self.ghi_sua(&doi, true);
                self.sau_duyet(&truoc, &da_ap, true);
            }
            ViecLuoi::XoayTay(d) => {
                let doi = self.loc_nhan.bang.xoay(nhom, &ks, &ks, d.rem_euclid(360) as u16);
                self.ghi_sua(&doi, true);
            }
            ViecLuoi::XoayHop(d) => self.xoay_trang_hop(d),
            ViecLuoi::VeNhuCu => {
                let doi = self.loc_nhan.bang.ve_chieu_goc(nhom, &ks, &ks);
                self.ghi_sua(&doi, true);
            }
            ViecLuoi::Gan(n) => self.gan_o_luoi(muc, n),
            ViecLuoi::ChonNhanHop(n) => {
                if let Some(p) = &mut self.phong_to {
                    p.chon_nhan = Some((p.k, n));
                }
            }
            ViecLuoi::ApNhanHop => self.ap_nhan_hop(&truoc, &da_ap),
            ViecLuoi::HoanTac if self.loc_nhan.loc == BoLoc::TatCa => {
                if !self.hoan_tac_chinh() {
                    self.bao("Không còn bước để hoàn tác");
                }
            }
            ViecLuoi::HoanTac => self.hoan_tac_duyet(false),
            ViecLuoi::LamLai if self.loc_nhan.loc == BoLoc::TatCa => {}
            ViecLuoi::LamLai => self.hoan_tac_duyet(true),
            ViecLuoi::ChonTat => {
                let thu_tu = self.loc_nhan.thu_tu().to_vec();
                self.loc_nghi.chon.chon_tat(&thu_tu);
            }
            ViecLuoi::BoChon => self.loc_nghi.chon.bo_het(),
            ViecLuoi::MoPhongTo(k) => self.mo_phong_to(k),
            ViecLuoi::DoiCoAnh(d) => {
                let l = &mut self.loc_nghi;
                l.co_anh = (l.co_anh + d as f32 * BUOC_CO_ANH).clamp(CO_ANH_MIN, CO_ANH_MAX);
            }
        }
    }

    /// Gán nhãn ngay cho các trang đang duyệt ở lưới Trắng (khác nhãn B / C của Nghi: không có bước chọn rồi Xong).
    fn gan_o_luoi(&mut self, muc: Vec<MucNghi>, n: NhanDuyet) {
        // Trang của file kết quả ghi đè không gán Trắng được
        let (muc, chan): (Vec<MucNghi>, Vec<MucNghi>) = muc.into_iter().partition(|m| n != NhanDuyet::Trang || !self.da_ghi_de_file(m.vao));
        if !chan.is_empty() {
            self.bao(DA_GHI_DE_THONG_BAO);
        }
        if muc.is_empty() {
            return;
        }
        let truoc = self.loc_nhan.thu_tu().to_vec();
        let ks: Vec<KhoaTrang> = muc.iter().map(MucNghi::khoa_trang).collect();
        let da_ap: Vec<u32> = muc.iter().map(MucNghi::khoa).collect();
        let doi = self.loc_nhan.bang.gan(self.loc_nhan.loc.nhom(), &ks, &ks, n);
        if doi.is_empty() {
            return;
        }
        let chu = if ks.len() == 1 { self.ten_trang_nghi(muc[0].vao, muc[0].trang) } else { format!("{} trang", ks.len()) };
        self.bao_da_gan(&chu, n);
        self.ghi_sua(&doi, true);
        self.sau_duyet(&truoc, &da_ap, true);
    }

    /// Xong / Enter ở hộp phóng to (Tất cả / Trắng): áp nhãn đã chọn cho trang đang xem (Trắng chỉ khi trang chưa Trắng — không
    /// bật / tắt), rồi sang trang kế. Trắng: trang đổi thành Nội dung rời lưới, hộp đứng vị trí cũ.
    fn ap_nhan_hop(&mut self, truoc: &[u32], da_ap: &[u32]) {
        let Some(k) = self.phong_to.as_ref().map(|p| p.k) else { return };
        let (vao, trang) = super::luoi_trang::tach_khoa(k);
        let n = self.nhan_hop_dang_chon(k);
        let hien = self.loc_nhan.trang_bo(vao, trang);
        let can_doi = match n {
            NhanDuyet::Trang => !hien,
            NhanDuyet::NoiDung => hien,
        };
        let luoi = self.loc_nhan.dang_luoi();
        if can_doi {
            if n == NhanDuyet::Trang && self.da_ghi_de_file(vao) {
                self.bao(DA_GHI_DE_THONG_BAO);
            } else if !self.bao_dam_file_nhan(vao) {
                self.loi = Some("Không đọc được PDF này — không gán nhãn được".into());
            } else {
                let kt = [KhoaTrang { vao: vao as u32, trang }];
                let doi = self.loc_nhan.bang.gan(self.loc_nhan.loc.nhom(), &kt, &kt, n);
                let ten = self.ten_trang_nghi(vao, trang);
                self.bao_da_gan(&ten, n);
                self.ghi_sua(&doi, true);
            }
        }
        if let Some(p) = &mut self.phong_to {
            p.chon_nhan = None;
        }
        if luoi {
            self.sau_duyet(truoc, da_ap, true);
        } else if let Some(p) = self.phong_to.clone() {
            let ds = self.ds_phong_to();
            if p.i + 1 < ds.len() {
                self.phong_to_di(&ds, true);
            }
        }
    }

    /// Enter ở Nghi xoay: lần đầu xoay thử, khi mọi trang đang duyệt đã chỉnh thì xác nhận.
    fn viec_enter(&self, trong_hop: bool) -> Option<ViecLuoi> {
        let muc = self.muc_dang_duyet(trong_hop);
        if muc.is_empty() {
            return None;
        }
        Some(match self.loc_nhan.loc {
            BoLoc::Trang if trong_hop => ViecLuoi::ApNhanHop,
            BoLoc::Trang => ViecLuoi::MoPhongTo(muc[0].khoa()),
            BoLoc::TatCa => return None,
            BoLoc::NghiTrang => ViecLuoi::Xong,
            _ if muc.iter().all(|m| self.da_chinh(m.vao, m.trang)) => ViecLuoi::XacNhanXoay,
            _ => ViecLuoi::XoayThu,
        })
    }

    /// Phím của hộp phóng to ở Tất cả: B / C chọn nhãn của trang đang xem, Enter áp rồi sang trang kế, Ctrl+Z hoàn tác bước
    /// của màn chính.
    pub(super) fn phim_hop_tat_ca(&self, ctx: &egui::Context) -> Vec<ViecLuoi> {
        use egui::Key;
        ctx.input(|i| {
            let m = i.modifiers;
            let mut viec = Vec::new();
            if !m.command && !m.alt {
                if i.key_pressed(Key::B) {
                    viec.push(ViecLuoi::ChonNhanHop(NhanDuyet::Trang));
                }
                if i.key_pressed(Key::C) {
                    viec.push(ViecLuoi::ChonNhanHop(NhanDuyet::NoiDung));
                }
                if i.key_pressed(Key::Enter) {
                    viec.push(ViecLuoi::ApNhanHop);
                }
            }
            if m.command && !m.shift && i.key_pressed(Key::Z) {
                viec.push(ViecLuoi::HoanTac);
            }
            viec
        })
    }

    /// Phím duyệt dùng chung cho lưới và hộp phóng to: B / C (nhãn · về như cũ), Enter, R / Shift+R, Ctrl+Z.
    pub(super) fn phim_duyet(&self, ctx: &egui::Context, trong_hop: bool) -> Vec<ViecLuoi> {
        use egui::Key;
        let (b, c, enter, r, hoan_tac, lam_lai) = ctx.input(|i| {
            let m = i.modifiers;
            let chi = !m.command && !m.alt;
            (
                i.key_pressed(Key::B) && chi,
                i.key_pressed(Key::C) && chi,
                i.key_pressed(Key::Enter) && !m.command,
                (i.key_pressed(Key::R) && chi).then_some(if m.shift { 180 } else { 90 }),
                m.command && !m.shift && i.key_pressed(Key::Z),
                m.command && ((m.shift && i.key_pressed(Key::Z)) || i.key_pressed(Key::Y)),
            )
        });
        let mut viec = Vec::new();
        // R / Shift+R xoay các trang đang chọn ở mọi bộ lọc; B / C tuỳ bộ lọc
        if let Some(d) = r {
            viec.push(ViecLuoi::XoayTay(d));
        }
        // Hộp phóng to ở Trắng: B / C chỉ chọn nhãn, Enter áp; lưới Trắng: B / C gán ngay
        match self.loc_nhan.loc {
            BoLoc::Trang if trong_hop => {
                if b {
                    viec.push(ViecLuoi::ChonNhanHop(NhanDuyet::Trang));
                }
                if c {
                    viec.push(ViecLuoi::ChonNhanHop(NhanDuyet::NoiDung));
                }
            }
            BoLoc::Trang => {
                if b {
                    viec.push(ViecLuoi::Gan(NhanDuyet::Trang));
                }
                if c {
                    viec.push(ViecLuoi::Gan(NhanDuyet::NoiDung));
                }
            }
            BoLoc::NghiTrang => {
                if b {
                    viec.push(ViecLuoi::ChonNhan(NhanDuyet::Trang));
                }
                if c {
                    viec.push(ViecLuoi::ChonNhan(NhanDuyet::NoiDung));
                }
            }
            BoLoc::NghiXoay => {
                // Trong hộp phóng to B gán Trắng ngay (trang rời Nghi xoay), như Tách
                if b && trong_hop {
                    viec.push(ViecLuoi::Gan(NhanDuyet::Trang));
                }
                if c {
                    viec.push(ViecLuoi::VeNhuCu);
                }
            }
            BoLoc::TatCa => {}
        }
        if enter {
            viec.extend(self.viec_enter(trong_hop));
        }
        if hoan_tac {
            viec.push(ViecLuoi::HoanTac);
        }
        if lam_lai {
            viec.push(ViecLuoi::LamLai);
        }
        viec
    }

    /// Phím của màn khi đang ở bộ lọc Nghi (lưới): di chuyển ← → ↑ ↓ Home End PageUp PageDown, Space xem lớn, Ctrl+A,
    /// Esc bỏ chọn, + − cỡ ảnh, F1, Ctrl+O; cộng phím duyệt.
    pub(super) fn phim_luoi(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let (di_chuyen, phu, space, dao, chon_het, esc, to, nho, f1, mo_file, mo_tm) = ctx.input(|i| {
            let m = i.modifiers;
            let p = PhimPhu { ctrl: m.command, shift: m.shift };
            let h = self.loc_nghi.so_hang_nhin;
            let di = [(Key::ArrowLeft, PhimDiChuyen::Trai), (Key::ArrowRight, PhimDiChuyen::Phai), (Key::ArrowUp, PhimDiChuyen::Len), (Key::ArrowDown, PhimDiChuyen::Xuong), (Key::Home, PhimDiChuyen::DauDs), (Key::End, PhimDiChuyen::CuoiDs), (Key::PageUp, PhimDiChuyen::TrangTruoc(h)), (Key::PageDown, PhimDiChuyen::TrangSau(h))]
                .into_iter()
                .find(|(k, _)| i.key_pressed(*k))
                .map(|(_, d)| d);
            (
                di,
                p,
                i.key_pressed(Key::Space) && !m.command,
                m.command && i.key_pressed(Key::Space),
                m.command && i.key_pressed(Key::A),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Plus) || (i.key_pressed(Key::Equals) && m.shift),
                i.key_pressed(Key::Minus) && !m.command,
                i.key_pressed(Key::F1),
                m.command && !m.shift && i.key_pressed(Key::O),
                m.command && m.shift && i.key_pressed(Key::O),
            )
        });
        if let Some(d) = di_chuyen {
            let (thu_tu, so_cot) = (self.loc_nhan.thu_tu.clone(), self.loc_nghi.so_cot);
            if let Some(k) = self.loc_nghi.chon.phim(d, phu, &thu_tu, so_cot) {
                self.loc_nghi.cuon_toi = Some(k);
                self.loc_nghi.chon_nhan = NhanDuyet::Trang;
            }
        }
        if dao {
            self.loc_nghi.chon.dao_tieu_diem();
        }
        if chon_het {
            let thu_tu = self.loc_nhan.thu_tu.clone();
            self.loc_nghi.chon.chon_tat(&thu_tu);
        }
        if esc {
            self.loc_nghi.chon.bo_het();
        }
        if space {
            if let Some(k) = self.muc_dang_duyet(false).first().map(MucNghi::khoa) {
                self.mo_phong_to(k);
            }
        }
        for v in self.phim_duyet(ctx, false) {
            self.lam_viec_luoi(v);
        }
        if to {
            self.lam_viec_luoi(ViecLuoi::DoiCoAnh(1));
        }
        if nho {
            self.lam_viec_luoi(ViecLuoi::DoiCoAnh(-1));
        }
        if f1 {
            self.tro_giup = true;
        }
        if mo_file {
            self.chon_file_pdf();
        }
        if mo_tm {
            self.chon_thu_muc();
        }
    }

}
