//! Menu Trợ giúp: Kiểm tra cập nhật (GitHub Releases), Hướng dẫn sử dụng (F1, 2 tab), Thông tin.

use std::cmp::Ordering;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Stroke};

use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_PHU, XANH_LA};
use crate::giao_dien::doan_van::ve_doan;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::logo_sao_mai::WEBSITE;

const API_PHAT_HANH: &str = "https://api.github.com/repos/quangtv1/dema4/releases/latest";
pub const TRANG_TAI: &str = "https://github.com/quangtv1/dema4/releases/latest";
pub const PHIEN_BAN: &str = env!("CARGO_PKG_VERSION");

const RONG: f32 = 560.0;
/// Popup gọn (Cập nhật, Thông tin).
const RONG_GON: f32 = 340.0;
const CAO_THAN: f32 = 430.0;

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

    /// Vẽ hộp; trả true khi đóng.
    pub fn ve(&mut self, ctx: &egui::Context) -> bool {
        let mut dong = false;
        let ph = match self {
            HopTroGiup::CapNhat { nhan, kq, tu_kiem } => {
                if kq.is_none() {
                    *kq = nhan.try_recv().ok();
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                let (moi_nhat, co_moi) = match kq {
                    None => ("đang kiểm tra…".to_string(), false),
                    Some(Err(_)) => ("không kiểm tra được (mất mạng hoặc GitHub không trả lời)".to_string(), false),
                    Some(Ok(tag)) => {
                        let moi = so_phien_ban(tag, PHIEN_BAN) == Ordering::Greater;
                        (format!("{}{}", tag.trim_start_matches('v'), if moi { " — có bản mới" } else { " — đang dùng bản mới nhất" }), moi)
                    }
                };
                kh::hop(ctx, "hop_tro_giup", RONG_GON, "Kiểm tra cập nhật", |ui| {
                    kh::bang_gon(ui, &[("Đang dùng", PHIEN_BAN, true, 12.0), ("Mới nhất", &moi_nhat, true, 12.0)]);
                    egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 6 }).show(ui, |ui| {
                        kh::o_tick(ui, tu_kiem, "Tự kiểm tra bản mới khi mở app");
                    });
                    kh::ghi_gon(ui, "Có bản mới thì app báo ở hộp này; việc tải và cài vẫn do bạn bấm. Chỉ hỏi trang phát hành của sohoa-sm (GitHub), không gửi dữ liệu nào khác.", CHU_PHU);
                    kh::chan(ui, |ui| {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(kh::nut_chan("Đóng")).clicked() {
                                dong = true;
                            }
                            if ui.add_enabled(co_moi, kh::nut_chan_mau("Tải bản mới", XANH_LA)).clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(TRANG_TAI));
                            }
                        });
                    });
                })
            }
            HopTroGiup::HuongDan(tab) => kh::hop(ctx, "hop_tro_giup", RONG, "Hướng dẫn sử dụng", |ui| {
                kh::hang_tab(ui, &[(TabHuongDan::Dem, "Đếm trang A4"), (TabHuongDan::Tach, "Tách văn bản"), (TabHuongDan::MucLuc, "Sinh mục lục"), (TabHuongDan::BocTach, "Bóc tách dữ liệu"), (TabHuongDan::XoaGhim, "Xóa ghim"), (TabHuongDan::KySo, "Ký số"), (TabHuongDan::DongGoi, "Đóng gói SIP"), (TabHuongDan::ScanCanon, "Scan Canon")], tab);
                kh::than(ui, "than_huong_dan", CAO_THAN, Margin { left: 22, right: 22, top: 4, bottom: 16 }, |ui| {
                    ve_khoi(
                        ui,
                        match tab {
                            TabHuongDan::Dem => HD_DEM,
                            TabHuongDan::Tach => HD_TACH,
                            TabHuongDan::MucLuc => HD_MUC_LUC,
                            TabHuongDan::BocTach => HD_BOC_TACH,
                            TabHuongDan::XoaGhim => HD_XOA_GHIM,
                            TabHuongDan::ScanCanon => HD_SCAN_CANON,
                            TabHuongDan::KySo => HD_KY_SO,
                            TabHuongDan::DongGoi => HD_DONG_GOI,
                        },
                    );
                });
                kh::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(kh::nut_chan("Đóng")).clicked() {
                            dong = true;
                        }
                    });
                });
            }),
            HopTroGiup::ThongTin => kh::hop(ctx, "hop_tro_giup", RONG_GON, "Thông tin", |ui| {
                // Logo đơn vị (bỏ slogan) ở đầu hộp
                egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 16, bottom: 0 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        let (o, _) = ui.allocate_exact_size(crate::giao_dien::logo_sao_mai::kich(150.0), egui::Sense::hover());
                        crate::giao_dien::logo_sao_mai::ve_tinh(ui.painter(), o);
                    });
                });
                kh::bang_gon(
                    ui,
                    &[
                        ("Ứng dụng", "sohoa-sm", true, 12.0),
                        ("Phiên bản", PHIEN_BAN, true, 12.0),
                        ("Mã máy", &crate::chung::license::ma_may(), true, 12.0),
                        ("Chức năng", "Đếm trang A4 · Tách văn bản PDF", false, 12.0),
                        ("Đơn vị", "Giải pháp số Sao Mai", false, 12.0),
                        ("Website", WEBSITE, false, 12.0),
                        ("Thư viện", "MuPDF (AGPL) · zxing-cpp (Apache 2.0) · ONNX Runtime (MIT) · mô hình PP-LCNet_x1_0_doc_ori (Apache 2.0) · egui", false, 11.5),
                    ],
                );
                kh::ghi_gon(ui, "Ứng dụng gửi thống kê đếm/tách (tên máy, thư mục, số liệu) về nhóm quản lý.", CHU_PHU);
                kh::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(kh::nut_chan("Đóng")).clicked() {
                            dong = true;
                        }
                    });
                });
            }),
        };
        dong || ph.should_close()
    }
}

/// Khối nội dung hướng dẫn. Trong chuỗi: `*đậm*`, `~nghiêng~`, `[phím]`, `` `mã` ``.
/// Cột tên của `Bang`: bắt đầu `#` = dòng tiêu đề nhóm; `{s}` `{i}` `{b}` `{.}` `{nghi}` `{xoay}` = huy hiệu nhãn.
/// `Muc("Tiêu đề|chú thích")`: phần sau `|` là chú thích nhỏ.
pub enum Khoi {
    Muc(&'static str),
    Buoc(&'static [&'static str]),
    Bang(&'static [(&'static str, &'static str)]),
    Ghi(&'static str),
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
    Khoi::Ghi("*Cấu hình* là trang thay màn đang làm: sidebar trái chọn chức năng (chấm cam = còn thay đổi chưa lưu), *Lưu* / *Huỷ thay đổi* / *Khôi phục mặc định* trên tiêu đề, *Quay lại* hoặc [Esc] về màn trước. [Ctrl+M] thu thành cửa sổ nhỏ, [Ctrl+B] thu sidebar; *Dữ liệu ứng dụng* có Xoá cache phân tích và Dọn dữ liệu cũ."),
    Khoi::Muc("Trang chủ › Làm tiếp gần đây"),
    Khoi::Ghi("Trang chủ giữ 5 thư mục / file vừa làm (Đếm, Tách, Mục lục, Bóc tách) kèm tình trạng lúc rời màn — bấm 1 dòng là mở lại đúng chức năng, đúng thư mục (Bóc tách: cả loại tài liệu; Mục lục: cả sheet, dòng tiêu đề, mẫu). Cùng danh sách ở *Tệp tin › Gần đây*. Thư mục đã đổi chỗ → *Chọn lại…*; dấu × cuối dòng bỏ 1 dòng, *Xoá lịch sử* bỏ hết. Danh sách lưu riêng từng máy, không nằm trong gói Xuất phiên."),
];

const HD_TACH: &[Khoi] = &[
    Khoi::Muc("Các bước"),
    Khoi::Buoc(&[
        "*Chọn thư mục* hồ sơ PDF → *Phân tích*. Lưới hiện ngay, nhãn tự động đến dần trong lúc chạy.",
        "Tab *Hồ sơ*: kiểm tra nhãn, sửa bằng [S] [I] [B]. Chọn trang như Explorer; sắp ~Dung lượng~ để dồn trang index/trắng.",
        "Duyệt hết *Nghi trắng* và *Nghi xoay* (menu lọc) — bắt buộc trước khi tách.",
        "Tab *Văn bản*: xem trước từng văn bản (Lưới · 1 trang · 2 trang); xoay hoặc *Bỏ khỏi văn bản* nếu cần.",
        "*Tách* → `<gốc>_vanban`, giữ nguyên cấu trúc thư mục; mỗi hồ sơ một thư mục chứa `<hồ sơ>.1.pdf`…",
    ]),
    Khoi::Muc("Nhãn trang"),
    Khoi::Bang(&[
        ("{s}Split", "Văn bản mới bắt đầu từ trang này, trang được giữ. Dùng khi thiếu tờ index."),
        ("{i}Index", "Tờ mã vạch phân cách: điểm cắt, bị bỏ khi tách."),
        ("{b}Trắng", "Trang trắng, bìa, chữ thấm mặt sau: bị bỏ khi tách."),
        ("{.}Nội dung", "Trang chưa gắn nhãn."),
    ]),
    Khoi::Muc("Duyệt trang Nghi|chỉ có tác dụng trong bộ lọc tương ứng"),
    Khoi::Bang(&[
        ("{nghi}Nghi trắng", "Chọn nhãn thật: [B] Trắng (mặc định) · [C] Nội dung · [I] Index · [S] Split, rồi [Enter] áp → tự sang trang nghi tiếp. Phóng to 1 trang vẫn duyệt được như vậy."),
        ("{xoay}Nghi xoay", "*1.* [Enter] xoay thử · *2.* sai thì [R] / [Shift+R] xoay tay, [C] về như cũ · *3.* [Enter] đúng rồi, tiếp."),
    ]),
    Khoi::Muc("Phím tắt"),
    Khoi::Bang(&[
        ("#Chọn trang · cả 2 tab", ""),
        ("Chuột", "bấm · [Ctrl] + bấm thêm/bớt · [Shift] + bấm chọn dải · kéo khung"),
        ("Bàn phím", "[←] [→] [↑] [↓] [Home] [End] · [PgUp] [PgDn] 1 vùng nhìn (tab Hồ sơ) · [Ctrl+A] chọn hết · [Esc] bỏ chọn"),
        ("Xem", "[Enter] hoặc bấm đúp: xem lớn · chuột phải: menu thao tác"),
        ("#Sửa", ""),
        ("Nhãn", "[S] [I] [B] gán / bấm lại để huỷ · [C] bỏ nhãn"),
        ("Xoay · xoá", "[R] 90° · [Shift+R] 180° · [Del] xoá khỏi lưới / bỏ khỏi văn bản"),
        ("#Chung", ""),
        ("Hoàn tác", "[Ctrl+Z] hoàn tác · [Ctrl+Y] làm lại — riêng từng nhóm lọc"),
        ("Khác", "[Ctrl+S] lưu nhãn · [Ctrl] + cuộn hoặc nút − / + cỡ ảnh · [PgUp] [PgDn] văn bản trước/sau · [F1] hướng dẫn"),
    ]),
    Khoi::Ghi("Nhãn, góc xoay, cờ duyệt và kết quả phân tích lưu trong kho dữ liệu của ứng dụng (Windows `%LOCALAPPDATA%\\sohoa-sm`, macOS `~/Library/Application Support/sohoa-sm`), **theo nội dung từng PDF** — đổi tên / di chuyển thư mục, mở thư mục cha hay con vẫn thấy lại, không phân tích lại; cùng 1 PDF ở nhiều chỗ dùng chung nhãn. Thư mục đầu vào và file PDF gốc không bị sửa. Trước khi Tách, file đã bị thay bản khác không tách theo nhãn cũ. *Phân tích lại* = làm lại từ đầu (cả các bản chép của cùng PDF)."),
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
        "*Chọn* (phím [C]) · [Delete] xoá vùng chọn · [Ctrl+Z] hoàn tác · [[] []] đổi file · [PageUp] [PageDown] đổi trang · [Ctrl] + cuộn chuột hoặc [+] [-] [=] phóng.",
        "Ảnh *Kết quả* là đúng ảnh sẽ ghi vào file (cùng độ phân giải, cùng cách xoá) — chỉ khác ở bước nén JPEG.",
    ]),
    Khoi::Muc("Lưu ý"),
    Khoi::Bang(&[
        ("Lưu vùng", "Tự lưu trên máy: vùng chung theo thư mục (đổi tên thư mục thì phải chọn lại vùng chung), vùng riêng theo nội dung từng PDF (đổi tên / di chuyển file vẫn còn). Mang sang máy khác bằng *Xuất / Nhập phiên làm việc*."),
        ("Thứ tự", "Nên *Xóa ghim trước* rồi mới gắn nhãn ở Tách: file kết quả là file mới, nhãn Tách gắn trên file gốc không theo sang."),
        ("Kết quả", "Ghi vào thư mục `<tên nguồn>_xoaghim` cạnh nguồn, giữ thư mục con và tên file; file gốc không bị sửa. Chạy lại cùng thư mục thì ghi đè kết quả cũ."),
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
        "Chuẩn bị thư mục: mỗi văn bản một file PDF đặt tên đúng *Mã định danh tài liệu* (vd `H49.64.33.2001.160.1.pdf`), kèm file Excel biên mục ở cùng thư mục (hoặc thư mục cha). Chưa có file biên mục thì bấm *Tải file Excel mẫu*.",
        "*Mở thư mục* (hoặc kéo thả vào cửa sổ): app tự đọc Excel, ghép PDF với dòng *Văn bản* và hồ sơ theo mã, kiểm số trang, PDF/A, chữ ký số. Hồ sơ hiện chấm xanh (Đạt), vàng (Cảnh báo) hoặc đỏ (Lỗi) — bấm vào để xem chi tiết.",
        "Sửa lỗi trong Excel / tên file rồi bấm *Kiểm tra lại*. Hồ sơ có lỗi không được đóng; hồ sơ chỉ có cảnh báo được đóng khi bật *Đóng cả hồ sơ có cảnh báo*.",
        "Nhập *Mã phông* và *Người đóng gói* ở cột phải, chọn cách đặt tên ZIP, bỏ tick hồ sơ chưa muốn đóng, rồi bấm *Đóng gói SIP*.",
    ]),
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
        ("Lưu lên máy chủ", "MinIO (mạng LAN), Amazon S3, Google Cloud Storage: PDF ghi ở máy trước rồi tải lên; lỗi thì bản trên máy vẫn còn và có nút *Thử lại tải lên*. Khoá truy cập nhập ở Cấu hình › Scan Canon, lưu trong Keychain / DPAPI."),
        ("Lô chưa lưu", "Đóng app hoặc đổi chức năng khi còn lô chưa lưu thì app hỏi; lô tạm được khôi phục ở lần mở sau."),
        ("Nạp chồng, kẹt giấy", "Máy báo nạp chồng hoặc kẹt giấy thì lô tạm dừng, các trang đã quét được giữ lại. Gỡ giấy rồi quét tiếp phần còn lại."),
        ("Ngưỡng trắng", "Chỉnh ở Cấu hình › Scan Canon; mặc định theo giấy A4 thường, hãy thử trên vài tờ của bạn."),
    ]),
];

const CO_CHU: f32 = 12.5;
/// line-height 1.6 của prototype.
const CAO_DONG: f32 = CO_CHU * 1.6;
const XANH_BUOC: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);


/// Huy hiệu nhãn 18×18 trước tên dòng bảng (S / I / B / · / Nghi trắng / Nghi xoay).
fn huy_hieu(ui: &mut egui::Ui, ma: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
    let p = ui.painter();
    let o = r.shrink(0.5);
    let duong = |p: &egui::Painter, mau: Color32, nen: Color32| {
        p.rect_filled(o, 3.0, nen);
        let canh = [o.left_top(), o.right_top(), o.right_bottom(), o.left_bottom(), o.left_top()];
        p.extend(egui::Shape::dashed_line(&canh, Stroke::new(1.0, mau), 3.0, 2.0));
    };
    let chu = |p: &egui::Painter, s: &str, mau: Color32| {
        p.text(r.center(), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(11.0), mau);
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
    let ke = |ui: &mut egui::Ui, mau: u8| crate::giao_dien::khung_hop::ke_ngang(ui, Color32::from_gray(mau));
    for k in khoi {
        match k {
            Khoi::Muc(t) => {
                ui.add_space(16.0);
                let (ten, phu) = t.split_once('|').unwrap_or((t, ""));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ten).dam().size(CO_CHU));
                    if !phu.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(phu).size(11.5).color(CHU_PHU));
                    }
                });
                ui.add_space(4.0);
                ke(ui, 0xE6);
                ui.add_space(8.0);
            }
            Khoi::Buoc(ds) => {
                for (i, b) in ds.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 10.0, XANH_BUOC);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::new(11.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())), Color32::WHITE);
                        ui.add_space(10.0);
                        ui.vertical(|ui| ve_doan(ui, b, CO_CHU, CHU));
                    });
                    ui.add_space(7.0);
                }
            }
            Khoi::Bang(dong) => {
                for (i, (ten, mo_ta)) in dong.iter().enumerate() {
                    if let Some(nhom) = ten.strip_prefix('#') {
                        ui.add_space(if i == 0 { 2.0 } else { 10.0 });
                        ui.label(RichText::new(nhom).dam().size(11.5).color(CHU_PHU));
                        ui.add_space(3.0);
                        ke(ui, 0xE6);
                        continue;
                    }
                    ui.add_space(5.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(132.0, CAO_DONG), egui::Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(132.0);
                            let ten = match ten.strip_prefix('{').and_then(|s| s.split_once('}')) {
                                Some((ma, con)) => {
                                    huy_hieu(ui, ma);
                                    ui.add_space(6.0);
                                    con
                                }
                                None => ten,
                            };
                            ui.label(RichText::new(ten).dam().size(CO_CHU));
                        });
                        ui.vertical(|ui| ve_doan(ui, mo_ta, CO_CHU, Color32::from_gray(0x44)));
                    });
                    ui.add_space(5.0);
                    ke(ui, 0xF2);
                }
            }
            Khoi::Ghi(t) => {
                ui.add_space(14.0);
                let khung = egui::Frame::new().fill(Color32::from_rgb(0xF6, 0xF8, 0xFB)).inner_margin(Margin { left: 13, right: 10, top: 8, bottom: 8 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ve_doan(ui, t, 11.5, CHU_PHU);
                });
                let r = khung.response.rect;
                ui.painter().rect_filled(Rect::from_min_size(r.min, egui::vec2(3.0, r.height())), 0.0, XANH_BUOC);
            }
        }
    }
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
