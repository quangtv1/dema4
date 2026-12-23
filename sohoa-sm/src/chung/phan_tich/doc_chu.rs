//! Đọc chữ in ở dải đầu trang scan bằng PP-OCRv6 tiny (2 mô hình ONNX nhúng trong exe: tìm dòng chữ, đọc chữ).
//! Mô hình đọc chữ thay được bằng gói tải về cùng họ PaddleOCR CTC (`goi_mo_hinh_chu`): thông số khác nhau giữa các
//! mô hình (thứ tự màu, cao dòng, rộng tối đa, lớp dấu cách) nằm ở `ThongSoDoc`. Nạp xong luôn đọc thử dòng mẫu.
//!
//! Chỉ đọc `DAI_DAU` chiều cao trang tính từ mép trên (nơi có quốc hiệu, ngày tháng, tên loại văn bản), lấy thẳng từ
//! ảnh trang đã render cho các bước khác — không render thêm. Trang coi như đã đứng thẳng: mỗi dòng chữ là 1 hộp
//! thẳng (không xoay hộp), đủ cho chữ in của văn bản hành chính.
//! Bộ mẫu 377 (440 trang, 180 trang đầu văn bản): trang đầu văn bản nào cũng đọc ra quốc hiệu, ~0,2 giây/trang/lõi.

use super::khop_tu::chuan;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;

static MO_HINH_DO: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_do_v6_tiny.onnx"));
static MO_HINH_DOC: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_doc_v6_tiny.onnx"));
static TU_DIEN: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_tu_dien_v6.txt"));
/// Ảnh dòng "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM" (PNG xám cao 48, font Google Sans Flex) để thử mô hình lúc nạp.
static DONG_THU: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_dong_thu.png"));
const CHU_THU: &str = "CONGHOAXAHOICHUNGHIAVIETNAM";

/// Phần chiều cao trang (từ mép trên) được đọc chữ.
pub const DAI_DAU: f32 = 0.3;
/// Bề rộng ảnh đưa vào mô hình tìm dòng chữ (trang A5 scan nhỏ cũng được phóng lên cỡ này).
const RONG_DO: usize = 1024;
const CAO_DO_TOI_DA: usize = 1536;
const SO_DONG_TOI_DA: usize = 80;
/// Đọc cả trang: ảnh vào mô hình tìm dòng rộng hơn (chữ nhỏ trang A4), tối đa bấy nhiêu dòng. 1280 tìm đủ dòng như
/// 1600 mà nhanh hơn ~40 % (đo trang A4 200 dpi 35 dòng: 0,43 s so với 0,70 s); phần lớn thời gian là đọc dòng.
const RONG_DO_CA_TRANG: usize = 1280;
const CAO_DO_CA_TRANG_TOI_DA: usize = 2560;
const SO_DONG_CA_TRANG_TOI_DA: usize = 400;
/// Điểm ảnh từ mức này là chữ; hộp có trung bình dưới `NGUONG_HOP` bị bỏ; hộp nới thêm `NOI_HOP` × diện tích / chu vi.
const NGUONG_DIEM: f32 = 0.3;
const NGUONG_HOP: f32 = 0.5;
const NOI_HOP: f32 = 1.6;
/// Dòng đọc ra ngắn hơn bấy nhiêu ký tự (sau chuẩn hoá) là nhiễu, không giữ.
const DONG_NGAN_NHAT: usize = 3;

/// Thông số đưa ảnh dòng vào mô hình đọc chữ (khác nhau giữa các mô hình cùng họ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ThongSoDoc {
    /// Kênh màu theo thứ tự B, G, R (mô hình huấn luyện bằng Paddle gốc) thay cho R, G, B.
    pub bgr: bool,
    /// Chiều cao ảnh dòng (điểm ảnh).
    pub cao: usize,
    /// Bề rộng ảnh dòng tối đa; dòng dài hơn bị bóp lại.
    pub rong_toi_da: usize,
    /// Lớp cuối của đầu ra là dấu cách (không có trong từ điển).
    pub dau_cach_cuoi: bool,
}

impl ThongSoDoc {
    /// Mô hình nhúng trong exe (PP-OCRv6 tiny).
    pub const NHUNG: Self = Self { bgr: false, cao: 48, rong_toi_da: 1280, dau_cach_cuoi: true };
}

/// Phiên chạy 2 mô hình; mỗi luồng giữ 1 phiên riêng.
pub struct MoHinhChu {
    tim: Session,
    doc: Session,
    /// Ký tự theo lớp đầu ra: 0 = trống, cuối = dấu cách (nếu `ts.dau_cach_cuoi`).
    ky_tu: Vec<char>,
    ts: ThongSoDoc,
}

fn phien(du_lieu: &[u8]) -> Result<Session, String> {
    Session::builder()
        .and_then(|b| b.with_optimization_level(GraphOptimizationLevel::Level3))
        .and_then(|b| b.with_intra_threads(1))
        .and_then(|b| b.commit_from_memory(du_lieu))
        .map_err(|e| e.to_string())
}

impl MoHinhChu {
    /// Mô hình nhúng trong exe.
    pub fn nap() -> Result<Self, String> {
        Self::nap_tu(MO_HINH_DOC, TU_DIEN, ThongSoDoc::NHUNG)
    }

    /// Mô hình tìm dòng nhúng + mô hình đọc chữ `doc` (ONNX) với từ điển `tu_dien` (mỗi dòng 1 ký tự). Từ chối khi số
    /// lớp đầu ra không khớp từ điển hoặc không đọc được dòng mẫu.
    pub fn nap_tu(doc: &[u8], tu_dien: &str, ts: ThongSoDoc) -> Result<Self, String> {
        if ts.cao < 16 || ts.rong_toi_da < ts.cao {
            return Err(format!("thông số mô hình sai: cao {}, rộng tối đa {}", ts.cao, ts.rong_toi_da));
        }
        let mut ky_tu = vec!['\0'];
        ky_tu.extend(tu_dien.lines().filter_map(|d| d.trim_end_matches(['\r', '\n']).chars().next()));
        if ts.dau_cach_cuoi {
            ky_tu.push(' ');
        }
        let doc = phien(doc)?;
        if let Some(&so_lop) = doc.outputs.first().and_then(|o| o.output_type.tensor_shape()).and_then(|s| s.last()) {
            if so_lop > 0 && so_lop as usize != ky_tu.len() {
                return Err(format!("mô hình có {so_lop} lớp nhưng từ điển cho {} lớp", ky_tu.len()));
            }
        }
        let mut mh = Self { tim: phien(MO_HINH_DO)?, doc, ky_tu, ts };
        mh.thu()?;
        Ok(mh)
    }

    /// Đọc dòng mẫu nhúng; sau khi bỏ dấu phải gần đúng "CONG HOA XA HOI CHU NGHIA VIET NAM" (sai ≤ 1/4 như so từ khoá).
    fn thu(&mut self) -> Result<(), String> {
        let (rgb, rong, cao) = giai_png_xam(DONG_THU)?;
        let doc = chuan(&self.doc_dong(&rgb, rong, cao, [0.0, 0.0, rong as f32, cao as f32])?);
        if super::khop_tu::tim_mo(CHU_THU.as_bytes(), doc.as_bytes()).is_none() {
            return Err(format!("mô hình đọc sai dòng mẫu (ra \"{doc}\")"));
        }
        Ok(())
    }

    /// Đọc 1 dòng chữ ở vùng `v` `[x0, y0, x1, y1]` của ảnh RGB: chuỗi thô (giữ dấu, NFC theo từ điển).
    fn doc_dong(&mut self, rgb: &[u8], rong: usize, cao: usize, v: [f32; 4]) -> Result<String, String> {
        let (w, c) = (v[2] - v[0], v[3] - v[1]);
        let cao_dong = self.ts.cao;
        let rong_dong = ((cao_dong as f32 * w / c).ceil() as usize).clamp(16, self.ts.rong_toi_da);
        let x = Tensor::from_array(([1usize, 3, cao_dong, rong_dong], lay_mau(rgb, rong, cao, v, rong_dong, cao_dong, self.ts.bgr))).map_err(|e| e.to_string())?;
        let kq = self.doc.run(ort::inputs![x]).map_err(|e| e.to_string())?;
        let (_, p) = kq[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        Ok(giai_ma_ctc(p, &self.ky_tu))
    }

    /// Các dòng chữ ở dải đầu trang của ảnh RGB, đã chuẩn hoá để so từ khoá (`khop_tu::chuan`: bỏ dấu, chữ hoa, chỉ
    /// A–Z và 0–9), mỗi dòng cách nhau `\n`, theo thứ tự trên xuống rồi trái sang phải.
    pub fn doc_dai_dau(&mut self, rgb: &[u8], rong: usize, cao: usize) -> Result<String, String> {
        let cao_dai = ((cao as f32 * DAI_DAU).round() as usize).min(cao);
        let mut hop = self.tim_dong(rgb, rong, cao, cao_dai, RONG_DO, CAO_DO_TOI_DA)?;
        hop.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
        let mut ra = String::new();
        for v in hop.into_iter().take(SO_DONG_TOI_DA) {
            let dong = chuan(&self.doc_dong(rgb, rong, cao, v)?);
            if dong.len() >= DONG_NGAN_NHAT {
                if !ra.is_empty() {
                    ra.push('\n');
                }
                ra.push_str(&dong);
            }
        }
        Ok(ra)
    }

    /// Mọi dòng chữ của cả trang (ảnh RGB), giữ dấu, theo thứ tự đọc (hàng trên xuống, trong hàng trái sang phải).
    /// Dùng cho lớp chữ PDF 2 lớp và lớp chữ ở hộp Xem lớn; trang coi như đã đứng thẳng.
    pub fn doc_ca_trang(&mut self, rgb: &[u8], rong: usize, cao: usize) -> Result<Vec<DongChu>, String> {
        let mut hop = self.tim_dong(rgb, rong, cao, cao, RONG_DO_CA_TRANG, CAO_DO_CA_TRANG_TOI_DA)?;
        thu_tu_doc(&mut hop);
        let mut ra = Vec::new();
        for v in hop.into_iter().take(SO_DONG_CA_TRANG_TOI_DA) {
            let chu = self.doc_dong(rgb, rong, cao, v)?;
            let chu = chu.split_whitespace().collect::<Vec<_>>().join(" ");
            if chu.chars().any(|c| c.is_alphanumeric()) {
                ra.push(DongChu { hop: v, chu });
            }
        }
        Ok(ra)
    }

    /// Hộp các dòng chữ ngang (điểm ảnh của ảnh gốc) trong dải `cao_vung` từ mép trên; ảnh đưa vào mô hình tìm dòng rộng
    /// `rong_do`, cao theo tỷ lệ (bội 32, tối đa `cao_toi_da`). Bỏ hộp quá nhỏ / dựng đứng.
    fn tim_dong(&mut self, rgb: &[u8], rong: usize, cao: usize, cao_vung: usize, rong_do: usize, cao_toi_da: usize) -> Result<Vec<[f32; 4]>, String> {
        if rong < 32 || cao_vung < 16 || rgb.len() < rong * cao * 3 {
            return Ok(Vec::new());
        }
        let h = (((cao_vung * rong_do) as f32 / rong as f32 / 32.0).round() as usize).max(1).min(cao_toi_da / 32) * 32;
        let vung = [0.0, 0.0, rong as f32, cao_vung as f32];
        let x = Tensor::from_array(([1usize, 3, h, rong_do], lay_mau(rgb, rong, cao, vung, rong_do, h, false))).map_err(|e| e.to_string())?;
        let hop = {
            let ra = self.tim.run(ort::inputs![x]).map_err(|e| e.to_string())?;
            let (_, p) = ra[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
            if p.len() != rong_do * h {
                return Err(format!("mô hình tìm chữ trả {} điểm, cần {}", p.len(), rong_do * h));
            }
            tim_hop(p, rong_do, h)
        };
        let (sx, sy) = (rong as f32 / rong_do as f32, cao_vung as f32 / h as f32);
        Ok(hop
            .into_iter()
            .map(|b| [(b[0] * sx).floor().max(0.0), (b[1] * sy).floor().max(0.0), (b[2] * sx).ceil().min(rong as f32), (b[3] * sy).ceil().min(cao_vung as f32)])
            // Hộp quá nhỏ hoặc dựng đứng (vết bẩn, nét kẻ dọc, chữ in dọc lề) không phải dòng chữ ngang
            .filter(|v| {
                let (w, c) = (v[2] - v[0], v[3] - v[1]);
                w >= 8.0 && c >= 8.0 && c <= w * 1.5
            })
            .collect())
    }
}

/// 1 dòng chữ đọc được: hộp `[x0, y0, x1, y1]` (điểm ảnh của ảnh đưa vào) + chữ (giữ dấu, khoảng trắng gọn).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DongChu {
    pub hop: [f32; 4],
    pub chu: String,
}

/// Xếp hộp theo thứ tự đọc: gom thành hàng (chồng nhau ≥ 1/2 chiều cao hộp thấp hơn), hàng trên xuống, trong hàng trái sang phải.
fn thu_tu_doc(hop: &mut Vec<[f32; 4]>) {
    hop.sort_by(|a, b| (a[1] + a[3]).total_cmp(&(b[1] + b[3])));
    let mut hang: Vec<Vec<[f32; 4]>> = Vec::new();
    for h in hop.drain(..) {
        let cung = hang.last().is_some_and(|r| {
            r.iter().any(|o| {
                let chong = h[3].min(o[3]) - h[1].max(o[1]);
                chong >= 0.5 * (h[3] - h[1]).min(o[3] - o[1])
            })
        });
        match hang.last_mut() {
            Some(r) if cung => r.push(h),
            _ => hang.push(vec![h]),
        }
    }
    for mut r in hang {
        r.sort_by(|a, b| a[0].total_cmp(&b[0]));
        hop.extend(r);
    }
}

/// Lấy vùng `[x0, y0, x1, y1]` (điểm ảnh) của ảnh RGB thành tensor CHW `rong_ra` × `cao_ra`, nội suy song tuyến tính,
/// chuẩn hoá (x/255 − 0,5)/0,5; `bgr` = đảo kênh ra theo thứ tự B, G, R.
fn lay_mau(rgb: &[u8], rong: usize, cao: usize, vung: [f32; 4], rong_ra: usize, cao_ra: usize, bgr: bool) -> Vec<f32> {
    let n = rong_ra * cao_ra;
    let mut ra = vec![0f32; 3 * n];
    let (bx, by) = ((vung[2] - vung[0]) / rong_ra as f32, (vung[3] - vung[1]) / cao_ra as f32);
    // Toạ độ nguồn của từng cột: (điểm trái, điểm phải, trọng số điểm phải)
    let cot: Vec<(usize, usize, f32)> = (0..rong_ra)
        .map(|j| {
            let x = (vung[0] + (j as f32 + 0.5) * bx - 0.5).clamp(0.0, (rong - 1) as f32);
            let x0 = x as usize;
            (x0 * 3, (x0 + 1).min(rong - 1) * 3, x - x0 as f32)
        })
        .collect();
    for i in 0..cao_ra {
        let y = (vung[1] + (i as f32 + 0.5) * by - 0.5).clamp(0.0, (cao - 1) as f32);
        let y0 = y as usize;
        let ty = y - y0 as f32;
        let (d0, d1) = (&rgb[y0 * rong * 3..], &rgb[(y0 + 1).min(cao - 1) * rong * 3..]);
        for (j, &(a, b, tx)) in cot.iter().enumerate() {
            for k in 0..3 {
                let tren = d0[a + k] as f32 * (1.0 - tx) + d0[b + k] as f32 * tx;
                let duoi = d1[a + k] as f32 * (1.0 - tx) + d1[b + k] as f32 * tx;
                let kenh = if bgr { 2 - k } else { k };
                ra[kenh * n + i * rong_ra + j] = (tren * (1.0 - ty) + duoi * ty) / 127.5 - 1.0;
            }
        }
    }
    ra
}

/// Hộp `[x0, y0, x1, y1]` của từng dòng chữ từ bản đồ xác suất `p` (`rong` × `cao`): vùng liền nhau (8 hướng) của các
/// điểm ≥ `NGUONG_DIEM` sau khi nở 1 điểm, bỏ vùng có xác suất trung bình thấp, rồi nới hộp ra cho đủ thân chữ.
fn tim_hop(p: &[f32], rong: usize, cao: usize) -> Vec<[f32; 4]> {
    let chu = |x: usize, y: usize| p[y * rong + x] > NGUONG_DIEM;
    // Nở 2×2: điểm là chữ khi nó hoặc điểm trái / trên / trái-trên là chữ
    let mut mat: Vec<bool> = (0..rong * cao)
        .map(|i| {
            let (x, y) = (i % rong, i / rong);
            chu(x, y) || (x > 0 && chu(x - 1, y)) || (y > 0 && chu(x, y - 1)) || (x > 0 && y > 0 && chu(x - 1, y - 1))
        })
        .collect();
    let mut ra = Vec::new();
    let mut cho: Vec<usize> = Vec::new();
    for dau in 0..rong * cao {
        if !mat[dau] {
            continue;
        }
        mat[dau] = false;
        cho.push(dau);
        let (mut x0, mut y0, mut x1, mut y1) = (rong, cao, 0usize, 0usize);
        let (mut tong, mut so) = (0f64, 0usize);
        while let Some(i) = cho.pop() {
            let (x, y) = (i % rong, i / rong);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            tong += p[i] as f64;
            so += 1;
            for yy in y.saturating_sub(1)..=(y + 1).min(cao - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(rong - 1) {
                    let j = yy * rong + xx;
                    if mat[j] {
                        mat[j] = false;
                        cho.push(j);
                    }
                }
            }
        }
        let (w, h) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        if w.min(h) < 3.0 || (tong / so as f64) < NGUONG_HOP as f64 {
            continue;
        }
        let noi = w * h * NOI_HOP / (2.0 * (w + h));
        ra.push([x0 as f32 - noi, y0 as f32 - noi, x0 as f32 + w + noi, y0 as f32 + h + noi]);
    }
    ra
}

/// Giải ảnh PNG (xám / RGB / có kênh alpha) thành ảnh RGB 8 bit.
fn giai_png_xam(du_lieu: &[u8]) -> Result<(Vec<u8>, usize, usize), String> {
    let anh = image::load_from_memory_with_format(du_lieu, image::ImageFormat::Png).map_err(|e| e.to_string())?.into_rgb8();
    let (rong, cao) = (anh.width() as usize, anh.height() as usize);
    Ok((anh.into_raw(), rong, cao))
}

/// Giải mã CTC tham lam: mỗi bước lấy lớp điểm cao nhất, gộp lớp lặp liền nhau, bỏ lớp trống (0).
fn giai_ma_ctc(p: &[f32], ky_tu: &[char]) -> String {
    let mut ra = String::new();
    let mut truoc = 0usize;
    for buoc in p.chunks_exact(ky_tu.len()) {
        let lop = buoc.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(i, _)| i);
        if lop != 0 && lop != truoc {
            ra.push(ky_tu[lop]);
        }
        truoc = lop;
    }
    ra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tu_dien_du_so_lop_cua_mo_hinh() {
        // Mô hình đọc chữ có 6906 lớp: trống + 6904 ký tự + dấu cách
        assert_eq!(MoHinhChu::nap().unwrap().ky_tu.len(), 6906);
    }

    #[test]
    fn giai_ma_gop_lap_va_bo_trong() {
        let ky_tu = ['\0', 'A', 'B', ' '];
        let buoc = |lop: usize| (0..4).map(|i| if i == lop { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
        let p: Vec<f32> = [1, 1, 0, 1, 2, 2, 3, 0, 2].into_iter().flat_map(buoc).collect();
        assert_eq!(giai_ma_ctc(&p, &ky_tu), "AAB B");
    }

    #[test]
    fn tim_hop_tach_hai_dong_va_bo_vung_yeu() {
        let (rong, cao) = (64, 32);
        let mut p = vec![0f32; rong * cao];
        let mut to = |x0: usize, x1: usize, y0: usize, y1: usize, v: f32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    p[y * rong + x] = v;
                }
            }
        };
        to(4, 40, 4, 10, 0.9);
        to(4, 30, 18, 24, 0.9);
        to(50, 60, 4, 10, 0.35); // vượt ngưỡng điểm nhưng trung bình dưới ngưỡng hộp
        let hop = tim_hop(&p, rong, cao);
        assert_eq!(hop.len(), 2);
        assert!(hop[0][0] < 4.0 && hop[0][2] > 40.0 && hop[0][1] < 4.0 && hop[0][3] > 10.0, "hộp nới ra quanh dòng: {:?}", hop[0]);
        assert!(hop[1][1] > hop[0][3] - 6.0 && hop[1][1] < 18.0);
    }

    #[test]
    fn lay_mau_giu_gia_tri_va_chuan_hoa() {
        // Ảnh 2×2: trái đen, phải trắng → lấy đúng cỡ thì giữ nguyên, kênh nào cũng −1 / +1
        let rgb = [0u8, 0, 0, 255, 255, 255, 0, 0, 0, 255, 255, 255];
        let x = lay_mau(&rgb, 2, 2, [0.0, 0.0, 2.0, 2.0], 2, 2, false);
        assert_eq!(x, vec![-1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0]);
        let giua = lay_mau(&rgb, 2, 2, [0.0, 0.0, 2.0, 2.0], 1, 1, false);
        assert!(giua.iter().all(|v| v.abs() < 1e-5), "điểm giữa là trung bình 2 bên");
        // BGR: điểm đỏ thuần vào kênh cuối
        let do_ = [255u8, 0, 0];
        assert_eq!(lay_mau(&do_, 1, 1, [0.0, 0.0, 1.0, 1.0], 1, 1, true), vec![-1.0, -1.0, 1.0]);
    }

    /// Đo thời gian đọc cả trang A4 200 dpi 35 dòng: tìm dòng theo vài bề rộng + đọc dòng (gói `DEMA4_MO_HINH_VI`).
    #[test]
    #[ignore = "đo thời gian, cần gói tiếng Việt"]
    fn do_thoi_gian_doc_ca_trang() {
        let (dong, rd, cd) = giai_png_xam(DONG_THU).unwrap();
        let (rong, cao) = (1654, 2339);
        let mut rgb = vec![255u8; rong * cao * 3];
        for k in 0..35 {
            for y in 0..cd {
                let o = ((150 + k * 60 + y) * rong + 150) * 3;
                rgb[o..o + rd * 3].copy_from_slice(&dong[y * rd * 3..(y + 1) * rd * 3]);
            }
        }
        let goc = std::path::PathBuf::from(std::env::var("DEMA4_MO_HINH_VI").expect("đặt DEMA4_MO_HINH_VI"));
        let mut m = super::super::goi_mo_hinh_chu::nap_goi_trong(&goc, super::super::goi_mo_hinh_chu::GOI_PDF_2_LOP).unwrap();
        for r in [1600usize, 1280, 960] {
            let t = std::time::Instant::now();
            let h = m.tim_dong(&rgb, rong, cao, cao, r, CAO_DO_CA_TRANG_TOI_DA).unwrap();
            eprintln!("tìm dòng rộng {r}: {} dòng, {:?}", h.len(), t.elapsed());
        }
        let h = m.tim_dong(&rgb, rong, cao, cao, 960, CAO_DO_CA_TRANG_TOI_DA).unwrap();
        let t = std::time::Instant::now();
        let mut dung = 0;
        for v in &h {
            if chuan(&m.doc_dong(&rgb, rong, cao, *v).unwrap()) == CHU_THU {
                dung += 1;
            }
        }
        eprintln!("đọc {} dòng: {:?} ({dung} dòng đúng)", h.len(), t.elapsed());
        let t = std::time::Instant::now();
        eprintln!("doc_ca_trang: {} dòng, {:?}", m.doc_ca_trang(&rgb, rong, cao).unwrap().len(), t.elapsed());
    }

    #[test]
    fn thu_tu_doc_gom_hang_roi_trai_sang_phai() {
        // Hàng 1: 2 hộp lệch nhau chút theo dọc (cột phải cao hơn); hàng 2 bên dưới
        let mut h = vec![[300.0, 12.0, 500.0, 40.0], [10.0, 100.0, 200.0, 130.0], [10.0, 10.0, 200.0, 42.0]];
        thu_tu_doc(&mut h);
        assert_eq!(h, vec![[10.0, 10.0, 200.0, 42.0], [300.0, 12.0, 500.0, 40.0], [10.0, 100.0, 200.0, 130.0]]);
    }

    #[test]
    fn doc_ca_trang_anh_mau_ra_dong_co_dau() {
        // Dán dòng mẫu vào giữa trang trắng 1000 × 700
        let (dong, rd, cd) = giai_png_xam(DONG_THU).unwrap();
        let (rong, cao) = (1000, 700);
        let mut rgb = vec![255u8; rong * cao * 3];
        for y in 0..cd {
            let o = ((300 + y) * rong + 100) * 3;
            rgb[o..o + rd * 3].copy_from_slice(&dong[y * rd * 3..(y + 1) * rd * 3]);
        }
        let ds = MoHinhChu::nap().unwrap().doc_ca_trang(&rgb, rong, cao).unwrap();
        assert_eq!(ds.len(), 1, "{ds:?}");
        assert_eq!(chuan(&ds[0].chu), CHU_THU);
        let h = ds[0].hop;
        assert!(h[0] < 110.0 && h[2] > 100.0 + rd as f32 - 20.0 && h[1] < 310.0 && h[3] > 300.0 + cd as f32 - 10.0, "{h:?}");
    }

    #[test]
    fn mo_hinh_nhung_doc_duoc_dong_mau() {
        let mut mh = MoHinhChu::nap().unwrap();
        let (rgb, rong, cao) = giai_png_xam(DONG_THU).unwrap();
        assert_eq!(chuan(&mh.doc_dong(&rgb, rong, cao, [0.0, 0.0, rong as f32, cao as f32]).unwrap()), CHU_THU);
    }

    #[test]
    fn tu_choi_tu_dien_lech_so_lop_va_thong_so_sai() {
        let thieu: String = TU_DIEN.lines().skip(1).collect::<Vec<_>>().join("\n");
        let e = MoHinhChu::nap_tu(MO_HINH_DOC, &thieu, ThongSoDoc::NHUNG).err().unwrap();
        assert!(e.contains("lớp"), "{e}");
        assert!(MoHinhChu::nap_tu(MO_HINH_DOC, TU_DIEN, ThongSoDoc { cao: 8, ..ThongSoDoc::NHUNG }).is_err());
    }

    #[test]
    fn tu_choi_mo_hinh_doc_sai_dong_mau() {
        // Từ điển đủ số lớp nhưng xáo ký tự → đọc ra rác → bị từ chối ở bước thử
        let xao: String = TU_DIEN.lines().rev().collect::<Vec<_>>().join("\n");
        let e = MoHinhChu::nap_tu(MO_HINH_DOC, &xao, ThongSoDoc::NHUNG).err().unwrap();
        assert!(e.contains("dòng mẫu"), "{e}");
    }
}
