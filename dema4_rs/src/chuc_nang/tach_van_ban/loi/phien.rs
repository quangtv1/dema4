//! Phiên phân tích 1 thư mục đầu vào: tìm PDF, nạp kết quả phân tích từ kho (theo id nội dung PDF) hoặc đọc nhanh
//! dung lượng, liệt kê trang còn thiếu kết quả, nhận kết quả từ hàng đợi, ghi vào kho, xuất nhãn tự động. Dùng cho
//! CLI `--tach` và giao diện.

use crate::chung::pdf::cache_trang::{self, TrangCache};
use crate::chung::kho::{self, Id};
use super::dung_luong::doc_thong_tin_file;
use super::hang_doi::ViecTrang;
use super::huong_trang::can_tang_2;
use super::nhan::{duong_dan_ghi, BangNhan, Nhan};
use super::phan_tich::{gan_nhan, CauHinhPhanTich, KetQuaTrang};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub use crate::chung::du_lieu_an::thu_muc_an;
use crate::chung::du_lieu_an::chuyen_du_lieu_cu;
pub(crate) use crate::chung::duyet_thu_muc::{duyet_pdf_theo_cay, so_ten_tu_nhien};

pub struct HoSoPhanTich {
    pub pdf: PathBuf,
    /// Đường dẫn tương đối từ thư mục gốc, dùng `/` (ghi vào file nhãn / cache).
    pub tuong_doi: String,
    /// Id nội dung PDF trong kho (`None` = không đọc được file).
    pub id: Option<Id>,
    /// Có kết quả phân tích mới chưa ghi vào kho.
    pub doi: bool,
    pub trang: Vec<TrangCache>,
    /// Lỗi mở / đọc file (hồ sơ vẫn nằm trong danh sách, không có trang).
    pub loi: Option<String>,
}

pub struct PhienPhanTich {
    pub goc: PathBuf,
    pub ho_so: Vec<HoSoPhanTich>,
}

/// Sự kiện danh sách xem trước (đọc nền khi chọn thư mục).
pub enum XemTruocSuKien {
    /// PDF của 1 thư mục vừa đọc xong (đường dẫn đầy đủ, theo thứ tự hiển thị).
    Them(Vec<PathBuf>),
    /// Đã duyệt hết cây thư mục.
    DaDuyet,
    /// Số trang (theo cache) của mọi file, cùng thứ tự.
    SoTrang(Vec<Option<usize>>),
}

impl PhienPhanTich {
    /// Mở thư mục: PDF có kết quả phân tích trong kho → dùng ngay; chưa có → đọc dung lượng + kích thước (không render).
    pub fn mo(goc: &Path, dung: &AtomicBool) -> Self {
        Self::mo_lam_lai(goc, dung, false)
    }

    /// `lam_lai` (Phân tích lại): bỏ kết quả phân tích + nhãn của mọi PDF trong thư mục trước khi mở.
    pub fn mo_lam_lai(goc: &Path, dung: &AtomicBool, lam_lai: bool) -> Self {
        chuyen_du_lieu_cu(goc);
        let mut pdf = Vec::new();
        duyet_pdf_theo_cay(goc, dung, |ds| pdf.extend(ds));
        Self::mo_tu_ds_lam_lai(goc, pdf, lam_lai)
    }

    /// Như `mo` nhưng dùng danh sách PDF đã duyệt sẵn (bước xem trước) — khỏi duyệt lại cây thư mục.
    pub fn mo_tu_ds(goc: &Path, pdf: Vec<PathBuf>) -> Self {
        Self::mo_tu_ds_lam_lai(goc, pdf, false)
    }

    pub fn mo_tu_ds_lam_lai(goc: &Path, pdf: Vec<PathBuf>, lam_lai: bool) -> Self {
        chuyen_du_lieu_cu(goc);
        let ids = kho::ids_cua(&pdf);
        // Dữ liệu bản 2.3 của thư mục này (1 lần) → kho, trước khi đọc / làm lại
        super::chuyen_kho::chuyen(goc, &pdf, &ids);
        if lam_lai {
            let ds: Vec<Id> = ids.iter().flatten().copied().collect();
            let _ = kho::lam_lai(&ds, crate::chung::moc_sua::bay_gio_ms());
        }
        // Kết quả phân tích đã có: đọc từ kho 1 lượt (giữ khoá ngắn); còn lại đọc dung lượng song song
        let co_san: Vec<Option<Vec<TrangCache>>> = {
            let mut k = kho::kho();
            ids.iter().map(|id| id.and_then(|id| k.phan_tich(id))).collect()
        };
        let ho_so = pdf
            .into_par_iter()
            .zip(ids.into_par_iter())
            .zip(co_san.into_par_iter())
            .map(|((pdf, id), co_san)| {
                let tuong_doi = duong_dan_ghi(goc, &pdf);
                if let Some(trang) = co_san {
                    return HoSoPhanTich { pdf, tuong_doi, id, doi: false, trang, loi: None };
                }
                match doc_thong_tin_file(&pdf) {
                    Ok(tt) => HoSoPhanTich { pdf, tuong_doi, id, doi: false, trang: tt.into_iter().map(|thong_tin| TrangCache { thong_tin, ..Default::default() }).collect(), loi: None },
                    Err(e) => HoSoPhanTich { pdf, tuong_doi, id, doi: false, trang: Vec::new(), loi: Some(e) },
                }
            })
            .collect();
        Self { goc: goc.to_path_buf(), ho_so }
    }

    /// Xem trước khi Phân tích: gửi tên PDF từng thư mục ngay khi đọc xong thư mục đó (hiện dần, đúng thứ tự cây),
    /// rồi số trang của các file đã có cache. Không mở PDF nào.
    pub fn xem_truoc(goc: &Path, dung: &AtomicBool, gui: &std::sync::mpsc::Sender<XemTruocSuKien>) {
        let mut tat_ca = Vec::new();
        duyet_pdf_theo_cay(goc, dung, |ds| {
            tat_ca.extend(ds.iter().cloned());
            let _ = gui.send(XemTruocSuKien::Them(ds));
        });
        let _ = gui.send(XemTruocSuKien::DaDuyet);
        chuyen_du_lieu_cu(goc);
        // Chỉ PDF đã biết id (không đọc nội dung PDF ở bước xem trước)
        let so: Vec<Option<usize>> = {
            let mut k = kho::kho();
            tat_ca.iter().map(|pdf| k.id_da_biet(pdf).and_then(|id| k.phan_tich(id)).map(|t| t.len())).collect()
        };
        let _ = gui.send(XemTruocSuKien::SoTrang(so));
    }

    pub fn duong_dan_pdf(&self) -> Vec<PathBuf> {
        self.ho_so.iter().map(|h| h.pdf.clone()).collect()
    }

    /// Trang cần (chạy lại) phân tích với Cấu hình `ch`: chưa có kết quả, thiếu loại quét vừa bật,
    /// hoặc trang nội dung cần tầng 2 hướng sau khi tăng độ tin cậy. Bỏ trang đã xoá khỏi lưới.
    pub fn viec_con_thieu(&self, ch: &CauHinhPhanTich) -> Vec<ViecTrang> {
        let mut ds = Vec::new();
        for (file, hs) in self.ho_so.iter().enumerate() {
            for (i, t) in hs.trang.iter().enumerate() {
                if t.trang_thai & cache_trang::DA_XOA != 0 {
                    continue;
                }
                let thieu = match &t.ket_qua {
                    None => ch.quet_trang || ch.quet_ma || ch.quet_xoay,
                    Some(kq) => {
                        let noi_dung = { let n = gan_nhan(kq, &CauHinhPhanTich { quet_xoay: false, ..ch.clone() }); n.nhan == Nhan::NoiDung && !n.nghi_trang };
                        (ch.quet_ma && !kq.da_quet_ma)
                            || (ch.quet_trang && kq.chi_so.is_none())
                            || (ch.quet_xoay && noi_dung && kq.huong.map_or(true, |h| can_tang_2(&h, ch.tin_cay_xoay)))
                    }
                };
                if thieu {
                    ds.push(ViecTrang { file, trang: i + 1 });
                }
            }
        }
        ds
    }

    /// Ghi kết quả 1 trang từ hàng đợi (giữ trạng thái duyệt của người dùng).
    pub fn nhan_ket_qua(&mut self, viec: ViecTrang, kq: KetQuaTrang) {
        if let Some(h) = self.ho_so.get_mut(viec.file) {
            if let Some(t) = h.trang.get_mut(viec.trang - 1) {
                t.ket_qua = Some(kq);
                h.doi = true;
            }
        }
    }

    /// Ghi vào kho kết quả phân tích **mới** (hồ sơ có `doi`) — ghi nối, không ghi lại hồ sơ không đổi. Trả số hồ sơ
    /// ghi lỗi (ổ đầy… — giữ `doi`, lần sau ghi lại).
    pub fn ghi_cache(&mut self) -> usize {
        let mut k = kho::kho();
        for h in self.ho_so.iter_mut().filter(|h| h.doi) {
            if let Some(id) = h.id {
                k.ghi_phan_tich(id, &h.trang);
            }
        }
        match k.day() {
            Ok(()) => {
                self.ho_so.iter_mut().for_each(|h| h.doi = false);
                0
            }
            Err(_) => self.ho_so.iter().filter(|h| h.doi).count(),
        }
    }

    /// Nhãn tự động theo Cấu hình (chỉ index / trắng; trang nội dung không ghi).
    pub fn bang_nhan_tu_dong(&self, ch: &CauHinhPhanTich) -> BangNhan {
        let mut bang = BangNhan::new();
        for hs in &self.ho_so {
            for (i, t) in hs.trang.iter().enumerate() {
                let Some(kq) = &t.ket_qua else { continue };
                let n = gan_nhan(kq, ch).nhan;
                if n != Nhan::NoiDung {
                    bang.entry(hs.tuong_doi.clone()).or_default().insert(i + 1, n);
                }
            }
        }
        bang
    }
}

/// Phân tích cả thư mục không cần giao diện (CLI): chạy hàng đợi cho trang còn thiếu, ghi cache, trả phiên.
pub fn phan_tich_thu_muc(goc: &Path, ch: &CauHinhPhanTich, tien_do: &dyn Fn(usize, usize)) -> PhienPhanTich {
    use super::hang_doi::{chay, HangDoi, SuKienPhanTich};
    let dung = AtomicBool::new(false);
    let mut phien = PhienPhanTich::mo(goc, &dung);
    let viec = phien.viec_con_thieu(ch);
    let tong = viec.len();
    if tong > 0 {
        let so_luong = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let (gui, nhan) = std::sync::mpsc::channel();
        chay(HangDoi::moi(viec), std::sync::Arc::new(phien.duong_dan_pdf()), ch.clone(), so_luong, gui);
        let mut xong = 0;
        for sk in nhan {
            match sk {
                SuKienPhanTich::Trang { viec, kq, .. } => phien.nhan_ket_qua(viec, kq),
                SuKienPhanTich::Loi { .. } => {}
                SuKienPhanTich::Xong => break,
            }
            xong += 1;
            tien_do(xong, tong);
        }
    }
    phien.ghi_cache();
    phien
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mo_lan_2_dung_cache_khong_phan_tich_lai_va_bat_them_loai_quet() {
        let goc = std::env::temp_dir().join(format!("dema4_phien_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("con")).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&goc.join("con/a.pdf"), 3);
        let chi_trang = CauHinhPhanTich { quet_ma: false, quet_xoay: false, ..Default::default() };
        let p1 = phan_tich_thu_muc(&goc, &chi_trang, &|_, _| {});
        assert_eq!(p1.ho_so[0].tuong_doi, "con/a.pdf");
        assert!(p1.ho_so[0].trang.iter().all(|t| t.ket_qua.as_ref().is_some_and(|k| k.chi_so.is_some() && !k.da_quet_ma)));
        // Mở lại: đủ kết quả từ cache, không còn việc
        let p2 = PhienPhanTich::mo(&goc, &AtomicBool::new(false));
        assert!(p2.viec_con_thieu(&chi_trang).is_empty());
        assert_eq!(p2.bang_nhan_tu_dong(&chi_trang)["con/a.pdf"].len(), 3, "3 trang chữ nhỏ → Trắng");
        // Bật thêm quét mã → mọi trang cần chạy (thiếu mã)
        assert_eq!(p2.viec_con_thieu(&CauHinhPhanTich { quet_xoay: false, ..Default::default() }).len(), 3);
        // PDF đổi → cache bị bỏ
        crate::chung::thu_nghiem::tao_pdf(&goc.join("con/a.pdf"), 4);
        let p3 = PhienPhanTich::mo(&goc, &AtomicBool::new(false));
        assert_eq!(p3.viec_con_thieu(&chi_trang).len(), 4);
        let _ = std::fs::remove_dir_all(&goc);
    }
}
