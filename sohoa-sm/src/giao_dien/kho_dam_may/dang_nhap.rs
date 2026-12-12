//! Hộp "Đăng nhập kho": chọn loại (RustFS / MinIO nội bộ, Amazon S3, Google Cloud Storage), nhập địa chỉ (chỉ RustFS /
//! MinIO) và khoá; bấm Đăng nhập thì thử `ListBuckets` ở luồng nền. Thành công: khoá vào kho khoá của app (ô "Nhớ khoá
//! truy cập" bật: nhớ trong file mã hoá; tắt: chỉ giữ trong phiên), phần không bí mật thành một `KhoDangNhap` trả cho nơi
//! gọi lưu vào cấu hình, còn hộp giữ mở và hiện kết quả kết nối (số bucket, tên vài bucket) kèm nút Duyệt kho… / Xong.
//! Mở lại từ một kho đã có (`ket_noi`): điền sẵn địa chỉ + Access key, để trống Secret key thì dùng khoá đã lưu. Khoá
//! không bao giờ vào cấu hình, log hay lỗi.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use zeroize::Zeroizing;

use super::khung::{self as kk, NutKho, Viec};
use crate::giao_dien::khung_hop as kh;
use crate::chung::luu_tru_s3::bi_mat::{self, KhoBiMat};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, DIA_CHI_RUSTFS_MAC_DINH};
use crate::chung::luu_tru_s3::luu_tru::{url_endpoint, KhoaTruyCap, LoaiLuuTru};
use crate::chung::luu_tru_s3::s3::LoiS3;

type KetQuaThu = Result<Option<Vec<String>>, LoiS3>;

pub(crate) enum KetQuaDangNhap {
    Mo,
    Huy,
    /// Đăng nhập thành công (trả đúng một lần), khoá đã vào kho bí mật; nơi gọi lưu kho vào cấu hình. Cùng mã với kho có
    /// sẵn nghĩa là cập nhật kho đó. Hộp vẫn mở để hiện kết quả kết nối.
    DaLuu(KhoDangNhap),
    /// Người dùng bấm "Duyệt kho…" sau khi kết nối: duyệt kho mã này. Hộp đóng.
    Duyet(String),
    /// Người dùng bấm "Xong" (hay đóng hộp) sau khi kết nối. Hộp đóng.
    Xong,
}

/// Kết nối vừa thành công.
struct KetNoi {
    ma: String,
    /// Bucket liệt kê được; `None` = khoá không có quyền liệt kê.
    ds: Option<Vec<String>>,
}

pub(crate) struct HopDangNhap {
    loai: LoaiLuuTru,
    dia_chi: String,
    access: String,
    bi_mat: Zeroizing<String>,
    ten: String,
    /// Người dùng đã tự sửa tên: thôi tự đặt lại theo địa chỉ và khoá.
    ten_tuy_chinh: bool,
    dang: Option<Receiver<KetQuaThu>>,
    loi: Option<String>,
    /// Kết quả thử đang chờ lưu (đã nhận từ luồng nền).
    da_nhan: Option<KetQuaThu>,
    ket_noi: Option<KetNoi>,
    /// Nhớ khoá trong file mã hoá (tắt: chỉ giữ trong phiên). Mặc định bật.
    nho: bool,
    /// Kho có sẵn đang kết nối lại (giữ mã kho; loại kho không đổi được).
    sua: Option<KhoDangNhap>,
    /// Access key của khoá đã lưu cho kho `sua` (có thì để trống Secret key = dùng khoá đã lưu).
    khoa_luu: Option<String>,
    /// Google Cloud: đăng nhập bằng file khoá JSON service account thay khoá HMAC.
    sa_gcs: bool,
}

impl HopDangNhap {
    pub fn moi() -> Self {
        Self { loai: LoaiLuuTru::MinIo, dia_chi: DIA_CHI_RUSTFS_MAC_DINH.into(), access: String::new(), bi_mat: Zeroizing::new(String::new()), ten: String::new(), ten_tuy_chinh: false, dang: None, loi: None, da_nhan: None, ket_noi: None, nho: true, sua: None, khoa_luu: None, sa_gcs: false }
    }

    /// Hộp "Kết nối" cho kho `k` đã có: điền sẵn loại, địa chỉ, tên và Access key (nếu kho còn khoá đã lưu hoặc trong phiên).
    pub fn ket_noi(k: &KhoDangNhap, bm: &dyn KhoBiMat) -> Self {
        let khoa_luu = kdn::doc_khoa(bm, k).map(|x| x.access);
        Self {
            loai: k.loai,
            dia_chi: k.dia_chi.clone(),
            access: khoa_luu.clone().unwrap_or_default(),
            ten: k.ten.clone(),
            ten_tuy_chinh: true,
            sua: Some(k.clone()),
            sa_gcs: khoa_luu.as_deref().is_some_and(|a| a.starts_with(crate::chung::luu_tru_s3::luu_tru::TIEN_TO_SA)),
            khoa_luu,
            ..Self::moi()
        }
    }

    /// Để trống Secret key thì dùng khoá đã lưu: chỉ khi Access key vẫn là của khoá đó.
    fn dung_khoa_luu(&self) -> bool {
        self.khoa_luu.as_deref().is_some_and(|a| a == self.access.trim())
    }

    /// Secret key sẽ dùng: ô đã nhập, hoặc khoá đã lưu của kho đang kết nối lại.
    fn bi_mat_dung(&self, kho: &dyn KhoBiMat) -> Option<Zeroizing<String>> {
        let go = self.bi_mat.trim();
        if !go.is_empty() {
            return Some(Zeroizing::new(go.to_string()));
        }
        let k = self.sua.as_ref().filter(|_| self.dung_khoa_luu())?;
        kdn::doc_khoa(kho, k).filter(|x| x.access == self.access.trim()).map(|x| x.bi_mat)
    }

    /// Địa chỉ đã chuẩn hoá: bỏ khoảng trắng và `/` cuối; thiếu `http://` thì thêm.
    fn dia_chi_chuan(&self) -> String {
        let d = self.dia_chi.trim().trim_end_matches('/');
        if d.is_empty() || d.contains("://") { d.to_string() } else { format!("http://{d}") }
    }

    fn ten_goi_y(&self) -> String {
        let dia_chi = if self.loai == LoaiLuuTru::MinIo { self.dia_chi_chuan() } else { String::new() };
        kdn::ten_tu_dong(self.loai, &dia_chi, &self.access)
    }

    /// Mã kho đang kết nối lại (không tính là trùng tên với chính nó).
    fn ma_sua(&self) -> Option<&str> {
        self.sua.as_ref().map(|k| k.ma.as_str())
    }

    /// Tên gợi ý không trùng kho khác trong `da_co` (trùng thì thêm "(2)", "(3)"…).
    fn ten_goi_y_khong_trung(&self, da_co: &[KhoDangNhap]) -> String {
        kdn::ten_khong_trung(&self.ten_goi_y(), da_co, self.ma_sua())
    }

    /// Google Cloud đăng nhập bằng service account.
    fn la_sa(&self) -> bool {
        self.loai == LoaiLuuTru::Gcs && self.sa_gcs
    }

    /// Câu báo khi chưa đủ điều kiện bấm Đăng nhập; `None` = đủ.
    fn thieu(&self) -> Option<&'static str> {
        if self.loai == LoaiLuuTru::MinIo {
            if self.dia_chi.trim().is_empty() {
                return Some("Nhập địa chỉ máy chủ, ví dụ http://10.20.0.36:9000.");
            }
            if url_endpoint(&self.dia_chi_chuan()).is_none() {
                return Some("Địa chỉ máy chủ phải có dạng http://máy:cổng hoặc https://máy:cổng.");
            }
        }
        if self.la_sa() && (self.access.trim().is_empty() || (self.bi_mat.trim().is_empty() && !self.dung_khoa_luu())) {
            return Some("Chọn file khoá JSON service account.");
        }
        if self.access.trim().is_empty() || (self.bi_mat.trim().is_empty() && !self.dung_khoa_luu()) {
            return Some("Nhập cả Access key và Secret key.");
        }
        None
    }

    fn bat_dau(&mut self, ctx: &egui::Context, kho: &dyn KhoBiMat) {
        if let Some(c) = self.thieu() {
            self.loi = Some(c.into());
            return;
        }
        let Some(bi_mat) = self.bi_mat_dung(kho) else {
            self.loi = Some("Khoá đã lưu không còn đọc được: nhập lại Secret key.".into());
            return;
        };
        self.loi = None;
        let (loai, dia_chi) = (self.loai, self.dia_chi_chuan());
        let khoa = KhoaTruyCap { access: self.access.trim().to_string(), bi_mat };
        let (gui, nhan) = channel();
        self.dang = Some(nhan);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(kdn::thu_dang_nhap(loai, &dia_chi, &khoa));
            ctx.request_repaint();
        });
    }

    /// Kết quả thử đã về: lưu khoá và dựng kho. Lỗi thì giữ hộp mở, hiện lỗi.
    fn ket_thuc(&mut self, kq: KetQuaThu, kho: &Arc<dyn KhoBiMat>, da_co: &[KhoDangNhap]) -> KetQuaDangNhap {
        let ds = match kq {
            Ok(ds) => ds,
            Err(e) => {
                self.loi = Some(e.chu());
                return KetQuaDangNhap::Mo;
            }
        };
        let access = self.access.trim().to_string();
        let Some(bi_mat) = self.bi_mat_dung(&**kho) else {
            self.loi = Some("Khoá đã lưu không còn đọc được: nhập lại Secret key.".into());
            return KetQuaDangNhap::Mo;
        };
        let dia_chi = if self.loai == LoaiLuuTru::MinIo { self.dia_chi_chuan() } else { String::new() };
        // Kết nối lại một kho có sẵn: giữ mã và thư mục lần cuối, theo địa chỉ / tên vừa sửa. Mới đăng nhập: cùng loại,
        // địa chỉ và Access key với một kho đã có thì cập nhật khoá của kho đó thay vì thêm bản trùng
        let da_biet = match &self.sua {
            Some(s) => da_co.iter().find(|k| k.ma == s.ma).or(Some(s)),
            None => da_co.iter().find(|k| k.loai == self.loai && k.dia_chi.trim_end_matches('/') == dia_chi && kdn::doc_khoa(&**kho, k).is_some_and(|x| x.access == access)),
        };
        // Tên luôn khác các kho còn lại (trùng thì tự thêm "(2)", "(3)"…); chỉ giữ bốn ký tự cuối Access key để hiện
        let goi_y_khoa = kdn::goi_y_khoa(&access);
        let moi = match da_biet {
            Some(k) => {
                let ten = if self.ten.trim().is_empty() { k.ten.clone() } else { self.ten.trim().to_string() };
                let dia_chi = if self.sua.is_some() { dia_chi } else { k.dia_chi.clone() };
                let ten = if self.sua.is_some() { kdn::ten_khong_trung(&ten, da_co, Some(&k.ma)) } else { k.ten.clone() };
                KhoDangNhap { ten, dia_chi, khong_liet_ke_bucket: ds.is_none(), goi_y_khoa, ..k.clone() }
            }
            None => {
                let ten = if self.ten.trim().is_empty() || !self.ten_tuy_chinh { self.ten_goi_y() } else { self.ten.trim().to_string() };
                KhoDangNhap { ma: kdn::ma_moi(da_co), ten: kdn::ten_khong_trung(&ten, da_co, None), loai: self.loai, dia_chi, khong_liet_ke_bucket: ds.is_none(), lan_cuoi: None, goi_y_khoa }
            }
        };
        let luu = if self.nho { bi_mat::luu_truy_cap_ma(&**kho, &moi.ma, &access, &bi_mat) } else { bi_mat::luu_truy_cap_ma_phien(&**kho, &moi.ma, &access, &bi_mat) };
        if let Err(e) = luu {
            self.loi = Some(format!("Không lưu được khoá: {e} Bỏ tick \"Nhớ khoá truy cập\" nếu chỉ cần dùng trong phiên này."));
            return KetQuaDangNhap::Mo;
        }
        // Đọc lại đúng khoá vừa ghi: không báo "đã lưu" khi thực ra không đọc lại được
        if !bi_mat::doc_truy_cap_ma(&**kho, &moi.ma).is_some_and(|x| x.access == access && *x.bi_mat == *bi_mat) {
            self.loi = Some("Đã ghi khoá nhưng đọc lại không được (kho khoá mã hoá của app lỗi). Thử lại hoặc bỏ tick \"Nhớ khoá truy cập\".".into());
            return KetQuaDangNhap::Mo;
        }
        self.bi_mat.clear();
        self.ket_noi = Some(KetNoi { ma: moi.ma.clone(), ds });
        KetQuaDangNhap::DaLuu(moi)
    }

    /// Vẽ hộp (theo mẫu giao diện đang dùng) và xử lý nút. `da_co` = kho đã đăng nhập (tránh thêm bản trùng).
    pub fn ve(&mut self, ctx: &egui::Context, kho: &Arc<dyn KhoBiMat>, da_co: &[KhoDangNhap]) -> KetQuaDangNhap {
        if let Some(n) = &self.dang {
            match n.try_recv() {
                Ok(kq) => {
                    self.dang = None;
                    self.da_nhan = Some(kq);
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => {
                    self.dang = None;
                    self.loi = Some("Luồng đăng nhập bị ngắt, thử lại.".into());
                }
            }
        }
        if let Some(kq) = self.da_nhan.take() {
            let r = self.ket_thuc(kq, kho, da_co);
            if !matches!(r, KetQuaDangNhap::Mo) {
                ctx.request_repaint();
                return r;
            }
        }
        if self.ket_noi.is_some() {
            return self.ve_da_ket_noi(ctx, da_co);
        }
        let dang = self.dang.is_some();
        let mut bat_dau = false;
        let goi_y_ten = self.ten_goi_y_khong_trung(da_co);
        let ket_noi_lai = self.sua.is_some();
        let nhan_dn = match (dang, ket_noi_lai) {
            (true, _) => "Đang đăng nhập…",
            (false, true) => "Kết nối",
            (false, false) => "Đăng nhập",
        };
        let viec = kk::hop(
            ctx,
            "bt_dang_nhap_kho",
            if ket_noi_lai { "Kết nối kho" } else { "Đăng nhập kho" },
            |ui, la_rh| {
                ui.add_enabled_ui(!dang, |ui| self.than(ui, la_rh, &goi_y_ten, da_co));
                if let Some(l) = &self.loi {
                    kk::ghi_chu(ui, la_rh, l, kk::mau_loi(la_rh));
                }
            },
            "",
            &[NutKho::phu("Huỷ"), NutKho::chinh(nhan_dn, !dang)],
        );
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !dang {
            bat_dau = true;
        }
        match viec {
            Some(Viec::Nut(1)) => bat_dau = true,
            Some(Viec::Nut(0) | Viec::Dong) => return KetQuaDangNhap::Huy,
            _ => {}
        }
        if bat_dau && !dang {
            self.bat_dau(ctx, &**kho);
        }
        KetQuaDangNhap::Mo
    }

    /// Sau khi kết nối thành công: biểu mẫu khoá mờ, dưới là kết quả kết nối màu xanh.
    fn ve_da_ket_noi(&mut self, ctx: &egui::Context, da_co: &[KhoDangNhap]) -> KetQuaDangNhap {
        let Some(kn) = self.ket_noi.as_ref() else { return KetQuaDangNhap::Mo };
        let (ma, chu) = (kn.ma.clone(), kdn::tom_tat_ket_noi(kn.ds.as_deref()));
        // Kho vừa lưu nằm trong `da_co`: không báo trùng với chính nó
        let khac: Vec<KhoDangNhap> = da_co.iter().filter(|k| k.ma != ma).cloned().collect();
        let goi_y_ten = self.ten_goi_y_khong_trung(&khac);
        let viec = kk::hop(
            ctx,
            "bt_dang_nhap_kho",
            if self.sua.is_some() { "Kết nối kho" } else { "Đăng nhập kho" },
            |ui, la_rh| {
                ui.add_enabled_ui(false, |ui| self.than(ui, la_rh, &goi_y_ten, &khac));
                kk::ghi_chu(ui, la_rh, &chu, kk::mau_ok(la_rh));
            },
            "",
            &[NutKho::phu("Duyệt kho…"), NutKho::chinh("Xong", true)],
        );
        match viec {
            Some(Viec::Nut(0)) => KetQuaDangNhap::Duyet(ma),
            Some(Viec::Nut(_) | Viec::Dong) => KetQuaDangNhap::Xong,
            None => KetQuaDangNhap::Mo,
        }
    }

    /// Thân biểu mẫu. `goi_y_ten` = tên tự đặt (đã tránh trùng); `da_co` = các kho khác (để báo trùng tên).
    fn than(&mut self, ui: &mut egui::Ui, la_rh: bool, goi_y_ten: &str, da_co: &[KhoDangNhap]) {
        kk::truong(ui, la_rh, "Loại kho", |ui| {
            let doi_duoc = self.sua.is_none();
            ui.add_enabled_ui(doi_duoc, |ui| {
                if dai_loai_kho(ui, la_rh, &mut self.loai) {
                    self.loi = None;
                }
            });
        });
        let cao = kk::cao_o(ui.ctx(), la_rh);
        match self.loai {
            LoaiLuuTru::MinIo => {
                kk::truong(ui, la_rh, "Địa chỉ máy chủ", |ui| {
                    let r = ui.add_sized([ui.available_width(), cao], kk::o_nhap(la_rh, &mut self.dia_chi).hint_text("http://10.20.0.36:9000"));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Địa chỉ máy chủ"));
                });
            }
            LoaiLuuTru::S3 => kk::truong(ui, la_rh, "", |ui| kk::ghi_chu(ui, la_rh, "Chỉ cần khoá truy cập; vùng của từng bucket tự dò.", kk::mau_phu(la_rh))),
            _ => {
                kk::truong(ui, la_rh, "Đăng nhập bằng", |ui| {
                    ui.horizontal(|ui| {
                        let truoc = self.sa_gcs;
                        ui.radio_value(&mut self.sa_gcs, false, "Khoá HMAC");
                        ui.radio_value(&mut self.sa_gcs, true, "Service account (file JSON)");
                        if self.sa_gcs != truoc {
                            self.access.clear();
                            self.bi_mat.clear();
                            self.loi = None;
                        }
                    });
                    let ghi = if self.sa_gcs {
                        "Cùng file khoá với Gemini (Vertex AI) / Google Sheet. Cấp cho service account vai trò Storage Object Admin trên bucket (hoặc Storage Admin để liệt kê bucket)."
                    } else {
                        "Khoá HMAC của Cloud Storage (Cài đặt › Khả năng tương tác)."
                    };
                    kk::ghi_chu(ui, la_rh, ghi, kk::mau_phu(la_rh));
                });
            }
        }
        if self.la_sa() {
            self.o_file_sa(ui, la_rh);
        } else {
            self.o_hmac(ui, la_rh, cao);
        }
        self.o_nho_va_ten(ui, la_rh, cao, goi_y_ten, da_co);
    }

    /// Ô chọn file khoá JSON service account (Google Cloud): `access` = `sa:<email>`, `bi_mat` = đường dẫn file.
    fn o_file_sa(&mut self, ui: &mut egui::Ui, la_rh: bool) {
        use crate::chung::luu_tru_s3::luu_tru::TIEN_TO_SA;
        kk::truong(ui, la_rh, "File khoá JSON", |ui| {
            ui.horizontal(|ui| {
                let email = self.access.trim().strip_prefix(TIEN_TO_SA).unwrap_or_default().to_string();
                let chu = if email.is_empty() { "chưa chọn".to_string() } else { email };
                ui.label(egui::RichText::new(chu).strong());
                let nhan = if self.access.trim().is_empty() { "Chọn file khoá…" } else { "Đổi…" };
                if ui.button(nhan).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                        let duong_dan = p.display().to_string();
                        match crate::chuc_nang::boc_tach::core::sheet::doc_khoa_sa(&duong_dan) {
                            Ok((email, _)) => {
                                let k = KhoaTruyCap::service_account(&email, &duong_dan);
                                self.access = k.access.clone();
                                self.bi_mat = Zeroizing::new(k.bi_mat.to_string());
                                self.loi = None;
                            }
                            Err(e) => self.loi = Some(e),
                        }
                    }
                }
            });
            if self.dung_khoa_luu() && self.bi_mat.trim().is_empty() {
                kk::ghi_chu(ui, la_rh, "Đang dùng file khoá đã lưu.", kk::mau_phu(la_rh));
            }
        });
    }

    /// Hai ô Access key + Secret key (khoá HMAC / S3).
    fn o_hmac(&mut self, ui: &mut egui::Ui, la_rh: bool, cao: f32) {
        kk::truong(ui, la_rh, "Access key", |ui| {
            let r = ui.add_sized([ui.available_width(), cao], kk::o_nhap(la_rh, &mut self.access));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Access key"));
        });
        let dung_luu = self.dung_khoa_luu();
        kk::truong(ui, la_rh, "Secret key", |ui| {
            let o = kk::o_nhap(la_rh, &mut self.bi_mat).password(true);
            let r = ui.add_sized([ui.available_width(), cao], if dung_luu { o.hint_text("Để trống nếu muốn dùng khoá đã lưu") } else { o });
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, "Secret key"));
            if dung_luu {
                kk::ghi_chu(ui, la_rh, "Để trống nếu muốn dùng khoá đã lưu.", kk::mau_phu(la_rh));
            }
        });
    }

    /// Ô nhớ khoá + tên kho.
    fn o_nho_va_ten(&mut self, ui: &mut egui::Ui, la_rh: bool, cao: f32, goi_y_ten: &str, da_co: &[KhoDangNhap]) {
        kk::truong(ui, la_rh, "", |ui| {
            kh::o_tick(ui, &mut self.nho, "Nhớ khoá truy cập trên máy này");
            let ghi = if self.nho { "Khoá lưu mã hoá trong thư mục dữ liệu của app; lần sau không phải nhập lại." } else { "Chỉ dùng trong phiên này; đóng ứng dụng là phải nhập lại khoá." };
            kk::ghi_chu(ui, la_rh, ghi, kk::mau_phu(la_rh));
        });
        let bo_qua = self.sua.as_ref().map(|k| k.ma.clone());
        kk::truong(ui, la_rh, "Tên kho", |ui| {
            // Chưa tự sửa: ô hiện tên tự đặt (đi theo loại, địa chỉ và khoá); sửa rồi thì giữ tên đã gõ
            if !self.ten_tuy_chinh {
                self.ten = goi_y_ten.to_string();
            }
            let truoc = self.ten.clone();
            let r = ui.add_sized([ui.available_width(), cao], kk::o_nhap(la_rh, &mut self.ten).hint_text(goi_y_ten));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên kho"));
            if self.ten != truoc {
                self.ten_tuy_chinh = !self.ten.trim().is_empty();
            }
            // Trùng tên kho khác: báo và cho biết tên sẽ lưu
            if kdn::trung_ten(&self.ten, da_co, bo_qua.as_deref()) {
                let se_luu = kdn::ten_khong_trung(&self.ten, da_co, bo_qua.as_deref());
                kk::ghi_chu(ui, la_rh, &format!("Đã có kho tên này: sẽ lưu thành \u{201c}{se_luu}\u{201d}."), MAU_CANH_BAO);
            }
        });
    }
}

/// Màu chữ cảnh báo (trùng tên kho).
const MAU_CANH_BAO: egui::Color32 = egui::Color32::from_rgb(0x9A, 0x5B, 0x00);

/// Dải chọn loại kho: ba ô bằng nhau (biểu tượng + tên ngắn). Ô đang chọn viền / nền màu nhấn (Red Hat: nền nhạt viền
/// nhấn, Cổ điển: viền xanh mỏng); rê chuột sáng nhẹ. Trả `true` khi đổi loại.
fn dai_loai_kho(ui: &mut egui::Ui, la_rh: bool, loai: &mut LoaiLuuTru) -> bool {
    let bat = ui.is_enabled();
    let nhan = crate::giao_dien::chu_de::nhan(ui.ctx());
    let khe = 8.0;
    let rong = ((ui.available_width() - khe * 2.0) / 3.0).max(60.0);
    let cao = crate::giao_dien::chu_de::khung(54.0);
    let mut doi = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = khe;
        for l in kdn::THU_TU_LOAI {
            let ten = kdn::ten_loai_ngan(l);
            let chon = *loai == l;
            let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), egui::Sense::click());
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, bat, chon, ten));
            let re = bat && ph.hovered();
            let (nen, vien, mau) = match (la_rh, chon) {
                (true, true) => (nhan.nhat, egui::Stroke::new(2.0, nhan.chinh), nhan.dam),
                (true, false) => (if re { egui::Color32::from_gray(0xF2) } else { egui::Color32::WHITE }, egui::Stroke::new(1.0, if re { nhan.chinh } else { egui::Color32::from_gray(0xC7) }), kk::mau_phu(true)),
                (false, true) => (egui::Color32::from_rgb(0xF3, 0xF8, 0xFE), egui::Stroke::new(1.0, crate::giao_dien::chu_de::XANH_COBALT), crate::giao_dien::chu_de::XANH_COBALT),
                (false, false) => (if re { egui::Color32::from_rgb(0xF7, 0xF9, 0xFC) } else { egui::Color32::WHITE }, egui::Stroke::new(1.0, if re { egui::Color32::from_gray(0x8A) } else { egui::Color32::from_gray(0xC7) }), kk::mau_phu(false)),
            };
            let goc = if la_rh { 8.0 } else { 3.0 };
            let mo = if bat { 1.0 } else { 0.5 };
            let pt = ui.painter();
            pt.rect(o, goc, nen.gamma_multiply(mo), egui::Stroke::new(vien.width, vien.color.gamma_multiply(mo)), egui::StrokeKind::Inside);
            super::ve_bieu_tuong(pt, egui::pos2(o.center().x, o.top() + cao * 0.36), l, mau.gamma_multiply(mo), 1.0);
            let g = pt.layout_no_wrap(ten.to_string(), egui::FontId::proportional(crate::giao_dien::chu_de::co(11.5)), if chon { mau } else { kk::mau_chinh(la_rh) }.gamma_multiply(mo));
            pt.galley(egui::pos2(o.center().x - g.size().x / 2.0, o.bottom() - g.size().y - 5.0), g, egui::Color32::PLACEHOLDER);
            if bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !chon {
                *loai = l;
                doi = true;
            }
        }
    });
    doi
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::chung::luu_tru_s3::bi_mat::KhoBoNho;
    use crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia;

    fn kho_bm() -> Arc<dyn KhoBiMat> {
        Arc::new(KhoBoNho::default())
    }

    fn dien(h: &mut HopDangNhap, dia_chi: &str) {
        h.dia_chi = dia_chi.into();
        h.access = " AKIAEXAMPLE ".into();
        *h.bi_mat = " SECRET-KHONG-DUOC-LO ".into();
    }

    fn cho_ket_qua(h: &mut HopDangNhap) -> KetQuaThu {
        let t = std::time::Instant::now();
        loop {
            if let Some(n) = &h.dang {
                if let Ok(kq) = n.try_recv() {
                    h.dang = None;
                    return kq;
                }
            }
            assert!(t.elapsed() < Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn thieu_bao_dung_cau_va_dia_chi_tu_them_http() {
        let mut h = HopDangNhap::moi();
        assert!(h.thieu().unwrap().contains("địa chỉ"), "RustFS mặc định chưa có địa chỉ");
        h.dia_chi = "10.20.0.36:9000/".into();
        assert_eq!(h.dia_chi_chuan(), "http://10.20.0.36:9000");
        assert!(h.thieu().unwrap().contains("Access key"));
        h.dia_chi = "ftp://x".into();
        assert!(h.thieu().unwrap().contains("http"));
        h.loai = LoaiLuuTru::S3;
        assert!(h.thieu().unwrap().contains("Access key"), "Amazon S3 không cần địa chỉ");
        dien(&mut h, "");
        assert_eq!(h.thieu(), None);
    }

    #[test]
    fn dang_nhap_rustfs_thanh_cong_luu_khoa_vao_kho_bi_mat_va_dat_ten() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into())));
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &bm, &[]) else { panic!("phải đăng nhập được") };
        let may = m.dia_chi().trim_start_matches("http://").to_string();
        assert_eq!((k.loai, k.ten.as_str(), k.khong_liet_ke_bucket), (LoaiLuuTru::MinIo, format!("MinIO {may} · …MPLE").as_str(), false));
        assert_eq!(k.goi_y_khoa, "MPLE", "chỉ giữ bốn ký tự cuối Access key");
        assert_eq!(k.dia_chi, m.dia_chi());
        let khoa = kdn::doc_khoa(&*bm, &k).unwrap();
        assert_eq!((khoa.access.as_str(), &**khoa.bi_mat), ("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO"));
        assert!(h.bi_mat.is_empty(), "ô Secret key xoá sau khi lưu");
        assert!(!serde_json::to_string(&k).unwrap().contains("SECRET-KHONG-DUOC-LO"));
    }

    #[test]
    fn khong_co_quyen_liet_ke_van_luu_va_danh_dau_go_ten_bucket() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>AccessDenied</Code></Error>".into())));
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &bm, &[]) else { panic!("AccessDenied vẫn cho lưu") };
        assert!(k.khong_liet_ke_bucket);
    }

    #[test]
    fn sai_khoa_bao_loi_de_hieu_khong_luu_va_khong_lo_khoa() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>InvalidAccessKeyId</Code></Error>".into())));
        let ctx = egui::Context::default();
        let bm = Arc::new(KhoBoNho::default());
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let dyn_bm: Arc<dyn KhoBiMat> = bm.clone();
        assert!(matches!(h.ket_thuc(kq, &dyn_bm, &[]), KetQuaDangNhap::Mo));
        let l = h.loi.clone().unwrap();
        assert!(l.contains("Sai khoá") && !l.contains("SECRET-KHONG-DUOC-LO") && !l.contains("AKIAEXAMPLE"), "{l}");
        assert_eq!(bm.so_muc(), 0, "đăng nhập hỏng không để lại khoá");
    }

    #[test]
    fn dang_nhap_lai_cung_khoa_cap_nhat_kho_co_san_khong_nhan_doi() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, "<ListAllMyBucketsResult><Buckets></Buckets></ListAllMyBucketsResult>".into())));
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(a) = h.ket_thuc(kq, &bm, &[]) else { panic!() };
        let mut h2 = HopDangNhap::moi();
        dien(&mut h2, &format!("{}/", m.dia_chi()));
        *h2.bi_mat = "BI-MAT-MOI".into();
        h2.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h2);
        let KetQuaDangNhap::DaLuu(b) = h2.ket_thuc(kq, &bm, std::slice::from_ref(&a)) else { panic!() };
        assert_eq!(a.ma, b.ma, "cùng kho: giữ mã");
        assert_eq!(&**kdn::doc_khoa(&*bm, &b).unwrap().bi_mat, "BI-MAT-MOI");
    }

    #[test]
    fn thanh_cong_giu_hop_mo_voi_ket_qua_ket_noi_va_nut_duyet_xong() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>b2</Name></Bucket><Bucket><Name>b1</Name></Bucket></Buckets></ListAllMyBucketsResult>".into())));
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &bm, &[]) else { panic!() };
        let kn = h.ket_noi.as_ref().expect("nhớ kết quả kết nối để hộp hiện trạng thái xanh");
        assert_eq!(kn.ma, k.ma);
        assert_eq!(kdn::tom_tat_ket_noi(kn.ds.as_deref()), "Đã kết nối · 2 bucket: b1, b2");
    }

    #[test]
    fn khong_quyen_liet_ke_van_ket_noi_va_giai_thich() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>AccessDenied</Code></Error>".into())));
        let ctx = egui::Context::default();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*kho_bm());
        let kq = cho_ket_qua(&mut h);
        assert!(matches!(h.ket_thuc(kq, &kho_bm(), &[]), KetQuaDangNhap::DaLuu(_)));
        let kn = h.ket_noi.as_ref().unwrap();
        assert!(kn.ds.is_none() && kdn::tom_tat_ket_noi(kn.ds.as_deref()).contains("không có quyền liệt kê bucket"));
    }

    #[test]
    fn sai_khoa_khong_co_ket_noi() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>InvalidAccessKeyId</Code></Error>".into())));
        let ctx = egui::Context::default();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*kho_bm());
        let kq = cho_ket_qua(&mut h);
        assert!(matches!(h.ket_thuc(kq, &kho_bm(), &[]), KetQuaDangNhap::Mo));
        assert!(h.ket_noi.is_none() && h.loi.is_some());
    }

    #[test]
    fn amazon_s3_va_gcs_khong_dung_dia_chi_nguoi_dung() {
        let mut h = HopDangNhap::moi();
        h.loai = LoaiLuuTru::S3;
        h.dia_chi = "http://khong-dung".into();
        h.access = "AKIAIOSFODNN7Q".into();
        assert_eq!(h.ten_goi_y(), "Amazon S3 · …NN7Q");
        h.loai = LoaiLuuTru::Gcs;
        h.access = "GOOG1EABC".into();
        assert_eq!(h.ten_goi_y(), "Google Cloud · …EABC");
    }

    #[test]
    fn dang_nhap_trung_ten_kho_khac_tu_them_so() {
        let m = may_chu_ok();
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        let goi_y = h.ten_goi_y();
        // Kho khác (máy chủ khác, chưa có khoá) đã mang đúng tên tự đặt
        let cu = KhoDangNhap { ma: "cu".into(), ten: goi_y.clone(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.0.0.9:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() };
        assert_eq!(h.ten_goi_y_khong_trung(std::slice::from_ref(&cu)), format!("{goi_y} (2)"), "ô Tên kho gợi ý sẵn tên không trùng");
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &bm, std::slice::from_ref(&cu)) else { panic!() };
        assert_eq!(k.ten, format!("{goi_y} (2)"));
        // Tự gõ tên trùng (khác hoa thường) cũng được thêm số khi lưu
        let mut h2 = HopDangNhap::moi();
        dien(&mut h2, &m.dia_chi());
        h2.access = "AKIA-KHAC".into();
        (h2.ten, h2.ten_tuy_chinh) = ("kho chung".into(), true);
        let ds = [KhoDangNhap { ten: "Kho Chung".into(), ..cu }];
        h2.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h2);
        let KetQuaDangNhap::DaLuu(k2) = h2.ket_thuc(kq, &bm, &ds) else { panic!() };
        assert_eq!(k2.ten, "kho chung (2)");
    }

    #[test]
    fn o_ten_kho_bao_trung_ten_va_ten_se_luu() {
        let da_co = vec![KhoDangNhap { ma: "a".into(), ten: "Kho A".into(), loai: LoaiLuuTru::MinIo, dia_chi: String::new(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }];
        let mut h = HopDangNhap::moi();
        (h.ten, h.ten_tuy_chinh) = ("kho a".into(), true);
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(520.0, 560.0)).build_ui_state(move |ui, h: &mut HopDangNhap| {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            h.than(ui, true, "", &da_co)
        }, h);
        harness.run();
        assert!(harness.query_by_role_and_label(egui::accesskit::Role::TextInput, "Tên kho").is_some());
        assert!(harness.query_by_label("Đã có kho tên này: sẽ lưu thành \u{201c}kho a (2)\u{201d}.").is_some(), "báo trùng tên kèm tên sẽ lưu");
        harness.state_mut().ten = "Kho B".into();
        harness.run();
        assert!(harness.query_by_label("Đã có kho tên này: sẽ lưu thành \u{201c}Kho B (2)\u{201d}.").is_none());
    }

    fn than_harness(la_rh: bool) -> egui_kittest::Harness<'static, HopDangNhap> {
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(520.0, 520.0)).build_ui_state(move |ui, h: &mut HopDangNhap| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            h.than(ui, la_rh, "", &[])
        }, HopDangNhap::moi())
    }

    #[test]
    fn dai_loai_kho_bam_o_doi_loai_va_o_dia_chi_hien_an_theo_ca_hai_mau() {
        for la_rh in [true, false] {
            let mut h = than_harness(la_rh);
            h.run();
            let o_dia_chi = |h: &egui_kittest::Harness<'static, HopDangNhap>| h.query_all_by_role_and_label(egui::accesskit::Role::TextInput, "Địa chỉ máy chủ").count();
            assert_eq!((h.state().loai, o_dia_chi(&h)), (LoaiLuuTru::MinIo, 1), "mặc định RustFS / MinIO có ô Địa chỉ");
            for ten in ["RustFS / MinIO", "Amazon S3", "Google Cloud"] {
                assert_eq!(h.query_all_by_role_and_label(egui::accesskit::Role::RadioButton, ten).count(), 1, "{ten}");
            }
            h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Amazon S3").click();
            h.run();
            assert_eq!((h.state().loai, o_dia_chi(&h)), (LoaiLuuTru::S3, 0), "Amazon S3 ẩn ô Địa chỉ");
            h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Google Cloud").click();
            h.run();
            assert_eq!((h.state().loai, o_dia_chi(&h)), (LoaiLuuTru::Gcs, 0));
            h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "RustFS / MinIO").click();
            h.run();
            assert_eq!((h.state().loai, o_dia_chi(&h)), (LoaiLuuTru::MinIo, 1), "quay lại RustFS / MinIO hiện lại ô Địa chỉ");
        }
    }

    #[test]
    fn ket_noi_lai_khoa_loai_kho_khong_cho_doi() {
        let k = KhoDangNhap { ma: "k1".into(), ten: "RustFS a".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.0.0.5:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() };
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(520.0, 520.0)).build_ui_state(move |ui, h: &mut HopDangNhap| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            h.than(ui, true, "", &[])
        }, HopDangNhap::ket_noi(&k, &KhoBoNho::default()));
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Amazon S3").click();
        h.run();
        assert_eq!(h.state().loai, LoaiLuuTru::MinIo);
    }

    fn may_chu_ok() -> MayChuGia {
        MayChuGia::chay(Arc::new(|_, _| (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into())))
    }

    fn thu_muc_tam(ten: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_dn_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Đăng nhập (tick Nhớ) vào kho khoá thật (file mã hoá AES theo máy) rồi "mở lại app" bằng đối tượng kho mới cùng
    /// đường dẫn: khoá phải còn nguyên, trạng thái "Đã lưu khoá".
    #[test]
    fn toan_luong_tick_nho_luu_that_va_doc_lai_sau_khi_mo_lai_app() {
        let m = may_chu_ok();
        let d = thu_muc_tam("nho");
        let f = d.join("scan_canon_khoa.json");
        let kho_lan_1 = bi_mat::kho_tep_that(f.clone());
        let ctx = egui::Context::default();
        let mut h = HopDangNhap::moi();
        assert!(h.nho, "mặc định bật Nhớ khoá truy cập");
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*kho_lan_1);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &kho_lan_1, &[]) else { panic!("phải đăng nhập được") };
        assert!(f.is_file());
        assert!(!std::fs::read_to_string(&f).unwrap().contains("SECRET-KHONG-DUOC-LO"));
        drop(kho_lan_1);
        let kho_lan_2 = bi_mat::kho_tep_that(f);
        assert_eq!(kdn::trang_thai_khoa(&*kho_lan_2, &k), kdn::TrangThaiKhoa::DaLuu);
        let khoa = kdn::doc_khoa(&*kho_lan_2, &k).unwrap();
        assert_eq!((khoa.access.as_str(), &**khoa.bi_mat), ("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bo_tick_nho_chi_giu_trong_phien_khong_ghi_dia_va_mat_khi_mo_lai_app() {
        let m = may_chu_ok();
        let d = thu_muc_tam("phien");
        let f = d.join("scan_canon_khoa.json");
        let kho = bi_mat::kho_tep_that(f.clone());
        let ctx = egui::Context::default();
        let mut h = HopDangNhap::moi();
        h.nho = false;
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*kho);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &kho, &[]) else { panic!() };
        assert_eq!(kdn::trang_thai_khoa(&*kho, &k), kdn::TrangThaiKhoa::ChiPhien);
        assert!(kdn::doc_khoa(&*kho, &k).is_some(), "trong phiên vẫn dùng được");
        assert!(!f.exists(), "không ghi ra đĩa");
        assert_eq!(kdn::trang_thai_khoa(&*bi_mat::kho_tep_that(f), &k), kdn::TrangThaiKhoa::Chua);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ket_noi_lai_dien_san_de_trong_secret_dung_khoa_da_luu_giu_ma_kho() {
        let m = may_chu_ok();
        let ctx = egui::Context::default();
        let bm = kho_bm();
        let mut h = HopDangNhap::moi();
        dien(&mut h, &m.dia_chi());
        h.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h);
        let KetQuaDangNhap::DaLuu(k) = h.ket_thuc(kq, &bm, &[]) else { panic!() };
        let mut h2 = HopDangNhap::ket_noi(&k, &*bm);
        assert_eq!((h2.loai, h2.dia_chi.as_str(), h2.access.as_str(), h2.ten.as_str()), (k.loai, k.dia_chi.as_str(), "AKIAEXAMPLE", k.ten.as_str()));
        assert!(h2.bi_mat.is_empty() && h2.thieu().is_none(), "để trống Secret thì dùng khoá đã lưu");
        h2.access = "AKIA-KHAC".into();
        assert!(h2.thieu().is_some(), "đổi Access key thì phải nhập lại Secret key");
        h2.access = "AKIAEXAMPLE".into();
        h2.nho = false;
        h2.bat_dau(&ctx, &*bm);
        let kq = cho_ket_qua(&mut h2);
        let KetQuaDangNhap::DaLuu(k2) = h2.ket_thuc(kq, &bm, std::slice::from_ref(&k)) else { panic!() };
        assert_eq!(k2.ma, k.ma, "giữ mã kho");
        assert_eq!(&**kdn::doc_khoa(&*bm, &k2).unwrap().bi_mat, "SECRET-KHONG-DUOC-LO", "đúng khoá đã lưu");
    }

    #[test]
    fn ket_noi_kho_chua_co_khoa_dien_san_dia_chi_va_ten() {
        let k = KhoDangNhap { ma: "k1".into(), ten: "RustFS a".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.0.0.5:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() };
        let h = HopDangNhap::ket_noi(&k, &*kho_bm());
        assert_eq!((h.dia_chi.as_str(), h.access.as_str(), h.ten.as_str()), ("http://10.0.0.5:9000", "", "RustFS a"));
        assert!(h.thieu().is_some());
    }
}
