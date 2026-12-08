// Gắn icon.ico của dự án vào file exe khi build cho Windows.
fn main() {
    println!("cargo:rerun-if-changed=../icon.ico");
    // Sửa hệ số DCT của JPEG: jctrans.c (ghi hệ số) + lớp mỏng C, gọi đúng libjpeg 9 đã link trong MuPDF (xem README.txt cùng thư mục)
    println!("cargo:rerun-if-changed=c_ngoai/libjpeg-jctrans");
    cc::Build::new()
        .include("c_ngoai/libjpeg-jctrans")
        .file("c_ngoai/libjpeg-jctrans/jctrans.c")
        .file("c_ngoai/libjpeg-jctrans/sua_jpeg_shim.c")
        .warnings(false)
        .compile("sua_jpeg_shim");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // ONNX Runtime dựng sẵn cho Windows luôn kèm DirectML (GPU) → exe đòi DirectML/D3D12/DXCore ngay lúc mở.
        // App chỉ chạy CPU: nạp trễ để máy thiếu các DLL này (Windows 10 cũ) vẫn mở được app.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            for dll in ["DirectML.dll", "d3d12.dll", "dxcore.dll"] {
                println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
            }
            println!("cargo:rustc-link-arg-bins=delayimp.lib");
        }
        winresource::WindowsResource::new()
            .set_icon("../icon.ico")
            .compile()
            .expect("không gắn được icon cho exe");
    }
}
