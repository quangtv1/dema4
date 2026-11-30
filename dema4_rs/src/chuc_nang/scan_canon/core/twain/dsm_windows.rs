//! `Dsm` thật trên Windows: nạp `TWAINDSM.dll` lúc chạy, gọi `DSM_Entry` theo đặc tả TWAIN 2.x,
//! cửa sổ ẩn làm cửa sổ cha và bơm thông điệp để nhận `MSG_XFERREADY` / `MSG_CLOSEDSREQ`.
//!
//! Mọi khối `unsafe` ở file này ghi lý do ở `// SAFETY:`. Toàn bộ chạy trên một luồng (luồng chính của tiến trình con),
//! vì DSM và DS gắn với luồng đã mở DSM.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE, HWND};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WS_POPUP};

use super::ffi::*;
use super::may_trang_thai::{Cap, Dsm, DuLieu, GiaTri, SuKienDs, ThongTinAnh};
use crate::chuc_nang::scan_canon::core::may_quet::LoiQuet;

const NHIP_CHO: Duration = Duration::from_millis(5);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct DsmWindows {
    dll: HMODULE,
    entry: DsmEntryProc,
    /// Danh tính ứng dụng; địa chỉ phải ổn định suốt phiên (DSM giữ con trỏ), nên đặt trong `Box`.
    ung_dung: Box<TwIdentity>,
    ds: Box<TwIdentity>,
    ds_mo: bool,
    danh_sach: Vec<TwIdentity>,
    cua_so: HWND,
    diem_vao: Option<TwEntryPoint>,
}

impl DsmWindows {
    /// Nạp DSM và tạo cửa sổ ẩn. Thiếu `TWAINDSM.dll` → `KhongCoDsm`.
    pub fn moi() -> Result<Self, LoiQuet> {
        let ten = wide("TWAINDSM.dll");
        // SAFETY: `ten` là chuỗi UTF-16 kết thúc bằng 0, sống tới hết lời gọi.
        let dll = unsafe { LoadLibraryW(ten.as_ptr()) };
        if dll.is_null() {
            return Err(LoiQuet::KhongCoDsm);
        }
        // SAFETY: `dll` là module hợp lệ vừa nạp; tên hàm kết thúc bằng 0.
        let ham = unsafe { GetProcAddress(dll, c"DSM_Entry".as_ptr().cast()) };
        let Some(ham) = ham else {
            // SAFETY: `dll` hợp lệ, không còn dùng.
            unsafe { FreeLibrary(dll) };
            return Err(LoiQuet::KhongCoDsm);
        };
        // SAFETY: `DSM_Entry` do đặc tả TWAIN định nghĩa là `TW_UINT16 DSM_Entry(pTW_IDENTITY, pTW_IDENTITY, TW_UINT32, TW_UINT16, TW_UINT16, TW_MEMREF)`
        // với quy ước gọi của hệ thống; hai kiểu con trỏ hàm cùng kích thước và ABI.
        let entry = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, DsmEntryProc>(ham) };

        let lop = wide("STATIC");
        let rong = wide("");
        // SAFETY: lớp "STATIC" có sẵn của hệ thống; các chuỗi kết thúc bằng 0; không cần thủ tục cửa sổ riêng.
        let cua_so = unsafe { CreateWindowExW(0, lop.as_ptr(), rong.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), GetModuleHandleW(null()), null()) };
        if cua_so.is_null() {
            // SAFETY: `dll` hợp lệ, không còn dùng.
            unsafe { FreeLibrary(dll) };
            return Err(LoiQuet::Khac("Không tạo được cửa sổ ẩn cho TWAIN.".into()));
        }
        // SAFETY: cấu trúc chỉ gồm số nguyên và mảng byte: toàn số 0 là giá trị hợp lệ.
        let mut ung_dung: Box<TwIdentity> = Box::new(unsafe { zeroed() });
        ung_dung.version = TwVersion { major_num: 1, minor_num: 0, language: TWLG_ENGLISH_USA, country: TWCY_USA, info: str32("sohoa-sm") };
        ung_dung.protocol_major = TWON_PROTOCOLMAJOR;
        ung_dung.protocol_minor = TWON_PROTOCOLMINOR;
        ung_dung.supported_groups = DF_APP2 | DG_CONTROL | DG_IMAGE;
        ung_dung.manufacturer = str32("Sao Mai");
        ung_dung.product_family = str32("sohoa-sm");
        ung_dung.product_name = str32("sohoa-sm Scan");
        // SAFETY: như trên.
        let ds: Box<TwIdentity> = Box::new(unsafe { zeroed() });
        Ok(Self { dll, entry, ung_dung, ds, ds_mo: false, danh_sach: Vec::new(), cua_so, diem_vao: None })
    }

    fn ds_ptr(&mut self) -> *mut TwIdentity {
        if self.ds_mo {
            &mut *self.ds
        } else {
            null_mut()
        }
    }

    fn goi_dsm(&mut self, dich: *mut TwIdentity, dg: u32, dat: u16, msg: u16, du_lieu: *mut c_void) -> u16 {
        // SAFETY: `entry` là `DSM_Entry` lấy từ DLL còn nạp; `ung_dung` sống suốt phiên; `dich` là null hoặc trỏ `ds` / danh tính do DSM trả;
        // `du_lieu` trỏ cấu trúc đúng kiểu của bộ ba (dg, dat, msg) và sống tới hết lời gọi, do từng nhánh của `goi` bảo đảm.
        unsafe { (self.entry)(&mut *self.ung_dung, dich, dg, dat, msg, du_lieu) }
    }

    /// Mã điều kiện (TWCC) của lời gọi vừa thất bại.
    fn ma_dieu_kien(&mut self, dich: *mut TwIdentity) -> u16 {
        let mut tt = TwStatus { condition_code: 0, data: 0 };
        let rc = self.goi_dsm(dich, DG_CONTROL, DAT_STATUS, MSG_GET, &mut tt as *mut TwStatus as *mut c_void);
        if rc == TWRC_SUCCESS {
            tt.condition_code
        } else {
            0
        }
    }

    /// Lấy các hàm cấp phát bộ nhớ của DSM (dùng cho vật chứa CAP).
    fn lay_diem_vao(&mut self) {
        // SAFETY: cấu trúc chỉ có số nguyên và `Option<fn>`: toàn số 0 hợp lệ (None).
        let mut ep: TwEntryPoint = unsafe { zeroed() };
        ep.size = size_of::<TwEntryPoint>() as u32;
        let rc = self.goi_dsm(null_mut(), DG_CONTROL, DAT_ENTRYPOINT, MSG_GET, &mut ep as *mut TwEntryPoint as *mut c_void);
        // Sao chép từng trường ra biến: không được lấy tham chiếu tới trường của cấu trúc pack(2)
        let (phat, giai_phong, khoa, mo_khoa) = (ep.dsm_mem_allocate, ep.dsm_mem_free, ep.dsm_mem_lock, ep.dsm_mem_unlock);
        if rc == TWRC_SUCCESS && phat.is_some() && giai_phong.is_some() && khoa.is_some() && mo_khoa.is_some() {
            self.diem_vao = Some(ep);
        }
    }

    /// `MSG_SET` / `MSG_GETCURRENT` một CAP dạng một giá trị.
    fn goi_cap(&mut self, msg: u16, cap: &mut Cap) -> (u16, Option<u16>) {
        let Some(ep) = self.diem_vao else { return (TWRC_FAILURE, Some(TWCC_BADCAP)) };
        let (Some(cap_phat), Some(giai_phong), Some(khoa), Some(mo_khoa)) = (ep.dsm_mem_allocate, ep.dsm_mem_free, ep.dsm_mem_lock, ep.dsm_mem_unlock) else {
            return (TWRC_FAILURE, Some(TWCC_BADCAP));
        };
        let ds = self.ds_ptr();
        let mut vc = TwCapability { cap: cap.ma, con_type: TWON_ONEVALUE, h_container: null_mut() };
        if msg == MSG_SET {
            let (kieu, gia_tri) = ma_hoa_gia_tri(cap.gia_tri);
            // SAFETY: các hàm cấp phát / khoá lấy từ DSM; vùng nhớ đủ cho một `TwOneValue`, ghi không cần căn lề (pack 2).
            unsafe {
                let h = cap_phat(size_of::<TwOneValue>() as u32);
                if h.is_null() {
                    return (TWRC_FAILURE, Some(TWCC_BADCAP));
                }
                let p = khoa(h) as *mut TwOneValue;
                if p.is_null() {
                    giai_phong(h);
                    return (TWRC_FAILURE, Some(TWCC_BADCAP));
                }
                p.write_unaligned(TwOneValue { item_type: kieu, item: gia_tri });
                mo_khoa(h);
                vc.h_container = h;
            }
        }
        let rc = self.goi_dsm(ds, DG_CONTROL, DAT_CAPABILITY, msg, &mut vc as *mut TwCapability as *mut c_void);
        let h = vc.h_container;
        if !h.is_null() {
            if msg == MSG_GETCURRENT && rc == TWRC_SUCCESS && vc.con_type == TWON_ONEVALUE {
                // SAFETY: DS trả vật chứa `TW_ONEVALUE` do DSM cấp; khoá, đọc không cần căn lề, mở khoá.
                unsafe {
                    let p = khoa(h) as *const TwOneValue;
                    if !p.is_null() {
                        let v = p.read_unaligned();
                        cap.gia_tri = giai_ma_gia_tri(v.item_type, v.item, cap.gia_tri);
                    }
                    mo_khoa(h);
                }
            }
            // SAFETY: vật chứa thuộc về ứng dụng sau lời gọi (do ta cấp khi SET, do DS cấp khi GET): giải phóng đúng một lần.
            unsafe { giai_phong(h) };
        }
        let cc = (rc == TWRC_FAILURE).then(|| self.ma_dieu_kien(ds));
        (rc, cc)
    }
}

/// Giá trị CAP → (kiểu phần tử, `Item` 32 bit). Kiểu nhỏ hơn 32 bit nằm ở các bit thấp; FIX32 gói (nguyên | phân << 16).
fn ma_hoa_gia_tri(g: GiaTri) -> (u16, u32) {
    match g {
        GiaTri::Bool(b) => (TWTY_BOOL, u32::from(b)),
        GiaTri::U16(v) => (TWTY_UINT16, u32::from(v)),
        GiaTri::I16(v) => (TWTY_INT16, v as i32 as u32),
        GiaTri::Fix32(v) => {
            let f = fix32_tu_f32(v);
            let (w, fr) = (f.whole, f.frac);
            (TWTY_FIX32, u32::from(w as u16) | (u32::from(fr) << 16))
        }
    }
}

fn giai_ma_gia_tri(kieu: u16, item: u32, cu: GiaTri) -> GiaTri {
    match kieu {
        TWTY_BOOL => GiaTri::Bool(item & 0xffff != 0),
        TWTY_UINT16 => GiaTri::U16(item as u16),
        TWTY_INT16 => GiaTri::I16(item as i16),
        TWTY_FIX32 => GiaTri::Fix32(fix32_ra_f32(TwFix32 { whole: item as u16 as i16, frac: (item >> 16) as u16 })),
        _ => cu,
    }
}

impl Dsm for DsmWindows {
    fn goi(&mut self, dg: u32, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16, Option<u16>) {
        // DSM nhận (dest = null) các lệnh về DSM / danh tính; còn lại gửi tới DS đang mở
        let (rc, dich) = match (dat, du_lieu) {
            (DAT_PARENT, _) => {
                let mut h = self.cua_so;
                let rc = self.goi_dsm(null_mut(), dg, dat, msg, &mut h as *mut HWND as *mut c_void);
                if rc == TWRC_SUCCESS && msg == MSG_OPENDSM {
                    self.lay_diem_vao();
                }
                (rc, null_mut())
            }
            (DAT_IDENTITY, DuLieu::DinhDanh(d)) => match msg {
                MSG_GETFIRST | MSG_GETNEXT => {
                    if msg == MSG_GETFIRST {
                        self.danh_sach.clear();
                    }
                    // SAFETY: cấu trúc số nguyên / mảng byte: toàn số 0 hợp lệ.
                    let mut id: TwIdentity = unsafe { zeroed() };
                    let rc = self.goi_dsm(null_mut(), dg, dat, msg, &mut id as *mut TwIdentity as *mut c_void);
                    if rc == TWRC_SUCCESS {
                        let ten = id.product_name;
                        d.ten = str32_ra_chuoi(&ten);
                        self.danh_sach.push(id);
                    }
                    (rc, null_mut())
                }
                MSG_OPENDS => {
                    let tim = self.danh_sach.iter().find(|i| {
                        let ten = i.product_name;
                        str32_ra_chuoi(&ten) == d.ten
                    });
                    let Some(id) = tim.copied() else { return (TWRC_FAILURE, Some(TWCC_NODS)) };
                    *self.ds = id;
                    let ds: *mut TwIdentity = &mut *self.ds;
                    let rc = self.goi_dsm(null_mut(), dg, dat, msg, ds as *mut c_void);
                    self.ds_mo = rc == TWRC_SUCCESS;
                    (rc, null_mut())
                }
                MSG_CLOSEDS => {
                    let ds: *mut TwIdentity = &mut *self.ds;
                    let rc = self.goi_dsm(null_mut(), dg, dat, msg, ds as *mut c_void);
                    self.ds_mo = false;
                    (rc, null_mut())
                }
                _ => return (TWRC_FAILURE, Some(TWCC_BADCAP)),
            },
            (DAT_CAPABILITY, DuLieu::Cap(c)) => return self.goi_cap(msg, c),
            (DAT_USERINTERFACE, DuLieu::GiaoDien { hien }) => {
                let mut ui = TwUserInterface { show_ui: u16::from(hien), modal_ui: 0, h_parent: self.cua_so };
                let ds = self.ds_ptr();
                (self.goi_dsm(ds, dg, dat, msg, &mut ui as *mut TwUserInterface as *mut c_void), ds)
            }
            (DAT_SETUPFILEXFER, DuLieu::TepXfer { duong_dan, dinh_dang }) => {
                let Some(ten) = ten_ansi(duong_dan) else { return (TWRC_FAILURE, Some(TWCC_FILEWRITEERROR)) };
                let mut sf = TwSetupFileXfer { file_name: ten, format: dinh_dang, v_ref_num: 0 };
                let ds = self.ds_ptr();
                (self.goi_dsm(ds, dg, dat, msg, &mut sf as *mut TwSetupFileXfer as *mut c_void), ds)
            }
            (DAT_PENDINGXFERS, DuLieu::Cho(dem)) => {
                let mut px = TwPendingXfers { count: 0, eoj: 0 };
                let ds = self.ds_ptr();
                let rc = self.goi_dsm(ds, dg, dat, msg, &mut px as *mut TwPendingXfers as *mut c_void);
                *dem = px.count;
                (rc, ds)
            }
            (DAT_IMAGEINFO, DuLieu::ThongTinAnh(t)) => {
                // SAFETY: cấu trúc số nguyên: toàn số 0 hợp lệ.
                let mut ii: TwImageInfo = unsafe { zeroed() };
                let ds = self.ds_ptr();
                let rc = self.goi_dsm(ds, dg, dat, msg, &mut ii as *mut TwImageInfo as *mut c_void);
                if rc == TWRC_SUCCESS {
                    let (rong, cao, xr) = (ii.image_width, ii.image_length, ii.x_resolution);
                    *t = ThongTinAnh { rong: rong.max(0) as u32, cao: cao.max(0) as u32, dpi: fix32_ra_f32(xr).round().max(0.0) as u32 };
                }
                (rc, ds)
            }
            (DAT_IMAGEFILEXFER, _) => {
                let ds = self.ds_ptr();
                (self.goi_dsm(ds, dg, dat, msg, null_mut()), ds)
            }
            _ => return (TWRC_FAILURE, Some(TWCC_BADCAP)),
        };
        let cc = (rc == TWRC_FAILURE).then(|| self.ma_dieu_kien(dich));
        (rc, cc)
    }

    fn cho_su_kien(&mut self, het_han: Duration) -> Option<SuKienDs> {
        let han = Instant::now() + het_han;
        loop {
            // SAFETY: MSG là cấu trúc số nguyên / con trỏ: toàn số 0 hợp lệ.
            let mut tin: MSG = unsafe { zeroed() };
            // SAFETY: `tin` hợp lệ; lấy thông điệp của luồng hiện tại (cửa sổ ẩn của ta và của DS).
            let co_tin = unsafe { PeekMessageW(&mut tin, null_mut(), 0, 0, PM_REMOVE) } != 0;
            if co_tin {
                let mut sk = TwEvent { p_event: &mut tin as *mut MSG as *mut c_void, tw_message: 0 };
                let ds = self.ds_ptr();
                let rc = self.goi_dsm(ds, DG_CONTROL, DAT_EVENT, MSG_PROCESSEVENT, &mut sk as *mut TwEvent as *mut c_void);
                if rc == TWRC_DSEVENT {
                    match sk.tw_message {
                        MSG_XFERREADY => return Some(SuKienDs::XferReady),
                        MSG_CLOSEDSREQ => return Some(SuKienDs::CloseDsReq),
                        MSG_DEVICEEVENT => return Some(SuKienDs::DeviceEvent),
                        _ => {}
                    }
                } else {
                    // SAFETY: `tin` là thông điệp vừa lấy, DS không nhận; chuyển cho thủ tục cửa sổ như thường.
                    unsafe {
                        TranslateMessage(&tin);
                        DispatchMessageW(&tin);
                    }
                }
                if Instant::now() >= han {
                    return None;
                }
                continue;
            }
            if Instant::now() >= han {
                return None;
            }
            std::thread::sleep(NHIP_CHO);
        }
    }
}

impl Drop for DsmWindows {
    fn drop(&mut self) {
        // SAFETY: cửa sổ và DLL do `moi` tạo, còn hợp lệ; `PhienTwain::dong` đã đóng DSM trước khi bỏ DsmWindows.
        unsafe {
            DestroyWindow(self.cua_so);
            FreeLibrary(self.dll);
        }
    }
}

/// Đường dẫn → `TW_STR255` ANSI. Đường dẫn có ký tự ngoài ASCII hoặc quá dài → `None` (`duong_dan_ghi` đã tránh trường hợp này).
fn ten_ansi(p: &Path) -> Option<[u8; 256]> {
    let s = p.to_str().filter(|s| s.is_ascii() && s.len() < 256)?;
    let mut r = [0u8; 256];
    r[..s.len()].copy_from_slice(s.as_bytes());
    Some(r)
}
