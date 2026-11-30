//! Đọc registry (chỉ đọc, `HKEY_LOCAL_MACHINE`) để nhận diện driver token đã cài. Mọi `unsafe` của phần này nằm
//! ở đây, mỗi khối có SAFETY.

use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RegCloseKey,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};

/// Độ dài tối đa của tên khoá registry là 255 ký tự, cộng ký tự kết thúc.
const TEN_KHOA_TOI_DA: usize = 256;

fn utf16_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Một khoá registry đang mở (đóng khi huỷ).
pub(super) struct Khoa(HKEY);

impl Drop for Khoa {
    fn drop(&mut self) {
        // SAFETY: handle mở bởi RegOpenKeyExW, đóng đúng một lần.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Khoa {
    /// Mở `HKLM\<duong_dan>` để đọc; `None` nếu không có hoặc không đủ quyền.
    pub(super) fn mo(duong_dan: &str) -> Option<Khoa> {
        let path = utf16_z(duong_dan);
        let mut handle: HKEY = std::ptr::null_mut();
        // SAFETY: `path` kết thúc bằng 0 và sống tới hết lời gọi; `handle` nhận handle khi thành công.
        let rc = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut handle) };
        (rc == 0).then_some(Khoa(handle))
    }

    /// Tên các khoá con.
    pub(super) fn khoa_con(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut buf = [0u16; TEN_KHOA_TOI_DA];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` đủ `len` ký tự; các tham số tuỳ chọn để rỗng.
            let rc = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if rc != 0 {
                // ERROR_NO_MORE_ITEMS hoặc lỗi khác: dừng, trả phần đã đọc được.
                break;
            }
            let len = (len as usize).min(buf.len());
            out.push(String::from_utf16_lossy(&buf[..len]));
            index += 1;
        }
        out
    }

    /// Giá trị chuỗi (`REG_SZ`) của `ten`.
    pub(super) fn chuoi(&self, ten: &str) -> Option<String> {
        let (kieu, du_lieu) = self.doc(ten)?;
        if kieu != REG_SZ {
            return None;
        }
        let units: Vec<u16> = du_lieu
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..end]))
    }

    /// Giá trị số (`REG_DWORD`) của `ten`.
    pub(super) fn so(&self, ten: &str) -> Option<u32> {
        let (kieu, du_lieu) = self.doc(ten)?;
        if kieu != REG_DWORD {
            return None;
        }
        let bytes: [u8; 4] = du_lieu.get(..4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }

    /// Kiểu và dữ liệu thô của giá trị `ten`.
    fn doc(&self, ten: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
        let name = utf16_z(ten);
        let mut kieu: REG_VALUE_TYPE = 0;
        let mut size = 0u32;
        // SAFETY: lần đầu chỉ hỏi kiểu và kích thước (lpData rỗng); `name` kết thúc bằng 0.
        let rc = unsafe {
            RegQueryValueExW(
                self.0,
                name.as_ptr(),
                std::ptr::null(),
                &mut kieu,
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if rc != 0 {
            return None;
        }
        // Chừa thêm chỗ cho ký tự kết thúc mà registry có thể không lưu.
        let mut data = vec![0u8; size as usize + 2];
        let mut cap = size;
        // SAFETY: `data` có ít nhất `cap` byte; `cap` là kích thước đã hỏi ở lần đầu.
        let rc = unsafe {
            RegQueryValueExW(
                self.0,
                name.as_ptr(),
                std::ptr::null(),
                &mut kieu,
                data.as_mut_ptr(),
                &mut cap,
            )
        };
        if rc != 0 {
            return None;
        }
        data.truncate(cap as usize);
        data.extend_from_slice(&[0, 0]);
        Some((kieu, data))
    }
}
