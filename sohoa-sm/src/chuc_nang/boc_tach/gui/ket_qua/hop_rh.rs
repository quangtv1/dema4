//! Hộp của nút chạy ở mẫu Red Hat Console, vẽ bằng hộp chung `giao_dien::hop_thuc_hien`: xác nhận → đang bóc tách (tiến độ
//! thật theo số file xong) → xong. Việc chạy và nhận kết quả vẫn do `chay` làm; ở đây chỉ vẽ hộp và chuyển lựa chọn
//! thành lời gọi cũ. Là mô-đun con của `ket_qua` để đọc thẳng trạng thái chạy.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui;

use super::{NutChay, TongKet, TrangThai, ViecTongKet};
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chuc_nang::boc_tach::gui::{FilePdf, ManBocTach};
use crate::giao_dien::bang_kieu;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen};
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

/// Dữ liệu hộp xác nhận cần đọc (mượn từng trường của màn để không giữ cả màn).
pub(crate) struct ThongTinChay<'a> {
    pub thu_muc: &'a str,
    pub files: &'a [FilePdf],
    pub loai: Option<&'a LoaiTaiLieu>,
    /// Trang cần đọc theo Nâng cao của đầu vào (chip, trống = cả file).
    pub trang: &'a str,
    /// Chữ tóm tắt mô hình đang bật của profile.
    pub mo_hinh: String,
    /// Nơi ghi: Excel + số Google Sheet của profile.
    pub ghi_ra: String,
}

/// Tiêu đề, nhãn nút xác nhận, và có phải việc ghi đè (nút đỏ) của từng nút chạy.
fn chu_xac_nhan(nut: NutChay) -> (&'static str, &'static str, bool) {
    match nut {
        NutChay::BatDau => ("Bắt đầu bóc tách", "Bắt đầu", false),
        NutChay::TiepTuc(_) => ("Tiếp tục bóc tách", "Tiếp tục", false),
        NutChay::ChayLaiTatCa => ("Chạy lại tất cả", "Chạy lại tất cả", true),
        NutChay::ChayLaiLoc(_) => ("Chạy lại các file đang lọc", "Chạy lại", false),
    }
}

/// Ô báo đầu hộp xác nhận: `da_co` = số file đã có kết quả (chỉ dùng khi chạy lại tất cả).
fn bao_xac_nhan(nut: NutChay, tong_file: usize, da_co: usize) -> Option<(KieuBao, String)> {
    match nut {
        NutChay::BatDau => None,
        NutChay::TiepTuc(n) => Some((KieuBao::Xanh, format!("Chỉ đọc *{} file chưa có kết quả*; file đã đọc giữ nguyên, không đọc lại.", so_nguyen(n)))),
        NutChay::ChayLaiTatCa => {
            let co = if da_co > 0 { format!(" (*{}* file đã có kết quả)", so_nguyen(da_co)) } else { String::new() };
            Some((KieuBao::Do, format!("Đọc lại *cả {} file* của thư mục{co} và *ghi đè mọi kết quả*, kể cả các ô đã sửa tay.", so_nguyen(tong_file))))
        }
        NutChay::ChayLaiLoc(k) => Some((KieuBao::Vang, format!("Đọc lại *{} file* đang hiện theo bộ lọc; kết quả hiện có của các file này bị *thay bằng bản đọc mới*, kể cả ô đã sửa tay.", so_nguyen(k)))),
    }
}

/// Bảng khoá – giá trị của hộp xác nhận: nguồn, mô hình, loại tài liệu, nơi ghi.
fn dong_xac_nhan(t: &ThongTinChay, ds: &[usize]) -> Vec<(&'static str, String)> {
    // Số trang thật sự gửi đọc theo trang đã chọn ở Nâng cao của đầu vào
    let trang: usize = ds.iter().filter_map(|&i| t.files.get(i)).map(|f| crate::chuc_nang::tach_van_ban::core::cat_nang_cao::trang_theo_chuoi(t.trang, f.so_trang).len()).sum();
    vec![
        ("Nguồn", format!("{} · {} file · {} trang sẽ đọc", t.thu_muc.trim(), so_nguyen(ds.len()), so_nguyen(trang))),
        ("Mô hình đọc", t.mo_hinh.clone()),
        ("Loại tài liệu", t.loai.map_or_else(|| "—".to_string(), |l| format!("{} · {} trường", l.ten, l.truong.len()))),
        ("Ghi ra", t.ghi_ra.clone()),
    ]
}

/// Hộp xác nhận chạy `ds`: `Some(true)` = chạy, `Some(false)` = huỷ / đóng. `da_co` = số file đã có kết quả (hộp chạy lại
/// tất cả); nút xác nhận đỏ khi ghi đè kết quả.
pub(crate) fn hop_xac_nhan_chay(ctx: &egui::Context, t: &ThongTinChay, ds: &[usize], nut: NutChay, da_co: usize) -> Option<bool> {
    let (tieu_de, nhan_nut, ghi_de) = chu_xac_nhan(nut);
    let bao = bao_xac_nhan(nut, t.files.len(), da_co);
    let hang = dong_xac_nhan(t, ds);
    let nut_hop = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi(nhan_nut, if ghi_de { KieuNutHop::Do } else { KieuNutHop::Chinh }).icon("chay_net")];
    let kq = ht::hop(
        ctx,
        "bt_xac_nhan_chay_rh",
        tieu_de,
        |ui| {
            if let Some((kieu, chu)) = &bao {
                ht::bao(ui, *kieu, chu);
            }
            ht::kv(ui, &hang);
            ht::ghi_chu(ui, "Mỗi lần chạy có ít nhất 1 file đọc được tính 1 lượt.", rh::CHU_PHU);
        },
        "",
        &nut_hop,
    );
    match kq {
        Some(KetQuaHop::Nut(1)) => Some(true),
        Some(_) => Some(false),
        None => None,
    }
}

/// Lựa chọn ở hộp bấm chạy.
pub(crate) enum ChonChay {
    /// Chạy file chưa OK và file mới theo bảng trạng thái này.
    ChuaOk(std::sync::Arc<std::collections::HashMap<String, bool>>),
    /// Chạy lại toàn bộ thư mục (hỏi xác nhận thêm).
    ToanBo,
    /// Đọc lại Sheet / Excel (vừa lỗi).
    DocLai,
    Huy,
}

impl ManBocTach {
    /// Hộp bấm chạy: so trạng thái OK (Google Sheet → Excel → kết quả trên máy) với thư mục đang mở, chọn chạy file chưa OK
    /// và file mới, hoặc chạy lại toàn bộ. Đọc Sheet / Excel lỗi: chỉ cho đọc lại, không chạy. `lo` = gửi theo lô.
    pub(crate) fn ve_chon_chay(&self, ctx: &egui::Context, lo: bool) -> Option<ChonChay> {
        use super::NguonOk;
        let tong = self.files.len();
        let dong_tong = ("Thư mục", format!("{} · {} file PDF", self.thu_muc.trim(), so_nguyen(tong)));
        let cach = if lo { "Gửi lô" } else { "Chạy" };
        match self.nguon_ok() {
            NguonOk::Dang => {
                ctx.request_repaint_after(Duration::from_millis(200));
                let kq = ht::hop(ctx, "bt_chon_chay", "Chọn file cần đọc", |ui| {
                    ht::kv(ui, &[dong_tong]);
                    ht::ghi_chu(ui, "Đang đọc trạng thái OK trên Google Sheet / Excel…", rh::CHU_PHU);
                }, "", &[NutHop::moi("Huỷ", KieuNutHop::Vien)]);
                kq.map(|_| ChonChay::Huy)
            }
            NguonOk::Loi(e) => {
                let kq = ht::hop(ctx, "bt_chon_chay", "Chọn file cần đọc", |ui| {
                    ht::bao(ui, KieuBao::Do, &format!("{e}. *Chưa chạy* — kiểm tra kết nối, quyền truy cập Sheet (Cấu hình › Kho đám mây › Tài khoản Google) rồi đọc lại."));
                    ht::kv(ui, &[dong_tong]);
                }, "", &[NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Đọc lại", KieuNutHop::Chinh)]);
                match kq {
                    Some(KetQuaHop::Nut(1)) => Some(ChonChay::DocLai),
                    Some(_) => Some(ChonChay::Huy),
                    None => None,
                }
            }
            NguonOk::San { nguon, ok } => {
                let khoa = |i: usize| self.khoa_file(self.i_nguon, &self.files[i].ten);
                let (mut da_ok, mut chua_ok, mut moi) = (0, 0, 0);
                for i in 0..tong {
                    match ok.get(&khoa(i)) {
                        Some(true) => da_ok += 1,
                        Some(false) => chua_ok += 1,
                        None => moi += 1,
                    }
                }
                let can = chua_ok + moi;
                let mut hang = vec![
                    ("Theo", nguon.to_string()),
                    dong_tong,
                    ("Đã OK", format!("{} — bỏ qua", so_nguyen(da_ok))),
                    ("Chưa OK", format!("{} (Lỗi, Cần kiểm, trống…)", so_nguyen(chua_ok))),
                    ("File mới", format!("{} (chưa có dòng)", so_nguyen(moi))),
                ];
                if self.nhieu_nguon() {
                    hang.push(("Nguồn khác", "các nguồn còn lại của profile chọn file theo cùng cách".to_string()));
                }
                let chu_chua_ok = format!("{cach} chưa OK và mới ({})", so_nguyen(can));
                let chu_toan_bo = format!("Chạy lại toàn bộ ({})", so_nguyen(tong));
                let mut nut = vec![NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi(&chu_toan_bo, KieuNutHop::Do)];
                if can > 0 {
                    nut.push(NutHop::moi(&chu_chua_ok, KieuNutHop::Chinh).icon("chay_net"));
                }
                let bao = if can == 0 { (KieuBao::Xanh, "Mọi file trong thư mục *đã OK* — không còn file cần đọc.".to_string()) } else { (KieuBao::Xanh, format!("Chỉ đọc *{} file* chưa OK hoặc chưa có dòng; *{} file đã OK* giữ nguyên.", so_nguyen(can), so_nguyen(da_ok))) };
                let kq = ht::hop(ctx, "bt_chon_chay", "Chọn file cần đọc", |ui| {
                    ht::bao(ui, bao.0, &bao.1);
                    ht::kv(ui, &hang);
                    ht::ghi_chu(ui, "Chạy lại toàn bộ: đọc cả file đã OK và ghi đè kết quả (hỏi xác nhận thêm).", rh::CHU_PHU);
                }, "", &nut);
                match kq {
                    Some(KetQuaHop::Nut(2)) => Some(ChonChay::ChuaOk(ok)),
                    Some(KetQuaHop::Nut(1)) => Some(ChonChay::ToanBo),
                    Some(_) => Some(ChonChay::Huy),
                    None => None,
                }
            }
        }
    }

    /// Hộp "Đang bóc tách…": phần trăm theo số file xong, file đang đọc, trường đã bóc, thời gian đã chạy / ước còn lại,
    /// nút Dừng. ✕ chỉ ẩn hộp (việc vẫn chạy, thanh dưới có nút Dừng). Cổ điển không dùng hộp này.
    pub(crate) fn hop_dang_chay_rh(&mut self, ctx: &egui::Context) {
        if !bang_kieu::bang(ctx).la_red_hat || self.an_hop_chay {
            return;
        }
        let Some(c) = &self.chay else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let tong = c.ds.len();
        let xong = c.xong.min(tong);
        let phan = xong as f32 / tong.max(1) as f32;
        let dang: Vec<&str> = c.ds.iter().filter(|&&i| matches!(self.tt.get(i), Some(TrangThai::Dang))).filter_map(|&i| self.files.get(i)).map(|f| f.ten.as_str()).collect();
        let dang_lam = if dang.is_empty() { "…".to_string() } else { dang.join(", ") };
        let loi = c.ds.iter().filter(|&&i| matches!(self.tt.get(i), Some(TrangThai::Loi(_)))).count();
        let tg = c.bat_dau.elapsed();
        let con = if c.xong > 0 && c.xong < tong { format!(" · còn ~{}", gio_phut_giay(tg.mul_f64((tong - c.xong) as f64 / c.xong as f64))) } else { String::new() };
        let thoi_gian = format!("Đã chạy {}{con}", gio_phut_giay(tg));
        let da_boc = format!("Đã bóc {} trường · lỗi: {} · mô hình {}", so_nguyen(c.truong_boc), so_nguyen(loi), c.mo_hinh);
        let so_phu = format!("{}/{} file", so_nguyen(xong), so_nguyen(tong));
        let ten_nguon = Path::new(self.thu_muc.trim()).file_name().map_or_else(|| self.thu_muc.clone(), |s| s.to_string_lossy().into_owned());
        let tieu_de = format!("Đang bóc tách {ten_nguon}…");
        let dung = c.dung.clone();
        let dang_dung = dung.load(Ordering::Relaxed);
        let mau = rh::mau_cn(ctx, rh::M_BOC).m;
        let nut = [NutHop::moi("Dừng", KieuNutHop::Do).icon("dung")];
        let (nut, ghi_chu): (&[NutHop], &str) = if dang_dung { (&[], "Đang dừng — đợi file đang đọc…") } else { (&nut, "Có thể dừng giữa chừng; phần đã xong được giữ.") };
        let kq = ht::hop(
            ctx,
            "bt_dang_chay_rh",
            &tieu_de,
            |ui| {
                ht::tien_do(ui, phan, mau, &so_phu, &dang_lam);
                ht::ghi_chu(ui, &da_boc, rh::CHU_PHU);
                ht::ghi_chu(ui, &thoi_gian, rh::CHU_PHU);
            },
            ghi_chu,
            nut,
        );
        match kq {
            Some(KetQuaHop::Nut(_)) => dung.store(true, Ordering::Relaxed),
            Some(KetQuaHop::Dong) => self.an_hop_chay = true,
            None => {}
        }
    }
}

/// Việc ứng với từng nút ở chân hộp kết quả.
enum Viec {
    MoExcel(PathBuf),
    MoSheet,
    XemLoi,
    ChayLaiLoi,
    Dong,
}

/// Hộp "Đã bóc tách xong": kết quả, token, cảnh báo / lỗi, Mở Excel, Mở GSheet, Chạy lại / Xem file lỗi,
/// Đóng.
pub(super) fn ve_tong_ket_rh(ctx: &egui::Context, t: &TongKet, link_sheet: &str) -> Option<ViecTongKet> {
    let tb = if t.so_file_chay > 0 { format!(" · TB {} s / file", super::giay(t.thoi_gian / t.so_file_chay as u32)) } else { String::new() };
    let loi_chu = if t.loi > 0 { format!(" · *{}* lỗi", so_nguyen(t.loi)) } else { String::new() };
    let thieu = if t.thieu > 0 { format!(" · {} file thiếu trường", so_nguyen(t.thieu)) } else { String::new() };
    let excel = match &t.excel {
        Some(Ok(p)) => p.display().to_string(),
        Some(Err(_)) => "Chưa ghi được file Excel".to_string(),
        None => "—".to_string(),
    };
    let sheet = t.tab_sheet.as_ref().map(|tab| format!("\nGoogle Sheet › tab {tab}")).unwrap_or_default();
    let hang = [
        ("Văn bản", format!("*{}* / {} file{loi_chu}", so_nguyen(t.ok), so_nguyen(t.tong))),
        ("Trang đã đọc", format!("*{}* trang ({})", so_nguyen(t.trang), t.loai)),
        ("Trường", format!("*{}* / {}{thieu}", so_nguyen(t.truong_co), so_nguyen(t.truong_tong))),
        ("Mô hình đọc", t.mo_hinh.clone()),
        ("Thời gian", format!("*{}*{tb}", gio_phut_giay(t.thoi_gian))),
        ("Token", t.chu_token()),
        ("Ghi ra", format!("{excel}{sheet}")),
    ];
    let p_excel = t.excel.as_ref().and_then(|k| k.as_ref().ok()).filter(|p| p.exists()).cloned();
    let mut ds: Vec<(NutHop, Viec)> = vec![];
    if let Some(p) = p_excel {
        ds.push((NutHop::moi("Mở Excel", KieuNutHop::VienXanh), Viec::MoExcel(p)));
    }
    if !link_sheet.trim().is_empty() {
        ds.push((NutHop::moi("Mở GSheet", KieuNutHop::VienXanh), Viec::MoSheet));
    }
    if t.loi > 0 {
        ds.push((NutHop::moi("Xem file lỗi", KieuNutHop::VienXanh), Viec::XemLoi));
        ds.push((NutHop::moi("Chạy lại file lỗi", KieuNutHop::VienXanh), Viec::ChayLaiLoi));
    }
    ds.push((NutHop::moi("Đóng", KieuNutHop::Chinh), Viec::Dong));
    let nut: Vec<NutHop> = ds.iter().map(|d| d.0).collect();
    let tieu_de = format!("{} {}", if t.dung_som.is_some() { "Đã dừng bóc tách" } else { "Đã bóc tách xong" }, t.ten_nguon);
    // Hộp chỉ để xem: không chặn app — bấm sang chức năng khác thì hộp tự đóng
    let kq = ht::hop_noi(
        ctx,
        "bt_tong_ket_rh",
        &tieu_de,
        |ui| {
            ht::kv(ui, &hang);
            if let Some(l) = &t.dung_som {
                ht::bao(ui, KieuBao::Vang, l);
            }
            for l in &t.loai_mo_hinh {
                ht::bao(ui, KieuBao::Vang, &format!("Đã bỏ mô hình {l}"));
            }
            if let Some(Err(e)) = &t.excel {
                ht::bao(ui, KieuBao::Do, &format!("Không ghi được file Excel: {e}"));
            }
            if t.co_telegram {
                ht::ghi_chu(ui, "Thông tin và kết quả bóc tách đã được ghi lại", rh::CHU_PHU);
            }
        },
        "",
        &nut,
    );
    match kq {
        Some(KetQuaHop::Nut(i)) => match &ds[i].1 {
            Viec::MoExcel(p) => {
                mo_bang_he_dieu_hanh(p);
                None
            }
            Viec::MoSheet => {
                ctx.open_url(egui::OpenUrl::new_tab(link_sheet.trim()));
                None
            }
            Viec::XemLoi => Some(ViecTongKet::XemLoi),
            Viec::ChayLaiLoi => Some(ViecTongKet::ChayLaiLoi),
            Viec::Dong => Some(ViecTongKet::Dong),
        },
        Some(KetQuaHop::Dong) => Some(ViecTongKet::Dong),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thong_tin<'a>(files: &'a [FilePdf], loai: Option<&'a LoaiTaiLieu>) -> ThongTinChay<'a> {
        ThongTinChay { thu_muc: "/d/Van_ban", files, loai, trang: if loai.is_some() { "đầu, cuối" } else { "" }, mo_hinh: "GPU-01".into(), ghi_ra: "/d/Van_ban_boc_tach.xlsx".into() }
    }

    fn file(ten: &str, so_trang: usize) -> FilePdf {
        FilePdf { duong_dan: PathBuf::from(ten), ten: ten.into(), so_trang, id: None }
    }

    #[test]
    fn chu_hop_xac_nhan_theo_nut_va_chi_ghi_de_la_do() {
        assert_eq!(chu_xac_nhan(NutChay::BatDau), ("Bắt đầu bóc tách", "Bắt đầu", false));
        assert_eq!(chu_xac_nhan(NutChay::TiepTuc(3)).1, "Tiếp tục");
        assert_eq!(chu_xac_nhan(NutChay::ChayLaiLoc(2)).1, "Chạy lại");
        assert_eq!(chu_xac_nhan(NutChay::ChayLaiTatCa), ("Chạy lại tất cả", "Chạy lại tất cả", true));
        assert!(bao_xac_nhan(NutChay::BatDau, 5, 0).is_none(), "lần đầu không cần báo");
        let (kieu, chu) = bao_xac_nhan(NutChay::ChayLaiTatCa, 5, 4).unwrap();
        assert_eq!(kieu, KieuBao::Do);
        assert!(chu.contains("cả 5 file") && chu.contains("*4* file đã có kết quả") && chu.contains("ghi đè mọi kết quả"), "{chu}");
        assert_eq!(bao_xac_nhan(NutChay::TiepTuc(1), 5, 0).unwrap().0, KieuBao::Xanh);
    }

    #[test]
    fn bang_xac_nhan_dem_trang_theo_trang_da_chon() {
        let loai = crate::chuc_nang::boc_tach::core::loai_tai_lieu::co_san().remove(0);
        let files = [file("a.pdf", 4), file("b.pdf", 1), file("c.pdf", 3)];
        // Đọc trang đầu + trang cuối: 4 → 2, 1 → 1, 3 → 2
        let hang = dong_xac_nhan(&thong_tin(&files, Some(&loai)), &[0, 1, 2]);
        assert_eq!(hang[0].1, "/d/Van_ban · 3 file · 5 trang sẽ đọc");
        assert_eq!(hang[2].1, format!("{} · {} trường", loai.ten, loai.truong.len()));
        // Chỉ chạy 1 file
        assert_eq!(dong_xac_nhan(&thong_tin(&files, Some(&loai)), &[0])[0].1, "/d/Van_ban · 1 file · 2 trang sẽ đọc");
        // Không chọn trang: tính mọi trang
        assert_eq!(dong_xac_nhan(&thong_tin(&files, None), &[0, 1])[0].1, "/d/Van_ban · 2 file · 5 trang sẽ đọc");
        assert!(hang[3].1.ends_with("Van_ban_boc_tach.xlsx"), "{}", hang[3].1);
    }
}
