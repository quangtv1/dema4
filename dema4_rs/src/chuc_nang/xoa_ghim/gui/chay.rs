//! Chạy Xóa ghim / Crop / xoay cả thư mục: hộp Thực hiện (`hop_thuc_hien`) → kiểm lượt license `xoa_ghim` → chạy
//! `lo::chay_thao_tac` ở luồng nền (vùng + thao tác chung của thư mục, vùng + thao tác + trang bỏ riêng từng file) → hộp
//! "Đang thực hiện" (tiến độ theo file, ước lượng thời gian còn, Dừng) → hộp kết quả "✓ Đã xong …" (Mở thư mục kết
//! quả, Mở ở Tách) + báo nhỏ + thống kê trạm (chỉ số đếm).
//! Trạng thái từng file (đã xoá / chưa / đổi cấu hình / kết quả mất) đọc ở luồng nền khi mở thư mục và sau mỗi lần chạy;
//! mã cấu hình tính cả thao tác riêng của file và trang bỏ nên đổi xoay / nghiêng / nhãn Trắng của bất kỳ file nào đều
//! đưa file đó về "đã đổi cấu hình".

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align};

use super::hop_thuc_hien::CheDoLuu;
use super::ManXoaGhim;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{CHU, CHU_PHU, DO};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::khung_hop;
use crate::chung::license::{ChucNang, LanChay};
use crate::chuc_nang::xoa_ghim::loi::lo::{self, TinhTrangFile, DA_DUNG, DA_GHI_DE_TRUOC};
use crate::chuc_nang::xoa_ghim::loi::xuat::{KetQuaFile, TrangThai};

pub struct DangChay {
    nhan: Receiver<(usize, Result<KetQuaFile, String>)>,
    pub dung: Arc<AtomicBool>,
    lan: LanChay,
    /// Chỉ số trong danh sách file của các file đang chạy.
    viec: Vec<usize>,
    pub xong: usize,
    ok: usize,
    loi: Vec<(String, String)>,
    /// Tên các file ghi đè bỏ qua vì đang là kết quả của lần chạy trước (không phải lỗi).
    bo_qua: Vec<String>,
    /// Chỉ số (trong danh sách file) các file lỗi / dừng giữa chừng.
    loi_file: Vec<usize>,
    trang: u64,
    xu_ly: u64,
    dem: DemKetQua,
    dpi: u16,
    bat_dau: Instant,
    ra: PathBuf,
    /// Cách lưu lúc bắt đầu chạy (nơi lưu có thể đổi trong lúc hộp kết quả đang mở).
    luu: CheDoLuu,
}

/// Số liệu gộp của các file đã xong (cho dòng "✓ Đã xong …").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemKetQua {
    /// Trang đã vẽ lại + xoá ghim.
    pub xoa_ghim: u64,
    /// Trang ra có cắt / xoay 90° / nghiêng.
    pub cat: u64,
    pub xoay: u64,
    pub nghieng: u64,
    /// Trang bỏ (gán Trắng) — không có trong file ra.
    pub bo: u64,
}

impl DemKetQua {
    fn cong(&mut self, k: &KetQuaFile) {
        self.xoa_ghim += k.trang_xu_ly.len() as u64;
        self.cat += k.so_cat as u64;
        self.xoay += k.so_xoay as u64;
        self.nghieng += k.so_nghieng as u64;
        self.bo += k.so_trang.saturating_sub(k.so_trang_ra) as u64;
    }
}

#[derive(Debug)]
pub struct DaChay {
    tong: usize,
    ok: usize,
    pub(super) loi: Vec<(String, String)>,
    /// Tên các file ghi đè bỏ qua vì đang là kết quả của lần chạy trước.
    pub(super) bo_qua: Vec<String>,
    da_dung: bool,
    trang: u64,
    dem: DemKetQua,
    thoi_gian: Duration,
    ra: PathBuf,
    luu: CheDoLuu,
    /// Ghi đè và file đang xem nằm trong số file đã ghi → đã nạp lại.
    da_nap_lai: bool,
    co_telegram: bool,
}

impl DaChay {
    /// Dòng đầu hộp kết quả: "✓ Đã xong N file (X trang xoá ghim · Y crop · Z xoay · W trang trắng bỏ) · t giây".
    /// Nghiêng chỉ hiện khi có; trang trắng bỏ chỉ hiện khi có. Dừng giữa chừng: "Đã dừng — N / M file đã xong".
    pub fn tieu_de(&self) -> String {
        if self.da_dung {
            return format!("Đã dừng — {} / {} file đã xong", so_nguyen(self.ok), so_nguyen(self.tong));
        }
        if self.ok == 0 && !self.bo_qua.is_empty() {
            return format!("Không có file nào được xử lý — {} file đã ghi đè trước đó, bỏ qua", so_nguyen(self.bo_qua.len()));
        }
        let d = &self.dem;
        let mut tom = format!("{} trang xoá ghim · {} crop · {} xoay", so_nguyen(d.xoa_ghim as usize), so_nguyen(d.cat as usize), so_nguyen(d.xoay as usize));
        if d.nghieng > 0 {
            tom += &format!(" · {} nghiêng", so_nguyen(d.nghieng as usize));
        }
        if d.bo > 0 {
            tom += &format!(" · {} trang trắng bỏ", so_nguyen(d.bo as usize));
        }
        let giay = self.thoi_gian.as_secs_f64();
        let t = if giay < 60.0 { format!("{} giây", format!("{giay:.1}").replace('.', ",")) } else { crate::giao_dien::dinh_dang::thoi_gian_phut_giay(self.thoi_gian) };
        format!("✓ Đã xong {} file ({tom}) · {t}", so_nguyen(self.ok))
    }

    /// Nơi đã lưu, theo cách lưu lúc chạy.
    pub fn noi_luu(&self) -> String {
        match self.luu {
            CheDoLuu::ThuMucRieng => format!("Đã lưu ({}): {}", self.luu.ten(), self.ra.display()),
            CheDoLuu::CanhFileGoc => format!("Đã lưu ({}): cạnh từng file gốc (…_xoaghim.pdf)", self.luu.ten()),
            CheDoLuu::GhiDe => format!("Đã lưu ({}): thay thẳng các file nguồn{}", self.luu.ten(), if self.da_nap_lai { " — đã nạp lại file đang xem" } else { "" }),
        }
    }
}

impl ManXoaGhim {
    /// File đã đánh dấu cần chạy: chưa xoá, cấu hình đã đổi, kết quả mất (hoặc chưa biết trạng thái).
    pub(super) fn can_chay(&self) -> Vec<usize> {
        (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false) && !matches!(self.trang_thai_file(i), Some(TrangThai::DaXoa { dung_cau_hinh: true }))).collect()
    }

    /// Trạng thái file `i` theo cấu hình hiện tại: vùng + thao tác chung của thư mục, vùng + thao tác + trang bỏ riêng
    /// của file (file đang xem lấy bản đang sửa) — đúng cách tính mã cấu hình lúc chạy.
    pub(super) fn trang_thai_file(&self, i: usize) -> Option<TrangThai> {
        let tt = self.tinh_trang.get(i)?;
        let dang_sua;
        let tt = if i == self.chon {
            dang_sua = TinhTrangFile { vung_rieng: self.bo.vf.vung.clone(), thao_tac: self.bo.vf.thao_tac.clone(), ..tt.clone() };
            &dang_sua
        } else {
            tt
        };
        Some(lo::trang_thai_thao_tac(tt, &self.bo.tm.vung, &self.bo.tm.thao_tac, &self.bo.tm.tuy_chon, &self.bo.tm.xuat))
    }

    /// Giữ phần riêng của file đang xem trong `tinh_trang` khớp bản đang sửa — đổi sang file khác thì file vừa rời đã có
    /// đúng vùng / thao tác riêng để tính "có sửa", khỏi đợi đọc lại kho.
    fn dong_bo_tinh_trang_dang_xem(&mut self) {
        let Some(tt) = self.tinh_trang.get_mut(self.chon) else { return };
        if tt.vung_rieng != self.bo.vf.vung {
            tt.vung_rieng = self.bo.vf.vung.clone();
        }
        if tt.thao_tac != self.bo.vf.thao_tac {
            tt.thao_tac = self.bo.vf.thao_tac.clone();
        }
    }

    /// Đọc lại trạng thái các file ở luồng nền.
    pub(super) fn doc_trang_thai(&mut self) {
        let viec = self.ds.clone();
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = gui.send(lo::doc_tinh_trang(crate::chung::kho::chung(), crate::chuc_nang::xoa_ghim::loi::kho::chung(), &viec));
        });
        self.nhan_tt = Some(nhan);
    }

    pub(super) fn nhan_trang_thai(&mut self) {
        if let Some(Ok(tt)) = self.nhan_tt.as_ref().map(|n| n.try_recv()) {
            if tt.len() == self.ds.len() {
                self.tinh_trang = tt;
            }
            self.nhan_tt = None;
        }
    }

    pub fn dang_chay(&self) -> bool {
        self.chay.is_some()
    }

    /// Nút **▶ Thực hiện (n)** góc dưới phải (n = file đã tick cần chạy) + ▾ "Chạy lại mọi file đã tick (k)".
    pub(super) fn nut_chay(&mut self, ui: &mut egui::Ui) {
        use super::thiet_ke as tk;
        use super::widget::font_dam;
        let n = if self.thu_muc.is_some() { self.can_chay().len() } else { 0 };
        let k = self.chon_chay.iter().filter(|&&c| c).count();
        let duoc = n > 0 && self.chay.is_none();
        let chu = if self.thu_muc.is_some() { format!("Thực hiện ({n})") } else { "Thực hiện".to_string() };
        // Rộng theo chữ như prototype: đệm trái 36 (biểu tượng ▶) + chữ + đệm 16 + phần ▾ 30
        let rong_chu = ui.painter().layout_no_wrap(chu.clone(), font_dam(tk::CHU_CO), egui::Color32::WHITE).size().x;
        let (o, ph) = ui.allocate_exact_size(egui::vec2(36.0 + rong_chu + 16.0 + 30.0, 28.0), egui::Sense::click());
        let (o_chinh, o_mui) = (egui::Rect::from_min_max(o.min, egui::pos2(o.right() - 30.0, o.bottom())), egui::Rect::from_min_max(egui::pos2(o.right() - 30.0, o.top()), o.max));
        let ph_chinh = ui.interact(o_chinh, ui.scope_id().with("xg_chay"), if duoc { egui::Sense::click() } else { egui::Sense::hover() });
        let _ = ph;
        let p = ui.painter();
        let nen = if !duoc { tk::XANH_NUT_MO } else if ph_chinh.hovered() { tk::XANH_DAM_CHU } else { tk::XANH };
        p.rect_filled(o, 4.0, nen);
        p.vline(o_mui.left(), o.y_range().shrink(5.0), egui::Stroke::new(1.0, egui::Color32::from_white_alpha(110)));
        super::bieu_tuong::ve(ui, "chay", egui::Rect::from_center_size(egui::pos2(o.left() + 22.0, o.center().y), egui::vec2(11.0, 11.0)));
        p.text(egui::pos2(o.left() + 36.0, o.center().y), egui::Align2::LEFT_CENTER, chu, font_dam(tk::CHU_CO), egui::Color32::WHITE);
        ph_chinh.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, duoc, format!("Thực hiện ({n})")));
        let goi_y = if self.thu_muc.is_none() { "Mở file hoặc thư mục trước".to_string() } else if n == 0 { "Mọi file đã tick đều đã xoá đúng vùng hiện tại".to_string() } else { format!("Thực hiện cho {n} file đã tick chưa xử lý / đã đổi cấu hình / mất kết quả") };
        if ph_chinh.on_hover_text(goi_y).clicked() {
            self.bam_chay(false);
        }
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_mui));
        let nut = egui::Button::image(super::bieu_tuong::anh("caret_trang", 8.0, 8.0)).frame(false).min_size(o_mui.size());
        let (r, _) = egui::containers::menu::MenuButton::from_button(nut).ui(&mut con, |ui| {
            ui.set_min_width(230.0);
            let duoc_lai = k > 0 && self.chay.is_none();
            if ui.add_enabled(duoc_lai, egui::Button::new(egui::RichText::new(format!("Chạy lại mọi file đã tick ({k})")).font(super::widget::font(tk::CHU_CO))).frame(false)).clicked() {
                self.bam_chay(true);
                ui.close();
            }
        });
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tuỳ chọn chạy"));
    }

    /// File `i` **có sửa** = cần chạy: chưa chạy, cấu hình (vùng, xoay / nghiêng / cắt chung hoặc riêng, trang bỏ, tuỳ
    /// chọn) đã đổi từ lần chạy trước, hoặc kết quả mất; chưa biết trạng thái cũng tính là cần chạy. Không sửa = đã
    /// chạy đúng cấu hình hiện tại.
    pub(super) fn da_sua(&self, i: usize) -> bool {
        !matches!(self.trang_thai_file(i), Some(TrangThai::DaXoa { dung_cau_hinh: true }))
    }

    /// Kiểm lượt license rồi chạy `viec`; hết lượt → hộp license, chạy tiếp khi được phép.
    pub(super) fn chay_viec(&mut self, viec: Vec<usize>) {
        let Some(ra) = self.thu_muc_ket_qua_hien_tai() else { return };
        match self.license.bat_dau(ChucNang::XoaGhim) {
            Ok(lan) => self.bat_dau(lan, viec, ra),
            Err(qd) => {
                self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(qd));
                self.cho_chay = Some(viec);
            }
        }
    }

    fn bat_dau(&mut self, lan: LanChay, viec: Vec<usize>, ra: PathBuf) {
        self.ghi_ngay();
        let cap: Vec<(PathBuf, PathBuf)> = viec.iter().map(|&i| self.ds[i].clone()).collect();
        let (chung, tt_chung, tc, xuat) = (self.bo.tm.vung.clone(), self.bo.tm.thao_tac.clone(), self.bo.tm.tuy_chon, self.bo.tm.xuat);
        let luu = CheDoLuu::tu(self.bo.tm.ghi.kieu, self.bo.tm.ghi.ghi_de);
        let chay_ch = crate::chuc_nang::xoa_ghim::loi::xuat::TuyChonChay { lo_10: self.cfg.lo_10 };
        let (gui, nhan) = mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let dung_nen = dung.clone();
        std::thread::spawn(move || {
            let gui = std::sync::Mutex::new(gui);
            lo::chay_thao_tac(crate::chung::kho::chung(), crate::chuc_nang::xoa_ghim::loi::kho::chung(), &cap, &chung, &tt_chung, &tc, &xuat, chay_ch, &dung_nen, |i, kq| {
                let _ = gui.lock().unwrap().send((i, kq));
            });
        });
        self.da_chay = None;
        self.chay = Some(DangChay { nhan, dung, lan, viec, xong: 0, ok: 0, loi: Vec::new(), bo_qua: Vec::new(), loi_file: Vec::new(), trang: 0, xu_ly: 0, dem: DemKetQua::default(), dpi: 0, bat_dau: Instant::now(), ra, luu });
    }

    pub(super) fn nhan_chay(&mut self) {
        let Some(c) = &mut self.chay else { return };
        let mut het = false;
        loop {
            match c.nhan.try_recv() {
                Ok((i, kq)) => {
                    c.xong += 1;
                    match kq {
                        Ok(k) => {
                            c.ok += 1;
                            c.trang += k.so_trang as u64;
                            c.xu_ly += k.trang_xu_ly.len() as u64;
                            c.dem.cong(&k);
                            c.dpi = c.dpi.max(k.dpi);
                        }
                        Err(e) if e == DA_DUNG => c.loi_file.push(c.viec[i]),
                        Err(e) => {
                            let ten = self.ds.get(c.viec[i]).and_then(|(n, _)| n.file_name()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                            if e == DA_GHI_DE_TRUOC {
                                c.bo_qua.push(ten);
                            } else {
                                c.loi.push((ten, e));
                                c.loi_file.push(c.viec[i]);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    het = true;
                    break;
                }
            }
        }
        if !het {
            return;
        }
        let c = self.chay.take().expect("đang chạy");
        // 1 lượt = 1 lần chạy có ≥ 1 file ra; không ra file nào → hoàn lượt
        self.license.ket_thuc(&c.lan, c.ok > 0);
        let thoi_gian = c.bat_dau.elapsed();
        let co_telegram = c.ok > 0 && {
            let (tong, ok, loi, trang, xu_ly, so_vung, dpi) = (c.viec.len(), c.ok, c.loi.len(), c.trang, c.xu_ly, self.bo.tm.vung.len(), if self.bo.tm.xuat.dpi == 0 { 0 } else { c.dpi });
            self.license.thong_ke("thong_ke_xoa_ghim", move |_| crate::chung::tram::so_lieu_xoa_ghim(tong, ok, loi, trang, xu_ly, so_vung, dpi, false, thoi_gian))
        };
        // Ghi đè: file đang xem đã bị thay trên đĩa → nạp lại để Gốc / Đích hiện nội dung mới
        let da_nap_lai = c.luu == CheDoLuu::GhiDe && c.viec.contains(&self.chon) && !c.loi_file.contains(&self.chon);
        if da_nap_lai {
            self.nap_lai_file_dang_xem();
        }
        self.so_da_xoa = Some((c.ok, c.viec.len()));
        let da_dung = c.dung.load(Ordering::Relaxed);
        if c.ok > 0 && !da_dung {
            self.bao_xong(format!("Thực hiện xong — {} file", so_nguyen(c.ok)));
        }
        self.lam_moi_nghi();
        self.da_chay = Some(DaChay { tong: c.viec.len(), ok: c.ok, da_dung, loi: c.loi, bo_qua: c.bo_qua, trang: c.trang, dem: c.dem, thoi_gian, ra: c.ra, luu: c.luu, da_nap_lai, co_telegram });
        self.doc_trang_thai();
    }

    pub(super) fn cac_hop(&mut self, ctx: &egui::Context) {
        self.dong_bo_tinh_trang_dang_xem();
        self.cac_hop_thuc_hien(ctx);
        self.hop_dang_chay(ctx);
        self.hop_da_chay(ctx);
        if let Some(h) = &mut self.hop_license {
            use crate::giao_dien::hop_license::KetQuaHop;
            match h.ve(ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => {
                    self.hop_license = None;
                    self.cho_chay = None;
                }
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    if let Some(viec) = self.cho_chay.take() {
                        self.chay_viec(viec);
                    }
                }
            }
        }
    }

    fn hop_dang_chay(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.chay else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let tong = c.viec.len();
        let phan = c.xong as f32 / tong.max(1) as f32;
        let chu_thanh = format!("{}/{} file · {}%", c.xong, tong, (phan * 100.0) as u32);
        let tg = c.bat_dau.elapsed();
        let con = if c.xong > 0 && c.xong < tong { format!(" · còn ~{}", crate::giao_dien::dinh_dang::gio_phut_giay(tg.mul_f64((tong - c.xong) as f64 / c.xong as f64))) } else { String::new() };
        let thoi_gian = format!("Đã chạy {}{con}", crate::giao_dien::dinh_dang::gio_phut_giay(tg));
        let ra = c.ra.display().to_string();
        let trang = format!("{} trang · đã xoá ghim {} trang", so_nguyen(c.trang as usize), so_nguyen(c.xu_ly as usize));
        let ten = self.thu_muc.as_ref().and_then(|p| p.file_name()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let dung = c.dung.clone();
        let dang_dung = dung.load(Ordering::Relaxed);
        khung_hop::hop(ctx, "xg_dang_chay", 480.0, khung_hop::tieu_de_dam("Đang thực hiện ", &ten), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 6 }).show(ui, |ui| {
                let thanh = ui.add(egui::ProgressBar::new(phan).desired_width(ui.available_width()).desired_height(26.0).fill(crate::giao_dien::chu_de::XAM_TIEN_DO).corner_radius(0));
                ui.painter().rect_stroke(thanh.rect, 0.0, egui::Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_NHAT), egui::StrokeKind::Inside);
                ui.painter().text(thanh.rect.center(), egui::Align2::CENTER_CENTER, chu_thanh, egui::FontId::proportional(12.0), CHU);
            });
            khung_hop::bang_gon_rong(ui, 110.0, &[("Đã làm", &trang, true, 12.0), ("Ghi ra", &ra, false, 11.5), ("Thời gian", &thoi_gian, false, 12.0)]);
            khung_hop::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if dang_dung {
                        ui.label(egui::RichText::new("Đang dừng — đợi file đang làm…").color(CHU_PHU));
                    } else if ui.add(khung_hop::nut_chan_mau("Dừng", DO)).on_hover_text("Dừng sau trang đang làm; file chưa xong không ghi").clicked() {
                        dung.store(true, Ordering::Relaxed);
                    }
                });
            });
        });
    }

    /// Hộp kết quả: dòng đầu "✓ Đã xong N file (…) · t giây" (nền xanh khi xong hẳn), nơi đã lưu, lỗi (nếu có).
    fn hop_da_chay(&mut self, ctx: &egui::Context) {
        let Some(x) = &self.da_chay else { return };
        let (mut dong, mut mo, mut tach) = (false, false, false);
        let xong_han = !x.da_dung && x.ok > 0;
        let ten = self.thu_muc.as_ref().and_then(|p| p.file_name()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let tieu_de = khung_hop::tieu_de_dam(if x.da_dung { "Đã dừng thực hiện " } else { "Đã thực hiện " }, &ten);
        let dau = x.tieu_de();
        let dau = dau.strip_prefix("✓ ").unwrap_or(&dau).to_string();
        let file = format!("{} / {} file · {} trang", so_nguyen(x.ok), so_nguyen(x.tong), so_nguyen(x.trang as usize));
        let noi_luu = x.noi_luu();
        let ph = khung_hop::hop(ctx, "xg_da_chay", 560.0, tieu_de, |ui| {
            let nen = if xong_han { egui::Color32::from_rgb(0xF0, 0xFD, 0xF4) } else { crate::giao_dien::khung_hop::NEN_DAU_HOP };
            egui::Frame::new().fill(nen).inner_margin(egui::Margin::symmetric(18, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mau = if xong_han { super::thiet_ke::XANH_LA_OK } else { CHU };
                    if xong_han {
                        super::hop_thuc_hien::dau_tich(ui, mau);
                    }
                    ui.add(egui::Label::new(egui::RichText::new(&dau).size(13.0).strong().color(mau)).wrap());
                });
            });
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 16, bottom: 4 }).show(ui, |ui| {
                let phan = x.ok as f32 / x.tong.max(1) as f32;
                let thanh = ui.add(egui::ProgressBar::new(phan).desired_width(ui.available_width()).desired_height(8.0).fill(if xong_han { super::thiet_ke::XANH_LA_OK } else { super::thiet_ke::XANH }).corner_radius(4));
                ui.painter().rect_stroke(thanh.rect, 4.0, egui::Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_NHAT), egui::StrokeKind::Inside);
            });
            khung_hop::bang_gon(ui, &[("Đã làm", &file, true, 12.0), ("Nơi lưu", &noi_luu, false, 11.5)]);
            for (f, l) in x.loi.iter().take(5) {
                khung_hop::ghi_gon(ui, &format!("{f}: {l}"), DO);
            }
            if x.loi.len() > 5 {
                khung_hop::ghi_gon(ui, &format!("… và {} lỗi khác", so_nguyen(x.loi.len() - 5)), DO);
            }
            if !x.bo_qua.is_empty() {
                let ds: Vec<&str> = x.bo_qua.iter().take(5).map(String::as_str).collect();
                let them = if x.bo_qua.len() > 5 { format!(" … và {} file khác", so_nguyen(x.bo_qua.len() - 5)) } else { String::new() };
                khung_hop::ghi_gon(ui, &format!("{}: {}{them} — {DA_GHI_DE_TRUOC}", so_nguyen(x.bo_qua.len()), ds.join(", ")), super::thiet_ke::CAM_CHU);
            }
            if x.co_telegram {
                khung_hop::ghi_gon(ui, "Thông tin xoá ghim đã được ghi lại", CHU_PHU);
            }
            khung_hop::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    dong = ui.add(khung_hop::nut_chan_mau("Đóng", super::thiet_ke::XANH)).clicked();
                    tach = x.ok > 0 && ui.add(khung_hop::nut_chan("Mở ở Tách")).on_hover_text("Mở thư mục kết quả ở màn Tách văn bản").clicked();
                    mo = x.ok > 0 && ui.add(khung_hop::nut_chan("Mở thư mục kết quả")).clicked();
                });
            });
        });
        if mo {
            mo_bang_he_dieu_hanh(&x.ra);
        }
        if tach {
            self.mo_o_tach = Some(x.ra.clone());
        }
        if dong || tach || ph.should_close() {
            self.da_chay = None;
        }
    }
}
