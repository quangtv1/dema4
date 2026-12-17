//! Thứ tự hiện, thực hiện việc người dùng bấm (`Viec`) và phím tắt tab Hồ sơ.

use std::time::Instant;

use eframe::egui;

use crate::chung::phan_tich::hang_doi::ViecTrang;
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chung::cau_hinh::{CauHinh, LuuNhan};

use super::{bang_trang, phong_to, sap_xep, tab_van_ban, ten_loc, xem_trang, Chay, ManTach, Tab, Viec, NAC_ANH};
use super::bang_trang::{ke_tiep, ten_nhan, EnterXoay, Loc, Nhom};
use super::sap_xep::Dich;
use crate::giao_dien::bo_chon::{PhimDiChuyen, PhimPhu};

/// "a.5" cho 1 trang, "N trang" cho nhiều trang — dùng trong thông báo nổi.
fn tom_tat_trang(ten_hien: &[String], b: &bang_trang::BangTrang, ds: &[u32]) -> String {
    match ds {
        [k] => {
            let h = b.trang[*k as usize].ho_so as usize;
            format!("{}.{}", ten_hien.get(h).or_else(|| b.ho_so.get(h)).map_or("?", String::as_str), b.vi_tri_trang(*k))
        }
        ds => format!("{} trang", ds.len()),
    }
}

impl ManTach {
    // ---- Thứ tự hiện ----

    pub(super) fn cap_nhat_thu_tu(&mut self) {
        self.cap_nhat_loc_hs();
        let Some(b) = &self.bang else {
            self.thu_tu.clear();
            return;
        };
        let khoa = (self.loc, self.ho_so_loc, self.sap, self.an, b.phien_ban, self.bo_loc_hs.phien);
        if self.khoa_thu_tu != Some(khoa) {
            (self.thu_tu, self.khoi_vb) = super::loc_ho_so::thu_tu_hien_da_loc(b, &self.bo_loc_hs, self.ho_so_loc, self.loc, self.sap, self.an);
            self.khoa_thu_tu = Some(khoa);
            self.chon.giu_trong(&self.thu_tu);
        }
    }

    /// Danh sách trang của hộp Xem lớn: cùng phạm vi với lưới / văn bản đang xem nhưng **chưa** lọc theo Hiển thị — hộp tự
    /// bỏ qua trang ẩn (đọc cùng `an` với lưới), nên bỏ tick ngay trong hộp là hiện lại trang được.
    pub(super) fn ds_cho_hop(&self) -> Vec<u32> {
        match (&self.bang, self.tab) {
            (Some(b), Tab::HoSo) => {
                let mut ds = b.thu_tu(self.loc, self.ho_so_loc, self.sap);
                self.loc_trang_theo_ho_so(&mut ds);
                ds
            }
            _ => self.trang_vb_hien(),
        }
    }

    pub(super) fn nhom(&self) -> Nhom {
        match self.tab {
            Tab::HoSo => Nhom::Loc(self.loc),
            Tab::VanBan => Nhom::VanBan,
        }
    }

    // ---- Thao tác ----

    pub(super) fn lam(&mut self, viec: Viec, cfg: &mut CauHinh) {
        let nhom = self.nhom();
        let la_vb = self.tab == Tab::VanBan;
        let thu_tu = if la_vb { self.trang_vb_hien() } else { self.thu_tu.clone() };
        let ds = if la_vb { self.chon_vb.theo_thu_tu(&thu_tu) } else { self.chon.theo_thu_tu(&thu_tu) };
        // Việc chỉ đổi cách xem (không sửa nhãn)
        match viec {
            Viec::DoiVb(d) => return self.doi_vb((self.vb as i64 + d as i64).max(0) as usize),
            Viec::DenVb(i) => return self.doi_vb(i),
            Viec::PhongTo(k) => {
                self.phong_to = Some(phong_to::PhongTo::moi(self.ds_cho_hop(), k));
                return;
            }
            Viec::MoCatNangCao => {
                if self.o_chip.mo {
                    self.o_chip.mo = false;
                } else {
                    self.o_chip.mo_ra();
                }
                return;
            }
            Viec::XemFileCat => {
                self.o_chip.mo = false;
                self.xem_file_cat();
                return;
            }
            Viec::CheDoVb(c) => {
                cfg.che_do_vb = c;
                self.cfg_doi = true;
                self.dat_giua_ngang = true;
                return;
            }
            Viec::NacVb(d) => {
                if cfg.che_do_vb == crate::chung::cau_hinh::CheDoVb::Luoi {
                    cfg.co_anh_vb = xem_trang::buoc_nac(cfg.co_anh_vb as usize, d > 0, NAC_ANH.len()) as u8;
                } else {
                    cfg.ty_le_vb = xem_trang::TY_LE[xem_trang::buoc_nac(tab_van_ban::nac_ty_le(cfg.ty_le_vb), d > 0, xem_trang::TY_LE.len())];
                    self.dat_giua_ngang = true;
                }
                self.cfg_doi = true;
                return;
            }
            _ => {}
        }
        let chon_hien = if la_vb { &mut self.chon_vb } else { &mut self.chon };
        match viec {
            Viec::ChonTat => return chon_hien.chon_tat(&thu_tu),
            Viec::BoChon => return chon_hien.bo_het(),
            _ => {}
        }
        let Some(b) = self.bang.as_mut() else { return };
        let mut doi = 0;
        // Nghi trắng / Nghi xoay: sau khi duyệt tự chọn trang còn cờ kế tiếp theo thứ tự đang hiện
        let mut sang_ke: Option<(Loc, u32)> = None;
        // Thông báo nổi của thay đổi vừa làm + trang vừa chèn / di chuyển (nháy ô trên lưới)
        let mut thong_bao: Option<String> = None;
        let mut nhay: Vec<u32> = Vec::new();
        match viec {
            Viec::Gan(n) => {
                doi = b.gan(nhom, &ds, &ds, n);
                // Thông báo nổi góc dưới phải (lưới và hộp phóng to)
                if doi > 0 {
                    let chu = match ds.as_slice() {
                        [k] => format!("{}.{} được gán nhãn: {}", self.ten_hien[b.trang[*k as usize].ho_so as usize], b.vi_tri_trang(*k), ten_nhan(b.trang[*k as usize].nhan())),
                        ds => format!("{} trang được gán nhãn: {}", ds.len(), ten_nhan(n)),
                    };
                    self.bao_noi = Some((chu, Instant::now()));
                }
                // Bộ lọc Nghi cắt: gán xong trang rời danh sách → sang trang nghi kế như duyệt Nghi trắng
                if nhom == Nhom::Loc(Loc::NghiTach) {
                    sang_ke = ds.last().map(|&k| (Loc::NghiTach, k));
                    self.chon_nghi = None;
                }
            }
            // Bỏ khỏi văn bản = gán Trắng (không có trong file tách; bỏ luôn cờ Nghi trắng)
            Viec::BoKhoiVb => {
                doi = b.gan(nhom, &ds, &ds, Nhan::Trang);
                thong_bao = Some(format!("Đã bỏ {} khỏi văn bản", tom_tat_trang(&self.ten_hien, b, &ds)));
            }
            // Kéo thả: trong lưới (đổi chỗ / chèn) hoặc thả lên 1 văn bản khác ở cột trái (vào cuối văn bản đó).
            // Tab Hồ sơ chỉ nhận ở bộ lọc Tất cả sắp theo thứ tự (kể cả Lát văn bản).
            Viec::KeoTha(k, dich) if la_vb || (self.loc == Loc::TatCa && self.sap.theo_thu_tu()) => {
                let nhom_k = sap_xep::nhom_keo(b, &ds, k);
                // Tên theo vị trí trước khi đổi
                let (di, den) = (tom_tat_trang(&self.ten_hien, b, &nhom_k), tom_tat_trang(&self.ten_hien, b, &[match dich { Dich::DoiCho(x) | Dich::Truoc(x) | Dich::Sau(x) => x }]));
                doi = match dich {
                    Dich::DoiCho(x) => b.doi_cho(nhom, k, x, &ds),
                    Dich::Truoc(x) => b.chen(nhom, &nhom_k, x, false, &ds),
                    Dich::Sau(x) => b.chen(nhom, &nhom_k, x, true, &ds),
                };
                let cho = match dich {
                    Dich::DoiCho(_) => "tới vị trí của",
                    Dich::Truoc(_) => "tới trước",
                    Dich::Sau(_) => "tới sau",
                };
                thong_bao = Some(format!("Đã chuyển {} {cho} {den}", if nhom_k.len() > 1 { di } else { format!("trang {di}") }));
                nhay = nhom_k;
            }
            Viec::KeoVaoVb(k, i) => {
                // Cuối văn bản đích = ngay sau trang giữ cuối của nó (trước tờ Index ngăn cách)
                if let Some(cuoi) = self.ds_vb.get(i).filter(|m| i != self.vb && m.ho_so == b.trang[k as usize].ho_so).and_then(|m| m.trang.last().copied()) {
                    let nhom_k = sap_xep::nhom_keo(b, &ds, k);
                    let di = tom_tat_trang(&self.ten_hien, b, &nhom_k);
                    doi = b.chen(nhom, &nhom_k, cuoi, true, &ds);
                    thong_bao = Some(format!("Đã chuyển {} vào cuối văn bản {}", if nhom_k.len() > 1 { di } else { format!("trang {di}") }, i + 1));
                    nhay = nhom_k;
                }
            }
            Viec::KeoTha(..) => {}
            Viec::DaoNguoc => {
                doi = b.dao_nguoc(nhom, &ds, &ds);
                thong_bao = Some(format!("Đã đảo ngược thứ tự {}", tom_tat_trang(&self.ten_hien, b, &ds)));
                nhay = ds.clone();
            }
            Viec::Xoa => {
                doi = b.xoa(nhom, &ds, &ds);
                thong_bao = Some(match ds.as_slice() {
                    [_] => format!("Đã xoá trang {}", tom_tat_trang(&self.ten_hien, b, &ds)),
                    ds => format!("Đã xoá {} trang", ds.len()),
                });
                if let Some(Chay::PhanTich { hang, xep, .. }) = &mut self.chay {
                    for &k in &ds {
                        let t = &b.trang[k as usize];
                        let v = ViecTrang { file: t.ho_so as usize, trang: t.so as usize };
                        hang.bo(v);
                        xep.bo(v);
                    }
                }
                if doi > 0 {
                    self.bao = Some((format!("Đã bỏ nhãn {doi} trang (thành nội dung) · Ctrl+Z để hoàn tác"), Instant::now()));
                }
            }
            Viec::KhoiPhuc => {
                doi = b.khoi_phuc(nhom, self.ho_so_loc, &ds);
                thong_bao = Some(format!("Đã khôi phục {}", tom_tat_trang(&self.ten_hien, b, &ds)));
            }
            Viec::Xoay(g) => {
                doi = b.xoay(nhom, &ds, &ds, g, nhom == Nhom::VanBan);
                thong_bao = Some(format!("Đã xoay {} {g}°", tom_tat_trang(&self.ten_hien, b, &ds)));
            }
            Viec::XoayDeXuat => {
                doi = b.xoay_de_xuat(nhom, &ds, &ds);
                thong_bao = Some(format!("Đã xoay {} theo góc đề xuất", tom_tat_trang(&self.ten_hien, b, &ds)));
            }
            Viec::VeGoc => {
                doi = b.ve_chieu_goc(nhom, &ds, &ds);
                thong_bao = Some(format!("Đã đưa {} về chiều gốc", tom_tat_trang(&self.ten_hien, b, &ds)));
            }
            Viec::XacNhanXoay => {
                doi = b.xac_nhan_xoay(nhom, &ds, &ds);
                if doi > 0 {
                    let chu = match ds.as_slice() {
                        [k] => format!("{}.{} đã xác nhận xoay {}°", self.ten_hien[b.trang[*k as usize].ho_so as usize], b.vi_tri_trang(*k), b.trang[*k as usize].sua.goc),
                        ds => format!("{} trang đã xác nhận xoay", ds.len()),
                    };
                    self.bao_noi = Some((chu, Instant::now()));
                }
                sang_ke = ds.last().map(|&k| (Loc::NghiXoay, k));
            }
            Viec::DuyetNghiTrang(n) => {
                let nghi: Vec<u32> = ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_trang()).collect();
                doi = b.duyet_nghi_trang(&ds, &ds, n);
                // Thông báo nổi góc dưới phải (lưới và hộp phóng to)
                if doi > 0 {
                    let chu = match nghi.as_slice() {
                        [k] => format!("{}.{}", self.ten_hien[b.trang[*k as usize].ho_so as usize], b.vi_tri_trang(*k)),
                        ds => format!("{} trang", ds.len()),
                    };
                    self.bao_noi = Some((format!("{chu} được gán nhãn: {}", bang_trang::ten_nhan(n)), Instant::now()));
                }
                sang_ke = ds.last().map(|&k| (Loc::NghiTrang, k));
                self.chon_nghi = None;
            }
            Viec::ChonNghi(n) => self.chon_nghi = self.chon.tieu_diem.map(|k| (k, n)),
            Viec::HoanTac | Viec::LamLai => {
                let kq = if viec == Viec::HoanTac { b.hoan_tac(nhom) } else { b.lam_lai(nhom) };
                let ten = if la_vb { "Văn bản" } else { ten_loc(self.loc) };
                let chu = match kq {
                    None => format!("Nhóm {ten}: không còn thao tác để {}", if viec == Viec::HoanTac { "hoàn tác" } else { "làm lại" }),
                    Some(kq) => {
                        let chon = if la_vb { &mut self.chon_vb } else { &mut self.chon };
                        chon.bo_het();
                        for &k in &kq.chon {
                            chon.dao_tieu_diem_k(k);
                        }
                        let dau = if viec == Viec::HoanTac { "Đã hoàn tác" } else { "Đã làm lại" };
                        let bo_qua = if kq.bo_qua > 0 { format!(" · bỏ qua {} trang đã sửa ở nhóm khác", kq.bo_qua) } else { String::new() };
                        doi = 1;
                        format!("{dau} ({ten}): {}{bo_qua}", kq.mo_ta)
                    }
                };
                self.bao = Some((chu, Instant::now()));
            }
            Viec::ChonTat | Viec::BoChon | Viec::MoCatNangCao | Viec::XemFileCat | Viec::DoiVb(_) | Viec::DenVb(_) | Viec::PhongTo(_) | Viec::CheDoVb(_) | Viec::NacVb(_) | Viec::ApNhanHop(_) => {}
            Viec::DatLoc(l) => {
                if let Some(k) = self.chon.tieu_diem {
                    self.vi_tri_loc.insert(self.loc, k);
                }
                self.loc = l;
                if l != Loc::DiemCat {
                    self.loc_menu = l;
                }
                self.chon.bo_het();
                let thu_tu_moi = super::loc_ho_so::thu_tu_hien_da_loc(b, &self.bo_loc_hs, self.ho_so_loc, l, self.sap, self.an).0;
                match self.vi_tri_loc.get(&l).copied().filter(|k| thu_tu_moi.contains(k)) {
                    Some(k) => {
                        self.chon.chon_rieng(k);
                        self.cuon_toi = Some(k);
                    }
                    // Lần đầu vào bộ lọc: về màn đầu của danh sách
                    None => self.cuon_toi = thu_tu_moi.first().copied(),
                }
            }
            Viec::MoLoc(l, k) => {
                self.loc = l;
                self.loc_menu = l;
                self.ho_so_loc = None;
                self.chon.chon_rieng(k);
                self.cuon_toi = Some(k);
            }
            Viec::DatSap(s) => self.sap = s,
            Viec::DatAn(an) => self.an = an,
            Viec::CoAnh(d) => {
                let moi = (cfg.co_anh_hs as i32 + d).clamp(0, NAC_ANH.len() as i32 - 1) as u8;
                if moi != cfg.co_anh_hs {
                    cfg.co_anh_hs = moi;
                    self.cfg_doi = true;
                }
            }
            Viec::LuuNhan => {
                self.luu_nhan();
                return;
            }
        }
        // Mỗi lần sửa thật (gán nhiều trang một lúc = 1 lần); hoàn tác / làm lại và việc chỉ xem không đếm
        if doi > 0 && viec.la_sua() {
            self.dem_them();
            if let Some(chu) = thong_bao {
                self.bao_thay_doi(chu);
            }
            if let Some(&dau) = nhay.first() {
                if !la_vb {
                    self.cuon_toi = Some(dau);
                }
                self.nhay_o = Some((nhay, Instant::now()));
            }
        }
        if let (Some((l, cuoi)), Some(b)) = (sang_ke, self.bang.as_ref()) {
            let con = |k: u32| b.thuoc_loc(k, l);
            match ke_tiep(&thu_tu, cuoi, con) {
                Some(k) => {
                    self.chon.chon_rieng(k);
                    self.cuon_toi = Some(k);
                }
                None if doi > 0 => {
                    self.chon.bo_het();
                    self.bao(match l {
                        Loc::NghiTrang => "Đã duyệt hết trang Nghi trắng",
                        Loc::NghiTach => "Đã duyệt hết trang Nghi cắt",
                        _ => "Đã xác nhận hết trang Nghi xoay",
                    });
                }
                None => {}
            }
        }
        if let (true, Viec::KeoTha(..) | Viec::KeoVaoVb(..) | Viec::DaoNguoc, Some(b)) = (doi > 0, viec, self.bang.as_ref()) {
            if let Some(mo_ta) = b.buoc_ke(nhom, false) {
                self.bao = Some((format!("{mo_ta} · Ctrl+Z để hoàn tác"), Instant::now()));
            }
        }
        if doi > 0 && cfg.luu_nhan == LuuNhan::TuDong {
            self.luu_nhan();
        }
    }

    /// Backspace = xoá, nhưng bộ gõ tiếng Việt (Unikey / EVKey, kiểu Telex) gửi Backspace rồi gõ lại chữ có dấu khi sửa
    /// chữ vừa gõ (vd "i" + "s" → "í") — không được xoá trang vì thế. Backspace chỉ xoá khi 150 ms sau không có chữ nào.
    /// Delete xoá ngay như cũ. Trả về true đúng 1 lần khi Backspace thật đã chờ đủ.
    pub(super) fn backspace_xoa(&mut self, ctx: &egui::Context) -> bool {
        const CHO: std::time::Duration = std::time::Duration::from_millis(150);
        let (bam, co_chu) = ctx.input(|i| (i.key_pressed(egui::Key::Backspace) && !i.modifiers.command, i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if !t.is_empty()))));
        if co_chu {
            self.cho_backspace = None;
            return false;
        }
        if bam {
            self.cho_backspace = Some(Instant::now());
            ctx.request_repaint_after(CHO);
            return false;
        }
        match self.cho_backspace {
            Some(t) if t.elapsed() >= CHO => {
                self.cho_backspace = None;
                true
            }
            Some(t) => {
                ctx.request_repaint_after(CHO.saturating_sub(t.elapsed()));
                false
            }
            None => false,
        }
    }

    /// Phím tắt tab Hồ sơ (khi không gõ chữ).
    pub(super) fn phim_tat(&mut self, ctx: &egui::Context) -> Vec<Viec> {
        if self.khoa_phim || ctx.egui_wants_keyboard_input() || self.bang.is_none() || self.tab != Tab::HoSo || self.phong_to.is_some() {
            return Vec::new();
        }
        let mut viec = Vec::new();
        if self.backspace_xoa(ctx) {
            viec.push(Viec::Xoa);
        }
        let (loc, so_cot, so_hang) = (self.loc, self.so_cot, self.so_hang_nhin);
        let thu_tu = &self.thu_tu;
        let enter_xoay = self.bang.as_ref().map(|b| b.viec_enter_xoay(&self.chon.theo_thu_tu(thu_tu)));
        let tieu_diem = self.chon.tieu_diem;
        let nhan_duyet = self.nhan_duyet_cua(tieu_diem);
        // Esc khi đang kéo trang = huỷ việc kéo, không bỏ chọn
        let dang_keo = self.giu_trang.is_some_and(|g| g.da_keo);
        let mut huy_keo = false;
        ctx.input(|i| {
            let m = i.modifiers;
            let phu = PhimPhu { ctrl: m.command, shift: m.shift };
            for (k, p) in [
                (egui::Key::ArrowLeft, PhimDiChuyen::Trai),
                (egui::Key::ArrowRight, PhimDiChuyen::Phai),
                (egui::Key::ArrowUp, PhimDiChuyen::Len),
                (egui::Key::ArrowDown, PhimDiChuyen::Xuong),
                (egui::Key::Home, PhimDiChuyen::DauDs),
                (egui::Key::End, PhimDiChuyen::CuoiDs),
                (egui::Key::PageUp, PhimDiChuyen::TrangTruoc(so_hang)),
                (egui::Key::PageDown, PhimDiChuyen::TrangSau(so_hang)),
            ] {
                if i.key_pressed(k) {
                    self.cuon_toi = self.chon.phim(p, phu, thu_tu, so_cot);
                    self.luoi_cham = Some(Instant::now());
                }
            }
            let bam = |k: egui::Key| i.key_pressed(k);
            if m.command {
                if bam(egui::Key::A) {
                    viec.push(Viec::ChonTat);
                }
                if bam(egui::Key::Space) {
                    self.chon.dao_tieu_diem();
                }
                if bam(egui::Key::Z) {
                    viec.push(if m.shift { Viec::LamLai } else { Viec::HoanTac });
                }
                if bam(egui::Key::Y) {
                    viec.push(Viec::LamLai);
                }
                if bam(egui::Key::S) {
                    viec.push(Viec::LuuNhan);
                }
                return;
            }
            if bam(egui::Key::Escape) {
                if dang_keo {
                    huy_keo = true;
                } else {
                    viec.push(Viec::BoChon);
                }
            }
            if bam(egui::Key::Delete) {
                viec.push(Viec::Xoa);
            }
            if bam(egui::Key::R) {
                viec.push(Viec::Xoay(if m.shift { 180 } else { 90 }));
            }
            // D: dời Điểm đầu của hồ sơ về trang đang chọn (bấm lại trên chính trang đó để bỏ)
            if bam(egui::Key::D) {
                viec.push(Viec::Gan(Nhan::Dau));
            }
            if !matches!(loc, Loc::NghiTrang | Loc::NghiTach) && bam(egui::Key::S) {
                viec.push(Viec::Gan(Nhan::Split));
            }
            match loc {
                // Nghi cắt: chọn sẵn Điểm cắt; S / Cách đổi qua lại với Nội dung, C / B / I chọn nhãn, Enter mới áp
                // cho mọi trang đang chọn
                Loc::NghiTach => {
                    if bam(egui::Key::S) || bam(egui::Key::Space) {
                        viec.push(Viec::ChonNghi(if nhan_duyet == Nhan::Split { Nhan::NoiDung } else { Nhan::Split }));
                    }
                    for (phim, n) in [(egui::Key::B, Nhan::Trang), (egui::Key::C, Nhan::NoiDung), (egui::Key::I, Nhan::Index)] {
                        if bam(phim) {
                            viec.push(Viec::ChonNghi(n));
                        }
                    }
                    if bam(egui::Key::Enter) {
                        viec.push(Viec::Gan(nhan_duyet));
                    }
                }
                // Nghi trắng: B / C / I / S chỉ chọn nhãn, Enter mới áp (tránh đánh nhầm trang kế)
                Loc::NghiTrang => {
                    for (phim, n) in [(egui::Key::B, Nhan::Trang), (egui::Key::C, Nhan::NoiDung), (egui::Key::I, Nhan::Index), (egui::Key::S, Nhan::Split)] {
                        if bam(phim) {
                            viec.push(Viec::ChonNghi(n));
                        }
                    }
                    if bam(egui::Key::Enter) {
                        viec.push(Viec::DuyetNghiTrang(nhan_duyet));
                    }
                }
                _ => {
                    if bam(egui::Key::I) {
                        viec.push(Viec::Gan(Nhan::Index));
                    }
                    if bam(egui::Key::B) {
                        viec.push(Viec::Gan(Nhan::Trang));
                    }
                    if bam(egui::Key::C) {
                        viec.push(if loc == Loc::NghiXoay { Viec::VeGoc } else { Viec::Gan(Nhan::NoiDung) });
                    }
                    if loc != Loc::NghiXoay && bam(egui::Key::Enter) {
                        if let Some(k) = tieu_diem {
                            viec.push(Viec::PhongTo(k));
                        }
                    }
                    if loc == Loc::NghiXoay && bam(egui::Key::Enter) {
                        match enter_xoay {
                            Some(EnterXoay::XoayDeXuat) => viec.push(Viec::XoayDeXuat),
                            Some(EnterXoay::XacNhan) => viec.push(Viec::XacNhanXoay),
                            _ => {}
                        }
                    }
                }
            }
        });
        if huy_keo {
            self.giu_trang = None;
        }
        viec
    }
}
