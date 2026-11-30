//! Kiểm tra PDF hỏng mà MuPDF vẫn mở được.

use mupdf::pdf::PdfDocument;

/// Báo lỗi khi có trang không có MediaBox hợp lệ (kể cả kế thừa từ cây trang). File bị cắt ngang hoặc lưu dở:
/// MuPDF tự vá cấu trúc nhưng trang mất đối tượng được gán khổ Letter mặc định (612 × 792) và nội dung trắng — đếm,
/// tách hay xoá ghim theo đó đều cho kết quả sai, nên coi cả file là hỏng.
pub(crate) fn trang_hong(pdf: &PdfDocument, so_trang: usize) -> Result<(), String> {
    let hong = (0..so_trang).find(|&i| {
        pdf.find_page(i as i32).ok().and_then(|t| t.get_dict_inheritable("MediaBox").ok().flatten()).and_then(|m| m.len().ok()) != Some(4)
    });
    match hong {
        None => Ok(()),
        Some(i) => Err(format!("File PDF hỏng: trang {}/{so_trang} không đọc được kích thước (thường do file bị cắt ngang khi chép / lưu dở) — cần lấy lại bản đầy đủ", i + 1)),
    }
}
