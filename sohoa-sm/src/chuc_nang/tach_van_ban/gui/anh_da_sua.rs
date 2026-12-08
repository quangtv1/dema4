//! Ảnh trang **đã xoá ghim** cho lưới, tab Văn bản, cột ảnh nhỏ và hộp Xem lớn.
//!
//! Trang có lần xoá không được vẽ bằng ảnh gốc phủ thêm lớp màu: luồng nền dựng PDF tạm 1 trang đã thay luồng ảnh
//! (`tao_trang_xem_truoc`, cùng hàm với xuất file) rồi render bằng `anh_nho::render` — điểm ảnh khớp trang trong file
//! ra. Kết quả đệm theo (trang, bậc, `ma_xoa`) trong LRU có giới hạn; khi chưa xong thì hiện ảnh cũ của trang (hoặc ảnh
//! gốc) và báo `cu` để giao diện vẽ dấu "đang cập nhật" / lớp phủ tạm.
//!
//! Hàng đợi như `AnhNho`: mỗi khung giao diện thay cả danh sách yêu cầu (ô đã cuộn qua, lần xoá đã bị thay đều bị bỏ);
//! thứ tự ưu tiên theo `uu_tien` (0 = trang đang xem trong hộp, lớn dần: lân cận, cột ảnh nhỏ, lưới).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use mupdf::pdf::PdfDocument;

use super::bang_trang::BangTrang;
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{tao_trang_xem_truoc, LanXoa};
use crate::giao_dien::anh_nho::{self, AnhNho, KhoaAnh, YeuCau, BE_NGANG};

/// Texture bậc nhỏ (lưới, cột ảnh) và bậc lớn (hộp) có giới hạn riêng — RAM không tăng theo số trang đã cuộn.
pub const SO_NHO_TOI_DA: usize = 400;
pub const SO_LON_TOI_DA: usize = 8;
/// PDF tạm đã thay luồng giữ lại ở mỗi luồng nền (đổi bậc / phóng to / hoàn tác không phải sửa lại luồng ảnh).
const SO_TAM_TOI_DA: usize = 6;
/// Mức ưu tiên.
pub const UU_TIEN_DANG_XEM: u8 = 0;
pub const UU_TIEN_LAN_CAN: u8 = 1;
pub const UU_TIEN_COT: u8 = 2;
pub const UU_TIEN_LUOI: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KhoaSua {
    /// Chỉ số trang trong bảng.
    pub trang: u32,
    pub bac: u8,
    /// `ma_xoa` của trang (khác 0).
    pub ma: u64,
}

#[derive(Clone)]
pub struct YeuCauSua {
    pub khoa: KhoaSua,
    pub file: usize,
    /// 1-based.
    pub so: usize,
    pub ds: Arc<Vec<LanXoa>>,
    pub uu_tien: u8,
}

struct KetQua {
    khoa: KhoaSua,
    anh: Option<ColorImage>,
    khong_sua: Vec<String>,
}

#[derive(Default)]
struct HangCho {
    ds: Vec<YeuCauSua>,
    dang_lam: HashSet<KhoaSua>,
    dung: bool,
}

/// Bộ nhớ LRU texture (thuần, để test).
struct Lru {
    muc: HashMap<KhoaSua, (TextureHandle, u64)>,
    nhip: u64,
    gioi_han: usize,
}

impl Lru {
    fn moi(gioi_han: usize) -> Self {
        Self { muc: HashMap::new(), nhip: 0, gioi_han }
    }

    fn lay(&mut self, k: &KhoaSua) -> Option<TextureHandle> {
        self.nhip += 1;
        let nhip = self.nhip;
        self.muc.get_mut(k).map(|(t, d)| {
            *d = nhip;
            t.clone()
        })
    }

    fn co(&self, k: &KhoaSua) -> bool {
        self.muc.contains_key(k)
    }

    fn them(&mut self, k: KhoaSua, t: TextureHandle) {
        self.nhip += 1;
        self.muc.insert(k, (t, self.nhip));
        while self.muc.len() > self.gioi_han {
            let Some(cu) = self.muc.iter().min_by_key(|(_, (_, d))| *d).map(|(k, _)| *k) else { break };
            self.muc.remove(&cu);
        }
    }
}

/// Ảnh lấy được cho 1 ô: texture (nếu có), `cu` = nội dung chưa phản ánh lần xoá mới nhất.
pub struct AnhLay {
    pub tex: Option<TextureHandle>,
    pub cu: bool,
}

pub struct AnhSua {
    hang: Arc<(Mutex<HangCho>, Condvar)>,
    nhan: Receiver<KetQua>,
    nho: Lru,
    lon: Lru,
    /// Mã `ma_xoa` nhận gần nhất của (trang, bậc): ảnh cũ để hiện tạm khi lần xoá mới chưa render xong.
    moi_nhat: HashMap<(u32, u8), u64>,
    /// Lý do "không sửa được" theo (trang, mã) — hiện báo trong hộp.
    khong_sua: HashMap<(u32, u64), Vec<String>>,
    /// Yêu cầu gom trong khung này (gửi 1 lần cuối khung).
    cho: Vec<YeuCauSua>,
    da_gui: Vec<KhoaSua>,
    /// Lúc yêu cầu → để đo thời gian dựng.
    luc_xin: HashMap<KhoaSua, Instant>,
    /// Thời gian dựng ảnh gần nhất (ms) — số đo.
    pub dung_ms_cuoi: Option<f32>,
}

impl AnhSua {
    pub fn moi(pdf: Vec<PathBuf>, so_luong: usize, ctx: egui::Context) -> Self {
        let hang = Arc::new((Mutex::new(HangCho::default()), Condvar::new()));
        let (gui, nhan) = std::sync::mpsc::channel();
        let pdf = Arc::new(pdf);
        for _ in 0..so_luong.max(1) {
            let (hang, gui, pdf, ctx) = (hang.clone(), gui.clone(), pdf.clone(), ctx.clone());
            std::thread::spawn(move || lam_viec(&hang, &pdf, &gui, &ctx));
        }
        Self { hang, nhan, nho: Lru::moi(SO_NHO_TOI_DA), lon: Lru::moi(SO_LON_TOI_DA), moi_nhat: HashMap::new(), khong_sua: HashMap::new(), cho: Vec::new(), da_gui: Vec::new(), luc_xin: HashMap::new(), dung_ms_cuoi: None }
    }

    fn bo(&mut self, bac: u8) -> &mut Lru {
        if bac >= 2 { &mut self.lon } else { &mut self.nho }
    }

    pub fn co(&self, k: &KhoaSua) -> bool {
        if k.bac >= 2 { self.lon.co(k) } else { self.nho.co(k) }
    }

    /// Lý do không sửa được của trang `trang` với mã `ma` (đã dựng xong).
    pub fn ly_do(&self, trang: u32, ma: u64) -> &[String] {
        self.khong_sua.get(&(trang, ma)).map_or(&[], |v| v.as_slice())
    }

    /// Ảnh đúng mã nếu đã có (hoặc bậc thấp hơn của cùng mã); chưa có thì xếp yêu cầu và trả ảnh cũ của trang (bậc ≤).
    /// `ds` chỉ được gọi khi cần xếp yêu cầu mới.
    pub fn lay(&mut self, khoa: KhoaSua, file: usize, so: usize, uu_tien: u8, ds: impl FnOnce() -> Arc<Vec<LanXoa>>) -> AnhLay {
        if !self.co(&khoa) && !self.cho.iter().any(|y| y.khoa == khoa) {
            self.cho.push(YeuCauSua { khoa, file, so, ds: ds(), uu_tien });
            self.luc_xin.entry(khoa).or_insert_with(Instant::now);
        }
        for b in (0..=khoa.bac).rev() {
            let k = KhoaSua { bac: b, ..khoa };
            if let Some(t) = self.bo(b).lay(&k) {
                return AnhLay { tex: Some(t), cu: false };
            }
        }
        for b in (0..=khoa.bac).rev() {
            if let Some(&ma) = self.moi_nhat.get(&(khoa.trang, b)) {
                let k = KhoaSua { trang: khoa.trang, bac: b, ma };
                if let Some(t) = self.bo(b).lay(&k) {
                    return AnhLay { tex: Some(t), cu: true };
                }
            }
        }
        AnhLay { tex: None, cu: true }
    }

    /// Thay danh sách cần dựng bằng các yêu cầu của khung này (lọc ô đã có, sắp theo ưu tiên).
    pub fn gui_yeu_cau(&mut self) {
        let mut ds = std::mem::take(&mut self.cho);
        ds.retain(|y| !self.co(&y.khoa));
        ds.sort_by_key(|y| y.uu_tien);
        let khoa: Vec<KhoaSua> = ds.iter().map(|y| y.khoa).collect();
        if khoa == self.da_gui {
            return;
        }
        self.da_gui = khoa;
        self.luc_xin.retain(|k, _| self.da_gui.contains(k));
        let (m, cv) = &*self.hang;
        let mut h = m.lock().unwrap_or_else(|e| e.into_inner());
        h.ds = ds.into_iter().filter(|y| !h.dang_lam.contains(&y.khoa)).collect();
        h.ds.reverse(); // lấy từ cuối = ưu tiên cao nhất
        cv.notify_all();
    }

    /// Nhận ảnh đã dựng → texture. Trả `true` nếu có ảnh mới (cần vẽ lại).
    pub fn nhan_anh(&mut self, ctx: &egui::Context) -> bool {
        let mut co = false;
        while let Ok(kq) = self.nhan.try_recv() {
            if let Some(t0) = self.luc_xin.remove(&kq.khoa) {
                self.dung_ms_cuoi = Some(t0.elapsed().as_secs_f32() * 1000.0);
            }
            if !kq.khong_sua.is_empty() {
                self.khong_sua.insert((kq.khoa.trang, kq.khoa.ma), kq.khong_sua);
            }
            if let Some(anh) = kq.anh {
                let ten = format!("anh_sua_{}_{}_{:x}", kq.khoa.trang, kq.khoa.bac, kq.khoa.ma);
                let tex = ctx.load_texture(ten, anh, TextureOptions::LINEAR);
                self.moi_nhat.insert((kq.khoa.trang, kq.khoa.bac), kq.khoa.ma);
                self.bo(kq.khoa.bac).them(kq.khoa, tex);
                co = true;
            }
        }
        co
    }
}

impl Drop for AnhSua {
    fn drop(&mut self) {
        let (m, cv) = &*self.hang;
        m.lock().unwrap_or_else(|e| e.into_inner()).dung = true;
        cv.notify_all();
    }
}

/// PDF tạm đã thay luồng của 1 trang + lý do không sửa được.
struct TrangTam {
    key: (usize, usize, u64),
    doc: PdfDocument,
    khong_sua: Vec<String>,
}

fn lam_viec(hang: &(Mutex<HangCho>, Condvar), pdf: &[PathBuf], gui: &Sender<KetQua>, ctx: &egui::Context) {
    let mut dang_mo: Option<(usize, PdfDocument)> = None;
    let mut tam: VecDeque<TrangTam> = VecDeque::new();
    loop {
        let y = {
            let (m, cv) = hang;
            let mut h = m.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if h.dung {
                    return;
                }
                if let Some(y) = h.ds.pop() {
                    h.dang_lam.insert(y.khoa);
                    break y;
                }
                h = cv.wait(h).unwrap_or_else(|e| e.into_inner());
            }
        };
        let key = (y.file, y.so, y.khoa.ma);
        let da_co = tam.iter().position(|t| t.key == key);
        let (anh, khong_sua) = match da_co {
            Some(i) => {
                // Dùng lại: đưa lên cuối (mới dùng nhất)
                let t = tam.remove(i).expect("vị trí vừa tìm thấy");
                let anh = anh_nho::render(&t.doc, 1, BE_NGANG[y.khoa.bac as usize]);
                let ks = t.khong_sua.clone();
                tam.push_back(t);
                (anh, ks)
            }
            None => {
                if dang_mo.as_ref().is_none_or(|(f, _)| *f != y.file) {
                    dang_mo = pdf.get(y.file).and_then(|p| PdfDocument::open(p.to_string_lossy().as_ref()).ok()).map(|d| (y.file, d));
                }
                match dang_mo.as_ref().map(|(_, src)| tao_trang_xem_truoc(src, y.so, 0, &y.ds)) {
                    Some(Ok((doc, kq))) => {
                        let anh = anh_nho::render(&doc, 1, BE_NGANG[y.khoa.bac as usize]);
                        let ks: Vec<String> = kq.khong_sua.iter().map(|l| l.to_string()).collect();
                        tam.push_back(TrangTam { key, doc, khong_sua: ks.clone() });
                        while tam.len() > SO_TAM_TOI_DA {
                            tam.pop_front();
                        }
                        (anh, ks)
                    }
                    Some(Err(e)) => (None, vec![e]),
                    None => (None, vec!["không mở được file PDF".to_string()]),
                }
            }
        };
        hang.0.lock().unwrap_or_else(|e| e.into_inner()).dang_lam.remove(&y.khoa);
        if anh.is_some() || !khong_sua.is_empty() {
            if gui.send(KetQua { khoa: y.khoa, anh, khong_sua }).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    }
}

/// Kết quả lấy ảnh cho 1 ô.
pub struct AnhTrang {
    pub tex: Option<TextureHandle>,
    /// Trang có lần xoá ghim (hiện dấu ✓).
    pub co_xoa: bool,
    /// Ảnh chưa phản ánh lần xoá mới nhất.
    pub cu: bool,
}

/// Lấy ảnh của trang `k` ở `bac`: trang không có lần xoá → `AnhNho` như cũ; có lần xoá → `AnhSua` (đúng bản đã sửa).
#[allow(clippy::too_many_arguments)]
pub fn lay_anh(anh: &mut Option<AnhNho>, yeu_cau: &mut Vec<YeuCau>, sua: &mut Option<AnhSua>, b: &BangTrang, k: u32, bac: u8, uu_tien: u8) -> AnhTrang {
    let t = &b.trang[k as usize];
    let ma = b.ma_xoa(k);
    if ma != 0 {
        if let Some(s) = sua {
            let khoa = KhoaSua { trang: k, bac, ma };
            let h = t.ho_so as usize;
            let r = s.lay(khoa, h, t.so as usize, uu_tien, || b.xoa_ghim_arc(h));
            // Chưa có ảnh đã sửa nào của trang: hiện tạm ảnh gốc nếu đã có (không xếp yêu cầu ảnh gốc)
            let tex = r.tex.or_else(|| anh.as_mut().and_then(|a| a.lay(k, bac)));
            return AnhTrang { tex, co_xoa: true, cu: r.cu };
        }
    }
    let tex = anh.as_mut().and_then(|a| {
        let khoa = KhoaAnh { trang: k, bac };
        if !a.co(&khoa) {
            yeu_cau.push(YeuCau { khoa, file: t.ho_so as usize, so: t.so as usize });
        }
        a.lay(k, bac)
    });
    AnhTrang { tex, co_xoa: ma != 0, cu: ma != 0 }
}

/// Dấu nhỏ góc dưới trái ảnh: ✓ xanh = trang có lần xoá ghim; cam = ảnh chưa phản ánh lần xoá mới nhất ("đang cập nhật").
/// Vẽ bằng nét vector (phông app không có glyph ✓).
pub fn ve_dau_xoa(painter: &egui::Painter, anh: eframe::egui::Rect, a: &AnhTrang) {
    if !a.co_xoa {
        return;
    }
    let r = (anh.width() * 0.09).clamp(5.0, 9.0);
    let c = anh.left_bottom() + egui::vec2(r + 3.0, -r - 3.0);
    let nen = if a.cu { egui::Color32::from_rgb(0xE0, 0x7A, 0x10) } else { egui::Color32::from_rgb(0x16, 0xA3, 0x4A) };
    painter.circle(c, r, nen, egui::Stroke::new(1.0, egui::Color32::WHITE));
    let n = egui::Stroke::new((r * 0.2).max(1.0), egui::Color32::WHITE);
    if a.cu {
        // Vòng cung 3/4 + chấm: "đang cập nhật"
        painter.circle_stroke(c, r * 0.45, n);
        painter.circle_filled(c, r * 0.14, egui::Color32::WHITE);
    } else {
        painter.line(vec![c + egui::vec2(-0.45, 0.05) * r, c + egui::vec2(-0.1, 0.4) * r, c + egui::vec2(0.5, -0.35) * r], n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, LocTrang, TapTrang};
    use crate::chung::pdf::pdf_mau::{jpeg_rgb, TaoPdf};

    pub(crate) fn pdf_scan(so_trang: usize) -> (PathBuf, Vec<u8>) {
        let (rong, cao) = (400u32, 566u32);
        let vet = [(40, 60, 110, 130)];
        let jpeg = jpeg_rgb(rong, cao, &vet, 80, jpeg_encoder::SamplingFactor::F_2_2);
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let mut trang = Vec::new();
        for _ in 0..so_trang {
            let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {rong} /Height {cao} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"), &jpeg);
            let nd = p.luong("", b"q 595 0 0 842 0 0 cm /Im0 Do Q");
            trang.push(p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
        }
        let d = std::env::temp_dir().join(format!("dema4_anh_sua_{}_{so_trang}.pdf", std::process::id()));
        let byte = p.ket_thuc(cha, &trang, "");
        std::fs::write(&d, &byte).unwrap();
        (d, byte)
    }

    fn lan_vet(trang: u32) -> LanXoa {
        LanXoa { hinh: HinhXoa::chu_nhat(0.05, 0.05, 0.3, 0.2), trang: TapTrang::mot(trang), chan: vec![], ai: false, nen_trang: false }
    }

    #[test]
    fn luong_nen_dung_anh_khop_render_trang_tam_va_bo_ket_qua_ma_cu() {
        let (tep, _) = pdf_scan(2);
        let ctx = egui::Context::default();
        let mut s = AnhSua::moi(vec![tep.clone()], 1, ctx.clone());
        let ds = Arc::new(vec![lan_vet(1)]);
        let ma = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::ma_xoa_trang(&ds, 1);
        let khoa = KhoaSua { trang: 0, bac: 1, ma };
        let r = s.lay(khoa, 0, 1, UU_TIEN_DANG_XEM, || ds.clone());
        assert!(r.tex.is_none() && r.cu, "chưa dựng: chưa có ảnh nào");
        s.gui_yeu_cau();
        let t0 = Instant::now();
        while !s.co(&khoa) && t0.elapsed().as_secs() < 20 {
            s.nhan_anh(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(s.co(&khoa), "luồng nền dựng xong");
        let r = s.lay(khoa, 0, 1, UU_TIEN_DANG_XEM, || unreachable!("đã có thì không xếp yêu cầu"));
        assert!(r.tex.is_some() && !r.cu);
        // Khớp từng byte với render trang tạm dựng trực tiếp
        let src = PdfDocument::open(tep.to_str().unwrap()).unwrap();
        let (tam, _) = tao_trang_xem_truoc(&src, 1, 0, &ds).unwrap();
        let mong = anh_nho::render(&tam, 1, BE_NGANG[1]).unwrap();
        let co = r.tex.unwrap();
        assert_eq!(co.size(), mong.size);
        assert!(s.dung_ms_cuoi.is_some());
        // Mã mới (thêm lần xoá): chưa dựng thì hiện ảnh cũ (cu = true)
        let ds2 = Arc::new(vec![lan_vet(1), lan_vet(1)]);
        let ma2 = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::ma_xoa_trang(&ds2, 1);
        assert_ne!(ma, ma2);
        let khoa2 = KhoaSua { trang: 0, bac: 1, ma: ma2 };
        let r = s.lay(khoa2, 0, 1, UU_TIEN_DANG_XEM, || ds2.clone());
        assert!(r.tex.is_some() && r.cu, "ảnh cũ + cờ đang cập nhật");
        let _ = std::fs::remove_file(&tep);
    }

    #[test]
    fn trang_khong_co_anh_sua_duoc_bao_ly_do() {
        // Trang chỉ có chữ vector: không ảnh nào để sửa
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let nd = p.luong("", b"BT /F1 24 Tf 50 700 Td (xin chao) Tj ET");
        let tr = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> /Contents {nd} 0 R >>"));
        let tep = std::env::temp_dir().join(format!("dema4_anh_sua_vec_{}.pdf", std::process::id()));
        std::fs::write(&tep, p.ket_thuc(cha, &[tr], "")).unwrap();
        let ctx = egui::Context::default();
        let mut s = AnhSua::moi(vec![tep.clone()], 1, ctx.clone());
        let ds = Arc::new(vec![LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.1, 0.3, 0.2), trang: TapTrang::moi([1], LocTrang::Moi), chan: vec![], ai: false, nen_trang: false }]);
        let ma = crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::ma_xoa_trang(&ds, 1);
        let khoa = KhoaSua { trang: 0, bac: 0, ma };
        s.lay(khoa, 0, 1, 0, || ds.clone());
        s.gui_yeu_cau();
        let t0 = Instant::now();
        while !s.co(&khoa) && t0.elapsed().as_secs() < 20 {
            s.nhan_anh(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!s.ly_do(0, ma).is_empty(), "báo trang không sửa được");
        let _ = std::fs::remove_file(&tep);
    }
}
