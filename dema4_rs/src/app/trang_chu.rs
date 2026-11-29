//! Trang chủ (màn mở mặc định): dải đầu nền xanh nhạt có lưới chấm (logo Sao Mai động bên trái, tên bộ công cụ, lời mời
//! chọn chức năng) cố định; phần dưới cuộn dọc: dòng "Chức năng" + nút bút chì (sắp xếp), lưới 10 ô (icon màu nhấn + tên + tóm
//! tắt; chức năng đang phát triển nền xám, nhãn vàng trên mép ô), khối "Làm tiếp gần đây" (≤ 5 dòng) hoặc — khi chưa có
//! lịch sử — lưới 6 thông tin ngắn. Thanh đáy: website · email | tên PC · MAC · IP · phiên bản.
//!
//! Chế độ sắp xếp: kéo chuột hoặc chọn ô rồi ← →; thứ tự tạm chỉ gửi ra ngoài (để ghi cấu hình) khi thả chuột, nhấn phím,
//! bấm Mặc định hoặc Xong — không ghi mỗi khung hình lúc đang kéo.

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{self, MauNhan, CHU, CHU_PHU, DO, MD_CHU, MD_CHU_PHU, MD_VIEN, MD_VIEN_NHAT, MD_XANH, MD_NEN_RE, NEN, VIEN_NHAT, XANH_COBALT, XANH_LA};
use crate::giao_dien::gan_day::{self, MucGanDay};
use crate::giao_dien::icon_svg;

/// Chức năng người dùng bấm trên Trang chủ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChonChucNang {
    Dem,
    Tach,
    MucLuc,
    BocTach,
    ChuanTen,
    Ky,
    Aip,
    XoaGhim,
}

/// Việc người dùng bấm trên Trang chủ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChonTrangChu {
    ChucNang(ChonChucNang),
    /// Bấm dòng "Làm tiếp gần đây" thứ i.
    GanDay(usize),
    /// ✕ của dòng thứ i.
    XoaGanDay(usize),
    XoaHet,
    /// "Chọn lại…" của dòng có thư mục / file không còn.
    ChonLai(usize),
    /// Thứ tự ô mới (khoá ô, đã chuẩn hoá: rỗng = thứ tự gốc) để ghi vào cấu hình.
    DoiThuTu(Vec<String>),
}

const TIEU_DE: &str = "Bộ công cụ SaoMai-SoHoa hỗ trợ nghiệp vụ số hóa";
const LOI_MOI: &str = "Chọn chức năng để bắt đầu";
/// Cao dải đầu: logo 82 + đệm 2 × 23.
const CAO_DAU: f32 = 128.0;
const CAO_DAY: f32 = 30.0;
/// Bề rộng khối nội dung (dải đầu, lưới ô, Làm tiếp gần đây), căn giữa.
const RONG_KHOI: f32 = 1100.0;
const RONG_LOGO: f32 = 100.0;
const KHE_NGANG: f32 = 12.0;
const KHE_DOC: f32 = 22.0;
const CAO_O: f32 = 96.0;
/// Ô hẹp hơn mức này thì bớt cột.
const RONG_O_MIN: f32 = 170.0;
const CAO_TIEU_DE_LUOI: f32 = 30.0;
const CAO_DONG: f32 = 42.0;
const MAU_NET: Color32 = Color32::from_rgb(0x3C, 0x48, 0x58);
const CAM: Color32 = Color32::from_rgb(0xD9, 0x82, 0x2B);
const NEN_DAI: Color32 = Color32::from_rgb(0xEE, 0xF4, 0xFF);
const CHAM_DAI: Color32 = Color32::from_rgb(0xC7, 0xD7, 0xF5);
const VIEN_DAI: Color32 = Color32::from_rgb(0xDC, 0xE5, 0xF5);
const CHU_DAI: Color32 = Color32::from_rgb(0x1E, 0x3A, 0x8A);
const CHU_TIEU_DE_LUOI: Color32 = Color32::from_rgb(0x37, 0x41, 0x51);
const XAM_NET: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA6);
const VIEN_SUA: Color32 = Color32::from_rgb(0xB6, 0xBC, 0xC4);
const VIEN_CHO_TRONG: Color32 = Color32::from_rgb(0x7E, 0xA2, 0xD8);

struct O {
    /// Khoá lưu trong cấu hình (`tc_thu_tu`).
    khoa: &'static str,
    /// `None` = chức năng đang phát triển chưa có màn (bấm không mở).
    cn: Option<ChonChucNang>,
    icon: &'static str,
    mau: MauNhan,
    ten: &'static str,
    tom: &'static str,
    dang_phat_trien: bool,
}

const CAC_O: [O; 10] = [
    O { khoa: "dem", cn: Some(ChonChucNang::Dem), icon: "dem", mau: chu_de::NHAN_DEM, ten: "Đếm trang A4", tom: "Đếm trang PDF, quy khổ giấy ra trang A4", dang_phat_trien: false },
    O { khoa: "tach", cn: Some(ChonChucNang::Tach), icon: "keo", mau: chu_de::NHAN_TACH, ten: "Tách văn bản", tom: "Tách hồ sơ thành văn bản theo tờ index", dang_phat_trien: false },
    O { khoa: "muc_luc", cn: Some(ChonChucNang::MucLuc), icon: "muc_luc", mau: chu_de::NHAN_MUC_LUC, ten: "Sinh mục lục", tom: "Mục lục DOCX từ file biên mục Excel", dang_phat_trien: false },
    O { khoa: "boc_tach", cn: Some(ChonChucNang::BocTach), icon: "boc", mau: chu_de::NHAN_BOC_TACH, ten: "Bóc tách dữ liệu", tom: "AI đọc số ký hiệu, ngày, trích yếu…", dang_phat_trien: false },
    O { khoa: "xoa_ghim", cn: Some(ChonChucNang::XoaGhim), icon: "tab_xoa", mau: chu_de::NHAN_XOA_GHIM, ten: "Xóa ghim", tom: "Xoá vết ghim, Crop, xoay, bỏ trang trắng", dang_phat_trien: false },
    O { khoa: "doi_ten", cn: Some(ChonChucNang::ChuanTen), icon: "ten", mau: chu_de::NHAN_DANG_PHAT_TRIEN, ten: "Đổi tên (Bàn giao)", tom: "Đổi tên file, thư mục theo quy tắc bàn giao", dang_phat_trien: true },
    O { khoa: "ky_so", cn: Some(ChonChucNang::Ky), icon: "ky", mau: chu_de::NHAN_DANG_PHAT_TRIEN, ten: "Ký số", tom: "Ký số văn bản PDF bằng chứng thư đơn vị", dang_phat_trien: true },
    O { khoa: "aip", cn: Some(ChonChucNang::Aip), icon: "goi", mau: chu_de::NHAN_DANG_PHAT_TRIEN, ten: "Đóng gói AIP", tom: "Gói hồ sơ nộp lưu, kèm mã toàn vẹn", dang_phat_trien: true },
    O { khoa: "scan_canon", cn: None, icon: "quet", mau: chu_de::NHAN_DANG_PHAT_TRIEN, ten: "Scan Canon", tom: "Quét tài liệu từ máy scan Canon ra PDF", dang_phat_trien: true },
    O { khoa: "nhaplieu", cn: None, icon: "web", mau: chu_de::NHAN_DANG_PHAT_TRIEN, ten: "Nhaplieu.com", tom: "Kết nối nền tảng nhập liệu Nhaplieu.com", dang_phat_trien: true },
];

/// Thứ tự ô (chỉ số trong `CAC_O`) từ khoá đã lưu: khoá lạ / trùng bỏ, khoá thiếu thêm cuối theo thứ tự gốc.
pub(crate) fn chuan_thu_tu(luu: &[String]) -> Vec<usize> {
    let mut kq: Vec<usize> = Vec::with_capacity(CAC_O.len());
    for k in luu {
        if let Some(i) = CAC_O.iter().position(|o| o.khoa == k) {
            if !kq.contains(&i) {
                kq.push(i);
            }
        }
    }
    let thieu: Vec<usize> = (0..CAC_O.len()).filter(|i| !kq.contains(i)).collect();
    kq.extend(thieu);
    kq
}

/// Khoá để ghi cấu hình; rỗng khi đúng thứ tự gốc (không ghi khoá).
pub(crate) fn luu_thu_tu(thu_tu: &[usize]) -> Vec<String> {
    if thu_tu.iter().copied().eq(0..CAC_O.len()) {
        return Vec::new();
    }
    thu_tu.iter().map(|&i| CAC_O[i].khoa.to_string()).collect()
}

/// Các chức năng có màn, theo thứ tự ô đã lưu: (tên, chức năng) cho menu Chức năng.
pub(crate) fn ds_menu(luu: &[String]) -> Vec<(&'static str, ChonChucNang)> {
    chuan_thu_tu(luu).into_iter().filter_map(|i| CAC_O[i].cn.map(|cn| (CAC_O[i].ten, cn))).collect()
}

/// Đổi chỗ ô ở vị trí `vt` với ô kề (`-1` trái, `1` phải); ở biên thì không đổi. Trả vị trí mới.
fn doi_cho_ke(thu_tu: &mut [usize], vt: usize, huong: i32) -> Option<usize> {
    let den = vt.checked_add_signed(huong as isize).filter(|&d| d < thu_tu.len())?;
    thu_tu.swap(vt, den);
    Some(den)
}

/// Dời ô ở vị trí `tu` tới vị trí `den`, các ô giữa dịch một nấc (kéo thả).
fn di_chuyen(thu_tu: &mut Vec<usize>, tu: usize, den: usize) {
    if tu < thu_tu.len() && den < thu_tu.len() {
        let o = thu_tu.remove(tu);
        thu_tu.insert(den, o);
    }
}

/// Vị trí (chỉ số khe) có tâm gần con trỏ nhất.
fn o_tha(khe: &[Rect], con_tro: egui::Pos2) -> usize {
    khe.iter().enumerate().min_by(|a, b| a.1.center().distance_sq(con_tro).total_cmp(&b.1.center().distance_sq(con_tro))).map_or(0, |(i, _)| i)
}

/// 5 cột khi đủ chỗ, bớt dần tới 2 khi ô hẹp hơn `RONG_O_MIN`.
fn so_cot(rong: f32) -> usize {
    (2..=5).rev().find(|&n| (rong - (n - 1) as f32 * KHE_NGANG) / n as f32 >= RONG_O_MIN).unwrap_or(2)
}

/// Khe của `n` ô theo lưới `cot` cột, ô chia đều bề rộng `rong`, từ góc trên trái (`x0`, `y0`).
fn vi_tri_o(x0: f32, y0: f32, rong: f32, cot: usize, n: usize) -> Vec<Rect> {
    let rong_o = (rong - (cot - 1) as f32 * KHE_NGANG) / cot as f32;
    (0..n).map(|i| Rect::from_min_size(egui::pos2(x0 + (i % cot) as f32 * (rong_o + KHE_NGANG), y0 + (i / cot) as f32 * (CAO_O + KHE_DOC)), egui::vec2(rong_o, CAO_O))).collect()
}

/// Ô đang kéo chuột: theo khoá (không theo chỉ số, vì chỉ số đổi theo lúc kéo).
struct KeoO {
    khoa: &'static str,
    /// Thứ tự trước lúc kéo — Esc trả về.
    truoc: Vec<usize>,
    /// Con trỏ cách góc trên trái ô bao nhiêu lúc bắt đầu kéo (để bóng đi theo con trỏ đúng chỗ cầm).
    lech: egui::Vec2,
}

/// Thông tin máy cho thanh đáy — đọc 1 lần khi dựng Trang chủ (IP nội bộ: hỏi hệ điều hành, không gửi gói tin).
pub struct TrangChu {
    ip: String,
    /// `Some` = đang ở chế độ sắp xếp; chứa thứ tự tạm (chỉ số trong `CAC_O`).
    thu_tu_tam: Option<Vec<usize>>,
    keo: Option<KeoO>,
}

impl Default for TrangChu {
    fn default() -> Self {
        TrangChu { ip: crate::chung::telegram::ip_noi_bo(), thu_tu_tam: None, keo: None }
    }
}

fn font(co: f32, dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(co, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

/// Việc người dùng bấm ở dòng tiêu đề lưới.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViecTieuDe {
    Khong,
    VaoSua,
    MacDinh,
    Xong,
}

/// Trạng thái vẽ một ô.
#[derive(Clone, Copy, Default)]
struct TrangThaiO {
    re: bool,
    focus: bool,
    sua: bool,
    /// Chỗ trống của ô đang kéo (nội dung ẩn).
    cho_trong: bool,
    /// Bóng đi theo con trỏ.
    bong: bool,
}

impl TrangChu {
    /// IP cố định cho test / ảnh chụp tài liệu (không lộ IP máy chạy test).
    #[cfg(test)]
    pub fn thu(ip: &str) -> Self {
        TrangChu { ip: ip.into(), thu_tu_tam: None, keo: None }
    }

    /// Rời Trang chủ: tắt chế độ sắp xếp, bỏ lần kéo dở.
    pub fn thoat_sua(&mut self) {
        self.thu_tu_tam = None;
        self.keo = None;
    }

    /// Vẽ Trang chủ vào `ui` (đã có thanh menu phía trên); `gan` = lịch sử gần đây, `mat[i]` = đường dẫn dòng i không còn,
    /// `thu_tu` = thứ tự ô đã lưu trong cấu hình.
    pub fn ve(&mut self, ui: &mut egui::Ui, license: &crate::chung::license::KiemTra, gan: &[MucGanDay], mat: &[bool], thu_tu: &[String]) -> Option<ChonTrangChu> {
        // CHỖ GẮN THANH ĐÁY CHUNG: đây là nơi duy nhất Trang chủ vẽ thanh đáy (`self.thanh_day`); thay lời gọi này bằng
        // thanh đáy dùng chung của màn đầu.
        egui::Panel::bottom("tc_day").exact_size(CAO_DAY).frame(egui::Frame::new().fill(NEN)).show(ui, |ui| self.thanh_day(ui, license));
        egui::Panel::top("tc_dai").exact_size(CAO_DAU).frame(egui::Frame::new()).show(ui, |ui| dai_dau(ui, ui.max_rect()));
        let mut chon = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| chon = self.noi_dung(ui, license, gan, mat, thu_tu));
        });
        chon
    }

    /// Phần cuộn: dòng tiêu đề lưới, lưới ô, Làm tiếp gần đây.
    fn noi_dung(&mut self, ui: &mut egui::Ui, license: &crate::chung::license::KiemTra, gan: &[MucGanDay], mat: &[bool], thu_tu: &[String]) -> Option<ChonTrangChu> {
        let ctx = ui.ctx().clone();
        let chuan = chuan_thu_tu(thu_tu);
        let vung = ui.max_rect();
        let rong = RONG_KHOI.min(vung.width() - 40.0).max(240.0);
        let x0 = vung.center().x - rong / 2.0;
        let top = ui.cursor().min.y;
        let mut y = top + 18.0;
        let mut chon = None;

        // Esc: đang kéo → huỷ lần kéo, ở lại chế độ sửa; không thì thoát chế độ sửa
        let esc = self.thu_tu_tam.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(&ctx);
        if esc {
            if let Some(k) = self.keo.take() {
                self.thu_tu_tam = Some(k.truoc);
                ctx.stop_dragging();
            } else {
                chon = self.thoat_sua_gui(&chuan);
            }
        }

        match self.dong_tieu_de(ui, x0, y, rong) {
            ViecTieuDe::VaoSua => self.thu_tu_tam = Some(chuan.clone()),
            ViecTieuDe::MacDinh => {
                self.thu_tu_tam = Some((0..CAC_O.len()).collect());
                self.keo = None;
                chon = Some(ChonTrangChu::DoiThuTu(Vec::new()));
            }
            ViecTieuDe::Xong => chon = self.thoat_sua_gui(&chuan),
            ViecTieuDe::Khong => {}
        }
        y += CAO_TIEU_DE_LUOI + 10.0;

        // Lưới ô
        let sua = self.thu_tu_tam.is_some();
        let mut thu_tu_ve = self.thu_tu_tam.clone().unwrap_or_else(|| chuan.clone());
        let cot = so_cot(rong);
        let khe = vi_tri_o(x0, y, rong, cot, CAC_O.len());
        let mut tra_loi: Vec<(usize, usize, egui::Response)> = Vec::new();
        for (vt, &oi) in thu_tu_ve.iter().enumerate() {
            let o = &CAC_O[oi];
            let r = khe[vt];
            let id = ui.scope_id().with(("tc_o", o.khoa));
            let sense = if sua {
                Sense::click_and_drag()
            } else if o.cn.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let ph = ui.interact(r, id, sense);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, o.ten));
            if sua {
                // Mũi tên ← → là lệnh đổi chỗ của ô, không để egui dời focus sang ô bên cạnh
                ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            }
            let tt = TrangThaiO { re: ph.hovered(), focus: ph.has_focus(), sua, cho_trong: self.keo.as_ref().is_some_and(|k| k.khoa == o.khoa), bong: false };
            ve_o(ui, r, o, tt);
            if sua {
                if ph.hovered() {
                    ctx.set_cursor_icon(if ph.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                }
            } else if let Some(cn) = o.cn {
                if ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chon = Some(ChonTrangChu::ChucNang(cn));
                }
            } else {
                ph.clone().on_hover_text(format!("{} đang phát triển", o.ten));
            }
            tra_loi.push((vt, oi, ph));
        }
        if sua {
            if let Some(c) = self.sua_o(ui, &khe, &mut thu_tu_ve, &tra_loi) {
                chon = Some(c);
            }
            if self.thu_tu_tam.is_some() {
                self.thu_tu_tam = Some(thu_tu_ve);
            }
            self.ve_bong(&ctx, ui.scope_id().with("tc_bong"), khe.first().map_or(egui::Vec2::ZERO, |r| r.size()));
        }

        let so_hang = CAC_O.len().div_ceil(cot);
        let day_luoi = y + so_hang as f32 * CAO_O + (so_hang - 1) as f32 * KHE_DOC;
        let day = if gan.is_empty() {
            luoi_thong_tin(ui, x0, rong, day_luoi + 30.0, license);
            day_luoi + 30.0 + 120.0
        } else {
            let (c, day) = khoi_gan_day(ui, x0, rong, day_luoi + 30.0, gan, mat);
            if c.is_some() {
                chon = c;
            }
            day
        };
        ui.allocate_space(egui::vec2(vung.width(), day + 24.0 - top));
        chon
    }

    /// Thoát chế độ sửa; còn thứ tự chưa gửi thì trả để gửi.
    fn thoat_sua_gui(&mut self, chuan: &[usize]) -> Option<ChonTrangChu> {
        let tam = self.thu_tu_tam.take();
        self.keo = None;
        tam.filter(|t| luu_thu_tu(t) != luu_thu_tu(chuan)).map(|t| ChonTrangChu::DoiThuTu(luu_thu_tu(&t)))
    }

    /// Kéo chuột, phím ← → trên các ô ở chế độ sửa. Thay đổi `thu_tu`; trả việc cần gửi ra ngoài (ghi cấu hình).
    fn sua_o(&mut self, ui: &egui::Ui, khe: &[Rect], thu_tu: &mut Vec<usize>, tra_loi: &[(usize, usize, egui::Response)]) -> Option<ChonTrangChu> {
        let ctx = ui.ctx();
        let mut chon = None;
        for (vt, oi, ph) in tra_loi {
            if ph.drag_started() {
                let lech = ph.interact_pointer_pos().map_or(egui::Vec2::ZERO, |p| p - khe[*vt].min);
                self.keo = Some(KeoO { khoa: CAC_O[*oi].khoa, truoc: thu_tu.clone(), lech });
            }
        }
        if let Some(khoa) = self.keo.as_ref().map(|k| k.khoa) {
            for (_, oi, ph) in tra_loi.iter().filter(|(_, oi, _)| CAC_O[*oi].khoa == khoa) {
                if ph.dragged() {
                    if let (Some(p), Some(tu)) = (ctx.pointer_interact_pos(), thu_tu.iter().position(|x| x == oi)) {
                        let den = o_tha(khe, p);
                        if den != tu {
                            di_chuyen(thu_tu, tu, den);
                        }
                    }
                }
                if ph.drag_stopped() {
                    self.keo = None;
                    chon = Some(ChonTrangChu::DoiThuTu(luu_thu_tu(thu_tu)));
                }
            }
        } else if let Some((vt, _, _)) = tra_loi.iter().find(|(_, _, ph)| ph.has_focus()) {
            // Phím mũi tên: đổi chỗ với ô kề, mỗi lần nhấn gửi một lần
            for (phim, huong) in [(egui::Key::ArrowLeft, -1), (egui::Key::ArrowRight, 1)] {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, phim)) && doi_cho_ke(thu_tu, *vt, huong).is_some() {
                    chon = Some(ChonTrangChu::DoiThuTu(luu_thu_tu(thu_tu)));
                    break;
                }
            }
        }
        chon
    }

    /// Bóng của ô đang kéo, đi theo con trỏ (lớp nổi).
    fn ve_bong(&self, ctx: &egui::Context, id: egui::Id, kich: egui::Vec2) {
        let (Some(k), Some(p)) = (&self.keo, ctx.pointer_interact_pos()) else { return };
        let Some(o) = CAC_O.iter().find(|o| o.khoa == k.khoa) else { return };
        egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(p - k.lech).interactable(false).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(kich, Sense::hover());
            ui.painter().add(egui::Shadow { offset: [0, 8], blur: 20, spread: 0, color: Color32::from_rgba_unmultiplied(16, 24, 40, 46) }.as_shape(r, 8.0));
            ve_o(ui, r, o, TrangThaiO { sua: true, bong: true, ..Default::default() });
        });
    }

    /// Dòng "Chức năng" + bút chì; ở chế độ sửa: hướng dẫn + [Mặc định] [Xong].
    fn dong_tieu_de(&self, ui: &mut egui::Ui, x0: f32, y: f32, rong: f32) -> ViecTieuDe {
        let p = ui.painter().clone();
        let giua = y + CAO_TIEU_DE_LUOI / 2.0;
        let phai = x0 + rong;
        let mut viec = ViecTieuDe::Khong;
        if self.thu_tu_tam.is_none() {
            let g = p.layout_no_wrap("Chức năng".into(), font(13.0, true), CHU_TIEU_DE_LUOI);
            p.galley(egui::pos2(x0, giua - g.size().y / 2.0), g, CHU_TIEU_DE_LUOI);
            let r = Rect::from_center_size(egui::pos2(phai - 14.0, giua), egui::vec2(28.0, 28.0));
            let ph = ui.interact(r, ui.scope_id().with("tc_but_chi"), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Sắp xếp chức năng"));
            if ph.hovered() || ph.has_focus() {
                p.rect(r, 4.0, Color32::from_rgb(0xEE, 0xF0, 0xF3), Stroke::new(1.0, MD_VIEN), StrokeKind::Inside);
            }
            icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), "ten", Some(Color32::from_rgb(0x4B, 0x55, 0x63)), 1.5);
            if ph.on_hover_text("Sắp xếp chức năng").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                viec = ViecTieuDe::VaoSua;
            }
        } else {
            let a = p.layout_no_wrap("Kéo thả để sắp xếp".into(), font(13.0, true), CHU_TIEU_DE_LUOI);
            let b = p.layout_no_wrap("hoặc chọn một ô rồi dùng ← → · Esc để thoát".into(), font(12.0, false), MD_CHU_PHU);
            let wa = a.size().x;
            p.galley(egui::pos2(x0, giua - a.size().y / 2.0), a, CHU_TIEU_DE_LUOI);
            p.galley(egui::pos2(x0 + wa + 10.0, giua - b.size().y / 2.0), b, MD_CHU_PHU);
            let xong = Rect::from_center_size(egui::pos2(phai - 28.0, giua), egui::vec2(56.0, 26.0));
            let md = Rect::from_center_size(egui::pos2(xong.left() - 8.0 - 40.0, giua), egui::vec2(80.0, 26.0));
            if ui.put(md, egui::Button::new(egui::RichText::new("Mặc định").font(font(12.5, false)).color(MD_CHU)).fill(Color32::WHITE).stroke(Stroke::new(1.0, MD_VIEN))).clicked() {
                viec = ViecTieuDe::MacDinh;
            }
            if ui.put(xong, egui::Button::new(egui::RichText::new("Xong").font(font(12.5, true)).color(Color32::WHITE)).fill(MD_XANH).stroke(Stroke::NONE)).clicked() {
                viec = ViecTieuDe::Xong;
            }
        }
        viec
    }

    fn thanh_day(&self, ui: &mut egui::Ui, license: &crate::chung::license::KiemTra) {
        let r = ui.max_rect();
        ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, VIEN_NHAT));
        let f = font(12.0, false);
        // Các mục ngăn bằng vạch dọc mảnh: trái = liên hệ (bấm mở web / thư), phải = thông tin máy
        let ve_cum = |ui: &egui::Ui, muc: &[(&str, String, Option<String>)], tu_phai: bool| {
            let p = ui.painter();
            let mut gal: Vec<_> = muc.iter().map(|(nhan, gt, _)| (p.layout_no_wrap(format!("{nhan} "), f.clone(), CHU_PHU), p.layout_no_wrap(gt.clone(), f.clone(), CHU))).collect();
            let rong: Vec<f32> = gal.iter().map(|(a, b)| a.size().x + b.size().x).collect();
            let tong = rong.iter().sum::<f32>() + 25.0 * (muc.len() as f32 - 1.0);
            let mut x = if tu_phai { r.right() - 28.0 - tong } else { r.left() + 28.0 };
            for (i, ((a, b), w)) in gal.drain(..).zip(&rong).enumerate() {
                if i > 0 {
                    p.vline(x + 12.0, egui::Rangef::new(r.center().y - 6.0, r.center().y + 6.0), Stroke::new(1.0, Color32::from_gray(0xD5)));
                    x += 25.0;
                }
                let y = r.center().y - a.size().y / 2.0;
                let wa = a.size().x;
                let o_gt = Rect::from_min_size(egui::pos2(x + wa, y), b.size());
                p.galley(egui::pos2(x, y), a, CHU_PHU);
                p.galley(o_gt.min, b, CHU);
                if let Some(url) = &muc[i].2 {
                    let ph = ui.interact(o_gt, ui.scope_id().with(("tc_lk", i)), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &muc[i].1));
                    if ph.hovered() {
                        p.hline(o_gt.x_range(), o_gt.bottom() - 1.0, Stroke::new(1.0, XANH_COBALT));
                    }
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                x += w;
            }
        };
        let web = crate::giao_dien::logo_sao_mai::WEBSITE;
        let email = crate::giao_dien::hop_license::EMAIL;
        ve_cum(ui, &[("Website:", web.trim_start_matches("https://").into(), Some(web.into())), ("Email:", email.into(), Some(format!("mailto:{email}")))], false);
        ve_cum(
            ui,
            &[("Tên PC:", license.ten_pc().into(), None), ("MAC:", license.mac().to_lowercase(), None), ("IP:", self.ip.clone(), None), ("Phiên bản:", crate::app::tro_giup::PHIEN_BAN.into(), None)],
            true,
        );
    }
}

/// Dải đầu: nền xanh rất nhạt + lưới chấm mờ, viền dưới; khối 1100 px căn giữa: logo Sao Mai động bên trái, cạnh đó tên bộ
/// công cụ và lời mời chọn chức năng.
fn dai_dau(ui: &egui::Ui, r: Rect) {
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, NEN_DAI);
    let mut y = r.top();
    while y < r.bottom() {
        let mut x = r.left();
        while x < r.right() {
            p.circle_filled(egui::pos2(x, y), 0.7, CHAM_DAI);
            x += 14.0;
        }
        y += 14.0;
    }
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_DAI));
    let rong = RONG_KHOI.min(r.width() - 40.0);
    let x0 = r.center().x - rong / 2.0;
    let kich = crate::giao_dien::logo_sao_mai::kich(RONG_LOGO);
    let o_logo = Rect::from_center_size(egui::pos2(x0 + kich.x / 2.0, r.center().y), kich);
    crate::giao_dien::logo_sao_mai::ve(&p, o_logo);
    let ph = ui.interact(o_logo, ui.scope_id().with("tc_logo"), Sense::click()).on_hover_text("saomaiso.com");
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::giao_dien::logo_sao_mai::WEBSITE));
    }
    let ten = p.layout_no_wrap(TIEU_DE.into(), font(22.0, true), CHU_DAI);
    let moi = p.layout_no_wrap(LOI_MOI.into(), font(13.0, false), Color32::from_rgb(0x5B, 0x62, 0x6B));
    let x_chu = o_logo.right() + 22.0;
    let y_chu = r.center().y - (ten.size().y + 4.0 + moi.size().y) / 2.0;
    let o_ten = Rect::from_min_size(egui::pos2(x_chu, y_chu), ten.size());
    let o_moi = Rect::from_min_size(egui::pos2(x_chu, y_chu + ten.size().y + 4.0), moi.size());
    ui.interact(o_ten, ui.scope_id().with("tc_ten"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, TIEU_DE));
    ui.interact(o_moi, ui.scope_id().with("tc_moi"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, LOI_MOI));
    p.galley(o_ten.min, ten, CHU_DAI);
    p.galley(o_moi.min, moi, Color32::from_rgb(0x5B, 0x62, 0x6B));
}

/// 1 ô chức năng: viền bo 8, ô icon 40 (nền / viền màu nhấn, nét bản đậm) bên trái, tên + tóm tắt bên phải. Rê chuột (ô dùng
/// được) → viền xanh + bóng nhẹ. Đang phát triển: nền xám, nhãn vàng trên mép ô. Chế độ sửa: viền đứt + tay nắm 6 chấm.
fn ve_o(ui: &egui::Ui, r: Rect, o: &O, tt: TrangThaiO) {
    let p = ui.painter();
    if tt.cho_trong {
        p.rect_filled(r, 8.0, Color32::from_rgb(0xF3, 0xF6, 0xFB));
        dung_net_dut(p, r, Stroke::new(1.5, VIEN_CHO_TRONG));
        return;
    }
    let re_xanh = tt.re && !tt.sua && !o.dang_phat_trien;
    if re_xanh {
        p.rect_filled(r.translate(egui::vec2(0.0, 2.0)).expand(1.0), 9.0, Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 26));
    }
    let nen = if o.dang_phat_trien { Color32::from_rgb(0xFB, 0xFB, 0xFC) } else { Color32::WHITE };
    let vien = if re_xanh { MD_XANH } else { MD_VIEN_NHAT };
    if tt.sua {
        p.rect_filled(r, 8.0, nen);
        dung_net_dut(p, r, Stroke::new(1.0, if tt.bong { VIEN_CHO_TRONG } else if tt.re { MD_CHU_PHU } else { VIEN_SUA }));
        // Tay nắm 6 chấm ở mép trái
        for (dx, dy) in [(0.0, -5.0), (0.0, 0.0), (0.0, 5.0), (4.0, -5.0), (4.0, 0.0), (4.0, 5.0)] {
            p.circle_filled(egui::pos2(r.left() + 6.0 + dx, r.center().y + dy), 1.1, XAM_NET);
        }
    } else {
        p.rect(r, 8.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    }
    if tt.focus {
        p.rect_stroke(r.expand(2.0), 9.0, Stroke::new(2.0, MD_XANH), StrokeKind::Outside);
    }
    let o_icon = Rect::from_min_size(r.min + egui::vec2(14.0, 14.0), egui::vec2(40.0, 40.0));
    let (nen_i, vien_i, net_i) = if o.dang_phat_trien { (Color32::from_rgb(0xF3, 0xF4, 0xF6), Color32::from_rgb(0xE5, 0xE7, 0xEA), XAM_NET) } else { (o.mau.nen_16(), o.mau.vien_28(), o.mau.dam) };
    p.rect(o_icon, 8.0, nen_i, Stroke::new(1.0, vien_i), StrokeKind::Inside);
    icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), egui::vec2(22.0, 22.0)), o.icon, Some(net_i), 1.3);
    let x = o_icon.right() + 12.0;
    let rong_chu = (r.right() - 14.0 - x).max(20.0);
    let mau_ten = if o.dang_phat_trien { MD_CHU_PHU } else { MD_CHU };
    let ten = cat(p, o.ten, font(13.5, true), mau_ten, rong_chu, false);
    let cao_ten = ten.size().y;
    p.galley(egui::pos2(x, r.top() + 14.0 + 1.0), ten, mau_ten);
    let mut job = egui::text::LayoutJob::single_section(o.tom.into(), egui::TextFormat { font_id: font(11.5, false), color: MD_CHU_PHU, line_height: Some(16.7), ..Default::default() });
    job.wrap.max_width = rong_chu;
    job.wrap.max_rows = 3;
    let tom = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(egui::pos2(x, r.top() + 14.0 + 1.0 + cao_ten + 3.0), tom, MD_CHU_PHU);
    if o.dang_phat_trien {
        let g = p.layout_no_wrap("Đang phát triển".into(), font(9.5, true), Color32::from_rgb(0x92, 0x40, 0x0E));
        let n = Rect::from_min_size(egui::pos2(r.right() - 8.0 - g.size().x - 12.0, r.top() - 8.0), egui::vec2(g.size().x + 12.0, 16.0));
        p.rect(n, 8.0, Color32::from_rgb(0xFE, 0xF3, 0xC7), Stroke::new(1.0, Color32::from_rgb(0xF5, 0xD7, 0x7E)), StrokeKind::Inside);
        p.galley(n.center() - g.size() / 2.0, g, Color32::from_rgb(0x92, 0x40, 0x0E));
    }
}

/// Viền đứt quanh `r`.
fn dung_net_dut(p: &egui::Painter, r: Rect, net: Stroke) {
    let goc = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&goc, net, 4.0, 3.0));
}

/// Chữ một dòng cắt cho vừa `rong`: `dau` = cắt đầu (giữ đuôi đường dẫn), không thì cắt cuối; thêm "…".
pub(crate) fn cat(p: &egui::Painter, chu: &str, f: egui::FontId, mau: Color32, rong: f32, dau: bool) -> std::sync::Arc<egui::Galley> {
    let g = p.layout_no_wrap(chu.into(), f.clone(), mau);
    if g.size().x <= rong {
        return g;
    }
    let ky: Vec<char> = chu.chars().collect();
    for bo in 1..ky.len() {
        let s: String = if dau { std::iter::once('…').chain(ky[bo..].iter().copied()).collect() } else { ky[..ky.len() - bo].iter().copied().chain(std::iter::once('…')).collect() };
        let g = p.layout_no_wrap(s, f.clone(), mau);
        if g.size().x <= rong {
            return g;
        }
    }
    p.layout_no_wrap("…".into(), f, mau)
}
/// Ô trong `CAC_O` của một chức năng có lịch sử (icon, màu nhấn, tên).
fn o_cua(cn: gan_day::ChucNang) -> &'static O {
    let khoa = match cn {
        gan_day::ChucNang::Dem => "dem",
        gan_day::ChucNang::Tach => "tach",
        gan_day::ChucNang::MucLuc => "muc_luc",
        gan_day::ChucNang::BocTach => "boc_tach",
        gan_day::ChucNang::XoaGhim => "xoa_ghim",
    };
    CAC_O.iter().find(|o| o.khoa == khoa).unwrap_or(&CAC_O[0])
}

/// Khối "Làm tiếp gần đây": kẻ trên, tiêu đề + số dòng + "Xoá lịch sử"; mỗi dòng: biểu tượng chức năng · tên (đậm)
/// + loại / mẫu · thư mục cha (mờ, cắt đầu) · tình trạng (chữ + thanh tiến độ) · thời gian · ✕ khi rê chuột.
fn khoi_gan_day(ui: &egui::Ui, x0: f32, rong: f32, y: f32, gan: &[MucGanDay], mat: &[bool]) -> (Option<ChonTrangChu>, f32) {
    let p = ui.painter();
    let mut chon = None;
    p.hline(egui::Rangef::new(x0, x0 + rong), y, Stroke::new(1.0, VIEN_NHAT));
    let tieu_de = p.layout_no_wrap("Làm tiếp gần đây".into(), font(13.5, true), CHU);
    let y_td = y + 12.0;
    let h_td = tieu_de.size().y;
    let x_dem = x0 + 2.0 + tieu_de.size().x + 10.0;
    ui.interact(Rect::from_min_size(egui::pos2(x0 + 2.0, y_td), tieu_de.size()), ui.scope_id().with("tc_gd_tieu_de"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Làm tiếp gần đây"));
    p.galley(egui::pos2(x0 + 2.0, y_td), tieu_de, CHU);
    let dem = p.layout_no_wrap(format!("{} mục", gan.len()), font(12.0, false), CHU_PHU);
    p.galley(egui::pos2(x_dem, y_td + (h_td - dem.size().y) / 2.0), dem, CHU_PHU);
    let xoa = p.layout_no_wrap("Xoá lịch sử".into(), font(12.0, false), XANH_COBALT);
    let o_xoa = Rect::from_min_size(egui::pos2(x0 + rong - 2.0 - xoa.size().x, y_td + (h_td - xoa.size().y) / 2.0), xoa.size());
    let ph = ui.interact(o_xoa, ui.scope_id().with("tc_xoa_het"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Xoá lịch sử"));
    if ph.hovered() {
        p.hline(o_xoa.x_range(), o_xoa.bottom(), Stroke::new(1.0, XANH_COBALT));
    }
    p.galley(o_xoa.min, xoa, XANH_COBALT);
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        chon = Some(ChonTrangChu::XoaHet);
    }
    // Cột: biểu tượng 30 · tên (co giãn) · tình trạng 270 · thời gian 84 · ✕ 22, khe 12, đệm 8
    const KHE: f32 = 12.0;
    let rong_ten = (rong - 16.0 - 30.0 - 270.0 - 84.0 - 22.0 - 4.0 * KHE).max(80.0);
    let bay_gio = gan_day::bay_gio_ms();
    let mut y_dong = y_td + h_td + 8.0;
    for (i, m) in gan.iter().enumerate() {
        let mat_tm = mat.get(i).copied().unwrap_or(false);
        let r = Rect::from_min_size(egui::pos2(x0, y_dong), egui::vec2(rong, CAO_DONG));
        y_dong += CAO_DONG;
        let ph = ui.interact(r, ui.scope_id().with(("tc_gd", i)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !mat_tm, m.ten()));
        let re = ph.hovered();
        if re {
            p.rect_filled(r, 5.0, MD_NEN_RE);
        } else if i > 0 {
            p.hline(egui::Rangef::new(r.left() + 8.0, r.right() - 8.0), r.top(), Stroke::new(1.0, Color32::from_rgb(0xEE, 0xF0, 0xF2)));
        }
        let mo = |c: Color32| if mat_tm { c.gamma_multiply(0.45) } else { c };
        let mut x = r.left() + 8.0;
        let chip = Rect::from_min_size(egui::pos2(x, r.center().y - 15.0), egui::vec2(30.0, 30.0));
        let o_cn = o_cua(m.cn);
        p.rect(chip, 6.0, mo(o_cn.mau.nen_16()), Stroke::new(1.0, mo(o_cn.mau.vien_28())), StrokeKind::Inside);
        icon_svg::ve_net(ui, Rect::from_center_size(chip.center(), egui::vec2(17.0, 17.0)), o_cn.icon, Some(mo(o_cn.mau.dam)), 1.5);
        x += 30.0 + KHE;
        // Tên đậm + loại / mẫu nhỏ, dưới là thư mục cha
        let mau_ten = mo(if re && !mat_tm { XANH_COBALT } else { CHU });
        let ten = cat(p, &m.ten(), font(13.0, true), mau_ten, rong_ten, false);
        let (wt, ht) = (ten.size().x, ten.size().y);
        // Nhãn xám tên chức năng trước đường dẫn
        let nhan = p.layout_no_wrap(o_cn.ten.into(), font(10.5, false), mo(MD_CHU_PHU));
        let rong_nhan = nhan.size().x + 10.0;
        let duong = cat(p, &m.cha(), font(11.5, false), mo(CHU_PHU), (rong_ten - rong_nhan - 6.0).max(40.0), true);
        let y_ten = r.center().y - (ht + 2.0 + duong.size().y) / 2.0;
        p.galley(egui::pos2(x, y_ten), ten, mau_ten);
        if let Some(phu) = m.loai.clone().or_else(|| m.mau.as_deref().map(crate::chuc_nang::muc_luc::gui::ten_mau)) {
            let con = rong_ten - wt - 6.0;
            if con > 20.0 {
                let g = cat(p, &phu, font(11.0, false), mo(CHU_PHU), con, false);
                p.galley(egui::pos2(x + wt + 6.0, y_ten + ht - g.size().y - 1.0), g, mo(CHU_PHU));
            }
        }
        let o_nhan = Rect::from_min_size(egui::pos2(x, y_ten + ht + 2.0), egui::vec2(rong_nhan, duong.size().y));
        p.rect_filled(o_nhan, 3.0, mo(Color32::from_rgb(0xF3, 0xF4, 0xF6)));
        p.galley(egui::pos2(o_nhan.left() + 5.0, o_nhan.center().y - nhan.size().y / 2.0), nhan, mo(MD_CHU_PHU));
        p.galley(egui::pos2(o_nhan.right() + 6.0, y_ten + ht + 2.0), duong, mo(CHU_PHU));
        x += rong_ten + KHE;
        // Tình trạng: thư mục không còn → chữ đỏ + "Chọn lại…"; không thì chữ + thanh tiến độ
        if mat_tm {
            let a = p.layout_no_wrap(format!("Không tìm thấy {} · ", if m.loai() == gan_day::Loai::File { "file" } else { "thư mục" }), font(12.0, false), DO);
            let b = p.layout_no_wrap("Chọn lại…".into(), font(12.0, false), XANH_COBALT);
            let y_c = r.center().y - a.size().y / 2.0;
            let o_lai = Rect::from_min_size(egui::pos2(x + a.size().x, y_c), b.size());
            p.galley(egui::pos2(x, y_c), a, DO);
            p.hline(o_lai.x_range(), o_lai.bottom(), Stroke::new(1.0, XANH_COBALT));
            p.galley(o_lai.min, b, XANH_COBALT);
            let ph = ui.interact(o_lai, ui.scope_id().with(("tc_gd_lai", i)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Chọn lại…"));
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chon = Some(ChonTrangChu::ChonLai(i));
            }
        } else {
            let t = &m.tinh;
            let g = cat(p, &t.chu, font(12.0, false), Color32::from_gray(0x33), 270.0, false);
            let co_thanh = t.tong > 0;
            let cao = g.size().y + if co_thanh { 9.0 } else { 0.0 };
            let y_c = r.center().y - cao / 2.0;
            let hg = g.size().y;
            p.galley(egui::pos2(x, y_c), g, Color32::from_gray(0x33));
            if co_thanh {
                let thanh = Rect::from_min_size(egui::pos2(x, y_c + hg + 4.0), egui::vec2(270.0, 5.0));
                p.rect_filled(thanh, 2.5, Color32::from_rgb(0xE6, 0xE9, 0xED));
                let ty_le = (t.xong as f32 / t.tong as f32).clamp(0.0, 1.0);
                if ty_le > 0.0 {
                    p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2(270.0 * ty_le, 5.0)), 2.5, if t.loi { CAM } else { XANH_LA });
                }
            }
        }
        x += 270.0 + KHE;
        let luc = p.layout_no_wrap(gan_day::thoi_gian_tuong_doi(m.luc, bay_gio), font(12.0, false), CHU_PHU);
        p.galley(egui::pos2(x + 84.0 - luc.size().x, r.center().y - luc.size().y / 2.0), luc, CHU_PHU);
        x += 84.0 + KHE;
        // ✕ chỉ hiện khi rê dòng (vẽ sau dòng → nhận bấm trước dòng)
        let o_x = Rect::from_center_size(egui::pos2(x + 11.0, r.center().y), egui::vec2(22.0, 22.0));
        let px = ui.interact(o_x, ui.scope_id().with(("tc_gd_xoa", i)), Sense::click());
        px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {} khỏi danh sách", m.ten())));
        if re || px.hovered() {
            if px.hovered() {
                p.rect_filled(o_x, 3.0, Color32::from_rgb(0xDD, 0xE3, 0xEA));
            }
            let net = Stroke::new(1.4, if px.hovered() { CHU } else { Color32::from_gray(0x88) });
            let (c, k) = (o_x.center(), 4.5);
            p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
            p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
        }
        if px.clicked() {
            chon = Some(ChonTrangChu::XoaGanDay(i));
        } else if !mat_tm && ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
            chon = chon.or(Some(ChonTrangChu::GanDay(i)));
        } else if mat_tm {
            ph.on_hover_text(&m.duong_dan);
        }
    }
    (chon, y_dong)
}

/// Lưới 2 × 3 thông tin ngắn dưới các ô (mỗi cột rộng theo chữ, cả cụm căn giữa), kẻ mảnh phía trên.
fn luoi_thong_tin(ui: &egui::Ui, x0: f32, rong_ke: f32, y: f32, license: &crate::chung::license::KiemTra) {
    let p = ui.painter();
    let giua = x0 + rong_ke / 2.0;
    p.hline(egui::Rangef::new(x0, x0 + rong_ke), y, Stroke::new(1.0, VIEN_NHAT));
    let luot = match license.luot() {
        Some((dung, han)) => format!("Lượt chạy {dung} / {han}"),
        None => "Lượt chạy".into(),
    };
    let muc: [(BieuTuong, String, &str); 6] = [
        (BieuTuong::ManHinh, "Xử lý ngay trên máy".into(), "Riêng Bóc tách gửi ảnh tới mô hình đọc đã chọn"),
        (BieuTuong::Khien, "Giữ nguyên file gốc".into(), "Kết quả ghi ra thư mục riêng"),
        (BieuTuong::DongHo, luot, "Dùng chung mọi chức năng"),
        (BieuTuong::TaiLieu, "Định dạng hỗ trợ".into(), "PDF scan · Excel · CSV · DOCX"),
        (BieuTuong::HoiDap, "Hướng dẫn sử dụng".into(), "Nhấn F1 hoặc Trợ giúp › Hướng dẫn"),
        (BieuTuong::DongLenh, "Chạy hàng loạt".into(), "Đếm / Tách bằng dòng lệnh"),
    ];
    let gal: Vec<_> = muc.iter().map(|(_, a, b)| (p.layout_no_wrap(a.clone(), font(12.5, true), CHU), p.layout_no_wrap((*b).into(), font(12.0, false), CHU_PHU))).collect();
    const ICON: f32 = 22.0;
    const KHE_ICON: f32 = 10.0;
    let rong_cot: Vec<f32> = (0..3).map(|c| [c, c + 3].iter().map(|&i| ICON + KHE_ICON + gal[i].0.size().x.max(gal[i].1.size().x)).fold(0.0, f32::max)).collect();
    // Cột trái thẳng mép trái đường kẻ, cột phải thẳng mép phải: khe giữa các cột chia đều phần còn lại
    let khe_cot = ((rong_ke - rong_cot.iter().sum::<f32>()) / 2.0).max(16.0);
    let tong = rong_cot.iter().sum::<f32>() + 2.0 * khe_cot;
    for (i, ((a, b), (icon, _, _))) in gal.into_iter().zip(muc.iter()).enumerate() {
        let (cot, hang) = (i % 3, i / 3);
        let x = giua - tong / 2.0 + rong_cot[..cot].iter().sum::<f32>() + cot as f32 * khe_cot;
        let cao = a.size().y + 2.0 + b.size().y;
        let y_giua = y + 22.0 + hang as f32 * 54.0 + 17.0;
        bieu_tuong::ve(p, Rect::from_center_size(egui::pos2(x + ICON / 2.0, y_giua), egui::vec2(ICON, ICON)), *icon, MAU_NET);
        let y_chu = y_giua - cao / 2.0;
        let x_chu = x + ICON + KHE_ICON;
        p.galley(egui::pos2(x_chu, y_chu + a.size().y + 2.0), b, CHU_PHU);
        p.galley(egui::pos2(x_chu, y_chu), a, CHU);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};

    fn luu(ds: &[&str]) -> Vec<String> {
        ds.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn chuan_thu_tu_bo_khoa_la_trung_va_them_khoa_thieu() {
        assert_eq!(chuan_thu_tu(&[]), (0..10).collect::<Vec<_>>());
        let t = chuan_thu_tu(&luu(&["xoa_ghim", "khong_co", "dem", "xoa_ghim"]));
        assert_eq!(t, [4, 0, 1, 2, 3, 5, 6, 7, 8, 9], "khoá lạ / trùng bỏ, khoá thiếu thêm cuối theo thứ tự gốc");
        assert_eq!(chuan_thu_tu(&luu(&["nhaplieu", "scan_canon"]))[..2], [9, 8]);
    }

    #[test]
    fn luu_thu_tu_bang_mac_dinh_thi_rong() {
        assert!(luu_thu_tu(&(0..10).collect::<Vec<_>>()).is_empty());
        let t = luu_thu_tu(&chuan_thu_tu(&luu(&["xoa_ghim"])));
        assert_eq!(t.len(), 10);
        assert_eq!(&t[..2], ["xoa_ghim", "dem"]);
        assert_eq!(chuan_thu_tu(&t), chuan_thu_tu(&luu(&["xoa_ghim"])), "ghi rồi đọc lại ra cùng thứ tự");
    }

    #[test]
    fn doi_cho_ke_o_bien_khong_doi() {
        let mut t: Vec<usize> = (0..10).collect();
        assert_eq!(doi_cho_ke(&mut t, 0, -1), None);
        assert_eq!(doi_cho_ke(&mut t, 9, 1), None);
        assert_eq!(t, (0..10).collect::<Vec<_>>());
        assert_eq!(doi_cho_ke(&mut t, 4, -1), Some(3));
        assert_eq!(t[3], 4);
        assert_eq!(t[4], 3);
    }

    #[test]
    fn di_chuyen_giu_du_10_o() {
        let mut t: Vec<usize> = (0..10).collect();
        di_chuyen(&mut t, 4, 0);
        assert_eq!(t, [4, 0, 1, 2, 3, 5, 6, 7, 8, 9]);
        di_chuyen(&mut t, 0, 9);
        assert_eq!(t, [0, 1, 2, 3, 5, 6, 7, 8, 9, 4]);
        let mut s = t.clone();
        s.sort();
        assert_eq!(s, (0..10).collect::<Vec<_>>());
        di_chuyen(&mut t, 3, 30);
        assert_eq!(t.len(), 10, "vị trí ngoài phạm vi: không đổi");
    }

    #[test]
    fn o_tha_chon_o_gan_con_tro() {
        let khe = vi_tri_o(0.0, 0.0, 1100.0, 5, 10);
        assert_eq!(o_tha(&khe, khe[7].center()), 7);
        assert_eq!(o_tha(&khe, khe[2].center() + egui::vec2(30.0, -10.0)), 2);
        assert_eq!(o_tha(&khe, egui::pos2(-500.0, -500.0)), 0);
    }

    #[test]
    fn so_cot_5_khi_rong_va_giam_khi_hep() {
        assert_eq!(so_cot(1100.0), 5);
        assert_eq!(so_cot(760.0), 4);
        assert_eq!(so_cot(540.0), 3);
        assert_eq!(so_cot(100.0), 2);
    }

    #[test]
    fn o_xep_theo_luoi_5_cot_hang_moi_xuong_hang() {
        let o = vi_tri_o(100.0, 50.0, RONG_KHOI, 5, 10);
        assert_eq!(o.len(), 10);
        assert!(o[..5].iter().all(|r| r.top() == 50.0) && o[5..].iter().all(|r| (r.top() - (50.0 + CAO_O + KHE_DOC)).abs() < 0.01));
        assert_eq!((o[0].left(), o[5].left()), (100.0, 100.0));
        assert!((o[4].right() - (100.0 + RONG_KHOI)).abs() < 0.01, "hàng đầu vừa khít bề ngang khối");
        assert!((o[1].left() - o[0].right() - KHE_NGANG).abs() < 0.01);
    }

    /// Mọi việc Trang chủ trả ra (giữ cả chuỗi, để đếm số lần gửi).
    #[derive(Clone, Default)]
    struct Nhat(std::rc::Rc<std::cell::RefCell<Vec<ChonTrangChu>>>);

    impl Nhat {
        /// Việc gần nhất; xoá hết.
        fn take(&self) -> Option<ChonTrangChu> {
            self.tat_ca().pop()
        }

        fn tat_ca(&self) -> Vec<ChonTrangChu> {
            std::mem::take(&mut *self.0.borrow_mut())
        }
    }

    fn harness_co(gan: Vec<MucGanDay>, mat: Vec<bool>, thu_tu: Vec<String>, kich: egui::Vec2) -> (egui_kittest::Harness<'static>, Nhat) {
        let kt = crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10)));
        let mut tc = TrangChu::thu("192.168.1.5");
        let chon = Nhat::default();
        let c2 = chon.clone();
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(kich).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            if let Some(c) = tc.ve(ui, &kt, &gan, &mat, &thu_tu) {
                c2.0.borrow_mut().push(c);
            }
        });
        // Logo Sao Mai động luôn xin vẽ lại → chạy số bước cố định thay vì chờ giao diện đứng yên
        h.run_steps(3);
        (h, chon)
    }

    fn harness(gan: Vec<MucGanDay>, mat: Vec<bool>) -> (egui_kittest::Harness<'static>, Nhat) {
        harness_co(gan, mat, Vec::new(), egui::vec2(1200.0, 742.0))
    }

    /// Chụp Trang chủ ra PNG để xem bằng mắt: `DEMA4_ANH=<file.png> cargo test chup_trang_chu -- --ignored`
    /// (thêm `DEMA4_SUA=1` để chụp chế độ sắp xếp).
    #[test]
    #[ignore]
    fn chup_trang_chu() {
        use egui_kittest::kittest::Queryable;
        let Some(f) = std::env::var_os("DEMA4_ANH") else { return };
        let (mut h, _) = harness(vec![], vec![]);
        if std::env::var_os("DEMA4_SUA").is_some() {
            h.get_by_label("Sắp xếp chức năng").click();
            h.run_steps(3);
        }
        h.render().unwrap().save(f).unwrap();
    }

    fn nam_dong() -> Vec<MucGanDay> {
        let tt = |chu: &str| TinhTrang { chu: chu.into(), ..Default::default() };
        vec![
            MucGanDay::moi(ChucNang::Dem, "/a/HS_1", tt("Chưa đếm")),
            MucGanDay::moi(ChucNang::Tach, "/a/HS_2", tt("Chưa tách")),
            MucGanDay::moi(ChucNang::MucLuc, "/a/HS_3.xlsx", tt("Chưa sinh")),
            MucGanDay::moi(ChucNang::BocTach, "/a/HS_4", tt("Chưa bóc")),
            MucGanDay::moi(ChucNang::XoaGhim, "/a/HS_5", tt("Chưa xoá")),
        ]
    }

    #[test]
    fn bam_o_tra_dung_chuc_nang() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        for (ten, cn) in [
            ("Đếm trang A4", ChonChucNang::Dem),
            ("Tách văn bản", ChonChucNang::Tach),
            ("Sinh mục lục", ChonChucNang::MucLuc),
            ("Bóc tách dữ liệu", ChonChucNang::BocTach),
            ("Đổi tên (Bàn giao)", ChonChucNang::ChuanTen),
            ("Ký số", ChonChucNang::Ky),
            ("Đóng gói AIP", ChonChucNang::Aip),
            ("Xóa ghim", ChonChucNang::XoaGhim),
        ] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), Some(ChonTrangChu::ChucNang(cn)), "{ten}");
        }
        for ten in ["Scan Canon", "Nhaplieu.com"] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), None, "{ten}: đang phát triển, bấm không mở");
        }
        h.get_by_role_and_label(egui::Role::Label, "Bộ công cụ SaoMai-SoHoa hỗ trợ nghiệp vụ số hóa");
        assert!(h.query_by_label("Hỗ trợ nghiệp vụ số hóa tài liệu").is_none());
        assert!(h.query_by_label("Chuẩn hoá tên").is_none() && h.query_by_label("Ký văn bản").is_none() && h.query_by_label("Scan tài liệu").is_none() && h.query_by_label("Nghiệm thu DA").is_none());
        assert!(h.query_by_label("Xoá lịch sử").is_none(), "chưa có lịch sử → lưới 6 ô thông tin, không có khối gần đây");
        assert!(h.get_all_by_label("saomaiso.com").next().is_some(), "link website ở thanh đáy");
        h.get_by_label(crate::giao_dien::hop_license::EMAIL);
    }

    /// Bấm bút chì → chế độ sửa; chọn ô "Xóa ghim", nhấn ← 4 lần (mỗi lần một ô, focus ở lại ô đó); Esc thoát.
    #[test]
    fn sap_xep_phim_mui_ten_giu_focus_va_doi_cho() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Đếm trang A4").click();
        h.run_steps(3);
        assert_eq!(chon.take(), None, "chế độ sửa: bấm ô không mở chức năng");
        h.get_by_label("Xóa ghim").focus();
        h.run_steps(3);
        for lan in 1..=4 {
            h.key_press(egui::Key::ArrowLeft);
            h.run_steps(2);
            let vt = chon.take();
            assert!(matches!(vt, Some(ChonTrangChu::DoiThuTu(_))), "lần {lan}: {vt:?}");
            assert!(h.get_by_label("Xóa ghim").is_focused(), "lần {lan}: focus phải ở ô vừa dời");
        }
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        assert_eq!(chon.take(), None, "đã ở đầu hàng: không đổi");
        // Lần dời thứ tư: Xóa ghim lên đầu
        let xg = h.get_by_label("Xóa ghim").rect();
        let dem = h.get_by_label("Đếm trang A4").rect();
        assert!(xg.left() < dem.left() && xg.top() == dem.top(), "Xóa ghim đứng trước Đếm trang A4");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        let gui = chon.take();
        assert!(matches!(&gui, Some(ChonTrangChu::DoiThuTu(v)) if v[0] == "xoa_ghim"), "Esc thoát: gửi thứ tự còn lại: {gui:?}");
        assert!(h.query_by_label("Mặc định").is_none(), "đã về chế độ thường");
        h.get_by_label("Đếm trang A4").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::ChucNang(ChonChucNang::Dem)));
    }

    #[test]
    fn phim_mui_ten_gui_thu_tu_co_xoa_ghim_dau() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Xóa ghim").focus();
        h.run_steps(3);
        let mut cuoi = None;
        for _ in 0..4 {
            h.key_press(egui::Key::ArrowLeft);
            h.run_steps(2);
            cuoi = chon.take();
        }
        let Some(ChonTrangChu::DoiThuTu(v)) = cuoi else { panic!("không có DoiThuTu: {cuoi:?}") };
        assert_eq!(v[0], "xoa_ghim");
        assert_eq!(chuan_thu_tu(&v), [4, 0, 1, 2, 3, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn sap_xep_keo_chuot_doi_cho_va_esc_huy() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        let tam = |h: &egui_kittest::Harness<'static>, ten: &str| h.get_by_label(ten).rect().center();
        // Kéo "Xóa ghim" thả lên "Đếm trang A4"
        let (tu, den) = (tam(&h, "Xóa ghim"), tam(&h, "Đếm trang A4"));
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(-30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        assert!(chon.tat_ca().is_empty(), "đang kéo: chưa ghi cấu hình");
        h.drop_at(den);
        h.run_steps(3);
        let gui = chon.tat_ca();
        assert_eq!(gui.len(), 1, "chỉ gửi một lần, lúc thả: {gui:?}");
        assert!(matches!(&gui[0], ChonTrangChu::DoiThuTu(v) if v[0] == "xoa_ghim" && v[1] == "dem"), "{gui:?}");
        // Kéo lần nữa rồi Esc trước khi thả → thứ tự trở lại như trước, không gửi gì
        let (tu, den) = (tam(&h, "Xóa ghim"), tam(&h, "Sinh mục lục"));
        let truoc = h.get_by_label("Xóa ghim").rect();
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        assert_ne!(h.get_by_label("Xóa ghim").rect(), truoc, "đang kéo: ô đã dời theo con trỏ");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        h.drop_at(den);
        h.run_steps(3);
        assert_eq!(h.get_by_label("Xóa ghim").rect(), truoc, "Esc huỷ lần kéo");
        assert!(chon.tat_ca().is_empty(), "huỷ: không gửi thứ tự mới");
        assert!(h.query_by_label("Mặc định").is_some(), "Esc khi đang kéo vẫn ở chế độ sửa");
        // Ô đang phát triển kéo được như ô khác
        let (tu, den) = (tam(&h, "Scan Canon"), tam(&h, "Đếm trang A4"));
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(-30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        h.drop_at(den);
        h.run_steps(3);
        let gui = chon.tat_ca();
        assert!(matches!(gui.last(), Some(ChonTrangChu::DoiThuTu(v)) if v.iter().position(|k| k == "scan_canon") < v.iter().position(|k| k == "dem")), "{gui:?}");
    }

    #[test]
    fn sap_xep_mac_dinh_tra_thu_tu_rong() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness_co(vec![], vec![], luu(&["xoa_ghim"]), egui::vec2(1200.0, 742.0));
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Mặc định").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::DoiThuTu(Vec::new())));
        assert!(h.query_by_label("Xong").is_some(), "vẫn ở chế độ sửa");
        let xg = h.get_by_label("Xóa ghim").rect();
        let dem = h.get_by_label("Đếm trang A4").rect();
        assert!(dem.left() < xg.left(), "về thứ tự gốc");
        h.get_by_label("Xong").click();
        h.run_steps(3);
        assert!(h.query_by_label("Xong").is_none());
    }

    #[test]
    fn thu_tu_tu_cau_hinh_ap_vao_vi_tri_o() {
        use egui_kittest::kittest::Queryable;
        let (h, _) = harness_co(vec![], vec![], luu(&["xoa_ghim"]), egui::vec2(1200.0, 742.0));
        let xg = h.get_by_label("Xóa ghim").rect();
        for ten in ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Đổi tên (Bàn giao)", "Nhaplieu.com"] {
            let r = h.get_by_label(ten).rect();
            assert!(xg.left() < r.left() || xg.top() < r.top(), "Xóa ghim trước {ten}");
        }
        assert_eq!(xg.top(), h.get_by_label("Đếm trang A4").rect().top(), "ô trái nhất ở hàng 1");
        assert!(xg.left() < h.get_by_label("Đếm trang A4").rect().left());
    }

    #[test]
    fn trang_chu_cuon_khi_cua_so_thap() {
        use egui_kittest::kittest::Queryable;
        let (mut h, _) = harness_co(nam_dong(), vec![false; 5], Vec::new(), egui::vec2(800.0, 420.0));
        let vung_duoi = 420.0 - CAO_DAY;
        let truoc = h.query_by_label("Bỏ HS_5 khỏi danh sách").map(|n| n.rect().bottom());
        assert!(truoc.is_none_or(|b| b > vung_duoi - 10.0), "chưa cuộn: dòng cuối nằm dưới khung nhìn: {truoc:?}");
        h.hover_at(egui::pos2(400.0, 250.0));
        h.run_steps(2);
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -900.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE });
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::Label, "Làm tiếp gần đây");
        let sau = h.get_by_label("Bỏ HS_5 khỏi danh sách").rect();
        assert!(sau.bottom() <= vung_duoi + 1.0 && sau.top() >= CAO_DAU, "cuộn xuống: dòng cuối trong khung nhìn: {sau:?}");
    }

    #[test]
    fn khoi_gan_day_bam_dong_xoa_chon_lai() {
        use egui_kittest::kittest::Queryable;
        let mut bt = MucGanDay::moi(ChucNang::BocTach, "/a/HS_Boc", TinhTrang { chu: "60/100 file · 2 lỗi".into(), xong: 62, tong: 100, loi: true });
        bt.loai = Some("Văn bản".into());
        let gan = vec![bt, MucGanDay::moi(ChucNang::Tach, "/a/HS_Tach", TinhTrang { chu: "42/120 hồ sơ đã duyệt".into(), xong: 42, tong: 120, loi: false }), MucGanDay::moi(ChucNang::Dem, "/mat/HS_Dem", TinhTrang { chu: "Chưa đếm".into(), ..Default::default() })];
        let (mut h, chon) = harness(gan, vec![false, false, true]);
        for (ten, i) in [("HS_Boc", 0), ("HS_Tach", 1)] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), Some(ChonTrangChu::GanDay(i)), "{ten}");
        }
        h.get_by_label("HS_Dem").click();
        h.run_steps(3);
        assert_eq!(chon.take(), None, "thư mục không còn → bấm dòng không mở");
        h.get_by_label("Chọn lại…").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::ChonLai(2)));
        h.get_by_label("Bỏ HS_Tach khỏi danh sách").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::XoaGanDay(1)));
        h.get_by_label("Xoá lịch sử").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::XoaHet));
        // 5 dòng vừa cửa sổ 1200×742 không cần cuộn
        let r = h.get_by_label("Xoá lịch sử").rect();
        assert!(r.top() + 30.0 + 5.0 * CAO_DONG < 742.0 - CAO_DAY, "khối gần đây 5 dòng nằm trong màn: đầu khối y = {}", r.top());
    }

    #[test]
    fn ds_menu_theo_thu_tu_o_va_bo_o_khong_co_man() {
        let ten = |luu_: &[&str]| ds_menu(&luu(luu_)).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        let mac_dinh = ten(&[]);
        assert_eq!(mac_dinh, ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Xóa ghim", "Đổi tên (Bàn giao)", "Ký số", "Đóng gói AIP"]);
        assert_eq!(ten(&["xoa_ghim"])[..2], ["Xóa ghim", "Đếm trang A4"]);
        assert!(!ten(&["scan_canon", "nhaplieu"]).iter().any(|t| *t == "Scan Canon" || *t == "Nhaplieu.com"));
    }
}
