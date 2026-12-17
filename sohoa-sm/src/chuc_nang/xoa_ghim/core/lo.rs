//! Chạy Xóa ghim cả thư mục: id nội dung các PDF (bảng đường dẫn kho Tách), vùng chung + vùng riêng từng PDF,
//! song song theo file trên pool riêng; mỗi file xong báo 1 lần. Đọc trạng thái từng file (nhật ký + id file kết
//! quả đang có) để màn biết file nào đã xoá / chưa / kết quả mất.
//!
//! Cặp (nguồn, đích) có đích trùng nguồn = ghi đè: nhật ký theo id nguồn gốc (`xuat::id_goc`). File đang là kết quả
//! ghi đè của lần chạy trước là nội dung mới: vùng / thao tác riêng, duyệt, kết quả quét của nó khoá theo id hiện tại
//! (bản của nguồn gốc đã áp vào file, giữ nguyên trong kho, không áp lại) và chỉ chạy lại khi cấu hình thuần xoá ghim.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use rayon::prelude::*;

use super::kho::{self as kho_xg, CauHinhXuat, NhatKy};
use super::net_but::NetBut;
use super::thao_tac::ThaoTac;
use super::vung::Vung;
use super::xu_ly::TuyChon;
use super::xuat::{self, KetQuaFile, TuyChonChay, VungChay};
use crate::chung::kho::{ids_cua_trong, Id, Kho};

/// Lỗi của file bị bỏ vì người dùng bấm Dừng (không tính là lỗi file).
pub const DA_DUNG: &str = "đã dừng";

/// File ghi đè đang là kết quả của lần chạy trước (id nội dung = id kết quả trong nhật ký) mà cấu hình có thao tác không
/// lặp lại được (xoay / nghiêng / cắt / bỏ trang): xử lý lại sẽ cộng dồn xoay / nghiêng / cắt và lệch chỉ số trang đã
/// bỏ nên bỏ qua (không tính là lỗi file). Cấu hình chỉ có vùng xoá / bảo vệ / vô đối thì vẫn chạy lại được.
pub const DA_GHI_DE_TRUOC: &str = "đã ghi đè trước đó — bỏ qua để tránh xoay / bỏ trang lần nữa";

/// Xoá ghim các cặp (nguồn, đích) `viec` chỉ với vùng chung `chung` (không thao tác hình học chung, mặc định từng
/// trang); `bao(i, kết quả)` gọi từ luồng xử lý khi xong file thứ `i`. Bấm Dừng: file đang làm dừng ở trang kế, file
/// chưa làm báo `DA_DUNG`.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn chay(
    kho_tach: &Mutex<Kho>,
    kho: &Mutex<Kho>,
    viec: &[(PathBuf, PathBuf)],
    chung: &[Vung],
    tc: &TuyChon,
    xuat_ch: &CauHinhXuat,
    dung: &AtomicBool,
    bao: impl Fn(usize, Result<KetQuaFile, String>) + Sync,
) {
    chay_thao_tac(kho_tach, kho, viec, chung, &[], &[], tc, xuat_ch, TuyChonChay::default(), dung, bao)
}

/// Xoá ghim + xoay / nghiêng / cắt / bỏ trang: vùng chung `chung` và thao tác hình học chung `tt_chung` (Mọi / Lẻ / Chẵn
/// của thư mục) áp mọi file; mỗi file nạp thêm vùng + thao tác riêng (Trang chọn) và trang gán Trắng đã duyệt từ kho
/// theo id nguồn gốc. Ưu tiên Trang chọn > Lẻ / Chẵn > Mọi trang. `chay_ch`: lô trang (Lô 10) — không đổi kết quả.
#[allow(clippy::too_many_arguments)]
pub fn chay_thao_tac(
    kho_tach: &Mutex<Kho>,
    kho: &Mutex<Kho>,
    viec: &[(PathBuf, PathBuf)],
    chung: &[Vung],
    tt_chung: &[ThaoTac],
    net_chung: &[NetBut],
    tc: &TuyChon,
    xuat_ch: &CauHinhXuat,
    chay_ch: TuyChonChay,
    dung: &AtomicBool,
    bao: impl Fn(usize, Result<KetQuaFile, String>) + Sync,
) {
    let ids = ids_cua_trong(kho_tach, &viec.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
    let bang = kho_xg::nguon_theo_ket_qua(&mut kho.lock().unwrap_or_else(|e| e.into_inner()));
    xuat::pool().install(|| {
        viec.par_iter().enumerate().for_each(|(i, (nguon, dich))| {
            if dung.load(Ordering::Relaxed) {
                bao(i, Err(DA_DUNG.into()));
                return;
            }
            let Some(id) = ids[i] else {
                bao(i, Err("không đọc được file".into()));
                return;
            };
            // Dữ liệu riêng khoá theo nội dung hiện tại của file: file là kết quả ghi đè thì đó là nội dung mới, bản của
            // nguồn gốc đã áp vào file rồi
            let (rieng, trang_trang) = {
                let mut k = kho.lock().unwrap_or_else(|e| e.into_inner());
                (kho_xg::doc_vung_file(&mut k, id).unwrap_or_default(), trang_bo(&mut k, id))
            };
            let vc = VungChay { chung, rieng: &rieng.vung, tt_chung, tt_rieng: &rieng.thao_tac, trang_trang: &trang_trang, net_chung, net_rieng: &rieng.net, ..Default::default() };
            if nguon == dich && bang.contains_key(&id) && !chay_lai_duoc(&vc, tc) {
                bao(i, Err(DA_GHI_DE_TRUOC.into()));
                return;
            }
            // Panic trong 1 file (thư viện PDF / ảnh) chỉ thành lỗi của file đó, các file khác trong lô chạy tiếp
            bao(i, crate::chung::chan_panic::chay("xoá ghim", || xuat::xoa_ghim_file_voi(kho, &bang, nguon, id, dich, &vc, tc, xuat_ch, chay_ch, dung)));
        });
    });
}

/// Cấu hình `vc` chạy lại được trên file đã ghi đè: chỉ có vùng xoá / bảo vệ / vô đối (xoá lần nữa lên kết quả cũ vẫn
/// đúng). Có xoay (khác 0), nghiêng (tay hoặc tự động), vùng cắt / khung giữ hoặc trang bỏ thì xử lý lại sẽ áp lần nữa.
pub fn chay_lai_duoc(vc: &VungChay, tc: &TuyChon) -> bool {
    !tc.tu_nghieng && vc.trang_trang.is_empty() && !vc.tat_ca().iter().any(|v| v.loai.la_cat()) && vc.thao_tac().iter().all(|t| t.gia_tri == 0)
}

/// Trang (từ 0, tăng dần) người dùng đã duyệt là Trắng — bỏ khi xuất. Khoá theo id nội dung như vùng riêng.
fn trang_bo(k: &mut crate::chung::kho::Kho, id: Id) -> Vec<u32> {
    kho_xg::doc_duyet(k, id).map(|d| d.trang.iter().filter(|(_, t)| t.nhan == Some(kho_xg::NhanDuyet::Trang)).map(|(&p, _)| p).collect()).unwrap_or_default()
}

/// Phần đã biết của 1 file để tính trạng thái (mã cấu hình tính lại theo vùng / tuỳ chọn hiện tại).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TinhTrangFile {
    pub nhat_ky: Option<NhatKy>,
    /// Id file đang có ở đường dẫn kết quả (`None` = không có).
    pub id_dich: Option<Id>,
    /// File ghi đè đang là kết quả của lần chạy trước (nội dung mới: dữ liệu riêng bên dưới khoá theo id hiện tại).
    pub da_ghi_de: bool,
    pub vung_rieng: Vec<Vung>,
    /// Thao tác hình học riêng của file (Trang chọn).
    pub thao_tac: Vec<ThaoTac>,
    /// Nét bút lông xoá riêng của file (Trang chọn).
    pub net_rieng: Vec<NetBut>,
    /// Trang gán Trắng đã duyệt (từ 0, tăng dần) — vào mã cấu hình như lúc chạy.
    pub trang_trang: Vec<u32>,
}

/// Đọc trạng thái mọi file (đọc 64 KB đầu + cuối từng file kết quả — chạy ở luồng nền).
/// Cặp ghi đè (đích = nguồn): file hiện tại là kết quả đã biết → nhật ký của nguồn gốc (→ "đã xoá"), không thì không
/// có nhật ký (→ "chưa xoá"); `id_dich` = id file hiện tại; vùng riêng theo id hiện tại của file.
pub fn doc_tinh_trang(kho_tach: &Mutex<Kho>, kho: &Mutex<Kho>, viec: &[(PathBuf, PathBuf)]) -> Vec<TinhTrangFile> {
    let ids = ids_cua_trong(kho_tach, &viec.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
    let id_dich: Vec<Option<Id>> = viec.par_iter().zip(ids.par_iter()).map(|((n, d), id)| if n == d { *id } else { xuat::id_file(d) }).collect();
    let mut k = kho.lock().unwrap_or_else(|e| e.into_inner());
    let bang = if viec.iter().any(|(n, d)| n == d) { kho_xg::nguon_theo_ket_qua(&mut k) } else { Default::default() };
    viec.iter()
        .zip(ids.iter().zip(id_dich))
        .map(|((n, d), (id, id_dich))| match id {
            Some(id) => {
                let id_nk = if n == d { bang.get(id).copied() } else { Some(*id) };
                let vf = kho_xg::doc_vung_file(&mut k, *id).unwrap_or_default();
                TinhTrangFile {
                    nhat_ky: id_nk.and_then(|i| kho_xg::doc_nhat_ky(&mut k, i)),
                    id_dich,
                    da_ghi_de: n == d && bang.contains_key(id),
                    vung_rieng: vf.vung,
                    thao_tac: vf.thao_tac,
                    net_rieng: vf.net,
                    trang_trang: trang_bo(&mut k, *id),
                }
            }
            None => TinhTrangFile { id_dich, ..Default::default() },
        })
        .collect()
}

/// Trạng thái 1 file: mã cấu hình tính đúng như lúc chạy (`VungChay`) — vùng + thao tác chung và riêng, trang bỏ, tuỳ
/// chọn — rồi so với nhật ký. File ghi đè đã là kết quả mà cấu hình hiện tại không chạy lại được (xoay / cắt / bỏ trang
/// sẽ áp lần nữa) coi là xong: lượt chạy sẽ bỏ qua nó nên không đếm là cần chạy.
pub fn trang_thai_thao_tac(tt: &TinhTrangFile, chung: &[Vung], tt_chung: &[ThaoTac], net_chung: &[NetBut], tc: &TuyChon, xuat_ch: &CauHinhXuat) -> xuat::TrangThai {
    let vc = VungChay { chung, rieng: &tt.vung_rieng, tt_chung, tt_rieng: &tt.thao_tac, trang_trang: &tt.trang_trang, net_chung, net_rieng: &tt.net_rieng, ..Default::default() };
    match xuat::trang_thai(tt.nhat_ky.as_ref(), tt.id_dich, vc.ma_cau_hinh(tc, xuat_ch)) {
        xuat::TrangThai::DaXoa { dung_cau_hinh: false } if tt.da_ghi_de && !chay_lai_duoc(&vc, tc) => xuat::TrangThai::DaXoa { dung_cau_hinh: true },
        khac => khac,
    }
}

/// Id nội dung của từng file nguồn trong `viec` — khoá vùng riêng, duyệt, kết quả quét. `None` = không đọc được file.
pub fn ids_file(kho_tach: &Mutex<Kho>, viec: &[(PathBuf, PathBuf)]) -> Vec<Option<Id>> {
    ids_cua_trong(kho_tach, &viec.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>())
}

/// Phần duyệt Nghi của 1 file: id (nguồn gốc) khoá mọi bản ghi, đã Scan hướng ở Xóa ghim chưa, nhóm trang và duyệt đã lưu.
#[derive(Clone, Debug, Default)]
pub struct DuLieuNghi {
    pub id: Option<Id>,
    pub da_quet: bool,
    pub nhom: super::quet::NhomTrang,
    pub duyet: kho_xg::DuyetFile,
    /// Kết quả quét thô (`QUET`) — để tính lại nhóm sau mỗi quyết định duyệt mà không đọc lại kho.
    pub ket_qua: Vec<crate::chung::pdf::cache_trang::TrangCache>,
}

/// Dữ liệu Nghi của từng file trong `viec` theo kết quả Scan hướng đã lưu (`QUET`) và duyệt đã lưu. Chỉ file đã Scan
/// hướng ở Xóa ghim (có bản ghi `QUET`) mới có trang Nghi: kết quả Phân tích của Tách không được dùng và thư mục chưa
/// Scan không chặn Thực hiện. File không đọc được hoặc chưa quét → nhóm rỗng. Khoá theo id nội dung hiện tại của file
/// như vùng riêng (`kho_tach` chỉ để tra id).
pub fn doc_nghi_chi_tiet(kho_tach: &Mutex<Kho>, kho: &Mutex<Kho>, viec: &[(PathBuf, PathBuf)], ch: &crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich) -> Vec<DuLieuNghi> {
    let id_vung = ids_file(kho_tach, viec);
    let mut k = kho.lock().unwrap_or_else(|e| e.into_inner());
    id_vung
        .iter()
        .map(|id| match id {
            Some(id) => {
                let quet = kho_xg::doc_quet(&mut k, *id);
                let duyet = kho_xg::doc_duyet(&mut k, *id).unwrap_or_default();
                let da_quet = quet.is_some();
                let kq = quet.unwrap_or_default();
                let nhom = if da_quet { super::quet::phan_nhom(&kq, &duyet, ch) } else { Default::default() };
                DuLieuNghi { id: Some(*id), da_quet, nhom, duyet, ket_qua: kq }
            }
            None => DuLieuNghi::default(),
        })
        .collect()
}

/// Nhóm Nghi (trắng / xoay) còn lại của từng file trong `viec` — chặn Thực hiện khi còn trang chưa duyệt.
pub fn doc_nghi(kho_tach: &Mutex<Kho>, kho: &Mutex<Kho>, viec: &[(PathBuf, PathBuf)], ch: &crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich) -> Vec<super::quet::NhomTrang> {
    doc_nghi_chi_tiet(kho_tach, kho, viec, ch).into_iter().map(|d| d.nhom).collect()
}

#[cfg(test)]
mod tests {
    use super::super::vung::{co_san, co_san_cat, ViTri};
    use super::*;
    use xuat::TrangThai;

    /// Trạng thái theo vùng chung, không thao tác hình học chung.
    fn trang_thai(tt: &TinhTrangFile, chung: &[Vung], tc: &TuyChon, xuat_ch: &CauHinhXuat) -> TrangThai {
        trang_thai_thao_tac(tt, chung, &[], &[], tc, xuat_ch)
    }

    #[test]
    fn chay_thu_muc_vung_rieng_trang_thai_va_dung() {
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(nguon.join("con")).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 2);
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("con/b.pdf"), 1);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ra = d.join("Nguon_xoaghim");
        let viec = xuat::ds_viec(&nguon, &ra, &AtomicBool::new(false));
        let chung = vec![co_san(ViTri::GocTrenTrai)];
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert!(tt.iter().all(|t| trang_thai(t, &chung, &tc, &xc) == TrangThai::ChuaXoa));
        let kq = Mutex::new(Vec::new());
        chay(&kt, &kx, &viec, &chung, &tc, &xc, &AtomicBool::new(false), |i, r| kq.lock().unwrap().push((i, r.map(|k| k.so_trang))));
        let mut kq = kq.into_inner().unwrap();
        kq.sort_by_key(|x| x.0);
        assert_eq!(kq, vec![(0, Ok(2)), (1, Ok(1))]);
        assert!(ra.join("a.pdf").exists() && ra.join("con/b.pdf").exists(), "giữ thư mục con, giữ tên");
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert!(tt.iter().all(|t| trang_thai(t, &chung, &tc, &xc) == TrangThai::DaXoa { dung_cau_hinh: true }));
        let khac = vec![co_san(ViTri::GocTrenPhai)];
        assert_eq!(trang_thai(&tt[0], &khac, &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false }, "đổi vùng → cấu hình đã đổi");
        std::fs::remove_dir_all(ra.join("con")).unwrap();
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai(&tt[1], &chung, &tc, &xc), TrangThai::KetQuaMat);
        // Dừng trước khi chạy: không file nào ghi, không sót file tạm
        let n = Mutex::new(0);
        chay(&kt, &kx, &viec, &chung, &tc, &xc, &AtomicBool::new(true), |_, r| {
            assert_eq!(r.unwrap_err(), DA_DUNG);
            *n.lock().unwrap() += 1;
        });
        assert_eq!(*n.lock().unwrap(), 2);
        assert!(!ra.join("con").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghi_de_trang_thai_chi_da_xoa_hoac_chua_xoa_vung_rieng_cua_nguon_goc_khong_ap_lai_sau_khi_ghi_de() {
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_de_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 2);
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("b.pdf"), 1);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ghi = kho_xg::CauHinhGhi { ghi_de: true, ..Default::default() };
        let viec = xuat::ds_viec_ghi(&nguon, &ghi, &AtomicBool::new(false)).unwrap();
        assert!(viec.iter().all(|(n, d)| n == d));
        let chung = vec![co_san(ViTri::GocTrenTrai)];
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        // Vùng riêng của a theo id trước khi ghi đè
        let id_a = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let rieng = vec![co_san(ViTri::GocDuoiPhai)];
        kho_xg::ghi_vung_file(&mut kx.lock().unwrap(), id_a, &kho_xg::VungFile { luc: 1, vung: rieng.clone(), ..Default::default() });
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert!(tt.iter().all(|t| trang_thai(t, &chung, &tc, &xc) == TrangThai::ChuaXoa));
        let kq = Mutex::new(Vec::new());
        chay_thao_tac(&kt, &kx, &viec[..1], &chung, &[], &[], &tc, &xc, TuyChonChay { lo_10: true }, &AtomicBool::new(false), |_, r| kq.lock().unwrap().push(r.map(|k| k.trang_xu_ly)));
        assert_eq!(kq.into_inner().unwrap(), vec![Ok(vec![0, 1])], "vùng riêng góc dưới phải áp mọi trang");
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert!(tt[0].da_ghi_de && tt[0].vung_rieng.is_empty(), "file đã ghi đè là nội dung mới: vùng riêng của nguồn gốc không áp lại");
        assert_eq!(kho_xg::doc_vung_file(&mut kx.lock().unwrap(), id_a).unwrap().vung, rieng, "bản của nguồn gốc vẫn nằm trong kho");
        assert_eq!(trang_thai(&tt[0], &chung, &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true });
        assert_eq!(trang_thai(&tt[0], &[co_san(ViTri::GocTrenPhai)], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false });
        assert_eq!(trang_thai(&tt[1], &chung, &tc, &xc), TrangThai::ChuaXoa);
        // File bị thay bằng nội dung khác (không phải kết quả đã biết) → chưa xoá, không "kết quả mất"
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai(&tt[0], &chung, &tc, &xc), TrangThai::ChuaXoa);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn thao_tac_chung_va_rieng_tung_file_do_dung_trang_va_doi_ma_cau_hinh() {
        use super::super::thao_tac::LoaiThaoTac;
        use super::super::vung::ApTrang;
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_tt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("b.pdf"), 3);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ra = d.join("Nguon_xoaghim");
        let viec = xuat::ds_viec(&nguon, &ra, &AtomicBool::new(false));
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        let tt = |ap_trang, loai, gia_tri| ThaoTac { loai, ap_trang, gia_tri };
        // Chung: Mọi 90°, Chẵn 270°. Riêng file a: Trang chọn 3 → 180°. Ưu tiên Trang chọn > Chẵn > Mọi
        let tt_chung = [tt(ApTrang::TatCa, LoaiThaoTac::Xoay, 90), tt(ApTrang::Chan, LoaiThaoTac::Xoay, 270)];
        let id_a = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let rieng = [tt(ApTrang::MotTrang(2), LoaiThaoTac::Xoay, 180)];
        kho_xg::ghi_vung_file(&mut kx.lock().unwrap(), id_a, &kho_xg::VungFile { luc: 1, thao_tac: rieng.to_vec(), ..Default::default() });
        let truoc = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(truoc[0].thao_tac, rieng, "doc_tinh_trang nạp thao tác riêng");
        assert!(truoc.iter().all(|t| trang_thai_thao_tac(t, &[], &tt_chung, &[], &tc, &xc) == TrangThai::ChuaXoa));
        let kq = Mutex::new(Vec::new());
        chay_thao_tac(&kt, &kx, &viec, &[], &tt_chung, &[], &tc, &xc, TuyChonChay::default(), &AtomicBool::new(false), |i, r| kq.lock().unwrap().push((i, r.map(|k| (k.so_trang_ra, k.so_xoay)))));
        let mut kq = kq.into_inner().unwrap();
        kq.sort_by_key(|x| x.0);
        assert_eq!(kq, vec![(0, Ok((3, 3))), (1, Ok((3, 3)))]);
        let goc = |ten: &str, so: i32| {
            let doc = mupdf::pdf::PdfDocument::open(ra.join(ten).to_str().unwrap()).unwrap();
            doc.find_page(so).unwrap().get_dict_inheritable("Rotate").unwrap().map_or(0, |v| v.as_int().unwrap())
        };
        assert_eq!([goc("a.pdf", 0), goc("a.pdf", 1), goc("a.pdf", 2)], [90, 270, 180], "a: Mọi 90°, Chẵn 270° (trang 2), Trang chọn 180° (trang 3)");
        assert_eq!([goc("b.pdf", 0), goc("b.pdf", 1), goc("b.pdf", 2)], [90, 270, 90], "b: không có phần riêng");
        // Nhật ký theo mã gồm thao tác: đúng cấu hình; thiếu thao tác chung (hoặc đổi) → cấu hình đã đổi
        let sau = doc_tinh_trang(&kt, &kx, &viec);
        assert!(sau.iter().all(|t| trang_thai_thao_tac(t, &[], &tt_chung, &[], &tc, &xc) == TrangThai::DaXoa { dung_cau_hinh: true }));
        assert!(sau.iter().all(|t| trang_thai(t, &[], &tc, &xc) == TrangThai::DaXoa { dung_cau_hinh: false }), "bỏ thao tác chung → không còn đúng cấu hình");
        let tt_doi = [tt(ApTrang::TatCa, LoaiThaoTac::Xoay, 180)];
        assert_eq!(trang_thai_thao_tac(&sau[1], &[], &tt_doi, &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false });
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn trang_trang_da_duyet_bi_bo_khi_chay_va_doi_ma_cau_hinh() {
        use super::super::kho::{DuyetFile, DuyetTrang, NhanDuyet};
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_bo_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("b.pdf"), 3);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ra = d.join("Nguon_xoaghim");
        let viec = xuat::ds_viec(&nguon, &ra, &AtomicBool::new(false));
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        let id_a = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let duyet = |trang: &[(u32, Option<NhanDuyet>)]| DuyetFile { luc: 1, trang: trang.iter().map(|&(t, nhan)| (t, DuyetTrang { nhan, xac_nhan_xoay: false })).collect() };
        // Trang 1 của a gán Trắng; trang 2 gán Nội dung (giữ)
        kho_xg::ghi_duyet(&mut kx.lock().unwrap(), id_a, &duyet(&[(1, Some(NhanDuyet::Trang)), (2, Some(NhanDuyet::NoiDung))]));
        let truoc = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(truoc[0].trang_trang, vec![1], "chỉ nhãn Trắng vào danh sách bỏ");
        assert!(truoc[1].trang_trang.is_empty());
        let kq = Mutex::new(Vec::new());
        chay_thao_tac(&kt, &kx, &viec, &[], &[], &[], &tc, &xc, TuyChonChay::default(), &AtomicBool::new(false), |i, r| kq.lock().unwrap().push((i, r.map(|k| (k.so_trang, k.so_trang_ra)))));
        let mut kq = kq.into_inner().unwrap();
        kq.sort_by_key(|x| x.0);
        assert_eq!(kq, vec![(0, Ok((3, 2))), (1, Ok((3, 3)))]);
        let so_trang = |ten: &str| mupdf::pdf::PdfDocument::open(ra.join(ten).to_str().unwrap()).unwrap().page_count().unwrap();
        assert_eq!((so_trang("a.pdf"), so_trang("b.pdf")), (2, 3), "trang gán Trắng không có trong file ra");
        let sau = doc_tinh_trang(&kt, &kx, &viec);
        assert!(sau.iter().all(|t| trang_thai_thao_tac(t, &[], &[], &[], &tc, &xc) == TrangThai::DaXoa { dung_cau_hinh: true }));
        // Gán thêm / bỏ nhãn Trắng đổi mã cấu hình của đúng file đó
        kho_xg::ghi_duyet(&mut kx.lock().unwrap(), id_a, &duyet(&[(0, Some(NhanDuyet::Trang)), (1, Some(NhanDuyet::Trang))]));
        let doi = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai_thao_tac(&doi[0], &[], &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false });
        assert_eq!(trang_thai_thao_tac(&doi[1], &[], &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true });
        kho_xg::ghi_duyet(&mut kx.lock().unwrap(), id_a, &DuyetFile::default());
        let bo = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai_thao_tac(&bo[0], &[], &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false }, "bỏ nhãn Trắng cũng đổi mã");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn doc_nghi_theo_ket_qua_quet_va_duyet_da_luu() {
        use super::super::kho::{DuyetFile, DuyetTrang, NhanDuyet};
        use crate::chung::pdf::cache_trang::TrangCache;
        use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
        use crate::chung::phan_tich::dung_luong::ThongTinTrang;
        use crate::chung::phan_tich::phan_tich_trang::{CauHinhPhanTich, KetQuaTrang};
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_nghi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&d.join("a.pdf"), 3);
        crate::chung::thu_nghiem::tao_pdf(&d.join("b.pdf"), 1);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let viec = vec![(d.join("a.pdf"), d.join("a.pdf")), (d.join("b.pdf"), d.join("b.pdf"))];
        let ch = CauHinhPhanTich { quet_ma: false, ..Default::default() };
        let id_a = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let trang = |dam: f32| TrangCache { thong_tin: ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 }, ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None }), trang_thai: 0 };
        // Chưa quét gì → không chặn
        assert_eq!(super::super::quet::con_lai_tat_ca(&doc_nghi(&kt, &kx, &viec, &ch)), 0);
        // Kết quả có sẵn ở Tách nhưng chưa Scan hướng ở Xóa ghim (không có bản ghi QUET) → không chặn
        kt.lock().unwrap().ghi_phan_tich(id_a, &[trang(0.005), trang(0.02), trang(0.3)]);
        let tach_thoi = doc_nghi_chi_tiet(&kt, &kx, &viec, &ch);
        assert!(!tach_thoi[0].da_quet && super::super::quet::con_lai_tat_ca(&tach_thoi.iter().map(|d| d.nhom.clone()).collect::<Vec<_>>()) == 0, "chỉ Phân tích ở Tách thì không chặn");
        // Trang 0 dưới ngưỡng Trắng, trang 1 giữa 2 ngưỡng, trang 2 nội dung
        kho_xg::ghi_quet(&mut kx.lock().unwrap(), id_a, &[trang(0.005), trang(0.02), trang(0.3)]);
        let nhom = doc_nghi(&kt, &kx, &viec, &ch);
        assert!(doc_nghi_chi_tiet(&kt, &kx, &viec, &ch)[0].da_quet);
        assert_eq!(super::super::quet::con_lai_tung_loai(&nhom), (2, 0));
        assert_eq!((super::super::quet::con_lai_tat_ca(&nhom), nhom[1].con_lai()), (2, 0));
        // Duyệt: trang 0 Trắng (bỏ), trang 1 Nội dung → hết nghi, trang 0 vào danh sách bỏ
        let nhan = |n| DuyetTrang { nhan: Some(n), xac_nhan_xoay: false };
        kho_xg::ghi_duyet(&mut kx.lock().unwrap(), id_a, &DuyetFile { luc: 1, trang: [(0, nhan(NhanDuyet::Trang)), (1, nhan(NhanDuyet::NoiDung))].into_iter().collect() });
        let nhom = doc_nghi(&kt, &kx, &viec, &ch);
        assert_eq!((super::super::quet::con_lai_tat_ca(&nhom), nhom[0].bo.clone()), (0, vec![0]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nghi_chi_tu_quet_khong_gop_tach() {
        use crate::chung::pdf::cache_trang::TrangCache;
        use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
        use crate::chung::phan_tich::dung_luong::ThongTinTrang;
        use crate::chung::phan_tich::phan_tich_trang::{CauHinhPhanTich, KetQuaTrang};
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_nghi_khong_tach_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&d.join("a.pdf"), 3);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let viec = vec![(d.join("a.pdf"), d.join("a.pdf"))];
        let ch = CauHinhPhanTich { quet_ma: false, ..Default::default() };
        let id_a = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let trang = |dam: f32| TrangCache { thong_tin: ThongTinTrang { dung_luong: 1, rong: 595.0, cao: 842.0 }, ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None }), trang_thai: 0 };
        // Tách: cả 3 trang là nội dung; Xóa ghim: trang 0 trắng → chỉ QUET quyết định Nghi
        kt.lock().unwrap().ghi_phan_tich(id_a, &[trang(0.3), trang(0.3), trang(0.3)]);
        kho_xg::ghi_quet(&mut kx.lock().unwrap(), id_a, &[trang(0.005), trang(0.3), trang(0.3)]);
        let d_nghi = doc_nghi_chi_tiet(&kt, &kx, &viec, &ch);
        assert_eq!(d_nghi[0].nhom.nghi_trang.iter().map(|t| t.trang).collect::<Vec<_>>(), vec![0]);
        assert_eq!(d_nghi[0].ket_qua[0].ket_qua.as_ref().unwrap().chi_so.unwrap().dam, 0.005, "kết quả thô là của QUET");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghi_de_file_da_ghi_de_truoc_bi_bo_qua_khong_xoay_lan_nua() {
        use super::super::thao_tac::LoaiThaoTac;
        use super::super::vung::ApTrang;
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_de_lai_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 2);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ghi = kho_xg::CauHinhGhi { ghi_de: true, ..Default::default() };
        let viec = xuat::ds_viec_ghi(&nguon, &ghi, &AtomicBool::new(false)).unwrap();
        let xoay = [ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 90 }];
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        let chay_lai = || {
            let kq = Mutex::new(Vec::new());
            chay_thao_tac(&kt, &kx, &viec, &[], &xoay, &[], &tc, &xc, TuyChonChay::default(), &AtomicBool::new(false), |_, r| kq.lock().unwrap().push(r.map(|k| k.so_xoay)));
            kq.into_inner().unwrap()
        };
        let goc_trang = |p: &PathBuf| {
            let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
            doc.find_page(0).unwrap().get_dict_inheritable("Rotate").unwrap().map_or(0, |v| v.as_int().unwrap())
        };
        assert_eq!(chay_lai(), vec![Ok(2)], "lần đầu xoay 2 trang");
        assert_eq!(goc_trang(&viec[0].0), 90);
        let sau_lan_1 = std::fs::read(&viec[0].0).unwrap();
        // Lần 2 trên chính file đã ghi đè: bỏ qua, file không đổi byte, góc vẫn 90° (không thành 180°)
        assert_eq!(chay_lai(), vec![Err(DA_GHI_DE_TRUOC.to_string())]);
        assert_eq!(std::fs::read(&viec[0].0).unwrap(), sau_lan_1);
        assert_eq!(goc_trang(&viec[0].0), 90);
        // File bị thay bằng nội dung khác (không còn là kết quả đã biết) → xử lý như file mới
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        assert_eq!(chay_lai(), vec![Ok(3)]);
        // Không ghi đè (đích khác nguồn) thì chạy lại bình thường
        let ra = d.join("Ra");
        let viec_ra = xuat::ds_viec(&nguon, &ra, &AtomicBool::new(false));
        for _ in 0..2 {
            let kq = Mutex::new(Vec::new());
            chay_thao_tac(&kt, &kx, &viec_ra, &[], &xoay, &[], &tc, &xc, TuyChonChay::default(), &AtomicBool::new(false), |_, r| kq.lock().unwrap().push(r.is_ok()));
            assert_eq!(kq.into_inner().unwrap(), vec![true]);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn ghi_de_chay_lai_chi_xoa_ghim_theo_du_lieu_moi_va_khong_dem_file_bo_qua() {
        use super::super::thao_tac::LoaiThaoTac;
        use super::super::vung::ApTrang;
        let d = std::env::temp_dir().join(format!("dema4_lo_xg_de_xoa_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let nguon = d.join("Nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 2);
        let (kt, kx) = (Mutex::new(Kho::mo(&d.join("tach.bin")).unwrap()), Mutex::new(Kho::mo(&d.join("xg.bin")).unwrap()));
        let ghi = kho_xg::CauHinhGhi { ghi_de: true, ..Default::default() };
        let viec = xuat::ds_viec_ghi(&nguon, &ghi, &AtomicBool::new(false)).unwrap();
        let (tc, xc) = (TuyChon::default(), CauHinhXuat::default());
        let vung_trang = |ap_trang| Vung { ap_trang, ..co_san(ViTri::GocTrenTrai) };
        let chay = |chung: &[Vung], tt_chung: &[ThaoTac]| {
            let kq = Mutex::new(Vec::new());
            chay_thao_tac(&kt, &kx, &viec, chung, tt_chung, &[], &tc, &xc, TuyChonChay::default(), &AtomicBool::new(false), |_, r| kq.lock().unwrap().push(r.map(|k| k.trang_xu_ly)));
            kq.into_inner().unwrap()
        };
        // Vùng riêng của nguồn gốc (trang 1) áp ở lần đầu
        let id_goc = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        let rieng_goc = vec![vung_trang(ApTrang::MotTrang(1))];
        kho_xg::ghi_vung_file(&mut kx.lock().unwrap(), id_goc, &kho_xg::VungFile { luc: 1, vung: rieng_goc.clone(), ..Default::default() });
        assert_eq!(chay(&[], &[]), vec![Ok(vec![1])]);
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert!(tt[0].da_ghi_de);
        assert_eq!(trang_thai_thao_tac(&tt[0], &[], &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true }, "vừa ghi đè xong: đúng cấu hình, không đếm là cần chạy");
        // Chạy lại sau khi đổi vùng chung (chỉ vùng xoá): cho phép; vùng riêng cũ của nguồn gốc không áp lại (trang 1)
        let chung = [vung_trang(ApTrang::Le)];
        assert_eq!(trang_thai_thao_tac(&tt[0], &chung, &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false });
        assert_eq!(chay(&chung, &[]), vec![Ok(vec![0])], "chỉ vùng chung trang lẻ; vùng riêng cũ (trang 2) đã áp vào file");
        assert_eq!(kho_xg::doc_vung_file(&mut kx.lock().unwrap(), id_goc).unwrap().vung, rieng_goc, "không ghi gì vào bản của nguồn gốc");
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai_thao_tac(&tt[0], &chung, &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true });
        // Vùng riêng mới vẽ trên nội dung hiện tại khoá theo id hiện tại và được dùng khi chạy lại
        let id_hien = ids_cua_trong(&kt, &[viec[0].0.clone()])[0].unwrap();
        assert_ne!(id_hien, id_goc);
        kho_xg::ghi_vung_file(&mut kx.lock().unwrap(), id_hien, &kho_xg::VungFile { luc: 2, vung: vec![vung_trang(ApTrang::MotTrang(1))], ..Default::default() });
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai_thao_tac(&tt[0], &chung, &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: false });
        assert_eq!(chay(&chung, &[]), vec![Ok(vec![0, 1])]);
        // Cấu hình có xoay: chạy sẽ cộng dồn → bỏ qua, và không đếm là cần chạy dù mã cấu hình đã đổi
        let sau = std::fs::read(&viec[0].0).unwrap();
        let xoay = [ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 90 }];
        let tt = doc_tinh_trang(&kt, &kx, &viec);
        assert_eq!(trang_thai_thao_tac(&tt[0], &chung, &xoay, &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true });
        assert_eq!(chay(&chung, &xoay), vec![Err(DA_GHI_DE_TRUOC.to_string())]);
        assert_eq!(std::fs::read(&viec[0].0).unwrap(), sau);
        // Vùng cắt chung cũng không lặp lại được
        let cat = [co_san_cat(ViTri::CanhTrai)];
        assert_eq!(trang_thai_thao_tac(&tt[0], &cat, &[], &[], &tc, &xc), TrangThai::DaXoa { dung_cau_hinh: true });
        assert_eq!(chay(&cat, &[]), vec![Err(DA_GHI_DE_TRUOC.to_string())]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
