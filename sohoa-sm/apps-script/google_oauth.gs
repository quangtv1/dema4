// Mã ứng dụng OAuth (loại Desktop app) cho nút "Đăng nhập Google" trong app: app mở trình duyệt đăng nhập, cần
// client_id + client_secret của dự án Google Cloud. Google coi secret của client Desktop là không bí mật (nằm trong
// mọi bản app phát hành), nhưng vẫn để ở Script Properties để không lộ trên mã nguồn công khai và đổi được không cần
// phát hành app. Đi đường riêng trong `doPost`: không cần mã máy, chỉ đọc Script Properties.
//
// Cài: Project Settings › Script Properties thêm GOOGLE_OAUTH_CLIENT_ID và GOOGLE_OAUTH_CLIENT_SECRET.

/** Hành động `google_oauth`: { ok, client_id, client_secret } hoặc { ok:false, loi:'chua_cau_hinh' }. */
function oauthXuLy() {
  var pr = PropertiesService.getScriptProperties();
  var id = pr.getProperty('GOOGLE_OAUTH_CLIENT_ID') || '';
  var bm = pr.getProperty('GOOGLE_OAUTH_CLIENT_SECRET') || '';
  if (!id || !bm) return { ok: false, loi: 'chua_cau_hinh' };
  return { ok: true, client_id: id, client_secret: bm };
}
