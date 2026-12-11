// Danh mục model gợi ý cho Bóc tách: tab `4_danh_muc_model` (Nhà cung cấp | Model | Ghi chú), quản trị sửa tay khi nhà
// cung cấp ra model mới hoặc ngừng model cũ — mọi máy nhận ở lần Kiểm tra kết nối kế tiếp, không phải phát hành app.
// App vẫn tự thử từng model (Vertex express không có API liệt kê) và bỏ model máy chủ báo không còn.
// Đi đường riêng trong `doPost`: không cần mã máy, không lấy khoá trạm, chỉ đọc Sheet (có bộ nhớ đệm 10 phút).

var DMM = {
  TAB: '4_danh_muc_model',
  TIEU_DE: ['Nhà cung cấp', 'Model', 'Ghi chú'],
  // Mã nhà cung cấp như app: gemini, chat_gpt, claude, open_router, noi_bo. Thứ tự dòng = thứ tự ưu tiên (dòng đầu là
  // model app tự chọn khi model đang dùng không còn).
  MAC_DINH: [
    ['gemini', 'gemini-3.7-flash', 'Mặc định: nhanh, đủ trường'],
    ['gemini', 'gemini-3.5-flash', ''],
    ['gemini', 'gemini-2.5-flash', ''],
    ['gemini', 'gemini-3.6-flash', ''],
    ['gemini', 'gemini-3.8-flash', ''],
    ['gemini', 'gemini-4-argon', ''],
    ['gemini', 'gemini-3.5-flash-lite', 'Bản lite: rẻ hơn'],
    ['gemini', 'gemini-3.1-flash-lite', 'Bản lite: rẻ hơn'],
    ['gemini', 'gemini-2.5-flash-lite', 'Có thể đã ngừng với project mới (404): app tự bỏ nếu không gọi được']
  ],
  DEM: 'dmm_v1',
  GIAY_DEM: 600
};

/** Hành động `danh_muc_model`: { ok, model: { <mã nhà cung cấp>: [model…] } }. Chưa có tab → danh mục trống. */
function dmmXuLy() {
  var dem = CacheService.getScriptCache();
  var co = dem.get(DMM.DEM);
  if (co) return JSON.parse(co);
  // Lần gọi đầu sau khi triển khai: tự tạo tab với các model mặc định
  var sh = SpreadsheetApp.getActiveSpreadsheet().getSheetByName(DMM.TAB) || dmmCaiDat();
  var kq = { ok: true, model: dmmDoc(sh.getDataRange().getDisplayValues().slice(1)) };
  dem.put(DMM.DEM, JSON.stringify(kq), DMM.GIAY_DEM);
  return kq;
}

/** Hàm thuần: các dòng [nhà cung cấp, model, …] → { mã: [model…] } (bỏ dòng trống, bỏ trùng, giữ thứ tự). */
function dmmDoc(dong) {
  var kq = {};
  dong.forEach(function (d) {
    var n = String(d[0] || '').trim().toLowerCase(), m = String(d[1] || '').trim();
    if (!n || !m) return;
    kq[n] = kq[n] || [];
    if (kq[n].indexOf(m) < 0) kq[n].push(m);
  });
  return kq;
}

/** Tạo tab danh mục với các model mặc định (tự chạy ở lần gọi đầu; đã có tab thì giữ nguyên). Trả về tab. */
function dmmCaiDat() {
  var ss = SpreadsheetApp.getActiveSpreadsheet();
  if (ss.getSheetByName(DMM.TAB)) return ss.getSheetByName(DMM.TAB);
  var sh = ss.insertSheet(DMM.TAB);
  sh.getRange(1, 1, 1, DMM.TIEU_DE.length).setValues([DMM.TIEU_DE]).setFontWeight('bold');
  sh.getRange(2, 1, DMM.MAC_DINH.length, 3).setValues(DMM.MAC_DINH);
  sh.setFrozenRows(1);
  sh.getRange(1, 1).setNote('Mã nhà cung cấp: gemini, chat_gpt, claude, open_router, noi_bo. Dòng trên ưu tiên hơn. Sửa xong, các máy nhận sau tối đa 10 phút.');
  CacheService.getScriptCache().remove(DMM.DEM);
  return sh;
}
