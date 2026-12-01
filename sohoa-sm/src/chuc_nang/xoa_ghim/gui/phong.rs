//! Phông chữ màn Xóa ghim theo prototype (`font-family: 'Segoe UI', Inter, system-ui, -apple-system, sans-serif`):
//! - Windows: Segoe UI (chữ đậm: Segoe UI Semibold).
//! - macOS: SF (`SFNS.ttf` của hệ thống — phông Chrome dùng cho `system-ui`), đặt như Chrome: trục `opsz` = cỡ chữ (kẹp về
//!   17 vì nhỏ nhất là 17), `wght` 400 / 600 (`font-weight` của prototype) và giãn chữ theo cỡ bằng bảng `trak` của phông.
//!   egui luôn đọc `trak` tại 12 pt (giãn 0) nên mỗi nhóm cỡ chữ (bước 0,5) là 1 mặt của 1 tệp TTC dựng trong bộ nhớ:
//!   dùng chung mọi bảng của SFNS, chỉ thay bảng `trak` bằng 1 giá trị = giãn chữ của SFNS tại cỡ của nhóm. Chỉ 1 bản phông
//!   trong bộ nhớ, đọc từ hệ thống lúc chạy (không đóng gói).
//! - Nơi khác: phông giao diện chung.
//!
//! Ký hiệu phông chính không có (▣ ✚ ⟳ ⟲ ⤢ ▤ ∠ ✕ …) lấy từ phông hệ thống mà trình duyệt cũng lấy: macOS Apple SD Gothic Neo
//! → Apple Symbols → Zapf Dingbats (đúng thứ tự Chrome chọn), Windows Segoe UI Symbol.

use std::sync::{Arc, OnceLock};

use eframe::egui::{self, epaint::text::VariationCoords, FontData, FontDefinitions, FontFamily, FontTweak};

/// Cỡ chữ của nhóm đầu, bước giữa 2 nhóm, số nhóm (9 … 16 pt): cỡ ngoài khoảng dùng nhóm gần nhất.
const CO_DAU: f32 = 9.0;
const BUOC: f32 = 0.5;
const SO_NHOM: usize = 15;
const SF: &str = "/System/Library/Fonts/SFNS.ttf";
/// `font-weight` thường / đậm của prototype.
const WGHT_THUONG: f32 = 400.0;
const WGHT_DAM: f32 = 600.0;
/// Trục `opsz` của SF nhỏ nhất là 17: Chrome kẹp cỡ chữ nhỏ hơn về 17.
const OPSZ_NHO_NHAT: f32 = 17.0;

fn nhom(co: f32) -> usize {
    (((co - CO_DAU) / BUOC).round().max(0.0) as usize).min(SO_NHOM - 1)
}

fn co_nhom(i: usize) -> f32 {
    CO_DAU + BUOC * i as f32
}

fn ten_ho(dam: bool, i: usize) -> String {
    format!("{}_{i}", if dam { "xoa_ghim_dam" } else { "xoa_ghim" })
}

/// Họ phông cho chữ cỡ `co` (đậm nếu `dam`) của màn Xóa ghim.
pub fn ho(co: f32, dam: bool) -> FontFamily {
    static TEN: OnceLock<[Vec<Arc<str>>; 2]> = OnceLock::new();
    let ten = TEN.get_or_init(|| [false, true].map(|d| (0..SO_NHOM).map(|i| Arc::from(ten_ho(d, i))).collect()));
    FontFamily::Name(ten[usize::from(dam)][nhom(co)].clone())
}

/// Phông ký hiệu dự phòng (xem chú thích mô-đun): (tên, tệp, mặt).
#[cfg(target_os = "macos")]
const KY_HIEU: &[(&str, &str, u32)] = &[
    ("xg_kh_sd_gothic", "/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
    ("xg_kh_apple_symbols", "/System/Library/Fonts/Apple Symbols.ttf", 0),
    ("xg_kh_zapf", "/System/Library/Fonts/ZapfDingbats.ttf", 0),
];
#[cfg(not(target_os = "macos"))]
const KY_HIEU: &[(&str, &str, u32)] = &[("xg_kh_segoe_symbol", r"C:\Windows\Fonts\seguisym.ttf", 0)];

/// Nội dung tệp phông (macOS: ánh xạ bộ nhớ — tệp phông hệ thống chỉ đọc, không đổi khi máy chạy).
fn doc_phong(duong_dan: &str) -> Option<egui::epaint::text::Blob> {
    #[cfg(target_os = "macos")]
    {
        let tep = std::fs::File::open(duong_dan).ok()?;
        // SAFETY: phông nằm trong vùng hệ thống chỉ đọc của macOS (SSV), không bị sửa / cắt ngắn khi đang ánh xạ.
        let anh_xa = unsafe { memmap2::Mmap::map(&tep) }.ok()?;
        Some(Arc::new(anh_xa) as egui::epaint::text::Blob)
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::fs::read(duong_dan).ok().map(|b| Arc::new(b) as egui::epaint::text::Blob)
    }
}

/// Đăng ký phông ký hiệu có trên máy, trả tên theo thứ tự dùng.
fn cai_ky_hieu(fonts: &mut FontDefinitions) -> Vec<String> {
    static DA_DOC: OnceLock<Vec<(&'static str, egui::epaint::text::Blob, u32)>> = OnceLock::new();
    let ds = DA_DOC.get_or_init(|| KY_HIEU.iter().filter_map(|&(ten, tep, mat)| doc_phong(tep).map(|b| (ten, b, mat))).collect());
    ds.iter()
        .map(|(ten, b, mat)| {
            fonts.font_data.insert((*ten).into(), Arc::new(FontData::from_blob(b.clone(), *mat)));
            (*ten).to_string()
        })
        .collect()
}

/// Cỡ chữ từ mức này trở lên là tiêu đề: chữ đậm dùng Red Hat Display, nhỏ hơn dùng Red Hat Text.
const CO_TIEU_DE_KS: f32 = 15.0;

fn ten_ho_ks(dam: bool, i: usize) -> String {
    format!("{}_{i}", if dam { "ky_so_dam" } else { "ky_so" })
}

/// Họ phông cho chữ cỡ `co` của màn Ký số: Red Hat Text / Display (nhúng trong app, giấy phép OFL), ký tự phông
/// này không có (ơ, ư, các nguyên âm có dấu thanh, ký hiệu) lấy ở họ phông của màn Xóa ghim.
pub fn ho_ks(co: f32, dam: bool) -> FontFamily {
    static TEN: OnceLock<[Vec<Arc<str>>; 2]> = OnceLock::new();
    let ten = TEN.get_or_init(|| [false, true].map(|d| (0..SO_NHOM).map(|i| Arc::from(ten_ho_ks(d, i))).collect()));
    FontFamily::Name(ten[usize::from(dam)][nhom(co)].clone())
}

/// Đăng ký Red Hat và các họ phông của màn Ký số, đặt Red Hat trước họ phông tương ứng của Xóa ghim.
fn cai_ky_so(fonts: &mut FontDefinitions) {
    for (ten, du_lieu) in [
        ("rh_text", &include_bytes!("../../../../assets/fonts/RedHatText-Regular.ttf")[..]),
        ("rh_text_vua", &include_bytes!("../../../../assets/fonts/RedHatText-Medium.ttf")[..]),
        ("rh_display_vua", &include_bytes!("../../../../assets/fonts/RedHatDisplay-Medium.ttf")[..]),
    ] {
        fonts.font_data.insert(ten.into(), Arc::new(FontData::from_static(du_lieu)));
    }
    for i in 0..SO_NHOM {
        for dam in [false, true] {
            let dau = match (dam, co_nhom(i) >= CO_TIEU_DE_KS) {
                (false, _) => "rh_text",
                (true, false) => "rh_text_vua",
                (true, true) => "rh_display_vua",
            };
            let mut ds = fonts.families.get(&FontFamily::Name(ten_ho(dam, i).into())).cloned().unwrap_or_default();
            ds.insert(0, dau.to_owned());
            fonts.families.insert(FontFamily::Name(ten_ho_ks(dam, i).into()), ds);
        }
    }
}

/// Thêm họ phông của màn vào `fonts`; `thuong` / `dam` = danh sách phông dự phòng (thiếu ký tự thì lấy ở đây).
pub(crate) fn cai(fonts: &mut FontDefinitions, thuong: &[String], dam: &[String]) {
    cai_xoa_ghim(fonts, thuong, dam);
    cai_ky_so(fonts);
}

fn cai_xoa_ghim(fonts: &mut FontDefinitions, thuong: &[String], dam: &[String]) {
    let ky_hieu = cai_ky_hieu(fonts);
    let thuong = &[ky_hieu.clone(), thuong.to_vec()].concat();
    let dam = &[ky_hieu, dam.to_vec()].concat();
    let mut ho_thuong = thuong.to_vec();
    let mut ho_dam = dam.to_vec();
    if let Ok(du_lieu) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("xg".into(), Arc::new(FontData::from_owned(du_lieu)));
        ho_thuong.insert(0, "xg".into());
        if let Some(d) = [r"C:\Windows\Fonts\segoeuisb.ttf", r"C:\Windows\Fonts\segoeuib.ttf"].iter().find_map(|p| std::fs::read(p).ok()) {
            fonts.font_data.insert("xg_dam".into(), Arc::new(FontData::from_owned(d)));
            ho_dam.insert(0, "xg_dam".into());
        }
    } else if let Some(ttc) = sf_theo_nhom() {
        for i in 0..SO_NHOM {
            for (d, wght) in [(false, WGHT_THUONG), (true, WGHT_DAM)] {
                let ten = format!("xg_sf_{}_{i}", if d { "dam" } else { "thuong" });
                let tweak = FontTweak { coords: VariationCoords::new([(b"opsz", co_nhom(i).max(OPSZ_NHO_NHAT)), (b"wght", wght)]), ..Default::default() };
                fonts.font_data.insert(ten.clone(), Arc::new(FontData::from_blob(ttc.clone(), i as u32).tweak(tweak)));
                let mut ds = if d { dam.to_vec() } else { thuong.to_vec() };
                ds.insert(0, ten);
                fonts.families.insert(FontFamily::Name(ten_ho(d, i).into()), ds);
            }
        }
        return;
    }
    for i in 0..SO_NHOM {
        fonts.families.insert(FontFamily::Name(ten_ho(false, i).into()), ho_thuong.clone());
        fonts.families.insert(FontFamily::Name(ten_ho(true, i).into()), ho_dam.clone());
    }
}

/// TTC của SF theo nhóm cỡ (đọc 1 lần mỗi tiến trình); `None` khi máy không có SFNS hoặc tệp lạ.
fn sf_theo_nhom() -> Option<egui::epaint::text::Blob> {
    static TTC: OnceLock<Option<egui::epaint::text::Blob>> = OnceLock::new();
    TTC.get_or_init(|| {
        let goc = std::fs::read(SF).ok()?;
        let ttc = dung_ttc(&goc, &(0..SO_NHOM).map(co_nhom).collect::<Vec<_>>())?;
        Some(Arc::new(ttc) as egui::epaint::text::Blob)
    })
    .clone()
}

fn u16_tai(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]]))
}

fn u32_tai(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

/// Giãn chữ (đơn vị phông) của track 0 trong bảng `trak` tại cỡ `co` pt, nội suy tuyến tính giữa 2 cỡ kề như CoreText;
/// ngoài khoảng lấy giá trị cỡ đầu / cuối.
fn gian_chu(trak: &[u8], co: f32) -> Option<f32> {
    let ngang = usize::from(u16_tai(trak, 6)?);
    if ngang == 0 {
        return None;
    }
    let so_track = usize::from(u16_tai(trak, ngang)?);
    let so_co = usize::from(u16_tai(trak, ngang + 2)?);
    let o_co = u32_tai(trak, ngang + 4)? as usize;
    let cac_co: Vec<f32> = (0..so_co).map(|i| u32_tai(trak, o_co + 4 * i).map(|v| v as i32 as f32 / 65536.0)).collect::<Option<_>>()?;
    let o_track = (0..so_track).map(|k| ngang + 8 + 8 * k).find(|&e| u32_tai(trak, e) == Some(0))?;
    let o_gt = usize::from(u16_tai(trak, o_track + 6)?);
    let gt: Vec<f32> = (0..so_co).map(|i| u16_tai(trak, o_gt + 2 * i).map(|v| v as i16 as f32)).collect::<Option<_>>()?;
    let i = cac_co.iter().position(|&c| c >= co)?;
    if i == 0 {
        return gt.first().copied();
    }
    let (c0, c1) = (cac_co[i - 1], cac_co[i]);
    Some(if c1 > c0 { gt[i - 1] + (co - c0) / (c1 - c0) * (gt[i] - gt[i - 1]) } else { gt[i] })
}

/// Bảng `trak` 1 track, 1 cỡ (12 pt — cỡ egui đọc) mang giá trị `v`: đầu bảng 12 byte, TrackData 8, 1 track 8, 1 cỡ 4, 1 giá trị 2.
fn trak_1_gia_tri(v: i16) -> [u8; 34] {
    let mut b = [0u8; 34];
    b[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    b[6..8].copy_from_slice(&12u16.to_be_bytes());
    b[12..14].copy_from_slice(&1u16.to_be_bytes());
    b[14..16].copy_from_slice(&1u16.to_be_bytes());
    b[16..20].copy_from_slice(&28u32.to_be_bytes());
    b[24..26].copy_from_slice(&256u16.to_be_bytes());
    b[26..28].copy_from_slice(&32u16.to_be_bytes());
    b[28..32].copy_from_slice(&(12u32 << 16).to_be_bytes());
    b[32..34].copy_from_slice(&v.to_be_bytes());
    b
}

/// TTC gồm `co.len()` mặt dùng chung mọi bảng của phông `goc` (1 sfnt), mặt `i` thay bảng `trak` bằng giãn chữ của `goc`
/// tại cỡ `co[i]`.
fn dung_ttc(goc: &[u8], co: &[f32]) -> Option<Vec<u8>> {
    let can4 = |n: usize| n.div_ceil(4) * 4;
    let so_bang = usize::from(u16_tai(goc, 4)?);
    let ban_ghi = goc.get(12..12 + 16 * so_bang)?;
    let i_trak = (0..so_bang).find(|&k| &ban_ghi[16 * k..16 * k + 4] == b"trak")?;
    let o_trak = u32_tai(ban_ghi, 16 * i_trak + 8)? as usize;
    let dai_trak = u32_tai(ban_ghi, 16 * i_trak + 12)? as usize;
    let trak = goc.get(o_trak..o_trak + dai_trak)?;
    let gia_tri: Vec<i16> = co.iter().map(|&c| gian_chu(trak, c).map(|v| v.round() as i16)).collect::<Option<_>>()?;

    let n = co.len();
    let dau_ttc = 12 + 4 * n;
    let thu_muc = 12 + 16 * so_bang;
    let o_goc = can4(dau_ttc + n * thu_muc);
    let o_trak_moi = can4(o_goc + goc.len());
    const BUOC_TRAK: usize = 36;
    let mut ra = Vec::with_capacity(o_trak_moi + n * BUOC_TRAK);
    ra.extend_from_slice(b"ttcf");
    ra.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    ra.extend_from_slice(&(n as u32).to_be_bytes());
    for i in 0..n {
        ra.extend_from_slice(&((dau_ttc + i * thu_muc) as u32).to_be_bytes());
    }
    for i in 0..n {
        ra.extend_from_slice(&goc[0..12]);
        for k in 0..so_bang {
            let b = &ban_ghi[16 * k..16 * k + 16];
            ra.extend_from_slice(&b[0..8]);
            if k == i_trak {
                ra.extend_from_slice(&((o_trak_moi + i * BUOC_TRAK) as u32).to_be_bytes());
                ra.extend_from_slice(&34u32.to_be_bytes());
            } else {
                ra.extend_from_slice(&(u32_tai(b, 8)? + o_goc as u32).to_be_bytes());
                ra.extend_from_slice(&b[12..16]);
            }
        }
    }
    ra.resize(o_goc, 0);
    ra.extend_from_slice(goc);
    ra.resize(o_trak_moi, 0);
    for v in gia_tri {
        ra.extend_from_slice(&trak_1_gia_tri(v));
        ra.extend_from_slice(&[0, 0]);
    }
    Some(ra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhom_theo_co_chu() {
        assert_eq!(nhom(12.5), 7);
        assert_eq!(co_nhom(nhom(12.5)), 12.5);
        assert_eq!(nhom(4.0), 0);
        assert_eq!(nhom(40.0), SO_NHOM - 1);
        assert_eq!(co_nhom(nhom(10.2)), 10.0);
    }

    /// Bảng `trak` tự dựng đọc lại đúng giá trị; TTC dựng từ SFNS (nếu máy có) giữ nguyên mọi bảng khác.
    #[test]
    fn ttc_thay_trak_theo_co() {
        let t = trak_1_gia_tri(-6);
        assert_eq!(gian_chu(&t, 12.0), Some(-6.0));
        assert_eq!(gian_chu(&t, 30.0), None);
        let Ok(goc) = std::fs::read(SF) else { return };
        let ttc = dung_ttc(&goc, &[10.0, 12.5]).unwrap();
        assert_eq!(&ttc[0..4], b"ttcf");
        assert_eq!(u32_tai(&ttc, 8), Some(2));
        let so_bang = usize::from(u16_tai(&goc, 4).unwrap());
        let bang_goc = |tag: &[u8]| {
            let k = (0..so_bang).find(|k| &goc[12 + 16 * k..16 + 16 * k] == tag).unwrap();
            let b = 12 + 16 * k;
            &goc[u32_tai(&goc, b + 8).unwrap() as usize..][..u32_tai(&goc, b + 12).unwrap() as usize]
        };
        let can = gian_chu(bang_goc(b"trak"), 12.5).unwrap().round();
        // Mặt 1: bảng trak mới mang giá trị tại 12,5 pt, bảng khác trỏ về đúng nội dung gốc
        let thu_muc = u32_tai(&ttc, 16).unwrap() as usize;
        assert_eq!(usize::from(u16_tai(&ttc, thu_muc + 4).unwrap()), so_bang);
        for k in 0..so_bang {
            let b = thu_muc + 12 + 16 * k;
            let (o, dai) = (u32_tai(&ttc, b + 8).unwrap() as usize, u32_tai(&ttc, b + 12).unwrap() as usize);
            let tag = &ttc[b..b + 4];
            if tag == b"trak" {
                assert_eq!(gian_chu(&ttc[o..o + dai], 12.0), Some(can));
            } else {
                assert_eq!(&ttc[o..o + dai], bang_goc(tag));
            }
        }
    }
}
