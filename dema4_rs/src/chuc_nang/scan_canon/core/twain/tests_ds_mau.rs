//! Chạy `MayQuetTwain` thật (DSM thật, DLL thật, tiến trình con thật) với nguồn dữ liệu mẫu của TWAIN Working Group.
//! Chỉ chạy khi CI cài sẵn DSM + DS mẫu và đặt `SC_TWAIN_MAU=1`; máy dev và các lần chạy thường bỏ qua (`#[ignore]`).
//!
//! Tiến trình con là binary `dema4_saomai.exe` đã build, nằm cạnh `TWAINDSM.dll` do CI chép vào, vì file test không
//! có chế độ `--quet-twain`.

use std::path::PathBuf;
use std::time::Duration;

use super::tien_trinh_con::ThamSoTwain;
use super::{chay_liet_ke, CO_LIET_KE, CO_QUET_TWAIN};
use crate::chuc_nang::scan_canon::core::giao_thuc;
use crate::chuc_nang::scan_canon::core::may_quet::{chay_gom_dong, CauHinhQuet, LoiQuet, Mat, Mau, SuKienQuet, ThietBi};

fn dsm_mau_san_sang() -> bool {
    std::env::var("SC_TWAIN_MAU").is_ok_and(|v| v == "1")
}

/// Binary chính nằm ở thư mục profile (`release` hoặc `debug`), tổ tiên của file test; cách bố trí thư mục con của
/// cargo đổi theo phiên bản nên tìm theo tên thay vì đếm cấp.
fn binary_chinh() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let thu_muc = exe.ancestors().find(|d| d.file_name().is_some_and(|n| n == "release" || n == "debug")).unwrap_or_else(|| panic!("không thấy thư mục profile từ {}", exe.display()));
    let bin = thu_muc.join("dema4_saomai.exe");
    assert!(bin.is_file(), "chưa build binary chính: {}", bin.display());
    bin
}

fn liet_ke_mau() -> Vec<ThietBi> {
    let mut lenh = std::process::Command::new(binary_chinh());
    lenh.args([CO_QUET_TWAIN, CO_LIET_KE]);
    chay_liet_ke(lenh, Duration::from_secs(60)).expect("liệt kê DS mẫu")
}

#[test]
#[ignore = "cần DSM + DS mẫu TWAIN trên Windows (SC_TWAIN_MAU=1)"]
fn liet_ke_thay_ds_mau() {
    if !dsm_mau_san_sang() {
        return;
    }
    let ds = liet_ke_mau();
    eprintln!("DS thấy được: {ds:?}");
    assert!(!ds.is_empty(), "DSM không thấy DS nào; kiểm tra thư mục twain_64 của runner");
}

#[test]
#[ignore = "cần DSM + DS mẫu TWAIN trên Windows (SC_TWAIN_MAU=1)"]
fn quet_ds_mau_khong_giao_dien_ket_thuc_sach() {
    if !dsm_mau_san_sang() {
        return;
    }
    let thiet_bi = liet_ke_mau().into_iter().next().expect("có ít nhất một DS");
    let thu_muc = std::env::temp_dir().join(format!("dema4_twain_mau_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&thu_muc);
    std::fs::create_dir_all(&thu_muc).unwrap();
    let cau_hinh = CauHinhQuet { dpi: 150, mau: Mau::Mau, mat: Mat::MotMat, jpeg_q: 80, nghieng: false, tu_kho: false, trung_nap: false, kho_giay: Default::default() };
    let ts = ThamSoTwain { thiet_bi, cau_hinh, thu_muc: thu_muc.clone(), so_dau: 1 };
    let mut lenh = std::process::Command::new(binary_chinh());
    lenh.args([CO_QUET_TWAIN, &serde_json::to_string(&ts).unwrap()]);
    let dong = chay_gom_dong(lenh, Duration::from_secs(120), |d| matches!(giao_thuc::giai_ma(d), Some(SuKienQuet::Xong | SuKienQuet::Loi { .. }))).expect("tiến trình con chạy xong, không treo");
    let su_kien: Vec<SuKienQuet> = dong.iter().filter_map(|d| giao_thuc::giai_ma(d)).collect();
    eprintln!("sự kiện: {su_kien:?}");
    // DS mẫu của TWAIN Working Group không có truyền file JFIF (chỉ NATIVE / BMP...). App chỉ nhận JPEG từ driver
    // (máy Canon thật có), nên với DS mẫu kết quả đúng là báo lỗi rõ ràng này; DS nào có JFIF thì ra trang thật.
    let khong_co_jfif = su_kien.iter().any(|s| matches!(s, SuKienQuet::Loi { loi: LoiQuet::Khac(m) } if m.contains("JPEG (JFIF)")));
    if khong_co_jfif {
        eprintln!("DS mẫu không có JFIF: dừng ở bước chọn định dạng, tiến trình con thoát sạch");
        let _ = std::fs::remove_dir_all(&thu_muc);
        return;
    }
    assert!(!su_kien.iter().any(|s| matches!(s, SuKienQuet::Loi { .. })), "con báo lỗi: {su_kien:?}");
    assert!(matches!(su_kien.last(), Some(SuKienQuet::Xong)), "kết thúc phải có `xong`");
    let trang: Vec<&PathBuf> = su_kien.iter().filter_map(|s| if let SuKienQuet::Trang { duong_dan, .. } = s { Some(duong_dan) } else { None }).collect();
    assert!(!trang.is_empty(), "DS có JFIF thì phải trả ít nhất một trang");
    for t in trang {
        let byte = std::fs::read(t).unwrap_or_else(|e| panic!("đọc {}: {e}", t.display()));
        assert!(byte.len() > 100 && byte.starts_with(&[0xff, 0xd8]), "{} không phải JPEG", t.display());
    }
    let _ = std::fs::remove_dir_all(&thu_muc);
}
