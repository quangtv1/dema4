//! Hộp của nút Đếm ở mẫu Red Hat Console: xác nhận → đang đếm → xong. Việc đếm vẫn do `bat_dau_dem` / `nhan_su_kien` /
//! `luu_va_thong_bao` chạy; ở đây chỉ vẽ hộp và chuyển lựa chọn thành lời gọi cũ.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use eframe::egui;

use super::{UngDung, THONG_BAO_THONG_KE};
use crate::chung::license::{ChucNang, QuyetDinh};
use crate::chung::pdf::dem as dem_pdf;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen, so_thuc, thoi_gian_phut_giay};
use crate::giao_dien::hop_license::HopLicense;
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

/// Tên thư mục cuối của đường dẫn (bỏ dấu phân cách ở cuối); rỗng khi đường dẫn là gốc ổ đĩa.
fn ten_cuoi(thu_muc: &str) -> String {
    Path::new(thu_muc.trim_end_matches(['/', '\\'])).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Việc của từng nút ở hộp "Đã đếm xong" (nút có thể vắng tuỳ kết quả).
#[derive(Clone, Copy, PartialEq)]
enum ViecXong {
    MoKetQua,
    Chep,
    Dong,
}

impl UngDung {
    /// Bấm "Đếm" (hoặc Enter ở ô thư mục): thư mục sai thì báo lỗi như bản Cổ điển, hết lượt thì hiện hộp Liên hệ Sao Mai,
    /// còn lại mở hộp xác nhận.
    pub(super) fn bam_dem_rh(&mut self, ctx: &egui::Context) {
        if self.dang_dem.is_some() {
            return;
        }
        let tm = self.thu_muc.trim();
        if tm.is_empty() || !Path::new(tm).is_dir() {
            self.bat_dau_dem(ctx);
            return;
        }
        match self.license.quyet_dinh(ChucNang::Dem) {
            QuyetDinh::Cho => self.hop_xn_dem = true,
            qd => self.hop_license = Some(HopLicense::moi(qd)),
        }
    }

    /// Vẽ hộp phù hợp với trạng thái hiện tại (xác nhận, đang đếm hoặc xong).
    pub(super) fn hop_dem_rh(&mut self, ctx: &egui::Context) {
        self.hop_xac_nhan_rh(ctx);
        self.hop_dang_dem_rh(ctx);
        self.hop_xong_rh(ctx);
    }

    /// Hộp xác nhận: tóm tắt việc sắp làm (thư mục, số file PDF, tuỳ chọn kiểm tra, nơi ghi kết quả).
    fn hop_xac_nhan_rh(&mut self, ctx: &egui::Context) {
        if !self.hop_xn_dem {
            return;
        }
        let tm = self.thu_muc.trim().to_string();
        let so_pdf = match self.so_pdf {
            Some(n) => format!("*{}* file", so_nguyen(n)),
            None if self.quet_pdf.is_some() => "đang quét…".to_string(),
            None => "chưa biết".to_string(),
        };
        let bat_tat = |b: bool| if b { "bật" } else { "tắt" };
        let luu = dem_pdf::duong_dan_luu_mac_dinh(&tm);
        let hang = [
            ("Thư mục", format!("*{tm}*")),
            ("File PDF", so_pdf),
            ("Kiểm tra thêm", format!("chữ ký số: *{}* · DPI: *{}*", bat_tat(self.kiem_tra_ky), bat_tat(self.kiem_tra_dpi))),
            ("Lưu kết quả", format!("*{}*\nkèm file chi tiết (_chitiet); ghi đè nếu đã có.", luu.display())),
        ];
        let khong_co_pdf = self.so_pdf == Some(0);
        let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Đếm", KieuNutHop::Chinh).icon("chay_net")];
        let kq = ht::hop(
            ctx,
            "dem_xac_nhan_rh",
            "Đếm trang A4",
            |ui| {
                if khong_co_pdf {
                    ht::bao(ui, KieuBao::Vang, "Thư mục này không có file *PDF* nào.");
                }
                ht::kv(ui, &hang);
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(1)) => {
                self.hop_xn_dem = false;
                self.bat_dau_dem(ctx);
            }
            Some(_) => self.hop_xn_dem = false,
            None => {}
        }
    }

    /// Hộp "Đang đếm": phần trăm theo file, file vừa đọc, số trang / cảnh báo / lỗi, thời gian và ước còn lại, nút Dừng.
    /// ✕ chỉ ẩn hộp (việc đếm vẫn chạy, hàng thư mục có nút Dừng).
    fn hop_dang_dem_rh(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.dang_dem else { return };
        if self.an_hop_dang_dem {
            return;
        }
        let (dung, bat_dau, thu_muc) = (Arc::clone(&d.dung), d.bat_dau, d.thu_muc.clone());
        let da_bam_dung = dung.load(Ordering::Relaxed);
        let tk = &self.thong_ke;
        let (phan, so_phu) = match self.tien_do {
            Some((xong, tong)) if tong > 0 => (xong as f32 / tong as f32, format!("{}/{} file", so_nguyen(xong), so_nguyen(tong))),
            Some(_) => (1.0, "không có file PDF".to_string()),
            None => (0.0, "đang tìm file…".to_string()),
        };
        let dang_lam = match (&self.tien_do, &self.file_cuoi) {
            (Some(_), Some((duong_dan, _))) => duong_dan.clone(),
            _ if !self.trang_thai.is_empty() => self.trang_thai.clone(),
            _ => "…".to_string(),
        };
        let da_doc = format!("Đã đọc: {} trang · {} cảnh báo · lỗi: {}", so_nguyen(tk.trang), so_nguyen(tk.canh_bao), so_nguyen(tk.loi));
        let tg = bat_dau.elapsed();
        let giay = tg.as_secs_f64().max(0.001);
        let thoi_gian = match self.tien_do {
            Some((xong, tong)) if xong > 0 && tong > xong => {
                let con = std::time::Duration::from_secs_f64(giay / xong as f64 * (tong - xong) as f64);
                let xong_luc = (chrono::Local::now() + chrono::Duration::from_std(con).unwrap_or_default()).format("%H:%M");
                format!("Đã chạy {} · còn ~{} (xong {xong_luc}) · {} trang/giây", gio_phut_giay(tg), gio_phut_giay(con), so_nguyen((tk.trang as f64 / giay).round() as usize))
            }
            _ => format!("Đã chạy {} · còn: đang tính…", gio_phut_giay(tg)),
        };
        let tieu_de = format!("{} {}…", if da_bam_dung { "Đang dừng đếm" } else { "Đang đếm" }, ten_cuoi(&thu_muc));
        let nut_dung = [NutHop::moi("Dừng", KieuNutHop::Do).icon("dung")];
        let nut: &[NutHop] = if da_bam_dung { &[] } else { &nut_dung };
        let kq = ht::hop(
            ctx,
            "dem_dang_chay_rh",
            &tieu_de,
            |ui| {
                ht::tien_do(ui, phan, rh::mau_cn(ui.ctx(), rh::M_DEM).m, &so_phu, &dang_lam);
                ht::ghi_chu(ui, &da_doc, rh::CHU_PHU);
                ht::ghi_chu(ui, &thoi_gian, rh::CHU_PHU);
            },
            if da_bam_dung { "Đang dừng; phần đã đếm được giữ." } else { "Có thể dừng giữa chừng; phần đã đếm được giữ." },
            nut,
        );
        match kq {
            Some(KetQuaHop::Nut(_)) => dung.store(true, Ordering::Relaxed),
            Some(KetQuaHop::Dong) => self.an_hop_dang_dem = true,
            None => {}
        }
    }

    /// Hộp "Đã đếm xong": kết quả, nơi ghi file, lỗi ghi file; Mở kết quả, Copy dữ liệu, Đóng.
    fn hop_xong_rh(&mut self, ctx: &egui::Context) {
        let Some(tb) = &self.thong_bao else { return };
        let canh_bao = self.thong_ke.canh_bao;
        let mut hang = vec![
            ("Số file PDF", format!("*{}* (đếm) · *{}* (lỗi)", so_nguyen(tb.so_file_dem), so_nguyen(tb.so_file_loi))),
            ("Số trang", format!("*{}* (không quy) / *{}* (quy A4)", so_nguyen(tb.so_trang), so_thuc(tb.quy_a4))),
        ];
        if canh_bao > 0 {
            hang.push(("Cảnh báo", format!("*{}* trang sát ngưỡng khổ hoặc DPI thấp", so_nguyen(canh_bao))));
        }
        hang.push(("Thời gian đếm", format!("*{}*", thoi_gian_phut_giay(tb.thoi_gian))));
        if let Ok(p) = &tb.ket_qua {
            hang.push(("Đã ghi", format!("*{}*\nkèm file chi tiết (_chitiet) cạnh file này.", p.display())));
        }
        let loi_ghi = tb.ket_qua.as_ref().err().cloned();
        let tieu_de = format!("{} {}", if tb.da_dung { "Đã dừng đếm" } else { "Đã đếm xong" }, tb.ten_thu_muc);
        let duong_dan: Option<PathBuf> = tb.ket_qua.as_ref().ok().cloned();
        let co_telegram = self.co_telegram;
        let chep = self.ket_qua_chep.clone();

        let mut viec = Vec::new();
        let mut nut = Vec::new();
        if duong_dan.is_some() {
            viec.push(ViecXong::MoKetQua);
            nut.push(NutHop::moi("Mở kết quả", KieuNutHop::VienXanh));
        }
        if chep.is_some() {
            viec.push(ViecXong::Chep);
            nut.push(NutHop::moi("Copy dữ liệu", KieuNutHop::Vien));
        }
        viec.push(ViecXong::Dong);
        nut.push(NutHop::moi("Đóng", KieuNutHop::Chinh));

        let kq = ht::hop(
            ctx,
            "dem_xong_rh",
            &tieu_de,
            |ui| {
                ht::kv(ui, &hang);
                if let Some(e) = &loi_ghi {
                    ht::bao(ui, KieuBao::Do, e);
                }
                if co_telegram {
                    // Báo công khai cho người dùng: app gửi thống kê sử dụng về quản trị viên
                    ht::ghi_chu(ui, THONG_BAO_THONG_KE, rh::CHU_PHU);
                }
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(i)) => match viec[i] {
                ViecXong::MoKetQua => {
                    if let Some(p) = &duong_dan {
                        mo_bang_he_dieu_hanh(p);
                    }
                    self.thong_bao = None;
                }
                ViecXong::Chep => {
                    if let Some(s) = chep {
                        ctx.copy_text(s);
                    }
                }
                ViecXong::Dong => self.thong_bao = None,
            },
            Some(KetQuaHop::Dong) => self.thong_bao = None,
            None => {}
        }
    }
}
