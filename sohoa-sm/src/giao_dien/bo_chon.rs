//! Bộ chọn kiểu Windows Explorer cho lưới trang (Tách: tab Hồ sơ và tab Văn bản; Xóa ghim: lưới Nghi), kèm bố cục
//! lưới ô cùng cỡ và danh sách điều hướng của hộp phóng to.
//! Thuần dữ liệu: khoá là số hiệu trang (`u32`), thứ tự là danh sách đang hiện; giao diện chỉ đổi sự kiện
//! chuột/phím thành lời gọi ở đây.

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhimPhu {
    /// Ctrl (Windows) hoặc Cmd (macOS).
    pub ctrl: bool,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhimDiChuyen {
    Trai,
    Phai,
    Len,
    Xuong,
    DauDs,
    CuoiDs,
    /// PageUp / PageDown: lùi / tiến 1 vùng nhìn (số hàng thấy được), như Explorer.
    TrangTruoc(usize),
    TrangSau(usize),
}

/// Việc còn chờ lúc thả chuột (Explorer quyết định khi thả để còn kéo khung từ ô đang chọn).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChoTha {
    KhongCo,
    /// Bấm lại ô đang chọn duy nhất → bỏ chọn.
    BoChon,
    /// Bấm 1 ô trong nhóm đang chọn → thu về riêng ô đó.
    ChiMot(u32),
    /// Bấm vùng trống không Ctrl → bỏ chọn.
    BoHet,
}

#[derive(Debug, Clone)]
pub struct BoChon {
    chon: HashSet<u32>,
    pub neo: Option<u32>,
    pub tieu_diem: Option<u32>,
    cho_tha: ChoTha,
    /// Vùng chọn lúc bắt đầu kéo khung (Ctrl: cộng dồn; không Ctrl: rỗng).
    goc_keo: HashSet<u32>,
    dang_keo: bool,
}

impl Default for BoChon {
    fn default() -> Self {
        Self { chon: HashSet::new(), neo: None, tieu_diem: None, cho_tha: ChoTha::KhongCo, goc_keo: HashSet::new(), dang_keo: false }
    }
}

impl BoChon {
    pub fn co(&self, k: u32) -> bool {
        self.chon.contains(&k)
    }

    pub fn so_luong(&self) -> usize {
        self.chon.len()
    }

    /// Các trang đang chọn theo thứ tự đang hiện.
    pub fn theo_thu_tu(&self, thu_tu: &[u32]) -> Vec<u32> {
        if self.chon.is_empty() {
            return Vec::new();
        }
        thu_tu.iter().copied().filter(|k| self.chon.contains(k)).collect()
    }

    pub fn bo_het(&mut self) {
        self.chon.clear();
        self.neo = None;
    }

    pub fn chon_rieng(&mut self, k: u32) {
        self.chon.clear();
        self.chon.insert(k);
        self.neo = Some(k);
        self.tieu_diem = Some(k);
    }

    /// Bỏ khỏi vùng chọn các trang không còn hiện (đổi lọc, xoá trang).
    pub fn giu_trong(&mut self, thu_tu: &[u32]) {
        if self.chon.is_empty() {
            return;
        }
        let hien: HashSet<u32> = thu_tu.iter().copied().collect();
        self.chon.retain(|k| hien.contains(k));
        for o in [&mut self.neo, &mut self.tieu_diem] {
            if o.is_some_and(|k| !hien.contains(&k)) {
                *o = None;
            }
        }
    }

    fn dai(&mut self, thu_tu: &[u32], tu: u32, den: u32) {
        let vi_tri = |k| thu_tu.iter().position(|&x| x == k);
        let Some(i1) = vi_tri(den) else { return };
        let i0 = vi_tri(tu).unwrap_or(i1);
        self.chon.extend(&thu_tu[i0.min(i1)..=i0.max(i1)]);
    }

    /// Nhấn chuột trái lên ô `o` (None = khe / vùng trống). Phản hồi ngay lúc nhấn như Explorer.
    pub fn nhan(&mut self, o: Option<u32>, phu: PhimPhu, thu_tu: &[u32]) {
        self.cho_tha = ChoTha::KhongCo;
        self.dang_keo = false;
        match o {
            Some(k) => {
                self.tieu_diem = Some(k);
                if let (true, Some(neo)) = (phu.shift, self.neo) {
                    if !phu.ctrl {
                        self.chon.clear();
                    }
                    self.dai(thu_tu, neo, k);
                } else if phu.ctrl {
                    if !self.chon.remove(&k) {
                        self.chon.insert(k);
                    }
                    self.neo = Some(k);
                } else if self.chon.contains(&k) {
                    self.cho_tha = if self.chon.len() == 1 { ChoTha::BoChon } else { ChoTha::ChiMot(k) };
                } else {
                    self.chon_rieng(k);
                }
            }
            None if !phu.ctrl => self.cho_tha = ChoTha::BoHet,
            None => {}
        }
        self.goc_keo = if phu.ctrl { self.chon.clone() } else { HashSet::new() };
    }

    /// Đang kéo khung: `trong_khung` = các ô giao khung theo thứ tự đang hiện (ô đầu làm neo).
    pub fn keo(&mut self, trong_khung: &[u32]) {
        self.dang_keo = true;
        self.cho_tha = ChoTha::KhongCo;
        self.chon = self.goc_keo.clone();
        self.chon.extend(trong_khung);
        if let Some(&dau) = trong_khung.first() {
            self.neo = Some(dau);
        }
    }

    /// Nhấn xong chuyển sang kéo trang (không phải kéo khung): bỏ việc chờ lúc thả (không thu vùng chọn về 1 ô).
    pub fn huy_cho_tha(&mut self) {
        self.cho_tha = ChoTha::KhongCo;
    }

    /// Thả chuột trái.
    pub fn tha(&mut self) {
        if !self.dang_keo {
            match self.cho_tha {
                ChoTha::BoChon | ChoTha::BoHet => self.bo_het(),
                ChoTha::ChiMot(k) => self.chon_rieng(k),
                ChoTha::KhongCo => {}
            }
        }
        self.cho_tha = ChoTha::KhongCo;
        self.dang_keo = false;
        self.goc_keo.clear();
    }

    /// Bấm phải lên ô chưa chọn → chọn riêng ô đó (menu áp cho vùng chọn).
    pub fn bam_phai(&mut self, k: u32) {
        if !self.chon.contains(&k) {
            self.chon_rieng(k);
        }
        self.tieu_diem = Some(k);
    }

    pub fn chon_tat(&mut self, thu_tu: &[u32]) {
        self.chon.extend(thu_tu);
        if self.tieu_diem.is_none() {
            self.tieu_diem = thu_tu.first().copied();
        }
    }

    /// Bật/tắt ô `k` bằng cách đặt làm tiêu điểm rồi đảo (khôi phục vùng chọn khi hoàn tác).
    pub fn dao_tieu_diem_k(&mut self, k: u32) {
        self.tieu_diem = Some(k);
        self.dao_tieu_diem();
    }

    /// Ctrl+Space: bật/tắt ô tiêu điểm.
    pub fn dao_tieu_diem(&mut self) {
        if let Some(t) = self.tieu_diem {
            if !self.chon.remove(&t) {
                self.chon.insert(t);
            }
            self.neo = Some(t);
        }
    }

    /// ←/→/↑/↓/Home/End: không phím phụ = chọn riêng ô tới; Shift = dải từ neo (Ctrl+Shift cộng dải);
    /// Ctrl = chỉ dời tiêu điểm. Trả ô tiêu điểm mới (để cuộn tới).
    pub fn phim(&mut self, p: PhimDiChuyen, phu: PhimPhu, thu_tu: &[u32], so_cot: usize) -> Option<u32> {
        if thu_tu.is_empty() {
            return None;
        }
        let cuoi = thu_tu.len() - 1;
        let i = self.tieu_diem.and_then(|t| thu_tu.iter().position(|&x| x == t));
        let cot = so_cot.max(1) as isize;
        let dich = match (p, i) {
            (PhimDiChuyen::DauDs, _) => 0,
            (PhimDiChuyen::CuoiDs, _) => cuoi,
            (_, None) => 0,
            (p, Some(i)) => {
                let buoc = match p {
                    PhimDiChuyen::Trai => -1,
                    PhimDiChuyen::Phai => 1,
                    PhimDiChuyen::Len => -cot,
                    PhimDiChuyen::TrangTruoc(h) => -cot * h.max(1) as isize,
                    PhimDiChuyen::TrangSau(h) => cot * h.max(1) as isize,
                    _ => cot,
                };
                (i as isize + buoc).clamp(0, cuoi as isize) as usize
            }
        };
        let kd = thu_tu[dich];
        self.tieu_diem = Some(kd);
        if phu.shift {
            let neo = match self.neo.filter(|n| thu_tu.contains(n)) {
                Some(n) => n,
                None => {
                    self.neo = Some(kd);
                    kd
                }
            };
            if !phu.ctrl {
                self.chon.clear();
            }
            self.dai(thu_tu, neo, kd);
        } else if !phu.ctrl {
            self.chon.clear();
            self.chon.insert(kd);
            self.neo = Some(kd);
        }
        Some(kd)
    }
}

/// Khối ô liên tiếp của lưới có tiêu đề riêng (vd 1 văn bản): mỗi khối bắt đầu hàng mới, trên cùng là hàng tiêu đề
/// cao `tieu_de` chạy suốt bề ngang. Ô `dau..dau + so` của lưới thuộc khối.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Khoi {
    pub dau: usize,
    pub so: usize,
    /// Toạ độ y (nội dung) mép trên của hàng tiêu đề.
    pub y: f32,
    pub tieu_de: f32,
}

/// Bố cục lưới ô cùng cỡ: ô (hàng, cột) ở `(le + cot·(rong+khe_x), hang·(cao+khe_y))` trong toạ độ nội dung.
/// `khoi` rỗng = một lưới liền; có khối thì ô xếp theo từng khối (xem [`Khoi`]).
#[derive(Debug, Clone, PartialEq)]
pub struct BoCucLuoi {
    pub so_cot: usize,
    pub rong_o: f32,
    pub cao_o: f32,
    pub khe_x: f32,
    pub khe_y: f32,
    pub le_trai: f32,
    pub khoi: Vec<Khoi>,
}

impl BoCucLuoi {
    /// Số cột vừa bề ngang `rong` (ít nhất 1).
    #[allow(dead_code)] // chỉ test dùng, chưa nối vào giao diện
    pub fn moi(rong: f32, rong_o: f32, cao_o: f32, khe_x: f32, khe_y: f32) -> Self {
        let so_cot = (((rong + khe_x) / (rong_o + khe_x)).floor() as usize).max(1);
        Self { so_cot, rong_o, cao_o, khe_x, khe_y, le_trai: 0.0, khoi: Vec::new() }
    }

    /// Lưới chia đều bề ngang như CSS `repeat(auto-fill, minmax(rong_o + dem, 1fr))` + `gap: khe` của prototype:
    /// mỗi cột rộng bằng nhau, ảnh nằm giữa cột (khoảng thừa chia đều 2 bên).
    pub fn deu(rong: f32, rong_o: f32, cao_o: f32, dem: f32, khe: f32, khe_y: f32) -> Self {
        let so_cot = (((rong + khe) / (rong_o + dem + khe)).floor() as usize).max(1);
        let cot = ((rong - khe * (so_cot - 1) as f32) / so_cot as f32).max(rong_o);
        Self { so_cot, rong_o, cao_o, khe_x: cot + khe - rong_o, khe_y, le_trai: (cot - rong_o) / 2.0, khoi: Vec::new() }
    }

    /// Chia lưới thành khối theo số ô từng khối (liên tiếp từ ô 0; khối 0 ô bị bỏ), mỗi khối có hàng tiêu đề cao `tieu_de`.
    pub fn dat_khoi(&mut self, so_o: &[usize], tieu_de: f32) {
        self.khoi.clear();
        let (mut dau, mut y) = (0, 0.0);
        for &so in so_o.iter().filter(|&&s| s > 0) {
            let k = Khoi { dau, so, y, tieu_de };
            y += self.cao_khoi(&k);
            dau += so;
            self.khoi.push(k);
        }
    }

    fn cao_khoi(&self, k: &Khoi) -> f32 {
        k.tieu_de + k.so.div_ceil(self.so_cot) as f32 * self.cao_hang()
    }

    /// Khối chứa ô `i` (lưới liền = 1 khối ảo gồm cả `n` ô).
    fn khoi_cua_o(&self, i: usize, n: usize) -> Khoi {
        if self.khoi.is_empty() {
            return Khoi { dau: 0, so: n, y: 0.0, tieu_de: 0.0 };
        }
        self.khoi[self.khoi.partition_point(|k| k.dau <= i).saturating_sub(1)]
    }

    /// Khối có mép trên không quá `y` (khối cuối nếu `y` quá thấp, khối đầu nếu `y` âm).
    fn khoi_tai_y(&self, y: f32, n: usize) -> Khoi {
        if self.khoi.is_empty() {
            return Khoi { dau: 0, so: n, y: 0.0, tieu_de: 0.0 };
        }
        self.khoi[self.khoi.partition_point(|k| k.y <= y).saturating_sub(1)]
    }

    /// Tổng chiều cao nội dung của `n` ô.
    pub fn cao_noi_dung(&self, n: usize) -> f32 {
        match self.khoi.last() {
            Some(k) => k.y + self.cao_khoi(k),
            None => self.so_hang(n) as f32 * self.cao_hang(),
        }
    }

    /// Góc trái trên của ô thứ `i` (toạ độ nội dung, chưa cộng gốc).
    pub fn goc_o(&self, i: usize) -> (f32, f32) {
        let k = self.khoi_cua_o(i, i + 1);
        let l = i - k.dau;
        (self.le_trai + (l % self.so_cot) as f32 * (self.rong_o + self.khe_x), k.y + k.tieu_de + (l / self.so_cot) as f32 * self.cao_hang())
    }

    /// Số hàng ô của lưới liền (`khoi` rỗng); lưới có khối dùng [`Self::cao_noi_dung`].
    pub fn so_hang(&self, n: usize) -> usize {
        n.div_ceil(self.so_cot)
    }

    pub fn cao_hang(&self) -> f32 {
        self.cao_o + self.khe_y
    }

    /// Vị trí (thứ tự hiện) của ô tại điểm, None nếu điểm rơi vào khe, hàng tiêu đề khối hoặc ngoài lưới.
    pub fn o_tai(&self, x: f32, y: f32, n: usize) -> Option<usize> {
        let x = x - self.le_trai;
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let k = self.khoi_tai_y(y, n);
        let y = y - k.y - k.tieu_de;
        if y < 0.0 {
            return None;
        }
        let (cot, hang) = ((x / (self.rong_o + self.khe_x)) as usize, (y / self.cao_hang()) as usize);
        let trong_o = x - cot as f32 * (self.rong_o + self.khe_x) < self.rong_o && y - hang as f32 * self.cao_hang() < self.cao_o;
        let l = hang * self.so_cot + cot;
        (cot < self.so_cot && trong_o && l < k.so && k.dau + l < n).then_some(k.dau + l)
    }

    /// Ô gần nhất với điểm (kẹp vào khối / hàng / cột gần nhất) và tỉ lệ ngang của điểm trong ô (có thể < 0 hay > 1 ở
    /// khe). Điểm ở hàng trống cuối khối trả ô cuối khối với tỉ lệ 1. Dùng cho chỗ thả khi kéo trang.
    pub fn o_gan(&self, x: f32, y: f32, n: usize) -> Option<(usize, f32)> {
        if n == 0 {
            return None;
        }
        let k = self.khoi_tai_y(y, n);
        let so_hang_khoi = k.so.div_ceil(self.so_cot).max(1);
        let hang = (((y - k.y - k.tieu_de) / self.cao_hang()).floor().max(0.0) as usize).min(so_hang_khoi - 1);
        let buoc = self.rong_o + self.khe_x;
        let xx = x - self.le_trai;
        let cot = ((xx / buoc).floor().max(0.0) as usize).min(self.so_cot - 1);
        let ti_le = (xx - cot as f32 * buoc) / self.rong_o;
        let l = hang * self.so_cot + cot;
        Some(if l >= k.so { (k.dau + k.so - 1, 1.0) } else { (k.dau + l, ti_le) })
    }

    /// Chỉ số các khối có phần giao đoạn y `[y0, y1]` (rỗng với lưới liền).
    pub fn khoi_trong(&self, y0: f32, y1: f32) -> std::ops::Range<usize> {
        let dau = self.khoi.partition_point(|k| k.y + self.cao_khoi(k) <= y0);
        let cuoi = self.khoi.partition_point(|k| k.y < y1);
        dau.min(cuoi)..cuoi
    }

    /// Khoảng ô (thứ tự hiện) có thể giao đoạn y `[y0, y1]` — chỉ vẽ các ô này. Lưới 1000+ ô vẫn tính theo công thức /
    /// tìm nhị phân, không duyệt mọi ô.
    pub fn o_trong(&self, y0: f32, y1: f32, n: usize) -> std::ops::Range<usize> {
        let ao = [Khoi { dau: 0, so: n, y: 0.0, tieu_de: 0.0 }];
        let ds: &[Khoi] = if self.khoi.is_empty() { &ao } else { &self.khoi[self.khoi_trong(y0, y1)] };
        let (Some(dau), Some(cuoi)) = (ds.first(), ds.last()) else { return 0..0 };
        let hang = |k: &Khoi, y: f32| (y - k.y - k.tieu_de) / self.cao_hang();
        let tu = dau.dau + (hang(dau, y0).floor().max(0.0) as usize * self.so_cot).min(dau.so);
        let den = cuoi.dau + (hang(cuoi, y1).ceil().max(0.0) as usize * self.so_cot).min(cuoi.so);
        tu.min(n)..den.min(n).max(tu.min(n))
    }

    /// Vị trí các ô giao hình chữ nhật (2 góc bất kỳ), theo thứ tự hiện. Tính theo công thức, không duyệt mọi ô.
    pub fn o_giao_khung(&self, (ax, ay): (f32, f32), (bx, by): (f32, f32), n: usize) -> Vec<usize> {
        let (x0, x1) = (ax.min(bx) - self.le_trai, ax.max(bx) - self.le_trai);
        let (y0, y1) = (ay.min(by), ay.max(by));
        let buoc_x = self.rong_o + self.khe_x;
        // Ô c giao khoảng [x0, x1] khi c·buoc < x1 và c·buoc + rong > x0
        let c_dau = (((x0 - self.rong_o) / buoc_x).floor() as isize + 1).max(0) as usize;
        let c_cuoi = ((x1 / buoc_x).ceil() as isize - 1).min(self.so_cot as isize - 1);
        if c_cuoi < c_dau as isize {
            return Vec::new();
        }
        let ao = [Khoi { dau: 0, so: n, y: 0.0, tieu_de: 0.0 }];
        let ds_khoi: &[Khoi] = if self.khoi.is_empty() { &ao } else { &self.khoi[self.khoi_trong(y0, y1)] };
        let mut ds = Vec::new();
        for k in ds_khoi {
            let (y0, y1) = (y0 - k.y - k.tieu_de, y1 - k.y - k.tieu_de);
            let h_dau = (((y0 - self.cao_o) / self.cao_hang()).floor() as isize + 1).max(0) as usize;
            let h_cuoi = ((y1 / self.cao_hang()).ceil() as isize - 1).min(k.so.div_ceil(self.so_cot) as isize - 1);
            if h_cuoi < h_dau as isize {
                continue;
            }
            for h in h_dau..=h_cuoi as usize {
                for c in c_dau..=c_cuoi as usize {
                    let l = h * self.so_cot + c;
                    if l >= k.so || k.dau + l >= n {
                        break;
                    }
                    ds.push(k.dau + l);
                }
            }
        }
        ds
    }
}

/// Danh sách điều hướng của hộp phóng to 1 trang: thứ tự trang đang xem lúc mở, vị trí hiện tại, nấc thu phóng.
/// Vỏ hộp (vẽ, phím, thanh hỏi) do từng chức năng tự viết; ở đây chỉ giữ trạng thái đi trước / sau.
#[derive(Debug, Clone, PartialEq)]
pub struct PhongTo {
    /// Thứ tự trang đang xem lúc mở (lọc + sắp của lưới, hoặc trang của văn bản).
    pub ds: Vec<u32>,
    pub i: usize,
    /// Chỉ số nấc thu phóng (bảng nấc do chức năng quy định).
    pub nac: usize,
    /// Cột ảnh nhỏ cần cuộn tới trang đang xem (mở hộp / đổi trang).
    pub cuon_cot: bool,
}

impl PhongTo {
    pub fn moi(ds: Vec<u32>, k: u32) -> Self {
        let i = ds.iter().position(|&x| x == k).unwrap_or(0);
        Self { ds, i, nac: 2, cuon_cot: true }
    }

    pub fn trang(&self) -> Option<u32> {
        self.ds.get(self.i).copied()
    }

    /// ‹ / ›: vô hiệu ở đầu / cuối. (Hộp Xem lớn của Tách văn bản tự đi theo trang đang hiện nên không dùng.)
    #[allow(dead_code)]
    pub fn di(&mut self, toi: bool) {
        if toi {
            self.i = (self.i + 1).min(self.ds.len().saturating_sub(1));
        } else {
            self.i = self.i.saturating_sub(1);
        }
        self.cuon_cot = true;
    }

    #[allow(dead_code)]
    pub fn co_truoc(&self) -> bool {
        self.i > 0
    }

    #[allow(dead_code)]
    pub fn co_sau(&self) -> bool {
        self.i + 1 < self.ds.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KHONG: PhimPhu = PhimPhu { ctrl: false, shift: false };
    const CTRL: PhimPhu = PhimPhu { ctrl: true, shift: false };
    const SHIFT: PhimPhu = PhimPhu { ctrl: false, shift: true };
    const CTRL_SHIFT: PhimPhu = PhimPhu { ctrl: true, shift: true };

    /// Thứ tự hiện khác số hiệu trang (vd sắp theo dung lượng).
    fn thu_tu() -> Vec<u32> {
        vec![10, 3, 7, 1, 9, 4, 8, 2, 6, 5]
    }

    fn ds(b: &BoChon) -> Vec<u32> {
        b.theo_thu_tu(&thu_tu())
    }

    fn bam(b: &mut BoChon, o: Option<u32>, phu: PhimPhu) {
        b.nhan(o, phu, &thu_tu());
        b.tha();
    }

    #[test]
    fn page_up_down_doi_1_vung_nhin() {
        let ds: Vec<u32> = (0..100).collect();
        let mut c = BoChon::default();
        c.chon_rieng(12);
        let khong = PhimPhu { ctrl: false, shift: false };
        assert_eq!(c.phim(PhimDiChuyen::TrangSau(3), khong, &ds, 5), Some(27), "3 hàng × 5 cột");
        assert_eq!(c.phim(PhimDiChuyen::TrangTruoc(3), khong, &ds, 5), Some(12));
        assert_eq!(c.phim(PhimDiChuyen::TrangTruoc(3), khong, &ds, 5), Some(0), "kẹp đầu danh sách");
        assert_eq!(c.phim(PhimDiChuyen::TrangSau(50), khong, &ds, 5), Some(99), "kẹp cuối danh sách");
    }

    #[test]
    fn muoi_kich_ban_chuot_nhu_prototype() {
        let t = thu_tu();
        let mut b = BoChon::default();
        // 1. bấm = chỉ trang đó (chọn ngay lúc nhấn)
        b.nhan(Some(7), KHONG, &t);
        assert_eq!(ds(&b), [7]);
        b.tha();
        // 2. bấm lại trang đang chọn duy nhất = bỏ chọn (khi thả)
        b.nhan(Some(7), KHONG, &t);
        assert_eq!(ds(&b), [7], "nhấn chưa bỏ, chờ thả");
        b.tha();
        assert!(ds(&b).is_empty());
        // 3. Ctrl+bấm thêm, 4. Ctrl+bấm bớt
        bam(&mut b, Some(3), KHONG);
        bam(&mut b, Some(9), CTRL);
        bam(&mut b, Some(8), CTRL);
        assert_eq!(ds(&b), [3, 9, 8]);
        bam(&mut b, Some(9), CTRL);
        assert_eq!(ds(&b), [3, 8]);
        // 5. bấm trang trong nhóm đang chọn → nhấn giữ nguyên nhóm, thả mới thu về 1
        b.nhan(Some(3), KHONG, &t);
        assert_eq!(ds(&b), [3, 8]);
        b.tha();
        assert_eq!(ds(&b), [3]);
        // 6. Shift+bấm = dải theo thứ tự đang hiện từ neo
        bam(&mut b, Some(4), SHIFT);
        assert_eq!(ds(&b), [3, 7, 1, 9, 4]);
        // Shift lần nữa: neo giữ nguyên, dải thay thế
        bam(&mut b, Some(7), SHIFT);
        assert_eq!(ds(&b), [3, 7]);
        // 7. Ctrl+Shift cộng dải (neo = ô Ctrl+bấm gần nhất)
        bam(&mut b, Some(2), CTRL);
        bam(&mut b, Some(5), CTRL_SHIFT);
        assert_eq!(ds(&b), [3, 7, 2, 6, 5]);
        // 8. bấm trong nhóm rồi kéo khung → vùng chọn = các ô trong khung (không Ctrl)
        b.nhan(Some(7), KHONG, &t);
        b.keo(&[1, 9]);
        b.tha();
        assert_eq!(ds(&b), [1, 9]);
        assert_eq!(b.neo, Some(1));
        // 9. Ctrl + kéo khung từ khe → cộng dồn
        b.nhan(None, CTRL, &t);
        b.keo(&[8]);
        b.keo(&[8, 2]);
        b.tha();
        assert_eq!(ds(&b), [1, 9, 8, 2]);
        // kéo khung rồi thu nhỏ khung: ô ra khỏi khung bị bỏ
        b.nhan(None, KHONG, &t);
        b.keo(&[10, 3, 7]);
        b.keo(&[10]);
        b.tha();
        assert_eq!(ds(&b), [10]);
        // 10. bấm vùng trống không kéo = bỏ chọn; Ctrl+bấm vùng trống giữ nguyên
        bam(&mut b, None, CTRL);
        assert_eq!(ds(&b), [10]);
        bam(&mut b, None, KHONG);
        assert!(ds(&b).is_empty());
    }

    #[test]
    fn shift_khi_chua_co_neo_chon_rieng_o_do() {
        let mut b = BoChon::default();
        bam(&mut b, Some(9), SHIFT);
        assert_eq!(ds(&b), [9]);
    }

    #[test]
    fn ban_phim_kieu_explorer() {
        let t = thu_tu();
        let mut b = BoChon::default();
        // Chưa có tiêu điểm → ô đầu
        assert_eq!(b.phim(PhimDiChuyen::Phai, KHONG, &t, 4), Some(10));
        assert_eq!(b.phim(PhimDiChuyen::Xuong, KHONG, &t, 4), Some(9), "↓ = +1 hàng (4 cột)");
        assert_eq!(ds(&b), [9]);
        // Shift+→ ×2: dải từ neo
        b.phim(PhimDiChuyen::Phai, SHIFT, &t, 4);
        b.phim(PhimDiChuyen::Phai, SHIFT, &t, 4);
        assert_eq!(ds(&b), [9, 4, 8]);
        // Ctrl+→ chỉ dời tiêu điểm, Ctrl+Space bật ô đó
        assert_eq!(b.phim(PhimDiChuyen::Phai, CTRL, &t, 4), Some(2));
        assert_eq!(ds(&b), [9, 4, 8]);
        b.dao_tieu_diem();
        assert_eq!(ds(&b), [9, 4, 8, 2]);
        b.dao_tieu_diem();
        assert_eq!(ds(&b), [9, 4, 8]);
        // Shift+End / Shift+Home từ neo (neo = ô Ctrl+Space gần nhất)
        b.phim(PhimDiChuyen::CuoiDs, SHIFT, &t, 4);
        assert_eq!(ds(&b), [2, 6, 5]);
        b.phim(PhimDiChuyen::DauDs, SHIFT, &t, 4);
        assert_eq!(ds(&b), [10, 3, 7, 1, 9, 4, 8, 2]);
        // Kẹp ở mép
        assert_eq!(b.phim(PhimDiChuyen::Len, KHONG, &t, 4), Some(10));
        assert_eq!(b.phim(PhimDiChuyen::Trai, KHONG, &t, 4), Some(10));
        assert_eq!(b.phim(PhimDiChuyen::CuoiDs, KHONG, &t, 4), Some(5));
        assert_eq!(b.phim(PhimDiChuyen::Xuong, KHONG, &t, 4), Some(5));
        // Ctrl+A, Esc
        b.chon_tat(&t);
        assert_eq!(b.so_luong(), 10);
        b.bo_het();
        assert_eq!(b.so_luong(), 0);
        assert_eq!(b.phim(PhimDiChuyen::Phai, KHONG, &[], 4), None);
    }

    #[test]
    fn bam_phai_va_giu_trong_danh_sach_hien() {
        let mut b = BoChon::default();
        bam(&mut b, Some(3), KHONG);
        bam(&mut b, Some(7), CTRL);
        b.bam_phai(3);
        assert_eq!(ds(&b), [3, 7], "bấm phải ô đã chọn giữ vùng chọn");
        b.bam_phai(1);
        assert_eq!(ds(&b), [1]);
        b.chon_tat(&thu_tu());
        b.giu_trong(&[3, 5]);
        assert_eq!(b.so_luong(), 2);
        assert_eq!(b.neo, None, "neo 1 không còn hiện");
    }

    #[test]
    fn bo_cuc_luoi_o_tai_va_giao_khung() {
        // 4 cột ô 100×120, khe 28×22 → bước ngang 128, bước dọc 142
        let l = BoCucLuoi::moi(4.0 * 128.0 - 28.0 + 50.0, 100.0, 120.0, 28.0, 22.0);
        assert_eq!(l.so_cot, 4);
        assert_eq!(BoCucLuoi::moi(10.0, 100.0, 120.0, 28.0, 22.0).so_cot, 1);
        assert_eq!(l.so_hang(10), 3);
        assert_eq!(l.o_tai(50.0, 50.0, 10), Some(0));
        assert_eq!(l.o_tai(110.0, 50.0, 10), None, "khe ngang");
        assert_eq!(l.o_tai(140.0, 150.0, 10), Some(5));
        assert_eq!(l.o_tai(300.0, 130.0, 10), None, "khe dọc");
        assert_eq!(l.o_tai(300.0, 300.0, 10), None, "ô thứ 11 không có");
        // Khung nằm gọn trong khe → không ô nào
        assert!(l.o_giao_khung((105.0, 10.0), (120.0, 400.0), 10).is_empty());
        // Khung chéo từ giữa ô 0 tới giữa ô 6 (hàng 1, cột 2), 2 góc đảo chiều
        assert_eq!(l.o_giao_khung((300.0, 200.0), (50.0, 50.0), 10), [0, 1, 2, 4, 5, 6]);
        // Khung vượt ra ngoài lưới bên phải/dưới → kẹp, không vượt số ô
        assert_eq!(l.o_giao_khung((-10.0, 300.0), (2000.0, 9000.0), 10), [8, 9]);
        // So với duyệt từng ô
        for (a, b) in [((0.0, 0.0), (513.0, 427.0)), ((99.9, 119.9), (128.1, 142.1)), ((-50.0, -50.0), (1.0, 1.0)), ((356.0, 284.0), (360.0, 300.0))] {
            let tung_o: Vec<usize> = (0..10)
                .filter(|&i| {
                    let (x, y) = ((i % 4) as f32 * 128.0, (i / 4) as f32 * 142.0);
                    let (x0, x1, y0, y1) = (f32::min(a.0, b.0), f32::max(a.0, b.0), f32::min(a.1, b.1), f32::max(a.1, b.1));
                    x < x1 && x + 100.0 > x0 && y < y1 && y + 120.0 > y0
                })
                .collect();
            assert_eq!(l.o_giao_khung(a, b, 10), tung_o, "{a:?} {b:?}");
        }
    }

    #[test]
    fn di_theo_thu_tu_dang_xem_vo_hieu_o_dau_cuoi() {
        let mut p = PhongTo::moi(vec![7, 3, 9], 3);
        assert_eq!((p.i, p.trang()), (1, Some(3)));
        p.di(true);
        assert_eq!(p.trang(), Some(9));
        assert!(!p.co_sau());
        p.di(true);
        assert_eq!(p.trang(), Some(9), "cuối: đứng yên");
        p.di(false);
        p.di(false);
        p.di(false);
        assert_eq!(p.trang(), Some(7));
        assert!(!p.co_truoc());
        assert_eq!(PhongTo::moi(vec![1, 2], 99).i, 0, "trang không còn trong danh sách → đầu");
    }

    /// Lưới 4 cột chia khối 3 / 9 / 4 / 1 ô, tiêu đề 28.
    fn lat() -> BoCucLuoi {
        let mut l = BoCucLuoi::moi(4.0 * 128.0 - 28.0 + 50.0, 100.0, 120.0, 28.0, 22.0);
        l.dat_khoi(&[3, 9, 0, 4, 1], 28.0);
        l
    }

    #[test]
    fn khoi_xep_hang_moi_cho_moi_khoi_va_bo_khoi_rong() {
        let l = lat();
        assert_eq!(l.khoi.len(), 4, "khối 0 ô bị bỏ");
        // Khối 0: y 0, tiêu đề 28, 1 hàng (142) → khối 1 bắt đầu ở 170
        assert_eq!(l.khoi.iter().map(|k| (k.dau, k.so, k.y)).collect::<Vec<_>>(), [(0, 3, 0.0), (3, 9, 170.0), (12, 4, 170.0 + 28.0 + 3.0 * 142.0), (16, 1, 170.0 + 28.0 + 3.0 * 142.0 + 28.0 + 142.0)]);
        assert_eq!(l.goc_o(0), (0.0, 28.0));
        assert_eq!(l.goc_o(3), (0.0, 198.0), "khối 1 bắt đầu hàng mới, cột 0");
        assert_eq!(l.goc_o(5), (256.0, 198.0));
        assert_eq!(l.goc_o(11), (0.0, 198.0 + 2.0 * 142.0));
        assert_eq!(l.cao_noi_dung(17), 170.0 + (28.0 + 3.0 * 142.0) + (28.0 + 142.0) + (28.0 + 142.0));
    }

    #[test]
    fn khoi_o_tai_khop_goc_o_moi_o_va_tieu_de_khong_phai_o() {
        let l = lat();
        for i in 0..17 {
            let (x, y) = l.goc_o(i);
            assert_eq!(l.o_tai(x + 5.0, y + 5.0, 17), Some(i), "ô {i}");
            assert_eq!(l.o_tai(x + 99.0, y + 119.0, 17), Some(i), "góc dưới ô {i}");
        }
        assert_eq!(l.o_tai(10.0, 10.0, 17), None, "hàng tiêu đề");
        assert_eq!(l.o_tai(10.0, 175.0, 17), None, "tiêu đề khối 1");
        assert_eq!(l.o_tai(300.0, 60.0, 17), Some(2));
        assert_eq!(l.o_tai(400.0, 60.0, 17), None, "hàng đầu khối 0 chỉ có 3 ô: cột 3 trống");
        assert_eq!(l.o_tai(10.0, 1e6, 17), None);
    }

    #[test]
    fn khoi_10000_o_goc_o_va_o_tai_khop_nhau() {
        let mut l = BoCucLuoi::moi(4.0 * 128.0 - 28.0 + 50.0, 100.0, 120.0, 28.0, 22.0);
        let so_o: Vec<usize> = (0..1000).map(|i| 1 + (i * 7) % 19).collect();
        let n: usize = so_o.iter().sum();
        l.dat_khoi(&so_o, 28.0);
        assert!(n > 5000);
        for i in 0..n {
            let (x, y) = l.goc_o(i);
            assert_eq!(l.o_tai(x + 1.0, y + 1.0, n), Some(i));
        }
        let cuoi = l.khoi.last().unwrap();
        assert!((l.cao_noi_dung(n) - (cuoi.y + 28.0 + cuoi.so.div_ceil(4) as f32 * 142.0)).abs() < 0.01);
    }

    #[test]
    fn khoi_o_trong_chi_tra_o_gan_vung_nhin() {
        let l = lat();
        // Vùng nhìn gói trong khối 1: hàng 1 → y từ 198 + 142 + 1 tới 198 + 142 + 50
        let r = l.o_trong(198.0 + 143.0, 198.0 + 190.0, 17);
        assert_eq!(r, 7..11, "chỉ hàng 1 của khối 1 (ô 7..=10)");
        // Cả lưới
        assert_eq!(l.o_trong(0.0, 1e6, 17), 0..17);
        // Chỉ hàng tiêu đề đầu → rỗng hoặc ô khối 0 không xa
        assert!(l.o_trong(0.0, 20.0, 17).is_empty());
        // Qua ranh khối 1 → khối 2: hàng cuối khối 1 (ô 11) rồi hàng đầu khối 2 (ô 12..16)
        let r = l.o_trong(198.0 + 3.0 * 142.0 - 10.0, 198.0 + 3.0 * 142.0 + 40.0, 17);
        assert_eq!(r, 11..16);
        // Lưới liền: giống công thức hàng
        let m = BoCucLuoi::moi(4.0 * 128.0 - 28.0 + 50.0, 100.0, 120.0, 28.0, 22.0);
        assert_eq!(m.o_trong(0.0, 1e6, 10), 0..10);
        assert_eq!(m.o_trong(150.0, 160.0, 10), 4..8);
        assert_eq!(m.o_trong(1e6, 2e6, 10), 10..10);
    }

    #[test]
    fn khoi_o_giao_khung_theo_tung_o() {
        let l = lat();
        for (a, b) in [((0.0, 0.0), (513.0, 5000.0)), ((50.0, 40.0), (150.0, 220.0)), ((300.0, 150.0), (40.0, 600.0)), ((0.0, 190.0), (20.0, 200.0)), ((400.0, 30.0), (500.0, 60.0))] {
            let tung_o: Vec<usize> = (0..17)
                .filter(|&i| {
                    let (x, y) = l.goc_o(i);
                    let (x0, x1, y0, y1) = (f32::min(a.0, b.0), f32::max(a.0, b.0), f32::min(a.1, b.1), f32::max(a.1, b.1));
                    x < x1 && x + 100.0 > x0 && y < y1 && y + 120.0 > y0
                })
                .collect();
            assert_eq!(l.o_giao_khung(a, b, 17), tung_o, "{a:?} {b:?}");
        }
    }

    #[test]
    fn khoi_o_gan_kep_vao_khoi_gan_nhat() {
        let l = lat();
        // Hàng trống cuối khối 0 (chỉ 3 ô, cột 3 trống) → ô cuối khối, tỉ lệ 1
        assert_eq!(l.o_gan(400.0, 60.0, 17), Some((2, 1.0)));
        // Trên tiêu đề / trước khối đầu: kẹp ô đầu khối đầu
        assert_eq!(l.o_gan(50.0, -10.0, 17).map(|(i, _)| i), Some(0));
        // Dưới khối 1, trên khối 2 (khe): kẹp hàng cuối khối 1
        assert_eq!(l.o_gan(50.0, 198.0 + 3.0 * 142.0 + 5.0, 17).map(|(i, _)| i), Some(12), "tiêu đề khối 2 → ô đầu khối 2");
        assert_eq!(l.o_gan(50.0, 198.0 + 3.0 * 142.0 - 5.0, 17).map(|(i, _)| i), Some(11), "khe cuối khối 1 → hàng cuối khối 1");
        assert_eq!(l.o_gan(50.0, 1e6, 17).map(|(i, _)| i), Some(16));
        assert_eq!(l.o_gan(0.0, 0.0, 0), None);
    }

    /// Lưới liền (khối rỗng, như màn Xóa ghim) giữ đúng công thức đều cũ: ô i ở (le + cột·bước, hàng·cao_hàng).
    #[test]
    fn luoi_lien_khoi_rong_giu_cong_thuc_cu() {
        for (rong, dem) in [(900.0, 0.0), (1234.0, 18.0), (300.0, 0.0), (80.0, 0.0)] {
            let l = BoCucLuoi::deu(rong, 120.0, 200.0, dem, 12.0, 20.0);
            assert!(l.khoi.is_empty());
            let n = 57;
            for i in 0..n {
                let (hang, cot) = (i / l.so_cot, i % l.so_cot);
                let mong = (l.le_trai + cot as f32 * (l.rong_o + l.khe_x), hang as f32 * l.cao_hang());
                assert_eq!(l.goc_o(i), mong);
                assert_eq!(l.o_tai(mong.0 + 1.0, mong.1 + 1.0, n), Some(i));
            }
            assert_eq!(l.cao_noi_dung(n), l.so_hang(n) as f32 * l.cao_hang());
            assert_eq!(l.o_trong(0.0, 1e6, n), 0..n);
            // Hàng đang thấy theo công thức cũ: hang_dau..hang_cuoi
            let (y0, y1) = (3.5 * l.cao_hang(), 6.2 * l.cao_hang());
            let (hd, hc) = ((y0 / l.cao_hang()).floor() as usize, ((y1 / l.cao_hang()).ceil() as usize).min(l.so_hang(n)));
            assert_eq!(l.o_trong(y0, y1, n), (hd * l.so_cot).min(n)..(hc * l.so_cot).min(n));
        }
    }
}
