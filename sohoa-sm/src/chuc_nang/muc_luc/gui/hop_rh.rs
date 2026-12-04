//! Hộp của nút Sinh mục lục ở mẫu Red Hat Console: xác nhận → đang sinh → đã sinh (`hop_thuc_hien`). Việc sinh vẫn do
//! `bam_sinh` / `nhan_sinh` chạy; ở đây chỉ vẽ hộp và chuyển lựa chọn thành lời gọi cũ.

use std::path::Path;
use std::sync::atomic::Ordering;

use eframe::egui;

use super::{ten_mau, ManMucLuc};
use crate::chung::cau_hinh::CauHinhMucLuc;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen, thoi_gian_phut_giay};
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

fn ten_file(file: &str) -> String {
    Path::new(file.trim()).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

impl ManMucLuc {
    /// Hộp xác nhận: biến chưa ghép (nếu có), số hồ sơ, mẫu, tên file, file đã có, nơi lưu.
    pub(super) fn hop_xac_nhan_sinh_rh(&mut self, ctx: &egui::Context, cfg: &CauHinhMucLuc) {
        if !self.hop_xn_sinh {
            return;
        }
        if !self.co_the_sinh() {
            self.hop_xn_sinh = false;
            return;
        }
        let n = self.kq.ho_so.len();
        let chua = &self.kq.bien_chua_ghep;
        let canh_bao = (!chua.is_empty()).then(|| {
            let ds: Vec<&str> = chua.iter().take(4).map(String::as_str).collect();
            format!("Còn *{} biến chưa ghép* ({}{}): giữ nguyên dạng {{biến}} trong file kết quả.", chua.len(), ds.join(", "), if chua.len() > 4 { ", …" } else { "" })
        });
        let hang = [
            ("Hồ sơ", format!("*{}* hồ sơ → {} file DOCX", so_nguyen(n), so_nguyen(n))),
            ("Mẫu", ten_mau(&self.mau_chon)),
            ("Tên file", cfg.mau_ten.clone()),
            ("File đã có", if cfg.ghi_de { "Ghi đè" } else { "Bỏ qua" }.to_string()),
            ("Lưu vào", format!("*{}*", self.thu_muc_ra(cfg).display())),
        ];
        let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Sinh mục lục", KieuNutHop::Chinh).icon("chay_net")];
        let kq = ht::hop(
            ctx,
            "ml_xac_nhan_rh",
            "Sinh mục lục",
            |ui| {
                if let Some(c) = &canh_bao {
                    ht::bao(ui, KieuBao::Vang, c);
                }
                ht::kv(ui, &hang);
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(1)) => {
                self.hop_xn_sinh = false;
                self.bam_sinh(cfg);
            }
            Some(_) => self.hop_xn_sinh = false,
            None => {}
        }
    }

    /// Hộp "Đang sinh": phần trăm theo hồ sơ, hồ sơ đang tạo, mẫu, thời gian, nút Dừng. ✕ chỉ ẩn hộp (việc sinh vẫn chạy,
    /// thanh dưới có nút Dừng).
    pub(super) fn hop_dang_sinh_rh(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.sinh else { return };
        if self.an_hop_sinh {
            return;
        }
        let xong = s.i.min(s.tong);
        let phan = xong as f32 / s.tong.max(1) as f32;
        let tg = s.bat_dau.elapsed();
        let con = if xong > 0 { format!(" · còn ~{}", gio_phut_giay(tg.mul_f64((s.tong - xong) as f64 / xong as f64))) } else { String::new() };
        let thoi_gian = format!("Đã chạy {}{con}", gio_phut_giay(tg));
        let mau = format!("{} · nhóm theo {}", ten_mau(&self.mau_chon), self.rb.cot_nhom);
        let ra = format!("Ghi ra: {}", s.thu_muc.display());
        let so_phu = format!("{}/{} hồ sơ", so_nguyen(xong), so_nguyen(s.tong));
        let tieu_de = format!("Đang sinh mục lục {}…", ten_file(&self.file));
        let nut = [NutHop::moi("Dừng", KieuNutHop::Do).icon("dung")];
        let kq = ht::hop(
            ctx,
            "ml_dang_sinh_rh",
            &tieu_de,
            |ui| {
                ht::tien_do(ui, phan, rh::M_MUC_LUC.m, &so_phu, &s.ten);
                ht::ghi_chu(ui, &mau, rh::CHU_PHU);
                ht::ghi_chu(ui, &thoi_gian, rh::CHU_PHU);
                ht::ghi_chu(ui, &ra, rh::CHU_PHU);
            },
            "Có thể dừng giữa chừng; phần đã xong được giữ.",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(_)) => s.dung.store(true, Ordering::Relaxed),
            Some(KetQuaHop::Dong) => self.an_hop_sinh = true,
            None => {}
        }
    }

    /// Hộp "Đã sinh mục lục": số file, hồ sơ, lỗi, thời gian, thư mục kết quả; Mở thư mục, Đóng.
    pub(super) fn hop_da_sinh_rh(&mut self, ctx: &egui::Context) {
        let Some(x) = &self.da_sinh else { return };
        let tk = &x.tk;
        let pdf = if tk.pdf > 0 { format!(" · *{}* PDF", so_nguyen(tk.pdf)) } else { String::new() };
        let file_ra = format!("*{}* ghi ra{pdf}, *{}* bỏ qua", so_nguyen(tk.docx), so_nguyen(tk.bo_qua));
        let hang = [
            ("File ra", file_ra),
            ("Hồ sơ", format!("*{}* hồ sơ · {} văn bản", so_nguyen(x.tong), so_nguyen(x.van_ban))),
            ("Lỗi", format!("*{}*", tk.loi.len())),
            ("Thời gian", format!("*{}*", thoi_gian_phut_giay(tk.thoi_gian))),
            ("Thư mục kết quả", format!("*{}*", x.thu_muc.display())),
        ];
        let loi: Vec<String> = tk.loi.iter().take(5).map(|(f, l)| format!("{f}: {l}")).collect();
        let tieu_de = format!("{}{}", if tk.da_dung { "Đã dừng sinh mục lục " } else { "Đã sinh mục lục " }, ten_file(&self.file));
        let nut = [NutHop::moi("Mở thư mục", KieuNutHop::VienXanh), NutHop::moi("Đóng", KieuNutHop::Chinh)];
        let kq = ht::hop(
            ctx,
            "ml_da_sinh_rh",
            &tieu_de,
            |ui| {
                ht::kv(ui, &hang);
                for l in &loi {
                    ht::bao(ui, KieuBao::Do, l);
                }
                if x.co_telegram {
                    ht::ghi_chu(ui, "Thông tin sinh mục lục đã được ghi lại", rh::CHU_PHU);
                }
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(0)) => mo_bang_he_dieu_hanh(&x.thu_muc),
            Some(_) => self.da_sinh = None,
            None => {}
        }
    }
}
