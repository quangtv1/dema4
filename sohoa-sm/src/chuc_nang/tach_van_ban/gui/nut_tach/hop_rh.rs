//! Hộp của nút Tách ở mẫu Red Hat Console: xác nhận → đang tách → xong, cùng hai hộp hỏi (còn trang Nghi, nhãn chưa lưu).
//! Việc tách vẫn do `bat_dau_tach` / `nhan_ket_qua_tach` chạy; ở đây chỉ vẽ hộp và chuyển lựa chọn thành lời gọi cũ.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui;

use super::ManTach;
use crate::chung::cau_hinh::CauHinh;
use crate::chuc_nang::tach_van_ban::gui::bang_trang::Loc;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen, so_thuc, thoi_gian_phut_giay};
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

impl ManTach {
    /// Bấm "Tách" ở thanh dưới: còn trang Nghi thì báo ngay (hộp "Chưa tách được"), không thì mở hộp xác nhận.
    pub(in crate::chuc_nang::tach_van_ban::gui) fn bam_nut_tach_rh(&mut self, cfg: &CauHinh) {
        let (nt, nx, nc) = self.bang.as_ref().map_or((0, 0, 0), |b| b.con_nghi());
        if nt + nx + nc > 0 {
            self.bam_tach(cfg);
        } else {
            self.hop_xn_tach = true;
        }
    }

    /// Hộp xác nhận: tóm tắt việc sắp làm (hồ sơ, văn bản, trang giữ / bỏ, tên file, nơi lưu).
    pub(super) fn hop_xac_nhan_tach_rh(&mut self, ctx: &egui::Context, cfg: &mut CauHinh) {
        if !self.hop_xn_tach {
            self.cho_goi_roi_tach = false;
            return;
        }
        let co_goi = crate::giao_dien::goi_doc_chu::co_goi();
        // Bấm "Tải mô hình rồi tách": gói vừa sẵn sàng → tách luôn
        if self.cho_goi_roi_tach && co_goi && cfg.tao_pdf_2_lop {
            self.cho_goi_roi_tach = false;
            self.hop_xn_tach = false;
            self.bam_tach(cfg);
            return;
        }
        let Some(tong) = self.tong_thong_tin(&cfg.quy_tac()) else {
            self.hop_xn_tach = false;
            return;
        };
        let Some(b) = &self.bang else {
            self.hop_xn_tach = false;
            return;
        };
        let (index, trang, da_xoa) = (b.tong.index as usize, b.tong.trang as usize, b.tong.da_xoa as usize);
        let ra = cfg.thu_muc_dich_tach(Path::new(self.thu_muc.trim()));
        let ghi_ra = cfg.ghi_ra;
        let noi_ghi = match &ra {
            Ok(_) if ghi_ra.canh_goc() => format!("*Cạnh file gốc* · {}\n{}.", ghi_ra.ten(), ghi_ra.mo_ta()),
            Ok(p) => format!("*{}* · {}\n{}; file gốc không bị sửa.", p.display(), ghi_ra.ten(), ghi_ra.mo_ta()),
            Err(e) => e.clone(),
        };
        let mut ten_vb = cfg.mau_ten.clone();
        if cfg.so_bat_dau != 1 {
            ten_vb += &format!(" · bắt đầu từ {}", cfg.so_bat_dau);
        }
        if cfg.giu_ten_1vb {
            ten_vb += " · hồ sơ 1 văn bản giữ tên gốc";
        }
        let mut hang = vec![
            ("Hồ sơ", format!("*{}* hồ sơ PDF", so_nguyen(b.ho_so.len()))),
            ("Văn bản tạo ra", format!("*{}* văn bản", so_nguyen(tong.so_van_ban))),
            ("Trang", format!("giữ *{}* · bỏ *{}* ({} tờ index, {} trang trắng, {} trang đã xoá)", so_nguyen(tong.so_trang), so_nguyen(index + trang + da_xoa), so_nguyen(index), so_nguyen(trang), so_nguyen(da_xoa))),
        ];
        // Chip Cắt nâng cao không lưu: nhắc lại ngay trước khi tách để khỏi quên chip còn bật
        if b.cat().co_chip() {
            hang.push(("Cắt nâng cao", format!("*{}* — mỗi văn bản chỉ lấy các trang này", b.cat().tom_tat())));
        }
        hang.push(("Tên văn bản", ten_vb));
        hang.push(("Lưu vào", noi_ghi));
        if cfg.tao_pdf_2_lop {
            hang.push(("PDF 2 lớp", "*xoá lớp chữ cũ, đọc lại toàn bộ trang scan* bằng mô hình tiếng Việt (~1–2 giây mỗi trang scan); trang sinh từ máy giữ nguyên".to_string()));
        }
        let can_tai = cfg.tao_pdf_2_lop && !co_goi;
        let chu_tach = if !can_tai { "Tách" } else if self.cho_goi_roi_tach { "Đang tải mô hình…" } else { "Tải mô hình rồi tách" };
        let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi(chu_tach, KieuNutHop::Chinh).icon("chay_net")];
        // Ô liên kết 2 chiều với Cấu hình Tách: đổi ở đây là đổi và lưu cấu hình
        let mut hai_lop = cfg.tao_pdf_2_lop;
        let kq = ht::hop(
            ctx,
            "tach_xac_nhan_rh",
            "Tách văn bản",
            |ui| {
                ht::bao(ui, KieuBao::Xanh, "Đã duyệt hết trang *Nghi trắng* và *Nghi xoay*.");
                ht::kv(ui, &hang);
                ui.add_space(6.0);
                ui.checkbox(&mut hai_lop, "Tạo PDF 2 lớp").on_hover_text("Bật: trang scan xoá hết lớp chữ cũ, đọc lại từ đầu bằng mô hình tiếng Việt và ghi lớp chữ ẩn mới. Tắt: tách như hiện tại (giữ lớp chữ sẵn có). Cùng ô với Cấu hình Tách → 4. PDF 2 lớp.");
                if can_tai {
                    ui.label("Cần tải mô hình tiếng Việt (~8 MB) một lần trước khi tách.");
                    crate::giao_dien::goi_doc_chu::hang_tai(ui, 220.0);
                }
            },
            "",
            &nut,
        );
        if hai_lop != cfg.tao_pdf_2_lop {
            cfg.tao_pdf_2_lop = hai_lop;
            let _ = crate::chung::cau_hinh::ghi(cfg);
        }
        match kq {
            Some(KetQuaHop::Nut(1)) if can_tai => {
                // Tải xong tự tách (xem đầu hàm); hộp vẫn mở để thấy tiến độ
                crate::chung::phan_tich::goi_mo_hinh_chu::bat_dau_tai(crate::chung::phan_tich::goi_mo_hinh_chu::GOI_PDF_2_LOP);
                self.cho_goi_roi_tach = true;
            }
            Some(KetQuaHop::Nut(1)) => {
                self.hop_xn_tach = false;
                self.bam_tach(cfg);
            }
            Some(_) => {
                self.hop_xn_tach = false;
                self.cho_goi_roi_tach = false;
            }
            None => {}
        }
    }

    /// Hộp "Chưa tách được" (còn trang Nghi) và "Nhãn chưa lưu" (lưu bằng tay).
    pub(super) fn hop_hoi_tach_rh(&mut self, ctx: &egui::Context, cfg: &CauHinh) {
        if let Some((nt, nx, nc)) = self.chua_tach {
            let mut con = Vec::new();
            if nt > 0 {
                con.push(format!("*{nt}* trang *Nghi trắng*"));
            }
            if nx > 0 {
                con.push(format!("*{nx}* trang *Nghi xoay*"));
            }
            if nc > 0 {
                con.push(format!("*{nc}* trang *Nghi cắt*"));
            }
            let noi_dung = format!("Còn {} chưa duyệt. Duyệt hết (Nghi trắng: Enter / B / C / I · Nghi xoay: Xác nhận và tiếp · Nghi cắt: Enter / S / C) rồi bấm Tách lại.", con.join(", "));
            let mut ds = vec![(NutHop::moi("Đóng", KieuNutHop::Vien), None)];
            if nc > 0 {
                ds.push((NutHop::moi("Duyệt Nghi cắt", KieuNutHop::Vien), Some(Loc::NghiTach)));
            }
            if nx > 0 {
                ds.push((NutHop::moi("Duyệt Nghi xoay", KieuNutHop::Vien), Some(Loc::NghiXoay)));
            }
            if nt > 0 {
                ds.push((NutHop::moi("Duyệt Nghi trắng", KieuNutHop::Chinh), Some(Loc::NghiTrang)));
            }
            let nut: Vec<NutHop> = ds.iter().map(|d| d.0).collect();
            match ht::hop(ctx, "tach_chua_duoc_rh", "Chưa tách được", |ui| ht::bao(ui, KieuBao::Vang, &noi_dung), "", &nut) {
                Some(KetQuaHop::Nut(i)) => {
                    self.chua_tach = None;
                    if let Some(l) = ds[i].1 {
                        self.mo_duyet(l);
                    }
                }
                Some(KetQuaHop::Dong) => self.chua_tach = None,
                None => {}
            }
        }
        if self.hoi_luu_tach {
            let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Bỏ", KieuNutHop::Vien), NutHop::moi("Lưu", KieuNutHop::Chinh)];
            let kq = ht::hop(ctx, "tach_hoi_luu_rh", "Nhãn chưa lưu", |ui| ht::doan(ui, "Có thay đổi nhãn chưa ghi vào index_and_blank.txt. Lưu trước khi tách?"), "", &nut);
            if let Some(kq) = kq {
                self.hoi_luu_tach = false;
                match kq {
                    KetQuaHop::Nut(2) => {
                        self.luu_nhan();
                        self.bat_dau_tach(cfg);
                    }
                    KetQuaHop::Nut(1) => self.bat_dau_tach(cfg),
                    _ => {}
                }
            }
        }
    }

    /// Hộp "Đang tách": phần trăm theo văn bản, văn bản đang tạo, đã xong, lỗi, thời gian / ước còn lại, tốc độ, nút Dừng.
    /// ✕ chỉ ẩn hộp (việc tách vẫn chạy, thanh dưới có nút Dừng).
    pub(super) fn hop_dang_tach_rh(&mut self, ctx: &egui::Context) {
        let Some(t) = &self.tach else { return };
        if self.an_hop_dang_tach {
            return;
        }
        let td = &t.tien_do;
        let lay = |a: &std::sync::atomic::AtomicUsize| a.load(Ordering::Relaxed);
        let (hs_xong, vb_xong, loi) = (lay(&td.hs_xong), lay(&td.vb_xong), lay(&td.loi));
        let (trang_ghi, byte_ghi) = (lay(&td.trang_ghi), td.byte_ghi.load(Ordering::Relaxed));
        let (trang_tron, byte_tron) = (lay(&td.trang_tron), td.byte_tron.load(Ordering::Relaxed));
        let mb = |b: u64| so_nguyen((b as f64 / 1_048_576.0).round() as usize);
        let phan = if t.tong_vb > 0 { vb_xong as f32 / t.tong_vb as f32 } else { hs_xong as f32 / t.tong.max(1) as f32 };
        let so_phu = format!("{}/{} hồ sơ · {}/{} văn bản", hs_xong, t.tong, so_nguyen(vb_xong), so_nguyen(t.tong_vb));
        let ten_dang = td.ten_dang.lock().map(|s| s.clone()).unwrap_or_default();
        let ten_dang = if ten_dang.is_empty() { "…".to_string() } else { ten_dang };
        let da_xong = format!("Đã xong: {hs_xong} hồ sơ · {} trang · {} MB · lỗi: {loi}", so_nguyen(trang_tron), mb(byte_tron));
        let tg = t.bat_dau.elapsed();
        let giay = tg.as_secs_f64().max(0.001);
        let thoi_gian = if trang_ghi > 0 {
            let con = Duration::from_secs_f64(giay / trang_ghi as f64 * t.tong_trang.saturating_sub(trang_ghi) as f64);
            let xong_luc = (chrono::Local::now() + chrono::Duration::from_std(con).unwrap_or_default()).format("%H:%M");
            format!(
                "Đã chạy {} · còn ~{} (xong {xong_luc}) · {} trang/giây · {} MB/giây",
                gio_phut_giay(tg),
                gio_phut_giay(con),
                (trang_ghi as f64 / giay).round() as usize,
                so_thuc(byte_ghi as f64 / 1_048_576.0 / giay)
            )
        } else {
            format!("Đã chạy {} · còn: đang tính…", gio_phut_giay(tg))
        };
        let tieu_de = format!("Đang tách {}…", t.ten_thu_muc);
        let nut = [NutHop::moi("Dừng", KieuNutHop::Do).icon("dung")];
        let kq = ht::hop(
            ctx,
            "tach_dang_chay_rh",
            &tieu_de,
            |ui| {
                ht::tien_do(ui, phan, rh::M_TACH.m, &so_phu, &ten_dang);
                ht::ghi_chu(ui, &da_xong, rh::CHU_PHU);
                ht::ghi_chu(ui, &thoi_gian, rh::CHU_PHU);
            },
            "Có thể dừng giữa chừng; phần đã xong được giữ.",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(_)) => self.dung_tach(),
            Some(KetQuaHop::Dong) => self.an_hop_dang_tach = true,
            None => {}
        }
    }

    /// Hộp "Đã tách xong": kết quả, cảnh báo / lỗi, Mở log, Mở thư mục, Đóng.
    pub(super) fn hop_tach_xong_rh(&mut self, ctx: &egui::Context) {
        let Some(x) = &self.xong_tach else { return };
        let s = &x.so_lieu;
        let ho_so = format!("*{}*{}", so_nguyen(s.ho_so), if s.ho_so_loi > 0 { format!(" ({} lỗi)", s.ho_so_loi) } else { String::new() });
        let hang = [
            ("Hồ sơ", ho_so),
            ("Văn bản", format!("*{}* ({} trang)", so_nguyen(s.van_ban), so_nguyen(s.so_trang))),
            ("Trang bỏ", format!("{} index · {} trắng", so_nguyen(s.bo_index), so_nguyen(s.bo_trang))),
            ("Sao nguyên", format!("{} hồ sơ (chép nguyên file)", so_nguyen(s.sao_nguyen))),
            ("Thời gian", format!("*{}*", thoi_gian_phut_giay(x.thoi_gian))),
            ("Thư mục kết quả", format!("*{}*", x.ra.display())),
        ];
        let khong_xoa = (!x.khong_xoa.is_empty()).then(|| {
            let ds: Vec<String> = x.khong_xoa.iter().take(3).map(|p| p.display().to_string()).collect();
            let them = if x.khong_xoa.len() > 3 { format!(" … (+{})", x.khong_xoa.len() - 3) } else { String::new() };
            format!("Không xoá được {} file cũ (có thể đang mở): {}{them} — đóng file rồi xoá tay hoặc Tách lại.", x.khong_xoa.len(), ds.join("; "))
        });
        let mut loi: Vec<String> = x.loi.iter().take(5).cloned().collect();
        if x.loi.len() > 5 {
            loi.push(format!("… và {} lỗi khác — bấm Mở log để xem đủ.", x.loi.len() - 5));
        }
        let canh_bao = (x.so_canh_bao > 0).then(|| format!("{} cảnh báo (trang không xoá được ghim, dải chỉ có trang trắng, hồ sơ 0 trang) — xem trong log.", x.so_canh_bao));
        let tieu_de = format!("{}{}", if x.da_dung { "Đã dừng tách " } else { "Đã tách xong " }, x.ten_thu_muc);
        let nut = [NutHop::moi("Mở log", KieuNutHop::VienXanh), NutHop::moi("Mở thư mục", KieuNutHop::VienXanh), NutHop::moi("Đóng", KieuNutHop::Chinh)];
        let kq = ht::hop(
            ctx,
            "tach_xong_rh",
            &tieu_de,
            |ui| {
                ht::kv(ui, &hang);
                if let Some(c) = &khong_xoa {
                    ht::bao(ui, KieuBao::Do, c);
                }
                for l in &loi {
                    ht::bao(ui, KieuBao::Do, l);
                }
                if let Some(c) = &canh_bao {
                    ht::ghi_chu(ui, c, rh::CHU_PHU);
                }
                if x.co_telegram {
                    ht::ghi_chu(ui, "Thông tin tách thư mục đã được ghi lại", rh::CHU_PHU);
                }
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(0)) => mo_bang_he_dieu_hanh(&x.log),
            Some(KetQuaHop::Nut(1)) => mo_bang_he_dieu_hanh(&x.ra),
            Some(_) => self.xong_tach = None,
            None => {}
        }
    }
}
