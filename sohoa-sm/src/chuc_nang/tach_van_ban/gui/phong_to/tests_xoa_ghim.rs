//! Kiểm thử nhóm Xóa ghim trong hộp Xem lớn: kéo thả bằng chuột thật (sự kiện egui) → lần xoá, phạm vi, vùng bảo vệ,
//! hoàn tác, phím, toạ độ trên trang xoay.

use super::super::bang_trang::{BangTrang, Nhom, Sua, TrangMeta};
use super::xoa_ghim::{trang_sang_man, CongCu, PhamVi};
use super::*;
use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, LanXoa, LocTrang};
use crate::giao_dien::bo_chon::PhimPhu;

fn bang(so_trang: &[u32]) -> BangTrang {
    let mut trang = Vec::new();
    for (h, &n) in so_trang.iter().enumerate() {
        for so in 1..=n {
            trang.push(TrangMeta { ho_so: h as u32, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() });
        }
    }
    BangTrang::moi((0..so_trang.len()).map(|h| format!("h{h}.pdf")).collect(), trang)
}

struct Th {
    ctx: egui::Context,
    cfg: CauHinh,
    man: ManTach,
}

impl Th {
    fn moi(so_trang: &[u32], k: u32) -> Self {
        let ten: Vec<String> = (0..so_trang.len()).map(|h| format!("h{h}")).collect();
        let man = ManTach { bang: Some(bang(so_trang)), ten_hien: ten, tab: Tab::HoSo, loc: Loc::TatCa, loc_menu: Loc::TatCa, ..Default::default() };
        let mut t = Self { ctx: egui::Context::default(), cfg: CauHinh { luu_nhan: LuuNhan::BangTay, ..CauHinh::default() }, man };
        t.man.cap_nhat_thu_tu();
        t.man.cap_nhat_ds_vb();
        let ds = t.man.ds_cho_hop();
        t.man.phong_to = Some(PhongTo::moi(ds, k));
        for _ in 0..4 {
            t.chay(Vec::new());
        }
        t
    }

    fn chay(&mut self, events: Vec<egui::Event>) {
        let raw = egui::RawInput { events, ..Default::default() };
        let (ctx, cfg, man) = (&self.ctx, &mut self.cfg, &mut self.man);
        let mut ra = ctx.run_ui(raw, |ui| man.hop_phong_to(&ui.ctx().clone(), cfg));
        ra.textures_delta.clear();
        self.man.cap_nhat_thu_tu();
        self.man.cap_nhat_ds_vb();
    }

    fn phim(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        self.chay(vec![
            egui::Event::ModifiersChanged(modifiers),
            egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers },
        ]);
    }

    fn nut(&mut self, p: egui::Pos2, pressed: bool) {
        self.chay(vec![egui::Event::PointerMoved(p), egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
    }

    /// Điểm màn của toạ độ tỉ lệ trang (theo khung ảnh + góc xoay khung trước).
    fn man_cua(&self, p: (f32, f32)) -> egui::Pos2 {
        let (r, g) = self.man.xg.vung_anh.expect("đã vẽ ảnh lớn");
        trang_sang_man(p, r, g)
    }

    /// Kéo chuột trái từ `tu` tới `den` (toạ độ tỉ lệ trang), qua vài điểm giữa.
    fn keo(&mut self, tu: (f32, f32), den: (f32, f32)) {
        let (a, b) = (self.man_cua(tu), self.man_cua(den));
        self.chay(vec![egui::Event::PointerMoved(a)]);
        self.nut(a, true);
        for i in 1..=4 {
            let p = a + (b - a) * (i as f32 / 4.0);
            self.chay(vec![egui::Event::PointerMoved(p)]);
        }
        self.nut(b, false);
        self.chay(Vec::new());
    }

    fn bang(&self) -> &BangTrang {
        self.man.bang.as_ref().unwrap()
    }

    fn lan(&self, h: usize) -> Vec<LanXoa> {
        self.bang().xoa_ghim(h).to_vec()
    }
}

const KHONG: egui::Modifiers = egui::Modifiers::NONE;
const CMD: egui::Modifiers = egui::Modifiers { command: true, ..egui::Modifiers::NONE };

fn hcn(l: &LanXoa) -> (f32, f32, f32, f32) {
    match &l.hinh {
        HinhXoa::Vung(v) => (v.x as f32, v.y as f32, v.rong as f32, v.cao as f32),
        h => panic!("không phải vùng: {h:?}"),
    }
}

fn gan(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02 && (a.2 - b.2).abs() < 0.02 && (a.3 - b.3).abs() < 0.02
}

#[test]
fn mo_hop_bat_san_but_keo_tha_tao_1_lan_xoa_va_hinh_bien_mat() {
    let mut t = Th::moi(&[3], 1);
    assert_eq!((t.man.xg.cong_cu, t.man.xg.pham), (CongCu::But, PhamVi::TrangChon));
    assert_eq!(t.bang().ma_xoa(1), 0);
    // Kéo nét bút: trong lúc kéo có hình xanh, thả → 1 lần xoá, hình biến mất
    let a = t.man_cua((0.3, 0.3));
    t.chay(vec![egui::Event::PointerMoved(a)]);
    t.nut(a, true);
    t.chay(vec![egui::Event::PointerMoved(t.man_cua((0.4, 0.35)))]);
    t.chay(vec![egui::Event::PointerMoved(t.man_cua((0.6, 0.45)))]);
    assert!(t.man.xg.keo.is_some(), "đang kéo: có hình xanh");
    assert!(t.lan(0).is_empty(), "chưa thả thì chưa xoá");
    t.nut(t.man_cua((0.6, 0.45)), false);
    t.chay(Vec::new());
    assert!(t.man.xg.keo.is_none(), "thả xong hình xanh biến mất");
    let ds = t.lan(0);
    assert_eq!(ds.len(), 1);
    assert!(matches!(&ds[0].hinh, HinhXoa::Net(n) if n.diem.len() >= 3 && n.be_day_px == 40));
    assert_eq!(ds[0].trang.tap(), [2], "phạm vi mặc định: trang đang xem (trang chọn)");
    assert_ne!(t.bang().ma_xoa(1), 0, "ô lưới / ảnh nhỏ nhận mã mới → vẽ lại, có dấu ✓");
    assert_eq!(t.bang().ma_xoa(0), 0, "trang khác không đổi");
    assert!(t.man.xg.phu_tam.get(&1).is_some_and(|v| v.len() == 1), "lớp phủ tạm màu giấy tới khi ảnh thật về");
    assert!(t.bang().buoc_ke(t.man.nhom(), false).is_some(), "1 bước hoàn tác");
}

#[test]
fn bam_khong_keo_cham_1_dau_but_va_vung_xoa_be_bi_bo() {
    let mut t = Th::moi(&[2], 0);
    let p = t.man_cua((0.5, 0.5));
    t.nut(p, true);
    t.nut(p, false);
    t.chay(Vec::new());
    let ds = t.lan(0);
    assert!(ds.len() == 1 && matches!(&ds[0].hinh, HinhXoa::Net(n) if n.diem.len() == 1), "bấm = 1 dấu đầu bút: {ds:?}");
    // Vùng chữ nhật quá bé: bỏ
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.5, 0.5), (0.505, 0.505));
    assert_eq!(t.lan(0).len(), 1);
}

#[test]
fn pham_vi_trang_chon_moi_trang_le_chan_tao_dung_tap_trang() {
    // Hồ sơ 0: 6 trang, hồ sơ 1: 2 trang; hộp mở ở trang 3 của hồ sơ 0
    let mut t = Th::moi(&[6, 2], 2);
    t.man.xg.cong_cu = CongCu::Xoa;
    // Trang chọn: trang đang xem + trang đang chọn trên lưới (cả hồ sơ khác)
    let thu_tu = t.man.thu_tu.clone();
    t.man.chon.nhan(Some(0), PhimPhu { ctrl: true, shift: false }, &thu_tu);
    t.man.chon.nhan(Some(7), PhimPhu { ctrl: true, shift: false }, &thu_tu);
    t.keo((0.2, 0.2), (0.5, 0.5));
    assert_eq!(t.lan(0)[0].trang.tap(), [1, 3]);
    assert_eq!(t.lan(1)[0].trang.tap(), [2]);
    // Mọi trang: chỉ trang đang hiện của hồ sơ đang xem — ẩn trang 2 (đặt nhãn Trắng rồi ẩn trang trắng)
    t.man.chon.bo_het();
    t.man.bang.as_mut().unwrap().dat_nhan(Nhom::Loc(Loc::TatCa), &[1], &[1], Nhan::Trang);
    t.man.an = HienThiTrang { an_trang: true, an_index: false, an_noi_dung: false };
    t.chay(Vec::new());
    t.man.xg.pham = PhamVi::MoiTrang;
    t.keo((0.1, 0.6), (0.4, 0.9));
    let moi = t.lan(0).last().cloned().unwrap();
    assert_eq!((moi.trang.tap(), moi.trang.loc), (&[1, 3, 4, 5, 6][..], LocTrang::Moi));
    assert_eq!(t.lan(1).len(), 1, "hồ sơ khác không dính");
    t.man.xg.pham = PhamVi::TrangLe;
    t.keo((0.1, 0.1), (0.3, 0.3));
    let le = t.lan(0).last().cloned().unwrap();
    assert!(le.trang.loc == LocTrang::Le && le.trang.ap_dung(5) && !le.trang.ap_dung(4));
    t.man.xg.pham = PhamVi::TrangChan;
    t.keo((0.1, 0.1), (0.3, 0.3));
    let chan = t.lan(0).last().cloned().unwrap();
    assert!(chan.trang.loc == LocTrang::Chan && chan.trang.ap_dung(4) && !chan.trang.ap_dung(3));
}

#[test]
fn vung_bao_ve_chan_lan_xoa_sau_khong_doi_lan_truoc_va_delete_xoa_vung() {
    let mut t = Th::moi(&[3], 0);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.1, 0.1), (0.9, 0.9));
    assert!(t.lan(0)[0].chan.is_empty());
    // Vẽ vùng bảo vệ (+): chưa phải lần xoá, lần xoá cũ không đổi
    t.man.xg.cong_cu = CongCu::BaoVe;
    t.keo((0.2, 0.2), (0.5, 0.5));
    assert_eq!(t.man.xg.bao_ve.len(), 1);
    assert_eq!(t.man.xg.chon_bv.len(), 1, "vùng vừa vẽ được chọn");
    assert_eq!(t.lan(0).len(), 1);
    assert!(t.lan(0)[0].chan.is_empty(), "lần xoá trước không bị đổi");
    // Lần xoá sau chụp vùng bảo vệ vào chan
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.3, 0.6), (0.8, 0.9));
    let ds = t.lan(0);
    assert_eq!(ds.len(), 2);
    assert_eq!(ds[1].chan.len(), 1);
    assert!((ds[1].chan[0].x - 0.2).abs() < 0.02);
    // Bỏ chọn → bấm vào vùng chọn nó → Delete xoá vùng (không xoá trang), lần xoá cũ không đổi
    t.man.xg.cong_cu = CongCu::Tat;
    t.man.xg.chon_bv.clear();
    let p = t.man_cua((0.35, 0.35));
    t.nut(p, true);
    t.nut(p, false);
    t.chay(Vec::new());
    assert_eq!(t.man.xg.chon_bv.len(), 1, "bấm vào vùng bảo vệ thì chọn");
    t.phim(egui::Key::Delete, KHONG);
    assert!(t.man.xg.bao_ve.is_empty() && t.man.xg.chon_bv.is_empty());
    assert!(t.man.phong_to.is_some() && !t.bang().trang[0].da_xoa(), "Delete chỉ xoá vùng bảo vệ");
    assert_eq!(t.lan(0)[1].chan.len(), 1, "lần xoá đã chụp bảo vệ giữ nguyên");
}

#[test]
fn ctrl_z_ctrl_y_go_tung_lan_xoa() {
    let mut t = Th::moi(&[2], 0);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.1, 0.1), (0.5, 0.5));
    t.keo((0.2, 0.6), (0.6, 0.9));
    assert_eq!(t.lan(0).len(), 2);
    let ma2 = t.bang().ma_xoa(0);
    t.phim(egui::Key::Z, CMD);
    assert_eq!(t.lan(0).len(), 1, "Ctrl+Z gỡ lần cuối");
    assert_ne!(t.bang().ma_xoa(0), ma2);
    t.phim(egui::Key::Z, CMD);
    assert!(t.lan(0).is_empty());
    assert_eq!(t.bang().ma_xoa(0), 0);
    t.phim(egui::Key::Y, CMD);
    t.phim(egui::Key::Y, CMD);
    assert_eq!(t.lan(0).len(), 2);
    assert_eq!(t.bang().ma_xoa(0), ma2, "làm lại về đúng mã cũ (trúng đệm ảnh)");
}

#[test]
fn xoa_ve_hoi_lai_roi_bo_lan_xoa_cua_trang_dang_xem_dung_thoi_tu_khac() {
    let mut t = Th::moi(&[3], 0);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.man.xg.pham = PhamVi::MoiTrang;
    t.keo((0.1, 0.1), (0.5, 0.5));
    assert_eq!(t.lan(0)[0].trang.tap(), [1, 2, 3]);
    // Hỏi lại: Esc huỷ, chưa bỏ gì
    t.man.xg.hoi_xoa_ve = true;
    t.chay(Vec::new());
    t.phim(egui::Key::Escape, KHONG);
    assert!(!t.man.xg.hoi_xoa_ve);
    assert_eq!(t.lan(0)[0].trang.tap(), [1, 2, 3]);
    // Xác nhận: xoá hết vùng vẽ của cả hồ sơ (mọi trang)
    t.man.ap_lenh_xg(LenhXg::XoaVeHoSo, 0, &t.cfg);
    assert!(t.lan(0).is_empty());
    assert_eq!((t.bang().ma_xoa(0), t.bang().ma_xoa(1)), (0, 0));
    // Hoàn tác trả lại
    t.phim(egui::Key::Z, CMD);
    assert_eq!(t.lan(0)[0].trang.tap(), [1, 2, 3]);
}

#[test]
fn nut_xoa_ve_tren_thanh_mo_hop_hoi_lai() {
    use egui_kittest::kittest::Queryable;
    let mut t = Th::moi(&[2], 0);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.1, 0.1), (0.5, 0.5));
    assert_eq!(t.lan(0).len(), 1);
    let man = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut t.man)));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1500.0, 800.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().hop_phong_to(&ui.ctx().clone(), &mut cfg);
    });
    h.run_steps(4);
    h.get_by_label("Xoá vẽ").click();
    h.run_steps(3);
    assert!(man.borrow().xg.hoi_xoa_ve, "bấm Xoá vẽ → hỏi lại");
    assert_eq!(man.borrow().bang.as_ref().unwrap().xoa_ghim(0).len(), 1, "chưa bỏ gì");
    h.get_by_label("Bỏ").click();
    h.run_steps(3);
    assert!(man.borrow().bang.as_ref().unwrap().xoa_ghim(0).is_empty(), "xác nhận → bỏ lần xoá của trang");
}

#[test]
fn phim_p_bat_tat_but_ngoac_vuong_do_to_va_esc_thoi_ve() {
    let mut t = Th::moi(&[2], 0);
    assert_eq!(t.man.xg.cong_cu, CongCu::But);
    t.phim(egui::Key::P, KHONG);
    assert_eq!(t.man.xg.cong_cu, CongCu::Tat);
    t.phim(egui::Key::CloseBracket, KHONG);
    assert_eq!(t.man.xg.be_day, 40, "bút tắt thì [ ] không đổi");
    t.phim(egui::Key::P, KHONG);
    assert_eq!(t.man.xg.cong_cu, CongCu::But);
    t.phim(egui::Key::CloseBracket, KHONG);
    assert_eq!(t.man.xg.be_day, 46);
    t.phim(egui::Key::CloseBracket, egui::Modifiers::SHIFT);
    assert_eq!(t.man.xg.be_day, 74, "Shift: bước lớn");
    t.phim(egui::Key::OpenBracket, KHONG);
    assert_eq!(t.man.xg.be_day, 64);
    // Esc đóng hộp ngay (bút đang bật không cần Esc thêm lần nữa)
    t.phim(egui::Key::Escape, KHONG);
    assert!(t.man.phong_to.is_none());
    t.chay(Vec::new());
    assert!(!t.man.xg.dang_mo, "đóng hộp: công cụ đặt lại, mở lần sau bút bật sẵn");
}

#[test]
fn esc_dong_hop_ngay_du_dang_chon_vung_bao_ve_hay_ve_do() {
    let mut t = Th::moi(&[2], 0);
    t.man.xg.cong_cu = CongCu::BaoVe;
    t.keo((0.2, 0.2), (0.5, 0.5));
    assert_eq!(t.man.xg.chon_bv.len(), 1);
    t.phim(egui::Key::Escape, KHONG);
    assert!(t.man.phong_to.is_none(), "Esc 1 lần là đóng");
    // Menu nổi đang mở: Esc chỉ đóng menu, lần sau đóng hộp
    let mut t = Th::moi(&[2], 0);
    t.man.xg.pop = Some(super::xoa_ghim::Pop::But);
    t.phim(egui::Key::Escape, KHONG);
    assert!(t.man.xg.pop.is_none() && t.man.phong_to.is_some());
    t.phim(egui::Key::Escape, KHONG);
    assert!(t.man.phong_to.is_none());
}

/// Thả trên trang xoay 90 / 180 / 270: lần xoá lưu theo toạ độ trang gốc (chưa xoay), khớp chỗ người dùng kéo.
#[test]
fn toa_do_tren_trang_xoay_dung_voi_cho_keo() {
    for goc in [0u16, 90, 180, 270] {
        let mut t = Th::moi(&[1], 0);
        t.man.bang.as_mut().unwrap().trang[0].sua.goc = goc;
        t.chay(Vec::new());
        t.chay(Vec::new());
        t.man.xg.cong_cu = CongCu::Xoa;
        t.keo((0.2, 0.3), (0.5, 0.7));
        let ds = t.lan(0);
        assert_eq!(ds.len(), 1, "góc {goc}");
        assert!(gan(hcn(&ds[0]), (0.2, 0.3, 0.3, 0.4)), "góc {goc}: {:?}", hcn(&ds[0]));
    }
}

#[test]
fn nen_trang_va_ai_ghi_vao_lan_xoa_va_bao_ve_theo_pham_vi_rieng() {
    let mut t = Th::moi(&[3], 0);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.man.xg.nen_trang = true;
    // Vùng bảo vệ chỉ cho trang đang xem; lần xoá "Mọi trang" → trang 1 có chan riêng, trang 2–3 không
    t.man.xg.cong_cu = CongCu::BaoVe;
    t.keo((0.1, 0.1), (0.3, 0.3));
    t.man.xg.cong_cu = CongCu::Xoa;
    t.man.xg.pham = PhamVi::MoiTrang;
    t.keo((0.4, 0.4), (0.9, 0.9));
    let ds = t.lan(0);
    assert_eq!(ds.len(), 2, "tách theo bộ vùng bảo vệ");
    assert!(ds.iter().all(|l| l.nen_trang));
    let trang1 = ds.iter().find(|l| l.trang.ap_dung(1)).unwrap();
    let khac = ds.iter().find(|l| l.trang.ap_dung(2)).unwrap();
    assert_eq!((trang1.chan.len(), khac.chan.len()), (1, 0));
    assert_eq!(khac.trang.tap(), [2, 3]);
}

/// Vẽ trong hộp → Tách → trang trong PDF ra == ảnh xem trước (từng byte, cùng bề ngang), vết đã mất ở đúng chỗ vẽ.
#[test]
fn ve_trong_hop_roi_tach_pdf_ra_khop_anh_xem_truoc_tung_byte() {
    use crate::chuc_nang::tach_van_ban::core::tach::{tach_thu_muc_voi, HoSoTach, TuyChonTach};
    use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::tao_trang_xem_truoc;
    use crate::chung::pdf::pdf_mau::{jpeg_rgb, TaoPdf};
    use crate::giao_dien::anh_nho::{render, BE_NGANG};
    use mupdf::pdf::PdfDocument;
    // 3 trang scan JPEG, vết tối ở (40..110, 60..130) / 400 × 566 điểm ảnh
    let jpeg = jpeg_rgb(400, 566, &[(40, 60, 110, 130)], 80, jpeg_encoder::SamplingFactor::F_2_2);
    let mut p = TaoPdf::moi();
    let cha = p.cap();
    let mut trang = Vec::new();
    for _ in 0..3 {
        let anh = p.luong("/Type /XObject /Subtype /Image /Width 400 /Height 566 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode", &jpeg);
        let nd = p.luong("", b"q 595 0 0 842 0 0 cm /Im0 Do Q");
        trang.push(p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
    }
    let d = std::env::temp_dir().join(format!("dema4_hop_xg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let nguon = d.join("nguon");
    std::fs::create_dir_all(&nguon).unwrap();
    let pdf = nguon.join("hs.pdf");
    std::fs::write(&pdf, p.ket_thuc(cha, &trang, "")).unwrap();
    // Vẽ vùng chữ nhật phủ vết ở Mọi trang, trong hộp
    let mut t = Th::moi(&[3], 1);
    t.man.xg.cong_cu = CongCu::Xoa;
    t.man.xg.pham = PhamVi::MoiTrang;
    t.keo((0.05, 0.08), (0.32, 0.2));
    let ds = t.lan(0);
    assert_eq!(ds.len(), 1);
    let hs = HoSoTach { pdf: pdf.clone(), nhan: Default::default(), xoay: Default::default(), thu_tu: Vec::new(), id: None };
    let tc = TuyChonTach { xoa_ghim: vec![ds.clone()], ..Default::default() };
    let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[hs], crate::chuc_nang::tach_van_ban::core::tach::MAU_TEN_MAC_DINH, &std::sync::atomic::AtomicBool::new(false), &|_| {}, &tc).unwrap();
    assert!(kq.loi.is_empty() && kq.canh_bao.is_empty(), "{:?} {:?}", kq.loi, kq.canh_bao);
    let ra = PdfDocument::open(kq.dong[0].file_ra.to_str().unwrap()).unwrap();
    let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
    for so in 1..=3usize {
        let (tam, _) = tao_trang_xem_truoc(&src, so, 0, &ds).unwrap();
        for bac in [1usize, 3] {
            let a = render(&tam, 1, BE_NGANG[bac]).unwrap();
            let b = render(&ra, so, BE_NGANG[bac]).unwrap();
            assert_eq!((a.size, a.pixels.len()), (b.size, b.pixels.len()));
            assert!(a.pixels == b.pixels, "trang {so} bậc {bac}: ảnh xem trước khác trang trong file ra");
        }
        // Vết đã mất: điểm giữa vùng xoá sáng (giấy), không còn tối
        let a = render(&tam, 1, 400).unwrap();
        let (x, y) = ((0.18 * 400.0) as usize, (0.14 * a.size[1] as f32) as usize);
        assert!(a.pixels[y * a.size[0] + x].r() > 150, "trang {so}: vết còn");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Lưu tự động gom: nhiều nét liên tiếp chỉ đặt 1 hẹn ghi; ghi sau ~1 s kể từ nét cuối, và ghi ngay khi đóng hộp.
#[test]
fn luu_tu_dong_gom_nhieu_net_va_ghi_ngay_khi_dong_hop() {
    let mut t = Th::moi(&[2], 0);
    t.cfg.luu_nhan = LuuNhan::TuDong;
    t.man.xg.cong_cu = CongCu::Xoa;
    t.keo((0.1, 0.1), (0.4, 0.4));
    t.keo((0.5, 0.5), (0.8, 0.8));
    assert_eq!(t.lan(0).len(), 2);
    assert!(t.man.luu_cho.is_some() && t.bang().chua_luu, "đã hẹn ghi, chưa ghi từng nét");
    let ctx = t.ctx.clone();
    t.man.luu_gom(&ctx, &t.cfg);
    assert!(t.man.luu_cho.is_some() && t.bang().chua_luu, "chưa đủ 1 s");
    t.man.luu_cho = Some(Instant::now() - std::time::Duration::from_secs(2));
    t.man.luu_gom(&ctx, &t.cfg);
    assert!(t.man.luu_cho.is_none() && !t.bang().chua_luu, "đủ 1 s thì ghi");
    // Đóng hộp: ghi ngay phần còn chờ
    t.keo((0.1, 0.6), (0.4, 0.9));
    assert!(t.man.luu_cho.is_some());
    t.phim(egui::Key::Escape, KHONG);
    assert!(t.man.phong_to.is_none() && t.man.luu_cho.is_none() && !t.bang().chua_luu);
}

/// Màn hẹp (≤ 1200 px): AI / Nền trắng / Xoá vẽ gom vào "⋯".
#[test]
fn man_hep_gom_ai_nen_trang_xoa_ve_vao_menu_them() {
    use egui_kittest::kittest::Queryable;
    for (rong, mong_thay) in [(1100.0f32, false), (1500.0, true)] {
        let mut t = Th::moi(&[2], 0);
        t.man.xg.cong_cu = CongCu::Xoa;
        t.keo((0.1, 0.1), (0.5, 0.5));
        let man = std::rc::Rc::new(std::cell::RefCell::new(std::mem::take(&mut t.man)));
        let m2 = man.clone();
        let mut cfg = CauHinh::default();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 800.0)).build_ui(move |ui| {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            m2.borrow_mut().hop_phong_to(&ui.ctx().clone(), &mut cfg);
        });
        h.run_steps(4);
        assert_eq!(h.query_by_label("Nền trắng").is_some(), mong_thay, "rộng {rong}");
        if !mong_thay {
            h.get_by_label("Thêm").click();
            h.run_steps(3);
            assert_eq!(man.borrow().xg.pop, Some(xoa_ghim::Pop::Them));
            assert!(h.query_by_label("Nền trắng").is_some(), "mở ⋯ thì thấy 3 nút");
            h.get_by_label("Nền trắng").click();
            h.run_steps(3);
            assert!(man.borrow().xg.nen_trang);
        }
    }
}

/// Bộ đếm thao tác: thêm lần xoá và "Xoá vẽ" của trang +1; không có gì để bỏ thì không đếm.
#[test]
fn dem_thao_tac_them_va_bo_lan_xoa_trong_hop() {
    let mut t = Th::moi(&[3], 0);
    let cfg = CauHinh::default();
    t.man.ap_lenh_xg(LenhXg::Xoa(HinhXoa::chu_nhat(0.1, 0.1, 0.2, 0.2)), 0, &cfg);
    assert_eq!(t.man.dem.tong, 1);
    assert_eq!(t.man.bao_noi.as_ref().map(|(c, _)| c.as_str()), Some("Đã xoá ghim h0.1"));
    t.man.ap_lenh_xg(LenhXg::XoaVeHoSo, 0, &cfg);
    assert_eq!(t.man.dem.tong, 2);
    assert_eq!(t.man.bao_noi.as_ref().map(|(c, _)| c.as_str()), Some("Đã xoá hết vùng vẽ của hồ sơ h0"));
    t.man.ap_lenh_xg(LenhXg::XoaVeHoSo, 0, &cfg);
    assert_eq!(t.man.dem.tong, 2);
}

/// Đổi trang trong hộp bằng phím mở 1 lượt hiệu ứng chuyển; bấm liên tiếp vẫn sang đúng trang ngay (hiệu ứng chỉ để vẽ).
#[test]
fn doi_trang_bang_phim_mo_hieu_ung_nhung_van_sang_dung_trang() {
    let mut t = Th::moi(&[5], 0);
    let so0 = t.man.xg.so_chuyen;
    for dich in 1..=3u32 {
        t.phim(egui::Key::ArrowRight, KHONG);
        assert_eq!(t.man.phong_to.as_ref().and_then(|p| p.trang()), Some(dich), "sang trang ngay, không chờ hiệu ứng");
    }
    assert_eq!(t.man.xg.so_chuyen, so0 + 3);
    assert_eq!(t.man.xg.huong, 1);
    t.phim(egui::Key::ArrowLeft, KHONG);
    assert_eq!(t.man.phong_to.as_ref().and_then(|p| p.trang()), Some(2));
    assert_eq!(t.man.xg.huong, -1);
}
