#!/usr/bin/env python3
"""Đóng gói mô hình đọc chữ (PaddleOCR CTC, ONNX) cho app: thư mục gói + mo_ta.json + file .zip để nhập tay,
và cập nhật danh sách gói (danh_sach_goi_chu.json) đặt trên kho công khai.

Ví dụ:
  python3 tools/goi_mo_hinh_chu.py --ma vi-v5-mobile-dekthedev --ten "PP-OCRv5 mobile tiếng Việt (dekthedev)" \
      --onnx ppocrv5_vi_rec.onnx --tu-dien vi_dict.txt --bgr --giay-phep Apache-2.0 \
      --nguon https://huggingface.co/dekthedev/PP-OCRv5-mobile-rec-vi-synth-RK3588 \
      --license LICENSE --ra dist_goi --url-goc https://raw.githubusercontent.com/quangtv1/xoaghim/main/resources/models/chu

Chỉ dùng thư viện chuẩn Python.
"""
import argparse
import hashlib
import json
import pathlib
import re
import shutil
import zipfile


def sha256(p: pathlib.Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for doan in iter(lambda: f.read(1 << 20), b""):
            h.update(doan)
    return h.hexdigest()


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ma", required=True, help="mã gói: chữ thường, số, '-'")
    ap.add_argument("--ten", required=True)
    ap.add_argument("--phien-ban", type=int, default=1)
    ap.add_argument("--onnx", required=True, type=pathlib.Path)
    ap.add_argument("--tu-dien", required=True, type=pathlib.Path)
    ap.add_argument("--bgr", action="store_true", help="mô hình nhận kênh B, G, R (Paddle gốc)")
    ap.add_argument("--cao", type=int, default=48)
    ap.add_argument("--rong-toi-da", type=int, default=1280)
    ap.add_argument("--khong-dau-cach", action="store_true", help="đầu ra không có lớp dấu cách cuối")
    ap.add_argument("--giay-phep", required=True)
    ap.add_argument("--nguon", required=True)
    ap.add_argument("--license", type=pathlib.Path, help="file giấy phép chép kèm gói")
    ap.add_argument("--ra", required=True, type=pathlib.Path, help="thư mục ra (chứa thư mục gói, .zip, danh sách)")
    ap.add_argument("--url-goc", required=True, help="URL thư mục chứa các gói trên kho công khai (không có / cuối)")
    a = ap.parse_args()
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,63}", a.ma):
        raise SystemExit(f"mã gói không hợp lệ: {a.ma}")

    goi = a.ra / a.ma
    goi.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(a.onnx, goi / "doc.onnx")
    # Từ điển: bỏ BOM, xuống dòng kiểu Unix
    tu_dien = a.tu_dien.read_text(encoding="utf-8-sig").replace("\r\n", "\n")
    (goi / "tu_dien.txt").write_text(tu_dien, encoding="utf-8", newline="\n")
    if a.license:
        shutil.copyfile(a.license, goi / "LICENSE")

    def mo_ta_file(ten: str) -> dict:
        p = goi / ten
        return {"file": ten, "co": p.stat().st_size, "sha256": sha256(p)}

    mo_ta = {
        "ma": a.ma,
        "ten": a.ten,
        "phien_ban": a.phien_ban,
        "giay_phep": a.giay_phep,
        "nguon": a.nguon,
        "doc": mo_ta_file("doc.onnx"),
        "tu_dien": mo_ta_file("tu_dien.txt"),
        "thong_so": {"bgr": a.bgr, "cao": a.cao, "rong_toi_da": a.rong_toi_da, "dau_cach_cuoi": not a.khong_dau_cach},
    }
    (goi / "mo_ta.json").write_text(json.dumps(mo_ta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    # .zip phẳng để nhập tay (Cấu hình › Nhập gói…)
    with zipfile.ZipFile(a.ra / f"{a.ma}.zip", "w", zipfile.ZIP_DEFLATED) as z:
        for p in sorted(goi.iterdir()):
            z.write(p, p.name)

    # Danh sách gói: thêm / thay mục cùng mã
    ds_p = a.ra / "danh_sach_goi_chu.json"
    ds = json.loads(ds_p.read_text(encoding="utf-8")) if ds_p.exists() else {"goi": []}
    muc = dict(mo_ta, url=f"{a.url_goc}/{a.ma}")
    ds["goi"] = [g for g in ds["goi"] if g["ma"] != a.ma] + [muc]
    ds["goi"].sort(key=lambda g: g["ma"])
    ds_p.write_text(json.dumps(ds, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Gói: {goi}\nZip: {a.ra / (a.ma + '.zip')}\nDanh sách: {ds_p}")


if __name__ == "__main__":
    main()
