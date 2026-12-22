//! Phiên phân tích 1 thư mục đầu vào: tìm PDF, nạp kết quả phân tích từ kho (theo id nội dung PDF) hoặc đọc nhanh
//! dung lượng, liệt kê trang còn thiếu kết quả, nhận kết quả từ hàng đợi, ghi vào kho, xuất nhãn tự động. Dùng cho
//! CLI `--tach` và giao diện.

use crate::chung::pdf::cache_trang::TrangCache;
use crate::chung::kho::{self, Id};
use crate::chung::phan_tich::dung_luong::doc_thong_tin_file;
use crate::chung::phan_tich::hang_doi::ViecTrang;
use super::nhan::{duong_dan_ghi, BangNhan, Nhan};
use super::phan_tich::gan_nhan;
use crate::chung::phan_tich::phan_tich_trang::{viec_con_thieu, CauHinhPhanTich, KetQuaTrang};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::chung::du_lieu_an::chuyen_du_lieu_cu;
use crate::chung::duyet_thu_muc::duyet_pdf_theo_cay;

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
    /// Phân tích lại: số PDF giữ nhãn sửa tay vì giống hệt PDF ở thư mục khác (dùng chung dữ liệu trong kho).
    pub giu_nhan_trung: usize,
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
        // Văn bản đã tách ghi cạnh file gốc không phải hồ sơ
        let pdf = super::van_ban_da_tach::loc_pdf(goc, pdf);
        // Dừng giữa lúc duyệt: danh sách chưa đủ → không đụng kho (nhất là Phân tích lại), bên gọi bỏ phiên này
        if dung.load(std::sync::atomic::Ordering::Relaxed) {
            return Self { goc: goc.to_path_buf(), ho_so: Vec::new(), giu_nhan_trung: 0 };
        }
        Self::mo_tu_ds_lam_lai(goc, pdf, lam_lai)
    }

    /// Như `mo` nhưng dùng danh sách PDF đã duyệt sẵn (bước xem trước) — khỏi duyệt lại cây thư mục.
    #[allow(dead_code)] // chưa dùng
    pub fn mo_tu_ds(goc: &Path, pdf: Vec<PathBuf>) -> Self {
        Self::mo_tu_ds_lam_lai(goc, pdf, false)
    }

    pub fn mo_tu_ds_lam_lai(goc: &Path, pdf: Vec<PathBuf>, lam_lai: bool) -> Self {
        chuyen_du_lieu_cu(goc);
        let ids = kho::ids_cua(&pdf);
        // Dữ liệu bản 2.3 của thư mục này (1 lần) → kho, trước khi đọc / làm lại
        super::chuyen_kho::chuyen(goc, &pdf, &ids);
        {
            let mut k = kho::kho();
            k.nho_duong_dan(&pdf);
            let _ = k.day();
        }
        let mut giu_nhan_trung = 0;
        if lam_lai {
            let tat_ca: std::collections::HashSet<Id> = ids.iter().flatten().copied().collect();
            // PDF giống hệt ở thư mục khác dùng chung dữ liệu: chỉ phân tích lại, giữ nhãn sửa tay / xoá ghim của nó
            let trung = kho::kho().id_dung_noi_khac(&tat_ca, &pdf);
            giu_nhan_trung = trung.len();
            let ds: Vec<Id> = tat_ca.iter().filter(|id| !trung.contains(id)).copied().collect();
            let _ = kho::lam_lai(&ds, crate::chung::moc_sua::bay_gio_ms());
            // Làm lại từ đầu thật sự: bỏ cả lần xoá ghim của các PDF và đặt bộ đếm thao tác của thư mục về 0
            let mut k = kho::kho();
            for &id in &trung {
                k.bo_phan_tich(id);
            }
            super::xoa_ghim_trang::xoa_het_kho(&mut k, &ds, crate::chung::moc_sua::bay_gio_ms());
            super::dem_thao_tac::ghi(&mut k, goc, &super::dem_thao_tac::DemThaoTac { tong: 0, luc_cuoi: super::dem_thao_tac::bay_gio_giay() });
            let _ = k.day();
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
        Self { goc: goc.to_path_buf(), ho_so, giu_nhan_trung }
    }

    /// Xem trước khi Phân tích: gửi tên PDF từng thư mục ngay khi đọc xong thư mục đó (hiện dần, đúng thứ tự cây),
    /// rồi số trang của các file đã có cache. Không mở PDF nào.
    pub fn xem_truoc(goc: &Path, dung: &AtomicBool, gui: &std::sync::mpsc::Sender<XemTruocSuKien>) {
        let mut tat_ca = Vec::new();
        let bo = super::van_ban_da_tach::can_bo_qua(goc);
        duyet_pdf_theo_cay(goc, dung, |ds| {
            let ds: Vec<PathBuf> = ds.into_iter().filter(|p| !bo.contains(&super::dau_ra::khoa(p))).collect();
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

    /// Trang cần (chạy lại) phân tích với Cấu hình `ch` (xem `viec_con_thieu` của động cơ phân tích); bỏ trang đã xoá
    /// khỏi lưới.
    pub fn viec_con_thieu(&self, ch: &CauHinhPhanTich) -> Vec<ViecTrang> {
        viec_con_thieu(self.ho_so.iter().map(|h| h.trang.as_slice()), ch)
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
    use crate::chung::phan_tich::hang_doi::{chay, HangDoi, SuKienPhanTich};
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
        assert!(p1.ho_so[0].trang.iter().all(|t| t.ket_qua.as_ref().is_some_and(|k| k.chi_so.is_some() && k.loai_quet.is_none())));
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
