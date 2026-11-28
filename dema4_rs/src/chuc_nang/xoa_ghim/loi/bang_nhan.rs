//! Bảng nhãn của màn Xóa ghim: nhãn Trắng (B) / Nội dung (C), cờ Nghi trắng / Nghi xoay, góc xoay riêng của trang,
//! bộ lọc, số đếm cộng dồn theo file, hoàn tác / làm lại riêng từng bộ lọc.
//!
//! Chép từ `BangTrang` của Tách và đổi sang dữ liệu Xóa ghim: chỉ có nhãn B / C (không Index / Split / xoá / văn
//! bản), khoá trang là (chỉ số file, trang từ 0), bảng thưa (chỉ trang có gợi ý hoặc có sửa). Thuần: không chạm
//! kho, không egui — lớp trên đọc / ghi `DuyetFile` và thao tác xoay riêng qua [`BangNhanXg::duyet_file`] và
//! danh sách đổi mà các hàm sửa trả về.
//!
//! Cờ Nghi tính giống `quet::phan_nhom`: nhãn tay bất kỳ → không Nghi trắng; trang B → không còn nghi; đã xác nhận
//! xoay → không Nghi xoay. Khác Tách có chủ ý: C trên trang Nghi trắng lưu `tay = NoiDung` (Xóa ghim không có cờ
//! giữ nội dung riêng; khớp `NhanDuyet::NoiDung` đang lưu trong kho).

use super::kho::{DuyetFile, DuyetTrang, NhanDuyet};
use super::thao_tac::{LoaiThaoTac, ThaoTac};
use super::vung::ApTrang;
use crate::chung::pdf::cache_trang::TrangCache;
use crate::chung::phan_tich::chi_so_trang::{phan_loai, LoaiTrang};
use crate::chung::phan_tich::huong_trang::ket_luan;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use std::collections::{BTreeMap, BTreeSet};

/// Số bước hoàn tác tối đa của mỗi bộ lọc.
pub const BUOC_TOI_DA: usize = 100;

/// Trang `trang` (từ 0) của file thứ `vao` trong danh sách file của màn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KhoaTrang {
    pub vao: u32,
    pub trang: u32,
}

/// Gợi ý tự động của máy (từ kết quả phân tích + ngưỡng hiện tại).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GoiY {
    /// `Some(true)` = nghi trắng, gợi ý Trắng; `Some(false)` = nghi trắng, chưa rõ.
    pub nghi_trang: Option<bool>,
    /// `(góc cần xoay, độ tin cậy)` khi mô hình đủ tin cậy là trang cần xoay.
    pub nghi_xoay: Option<(u16, f32)>,
}

/// Phần người dùng sửa được của 1 trang (đơn vị lưu của bước hoàn tác).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SuaXg {
    pub tay: Option<NhanDuyet>,
    pub xac_nhan_xoay: bool,
    /// Góc xoay riêng của trang (thao tác xoay `MotTrang`); `Some(0)` = đã chỉnh về chiều gốc.
    pub goc: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrangXg {
    pub goi_y: GoiY,
    pub sua: SuaXg,
}

impl TrangXg {
    pub fn nhan(&self) -> NhanDuyet {
        self.sua.tay.unwrap_or(NhanDuyet::NoiDung)
    }

    /// Còn Nghi trắng: máy nghi và người chưa gán nhãn nào.
    pub fn nghi_trang(&self) -> bool {
        self.goi_y.nghi_trang.is_some() && self.sua.tay.is_none()
    }

    /// Góc đề xuất khi còn Nghi xoay: trang B ẩn cờ (về C hiện lại), đã xác nhận thì hết cờ.
    pub fn nghi_xoay(&self) -> Option<u16> {
        let (goc, _) = self.goi_y.nghi_xoay?;
        (self.nhan() == NhanDuyet::NoiDung && !self.sua.xac_nhan_xoay).then_some(goc)
    }

    #[cfg(test)]
    /// Nghi xoay đã chỉnh góc, chờ xác nhận.
    pub fn da_chinh(&self) -> bool {
        self.sua.goc.is_some()
    }

    fn mac_dinh(&self) -> bool {
        *self == TrangXg::default()
    }
}

/// Bộ lọc của màn. `TatCa` không phải lưới: chỉ là nhóm hoàn tác của trang đang xem ở màn chính.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocXg {
    TatCa,
    Trang,
    NghiTrang,
    NghiXoay,
}

impl LocXg {
    fn chi_so(self) -> usize {
        self as usize
    }
}

/// Số đếm (trang) theo nhãn / cờ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dem {
    pub trang: u32,
    pub nghi_trang: u32,
    pub nghi_xoay: u32,
}

impl Dem {
    fn cua(t: &TrangXg) -> Self {
        Dem { trang: (t.nhan() == NhanDuyet::Trang) as u32, nghi_trang: t.nghi_trang() as u32, nghi_xoay: t.nghi_xoay().is_some() as u32 }
    }

    fn cong(&mut self, d: Dem, dau: i64) {
        for (a, b) in [(&mut self.trang, d.trang), (&mut self.nghi_trang, d.nghi_trang), (&mut self.nghi_xoay, d.nghi_xoay)] {
            *a = (*a as i64 + dau * b as i64) as u32;
        }
    }

    #[cfg(test)]
    /// Số trang của bộ lọc (`TatCa` không có số đếm trong mô hình: tổng số trang do lớp trên biết).
    pub fn theo_loc(&self, l: LocXg) -> u32 {
        match l {
            LocXg::TatCa => 0,
            LocXg::Trang => self.trang,
            LocXg::NghiTrang => self.nghi_trang,
            LocXg::NghiXoay => self.nghi_xoay,
        }
    }
}

/// 1 trang đổi: (khoá, sửa trước, sửa sau). Lớp trên ghi `.2` xuống kho.
pub type Doi = (KhoaTrang, SuaXg, SuaXg);

#[derive(Debug, Clone)]
struct Buoc {
    mo_ta: String,
    doi: Vec<Doi>,
    /// Vùng chọn lúc làm (trả lại khi hoàn tác / làm lại).
    chon: Vec<KhoaTrang>,
}

#[derive(Debug, Clone, Default)]
struct LichSu {
    hoan_tac: Vec<Buoc>,
    lam_lai: Vec<Buoc>,
}

/// Kết quả hoàn tác / làm lại 1 bước.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KetQuaDao {
    pub mo_ta: String,
    pub so_trang: usize,
    /// Trang đã bị sửa tiếp ở nhóm khác → bỏ qua, không ghi đè.
    pub bo_qua: usize,
    pub chon: Vec<KhoaTrang>,
    /// Các trang thực sự đổi: (khoá, sửa trước khi đảo, sửa sau khi đảo).
    pub doi: Vec<Doi>,
}

#[cfg(test)]
/// Việc Enter làm trong bộ lọc Nghi xoay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterXoay {
    /// Chưa chỉnh → đặt góc đề xuất.
    XoayDeXuat,
    /// Mọi trang cờ đang chọn đã chỉnh → xác nhận.
    XacNhan,
    KhongCo,
}

/// Dữ liệu của 1 file để dựng / nạp lại bảng.
pub struct DuLieuFile<'a> {
    pub vao: u32,
    /// Đã Scan hướng ở Xóa ghim. Chưa quét: không có gợi ý, nhãn tay (B) vẫn có.
    pub da_quet: bool,
    pub ket_qua: &'a [TrangCache],
    pub duyet: &'a DuyetFile,
    /// Thao tác của file; chỉ xoay `MotTrang` được đọc (góc xoay riêng).
    pub thao_tac: &'a [ThaoTac],
}

pub struct BangNhanXg {
    trang: BTreeMap<KhoaTrang, TrangXg>,
    da_quet: BTreeSet<u32>,
    dem_file: Vec<Dem>,
    lich_su: [LichSu; 4],
    /// Tăng mỗi khi có trang đổi (sửa, hoàn tác, nạp lại).
    pub phien_ban: u64,
    /// `phien_ban` của lần người dùng sửa file gần nhất — lớp trên dùng để gộp kết quả đọc nền về muộn theo file.
    sua_tu: BTreeMap<u32, u64>,
}

fn khoang(vao: u32) -> std::ops::RangeInclusive<KhoaTrang> {
    KhoaTrang { vao, trang: 0 }..=KhoaTrang { vao, trang: u32::MAX }
}

impl BangNhanXg {
    pub fn moi() -> Self {
        BangNhanXg { trang: BTreeMap::new(), da_quet: BTreeSet::new(), dem_file: Vec::new(), lich_su: Default::default(), phien_ban: 0, sua_tu: BTreeMap::new() }
    }

    #[cfg(test)]
    pub fn tu_du_lieu(files: &[DuLieuFile], ch: &CauHinhPhanTich) -> Self {
        let mut b = Self::moi();
        for f in files {
            b.nap_file(f, ch);
        }
        b
    }

    /// Thay toàn bộ dữ liệu của 1 file (kết quả phân tích mới, đổi ngưỡng, đọc lại nền). Không ghi lịch sử.
    pub fn nap_file(&mut self, f: &DuLieuFile, ch: &CauHinhPhanTich) {
        let vao = f.vao;
        let cu: Vec<KhoaTrang> = self.trang.range(khoang(vao)).map(|(k, _)| *k).collect();
        for k in cu {
            self.trang.remove(&k);
        }
        self.dem_file_mut(vao);
        self.dem_file[vao as usize] = Dem::default();
        if f.da_quet {
            self.da_quet.insert(vao);
        } else {
            self.da_quet.remove(&vao);
        }

        let mut moi: BTreeMap<u32, TrangXg> = BTreeMap::new();
        if f.da_quet {
            for (i, t) in f.ket_qua.iter().enumerate() {
                let Some(kq) = &t.ket_qua else { continue };
                let nghi_trang = kq.chi_so.and_then(|cs| match phan_loai(cs, ch.nguong_trang, ch.nguong_nghi) {
                    LoaiTrang::Trang => Some(true),
                    LoaiTrang::NghiTrang => Some(false),
                    LoaiTrang::NoiDung => None,
                });
                let nghi_xoay = kq.huong.and_then(|pb| ket_luan(&pb, ch.tin_cay_xoay)).filter(|h| h.goc != 0).map(|h| (h.goc, h.tin_cay));
                moi.entry(i as u32).or_default().goi_y = GoiY { nghi_trang, nghi_xoay };
            }
        }
        for (&t, d) in &f.duyet.trang {
            let s = &mut moi.entry(t).or_default().sua;
            s.tay = d.nhan;
            s.xac_nhan_xoay = d.xac_nhan_xoay;
        }
        for th in f.thao_tac {
            if let (LoaiThaoTac::Xoay, ApTrang::MotTrang(t)) = (th.loai, th.ap_trang) {
                moi.entry(t).or_default().sua.goc = Some(th.gia_tri.rem_euclid(360) as u16);
            }
        }
        for (t, x) in moi {
            if x.mac_dinh() {
                continue;
            }
            self.dem_file[vao as usize].cong(Dem::cua(&x), 1);
            self.trang.insert(KhoaTrang { vao, trang: t }, x);
        }
        self.phien_ban += 1;
    }

    fn dem_file_mut(&mut self, vao: u32) {
        if self.dem_file.len() <= vao as usize {
            self.dem_file.resize(vao as usize + 1, Dem::default());
        }
    }

    pub fn trang(&self, k: KhoaTrang) -> TrangXg {
        self.trang.get(&k).copied().unwrap_or_default()
    }

    #[cfg(test)]
    /// Số đếm của file `vao` (0 nếu file chưa có trong bảng).
    pub fn dem_file(&self, vao: u32) -> Dem {
        self.dem_file.get(vao as usize).copied().unwrap_or_default()
    }

    /// Tổng số đếm của các file đang tick: cộng lại `dem_file`, không quét trang.
    pub fn dem_tick(&self, tick: &[bool]) -> Dem {
        let mut d = Dem::default();
        for (vao, x) in self.dem_file.iter().enumerate() {
            if tick.get(vao).copied().unwrap_or(false) {
                d.cong(*x, 1);
            }
        }
        d
    }

    #[cfg(test)]
    pub fn dem(&self, l: LocXg, tick: &[bool]) -> u32 {
        self.dem_tick(tick).theo_loc(l)
    }

    pub fn sua_tu(&self, vao: u32) -> u64 {
        self.sua_tu.get(&vao).copied().unwrap_or(0)
    }

    /// Đổi 1 trang (người dùng sửa / hoàn tác) và cập nhật số đếm.
    fn dat(&mut self, k: KhoaTrang, sua: SuaXg) {
        self.phien_ban += 1;
        self.sua_tu.insert(k.vao, self.phien_ban);
        self.dem_file_mut(k.vao);
        let mut t = self.trang.get(&k).copied().unwrap_or_default();
        let truoc = Dem::cua(&t);
        t.sua = sua;
        let sau = Dem::cua(&t);
        self.dem_file[k.vao as usize].cong(truoc, -1);
        self.dem_file[k.vao as usize].cong(sau, 1);
        if t.mac_dinh() {
            self.trang.remove(&k);
        } else {
            self.trang.insert(k, t);
        }
    }

    /// Đặt lại phần sửa của 1 trang mà không ghi bước hoàn tác (lớp trên đã tự xử lý lịch sử: hoàn tác ở màn chính, đồng
    /// bộ góc xoay riêng). Vẫn tính là người dùng đã sửa file (`sua_tu`).
    pub fn dat_lai(&mut self, k: KhoaTrang, sua: SuaXg) {
        if self.trang(k).sua != sua {
            self.dat(k, sua);
        }
    }

    /// Đồng bộ góc xoay riêng của file `vao` theo danh sách thao tác riêng hiện có (xoay bằng thanh công cụ, hoàn tác ở
    /// màn chính làm thao tác đổi mà không qua bảng). Không ghi bước hoàn tác.
    pub fn dong_bo_goc(&mut self, vao: u32, thao_tac: &[ThaoTac]) {
        let mut moi: BTreeMap<u32, u16> = BTreeMap::new();
        for th in thao_tac {
            if let (LoaiThaoTac::Xoay, ApTrang::MotTrang(t)) = (th.loai, th.ap_trang) {
                moi.insert(t, th.gia_tri.rem_euclid(360) as u16);
            }
        }
        let cu: Vec<(KhoaTrang, SuaXg)> = self.trang.range(khoang(vao)).filter(|(_, t)| t.sua.goc.is_some()).map(|(k, t)| (*k, t.sua)).collect();
        for (k, s) in cu {
            if !moi.contains_key(&k.trang) {
                self.dat_lai(k, SuaXg { goc: None, ..s });
            }
        }
        for (t, g) in moi {
            let k = KhoaTrang { vao, trang: t };
            let s = self.trang(k).sua;
            self.dat_lai(k, SuaXg { goc: Some(g), ..s });
        }
    }

    /// Điểm duy nhất người dùng sửa trang: áp `f` lên từng trang trong `ds` (bỏ trùng), ghi 1 bước vào nhóm `nhom`.
    /// Trả các trang thực sự đổi (rỗng → không ghi bước).
    pub fn sua(&mut self, nhom: LocXg, mo_ta: &str, ds: &[KhoaTrang], chon: &[KhoaTrang], f: impl Fn(&TrangXg) -> SuaXg) -> Vec<Doi> {
        let mut doi = Vec::new();
        for &k in ds.iter().collect::<BTreeSet<_>>() {
            let t = self.trang(k);
            let moi = f(&t);
            if moi != t.sua {
                self.dat(k, moi);
                doi.push((k, t.sua, moi));
            }
        }
        if !doi.is_empty() {
            let ls = &mut self.lich_su[nhom.chi_so()];
            ls.lam_lai.clear();
            ls.hoan_tac.push(Buoc { mo_ta: format!("{mo_ta} {} trang", doi.len()), doi: doi.clone(), chon: chon.to_vec() });
            if ls.hoan_tac.len() > BUOC_TOI_DA {
                ls.hoan_tac.remove(0);
            }
        }
        doi
    }

    #[cfg(test)]
    /// Mô tả bước sẽ hoàn tác / làm lại của nhóm (cho tooltip); `None` = hết bước.
    pub fn buoc_ke(&self, nhom: LocXg, lam_lai: bool) -> Option<&str> {
        let ls = &self.lich_su[nhom.chi_so()];
        if lam_lai { ls.lam_lai.last() } else { ls.hoan_tac.last() }.map(|b| b.mo_ta.as_str())
    }

    fn dao(&mut self, nhom: LocXg, lam_lai: bool) -> Option<KetQuaDao> {
        let i = nhom.chi_so();
        let buoc = if lam_lai { self.lich_su[i].lam_lai.pop()? } else { self.lich_su[i].hoan_tac.pop()? };
        let mut doi = Vec::new();
        for &(k, truoc, sau) in &buoc.doi {
            let (hien_tai, dich) = if lam_lai { (truoc, sau) } else { (sau, truoc) };
            if self.trang(k).sua == hien_tai {
                self.dat(k, dich);
                doi.push((k, hien_tai, dich));
            }
        }
        let kq = KetQuaDao { mo_ta: buoc.mo_ta.clone(), so_trang: doi.len(), bo_qua: buoc.doi.len() - doi.len(), chon: buoc.chon.clone(), doi };
        if lam_lai { &mut self.lich_su[i].hoan_tac } else { &mut self.lich_su[i].lam_lai }.push(buoc);
        Some(kq)
    }

    pub fn hoan_tac(&mut self, nhom: LocXg) -> Option<KetQuaDao> {
        self.dao(nhom, false)
    }

    pub fn lam_lai(&mut self, nhom: LocXg) -> Option<KetQuaDao> {
        self.dao(nhom, true)
    }

    /// Bỏ mọi lịch sử (Phân tích lại: nhãn bị bỏ, bước cũ trỏ sai).
    pub fn bo_lich_su(&mut self) {
        self.lich_su = Default::default();
    }

    /// Bỏ phần lịch sử của 1 file (file đổi id sau Ghi đè: số trang đổi, bước cũ trỏ sai trang); bước hết trang thì bỏ.
    pub fn bo_lich_su_file(&mut self, vao: u32) {
        for ls in &mut self.lich_su {
            for ds in [&mut ls.hoan_tac, &mut ls.lam_lai] {
                for b in ds.iter_mut() {
                    b.doi.retain(|(k, _, _)| k.vao != vao);
                    b.chon.retain(|k| k.vao != vao);
                }
                ds.retain(|b| !b.doi.is_empty());
            }
        }
    }

    // ---- Thao tác (mỗi hàm = 1 bước hoàn tác) ----

    /// B bật / tắt (mọi trang áp dụng đã là Trắng → về Nội dung; còn lại → Trắng); C = Nội dung.
    /// Trang đã mang đúng nhãn đó giữ nguyên, trừ C trên trang Nghi trắng (ghi `tay = NoiDung` để hết cờ).
    pub fn gan(&mut self, nhom: LocXg, ds: &[KhoaTrang], chon: &[KhoaTrang], nhan: NhanDuyet) -> Vec<Doi> {
        let tat = nhan == NhanDuyet::Trang && !ds.is_empty() && ds.iter().all(|&k| self.trang(k).nhan() == NhanDuyet::Trang);
        let (dich, mo_ta) = match (tat, nhan) {
            (_, NhanDuyet::NoiDung) => (NhanDuyet::NoiDung, "giữ nội dung"),
            (true, _) => (NhanDuyet::NoiDung, "bỏ Trắng"),
            (false, _) => (NhanDuyet::Trang, "gán Trắng"),
        };
        self.sua(nhom, mo_ta, ds, chon, |t| if t.nhan() == dich && !t.nghi_trang() { t.sua } else { SuaXg { tay: Some(dich), ..t.sua } })
    }

    /// R / Shift+R: cộng dồn góc xoay riêng cho mọi trang chọn.
    pub fn xoay(&mut self, nhom: LocXg, ds: &[KhoaTrang], chon: &[KhoaTrang], them: u16) -> Vec<Doi> {
        self.sua(nhom, &format!("xoay {them}°"), ds, chon, |t| SuaXg { goc: Some((t.sua.goc.unwrap_or(0) + them) % 360), ..t.sua })
    }

    /// Đặt (không cộng dồn) góc đề xuất cho trang Nghi xoay; trang vẫn trong danh sách.
    pub fn xoay_de_xuat(&mut self, nhom: LocXg, ds: &[KhoaTrang], chon: &[KhoaTrang]) -> Vec<Doi> {
        self.sua(nhom, "xoay đề xuất", ds, chon, |t| match t.nghi_xoay() {
            Some(g) => SuaXg { goc: Some(g), ..t.sua },
            None => t.sua,
        })
    }

    /// C trong bộ lọc Nghi xoay: về chiều gốc 0°, giữ cờ.
    pub fn ve_chieu_goc(&mut self, nhom: LocXg, ds: &[KhoaTrang], chon: &[KhoaTrang]) -> Vec<Doi> {
        self.sua(nhom, "về chiều gốc", ds, chon, |t| match t.nghi_xoay() {
            Some(_) => SuaXg { goc: Some(0), ..t.sua },
            None => t.sua,
        })
    }

    /// Chốt góc hiện tại (0° = đề xuất sai), bỏ cờ Nghi xoay.
    pub fn xac_nhan_xoay(&mut self, nhom: LocXg, ds: &[KhoaTrang], chon: &[KhoaTrang]) -> Vec<Doi> {
        self.sua(nhom, "xác nhận xoay", ds, chon, |t| match t.nghi_xoay() {
            Some(_) => SuaXg { xac_nhan_xoay: true, ..t.sua },
            None => t.sua,
        })
    }

    #[cfg(test)]
    /// Enter trong bộ lọc Nghi xoay: lần đầu xoay đề xuất, khi mọi trang cờ đang chọn đã chỉnh thì xác nhận.
    pub fn viec_enter_xoay(&self, ds: &[KhoaTrang]) -> EnterXoay {
        let co: Vec<TrangXg> = ds.iter().map(|&k| self.trang(k)).filter(|t| t.nghi_xoay().is_some()).collect();
        match (co.is_empty(), co.iter().all(|t| t.da_chinh())) {
            (true, _) => EnterXoay::KhongCo,
            (false, true) => EnterXoay::XacNhan,
            (false, false) => EnterXoay::XoayDeXuat,
        }
    }

    /// Duyệt Nghi trắng trong bộ lọc: Trắng / Nội dung gán nhãn. Chỉ áp trang còn cờ.
    pub fn duyet_nghi_trang(&mut self, ds: &[KhoaTrang], chon: &[KhoaTrang], nhan: NhanDuyet) -> Vec<Doi> {
        let mo_ta = if nhan == NhanDuyet::Trang { "gán Trắng" } else { "giữ nội dung" };
        self.sua(LocXg::NghiTrang, mo_ta, ds, chon, |t| if t.nghi_trang() { SuaXg { tay: Some(nhan), ..t.sua } } else { t.sua })
    }

    // ---- Hiển thị ----

    pub fn thuoc_loc(&self, k: KhoaTrang, l: LocXg) -> bool {
        let t = self.trang(k);
        match l {
            LocXg::TatCa => true,
            LocXg::Trang => t.nhan() == NhanDuyet::Trang,
            LocXg::NghiTrang => t.nghi_trang(),
            LocXg::NghiXoay => t.nghi_xoay().is_some(),
        }
    }

    /// Thứ tự hiện của lưới `l` (theo file rồi trang), chỉ file đang tick. `TatCa` không phải lưới → rỗng.
    pub fn thu_tu(&self, l: LocXg, tick: &[bool]) -> Vec<KhoaTrang> {
        if l == LocXg::TatCa {
            return Vec::new();
        }
        self.trang.keys().copied().filter(|k| tick.get(k.vao as usize).copied().unwrap_or(false) && self.thuoc_loc(*k, l)).collect()
    }

    // ---- Sang kho ----

    /// Trang (từ 0, tăng dần) của file gán Trắng — đúng tập `lo::trang_bo` đọc từ kho.
    pub fn trang_b(&self, vao: u32) -> Vec<u32> {
        self.trang.range(khoang(vao)).filter(|(_, t)| t.nhan() == NhanDuyet::Trang).map(|(k, _)| k.trang).collect()
    }

    /// Bản `DuyetFile` của file `vao` (mốc sửa `luc`, ms). Chỉ trang có nhãn tay hoặc đã xác nhận xoay.
    pub fn duyet_file(&self, vao: u32, luc: u64) -> DuyetFile {
        let mut d = DuyetFile { luc, trang: BTreeMap::new() };
        for (k, t) in self.trang.range(khoang(vao)) {
            let m = DuyetTrang { nhan: t.sua.tay, xac_nhan_xoay: t.sua.xac_nhan_xoay };
            if m != DuyetTrang::default() {
                d.trang.insert(k.trang, m);
            }
        }
        d
    }

    /// Có file nào đang tick, đã quét, mang nhãn B / C hoặc xác nhận xoay do người dùng (Scan hướng lại sẽ bỏ).
    pub fn co_sua_tay(&self, tick: &[bool]) -> bool {
        self.trang.iter().any(|(k, t)| {
            tick.get(k.vao as usize).copied().unwrap_or(false) && self.da_quet.contains(&k.vao) && (t.sua.tay.is_some() || t.sua.xac_nhan_xoay)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::xoa_ghim::loi::quet::phan_nhom;
    use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
    use crate::chung::phan_tich::huong_trang::PhanBoHuong;
    use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;

    /// Bộ sinh số giả ngẫu nhiên nhỏ, seed cố định.
    struct Lcg(u64);
    impl Lcg {
        fn tiep(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn den(&mut self, n: u64) -> u64 {
            self.tiep() % n
        }
    }

    fn ch() -> CauHinhPhanTich {
        CauHinhPhanTich::default()
    }

    fn k(vao: u32, trang: u32) -> KhoaTrang {
        KhoaTrang { vao, trang }
    }

    /// Trang đã phân tích: `dam` quyết định Trắng / Nghi trắng / Nội dung (ngưỡng 1 % / 3,2 %); `huong` = Some(chỉ số
    /// lớp, độ tin cậy) → phân bố hướng tầng 1.
    fn tc(dam: f32, mau: f32, huong: Option<(usize, f32)>) -> TrangCache {
        let huong = huong.map(|(i, p)| {
            let mut q = [(1.0 - p) / 3.0; 4];
            q[i] = p;
            PhanBoHuong { tang_1: q, tang_2: None }
        });
        TrangCache { ket_qua: Some(KetQuaTrang { chi_so: Some(ChiSoTrang { dam, mau }), huong, ..Default::default() }), ..Default::default() }
    }

    fn chua_quet() -> TrangCache {
        TrangCache::default()
    }

    fn duyet(muc: &[(u32, Option<NhanDuyet>, bool)]) -> DuyetFile {
        DuyetFile { luc: 7, trang: muc.iter().map(|&(t, nhan, xac_nhan_xoay)| (t, DuyetTrang { nhan, xac_nhan_xoay })).collect() }
    }

    fn dung(ket_qua: &[TrangCache], d: &DuyetFile) -> BangNhanXg {
        BangNhanXg::tu_du_lieu(&[DuLieuFile { vao: 0, da_quet: true, ket_qua, duyet: d, thao_tac: &[] }], &ch())
    }

    const HET: [bool; 8] = [true; 8];

    #[test]
    fn trang_chua_nhan_mac_dinh_noi_dung_ke_ca_chua_phan_tich() {
        let kq = [tc(0.5, 0.0, None), chua_quet()];
        let da_quet = dung(&kq, &DuyetFile::default());
        let chua = BangNhanXg::tu_du_lieu(&[DuLieuFile { vao: 0, da_quet: false, ket_qua: &[], duyet: &DuyetFile::default(), thao_tac: &[] }], &ch());
        for b in [&da_quet, &chua] {
            for t in 0..3 {
                assert_eq!(b.trang(k(0, t)).nhan(), NhanDuyet::NoiDung);
            }
            assert_eq!(b.dem_tick(&HET), Dem::default());
        }
    }

    #[test]
    fn gan_b_cho_trang_bat_ky_chua_phan_tich_vao_loc_trang_va_trang_b() {
        let mut b = BangNhanXg::moi();
        let doi = b.gan(LocXg::TatCa, &[k(2, 5), k(2, 1)], &[], NhanDuyet::Trang);
        assert_eq!(doi.len(), 2);
        assert_eq!(b.trang_b(2), vec![1, 5]);
        assert_eq!(b.thu_tu(LocXg::Trang, &HET), vec![k(2, 1), k(2, 5)]);
        assert_eq!(b.dem(LocXg::Trang, &HET), 2);
        // bật / tắt: B lần nữa về Nội dung
        b.gan(LocXg::TatCa, &[k(2, 1), k(2, 5)], &[], NhanDuyet::Trang);
        assert!(b.trang_b(2).is_empty());
        assert_eq!(b.dem(LocXg::Trang, &HET), 0);
    }

    #[test]
    fn nhan_tay_bo_co_nghi_trang_b_bo_co_nghi_xoay() {
        // dam 0.02 = Nghi trắng; hướng chỉ số 1 (90°) tin cậy 0.9 = Nghi xoay
        let kq = [tc(0.02, 0.0, Some((1, 0.9)))];
        let mut b = dung(&kq, &DuyetFile::default());
        let t = k(0, 0);
        assert!(b.trang(t).nghi_trang() && b.trang(t).nghi_xoay().is_some());
        b.gan(LocXg::NghiTrang, &[t], &[], NhanDuyet::Trang);
        assert!(!b.trang(t).nghi_trang() && b.trang(t).nghi_xoay().is_none());
        assert_eq!(b.dem_tick(&HET), Dem { trang: 1, nghi_trang: 0, nghi_xoay: 0 });
        // về C: hết B, vẫn không Nghi trắng (đã có nhãn tay), Nghi xoay hiện lại
        b.gan(LocXg::NghiTrang, &[t], &[], NhanDuyet::NoiDung);
        assert!(!b.trang(t).nghi_trang() && b.trang(t).nghi_xoay().is_some());
        assert_eq!(b.dem_tick(&HET), Dem { trang: 0, nghi_trang: 0, nghi_xoay: 1 });
    }

    #[test]
    fn enter_xoay_lan_dau_xoay_de_xuat_lan_hai_xac_nhan() {
        let kq = [tc(0.5, 0.0, Some((1, 0.9))), tc(0.5, 0.0, None)];
        let mut b = dung(&kq, &DuyetFile::default());
        let ds = [k(0, 0), k(0, 1)];
        assert_eq!(b.viec_enter_xoay(&ds), EnterXoay::XoayDeXuat);
        assert_eq!(b.xoay_de_xuat(LocXg::NghiXoay, &ds, &[]).len(), 1);
        assert_eq!(b.trang(k(0, 0)).sua.goc, Some(90));
        assert_eq!(b.viec_enter_xoay(&ds), EnterXoay::XacNhan);
        b.xac_nhan_xoay(LocXg::NghiXoay, &ds, &[]);
        assert!(b.trang(k(0, 0)).sua.xac_nhan_xoay);
        assert_eq!(b.viec_enter_xoay(&ds), EnterXoay::KhongCo);
        assert_eq!(b.dem(LocXg::NghiXoay, &HET), 0);
    }

    #[test]
    fn hoan_tac_rieng_tung_bo_loc_va_lam_lai() {
        let kq = [tc(0.02, 0.0, None), tc(0.02, 0.0, None)];
        let mut b = dung(&kq, &DuyetFile::default());
        b.duyet_nghi_trang(&[k(0, 0)], &[], NhanDuyet::Trang);
        b.gan(LocXg::Trang, &[k(0, 1)], &[k(0, 1)], NhanDuyet::Trang);
        let r = b.hoan_tac(LocXg::Trang).unwrap();
        assert_eq!((r.so_trang, r.bo_qua, r.chon.clone()), (1, 0, vec![k(0, 1)]));
        assert_eq!(r.doi[0].0, k(0, 1));
        // bước của NghiTrang còn nguyên
        assert_eq!(b.trang(k(0, 0)).nhan(), NhanDuyet::Trang);
        assert_eq!(b.trang(k(0, 1)).nhan(), NhanDuyet::NoiDung);
        assert!(b.hoan_tac(LocXg::Trang).is_none());
        let r = b.lam_lai(LocXg::Trang).unwrap();
        assert_eq!(r.so_trang, 1);
        assert_eq!(b.trang(k(0, 1)).nhan(), NhanDuyet::Trang);
        // trang bị sửa tiếp ở nhóm khác thì hoàn tác bỏ qua trang đó
        b.gan(LocXg::TatCa, &[k(0, 1)], &[], NhanDuyet::NoiDung);
        let r = b.hoan_tac(LocXg::Trang).unwrap();
        assert_eq!((r.so_trang, r.bo_qua), (0, 1));
        assert_eq!(b.trang(k(0, 1)).nhan(), NhanDuyet::NoiDung);
        assert_eq!(b.buoc_ke(LocXg::NghiTrang, false), Some("gán Trắng 1 trang"));
    }

    #[test]
    fn buoc_hoan_tac_toi_da_100() {
        let mut b = BangNhanXg::moi();
        for i in 0..120 {
            b.xoay(LocXg::TatCa, &[k(0, i)], &[], 90);
        }
        let mut n = 0;
        while b.hoan_tac(LocXg::TatCa).is_some() {
            n += 1;
        }
        assert_eq!(n, BUOC_TOI_DA);
    }

    /// Dựng lại số đếm từ đầu theo từng file.
    fn dem_lai(b: &BangNhanXg, so_file: u32) -> Vec<Dem> {
        (0..so_file)
            .map(|v| {
                let mut d = Dem::default();
                for (_, t) in b.trang.range(khoang(v)) {
                    d.cong(Dem::cua(t), 1);
                }
                d
            })
            .collect()
    }

    fn ngau_nhien_ket_qua(r: &mut Lcg, n: usize) -> Vec<TrangCache> {
        (0..n)
            .map(|_| match r.den(6) {
                0 => chua_quet(),
                _ => {
                    let dam = [0.0, 0.005, 0.02, 0.05, 0.3][r.den(5) as usize];
                    let mau = [0.0, 0.0, 0.001][r.den(3) as usize];
                    let huong = match r.den(3) {
                        0 => None,
                        1 => Some((0, 0.95)),
                        _ => Some((r.den(4) as usize, [0.4, 0.9][r.den(2) as usize])),
                    };
                    tc(dam, mau, huong)
                }
            })
            .collect()
    }

    fn ngau_nhien_duyet(r: &mut Lcg, n: usize) -> DuyetFile {
        let mut d = DuyetFile { luc: 3, trang: BTreeMap::new() };
        for t in 0..n as u32 {
            let nhan = [None, None, Some(NhanDuyet::Trang), Some(NhanDuyet::NoiDung)][r.den(4) as usize];
            let xac = r.den(4) == 0;
            if nhan.is_some() || xac {
                d.trang.insert(t, DuyetTrang { nhan, xac_nhan_xoay: xac });
            }
        }
        d
    }

    #[test]
    fn goi_y_khop_phan_nhom_tren_to_hop_ngau_nhien() {
        let mut r = Lcg(12345);
        for _ in 0..200 {
            let so_file = 1 + r.den(4) as usize;
            let mut ket_qua = Vec::new();
            let mut duyets = Vec::new();
            for f in 0..so_file {
                let quet = r.den(4) != 0;
                let n = r.den(14) as usize;
                // file chưa quét: kết quả rỗng nhưng vẫn có thể mang nhãn B ở bất kỳ trang nào
                ket_qua.push(if quet { ngau_nhien_ket_qua(&mut r, n) } else { Vec::new() });
                duyets.push(ngau_nhien_duyet(&mut r, if quet { n } else { n + 3 }));
                let _ = f;
            }
            let files: Vec<DuLieuFile> = (0..so_file)
                .map(|i| DuLieuFile { vao: i as u32, da_quet: !ket_qua[i].is_empty(), ket_qua: &ket_qua[i], duyet: &duyets[i], thao_tac: &[] })
                .collect();
            let b = BangNhanXg::tu_du_lieu(&files, &ch());
            let tick = vec![true; so_file];
            for i in 0..so_file {
                let vao = i as u32;
                let tuong_ung = |l| -> Vec<u32> { b.thu_tu(l, &tick).into_iter().filter(|x| x.vao == vao).map(|x| x.trang).collect() };
                // trang bỏ khi xuất = trang B trong DuyetFile (đọc trực tiếp), kể cả file chưa quét
                let bo_kho: Vec<u32> = duyets[i].trang.iter().filter(|(_, d)| d.nhan == Some(NhanDuyet::Trang)).map(|(&t, _)| t).collect();
                assert_eq!(b.trang_b(vao), bo_kho);
                assert_eq!(tuong_ung(LocXg::Trang), bo_kho);
                if ket_qua[i].is_empty() {
                    assert!(tuong_ung(LocXg::NghiTrang).is_empty() && tuong_ung(LocXg::NghiXoay).is_empty());
                    continue;
                }
                let nhom = phan_nhom(&ket_qua[i], &duyets[i], &ch());
                assert_eq!(tuong_ung(LocXg::NghiTrang), nhom.nghi_trang.iter().map(|n| n.trang).collect::<Vec<_>>());
                assert_eq!(tuong_ung(LocXg::NghiXoay), nhom.nghi_xoay.iter().map(|n| n.trang).collect::<Vec<_>>());
                assert_eq!(b.trang_b(vao), nhom.bo);
                for n in &nhom.nghi_trang {
                    assert_eq!(b.trang(k(vao, n.trang)).goi_y.nghi_trang, Some(n.goi_y_trang));
                }
                for n in &nhom.nghi_xoay {
                    assert_eq!(b.trang(k(vao, n.trang)).nghi_xoay(), Some(n.goc));
                }
            }
            assert_eq!(&b.dem_file[..so_file], &dem_lai(&b, so_file as u32)[..]);
        }
    }

    #[test]
    fn dem_cong_don_khop_dem_lai_tu_dau() {
        let mut r = Lcg(99);
        let kq = ngau_nhien_ket_qua(&mut r, 30);
        let kq2 = ngau_nhien_ket_qua(&mut r, 30);
        let d = DuyetFile::default();
        let mut b = BangNhanXg::tu_du_lieu(
            &[
                DuLieuFile { vao: 0, da_quet: true, ket_qua: &kq, duyet: &d, thao_tac: &[] },
                DuLieuFile { vao: 1, da_quet: true, ket_qua: &kq2, duyet: &d, thao_tac: &[] },
            ],
            &ch(),
        );
        let loc = [LocXg::TatCa, LocXg::Trang, LocXg::NghiTrang, LocXg::NghiXoay];
        for _ in 0..400 {
            let l = loc[r.den(4) as usize];
            let ds: Vec<KhoaTrang> = (0..1 + r.den(5)).map(|_| k(r.den(2) as u32, r.den(30) as u32)).collect();
            match r.den(9) {
                0 => drop(b.gan(l, &ds, &ds, NhanDuyet::Trang)),
                1 => drop(b.gan(l, &ds, &ds, NhanDuyet::NoiDung)),
                2 => drop(b.xoay(l, &ds, &ds, 90)),
                3 => drop(b.xoay_de_xuat(l, &ds, &ds)),
                4 => drop(b.xac_nhan_xoay(l, &ds, &ds)),
                5 => drop(b.duyet_nghi_trang(&ds, &ds, NhanDuyet::Trang)),
                6 => drop(b.ve_chieu_goc(l, &ds, &ds)),
                7 => drop(b.hoan_tac(l)),
                _ => drop(b.lam_lai(l)),
            }
            assert_eq!(&b.dem_file[..2], &dem_lai(&b, 2)[..]);
            // bảng thưa: không giữ trang mặc định
            assert!(b.trang.values().all(|t| !t.mac_dinh()));
        }
    }

    #[test]
    fn duyet_file_khu_hoi_ma_hoa_giai_ma() {
        let kq = [tc(0.02, 0.0, Some((1, 0.9))), tc(0.5, 0.0, Some((2, 0.9))), tc(0.5, 0.0, None)];
        let mut b = dung(&kq, &DuyetFile::default());
        b.gan(LocXg::TatCa, &[k(0, 0)], &[], NhanDuyet::Trang);
        b.gan(LocXg::TatCa, &[k(0, 2)], &[], NhanDuyet::NoiDung);
        b.xac_nhan_xoay(LocXg::NghiXoay, &[k(0, 1)], &[]);
        let df = b.duyet_file(0, 42);
        assert_eq!(df.luc, 42);
        let df2 = DuyetFile::giai_ma(&df.ma_hoa()).unwrap();
        assert_eq!(df2, df);
        let b2 = dung(&kq, &df2);
        for t in 0..3 {
            assert_eq!(b2.trang(k(0, t)), b.trang(k(0, t)));
        }
        assert_eq!(b2.dem_tick(&HET), b.dem_tick(&HET));
    }

    #[test]
    fn goc_xoay_rieng_doc_tu_thao_tac_mot_trang() {
        let xoay = |t, g| ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(t), gia_tri: g };
        let tt = [xoay(1, 90), ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 180 }, xoay(3, 0)];
        let b = BangNhanXg::tu_du_lieu(&[DuLieuFile { vao: 0, da_quet: false, ket_qua: &[], duyet: &DuyetFile::default(), thao_tac: &tt }], &ch());
        assert_eq!(b.trang(k(0, 1)).sua.goc, Some(90));
        assert_eq!(b.trang(k(0, 3)).sua.goc, Some(0));
        assert_eq!(b.trang(k(0, 2)).sua.goc, None);
        let mut b = b;
        b.xoay(LocXg::TatCa, &[k(0, 1)], &[], 270);
        assert_eq!(b.trang(k(0, 1)).sua.goc, Some(0));
    }

    #[test]
    fn co_sua_tay_chi_tinh_file_tick_da_quet() {
        let kq = [tc(0.5, 0.0, None)];
        let d_b = duyet(&[(0, Some(NhanDuyet::Trang), false)]);
        let rong = DuyetFile::default();
        let b = BangNhanXg::tu_du_lieu(
            &[
                DuLieuFile { vao: 0, da_quet: true, ket_qua: &kq, duyet: &rong, thao_tac: &[] },
                DuLieuFile { vao: 1, da_quet: false, ket_qua: &[], duyet: &d_b, thao_tac: &[] },
                DuLieuFile { vao: 2, da_quet: true, ket_qua: &kq, duyet: &d_b, thao_tac: &[] },
            ],
            &ch(),
        );
        assert!(!b.co_sua_tay(&[true, true, false]), "file chưa quét có B và file đã quét bỏ tick không tính");
        assert!(b.co_sua_tay(&[false, false, true]));
        assert!(!b.co_sua_tay(&[true, false, false]));
    }

    #[test]
    fn dem_theo_tick_khong_tinh_file_bo_tick_va_doi_tick_khong_quet_lai() {
        let d_b = duyet(&[(0, Some(NhanDuyet::Trang), false), (1, Some(NhanDuyet::Trang), false)]);
        let rong = DuyetFile::default();
        let b = BangNhanXg::tu_du_lieu(
            &[
                DuLieuFile { vao: 0, da_quet: false, ket_qua: &[], duyet: &d_b, thao_tac: &[] },
                DuLieuFile { vao: 1, da_quet: false, ket_qua: &[], duyet: &rong, thao_tac: &[] },
                DuLieuFile { vao: 2, da_quet: false, ket_qua: &[], duyet: &d_b, thao_tac: &[] },
            ],
            &ch(),
        );
        let v = b.phien_ban;
        assert_eq!(b.dem(LocXg::Trang, &[true, true, true]), 4);
        assert_eq!(b.dem(LocXg::Trang, &[true, true, false]), 2);
        assert_eq!(b.dem(LocXg::Trang, &[false, true, false]), 0);
        assert_eq!(b.thu_tu(LocXg::Trang, &[false, false, true]), vec![k(2, 0), k(2, 1)]);
        assert_eq!(b.phien_ban, v);
        assert_eq!(b.dem_file(0).trang, 2);
        assert_eq!(b.dem_file(9), Dem::default());
    }

    #[test]
    fn bo_lich_su_file_sau_ghi_de_hoan_tac_khong_dung_trang_cu() {
        let mut b = BangNhanXg::moi();
        b.gan(LocXg::TatCa, &[k(0, 3), k(1, 3)], &[k(0, 3), k(1, 3)], NhanDuyet::Trang);
        b.gan(LocXg::TatCa, &[k(0, 4)], &[], NhanDuyet::Trang);
        b.bo_lich_su_file(0);
        // chỉ còn phần của file 1
        let r = b.hoan_tac(LocXg::TatCa).unwrap();
        assert_eq!((r.so_trang, r.chon), (1, vec![k(1, 3)]));
        assert!(b.hoan_tac(LocXg::TatCa).is_none());
        assert_eq!(b.trang(k(0, 3)).nhan(), NhanDuyet::Trang);
        assert_eq!(b.trang(k(0, 4)).nhan(), NhanDuyet::Trang);
        assert_eq!(b.trang(k(1, 3)).nhan(), NhanDuyet::NoiDung);
        b.bo_lich_su();
        assert!(b.lam_lai(LocXg::TatCa).is_none());
    }

    #[test]
    fn sua_tu_ghi_phien_ban_cua_file_vua_sua_va_nap_file_giu_lich_su() {
        let mut b = BangNhanXg::moi();
        assert_eq!(b.sua_tu(3), 0);
        b.gan(LocXg::TatCa, &[k(3, 0)], &[], NhanDuyet::Trang);
        assert!(b.sua_tu(3) > 0 && b.sua_tu(2) == 0);
        let kq = [tc(0.02, 0.0, None)];
        b.nap_file(&DuLieuFile { vao: 3, da_quet: true, ket_qua: &kq, duyet: &duyet(&[(0, Some(NhanDuyet::Trang), false)]), thao_tac: &[] }, &ch());
        assert_eq!(b.trang(k(3, 0)).nhan(), NhanDuyet::Trang);
        assert!(!b.trang(k(3, 0)).nghi_trang());
        assert_eq!(b.dem_file(3), Dem { trang: 1, nghi_trang: 0, nghi_xoay: 0 });
        assert!(b.hoan_tac(LocXg::TatCa).is_some());
    }

    #[test]
    fn dat_lai_khong_ghi_buoc_nhung_tinh_la_da_sua() {
        let mut b = BangNhanXg::moi();
        b.dat_lai(k(2, 1), SuaXg { tay: Some(NhanDuyet::Trang), ..Default::default() });
        assert_eq!(b.trang_b(2), vec![1]);
        assert!(b.sua_tu(2) > 0);
        assert!(b.hoan_tac(LocXg::TatCa).is_none(), "không có bước hoàn tác");
        b.dat_lai(k(2, 1), SuaXg::default());
        assert!(b.trang_b(2).is_empty() && b.dem_file(2) == Dem::default());
    }

    #[test]
    fn dong_bo_goc_theo_thao_tac_rieng_them_doi_va_bo_goc() {
        let xoay = |t: u32, g: i16| ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(t), gia_tri: g };
        let mut b = BangNhanXg::moi();
        b.xoay(LocXg::TatCa, &[k(0, 1)], &[], 90);
        b.dong_bo_goc(0, &[xoay(2, 180), xoay(3, 270)]);
        assert_eq!(b.trang(k(0, 1)).sua.goc, None, "thao tác không còn → bỏ góc");
        assert_eq!((b.trang(k(0, 2)).sua.goc, b.trang(k(0, 3)).sua.goc), (Some(180), Some(270)));
        b.dong_bo_goc(0, &[xoay(2, 90)]);
        assert_eq!((b.trang(k(0, 2)).sua.goc, b.trang(k(0, 3)).sua.goc), (Some(90), None));
        b.dong_bo_goc(1, &[]);
        assert_eq!(b.trang(k(0, 2)).sua.goc, Some(90), "file khác không bị đụng");
    }
}
