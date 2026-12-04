//! Dữ liệu bảng: xoá kết quả, nhận dòng từ luồng đếm, quy A4, dòng Làm tiếp gần đây.

use super::{BoLoc, DongBang, LocKySo, ThongKe, UngDung};
use crate::chung::pdf::dem::{self as dem_pdf, KHO};

impl UngDung {
    /// Chưa có đầu vào: chưa chọn thư mục, không đang đếm, không đang hỏi license — nhận kéo thả thư mục.
    pub(crate) fn chua_mo(&self) -> bool {
        self.thu_muc.trim().is_empty() && self.dang_dem.is_none() && self.hop_license.is_none()
    }

    /// Tệp tin › Đóng thư mục: về màn đầu như lúc mới mở chức năng (giữ license và quy tắc khổ đã áp từ Cấu hình).
    pub(crate) fn dong_thu_muc(&mut self) {
        let (license, quy_tac) = (self.license.clone(), self.quy_tac);
        *self = Self { license, quy_tac, ..Self::default() };
    }

    /// Màn đầu: chưa có đầu vào đã chốt (thư mục, kết quả, đang đếm / quét / hỏi license) và ô đường dẫn không đang được gõ.
    /// Không dựa vào chữ trong ô, để xoá hết đường dẫn ở màn làm việc không đẩy người dùng về màn đầu.
    pub(crate) fn man_dau(&self) -> bool {
        self.thu_muc.trim().is_empty()
            && !self.dang_go
            && self.dong.is_empty()
            && self.so_pdf.is_none()
            && self.dang_dem.is_none()
            && self.quet_pdf.is_none()
            && self.hop_license.is_none()
    }

    /// Mở một đường dẫn kéo thả / dán / chọn từ màn đầu: chỉ nhận thư mục. `false` = sai loại, không làm gì.
    pub(crate) fn mo_duong_dan(&mut self, p: std::path::PathBuf, ctx: &eframe::egui::Context) -> bool {
        if !p.is_dir() {
            return false;
        }
        self.chon_thu_muc(p.display().to_string(), ctx);
        true
    }

    /// Xoá kết quả bảng về như lúc mới mở ứng dụng (giữ thư mục, hệ số, tuỳ chọn)
    pub(super) fn xoa_ket_qua(&mut self) {
        self.dong.clear();
        self.kho_cua_file.clear();
        self.da_loc = None;
        self.bo_loc = BoLoc::TatCa;
        self.loc_ky_so = LocKySo::TatCa;
        self.thong_ke = ThongKe::default();
        self.tien_do = None;
        self.ket_qua_chep = None;
        self.da_chep_luc = None;
        self.thong_bao = None;
        self.thoi_gian_dem = None;
        self.da_dung_lan_cuoi = false;
        self.file_cuoi = None;
        self.so_dong_da_cuon = 0;
        self.quy_tac_da_dung = None;
        self.trang_thai = String::new();
        self.so_pdf = None;
        self.quet_pdf = None;
    }

    /// Chọn thư mục mới: xoá kết quả cũ rồi quét nền số file PDF (cùng cách tìm như khi Đếm).
    /// Dòng Làm tiếp gần đây của thư mục đang chọn: kết quả lần đếm gần nhất, chưa đếm thì số file PDF.
    pub(crate) fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        let tm = self.thu_muc.trim();
        if tm.is_empty() {
            return None;
        }
        let chu = match &self.da_dem {
            Some((d, a4, n)) if d.trim() == tm => format!("{} trang A4 · {} file", so(a4.round() as usize), so(*n)),
            _ => self.so_pdf.map_or_else(|| "Chưa đếm".into(), |n| format!("{} file PDF · chưa đếm", so(n))),
        };
        Some(MucGanDay::moi(ChucNang::Dem, tm, TinhTrang { chu, ..Default::default() }))
    }

    pub(super) fn them_dong(&mut self, s: String) {
        if let Some(duong_dan) = s.strip_prefix("Lỗi mở tệp: ") {
            self.thong_ke.loi += 1;
            self.dong.push(DongBang::Loi(duong_dan.to_string()));
            return;
        }
        let o: Vec<String> = s.split('\t').map(str::to_owned).collect();
        if o.len() != 9 || o[0] == "STT" {
            return; // dòng tiêu đề
        }
        // Các trang của một file đến liền nhau: đổi đường dẫn (phần trước " => trang: ") là sang file mới.
        // Đánh chỉ số file theo cách này nên không phụ thuộc cột STT và không thể cấp phát vô hạn
        let duong_dan = o[1].rsplit_once(" => trang: ").map_or(o[1].as_str(), |(d, _)| d);
        let file = match &self.file_cuoi {
            Some((d, i)) if d == duong_dan => *i,
            Some((_, i)) => i + 1,
            None => 0,
        };
        self.file_cuoi = Some((duong_dan.to_string(), file));
        if self.kho_cua_file.len() <= file {
            self.kho_cua_file.resize(file + 1, 0);
        }
        let kho = KHO.iter().position(|k| *k == o[5]);
        if let Some(k) = kho {
            self.kho_cua_file[file] |= 1 << k;
            self.thong_ke.theo_kho[k] += 1;
            if k == 0 {
                let so = |x: &str| x.trim().parse::<f64>().unwrap_or(0.0);
                self.thong_ke.kich_thuoc_a0.push((so(&o[2]), so(&o[3])));
            }
        }
        let canh_bao = !o[7].is_empty();
        self.thong_ke.trang += 1;
        if canh_bao {
            self.thong_ke.canh_bao += 1;
        }
        // Ký số là thuộc tính của file: đếm một lần ở trang đầu mỗi file
        if o[8] == "Có" && o[1].ends_with(" => trang: 1") {
            self.thong_ke.da_ky += 1;
        }
        self.dong.push(DongBang::Trang { o, canh_bao, file });
    }

    /// Quy ra A4 = Σ (số trang khổ Ax × hệ số Ax) theo Cấu hình hiện tại
    pub(crate) fn quy_a4_hien_tai(&self) -> Option<f64> {
        let q = &self.quy_tac;
        // A0 lớn quy theo Cấu hình từng trang (cùng công thức với lõi đếm), các khổ khác theo hệ số
        let quy_a0: f64 = self.thong_ke.kich_thuoc_a0.iter().map(|&(r, c)| q.quy_a4(0, r, c)).sum();
        Some(dem_pdf::lam_tron_2((1..8).fold(quy_a0, |tong, k| tong + self.thong_ke.theo_kho[k] as f64 * q.he_so[k])))
    }
}
