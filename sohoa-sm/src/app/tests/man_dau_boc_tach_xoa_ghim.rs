//! Màn đầu của Bóc tách và Xóa ghim: vào màn làm việc khi có đầu vào, dán đường dẫn đúng loại, nút ^ của Xóa ghim.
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

#[test]
fn man_dau_boc_tach_va_xoa_ghim_roi_vao_man_lam_viec_khi_co_dau_vao() {
    let d = thu_muc_co_pdf("vao");
    for man in [Man::BocTach, Man::XoaGhim] {
        let mut h = harness_chinh(man);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        h.get_by_role_and_label(egui::accesskit::Role::Link, "Trang chủ");
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
        let ctx = h.ctx.clone();
        let mo = match man {
            Man::BocTach => h.state_mut().boc_tach.mo_duong_dan(d.clone(), &ctx),
            _ => h.state_mut().xoa_ghim.mo_duong_dan(d.clone()),
        };
        assert!(mo);
        cho_quet(&mut h);
        h.run_steps(2);
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "{man:?}: có đầu vào thì bỏ màn đầu");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn xoa_het_o_duong_dan_o_man_lam_viec_boc_tach_khong_ve_man_dau() {
    let d = thu_muc_rong("xoa_o");
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    let ctx = h.ctx.clone();
    h.state_mut().boc_tach.mo_duong_dan(d.clone(), &ctx);
    cho_quet(&mut h);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none());
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.key_press(egui::Key::Backspace);
    h.run_steps(3);
    assert!(h.state().boc_tach.thu_muc.is_empty(), "ô đã xoá hết chữ");
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "đang gõ trong ô thì không về màn đầu");
    assert!(h.get_all_by_role(egui::accesskit::Role::TextInput).next().is_some(), "ô đường dẫn vẫn còn");
    // Gõ đường dẫn khác rồi Enter → mở đường dẫn mới
    let moi = thu_muc_co_pdf("xoa_o_moi");
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().type_text(&moi.display().to_string());
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    cho_quet(&mut h);
    assert_eq!(h.state().boc_tach.files.len(), 1, "mở thư mục mới");
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&moi);
}

#[test]
fn dan_duong_dan_o_man_dau_boc_tach_va_xoa_ghim_mo_dung_loai() {
    let d = thu_muc_co_pdf("dan");
    let pdf = d.join("a.pdf");
    // Bóc tách chỉ nhận thư mục: file PDF → không mở, có báo
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    h.event(egui::Event::Paste(pdf.display().to_string()));
    h.run_steps(3);
    assert!(h.state().boc_tach.thu_muc.is_empty());
    h.get_by_label_contains("Không phải thư mục có trên máy");
    h.event(egui::Event::Paste(format!("\"{}\"", d.display())));
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.thu_muc, d.display().to_string(), "thư mục trong ngoặc kép vẫn nhận");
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
