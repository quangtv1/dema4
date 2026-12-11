// Nhịp "app đang mở": mỗi app gửi hành động `nhip` 5 phút / lần; cột ● (cột B, ngay sau Mã máy) của tab `1_license` xanh cho máy còn nhịp, xám
// cho máy đã im hoặc đã báo tắt. Đi đường riêng trong `doPost`: không lấy khoá trạm, không ghi vào tab `1_license` —
// thời điểm nhịp ghi ở tab ẩn `nhip` (mỗi máy một dòng), cột ● chỉ là công thức tra sang tab đó.

var NHIP = {
  TAB: 'nhip',
  COT: { MA: 1, TEN: 2, PHIEN_BAN: 3, NHIP: 4, TAT: 5, DANG_MO: 6 },
  // Im quá 2 nhịp (11 phút) mới coi là đã tắt: rớt mạng 1 lần không làm chấm nhấp nháy.
  PHUT_CON_SONG: 11,
  // Ai cũng gửi được tới web app, nên giới hạn số máy trạm chịu ghi.
  TOI_DA_MAY: 5000,
  GIAY_NHO_DONG: 21600,
  DA_CAI: 'nhip_da_cai_4',
  // Cột "Cách đây" (tab license): cài riêng 1 lần, không chạy lại phần cài cột ●
  CACH_DAY_DA_CAI: 'nhip_cach_day_1',
  TIEU_DE_CACH_DAY: 'Cách đây'
};

// Cột ● ở tab license: đặt ở cột B (ngay sau Mã máy) khi cài; Sao Mai dời đi đâu cũng được — trạm license tìm cột
// của nó theo tiêu đề (`cotTheoTieuDe`) và không ghi vào cột ●.
var NHIP_COT_CHAM = 2;

// Cột ● đang ở đâu (dò ô tiêu đề hiển thị "●"); 0 = chưa có.
function nhipCotCham(may) {
  return may.getRange(1, 1, 1, Math.max(may.getLastColumn(), 1)).getDisplayValues()[0].map(function (t) { return String(t).trim(); }).indexOf('●') + 1;
}

// Chưa có cột ● thì chèn vào cột B. Việc này đổi vị trí các cột trạm license ghi, nên chạy trong khoá trạm (không lời
// gọi license nào đang đọc / ghi dở) và sao tab ra bản ẩn trước.
function nhipDatCotCham(ss, may) {
  if (nhipCotCham(may)) return;
  var khoa = LockService.getScriptLock();
  khoa.waitLock(25000);
  try {
    var banSao = TAB.MAY + '_truoc_cot_cham_' + thoiDiem(new Date()).slice(0, 10);
    if (!ss.getSheetByName(banSao)) ss.insertSheet(banSao, ss.getNumSheets(), { template: may }).hideSheet();
    may.insertColumnAfter(NHIP_COT_CHAM - 1);
    may.getRange(1, NHIP_COT_CHAM).setValue('●');
    SpreadsheetApp.flush();
  } finally {
    khoa.releaseLock();
  }
}

function nhipXuLy(yc) {
  if (!MAU_MA_MAY.test(String(yc.ma_may))) return { ok: false, loi: 'ma_may' };
  var ss = SpreadsheetApp.getActiveSpreadsheet();
  var pr = PropertiesService.getScriptProperties();
  if (pr.getProperty(NHIP.DA_CAI) !== '1' && !nhipTrongKhoa(nhipCaiDat)) return { ok: false, loi: 'ban' };
  // Cài lỗi thì nhịp vẫn chạy bình thường, nhịp sau thử cài lại
  if (pr.getProperty(NHIP.CACH_DAY_DA_CAI) !== '1') { try { nhipTrongKhoa(nhipCaiCachDay); } catch (e) { console.error(e); } }
  var tab = ss.getSheetByName(NHIP.TAB);
  var dong = nhipTimDong(tab, yc.ma_may) || nhipTrongKhoa(function () { return nhipThemMay(tab, yc.ma_may); });
  if (!dong) return { ok: false, loi: 'ban' };
  var bayGio = new Date();
  if (yc.tat === true) {
    tab.getRange(dong, NHIP.COT.TAT).setValue(bayGio);
  } else {
    tab.getRange(dong, NHIP.COT.TEN, 1, 3).setValues([[oChu(sachChu(yc.ten, 80)), oChu(sachChu(yc.phien_ban, 20)), bayGio]]);
  }
  return { ok: true };
}

// Khoá riêng của nhịp (khoá tài liệu), khác khoá trạm license (khoá script): cài đặt / thêm máy mới không làm lời
// gọi license phải chờ. Không lấy được khoá thì bỏ nhịp này, nhịp sau thử lại.
function nhipTrongKhoa(viec) {
  var khoa = LockService.getDocumentLock();
  if (!khoa.tryLock(5000)) return 0;
  try {
    return viec();
  } finally {
    khoa.releaseLock();
  }
}

// Dòng của máy: nhớ trong cache để không phải dò cột mã mỗi nhịp; dòng nhớ được kiểm lại, lệch thì dò lại.
function nhipTimDong(tab, ma) {
  var cache = CacheService.getScriptCache();
  var nho = Number(cache.get('nhip_' + ma));
  if (nho >= 2 && nho <= tab.getLastRow() && tab.getRange(nho, NHIP.COT.MA).getValue() === ma) return nho;
  var o = tab.getRange('A:A').createTextFinder(ma).matchEntireCell(true).findNext();
  if (!o) return 0;
  cache.put('nhip_' + ma, String(o.getRow()), NHIP.GIAY_NHO_DONG);
  return o.getRow();
}

// Máy mới (1 lần / máy), gọi trong khoá nhịp: dò lại để 2 nhịp đầu không tạo 2 dòng.
function nhipThemMay(tab, ma) {
  var dong = nhipTimDong(tab, ma);
  if (dong) return dong;
  if (tab.getLastRow() > NHIP.TOI_DA_MAY) return 0;
  dong = tab.getLastRow() + 1;
  if (dong > tab.getMaxRows()) tab.insertRowsAfter(tab.getMaxRows(), 500);
  tab.getRange(dong, NHIP.COT.MA).setValue(ma);
  CacheService.getScriptCache().put('nhip_' + ma, String(dong), NHIP.GIAY_NHO_DONG);
  return dong;
}

// Đặt công thức viết kiểu Mỹ (dấu phẩy ngăn tham số). Bảng tính đặt ngôn ngữ dùng dấu phẩy thập phân (vd tiếng Việt)
// không hiểu, báo #ERROR!: khi đó đặt lại với dấu chấm phẩy. Các công thức ở đây không có dấu phẩy trong chuỗi.
function nhipDatCongThuc(o, congThuc) {
  o.setFormula(congThuc);
  SpreadsheetApp.flush();
  if (o.getDisplayValue() === '#ERROR!') o.setFormula(congThuc.replace(/,/g, ';'));
  return o;
}

// Tự chạy ở nhịp đầu tiên sau khi triển khai (chạy lại cũng không hỏng gì): tạo tab ẩn `nhip`, đặt cột ● vào
// tab license (cột B), và cho bảng tính tính lại mỗi phút (để chấm tự chuyển xám khi không ai sửa gì).
// Các công thức mảng đặt ở dòng tiêu đề (không bị cuốn theo khi sắp xếp) và chỉ trải tới dòng có mã máy cuối cùng,
// để `getLastRow` của hai tab vẫn là dòng dữ liệu cuối — trạm thêm máy mới dựa vào số đó.
function nhipCaiDat() {
  var ss = SpreadsheetApp.getActiveSpreadsheet();
  var p = NHIP.PHUT_CON_SONG;
  var cuoi = 'MAX(2,MAX(ROW(A:A)*(A:A<>"")))';

  var tab = ss.getSheetByName(NHIP.TAB) || ss.insertSheet(NHIP.TAB, ss.getNumSheets());
  tab.getRange(1, 1, 1, 5).setValues([['Mã máy', 'Tên PC', 'Phiên bản', 'Nhịp gần nhất', 'Tắt lúc']]).setFontWeight('bold');
  tab.getRange('A:C').setNumberFormat('@');
  tab.getRange('D:E').setNumberFormat('dd/MM/yyyy HH:mm:ss');
  nhipDatCongThuc(tab.getRange(1, NHIP.COT.DANG_MO),
    '={"Đang mở";ARRAYFORMULA(LET(d,D2:INDEX(D:D,' + cuoi + '),t,E2:INDEX(E:E,' + cuoi + '),e,IF(ISNUMBER(d),d,0),f,IF(ISNUMBER(t),t,0),(e>f)*(NOW()-e<' + p + '/1440)))}');
  tab.setFrozenRows(1);
  tab.hideSheet();

  var may = ss.getSheetByName(TAB.MAY);
  nhipDatCotCham(ss, may);
  var c = nhipCotCham(may);
  may.showColumns(c);
  // Chèn cột làm cột `Mã lần gần đây` hiện ra lại: ẩn như cũ
  may.hideColumns(cotTheoTieuDe(may)[COT.MA_LAN]);
  // Cột chèn cạnh cột chữ thừa hưởng dạng chữ: phải về dạng thường thì công thức mới chạy
  var cot = may.getRange(1, c, may.getMaxRows(), 1);
  cot.setNumberFormat('General').setHorizontalAlignment('center').setFontColor('#9ca3af').setFontWeight('normal');
  may.setColumnWidth(c, 36);
  // Máy đang mở: "●"; máy đã tắt: "● " (thêm dấu cách) — cùng một chấm, luật tô màu phân biệt bằng chuỗi
  nhipDatCongThuc(may.getRange(1, c),
    '={"●";ARRAYFORMULA(LET(m,A2:INDEX(A:A,' + cuoi + '),IF(m="","",IF(IFERROR(VLOOKUP(m,' + NHIP.TAB + '!A:F,' + NHIP.COT.DANG_MO + ',FALSE),0)=1,"●","● "))))}')
    .setBackground('#1F4E79').setFontColor('#FFFFFF').setFontWeight('bold')
    .setNote('App đang mở hay không: xanh = máy vừa báo nhịp trong ' + p + ' phút gần đây (app gửi 5 phút / lần), xám = đã tắt hoặc mất mạng. ' +
      'Chỉ app từ bản có nhịp mới báo. Trạm ghi (tab ẩn "nhip"), không sửa tay.');
  var vung = may.getRange(2, c, may.getMaxRows() - 1, 1);
  var luat = may.getConditionalFormatRules().filter(function (r) {
    return !r.getRanges().some(function (g) { return g.getColumn() === c; });
  });
  luat.push(SpreadsheetApp.newConditionalFormatRule().whenTextEqualTo('●').setFontColor('#16a34a').setRanges([vung]).build());
  may.setConditionalFormatRules(luat);

  ss.setRecalculationInterval(SpreadsheetApp.RecalculationInterval.MINUTE);
  PropertiesService.getScriptProperties().setProperty(NHIP.DA_CAI, '1');
  return 1;
}


// Số cột → chữ cột (1 → A, 27 → AA).
function nhipChuCot(n) {
  var s = '';
  for (; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + (n - 1) % 26) + s;
  return s;
}

// Cột "Cách đây" ở tab license, ngay sau "Lần dùng cuối" (rồi ẩn cột giờ gốc — trạm vẫn ghi vào đó): máy đang có
// nhịp → "đang dùng"; còn lại tính từ Lần dùng cuối: vừa xong / cách đây N phút (≤ 60) / N tiếng (< 24) / N ngày.
// Công thức mảng đặt ở ô tiêu đề như cột ●; bảng tính đã tự tính lại mỗi phút. Trạm license không ghi vào cột này
// (tiêu đề lạ). Đã có cột mang tiêu đề "Cách đây" thì chỉ đánh dấu đã cài.
function nhipCaiCachDay() {
  var ss = SpreadsheetApp.getActiveSpreadsheet();
  var may = ss.getSheetByName(TAB.MAY);
  var tieuDe = function () { return may.getRange(1, 1, 1, Math.max(may.getLastColumn(), 1)).getDisplayValues()[0].map(function (t) { return String(t).trim(); }); };
  if (tieuDe().indexOf(NHIP.TIEU_DE_CACH_DAY) < 0) {
    // Chèn cột làm dời các cột trạm ghi: chạy trong khoá trạm (không lời gọi license nào đang ghi dở)
    var khoa = LockService.getScriptLock();
    khoa.waitLock(25000);
    try {
      var vt = cotTheoTieuDe(may);
      may.insertColumnAfter(vt[COT.LAN_CUOI]);
      vt = cotTheoTieuDe(may);
      var c = vt[COT.LAN_CUOI] + 1;
      var ma = nhipChuCot(vt[COT.MA]), lan = nhipChuCot(vt[COT.LAN_CUOI]);
      var cuoi = 'MAX(2,MAX(ROW(' + ma + ':' + ma + ')*(' + ma + ':' + ma + '<>"")))';
      var cot = may.getRange(1, c, may.getMaxRows(), 1);
      cot.clearContent().setNumberFormat('General').setHorizontalAlignment('left').setFontColor('#4b5563').setFontWeight('normal');
      nhipDatCongThuc(may.getRange(1, c),
        '={"' + NHIP.TIEU_DE_CACH_DAY + '";ARRAYFORMULA(LET(m,' + ma + '2:INDEX(' + ma + ':' + ma + ',' + cuoi + '),t,' + lan + '2:INDEX(' + lan + ':' + lan + ',' + cuoi + '),' +
        'p,IFERROR((NOW()-t)*1440,-1),' +
        'IF(m="","",IF(IFERROR(VLOOKUP(m,' + NHIP.TAB + '!A:F,' + NHIP.COT.DANG_MO + ',FALSE),0)=1,"đang dùng",' +
        'IF((t="")+(p<0),"",IF(p<1,"vừa xong",IF(p<=60,"cách đây "&ROUND(p)&" phút",' +
        'IF(p<1440,"cách đây "&ROUND(p/60)&" tiếng","cách đây "&ROUND(p/1440)&" ngày"))))))))}')
        .setBackground('#1F4E79').setFontColor('#FFFFFF').setFontWeight('bold')
        .setNote('Lần dùng cuối tính đến bây giờ (tự tính lại mỗi phút). "đang dùng" = app đang mở (có nhịp trong ' + NHIP.PHUT_CON_SONG +
          ' phút gần đây). Giờ gốc ở cột "Lần dùng cuối" (đã ẩn) — trạm ghi vào đó, không xoá. Không gõ vào ô dưới tiêu đề này.');
      may.setColumnWidth(c, 120);
      var luat = may.getConditionalFormatRules();
      luat.push(SpreadsheetApp.newConditionalFormatRule().whenTextEqualTo('đang dùng').setFontColor('#16a34a').setBold(true)
        .setRanges([may.getRange(2, c, may.getMaxRows() - 1, 1)]).build());
      may.setConditionalFormatRules(luat);
      may.hideColumns(vt[COT.LAN_CUOI]);
      SpreadsheetApp.flush();
    } finally {
      khoa.releaseLock();
    }
  }
  PropertiesService.getScriptProperties().setProperty(NHIP.CACH_DAY_DA_CAI, '1');
  return 1;
}
