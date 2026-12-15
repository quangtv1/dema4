//! Kết quả bóc từng file ghi nối tiếp `boc_tach.jsonl` trong thư mục dữ liệu làm dở của thư mục nguồn (`du_lieu_an::thu_muc_an`):
//! nguồn sự thật để mở lại thấy kết quả đã đọc (kể cả khi tắt app giữa chừng) và dựng lại Excel. Mỗi dòng 1 bản ghi,
//! cùng file thì bản ghi sau thắng (đọc lại, sửa tay).

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::chay::KetQua;
use super::loai_tai_lieu::LoaiTaiLieu;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BanGhi {
    /// Đường dẫn tương đối so với thư mục nguồn.
    pub file: String,
    /// Tên loại tài liệu lúc đọc — đổi loại thì không dùng lại kết quả cũ.
    pub loai: String,
    #[serde(default)]
    pub so_trang: usize,
    /// biến → giá trị đã chuẩn hoá.
    #[serde(default)]
    pub gia_tri: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loi: Option<String>,
    /// Biến đã sửa tay (Lưu ở tab Kết quả) — bảng đáy tô nâu các ô này.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sua: Vec<String>,
    #[serde(default)]
    pub giay: f32,
    /// Token (vào, ra) đã dùng để đọc file này; bản ghi cũ / máy chủ không báo = 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub token_vao: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub token_ra: u64,
    /// Cảnh báo cần Kiểm tra (vd trang không trả JSON) — giá trị vẫn dùng được.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canh_bao: Option<String>,
    /// Câu trả lời thô từng trang (soát khi mô hình trả sai).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tho: Vec<(usize, String)>,
    /// Lúc tạo / sửa tay bản ghi (unix ms) — gộp phiên giữa 2 máy: bản sau cùng thắng. Bản ghi cũ không có = 0.
    #[serde(default)]
    pub luc: u64,
    /// Id nội dung PDF (kho Tách) — đổi tên / di chuyển / mở thư mục cha-con vẫn tìm lại kết quả. Bản ghi cũ không có.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<(u64, u64)>,
    /// Điểm tin cậy theo biến (chỉ ô có điểm). Bản ghi cũ không có = không tô; ô sửa tay bỏ điểm.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub diem: BTreeMap<String, super::diem_tin_cay::DiemO>,
    /// Vùng giá trị theo biến trên trang PDF (đối chiếu OCR) để tô trong khung xem. Bản ghi cũ không có = không tô.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vung: BTreeMap<String, super::doi_chieu_ocr::VungOcr>,
    /// Mã lần chạy đã ra bản ghi này (`yyyymmdd-HHMMSS` lúc bấm chạy; ReOCR có tiền tố `ReOCR `) — phân biệt kết quả
    /// các lần đọc cùng 1 file trong `boc_tach.jsonl`. Bản ghi cũ không có.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lan: String,
    /// Mô hình đã đọc file (tên trong Kho, kèm model). Bản ghi cũ không có.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mo_hinh: String,
    /// Đã Lưu sửa tay trên máy nhưng chưa "Đẩy lên" Excel / Google Sheet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chua_day: bool,
}

impl BanGhi {
    pub fn tu_ket_qua(file: &str, loai: &LoaiTaiLieu, kq: &KetQua) -> Self {
        Self {
            file: file.into(),
            loai: loai.ten.clone(),
            so_trang: kq.so_trang,
            gia_tri: loai.truong.iter().zip(&kq.gia_tri).map(|(t, g)| (t.bien.clone(), g.clone())).collect(),
            loi: None,
            sua: vec![],
            canh_bao: {
                let trang = (!kq.loi_trang.is_empty()).then(|| format!("Trang {} không trả JSON", kq.loi_trang.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ")));
                let cb: Vec<String> = trang.into_iter().chain(kq.canh_bao_ocr.clone()).collect();
                (!cb.is_empty()).then(|| cb.join("; "))
            },
            giay: kq.thoi_gian.as_secs_f32(),
            token_vao: kq.token.0,
            token_ra: kq.token.1,
            tho: kq.tho.clone(),
            luc: crate::chung::moc_sua::bay_gio_ms(),
            id: None,
            diem: super::diem_tin_cay::theo_bien(loai, &kq.diem),
            vung: super::doi_chieu_ocr::vung_theo_bien(loai, &kq.vung),
            lan: String::new(),
            mo_hinh: kq.mo_hinh.clone(),
            chua_day: false,
        }
    }

    pub fn loi(file: &str, loai: &LoaiTaiLieu, so_trang: usize, loi: &str) -> Self {
        Self { file: file.into(), loai: loai.ten.clone(), so_trang, gia_tri: BTreeMap::new(), loi: Some(loi.into()), sua: vec![], canh_bao: None, giay: 0.0, token_vao: 0, token_ra: 0, tho: vec![], luc: crate::chung::moc_sua::bay_gio_ms(), id: None, diem: BTreeMap::new(), vung: BTreeMap::new(), lan: String::new(), mo_hinh: String::new(), chua_day: false }
    }

    /// Điểm tin cậy theo thứ tự trường của loại.
    pub fn diem_theo_truong(&self, loai: &LoaiTaiLieu) -> Vec<Option<super::diem_tin_cay::DiemO>> {
        loai.truong.iter().map(|t| self.diem.get(&t.bien).cloned()).collect()
    }

    /// Giá trị theo thứ tự trường của loại (biến thiếu → rỗng).
    pub fn theo_truong(&self, loai: &LoaiTaiLieu) -> Vec<String> {
        loai.truong.iter().map(|t| self.gia_tri.get(&t.bien).cloned().unwrap_or_default()).collect()
    }
}

fn is_zero(x: &u64) -> bool {
    *x == 0
}

pub fn file_jsonl(thu_muc_nguon: &Path) -> PathBuf {
    crate::chung::du_lieu_an::thu_muc_an(thu_muc_nguon).join("boc_tach.jsonl")
}

pub fn ghi_them(f: &Path, b: &BanGhi) -> std::io::Result<()> {
    ghi_them_nhieu(f, std::slice::from_ref(b))
}

/// Ghi nối nhiều bản ghi trong 1 lần mở file (gộp hàng nghìn kết quả).
pub fn ghi_them_nhieu(f: &Path, ds: &[BanGhi]) -> std::io::Result<()> {
    if ds.is_empty() {
        return Ok(());
    }
    if let Some(cha) = f.parent() {
        std::fs::create_dir_all(cha)?;
    }
    // Dòng cuối ghi dở (tắt máy giữa chừng) → xuống dòng trước, không làm hỏng bản ghi mới.
    // Chỉ đọc 1 byte cuối (không đọc lại cả file mỗi lần ghi — thư mục lớn / ổ mạng).
    let mut tep = std::fs::OpenOptions::new().create(true).append(true).read(true).open(f)?;
    let do_dang = tep.metadata()?.len() > 0 && {
        let mut c = [0u8; 1];
        tep.seek(SeekFrom::End(-1))?;
        tep.read_exact(&mut c)?;
        c[0] != b'\n'
    };
    let mut noi_dung = String::from(if do_dang { "\n" } else { "" });
    for b in ds {
        noi_dung += &serde_json::to_string(b).map_err(std::io::Error::other)?;
        noi_dung.push('\n');
    }
    tep.write_all(noi_dung.as_bytes())
}

/// Bản ghi mới nhất của từng file thuộc loại `loai`; dòng hỏng (ghi dở khi tắt máy) bỏ qua.
/// Bản ghi lỗi không đè bản ghi đọc được trước đó (đọc lại / Chạy lại bị lỗi không làm mất kết quả tốt, giá trị sửa tay).
pub fn doc(f: &Path, loai: &str) -> HashMap<String, BanGhi> {
    let Ok(s) = std::fs::read_to_string(f) else { return HashMap::new() };
    doc_tat_ca(&s).into_iter().filter(|((_, l), _)| l == loai).map(|((file, _), b)| (file, b)).collect()
}

/// Bản ghi mới nhất của từng (file, loại) trong nội dung jsonl — cùng luật với `doc`: bản ghi sau thắng, riêng bản ghi
/// lỗi không đè bản ghi đọc được. Dòng hỏng bỏ qua.
pub fn doc_tat_ca(noi_dung: &str) -> HashMap<(String, String), BanGhi> {
    let mut ds: HashMap<(String, String), BanGhi> = HashMap::new();
    for mut b in noi_dung.lines().filter_map(|d| serde_json::from_str::<BanGhi>(d).ok()) {
        // Bản ghi cũ (trước 2.3) có thể giữ `\` (Windows) hoặc tên dạng NFD (Drive trên Mac): chuẩn về khoá chung
        b.file = crate::chung::duong_dan::chuan_duong_dan(&b.file);
        let k = (b.file.clone(), b.loai.clone());
        if !(b.loi.is_some() && ds.get(&k).is_some_and(|cu| cu.loi.is_none())) {
            ds.insert(k, b);
        }
    }
    ds
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::co_san;
    use super::*;

    #[test]
    fn ban_ghi_moi_co_moc_luc_ban_ghi_cu_khong_co_thi_bang_0() {
        let loai = super::super::loai_tai_lieu::co_san().remove(0);
        assert!(BanGhi::loi("a.pdf", &loai, 1, "x").luc > 0);
        let cu: BanGhi = serde_json::from_str(r#"{"file":"a.pdf","loai":"x"}"#).unwrap();
        assert_eq!(cu.luc, 0, "bản ghi trước 2.3 (không có `luc`) coi như cũ nhất");
    }

    #[test]
    fn ghi_doc_ban_ghi_sau_thang_va_bo_dong_hong() {
        let d = std::env::temp_dir().join(format!("dema4_bt_luu_{}", std::process::id()));
        let f = d.join("boc_tach.jsonl");
        let l = &co_san()[0];
        let kq = KetQua { so_trang: 3, gia_tri: ["Tờ trình", "15/TTr", "20/01/2015", "Phòng A", "Dự toán", ""].map(String::from).to_vec(), tho: vec![(1, "{}".into())], thoi_gian: std::time::Duration::from_millis(2100), loi_trang: vec![], token: (0, 0), mo_hinh: String::new(), diem: vec![None, Some(super::super::diem_tin_cay::DiemO { diem: 41, ly_do: "chữ '5' không chắc".into() }), None, None, None, None], canh_bao_ocr: None, vung: vec![] };
        ghi_them(&f, &BanGhi::tu_ket_qua("HS01/a.pdf", l, &kq)).unwrap();
        ghi_them(&f, &BanGhi::loi("HS01/b.pdf", l, 2, "Mô hình không trả JSON ở trang 1")).unwrap();
        std::fs::OpenOptions::new().append(true).open(&f).unwrap().write_all(b"{\"file\": \"ghi d").unwrap();
        let mut sua = BanGhi::tu_ket_qua("HS01/a.pdf", l, &kq);
        sua.gia_tri.insert("nguoi_ky".into(), "Trần Thị B".into());
        sua.sua = vec!["nguoi_ky".into()];
        ghi_them(&f, &sua).unwrap();
        let ds = doc(&f, &l.ten);
        assert_eq!(ds.len(), 2);
        assert_eq!(ds["HS01/a.pdf"].theo_truong(l)[5], "Trần Thị B", "bản sửa tay ghi sau thắng");
        assert_eq!(ds["HS01/a.pdf"].diem_theo_truong(l)[1].as_ref().map(|d| d.diem), Some(41), "điểm tin cậy lưu cùng bản ghi");
        let cu: BanGhi = serde_json::from_str(r#"{"file":"a.pdf","loai":"x"}"#).unwrap();
        assert!(cu.diem.is_empty(), "bản ghi cũ không có điểm");
        assert_eq!(ds["HS01/a.pdf"].sua, ["nguoi_ky"]);
        assert_eq!(ds["HS01/b.pdf"].loi.as_deref(), Some("Mô hình không trả JSON ở trang 1"));
        assert!(doc(&f, "Hợp đồng").is_empty(), "loại khác không dùng lại");
        // Đọc lại bị lỗi sau bản tốt: giữ bản tốt (kể cả giá trị sửa tay)
        ghi_them(&f, &BanGhi::loi("HS01/a.pdf", l, 3, "Máy chủ báo lỗi 500")).unwrap();
        assert_eq!(doc(&f, &l.ten)["HS01/a.pdf"].theo_truong(l)[5], "Trần Thị B");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ban_ghi_giu_ma_lan_va_mo_hinh_ban_cu_doc_duoc() {
        let l = &co_san()[0];
        let b = BanGhi { lan: "20261215-102000".into(), mo_hinh: "Gemini theo lô · gemini-2.5-flash".into(), ..BanGhi::loi("a.pdf", l, 1, "x") };
        let d = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<BanGhi>(&d).unwrap(), b);
        // Bản ghi cũ không có 2 trường: đọc được, để trống; trống thì không ghi ra
        let cu = serde_json::to_string(&BanGhi::loi("a.pdf", l, 1, "x")).unwrap();
        assert!(!cu.contains("\"lan\"") && !cu.contains("\"mo_hinh\""));
        assert_eq!(serde_json::from_str::<BanGhi>(&cu).unwrap().lan, "");
    }
}
