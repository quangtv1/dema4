# Chứng thư CA nhúng sẵn cho Ký số

Năm chứng thư công khai của Ban Cơ yếu Chính phủ (nguồn: https://ca.gov.vn), dùng làm gốc tin cậy khi kiểm tra
chuỗi chứng thư của người ký. Không có khoá bí mật. App chỉ tin chứng thư nào khớp SHA-256 (băm bản DER) dưới đây.

| File | Chủ thể | Hết hạn | SHA-256 (DER) |
|---|---|---|---|
| `rootca.crt` | Cơ quan chứng thực số chuyên dùng Chính phủ (RootCA, G1) | 2030-03-05 | `f7bc89054cec7f12730d7b8cd3eb7955b163835087e5eb873edfb584763b3f90` |
| `cp.crt` | Cơ quan chứng thực số Chính phủ (CA phụ G1) | 2030-03-04 | `75e969c07ba35c29c72bbc1bfb880f20f3891a619b00b77eb02ca6160736a1fe` |
| `rootcag2.crt` | RootCA chuyên dùng Chính phủ G2 | 2048-08-14 | `f04ba4b459a7c9a1b971ad9b1cb833e695a80c79aea63b174b66a70edfe2fdb8` |
| `dcscag2.crt` | CA phục vụ các cơ quan Đảng G2 | 2048-08-14 | `e4b402e3cb4cacc0a20d21fa49bce76beb4eb47ba7ffb7a8f71c554dbe561a81` |
| `cpg2.crt` | CA phục vụ các cơ quan Nhà nước G2 | 2048-08-14 | `d8cab7a4aef92e6bb2509d7c61cee7b44f3731b2d21074963530277b366fae4b` |

Kiểm lại: `openssl x509 -in <file> -outform DER | shasum -a 256`. Thay file nào thì phải cập nhật bảng này và giá trị ghim trong code.
