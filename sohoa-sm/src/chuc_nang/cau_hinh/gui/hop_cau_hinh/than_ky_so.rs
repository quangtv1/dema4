//! Thân chức năng Ký số trong trang Cấu hình: mặc định khi ký (ghi ra, trang ký, vị trí dấu, áp dụng), dấu và thông
//! tin hiển thị, dấu thời gian, số file chuẩn bị song song, module PKCS#11 thêm (macOS) và mã PIN.

use eframe::egui;

use super::super::{dong, goi_y, the};
use super::HopCauHinh;
use crate::chuc_nang::ky_so::core::cau_hinh::{tsa_hop_le, OutputMode, SignatureMode, TrangMacDinh, SONG_SONG_KHOANG, TSA_MAC_DINH};
use crate::chuc_nang::ky_so::core::hang_so::appearance as ap;
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor;
use crate::chuc_nang::ky_so::core::hang_so::appearance::FONT_FAMILIES;
use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::font_co_tren_may;
use crate::giao_dien::chu_de::DO;
use crate::giao_dien::khung_hop as kh;

/// Nơi lưu mã PIN theo hệ điều hành, để giải thích cho người dùng.
const NOI_LUU_PIN: &str = if cfg!(windows) {
    "Mã PIN chỉ được lưu khi bật \"Nhớ mã PIN\", mã hoá bằng DPAPI: chỉ tài khoản Windows này trên máy này đọc được."
} else {
    "Mã PIN chỉ được lưu khi bật \"Nhớ mã PIN\", trong Keychain của tài khoản macOS này."
};

impl HopCauHinh {
    pub(super) fn tab_ky_so(&mut self, ui: &mut egui::Ui) {
        let ks = &mut self.nhap.ky_so;
        the(ui, "Mặc định khi ký", Some("Áp cho mỗi lần mở thư mục ở màn Ký số; vẫn đổi được ngay trên màn."), None, |ui| {
            /// Một dòng "nhãn + ô chọn" của thẻ.
            fn chon<T: PartialEq + Copy>(ui: &mut egui::Ui, nhan: &str, gia_tri: &mut T, cac: &[(T, &str)]) {
                dong(
                    ui,
                    true,
                    |ui| {
                        ui.label(nhan);
                    },
                    |ui| {
                        let hien = cac.iter().find(|(v, _)| v == gia_tri).map_or("", |(_, t)| *t);
                        egui::ComboBox::from_id_salt(("ks_mac_dinh", nhan))
                            .selected_text(hien)
                            .width(crate::giao_dien::chu_de::khung(220.0))
                            .show_ui(ui, |ui| {
                                for (v, t) in cac {
                                    ui.selectable_value(gia_tri, *v, *t);
                                }
                            })
                            .response
                            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, nhan));
                    },
                );
            }
            // Kiểu Thư mục chọn ở màn Ký số (cần hộp chọn thư mục); ở đây chỉ hiện khi đã chọn thư mục đích
            if ks.thu_muc_dich.trim().is_empty() {
                chon(ui, "Ghi ra", &mut ks.ra, &[(OutputMode::Beside, "Cạnh gốc (thêm _signed)"), (OutputMode::Overwrite, "Ghi đè file gốc")]);
            } else {
                chon(ui, "Ghi ra", &mut ks.ra, &[(OutputMode::Beside, "Cạnh gốc (thêm _signed)"), (OutputMode::Overwrite, "Ghi đè file gốc"), (OutputMode::Folder, "Thư mục đã chọn")]);
            }
            if ks.ra == OutputMode::Overwrite {
                goi_y(ui, "Ghi đè thay file gốc bằng bản đã ký và không giữ bản sao; màn Ký số hỏi lại trước lần ghi đè đầu tiên.", Some(DO));
            }
            chon(ui, "Trang ký", &mut ks.dau_trang, &[(TrangMacDinh::TuChon, "Tự chọn"), (TrangMacDinh::Cuoi, "Trang cuối"), (TrangMacDinh::Dau, "Trang đầu")]);
            chon(
                ui,
                "Vị trí dấu",
                &mut ks.dau_goc,
                &[(None, "Tự do"), (Some(Anchor::Tl), "Trên trái"), (Some(Anchor::Tr), "Trên phải"), (Some(Anchor::Bl), "Dưới trái"), (Some(Anchor::Br), "Dưới phải")],
            );
            chon(ui, "Áp dụng", &mut ks.dau_rieng, &[(true, "Riêng từng file"), (false, "Tất cả danh sách file")]);
        });

        the(ui, "Dấu thời gian", Some("Máy chủ dấu thời gian (RFC 3161) cấp thời điểm ký có giá trị pháp lý cho từng chữ ký."), None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Máy chủ TSA");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let rong = ui.available_width() - 72.0 - 8.0;
                    ui.add(kh::o_nhap(&mut ks.tsa).desired_width(rong)).on_hover_text("Địa chỉ máy chủ dấu thời gian, bắt đầu bằng http:// hoặc https://");
                    if ui.add(kh::nut_chan("Mặc định")).on_hover_text("Về máy chủ của Ban Cơ yếu Chính phủ").clicked() {
                        ks.tsa = TSA_MAC_DINH.into();
                    }
                },
            );
            if tsa_hop_le(&ks.tsa) {
                goi_y(ui, &format!("Mặc định: Ban Cơ yếu Chính phủ ({TSA_MAC_DINH})."), None);
            } else {
                goi_y(ui, "Địa chỉ phải bắt đầu bằng http:// hoặc https://; nếu để vậy, khi Lưu sẽ dùng địa chỉ mặc định.", Some(DO));
            }
        });

        the(ui, "Dấu và thông tin", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Hiển thị");
                },
                |ui| {
                    let ten = |k: SignatureMode| match k {
                        SignatureMode::ImageAndText => "Dấu và thông tin",
                        SignatureMode::Image => "Chỉ dấu",
                        SignatureMode::Text => "Chỉ thông tin",
                        SignatureMode::Hidden => "Ẩn hết",
                    };
                    egui::ComboBox::from_id_salt("ks_cau_hinh_hien_thi")
                        .selected_text(ten(ks.hien_thi))
                        .width(crate::giao_dien::chu_de::khung(220.0))
                        .show_ui(ui, |ui| {
                            for k in [SignatureMode::ImageAndText, SignatureMode::Image, SignatureMode::Text, SignatureMode::Hidden] {
                                ui.selectable_value(&mut ks.hien_thi, k, ten(k));
                            }
                        })
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Hiển thị"));
                },
            );
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Cỡ chữ (pt)");
                },
                |ui| {
                    let r = ui.add(egui::DragValue::new(&mut ks.co_chu).range(ap::MIN_FONT_SIZE_PT..=ap::MAX_FONT_SIZE_PT).speed(0.1).max_decimals(1));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Cỡ chữ"));
                },
            );
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Font");
                },
                |ui| {
                    egui::ComboBox::from_id_salt("ks_font")
                        .selected_text(ks.font.clone())
                        .width(crate::giao_dien::chu_de::khung(220.0))
                        .show_ui(ui, |ui| {
                            for f in FONT_FAMILIES {
                                ui.selectable_value(&mut ks.font, f.to_owned(), f);
                            }
                        })
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Font"));
                },
            );
            if font_co_tren_may(&ks.font) {
                goi_y(ui, "Font của máy được nhúng một phần vào chữ ký hiển thị.", None);
            } else {
                goi_y(ui, "Font này không có trên máy: Ký số sẽ báo lỗi trước khi chạy lô. Chọn font khác hoặc cài font.", Some(DO));
            }
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Lý do ký");
                },
                |ui| {
                    ui.add(kh::o_nhap(&mut ks.ly_do).desired_width(ui.available_width()).hint_text("trống = không ghi lý do")).on_hover_text("Lý do ký (Reason) ghi trong chữ ký");
                },
            );
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Nơi ký");
                },
                |ui| {
                    ui.add(kh::o_nhap(&mut ks.noi_ky).desired_width(ui.available_width()).hint_text("trống = không ghi nơi ký")).on_hover_text("Nơi ký (Location) ghi trong chữ ký");
                },
            );
        });

        the(ui, "Chứng thư số", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Danh sách");
                },
                |ui| {
                    ui.checkbox(&mut ks.chi_ca_viet_nam, "Chỉ hiện chứng thư do CA Việt Nam cấp")
                        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, ks.chi_ca_viet_nam, "Chỉ hiện CA Việt Nam"));
                },
            );
            goi_y(ui, "Chứng thư khác vẫn nằm trong mục \"Chứng thư khác\" của popup Sửa dấu và kết nối.", None);
        });

        the(ui, "Hiệu năng", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Số file song song");
                },
                |ui| {
                    let r = ui.add(egui::DragValue::new(&mut ks.song_song).range(SONG_SONG_KHOANG.0..=SONG_SONG_KHOANG.1).speed(0.1));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Số file song song"));
                },
            );
            goi_y(ui, "Số file chuẩn bị cùng lúc (đọc, dựng khối chữ ký). Token chỉ ký từng lệnh một nên tăng số này không làm ký nhanh hơn nhiều.", None);
        });

        if cfg!(target_os = "macos") {
            the(ui, "Module PKCS#11 (macOS)", Some("Thêm đường dẫn thư viện của token nếu không nằm ở chỗ cài mặc định của bit4id / SafeNet / VNPT-CA (ví dụ token Viettel-CA)."), None, |ui| {
                dong(
                    ui,
                    true,
                    |ui| {
                        ui.label("Đường dẫn thêm");
                    },
                    |ui| {
                        ui.add(kh::o_nhap(&mut ks.pkcs11_them).desired_width(ui.available_width()).hint_text("/đường/dẫn/libxxx.dylib")).on_hover_text("Nhiều đường dẫn ngăn bằng dấu ;");
                    },
                );
                goi_y(ui, "Nhiều đường dẫn ngăn bằng dấu ;. Có hiệu lực khi mở lại màn Ký số.", None);
            });
        }

        let mut xoa_pin = false;
        the(ui, "Mã PIN", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Nhớ mã PIN");
                },
                |ui| {
                    super::super::cong_tac(ui, &mut ks.nho_pin, "Nhớ mã PIN");
                    ui.label("Lưu mã PIN sau khi ký được");
                },
            );
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Mã PIN đã lưu");
                },
                |ui| {
                    xoa_pin = ui.add(kh::nut_chan("Xoá PIN đã lưu")).on_hover_text("Xoá mọi mã PIN đã lưu; lần ký sau sẽ hỏi lại").clicked();
                },
            );
            goi_y(ui, NOI_LUU_PIN, None);
            goi_y(ui, "Chỉ bật \"Nhớ mã PIN\" trên máy dùng riêng: ai đăng nhập được tài khoản này đều ký được mà không cần PIN.", None);
        });
        if xoa_pin {
            match self.kho_pin.xoa_het() {
                Ok(0) => self.bao("Không có mã PIN nào được lưu."),
                Ok(n) => self.bao(format!("Đã xoá {n} mã PIN đã lưu.")),
                Err(e) => self.bao(format!("Không xoá được mã PIN đã lưu: {e}")),
            }
        }
    }
}
