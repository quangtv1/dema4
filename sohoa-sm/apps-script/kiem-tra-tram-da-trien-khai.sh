#!/bin/sh
# Kiểm tra trạm ĐANG CHẠY đã là bản mới chưa, trước khi phát hành app.
#
# Gửi tới trạm một yêu cầu trống cho từng hành động thống kê có trong loi.js (không kèm mã máy, nên trạm không ghi
# gì vào Sheet). Trạm biết hành động thì báo thiếu mã máy ("ma_may"); trạm cũ chưa biết thì báo "hanh_dong".
# Thoát mã 1 khi có hành động trạm chưa biết: phải triển khai lại trạm (New version) rồi mới phát hành app.
#
# Giới hạn: chỉ dò được hành động thống kê. Mã chức năng không có hành động thống kê riêng (ví dụ scan_canon) không
# dò được bằng cách này mà không ghi vào Sheet — khi thêm mã như vậy vẫn phải tự nhớ triển khai trạm.
#
# Dùng: sh apps-script/kiem-tra-tram-da-trien-khai.sh   (chạy từ thư mục sohoa-sm)
set -eu
goc=$(cd "$(dirname "$0")/.." && pwd)
url=$(sed -n 's/^pub const URL_TRAM: &str = "\(.*\)";$/\1/p' "$goc/src/chung/tram.rs")
[ -n "$url" ] || { echo "Không đọc được URL_TRAM trong src/chung/tram.rs" >&2; exit 2; }
ds=$(grep -o "'thong_ke_[a-z][a-z_]*'" "$goc/apps-script/loi.js" | tr -d "'" | sort -u)
# Nhịp app đang mở (nhip.gs) đi đường riêng trong doPost: dò cùng cách
ds="$ds nhip"
[ -n "$ds" ] || { echo "Không đọc được danh sách hành động trong apps-script/loi.js" >&2; exit 2; }
thieu=0
for hd in $ds; do
  # Trạm trả "ban" khi khoá chung đang bận (yêu cầu trước chưa xong): chờ rồi hỏi lại, không phải trạm cũ
  for lan in 1 2 3 4 5; do
    tl=$(curl -sL -m 30 -H "Content-Type: application/json" -d "{\"hanh_dong\":\"$hd\"}" "$url" || true)
    case "$tl" in *'"loi":"ban"'*) sleep 4 ;; *) break ;; esac
  done
  case "$tl" in
    *'"loi":"ma_may"'*) echo "ok     $hd" ;;
    *'"loi":"hanh_dong"'*) echo "THIẾU  $hd  (trạm đang chạy chưa biết hành động này)"; thieu=1 ;;
    *) echo "LỖI    $hd  (trạm trả lời lạ: $(printf '%s' "$tl" | cut -c1-80))"; thieu=1 ;;
  esac
done
# Danh mục model (danh_muc_model.gs): chỉ đọc, không cần mã máy → trạm mới trả "model"
tl=$(curl -sL -m 30 -H "Content-Type: application/json" -d '{"hanh_dong":"danh_muc_model"}' "$url" || true)
case "$tl" in
  *'"model"'*) echo "ok     danh_muc_model" ;;
  *) echo "THIẾU  danh_muc_model  (trạm đang chạy chưa có danh_muc_model.gs)"; thieu=1 ;;
esac
# Đăng nhập Google (google_oauth.gs): trạm mới trả client_id, hoặc "chua_cau_hinh" khi chưa điền Script Properties
tl=$(curl -sL -m 30 -H "Content-Type: application/json" -d '{"hanh_dong":"google_oauth"}' "$url" || true)
case "$tl" in
  *'"client_id"'*) echo "ok     google_oauth" ;;
  *'"chua_cau_hinh"'*) echo "THIẾU  google_oauth  (trạm có google_oauth.gs nhưng chưa điền GOOGLE_OAUTH_CLIENT_ID / SECRET)"; thieu=1 ;;
  *) echo "THIẾU  google_oauth  (trạm đang chạy chưa có google_oauth.gs)"; thieu=1 ;;
esac
# Ký thật: trạm ký mẫu kèm nonce, kiểm bằng khoá công khai nhúng trong app. Khoá bí mật hỏng / mất → app nào cũng
# không nhận được trả lời ký và tự khoá dù còn lượt, nên phải chặn phát hành ngay tại đây.
tam=$(mktemp -d); trap 'rm -rf "$tam"' EXIT
nonce=$(openssl rand -hex 16)
curl -sL -m 30 -H "Content-Type: application/json" -d "{\"hanh_dong\":\"tu_kiem_ky\",\"nonce\":\"$nonce\"}" "$url" > "$tam/tl" || true
if python3 - "$tam" "$nonce" <<'PY'
import base64, json, sys
d, nonce = sys.argv[1], sys.argv[2]
try:
    v = json.load(open(d + "/tl"))
except Exception:
    sys.exit(1)
if v.get("ok") is not True or not v.get("du_lieu") or not v.get("chu_ky") or json.loads(v["du_lieu"]).get("nonce") != nonce:
    print(v.get("loi") or "", end="", file=open(d + "/loi", "w"))
    sys.exit(1)
open(d + "/du_lieu", "w").write(v["du_lieu"])
open(d + "/chu_ky", "wb").write(base64.b64decode(v["chu_ky"]))
PY
then
  if openssl dgst -sha256 -verify "$goc/assets/license_pub.pem" -signature "$tam/chu_ky" "$tam/du_lieu" >/dev/null 2>&1; then
    echo "ok     ky_license (chữ ký khớp khoá công khai trong app)"
  else
    echo "LỖI    ky_license  (trạm ký nhưng chữ ký KHÔNG khớp khoá công khai trong app — sai khoá bí mật)"; thieu=1
  fi
else
  echo "LỖI    ky_license  (trạm không ký được: $(cat "$tam/loi" 2>/dev/null) — kiểm tra KHOA_BI_MAT hoặc trạm chưa có tu_kiem_ky)"; thieu=1
fi
if [ "$thieu" -ne 0 ]; then
  echo "=> Trạm đang chạy là bản cũ. Triển khai lại loi.js / license.gs (New version) TRƯỚC khi phát hành app." >&2
  exit 1
fi
echo "=> Trạm đang chạy biết mọi hành động thống kê trong loi.js và ký license đúng khoá."
