//! Nhãn trang và dải văn bản: đọc/ghi `index_and_blank.txt`, `xoay_trang.txt`, tính các văn bản sẽ tách.
//!
//! Nhãn: `index` (tờ phân cách — điểm cắt, trang bị bỏ), `blank` (trang trắng — bị bỏ),
//! `split` (cắt trước trang này, trang được giữ — khi lúc scan quên chèn tờ index), `start` (điểm đầu: bỏ mọi trang
//! đứng trước, văn bản đầu tiên bắt đầu từ trang này); không nhãn = nội dung.
//! `index_and_blank.txt` giữ đúng định dạng cũ `đường_dẫn;trang;index|blank` (+ `split`) để script Python dùng tiếp.
//! Nhãn / góc xoay luôn khoá theo số trang **gốc**; thứ tự trang người dùng đã đổi nằm riêng (`thu_tu.rs`).

use crate::chung::duong_dan::{chuan_duong_dan, nfc};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nhan {
    NoiDung,
    Index,
    Trang,
    Split,
    /// Điểm đầu: văn bản đầu tiên của hồ sơ bắt đầu từ trang này (trang được giữ), mọi trang đứng trước bị bỏ.
    /// Hồ sơ không có nhãn này thì điểm đầu là trang đầu tiên. Mỗi hồ sơ tối đa 1.
    Dau,
}

impl Nhan {
    fn tu_chu(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "index" => Some(Nhan::Index),
            "blank" => Some(Nhan::Trang),
            "split" => Some(Nhan::Split),
            "start" => Some(Nhan::Dau),
            _ => None,
        }
    }

    /// Chữ ghi trong file nhãn; trang nội dung → `None` (không ghi).
    pub fn chu(self) -> Option<&'static str> {
        match self {
            Nhan::Index => Some("index"),
            Nhan::Trang => Some("blank"),
            Nhan::Split => Some("split"),
            Nhan::Dau => Some("start"),
            Nhan::NoiDung => None,
        }
    }
}

/// Góc xoay thêm khi tách (theo chiều kim đồng hồ) + trang Nghi xoay đã được người dùng xác nhận.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Xoay {
    pub goc: u16,
    pub xac_nhan: bool,
}

/// Lỗi ở 1 dòng của file nhãn / file xoay (dòng đếm từ 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoiDong {
    pub dong: usize,
    pub ly_do: String,
}

/// Nhãn theo hồ sơ: đường dẫn (dùng `/`) → trang (1-based) → nhãn. Không lưu trang nội dung.
pub type BangNhan = BTreeMap<String, BTreeMap<usize, Nhan>>;
/// Góc xoay theo hồ sơ: đường dẫn → trang → xoay.
pub type BangXoay = BTreeMap<String, BTreeMap<usize, Xoay>>;

/// Đường dẫn thật của hồ sơ ghi trong file nhãn: tuyệt đối giữ nguyên; tương đối tính từ `goc`
/// (app: thư mục đầu vào; file kiểu cũ như mẫu 1: thư mục chứa file nhãn).
pub fn duong_dan_that(goc: &std::path::Path, p: &str) -> std::path::PathBuf {
    let p = chuan_duong_dan(p);
    let tuyet_doi = p.starts_with('/') || p.as_bytes().get(1) == Some(&b':');
    if tuyet_doi { std::path::PathBuf::from(p) } else { p.split('/').filter(|t| !t.is_empty()).fold(goc.to_path_buf(), |d, t| d.join(t)) }
}

/// Khoá hồ sơ ghi vào file nhãn / cache / kết quả bóc: tương đối từ `goc`, luôn `/` (cả trên Windows), NFC —
/// cùng 1 file ra cùng khoá trên Mac và Windows.
pub fn duong_dan_ghi(goc: &std::path::Path, p: &std::path::Path) -> String {
    let rel = p.strip_prefix(goc).unwrap_or(p);
    nfc(&rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
}

/// Đọc chung 2 loại file `đường_dẫn;trang;giá_trị[;…]`: bỏ dòng trống, kiểm số trang theo `so_trang_cua`
/// (`None` = không biết số trang của file đó, chỉ kiểm ≥ 1). Mỗi dòng hợp lệ gọi `nap(đường dẫn, trang, các cột còn lại)`.
fn doc_dong<F>(noi_dung: &str, so_trang_cua: &dyn Fn(&str) -> Option<usize>, mut nap: F) -> Vec<LoiDong>
where
    F: FnMut(String, usize, &[&str], usize) -> Result<(), String>,
{
    let mut loi = Vec::new();
    for (i, dong) in noi_dung.lines().enumerate() {
        let so_dong = i + 1;
        let dong = dong.trim_start_matches('\u{feff}');
        if dong.trim().is_empty() {
            continue;
        }
        let cot: Vec<&str> = dong.split(';').collect();
        if cot.len() < 3 {
            loi.push(LoiDong { dong: so_dong, ly_do: format!("thiếu cột (cần đường_dẫn;trang;giá_trị): {dong:?}") });
            continue;
        }
        let duong_dan = chuan_duong_dan(cot[0]);
        let Ok(trang) = cot[1].trim().parse::<usize>() else {
            loi.push(LoiDong { dong: so_dong, ly_do: format!("số trang không hợp lệ: {:?}", cot[1].trim()) });
            continue;
        };
        let toi_da = so_trang_cua(&duong_dan);
        if trang == 0 || toi_da.is_some_and(|n| trang > n) {
            let pham_vi = toi_da.map_or("≥ 1".to_string(), |n| format!("1–{n}"));
            loi.push(LoiDong { dong: so_dong, ly_do: format!("trang {trang} ngoài phạm vi {pham_vi} của {duong_dan}") });
            continue;
        }
        if let Err(ly_do) = nap(duong_dan, trang, &cot[2..], so_dong) {
            loi.push(LoiDong { dong: so_dong, ly_do });
        }
    }
    loi
}

/// Đọc `index_and_blank.txt`. Trùng trang → nhãn sau thắng, trả kèm cảnh báo. Có lỗi → trả mọi dòng lỗi.
pub fn doc_file_nhan(noi_dung: &str, so_trang_cua: &dyn Fn(&str) -> Option<usize>) -> Result<(BangNhan, Vec<String>), Vec<LoiDong>> {
    let mut bang = BangNhan::new();
    let mut canh_bao = Vec::new();
    let loi = doc_dong(noi_dung, so_trang_cua, |duong_dan, trang, cot, so_dong| {
        if cot.len() != 1 {
            return Err(format!("thừa cột: {cot:?}"));
        }
        let nhan = Nhan::tu_chu(cot[0]).ok_or_else(|| format!("nhãn không hợp lệ: {:?} (cần index, blank, split hoặc start)", cot[0].trim()))?;
        if let Some(cu) = bang.entry(duong_dan.clone()).or_default().insert(trang, nhan) {
            if cu != nhan {
                canh_bao.push(format!("dòng {so_dong}: {duong_dan} trang {trang} có 2 nhãn, dùng nhãn sau ({})", cot[0].trim()));
            }
        }
        Ok(())
    });
    if loi.is_empty() { Ok((bang, canh_bao)) } else { Err(loi) }
}

/// Ghi `index_and_blank.txt`: sắp theo đường dẫn rồi trang; bỏ trang nội dung.
pub fn ghi_file_nhan(bang: &BangNhan) -> String {
    let mut ra = String::new();
    for (duong_dan, trang) in bang {
        for (so, nhan) in trang {
            if let Some(chu) = nhan.chu() {
                ra.push_str(&format!("{duong_dan};{so};{chu}\n"));
            }
        }
    }
    ra
}

/// Đọc `xoay_trang.txt` (`đường_dẫn;trang;0|90|180|270[;xac_nhan]`); góc 0 chỉ hợp lệ khi có `xac_nhan`.
pub fn doc_file_xoay(noi_dung: &str, so_trang_cua: &dyn Fn(&str) -> Option<usize>) -> Result<BangXoay, Vec<LoiDong>> {
    let mut bang = BangXoay::new();
    let loi = doc_dong(noi_dung, so_trang_cua, |duong_dan, trang, cot, _| {
        let goc: u16 = cot[0].trim().parse().map_err(|_| format!("góc không hợp lệ: {:?}", cot[0].trim()))?;
        if ![0, 90, 180, 270].contains(&goc) {
            return Err(format!("góc {goc} không hợp lệ (cần 0, 90, 180 hoặc 270)"));
        }
        let xac_nhan = match cot.get(1).map(|s| s.trim()) {
            None => false,
            Some("xac_nhan") if cot.len() == 2 => true,
            Some(khac) => return Err(format!("cột thứ 4 không hợp lệ: {khac:?} (chỉ nhận xac_nhan)")),
        };
        if goc == 0 && !xac_nhan {
            return Err("góc 0 chỉ ghi kèm xac_nhan".to_string());
        }
        bang.entry(duong_dan).or_default().insert(trang, Xoay { goc, xac_nhan });
        Ok(())
    });
    if loi.is_empty() { Ok(bang) } else { Err(loi) }
}

/// Ghi `xoay_trang.txt`: sắp theo đường dẫn rồi trang; bỏ trang 0° chưa xác nhận.
#[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
pub fn ghi_file_xoay(bang: &BangXoay) -> String {
    let mut ra = String::new();
    for (duong_dan, trang) in bang {
        for (so, x) in trang {
            if x.goc != 0 || x.xac_nhan {
                ra.push_str(&format!("{duong_dan};{so};{}{}\n", x.goc, if x.xac_nhan { ";xac_nhan" } else { "" }));
            }
        }
    }
    ra
}

/// Một văn bản sẽ tách ra từ hồ sơ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VanBan {
    /// Số thứ tự part, liên tục chỉ trên các văn bản thực sự sinh ra (1..).
    pub so: usize,
    /// Dải vị trí [tu, den] của văn bản (gồm cả trang trắng bị bỏ ở giữa). Hồ sơ chưa đổi thứ tự: vị trí = số trang gốc.
    pub tu: usize,
    pub den: usize,
    /// Trang gốc nằm trong dải theo thứ tự (gồm cả trang trắng bị bỏ) — để ghi log khi đã đổi thứ tự.
    pub trang_dai: Vec<usize>,
    /// Trang trắng trong dải (số trang gốc), bị bỏ khi tách.
    pub bo: Vec<usize>,
    /// Trang giữ lại theo thứ tự + góc xoay thêm (0|90|180|270).
    pub trang_giu: Vec<(usize, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaiVanBan {
    pub van_ban: Vec<VanBan>,
    /// Hồ sơ không nhãn, không trang xoay, không đổi thứ tự: chép nguyên file thay vì ghi lại.
    pub nguyen_ven: bool,
    /// Dải chỉ còn trang trắng → không sinh part.
    pub canh_bao: Vec<String>,
}

/// Tính các văn bản của 1 hồ sơ `so_trang` trang theo thứ tự gốc (đường thật dùng `tinh_dai_theo_thu_tu`).
#[cfg(test)]
pub fn tinh_dai(so_trang: usize, nhan: &BTreeMap<usize, Nhan>, xoay: &BTreeMap<usize, Xoay>) -> DaiVanBan {
    tinh_dai_theo_thu_tu(&(1..=so_trang).collect::<Vec<_>>(), nhan, xoay)
}

/// Tính các văn bản của 1 hồ sơ theo `thu_tu` (số trang gốc theo vị trí, hoán vị của 1..=n; `nhan` / `xoay` khoá theo
/// số trang gốc, nên nhãn đi theo trang). Cùng ngữ nghĩa `create_ranges` của b3, thêm split và bỏ dải toàn trắng.
pub fn tinh_dai_theo_thu_tu(thu_tu: &[usize], nhan: &BTreeMap<usize, Nhan>, xoay: &BTreeMap<usize, Xoay>) -> DaiVanBan {
    let so_trang = thu_tu.len();
    let goc = |p: usize| xoay.get(&p).map_or(0, |x| x.goc);
    let co_xoay = xoay.values().any(|x| x.goc != 0);
    let co_nhan = nhan.values().any(|&n| n != Nhan::NoiDung);
    let thu_tu_goc = super::thu_tu::la_thu_tu_goc(thu_tu);
    if !co_nhan && !co_xoay && thu_tu_goc {
        let ca_ho_so = VanBan { so: 1, tu: 1, den: so_trang, trang_dai: (1..=so_trang).collect(), bo: Vec::new(), trang_giu: (1..=so_trang).map(|p| (p, 0)).collect() };
        return DaiVanBan { van_ban: if so_trang > 0 { vec![ca_ho_so] } else { Vec::new() }, nguyen_ven: so_trang > 0, canh_bao: Vec::new() };
    }
    let mut kq = DaiVanBan { van_ban: Vec::new(), nguyen_ven: false, canh_bao: Vec::new() };
    // `tu`, `den`: vị trí 1-based
    let dong = |tu: usize, den: usize, kq: &mut DaiVanBan| {
        if tu > den {
            return;
        }
        let trang_dai: Vec<usize> = thu_tu[tu - 1..den].to_vec();
        let bo: Vec<usize> = trang_dai.iter().copied().filter(|p| nhan.get(p) == Some(&Nhan::Trang)).collect();
        let trang_giu: Vec<(usize, u16)> = trang_dai.iter().copied().filter(|p| nhan.get(p) != Some(&Nhan::Trang)).map(|p| (p, goc(p))).collect();
        if trang_giu.is_empty() {
            kq.canh_bao.push(format!("dải {tu}–{den} chỉ có trang trắng, không tách"));
            return;
        }
        let so = kq.van_ban.len() + 1;
        kq.van_ban.push(VanBan { so, tu, den, trang_dai, bo, trang_giu });
    };
    let mut tu = 1;
    for vi_tri in 1..=so_trang {
        match nhan.get(&thu_tu[vi_tri - 1]) {
            Some(Nhan::Index) => {
                dong(tu, vi_tri - 1, &mut kq);
                tu = vi_tri + 1;
            }
            Some(Nhan::Split) => {
                dong(tu, vi_tri - 1, &mut kq);
                tu = vi_tri;
            }
            // Điểm đầu: bỏ hết phần đứng trước (kể cả văn bản đã đóng), bắt đầu lại từ trang này
            Some(Nhan::Dau) => {
                kq.van_ban.clear();
                kq.canh_bao.clear();
                tu = vi_tri;
            }
            _ => {}
        }
    }
    dong(tu, so_trang, &mut kq);
    // Nhãn không làm đổi gì (chỉ có điểm cắt / Điểm đầu ở trang 1): một văn bản giữ đủ mọi trang, thứ tự gốc, không
    // xoay → chép nguyên file như hồ sơ không nhãn (giữ từng byte, cả chữ ký số).
    kq.nguyen_ven = !co_xoay && thu_tu_goc && kq.canh_bao.is_empty() && matches!(kq.van_ban.as_slice(), [vb] if vb.trang_giu.len() == so_trang);
    kq
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhan_o_trang_1_khong_doi_gi_thi_van_chep_nguyen() {
        let khong = BTreeMap::new();
        for n in [Nhan::Split, Nhan::Dau] {
            let dai = tinh_dai(5, &[(1, n)].into(), &khong);
            assert!(dai.nguyen_ven, "{n:?} ở trang 1");
            assert_eq!(dai.van_ban.len(), 1);
            assert_eq!(dai.van_ban[0].trang_giu, (1..=5).map(|p| (p, 0)).collect::<Vec<_>>());
        }
        // Có thay đổi thật → không chép nguyên
        assert!(!tinh_dai(5, &[(3, Nhan::Split)].into(), &khong).nguyen_ven, "cắt giữa file");
        assert!(!tinh_dai(5, &[(2, Nhan::Dau)].into(), &khong).nguyen_ven, "bỏ trang 1");
        assert!(!tinh_dai(5, &[(1, Nhan::Split), (4, Nhan::Trang)].into(), &khong).nguyen_ven, "bỏ trang trắng");
        assert!(!tinh_dai(5, &[(1, Nhan::Index)].into(), &khong).nguyen_ven, "bỏ trang Index");
        let xoay: BTreeMap<usize, Xoay> = [(2, Xoay { goc: 90, xac_nhan: true })].into();
        assert!(!tinh_dai(5, &[(1, Nhan::Split)].into(), &xoay).nguyen_ven, "có trang xoay");
        assert!(!tinh_dai_theo_thu_tu(&[2, 1, 3], &[(2, Nhan::Split)].into(), &khong).nguyen_ven, "đã đổi thứ tự");
    }

    #[test]
    fn diem_dau_bo_phan_dung_truoc_va_mo_dau_van_ban() {
        let xoay = BTreeMap::new();
        // 8 trang: Index ở 2, Điểm đầu ở 4, Split ở 6 → bỏ trang 1–3, còn 4–5 và 6–8
        let nhan: BTreeMap<usize, Nhan> = [(2, Nhan::Index), (4, Nhan::Dau), (6, Nhan::Split)].into();
        let d = tinh_dai(8, &nhan, &xoay);
        assert_eq!(d.van_ban.iter().map(|v| (v.so, v.tu, v.den)).collect::<Vec<_>>(), vec![(1, 4, 5), (2, 6, 8)]);
        assert!(!d.nguyen_ven);
        // Điểm đầu ở trang 1 = mặc định: không bỏ gì
        let nhan: BTreeMap<usize, Nhan> = [(1, Nhan::Dau), (3, Nhan::Split)].into();
        let d = tinh_dai(4, &nhan, &xoay);
        assert_eq!(d.van_ban.iter().map(|v| (v.tu, v.den)).collect::<Vec<_>>(), vec![(1, 2), (3, 4)]);
        // Đọc / ghi file nhãn giữ được nhãn
        assert_eq!(Nhan::tu_chu("start"), Some(Nhan::Dau));
        assert_eq!(Nhan::Dau.chu(), Some("start"));
    }

    /// "Hải Dương" dạng NFD (Drive trên macOS) và NFC (Windows) phải ra cùng khoá.
    const NFD: &str = "Ha\u{0309}i Du\u{031b}o\u{031b}ng";
    const NFC: &str = "H\u{1ea3}i D\u{01b0}\u{01a1}ng";

    #[test]
    fn khoa_ho_so_giong_nhau_tren_mac_va_windows() {
        assert_ne!(NFD, NFC);
        let goc = std::path::Path::new("/goc");
        let k_mac = duong_dan_ghi(goc, &goc.join(NFD).join("a.pdf"));
        let k_win = duong_dan_ghi(goc, &goc.join(NFC).join("a.pdf"));
        assert_eq!(k_mac, k_win, "NFD và NFC cùng 1 khoá");
        assert_eq!(k_mac, format!("{NFC}/a.pdf"));
        assert_eq!(chuan_duong_dan(&format!("{NFD}\\a.pdf")), k_win, "khoá đọc vào (file nhãn Windows, `\\`) cũng chuẩn hoá");
    }

    fn nhan_tu(ds: &[(usize, Nhan)]) -> BTreeMap<usize, Nhan> {
        ds.iter().copied().collect()
    }
    fn dai(so_trang: usize, ds: &[(usize, Nhan)]) -> Vec<(usize, usize)> {
        tinh_dai(so_trang, &nhan_tu(ds), &BTreeMap::new()).van_ban.iter().map(|v| (v.tu, v.den)).collect()
    }
    use Nhan::*;

    #[test]
    fn doi_thu_tu_nhan_di_theo_trang_va_cat_theo_thu_tu_moi() {
        // Tờ Index (trang gốc 3) dời lên đầu: không còn trang nào trước nó → chỉ 1 văn bản, các trang sau nó
        let thu_tu = [3, 1, 2, 4, 5];
        let nhan = nhan_tu(&[(3, Index)]);
        let kq = tinh_dai_theo_thu_tu(&thu_tu, &nhan, &BTreeMap::new());
        assert!(!kq.nguyen_ven);
        assert_eq!(kq.van_ban.len(), 1);
        assert_eq!((kq.van_ban[0].tu, kq.van_ban[0].den), (2, 5));
        assert_eq!(kq.van_ban[0].trang_giu.iter().map(|t| t.0).collect::<Vec<_>>(), vec![1, 2, 4, 5]);
        // Tờ Index dời xuống giữa: 2 văn bản theo thứ tự mới, ghép đúng thứ tự trang gốc đã đổi
        let thu_tu = [4, 5, 3, 1, 2];
        let kq = tinh_dai_theo_thu_tu(&thu_tu, &nhan, &BTreeMap::new());
        assert_eq!(kq.van_ban.iter().map(|v| (v.tu, v.den)).collect::<Vec<_>>(), vec![(1, 2), (4, 5)]);
        assert_eq!(kq.van_ban[0].trang_giu, vec![(4, 0), (5, 0)]);
        assert_eq!(kq.van_ban[1].trang_giu, vec![(1, 0), (2, 0)]);
        assert_eq!(kq.van_ban[1].trang_dai, vec![1, 2]);
    }

    #[test]
    fn doi_thu_tu_khong_nhan_van_ghi_lai_file_va_xoay_theo_trang() {
        let xoay: BTreeMap<usize, Xoay> = [(2, Xoay { goc: 90, xac_nhan: false })].into_iter().collect();
        let kq = tinh_dai_theo_thu_tu(&[3, 2, 1], &BTreeMap::new(), &xoay);
        assert!(!kq.nguyen_ven);
        assert_eq!(kq.van_ban[0].trang_giu, vec![(3, 0), (2, 90), (1, 0)]);
        // Trang trắng bị bỏ theo vị trí mới, ghi đúng trang gốc
        let kq = tinh_dai_theo_thu_tu(&[2, 1, 3], &nhan_tu(&[(1, Trang)]), &BTreeMap::new());
        assert_eq!((kq.van_ban[0].bo.clone(), kq.van_ban[0].trang_giu.clone()), (vec![1], vec![(2, 0), (3, 0)]));
        // Thứ tự gốc cho kết quả y như hàm cũ
        let n = nhan_tu(&[(3, Index), (6, Split)]);
        assert_eq!(tinh_dai_theo_thu_tu(&[1, 2, 3, 4, 5, 6, 7], &n, &BTreeMap::new()), tinh_dai(7, &n, &BTreeMap::new()));
    }

    #[test]
    fn khong_nhan_la_1_van_ban_nguyen_ven() {
        let kq = tinh_dai(5, &BTreeMap::new(), &BTreeMap::new());
        assert!(kq.nguyen_ven);
        assert_eq!(kq.van_ban.len(), 1);
        assert_eq!(kq.van_ban[0].trang_giu.len(), 5);
    }

    #[test]
    fn chi_co_trang_trang_khong_nguyen_ven() {
        let kq = tinh_dai(5, &nhan_tu(&[(2, Trang)]), &BTreeMap::new());
        assert!(!kq.nguyen_ven);
        assert_eq!(kq.van_ban[0].bo, vec![2]);
        assert_eq!(kq.van_ban[0].trang_giu, vec![(1, 0), (3, 0), (4, 0), (5, 0)]);
    }

    #[test]
    fn khong_nhan_nhung_co_xoay_phai_ghi_lai_file() {
        let xoay: BTreeMap<usize, Xoay> = [(3, Xoay { goc: 90, xac_nhan: false })].into_iter().collect();
        let kq = tinh_dai(4, &BTreeMap::new(), &xoay);
        assert!(!kq.nguyen_ven);
        assert_eq!(kq.van_ban[0].trang_giu, vec![(1, 0), (2, 0), (3, 90), (4, 0)]);
        // 0° đã xác nhận không tính là xoay
        let xn: BTreeMap<usize, Xoay> = [(3, Xoay { goc: 0, xac_nhan: true })].into_iter().collect();
        assert!(tinh_dai(4, &BTreeMap::new(), &xn).nguyen_ven);
    }

    #[test]
    fn index_cat_va_bi_bo() {
        assert_eq!(dai(10, &[(3, Index), (8, Index)]), vec![(1, 2), (4, 7), (9, 10)]);
        assert_eq!(dai(10, &[(3, Index), (4, Index)]), vec![(1, 2), (5, 10)]);
        assert_eq!(dai(10, &[(1, Index)]), vec![(2, 10)]);
        assert_eq!(dai(10, &[(10, Index)]), vec![(1, 9)]);
    }

    #[test]
    fn split_cat_truoc_va_giu_trang() {
        assert_eq!(dai(10, &[(4, Split)]), vec![(1, 3), (4, 10)]);
        assert_eq!(dai(10, &[(3, Index), (4, Split)]), vec![(1, 2), (4, 10)]);
        assert_eq!(dai(10, &[(1, Split)]), vec![(1, 10)]);
        assert_eq!(dai(10, &[(4, Split), (5, Split)]), vec![(1, 3), (4, 4), (5, 10)]);
        assert_eq!(dai(10, &[(2, Split), (6, Index), (8, Split)]), vec![(1, 1), (2, 5), (7, 7), (8, 10)]);
    }

    #[test]
    fn dai_toan_trang_bi_bo_va_canh_bao() {
        let kq = tinh_dai(5, &nhan_tu(&[(1, Trang), (2, Split)]), &BTreeMap::new());
        assert_eq!(kq.van_ban.iter().map(|v| (v.tu, v.den)).collect::<Vec<_>>(), vec![(2, 5)]);
        assert_eq!(kq.canh_bao.len(), 1);
        assert_eq!(kq.van_ban[0].so, 1, "đánh số chỉ trên văn bản sinh ra");
        let kq = tinh_dai(6, &nhan_tu(&[(2, Index), (3, Trang), (4, Index)]), &BTreeMap::new());
        assert_eq!(kq.van_ban.iter().map(|v| (v.so, v.tu, v.den)).collect::<Vec<_>>(), vec![(1, 1, 1), (2, 5, 6)]);
    }

    /// Hàm chuẩn viết thẳng theo định nghĩa: trang giữ = nội dung + split; văn bản mới khi gặp split
    /// hoặc có index nằm giữa 2 trang giữ liền kề; mọi văn bản không rỗng.
    fn chuan(so_trang: usize, nhan: &BTreeMap<usize, Nhan>) -> Vec<Vec<usize>> {
        let mut ds: Vec<Vec<usize>> = Vec::new();
        let mut co_index_tu_lan_truoc = false;
        for p in 1..=so_trang {
            match nhan.get(&p) {
                Some(Index) => co_index_tu_lan_truoc = true,
                Some(Trang) => {}
                n => {
                    if ds.is_empty() || co_index_tu_lan_truoc || n == Some(&Split) {
                        ds.push(Vec::new());
                    }
                    ds.last_mut().unwrap().push(p);
                    co_index_tu_lan_truoc = false;
                }
            }
        }
        ds
    }

    #[test]
    fn thuoc_tinh_khop_ham_chuan_tren_to_hop_ngau_nhien() {
        let mut hat: u64 = 0x5eed_1234;
        let mut ngau_nhien = || {
            hat ^= hat << 13;
            hat ^= hat >> 7;
            hat ^= hat << 17;
            hat
        };
        for _ in 0..200_000 {
            let n = (ngau_nhien() % 12 + 1) as usize;
            let mut nhan = BTreeMap::new();
            for p in 1..=n {
                match ngau_nhien() % 5 {
                    0 => { nhan.insert(p, Index); }
                    1 => { nhan.insert(p, Trang); }
                    2 => { nhan.insert(p, Split); }
                    _ => {}
                }
            }
            let kq = tinh_dai(n, &nhan, &BTreeMap::new());
            let ta: Vec<Vec<usize>> = kq.van_ban.iter().map(|v| v.trang_giu.iter().map(|t| t.0).collect()).collect();
            assert_eq!(ta, chuan(n, &nhan), "n={n} nhãn={nhan:?}");
            assert!(kq.van_ban.iter().enumerate().all(|(i, v)| v.so == i + 1 && !v.trang_giu.is_empty()));
        }
    }

    #[test]
    fn duong_dan_tuong_doi_va_tuyet_doi() {
        let goc = std::path::Path::new("/du_lieu/mau2");
        assert_eq!(duong_dan_that(goc, "HOP 462/4766/4766.pdf"), goc.join("HOP 462").join("4766").join("4766.pdf"));
        assert_eq!(duong_dan_that(goc, "HOP 462\\4766\\4766.pdf"), goc.join("HOP 462").join("4766").join("4766.pdf"));
        assert_eq!(duong_dan_that(goc, "/khac/a.pdf"), std::path::PathBuf::from("/khac/a.pdf"));
        assert_eq!(duong_dan_that(goc, "C:\\x\\a.pdf"), std::path::PathBuf::from("C:/x/a.pdf"));
        assert_eq!(duong_dan_ghi(goc, &goc.join("HOP 462").join("4766.pdf")), "HOP 462/4766.pdf");
    }

    fn khong_biet(_: &str) -> Option<usize> {
        None
    }

    #[test]
    fn doc_ghi_file_nhan_khu_hoi() {
        let vao = "HOP 462/4766/4766.pdf;3;index\nHOP 462/4766/4766.pdf;7;blank\na\\b.pdf;2;SPLIT\n\n  HOP 462/4766/4766.pdf ; 9 ; Index \n";
        let (bang, cb) = doc_file_nhan(vao, &khong_biet).unwrap();
        assert!(cb.is_empty());
        assert_eq!(bang["a/b.pdf"][&2], Split);
        let ra = ghi_file_nhan(&bang);
        assert_eq!(ra, "HOP 462/4766/4766.pdf;3;index\nHOP 462/4766/4766.pdf;7;blank\nHOP 462/4766/4766.pdf;9;index\na/b.pdf;2;split\n");
        assert_eq!(ghi_file_nhan(&doc_file_nhan(&ra, &khong_biet).unwrap().0), ra);
    }

    #[test]
    fn doc_file_nhan_bao_loi_co_so_dong_va_trung_trang() {
        let loi = doc_file_nhan("a.pdf;1;index\na.pdf;x;index\na.pdf;2\na.pdf;3;khac\na.pdf;0;blank\n", &khong_biet).unwrap_err();
        assert_eq!(loi.iter().map(|l| l.dong).collect::<Vec<_>>(), vec![2, 3, 4, 5]);
        let loi = doc_file_nhan("a.pdf;12;index\n", &|_| Some(10)).unwrap_err();
        assert_eq!(loi[0].dong, 1);
        let (bang, cb) = doc_file_nhan("a.pdf;2;index\na.pdf;2;blank\n", &khong_biet).unwrap();
        assert_eq!(bang["a.pdf"][&2], Trang);
        assert_eq!(cb.len(), 1);
    }

    #[test]
    fn doc_ghi_file_xoay() {
        let vao = "a.pdf;3;90\na.pdf;5;0;xac_nhan\nb.pdf;1;270;xac_nhan\n";
        let bang = doc_file_xoay(vao, &khong_biet).unwrap();
        assert_eq!(bang["a.pdf"][&5], Xoay { goc: 0, xac_nhan: true });
        assert_eq!(ghi_file_xoay(&bang), vao);
        let loi = doc_file_xoay("a.pdf;1;45\na.pdf;2;0\na.pdf;3;90;khac\na.pdf;4;90\n", &khong_biet).unwrap_err();
        assert_eq!(loi.iter().map(|l| l.dong).collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    /// Mẫu 1: nhãn của b3 + số trang 491/405 ⇒ đúng 211 dải của `ketqua_tach.txt` (dải, tên part, trang trắng).
    #[test]
    #[ignore = "cần DEMA4_MAU_TACH (thư mục mẫu 1)"]
    fn khop_211_dai_cua_b3() {
        let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("đặt DEMA4_MAU_TACH");
        let so_trang = |p: &str| match p.rsplit('/').next() { Some("L1_05_13.pdf") => Some(491), Some("L1_06_14.pdf") => Some(405), _ => None };
        let (bang, _) = doc_file_nhan(&std::fs::read_to_string(mau.join("index_and_blank.txt")).unwrap(), &so_trang).unwrap();
        let mut ta = Vec::new();
        for (duong_dan, nhan) in &bang {
            let ten = duong_dan.rsplit('/').next().unwrap();
            let stem = ten.trim_end_matches(".pdf");
            for v in tinh_dai(so_trang(duong_dan).unwrap(), nhan, &BTreeMap::new()).van_ban {
                ta.push(format!("{ten}\t{}-{}\t{stem}_part{}.pdf\t{:?}", v.tu, v.den, v.so, v.bo));
            }
        }
        let b3: Vec<String> = std::fs::read_to_string(mau.join("ketqua_tach.txt")).unwrap().lines().skip(1)
            .map(|d| {
                let c: Vec<&str> = d.split('\t').collect();
                // b3 ghi danh sách trang trắng sau khi đã trừ 1 (đếm từ 0) → cộng lại 1 để so
                let trang: Vec<usize> = c[4].trim_matches(['[', ']']).split(',').filter(|x| !x.trim().is_empty()).map(|x| x.trim().parse::<usize>().unwrap() + 1).collect();
                format!("{}\t{}\t{}\t{:?}", c[1], c[2], c[3], trang)
            })
            .collect();
        assert_eq!(ta.len(), 211);
        assert_eq!(ta, b3);
    }
}
