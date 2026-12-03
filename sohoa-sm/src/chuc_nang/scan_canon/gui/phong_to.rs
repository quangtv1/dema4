//! Phóng to một trang: nạp JPEG gốc ở luồng nền, thu về cỡ vừa màn hình rồi dựng texture lớn.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, Color32};

use super::font;
use crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang;
use crate::chuc_nang::scan_canon::core::trang::giai_jpeg;

/// Cạnh dài tối đa của ảnh phóng to (điểm ảnh).
const CANH_TOI_DA: usize = 1800;

pub(super) struct PhongTo {
    pub so: u32,
    tex: Option<(u32, egui::TextureHandle)>,
    nhan: Option<(u32, Receiver<Result<egui::ColorImage, String>>)>,
    loi: Option<(u32, String)>,
}

fn nap_anh(duong_dan: &Path) -> Result<egui::ColorImage, String> {
    let bytes = std::fs::read(duong_dan).map_err(|e| e.to_string())?;
    let mut anh = giai_jpeg(&bytes)?;
    let lon = anh.rong.max(anh.cao);
    if lon > CANH_TOI_DA {
        anh = anh.thu_nho(CANH_TOI_DA as f32 / lon as f32);
    }
    Ok(egui::ColorImage::from_rgb([anh.rong, anh.cao], &anh.du_lieu))
}

impl PhongTo {
    pub fn moi(so: u32) -> Self {
        Self { so, tex: None, nhan: None, loi: None }
    }

    fn bat_dau_nap(&mut self, ctx: &egui::Context, thu_muc: &Path) {
        let (gui, nhan) = channel();
        let (duong_dan, ctx, so): (PathBuf, _, _) = (thu_muc.join(ten_tep_trang(self.so)), ctx.clone(), self.so);
        self.nhan = Some((so, nhan));
        std::thread::spawn(move || {
            let _ = gui.send(nap_anh(&duong_dan));
            ctx.request_repaint();
        });
    }

    /// Nhận ảnh đã nạp xong.
    pub fn nhan(&mut self, ctx: &egui::Context) {
        let Some((so, n)) = &self.nhan else { return };
        let so = *so;
        if let Ok(kq) = n.try_recv() {
            self.nhan = None;
            match kq {
                Ok(anh) => self.tex = Some((so, ctx.load_texture(format!("sc_phong_to_{so}"), anh, egui::TextureOptions::LINEAR))),
                Err(e) => self.loi = Some((so, e)),
            }
        }
    }

    /// Vẽ hộp; trả về `true` khi đóng. `ds_so` = các số trang theo thứ tự lô (cho mũi tên trái / phải).
    pub fn ve(&mut self, ctx: &egui::Context, thu_muc: &Path, ds_so: &[u32]) -> bool {
        let Some(vi_tri) = ds_so.iter().position(|&s| s == self.so) else { return true };
        let (truoc, sau) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
        if truoc && vi_tri > 0 {
            self.so = ds_so[vi_tri - 1];
        } else if sau && vi_tri + 1 < ds_so.len() {
            self.so = ds_so[vi_tri + 1];
        }
        let da_co = self.tex.as_ref().is_some_and(|t| t.0 == self.so) || self.loi.as_ref().is_some_and(|l| l.0 == self.so);
        if !da_co && !self.nhan.as_ref().is_some_and(|(s, _)| *s == self.so) {
            self.bat_dau_nap(ctx, thu_muc);
        }
        let kich = ctx.content_rect().size() * 0.86;
        let khung = egui::Frame::new().fill(Color32::from_rgb(0x2b, 0x2d, 0x31)).corner_radius(6).inner_margin(egui::Margin::same(10));
        let mut dong = false;
        let vi_tri_moi = ds_so.iter().position(|&s| s == self.so).map_or(0, |v| v + 1);
        let ph = egui::Modal::new(egui::Id::NULL.with("sc_phong_to")).frame(khung).backdrop_color(Color32::from_black_alpha(140)).show(ctx, |ui| {
            ui.set_min_size(egui::vec2(260.0, 160.0));
            match (&self.tex, &self.loi) {
                (Some((s, t)), _) if *s == self.so => {
                    let goc = t.size_vec2();
                    let ty_le = (kich.x / goc.x).min((kich.y - crate::giao_dien::chu_de::co(30.0)) / goc.y).min(1.0);
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), goc * ty_le)));
                }
                (_, Some((s, e))) if *s == self.so => {
                    ui.label(egui::RichText::new(format!("Không mở được trang: {e}")).color(Color32::from_rgb(0xfc, 0xa5, 0xa5)));
                }
                _ => {
                    ui.add_space(60.0);
                    ui.vertical_centered(|ui| ui.label(egui::RichText::new("Đang nạp ảnh…").color(Color32::from_gray(0xd1))));
                }
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("Trang {vi_tri_moi} / {}  ·  ← → đổi trang  ·  Esc đóng", ds_so.len())).font(font(12.0, false)).color(Color32::from_gray(0xd1)));
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                dong = true;
            }
        });
        dong || ph.should_close()
    }
}
