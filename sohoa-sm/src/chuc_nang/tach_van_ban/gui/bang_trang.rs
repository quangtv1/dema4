//! Bảng trang của màn Tách: nhãn 2 lớp (tự động / sửa tay), cờ duyệt, góc xoay, bộ lọc, hoàn tác riêng từng nhóm.
//!
//! Nhãn dùng = `tay` nếu có, không thì nhãn tự động. Kết quả phân tích tới muộn, đổi ngưỡng, nạp cache chỉ ghi
//! nhãn tự động → không bao giờ đè sửa tay. Mọi sửa của người dùng đi qua [`BangTrang::sua`]: ghi bước hoàn tác
//! (chỉ trang bị đổi + giá trị trước/sau), đặt cờ chưa lưu, cập nhật số đếm cộng dồn — không quét lại cả bảng.

use crate::chung::pdf::cache_trang::{DANG_CHINH_XOAY, DA_XOA, GIU_NOI_DUNG};
use crate::chuc_nang::tach_van_ban::core::nhan::{tinh_dai, BangNhan, BangXoay, DaiVanBan, Nhan, Xoay};
use std::collections::BTreeMap;
use crate::chuc_nang::tach_van_ban::core::phan_tich::{gan_nhan, NhanTuDong};
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich;

/// Cờ của trang (3 bit đầu trùng `trang_thai` trong cache).
pub const CO_GIU_NOI_DUNG: u8 = GIU_NOI_DUNG;
pub const CO_DA_XOA: u8 = DA_XOA;
/// Nghi xoay đã chỉnh góc, chờ xác nhận.
pub const CO_DA_CHINH: u8 = DANG_CHINH_XOAY;
/// Nghi xoay đã xác nhận (kể cả 0°): không gắn cờ lại. Lưu ở `xoay_trang.txt` (`;xac_nhan`).
pub const CO_XAC_NHAN: u8 = 8;
const BIT_CACHE: u8 = GIU_NOI_DUNG | DA_XOA | DANG_CHINH_XOAY;

pub const BUOC_TOI_DA: usize = 100;

/// Phần người dùng sửa được của 1 trang (đơn vị lưu của bước hoàn tác).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sua {
    pub tay: Option<Nhan>,
    pub co: u8,
    /// Góc xoay thêm khi tách (0/90/180/270, theo kim đồng hồ).
    pub goc: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrangMeta {
    pub ho_so: u32,
    /// Số trang trong hồ sơ (1-based).
    pub so: u32,
    pub dung_luong: u32,
    /// Kích thước trang (pt, đã tính /Rotate gốc) — để tính Quy A4 và tỷ lệ ảnh.
    pub rong: f32,
    pub cao: f32,
    /// `None` = chưa có kết quả phân tích.
    pub tu_dong: Option<NhanTuDong>,
    pub sua: Sua,
}

impl TrangMeta {
    pub fn nhan(&self) -> Nhan {
        self.sua.tay.or(self.tu_dong.map(|t| t.nhan)).unwrap_or(Nhan::NoiDung)
    }

    pub fn da_xoa(&self) -> bool {
        self.sua.co & CO_DA_XOA != 0
    }

    /// Cờ Nghi trắng còn hiệu lực: máy nghi, người chưa gán nhãn, chưa duyệt giữ nội dung.
    pub fn nghi_trang(&self) -> bool {
        self.tu_dong.is_some_and(|t| t.nghi_trang) && self.sua.tay.is_none() && self.sua.co & CO_GIU_NOI_DUNG == 0
    }

    /// Góc đề xuất khi cờ Nghi xoay còn hiệu lực (gán I/B chỉ ẩn cờ; gỡ nhãn → hiện lại).
    pub fn nghi_xoay(&self) -> Option<u16> {
        let goc = self.tu_dong.and_then(|t| t.nghi_xoay)?;
        (matches!(self.nhan(), Nhan::NoiDung | Nhan::Split) && self.sua.co & CO_XAC_NHAN == 0).then_some(goc)
    }

    pub fn da_chinh(&self) -> bool {
        self.sua.co & CO_DA_CHINH != 0
    }

    /// Bit trạng thái ghi vào cache.
    pub fn trang_thai_cache(&self) -> u8 {
        self.sua.co & BIT_CACHE
    }
}

/// Bộ lọc lưới tab Hồ sơ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Loc {
    TatCa,
    Index,
    Trang,
    NghiTrang,
    NghiXoay,
    DiemCat,
}

/// Nhóm hoàn tác: mỗi bộ lọc + tab Văn bản có ngăn xếp riêng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Nhom {
    Loc(Loc),
    VanBan,
}

impl Nhom {
    fn chi_so(self) -> usize {
        match self {
            Nhom::Loc(l) => l as usize,
            Nhom::VanBan => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sap {
    ThuTu,
    DungLuongTang,
    DungLuongGiam,
}

/// Số đếm (trang chưa xoá) theo nhãn / cờ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dem {
    pub hien: u32,
    pub da_xoa: u32,
    pub index: u32,
    pub trang: u32,
    pub split: u32,
    pub nghi_trang: u32,
    pub nghi_xoay: u32,
}

impl Dem {
    fn cua(t: &TrangMeta) -> Self {
        if t.da_xoa() {
            return Dem { da_xoa: 1, ..Default::default() };
        }
        let n = t.nhan();
        Dem {
            hien: 1,
            da_xoa: 0,
            index: (n == Nhan::Index) as u32,
            trang: (n == Nhan::Trang) as u32,
            split: (n == Nhan::Split) as u32,
            nghi_trang: t.nghi_trang() as u32,
            nghi_xoay: t.nghi_xoay().is_some() as u32,
        }
    }

    fn cong(&mut self, d: Dem, dau: i64) {
        for (a, b) in [
            (&mut self.hien, d.hien),
            (&mut self.da_xoa, d.da_xoa),
            (&mut self.index, d.index),
            (&mut self.trang, d.trang),
            (&mut self.split, d.split),
            (&mut self.nghi_trang, d.nghi_trang),
            (&mut self.nghi_xoay, d.nghi_xoay),
        ] {
            *a = (*a as i64 + dau * b as i64) as u32;
        }
    }

    pub fn theo_loc(&self, l: Loc) -> u32 {
        match l {
            Loc::TatCa => self.hien,
            Loc::Index => self.index,
            Loc::Trang => self.trang,
            Loc::NghiTrang => self.nghi_trang,
            Loc::NghiXoay => self.nghi_xoay,
            Loc::DiemCat => self.split,
        }
    }
}

#[derive(Debug, Clone)]
struct Buoc {
    mo_ta: String,
    /// (trang, trước, sau)
    doi: Vec<(u32, Sua, Sua)>,
    /// Vùng chọn lúc làm (trả lại khi hoàn tác / làm lại).
    chon: Vec<u32>,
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
    pub chon: Vec<u32>,
}

/// Việc Enter làm trong bộ lọc Nghi xoay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterXoay {
    /// Chưa chỉnh → đặt góc đề xuất.
    XoayDeXuat,
    /// Mọi trang cờ đang chọn đã chỉnh → xác nhận.
    XacNhan,
    KhongCo,
}

pub struct BangTrang {
    /// Đường dẫn tương đối của hồ sơ (chỉ số = `ho_so`), đã sắp theo đường dẫn.
    pub ho_so: Vec<String>,
    pub trang: Vec<TrangMeta>,
    dem_ho_so: Vec<Dem>,
    pub tong: Dem,
    lich_su: [LichSu; 7],
    pub chua_luu: bool,
    /// Chỉ số trang đầu của từng hồ sơ (+ phần tử cuối = tổng số trang).
    dau: Vec<u32>,
    /// Tăng mỗi khi có trang đổi (để giao diện biết khi nào tính lại số liệu tốn công).
    pub phien_ban: u64,
}

impl BangTrang {
    /// `trang` theo thứ tự hồ sơ rồi số trang.
    pub fn moi(ho_so: Vec<String>, trang: Vec<TrangMeta>) -> Self {
        let mut dau = vec![0u32; ho_so.len() + 1];
        for t in &trang {
            dau[t.ho_so as usize + 1] += 1;
        }
        for i in 1..dau.len() {
            dau[i] += dau[i - 1];
        }
        let mut b = BangTrang { dem_ho_so: vec![Dem::default(); ho_so.len()], ho_so, trang, tong: Dem::default(), lich_su: Default::default(), chua_luu: false, dau, phien_ban: 0 };
        for t in &b.trang {
            let d = Dem::cua(t);
            b.dem_ho_so[t.ho_so as usize].cong(d, 1);
            b.tong.cong(d, 1);
        }
        b
    }

    pub fn dem_ho_so(&self, h: u32) -> Dem {
        self.dem_ho_so[h as usize]
    }

    /// Chỉ số trong bảng của trang `so` (1-based) thuộc hồ sơ `h`.
    pub fn chi_so(&self, h: usize, so: usize) -> u32 {
        self.dau[h] + so as u32 - 1
    }

    pub fn so_trang(&self, h: usize) -> usize {
        (self.dau[h + 1] - self.dau[h]) as usize
    }

    /// Các văn bản sẽ tách từ hồ sơ `h` theo nhãn + góc hiện tại.
    pub fn van_ban(&self, h: usize) -> DaiVanBan {
        let (mut nhan, mut xoay) = (BTreeMap::new(), BTreeMap::new());
        for t in &self.trang[self.dau[h] as usize..self.dau[h + 1] as usize] {
            let n = t.nhan();
            if n != Nhan::NoiDung {
                nhan.insert(t.so as usize, n);
            }
            if t.sua.goc != 0 {
                xoay.insert(t.so as usize, Xoay { goc: t.sua.goc, xac_nhan: false });
            }
        }
        tinh_dai(self.so_trang(h), &nhan, &xoay)
    }

    /// Đổi 1 trang và cập nhật số đếm.
    fn dat(&mut self, k: u32, f: impl FnOnce(&mut TrangMeta)) {
        self.phien_ban += 1;
        let t = &mut self.trang[k as usize];
        let truoc = Dem::cua(t);
        f(t);
        let sau = Dem::cua(t);
        if truoc != sau {
            let h = t.ho_so as usize;
            self.dem_ho_so[h].cong(truoc, -1);
            self.dem_ho_so[h].cong(sau, 1);
            self.tong.cong(truoc, -1);
            self.tong.cong(sau, 1);
        }
    }

    /// Nhãn tự động mới (kết quả phân tích, đổi ngưỡng / mã / độ tin cậy). Không ghi lịch sử, không đụng sửa tay.
    pub fn dat_tu_dong(&mut self, k: u32, td: NhanTuDong) {
        self.dat(k, |t| t.tu_dong = Some(td));
    }

    /// Điểm duy nhất người dùng sửa trang: áp `f` lên từng trang trong `ds`, ghi 1 bước vào nhóm `nhom`.
    /// Trả số trang thực sự đổi (0 → không ghi bước).
    pub fn sua(&mut self, nhom: Nhom, mo_ta: &str, ds: &[u32], chon: &[u32], f: impl Fn(&TrangMeta) -> Sua) -> usize {
        let mut doi = Vec::new();
        for &k in ds {
            let t = self.trang[k as usize];
            let moi = f(&t);
            if moi != t.sua {
                self.dat(k, |t| t.sua = moi);
                doi.push((k, t.sua, moi));
            }
        }
        let n = doi.len();
        if n > 0 {
            let ls = &mut self.lich_su[nhom.chi_so()];
            ls.lam_lai.clear();
            ls.hoan_tac.push(Buoc { mo_ta: format!("{mo_ta} {n} trang"), doi, chon: chon.to_vec() });
            if ls.hoan_tac.len() > BUOC_TOI_DA {
                ls.hoan_tac.remove(0);
            }
            self.chua_luu = true;
        }
        n
    }

    /// Mô tả bước sẽ hoàn tác / làm lại của nhóm (cho tooltip); None = hết bước.
    pub fn buoc_ke(&self, nhom: Nhom, lam_lai: bool) -> Option<&str> {
        let ls = &self.lich_su[nhom.chi_so()];
        if lam_lai { ls.lam_lai.last() } else { ls.hoan_tac.last() }.map(|b| b.mo_ta.as_str())
    }

    fn dao(&mut self, nhom: Nhom, lam_lai: bool) -> Option<KetQuaDao> {
        let i = nhom.chi_so();
        let buoc = if lam_lai { self.lich_su[i].lam_lai.pop()? } else { self.lich_su[i].hoan_tac.pop()? };
        let mut bo_qua = 0;
        for &(k, truoc, sau) in &buoc.doi {
            let (hien_tai, dich) = if lam_lai { (truoc, sau) } else { (sau, truoc) };
            if self.trang[k as usize].sua == hien_tai {
                self.dat(k, |t| t.sua = dich);
            } else {
                bo_qua += 1;
            }
        }
        let kq = KetQuaDao { mo_ta: buoc.mo_ta.clone(), so_trang: buoc.doi.len() - bo_qua, bo_qua, chon: buoc.chon.clone() };
        if lam_lai { &mut self.lich_su[i].hoan_tac } else { &mut self.lich_su[i].lam_lai }.push(buoc);
        self.chua_luu = true;
        Some(kq)
    }

    pub fn hoan_tac(&mut self, nhom: Nhom) -> Option<KetQuaDao> {
        self.dao(nhom, false)
    }

    pub fn lam_lai(&mut self, nhom: Nhom) -> Option<KetQuaDao> {
        self.dao(nhom, true)
    }

    // ---- Thao tác (mỗi hàm = 1 bước hoàn tác) ----

    /// Gán I / B / S kiểu bật/tắt: mọi trang áp dụng đã mang nhãn đó → về nội dung; còn lại → gán.
    /// S chỉ áp trang nội dung / Split. `Nhan::NoiDung` = phím C: bỏ mọi nhãn.
    pub fn gan(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32], nhan: Nhan) -> usize {
        let ap: Vec<u32> = if nhan == Nhan::Split { ds.iter().copied().filter(|&k| matches!(self.trang[k as usize].nhan(), Nhan::NoiDung | Nhan::Split)).collect() } else { ds.to_vec() };
        let tat = nhan != Nhan::NoiDung && !ap.is_empty() && ap.iter().all(|&k| self.trang[k as usize].nhan() == nhan);
        let (dich, mo_ta) = match (tat, nhan) {
            (_, Nhan::NoiDung) => (Nhan::NoiDung, "bỏ nhãn".to_string()),
            (true, n) => (Nhan::NoiDung, format!("bỏ {}", ten_nhan(n))),
            (false, n) => (n, format!("gán {}", ten_nhan(n))),
        };
        // Trang đã mang đúng nhãn đó giữ nguyên (trừ C trên trang Nghi trắng: bỏ cờ)
        self.sua(nhom, &mo_ta, &ap, chon, |t| if t.nhan() == dich && !t.nghi_trang() { t.sua } else { Sua { tay: Some(dich), ..t.sua } })
    }

    /// Xoá khỏi lưới: trang thành nội dung (bỏ nhãn, bỏ cờ Nghi trắng) + ẩn; vẫn có trong file tách.
    pub fn xoa(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        self.sua(nhom, "xoá", ds, chon, |t| Sua { tay: Some(Nhan::NoiDung), co: t.sua.co | CO_DA_XOA, ..t.sua })
    }

    /// Hiện lại trang đã xoá của hồ sơ `ho_so` (None = mọi hồ sơ), giữ nhãn hiện tại.
    pub fn khoi_phuc(&mut self, nhom: Nhom, ho_so: Option<u32>, chon: &[u32]) -> usize {
        let ds: Vec<u32> = (0..self.trang.len() as u32).filter(|&k| self.trang[k as usize].da_xoa() && ho_so.is_none_or(|h| self.trang[k as usize].ho_so == h)).collect();
        self.sua(nhom, "khôi phục", &ds, chon, |t| Sua { co: t.sua.co & !CO_DA_XOA, ..t.sua })
    }

    /// R / Shift+R: cộng dồn góc cho mọi trang chọn. Trang Nghi xoay: `chot` (tab Văn bản) = xác nhận luôn,
    /// không thì đánh dấu đã chỉnh.
    pub fn xoay(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32], them: u16, chot: bool) -> usize {
        self.sua(nhom, &format!("xoay {them}°"), ds, chon, |t| {
            let mut s = Sua { goc: (t.sua.goc + them) % 360, ..t.sua };
            if t.nghi_xoay().is_some() {
                s.co = if chot { (s.co | CO_XAC_NHAN) & !CO_DA_CHINH } else { s.co | CO_DA_CHINH };
            }
            s
        })
    }

    /// Đặt (không cộng dồn) góc đề xuất cho trang Nghi xoay; trang vẫn trong danh sách.
    pub fn xoay_de_xuat(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        self.sua(nhom, "xoay đề xuất", ds, chon, |t| match t.nghi_xoay() {
            Some(g) => Sua { goc: g, co: t.sua.co | CO_DA_CHINH, ..t.sua },
            None => t.sua,
        })
    }

    /// C trong bộ lọc Nghi xoay: về chiều gốc 0°, giữ cờ.
    pub fn ve_chieu_goc(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        self.sua(nhom, "về chiều gốc", ds, chon, |t| match t.nghi_xoay() {
            Some(_) => Sua { goc: 0, co: t.sua.co | CO_DA_CHINH, ..t.sua },
            None => t.sua,
        })
    }

    /// Chốt góc hiện tại (0° = đề xuất sai), bỏ cờ Nghi xoay.
    pub fn xac_nhan_xoay(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        self.sua(nhom, "xác nhận xoay", ds, chon, |t| match t.nghi_xoay() {
            Some(_) => Sua { co: (t.sua.co | CO_XAC_NHAN) & !CO_DA_CHINH, ..t.sua },
            None => t.sua,
        })
    }

    /// Enter trong bộ lọc Nghi xoay: lần đầu xoay đề xuất, khi mọi trang cờ đang chọn đã chỉnh thì xác nhận.
    pub fn viec_enter_xoay(&self, ds: &[u32]) -> EnterXoay {
        let co: Vec<&TrangMeta> = ds.iter().map(|&k| &self.trang[k as usize]).filter(|t| t.nghi_xoay().is_some()).collect();
        match (co.is_empty(), co.iter().all(|t| t.da_chinh())) {
            (true, _) => EnterXoay::KhongCo,
            (false, true) => EnterXoay::XacNhan,
            (false, false) => EnterXoay::XoayDeXuat,
        }
    }

    /// Duyệt Nghi trắng trong bộ lọc: Trắng / Index gán nhãn, NoiDung = giữ nội dung. Chỉ áp trang còn cờ.
    pub fn duyet_nghi_trang(&mut self, ds: &[u32], chon: &[u32], nhan: Nhan) -> usize {
        let mo_ta = match nhan {
            Nhan::NoiDung => "giữ nội dung".to_string(),
            n => format!("gán {}", ten_nhan(n)),
        };
        self.sua(Nhom::Loc(Loc::NghiTrang), &mo_ta, ds, chon, |t| match (t.nghi_trang(), nhan) {
            (false, _) => t.sua,
            (true, Nhan::NoiDung) => Sua { co: t.sua.co | CO_GIU_NOI_DUNG, ..t.sua },
            (true, n) => Sua { tay: Some(n), ..t.sua },
        })
    }

    // ---- Hiển thị ----

    pub fn thuoc_loc(&self, k: u32, l: Loc) -> bool {
        let t = &self.trang[k as usize];
        !t.da_xoa()
            && match l {
                Loc::TatCa => true,
                Loc::Index => t.nhan() == Nhan::Index,
                Loc::Trang => t.nhan() == Nhan::Trang,
                Loc::DiemCat => t.nhan() == Nhan::Split,
                Loc::NghiTrang => t.nghi_trang(),
                Loc::NghiXoay => t.nghi_xoay().is_some(),
            }
    }

    /// Thứ tự hiện của lưới (bỏ trang đã xoá).
    pub fn thu_tu(&self, l: Loc, ho_so: Option<u32>, sap: Sap) -> Vec<u32> {
        let mut ds: Vec<u32> = (0..self.trang.len() as u32).filter(|&k| ho_so.is_none_or(|h| self.trang[k as usize].ho_so == h) && self.thuoc_loc(k, l)).collect();
        match sap {
            Sap::ThuTu => {}
            Sap::DungLuongTang => ds.sort_by_key(|&k| self.trang[k as usize].dung_luong),
            Sap::DungLuongGiam => ds.sort_by_key(|&k| std::cmp::Reverse(self.trang[k as usize].dung_luong)),
        }
        ds
    }

    /// Còn trang Nghi trắng / Nghi xoay (chưa xoá) → chưa cho Tách.
    pub fn con_nghi(&self) -> (u32, u32) {
        (self.tong.nghi_trang, self.tong.nghi_xoay)
    }

    // ---- Lưu ----

    /// Nhãn dùng của mọi trang (ghi `index_and_blank.txt`).
    pub fn bang_nhan(&self) -> BangNhan {
        let mut b = BangNhan::new();
        for t in &self.trang {
            let n = t.nhan();
            if n != Nhan::NoiDung {
                b.entry(self.ho_so[t.ho_so as usize].clone()).or_default().insert(t.so as usize, n);
            }
        }
        b
    }

    /// Chữ ký nội dung từng hồ sơ (nhãn + góc xoay + cờ duyệt) cho mốc sửa (`tach_vb::moc_sua`). Mọi hồ sơ đều có
    /// mục; hồ sơ không còn gì → `CHU_KY_RONG` (bia mộ nếu trước đó từng có).
    /// `bo_co_duyet`: bỏ cờ duyệt khỏi chữ ký (sau Xoá cache — cờ duyệt chỉ nằm trong cache).
    pub fn chu_ky_ho_so(&self, bo_co_duyet: bool) -> BTreeMap<String, u64> {
        type Ban = (BTreeMap<usize, Nhan>, BTreeMap<usize, Xoay>, BTreeMap<usize, u8>);
        let mut ban: Vec<Ban> = vec![Default::default(); self.ho_so.len()];
        for t in &self.trang {
            let (n, x, d) = &mut ban[t.ho_so as usize];
            if t.nhan() != Nhan::NoiDung {
                n.insert(t.so as usize, t.nhan());
            }
            let xac_nhan = t.sua.co & CO_XAC_NHAN != 0;
            if t.sua.goc != 0 || xac_nhan {
                x.insert(t.so as usize, Xoay { goc: t.sua.goc, xac_nhan });
            }
            if !bo_co_duyet && t.trang_thai_cache() != 0 {
                d.insert(t.so as usize, t.trang_thai_cache());
            }
        }
        self.ho_so.iter().zip(ban).map(|(k, (n, x, d))| (k.clone(), crate::chung::kho::chu_ky_tach(&n, &x, &d))).collect()
    }

    /// Góc xoay + xác nhận (ghi `xoay_trang.txt`).
    pub fn bang_xoay(&self) -> BangXoay {
        let mut b = BangXoay::new();
        for t in &self.trang {
            let xac_nhan = t.sua.co & CO_XAC_NHAN != 0;
            if t.sua.goc != 0 || xac_nhan {
                b.entry(self.ho_so[t.ho_so as usize].clone()).or_default().insert(t.so as usize, Xoay { goc: t.sua.goc, xac_nhan });
            }
        }
        b
    }
}

impl BangTrang {
    /// Dựng bảng từ phiên phân tích. Mở lại thư mục: nhãn trong file khác nhãn tự động → là sửa tay
    /// (trang có kết quả mà file không ghi nhãn → người đã bỏ nhãn); góc + xác nhận từ file xoay;
    /// cờ duyệt (giữ nội dung, đã xoá, đang chỉnh) từ cache.
    /// `nhan_luu`: nhãn đã lưu **của từng hồ sơ có bản lưu** (hồ sơ có mục = nhãn của nó là nhãn người duyệt, kể cả
    /// trang không ghi = Nội dung); hồ sơ không có mục → nhãn tự động.
    pub fn tu_phien(phien: &PhienPhanTich, ch: &CauHinhPhanTich, nhan_luu: &BangNhan, xoay_luu: &BangXoay) -> Self {
        let mut trang = Vec::new();
        for (h, hs) in phien.ho_so.iter().enumerate() {
            let nf = nhan_luu.get(&hs.tuong_doi);
            let xf = xoay_luu.get(&hs.tuong_doi);
            for (i, tc) in hs.trang.iter().enumerate() {
                let so = i + 1;
                let tu_dong = tc.ket_qua.as_ref().map(|kq| gan_nhan(kq, ch));
                let tay = match (nf, tu_dong) {
                    (Some(m), Some(td)) => {
                        let da_luu = m.get(&so).copied().unwrap_or(Nhan::NoiDung);
                        (da_luu != td.nhan).then_some(da_luu)
                    }
                    (Some(m), None) => m.get(&so).copied(),
                    _ => None,
                };
                let x = xf.and_then(|m| m.get(&so));
                let co = (tc.trang_thai & BIT_CACHE) | if x.is_some_and(|x| x.xac_nhan) { CO_XAC_NHAN } else { 0 };
                let sua = Sua { tay, co, goc: x.map_or(0, |x| x.goc) };
                trang.push(TrangMeta { ho_so: h as u32, so: so as u32, dung_luong: tc.thong_tin.dung_luong, rong: tc.thong_tin.rong, cao: tc.thong_tin.cao, tu_dong, sua });
            }
        }
        Self::moi(phien.ho_so.iter().map(|h| h.tuong_doi.clone()).collect(), trang)
    }

    /// Đổi Cấu hình (ngưỡng, mã index, độ tin cậy): gán lại nhãn tự động từ kết quả đã lưu, không render lại.
    pub fn gan_lai_tu_dong(&mut self, phien: &PhienPhanTich, ch: &CauHinhPhanTich) {
        for k in 0..self.trang.len() as u32 {
            let t = self.trang[k as usize];
            if let Some(kq) = phien.ho_so[t.ho_so as usize].trang[t.so as usize - 1].ket_qua.as_ref() {
                self.dat_tu_dong(k, gan_nhan(kq, ch));
            }
        }
    }

    /// Bỏ cờ duyệt mọi trang (Xoá cache: cờ duyệt đi cùng kết quả phân tích).
    pub fn bo_co_duyet(&mut self) {
        for t in &mut self.trang {
            t.sua.co &= !BIT_CACHE;
        }
    }

    /// Chép cờ duyệt về phiên trước khi ghi cache.
    #[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
    pub fn chep_trang_thai(&self, phien: &mut PhienPhanTich) {
        for t in &self.trang {
            if let Some(tc) = phien.ho_so[t.ho_so as usize].trang.get_mut(t.so as usize - 1) {
                tc.trang_thai = t.trang_thai_cache();
            }
        }
    }
}

pub fn ten_nhan(n: Nhan) -> &'static str {
    match n {
        Nhan::NoiDung => "Nội dung",
        Nhan::Index => "Index",
        Nhan::Trang => "Trắng",
        Nhan::Split => "Split",
    }
}

/// Trang kế tiếp thoả `con` sau `sau` theo thứ tự `thu_tu` (vòng lại đầu); dùng để tự sang trang Nghi kế.
pub fn ke_tiep(thu_tu: &[u32], sau: u32, con: impl Fn(u32) -> bool) -> Option<u32> {
    let i = thu_tu.iter().position(|&k| k == sau).map_or(0, |i| i + 1);
    thu_tu[i..].iter().chain(&thu_tu[..i]).copied().find(|&k| con(k))
}

#[cfg(test)]
mod tests;
