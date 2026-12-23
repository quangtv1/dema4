//! Bảng trang của màn Tách: nhãn 2 lớp (tự động / sửa tay), cờ duyệt, góc xoay, bộ lọc, hoàn tác riêng từng nhóm.
//!
//! Nhãn dùng = `tay` nếu có, không thì nhãn tự động. Kết quả phân tích tới muộn, đổi ngưỡng, nạp cache chỉ ghi
//! nhãn tự động → không bao giờ đè sửa tay. Mọi sửa của người dùng đi qua [`BangTrang::sua`]: ghi bước hoàn tác
//! (chỉ trang bị đổi + giá trị trước/sau), đặt cờ chưa lưu, cập nhật số đếm cộng dồn — không quét lại cả bảng.

use crate::chung::pdf::cache_trang::{DANG_CHINH_XOAY, DA_XOA, GIU_NOI_DUNG};
use crate::chuc_nang::tach_van_ban::core::cat_nang_cao::CatNangCao;
use crate::chuc_nang::tach_van_ban::core::nhan::{tinh_dai_theo_thu_tu, BangNhan, BangXoay, DaiVanBan, Nhan, Xoay};
use crate::chuc_nang::tach_van_ban::core::thu_tu::{self, ViTriChen};
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::LanXoa;
use std::collections::BTreeMap;
use std::sync::Arc;
use crate::chuc_nang::tach_van_ban::core::phan_tich::{gan_nhan, NhanTuDong};
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich;

mod hien_thi;
mod lat;

pub use hien_thi::{HienThiTrang, LoaiAn, SoLoai};
pub use lat::KhoiVanBan;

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
    /// Trang đã mở đầu một dải sẵn: đứng đầu hồ sơ hoặc ngay sau tờ Index theo thứ tự hiện tại → cắt thêm ở đây không
    /// đổi kết quả tách. Bảng trang tự tính và giữ đúng khi đổi nhãn / đổi thứ tự; giá trị lúc dựng bị bỏ qua.
    pub dau_dai: bool,
    /// `None` = chưa có kết quả phân tích.
    pub tu_dong: Option<NhanTuDong>,
    pub sua: Sua,
}

impl TrangMeta {
    pub fn nhan(&self) -> Nhan {
        self.sua.tay.or(self.tu_dong.map(|t| t.nhan)).unwrap_or(Nhan::NoiDung)
    }

    /// Nhãn đưa vào lệnh tách: trang đã Xoá khỏi lưới không có trong file tách, như trang Trắng.
    pub fn nhan_khi_tach(&self) -> Nhan {
        if self.da_xoa() { Nhan::Trang } else { self.nhan() }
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
        (matches!(self.nhan(), Nhan::NoiDung | Nhan::Split | Nhan::Dau) && self.sua.co & CO_XAC_NHAN == 0).then_some(goc)
    }

    /// Cờ Nghi cắt còn hiệu lực: đầu trang có cụm từ khoá, người chưa gán nhãn, chưa duyệt là không cắt. Trang đã là
    /// đầu dải (đầu hồ sơ, ngay sau tờ Index) không tính: ở đó đã cắt sẵn.
    pub fn nghi_tach(&self) -> bool {
        !self.dau_dai && self.tu_dong.is_some_and(|t| t.nghi_tach) && self.sua.tay.is_none() && self.sua.co & CO_GIU_NOI_DUNG == 0
    }

    /// Phần sửa sau khi gán nhãn `dich`. Gán Nội dung cho trang Nghi cắt = duyệt là không cắt: ghi thêm cờ giữ nội dung
    /// (nằm trong cache) để mở lại thư mục không bị hỏi lại.
    fn gan_tay(&self, dich: Nhan) -> Sua {
        let co = if dich == Nhan::NoiDung && self.nghi_tach() { self.sua.co | CO_GIU_NOI_DUNG } else { self.sua.co };
        Sua { tay: Some(dich), co, ..self.sua }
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
    NghiTach,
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
            Nhom::VanBan => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sap {
    ThuTu,
    DungLuongTang,
    DungLuongGiam,
    /// Chia lưới thành khối theo văn bản (chỉ có tác dụng ở bộ lọc Tất cả; còn lại giữ thứ tự trang).
    LatVanBan,
}

impl Sap {
    /// Vị trí trên lưới còn theo thứ tự trang (kéo thả đổi thứ tự có nghĩa).
    pub fn theo_thu_tu(self) -> bool {
        matches!(self, Sap::ThuTu | Sap::LatVanBan)
    }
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
    pub nghi_tach: u32,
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
            nghi_tach: t.nghi_tach() as u32,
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
            (&mut self.nghi_tach, d.nghi_tach),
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
            Loc::NghiTach => self.nghi_tach,
            Loc::DiemCat => self.split,
        }
    }
}

/// Đổi thứ tự trang của 1 hồ sơ (số trang gốc theo vị trí, trước / sau).
#[derive(Debug, Clone)]
struct DoiThuTu {
    ho_so: usize,
    truoc: Vec<u32>,
    sau: Vec<u32>,
    /// Số trang bị dời (cho mô tả / đếm trang bỏ qua).
    so_trang: usize,
}

#[derive(Debug, Clone)]
struct Buoc {
    mo_ta: String,
    /// (trang, trước, sau)
    doi: Vec<(u32, Sua, Sua)>,
    /// Đổi thứ tự trang (kéo thả, đảo ngược) — hoàn tác được như đổi nhãn.
    thu_tu: Vec<DoiThuTu>,
    /// Đổi danh sách lần xoá ghim của hồ sơ: (hồ sơ, trước, sau) — ảnh chụp cả danh sách.
    xg: Vec<(usize, Vec<LanXoa>, Vec<LanXoa>)>,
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
    lich_su: [LichSu; 8],
    pub chua_luu: bool,
    /// Chỉ số trang đầu của từng hồ sơ (+ phần tử cuối = tổng số trang).
    dau: Vec<u32>,
    /// Thứ tự trang của từng hồ sơ: số trang gốc (1-based) theo vị trí hiện tại. Nhãn, góc xoay, cờ duyệt gắn với trang
    /// gốc (`TrangMeta::so`), nên đổi thứ tự chỉ đổi mảng này.
    hoan_vi: Vec<Vec<u32>>,
    /// Vị trí hiện tại (1-based) của từng trang trong bảng (nghịch đảo của `hoan_vi`).
    vi_tri: Vec<u32>,
    /// Lần xoá ghim của từng hồ sơ (chỉ số = `ho_so`), theo thứ tự tạo — lưu kho theo id nội dung PDF.
    xoa_ghim: Vec<Arc<Vec<LanXoa>>>,
    /// Mã đệm ảnh của từng trang (0 = trang không có lần xoá): tính lại cho cả hồ sơ mỗi khi danh sách của nó đổi.
    ma_xoa: Vec<u64>,
    /// Tăng mỗi khi có trang đổi (để giao diện biết khi nào tính lại số liệu tốn công).
    pub phien_ban: u64,
    /// Cắt nâng cao đang áp cho cả thư mục. Không lưu: bảng trang dựng lại khi mở thư mục nên chip luôn bắt đầu rỗng.
    cat: CatNangCao,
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
        let hoan_vi: Vec<Vec<u32>> = (0..ho_so.len()).map(|h| (1..=dau[h + 1] - dau[h]).collect()).collect();
        let vi_tri: Vec<u32> = trang.iter().map(|t| t.so).collect();
        let xoa_ghim: Vec<Arc<Vec<LanXoa>>> = (0..ho_so.len()).map(|_| Arc::new(Vec::new())).collect();
        let ma_xoa = vec![0; trang.len()];
        let mut b = BangTrang { dem_ho_so: vec![Dem::default(); ho_so.len()], xoa_ghim, ma_xoa, ho_so, trang, tong: Dem::default(), lich_su: Default::default(), chua_luu: false, dau, hoan_vi, vi_tri, phien_ban: 0, cat: CatNangCao::default() };
        for k in 0..b.trang.len() {
            b.trang[k].dau_dai = b.la_dau_dai(k as u32);
        }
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

    pub fn cat(&self) -> &CatNangCao {
        &self.cat
    }

    /// Đặt bộ chip Cắt nâng cao (chuỗi người gõ); đổi thật mới tăng `phien_ban` để danh sách văn bản, lưới, đếm tính lại.
    pub fn dat_cat(&mut self, chip: Vec<String>) {
        if self.cat.chip() != chip.as_slice() {
            self.cat = CatNangCao::moi(chip);
            self.phien_ban += 1;
        }
    }

    /// Các văn bản sẽ tách từ hồ sơ `h` theo thứ tự trang + nhãn + góc hiện tại, sau khi áp Cắt nâng cao.
    pub fn van_ban(&self, h: usize) -> DaiVanBan {
        self.cat.ap(self.van_ban_theo_nhan(h))
    }

    /// Như [`Self::van_ban`] nhưng chưa áp Cắt nâng cao (cắt theo nhãn S / I, bỏ trắng).
    pub fn van_ban_theo_nhan(&self, h: usize) -> DaiVanBan {
        let (mut nhan, mut xoay) = (BTreeMap::new(), BTreeMap::new());
        for t in &self.trang[self.dau[h] as usize..self.dau[h + 1] as usize] {
            let n = t.nhan_khi_tach();
            if n != Nhan::NoiDung {
                nhan.insert(t.so as usize, n);
            }
            if t.sua.goc != 0 {
                xoay.insert(t.so as usize, Xoay { goc: t.sua.goc, xac_nhan: false });
            }
        }
        let thu_tu: Vec<usize> = self.hoan_vi[h].iter().map(|&p| p as usize).collect();
        tinh_dai_theo_thu_tu(&thu_tu, &nhan, &xoay)
    }

    /// Đổi 1 trang và cập nhật số đếm. Trang thành / thôi là Index → trang đứng ngay sau đổi theo (đầu dải hay không).
    fn dat(&mut self, k: u32, f: impl FnOnce(&mut TrangMeta)) {
        let index_truoc = self.trang[k as usize].nhan() == Nhan::Index;
        self.dat_dem(k, f);
        if (self.trang[k as usize].nhan() == Nhan::Index) != index_truoc {
            if let Some(ke) = self.trang_ke(k) {
                self.dat_dau_dai(ke);
            }
        }
    }

    fn dat_dem(&mut self, k: u32, f: impl FnOnce(&mut TrangMeta)) {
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

    /// Trang đứng ngay sau trang `k` trong hồ sơ theo thứ tự hiện tại.
    fn trang_ke(&self, k: u32) -> Option<u32> {
        let h = self.trang[k as usize].ho_so as usize;
        self.hoan_vi[h].get(self.vi_tri[k as usize] as usize).map(|&so| self.dau[h] + so - 1)
    }

    /// Trang `k` đã mở đầu một dải sẵn chưa: đứng đầu hồ sơ, hoặc trang ngay trước là tờ Index.
    fn la_dau_dai(&self, k: u32) -> bool {
        let h = self.trang[k as usize].ho_so as usize;
        match self.vi_tri[k as usize] {
            0 | 1 => true,
            vt => self.trang[(self.dau[h] + self.hoan_vi[h][vt as usize - 2] - 1) as usize].nhan() == Nhan::Index,
        }
    }

    fn dat_dau_dai(&mut self, k: u32) {
        let moi = self.la_dau_dai(k);
        if self.trang[k as usize].dau_dai != moi {
            self.dat_dem(k, |t| t.dau_dai = moi);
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
            self.ghi_buoc(nhom, Buoc { mo_ta: format!("{mo_ta} {n} trang"), doi, thu_tu: Vec::new(), xg: Vec::new(), chon: chon.to_vec() });
        }
        n
    }

    /// Thêm 1 bước vào ngăn xếp hoàn tác của nhóm (xoá ngăn làm lại) và đặt cờ chưa lưu.
    fn ghi_buoc(&mut self, nhom: Nhom, buoc: Buoc) {
        let ls = &mut self.lich_su[nhom.chi_so()];
        ls.lam_lai.clear();
        ls.hoan_tac.push(buoc);
        if ls.hoan_tac.len() > BUOC_TOI_DA {
            ls.hoan_tac.remove(0);
        }
        self.chua_luu = true;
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
        let mut tong = buoc.doi.len() + buoc.xg.len();
        for (h, truoc, sau) in &buoc.xg {
            let (hien_tai, dich) = if lam_lai { (truoc, sau) } else { (sau, truoc) };
            if *self.xoa_ghim[*h] == *hien_tai {
                self.dat_xoa_ghim(*h, dich.clone());
            } else {
                bo_qua += 1;
            }
        }
        for d in &buoc.thu_tu {
            tong += d.so_trang;
            let (hien_tai, dich) = if lam_lai { (&d.truoc, &d.sau) } else { (&d.sau, &d.truoc) };
            if self.hoan_vi[d.ho_so] == *hien_tai {
                self.ap_thu_tu(d.ho_so, dich.clone());
            } else {
                bo_qua += d.so_trang;
            }
        }
        let kq = KetQuaDao { mo_ta: buoc.mo_ta.clone(), so_trang: tong - bo_qua, bo_qua, chon: buoc.chon.clone() };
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
        if nhan == Nhan::Dau {
            return self.dat_diem_dau(nhom, ds, chon);
        }
        let ap: Vec<u32> = if nhan == Nhan::Split { ds.iter().copied().filter(|&k| matches!(self.trang[k as usize].nhan(), Nhan::NoiDung | Nhan::Split)).collect() } else { ds.to_vec() };
        let tat = nhan != Nhan::NoiDung && !ap.is_empty() && ap.iter().all(|&k| self.trang[k as usize].nhan() == nhan);
        let (dich, mo_ta) = match (tat, nhan) {
            (_, Nhan::NoiDung) => (Nhan::NoiDung, "bỏ nhãn".to_string()),
            (true, n) => (Nhan::NoiDung, format!("bỏ {}", ten_nhan(n))),
            (false, n) => (n, format!("gán {}", ten_nhan(n))),
        };
        // Trang đã mang đúng nhãn đó giữ nguyên (trừ C trên trang Nghi trắng / Nghi cắt: bỏ cờ)
        self.sua(nhom, &mo_ta, &ap, chon, |t| if t.nhan() == dich && !t.nghi_trang() && !t.nghi_tach() { t.sua } else { t.gan_tay(dich) })
    }

    /// Vị trí (1-based, theo thứ tự hiện tại) của trang mang nhãn Điểm đầu trong hồ sơ `h`; `None` = chưa đặt, điểm đầu
    /// là trang đầu tiên.
    pub fn vi_tri_dau(&self, h: usize) -> Option<u32> {
        self.hoan_vi[h].iter().position(|&so| self.trang[(self.dau[h] + so - 1) as usize].nhan() == Nhan::Dau).map(|i| i as u32 + 1)
    }

    /// Dời Điểm đầu của hồ sơ sang trang cuối trong `ds` (mỗi hồ sơ chỉ 1: trang đang là Điểm đầu của hồ sơ đó về Nội
    /// dung, cùng 1 bước hoàn tác). Trang đã là Điểm đầu thì bỏ, điểm đầu về lại trang đầu tiên.
    fn dat_diem_dau(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        let Some(&k) = ds.last() else { return 0 };
        if self.trang[k as usize].nhan() == Nhan::Dau {
            return self.sua(nhom, "bỏ Điểm đầu", &[k], chon, |t| t.gan_tay(Nhan::NoiDung));
        }
        let h = self.trang[k as usize].ho_so as usize;
        let mut ap: Vec<u32> = (self.dau[h]..self.dau[h + 1]).filter(|&j| self.trang[j as usize].nhan() == Nhan::Dau).collect();
        ap.push(k);
        self.sua(nhom, "đặt Điểm đầu", &ap, chon, |t| t.gan_tay(if t.nhan() == Nhan::Dau { Nhan::NoiDung } else { Nhan::Dau }))
    }

    /// Đặt thẳng nhãn `nhan` cho các trang `ds` (không bật/tắt, không lọc theo nhãn cũ): hộp Xem lớn đổi được
    /// Index → Split trong 1 bước hoàn tác. Trang đã mang đúng nhãn đó giữ nguyên.
    pub fn dat_nhan(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32], nhan: Nhan) -> usize {
        if nhan == Nhan::Dau {
            return self.dat_diem_dau(nhom, ds, chon);
        }
        let mo_ta = if nhan == Nhan::NoiDung { "bỏ nhãn".to_string() } else { format!("gán {}", ten_nhan(nhan)) };
        self.sua(nhom, &mo_ta, ds, chon, |t| if t.nhan() == nhan && !t.nghi_trang() && !t.nghi_tach() { t.sua } else { t.gan_tay(nhan) })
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

    // ---- Đổi thứ tự trang (mỗi hàm = 1 bước hoàn tác) ----

    /// Vị trí hiện tại (1-based) của trang `k` trong hồ sơ của nó.
    pub fn vi_tri_trang(&self, k: u32) -> u32 {
        self.vi_tri[k as usize]
    }

    /// Trang `k` đã dời khỏi vị trí gốc?
    pub fn da_doi_vi_tri(&self, k: u32) -> bool {
        self.vi_tri[k as usize] != self.trang[k as usize].so
    }

    /// Có hồ sơ nào đã đổi thứ tự trang?
    pub fn co_doi_thu_tu(&self) -> bool {
        (0..self.ho_so.len()).any(|h| self.thu_tu_da_doi(h))
    }

    fn thu_tu_da_doi(&self, h: usize) -> bool {
        self.hoan_vi[h].iter().enumerate().any(|(i, &p)| p as usize != i + 1)
    }

    /// Thứ tự cần lưu của hồ sơ `h`: rỗng khi còn thứ tự gốc.
    pub fn thu_tu_luu(&self, h: usize) -> Vec<u32> {
        if self.thu_tu_da_doi(h) { self.hoan_vi[h].clone() } else { Vec::new() }
    }

    fn ap_thu_tu(&mut self, h: usize, moi: Vec<u32>) {
        for (i, &so) in moi.iter().enumerate() {
            self.vi_tri[(self.dau[h] + so - 1) as usize] = i as u32 + 1;
        }
        self.hoan_vi[h] = moi;
        self.phien_ban += 1;
        for k in self.dau[h]..self.dau[h + 1] {
            self.dat_dau_dai(k);
        }
    }

    /// Nạp thứ tự đã lưu của hồ sơ `h` lúc mở thư mục (không ghi hoàn tác, không đặt cờ chưa lưu). Không phải hoán vị
    /// đủ các trang của hồ sơ → bỏ, giữ thứ tự gốc. Trả có nhận không.
    pub fn nap_thu_tu(&mut self, h: usize, ds: &[u32]) -> bool {
        let hop_le = h < self.ho_so.len() && ds.len() == self.so_trang(h) && thu_tu::la_hoan_vi(&ds.iter().map(|&p| p as usize).collect::<Vec<_>>());
        if hop_le {
            self.ap_thu_tu(h, ds.to_vec());
        }
        hop_le
    }

    /// Áp thứ tự mới `moi` cho hồ sơ `h` thành 1 bước hoàn tác.
    fn doi_thu_tu(&mut self, nhom: Nhom, mo_ta: &str, doi: Vec<(usize, Vec<u32>, usize)>, chon: &[u32]) -> usize {
        let mut buoc = Vec::new();
        for (h, moi, so_trang) in doi {
            let truoc = self.hoan_vi[h].clone();
            self.ap_thu_tu(h, moi.clone());
            buoc.push(DoiThuTu { ho_so: h, truoc, sau: moi, so_trang });
        }
        let n: usize = buoc.iter().map(|d| d.so_trang).sum();
        if n > 0 {
            self.ghi_buoc(nhom, Buoc { mo_ta: format!("{mo_ta} {n} trang"), doi: Vec::new(), thu_tu: buoc, xg: Vec::new(), chon: chon.to_vec() });
        }
        n
    }

    /// Đổi chỗ trang `a` và `b` (cùng hồ sơ, có thể cách xa nhau). Trả số trang dời (0 = không làm gì).
    pub fn doi_cho(&mut self, nhom: Nhom, a: u32, b: u32, chon: &[u32]) -> usize {
        let (ta, tb) = (self.trang[a as usize], self.trang[b as usize]);
        if ta.ho_so != tb.ho_so {
            return 0;
        }
        let h = ta.ho_so as usize;
        match thu_tu::doi_cho(&self.hoan_vi[h], ta.so, tb.so) {
            Some(moi) => self.doi_thu_tu(nhom, "Đổi chỗ", vec![(h, moi, 2)], chon),
            None => 0,
        }
    }

    /// Chèn nhóm trang `ds` vào trước / sau trang `x`: chỉ nhận trang cùng hồ sơ với `x`; nhóm giữ thứ tự đang có,
    /// đoạn ở giữa dồn lên / xuống. Trả số trang dời.
    pub fn chen(&mut self, nhom: Nhom, ds: &[u32], x: u32, sau: bool, chon: &[u32]) -> usize {
        let h = self.trang[x as usize].ho_so;
        let nhom_so: Vec<u32> = ds.iter().map(|&k| self.trang[k as usize]).filter(|t| t.ho_so == h).map(|t| t.so).collect();
        let so_x = self.trang[x as usize].so;
        let vi_tri = if sau { ViTriChen::Sau(so_x) } else { ViTriChen::Truoc(so_x) };
        match thu_tu::chen(&self.hoan_vi[h as usize], &nhom_so, vi_tri) {
            Some(moi) => self.doi_thu_tu(nhom, "Di chuyển", vec![(h as usize, moi, nhom_so.len())], chon),
            None => 0,
        }
    }

    /// Đảo ngược thứ tự các trang `ds` trong chính các vị trí của chúng, riêng từng hồ sơ (trang chọn thuộc nhiều hồ
    /// sơ → đảo riêng mỗi hồ sơ, hồ sơ chỉ có 1 trang chọn thì bỏ qua). Trả số trang dời.
    pub fn dao_nguoc(&mut self, nhom: Nhom, ds: &[u32], chon: &[u32]) -> usize {
        let mut theo_ho_so: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for &k in ds {
            let t = self.trang[k as usize];
            theo_ho_so.entry(t.ho_so as usize).or_default().push(t.so);
        }
        let doi: Vec<(usize, Vec<u32>, usize)> = theo_ho_so.into_iter().filter_map(|(h, so)| Some((h, thu_tu::dao_nguoc(&self.hoan_vi[h], &so)?, so.len()))).collect();
        self.doi_thu_tu(nhom, "Đảo ngược", doi, chon)
    }

    // ---- Xoá ghim theo trang (dữ liệu; giao diện vẽ ở hộp Xem lớn) ----

    /// Lần xoá ghim của hồ sơ `h`, theo thứ tự tạo (thứ tự áp khi xuất).
    pub fn xoa_ghim(&self, h: usize) -> &[LanXoa] {
        &self.xoa_ghim[h]
    }

    /// Bản chia sẻ của danh sách lần xoá (đưa cho luồng dựng ảnh mà không sao chép).
    pub fn xoa_ghim_arc(&self, h: usize) -> Arc<Vec<LanXoa>> {
        self.xoa_ghim[h].clone()
    }

    /// Mã đệm ảnh của trang `k` (chỉ số bảng): 0 = không có lần xoá nào áp vào trang.
    pub fn ma_xoa(&self, k: u32) -> u64 {
        self.ma_xoa.get(k as usize).copied().unwrap_or(0)
    }

    /// Có hồ sơ nào đang có lần xoá ghim không.
    #[cfg(test)]
    pub fn co_xoa_ghim(&self) -> bool {
        self.xoa_ghim.iter().any(|d| !d.is_empty())
    }

    /// Đặt danh sách lần xoá của hồ sơ `h` và tính lại mã đệm các trang của hồ sơ.
    fn dat_xoa_ghim(&mut self, h: usize, ds: Vec<LanXoa>) {
        let ma = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::ma_cac_lan(&ds);
        for k in self.dau[h] as usize..self.dau[h + 1] as usize {
            self.ma_xoa[k] = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::ma_xoa_trang_tu(&ds, &ma, self.trang[k].so);
        }
        self.xoa_ghim[h] = Arc::new(ds);
        // Không đổi `phien_ban`: lần xoá không đổi nhãn / thứ tự / văn bản nên danh sách văn bản, thứ tự lưới và huy hiệu
        // chip không phải tính lại (hồ sơ nghìn trang: mỗi nét bút sẽ tốn hàng chục ms vô ích).
    }

    /// Nạp lần xoá đã lưu của hồ sơ `h` lúc mở thư mục (không ghi hoàn tác, không đặt cờ chưa lưu).
    pub fn nap_xoa_ghim(&mut self, h: usize, ds: Vec<LanXoa>) {
        if h < self.xoa_ghim.len() {
            self.dat_xoa_ghim(h, ds);
        }
    }

    /// Sửa danh sách lần xoá của các hồ sơ `ho_so` bằng `f(hồ sơ, danh sách)` (thêm / bỏ / đổi), thành **1 bước** hoàn
    /// tác của nhóm `nhom` (ảnh chụp danh sách trước / sau). Trả số hồ sơ thật sự đổi (0 → không ghi bước).
    pub fn sua_xoa_ghim_h(&mut self, nhom: Nhom, mo_ta: &str, ho_so: &[usize], chon: &[u32], f: impl Fn(usize, &mut Vec<LanXoa>)) -> usize {
        let mut xg = Vec::new();
        for &h in ho_so {
            let Some(truoc) = self.xoa_ghim.get(h).map(|d| d.to_vec()) else { continue };
            let mut sau = truoc.clone();
            f(h, &mut sau);
            if sau != truoc {
                self.dat_xoa_ghim(h, sau.clone());
                xg.push((h, truoc, sau));
            }
        }
        let n = xg.len();
        if n > 0 {
            self.ghi_buoc(nhom, Buoc { mo_ta: mo_ta.to_string(), doi: Vec::new(), thu_tu: Vec::new(), xg, chon: chon.to_vec() });
        }
        n
    }

    /// Như `sua_xoa_ghim_h` với cùng 1 hàm sửa cho mọi hồ sơ.
    #[cfg(test)]
    pub fn sua_xoa_ghim(&mut self, nhom: Nhom, mo_ta: &str, ho_so: &[usize], chon: &[u32], f: impl Fn(&mut Vec<LanXoa>)) -> usize {
        self.sua_xoa_ghim_h(nhom, mo_ta, ho_so, chon, |_, d| f(d))
    }

    /// Thêm các lần xoá `(hồ sơ, lần)` vào cuối danh sách của từng hồ sơ — **1 bước** hoàn tác.
    pub fn them_xoa_ghim_nhieu(&mut self, nhom: Nhom, lan: &[(usize, LanXoa)], chon: &[u32]) -> usize {
        let mut ho_so: Vec<usize> = lan.iter().map(|(h, _)| *h).collect();
        ho_so.sort_unstable();
        ho_so.dedup();
        self.sua_xoa_ghim_h(nhom, "xoá ghim", &ho_so, chon, |h, d| d.extend(lan.iter().filter(|(x, _)| *x == h).map(|(_, l)| l.clone())))
    }

    /// Thêm 1 lần xoá vào cuối danh sách của hồ sơ `h` (1 bước hoàn tác).
    #[cfg(test)]
    pub fn them_xoa_ghim(&mut self, nhom: Nhom, h: usize, lan: LanXoa, chon: &[u32]) -> usize {
        self.them_xoa_ghim_nhieu(nhom, &[(h, lan)], chon)
    }

    /// Bỏ lần xoá thứ `i` (từ 0) của hồ sơ `h` (1 bước hoàn tác); `i` ngoài danh sách → không làm gì.
    #[cfg(test)]
    pub fn bo_xoa_ghim(&mut self, nhom: Nhom, h: usize, i: usize, chon: &[u32]) -> usize {
        self.sua_xoa_ghim_h(nhom, "bỏ xoá ghim", &[h], chon, |_, d| {
            if i < d.len() {
                d.remove(i);
            }
        })
    }

    /// Chữ ký lần xoá của hồ sơ `h` (0 = không có) — lần lưu sau chỉ ghi kho hồ sơ có chữ ký đổi.
    pub fn chu_ky_xoa_ghim(&self, h: usize) -> u64 {
        crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::chu_ky_danh_sach(&self.xoa_ghim[h])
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
                Loc::NghiTach => t.nghi_tach(),
            }
    }

    /// Thứ tự hiện của lưới (bỏ trang đã xoá), không ẩn trang theo loại.
    pub fn thu_tu(&self, l: Loc, ho_so: Option<u32>, sap: Sap) -> Vec<u32> {
        self.thu_tu_hien(l, ho_so, sap, HienThiTrang::default()).0
    }

    /// Còn trang Nghi trắng / Nghi xoay / Nghi cắt (chưa xoá) → chưa cho Tách.
    pub fn con_nghi(&self) -> (u32, u32, u32) {
        (self.tong.nghi_trang, self.tong.nghi_xoay, self.tong.nghi_tach)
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

    /// Chữ ký nội dung từng hồ sơ (nhãn + góc xoay + cờ duyệt + thứ tự trang) cho mốc sửa (`tach_vb::moc_sua`). Mọi hồ sơ đều có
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
        self.ho_so.iter().zip(ban).enumerate().map(|(h, (k, (n, x, d)))| (k.clone(), crate::chung::kho::chu_ky_tach_thu_tu(&n, &x, &d, &self.thu_tu_luu(h)))).collect()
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
                trang.push(TrangMeta { ho_so: h as u32, so: so as u32, dung_luong: tc.thong_tin.dung_luong, rong: tc.thong_tin.rong, cao: tc.thong_tin.cao, dau_dai: false, tu_dong, sua });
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
        Nhan::Dau => "Điểm đầu",
    }
}

/// Trang kế tiếp thoả `con` sau `sau` theo thứ tự `thu_tu` (vòng lại đầu); dùng để tự sang trang Nghi kế.
pub fn ke_tiep(thu_tu: &[u32], sau: u32, con: impl Fn(u32) -> bool) -> Option<u32> {
    let i = thu_tu.iter().position(|&k| k == sau).map_or(0, |i| i + 1);
    thu_tu[i..].iter().chain(&thu_tu[..i]).copied().find(|&k| con(k))
}

#[cfg(test)]
mod tests;
