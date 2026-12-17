//! Đọc chữ in ở dải đầu trang scan bằng PP-OCRv6 tiny (2 mô hình ONNX nhúng trong exe: tìm dòng chữ, đọc chữ).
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

/// Phần chiều cao trang (từ mép trên) được đọc chữ.
pub const DAI_DAU: f32 = 0.3;
/// Bề rộng ảnh đưa vào mô hình tìm dòng chữ (trang A5 scan nhỏ cũng được phóng lên cỡ này).
const RONG_DO: usize = 1024;
const CAO_DO_TOI_DA: usize = 1536;
const CAO_DONG: usize = 48;
const RONG_DONG_TOI_DA: usize = 1280;
const SO_DONG_TOI_DA: usize = 80;
/// Điểm ảnh từ mức này là chữ; hộp có trung bình dưới `NGUONG_HOP` bị bỏ; hộp nới thêm `NOI_HOP` × diện tích / chu vi.
const NGUONG_DIEM: f32 = 0.3;
const NGUONG_HOP: f32 = 0.5;
const NOI_HOP: f32 = 1.6;
/// Dòng đọc ra ngắn hơn bấy nhiêu ký tự (sau chuẩn hoá) là nhiễu, không giữ.
const DONG_NGAN_NHAT: usize = 3;

/// Phiên chạy 2 mô hình; mỗi luồng giữ 1 phiên riêng.
pub struct MoHinhChu {
    tim: Session,
    doc: Session,
    /// Ký tự theo lớp đầu ra: 0 = trống, cuối = dấu cách.
    ky_tu: Vec<char>,
}

impl MoHinhChu {
    pub fn nap() -> Result<Self, String> {
        let nap = |du_lieu: &[u8]| {
            Session::builder()
                .and_then(|b| b.with_optimization_level(GraphOptimizationLevel::Level3))
                .and_then(|b| b.with_intra_threads(1))
                .and_then(|b| b.commit_from_memory(du_lieu))
                .map_err(|e| e.to_string())
        };
        let mut ky_tu = vec!['\0'];
        ky_tu.extend(TU_DIEN.chars().filter(|c| !matches!(c, '\n' | '\r')));
        ky_tu.push(' ');
        Ok(Self { tim: nap(MO_HINH_DO)?, doc: nap(MO_HINH_DOC)?, ky_tu })
    }

    /// Các dòng chữ ở dải đầu trang của ảnh RGB, đã chuẩn hoá để so từ khoá (`khop_tu::chuan`: bỏ dấu, chữ hoa, chỉ
    /// A–Z và 0–9), mỗi dòng cách nhau `\n`, theo thứ tự trên xuống rồi trái sang phải.
    pub fn doc_dai_dau(&mut self, rgb: &[u8], rong: usize, cao: usize) -> Result<String, String> {
        let cao_dai = ((cao as f32 * DAI_DAU).round() as usize).min(cao);
        if rong < 32 || cao_dai < 16 || rgb.len() < rong * cao * 3 {
            return Ok(String::new());
        }
        let h = (((cao_dai * RONG_DO) as f32 / rong as f32 / 32.0).round() as usize).max(1).min(CAO_DO_TOI_DA / 32) * 32;
        let vung = [0.0, 0.0, rong as f32, cao_dai as f32];
        let x = Tensor::from_array(([1usize, 3, h, RONG_DO], lay_mau(rgb, rong, cao, vung, RONG_DO, h))).map_err(|e| e.to_string())?;
        let mut hop = {
            let ra = self.tim.run(ort::inputs![x]).map_err(|e| e.to_string())?;
            let (_, p) = ra[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
            if p.len() != RONG_DO * h {
                return Err(format!("mô hình tìm chữ trả {} điểm, cần {}", p.len(), RONG_DO * h));
            }
            tim_hop(p, RONG_DO, h)
        };
        hop.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
        let (sx, sy) = (rong as f32 / RONG_DO as f32, cao_dai as f32 / h as f32);
        let mut ra = String::new();
        for b in hop.into_iter().take(SO_DONG_TOI_DA) {
            let v = [(b[0] * sx).floor().max(0.0), (b[1] * sy).floor().max(0.0), (b[2] * sx).ceil().min(rong as f32), (b[3] * sy).ceil().min(cao_dai as f32)];
            let (w, c) = (v[2] - v[0], v[3] - v[1]);
            // Hộp quá nhỏ hoặc dựng đứng (vết bẩn, nét kẻ dọc, chữ in dọc lề) không phải dòng chữ ngang
            if w < 8.0 || c < 8.0 || c > w * 1.5 {
                continue;
            }
            let rong_dong = ((CAO_DONG as f32 * w / c).ceil() as usize).clamp(16, RONG_DONG_TOI_DA);
            let x = Tensor::from_array(([1usize, 3, CAO_DONG, rong_dong], lay_mau(rgb, rong, cao, v, rong_dong, CAO_DONG))).map_err(|e| e.to_string())?;
            let kq = self.doc.run(ort::inputs![x]).map_err(|e| e.to_string())?;
            let (_, p) = kq[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
            let dong = chuan(&giai_ma_ctc(p, &self.ky_tu));
            if dong.len() >= DONG_NGAN_NHAT {
                if !ra.is_empty() {
                    ra.push('\n');
                }
                ra.push_str(&dong);
            }
        }
        Ok(ra)
    }
}

/// Lấy vùng `[x0, y0, x1, y1]` (điểm ảnh) của ảnh RGB thành tensor CHW `rong_ra` × `cao_ra`, nội suy song tuyến tính,
/// chuẩn hoá (x/255 − 0,5)/0,5.
fn lay_mau(rgb: &[u8], rong: usize, cao: usize, vung: [f32; 4], rong_ra: usize, cao_ra: usize) -> Vec<f32> {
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
                ra[k * n + i * rong_ra + j] = (tren * (1.0 - ty) + duoi * ty) / 127.5 - 1.0;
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
        let x = lay_mau(&rgb, 2, 2, [0.0, 0.0, 2.0, 2.0], 2, 2);
        assert_eq!(x, vec![-1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0]);
        let giua = lay_mau(&rgb, 2, 2, [0.0, 0.0, 2.0, 2.0], 1, 1);
        assert!(giua.iter().all(|v| v.abs() < 1e-5), "điểm giữa là trung bình 2 bên");
    }
}
