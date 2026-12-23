//! Menu Trợ giúp: Kiểm tra cập nhật (GitHub Releases), Hướng dẫn sử dụng (F1; danh sách chức năng bên trái), Thông tin.
//! Ba hộp vẽ theo kiểu Red Hat (`rh::hop`): tấm trắng bo 20, bảng viền bo 12, nút viên thuốc; kiểu Cổ điển (dải tiêu đề
//! xám, viền mảnh, góc gần vuông) ở `co_dien`.

mod co_dien;

use std::cmp::Ordering;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Stroke};

use crate::giao_dien::chu_de::{self, CHU};
use crate::giao_dien::rh;
use crate::giao_dien::doan_van::ve_doan;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::logo_sao_mai::WEBSITE;

const API_PHAT_HANH: &str = "https://api.github.com/repos/quangtv1/dema4/releases/latest";
pub const TRANG_TAI: &str = "https://github.com/quangtv1/dema4/releases/latest";
pub const PHIEN_BAN: &str = env!("CARGO_PKG_VERSION");

/// Hộp Hướng dẫn 1000 × 680: cột chức năng 232 bên trái, nội dung cuộn bên phải.
const RONG: f32 = 1000.0;
const CAO: f32 = 680.0;
const RONG_COT_HD: f32 = 232.0;
/// Phần tiêu đề + chân của hộp Hướng dẫn (ngoài vùng nội dung): tiêu đề, kẻ + đệm chân, hàng nút.
fn cao_dau_chan(ctx: &egui::Context) -> f32 {
    chu_de::khung(62.0) + 29.0 + rh::cao(ctx, 32.0)
}
/// Hộp gọn (Cập nhật, Thông tin).
const RONG_GON: f32 = 520.0;

/// So 2 phiên bản dạng `v1.2.3` / `1.2.3` theo từng số.
pub fn so_phien_ban(a: &str, b: &str) -> Ordering {
    let so = |s: &str| -> Vec<u64> { s.trim().trim_start_matches(['v', 'V']).split(['.', '-']).map_while(|p| p.parse().ok()).collect() };
    let (a, b) = (so(a), so(b));
    for i in 0..a.len().max(b.len()) {
        match a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0)) {
            Ordering::Equal => {}
            o => return o,
        }
    }
    Ordering::Equal
}

/// Lấy `tag_name` trong JSON phát hành (không cần thư viện JSON).
pub fn doc_tag(json: &str) -> Option<String> {
    let sau = &json[json.find("\"tag_name\"")? + "\"tag_name\"".len()..];
    let sau = &sau[sau.find('"')? + 1..];
    Some(sau[..sau.find('"')?].to_string())
}

/// Hỏi GitHub bản mới nhất ở luồng nền; kết quả về qua kênh trả lại.
pub fn hoi_ban_moi_nen() -> Receiver<Result<String, String>> {
    let (gui, nhan) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = gui.send(hoi_ban_moi());
    });
    nhan
}

/// Hỏi GitHub bản mới nhất (luồng nền, timeout 10 s). Chỉ gửi yêu cầu tới GitHub, không gửi dữ liệu người dùng.
fn hoi_ban_moi() -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    let mut ph = agent.get(API_PHAT_HANH).header("User-Agent", "sohoa-sm").header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let than = ph.body_mut().read_to_string().map_err(|e| e.to_string())?;
    doc_tag(&than).ok_or_else(|| "không đọc được phiên bản".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHuongDan {
    Dem,
    Tach,
    MucLuc,
    BocTach,
    XoaGhim,
    ScanCanon,
    KySo,
    DongGoi,
}

pub enum HopTroGiup {
    /// `tu_kiem`: ô tick "Tự kiểm tra bản mới khi mở app" (nơi gọi lưu vào cấu hình khi đổi).
    CapNhat { nhan: Receiver<Result<String, String>>, kq: Option<Result<String, String>>, tu_kiem: bool },
    HuongDan(TabHuongDan),
    ThongTin,
}

impl HopTroGiup {
    pub fn cap_nhat(tu_kiem: bool) -> Self {
        HopTroGiup::CapNhat { nhan: hoi_ban_moi_nen(), kq: None, tu_kiem }
    }

    /// Hộp cập nhật mở sẵn với kết quả đã có (lần tự kiểm lúc mở app thấy bản `tag` mới hơn).
    pub fn co_ban_moi(tag: String) -> Self {
        HopTroGiup::CapNhat { nhan: std::sync::mpsc::channel().1, kq: Some(Ok(tag)), tu_kiem: true }
    }

    /// Trạng thái ô tick tự kiểm tra của hộp cập nhật (hộp khác thì `None`).
    pub fn tu_kiem(&self) -> Option<bool> {
        match self {
            HopTroGiup::CapNhat { tu_kiem, .. } => Some(*tu_kiem),
            _ => None,
        }
    }

    /// Vẽ hộp; trả true khi đóng. Kiểu Cổ điển vẽ ở `co_dien`, cùng dữ liệu và cùng việc bấm.
    pub fn ve(&mut self, ctx: &egui::Context) -> bool {
        if let HopTroGiup::CapNhat { nhan, kq, .. } = self {
            if kq.is_none() {
                *kq = nhan.try_recv().ok();
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if chu_de::la_co_dien(ctx) {
            return co_dien::ve(self, ctx);
        }
        let (mut dong, mut dong_x) = (false, false);
        let nut_dong = |ui: &mut egui::Ui, dong: &mut bool| {
            if rh::nut_xep(ui, "Đóng", None, rh::KieuNut::Vien, true, 32.0).clicked() {
                *dong = true;
            }
        };
        let ph = match self {
            HopTroGiup::CapNhat { kq, tu_kiem, .. } => {
                let (moi_nhat, the, co_moi) = thong_tin_ban_moi(kq);
                rh::hop(ctx, "hop_tro_giup", egui::vec2(RONG_GON, 0.0), "Kiểm tra cập nhật", &mut dong_x, |ui| {
                    bang(ui, &[("Đang dùng", PHIEN_BAN, Kieu::Dam, The::Khong), ("Mới nhất", &moi_nhat, Kieu::Dam, the)]);
                    egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 14, bottom: 0 }).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            rh::cong_tac(ui, tu_kiem, "Tự kiểm tra bản mới khi mở app");
                            ui.label(RichText::new("Tự kiểm tra bản mới khi mở app").font(rh::chu(13.5)).color(rh::CHU));
                        });
                    });
                    ghi(ui, "Có bản mới thì app báo ở hộp này; việc tải và cài vẫn do bạn bấm. Chỉ hỏi trang phát hành của sohoa-sm (GitHub), không gửi dữ liệu nào khác.");
                    rh::chan_hop(ui, |_| {}, |ui| {
                        if rh::nut_xep(ui, "Tải bản mới", Some("rh_tai"), rh::KieuNut::Chinh, co_moi, 32.0).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(TRANG_TAI));
                        }
                        nut_dong(ui, &mut dong);
                    });
                })
            }
            HopTroGiup::HuongDan(tab) => rh::hop(ctx, "hop_tro_giup", egui::vec2(RONG, CAO), "Hướng dẫn sử dụng", &mut dong_x, |ui| {
                let cao = CAO.min(ui.ctx().content_rect().height() - 40.0) - cao_dau_chan(ui.ctx());
                let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao.max(120.0)), egui::Sense::hover());
                // Cột trái: danh sách chức năng
                let rong_cot = chu_de::khung(RONG_COT_HD);
                let o_cot = Rect::from_min_max(o.min + egui::vec2(12.0, 0.0), egui::pos2(o.left() + rong_cot - 12.0, o.bottom() - 10.0));
                let mut cot = ui.new_child(egui::UiBuilder::new().max_rect(o_cot).layout(egui::Layout::top_down(Align::Min)));
                cot.set_clip_rect(o_cot.expand(4.0));
                egui::ScrollArea::vertical().id_salt("hd_ds").auto_shrink([false, false]).show(&mut cot, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (t, ten, khoa, mau) in DS_HUONG_DAN {
                        if muc_huong_dan(ui, ten, khoa, mau, *tab == t).clicked() {
                            *tab = t;
                        }
                    }
                });
                ui.painter().vline(o.left() + rong_cot, o.y_range(), Stroke::new(1.0, rh::VIEN_NHAT));
                // Nội dung
                let o_nd = Rect::from_min_max(egui::pos2(o.left() + rong_cot + 1.0, o.top()), o.max);
                let mut nd = ui.new_child(egui::UiBuilder::new().max_rect(o_nd).layout(egui::Layout::top_down(Align::Min)));
                nd.set_clip_rect(o_nd);
                egui::ScrollArea::vertical().id_salt(("hd_nd", *tab as u8)).auto_shrink([false, false]).show(&mut nd, |ui| {
                    egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 0, bottom: 22 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ve_khoi(ui, noi_dung(*tab));
                    });
                });
                rh::chan_hop(
                    ui,
                    |ui| {
                        ui.allocate_ui(egui::vec2(chu_de::khung(420.0), chu_de::khung(20.0)), |ui| ve_doan(ui, "[F1] mở hướng dẫn của chức năng đang đứng · [Esc] đóng", 12.5, rh::CHU_PHU));
                    },
                    |ui| nut_dong(ui, &mut dong),
                );
            }),
            HopTroGiup::ThongTin => rh::hop(ctx, "hop_tro_giup", egui::vec2(RONG_GON, 0.0), "Thông tin", &mut dong_x, |ui| {
                egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 2, bottom: 16 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        // Dấu Sao Mai hình nhỏ (như ở chân trang), không kèm chữ
                        let (o, _) = ui.allocate_exact_size(crate::giao_dien::logo_sao_mai::kich_dau(56.0), egui::Sense::hover());
                        crate::giao_dien::logo_sao_mai::ve_dau(ui.painter(), o);
                        ui.add_space(2.0);
                        ui.label(RichText::new("sohoa-sm").font(rh::dam(22.0)).color(rh::CHU));
                        ui.label(RichText::new("Giải pháp số Sao Mai · bộ công cụ hỗ trợ số hoá tài liệu").font(rh::chu(13.5)).color(rh::CHU_VUA));
                    });
                });
                let ma_may = crate::chung::license::ma_may();
                let chep = bang(
                    ui,
                    &[
                        ("Phiên bản", PHIEN_BAN, Kieu::Dam, The::Khong),
                        ("Mã máy", &ma_may, Kieu::Ma, The::SaoChep),
                        ("Website", WEBSITE, Kieu::Thuong, The::Khong),
                        ("Thư viện", "MuPDF (AGPL) · zxing-cpp (Apache 2.0) · ONNX Runtime (MIT) · mô hình PP-LCNet_x1_0_doc_ori (Apache 2.0) · egui", Kieu::Nho, The::Khong),
                    ],
                );
                if chep {
                    ui.ctx().copy_text(ma_may.clone());
                }
                ghi(ui, "Ứng dụng gửi thống kê đếm/tách (tên máy, thư mục, số liệu) về nhóm quản lý.");
                rh::chan_hop(ui, |_| {}, |ui| nut_dong(ui, &mut dong));
            }),
        };
        dong || dong_x || ph.should_close()
    }
}

/// Nội dung hướng dẫn của một chức năng.
fn noi_dung(tab: TabHuongDan) -> &'static [Khoi] {
    match tab {
        TabHuongDan::Dem => HD_DEM,
        TabHuongDan::Tach => HD_TACH,
        TabHuongDan::MucLuc => HD_MUC_LUC,
        TabHuongDan::BocTach => HD_BOC_TACH,
        TabHuongDan::XoaGhim => HD_XOA_GHIM,
        TabHuongDan::ScanCanon => HD_SCAN_CANON,
        TabHuongDan::KySo => HD_KY_SO,
        TabHuongDan::DongGoi => HD_DONG_GOI,
    }
}

/// (bản mới nhất hiển thị, nhãn kèm theo, có bản mới hơn bản đang chạy) từ kết quả hỏi GitHub.
fn thong_tin_ban_moi(kq: &Option<Result<String, String>>) -> (String, The, bool) {
    match kq {
        None => ("đang kiểm tra…".to_string(), The::Khong, false),
        Some(Err(_)) => ("không kiểm tra được (mất mạng hoặc GitHub không trả lời)".to_string(), The::Khong, false),
        Some(Ok(tag)) => {
            let moi = so_phien_ban(tag, PHIEN_BAN) == Ordering::Greater;
            (tag.trim_start_matches('v').to_string(), if moi { The::Nhan("Có bản mới", true) } else { The::Nhan("Mới nhất", false) }, moi)
        }
    }
}

/// (tab, tên, icon, màu) của danh sách chức năng trong hộp Hướng dẫn.
const DS_HUONG_DAN: [(TabHuongDan, &str, &str, rh::Mau); 8] = [
    (TabHuongDan::Dem, "Đếm trang A4", "rh_dem", rh::M_DEM),
    (TabHuongDan::Tach, "Tách văn bản", "rh_tach", rh::M_TACH),
    (TabHuongDan::MucLuc, "Sinh mục lục", "rh_muc_luc", rh::M_MUC_LUC),
    (TabHuongDan::BocTach, "Bóc tách dữ liệu", "rh_boc", rh::M_BOC),
    (TabHuongDan::XoaGhim, "Xóa ghim", "rh_ghim", rh::M_GHIM),
    (TabHuongDan::KySo, "Ký số", "rh_ky", rh::M_KY),
    (TabHuongDan::DongGoi, "Đóng gói SIP", "rh_goi", rh::M_GOI),
    (TabHuongDan::ScanCanon, "Scan Canon", "rh_scan", rh::M_SCAN),
];

/// 1 mục chức năng ở cột trái hộp Hướng dẫn (cùng kiểu với cột trái trang Cấu hình).
fn muc_huong_dan(ui: &mut egui::Ui, ten: &str, khoa: &str, mau: rh::Mau, chon: bool) -> egui::Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(40.0)), egui::Sense::click());
    if chon {
        ui.painter().rect_filled(o, 10.0, mau.n);
    } else if ph.hovered() {
        ui.painter().rect_filled(o, 10.0, rh::XAM);
    }
    let o_icon = Rect::from_center_size(egui::pos2(o.left() + 24.0, o.center().y), egui::vec2(28.0, 28.0));
    let mau_icon = if chon { rh::Mau { m: mau.m, n: Color32::WHITE } } else { mau };
    crate::app::trang_chu::ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("hd_nuoc", khoa)), khoa, mau_icon, 18.0, chon || ph.hovered(), chon, false);
    ui.painter().text(egui::pos2(o.left() + 50.0, o.center().y), egui::Align2::LEFT_CENTER, ten, if chon { rh::dam(14.0) } else { rh::chu(14.0) }, rh::CHU);
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chon, ten));
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kiểu chữ cột giá trị của `bang`.
#[derive(Clone, Copy, PartialEq)]
enum Kieu {
    Thuong,
    Dam,
    /// Chữ đều nét trên nền xám (mã máy).
    Ma,
    /// Chữ nhỏ xám (danh sách thư viện).
    Nho,
}

/// Phần cuối dòng của `bang`.
#[derive(Clone, Copy, PartialEq)]
enum The {
    Khong,
    /// Nhãn viên; `true` = nền vàng (cần chú ý), không thì nền xanh lá.
    Nhan(&'static str, bool),
    /// Link "Sao chép".
    SaoChep,
}

/// Bảng viền bo 12 của hộp Thông tin / Kiểm tra cập nhật: nhãn xám 110 | giá trị | phần cuối. Trả true khi bấm "Sao chép".
fn bang(ui: &mut egui::Ui, dong: &[(&str, &str, Kieu, The)]) -> bool {
    let mut chep = false;
    egui::Frame::new().inner_margin(Margin::symmetric(24, 0)).show(ui, |ui| {
        egui::Frame::new().stroke(Stroke::new(1.0, rh::VIEN_NHAT)).corner_radius(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, &(nhan, gia_tri, kieu, the)) in dong.iter().enumerate() {
                if i > 0 {
                    kh::ke_ngang(ui, rh::VIEN_NHAT);
                }
                egui::Frame::new().inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.allocate_ui_with_layout(egui::vec2(chu_de::khung(110.0), chu_de::khung(20.0)), egui::Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(chu_de::khung(110.0));
                            ui.label(RichText::new(nhan).font(rh::chu(13.5)).color(rh::CHU_PHU));
                        });
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            match the {
                                The::Khong => {}
                                The::Nhan(chu, vang) => {
                                    let (nen, mau) = if vang { (Color32::from_rgb(0xFF, 0xF4, 0xCC), Color32::from_rgb(0x73, 0x48, 0x0B)) } else { (Color32::from_rgb(0xE9, 0xF7, 0xDF), Color32::from_rgb(0x3D, 0x73, 0x17)) };
                                    let g = ui.painter().layout_no_wrap(chu.into(), rh::dam(12.0), mau);
                                    let cao_nhan = chu_de::khung(22.0);
                                    let (o, _) = ui.allocate_exact_size(egui::vec2(g.size().x + 20.0, cao_nhan), egui::Sense::hover());
                                    rh::nhan_vien(ui.painter(), o.min, chu, rh::dam(12.0), mau, nen, cao_nhan, 10.0);
                                }
                                The::SaoChep => {
                                    let g = ui.painter().layout_no_wrap("Sao chép".into(), rh::chu(13.5), rh::XANH);
                                    let (o, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                                    chep = rh::link(ui, o.min, ui.scope_id().with(("tg_chep", i)), "Sao chép", rh::chu(13.5)).clicked();
                                }
                            }
                            ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
                                if let Some(hien) = gia_tri.strip_prefix("https://") {
                                    ui.hyperlink_to(RichText::new(hien).font(rh::chu(13.5)).color(rh::XANH), gia_tri);
                                    return;
                                }
                                let chu = match kieu {
                                    Kieu::Dam => RichText::new(gia_tri).font(rh::dam(13.5)).color(rh::CHU),
                                    Kieu::Ma => RichText::new(gia_tri).font(egui::FontId::monospace(chu_de::co(12.5))).color(rh::CHU).background_color(rh::NEN),
                                    Kieu::Nho => RichText::new(gia_tri).font(rh::chu(12.5)).color(rh::CHU_VUA),
                                    Kieu::Thuong => RichText::new(gia_tri).font(rh::chu(13.5)).color(rh::CHU),
                                };
                                ui.add(egui::Label::new(chu).wrap());
                            });
                        });
                    });
                });
            }
        });
    });
    chep
}

/// Dòng ghi chú xám 12,5 dưới bảng.
fn ghi(ui: &mut egui::Ui, chu: &str) {
    egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 12, bottom: 16 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(chu).font(rh::chu(12.5)).color(rh::CHU_PHU)).wrap());
    });
}

/// Khối nội dung hướng dẫn. Trong chuỗi: `*đậm*`, `~nghiêng~`, `[phím]`, `` `mã` ``.
/// Cột tên của `Bang`: bắt đầu `#` = dòng tiêu đề nhóm; `{s}` `{i}` `{b}` `{.}` `{nghi}` `{xoay}` = huy hiệu nhãn.
/// `Muc("Tiêu đề|chú thích")`: phần sau `|` là chú thích nhỏ.
pub enum Khoi {
    Muc(&'static str),
    Buoc(&'static [&'static str]),
    Bang(&'static [(&'static str, &'static str)]),
    Ghi(&'static str),
    /// Cây thư mục / khối chữ đều nét giữ nguyên xuống dòng và thụt lề.
    Cay(&'static str),
}


const HD_DEM: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Chọn thư mục* chứa PDF (quét cả thư mục con). Tuỳ chọn: *Check DPI*, *Check ký số* (chậm hơn).",
        "Bấm *Đếm*. Bảng hiện từng trang: khổ, hướng, DPI, ký số, cảnh báo. *Dừng* để ngừng giữa chừng.",
        "*Lọc* bằng hàng tab trên bảng (Tất cả, A0–A7) hoặc bấm số *Cảnh báo* · *File lỗi* · *Ký số*. Bấm tên file để mở PDF.",
        "Xong: tự lưu `<thư mục>_dem.txt` và `_dem_chitiet.txt`; popup có *Mở kết quả* · *Copy dữ liệu*.",
    ]),
    Khoi::Muc("Cách quy ra A4"),
    Khoi::Bang(&[
        ("Xếp khổ", "Theo *cạnh dài* của trang, không phụ thuộc dọc/ngang."),
        ("Quy A4", "Σ số trang mỗi khổ × hệ số. Vd 10 A3 + 5 A4 = 10×2 + 5×1 = *25*."),
        ("Sát ngưỡng", "Cạnh dài đã đi ≥ 80 % quãng tới khổ kề bên → nên mở file xem lại."),
    ]),
    Khoi::Muc("Cấu hình › Đếm trang A4"),
    Khoi::Bang(&[
        ("Hệ số quy A4", "A0–A7, mặc định 16 · 8 · 4 · 2 · 1 · 0,5 · 0,25 · 0,125."),
        ("Lớn hơn A0", "Cạnh dài > 1399 mm: ~theo diện tích ÷ A4~ (vd 1500×900 mm ≈ 21,64) hoặc ~hệ số cố định~ ≥ hệ số A0."),
        ("Ranh giới khổ", "Kéo vạch trên thước (mặc định ở giữa 2 khổ, vd A3|A4 = 358,5 mm). Gõ *Thử cạnh dài* để xem trang thuộc khổ nào."),
        ("Lưu · Mặc định", "Áp cho lần Đếm sau (file `.sohoa-sm.cfg` trong thư mục dữ liệu của ứng dụng). Ranh giới khác mặc định được ghi trong `_dem.txt`."),
    ]),
    Khoi::Ghi("*Cấu hình* là trang thay màn đang làm: cột trái chọn chức năng (chấm vàng = còn thay đổi chưa lưu), *Lưu* / *Huỷ thay đổi* / *Khôi phục mặc định* trên tiêu đề, *Quay lại* hoặc [Esc] về màn trước. [Ctrl+M] thu thành cửa sổ nhỏ, [Ctrl+B] thu cột trái; *Dữ liệu ứng dụng* có Xoá cache phân tích và Dọn dữ liệu cũ."),
    Khoi::Muc("Trang chủ › Làm tiếp gần đây"),
    Khoi::Ghi("Trang chủ giữ 5 thư mục / file vừa làm (Đếm, Tách, Mục lục, Bóc tách) kèm tình trạng lúc rời màn — bấm 1 dòng là mở lại đúng chức năng, đúng thư mục (Bóc tách: cả loại tài liệu; Mục lục: cả sheet, dòng tiêu đề, mẫu). Cùng danh sách ở *Tệp tin › Gần đây*. Thư mục đã đổi chỗ → *Chọn lại…*; dấu × cuối dòng bỏ 1 dòng, *Xoá lịch sử* bỏ hết. Danh sách lưu riêng từng máy, không nằm trong gói Xuất phiên."),
];

const HD_TACH: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Chọn thư mục* hồ sơ PDF → *Phân tích*. Lưới hiện ngay, nhãn tự động đến dần trong lúc chạy.",
        "Tab *Hồ sơ*: kiểm tra nhãn, sửa bằng [S] [I] [B] [D]. Chọn trang như Explorer; sắp ~Dung lượng~ để dồn trang index/trắng.",
        "Duyệt hết *Nghi trắng*, *Nghi xoay* và *Nghi cắt* (menu lọc) — bắt buộc trước khi tách; còn trang chưa duyệt thì nút Tách mở hộp dẫn thẳng tới bộ lọc đó. *Nghi cắt* bật sẵn, tắt / đổi cụm từ ở *Cấu hình › Tách văn bản*.",
        "Tab *Văn bản*: xem trước từng văn bản (Lưới · 1 trang · 2 trang); xoay hoặc *Bỏ khỏi văn bản* nếu cần.",
        "*Tách* → `<gốc>_vanban`, giữ nguyên cấu trúc thư mục; mỗi hồ sơ một thư mục chứa `<hồ sơ>.1.pdf`…",
    ]),
    Khoi::Ghi("PDF 2 lớp: *Cấu hình › Tách văn bản › Tạo PDF 2 lớp* (tắt sẵn). Trang scan được đọc chữ tiếng Việt và ghi lớp chữ ẩn khi tách — tìm, chọn, chép được. Ô bật thì app quét nền sau khi phân tích, lưu kết quả để Tách nhanh hơn; thanh đáy hiện *PDF/A: x/y file*. Hộp Xem lớn: nút *PDF/A* hiện khung dòng chữ (cam: do app đọc), con lăn chuột lật trang."),
    Khoi::Ghi("Dung lượng file ra: *Cấu hình › Tách văn bản › Nén ảnh scan*. *Tối ưu không mất* (bật sẵn) mã lại JPEG nhỏ hơn mà điểm ảnh giữ nguyên từng bit. *Tự nhận xám / đen trắng* (tắt sẵn, có mất) đổi trang không màu sang JPEG xám hoặc CCITT G4; trang có dấu đỏ, chữ ký xanh giữ màu. Số điểm ảnh và dpi không đổi."),
    Khoi::Muc("Nhãn trang"),
    Khoi::Bang(&[
        ("{s}Split", "Điểm cắt: văn bản mới bắt đầu từ trang này, trang được giữ. Dùng khi thiếu tờ index."),
        ("{s}Điểm đầu", "Trang đầu của hồ sơ luôn là điểm đầu. [D] (hoặc chuột phải › *Điểm đầu cắt*) dời điểm đầu sang trang khác: mọi trang đứng trước bị bỏ khi tách (hiện mờ, ghi *Bỏ · trước điểm đầu*). Mỗi hồ sơ một điểm đầu; bấm lại [D] để trả về trang 1."),
        ("{i}Index", "Tờ mã vạch phân cách: điểm cắt, bị bỏ khi tách."),
        ("{b}Trắng", "Trang trắng, bìa, chữ thấm mặt sau: bị bỏ khi tách."),
        ("{.}Nội dung", "Trang chưa gắn nhãn."),
    ]),
    Khoi::Muc("Duyệt trang Nghi|chỉ có tác dụng trong bộ lọc tương ứng"),
    Khoi::Bang(&[
        ("{nghi}Nghi trắng", "Chọn nhãn thật: [B] Trắng (mặc định) · [C] Nội dung · [I] Index · [S] Split, rồi [Enter] áp → tự sang trang nghi tiếp. Phóng to 1 trang vẫn duyệt được như vậy."),
        ("{xoay}Nghi xoay", "*1.* [Enter] xoay thử · *2.* sai thì [R] / [Shift+R] xoay tay, [C] về như cũ · *3.* [Enter] đúng rồi, tiếp."),
        ("{s}Nghi cắt", "Trang có chữ đầu văn bản khớp biểu thức trong Cấu hình. Chọn sẵn *Điểm cắt*: [Enter] xác nhận cắt ở đây → sang trang nghi tiếp. [S] hoặc [Cách] đổi qua lại Điểm cắt ↔ Nội dung, [C] Nội dung · [B] Trắng · [I] Index, rồi [Enter] áp. Duyệt cả loạt: [Ctrl+A] rồi [Enter] (cắt hết) hoặc [C] rồi [Enter] (không cắt). Trang đầu hồ sơ và trang ngay sau tờ Index không liệt vào đây vì đã là điểm bắt đầu."),
        ("Biểu thức Nghi cắt", "Ô *Nghi cắt* trong Cấu hình: `;` là hoặc, `+` là và, `{…}` gom nhóm — `{A}+{B; C}` = trang có A **và** có B hoặc C (mỗi nhóm khớp ở dòng nào cũng được). `*` thay phần thay đổi (`Ngày * tháng * năm`), `=` ở đầu = dòng chỉ gồm cụm đó (`=QUYẾT ĐỊNH`). Không phân biệt hoa thường và dấu, đọc lệch tới 1/4 số ký tự vẫn nhận. Đổi biểu thức → gán lại ngay, không phân tích lại."),
    ]),
    Khoi::Muc("Cắt nâng cao"),
    Khoi::Ghi("Ô chip dải trang trên thanh Tách: gõ `3`, `3-4`, `5-last`, `last-2`, `đầu`, `cuối`, rồi Enter. Chip áp cho **mọi hồ sơ** của thư mục; trong từng văn bản chỉ giữ các trang theo chip, đánh số lại liên tục. Chip đỏ là chip sai cú pháp — còn chip lỗi thì không tách. Chip **không lưu**: mở lại hoặc đổi thư mục thì ô chip trống."),
    Khoi::Muc("Xóa ghim theo trang"),
    Khoi::Ghi("Hộp Xem lớn có nhóm **Xóa ghim** (bút bật sẵn): kéo vùng hoặc tô nét để xoá; phạm vi Mọi trang / Lẻ / Chẵn / Trang chọn; thả chuột là áp ngay, [Ctrl+Z] hoàn tác. Khi tách, luồng ảnh scan của trang được sửa thật nên file ra không còn vết cũ. Lớp chữ ẩn (OCR) trong vùng xoá được giữ. Trang chỉ có chữ / vector, ảnh JPEG 2000 hoặc ảnh nội tuyến không xoá được: tách vẫn chạy, cảnh báo ghi vào log. Lần xoá lưu theo hồ sơ, Xuất / Nhập phiên làm việc mang theo."),
    Khoi::Muc("Sắp xếp · Hiển thị"),
    Khoi::Ghi("*Sắp xếp › Lát văn bản* xếp trang theo từng văn bản. *Hiển thị* ẩn trang trắng / index / nội dung để duyệt gọn: chỉ đổi những trang đang thấy, nhãn, thứ tự và kết quả tách không đổi."),
    Khoi::Muc("Phím tắt"),
    Khoi::Bang(&[
        ("#Chọn trang · cả 2 tab", ""),
        ("Chuột", "bấm · [Ctrl] + bấm thêm/bớt · [Shift] + bấm chọn dải · kéo khung"),
        ("Bàn phím", "[←] [→] [↑] [↓] [Home] [End] · [PgUp] [PgDn] 1 vùng nhìn (tab Hồ sơ) · [Ctrl+A] chọn hết · [Esc] bỏ chọn"),
        ("Xem", "[Enter] hoặc bấm đúp: xem lớn · chuột phải: menu thao tác"),
        ("Trong xem lớn", "[←] [→] trang · [Ctrl]+[←] [→] hồ sơ hoặc văn bản · [S] [I] [B] [C] chọn nhãn, [Tab] nhãn kế, [Enter] áp rồi sang trang kế (giá trị đổi thì hiện dấu tích xanh) · [R] xoay · [P] bút Xóa ghim, [ ] đổi cỡ bút · [+] [−] phóng to"),
        ("#Sửa", ""),
        ("Nhãn", "[S] [I] [B] gán / bấm lại để huỷ · [D] đặt Điểm đầu · [C] bỏ nhãn"),
        ("Xoay · xoá", "[R] 90° · [Shift+R] 180° · [Del] xoá khỏi lưới / bỏ khỏi văn bản"),
        ("Đổi thứ tự trang", "Giữ chuột trên trang đã chọn rồi kéo (trong 1 hồ sơ): thả giữa 1 trang = đổi chỗ với trang đó · thả ở khe / mép = chèn vào đó · [Esc] huỷ. Chuột phải › Đảo ngược thứ tự đã chọn. Nhãn, góc xoay đi theo trang; tab Hồ sơ chỉ kéo được ở bộ lọc Tất cả, tab Văn bản kéo được cả sang văn bản khác (thả lên dòng của nó ở cột trái)."),
        ("#Chung", ""),
        ("Hoàn tác", "[Ctrl+Z] hoàn tác · [Ctrl+Y] làm lại — riêng từng nhóm lọc"),
        ("Khác", "[Ctrl+S] lưu nhãn · [Ctrl] + cuộn hoặc nút − / + cỡ ảnh · [PgUp] [PgDn] văn bản trước/sau · [F1] hướng dẫn"),
    ]),
    Khoi::Ghi("Nhãn, góc xoay, thứ tự trang, cờ duyệt và kết quả phân tích lưu trong kho dữ liệu của ứng dụng (Windows `%LOCALAPPDATA%\\sohoa-sm`, macOS `~/Library/Application Support/sohoa-sm`), **theo nội dung từng PDF** — đổi tên / di chuyển thư mục, mở thư mục cha hay con vẫn thấy lại, không phân tích lại; cùng 1 PDF ở nhiều chỗ dùng chung nhãn. Thư mục đầu vào và file PDF gốc không bị sửa. Trước khi Tách, file đã bị thay bản khác không tách theo nhãn cũ. *Phân tích lại* = làm lại từ đầu thật sự: xoá nhãn, góc xoay, thứ tự, cờ duyệt, **mọi lần xoá ghim** (vùng xoá, nét bút), chip Cắt nâng cao và đặt bộ đếm thao tác về 0 (cả các bản chép của cùng PDF). Hộp hỏi lại nêu số thao tác sẽ mất. Mỗi thư mục có bộ đếm thao tác riêng (xoay, xác nhận, xoá trang, gán nhãn, kéo thứ tự, nét bút, vùng xoá; hoàn tác / làm lại không tính); mở lại thư mục làm dở thì hiện giờ phiên cuối + tổng thao tác để *Tiếp tục* hoặc *Phân tích lại từ đầu*."),
    Khoi::Ghi("*Làm tiếp trên máy khác*: *Tệp tin › Xuất phiên làm việc…* đóng gói nhãn, góc xoay, cache phân tích và kết quả bóc tách của thư mục đang mở thành `<tên>.sohoa-sm.zip` (không có khoá API, license, cấu hình). Ở máy kia mở thư mục chứa các PDF đó (cấp nào, tên gì cũng được — khớp theo nội dung file) rồi *Nhập phiên làm việc…*: mỗi hồ sơ giữ bản sửa sau cùng — nên chia hồ sơ cho từng người, không đổi ngưỡng / Phân tích lại giữa chừng, để đồng hồ máy đúng giờ."),
];

const HD_MUC_LUC: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Chọn* file biên mục Excel (.xlsx .xlsb .xls) hoặc CSV; chọn *Sheet* và *Dòng tiêu đề* (số dòng như Excel hiển thị); nút xổ cuối dòng hiện 10 dòng đầu sheet, dòng tô nền là dòng tiêu đề (dữ liệu lấy từ dòng sau). Mỗi văn bản một dòng, các dòng cùng hồ sơ nằm liền nhau.",
        "Chọn *Mẫu mục lục* (chưa chọn thì chưa ghép được): 4 mẫu có sẵn hoặc *Chọn* mẫu DOCX riêng của đơn vị (biến viết dạng `{ten_bien}`).",
        "Tab *Mẫu*: biến tự khớp với cột cùng tên; bấm ô *Lấy từ* để chọn cột khác hoặc gõ giá trị cố định rồi [Enter]. *Nhóm theo* (chân sidebar) = cột tách hồ sơ.",
        "Tab *Kết quả*: xem trước mục lục từng hồ sơ; dấu *!* = hồ sơ có ô trống ở cột đã ghép.",
        "*Sinh mục lục* → mỗi hồ sơ một file DOCX, tên theo mẫu ở Cấu hình (mặc định `MLHS_{so_ho_so}`).",
    ]),
    Khoi::Muc("Màu biến"),
    Khoi::Bang(&[
        ("Thông tin hồ sơ", "Biến in một lần (tiêu đề, số hồ sơ…): lấy ở dòng đầu của hồ sơ."),
        ("Bảng văn bản", "Biến trong hàng mẫu của bảng: mỗi văn bản (mỗi dòng Excel) thêm một hàng."),
        ("Tự động", "`{trang_so}` `{tong_so_trang}`: Word tự tính khi in, không cần ghép."),
        ("Chưa ghép", "Giữ nguyên `{bien}` trong file kết quả. Rê chuột lên dòng biến để thấy vị trí trên trang mẫu."),
    ]),
    Khoi::Ghi("File kết quả mặc định nằm trong `muc_luc/<tên file biên mục>` của thư mục dữ liệu ứng dụng — mở bằng *Mở thư mục* trong popup kết quả, hoặc đặt thư mục khác ở *Cấu hình › Sinh mục lục*. Trang xem trước là bản mô phỏng (chữ + bảng); xuất PDF có ở bản sau."),
];

const HD_BOC_TACH: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Nguồn văn bản*: bấm *Chọn* thư mục PDF (gồm cả thư mục con); thư mục Google Drive for Desktop, ổ mạng chọn như thư mục trên máy.",
        "*Mô hình đọc*: chọn mô hình đã khai ở *Cấu hình › Bóc tách* (máy chủ nội bộ vLLM / Ollama / LM Studio, Gemini (Vertex AI hoặc AI Studio), Claude, GPT, OpenRouter — dịch vụ đám mây chỉ cần dán khoá API); *Kiểm tra* để thử kết nối.",
        "*Loại tài liệu*: Văn bản hành chính, Hồ sơ đất đai, Hợp đồng hoặc loại riêng. Tab *Trường dữ liệu*: xem các trường, *Câu lệnh* gửi mô hình; bút chì (hoặc bấm đúp 1 dòng) để sửa tên cột, mô tả, chuẩn hoá, thứ tự.",
        "*Thử đọc* file đang xem để kiểm tra kết quả — không trừ lượt chạy.",
        "*Bắt đầu*: đọc mọi file; tab *Kết quả bóc* hiện từng file, sửa tay ô sai rồi *Lưu*. Mở lại thư mục làm dở: *Tiếp tục (n)* chỉ đọc n file chưa có kết quả; *Chạy lại tất cả* đọc lại cả thư mục (hỏi xác nhận, ghi đè cả giá trị sửa tay). Lọc (ô tìm: tên file, `lỗi`, `5/6`…) rồi *Chạy lại (n)* để đọc lại các file đang hiện.",
    ]),
    Khoi::Muc("Kết quả"),
    Khoi::Bang(&[
        ("Excel", "`<tên thư mục>_boc_tach.xlsx` cạnh thư mục nguồn (hoặc thư mục đặt ở Cấu hình): mỗi file 1 dòng, nạp thẳng vào Sinh mục lục làm file biên mục."),
        ("Google Sheet", "Bật ô *Google Sheet*: tab trên Sheet là bản sao kết quả như file Excel (khoá service account hoặc Apps Script, khai ở Cấu hình). Có thay đổi (đọc xong file, Lưu, ReOCR) thì tự ghi lại cả tab, tối đa 1 lần mỗi phút; tab để trống = tên thư mục nguồn. Mất mạng thì tự thử lại."),
        ("Sao lưu", "Kết quả bóc tách (cả phần sửa tay) được gửi về trạm Sao Mai để sao lưu và nâng chất lượng bóc tách — mỗi máy 1 thư mục theo mã máy, mỗi thư mục nguồn 1 file; cùng nhịp tối đa 1 lần mỗi phút, không phụ thuộc ô Google Sheet."),
        ("Lượt chạy", "Mỗi lần *Bắt đầu* / *Tiếp tục* / *Chạy lại* có ít nhất 1 file đọc được = 1 lượt; *Thử đọc* không tính. Đóng app khi đang bóc tách thì app hỏi trước — file đang đọc dở sẽ mất."),
    ]),
    Khoi::Ghi("Mỗi trang cần đọc được gửi tới mô hình đọc đã chọn: máy chủ nội bộ thì ảnh không ra khỏi mạng đơn vị; dịch vụ đám mây (Gemini, Claude, GPT, OpenRouter) thì ảnh gửi tới máy chủ của hãng — không dùng cho tài liệu mật. Khoá API lưu mã hoá trên máy."),
];

const HD_XOA_GHIM: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Chọn thư mục* (hoặc kéo thả thư mục / PDF vào cửa sổ) chứa PDF scan; thư mục kết quả `*_xoaghim` bên trong bị bỏ qua.",
        "*Có sẵn*: bật góc / cạnh có vết ghim, kẹp, bóng mép. Bấm vào khung vùng trên ảnh *Gốc* để chọn rồi chỉnh kích thước, *ngưỡng* (nhỏ = xoá nhiều hơn); kéo cạnh phía trong để đổi cỡ.",
        "*Vẽ vùng* (phím [V]): kéo trên ảnh Gốc. Loại: *Xoá*; *Bảo vệ* (không xoá gì trong vùng — chữ, dấu sát ghim); *Xoá vô đối* (xoá cả trong vùng bảo vệ). Phạm vi: *Chung thư mục*, *Riêng file*, *Riêng trang*; áp mọi trang / lẻ / chẵn. Kéo thân / cạnh vùng vẽ để di chuyển / đổi cỡ.",
        "*Bút lông* (phím [P], nút ngay sau *+*): tô tự do trên ảnh Gốc; mặc định phủ đặc màu giấy (trắng khi bật *Nền trắng*), mức xoá chỉnh được như vùng *Xoá* (tránh vùng Bảo vệ, khối AI, nét đen). Cạnh nút: thanh độ to (hoặc [[] []]) — kéo thì hiện đầu bút đúng cỡ — và loại đầu bút *Tròn* (nét đều) hoặc *Chổi lông dày* (bản to, mép tua sợi). Mở Xóa ghim là bút bật sẵn (phạm vi *Trang chọn*). Mỗi nét là 1 vùng (*Nét 1*, *Nét 2*…): phím [P] thôi tô rồi thao tác như vùng vẽ — bấm / quét / [Ctrl+A] để chọn, kéo thân để dời, kéo tay nắm để co giãn, [Delete] xoá; *Xoá vẽ* bỏ cả nét.",
        "*Chọn* (phím [C]) · [Delete] xoá vùng chọn · [Ctrl+Z] hoàn tác · [[] []] đổi file · [PageUp] [PageDown] đổi trang · [Ctrl] + cuộn chuột hoặc [+] [-] [=] phóng.",
        "Ảnh *Kết quả* là đúng ảnh sẽ ghi vào file (cùng độ phân giải, cùng cách xoá) — chỉ khác ở bước nén JPEG.",
    ]),
    Khoi::Muc("Lưu ý"),
    Khoi::Bang(&[
        ("Lưu vùng", "Tự lưu trên máy: vùng chung theo thư mục (đổi tên thư mục thì phải chọn lại vùng chung), vùng riêng theo nội dung từng PDF (đổi tên / di chuyển file vẫn còn). Mang sang máy khác bằng *Xuất / Nhập phiên làm việc*."),
        ("Thứ tự", "Nên *Xóa ghim trước* rồi mới gắn nhãn ở Tách: file kết quả là file mới, nhãn Tách gắn trên file gốc không theo sang."),
        ("Kết quả", "Ghi vào thư mục `<tên nguồn>_xoaghim` cạnh nguồn, giữ thư mục con và tên file; file gốc không bị sửa. Chạy lại cùng thư mục thì ghi đè kết quả cũ."),
        ("PDF 2 lớp", "Lớp chữ OCR được giữ: trang vẽ lại để xoá ghim / nghiêng vẫn mang lớp chữ ẩn của trang gốc, đặt theo đúng xoay / nghiêng / cắt — tìm, chọn, chép chữ được như bản gốc (chữ nằm trong vùng xoá vẫn còn trong lớp chữ). Chỉ trang bị bỏ (Trắng) mới mất chữ."),
        ("Bảo mật", "Xóa ghim chỉ tô lại vùng ảnh có vết — không phải công cụ che thông tin."),
    ]),
];

const HD_KY_SO: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Mở thư mục* (hoặc kéo thả thư mục / PDF vào cửa sổ). Thư mục con được ký luôn. Bỏ tick file không muốn ký.",
        "Cắm *USB token*, chọn *chứng thư* ở cột phải (bấm *Làm mới* nếu chưa thấy). Chứng thư hết hạn hoặc không dùng được hiện mờ kèm lý do.",
        "Chỉnh *Hiển thị chữ ký* (kiểu, lý do, nơi ký, ảnh / logo), rồi bấm *Ký số*. Nhập mã PIN một lần cho cả lô; bật *Nhớ mã PIN* nếu máy này chỉ mình bạn dùng.",
        "Mỗi file được lấy dấu thời gian của máy chủ Ban Cơ yếu rồi tự kiểm lại chữ ký; file không đạt không được ghi ra. Token chỉ ký một file một lúc — đừng rút token khi đang ký.",
    ]),
    Khoi::Muc("Lưu ý"),
    Khoi::Bang(&[
        ("Kết quả", "Mặc định ghi cạnh file gốc với hậu tố `_signed` (`a.pdf` thành `a_signed.pdf`), file gốc không bị sửa; ký xong file mới hiện luôn trong danh sách. Chọn *Ghi đè* ở ô *Ghi ra* thì thay chính file gốc. Chọn *Thư mục…* thì chọn một thư mục lưu: app tạo `<tên thư mục gốc>_signed` trong đó, giữ nguyên cấu trúc thư mục con và tên file; bấm chữ *path* cạnh ô để mở thư mục đang lưu. Mỗi lần ký có ít nhất một file ra tính 1 lượt; *Ký lại file lỗi* không tính thêm."),
        ("Mã PIN", "Chỉ lưu khi bật *Nhớ mã PIN*, trong kho bảo mật của hệ điều hành, gắn với từng chứng thư. PIN sai thì PIN đã lưu bị xoá và app không tự thử lại. *Xoá PIN đã lưu* xoá hết."),
        ("Rút token", "Rút token giữa lô thì lô tạm dừng, file đang ký dở không bị ghi. Cắm lại token rồi bấm *Ký tiếp* để ký các file còn lại."),
        ("Dấu thời gian", "Máy chủ dấu thời gian không trả lời thì app hỏi có ký không dấu thời gian; mặc định không ký. Đổi máy chủ ở Cấu hình › Ký số."),
        ("Font", "Chữ trong khung chữ ký dùng Times New Roman của máy; thiếu font thì không ký được."),
    ]),
];

const HD_DONG_GOI: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "Chuẩn bị thư mục: mỗi văn bản một file PDF đặt tên đúng *Mã định danh tài liệu* (vd `H49.64.33.2001.160.1.pdf`), kèm file Excel biên mục ở cùng thư mục (hoặc thư mục cha). Chưa có file biên mục thì bấm *Tải file mẫu*.",
        "*Mở thư mục* (hoặc kéo thả vào cửa sổ): app tự đọc Excel, ghép PDF với dòng *Văn bản* và hồ sơ theo mã, kiểm số trang, PDF/A, chữ ký số. Hồ sơ hiện chấm xanh (Đạt), vàng (Cảnh báo) hoặc đỏ (Lỗi) — bấm vào để xem chi tiết.",
        "Sửa lỗi trong Excel / tên file rồi bấm *Kiểm tra lại*. Hồ sơ có lỗi (kể cả thiếu văn bản so với Excel hoặc lệch tổng số văn bản) không được đóng; hồ sơ chỉ có cảnh báo được đóng khi bật *Đóng cả hồ sơ có cảnh báo*.",
        "Nhập *Mã phông* và *Người đóng gói* ở cột phải, chọn cách đặt tên ZIP, bỏ tick hồ sơ chưa muốn đóng, rồi bấm *Đóng gói SIP*.",
    ]),
    Khoi::Muc("Cây thư mục đầu vào|ví dụ một lô 2 hồ sơ"),
    Khoi::Cay(
        r"Lo_nop_2024/                       ← thư mục bấm Mở thư mục
├── bien_muc.xlsx                   ← Excel biên mục: sheet Hồ sơ + sheet Văn bản
├── HS 160/                         ← 1 hồ sơ (tên thư mục tuỳ ý)
│   ├── H49.2001.160.1.pdf          ← Mã định danh văn bản = Mã hồ sơ + . + số thứ tự
│   ├── H49.2001.160.2.pdf
│   └── H49.2001.160.3.pdf
└── HS 161/
    ├── bien_muc.xlsx               ← (tuỳ chọn) Excel riêng, dùng trước file ở thư mục cha
    ├── H49.2001.161.1.pdf
    └── H49.2001.161.2.pdf",
    ),
    Khoi::Bang(&[
        ("Ghép hồ sơ", "PDF thuộc hồ sơ có *Mã hồ sơ* dài nhất mà tên file bằng mã đó hoặc bắt đầu bằng `mã.` — `H49.2001.160.2.pdf` → hồ sơ `H49.2001.160`. Thư mục con đặt tên gì cũng được."),
        ("Excel tương ứng", "Sheet *Hồ sơ*: 1 dòng `H49.2001.160`, *Tổng số tài liệu trong hồ sơ* = 3. Sheet *Văn bản*: 3 dòng, *Mã định danh* `H49.2001.160.1` … `.3`, *Mã lưu trữ* `H49.2001.160.0000001` … `.0000003`."),
        ("Tài liệu rời lẻ", "Cùng cách xếp; sheet cấp gói là *Tài liệu rời lẻ*, mỗi dòng một gói `SIP_tailieu`."),
    ]),
    Khoi::Muc("Cây kết quả|mỗi hồ sơ một gói ZIP"),
    Khoi::Cay(
        r"Lo_nop_2024_SIP/
├── H49.2001.160.zip
│   └── uuid-…/
│       ├── METS.xml
│       ├── metadata/descriptive/EAD.xml
│       ├── schemas/                ← 8 file .xsd
│       └── representations/rep1/
│           ├── METS.xml
│           ├── metadata/descriptive/EAD_DOC_H49.2001.160.1.xml …
│           └── data/H49.2001.160.1.pdf …
├── H49.2001.161.zip
└── bao_cao_dong_goi_….xlsx",
    ),
    Khoi::Muc("File Excel biên mục"),
    Khoi::Bang(&[
        ("Sheet cấp gói", "*Hồ sơ* (gói `SIP_hoso`, 18 trường) hoặc *Tài liệu rời lẻ* (gói `SIP_tailieu`, 5 trường). Mỗi dòng là một gói."),
        ("Sheet Văn bản", "21 trường `EAD_doc`, mỗi dòng một văn bản; *Mã định danh* trùng tên file PDF. *Mã lưu trữ* = mã hồ sơ + `.` + số thứ tự 7 chữ số."),
        ("Tên cột", "Dòng 1. Khớp gần đúng, không phân biệt dấu / hoa thường, bỏ qua phần trong ngoặc — `Thời hạn bảo quản (mã)` vẫn nhận."),
        ("Giá trị", "Mã gõ `01` hoặc `01: Vĩnh viễn` (hoặc chỉ tên); ngôn ngữ nhiều mã cách dấu phẩy; ngày `DD/MM/YYYY`; số chỉ gồm chữ số; đúng / sai là `1` / `0`."),
    ]),
    Khoi::Muc("Kết quả"),
    Khoi::Bang(&[
        ("Gói ZIP", "Ghi vào `<tên nguồn>_SIP` cạnh nguồn (đổi ở ô *Ghi ra*), không bao giờ ghi đè gói có sẵn. Trong gói: `METS.xml`, `metadata/descriptive/EAD.xml`, `schemas/`, `representations/rep1/` (METS, EAD_DOC từng văn bản, PDF trong `data/`)."),
        ("Toàn vẹn", "Mọi file trong gói có mã SHA-256 trong METS; báo cáo Excel `bao_cao_dong_goi_*.xlsx` ghi thêm SHA-256 của cả file ZIP để đối chiếu khi nộp."),
        ("Dừng", "Bấm *Dừng* thì gói đang ghi dở bị huỷ (không để lại file hỏng); các gói đã xong vẫn giữ."),
    ]),
];

const HD_SCAN_CANON: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "Chọn *Máy scan* (bấm *Cập nhật* nếu vừa cắm máy), chỉnh *Tùy chỉnh* (độ phân giải, chất lượng JPEG, 2 mặt, Màu / Đen trắng) và chọn nơi *Lưu vào*; *Kiểm tra kết nối* / *Kiểm tra nơi lưu* để thử trước. Đặt giấy vào khay nạp, chỉnh thanh dẫn giấy.",
        "Bấm *Quét*: trang hiện dần khi máy nạp. Trang trắng của mặt sau không bị bỏ ngầm — trang chắc chắn trắng được loại, trang *nghi trắng* chờ bạn xem.",
        "Vào tab *Nghi trắng*: gán nhãn *Giữ* hoặc *Bỏ* cho từng trang rồi xác nhận. Trang chỉ có số trang thường rơi vào nhóm này.",
        "Bấm *Lưu*: mỗi lần nạp giấy ra một file PDF trong thư mục đích, không ghi đè file có sẵn. Có thể chuyển thẳng sang *Bóc tách* nếu đã cấu hình mô hình.",
    ]),
    Khoi::Muc("Lưu ý"),
    Khoi::Bang(&[
        ("Cài đặt", "Windows: cài trình điều khiển Canon (CaptureOnTouch) và TWAIN DSM. macOS dùng SANE: `brew install sane-backends`."),
        ("Kết quả", "Chỉ xuất PDF. Mỗi file PDF tính 1 lượt, dùng chung hạn mức với các chức năng khác."),
        ("Lưu lên máy chủ", "MinIO (mạng LAN), Amazon S3, Google Cloud Storage: PDF ghi ở máy trước rồi tải lên; lỗi thì bản trên máy vẫn còn và có nút *Thử lại tải lên*. Khoá truy cập nhập ở Cấu hình › Scan Canon, lưu mã hoá trong thư mục dữ liệu của app, gắn với máy này."),
        ("Lô chưa lưu", "Đóng app hoặc đổi chức năng khi còn lô chưa lưu thì app hỏi; lô tạm được khôi phục ở lần mở sau."),
        ("Nạp chồng, kẹt giấy", "Máy báo nạp chồng hoặc kẹt giấy thì lô tạm dừng, các trang đã quét được giữ lại. Gỡ giấy rồi quét tiếp phần còn lại."),
        ("Ngưỡng trắng", "Chỉnh ở Cấu hình › Scan Canon; mặc định theo giấy A4 thường, hãy thử trên vài tờ của bạn."),
    ]),
];

const CO_CHU: f32 = 13.5;
/// line-height 1.6 của prototype.
const CAO_DONG: f32 = CO_CHU * 1.6;


/// Huy hiệu nhãn 18×18 trước tên dòng bảng (S / I / B / · / Nghi trắng / Nghi xoay).
fn huy_hieu(ui: &mut egui::Ui, ma: &str) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(chu_de::khung(18.0)), egui::Sense::hover());
    let p = ui.painter();
    let o = r.shrink(0.5);
    let duong = |p: &egui::Painter, mau: Color32, nen: Color32| {
        p.rect_filled(o, 3.0, nen);
        let canh = [o.left_top(), o.right_top(), o.right_bottom(), o.left_bottom(), o.left_top()];
        p.extend(egui::Shape::dashed_line(&canh, Stroke::new(1.0, mau), 3.0, 2.0));
    };
    let chu = |p: &egui::Painter, s: &str, mau: Color32| {
        p.text(r.center(), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(chu_de::co(11.0)), mau);
    };
    match ma {
        "s" => {
            p.rect(o, 3.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xE0, 0x7A, 0x00)), egui::StrokeKind::Inside);
            chu(p, "S", Color32::from_rgb(0xB8, 0x5F, 0x00));
        }
        "i" => {
            p.rect(r, 3.0, Color32::WHITE, Stroke::new(2.0, crate::giao_dien::chu_de::XANH_COBALT), egui::StrokeKind::Inside);
            chu(p, "I", crate::giao_dien::chu_de::XANH_COBALT);
        }
        "b" => {
            duong(p, Color32::from_gray(0x8A), Color32::from_rgb(0xE6, 0xF0, 0xF8));
            chu(p, "B", CHU);
        }
        "nghi" => {
            duong(p, Color32::from_rgb(0xD9, 0xA4, 0x00), Color32::from_rgb(0xFF, 0xFC, 0xEB));
            chu(p, "?", Color32::from_rgb(0x9A, 0x74, 0x00));
        }
        "xoay" => {
            duong(p, Color32::from_rgb(0xC2, 0x5E, 0x00), Color32::from_rgb(0xFF, 0xF6, 0xEC));
            crate::giao_dien::bieu_tuong::ve(p, Rect::from_center_size(r.center(), egui::vec2(11.0, 11.0)), crate::giao_dien::bieu_tuong::BieuTuong::XoayPhai, Color32::from_rgb(0xB8, 0x5F, 0x00));
        }
        _ => {
            p.rect(o, 3.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(0xBD)), egui::StrokeKind::Inside);
            chu(p, "·", CHU);
        }
    }
}

pub fn ve_khoi(ui: &mut egui::Ui, khoi: &[Khoi]) {
    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
    let mut i = 0;
    while i < khoi.len() {
        match &khoi[i] {
            Khoi::Muc(t) => {
                ui.add_space(if i == 0 { 4.0 } else { 20.0 });
                let (ten, phu) = t.split_once('|').unwrap_or((t, ""));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ten).font(rh::dam(16.0)).color(rh::CHU));
                    if !phu.is_empty() {
                        ui.add_space(10.0);
                        ui.label(RichText::new(phu).font(rh::chu(12.5)).color(rh::CHU_PHU));
                    }
                });
                ui.add_space(10.0);
            }
            Khoi::Buoc(ds) => {
                for (k, b) in ds.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 12.0, rh::CHU);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (k + 1).to_string(), rh::dam(12.5), Color32::WHITE);
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.add_space(1.0);
                            ve_doan(ui, b, CO_CHU, CHU);
                        });
                    });
                    ui.add_space(10.0);
                }
            }
            Khoi::Bang(dong) => ve_bang(ui, dong),
            Khoi::Cay(t) => {
                egui::Frame::new().fill(rh::XAM).corner_radius(12).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(*t).font(egui::FontId::monospace(chu_de::co(12.5))).color(rh::CHU)).extend());
                });
            }
            Khoi::Ghi(t) => {
                ui.add_space(12.0);
                let khung = egui::Frame::new().fill(rh::XAM).corner_radius(12).inner_margin(Margin { left: 17, right: 14, top: 12, bottom: 12 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ve_doan(ui, t, 13.0, rh::CHU_VUA);
                });
                let r = khung.response.rect;
                ui.painter().rect_filled(Rect::from_min_size(r.min + egui::vec2(0.0, 8.0), egui::vec2(3.0, r.height() - 16.0)), 1.5, rh::XANH);
            }
        }
        i += 1;
    }
}

/// Bảng viền bo 12: tên đậm 150 | mô tả; dòng `#…` = tên nhóm trên nền xám.
fn ve_bang(ui: &mut egui::Ui, dong: &[(&str, &str)]) {
    egui::Frame::new().stroke(Stroke::new(1.0, rh::VIEN_NHAT)).corner_radius(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (i, (ten, mo_ta)) in dong.iter().enumerate() {
            if i > 0 {
                kh::ke_ngang(ui, rh::VIEN_NHAT);
            }
            if let Some(nhom) = ten.strip_prefix('#') {
                let goc = if i == 0 { egui::CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 } } else { egui::CornerRadius::ZERO };
                egui::Frame::new().fill(rh::XAM).corner_radius(goc).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(nhom.to_uppercase()).font(rh::dam(11.5)).color(rh::CHU_VUA));
                });
                continue;
            }
            egui::Frame::new().inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(chu_de::khung(150.0), chu_de::co(CAO_DONG)), egui::Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(chu_de::khung(150.0));
                        let ten = match ten.strip_prefix('{').and_then(|s| s.split_once('}')) {
                            Some((ma, con)) => {
                                huy_hieu(ui, ma);
                                ui.add_space(8.0);
                                con
                            }
                            None => ten,
                        };
                        ui.label(RichText::new(ten).font(rh::dam(13.5)).color(rh::CHU));
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| ve_doan(ui, mo_ta, CO_CHU, rh::CHU_VUA));
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::giao_dien::doan_van::{tach_doan, KieuDoan};

    #[test]
    fn so_sanh_phien_ban() {
        assert_eq!(so_phien_ban("v0.3.0", "0.2.3"), Ordering::Greater);
        assert_eq!(so_phien_ban("0.2.3", "v0.2.3"), Ordering::Equal);
        assert_eq!(so_phien_ban("v0.2.10", "0.2.9"), Ordering::Greater);
        assert_eq!(so_phien_ban("v1.0", "1.0.1"), Ordering::Less);
    }

    #[test]
    fn doc_tag_tu_json_phat_hanh() {
        assert_eq!(doc_tag(r#"{"url":"x","tag_name": "v0.3.0","name":"y"}"#).as_deref(), Some("v0.3.0"));
        assert_eq!(doc_tag(r#"{"message":"Not Found"}"#), None);
    }

    #[test]
    fn tach_doan_dam_va_phim() {
        use KieuDoan::*;
        assert_eq!(
            tach_doan("bấm [Enter] để *xem* ~lớn~ `<gốc>_vanban`"),
            [("bấm ".into(), Thuong), ("Enter".into(), Phim), (" để ".into(), Thuong), ("xem".into(), Dam), (" ".into(), Thuong), ("lớn".into(), Nghieng), (" ".into(), Thuong), ("<gốc>_vanban".into(), Ma)]
        );
    }
}
