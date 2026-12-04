//! DOCX → PDF bằng phần mềm có sẵn trên máy (không thêm thư viện): Windows ưu tiên Microsoft Word (COM, ẩn),
//! rồi LibreOffice; macOS / Linux dùng LibreOffice. PDF ghi cùng tên, cạnh DOCX.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Số file đưa vào một lần gọi (giữ dòng lệnh ngắn, và để Dừng có cơ hội chen giữa).
pub const LO_MOI_LAN: usize = 20;

/// Lý do khi máy không có phần mềm nào chuyển được.
pub const THIEU_PHAN_MEM: &str = "chưa cài Word/LibreOffice";

#[derive(Debug, Clone, PartialEq)]
pub enum ChuongTrinh {
    Word,
    LibreOffice(PathBuf),
}

/// PDF cùng tên, cạnh DOCX (`a/MLHS_1.docx` → `a/MLHS_1.pdf`).
pub fn ten_pdf(docx: &Path) -> PathBuf {
    docx.with_extension("pdf")
}

/// Thứ tự thử: Windows có Word thì Word trước (máy không có Word thì lần chạy đó lỗi và chuyển tiếp sang LibreOffice);
/// LibreOffice nếu tìm thấy. Rỗng = không chuyển được.
pub fn ung_vien(la_windows: bool, libre_office: Option<PathBuf>) -> Vec<ChuongTrinh> {
    let mut v = Vec::new();
    if la_windows {
        v.push(ChuongTrinh::Word);
    }
    if let Some(p) = libre_office {
        v.push(ChuongTrinh::LibreOffice(p));
    }
    v
}

/// Đường dẫn `soffice` tìm được trên máy này.
pub fn tim_libre_office() -> Option<PathBuf> {
    let ung: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|k| std::env::var_os(k)).map(|d| PathBuf::from(d).join("LibreOffice").join("program").join("soffice.exe")).collect()
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice")]
    } else {
        ["/usr/bin/soffice", "/usr/local/bin/soffice", "/usr/bin/libreoffice"].iter().map(PathBuf::from).collect()
    };
    ung.into_iter().find(|p| p.is_file())
}

/// Các chương trình dùng được trên máy này, theo thứ tự thử.
pub fn ung_vien_may() -> Vec<ChuongTrinh> {
    ung_vien(cfg!(windows), tim_libre_office())
}

/// Địa chỉ `file:///…` cho `-env:UserInstallation` của LibreOffice (hồ sơ riêng, không đụng bản đang mở của người dùng).
pub fn url_thu_muc(p: &Path) -> String {
    let s = p.display().to_string().replace('\\', "/");
    if s.starts_with('/') { format!("file://{s}") } else { format!("file:///{s}") }
}

/// Chuyển một nhóm DOCX (cùng thư mục) sang PDF; trả về lỗi theo từng file không ra PDF.
/// File đã có PDF sẵn thì coi như xong; mỗi chương trình chỉ nhận các file còn thiếu PDF.
pub fn chuyen(docx: &[PathBuf], cach: &[ChuongTrinh]) -> Vec<(PathBuf, String)> {
    if cach.is_empty() {
        return docx.iter().map(|d| (d.clone(), THIEU_PHAN_MEM.to_string())).collect();
    }
    let mut thieu: Vec<PathBuf> = docx.to_vec();
    let mut loi_cuoi = String::new();
    for c in cach {
        // PDF cũ (lần trước) sẽ làm kiểm "đã ra" sai → xoá trước khi chuyển
        for d in &thieu {
            let _ = std::fs::remove_file(ten_pdf(d));
        }
        if let Err(e) = chay_mot(c, &thieu) {
            loi_cuoi = e;
        }
        thieu.retain(|d| !ten_pdf(d).is_file());
        if thieu.is_empty() {
            return Vec::new();
        }
    }
    let ly_do = if loi_cuoi.is_empty() { "không chuyển được sang PDF".to_string() } else { loi_cuoi };
    thieu.into_iter().map(|d| (d, ly_do.clone())).collect()
}

fn chay_mot(c: &ChuongTrinh, docx: &[PathBuf]) -> Result<(), String> {
    match c {
        ChuongTrinh::Word => chay_word(docx),
        ChuongTrinh::LibreOffice(p) => chay_libre_office(p, docx),
    }
}

fn an_cua_so(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn thu_muc_tam(nhan: &str) -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join(format!("dema4_{nhan}_{}", std::process::id()));
    std::fs::create_dir_all(&d).map_err(|e| format!("không tạo được thư mục tạm: {e}"))?;
    Ok(d)
}

fn chay_libre_office(soffice: &Path, docx: &[PathBuf]) -> Result<(), String> {
    let Some(ra) = docx.first().and_then(|d| d.parent()) else { return Ok(()) };
    let tam = thu_muc_tam("lo")?;
    let mut cmd = Command::new(soffice);
    cmd.arg(format!("-env:UserInstallation={}", url_thu_muc(&tam.join("hs"))))
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(ra)
        .args(docx)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let kq = an_cua_so(&mut cmd).output();
    let _ = std::fs::remove_dir_all(&tam);
    match kq {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("LibreOffice lỗi: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("không chạy được LibreOffice: {e}")),
    }
}

/// Mở Word ẩn qua COM, `SaveAs2(…, 17)` = wdFormatPDF. Danh sách `docx<TAB>pdf` đi qua file tạm (tránh giới hạn dòng lệnh / dấu ngoặc kép).
const MA_WORD: &str = "$ErrorActionPreference = 'Stop'\r\n\
$w = New-Object -ComObject Word.Application\r\n\
try {\r\n\
  $w.Visible = $false\r\n\
  $w.DisplayAlerts = 0\r\n\
  foreach ($l in Get-Content -LiteralPath $env:DEMA4_DS -Encoding UTF8) {\r\n\
    if (-not $l) { continue }\r\n\
    $p = $l.Split(\"`t\")\r\n\
    try { $d = $w.Documents.Open($p[0], $false, $true); $d.SaveAs2($p[1], 17); $d.Close(0) } catch { }\r\n\
  }\r\n\
} finally { $w.Quit() }\r\n";

fn chay_word(docx: &[PathBuf]) -> Result<(), String> {
    let tam = thu_muc_tam("word")?;
    let kq = (|| {
        let ds: String = docx.iter().map(|d| format!("{}\t{}\n", d.display(), ten_pdf(d).display())).collect();
        let (f_ds, f_ps) = (tam.join("ds.txt"), tam.join("sang_pdf.ps1"));
        std::fs::write(&f_ds, ds).map_err(|e| format!("không ghi được danh sách: {e}"))?;
        std::fs::write(&f_ps, MA_WORD).map_err(|e| format!("không ghi được kịch bản: {e}"))?;
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&f_ps)
            .env("DEMA4_DS", &f_ds)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let o = an_cua_so(&mut cmd).output().map_err(|e| format!("không chạy được PowerShell: {e}"))?;
        if o.status.success() { Ok(()) } else { Err(format!("Word lỗi: {}", String::from_utf8_lossy(&o.stderr).trim())) }
    })();
    let _ = std::fs::remove_dir_all(&tam);
    kq
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_cung_ten_canh_docx() {
        assert_eq!(ten_pdf(Path::new("/ra/MLHS_1.docx")), Path::new("/ra/MLHS_1.pdf"));
        assert_eq!(ten_pdf(Path::new("/ra/MLHS 1.2.docx")), Path::new("/ra/MLHS 1.2.pdf"));
    }

    #[test]
    fn chon_chuong_trinh_theo_may() {
        let lo = PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice");
        assert_eq!(ung_vien(true, Some(lo.clone())), [ChuongTrinh::Word, ChuongTrinh::LibreOffice(lo.clone())], "Windows: Word trước, LibreOffice dự phòng");
        assert_eq!(ung_vien(true, None), [ChuongTrinh::Word]);
        assert_eq!(ung_vien(false, Some(lo.clone())), [ChuongTrinh::LibreOffice(lo)]);
        assert!(ung_vien(false, None).is_empty());
    }

    #[test]
    fn khong_co_phan_mem_bao_loi_tung_file() {
        let ds = [PathBuf::from("/ra/a.docx"), PathBuf::from("/ra/b.docx")];
        let loi = chuyen(&ds, &[]);
        assert_eq!(loi.len(), 2);
        assert!(loi.iter().all(|(_, l)| l == THIEU_PHAN_MEM));
    }

    #[test]
    fn url_ho_so_libre_office() {
        assert_eq!(url_thu_muc(Path::new("/tmp/x/hs")), "file:///tmp/x/hs");
        assert_eq!(url_thu_muc(Path::new("C:\\Users\\a\\hs")), "file:///C:/Users/a/hs");
    }
}
