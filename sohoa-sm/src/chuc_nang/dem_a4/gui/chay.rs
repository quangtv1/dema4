//! Chạy đếm: chọn thư mục (quét số PDF nền), luồng đếm, nhận sự kiện, lưu kết quả và popup xong.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;

use super::{DaXong, DangDem, ThongBaoXong, UngDung, SU_KIEN_MOI_KHUNG};
use crate::chung::pdf::dem::{self as dem_pdf, KetQuaDem, SuKien};
use crate::giao_dien::dinh_dang::so_nguyen;

impl UngDung {
    pub(crate) fn chon_thu_muc(&mut self, thu_muc: String, ctx: &egui::Context) {
        self.thu_muc = thu_muc;
        self.xoa_ket_qua();
        let tm = self.thu_muc.trim().to_string();
        if !Path::new(&tm).is_dir() {
            return;
        }
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (bo, _nhan_bo) = mpsc::channel();
            let _ = gui.send(dem_pdf::tim_file_pdf(&tm, &AtomicBool::new(false), &bo).len());
            ctx.request_repaint();
        });
        self.quet_pdf = Some(nhan);
    }

    pub(super) fn nhan_so_pdf(&mut self) {
        let Some(n) = &self.quet_pdf else { return };
        match n.try_recv() {
            Ok(so) => {
                self.so_pdf = Some(so);
                self.quet_pdf = None;
            }
            Err(TryRecvError::Disconnected) => self.quet_pdf = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    pub(crate) fn bat_dau_dem(&mut self, ctx: &egui::Context) {
        let thu_muc = self.thu_muc.trim().to_string();
        if thu_muc.is_empty() {
            self.trang_thai = "Lỗi: hãy chọn thư mục chứa file PDF".into();
            return;
        }
        if !Path::new(&thu_muc).is_dir() {
            self.trang_thai = format!("Lỗi: không tìm thấy thư mục {thu_muc}");
            return;
        }
        let lan = match self.license.bat_dau(crate::chung::license::ChucNang::Dem) {
            Ok(l) => l,
            Err(qd) => {
                self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(qd));
                return;
            }
        };
        let quy_tac = self.quy_tac;

        self.xoa_ket_qua();
        self.hop_xn_dem = false;
        self.an_hop_dang_dem = false;
        self.trang_thai = "Đang tìm file PDF…".into();

        let (gui, nhan) = mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let (tm, dung_luong, ctx, kiem_tra_dpi, kiem_tra_ky) = (thu_muc.clone(), Arc::clone(&dung), ctx.clone(), self.kiem_tra_dpi, self.kiem_tra_ky);
        std::thread::spawn(move || {
            dem_pdf::dem_thu_muc(&tm, quy_tac, kiem_tra_dpi, kiem_tra_ky, &dung_luong, &gui);
            ctx.request_repaint();
        });
        self.quy_tac_da_dung = Some(quy_tac);
        self.dang_dem = Some(DangDem { nhan, dung, thu_muc, bat_dau: Instant::now(), lan });
    }

    /// Nhận kết quả từ luồng đếm; trả về kết quả cuối cùng khi đếm xong
    pub(super) fn nhan_su_kien(&mut self) -> Option<(KetQuaDem, DaXong)> {
        let dang_dem = self.dang_dem.as_ref()?;
        let mut moi = Vec::new();
        let mut xong = None;
        let mut mat_ket_noi = false;
        for _ in 0..SU_KIEN_MOI_KHUNG {
            match dang_dem.nhan.try_recv() {
                Ok(SuKien::Dong(s)) => moi.push(s),
                Ok(SuKien::DangTim(n)) => self.trang_thai = format!("Đang tìm file PDF… đã thấy {}", so_nguyen(n)),
                Ok(SuKien::TienDo(d, t)) => self.tien_do = Some((d, t)),
                Ok(SuKien::Xong(kq)) => {
                    xong = Some(kq);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    mat_ket_noi = true;
                    break;
                }
            }
        }
        for s in moi {
            self.them_dong(s);
        }
        if self.tien_do.is_some() {
            self.trang_thai.clear();
        }
        if mat_ket_noi {
            if let Some(dd) = self.dang_dem.take() {
                self.license.ket_thuc(&dd.lan, false);
            }
            self.trang_thai = "Lỗi: luồng đếm dừng bất thường".into();
            return None;
        }
        let kq = xong?;
        let dd = self.dang_dem.take()?;
        // Có kết quả là tính lượt (kể cả Dừng giữa chừng); không đếm được file nào → hoàn lượt
        self.license.ket_thuc(&dd.lan, !kq.dong_tong_hop.is_empty());
        let (thoi_gian, da_dung) = (dd.bat_dau.elapsed(), dd.dung.load(Ordering::Relaxed));
        Some((kq, DaXong { thu_muc: dd.thu_muc, thoi_gian, da_dung }))
    }

    /// Tự lưu vào <thư mục>/<tên thư mục>_dem.txt (ghi đè nếu đã có) rồi mở popup tóm tắt
    pub(super) fn luu_va_thong_bao(&mut self, kq: &KetQuaDem, xong: DaXong) {
        self.ket_qua_chep = Some(kq.tong_hop.trim_start_matches('\n').to_string());
        self.thoi_gian_dem = Some(xong.thoi_gian);
        self.da_dung_lan_cuoi = xong.da_dung;
        self.da_dem = Some((xong.thu_muc.clone(), kq.quy_a4.unwrap_or(0.0), kq.dong_tong_hop.len()));
        let duong_dan = dem_pdf::duong_dan_luu_mac_dinh(&xong.thu_muc);
        let ket_qua = match dem_pdf::luu_ket_qua(kq, &duong_dan) {
            Ok(_) => Ok(duong_dan),
            Err(e) => {
                self.trang_thai = format!("Lỗi khi ghi file {}: {e}", duong_dan.display());
                Err(format!("Không ghi được file kết quả: {e}"))
            }
        };
        // Gửi số liệu lên trạm ở luồng riêng (trạm ghi Sheet + xếp tin Telegram); chạy ngầm, im lặng khi lỗi.
        // Popup có dòng báo app gửi thống kê. Test (kể cả chụp ảnh màn hình) không gọi trạm thật
        let so_lieu = crate::chung::tram::so_lieu_dem(&xong.thu_muc, kq, xong.thoi_gian);
        self.co_telegram = self.license.thong_ke("thong_ke_dem", move |_| so_lieu);
        let ten_thu_muc = Path::new(xong.thu_muc.trim_end_matches(['/', '\\'])).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(xong.thu_muc);
        self.thong_bao = Some(ThongBaoXong {
            ten_thu_muc,
            so_file_dem: kq.dong_tong_hop.len(),
            so_file_loi: kq.so_file_loi,
            so_trang: kq.tong_so_trang,
            quy_a4: kq.quy_a4.unwrap_or(0.0),
            thoi_gian: xong.thoi_gian,
            da_dung: xong.da_dung,
            ket_qua,
        });
    }
}
