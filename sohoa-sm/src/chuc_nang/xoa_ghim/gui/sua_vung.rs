//! Bộ vùng đang sửa của màn Xóa ghim: vùng chung thư mục (+ tuỳ chọn) và vùng riêng của PDF đang xem, kèm xoay /
//! nghiêng; thêm vùng vẽ, bật / tắt góc / mép, chọn / xoá, hoàn tác (chỉ trong phiên làm việc). Không đụng giao
//! diện — test được.
//!
//! Mọi thao tác theo **mức**: Mọi trang / Trang lẻ / Trang chẵn là mức chung (lưu ở thư mục, áp mọi file đã tick),
//! Trang chọn là mức riêng (mỗi trang chọn một mục `MotTrang`, lưu theo nội dung file).

use crate::chung::kho::Id;
use crate::chuc_nang::xoa_ghim::core::net_but::NetBut;
use crate::chuc_nang::xoa_ghim::core::kho::{DuyetTrang, ThuMuc, VungFile};
use crate::chuc_nang::xoa_ghim::core::khung_giu::{kho_mm, KhoMm, KhungGiu};
use crate::chuc_nang::xoa_ghim::core::thao_tac::{canh_goc, gia_tri_ke_thua, gia_tri_muc, giai_trang_kho, BienDoiTrang, LoaiThaoTac, ThaoTac, KHUNG_TOI_THIEU};
use crate::chuc_nang::xoa_ghim::core::vung::{co_san, co_san_cat, ApTrang, Hcn, LoaiVung, ViTri, Vung};

/// Số bước hoàn tác giữ lại (XoaGhim: 79).
const BUOC_HOAN_TAC: usize = 100;
/// Vùng vẽ nhỏ hơn tỉ lệ này (mỗi chiều) coi như bấm nhầm.
const VE_TOI_THIEU: f64 = 0.005;
/// Mức xoá mặc định của vùng vẽ (= ngưỡng 5 cũ).
pub const MUC_VE: u8 = 52;

/// Công cụ của thanh công cụ: Xóa ghim (góc / mép / vùng vẽ) hoặc Crop (mép cắt / khung giữ).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CongCu {
    #[default]
    XoaGhim,
    Crop,
}

impl CongCu {
    /// Chỉ số trong mảng nhớ theo công cụ.
    pub fn chi_so(self) -> usize {
        self as usize
    }

    /// Công cụ còn lại (phím Tab).
    pub fn doi(self) -> Self {
        match self {
            CongCu::XoaGhim => CongCu::Crop,
            CongCu::Crop => CongCu::XoaGhim,
        }
    }
}

/// Vùng `z` thuộc công cụ nào hiện trên Gốc: Xóa ghim = vùng xoá / bảo vệ / vô đối, Crop = dải cắt / khung giữ.
pub fn hien_trong(cong_cu: CongCu, z: &Vung) -> bool {
    z.loai.la_cat() == (cong_cu == CongCu::Crop)
}

/// Mức áp của một thao tác.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Muc {
    /// Mức chung của thư mục: chỉ `TatCa` / `Le` / `Chan`.
    Chung(ApTrang),
    /// Mức riêng của file: các trang chọn (số thứ tự từ 0, tăng dần), mỗi trang một mục.
    Rieng(Vec<u32>),
}

/// Vùng đang chọn: (`true` = vùng riêng của file, chỉ số trong danh sách tương ứng).
pub type ChonVung = (bool, usize);

/// Phần duyệt của 1 bước: (trang từ 0, duyệt trước, duyệt sau) của từng trang bị đổi.
pub type DuyetCuaBuoc = Vec<(u32, DuyetTrang, DuyetTrang)>;

#[derive(Clone, Debug, PartialEq)]
struct Buoc {
    chung: Vec<Vung>,
    rieng: Vec<Vung>,
    tt_chung: Vec<ThaoTac>,
    tt_rieng: Vec<ThaoTac>,
    net_chung: Vec<NetBut>,
    net_rieng: Vec<NetBut>,
    id_file: Option<Id>,
    /// Trang đổi duyệt ở quyết định (bước do duyệt tạo): hoàn tác trả thao tác riêng, màn trả duyệt đúng các trang này.
    duyet: Option<DuyetCuaBuoc>,
}

#[derive(Debug, Default)]
pub struct BoVung {
    pub tm: ThuMuc,
    pub vf: VungFile,
    /// Id nội dung PDF đang xem (`None` = chưa có / không đọc được → không có vùng riêng).
    pub id_file: Option<Id>,
    /// Vùng đang chọn theo thứ tự chọn; phần tử cuối = vùng chính (thanh trượt / combo Vùng sửa khi chọn đúng 1).
    pub chon: Vec<ChonVung>,
    lich_su: Vec<Buoc>,
    /// File đang xem là kết quả ghi đè của lần chạy trước: thao tác hình học (xoay / nghiêng / cắt) đã áp vào file nên
    /// không áp lại, không đặt thêm — chỉ còn vùng xoá / bảo vệ.
    pub da_ghi_de: bool,
    /// Duyệt cần khôi phục sau lần hoàn tác gần nhất (bước do duyệt tạo); màn lấy ra bằng `lay_duyet_khoi_phuc`.
    duyet_khoi_phuc: Option<DuyetCuaBuoc>,
    /// Phần chung / riêng đã đổi, chưa ghi kho.
    pub doi_chung: bool,
    pub doi_rieng: bool,
    /// Nét bút đang chọn: (`true` = riêng của file, chỉ số).
    pub net_chon: Vec<ChonVung>,
    /// Khổ từng trang gốc (điểm PDF, chưa xoay) của PDF đang xem — để đổi khung giữ theo mm ra tỉ lệ từng trang.
    kho_trang_pt: Vec<(f32, f32)>,
}

/// Vùng góc / mép `v` của nhóm xoá (`cat = false`) hoặc nhóm cắt (`cat = true`).
fn khop(z: &Vung, v: ViTri, cat: bool) -> bool {
    z.vi_tri == v && z.loai.la_cat() == cat
}

impl BoVung {
    pub fn moi(tm: ThuMuc) -> Self {
        BoVung { tm, ..Default::default() }
    }

    /// Đổi sang PDF khác (vùng riêng của nó đã đọc từ kho). Lịch sử hoàn tác giữ (bước của file khác chỉ hoàn tác
    /// phần chung).
    pub fn doi_file(&mut self, id: Option<Id>, vf: VungFile) {
        // Phần riêng của bước cũ là bản chụp của 1 lần xem trước: duyệt Nghi / lượt chạy xen giữa làm nó lệch → bỏ
        for b in &mut self.lich_su {
            b.id_file = None;
            b.duyet = None;
        }
        self.duyet_khoi_phuc = None;
        self.da_ghi_de = false;
        self.id_file = id;
        self.vf = vf;
        self.chon.clear();
        self.net_chon.clear();
        self.doi_rieng = false;
    }

    /// Vùng áp cho PDF đang xem, đúng thứ tự xuất: chung rồi riêng.
    pub fn vung(&self) -> Vec<Vung> {
        self.tm.vung.iter().chain(&self.vf.vung).cloned().collect()
    }

    /// Nét bút lông xoá áp cho PDF đang xem: chung rồi riêng.
    pub fn net(&self) -> Vec<crate::chuc_nang::xoa_ghim::core::net_but::NetBut> {
        self.tm.net.iter().chain(&self.vf.net).cloned().collect()
    }

    /// Xoay / nghiêng áp cho PDF đang xem: chung rồi riêng.
    pub fn thao_tac(&self) -> Vec<ThaoTac> {
        self.tm.thao_tac.iter().chain(&self.vf.thao_tac).copied().collect()
    }

    /// Xoay, nghiêng, khung cắt cuối cùng của `trang` (từ 0) theo mức thắng.
    pub fn bien_doi(&self, trang: u32) -> BienDoiTrang {
        self.bien_doi_voi(trang, None)
    }

    /// Như `bien_doi`, thêm góc nghiêng tự động đã đo (0,1°) của trang; chỉ dùng khi không có nghiêng tay.
    pub fn bien_doi_voi(&self, trang: u32, nghieng_tu_dong: Option<i16>) -> BienDoiTrang {
        if self.da_ghi_de {
            return BienDoiTrang::default();
        }
        giai_trang_kho(&self.tm.vung, &self.vf.vung, &self.tm.thao_tac, &self.vf.thao_tac, trang, nghieng_tu_dong, self.kho_trang_pt.get(trang as usize).copied())
    }

    /// Nhớ khổ các trang gốc (điểm PDF) của PDF đang xem; rỗng khi chưa mở.
    pub fn dat_kho_trang(&mut self, kho: &[(f32, f32)]) {
        if self.kho_trang_pt != kho {
            self.kho_trang_pt = kho.to_vec();
        }
    }

    /// Khổ trang gốc `trang` (mm, chưa xoay); chưa biết thì A4 dọc.
    pub fn kho_goc_mm(&self, trang: u32) -> KhoMm {
        kho_mm(self.kho_trang_pt.get(trang as usize).copied())
    }

    /// Khung giữ có hiệu lực ở `trang` (đúng khung lõi dùng): mức Trang chọn > Lẻ / Chẵn > Mọi trang, cùng mức thì
    /// khung đứng sau.
    pub fn giu_hieu_luc(&self, trang: u32) -> Option<ChonVung> {
        let mut thang: Option<(u8, ChonVung)> = None;
        for c in self.tat_ca() {
            let Some(z) = self.lay(c) else { continue };
            if z.loai == LoaiVung::Giu && z.vi_tri == ViTri::Tay && z.ap_trang.ap_dung(trang) {
                let m = match z.ap_trang {
                    ApTrang::TatCa => 0,
                    ApTrang::Le | ApTrang::Chan => 1,
                    ApTrang::MotTrang(_) => 2,
                };
                if thang.is_none_or(|(mm, _)| m >= mm) {
                    thang = Some((m, c));
                }
            }
        }
        thang.map(|x| x.1)
    }

    /// Trang có khung giữ riêng (mức Trang chọn).
    pub fn co_giu_rieng(&self, trang: u32) -> bool {
        self.vf.vung.iter().any(|z| z.loai == LoaiVung::Giu && z.ap_trang == ApTrang::MotTrang(trang))
    }

    /// "Về khung chung": bỏ khung giữ riêng của các trang `ds` để trang dùng lại khung của Mọi / Lẻ / Chẵn. `true` khi có bỏ.
    pub fn ve_khung_chung(&mut self, ds: &[u32]) -> bool {
        let la_cua = |z: &Vung| z.loai == LoaiVung::Giu && matches!(z.ap_trang, ApTrang::MotTrang(t) if ds.contains(&t));
        if !self.vf.vung.iter().any(la_cua) {
            return false;
        }
        self.ghi_buoc();
        self.vf.vung.retain(|z| !la_cua(z));
        self.chon.clear();
        self.da_doi(true);
        true
    }

    /// Kéo khung giữ ở trang có khung đang hiệu lực là khung chung (Mọi / Lẻ / Chẵn) trong chế độ Trang chọn: tạo bản
    /// riêng cho mỗi trang trong `ds` mà khung chung đó đang hiệu lực, khung chung giữ nguyên. Trả (trang, khung riêng
    /// mới). Rỗng khi `c` đã là khung riêng, không phải khung giữ, hoặc chưa có PDF để lưu phần riêng. Không ghi bước
    /// hoàn tác — người gọi ghi 1 bước chung cho cả lượt kéo.
    pub fn tach_giu_rieng(&mut self, c: ChonVung, ds: &[u32]) -> Vec<(u32, ChonVung)> {
        let Some(chung) = self.lay(c).cloned() else { return Vec::new() };
        if c.0 || chung.loai != LoaiVung::Giu || chung.vi_tri != ViTri::Tay || self.id_file.is_none() || self.da_ghi_de {
            return Vec::new();
        }
        let can: Vec<u32> = ds.iter().copied().filter(|&t| self.giu_hieu_luc(t) == Some(c)).collect();
        let mut ra = Vec::with_capacity(can.len());
        for t in can {
            self.vf.vung.push(Vung { ap_trang: ApTrang::MotTrang(t), ..chung.clone() });
            ra.push((t, (true, self.vf.vung.len() - 1)));
        }
        if !ra.is_empty() {
            self.da_doi(true);
        }
        ra
    }

    /// Bỏ các khung riêng `cs` vừa tách ở đầu lượt kéo (Esc): chúng được thêm cuối danh sách riêng nên bỏ không làm lệch
    /// chỉ số các vùng khác.
    pub fn bo_giu_rieng_vua_tach(&mut self, cs: &[ChonVung]) {
        let mut idx: Vec<usize> = cs.iter().filter(|c| c.0).map(|c| c.1).collect();
        idx.sort_unstable_by(|a, b| b.cmp(a));
        for i in idx {
            if i < self.vf.vung.len() {
                self.vf.vung.remove(i);
            }
        }
        if !cs.is_empty() {
            self.chon.clear();
        }
    }

    /// Dời 4 cạnh (mm, toạ độ trang gốc: trái, trên, phải, dưới; + = sang phải / xuống) của các khung giữ `goc`
    /// (chọn, bản lúc bắt đầu kéo, trang tham chiếu để lấy khổ). Mỗi khung kẹp theo trang của nó; nếu có khung ra
    /// nhỏ hơn mức tối thiểu của trang mình thì không khung nào đổi (cả nhóm dừng) và trả `false`.
    pub fn dich_giu(&mut self, goc: &[(ChonVung, Vung, u32)], d: (f64, f64, f64, f64)) -> bool {
        let mut moi = Vec::with_capacity(goc.len());
        for (c, g, t) in goc {
            let Some(k) = KhungGiu::tu_vung(g) else { continue };
            let Some(n) = k.dich_canh(d, self.kho_goc_mm(*t)) else { return false };
            moi.push((*c, n.vao_vung(g.ap_trang)));
        }
        for (c, v) in moi {
            if let Some(z) = self.lay_mut(c) {
                *z = v;
            }
            self.da_doi(c.0);
        }
        true
    }

    /// Thay thao tác xoay / nghiêng riêng của file đang xem (duyệt Nghi xoay: xoay thử, về như cũ). Không ghi bước hoàn
    /// tác — bước của quyết định duyệt do `ghi_buoc_duyet` ghi trước đó.
    pub fn thay_thao_tac_rieng(&mut self, moi: Vec<ThaoTac>) {
        if self.vf.thao_tac != moi {
            self.vf.thao_tac = moi;
            self.da_doi(true);
        }
    }

    /// Ghi lại trạng thái trước khi đổi (để hoàn tác).
    pub fn ghi_buoc(&mut self) {
        self.ghi_buoc_kem(None);
    }

    fn ghi_buoc_kem(&mut self, duyet: Option<DuyetCuaBuoc>) {
        let b = Buoc { chung: self.tm.vung.clone(), rieng: self.vf.vung.clone(), tt_chung: self.tm.thao_tac.clone(), tt_rieng: self.vf.thao_tac.clone(), net_chung: self.tm.net.clone(), net_rieng: self.vf.net.clone(), id_file: self.id_file, duyet };
        if self.lich_su.last() != Some(&b) {
            self.lich_su.push(b);
            if self.lich_su.len() > BUOC_HOAN_TAC {
                self.lich_su.remove(0);
            }
        }
    }

    /// Ghi bước hoàn tác cho 1 quyết định duyệt (B / C, Nghi) của file đang xem, **trước** khi áp thao tác riêng: `duyet`
    /// là các trang đổi duyệt. Hoàn tác bước này trả lại thao tác riêng và báo cho màn đúng các trang đó (không đặt lại
    /// cả file nên sửa ở các trang khác không bị xoá).
    pub fn ghi_buoc_duyet(&mut self, duyet: DuyetCuaBuoc) {
        if self.id_file.is_some() {
            self.ghi_buoc_kem(Some(duyet));
        }
    }

    /// Bỏ bước duyệt gần nhất khi chính lịch sử duyệt vừa hoàn tác nó (khỏi để lại bước thừa không đổi gì).
    pub fn bo_buoc_duyet_cuoi(&mut self) {
        if self.lich_su.last().is_some_and(|b| b.duyet.is_some() && b.id_file == self.id_file) {
            self.lich_su.pop();
        }
    }

    /// Bỏ mọi bước hoàn tác do duyệt nhãn tạo (phân tích lại: nhãn đã bỏ, hoàn tác không được trả lại); bước xoay /
    /// nghiêng / crop làm bằng thanh công cụ giữ nguyên.
    pub fn bo_moi_buoc_duyet(&mut self) {
        self.lich_su.retain(|b| b.duyet.is_none());
    }

    /// Duyệt cần trả lại sau lần `hoan_tac` vừa rồi (có khi bước hoàn tác do duyệt tạo); lấy 1 lần.
    pub fn lay_duyet_khoi_phuc(&mut self) -> Option<DuyetCuaBuoc> {
        self.duyet_khoi_phuc.take()
    }

    pub fn co_hoan_tac(&self) -> bool {
        !self.lich_su.is_empty()
    }

    fn da_doi(&mut self, rieng: bool) {
        let bay_gio = crate::chung::moc_sua::bay_gio_ms();
        if rieng {
            self.vf.luc = bay_gio;
            self.doi_rieng = true;
        } else {
            self.tm.luc = bay_gio;
            self.doi_chung = true;
        }
    }

    /// Đánh dấu phần chung (vùng có sẵn / tuỳ chọn) đã đổi.
    pub fn doi_chung(&mut self) {
        self.da_doi(false);
    }

    /// Hoàn tác 1 bước. Bước ghi ở PDF khác: chỉ lấy lại phần chung.
    pub fn hoan_tac(&mut self) -> bool {
        let Some(b) = self.lich_su.pop() else { return false };
        if self.tm.vung != b.chung || self.tm.thao_tac != b.tt_chung || self.tm.net != b.net_chung {
            self.tm.vung = b.chung;
            self.tm.thao_tac = b.tt_chung;
            self.tm.net = b.net_chung;
            self.da_doi(false);
        }
        // Phần riêng chỉ trả lại khi bước ghi đúng ở file đang xem (và đọc được id nội dung)
        if b.id_file.is_some() && b.id_file == self.id_file {
            if self.vf.vung != b.rieng || self.vf.thao_tac != b.tt_rieng || self.vf.net != b.net_rieng {
                self.vf.vung = b.rieng;
                self.vf.thao_tac = b.tt_rieng;
                self.vf.net = b.net_rieng;
                self.da_doi(true);
            }
            self.duyet_khoi_phuc = b.duyet;
        }
        self.chon.clear();
        self.net_chon.clear();
        true
    }

    /// Vị trí lưu của góc / mép `v` đang thấy ở `trang`: dải cắt lưu theo cạnh của trang gốc nên mép đang thấy ở trang
    /// xoay 90° là cạnh khác; vùng xoá lưu đúng vị trí.
    fn vi_tri_luu(&self, v: ViTri, cat: bool, trang: u32) -> ViTri {
        if cat { canh_goc(v, self.bien_doi(trang).xoay) } else { v }
    }

    /// Góc / mép `v` (như đang thấy ở `trang`) đang áp cho `trang` (vùng chung hoặc riêng) — đèn của nút trên thanh
    /// công cụ.
    pub fn co_vung(&self, v: ViTri, cat: bool, trang: u32) -> bool {
        let luu = self.vi_tri_luu(v, cat, trang);
        self.tm.vung.iter().chain(&self.vf.vung).any(|z| khop(z, luu, cat) && z.ap_trang.ap_dung(trang))
    }

    /// Bật / tắt góc / mép `v` (nhóm xoá hoặc nhóm cắt) theo mức `muc`, `trang_xem` = trang đang xem; `v` là mép như
    /// đang thấy (dải cắt được lưu vào cạnh tương ứng của trang gốc). Đang áp ở `trang_xem` thì bỏ, chưa thì thêm;
    /// trả `true` nếu vừa thêm.
    /// - Mức chung: bỏ cả mục chung lẫn riêng đang áp ở trang đang xem; thêm 1 mục chung (góc → mép, giữ thứ tự).
    /// - Trang chọn 1 trang: như trên nhưng thêm 1 mục riêng. Nhiều trang: bỏ các mục riêng của đúng những trang
    ///   chọn, hoặc thêm 1 mục riêng cho mỗi trang (mục chung không đụng).
    pub fn bat_tat(&mut self, v: ViTri, cat: bool, muc: &Muc, trang_xem: u32) -> bool {
        if cat && self.da_ghi_de {
            return false;
        }
        if let Muc::Rieng(ds) = muc {
            if ds.is_empty() || self.id_file.is_none() {
                return false;
            }
        }
        let nhieu = matches!(muc, Muc::Rieng(ds) if ds.len() > 1);
        // Mỗi trang chọn có thể xoay khác nhau → vị trí lưu riêng
        let luu_chon: Vec<(u32, ViTri)> = match muc {
            Muc::Rieng(ds) => ds.iter().map(|&t| (t, self.vi_tri_luu(v, cat, t))).collect(),
            Muc::Chung(_) => Vec::new(),
        };
        let luu_xem = self.vi_tri_luu(v, cat, trang_xem);
        let cua_trang_chon = |z: &Vung| luu_chon.iter().any(|&(t, l)| khop(z, l, cat) && z.ap_trang == ApTrang::MotTrang(t));
        let dang = if nhieu { self.vf.vung.iter().any(cua_trang_chon) } else { self.co_vung(v, cat, trang_xem) };
        self.ghi_buoc();
        self.chon.clear();
        if dang {
            let (n_chung, n_rieng) = self.dem();
            if nhieu {
                self.vf.vung.retain(|z| !cua_trang_chon(z));
            } else {
                self.tm.vung.retain(|z| !(khop(z, luu_xem, cat) && z.ap_trang.ap_dung(trang_xem)));
                self.vf.vung.retain(|z| !(khop(z, luu_xem, cat) && z.ap_trang.ap_dung(trang_xem)));
            }
            let (c2, r2) = self.dem();
            if c2 != n_chung {
                self.da_doi(false);
            }
            if r2 != n_rieng {
                self.da_doi(true);
            }
            return false;
        }
        let moi = |ap: ApTrang, vi_tri: ViTri| Vung { ap_trang: ap, ..if cat { co_san_cat(vi_tri) } else { co_san(vi_tri) } };
        match muc {
            Muc::Chung(ap) => {
                let vi = if cat {
                    self.tm.vung.len()
                } else {
                    // Sau vùng có sẵn cuối cùng đứng trước nó; không có thì trước vùng có sẵn đầu tiên
                    match self.tm.vung.iter().rposition(|z| z.vi_tri.la_goc_canh() && !z.loai.la_cat() && thu_tu(z.vi_tri) < thu_tu(v)) {
                        Some(i) => i + 1,
                        None => self.tm.vung.iter().position(|z| z.vi_tri.la_goc_canh() && !z.loai.la_cat()).unwrap_or(0),
                    }
                };
                self.tm.vung.insert(vi, moi(*ap, luu_xem));
                self.chon = vec![(false, vi)];
                self.da_doi(false);
            }
            Muc::Rieng(_) => {
                let dau = self.vf.vung.len();
                self.vf.vung.extend(luu_chon.iter().map(|&(t, l)| moi(ApTrang::MotTrang(t), l)));
                self.chon = (dau..self.vf.vung.len()).map(|i| (true, i)).collect();
                self.da_doi(true);
            }
        }
        true
    }

    /// Thêm vùng vẽ (tỉ lệ trang `x, y, rộng, cao`) theo mức `muc`. Mức chung → 1 vùng chung; Trang chọn → mỗi trang
    /// 1 vùng riêng. Khung giữ (`Giu`) thay khung cùng mức đã có (1 khung / trang / mức). Vùng quá nhỏ hoặc chưa có
    /// PDF (mức riêng) → bỏ. Vùng mới được chọn.
    pub fn them_ve(&mut self, (x, y, rong, cao): (f64, f64, f64, f64), loai: LoaiVung, muc: &Muc) -> bool {
        if loai.la_cat() && self.da_ghi_de {
            return false;
        }
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let (rong, cao) = (rong.min(1.0 - x), cao.min(1.0 - y));
        if rong < VE_TOI_THIEU || cao < VE_TOI_THIEU {
            return false;
        }
        if let Muc::Rieng(ds) = muc {
            if ds.is_empty() || self.id_file.is_none() {
                return false;
            }
        }
        let mau = Vung { vi_tri: ViTri::Tay, loai, ap_trang: ApTrang::TatCa, x, y, rong, cao, rong_px: 0, cao_px: 0, muc: if loai.la_cat() { 0 } else { MUC_VE } };
        self.them_mau(mau, muc);
        true
    }

    /// Thêm nét bút `mau` theo mức `muc`: chung → 1 nét; riêng → mỗi trang chọn 1 nét `MotTrang`. Nét không hợp lệ /
    /// riêng mà chưa đọc được id file → `false`.
    pub fn them_net(&mut self, mau: NetBut, muc: &Muc) -> bool {
        if !mau.hop_le() {
            return false;
        }
        if let Muc::Rieng(ds) = muc {
            if ds.is_empty() || self.id_file.is_none() {
                return false;
            }
        }
        self.ghi_buoc();
        match muc {
            Muc::Chung(ap) => {
                self.tm.net.push(NetBut { ap_trang: *ap, ..mau });
                self.net_chon = vec![(false, self.tm.net.len() - 1)];
                self.da_doi(false);
            }
            Muc::Rieng(ds) => {
                self.vf.net.extend(ds.iter().map(|&t| NetBut { ap_trang: ApTrang::MotTrang(t), ..mau.clone() }));
                self.net_chon = vec![(true, self.vf.net.len() - 1)];
                self.da_doi(true);
            }
        }
        true
    }

    pub fn lay_net(&self, (rieng, i): ChonVung) -> Option<&NetBut> {
        if rieng { self.vf.net.get(i) } else { self.tm.net.get(i) }
    }

    /// Mọi nét áp cho trang `t`: (vị trí, nét), chung trước riêng sau.
    pub fn net_cua_trang(&self, t: u32) -> Vec<(ChonVung, &NetBut)> {
        let chung = self.tm.net.iter().enumerate().map(|(i, n)| ((false, i), n));
        let rieng = self.vf.net.iter().enumerate().map(|(i, n)| ((true, i), n));
        chung.chain(rieng).filter(|(_, n)| n.ap_trang.ap_dung(t)).collect()
    }

    /// Số nét bút (chung + riêng của file đang xem).
    pub fn so_net(&self) -> usize {
        self.tm.net.len() + self.vf.net.len()
    }

    /// Bỏ mọi nét bút (chung + riêng). `ghi_buoc`: ghi bước hoàn tác trước (false khi bước vừa ghi cùng lượt xoá).
    pub fn xoa_moi_net(&mut self, ghi_buoc: bool) -> usize {
        let n = self.so_net();
        if n == 0 {
            return 0;
        }
        if ghi_buoc {
            self.ghi_buoc();
        }
        for rieng in [false, true] {
            let ds = if rieng { &mut self.vf.net } else { &mut self.tm.net };
            if !ds.is_empty() {
                ds.clear();
                self.da_doi(rieng);
            }
        }
        self.net_chon.clear();
        n
    }

    /// Dời nét `c` về vị trí `goc` + (`dx`, `dy`) (tỉ lệ trang), giữ cả nét trong trang. Không ghi bước hoàn tác (lượt
    /// kéo ghi 1 lần lúc bắt đầu).
    pub fn dich_net(&mut self, c: ChonVung, goc: &[(f32, f32)], (dx, dy): (f32, f32)) {
        let (mut x0, mut y0, mut x1, mut y1) = (1.0f32, 1.0f32, 0.0f32, 0.0f32);
        for &(x, y) in goc {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let (dx, dy) = (dx.clamp(-x0, 1.0 - x1), dy.clamp(-y0, 1.0 - y1));
        let ds = if c.0 { &mut self.vf.net } else { &mut self.tm.net };
        let Some(n) = ds.get_mut(c.1) else { return };
        let moi: Vec<(f32, f32)> = goc.iter().map(|&(x, y)| ((x + dx).clamp(0.0, 1.0), (y + dy).clamp(0.0, 1.0))).collect();
        if n.diem != moi {
            n.diem = moi;
            self.da_doi(c.0);
        }
    }

    /// Thay nét `c` bằng `moi` (không ghi bước hoàn tác — lượt kéo ghi 1 lần lúc bắt đầu).
    pub fn thay_net(&mut self, c: ChonVung, moi: NetBut) {
        let ds = if c.0 { &mut self.vf.net } else { &mut self.tm.net };
        if let Some(n) = ds.get_mut(c.1) {
            if *n != moi && moi.hop_le() {
                *n = moi;
                self.da_doi(c.0);
            }
        }
    }

    /// Xoá các nét `ds`; trả số nét đã xoá.
    pub fn xoa_cac_net(&mut self, ds: &[ChonVung]) -> usize {
        let mut cs: Vec<ChonVung> = ds.iter().copied().filter(|c| self.lay_net(*c).is_some()).collect();
        if cs.is_empty() {
            return 0;
        }
        self.ghi_buoc();
        // Xoá chỉ số lớn trước để chỉ số còn lại không lệch
        cs.sort_unstable_by(|a, b| b.cmp(a));
        cs.dedup();
        for &(rieng, i) in &cs {
            let ds = if rieng { &mut self.vf.net } else { &mut self.tm.net };
            ds.remove(i);
            self.da_doi(rieng);
        }
        self.net_chon.clear();
        cs.len()
    }

    /// Mọi nét áp trang `t` có hộp bao (nới nửa bề rộng, điểm ảnh ảnh `w` × `h` vẽ ở `dpi`) giao `hcn` (`cat` = quét
    /// cắt ngang) hoặc nằm trọn trong `hcn` — như quét vùng.
    pub fn quet_net(&self, t: u32, hcn: Hcn, cat: bool, (w, h): (i64, i64), dpi: f64) -> Vec<ChonVung> {
        self.net_cua_trang(t)
            .into_iter()
            .filter(|(_, n)| {
                let r = n.ban_kinh(dpi);
                let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for &(x, y) in &n.diem {
                    let (px, py) = (x as f64 * w as f64, y as f64 * h as f64);
                    (x1, y1, x2, y2) = (x1.min(px - r), y1.min(py - r), x2.max(px + r), y2.max(py + r));
                }
                let (a1, b1, a2, b2) = (hcn.x1 as f64, hcn.y1 as f64, hcn.x2 as f64, hcn.y2 as f64);
                if cat { x1 <= a2 && x2 >= a1 && y1 <= b2 && y2 >= b1 } else { x1 >= a1 && x2 <= a2 && y1 >= b1 && y2 <= b2 }
            })
            .map(|(c, _)| c)
            .collect()
    }

    /// Mọi nét (chung + riêng).
    pub fn moi_net(&self) -> Vec<ChonVung> {
        (0..self.tm.net.len()).map(|i| (false, i)).chain((0..self.vf.net.len()).map(|i| (true, i))).collect()
    }

    /// Thêm khung giữ `khung` (tỉ lệ trang gốc / khổ giấy mm / lề mm) theo mức `muc`; cùng quy tắc với `them_ve`.
    pub fn them_giu(&mut self, khung: KhungGiu, muc: &Muc) -> bool {
        if self.da_ghi_de || !khung.hop_le() {
            return false;
        }
        if let Muc::Rieng(ds) = muc {
            if ds.is_empty() || self.id_file.is_none() {
                return false;
            }
        }
        self.them_mau(khung.vao_vung(ApTrang::TatCa), muc);
        true
    }

    /// Ghi `mau` (phạm vi trang do `muc` quyết định) vào bộ vùng; khung giữ thay khung cùng mức đã có. Đã kiểm hợp lệ.
    fn them_mau(&mut self, mau: Vung, muc: &Muc) {
        let loai = mau.loai;
        let tao = |ap_trang: ApTrang| Vung { ap_trang, ..mau.clone() };
        self.ghi_buoc();
        match muc {
            Muc::Chung(ap) => {
                if loai == LoaiVung::Giu {
                    self.tm.vung.retain(|z| !(z.loai == LoaiVung::Giu && z.ap_trang == *ap));
                }
                self.tm.vung.push(tao(*ap));
                self.chon = vec![(false, self.tm.vung.len() - 1)];
                self.da_doi(false);
            }
            Muc::Rieng(ds) => {
                if loai == LoaiVung::Giu {
                    self.vf.vung.retain(|z| !(z.loai == LoaiVung::Giu && matches!(z.ap_trang, ApTrang::MotTrang(t) if ds.contains(&t))));
                }
                let dau = self.vf.vung.len();
                self.vf.vung.extend(ds.iter().map(|&t| tao(ApTrang::MotTrang(t))));
                self.chon = (dau..self.vf.vung.len()).map(|i| (true, i)).collect();
                self.da_doi(true);
            }
        }
    }

    /// Đặt xoay / nghiêng (`gia_tri`) theo mức `muc`. Mức chung: 1 mục theo kiểu trang (Mọi trang về 0 = bỏ mục);
    /// Trang chọn: 1 mục cho mỗi trang. `ghi_lich_su = false` khi đang kéo thanh (bước hoàn tác đã ghi lúc bắt đầu
    /// kéo). Trả `true` khi có đổi.
    pub fn dat_thao_tac(&mut self, loai: LoaiThaoTac, muc: &Muc, gia_tri: i16, ghi_lich_su: bool) -> bool {
        if self.da_ghi_de {
            return false;
        }
        // `ke_thua` = giá trị mức này có khi không có mục: đặt đúng giá trị đó thì bỏ mục (Mọi trang về 0, Lẻ / Chẵn
        // về giá trị của Mọi trang, Trang chọn về giá trị chung); đặt 0 khi mức dưới khác 0 vẫn là mục "giữ nguyên".
        let dat = |ds: &mut Vec<ThaoTac>, ap_trang: ApTrang, ke_thua: i16| {
            let tim = ds.iter().position(|t| t.loai == loai && t.ap_trang == ap_trang);
            match (tim, gia_tri != ke_thua) {
                (Some(i), true) => ds[i].gia_tri = gia_tri,
                (Some(i), false) => {
                    ds.remove(i);
                }
                (None, true) => ds.push(ThaoTac { loai, ap_trang, gia_tri }),
                (None, false) => {}
            }
        };
        let (mut tt_chung, mut tt_rieng) = (self.tm.thao_tac.clone(), self.vf.thao_tac.clone());
        match muc {
            Muc::Chung(ap) => dat(&mut tt_chung, *ap, gia_tri_ke_thua(loai, &self.tm.thao_tac, *ap)),
            Muc::Rieng(ds) => {
                if ds.is_empty() || self.id_file.is_none() {
                    return false;
                }
                for &t in ds {
                    dat(&mut tt_rieng, ApTrang::MotTrang(t), gia_tri_ke_thua(loai, &self.tm.thao_tac, ApTrang::MotTrang(t)));
                }
            }
        }
        let (doi_chung, doi_rieng) = (tt_chung != self.tm.thao_tac, tt_rieng != self.vf.thao_tac);
        if !doi_chung && !doi_rieng {
            return false;
        }
        if ghi_lich_su {
            self.ghi_buoc();
        }
        self.tm.thao_tac = tt_chung;
        self.vf.thao_tac = tt_rieng;
        if doi_chung {
            self.da_doi(false);
        }
        if doi_rieng {
            self.da_doi(true);
        }
        true
    }

    /// Giá trị hiện có của thao tác `loai` ở mức `muc`, làm gốc để cộng thêm: mức chung lấy giá trị của đúng mức đó (mục
    /// của Mọi / Lẻ / Chẵn, không có thì thừa hưởng mức thấp hơn), không lấy góc đang thắng ở trang đang xem — trang
    /// ấy có thể do Trang chọn hay mức khác quyết định. Trang chọn lấy góc đang áp ở `trang_xem`.
    pub fn gia_tri_hien(&self, loai: LoaiThaoTac, muc: &Muc, trang_xem: u32) -> i16 {
        match muc {
            Muc::Chung(ap) => gia_tri_muc(loai, &self.tm.thao_tac, &self.tm.thao_tac, *ap),
            Muc::Rieng(_) => {
                let b = self.bien_doi(trang_xem);
                match loai {
                    LoaiThaoTac::Xoay => b.xoay as i16,
                    LoaiThaoTac::Nghieng => b.nghieng,
                }
            }
        }
    }

    /// Xoay thêm `delta` độ (±90, 180) so với giá trị hiện có của mức `muc` (xem `gia_tri_hien`), đặt cho mọi trang
    /// của mức đó.
    pub fn xoay(&mut self, muc: &Muc, trang_xem: u32, delta: i16) -> bool {
        let moi = (self.gia_tri_hien(LoaiThaoTac::Xoay, muc, trang_xem) + delta).rem_euclid(360);
        self.dat_thao_tac(LoaiThaoTac::Xoay, muc, moi, true)
    }

    /// Nghiêng thêm `buoc` (0,1°) so với giá trị hiện có của mức `muc`.
    pub fn nghieng_them(&mut self, muc: &Muc, trang_xem: u32, buoc: i16, ghi_lich_su: bool) -> bool {
        let g = self.gia_tri_hien(LoaiThaoTac::Nghieng, muc, trang_xem);
        self.dat_nghieng(muc, g + buoc, ghi_lich_su)
    }

    /// Đặt góc nghiêng (đơn vị 0,1°) theo mức `muc`; tay thắng giá trị đo tự động nên ghi thẳng tổng số.
    pub fn dat_nghieng(&mut self, muc: &Muc, gia_tri: i16, ghi_lich_su: bool) -> bool {
        use crate::chuc_nang::xoa_ghim::core::thao_tac::NGHIENG_TOI_DA;
        self.dat_thao_tac(LoaiThaoTac::Nghieng, muc, gia_tri.clamp(-NGHIENG_TOI_DA, NGHIENG_TOI_DA), ghi_lich_su)
    }

    /// Đưa nghiêng về 0 ở mức `muc` (phím 0, ↺ 0°, bấm đúp thanh).
    pub fn nghieng_ve_0(&mut self, muc: &Muc) -> bool {
        self.dat_nghieng(muc, 0, true)
    }

    /// Vùng chính đang chọn (phần tử chọn sau cùng).
    pub fn chinh(&self) -> Option<ChonVung> {
        self.chon.last().copied()
    }

    pub fn lay(&self, (rieng, i): ChonVung) -> Option<&Vung> {
        if rieng { self.vf.vung.get(i) } else { self.tm.vung.get(i) }
    }

    pub fn lay_mut(&mut self, (rieng, i): ChonVung) -> Option<&mut Vung> {
        if rieng { self.vf.vung.get_mut(i) } else { self.tm.vung.get_mut(i) }
    }

    pub fn vung_chon(&self) -> Option<&Vung> {
        self.lay(self.chinh()?)
    }

    pub fn dang_chon(&self, c: ChonVung) -> bool {
        self.chon.contains(&c)
    }

    pub fn chon_mot(&mut self, c: Option<ChonVung>) {
        self.chon = c.into_iter().collect();
    }

    /// Shift + bấm: thêm / bỏ khỏi nhóm chọn.
    pub fn chon_dao(&mut self, c: ChonVung) {
        if let Some(i) = self.chon.iter().position(|x| *x == c) {
            self.chon.remove(i);
        } else {
            self.chon.push(c);
        }
    }

    pub fn chon_them(&mut self, ds: impl IntoIterator<Item = ChonVung>) {
        for c in ds {
            if !self.chon.contains(&c) {
                self.chon.push(c);
            }
        }
    }

    /// Mọi vùng (chung + riêng).
    pub fn tat_ca(&self) -> Vec<ChonVung> {
        (0..self.tm.vung.len()).map(|i| (false, i)).chain((0..self.vf.vung.len()).map(|i| (true, i))).collect()
    }

    /// Vùng đang chọn đã sửa (ngưỡng, loại…).
    pub fn sua_chon(&mut self) {
        for (rieng, _) in self.chon.clone() {
            self.da_doi(rieng);
        }
    }

    /// Đánh dấu vùng `c` đã đổi (phần chung hoặc riêng) sau khi sửa trực tiếp.
    pub fn sua_vung(&mut self, (rieng, _): ChonVung) {
        self.da_doi(rieng);
    }

    /// Xoá các vùng `ds` (chỉ số giảm dần từng danh sách để không lệch). Trả số vùng đã xoá.
    pub fn xoa(&mut self, ds: &[ChonVung]) -> usize {
        if ds.is_empty() {
            return 0;
        }
        self.ghi_buoc();
        let mut n = 0;
        for rieng in [false, true] {
            let mut cs: Vec<usize> = ds.iter().filter(|c| c.0 == rieng).map(|c| c.1).collect();
            cs.sort_unstable_by(|a, b| b.cmp(a));
            cs.dedup();
            let list = if rieng { &mut self.vf.vung } else { &mut self.tm.vung };
            let truoc = list.len();
            for i in cs {
                if i < list.len() {
                    list.remove(i);
                }
            }
            if list.len() != truoc {
                n += truoc - list.len();
                self.da_doi(rieng);
            }
        }
        self.chon.clear();
        n
    }

    /// Vùng vẽ Tùy biến của Xóa ghim trong `ds` (bỏ góc / mép có sẵn, bỏ khung giữ của Crop).
    pub fn chi_vung_ve(&self, ds: &[ChonVung]) -> Vec<ChonVung> {
        self.chi_vung_ve_cua(ds, CongCu::XoaGhim)
    }

    /// Vùng vẽ trong `ds` của công cụ `cong_cu`: Xóa ghim = vùng xoá / bảo vệ / vô đối vẽ tay, Crop = khung giữ.
    pub fn chi_vung_ve_cua(&self, ds: &[ChonVung], cong_cu: CongCu) -> Vec<ChonVung> {
        ds.iter().copied().filter(|c| self.lay(*c).is_some_and(|z| z.vi_tri == ViTri::Tay && hien_trong(cong_cu, z))).collect()
    }

    /// Mọi vùng vẽ của công cụ `cong_cu` (chung + riêng).
    pub fn moi_vung_ve_cua(&self, cong_cu: CongCu) -> Vec<ChonVung> {
        self.chi_vung_ve_cua(&self.tat_ca(), cong_cu)
    }

    /// Mọi vùng thuộc công cụ `cong_cu` (vẽ tay, cạnh, góc; chung + riêng): xoá hết = như chưa vẽ gì ở công cụ đó.
    pub fn moi_vung_cua(&self, cong_cu: CongCu) -> Vec<ChonVung> {
        self.tat_ca().into_iter().filter(|c| self.lay(*c).is_some_and(|z| hien_trong(cong_cu, z))).collect()
    }

    /// Đổi Xoá ↔ Bảo vệ (Vô đối → Bảo vệ).
    pub fn doi_loai(&mut self, c: ChonVung) {
        self.ghi_buoc();
        if let Some(z) = self.lay_mut(c) {
            z.loai = if z.loai == LoaiVung::BaoVe { LoaiVung::Xoa } else { LoaiVung::BaoVe };
        }
        self.da_doi(c.0);
    }

    /// Nhân bản vùng (bản sao là vùng vẽ, lệch 3% trang, cùng danh sách); chọn bản sao.
    pub fn nhan_ban(&mut self, c: ChonVung, (w, h): (i64, i64), dpi: f64) -> bool {
        let Some(z) = self.lay(c).cloned() else { return false };
        // Vùng có sẵn: đổi sang toạ độ tỉ lệ theo khung đang thấy
        let (x, y, rong, cao) = match z.khung_xoa(w, h, dpi) {
            Some(k) if z.vi_tri != ViTri::Tay => (k.x1 as f64 / w as f64, k.y1 as f64 / h as f64, k.rong() as f64 / w as f64, k.cao() as f64 / h as f64),
            _ => (z.x, z.y, z.rong, z.cao),
        };
        let (x, y) = ((x + 0.03).min(1.0 - rong).max(0.0), (y + 0.03).min(1.0 - cao).max(0.0));
        let moi = Vung { vi_tri: ViTri::Tay, x, y, rong, cao, rong_px: 0, cao_px: 0, ..z };
        // Bản sao ở cùng danh sách với bản gốc: vùng chung (Mọi / Lẻ / Chẵn) thành vùng chung, vùng riêng (Trang chọn)
        // thành vùng riêng — vùng riêng luôn là Trang chọn
        let rieng = c.0;
        if rieng && self.id_file.is_none() {
            return false;
        }
        self.ghi_buoc();
        let ds = if rieng { &mut self.vf.vung } else { &mut self.tm.vung };
        ds.push(moi);
        self.chon = vec![(rieng, ds.len() - 1)];
        self.da_doi(rieng);
        true
    }

    /// Đổi phạm vi trang của vùng; `vo_doi` = vùng xoá thành vô đối (chỉ vùng vẽ xoá). Đổi giữa mức chung (Mọi / Lẻ /
    /// Chẵn) và mức riêng (1 trang) thì vùng chuyển sang danh sách tương ứng (cần PDF cho mức riêng).
    pub fn doi_ap_trang(&mut self, c: ChonVung, ap: ApTrang, vo_doi: bool) -> bool {
        let Some(z) = self.lay(c) else { return false };
        let la_ve = z.vi_tri == ViTri::Tay;
        let loai_moi = match z.loai {
            LoaiVung::Xoa | LoaiVung::VoDoi if la_ve => if vo_doi { LoaiVung::VoDoi } else { LoaiVung::Xoa },
            l => l,
        };
        if z.ap_trang == ap && z.loai == loai_moi {
            return false;
        }
        let rieng_moi = matches!(ap, ApTrang::MotTrang(_));
        if rieng_moi != c.0 && rieng_moi && self.id_file.is_none() {
            return false;
        }
        self.ghi_buoc();
        if rieng_moi == c.0 {
            if let Some(z) = self.lay_mut(c) {
                z.ap_trang = ap;
                z.loai = loai_moi;
            }
            self.da_doi(c.0);
            return true;
        }
        // Chuyển sang danh sách kia, giữ thứ tự cuối
        let goc = if c.0 { &mut self.vf.vung } else { &mut self.tm.vung };
        let mut z = goc.remove(c.1);
        z.ap_trang = ap;
        z.loai = loai_moi;
        let dich = if rieng_moi { &mut self.vf.vung } else { &mut self.tm.vung };
        dich.push(z);
        self.chon = vec![(rieng_moi, dich.len() - 1)];
        self.da_doi(true);
        self.da_doi(false);
        true
    }

    /// Vùng ở điểm (toạ độ điểm ảnh trên ảnh trang `w × h` vẽ ở `dpi`) của trang `trang`; vùng riêng / vẽ sau ưu tiên.
    pub fn tim(&self, trang: u32, (px, py): (i64, i64), (w, h): (i64, i64), dpi: f64) -> Option<ChonVung> {
        let trong = |z: &Vung| z.ap_trang.ap_dung(trang) && z.khung_xoa(w, h, dpi).is_some_and(|k: Hcn| px >= k.x1 && px < k.x2 && py >= k.y1 && py < k.y2);
        if let Some(i) = self.vf.vung.iter().rposition(trong) {
            return Some((true, i));
        }
        self.tm.vung.iter().rposition(trong).map(|i| (false, i))
    }

    /// Vùng áp cho trang `trang` có khung (điểm ảnh) cắt `hcn` (`cat = true`, Crossing) hoặc nằm trọn trong (`false`,
    /// Window).
    pub fn quet(&self, trang: u32, hcn: Hcn, cat: bool, (w, h): (i64, i64), dpi: f64) -> Vec<ChonVung> {
        self.tat_ca()
            .into_iter()
            .filter(|c| {
                let Some(z) = self.lay(*c) else { return false };
                if !z.ap_trang.ap_dung(trang) {
                    return false;
                }
                let Some(k) = z.khung_xoa(w, h, dpi) else { return false };
                if cat {
                    k.x1 < hcn.x2 && k.x2 > hcn.x1 && k.y1 < hcn.y2 && k.y2 > hcn.y1
                } else {
                    k.x1 >= hcn.x1 && k.y1 >= hcn.y1 && k.x2 <= hcn.x2 && k.y2 <= hcn.y2
                }
            })
            .collect()
    }

    /// Số vùng chung / riêng (bộ đếm).
    pub fn dem(&self) -> (usize, usize) {
        (self.tm.vung.len(), self.vf.vung.len())
    }
}

/// Phần của vùng đang kéo: thân (di chuyển) hoặc các cạnh (đổi cỡ).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Canh {
    pub trai: bool,
    pub tren: bool,
    pub phai: bool,
    pub duoi: bool,
}

impl Canh {
    pub fn than(&self) -> bool {
        !(self.trai || self.tren || self.phai || self.duoi)
    }
}

/// Cạnh kéo được của vùng: vùng vẽ — mọi cạnh + thân; góc / cạnh có sẵn — chỉ cạnh phía trong trang (đổi kích thước,
/// vị trí bám mép).
pub fn canh_keo_duoc(v: ViTri) -> Canh {
    let c = |trai, tren, phai, duoi| Canh { trai, tren, phai, duoi };
    match v {
        ViTri::Tay => c(true, true, true, true),
        ViTri::GocTrenTrai => c(false, false, true, true),
        ViTri::GocTrenPhai => c(true, false, false, true),
        ViTri::GocDuoiTrai => c(false, true, true, false),
        ViTri::GocDuoiPhai => c(true, true, false, false),
        ViTri::CanhTrai => c(false, false, true, false),
        ViTri::CanhPhai => c(true, false, false, false),
        ViTri::CanhTren => c(false, false, false, true),
        ViTri::CanhDuoi => c(false, true, false, false),
    }
}

/// Vùng sau khi kéo `canh` của `goc` một đoạn `(dx, dy)` điểm ảnh trên ảnh trang `w × h` vẽ ở `dpi`.
/// Vùng vẽ: đổi tỉ lệ, giữ trong trang, cỡ tối thiểu; có sẵn: đổi kích thước điểm ảnh @120 dpi (tối thiểu 5).
pub fn keo_vung(goc: &Vung, canh: Canh, (dx, dy): (f64, f64), (w, h): (f64, f64), dpi: f64) -> Vung {
    let mut v = goc.clone();
    if goc.vi_tri == ViTri::Tay {
        let (fx, fy) = (dx / w, dy / h);
        let min = VE_TOI_THIEU;
        if canh.than() {
            v.x = (goc.x + fx).clamp(0.0, 1.0 - goc.rong);
            v.y = (goc.y + fy).clamp(0.0, 1.0 - goc.cao);
            return v;
        }
        let (mut x1, mut y1, mut x2, mut y2) = (goc.x, goc.y, goc.x + goc.rong, goc.y + goc.cao);
        if canh.trai {
            x1 = (x1 + fx).clamp(0.0, x2 - min);
        }
        if canh.phai {
            x2 = (x2 + fx).clamp(x1 + min, 1.0);
        }
        if canh.tren {
            y1 = (y1 + fy).clamp(0.0, y2 - min);
        }
        if canh.duoi {
            y2 = (y2 + fy).clamp(y1 + min, 1.0);
        }
        (v.x, v.y, v.rong, v.cao) = (x1, y1, x2 - x1, y2 - y1);
        return v;
    }
    let doi = |px: u32, d: f64| ((px as f64 + d * crate::chuc_nang::xoa_ghim::core::vung::DPI_GOC / dpi).round().clamp(5.0, 10_000.0)) as u32;
    let duoc = canh_keo_duoc(goc.vi_tri);
    if canh.phai && duoc.phai {
        v.rong_px = doi(goc.rong_px, dx);
    }
    if canh.trai && duoc.trai {
        v.rong_px = doi(goc.rong_px, -dx);
    }
    if canh.duoi && duoc.duoi {
        v.cao_px = doi(goc.cao_px, dy);
    }
    if canh.tren && duoc.tren {
        v.cao_px = doi(goc.cao_px, -dy);
    }
    v
}

/// Độ sâu tối thiểu của dải cắt khi kéo cạnh tự do (tỉ lệ cạnh trang): dải không biến mất, bỏ dải bằng nút mép.
pub const DAI_CAT_TOI_THIEU: f64 = 0.005;

/// Chiều (±1) mà độ sâu của dải cắt `v` tăng khi con trỏ dời theo trục `(x, y)` của trang gốc: dải phải / dưới sâu
/// thêm khi cạnh tự do (phía trong) dời về trái / lên; dải trái / trên thì ngược lại. `None` nếu không phải dải mép.
pub fn huong_sau_dai_cat(v: ViTri) -> Option<(f64, f64)> {
    match v {
        ViTri::CanhTrai => Some((1.0, 0.0)),
        ViTri::CanhPhai => Some((-1.0, 0.0)),
        ViTri::CanhTren => Some((0.0, 1.0)),
        ViTri::CanhDuoi => Some((0.0, -1.0)),
        _ => None,
    }
}

/// Dải cắt sau khi kéo cạnh tự do (phía trong trang) của `goc` một đoạn `(dx, dy)` tỉ lệ trang gốc. Chỉ đổi độ sâu
/// (`rong` với dải trái / phải, `cao` với dải trên / dưới); vị trí bám mép và chiều dài dọc mép giữ nguyên. Độ sâu kẹp
/// trong [`DAI_CAT_TOI_THIEU`, `1 − KHUNG_TOI_THIEU − doi_dien`], `doi_dien` = độ sâu dải mép đối diện.
pub fn keo_dai_cat(goc: &Vung, (dx, dy): (f64, f64), doi_dien: f64) -> Vung {
    let mut v = goc.clone();
    let Some((hx, hy)) = huong_sau_dai_cat(goc.vi_tri) else { return v };
    let toi_da = (1.0 - KHUNG_TOI_THIEU - doi_dien).max(DAI_CAT_TOI_THIEU);
    let them = dx * hx + dy * hy;
    if hx != 0.0 {
        v.rong = (goc.rong + them).clamp(DAI_CAT_TOI_THIEU, toi_da);
    } else {
        v.cao = (goc.cao + them).clamp(DAI_CAT_TOI_THIEU, toi_da);
    }
    v
}

fn thu_tu(v: ViTri) -> usize {
    ViTri::CO_SAN.iter().position(|x| *x == v).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAT_CA: Muc = Muc::Chung(ApTrang::TatCa);

    fn bo() -> BoVung {
        let mut b = BoVung::moi(ThuMuc { vung: vec![co_san(ViTri::GocTrenTrai), co_san(ViTri::GocTrenPhai)], ..Default::default() });
        b.doi_file(Some((1, 1)), VungFile::default());
        b
    }

    fn rieng(ds: &[u32]) -> Muc {
        Muc::Rieng(ds.to_vec())
    }

    #[test]
    fn bat_tat_co_san_giu_thu_tu_va_hoan_tac() {
        let mut b = bo();
        assert!(b.bat_tat(ViTri::CanhTrai, false, &TAT_CA, 0));
        assert!(b.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &TAT_CA));
        assert!(b.bat_tat(ViTri::GocDuoiTrai, false, &TAT_CA, 0));
        let thu: Vec<ViTri> = b.tm.vung.iter().map(|z| z.vi_tri).collect();
        assert_eq!(thu, vec![ViTri::GocTrenTrai, ViTri::GocTrenPhai, ViTri::GocDuoiTrai, ViTri::CanhTrai, ViTri::Tay], "có sẵn theo thứ tự góc → cạnh, vùng vẽ sau");
        assert!(!b.bat_tat(ViTri::GocTrenTrai, false, &TAT_CA, 0));
        assert!(b.doi_chung);
        for _ in 0..4 {
            assert!(b.hoan_tac());
        }
        assert_eq!(b.tm.vung.len(), 2);
        assert!(!b.hoan_tac());
    }

    #[test]
    fn bat_tat_chung_ke_ca_khi_chua_co_pdf() {
        let mut b = BoVung::moi(ThuMuc::default());
        assert!(b.bat_tat(ViTri::CanhTren, false, &TAT_CA, 0), "mọi trang → vùng chung, không cần id file");
        assert!(!b.bat_tat(ViTri::CanhTren, false, &rieng(&[0]), 0), "Trang chọn cần PDF");
        assert!(b.vf.vung.is_empty());
    }

    #[test]
    fn mat_theo_pham_vi_le_chan_cung_ton_tai() {
        let mut b = bo();
        assert!(b.bat_tat(ViTri::CanhTrai, false, &Muc::Chung(ApTrang::Le), 0));
        assert!(b.bat_tat(ViTri::CanhTrai, false, &Muc::Chung(ApTrang::Chan), 1));
        assert!(b.co_vung(ViTri::CanhTrai, false, 0) && b.co_vung(ViTri::CanhTrai, false, 1));
        // Bấm ở trang chẵn khi nút đang sáng → bỏ mục áp trang đó (mục Chẵn), mục Lẻ còn
        assert!(!b.bat_tat(ViTri::CanhTrai, false, &Muc::Chung(ApTrang::Chan), 1));
        assert!(b.co_vung(ViTri::CanhTrai, false, 0) && !b.co_vung(ViTri::CanhTrai, false, 1));
    }

    #[test]
    fn trang_chon_nhieu_trang_moi_trang_mot_vung_va_bo_dung_trang_chon() {
        let mut b = bo();
        let ds = [1u32, 4, 5];
        assert!(b.bat_tat(ViTri::CanhTren, true, &rieng(&ds), 4));
        assert_eq!(b.vf.vung.len(), 3);
        assert!(b.vf.vung.iter().all(|z| z.loai == LoaiVung::Cat && z.vi_tri == ViTri::CanhTren));
        assert_eq!(b.vf.vung.iter().map(|z| z.ap_trang).collect::<Vec<_>>(), vec![ApTrang::MotTrang(1), ApTrang::MotTrang(4), ApTrang::MotTrang(5)]);
        assert!(b.tm.vung.iter().all(|z| !z.loai.la_cat()), "không vào vùng chung");
        assert_eq!(b.chon.len(), 3, "chọn các vùng vừa tạo");
        // Bật mép lần 2 trên 2 trong 3 trang → có ở cả 2 → bỏ đúng 2 trang đó, trang 1 còn
        assert!(!b.bat_tat(ViTri::CanhTren, true, &rieng(&[4, 5]), 4));
        assert_eq!(b.vf.vung.iter().map(|z| z.ap_trang).collect::<Vec<_>>(), vec![ApTrang::MotTrang(1)]);
        assert!(b.hoan_tac());
        assert_eq!(b.vf.vung.len(), 3);
    }

    #[test]
    fn mep_cat_ba_phan_tram_chi_khi_bat_va_khung_theo_muc() {
        let mut b = bo();
        assert!(b.bien_doi(0).khung.is_none(), "mặc định không cắt");
        assert!(b.bat_tat(ViTri::CanhTrai, true, &TAT_CA, 0));
        let k = b.bien_doi(3).khung.expect("có dải cắt");
        assert!((k.x - 0.03).abs() < 1e-9 && (k.rong - 0.97).abs() < 1e-9);
        // Mép cắt không lẫn vào nhóm xoá: nút xoá cùng vị trí vẫn tắt
        assert!(!b.co_vung(ViTri::CanhTrai, false, 0) && b.co_vung(ViTri::CanhTrai, true, 0));
    }

    #[test]
    fn khung_giu_thay_khung_cung_muc_va_trang_chon_thang_chung() {
        let mut b = bo();
        assert!(b.them_ve((0.1, 0.1, 0.5, 0.5), LoaiVung::Giu, &TAT_CA));
        assert!(b.them_ve((0.2, 0.2, 0.4, 0.4), LoaiVung::Giu, &TAT_CA));
        assert_eq!(b.tm.vung.iter().filter(|z| z.loai == LoaiVung::Giu).count(), 1, "1 khung / mức: vẽ lại thay khung cũ");
        assert!(b.them_ve((0.3, 0.3, 0.3, 0.3), LoaiVung::Giu, &rieng(&[2, 3])));
        assert_eq!(b.vf.vung.len(), 2, "mỗi trang chọn 1 khung");
        assert!(b.them_ve((0.35, 0.35, 0.3, 0.3), LoaiVung::Giu, &rieng(&[3])));
        assert_eq!(b.vf.vung.len(), 2, "thay khung trang 3");
        assert_eq!(b.bien_doi(3).khung.unwrap().x, 0.35, "Trang chọn thắng chung");
        assert_eq!(b.bien_doi(0).khung.unwrap().x, 0.2);
        assert_eq!(b.chon.len(), 1);
    }

    #[test]
    fn xoay_chung_hai_lan_thanh_mot_muc_180_va_hoan_tac() {
        let mut b = bo();
        assert!(b.xoay(&TAT_CA, 0, 90));
        assert!(b.xoay(&TAT_CA, 0, 90));
        assert_eq!(b.tm.thao_tac, vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 180 }], "1 mục chung 180°");
        assert!(b.xoay(&TAT_CA, 0, -90));
        assert_eq!(b.bien_doi(7).xoay, 90);
        assert!(b.xoay(&TAT_CA, 0, 270) && b.tm.thao_tac.is_empty(), "về 0 → bỏ mục Mọi trang");
        assert!(b.hoan_tac());
        assert_eq!(b.bien_doi(0).xoay, 90, "hoàn tác lấy lại cả thao tác");
        assert!(b.doi_chung);
    }

    #[test]
    fn xoay_trang_chon_moi_trang_mot_muc_rieng_va_shift_r_180() {
        let mut b = bo();
        assert!(b.xoay(&rieng(&[2, 5]), 2, 90));
        assert_eq!(b.vf.thao_tac.len(), 2);
        assert!(b.tm.thao_tac.is_empty());
        assert_eq!((b.bien_doi(2).xoay, b.bien_doi(5).xoay, b.bien_doi(3).xoay), (90, 90, 0));
        assert!(b.xoay(&rieng(&[2, 5]), 2, 180));
        assert_eq!((b.bien_doi(2).xoay, b.bien_doi(5).xoay), (270, 270), "góc mới = góc ở trang đang xem + 180");
        assert_eq!(b.vf.thao_tac.len(), 2, "thay mục cùng loại + cùng trang");
        // Trang chọn thắng mức chung
        assert!(b.xoay(&TAT_CA, 0, 90));
        assert_eq!((b.bien_doi(0).xoay, b.bien_doi(2).xoay), (90, 270));
        // Chưa có PDF → không có mức riêng
        b.doi_file(None, VungFile::default());
        assert!(!b.xoay(&rieng(&[1]), 1, 90));
    }

    #[test]
    fn nghieng_dat_kep_ve_0_va_keo_thanh_chi_ghi_mot_buoc() {
        let mut b = bo();
        assert!(b.dat_nghieng(&TAT_CA, 12, true));
        assert_eq!(b.bien_doi(0).nghieng, 12);
        // Kéo thanh: bước hoàn tác ghi 1 lần lúc bắt đầu, các lần sau không ghi
        for g in [20, 31, 8] {
            assert!(b.dat_nghieng(&TAT_CA, g, g == 20));
        }
        assert_eq!(b.bien_doi(0).nghieng, 8);
        assert!(b.hoan_tac());
        assert_eq!(b.bien_doi(0).nghieng, 12, "cả lượt kéo là 1 bước");
        assert!(b.dat_nghieng(&TAT_CA, 9999, true));
        assert_eq!(b.bien_doi(0).nghieng, 450, "kẹp ±45°");
        assert!(b.dat_nghieng(&rieng(&[1]), -37, true));
        assert_eq!((b.bien_doi(1).nghieng, b.bien_doi(0).nghieng), (-37, 450));
        assert!(b.nghieng_ve_0(&rieng(&[1])));
        assert_eq!(b.bien_doi(1).nghieng, 0, "Trang chọn về 0 thắng mức chung");
        assert!(b.nghieng_ve_0(&TAT_CA));
        assert!(!b.nghieng_ve_0(&TAT_CA), "đã 0 thì không đổi, không ghi bước");
    }

    #[test]
    fn hai_tram_trang_bon_mep_tam_trang_vung_tao_luu_hoan_tac_duoc() {
        let mut b = bo();
        let tat: Vec<u32> = (0..200).collect();
        for v in [ViTri::CanhTrai, ViTri::CanhPhai, ViTri::CanhTren, ViTri::CanhDuoi] {
            assert!(b.bat_tat(v, true, &Muc::Rieng(tat.clone()), 0));
        }
        assert_eq!(b.vf.vung.len(), 800);
        assert!(b.bien_doi(199).khung.is_some());
        assert!(b.hoan_tac());
        assert_eq!(b.vf.vung.len(), 600);
    }

    #[test]
    fn ve_theo_muc_chon_xoa_va_tim() {
        let mut b = bo();
        assert!(b.them_ve((0.5, 0.5, 0.2, 0.1), LoaiVung::BaoVe, &rieng(&[3])));
        assert_eq!(b.vf.vung[0].ap_trang, ApTrang::MotTrang(3), "riêng trang");
        assert_eq!(b.chon, vec![(true, 0)]);
        assert!(b.them_ve((0.0, 0.9, 0.3, 0.1), LoaiVung::VoDoi, &rieng(&[1, 2])));
        assert_eq!(b.vf.vung.len(), 3, "mỗi trang chọn 1 vùng");
        assert!(b.them_ve((0.6, 0.0, 0.2, 0.2), LoaiVung::Xoa, &Muc::Chung(ApTrang::Le)));
        assert_eq!(b.tm.vung.last().unwrap().ap_trang, ApTrang::Le);
        assert!(!b.them_ve((0.1, 0.1, 0.001, 0.2), LoaiVung::Xoa, &TAT_CA), "quá nhỏ");
        assert_eq!(b.vung().len(), 6, "chung rồi riêng");
        // Tìm theo điểm: trang 3 ở giữa vùng bảo vệ; trang 2 không có vùng riêng trang đó
        assert_eq!(b.tim(3, (600, 550), (1000, 1000), 120.0), Some((true, 0)));
        assert_eq!(b.tim(2, (600, 550), (1000, 1000), 120.0), None);
        assert_eq!(b.tim(0, (5, 5), (1000, 1000), 120.0), Some((false, 0)), "góc có sẵn");
        b.chon = vec![(true, 0)];
        assert_eq!(b.xoa(&b.chon.clone()), 1);
        assert_eq!(b.vf.vung.len(), 2);
        assert!(b.doi_rieng);
        assert!(b.hoan_tac());
        assert_eq!(b.vf.vung.len(), 3);
        assert_eq!(b.xoa(&b.moi_vung_ve_cua(CongCu::XoaGhim)), 4);
        assert!(b.vf.vung.is_empty());
    }

    #[test]
    fn chi_vung_ve_tach_theo_cong_cu() {
        let mut b = bo();
        assert!(b.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &TAT_CA));
        assert!(b.them_ve((0.4, 0.4, 0.3, 0.3), LoaiVung::Giu, &TAT_CA));
        assert_eq!(b.moi_vung_ve_cua(CongCu::XoaGhim).len(), 1);
        assert_eq!(b.moi_vung_ve_cua(CongCu::Crop).len(), 1);
                assert!(hien_trong(CongCu::Crop, &co_san_cat(ViTri::CanhTrai)) && !hien_trong(CongCu::XoaGhim, &co_san_cat(ViTri::CanhTrai)));
        assert_eq!(CongCu::XoaGhim.doi(), CongCu::Crop);
    }

    #[test]
    fn chon_nhieu_quet_xoa_vung_ve_giu_goc_canh() {
        let mut b = bo();
        assert!(b.them_ve((0.4, 0.4, 0.1, 0.1), LoaiVung::Xoa, &rieng(&[0])));
        assert!(b.them_ve((0.6, 0.6, 0.1, 0.1), LoaiVung::BaoVe, &rieng(&[0])));
        // Window bao trọn 2 vùng vẽ; Crossing chạm 1
        let w = b.quet(0, Hcn { x1: 350, y1: 350, x2: 800, y2: 800 }, false, (1000, 1000), 120.0);
        assert_eq!(w, vec![(true, 0), (true, 1)]);
        let c = b.quet(0, Hcn { x1: 450, y1: 450, x2: 460, y2: 460 }, true, (1000, 1000), 120.0);
        assert_eq!(c, vec![(true, 0)]);
        b.chon = b.tat_ca();
        let ve = b.chi_vung_ve(&b.chon.clone());
        assert_eq!(ve.len(), 2, "góc có sẵn không tính");
        assert_eq!(b.xoa(&ve), 2);
        assert_eq!(b.tm.vung.len(), 2, "góc giữ nguyên");
        assert!(b.hoan_tac());
        assert_eq!(b.vf.vung.len(), 2);
        b.chon_dao((true, 1));
        b.chon_dao((true, 0));
        b.chon_dao((true, 1));
        assert_eq!(b.chon, vec![(true, 0)]);
    }

    #[test]
    fn doi_loai_pham_vi_vo_doi_nhan_ban_va_chuyen_chung_rieng() {
        let mut b = bo();
        assert!(b.them_ve((0.4, 0.4, 0.1, 0.1), LoaiVung::Xoa, &rieng(&[0])));
        assert!(b.doi_ap_trang((true, 0), ApTrang::MotTrang(2), true));
        assert_eq!((b.vf.vung[0].loai, b.vf.vung[0].ap_trang), (LoaiVung::VoDoi, ApTrang::MotTrang(2)));
        // Riêng → chung (Lẻ): vùng đi sang danh sách chung
        assert!(b.doi_ap_trang((true, 0), ApTrang::Le, false));
        assert!(b.vf.vung.is_empty());
        assert_eq!((b.tm.vung.last().unwrap().loai, b.tm.vung.last().unwrap().ap_trang), (LoaiVung::Xoa, ApTrang::Le));
        assert_eq!(b.chon, vec![(false, 2)]);
        // Chung → riêng 1 trang
        assert!(b.doi_ap_trang((false, 2), ApTrang::MotTrang(4), false));
        assert_eq!((b.tm.vung.len(), b.vf.vung.len()), (2, 1));
        assert_eq!(b.chon, vec![(true, 0)]);
        assert!(!b.doi_ap_trang((false, 0), ApTrang::TatCa, true), "góc: không đổi gì");
        // Chưa có PDF: không chuyển sang mức riêng
        b.doi_file(None, VungFile::default());
        assert!(!b.doi_ap_trang((false, 0), ApTrang::MotTrang(1), false));
        b.doi_file(Some((1, 1)), VungFile::default());
        assert!(b.them_ve((0.4, 0.4, 0.1, 0.1), LoaiVung::Xoa, &rieng(&[0])));
        b.doi_loai((true, 0));
        assert_eq!(b.vf.vung[0].loai, LoaiVung::BaoVe);
        assert!(b.nhan_ban((false, 0), (1000, 1000), 120.0), "nhân bản góc → vùng vẽ");
        assert_eq!(b.tm.vung.last().unwrap().vi_tri, ViTri::Tay, "vùng chung nhân bản vẫn là vùng chung (riêng chỉ là Trang chọn)");
        assert_eq!(b.chon, vec![(false, b.tm.vung.len() - 1)]);
    }

    #[test]
    fn keo_than_canh_vung_ve_va_canh_trong_cua_vung_co_san() {
        let tay = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Xoa, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.1, rong: 0.2, cao: 0.2, rong_px: 0, cao_px: 0, muc: 52 };
        let co = (1000.0, 2000.0);
        let than = keo_vung(&tay, Canh::default(), (100.0, 200.0), co, 300.0);
        assert!((than.x - 0.2).abs() < 1e-9 && (than.y - 0.2).abs() < 1e-9 && than.rong == tay.rong);
        let ra_ngoai = keo_vung(&tay, Canh::default(), (5000.0, 0.0), co, 300.0);
        assert!((ra_ngoai.x + ra_ngoai.rong - 1.0).abs() < 1e-9, "không ra khỏi trang");
        let phai_duoi = keo_vung(&tay, Canh { phai: true, duoi: true, ..Default::default() }, (100.0, -1000.0), co, 300.0);
        assert!((phai_duoi.rong - 0.3).abs() < 1e-9 && phai_duoi.cao >= VE_TOI_THIEU - 1e-12 && phai_duoi.y == tay.y);
        // Góc trên phải: kéo cạnh trái sang trái 250 điểm ảnh @300 dpi = +100 @120
        let g = co_san(ViTri::GocTrenPhai);
        let g2 = keo_vung(&g, Canh { trai: true, ..Default::default() }, (-250.0, 0.0), co, 300.0);
        assert_eq!((g2.rong_px, g2.cao_px), (230, 130));
        let g3 = keo_vung(&g, Canh { phai: true, tren: true, ..Default::default() }, (500.0, 500.0), co, 300.0);
        assert_eq!(g3, g, "cạnh bám mép không kéo được");
        let c = keo_vung(&co_san(ViTri::CanhDuoi), Canh { tren: true, ..Default::default() }, (0.0, 10_000.0), co, 300.0);
        assert_eq!(c.cao_px, 5, "tối thiểu 5");
    }

    #[test]
    fn keo_dai_cat_chi_doi_do_sau_va_kep_trong_trang() {
        let phai = co_san_cat(ViTri::CanhPhai);
        let r = keo_dai_cat(&phai, (-0.07, 0.4), 0.0);
        assert!((r.rong - 0.10).abs() < 1e-9, "kéo cạnh trong sang trái = sâu thêm");
        assert_eq!((r.x, r.y, r.cao, r.vi_tri), (phai.x, phai.y, phai.cao, phai.vi_tri), "chiều dọc mép không đổi dù kéo lệch");
        assert!(keo_dai_cat(&phai, (-5.0, 0.0), 0.2).rong <= 0.78 + 1e-9, "chừa khung tối thiểu và dải đối diện");
        assert_eq!(keo_dai_cat(&phai, (5.0, 0.0), 0.0).rong, DAI_CAT_TOI_THIEU);
        let duoi = co_san_cat(ViTri::CanhDuoi);
        assert!((keo_dai_cat(&duoi, (0.3, -0.05), 0.0).cao - 0.08).abs() < 1e-9);
        assert_eq!(keo_dai_cat(&duoi, (0.3, 0.0), 0.0).rong, duoi.rong);
        let tay = Vung { vi_tri: ViTri::Tay, ..duoi.clone() };
        assert_eq!(keo_dai_cat(&tay, (0.5, 0.5), 0.0), tay, "không phải dải mép thì không đổi");
    }

    #[test]
    fn khong_co_pdf_thi_khong_ve_rieng_hoan_tac_file_khac_chi_lay_phan_chung() {
        let mut b = bo();
        assert!(b.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &rieng(&[0])));
        b.bat_tat(ViTri::CanhDuoi, false, &TAT_CA, 0);
        b.doi_file(None, VungFile::default());
        assert!(!b.them_ve((0.1, 0.1, 0.2, 0.2), LoaiVung::Xoa, &rieng(&[0])));
        b.doi_file(Some((2, 2)), VungFile::default());
        assert!(b.hoan_tac(), "bước bật cạnh dưới");
        assert!(!b.tm.vung.iter().any(|z| z.vi_tri == ViTri::CanhDuoi));
        assert!(b.vf.vung.is_empty(), "không đem vùng riêng của PDF trước sang PDF này");
    }

    /// Trang 0, 2 khổ A4 dọc; trang 1 A3 dọc; trang 3 A4 ngang (điểm PDF).
    fn bo_khac_kho() -> BoVung {
        let mut b = bo();
        b.dat_kho_trang(&[(595.0, 842.0), (842.0, 1191.0), (595.0, 842.0), (842.0, 595.0)]);
        b
    }

    fn mm_cua(b: &BoVung, trang: u32) -> (f64, f64, f64, f64) {
        let k = b.bien_doi(trang).khung.expect("có khung");
        let (w, h) = b.kho_goc_mm(trang);
        (k.x * w, k.y * h, k.rong * w, k.cao * h)
    }

    fn gan(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn khung_kho_giay_ra_dung_mm_tren_trang_khac_kho_va_tu_xoay_theo_trang_ngang() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Kho { rong: 150.0, cao: 200.0, lech_x: 0.0, lech_y: 0.0 }, &TAT_CA));
        for t in [0, 1, 2] {
            let (_, _, w, h) = mm_cua(&b, t);
            assert!(gan(w, 150.0) && gan(h, 200.0), "trang {t}: {w}×{h}");
        }
        let (_, _, w, h) = mm_cua(&b, 3);
        assert!(gan(w, 200.0) && gan(h, 150.0), "trang ngang đổi rộng ↔ cao: {w}×{h}");
        assert!(!b.bien_doi(0).khung_kep);
        // Khung lớn hơn trang A4 (A3 dọc) → kẹp và báo
        assert!(b.them_giu(KhungGiu::Kho { rong: 297.0, cao: 420.0, lech_x: 0.0, lech_y: 0.0 }, &TAT_CA));
        assert!(b.bien_doi(0).khung_kep && !b.bien_doi(1).khung_kep);
        let (_, _, w, h) = mm_cua(&b, 0);
        let kho = b.kho_goc_mm(0);
        assert!(gan(w, kho.0) && gan(h, kho.1));
    }

    #[test]
    fn khung_cu_theo_ti_le_van_doc_va_dung_khong_phu_thuoc_kho() {
        let mut b = bo_khac_kho();
        assert!(b.them_ve((0.1, 0.2, 0.5, 0.4), LoaiVung::Giu, &TAT_CA));
        for t in 0..4 {
            let k = b.bien_doi(t).khung.unwrap();
            assert!(gan(k.x, 0.1) && gan(k.y, 0.2) && gan(k.rong, 0.5) && gan(k.cao, 0.4), "trang {t}");
        }
    }

    #[test]
    fn keo_nhom_cung_mm_cho_khung_chung_va_khung_rieng_trong_pham_vi() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }, &TAT_CA));
        assert!(b.them_giu(KhungGiu::Le { trai: 50.0, tren: 10.0, phai: 10.0, duoi: 10.0 }, &rieng(&[1])));
        let goc: Vec<(ChonVung, Vung, u32)> = vec![((false, b.tm.vung.iter().position(|z| z.loai == LoaiVung::Giu).unwrap()), b.tm.vung.iter().find(|z| z.loai == LoaiVung::Giu).unwrap().clone(), 0), ((true, 0), b.vf.vung[0].clone(), 1)];
        // Kéo cạnh trái vào 12 mm: lề trái mọi trang +12 mm, phần lệch giữ nguyên
        assert!(b.dich_giu(&goc, (12.0, 0.0, 0.0, 0.0)));
        let (x0, ..) = mm_cua(&b, 0);
        let (x2, ..) = mm_cua(&b, 2);
        let (x1, _, w1, _) = mm_cua(&b, 1);
        assert!(gan(x0, 32.0) && gan(x2, 32.0), "khung chung: {x0} {x2}");
        assert!(gan(x1, 62.0) && gan(w1, b.kho_goc_mm(1).0 - 62.0 - 10.0), "khung riêng giữ phần lệch: {x1} {w1}");
    }

    #[test]
    fn keo_nhom_dung_ca_nhom_khi_mot_trang_qua_nho() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }, &TAT_CA));
        // Khung riêng ở trang 2 đã hẹp: lề trái 20, phải 175 → rộng 15 mm (≥ 2 % của 210 = 4,2)
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 175.0, duoi: 20.0 }, &rieng(&[2])));
        let chung = b.tm.vung.iter().position(|z| z.loai == LoaiVung::Giu).unwrap();
        let goc = vec![((false, chung), b.tm.vung[chung].clone(), 0), ((true, 0), b.vf.vung[0].clone(), 2)];
        let truoc = (b.tm.vung.clone(), b.vf.vung.clone());
        // Kéo cạnh trái vào 15 mm: trang 2 chỉ còn 0 mm → cả nhóm đứng yên
        assert!(!b.dich_giu(&goc, (15.0, 0.0, 0.0, 0.0)));
        assert_eq!((b.tm.vung.clone(), b.vf.vung.clone()), truoc);
        // Kéo vừa đủ thì chạy
        assert!(b.dich_giu(&goc, (5.0, 0.0, 0.0, 0.0)));
    }

    #[test]
    fn keo_nhom_kep_theo_tung_trang_khi_ra_ngoai_mep() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }, &TAT_CA));
        let chung = b.tm.vung.iter().position(|z| z.loai == LoaiVung::Giu).unwrap();
        let goc = vec![((false, chung), b.tm.vung[chung].clone(), 0)];
        assert!(b.dich_giu(&goc, (-100.0, 0.0, 0.0, 0.0)));
        let (x, ..) = mm_cua(&b, 0);
        assert!(gan(x, 0.0));
    }

    #[test]
    fn keo_trang_chon_tach_khung_rieng_giu_nguyen_khung_chung() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }, &TAT_CA));
        let chung = (false, b.tm.vung.iter().position(|z| z.loai == LoaiVung::Giu).unwrap());
        // Trang chọn 0 và 2 đang dùng khung chung; trang 1 đã có khung riêng
        assert!(b.them_giu(KhungGiu::Le { trai: 5.0, tren: 5.0, phai: 5.0, duoi: 5.0 }, &rieng(&[1])));
        b.ghi_buoc();
        let moi = b.tach_giu_rieng(chung, &[0, 1, 2]);
        assert_eq!(moi.iter().map(|m| m.0).collect::<Vec<_>>(), vec![0, 2], "chỉ trang đang dùng khung chung được tách");
        assert_eq!(b.giu_hieu_luc(0), Some(moi[0].1));
        assert_eq!(b.giu_hieu_luc(1), Some((true, 0)), "khung riêng cũ giữ nguyên");
        let goc: Vec<(ChonVung, Vung, u32)> = moi.iter().map(|&(t, c)| (c, b.lay(c).unwrap().clone(), t)).collect();
        assert!(b.dich_giu(&goc, (10.0, 0.0, 0.0, 0.0)));
        let (x0, ..) = mm_cua(&b, 0);
        assert!(gan(x0, 30.0), "bản riêng đã sửa");
        // Khung chung không đổi
        assert_eq!(b.tm.vung[chung.1], KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }.vao_vung(ApTrang::TatCa));
        assert!(gan(mm_cua(&b, 3).0, 20.0), "trang không chọn vẫn theo khung chung");
        // Tách khung đã là khung riêng: không làm gì
        assert!(b.tach_giu_rieng((true, 0), &[1]).is_empty());
        // Hoàn tác 1 bước gom cả tách + sửa
        assert!(b.hoan_tac());
        assert_eq!(b.vf.vung.iter().filter(|z| z.loai == LoaiVung::Giu).count(), 1);
    }

    #[test]
    fn ve_khung_chung_bo_khung_rieng_va_hoan_tac_duoc() {
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 }, &TAT_CA));
        assert!(b.them_giu(KhungGiu::Le { trai: 5.0, tren: 5.0, phai: 5.0, duoi: 5.0 }, &rieng(&[0, 2])));
        assert!(b.co_giu_rieng(0) && b.co_giu_rieng(2) && !b.co_giu_rieng(1));
        assert!(!b.ve_khung_chung(&[1]), "trang không có khung riêng");
        assert!(b.ve_khung_chung(&[0]));
        assert!(!b.co_giu_rieng(0) && b.co_giu_rieng(2));
        assert!(gan(mm_cua(&b, 0).0, 20.0), "về khung chung");
        assert!(b.hoan_tac());
        assert!(b.co_giu_rieng(0));
    }

    #[test]
    fn khung_giu_mm_ghi_doc_kho_va_ban_ghi_cu_van_doc_duoc() {
        use crate::chuc_nang::xoa_ghim::core::kho::{hop_le, DuLieuThaoTac};
        let mut b = bo_khac_kho();
        assert!(b.them_giu(KhungGiu::Kho { rong: 210.0, cao: 297.0, lech_x: 3.0, lech_y: -4.0 }, &rieng(&[0])));
        assert!(b.them_ve((0.1, 0.1, 0.5, 0.5), LoaiVung::Giu, &rieng(&[1])));
        assert!(b.vf.vung.iter().all(hop_le));
        let ghi = DuLieuThaoTac::tu(1, &b.vf.vung, &[]);
        let doc = DuLieuThaoTac::giai_ma(&ghi.ma_hoa(), true).expect("đọc lại được");
        assert_eq!(doc.vung, ghi.vung);
        // Bản ghi cũ: tỉ lệ, muc = 0
        let cu = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.1, rong: 0.5, cao: 0.5, rong_px: 0, cao_px: 0, muc: 0 };
        assert!(hop_le(&cu));
    }
}
