//! Chuyển mục bí mật (Keychain) từ tên service cũ — trước khi ứng dụng đổi tên thành sohoa-sm — sang tên mới, ngay lúc đọc.

/// Đọc theo tên mới; không có thì đọc theo tên cũ, ghi lại theo tên mới và chỉ khi ghi được mới xoá mục cũ
/// (ghi lỗi → giữ mục cũ, lần sau thử lại). Trả giá trị tìm được ở chỗ nào cũng được.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(crate) fn doc_roi_chuyen<T>(moi: impl FnOnce() -> Option<T>, cu: impl FnOnce() -> Option<T>, ghi_moi: impl FnOnce(&T) -> bool, xoa_cu: impl FnOnce()) -> Option<T> {
    if let Some(v) = moi() {
        return Some(v);
    }
    let v = cu()?;
    if ghi_moi(&v) {
        xoa_cu();
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn co_ten_moi_thi_khong_dong_toi_ten_cu() {
        let da_goi_cu = Cell::new(false);
        let kq = doc_roi_chuyen(|| Some(1), || { da_goi_cu.set(true); Some(2) }, |_| true, || {});
        assert_eq!(kq, Some(1));
        assert!(!da_goi_cu.get());
    }

    #[test]
    fn chi_co_ten_cu_thi_ghi_sang_ten_moi_roi_xoa_cu() {
        let ghi = RefCell::new(None);
        let xoa = Cell::new(false);
        let kq = doc_roi_chuyen(|| None, || Some("pin".to_string()), |v| { *ghi.borrow_mut() = Some(v.clone()); true }, || xoa.set(true));
        assert_eq!(kq.as_deref(), Some("pin"));
        assert_eq!(ghi.borrow().as_deref(), Some("pin"));
        assert!(xoa.get());
    }

    #[test]
    fn ghi_ten_moi_loi_thi_giu_muc_cu_nhung_van_tra_gia_tri() {
        let xoa = Cell::new(false);
        let kq = doc_roi_chuyen(|| None, || Some(7), |_| false, || xoa.set(true));
        assert_eq!(kq, Some(7));
        assert!(!xoa.get(), "chưa ghi được chỗ mới thì không xoá chỗ cũ");
    }

    #[test]
    fn khong_co_o_dau_ca() {
        assert_eq!(doc_roi_chuyen::<u8>(|| None, || None, |_| true, || {}), None);
    }
}
