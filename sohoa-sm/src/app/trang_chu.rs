//! Trang chủ (màn mở mặc định). Dữ liệu dùng chung hai mẫu giao diện nằm ở đây: danh sách ô chức năng (`CAC_O`), thứ tự ô
//! lưu trong cấu hình (`tc_thu_tu`), chế độ sắp xếp kéo thả và việc người dùng bấm (`ChonTrangChu`). Phần vẽ tách theo mẫu:
//! `red_hat` (Red Hat Console) và `co_dien` (Cổ điển); `TrangChu::ve` rẽ nhánh theo chủ đề đang áp.
//!
//! Chế độ sắp xếp: kéo chuột hoặc chọn ô rồi ← →; thứ tự tạm chỉ gửi ra ngoài (để ghi cấu hình) khi thả chuột, nhấn phím,
//! bấm Mặc định hoặc Xong — không ghi mỗi khung hình lúc đang kéo.

mod co_dien;
mod red_hat;

use eframe::egui::{self, Rect};

use crate::giao_dien::gan_day::MucGanDay;

pub(crate) use red_hat::{cat, ve_icon_nuoc};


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
    ScanCanon,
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
    /// Số ô mỗi hàng mới (Trang chủ Hiện đại, chế độ Sắp xếp).
    DoiSoCot(u8),
    /// "Về mặc định" ở chế độ Sắp xếp: thứ tự ô gốc và số ô mỗi hàng mặc định.
    MacDinh,
}

struct O {
    /// Khoá lưu trong cấu hình (`tc_thu_tu`).
    khoa: &'static str,
    /// `None` = chức năng đang phát triển chưa có màn (bấm không mở).
    cn: Option<ChonChucNang>,
    ten: &'static str,
    tom: &'static str,
    dang_phat_trien: bool,
}

const CAC_O: [O; 10] = [
    O { khoa: "dem", cn: Some(ChonChucNang::Dem), ten: "Đếm trang A4", tom: "Đếm trang PDF, quy khổ giấy ra trang A4", dang_phat_trien: false },
    O { khoa: "tach", cn: Some(ChonChucNang::Tach), ten: "Tách văn bản", tom: "Tách hồ sơ thành văn bản theo tờ index", dang_phat_trien: false },
    O { khoa: "muc_luc", cn: Some(ChonChucNang::MucLuc), ten: "Sinh mục lục", tom: "Mục lục DOCX từ file biên mục Excel", dang_phat_trien: false },
    O { khoa: "boc_tach", cn: Some(ChonChucNang::BocTach), ten: "Bóc tách dữ liệu", tom: "AI đọc số ký hiệu, ngày, trích yếu…", dang_phat_trien: false },
    O { khoa: "xoa_ghim", cn: Some(ChonChucNang::XoaGhim), ten: "Xóa ghim", tom: "Xoá vết ghim, Crop, xoay, bỏ trang trắng", dang_phat_trien: false },
    O { khoa: "doi_ten", cn: Some(ChonChucNang::ChuanTen), ten: "Đổi tên (Bàn giao)", tom: "Đổi tên file, thư mục theo quy tắc bàn giao", dang_phat_trien: true },
    O { khoa: "ky_so", cn: Some(ChonChucNang::Ky), ten: "Ký số", tom: "Ký PDF bằng USB token, kiểm tra chữ ký", dang_phat_trien: false },
    O { khoa: "aip", cn: Some(ChonChucNang::Aip), ten: "Đóng gói SIP", tom: "Gói SIP nộp lưu theo TT 05, kèm mã toàn vẹn", dang_phat_trien: false },
    O { khoa: "scan_canon", cn: Some(ChonChucNang::ScanCanon), ten: "Scan Canon", tom: "Quét tài liệu từ máy scan Canon ra PDF", dang_phat_trien: false },
    O { khoa: "nhaplieu", cn: None, ten: "Nhaplieu.com", tom: "Kết nối nền tảng nhập liệu Nhaplieu.com", dang_phat_trien: true },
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

impl TrangChu {
    /// IP nội bộ của máy, cho thanh đáy chung.
    pub fn ip(&self) -> &str {
        &self.ip
    }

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
    /// `thu_tu` = thứ tự ô đã lưu trong cấu hình. Mẫu Cổ điển không có khối "Làm tiếp gần đây" (lịch sử nằm ở trang chính
    /// từng chức năng).
    pub fn ve(&mut self, ui: &mut egui::Ui, _license: &crate::chung::license::KiemTra, gan: &[MucGanDay], mat: &[bool], thu_tu: &[String], so_cot: u8) -> Option<ChonTrangChu> {
        if crate::giao_dien::chu_de::la_co_dien(ui.ctx()) {
            self.ve_co_dien(ui, thu_tu, so_cot as usize)
        } else {
            self.ve_red_hat(ui, gan, mat, thu_tu, so_cot as usize)
        }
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
}
