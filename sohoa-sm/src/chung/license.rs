//! License giới hạn tổng số lần dùng (Đếm / Tách / Sinh mục lục chung một hạn mức) — phần lõi không gọi mạng: mã máy, quyết định cho chạy / chặn,
//! sổ lượt trên đĩa (đặt chỗ trước khi chạy, lần chạy chờ trạm xác nhận, câu trả lời có chữ ký gần nhất).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::chung::tram::{KetQuaTram, KhoLicense, ThongTinMay};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChucNang {
    Dem,
    Tach,
    MucLuc,
    BocTach,
    XoaGhim,
    ScanCanon,
    KySo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrangThai {
    DungThu,
    DaCap,
    Khoa,
}

/// Trạng thái máy theo trạm: một hạn mức + một số đã dùng chung cho mọi chức năng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrangThaiMay {
    pub han: u32,
    pub da_dung: u32,
    pub trang_thai: TrangThai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuyetDinh {
    Cho,
    HetLuot(ChucNang),
    HetLuotOffline(ChucNang),
    /// Máy chưa từng nhận câu trả lời ký của trạm (máy mới, cài lại HĐH, xoá / sửa file license) và không hỏi được
    /// trạm → không cho chạy offline lần nào: phải có mạng để kích hoạt.
    CanMangLanDau(ChucNang),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrangThaiLan {
    DatCho,
    DaChay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanChay {
    pub ma: String,
    pub cn: ChucNang,
    pub luc: String,
    pub trang_thai: TrangThaiLan,
}

/// Câu trả lời của trạm đúng như nhận (chuỗi JSON + chữ ký base64) — kiểm chữ ký ở tầng kho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraLoiKy {
    pub du_lieu: String,
    pub chu_ky: String,
}

/// Mã trạng thái ASCII từ trạm; giá trị lạ → Khoá (an toàn: không vô tình mở khoá).
pub fn trang_thai_tu_ma(ma: &str) -> TrangThai {
    match ma {
        "dung_thu" => TrangThai::DungThu,
        "da_cap" => TrangThai::DaCap,
        _ => TrangThai::Khoa,
    }
}

impl ChucNang {
    pub fn ma(self) -> &'static str {
        match self {
            ChucNang::Dem => "dem",
            ChucNang::Tach => "tach",
            ChucNang::MucLuc => "muc_luc",
            ChucNang::BocTach => "boc_tach",
            ChucNang::XoaGhim => "xoa_ghim",
            ChucNang::ScanCanon => "scan_canon",
            ChucNang::KySo => "ky_so",
        }
    }
    /// Chức năng ra đời sau khi trạm đã triển khai: trạm cũ từ chối cả lô có mã lạ, nên lượt của các chức năng này
    /// được gửi lô riêng (xem `Chung::dong_bo_trong`). Chức năng mới thêm vào đây cùng với mã của nó.
    pub fn la_ma_moi(self) -> bool {
        matches!(self, ChucNang::ScanCanon | ChucNang::KySo)
    }
    fn tu_ma(s: &str) -> Option<Self> {
        match s {
            "dem" => Some(ChucNang::Dem),
            "tach" => Some(ChucNang::Tach),
            "muc_luc" => Some(ChucNang::MucLuc),
            "boc_tach" => Some(ChucNang::BocTach),
            "xoa_ghim" => Some(ChucNang::XoaGhim),
            "scan_canon" => Some(ChucNang::ScanCanon),
            "ky_so" => Some(ChucNang::KySo),
            _ => None,
        }
    }
}

/// Số lần tối đa chạy khi chưa được trạm xác nhận (mất mạng / trạm lỗi), tính chung mọi chức năng.
pub const TOI_DA_OFFLINE: u32 = 2;

/// `SM-XXXX-XXXX-XXXX` = 12 ký tự hex đầu của SHA-256(ID hệ điều hành).
fn ma_may_tu(ma_hdh: &str) -> String {
    use rsa::sha2::{Digest, Sha256};
    let h: String = Sha256::digest(ma_hdh.trim().as_bytes()).iter().take(6).map(|b| format!("{b:02X}")).collect();
    format!("SM-{}-{}-{}", &h[0..4], &h[4..8], &h[8..12])
}

/// Mã máy của máy đang chạy: chỉ từ ID hệ điều hành (không đổi khi đổi tên máy / card mạng / VPN);
/// không đọc được → ID ngẫu nhiên tạo 1 lần, lưu trong thư mục dữ liệu của app.
pub fn ma_may() -> String {
    static MA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MA.get_or_init(|| ma_may_tu(&id_goc_may())).clone()
}

/// ID gốc của máy (ID hệ điều hành / ID dự phòng) — KHÔNG công khai như mã máy `SM-…` (mã máy hiện trên giao diện,
/// gửi trạm, in vào tin Telegram), dùng làm thành phần khoá mã hoá cache.
pub(crate) fn id_goc_may() -> String {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(|| id_he_dieu_hanh().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| id_du_phong(crate::chung::du_lieu_an::goc_du_lieu()))).clone()
}

#[cfg(windows)]
fn id_he_dieu_hanh() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY};
    let rong = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (khoa, ten) = (rong(r"SOFTWARE\Microsoft\Cryptography"), rong("MachineGuid"));
    let mut buf = [0u16; 128];
    let mut co = (buf.len() * 2) as u32;
    // SAFETY: chuỗi UTF-16 kết thúc bằng 0; buf đủ chỗ và `co` báo đúng kích thước byte.
    let kq = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, khoa.as_ptr(), ten.as_ptr(), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut co) };
    (kq == 0).then(|| String::from_utf16_lossy(&buf[..(co as usize / 2).saturating_sub(1)]))
}

#[cfg(target_os = "macos")]
fn id_he_dieu_hanh() -> Option<String> {
    let ra = std::process::Command::new("/usr/sbin/ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok()?;
    let chu = String::from_utf8_lossy(&ra.stdout);
    let dong = chu.lines().find(|d| d.contains("\"IOPlatformUUID\""))?;
    Some(dong.rsplit('"').nth(1)?.to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn id_he_dieu_hanh() -> Option<String> {
    std::fs::read_to_string("/etc/machine-id").ok()
}

/// 16 byte ngẫu nhiên dạng hex (mã lần chạy, nonce, ID dự phòng).
pub fn ngau_nhien_hex() -> String {
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).expect("nguồn ngẫu nhiên của hệ điều hành");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Cho / chặn **không gọi mạng**. `co_tram`: bản build có trạm license; `da_ky`: câu trả lời trạm gần nhất (đã kiểm
/// chữ ký); `cho_ghi`: lần chạy trạm chưa xác nhận (kể cả đặt chỗ đang chạy), mọi chức năng. Có trạm mà chưa từng có
/// trả lời ký → chặn ngay (xoá file license + chặn mạng không mở thêm lượt). Quá `TOI_DA_OFFLINE` lần chưa xác nhận
/// → chặn (mất mạng). `cn` chỉ để báo chức năng bị chặn — hạn mức dùng chung.
///
/// Còn hở (chấp nhận, phía máy khách không bịt kín được khi vẫn cho chạy offline): giữ câu trả lời ký, chỉ xoá các
/// lần chạy chờ xác nhận trong lúc chặn mạng → thêm `TOI_DA_OFFLINE` lượt mỗi lần xoá.
///
/// `chua_xac_nhan` tính cả lần chạy của chức năng bản này không biết (`SoLuot::so_cho_la`).
pub fn quyet_dinh_so(co_tram: bool, da_ky: Option<&TrangThaiMay>, chua_xac_nhan: u32, cn: ChucNang) -> QuyetDinh {
    if co_tram && da_ky.is_none() {
        return QuyetDinh::CanMangLanDau(cn);
    }
    if let Some(m) = da_ky {
        if m.trang_thai == TrangThai::Khoa || m.da_dung + chua_xac_nhan >= m.han {
            return QuyetDinh::HetLuot(cn);
        }
    }
    if chua_xac_nhan >= TOI_DA_OFFLINE {
        return QuyetDinh::HetLuotOffline(cn);
    }
    QuyetDinh::Cho
}

/// `quyet_dinh_so` theo danh sách lần chạy chờ xác nhận.
#[cfg(test)]
pub fn quyet_dinh(co_tram: bool, da_ky: Option<&TrangThaiMay>, cho_ghi: &[LanChay], cn: ChucNang) -> QuyetDinh {
    quyet_dinh_so(co_tram, da_ky, cho_ghi.len() as u32, cn)
}

const TEN_FILE: &str = "license_so_luot.json";
const TEN_ID: &str = "license_id_may.txt";

/// Sổ lượt trên đĩa (app thật: 1 nơi — gốc dữ liệu; test có thể truyền nhiều nơi, khi đó đọc hợp / ghi tất cả).
/// Ghi nguyên tử (file tạm + đổi tên), khoá bằng file `.lock` để nhiều cửa sổ / tiến trình không ghi đè nhau.
pub struct SoLuot {
    noi: Vec<PathBuf>,
}

#[derive(Default)]
struct NoiDung {
    lan: Vec<LanChay>,
    /// Lần chạy của chức năng bản này không biết (bản mới hơn ghi): giữ nguyên JSON khi ghi lại sổ, tính vào giới
    /// hạn offline, không gửi trạm (bản mới gửi).
    la: Vec<serde_json::Value>,
    tra_loi: Option<TraLoiKy>,
}

impl NoiDung {
    fn tu_json(v: &serde_json::Value) -> Self {
        let la = v["lan"].as_array().map_or_else(Vec::new, |ds| {
            ds.iter().filter(|l| l["ma"].is_string() && l["cn"].as_str().is_some_and(|c| ChucNang::tu_ma(c).is_none())).cloned().collect()
        });
        let lan = v["lan"].as_array().map(|ds| {
            ds.iter()
                .filter_map(|l| {
                    Some(LanChay {
                        ma: l["ma"].as_str()?.to_string(),
                        cn: ChucNang::tu_ma(l["cn"].as_str()?)?,
                        luc: l["luc"].as_str().unwrap_or_default().to_string(),
                        trang_thai: if l["trang_thai"].as_str() == Some("da_chay") { TrangThaiLan::DaChay } else { TrangThaiLan::DatCho },
                    })
                })
                .collect()
        });
        let tra_loi = v["tra_loi"]["du_lieu"].as_str().zip(v["tra_loi"]["chu_ky"].as_str()).map(|(d, c)| TraLoiKy { du_lieu: d.into(), chu_ky: c.into() });
        Self { lan: lan.unwrap_or_default(), la, tra_loi }
    }
    fn json(&self) -> serde_json::Value {
        let lan: Vec<serde_json::Value> = self
            .lan
            .iter()
            .map(|l| serde_json::json!({ "ma": l.ma, "cn": l.cn.ma(), "luc": l.luc, "trang_thai": if l.trang_thai == TrangThaiLan::DaChay { "da_chay" } else { "dat_cho" } }))
            .chain(self.la.iter().cloned())
            .collect();
        serde_json::json!({ "lan": lan, "tra_loi": self.tra_loi.as_ref().map(|t| serde_json::json!({ "du_lieu": t.du_lieu, "chu_ky": t.chu_ky })) })
    }
}

impl SoLuot {
    #[cfg(test)]
    pub fn moi(noi: Vec<PathBuf>) -> Self {
        Self { noi }
    }

    /// Sổ lượt chỉ 1 nơi: gốc dữ liệu của app (không đọc / ghi chỗ cũ cạnh file chạy). Số lượt thật nằm trên trạm;
    /// xoá sổ thì mất câu trả lời ký → `CanMangLanDau`, nên không cần nơi lưu thứ 2 để chống xoá.
    pub fn mac_dinh() -> Self {
        Self { noi: vec![crate::chung::du_lieu_an::goc_du_lieu().to_path_buf()] }
    }

    /// Đọc hợp các nơi: lần chạy gộp theo mã (DaChay thắng DatCho); câu trả lời lấy nơi đầu tiên có.
    fn doc(&self) -> NoiDung {
        let mut kq = NoiDung::default();
        for d in &self.noi {
            let Some(v) = std::fs::read_to_string(d.join(TEN_FILE)).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) else { continue };
            let n = NoiDung::tu_json(&v);
            for l in n.lan {
                match kq.lan.iter_mut().find(|x| x.ma == l.ma) {
                    Some(x) if l.trang_thai == TrangThaiLan::DaChay => x.trang_thai = TrangThaiLan::DaChay,
                    Some(_) => {}
                    None => kq.lan.push(l),
                }
            }
            for l in n.la {
                if !kq.la.iter().any(|x| x["ma"] == l["ma"]) {
                    kq.la.push(l);
                }
            }
            if kq.tra_loi.is_none() {
                kq.tra_loi = n.tra_loi;
            }
        }
        kq
    }

    fn ghi(&self, nd: &NoiDung) {
        let chu = nd.json().to_string();
        for d in &self.noi {
            let _ = std::fs::create_dir_all(d);
            let tam = d.join(format!("{TEN_FILE}.tmp"));
            if std::fs::write(&tam, &chu).is_ok() {
                let _ = std::fs::rename(&tam, d.join(TEN_FILE));
            }
        }
    }

    /// Đọc – sửa – ghi dưới khoá file (nơi đầu tiên); khoá cũ quá 10 s coi như bỏ dở.
    fn sua<R>(&self, f: impl FnOnce(&mut NoiDung) -> R) -> R {
        let khoa = self.noi.first().map(|d| d.join(format!("{TEN_FILE}.lock")));
        let mut giu = false;
        if let Some(k) = &khoa {
            let _ = std::fs::create_dir_all(k.parent().unwrap_or(Path::new(".")));
            for _ in 0..50 {
                if std::fs::OpenOptions::new().write(true).create_new(true).open(k).is_ok() {
                    giu = true;
                    break;
                }
                let cu = std::fs::metadata(k).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() > 10);
                if cu {
                    let _ = std::fs::remove_file(k);
                    continue;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let mut nd = self.doc();
        let kq = f(&mut nd);
        self.ghi(&nd);
        if let (true, Some(k)) = (giu, &khoa) {
            let _ = std::fs::remove_file(k);
        }
        kq
    }

    /// Ghi đặt chỗ **trước khi** chạy (app chết giữa chừng → lần sau vẫn tính).
    pub fn dat_cho(&self, cn: ChucNang) -> LanChay {
        let l = LanChay { ma: ngau_nhien_hex(), cn, luc: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), trang_thai: TrangThaiLan::DatCho };
        self.sua(|nd| nd.lan.push(l.clone()));
        l
    }

    /// Chạy xong: có kết quả → chờ ghi lên trạm; không có kết quả → hoàn lượt.
    pub fn xong(&self, ma: &str, co_ket_qua: bool) {
        self.sua(|nd| {
            if co_ket_qua {
                if let Some(l) = nd.lan.iter_mut().find(|l| l.ma == ma) {
                    l.trang_thai = TrangThaiLan::DaChay;
                }
            } else {
                nd.lan.retain(|l| l.ma != ma);
            }
        });
    }

    /// Trạm đã ghi các mã này → xoá đúng chúng (lần chạy khác thêm sau vẫn giữ).
    pub fn da_xac_nhan(&self, ma: &[String]) {
        self.sua(|nd| nd.lan.retain(|l| !ma.contains(&l.ma)));
    }

    /// Lần chạy trạm chưa xác nhận (đặt chỗ đang chạy hoặc sót lại cũng tính).
    pub fn cho_ghi(&self) -> Vec<LanChay> {
        self.doc().lan
    }

    /// Số lần chạy chưa xác nhận của chức năng bản này không biết (tính vào giới hạn offline).
    pub fn so_cho_la(&self) -> u32 {
        self.doc().la.len() as u32
    }

    pub fn luu_tra_loi(&self, tl: &TraLoiKy) {
        self.sua(|nd| nd.tra_loi = Some(tl.clone()));
    }

    pub fn tra_loi(&self) -> Option<TraLoiKy> {
        self.doc().tra_loi
    }
}

/// Việc của luồng gửi (1 luồng / app: không có 2 lời gọi trạm cùng lúc).
enum Viec {
    /// Ghi các lần chờ lên trạm (không có thì `kiem_tra`) rồi cập nhật câu trả lời ký.
    DongBo,
    ThongKe(&'static str, Box<dyn FnOnce(&ThongTinMay) -> serde_json::Value + Send>),
    /// Mốc: báo khi mọi việc trước đó đã xong.
    Moc(std::sync::mpsc::Sender<()>),
}

type LayIp = Box<dyn Fn() -> (String, String) + Send + Sync>;

struct Chung {
    kho: Option<Arc<dyn KhoLicense>>,
    so: SoLuot,
    ma: String,
    ten: String,
    mac: String,
    lay_ip: LayIp,
    da_ky: Mutex<Option<TrangThaiMay>>,
    /// Đặt chỗ của chính app này đang chạy (không gửi trạm khi chưa xong).
    dang_chay: Mutex<HashSet<String>>,
    /// Lần chạy xong trong phiên này (ghi trạm với nguồn "online"; còn lại là bù offline).
    xong_phien: Mutex<HashSet<String>>,
    /// Phiên này đã hỏi trạm ít nhất 1 lần (thành công hay lỗi).
    da_thu_tram: std::sync::atomic::AtomicBool,
}

impl Chung {
    /// Tên máy / MAC đọc 1 lần; IP đọc lại mỗi lời gọi (máy có thể đã chuyển mạng). Chỉ gọi ở luồng gửi (chờ đọc model).
    fn may(&self) -> ThongTinMay {
        let (ip_noi_bo, ip_public) = (self.lay_ip)();
        ThongTinMay { ma: self.ma.clone(), ten: self.ten.clone(), mac: self.mac.clone(), ip_noi_bo, ip_public, phien_ban: env!("CARGO_PKG_VERSION").into(), model: crate::chung::may_tinh::mo_ta_cho(std::time::Duration::from_secs(10)) }
    }

    fn nhan(&self, kq: &KetQuaTram) {
        self.so.luu_tra_loi(&kq.ky);
        *self.da_ky.lock().unwrap() = Some(kq.may);
        self.so.da_xac_nhan(&kq.da_ghi);
    }

    /// Lỗi → giữ nguyên sổ, lần sau gửi lại (trạm chống trùng theo mã lần).
    fn dong_bo(&self) {
        self.dong_bo_trong();
        self.da_thu_tram.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn dong_bo_trong(&self) {
        let Some(kho) = &self.kho else { return };
        let may = self.may();
        // Đọc sổ dưới khoá `dang_chay`: đặt chỗ vừa ghi đĩa luôn đã nằm trong `dang_chay` (xem `bat_dau`)
        let cho: Vec<LanChay> = {
            let dang = self.dang_chay.lock().unwrap();
            self.so.cho_ghi().into_iter().filter(|l| l.trang_thai == TrangThaiLan::DaChay || !dang.contains(&l.ma)).collect()
        };
        if cho.is_empty() {
            if let Ok(kq) = kho.kiem_tra(&may) {
                self.nhan(&kq);
            }
            return;
        }
        // Lô riêng cho chức năng mã mới: trạm chưa nâng cấp từ chối cả lô có mã lạ, không được kéo theo lượt cũ.
        // Lô cũ gửi trước; lô mới lỗi thì lượt mới nằm lại sổ, gửi lại ở lần đồng bộ sau.
        let (moi, cu): (Vec<LanChay>, Vec<LanChay>) = cho.into_iter().partition(|l| l.cn.la_ma_moi());
        for nhom in [cu, moi] {
            for phan in nhom.chunks(TOI_DA_LAN_MOI_LOI_GOI) {
                let online = self.xong_phien.lock().unwrap().clone();
                match kho.ghi_lan(&may, phan, &online) {
                    Ok(kq) => self.nhan(&kq),
                    // Mất mạng / trạm lỗi: dừng hẳn. Lỗi do mã lạ chỉ có ở lô mới (gửi sau cùng) nên không chặn lô cũ.
                    Err(_) if nhom.first().is_some_and(|l| l.cn.la_ma_moi()) => break,
                    Err(_) => return,
                }
            }
        }
    }
}

/// Trạm nhận tối đa 3 lần mỗi lời gọi (1 vừa chạy + bù offline).
const TOI_DA_LAN_MOI_LOI_GOI: usize = 3;

/// License của app: quyết định tức thì (không chờ mạng) + 1 luồng gửi lên trạm.
pub struct KiemTra {
    chung: Arc<Chung>,
    viec: Mutex<std::sync::mpsc::Sender<Viec>>,
}

impl KiemTra {
    pub fn moi(kho: Option<Arc<dyn KhoLicense>>, so: SoLuot, ma: String, ten: String, mac: String, lay_ip: LayIp) -> Self {
        let da_ky = so.tra_loi().zip(kho.as_ref()).and_then(|(tl, k)| k.doc_da_luu(&tl, &ma));
        let chung = Arc::new(Chung { kho, so, ma, ten, mac, lay_ip, da_ky: Mutex::new(da_ky), dang_chay: Mutex::default(), xong_phien: Mutex::default(), da_thu_tram: Default::default() });
        let (gui, nhan) = std::sync::mpsc::channel::<Viec>();
        let c = Arc::clone(&chung);
        std::thread::spawn(move || {
            for v in nhan {
                match v {
                    Viec::DongBo => c.dong_bo(),
                    Viec::ThongKe(hd, soan) => {
                        if let Some(kho) = &c.kho {
                            let may = c.may();
                            let _ = kho.thong_ke(&may, hd, soan(&may));
                        }
                    }
                    Viec::Moc(xong) => {
                        let _ = xong.send(());
                    }
                }
            }
        });
        KiemTra { chung, viec: Mutex::new(gui) }
    }

    /// Trạm thật + sổ lượt thật, dùng chung cả app.
    pub(crate) fn that() -> Arc<KiemTra> {
        static KT: OnceLock<Arc<KiemTra>> = OnceLock::new();
        KT.get_or_init(|| {
            let kho = crate::chung::tram::KhoTram::moi().map(|k| Arc::new(k) as Arc<dyn KhoLicense>);
            use crate::chung::telegram::{dia_chi_mac, ip_noi_bo, ip_public, ten_pc};
            Arc::new(KiemTra::moi(kho, SoLuot::mac_dinh(), ma_may(), ten_pc(), dia_chi_mac(), Box::new(|| (ip_noi_bo(), ip_public()))))
        })
        .clone()
    }

    /// Kho giả hạn mức lớn + sổ lượt trong thư mục tạm riêng: test không gọi trạm thật, không đụng sổ thật.
    #[cfg(test)]
    pub fn gia(kho: Arc<crate::chung::tram::KhoGia>) -> Arc<KiemTra> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static DEM: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("dema4_kiem_tra_{}_{}", std::process::id(), DEM.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        Arc::new(KiemTra::moi(Some(kho), SoLuot::moi(vec![d]), "SM-0000-0000-0001".into(), "PC-TEST".into(), "AA:BB".into(), Box::new(|| ("?".into(), "?".into()))))
    }

    /// Mặc định của giao diện: app thật dùng trạm thật; test dùng kho giả hạn mức lớn.
    pub fn mac_dinh() -> Arc<KiemTra> {
        #[cfg(test)]
        return KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(1_000_000)));
        #[cfg(not(test))]
        KiemTra::that()
    }

    pub fn ma_may(&self) -> &str {
        &self.chung.ma
    }

    pub fn ten_pc(&self) -> &str {
        &self.chung.ten
    }

    pub fn mac(&self) -> &str {
        &self.chung.mac
    }

    /// (đã dùng, hạn mức) theo trả lời ký gần nhất của trạm (không đọc đĩa — gọi được mỗi khung hình); chưa có → None.
    pub fn luot(&self) -> Option<(u32, u32)> {
        self.chung.da_ky.lock().unwrap().map(|m| (m.da_dung, m.han))
    }

    fn gui(&self, v: Viec) {
        let _ = self.viec.lock().unwrap().send(v);
    }

    /// Quyết định tức thì trên câu trả lời ký gần nhất + sổ lượt (không gọi mạng).
    pub fn quyet_dinh(&self, cn: ChucNang) -> QuyetDinh {
        let c = &self.chung;
        let chua_xac_nhan = c.so.cho_ghi().len() as u32 + c.so.so_cho_la();
        quyet_dinh_so(c.kho.is_some(), c.da_ky.lock().unwrap().as_ref(), chua_xac_nhan, cn)
    }

    /// Được chạy → ghi đặt chỗ lên đĩa **trước khi** chạy; hết lượt → lý do để hiện popup.
    pub fn bat_dau(&self, cn: ChucNang) -> Result<LanChay, QuyetDinh> {
        // Chưa có trả lời ký hợp lệ (máy mới, hoặc file trên đĩa bị xoá / sửa) mà phiên này chưa hỏi trạm:
        // chờ trạm rồi mới quyết định, để xoá file không mở thêm lượt. Mất mạng thật → luật offline.
        // Thường không phải chờ: mở app đã hỏi trạm (`mo_app`).
        let c = &self.chung;
        if c.kho.is_some() && !c.da_thu_tram.load(std::sync::atomic::Ordering::SeqCst) && c.da_ky.lock().unwrap().is_none() {
            self.gui(Viec::DongBo);
            let _ = self.moc().recv_timeout(std::time::Duration::from_secs(20));
        }
        match self.quyet_dinh(cn) {
            QuyetDinh::Cho => {
                // Ghi đĩa + đánh dấu đang chạy cùng 1 khoá: luồng gửi không thấy đặt chỗ này như lần bỏ dở
                let mut dang = self.chung.dang_chay.lock().unwrap();
                let lan = self.chung.so.dat_cho(cn);
                dang.insert(lan.ma.clone());
                Ok(lan)
            }
            qd => Err(qd),
        }
    }

    /// Chạy xong: có kết quả → tính lượt + ghi lên trạm ở luồng nền; không có → hoàn lượt.
    pub fn ket_thuc(&self, lan: &LanChay, co_ket_qua: bool) {
        self.chung.so.xong(&lan.ma, co_ket_qua);
        self.chung.dang_chay.lock().unwrap().remove(&lan.ma);
        if co_ket_qua {
            self.chung.xong_phien.lock().unwrap().insert(lan.ma.clone());
            self.gui(Viec::DongBo);
        }
    }

    /// Mở app: hỏi trạm + ghi bù các lần chạy offline.
    pub fn mo_app(&self) {
        self.gui(Viec::DongBo);
    }

    /// Nút Kiểm tra lại: hỏi trạm; nhận tín hiệu khi xong (nơi gọi chờ tối đa 8 s rồi `quyet_dinh` lại).
    pub fn kiem_tra_lai(&self) -> std::sync::mpsc::Receiver<()> {
        self.gui(Viec::DongBo);
        self.moc()
    }

    /// Báo khi mọi việc đã xếp trước đó xong (dòng lệnh chờ ghi trạm trước khi thoát).
    pub fn moc(&self) -> std::sync::mpsc::Receiver<()> {
        let (gui, nhan) = std::sync::mpsc::channel();
        self.gui(Viec::Moc(gui));
        nhan
    }

    /// Gửi số liệu thống kê ở luồng gửi; false khi chưa có trạm (popup không hiện dòng "đã ghi lại").
    pub fn thong_ke(&self, hanh_dong: &'static str, soan: impl FnOnce(&ThongTinMay) -> serde_json::Value + Send + 'static) -> bool {
        if self.chung.kho.is_none() {
            return false;
        }
        // Lúc chạy xong lấy ngay tại đây: luồng gửi có thể gửi muộn (xếp sau đồng bộ lượt, mạng chậm), trạm ghi giờ này vào tin
        let xong_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        self.gui(Viec::ThongKe(
            hanh_dong,
            Box::new(move |may| {
                let mut v = soan(may);
                if let serde_json::Value::Object(m) = &mut v {
                    m.insert("xong_ms".into(), xong_ms.into());
                }
                v
            }),
        ));
        true
    }

    /// Gửi ngay lên trạm và chờ kết quả (gọi từ luồng nền; dùng cho sao lưu cần biết lỗi để thử lại).
    pub fn gui_ngay(&self, hanh_dong: &str, them: serde_json::Value) -> Result<(), String> {
        let kho = self.chung.kho.as_ref().ok_or("chưa có trạm")?;
        kho.thong_ke(&self.chung.may(), hanh_dong, them)
    }

    /// Có trạm để gửi thống kê / sao lưu.
    pub fn co_tram(&self) -> bool {
        self.chung.kho.is_some()
    }
}

/// ID ngẫu nhiên dự phòng khi không đọc được ID hệ điều hành: tạo 1 lần, lưu trong `thu_muc`.
fn id_du_phong(thu_muc: &Path) -> String {
    let p = thu_muc.join(TEN_ID);
    if let Some(s) = std::fs::read_to_string(&p).ok().map(|s| s.trim().to_string()).filter(|s| s.len() == 32) {
        return s;
    }
    let id = ngau_nhien_hex();
    let _ = std::fs::create_dir_all(thu_muc);
    let _ = std::fs::write(&p, &id);
    id
}

#[cfg(test)]
mod tests;
