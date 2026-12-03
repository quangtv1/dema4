//! Thứ tự trang của hồ sơ sau khi người dùng kéo thả / đảo ngược: phép biến đổi hoán vị thuần, và file
//! `thu_tu_trang.txt` (cạnh `index_and_blank.txt`).
//!
//! Thứ tự = danh sách số trang **gốc** (1-based) theo vị trí hiện tại: `[1, 2, 3]` là chưa đổi. Nhãn / góc xoay luôn gắn
//! với trang gốc nên đổi thứ tự chỉ đổi vị trí. File: mỗi dòng 1 hồ sơ `đường_dẫn;5-6,3-4,7,…` (đủ mọi trang, dải tăng
//! liền nhau viết gọn `a-b`); hồ sơ chưa đổi thứ tự không có dòng.

use std::collections::BTreeMap;

use crate::chung::duong_dan::chuan_duong_dan;

/// Thứ tự theo hồ sơ: đường dẫn (dùng `/`) → số trang gốc theo vị trí.
pub type BangThuTu = BTreeMap<String, Vec<usize>>;

/// Chỗ chèn: ngay trước / ngay sau trang `x` (số trang gốc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViTriChen {
    Truoc(u32),
    Sau(u32),
}

/// `thu_tu` là hoán vị của 1..=n (n = độ dài)?
pub fn la_hoan_vi(thu_tu: &[usize]) -> bool {
    let n = thu_tu.len();
    let mut thay = vec![false; n];
    thu_tu.iter().all(|&p| p >= 1 && p <= n && !std::mem::replace(&mut thay[p - 1], true))
}

/// Thứ tự gốc 1, 2, 3…?
pub fn la_thu_tu_goc(thu_tu: &[usize]) -> bool {
    thu_tu.iter().enumerate().all(|(i, &p)| p == i + 1)
}

/// Các dải tăng liền nhau: `[5,6,3,4,7]` → `[(5,6),(3,4),(7,7)]`.
fn dai_lien(ds: &[usize]) -> Vec<(usize, usize)> {
    let mut dai: Vec<(usize, usize)> = Vec::new();
    for &p in ds {
        match dai.last_mut() {
            Some((_, den)) if *den + 1 == p => *den = p,
            _ => dai.push((p, p)),
        }
    }
    dai
}

/// Danh sách trang dạng gọn, ngăn bằng `sep`: `5-6, 3-4, 7`.
pub fn rut_gon(ds: &[usize], sep: &str) -> String {
    dai_lien(ds).into_iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(sep)
}

/// Đọc danh sách `5-6,3-4,7`; sai cú pháp → `None`.
fn doc_ds(chu: &str) -> Option<Vec<usize>> {
    let mut ds = Vec::new();
    for muc in chu.split(',') {
        let muc = muc.trim();
        match muc.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (a.trim().parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?);
                if a == 0 || a > b || b - a > 10_000_000 {
                    return None;
                }
                ds.extend(a..=b);
            }
            None => ds.push(muc.parse().ok()?),
        }
    }
    Some(ds)
}

/// Đọc `thu_tu_trang.txt`. Dòng sai (không đúng cú pháp, không phải hoán vị đủ 1..=n, n khác số trang thật của file)
/// bị bỏ như chưa đổi thứ tự, kèm 1 cảnh báo. Trùng hồ sơ → dòng sau thắng.
pub fn doc_file_thu_tu(noi_dung: &str, so_trang_cua: &dyn Fn(&str) -> Option<usize>) -> (BangThuTu, Vec<String>) {
    let (mut bang, mut canh_bao) = (BangThuTu::new(), Vec::new());
    for (i, dong) in noi_dung.lines().enumerate() {
        let dong = dong.trim_start_matches('\u{feff}');
        if dong.trim().is_empty() {
            continue;
        }
        let loi = |ly_do: &str| format!("thu_tu_trang.txt dòng {}: {ly_do} — bỏ, giữ thứ tự gốc", i + 1);
        // Đường dẫn có thể chứa `;`, danh sách trang thì không
        let Some((duong_dan, ds)) = dong.rsplit_once(';') else {
            canh_bao.push(loi("thiếu cột (cần đường_dẫn;danh_sách_trang)"));
            continue;
        };
        let duong_dan = chuan_duong_dan(duong_dan.trim());
        let Some(ds) = doc_ds(ds) else {
            canh_bao.push(loi("danh sách trang không hợp lệ"));
            continue;
        };
        if !la_hoan_vi(&ds) || so_trang_cua(&duong_dan).is_some_and(|n| n != ds.len()) {
            canh_bao.push(loi("không phải hoán vị đủ các trang của hồ sơ"));
            continue;
        }
        bang.insert(duong_dan, ds);
    }
    (bang, canh_bao)
}

/// Ghi `thu_tu_trang.txt`: sắp theo đường dẫn, bỏ hồ sơ còn nguyên thứ tự gốc.
pub fn ghi_file_thu_tu(bang: &BangThuTu) -> String {
    let mut ra = String::new();
    for (duong_dan, ds) in bang {
        if !la_thu_tu_goc(ds) {
            ra.push_str(&format!("{duong_dan};{}\n", rut_gon(ds, ",")));
        }
    }
    ra
}

/// Đổi chỗ 2 trang `a`, `b`. `None` nếu trùng nhau hoặc không có trong thứ tự.
pub fn doi_cho(thu_tu: &[u32], a: u32, b: u32) -> Option<Vec<u32>> {
    let (i, j) = (thu_tu.iter().position(|&x| x == a)?, thu_tu.iter().position(|&x| x == b)?);
    if i == j {
        return None;
    }
    let mut moi = thu_tu.to_vec();
    moi.swap(i, j);
    Some(moi)
}

/// Chèn nhóm trang vào chỗ `vi_tri`: nhóm giữ thứ tự tương đối như đang có, đoạn nằm giữa dồn lên (nhóm ở trước chỗ
/// chèn) hoặc dồn xuống (nhóm ở sau). `None` nếu nhóm rỗng, chỗ chèn là chính 1 trang trong nhóm / không có trong thứ
/// tự, hoặc kết quả không đổi.
pub fn chen(thu_tu: &[u32], nhom: &[u32], vi_tri: ViTriChen) -> Option<Vec<u32>> {
    let (ViTriChen::Truoc(x) | ViTriChen::Sau(x)) = vi_tri;
    if nhom.contains(&x) || !thu_tu.contains(&x) {
        return None;
    }
    let trong: Vec<u32> = thu_tu.iter().copied().filter(|p| nhom.contains(p)).collect();
    if trong.is_empty() {
        return None;
    }
    let mut moi: Vec<u32> = thu_tu.iter().copied().filter(|p| !nhom.contains(p)).collect();
    let i = moi.iter().position(|&p| p == x)?;
    let i = if matches!(vi_tri, ViTriChen::Sau(_)) { i + 1 } else { i };
    moi.splice(i..i, trong);
    (moi != thu_tu).then_some(moi)
}

/// Đảo ngược các trang `chon` trong chính các vị trí của chúng (trang đầu thành cuối…). `None` nếu < 2 trang.
pub fn dao_nguoc(thu_tu: &[u32], chon: &[u32]) -> Option<Vec<u32>> {
    let vi_tri: Vec<usize> = thu_tu.iter().enumerate().filter(|(_, p)| chon.contains(p)).map(|(i, _)| i).collect();
    if vi_tri.len() < 2 {
        return None;
    }
    let mut moi = thu_tu.to_vec();
    for (&i, &j) in vi_tri.iter().zip(vi_tri.iter().rev()) {
        moi[i] = thu_tu[j];
    }
    Some(moi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doi_cho_hai_trang_xa_nhau() {
        assert_eq!(doi_cho(&[1, 2, 3, 4, 5], 2, 5), Some(vec![1, 5, 3, 4, 2]));
        assert_eq!(doi_cho(&[1, 2, 3], 2, 2), None);
        assert_eq!(doi_cho(&[1, 2, 3], 2, 9), None);
    }

    #[test]
    fn chen_truoc_doan_giua_don_xuong_va_sau_doan_giua_don_len() {
        // Trang 2 kéo tới trước trang 5: 3, 4 dồn lên
        assert_eq!(chen(&[1, 2, 3, 4, 5, 6], &[2], ViTriChen::Truoc(5)), Some(vec![1, 3, 4, 2, 5, 6]));
        // Trang 5 kéo tới trước trang 2: 2, 3, 4 dồn xuống
        assert_eq!(chen(&[1, 2, 3, 4, 5, 6], &[5], ViTriChen::Truoc(2)), Some(vec![1, 5, 2, 3, 4, 6]));
        // Sau trang cuối / trước trang đầu
        assert_eq!(chen(&[1, 2, 3], &[1], ViTriChen::Sau(3)), Some(vec![2, 3, 1]));
        assert_eq!(chen(&[1, 2, 3], &[3], ViTriChen::Truoc(1)), Some(vec![3, 1, 2]));
    }

    #[test]
    fn chen_nhom_giu_thu_tu_trong_nhom_va_bo_qua_cho_khong_hop_le() {
        // Nhóm {2, 5, 4} (thứ tự chọn lộn xộn) vào trước trang 1: giữ thứ tự đang có 2, 4, 5
        assert_eq!(chen(&[1, 2, 3, 4, 5, 6], &[5, 2, 4], ViTriChen::Truoc(1)), Some(vec![2, 4, 5, 1, 3, 6]));
        // Nhóm rời nhau gom lại sau trang 6
        assert_eq!(chen(&[1, 2, 3, 4, 5, 6, 7], &[2, 4], ViTriChen::Sau(6)), Some(vec![1, 3, 5, 6, 2, 4, 7]));
        // Chỗ chèn là trang trong nhóm, không có trong thứ tự, nhóm rỗng, hoặc không đổi gì
        assert_eq!(chen(&[1, 2, 3], &[2], ViTriChen::Truoc(2)), None);
        assert_eq!(chen(&[1, 2, 3], &[2], ViTriChen::Truoc(9)), None);
        assert_eq!(chen(&[1, 2, 3], &[], ViTriChen::Truoc(1)), None);
        assert_eq!(chen(&[1, 2, 3], &[2], ViTriChen::Truoc(3)), None, "đã nằm đúng chỗ");
        assert_eq!(chen(&[1, 2, 3], &[2], ViTriChen::Sau(1)), None, "đã nằm đúng chỗ");
    }

    #[test]
    fn dao_nguoc_trong_cac_vi_tri_cua_trang_chon() {
        assert_eq!(dao_nguoc(&[1, 2, 3, 4, 5], &[2, 3, 4]), Some(vec![1, 4, 3, 2, 5]));
        // Trang chọn rời nhau: chỉ đổi trong các vị trí của chúng
        assert_eq!(dao_nguoc(&[1, 2, 3, 4, 5], &[1, 3, 5]), Some(vec![5, 2, 3, 4, 1]));
        assert_eq!(dao_nguoc(&[1, 2, 3], &[2]), None);
        assert_eq!(dao_nguoc(&[1, 2, 3], &[]), None);
        // Đảo 2 lần về chỗ cũ
        let a = dao_nguoc(&[3, 1, 4, 2, 5], &[1, 4, 2]).unwrap();
        assert_eq!(dao_nguoc(&a, &[1, 4, 2]), Some(vec![3, 1, 4, 2, 5]));
    }

    #[test]
    fn rut_gon_dai_tang_lien_nhau() {
        assert_eq!(rut_gon(&[5, 6, 3, 4, 7], ", "), "5-6, 3-4, 7");
        assert_eq!(rut_gon(&[1, 2, 3], ","), "1-3");
        assert_eq!(rut_gon(&[3, 2, 1], ","), "3,2,1", "dải giảm không gộp");
        assert_eq!(rut_gon(&[], ","), "");
    }

    #[test]
    fn doc_ghi_file_thu_tu_khu_hoi() {
        let vao = "a/b.pdf;5-6,3-4,7,1-2\nc.pdf;3,2,1\nd.pdf;1-3\n";
        let (bang, cb) = doc_file_thu_tu(vao, &|_| None);
        assert!(cb.is_empty());
        assert_eq!(bang["a/b.pdf"], vec![5, 6, 3, 4, 7, 1, 2]);
        assert_eq!(bang["c.pdf"], vec![3, 2, 1]);
        // Hồ sơ còn nguyên thứ tự gốc không ghi
        let ra = ghi_file_thu_tu(&bang);
        assert_eq!(ra, "a/b.pdf;5-6,3-4,7,1-2\nc.pdf;3,2,1\n");
        assert_eq!(doc_file_thu_tu(&ra, &|_| None).0, doc_file_thu_tu(vao, &|_| None).0.into_iter().filter(|(k, _)| k != "d.pdf").collect::<BangThuTu>());
    }

    #[test]
    fn doc_file_thu_tu_bo_dong_sai() {
        let vao = "a.pdf;1,1,3\nb.pdf;2-4\nc.pdf;x\nd.pdf\ne.pdf;3,1,2\nf.pdf;3,1,2\ng.pdf;0-2\nh.pdf;5-3\n";
        // f.pdf thật có 4 trang nhưng dòng ghi 3 trang
        let (bang, cb) = doc_file_thu_tu(vao, &|p| (p == "f.pdf").then_some(4));
        assert_eq!(bang.keys().collect::<Vec<_>>(), ["e.pdf"], "chỉ dòng đủ hoán vị mới được nhận");
        assert_eq!(cb.len(), 7);
        assert!(cb[0].contains("dòng 1"));
    }

    #[test]
    fn hoan_vi_hop_le() {
        assert!(la_hoan_vi(&[2, 1, 3]));
        assert!(la_hoan_vi(&[]));
        assert!(!la_hoan_vi(&[1, 3]));
        assert!(!la_hoan_vi(&[0, 1]));
        assert!(!la_hoan_vi(&[1, 1]));
        assert!(la_thu_tu_goc(&[1, 2, 3]) && !la_thu_tu_goc(&[2, 1]));
    }
}
