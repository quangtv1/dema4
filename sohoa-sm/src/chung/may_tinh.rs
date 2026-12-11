//! Cấu hình phần cứng máy tính gửi kèm lời gọi trạm license (tin Telegram, cột "Model máy" ở tab license):
//! `Model (SN: …, CPU: …, RAM: …, GPU: …)`. Đọc bằng công cụ của hệ điều hành (system_profiler / PowerShell CIM /
//! /sys + /proc) ở luồng nền đúng 1 lần mỗi phiên; trong lúc chưa đọc xong trả chuỗi rỗng (trạm bỏ dòng Model).

use std::process::Command;
use std::sync::OnceLock;

static KQ: OnceLock<String> = OnceLock::new();
static DA_CHAY: std::sync::Once = std::sync::Once::new();

/// Mô tả máy đã đọc; lần gọi đầu bắt đầu đọc ở luồng nền và trả "" cho tới khi xong.
pub fn mo_ta() -> String {
    DA_CHAY.call_once(|| {
        std::thread::spawn(|| {
            let _ = KQ.set(doc().unwrap_or_default());
        });
    });
    KQ.get().cloned().unwrap_or_default()
}

/// Như `mo_ta` nhưng chờ đọc xong (tối đa `toi_da`) — chỉ gọi ở luồng nền (luồng gửi trạm): lời gọi trạm đầu tiên
/// lúc mở app xảy ra trước khi đọc xong, không chờ thì trạm không nhận được Model.
pub fn mo_ta_cho(toi_da: std::time::Duration) -> String {
    let tu = std::time::Instant::now();
    loop {
        let s = mo_ta();
        if KQ.get().is_some() || tu.elapsed() >= toi_da {
            return s;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Thông số đã đọc (trống = không biết).
#[derive(Default, Debug, PartialEq)]
struct ThongSo {
    model: String,
    sn: String,
    cpu: String,
    ram: String,
    gpu: Vec<String>,
}

/// `Model (SN: …, CPU: …, RAM: …, GPU: …)`, bỏ phần không biết; không biết gì → None.
fn dinh_dang(t: ThongSo) -> Option<String> {
    let mut gpu: Vec<String> = Vec::new();
    for g in t.gpu.into_iter().map(|g| g.trim().to_string()).filter(|g| !g.is_empty()) {
        if !gpu.contains(&g) {
            gpu.push(g);
        }
    }
    let phan: Vec<String> = [("SN", t.sn), ("CPU", t.cpu), ("RAM", t.ram), ("GPU", gpu.join(" + "))]
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| format!("{k}: {}", v.trim()))
        .collect();
    let model = t.model.trim();
    match (model.is_empty(), phan.is_empty()) {
        (true, true) => None,
        (false, true) => Some(model.to_string()),
        (true, false) => Some(format!("({})", phan.join(", "))),
        (false, false) => Some(format!("{model} ({})", phan.join(", "))),
    }
}

/// Số byte → "16 GB" (làm tròn GB).
fn gb(byte: u64) -> String {
    if byte == 0 {
        return String::new();
    }
    format!("{} GB", (byte as f64 / 1024f64.powi(3)).round() as u64)
}

fn chay(lenh: &mut Command) -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        lenh.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let ra = lenh.output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&ra.stdout).into_owned())
}

#[cfg(target_os = "macos")]
fn doc() -> Option<String> {
    let json = chay(Command::new("/usr/sbin/system_profiler").args(["SPHardwareDataType", "SPDisplaysDataType", "-json"]))?;
    dinh_dang(tu_system_profiler(&json))
}

/// `system_profiler -json` → thông số (máy Intel có `cpu_type`, máy Apple Silicon có `chip_type`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn tu_system_profiler(json: &str) -> ThongSo {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let h = &v["SPHardwareDataType"][0];
    let s = |k: &str| h[k].as_str().unwrap_or_default().to_string();
    let model = [s("machine_name"), s("machine_model")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    let cpu = if s("chip_type").is_empty() { [s("cpu_type"), s("current_processor_speed")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ") } else { s("chip_type") };
    let gpu = v["SPDisplaysDataType"].as_array().map(|a| a.iter().filter_map(|g| g["sppci_model"].as_str().or(g["_name"].as_str()).map(str::to_string)).collect()).unwrap_or_default();
    ThongSo { model, sn: s("serial_number"), cpu, ram: s("physical_memory"), gpu }
}

#[cfg(windows)]
fn doc() -> Option<String> {
    let ps = "$ErrorActionPreference='SilentlyContinue';\
        $c=Get-CimInstance Win32_ComputerSystem;$b=Get-CimInstance Win32_BIOS;\
        [pscustomobject]@{hang=$c.Manufacturer;model=$c.Model;ram=$c.TotalPhysicalMemory;sn=$b.SerialNumber;\
        cpu=@(Get-CimInstance Win32_Processor|ForEach-Object{$_.Name});\
        gpu=@(Get-CimInstance Win32_VideoController|ForEach-Object{$_.Name})}|ConvertTo-Json -Compress";
    let json = chay(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", ps]))?;
    dinh_dang(tu_powershell(&json))
}

/// JSON của PowerShell (Win32_ComputerSystem / BIOS / Processor / VideoController) → thông số.
#[cfg_attr(not(windows), allow(dead_code))]
fn tu_powershell(json: &str) -> ThongSo {
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap_or_default();
    let s = |k: &str| v[k].as_str().unwrap_or_default().trim().to_string();
    // ConvertTo-Json: mảng 1 phần tử có thể ra chuỗi đơn
    let ds = |k: &str| match &v[k] {
        serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).collect(),
        serde_json::Value::String(x) => vec![x.trim().to_string()],
        _ => Vec::new(),
    };
    let (hang, model) = (s("hang"), s("model"));
    // "Dell Inc." + "Latitude 5420"; model đã chứa tên hãng thì không lặp
    let model = if hang.is_empty() || hang.eq_ignore_ascii_case("To Be Filled By O.E.M.") || model.to_lowercase().contains(&hang.split_whitespace().next().unwrap_or_default().to_lowercase()) { model } else { format!("{hang} {model}") };
    let sn = s("sn");
    let sn = if ["to be filled by o.e.m.", "default string", "system serial number", "0"].contains(&sn.to_lowercase().as_str()) { String::new() } else { sn };
    let ram = v["ram"].as_u64().or_else(|| v["ram"].as_f64().map(|x| x as u64)).unwrap_or_default();
    ThongSo { model, sn, cpu: ds("cpu").join(" + "), ram: gb(ram), gpu: ds("gpu") }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn doc() -> Option<String> {
    let doc_file = |p: &str| std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default();
    let cpuinfo = doc_file("/proc/cpuinfo");
    let cpu = cpuinfo.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    let ram = doc_file("/proc/meminfo").lines().find(|l| l.starts_with("MemTotal")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).map_or(String::new(), |kb| gb(kb * 1024));
    let model = [doc_file("/sys/class/dmi/id/sys_vendor"), doc_file("/sys/class/dmi/id/product_name")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    dinh_dang(ThongSo { model, sn: doc_file("/sys/class/dmi/id/product_serial"), cpu, ram, gpu: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dinh_dang_bo_phan_trong_va_gpu_trung() {
        let t = ThongSo { model: "MacBook Pro MacBookPro18,1".into(), sn: "C02XYZ".into(), cpu: "Apple M1 Pro".into(), ram: "16 GB".into(), gpu: vec!["Apple M1 Pro".into(), "Apple M1 Pro".into()] };
        assert_eq!(dinh_dang(t).unwrap(), "MacBook Pro MacBookPro18,1 (SN: C02XYZ, CPU: Apple M1 Pro, RAM: 16 GB, GPU: Apple M1 Pro)");
        assert_eq!(dinh_dang(ThongSo { model: "PC".into(), ..Default::default() }).unwrap(), "PC");
        assert_eq!(dinh_dang(ThongSo::default()), None);
    }

    #[test]
    fn doc_json_mac_va_windows() {
        let mac = r#"{"SPHardwareDataType":[{"machine_name":"MacBook Pro","machine_model":"MacBookPro18,1","chip_type":"Apple M1 Pro","physical_memory":"16 GB","serial_number":"ABC"}],"SPDisplaysDataType":[{"sppci_model":"Apple M1 Pro"}]}"#;
        let t = tu_system_profiler(mac);
        assert_eq!((t.model.as_str(), t.cpu.as_str(), t.ram.as_str(), t.gpu.len()), ("MacBook Pro MacBookPro18,1", "Apple M1 Pro", "16 GB", 1));
        let win = r#"{"hang":"Dell Inc.","model":"Latitude 5420","ram":17179869184,"sn":"7XYZ123","cpu":"11th Gen Intel(R) Core(TM) i5-1145G7 @ 2.60GHz","gpu":["Intel(R) Iris(R) Xe Graphics","NVIDIA GeForce MX450"]}"#;
        let t = tu_powershell(win);
        assert_eq!(t.model, "Dell Inc. Latitude 5420");
        assert_eq!((t.ram.as_str(), t.gpu.len(), t.sn.as_str()), ("16 GB", 2, "7XYZ123"));
        let t = tu_powershell(r#"{"hang":"LENOVO","model":"LENOVO 20XW","ram":8589934592,"sn":"To Be Filled By O.E.M.","cpu":["A","B"],"gpu":"G"}"#);
        assert_eq!((t.model.as_str(), t.sn.as_str(), t.cpu.as_str(), t.gpu.len()), ("LENOVO 20XW", "", "A + B", 1));
    }
}
