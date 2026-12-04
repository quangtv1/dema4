//! Vùng xem trang và dấu ký của màn làm việc. Mỗi file có nhiều nhất một dấu; dấu là một "dấu neo" (góc trang + khoảng
//! cách mép + cỡ, tính bằng mm) nên cùng một dấu đặt lên các khổ giấy khác nhau vẫn đúng chỗ. "Tất cả danh sách file": kéo
//! ở file nào thì mọi file dời theo; "Riêng từng file": chỉ file đang xem đổi. Dấu chỉ giữ trong bộ nhớ của thư mục
//! đang mở.
//!
//! Module vẽ bốn phần do màn sắp chỗ: thanh công cụ (đổi file, Trang ký, Vị trí dấu, Áp dụng, Thêm, Reset), cột trang
//! thu nhỏ, vùng xem (Từng trang / Liên tiếp / Lưới trang) và cụm chế độ xem + thu phóng ở thanh đáy.

mod trang;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};

use self::trang::{NenXem, Tin, Yeu};
use super::kieu::{self, font, KieuNut};
use super::MucFile;
use crate::giao_dien::chu_de;
use crate::chuc_nang::ky_so::core::bao_cao::NhomKq;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, SignatureMode};
use crate::chuc_nang::ky_so::core::lo::bo_tri_file::{hop_neo, neo_tu_hop, DauNeo, TrangNeo};
use crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::SuaTrang;
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor;

const PT_PER_MM: f64 = 72.0 / 25.4;
/// Cạnh dài ảnh trang lớn (điểm ảnh).
const CANH_TRANG: u32 = 1400;
/// Số trang tối đa có ảnh nhỏ.
const NHO_TOI_DA: usize = 400;
/// Số ảnh trang lớn giữ cùng lúc.
const LON_TOI_DA: usize = 12;
/// Khoảng cách mép của bốn vị trí góc (mm): 0 = dấu nằm sát hai mép của góc đã chọn.
pub(crate) const LE_GOC_MM: f64 = 0.0;
/// Cỡ dấu nhỏ nhất (mm).
const CO_TOI_THIEU_MM: f64 = 10.0;
/// Màu viền / nền số của trang đang xem ở cột trang thu nhỏ (như Xóa ghim).
const XANH_ANH_NHO: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
/// Điểm ảnh màn cho một pt của trang ở mức 100%.
const TI_LE_GOC: f32 = 0.6;
const MUC_ZOOM: [u32; 7] = [50, 75, 100, 125, 150, 200, 300];
const LE_XEM: f32 = 24.0;
const CAO_NHAN_TRANG_GOC: f32 = 22.0;
const HO_TRANG: f32 = 18.0;
const SO_BUOC_TOI_DA: usize = 50;
const CAO_HANG_GOC: f32 = 40.0;

/// Chiều cao nhãn dưới trang và hàng của thanh công cụ: khung chứa chữ nên đổi chậm hơn chữ theo cỡ chữ giao diện.
fn cao_nhan_trang() -> f32 {
    chu_de::khung(CAO_NHAN_TRANG_GOC)
}
fn cao_hang() -> f32 {
    chu_de::khung(if kieu::co_dien() { 34.0 } else { CAO_HANG_GOC })
}

/// Vị trí dấu ở thanh công cụ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViTriDau {
    /// Kéo tới đâu giữ đó.
    TuDo,
    /// Một trong bốn góc trang, cách mép [`LE_GOC_MM`].
    Goc(Anchor),
}

/// Trang đặt dấu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrangKy {
    Cuoi,
    Dau,
    /// Trang số `so_ky`.
    So,
    /// Bấm đúp trang để chọn (chung hoặc riêng từng file).
    TuChon,
}

/// Phạm vi áp của dấu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ApDung {
    Chung,
    Rieng,
}

/// Cách hiện trang ở vùng xem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheDoXem {
    TungTrang,
    LienTiep,
    Luoi,
}

/// Vùng đang nhận phím tắt (vùng vừa bấm chuột vào gần nhất).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VungFocus {
    DanhSach,
    Nho,
    Xem,
}

/// Yêu cầu vừa khung đang chờ (áp khi biết cỡ vùng xem).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vua {
    Ngang,
    Trang,
}

/// Dữ liệu màn truyền cho mỗi lần vẽ.
pub(crate) struct DauVao<'a> {
    pub(crate) cfg: &'a mut CauHinhKySo,
    pub(crate) ds: &'a [MucFile],
    pub(crate) xem: Option<usize>,
    /// Người ký để xem trước chữ trong dấu, và nơi vẽ nội dung dấu.
    pub(crate) nguoi: &'a super::thiet_ke_dau::NguoiXem,
    pub(crate) tk: &'a super::thiet_ke_dau::ThietKe,
    pub(crate) khoa: bool,
    /// Chữ ký đã có đang được chọn (chỉ số trong danh sách chữ ký của file đang xem): vùng của nó trên trang tô nền.
    pub(crate) chu_ky_chon: Option<usize>,
    /// Thứ tự các dòng đang hiện ở danh sách (để ◀ ▶ đổi file).
    pub(crate) thu_tu: &'a [usize],
}

impl DauVao<'_> {
    fn file(&self) -> Option<&MucFile> {
        self.xem.and_then(|i| self.ds.get(i))
    }

    fn an(&self) -> bool {
        self.cfg.hien_thi_hieu_luc() == SignatureMode::Hidden
    }
}

/// Điều vùng xem báo lại cho màn.
#[derive(Default)]
pub(super) struct KetQua {
    pub toast: Option<String>,
    /// Chỉ số file cần chuyển tới.
    pub den_file: Option<usize>,
    /// Vừa bấm vào vùng của chữ ký đã có thứ mấy (trong danh sách chữ ký của file đang xem).
    pub chon_chu_ky: Option<usize>,
    /// Vừa bấm vào chỗ trống của trang: bỏ chọn chữ ký đang chọn.
    pub bo_chon_chu_ky: bool,
    /// Vừa bấm nút xoay trên trang thu nhỏ thứ mấy (số trang đang hiện, từ 1).
    pub xoay_trang: Option<u32>,
    /// Vừa nhấn Delete ở cột trang thu nhỏ: bỏ trang đang xem.
    pub xoa_trang: Option<u32>,
}

/// Mọi thứ về dấu của thư mục đang mở (một bước hoàn tác là một bản sao của cấu trúc này).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoDau {
    /// File đã có dấu.
    pub co_dau: HashSet<PathBuf>,
    /// Dấu chung (trường `trang` không dùng: trang lấy theo `trang_ky`).
    pub chung: DauNeo,
    /// Dấu riêng của từng file.
    pub rieng: HashMap<PathBuf, DauNeo>,
    pub trang_ky: TrangKy,
    pub so_ky: u32,
    /// Trang tự chọn chung và riêng từng file (từ 1).
    pub tu_chung: TrangNeo,
    pub trang_tu: HashMap<PathBuf, u32>,
    pub vi_tri: ViTriDau,
    pub ap_dung: ApDung,
}

impl Default for BoDau {
    fn default() -> Self {
        Self {
            co_dau: HashSet::new(),
            chung: DauNeo { goc: Anchor::Br, le_mm: (LE_GOC_MM, LE_GOC_MM), co_mm: crate::chuc_nang::ky_so::core::cau_hinh::DAU_CO_MAC_DINH_MM, trang: TrangNeo::Cuoi },
            rieng: HashMap::new(),
            trang_ky: TrangKy::Cuoi,
            so_ky: 2,
            tu_chung: TrangNeo::Cuoi,
            trang_tu: HashMap::new(),
            vi_tri: ViTriDau::TuDo,
            ap_dung: ApDung::Chung,
        }
    }
}

impl BoDau {
    /// Trang đặt dấu của `file`.
    pub(crate) fn trang_neo(&self, file: &Path) -> TrangNeo {
        match self.trang_ky {
            TrangKy::Cuoi => TrangNeo::Cuoi,
            TrangKy::Dau => TrangNeo::Dau,
            TrangKy::So => TrangNeo::So(self.so_ky.max(1)),
            TrangKy::TuChon => match (self.ap_dung, self.trang_tu.get(file)) {
                (ApDung::Rieng, Some(&t)) => TrangNeo::So(t),
                _ => self.tu_chung,
            },
        }
    }

    /// Dấu neo đang áp cho `file` (kể cả khi file chưa được thêm dấu).
    pub(crate) fn neo(&self, file: &Path) -> DauNeo {
        DauNeo { trang: self.trang_neo(file), ..*self.rieng.get(file).unwrap_or(&self.chung) }
    }

    /// Đặt dấu của `file` ở trang `p` (từ 1) trong file có `n` trang; file chưa có dấu thì thêm dấu.
    pub(crate) fn dat_trang(&mut self, file: &Path, p: u32, n: u32) -> Option<String> {
        self.co_dau.insert(file.to_owned());
        if self.trang_neo(file).trong(n) == p {
            return None;
        }
        let ten_trang = |t: TrangNeo| match t {
            TrangNeo::Cuoi => "trang cuối".to_owned(),
            TrangNeo::Dau => "trang đầu".to_owned(),
            TrangNeo::So(k) => format!("trang {k}"),
        };
        let chung = if p == n { TrangNeo::Cuoi } else if p == 1 { TrangNeo::Dau } else { TrangNeo::So(p) };
        if self.ap_dung == ApDung::Rieng {
            self.trang_ky = TrangKy::TuChon;
            self.trang_tu.insert(file.to_owned(), p);
            return Some(format!("Đặt dấu của file này ở trang {p}"));
        }
        if self.trang_ky == TrangKy::TuChon {
            self.tu_chung = chung;
        } else {
            match chung {
                TrangNeo::Cuoi => self.trang_ky = TrangKy::Cuoi,
                TrangNeo::Dau => self.trang_ky = TrangKy::Dau,
                TrangNeo::So(k) => {
                    self.trang_ky = TrangKy::So;
                    self.so_ky = k;
                }
            }
        }
        Some(format!("Mọi file: đặt dấu ở {}", ten_trang(chung)))
    }

    /// Ghi hộp mới (pt, gốc trên trái) của dấu trên trang cỡ `kich` theo phạm vi áp. Kéo dấu khi đang ở một góc có
    /// sẵn thì chuyển sang Tự do.
    pub(crate) fn dat_hop(&mut self, file: &Path, kich: (f64, f64), hop: (f64, f64, f64, f64)) {
        let neo = neo_tu_hop(kich, hop, None, TrangNeo::Cuoi);
        match self.ap_dung {
            ApDung::Rieng => {
                self.rieng.insert(file.to_owned(), neo);
            }
            ApDung::Chung => {
                self.rieng.clear();
                self.chung = neo;
            }
        }
        self.vi_tri = ViTriDau::TuDo;
    }

    /// Chọn một góc có sẵn: mọi file về góc đó, cách mép [`LE_GOC_MM`], giữ cỡ dấu.
    pub(crate) fn dat_goc(&mut self, goc: Anchor) {
        self.rieng.clear();
        self.chung = DauNeo { goc, le_mm: (LE_GOC_MM, LE_GOC_MM), ..self.chung };
        self.vi_tri = ViTriDau::Goc(goc);
    }
}

struct Keo {
    /// `None` = dời cả dấu; còn lại là tay nắm (dx, dy ∈ {-1, 0, 1}).
    tay: Option<(i8, i8)>,
    hop_dau: (f64, f64, f64, f64),
    tong: Vec2,
}

/// Trạng thái vùng xem trang.
pub(crate) struct ViTri {
    file: Option<PathBuf>,
    nen: Option<NenXem>,
    kich: Vec<(f64, f64)>,
    loi: Option<String>,
    trang: u32,
    lon: HashMap<u32, TextureHandle>,
    lon_da_yeu_cau: HashSet<u32>,
    nho: HashMap<u32, TextureHandle>,
    nho_da_yeu_cau: HashSet<u32>,
    pub(crate) bo: BoDau,
    lich_su: Vec<BoDau>,
    /// Xoay / bỏ trang người dùng đã làm trên từng file (áp vào văn bản lúc ký; file gốc trên đĩa không bị sửa).
    pub(super) sua_trang: HashMap<PathBuf, SuaTrang>,
    /// Cỡ các trang của file gốc đang mở (pt), theo thứ tự gốc.
    kich_goc: Vec<(f64, f64)>,
    /// Trang đang hiện thứ i ứng với (trang gốc, số lần xoay 90°). Ảnh trang được dựng từ file gốc và nhớ theo số
    /// trang gốc, nên xoay một trang chỉ phải dựng lại đúng trang đó, bỏ trang thì không phải dựng lại gì.
    anh_xa: Vec<(u32, u8)>,
    /// Tăng mỗi lần dấu được sửa (một bước hoàn tác mới): màn dựa vào đây để biết người dùng vừa động tới dấu.
    lan_sua: u64,
    /// Dấu của file đang xem đang được chọn.
    pub(crate) chon: bool,
    keo: Option<Keo>,
    /// Đã bấm Thêm: bấm vào trang để đặt dấu.
    pub(crate) dang_dat: bool,
    /// Vùng đang nhận phím tắt.
    pub(crate) focus: VungFocus,
    /// Trang đang xem vừa được chọn có chủ đích (bấm ảnh nhỏ, phím, bấm chữ ký): giữ nguyên cho tới khi người dùng
    /// tự cuộn vùng xem, để ảnh nhỏ và vùng xem luôn chỉ cùng một trang.
    khoa_trang: bool,
    /// Lần vẽ tới cuộn vùng xem cho vùng của chữ ký thứ này nằm giữa.
    cuon_chu_ky: Option<usize>,
    /// Vừa đổi tỉ lệ: lần vẽ tới cuộn cho trang đang xem nằm giữa vùng xem.
    giu_tam: bool,
    /// Trang mà cột ảnh nhỏ đã cuộn tới (đổi trang thì cuộn theo) và số cột của lưới ảnh nhỏ.
    trang_nho_da_cuon: u32,
    cot_nho_so: u32,
    /// Vừa thả ô xem trước dấu ở điểm này (toạ độ màn) kèm số khung hình còn chờ trang nhận.
    tha_tai: Option<(Pos2, u8)>,
    pub(crate) che_do: CheDoXem,
    pub(crate) zoom: f32,
    vua: Option<Vua>,
    /// Cuộn vùng xem tới trang này ở lần vẽ tới.
    cuon_toi: Option<u32>,
    co_xem: Vec2,
}

impl Default for ViTri {
    fn default() -> Self {
        Self {
            file: None,
            nen: None,
            kich: Vec::new(),
            loi: None,
            trang: 1,
            lon: HashMap::new(),
            lon_da_yeu_cau: HashSet::new(),
            nho: HashMap::new(),
            nho_da_yeu_cau: HashSet::new(),
            bo: BoDau::default(),
            lich_su: Vec::new(),
            sua_trang: HashMap::new(),
            kich_goc: Vec::new(),
            anh_xa: Vec::new(),
            lan_sua: 0,
            chon: false,
            keo: None,
            dang_dat: false,
            tha_tai: None,
            focus: VungFocus::Xem,
            khoa_trang: false,
            cuon_chu_ky: None,
            giu_tam: false,
            trang_nho_da_cuon: 0,
            cot_nho_so: 1,
            che_do: CheDoXem::LienTiep,
            zoom: 1.0,
            vua: Some(Vua::Trang),
            cuon_toi: None,
            co_xem: Vec2::ZERO,
        }
    }
}

fn ten_goc(g: Anchor) -> &'static str {
    match g {
        Anchor::Tl => "Trên trái",
        Anchor::Tr => "Trên phải",
        Anchor::Bl => "Dưới trái",
        Anchor::Br => "Dưới phải",
        Anchor::Tc => "Trên giữa",
        Anchor::Bc => "Dưới giữa",
    }
}

fn ten_che_do(c: CheDoXem) -> &'static str {
    match c {
        CheDoXem::TungTrang => "Từng trang",
        CheDoXem::LienTiep => "Liên tiếp",
        CheDoXem::Luoi => "Lưới trang",
    }
}

fn mau_nhom(n: NhomKq) -> Color32 {
    match n {
        NhomKq::HopLe => kieu::XANH_LA,
        NhomKq::KhongHopLe => kieu::DO,
        NhomKq::ChuaXacDinh => kieu::CAM,
        NhomKq::KhongCoChuKy => kieu::CHU_MO,
    }
}

impl ViTri {
    /// Bỏ mọi trạng thái khi đóng / mở thư mục khác.
    pub(super) fn dat_lai(&mut self) {
        *self = Self::default();
    }

    /// Áp mặc định đặt dấu của cấu hình (gọi một lần sau khi mở thư mục).
    pub(super) fn ap_mac_dinh(&mut self, cfg: &CauHinhKySo) {
        self.bo.trang_ky = match cfg.dau_trang {
            crate::chuc_nang::ky_so::core::cau_hinh::TrangMacDinh::TuChon => TrangKy::TuChon,
            crate::chuc_nang::ky_so::core::cau_hinh::TrangMacDinh::Cuoi => TrangKy::Cuoi,
            crate::chuc_nang::ky_so::core::cau_hinh::TrangMacDinh::Dau => TrangKy::Dau,
        };
        self.bo.ap_dung = if cfg.dau_rieng { ApDung::Rieng } else { ApDung::Chung };
        self.bo.chung.co_mm = cfg.dau_co_mm;
        match cfg.dau_goc {
            Some(g) => self.bo.dat_goc(g),
            None => self.bo.vi_tri = ViTriDau::TuDo,
        }
    }

    /// Đặt cỡ khung (mm) cho dấu chung và mọi dấu riêng, giữ góc neo và khoảng cách mép.
    pub(crate) fn dat_co(&mut self, co_mm: (f64, f64)) {
        self.bo.chung.co_mm = co_mm;
        for d in self.bo.rieng.values_mut() {
            d.co_mm = co_mm;
        }
    }

    /// Tới trang `trang` rồi cuộn cho vùng của chữ ký đã có thứ `chi_so` nằm giữa vùng xem.
    pub(crate) fn den_chu_ky(&mut self, trang: Option<u32>, chi_so: usize) {
        if let Some(t) = trang {
            self.den_trang(i64::from(t));
        }
        self.cuon_chu_ky = Some(chi_so);
    }

    /// Ảnh và cỡ (pt) của trang `trang` trong `file`, cho nơi khác của màn (tab Kiểm tra) vẽ trang thu nhỏ: mở file
    /// nếu chưa mở, xin ảnh nét của trang đó; chưa có ảnh nét thì tạm trả ảnh nhỏ. `None` khi file chưa mở xong.
    pub(crate) fn anh_trang_cho(&mut self, ctx: &egui::Context, file: &Path, trang: u32) -> Option<(TextureHandle, (f64, f64))> {
        self.chon_file(ctx, Some(file));
        self.nhan_tin(ctx);
        let kich = *self.kich.get((trang as usize).checked_sub(1)?)?;
        self.can_anh_lon(trang);
        self.can_anh_nho(trang);
        self.anh_cua(trang).map(|t| (t.clone(), kich))
    }

    /// Ghi nhận ô xem trước dấu vừa được thả ở `diem` (toạ độ màn); trang nằm dưới điểm đó sẽ nhận dấu.
    pub(crate) fn tha_dau(&mut self, diem: Option<Pos2>) {
        self.tha_tai = diem.map(|d| (d, 1));
    }

    /// Số điểm màn cho một pt của trang ở mức thu phóng hiện tại.
    pub(crate) fn px_moi_pt(&self) -> f32 {
        TI_LE_GOC * self.zoom
    }

    pub(crate) fn co_dau(&self, file: &Path) -> bool {
        self.bo.co_dau.contains(file)
    }

    /// Dấu neo gửi cho lô, theo từng file đã có dấu.
    pub(super) fn neo_cho(&self, files: &[PathBuf]) -> HashMap<PathBuf, DauNeo> {
        files.iter().filter(|f| self.co_dau(f)).map(|f| (f.clone(), self.bo.neo(f))).collect()
    }

    pub(crate) fn so_trang(&self) -> u32 {
        self.kich.len() as u32
    }

    #[cfg(test)]
    pub(crate) fn trang_dang_xem(&self) -> u32 {
        self.trang
    }

    /// Lưu trạng thái dấu hiện tại làm một bước hoàn tác.
    /// Số lần dấu đã được sửa từ lúc mở nguồn.
    pub(super) fn lan_sua(&self) -> u64 {
        self.lan_sua
    }

    pub(crate) fn ghi_buoc(&mut self) {
        if self.lich_su.last() != Some(&self.bo) {
            self.lan_sua += 1;
            self.lich_su.push(self.bo.clone());
            if self.lich_su.len() > SO_BUOC_TOI_DA {
                self.lich_su.remove(0);
            }
        }
    }

    pub(crate) fn hoan_tac(&mut self) -> bool {
        match self.lich_su.pop() {
            Some(b) => {
                self.bo = b;
                self.chon = false;
                true
            }
            None => false,
        }
    }

    /// Các file sẽ nhận dấu khi bấm Thêm: mọi file đã tick chưa có dấu (Tất cả danh sách file) hoặc file đang xem.
    fn dich_them(&self, vao: &DauVao) -> Vec<PathBuf> {
        match self.bo.ap_dung {
            ApDung::Chung => vao.ds.iter().filter(|m| m.chon && !m.f.khong_doc_duoc && !self.co_dau(&m.f.duong_dan)).map(|m| m.f.duong_dan.clone()).collect(),
            ApDung::Rieng => vao.file().filter(|m| !self.co_dau(&m.f.duong_dan)).map(|m| m.f.duong_dan.clone()).into_iter().collect(),
        }
    }

    /// Thêm dấu vào các file đích; trả lời báo.
    pub(crate) fn them(&mut self, vao: &DauVao) -> String {
        let dich = self.dich_them(vao);
        if dich.is_empty() {
            return if self.bo.ap_dung == ApDung::Chung { "Mọi file đã tick đều đã có dấu".into() } else { "File này đã có dấu (mỗi file một dấu)".into() };
        }
        self.ghi_buoc();
        let n = dich.len();
        self.bo.co_dau.extend(dich);
        self.chon = true;
        format!("Đã thêm dấu vào {n} file — kéo để chỉnh")
    }

    /// Số file đang có dấu tạm (khung dấu đã đặt, chưa ký).
    pub(super) fn so_file_co_dau(&self) -> usize {
        self.bo.co_dau.len()
    }

    /// Xoá dấu của mọi file.
    pub(crate) fn reset(&mut self) -> String {
        let n = self.bo.co_dau.len();
        if n == 0 {
            return "Chưa có dấu nào để xoá".into();
        }
        self.ghi_buoc();
        self.bo.co_dau.clear();
        self.bo.rieng.clear();
        self.bo.trang_tu.clear();
        self.chon = false;
        format!("Đã xoá dấu của {n} file · Ctrl+Z để hoàn tác")
    }

    fn xoa_dau(&mut self, file: &Path) {
        self.ghi_buoc();
        self.bo.co_dau.remove(file);
        self.chon = false;
    }

    /// Trang (từ 1) đặt dấu của file đang xem.
    fn trang_ky_dang_xem(&self) -> u32 {
        self.file.as_deref().map_or(1, |f| self.bo.trang_neo(f).trong(self.so_trang()))
    }

    /// Quên file đang mở: lần vẽ tới mở lại từ đĩa (file vừa được ký ghi đè, hoặc danh sách vừa nạp lại).
    pub(super) fn quen_file(&mut self) {
        self.file = None;
        self.nen = None;
    }

    fn chon_file(&mut self, ctx: &egui::Context, file: Option<&Path>) {
        if self.file.as_deref() == file {
            return;
        }
        self.file = file.map(Path::to_owned);
        self.nen = file.map(|f| NenXem::mo(f.to_owned(), ctx.clone()));
        self.kich.clear();
        self.kich_goc.clear();
        self.anh_xa.clear();
        self.loi = None;
        self.trang = 0;
        self.lon.clear();
        self.lon_da_yeu_cau.clear();
        self.nho.clear();
        self.nho_da_yeu_cau.clear();
        self.chon = false;
        self.keo = None;
    }

    fn nhan_tin(&mut self, ctx: &egui::Context) {
        let Some(nen) = &self.nen else { return };
        let tin: Vec<Tin> = std::iter::from_fn(|| nen.nhan.try_recv().ok()).collect();
        for t in tin {
            match t {
                Tin::Mo(Ok(k)) => {
                    self.kich_goc = k;
                    self.dung_anh_xa();
                }
                Tin::Mo(Err(e)) => self.loi = Some(e),
                // Ảnh về theo hướng của file gốc: xoay theo số lần người dùng đã xoay trang đó rồi mới giữ
                Tin::Trang { so, anh } => {
                    self.lon.insert(so, ctx.load_texture(format!("ks_trang_{so}"), xoay_anh(anh, self.xoay_cua(so)), TextureOptions::LINEAR));
                }
                Tin::Nho { so, anh } => {
                    self.nho.insert(so, ctx.load_texture(format!("ks_nho_{so}"), xoay_anh(anh, self.xoay_cua(so)), TextureOptions::LINEAR));
                }
                Tin::Bo { so } => {
                    self.lon_da_yeu_cau.remove(&so);
                }
                Tin::Loi { so, loi } if so == self.goc(self.trang) => self.loi = Some(loi),
                Tin::Loi { .. } => {}
            }
        }
        // Mới biết số trang: mở ở trang 1 (màn nhảy tới chữ ký mới nhất nếu file đã có chữ ký)
        if self.trang == 0 && !self.kich.is_empty() {
            self.trang = 1;
            self.cuon_toi = Some(1);
        }
    }

    /// Trang gốc ứng với trang đang hiện thứ `trang` (từ 1).
    fn goc(&self, trang: u32) -> u32 {
        (trang as usize).checked_sub(1).and_then(|i| self.anh_xa.get(i)).map_or(trang, |a| a.0)
    }

    /// Số lần người dùng đã xoay 90° trang gốc `goc`.
    fn xoay_cua(&self, goc: u32) -> u8 {
        self.anh_xa.iter().find(|a| a.0 == goc).map_or(0, |a| a.1)
    }

    /// Ảnh nét (chưa có thì ảnh nhỏ) của trang đang hiện thứ `trang`.
    fn anh_cua(&self, trang: u32) -> Option<&TextureHandle> {
        let so = self.goc(trang);
        self.lon.get(&so).or(self.nho.get(&so))
    }

    /// Số trang của file gốc đang mở (0 khi chưa mở xong).
    pub(super) fn so_trang_goc(&self) -> u32 {
        self.kich_goc.len() as u32
    }

    /// Dựng lại danh sách trang đang hiện và cỡ của chúng theo việc xoay / bỏ trang của file đang mở.
    fn dung_anh_xa(&mut self) {
        let sua = self.file.as_ref().and_then(|f| self.sua_trang.get(f));
        self.anh_xa = (1..=self.kich_goc.len() as u32).filter(|t| sua.is_none_or(|s| !s.xoa.contains(t))).map(|t| (t, sua.and_then(|s| s.xoay.get(&t)).copied().unwrap_or(0) % 4)).collect();
        self.kich = self.anh_xa.iter().map(|&(t, x)| { let k = self.kich_goc[t as usize - 1]; if x % 2 == 1 { (k.1, k.0) } else { k } }).collect();
        if !self.kich.is_empty() {
            self.trang = self.trang.clamp(1, self.kich.len() as u32);
        }
    }

    /// Ghi nhận việc xoay / bỏ trang `sua` cho `file` (rỗng thì bỏ ghi nhận). `xoay_lai` = trang gốc vừa đổi hướng:
    /// chỉ ảnh của trang đó bị bỏ để dựng lại; các trang khác giữ nguyên ảnh đang có.
    pub(super) fn dat_sua_trang(&mut self, file: &Path, sua: SuaTrang, xoay_lai: Option<u32>) {
        if sua.rong() {
            self.sua_trang.remove(file);
        } else {
            self.sua_trang.insert(file.to_owned(), sua);
        }
        if self.file.as_deref() == Some(file) {
            if let Some(so) = xoay_lai {
                self.lon.remove(&so);
                self.nho.remove(&so);
                self.lon_da_yeu_cau.remove(&so);
                self.nho_da_yeu_cau.remove(&so);
            }
            self.dung_anh_xa();
        }
    }

    /// Xin ảnh nhỏ của trang `so` nếu chưa có (chỉ gọi cho trang đang hiện, nên file nghìn trang cũng không dựng
    /// thừa); giữ quá nhiều thì bỏ ảnh của trang ở xa nhất.
    fn can_anh_nho(&mut self, trang: u32) {
        let so = self.goc(trang);
        if self.nho.contains_key(&so) || !self.nho_da_yeu_cau.insert(so) {
            return;
        }
        if let Some(nen) = &self.nen {
            let _ = nen.gui.send(Yeu::Nho { so });
        }
        if self.nho.len() > NHO_TOI_DA {
            if let Some(&xa) = self.nho.keys().max_by_key(|k| k.abs_diff(so)) {
                self.nho.remove(&xa);
                self.nho_da_yeu_cau.remove(&xa);
            }
        }
    }

    /// Xin ảnh lớn của trang `so` nếu chưa có; bỏ bớt ảnh của trang ở xa khi giữ quá nhiều.
    fn can_anh_lon(&mut self, trang: u32) {
        let so = self.goc(trang);
        if self.lon.contains_key(&so) || self.lon_da_yeu_cau.contains(&so) {
            return;
        }
        if let Some(nen) = &self.nen {
            let _ = nen.gui.send(Yeu::Trang { so, canh_dai: CANH_TRANG });
            self.lon_da_yeu_cau.insert(so);
        }
        if self.lon.len() > LON_TOI_DA {
            if let Some(&xa) = self.lon.keys().max_by_key(|k| k.abs_diff(so)) {
                self.lon.remove(&xa);
                self.lon_da_yeu_cau.remove(&xa);
            }
        }
    }

    /// Việc chung mỗi khung hình: mở file đang chọn ở danh sách, nhận ảnh trang, phím tắt.
    pub(super) fn chuan_bi(&mut self, ctx: &egui::Context, vao: &DauVao, kq: &mut KetQua) {
        let file = vao.file().map(|m| m.f.duong_dan.clone());
        self.chon_file(ctx, file.as_deref());
        // Điểm thả dấu sống đúng một lần vẽ vùng xem; thả ngoài trang thì bỏ
        self.tha_tai = self.tha_tai.and_then(|(d, con)| con.checked_sub(1).map(|c| (d, c)));
        self.nhan_tin(ctx);
        self.phim_tat(ctx, vao, kq);
    }

    fn doi_file(&self, vao: &DauVao, buoc: isize) -> Option<usize> {
        let k = vao.thu_tu.iter().position(|&i| Some(i) == vao.xem)?;
        let moi = k.checked_add_signed(buoc).filter(|&d| d < vao.thu_tu.len())?;
        Some(vao.thu_tu[moi])
    }

    #[cfg(test)]
    pub(crate) fn den_trang_thu(&mut self, so: u32) {
        self.den_trang(i64::from(so));
    }

    pub(crate) fn den_trang(&mut self, so: i64) {
        let n = i64::from(self.so_trang().max(1));
        self.trang = so.clamp(1, n) as u32;
        self.cuon_toi = Some(self.trang);
        self.khoa_trang = true;
    }

    fn dat_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(0.3, 4.0);
        self.vua = None;
        self.giu_tam = true;
    }

    fn phim_tat(&mut self, ctx: &egui::Context, vao: &DauVao, kq: &mut KetQua) {
        if vao.khoa || ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let (lenh, alt, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.alt, i.modifiers.shift));
        let nhan = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
        if lenh {
            if nhan(egui::Key::Z) && self.hoan_tac() {
                kq.toast = Some("Đã hoàn tác".into());
            }
            if nhan(egui::Key::Plus) || nhan(egui::Key::Equals) {
                self.dat_zoom(self.zoom * 1.15);
            }
            if nhan(egui::Key::Minus) {
                self.dat_zoom(self.zoom / 1.15);
            }
            if nhan(egui::Key::Num0) {
                self.dat_zoom(1.0);
            }
            // Ctrl + phím di chuyển: đổi file (như hai nút ◀ ▶ ở thanh trên)
            self.phim_doi_file(vao, kq, &nhan);
            return;
        }
        if alt {
            if nhan(egui::Key::ArrowLeft) {
                kq.den_file = self.doi_file(vao, -1);
            }
            if nhan(egui::Key::ArrowRight) {
                kq.den_file = self.doi_file(vao, 1);
            }
            return;
        }
        if nhan(egui::Key::Escape) {
            self.chon = false;
            self.dang_dat = false;
        }
        if self.focus == VungFocus::DanhSach {
            self.phim_doi_file(vao, kq, &nhan);
            return;
        }
        let Some(file) = self.file.clone() else { return };
        let buoc_mm = if shift { 5.0 } else { 1.0 };
        let mui_ten = [(egui::Key::ArrowLeft, (-1.0, 0.0)), (egui::Key::ArrowRight, (1.0, 0.0)), (egui::Key::ArrowUp, (0.0, -1.0)), (egui::Key::ArrowDown, (0.0, 1.0))];
        if self.chon && self.co_dau(&file) {
            let t = self.trang_ky_dang_xem();
            if let Some(&kich) = self.kich.get(t as usize - 1) {
                for (k, (dx, dy)) in mui_ten {
                    if nhan(k) {
                        let (x, y, w, h) = hop_neo(kich, &self.bo.neo(&file));
                        self.ghi_buoc();
                        self.bo.dat_hop(&file, kich, ep_hop(kich, (x + dx * buoc_mm * PT_PER_MM, y + dy * buoc_mm * PT_PER_MM, w, h)));
                    }
                }
            }
            // Đang thao tác ở cột trang thu nhỏ thì Delete là bỏ trang (xử lý bên dưới), không phải xoá dấu
            if self.focus != VungFocus::Nho && (nhan(egui::Key::Delete) || nhan(egui::Key::Backspace)) {
                self.xoa_dau(&file);
            }
        }
        // Ở cột trang thu nhỏ: R xoay trang đang chọn, Delete bỏ trang đang chọn (trang kế tiếp thế chỗ nên nhấn tiếp
        // là làm tiếp với trang sau)
        if self.focus == VungFocus::Nho && self.trang >= 1 {
            if nhan(egui::Key::Delete) || nhan(egui::Key::Backspace) {
                kq.xoa_trang = Some(self.trang);
            } else if nhan(egui::Key::R) {
                kq.xoay_trang = Some(self.trang);
            }
        }
        // Đổi trang: mũi tên (khi không có dấu đang chọn), PgUp / PgDn, Home / End. Ở lưới ảnh nhỏ, ↑ ↓ đi theo hàng.
        let hang = if self.focus == VungFocus::Nho { i64::from(self.cot_nho_so.max(1)) } else { 1 };
        let dau_dang_chon = self.chon && self.co_dau(&file);
        let mut buoc = 0_i64;
        if !dau_dang_chon {
            buoc += i64::from(nhan(egui::Key::ArrowRight)) - i64::from(nhan(egui::Key::ArrowLeft));
            buoc += (i64::from(nhan(egui::Key::ArrowDown)) - i64::from(nhan(egui::Key::ArrowUp))) * hang;
        }
        buoc += i64::from(nhan(egui::Key::PageDown)) - i64::from(nhan(egui::Key::PageUp));
        if buoc != 0 {
            self.den_trang(i64::from(self.trang) + buoc);
        }
        if nhan(egui::Key::Home) {
            self.den_trang(1);
        }
        if nhan(egui::Key::End) {
            self.den_trang(i64::from(self.so_trang()));
        }
    }

    /// Phím di chuyển đổi file theo thứ tự đang hiện ở danh sách: ← ↑ PgUp lùi, → ↓ PgDn tới, Home / End về đầu / cuối.
    fn phim_doi_file(&self, vao: &DauVao, kq: &mut KetQua, nhan: &dyn Fn(egui::Key) -> bool) {
        let lui = nhan(egui::Key::ArrowLeft) || nhan(egui::Key::ArrowUp) || nhan(egui::Key::PageUp);
        let toi = nhan(egui::Key::ArrowRight) || nhan(egui::Key::ArrowDown) || nhan(egui::Key::PageDown);
        let moi = if nhan(egui::Key::Home) {
            vao.thu_tu.first().copied()
        } else if nhan(egui::Key::End) {
            vao.thu_tu.last().copied()
        } else if lui != toi {
            self.doi_file(vao, if toi { 1 } else { -1 }).or_else(|| if vao.xem.is_none() { vao.thu_tu.first().copied() } else { None })
        } else {
            None
        };
        if moi.is_some() && moi != vao.xem {
            kq.den_file = moi;
        }
    }

    // ---- thanh công cụ ----

    /// Bề rộng từng nhóm của thanh công cụ: đổi file, Trang ký, Vị trí dấu, Áp dụng, Thêm + Reset.
    fn nhom_cong_cu(&self, ui: &egui::Ui) -> [f32; 5] {
        let nhan = |chu: &str| ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), kieu::CHU).size().x + 8.0;
        [
            36.0 + 6.0 + 36.0,
            nhan("Trang ký") + chu_de::khung(124.0) + if self.bo.trang_ky == TrangKy::So { chu_de::khung(62.0) } else { 0.0 },
            nhan("Vị trí dấu") + chu_de::khung(126.0),
            nhan("Áp dụng") + chu_de::khung(168.0),
            kieu::rong_nut(ui, true, "Thêm") + 8.0 + kieu::rong_nut(ui, true, "Reset"),
        ]
    }

    /// Vị trí (hàng, x) của từng nhóm khi thanh rộng `rong`: nhóm không vừa hàng thì xuống hàng.
    fn xep_cong_cu(&self, ui: &egui::Ui, rong: f32) -> ([(usize, f32, f32); 5], usize) {
        let ho = 18.0;
        let (mut x, mut hang) = (0.0_f32, 0_usize);
        let mut out = [(0, 0.0, 0.0); 5];
        for (k, w) in self.nhom_cong_cu(ui).into_iter().enumerate() {
            if x > 0.0 && x + w > rong - 32.0 {
                x = 0.0;
                hang += 1;
            }
            out[k] = (hang, x, w);
            x += w + ho;
        }
        (out, hang + 1)
    }

    /// Chiều cao thanh công cụ ở bề rộng `rong`.
    pub(super) fn cao_cong_cu(&self, ui: &egui::Ui, rong: f32) -> f32 {
        let (_, so_hang) = self.xep_cong_cu(ui, rong);
        kieu::cao_cong_cu() + (so_hang as f32 - 1.0) * cao_hang()
    }

    /// Thanh công cụ trong khung `r`.
    pub(super) fn thanh_cong_cu(&mut self, ui: &mut egui::Ui, r: Rect, vao: &mut DauVao, kq: &mut KetQua) {
        // Cổ điển: nền trắng, kẻ dưới
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, kieu::vien_khung()));
        let (xep, _) = self.xep_cong_cu(ui, r.width());
        let bat = !vao.khoa && !vao.an() && vao.file().is_some();
        let goc = egui::pos2(r.left() + if kieu::co_dien() { 10.0 } else { 16.0 }, r.top() + (kieu::cao_cong_cu() - cao_hang()) / 2.0);
        let truoc = self.bo.clone();
        for (k, (hang, x, w)) in xep.into_iter().enumerate() {
            let o = Rect::from_min_size(goc + egui::vec2(x, hang as f32 * cao_hang()), egui::vec2(w, cao_hang()));
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let ui = &mut con;
            ui.spacing_mut().item_spacing.x = 8.0;
            let nhan = |ui: &mut egui::Ui, chu: &str| ui.label(RichText::new(chu).font(font(13.5, false)).color(kieu::CHU));
            match k {
                0 => {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (buoc, ten) in [(-1_isize, "File trước"), (1, "File sau")] {
                        let den = self.doi_file(vao, buoc).filter(|_| !vao.khoa);
                        if nut_tron(ui, ten, den.is_some(), buoc < 0) {
                            kq.den_file = den;
                        }
                    }
                }
                1 => {
                    nhan(ui, "Trang ký");
                    ui.add_enabled_ui(bat, |ui| {
                        let ten = |t: TrangKy| match t {
                            TrangKy::Cuoi => "Trang cuối",
                            TrangKy::Dau => "Trang đầu",
                            TrangKy::So => "Trang số…",
                            TrangKy::TuChon => "Tự chọn",
                        };
                        egui::ComboBox::from_id_salt("ks_trang_ky").width(chu_de::khung(120.0)).selected_text(ten(self.bo.trang_ky)).truncate().show_ui(ui, |ui| {
                            for t in [TrangKy::Cuoi, TrangKy::Dau, TrangKy::So, TrangKy::TuChon] {
                                ui.selectable_value(&mut self.bo.trang_ky, t, ten(t));
                            }
                        });
                        if self.bo.trang_ky == TrangKy::So {
                            ui.add_sized([chu_de::khung(54.0), kieu::cao_nut()], egui::DragValue::new(&mut self.bo.so_ky).range(1..=9999).speed(0.1));
                        }
                    });
                }
                2 => {
                    nhan(ui, "Vị trí dấu");
                    ui.add_enabled_ui(bat, |ui| {
                        let hien = match self.bo.vi_tri {
                            ViTriDau::TuDo => "Tự do",
                            ViTriDau::Goc(g) => ten_goc(g),
                        };
                        let mut chon = None;
                        egui::ComboBox::from_id_salt("ks_vi_tri_dau").width(chu_de::khung(122.0)).selected_text(hien).truncate().show_ui(ui, |ui| {
                            if ui.selectable_label(self.bo.vi_tri == ViTriDau::TuDo, "Tự do").clicked() {
                                chon = Some(ViTriDau::TuDo);
                            }
                            for g in [Anchor::Tl, Anchor::Tr, Anchor::Bl, Anchor::Br] {
                                if ui.selectable_label(self.bo.vi_tri == ViTriDau::Goc(g), ten_goc(g)).clicked() {
                                    chon = Some(ViTriDau::Goc(g));
                                }
                            }
                        })
                        .response
                        .on_hover_text("Tự do: kéo dấu tới đâu giữ đó · 4 góc: sát hai mép của góc trang");
                        match chon {
                            Some(ViTriDau::Goc(g)) => self.bo.dat_goc(g),
                            Some(v) => self.bo.vi_tri = v,
                            None => {}
                        }
                    });
                }
                3 => {
                    nhan(ui, "Áp dụng");
                    ui.add_enabled_ui(bat, |ui| {
                        let ten = |a: ApDung| if a == ApDung::Chung { "Tất cả danh sách file" } else { "Riêng từng file" };
                        egui::ComboBox::from_id_salt("ks_ap_dung").width(chu_de::khung(164.0)).selected_text(ten(self.bo.ap_dung)).truncate().show_ui(ui, |ui| {
                            for a in [ApDung::Chung, ApDung::Rieng] {
                                ui.selectable_value(&mut self.bo.ap_dung, a, ten(a));
                            }
                        });
                    });
                }
                _ => {
                    let them = kieu::nut(ui, Some("cong"), "Thêm", if kieu::co_dien() { KieuNut::Thuong } else { KieuNut::Chinh }, bat).on_hover_text("Thêm dấu: bấm rồi bấm vào trang để đặt đúng chỗ");
                    if self.dang_dat {
                        ui.painter().rect_stroke(them.rect.expand(2.0), kieu::bo_nut(kieu::cao_nut()) + 2.0, Stroke::new(2.0, Color32::from_rgb(0xBE, 0xE1, 0xF4)), StrokeKind::Outside);
                    }
                    if them.clicked() {
                        if self.bo.vi_tri == ViTriDau::TuDo && !self.dich_them(vao).is_empty() {
                            self.dang_dat = !self.dang_dat;
                        } else {
                            kq.toast = Some(self.them(vao));
                        }
                    }
                    if kieu::nut(ui, Some("hoan_tac"), "Reset", KieuNut::Toi, !vao.khoa).on_hover_text("Xoá mọi dấu đã thêm ở mọi file").clicked() {
                        kq.toast = Some(self.reset());
                        self.dang_dat = false;
                    }
                }
            }
        }
        if self.bo != truoc {
            // Đổi ở ô chọn: giữ trạng thái trước đó làm bước hoàn tác
            if self.lich_su.last() != Some(&truoc) && self.bo.co_dau == truoc.co_dau {
                self.lich_su.push(truoc.clone());
            }
            if self.bo.ap_dung != truoc.ap_dung {
                kq.toast = Some(if self.bo.ap_dung == ApDung::Chung { "Tất cả danh sách file: mọi dấu theo cùng vị trí".into() } else { "Riêng từng file: kéo từng dấu để chỉnh riêng".into() });
            }
            if self.bo.trang_ky != truoc.trang_ky || self.bo.so_ky != truoc.so_ky {
                self.den_trang(i64::from(self.trang_ky_dang_xem()));
            }
        }
    }

    // ---- cột trang thu nhỏ ----

    /// Cột "Trang thu nhỏ": viền xanh = trang có dấu; bấm để tới trang, bấm đúp để đặt dấu ở trang đó.
    pub(super) fn cot_nho(&mut self, ui: &mut egui::Ui, r: Rect, vao: &DauVao, kq: &mut KetQua) {
        ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, kieu::vien_khung()));
        // Cổ điển: đầu cột thấp 24, nền #fafbfc, kẻ mảnh dưới
        let cd = kieu::co_dien();
        let cao_dau = chu_de::khung(if cd { 24.0 } else { 36.0 });
        if cd {
            let dau = Rect::from_min_size(r.min, egui::vec2(r.width() - 1.0, cao_dau));
            ui.painter().rect_filled(dau, 0.0, kieu::CD_NEN_CAO);
            ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, kieu::CD_VIEN_NHAT));
        }
        ui.painter().text(egui::pos2(r.center().x, r.top() + cao_dau / 2.0), egui::Align2::CENTER_CENTER, "Trang thu nhỏ", font(12.5, false), kieu::CHU_PHU);
        let n = self.so_trang();
        let Some(file) = self.file.clone().filter(|_| n > 0) else { return };
        let trang_dau = (self.co_dau(&file) && !vao.an()).then(|| self.trang_ky_dang_xem());
        let than = Rect::from_min_max(egui::pos2(r.left(), r.top() + cao_dau), r.max);
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than).layout(egui::Layout::top_down(egui::Align::Center)));
        con.set_clip_rect(than.intersect(ui.clip_rect()));
        let ui = &mut con;
        // Mỗi ô rộng 68 + khe 12; cột đủ rộng thì xếp lưới trái sang phải, trên xuống dưới
        let rong_o = (r.width() - 56.0).clamp(40.0, 68.0);
        let cot = (((r.width() - 20.0) / (rong_o + 12.0)).floor() as u32).max(1);
        // Đổi trang hoặc đổi số cột của lưới: cuộn cho trang đang xem hiện ra
        let cuon_theo = self.trang != self.trang_nho_da_cuon || cot != self.cot_nho_so;
        self.cot_nho_so = cot;
        self.trang_nho_da_cuon = self.trang;
        egui::ScrollArea::vertical().id_salt("ks_vt_nho").auto_shrink([false, false]).show(ui, |ui| {
            let le = ((ui.available_width() - cot as f32 * (rong_o + 12.0) + 12.0) / 2.0).max(0.0);
            // Như cột trang thu nhỏ của Xóa ghim: đệm trên 12, các hàng cách 14; ô = ảnh + 5 + số trang 14
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 14.0);
            ui.add_space(12.0);
            for hang in 0..n.div_ceil(cot) {
                ui.horizontal_top(|ui| {
                    ui.add_space(le);
                    for t in (hang * cot + 1)..=((hang + 1) * cot).min(n) {
                        let k = self.kich[t as usize - 1];
                        let cao = (rong_o * (k.1 / k.0) as f32).clamp(40.0, 130.0);
                        let rong = (cao * (k.0 / k.1) as f32).min(rong_o);
                        let (o, ph) = ui.allocate_exact_size(egui::vec2(rong_o, cao + 5.0 + chu_de::khung(14.0)), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Trang {t}")));
                        let anh = Rect::from_min_size(egui::pos2(o.center().x - rong / 2.0, o.top()), egui::vec2(rong, cao));
                        let (dang, co) = (t == self.trang, trang_dau == Some(t));
                        ui.painter().rect_filled(anh, 0.0, Color32::WHITE);
                        if ui.is_rect_visible(anh) {
                            self.can_anh_nho(t);
                        }
                        if let Some(tex) = self.nho.get(&self.goc(t)) {
                            ui.painter().image(tex.id(), anh, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        // Viền 1 px #CFD3D8; trang đang xem viền vuông 2 px #2563EB
                        let vien = if dang { Stroke::new(2.0, XANH_ANH_NHO) } else { Stroke::new(1.0, Color32::from_rgb(0xCF, 0xD3, 0xD8)) };
                        ui.painter().rect_stroke(anh, 0.0, vien, StrokeKind::Outside);
                        if co {
                            // Trang đặt dấu: chấm xanh ở góc trên phải ảnh
                            ui.painter().circle(anh.right_top() + egui::vec2(-1.0, 1.0), 5.0, kieu::XANH, Stroke::new(1.5, Color32::WHITE));
                        }
                        // Số trang 11 px #666 cách ảnh 5; đang xem: nền #2563EB chữ trắng, đệm ngang 6, bo 2
                        let g = ui.painter().layout_no_wrap(t.to_string(), font(11.0, false), if dang { Color32::WHITE } else { Color32::from_rgb(0x66, 0x66, 0x66) });
                        let o_so = Rect::from_center_size(egui::pos2(o.center().x, anh.bottom() + 5.0 + chu_de::khung(14.0) / 2.0), egui::vec2(g.size().x + 12.0, chu_de::khung(14.0)));
                        if dang {
                            ui.painter().rect_filled(o_so, 2.0, XANH_ANH_NHO);
                        }
                        ui.painter().galley(o_so.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
                        let ph = if co { ph.on_hover_text("Trang đặt dấu") } else { ph };
                        // Rê chuột vào trang thu nhỏ: nút xoay 90° ở góc trên trái ảnh (góc phải dành cho chấm "trang đặt dấu")
                        if !vao.khoa && ui.rect_contains_pointer(o) {
                            let nut = Rect::from_min_size(anh.left_top() + egui::vec2(3.0, 3.0), egui::vec2(22.0, 22.0));
                            let ph_xoay = ui.interact(nut, ui.scope_id().with(("ks_vt_xoay_trang", t)), Sense::click());
                            ph_xoay.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Xoay trang {t}")));
                            ui.painter().rect(nut, 5.0, if ph_xoay.hovered() { kieu::XANH } else { Color32::from_black_alpha(150) }, Stroke::NONE, StrokeKind::Inside);
                            crate::giao_dien::icon_svg::ve_net(ui, Rect::from_center_size(nut.center(), egui::vec2(14.0, 14.0)), "xoay_phai", Some(Color32::WHITE), 1.6);
                            if ph_xoay.on_hover_text("Xoay trang 90° theo chiều kim đồng hồ (phím R) · Delete: bỏ trang đang chọn").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                kq.xoay_trang = Some(t);
                            }
                        }
                        if ph.double_clicked() && !vao.khoa && !vao.an() {
                            self.ghi_buoc();
                            kq.toast = self.bo.dat_trang(&file, t, n).or(kq.toast.take());
                            self.chon = true;
                        } else if ph.clicked() {
                            self.den_trang(i64::from(t));
                        }
                        if dang && cuon_theo {
                            ui.scroll_to_rect(o.expand2(egui::vec2(0.0, 12.0)), None);
                        }
                    }
                });
            }
            ui.add_space(12.0);
        });
    }

    // ---- vùng xem ----

    /// Cỡ trang (điểm màn) của trang `t` ở mức thu phóng hiện tại.
    fn co_trang(&self, t: u32) -> Vec2 {
        let k = self.kich[t as usize - 1];
        egui::vec2(k.0 as f32, k.1 as f32) * TI_LE_GOC * self.zoom
    }

    /// Vị trí các trang (toạ độ nội dung, gốc 0) theo chế độ xem, và cỡ cả nội dung.
    fn xep_trang(&self, rong_xem: f32) -> (Vec<(u32, Rect)>, Vec2) {
        let n = self.so_trang();
        let cac: Vec<u32> = if self.che_do == CheDoXem::TungTrang { vec![self.trang.clamp(1, n.max(1))] } else { (1..=n).collect() };
        let mut out = Vec::with_capacity(cac.len());
        if self.che_do == CheDoXem::Luoi {
            let rong = (rong_xem - 2.0 * LE_XEM).max(80.0);
            let (mut x, mut y, mut cao_hang, mut rong_max) = (0.0_f32, LE_XEM, 0.0_f32, 0.0_f32);
            for t in cac {
                let c = self.co_trang(t);
                if x > 0.0 && x + c.x > rong {
                    x = 0.0;
                    y += cao_hang + cao_nhan_trang() + HO_TRANG;
                    cao_hang = 0.0;
                }
                out.push((t, Rect::from_min_size(egui::pos2(LE_XEM + x, y), c)));
                x += c.x + HO_TRANG;
                rong_max = rong_max.max(x - HO_TRANG);
                cao_hang = cao_hang.max(c.y);
            }
            // Căn giữa cả lưới
            let lech = ((rong - rong_max) / 2.0).max(0.0);
            for (_, o) in &mut out {
                *o = o.translate(egui::vec2(lech, 0.0));
            }
            return (out, egui::vec2((rong_max + 2.0 * LE_XEM).max(rong_xem), y + cao_hang + cao_nhan_trang() + LE_XEM));
        }
        let rong_max = cac.iter().map(|&t| self.co_trang(t).x).fold(0.0_f32, f32::max);
        let rong = (rong_max + 2.0 * LE_XEM).max(rong_xem);
        let mut y = 10.0;
        for t in cac {
            let c = self.co_trang(t);
            out.push((t, Rect::from_min_size(egui::pos2((rong - c.x) / 2.0, y), c)));
            y += cao_nhan_trang() + c.y + HO_TRANG;
        }
        (out, egui::vec2(rong, y + 6.0))
    }

    /// Vùng xem trong khung `r`: các trang, chữ ký đã có, dấu của file, gợi ý.
    pub(super) fn vung_xem(&mut self, ui: &mut egui::Ui, r: Rect, vao: &mut DauVao, kq: &mut KetQua) {
        ui.painter().rect_filled(r, 0.0, kieu::nen_xem());
        self.co_xem = r.size();
        let giua = |ui: &egui::Ui, chu: &str, mau: Color32| {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(13.5, false), mau);
        };
        let Some(m) = vao.file() else {
            giua(ui, "Chọn một file ở danh sách để xem trang và đặt dấu.", kieu::CHU_PHU);
            return;
        };
        let (file, ten) = (m.f.duong_dan.clone(), m.ten_cuoi().to_owned());
        if self.kich.is_empty() {
            match &self.loi {
                Some(l) => {
                    ui.painter().text(r.center() - egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, "Không xem được file này", font(14.0, false), kieu::DO);
                    ui.painter().text(r.center() + egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, l, font(12.5, false), kieu::CHU_PHU);
                }
                None => giua(ui, "Đang mở file…", kieu::CHU_PHU),
            }
            return;
        }
        let n = self.so_trang();
        if let Some(v) = self.vua.take() {
            let k = self.kich[self.trang.clamp(1, n) as usize - 1];
            let (w, h) = (k.0 as f32 * TI_LE_GOC, k.1 as f32 * TI_LE_GOC);
            let theo_ngang = (r.width() - 2.0 * LE_XEM) / w;
            let theo_cao = (r.height() - cao_nhan_trang() - 28.0) / h;
            self.zoom = match v {
                Vua::Ngang if self.che_do == CheDoXem::Luoi => ((r.width() - 2.0 * LE_XEM - 3.0 * HO_TRANG) / 4.0) / w,
                Vua::Ngang => theo_ngang,
                Vua::Trang => theo_cao.min(theo_ngang),
            }
            .clamp(0.3, 4.0);
            self.giu_tam = true;
        }
        if ui.rect_contains_pointer(r) {
            // Ctrl + cuộn chuột (egui đổi thành hệ số thu phóng)
            let he_so = ui.input(|i| i.zoom_delta());
            if (he_so - 1.0).abs() > 1e-3 {
                self.dat_zoom(self.zoom * he_so);
            }
        }
        let (xep, co) = self.xep_trang(r.width());
        let trang_dau = (self.co_dau(&file) && !vao.an()).then(|| self.trang_ky_dang_xem());
        // Gợi ý ở đầu vùng xem: Red Hat là một dải riêng phía trên (ảnh trang lùi xuống dưới, không nhảy khi cuộn); Cổ điển là viên nổi
        let goi_y = if vao.an() {
            Some("Kiểu hiển thị đang là Ẩn: vẫn ký số, không in gì lên trang")
        } else if self.dang_dat {
            Some("Bấm vào trang để đặt dấu · Esc để thôi")
        } else if trang_dau.is_none() {
            Some("File chưa có dấu · bấm + Thêm trên thanh đầu, hoặc bấm đúp vào trang để đặt dấu")
        } else {
            None
        };
        let r_goc = r;
        let r = match goi_y {
            Some(chu) if !kieu::co_dien() => {
                // Viên bo tròn vàng nhạt, viền cam nhạt, có bóng mờ, nằm giữa phía trên vùng xem; trang bắt đầu dưới viên
                let cao = chu_de::khung(40.0);
                let p = ui.painter().with_clip_rect(r);
                let g = p.layout_no_wrap(chu.to_owned(), font(13.0, false), Color32::from_rgb(0x96, 0x64, 0x0F));
                let rong = (g.size().x + 36.0).min(r.width() - 16.0);
                let cao_vien = chu_de::khung(28.0);
                let vien = Rect::from_center_size(egui::pos2(r.center().x, r.top() + cao / 2.0 + 2.0), egui::vec2(rong, cao_vien));
                let bo = cao_vien / 2.0;
                p.add(egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(28) }.as_shape(vien, bo));
                p.rect(vien, bo, kieu::VANG_NEN, Stroke::new(1.0, Color32::from_rgb(0xF0, 0xC8, 0x70)), egui::StrokeKind::Inside);
                p.galley(egui::pos2(vien.center().x - g.size().x / 2.0, vien.center().y - g.size().y / 2.0), g, Color32::from_rgb(0x96, 0x64, 0x0F));
                Rect::from_min_max(egui::pos2(r.left(), r.top() + cao), r.max)
            }
            _ => r,
        };
        self.co_xem = r.size();
        let chu_ky_cu = m.chu_ky.clone();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r));
        con.set_clip_rect(r.intersect(ui.clip_rect()));
        let cuon_toi = self.cuon_toi.take();
        // Đổi tỉ lệ / vừa khung: trang đang xem ở lại giữa vùng xem (file nhiều khổ giấy không bị trôi sang trang khác)
        let giu_tam = std::mem::take(&mut self.giu_tam) && cuon_toi.is_none();
        let mut trang_giua = None;
        egui::ScrollArea::both().id_salt(("ks_vt_xem", self.che_do as u8)).auto_shrink([false, false]).show(&mut con, |ui| {
            let (nd, _) = ui.allocate_exact_size(egui::vec2(co.x.max(r.width() - 14.0), co.y.max(r.height() - 14.0)), Sense::hover());
            let lech_y = if self.che_do == CheDoXem::TungTrang { ((nd.height() - co.y) / 2.0).max(0.0) } else { 0.0 };
            let goc = nd.min.to_vec2() + egui::vec2((nd.width() - co.x) / 2.0, lech_y);
            let giua_xem = ui.clip_rect().center().y;
            for (t, o) in &xep {
                let (t, o) = (*t, o.translate(goc));
                if cuon_toi == Some(t) && self.che_do != CheDoXem::TungTrang {
                    ui.scroll_to_rect(Rect::from_min_max(o.min - egui::vec2(0.0, 10.0), o.max + egui::vec2(0.0, cao_nhan_trang())), Some(egui::Align::TOP));
                }
                if giu_tam && t == self.trang {
                    ui.scroll_to_rect(o, Some(egui::Align::Center));
                }
                if !ui.is_rect_visible(o.expand(cao_nhan_trang())) {
                    continue;
                }
                if o.top() - HO_TRANG <= giua_xem && trang_giua.is_none_or(|_| o.top() <= giua_xem) {
                    trang_giua = Some(t);
                }
                self.ve_trang(ui, vao, kq, &file, &ten, t, o, trang_dau == Some(t), &chu_ky_cu);
            }
        });
        // Đang chờ đặt dấu: bản dấu bám theo con trỏ, bấm vào trang thì dấu nằm ở chỗ bấm
        if self.dang_dat && !vao.khoa && !vao.an() {
            if let Some(tro) = ui.ctx().pointer_latest_pos().filter(|d| r.contains(*d)) {
                let co = self.bo.neo(&file).co_mm;
                let s = self.px_moi_pt();
                let d = Rect::from_center_size(tro, egui::vec2((co.0 * PT_PER_MM) as f32 * s, (co.1 * PT_PER_MM) as f32 * s));
                let mut noi = ui.new_child(egui::UiBuilder::new().max_rect(r));
                noi.set_clip_rect(r.intersect(ui.clip_rect()));
                noi.painter().rect(d, 0.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 190), Stroke::new(1.5, kieu::XANH), StrokeKind::Outside);
                vao.tk.ve_mau(&noi, d, s, vao.cfg, vao.nguoi);
                ui.ctx().request_repaint();
            }
        }
        // Người dùng tự cuộn (lăn chuột, kéo thanh cuộn) thì trang đang xem lại theo vị trí cuộn
        if self.khoa_trang && ui.rect_contains_pointer(r) && ui.input(|i| i.smooth_scroll_delta() != Vec2::ZERO || i.pointer.primary_down()) {
            self.khoa_trang = false;
        }
        if self.che_do != CheDoXem::TungTrang && cuon_toi.is_none() && !giu_tam && !self.khoa_trang {
            if let Some(t) = trang_giua {
                self.trang = t;
            }
        }
        if let Some(chu) = goi_y.filter(|_| kieu::co_dien()) {
            let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.0, false), Color32::from_rgb(0x00, 0x4D, 0x99));
            let o = Rect::from_center_size(egui::pos2(r_goc.center().x, r_goc.top() + chu_de::khung(20.0)), g.size() + egui::vec2(28.0, 10.0));
            let p = ui.painter().with_clip_rect(r_goc);
            p.rect_filled(o, o.height() / 2.0, kieu::XANH_NHAT);
            p.galley(o.center() - g.size() / 2.0, g, kieu::CHU);
        }
    }

    /// Một trang ở khung `o`: ảnh trang, khung các chữ ký đã có, dấu (nếu là trang đặt dấu), các thao tác trên trang.
    #[allow(clippy::too_many_arguments)]
    fn ve_trang(&mut self, ui: &mut egui::Ui, vao: &mut DauVao, kq: &mut KetQua, file: &Path, ten: &str, t: u32, o: Rect, co_dau: bool, chu_ky_cu: &[super::ChuKyCu]) {
        let n = self.so_trang();
        let kich = self.kich[t as usize - 1];
        self.can_anh_lon(t);
        self.can_anh_nho(t);
        if self.che_do != CheDoXem::Luoi {
            ui.painter().text(egui::pos2(o.center().x, o.bottom() + cao_nhan_trang() / 2.0 + 1.0), egui::Align2::CENTER_CENTER, format!("{ten} · trang {t}/{n}"), font(12.5, false), kieu::CHU_PHU);
        } else {
            ui.painter().text(egui::pos2(o.center().x, o.bottom() + cao_nhan_trang() / 2.0 + 1.0), egui::Align2::CENTER_CENTER, t.to_string(), font(12.5, false), kieu::CHU_PHU);
        }
        ui.painter().rect_filled(o.translate(egui::vec2(0.0, 1.0)).expand(1.0), 0.0, Color32::from_black_alpha(34));
        ui.painter().rect_filled(o, 0.0, Color32::WHITE);
        if let Some(tex) = self.anh_cua(t) {
            ui.painter().image(tex.id(), o, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let dang = t == self.trang;
        let ph = ui.interact(o, ui.scope_id().with(("ks_vt_trang_xem", t)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, if dang { "Trang xem".to_owned() } else { format!("Trang xem {t}") }));
        let s = f64::from(o.width()) / kich.0;
        let dat_duoc = !vao.khoa && !vao.an();
        let tai = |d: Pos2| (f64::from(d.x - o.left()) / s, f64::from(d.y - o.top()) / s);
        if dat_duoc && self.dang_dat {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let tha = self.tha_tai.map(|(d, _)| d).filter(|d| dat_duoc && o.contains(*d));
        if tha.is_some() {
            self.tha_tai = None;
        }
        if ph.clicked() || tha.is_some() {
            match tha.or(ph.interact_pointer_pos().filter(|_| dat_duoc && self.dang_dat)) {
                Some(d) => {
                    // Đặt dấu: tâm dấu ở chỗ bấm, trang này thành trang ký
                    let (x, y) = tai(d);
                    let (w, h) = (self.bo.neo(file).co_mm.0 * PT_PER_MM, self.bo.neo(file).co_mm.1 * PT_PER_MM);
                    kq.toast = Some(self.them(vao));
                    self.bo.co_dau.insert(file.to_owned());
                    self.bo.dat_trang(file, t, n);
                    self.bo.dat_hop(file, kich, ep_hop(kich, (x - w / 2.0, y - h / 2.0, w, h)));
                    self.dang_dat = false;
                    self.chon = true;
                }
                None => {
                    self.chon = false;
                    self.trang = t;
                    self.khoa_trang = true;
                    kq.bo_chon_chu_ky = true;
                }
            }
        }
        if ph.double_clicked() && dat_duoc {
            self.ghi_buoc();
            kq.toast = self.bo.dat_trang(file, t, n).or(kq.toast.take());
            self.chon = true;
        }
        if dat_duoc {
            ph.context_menu(|ui| {
                if ui.button("Đặt dấu ở trang này").clicked() {
                    self.ghi_buoc();
                    kq.toast = self.bo.dat_trang(file, t, n).or(kq.toast.take());
                    self.chon = true;
                    ui.close();
                }
                if ui.add_enabled(self.co_dau(file), egui::Button::new("Xoá dấu của file này")).clicked() {
                    self.xoa_dau(file);
                    ui.close();
                }
            });
        }
        // Chữ ký đã có trong file: khung màu theo kết luận
        // (hình chữ ký đã nằm trong ảnh trang; ở đây chỉ viền để nhận ra và bấm được)
        for (i, c) in chu_ky_cu.iter().enumerate().filter(|(_, c)| c.trang == Some(t)) {
            let Some(p) = &c.khung else { continue };
            let k = Rect::from_min_size(o.min + egui::vec2(o.width() * p.x_ratio as f32, o.height() * p.y_ratio as f32), egui::vec2(o.width() * p.width_ratio as f32, o.height() * p.height_ratio as f32));
            let mau = mau_nhom(c.nhom);
            let ph = ui.interact(k, ui.scope_id().with(("ks_vt_ck_cu", t, i)), Sense::click());
            let chon = vao.chu_ky_chon == Some(i);
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, format!("Chữ ký đã có của {}", c.ten)));
            // Đang chọn: nền nhạt theo màu kết luận + viền đậm; rê chuột: nền rất nhạt
            let (nen, vien) = if chon { (mau.gamma_multiply(0.22), Stroke::new(2.0, mau)) } else if ph.hovered() { (mau.gamma_multiply(0.10), Stroke::new(1.2, mau)) } else { (Color32::TRANSPARENT, Stroke::new(1.2, mau)) };
            ui.painter().rect(k, 0.0, nen, vien, StrokeKind::Outside);
            if self.cuon_chu_ky == Some(i) {
                self.cuon_chu_ky = None;
                ui.scroll_to_rect(k.expand(80.0), Some(egui::Align::Center));
            }
            if ph.clicked() {
                kq.chon_chu_ky = Some(i);
                kq.bo_chon_chu_ky = false;
                self.trang = t;
                self.khoa_trang = true;
            }
            ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{} · {} · bấm để xem thông tin", c.ten, c.ket_luan));
        }
        if co_dau {
            self.ve_dau(ui, vao, file, kich, o, s);
        }
    }

    /// Dấu của file trên trang ở khung `o` (tỉ lệ `s` điểm màn / pt): xem trước, kéo, 8 tay nắm, thanh X · Y · W · H.
    fn ve_dau(&mut self, ui: &mut egui::Ui, vao: &DauVao, file: &Path, kich: (f64, f64), o: Rect, s: f64) {
        let hop = hop_neo(kich, &self.bo.neo(file));
        let d = Rect::from_min_size(o.min + egui::vec2((hop.0 * s) as f32, (hop.1 * s) as f32), egui::vec2((hop.2 * s) as f32, (hop.3 * s) as f32));
        let ph = ui.interact(d, ui.scope_id().with("ks_vt_dau"), if vao.khoa { Sense::hover() } else { Sense::click_and_drag() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !vao.khoa, "Dấu ký"));
        ui.painter().rect_filled(d, 0.0, Color32::from_rgba_unmultiplied(0x00, 0x66, 0xCC, 12));
        for canh in egui::Shape::dashed_line(&[d.left_top(), d.right_top(), d.right_bottom(), d.left_bottom(), d.left_top()], Stroke::new(1.5, kieu::XANH), 5.0, 3.0) {
            ui.painter().add(canh);
        }
        vao.tk.ve_mau(ui, d, s as f32, vao.cfg, vao.nguoi);
        if vao.khoa {
            return;
        }
        if ph.clicked() || ph.drag_started() {
            self.chon = true;
        }
        ph.context_menu(|ui| {
            if ui.button("Xoá dấu").clicked() {
                self.xoa_dau(file);
                ui.close();
            }
        });
        if ph.drag_started() {
            self.ghi_buoc();
            self.keo = Some(Keo { tay: None, hop_dau: hop, tong: Vec2::ZERO });
        }
        if ph.dragged() {
            if let Some(k) = self.keo.as_mut().filter(|k| k.tay.is_none()) {
                k.tong += ph.drag_delta();
                let (x, y, w, h) = k.hop_dau;
                let moi = ep_hop(kich, (x + f64::from(k.tong.x) / s, y + f64::from(k.tong.y) / s, w, h));
                self.bo.dat_hop(file, kich, moi);
            }
        }
        if ph.drag_stopped() {
            self.keo = None;
        }
        ph.on_hover_cursor(egui::CursorIcon::Grab);
        if !self.chon {
            return;
        }
        // Tám tay nắm đổi cỡ
        for (dx, dy) in [(-1_i8, -1_i8), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let tam = egui::pos2(d.center().x + f32::from(dx) * d.width() / 2.0, d.center().y + f32::from(dy) * d.height() / 2.0);
            let pt = ui.interact(Rect::from_center_size(tam, egui::vec2(14.0, 14.0)), ui.scope_id().with(("ks_vt_tay", dx, dy)), Sense::drag());
            pt.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tay nắm {dx} {dy}")));
            ui.painter().rect(Rect::from_center_size(tam, egui::vec2(8.0, 8.0)), 0.0, Color32::WHITE, Stroke::new(1.5, kieu::XANH), StrokeKind::Inside);
            if pt.drag_started() {
                self.ghi_buoc();
                self.keo = Some(Keo { tay: Some((dx, dy)), hop_dau: hop, tong: Vec2::ZERO });
            }
            if pt.dragged() {
                if let Some(k) = self.keo.as_mut().filter(|k| k.tay == Some((dx, dy))) {
                    k.tong += pt.drag_delta();
                    let moi = doi_co(kich, k.hop_dau, (dx, dy), (f64::from(k.tong.x) / s, f64::from(k.tong.y) / s));
                    self.bo.dat_hop(file, kich, moi);
                }
            }
            if pt.drag_stopped() {
                self.keo = None;
            }
            pt.on_hover_cursor(match (dx, dy) {
                (0, _) => egui::CursorIcon::ResizeVertical,
                (_, 0) => egui::CursorIcon::ResizeHorizontal,
                (a, b) if a == b => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
        // Thanh nổi X · Y · W · H (mm)
        let rong_thanh = chu_de::khung(318.0);
        let cao_thanh = chu_de::khung(34.0);
        let duoi = d.bottom() + 10.0 + cao_thanh <= ui.clip_rect().bottom();
        let goc = egui::pos2((d.center().x - rong_thanh / 2.0).clamp(o.left().min(ui.clip_rect().right() - rong_thanh), (ui.clip_rect().right() - rong_thanh).max(o.left())), if duoi { d.bottom() + 10.0 } else { d.top() - 10.0 - cao_thanh });
        let thanh = Rect::from_min_size(goc, egui::vec2(rong_thanh, cao_thanh));
        ui.painter().rect_filled(thanh.translate(egui::vec2(0.0, 2.0)), cao_thanh / 2.0, Color32::from_black_alpha(30));
        ui.painter().rect(thanh, cao_thanh / 2.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN_KHUNG), StrokeKind::Inside);
        let mut gia_tri = [hop.0 / PT_PER_MM, hop.1 / PT_PER_MM, hop.2 / PT_PER_MM, hop.3 / PT_PER_MM];
        let mut doi = false;
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(thanh.shrink2(egui::vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        con.spacing_mut().item_spacing.x = 4.0;
        con.spacing_mut().interact_size.y = chu_de::khung(24.0);
        for (k, nhan) in ["X", "Y", "W", "H"].into_iter().enumerate() {
            con.label(RichText::new(nhan).font(font(12.5, false)).color(kieu::CHU_PHU));
            let ph = con.add_sized([chu_de::khung(44.0), chu_de::khung(24.0)], egui::DragValue::new(&mut gia_tri[k]).speed(0.2).max_decimals(0).range(0.0..=2000.0));
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("Dấu {nhan} (mm)")));
            if ph.drag_started() || ph.gained_focus() {
                self.ghi_buoc();
            }
            doi |= ph.changed();
            con.add_space(4.0);
        }
        con.label(RichText::new("mm").font(font(12.5, false)).color(kieu::CHU_PHU));
        if doi {
            let [x, y, w, h] = gia_tri.map(|v| v * PT_PER_MM);
            let moi = ep_hop(kich, (x, y, w.max(CO_TOI_THIEU_MM * PT_PER_MM), h.max(CO_TOI_THIEU_MM * PT_PER_MM)));
            self.bo.dat_hop(file, kich, moi);
        }
    }

    // ---- thanh đáy ----

    /// Cụm chế độ xem + thu phóng + vừa khung, căn giữa trong `r`.
    pub(super) fn thanh_xem(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (rong_che_do, rong_zoom, cao_cum) = (chu_de::khung(136.0), chu_de::khung(144.0), chu_de::khung(32.0));
        let rong = rong_che_do + 8.0 + rong_zoom + 8.0 + 62.0;
        if r.width() < rong {
            return;
        }
        let o = Rect::from_center_size(r.center(), egui::vec2(rong, cao_cum));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut con;
        ui.spacing_mut().item_spacing.x = 8.0;
        let truoc = self.che_do;
        ui.scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for x in [&mut w.inactive, &mut w.hovered, &mut w.open, &mut w.active] {
                x.corner_radius = egui::CornerRadius::same(kieu::bo_nut(cao_cum) as u8);
            }
            egui::ComboBox::from_id_salt("ks_che_do_xem").width(rong_che_do).selected_text(ten_che_do(self.che_do)).show_ui(ui, |ui| {
                for c in [CheDoXem::TungTrang, CheDoXem::LienTiep, CheDoXem::Luoi] {
                    ui.selectable_value(&mut self.che_do, c, ten_che_do(c));
                }
            })
            .response
            .on_hover_text("Cách hiện trang");
        });
        if self.che_do != truoc {
            self.vua = Some(if self.che_do == CheDoXem::Luoi { Vua::Ngang } else { Vua::Trang });
            self.cuon_toi = Some(self.trang.max(1));
        }
        // Thu phóng: − [tỷ lệ] +
        let (cum, _) = ui.allocate_exact_size(egui::vec2(rong_zoom, cao_cum), Sense::hover());
        ui.painter().rect(cum, kieu::bo_nut(cao_cum), Color32::WHITE, Stroke::new(1.0, kieu::vien_o()), StrokeKind::Inside);
        let nut = |ui: &mut egui::Ui, tam: Pos2, ten: &str, ve: &dyn Fn(&egui::Painter, Pos2, Color32)| -> bool {
            let o = Rect::from_center_size(tam, egui::vec2(28.0, 28.0));
            let ph = ui.interact(o, ui.scope_id().with(("ks_xem_nut", ten)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
            if ph.hovered() {
                ui.painter().circle_filled(tam, 14.0, kieu::nen_re());
            }
            ve(ui.painter(), tam, kieu::CHU);
            ph.on_hover_text(ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        let net = |p: &egui::Painter, a: Pos2, b: Pos2, mau: Color32| {
            p.line_segment([a, b], Stroke::new(1.5, mau));
        };
        if nut(ui, egui::pos2(cum.left() + 17.0, cum.center().y), "Thu nhỏ", &|p, t, m| net(p, t - egui::vec2(5.0, 0.0), t + egui::vec2(5.0, 0.0), m)) {
            self.dat_zoom(self.zoom / 1.15);
        }
        if nut(ui, egui::pos2(cum.right() - 17.0, cum.center().y), "Phóng to", &|p, t, m| {
            net(p, t - egui::vec2(5.0, 0.0), t + egui::vec2(5.0, 0.0), m);
            net(p, t - egui::vec2(0.0, 5.0), t + egui::vec2(0.0, 5.0), m);
        }) {
            self.dat_zoom(self.zoom * 1.15);
        }
        let o_pt = Rect::from_center_size(cum.center(), egui::vec2(chu_de::khung(76.0), 28.0));
        let pt = (self.zoom * 100.0).round() as u32;
        let mut chon = None;
        {
            // Vẽ trong ui con riêng để không đẩy con trỏ bố cục của hàng
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_pt).layout(egui::Layout::left_to_right(egui::Align::Center)));
            con.spacing_mut().interact_size.y = 26.0;
            con.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            con.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
            egui::ComboBox::from_id_salt("ks_zoom")
                .width(chu_de::khung(76.0))
                .selected_text(format!("{pt}%"))
                .show_ui(&mut con, |ui| {
                    for z in MUC_ZOOM {
                        if ui.selectable_label(z == pt, format!("{z}%")).clicked() {
                            chon = Some(z);
                        }
                    }
                })
                .response
                .on_hover_text("Tỷ lệ · Ctrl + cuộn chuột");
        }
        if let Some(z) = chon {
            self.dat_zoom(z as f32 / 100.0);
        }
        // Vừa bề ngang / vừa cả trang
        let (cum, _) = ui.allocate_exact_size(egui::vec2(62.0, cao_cum), Sense::hover());
        ui.painter().rect(cum, kieu::bo_nut(cao_cum), Color32::WHITE, Stroke::new(1.0, kieu::vien_o()), StrokeKind::Inside);
        let mui = |p: &egui::Painter, t: Pos2, doc: bool, m: Color32| {
            let v = |a: f32, b: f32| if doc { egui::vec2(b, a) } else { egui::vec2(a, b) };
            net(p, t + v(-6.0, 0.0), t + v(6.0, 0.0), m);
            for dau in [-1.0_f32, 1.0] {
                net(p, t + v(dau * 6.0, 0.0), t + v(dau * 3.0, -3.0), m);
                net(p, t + v(dau * 6.0, 0.0), t + v(dau * 3.0, 3.0), m);
                net(p, t + v(dau * 8.0, -5.0), t + v(dau * 8.0, 5.0), m);
            }
        };
        if nut(ui, egui::pos2(cum.left() + 17.0, cum.center().y), "Vừa bề ngang", &|p, t, m| mui(p, t, false, m)) {
            self.vua = Some(Vua::Ngang);
        }
        if nut(ui, egui::pos2(cum.right() - 17.0, cum.center().y), "Vừa cả trang", &|p, t, m| mui(p, t, true, m)) {
            self.vua = Some(Vua::Trang);
        }
    }
}

/// Nút tròn ◀ / ▶ có viền; trả `true` khi bấm.
fn nut_tron(ui: &mut egui::Ui, ten: &str, bat: bool, trai: bool) -> bool {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(36.0, kieu::cao_nut()), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
    let mau = if bat { kieu::CHU } else { Color32::from_rgb(0xD2, 0xD2, 0xD2) };
    let vien = if kieu::co_dien() && bat { kieu::CD_VIEN_O } else { Color32::from_rgb(0xD2, 0xD2, 0xD2) };
    ui.painter().rect(o, kieu::bo_nut(kieu::cao_nut()), if bat && ph.hovered() { kieu::nen_re() } else { Color32::WHITE }, Stroke::new(1.0, vien), StrokeKind::Inside);
    let (t, d) = (o.center(), if trai { -1.0 } else { 1.0 });
    ui.painter().add(egui::Shape::line(vec![t + egui::vec2(-2.0 * d, -4.5), t + egui::vec2(2.5 * d, 0.0), t + egui::vec2(-2.0 * d, 4.5)], Stroke::new(1.6, mau)));
    let ph = if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph };
    ph.on_hover_text(ten).clicked()
}

/// Ép hộp (pt) nằm gọn trong trang cỡ `kich`, giữ cỡ.
/// Xoay ảnh `lan` lần 90° theo chiều kim đồng hồ.
fn xoay_anh(anh: egui::ColorImage, lan: u8) -> egui::ColorImage {
    let mut anh = anh;
    for _ in 0..lan % 4 {
        let [w, h] = anh.size;
        let mut moi = Vec::with_capacity(anh.pixels.len());
        // Ảnh mới rộng h, cao w: điểm (x', y') lấy từ điểm (y', h - 1 - x') của ảnh cũ
        for y in 0..w {
            for x in 0..h {
                moi.push(anh.pixels[(h - 1 - x) * w + y]);
            }
        }
        anh = egui::ColorImage::new([h, w], moi);
    }
    anh
}

pub(crate) fn ep_hop(kich: (f64, f64), hop: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (w, h) = (hop.2.min(kich.0), hop.3.min(kich.1));
    (hop.0.clamp(0.0, kich.0 - w), hop.1.clamp(0.0, kich.1 - h), w, h)
}

/// Hộp sau khi kéo tay nắm `tay` một đoạn `d` (pt): cạnh đối diện đứng yên, cỡ không dưới mức nhỏ nhất, không ra ngoài
/// trang.
pub(crate) fn doi_co(kich: (f64, f64), hop: (f64, f64, f64, f64), tay: (i8, i8), d: (f64, f64)) -> (f64, f64, f64, f64) {
    let nho = CO_TOI_THIEU_MM * PT_PER_MM;
    let (mut x0, mut y0, mut x1, mut y1) = (hop.0, hop.1, hop.0 + hop.2, hop.1 + hop.3);
    match tay.0 {
        -1 => x0 = (x0 + d.0).clamp(0.0, x1 - nho),
        1 => x1 = (x1 + d.0).clamp(x0 + nho, kich.0),
        _ => {}
    }
    match tay.1 {
        -1 => y0 = (y0 + d.1).clamp(0.0, y1 - nho),
        1 => y1 = (y1 + d.1).clamp(y0 + nho, kich.1),
        _ => {}
    }
    (x0, y0, x1 - x0, y1 - y0)
}
