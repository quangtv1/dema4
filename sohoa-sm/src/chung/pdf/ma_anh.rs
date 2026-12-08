//! Mã lại mẫu ảnh PDF không mất: CCITT G4 cho ảnh 1 bit, Flate (có / không PNG predictor) cho ảnh 8 bit.
//!
//! Mọi hàm tất định: cùng mẫu vào → cùng byte ra (xem trước và file xuất phải trùng từng byte).

use fax::{encoder::Encoder, slice_bits, Color, VecWriter};

/// Mức nén Flate (miniz_oxide).
const MUC_FLATE: u8 = 6;

/// Cột tối đa của luồng CCITT (crate `fax` đếm cột bằng `u16`).
pub const COT_G4_TOI_DA: u32 = u16::MAX as u32;

/// Mã mẫu 1 bit (`cao` dòng, mỗi dòng `ceil(rong / 8)` byte, bit cao trước) thành CCITT G4 (`K -1`, `BlackIs1 false`:
/// mẫu 0 = điểm đen, mẫu 1 = điểm trắng — đúng quy ước mẫu sau bộ lọc của PDF, nên `/Decode`, `ImageMask`… giữ nguyên).
pub fn ma_g4(mau: &[u8], rong: u32, cao: u32) -> Result<Vec<u8>, String> {
    if rong == 0 || rong > COT_G4_TOI_DA || cao == 0 {
        return Err(format!("ảnh {rong}×{cao} không mã được G4"));
    }
    let buoc = (rong as usize).div_ceil(8);
    if mau.len() < buoc * cao as usize {
        return Err("dữ liệu ảnh 1 bit ngắn hơn kích thước khai báo".into());
    }
    let mut enc = Encoder::new(VecWriter::with_capacity(buoc * cao as usize));
    for dong in mau.chunks_exact(buoc).take(cao as usize) {
        let diem = slice_bits(dong).take(rong as usize).map(|b| if b { Color::White } else { Color::Black });
        enc.encode_line(diem, rong as u16).map_err(|e| format!("mã G4: {e:?}"))?;
    }
    let w = enc.finish().map_err(|e| format!("mã G4: {e:?}"))?;
    Ok(w.finish())
}

/// Luồng Flate đã mã + có dùng PNG predictor không.
pub struct LuongFlate {
    pub du_lieu: Vec<u8>,
    pub predictor: bool,
}

/// Nén mẫu 8 bit `kenh` thành phần / điểm bằng Flate: thử có và không PNG predictor (lọc thích nghi theo dòng), giữ bản
/// nhỏ hơn (bằng nhau → không predictor).
pub fn ma_flate(mau: &[u8], rong: u32, cao: u32, kenh: usize) -> Result<LuongFlate, String> {
    let buoc = rong as usize * kenh;
    if buoc == 0 || cao == 0 || mau.len() < buoc * cao as usize {
        return Err("dữ liệu ảnh ngắn hơn kích thước khai báo".into());
    }
    let mau = &mau[..buoc * cao as usize];
    let tran = miniz_oxide::deflate::compress_to_vec_zlib(mau, MUC_FLATE);
    let loc = loc_png(mau, buoc, kenh);
    let co_loc = miniz_oxide::deflate::compress_to_vec_zlib(&loc, MUC_FLATE);
    Ok(if co_loc.len() < tran.len() { LuongFlate { du_lieu: co_loc, predictor: true } } else { LuongFlate { du_lieu: tran, predictor: false } })
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let (pa, pb, pc) = ((p - i32::from(a)).abs(), (p - i32::from(b)).abs(), (p - i32::from(c)).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// PNG predictor: mỗi dòng thêm 1 byte kiểu lọc (0 None, 1 Sub, 2 Up, 3 Average, 4 Paeth), chọn kiểu có tổng |giá trị
/// có dấu| nhỏ nhất (hoà → kiểu nhỏ hơn).
fn loc_png(mau: &[u8], buoc: usize, bpp: usize) -> Vec<u8> {
    let so_dong = mau.len() / buoc;
    let mut ra = Vec::with_capacity(mau.len() + so_dong);
    let khong = vec![0u8; buoc];
    let mut thu: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; buoc]);
    for y in 0..so_dong {
        let dong = &mau[y * buoc..(y + 1) * buoc];
        let tren: &[u8] = if y == 0 { &khong } else { &mau[(y - 1) * buoc..y * buoc] };
        for i in 0..buoc {
            let a = if i >= bpp { dong[i - bpp] } else { 0 };
            let b = tren[i];
            let c = if i >= bpp { tren[i - bpp] } else { 0 };
            thu[0][i] = dong[i];
            thu[1][i] = dong[i].wrapping_sub(a);
            thu[2][i] = dong[i].wrapping_sub(b);
            thu[3][i] = dong[i].wrapping_sub(((u16::from(a) + u16::from(b)) / 2) as u8);
            thu[4][i] = dong[i].wrapping_sub(paeth(a, b, c));
        }
        let (kieu, _) = thu.iter().enumerate().map(|(k, v)| (k, v.iter().map(|&x| i64::from((x as i8).unsigned_abs())).sum::<i64>())).min_by_key(|&(k, s)| (s, k)).unwrap_or((0, 0));
        ra.push(kieu as u8);
        ra.extend_from_slice(&thu[kieu]);
    }
    ra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g4_khu_hoi_qua_bo_giai_ma_fax() {
        let (rong, cao) = (37u32, 11u32);
        let buoc = rong.div_ceil(8) as usize;
        let mut mau = vec![0xFFu8; buoc * cao as usize];
        // vài điểm đen (bit 0) rải rác
        for (x, y) in [(0, 0), (36, 0), (5, 3), (6, 3), (7, 3), (20, 10), (0, 5)] {
            mau[y * buoc + x / 8] &= !(0x80 >> (x % 8));
        }
        let g4 = ma_g4(&mau, rong, cao).unwrap();
        let mut dong_giai: Vec<Vec<bool>> = Vec::new();
        fax::decoder::decode_g4(g4.iter().copied(), rong as u16, Some(cao as u16), |t| {
            dong_giai.push(fax::decoder::pels(t, rong as u16).map(|c| c == Color::White).collect());
        });
        assert_eq!(dong_giai.len(), cao as usize);
        for y in 0..cao as usize {
            for x in 0..rong as usize {
                let trang = mau[y * buoc + x / 8] & (0x80 >> (x % 8)) != 0;
                assert_eq!(dong_giai[y][x], trang, "({x},{y})");
            }
        }
    }

    #[test]
    fn g4_tu_choi_kich_thuoc_sai() {
        assert!(ma_g4(&[0xFF], 8, 2).is_err());
        assert!(ma_g4(&[], 0, 1).is_err());
        assert!(ma_g4(&[0; 4], COT_G4_TOI_DA + 1, 1).is_err());
    }

    #[test]
    fn flate_khu_hoi_voi_va_khong_predictor() {
        // Ảnh dốc: predictor thắng; nhiễu: không predictor (hoặc bằng) — cả hai giải ra đúng mẫu
        let (rong, cao, kenh) = (64u32, 40u32, 3usize);
        let doc: Vec<u8> = (0..cao).flat_map(|y| (0..rong).flat_map(move |x| [(x * 3 + y) as u8, (x + y * 2) as u8, 200])).collect();
        let f = ma_flate(&doc, rong, cao, kenh).unwrap();
        assert!(f.predictor);
        let giai = miniz_oxide::inflate::decompress_to_vec_zlib(&f.du_lieu).unwrap();
        // bỏ byte kiểu lọc rồi đảo lọc
        let buoc = rong as usize * kenh;
        let mut kq = vec![0u8; buoc * cao as usize];
        for y in 0..cao as usize {
            let kieu = giai[y * (buoc + 1)];
            for i in 0..buoc {
                let x = giai[y * (buoc + 1) + 1 + i];
                let a = if i >= kenh { kq[y * buoc + i - kenh] } else { 0 };
                let b = if y > 0 { kq[(y - 1) * buoc + i] } else { 0 };
                let c = if y > 0 && i >= kenh { kq[(y - 1) * buoc + i - kenh] } else { 0 };
                kq[y * buoc + i] = x.wrapping_add(match kieu {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    _ => paeth(a, b, c),
                });
            }
        }
        assert_eq!(kq, doc);
        // Tất định
        assert_eq!(ma_flate(&doc, rong, cao, kenh).unwrap().du_lieu, f.du_lieu);
        assert!(ma_flate(&doc[..10], rong, cao, kenh).is_err());
    }
}
