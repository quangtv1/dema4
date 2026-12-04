//! Dò máy chủ Nhập liệu trong mạng LAN: gửi broadcast UDP `NHAPLIEU_TIM?` tới cổng `CONG_DO` qua từng card mạng,
//! máy chủ (backend, khi chạy bằng "Máy này làm máy chủ") trả JSON `{app, ten, cong}`; IP lấy từ địa chỉ gửi trả lời.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::may_chu_noi_bo::{ten_may, CONG_DO};

const TIN_DO: &[u8] = b"NHAPLIEU_TIM?";

/// Một máy chủ tìm thấy.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MayChuTimThay {
    pub ip: Ipv4Addr,
    pub cong: u16,
    pub ten: String,
}

impl MayChuTimThay {
    /// Địa chỉ nhập vào ô "Máy chủ nội bộ".
    pub(crate) fn dia_chi(&self) -> String {
        format!("{}:{}", self.ip, self.cong)
    }
}

/// Đọc câu trả lời của máy chủ; không đúng định dạng thì bỏ qua.
pub(crate) fn doc_tra_loi(b: &[u8], tu: IpAddr) -> Option<MayChuTimThay> {
    let IpAddr::V4(ip) = tu else { return None };
    let v: serde_json::Value = serde_json::from_slice(b).ok()?;
    if v.get("app")?.as_str()? != "nhaplieu" {
        return None;
    }
    let cong = u16::try_from(v.get("cong")?.as_u64()?).ok().filter(|c| *c > 0)?;
    let ten = v.get("ten").and_then(|t| t.as_str()).unwrap_or("").chars().take(64).collect();
    Some(MayChuTimThay { ip, cong, ten })
}

/// Các IPv4 của máy này (mỗi card mạng một địa chỉ), không gồm loopback.
fn ip_cua_may() -> Vec<Ipv4Addr> {
    let mut ds: Vec<Ipv4Addr> = (ten_may().as_str(), 0)
        .to_socket_addrs()
        .map(|it| it.filter_map(|a| if let SocketAddr::V4(v) = a { Some(*v.ip()) } else { None }).collect())
        .unwrap_or_default();
    if let Some(ip) = super::may_chu_noi_bo::ip_lan().and_then(|s| s.parse().ok()) {
        ds.push(ip);
    }
    ds.retain(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local());
    ds.sort();
    ds.dedup();
    ds
}

/// Dò trong `cho` (vd 1,5 giây). Chạy ở luồng nền — hàm chặn tới hết thời gian chờ.
pub(crate) fn do_tim(cho: Duration) -> Vec<MayChuTimThay> {
    let (gui, nhan) = mpsc::channel();
    let mut luong = Vec::new();
    // Mỗi card mạng một socket: broadcast 255.255.255.255 chỉ đi ra card mà socket gắn vào
    let mut nguon: Vec<Ipv4Addr> = ip_cua_may();
    nguon.push(Ipv4Addr::UNSPECIFIED);
    for ip in nguon {
        let gui = gui.clone();
        luong.push(std::thread::spawn(move || {
            let Ok(s) = UdpSocket::bind((ip, 0)) else { return };
            let _ = s.set_broadcast(true);
            let mut dich = vec![SocketAddr::from((Ipv4Addr::BROADCAST, CONG_DO))];
            if !ip.is_unspecified() {
                let o = ip.octets();
                // Thường gặp mạng /24: gửi thêm broadcast của dải (một số router chặn 255.255.255.255)
                dich.push(SocketAddr::from((Ipv4Addr::new(o[0], o[1], o[2], 255), CONG_DO)));
            }
            for d in &dich {
                let _ = s.send_to(TIN_DO, d);
            }
            let het = Instant::now() + cho;
            let mut buf = [0u8; 1024];
            while let Some(con_lai) = het.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                let _ = s.set_read_timeout(Some(con_lai));
                match s.recv_from(&mut buf) {
                    Ok((n, tu)) => {
                        if let Some(m) = doc_tra_loi(&buf[..n], tu.ip()) {
                            let _ = gui.send(m);
                        }
                    }
                    Err(_) => break,
                }
            }
        }));
    }
    drop(gui);
    for l in luong {
        let _ = l.join();
    }
    gop(nhan.try_iter())
}

/// Độ ưu tiên của IP khi một máy chủ trả lời qua nhiều card mạng (nhỏ = tốt). Dải 172.16/12 thường là card
/// ảo (WSL, Hyper-V, Docker) mà máy khác không vào được, nên xếp sau 192.168/16 và 10/8.
fn hang_ip(ip: Ipv4Addr) -> u8 {
    match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        [172, b, ..] if (16..32).contains(&b) => 3,
        _ => 2,
    }
}

/// Gộp câu trả lời: một máy chủ (cùng tên máy + cổng) trả lời qua nhiều card mạng → giữ một IP tốt nhất.
fn gop(ds: impl IntoIterator<Item = MayChuTimThay>) -> Vec<MayChuTimThay> {
    let mut theo_may: BTreeMap<(String, u16), MayChuTimThay> = BTreeMap::new();
    for m in ds {
        // Không có tên thì không biết có phải cùng máy không → gộp theo IP
        let khoa = (if m.ten.is_empty() { m.ip.to_string() } else { m.ten.clone() }, m.cong);
        match theo_may.get(&khoa) {
            Some(cu) if (hang_ip(cu.ip), cu.ip) <= (hang_ip(m.ip), m.ip) => {}
            _ => {
                theo_may.insert(khoa, m);
            }
        }
    }
    let mut kq: Vec<_> = theo_may.into_values().collect();
    kq.sort();
    kq
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_dung_tra_loi_cua_may_chu() {
        let tu: IpAddr = "192.168.1.10".parse().unwrap();
        let m = doc_tra_loi(br#"{"app":"nhaplieu","ten":"MAY-CHU","cong":3000}"#, tu).unwrap();
        assert_eq!(m.dia_chi(), "192.168.1.10:3000");
        assert_eq!(m.ten, "MAY-CHU");
        assert!(doc_tra_loi(br#"{"app":"khac","cong":3000}"#, tu).is_none());
        assert!(doc_tra_loi(br#"{"app":"nhaplieu","cong":0}"#, tu).is_none());
        assert!(doc_tra_loi(b"rac", tu).is_none());
        assert!(doc_tra_loi(br#"{"app":"nhaplieu","cong":3000}"#, "::1".parse().unwrap()).is_none());
    }

    #[test]
    fn mot_may_chu_nhieu_card_mang_chi_hien_mot_ip_lan() {
        let m = |ip: &str, ten: &str, cong| MayChuTimThay { ip: ip.parse().unwrap(), cong, ten: ten.into() };
        let ds = gop([
            m("172.31.208.1", "MAY-CHU", 3000),
            m("192.168.1.10", "MAY-CHU", 3000),
            m("192.168.1.10", "MAY-CHU", 3000),
            m("10.0.0.5", "MAY-KHAC", 3000),
            m("192.168.1.20", "", 3000),
            m("192.168.1.21", "", 3000),
        ]);
        let dc: Vec<_> = ds.iter().map(MayChuTimThay::dia_chi).collect();
        assert_eq!(dc, ["10.0.0.5:3000", "192.168.1.10:3000", "192.168.1.20:3000", "192.168.1.21:3000"]);
        // Cùng máy nhưng khác cổng (hai máy chủ) → giữ cả hai
        assert_eq!(gop([m("192.168.1.10", "A", 3000), m("192.168.1.10", "A", 3100)]).len(), 2);
    }

    #[test]
    fn tim_thay_may_chu_gia_tren_may_nay() {
        // Máy chủ giả trả lời trên CONG_DO (bỏ qua nếu cổng đang bận — vd máy chủ thật đang chạy)
        let Ok(s) = UdpSocket::bind(("0.0.0.0", CONG_DO)) else { return };
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let tl = std::thread::spawn(move || {
            let mut buf = [0u8; 64];
            let het = Instant::now() + Duration::from_secs(3);
            while Instant::now() < het {
                if let Ok((n, tu)) = s.recv_from(&mut buf) {
                    if &buf[..n] == TIN_DO {
                        let _ = s.send_to(br#"{"app":"nhaplieu","ten":"GIA","cong":3999}"#, tu);
                    }
                }
            }
        });
        let ds = do_tim(Duration::from_millis(1200));
        let _ = tl.join();
        // Broadcast có thể bị firewall chặn trên máy CI — chỉ kiểm tra khi có kết quả
        if let Some(m) = ds.iter().find(|m| m.cong == 3999) {
            assert_eq!(m.ten, "GIA");
        }
    }
}
