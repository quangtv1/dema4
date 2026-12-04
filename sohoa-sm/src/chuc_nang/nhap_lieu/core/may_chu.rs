//! Máy chủ Nhaplieu.com mà khung web mở: bản online (v2.nhaplieu.com) hoặc máy chủ nội bộ trong mạng LAN — bản
//! Nhập liệu Sao Mai tự chạy trên một máy của đơn vị (backend phục vụ luôn giao diện ở `http://<IP>:<cổng>/`).
//! Lựa chọn nhớ trong file JSON ở thư mục dữ liệu app.

use std::path::PathBuf;
use std::time::Duration;

use super::TRANG_DAU;

const TEN_FILE: &str = "nhap_lieu.json";
/// Chờ tối đa khi kiểm tra kết nối máy chủ nội bộ.
const CHO_KIEM_TRA: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct CaiDat {
    /// Rỗng = bản online; khác rỗng = gốc máy chủ nội bộ đã chuẩn hoá, vd `http://192.168.1.10:3000`.
    pub may_chu: String,
    /// Máy này làm máy chủ (chạy gói máy chủ Nhập liệu trong lúc app mở) — khung web mở `http://127.0.0.1:<cổng>/`.
    pub lam_may_chu: bool,
}

impl CaiDat {
    fn duong_dan() -> PathBuf {
        crate::chung::du_lieu_an::goc_du_lieu().join("nhap_lieu").join(TEN_FILE)
    }

    pub(crate) fn doc() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        std::fs::read(Self::duong_dan()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub(crate) fn ghi(&self) {
        if cfg!(test) {
            return;
        }
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let _ = crate::chung::ghi_file::ghi_an_toan(&Self::duong_dan(), b);
        }
    }

    pub(crate) fn la_noi_bo(&self) -> bool {
        !self.lam_may_chu && !self.may_chu.trim().is_empty()
    }

    /// Trang mở đầu của khung web. `cong_may_nay`: cổng web khi máy này làm máy chủ.
    pub(crate) fn trang_dau(&self, cong_may_nay: u16) -> String {
        if self.lam_may_chu {
            format!("http://127.0.0.1:{cong_may_nay}/")
        } else if self.la_noi_bo() {
            chuan_hoa(&self.may_chu).map(|g| format!("{g}/")).unwrap_or_else(|_| TRANG_DAU.into())
        } else {
            TRANG_DAU.into()
        }
    }

    /// Nhãn ngắn trên thanh công cụ: "Online" hoặc `192.168.1.10:3000`.
    pub(crate) fn nhan(&self) -> String {
        if self.lam_may_chu {
            return "Máy này".into();
        }
        if !self.la_noi_bo() {
            return "Online".into();
        }
        let g = chuan_hoa(&self.may_chu).unwrap_or_else(|_| self.may_chu.clone());
        g.trim_start_matches("http://").trim_start_matches("https://").to_string()
    }
}

/// Chuẩn hoá địa chỉ người dùng gõ (`192.168.1.10:3000`, `http://may-chu:3000/admin`…) về gốc
/// `http(s)://host[:cổng]`, không có `/` cuối. Không có giao thức thì coi là `http://`.
pub(crate) fn chuan_hoa(nhap: &str) -> Result<String, String> {
    let s = nhap.trim();
    if s.is_empty() {
        return Err("Nhập địa chỉ máy chủ, ví dụ 192.168.1.10:3000".into());
    }
    if s.chars().any(char::is_whitespace) {
        return Err("Địa chỉ không được có khoảng trắng".into());
    }
    let day_du = if s.contains("://") { s.to_string() } else { format!("http://{s}") };
    let u = url::Url::parse(&day_du).map_err(|_| format!("Địa chỉ không hợp lệ: {s}"))?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err("Chỉ dùng địa chỉ http:// hoặc https://".into());
    }
    if u.host_str().is_none_or(str::is_empty) {
        return Err(format!("Thiếu tên máy hoặc IP: {s}"));
    }
    Ok(u.origin().ascii_serialization())
}

/// Gọi `<gốc>/api/health` của máy chủ (không cần đăng nhập). Ok khi máy chủ trả 200.
pub(crate) fn kiem_tra(goc: &str) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(CHO_KIEM_TRA)).http_status_as_error(false).build().into();
    match agent.get(format!("{goc}/api/health")).call() {
        Ok(r) if r.status().as_u16() == 200 => Ok(()),
        Ok(r) if r.status().as_u16() == 503 => Err("Máy chủ đang chạy nhưng chưa sẵn sàng (cơ sở dữ liệu hoặc dịch vụ AI đang lỗi)".into()),
        Ok(r) =>Err(format!("Máy chủ trả mã {} — có thể không phải máy chủ Nhập liệu Sao Mai", r.status().as_u16())),
        Err(e) => Err(format!("Không kết nối được: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chuan_hoa_dia_chi() {
        assert_eq!(chuan_hoa("192.168.1.10:3000").unwrap(), "http://192.168.1.10:3000");
        assert_eq!(chuan_hoa("  http://may-chu:3000/admin/project  ").unwrap(), "http://may-chu:3000");
        assert_eq!(chuan_hoa("https://nhaplieu.noibo.vn/").unwrap(), "https://nhaplieu.noibo.vn");
        assert_eq!(chuan_hoa("192.168.1.10").unwrap(), "http://192.168.1.10");
        assert!(chuan_hoa("").is_err());
        assert!(chuan_hoa("192.168.1 .10").is_err());
        assert!(chuan_hoa("ftp://may-chu").is_err());
        assert!(chuan_hoa("http://").is_err());
    }

    #[test]
    fn trang_dau_theo_lua_chon() {
        let online = CaiDat::default();
        assert_eq!(online.trang_dau(3000), TRANG_DAU);
        assert_eq!(online.nhan(), "Online");
        let lan = CaiDat { may_chu: "http://192.168.1.10:3000".into(), lam_may_chu: false };
        assert_eq!(lan.trang_dau(3000), "http://192.168.1.10:3000/");
        assert_eq!(lan.nhan(), "192.168.1.10:3000");
        let may_nay = CaiDat { may_chu: "http://192.168.1.10:3000".into(), lam_may_chu: true };
        assert_eq!(may_nay.trang_dau(3100), "http://127.0.0.1:3100/");
        assert_eq!(may_nay.nhan(), "Máy này");
        assert!(!may_nay.la_noi_bo());
    }

    #[test]
    fn kiem_tra_may_chu_khong_chay_thi_bao_loi() {
        // Cổng 9 (discard) trên máy này gần như chắc chắn không mở → lỗi kết nối, không treo quá thời gian chờ.
        assert!(kiem_tra("http://127.0.0.1:9").is_err());
    }
}
