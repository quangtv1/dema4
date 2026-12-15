//! Nguồn văn bản từ Kho S3 / Google Cloud Storage trên màn Bóc tách: menu chọn nguồn, ô đường dẫn `s3://…`, nút Đồng bộ
//! (liệt kê + tải PDF về bộ đệm ở luồng nền, có tiến độ, Dừng được) và dòng trạng thái ở thanh đáy. Sau khi đồng bộ,
//! bộ đệm được mở như một thư mục máy nên mọi bước sau (đọc, kho kết quả theo id, sửa tay) dùng lại nguyên luồng cũ.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;

use super::kieu_red_hat::ChuDay;
use super::ManBocTach;
use crate::chuc_nang::boc_tach::core::nguon_s3::{self, DongBoNen, KetQuaDongBo, SuKienDongBo, TienDoDongBo};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chung::luu_tru_s3::bi_mat::{self, KhoBiMat};
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap, NguonKho};
use crate::chung::luu_tru_s3::s3::KhachS3;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::duyet::{HopDuyet, KetQuaDuyet};

/// Đồng bộ đang chạy.
pub(crate) struct DongBoKho {
    nen: DongBoNen,
    tien_do: Option<TienDoDongBo>,
    thu_muc: PathBuf,
}

impl DongBoKho {
    /// Yêu cầu dừng đồng bộ (luồng nền dừng sau tệp đang tải).
    pub(crate) fn huy(&self) {
        self.nen.huy();
    }
}

/// Kết quả lần đồng bộ gần nhất, hiện ở thanh đáy.
pub(crate) enum KetQuaKho {
    Xong(KetQuaDongBo),
    /// Không đồng bộ được (câu báo cho người dùng).
    Loi(String),
}

/// Hộp về kho đang mở trên màn Bóc tách.
pub(crate) enum HopKho {
    DangNhap(HopDangNhap),
    Duyet(HopDuyet),
    /// Chọn nơi đẩy kết quả lên (kho, bucket, thư mục).
    NoiKetQua(HopDuyet),
}

impl ManBocTach {
    /// Kho bí mật của hệ điều hành (nạp lần đầu dùng).
    pub(super) fn kho_bi_mat(&mut self) -> Arc<dyn KhoBiMat> {
        Arc::clone(self.kho_bi_mat.get_or_insert_with(bi_mat::kho_he_thong))
    }

    #[cfg(test)]
    pub(crate) fn dat_kho_bi_mat(&mut self, kho: Arc<dyn KhoBiMat>) {
        self.kho_bi_mat = Some(kho);
    }

    /// Kho và thư mục của nguồn đang dùng (`None` = nguồn Máy tính, hoặc kho đã đăng xuất).
    pub(crate) fn nguon_dang_dung<'a>(&'a self, cfg: &'a CauHinhBocTach) -> Option<(&'a KhoDangNhap, &'a NguonKho)> {
        let n = self.nguon.as_ref()?;
        Some((cfg.kho.iter().find(|k| k.ma == n.ma_kho)?, n))
    }

    /// Chữ ở ô đường dẫn khi nguồn là kho: `s3://bucket/tiền-tố`; chưa chọn thư mục → rỗng.
    pub(crate) fn duong_dan_kho(&self, cfg: &CauHinhBocTach) -> String {
        match self.nguon_dang_dung(cfg) {
            Some((k, n)) if !n.bucket.trim().is_empty() => nguon_s3::duong_dan_hien(k.loai, &k.dich_nguon(n)),
            _ => String::new(),
        }
    }

    /// Ô đường dẫn đầu vào khi nguồn là kho: gõ tay được (Enter để mở), nút "Đổi…" ở cuối ô mở hộp duyệt kho.
    /// `vung` là chỗ cho ô gõ (đã trừ chỗ nút); trả rect nút "Đổi…" đã vẽ để ô vẽ khung bao quanh.
    /// `kieu_rh`: ô không khung, chữ Red Hat (khung vẽ ngoài); không thì ô có khung của bố cục cổ điển.
    pub(crate) fn o_duong_dan_kho(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, kieu_rh: bool, vung: egui::Rect, nut: Option<egui::Rect>, nhan: Option<egui::Id>) {
        let mut chu = self.go_kho.clone().unwrap_or_else(|| self.duong_dan_kho(cfg));
        let mut o_go = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let go = egui::TextEdit::singleline(&mut chu).desired_width(vung.width());
        let go = if kieu_rh {
            go.frame(egui::Frame::NONE).font(crate::giao_dien::rh::chu(13.5)).min_size(vung.size()).align(egui::Align2::LEFT_CENTER)
        } else {
            go.margin(egui::Margin { left: 8, ..crate::giao_dien::widget::LE_O_CO_NUT_XOA })
        };
        let go = if self.loi_go_kho.is_some() { go.text_color(crate::giao_dien::rh::DO) } else { go };
        let mut ph = o_go.add(go.hint_text(if cfg.kho.is_empty() { "Đăng nhập kho ở ô Nguồn văn bản" } else { "Gõ s3://bucket/thư-mục rồi Enter, hoặc bấm Đổi…" }));
        if let Some(id) = nhan {
            ph = ph.labelled_by(id);
        }
        self.dang_go = ph.has_focus();
        if ph.changed() {
            self.go_kho = Some(chu.clone());
        }
        if ph.lost_focus() {
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.nhan_go_kho(cfg, ui.ctx());
            } else if self.loi_go_kho.is_none() {
                // Bỏ dở (không Enter): hiện lại đường dẫn đang dùng
                self.go_kho = None;
            }
        }
        let Some(r) = nut else { return };
        let ma = self.nguon.as_ref().map(|n| n.ma_kho.clone());
        let bat = !self.dang_chay() && !self.dang_dong_bo() && ma.is_some();
        if ui.put(r, egui::Button::new("Đổi…")).on_hover_text("Chọn bucket / thư mục khác trên kho").interact(egui::Sense::click()).clicked() && bat {
            if let Some(ma) = ma {
                self.mo_hop_duyet(cfg, &ma);
            }
        }
    }

    /// Có nút "Đổi…" ở cuối ô đường dẫn (nguồn kho đã có thư mục).
    pub(crate) fn co_nut_doi_kho(&self, cfg: &CauHinhBocTach) -> bool {
        self.la_kho && !self.duong_dan_kho(cfg).is_empty()
    }

    /// Enter ở ô đường dẫn kho: đọc `s3://bucket/thư-mục` rồi mở (đồng bộ) thư mục đó; sai thì báo đỏ ở thanh đáy.
    pub(crate) fn nhan_go_kho(&mut self, cfg: &mut CauHinhBocTach, ctx: &egui::Context) {
        let Some(chu) = self.go_kho.clone() else { return };
        let Some((kho, cu)) = self.nguon_dang_dung(cfg).map(|(k, n)| (k.clone(), n.clone())) else { return };
        match doc_duong_dan_kho(&kho, &chu, &cu) {
            Ok(n) if n.bucket == cu.bucket && n.tien_to == cu.tien_to => {
                self.go_kho = None;
                self.loi_go_kho = None;
            }
            Ok(n) => self.chon_nguon_kho(n, cfg, ctx),
            Err(e) => self.loi_go_kho = Some(e),
        }
    }

    /// Chữ ở ô chọn Nguồn văn bản: "Máy tính" hoặc tên kho.
    pub(crate) fn ten_nguon(&self, cfg: &CauHinhBocTach) -> String {
        self.nguon_dang_dung(cfg).map_or_else(|| "Máy tính".to_string(), |(k, _)| k.ten.clone())
    }

    pub(crate) fn dang_dong_bo(&self) -> bool {
        self.dong_bo.is_some()
    }

    /// Hộp về kho đang mở: "dang_nhap", "duyet" hoặc "" (cho test giao diện).
    #[cfg(test)]
    pub(crate) fn ten_hop_kho(&self) -> &'static str {
        match &self.hop_kho {
            Some(HopKho::DangNhap(_)) => "dang_nhap",
            Some(HopKho::Duyet(_)) => "duyet",
            Some(HopKho::NoiKetQua(_)) => "noi_ket_qua",
            None => "",
        }
    }

    /// Đặt nguồn kho như sau khi chọn thư mục (cho test giao diện; không đồng bộ).
    #[cfg(test)]
    pub(crate) fn thu_dat_nguon(&mut self, n: NguonKho) {
        self.nguon = Some(n);
        self.la_kho = true;
    }

    /// Mở hộp đăng nhập kho.
    pub(crate) fn mo_hop_dang_nhap(&mut self) {
        self.hop_kho = Some(HopKho::DangNhap(HopDangNhap::moi()));
    }

    /// Mở hộp duyệt thư mục của kho mã `ma` (ở thư mục dùng lần trước). Kho không còn thì không làm gì.
    pub(crate) fn mo_hop_duyet(&mut self, cfg: &CauHinhBocTach, ma: &str) {
        let Some(kho) = cfg.kho.iter().find(|k| k.ma == ma).cloned() else { return };
        let bm = self.kho_bi_mat();
        // Chưa có khoá: mở hộp "Kết nối" điền sẵn thay vì báo lỗi
        if !kdn::trang_thai_khoa(&*bm, &kho).co() {
            self.hop_kho = Some(HopKho::DangNhap(HopDangNhap::ket_noi(&kho, &*bm)));
            return;
        }
        let khoa = kdn::doc_khoa(&*bm, &kho);
        self.hop_kho = Some(HopKho::Duyet(HopDuyet::moi(kho, khoa)));
    }

    /// Mục của ô chọn Nguồn văn bản: Máy tính, các kho đã đăng nhập (chọn là mở hộp duyệt), "+ Đăng nhập kho…", Google Drive.
    pub(crate) fn menu_nguon(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) {
        let ranh = self.dong_bo.is_none();
        if ui.add_enabled(ranh, egui::Button::selectable(self.nguon.is_none(), "Máy tính")).clicked() && self.nguon.is_some() {
            self.doi_nguon(ui.ctx());
        }
        if !cfg.kho.is_empty() {
            ui.separator();
        }
        let bm = self.kho_bi_mat();
        let dang_dung = self.nguon.as_ref().map(|n| n.ma_kho.as_str());
        // Kho chia nhóm theo loại, mỗi kho hai dòng: tên và "máy chủ · …7XQ2 · trạng thái khoá"
        let mo = crate::giao_dien::kho_dam_may::danh_sach_menu_kho(ui, &cfg.kho, dang_dung, ranh, &*bm);
        ui.separator();
        if ui.add_enabled(ranh, egui::Button::new("+ Đăng nhập kho…")).clicked() {
            self.mo_hop_dang_nhap();
        }
        // Giữ chỗ cho nguồn sau: dùng thư mục Google Drive for Desktop ở nguồn Máy tính trong lúc chờ
        ui.add_enabled(false, egui::Button::selectable(false, "Google Drive (Sắp có)")).on_disabled_hover_text("Có ở bản sau: dùng thư mục Google Drive for Desktop ở nguồn Máy tính");
        if let Some(ma) = mo {
            self.mo_hop_duyet(cfg, &ma);
        }
    }

    /// Đổi về nguồn Máy tính: bỏ thư mục và danh sách file của nguồn cũ.
    fn doi_nguon(&mut self, ctx: &egui::Context) {
        self.go_kho = None;
        self.loi_go_kho = None;
        self.nguon = None;
        self.la_kho = false;
        self.ket_qua_kho = None;
        self.quet_thu_muc(String::new(), ctx);
    }

    /// Chọn thư mục trên kho làm nguồn: nhớ làm "lần dùng cuối" của kho rồi đồng bộ về bộ đệm.
    pub(crate) fn chon_nguon_kho(&mut self, n: NguonKho, cfg: &mut CauHinhBocTach, ctx: &egui::Context) {
        let Some(kho) = cfg.kho.iter_mut().find(|k| k.ma == n.ma_kho) else { return };
        kho.lan_cuoi = Some(n.vi_tri());
        self.go_kho = None;
        self.loi_go_kho = None;
        self.nguon = Some(n);
        self.la_kho = true;
        self.ket_qua_kho = None;
        self.quet_thu_muc(String::new(), ctx);
        self.bam_dong_bo(cfg, ctx);
    }

    /// Mở lại một thư mục đã dùng (Làm tiếp gần đây): nguồn là đúng kho + bucket + thư mục đó, bộ đệm mở ngay như thư mục
    /// máy (không đồng bộ lại cho tới khi bấm Đồng bộ). Kho đã đăng xuất thì ở nguồn Máy tính (bộ đệm vẫn mở được).
    pub(crate) fn mo_nguon_gan_day(&mut self, nguon: Option<&NguonKho>, cfg: &CauHinhBocTach) {
        self.nguon = nguon.filter(|n| cfg.kho.iter().any(|k| k.ma == n.ma_kho)).cloned();
        self.la_kho = self.nguon.is_some();
        self.ket_qua_kho = None;
    }

    /// Vẽ hộp về kho đang mở. Trả `true` khi cấu hình đổi (thêm kho, nhớ thư mục) cần ghi.
    pub(crate) fn ve_hop_kho(&mut self, ctx: &egui::Context, cfg: &mut CauHinhBocTach) -> bool {
        let Some(hop) = self.hop_kho.take() else { return false };
        let mut cfg_doi = false;
        let tiep = match hop {
            HopKho::DangNhap(mut h) => {
                let bm = self.kho_bi_mat();
                match h.ve(ctx, &bm, &cfg.kho) {
                    KetQuaDangNhap::Mo => Some(HopKho::DangNhap(h)),
                    KetQuaDangNhap::Huy | KetQuaDangNhap::Xong => None,
                    KetQuaDangNhap::DaLuu(k) => {
                        // Lưu kho ngay; hộp ở lại hiện kết quả kết nối
                        cfg_doi = true;
                        match cfg.kho.iter_mut().find(|x| x.ma == k.ma) {
                            Some(x) => *x = k,
                            None => cfg.kho.push(k),
                        }
                        Some(HopKho::DangNhap(h))
                    }
                    KetQuaDangNhap::Duyet(ma) => {
                        self.mo_hop_duyet(cfg, &ma);
                        self.hop_kho.take()
                    }
                }
            }
            HopKho::Duyet(mut h) => match h.ve(ctx) {
                KetQuaDuyet::Mo => Some(HopKho::Duyet(h)),
                KetQuaDuyet::Huy => {
                    self.cho_nhanh.kho = false;
                    None
                }
                // Chế độ Mặc định: thư mục trên kho thành nguồn duy nhất (lưu vào Cấu hình, màn tự nạp lại)
                KetQuaDuyet::Chon(n) if std::mem::take(&mut self.cho_nhanh.kho) => {
                    cfg.profile_nhanh.nguon = vec![crate::chuc_nang::boc_tach::core::profile::NguonProfile::moi(crate::chuc_nang::boc_tach::core::profile::ViTriNguon::Kho(n))];
                    cfg_doi = true;
                    None
                }
                KetQuaDuyet::Chon(n) => {
                    cfg_doi = true;
                    self.chon_nguon_kho(n, cfg, ctx);
                    None
                }
                KetQuaDuyet::NoiLuu(_) => None,
            },
            HopKho::NoiKetQua(mut h) => match h.ve(ctx) {
                KetQuaDuyet::Mo => Some(HopKho::NoiKetQua(h)),
                KetQuaDuyet::NoiLuu(n) => {
                    cfg.noi_ket_qua = Some(n);
                    cfg_doi = true;
                    self.len_bucket_lai();
                    None
                }
                KetQuaDuyet::Huy | KetQuaDuyet::Chon(_) => None,
            },
        };
        if self.hop_kho.is_none() {
            self.hop_kho = tiep;
        }
        cfg_doi
    }

    /// Bấm nút Đồng bộ (đang đồng bộ: Dừng).
    pub(crate) fn bam_dong_bo(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if let Some(d) = &self.dong_bo {
            d.nen.huy();
            return;
        }
        if self.dang_chay() {
            return;
        }
        let Some((kho, nguon)) = self.nguon_dang_dung(cfg).map(|(k, n)| (k.clone(), n.clone())) else { return };
        let dich = kho.dich_nguon(&nguon);
        if dich.bucket.trim().is_empty() {
            self.ket_qua_kho = Some(KetQuaKho::Loi("Nguồn trên kho chưa có thư mục: sửa profile ở Cấu hình › Bóc tách".into()));
            return;
        }
        let bm = self.kho_bi_mat();
        let Some(khoa) = kdn::doc_khoa(&*bm, &kho) else {
            self.ket_qua_kho = Some(KetQuaKho::Loi("Kho này chưa có khoá truy cập: đăng nhập lại ở Cấu hình › Kho đám mây".into()));
            return;
        };
        let khach = match KhachS3::tu_cau_hinh(kho.loai, &dich, &khoa, false) {
            Ok(k) => k,
            Err(e) => {
                self.ket_qua_kho = Some(KetQuaKho::Loi(e.chu()));
                return;
            }
        };
        let thu_muc = nguon_s3::thu_muc_bo_dem(crate::chung::du_lieu_an::goc_du_lieu(), kho.loai, &dich);
        // Bucket luôn public: chỉ liệt kê, mô hình đọc thẳng URL công khai của từng file — không tải PDF về máy
        self.ket_qua_kho = None;
        let goc = nguon_s3::goc_url_cong_khai(kho.loai, &dich);
        self.quet_url(thu_muc, khach, dich.bucket.trim().to_string(), goc, ctx);
    }

    /// Nhận tiến độ / kết quả đồng bộ; xong thì mở bộ đệm như một thư mục máy.
    pub(crate) fn nhan_dong_bo(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        loop {
            let Some(d) = &mut self.dong_bo else { return };
            match d.nen.nhan.try_recv() {
                Ok(SuKienDongBo::TienDo(t)) => d.tien_do = Some(t),
                Ok(SuKienDongBo::Xong(kq)) => {
                    let Some(d) = self.dong_bo.take() else { return };
                    let thu_muc = d.thu_muc;
                    let mo = match kq {
                        Ok(kq) => {
                            self.ket_qua_kho = Some(KetQuaKho::Xong(kq));
                            true
                        }
                        Err(e) => {
                            // Không liệt kê được (mất mạng, sai khoá…): bộ đệm cũ vẫn làm việc được
                            let co_cu = thu_muc.is_dir();
                            let them = if co_cu { " Đang dùng bản đã tải trước đó." } else { "" };
                            self.ket_qua_kho = Some(KetQuaKho::Loi(format!("{}{them}", e.chu())));
                            co_cu
                        }
                    };
                    if mo {
                        let _ = std::fs::create_dir_all(&thu_muc);
                        self.quet_thu_muc(thu_muc.display().to_string(), ctx);
                    }
                    return;
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.dong_bo = None;
                    return;
                }
            }
        }
    }

    /// Chữ thanh đáy khi đang đồng bộ; `true` nếu đã dùng cả dòng.
    pub(super) fn dong_chu_dong_bo(&self, job: &mut egui::text::LayoutJob, c: &ChuDay) -> bool {
        let Some(d) = &self.dong_bo else { return false };
        match (&d.tien_do, d.nen.dang_dung()) {
            (_, true) => job.append("Đang dừng đồng bộ…", 0.0, c.thuong.clone()),
            (None, _) => job.append("Đang liệt kê PDF trong kho…", 0.0, c.thuong.clone()),
            (Some(t), _) => {
                job.append("Đang đồng bộ từ kho: ", 0.0, c.thuong.clone());
                job.append(&format!("{}/{}", so_nguyen(t.xong), so_nguyen(t.tong)), 0.0, c.dam.clone());
                job.append(" file", 0.0, c.thuong.clone());
            }
        }
        true
    }

    /// Phần cuối thanh đáy: kết quả đồng bộ (số file chưa tải / lỗi) và trạng thái đẩy kết quả lên bucket.
    pub(super) fn them_tinh_trang_kho(&self, job: &mut egui::text::LayoutJob, c: &ChuDay) {
        let mut them = |chu: &str, kieu: &egui::TextFormat| {
            if !job.text.is_empty() {
                job.append(" · ", 0.0, c.thuong.clone());
            }
            job.append(chu, 0.0, kieu.clone());
        };
        if let Some(e) = &self.loi_go_kho {
            them(e, &c.loi);
        }
        match &self.ket_qua_kho {
            Some(KetQuaKho::Loi(e)) => them(e, &c.loi),
            Some(KetQuaKho::Xong(kq)) if kq.tong_pdf == 0 && kq.loi_chung.is_none() && !kq.bi_dung => {
                them("Không có file PDF nào trong bucket / thư mục đã chọn — kiểm tra lại đường dẫn hoặc bấm Đổi…", &c.loi);
            }
            Some(KetQuaKho::Xong(kq)) => {
                if let Some(l) = &kq.loi_chung {
                    them(&format!("Kho: {} file chưa tải được ({l})", so_nguyen(kq.chua_tai())), &c.loi);
                } else if kq.bi_dung {
                    them(&format!("Đã dừng đồng bộ ({} file chưa tải)", so_nguyen(kq.chua_tai())), &c.thuong);
                } else if kq.chua_tai() > 0 {
                    them(&format!("Kho: {} file chưa tải được", so_nguyen(kq.chua_tai())), &c.loi);
                }
            }
            None => {}
        }
        if let Some((chu, loi)) = self.chu_len_bucket() {
            them(&chu, if loi { &c.loi } else { &c.thuong });
        }
    }
}

/// Đọc đường dẫn kho gõ tay: `s3://bucket/thư-mục`, `gs://…` hoặc `bucket/thư-mục`, trên kho `kho`. Cùng bucket với
/// nguồn cũ thì giữ vùng (region) cũ. Lỗi là câu báo cho người dùng.
pub(crate) fn doc_duong_dan_kho(kho: &KhoDangNhap, chu: &str, cu: &NguonKho) -> Result<NguonKho, String> {
    use crate::chung::luu_tru_s3::luu_tru::{chuan_hoa_tien_to, LoaiLuuTru};
    let chu = chu.trim();
    let la_gcs = kho.loai == LoaiLuuTru::Gcs;
    let (giao_thuc, con) = match chu.split_once("://") {
        Some((g, con)) => (Some(g.to_ascii_lowercase()), con),
        None => (None, chu),
    };
    match giao_thuc.as_deref() {
        None => {}
        Some("gs") if la_gcs => {}
        Some("s3") if !la_gcs => {}
        Some("gs") => return Err(format!("Đường dẫn gs:// là Google Cloud Storage, còn kho \"{}\" là S3: gõ s3://bucket/thư-mục", kho.ten)),
        Some("s3") => return Err(format!("Kho \"{}\" là Google Cloud Storage: gõ gs://bucket/thư-mục", kho.ten)),
        Some(g) => return Err(format!("Không nhận đường dẫn {g}:// — gõ {}://bucket/thư-mục", if la_gcs { "gs" } else { "s3" })),
    }
    let (bucket, tien_to) = con.trim_start_matches('/').split_once('/').unwrap_or((con.trim_start_matches('/'), ""));
    let bucket = bucket.trim();
    if bucket.is_empty() {
        return Err("Đường dẫn kho thiếu tên bucket (dạng s3://bucket/thư-mục)".into());
    }
    if !bucket.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-._".contains(c)) {
        return Err(format!("Tên bucket \"{bucket}\" không hợp lệ: chỉ chữ thường không dấu, số, dấu - . _"));
    }
    let vung = if bucket == cu.bucket.trim() { cu.vung.clone() } else { String::new() };
    Ok(NguonKho { ma_kho: kho.ma.clone(), bucket: bucket.to_string(), tien_to: chuan_hoa_tien_to(tien_to), vung })
}

/// Dựng môi trường thử dùng chung cho test của nguồn kho và của việc đẩy kết quả lên bucket.
#[cfg(test)]
pub(super) mod thu {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::chung::luu_tru_s3::bi_mat::{luu_truy_cap_ma, KhoBoNho};
    use crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho;
    use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
    use crate::chung::luu_tru_s3::s3::may_chu_gia::{KichBan, MayChuGia, YeuCau};

    pub(in crate::chuc_nang::boc_tach::gui) type KhoDoiTuong = Arc<Mutex<Vec<(String, String, String)>>>;

    /// Kho giả có sẵn các PDF `(khoá, nội dung, etag)`; PUT nhận bất kỳ khoá nào.
    pub(in crate::chuc_nang::boc_tach::gui) fn may_chu(kho: KhoDoiTuong) -> MayChuGia {
        let kich_ban: KichBan = Arc::new(move |y: &YeuCau, _| {
            if y.phuong_thuc == "PUT" {
                return (200, String::new());
            }
            let kho = kho.lock().unwrap();
            if y.truy_van.contains("list-type=2") {
                let mut x = String::from("<?xml version=\"1.0\"?><ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">");
                for (k, nd, e) in kho.iter() {
                    x += &format!("<Contents><Key>{k}</Key><ETag>&quot;{e}&quot;</ETag><Size>{}</Size></Contents>", nd.len());
                }
                return (200, x + "<IsTruncated>false</IsTruncated></ListBucketResult>");
            }
            let khoa = y.duong_dan.trim_start_matches("/kho/");
            match kho.iter().find(|(k, _, _)| k == khoa) {
                Some((_, nd, _)) => (200, nd.clone()),
                None => (404, "<Error><Code>NoSuchKey</Code></Error>".into()),
            }
        });
        MayChuGia::chay(kich_ban)
    }

    /// Mã của kho thử trong cấu hình.
    pub(in crate::chuc_nang::boc_tach::gui) const MA_KHO: &str = "k1";

    /// Cấu hình có một kho RustFS / MinIO đã đăng nhập trỏ vào máy chủ giả.
    pub(in crate::chuc_nang::boc_tach::gui) fn cau_hinh(m: &MayChuGia) -> CauHinhBocTach {
        let mut cfg = CauHinhBocTach::default();
        cfg.kho = vec![KhoDangNhap { ma: MA_KHO.into(), ten: "RustFS thu".into(), loai: LoaiLuuTru::MinIo, dia_chi: m.dia_chi(), khong_liet_ke_bucket: false, lan_cuoi: Some(ViTriKho { bucket: "kho".into(), tien_to: "boc/".into(), vung: String::new() }), goi_y_khoa: String::new() }];
        cfg
    }

    /// Thư mục `tien_to` của bucket `kho` trong kho thử.
    pub(in crate::chuc_nang::boc_tach::gui) fn nguon(tien_to: &str) -> NguonKho {
        NguonKho { ma_kho: MA_KHO.into(), bucket: "kho".into(), tien_to: crate::chung::luu_tru_s3::luu_tru::chuan_hoa_tien_to(tien_to), vung: "us-east-1".into() }
    }

    /// Màn đã chọn nguồn kho thử, kho bí mật có khoá.
    pub(in crate::chuc_nang::boc_tach::gui) fn man_nguon_kho(tien_to: &str) -> ManBocTach {
        let mut man = ManBocTach::default();
        man.dat_kho_bi_mat(kho_co_khoa());
        man.nguon = Some(nguon(tien_to));
        man.la_kho = true;
        man
    }

    pub(in crate::chuc_nang::boc_tach::gui) fn kho_co_khoa() -> Arc<KhoBoNho> {
        let kho = Arc::new(KhoBoNho::default());
        luu_truy_cap_ma(&*kho, MA_KHO, "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
        kho
    }

    /// Thư mục bộ đệm của nguồn thử.
    pub(in crate::chuc_nang::boc_tach::gui) fn bo_dem(cfg: &CauHinhBocTach, n: &NguonKho) -> PathBuf {
        let kho = &cfg.kho[0];
        nguon_s3::thu_muc_bo_dem(crate::chung::du_lieu_an::goc_du_lieu(), kho.loai, &kho.dich_nguon(n))
    }

    /// Chạy khung hình nền cho tới khi `xong`.
    pub(in crate::chuc_nang::boc_tach::gui) fn cho(man: &mut ManBocTach, ctx: &egui::Context, xong: impl Fn(&ManBocTach) -> bool) {
        let t = std::time::Instant::now();
        while !xong(man) {
            assert!(t.elapsed() < std::time::Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(std::time::Duration::from_millis(10));
            man.nhan_dong_bo(ctx);
            man.nhan_nen(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use super::thu::*;
    use super::*;

    fn kho_hai_pdf() -> KhoDoiTuong {
        Arc::new(Mutex::new(vec![
            ("boc/a.pdf".to_string(), "%PDF-1.4 a".to_string(), "e1".to_string()),
            ("boc/con/b.pdf".to_string(), "%PDF-1.4 bb".to_string(), "e2".to_string()),
            ("boc/ket_qua/c.xlsx".to_string(), "x".to_string(), "e3".to_string()),
        ]))
    }

    fn don_bo_dem(p: &Path) {
        let _ = std::fs::remove_dir_all(p);
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(p));
    }

    #[test]
    fn liet_ke_xong_mo_bo_dem_nhu_thu_muc_va_file_la_url_khong_tai_ve() {
        let m = may_chu(kho_hai_pdf());
        let cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = man_nguon_kho("boc");
        assert_eq!(man.duong_dan_kho(&cfg), "s3://kho/boc");
        assert_eq!(man.ten_nguon(&cfg), "RustFS thu");
        // Bấm Đồng bộ chỉ liệt kê PDF trong kho (luồng nền), không còn tiến trình tải về
        man.bam_dong_bo(&cfg, &ctx);
        assert!(man.dang_quet() && !man.dang_dong_bo());
        cho(&mut man, &ctx, |m| !m.dang_quet() && !m.files.is_empty());
        let bo_dem = bo_dem(&cfg, &nguon("boc"));
        assert_eq!(Path::new(&man.thu_muc), bo_dem, "bộ đệm chỉ giữ kết quả đọc");
        let ten: Vec<&str> = man.files.iter().map(|f| f.ten.as_str()).collect();
        assert_eq!(ten, ["a.pdf", "con/b.pdf"], "tên file bỏ tiền tố");
        // Mỗi file là URL công khai của đối tượng để mô hình đọc thẳng; PDF không nằm trên máy
        let url: Vec<String> = man.files.iter().map(|f| f.duong_dan.display().to_string()).collect();
        assert!(url[0].starts_with(&m.dia_chi()) && url[0].ends_with("/kho/boc/a.pdf") && url[1].ends_with("/kho/boc/con/b.pdf"), "{url:?}");
        assert!(man.nguon_url() && !bo_dem.join("a.pdf").exists() && !bo_dem.join("con/b.pdf").exists());
        assert!(man.ket_qua_kho.is_none() && man.loi_quet.is_none());
        // Bấm lại: vẫn chỉ 1 lượt liệt kê
        let dem_liet_ke = || m.yeu_cau.lock().unwrap().iter().filter(|y| y.truy_van.contains("list-type=2")).count();
        let truoc = dem_liet_ke();
        man.bam_dong_bo(&cfg, &ctx);
        cho(&mut man, &ctx, |m| !m.dang_quet());
        assert_eq!(dem_liet_ke() - truoc, 1, "chỉ liệt kê");
        assert!(m.yeu_cau.lock().unwrap().iter().all(|y| !y.truy_van.contains("SECRET-KHONG-DUOC-LO")));
        don_bo_dem(&bo_dem);
    }

    #[test]
    fn chon_thu_muc_tren_kho_nho_lan_cuoi_roi_liet_ke_ngay() {
        let m = may_chu(kho_hai_pdf());
        let mut cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = ManBocTach::default();
        man.dat_kho_bi_mat(kho_co_khoa());
        man.chon_nguon_kho(nguon("boc/con"), &mut cfg, &ctx);
        assert!(man.dang_quet() && man.la_kho);
        assert_eq!(cfg.kho[0].lan_cuoi.as_ref().map(|v| v.tien_to.as_str()), Some("boc/con/"), "mở lại hộp duyệt sẽ vào đúng thư mục này");
        cho(&mut man, &ctx, |m| !m.dang_quet() && !m.files.is_empty());
        assert_eq!(man.files.iter().map(|f| f.ten.as_str()).collect::<Vec<_>>(), ["b.pdf"]);
        don_bo_dem(&bo_dem(&cfg, &nguon("boc/con")));
    }

    #[test]
    fn chua_co_khoa_hoac_chua_chon_thu_muc_thi_khong_liet_ke() {
        let m = may_chu(kho_hai_pdf());
        let cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = man_nguon_kho("boc");
        man.dat_kho_bi_mat(Arc::new(crate::chung::luu_tru_s3::bi_mat::KhoBoNho::default()));
        man.bam_dong_bo(&cfg, &ctx);
        // Thiếu khoá: báo ở thanh đáy (chỉ về Cấu hình › Kho đám mây), không liệt kê
        assert!(!man.dang_quet() && matches!(&man.ket_qua_kho, Some(KetQuaKho::Loi(e)) if e.contains("chưa có khoá truy cập") && e.contains("Kho đám mây")));
        let mut man = man_nguon_kho("");
        man.nguon.as_mut().unwrap().bucket.clear();
        man.bam_dong_bo(&cfg, &ctx);
        assert!(!man.dang_quet() && matches!(&man.ket_qua_kho, Some(KetQuaKho::Loi(e)) if e.contains("chưa có thư mục")));
        assert_eq!(m.so_yeu_cau(), 0, "không gọi mạng khi thiếu");
        assert_eq!(man.duong_dan_kho(&cfg), "");
        // Kho đã đăng xuất khỏi cấu hình: coi như nguồn Máy tính
        let trong = CauHinhBocTach::default();
        assert!(man_nguon_kho("boc").nguon_dang_dung(&trong).is_none());
        assert_eq!(man_nguon_kho("boc").ten_nguon(&trong), "Máy tính");
    }

    #[test]
    fn sai_khoa_bao_loi_de_hieu_va_khong_lo_khoa() {
        let m = may_chu_sai_khoa();
        let cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = man_nguon_kho("boc");
        man.bam_dong_bo(&cfg, &ctx);
        cho(&mut man, &ctx, |m| !m.dang_quet());
        // Lỗi liệt kê nằm ở `loi_quet` (màn nạp nguồn đọc ra để báo nguồn lỗi)
        match &man.loi_quet {
            Some(e) => assert!(e.contains("Sai khoá") && !e.contains("SECRET-KHONG-DUOC-LO") && !e.contains("AKIAEXAMPLE"), "{e}"),
            None => panic!("phải báo lỗi"),
        }
        assert!(man.files.is_empty());
    }

    fn may_chu_sai_khoa() -> crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia {
        crate::chung::luu_tru_s3::s3::may_chu_gia::MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())))
    }

    #[test]
    fn mo_lai_nguon_kho_hien_ngay_danh_sach_lan_truoc_roi_cap_nhat() {
        let kho = kho_hai_pdf();
        let m = may_chu(kho);
        let cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = man_nguon_kho("boc");
        man.bam_dong_bo(&cfg, &ctx);
        cho(&mut man, &ctx, |m| !m.dang_quet() && !m.files.is_empty());
        let lan_dau = man.files.clone();
        // Mở lại: bảng có ngay danh sách lần trước trong lúc kho còn đang liệt kê
        man.bam_dong_bo(&cfg, &ctx);
        assert!(man.dang_quet() && man.ds_nho && man.files == lan_dau);
        cho(&mut man, &ctx, |m| !m.dang_quet());
        assert!(!man.ds_nho && man.files == lan_dau && man.loi_quet.is_none());
        don_bo_dem(&bo_dem(&cfg, &nguon("boc")));
    }

    #[test]
    fn mat_mang_khi_liet_ke_thi_bao_loi_mang_va_khong_giu_danh_sach_cu() {
        let kho = kho_hai_pdf();
        let m = may_chu(kho);
        let cfg = cau_hinh(&m);
        let ctx = egui::Context::default();
        let mut man = man_nguon_kho("boc");
        man.bam_dong_bo(&cfg, &ctx);
        cho(&mut man, &ctx, |m| !m.dang_quet() && !m.files.is_empty());
        assert_eq!(man.files.len(), 2);
        drop(m);
        std::thread::sleep(std::time::Duration::from_millis(100));
        // Máy chủ đã tắt: không còn bản tải về để mở, báo lỗi mạng và danh sách trống (không giữ danh sách cũ)
        man.bam_dong_bo(&cfg, &ctx);
        cho(&mut man, &ctx, |m| !m.dang_quet());
        match &man.loi_quet {
            Some(e) => assert!(e.contains("mạng"), "{e}"),
            None => panic!("phải báo lỗi mạng"),
        }
        assert!(man.files.is_empty());
        don_bo_dem(&bo_dem(&cfg, &nguon("boc")));
    }

    #[test]
    fn doi_nguon_bo_thu_muc_cu_va_ve_nguon_may_tinh() {
        let ctx = egui::Context::default();
        let mut man = ManBocTach { thu_muc: "/tmp/mot_thu_muc".into(), ..Default::default() };
        assert!(!man.man_dau());
        man.doi_nguon(&ctx);
        assert!(man.thu_muc.is_empty() && man.man_dau());
        // Màn Bóc tách luôn là màn làm việc (có ô Nguồn, nút Đồng bộ): chọn kho không cần thoát "màn đầu"
        man.la_kho = true;
        man.doi_nguon(&ctx);
        assert!(!man.la_kho && man.nguon.is_none());
    }

    #[test]
    fn mo_lai_tu_gan_day_dung_nguon_kho_hoac_ve_may_tinh_khi_kho_da_dang_xuat() {
        let m = may_chu(kho_hai_pdf());
        let cfg = cau_hinh(&m);
        let mut man = ManBocTach::default();
        man.mo_nguon_gan_day(Some(&nguon("boc")), &cfg);
        assert!(man.la_kho && man.nguon == Some(nguon("boc")));
        man.mo_nguon_gan_day(Some(&nguon("boc")), &CauHinhBocTach::default());
        assert!(!man.la_kho && man.nguon.is_none(), "kho đã đăng xuất");
        man.mo_nguon_gan_day(None, &cfg);
        assert!(man.nguon.is_none());
    }

    #[test]
    fn menu_dang_nhap_va_chon_kho_mo_dung_hop() {
        let m = may_chu(kho_hai_pdf());
        let cfg = cau_hinh(&m);
        let mut man = ManBocTach::default();
        man.mo_hop_dang_nhap();
        assert!(matches!(man.hop_kho, Some(HopKho::DangNhap(_))));
        man.hop_kho = None;
        man.mo_hop_duyet(&cfg, "khong-co");
        assert!(man.hop_kho.is_none(), "kho không còn thì không mở");
        man.dat_kho_bi_mat(kho_co_khoa());
        man.mo_hop_duyet(&cfg, MA_KHO);
        assert!(matches!(&man.hop_kho, Some(HopKho::Duyet(h)) if h.ma_kho() == MA_KHO));
    }
}
