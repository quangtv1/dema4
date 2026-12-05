//! Hộp duyệt kho: bucket → thư mục con → PDF của một kho đã đăng nhập bằng chuột. Mỗi lần mở một thư mục chỉ liệt kê một
//! cấp (`ListObjectsV2` với dấu phân cách `/`, từng trang 1000 mục) nên không tải cả bucket. Việc liệt kê chạy ở luồng nền;
//! giao diện chỉ nhận kết quả. Mỗi cấp hiện đủ thư mục, PDF và file khác (mờ, không chọn được). Ba chế độ:
//! - Chọn thư mục nguồn (Bóc tách): trả `NguonKho` để đồng bộ về bộ đệm.
//! - Xem (từ Cấu hình): chỉ để kiểm tra nội dung kho.
//! - Chọn nơi lưu (Scan Canon, kết quả Bóc tách): thêm "+ Thư mục mới" (đối tượng đánh dấu rỗng để thấy ngay trên máy
//!   chủ) và dòng "Lưu vào: s3://…"; trước khi nhận phải ghi thử được một đối tượng nhỏ rồi xoá, lỗi thì báo và giữ hộp.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Rect, Sense, Stroke};

use super::khung::{self as kk, NutKho, Viec};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, NguonKho};
use crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho;
use crate::chung::luu_tru_s3::luu_tru::{chuan_hoa_tien_to, kiem_ten_thu_muc, KhoaTruyCap};
use crate::chung::luu_tru_s3::s3::{LoiS3, TrangMuc};
use crate::giao_dien::chu_de::khung;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::icon_svg;

type KetQuaBucket = Result<Vec<String>, LoiS3>;
type KetQuaMuc = Result<(String, TrangMuc), LoiS3>;

pub(crate) enum KetQuaDuyet {
    Mo,
    Huy,
    Chon(NguonKho),
    /// Chế độ chọn nơi lưu: đã ghi thử được vào thư mục này.
    NoiLuu(NguonKho),
}

/// Hộp dùng để làm gì.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheDo {
    /// Chọn thư mục nguồn văn bản.
    Chon,
    /// Chỉ xem nội dung kho.
    Xem,
    /// Chọn nơi lưu (có tạo thư mục mới, kiểm quyền ghi).
    NoiLuu,
}

type KetQuaTao = Result<(String, String), LoiS3>;
type KetQuaGhi = Result<String, LoiS3>;

/// Thư mục mới đang gõ tên / đang tạo.
struct TaoThuMuc {
    ten: String,
    dang: Option<(String, Receiver<KetQuaTao>)>,
}

/// Danh sách bucket của kho.
enum TrangBucket {
    Dang,
    Co(Vec<String>),
    /// Không liệt kê được bucket (khoá không có quyền, hay lỗi): gõ tên bucket. Kèm lý do nếu có.
    GoTay(Option<String>),
}

/// Nội dung thư mục đang xem (cộng dồn qua các trang).
#[derive(Default)]
struct NoiDung {
    thu_muc: Vec<String>,
    /// (tên, kích thước byte)
    pdf: Vec<(String, u64)>,
    /// File không phải PDF (chỉ để xem): (tên, kích thước byte)
    khac: Vec<(String, u64)>,
    trang_ke: Option<String>,
    /// Đã có ít nhất một trang về.
    da_tai: bool,
}

pub(crate) struct HopDuyet {
    kho: KhoDangNhap,
    khoa: Option<Arc<KhoaTruyCap>>,
    bucket: String,
    /// Thư mục hiện tại trong bucket, đã chuẩn hoá: rỗng hoặc "a/b/".
    tien_to: String,
    buckets: TrangBucket,
    muc: NoiDung,
    /// Vùng đã dò theo bucket (Amazon S3) để khỏi dò lại.
    vung: HashMap<String, String>,
    dang_bucket: Option<Receiver<KetQuaBucket>>,
    dang_muc: Option<Receiver<KetQuaMuc>>,
    loi: Option<String>,
    go_bucket: String,
    da_bat_dau: bool,
    che_do: CheDo,
    /// Chế độ chọn nơi lưu: hàng "Thư mục mới" đang mở.
    tao: Option<TaoThuMuc>,
    /// Chế độ chọn nơi lưu: đang ghi thử vào thư mục (vị trí đang thử, kết quả).
    dang_ghi: Option<(NguonKho, Receiver<KetQuaGhi>)>,
    /// Chế độ chọn nơi lưu: đã ghi thử được, chờ trả cho nơi gọi.
    da_ghi: Option<NguonKho>,
}

/// "12,3 MB" cho cột kích thước.
fn dung_luong(byte: u64) -> String {
    const DON_VI: [&str; 4] = ["B", "KB", "MB", "GB"];
    let (mut x, mut i) = (byte as f64, 0);
    while x >= 1024.0 && i < DON_VI.len() - 1 {
        x /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{byte} B") } else { format!("{} {}", crate::giao_dien::dinh_dang::so_thuc((x * 10.0).round() / 10.0), DON_VI[i]) }
}

fn la_pdf(ten: &str) -> bool {
    ten.to_lowercase().ends_with(".pdf")
}

impl HopDuyet {
    /// Mở ở thư mục dùng lần trước của kho (nếu có). `khoa` = khoá đã đọc từ kho bí mật; `None` = kho mất khoá.
    pub fn moi(kho: KhoDangNhap, khoa: Option<KhoaTruyCap>) -> Self {
        let vi_tri = kho.lan_cuoi.clone().unwrap_or_default();
        Self::tu_vi_tri(kho, khoa, vi_tri, CheDo::Chon)
    }

    fn tu_vi_tri(kho: KhoDangNhap, khoa: Option<KhoaTruyCap>, vi_tri: ViTriKho, che_do: CheDo) -> Self {
        let mut vung = HashMap::new();
        if !vi_tri.bucket.is_empty() && !vi_tri.vung.is_empty() {
            vung.insert(vi_tri.bucket.clone(), vi_tri.vung.clone());
        }
        Self {
            khoa: khoa.map(Arc::new),
            bucket: vi_tri.bucket.trim().to_string(),
            tien_to: chuan_hoa_tien_to(&vi_tri.tien_to),
            buckets: TrangBucket::Dang,
            muc: NoiDung::default(),
            vung,
            dang_bucket: None,
            dang_muc: None,
            loi: None,
            go_bucket: String::new(),
            da_bat_dau: false,
            che_do,
            tao: None,
            dang_ghi: None,
            da_ghi: None,
            kho,
        }
    }

    /// Mở để xem nội dung kho (không chọn nguồn).
    pub fn moi_xem(kho: KhoDangNhap, khoa: Option<KhoaTruyCap>) -> Self {
        let vi_tri = kho.lan_cuoi.clone().unwrap_or_default();
        Self::tu_vi_tri(kho, khoa, vi_tri, CheDo::Xem)
    }

    /// Mở để chọn nơi lưu, vào đúng `vi_tri` đã lưu lần trước (chưa có thì thư mục duyệt lần trước của kho).
    pub fn moi_noi_luu(kho: KhoDangNhap, khoa: Option<KhoaTruyCap>, vi_tri: Option<ViTriKho>) -> Self {
        let vi_tri = vi_tri.filter(|v| !v.bucket.trim().is_empty()).or_else(|| kho.lan_cuoi.clone()).unwrap_or_default();
        Self::tu_vi_tri(kho, khoa, vi_tri, CheDo::NoiLuu)
    }

    #[cfg(test)]
    pub fn ma_kho(&self) -> &str {
        &self.kho.ma
    }

    /// Đã chọn bucket, nội dung thư mục đã về và không còn việc nền nào (nút xác nhận bật được).
    #[cfg(test)]
    pub(crate) fn san_sang(&self) -> bool {
        self.nguon().is_some() && self.dang_ghi.is_none() && self.tao.as_ref().is_none_or(|t| t.dang.is_none())
    }

    /// Câu báo lỗi đang hiện (nếu có).
    #[cfg(test)]
    pub(crate) fn loi(&self) -> Option<&str> {
        self.loi.as_deref()
    }

    /// Lần vẽ đầu: nạp danh sách bucket và thư mục đang chọn.
    fn bat_dau(&mut self, ctx: &egui::Context) {
        self.da_bat_dau = true;
        if self.khoa.is_none() {
            self.loi = Some("Không tìm thấy khoá của kho này trong kho khoá mã hoá của app: đăng nhập lại.".into());
            self.buckets = TrangBucket::GoTay(None);
            return;
        }
        if self.kho.khong_liet_ke_bucket {
            self.buckets = TrangBucket::GoTay(Some("Khoá của kho này không có quyền liệt kê bucket: gõ tên bucket.".into()));
        } else {
            self.tai_bucket(ctx);
        }
        if !self.bucket.is_empty() {
            self.tai_muc(ctx, None);
        }
    }

    fn tai_bucket(&mut self, ctx: &egui::Context) {
        let Some(khoa) = self.khoa.clone() else { return };
        self.buckets = TrangBucket::Dang;
        let (kho, ctx) = (self.kho.clone(), ctx.clone());
        let (gui, nhan) = channel();
        self.dang_bucket = Some(nhan);
        std::thread::spawn(move || {
            let _ = gui.send(kdn::liet_ke_bucket(&kho, &khoa));
            ctx.request_repaint();
        });
    }

    /// Nạp thư mục hiện tại: trang đầu (`token` = `None`, thay danh sách) hoặc trang kế (nối thêm).
    fn tai_muc(&mut self, ctx: &egui::Context, token: Option<String>) {
        let Some(khoa) = self.khoa.clone() else { return };
        if self.bucket.is_empty() {
            return;
        }
        if token.is_none() {
            self.muc = NoiDung::default();
        }
        self.loi = None;
        let (kho, ctx) = (self.kho.clone(), ctx.clone());
        let (bucket, tien_to, vung) = (self.bucket.clone(), self.tien_to.clone(), self.vung.get(&self.bucket).cloned());
        let (gui, nhan) = channel();
        self.dang_muc = Some(nhan);
        std::thread::spawn(move || {
            let _ = gui.send(kdn::liet_ke_muc(&kho, &khoa, &bucket, vung.as_deref(), &tien_to, token.as_deref()));
            ctx.request_repaint();
        });
    }

    /// Nhận kết quả từ các luồng nền.
    fn nhan(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.dang_bucket {
            match n.try_recv() {
                Ok(kq) => {
                    self.dang_bucket = None;
                    match kq {
                        Ok(ds) => {
                            // Chỉ có một bucket và chưa chọn gì: vào luôn
                            let vao_luon = (self.bucket.is_empty() && ds.len() == 1).then(|| ds[0].clone());
                            self.buckets = TrangBucket::Co(ds);
                            if let Some(b) = vao_luon {
                                self.chon_bucket(ctx, b);
                            }
                        }
                        Err(e) => {
                            // Không có quyền liệt kê (hay lỗi khác): vẫn duyệt được nếu biết tên bucket
                            self.buckets = TrangBucket::GoTay(Some(format!("Không liệt kê được bucket ({}). Gõ tên bucket để mở.", e.chu().trim_end_matches('.'))));
                        }
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => {
                    self.dang_bucket = None;
                    self.buckets = TrangBucket::GoTay(Some("Luồng liệt kê bị ngắt: gõ tên bucket để mở.".into()));
                }
            }
        }
        if let Some(n) = &self.dang_muc {
            match n.try_recv() {
                Ok(kq) => {
                    self.dang_muc = None;
                    match kq {
                        Ok((vung, trang)) => {
                            self.vung.insert(self.bucket.clone(), vung);
                            let tien_to = self.tien_to.clone();
                            self.muc.thu_muc.extend(trang.thu_muc);
                            for d in trang.doi_tuong {
                                let ten = d.khoa.strip_prefix(tien_to.as_str()).unwrap_or(&d.khoa).to_string();
                                if ten.is_empty() || ten.contains('/') {
                                    continue;
                                }
                                if la_pdf(&ten) { self.muc.pdf.push((ten, d.kich_thuoc)) } else { self.muc.khac.push((ten, d.kich_thuoc)) }
                            }
                            self.muc.trang_ke = trang.trang_ke;
                            self.muc.da_tai = true;
                        }
                        Err(e) => self.loi = Some(e.chu()),
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => {
                    self.dang_muc = None;
                    self.loi = Some("Luồng liệt kê bị ngắt, bấm Làm mới.".into());
                }
            }
        }
        self.nhan_tao_va_ghi(ctx);
    }

    /// Nhận kết quả tạo thư mục mới và ghi thử (chế độ chọn nơi lưu).
    fn nhan_tao_va_ghi(&mut self, ctx: &egui::Context) {
        if let Some(t) = &mut self.tao {
            if let Some((ten, n)) = &t.dang {
                let ten = ten.clone();
                match n.try_recv() {
                    Ok(Ok((vung, _khoa))) => {
                        self.vung.insert(self.bucket.clone(), vung);
                        self.tao = None;
                        // Vào thẳng thư mục vừa tạo
                        self.vao(ctx, &ten);
                    }
                    Ok(Err(e)) => {
                        self.loi = Some(format!("Không tạo được thư mục: {}", e.chu()));
                        if let Some(t) = &mut self.tao {
                            t.dang = None;
                        }
                    }
                    Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                    Err(TryRecvError::Disconnected) => {
                        self.loi = Some("Luồng tạo thư mục bị ngắt, thử lại.".into());
                        t.dang = None;
                    }
                }
            }
        }
        if let Some((n, nhan)) = &self.dang_ghi {
            let n = n.clone();
            match nhan.try_recv() {
                Ok(Ok(vung)) => {
                    self.dang_ghi = None;
                    self.vung.insert(n.bucket.clone(), vung.clone());
                    self.da_ghi = Some(NguonKho { vung, ..n });
                }
                Ok(Err(e)) => {
                    self.dang_ghi = None;
                    let dich = self.kho.duong_dan(&n.vi_tri());
                    self.loi = Some(format!("Không ghi được vào {dich}: {} Chọn thư mục khác hoặc nhờ quản trị cấp quyền ghi.", e.chu()));
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
                Err(TryRecvError::Disconnected) => {
                    self.dang_ghi = None;
                    self.loi = Some("Luồng kiểm quyền ghi bị ngắt, thử lại.".into());
                }
            }
        }
    }

    /// Bấm "Lưu vào thư mục này": ghi thử một đối tượng nhỏ rồi xoá ở luồng nền; được thì `ve` trả `NoiLuu`.
    fn bat_dau_kiem_ghi(&mut self, ctx: &egui::Context) {
        let (Some(khoa), Some(n)) = (self.khoa.clone(), self.nguon()) else { return };
        if self.dang_ghi.is_some() {
            return;
        }
        self.loi = None;
        let (kho, ctx, vt) = (self.kho.clone(), ctx.clone(), n.vi_tri());
        let (gui, nhan) = channel();
        self.dang_ghi = Some((n, nhan));
        std::thread::spawn(move || {
            let _ = gui.send(kdn::kiem_quyen_ghi(&kho, &khoa, &vt));
            ctx.request_repaint();
        });
    }

    /// Gõ tên thư mục mới xong: tạo ở luồng nền, tạo được thì vào thư mục đó.
    fn bat_dau_tao(&mut self, ctx: &egui::Context) {
        let (Some(khoa), Some(t)) = (self.khoa.clone(), self.tao.as_mut()) else { return };
        if t.dang.is_some() || self.bucket.is_empty() {
            return;
        }
        let ten = match kiem_ten_thu_muc(&t.ten) {
            Ok(x) => x,
            Err(e) => {
                self.loi = Some(e);
                return;
            }
        };
        self.loi = None;
        let vt = ViTriKho { bucket: self.bucket.clone(), tien_to: self.tien_to.clone(), vung: self.vung.get(&self.bucket).cloned().unwrap_or_default() };
        let (kho, ctx) = (self.kho.clone(), ctx.clone());
        let (gui, nhan) = channel();
        t.dang = Some((ten.clone(), nhan));
        std::thread::spawn(move || {
            let _ = gui.send(kdn::tao_thu_muc(&kho, &khoa, &vt, &ten));
            ctx.request_repaint();
        });
    }

    fn chon_bucket(&mut self, ctx: &egui::Context, bucket: String) {
        self.tao = None;
        self.bucket = bucket.trim().to_string();
        self.tien_to.clear();
        self.tai_muc(ctx, None);
    }

    /// Vào thư mục con `ten` của thư mục hiện tại.
    fn vao(&mut self, ctx: &egui::Context, ten: &str) {
        self.tao = None;
        self.tien_to = format!("{}{ten}/", self.tien_to);
        self.tai_muc(ctx, None);
    }

    /// Lùi về `so_doan` đoạn đầu của đường dẫn (0 = gốc bucket).
    fn len_den(&mut self, ctx: &egui::Context, so_doan: usize) {
        self.tao = None;
        let doan: Vec<&str> = self.tien_to.split('/').filter(|d| !d.is_empty()).take(so_doan).collect();
        self.tien_to = doan.iter().map(|d| format!("{d}/")).collect();
        self.tai_muc(ctx, None);
    }

    fn lam_moi(&mut self, ctx: &egui::Context) {
        if matches!(self.buckets, TrangBucket::Co(_)) || (self.dang_bucket.is_none() && !self.kho.khong_liet_ke_bucket && self.khoa.is_some() && !matches!(self.buckets, TrangBucket::GoTay(_))) {
            self.tai_bucket(ctx);
        }
        self.tai_muc(ctx, None);
    }

    /// Nguồn sẽ chọn nếu bấm "Chọn thư mục này": chỉ khi đã chọn bucket và nội dung đã về.
    pub fn nguon(&self) -> Option<NguonKho> {
        let san_sang = !self.bucket.is_empty() && self.muc.da_tai && self.dang_muc.is_none();
        san_sang.then(|| NguonKho { ma_kho: self.kho.ma.clone(), bucket: self.bucket.clone(), tien_to: self.tien_to.clone(), vung: self.vung.get(&self.bucket).cloned().unwrap_or_default() })
    }

    /// "x thư mục · y PDF · z file khác" (thêm "+" khi còn trang kế), kèm ghi chú bóc tách lấy cả thư mục con.
    fn tom_tat_muc(&self) -> String {
        let them = if self.muc.trang_ke.is_some() { "+" } else { "" };
        let m = &self.muc;
        let dem = format!("{}{them} thư mục · {}{them} PDF · {}{them} file khác", so_nguyen(m.thu_muc.len()), so_nguyen(m.pdf.len()), so_nguyen(m.khac.len()));
        if self.che_do == CheDo::Chon { format!("{dem}. Khi chọn, Bóc tách lấy cả PDF trong thư mục con.") } else { dem }
    }

    fn nhan_chon(&self) -> String {
        let n = self.muc.pdf.len();
        let them = if self.muc.trang_ke.is_some() { "+" } else { "" };
        format!("Chọn thư mục này ({}{them} PDF)", so_nguyen(n))
    }

    /// Vẽ hộp và xử lý nút.
    pub fn ve(&mut self, ctx: &egui::Context) -> KetQuaDuyet {
        if !self.da_bat_dau {
            self.bat_dau(ctx);
        }
        self.nhan(ctx);
        if let Some(n) = self.da_ghi.take() {
            return KetQuaDuyet::NoiLuu(n);
        }
        let che_do = self.che_do;
        let ten_hop = match che_do {
            CheDo::NoiLuu => format!("Chọn nơi lưu · {}", self.kho.ten),
            _ => format!("Chọn thư mục trên kho · {}", self.kho.ten),
        };
        let nhan_chon = match che_do {
            CheDo::NoiLuu if self.dang_ghi.is_some() => "Đang kiểm quyền ghi…".to_string(),
            CheDo::NoiLuu => "Lưu vào thư mục này".to_string(),
            _ => self.nhan_chon(),
        };
        let chon = self.nguon();
        let ranh = self.dang_ghi.is_none() && self.tao.as_ref().is_none_or(|t| t.dang.is_none());
        let nut_xem = [NutKho::chinh("Đóng", true)];
        let nut_chon = [NutKho::phu("Huỷ"), NutKho::chinh(&nhan_chon, chon.is_some() && ranh)];
        let mut viec = kk::hop(ctx, "bt_duyet_kho", &ten_hop, |ui, la_rh| self.than(ui, la_rh), "", if che_do == CheDo::Xem { &nut_xem } else { &nut_chon });
        if che_do == CheDo::Xem {
            return if viec.is_some() { KetQuaDuyet::Huy } else { KetQuaDuyet::Mo };
        }
        // Chọn nơi lưu có ô gõ (tên bucket, tên thư mục mới): Enter ở đó không được coi là xác nhận cả hộp
        let co_o_go = che_do == CheDo::NoiLuu && (self.tao.is_some() || matches!(self.buckets, TrangBucket::GoTay(_)));
        if viec.is_none() && chon.is_some() && ranh && !co_o_go && ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !ctx.text_edit_focused() {
            viec = Some(Viec::Nut(1));
        }
        match (viec, che_do) {
            (Some(Viec::Nut(1)), CheDo::NoiLuu) => {
                self.bat_dau_kiem_ghi(ctx);
                KetQuaDuyet::Mo
            }
            (Some(Viec::Nut(1)), _) => chon.map_or(KetQuaDuyet::Mo, KetQuaDuyet::Chon),
            (Some(Viec::Nut(_) | Viec::Dong), _) => KetQuaDuyet::Huy,
            (None, _) => KetQuaDuyet::Mo,
        }
    }

    fn than(&mut self, ui: &mut egui::Ui, la_rh: bool) {
        let ctx = ui.ctx().clone();
        let mau_phu = kk::mau_phu(la_rh);
        kk::truong(ui, la_rh, "Kho", |ui| {
            let mut dong = self.kho.ten_loai().to_string();
            let dc = self.kho.dia_chi_hien();
            if !dc.is_empty() {
                dong = format!("{dong} · {dc}");
            }
            ui.label(kk::chu(la_rh, &dong, mau_phu));
        });
        let cao = kk::cao_o(&ctx, la_rh);
        let mut doi_bucket = None;
        let mut lam_moi = false;
        let mut mo_tao = false;
        kk::truong(ui, la_rh, "Bucket", |ui| {
            ui.horizontal(|ui| {
                match &self.buckets {
                    TrangBucket::Dang => {
                        ui.label(kk::chu(la_rh, "Đang tải danh sách bucket…", mau_phu));
                    }
                    TrangBucket::Co(ds) => {
                        let mut ds_chon: Vec<(String, String)> = ds.iter().map(|b| (b.clone(), b.clone())).collect();
                        if !self.bucket.is_empty() && !ds.contains(&self.bucket) {
                            ds_chon.insert(0, (self.bucket.clone(), self.bucket.clone()));
                        }
                        if self.bucket.is_empty() {
                            ds_chon.insert(0, (String::new(), "— Chọn bucket —".into()));
                        }
                        let mut b = self.bucket.clone();
                        if crate::giao_dien::o_dieu_khien::combo(ui, "bt_duyet_kho_bucket", &mut b, &ds_chon, "Bucket", 300.0) && !b.is_empty() {
                            doi_bucket = Some(b);
                        }
                    }
                    TrangBucket::GoTay(_) => {
                        let r = ui.add_sized([260.0, cao], kk::o_nhap(la_rh, &mut self.go_bucket).hint_text("Tên bucket"));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên bucket"));
                        let hop_le = !self.go_bucket.trim().is_empty() && !self.go_bucket.trim().contains(['/', '\\', ' ', '?', '#', '%']);
                        let mo = ui.add_enabled(hop_le, egui::Button::new("Mở")).clicked() || (r.lost_focus() && hop_le && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if mo {
                            doi_bucket = Some(self.go_bucket.trim().to_string());
                        }
                    }
                }
                if ui.add_enabled(self.khoa.is_some(), egui::Button::new("Làm mới")).on_hover_text("Tải lại danh sách").clicked() {
                    lam_moi = true;
                }
                if self.che_do == CheDo::NoiLuu {
                    let bat = !self.bucket.is_empty() && self.muc.da_tai && self.dang_muc.is_none() && self.tao.is_none() && self.dang_ghi.is_none();
                    if ui.add_enabled(bat, egui::Button::new("+ Thư mục mới")).on_hover_text("Tạo thư mục con trong thư mục đang xem").clicked() {
                        mo_tao = true;
                    }
                }
            });
            if let TrangBucket::GoTay(Some(ly_do)) = &self.buckets {
                kk::ghi_chu(ui, la_rh, ly_do, mau_phu);
            }
        });
        let mut len_den = None;
        kk::truong(ui, la_rh, "Đường dẫn", |ui| {
            if self.bucket.is_empty() {
                ui.label(kk::chu(la_rh, "Chưa chọn bucket", mau_phu));
                return;
            }
            let doan: Vec<String> = self.tien_to.split('/').filter(|d| !d.is_empty()).map(str::to_string).collect();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut them = |ui: &mut egui::Ui, ten: &str, so_doan: usize, la_cuoi: bool| {
                    if la_cuoi {
                        ui.label(kk::chu(la_rh, ten, kk::mau_chinh(la_rh)).strong());
                    } else if ui.add(egui::Button::new(kk::chu(la_rh, ten, crate::giao_dien::chu_de::MD_LINK)).frame(false)).on_hover_text("Về thư mục này").clicked() {
                        len_den = Some(so_doan);
                    }
                };
                them(ui, &self.bucket, 0, doan.is_empty());
                for (i, d) in doan.iter().enumerate() {
                    ui.label(kk::chu(la_rh, "/", mau_phu));
                    them(ui, d, i + 1, i + 1 == doan.len());
                }
            });
        });
        let mut vao = None;
        let mut them_trang = false;
        self.danh_sach(ui, la_rh, &mut vao, &mut them_trang);
        // Dòng tóm tắt dưới danh sách
        let tom_tat = if let Some(l) = &self.loi {
            (l.clone(), kk::mau_loi(la_rh))
        } else if self.dang_muc.is_some() {
            ("Đang tải…".to_string(), mau_phu)
        } else if self.muc.da_tai {
            (self.tom_tat_muc(), mau_phu)
        } else {
            (String::new(), mau_phu)
        };
        if !tom_tat.0.is_empty() {
            kk::ghi_chu(ui, la_rh, &tom_tat.0, tom_tat.1);
        }
        let (mut tao_xong, mut tao_huy) = (false, false);
        if self.che_do == CheDo::NoiLuu {
            if let Some(t) = &mut self.tao {
                kk::truong(ui, la_rh, "Thư mục mới", |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add_sized([220.0, cao], kk::o_nhap(la_rh, &mut t.ten).hint_text("Tên thư mục (một cấp)"));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên thư mục mới"));
                        let dang = t.dang.is_some();
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(!dang && !t.ten.trim().is_empty(), egui::Button::new(if dang { "Đang tạo…" } else { "Tạo" })).clicked() || (enter && !dang) {
                            tao_xong = true;
                        }
                        if ui.add_enabled(!dang, egui::Button::new("Huỷ")).clicked() {
                            tao_huy = true;
                        }
                    });
                });
            }
            kk::truong(ui, la_rh, "Lưu vào", |ui| {
                if self.bucket.is_empty() {
                    ui.label(kk::chu(la_rh, "Chưa chọn bucket", mau_phu));
                } else {
                    let vt = ViTriKho { bucket: self.bucket.clone(), tien_to: self.tien_to.clone(), vung: String::new() };
                    ui.label(kk::chu(la_rh, &self.kho.duong_dan(&vt), kk::mau_chinh(la_rh)).strong());
                }
            });
        }
        // Áp việc người dùng bấm (sau khi vẽ xong để khỏi mượn trùng)
        if mo_tao {
            self.tao = Some(TaoThuMuc { ten: String::new(), dang: None });
        } else if tao_huy {
            self.tao = None;
        } else if tao_xong {
            self.bat_dau_tao(&ctx);
        }
        if let Some(b) = doi_bucket {
            self.chon_bucket(&ctx, b);
        } else if let Some(ten) = vao {
            self.vao(&ctx, &ten);
        } else if let Some(n) = len_den {
            self.len_den(&ctx, n);
        } else if lam_moi {
            self.lam_moi(&ctx);
        } else if them_trang {
            if let Some(t) = self.muc.trang_ke.clone() {
                self.tai_muc(&ctx, Some(t));
            }
        }
    }

    /// Khung cuộn: thư mục con rồi PDF, mỗi mục một hàng.
    fn danh_sach(&self, ui: &mut egui::Ui, la_rh: bool, vao: &mut Option<String>, them_trang: &mut bool) {
        let cao_khung = khung(250.0);
        let vien = if la_rh { crate::giao_dien::rh::VIEN } else { crate::giao_dien::chu_de::VIEN_NHAT };
        egui::Frame::new().stroke(Stroke::new(1.0, vien)).corner_radius(if la_rh { 8 } else { 3 }).fill(egui::Color32::WHITE).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("bt_duyet_kho_ds").max_height(cao_khung).min_scrolled_height(cao_khung).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let dang_tai_dau = self.dang_muc.is_some() && !self.muc.da_tai;
                if self.bucket.is_empty() || dang_tai_dau {
                    let chu = if self.bucket.is_empty() { "Chọn bucket để xem thư mục" } else { "Đang tải…" };
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| ui.label(kk::chu(la_rh, chu, kk::mau_phu(la_rh))));
                    return;
                }
                if self.muc.da_tai && self.muc.thu_muc.is_empty() && self.muc.pdf.is_empty() && self.muc.khac.is_empty() {
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| ui.label(kk::chu(la_rh, "Thư mục trống", kk::mau_phu(la_rh))));
                }
                for ten in &self.muc.thu_muc {
                    if hang(ui, la_rh, "cd_thu_muc", ten, "", true, false).clicked() {
                        *vao = Some(ten.clone());
                    }
                }
                for (ten, kich) in &self.muc.pdf {
                    hang(ui, la_rh, "cd_pdf", ten, &dung_luong(*kich), false, false);
                }
                for (ten, kich) in &self.muc.khac {
                    hang(ui, la_rh, "cd_bang", ten, &dung_luong(*kich), false, true);
                }
                if self.muc.trang_ke.is_some() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        let dang = self.dang_muc.is_some();
                        if ui.add_enabled(!dang, egui::Button::new(if dang { "Đang tải…" } else { "Tải thêm" })).clicked() {
                            *them_trang = true;
                        }
                    });
                    ui.add_space(6.0);
                }
            });
        });
    }
}

/// Một hàng của danh sách: icon, tên, kích thước bên phải. Thư mục bấm được (`bam`), PDF chỉ để xem; `mo` = chữ mờ (file
/// không phải PDF).
fn hang(ui: &mut egui::Ui, la_rh: bool, icon: &str, ten: &str, phu: &str, bam: bool, mo: bool) -> egui::Response {
    let cao = khung(if la_rh { 32.0 } else { 24.0 });
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), if bam { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if bam && ph.hovered() {
        p.rect_filled(r, 0.0, if la_rh { crate::giao_dien::rh::XANH_NHAT } else { crate::giao_dien::chu_de::NUT_HOVER });
    }
    let mau = if mo { kk::mau_phu(la_rh) } else { kk::mau_chinh(la_rh) };
    icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), egui::vec2(16.0, 16.0)), icon, mo.then_some(mau));
    let font = kk::font_hang(la_rh);
    let w_phu = if phu.is_empty() { 0.0 } else { p.layout_no_wrap(phu.into(), font.clone(), mau).size().x + 16.0 };
    let g = crate::giao_dien::rh::cat(p, ten, font.clone(), mau, (r.width() - 40.0 - w_phu).max(40.0), false);
    p.galley(egui::pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, mau);
    if !phu.is_empty() {
        p.text(egui::pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, phu, font, kk::mau_phu(la_rh));
    }
    ph.widget_info(|| egui::WidgetInfo::labeled(if bam { egui::Role::Button } else { egui::Role::Label }, true, ten));
    if bam { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use zeroize::Zeroizing;

    use super::*;
    use crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho;
    use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
    use crate::chung::luu_tru_s3::s3::may_chu_gia::{KichBan, MayChuGia, YeuCau};

    fn khoa() -> KhoaTruyCap {
        KhoaTruyCap { access: "AKIAEXAMPLE".into(), bi_mat: Zeroizing::new("SECRET-KHONG-DUOC-LO".into()) }
    }

    fn kho(dia_chi: &str, lan_cuoi: Option<ViTriKho>) -> KhoDangNhap {
        KhoDangNhap { ma: "k1".into(), ten: "RustFS thu".into(), loai: LoaiLuuTru::MinIo, dia_chi: dia_chi.into(), khong_liet_ke_bucket: false, lan_cuoi, goi_y_khoa: String::new() }
   }

    /// Kho giả: bucket `kho` và `luu`; thư mục `a/` có hai PDF, một TXT, thư mục con `con/`; gốc có thư mục `a/`, `b/`.
    fn may_chu() -> (MayChuGia, Arc<Mutex<Vec<String>>>) {
        let da_goi = Arc::new(Mutex::new(Vec::new()));
        let g2 = da_goi.clone();
        let kich_ban: KichBan = Arc::new(move |y: &YeuCau, _| {
            g2.lock().unwrap().push(format!("{}?{}", y.duong_dan, y.truy_van));
            if y.duong_dan == "/" {
                return (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>luu</Name></Bucket><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into());
            }
            let sach = y.truy_van.replace("%2F", "/");
            let (tien_to, tiep) = (sach.split('&').find_map(|c| c.strip_prefix("prefix=")).unwrap_or(""), sach.contains("continuation-token=T2"));
            let x = match (tien_to, tiep) {
                ("", _) => "<ListBucketResult><IsTruncated>false</IsTruncated><CommonPrefixes><Prefix>a/</Prefix></CommonPrefixes><CommonPrefixes><Prefix>b/</Prefix></CommonPrefixes><Contents><Key>goc.pdf</Key><Size>2048</Size></Contents><Contents><Key>ghi chu.docx</Key><Size>512</Size></Contents></ListBucketResult>",
                ("a/", false) => "<ListBucketResult><IsTruncated>true</IsTruncated><NextContinuationToken>T2</NextContinuationToken><CommonPrefixes><Prefix>a/con/</Prefix></CommonPrefixes><Contents><Key>a/x.PDF</Key><Size>1048576</Size></Contents><Contents><Key>a/ghi_chu.txt</Key><Size>3</Size></Contents></ListBucketResult>",
                ("a/", true) => "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>a/y.pdf</Key><Size>10</Size></Contents></ListBucketResult>",
                _ => "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>",
            };
            (200, x.to_string())
        });
        (MayChuGia::chay(kich_ban), da_goi)
    }

    fn cho(h: &mut HopDuyet, ctx: &egui::Context) {
        let t = std::time::Instant::now();
        loop {
            h.nhan(ctx);
            if h.dang_bucket.is_none() && h.dang_muc.is_none() {
                return;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn mo(h: &mut HopDuyet, ctx: &egui::Context) {
        h.bat_dau(ctx);
        cho(h, ctx);
    }

    #[test]
    fn mo_lan_dau_liet_ke_bucket_chua_chon_thi_chua_cho_chon_thu_muc() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        assert!(matches!(&h.buckets, TrangBucket::Co(ds) if ds == &["kho".to_string(), "luu".to_string()]), "bucket xếp theo tên");
        assert!(h.nguon().is_none());
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        assert_eq!((h.muc.thu_muc.as_slice(), h.muc.pdf.as_slice()), (["a".to_string(), "b".to_string()].as_slice(), [("goc.pdf".to_string(), 2048)].as_slice()));
        let n = h.nguon().unwrap();
        assert_eq!((n.ma_kho.as_str(), n.bucket.as_str(), n.tien_to.as_str(), n.vung.as_str()), ("k1", "kho", "", "us-east-1"));
        assert_eq!(h.nhan_chon(), "Chọn thư mục này (1 PDF)");
        assert_eq!(h.muc.khac, [("ghi chu.docx".to_string(), 512)], "file không phải PDF vẫn hiện, không đếm vào nút chọn");
        assert!(h.tom_tat_muc().starts_with("2 thư mục · 1 PDF · 1 file khác"), "{}", h.tom_tat_muc());
        assert!(h.tom_tat_muc().contains("thư mục con"), "chế độ chọn nhắc bóc tách lấy cả thư mục con");
    }

    #[test]
    fn vao_thu_muc_loc_pdf_phan_trang_va_lui_bang_duong_dan() {
        let (m, da_goi) = may_chu();
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        h.vao(&ctx, "a");
        cho(&mut h, &ctx);
        assert_eq!(h.tien_to, "a/");
        assert_eq!(h.muc.thu_muc, ["con"]);
        assert_eq!(h.muc.pdf, [("x.PDF".to_string(), 1048576)], "PDF nhận cả đuôi viết hoa");
        assert_eq!(h.muc.khac, [("ghi_chu.txt".to_string(), 3)], "TXT là file khác");
        assert_eq!(h.tom_tat_muc().split('.').next().unwrap(), "1+ thư mục · 1+ PDF · 1+ file khác");
        assert_eq!(h.nhan_chon(), "Chọn thư mục này (1+ PDF)", "còn trang kế");
        h.tai_muc(&ctx, h.muc.trang_ke.clone());
        cho(&mut h, &ctx);
        assert_eq!(h.muc.pdf.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["x.PDF", "y.pdf"]);
        assert_eq!(h.muc.thu_muc, ["con"], "trang sau không nhân đôi thư mục");
        assert_eq!(h.nhan_chon(), "Chọn thư mục này (2 PDF)");
        assert_eq!(h.nguon().unwrap().tien_to, "a/");
        h.vao(&ctx, "con");
        cho(&mut h, &ctx);
        assert_eq!(h.tien_to, "a/con/");
        assert!(h.muc.thu_muc.is_empty() && h.muc.pdf.is_empty());
        h.len_den(&ctx, 1);
        cho(&mut h, &ctx);
        assert_eq!(h.tien_to, "a/");
        h.len_den(&ctx, 0);
        cho(&mut h, &ctx);
        assert_eq!((h.tien_to.as_str(), h.muc.thu_muc.len()), ("", 2));
        let g = da_goi.lock().unwrap();
        assert!(g.iter().any(|c| c.contains("delimiter=%2F") && c.contains("prefix=a%2F")), "{g:?}");
        assert!(g.iter().all(|c| !c.contains("SECRET-KHONG-DUOC-LO")));
    }

    #[test]
    fn che_do_xem_khong_cho_chon_nguon_va_tom_tat_khong_nhac_boc_tach() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi_xem(kho(&m.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        assert_eq!(h.che_do, CheDo::Xem);
        assert_eq!(h.tom_tat_muc(), "2 thư mục · 1 PDF · 1 file khác");
    }

    #[test]
    fn thu_muc_con_trong_khong_co_gi_ca() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        h.vao(&ctx, "b");
        cho(&mut h, &ctx);
        assert!(h.muc.da_tai && h.muc.thu_muc.is_empty() && h.muc.pdf.is_empty() && h.muc.khac.is_empty());
        assert_eq!(h.tom_tat_muc().split('.').next().unwrap(), "0 thư mục · 0 PDF · 0 file khác");
    }

    #[test]
    fn mo_lai_vao_dung_thu_muc_dung_lan_truoc() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        let lan_cuoi = ViTriKho { bucket: "kho".into(), tien_to: "/a".into(), vung: String::new() };
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), Some(lan_cuoi)), Some(khoa()));
        mo(&mut h, &ctx);
        assert_eq!((h.bucket.as_str(), h.tien_to.as_str()), ("kho", "a/"));
        assert_eq!(h.muc.thu_muc, ["con"]);
        assert!(h.nguon().is_some());
    }

    #[test]
    fn khong_co_quyen_liet_ke_bucket_thi_hien_o_go_ten_va_duyet_duoc() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        // Kho đã đánh dấu từ lúc đăng nhập: không gọi ListBuckets
        let mut dau = kho(&m.dia_chi(), None);
        dau.khong_liet_ke_bucket = true;
        let mut h = HopDuyet::moi(dau, Some(khoa()));
        mo(&mut h, &ctx);
        assert!(matches!(h.buckets, TrangBucket::GoTay(Some(_))));
        assert_eq!(m.so_yeu_cau(), 0);
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        assert_eq!(h.muc.thu_muc.len(), 2);
        // ListBuckets bị từ chối lúc duyệt
        let tu_choi = MayChuGia::chay(Arc::new(|y: &YeuCau, _| if y.duong_dan == "/" { (403, "<Error><Code>AccessDenied</Code></Error>".into()) } else { (200, "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>".into()) }));
        let mut h = HopDuyet::moi(kho(&tu_choi.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        assert!(matches!(&h.buckets, TrangBucket::GoTay(Some(l)) if l.contains("Gõ tên bucket")));
        h.chon_bucket(&ctx, "kho".into());
        cho(&mut h, &ctx);
        assert!(h.nguon().is_some());
    }

    #[test]
    fn mot_bucket_duy_nhat_thi_vao_luon_va_loi_hien_cho_nguoi_dung() {
        let m = MayChuGia::chay(Arc::new(|y: &YeuCau, _| if y.duong_dan == "/" { (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>chi-mot</Name></Bucket></Buckets></ListAllMyBucketsResult>".into()) } else { (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into()) }));
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), None), Some(khoa()));
        mo(&mut h, &ctx);
        assert_eq!(h.bucket, "chi-mot");
        assert!(h.loi.as_deref().is_some_and(|l| l.contains("Sai khoá") && !l.contains("SECRET-KHONG-DUOC-LO")));
        assert!(h.nguon().is_none(), "liệt kê lỗi thì không cho chọn");
    }

    #[test]
    fn mat_khoa_bao_dang_nhap_lai_va_khong_goi_mang() {
        let (m, _) = may_chu();
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi(kho(&m.dia_chi(), None), None);
        mo(&mut h, &ctx);
        assert!(h.loi.as_deref().is_some_and(|l| l.contains("đăng nhập lại")));
        assert_eq!(m.so_yeu_cau(), 0);
        assert!(h.nguon().is_none());
    }

    /// Máy chủ giả ghi lại yêu cầu; có bucket "kho" với thư mục `a/` (một PDF); PUT / DELETE trả `ghi`.
    fn may_chu_ghi(ghi: u16) -> (MayChuGia, Arc<Mutex<Vec<String>>>) {
        let da_goi = Arc::new(Mutex::new(Vec::new()));
        let g2 = da_goi.clone();
        let kich_ban: KichBan = Arc::new(move |y: &YeuCau, _| {
            g2.lock().unwrap().push(format!("{} {}", y.phuong_thuc, y.duong_dan));
            match y.phuong_thuc.as_str() {
                "GET" if y.duong_dan == "/" => (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into()),
                "GET" if y.truy_van.replace("%2F", "/").contains("prefix=a/") => (200, "<ListBucketResult><IsTruncated>false</IsTruncated><Contents><Key>a/x.pdf</Key><Size>5</Size></Contents></ListBucketResult>".into()),
                "GET" => (200, "<ListBucketResult><IsTruncated>false</IsTruncated><CommonPrefixes><Prefix>a/</Prefix></CommonPrefixes></ListBucketResult>".into()),
                _ if ghi == 200 => (200, String::new()),
                _ => (ghi, "<Error><Code>AccessDenied</Code></Error>".into()),
            }
        });
        (MayChuGia::chay(kich_ban), da_goi)
    }

    fn cho_ket_qua(h: &mut HopDuyet, ctx: &egui::Context) -> Option<NguonKho> {
        let t = std::time::Instant::now();
        loop {
            h.nhan(ctx);
            if let Some(n) = h.da_ghi.take() {
                return Some(n);
            }
            if h.dang_bucket.is_none() && h.dang_muc.is_none() && h.dang_ghi.is_none() && h.tao.as_ref().is_none_or(|t| t.dang.is_none()) {
                return None;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn chon_noi_luu_tao_thu_muc_moi_bang_doi_tuong_danh_dau_roi_vao_thu_muc_do() {
        let (m, da_goi) = may_chu_ghi(200);
        let ctx = egui::Context::default();
        let lan_cuoi = ViTriKho { bucket: "kho".into(), tien_to: "a/".into(), vung: String::new() };
        let mut h = HopDuyet::moi_noi_luu(kho(&m.dia_chi(), None), Some(khoa()), Some(lan_cuoi));
        assert_eq!(h.che_do, CheDo::NoiLuu);
        mo(&mut h, &ctx);
        assert_eq!((h.bucket.as_str(), h.tien_to.as_str()), ("kho", "a/"), "mở lại vào đúng chỗ đã lưu lần trước");
        assert!(h.san_sang());
        // Tên sai: báo lỗi, không gửi gì
        h.tao = Some(TaoThuMuc { ten: "x/y".into(), dang: None });
        h.bat_dau_tao(&ctx);
        assert!(h.loi().is_some_and(|l| l.contains("một cấp")) && h.tao.as_ref().is_some_and(|t| t.dang.is_none()));
        assert!(!da_goi.lock().unwrap().iter().any(|c| c.starts_with("PUT")));
        // Tên đúng: tạo đối tượng đánh dấu `a/HS 01/` rồi vào thư mục đó
        h.tao = Some(TaoThuMuc { ten: "  HS 01 ".into(), dang: None });
        h.bat_dau_tao(&ctx);
        assert!(h.tao.as_ref().is_some_and(|t| t.dang.is_some()));
        assert!(!h.san_sang(), "đang tạo thì chưa cho xác nhận");
        cho_ket_qua(&mut h, &ctx);
        cho(&mut h, &ctx);
        assert_eq!(h.tien_to, "a/HS 01/");
        assert!(h.tao.is_none() && h.loi().is_none());
        let g = da_goi.lock().unwrap();
        assert!(g.iter().any(|c| c == "PUT /kho/a/HS%2001/" || c == "PUT /kho/a/HS 01/"), "{g:?}");
    }

    #[test]
    fn chon_noi_luu_ghi_thu_duoc_moi_nhan_va_xoa_doi_tuong_thu() {
        let (m, da_goi) = may_chu_ghi(200);
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi_noi_luu(kho(&m.dia_chi(), None), Some(khoa()), None);
        mo(&mut h, &ctx);
        assert_eq!(h.bucket, "kho", "một bucket duy nhất thì vào luôn");
        h.vao(&ctx, "a");
        cho(&mut h, &ctx);
        h.bat_dau_kiem_ghi(&ctx);
        assert!(!h.san_sang(), "đang ghi thử");
        let n = cho_ket_qua(&mut h, &ctx).expect("ghi thử được thì nhận");
        assert_eq!((n.ma_kho.as_str(), n.bucket.as_str(), n.tien_to.as_str(), n.vung.as_str()), ("k1", "kho", "a/", "us-east-1"));
        let g = da_goi.lock().unwrap();
        assert!(g.iter().any(|c| c == "PUT /kho/a/.sohoa-sm-kiem-tra-ghi") && g.iter().any(|c| c == "DELETE /kho/a/.sohoa-sm-kiem-tra-ghi"), "{g:?}");
    }

    #[test]
    fn chon_noi_luu_khong_co_quyen_ghi_thi_bao_loi_ro_va_khong_nhan() {
        let (m, _) = may_chu_ghi(403);
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi_noi_luu(kho(&m.dia_chi(), None), Some(khoa()), None);
        mo(&mut h, &ctx);
        h.bat_dau_kiem_ghi(&ctx);
        assert!(cho_ket_qua(&mut h, &ctx).is_none(), "403 thì không nhận");
        let loi = h.loi().unwrap().to_string();
        assert!(loi.contains("Không ghi được vào s3://kho") && loi.contains("không có quyền") && !loi.contains("SECRET-KHONG-DUOC-LO"), "{loi}");
        assert!(h.san_sang(), "vẫn ở hộp để chọn thư mục khác");
        assert!(h.nguon().is_some());
    }

    #[test]
    fn chon_noi_luu_khong_co_quyen_liet_ke_bucket_thi_go_ten_bucket() {
        let (m, _) = may_chu_ghi(200);
        let ctx = egui::Context::default();
        let mut dau = kho(&m.dia_chi(), None);
        dau.khong_liet_ke_bucket = true;
        let mut h = HopDuyet::moi_noi_luu(dau, Some(khoa()), None);
        mo(&mut h, &ctx);
        assert!(matches!(h.buckets, TrangBucket::GoTay(Some(_))));
        assert!(h.nguon().is_none(), "chưa gõ bucket thì chưa cho lưu");
        h.chon_bucket(&ctx, " kho ".into());
        cho(&mut h, &ctx);
        assert_eq!(h.nguon().unwrap().bucket, "kho");
    }

    #[test]
    fn che_do_noi_luu_tom_tat_khong_nhac_boc_tach() {
        let (m, _) = may_chu_ghi(200);
        let ctx = egui::Context::default();
        let mut h = HopDuyet::moi_noi_luu(kho(&m.dia_chi(), None), Some(khoa()), None);
        mo(&mut h, &ctx);
        assert!(!h.tom_tat_muc().contains("Bóc tách"));
    }

    #[test]
    fn dung_luong_de_doc() {
        assert_eq!(dung_luong(10), "10 B");
        assert_eq!(dung_luong(2048), "2 KB");
        assert_eq!(dung_luong(1_572_864), "1,5 MB");
    }
}
