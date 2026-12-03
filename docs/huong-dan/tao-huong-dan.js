// Tạo "Hướng dẫn sử dụng sohoa-sm" (docx) theo bố cục sách hướng dẫn kiểu Nhật (取扱説明書):
// bìa · lời nói đầu · ký hiệu · mục lục · từng chương (sơ đồ đánh số, bước thao tác, kết quả) · xử lý sự cố · phụ lục · lịch sử sửa đổi.
// Chạy: cd docs/huong-dan && npm i docx@9 (một lần, thư mục tạm) && node tao-huong-dan.js
// Ảnh trong anh/ chụp từ app bằng các test `chup_*` (dữ liệu mẫu trung tính), số đỏ = chú thích trong bảng ngay dưới ảnh.
const fs = require('fs');
const path = require('path');
const {
  Document, Packer, Paragraph, TextRun, ImageRun, Table, TableRow, TableCell, WidthType, ShadingType, BorderStyle,
  AlignmentType, HeadingLevel, PageBreak, Header, Footer, PageNumber, TableOfContents, LevelFormat, TabStopType,
} = require('docx');

const PHIEN_BAN = '2.11.0';
const NGAY = '30/11/2026';
// HD_DIR: chạy bản chép ở thư mục khác (nơi đã cài docx) mà vẫn đọc ảnh / ghi file ở docs/huong-dan
const GOC = process.env.HD_DIR || __dirname;
const ANH = path.join(GOC, 'anh');
const RONG_ND = 9026; // A4, lề 1" → bề rộng nội dung (DXA)
const FONT = 'Arial';
const MAU = { chinh: '1F4E79', phu: '5F6B7A', vien: 'BFC8D4', nen: 'F2F5F9' };

// ---- Khối dựng ----
// Chữ có **đậm** và `mã`
function chu(s, o = {}) {
  const ra = [];
  s.split(/(\*\*[^*]+\*\*|`[^`]+`)/).forEach((p) => {
    if (!p) return;
    if (p.startsWith('**')) ra.push(new TextRun({ text: p.slice(2, -2), bold: true, ...o }));
    else if (p.startsWith('`')) ra.push(new TextRun({ text: p.slice(1, -1), font: 'Consolas', ...o }));
    else ra.push(new TextRun({ text: p, ...o }));
  });
  return ra;
}
const P = (s, o = {}) => new Paragraph({ children: chu(s, o.run), spacing: { after: 100, line: 300 }, ...o.p });
const H1 = (s) => new Paragraph({ heading: HeadingLevel.HEADING_1, pageBreakBefore: true, children: [new TextRun(s)] });
const H2 = (s) => new Paragraph({ heading: HeadingLevel.HEADING_2, children: [new TextRun(s)] });
const H3 = (s) => new Paragraph({ heading: HeadingLevel.HEADING_3, children: [new TextRun(s)] });
const dau = (s) => new Paragraph({ numbering: { reference: 'cham', level: 0 }, children: chu(s), spacing: { after: 60, line: 290 } });

// Hình: số theo chương "Hình 4-2"
let chuong = 0, soHinh = 0;
function batDauChuong(ten) { chuong += 1; soHinh = 0; return H1(`Chương ${chuong}. ${ten}`); }
function hinh(file, chuThich, rongPx = 600) {
  const f = path.join(ANH, file);
  const buf = fs.readFileSync(f);
  const w = buf.readUInt32BE(16), h = buf.readUInt32BE(20); // PNG IHDR
  const cao = Math.round(rongPx * h / w);
  soHinh += 1;
  return [
    new Paragraph({ alignment: AlignmentType.CENTER, spacing: { before: 120, after: 40 }, children: [new ImageRun({ type: 'png', data: buf, transformation: { width: rongPx, height: cao }, altText: { title: chuThich, description: chuThich, name: file } })] }),
    new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 200 }, children: [new TextRun({ text: `Hình ${chuong}-${soHinh}. ${chuThich}`, italics: true, size: 18, color: MAU.phu })] }),
  ];
}

const vien = (c = MAU.vien) => ({ style: BorderStyle.SINGLE, size: 4, color: c });
const VIEN_O = { top: vien(), bottom: vien(), left: vien(), right: vien() };
function o(noiDung, rong, o2 = {}) {
  const ds = (Array.isArray(noiDung) ? noiDung : [noiDung]).map((s) => new Paragraph({ children: chu(s, o2.run), spacing: { after: 40, line: 270 }, alignment: o2.canh }));
  return new TableCell({ borders: VIEN_O, width: { size: rong, type: WidthType.DXA }, margins: { top: 70, bottom: 70, left: 110, right: 110 }, shading: o2.nen ? { fill: o2.nen, type: ShadingType.CLEAR, color: 'auto' } : undefined, children: ds });
}
// Bảng: hàng đầu là tiêu đề (nền xanh đậm, chữ trắng)
function bang(tieuDe, hang, rong) {
  const tong = rong.reduce((a, b) => a + b, 0);
  return [
    new Table({
      width: { size: tong, type: WidthType.DXA }, columnWidths: rong,
      rows: [
        new TableRow({ tableHeader: true, children: tieuDe.map((t, i) => o(t, rong[i], { nen: MAU.chinh, run: { bold: true, color: 'FFFFFF' } })) }),
        ...hang.map((r, j) => new TableRow({ cantSplit: true, children: r.map((t, i) => o(t, rong[i], { nen: j % 2 ? MAU.nen : undefined })) })),
      ],
    }),
    new Paragraph({ spacing: { after: 120 }, children: [] }),
  ];
}
// Bảng chú thích ảnh có số: [số, tên, mô tả]
const chuThichSo = (ds) => bang(['Số', 'Tên', 'Chức năng'], ds.map((d, i) => [`${i + 1}`, `**${d[0]}**`, d[1]]), [700, 2400, 5926]);

// Hộp ký hiệu kiểu sách Nhật: CHÚ Ý (đỏ) · LƯU Ý (cam) · MẸO (xanh lá) · THAM KHẢO (xanh dương)
const LOAI = { chuy: ['CHÚ Ý', 'C62828', 'FDECEA'], luuy: ['LƯU Ý', 'B26A00', 'FFF4E0'], meo: ['MẸO', '2E7D32', 'EAF5EA'], tk: ['THAM KHẢO', '1565C0', 'E8F1FB'] };
function hop(loai, dong) {
  const [nhan, mau, nen] = LOAI[loai];
  const bien = { top: vien(mau), bottom: vien(mau), right: vien(mau), left: { style: BorderStyle.SINGLE, size: 24, color: mau } };
  return [
    new Table({
      width: { size: RONG_ND, type: WidthType.DXA }, columnWidths: [RONG_ND],
      rows: [new TableRow({ cantSplit: true, children: [new TableCell({ borders: bien, width: { size: RONG_ND, type: WidthType.DXA }, shading: { fill: nen, type: ShadingType.CLEAR, color: 'auto' }, margins: { top: 90, bottom: 90, left: 160, right: 160 },
        children: [new Paragraph({ spacing: { after: 40 }, children: [new TextRun({ text: nhan, bold: true, color: mau })] }), ...dong.map((s) => new Paragraph({ children: chu(s), spacing: { after: 40, line: 280 } }))] })] })],
    }),
    new Paragraph({ spacing: { after: 120 }, children: [] }),
  ];
}
// Bước thao tác: "Bước n" đậm + nội dung + (ảnh) + "→ Kết quả"
let soBuoc = 0;
const batDauThaoTac = () => { soBuoc = 0; };
function buoc(noiDung, ketQua) {
  soBuoc += 1;
  const ra = [new Paragraph({ spacing: { before: 120, after: 60, line: 300 }, children: [new TextRun({ text: `Bước ${soBuoc}  `, bold: true, color: 'FFFFFF', shading: { fill: MAU.chinh, type: ShadingType.CLEAR, color: 'auto' } }), new TextRun(' '), ...chu(noiDung)] })];
  if (ketQua) ra.push(new Paragraph({ indent: { left: 720 }, spacing: { after: 80 }, children: [new TextRun({ text: '→ Kết quả: ', bold: true, color: MAU.phu }), ...chu(ketQua, { color: MAU.phu })] }));
  return ra;
}

// ---- Nội dung ----
const nd = [];
const them = (...k) => k.forEach((x) => (Array.isArray(x) ? nd.push(...x) : nd.push(x)));

// Bìa
them(
  new Paragraph({ spacing: { before: 2600 }, alignment: AlignmentType.CENTER, children: [new TextRun({ text: 'sohoa-sm', bold: true, size: 64, color: MAU.chinh })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, spacing: { after: 200 }, children: [new TextRun({ text: 'Ứng dụng hỗ trợ nghiệp vụ số hoá tài liệu', size: 30, color: MAU.phu })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, border: { top: vien(MAU.chinh), bottom: vien(MAU.chinh) }, spacing: { before: 400, after: 400 }, children: [new TextRun({ text: 'HƯỚNG DẪN SỬ DỤNG', bold: true, size: 48 })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text: 'Đếm trang A4 · Tách văn bản · Sinh mục lục hồ sơ · Bóc tách dữ liệu', size: 24 })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, spacing: { before: 2400 }, children: [new TextRun({ text: `Phiên bản phần mềm ${PHIEN_BAN}  ·  Ngày ban hành ${NGAY}`, size: 22, color: MAU.phu })] }),
  new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text: 'Giải pháp số Sao Mai  ·  saomaiso.com', size: 22, color: MAU.phu })] }),
);

// Lời nói đầu
them(
  new Paragraph({ heading: HeadingLevel.HEADING_1, pageBreakBefore: true, children: [new TextRun('Lời nói đầu')] }),
  P('Cảm ơn quý đơn vị đã sử dụng **sohoa-sm**. Tài liệu này hướng dẫn chi tiết cách sử dụng 4 chức năng chính của phần mềm: **Đếm trang A4**, **Tách văn bản**, **Sinh mục lục hồ sơ** và **Bóc tách dữ liệu**.'),
  P('Trước khi sử dụng, xin đọc kỹ **Chương 1. Trước khi sử dụng**, đặc biệt các mục **CHÚ Ý** về an toàn dữ liệu. Nên giữ tài liệu ở nơi dễ tra cứu khi cần.'),
  H2('Cách đọc tài liệu'),
  dau('Mỗi chương ứng với một chức năng. Đầu chương có **sơ đồ màn hình đánh số đỏ** và bảng giải thích tên gọi, chức năng từng phần.'),
  dau('Các thao tác được viết thành **Bước 1, Bước 2…** theo đúng thứ tự thực hiện; sau mỗi bước quan trọng có dòng **→ Kết quả** để đối chiếu.'),
  dau('Tên nút, menu, ô nhập trên màn hình được viết **đậm**; phím được viết như `Enter`, `Ctrl+Z`; tên file, thư mục như `<thư mục>_dem.txt`.'),
  dau('Hình minh hoạ chụp từ phần mềm với dữ liệu mẫu; màn hình thực tế có thể khác đôi chút theo phiên bản và kích thước cửa sổ.'),
  H2('Ký hiệu trong tài liệu'),
  ...bang(['Ký hiệu', 'Ý nghĩa'], [
    ['**CHÚ Ý**', 'Nội dung phải tuân thủ; nếu bỏ qua có thể mất dữ liệu, sai kết quả hoặc lộ thông tin.'],
    ['**LƯU Ý**', 'Điều kiện, giới hạn cần biết để thao tác đúng.'],
    ['**MẸO**', 'Cách làm nhanh hơn hoặc thuận tiện hơn.'],
    ['**THAM KHẢO**', 'Thông tin bổ sung, mục liên quan trong tài liệu.'],
  ], [2000, 7026]),
  P('**Lưu lên máy chủ**: PDF luôn được ghi ở thư mục trên máy trước, sau đó tải lên MinIO / S3 / GCS. Nếu tải lỗi (sai khoá, không có bucket, mất mạng) bản trên máy vẫn còn và app hiện danh sách file chưa lên cùng nút **Thử lại tải lên**. Mỗi PDF tạo ra vẫn tính 1 lượt, tải lên không tính thêm; Bóc tách (nếu bật) dùng bản trên máy.'),
  ...hop('tk', ['Trong phần mềm, bấm `F1` hoặc menu **Trợ giúp › Hướng dẫn sử dụng** để xem hướng dẫn nhanh của từng chức năng.']),
);

// Mục lục
them(
  new Paragraph({ heading: HeadingLevel.HEADING_1, pageBreakBefore: true, children: [new TextRun('Mục lục')] }),
  new TableOfContents('Mục lục', { hyperlink: true, headingStyleRange: '1-2' }),
  P('(Nếu mục lục trống: trong Word bấm chuột phải vào vùng này › **Update Field** › **Update entire table**.)', { run: { italics: true, color: MAU.phu, size: 18 } }),
);

// ===== Chương 1 =====
them(batDauChuong('Trước khi sử dụng'));
them(H2('1.1 Giới thiệu phần mềm'),
  P('**sohoa-sm** là ứng dụng máy tính hỗ trợ các khâu của nghiệp vụ số hoá tài liệu lưu trữ. Phần mềm chạy trên máy người dùng, không cần cài đặt, gồm các chức năng:'),
  ...bang(['Chức năng', 'Mục đích', 'Đầu ra'], [
    ['**Đếm trang A4**', 'Đếm số trang mọi file PDF trong thư mục (cả thư mục con), phân loại khổ A0–A7 và quy đổi ra số trang A4.', '`<thư mục>_dem.txt`, `_dem_chitiet.txt`'],
    ['**Tách văn bản**', 'Tách hồ sơ PDF scan thành từng văn bản theo tờ index (mã vạch), bỏ trang trắng, gợi ý trang bị xoay; người dùng duyệt trước khi tách.', 'Thư mục `<gốc>_vanban` chứa `<hồ sơ>.1.pdf`, `<hồ sơ>.2.pdf`…'],
    ['**Sinh mục lục hồ sơ**', 'Từ file biên mục Excel/CSV và mẫu DOCX, sinh mục lục văn bản cho từng hồ sơ.', 'Mỗi hồ sơ 1 file DOCX (mặc định `MLHS_{so_ho_so}`)'],
    ['**Bóc tách dữ liệu**', 'Đọc văn bản PDF bằng mô hình AI để lấy số ký hiệu, ngày tháng, tác giả, trích yếu, người ký…', '`<thư mục>_boc_tach.xlsx`, Google Sheet (tuỳ chọn)'],
    ['**Xóa ghim**', 'Xoá vết ghim, kẹp giấy, lỗ bấm, bóng mép trên PDF scan theo vùng góc / cạnh hoặc vẽ tay; giữ nét chữ, vùng bảo vệ; cắt mép / khung (Crop), xoay 90°, nghiêng theo trang chọn; Scan hướng tìm trang trắng / trang cần xoay; xem trước đúng như file xuất.', 'Thư mục `<nguồn>_xoaghim` (giữ thư mục con, giữ tên file)'],
    ['**Ký số**', 'Ký hàng loạt PDF bằng chứng thư trên USB token (PAdES B-T, có dấu thời gian Ban Cơ yếu); đặt vị trí chữ ký; kiểm tra chữ ký và xuất báo cáo PDF.', 'Thư mục `<nguồn>_DaKySo` (giữ thư mục con); báo cáo kiểm tra `.pdf`'],
    ['**Scan Canon**', 'Quét trực tiếp từ máy Canon DR-G1130 / DR-G1100 ra PDF; trang trắng chỉ bị loại sau khi bạn duyệt ở tab Nghi trắng; tuỳ chọn mở Bóc tách sau khi lưu.', 'Các file PDF trong thư mục đích bạn chọn'],
    ['Đổi tên (Bàn giao) · Đóng gói SIP', 'Đang phát triển.', '—'],
  ], [2300, 4426, 2300]),
);
them(H2('1.2 Môi trường hoạt động'),
  ...bang(['Hạng mục', 'Yêu cầu'], [
    ['Hệ điều hành', 'Windows 10/11 64-bit (`sohoa-sm.exe`) · macOS máy chip Apple (`sohoa-sm`)'],
    ['Cài đặt', 'Không cần — một file chạy duy nhất.'],
    ['Bộ nhớ', 'Khuyến nghị RAM 8 GB trở lên khi tách / bóc tách thư mục lớn.'],
    ['Mạng', 'Cần khi: kiểm tra lượt chạy, kiểm tra cập nhật, Bóc tách bằng dịch vụ đám mây, ghi Google Sheet. Lần đầu dùng trên mỗi máy (máy mới, cài lại hệ điều hành, bản 2.3 trở lên lần đầu) phải có mạng để kích hoạt; sau đó các chức năng khác chạy được khi mất mạng tối đa 2 lần (lượt dùng được ghi bù khi có mạng).'],
    ['Định dạng hỗ trợ', 'PDF (kể cả PDF scan) · Excel `.xlsx .xlsb .xls` · CSV · mẫu Word `.docx`'],
  ], [2200, 6826]),
);
them(H2('1.3 Tải về và mở lần đầu'),
  batDauThaoTac,
);
batDauThaoTac();
them(...buoc('Tải file chạy ở trang **github.com/quangtv1/dema4/releases** (bản mới nhất): Windows chọn `sohoa-sm.exe`, macOS chọn `sohoa-sm`.'),
  ...buoc('Chép file vào một thư mục cố định (ví dụ `D:\\SoHoa\\Ung_dung`). Cấu hình và dữ liệu làm việc lưu ở thư mục dữ liệu của người dùng (xem mục 1.5), không phụ thuộc chỗ đặt file chạy.'),
  ...buoc('Mở file. Lần đầu, hệ điều hành có thể chặn vì file chưa ký số với Microsoft / Apple:', null),
  dau('**Windows** (SmartScreen): bấm **More info › Run anyway**.'),
  dau('**macOS**: **System Settings › Privacy & Security › Open Anyway**.'),
  ...buoc('Phần mềm mở vào **Trang chủ**.', 'Thấy các ô chức năng như Hình 2-1.'),
  ...hop('meo', ['Kiểm tra bản mới: menu **Trợ giúp › Kiểm tra cập nhật**. Nếu có bản mới, bấm **Tải bản mới** rồi thay file chạy cũ (dữ liệu làm việc nằm ở thư mục dữ liệu nên không mất khi thay hay dời file chạy).']),
  ...hinh('02-cap-nhat.png', 'Hộp Kiểm tra cập nhật', 420),
);
them(H2('1.4 Lượt chạy (bản quyền)'),
  P('Mỗi máy có một **mã máy** riêng và một **hạn mức lượt chạy dùng chung** cho mọi chức năng. Mỗi lần chạy có kết quả (Đếm, Tách, Sinh mục lục, Bóc tách có ít nhất 1 file đọc được) tính 1 lượt; thao tác thử (ví dụ **Thử đọc** ở Bóc tách) không tính.'),
  P('Khi hết lượt, phần mềm hiện hộp **Liên hệ Sao Mai** kèm mã máy. Gửi mã máy cho Sao Mai để được cấp thêm lượt, sau đó bấm **Kiểm tra lại**.'),
  ...hinh('01-het-luot.png', 'Hộp Liên hệ Sao Mai khi hết lượt (mã máy minh hoạ)', 460),
);
them(H2('1.5 An toàn dữ liệu'),
  ...hop('chuy', [
    'File PDF gốc và thư mục đầu vào **không bị sửa**. Kết quả luôn ghi ra thư mục / file riêng.',
    'Khi dùng **Bóc tách dữ liệu** với dịch vụ đám mây (Gemini, Claude, GPT, OpenRouter), ảnh trang văn bản được gửi tới máy chủ của hãng. **Không dùng dịch vụ đám mây cho tài liệu mật** — hãy dùng máy chủ nội bộ.',
    'Kết quả Bóc tách (kể cả phần sửa tay) được gửi về trạm Sao Mai để sao lưu và nâng chất lượng bóc tách. Thông tin thống kê lượt chạy (tên máy, thư mục, số lượng) cũng được ghi nhận.',
  ]),
  ...hop('luuy', ['Cấu hình, khoá API (mã hoá), lượt chạy, nhãn / cache / log của Tách văn bản, kết quả Bóc tách và lịch sử gần đây nằm trong **thư mục dữ liệu** của người dùng: Windows `%LOCALAPPDATA%\\sohoa-sm`, macOS `~/Library/Application Support/sohoa-sm`. Không xoá thư mục này khi đang xử lý dở.']),
  ...hop('meo', ['Phần đã làm của Tách (nhãn, góc xoay, cờ duyệt, kết quả phân tích) gắn với **nội dung từng file PDF**, không gắn với tên thư mục: đổi tên, di chuyển thư mục, mở thư mục cha hay thư mục con, chép sang ổ khác đều thấy lại, không phải phân tích lại. Cùng 1 file PDF ở nhiều chỗ dùng chung nhãn. Kết quả Bóc tách cũng tìm lại được như vậy. Chỉ mở được 1 cửa sổ phần mềm.']),
);
them(H2('1.6 Làm tiếp trên máy khác'),
  P('Mang phần đang làm dở của một thư mục (Tách văn bản, Bóc tách dữ liệu) sang máy khác để làm tiếp hoặc chia việc cho nhiều người.'),
  ...buoc('Ở màn **Tách văn bản** hoặc **Bóc tách dữ liệu**, mở thư mục cần mang đi, chọn **Tệp tin › Xuất phiên làm việc…**.', 'Phần mềm ghi file `<tên thư mục>.sohoa-sm.zip` (mặc định vào thư mục Tải về) gồm nhãn, góc xoay, cache phân tích và kết quả bóc tách — không có khoá API, lượt chạy, cấu hình.'),
  ...buoc('Ở máy kia, mở thư mục chứa các PDF đó (qua Drive dùng chung, USB…; **cấp nào, tên gì cũng được** — phần mềm khớp theo nội dung file) ở màn tương ứng, chọn **Tệp tin › Nhập phiên làm việc…** và chọn file `.zip`.', 'Hộp xác nhận cho biết số hồ sơ, % PDF khớp với thư mục đang mở và loại tài liệu mới sẽ thêm.'),
  ...buoc('Bấm **Nhập**.', 'Mỗi hồ sơ giữ **bản sửa sau cùng** (máy này hoặc gói); kết quả bóc tách đọc được không bị bản lỗi đè. Hộp kết quả liệt kê hồ sơ hai máy cùng sửa.'),
  ...hop('chuy', ['Nên **chia hồ sơ** cho từng người; không đổi ngưỡng hay **Phân tích lại** giữa chừng; để **đồng hồ máy đúng giờ** (phần mềm chọn bản sửa theo thời điểm sửa).']),
);

// ===== Chương 2 =====
them(batDauChuong('Màn hình chính và thao tác chung'));
them(H2('2.1 Tên gọi các phần của Trang chủ'), ...hinh('01-trang-chu-chu-thich.png', 'Trang chủ sohoa-sm'),
  ...chuThichSo([
    ['Tệp tin', 'Mở, Gần đây, Xuất / Nhập phiên làm việc, Thoát.'],
    ['Chức năng', 'Menu chuyển giữa các chức năng và về Trang chủ; thứ tự theo thứ tự ô đã sắp.'],
    ['Cấu hình', 'Mở trang Cấu hình (sidebar: Đếm trang A4 / Tách văn bản / Sinh mục lục / Bóc tách dữ liệu / Xóa ghim / Ký số / Scan Canon / Dữ liệu ứng dụng; Lưu trên tiêu đề; nút ⧉ thu thành cửa sổ nhỏ).'],
    ['Trợ giúp', 'Hướng dẫn sử dụng (`F1`), Kiểm tra cập nhật, Thông tin phần mềm.'],
    ['Logo và tiêu đề', 'Logo Sao Mai và tiêu đề "Bộ công cụ Sohoa-sm hỗ trợ nghiệp vụ số hóa".'],
    ['Ô chức năng', 'Bấm để mở chức năng (Đếm trang A4, Tách văn bản, Sinh mục lục, Bóc tách dữ liệu, Xóa ghim, Ký số, Scan Canon). Rê chuột xem tóm tắt; nút bút chì ở góc phải để sắp xếp ô bằng kéo thả hoặc ← →.'],
    ['Ô đang phát triển', 'Chức năng sắp có (Đổi tên (Bàn giao), Đóng gói SIP, Nhaplieu.com).'],
    ['Làm tiếp gần đây', '5 thư mục / file vừa làm kèm tình trạng; bấm 1 dòng để mở lại đúng chức năng, đúng thư mục (Bóc tách: cả loại tài liệu; Mục lục: cả sheet, dòng tiêu đề, mẫu). Thư mục đã đổi chỗ → **Chọn lại…**; × bỏ 1 dòng, **Xoá lịch sử** bỏ hết. Chưa làm gì → chỗ này là các thông tin nhanh của phần mềm.'],
    ['Thanh dưới cùng', 'Nút về Trang chủ, website, email hỗ trợ, tên máy, MAC, IP, phiên bản đang dùng.'],
  ]),
);
them(H2('2.2 Màn giới thiệu của từng chức năng'),
  P('Khi mở một chức năng mà chưa chọn đủ đầu vào, phần mềm hiện **màn giới thiệu**: mô tả ngắn và 3 bước thực hiện. Cột trái được **thu gọn**; khi chọn đủ đầu vào (hoặc cấu hình lần trước đã đủ) cột trái tự mở ra.'),
  ...hinh('04-tach-gioi-thieu.png', 'Màn giới thiệu Tách văn bản (cột trái thu gọn)'),
  ...hop('meo', ['Các chữ gạch chân trong 3 bước (ví dụ **Chọn**, **Phân tích**) bấm được như nút tương ứng. Bấm logo Sao Mai góc dưới phải để về Trang chủ.']),
);
them(H2('2.3 Hướng dẫn nhanh (F1)'),
  P('Bấm `F1` ở bất kỳ màn nào để mở **Hướng dẫn sử dụng** của chức năng đang dùng: các bước, nhãn, phím tắt.'),
  ...hinh('02-huong-dan-f1.png', 'Hộp Hướng dẫn sử dụng — tab Tách văn bản', 520),
);
them(H2('2.4 Trang Cấu hình'),
  P('Menu **Cấu hình** mở trang Cấu hình thay cho màn đang làm, chọn sẵn mục của màn đó. **Sidebar trái**: Đếm trang A4, Tách văn bản, Sinh mục lục, Bóc tách dữ liệu, Xóa ghim và **Dữ liệu ứng dụng** (thư mục dữ liệu, Xoá cache phân tích, Dọn dữ liệu cũ). Mục còn thay đổi chưa lưu có **chấm cam**.'),
  P('Hàng tiêu đề: **Khôi phục mặc định** (chỉ mục đang xem) · nhãn số chức năng chưa lưu · **Huỷ thay đổi** · **Lưu** (`Ctrl+S`, lưu xong vẫn ở trang) · nút cửa sổ. **Quay lại** (hoặc `Esc`) về màn trước; còn thay đổi thì hỏi **Không lưu / Ở lại / Lưu và quay lại**.'),
  ...hinh('02-cau-hinh.png', 'Trang Cấu hình — mục Tách văn bản, 2 chức năng chưa lưu'),
  ...hop('meo', ['Nút ⧉ cạnh **Lưu** (`Ctrl+M`) thu trang thành **cửa sổ** nổi trên màn đang làm; nút □ trở lại toàn cửa sổ. Nút cạnh **Quay lại** (`Ctrl+B`) thu sidebar thành dải biểu tượng. Hai lựa chọn này được nhớ.']),
  ...hinh('02-cau-hinh-cua-so.png', 'Trang Cấu hình dạng cửa sổ thu nhỏ'),
);

// ===== Chương 3: Đếm =====
them(batDauChuong('Đếm trang A4'));
them(H2('3.1 Tổng quan'),
  P('Đếm số trang của mọi file PDF trong thư mục (gồm thư mục con), xếp khổ theo **cạnh dài** của trang (không phụ thuộc dọc / ngang) và quy đổi ra **số trang A4** theo hệ số. Có thể kiểm tra thêm DPI và chữ ký số.'),
  ...hinh('03-dem-gioi-thieu.png', 'Màn giới thiệu Đếm trang A4'),
);
them(H2('3.2 Thao tác'));
batDauThaoTac();
them(...buoc('Mở **Chức năng › Đếm trang A4**. Bấm **Chọn**, chọn thư mục chứa PDF (quét cả thư mục con).'),
  ...buoc('Tuỳ chọn: tích **Check ký số** (kiểm tra file đã ký số) và/hoặc **Check DPI** (độ phân giải) — chạy chậm hơn.'),
  ...buoc('Bấm **Đếm**. Có thể bấm **Dừng** để ngừng giữa chừng.', 'Bảng hiện từng trang: khổ, hướng, DPI, ký số, cảnh báo; hàng tab trên bảng đếm số trang theo khổ.'),
  ...hinh('03-dem-ket-qua.png', 'Kết quả Đếm trang A4'),
  ...buoc('Lọc bằng hàng tab **Tất cả / A0…A7**, hoặc bấm số **Cảnh báo**, **File lỗi**, **Ký số** ở dòng tổng. Bấm tên file để mở PDF.'),
  ...buoc('Khi xong, popup kết quả có **Mở kết quả** và **Copy dữ liệu** (dán thẳng vào Excel).', 'Tự lưu `<thư mục>_dem.txt` (tổng hợp) và `<thư mục>_dem_chitiet.txt` (từng trang) cạnh thư mục.'),
);
them(H2('3.3 Cách quy đổi ra A4'),
  ...bang(['Khổ', 'A0', 'A1', 'A2', 'A3', 'A4', 'A5', 'A6', 'A7'], [['Hệ số mặc định', '16', '8', '4', '2', '1', '0,5', '0,25', '0,125']], [1826, 900, 900, 900, 900, 900, 900, 900, 900]),
  P('**Quy A4** = Σ (số trang mỗi khổ × hệ số). Ví dụ 10 trang A3 + 5 trang A4 = 10×2 + 5×1 = **25**.'),
  P('**Sát ngưỡng**: cạnh dài đã đi ≥ 80 % quãng tới khổ kề bên → nên mở file xem lại. Trang lớn hơn A0 (cạnh dài > 1399 mm) quy theo diện tích ÷ A4 hoặc hệ số cố định (đặt ở Cấu hình).'),
);
them(H2('3.4 Cấu hình Đếm trang A4'),
  P('Menu **Cấu hình › Đếm trang A4**: hệ số quy A4 cho từng khổ, cách tính trang lớn hơn A0, ranh giới giữa các khổ (kéo vạch trên thước; gõ **Thử cạnh dài** để xem trang thuộc khổ nào). **Lưu** áp cho lần đếm sau; **Mặc định** trả về giá trị gốc.'),
  ...hinh('03-dem-cau-hinh.png', 'Cấu hình › Đếm trang A4', 520),
);

// ===== Chương 4: Tách =====
them(batDauChuong('Tách văn bản'));
them(H2('4.1 Tổng quan'),
  P('Tách mỗi hồ sơ PDF scan thành nhiều văn bản. Phần mềm tự đọc mã vạch trên **tờ index** (tờ phân cách), nhận trang trắng và đoán trang bị xoay; người dùng **duyệt và sửa nhãn** trước khi tách. File PDF gốc không bị sửa.'),
  ...bang(['Nhãn trang', 'Ý nghĩa', 'Khi tách'], [
    ['**Index** (I)', 'Tờ mã vạch phân cách văn bản.', 'Là điểm cắt, trang bị bỏ.'],
    ['**Trắng** (B)', 'Trang trắng, bìa, chữ thấm mặt sau.', 'Trang bị bỏ.'],
    ['**Split** (S)', 'Văn bản mới bắt đầu từ trang này (dùng khi thiếu tờ index).', 'Là điểm cắt, trang được giữ.'],
    ['**Nội dung** (C)', 'Trang chưa gắn nhãn.', 'Giữ trong văn bản.'],
    ['**Nghi trắng**', 'Máy đoán là trắng nhưng chưa chắc.', '**Phải duyệt** trước khi tách.'],
    ['**Nghi xoay**', 'Máy đoán trang bị xoay (90° / 180° / 270°).', '**Phải duyệt** trước khi tách.'],
  ], [2000, 4026, 3000]),
);
them(H2('4.2 Tên gọi các phần — tab Hồ sơ'), ...hinh('04-tach-chu-thich.png', 'Tab Hồ sơ đang lọc nhóm Nghi trắng'),
  ...chuThichSo([
    ['Thư mục hồ sơ PDF', 'Thư mục chứa các hồ sơ PDF; bấm **Chọn** để đổi, ⓧ để đóng thư mục.'],
    ['Phân tích / Phân tích lại', 'Đọc mã vạch, nhận trang trắng, đoán xoay cho mọi hồ sơ.'],
    ['Tab Hồ sơ / Văn bản', '**Hồ sơ**: duyệt nhãn từng trang. **Văn bản**: xem trước văn bản sẽ tách ra.'],
    ['Cột hồ sơ', 'Danh sách file PDF (số trang, Index, Trắng, số văn bản). Bấm 1 hồ sơ để chỉ xem hồ sơ đó. Dòng tô xanh nhạt = file chứa trang đang chọn.'],
    ['Bộ lọc nhóm', 'Tất cả · Index · Trắng · Nghi trắng · Nghi xoay; **Điểm cắt** = các trang Index + Split. Mỗi nhóm nhớ trang đang làm.'],
    ['Nút gán nhãn', '**S I B** gán nhãn, hoàn tác / làm lại, xoá khỏi lưới.'],
    ['Xoay · cỡ ảnh · sắp xếp', 'Xoay 90° / 180°, phóng to / thu nhỏ ảnh lưới, sắp xếp (vd theo Dung lượng để dồn trang index / trắng).'],
    ['Dải gán nhãn', 'Chỉ ở nhóm Nghi trắng / Nghi xoay: chọn nhãn rồi **Xong (Enter)**.'],
    ['Ô trang', 'Ảnh trang + tên `<hồ sơ>.<trang>`. Nhãn góc **Trắng?** / **90°?** = trang nghi.'],
    ['Trạng thái lưu', 'Tự động lưu nhãn vào `index_and_blank.txt`; thông báo gán nhãn hiện ngay phía trên.'],
    ['Tách', 'Tách mọi hồ sơ theo nhãn. Chỉ chạy khi đã duyệt hết Nghi trắng / Nghi xoay.'],
    ['Tìm hồ sơ', 'Lọc cột hồ sơ theo tên; nút ‹| thu gọn cột trái.'],
  ]),
);
them(H2('4.3 Quy trình tách'));
batDauThaoTac();
them(...buoc('Mở **Chức năng › Tách văn bản**, bấm **Chọn**, chọn thư mục hồ sơ PDF.'),
  ...buoc('Bấm **Phân tích**.', 'Lưới trang hiện ngay; nhãn tự động (Index, Trắng, Nghi trắng, Nghi xoay) đến dần theo từng hồ sơ. Có thể **Dừng** và phân tích tiếp lần sau.'),
  ...hinh('04-tach-ho-so-anh-that.png', 'Tab Hồ sơ sau khi phân tích (dữ liệu mẫu)'),
  ...buoc('Kiểm tra nhãn ở nhóm **Tất cả**. Chọn trang (bấm, `Ctrl`+bấm, `Shift`+bấm, kéo khung) rồi bấm `S` / `I` / `B` để gán, `C` để bỏ nhãn.'),
  ...buoc('Duyệt hết nhóm **Nghi trắng** và **Nghi xoay** (xem 4.4, 4.5).', 'Số trong ngoặc của 2 nhóm về 0.'),
  ...buoc('Chuyển sang tab **Văn bản** để xem trước từng văn bản sẽ tách (chế độ Lưới · 1 trang · 2 trang). Có thể xoay hoặc **Bỏ khỏi văn bản**.'),
  ...hinh('04-tach-van-ban.png', 'Tab Văn bản'),
  ...buoc('Bấm **Tách**.', 'Tạo thư mục `<gốc>_vanban` giữ nguyên cấu trúc thư mục con; mỗi hồ sơ một thư mục chứa `<hồ sơ>.1.pdf`, `<hồ sơ>.2.pdf`…'),
  ...hinh('04-tach-xong.png', 'Popup Tách xong', 460),
  ...hop('luuy', ['Nếu còn trang Nghi trắng / Nghi xoay chưa duyệt, bấm **Tách** sẽ hiện hộp nhắc kèm nút đi duyệt.']),
  ...hinh('04-tach-chua-duyet.png', 'Hộp nhắc khi còn trang chưa duyệt', 460),
);
them(H2('4.4 Duyệt Nghi trắng'),
  P('Chọn bộ lọc **Nghi trắng**. Với trang đang chọn, dải vàng hiện **Trang … gán nhãn:**.'),
  ...hinh('04-tach-file-dang-xem.png', 'Thông báo gán nhãn ngay trên dòng Tự động lưu; dòng hồ sơ chứa trang đang chọn tô xanh nhạt'),
);
batDauThaoTac();
them(...buoc('Bấm `B` (Trắng — mặc định), `C` (Nội dung), `I` (Index) hoặc `S` (Split) để **chọn** nhãn thật của trang (nút chuyển xanh). Lúc này trang **chưa** bị đổi.'),
  ...buoc('Bấm `Enter` (hoặc **Xong**) để áp.', 'Trang rời khỏi nhóm Nghi trắng; phần mềm tự chọn trang nghi kế tiếp; dòng vàng **“… được gán nhãn: …”** hiện phía trên **Tự động lưu**.'),
  ...hop('chuy', ['Trong nhóm Nghi trắng, chỉ `Enter` / **Xong** mới áp nhãn. Bấm nhãn **Trắng?** trên ảnh cũng chỉ chọn sẵn Trắng, chưa áp.', 'Phím `Backspace` xoá trang khỏi lưới (sau 150 ms); phím do bộ gõ tiếng Việt (Unikey/EVKey) tự gửi khi gõ dấu sẽ được bỏ qua.']),
);
them(H2('4.5 Duyệt Nghi xoay'),
  ...hinh('04-tach-nghi-xoay-luoi.png', 'Nhóm Nghi xoay — dải cam'),
);
batDauThaoTac();
them(...buoc('Bấm `Enter` (**1. Xoay thử**): trang được xoay theo góc máy đề xuất.'),
  ...buoc('Nếu chưa đúng: `R` xoay thêm 90°, `Shift+R` xoay 180°, `C` về như cũ.'),
  ...buoc('Bấm `Enter` lần nữa (**2. Đúng rồi, tiếp**).', 'Trang rời nhóm Nghi xoay, chuyển sang trang kế; thông báo “… đã xác nhận xoay …°”.'),
);
them(H2('4.6 Hộp phóng to 1 trang'),
  P('Bấm đúp vào ảnh (hoặc `Enter` ở nhóm thường) để mở hộp phóng to. Bên trái là **cột ảnh nhỏ** các trang của nhóm đang xem; bấm ảnh nào để xem trang đó.'),
  ...hinh('04-tach-phong-to-tat-ca.png', 'Hộp phóng to — nhóm Tất cả: cột ảnh + dải gán nhãn'),
  ...bang(['Nhóm', 'Trong hộp phóng to'], [
    ['Tất cả · Index · Trắng · Điểm cắt', '`B` `C` `I` `S` chọn nhãn → `Enter` / **Xong** áp và sang trang kế. Chưa chọn gì thì `Enter` giữ nhãn hiện tại, chỉ sang trang.'],
    ['Nghi trắng', 'Như trên, mặc định Trắng; trang đã duyệt rời cột ảnh.'],
    ['Nghi xoay', '`Enter` xoay thử → `Enter` đúng rồi, tiếp; `R` / `Shift+R` / `C` chỉnh tay.'],
  ], [2800, 6226]),
  P('Sau khi áp, hộp luôn **tiến về cuối danh sách**; trang không còn thuộc nhóm thì rời cột ảnh; hết cuối danh sách thì quay về đầu; hết trang thì hộp tự đóng. `←` `→` chuyển trang, `+` `−` phóng to / thu nhỏ, `Esc` đóng.'),
  ...hinh('04-tach-phong-to-nghi-trang.png', 'Hộp phóng to — nhóm Nghi trắng'),
);
them(H2('4.7 Phím tắt'),
  ...bang(['Nhóm', 'Phím / thao tác'], [
    ['Chọn trang', 'Bấm · `Ctrl`+bấm thêm/bớt · `Shift`+bấm chọn dải · kéo khung · `←` `→` `↑` `↓` `Home` `End` `PgUp` `PgDn` · `Ctrl+A` chọn hết · `Esc` bỏ chọn'],
    ['Xem', '`Enter` hoặc bấm đúp: xem lớn · chuột phải: menu thao tác'],
    ['Nhãn', '`S` `I` `B` gán / bấm lại để huỷ · `C` bỏ nhãn (Nghi trắng: chọn rồi `Enter`)'],
    ['Xoay · xoá', '`R` 90° · `Shift+R` 180° · `Delete` / `Backspace` xoá khỏi lưới (tab Văn bản: bỏ khỏi văn bản)'],
    ['Hoàn tác', '`Ctrl+Z` hoàn tác · `Ctrl+Y` làm lại — riêng từng nhóm lọc'],
    ['Khác', '`Ctrl+S` lưu nhãn (khi lưu bằng tay) · `Ctrl`+cuộn chuột: cỡ ảnh · `F1` hướng dẫn'],
  ], [2000, 7026]),
);
them(H2('4.8 Cấu hình Tách PDF'),
  P('Menu **Cấu hình › Tách văn bản**: ngưỡng nhận trang trắng, loại mã vạch, độ tin cậy nhận xoay, mẫu tên file kết quả (`{hoso}.{n}`), thư mục kết quả, lưu nhãn tự động hoặc bằng tay.'),
  ...hinh('04-tach-cau-hinh.png', 'Cấu hình › Tách văn bản', 520),
);

// ===== Chương 5: Mục lục =====
them(batDauChuong('Sinh mục lục hồ sơ'));
them(H2('5.1 Tổng quan'),
  P('Từ **file biên mục** (Excel/CSV: mỗi văn bản một dòng, các dòng cùng hồ sơ liền nhau) và **mẫu mục lục** DOCX, sinh mục lục văn bản cho từng hồ sơ. Kết quả Bóc tách dữ liệu dùng được trực tiếp làm file biên mục.'),
  ...hinh('05-muc-luc-gioi-thieu.png', 'Màn giới thiệu Sinh mục lục'),
);
them(H2('5.2 Thao tác'));
batDauThaoTac();
them(...buoc('**File biên mục**: bấm **Chọn** file `.xlsx .xlsb .xls` hoặc `.csv`; chọn **Sheet** và **Dòng tiêu đề** (số dòng như Excel hiển thị). Nút ⌄ cuối dòng hiện 10 dòng đầu để kiểm tra.'),
  ...buoc('**Mẫu mục lục**: chọn 1 trong 4 mẫu có sẵn hoặc **Chọn** mẫu DOCX riêng (biến viết dạng `{ten_bien}`).', 'Cột trái mở ra, tab **Mẫu** hiện trang mẫu và bảng biến.'),
  ...hinh('05-muc-luc-mau.png', 'Tab Mẫu: biến tự khớp với cột cùng tên'),
  ...buoc('Biến tự khớp với cột cùng tên. Bấm ô **Lấy từ** để chọn cột khác hoặc gõ giá trị cố định rồi `Enter`. **Nhóm theo** (chân cột trái) = cột dùng để tách hồ sơ.'),
  ...hinh('05-muc-luc-lay-tu.png', 'Chọn nguồn cho biến'),
  ...buoc('Tab **Kết quả**: xem trước mục lục từng hồ sơ; dấu **!** = hồ sơ có ô trống ở cột đã ghép.'),
  ...hinh('05-muc-luc-ket-qua.png', 'Tab Kết quả'),
  ...buoc('Bấm **Sinh mục lục** (tuỳ chọn **Kèm PDF**).', 'Mỗi hồ sơ một file DOCX, tên theo mẫu ở Cấu hình (mặc định `MLHS_{so_ho_so}`); popup kết quả có **Mở thư mục**.'),
);
them(H2('5.3 Màu biến'),
  ...bang(['Loại biến', 'Ý nghĩa'], [
    ['Thông tin hồ sơ', 'In một lần (tiêu đề, số hồ sơ…), lấy ở dòng đầu của hồ sơ.'],
    ['Bảng văn bản', 'Biến trong hàng mẫu của bảng: mỗi văn bản (mỗi dòng Excel) thêm một hàng.'],
    ['Tự động', '`{trang_so}` `{tong_so_trang}`: Word tự tính khi in.'],
    ['Chưa ghép', 'Giữ nguyên `{bien}` trong file kết quả.'],
  ], [2400, 6626]),
  ...hop('meo', ['Hộp **Ghép biến…** cho phép ghép nhiều biến cùng lúc; rê chuột lên dòng biến để thấy vị trí trên trang mẫu.']),
  ...hinh('05-muc-luc-ghep-bien.png', 'Hộp Ghép biến', 520),
  ...hinh('05-muc-luc-cau-hinh.png', 'Cấu hình › Sinh mục lục (thư mục kết quả, mẫu tên file)', 520),
);

// ===== Chương 6: Bóc tách =====
them(batDauChuong('Bóc tách dữ liệu'));
them(H2('6.1 Tổng quan'),
  P('Đọc văn bản PDF bằng **mô hình AI đọc ảnh** để lấy các trường thông tin (số ký hiệu, ngày tháng, tác giả, trích yếu, người ký…). Mô hình có thể là **máy chủ nội bộ** (vLLM / Ollama / LM Studio) hoặc dịch vụ đám mây (**Gemini, Claude, GPT, OpenRouter**).'),
  ...hop('chuy', ['Mỗi trang cần đọc được gửi tới mô hình đã chọn. Với dịch vụ đám mây, ảnh văn bản ra khỏi mạng đơn vị — **không dùng cho tài liệu mật**. Khoá API được lưu mã hoá trên máy.']),
);
them(H2('6.2 Tên gọi các phần — tab Kết quả bóc'), ...hinh('06-boc-tach-chu-thich.png', 'Tab Kết quả bóc'),
  ...chuThichSo([
    ['Nguồn văn bản', 'Máy tính (thư mục trên máy, ổ mạng, Google Drive for Desktop) hoặc nguồn khác.'],
    ['Chọn', 'Chọn thư mục PDF (gồm thư mục con).'],
    ['Loại tài liệu', 'Văn bản hành chính, Hồ sơ đất đai, Hợp đồng hoặc loại riêng — quyết định các trường cần đọc.'],
    ['Mô hình đọc · Kiểm tra', 'Mô hình đã khai ở Cấu hình › Bóc tách dữ liệu; **Kiểm tra** thử kết nối.'],
    ['Ghi ra', 'Excel (luôn ghi) và Google Sheet (tuỳ chọn); **Mở Sheet**.'],
    ['Tab Trường dữ liệu / Kết quả bóc', 'Cấu hình trường và thử đọc / xem kết quả từng file.'],
    ['Danh sách file', 'Tên file, số trang, số trường đọc được (vd 6/6) hoặc **Lỗi**.'],
    ['Xem PDF', 'Trang PDF của file đang xem (1 trang hoặc 2 trang).'],
    ['Thanh công cụ', 'Phóng to, xem 1/2 trang, **ReOCR** (đọc lại file này), **Lưu** (lưu phần sửa tay).'],
    ['Các trường', 'Giá trị đã đọc; sửa tay trực tiếp rồi **Lưu**.'],
    ['Ô tìm / lọc', 'Lọc theo tên file, `lỗi`, `5/6`…'],
    ['Bảng kết quả', 'Mọi file một bảng; **Mở Excel** / **Mở GSheet**.'],
    ['Bắt đầu / Chạy lại (n)', 'Đọc mọi file / đọc lại các file đang hiện sau khi lọc.'],
  ]),
);
them(H2('6.3 Chuẩn bị mô hình đọc (Cấu hình › Bóc tách dữ liệu)'),
  P('Mở **Cấu hình › Bóc tách dữ liệu › Mô hình đọc**, chọn nhà cung cấp:'),
  ...bang(['Nhà cung cấp', 'Cần khai'], [
    ['Máy chủ nội bộ', 'Địa chỉ chuẩn OpenAI `http://<máy>:<cổng>/v1` (vLLM 8000 · Ollama 11434 · LM Studio 1234) và model.'],
    ['Gemini', 'Kiểu khoá **Vertex AI (express)** hoặc **AI Studio**, dán khoá API. Model mặc định `gemini-3.7-flash`.'],
    ['Claude · GPT · OpenRouter', 'Dán khoá API; địa chỉ và danh sách model có sẵn.'],
  ], [2400, 6626]),
  P('Bấm **Kiểm tra kết nối** để thử. Địa chỉ dịch vụ đám mây sửa được khi đi qua proxy riêng (bắt buộc `https://`).'),
  ...hinh('06-cau-hinh-noi-bo.png', 'Khai máy chủ nội bộ', 520),
  ...hinh('06-cau-hinh-gemini.png', 'Khai Gemini (Vertex AI)', 520),
);
them(H2('6.4 Thao tác bóc tách'));
batDauThaoTac();
them(...buoc('Mở **Chức năng › Bóc tách dữ liệu**. **Nguồn văn bản**: bấm **Chọn** thư mục PDF.'),
  ...buoc('**Mô hình đọc**: chọn mô hình; bấm **Kiểm tra**.'),
  ...buoc('**Loại tài liệu**: chọn loại.', 'Đủ 3 đầu vào → màn giới thiệu chuyển sang các tab, cột trái mở ra.'),
  ...hinh('06-boc-tach-gioi-thieu.png', 'Màn giới thiệu: các bước đã xong có dấu ✓'),
  ...buoc('Tab **Trường dữ liệu**: xem các trường, **Câu lệnh** gửi mô hình; bút chì (hoặc bấm đúp 1 dòng) để sửa tên cột, mô tả, chuẩn hoá, thứ tự.'),
  ...hinh('06-boc-tach-truong.png', 'Tab Trường dữ liệu'),
  ...buoc('**Thử đọc** file đang xem để kiểm tra (không trừ lượt chạy).'),
  ...hinh('06-boc-tach-thu-doc.png', 'Kết quả Thử đọc'),
  ...buoc('Bấm **Bắt đầu**.', 'Tab **Kết quả bóc** hiện từng file đang đọc; thanh đáy đếm file, trường, thời gian.'),
  ...hinh('06-boc-tach-dang-boc.png', 'Đang bóc tách'),
  ...buoc('Kiểm tra từng file, sửa tay ô sai rồi **Lưu**. File đọc sai có thể **ReOCR** (đọc lại riêng file đó).'),
  ...buoc('Lọc file lỗi (gõ `lỗi` hoặc `5/6` vào ô tìm) rồi **Chạy lại (n)** để đọc lại các file đang hiện.'),
  ...hinh('06-boc-tach-loc-loi.png', 'Lọc file lỗi để chạy lại'),
  ...buoc('Khi xong, popup tổng kết có **Mở Excel**, **Mở GSheet**.', '`<thư mục>_boc_tach.xlsx` cạnh thư mục nguồn (hoặc thư mục đặt ở Cấu hình): mỗi file 1 dòng, nạp thẳng vào Sinh mục lục.'),
  ...hinh('06-boc-tach-xong.png', 'Popup Bóc tách xong', 520),
);
them(H2('6.5 Ghi Google Sheet'),
  P('Ở **Cấu hình › Bóc tách dữ liệu › Ghi kết quả**: dán link Google Sheet, tên tab (để trống = tên thư mục nguồn), cách ghi **Khoá service account** hoặc **Apps Script**; bấm **Ghi thử 1 dòng** để kiểm tra quyền. Bật ô **Google Sheet** ở màn chính để ghi.'),
  P('Tab trên Sheet là bản sao kết quả như file Excel. Có thay đổi (đọc xong file, Lưu, ReOCR) thì phần mềm tự ghi lại cả tab, **tối đa 1 lần mỗi phút**; mất mạng thì tự thử lại.'),
  ...hinh('06-cau-hinh-ghi.png', 'Cấu hình › Bóc tách dữ liệu › Ghi kết quả', 520),
  ...hop('luuy', ['Nếu đơn vị đã dán script Apps Script mẫu từ bản trước 2.1.2, cần dán lại script mới (`sohoa-sm/apps-script-mau/boc_tach.gs`) để tránh ghi trùng dòng.']),
);

// ===== Chương 7: Xóa ghim =====
them(batDauChuong('Xóa ghim'));
them(H2('7.1 Tổng quan'),
  P('Xoá vết **ghim, kẹp giấy, lỗ bấm, bóng mép** trên PDF scan. Mỗi **vùng** là một khung trên trang: trong khung, điểm tối hơn màu nền đủ nhiều (theo **Mức xoá**) được coi là vết và tô lại bằng màu nền, mép chỗ xoá chuyển dần sang màu giấy; nét chữ rất đậm được giữ (**Bảo vệ nét đen**). Mặc định file gốc không bị sửa — kết quả ghi vào thư mục `<nguồn>_xoaghim` (giữ thư mục con, giữ **tên file gốc**), hoặc cạnh file gốc, hoặc ghi đè (tuỳ **File đích**).'),
  P('Đầu thanh công cụ có hai công cụ: **Xóa ghim** (vùng xoá / bảo vệ) và **Crop** (cắt mép, khung giữ); phím `Tab` đổi qua lại, mỗi công cụ nhớ phạm vi trang riêng. **Xoay 90°** và **Nghiêng** dùng ở cả hai. Mỗi trang xử lý theo thứ tự: xoá ghim (theo toạ độ trang gốc) → xoay 90° → nghiêng → cắt. Trang chỉ xoay thì chép nguyên và đổi `/Rotate` (ảnh nhúng giữ nguyên byte); trang chỉ cắt thì đặt lại khung hiển thị (CropBox) mà **không vẽ lại** — phần ngoài khung vẫn nằm trong file nhưng bị ẩn, nên cắt để bỏ thông tin phải dùng cách khác.'),
  P('Màn gồm: cột **Danh sách** bên trái (kéo mép để đổi rộng, thu nhỏ thành dải dọc); thanh công cụ chia đôi đúng ranh giới **Gốc | Đích** — nửa trái chọn vùng, nửa phải **Đầu vào** / **File đích**; hai khung **Gốc** (có cột trang thu nhỏ) và **Đích** rộng bằng nhau, cuộn cùng nhau; thanh đáy chuyển trang, kiểu xem, tỉ lệ và nút **Thực hiện (n)**. Gốc và Đích hiện trang đã xoay / nghiêng / cắt; nút **×** ở tiêu đề Gốc đóng đầu vào.'),
  ...hinh('07-xoa-ghim.png', 'Màn Xóa ghim — Danh sách, thanh công cụ, Gốc | Đích; vùng cạnh trái đang chọn, vùng bảo vệ (hồng, nét đứt) giữ số trang'),
  ...hop('luuy', ['Nên **Xóa ghim trước** rồi mới gắn nhãn ở Tách: file kết quả là file mới, nhãn Tách gắn trên file gốc không theo sang.', 'Xóa ghim chỉ tô lại vùng có vết — **không** phải công cụ che thông tin.']),
);
them(H2('7.2 Thao tác'));
batDauThaoTac();
them(...buoc('Mở **Chức năng › Xóa ghim**. Bấm **Mở file pdf** / **Mở thư mục** giữa màn (hoặc **Tệp tin › Mở file PDF… / Mở thư mục…**, nút **File** / **Thư mục** ở ô **Đầu vào**, kéo thả vào cửa sổ).', 'Danh sách liệt kê các PDF (cả thư mục con); file kết quả `*_xoaghim` bị bỏ qua. Thư mục mới chưa có vùng nào — bật góc / cạnh / mép theo nhu cầu.'),
  ...buoc('Biểu tượng **Góc** / **Cạnh**: bấm đúng góc / cạnh trên hình trang giấy để thêm vùng, bấm lại để bỏ. Vùng mới áp theo **phạm vi trang** đang chọn (mục 7.5). Chọn vùng (bấm trên ảnh Gốc hoặc ô **Vùng**) để chỉnh **Rộng / Cao** (% trang) và **Mức xoá** (0–100, cao = xoá mạnh; trên 60 phủ dần cả vùng về màu giấy, 100 = một màu giấy đặc) bằng thanh trượt hoặc ô số; kéo cạnh phía trong của khung để đổi cỡ. Cạnh luôn hết chiều dài trang, chỉ đổi bề dày.'),
  ...buoc('Biểu tượng **Tùy biến**: nửa trên **−** vẽ vùng xoá, nửa dưới **+** vẽ vùng bảo vệ; kéo chuột trên ảnh Gốc (`Esc` để thôi). Khi vẽ / chọn vùng xoá vẽ tay có thêm **Vô đối** (xoá cả trong vùng bảo vệ). Vùng vẽ tay áp theo phạm vi trang đang chọn.'),
  ...buoc('Chọn nhiều vùng như AutoCAD: kéo khung **sang phải** chọn vùng nằm trọn trong khung, **sang trái** chọn vùng chạm khung; `Shift` + bấm thêm / bớt, `Ctrl+A` chọn hết. Kéo thân để di chuyển cả nhóm. `Delete` xoá ngay vùng vẽ đang chọn; chuột phải: xoá, đổi xoá ↔ bảo vệ, nhân bản, phạm vi trang. Nút **Xóa vùng vẽ** xoá mọi vùng Tùy biến (có hỏi lại); góc / cạnh giữ nguyên. `Ctrl+Z` hoàn tác.'),
  ...buoc('Xem khung **Đích** — đúng là ảnh sẽ ghi vào file (cùng độ phân giải, cùng cách xoá; chỉ khác ở bước nén JPEG). ◂ ▸ trên tiêu đề Gốc hoặc `[` `]` đổi file; trang thu nhỏ, `PageUp` / `PageDown` hoặc ô số trang để đổi trang; **Liên tiếp / Từng trang**, vừa ngang / vừa cao, tỉ lệ 25–150 %, `Ctrl` + cuộn chuột hoặc `+` `-` `=` để phóng.'),
  ...buoc('Bấm **Thực hiện (n)** góc dưới phải — n = số file đã tick cần chạy. Hộp **Thực hiện** luôn hiện: chọn nơi lưu (**Thư mục riêng** / **Cạnh file gốc** / **Ghi đè file gốc**), **Chỉ file có sửa** hoặc **Tất cả file đã tick**; **Nhớ lựa chọn này** chỉ chọn sẵn cho lần sau. Nút **▾** › **Chạy lại mọi file đã tick**.', 'Hộp tiến độ (số file, số trang, thời gian còn lại, **Dừng**) rồi hộp kết quả: **Mở thư mục**, **Mở ở Tách** (mở thư mục kết quả ở màn Tách văn bản).'),
  ...hinh('07-xoa-ghim-xong.png', 'Đã xoá ghim — hộp kết quả; dấu trạng thái cạnh từng file'),
  P('Phím tắt đầy đủ: bấm `F1` ở màn Xóa ghim (bảng **thao tác nhanh**).'),
);
them(H2('7.3 Danh sách, đầu vào và file đích'),
  ...bang(['Mục', 'Lựa chọn', 'Ý nghĩa'], [
    ['Danh sách', 'Sắp xếp', 'Bấm **Tên file** hoặc **Trang** (bấm lại đảo chiều). Ô tick: file được chạy.'],
    ['', 'Lọc', 'Ô lọc tên; ô lọc gộp chọn trạng thái (**Cần chạy**, **Chưa xóa**, **Đã xóa**, **Đã đổi vùng**, **Mất kết quả**) hoặc gõ số trang `1-3, 7, >10`. **Lọc nâng cao** (bấm để mở): khổ A0–A7 (xếp khổ như Đếm A4), chiều, dải trang — mặc định chọn hết, ô không có trang nào thì mờ; tick là lọc ngay, dải trang áp sau 2 giây; **Reset** để bỏ lọc.'],
    ['File đích', '**Thư mục mới**', '`<nguồn>_xoaghim/` hoặc thư mục chọn bằng nút **Chọn**; giữ thư mục con và tên file. ⊗ về mặc định.'],
    ['', '**Cạnh gốc**', '`<tên>_xoaghim.pdf` cùng thư mục với file gốc (danh sách tự ẩn các file này).'],
    ['', '**Ghi đè**', 'Thay thẳng file gốc — không hoàn tác được, nên sao lưu trước. File đã là kết quả ghi đè của lần trước bị bỏ qua ở lần chạy lại (xoay / nghiêng không cộng dồn).'],
  ], [1600, 2200, 5226]),
);
them(H2('7.4 Loại vùng và tuỳ chọn'),
  ...bang(['Mục', 'Lựa chọn', 'Ý nghĩa'], [
    ['Loại', '**Xoá** (góc / cạnh xanh lá, vẽ tay xanh lam)', 'Xoá vết trong vùng, tránh mọi vùng Bảo vệ (lề an toàn 5 điểm ảnh).'],
    ['', '**Bảo vệ** (hồng, nét đứt)', 'Không xoá gì trong vùng (chữ, số trang, dấu, chữ ký sát ghim).'],
    ['', '**Vô đối** (cam)', 'Xoá cả trong vùng Bảo vệ; chạy trước các vùng khác.'],
    ['Tuỳ chọn', '**Nhận diện layout**', 'Mô hình AI tìm khối chữ, bảng… và không xoá vào đó (tô đỏ nhạt trên Gốc). Tải 1 lần (37,5 MB) ở **Cấu hình › Xóa ghim**, dùng ngoại tuyến.'],
    ['', '**Tô nền trắng**', 'Tô trắng đặc toàn bộ mọi vùng xoá (góc, cạnh, vùng vẽ); chỉ chừa vùng Bảo vệ và khối nhận diện layout.'],
  ], [1600, 2600, 4826]),
  P('**Cấu hình › Xóa ghim**: thẻ **theo thư mục** (lưu cùng vùng của thư mục đang mở) — Nhận diện layout, Bảo vệ nét đen, Bảo vệ dấu đỏ / chữ ký xanh, DPI (Gốc / 300 / 200 / 150), chất lượng JPEG, Nén đen trắng, Tô nền trắng, Ghi đè file gốc; thẻ **chung** — Xử lý theo lô 10 trang (song song, nhanh hơn nhưng tốn RAM hơn; tự hạ còn 4 trang khi file có trang nghiêng), Tự lưu vùng, Kiểu xem, Cột trang thu nhỏ, Khung Đích, Cuộn Gốc | Đích cùng nhau.'),
  ...hinh('07-xoa-ghim-cau-hinh.png', 'Cấu hình › Xóa ghim — 4 thẻ, nhãn theo thư mục / chung, nút Tải mô hình'),
  P('Dấu cạnh tên file: **✓ xanh** = đã xoá đúng vùng / tuỳ chọn hiện tại; **↻ cam** = đã xoá nhưng vùng / tuỳ chọn đã đổi; **! đỏ** = file kết quả không còn / đã bị thay; **○ xám** = chưa xoá. **Thực hiện (n)** chỉ chạy các file đã tick chưa xanh (đổi vùng, xoay, nghiêng, cắt hoặc trang bỏ đều làm file thành ↻ cam). Chạy lại ghi đè kết quả cũ của chính file đó; file kết quả là của PDF khác trùng tên thì không ghi đè (báo lỗi file đó).'),
  P('Vùng tự lưu trên máy: vùng chung theo **thư mục** (đổi tên thư mục → phải chọn lại vùng chung), vùng riêng theo **nội dung từng PDF** (đổi tên / di chuyển file vẫn còn). Mang sang máy khác: **Tệp tin › Xuất / Nhập phiên làm việc**. Mỗi lần chạy có ít nhất 1 file ra tính 1 lượt (chung hạn mức); không ra file nào → hoàn lượt.'),
);

them(H2('7.5 Phạm vi trang, Crop, xoay và nghiêng'),
  P('Mọi thao tác (góc / mép, vùng vẽ, dải cắt, khung giữ, xoay, nghiêng) áp theo **phạm vi trang**: **Mọi trang** / **Trang lẻ** / **Trang chẵn** áp cho **mọi file đã tick**; **Trang chọn (N)** chỉ áp cho các trang đang chọn của file đang xem (mỗi trang một mục riêng). Ưu tiên: **Trang chọn > Lẻ / Chẵn > Mọi trang**; xoay và nghiêng lấy mức thắng, **không cộng dồn** (Mọi trang 90° + Trang chọn 180° → trang đó 180°). Số vùng không bị giới hạn (bản phần mềm cũ bỏ qua thư mục có hơn 500 vùng).'),
  P('Chọn trang: bấm trang thu nhỏ = chỉ trang đó; `Ctrl` + bấm thêm / bỏ; `Shift` + bấm chọn dải; `Ctrl+A` ở cột trang thu nhỏ chọn mọi trang; `Esc` về trang đang xem.'),
  ...bang(['Việc', 'Cách làm', 'Ghi chú'], [
    ['Cắt mép', 'Crop › **Mép trên / dưới / trái / phải**', 'Bật = cắt dải 3 % mép đó; mặc định không cắt. Kéo cạnh trong của dải (có ô vuông giữa cạnh) để đổi độ sâu; dải luôn suốt chiều dài mép, không kéo thân hay cạnh gắn mép được. Khi có khung giữ thì dải không kéo nữa. Thư mục đã xử lý bằng bản cũ mở lại không có dải cắt nào.'],
    ['Khung giữ', 'Crop › **Khung giữ**, kéo trên trang Gốc; **Frame ▾** khoá tỉ lệ khổ giấy (`Shift` để kéo tự do)', 'Khung giữ thắng các dải mép; trang ra có khổ theo khung.'],
    ['Xoay 90°', '`R` (phải 90°), `Shift+R` (180°), nút **Trái / Phải 90°**', 'Theo phạm vi đang chọn, cả ngoài Crop. Dòng trạng thái ở đáy hiện góc của trang đang xem ("Tr.N: 270° · nghiêng …").'],
    ['Nghiêng', 'Thanh **Nghiêng** (−45…+45°), `[` `]` bước 0,1° (`Shift` 1°, `Alt` 5°), `0` về 0°', 'Quay quanh tâm trang, phần hở tô màu nền viền (trắng nếu bật Tô nền trắng). Trang nghiêng phải vẽ lại ảnh nên chậm và tốn RAM hơn.'],
    ['Đổi file', '`Alt+←` / `Alt+→`', 'File trước / sau trong Danh sách.'],
  ], [1500, 3900, 3626]),
  ...hinh('07-xoa-ghim-crop.png', 'Crop — chọn Mép trên / dưới / trái / phải hoặc Khung giữ; thanh Nghiêng, Trái / Phải 90°'),
  P('Khổ trang ra **đổi khi cắt / xoay 90°**, nên kết quả **Đếm trang A4** trên thư mục kết quả có thể khác thư mục gốc.'),
);
them(H2('7.6 Scan hướng, Nghi trắng / Nghi xoay và hộp Thực hiện'),
  P('Nút **Scan hướng** (thanh công cụ, sau Xóa vẽ) quét trang trắng và hướng trang của các file đã tick bằng cùng động cơ **Phân tích** của Tách (bỏ quét mã). Trang đã có kết quả Phân tích ở Tách hoặc đã Scan lần trước thì **dùng lại**, không vẽ lại (kết quả Tách chỉ được đọc, không bị ghi); ngưỡng trắng và độ tin cậy xoay lấy từ **Cấu hình › Tách văn bản**. Có thể **Dừng** giữa chừng, lần sau quét tiếp phần còn lại.'),
  P('Quét xong, tab lọc đầu khung Gốc hiện **Tất cả (x/y)** · **Nghi trắng (N)** · **Nghi xoay (N)** (hai mục Nghi mờ khi chưa Scan). Bộ lọc Nghi thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick; bấm đúp ô (hoặc `Space`) phóng to.'),
  ...bang(['Bộ lọc', 'Thao tác', 'Kết quả'], [
    ['Nghi trắng', '`B` Trắng · `C` Nội dung, rồi `Enter` / **Xong** (sang trang kế); `Ctrl+Z` hoàn tác', 'Trang gán **Trắng** bị bỏ khỏi file ra (chỉ những trang này). Trang dưới ngưỡng trắng cũng chỉ là Nghi — không tự bỏ.'],
    ['Nghi xoay', '**1. Xoay thử** (`Enter`) xoay theo đề xuất → **2. Đúng rồi, tiếp** (`Enter`); `R` / `Shift+R` xoay tay; `C` về như cũ', 'Xoay xác nhận được áp khi Thực hiện như xoay Trang chọn.'],
  ], [1500, 4300, 3226]),
  P('Còn trang Nghi chưa duyệt trên file đã Scan hướng thì **Thực hiện** hiện hộp **Chưa thực hiện được** (duyệt hết rồi bấm lại). File chưa Scan không bị chặn.'),
);

// ===== Chương 8: Ký số =====
them(batDauChuong('Ký số'));
them(H2('8.1 Tổng quan'),
  P('Ký hàng loạt PDF bằng **chứng thư số trên USB token**, chuẩn **PAdES B-T**: chữ ký CAdES kèm **dấu thời gian** của Ban Cơ yếu (máy chủ cấp dấu thời gian mặc định `http://tsa.ca.gov.vn/`, đổi ở **Cấu hình › Ký số**). Kết quả ghi vào thư mục `<nguồn>_DaKySo` (giữ thư mục con); file gốc không bị sửa. Ký số tính lượt như chức năng khác (một lô có ít nhất 1 file ra = 1 lượt); **Kiểm tra chữ ký không tính lượt**.'),
  ...hop('luuy', ['Trên **Windows** app dùng kho chứng thư của hệ điều hành (cần cài driver token, ví dụ bit4id). Trên **macOS** app ký qua PKCS#11 nên cần driver token bản **arm64** (Apple Silicon); không có thì chỉ dùng được **Kiểm tra chữ ký**. Token SafeNet chưa được kiểm thử.']),
);
batDauThaoTac();
them(H2('8.2 Ký một thư mục'),
  ...hinh('08-ky-so-gioi-thieu.png', 'Màn đầu Ký số: Đầu vào, Gần đây, Cách làm'),
  ...buoc('Bấm **Chọn thư mục…** (hoặc kéo thả / dán đường dẫn) ở hàng **Đầu vào**; danh sách PDF hiện bên trái, có thể bỏ chọn từng file.'),
  ...buoc('Cắm token, chọn **chứng thư** trong danh sách (chỉ hiện chứng thư thuộc chuỗi Ban Cơ yếu).'),
  ...buoc('Bấm **Ký**; nhập **mã PIN** khi được hỏi. Muốn lần sau khỏi hỏi, bật **Nhớ mã PIN**.', 'PIN được cất bằng DPAPI (Windows) hoặc Keychain (macOS); **Xoá PIN đã lưu** để quên. PIN sai thì PIN đã lưu tự bị xoá.'),
  ...buoc('Theo dõi tiến độ; rút token giữa chừng thì app báo lỗi, cắm lại rồi chạy tiếp.', 'Thư mục `<nguồn>_DaKySo` có các PDF đã ký, giữ cấu trúc thư mục con.'),
  ...hop('chuy', ['**Nhớ mã PIN**: ai dùng được tài khoản hệ điều hành của bạn trên máy này thì dùng được PIN đã lưu. Chỉ bật trên máy cá nhân; PIN không được ghi vào log, cấu hình hay phiên làm việc.']),
);
them(H2('8.3 Vị trí chữ ký'),
  ...hinh('08-ky-so-lam.png', 'Màn làm việc Ký số: Danh sách, trang xem trước có khung chữ ký, chứng thư, hiển thị chữ ký, PIN'),
  P('Trang xem trước cho phép **kéo thả và đổi cỡ khung chữ ký**; có sẵn vị trí **góc dưới phải / trái** và **dưới chữ CHỦ TỊCH**. Chọn trang ký, áp dụng cho **mọi file** hoặc **riêng file đang xem**. Xem trước là gần đúng về phông chữ; vị trí khung là chính xác. Chữ ký hiển thị dùng phông **Times New Roman** của hệ điều hành; thiếu phông thì app báo trước khi chạy và không ký.'),
);
them(H2('8.4 Kiểm tra chữ ký'),
  ...hinh('08-ky-so-kiem-tra.png', 'Tab Kiểm tra chữ ký'),
  P('Chọn file hoặc thư mục PDF; mỗi chữ ký có một thẻ ghi: toàn vẹn nội dung, chứng thư người ký, chuỗi chứng thư tới **Root G1 / G2 Ban Cơ yếu**, dấu thời gian, thu hồi và việc sửa sau khi ký. Lọc theo kết luận; **Xuất báo cáo** ra file PDF. Kiểm tra **không tính lượt**.'),
);
them(H2('8.5 Tin chứng thư gốc Ban Cơ yếu trong Adobe Reader'),
  P('Adobe Reader mặc định chưa tin Root G2 của Ban Cơ yếu nên hiện chữ ký "chưa xác định". Làm một lần cho mỗi máy:'),
);
batDauThaoTac();
them(
  ...buoc('Tải chứng thư **RootCA chuyên dùng Chính phủ G2** từ `ca.gov.vn` (app là một file chạy, không kèm file `.crt`). Đối chiếu **SHA-256 (băm bản DER)** phải bằng `f04ba4b459a7c9a1b971ad9b1cb833e695a80c79aea63b174b66a70edfe2fdb8` (kiểm: `openssl x509 -in <file> -outform DER | shasum -a 256`).'),
  ...buoc('Trong Adobe Reader (Windows: **Edit**; macOS: **Acrobat Reader**) chọn **Preferences › Signatures › Identities & Trusted Certificates › More…**.'),
  ...buoc('Chọn **Trusted Certificates › Import**, chọn file chứng thư vừa tải, bấm **Import**.'),
  ...buoc('Chọn chứng thư vừa nhập › **Edit Trust** › bật **Use this certificate as a trusted root** › **OK**.'),
  ...buoc('Mở lại PDF đã ký; bảng chữ ký báo hợp lệ.', 'Chữ ký hiện dấu tích xanh, có thời điểm đóng dấu thời gian.'),
  ...hop('chuy', ['Chỉ nhập chứng thư khi SHA-256 khớp giá trị trên; không nhập file lấy từ nguồn khác.']),
);

// ===== Chương 9: Scan Canon =====
them(batDauChuong('Scan Canon'));
them(H2('9.1 Tổng quan'),
  P('Quét giấy từ máy **Canon DR-G1130 / DR-G1100** ra **PDF** ngay trong ứng dụng. **Windows** quét qua TWAIN 2.x; **macOS** quét qua SANE. Mở màn đầu, app tự kiểm tra máy và nơi lưu; chỉ bấm **Quét** được khi cả hai đạt, nếu không sẽ hiện lý do. Trang hiện dần khi máy nạp giấy. **Trang trắng không bị bỏ ngầm**: trang chắc chắn trắng được loại, còn trang **Nghi trắng** (ví dụ mặt sau chỉ có số trang) chờ bạn quyết định. Mỗi file PDF xuất ra tính **1 lượt**, dùng chung hạn mức với các chức năng khác.'),
  ...hop('luuy', ['**Windows**: cài trình điều khiển Canon (CaptureOnTouch) và **TWAIN DSM** trước khi dùng. **macOS**: cài `brew install sane-backends` và driver SANE hỗ trợ máy. Chỉ xuất **PDF**; chưa có định dạng ảnh rời.']),
);
batDauThaoTac();
them(H2('9.2 Quét một lô'),
  ...hinh('09-scan-gioi-thieu.png', 'Màn đầu Scan Canon: Máy scan, Tùy chỉnh, Lưu vào; nút Quét ở đầu cột phải'),
  ...hinh('09-scan-lam.png', 'Đang quét: trang hiện dần, thống kê trang / tờ / tốc độ'),
  ...hinh('09-scan-nghi-trang.png', 'Nhóm Nghi trắng: gán nhãn Trắng (B) / Nội dung (C) rồi xác nhận'),
  ...hinh('09-scan-luu.png', 'Hộp Lưu PDF: thư mục, tiền tố tên, chia file, số lượt sẽ dùng'),
  ...buoc('Mở **Scan Canon**, chọn **Máy scan** (bấm **Cập nhật** nếu vừa cắm máy), rồi chỉnh **Tùy chỉnh**: độ phân giải (mặc định 300 dpi), chất lượng JPEG (mặc định 100%), **2 mặt** (bật sẵn nếu máy hỗ trợ), **Màu** hoặc **Đen trắng**. Chọn nơi **Lưu vào** (ổ cứng, MinIO, Amazon S3 hoặc Google Cloud Storage) và bấm **Kiểm tra nơi lưu** để thử trước.'),
  ...buoc('Đặt giấy vào khay nạp, chỉnh thanh dẫn giấy, bấm **Quét**.', 'Các trang hiện dần trong lưới khi máy nạp.'),
  ...buoc('Vào tab **Nghi trắng**: gán nhãn **Giữ** hoặc **Bỏ** cho từng trang rồi xác nhận.', 'Trang chỉ có số trang thường rơi vào nhóm này. Chỉ trang đã xác nhận Bỏ mới bị loại khỏi PDF.'),
  ...buoc('Bấm **Lưu**. Muốn chuyển sang Bóc tách, bật **Sau khi lưu, mở Bóc tách với các file vừa quét** (mặc định tắt, nhớ theo hồ sơ quét).', 'Mỗi lần nạp giấy ra một file PDF trong thư mục đích; file có sẵn không bị ghi đè (tên mới có hậu tố số).'),
  ...hop('chuy', ['**Lô chưa lưu**: đóng app hoặc đổi chức năng khi còn lô chưa lưu thì app hỏi. Lô tạm được giữ trên máy và khôi phục ở lần mở sau; hãy lưu hoặc huỷ lô trước khi giao máy cho người khác.']),
);
them(H2('9.3 Nạp chồng, kẹt giấy'),
  P('Máy báo **nạp chồng** hoặc **kẹt giấy** thì lô tạm dừng và các trang đã quét được giữ lại. Gỡ giấy, đặt lại phần chưa quét rồi quét tiếp; không cần quét lại từ đầu.'),
);
them(H2('9.4 Cấu hình Scan Canon'),
  ...hinh('09-scan-cau-hinh.png', 'Cấu hình › Scan Canon', 520),
  P('**Cấu hình › Scan Canon** gồm các thẻ **Mặc định khi quét** (cùng giá trị các ô Tùy chỉnh ở màn đầu), **Nơi lưu** (một thư mục lưu PDF ở máy, dùng chung với ô Lưu vào ở màn đầu; chọn MinIO / S3 / GCS thì thêm địa chỉ máy chủ, bucket, thư mục con và khoá truy cập, khoá được cất trong Keychain / DPAPI chứ không nằm trong file cấu hình), **Đặt tên và chia file**, **Trang trắng** (hai **ngưỡng**: ngưỡng chắc chắn trắng và ngưỡng nghi trắng) và **Nâng cao**. Ngưỡng mặc định phù hợp giấy A4 thường; nếu quá nhiều trang bị nghi, hoặc trang mờ nhạt bị coi là trắng, hãy thử trên vài tờ thực của bạn rồi chỉnh.'),
  ...hop('tk', ['Chưa kiểm trên máy Canon DR thật ở bản 2.11.0: nếu gặp lỗi nạp giấy, tốc độ hoặc tuỳ chọn máy không khớp, xin gửi kèm mã máy và kiểu máy cho hỗ trợ.']),
);

// ===== Chương 10: Xử lý sự cố =====
them(batDauChuong('Xử lý sự cố'));
them(P('Khi gặp sự cố, tra bảng dưới đây trước khi liên hệ hỗ trợ.'),
  ...bang(['Hiện tượng', 'Nguyên nhân thường gặp', 'Cách xử lý'], [
    ['Không mở được file chạy', 'Hệ điều hành chặn file chưa ký số.', 'Xem mục 1.3 (Run anyway / Open Anyway).'],
    ['Hiện hộp **Liên hệ Sao Mai**', 'Hết lượt chạy hoặc máy bị khoá.', 'Gửi mã máy cho Sao Mai, sau đó bấm **Kiểm tra lại**.'],
    ['Bấm **Tách** không chạy', 'Còn trang Nghi trắng / Nghi xoay chưa duyệt.', 'Duyệt hết 2 nhóm (mục 4.4, 4.5).'],
    ['Trang biến mất khi đang gõ nhãn', 'Bộ gõ tiếng Việt gửi phím Backspace.', 'Bản 2.2.0 đã bỏ qua phím này; nếu lỡ xoá, bấm `Ctrl+Z`.'],
    ['Đếm báo **File lỗi**', 'PDF hỏng hoặc có mật khẩu.', 'Mở thử file bằng trình đọc PDF; xuất lại PDF.'],
    ['Bóc tách báo lỗi 404 (Gemini)', 'Model không có trên dự án / vùng.', 'Chọn model khác trong danh sách (vd `gemini-3.7-flash`).'],
    ['Bóc tách báo lỗi kết nối', 'Sai địa chỉ / khoá API, máy chủ nội bộ tắt, mất mạng.', '**Kiểm tra kết nối** ở Cấu hình; kiểm tra mạng.'],
    ['Không ghi được Google Sheet', 'Chưa chia sẻ Sheet cho service account; sai link / mã bí mật Apps Script.', '**Ghi thử 1 dòng** để xem lỗi chi tiết.'],
    ['Scan Canon không thấy máy quét', 'Chưa cài driver Canon / TWAIN DSM (Windows) hoặc `sane-backends` (macOS), hoặc máy chưa bật.', 'Cài driver, cắm USB, bật máy rồi mở lại màn Scan Canon.'],
    ['Scan Canon dừng giữa lô', 'Nạp chồng hoặc kẹt giấy.', 'Gỡ giấy, đặt lại phần chưa quét rồi quét tiếp (mục 9.3).'],
    ['Xóa ghim còn sót vết', 'Mức xoá thấp, vùng nhỏ hơn vết.', 'Chọn vùng → tăng **Mức xoá** / nới kích thước; xem lại khung Đích.'],
    ['Xóa ghim ăn mất chữ / số trang sát mép', 'Vùng phủ lên chữ.', 'Thu nhỏ vùng hoặc vẽ vùng **Bảo vệ** lên chữ.'],
    ['Nút **Thực hiện (0)** mờ', 'Mọi file đã tick đều đã xử lý đúng cấu hình hiện tại.', 'Dùng **▾ › Chạy lại mọi file đã tick** nếu muốn chạy lại.'],
    ['Hộp **Chưa thực hiện được** (Xóa ghim)', 'File đã Scan hướng còn trang Nghi trắng / Nghi xoay chưa duyệt.', 'Duyệt hết 2 bộ lọc Nghi (mục 7.6) rồi bấm **Thực hiện** lại.'],
    ['Ô **Nhận diện layout** mờ', 'Chưa có mô hình AI.', '**Cấu hình › Xóa ghim › Tải mô hình** (máy không mạng: nút **…** chọn file đã chép sẵn).'],
    ['Sinh mục lục thiếu dữ liệu', 'Biến chưa ghép hoặc sai **Dòng tiêu đề**.', 'Kiểm tra tab Mẫu (biến chưa ghép) và nút ⌄ xem 10 dòng đầu.'],
  ], [2500, 3100, 3426]),
);

// ===== Phụ lục =====
them(batDauChuong('Phụ lục'));
them(H2('A. Tệp và thư mục phần mềm tạo ra'),
  ...bang(['Tệp / thư mục', 'Vị trí', 'Nội dung'], [
    ['`.sohoa-sm.cfg`', 'Thư mục dữ liệu', 'Cấu hình người dùng.'],
    ['`kho_tach.bin`', 'Thư mục dữ liệu', 'Kho phần đã làm của Tách (nhãn, góc xoay, cờ duyệt, kết quả phân tích) theo nội dung từng PDF.'],
    ['`kho_xoa_ghim.bin`', 'Thư mục dữ liệu', 'Vùng chung / riêng và nhật ký Xóa ghim.'],
    ['`viec/<thư mục>-…/`', 'Thư mục dữ liệu', 'Kết quả Bóc tách, log Tách của từng thư mục đầu vào.'],
    ['`gan_day.json`', 'Thư mục dữ liệu', 'Danh sách Làm tiếp gần đây.'],
    ['`<tên>.sohoa-sm.zip`', 'Nơi người dùng chọn (mặc định Tải về)', 'Gói Xuất phiên làm việc.'],
    ['`<thư mục>_dem.txt`, `_dem_chitiet.txt`', 'Cạnh thư mục đếm', 'Kết quả Đếm trang A4.'],
    ['`<gốc>_vanban/`', 'Cạnh thư mục gốc', 'Văn bản đã tách.'],
    ['`<thư mục>_boc_tach.xlsx`', 'Cạnh thư mục nguồn', 'Kết quả Bóc tách dữ liệu.'],
    ['`<nguồn>_xoaghim/`', 'Cạnh thư mục nguồn', 'PDF đã xoá ghim (giữ thư mục con, tên file).'],
  ], [3000, 2400, 3626]),
);
them(H2('B. Thuật ngữ'),
  ...bang(['Thuật ngữ', 'Giải thích'], [
    ['Tờ index', 'Tờ có mã vạch đặt giữa các văn bản khi scan để phân cách.'],
    ['Điểm cắt', 'Trang bắt đầu văn bản mới (Index hoặc Split).'],
    ['Quy A4', 'Số trang quy đổi về khổ A4 theo hệ số.'],
    ['File biên mục', 'Bảng Excel/CSV mô tả văn bản, mỗi văn bản một dòng.'],
    ['Mô hình đọc', 'Mô hình AI nhận ảnh trang và trả về các trường thông tin.'],
    ['ReOCR', 'Đọc lại một file bằng mô hình đang chọn.'],
    ['Mức xoá (Xóa ghim)', '0–100, cao = mạnh. Tới 60: nhận vết nhạy dần (điểm tối hơn màu nền ít cũng thành vết); trên 60: phủ dần phần giấy còn lại trong vùng về màu giấy, 100 = một màu giấy đặc.'],
    ['Mã máy', 'Mã định danh máy dùng để cấp lượt chạy.'],
  ], [2400, 6626]),
);
them(H2('C. Liên hệ hỗ trợ'),
  ...bang(['Kênh', 'Thông tin'], [
    ['Đơn vị', 'Giải pháp số Sao Mai'],
    ['Website', 'saomaiso.com'],
    ['Email', 'hotro@saomaiso.com'],
    ['Điện thoại', '0979 824 615'],
    ['Bản mới', 'github.com/quangtv1/dema4/releases'],
  ], [2400, 6626]),
  ...hop('tk', ['Khi liên hệ, xin gửi kèm **mã máy** (menu **Trợ giúp › Thông tin**), phiên bản phần mềm và ảnh chụp màn hình lỗi.']),
);
them(H2('D. Lịch sử sửa đổi'),
  ...bang(['Phiên bản tài liệu', 'Ngày', 'Phiên bản phần mềm', 'Nội dung'], [
    ['1.0', '02/11/2026', '2.2.0', 'Ban hành lần đầu.'],
    ['1.1', '25/11/2026', '2.3.0', 'Thư mục dữ liệu chung theo người dùng; Làm tiếp trên máy khác (Xuất / Nhập phiên); Trang chủ có Làm tiếp gần đây.'],
    ['1.2', '25/11/2026', '2.4.0', 'Phần đã làm theo nội dung từng PDF: đổi tên / di chuyển / mở thư mục cha-con vẫn thấy lại; Nhập phiên khớp theo nội dung; 1 cửa sổ; Dọn dữ liệu cũ.'],
    ['1.3', '26/11/2026', '2.5.0', 'Chương 7 Xóa ghim; Trang chủ 7 ô / hàng; Xuất / Nhập phiên ở màn Xóa ghim.'],
    ['1.4', '26/11/2026', '2.6.0', 'Chương 7 theo màn Xóa ghim mới: Danh sách lọc / sắp xếp, File đích, chọn nhiều vùng, Nhận diện layout (AI), Cấu hình › Xóa ghim; Cấu hình thành trang toàn cửa sổ (sidebar, cửa sổ thu nhỏ, Dữ liệu ứng dụng); menu Tệp tin.'],
    ['1.5', '28/11/2026', '2.9.0', 'Chương 7: Crop (cắt mép, khung giữ), xoay 90° và nghiêng theo phạm vi trang / Trang chọn, Scan hướng + Nghi trắng / Nghi xoay, hộp Thực hiện.'],
    ['1.6', '30/11/2026', '2.10.0', 'Chương 8 Ký số (ký hàng loạt, vị trí chữ ký, kiểm tra chữ ký) và mục tin chứng thư gốc Ban Cơ yếu trong Adobe Reader.'],
    ['1.7', '30/11/2026', PHIEN_BAN, 'Chương 9 Scan Canon (quét Canon DR ra PDF, duyệt Nghi trắng, lô chưa lưu, nạp chồng / kẹt giấy, cấu hình); Xử lý sự cố thành chương 10.'],
    ['1.8', NGAY, PHIEN_BAN, 'Đổi tên sohoa-sm (Trang chủ, tên file, email xin cấp lượt, dữ liệu tự chép sang thư mục mới); ảnh mới cho Trang chủ, Ký số, Scan Canon và Crop của Xóa ghim.'],
  ], [2000, 1700, 2000, 3326]),
);

// ---- Tài liệu ----
const doc = new Document({
  creator: 'Giải pháp số Sao Mai',
  title: 'Hướng dẫn sử dụng sohoa-sm',
  description: `Hướng dẫn sử dụng sohoa-sm phiên bản ${PHIEN_BAN}`,
  features: { updateFields: true },
  styles: {
    default: { document: { run: { font: FONT, size: 22 } } },
    paragraphStyles: [
      { id: 'Heading1', name: 'Heading 1', basedOn: 'Normal', next: 'Normal', quickFormat: true, run: { size: 34, bold: true, color: MAU.chinh, font: FONT }, paragraph: { keepNext: true, spacing: { before: 120, after: 240 }, outlineLevel: 0, border: { bottom: vien(MAU.chinh) } } },
      { id: 'Heading2', name: 'Heading 2', basedOn: 'Normal', next: 'Normal', quickFormat: true, run: { size: 27, bold: true, color: MAU.chinh, font: FONT }, paragraph: { keepNext: true, keepLines: true, spacing: { before: 280, after: 120 }, outlineLevel: 1 } },
      { id: 'Heading3', name: 'Heading 3', basedOn: 'Normal', next: 'Normal', quickFormat: true, run: { size: 23, bold: true, font: FONT }, paragraph: { keepNext: true, spacing: { before: 200, after: 80 }, outlineLevel: 2 } },
    ],
  },
  numbering: { config: [{ reference: 'cham', levels: [{ level: 0, format: LevelFormat.BULLET, text: '•', alignment: AlignmentType.LEFT, style: { paragraph: { indent: { left: 540, hanging: 280 } } } }] }] },
  sections: [{
    properties: { page: { size: { width: 11906, height: 16838 }, margin: { top: 1440, bottom: 1300, left: 1440, right: 1440 } }, titlePage: true },
    headers: {
      default: new Header({ children: [new Paragraph({ border: { bottom: vien() }, tabStops: [{ type: TabStopType.RIGHT, position: RONG_ND }], children: [new TextRun({ text: 'sohoa-sm — Hướng dẫn sử dụng', size: 17, color: MAU.phu }), new TextRun({ text: `\tPhiên bản ${PHIEN_BAN}`, size: 17, color: MAU.phu })] })] }),
      first: new Header({ children: [new Paragraph({ children: [] })] }),
    },
    footers: {
      default: new Footer({ children: [new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text: '– ', size: 18, color: MAU.phu }), new TextRun({ children: [PageNumber.CURRENT], size: 18, color: MAU.phu }), new TextRun({ text: ' –', size: 18, color: MAU.phu })] })] }),
      first: new Footer({ children: [new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ text: '© Giải pháp số Sao Mai', size: 18, color: MAU.phu })] })] }),
    },
    children: nd.filter((x) => typeof x !== 'function'),
  }],
});

const ra = path.join(GOC, 'huong-dan-su-dung-sohoa-sm.docx');
Packer.toBuffer(doc).then((b) => { fs.writeFileSync(ra, b); console.log('Đã tạo', ra, `${(b.length / 1048576).toFixed(1)} MB`); });
