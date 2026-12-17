//! Đo giao diện Tách ở 1000 / 10 000 trang (chạy tay, `#[ignore]`, bản release):
//!
//! `cargo test --release hieu_nang_tach -- --ignored --nocapture --test-threads=1`
//!
//! Khung lưới (cuộn tự động), tính lại văn bản sau khi gán nhãn, mở hộp Xem lớn, ← →, thả chuột → ảnh đúng và RAM thêm
//! của hộp. Mẫu PDF 1000 trang do `kiem_thu_hieu_nang_tach::sinh_mau`.

use std::time::{Duration, Instant};

use eframe::egui;

use super::anh_da_sua::AnhSua;
use super::phong_to::PhongTo;
use crate::chung::cau_hinh::CauHinh;
use super::bang_trang::{BangTrang, Nhom, Sua, TrangMeta};
use super::phong_to::xoa_ghim::{trang_sang_man, CongCu, PhamVi};
use super::*;
use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
use crate::giao_dien::anh_nho::{AnhNho, KhoaAnh};

/// `n` trang, mỗi hồ sơ 100 trang; Index mỗi 10 trang, Trắng mỗi 25 trang.
fn bang_lon(n: usize) -> BangTrang {
    let trang: Vec<TrangMeta> = (0..n)
        .map(|i| {
            let (h, so) = ((i / 100) as u32, (i % 100) as u32 + 1);
            let nhan = if so % 25 == 0 { Nhan::Trang } else if so % 10 == 1 && so > 1 { Nhan::Index } else { Nhan::NoiDung };
            TrangMeta { ho_so: h, so, dung_luong: 150_000, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }
        })
        .collect();
    BangTrang::moi((0..n.div_ceil(100)).map(|h| format!("hs_{h:03}.pdf")).collect(), trang)
}

fn man_lon(n: usize) -> ManTach {
    let b = bang_lon(n);
    let ten: Vec<String> = (0..b.ho_so.len()).map(|h| format!("hs_{h:03}")).collect();
    let mut m = ManTach { bang: Some(b), ten_cot: ten.iter().map(|t| format!("{t}.pdf")).collect(), ten_hien: ten, ..Default::default() };
    m.cap_nhat_thu_tu();
    m.cap_nhat_ds_vb();
    m
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn thong_ke(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let tb = v.iter().sum::<f64>() / v.len().max(1) as f64;
    (tb, v[(v.len() as f64 * 0.95) as usize % v.len().max(1)], *v.last().unwrap_or(&0.0))
}

fn raw(rong: f32, cao: f32, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(rong, cao))), max_texture_side: Some(8192), events, ..Default::default() }
}

/// Resident set size của tiến trình (MB), 0 nếu không đọc được.
fn rss_mb() -> f64 {
    std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|s| s.trim().parse::<f64>().ok()).map_or(0.0, |kb| kb / 1024.0)
}

/// Cuộn tự động qua cả danh sách trong `so_khung` khung; trả (tb, p95, max) ms của mỗi khung (dựng + tessellate).
fn do_luoi(man: &mut ManTach, so_khung: usize, nhan_anh: bool) -> (f64, f64, f64) {
    let ctx = egui::Context::default();
    crate::giao_dien::chu_de::cai_giao_dien(&ctx);
    let cfg = CauHinh::default();
    let n = man.thu_tu.len();
    let mut dt = Vec::new();
    let mut hinh_cuoi = 0;
    for f in 0..so_khung {
        man.cuon_toi = Some(man.thu_tu[(f * n / so_khung).min(n - 1)]);
        let t0 = Instant::now();
        if nhan_anh {
            if let Some(a) = &mut man.anh {
                a.nhan_anh(&ctx);
            }
        }
        let mut viec = Vec::new();
        let mut ra = ctx.run_ui(raw(1400.0, 900.0, Vec::new()), |ui| man.luoi(ui, &cfg, &mut viec));
        ra.textures_delta.clear();
        hinh_cuoi = ra.shapes.len();
        let _ = ctx.tessellate(ra.shapes, ra.pixels_per_point);
        if let Some(a) = &mut man.anh {
            a.yeu_cau(std::mem::take(&mut man.yeu_cau_anh));
        }
        man.yeu_cau_anh.clear();
        dt.push(ms(t0.elapsed()));
        if nhan_anh {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    println!("  (khung cuối: {} ô đang vẽ, {hinh_cuoi} hình)", man.dang_xem.len());
    assert!(man.dang_xem.len() > 10, "lưới phải vẽ ô thật — đo trên khung rỗng không có nghĩa");
    thong_ke(dt)
}

#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn hieu_nang_tach_luoi_va_tinh_lai_van_ban() {
    for n in [1000usize, 10_000] {
        let mut man = man_lon(n);
        let (tb, p95, max) = do_luoi(&mut man, 600, false);
        println!("lưới {n} trang (cuộn 600 khung, chưa có ảnh): dựng+tessellate tb {tb:.2} ms · p95 {p95:.2} · max {max:.2}");
        // Tính lại văn bản + thứ tự lưới sau khi gán nhãn 1 trang (mỗi nhãn đổi → phien_ban tăng)
        let mut van_ban = Vec::new();
        let mut thu_tu = Vec::new();
        for i in 0..20 {
            let k = (i * 37 % n) as u32;
            man.bang.as_mut().unwrap().gan(Nhom::Loc(Loc::TatCa), &[k], &[k], if i % 2 == 0 { Nhan::Split } else { Nhan::NoiDung });
            let t0 = Instant::now();
            man.cap_nhat_thu_tu();
            thu_tu.push(ms(t0.elapsed()));
            let t0 = Instant::now();
            man.cap_nhat_ds_vb();
            van_ban.push(ms(t0.elapsed()));
        }
        let t0 = Instant::now();
        let _ = van_ban::tinh(man.bang.as_ref().unwrap());
        println!("  tính lại văn bản ({n} trang): van_ban::tinh {:.2} ms · cap_nhat_ds_vb tb/p95/max {:?} · cap_nhat_thu_tu {:?}", ms(t0.elapsed()), thong_ke(van_ban), thong_ke(thu_tu));
    }
}

#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn hieu_nang_tach_luoi_co_anh_that() {
    let ds = crate::kiem_thu_hieu_nang_tach::sinh_mau();
    let mut man = man_lon(1000);
    let ctx = egui::Context::default();
    man.anh = Some(AnhNho::moi(ds, 2, ctx));
    let (tb, p95, max) = do_luoi(&mut man, 600, true);
    println!("lưới 1000 trang có ảnh thật (2 luồng, cuộn 600 khung): tb {tb:.2} ms · p95 {p95:.2} · max {max:.2}");
}

struct Hop {
    ctx: egui::Context,
    cfg: CauHinh,
    man: ManTach,
}

impl Hop {
    fn moi() -> Self {
        let ds = crate::kiem_thu_hieu_nang_tach::sinh_mau();
        let mut man = man_lon(1000);
        let ctx = egui::Context::default();
        crate::giao_dien::chu_de::cai_giao_dien(&ctx);
        ctx.set_pixels_per_point(2.0);
        man.anh = Some(AnhNho::moi(ds.clone(), 2, ctx.clone()));
        man.anh_sua = Some(AnhSua::moi(ds, 2, ctx.clone()));
        Self { ctx, cfg: CauHinh { luu_nhan: crate::chung::cau_hinh::LuuNhan::BangTay, ..CauHinh::default() }, man }
    }

    /// 1 khung của hộp như `ManTach::ve` (nhận ảnh → vẽ hộp → gửi yêu cầu).
    fn khung(&mut self, events: Vec<egui::Event>) {
        if let Some(a) = &mut self.man.anh {
            a.nhan_anh(&self.ctx);
        }
        if let Some(a) = &mut self.man.anh_sua {
            a.nhan_anh(&self.ctx);
        }
        let (ctx, cfg, man) = (&self.ctx, &mut self.cfg, &mut self.man);
        let mut ra = ctx.run_ui(raw(1400.0, 900.0, events), |ui| man.hop_phong_to(&ui.ctx().clone(), cfg));
        ra.textures_delta.clear();
        let _ = ctx.tessellate(ra.shapes, ra.pixels_per_point);
        if let Some(a) = &mut self.man.anh {
            a.yeu_cau(std::mem::take(&mut self.man.yeu_cau_anh));
        }
        if let Some(a) = &mut self.man.anh_sua {
            a.gui_yeu_cau();
        }
    }

    fn trang(&self) -> u32 {
        self.man.phong_to.as_ref().and_then(|p| p.trang()).unwrap()
    }

    /// Ảnh bậc `bac` (hoặc cao hơn) của trang đang xem đã có (đúng bản đã sửa nếu trang có lần xoá).
    fn co_anh_dung(&mut self, bac: u8) -> bool {
        let k = self.trang();
        let b = self.man.bang.as_ref().unwrap();
        let ma = b.ma_xoa(k);
        if ma != 0 {
            let s = self.man.anh_sua.as_ref().unwrap();
            return (bac..5).any(|bb| s.co(&super::anh_da_sua::KhoaSua { trang: k, bac: bb, ma }));
        }
        let a = self.man.anh.as_ref().unwrap();
        (bac..5).any(|bb| a.co(&KhoaAnh { trang: k, bac: bb }))
    }

    /// Chạy khung tới khi ảnh đúng có hoặc hết `gioi_han`; trả ms.
    fn cho_anh(&mut self, bac: u8, gioi_han: Duration) -> f64 {
        let t0 = Instant::now();
        while !self.co_anh_dung(bac) && t0.elapsed() < gioi_han {
            self.khung(Vec::new());
            std::thread::sleep(Duration::from_millis(1));
        }
        ms(t0.elapsed())
    }

    fn man_cua(&self, p: (f32, f32)) -> egui::Pos2 {
        let (r, g) = self.man.xg.vung_anh.expect("đã vẽ ảnh lớn");
        trang_sang_man(p, r, g)
    }

    fn keo(&mut self, tu: (f32, f32), den: (f32, f32)) {
        let (a, b) = (self.man_cua(tu), self.man_cua(den));
        let nut = |p, pressed| vec![egui::Event::PointerMoved(p), egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
        self.khung(vec![egui::Event::PointerMoved(a)]);
        self.khung(nut(a, true));
        for i in 1..=4 {
            self.khung(vec![egui::Event::PointerMoved(a + (b - a) * (i as f32 / 4.0))]);
        }
        self.khung(nut(b, false));
    }

    fn phim(&mut self, key: egui::Key) {
        let m = egui::Modifiers::NONE;
        self.khung(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }]);
    }
}

/// Bậc ảnh lớn của hộp ở 1400 × 900 (ppp 2): ảnh cao ~700 pt → rộng ~495 pt = 990 px → bậc 3.
const BAC_HOP: u8 = 3;

#[test]
#[ignore = "đo hiệu năng, chạy tay ở bản release"]
fn hieu_nang_tach_hop_xem_lon() {
    let mut h = Hop::moi();
    let ram0 = rss_mb();
    // Mở hộp ở trang giữa một hồ sơ: ảnh tạm (bất kỳ bậc) và ảnh đúng bậc
    let ds = h.man.ds_cho_hop();
    h.man.phong_to = Some(PhongTo::moi(ds, 250));
    let t0 = Instant::now();
    let mut tam = None;
    while t0.elapsed() < Duration::from_secs(20) {
        h.khung(Vec::new());
        if tam.is_none() && h.man.xg.do_mo_ms.is_some() {
            tam = h.man.xg.do_mo_ms;
        }
        if h.co_anh_dung(BAC_HOP) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("mở hộp: ảnh tạm {:.0} ms · ảnh đúng bậc {BAC_HOP} {:.0} ms", tam.unwrap_or(-1.0), ms(t0.elapsed()));
    // ← → liên tiếp 100 trang, mỗi bước chờ 40 ms (đọc) rồi đo tới khi ảnh đúng hiện
    let mut dt = Vec::new();
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(40));
        h.khung(Vec::new());
        h.phim(egui::Key::ArrowRight);
        dt.push(h.cho_anh(BAC_HOP, Duration::from_secs(5)));
    }
    println!("→ 100 trang (chờ 40 ms giữa các bước): tới ảnh đúng tb/p95/max = {:?} ms", thong_ke(dt));
    // Rê nhanh (không chờ): đo độ trễ dồn
    let mut dt = Vec::new();
    for _ in 0..30 {
        h.phim(egui::Key::ArrowLeft);
        dt.push(h.cho_anh(BAC_HOP, Duration::from_secs(5)));
    }
    println!("← 30 trang liên tiếp (không chờ): tb/p95/max = {:?} ms", thong_ke(dt));
    // Thả chuột → ảnh đúng (nét bút rồi vùng chữ nhật)
    h.cho_anh(BAC_HOP, Duration::from_secs(5));
    h.man.xg.pham = PhamVi::TrangChon;
    let mut tha = Vec::new();
    for i in 0..20 {
        let d = 0.02 * i as f32;
        h.man.xg.tha_luc = None;
        h.man.xg.do_tha_in_ms = None;
        h.man.xg.cong_cu = if i % 2 == 0 { CongCu::But } else { CongCu::Xoa };
        h.keo((0.1 + d * 0.3, 0.1 + d * 0.2), (0.3 + d * 0.3, 0.12 + d * 0.2));
        let t0 = Instant::now();
        while h.man.xg.do_tha_in_ms.is_none() && t0.elapsed() < Duration::from_secs(10) {
            h.khung(Vec::new());
            std::thread::sleep(Duration::from_millis(1));
        }
        tha.push(f64::from(h.man.xg.do_tha_in_ms.unwrap_or(-1.0)));
        h.phim(egui::Key::ArrowRight);
        h.cho_anh(BAC_HOP, Duration::from_secs(5));
    }
    println!("thả chuột → ảnh đúng hiện: tb/p95/max = {:?} ms", thong_ke(tha));
    // Phủ tạm: thời gian dựng 1 khung hộp ngay sau khi thả (lớp phủ tạm vẽ cùng khung)
    let t0 = Instant::now();
    h.man.xg.cong_cu = CongCu::Xoa;
    h.keo((0.4, 0.4), (0.6, 0.5));
    h.khung(Vec::new());
    println!("khung ngay sau thả (vẽ lớp phủ tạm + dựng hộp): {:.1} ms (cả chuỗi kéo-thả {:.0} ms)", ms(t0.elapsed()) / 8.0, ms(t0.elapsed()));
    println!("RAM thêm sau khi dùng hộp: {:.0} MB (từ {:.0} → {:.0})", rss_mb() - ram0, ram0, rss_mb());
}
