//! Đo hiệu năng module Tách ở quy mô 1000 trang (chạy tay, `#[ignore]`, bản release):
//!
//! `cargo test --release hieu_nang_tach -- --ignored --nocapture --test-threads=1`
//!
//! Mẫu tổng hợp: 10 PDF × 100 trang A4 300 dpi (JPEG màu 4:2:0, 2480 × 3508) ghi vào `~/.cache/sohoa-sm-out/mau-1000`
//! (tạo 1 lần, lần sau dùng lại). Phần đo giao diện (khung lưới, hộp Xem lớn, tính lại văn bản) ở
//! `chuc_nang/tach_van_ban/gui/tests_hieu_nang.rs`, dùng cùng thư mục mẫu.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use jpeg_encoder::SamplingFactor;
use mupdf::pdf::PdfDocument;

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::core::tach::{tach_thu_muc_voi, HoSoTach, TuyChonTach, MAU_TEN_MAC_DINH};
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{tao_trang_xem_truoc, HinhXoa, LanXoa, LocTrang, TapTrang};
use crate::chung::cau_hinh::CauHinhNen;
use crate::chung::pdf::pdf_mau::{jpeg_rgb, TaoPdf};
use crate::giao_dien::anh_nho::{render, BE_NGANG};

pub(crate) const SO_FILE: usize = 10;
pub(crate) const TRANG_MOI_FILE: usize = 100;

/// Thư mục mẫu 1000 trang.
pub(crate) fn thu_muc_mau() -> PathBuf {
    let goc = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    goc.join(".cache").join("sohoa-sm-out").join("mau-1000")
}

/// Sinh (nếu chưa có) 10 PDF × 100 trang scan A4 300 dpi; trả đường dẫn các file.
pub(crate) fn sinh_mau() -> Vec<PathBuf> {
    let d = thu_muc_mau();
    std::fs::create_dir_all(&d).expect("tạo thư mục mẫu");
    let ds: Vec<PathBuf> = (0..SO_FILE).map(|i| d.join(format!("hs_{i:02}.pdf"))).collect();
    if ds.iter().all(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 1_000_000)) {
        return ds;
    }
    let (rong, cao) = (2480u32, 3508u32);
    let jpeg = jpeg_rgb(rong, cao, &[(200, 300, 554, 654), (1500, 2000, 1800, 2300)], 75, SamplingFactor::F_2_2);
    for p in &ds {
        let mut t = TaoPdf::moi();
        let cha = t.cap();
        let mut trang = Vec::new();
        for _ in 0..TRANG_MOI_FILE {
            let anh = t.luong(&format!("/Type /XObject /Subtype /Image /Width {rong} /Height {cao} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"), &jpeg);
            let nd = t.luong("", b"q 595 0 0 842 0 0 cm /Im0 Do Q");
            trang.push(t.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
        }
        std::fs::write(p, t.ket_thuc(cha, &trang, "")).expect("ghi mẫu");
    }
    ds
}

/// Lần xoá vùng chữ nhật phủ vết đầu tiên cho `so_trang` trang.
pub(crate) fn lan_xoa_mau(so_trang: u32) -> LanXoa {
    LanXoa { hinh: HinhXoa::chu_nhat(0.07, 0.07, 0.16, 0.1), trang: TapTrang::moi(1..=so_trang, LocTrang::Moi), chan: Vec::new(), ai: false, nen_trang: false }
}

fn ho_so(p: &Path) -> HoSoTach {
    // Index mỗi 10 trang → mỗi hồ sơ ~10 văn bản
    let nhan: BTreeMap<usize, Nhan> = (1..=TRANG_MOI_FILE).filter(|t| t % 10 == 1 && *t > 1).map(|t| (t, Nhan::Index)).collect();
    HoSoTach { pdf: p.to_path_buf(), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }
}

fn do_xuat(ten: &str, ds: &[PathBuf], tc: &TuyChonTach) -> f64 {
    let ra = std::env::temp_dir().join(format!("dema4_hn_ra_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ra);
    let hs: Vec<HoSoTach> = ds.iter().map(|p| ho_so(p)).collect();
    let t0 = Instant::now();
    let kq = tach_thu_muc_voi(&thu_muc_mau(), &ra, &hs, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, tc).expect("tách");
    let giay = t0.elapsed().as_secs_f64();
    assert!(kq.loi.is_empty(), "{:?}", kq.loi);
    let (mut kb_ra, mut so_vb) = (0u64, 0usize);
    for d in &kq.dong {
        kb_ra += std::fs::metadata(&d.file_ra).map_or(0, |m| m.len() / 1024);
        so_vb += 1;
    }
    println!("xuất 1000 trang · {ten}: {giay:.2} s ({:.0} trang/s), {so_vb} văn bản, {kb_ra} KB ra, {} cảnh báo", ds.len() as f64 * TRANG_MOI_FILE as f64 / giay, kq.canh_bao.len());
    let _ = std::fs::remove_dir_all(&ra);
    giay
}

/// Xuất 1000 trang: không xoá / có xoá (cả 1000 trang) / nén Mức 1 / xoá + nén Mức 1.
#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn hieu_nang_tach_xuat_1000_trang() {
    let ds = sinh_mau();
    let xoa: Vec<Vec<LanXoa>> = ds.iter().map(|_| vec![lan_xoa_mau(TRANG_MOI_FILE as u32)]).collect();
    // Khởi động (nạp thư viện, cache đĩa) để lần đo đầu không chịu chi phí lạnh
    let _ = do_xuat("khởi động", &ds[..1], &TuyChonTach::default());
    let khong = do_xuat("không xoá", &ds, &TuyChonTach::default());
    let nen = do_xuat("nén Mức 1", &ds, &TuyChonTach { nen: CauHinhNen::default(), ..Default::default() });
    let co_xoa = do_xuat("có xoá 1000 trang", &ds, &TuyChonTach { xoa_ghim: xoa.clone(), ..Default::default() });
    let xoa_nen = do_xuat("có xoá + nén Mức 1", &ds, &TuyChonTach { xoa_ghim: xoa, nen: CauHinhNen::default(), ..Default::default() });
    println!("tóm tắt: không xoá {khong:.1} s · nén {nen:.1} s · có xoá {co_xoa:.1} s · xoá+nén {xoa_nen:.1} s");
}

/// Lõi của "thả chuột → ảnh đúng": dựng trang đã sửa + render ở các bậc ảnh của hộp (1 trang A4 300 dpi).
#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn hieu_nang_tach_thanh_phan_mot_trang() {
    let ds = sinh_mau();
    let src = PdfDocument::open(ds[0].to_str().unwrap()).unwrap();
    let lan = vec![lan_xoa_mau(TRANG_MOI_FILE as u32)];
    let tb = |f: &mut dyn FnMut()| {
        f();
        let t0 = Instant::now();
        for _ in 0..5 {
            f();
        }
        t0.elapsed().as_secs_f64() * 1000.0 / 5.0
    };
    let sua = tb(&mut || {
        let _ = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::sua_trang(&src, 7, &lan).unwrap();
    });
    println!("sua_trang 1 trang: {sua:.0} ms");
    let (tam, _) = tao_trang_xem_truoc(&src, 7, 0, &lan).unwrap();
    for (bac, &rong) in BE_NGANG.iter().enumerate() {
        let r = tb(&mut || {
            let _ = render(&tam, 1, rong).unwrap();
        });
        println!("render trang tạm bậc {bac} ({rong} px): {r:.0} ms");
    }
    for bac in [1usize, 3, 4] {
        let tong = tb(&mut || {
            let (t, _) = tao_trang_xem_truoc(&src, 7, 0, &lan).unwrap();
            let _ = render(&t, 1, BE_NGANG[bac]).unwrap();
        });
        println!("thả → ảnh đúng (sửa + ghép + render) bậc {bac}: {tong:.0} ms");
    }
    let goc = tb(&mut || {
        let src2 = PdfDocument::open(ds[0].to_str().unwrap()).unwrap();
        let _ = render(&src2, 7, BE_NGANG[3]).unwrap();
    });
    println!("(đối chiếu) mở file + render trang gốc bậc 3: {goc:.0} ms");
}
