//! Việc đang chạy ở các màn: khoá menu, hỏi khi đóng app lúc đang chạy / còn nhãn chưa lưu.

use eframe::egui::{self, Align, Layout};

use super::UngDungChinh;
use crate::giao_dien::chu_de::{DO, XANH_LA};

/// Việc đang chạy lúc người dùng đóng app; `boc_tach` = (file đã xong, tổng file của lần chạy).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ViecDangChay {
    /// Đang chọn file / xuất / nhập phiên làm việc.
    pub(super) phien: bool,
    pub(super) dem: bool,
    pub(super) phan_tich: bool,
    pub(super) tach: bool,
    pub(super) muc_luc: bool,
    pub(super) boc_tach: Option<(usize, usize)>,
    pub(super) xoa_ghim: bool,
    /// Đang quét hoặc ghi PDF.
    pub(super) scan_canon: bool,
    pub(super) ky_so: bool,
    /// Đang ghi gói SIP (quét kiểm tra chỉ đọc nên không tính).
    pub(super) dong_goi: bool,
}

impl ViecDangChay {
    /// Câu mô tả cho hộp hỏi khi đóng; `None` = không có gì đang chạy → đóng luôn.
    pub(super) fn mo_ta(&self) -> Option<String> {
        if self.phien {
            return Some("xuất / nhập phiên làm việc — chờ xong".into());
        }
        if let Some((xong, tong)) = self.boc_tach {
            return Some(format!("bóc tách {xong}/{tong} file — file đang đọc dở sẽ mất, lượt gọi mô hình đã tốn"));
        }
        [(self.tach, "tách văn bản"), (self.muc_luc, "sinh mục lục"), (self.xoa_ghim, "xoá ghim — file đang làm dở không ghi"), (self.scan_canon, "quét hoặc ghi PDF — trang đã quét còn giữ trong lô tạm"), (self.ky_so, "ký số — file đang ký dở không ghi"), (self.dong_goi, "đóng gói SIP — gói đang ghi dở bị huỷ, gói đã xong vẫn giữ"), (self.phan_tich, "phân tích"), (self.dem, "đếm trang")]
            .into_iter()
            .find(|(co, _)| *co)
            .map(|(_, chu)| chu.to_string())
    }
}

impl UngDungChinh {
    /// Việc đang chạy ở mọi màn (đóng app lúc này thì phần dở dang bị mất).
    pub(super) fn viec_dang_chay(&self) -> ViecDangChay {
        ViecDangChay {
            phien: self.hop_phien.dang_chay(),
            dem: self.dem.dang_dem.is_some(),
            phan_tich: self.tach.dang_chay() && !self.tach.dang_tach(),
            tach: self.tach.dang_tach(),
            muc_luc: self.muc_luc.dang_chay(),
            boc_tach: self.boc_tach.tien_do_chay(),
            xoa_ghim: self.xoa_ghim.dang_chay(),
            scan_canon: self.scan_canon.dang_ban(),
            // Đang nhập PIN / mở khoá token: chưa ghi file nào, đóng app không cần hỏi
            ky_so: self.ky_so.dang_ghi_file(),
            dong_goi: self.dong_goi.dang_goi(),
        }
    }

    /// Hỏi Thoát luôn / Huỷ khi đóng app lúc đang chạy (Đếm, Phân tích, Tách, Mục lục, Bóc tách).
    pub(super) fn hop_hoi_dong_chay(&mut self, ctx: &egui::Context) {
        if !self.hoi_dong_chay {
            return;
        }
        let mut chon = None;
        use crate::giao_dien::khung_hop as kh;
        let viec = self.viec_dang_chay().mo_ta().unwrap_or_else(|| "xử lý".into());
        kh::hop(ctx, "hoi_dong_chay", 360.0, "Đang xử lý", |ui| {
            let khuyen = if self.hop_phien.dang_chay() { "nên đợi xong rồi mới thoát" } else { "nên bấm *Dừng*, đợi xong rồi mới thoát" };
            kh::than_chu(ui, &format!("Đang {viec}. Thoát ngay thì phần đang làm dở sẽ mất; {khuyen}."));
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(kh::nut_chan_mau("Thoát luôn", DO)).clicked() {
                        chon = Some(true);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        chon = Some(false);
                    }
                });
            });
        });
        if let Some(thoat) = chon {
            self.hoi_dong_chay = false;
            if thoat && self.tach.chua_luu() {
                // Còn nhãn Tách chưa lưu: hỏi Lưu / Bỏ / Huỷ tiếp, không đóng thẳng
                self.hoi_dong = true;
            } else if thoat {
                self.cho_dong = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub(super) fn hop_hoi_dong(&mut self, ctx: &egui::Context) {
        if !self.hoi_dong {
            return;
        }
        let mut chon = None;
        use crate::giao_dien::khung_hop as kh;
        kh::hop(ctx, "hoi_dong", 340.0, "Nhãn chưa lưu", |ui| {
            kh::than_chu(ui, "Có thay đổi nhãn chưa ghi vào index_and_blank.txt. Lưu trước khi đóng?");
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(kh::nut_chan_mau("Lưu", XANH_LA)).clicked() {
                        chon = Some(1);
                    }
                    if ui.add(kh::nut_chan("Bỏ")).clicked() {
                        chon = Some(2);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        chon = Some(0);
                    }
                });
            });
        });
        if let Some(c) = chon {
            self.hoi_dong = false;
            if c > 0 {
                if c == 1 {
                    self.tach.luu_nhan();
                }
                self.cho_dong = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Có chức năng nào đang chạy: khoá menu chuyển màn. Gồm cả Ký số đang chờ nhập PIN / mở khoá token và Đóng gói SIP đang quét (chưa ghi
    /// file nào), nên không dùng để hỏi khi đóng app — xem `co_viec_do_dang`.
    pub(super) fn dang_chay(&self) -> bool {
        self.co_viec_do_dang() || self.ky_so.dang_chay() || self.dong_goi.dang_chay()
    }

    /// Có việc đang ghi dở (đóng app lúc này thì mất phần dở dang): một nguồn với hộp hỏi khi đóng.
    pub(super) fn co_viec_do_dang(&self) -> bool {
        self.viec_dang_chay().mo_ta().is_some()
    }
}
