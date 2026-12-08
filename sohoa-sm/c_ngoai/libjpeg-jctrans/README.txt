libjpeg-jctrans: chép từ libjpeg 9f (14-Jan-2024) của Independent JPEG Group (IJG)
=====================================================================================

Nguồn: crate mupdf-sys 0.8.0 (thư mục mupdf/thirdparty/libjpeg và mupdf/scripts/libjpeg), nguyên văn, không sửa:
  jctrans.c  jinclude.h  jpeglib.h  jmorecfg.h  jpegint.h  jerror.h  jconfig.h

Mục đích: MuPDF (qua mupdf-sys) đã link sẵn libjpeg 9 với ký hiệu jpeg_* không tiền tố, có jdtrans.c
(jpeg_read_coefficients) nhưng KHÔNG biên dịch jctrans.c (jpeg_write_coefficients, jpeg_copy_critical_parameters).
Thư mục này chỉ bổ sung đúng file thiếu đó + bộ header khớp bản của MuPDF để cấu trúc (ABI) giống hệt, rồi
sua_jpeg_shim.c gọi thư viện đã có. KHÔNG thêm libjpeg thứ hai (sẽ trùng ký hiệu khi link).
Khi nâng mupdf-sys: chép lại các file trên từ bản mới (so sánh jpeglib.h / jconfig.h) rồi chạy test
chung::pdf::sua_anh_jpeg.

sua_jpeg_shim.c là mã của dự án (không thuộc IJG).

Giấy phép IJG (tóm tắt các điều kiện của file README gốc, "LEGAL ISSUES"):
  Phần mềm IJG được cung cấp "NGUYÊN TRẠNG", không bảo hành. Được dùng, sao chép, sửa, phân phối cho mọi mục đích,
  kể cả thương mại, miễn phí, với điều kiện:
  (1) Giữ nguyên thông báo bản quyền và điều khoản trong mã nguồn (đầu mỗi file .c/.h ở đây).
  (2) Bản phân phối dạng nhị phân phải ghi rõ trong tài liệu đi kèm (hoặc phần "Giới thiệu"/ghi công) rằng
      "this software is based in part on the work of the Independent JPEG Group".
  (3) Không dùng tên "IJG" / tên tác giả để quảng bá sản phẩm khi chưa được phép.
  Tác giả: Thomas G. Lane, Guido Vollbeding và cộng sự. Đây không phải GPL.
