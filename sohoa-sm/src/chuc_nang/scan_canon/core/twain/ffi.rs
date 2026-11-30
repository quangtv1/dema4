//! Hằng số và cấu trúc dữ liệu TWAIN 2.x theo đặc tả (twain.org, tệp tiêu đề `twain.h` do TWAIN Working Group
//! phát hành, BSD). Chỉ chép tên hằng, giá trị và bố cục cấu trúc cần dùng; không có logic ở đây.
//!
//! Cấu trúc bố trí `pack(2)` như tiêu đề gốc trên Windows (cả 32 lẫn 64 bit). Kiểu `TW_STR*` dùng byte ANSI.
//! Không có khối `unsafe` nào ở file này: chỉ định nghĩa kiểu. Mọi lời gọi DSM nằm ở `dsm_windows.rs`.

// DG_ (nhóm dữ liệu)
pub const DG_CONTROL: u32 = 0x0001;
pub const DG_IMAGE: u32 = 0x0002;
// DF_ (cờ nhóm hỗ trợ trong TW_IDENTITY)
pub const DF_APP2: u32 = 0x2000_0000;

// DAT_
pub const DAT_CAPABILITY: u16 = 0x0001;
pub const DAT_EVENT: u16 = 0x0002;
pub const DAT_IDENTITY: u16 = 0x0003;
pub const DAT_PARENT: u16 = 0x0004;
pub const DAT_PENDINGXFERS: u16 = 0x0005;
pub const DAT_SETUPFILEXFER: u16 = 0x0007;
pub const DAT_STATUS: u16 = 0x0008;
pub const DAT_USERINTERFACE: u16 = 0x0009;
pub const DAT_IMAGEINFO: u16 = 0x0101;
pub const DAT_IMAGEFILEXFER: u16 = 0x0105;
pub const DAT_ENTRYPOINT: u16 = 0x0403;

// MSG_
pub const MSG_GET: u16 = 0x0001;
pub const MSG_GETCURRENT: u16 = 0x0002;
pub const MSG_GETFIRST: u16 = 0x0004;
pub const MSG_GETNEXT: u16 = 0x0005;
pub const MSG_SET: u16 = 0x0006;
pub const MSG_RESET: u16 = 0x0007;
pub const MSG_XFERREADY: u16 = 0x0101;
pub const MSG_CLOSEDSREQ: u16 = 0x0102;
pub const MSG_DEVICEEVENT: u16 = 0x0104;
pub const MSG_OPENDSM: u16 = 0x0301;
pub const MSG_CLOSEDSM: u16 = 0x0302;
pub const MSG_OPENDS: u16 = 0x0401;
pub const MSG_CLOSEDS: u16 = 0x0402;
pub const MSG_DISABLEDS: u16 = 0x0501;
pub const MSG_ENABLEDS: u16 = 0x0502;
pub const MSG_PROCESSEVENT: u16 = 0x0601;
pub const MSG_ENDXFER: u16 = 0x0701;
pub const MSG_STOPFEEDER: u16 = 0x0702;

// TWRC_ (mã trả về)
pub const TWRC_SUCCESS: u16 = 0;
pub const TWRC_FAILURE: u16 = 1;
pub const TWRC_CHECKSTATUS: u16 = 2;
pub const TWRC_CANCEL: u16 = 3;
pub const TWRC_DSEVENT: u16 = 4;
pub const TWRC_NOTDSEVENT: u16 = 5;
pub const TWRC_XFERDONE: u16 = 6;
pub const TWRC_ENDOFLIST: u16 = 7;

// TWCC_ (mã điều kiện)
pub const TWCC_SUCCESS: u16 = 0;
pub const TWCC_NODS: u16 = 3;
pub const TWCC_BADCAP: u16 = 6;
pub const TWCC_SEQERROR: u16 = 11;
pub const TWCC_CAPUNSUPPORTED: u16 = 13;
pub const TWCC_CAPBADOPERATION: u16 = 14;
pub const TWCC_CAPSEQERROR: u16 = 15;
pub const TWCC_PAPERJAM: u16 = 20;
pub const TWCC_PAPERDOUBLEFEED: u16 = 21;
pub const TWCC_FILEWRITEERROR: u16 = 22;
pub const TWCC_CHECKDEVICEONLINE: u16 = 23;
pub const TWCC_NOMEDIA: u16 = 29;

// CAP_ / ICAP_
pub const CAP_XFERCOUNT: u16 = 0x0001;
pub const ICAP_COMPRESSION: u16 = 0x0100;
pub const ICAP_PIXELTYPE: u16 = 0x0101;
pub const ICAP_UNITS: u16 = 0x0102;
pub const ICAP_XFERMECH: u16 = 0x0103;
pub const CAP_FEEDERENABLED: u16 = 0x1002;
pub const CAP_FEEDERLOADED: u16 = 0x1003;
pub const CAP_INDICATORS: u16 = 0x100b;
pub const CAP_AUTOSCAN: u16 = 0x1010;
pub const CAP_DUPLEXENABLED: u16 = 0x1013;
pub const CAP_DOUBLEFEEDDETECTION: u16 = 0x103f;
pub const CAP_DOUBLEFEEDDETECTIONRESPONSE: u16 = 0x1042;
pub const ICAP_IMAGEFILEFORMAT: u16 = 0x110c;
pub const ICAP_XRESOLUTION: u16 = 0x1118;
pub const ICAP_YRESOLUTION: u16 = 0x1119;
pub const ICAP_SUPPORTEDSIZES: u16 = 0x1122;
pub const ICAP_AUTODISCARDBLANKPAGES: u16 = 0x1134;
pub const ICAP_AUTOMATICBORDERDETECTION: u16 = 0x1150;
pub const ICAP_AUTOMATICDESKEW: u16 = 0x1151;
pub const ICAP_JPEGQUALITY: u16 = 0x1153;
pub const ICAP_AUTOSIZE: u16 = 0x1156;

// TWON_ (kiểu vật chứa), TWTY_ (kiểu phần tử)
pub const TWON_ONEVALUE: u16 = 5;
pub const TWTY_INT16: u16 = 0x0001;
pub const TWTY_UINT16: u16 = 0x0004;
pub const TWTY_BOOL: u16 = 0x0006;
pub const TWTY_FIX32: u16 = 0x0007;

// Giá trị của từng CAP
pub const TWSX_FILE: u16 = 1;
pub const TWFF_JFIF: u16 = 4;
pub const TWCP_JPEG: u16 = 6;
pub const TWPT_GRAY: u16 = 1;
pub const TWPT_RGB: u16 = 2;
pub const TWUN_INCHES: u16 = 0;
pub const TWBP_DISABLE: i16 = -2;
pub const TWAS_NONE: u16 = 0;
pub const TWAS_AUTO: u16 = 1;
// ICAP_SUPPORTEDSIZES (TWSS_): không cố định khổ / A4 (TWSS_A4LETTER) / A3
pub const TWSS_NONE: u16 = 0;
pub const TWSS_A4: u16 = 1;
pub const TWSS_A3: u16 = 11;
pub const TWDF_ULTRASONIC: u16 = 0;
pub const TWDP_STOP: u16 = 0;

pub const TWON_PROTOCOLMAJOR: u16 = 2;
pub const TWON_PROTOCOLMINOR: u16 = 5;
pub const TWLG_ENGLISH_USA: u16 = 13;
pub const TWCY_USA: u16 = 1;

pub type Str32 = [u8; 34];

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwVersion {
    pub major_num: u16,
    pub minor_num: u16,
    pub language: u16,
    pub country: u16,
    pub info: Str32,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwIdentity {
    pub id: u32,
    pub version: TwVersion,
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub supported_groups: u32,
    pub manufacturer: Str32,
    pub product_family: Str32,
    pub product_name: Str32,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwFix32 {
    pub whole: i16,
    pub frac: u16,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwCapability {
    pub cap: u16,
    pub con_type: u16,
    /// `TW_HANDLE` (con trỏ) do DSM cấp.
    pub h_container: *mut core::ffi::c_void,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwOneValue {
    pub item_type: u16,
    pub item: u32,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwPendingXfers {
    pub count: u16,
    pub eoj: u32,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwSetupFileXfer {
    pub file_name: [u8; 256],
    pub format: u16,
    pub v_ref_num: i16,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwImageInfo {
    pub x_resolution: TwFix32,
    pub y_resolution: TwFix32,
    pub image_width: i32,
    pub image_length: i32,
    pub samples_per_pixel: i16,
    pub bits_per_sample: [i16; 8],
    pub bits_per_pixel: i16,
    pub planar: u16,
    pub pixel_type: i16,
    pub compression: u16,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwEvent {
    pub p_event: *mut core::ffi::c_void,
    pub tw_message: u16,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwStatus {
    pub condition_code: u16,
    pub data: u16,
}

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwUserInterface {
    pub show_ui: u16,
    pub modal_ui: u16,
    pub h_parent: *mut core::ffi::c_void,
}

/// `DSM_Entry(pOrigin, pDest, DG, DAT, MSG, pData) -> TWRC`.
pub type DsmEntryProc = unsafe extern "system" fn(*mut TwIdentity, *mut TwIdentity, u32, u16, u16, *mut core::ffi::c_void) -> u16;
pub type DsmMemAllocate = unsafe extern "system" fn(u32) -> *mut core::ffi::c_void;
pub type DsmMemFree = unsafe extern "system" fn(*mut core::ffi::c_void);
pub type DsmMemLock = unsafe extern "system" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void;
pub type DsmMemUnlock = unsafe extern "system" fn(*mut core::ffi::c_void);

#[derive(Clone, Copy)]
#[repr(C, packed(2))]
pub struct TwEntryPoint {
    pub size: u32,
    pub dsm_entry: Option<DsmEntryProc>,
    pub dsm_mem_allocate: Option<DsmMemAllocate>,
    pub dsm_mem_free: Option<DsmMemFree>,
    pub dsm_mem_lock: Option<DsmMemLock>,
    pub dsm_mem_unlock: Option<DsmMemUnlock>,
}

/// Chuỗi → mảng `TW_STR32` kết thúc bằng 0 (cắt nếu dài).
pub fn str32(s: &str) -> Str32 {
    let mut r = [0u8; 34];
    for (o, b) in r.iter_mut().zip(s.bytes().take(33)) {
        *o = b;
    }
    r
}

/// Mảng `TW_STR32` → chuỗi (tới byte 0 đầu tiên; byte không hợp lệ UTF-8 được thay thế).
pub fn str32_ra_chuoi(s: &Str32) -> String {
    let dai = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    String::from_utf8_lossy(&s[..dai]).into_owned()
}

/// Số thực → `TW_FIX32` (làm tròn tới 1/65536 theo đặc tả).
pub fn fix32_tu_f32(v: f32) -> TwFix32 {
    let tron = (v * 65536.0 + if v < 0.0 { -0.5 } else { 0.5 }) as i32;
    TwFix32 { whole: (tron >> 16) as i16, frac: (tron & 0xffff) as u16 }
}

/// `TW_FIX32` → số thực.
pub fn fix32_ra_f32(f: TwFix32) -> f32 {
    let (w, fr) = (f.whole, f.frac);
    w as f32 + fr as f32 / 65536.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn kich_thuoc_cau_truc_theo_pack2() {
        let con_tro = size_of::<usize>();
        assert_eq!(size_of::<TwVersion>(), 42);
        assert_eq!(size_of::<TwIdentity>(), 156);
        assert_eq!(size_of::<TwOneValue>(), 6);
        assert_eq!(size_of::<TwPendingXfers>(), 6);
        assert_eq!(size_of::<TwSetupFileXfer>(), 260);
        assert_eq!(size_of::<TwImageInfo>(), 42);
        assert_eq!(size_of::<TwStatus>(), 4);
        assert_eq!(size_of::<TwCapability>(), 4 + con_tro);
        assert_eq!(size_of::<TwEvent>(), 2 + con_tro);
        assert_eq!(size_of::<TwUserInterface>(), 4 + con_tro);
        assert_eq!(size_of::<TwEntryPoint>(), 4 + 5 * con_tro);
    }

    #[test]
    fn fix32_hai_chieu() {
        for v in [300.0f32, 200.0, 150.5, 0.25] {
            assert!((fix32_ra_f32(fix32_tu_f32(v)) - v).abs() < 1e-4);
        }
        let f = fix32_tu_f32(300.0);
        let (w, fr) = (f.whole, f.frac);
        assert_eq!((w, fr), (300, 0));
    }

    #[test]
    fn chuoi_str32_cat_va_khoi_phuc() {
        assert_eq!(str32_ra_chuoi(&str32("DR-G1130")), "DR-G1130");
        let dai = "x".repeat(50);
        let s = str32(&dai);
        assert_eq!(str32_ra_chuoi(&s).len(), 33);
        assert_eq!(s[33], 0);
    }
}
