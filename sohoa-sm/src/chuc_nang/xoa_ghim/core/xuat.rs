//! Xuất PDF đã xoá ghim: trang không có vùng áp dụng → chép nguyên trang; trang có vùng → vẽ ở DPI (theo ảnh scan
//! hoặc chọn), xoá ghim, ghi JPEG (hoặc ảnh đen trắng / xám khi "Nén đen trắng") thành trang mới cùng khổ — như XoaGhim.
//!
//! Thao tác hình học theo trang (`thao_tac::giai_trang`): trang gán Trắng bị bỏ; chỉ xoay → chép + `/Rotate`;
//! chỉ cắt (± xoay, không xoá, không nghiêng) → chép + `CropBox` / `MediaBox` (giữ ảnh / chữ vector, không vẽ lại);
//! còn lại → vẽ, xoá ghim, xoay 90°, nghiêng, cắt (`bien_doi::xu_ly_anh`) rồi ghi thành trang ảnh mới; trang gốc có
//! lớp chữ (PDF 2 lớp) thì lớp chữ được phủ lại lên ảnh mới, đặt theo cùng phép xoay / nghiêng / cắt (`lop_chu`).
//! Chỉ trang bị bỏ mới mất chữ.
//!
//! Nghiêng: góc chỉnh tay (Mọi / Lẻ / Chẵn / Trang chọn) lưu là **tổng góc** của trang và thắng góc tự động
//! (`giai_trang`); chỉ trang không có nghiêng tay mới dùng góc đo tự động (`nghieng_tu_dong`, bật bằng
//! `TuyChon::tu_nghieng`). Góc đo lưu ở kho theo id nội dung (kể cả trang đo ra 0) nên lượt sau không đo lại.
//!
//! Nơi ghi theo `CauHinhGhi` (`dich_cua`): mặc định `<tên nguồn>_xoaghim/` giữ thư mục con và tên file; hoặc thư mục
//! chọn; hoặc cạnh file (`<tên>_xoaghim.pdf`); hoặc ghi đè chính file nguồn. Ghi file tạm → đẩy xuống đĩa → đổi tên
//! (mất điện không để lại file kết quả dở, ghi đè không làm hỏng nguồn); nhật ký ghi sau khi đổi tên xong.

use super::bien_doi;
use super::kho::{self as kho_xg, CauHinhGhi, CauHinhXuat, KieuGhi, NhatKy};
use super::thao_tac::{giai_trang, giai_trang_kho, BienDoiTrang, ThaoTac};
use super::net_but::NetBut;
use super::vung::Vung;
use super::xu_ly::TuyChon;
use crate::chung::pdf::anh::Anh;
use crate::chung::pdf::ghi_anh::them_trang_anh_chu;
use crate::chung::pdf::lop_chu;
use crate::chung::kho::Id;
use mupdf::pdf::{PdfDocument, PdfWriteOptions};
use std::path::{Path, PathBuf};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Hậu tố thư mục kết quả (và tên file kết quả khi ghi cạnh file).
pub const HAU_TO: &str = "_xoaghim";
/// Số trang tối đa của 1 file vẽ + xoá song song khi bật "Lô 10 trang".
pub const LO_TRANG: usize = 10;
/// Số trang vẽ song song tối đa của 1 file khi file có trang nghiêng (nghiêng cần thêm 1 ảnh cùng cỡ — A4 600 dpi ~
/// 100 MB). Đỉnh RAM của cả lượt chạy do `gioi_han` chặn trên mọi file.
pub const LO_TRANG_NGHIENG: usize = 4;
/// DPI khi trang không có ảnh scan (trang chữ / vector) — như XoaGhim.
const DPI_KHONG_ANH: u16 = 150;
/// Chặn DPI vẽ trang (bộ nhớ: A4 600 dpi ~ 100 MB / trang).
pub const DPI_TOI_DA: u16 = 600;

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// DPI ảnh scan của trang: ảnh nhúng rộng nhất / bề rộng trang (điểm), làm tròn như Python; không có ảnh
/// (hoặc ảnh < 60 dpi) → 150; chặn 600.
pub fn dpi_anh_trang(doc: &PdfDocument, so: usize) -> u16 {
    let doc_dpi = || -> Option<u16> {
        let rong_trang = doc.load_page(so as i32).ok()?.bounds().ok()?;
        let rong_trang = (rong_trang.x1 - rong_trang.x0) as f64;
        let trang = doc.find_page(so as i32).ok()?;
        let xobject = trang.get_dict_inheritable("Resources").ok()??.get_dict("XObject").ok()??;
        let mut tot = 0u16;
        for cap in xobject.dict_iter().ok()? {
            let Ok((_, anh)) = cap else { continue };
            if anh.get_dict("Subtype").ok().flatten().and_then(|v| v.as_name().ok()).as_deref() != Some(b"Image".as_slice()) {
                continue;
            }
            let rong = anh.get_dict("Width").ok().flatten().and_then(|v| v.as_int().ok()).unwrap_or(0);
            if rong > 0 && rong_trang > 0.0 {
                tot = tot.max(((rong as f64) * 72.0 / rong_trang).round_ties_even().min(u16::MAX as f64) as u16);
            }
        }
        (tot >= 60).then_some(tot.min(DPI_TOI_DA))
    };
    doc_dpi().unwrap_or(DPI_KHONG_ANH)
}

/// Ảnh xám cùng công thức với bước xoá ghim (OpenCV).
fn xam_opencv(a: &Anh) -> Anh {
    let du_lieu = a.du_lieu.as_chunks::<3>().0.iter().map(|p| super::xu_ly::xam(p[0], p[1], p[2]) as u8).collect();
    Anh { rong: a.rong, cao: a.cao, kenh: 1, du_lieu }
}

/// Xám (|R−G|, |G−B| ≤ 5 mọi điểm) — như `_is_grayscale_image`.
fn la_anh_xam(a: &Anh) -> bool {
    a.du_lieu.as_chunks::<3>().0.iter().all(|p| p[0].abs_diff(p[1]) <= 5 && p[1].abs_diff(p[2]) <= 5)
}

/// Đen trắng: ≥ 85% điểm rất tối (< 50) hoặc rất sáng (> 205) — như `_is_bw_image`.
fn la_anh_den_trang(xam: &Anh) -> bool {
    let n = xam.du_lieu.iter().filter(|&&v| !(50..=205).contains(&v)).count();
    n as f64 / xam.du_lieu.len().max(1) as f64 >= 0.85
}

/// Ảnh trang đã mã hoá xong, chưa thành đối tượng MuPDF (dữ liệu thuần — chuyển được giữa các luồng).
enum AnhMaHoa {
    Jpeg(Vec<u8>),
    /// Ảnh xám 1 kênh đã ngưỡng về 0 / 255.
    HaiMuc(Anh),
}

/// Ảnh trang đã xử lý → dữ liệu ảnh theo cách ghi đã chọn (phần nặng, chạy song song được).
fn ma_hoa_anh(anh: &Anh, xuat: &CauHinhXuat) -> Result<AnhMaHoa, String> {
    let jpeg = |du_lieu: &[u8], mau: jpeg_encoder::ColorType, chat_luong: u8| -> Result<AnhMaHoa, String> {
        let mut ra = Vec::new();
        let mut bm = jpeg_encoder::Encoder::new(&mut ra, chat_luong.clamp(1, 100));
        // Màu lấy mẫu 4:2:0 ở mọi chất lượng như OpenCV (bộ mã hoá mặc định 4:4:4 khi ≥ 90 → file lớn hơn ~18%)
        bm.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
        bm.encode(du_lieu, anh.rong as u16, anh.cao as u16, mau).map_err(|e| e.to_string())?;
        Ok(AnhMaHoa::Jpeg(ra))
    };
    if anh.rong > u16::MAX as usize || anh.cao > u16::MAX as usize {
        return Err("trang quá lớn".into());
    }
    if xuat.nen_den_trang {
        let mut xam = xam_opencv(anh);
        if la_anh_den_trang(&xam) {
            // Ngưỡng 127 → ảnh 2 mức, ghi nén không mất (PDF nén Flate — gọn với ảnh 2 mức)
            for v in xam.du_lieu.iter_mut() {
                *v = if *v > 127 { 255 } else { 0 };
            }
            return Ok(AnhMaHoa::HaiMuc(xam));
        }
        if la_anh_xam(anh) {
            return jpeg(&xam.du_lieu, jpeg_encoder::ColorType::Luma, xuat.chat_luong.min(90));
        }
    }
    jpeg(&anh.du_lieu, jpeg_encoder::ColorType::Rgb, xuat.chat_luong)
}

/// Dữ liệu ảnh đã mã hoá → ảnh MuPDF (ở luồng đang ghi PDF đích).
fn thanh_anh_pdf(a: &AnhMaHoa) -> Result<mupdf::Image, String> {
    match a {
        AnhMaHoa::Jpeg(b) => mupdf::Image::from_bytes(b).map_err(loi),
        AnhMaHoa::HaiMuc(xam) => {
            let mut pix = mupdf::Pixmap::new_with_w_h(&mupdf::Colorspace::device_gray(), xam.rong as i32, xam.cao as i32, false).map_err(loi)?;
            pix.samples_mut().copy_from_slice(&xam.du_lieu);
            mupdf::Image::from_pixmap(&pix).map_err(loi)
        }
    }
}

/// Ảnh trang đã xử lý → ảnh PDF theo cách ghi đã chọn.
#[cfg(test)]
fn anh_pdf(anh: &Anh, xuat: &CauHinhXuat) -> Result<mupdf::Image, String> {
    thanh_anh_pdf(&ma_hoa_anh(anh, xuat)?)
}

/// Vẽ trang `so` (từ 0) như lúc xuất: ở DPI chọn (`dpi_chon`, 0 = theo ảnh scan, chặn 600). Trả (ảnh RGB, DPI đã vẽ,
/// khổ trang điểm). Xem trước dùng đúng hàm này + `xoa_ghim_trang` nên ảnh xem trước = ảnh ghi vào PDF (trước nén JPEG).
pub fn ve_trang(doc: &PdfDocument, so: usize, dpi_chon: u16) -> Result<(Anh, u16, (f32, f32)), String> {
    let dpi = dpi_ve(doc, so, dpi_chon);
    let trang = doc.load_page(so as i32).map_err(loi)?;
    let khung = trang.bounds().map_err(loi)?;
    let anh = crate::chung::pdf::render::render_rgb(&trang, dpi as f32)?;
    Ok((anh, dpi, (khung.x1 - khung.x0, khung.y1 - khung.y0)))
}

/// Kết quả xoá ghim 1 file.
#[derive(Debug, Clone, PartialEq)]
pub struct KetQuaFile {
    pub so_trang: u32,
    /// Trang đã vẽ lại + xoá ghim (từ 0).
    pub trang_xu_ly: Vec<u32>,
    /// DPI lớn nhất đã vẽ (0 = không trang nào).
    pub dpi: u16,
    /// Số trang có trong file ra (trừ trang bị bỏ).
    pub so_trang_ra: u32,
    /// Số trang ra có xoay 90° / nghiêng / cắt (tính cả trang chỉ đổi `/Rotate` hoặc khung).
    pub so_xoay: u32,
    pub so_nghieng: u32,
    pub so_cat: u32,
}

/// Tuỳ chọn cách chạy (không đổi nội dung kết quả).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TuyChonChay {
    /// Vẽ + xoá tối đa `LO_TRANG` trang của 1 file song song (nhanh hơn, tốn RAM hơn); tắt = từng trang.
    pub lo_10: bool,
}

/// 1 trang đã vẽ + xoá ghim + mã hoá ảnh.
struct TrangXong {
    anh: AnhMaHoa,
    dpi: u16,
    kho: (f32, f32),
    /// Khổ hiển thị của trang gốc (điểm) — đặt lớp chữ gốc lên ảnh mới.
    kho_goc: (f32, f32),
}

/// Vùng + thao tác áp dụng cho 1 file: phần chung của thư mục rồi phần riêng của file (đúng thứ tự `ma_cau_hinh`),
/// kèm các trang gán Trắng cần bỏ.
#[derive(Clone, Copy, Debug, Default)]
pub struct VungChay<'a> {
    /// Vùng xoá / bảo vệ / cắt chung (Mọi / Lẻ / Chẵn) của thư mục.
    pub chung: &'a [Vung],
    /// Vùng riêng của file (Trang chọn).
    pub rieng: &'a [Vung],
    pub tt_chung: &'a [ThaoTac],
    pub tt_rieng: &'a [ThaoTac],
    /// Trang (từ 0) gán Trắng đã duyệt — không có trong file ra.
    pub trang_trang: &'a [u32],
    /// Góc nghiêng tự động đã đo (0,1°) theo chỉ số trang; ngắn hơn số trang / rỗng = trang không có góc đo (0).
    /// Chỉ dùng khi trang không có nghiêng chỉnh tay (tay thắng tự động).
    pub nghieng_tu: &'a [i16],
    /// Nét bút lông xoá chung (Mọi / Lẻ / Chẵn) rồi riêng của file (Trang chọn).
    pub net_chung: &'a [NetBut],
    pub net_rieng: &'a [NetBut],
}

impl<'a> VungChay<'a> {
    /// Chỉ vùng (không thao tác hình học, không bỏ trang) — đường cũ.
    #[cfg(test)]
    pub fn chi_vung(vung: &'a [Vung]) -> Self {
        VungChay { chung: vung, ..Default::default() }
    }

    /// Mọi vùng: chung rồi riêng.
    pub fn tat_ca(&self) -> Vec<Vung> {
        self.chung.iter().chain(self.rieng).cloned().collect()
    }

    /// Mọi nét bút: chung rồi riêng.
    pub fn net(&self) -> Vec<NetBut> {
        self.net_chung.iter().chain(self.net_rieng).cloned().collect()
    }

    /// Mọi thao tác: chung rồi riêng.
    pub fn thao_tac(&self) -> Vec<ThaoTac> {
        self.tt_chung.iter().chain(self.tt_rieng).copied().collect()
    }

    /// Mã cấu hình của file (vùng + thao tác + tuỳ chọn + trang bỏ) — nhật ký và trạng thái dùng chung 1 cách tính.
    /// Không có trang bỏ thì đúng mã của `kho_xg::ma_cau_hinh` (kết quả cũ vẫn "đúng cấu hình"); có thì trộn thêm danh
    /// sách trang bỏ (không phụ thuộc thứ tự) nên gán / bỏ gán nhãn Trắng đổi mã.
    pub fn ma_cau_hinh(&self, tc: &TuyChon, xuat: &CauHinhXuat) -> u64 {
        let mut ma = kho_xg::ma_cau_hinh(&self.tat_ca(), &self.thao_tac(), tc, xuat);
        // Có nét bút thì trộn thêm (không nét → mã như cũ)
        let net = self.net();
        if !net.is_empty() {
            let mut b = b"net-but".to_vec();
            super::net_but::ma_hoa(&net, &mut b);
            ma = b.iter().fold(ma, |h, &x| (h ^ x as u64).wrapping_mul(0x0100_0000_01b3));
        }
        if self.trang_trang.is_empty() {
            return ma;
        }
        let mut bo = self.trang_trang.to_vec();
        bo.sort_unstable();
        bo.dedup();
        let dau = b"bo-trang".iter().copied().chain(bo.iter().flat_map(|t| t.to_le_bytes()));
        dau.fold(ma, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    }

    /// Biến đổi của trang `so` (từ 0): thao tác chỉnh tay, không có nghiêng tay thì lấy góc đo tự động của trang.
    /// `kho_pt` = khổ trang gốc (điểm PDF) để đổi khung giữ theo mm; `None` = khổ A4.
    pub fn bien_doi(&self, so: usize, kho_pt: Option<(f32, f32)>) -> BienDoiTrang {
        giai_trang_kho(self.chung, self.rieng, self.tt_chung, self.tt_rieng, so as u32, self.nghieng_tu.get(so).copied(), kho_pt)
    }

    /// Trang `so` có nghiêng chỉnh tay áp dụng (kể cả 0°) — khi đó góc đo tự động bị bỏ qua nên không cần đo.
    fn co_nghieng_tay(&self, so: usize) -> bool {
        // Góc ngoài miền hợp lệ làm "góc tự động": còn nguyên sau giải trang ⇔ không có nghiêng tay nào áp dụng.
        giai_trang(self.chung, self.rieng, self.tt_chung, self.tt_rieng, so as u32, Some(i16::MAX)).nghieng != i16::MAX
    }
}

/// Số trang vẽ song song tối đa của 1 lô: tắt Lô 10 → 1; bật → 10, hạ còn 4 khi file có trang nghiêng.
pub fn co_lo(lo_10: bool, co_nghieng: bool) -> usize {
    match (lo_10, co_nghieng) {
        (false, _) => 1,
        (true, true) => LO_TRANG_NGHIENG,
        (true, false) => LO_TRANG,
    }
}

/// Vùng xoá / bảo vệ / vô đối áp dụng cho `so` (vùng cắt và khung giữ không buộc phải vẽ lại).
fn co_vung_ve(vung: &[Vung], net: &[NetBut], so: usize) -> bool {
    vung.iter().any(|v| !v.loai.la_cat() && v.ap_trang.ap_dung(so as u32)) || net.iter().any(|n| n.ap_trang.ap_dung(so as u32))
}

/// DPI vẽ trang `so`: `dpi_chon` (chặn 600), 0 = theo ảnh scan.
fn dpi_ve(doc: &PdfDocument, so: usize, dpi_chon: u16) -> u16 {
    if dpi_chon == 0 { dpi_anh_trang(doc, so) } else { dpi_chon.min(DPI_TOI_DA) }
}

/// Bộ nhớ ảnh trang `so` cần khi nghiêng (ước tính theo khổ trang × DPI vẽ); 0 nếu không đọc được khổ.
fn byte_trang_nghieng(doc: &PdfDocument, so: usize, dpi_chon: u16) -> u64 {
    let Ok(khung) = doc.load_page(so as i32).and_then(|t| t.bounds()) else { return 0 };
    let he_so = dpi_ve(doc, so, dpi_chon) as f64 / 72.0;
    crate::chung::gioi_han::byte_trang_nghieng(((khung.x1 - khung.x0) as f64 * he_so) as usize, ((khung.y1 - khung.y0) as f64 * he_so) as usize)
}

fn xu_ly_trang(doc: &PdfDocument, so: usize, vung: &[Vung], net: &[NetBut], bd: &BienDoiTrang, tc: &TuyChon, xuat: &CauHinhXuat) -> Result<TrangXong, String> {
    // Trang nghiêng giữ nhiều ảnh cỡ trang cùng lúc: xin phần bộ nhớ trên cả pool (mọi file chạy song song) trước khi vẽ
    let _phan = (bd.nghieng != 0).then(|| crate::chung::gioi_han::toan_cuc().xin(byte_trang_nghieng(doc, so, xuat.dpi)));
    let (anh, dpi, kho_goc) = ve_trang(doc, so, xuat.dpi)?;
    let ai = super::xu_ly::khung_ai(&anh, vung, net, so as u32, tc);
    let anh = bien_doi::xu_ly_anh(anh, dpi, vung, net, so as u32, bd, tc, &ai);
    Ok(TrangXong { anh: ma_hoa_anh(&anh, xuat)?, dpi, kho: bien_doi::kho_ra(kho_goc, bd), kho_goc })
}

/// Xoá ghim `nguon` → nội dung PDF kết quả (chưa ghi file). `vung`: vùng chung rồi vùng riêng của file, đúng thứ tự.
#[cfg(test)]
pub fn xoa_ghim_pdf(nguon: &Path, vung: &[Vung], tc: &TuyChon, xuat: &CauHinhXuat, dung: &AtomicBool) -> Result<(Vec<u8>, KetQuaFile), String> {
    xoa_ghim_pdf_voi(nguon, &VungChay::chi_vung(vung), tc, xuat, TuyChonChay::default(), dung)
}

/// Như `xoa_ghim_pdf`, theo `vc` (vùng + thao tác hình học + trang bỏ) và `chay`. Lô 10 trang: mỗi lô vẽ + xoá +
/// mã hoá song song trên `pool()` (mỗi luồng mở PDF nguồn riêng — tài liệu MuPDF không dùng chung giữa luồng), rồi
/// ghép vào PDF đích đúng thứ tự trang → nội dung kết quả giống hệt chạy từng trang. File có trang nghiêng: lô hạ
/// còn `LO_TRANG_NGHIENG` trang.
pub fn xoa_ghim_pdf_voi(nguon: &Path, vc: &VungChay, tc: &TuyChon, xuat: &CauHinhXuat, chay: TuyChonChay, dung: &AtomicBool) -> Result<(Vec<u8>, KetQuaFile), String> {
    let ten = nguon.to_str().ok_or("đường dẫn không hợp lệ")?;
    let src = PdfDocument::open(ten).map_err(loi)?;
    if src.needs_password().map_err(loi)? {
        return Err("PDF có mật khẩu".into());
    }
    let so_trang = src.page_count().map_err(loi)? as usize;
    crate::chung::pdf::kiem_tra::trang_hong(&src, so_trang)?;
    let vung = vc.tat_ca();
    let net = vc.net();
    let mut dst = PdfDocument::new();
    let mut ghep = dst.new_graft_map().map_err(loi)?;
    let mut kq = KetQuaFile { so_trang: so_trang as u32, trang_xu_ly: Vec::new(), dpi: 0, so_trang_ra: 0, so_xoay: 0, so_nghieng: 0, so_cat: 0 };
    // Biến đổi từng trang 1 lần; trang bỏ không tham gia (kể cả khi chọn cỡ lô)
    let bo = |so: usize| vc.trang_trang.contains(&(so as u32));
    // Khổ trang chỉ cần khi có khung giữ theo mm (khổ giấy / lề); khung theo tỉ lệ không phụ thuộc khổ
    let can_kho = vung.iter().any(|v| v.loai == super::vung::LoaiVung::Giu && v.muc != 0);
    let kho_goc = |so: usize| -> Option<(f32, f32)> {
        if !can_kho {
            return None;
        }
        let b = src.load_page(so as i32).and_then(|p| p.bounds()).ok()?;
        Some((b.x1 - b.x0, b.y1 - b.y0))
    };
    let bds: Vec<BienDoiTrang> = (0..so_trang).map(|so| vc.bien_doi(so, kho_goc(so))).collect();
    let ve: Vec<bool> = (0..so_trang).map(|so| co_vung_ve(&vung, &net, so) || bds[so].nghieng != 0).collect();
    let co_nghieng = (0..so_trang).any(|so| !bo(so) && bds[so].nghieng != 0);
    // Lớp chữ (PDF 2 lớp) của mọi trang sẽ vẽ lại: tách trên bản mở riêng của nguồn (tách sửa tài liệu trong bộ nhớ).
    // Tách hết trước rồi mới lập bảng ghép — bảng ghép MuPDF cố định cỡ theo số đối tượng nguồn lúc dùng lần đầu, mà
    // mỗi lần tách lại sinh đối tượng mới.
    let can_chu: Vec<usize> = (0..so_trang).filter(|&so| ve[so] && !bo(so) && lop_chu::co_chu(&src, so)).collect();
    let doc_chu = if can_chu.is_empty() { None } else { Some(PdfDocument::open(ten).map_err(loi)?) };
    let mut lop: Vec<Option<lop_chu::LopChu>> = (0..so_trang).map(|_| None).collect();
    if let Some(dc) = &doc_chu {
        for &so in &can_chu {
            if dung.load(Ordering::Relaxed) {
                return Err(super::lo::DA_DUNG.into());
            }
            lop[so] = lop_chu::tach(dc, so).map_err(|e| format!("trang {}: không giữ được lớp chữ — {e}", so + 1))?;
        }
    }
    let mut ghep_chu = dst.new_graft_map().map_err(loi)?;
    let buoc = co_lo(chay.lo_10, co_nghieng);
    let mut thu_tu = 0usize;
    for dau in (0..so_trang).step_by(buoc) {
        if dung.load(Ordering::Relaxed) {
            return Err(super::lo::DA_DUNG.into());
        }
        let cuoi = (dau + buoc).min(so_trang);
        let can: Vec<usize> = (dau..cuoi).filter(|&so| ve[so] && !bo(so)).collect();
        let xong: Vec<Result<TrangXong, String>> = if can.len() > 1 {
            pool().install(|| {
                can.par_iter()
                    .map_init(
                        || PdfDocument::open(ten).map_err(loi),
                        |doc, &so| {
                            if dung.load(Ordering::Relaxed) {
                                return Err(super::lo::DA_DUNG.to_string());
                            }
                            xu_ly_trang(doc.as_ref().map_err(|e| e.clone())?, so, &vung, &net, &bds[so], tc, xuat)
                        },
                    )
                    .collect()
            })
        } else {
            can.iter().map(|&so| xu_ly_trang(&src, so, &vung, &net, &bds[so], tc, xuat)).collect()
        };
        let mut xong = xong.into_iter();
        for so in dau..cuoi {
            if bo(so) {
                continue;
            }
            let bd = &bds[so];
            if ve[so] {
                let t = xong.next().ok_or("thiếu trang đã xử lý")??;
                let chu = match &lop[so] {
                    Some(l) => {
                        let form = lop_chu::tao_form(&mut dst, &mut ghep_chu, l).map_err(|e| format!("trang {}: không giữ được lớp chữ — {e}", so + 1))?;
                        Some((form, lop_chu::ma_tran(l, bien_doi::ma_tran_ra(t.kho_goc, bd))))
                    }
                    None => None,
                };
                them_trang_anh_chu(&mut dst, thu_tu, t.kho.0, t.kho.1, &thanh_anh_pdf(&t.anh)?, chu)?;
                kq.trang_xu_ly.push(so as u32);
                kq.dpi = kq.dpi.max(t.dpi);
            } else if let Some(k) = &bd.khung {
                crate::chung::pdf::cat::ghep_trang_cat(&src, so, &mut dst, &mut ghep, thu_tu, bd.xoay, [k.x, k.y, k.rong, k.cao])?;
            } else {
                crate::chung::pdf::cat::ghep_trang(&src, so, &mut dst, &mut ghep, thu_tu, bd.xoay)?;
            }
            thu_tu += 1;
            kq.so_xoay += (bd.xoay != 0) as u32;
            kq.so_nghieng += (bd.nghieng != 0) as u32;
            kq.so_cat += bd.khung.is_some() as u32;
        }
    }
    if so_trang > 0 && thu_tu == 0 {
        return Err("mọi trang đều bị bỏ (gán Trắng) — không còn gì để ghi".into());
    }
    kq.so_trang_ra = thu_tu as u32;
    let mut tuy_chon = PdfWriteOptions::default();
    tuy_chon.set_compress(true);
    let mut ra = Vec::new();
    dst.write_to_with_options(&mut ra, tuy_chon).map_err(loi)?;
    Ok((ra, kq))
}

/// Ghi `noi_dung` vào `dich` chắc chắn: file tạm cạnh đích → đẩy xuống đĩa → đổi tên → đẩy thư mục (khi được).
pub fn ghi_chac(dich: &Path, noi_dung: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let cha = dich.parent().ok_or_else(|| std::io::Error::other("đường dẫn kết quả không có thư mục"))?;
    std::fs::create_dir_all(cha)?;
    let mut ten = dich.as_os_str().to_owned();
    ten.push(".xoaghim.tmp");
    let tam = PathBuf::from(ten);
    let kq = (|| {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(noi_dung)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tam, dich)
    })();
    if kq.is_err() {
        let _ = std::fs::remove_file(&tam);
    }
    kq?;
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(cha) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Đường dẫn của `file` so với nguồn `goc` (thư mục, hoặc chính file khi mở 1 file → tên file).
fn tuong_doi(goc: &Path, file: &Path) -> Option<PathBuf> {
    if goc == file {
        return file.file_name().map(PathBuf::from);
    }
    file.strip_prefix(goc).ok().map(Path::to_path_buf)
}

/// Tên file là kết quả Xóa ghim ghi cạnh file (`*_xoaghim.pdf`, không phân biệt hoa thường).
pub fn la_file_ket_qua(p: &Path) -> bool {
    p.file_name().is_some_and(|t| t.to_string_lossy().to_lowercase().ends_with(&format!("{HAU_TO}.pdf")))
}

/// Đích của `file` (trong nguồn `goc` — thư mục, hoặc chính file khi mở 1 file) theo nơi ghi `ghi`:
/// - ghi đè → chính `file`;
/// - nhân bản, chưa chọn thư mục → `<goc>_xoaghim/` (mở 1 file: `<thư mục cha>_xoaghim/`) + đường dẫn tương đối;
/// - nhân bản vào thư mục `d` → `d` + đường dẫn tương đối; `d` nằm trong thư mục nguồn → lỗi (lần quét sau lẫn kết quả);
/// - cạnh file → `<tên>_xoaghim.pdf` cùng thư mục.
///
/// Ngoài ghi đè, đích trùng chính file nguồn → lỗi.
pub fn dich_cua(goc: &Path, file: &Path, ghi: &CauHinhGhi) -> Result<PathBuf, String> {
    if ghi.ghi_de {
        return Ok(file.to_path_buf());
    }
    let dich = match ghi.kieu {
        KieuGhi::CanhFile => {
            let ten = file.file_stem().ok_or("file không có tên")?.to_string_lossy();
            file.with_file_name(format!("{ten}{HAU_TO}.pdf"))
        }
        KieuGhi::NhanBan => {
            let mot_file = goc == file || goc.is_file();
            let thu_muc_goc = if mot_file { goc.parent().ok_or("file không có thư mục cha")? } else { goc };
            let tuong_doi = tuong_doi(goc, file).ok_or_else(|| format!("{} không nằm trong {}", file.display(), goc.display()))?;
            let ra = match &ghi.thu_muc {
                None => crate::chung::duong_dan::thu_muc_ra_hau_to(thu_muc_goc, None, HAU_TO)?,
                Some(d) if !mot_file && crate::chung::duong_dan::nam_trong(d, thu_muc_goc) => {
                    return Err(format!("thư mục lưu kết quả {} nằm trong thư mục nguồn — lần quét sau sẽ lẫn kết quả", d.display()));
                }
                Some(d) => d.clone(),
            };
            ra.join(tuong_doi)
        }
    };
    if crate::chung::duong_dan::nam_trong(&dich, file) {
        return Err(format!("file kết quả {} trùng file nguồn — chọn nơi lưu khác hoặc bật Ghi đè", dich.display()));
    }
    Ok(dich)
}

/// Các PDF của nguồn (thư mục: theo thứ tự cây; 1 file: chính nó), luôn bỏ kết quả Xóa ghim: thư mục `*_xoaghim`
/// nằm bên trong và file `*_xoaghim.pdf`.
pub fn ds_pdf(nguon: &Path, dung: &AtomicBool) -> Vec<PathBuf> {
    let mut ds = Vec::new();
    if nguon.is_file() {
        ds.push(nguon.to_path_buf());
    } else {
        crate::chung::duyet_thu_muc::duyet_pdf_theo_cay(nguon, dung, |lo| ds.extend(lo));
    }
    let trong_ket_qua = |p: &Path| tuong_doi(nguon, p).is_some_and(|t| t.parent().is_some_and(|c| c.components().any(|x| x.as_os_str().to_string_lossy().to_lowercase().ends_with(HAU_TO))));
    ds.retain(|p| !trong_ket_qua(p) && !la_file_ket_qua(p));
    ds
}

/// Các PDF của nguồn (`ds_pdf`) kèm đường dẫn kết quả tương ứng trong `ra` (giữ thư mục con, giữ tên file).
#[cfg(test)]
pub fn ds_viec(nguon: &Path, ra: &Path, dung: &AtomicBool) -> Vec<(PathBuf, PathBuf)> {
    ds_pdf(nguon, dung)
        .into_iter()
        .filter_map(|p| {
            let dich = ra.join(tuong_doi(nguon, &p)?);
            Some((p, dich))
        })
        .collect()
}

/// Các PDF của nguồn (`ds_pdf`) kèm đích theo `dich_cua`. Nơi ghi không hợp lệ → lỗi (như nhau cho mọi file).
pub fn ds_viec_ghi(nguon: &Path, ghi: &CauHinhGhi, dung: &AtomicBool) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    ds_pdf(nguon, dung)
        .into_iter()
        .map(|p| {
            let dich = dich_cua(nguon, &p, ghi)?;
            Ok((p, dich))
        })
        .collect()
}

/// Id nguồn gốc của 1 file: file đã bị ghi đè bằng kết quả (id nằm trong bảng `nguon_theo_ket_qua`) → id nguồn trước
/// khi ghi đè (vùng riêng + nhật ký vẫn theo id này); không thì chính nó.
pub fn id_goc(nguon_theo_ket_qua: &std::collections::HashMap<Id, Id>, id: Id) -> Id {
    nguon_theo_ket_qua.get(&id).copied().unwrap_or(id)
}

/// Trạng thái kết quả của 1 PDF nguồn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrangThai {
    ChuaXoa,
    /// Đã xoá; `dung_cau_hinh` = kết quả theo đúng vùng + tuỳ chọn hiện tại.
    DaXoa { dung_cau_hinh: bool },
    /// Nhật ký có nhưng file kết quả không còn / đã bị thay (xoá, di chuyển thư mục ra, sửa file).
    KetQuaMat,
}

/// Trạng thái: chỉ "đã xoá" khi file ở `dich` (tính lại từ nguồn hiện tại) có id đúng id trong nhật ký.
/// `id_dich`: id file đang có ở `dich` (`None` = không có / không đọc được).
/// Ghi đè: nhật ký tra theo id file hiện tại qua `nguon_theo_ket_qua` (`None` nếu không phải kết quả) và
/// `id_dich` = id file hiện tại → chỉ ra "đã xoá" / "chưa xoá" (`lo::doc_tinh_trang` làm sẵn).
pub fn trang_thai(nk: Option<&NhatKy>, id_dich: Option<Id>, ma_cau_hinh_hien_tai: u64) -> TrangThai {
    match nk {
        None => TrangThai::ChuaXoa,
        Some(nk) if id_dich == Some(nk.ket_qua) => TrangThai::DaXoa { dung_cau_hinh: nk.ma_cau_hinh == ma_cau_hinh_hien_tai },
        Some(_) => TrangThai::KetQuaMat,
    }
}

/// Đường dẫn chưa chắc tồn tại → id nội dung (đọc 64 KB đầu + cuối) mà không ghi nhớ vào bảng đường dẫn.
pub(crate) fn id_file(p: &Path) -> Option<Id> {
    let n = std::fs::metadata(p).ok()?.len();
    Some((crate::chung::pdf::cache_trang::van_tay_file(p, n).ok()?, n))
}

/// Lỗi chặn ghi: file kết quả đã có là kết quả xoá ghim của **nguồn khác** (trùng tên ở nơi khác) — không ghi đè.
pub const LOI_NGUON_KHAC: &str = "file kết quả đã có là kết quả của một PDF khác (trùng tên) — không ghi đè";

/// Xoá ghim 1 file nguồn (`id_nguon` = id nội dung của nó) vào `dich`, rồi ghi nhật ký vào `kho`.
/// Không ghi đè file kết quả của nguồn khác (`nguon_theo_ket_qua`: dựng 1 lần / lượt); chạy lại cùng nguồn thì ghi đè.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn xoa_ghim_file(
    kho: &std::sync::Mutex<crate::chung::kho::Kho>,
    nguon_theo_ket_qua: &std::collections::HashMap<Id, Id>,
    nguon: &Path,
    id_nguon: Id,
    dich: &Path,
    vung: &[Vung],
    tc: &TuyChon,
    xuat: &CauHinhXuat,
    dung: &AtomicBool,
) -> Result<KetQuaFile, String> {
    xoa_ghim_file_voi(kho, nguon_theo_ket_qua, nguon, id_nguon, dich, &VungChay::chi_vung(vung), tc, xuat, TuyChonChay::default(), dung)
}

/// Góc nghiêng tự động (0,1°) của từng trang `nguon`, theo chỉ số trang (0 = thẳng / không đo / không cần đo).
///
/// Không đo: trang bị bỏ (gán Trắng) và trang có nghiêng chỉnh tay (tay thắng tự động). Trang không xoay 90° lấy góc
/// đã lưu ở kho (`id` = id nội dung nguồn gốc) hoặc đo rồi lưu — kể cả góc 0, để lượt sau khỏi vẽ lại. Trang xoay 90°
/// đo trên ảnh đã xoay (đúng hướng ảnh sẽ được nghiêng) và không lưu: góc lưu ở kho không gắn với hướng xoay, người
/// dùng đổi hướng xoay sau đó sẽ làm góc cũ sai. Trang không dựng được ảnh đo → 0 (trang vẫn được chép nguyên; lỗi
/// vẽ thật sẽ báo ở bước xuất nếu trang đó phải vẽ). Đo song song trên `pool()`, mỗi luồng mở PDF riêng.
fn nghieng_tu_dong(kho: &std::sync::Mutex<crate::chung::kho::Kho>, id: Id, nguon: &Path, so_trang: usize, vc: &VungChay, dung: &AtomicBool) -> Result<Vec<i16>, String> {
    let khoa = || kho.lock().unwrap_or_else(|e| e.into_inner());
    let mut da_do = kho_xg::doc_nghieng(&mut khoa(), id).unwrap_or_default();
    let mut ra = vec![0i16; so_trang];
    // (trang, xoay, lưu được)
    let mut can_do: Vec<(usize, u16)> = Vec::new();
    for so in (0..so_trang).filter(|&so| !vc.trang_trang.contains(&(so as u32)) && !vc.co_nghieng_tay(so)) {
        let xoay = vc.bien_doi(so, None).xoay;
        match da_do.trang.get(&(so as u32)) {
            Some(&g) if xoay == 0 => ra[so] = g,
            _ => can_do.push((so, xoay)),
        }
    }
    if can_do.is_empty() {
        return Ok(ra);
    }
    let ten = nguon.to_str().ok_or("đường dẫn không hợp lệ")?;
    let moi: Vec<Result<(usize, u16, i16), String>> = pool().install(|| {
        can_do
            .par_iter()
            .map_init(
                || PdfDocument::open(ten).map_err(loi),
                |doc, &(so, xoay)| {
                    if dung.load(Ordering::Relaxed) {
                        return Err(super::lo::DA_DUNG.to_string());
                    }
                    let doc = doc.as_ref().map_err(|e| e.clone())?;
                    let g = doc.load_page(so as i32).map_err(loi).and_then(|t| super::nghieng::do_nghieng_trang_da_xoay(&t, xoay)).unwrap_or(0);
                    Ok((so, xoay, g))
                },
            )
            .collect()
    });
    let mut co_moi = false;
    for m in moi {
        let (so, xoay, g) = m?;
        ra[so] = g;
        if xoay == 0 {
            da_do.trang.insert(so as u32, g);
            co_moi = true;
        }
    }
    if co_moi {
        da_do.luc = crate::chung::moc_sua::bay_gio_ms();
        kho_xg::ghi_nghieng(&mut khoa(), id, &da_do);
    }
    Ok(ra)
}

/// Như `xoa_ghim_file`, theo `chay`. `dich == nguon` = ghi đè nguồn: ghi nguyên tử (file tạm cùng thư mục rồi đổi
/// tên), nhật ký khoá theo id nguồn gốc (`id_goc`) để file đã ghi đè vẫn tra ra nhật ký.
#[allow(clippy::too_many_arguments)]
pub fn xoa_ghim_file_voi(
    kho: &std::sync::Mutex<crate::chung::kho::Kho>,
    nguon_theo_ket_qua: &std::collections::HashMap<Id, Id>,
    nguon: &Path,
    id_nguon: Id,
    dich: &Path,
    vc: &VungChay,
    tc: &TuyChon,
    xuat: &CauHinhXuat,
    chay: TuyChonChay,
    dung: &AtomicBool,
) -> Result<KetQuaFile, String> {
    let khoa = || kho.lock().unwrap_or_else(|e| e.into_inner());
    let id_nguon = if dich == nguon {
        id_goc(nguon_theo_ket_qua, id_nguon)
    } else if id_file(dich).and_then(|id_cu| nguon_theo_ket_qua.get(&id_cu)).is_some_and(|n| *n != id_nguon) {
        return Err(LOI_NGUON_KHAC.into());
    } else {
        id_nguon
    };
    // Tự chỉnh nghiêng: đo (hoặc lấy góc đã lưu) trước khi vẽ; góc đo đưa vào lượt chạy qua `nghieng_tu`.
    let nghieng_tu = if tc.tu_nghieng && vc.nghieng_tu.is_empty() { nghieng_tu_dong(kho, id_nguon, nguon, trang_cua(nguon)?, vc, dung)? } else { Vec::new() };
    let vc = &VungChay { nghieng_tu: if nghieng_tu.is_empty() { vc.nghieng_tu } else { &nghieng_tu }, ..*vc };
    let (noi_dung, kq) = xoa_ghim_pdf_voi(nguon, vc, tc, xuat, chay, dung)?;
    ghi_chac(dich, &noi_dung).map_err(|e| format!("không ghi được {}: {e}", dich.display()))?;
    let ket_qua = id_file(dich).ok_or_else(|| format!("không đọc lại được {}", dich.display()))?;
    let nk = NhatKy {
        luc: crate::chung::moc_sua::bay_gio_ms(),
        ket_qua,
        // Ghi đè: dữ liệu riêng của file đã áp vào kết quả — nội dung mới không mang nó nên mã chỉ gồm phần chung
        ma_cau_hinh: if dich == nguon { VungChay { rieng: &[], tt_rieng: &[], trang_trang: &[], ..*vc }.ma_cau_hinh(tc, xuat) } else { vc.ma_cau_hinh(tc, xuat) },
        so_trang: kq.so_trang,
        dpi: kq.dpi,
        ai: false,
        trang: kho_xg::thanh_dai(&kq.trang_xu_ly),
    };
    let mut k = khoa();
    kho_xg::ghi_nhat_ky(&mut k, id_nguon, &nk);
    k.day().map_err(|e| format!("đã ghi {} nhưng chưa lưu được nhật ký: {e}", dich.display()))?;
    Ok(kq)
}

/// Số trang của PDF `nguon`.
fn trang_cua(nguon: &Path) -> Result<usize, String> {
    let ten = nguon.to_str().ok_or("đường dẫn không hợp lệ")?;
    let doc = PdfDocument::open(ten).map_err(loi)?;
    Ok(doc.page_count().map_err(loi)? as usize)
}

/// Số luồng xoá ghim song song theo file: nửa số nhân (để chừa máy cho giao diện / việc khác), 1–8.
/// Mỗi luồng giữ 1 ảnh trang (A4 300 dpi ~ 26 MB, 600 dpi ~ 100 MB) và 1 PDF kết quả trong bộ nhớ.
pub fn so_luong() -> usize {
    (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).clamp(1, 8)
}

/// Pool luồng riêng của Xóa ghim (không tranh pool chung của Tách / Đếm).
pub fn pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(so_luong()).thread_name(|i| format!("xoa-ghim-{i}")).build().expect("tạo luồng Xóa ghim"))
}

#[cfg(test)]
mod tests {
    use super::super::vung::{ApTrang, LoaiVung, ViTri};
    use super::*;
    use crate::chung::kho::Kho;
    use crate::chung::pdf::ghi_anh::them_trang_anh;

    fn tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_xuat_xg_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// PDF `so_trang` trang, mỗi trang 1 ảnh JPEG xám nhạt 200×283 điểm ảnh phủ khổ A4 nhỏ (72 dpi giả lập
    /// 100 dpi), góc trên trái có vết ghim xám đậm.
    fn tao_pdf(p: &Path, so_trang: usize) {
        let mut doc = PdfDocument::new();
        let (w, h) = (200usize, 283usize);
        for i in 0..so_trang {
            let mut a = Anh { rong: w, cao: h, kenh: 3, du_lieu: [235u8, 233, 228].repeat(w * h) };
            for y in 8..20 {
                for x in 8..30 {
                    let k = (y * w + x) * 3;
                    a.du_lieu[k..k + 3].copy_from_slice(&[140, 140, 140]);
                }
            }
            let anh = anh_pdf(&a, &CauHinhXuat { chat_luong: 95, ..Default::default() }).unwrap();
            them_trang_anh(&mut doc, i, 144.0, 203.76, &anh).unwrap();
        }
        let mut b = Vec::new();
        doc.write_to(&mut b).unwrap();
        std::fs::write(p, b).unwrap();
    }

    fn goc_tren_trai() -> Vung {
        Vung { vi_tri: ViTri::GocTrenTrai, loai: LoaiVung::Xoa, ap_trang: ApTrang::Le, x: 0.0, y: 0.0, rong: 0.2, cao: 0.2, rong_px: 50, cao_px: 50, muc: 52 }
    }

    #[test]
    fn xoa_trang_co_vung_chep_nguyen_trang_khong_vung_dpi_theo_anh_scan() {
        let d = tam("pdf");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 3);
        let src = PdfDocument::open(nguon.to_str().unwrap()).unwrap();
        assert_eq!(dpi_anh_trang(&src, 0), 100, "200 điểm ảnh / 144 điểm × 72");
        let (b, kq) = xoa_ghim_pdf(&nguon, &[goc_tren_trai()], &TuyChon::default(), &CauHinhXuat::default(), &AtomicBool::new(false)).unwrap();
        assert_eq!(kq, KetQuaFile { so_trang: 3, trang_xu_ly: vec![0, 2], dpi: 100, so_trang_ra: 3, so_xoay: 0, so_nghieng: 0, so_cat: 0 });
        let ra = d.join("ra.pdf");
        std::fs::write(&ra, &b).unwrap();
        // Trang 2 (không vùng) giữ nguyên luồng ảnh gốc; trang 1 đổi
        assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&ra, 2), crate::chung::pdf::cat::hash_anh_trang(&nguon, 2));
        assert_ne!(crate::chung::pdf::cat::hash_anh_trang(&ra, 1), crate::chung::pdf::cat::hash_anh_trang(&nguon, 1));
        // Vết ghim trang 1 đã mất: vẽ lại ở 100 dpi, điểm (15, 12) gần màu nền
        let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        let khung = doc.load_page(0).unwrap().bounds().unwrap();
        assert!((khung.x1 - 144.0).abs() < 0.01 && (khung.y1 - 203.76).abs() < 0.01, "giữ khổ trang");
        let anh = crate::chung::pdf::render::render_rgb(&doc.load_page(0).unwrap(), 100.0).unwrap();
        let k = (12 * anh.rong + 15) * 3;
        assert!(anh.du_lieu[k] > 200, "vết ghim còn: {:?}", &anh.du_lieu[k..k + 3]);
        let dung = AtomicBool::new(true);
        assert!(xoa_ghim_pdf(&nguon, &[goc_tren_trai()], &TuyChon::default(), &CauHinhXuat::default(), &dung).is_err(), "Dừng");
    }

    #[test]
    fn nen_den_trang_ghi_anh_2_muc_va_jpeg_xam() {
        let den_trang = Anh { rong: 4, cao: 2, kenh: 3, du_lieu: [[0u8; 3], [255; 3], [10; 3], [250; 3]].concat().repeat(2) };
        let xam = Anh { rong: 4, cao: 2, kenh: 3, du_lieu: [[100u8; 3], [120; 3], [130; 3], [140; 3]].concat().repeat(2) };
        let mau = Anh { rong: 4, cao: 2, kenh: 3, du_lieu: [[200u8, 30, 30]; 8].concat() };
        let nen = CauHinhXuat { nen_den_trang: true, ..Default::default() };
        assert!(la_anh_den_trang(&xam_opencv(&den_trang)) && !la_anh_den_trang(&xam_opencv(&xam)));
        assert!(la_anh_xam(&xam) && !la_anh_xam(&mau));
        for a in [&den_trang, &xam, &mau] {
            assert!(anh_pdf(a, &nen).is_ok());
        }
    }

    #[test]
    fn ds_viec_giu_thu_muc_con_bo_thu_muc_ket_qua_ben_trong() {
        let d = tam("ds");
        let nguon = d.join("Nguon");
        for f in ["a.pdf", "con/b.pdf", "cu_xoaghim/c.pdf", "con/X_XOAGHIM/d.pdf", "a_xoaghim.pdf", "con/B_XoaGhim.PDF"] {
            std::fs::create_dir_all(nguon.join(f).parent().unwrap()).unwrap();
            std::fs::write(nguon.join(f), b"%PDF").unwrap();
        }
        let ra = d.join("Nguon_xoaghim");
        let dung = AtomicBool::new(false);
        let ds = ds_viec(&nguon, &ra, &dung);
        assert_eq!(ds, vec![(nguon.join("a.pdf"), ra.join("a.pdf")), (nguon.join("con/b.pdf"), ra.join("con/b.pdf"))]);
        // Theo nơi ghi: mặc định như trên; cạnh file; ghi đè
        assert_eq!(ds_viec_ghi(&nguon, &CauHinhGhi::default(), &dung).unwrap(), ds);
        let canh = CauHinhGhi { kieu: KieuGhi::CanhFile, ..Default::default() };
        assert_eq!(ds_viec_ghi(&nguon, &canh, &dung).unwrap()[1], (nguon.join("con/b.pdf"), nguon.join("con/b_xoaghim.pdf")));
        let de = CauHinhGhi { ghi_de: true, ..canh };
        assert!(ds_viec_ghi(&nguon, &de, &dung).unwrap().iter().all(|(n, d)| n == d));
        // Thư mục chọn nằm trong nguồn → lỗi
        assert!(ds_viec_ghi(&nguon, &CauHinhGhi { thu_muc: Some(nguon.join("con")), ..Default::default() }, &dung).is_err());
        // Mở 1 file: chính nó; file kết quả `*_xoaghim.pdf` bỏ
        assert_eq!(ds_pdf(&nguon.join("a.pdf"), &dung), vec![nguon.join("a.pdf")]);
        assert!(ds_pdf(&nguon.join("a_xoaghim.pdf"), &dung).is_empty());
    }

    #[test]
    fn dich_cua_theo_noi_ghi_ca_thu_muc_va_mot_file() {
        let d = tam("dich");
        let goc = d.join("Nguon");
        let f = goc.join("con/a.pdf");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, b"%PDF").unwrap();
        let mac_dinh = CauHinhGhi::default();
        assert_eq!(dich_cua(&goc, &f, &mac_dinh).unwrap(), d.join("Nguon_xoaghim/con/a.pdf"));
        let chon = CauHinhGhi { thu_muc: Some(d.join("Ra")), ..Default::default() };
        assert_eq!(dich_cua(&goc, &f, &chon).unwrap(), d.join("Ra/con/a.pdf"));
        assert!(dich_cua(&goc, &f, &CauHinhGhi { thu_muc: Some(goc.join("CON")), ..Default::default() }).is_err(), "trong nguồn (không phân biệt hoa thường)");
        let canh = CauHinhGhi { kieu: KieuGhi::CanhFile, thu_muc: Some(d.join("Ra")), ghi_de: false };
        assert_eq!(dich_cua(&goc, &f, &canh).unwrap(), goc.join("con/a_xoaghim.pdf"), "cạnh file bỏ qua thư mục chọn");
        assert_eq!(dich_cua(&goc, &f, &CauHinhGhi { ghi_de: true, ..canh.clone() }).unwrap(), f, "ghi đè thắng kiểu");
        // Mở 1 file: tương đối = tên file, mặc định `<cha>_xoaghim`
        assert_eq!(dich_cua(&f, &f, &mac_dinh).unwrap(), goc.join("con_xoaghim/a.pdf"));
        assert_eq!(dich_cua(&f, &f, &chon).unwrap(), d.join("Ra/a.pdf"));
        assert_eq!(dich_cua(&f, &f, &canh).unwrap(), goc.join("con/a_xoaghim.pdf"));
        assert!(dich_cua(&f, &f, &CauHinhGhi { thu_muc: Some(goc.join("con")), ..Default::default() }).is_err(), "đích trùng nguồn");
        assert_eq!(dich_cua(&f, &f, &CauHinhGhi { thu_muc: Some(goc.clone()), ..Default::default() }).unwrap(), goc.join("a.pdf"), "1 file: thư mục chọn ở trên vẫn được");
    }

    #[test]
    fn lo_10_trang_cho_ket_qua_giong_het_tung_trang() {
        let d = tam("lo10");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 23);
        let vung = [goc_tren_trai(), Vung { ap_trang: ApTrang::MotTrang(12), ..goc_tren_trai() }];
        let dung = AtomicBool::new(false);
        for xuat in [CauHinhXuat::default(), CauHinhXuat { nen_den_trang: true, dpi: 120, ..Default::default() }] {
            let tung = xoa_ghim_pdf_voi(&nguon, &VungChay::chi_vung(&vung), &TuyChon::default(), &xuat, TuyChonChay { lo_10: false }, &dung).unwrap();
            let lo = xoa_ghim_pdf_voi(&nguon, &VungChay::chi_vung(&vung), &TuyChon::default(), &xuat, TuyChonChay { lo_10: true }, &dung).unwrap();
            assert_eq!(tung.1, lo.1);
            assert_eq!(lo.1.trang_xu_ly, (0..23).step_by(2).chain([12]).collect::<std::collections::BTreeSet<u32>>().into_iter().collect::<Vec<_>>());
            assert!(tung.0 == lo.0, "nội dung PDF khác nhau");
        }
        assert_eq!(xoa_ghim_pdf_voi(&nguon, &VungChay::chi_vung(&vung), &TuyChon::default(), &CauHinhXuat::default(), TuyChonChay { lo_10: true }, &AtomicBool::new(true)).unwrap_err(), super::super::lo::DA_DUNG);
    }

    #[test]
    fn ghi_de_nguon_nguyen_tu_nhat_ky_theo_nguon_goc() {
        let d = tam("ghi_de");
        let kho = std::sync::Mutex::new(Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap());
        let a = d.join("a.pdf");
        tao_pdf(&a, 2);
        let id_s = id_file(&a).unwrap();
        let (vung, tc, xuat, dung) = ([goc_tren_trai()], TuyChon::default(), CauHinhXuat::default(), AtomicBool::new(false));
        let ma = kho_xg::ma_cau_hinh(&vung, &[], &tc, &xuat);
        xoa_ghim_file(&kho, &bang(&kho), &a, id_s, &a, &vung, &tc, &xuat, &dung).unwrap();
        assert!(std::fs::read_dir(&d).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "không sót file tạm");
        let id_r1 = id_file(&a).unwrap();
        assert_ne!(id_r1, id_s);
        let b = bang(&kho);
        assert_eq!(b.get(&id_r1), Some(&id_s), "kết quả → nguồn gốc");
        let nk = kho_xg::doc_nhat_ky(&mut kho.lock().unwrap(), id_goc(&b, id_r1));
        assert_eq!(trang_thai(nk.as_ref(), Some(id_r1), ma), TrangThai::DaXoa { dung_cau_hinh: true });
        // Chạy lại trên file đã ghi đè (id hiện tại là kết quả): không báo "nguồn khác", nhật ký vẫn khoá nguồn gốc
        xoa_ghim_file(&kho, &b, &a, id_r1, &a, &vung, &tc, &xuat, &dung).unwrap();
        let id_r2 = id_file(&a).unwrap();
        let b = bang(&kho);
        assert_eq!(b.get(&id_r2), Some(&id_s));
        assert_eq!(b.len(), 1, "chỉ 1 nhật ký — khoá nguồn gốc, không thêm nhật ký theo id kết quả");
    }

    fn bang(kho: &std::sync::Mutex<Kho>) -> std::collections::HashMap<Id, Id> {
        kho_xg::nguon_theo_ket_qua(&mut kho.lock().unwrap())
    }

    #[test]
    fn ghi_ket_qua_nhat_ky_trang_thai_va_khong_de_ket_qua_nguon_khac() {
        let d = tam("file");
        let kho = std::sync::Mutex::new(Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap());
        let (a, b) = (d.join("nguon/a.pdf"), d.join("nguon2/a.pdf"));
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::fs::create_dir_all(b.parent().unwrap()).unwrap();
        tao_pdf(&a, 1);
        tao_pdf(&b, 2);
        let (id_a, id_b) = (id_file(&a).unwrap(), id_file(&b).unwrap());
        let dich = d.join("ra/a.pdf");
        let (vung, tc, xuat, dung) = ([goc_tren_trai()], TuyChon::default(), CauHinhXuat::default(), AtomicBool::new(false));
        let kq = xoa_ghim_file(&kho, &bang(&kho), &a, id_a, &dich, &vung, &tc, &xuat, &dung).unwrap();
        assert_eq!(kq.trang_xu_ly, vec![0]);
        assert!(std::fs::read_dir(dich.parent().unwrap()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "không sót file tạm");
        let nk = kho_xg::doc_nhat_ky(&mut kho.lock().unwrap(), id_a).unwrap();
        let ma = kho_xg::ma_cau_hinh(&vung, &[], &tc, &xuat);
        assert_eq!(trang_thai(Some(&nk), id_file(&dich), ma), TrangThai::DaXoa { dung_cau_hinh: true });
        assert_eq!(trang_thai(Some(&nk), id_file(&dich), ma ^ 1), TrangThai::DaXoa { dung_cau_hinh: false });
        assert_eq!(trang_thai(None, id_file(&dich), ma), TrangThai::ChuaXoa);
        // Nguồn khác cùng tên, cùng thư mục ra → không ghi đè
        let truoc = std::fs::read(&dich).unwrap();
        assert_eq!(xoa_ghim_file(&kho, &bang(&kho), &b, id_b, &dich, &vung, &tc, &xuat, &dung).unwrap_err(), LOI_NGUON_KHAC);
        assert_eq!(std::fs::read(&dich).unwrap(), truoc);
        // Chạy lại cùng nguồn → ghi đè được
        assert!(xoa_ghim_file(&kho, &bang(&kho), &a, id_a, &dich, &vung, &tc, &xuat, &dung).is_ok());
        // Xoá kết quả → "kết quả mất"
        std::fs::remove_file(&dich).unwrap();
        assert_eq!(trang_thai(Some(&nk), id_file(&dich), ma), TrangThai::KetQuaMat);
        // File hỏng → lỗi của file đó
        let hong = d.join("nguon/hong.pdf");
        std::fs::write(&hong, b"khong phai pdf").unwrap();
        assert!(xoa_ghim_file(&kho, &bang(&kho), &hong, (1, 1), &d.join("ra/hong.pdf"), &vung, &tc, &xuat, &dung).is_err());
        assert!(!d.join("ra/hong.pdf").exists());
    }

    // ---- Thao tác hình học theo trang ----

    use super::super::thao_tac::{KhungCat, LoaiThaoTac};

    fn xoay(ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang, gia_tri }
    }

    fn nghieng(ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang, gia_tri }
    }

    /// Khung giữ lại (tỉ lệ trang đã xoay 90°) áp mọi trang.
    fn khung_giu(x: f64, y: f64, rong: f64, cao: f64) -> Vung {
        Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang: ApTrang::TatCa, x, y, rong, cao, rong_px: 0, cao_px: 0, muc: 0 }
    }

    fn chay_vc(nguon: &Path, vc: &VungChay, tc: &TuyChon, lo_10: bool) -> (Vec<u8>, KetQuaFile) {
        xoa_ghim_pdf_voi(nguon, vc, tc, &CauHinhXuat { chat_luong: 95, ..Default::default() }, TuyChonChay { lo_10 }, &AtomicBool::new(false)).unwrap()
    }

    fn ghi(d: &Path, ten: &str, b: &[u8]) -> PathBuf {
        let p = d.join(ten);
        std::fs::write(&p, b).unwrap();
        p
    }

    fn goc_rotate(p: &Path, so: i32) -> i32 {
        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        doc.find_page(so).unwrap().get_dict_inheritable("Rotate").unwrap().map_or(0, |v| v.as_int().unwrap())
    }

    fn doc_mang(o: Option<mupdf::pdf::PdfObject>) -> Option<[f32; 4]> {
        let o = o?;
        let mut a = [0f32; 4];
        for (i, v) in a.iter_mut().enumerate() {
            *v = o.get_array(i as i32).unwrap().unwrap().as_float().unwrap();
        }
        Some(a)
    }

    fn hop_trang(p: &Path, khoa: &str) -> Option<[f32; 4]> {
        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        doc_mang(doc.find_page(0).unwrap().get_dict_inheritable(khoa).unwrap())
    }

    fn kho_trang(p: &Path, so: i32) -> (f32, f32) {
        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        let k = doc.load_page(so).unwrap().bounds().unwrap();
        (k.x1 - k.x0, k.y1 - k.y0)
    }

    #[test]
    fn chi_xoay_chep_trang_giu_anh_nhung_va_trang_chon_thang_moi() {
        let d = tam("chi_xoay");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 3);
        let (tt_chung, tt_rieng) = ([xoay(ApTrang::TatCa, 90)], [xoay(ApTrang::MotTrang(1), 180)]);
        let vc = VungChay { tt_chung: &tt_chung, tt_rieng: &tt_rieng, ..Default::default() };
        let (b, kq) = chay_vc(&nguon, &vc, &TuyChon::default(), false);
        let ra = ghi(&d, "ra.pdf", &b);
        assert_eq!((goc_rotate(&ra, 0), goc_rotate(&ra, 1), goc_rotate(&ra, 2)), (90, 180, 90), "Trang chọn 180° thắng Mọi 90°, không cộng dồn");
        for t in 1..=3 {
            assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&ra, t), crate::chung::pdf::cat::hash_anh_trang(&nguon, t), "trang {t}: ảnh nhúng giữ nguyên byte");
        }
        assert_eq!((kq.dpi, kq.trang_xu_ly.len(), kq.so_xoay, kq.so_trang_ra), (0, 0, 3, 3), "không vẽ lại");
        // Chỉ xoay: bộ lọc lô không đổi kết quả
        assert!(chay_vc(&nguon, &vc, &TuyChon::default(), true).0 == b);
    }

    /// PDF 1 trang khổ 600 × 800 (gốc MediaBox lệch), phủ lưới ô xám khác nhau để so vị trí; có `/Rotate`, `UserUnit`
    /// và 3 hộp phụ (Trim trùm khung, Bleed lớn hơn trang, Art ở góc).
    fn pdf_luoi(p: &Path, rotate: i32, user_unit: Option<f32>) {
        crate::chung::thu_nghiem::tao_pdf(p, 1);
        let mut doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        let mut trang = doc.find_page(0).unwrap();
        let mang = |doc: &PdfDocument, v: [f32; 4]| {
            let mut a = doc.new_array().unwrap();
            for x in v {
                a.array_push(doc.new_real(x).unwrap()).unwrap();
            }
            a
        };
        for (khoa, v) in [("MediaBox", [50.0, 20.0, 650.0, 820.0]), ("TrimBox", [120.0, 70.0, 580.0, 780.0]), ("BleedBox", [40.0, 10.0, 660.0, 830.0]), ("ArtBox", [50.0, 20.0, 60.0, 30.0])] {
            trang.dict_put(khoa, mang(&doc, v)).unwrap();
        }
        trang.dict_put("Rotate", doc.new_int(rotate).unwrap()).unwrap();
        if let Some(u) = user_unit {
            trang.dict_put("UserUnit", doc.new_real(u).unwrap()).unwrap();
        }
        let mut lenh = String::new();
        for i in 0..20 {
            for j in 0..20 {
                let g = ((i * 7 + j * 13) % 10) as f32 / 12.5;
                lenh += &format!("{g} {g} {g} rg {} {} 30 40 re f\n", 50 + 30 * i, 20 + 40 * j);
            }
        }
        let nd = doc.add_stream(&mupdf::Buffer::from_bytes(lenh.as_bytes()).unwrap(), None, false).unwrap();
        trang.dict_put("Contents", nd).unwrap();
        let mut b = Vec::new();
        doc.write_to(&mut b).unwrap();
        std::fs::write(p, b).unwrap();
    }

    #[test]
    fn chi_cat_dat_khung_dung_voi_xoay_nguon_goc_lech_hop_phu_va_user_unit() {
        let d = tam("chi_cat");
        // Khung mong muốn theo trang đã xoay; lưu theo trang gốc (chưa xoay thêm)
        let k = KhungCat { x: 0.25, y: 0.125, rong: 0.5, cao: 0.25 };
        for r0 in [0, 90, 180, 270] {
            for them in [0i16, 90, 180, 270] {
                for uu in [None, Some(2.0f32)] {
                    let nhan = format!("/Rotate {r0} + {them}°, UserUnit {uu:?}");
                    let (gx, gy, gr, gc) = super::super::thao_tac::khung_ve_goc((k.x, k.y, k.rong, k.cao), them as u16);
                    let vung = [khung_giu(gx, gy, gr, gc)];
                    let nguon = d.join("luoi.pdf");
                    pdf_luoi(&nguon, r0, uu);
                    let tt = [xoay(ApTrang::TatCa, them)];
                    // Đối chứng: chỉ xoay (không cắt); kết quả: xoay + cắt
                    let (b_ref, _) = chay_vc(&nguon, &VungChay { tt_chung: &tt, ..Default::default() }, &TuyChon::default(), false);
                    let (b_cat, kq) = chay_vc(&nguon, &VungChay { chung: &vung, tt_chung: &tt, ..Default::default() }, &TuyChon::default(), false);
                    let (p_ref, p_cat) = (ghi(&d, "ref.pdf", &b_ref), ghi(&d, "cat.pdf", &b_cat));
                    assert_eq!((kq.dpi, kq.trang_xu_ly.len(), kq.so_cat), (0, 0, 1), "{nhan}: chỉ cắt không vẽ lại");
                    // Khổ ra = khung × khổ đã xoay (MuPDF đã nhân UserUnit)
                    let (rw, rh) = kho_trang(&p_ref, 0);
                    let (cw, ch) = kho_trang(&p_cat, 0);
                    assert!((cw - rw * 0.5).abs() < 0.5 && (ch - rh * 0.25).abs() < 0.5, "{nhan}: khổ {cw}×{ch}, mong {}×{}", rw * 0.5, rh * 0.25);
                    // CropBox = MediaBox; hộp phụ nằm trong
                    let hop = hop_trang(&p_cat, "CropBox").unwrap();
                    assert_eq!(hop_trang(&p_cat, "MediaBox").unwrap(), hop, "{nhan}");
                    for khoa in ["TrimBox", "BleedBox", "ArtBox"] {
                        if let Some(h) = hop_trang(&p_cat, khoa) {
                            assert!(h[0] >= hop[0] - 1e-3 && h[1] >= hop[1] - 1e-3 && h[2] <= hop[2] + 1e-3 && h[3] <= hop[3] + 1e-3, "{nhan}: {khoa} {h:?} ngoài {hop:?}");
                        }
                    }
                    assert!(hop_trang(&p_cat, "TrimBox").is_some() && hop_trang(&p_cat, "BleedBox").is_some(), "{nhan}: hộp phụ trùm khung được giữ");
                    assert!(hop_trang(&p_cat, "ArtBox").is_none(), "{nhan}: ArtBox ở góc nằm ngoài khung → bỏ");
                    // Vị trí: ảnh trang cắt = vùng tương ứng của ảnh trang chỉ xoay (vẽ 72 dpi, lưới ô khác nhau)
                    let ve = |p: &Path| {
                        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
                        crate::chung::pdf::render::render_rgb(&doc.load_page(0).unwrap(), 72.0).unwrap()
                    };
                    let (a_ref, a_cat) = (ve(&p_ref), ve(&p_cat));
                    let (x0, y0) = ((k.x * a_ref.rong as f64).round() as usize, (k.y * a_ref.cao as f64).round() as usize);
                    assert_eq!((a_cat.rong, a_cat.cao), ((k.rong * a_ref.rong as f64).round() as usize, (k.cao * a_ref.cao as f64).round() as usize), "{nhan}");
                    let mut lech = 0u64;
                    for y in 0..a_cat.cao {
                        for x in 0..a_cat.rong {
                            let (i, j) = ((y * a_cat.rong + x) * 3, ((y0 + y) * a_ref.rong + x0 + x) * 3);
                            lech += a_cat.du_lieu[i].abs_diff(a_ref.du_lieu[j]) as u64;
                        }
                    }
                    let tb = lech as f64 / (a_cat.rong * a_cat.cao) as f64;
                    assert!(tb < 2.0, "{nhan}: lệch trung bình {tb}");
                }
            }
        }
    }

    #[test]
    fn chi_cat_giu_anh_nhung_va_chu_vector() {
        let d = tam("chi_cat_anh");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 2);
        let vung = [khung_giu(0.1, 0.1, 0.5, 0.5)];
        let (b, kq) = chay_vc(&nguon, &VungChay { chung: &vung, ..Default::default() }, &TuyChon::default(), true);
        let ra = ghi(&d, "ra.pdf", &b);
        for t in 1..=2 {
            assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&ra, t), crate::chung::pdf::cat::hash_anh_trang(&nguon, t));
        }
        assert!(kq.trang_xu_ly.is_empty() && kq.so_cat == 2);
        // Chữ vector vẫn trích được (trang chữ: khung phủ chỗ có chữ "Trang 1")
        let chu = d.join("chu.pdf");
        crate::chung::thu_nghiem::tao_pdf(&chu, 1);
        let (b, _) = chay_vc(&chu, &VungChay { chung: &[khung_giu(0.0, 0.0, 1.0, 0.5)], ..Default::default() }, &TuyChon::default(), false);
        let doc = PdfDocument::open(ghi(&d, "chu_ra.pdf", &b).to_str().unwrap()).unwrap();
        let van_ban = doc.load_page(0).unwrap().text(mupdf::TextExtractOptions::default()).unwrap();
        assert!(van_ban.contains("Trang 1"), "chữ vector còn: {van_ban:?}");
    }

    #[test]
    fn nghieng_cat_ra_khung_dung_va_phan_ho_to_nen_trang_hoac_nen_trang_cua_nguon() {
        let d = tam("nghieng");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 1);
        // Xoay 90° + nghiêng 10°, giữ nửa rộng × 1/4 cao của trang đã xoay (203,76 × 144 điểm); khung lưu theo trang gốc
        let (gx, gy, gr, gc) = super::super::thao_tac::khung_ve_goc((0.0, 0.0, 0.5, 0.25), 90);
        let (tt, vung) = ([xoay(ApTrang::TatCa, 90), nghieng(ApTrang::TatCa, 100)], [khung_giu(gx, gy, gr, gc)]);
        let vc = VungChay { chung: &vung, tt_chung: &tt, ..Default::default() };
        let pixel_goc = |tc: &TuyChon| {
            let (b, kq) = chay_vc(&nguon, &vc, tc, false);
            assert_eq!((kq.trang_xu_ly.clone(), kq.so_nghieng, kq.so_xoay, kq.so_cat), (vec![0], 1, 1, 1));
            let ra = ghi(&d, "ra.pdf", &b);
            let (w, h) = kho_trang(&ra, 0);
            assert!((w - 101.88).abs() < 0.01 && (h - 36.0).abs() < 0.01, "khổ ra = khung × khổ đã xoay: {w}×{h}");
            let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
            let a = crate::chung::pdf::render::render_rgb(&doc.load_page(0).unwrap(), 72.0).unwrap();
            [a.du_lieu[0], a.du_lieu[1], a.du_lieu[2]]
        };
        // Góc trên trái hở do nghiêng: nền trắng → trắng; không thì màu nền ảnh (235, 233, 228), không viền tối
        assert!(pixel_goc(&TuyChon { nen_trang: true, ..Default::default() }).iter().all(|&v| v >= 250));
        let mau = pixel_goc(&TuyChon::default());
        assert!(mau[0].abs_diff(235) <= 6 && mau[1].abs_diff(233) <= 6 && mau[2].abs_diff(228) <= 6, "màu hở {mau:?}");
    }

    #[test]
    fn trang_gan_trang_bi_bo_thu_tu_trang_ra_dung_ca_khi_vung_xoa_va_lo() {
        let d = tam("bo_trang");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 5);
        // Vùng xoá trang lẻ (0, 2, 4); bỏ trang 0 và 3; trang 2 xoay 90° (vẽ lại)
        let (tt, bo) = ([xoay(ApTrang::MotTrang(2), 90)], [0u32, 3]);
        let vc = VungChay { chung: &[goc_tren_trai()], tt_rieng: &tt, trang_trang: &bo, ..Default::default() };
        let (b_tung, kq) = chay_vc(&nguon, &vc, &TuyChon::default(), false);
        let (b_lo, _) = chay_vc(&nguon, &vc, &TuyChon::default(), true);
        assert!(b_tung == b_lo);
        assert_eq!((kq.so_trang, kq.so_trang_ra, kq.trang_xu_ly.clone()), (5, 3, vec![2, 4]));
        let ra = ghi(&d, "ra.pdf", &b_tung);
        let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        assert_eq!(doc.page_count().unwrap(), 3);
        // Thứ tự ra: nguồn 1 (chép), nguồn 2 (vẽ, xoay 90° → khổ đổi chỗ), nguồn 4 (vẽ)
        assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&ra, 1), crate::chung::pdf::cat::hash_anh_trang(&nguon, 2));
        let (w, h) = kho_trang(&ra, 1);
        assert!((w - 203.76).abs() < 0.01 && (h - 144.0).abs() < 0.01, "{w}×{h}");
        assert_ne!(crate::chung::pdf::cat::hash_anh_trang(&ra, 3), crate::chung::pdf::cat::hash_anh_trang(&nguon, 5));
    }

    #[test]
    fn lo_ha_con_4_khi_co_nghieng_va_ma_cau_hinh_khong_doi_khi_khong_thao_tac() {
        assert_eq!((co_lo(false, false), co_lo(false, true), co_lo(true, false), co_lo(true, true)), (1, 1, LO_TRANG, LO_TRANG_NGHIENG));
        assert_eq!(LO_TRANG_NGHIENG, 4);
        let (vung, tc, xuat) = ([goc_tren_trai()], TuyChon::default(), CauHinhXuat::default());
        let vc = VungChay::chi_vung(&vung);
        assert_eq!(vc.ma_cau_hinh(&tc, &xuat), kho_xg::ma_cau_hinh(&vung, &[], &tc, &xuat), "không thao tác → mã như cũ");
        let tt = [xoay(ApTrang::TatCa, 90)];
        assert_ne!(VungChay { tt_chung: &tt, ..vc }.ma_cau_hinh(&tc, &xuat), vc.ma_cau_hinh(&tc, &xuat));
        // Chung rồi riêng: đổi chỗ chung / riêng cùng danh sách → cùng mã (thứ tự nối cố định)
        let (a, b) = ([xoay(ApTrang::TatCa, 90)], [nghieng(ApTrang::TatCa, 30)]);
        assert_eq!(VungChay { tt_chung: &a, tt_rieng: &b, ..vc }.ma_cau_hinh(&tc, &xuat), VungChay { tt_chung: &[a[0], b[0]], ..vc }.ma_cau_hinh(&tc, &xuat));
    }
    #[test]
    fn ma_cau_hinh_trang_bo_khong_doi_khi_rong_doi_theo_nhan_khong_theo_thu_tu() {
        let (vung, tc, xuat) = ([goc_tren_trai()], TuyChon::default(), CauHinhXuat::default());
        let vc = VungChay::chi_vung(&vung);
        assert_eq!(VungChay { trang_trang: &[], ..vc }.ma_cau_hinh(&tc, &xuat), kho_xg::ma_cau_hinh(&vung, &[], &tc, &xuat), "không trang bỏ → mã như cũ");
        let ma = |bo: &[u32]| VungChay { trang_trang: bo, ..vc }.ma_cau_hinh(&tc, &xuat);
        assert_ne!(ma(&[2]), ma(&[]));
        assert_ne!(ma(&[2]), ma(&[3]));
        assert_ne!(ma(&[2]), ma(&[2, 3]));
        assert_eq!(ma(&[3, 2]), ma(&[2, 3, 3]), "thứ tự / trùng không đổi mã");
    }

    #[test]
    fn bo_het_trang_bao_loi_ro_khong_ghi_pdf_rong() {
        let d = tam("bo_het");
        let nguon = d.join("a.pdf");
        tao_pdf(&nguon, 2);
        let vc = VungChay { trang_trang: &[0, 1], ..Default::default() };
        let loi = xoa_ghim_pdf_voi(&nguon, &vc, &TuyChon::default(), &CauHinhXuat::default(), TuyChonChay::default(), &AtomicBool::new(false)).unwrap_err();
        assert!(loi.contains("mọi trang đều bị bỏ"), "{loi}");
    }

    #[test]
    fn tu_nghieng_do_luu_kho_dung_lai_va_nghieng_tay_thang_tu_dong() {
        use super::super::nghieng::{do_nghieng_trang, mau};
        let d = tam("tu_nghieng");
        let kho = std::sync::Mutex::new(Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap());
        let nguon = d.join("a.pdf");
        // Trang 0 nghiêng +3°, trang 1 thẳng, trang 2 nghiêng −2°
        mau::ghi_pdf(&nguon, &[(mau::noi_dung_chu(3.0), 0), (mau::noi_dung_chu(0.0), 0), (mau::noi_dung_chu(-2.0), 0)]);
        let id = id_file(&nguon).unwrap();
        let (tc, xuat, dung) = (TuyChon { tu_nghieng: true, ..Default::default() }, CauHinhXuat::default(), AtomicBool::new(false));
        let chay = |vc: &VungChay, ra: &str| xoa_ghim_file_voi(&kho, &bang(&kho), &nguon, id, &d.join(ra), vc, &tc, &xuat, TuyChonChay::default(), &dung).unwrap();
        let da_do = || kho_xg::doc_nghieng(&mut kho.lock().unwrap(), id);
        // Lượt 1: đo, lưu cả trang đo ra 0, nghiêng 2 trang, trang ra thẳng lại
        let kq = chay(&VungChay::default(), "ra1.pdf");
        assert_eq!((kq.so_trang_ra, kq.so_nghieng), (3, 2));
        let g = da_do().expect("đã lưu góc đo").trang;
        assert_eq!(g.keys().copied().collect::<Vec<_>>(), vec![0, 1, 2], "lưu cả trang đo ra 0");
        assert!((g[&0] as f64 / 10.0 - 3.0).abs() <= 0.2 && g[&1] == 0 && (g[&2] as f64 / 10.0 + 2.0).abs() <= 0.2, "{g:?}");
        let thang = |ra: &str, so: i32| do_nghieng_trang(&mupdf::Document::open(d.join(ra).to_str().unwrap()).unwrap().load_page(so).unwrap()).unwrap().abs();
        assert!(thang("ra1.pdf", 0) <= 3 && thang("ra1.pdf", 2) <= 3, "trang ra đã thẳng lại");
        // Lượt 2 dùng góc đã lưu, không đo lại: sửa góc trang 0 về 0 trong kho → chỉ còn trang 2 nghiêng
        let mut da = da_do().unwrap();
        da.trang.insert(0, 0);
        kho_xg::ghi_nghieng(&mut kho.lock().unwrap(), id, &da);
        assert_eq!(chay(&VungChay::default(), "ra2.pdf").so_nghieng, 1, "góc lấy từ kho");
        // Nghiêng tay thắng tự động (kể cả tay đặt 0°) và trang đó không cần đo
        kho_xg::ghi_nghieng(&mut kho.lock().unwrap(), id, &kho_xg::DoNghieng::default());
        let tay = [nghieng(ApTrang::MotTrang(1), 100), nghieng(ApTrang::MotTrang(2), 0)];
        let vc = VungChay { tt_rieng: &tay, ..Default::default() };
        let kq = chay(&vc, "ra3.pdf");
        assert_eq!(kq.so_nghieng, 2, "trang 0 tự động +3°, trang 1 tay 10°, trang 2 tay 0° thắng −2° tự động");
        assert_eq!(da_do().unwrap().trang.keys().copied().collect::<Vec<_>>(), vec![0], "trang có nghiêng tay không đo / không lưu");
        // Xoay 90° chạy trước nghiêng: góc đo theo ảnh đã xoay, không lưu (hướng xoay đổi được sau này)
        let xoay_ct = [xoay(ApTrang::MotTrang(0), 90)];
        kho_xg::ghi_nghieng(&mut kho.lock().unwrap(), id, &kho_xg::DoNghieng::default());
        chay(&VungChay { tt_rieng: &xoay_ct, trang_trang: &[1, 2], ..Default::default() }, "ra4.pdf");
        assert!(!da_do().is_some_and(|x| x.trang.contains_key(&0)), "trang xoay 90° không lưu góc");
        // Tắt Tự chỉnh nghiêng: không đo, không nghiêng
        let tat = TuyChon::default();
        let kq = xoa_ghim_file_voi(&kho, &bang(&kho), &nguon, id, &d.join("ra5.pdf"), &VungChay::default(), &tat, &xuat, TuyChonChay::default(), &dung).unwrap();
        assert_eq!(kq.so_nghieng, 0);
    }

    // ---- PDF 2 lớp ----

    /// PDF 1 trang 144 × 203,76 điểm: ảnh scan JPEG xám (vết ghim góc trên trái) + lớp chữ OCR ẩn "SOHOA" tại
    /// x = 20, đường chân chữ y = 150 (toạ độ PDF), cỡ 10.
    fn tao_pdf_2_lop(p: &Path) {
        let (w, h) = (200u16, 283u16);
        let mut xam = vec![235u8; w as usize * h as usize];
        for y in 8..20 {
            for x in 8..30 {
                xam[y * w as usize + x] = 140;
            }
        }
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 95).encode(&xam, w, h, jpeg_encoder::ColorType::Luma).unwrap();
        let mut t = crate::chung::pdf::pdf_mau::TaoPdf::moi();
        let cha = t.cap();
        let anh = t.luong(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode"), &jpeg);
        let font = t.them("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
        let nd = t.luong("", b"q 144 0 0 203.76 0 0 cm /Im0 Do Q BT 3 Tr /F1 10 Tf 20 150 Td (SOHOA) Tj ET");
        let trang = t.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 144 203.76] /Resources << /XObject << /Im0 {anh} 0 R >> /Font << /F1 {font} 0 R >> >> /Contents {nd} 0 R >>"));
        std::fs::write(p, t.ket_thuc(cha, &[trang], "")).unwrap();
    }

    /// Tâm hộp chữ `chu` trên trang 1 (toạ độ hiển thị, điểm).
    fn tam_chu(doc: &PdfDocument, chu: &str) -> Option<(f32, f32)> {
        let q = doc.load_page(0).unwrap().search(chu, 1).unwrap();
        q.iter().next().map(|q| ((q.ul.x + q.lr.x) / 2.0, (q.ul.y + q.lr.y) / 2.0))
    }

    #[test]
    fn pdf_2_lop_giu_lop_chu_khi_ve_lai_trang_o_dung_cho_ke_ca_xoay_nghieng_cat() {
        let d = tam("hai_lop");
        let nguon = d.join("a.pdf");
        tao_pdf_2_lop(&nguon);
        let goc = tam_chu(&PdfDocument::open(nguon.to_str().unwrap()).unwrap(), "SOHOA").expect("nguồn có chữ");
        let vung = [Vung { ap_trang: ApTrang::TatCa, ..goc_tren_trai() }];
        // Chỉ xoá
        let (b, kq) = chay_vc(&nguon, &VungChay { chung: &vung, ..Default::default() }, &TuyChon::default(), false);
        assert_eq!(kq.trang_xu_ly, vec![0], "trang được vẽ lại");
        let ra = ghi(&d, "ra.pdf", &b);
        let doc = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        let c = tam_chu(&doc, "SOHOA").expect("lớp chữ còn sau xoá ghim");
        assert!((c.0 - goc.0).abs() < 1.0 && (c.1 - goc.1).abs() < 1.0, "đúng chỗ: {c:?} ≠ {goc:?}");
        assert_eq!(crate::chung::pdf::cat::hash_anh_trang(&ra, 1).len(), 1, "chỉ ảnh mới, không kéo ảnh gốc theo lớp chữ");
        let fm = doc.find_page(0).unwrap().get_dict("Resources").unwrap().unwrap().get_dict("XObject").unwrap().unwrap().get_dict("Fm0").unwrap().expect("có Form lớp chữ");
        let res_fm = fm.get_dict("Resources").unwrap().expect("Form có tài nguyên");
        assert!(res_fm.get_dict("Font").unwrap().is_some(), "Form giữ font");
        assert!(res_fm.get_dict("XObject").unwrap().is_none_or(|x| x.dict_len().unwrap() == 0), "Form không mang ảnh gốc");
        // Chữ vẫn ẩn: vùng chữ trên ảnh vẽ ra không có nét đen
        let anh = crate::chung::pdf::render::render_rgb(&doc.load_page(0).unwrap(), 72.0).unwrap();
        let toi = (44..56).flat_map(|y| (20..50).map(move |x| (y, x))).filter(|&(y, x)| anh.du_lieu[(y * anh.rong + x) * 3] < 150).count();
        assert_eq!(toi, 0, "chữ OCR phải ẩn");
        // Xoay 90° + cắt: chữ theo đúng biến đổi của ảnh
        let tt = [xoay(ApTrang::TatCa, 90)];
        let (gx, gy, gr, gc) = super::super::thao_tac::khung_ve_goc((0.5, 0.0, 0.5, 1.0), 90);
        let vung_cat = [vung[0].clone(), khung_giu(gx, gy, gr, gc)];
        let (b, _) = chay_vc(&nguon, &VungChay { chung: &vung_cat, tt_chung: &tt, ..Default::default() }, &TuyChon::default(), false);
        let doc = PdfDocument::open(ghi(&d, "xoay.pdf", &b).to_str().unwrap()).unwrap();
        let c = tam_chu(&doc, "SOHOA").expect("lớp chữ còn sau xoay + cắt");
        // Xoay 90° theo kim đồng hồ: (x, y) → (203,76 − y, x); cắt bỏ nửa trái (101,88 điểm)
        let mong = (203.76 - goc.1 - 101.88, goc.0);
        assert!((c.0 - mong.0).abs() < 1.5 && (c.1 - mong.1).abs() < 1.5, "xoay + cắt: {c:?} ≠ {mong:?}");
        // Nghiêng: chữ còn, lệch theo góc quanh tâm
        let tt = [nghieng(ApTrang::TatCa, 50)];
        let (b, _) = chay_vc(&nguon, &VungChay { chung: &vung, tt_chung: &tt, ..Default::default() }, &TuyChon::default(), false);
        let doc = PdfDocument::open(ghi(&d, "nghieng.pdf", &b).to_str().unwrap()).unwrap();
        let c = tam_chu(&doc, "SOHOA").expect("lớp chữ còn sau nghiêng");
        let (cx, cy, (sin, cos)) = (72.0f32, 101.88f32, 5f32.to_radians().sin_cos());
        let mong = (cx + (goc.0 - cx) * cos - (goc.1 - cy) * sin, cy + (goc.0 - cx) * sin + (goc.1 - cy) * cos);
        assert!((c.0 - mong.0).abs() < 1.5 && (c.1 - mong.1).abs() < 1.5, "nghiêng: {c:?} ≠ {mong:?}");
    }

    #[test]
    fn ep_an_doi_moi_che_do_chu_thanh_an_giu_chuoi_nguyen() {
        let ra = crate::chung::pdf::lop_chu::ep_an(b"BT 0 Tr /F1 9 Tf (a Tr \\) BT) Tj ET");
        assert_eq!(ra, b"BT 3 Tr 3 Tr /F1 9 Tf (a Tr \\) BT) Tj ET");
    }
}
