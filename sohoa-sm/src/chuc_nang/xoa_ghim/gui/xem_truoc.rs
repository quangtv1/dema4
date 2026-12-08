//! Luồng xem trước Xóa ghim (1 luồng, giữ PDF đang mở):
//! - mở file → khổ từng trang (điểm) để dựng bố cục cuộn liên tục ngay;
//! - ảnh nhỏ từng trang (cạnh ngang `RONG_ANH_NHO`);
//! - trang xem: vẽ ở **đúng DPI sẽ xuất** (`xuat::ve_trang`). Ảnh Gốc giữ nguyên (xoay / nghiêng làm ở GPU khi vẽ);
//!   ảnh Đích đi qua đúng chuỗi lõi xuất dùng (`bien_doi::xu_ly_anh`: xoá ghim → xoay 90° → nghiêng → cắt) nên = ảnh
//!   ghi vào PDF (trước nén JPEG). Ảnh hiển thị thu về cạnh dài `CANH_HIEN_TOI_DA` sau khi xử lý.
//!
//! Nhớ ảnh gốc vài trang gần nhất (đổi vùng / ngưỡng chỉ chạy lại bước xoá). Yêu cầu dồn: trang trùng lấy yêu cầu
//! mới nhất, làm trang mới yêu cầu trước (trang đang thấy).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;

use crate::chung::pdf::anh::Anh;
use super::bien_hinh::xoay_khung;
use crate::chuc_nang::xoa_ghim::core::bien_doi::{bien_hinh, mau_nen_vien};
use crate::chuc_nang::xoa_ghim::core::{kho as kho_xg, nghieng};
use crate::chuc_nang::xoa_ghim::core::thao_tac::{BienDoiTrang, KhungCat, KHUNG_TOI_THIEU};
use crate::chuc_nang::xoa_ghim::core::vung::{Hcn, LoaiVung, Vung};
use crate::chuc_nang::xoa_ghim::core::xu_ly::{khung_ai_anh, xoa_net_trang, xoa_vung_trang, TuyChon};

/// Cạnh dài tối đa của ảnh trang hiển thị (texture); ảnh lớn hơn thu nhỏ **sau** khi xoá ghim.
const CANH_HIEN_TOI_DA: usize = 1800;
/// Bề ngang ảnh nhỏ trang (điểm ảnh).
pub const RONG_ANH_NHO: usize = 120;
/// Số ảnh gốc trang (độ phân giải xuất) giữ trong bộ nhớ.
const NHO_TRANG: usize = 6;
/// Số ảnh đã xoá vùng giữ trong bộ nhớ (thêm nét ở các trang đang thấy chỉ chạy lại phần nét).
const NHO_XOA: usize = 4;

/// Ảnh gốc 1 trang đã vẽ + phần chỉ phụ thuộc ảnh gốc (ảnh hiện, khung nội dung, màu giấy).
struct GocNho {
    khoa: (u32, u16),
    anh: Anh,
    dpi: u16,
    hien: egui::ColorImage,
    noi_dung: Option<KhungCat>,
    nen: [u8; 3],
}

/// Cấu hình xoá của 1 lần xem — đổi cái này thì ảnh Đích phải làm lại.
#[derive(Clone, Debug, PartialEq)]
pub struct CauHinhXem {
    pub vung: Vec<Vung>,
    /// Nét bút lông xoá (chung rồi riêng).
    pub net: Vec<crate::chuc_nang::xoa_ghim::core::net_but::NetBut>,
    pub tc: TuyChon,
    /// 0 = theo ảnh scan.
    pub dpi_chon: u16,
}

pub enum YeuCau {
    /// `bo_nho`: đọc cả file vào bộ nhớ, không giữ file mở (Ghi đè: Windows không cho thay file đang mở).
    Mo { the_he: u64, pdf: PathBuf, bo_nho: bool },
    AnhNho { the_he: u64, trang: u32 },
    /// `bd`: xoay 90° / nghiêng / khung cắt của trang (đã tính theo mức thắng); đổi thì `ma` đổi theo.
    Trang { the_he: u64, trang: u32, ma: u64, ch: CauHinhXem, bd: BienDoiTrang },
    /// Đo góc nghiêng tự động của trang (sau khi xoay 90° `xoay`), cùng cách đo với lúc xuất; `id` = id nội dung file để
    /// dùng góc đã lưu ở kho (không xoay).
    DoNghieng { the_he: u64, trang: u32, xoay: u16, id: Option<crate::chung::kho::Id> },
}

pub enum KetQua {
    KhoTrang { the_he: u64, kho: Vec<(f32, f32)> },
    AnhNho { the_he: u64, trang: u32, anh: egui::ColorImage },
    /// `ai`: khung bảo vệ nhận diện layout (điểm ảnh của ảnh `co_anh`), trống khi tắt nhận diện.
    /// `noi_dung`: khung bao nội dung (tỉ lệ trang đã xoay 90°) cho Frame "Theo nội dung trang"; `None` = trang trắng.
    Trang { the_he: u64, trang: u32, ma: u64, dpi: u16, co_anh: (usize, usize), goc: egui::ColorImage, dich: egui::ColorImage, ai: Vec<Hcn>, noi_dung: Option<KhungCat>, nen: [u8; 3] },
    /// Góc nghiêng tự động đo được (0,1°, 0 = thẳng / không đo được).
    Nghieng { the_he: u64, trang: u32, xoay: u16, goc: i16 },
    Loi { the_he: u64, loi: String },
}

pub struct XemTruoc {
    gui: Sender<YeuCau>,
    nhan: Receiver<KetQua>,
}

impl Default for XemTruoc {
    fn default() -> Self {
        let (gui, nhan_yc) = mpsc::channel::<YeuCau>();
        let (gui_kq, nhan) = mpsc::channel();
        std::thread::Builder::new().name("xem-truoc-xoa-ghim".into()).spawn(move || luong(nhan_yc, gui_kq)).expect("tạo luồng xem trước");
        XemTruoc { gui, nhan }
    }
}

impl XemTruoc {
    pub fn gui(&self, yc: YeuCau) {
        let _ = self.gui.send(yc);
    }

    pub fn nhan(&self) -> Vec<KetQua> {
        self.nhan.try_iter().collect()
    }
}

fn anh_hien(a: &Anh, canh: usize) -> egui::ColorImage {
    let dai = a.rong.max(a.cao);
    let a = if dai > canh { a.thu_ve((a.rong * canh / dai).max(1), (a.cao * canh / dai).max(1)) } else { a.clone() };
    egui::ColorImage::from_rgb([a.rong, a.cao], &a.du_lieu)
}

/// Khung bao phần có nội dung của ảnh trang (tỉ lệ ảnh chưa xoay): điểm khác màu nền viền quá `NGUONG_MUC` ở ít nhất 1
/// kênh, bỏ dải viền 1,5 % (bóng quét). Quét thưa cho nhanh; `None` khi trang trắng.
pub fn khung_noi_dung(a: &Anh) -> Option<KhungCat> {
    const NGUONG_MUC: i32 = 48;
    if a.rong < 8 || a.cao < 8 || a.kenh == 0 {
        return None;
    }
    let nen = mau_nen_vien(a);
    let buoc = (a.rong.max(a.cao) / 600).max(1);
    let (le_x, le_y) = ((a.rong as f64 * 0.015) as usize, (a.cao as f64 * 0.015) as usize);
    let (mut x1, mut y1, mut x2, mut y2) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for y in (le_y..a.cao - le_y).step_by(buoc) {
        for x in (le_x..a.rong - le_x).step_by(buoc) {
            let i = (y * a.rong + x) * a.kenh;
            let khac = (0..a.kenh.min(3)).any(|c| (a.du_lieu[i + c] as i32 - nen[c] as i32).abs() > NGUONG_MUC);
            if khac {
                (x1, y1, x2, y2) = (x1.min(x), y1.min(y), x2.max(x), y2.max(y));
            }
        }
    }
    if x1 == usize::MAX {
        return None;
    }
    // Nới 1 bước quét + 0,5 % cho khỏi cắt sát chữ
    let (w, h) = (a.rong as f64, a.cao as f64);
    let (nx, ny) = ((buoc + a.rong / 200) as f64, (buoc + a.cao / 200) as f64);
    let (fx1, fy1) = (((x1 as f64 - nx) / w).max(0.0), ((y1 as f64 - ny) / h).max(0.0));
    let (fx2, fy2) = (((x2 as f64 + nx) / w).min(1.0), ((y2 as f64 + ny) / h).min(1.0));
    let (rong, cao) = (fx2 - fx1, fy2 - fy1);
    (rong >= KHUNG_TOI_THIEU && cao >= KHUNG_TOI_THIEU).then_some(KhungCat { x: fx1, y: fy1, rong, cao })
}

fn luong(nhan: Receiver<YeuCau>, gui: Sender<KetQua>) {
    let mut doc: Option<(u64, mupdf::pdf::PdfDocument)> = None;
    // (trang, DPI chọn) → (ảnh gốc, DPI đã vẽ); mới dùng ở cuối
    let mut nho: VecDeque<GocNho> = VecDeque::new();
    // Ảnh đã xoá vùng (chưa nét bút, chưa xoay / cắt) theo (trang, dpi) + mã phần vùng: thêm / sửa nét chỉ chạy lại nét
    let mut nho_xoa: VecDeque<((u32, u16), u64, Anh)> = VecDeque::new();
    // Khung AI theo (trang, DPI chọn) — nhận diện ~0,25 s/trang nên chỉ chạy 1 lần mỗi ảnh gốc
    let mut nho_ai: Vec<((u32, u16), Vec<Hcn>)> = Vec::new();
    let mut cho: Vec<YeuCau> = Vec::new();
    loop {
        if cho.is_empty() {
            match nhan.recv() {
                Ok(y) => cho.push(y),
                Err(_) => return,
            }
        }
        cho.extend(nhan.try_iter());
        // Mở file mới: bỏ mọi yêu cầu trước nó
        if let Some(i) = cho.iter().rposition(|y| matches!(y, YeuCau::Mo { .. })) {
            cho.drain(..i);
        }
        // Yêu cầu mới nhất trước; trang trùng chỉ giữ bản mới nhất
        let yc = cho.pop().unwrap();
        cho.retain(|y| match (&yc, y) {
            (YeuCau::Trang { trang: a, .. }, YeuCau::Trang { trang: b, .. }) => a != b,
            (YeuCau::AnhNho { trang: a, .. }, YeuCau::AnhNho { trang: b, .. }) => a != b,
            _ => true,
        });
        match yc {
            YeuCau::Mo { the_he, pdf, bo_nho } => {
                nho.clear();
                nho_xoa.clear();
                nho_ai.clear();
                doc = None;
                let mo = if bo_nho {
                    std::fs::read(&pdf).map_err(|e| e.to_string()).and_then(|b| mupdf::pdf::PdfDocument::from_bytes(&b).map_err(|e| e.to_string()))
                } else {
                    mupdf::pdf::PdfDocument::open(pdf.to_string_lossy().as_ref()).map_err(|e| e.to_string())
                };
                match mo {
                    Ok(d) => {
                        let n = d.page_count().unwrap_or(0).max(0);
                        let kho = (0..n).map(|i| d.load_page(i).and_then(|p| p.bounds()).map(|b| ((b.x1 - b.x0).max(1.0), (b.y1 - b.y0).max(1.0))).unwrap_or((595.0, 842.0))).collect();
                        let _ = gui.send(KetQua::KhoTrang { the_he, kho });
                        doc = Some((the_he, d));
                    }
                    Err(e) => {
                        let _ = gui.send(KetQua::Loi { the_he, loi: format!("Không mở được PDF: {e}") });
                    }
                }
            }
            YeuCau::AnhNho { the_he, trang } => {
                let Some((t, d)) = &doc else { continue };
                if *t != the_he {
                    continue;
                }
                let Ok(p) = d.load_page(trang as i32) else { continue };
                let Ok(b) = p.bounds() else { continue };
                let dpi = RONG_ANH_NHO as f32 * 72.0 / (b.x1 - b.x0).max(1.0);
                if let Ok(a) = crate::chung::pdf::render::render_rgb(&p, dpi) {
                    let _ = gui.send(KetQua::AnhNho { the_he, trang, anh: anh_hien(&a, 4 * RONG_ANH_NHO) });
                }
            }
            YeuCau::DoNghieng { the_he, trang, xoay, id } => {
                let Some((t, d)) = &doc else { continue };
                if *t != the_he {
                    continue;
                }
                let luu = (xoay == 0).then_some(id).flatten().and_then(|id| kho_xg::doc_nghieng(&mut kho_xg::kho(), id)).and_then(|dn| dn.trang.get(&trang).copied());
                let goc = luu.unwrap_or_else(|| d.load_page(trang as i32).map_err(|e| e.to_string()).and_then(|p| nghieng::do_nghieng_trang_da_xoay(&p, xoay)).unwrap_or(0));
                let _ = gui.send(KetQua::Nghieng { the_he, trang, xoay, goc });
            }
            YeuCau::Trang { the_he, trang, ma, ch, bd } => {
                let Some((t, d)) = &doc else { continue };
                if *t != the_he {
                    continue;
                }
                let khoa = (trang, ch.dpi_chon);
                let goc = match nho.iter().position(|g| g.khoa == khoa) {
                    Some(i) => {
                        let x = nho.remove(i).unwrap();
                        nho.push_back(x);
                        Ok(())
                    }
                    None => crate::chuc_nang::xoa_ghim::core::xuat::ve_trang(d, trang as usize, ch.dpi_chon).map(|(a, dpi, _)| {
                        // Phần chỉ phụ thuộc ảnh gốc: tính 1 lần
                        let hien = anh_hien(&a, CANH_HIEN_TOI_DA);
                        let noi_dung = khung_noi_dung(&a);
                        let nen = crate::chuc_nang::xoa_ghim::core::xu_ly::mau_nen(&a);
                        nho.push_back(GocNho { khoa, anh: a, dpi, hien, noi_dung, nen });
                        if nho.len() > NHO_TRANG {
                            nho.pop_front();
                        }
                    }),
                };
                match goc {
                    Ok(()) => {
                        let g = nho.back().unwrap();
                        let (goc, dpi) = (&g.anh, g.dpi);
                        let ai = if ch.tc.nhan_dien {
                            match nho_ai.iter().find(|(k, _)| *k == khoa) {
                                Some((_, h)) => h.clone(),
                                None => {
                                    // Mọi trang (không chỉ trang có vùng xoá) để hiện khung trên Gốc
                                    let h = khung_ai_anh(goc);
                                    nho_ai.push((khoa, h.clone()));
                                    if nho_ai.len() > 4 * NHO_TRANG {
                                        nho_ai.remove(0);
                                    }
                                    h
                                }
                            }
                        } else {
                            Vec::new()
                        };
                        let co_xoa = ch.vung.iter().any(|v| v.loai == LoaiVung::Xoa && v.ap_trang.ap_dung(trang)) || ch.net.iter().any(|n| n.ap_trang.ap_dung(trang));
                        let ai_dung: &[Hcn] = if co_xoa { &ai } else { &[] };
                        let noi_dung = g.noi_dung.map(|k| {
                            let (x, y, rong, cao) = xoay_khung((k.x, k.y, k.rong, k.cao), bd.xoay);
                            KhungCat { x, y, rong, cao }
                        });
                        // Mã phần vùng: vùng áp trang + tuỳ chọn + có dùng khung AI
                        let vung_t: Vec<Vung> = ch.vung.iter().filter(|v| v.ap_trang.ap_dung(trang)).cloned().collect();
                        let ma_vung = kho_xg::ma_cau_hinh(&vung_t, &[], &ch.tc, &kho_xg::CauHinhXuat { dpi: ch.dpi_chon, ..Default::default() }) ^ co_xoa as u64;
                        let mut anh = match nho_xoa.iter().find(|(k, m, _)| *k == khoa && *m == ma_vung) {
                            Some((_, _, a)) => a.clone(),
                            None => {
                                let mut a = goc.clone();
                                xoa_vung_trang(&mut a, &ch.vung, trang, dpi as f64, &ch.tc, ai_dung);
                                nho_xoa.retain(|(k, _, _)| *k != khoa);
                                nho_xoa.push_back((khoa, ma_vung, a.clone()));
                                if nho_xoa.len() > NHO_XOA {
                                    nho_xoa.pop_front();
                                }
                                a
                            }
                        };
                        xoa_net_trang(&mut anh, &ch.vung, &ch.net, trang, dpi as f64, &ch.tc, ai_dung);
                        let dich = bien_hinh(anh, &bd, &ch.tc);
                        let nen = if ch.tc.nen_trang { [255; 3] } else { g.nen };
                        let _ = gui.send(KetQua::Trang { the_he, trang, ma, dpi, co_anh: (goc.rong, goc.cao), goc: g.hien.clone(), dich: anh_hien(&dich, CANH_HIEN_TOI_DA), ai, noi_dung, nen });
                    }
                    Err(e) => {
                        let _ = gui.send(KetQua::Loi { the_he, loi: e });
                    }
                }
            }
        }
    }
}
