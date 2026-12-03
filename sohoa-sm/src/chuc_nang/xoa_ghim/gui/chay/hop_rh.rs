//! Hộp "Đang thực hiện" và "Đã xong" ở mẫu Red Hat Console, vẽ bằng hộp chung `giao_dien::hop_thuc_hien`: tiến độ thật
//! theo số file đã xong, rồi bảng kết quả (số file, trang, thời gian, nơi lưu) với nút Mở thư mục kết quả / Mở ở Tách.
//! Là mô-đun con của `chay` để đọc thẳng trạng thái chạy; việc chạy và nhận kết quả vẫn do `chay` làm.

use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui;

use super::{CheDoLuu, DaChay, ManXoaGhim};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen, thoi_gian_phut_giay};
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::rh;

/// Việc ứng với từng nút ở chân hộp kết quả.
#[derive(Clone, Copy)]
enum Viec {
    MoThuMuc,
    MoOTach,
    Dong,
}

impl DaChay {
    /// Tiêu đề hộp kết quả.
    fn tieu_de_rh(&self) -> &'static str {
        if self.da_dung {
            "Đã dừng"
        } else if self.ok == 0 && !self.bo_qua.is_empty() {
            "Không có file nào được xử lý"
        } else if self.ok == 0 {
            "Chưa xử lý được file nào"
        } else {
            "Đã thực hiện xong"
        }
    }

    /// Nơi lưu theo cách lưu lúc chạy.
    fn noi_luu_rh(&self) -> String {
        match self.luu {
            CheDoLuu::ThuMucRieng => format!("*{}*", self.ra.display()),
            CheDoLuu::CanhFileGoc => "Cạnh từng file gốc (…_xoaghim.pdf)".to_string(),
            CheDoLuu::GhiDe => format!("Thay thẳng các file nguồn{}", if self.da_nap_lai { " — đã nạp lại file đang xem" } else { "" }),
        }
    }
}

impl ManXoaGhim {
    /// Hộp "Đang thực hiện…": phần trăm theo số file xong, file đang làm, thời gian đã chạy / ước còn lại, nút Dừng.
    /// Hộp chặn thao tác (như Cổ điển): ✕ / Esc không đóng, chỉ Dừng.
    pub(super) fn hop_dang_chay_rh(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.chay else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let tong = c.viec.len();
        let phan = c.xong as f32 / tong.max(1) as f32;
        let tg = c.bat_dau.elapsed();
        let con = if c.xong > 0 && c.xong < tong { format!(" · còn ~{}", gio_phut_giay(tg.mul_f64((tong - c.xong) as f64 / c.xong as f64))) } else { String::new() };
        let thoi_gian = format!("Đã chạy {}{con}", gio_phut_giay(tg));
        let dem = format!("{} / {} file · {} trang", so_nguyen(c.xong), so_nguyen(tong), so_nguyen(c.trang as usize));
        let dang_lam = c.viec.get(c.xong.min(tong.saturating_sub(1))).and_then(|&i| self.ds.get(i)).and_then(|(n, _)| n.file_name()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let dung = c.dung.clone();
        let dang_dung = dung.load(Ordering::Relaxed);
        let mau = rh::mau_cn(ctx, rh::M_GHIM).m;
        let nut = [NutHop::moi("Dừng", KieuNutHop::Do).icon("dung")];
        let (nut, ghi_chu): (&[NutHop], &str) = if dang_dung { (&[], "Đang dừng — đợi file đang làm…") } else { (&nut, "Dừng sau trang đang làm; file chưa xong không ghi.") };
        let kq = ht::hop(
            ctx,
            "xg_dang_chay_rh",
            "Đang thực hiện…",
            |ui| {
                ht::tien_do(ui, phan, mau, &dem, &dang_lam);
                ht::ghi_chu(ui, &thoi_gian, rh::CHU_PHU);
            },
            ghi_chu,
            nut,
        );
        if matches!(kq, Some(KetQuaHop::Nut(_))) {
            dung.store(true, Ordering::Relaxed);
        }
    }

    /// Hộp "Đã thực hiện xong": bảng kết quả, lỗi / file bỏ qua (nếu có), nút Mở thư mục kết quả · Mở ở Tách · Đóng.
    pub(super) fn hop_da_chay_rh(&mut self, ctx: &egui::Context) {
        let Some(x) = &self.da_chay else { return };
        let tieu_de = x.tieu_de_rh();
        let d = &x.dem;
        let mut ket_qua = format!("*{}* trang xoá ghim · *{}* crop · *{}* xoay", so_nguyen(d.xoa_ghim as usize), so_nguyen(d.cat as usize), so_nguyen(d.xoay as usize));
        if d.nghieng > 0 {
            ket_qua += &format!(" · *{}* nghiêng", so_nguyen(d.nghieng as usize));
        }
        if d.bo > 0 {
            ket_qua += &format!(" · *{}* trang trắng bỏ", so_nguyen(d.bo as usize));
        }
        let hang = [
            ("File", format!("*{}* / {} file · {} trang", so_nguyen(x.ok), so_nguyen(x.tong), so_nguyen(x.trang as usize))),
            ("Kết quả", ket_qua),
            ("Thời gian", format!("*{}*", thoi_gian_phut_giay(x.thoi_gian))),
            ("Lưu vào", x.noi_luu_rh()),
        ];
        let mut loi: Vec<String> = x.loi.iter().take(5).map(|(f, l)| format!("*{f}*: {l}")).collect();
        if x.loi.len() > 5 {
            loi.push(format!("… và *{}* lỗi khác", so_nguyen(x.loi.len() - 5)));
        }
        let bo_qua = (!x.bo_qua.is_empty()).then(|| {
            let ds: Vec<&str> = x.bo_qua.iter().take(5).map(String::as_str).collect();
            let hon = if x.bo_qua.len() > 5 { format!(" … và {} file khác", so_nguyen(x.bo_qua.len() - 5)) } else { String::new() };
            format!("*{}* file: {}{hon} — {}", so_nguyen(x.bo_qua.len()), ds.join(", "), super::DA_GHI_DE_TRUOC)
        });
        let ghi_chu: Vec<&str> = [x.da_dung.then_some("Các file chưa chạy giữ nguyên trạng thái."), x.co_telegram.then_some("Thông tin xoá ghim đã được ghi lại")].into_iter().flatten().collect();
        let ra = x.ra.clone();
        let co_ket_qua = x.ok > 0;
        let mut ds = Vec::new();
        if co_ket_qua {
            ds.push((NutHop::moi("Mở thư mục kết quả", KieuNutHop::VienXanh), Viec::MoThuMuc));
            ds.push((NutHop::moi("Mở ở Tách", KieuNutHop::VienXanh), Viec::MoOTach));
        }
        ds.push((NutHop::moi("Đóng", KieuNutHop::Chinh), Viec::Dong));
        let nut: Vec<NutHop> = ds.iter().map(|d| d.0).collect();
        let kq = ht::hop(
            ctx,
            "xg_da_chay_rh",
            tieu_de,
            |ui| {
                ht::kv(ui, &hang);
                for l in &loi {
                    ht::bao(ui, KieuBao::Do, l);
                }
                if let Some(b) = &bo_qua {
                    ht::bao(ui, KieuBao::Vang, b);
                }
                for g in &ghi_chu {
                    ht::ghi_chu(ui, g, rh::CHU_PHU);
                }
            },
            "",
            &nut,
        );
        match kq {
            Some(KetQuaHop::Nut(i)) => match ds[i].1 {
                Viec::MoThuMuc => mo_bang_he_dieu_hanh(&ra),
                Viec::MoOTach => {
                    self.mo_o_tach = Some(ra);
                    self.da_chay = None;
                }
                Viec::Dong => self.da_chay = None,
            },
            Some(KetQuaHop::Dong) => self.da_chay = None,
            None => {}
        }
    }
}
