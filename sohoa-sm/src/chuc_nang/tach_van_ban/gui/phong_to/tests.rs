use super::super::bang_trang::{BangTrang, Nhom, Sua, TrangMeta};
use super::*;
use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;

/// Trang `(hồ sơ, nhãn máy, nghi trắng)`; số trang tự đếm theo hồ sơ.
fn bang(mau: &[(u32, Nhan, bool)], ten: &[&str]) -> BangTrang {
    let mut dem = vec![0u32; ten.len()];
    let trang = mau
        .iter()
        .map(|&(h, nhan, nghi_trang)| {
            dem[h as usize] += 1;
            TrangMeta { ho_so: h, so: dem[h as usize], dung_luong: 1, rong: 595.0, cao: 842.0, tu_dong: Some(NhanTuDong { nhan, nghi_trang, nghi_xoay: None }), sua: Sua::default() }
        })
        .collect();
    BangTrang::moi(ten.iter().map(|t| format!("{t}.pdf")).collect(), trang)
}

fn man_moi(b: BangTrang, ten: &[&str], tab: Tab, loc: Loc) -> ManTach {
    ManTach { bang: Some(b), ten_hien: ten.iter().map(|t| t.to_string()).collect(), tab, loc, loc_menu: loc, ..Default::default() }
}

/// Mở hộp ở trang `k` theo đúng danh sách tab đang xem (lọc của lưới, hoặc trang của văn bản đang chọn).
fn mo_hop(man: &mut ManTach, k: u32) {
    man.cap_nhat_thu_tu();
    man.cap_nhat_ds_vb();
    let ds = man.ds_cho_hop();
    man.phong_to = Some(PhongTo::moi(ds, k));
}

struct Khung {
    ctx: egui::Context,
    cfg: CauHinh,
}

impl Khung {
    fn moi() -> Self {
        // Không ghi nhãn ra đĩa trong test
        let cfg = CauHinh { luu_nhan: LuuNhan::TuDong, ..CauHinh::default() };
        Self { ctx: egui::Context::default(), cfg }
    }

    fn chay(&mut self, man: &mut ManTach, phim: Option<(egui::Key, egui::Modifiers)>) {
        let mut raw = egui::RawInput::default();
        if let Some((key, modifiers)) = phim {
            raw.events.push(egui::Event::ModifiersChanged(modifiers));
            raw.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        }
        let cfg = &mut self.cfg;
        let mut ra = self.ctx.run_ui(raw, |ui| man.hop_phong_to(&ui.ctx().clone(), cfg));
        ra.textures_delta.clear();
        man.cap_nhat_thu_tu();
        man.cap_nhat_ds_vb();
    }

    fn bam(&mut self, man: &mut ManTach, key: egui::Key) {
        self.chay(man, Some((key, egui::Modifiers::NONE)));
    }

    fn bam_phu(&mut self, man: &mut ManTach, key: egui::Key, modifiers: egui::Modifiers) {
        self.chay(man, Some((key, modifiers)));
    }

    /// Vài khung trống để egui ghi nhận widget giữ tiêu điểm (Tab chỉ bị chặn từ khung thứ 3).
    fn on_dinh(&mut self, man: &mut ManTach) {
        for _ in 0..3 {
            self.chay(man, None);
        }
    }
}

const CMD: egui::Modifiers = egui::Modifiers { command: true, ..egui::Modifiers::NONE };
const SHIFT: egui::Modifiers = egui::Modifiers { shift: true, ..egui::Modifiers::NONE };
const CMD_SHIFT: egui::Modifiers = egui::Modifiers { command: true, shift: true, ..egui::Modifiers::NONE };

fn trang_dang_xem(man: &ManTach) -> Option<u32> {
    man.phong_to.as_ref().and_then(|p| p.trang())
}

fn nhan_cua(man: &ManTach, k: usize) -> Nhan {
    man.bang.as_ref().unwrap().trang[k].nhan()
}

fn toast(man: &ManTach) -> Option<&str> {
    man.bao_noi.as_ref().map(|b| b.0.as_str())
}

#[test]
fn chu_dai_day_va_toast_dung_mau() {
    assert_eq!(chu_dang_xem(3, 7, LoaiNen::NoiDung, false), "Trang đang xem: 3/7 (gán Nội dung)");
    assert_eq!(chu_dang_xem(1, 2, LoaiNen::Index, true), "Trang đang xem: 1/2 (gán Index — chưa áp, Enter để áp)");
    assert_eq!(chu_bao_gan("L1_05_13.2", Nhan::Trang), "Trang L1_05_13.2 vừa được gán Trắng");
}

/// Lọc Nghi trắng, phóng to 1 trang: Enter = Trắng như lưới, hộp sang trang nghi kế, hết thì đóng.
#[test]
fn phong_to_trong_loc_nghi_trang_enter_duyet_va_sang_trang_ke() {
    let b = bang(&(1..=4).map(|so| (0, Nhan::NoiDung, so == 2 || so == 4)).collect::<Vec<_>>(), &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::NghiTrang);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu, [1, 3]);
    mo_hop(&mut man, 1);
    let mut kh = Khung::moi();
    // I chỉ chọn nhãn, chưa đổi gì; Enter mới áp Index và sang trang nghi kế
    kh.bam(&mut man, egui::Key::I);
    assert!(man.bang.as_ref().unwrap().trang[1].nghi_trang(), "I chỉ chọn, trang vẫn nghi");
    assert_eq!(man.nhan_duyet_cua(Some(1)), Nhan::Index);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 1), Nhan::Index, "Enter áp nhãn đã chọn");
    assert_eq!(trang_dang_xem(&man), Some(3), "sang trang nghi kế");
    // Ctrl+Z trong hộp: trang 2 nghi trở lại, hộp quay về trang 2
    kh.bam_phu(&mut man, egui::Key::Z, CMD);
    assert!(man.bang.as_ref().unwrap().trang[1].nghi_trang());
    assert_eq!(trang_dang_xem(&man), Some(1));
    // Enter không chọn gì = Trắng
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 1), Nhan::Trang, "mặc định Trắng");
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 3), Nhan::Trang);
    assert!(man.phong_to.is_none(), "hết trang nghi → đóng hộp");
    let _ = Nhom::Loc(Loc::TatCa);
}

/// Nghi trắng: duyệt trang bất kỳ → sang trang kế phía sau; duyệt trang cuối → về đầu; có thông báo nổi; hết → đóng.
#[test]
fn phong_to_nghi_trang_duyet_tien_ve_cuoi_roi_ve_dau() {
    let b = bang(&(1..=6).map(|so| (0, Nhan::NoiDung, so % 2 == 0)).collect::<Vec<_>>(), &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::NghiTrang);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu, [1, 3, 5]);
    mo_hop(&mut man, 3);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::I);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 3), Nhan::Index);
    assert_eq!(trang_dang_xem(&man), Some(5), "sang trang kế phía sau");
    assert_eq!(toast(&man), Some("Trang a.4 vừa được gán Index"));
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(trang_dang_xem(&man), Some(1), "vừa duyệt trang cuối → về đầu danh sách");
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [1]);
    kh.bam(&mut man, egui::Key::Enter);
    assert!(man.phong_to.is_none(), "hết trang nghi → đóng hộp");
    assert_eq!(toast(&man), Some("Trang a.2 vừa được gán Trắng"));
}

/// Nhóm thường trong hộp: phím chỉ chọn nhãn, Enter áp + sang trang kế; Tất cả: trang ở lại; Index: gán khác Index → rời cột.
#[test]
fn phong_to_nhom_thuong_chon_roi_enter() {
    let mk = || bang(&(1..=6).map(|so| (0, if so % 2 == 1 { Nhan::Index } else { Nhan::NoiDung }, false)).collect::<Vec<_>>(), &["a"]);
    let mut kh = Khung::moi();
    // Tất cả: B chỉ chọn, Enter áp Trắng cho trang 1, sang trang 2; trang 1 vẫn trong danh sách
    let mut man = man_moi(mk(), &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    kh.bam(&mut man, egui::Key::B);
    assert_eq!(nhan_cua(&man, 0), Nhan::Index, "B chưa Enter: chưa đổi");
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 0), Nhan::Trang);
    assert_eq!(trang_dang_xem(&man), Some(1), "sang trang kế");
    assert_eq!(man.phong_to.as_ref().unwrap().ds.len(), 6, "Tất cả: trang ở lại danh sách");
    assert_eq!(toast(&man), Some("Trang a.1 vừa được gán Trắng"));
    // Enter không chọn gì = giữ nhãn hiện tại, chỉ sang trang, không toast mới
    man.bao_noi = None;
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 1), Nhan::NoiDung);
    assert_eq!(trang_dang_xem(&man), Some(2));
    assert!(man.bao_noi.is_none(), "nhãn không đổi → không toast");
    // Index: trang 5 (Index) gán Nội dung → rời cột, hộp đứng ở trang Index kế
    let mut man = man_moi(mk(), &["a"], Tab::HoSo, Loc::Index);
    mo_hop(&mut man, 4);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 2, 4]);
    kh.bam(&mut man, egui::Key::C);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 4), Nhan::NoiDung);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 2], "rời cột ảnh");
    assert_eq!(trang_dang_xem(&man), Some(0), "vừa duyệt trang cuối → về đầu");
}

/// Lần đầu mở hộp ở lọc Nghi trắng, bấm S (chưa Enter): trang vẫn nghi, vẫn trong danh sách, hộp đứng yên.
#[test]
fn phong_to_nghi_trang_bam_s_chua_enter_khong_ap() {
    let b = bang(&(1..=4).map(|so| (0, Nhan::NoiDung, so == 2 || so == 4)).collect::<Vec<_>>(), &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::NghiTrang);
    mo_hop(&mut man, 1);
    let mut kh = Khung::moi();
    kh.chay(&mut man, None);
    kh.bam(&mut man, egui::Key::S);
    kh.chay(&mut man, None);
    assert!(man.bang.as_ref().unwrap().trang[1].nghi_trang(), "S chỉ chọn, trang vẫn nghi");
    assert_eq!(man.thu_tu, [1, 3], "vẫn trong danh sách Nghi trắng");
    assert_eq!(trang_dang_xem(&man), Some(1), "hộp đứng ở trang đang xem");
    assert_eq!(man.nhan_duyet_cua(Some(1)), Nhan::Split);
}

/// Tab / Shift+Tab vòng nhãn từ nhãn hiện tại: Nội dung → Trắng → Index → Split → Nội dung; Nghi coi như Nội dung.
#[test]
fn tab_vong_nhan_tu_nhan_hien_tai_cho_moi_loai() {
    let mut kh = Khung::moi();
    // (nhãn máy, nghi trắng, nhãn sau Tab, nhãn sau Shift+Tab)
    let bang_tab = [
        (Nhan::NoiDung, false, Nhan::Trang, Nhan::Split),
        (Nhan::Trang, false, Nhan::Index, Nhan::NoiDung),
        (Nhan::Index, false, Nhan::Split, Nhan::Trang),
        (Nhan::Split, false, Nhan::NoiDung, Nhan::Index),
        (Nhan::NoiDung, true, Nhan::Trang, Nhan::Split),
    ];
    for (nhan, nghi, ke, truoc) in bang_tab {
        let b = bang(&[(0, nhan, nghi), (0, Nhan::NoiDung, false)], &["a"]);
        let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
        mo_hop(&mut man, 0);
        kh.on_dinh(&mut man);
        kh.bam(&mut man, egui::Key::Tab);
        assert_eq!(man.chon_nghi, Some((0, ke)), "Tab từ {nhan:?} nghi={nghi}");
        // Tab tiếp đi tiếp từ nhãn vừa chọn
        kh.bam(&mut man, egui::Key::Tab);
        assert_eq!(man.chon_nghi.map(|c| c.1), Some(phim::nhan_ke(ke, false)));
        kh.bam_phu(&mut man, egui::Key::Tab, SHIFT);
        assert_eq!(man.chon_nghi, Some((0, ke)), "Shift+Tab quay lại");
        // Hộp mới: Shift+Tab từ nhãn hiện tại
        let b = bang(&[(0, nhan, nghi), (0, Nhan::NoiDung, false)], &["a"]);
        let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
        mo_hop(&mut man, 0);
        kh.on_dinh(&mut man);
        kh.bam_phu(&mut man, egui::Key::Tab, SHIFT);
        assert_eq!(man.chon_nghi, Some((0, truoc)), "Shift+Tab từ {nhan:?} nghi={nghi}");
    }
}

/// Tab không dời tiêu điểm sang nút nào: Enter sau Tab áp nhãn, không bấm nhầm nút.
#[test]
fn tab_roi_enter_ap_nhan_da_chon() {
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    let mut kh = Khung::moi();
    kh.on_dinh(&mut man);
    kh.bam(&mut man, egui::Key::Tab);
    kh.bam(&mut man, egui::Key::Tab);
    assert_eq!(man.chon_nghi, Some((0, Nhan::Index)));
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 0), Nhan::Index);
    assert_eq!(toast(&man), Some("Trang a.1 vừa được gán Index"));
    assert_eq!(trang_dang_xem(&man), Some(1));
    assert!(man.chon_nghi.is_none());
    // Index → Split trong 1 bước hoàn tác
    kh.bam(&mut man, egui::Key::ArrowLeft);
    kh.bam(&mut man, egui::Key::S);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 0), Nhan::Split);
    kh.bam_phu(&mut man, egui::Key::Z, CMD);
    assert_eq!(nhan_cua(&man, 0), Nhan::Index);
}

#[test]
fn enter_gan_co_toast_chi_khi_nhan_doi() {
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false), (0, Nhan::Index, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::B);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(toast(&man), Some("Trang a.1 vừa được gán Trắng"));
    assert_eq!(trang_dang_xem(&man), Some(1));
    man.bao_noi = None;
    // Chọn đúng nhãn đang có rồi Enter: sang trang kế, không toast
    kh.bam(&mut man, egui::Key::C);
    kh.bam(&mut man, egui::Key::Enter);
    assert!(man.bao_noi.is_none());
    assert_eq!(trang_dang_xem(&man), Some(2));
    // Trang cuối: Enter không đổi → đứng yên hoặc về đầu, không panic; không toast
    kh.bam(&mut man, egui::Key::Enter);
    assert!(man.bao_noi.is_none());
}

/// Xem trước: chọn nhãn chưa Enter thì nhãn thật chưa đổi, Esc bỏ xem trước trước khi đóng hộp.
#[test]
fn esc_theo_tang_xem_truoc_roi_dong() {
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::I);
    assert_eq!(man.chon_nghi, Some((0, Nhan::Index)));
    assert_eq!(nhan_cua(&man, 0), Nhan::NoiDung, "chưa áp");
    kh.bam(&mut man, egui::Key::Escape);
    assert!(man.chon_nghi.is_none() && man.phong_to.is_some(), "Esc đầu: bỏ nhãn đang chọn");
    // Menu Hiển thị mở: Esc đóng menu trước
    man.hien_thi_mo = true;
    kh.bam(&mut man, egui::Key::Escape);
    assert!(!man.hien_thi_mo && man.phong_to.is_some());
    // Bút Xóa ghim bật sẵn khi mở hộp: Esc thôi vẽ, rồi mới đóng
    assert_eq!(man.xg.cong_cu, xoa_ghim::CongCu::But);
    kh.bam(&mut man, egui::Key::Escape);
    assert_eq!(man.xg.cong_cu, xoa_ghim::CongCu::Tat);
    assert!(man.phong_to.is_some(), "Esc thôi vẽ chưa đóng hộp");
    kh.bam(&mut man, egui::Key::Escape);
    assert!(man.phong_to.is_none(), "Esc cuối: đóng hộp");
}

/// ← → bỏ qua trang đang ẩn theo Hiển thị; mở hộp ở trang ẩn thì tự sang trang hiện kế.
#[test]
fn mui_ten_bo_qua_trang_an() {
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::Trang, false), (0, Nhan::NoiDung, false), (0, Nhan::Trang, false), (0, Nhan::NoiDung, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    man.an.an_trang = true;
    mo_hop(&mut man, 0);
    let mut kh = Khung::moi();
    assert_eq!(man.an.chi_so_hien(man.bang.as_ref().unwrap(), &man.phong_to.as_ref().unwrap().ds), [0, 2, 4], "cột ảnh nhỏ không có trang ẩn");
    kh.bam(&mut man, egui::Key::ArrowRight);
    assert_eq!(trang_dang_xem(&man), Some(2));
    kh.bam(&mut man, egui::Key::ArrowDown);
    assert_eq!(trang_dang_xem(&man), Some(4));
    kh.bam(&mut man, egui::Key::ArrowRight);
    assert_eq!(trang_dang_xem(&man), Some(4), "hết trang hiện: đứng yên");
    kh.bam(&mut man, egui::Key::ArrowLeft);
    assert_eq!(trang_dang_xem(&man), Some(2));
    kh.bam(&mut man, egui::Key::ArrowUp);
    assert_eq!(trang_dang_xem(&man), Some(0));
    // Mở ở trang đang ẩn
    mo_hop(&mut man, 1);
    kh.chay(&mut man, None);
    assert_eq!(trang_dang_xem(&man), Some(2), "trang 1 đang ẩn → sang trang hiện kế sau");
    // Ẩn hết: không panic, không đổi trang
    man.an.an_noi_dung = true;
    kh.chay(&mut man, None);
    kh.bam(&mut man, egui::Key::ArrowRight);
    assert!(man.phong_to.is_some());
}

/// Ctrl/Cmd + mũi tên: tab Hồ sơ đổi hồ sơ (theo bộ lọc), bỏ qua hồ sơ mọi trang đều ẩn.
#[test]
fn ctrl_mui_ten_doi_ho_so() {
    let mau = [(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false), (1, Nhan::Trang, false), (2, Nhan::NoiDung, false), (2, Nhan::Index, false)];
    let b = bang(&mau, &["a", "b", "c"]);
    let mut man = man_moi(b, &["a", "b", "c"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 1);
    let mut kh = Khung::moi();
    kh.bam_phu(&mut man, egui::Key::ArrowRight, CMD);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [2], "sang hồ sơ b");
    assert_eq!(trang_dang_xem(&man), Some(2));
    kh.bam_phu(&mut man, egui::Key::ArrowRight, CMD);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [3, 4]);
    assert_eq!(trang_dang_xem(&man), Some(3));
    kh.bam_phu(&mut man, egui::Key::ArrowRight, CMD);
    assert_eq!(trang_dang_xem(&man), Some(3), "hết hồ sơ: đứng yên");
    // Hồ sơ b chỉ có trang trắng: ẩn trang trắng thì Ctrl+← nhảy qua b về a
    man.an.an_trang = true;
    kh.bam_phu(&mut man, egui::Key::ArrowLeft, CMD);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 1], "bỏ qua hồ sơ mọi trang đều ẩn");
    assert_eq!(trang_dang_xem(&man), Some(0));
}

/// Tab Văn bản: Ctrl+→ sang văn bản kế, hộp lấy đúng các trang của văn bản đó.
#[test]
fn ctrl_mui_ten_doi_van_ban() {
    let mau = [(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false), (0, Nhan::Index, false), (0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false)];
    let b = bang(&mau, &["a"]);
    let mut man = man_moi(b, &["a"], Tab::VanBan, Loc::TatCa);
    mo_hop(&mut man, 0);
    assert_eq!(man.ds_vb.len(), 2);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 1]);
    let mut kh = Khung::moi();
    kh.bam_phu(&mut man, egui::Key::ArrowRight, CMD);
    assert_eq!(man.vb, 1);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [3, 4]);
    assert_eq!(trang_dang_xem(&man), Some(3));
    kh.bam_phu(&mut man, egui::Key::ArrowLeft, CMD);
    assert_eq!(man.vb, 0);
    assert_eq!(trang_dang_xem(&man), Some(0));
}

#[test]
fn r_xoay_90_shift_r_xoay_180() {
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::R);
    assert_eq!(man.bang.as_ref().unwrap().trang[0].sua.goc, 90);
    kh.bam_phu(&mut man, egui::Key::R, SHIFT);
    assert_eq!(man.bang.as_ref().unwrap().trang[0].sua.goc, 270, "90 + 180");
    assert_eq!(man.bang.as_ref().unwrap().trang[1].sua.goc, 0, "chỉ trang đang xem");
}

/// Tab Văn bản: gán Split giữa văn bản → tách đôi; hộp bám văn bản mới; Ctrl+Z gộp lại.
#[test]
fn tab_van_ban_gan_split_tach_doi_va_hoan_tac() {
    let b = bang(&(0..6).map(|_| (0, Nhan::NoiDung, false)).collect::<Vec<_>>(), &["a"]);
    let mut man = man_moi(b, &["a"], Tab::VanBan, Loc::TatCa);
    mo_hop(&mut man, 2);
    assert_eq!(man.ds_vb.len(), 1);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::S);
    assert_eq!(man.ds_vb.len(), 1, "S chỉ chọn nhãn");
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 2), Nhan::Split);
    assert_eq!(man.ds_vb.len(), 2, "văn bản tách đôi");
    assert_eq!(man.ds_vb[1].trang, [2, 3, 4, 5]);
    assert_eq!(man.vb, 1);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [2, 3, 4, 5], "hộp bám văn bản chứa trang đang xem");
    assert_eq!(trang_dang_xem(&man), Some(3), "sang trang kế");
    assert_eq!(toast(&man), Some("Trang a.3 vừa được gán Split"));
    // Hoàn tác bằng lịch sử của nhóm Văn bản: gộp lại, hộp về danh sách đủ 6 trang
    kh.bam_phu(&mut man, egui::Key::Z, CMD);
    assert_eq!(nhan_cua(&man, 2), Nhan::NoiDung);
    assert_eq!(man.ds_vb.len(), 1);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 1, 2, 3, 4, 5]);
    // Làm lại
    kh.bam_phu(&mut man, egui::Key::Z, CMD_SHIFT);
    assert_eq!(man.ds_vb.len(), 2);
    assert!(man.bang.as_ref().unwrap().buoc_ke(Nhom::VanBan, false).is_some());
}

/// Tab Văn bản: gán Trắng bỏ trang khỏi văn bản; văn bản chỉ còn 1 trang gán Trắng → sang văn bản kế; hoàn tác được.
#[test]
fn tab_van_ban_gan_trang_bo_trang_va_chuyen_van_ban_ke() {
    // 0 | 1 (Split) | 2 (Split) 3 → 3 văn bản: [0] [1] [2, 3]
    let mau = [(0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false), (0, Nhan::NoiDung, false)];
    let mut b = bang(&mau, &["a"]);
    b.gan(Nhom::VanBan, &[1, 2], &[1, 2], Nhan::Split);
    let mut man = man_moi(b, &["a"], Tab::VanBan, Loc::TatCa);
    man.cap_nhat_ds_vb();
    assert_eq!(man.ds_vb.iter().map(|v| v.trang.clone()).collect::<Vec<_>>(), [vec![0], vec![1], vec![2, 3]]);
    man.doi_vb(1);
    mo_hop(&mut man, 1);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [1]);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::B);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(nhan_cua(&man, 1), Nhan::Trang);
    assert!(man.ds_vb.iter().all(|v| !v.trang.contains(&1)), "trang trắng bị bỏ khỏi văn bản");
    assert_eq!(man.ds_vb.len(), 2, "văn bản 1 trang hết trang → bỏ cả văn bản");
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [2, 3], "sang văn bản kế");
    assert_eq!(trang_dang_xem(&man), Some(2));
    // Hoàn tác: văn bản trở lại, hộp về trang vừa khôi phục
    kh.bam_phu(&mut man, egui::Key::Z, CMD);
    assert_eq!(nhan_cua(&man, 1), Nhan::Split);
    assert_eq!(man.ds_vb.len(), 3);
    assert!(man.phong_to.is_some());
    assert!(man.phong_to.as_ref().unwrap().ds.contains(&1));
}

/// Tab Văn bản: gán Index cho trang cuối văn bản → trang bị bỏ, hộp lùi về trang trước trong văn bản.
#[test]
fn tab_van_ban_gan_index_trang_cuoi_lui_ve_trang_truoc() {
    let b = bang(&(0..3).map(|_| (0, Nhan::NoiDung, false)).collect::<Vec<_>>(), &["a"]);
    let mut man = man_moi(b, &["a"], Tab::VanBan, Loc::TatCa);
    mo_hop(&mut man, 2);
    let mut kh = Khung::moi();
    kh.bam(&mut man, egui::Key::I);
    kh.bam(&mut man, egui::Key::Enter);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0, 1]);
    assert_eq!(trang_dang_xem(&man), Some(1));
    // Del bỏ khỏi văn bản (= Trắng) cũng giữ hộp bám văn bản
    kh.bam(&mut man, egui::Key::Delete);
    assert_eq!(nhan_cua(&man, 1), Nhan::Trang);
    assert_eq!(man.phong_to.as_ref().unwrap().ds, [0]);
}

/// Toàn bộ giao diện: mở hộp ở cả 2 tab, vẽ vài khung (cột ảnh nhỏ, nền, dải đáy, menu Hiển thị) không panic.
#[test]
fn ve_hop_ca_hai_tab_va_menu_hien_thi() {
    for tab in [Tab::HoSo, Tab::VanBan] {
        let mau: Vec<_> = (0..8).map(|i| (0, [Nhan::NoiDung, Nhan::Index, Nhan::Trang, Nhan::Split][i % 4], i == 4)).collect();
        let b = bang(&mau, &["a"]);
        let mut man = man_moi(b, &["a"], tab, Loc::TatCa);
        mo_hop(&mut man, 0);
        man.hien_thi_mo = true;
        let man = std::rc::Rc::new(std::cell::RefCell::new(man));
        let m2 = man.clone();
        let mut cfg = CauHinh::default();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            m2.borrow_mut().hop_phong_to(&ui.ctx().clone(), &mut cfg);
        });
        h.run_steps(4);
        assert!(man.borrow().phong_to.is_some());
        // Mọi trang ẩn: hiện thông báo, hộp vẫn mở
        man.borrow_mut().an = HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true };
        man.borrow_mut().hien_thi_mo = false;
        h.run_steps(3);
        assert!(man.borrow().phong_to.is_some());
        // Esc đầu thôi vẽ (bút bật sẵn), Esc sau đóng hộp
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(man.borrow().phong_to.is_some());
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert!(man.borrow().phong_to.is_none());
    }
}

/// Bấm nút Hiển thị mở menu, tick "Ẩn trang trắng" → trang trắng rời danh sách xem; bấm ra ngoài đóng menu.
#[test]
fn menu_hien_thi_tick_an_trang_trang() {
    use egui_kittest::kittest::Queryable;
    let b = bang(&[(0, Nhan::NoiDung, false), (0, Nhan::Trang, false), (0, Nhan::NoiDung, false)], &["a"]);
    let mut man = man_moi(b, &["a"], Tab::HoSo, Loc::TatCa);
    mo_hop(&mut man, 0);
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().hop_phong_to(&ui.ctx().clone(), &mut cfg);
    });
    h.run_steps(3);
    h.get_by_label_contains("Hiển thị").click();
    h.run_steps(3);
    assert!(man.borrow().hien_thi_mo, "bấm nút → mở menu");
    h.get_by_label("Ẩn trang trắng").click();
    h.run_steps(3);
    assert!(man.borrow().an.an_trang);
    let hien = {
        let m = man.borrow();
        m.an.chi_so_hien(m.bang.as_ref().unwrap(), &m.phong_to.as_ref().unwrap().ds)
    };
    assert_eq!(hien, [0, 2]);
    assert!(man.borrow().phong_to.is_some(), "bấm trong menu không đóng hộp");
}
