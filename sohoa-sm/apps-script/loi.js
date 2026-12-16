// Logic trạm license dema4 — hàm thuần, không gọi SpreadsheetApp / UrlFetchApp trực tiếp, để chạy được cả trong
// Apps Script (license.gs nối với Sheet thật) và Node (test/loi.test.js). Mọi chữ do máy khách gửi đều không đáng tin:
// kiểm mẫu, bỏ ký tự điều khiển (tin Telegram không bị chèn dòng giả), cắt độ dài, ghi ô dạng chữ thuần.

var MAU_MA_MAY = /^SM-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}$/;
var MAU_MA_LAN = /^[0-9a-f]{32}$/;
var MAU_PHIEN_BAN = /^\d{1,3}\.\d{1,3}\.\d{1,3}$/;
var TOI_DA_LAN_MOI_LOI_GOI = 3;
var GIOI_HAN_DANG_KY_MOI_GIO = 30;
var GIOI_HAN_LOI_GOI_MOI_PHUT = 120;
var TOI_DA_HANG_DOI = 2000;
var HAN_MAC_DINH = 10; // tổng lượt dùng thử (chung mọi chức năng) khi ô Hạn mức trống
// Cột tab license (1-based). Một hạn mức + một số đã dùng chung cho Đếm / Tách / Sinh mục lục
// Đây là thứ tự LOGIC (mảng dòng trong loi.js); vị trí thật trên Sheet dò theo tiêu đề (viTriCot), Sao Mai đổi chỗ cột
// thoải mái. Cột thêm sau (Model máy) đứng cuối để bảng cũ không phải chuyển.
var COT = { MA: 1, TEN: 2, MAC: 3, IP_NB: 4, IP_PUB: 5, PHIEN_BAN: 6, NGAY_DK: 7, LAN_CUOI: 8, DUNG: 9, HAN: 10, TRANG_THAI: 11, DON_VI: 12, GHI_CHU: 13, MA_LAN: 14, MODEL: 15 };
var SO_COT_MAY = 15;
// Tiêu đề từng cột logic (chỉ số = COT - 1) + tên cũ / tên khác vẫn nhận ra
var TIEU_DE_MAY = ['Mã máy', 'Tên máy', 'MAC', 'IP nội bộ', 'IP public', 'Phiên bản', 'Ngày đăng ký', 'Lần dùng cuối', 'Đã dùng', 'Hạn mức', 'Trạng thái', 'Đơn vị', 'Ghi chú', 'Mã lần gần đây', 'Model máy'];
var TEN_KHAC_MAY = { 1: ['ID', 'Mã'], 2: ['Tên PC'], 3: ['Địa chỉ MAC'], 15: ['Model', 'Cấu hình máy'] };
// Số mã lần gần nhất giữ trong dòng máy để chống trùng (app gửi lại tối đa vài lần chưa được xác nhận)
var GIU_MA_LAN = 20;
/** Tin "máy bị chặn vì hết lượt": tối đa mỗi máy mỗi giờ. */
var GIOI_HAN_TIN_HET_LUOT_MOI_GIO = 3;
var TEN_CN = { dem: 'Đếm', tach: 'Tách', muc_luc: 'Mục lục', boc_tach: 'Bóc tách', xoa_ghim: 'Xóa ghim', ky_so: 'Ký số', scan_canon: 'Scan Canon' };
// Sao lưu kết quả Bóc tách (dữ liệu để nâng chất lượng bóc / đánh nhãn): giới hạn kích thước, số lần mỗi máy
var SAO_LUU = { DONG: 5000, COT: 60, O: 5000, MOI_GIO: 120 };

/** Bỏ ký tự điều khiển, cắt `toiDa` ký tự. */
function sachChu(s, toiDa) {
  return String(s == null ? '' : s).replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, toiDa);
}

/** Ô chữ thuần trên Sheet: chuỗi bắt đầu bằng = + - @ thêm dấu nháy để Sheet không hiểu là công thức. */
function oChu(s) {
  s = String(s);
  return /^[=+\-@]/.test(s) ? "'" + s : s;
}

function ipHopLe(s) {
  s = String(s == null ? '' : s).trim();
  return s.length > 0 && s.length <= 45 && /^[0-9a-fA-F:.]+$/.test(s) ? s : '?';
}

function soKhongAm(x) {
  var n = Number(x);
  return isFinite(n) && n >= 0 ? n : 0;
}

/** Thông tin máy đã làm sạch. */
function sachMay(m) {
  m = m || {};
  return {
    ten: oChu(sachChu(m.ten, 100)),
    mac: oChu(sachChu(m.mac, 40)),
    ip_noi_bo: ipHopLe(m.ip_noi_bo),
    ip_public: ipHopLe(m.ip_public),
    phien_ban: MAU_PHIEN_BAN.test(String(m.phien_ban)) ? String(m.phien_ban) : '?',
    // `Model (SN, CPU, RAM, GPU)` app đọc từ hệ điều hành; app cũ không gửi → rỗng (tin bỏ dòng Model)
    model: oChu(sachChu(m.model, 300)),
    don_vi: '',
  };
}

/** Chuẩn hoá tiêu đề để so: NFC, bỏ khoảng trắng thừa, chữ thường. */
function chuanTieuDe(s) {
  return String(s == null ? '' : s).normalize('NFC').replace(/\s+/g, ' ').trim().toLowerCase();
}

/**
 * Hàng tiêu đề tab license (giá trị hiển thị, trái → phải) → { cot: {COT logic: cột Sheet 1-based}, thieu: [COT logic] }.
 * Mỗi tiêu đề chỉ gán 1 cột: tiêu đề lặp thì lấy cột đầu tiên (không ghi 2 nơi); một cột Sheet không gán cho 2 cột logic.
 * Cột lạ (●, cột Sao Mai tự thêm) bỏ qua — trạm không bao giờ ghi vào.
 */
function viTriCot(hang) {
  var cot = {}, dung = {}, thieu = [];
  for (var k = 1; k <= SO_COT_MAY; k++) {
    var ten = [TIEU_DE_MAY[k - 1]].concat(TEN_KHAC_MAY[k] || []).map(chuanTieuDe);
    for (var i = 0; i < hang.length; i++) {
      if (!dung[i] && ten.indexOf(chuanTieuDe(hang[i])) >= 0) { cot[k] = i + 1; dung[i] = true; break; }
    }
    if (!cot[k]) thieu.push(k);
  }
  return { cot: cot, thieu: thieu };
}

/**
 * Tiêu đề cột Mã máy bị đổi tên lạ: tìm cột (chưa gán) có giá trị dạng mã máy `SM-xxxx-xxxx-xxxx` ở các dòng dữ liệu.
 * Không thấy → 0. Tránh việc thêm cột Mã máy mới rồi coi mọi máy cũ là máy mới (tạo dòng trùng).
 */
function cotMaTheoDuLieu(dong, daDung) {
  var dem = {};
  dong.forEach(function (r) {
    r.forEach(function (o, i) { if (/^SM-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}$/.test(String(o).trim())) dem[i] = (dem[i] || 0) + 1; });
  });
  var tot = 0, n = 0;
  Object.keys(dem).forEach(function (i) { if (!daDung[Number(i) + 1] && dem[i] > n) { n = dem[i]; tot = Number(i) + 1; } });
  return tot;
}

/** Ô Trạng thái (do Sao Mai chọn) → mã ASCII; giá trị lạ → khoa (không vô tình mở khoá). */
function maTrangThai(o) {
  var s = String(o == null ? '' : o).normalize('NFC').trim();
  if (s === '' || s === 'Dùng thử') return 'dung_thu';
  if (s === 'Đã cấp') return 'da_cap';
  return 'khoa';
}

/** Ô hạn mức: trống → HAN_MAC_DINH; không phải số → 0. */
function hanMuc(o) {
  if (o === '' || o == null) return HAN_MAC_DINH;
  var n = Number(o);
  return isFinite(n) && n >= 0 ? Math.floor(n) : 0;
}

function thoiDiem(d) {
  var p = function (n) { return (n < 10 ? '0' : '') + n; };
  var t = new Date(d.getTime() + 7 * 3600 * 1000); // giờ Việt Nam, không phụ thuộc múi giờ máy chạy
  return t.getUTCFullYear() + '-' + p(t.getUTCMonth() + 1) + '-' + p(t.getUTCDate()) + ' ' + p(t.getUTCHours()) + ':' + p(t.getUTCMinutes()) + ':' + p(t.getUTCSeconds());
}

/** Lúc app chạy xong (xong_ms, ms epoch app gửi) → Date; thiếu / ngoài khoảng [7 ngày trước, 10 phút sau] lúc nhận
 *  (đồng hồ máy sai) thì dùng lúc trạm nhận. App gửi thống kê ở luồng nền, có thể muộn sau lúc chạy xong. */
function lucXong(xongMs, bayGio) {
  var n = Number(xongMs), g = bayGio.getTime();
  return isFinite(n) && n >= g - 7 * 86400 * 1000 && n <= g + 10 * 60 * 1000 ? new Date(n) : bayGio;
}

function thoiDiemTin(d) {
  var s = thoiDiem(d); // yyyy-mm-dd hh:mm:ss → hh:mm:ss · dd.mm.yyyy
  return s.slice(11) + ' · ' + s.slice(8, 10) + '.' + s.slice(5, 7) + '.' + s.slice(0, 4);
}

function maNgauNhien() {
  var s = '';
  for (var i = 0; i < 32; i++) s += Math.floor(Math.random() * 16).toString(16);
  return s;
}

/** Trạng thái license của 1 dòng: tổng hạn mức + tổng đã dùng (mọi chức năng). */
function trangThaiDong(d) {
  return { trang_thai: maTrangThai(d[COT.TRANG_THAI - 1]), han: hanMuc(d[COT.HAN - 1]), da_dung: soKhongAm(d[COT.DUNG - 1]) };
}

/**
 * Dữ liệu ký gửi app: `han` / `da_dung` (tổng) + khoá cũ theo từng chức năng gán CÙNG số tổng — app bản cũ
 * (đọc han_dem / da_dung_tach…) cũng chặn theo tổng mà không cần cập nhật.
 */
function duLieuKy(maMay, nonce, tt, daGhi) {
  var du = { ma_may: maMay, nonce: nonce, trang_thai: tt.trang_thai, da_ghi: daGhi, han: tt.han, da_dung: tt.da_dung };
  Object.keys(TEN_CN).forEach(function (cn) { du['han_' + cn] = tt.han; du['da_dung_' + cn] = tt.da_dung; });
  return du;
}

/** Tiêu đề cột J (Đã dùng Tách) của bảng cũ — có nghĩa là bảng còn theo từng chức năng, cần chuyển. */
var TIEU_DE_COT_J_CU = 'Đã dùng Tách';

/**
 * Dòng bảng cũ (18 cột: I/J/Q đã dùng Đếm/Tách/Mục lục, K/L/R hạn mức, M trạng thái, N đơn vị, O ghi chú, P mã lần)
 * → dòng bảng mới 14 cột: Đã dùng = tổng 3 chức năng, Hạn mức = tổng 3 hạn mức cũ (ô trống tính HAN_MAC_DINH).
 */
function chuyenDongCu(r) {
  var o = function (i) { return r[i] == null ? '' : r[i]; };
  var dung = soKhongAm(o(8)) + soKhongAm(o(9)) + soKhongAm(o(16));
  var han = hanMuc(o(10)) + hanMuc(o(11)) + hanMuc(o(17));
  return [o(0), o(1), o(2), o(3), o(4), o(5), o(6), o(7), dung, han, o(12), o(13), o(14), o(15), ''];
}

/**
 * Xử lý 1 lời gọi. `kho`: timMay, themMay, capNhatMay, daCoMaLan, themNhatKy, choPhep, soTinCho, xepTin, themNguong.
 * Trả { ok:true, du_lieu } (license: du_lieu sẽ được ký ở license.gs) hoặc { ok:false, loi }.
 */
function xuLy(yc, kho, bayGio) {
  yc = yc || {};
  var hd = yc.hanh_dong;
  // Cảnh báo mô hình đọc nội bộ (script theo dõi trên máy chủ mô hình): không đụng bảng license, chỉ xếp tin Telegram
  if (hd === 'canh_bao_mo_hinh') return canhBaoMoHinh(yc, kho, bayGio);
  if (['kiem_tra', 'ghi_lan', 'thong_ke_dem', 'thong_ke_tach', 'thong_ke_muc_luc', 'thong_ke_boc_tach', 'thong_ke_lo_boc_tach', 'thong_ke_xoa_ghim', 'thong_ke_ky_so', 'thong_ke_het_luot', 'sao_luu_boc_tach'].indexOf(hd) < 0) return { ok: false, loi: 'hanh_dong' };
  if (!MAU_MA_MAY.test(String(yc.ma_may))) return { ok: false, loi: 'ma_may' };
  // Sao lưu không đụng bảng license (license.gs gọi ngoài khoá trạm): chỉ kiểm dữ liệu rồi giao cho kho ghi file
  if (hd === 'sao_luu_boc_tach') return saoLuu(yc, kho, bayGio);
  var nonce = sachChu(yc.nonce, 64);
  if (!kho.choPhep('goi', GIOI_HAN_LOI_GOI_MOI_PHUT, 60)) return { ok: false, loi: 'ban' };
  var may = sachMay(yc.may);
  var luc = thoiDiem(bayGio);

  if (hd.indexOf('thong_ke_') === 0) return thongKe(hd, yc, may, kho, bayGio);

  var lan = [];
  if (hd === 'ghi_lan') {
    if (!Array.isArray(yc.lan) || yc.lan.length === 0 || yc.lan.length > TOI_DA_LAN_MOI_LOI_GOI) return { ok: false, loi: 'lan' };
    for (var i = 0; i < yc.lan.length; i++) {
      var l = yc.lan[i] || {};
      if (!MAU_MA_LAN.test(String(l.ma_lan)) || !Object.prototype.hasOwnProperty.call(TEN_CN, l.cn)) return { ok: false, loi: 'lan' };
      lan.push({ ma_lan: l.ma_lan, cn: l.cn, nguon: l.nguon === 'bu_offline' ? 'bu_offline' : 'online' });
    }
  }

  var tim = kho.timMay(yc.ma_may);
  if (!tim) {
    if (!kho.choPhep('dang_ky', GIOI_HAN_DANG_KY_MOI_GIO, 3600)) return { ok: false, loi: 'ban' };
    kho.themMay([yc.ma_may, may.ten, may.mac, may.ip_noi_bo, may.ip_public, may.phien_ban, luc, luc, 0, '', 'Dùng thử', '', '', '', may.model]);
    tim = kho.timMay(yc.ma_may);
    xepThongBao(kho, tinMayMoi(yc.ma_may, may, thoiDiemTin(bayGio)));
  }
  var d = tim.giaTri;
  may.don_vi = sachChu(d[COT.DON_VI - 1], 100);
  var cot = {};
  cot[COT.IP_NB] = may.ip_noi_bo;
  cot[COT.IP_PUB] = may.ip_public;
  cot[COT.PHIEN_BAN] = may.phien_ban;
  cot[COT.LAN_CUOI] = luc;
  if (may.model) cot[COT.MODEL] = may.model;

  var daGhi = [];
  var truoc = soKhongAm(d[COT.DUNG - 1]), dung = truoc, cnCuoi = null;
  // Chống trùng: mã lần đã ghi nằm ở cột ẩn "Mã lần gần đây" của chính dòng máy
  var daCo = String(d[COT.MA_LAN - 1] || '').split(',').filter(Boolean);
  lan.forEach(function (l) {
    daGhi.push(l.ma_lan);
    if (daCo.indexOf(l.ma_lan) >= 0) return;
    dung++; // mỗi lần dùng bất kỳ chức năng nào = 1 lượt
    cnCuoi = l.cn;
    daCo.push(l.ma_lan);
  });
  if (dung !== truoc) {
    cot[COT.DUNG] = dung;
    cot[COT.MA_LAN] = daCo.slice(-GIU_MA_LAN).join(',');
  }
  kho.capNhatMay(tim.hang, cot);
  d[COT.DUNG - 1] = dung;

  var tt = trangThaiDong(d);
  // Lần chạy này làm chạm hạn mức → báo 1 lần (gửi lại / kiểm tra lại không báo thêm)
  if (truoc < tt.han && dung >= tt.han) xepThongBao(kho, tinHetLuot(yc.ma_may, may, cnCuoi, dung, tt.han, tt.trang_thai, thoiDiemTin(bayGio)));
  return { ok: true, du_lieu: duLieuKy(yc.ma_may, nonce, tt, daGhi) };
}

function thongKe(hd, yc, may, kho, bayGio) {
  if (kho.soTinCho() >= TOI_DA_HANG_DOI) return { ok: false, loi: 'hang_doi_day' };
  // Popup bị chặn có thể mở lại liên tục: mỗi máy tối đa vài tin / giờ, quá thì bỏ qua êm (app không cần thử lại)
  if (hd === 'thong_ke_het_luot' && !kho.choPhep('het_luot_' + yc.ma_may, GIOI_HAN_TIN_HET_LUOT_MOI_GIO, 3600)) return { ok: true };
  var sl = yc.so_lieu || {};
  var ng = yc.nguong;
  // (đã dùng / hạn mức) cho tiêu đề: app ghi lượt lên trạm trước rồi mới gửi thống kê, nên số đã gồm lần này
  var tim = kho.timMay(yc.ma_may), luot = null;
  if (tim) {
    may.don_vi = sachChu(tim.giaTri[COT.DON_VI - 1], 100);
    var tt = trangThaiDong(tim.giaTri);
    luot = { da_dung: tt.da_dung, han: tt.han };
  }
  var xong = lucXong(yc.xong_ms, bayGio);
  var luc = thoiDiemTin(xong);
  var tin = hd === 'thong_ke_dem' ? tinDem(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_muc_luc' ? tinMucLuc(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_boc_tach' ? tinBocTach(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_lo_boc_tach' ? tinLoBocTach(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_xoa_ghim' ? tinXoaGhim(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_ky_so' ? tinKySo(yc.ma_may, may, sl, luc, luot)
    : hd === 'thong_ke_het_luot' ? tinBiChan(yc.ma_may, may, sl, luc, luot, tim ? trangThaiDong(tim.giaTri).trang_thai : '')
    : tinTach(yc.ma_may, may, sl, ng, luc, luot);
  var hang = { ma: maNgauNhien(), luc: 0, trang_thai: 'cho', so_lan_thu: 0, noi_dung: tin, ten_csv: '', csv: '' };
  if (hd === 'thong_ke_tach' && ng) {
    var csv = String(ng.csv || '');
    if (csv.length > 0 && csv.length <= 20000) {
      hang.csv = csv;
      hang.ten_csv = sachChu(ng.ten_csv, 120).replace(/[^\w.\-]/g, '_') || 'nguong.csv';
    }
    if (Array.isArray(ng.dong) && ng.dong.length <= 40) {
      var dong = ng.dong.map(function (o) { return typeof o === 'number' ? o : oChu(sachChu(o, 4000)); });
      // Ô thời điểm = lúc app chạy xong (đã kiểm khoảng); máy, MAC, IP lấy theo lời gọi — không tin giá trị app gửi
      dong[0] = thoiDiem(xong); dong[1] = may.ten; dong[2] = may.mac; dong[3] = may.ip_noi_bo; dong[4] = may.ip_public;
      var tieuDe = (Array.isArray(ng.tieu_de) ? ng.tieu_de : []).slice(0, 40).map(function (o) { return oChu(sachChu(o, 100)); });
      var moTa = (Array.isArray(ng.mo_ta) ? ng.mo_ta : []).slice(0, 60).map(function (r) { return (Array.isArray(r) ? r : []).slice(0, 3).map(function (o) { return oChu(sachChu(o, 500)); }); });
      kho.themNguong(tieuDe, moTa, dong);
    }
  }
  kho.xepTin(hang);
  return { ok: true };
}

/**
 * Sao lưu bảng kết quả Bóc tách của 1 thư mục nguồn: mỗi máy 1 thư mục (mã máy), mỗi thư mục nguồn 1 file — ghi lại
 * cả file mỗi lần (bản cuối cùng, gồm cả sửa tay). `kho.saoLuu(maMay, tenFile, tieuDe, dong, thongTin)`.
 */
function saoLuu(yc, kho, bayGio) {
  var sl = yc.sao_luu || {};
  if (!Array.isArray(sl.tieu_de) || !Array.isArray(sl.dong) || sl.tieu_de.length === 0 || sl.tieu_de.length > SAO_LUU.COT || sl.dong.length > SAO_LUU.DONG) return { ok: false, loi: 'sao_luu' };
  if (!kho.choPhep('sao_luu_' + yc.ma_may, SAO_LUU.MOI_GIO, 3600)) return { ok: false, loi: 'ban' };
  var n = sl.tieu_de.length;
  var o = function (x) { return oChu(sachChu(x == null ? '' : x, SAO_LUU.O)); };
  var tieuDe = sl.tieu_de.map(o);
  var dong = sl.dong.map(function (r) {
    var d = (Array.isArray(r) ? r : []).slice(0, n).map(o);
    while (d.length < n) d.push('');
    return d;
  });
  var thuMuc = sachChu(sl.thu_muc, 500);
  var may = sachMay(yc.may);
  var so = sl.so_lieu || {};
  var n = function (x) { return soNguyen(x); };
  // Cùng các ô với tin Telegram Bóc tách: thông tin máy + số liệu lượt chạy (bản cuối, gồm sửa tay)
  var thongTin = [
    ['Mã máy', yc.ma_may], ['Tên PC', may.ten], ['Địa chỉ MAC', may.mac], ['IP nội bộ', may.ip_noi_bo], ['IP public', may.ip_public],
    ['Phiên bản', may.phien_ban], ['Thư mục nguồn', thuMuc], ['Loại tài liệu', sachChu(sl.loai, 200)], ['Mô hình đọc', sachChu(sl.mo_hinh, 200)],
    ['Văn bản', n(so.ok) + '/' + n(so.van_ban != null ? so.van_ban : dong.length) + ' file · lỗi ' + n(so.loi)],
    ['Trang đã đọc', n(so.trang)], ['Trường', n(so.truong_co) + '/' + n(so.truong_tong)],
    ['Thời gian chạy', phutGiay(so.thoi_gian_ms)], ['Cập nhật', thoiDiem(bayGio)],
  ].map(function (r) { return [r[0], o(r[1])]; });
  kho.saoLuu(yc.ma_may, tenFileSaoLuu(thuMuc), tieuDe, dong, thongTin);
  return { ok: true };
}

/** "<tên thư mục>_<băm 8 hex đường dẫn>": 2 thư mục trùng tên ở 2 nơi trên cùng máy không ghi đè nhau. */
function tenFileSaoLuu(thuMuc) {
  var p = String(thuMuc).replace(/[\\/]+$/, '');
  var ten = (p.split(/[\\/]/).pop() || 'thu_muc').replace(/[^\w\u00C0-\u1EF9 .\-]/g, '_').slice(0, 80);
  var h = 0x811c9dc5; // FNV-1a 32 bit
  for (var i = 0; i < p.length; i++) { h ^= p.charCodeAt(i); h = Math.imul(h, 0x01000193) >>> 0; }
  return ten + '_' + ('0000000' + h.toString(16)).slice(-8);
}

// ---- Cảnh báo mô hình đọc nội bộ ----

/** Tối đa tin cảnh báo mô hình mỗi phút (script theo dõi gửi 1 tin/phút khi hỏng). */
var GIOI_HAN_CANH_BAO_MOI_PHUT = 3;

/**
 * `canh_bao_mo_hinh`: script theo dõi trên máy chủ mô hình (vintern-suc-khoe.sh) báo hỏng / chạy lại. Trạm tự soạn tin
 * từ các trường đã làm sạch (không nhận nguyên văn tin), giới hạn số tin mỗi phút, rồi xếp vào hàng đợi Telegram.
 * yc: { loai: 'hong' | 'chay_lai', may, mo_hinh, dich_vu, http, phut, viec, gpu, nhat_ky }.
 */
function canhBaoMoHinh(yc, kho, bayGio) {
  var loai = yc.loai === 'chay_lai' ? 'chay_lai' : yc.loai === 'hong' ? 'hong' : '';
  if (!loai) return { ok: false, loi: 'loai' };
  if (!kho.choPhep('canh_bao_mo_hinh', GIOI_HAN_CANH_BAO_MOI_PHUT, 60)) return { ok: false, loi: 'ban' };
  var c = function (k, n) { return sachChu(yc[k], n) || '?'; };
  var phut = soKhongAm(yc.phut);
  var dong = [
    'Máy chủ: ' + c('may', 80),
    'Mô hình: ' + c('mo_hinh', 80),
  ];
  if (loai === 'hong') {
    dong.push('Service: ' + c('dich_vu', 30) + ' · HTTP: ' + c('http', 5));
    dong.push('Đã hỏng: ' + phut + ' phút');
    dong.push(c('viec', 120));
    dong.push('GPU: ' + c('gpu', 60));
    // Nhật ký: nhiều dòng, mỗi dòng làm sạch riêng
    var nk = String(yc.nhat_ky == null ? '' : yc.nhat_ky).split('\n').slice(-5).map(function (d) { return sachChu(d, 160); }).filter(Boolean);
    if (nk.length) dong.push('Nhật ký gần nhất:\n' + nk.join('\n'));
  } else {
    dong.push('Thời gian hỏng: khoảng ' + phut + ' phút');
  }
  dong.push('Lúc: ' + thoiDiemTin(bayGio));
  xepThongBao(kho, (loai === 'hong' ? '🔴 MÔ HÌNH ĐỌC KHÔNG CHẠY' : '✅ MÔ HÌNH ĐỌC ĐÃ CHẠY LẠI') + '\n\n' + dong.join('\n'));
  return { ok: true };
}

// ---- Thông báo sự kiện license (máy mới, hết lượt) ----

/** Xếp 1 tin chữ vào hàng đợi; hàng đợi đầy thì bỏ (không làm hỏng lời gọi license). */
function xepThongBao(kho, noiDung) {
  if (kho.soTinCho() >= TOI_DA_HANG_DOI) return;
  kho.xepTin({ ma: maNgauNhien(), luc: 0, trang_thai: 'cho', so_lan_thu: 0, noi_dung: noiDung, ten_csv: '', csv: '' });
}

// ---- Soạn tin Telegram: chữ thường (không HTML), 2 phần gạch đầu dòng — máy tính / chức năng ----

var GACH = '----------------------------------';

/**
 * Khung chung: tiêu đề, thời điểm trong ngoặc ngay dưới, gạch, phần máy tính (lấy theo lời gọi; đơn vị theo cột Đơn vị
 * của dòng máy), gạch, phần chi tiết; `dongCuoi` (thời gian chạy / chờ) luôn là dòng cuối tin.
 */
function soanTin(tieuDe, maMay, may, dongChucNang, dongThoiDiem, dongCuoi) {
  var m = tachModel(may.model);
  return tieuDe + (dongThoiDiem ? '\n' + dongThoiDiem : '') + '\n' +
    GACH + '\n' +
    'Thông tin máy tính\n' +
    '- Mã máy: ' + maMay + '\n' +
    '- Tên máy: ' + may.ten + (may.don_vi ? ' (' + may.don_vi + ')' : '') + '\n' +
    (m.model ? '- Model: ' + m.model + '\n' : '') +
    (m.chiTiet ? '- Chi tiết: ' + m.chiTiet + '\n' : '') +
    '- Địa chỉ MAC: ' + may.mac + '\n' +
    '- IP nội bộ: ' + may.ip_noi_bo + ' (' + may.ip_public + ')\n' +
    '- Phiên bản: ' + may.phien_ban + '\n' +
    GACH + '\n' +
    'Thông tin chi tiết:\n' +
    dongChucNang.concat(dongCuoi ? [dongCuoi] : []).map(function (d) { return '- ' + d; }).join('\n');
}

/** App gửi `Model (SN: …, CPU: …, RAM: …, GPU: …)` → tách tên model và phần cấu hình trong cặp ngoặc cuối. */
function tachModel(s) {
  s = String(s || '').trim();
  if (s.slice(-1) !== ')') return { model: s, chiTiet: '' };
  for (var i = s.length - 1, sau = 0; i >= 0; i--) {
    if (s[i] === ')') sau++;
    else if (s[i] === '(' && --sau === 0) return { model: s.slice(0, i).trim(), chiTiet: s.slice(i + 1, -1).trim() };
  }
  return { model: s, chiTiet: '' };
}

/** Dòng dưới tiêu đề tin chạy chức năng. */
function chayLuc(luc) { return '(Lúc ' + luc + ')'; }
/** Dòng cuối tin chạy chức năng. */
function thoiGianChay(sl) { return 'Thời gian chạy: ' + phutGiay(sl.thoi_gian_ms); }

function tinMayMoi(maMay, may, luc) {
  return soanTin('🆕 MÁY MỚI ĐĂNG KÝ', maMay, may, [
    'Dùng thử: ' + HAN_MAC_DINH + ' lần (dùng chung Đếm · Tách · Sinh mục lục · Bóc tách)',
  ], chayLuc(luc));
}

/** `cn`: chức năng của lần chạy làm chạm hạn mức (hạn mức dùng chung mọi chức năng). */
function tinHetLuot(maMay, may, cn, daDung, han, trangThai, luc) {
  var tenTT = { dung_thu: 'Dùng thử', da_cap: 'Đã cấp', khoa: 'Khoá' }[trangThai] || trangThai;
  return soanTin('⛔ HẾT LƯỢT', maMay, may, [
    'Lần cuối: ' + (TEN_CN[cn] || '?'),
    'Đã dùng: ' + daDung + '/' + han,
    'Trạng thái: ' + tenTT,
    'Cấp thêm: tab 1_license → sửa Hạn mức (tổng mới) + Trạng thái Đã cấp',
  ], chayLuc(luc));
}

/** Máy bị chặn (popup Liên hệ Sao Mai mở) khi bấm chạy `sl.cn` mà đã hết lượt; `sl.offline`: app chưa kết nối được trạm. */
function tinBiChan(maMay, may, sl, luc, luot, trangThai) {
  var tenTT = { dung_thu: 'Dùng thử', da_cap: 'Đã cấp', khoa: 'Khoá' }[trangThai] || '—';
  return soanTin(kemLuot('🚫 HẾT LƯỢT — MÁY BỊ CHẶN', luot), maMay, may, [
    'Chức năng muốn chạy: ' + (TEN_CN[sl.cn] || '?'),
    'Đã dùng: ' + (luot ? luot.da_dung + '/' + luot.han : '?'),
    'Trạng thái: ' + tenTT,
    'Lý do chặn: ' + (sl.offline === true ? 'hết lượt dùng offline (chưa kết nối được máy chủ)' : 'hết lượt'),
    'Cấp thêm: tab 1_license → sửa Hạn mức (tổng mới) + Trạng thái Đã cấp',
  ], chayLuc(luc));
}

function soNguyen(n) {
  var s = String(Math.floor(soKhongAm(n)));
  return s.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}
function soThuc(x) {
  var s = soKhongAm(x).toFixed(2).split('.');
  var tp = s[1].replace(/0+$/, '');
  return soNguyen(Number(s[0])) + (tp ? ',' + tp : '');
}
/** Byte → "12,3 MB" (đơn vị 1024). */
function dungLuong(b) {
  var n = soKhongAm(b), dv = ['B', 'KB', 'MB', 'GB', 'TB'], i = 0;
  while (n >= 1024 && i < dv.length - 1) { n /= 1024; i++; }
  return (i === 0 ? soNguyen(n) : soThuc(n)) + ' ' + dv[i];
}
function phutGiay(ms) {
  var giay = soKhongAm(ms) / 1000;
  var phut = Math.floor(giay / 60);
  return phut + ' phút ' + (giay - phut * 60).toFixed(1) + ' giây';
}
function thuMucGon(s) {
  s = sachChu(s, 4000);
  return s.length > 1000 ? '…' + s.slice(-1000) : s;
}

/** Tiêu đề kèm (đã dùng/hạn mức) khi biết dòng máy. */
function kemLuot(tieuDe, luot) {
  return luot ? tieuDe + ' (' + luot.da_dung + '/' + luot.han + ')' : tieuDe;
}

function tinDem(maMay, may, sl, luc, luot) {
  return soanTin(kemLuot('📊 ĐẾM TRANG A4', luot), maMay, may, [
    'Thư mục: ' + thuMucGon(sl.thu_muc),
    'File PDF: ' + soNguyen(sl.so_file),
    'Số trang: ' + soNguyen(sl.so_trang),
    'Quy ra A4: ' + soThuc(sl.quy_a4),
    'Cảnh báo: ' + soNguyen(sl.canh_bao),
    'File lỗi: ' + soNguyen(sl.file_loi),
  ], chayLuc(luc), thoiGianChay(sl));
}

/** `ng`: thống kê ngưỡng trắng app gửi kèm ({tk, t1, t2}); không có → bỏ phần ngưỡng. */
function tinTach(maMay, may, sl, ng, luc, luot) {
  var d = [
    'Thư mục: ' + thuMucGon(sl.thu_muc),
    'Hồ sơ: ' + soNguyen(sl.ho_so),
    'Văn bản: ' + soNguyen(sl.van_ban),
    'Số trang: ' + soNguyen(sl.so_trang),
    'Bỏ index: ' + soNguyen(sl.bo_index),
    'Bỏ trắng: ' + soNguyen(sl.bo_trang),
    'Split: ' + soNguyen(sl.split),
    'Sao nguyên: ' + soNguyen(sl.sao_nguyen),
    'Hồ sơ lỗi: ' + soNguyen(sl.ho_so_loi),
  ];
  if (ng) {
    var tk = ng.tk || {};
    var n = function (x) { return soNguyen(x); };
    var pt = function (x) { return soKhongAm(x).toFixed(2).replace('.', ','); };
    var deXuat = Array.isArray(tk.de_xuat) && tk.de_xuat.length === 2 ? pt(tk.de_xuat[0]) + ' / ' + pt(tk.de_xuat[1]) : 'chưa đủ dữ liệu';
    d.push(
      'Ngưỡng trắng / nghi: ' + pt(ng.t1) + ' % / ' + pt(ng.t2) + ' %',
      'Trắng tự động: ' + n(tk.trang_tu_dong) + ' (sửa ' + n(tk.trang_tu_dong_sua) + ')',
      'Nghi trắng: ' + n(tk.nghi) + ' → Trắng ' + n(tk.nghi_thanh_trang) + ' · giữ ' + n(tk.nghi_giu),
      'Trắng lọt: ' + n(tk.trang_lot),
      'Đề xuất lô: ' + deXuat,
      'Xoay: xác nhận ' + n(tk.xoay_xac_nhan) + ' · chỉnh ' + n(tk.xoay_chinh) + ' · 0° ' + n(tk.xoay_0)
    );
  }
  return soanTin(kemLuot('✂️ TÁCH VĂN BẢN', luot), maMay, may, d, chayLuc(luc), thoiGianChay(sl));
}

function tinMucLuc(maMay, may, sl, luc, luot) {
  return soanTin(kemLuot('📑 SINH MỤC LỤC', luot), maMay, may, [
    'Dữ liệu: ' + thuMucGon(sl.du_lieu),
    'Mẫu: ' + sachChu(sl.mau, 200),
    'Hồ sơ: ' + soNguyen(sl.ho_so),
    'Văn bản: ' + soNguyen(sl.van_ban),
    'File ra: ' + soNguyen(sl.docx) + ' DOCX · ' + soNguyen(sl.pdf) + ' PDF',
    'Lỗi: ' + soNguyen(sl.loi),
  ], chayLuc(luc), thoiGianChay(sl));
}

/** Bóc tách dữ liệu: chỉ số đếm + tên mô hình đọc — không có nội dung văn bản, không có khoá API. */
function tinBocTach(maMay, may, sl, luc, luot) {
  return soanTin(kemLuot('🧾 BÓC TÁCH DỮ LIỆU', luot), maMay, may, [
    'Thư mục: ' + thuMucGon(sl.thu_muc),
    'Loại tài liệu: ' + sachChu(sl.loai, 120),
    'Mô hình đọc: ' + sachChu(sl.mo_hinh, 160),
    'Văn bản: ' + soNguyen(sl.ok) + '/' + soNguyen(sl.van_ban) + ' file · lỗi ' + soNguyen(sl.loi),
    'Trang đã đọc: ' + soNguyen(sl.trang),
    'Trường: ' + soNguyen(sl.truong_co) + '/' + soNguyen(sl.truong_tong),
  ], chayLuc(luc), thoiGianChay(sl));
}

/** Lô Gemini (Vertex batch) của Bóc tách: BẮT ĐẦU khi gửi lô, KẾT THÚC khi Google xử lý xong / lỗi / huỷ. */
function tinLoBocTach(maMay, may, sl, luc, luot) {
  var batDau = sl.giai_doan === 'bat_dau';
  var dong = [
    'Thư mục: ' + thuMucGon(sl.thu_muc),
    'Loại tài liệu: ' + sachChu(sl.loai, 120),
    'Mô hình đọc: ' + sachChu(sl.mo_hinh, 160),
    'Văn bản: ' + soNguyen(sl.van_ban) + ' file · ' + soNguyen(sl.trang) + ' trang',
  ];
  if (batDau) dong.push('Ảnh tải mới lên bucket: ' + soNguyen(sl.anh_moi) + '/' + soNguyen(sl.trang));
  dong.push('Trạng thái: ' + sachChu(sl.trang_thai, 200));
  return soanTin(kemLuot(batDau ? '📤 LÔ BÓC TÁCH — BẮT ĐẦU' : '📥 LÔ BÓC TÁCH — KẾT THÚC', luot), maMay, may, dong,
    '(' + (batDau ? 'Gửi lô lúc ' : 'Xong lúc ') + luc + ')', batDau ? '' : 'Thời gian chờ Google: ' + phutGiay(sl.thoi_gian_ms));
}

/** Xóa ghim: chỉ số đếm (app không gửi đường dẫn / tên file). */
function tinXoaGhim(maMay, may, sl, luc, luot) {
  return soanTin(kemLuot('🧷 XÓA GHIM', luot), maMay, may, [
    'File: ' + soNguyen(sl.ok) + '/' + soNguyen(sl.so_file) + ' · lỗi ' + soNguyen(sl.loi),
    'Trang đã xoá ghim: ' + soNguyen(sl.trang_xu_ly) + '/' + soNguyen(sl.so_trang),
    'Vùng: ' + soNguyen(sl.so_vung) + ' · DPI ' + (soKhongAm(sl.dpi) === 0 ? 'Gốc' : soNguyen(sl.dpi)),
    'AI bảo vệ chữ: ' + (sl.ai === true ? 'bật' : 'tắt'),
  ], chayLuc(luc), thoiGianChay(sl));
}

/** Ký số: số đếm, dung lượng đã ký, chứng thư đã dùng (nhà cung cấp, chủ, serial, hạn). App không gửi PIN, thumbprint, đường dẫn. */
function tinKySo(maMay, may, sl, luc, luot) {
  var nenTang = sl.nen_tang === 'macos' ? 'macOS' : sl.nen_tang === 'windows' ? 'Windows' : '—';
  var dong = [
    'File: ' + soNguyen(sl.ok) + '/' + soNguyen(sl.so_file) + ' · lỗi ' + soNguyen(sl.loi) + ' · bỏ qua ' + soNguyen(sl.bo_qua),
  ];
  // Bản app cũ không gửi các trường này: bỏ dòng thay vì hiện trống
  if (sl.dung_luong != null) dong.push('Dung lượng đã ký: ' + dungLuong(sl.dung_luong));
  if (sl.nha_cung_cap) dong.push('Nhà cung cấp: ' + sachChu(sl.nha_cung_cap, 200));
  if (sl.chu_chung_thu) dong.push('Chủ chứng thư: ' + sachChu(sl.chu_chung_thu, 200));
  if (sl.serial) dong.push('Serial: ' + sachChu(sl.serial, 100));
  if (sl.het_han) dong.push('Hạn chứng thư: ' + sachChu(sl.het_han, 20));
  dong.push('Dấu thời gian: ' + (sl.co_tsa === true ? 'có' : 'không'));
  if (soKhongAm(sl.tsa_lan) > 0) {
    dong.push('Máy chủ dấu thời gian: ' + sachChu(sl.tsa_url, 200));
    dong.push('Mỗi vòng dấu thời gian: TB ' + soNguyen(sl.tsa_tb_ms) + ' ms · lâu nhất ' + soNguyen(sl.tsa_max_ms) + ' ms · ' + soNguyen(sl.tsa_lan) + ' vòng · thử lại ' + soNguyen(sl.tsa_thu_lai));
  }
  if (soKhongAm(sl.token_lan) > 0) dong.push('Mỗi lệnh ký trên token: TB ' + soNguyen(sl.token_tb_ms) + ' ms · lâu nhất ' + soNguyen(sl.token_max_ms) + ' ms');
  dong.push('Nền tảng: ' + nenTang);
  return soanTin(kemLuot('✍️ KÝ SỐ', luot), maMay, may, dong, chayLuc(luc), thoiGianChay(sl));
}

// ---- Hàng đợi Telegram ----

/**
 * Chọn tin để gửi trong 1 lượt: dòng "đang gửi" quá 5 phút trả về "chờ" (lượt sau gửi); lấy dòng "chờ" theo thứ tự
 * cho đến hết ngân sách lời gọi Telegram (tin có CSV tốn 2).
 */
function chonGui(ds, bayGioMs, nganSach) {
  var traVe = [], gui = [], tieu = 0;
  ds.forEach(function (r) {
    if (r.trang_thai === 'dang_gui' && bayGioMs - Number(r.luc) > 5 * 60 * 1000) traVe.push(r);
  });
  for (var i = 0; i < ds.length; i++) {
    var r = ds[i];
    if (r.trang_thai !== 'cho') continue;
    var ton = r.ten_csv ? 2 : 1;
    if (tieu + ton > nganSach) break;
    tieu += ton;
    gui.push(r);
  }
  return { traVe: traVe, gui: gui };
}

if (typeof module !== 'undefined') {
  module.exports = { canhBaoMoHinh: canhBaoMoHinh, chuyenDongCu: chuyenDongCu, TIEU_DE_COT_J_CU: TIEU_DE_COT_J_CU, GIU_MA_LAN: GIU_MA_LAN, HAN_MAC_DINH: HAN_MAC_DINH, SO_COT_MAY: SO_COT_MAY, xuLy: xuLy, tenFileSaoLuu: tenFileSaoLuu, SAO_LUU: SAO_LUU, oChu: oChu, sachChu: sachChu, maTrangThai: maTrangThai, hanMuc: hanMuc, tinDem: tinDem, tinTach: tinTach, tinMucLuc: tinMucLuc, tinLoBocTach: tinLoBocTach, tinMayMoi: tinMayMoi, tinHetLuot: tinHetLuot, soNguyen: soNguyen, soThuc: soThuc, chonGui: chonGui, thoiDiem: thoiDiem, lucXong: lucXong, COT: COT, TIEU_DE_MAY: TIEU_DE_MAY, viTriCot: viTriCot, tachModel: tachModel, cotMaTheoDuLieu: cotMaTheoDuLieu };
}
