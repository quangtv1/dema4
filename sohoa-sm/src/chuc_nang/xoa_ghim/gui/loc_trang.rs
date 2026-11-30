//! Dữ liệu nhãn của màn Xóa ghim: `BangNhanXg` (nhãn Trắng / Nội dung, cờ Nghi, góc xoay riêng của mọi file có id)
//! nằm trong bộ nhớ và là nguồn đúng duy nhất; kho (`DUYET_FILE`, thao tác xoay riêng) chỉ được ghi đồng bộ từ đó.
//!
//! - Luồng nền `lo::doc_nghi_chi_tiet` đọc QUET + DUYET_FILE của **mọi** file có id (không chỉ file đã tick / đã Scan) rồi
//!   nạp vào bảng. Đổi tick không đọc đĩa — chỉ lọc lại. Kết quả đọc gắn thế hệ danh sách file; khác thế hệ thì bỏ.
//! - Đọc nền về muộn không đè nhãn vừa sửa: file có sửa sau lúc gửi đọc chỉ lấy gợi ý mới, giữ nhãn trong bộ nhớ.
//! - Mọi sửa của người dùng (B / C ở Tất cả, duyệt ở lưới) qua `ghi_sua`: 1 lần khoá kho, 1 lần `day()` cho cả lô, cập
//!   nhật `tinh_trang[vao].trang_trang` ngay (huy hiệu B, số trang bỏ) mà không đọc lại đĩa.
//! - Hoàn tác ở màn chính (Ctrl+Z) theo từng trang: chỉ trả trang mà giá trị hiện tại còn đúng giá trị bước đã đặt.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;

use super::luoi_trang::khoa;
use super::sua_vung::DuyetCuaBuoc;
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::core::bang_nhan::{BangNhanXg, Doi, DuLieuFile, KhoaTrang, LocXg, SuaXg};
use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, DuyetTrang, NhanDuyet};
use crate::chuc_nang::xoa_ghim::core::lo::{self, DuLieuNghi};
use crate::chuc_nang::xoa_ghim::core::quet::{self, NhomTrang};
use crate::chuc_nang::xoa_ghim::core::thao_tac::{LoaiThaoTac, ThaoTac};
use crate::chuc_nang::xoa_ghim::core::vung::ApTrang;
use crate::chung::kho::Id;
use crate::chung::pdf::cache_trang::TrangCache;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;

/// Bộ lọc trang đang chọn ở tab lọc.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BoLoc {
    /// Gốc | Đích như thường.
    #[default]
    TatCa,
    /// Các trang đã gán Trắng (tay hay sau Scan), kể cả khi chưa Scan.
    Trang,
    NghiTrang,
    NghiXoay,
}

impl BoLoc {
    /// Bộ lọc cờ Nghi (cần dữ liệu Scan hướng).
    pub fn la_nghi(self) -> bool {
        matches!(self, BoLoc::NghiTrang | BoLoc::NghiXoay)
    }

    /// Nhóm hoàn tác / bộ lọc tương ứng của bảng nhãn.
    pub fn nhom(self) -> LocXg {
        match self {
            BoLoc::TatCa => LocXg::TatCa,
            BoLoc::Trang => LocXg::Trang,
            BoLoc::NghiTrang => LocXg::NghiTrang,
            BoLoc::NghiXoay => LocXg::NghiXoay,
        }
    }
}

/// 1 trang còn cờ trong bộ lọc đang chọn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MucNghi {
    /// Chỉ số file trong `ds`.
    pub vao: usize,
    pub trang: u32,
    /// `Some(gợi ý Trắng)` nếu nghi trắng.
    pub nghi_trang: Option<bool>,
    /// `Some((góc đề xuất, tin cậy))` nếu nghi xoay.
    pub nghi_xoay: Option<(u16, f32)>,
}

impl MucNghi {
    pub fn khoa(&self) -> u32 {
        khoa(self.vao, self.trang)
    }

    pub fn khoa_trang(&self) -> KhoaTrang {
        KhoaTrang { vao: self.vao as u32, trang: self.trang }
    }
}

/// Kết quả đọc nền: (thế hệ danh sách file, `phien_ban` của bảng lúc gửi, chỉ số file, cấu hình phân tích lúc đọc, dữ liệu
/// từng file).
pub(super) type KetQuaDoc = (u64, u64, Vec<usize>, CauHinhPhanTich, Vec<DuLieuNghi>);

/// Phần dữ liệu đọc từ kho của 1 file có id.
struct FileDoc {
    id: Id,
    da_quet: bool,
    ket_qua: Vec<TrangCache>,
}

pub(super) struct LocTrangXg {
    pub loc: BoLoc,
    pub bang: BangNhanXg,
    files: HashMap<usize, FileDoc>,
    /// Trang còn cờ của bộ lọc đang chọn (file đã tick), theo thứ tự file / trang.
    pub ds: Vec<MucNghi>,
    /// Khoá lưới của các phần tử `ds`, cùng thứ tự.
    pub thu_tu: Vec<u32>,
    /// Có file đã tick được Scan hướng ở Xóa ghim.
    pub da_quet: bool,
    n_trang: usize,
    n_xoay: usize,
    n_bo: usize,
    pub nhan: Option<Receiver<KetQuaDoc>>,
    pub can_doc: bool,
    pub tick_cu: Vec<bool>,
    pub ch: CauHinhPhanTich,
    /// Tăng mỗi khi danh sách file đổi.
    pub the_he: u64,
}

impl LocTrangXg {
    pub fn moi(the_he: u64) -> Self {
        LocTrangXg {
            loc: BoLoc::TatCa,
            bang: BangNhanXg::moi(),
            files: HashMap::new(),
            ds: Vec::new(),
            thu_tu: Vec::new(),
            da_quet: false,
            n_trang: 0,
            n_xoay: 0,
            n_bo: 0,
            nhan: None,
            can_doc: true,
            tick_cu: Vec::new(),
            ch: CauHinhPhanTich::default(),
            the_he,
        }
    }

    /// Đang hiện lưới thay Gốc | Đích: bộ lọc Trắng (luôn có lưới, rỗng thì báo trống) hoặc bộ lọc Nghi khi có dữ liệu
    /// quét.
    pub fn dang_luoi(&self) -> bool {
        match self.loc {
            BoLoc::TatCa => false,
            BoLoc::Trang => true,
            BoLoc::NghiTrang | BoLoc::NghiXoay => self.da_quet,
        }
    }

    /// Bộ lọc Nghi đang chọn nhưng chưa có file đã tick nào được Scan: không còn gì để hiện.
    pub fn mat_du_lieu_nghi(&self) -> bool {
        self.loc.la_nghi() && !self.da_quet
    }

    /// Số trang còn cờ của từng loại (Nghi trắng, Nghi xoay) trên mọi file đã tick.
    pub fn dem(&self) -> (usize, usize) {
        (self.n_trang, self.n_xoay)
    }

    /// Số trang đã gán Trắng (tự bỏ khi xuất) trên mọi file đã tick.
    pub fn dem_bo(&self) -> usize {
        self.n_bo
    }

    pub fn thu_tu(&self) -> &[u32] {
        &self.thu_tu
    }

    pub fn muc(&self, k: u32) -> Option<&MucNghi> {
        self.thu_tu.iter().position(|&x| x == k).map(|i| &self.ds[i])
    }

    /// Id nội dung của file `vao` khi dữ liệu của file đã nạp vào bảng.
    pub fn id(&self, vao: usize) -> Option<Id> {
        self.files.get(&vao).map(|f| f.id)
    }

    /// Trang đã được duyệt là Trắng (bỏ khi xuất).
    pub fn trang_bo(&self, vao: usize, trang: u32) -> bool {
        self.bang.trang(KhoaTrang { vao: vao as u32, trang }).nhan() == NhanDuyet::Trang
    }

    /// Dựng lại danh sách lưới, số đếm và cờ "đã quét" theo các ô tick; nhãn / cờ lấy từ bảng.
    pub fn xay_ds(&mut self, tick: &[bool]) {
        let d = self.bang.dem_tick(tick);
        (self.n_trang, self.n_xoay, self.n_bo) = (d.nghi_trang as usize, d.nghi_xoay as usize, d.trang as usize);
        self.da_quet = self.files.iter().any(|(v, f)| f.da_quet && tick.get(*v).copied().unwrap_or(false));
        self.ds = self
            .bang
            .thu_tu(self.loc.nhom(), tick)
            .into_iter()
            .map(|k| {
                let t = self.bang.trang(k);
                let nghi_xoay = t.nghi_xoay().zip(t.goi_y.nghi_xoay).map(|(goc, (_, tin_cay))| (goc, tin_cay));
                MucNghi { vao: k.vao as usize, trang: k.trang, nghi_trang: t.goi_y.nghi_trang.filter(|_| t.nghi_trang()), nghi_xoay }
            })
            .collect();
        self.thu_tu = self.ds.iter().map(MucNghi::khoa).collect();
    }

    /// Nạp kết quả đọc nền. File có sửa sau lúc gửi đọc (`phien_ban_gui`) giữ nhãn trong bộ nhớ, chỉ lấy gợi ý mới; file
    /// khác lấy nguyên từ đĩa (nhập gói phiên, Ghi đè, máy khác đổi nhãn vẫn được nhận). `thao_tac(vao)` = thao tác riêng
    /// hiện có của file (góc xoay riêng).
    pub fn ap_du_lieu(&mut self, vao: Vec<usize>, ch: CauHinhPhanTich, phien_ban_gui: u64, data: Vec<DuLieuNghi>, thao_tac: impl Fn(usize) -> Vec<ThaoTac>) {
        self.ch = ch.clone();
        for (v, d) in vao.into_iter().zip(data) {
            let Some(id) = d.id else {
                if self.files.remove(&v).is_some() {
                    self.bang.nap_file(&DuLieuFile { vao: v as u32, da_quet: false, ket_qua: &[], duyet: &Default::default(), thao_tac: &[] }, &ch);
                }
                continue;
            };
            let tay;
            let duyet = if self.bang.sua_tu(v as u32) > phien_ban_gui {
                tay = self.bang.duyet_file(v as u32, d.duyet.luc);
                &tay
            } else {
                &d.duyet
            };
            let tt = thao_tac(v);
            self.bang.nap_file(&DuLieuFile { vao: v as u32, da_quet: d.da_quet, ket_qua: &d.ket_qua, duyet, thao_tac: &tt }, &ch);
            self.files.insert(v, FileDoc { id, da_quet: d.da_quet, ket_qua: d.ket_qua });
        }
    }

    /// (chỉ số file, id) của các file đã tick và đã Scan hướng ở Xóa ghim.
    pub fn id_da_quet_tick(&self, tick: &[bool]) -> Vec<(usize, Id)> {
        let mut ds: Vec<(usize, Id)> = self.files.iter().filter(|(v, f)| f.da_quet && tick.get(**v).copied().unwrap_or(false)).map(|(v, f)| (*v, f.id)).collect();
        ds.sort_unstable_by_key(|d| d.0);
        ds
    }

    /// Bỏ nhãn Trắng / Nội dung và xác nhận xoay của file `vao` trong bảng (không ghi bước hoàn tác); góc xoay riêng theo
    /// `thao_tac`. Phân tích lại dùng sau khi đã ghi bản duyệt rỗng vào kho.
    pub fn bo_nhan(&mut self, vao: usize, thao_tac: &[ThaoTac]) {
        if let Some(f) = self.files.get(&vao) {
            self.bang.nap_file(&DuLieuFile { vao: vao as u32, da_quet: f.da_quet, ket_qua: &f.ket_qua, duyet: &Default::default(), thao_tac }, &self.ch);
        }
    }

    /// Nhóm Nghi của file `vao` (rỗng khi chưa Scan) — tính theo nhãn hiện có trong bảng.
    fn nhom_file(&self, vao: usize) -> NhomTrang {
        match self.files.get(&vao) {
            Some(f) if f.da_quet => quet::phan_nhom(&f.ket_qua, &self.bang.duyet_file(vao as u32, 0), &self.ch),
            _ => NhomTrang::default(),
        }
    }

    /// Nhóm Nghi của các file `da_tick` (chỉ số trong `ds`) khi dữ liệu còn mới: đọc xong, cùng ngưỡng `ch`. Dữ liệu cũ
    /// (hoặc đang đọc) → `None`, nơi gọi tự đọc ở luồng nền.
    pub fn nhom_da_doc(&self, da_tick: &[usize], ch: &CauHinhPhanTich) -> Option<Vec<NhomTrang>> {
        let moi = !self.can_doc && self.nhan.is_none() && self.ch == *ch;
        moi.then(|| da_tick.iter().map(|&i| self.nhom_file(i)).collect())
    }
}

/// Đổi các thay đổi góc xoay riêng của `doi` (cùng 1 file) thành thao tác xoay trong `tt`.
fn ap_goc_vao_thao_tac(tt: &mut Vec<ThaoTac>, doi: &[&Doi]) {
    for (k, truoc, sau) in doi {
        if truoc.goc == sau.goc {
            continue;
        }
        match sau.goc {
            Some(g) => {
                quet::xoay_thu(tt, k.trang, g);
            }
            None => tt.retain(|t| !(t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(k.trang))),
        }
    }
}

impl ManXoaGhim {
    /// Thao tác riêng của file `vao` đang có (file đang xem lấy bản đang sửa).
    pub(super) fn thao_tac_rieng_hien(&self, vao: usize) -> &[ThaoTac] {
        if vao == self.chon {
            &self.bo.vf.thao_tac
        } else {
            self.tinh_trang.get(vao).map_or(&[], |t| t.thao_tac.as_slice())
        }
    }

    /// File `vao` là kết quả ghi đè của lần chạy trước (nhãn Trắng không bao giờ áp được).
    pub(super) fn da_ghi_de_file(&self, vao: usize) -> bool {
        if vao == self.chon { self.bo.da_ghi_de } else { self.tinh_trang.get(vao).is_some_and(|t| t.da_ghi_de) }
    }

    /// Mỗi khung hình: nhận dữ liệu nhãn từ luồng nền, theo dõi đổi tick (lọc lại, không đọc đĩa), xin đọc khi cần.
    /// `true` khi vừa nạp xong 1 lượt dữ liệu.
    pub(super) fn cap_nhat_nhan(&mut self, ctx: &egui::Context) -> bool {
        let mut vua_nap = false;
        if let Some(n) = &self.loc_nhan.nhan {
            match n.try_recv() {
                Ok((the_he, phien_ban, vao, ch, data)) => {
                    self.loc_nhan.nhan = None;
                    if the_he == self.loc_nhan.the_he {
                        let tt: HashMap<usize, Vec<ThaoTac>> = vao.iter().map(|&v| (v, self.thao_tac_rieng_hien(v).to_vec())).collect();
                        self.loc_nhan.ap_du_lieu(vao, ch, phien_ban, data, |v| tt.get(&v).cloned().unwrap_or_default());
                        self.lam_moi_ds();
                        vua_nap = true;
                    } else {
                        self.loc_nhan.can_doc = true;
                    }
                }
                Err(TryRecvError::Disconnected) => self.loc_nhan.nhan = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(60)),
            }
        }
        if self.loc_nhan.tick_cu != self.chon_chay {
            self.loc_nhan.tick_cu = self.chon_chay.clone();
            self.lam_moi_ds();
            if self.loc_nhan.mat_du_lieu_nghi() {
                self.loc_nhan.loc = BoLoc::TatCa;
            }
        }
        if self.loc_nhan.can_doc && self.loc_nhan.nhan.is_none() && self.thu_muc.is_some() && !self.ds.is_empty() {
            self.chay_doc_nhan(ctx);
        }
        vua_nap
    }

    /// Đọc nhãn + kết quả quét của mọi file có id ở luồng nền.
    fn chay_doc_nhan(&mut self, ctx: &egui::Context) {
        let vao: Vec<usize> = (0..self.ds.len()).collect();
        let viec: Vec<(PathBuf, PathBuf)> = self.ds.clone();
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let (the_he, phien_ban) = (self.loc_nhan.the_he, self.loc_nhan.bang.phien_ban);
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let d = lo::doc_nghi_chi_tiet(crate::chung::kho::chung(), kho_xg::chung(), &viec, &ch);
            let _ = gui.send((the_he, phien_ban, vao, ch, d));
            ctx.request_repaint();
        });
        self.loc_nhan.nhan = Some(nhan);
        self.loc_nhan.can_doc = false;
    }

    /// Danh sách file đổi: bỏ toàn bộ dữ liệu nhãn, đọc lại ở thế hệ mới.
    pub(super) fn lam_moi_nhan(&mut self) {
        self.loc_nhan = LocTrangXg::moi(self.loc_nhan.the_he + 1);
    }

    /// File `vao` chưa có trong bảng hoặc đã đổi id (vd. ghi đè): đọc riêng file đó ngay để sửa nhãn trên dữ liệu đúng.
    /// `false` khi không đọc được id nội dung của file.
    pub(super) fn bao_dam_file_nhan(&mut self, vao: usize) -> bool {
        let Some(id) = self.bo.id_file.filter(|_| vao == self.chon) else { return self.loc_nhan.id(vao).is_some() };
        if self.loc_nhan.id(vao) == Some(id) {
            return true;
        }
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let viec = vec![self.ds[vao].clone()];
        let data = lo::doc_nghi_chi_tiet(crate::chung::kho::chung(), kho_xg::chung(), &viec, &ch);
        let tt = self.thao_tac_rieng_hien(vao).to_vec();
        let pb = self.loc_nhan.bang.phien_ban;
        self.loc_nhan.ap_du_lieu(vec![vao], ch, pb, data, |_| tt.clone());
        self.lam_moi_ds();
        self.loc_nhan.id(vao) == Some(id)
    }

    /// Ghi lô các trang đổi vào kho và cập nhật màn (điểm ghi duy nhất của nhãn): `DUYET_FILE` từ bảng + thao tác xoay
    /// riêng theo góc đổi, 1 lần khoá kho, 1 lần `day()`. `buoc_chinh`: file đang xem ghi thêm 1 bước hoàn tác của màn
    /// chính; `false` khi chính lịch sử của bảng đang hoàn tác (bỏ bước đã ghi ở màn chính).
    pub(super) fn ghi_sua(&mut self, doi: &[Doi], buoc_chinh: bool) {
        if doi.is_empty() {
            return;
        }
        let luc = crate::chung::moc_sua::bay_gio_ms();
        let mut theo_file: BTreeMap<u32, Vec<&Doi>> = BTreeMap::new();
        for d in doi {
            theo_file.entry(d.0.vao).or_default().push(d);
        }
        // (file, thao tác riêng mới, duyệt đổi của bước)
        let mut ap: Vec<(usize, Vec<ThaoTac>, DuyetCuaBuoc)> = Vec::new();
        {
            let mut k = kho_xg::kho();
            for (vao, ds) in &theo_file {
                let vao = *vao as usize;
                let Some(id) = self.loc_nhan.id(vao) else { continue };
                kho_xg::ghi_duyet(&mut k, id, &self.loc_nhan.bang.duyet_file(vao as u32, luc));
                let cu: Vec<ThaoTac> = if vao == self.chon { self.bo.vf.thao_tac.clone() } else { kho_xg::doc_vung_file(&mut k, id).map(|v| v.thao_tac).unwrap_or_default() };
                let mut tt = cu.clone();
                ap_goc_vao_thao_tac(&mut tt, ds);
                if vao != self.chon && tt != cu {
                    let mut vf = kho_xg::doc_vung_file(&mut k, id).unwrap_or_default();
                    vf.thao_tac = tt.clone();
                    vf.luc = luc;
                    kho_xg::ghi_vung_file(&mut k, id, &vf);
                }
                let duyet = ds
                    .iter()
                    .filter(|(_, truoc, sau)| (truoc.tay, truoc.xac_nhan_xoay) != (sau.tay, sau.xac_nhan_xoay))
                    .map(|(key, truoc, sau)| (key.trang, DuyetTrang { nhan: truoc.tay, xac_nhan_xoay: truoc.xac_nhan_xoay }, DuyetTrang { nhan: sau.tay, xac_nhan_xoay: sau.xac_nhan_xoay }))
                    .collect();
                ap.push((vao, tt, duyet));
            }
            if let Err(e) = k.day() {
                self.loi = Some(format!("Chưa lưu được kết quả duyệt: {e}"));
            }
        }
        for (vao, tt, duyet) in ap {
            if vao == self.chon {
                if buoc_chinh {
                    self.bo.ghi_buoc_duyet(duyet);
                } else {
                    self.bo.bo_buoc_duyet_cuoi();
                }
                self.bo.thay_thao_tac_rieng(tt);
            } else if let Some(t) = self.tinh_trang.get_mut(vao) {
                t.thao_tac = tt;
            }
            if let Some(t) = self.tinh_trang.get_mut(vao) {
                t.trang_trang = self.loc_nhan.bang.trang_b(vao as u32);
            }
        }
        self.lam_moi_ds();
    }

    /// Đồng bộ góc xoay riêng trong bảng với thao tác đang có của các file `vao` (xoay bằng thanh công cụ không qua bảng).
    pub(super) fn dong_bo_goc_file(&mut self, vao: impl IntoIterator<Item = usize>) {
        for v in vao {
            let tt = self.thao_tac_rieng_hien(v).to_vec();
            self.loc_nhan.bang.dong_bo_goc(v as u32, &tt);
        }
    }

    /// B / C ở Gốc | Đích (không popup, không ô gõ, không phím phụ): gán Trắng / Nội dung cho các trang chọn ở cột thu
    /// nhỏ của file đang xem (không chọn nhiều thì trang đang xem), kể cả file chưa Scan / chưa tick.
    pub(super) fn phim_nhan_tat_ca(&mut self, ctx: &egui::Context) {
        let nhan = ctx.input(|i| {
            if i.modifiers.any() {
                None
            } else if i.key_pressed(egui::Key::B) {
                Some(NhanDuyet::Trang)
            } else if i.key_pressed(egui::Key::C) {
                Some(NhanDuyet::NoiDung)
            } else {
                None
            }
        });
        let Some(nhan) = nhan else { return };
        if !self.dang_mo() || self.kho_trang.is_empty() || self.chon >= self.ds.len() {
            return;
        }
        if nhan == NhanDuyet::Trang && self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        if self.bo.id_file.is_none() || !self.bao_dam_file_nhan(self.chon) {
            self.loi = Some("Không đọc được PDF này — không gán nhãn được".into());
            return;
        }
        let vao = self.chon;
        let ks: Vec<KhoaTrang> = self.ds_trang_chon().into_iter().map(|t| KhoaTrang { vao: vao as u32, trang: t }).collect();
        let doi = self.loc_nhan.bang.gan(LocXg::TatCa, &ks, &ks, nhan);
        let Some(dau) = ks.first() else { return };
        let moi = self.loc_nhan.bang.trang(*dau).nhan();
        let chu = if ks.len() == 1 { self.ten_trang_nghi(vao, dau.trang) } else { format!("{} trang", ks.len()) };
        let mut thong_bao = format!("{chu} được gán nhãn: {}", if moi == NhanDuyet::Trang { "Trắng — bỏ khi xuất" } else { "Nội dung — giữ" });
        if !self.chon_chay.get(vao).copied().unwrap_or(false) {
            thong_bao += " (file chưa tick — không thực hiện)";
        }
        self.ghi_sua(&doi, true);
        self.bao(thong_bao);
    }

    /// Hoàn tác của màn chính (Ctrl+Z, nút Hoàn tác, menu chuột phải). Bước do duyệt tạo trả lại thao tác riêng và đặt lại
    /// nhãn đúng các trang của bước: trang đã bị sửa tiếp ở nơi khác (lưới) thì bỏ qua và báo.
    pub(super) fn hoan_tac_chinh(&mut self) -> bool {
        let ok = self.bo.hoan_tac();
        let buoc = self.bo.lay_duyet_khoi_phuc();
        if ok && self.loc_nhan.id(self.chon).is_some() && self.loc_nhan.id(self.chon) == self.bo.id_file {
            self.khoi_phuc_duyet(buoc.unwrap_or_default());
        }
        ok
    }

    fn khoi_phuc_duyet(&mut self, buoc: DuyetCuaBuoc) {
        let vao = self.chon;
        let Some(id) = self.loc_nhan.id(vao) else { return };
        self.dong_bo_goc_file([vao]);
        let mut bo_qua = 0;
        let mut da_doi = false;
        for (trang, cu, moi) in buoc {
            let k = KhoaTrang { vao: vao as u32, trang };
            let hien = self.loc_nhan.bang.trang(k).sua;
            if (hien.tay, hien.xac_nhan_xoay) == (moi.nhan, moi.xac_nhan_xoay) {
                self.loc_nhan.bang.dat_lai(k, SuaXg { tay: cu.nhan, xac_nhan_xoay: cu.xac_nhan_xoay, goc: hien.goc });
                da_doi = true;
            } else {
                bo_qua += 1;
            }
        }
        if da_doi {
            let mut k = kho_xg::kho();
            kho_xg::ghi_duyet(&mut k, id, &self.loc_nhan.bang.duyet_file(vao as u32, crate::chung::moc_sua::bay_gio_ms()));
            if let Err(e) = k.day() {
                self.loi = Some(format!("Chưa lưu được kết quả duyệt: {e}"));
            }
            drop(k);
            if let Some(t) = self.tinh_trang.get_mut(vao) {
                t.trang_trang = self.loc_nhan.bang.trang_b(vao as u32);
            }
        }
        if bo_qua > 0 {
            self.bao(format!("{bo_qua} trang đã sửa tiếp — không hoàn tác nhãn của các trang đó"));
        }
        self.lam_moi_ds();
    }
}
