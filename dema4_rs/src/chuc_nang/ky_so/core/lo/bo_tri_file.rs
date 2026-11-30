//! Dựng yêu cầu ký của một file từ cấu hình Ký số: tính chỗ các khối chữ ký (khung tự đặt, mẫu theo khổ giấy,
//! hoặc góc trên phải trang 1 khi không có mẫu), nội dung khối (chữ, ảnh, ảnh + chữ).

use std::path::Path;

use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, PagePick, SignKind, SignatureMode, SignatureProfile};
use crate::chuc_nang::ky_so::core::hang_so::{appearance as ap, signing as k, stamp_image as si};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::pdf::doc::{PageInfo, PdfFile, Rect};
use crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::{SignRequest, Widget, WidgetContent};
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::{self, page_scale, Anchor, Placement};
use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::{parse_color, FontData, ImageSplit, StampImage, TextStyle};

/// Điểm trên milimét.
const PT_PER_MM: f64 = 72.0 / 25.4;

/// Ảnh dấu / chữ ký tươi đã đọc một lần cho cả lô, kèm độ dày nét.
#[derive(Debug, Clone)]
pub struct AnhChuKy {
    pub anh: StampImage,
    pub net: i32,
}

/// Đọc ảnh của cấu hình (rỗng thì không có ảnh) và kiểm font có trên máy; lỗi thì báo trước khi chạy lô.
pub fn kiem_cau_hinh(cfg: &CauHinhKySo) -> Result<Option<AnhChuKy>> {
    if !ap::FONT_FAMILIES.contains(&cfg.font.as_str()) {
        return Err(LoiKy::new(ErrorCode::ConfigInvalid, format!("Font {} không được hỗ trợ.", cfg.font)));
    }
    if cfg.hien_thi_hieu_luc() != SignatureMode::Hidden {
        FontData::load(&cfg.font)?;
    }
    nap_anh(cfg)
}

fn nap_anh(cfg: &CauHinhKySo) -> Result<Option<AnhChuKy>> {
    let duong = cfg.anh.trim();
    if duong.is_empty() {
        return Ok(None);
    }
    let path = Path::new(duong);
    let duoi = path.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    if !si::ALLOWED_EXTENSIONS.contains(&duoi.as_str()) {
        return Err(LoiKy::new(ErrorCode::StampImageInvalid, format!("Ảnh chữ ký phải là PNG hoặc JPG: {duong}")));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        LoiKy::new(ErrorCode::StampImageInvalid, format!("Ảnh chữ ký không hợp lệ hoặc không tồn tại: {duong} ({e})"))
    })?;
    let muc = match cfg.anh_muc.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(parse_color(c).ok_or_else(|| LoiKy::new(ErrorCode::StampImageInvalid, "Màu mực không hợp lệ, cần dạng #RRGGBB."))?),
        None => None,
    };
    Ok(Some(AnhChuKy {
        anh: StampImage::prepare(&bytes, cfg.anh_dam, muc, 1200)?,
        net: cfg.anh_net.clamp(si::STROKE_MIN, si::STROKE_MAX),
    }))
}

/// Cỡ khối có ảnh theo pt trên trang A4: ảnh trên / dưới chữ thì khối hẹp và cao hơn.
pub fn khoi_anh_pt(cfg: &CauHinhKySo, che_do: SignatureMode) -> (f64, f64) {
    if che_do == SignatureMode::ImageAndText && cfg.bo_cuc.is_stacked() {
        (ap::STACKED_WIDTH_PT, ap::STACKED_HEIGHT_PT)
    } else {
        (ap::WIDTH_PT, ap::HEIGHT_PT)
    }
}

/// Một khối chữ ký đã tính chỗ.
struct ViTri {
    trang: u32,
    khung: Rect,
    kieu_chu: TextStyle,
}

/// Góc ký nháy: hàng dưới, cột đối diện chữ ký chính để hai lượt không chồng lên nhau.
pub fn goc_ky_nhay(chinh: Anchor) -> Anchor {
    if chinh.column() == 0 { Anchor::Br } else { Anchor::Bl }
}

/// Khung theo mẫu của lượt ký; không có mẫu: chữ ký chính về góc trên phải trang 1 (`None`), ký nháy dùng mẫu A4.
fn mau_cua_luot(cfg: &CauHinhKySo, trang_dau: &Rect) -> Option<SignatureProfile> {
    let mau = if cfg.mau.is_empty() {
        match cfg.kieu {
            SignKind::Main => return None,
            SignKind::Initial => SignatureProfile::default(),
        }
    } else {
        cfg.mau_cho(hinh_hoc::paper_of(trang_dau), trang_dau.width > trang_dau.height)
    };
    Some(match cfg.kieu {
        SignKind::Main => mau,
        SignKind::Initial => SignatureProfile { page: PagePick::All, anchor: goc_ky_nhay(mau.anchor), ..mau },
    })
}

/// Tính chỗ các khối chữ ký: khung tự đặt (`tay`), hoặc theo mẫu của lượt ký (trang đầu / cuối / mọi trang). Khung
/// tự đặt ở trang vượt số trang thì về trang cuối; hai khung trùng chỗ chỉ đặt một.
fn tinh_cho(pages: &[PageInfo], cfg: &CauHinhKySo, che_do: SignatureMode, tay: &[Placement], dong: &[String]) -> Result<Vec<ViTri>> {
    let so_trang = pages.len() as u32;
    if so_trang == 0 {
        return Err(LoiKy::new(ErrorCode::SignPdfStructureUnsupported, "File PDF không có trang nào."));
    }
    let (font, _) = FontData::for_lines(&cfg.font, dong)?;
    let mau = parse_color(&cfg.mau_chu).unwrap_or([0.0; 3]);
    let co = cfg.co_chu.clamp(ap::MIN_FONT_SIZE_PT, ap::MAX_FONT_SIZE_PT);
    let kieu = |d: &Rect| TextStyle { font: font.clone(), size: co * page_scale(d), color: mau };
    let co_anh = matches!(che_do, SignatureMode::ImageAndText | SignatureMode::Image);
    let hien_thi = |n: u32| pages[(n.clamp(1, so_trang) - 1) as usize].display_box();
    let (rong_mac_dinh, cao_mac_dinh) = {
        let (w, h) = khoi_anh_pt(cfg, che_do);
        (w / ap::REFERENCE_PAGE_WIDTH_PT, h / ap::REFERENCE_PAGE_HEIGHT_PT)
    };

    // Một khung tự đặt (hoặc chỗ mặc định khi `None`).
    let khung_tay = |p: Option<&Placement>| -> Result<ViTri> {
        let trang = p.map_or(1, |p| p.page_in(so_trang));
        let d = hien_thi(trang);
        let kieu_chu = kieu(&d);
        let khung = if co_anh {
            let p = p.copied().unwrap_or(Placement {
                page: trang,
                x_ratio: 1.0 - rong_mac_dinh - 0.02,
                y_ratio: 0.02,
                width_ratio: rong_mac_dinh,
                height_ratio: cao_mac_dinh,
            });
            let p = Placement {
                width_ratio: if p.width_ratio > 0.0 { p.width_ratio.min(1.0) } else { rong_mac_dinh },
                height_ratio: if p.height_ratio > 0.0 { p.height_ratio.min(1.0) } else { cao_mac_dinh },
                ..p
            };
            hinh_hoc::frame(&d, &p)?
        } else {
            let (w, h_dong) = kieu_chu.font.measure(dong, kieu_chu.size)?;
            hinh_hoc::resolve(&d, p, w, h_dong * dong.len() as f64)?
        };
        Ok(ViTri { trang, khung, kieu_chu })
    };

    let mut cho: Vec<ViTri> = Vec::new();
    if !tay.is_empty() {
        for p in tay {
            let v = khung_tay(Some(p))?;
            let trung = |x: &ViTri| {
                x.trang == v.trang
                    && [x.khung.x - v.khung.x, x.khung.y - v.khung.y, x.khung.width - v.khung.width, x.khung.height - v.khung.height]
                        .iter()
                        .all(|d| d.abs() < 0.01)
            };
            if !cho.iter().any(trung) {
                cho.push(v);
            }
        }
        return Ok(cho);
    }
    let Some(mau_ky) = mau_cua_luot(cfg, &hien_thi(1)) else {
        cho.push(khung_tay(None)?);
        return Ok(cho);
    };
    let trang_ky: Vec<u32> = match mau_ky.page {
        PagePick::First => vec![1],
        PagePick::Last => vec![so_trang],
        PagePick::All => (1..=so_trang).collect(),
    };
    let le = (mau_ky.margin_mm.x * PT_PER_MM, mau_ky.margin_mm.y * PT_PER_MM);
    let he_so = f64::from(mau_ky.scale) / 100.0;
    for n in trang_ky {
        let d = hien_thi(n);
        let kieu_chu = kieu(&d);
        let (w, h) = if co_anh {
            let s = page_scale(&d) * he_so;
            let (bw, bh) = khoi_anh_pt(cfg, che_do);
            (bw * s, bh * s)
        } else {
            let (w, h_dong) = kieu_chu.font.measure(dong, kieu_chu.size)?;
            (w, h_dong * dong.len() as f64)
        };
        let khung = hinh_hoc::anchor_rect(&d, mau_ky.anchor, le, w, h)?;
        cho.push(ViTri { trang: n, khung, kieu_chu });
    }
    Ok(cho)
}

/// Khung (toạ độ hiển thị) mà mẫu của cấu hình đặt ở trang `trang` (1..=`so_trang`) khi file không có khung tự đặt;
/// `None` nếu mẫu không ký trang đó. Cỡ khối chữ lấy cỡ chuẩn (xem trước, không đo font).
pub fn khung_theo_mau(cfg: &CauHinhKySo, trang_dau: &Rect, display: &Rect, trang: u32, so_trang: u32) -> Option<Rect> {
    let che_do = cfg.hien_thi_hieu_luc();
    if che_do == SignatureMode::Hidden {
        return None;
    }
    let mau = mau_cua_luot(cfg, trang_dau);
    let (w, h) = khoi_anh_pt(cfg, che_do);
    let Some(mau) = mau else {
        // Không có mẫu: góc trên phải trang 1 (chữ ký chính)
        if trang != 1 {
            return None;
        }
        let s = page_scale(display);
        return hinh_hoc::resolve(display, None, w * s, h * s).ok();
    };
    let co = match mau.page {
        PagePick::First => trang == 1,
        PagePick::Last => trang == so_trang,
        PagePick::All => true,
    };
    if !co {
        return None;
    }
    let s = page_scale(display) * f64::from(mau.scale) / 100.0;
    let le = (mau.margin_mm.x * PT_PER_MM, mau.margin_mm.y * PT_PER_MM);
    hinh_hoc::anchor_rect(display, mau.anchor, le, w * s, h * s).ok()
}

/// Dựng yêu cầu ký cho một file. `gio_chu`: giờ ký đã định dạng (dòng "Ngày ký").
pub fn dung_yeu_cau(
    bytes: &[u8],
    nguoi_ky: &str,
    cfg: &CauHinhKySo,
    anh: Option<&AnhChuKy>,
    tay: &[Placement],
    gio_ky: i64,
    gio_chu: &str,
) -> Result<SignRequest> {
    let file = PdfFile::open(bytes)?;
    file.check_signable()?;
    let pages = file.pages()?;
    let che_do = cfg.hien_thi_hieu_luc();
    let mut widgets = Vec::new();
    if che_do != SignatureMode::Hidden {
        let dong = vec![format!("Ký bởi: {nguoi_ky}"), format!("Ngày ký: {gio_chu}")];
        if matches!(che_do, SignatureMode::ImageAndText | SignatureMode::Image) && anh.is_none() {
            return Err(LoiKy::new(ErrorCode::StampImageInvalid, "Kiểu hiển thị có ảnh nhưng chưa nạp được ảnh chữ ký."));
        }
        for v in tinh_cho(&pages, cfg, che_do, tay, &dong)? {
            let noi_dung = match (che_do, anh) {
                (SignatureMode::ImageAndText, Some(a)) => WidgetContent::ImageAndText {
                    image: a.anh.clone(),
                    stroke: a.net,
                    lines: dong.clone(),
                    style: v.kieu_chu,
                    layout: cfg.bo_cuc,
                    split: ImageSplit { share: cfg.ty_le_anh, gap: cfg.khoang, free: None },
                },
                (SignatureMode::Image, Some(a)) => WidgetContent::Image { image: a.anh.clone(), stroke: a.net },
                _ => WidgetContent::Text { lines: dong.clone(), style: v.kieu_chu },
            };
            widgets.push(Widget { page: v.trang, rect: v.khung, content: noi_dung });
        }
    }
    let hoac = |s: &str, mac_dinh: &str| if s.trim().is_empty() { mac_dinh.to_owned() } else { s.to_owned() };
    Ok(SignRequest {
        signer_name: nguoi_ky.to_owned(),
        reason: hoac(&cfg.ly_do, k::DEFAULT_REASON),
        location: hoac(&cfg.noi_ky, k::DEFAULT_LOCATION),
        signed_at: gio_ky,
        widgets,
        stamps: Vec::new(),
    })
}
