//! So chữ đọc được trên trang với cụm từ khoá trong Cấu hình (hàm thuần — đổi từ khoá không phải đọc chữ lại).
//!
//! Chữ đọc từ ảnh scan hay rơi dấu, dính chữ, sai vài ký tự, nên so sau khi chuẩn hoá (bỏ dấu tiếng Việt, chữ hoa, chỉ
//! giữ A–Z và 0–9) và cho lệch tối đa 1/4 số ký tự của cụm.
//! Cú pháp 1 cụm: `*` thay cho phần thay đổi (`Ngày * tháng * năm` — các đoạn phải xuất hiện đúng thứ tự trong 1 dòng);
//! `=` ở đầu = dòng chỉ gồm cụm đó (`=QUYẾT ĐỊNH` khớp dòng tên loại văn bản, không khớp câu có chữ "quyết định").
//! Kết hợp: `;` = hoặc, `+` = và, `{…}` gom nhóm. `{A}+{B; C}` = trang có A **và** có (B hoặc C); mỗi nhóm khớp ở dòng
//! nào cũng được. Không có `+` thì cả ô là 1 nhóm "hoặc" như trước.

/// Chuẩn hoá để so: bỏ dấu tiếng Việt, chữ hoa, chỉ giữ A–Z và 0–9.
pub fn chuan(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfd()
        .filter_map(|c| match c {
            'đ' | 'Đ' => Some('D'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase()),
            _ => None,
        })
        .collect()
}

/// Tách ô nhập trong Cấu hình thành các nhóm "và" (cách nhau `+`, có thể bọc `{…}`), mỗi nhóm là các cụm "hoặc" (cách
/// nhau `;`). Bỏ cụm trống và nhóm không còn cụm nào.
pub fn tach_cum(s: &str) -> Vec<Vec<String>> {
    s.split('+')
        .map(|nhom| nhom.replace(['{', '}'], "").split(';').map(str::trim).filter(|c| !c.is_empty()).map(str::to_string).collect::<Vec<_>>())
        .filter(|nhom| !nhom.is_empty())
        .collect()
}

/// Một cụm từ khoá đã chuẩn hoá.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuKhoa {
    /// Dòng chỉ gồm cụm này (cụm bắt đầu bằng `=`).
    ca_dong: bool,
    /// Các đoạn giữa những dấu `*`, phải xuất hiện đúng thứ tự.
    doan: Vec<Vec<u8>>,
}

impl TuKhoa {
    /// `None` khi cụm không còn ký tự chữ / số nào.
    pub fn doc(s: &str) -> Option<Self> {
        let s = s.trim();
        let (ca_dong, s) = match s.strip_prefix('=') {
            Some(con) => (true, con),
            None => (false, s),
        };
        let doan: Vec<Vec<u8>> = s.split('*').map(|d| chuan(d).into_bytes()).filter(|d| !d.is_empty()).collect();
        (!doan.is_empty()).then_some(Self { ca_dong, doan })
    }

    /// `dong` (đã chuẩn hoá) có cụm này.
    pub fn khop(&self, dong: &str) -> bool {
        let dong = dong.as_bytes();
        if self.ca_dong && dong.len() > self.doan.iter().map(Vec::len).sum::<usize>() * 3 / 2 {
            return false;
        }
        let mut tu = 0;
        self.doan.iter().all(|d| match tim_mo(d, &dong[tu..]) {
            Some(het) => {
                tu += het;
                true
            }
            None => false,
        })
    }
}

/// Tìm `k` trong `t` cho lệch (thêm / bớt / đổi ký tự) tối đa 1/4 độ dài `k`; trả vị trí ngay sau chỗ khớp ít lệch
/// nhất (bằng nhau thì lấy chỗ sớm nhất).
pub(super) fn tim_mo(k: &[u8], t: &[u8]) -> Option<usize> {
    let cho_phep = k.len() / 4;
    // cot[i] = lệch nhỏ nhất giữa k[..i] và một đoạn của t kết thúc ở ký tự đang xét
    let mut cot: Vec<usize> = (0..=k.len()).collect();
    let mut tot: Option<(usize, usize)> = None;
    for (j, &c) in t.iter().enumerate() {
        let mut cheo = 0;
        for i in 1..=k.len() {
            let moi = (cot[i] + 1).min(cot[i - 1] + 1).min(cheo + (k[i - 1] != c) as usize);
            cheo = cot[i];
            cot[i] = moi;
        }
        let lech = cot[k.len()];
        if lech <= cho_phep && tot.is_none_or(|(l, _)| lech < l) {
            tot = Some((lech, j + 1));
        }
    }
    tot.map(|(_, het)| het)
}

/// `chu` (các dòng đã chuẩn hoá, cách nhau `\n`) thoả mọi nhóm của `tu`: với mỗi nhóm, có một dòng bất kỳ chứa một
/// cụm bất kỳ của nhóm. Nhóm không có cụm hợp lệ nào bị bỏ qua; không còn nhóm nào thì không khớp gì.
pub fn co_tu(chu: &str, tu: &[Vec<String>]) -> bool {
    let nhom: Vec<Vec<TuKhoa>> = tu.iter().map(|n| n.iter().filter_map(|s| TuKhoa::doc(s)).collect::<Vec<_>>()).filter(|n| !n.is_empty()).collect();
    !nhom.is_empty() && nhom.iter().all(|n| chu.lines().any(|dong| n.iter().any(|t| t.khop(dong))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn co(chu: &[&str], tu: &[&str]) -> bool {
        let chu: Vec<String> = chu.iter().map(|d| chuan(d)).collect();
        co_tu(&chu.join("\n"), &[tu.iter().map(|s| s.to_string()).collect::<Vec<_>>()])
    }

    /// Như `co` nhưng `o_nhap` là nguyên ô Cấu hình (có thể có `+` và `{…}`).
    fn co_o(chu: &[&str], o_nhap: &str) -> bool {
        let chu: Vec<String> = chu.iter().map(|d| chuan(d)).collect();
        co_tu(&chu.join("\n"), &tach_cum(o_nhap))
    }

    #[test]
    fn dau_cong_la_va_cham_phay_la_hoac() {
        let o = "{CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM}+{=QUYẾT ĐỊNH; TỜ TRÌNH}";
        assert_eq!(tach_cum(o), vec![vec![QUOC_HIEU.to_string()], vec!["=QUYẾT ĐỊNH".to_string(), "TỜ TRÌNH".to_string()]]);
        // Hai nhóm khớp ở 2 dòng khác nhau
        assert!(co_o(&[QUOC_HIEU, "Độc lập - Tự do - Hạnh phúc", "QUYẾT ĐỊNH"], o));
        assert!(co_o(&["TỜ TRÌNH về việc…", QUOC_HIEU], o));
        assert!(!co_o(&[QUOC_HIEU, "TỜ KHAI đăng ký"], o), "có quốc hiệu nhưng thiếu nhóm sau");
        assert!(!co_o(&["QUYẾT ĐỊNH"], o), "thiếu quốc hiệu");
        // Không ngoặc vẫn tách theo +; nhóm trống bị bỏ
        assert!(co_o(&["A1 B2", "C3"], "A1 + C3; D4"));
        assert!(!co_o(&["A1 B2"], "A1 + C3; D4"));
        assert!(co_o(&["A1 B2"], "{A1}+{ ; }"));
        // Không có + : cả ô là 1 nhóm hoặc
        assert!(co_o(&["C3"], "A1; C3"));
    }

    const QUOC_HIEU: &str = "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM";
    const NGAY: &str = "Ngày * tháng * năm";

    #[test]
    fn chuan_bo_dau_va_ky_tu_la() {
        assert_eq!(chuan("Cộng hòa xã hội — Đ/c: số 12"), "CONGHOAXAHOIDCSO12");
        assert_eq!(chuan("  …  "), "");
    }

    /// Các dòng dưới đây là chữ mô hình đọc thật trên bộ mẫu 377 (rơi dấu, mất chữ, dính dòng bên cạnh).
    #[test]
    fn quoc_hieu_doc_thieu_chu_van_khop() {
        assert!(co(&["CNG HÒA XÃ HI CHNGHA VIT NAM"], &[QUOC_HIEU]));
        assert!(co(&["UY BANNHAN DÂN CÔNG HOAXÄ HÔICHÚNGHÍAVIÉTNAM Mau BTPHT-2006-KS3"], &[QUOC_HIEU]));
        assert!(!co(&["Đc lp - T do - Hnh phúc", "QUYÊT ĐINH", "Căn cứ Luật tổ chức Hội đồng nhân dân"], &[QUOC_HIEU]));
    }

    #[test]
    fn ngay_thang_nam_theo_thu_tu_trong_mot_dong() {
        assert!(co(&["Ngày⊥O. tháng OL. năm 108"], &[NGAY]));
        assert!(co(&["Biên Hòa, ngày 17 thng 3 năm 2008"], &[NGAY]));
        assert!(!co(&["năm 2008, tháng 3, ngày 17"], &[NGAY]), "sai thứ tự");
        assert!(!co(&["Ngày 17", "tháng 3 năm 2008"], &[NGAY]), "các đoạn nằm ở 2 dòng khác nhau");
    }

    #[test]
    fn dau_bang_chi_khop_dong_chi_co_cum_do() {
        assert!(co(&["QUYÊT ĐINH"], &["=QUYẾT ĐỊNH"]));
        assert!(co(&["GIY KHAI SINH"], &["=Giấy khai sinh"]));
        assert!(!co(&["Điều 3. Quyết định này có hiệu lực kể từ ngày ký"], &["=QUYẾT ĐỊNH"]));
        assert!(!co(&["TỜ KHAI CẤP LẠI BẢN CHÍNH GIẤY KHAI SINH"], &["=GIẤY KHAI SINH"]));
        assert!(co(&["TỜ KHAI CẤP LẠI BẢN CHÍNH GIẤY KHAI SINH"], &["GIẤY KHAI SINH"]), "không có = thì chỉ cần chứa");
    }

    #[test]
    fn cum_trong_hoac_khong_co_chu_thi_khong_khop_gi() {
        assert!(!co(&["CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM"], &[]));
        assert!(!co(&["CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM"], &["", " * ", "="]));
        assert!(!co(&[], &[QUOC_HIEU]));
        assert_eq!(TuKhoa::doc("=*"), None);
    }

    #[test]
    fn tach_cum_theo_cham_phay() {
        assert_eq!(tach_cum(" A b ; ;=C;"), vec![vec!["A b", "=C"]]);
        assert!(tach_cum("").is_empty());
    }

    #[test]
    fn cum_ngan_phai_dung_tung_ky_tu() {
        // Dưới 4 ký tự không cho lệch: "NAM" không khớp "NAN"
        assert!(co(&["Việt Nam"], &["nam"]));
        assert!(!co(&["nhân dân"], &["nam"]));
    }
}
