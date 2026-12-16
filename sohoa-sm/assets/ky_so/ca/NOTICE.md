# Chứng thư CA nhúng sẵn cho Ký số

Năm chứng thư công khai của Ban Cơ yếu Chính phủ (và các chứng thư Root CA quốc gia ở mục dưới) (nguồn: https://ca.gov.vn), dùng làm gốc tin cậy khi kiểm tra
chuỗi chứng thư của người ký. Không có khoá bí mật. App chỉ tin chứng thư nào khớp SHA-256 (băm bản DER) dưới đây.

| File | Chủ thể | Hết hạn | SHA-256 (DER) |
|---|---|---|---|
| `rootca.crt` | Cơ quan chứng thực số chuyên dùng Chính phủ (RootCA, G1) | 2030-03-05 | `f7bc89054cec7f12730d7b8cd3eb7955b163835087e5eb873edfb584763b3f90` |
| `cp.crt` | Cơ quan chứng thực số Chính phủ (CA phụ G1) | 2030-03-04 | `75e969c07ba35c29c72bbc1bfb880f20f3891a619b00b77eb02ca6160736a1fe` |
| `rootcag2.crt` | RootCA chuyên dùng Chính phủ G2 | 2048-08-14 | `f04ba4b459a7c9a1b971ad9b1cb833e695a80c79aea63b174b66a70edfe2fdb8` |
| `dcscag2.crt` | CA phục vụ các cơ quan Đảng G2 | 2048-08-14 | `e4b402e3cb4cacc0a20d21fa49bce76beb4eb47ba7ffb7a8f71c554dbe561a81` |
| `cpg2.crt` | CA phục vụ các cơ quan Nhà nước G2 | 2048-08-14 | `d8cab7a4aef92e6bb2509d7c61cee7b44f3731b2d21074963530277b366fae4b` |

Kiểm lại: `openssl x509 -in <file> -outform DER | shasum -a 256`. Thay file nào thì phải cập nhật bảng này và giá trị ghim trong code.

## Root CA quốc gia (NEAC) và CA công cộng

Nguồn: https://rootca.gov.vn (Trung tâm Chứng thực điện tử quốc gia). Gốc G2 và USBTOKEN là gốc tin cậy, nên mọi CA
công cộng được cấp phép dưới hai gốc này (VNPT-CA, Viettel-CA, FPT-CA, BKAV-CA...) đều được tin. CA trung gian
VNPT-CA / Viettel-CA ghim để dựng được chuỗi khi chữ ký không kèm CA trung gian. Bản SHA-256 hết hạn 2025 giữ để kiểm
chữ ký cũ. File gốc là `.p7b`, đã chuyển sang PEM.

| File | Chủ thể | Hết hạn | SHA-256 (DER) |
|---|---|---|---|
| `vnrca-g2.crt` | Vietnam National Root CA (G2) | 2039-04-15 | `bac8bf609ab420a8ee1780d74f4de5c7f7184959d2a7375b0a75e4c29f0908e7` |
| `vnrca-usbtoken.crt` | Vietnam National Root CA - USBTOKEN | 2050-11-19 | `41803135f13a6359866e7e6f76dafd598d496836944a52dd1fad66b3bf2ee63b` |
| `vnrca-rs.crt` | Vietnam National Root CA - RS (Bộ KH&CN, gốc CA ký số từ xa; nguồn `rootca.gov.vn/crt/vnrca-rs.p7b`) | 2050-11-19 | `12afeba2545f6fc0f31ec130f31bf2d16184a2b5b7cebcb43cfd1ba35dd4ea46` |
| `vnpt-ca-sha2.crt` | VNPT-CA SHA2 | 2029-08-30 | `7d6ba5245317f9ed5d8bc765a4634d26ac6340d36b9f584df3b52d9c4a81a306` |
| `vnpt-ca-sha256.crt` | VNPT-CA SHA-256 | 2025-07-28 | `4d1fef4555a888af4d5b036a7450e32a7691235f0543f4b8584edb918bdd1333` |
| `viettel-ca-sha2.crt` | Viettel-CA SHA2 | 2029-04-17 | `dcc79cacd7c7d639ed7e253e1ee780c90ccacd4cfc8ca57954d54c624a7f72e4` |
| `viettel-ca-sha256.crt` | Viettel-CA SHA-256 | 2025-09-24 | `555f4423a0290f0a5d8f94b4f8ad82f5281158e3d8c7c1cb2113a62bfa4cb4c9` |

## CA công cộng khác (`cong-cong/`)

Tải từ rootca.gov.vn (trang từng tổ chức cung cấp dịch vụ chứng thực công cộng), giữ các CA mà chữ ký đã kiểm là do Root CA quốc gia G2, USBTOKEN hoặc RS cấp. Chỉ giúp dựng chuỗi; điểm tin cậy vẫn là các gốc quốc gia. Giữ cả bản hết hạn để kiểm chữ ký cũ có dấu thời gian.

| File | Chủ thể | Gốc | Hết hạn | SHA-256 (DER) |
|---|---|---|---|---|
| `cong-cong/bkavca-rs.crt` | BkavCA RS | G2 | 2027-07-07 | `28eb55727b391958ab7060fef404d283d7ec444534e5e0f818345710d284a145` |
| `cong-cong/bkavca-sha256.crt` | BkavCA SHA256 | G2 | 2029-05-09 | `b30c57c89faddee48b3614af59645bd6871cca2dc6506243cafaaff44154a919` |
| `cong-cong/ca2-sha256-2024.crt` | CA2 | G2 | 2029-08-30 | `44d0592a0a51580315c9cb4af1768fbb3cf30b57ad7cc4f3f016d666e3ca0688` |
| `cong-cong/ca2-sha256.crt` | CA2 | G2 | 2025-03-06 | `9d01e5163b90d68594a2a708d5afadbc59b24307349251397cdfc74627a606cb` |
| `cong-cong/ca2-rs.crt` | CA2 RS | G2 | 2028-04-17 | `3cf65289d5ec520d84157ac9b3a528384d8acc779849b799630a46cde5039736` |
| `cong-cong/cmc-ca-sha256.crt` | CMC Certification Authority | G2 | 2025-04-24 | `ee2b741c3e2e15ccd843fd86f367f3a06c40b7521d2812526790837a8b65c5ec` |
| `cong-cong/cmc-ca.crt` | CMC-CA | G2 | 2030-01-16 | `be9f053548b68261fe90ee7d4e8c32cd1250761abc5ed6333d58d22c70fdf044` |
| `cong-cong/cmc-ca-rs.crt` | CMC-CA RS | G2 | 2030-04-17 | `9083cc31662dfe9882c9896d3fcdf682101a00e8508826965e8cabac371f960e` |
| `cong-cong/e-ca.crt` | E-CA | G2 | 2028-07-06 | `43734c6d4cd44851f73e531ac83b54498ce52acc86798b56ab6cf9b29ac6e9cb` |
| `cong-cong/easyca-sha256.crt` | EASYCA | G2 | 2025-06-01 | `226ff88e9b3bc23bc756425e6a5236895f04ad72fb48d1a3242f4389259ce487` |
| `cong-cong/easyca-usb-2024.crt` | EASYCA | G2 | 2029-11-12 | `cd2171c4532d0dcf743b8c178968bcc17189e735ed11bb44c4d54cf197fa54ea` |
| `cong-cong/easyca-remote-signing.crt` | EASYCA REMOTE SIGNING | G2 | 2028-12-15 | `6c2db621925eb31009b97e5ceec268f1683b54997114fd729e79c817c42d867b` |
| `cong-cong/efy-ca-sha-256.crt` | EFY-CA | G2 | 2024-12-23 | `275a08f681e61f8505d773f9bb03f6cde11fe6ed84172c2a736cf5c6c2131202` |
| `cong-cong/efy-ca-sha256-r1.crt` | EFY-CA SHA256 R1 | G2 | 2029-12-27 | `7cae1be881b82fb6e2958f1715360210a52b9cbfdb1765e8d560422b180823fb` |
| `cong-cong/fastca-sha-256.crt` | FastCA SHA-256 | G2 | 2025-12-22 | `bce53bfc017dc917ccac7f314bcddf257c53ec8ffc0165f33a80558deded01f1` |
| `cong-cong/fastca-sha-256-r1.crt` | FastCA SHA-256 R1 | G2 | 2030-01-22 | `a6dbc6801e3ac5a057007170519d34da4aa3a5051aa106360685581b21d14b87` |
| `cong-cong/fpt-certification-authority-rs.crt` | FPT Certification Authority RS | G2 | 2027-01-25 | `cb60732f9c58044304b53ac90941c188cfb733ec5a507e5a2f057ec7f511d972` |
| `cong-cong/fpt-ca-sha256.crt` | FPT Certification Authority SHA256 | G2 | 2025-04-17 | `617743e4f3d98f0b08eeb40bb77b29c7d04a23776f1044789598b32800c2c2b1` |
| `cong-cong/fpt-sha256-2025.crt` | FPT Certification Authority SHA256 | G2 | 2030-01-07 | `d36f1110d4bbf11bc80a312830ff4078509f55d9099a4e913d4743be5b903b06` |
| `cong-cong/hilo-ca-sha-256.crt` | HILO-CA SHA-256 | G2 | 2027-01-04 | `32f33ea0c2f1e75f13a76049f27027153f5f2fbd157f0aad2b5f8e518a9d78f4` |
| `cong-cong/i-ca.crt` | I-CA | G2 | 2027-01-24 | `947d12ebb482a9dab1079b0792d64e47775a94f2b4a8b4143909b65286bc5303` |
| `cong-cong/intrustca-remote-signing.crt` | IntrustCA Remote Signing | G2 | 2028-11-17 | `132acf3a453fa1d9dae99f50b48b7b053aac819aacda7fab1d86160cab7dea60` |
| `cong-cong/matbao-ca.crt` | MATBAO-CA | G2 | 2027-12-21 | `ab5c2034dd302102011a7abfb3386044fa2ed79ab9d2da22789457b3f9dd3434` |
| `cong-cong/matbao-ca-rss.crt` | MATBAO-CA RSS | G2 | 2030-03-13 | `3e899aa839cb598f320260c41cbdde8c254a0484e2fecd495cee96f7b0647579` |
| `cong-cong/misa-ca.crt` | MISA-CA | G2 | 2024-11-20 | `c8b3186a611dd6a9445924cdc6a950d1592777935310983e6e56861ac8c92337` |
| `cong-cong/misa-ca-rs.crt` | MISA-CA RS | G2 | 2026-12-03 | `6f471d7820e7608aa7e83525617dc7c65932d9cc3d6e550383c8056764451b2c` |
| `cong-cong/misa-ca-sha256-2024.crt` | MISA-CA SHA256 | G2 | 2029-05-14 | `8d37501361c79a128d43976114289d3493d99f0fa344382598560aa99a89fb9c` |
| `cong-cong/mkcausbtoken.crt` | MK CA - OneCA | USBTOKEN | 2030-12-24 | `0dd0df0e33e10a4a7be67623251d7bac4bf4d5188caeb33cd528c26a8c5aa5ac` |
| `cong-cong/mobifone-ca.crt` | MOBIFONE CA | G2 | 2028-09-18 | `ed31364f2f27ba8a8d3f8af7ac3950492d603e5638eca35682647942c9e47f5b` |
| `cong-cong/mobifone-ca-simpki.crt` | MOBIFONE CA SIMPKI | G2 | 2030-01-16 | `95065d73314631709ab5c4c2c929f9df870b93e124a109e2a165b3064f8ccf4b` |
| `cong-cong/nc-ca.crt` | NC-CA SHA-256 | G2 | 2025-01-08 | `cf93c60d498e7976acbd5f7c873faa1ffe0ecdb75f63cc64d14432996f832682` |
| `cong-cong/nc-ca-sha256.crt` | NC-CA SHA256 | G2 | 2029-06-24 | `9bbadcc2ce574b351d6fef7bba513389c6e59a34125eaf8dcdc2ac5b877e76cc` |
| `cong-cong/newtel-ca-sha256.crt` | Newtel Certification Authority | G2 | 2025-06-26 | `d8f666e224753eeac2c4c82ff53af4545ba948fb023706059a7d865c72ac6b99` |
| `cong-cong/newtel-ca-sha-256-v2.crt` | NEWTEL-CA SHA-256 v2 | G2 | 2030-06-23 | `e32106d91cafa1e0df61775e7b985084e47cfe3e3e151878aa9bdb5269d4909f` |
| `cong-cong/one-ca-sha-256.crt` | ONE-CA SHA-256 | G2 | 2027-03-03 | `1e52e66b27c37f4b349dc5022a2186f8e2204afd1d25515c4e699a1b33d58e26` |
| `cong-cong/one-ca-sha-256-v2.crt` | ONE-CA SHA-256 V2 | USBTOKEN | 2031-07-12 | `c35ab20e95e926e16d5b7c8ccdc536904695f6e23507dfeafa68a92696af2a8c` |
| `cong-cong/safe-ca-sha-256.crt` | SAFE-CA SHA-256 2020 | G2 | 2025-11-27 | `12d98389081bcc3ab74f30626309e1a734f0376d907455d987a96f6688883db4` |
| `cong-cong/safe-ca-sha-256-2024.crt` | SAFE-CA SHA-256 2024 | G2 | 2029-12-03 | `d90d40ec121e84145a6a6b8e25deb897e12e9ac2e88c3587a19f49db47e8c2b3` |
| `cong-cong/savis-trustca-rs.crt` | SAVIS TrustCA RS | G2 | 2026-12-22 | `7cd875dd3683c8149e166a4462704a372b63efb024a033ddbe9746e5da6554e3` |
| `cong-cong/smartsign-2023.crt` | SmartSign | G2 | 2028-02-24 | `4f87358cb360c4562f433db6f48d8858f80d730ba92797661424aeed903d5975` |
| `cong-cong/smartsign-2026.crt` | SmartSign | USBTOKEN | 2031-11-02 | `0f6e225a9080b16ada816b92696a8b1bb466345b4d80d3a04964fedf63f67e4e` |
| `cong-cong/smartsign-sha256.crt` | SmartSign | G2 | 2025-05-19 | `45950074401df0bdee754da644930a03b215e9bf90eeb5d469ecfbc2a74c4388` |
| `cong-cong/hilo-ca-sha-256-2026-2031.crt` | T-VAN HILO | USBTOKEN | 2031-09-23 | `13305be39629b20159999299546b5ce1eb6d3564154ca47f983f5e62d69832b9` |
| `cong-cong/trustca-sha-256.crt` | TrustCA - SHA256 | G2 | 2024-09-06 | `536ae18f73184702495c5cdc6b168cb5955b62500b841b4bf71d81cec993f2b1` |
| `cong-cong/trustca-qualified-timestamping-ca.crt` | TrustCA Qualified Timestamping CA | G2 | 2026-03-03 | `b5d2f64c02173e19c722fd27096ede0f394e76a416367e8a9a0bae582c0ff0a0` |
| `cong-cong/trustca-g2-sha256.crt` | TrustCA-G2 SHA256 | G2 | 2029-08-21 | `1ff6f8c5f3300a3f860958f27ac1067741f256e3eea5516d5d42e3d658a1b84b` |
| `cong-cong/viettel-ca-rs.crt` | Viettel-CA RS | G2 | 2027-09-26 | `860bcbe22fdc6757fe03b4597f7c61ca7f36e13ceb74a78cbefc9c5b267b8662` |
| `cong-cong/vnpay-ca-rs.crt` | VNPAY-CA RS | G2 | 2028-10-20 | `bef1b636f550766983869941bab064c144c48a7e04213519267700b84459674c` |
| `cong-cong/vnpay-ca-token.crt` | VNPAY-CA TOKEN | G2 | 2029-12-03 | `86424bab05f406ddced860d3a910a0ea5a00b7301616821e868766afe60a7ad7` |
| `cong-cong/vnpt-smartca-rs.crt` | VNPT SmartCA RS | G2 | 2026-11-18 | `95cf8f36c986e0c0f7e03761b17d7804072cb644b235a8f1c62107f8804a4889` |
| `cong-cong/vnpt-smartca-rs-2026.crt` | VNPT SmartCA RS 2026 | RS | 2031-04-28 | `6987dcead87feb48e18cc332d0c8d0855179aa5976f4a5aeadba479f9252b5fb` |
| `cong-cong/winca.crt` | WINCA | G2 | 2027-06-15 | `acb6a4955b5e3fed58bf1f63070dbd33b56006f43532983a543372ba88232adc` |

## Bổ sung toàn bộ danh mục rootca.gov.vn/crt

Các gốc quốc gia còn lại (G3, MOBILEPKI, TSA, EMA, MIC cũ) và mọi CA trung gian chưa có ở trên, kể cả CA máy chủ
dấu thời gian của các tổ chức và CA đã hết hạn (giữ để kiểm chữ ký cũ). Cột "Gốc" là gốc đã kiểm chữ ký cấp; CA cấp
dưới MIC National Root CA ký SHA-1, kiểm trong test của ứng dụng.

| File | Chủ thể | Gốc | Hết hạn | SHA-256 (DER) |
|---|---|---|---|---|
| `cong-cong/bkavca.crt` | BkavCA | MIC National Root CA | 2020-05-15 | `ddab3aa11600215c08ca4ccbc18be5204c171a48081a6cd73a95aa868e1258af` |
| `micnrca.crt` | MIC National Root CA | MIC National Root CA | 2040-05-16 | `ca918d635bb130bec97639e6aabf7edbc4eb1310f8058b9419f467ae0230ad8c` |
| `cong-cong/bkavca-2019.crt` | BkavCA | MIC National Root CA | 2024-05-10 | `ab7806ef11ee9dc76c9498a626eac875384ae70866bedbff49f6830eeab30e21` |
| `cong-cong/ca2.crt` | CA2 | MIC National Root CA | 2020-09-24 | `22a088dedd18b017409157ccdce931236492df259459e7fac424574dd06380e2` |
| `cong-cong/ca2-2019.crt` | CA2 | MIC National Root CA | 2024-07-10 | `b52fdbabc8b98e1665ccc413a94f31d5ceb3e47314c107f2d905f6286b26ec60` |
| `cong-cong/ckca.crt` | CKCA | MIC National Root CA | 2016-11-11 | `0c2906d1a6d28c182123ab7974b002b551d8e7b5243232d8aac10000b80d329c` |
| `cong-cong/efy-ca.crt` | EFY-CA | MIC National Root CA | 2023-07-18 | `78b775b5c62b409cf088aa3316074152325582f8f5df7b6a2ccd71f70480877c` |
| `cong-cong/fpt-ca.crt` | FPT Certification Authority | MIC National Root CA | 2020-10-21 | `406ba8be66ead6d01672f1e137cc35a778e2f289edd3f9e7580964190b83c761` |
| `cong-cong/fpt-ca-2019.crt` | FPT Certification Authority | MIC National Root CA | 2024-06-01 | `47a8679e03b9e7078539a06ed556ca0bacef07426af9834612009a76079ba263` |
| `cong-cong/fpt-certification-authority-rs-2026.crt` | FPT Certification Authority RS 2026 | VIETNAM NATIONAL ROOT CA - RS | 2031-11-25 | `348f9556f0de76e17755df03e0facbc25c81a2e9bf8cee36c27e399e44820fdc` |
| `cong-cong/fpt-certification-authority-timestamping.crt` | FPT Certification Authority Timestamping | Vietnam National Root CA | 2028-06-07 | `17c81e9ab51d4450e684861213b6b57be34b9ad27909d6d5e013d629001862d0` |
| `cong-cong/i-ca-2025-2030.crt` | I-CA SHA-256 | Vietnam National Root CA | 2030-10-08 | `253db450e9f2140b84d117c38a71f7860465a141f906558a4da9062582b4f0be` |
| `cong-cong/intrust-time-stamping-authority.crt` | Intrust Time-Stamping Authority | Vietnam National Root CA | 2029-07-09 | `85fa4b233dc539861d00c7d857a4657e0e672a055191e8648f1a0517a5ef4897` |
| `cong-cong/lcs-ca-g1.crt` | LCS-CA G1 | Vietnam National Root CA | 2025-03-20 | `4b8f1add930b6b143b691de4ad25d6fa06f5d3da87f4d2dc13b03e77b1e77ad9` |
| `cong-cong/lcs-ca-g2.crt` | LCS-CA G2 | Vietnam National Root CA | 2029-11-12 | `74bc74fafd0c4000830764a2716dc69ba31698295a0eef16b82f0099fcda34bc` |
| `cong-cong/misa-ca-rs2026.crt` | MISA-CA RS | VIETNAM NATIONAL ROOT CA - RS | 2031-05-28 | `626bc107f65eb15bb1e456a1db71853e0bb36ca754a3273e84276f1987aeb010` |
| `cong-cong/mkcars.crt` | MK CA - SmartCA | VIETNAM NATIONAL ROOT CA - RS | 2030-12-24 | `d8274658ddade5fca58200e2901c0b3a154cebc3d1a43920d8e2ef67d3e72885` |
| `cong-cong/smartsigncer.crt` | SmartSign | MIC National Root CA | 2022-07-24 | `591e6796472780fcf98d2e6797c8249457726dee54a264307d9b51193cdbd5fd` |
| `cong-cong/time-stamp-ca2.crt` | Time Stamp CA2 | Vietnam National Root CA | 2029-10-08 | `c54b8473b9dca256a6d16939d65cd242d4c414d941eff5710fe0a291be547f8d` |
| `cong-cong/trustca-2019.crt` | TrustCA G1 | MIC National Root CA | 2024-06-10 | `bfb284bdecb1dc958a7e0bbd8418ab54d4e7866e440446b87631de21afb04ac7` |
| `cong-cong/vnpay-ca-tsa.crt` | VNPAY-CA TSA | Vietnam National Root CA | 2029-05-08 | `d4937f5d2228b711daeac8a8b782338990a4c138283f8a38b2a984521eece37a` |
| `cong-cong/vnpt-ca-2019.crt` | VNPT Certification Authority | MIC National Root CA | 2024-06-26 | `f20e908aa29477ce03f79b78a4e6646777bae432739f6f0f95f8864f33134b46` |
| `cong-cong/vnptca.crt` | VNPT Certification Authority | MIC National Root CA | 2019-12-16 | `068927b4c1a38ae4db1e8f59a71a8c643d9dfbb53a674862387bd5aa7386247b` |
| `cong-cong/vnpt-certification-timestamping-authority.crt` | VNPT Certification Timestamping Authority | Vietnam National Root CA | 2028-08-25 | `76413a7996a4ed77dc5406e98b4298a24ef8aecc929b554fb025552e41898eb1` |
| `cong-cong/viettel-ca-2019.crt` | Viettel-CA | MIC National Root CA | 2024-05-13 | `caa2b4d762b8ed894b3cbad76e531834eee78bbbfe13d157bf27b64aa56975f1` |
| `cong-cong/viettel-ca-rs-2026.crt` | Viettel-CA RS 2026 | VIETNAM NATIONAL ROOT CA - RS | 2031-03-29 | `2d729cb257cc1f61b79c8feef7da5063766ddea6e5af16ed7480bbb15342a6ff` |
| `cong-cong/viettel-ca-timestamping.crt` | Viettel-CA Timestamping | Vietnam National Root CA | 2029-05-23 | `7e4aa634318d0c2daf0182b94b6b75d26cec7dab821ce3502bdb66745858e424` |
| `cong-cong/cersafeca.crt` | SAFE-CA | MIC National Root CA | 2022-09-22 | `4e66e0073c9c217dbfa80697b0096fa61d71c1f32b29a12c2e2c37c0cac35881` |
| `cong-cong/newtel-ca.crt` | NEWTEL-CA v2 | MIC National Root CA | 2022-10-25 | `db1e6e15647ba289c302d7ebab2a8387d008f874751d990e29f5a85fab72158c` |
| `cong-cong/viettel-ca.crt` | Viettel-CA | MIC National Root CA | 2020-10-02 | `684caf190176d13158808ef193b2d20575399a87fd9e8c5bedc09065a184841a` |
| `cong-cong/vnca-erd.crt` | VIETNAM NATIONAL CA - ERD | VIETNAM NATIONAL ROOT CA - EMA | 2051-05-01 | `ddb4d0266e266eb7bc6d98b071d78ce3020bc508ae08ee549a077a0e9496a040` |
| `vnrca-ema.crt` | VIETNAM NATIONAL ROOT CA - EMA | VIETNAM NATIONAL ROOT CA - EMA | 2051-05-01 | `0d765aedfe7b12c7d11c7b5737507f24db22f8afe24be140eb5801cb0853a8f9` |
| `cong-cong/vnca-lta.crt` | VIETNAM NATIONAL CA - LTA | VIETNAM NATIONAL ROOT CA - EMA | 2051-05-01 | `12a70606d2e04f9754481738800a87b1ff7d08736ae8f1c9344fef51470b3d1d` |
| `vnrca-g3.crt` | Vietnam National Root CA G3 | Vietnam National Root CA G3 | 2049-06-20 | `7b3269e7d79aebbfae5095f45bbb7074771e690cb7df02b441062b12f7690ece` |
| `vnrca-g3-2019.crt` | Vietnam National Root CA G3 | Vietnam National Root CA G3 | 2044-12-22 | `44c86c6b0dbb794bb32b127d45ec41b0838e43ca08020142bb60e88a5efca909` |
| `vnrca-mobilepki.crt` | VIETNAM NATIONAL ROOT CA - MOBILEPKI | VIETNAM NATIONAL ROOT CA - MOBILEPKI | 2050-11-19 | `c75535d65c0ff7480a3d6f393d56da5f7c92ddcc071f4e9166c3f8d660ef836c` |
| `vnrca-tsa.crt` | VIETNAM NATIONAL ROOT CA - TSA | VIETNAM NATIONAL ROOT CA - TSA | 2050-11-19 | `d343b3c5132f7d1676c3560025aefef036fceec073c33f18e075b3a21c8f8552` |
