//! Dựng PDF scan tổng hợp cho test (không dùng file ngoài): bộ ghép đối tượng + ảnh mẫu + vẽ trang bằng MuPDF.

use super::anh::Anh;
use mupdf::pdf::PdfDocument;

/// Bộ ghép PDF thô: đối tượng đánh số từ 1, xuất bảng xref đúng.
pub(crate) struct TaoPdf {
    doi_tuong: Vec<Vec<u8>>,
}

impl TaoPdf {
    pub fn moi() -> Self {
        TaoPdf { doi_tuong: Vec::new() }
    }

    /// Giữ chỗ 1 số đối tượng (điền sau bằng `dat`).
    pub fn cap(&mut self) -> usize {
        self.doi_tuong.push(Vec::new());
        self.doi_tuong.len()
    }

    pub fn dat(&mut self, so: usize, noi_dung: &str) {
        self.doi_tuong[so - 1] = noi_dung.as_bytes().to_vec();
    }

    pub fn them(&mut self, noi_dung: &str) -> usize {
        let so = self.cap();
        self.dat(so, noi_dung);
        so
    }

    /// Đối tượng luồng: `<< {khoa} /Length n >> stream … endstream`.
    pub fn luong(&mut self, khoa: &str, du_lieu: &[u8]) -> usize {
        let so = self.cap();
        self.dat_luong(so, khoa, du_lieu);
        so
    }

    pub fn dat_luong(&mut self, so: usize, khoa: &str, du_lieu: &[u8]) {
        let mut b = format!("<< {khoa} /Length {} >>\nstream\n", du_lieu.len()).into_bytes();
        b.extend_from_slice(du_lieu);
        b.extend_from_slice(b"\nendstream");
        self.doi_tuong[so - 1] = b;
    }

    pub fn xuat(&self, goc: usize) -> Vec<u8> {
        let mut ra = b"%PDF-1.6\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut vi_tri = Vec::new();
        for (i, o) in self.doi_tuong.iter().enumerate() {
            vi_tri.push(ra.len());
            ra.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            ra.extend_from_slice(o);
            ra.extend_from_slice(b"\nendobj\n");
        }
        let xref = ra.len();
        ra.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", self.doi_tuong.len() + 1).as_bytes());
        for v in vi_tri {
            ra.extend_from_slice(format!("{v:010} 00000 n \n").as_bytes());
        }
        ra.extend_from_slice(format!("trailer\n<< /Size {} /Root {goc} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.doi_tuong.len() + 1).as_bytes());
        ra
    }

    /// Dựng cây trang: `trang` = các đối tượng trang đã tạo (số đối tượng); trả byte PDF. Mỗi đối tượng trang phải để
    /// `/Parent {cha} 0 R` — `cha` lấy bằng `cap()` trước rồi gọi `ket_thuc(cha, ...)`.
    pub fn ket_thuc(&mut self, cha: usize, trang: &[usize], mem: &str) -> Vec<u8> {
        let kids: String = trang.iter().map(|t| format!("{t} 0 R ")).collect();
        self.dat(cha, &format!("<< /Type /Pages /Kids [{kids}] /Count {} {mem} >>", trang.len()));
        let goc = self.them(&format!("<< /Type /Catalog /Pages {cha} 0 R >>"));
        self.xuat(goc)
    }
}

/// Điểm ảnh xám tất định: nền giấy `giay` + nhiễu nhỏ; vết tối (`toi`) trong các hộp `vet` = (x0, y0, x1, y1).
pub(crate) fn diem_xam(x: u32, y: u32, giay: u8, vet: &[(u32, u32, u32, u32)]) -> u8 {
    if vet.iter().any(|&(a, b, c, d)| x >= a && x < c && y >= b && y < d) {
        return 40;
    }
    let nhieu = (x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)).wrapping_add(x * y) >> 9 & 3;
    giay.saturating_add(nhieu as u8).saturating_sub(1)
}

/// Ảnh xám `rong × cao` (1 byte / điểm).
pub(crate) fn anh_xam(rong: u32, cao: u32, giay: u8, vet: &[(u32, u32, u32, u32)]) -> Vec<u8> {
    (0..cao).flat_map(|y| (0..rong).map(move |x| diem_xam(x, y, giay, vet))).collect()
}

/// Ảnh RGB (3 byte / điểm): nền giấy hơi ngả vàng, vết tối.
pub(crate) fn anh_rgb(rong: u32, cao: u32, vet: &[(u32, u32, u32, u32)]) -> Vec<u8> {
    (0..cao)
        .flat_map(|y| {
            (0..rong).flat_map(move |x| {
                let g = diem_xam(x, y, 238, vet);
                if g == 40 {
                    [40, 40, 40]
                } else {
                    [g, g.saturating_sub(6), g.saturating_sub(18)]
                }
            })
        })
        .collect()
}

/// Ảnh 1 bit đóng gói (bit 1 = trắng, 0 = đen): nền trắng, vết đen trong các hộp `vet`; dòng đệm tới byte.
pub(crate) fn anh_1_bit(rong: u32, cao: u32, vet: &[(u32, u32, u32, u32)]) -> Vec<u8> {
    let buoc = rong.div_ceil(8) as usize;
    let mut ra = vec![0xFFu8; buoc * cao as usize];
    for y in 0..cao {
        for x in 0..rong {
            if vet.iter().any(|&(a, b, c, d)| x >= a && x < c && y >= b && y < d) {
                ra[y as usize * buoc + x as usize / 8] &= !(0x80 >> (x % 8));
            }
        }
    }
    ra
}

pub(crate) fn jpeg_xam(rong: u32, cao: u32, giay: u8, vet: &[(u32, u32, u32, u32)], chat_luong: u8) -> Vec<u8> {
    let mut ra = Vec::new();
    jpeg_encoder::Encoder::new(&mut ra, chat_luong).encode(&anh_xam(rong, cao, giay, vet), rong as u16, cao as u16, jpeg_encoder::ColorType::Luma).unwrap();
    ra
}

pub(crate) fn jpeg_rgb(rong: u32, cao: u32, vet: &[(u32, u32, u32, u32)], chat_luong: u8, mau_con: jpeg_encoder::SamplingFactor) -> Vec<u8> {
    let mut ra = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut ra, chat_luong);
    e.set_sampling_factor(mau_con);
    e.encode(&anh_rgb(rong, cao, vet), rong as u16, cao as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    ra
}

/// Vẽ trang `so` (1-based) của PDF trong bộ nhớ ở `dpi`.
pub(crate) fn ve_trang(pdf: &[u8], so: usize, dpi: f32) -> Anh {
    let doc = PdfDocument::from_bytes(pdf).unwrap();
    ve_trang_doc(&doc, so, dpi)
}

pub(crate) fn ve_trang_doc(doc: &PdfDocument, so: usize, dpi: f32) -> Anh {
    let trang = doc.load_page(so as i32 - 1).unwrap();
    super::render::render_rgb(&trang, dpi).unwrap()
}

/// Số điểm khác nhau giữa 2 ảnh cùng cỡ ngoài hộp `[x0, y0, x1, y1)` (kênh nào lệch hơn `dung_sai` thì tính).
pub(crate) fn so_diem_khac_ngoai(a: &Anh, b: &Anh, hop: (usize, usize, usize, usize), dung_sai: i32) -> usize {
    assert_eq!((a.rong, a.cao, a.kenh), (b.rong, b.cao, b.kenh));
    let mut n = 0;
    for y in 0..a.cao {
        for x in 0..a.rong {
            if x >= hop.0 && x < hop.2 && y >= hop.1 && y < hop.3 {
                continue;
            }
            let o = (y * a.rong + x) * a.kenh;
            if (0..a.kenh).any(|c| (i32::from(a.du_lieu[o + c]) - i32::from(b.du_lieu[o + c])).abs() > dung_sai) {
                n += 1;
            }
        }
    }
    n
}

/// Điểm RGB của ảnh render tại `(x, y)`.
pub(crate) fn diem(a: &Anh, x: usize, y: usize) -> [u8; 3] {
    let o = (y * a.rong + x) * a.kenh;
    [a.du_lieu[o], a.du_lieu[o + 1], a.du_lieu[o + 2]]
}
