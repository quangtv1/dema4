//! Nhịp "app đang mở": mỗi 5 phút báo trạm nhịp một lần để bảng theo dõi tô chấm xanh cho máy này; lúc tắt app báo
//! thêm một tin để chấm chuyển xám ngay. Gửi tới cùng web app với trạm license (hành động `nhip`, `apps-script/nhip.gs`)
//! nhưng trạm xử lý ngoài khoá và chỉ ghi tab `nhip`; mọi lỗi ở đây đều bỏ qua im lặng, không ảnh hưởng tới việc đếm
//! lượt hay chặn chức năng. Trạm bản cũ chưa biết `nhip` thì từ chối, không ghi gì.

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;

use crate::chung::tram::URL_TRAM;

/// Trạm coi máy là đã tắt khi im quá 11 phút (2 nhịp): đổi chu kỳ thì đổi cả `NHIP.PHUT_CON_SONG` trong `apps-script/nhip.gs`.
const CHU_KY: Duration = Duration::from_secs(300);
const CHO_NHIP: Duration = Duration::from_secs(15);
/// Tin "đã tắt" gửi lúc đóng cửa sổ: chờ ngắn để không giữ app lại khi mất mạng.
const CHO_TAT: Duration = Duration::from_secs(3);
/// Lúc đóng app chờ báo tắt tối đa chừng này.
const CHO_DONG: Duration = Duration::from_millis(500);

static MAY: OnceLock<(String, String)> = OnceLock::new();

/// Bắt đầu gửi nhịp ở luồng nền (gọi 1 lần lúc mở app). Nhịp đầu gửi ngay để chấm xanh lên liền.
pub fn bat_dau(ma: &str, ten: &str) {
    if URL_TRAM.is_empty() || MAY.set((ma.to_owned(), ten.to_owned())).is_err() {
        return;
    }
    std::thread::spawn(|| loop {
        gui(false, CHO_NHIP);
        // Lệch ngẫu nhiên tới 30 s để các máy mở app cùng giờ không dồn nhịp vào cùng một giây
        std::thread::sleep(CHU_KY + Duration::from_millis(lech_ms()));
    });
}

/// Báo trạm app đang tắt (gọi lúc đóng cửa sổ; app bị tắt ngang thì trạm tự coi là tắt sau 2 nhịp im). Gửi ở luồng
/// riêng, chỉ chờ tối đa `CHO_DONG`: trạm trả lời chậm thì đóng app luôn (không treo cửa sổ lúc tắt).
pub fn bao_tat() {
    if MAY.get().is_some() {
        let (xong, cho) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            gui(true, CHO_TAT);
            let _ = xong.send(());
        });
        let _ = cho.recv_timeout(CHO_DONG);
    }
}

fn lech_ms() -> u64 {
    let mut b = [0u8; 2];
    let _ = getrandom::getrandom(&mut b);
    u64::from(u16::from_le_bytes(b)) % 30_000
}

fn gui(tat: bool, cho: Duration) {
    let Some((ma, ten)) = MAY.get() else { return };
    let than = json!({ "hanh_dong": "nhip", "ma_may": ma, "ten": ten, "phien_ban": env!("CARGO_PKG_VERSION"), "tat": tat });
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(cho)).http_status_as_error(false).build().into();
    let _ = agent.post(URL_TRAM).header("Content-Type", "application/json").send(than.to_string());
}
