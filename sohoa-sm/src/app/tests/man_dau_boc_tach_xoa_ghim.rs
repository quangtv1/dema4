//! Màn đầu của Xóa ghim (vào màn làm việc khi có đầu vào, dán đường dẫn đúng loại, nút ^) và đầu vào của Bóc tách (luôn ở
//! màn làm việc: mở thư mục, bỏ nguồn, kéo thả).
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;

use super::*;

fn thu_muc_co_pdf(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_md_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&d.join("a.pdf"), 1);
    d
}

fn thu_muc_rong(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_md_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Chạy tới khi lượt quét thư mục Bóc tách xong.
pub(super) fn cho_quet(h: &mut egui_kittest::Harness<'_, UngDungChinh>) {
    let bat_dau = Instant::now();
    loop {
        h.run_steps(2);
        if !h.state().boc_tach.dang_quet() {
            return;
        }
        assert!(bat_dau.elapsed() < Duration::from_secs(5), "quét thư mục không xong");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Xóa ghim có màn đầu ("Gần đây") và rời nó khi có đầu vào. Bóc tách không còn màn đầu: luôn là màn làm việc, mở thư mục
/// thì nạp danh sách file vào ô Nguồn.
#[test]
fn man_dau_boc_tach_va_xoa_ghim_roi_vao_man_lam_viec_khi_co_dau_vao() {
    use egui::accesskit::Role;
    let d = thu_muc_co_pdf("vao");
    // Xóa ghim: màn đầu rồi vào màn làm việc
    let mut h = harness_chinh(Man::XoaGhim);
    h.run();
    h.get_by_role_and_label(Role::Label, "Gần đây");
    h.get_by_role_and_label(Role::Link, "Trang chủ");
    h.get_by_role_and_label(Role::Label, "Hướng dẫn");
    assert!(h.state_mut().xoa_ghim.mo_duong_dan(d.clone()));
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Label, "Gần đây").is_none(), "XoaGhim: có đầu vào thì bỏ màn đầu");
    // Bóc tách: không có màn đầu, chưa có thư mục thì nhắc sửa profile
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    assert!(h.query_by_role_and_label(Role::Link, "Trang chủ").is_none(), "BocTach: không có màn đầu riêng");
    for nhan in ["Chọn mô hình", "Thư mục PDF", "Sửa profile"] {
        assert!(h.query_all_by_label(nhan).next().is_some(), "BocTach: thiếu {nhan}");
    }
    let ctx = h.ctx.clone();
    assert!(h.state_mut().boc_tach.mo_duong_dan(d.clone(), &ctx));
    cho_quet(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.files.len(), 1, "BocTach: mở thư mục thì nạp file");
    assert!(h.query_by_role_and_label(Role::Link, "Trang chủ").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Sửa profile").is_none(), "có nguồn thì hết nhắc sửa profile");
    let _ = std::fs::remove_dir_all(&d);
}

/// Bóc tách: bấm "Bỏ nguồn để chọn lại" bỏ thư mục đang mở nhưng vẫn ở màn làm việc (không về màn đầu); mở thư mục khác thì
/// nạp lại bình thường.
#[test]
fn bo_nguon_o_man_lam_viec_boc_tach_khong_ve_man_dau_va_mo_lai_duoc() {
    use egui::accesskit::Role;
    let d = thu_muc_rong("xoa_o");
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    let ctx = h.ctx.clone();
    h.state_mut().boc_tach.mo_duong_dan(d.clone(), &ctx);
    cho_quet(&mut h);
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::Link, "Trang chủ").is_none());
    assert_eq!(h.state().boc_tach.thu_muc, d.display().to_string(), "thư mục đã mở");
    h.get_by_role_and_label(Role::Button, "Bỏ nguồn để chọn lại").click();
    h.run_steps(4);
    assert!(h.state().boc_tach.thu_muc.is_empty(), "bỏ nguồn thì không còn thư mục");
    assert!(h.query_by_role_and_label(Role::Link, "Trang chủ").is_none(), "bỏ nguồn không về màn đầu");
    assert!(h.query_by_role_and_label(Role::Button, "Sửa profile").is_some(), "chưa có nguồn thì nhắc sửa profile");
    // Mở thư mục khác → mở thư mục mới
    let moi = thu_muc_co_pdf("xoa_o_moi");
    let ctx = h.ctx.clone();
    assert!(h.state_mut().boc_tach.mo_duong_dan(moi.clone(), &ctx));
    cho_quet(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.files.len(), 1, "mở thư mục mới");
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&moi);
}

/// File / thư mục kéo thả vào cửa sổ (chỉ cần đường dẫn).
#[derive(Debug)]
struct FileTha(PathBuf);

impl egui::DroppedFile for FileTha {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Bóc tách nhận thư mục kéo thả khi chưa có thư mục (file PDF thì bỏ qua) và không còn nhận Ctrl+V; Xóa ghim vẫn nhận
/// đường dẫn dán, kể cả trong ngoặc kép, và mở đúng file PDF.
#[test]
fn tha_thu_muc_o_boc_tach_va_dan_duong_dan_o_xoa_ghim_mo_dung_loai() {
    let d = thu_muc_co_pdf("dan");
    let pdf = d.join("a.pdf");
    let tha = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, p: &std::path::Path| {
        h.input_mut().dropped_files.push(std::sync::Arc::new(FileTha(p.to_path_buf())));
        h.run_steps(2);
    };
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    tha(&mut h, &pdf);
    cho_quet(&mut h);
    assert!(h.state().boc_tach.thu_muc.is_empty() && h.state().boc_tach.files.is_empty(), "file PDF không phải thư mục: không mở");
    // Dán đường dẫn không mở gì ở Bóc tách
    h.event(egui::Event::Paste(d.display().to_string()));
    h.run_steps(3);
    assert!(h.state().boc_tach.thu_muc.is_empty(), "Bóc tách không nhận Ctrl+V đường dẫn");
    tha(&mut h, &d);
    cho_quet(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.thu_muc, d.display().to_string(), "thả thư mục thì mở");
    assert_eq!(h.state().boc_tach.files.len(), 1);
    // Xóa ghim nhận cả file PDF: mở đúng file
    let mut h = harness_chinh(Man::XoaGhim);
    h.run();
    h.event(egui::Event::Paste(format!("\"{}\"", pdf.display())));
    h.run_steps(3);
    assert!(h.state().xoa_ghim.dang_mo(), "dán PDF → mở");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nut_thu_gon_cong_cu_xoa_ghim_an_khi_chua_mo() {
    let d = thu_muc_co_pdf("nut_gon");
    let mut h = harness_chinh(Man::XoaGhim);
    h.run();
    assert!(h.query_by_label("Thu gọn / mở thanh công cụ").is_none(), "chưa mở gì thì không có nút ^");
    h.state_mut().xoa_ghim.mo_thu_muc(d.clone());
    h.run_steps(3);
    h.get_by_label("Thu gọn / mở thanh công cụ");
    h.state_mut().xoa_ghim.dong();
    h.run_steps(3);
    assert!(h.query_by_label("Thu gọn / mở thanh công cụ").is_none(), "đóng thư mục thì ẩn lại");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Mở thư mục");
    let _ = std::fs::remove_dir_all(&d);
}
