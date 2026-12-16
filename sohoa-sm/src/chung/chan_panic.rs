//! Chặn panic của một việc trong lô (một file): lỗi bất ngờ trong thư viện PDF / ảnh / mã hoá chỉ thành lỗi của
//! việc đó, lô chạy tiếp các file còn lại. Hook panic (`nhat_ky_sap`) vẫn ghi nhật ký kèm backtrace như cũ.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// Nội dung thông báo của panic (`panic!("…")` / `unwrap` / `expect`).
pub fn chu_panic(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "không rõ".into())
}

/// Chạy `viec`; panic thì trả `Err("lỗi bất ngờ khi <khi>: <nội dung>")` thay vì làm đổ luồng / cả lô.
pub fn chay<T>(khi: &str, viec: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(viec)).unwrap_or_else(|p| Err(format!("lỗi bất ngờ khi {khi}: {}", chu_panic(&*p))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_thanh_loi_cua_viec_con_ket_qua_thuong_giu_nguyen() {
        assert_eq!(chay("xoá ghim", || Ok::<_, String>(3)), Ok(3));
        assert_eq!(chay("xoá ghim", || Err::<u8, _>("hỏng".to_string())), Err("hỏng".into()));
        let loi = chay::<u8>("xoá ghim", || panic!("trang lỗi")).unwrap_err();
        assert!(loi.contains("xoá ghim") && loi.contains("trang lỗi"), "{loi}");
        let loi = chay::<u8>("ký", || panic!("{}", String::from("động"))).unwrap_err();
        assert!(loi.contains("động"), "{loi}");
    }
}
