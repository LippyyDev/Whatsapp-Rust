//! Penampil lampiran layar penuh, seperti WhatsApp Desktop: foto (zoom,
//! geser, berikut/sebelumnya), video (diputar di dalam aplikasi), dan
//! dokumen (halaman PDF, berkas teks). Data dan perintah diurus `app`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Vec2, pos2, vec2};

use crate::app::satu_baris;
use crate::avatar::{AvatarView, Dekode};
use crate::format;
use crate::ikon_fluent as ikon;
use crate::model::{ChatMessage, JenisMedia};
use crate::pemutar::{self, Bingkai, DekoderVideo, InfoVideo, Pcm, PdfRender, Suara};
use crate::theme::{self, Palette};

/// Sisi terpanjang foto yang didekode untuk penampil (piksel).
const SISI_PENUH: u32 = 4096;
/// Tinggi bilah atas dan deretan gambar kecil di bawah.
const TINGGI_ATAS: f32 = 60.0;
const TINGGI_DERET: f32 = 76.0;
/// Batas zoom foto.
const ZOOM_MAKS: f32 = 8.0;

/// Penampil yang sedang terbuka.
pub struct Penampil {
    pub msg: ChatMessage,
    pub isi: IsiPenampil,
    /// Foto dan video chat ini untuk navigasi berikut/sebelumnya (lama → baru).
    pub daftar: Vec<ChatMessage>,
}

pub enum IsiPenampil {
    /// Berkas sedang diunduh.
    Memuat,
    Gagal(String),
    Foto(Foto),
    Video(Box<Video>),
    Pdf(Box<Pdf>),
    Teks {
        isi: String,
        terpotong: bool,
    },
    /// Jenis dokumen yang belum bisa dipratinjau.
    TidakDidukung(PathBuf),
}

impl IsiPenampil {
    pub fn memuat(&self) -> bool {
        matches!(self, Self::Memuat)
    }
}

/// Aksi dari penampil, dijalankan aplikasi.
#[derive(Debug, Clone, PartialEq)]
pub enum AksiPenampil {
    Tutup,
    /// Pindah ke foto/video lain di chat ini.
    Ke(Box<ChatMessage>),
    /// Simpan salinan berkas ke folder pilihan pengguna.
    Simpan,
    /// Buka dengan aplikasi bawaan Windows.
    BukaLuar,
    /// Tutup penampil lalu gulir ke pesannya di chat.
    LihatDiChat,
    Teruskan,
    /// Unduh ulang setelah gagal.
    CobaLagi,
}

/// Foto: tekstur resolusi penuh (atau sementara yang kecil), zoom, geser.
pub struct Foto {
    pub tekstur: Option<egui::TextureHandle>,
    rx: Option<Receiver<Result<Dekode, String>>>,
    /// 1,0 = pas layar.
    pub zoom: f32,
    pub geser: Vec2,
    /// Tekstur resolusi penuh sudah dipasang.
    penuh: bool,
}

impl Foto {
    /// Mulai mendekode berkas asli di thread lain; `sementara` ditampilkan dulu.
    pub fn buka(berkas: PathBuf, sementara: Option<egui::TextureHandle>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let hasil = std::fs::read(&berkas)
                .map_err(|e| e.to_string())
                .and_then(|b| crate::avatar::dekode_gambar(&b, SISI_PENUH));
            let _ = tx.send(hasil);
        });
        Self {
            tekstur: sementara,
            rx: Some(rx),
            zoom: 1.0,
            geser: Vec2::ZERO,
            penuh: false,
        }
    }

    fn terima(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(d)) => {
                let gambar = egui::ColorImage::from_rgba_unmultiplied([d.lebar, d.tinggi], &d.rgba);
                self.tekstur =
                    Some(ctx.load_texture("penampil-foto", gambar, egui::TextureOptions::LINEAR));
                self.penuh = true;
                self.rx = None;
            }
            Ok(Err(e)) => {
                log::info!("foto penuh gagal didekode, memakai versi kecil: {e}");
                self.rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.rx = None,
        }
    }
}

/// Pemutar video: bingkai dari [`DekoderVideo`], suara lewat [`Suara`].
pub struct Video {
    berkas: PathBuf,
    pub info: InfoVideo,
    dekoder: DekoderVideo,
    tekstur: Option<egui::TextureHandle>,
    berikut: Option<Bingkai>,
    /// Sedang diputar, dan sejak kapan dari posisi berapa (jam dinding).
    pub main: bool,
    dasar: Option<(Instant, f64)>,
    /// Posisi saat dijeda (detik).
    posisi: f64,
    pcm: Option<Arc<Pcm>>,
    rx_pcm: Option<Receiver<Result<Pcm, String>>>,
    pub galat: Option<String>,
    /// Suara perlu dimulai saat siap (diputar sebelum audio selesai didekode).
    suara_tertunda: bool,
}

impl Video {
    pub fn buka(berkas: PathBuf) -> Result<Self, String> {
        let data = std::fs::read(&berkas).map_err(|e| format!("membuka video: {e}"))?;
        let info = pemutar::info_video(&data)?;
        drop(data);
        let rx_pcm = info.ada_suara.then(|| {
            let (tx, rx) = std::sync::mpsc::channel();
            let path = berkas.clone();
            std::thread::spawn(move || {
                let _ = tx.send(pemutar::dekode_audio(&path, pemutar::MAKS_SAMPEL));
            });
            rx
        });
        Ok(Self {
            dekoder: DekoderVideo::mulai(berkas.clone(), 0),
            berkas,
            info,
            tekstur: None,
            berikut: None,
            main: false,
            dasar: None,
            posisi: 0.0,
            pcm: None,
            rx_pcm,
            galat: None,
            suara_tertunda: false,
        })
    }

    /// Posisi putar sekarang (detik): jam suara bila suaranya sedang
    /// diputar, selain itu jam dinding.
    pub fn detik(&self, suara: Option<&Suara>) -> f64 {
        if self.main
            && let (Some(s), Some(pcm)) = (suara, &self.pcm)
        {
            let p = s.kunci();
            if p.main && p.pcm.as_ref().is_some_and(|x| Arc::ptr_eq(x, pcm)) {
                return p.detik();
            }
        }
        match self.dasar {
            Some((t, mulai)) if self.main => mulai + t.elapsed().as_secs_f64(),
            _ => self.posisi,
        }
        .min(self.info.durasi.max(0.0))
    }

    pub fn putar(&mut self, suara: Option<&Suara>) {
        let mut dari = self.posisi;
        if dari >= self.info.durasi - 0.05 {
            dari = 0.0;
            self.cari(0.0, suara);
        }
        self.main = true;
        self.dasar = Some((Instant::now(), dari));
        self.mulai_suara(dari, suara);
    }

    fn mulai_suara(&mut self, dari: f64, suara: Option<&Suara>) {
        match (&self.pcm, suara) {
            (Some(pcm), Some(s)) => {
                s.putar(pcm.clone(), dari);
                self.suara_tertunda = false;
            }
            _ => self.suara_tertunda = self.rx_pcm.is_some(),
        }
    }

    pub fn jeda(&mut self, suara: Option<&Suara>) {
        self.posisi = self.detik(suara);
        self.main = false;
        self.dasar = None;
        if let Some(s) = suara {
            s.henti();
        }
    }

    /// Lompat ke detik `t`: dekoder dimulai ulang dari bingkai kunci terdekat.
    pub fn cari(&mut self, t: f64, suara: Option<&Suara>) {
        let t = t.clamp(0.0, self.info.durasi.max(0.0));
        self.dekoder = DekoderVideo::mulai(self.berkas.clone(), (t * 1000.0) as u64);
        self.berikut = None;
        self.posisi = t;
        if self.main {
            self.dasar = Some((Instant::now(), t));
            self.mulai_suara(t, suara);
        }
    }

    /// Ambil suara yang sudah didekode dan bingkai yang sudah waktunya tampil.
    pub fn perbarui(&mut self, ctx: &egui::Context, suara: Option<&Suara>) {
        if let Some(rx) = &self.rx_pcm
            && let Ok(hasil) = rx.try_recv()
        {
            self.rx_pcm = None;
            match hasil {
                Ok(pcm) => {
                    self.pcm = Some(Arc::new(pcm));
                    if self.main && self.suara_tertunda {
                        let t = self.detik(suara);
                        self.mulai_suara(t, suara);
                    }
                }
                Err(e) => log::info!("suara video tidak bisa diputar: {e}"),
            }
        }
        let t_ms = (self.detik(suara) * 1000.0) as u64;
        loop {
            if self.berikut.is_none() {
                match self.dekoder.ambil() {
                    Ok(b) => self.berikut = b,
                    Err(e) => {
                        self.galat = Some(e);
                        self.main = false;
                        break;
                    }
                }
            }
            let Some(b) = &self.berikut else {
                break;
            };
            // Bingkai pertama tampil walau belum diputar.
            if b.ms > t_ms && self.tekstur.is_some() {
                break;
            }
            let b = self.berikut.take().expect("ada");
            let gambar = egui::ColorImage::from_rgba_unmultiplied([b.lebar, b.tinggi], &b.rgba);
            match &mut self.tekstur {
                Some(t) => t.set(gambar, egui::TextureOptions::LINEAR),
                None => {
                    self.tekstur = Some(ctx.load_texture(
                        "penampil-video",
                        gambar,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
        // Selesai: dekoder habis dan waktunya sudah sampai akhir. Bingkai
        // yang masih tertahan (waktu tampilnya melewati durasi) ditampilkan.
        if self.main && self.dekoder.habis() {
            let t = self.detik(suara);
            if t >= self.info.durasi - 0.05 || (self.berikut.is_none() && self.pcm.is_none()) {
                if let Some(b) = self.berikut.take() {
                    let gambar =
                        egui::ColorImage::from_rgba_unmultiplied([b.lebar, b.tinggi], &b.rgba);
                    if let Some(t) = &mut self.tekstur {
                        t.set(gambar, egui::TextureOptions::LINEAR);
                    }
                }
                self.posisi = self.info.durasi;
                self.main = false;
                self.dasar = None;
            }
        }
        if self.main || self.tekstur.is_none() || self.rx_pcm.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(10));
        }
    }
}

/// Dokumen PDF: halaman dirender sesuai lebar tampilan, saat terlihat.
pub struct Pdf {
    render: PdfRender,
    /// Tekstur per halaman beserta skala render-nya.
    tekstur: HashMap<usize, (f32, egui::TextureHandle)>,
    /// Halaman yang sedang dirender (dengan skala yang diminta).
    diminta: HashSet<usize>,
    pub zoom: f32,
    pub galat: Option<String>,
}

impl Pdf {
    pub fn buka(data: Vec<u8>) -> Result<Self, String> {
        Ok(Self {
            render: PdfRender::buka(data)?,
            tekstur: HashMap::new(),
            diminta: HashSet::new(),
            zoom: 1.0,
            galat: None,
        })
    }

    pub fn halaman(&self) -> usize {
        self.render.halaman
    }

    fn terima(&mut self, ctx: &egui::Context) {
        while let Some(hasil) = self.render.ambil() {
            match hasil {
                Ok((i, w, h, rgba)) => {
                    self.diminta.remove(&i);
                    let skala = w as f32 / self.render.ukuran[i].0.max(1.0);
                    let gambar = egui::ColorImage::from_rgba_premultiplied([w, h], &rgba);
                    let t =
                        ctx.load_texture(format!("pdf-{i}"), gambar, egui::TextureOptions::LINEAR);
                    self.tekstur.insert(i, (skala, t));
                }
                Err(e) => self.galat = Some(e),
            }
        }
        if !self.diminta.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

/// Data untuk menggambar penampil.
pub struct DataPenampil<'a> {
    pub judul_pengirim: String,
    pub offset: i32,
    pub suara: Option<&'a Suara>,
}

/// Menggambar penampil di atas seluruh jendela.
pub fn tampil(
    ctx: &egui::Context,
    pal: &Palette,
    view: &AvatarView,
    p: &mut Penampil,
    d: &DataPenampil,
) -> Option<AksiPenampil> {
    let mut aksi = None;
    let layar = ctx.content_rect();
    egui::Area::new(egui::Id::unique("penampil"))
        .order(egui::Order::Foreground)
        .fixed_pos(layar.min)
        .show(ctx, |ui| {
            ui.set_min_size(layar.size());
            // Latar gelap menutup aplikasi dan menahan klik ke bawahnya.
            let latar = ui.allocate_rect(layar, Sense::click_and_drag());
            let _ = latar;
            ui.painter()
                .rect_filled(layar, 0.0, Color32::from_rgb(11, 20, 26));
            let atas = Rect::from_min_size(layar.min, vec2(layar.width(), TINGGI_ATAS));
            if let Some(a) = bilah_atas(ui, pal, view, p, d, atas) {
                aksi = Some(a);
            }
            let ada_deret = p.daftar.len() > 1
                && matches!(
                    p.msg.media.as_deref().map(|m| m.jenis),
                    Some(JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif)
                );
            let bawah = if ada_deret { TINGGI_DERET } else { 0.0 };
            let isi = Rect::from_min_max(
                pos2(layar.left(), atas.bottom()),
                pos2(layar.right(), layar.bottom() - bawah),
            );
            let a = match &mut p.isi {
                IsiPenampil::Memuat => {
                    pusat_teks(ui, isi, "Mengunduh…", true);
                    None
                }
                IsiPenampil::Gagal(e) => gagal(ui, pal, isi, e),
                IsiPenampil::Foto(f) => {
                    f.terima(ui.ctx());
                    isi_foto(ui, f, isi.shrink2(vec2(64.0, 16.0)), &p.msg.text);
                    None
                }
                IsiPenampil::Video(v) => {
                    isi_video(ui, pal, v, isi.shrink2(vec2(64.0, 12.0)), d.suara)
                }
                IsiPenampil::Pdf(pdf) => isi_pdf(ui, pal, pdf, isi),
                IsiPenampil::Teks { isi: t, terpotong } => {
                    isi_teks(ui, pal, isi, t, *terpotong);
                    None
                }
                IsiPenampil::TidakDidukung(_) => tidak_didukung(ui, pal, isi, &p.msg),
            };
            if a.is_some() {
                aksi = a;
            }
            // Panah berikut/sebelumnya di sisi kiri-kanan.
            if ada_deret {
                let i = p.daftar.iter().position(|m| m.id == p.msg.id);
                let sebelum = i
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|j| p.daftar.get(j));
                let sesudah = i.and_then(|i| p.daftar.get(i + 1));
                for (msg, kiri) in [(sebelum, true), (sesudah, false)] {
                    let Some(msg) = msg else {
                        continue;
                    };
                    let c = if kiri {
                        pos2(isi.left() + 32.0, isi.center().y)
                    } else {
                        pos2(isi.right() - 32.0, isi.center().y)
                    };
                    let r = Rect::from_center_size(c, vec2(44.0, 44.0));
                    let resp = ui
                        .interact(r, ui.scope_id().with(("panah", kiri)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().circle_filled(
                        c,
                        22.0,
                        Color32::from_white_alpha(if resp.hovered() { 50 } else { 25 }),
                    );
                    ui.painter().text(
                        c,
                        Align2::CENTER_CENTER,
                        if kiri {
                            ikon::PANAH_KIRI
                        } else {
                            ikon::PANAH_KANAN
                        },
                        egui::FontId::new(22.0, theme::ikon_family()),
                        Color32::WHITE,
                    );
                    let tombol = ui.input(|i| {
                        i.key_pressed(if kiri {
                            egui::Key::ArrowLeft
                        } else {
                            egui::Key::ArrowRight
                        })
                    });
                    if resp.clicked() || tombol {
                        aksi = Some(AksiPenampil::Ke(Box::new(msg.clone())));
                    }
                }
                let deret = Rect::from_min_max(pos2(layar.left(), isi.bottom()), layar.max);
                if let Some(a) = deret_kecil(ui, pal, view, p, deret) {
                    aksi = Some(a);
                }
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                aksi = Some(AksiPenampil::Tutup);
            }
        });
    aksi
}

fn bilah_atas(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    p: &Penampil,
    d: &DataPenampil,
    rect: Rect,
) -> Option<AksiPenampil> {
    let mut aksi = None;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(90));
    let jid = if p.msg.from_me {
        crate::model::SENDER_SAYA
    } else {
        p.msg.sender.as_str()
    };
    if p.msg.from_me {
        crate::icons::avatar(
            &painter,
            pos2(rect.left() + 36.0, rect.center().y),
            20.0,
            pal.input_bg,
            pal.text_secondary,
            false,
        );
    } else {
        view.gambar(
            ui,
            pos2(rect.left() + 36.0, rect.center().y),
            20.0,
            jid,
            false,
            pal,
        );
    }
    let x = rect.left() + 68.0;
    let waktu = format!(
        "{} {}",
        format::day_label(p.msg.timestamp, format::now_secs(), d.offset),
        format::clock(p.msg.timestamp, d.offset)
    );
    let g = satu_baris(
        ui,
        &d.judul_pengirim,
        theme::font_semibold(15.0),
        Color32::WHITE,
        360.0,
    );
    painter.galley(pos2(x, rect.center().y - 18.0), g, Color32::WHITE);
    painter.text(
        pos2(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        waktu,
        theme::font(12.5),
        Color32::from_gray(190),
    );
    // Tombol di kanan. `None`: zoom foto (diatur langsung, bukan aksi aplikasi).
    let mut tombol: Vec<(char, &str, Option<AksiPenampil>)> = Vec::new();
    if matches!(p.isi, IsiPenampil::Foto(_)) {
        tombol.push((ikon::ZOOM_KELUAR, "Perkecil", None));
        tombol.push((ikon::ZOOM_MASUK, "Perbesar", None));
    }
    tombol.push((
        ikon::BALAS,
        "Lihat di chat",
        Some(AksiPenampil::LihatDiChat),
    ));
    tombol.push((ikon::TERUSKAN, "Teruskan", Some(AksiPenampil::Teruskan)));
    tombol.push((ikon::SIMPAN, "Simpan sebagai…", Some(AksiPenampil::Simpan)));
    tombol.push((
        ikon::BUKA_LUAR,
        "Buka dengan aplikasi lain",
        Some(AksiPenampil::BukaLuar),
    ));
    tombol.push((ikon::TUTUP, "Tutup (Esc)", Some(AksiPenampil::Tutup)));
    let mut kanan = rect.right() - 12.0;
    let mut zoom: Option<f32> = None;
    for (kode, nama, a) in tombol.into_iter().rev() {
        let c = pos2(kanan - 22.0, rect.center().y);
        let r = Rect::from_center_size(c, vec2(42.0, 42.0));
        let resp = ui
            .interact(r, ui.scope_id().with(("atas", nama)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(nama);
        if resp.hovered() {
            painter.circle_filled(c, 21.0, Color32::from_white_alpha(28));
        }
        painter.text(
            c,
            Align2::CENTER_CENTER,
            kode,
            egui::FontId::new(21.0, theme::ikon_family()),
            Color32::from_gray(230),
        );
        if resp.clicked() {
            match a {
                Some(a) => aksi = Some(a),
                None if kode == ikon::ZOOM_MASUK => zoom = Some(1.5),
                None => zoom = Some(1.0 / 1.5),
            }
        }
        kanan -= 46.0;
    }
    if let Some(z) = zoom {
        // Zoom lewat tombol: atur langsung pada foto (tanpa aksi aplikasi).
        ui.ctx()
            .data_mut(|m| m.insert_temp(egui::Id::unique("penampil-zoom"), z));
    }
    aksi
}

fn pusat_teks(ui: &mut egui::Ui, rect: Rect, teks: &str, putar: bool) {
    let c = rect.center();
    if putar {
        ui.put(
            Rect::from_center_size(c - vec2(0.0, 18.0), vec2(30.0, 30.0)),
            egui::Spinner::new().size(28.0).color(Color32::WHITE),
        );
    }
    ui.painter().text(
        c + vec2(0.0, 16.0),
        Align2::CENTER_CENTER,
        teks,
        theme::font(15.0),
        Color32::from_gray(220),
    );
}

fn gagal(ui: &mut egui::Ui, pal: &Palette, rect: Rect, e: &str) -> Option<AksiPenampil> {
    let c = rect.center();
    ui.painter().text(
        c - vec2(0.0, 30.0),
        Align2::CENTER_CENTER,
        ikon::GALAT,
        egui::FontId::new(40.0, theme::ikon_family()),
        pal.danger,
    );
    ui.painter().text(
        c + vec2(0.0, 12.0),
        Align2::CENTER_CENTER,
        e,
        theme::font(14.5),
        Color32::from_gray(220),
    );
    let r = Rect::from_center_size(c + vec2(0.0, 56.0), vec2(140.0, 36.0));
    let resp = ui.put(
        r,
        egui::Button::new(RichText::new("Coba lagi").color(pal.on_accent))
            .fill(pal.accent)
            .corner_radius(18),
    );
    resp.clicked().then_some(AksiPenampil::CobaLagi)
}

/// Foto: pas layar, zoom dengan roda tetikus (ke arah kursor) dan klik
/// ganda, geser dengan seret saat diperbesar, keterangan di bawah.
fn isi_foto(ui: &mut egui::Ui, f: &mut Foto, mut area: Rect, keterangan: &str) {
    let Some(t) = f.tekstur.clone() else {
        pusat_teks(ui, area, "Memuat foto…", true);
        return;
    };
    // Zoom dari tombol di bilah atas.
    if let Some(z) = ui
        .ctx()
        .data_mut(|m| m.remove_temp::<f32>(egui::Id::unique("penampil-zoom")))
    {
        f.zoom = (f.zoom * z).clamp(1.0, ZOOM_MAKS);
        if f.zoom <= 1.0 {
            f.geser = Vec2::ZERO;
        }
    }
    let keterangan = keterangan.trim();
    if !keterangan.is_empty() {
        let job = theme::job_teks(
            keterangan,
            theme::font(14.5),
            Color32::from_gray(235),
            (area.width() - 80.0).max(100.0),
        );
        let g = ui.painter().layout_job(job);
        let tinggi = g.size().y.min(90.0);
        let pos = pos2(
            area.center().x - g.size().x / 2.0,
            area.bottom() - tinggi - 4.0,
        );
        ui.painter().galley(pos, g, Color32::WHITE);
        area.set_bottom(area.bottom() - tinggi - 14.0);
    }
    let ukuran = t.resolution_vec2().max(vec2(1.0, 1.0));
    let skala_pas = (area.width() / ukuran.x).min(area.height() / ukuran.y).min(
        1.0_f32.max(
            // Foto kecil tidak diperbesar melebihi 2x saat pas layar.
            (area.width() / ukuran.x)
                .min(area.height() / ukuran.y)
                .min(2.0),
        ),
    );
    let resp = ui.interact(area, ui.scope_id().with("foto"), Sense::click_and_drag());
    // Roda tetikus: zoom ke arah kursor.
    if resp.hovered() {
        let gulir = ui.input(|i| i.smooth_scroll_delta.y + i.zoom_delta().ln() * 200.0);
        if gulir.abs() > 0.1 {
            let lama = f.zoom;
            f.zoom = (f.zoom * (gulir / 300.0).exp()).clamp(1.0, ZOOM_MAKS);
            if let Some(ptr) = resp.hover_pos() {
                let dari_pusat = ptr - area.center() - f.geser;
                f.geser -= dari_pusat * (f.zoom / lama - 1.0);
            }
        }
    }
    if resp.double_clicked() {
        if f.zoom > 1.01 {
            f.zoom = 1.0;
            f.geser = Vec2::ZERO;
        } else {
            f.zoom = 2.5;
            if let Some(ptr) = resp.interact_pointer_pos() {
                f.geser = -(ptr - area.center()) * 1.5;
            }
        }
    }
    if resp.dragged() && f.zoom > 1.0 {
        f.geser += resp.drag_delta();
    }
    let tampil = ukuran * skala_pas * f.zoom;
    // Batasi geser supaya foto tidak hilang dari layar.
    let batas = ((tampil - area.size()) / 2.0).max(Vec2::ZERO);
    f.geser = f.geser.clamp(-batas, batas);
    if f.zoom <= 1.0 {
        f.geser = Vec2::ZERO;
    }
    let rect = Rect::from_center_size(area.center() + f.geser, tampil);
    if f.zoom > 1.0 {
        ui.ctx().set_cursor_icon(if resp.dragged() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
    let p = ui.painter_at(area);
    p.image(
        t.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if !f.penuh && f.rx.is_some() {
        ui.put(
            Rect::from_center_size(area.right_bottom() - vec2(20.0, 20.0), vec2(20.0, 20.0)),
            egui::Spinner::new().size(18.0).color(Color32::WHITE),
        );
    }
    if f.zoom > 1.01 {
        p.text(
            area.left_bottom() + vec2(8.0, -8.0),
            Align2::LEFT_BOTTOM,
            format!("{:.0}%", f.zoom * 100.0),
            theme::font(12.0),
            Color32::from_gray(200),
        );
    }
}

/// Video: bingkai di tengah, bilah kontrol di bawah (putar/jeda, waktu,
/// bilah geser). Spasi memutar/menjeda.
fn isi_video(
    ui: &mut egui::Ui,
    pal: &Palette,
    v: &mut Video,
    area: Rect,
    suara: Option<&Suara>,
) -> Option<AksiPenampil> {
    v.perbarui(ui.ctx(), suara);
    let kontrol = Rect::from_min_max(pos2(area.left(), area.bottom() - 48.0), area.max);
    let layar = Rect::from_min_max(area.min, pos2(area.right(), kontrol.top() - 8.0));
    if let Some(e) = &v.galat {
        return gagal(ui, pal, layar, e);
    }
    let klik_layar = ui
        .interact(layar, ui.scope_id().with("video-layar"), Sense::click())
        .clicked();
    match &v.tekstur {
        Some(t) => {
            let ukuran = t.resolution_vec2().max(vec2(1.0, 1.0));
            let skala = (layar.width() / ukuran.x).min(layar.height() / ukuran.y);
            let rect = Rect::from_center_size(layar.center(), ukuran * skala);
            ui.painter().image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            if !v.main {
                let c = rect.center();
                ui.painter()
                    .circle_filled(c, 34.0, Color32::from_black_alpha(140));
                crate::icons::play(ui.painter(), c + vec2(3.0, 0.0), 36.0, Color32::WHITE);
            }
        }
        None => pusat_teks(ui, layar, "Menyiapkan video…", true),
    }
    let spasi = ui.input(|i| i.key_pressed(egui::Key::Space));
    // Kontrol.
    let p = ui.painter().clone();
    let tombol = Rect::from_center_size(
        pos2(kontrol.left() + 22.0, kontrol.center().y),
        vec2(40.0, 40.0),
    );
    let resp = ui
        .interact(tombol, ui.scope_id().with("video-putar"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if v.main {
            "Jeda (Spasi)"
        } else {
            "Putar (Spasi)"
        });
    p.text(
        tombol.center(),
        Align2::CENTER_CENTER,
        if v.main { ikon::JEDA } else { ikon::PUTAR },
        egui::FontId::new(26.0, theme::ikon_isi_family()),
        Color32::WHITE,
    );
    if resp.clicked() || klik_layar || spasi {
        if v.main {
            v.jeda(suara);
        } else {
            v.putar(suara);
        }
    }
    let t = v.detik(suara);
    let teks = format!("{} / {}", pemutar::waktu(t), pemutar::waktu(v.info.durasi));
    let g = p.layout_no_wrap(teks, theme::font(13.0), Color32::WHITE);
    let x_bilah = tombol.right() + 12.0;
    let x_akhir = kontrol.right() - g.size().x - 16.0;
    p.galley(
        pos2(x_akhir + 8.0, kontrol.center().y - g.size().y / 2.0),
        g,
        Color32::WHITE,
    );
    let bilah = Rect::from_min_max(
        pos2(x_bilah, kontrol.center().y - 10.0),
        pos2(x_akhir - 8.0, kontrol.center().y + 10.0),
    );
    if let Some(baru) = bilah_geser(ui, pal, bilah, t, v.info.durasi, "video-bilah") {
        v.cari(baru, suara);
    }
    if !v.info.ada_suara {
        p.text(
            pos2(kontrol.left(), kontrol.top() - 14.0),
            Align2::LEFT_CENTER,
            "Video tanpa suara",
            theme::font(11.5),
            Color32::from_gray(170),
        );
    }
    None
}

/// Bilah geser waktu; mengembalikan posisi baru (detik) bila diklik/diseret.
fn bilah_geser(
    ui: &mut egui::Ui,
    pal: &Palette,
    rect: Rect,
    t: f64,
    total: f64,
    id: &str,
) -> Option<f64> {
    let resp = ui
        .interact(rect, ui.scope_id().with(id), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let jalur = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
    p.rect_filled(jalur, 2.0, Color32::from_white_alpha(70));
    let frac = if total > 0.0 {
        (t / total).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let mut isi = jalur;
    isi.set_right(jalur.left() + jalur.width() * frac);
    p.rect_filled(isi, 2.0, pal.accent);
    p.circle_filled(
        pos2(isi.right(), jalur.center().y),
        if resp.hovered() || resp.dragged() {
            7.0
        } else {
            6.0
        },
        pal.accent,
    );
    if (resp.clicked() || resp.drag_stopped())
        && let Some(ptr) = resp.interact_pointer_pos()
    {
        let f = ((ptr.x - jalur.left()) / jalur.width()).clamp(0.0, 1.0);
        return Some(f64::from(f) * total);
    }
    None
}

/// PDF: halaman putih bertumpuk dengan bayangan, dirender saat terlihat.
fn isi_pdf(ui: &mut egui::Ui, pal: &Palette, pdf: &mut Pdf, area: Rect) -> Option<AksiPenampil> {
    pdf.terima(ui.ctx());
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let ui = &mut ui;
    // Bilah kecil: halaman dan zoom.
    let bilah = Rect::from_min_size(area.min, vec2(area.width(), 40.0));
    let p = ui.painter();
    p.text(
        bilah.center() - vec2(0.0, 2.0),
        Align2::CENTER_CENTER,
        format!("{} halaman · {:.0}%", pdf.halaman(), pdf.zoom * 100.0),
        theme::font(13.0),
        Color32::from_gray(210),
    );
    for (dx, kode, z) in [
        (-110.0, ikon::ZOOM_KELUAR, 1.0 / 1.25),
        (110.0, ikon::ZOOM_MASUK, 1.25),
    ] {
        let c = bilah.center() + vec2(dx, -2.0);
        let r = Rect::from_center_size(c, vec2(34.0, 34.0));
        let resp = ui
            .interact(r, ui.scope_id().with(("pdf-zoom", kode)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter()
                .circle_filled(c, 17.0, Color32::from_white_alpha(28));
        }
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            kode,
            egui::FontId::new(19.0, theme::ikon_family()),
            Color32::WHITE,
        );
        if resp.clicked() {
            pdf.zoom = (pdf.zoom * z).clamp(0.5, 3.0);
        }
    }
    if let Some(e) = &pdf.galat {
        ui.painter().text(
            bilah.left_center() + vec2(16.0, 0.0),
            Align2::LEFT_CENTER,
            e,
            theme::font(12.5),
            pal.danger,
        );
    }
    let isi = Rect::from_min_max(pos2(area.left(), bilah.bottom()), area.max);
    let mut ui_isi = ui.new_child(egui::UiBuilder::new().max_rect(isi));
    let lebar_dasar = (isi.width() - 80.0).clamp(200.0, 900.0);
    let ppd = ui.ctx().pixels_per_point();
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(&mut ui_isi, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                for i in 0..pdf.render.halaman {
                    let (pw, ph) = pdf.render.ukuran[i];
                    let skala_tampil = lebar_dasar / pw.max(1.0) * pdf.zoom;
                    let ukuran = vec2(pw * skala_tampil, ph * skala_tampil);
                    let (rect, _) = ui.allocate_exact_size(ukuran, Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(
                        rect.translate(vec2(0.0, 3.0)),
                        2.0,
                        Color32::from_black_alpha(80),
                    );
                    p.rect_filled(rect, 0.0, Color32::WHITE);
                    let skala_render = (skala_tampil * ppd).min(4.0);
                    let terlihat = ui.is_rect_visible(rect.expand(ukuran.y));
                    match pdf.tekstur.get(&i) {
                        Some((s, t)) => {
                            ui.painter().image(
                                t.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            // Render ulang bila zoom berubah cukup jauh.
                            if terlihat
                                && (s / skala_render - 1.0).abs() > 0.2
                                && !pdf.diminta.contains(&i)
                            {
                                pdf.diminta.insert(i);
                                pdf.render.minta(i, skala_render);
                            }
                        }
                        None => {
                            ui.put(
                                Rect::from_center_size(rect.center(), vec2(24.0, 24.0)),
                                egui::Spinner::new().size(22.0).color(Color32::GRAY),
                            );
                            if terlihat && !pdf.diminta.contains(&i) {
                                pdf.diminta.insert(i);
                                pdf.render.minta(i, skala_render);
                            }
                        }
                    }
                    // Lepas tekstur halaman yang jauh dari layar (hemat memori).
                    if !ui.is_rect_visible(rect.expand(ukuran.y * 3.0)) {
                        pdf.tekstur.remove(&i);
                    }
                    ui.label(
                        RichText::new(format!("{}", i + 1))
                            .size(11.5)
                            .color(Color32::from_gray(160)),
                    );
                    ui.add_space(6.0);
                }
                ui.add_space(12.0);
            });
        });
    None
}

fn isi_teks(ui: &mut egui::Ui, pal: &Palette, area: Rect, teks: &str, terpotong: bool) {
    let kertas = Rect::from_center_size(
        area.center(),
        vec2(
            (area.width() - 80.0).clamp(300.0, 980.0),
            area.height() - 24.0,
        ),
    );
    ui.painter().rect_filled(kertas, 8.0, pal.list_bg);
    let mut anak = ui.new_child(egui::UiBuilder::new().max_rect(kertas.shrink(16.0)));
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(&mut anak, |ui| {
            if terpotong {
                ui.label(
                    RichText::new("Berkas besar: hanya 512 KB pertama yang ditampilkan.")
                        .size(12.0)
                        .color(pal.text_secondary),
                );
                ui.add_space(6.0);
            }
            ui.add(
                egui::Label::new(
                    RichText::new(teks)
                        .font(egui::FontId::monospace(13.5))
                        .color(pal.text),
                )
                .selectable(true)
                .extend(),
            );
        });
}

fn tidak_didukung(
    ui: &mut egui::Ui,
    pal: &Palette,
    area: Rect,
    msg: &ChatMessage,
) -> Option<AksiPenampil> {
    let c = area.center();
    let nama = msg
        .media
        .as_deref()
        .and_then(|m| m.nama.clone())
        .unwrap_or_else(|| "Dokumen".to_owned());
    ui.painter().text(
        c - vec2(0.0, 60.0),
        Align2::CENTER_CENTER,
        ikon::DOKUMEN,
        egui::FontId::new(64.0, theme::ikon_family()),
        Color32::from_gray(200),
    );
    ui.painter().text(
        c + vec2(0.0, 4.0),
        Align2::CENTER_CENTER,
        nama,
        theme::font_semibold(17.0),
        Color32::WHITE,
    );
    ui.painter().text(
        c + vec2(0.0, 30.0),
        Align2::CENTER_CENTER,
        "Pratinjau belum tersedia untuk jenis berkas ini.",
        theme::font(13.5),
        Color32::from_gray(190),
    );
    let r = Rect::from_center_size(c + vec2(0.0, 76.0), vec2(220.0, 38.0));
    let resp = ui.put(
        r,
        egui::Button::new(
            RichText::new("Buka dengan aplikasi lain")
                .color(pal.on_accent)
                .size(14.0),
        )
        .fill(pal.accent)
        .corner_radius(19),
    );
    resp.clicked().then_some(AksiPenampil::BukaLuar)
}

/// Deretan gambar kecil foto/video chat di bawah, yang aktif diberi bingkai.
fn deret_kecil(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    p: &Penampil,
    rect: Rect,
) -> Option<AksiPenampil> {
    let mut aksi = None;
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_black_alpha(90));
    let sisi = 56.0;
    let jarak = 6.0;
    let i_aktif = p.daftar.iter().position(|m| m.id == p.msg.id).unwrap_or(0);
    // Pusatkan yang aktif; tampilkan sebanyak yang muat.
    let muat = ((rect.width() - 40.0) / (sisi + jarak)).floor().max(1.0) as usize;
    let mulai = i_aktif
        .saturating_sub(muat / 2)
        .min(p.daftar.len().saturating_sub(muat));
    let akhir = (mulai + muat).min(p.daftar.len());
    let total = (akhir - mulai) as f32 * (sisi + jarak) - jarak;
    let mut x = rect.center().x - total / 2.0;
    for m in &p.daftar[mulai..akhir] {
        let r = Rect::from_min_size(pos2(x, rect.center().y - sisi / 2.0), vec2(sisi, sisi));
        let resp = ui
            .interact(r, ui.scope_id().with(("deret", &m.id)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let t = m.media.as_deref().and_then(|x| {
            view.media
                .and_then(|mv| mv.thumb(ui.ctx(), &m.chat_id, &m.id, x.thumb.as_deref()))
        });
        let painter = ui.painter();
        match t {
            Some(t) => {
                let u = t.resolution_vec2().max(vec2(1.0, 1.0));
                let s = (sisi / u.x).max(sisi / u.y);
                let uv = Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2(sisi / (u.x * s), sisi / (u.y * s)),
                );
                egui::Image::new(&t).uv(uv).corner_radius(4).paint_at(ui, r);
            }
            None => {
                painter.rect_filled(r, 4.0, Color32::from_white_alpha(30));
            }
        }
        let painter = ui.painter();
        if m.media
            .as_deref()
            .is_some_and(|x| x.jenis != JenisMedia::Gambar)
        {
            crate::icons::play(painter, r.center(), 18.0, Color32::WHITE);
        }
        if m.id == p.msg.id {
            painter.rect_stroke(
                r.expand(1.5),
                5.0,
                egui::Stroke::new(2.5, pal.accent),
                egui::StrokeKind::Outside,
            );
        } else if !resp.hovered() {
            painter.rect_filled(r, 4.0, Color32::from_black_alpha(90));
        }
        if resp.clicked() && m.id != p.msg.id {
            aksi = Some(AksiPenampil::Ke(Box::new(m.clone())));
        }
        x += sisi + jarak;
    }
    aksi
}

/// Isi penampil untuk berkas yang sudah ada di disk, menurut jenis pesan.
pub fn siapkan(
    msg: &ChatMessage,
    berkas: PathBuf,
    sementara: Option<egui::TextureHandle>,
) -> IsiPenampil {
    let jenis = msg.media.as_deref().map(|m| m.jenis);
    let nama = msg
        .media
        .as_deref()
        .and_then(|m| m.nama.clone())
        .unwrap_or_else(|| berkas.to_string_lossy().into_owned());
    let mime = msg
        .media
        .as_deref()
        .and_then(|m| m.detail.clone())
        .unwrap_or_default();
    match jenis {
        Some(JenisMedia::Gambar) => IsiPenampil::Foto(Foto::buka(berkas, sementara)),
        Some(JenisMedia::Video | JenisMedia::Gif) => match Video::buka(berkas) {
            Ok(v) => IsiPenampil::Video(Box::new(v)),
            Err(e) => IsiPenampil::Gagal(e),
        },
        Some(JenisMedia::Dokumen) => {
            let ext = nama
                .rsplit_once('.')
                .map_or("", |(_, e)| e)
                .to_ascii_lowercase();
            if ext == "pdf" || mime == "application/pdf" {
                match std::fs::read(&berkas)
                    .map_err(|e| e.to_string())
                    .and_then(Pdf::buka)
                {
                    Ok(p) => IsiPenampil::Pdf(Box::new(p)),
                    Err(e) => IsiPenampil::Gagal(e),
                }
            } else if pemutar::adalah_teks(&nama) || mime.starts_with("text/") {
                match pemutar::baca_teks(&berkas) {
                    Ok((isi, terpotong)) => IsiPenampil::Teks { isi, terpotong },
                    Err(e) => IsiPenampil::Gagal(e),
                }
            } else if matches!(
                ext.as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp"
            ) {
                IsiPenampil::Foto(Foto::buka(berkas, None))
            } else if ext == "mp4" || mime == "video/mp4" {
                match Video::buka(berkas) {
                    Ok(v) => IsiPenampil::Video(Box::new(v)),
                    Err(e) => IsiPenampil::Gagal(e),
                }
            } else {
                IsiPenampil::TidakDidukung(berkas)
            }
        }
        _ => IsiPenampil::TidakDidukung(berkas),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(nama: &str) -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("data")
            .join(nama)
    }

    fn dok(nama: &str, mime: &str) -> ChatMessage {
        ChatMessage {
            id: "d".into(),
            media: Some(Box::new(crate::model::InfoMedia {
                jenis: JenisMedia::Dokumen,
                nama: Some(nama.into()),
                detail: Some(mime.into()),
                ..Default::default()
            })),
            ..Default::default()
        }
    }

    #[test]
    fn jenis_isi_menurut_berkas() {
        assert!(matches!(
            siapkan(
                &dok("laporan.pdf", "application/pdf"),
                data("dokumen.pdf"),
                None
            ),
            IsiPenampil::Pdf(_)
        ));
        let dir = crate::testutil::TempDir::new("penampil");
        let teks = dir.path().join("catatan.txt");
        std::fs::write(&teks, "halo").unwrap();
        match siapkan(&dok("catatan.txt", "text/plain"), teks, None) {
            IsiPenampil::Teks { isi, terpotong } => {
                assert_eq!((isi.as_str(), terpotong), ("halo", false))
            }
            _ => panic!("harus teks"),
        }
        assert!(matches!(
            siapkan(
                &dok("data.xlsx", "application/vnd.ms-excel"),
                data("dokumen.pdf"),
                None
            ),
            IsiPenampil::TidakDidukung(_)
        ));
        // PDF rusak: galat, bukan panik.
        let rusak = dir.path().join("rusak.pdf");
        std::fs::write(&rusak, "bukan pdf").unwrap();
        assert!(matches!(
            siapkan(&dok("rusak.pdf", "application/pdf"), rusak, None),
            IsiPenampil::Gagal(_)
        ));
        let mut video = dok("klip.mp4", "video/mp4");
        video.media.as_mut().unwrap().jenis = JenisMedia::Video;
        assert!(matches!(
            siapkan(&video, data("video.mp4"), None),
            IsiPenampil::Video(_)
        ));
    }

    #[test]
    fn video_berhenti_sendiri_di_akhir() {
        let ctx = egui::Context::default();
        let mut v = Video::buka(data("video.mp4")).unwrap();
        v.putar(None);
        let batas = Instant::now();
        while v.main && batas.elapsed().as_secs() < 10 {
            v.perbarui(&ctx, None);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!v.main, "berhenti setelah {:?}", batas.elapsed());
        assert!((v.detik(None) - v.info.durasi).abs() < 1e-9);
        assert!(v.tekstur.is_some());
        // Putar lagi dari awal.
        v.putar(None);
        assert!(v.detik(None) < 0.2);
    }

    #[test]
    fn video_jeda_lanjut_dan_cari() {
        let mut v = Video::buka(data("video.mp4")).unwrap();
        assert!((v.info.durasi - 1.0).abs() < 0.1);
        assert_eq!(v.detik(None), 0.0);
        v.putar(None);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let t = v.detik(None);
        assert!(t > 0.09, "jam dinding berjalan: {t}");
        v.jeda(None);
        let t2 = v.detik(None);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(v.detik(None), t2, "berhenti saat dijeda");
        v.cari(0.5, None);
        assert_eq!(v.detik(None), 0.5);
        v.cari(99.0, None);
        assert!(
            (v.detik(None) - v.info.durasi).abs() < 1e-9,
            "dibatasi durasi"
        );
    }
}
