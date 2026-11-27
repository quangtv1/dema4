//! Định dạng số và thời lượng hiển thị kiểu Việt Nam.

use std::time::Duration;

/// 5063 -> "5.063"
pub(crate) fn so_nguyen(n: usize) -> String {
    let s = n.to_string();
    let mut kq = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            kq.push('.');
        }
        kq.push(c);
    }
    kq
}

/// 885.5 -> "885,5"; 885.0 -> "885"
pub(crate) fn so_thuc(x: f64) -> String {
    let s = format!("{x:.2}");
    let (nguyen, thap_phan) = s.split_once('.').unwrap_or((&s, ""));
    let nguyen = nguyen.parse::<usize>().map(so_nguyen).unwrap_or_else(|_| nguyen.to_string());
    match thap_phan.trim_end_matches('0') {
        "" => nguyen,
        tp => format!("{nguyen},{tp}"),
    }
}

/// 65,4 giây -> "1 phút, 5,4 giây"
pub(crate) fn thoi_gian_phut_giay(t: Duration) -> String {
    let giay = t.as_secs_f64();
    let phut = (giay / 60.0).floor();
    let con_lai = format!("{:.1}", giay - phut * 60.0).replace('.', ",");
    format!("{} phút, {con_lai} giây", phut as u64)
}

/// Thời lượng dạng hh:mm:ss (10 s → 00:00:10, 10 phút 10 s → 00:10:10).
pub fn gio_phut_giay(d: Duration) -> String {
    let g = d.as_secs_f64().round() as u64;
    format!("{:02}:{:02}:{:02}", g / 3600, g % 3600 / 60, g % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gio_phut_giay_theo_mau() {
        assert_eq!(gio_phut_giay(Duration::from_secs(10)), "00:00:10");
        assert_eq!(gio_phut_giay(Duration::from_secs(610)), "00:10:10");
        assert_eq!(gio_phut_giay(Duration::from_millis(3_725_400)), "01:02:05");
    }
}
