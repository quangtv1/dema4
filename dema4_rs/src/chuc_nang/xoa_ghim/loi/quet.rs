//! Scan hướng: chạy động cơ phân tích của Tách (`chung::phan_tich`) cho các file Xóa ghim đang tick, bỏ quét mã,
//! rồi chia trang thành Nghi trắng / Nghi xoay để người dùng duyệt.
//!
//! Nguồn kết quả theo thứ tự: kho Tách (`PHAN_TICH`, chỉ đọc — không bao giờ ghi) → bản ghi `QUET` của kho Xóa ghim →
//! trang còn thiếu mới vẽ + chạy mô hình (`hang_doi::chay`, N−1 luồng như Tách). Kết quả mới ghi vào `QUET`
//! theo định dạng cache phân tích của Tách; đổi ngưỡng trắng / độ tin cậy xoay trong Cấu hình chỉ cần tính lại nhóm
//! từ kết quả thô (`phan_nhom`), không quét lại.
//!
//! Trang đánh số từ 0 ở mọi API của file này (cùng quy ước `ApTrang::MotTrang`); `ViecTrang` của động cơ đánh từ 1.
//! Không tự bỏ trang nào: trang dưới ngưỡng trắng cũng chỉ là Nghi trắng (gợi ý Trắng) tới khi người dùng gán nhãn.

use super::kho::{self, DuyetFile, DuyetTrang, NhanDuyet};
use super::thao_tac::{LoaiThaoTac, ThaoTac};
use super::vung::ApTrang;
use crate::chung::kho::{Id, Kho};
use crate::chung::pdf::cache_trang::TrangCache;
use crate::chung::phan_tich::chi_so_trang::{phan_loai, LoaiTrang};
use crate::chung::phan_tich::dung_luong::doc_thong_tin_file;
use crate::chung::phan_tich::hang_doi::{self, HangDoi, SuKienPhanTich};
use crate::chung::phan_tich::huong_trang::{ket_luan, PhanBoHuong};
use crate::chung::phan_tich::phan_tich_trang::{la_index, viec_con_thieu, CauHinhPhanTich, KetQuaTrang};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Khoảng cách tối thiểu giữa 2 lần ghi kết quả xuống kho khi đang quét.
const CHU_KY_GHI: Duration = Duration::from_secs(1);
/// Số thông báo lỗi giữ lại trong tiến độ.
const TOI_DA_LOI: usize = 20;

/// Cấu hình phân tích cho Scan hướng: từ Cấu hình Tách (ngưỡng trắng / nghi, độ tin cậy xoay, mã index giữ nguyên),
/// ép quét trắng + hướng và tắt quét mã.
pub fn cau_hinh_quet(ch: &CauHinhPhanTich) -> CauHinhPhanTich {
    CauHinhPhanTich { quet_trang: true, quet_ma: false, quet_xoay: true, ..ch.clone() }
}

// ---------------------------------------------------------------- nguồn kết quả

fn khoa(k: &Mutex<Kho>) -> std::sync::MutexGuard<'_, Kho> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

/// Chọn phân bố hướng đầy đủ hơn: có tầng 2 thì thắng, ngang nhau thì lấy của Tách.
fn gop_huong(tach: Option<PhanBoHuong>, quet: Option<PhanBoHuong>) -> Option<PhanBoHuong> {
    match (tach, quet) {
        (Some(t), Some(q)) => Some(if t.tang_2.is_none() && q.tang_2.is_some() { q } else { t }),
        (t, q) => t.or(q),
    }
}

/// Gộp 2 kết quả thô của cùng 1 trang (ưu tiên Tách ở từng trường, trường nào thiếu lấy bên kia).
fn gop_ket_qua(tach: &KetQuaTrang, quet: &KetQuaTrang) -> KetQuaTrang {
    let (ma, da_quet_ma) = if tach.da_quet_ma || !quet.da_quet_ma { (tach.ma.clone(), tach.da_quet_ma) } else { (quet.ma.clone(), true) };
    KetQuaTrang { da_quet_ma, ma, chi_so: tach.chi_so.or(quet.chi_so), huong: gop_huong(tach.huong, quet.huong) }
}

/// Gộp kết quả của Tách và của `QUET` theo trang. Trạng thái duyệt của Tách (đã xoá khỏi lưới, giữ nội dung…)
/// không thuộc Xóa ghim nên bỏ.
fn gop(tach: &[TrangCache], quet: &[TrangCache]) -> Vec<TrangCache> {
    (0..tach.len().max(quet.len()))
        .map(|i| {
            let (t, q) = (tach.get(i), quet.get(i));
            let ket_qua = match (t.and_then(|t| t.ket_qua.as_ref()), q.and_then(|q| q.ket_qua.as_ref())) {
                (Some(a), Some(b)) => Some(gop_ket_qua(a, b)),
                (a, b) => a.or(b).cloned(),
            };
            TrangCache { thong_tin: t.or(q).map(|t| t.thong_tin).unwrap_or_default(), ket_qua, trang_thai: 0 }
        })
        .collect()
}

/// Kết quả của Tách và của `QUET` theo từng id (kho Tách đọc xong, nhả khoá, rồi mới đọc kho Xóa ghim).
fn doc_hai_nguon(kho_tach: &Mutex<Kho>, kho_xg: &Mutex<Kho>, ids: &[Id]) -> (Vec<Vec<TrangCache>>, Vec<Vec<TrangCache>>) {
    let tach: Vec<_> = {
        let mut k = khoa(kho_tach);
        ids.iter().map(|&id| k.phan_tich(id).unwrap_or_default()).collect()
    };
    let mut k = khoa(kho_xg);
    let quet = ids.iter().map(|&id| kho::doc_quet(&mut k, id).unwrap_or_default()).collect();
    (tach, quet)
}

/// Kết quả đã có của từng file (kho Tách gộp `QUET`; chỉ đọc). File chưa có gì → danh sách rỗng.
pub fn ket_qua_da_co(kho_tach: &Mutex<Kho>, kho_xg: &Mutex<Kho>, ids: &[Id]) -> Vec<Vec<TrangCache>> {
    let (tach, quet) = doc_hai_nguon(kho_tach, kho_xg, ids);
    tach.iter().zip(&quet).map(|(t, q)| gop(t, q)).collect()
}

/// Trang cần chạy động cơ: còn thiếu theo `viec_con_thieu`, trừ trang index mà Tách đã đọc mã (không phải nội dung
/// nên không cần hướng — cấu hình quét đã tắt quét mã, nếu không loại sẽ bị vẽ lại chỉ để chạy hướng).
fn viec_can_chay(da_co: &[Vec<TrangCache>], ch: &CauHinhPhanTich) -> Vec<hang_doi::ViecTrang> {
    let la_trang_index = |kq: &KetQuaTrang| kq.da_quet_ma && kq.chi_so.is_some() && la_index(&kq.ma, &ch.ma_index);
    viec_con_thieu(da_co.iter().map(Vec::as_slice), ch)
        .into_iter()
        .filter(|v| !da_co[v.file][v.trang - 1].ket_qua.as_ref().is_some_and(la_trang_index))
        .collect()
}

// ---------------------------------------------------------------- phiên quét

/// 1 file đưa vào Scan hướng: đường dẫn + id nội dung (khoá của mọi bản ghi).
#[derive(Clone, Debug)]
pub struct FileQuet {
    pub pdf: PathBuf,
    pub id: Id,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiaiDoan {
    /// Đọc kết quả đã có, lập danh sách trang cần quét.
    ChuanBi,
    DangQuet,
    /// Hết việc (hoặc không còn việc nào).
    Xong,
    /// Người dùng dừng; phần đã quét đã được ghi.
    DaDung,
}

/// Ảnh chụp tiến độ để màn hình hiển thị.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TienDo {
    pub giai_doan: GiaiDoan,
    /// Tổng số trang của các file (biết sau `ChuanBi`).
    pub tong_trang: usize,
    /// Trang đã có kết quả đủ từ kho Tách / lần quét trước → không vẽ, không chạy mô hình.
    pub dung_lai: usize,
    /// Trang phải chạy động cơ lượt này.
    pub can_quet: usize,
    pub da_quet: usize,
    /// Số trang / file lỗi (trang lỗi quét lại ở lượt sau).
    pub so_loi: usize,
    pub thong_bao_loi: Vec<String>,
}

struct ChiaSe {
    tien_do: Mutex<TienDo>,
    dung: AtomicBool,
    hang: Mutex<Option<Arc<HangDoi>>>,
}

/// Phiên Scan hướng chạy nền. Màn hình hỏi `tien_do()` (hoặc nhận callback), đọc kết quả bằng `ket_qua_da_co`
/// (kết quả mới được ghi xuống kho mỗi ~1 giây và khi kết thúc), dừng bằng `dung()`.
pub struct PhienQuet {
    chia_se: Arc<ChiaSe>,
    luong: Option<std::thread::JoinHandle<()>>,
}

impl PhienQuet {
    /// Bắt đầu quét `file` (kết quả ghi vào `kho_xg`, `kho_tach` chỉ đọc). `ch` lấy từ Cấu hình (`cau_hinh_phan_tich`);
    /// `bao` gọi (từ luồng nền) mỗi khi tiến độ đổi — để giao diện vẽ lại.
    pub fn bat_dau(kho_tach: &'static Mutex<Kho>, kho_xg: &'static Mutex<Kho>, file: Vec<FileQuet>, ch: &CauHinhPhanTich, bao: Box<dyn Fn(&TienDo) + Send>) -> Self {
        let tien_do = TienDo { giai_doan: GiaiDoan::ChuanBi, tong_trang: 0, dung_lai: 0, can_quet: 0, da_quet: 0, so_loi: 0, thong_bao_loi: Vec::new() };
        let chia_se = Arc::new(ChiaSe { tien_do: Mutex::new(tien_do), dung: AtomicBool::new(false), hang: Mutex::new(None) });
        let ch = cau_hinh_quet(ch);
        let cs = chia_se.clone();
        let luong = std::thread::spawn(move || chay_phien(kho_tach, kho_xg, &file, &ch, &cs, &*bao));
        PhienQuet { chia_se, luong: Some(luong) }
    }

    pub fn tien_do(&self) -> TienDo {
        self.chia_se.tien_do.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Dừng (< 1 s); phần đã quét được giữ.
    pub fn dung(&self) {
        self.chia_se.dung.store(true, Ordering::Relaxed);
        if let Some(h) = self.chia_se.hang.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            h.dung();
        }
    }

    /// Luồng nền đã kết thúc.
    pub fn da_ket_thuc(&self) -> bool {
        self.luong.as_ref().is_none_or(|l| l.is_finished())
    }

    /// Chờ kết thúc, trả tiến độ cuối.
    #[cfg(test)]
    pub fn cho(mut self) -> TienDo {
        if let Some(l) = self.luong.take() {
            let _ = l.join();
        }
        self.tien_do()
    }
}

impl Drop for PhienQuet {
    /// Bỏ phiên giữa chừng thì dừng động cơ (luồng nền tự ghi phần đã quét rồi thoát).
    fn drop(&mut self) {
        if self.luong.as_ref().is_some_and(|l| !l.is_finished()) {
            self.dung();
        }
    }
}

fn cap_nhat(cs: &ChiaSe, bao: &dyn Fn(&TienDo), f: impl FnOnce(&mut TienDo)) {
    let anh = {
        let mut t = cs.tien_do.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut t);
        t.clone()
    };
    bao(&anh);
}

fn bao_loi(t: &mut TienDo, loi: String) {
    t.so_loi += 1;
    if t.thong_bao_loi.len() < TOI_DA_LOI {
        t.thong_bao_loi.push(loi);
    }
}

/// Ghi `QUET` của các file `ban` xuống kho; lỗi ghi đĩa báo vào tiến độ.
fn ghi_xuong_kho(kho_xg: &Mutex<Kho>, file: &[FileQuet], quet: &[Vec<TrangCache>], ban: &mut BTreeSet<usize>, cs: &ChiaSe, bao: &dyn Fn(&TienDo)) {
    if ban.is_empty() {
        return;
    }
    let loi = {
        let mut k = khoa(kho_xg);
        for &i in ban.iter() {
            kho::ghi_quet(&mut k, file[i].id, &quet[i]);
        }
        k.day().err()
    };
    ban.clear();
    if let Some(e) = loi {
        cap_nhat(cs, bao, |t| bao_loi(t, format!("không ghi được kết quả quét: {e}")));
    }
}

fn chay_phien(kho_tach: &Mutex<Kho>, kho_xg: &Mutex<Kho>, file: &[FileQuet], ch: &CauHinhPhanTich, cs: &ChiaSe, bao: &dyn Fn(&TienDo)) {
    let ids: Vec<Id> = file.iter().map(|f| f.id).collect();
    let (tach, mut quet) = doc_hai_nguon(kho_tach, kho_xg, &ids);
    let mut da_co: Vec<Vec<TrangCache>> = tach.iter().zip(&quet).map(|(t, q)| gop(t, q)).collect();
    let mut ban = BTreeSet::new();
    // File chưa có kết quả nào: lấy số trang + kích thước từ PDF để có chỗ ghi kết quả từng trang.
    for i in 0..file.len() {
        if cs.dung.load(Ordering::Relaxed) {
            break;
        }
        if !da_co[i].is_empty() {
            continue;
        }
        match doc_thong_tin_file(&file[i].pdf) {
            Ok(tt) => da_co[i] = tt.into_iter().map(|thong_tin| TrangCache { thong_tin, ..Default::default() }).collect(),
            Err(e) => cap_nhat(cs, bao, |t| bao_loi(t, format!("{}: {e}", file[i].pdf.display()))),
        }
    }
    // `QUET` luôn có đúng số trang của file (lệch số trang → bỏ phần cũ, file đã đổi nội dung thì id cũng đổi nên hiếm)
    for i in 0..file.len() {
        if quet[i].len() != da_co[i].len() {
            quet[i] = da_co[i].iter().map(|t| TrangCache { thong_tin: t.thong_tin, ..Default::default() }).collect();
        }
    }
    let viec = if cs.dung.load(Ordering::Relaxed) { Vec::new() } else { viec_can_chay(&da_co, ch) };
    let tong: usize = da_co.iter().map(Vec::len).sum();
    cap_nhat(cs, bao, |t| {
        t.tong_trang = tong;
        t.can_quet = viec.len();
        t.dung_lai = tong - viec.len();
        t.giai_doan = if viec.is_empty() { GiaiDoan::Xong } else { GiaiDoan::DangQuet };
    });
    if !viec.is_empty() {
        let hang = HangDoi::moi(viec);
        *cs.hang.lock().unwrap_or_else(|e| e.into_inner()) = Some(hang.clone());
        if cs.dung.load(Ordering::Relaxed) {
            hang.dung();
        }
        let (gui, nhan) = std::sync::mpsc::channel();
        let pdf: Vec<PathBuf> = file.iter().map(|f| f.pdf.clone()).collect();
        hang_doi::chay(hang, Arc::new(pdf), ch.clone(), hang_doi::so_luong_mac_dinh(), gui);
        let mut lan_ghi = Instant::now();
        // Mọi luồng xong thì `Xong` tới; bên gửi đóng cũng thoát
        while let Ok(su_kien) = nhan.recv() {
            match su_kien {
                SuKienPhanTich::Trang { viec, kq, .. } => {
                    quet[viec.file][viec.trang - 1].ket_qua = Some(kq);
                    ban.insert(viec.file);
                    cap_nhat(cs, bao, |t| t.da_quet += 1);
                }
                SuKienPhanTich::Loi { viec, loi } => cap_nhat(cs, bao, |t| bao_loi(t, format!("{} trang {}: {loi}", file[viec.file].pdf.display(), viec.trang))),
                SuKienPhanTich::Xong => break,
            }
            if lan_ghi.elapsed() >= CHU_KY_GHI {
                ghi_xuong_kho(kho_xg, file, &quet, &mut ban, cs, bao);
                lan_ghi = Instant::now();
            }
        }
    }
    let dung = cs.dung.load(Ordering::Relaxed);
    // Quét trọn lượt: mọi file có trang đều có bản ghi `QUET` (kể cả khi toàn bộ kết quả lấy từ Tách) — bản ghi này
    // cho biết file đã được Scan hướng ở Xóa ghim, nên trang Nghi của nó mới chặn Thực hiện.
    if !dung {
        ban.extend((0..file.len()).filter(|&i| !quet[i].is_empty()));
    }
    ghi_xuong_kho(kho_xg, file, &quet, &mut ban, cs, bao);
    cap_nhat(cs, bao, |t| t.giai_doan = if dung { GiaiDoan::DaDung } else { GiaiDoan::Xong });
}

// ---------------------------------------------------------------- nhóm Nghi

/// Trang nghi trắng: số đo nằm dưới ngưỡng Trắng (`goi_y_trang`, chọn sẵn nhãn Trắng) hoặc giữa 2 ngưỡng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NghiTrang {
    pub trang: u32,
    pub goi_y_trang: bool,
}

/// Trang nghi xoay: mô hình đủ tin cậy là trang cần xoay `goc` độ theo kim đồng hồ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NghiXoay {
    pub trang: u32,
    pub goc: u16,
    pub tin_cay: f32,
}

/// Kết quả chia nhóm của 1 file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct NhomTrang {
    /// Trang chưa gán nhãn mà số đo cho là trắng / nghi trắng.
    pub nghi_trang: Vec<NghiTrang>,
    /// Trang chưa xác nhận xoay mà mô hình đề xuất xoay.
    pub nghi_xoay: Vec<NghiXoay>,
    /// Trang đã gán nhãn Trắng — sẽ bị bỏ khi xuất.
    pub bo: Vec<u32>,
    /// Trang chưa có kết quả phân tích (chưa quét, hoặc quét lỗi).
    pub chua_quet: usize,
}

impl NhomTrang {
    /// Số trang còn phải duyệt (Nghi trắng hoặc Nghi xoay; trang nằm ở cả hai chỉ đếm 1 lần).
    pub fn con_lai(&self) -> usize {
        let mut ds: BTreeSet<u32> = self.nghi_trang.iter().map(|n| n.trang).collect();
        ds.extend(self.nghi_xoay.iter().map(|n| n.trang));
        ds.len()
    }
}

/// Chia trang của 1 file theo kết quả thô + ngưỡng / độ tin cậy trong `ch` + trạng thái duyệt. Thuần: đổi Cấu hình thì
/// gọi lại, không quét lại. Trang gán Trắng → `bo` và không còn nghi; trang gán Nội dung không vào Nghi trắng.
pub fn phan_nhom(ket_qua: &[TrangCache], duyet: &DuyetFile, ch: &CauHinhPhanTich) -> NhomTrang {
    let mut nhom = NhomTrang::default();
    for (i, t) in ket_qua.iter().enumerate() {
        let trang = i as u32;
        let d = duyet.trang.get(&trang).copied().unwrap_or_default();
        if d.nhan == Some(NhanDuyet::Trang) {
            nhom.bo.push(trang);
            continue;
        }
        let Some(kq) = &t.ket_qua else {
            nhom.chua_quet += 1;
            continue;
        };
        if d.nhan.is_none() {
            match kq.chi_so.map(|cs| phan_loai(cs, ch.nguong_trang, ch.nguong_nghi)) {
                Some(LoaiTrang::Trang) => nhom.nghi_trang.push(NghiTrang { trang, goi_y_trang: true }),
                Some(LoaiTrang::NghiTrang) => nhom.nghi_trang.push(NghiTrang { trang, goi_y_trang: false }),
                _ => {}
            }
        }
        if !d.xac_nhan_xoay {
            if let Some(h) = kq.huong.and_then(|pb| ket_luan(&pb, ch.tin_cay_xoay)).filter(|h| h.goc != 0) {
                nhom.nghi_xoay.push(NghiXoay { trang, goc: h.goc, tin_cay: h.tin_cay });
            }
        }
    }
    nhom
}

/// 1 trang nghi trong danh sách gộp nhiều file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrangNghi {
    pub file: usize,
    pub trang: u32,
    /// `Some(gợi ý Trắng)` nếu là Nghi trắng.
    pub nghi_trang: Option<bool>,
    /// `Some((góc, tin cậy))` nếu là Nghi xoay.
    pub nghi_xoay: Option<(u16, f32)>,
}

/// Mọi trang nghi của các file (theo thứ tự file, trang), mỗi trang 1 dòng dù nghi cả hai.
pub fn liet_ke_nghi(nhom: &[NhomTrang]) -> Vec<TrangNghi> {
    let mut ra = Vec::new();
    for (file, n) in nhom.iter().enumerate() {
        let mut theo_trang = std::collections::BTreeMap::new();
        for t in &n.nghi_trang {
            theo_trang.entry(t.trang).or_insert(TrangNghi { file, trang: t.trang, nghi_trang: None, nghi_xoay: None }).nghi_trang = Some(t.goi_y_trang);
        }
        for x in &n.nghi_xoay {
            theo_trang.entry(x.trang).or_insert(TrangNghi { file, trang: x.trang, nghi_trang: None, nghi_xoay: None }).nghi_xoay = Some((x.goc, x.tin_cay));
        }
        ra.extend(theo_trang.into_values());
    }
    ra
}

/// Số trang còn phải duyệt trên mọi file — khác 0 thì chặn Thực hiện.
pub fn con_lai_tat_ca(nhom: &[NhomTrang]) -> usize {
    nhom.iter().map(NhomTrang::con_lai).sum()
}

/// (Số trang còn Nghi trắng, số trang còn Nghi xoay) trên mọi file — trang nghi cả hai tính ở cả hai loại (chỉ dùng
/// để báo; có chặn Thực hiện hay không do `con_lai_tat_ca` quyết).
pub fn con_lai_tung_loai(nhom: &[NhomTrang]) -> (usize, usize) {
    nhom.iter().fold((0, 0), |(t, x), n| (t + n.nghi_trang.len(), x + n.nghi_xoay.len()))
}

// ---------------------------------------------------------------- thao tác duyệt

/// Gán (hoặc bỏ) nhãn Trắng / Nội dung của 1 trang.
pub fn gan_nhan(duyet: &mut DuyetFile, trang: u32, nhan: Option<NhanDuyet>) {
    sua_duyet(duyet, trang, |d| d.nhan = nhan);
}

/// Xác nhận hướng xoay hiện tại của trang (kể cả khi giữ nguyên không xoay) → rời Nghi xoay.
pub fn xac_nhan_xoay(duyet: &mut DuyetFile, trang: u32) {
    sua_duyet(duyet, trang, |d| d.xac_nhan_xoay = true);
}

/// Xoay thử trang: đặt thao tác xoay riêng của trang (Trang chọn) = `goc` ∈ {0, 90, 180, 270}, thay thao tác cũ của
/// chính trang đó. Chưa xác nhận nên trang vẫn nằm trong Nghi xoay. `false` khi góc không hợp lệ.
pub fn xoay_thu(thao_tac: &mut Vec<ThaoTac>, trang: u32, goc: u16) -> bool {
    let moi = ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(trang), gia_tri: goc as i16 };
    if !moi.hop_le() {
        return false;
    }
    bo_xoay_rieng(thao_tac, trang);
    thao_tac.push(moi);
    true
}

/// Đưa trang về như cũ: bỏ thao tác xoay riêng của trang và bỏ xác nhận → trang lại nằm trong Nghi xoay nếu mô hình
/// vẫn đề xuất xoay. Nhãn Trắng / Nội dung không đổi.
pub fn ve_nhu_cu(duyet: &mut DuyetFile, thao_tac: &mut Vec<ThaoTac>, trang: u32) {
    bo_xoay_rieng(thao_tac, trang);
    sua_duyet(duyet, trang, |d| d.xac_nhan_xoay = false);
}

fn bo_xoay_rieng(thao_tac: &mut Vec<ThaoTac>, trang: u32) {
    thao_tac.retain(|t| !(t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(trang)));
}

fn sua_duyet(duyet: &mut DuyetFile, trang: u32, f: impl FnOnce(&mut DuyetTrang)) {
    let mut d = duyet.trang.get(&trang).copied().unwrap_or_default();
    f(&mut d);
    if d == DuyetTrang::default() {
        duyet.trang.remove(&trang);
    } else {
        duyet.trang.insert(trang, d);
    }
}

/// 1 quyết định của người dùng khi duyệt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuyetDinh {
    GanNhan { trang: u32, nhan: Option<NhanDuyet> },
    /// Nhận đề xuất xoay (hoặc chọn góc khác): xoay thử rồi xác nhận. Màn hình đi 2 bước (xoay thử, đúng rồi) nên chỉ
    /// test dựng gộp 1 lệnh.
    #[cfg_attr(not(test), allow(dead_code))]
    ChapNhanXoay { trang: u32, goc: u16 },
    /// Giữ nguyên hướng hiện tại, chỉ xác nhận đã xem.
    GiuHuong { trang: u32 },
    VeNhuCu { trang: u32 },
}

/// Áp loạt quyết định (hàng loạt Trắng / Nội dung, nhận tất cả đề xuất xoay…) lên duyệt + thao tác của 1 file;
/// có thay đổi thì đặt mốc sửa `luc` (ms) để gộp giữa máy. Trả số quyết định đã áp (góc xoay không hợp lệ bị bỏ).
pub fn ap_quyet_dinh(duyet: &mut DuyetFile, thao_tac: &mut Vec<ThaoTac>, ds: &[QuyetDinh], luc: u64) -> usize {
    let mut da_ap = 0;
    for q in ds {
        match *q {
            QuyetDinh::GanNhan { trang, nhan } => gan_nhan(duyet, trang, nhan),
            QuyetDinh::ChapNhanXoay { trang, goc } => {
                if !xoay_thu(thao_tac, trang, goc) {
                    continue;
                }
                xac_nhan_xoay(duyet, trang);
            }
            QuyetDinh::GiuHuong { trang } => xac_nhan_xoay(duyet, trang),
            QuyetDinh::VeNhuCu { trang } => ve_nhu_cu(duyet, thao_tac, trang),
        }
        da_ap += 1;
    }
    if da_ap > 0 {
        duyet.luc = luc;
    }
    da_ap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::pdf::cache_trang::TrangCache;
    use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
    use crate::chung::phan_tich::dung_luong::ThongTinTrang;

    fn trang(dam: f32, huong: Option<[f32; 4]>) -> TrangCache {
        TrangCache {
            thong_tin: ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 },
            ket_qua: Some(KetQuaTrang { da_quet_ma: false, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: huong.map(|t| PhanBoHuong { tang_1: t, tang_2: None }) }),
            trang_thai: 0,
        }
    }

    fn ch() -> CauHinhPhanTich {
        CauHinhPhanTich { quet_ma: false, ..Default::default() }
    }

    /// Xác suất theo "góc cần xoay theo kim" (chỉ số k = góc / 90).
    const XOAY_270: [f32; 4] = [0.02, 0.01, 0.02, 0.95];
    const THANG: [f32; 4] = [0.97, 0.01, 0.01, 0.01];

    #[test]
    fn nhom_trang_duoi_nguong_khong_bi_bo() {
        // Ngưỡng mặc định: Trắng < 1 %, Nghi trắng < 3,2 %
        let kq = vec![trang(0.005, None), trang(0.02, None), trang(0.2, Some(THANG)), trang(0.2, Some(XOAY_270))];
        let n = phan_nhom(&kq, &DuyetFile::default(), &ch());
        assert_eq!(n.nghi_trang, vec![NghiTrang { trang: 0, goi_y_trang: true }, NghiTrang { trang: 1, goi_y_trang: false }]);
        assert!(n.bo.is_empty(), "không tự bỏ trang nào");
        assert_eq!(n.nghi_xoay.len(), 1);
        assert_eq!((n.nghi_xoay[0].trang, n.nghi_xoay[0].goc), (3, 270));
        assert_eq!(n.con_lai(), 3);
        // Gán Trắng → bỏ, hết nghi; gán Nội dung → không bỏ, hết nghi
        let mut d = DuyetFile::default();
        gan_nhan(&mut d, 0, Some(NhanDuyet::Trang));
        gan_nhan(&mut d, 1, Some(NhanDuyet::NoiDung));
        let n = phan_nhom(&kq, &d, &ch());
        assert_eq!((n.bo.clone(), n.nghi_trang.len(), n.con_lai()), (vec![0], 0, 1));
    }

    #[test]
    fn doi_cau_hinh_doi_nhom_khong_quet_lai() {
        let kq = vec![trang(0.02, None), trang(0.2, Some([0.3, 0.2, 0.1, 0.4]))];
        let d = DuyetFile::default();
        assert_eq!(phan_nhom(&kq, &d, &ch()).nghi_trang.len(), 1);
        // Hạ ngưỡng nghi xuống 1,5 % → trang 0 thành nội dung
        let thap = CauHinhPhanTich { nguong_nghi: 0.015, ..ch() };
        assert!(phan_nhom(&kq, &d, &thap).nghi_trang.is_empty());
        // Độ tin cậy: 0,4 không đạt 0,8 → không nghi xoay; hạ xuống 0,35 → nghi xoay 270 (tầng 1 đủ tin cậy)
        assert!(phan_nhom(&kq, &d, &ch()).nghi_xoay.is_empty());
        let de_tin = CauHinhPhanTich { tin_cay_xoay: 0.35, ..ch() };
        let n = phan_nhom(&kq, &d, &de_tin);
        assert_eq!((n.nghi_xoay.len(), n.nghi_xoay[0].goc), (1, 270));
    }

    #[test]
    fn trang_chua_quet_duoc_dem() {
        let kq = vec![TrangCache::default(), trang(0.2, None)];
        let n = phan_nhom(&kq, &DuyetFile::default(), &ch());
        assert_eq!((n.chua_quet, n.con_lai()), (1, 0));
    }

    #[test]
    fn duyet_xoay_xac_nhan_va_ve_nhu_cu() {
        let kq = vec![trang(0.2, Some(XOAY_270)), trang(0.2, Some(XOAY_270))];
        let (mut d, mut tt) = (DuyetFile::default(), Vec::new());
        assert_eq!(phan_nhom(&kq, &d, &ch()).nghi_xoay.len(), 2);
        // Xoay thử: thao tác có, trang vẫn nghi
        assert!(xoay_thu(&mut tt, 0, 270));
        assert!(!xoay_thu(&mut tt, 0, 45), "góc lạ bị từ chối");
        assert_eq!(phan_nhom(&kq, &d, &ch()).nghi_xoay.len(), 2);
        // Xác nhận: rời Nghi xoay, thao tác còn
        xac_nhan_xoay(&mut d, 0);
        let n = phan_nhom(&kq, &d, &ch());
        assert_eq!(n.nghi_xoay.iter().map(|x| x.trang).collect::<Vec<_>>(), vec![1]);
        assert_eq!(tt, vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(0), gia_tri: 270 }]);
        // Xoay thử lại thay thao tác cũ (không cộng dồn)
        assert!(xoay_thu(&mut tt, 0, 90));
        assert_eq!(tt.len(), 1);
        // Về như cũ: mất thao tác + xác nhận, lại nghi
        ve_nhu_cu(&mut d, &mut tt, 0);
        assert!(tt.is_empty() && d.rong());
        assert_eq!(phan_nhom(&kq, &d, &ch()).nghi_xoay.len(), 2);
        // Chỉ xác nhận (giữ hướng hiện tại): rời nghi, không có thao tác
        let n = ap_quyet_dinh(&mut d, &mut tt, &[QuyetDinh::GiuHuong { trang: 1 }, QuyetDinh::ChapNhanXoay { trang: 0, goc: 77 }], 5);
        assert_eq!((n, tt.len(), d.luc), (1, 0, 5));
        assert_eq!(phan_nhom(&kq, &d, &ch()).nghi_xoay.iter().map(|x| x.trang).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn liet_ke_va_dem_nhieu_file() {
        let a = vec![trang(0.005, None), trang(0.2, Some(XOAY_270))];
        let b = vec![trang(0.2, None), trang(0.02, Some(XOAY_270))];
        let nhom = vec![phan_nhom(&a, &DuyetFile::default(), &ch()), phan_nhom(&b, &DuyetFile::default(), &ch())];
        let ds = liet_ke_nghi(&nhom);
        assert_eq!(ds.iter().map(|t| (t.file, t.trang)).collect::<Vec<_>>(), vec![(0, 0), (0, 1), (1, 1)]);
        assert_eq!(ds[2].nghi_trang, Some(false));
        assert_eq!(ds[2].nghi_xoay.map(|x| x.0), Some(270));
        assert_eq!(con_lai_tat_ca(&nhom), 3, "trang 1 của file b nghi cả hai chỉ đếm 1 lần");
    }

    #[test]
    fn gop_tach_va_quet_uu_tien_tach_va_tang_2() {
        let t = vec![trang(0.2, Some(XOAY_270))];
        let mut q = vec![trang(0.3, Some(THANG))];
        let g = gop(&t, &q);
        assert_eq!(g[0].ket_qua.as_ref().unwrap().chi_so.unwrap().dam, 0.2, "chỉ số lấy của Tách");
        assert_eq!(g[0].ket_qua.as_ref().unwrap().huong, t[0].ket_qua.as_ref().unwrap().huong);
        q[0].ket_qua.as_mut().unwrap().huong = Some(PhanBoHuong { tang_1: THANG, tang_2: Some(THANG) });
        let t1 = vec![TrangCache { ket_qua: t[0].ket_qua.as_ref().map(|k| KetQuaTrang { huong: Some(PhanBoHuong { tang_1: [0.3, 0.3, 0.2, 0.2], tang_2: None }), ..k.clone() }), ..t[0].clone() }];
        assert!(gop(&t1, &q)[0].ket_qua.as_ref().unwrap().huong.unwrap().tang_2.is_some(), "tầng 2 đầy đủ hơn nên thắng");
        // Trạng thái duyệt của Tách không đi theo; số trang lấy bên dài hơn
        let mut t_da_xoa = t.clone();
        t_da_xoa[0].trang_thai = crate::chung::pdf::cache_trang::DA_XOA;
        assert_eq!(gop(&t_da_xoa, &[]).len(), 1);
        assert_eq!(gop(&t_da_xoa, &[])[0].trang_thai, 0);
        assert_eq!(gop(&[], &[TrangCache::default(), TrangCache::default()]).len(), 2);
    }

    // ---- phiên quét trên PDF thật + động cơ thật

    use super::super::nghieng::mau;
    use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich as Cfg;

    /// Kho trong file của test (`day` của kho chỉ-bộ-nhớ báo lỗi); cấp 'static vì phiên quét giữ kho ở luồng nền.
    fn kho_moi(thu_muc: &std::path::Path, ten: &str) -> &'static Mutex<Kho> {
        std::fs::create_dir_all(thu_muc).unwrap();
        Box::leak(Box::new(Mutex::new(Kho::mo(&thu_muc.join(ten)).unwrap())))
    }

    /// PDF 4 trang: chữ thẳng, chữ bị xoay (/Rotate 90 → cần xoay 270° theo kim), trang trống, trang chỉ có vài chữ nhỏ.
    fn pdf_mau(thu_muc: &std::path::Path, ten: &str) -> (PathBuf, Id) {
        std::fs::create_dir_all(thu_muc).unwrap();
        let p = thu_muc.join(ten);
        let it_chu = "BT /F1 8 Tf 72 720 Td (.) Tj ET".to_string();
        mau::ghi_pdf(&p, &[(mau::noi_dung_chu(0.0), 0), (mau::noi_dung_chu(0.0), 90), (String::new(), 0), (it_chu, 0)]);
        let id = Kho::bo_nho().id_cua(&p).unwrap();
        (p, id)
    }

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_quet_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn quet_xong(kt: &'static Mutex<Kho>, kx: &'static Mutex<Kho>, file: &[FileQuet], ch: &Cfg) -> TienDo {
        PhienQuet::bat_dau(kt, kx, file.to_vec(), ch, Box::new(|_| {})).cho()
    }

    #[test]
    fn quet_lan_dau_ghi_quet_lan_hai_dung_lai_het() {
        let d = thu_muc_tam("hai_lan");
        let (pdf, id) = pdf_mau(&d, "a.pdf");
        let (kt, kx) = (kho_moi(&d, "tach.bin"), kho_moi(&d, "xoa_ghim.bin"));
        let file = [FileQuet { pdf, id }];
        let ch = ch();
        let truoc = khoa(kt).dung_luong();

        let l1 = quet_xong(kt, kx, &file, &ch);
        assert_eq!((l1.giai_doan, l1.tong_trang, l1.dung_lai, l1.so_loi), (GiaiDoan::Xong, 4, 0, 0), "{l1:?}");
        assert_eq!((l1.can_quet, l1.da_quet), (4, 4));
        // Kho Tách không bị ghi; kết quả nằm ở QUET
        assert_eq!(khoa(kt).dung_luong(), truoc);
        assert!(khoa(kt).phan_tich(id).is_none());
        assert_eq!(kho::doc_quet(&mut khoa(kx), id).unwrap().len(), 4);

        let da_co = ket_qua_da_co(kt, kx, &[id]);
        let n = phan_nhom(&da_co[0], &DuyetFile::default(), &ch);
        // Trang 2 (trống) và 3 (1 dấu chấm) dưới ngưỡng trắng → Nghi trắng gợi ý Trắng, không bị bỏ
        assert_eq!(n.nghi_trang.iter().map(|t| (t.trang, t.goi_y_trang)).collect::<Vec<_>>(), vec![(2, true), (3, true)]);
        assert!(n.bo.is_empty());
        // Trang 1 /Rotate 90: hiện đang nằm ngang, cần xoay 270° theo kim để thẳng; trang 0 thẳng
        assert_eq!(n.nghi_xoay.iter().map(|x| (x.trang, x.goc)).collect::<Vec<_>>(), vec![(1, 270)], "{:?}", da_co[0].iter().map(|t| t.ket_qua.as_ref().map(|k| k.huong)).collect::<Vec<_>>());

        // Lượt 2: không vẽ, không chạy mô hình
        let l2 = quet_xong(kt, kx, &file, &ch);
        assert_eq!((l2.can_quet, l2.da_quet, l2.dung_lai, l2.giai_doan), (0, 0, 4, GiaiDoan::Xong));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Chạy động cơ như Phân tích của Tách (có quét mã) và lưu vào kho Tách.
    fn phan_tich_nhu_tach(kt: &Mutex<Kho>, f: &FileQuet) {
        let ch = Cfg { quet_ma: true, ..Default::default() };
        let (gui, nhan) = std::sync::mpsc::channel();
        let so_trang = doc_thong_tin_file(&f.pdf).unwrap();
        let hang = HangDoi::moi(hang_doi::viec_ca_thu_muc(&[so_trang.len()]));
        hang_doi::chay(hang, Arc::new(vec![f.pdf.clone()]), ch, 2, gui);
        let mut trang: Vec<TrangCache> = so_trang.into_iter().map(|thong_tin| TrangCache { thong_tin, ..Default::default() }).collect();
        while let Ok(sk) = nhan.recv() {
            match sk {
                SuKienPhanTich::Trang { viec, kq, .. } => trang[viec.trang - 1].ket_qua = Some(kq),
                SuKienPhanTich::Loi { loi, .. } => panic!("{loi}"),
                SuKienPhanTich::Xong => break,
            }
        }
        khoa(kt).ghi_phan_tich(f.id, &trang);
    }

    #[test]
    fn co_san_ket_qua_tach_thi_khong_ve_khong_chay_mo_hinh_va_khong_ghi_kho_tach() {
        let d = thu_muc_tam("tach");
        let (pdf, id) = pdf_mau(&d, "a.pdf");
        let (kt, kx) = (kho_moi(&d, "tach.bin"), kho_moi(&d, "xoa_ghim.bin"));
        let f = FileQuet { pdf, id };
        phan_tich_nhu_tach(kt, &f);
        let truoc = khoa(kt).dung_luong();

        let tien = quet_xong(kt, kx, std::slice::from_ref(&f), &ch());
        assert_eq!((tien.can_quet, tien.da_quet, tien.dung_lai, tien.tong_trang), (0, 0, 4, 4), "{tien:?}");
        assert_eq!(khoa(kt).dung_luong(), truoc, "kho Tách không bị ghi");
        let ban_ghi = kho::doc_quet(&mut khoa(kx), id).expect("file đã quét có bản ghi QUET");
        assert!(ban_ghi.len() == 4 && ban_ghi.iter().all(|t| t.ket_qua.is_none()), "chỉ đánh dấu đã quét, không chép kết quả của Tách");
        // Nhóm tính được ngay từ kết quả của Tách
        let da_co = ket_qua_da_co(kt, kx, &[id]);
        let n = phan_nhom(&da_co[0], &DuyetFile::default(), &ch());
        assert_eq!(n.nghi_xoay.iter().map(|x| (x.trang, x.goc)).collect::<Vec<_>>(), vec![(1, 270)]);
        assert_eq!(n.nghi_trang.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dung_giua_chung_giu_phan_da_quet_va_lan_sau_quet_tiep() {
        let d = thu_muc_tam("dung");
        let (pdf, id) = pdf_mau(&d, "a.pdf");
        let (kt, kx) = (kho_moi(&d, "tach.bin"), kho_moi(&d, "xoa_ghim.bin"));
        let file = [FileQuet { pdf, id }];
        let ch = ch();
        let phien = PhienQuet::bat_dau(kt, kx, file.to_vec(), &ch, Box::new(|_| {}));
        phien.dung();
        let l1 = phien.cho();
        assert!(matches!(l1.giai_doan, GiaiDoan::DaDung | GiaiDoan::Xong), "{l1:?}");
        assert!(l1.da_quet <= l1.can_quet);
        let da_luu = kho::doc_quet(&mut khoa(kx), id).map_or(0, |v| v.iter().filter(|t| t.ket_qua.is_some()).count());
        assert_eq!(da_luu, l1.da_quet, "phần đã quét được ghi");
        // Lượt sau chỉ quét phần còn thiếu
        let l2 = quet_xong(kt, kx, &file, &ch);
        assert_eq!((l2.can_quet, l2.giai_doan), (4 - l1.da_quet, GiaiDoan::Xong), "{l2:?}");
        let l3 = quet_xong(kt, kx, &file, &ch);
        assert_eq!((l3.can_quet, l3.dung_lai), (0, 4));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn file_khong_doc_duoc_bao_loi_khong_lam_hong_file_khac() {
        let d = thu_muc_tam("loi");
        let (pdf, id) = pdf_mau(&d, "tot.pdf");
        let hong = d.join("hong.pdf");
        std::fs::write(&hong, b"khong phai pdf").unwrap();
        let (kt, kx) = (kho_moi(&d, "tach.bin"), kho_moi(&d, "xoa_ghim.bin"));
        let file = [FileQuet { pdf: hong, id: (1, 1) }, FileQuet { pdf, id }];
        let tien = quet_xong(kt, kx, &file, &ch());
        assert_eq!((tien.so_loi, tien.da_quet, tien.giai_doan), (1, 4, GiaiDoan::Xong), "{tien:?}");
        assert!(kho::doc_quet(&mut khoa(kx), (1, 1)).is_none());
        assert_eq!(kho::doc_quet(&mut khoa(kx), id).unwrap().len(), 4);
        let _ = std::fs::remove_dir_all(&d);
    }
}
