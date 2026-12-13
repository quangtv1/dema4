//! Làm sạch giá trị mô hình trả về theo cột Chuẩn hoá của trường, cộng các lỗi hay gặp của mô hình nhỏ
//! (lặp lại nhãn mô tả "Loại văn bản: Quyết định", số ký hiệu kèm chữ "Số", ngày viết bằng chữ).

use super::loai_tai_lieu::{ChuanHoa, Truong};
use crate::chuc_nang::muc_luc::core::khop::chuan_hoa as dang_so;

pub fn chuan_hoa(gia_tri: &str, t: &Truong) -> String {
    let mut s = gia_tri.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.trim_matches(|c| matches!(c, '"' | '\'' | '“' | '”')).trim().to_string();
    s = bo_nhan_lap(&s, t);
    if la_chep_mau(&s, t) {
        return String::new();
    }
    if dang_so(&t.ten_cot).starts_with("so") {
        s = bo_chu_so(&s);
    }
    match t.chuan_hoa {
        ChuanHoa::GiuNguyen => s,
        ChuanHoa::DanhSach => khop_danh_sach(&s, &t.danh_sach),
        ChuanHoa::Ngay => ngay(&s).unwrap_or(s),
        ChuanHoa::HoaChuDau => hoa_chu_dau(&s),
        ChuanHoa::InHoa => s.to_uppercase(),
        ChuanHoa::VietHoaTheoDanhSach => viet_hoa_theo_danh_sach(&s, &t.danh_sach),
    }
}

/// "Loại văn bản: Quyết định" → "Quyết định" khi phần trước dấu ":" là tên cột hoặc đầu mô tả.
fn bo_nhan_lap(s: &str, t: &Truong) -> String {
    if let Some((truoc, sau)) = s.split_once(':') {
        let nhan = dang_so(truoc);
        if nhan.len() >= 2 && (nhan == dang_so(&t.ten_cot) || dang_so(&t.mo_ta).starts_with(&nhan)) {
            return sau.trim().to_string();
        }
    }
    s.to_string()
}

/// Mô hình chép lại mẫu thay vì đọc: giá trị nằm trong câu mô tả (vd "văn bản về việc gì", ví dụ "123/QĐ-UBND")
/// hoặc liệt kê cả danh sách "a | b | c" → coi như không đọc được.
fn la_chep_mau(s: &str, t: &Truong) -> bool {
    let k = dang_so(s);
    (k.chars().count() >= 6 && dang_so(&t.mo_ta).contains(&k)) || (t.chuan_hoa == ChuanHoa::DanhSach && s.matches('|').count() >= 1)
}

/// "Số 36/BC-NTTS" / "Số: 36/…" → "36/BC-NTTS" (chỉ khi phần còn lại bắt đầu bằng chữ số).
fn bo_chu_so(s: &str) -> String {
    let dau: String = s.chars().take(2).collect::<String>().to_lowercase();
    if dau == "số" || dau == "so" {
        let con = s.chars().skip(2).collect::<String>();
        let con = con.trim_start_matches([' ', ':', '.']);
        if con.starts_with(|c: char| c.is_ascii_digit()) {
            return con.to_string();
        }
    }
    s.to_string()
}

/// Khớp không dấu / không hoa với 1 giá trị trong danh sách; chứa giá trị dài nhất cũng tính; không khớp → rỗng.
fn khop_danh_sach(s: &str, ds: &[String]) -> String {
    let k = dang_so(s);
    if k.is_empty() {
        return String::new();
    }
    if let Some(g) = ds.iter().find(|g| dang_so(g) == k) {
        return g.clone();
    }
    if let Some(g) = khop_ma(s, ds) {
        return g;
    }
    // Giá trị xuất hiện sớm nhất (tên loại đứng đầu: "BÁO CÁO Kết quả thực hiện kế hoạch" → Báo cáo); cùng chỗ thì lấy dài hơn
    ds.iter()
        .filter_map(|g| {
            let kg = dang_so(g);
            (!kg.is_empty()).then(|| k.find(&kg).map(|p| (p, std::cmp::Reverse(kg.len()), g))).flatten()
        })
        .min_by_key(|(p, dai, _)| (*p, *dai))
        .map(|(_, _, g)| g.clone())
        .unwrap_or_default()
}

/// Mô hình chỉ trả mã đứng đầu mục ("02", "2." cho "02: Quyết định") → mục có mã đó (so theo giá trị số). Mục phải bắt
/// đầu bằng mã rồi tới dấu ngăn (`:` `-` `.` `–` hoặc khoảng trắng).
fn khop_ma(s: &str, ds: &[String]) -> Option<String> {
    let ma = s.trim().trim_end_matches(['.', ':', '-', '–', ' ']);
    if ma.is_empty() || !ma.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u64 = ma.parse().ok()?;
    ds.iter()
        .find(|g| {
            let g = g.trim();
            let dau: String = g.chars().take_while(char::is_ascii_digit).collect();
            !dau.is_empty() && dau.parse::<u64>().ok() == Some(n) && g[dau.len()..].starts_with([':', '-', '.', '–', ' '])
        })
        .cloned()
}

/// Ngày → dd/mm/yyyy: "6/4/2015", "06-04-2015", "2015-04-06", "ngày 6 tháng 4 năm 2015", "Hà Nội, ngày 06 tháng 4 năm 2015".
fn ngay(s: &str) -> Option<String> {
    // "Số 12/2015/QĐ-UBND ngày 3/4/2015": ưu tiên phần sau chữ "ngày" (tránh lấy năm trong số ký hiệu)
    let thuong = s.to_lowercase();
    if let Some(p) = thuong.rfind("ngày").or_else(|| thuong.rfind("ngay")) {
        if let Some(d) = ngay_trong(&thuong[p..]) {
            return Some(d);
        }
    }
    ngay_trong(&thuong)
}

fn ngay_trong(s: &str) -> Option<String> {
    let so: Vec<&str> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    let hop_le = |d: u32, m: u32, y: u32| (1..=31).contains(&d) && (1..=12).contains(&m) && (1800..=2200).contains(&y);
    for w in so.windows(3) {
        let (a, b, c) = (w[0].parse::<u32>().ok()?, w[1].parse::<u32>().ok()?, w[2].parse::<u32>().ok()?);
        if w[2].len() == 4 && hop_le(a, b, c) {
            return Some(format!("{a:02}/{b:02}/{c}"));
        }
        if w[0].len() == 4 && hop_le(c, b, a) {
            return Some(format!("{c:02}/{b:02}/{a}"));
        }
    }
    None
}

/// "NGUYỄN VĂN A" → "Nguyễn Văn A".
fn hoa_chu_dau(s: &str) -> String {
    s.split(' ')
        .map(|tu| {
            let mut c = tu.chars();
            c.next().map(|d| d.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Dấu thanh đặt kiểu cũ → kiểu mới, để "Uỷ" và "Ủy", "hoà" và "hòa" khớp cùng một cụm.
const DAU_KIEU_CU: [(&str, &str); 15] = [
    ("oà", "òa"), ("oá", "óa"), ("oả", "ỏa"), ("oã", "õa"), ("oạ", "ọa"),
    ("oè", "òe"), ("oé", "óe"), ("oẻ", "ỏe"), ("oẽ", "õe"), ("oẹ", "ọe"),
    ("uỳ", "ùy"), ("uý", "úy"), ("uỷ", "ủy"), ("uỹ", "ũy"), ("uỵ", "ụy"),
];

/// Khoá so khớp 1 từ: chữ thường, dấu thanh kiểu mới, chữ Ð (eth) → đ.
fn khoa_tu(tu: &str) -> String {
    let mut k: String = tu.chars().flat_map(char::to_lowercase).map(|c| if c == 'ð' { 'đ' } else { c }).collect();
    for (cu, moi) in DAU_KIEU_CU {
        k = k.replace(cu, moi);
    }
    k
}

/// (dấu câu đứng trước, phần chữ / số, dấu câu đứng sau) của 1 từ: "(Ninh," → ("(", "Ninh", ",").
fn tach_tu(tu: &str) -> (&str, &str, &str) {
    let dau = tu.find(char::is_alphanumeric).unwrap_or(tu.len());
    let cuoi = tu.char_indices().rev().find(|(_, c)| c.is_alphanumeric()).map_or(dau, |(i, c)| i + c.len_utf8()).max(dau);
    (&tu[..dau], &tu[dau..cuoi], &tu[cuoi..])
}

/// Từ ghép bằng "-" / "/" (ký hiệu "/QD-UBND"): từng đoạn khớp cụm 1 từ thì thay ("QD => QĐ" → "/QĐ-UBND").
fn sua_doan(tu: &str, cum: &[(Vec<String>, String)]) -> String {
    if !tu.contains(['-', '/']) {
        return tu.to_string();
    }
    let mut ra = String::with_capacity(tu.len());
    for (i, doan) in tu.split(['-', '/']).enumerate() {
        if i > 0 {
            // Ký tự ngăn cách đúng như trong từ gốc
            let vi_tri: usize = tu.split(['-', '/']).take(i).map(|d| d.len() + 1).sum::<usize>() - 1;
            ra.push_str(&tu[vi_tri..vi_tri + 1]);
        }
        let k = khoa_tu(doan);
        match cum.iter().find(|(kc, _)| kc.len() == 1 && kc[0] == k && !k.is_empty()) {
            Some((_, chuan)) => ra.push_str(chuan),
            None => ra.push_str(doan),
        }
    }
    ra
}

/// Viết hoa thống nhất theo danh sách cụm: mỗi cụm (so khớp không phân biệt hoa thường, "Uỷ" = "Ủy") thay bằng cách viết
/// chuẩn, hoặc `biến thể => chuẩn` để viết đầy đủ chữ tắt; cụm dài ưu tiên. Sau đó chữ cái đầu giá trị viết hoa, bỏ dấu
/// chấm cuối, chữ Ð (eth, hay gặp khi đọc ký hiệu "QÐ") → Đ. Từ không thuộc cụm nào giữ nguyên.
fn viet_hoa_theo_danh_sach(s: &str, ds: &[String]) -> String {
    let s = s.replace('Ð', "Đ").replace('ð', "đ");
    let mut cum: Vec<(Vec<String>, String)> = ds
        .iter()
        .filter_map(|d| {
            let (bien_the, chuan) = d.split_once("=>").map_or((d.trim(), d.trim()), |(a, b)| (a.trim(), b.trim()));
            let k: Vec<String> = bien_the.split_whitespace().map(khoa_tu).collect();
            (!k.is_empty() && !chuan.is_empty()).then(|| (k, chuan.split_whitespace().collect::<Vec<_>>().join(" ")))
        })
        .collect();
    cum.sort_by_key(|c| std::cmp::Reverse(c.0.len()));
    let tu: Vec<&str> = s.split_whitespace().collect();
    let mut ra: Vec<String> = Vec::with_capacity(tu.len());
    let mut i = 0;
    while i < tu.len() {
        // Giữa cụm không có dấu câu chen ngang ("Quảng Ninh, Ban" không khớp cụm "Ninh Ban")
        let khop = cum.iter().find(|(k, _)| {
            i + k.len() <= tu.len()
                && k.iter().enumerate().all(|(j, kj)| {
                    let (truoc, loi, sau) = tach_tu(tu[i + j]);
                    khoa_tu(loi) == *kj && (j == 0 || truoc.is_empty()) && (j + 1 == k.len() || sau.is_empty())
                })
        });
        match khop {
            Some((k, chuan)) => {
                let (truoc, _, _) = tach_tu(tu[i]);
                let (_, _, sau) = tach_tu(tu[i + k.len() - 1]);
                ra.push(format!("{truoc}{chuan}{sau}"));
                i += k.len();
            }
            None => {
                ra.push(sua_doan(tu[i], &cum));
                i += 1;
            }
        }
    }
    let mut kq = ra.join(" ");
    if let Some((p, c)) = kq.char_indices().find(|(_, c)| c.is_alphanumeric()) {
        if c.is_lowercase() {
            kq = format!("{}{}{}", &kq[..p], c.to_uppercase(), &kq[p + c.len_utf8()..]);
        }
    }
    if kq.ends_with('.') && !kq.ends_with("..") {
        kq.pop();
    }
    kq
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::co_san;
    use super::*;

    fn truong(bien: &str) -> Truong {
        co_san()[0].truong.iter().find(|t| t.bien == bien).unwrap().clone()
    }

    #[test]
    fn loi_quan_sat_tu_vintern() {
        // Câu trả lời thật của vLLM + Vintern-1B (1 trang văn bản mẫu)
        assert_eq!(chuan_hoa("Loại văn bản: Quyết định", &truong("loai_van_ban")), "Quyết định");
        assert_eq!(chuan_hoa("Số 36/BC-NTTS", &truong("so_ky_hieu")), "36/BC-NTTS");
        assert_eq!(chuan_hoa("6 tháng 4 năm 2015", &truong("ngay_thang")), "06/04/2015");
    }

    #[test]
    fn ngay_nhieu_dang() {
        let t = truong("ngay_thang");
        for (vao, ra) in [("6/4/2015", "06/04/2015"), ("06-04-2015", "06/04/2015"), ("2015-04-06", "06/04/2015"), ("Hà Nội, ngày 06 tháng 04 năm 2015", "06/04/2015"), ("", ""), ("không rõ", "không rõ")] {
            assert_eq!(chuan_hoa(vao, &t), ra, "{vao}");
        }
        assert_eq!(chuan_hoa("32/13/2015", &t), "32/13/2015", "ngày sai giữ nguyên để người dùng sửa");
    }

    #[test]
    fn danh_sach_khong_dau_khong_hoa() {
        let t = truong("loai_van_ban");
        assert_eq!(chuan_hoa("quyet dinh", &t), "Quyết định");
        assert_eq!(chuan_hoa("CÔNG VĂN", &t), "Công văn");
        assert_eq!(chuan_hoa("Quyết định số 12", &t), "Quyết định");
        assert_eq!(chuan_hoa("Nghị quyết", &t), "");
    }

    #[test]
    fn danh_sach_khop_khi_chi_tra_ma_dau_muc() {
        let mut t = truong("loai_van_ban");
        t.danh_sach = ["02: Quyết định", "07 - Thông báo", "20: Biên bản", "32: Khác"].map(String::from).to_vec();
        assert_eq!(chuan_hoa("02", &t), "02: Quyết định");
        assert_eq!(chuan_hoa("2", &t), "02: Quyết định", "so theo giá trị số, không lấy mục chứa chữ số 2");
        assert_eq!(chuan_hoa("7.", &t), "07 - Thông báo");
        assert_eq!(chuan_hoa("99", &t), "", "mã không có trong danh sách");
        assert_eq!(chuan_hoa("07 - thong bao", &t), "07 - Thông báo", "khớp không dấu cả mục vẫn như cũ");
    }

    #[test]
    fn hoa_chu_dau_in_hoa_giu_nguyen() {
        let mut t = truong("nguoi_ky");
        assert_eq!(chuan_hoa("  NGUYỄN   VĂN A ", &t), "NGUYỄN VĂN A", "giữ nguyên chỉ gộp khoảng trắng");
        t.chuan_hoa = ChuanHoa::HoaChuDau;
        assert_eq!(chuan_hoa("NGUYỄN VĂN A", &t), "Nguyễn Văn A");
        let mut t = truong("tac_gia");
        assert_eq!(chuan_hoa("\"UBND huyện\"", &t), "UBND huyện");
        t.chuan_hoa = ChuanHoa::InHoa;
        assert_eq!(chuan_hoa("ubnd huyện", &t), "UBND HUYỆN");
    }

    #[test]
    fn loi_red_team_loai_ngay_chep_mau() {
        let loai = truong("loai_van_ban");
        assert_eq!(chuan_hoa("BÁO CÁO Kết quả thực hiện kế hoạch", &loai), "Báo cáo", "loại đứng đầu, không lấy giá trị dài nhất");
        assert_eq!(chuan_hoa("Tờ trình về việc ban hành quyết định", &loai), "Tờ trình");
        assert_eq!(chuan_hoa("Quyết định | Công văn | Tờ trình", &loai), "", "chép cả danh sách → trống");
        let ngay_t = truong("ngay_thang");
        assert_eq!(chuan_hoa("Số 12/2015/QĐ-UBND ngày 3/4/2015", &ngay_t), "03/04/2015");
        assert_eq!(chuan_hoa("Hà Nội, ngày 06 tháng 4 năm 2015", &ngay_t), "06/04/2015");
        assert_eq!(chuan_hoa("văn bản về việc gì", &truong("trich_yeu")), "", "chép câu mô tả → trống");
        assert_eq!(chuan_hoa("123/QĐ-UBND", &truong("so_ky_hieu")), "", "chép ví dụ trong mô tả → trống");
        assert_eq!(chuan_hoa("15/TTr-TCKH", &truong("so_ky_hieu")), "15/TTr-TCKH");
    }

    #[test]
    fn viet_hoa_theo_danh_sach_cum() {
        let mut t = truong("trich_yeu");
        t.chuan_hoa = ChuanHoa::VietHoaTheoDanhSach;
        t.danh_sach = ["khu vực", "Khu kinh tế", "tỉnh Quảng Ninh", "Quy hoạch", "Điều chỉnh", "về việc"].map(String::from).to_vec();
        assert_eq!(
            chuan_hoa("Quyết định Về việc phê duyệt điều chỉnh quy hoạch phân khu Khu vực Cái Rồng, khu kinh tế Vân Đồn, Tỉnh Quảng Ninh.", &t),
            "Quyết định về việc phê duyệt Điều chỉnh Quy hoạch phân khu khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh"
        );
        assert_eq!(chuan_hoa("về việc đề nghị", &t), "Về việc đề nghị", "chữ đầu giá trị viết hoa");
        assert_eq!(chuan_hoa("tại (Khu Vực) Cái Rồng", &t), "Tại (khu vực) Cái Rồng", "giữ dấu câu quanh cụm");
        assert_eq!(chuan_hoa("Tỉnh, Quảng Ninh", &t), "Tỉnh, Quảng Ninh", "dấu câu chen giữa cụm thì không khớp");
        let mut t = truong("tac_gia");
        t.chuan_hoa = ChuanHoa::VietHoaTheoDanhSach;
        t.danh_sach = ["Ủy ban nhân dân", "UBND => Ủy ban nhân dân", "KKT => khu kinh tế", "Ban quản lý khu kinh tế", "Tỉnh Quảng Ninh"].map(String::from).to_vec();
        assert_eq!(chuan_hoa("Uỷ ban Nhân dân tỉnh Quảng Ninh Ban Quản lý Khu Kinh tế", &t), "Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế");
        assert_eq!(chuan_hoa("UBND Tỉnh Quảng Ninh Ban quản lý KKT Vân Đồn", &t), "Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế Vân Đồn");
        t.danh_sach = vec!["QD => QĐ".into()];
        assert_eq!(chuan_hoa("/QD-UBND", &t), "/QĐ-UBND", "đoạn trong từ ghép bằng - /");
        assert_eq!(chuan_hoa("362-TB/QD", &t), "362-TB/QĐ");
        t.danh_sach.clear();
        assert_eq!(chuan_hoa("/QÐ-BQLKKT", &t), "/QĐ-BQLKKT", "danh sách trống: chỉ sửa chữ Ð, chữ đầu, dấu chấm cuối");
        // Loại khác không đổi hành vi: Giữ nguyên vẫn giữ chữ Ð, chữ thường, dấu chấm
        assert_eq!(chuan_hoa("ủy ban nhân dân QÐ.", &truong("tac_gia")), "ủy ban nhân dân QÐ.");
    }

    #[test]
    fn khong_bo_nham() {
        // Trích yếu có dấu ":" nhưng không phải nhãn; số ký hiệu không có chữ "Số"
        assert_eq!(chuan_hoa("V/v: phê duyệt dự toán", &truong("trich_yeu")), "V/v: phê duyệt dự toán");
        assert_eq!(chuan_hoa("Sở Tài chính", &truong("so_ky_hieu")), "Sở Tài chính");
        assert_eq!(chuan_hoa("12/QĐ-UBND", &truong("so_ky_hieu")), "12/QĐ-UBND");
    }
}
