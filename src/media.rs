//! Lampiran pesan: nama berkas tembolok, ekstensi, dan hasil unduhan yang
//! dikirim ke tampilan. Bagian yang menyentuh jaringan ada di `backend`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui;

use crate::model::JenisMedia;

/// Hasil mengunduh lampiran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HasilMedia {
    /// Gambar/stiker yang sudah didekode (RGBA, sudah diperkecil), beserta
    /// berkas aslinya untuk dibuka penuh.
    Gambar {
        lebar: usize,
        tinggi: usize,
        rgba: Vec<u8>,
        berkas: PathBuf,
    },
    /// Stiker bergerak: bingkai-bingkai RGBA (ukuran sama) dan jedanya (ms).
    Animasi {
        lebar: usize,
        tinggi: usize,
        bingkai: Vec<(Vec<u8>, u32)>,
        berkas: PathBuf,
    },
    /// Berkas siap di disk (video, audio, dokumen).
    Berkas(PathBuf),
    /// Gagal; pesannya untuk ditampilkan.
    Gagal(String),
}

/// Sisi terpanjang stiker bergerak (lebih kecil supaya hemat memori).
pub const SISI_ANIMASI: u32 = 200;
/// Paling banyak bingkai stiker bergerak yang disimpan.
pub const MAKS_BINGKAI: usize = 90;

/// Mendekode WebP bergerak menjadi bingkai-bingkai. `Ok(None)` bila bukan
/// gambar bergerak (atau hanya satu bingkai).
#[allow(clippy::type_complexity)]
pub fn dekode_animasi(
    bytes: &[u8],
    maks_sisi: u32,
) -> Result<Option<(usize, usize, Vec<(Vec<u8>, u32)>)>, String> {
    use image::AnimationDecoder;
    let Ok(dekoder) = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)) else {
        return Ok(None);
    };
    if !dekoder.has_animation() {
        return Ok(None);
    }
    let mut out = Vec::new();
    let mut ukuran = (0usize, 0usize);
    for bingkai in dekoder.into_frames().take(MAKS_BINGKAI) {
        let bingkai = bingkai.map_err(|e| e.to_string())?;
        let (num, den) = bingkai.delay().numer_denom_ms();
        // Jeda 0 atau sangat kecil diperlakukan 100 ms, seperti peramban.
        let jeda = num.checked_div(den).unwrap_or(100);
        let jeda = if jeda < 20 { 100 } else { jeda.min(5000) };
        let mut gambar = image::DynamicImage::ImageRgba8(bingkai.into_buffer());
        if gambar.width().max(gambar.height()) > maks_sisi {
            gambar = gambar.resize(maks_sisi, maks_sisi, image::imageops::FilterType::Triangle);
        }
        let rgba = gambar.to_rgba8();
        ukuran = (rgba.width() as usize, rgba.height() as usize);
        out.push((rgba.into_raw(), jeda));
    }
    if out.len() < 2 {
        return Ok(None);
    }
    Ok(Some((ukuran.0, ukuran.1, out)))
}

/// Stiker bergerak yang siap ditampilkan: tekstur tiap bingkai dan jedanya.
pub struct Animasi {
    pub bingkai: Vec<egui::TextureHandle>,
    pub jeda: Vec<u32>,
}

impl Animasi {
    /// Bingkai yang tampil pada waktu `detik` (sejak aplikasi mulai), dan
    /// berapa milidetik lagi bingkai berikutnya.
    pub fn pada(&self, detik: f64) -> (&egui::TextureHandle, u32) {
        let total: u64 = self.jeda.iter().map(|&j| u64::from(j)).sum::<u64>().max(1);
        let mut t = (detik * 1000.0) as u64 % total;
        for (i, &j) in self.jeda.iter().enumerate() {
            let j = u64::from(j);
            if t < j {
                return (&self.bingkai[i], (j - t) as u32);
            }
            t -= j;
        }
        (&self.bingkai[0], 100)
    }
}

/// Batas ukuran unduhan satu lampiran (WhatsApp sendiri membatasi 2 GB untuk
/// dokumen; klien ini memilih batas yang lebih hemat).
pub const MAKS_UNDUH: u64 = 512 * 1024 * 1024;

/// Sisi terpanjang gambar yang ditampilkan di gelembung (piksel).
pub const SISI_GAMBAR: u32 = 1280;
/// Sisi terpanjang stiker yang ditampilkan.
pub const SISI_STIKER: u32 = 384;

/// Ekstensi berkas menurut jenis dan MIME/nama aslinya.
pub fn ekstensi(jenis: JenisMedia, mime: Option<&str>, nama: Option<&str>) -> String {
    if let Some(nama) = nama
        && let Some((_, ext)) = nama.rsplit_once('.')
        && (1..=8).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return ext.to_ascii_lowercase();
    }
    let dari_mime = mime.and_then(|m| {
        let m = m.split(';').next().unwrap_or(m).trim();
        Some(match m {
            "image/jpeg" => "jpg",
            "image/png" => "png",
            "image/webp" => "webp",
            "image/gif" => "gif",
            "video/mp4" => "mp4",
            "video/3gpp" => "3gp",
            "audio/ogg" => "ogg",
            "audio/mpeg" => "mp3",
            "audio/mp4" | "audio/aac" => "m4a",
            "application/pdf" => "pdf",
            _ => return None,
        })
    });
    dari_mime
        .unwrap_or(match jenis {
            JenisMedia::Gambar => "jpg",
            JenisMedia::Video | JenisMedia::Gif => "mp4",
            JenisMedia::PesanSuara | JenisMedia::Audio => "ogg",
            JenisMedia::Stiker => "webp",
            _ => "bin",
        })
        .to_owned()
}

/// Jenis lampiran dan MIME untuk berkas yang akan dikirim, menurut
/// ekstensinya. Berkas lain dikirim sebagai dokumen.
pub fn jenis_berkas(nama: &str) -> (JenisMedia, &'static str) {
    let ext = nama
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => (JenisMedia::Gambar, "image/jpeg"),
        "png" => (JenisMedia::Gambar, "image/png"),
        "webp" => (JenisMedia::Gambar, "image/webp"),
        "mp4" | "m4v" => (JenisMedia::Video, "video/mp4"),
        "3gp" => (JenisMedia::Video, "video/3gpp"),
        "mp3" => (JenisMedia::Audio, "audio/mpeg"),
        "ogg" | "opus" => (JenisMedia::Audio, "audio/ogg"),
        "m4a" | "aac" => (JenisMedia::Audio, "audio/mp4"),
        "pdf" => (JenisMedia::Dokumen, "application/pdf"),
        "doc" => (JenisMedia::Dokumen, "application/msword"),
        "docx" => (
            JenisMedia::Dokumen,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "xls" => (JenisMedia::Dokumen, "application/vnd.ms-excel"),
        "xlsx" => (
            JenisMedia::Dokumen,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        "ppt" => (JenisMedia::Dokumen, "application/vnd.ms-powerpoint"),
        "pptx" => (
            JenisMedia::Dokumen,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ),
        "txt" => (JenisMedia::Dokumen, "text/plain"),
        "zip" => (JenisMedia::Dokumen, "application/zip"),
        _ => (JenisMedia::Dokumen, "application/octet-stream"),
    }
}

/// Batas ukuran berkas yang dikirim (WhatsApp: 16 MB untuk foto/video
/// biasa; dokumen sampai 2 GB, tetapi klien ini membaca seluruh berkas ke
/// memori, jadi dibatasi lebih kecil).
pub const MAKS_KIRIM_MEDIA: u64 = 64 * 1024 * 1024;
pub const MAKS_KIRIM_DOKUMEN: u64 = 100 * 1024 * 1024;

/// Gambar kecil JPEG (sisi terpanjang 100 px) untuk dikirim bersama foto.
pub fn buat_thumbnail(gambar: &image::DynamicImage) -> Option<Vec<u8>> {
    let kecil = gambar.thumbnail(100, 100).to_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 60);
    enc.encode_image(&kecil).ok()?;
    Some(out)
}

/// Menyiapkan foto untuk dikirim: dikonversi ke JPEG (WhatsApp menampilkan
/// foto sebagai JPEG) dan diperkecil bila sisi terpanjang lebih dari 2560 px.
/// Hasil: (bytes JPEG, lebar, tinggi, gambar kecil).
/// Foto siap kirim: (JPEG, lebar, tinggi, gambar kecil).
pub type FotoSiap = (Vec<u8>, u32, u32, Option<Vec<u8>>);

pub fn siapkan_foto(asli: &[u8]) -> Result<FotoSiap, String> {
    let mut gambar =
        image::load_from_memory(asli).map_err(|e| format!("foto tidak terbaca: {e}"))?;
    if gambar.width().max(gambar.height()) > 2560 {
        gambar = gambar.resize(2560, 2560, image::imageops::FilterType::Triangle);
    }
    let thumb = buat_thumbnail(&gambar);
    let rgb = gambar.to_rgb8();
    let (l, t) = (rgb.width(), rgb.height());
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&rgb)
        .map_err(|e| format!("foto gagal dikodekan: {e}"))?;
    Ok((out, l, t, thumb))
}

/// Lokasi tembolok sebuah lampiran: aman sebagai nama berkas Windows dan
/// unik per (chat, pesan).
pub fn lokasi_berkas(dir: &Path, chat_id: &str, msg_id: &str, ext: &str) -> PathBuf {
    let aman = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .take(80)
            .collect()
    };
    dir.join(format!("{}_{}.{}", aman(chat_id), aman(msg_id), aman(ext)))
}

/// Ukuran tampilan gambar di gelembung, mengikuti rasio aslinya seperti
/// WhatsApp: lebar paling banyak `maks`, tinggi dibatasi agar foto potret
/// tidak terlalu panjang.
pub fn ukuran_tampil(lebar: u32, tinggi: u32, maks: f32) -> (f32, f32) {
    if lebar == 0 || tinggi == 0 {
        return (maks, maks * 0.75);
    }
    let rasio = tinggi as f32 / lebar as f32;
    let l = maks;
    let t = (l * rasio).clamp(maks * 0.35, maks * 1.25);
    (l, t)
}

/// Keadaan lampiran sebuah pesan di sisi tampilan.
pub enum MediaSlot {
    /// Sedang diunduh.
    Menunggu,
    /// Foto/stiker siap ditampilkan; berkas aslinya untuk dibuka penuh.
    Gambar {
        tekstur: egui::TextureHandle,
        berkas: PathBuf,
        /// Bingkai-bingkai stiker bergerak (tekstur pertama = `tekstur`).
        animasi: Option<std::sync::Arc<Animasi>>,
    },
    /// Berkas siap di disk (video, audio, dokumen).
    Berkas(PathBuf),
    /// Gagal diunduh; bisa dicoba lagi dengan mengekliknya.
    Gagal(String),
}

/// Kunci lampiran: (chat, id pesan).
pub type KunciMedia = (String, String);

/// Akses tampilan ke lampiran yang sudah ada, gambar kecil yang didekode
/// sekali, dan pencatat permintaan unduhan untuk frame ini.
pub struct MediaView<'a> {
    pub slots: &'a HashMap<KunciMedia, MediaSlot>,
    pub thumbs: &'a RefCell<HashMap<KunciMedia, Option<egui::TextureHandle>>>,
    /// (chat, pesan, buka setelah siap).
    pub minta: &'a RefCell<Vec<(String, String, bool)>>,
    /// Foto dan stiker diunduh otomatis saat terlihat (pengaturan).
    pub otomatis: bool,
    /// Pesan suara/audio yang sedang aktif di pemutar.
    pub audio: Option<&'a StatusAudio>,
}

/// Keadaan pemutar pesan suara untuk digambar di gelembung.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusAudio {
    pub kunci: KunciMedia,
    pub detik: f64,
    pub durasi: f64,
    pub main: bool,
    /// Sedang diunduh atau didekode.
    pub memuat: bool,
    pub kecepatan: f32,
    /// Gelombang dari suara yang sudah didekode (0..1).
    pub gelombang: Vec<f32>,
    pub galat: Option<String>,
}

impl MediaView<'_> {
    pub fn slot(&self, chat_id: &str, msg_id: &str) -> Option<&MediaSlot> {
        self.slots.get(&(chat_id.to_owned(), msg_id.to_owned()))
    }

    /// Meminta unduhan (sekali per frame per pesan).
    pub fn minta(&self, chat_id: &str, msg_id: &str, buka: bool) {
        let mut minta = self.minta.borrow_mut();
        if let Some(ada) = minta
            .iter_mut()
            .find(|(c, m, _)| c == chat_id && m == msg_id)
        {
            ada.2 |= buka;
        } else {
            minta.push((chat_id.to_owned(), msg_id.to_owned(), buka));
        }
    }

    /// Tekstur gambar kecil yang ikut dalam pesan, didekode sekali.
    pub fn thumb(
        &self,
        ctx: &egui::Context,
        chat_id: &str,
        msg_id: &str,
        bytes: Option<&[u8]>,
    ) -> Option<egui::TextureHandle> {
        let kunci = (chat_id.to_owned(), msg_id.to_owned());
        if let Some(ada) = self.thumbs.borrow().get(&kunci) {
            return ada.clone();
        }
        let tekstur = bytes
            .and_then(|b| crate::avatar::dekode_gambar(b, 320).ok())
            .map(|d| {
                let gambar = egui::ColorImage::from_rgba_unmultiplied([d.lebar, d.tinggi], &d.rgba);
                ctx.load_texture(
                    format!("thumb-{chat_id}-{msg_id}"),
                    gambar,
                    egui::TextureOptions::LINEAR,
                )
            });
        self.thumbs.borrow_mut().insert(kunci, tekstur.clone());
        tekstur
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animasi_memilih_bingkai_menurut_waktu() {
        let ctx = egui::Context::default();
        let t = |n: &str| {
            ctx.load_texture(
                n,
                egui::ColorImage::filled([1, 1], egui::Color32::RED),
                Default::default(),
            )
        };
        let a = Animasi {
            bingkai: vec![t("a"), t("b")],
            jeda: vec![100, 200],
        };
        let (b, sisa) = a.pada(0.05);
        assert_eq!((b.name(), sisa), ("a".to_owned(), 50));
        let (b, sisa) = a.pada(0.15);
        assert_eq!((b.name(), sisa), ("b".to_owned(), 150));
        // Berulang setelah 300 ms.
        let (b, sisa) = a.pada(0.31);
        assert_eq!((b.name(), sisa), ("a".to_owned(), 90));
    }

    #[test]
    fn webp_bergerak_didekode_menjadi_bingkai() {
        // WebP 8x8 dua bingkai (merah 100 ms, biru 200 ms), dibuat dengan Pillow.
        const ANIM: &[u8] = &[
            82, 73, 70, 70, 132, 0, 0, 0, 87, 69, 66, 80, 86, 80, 56, 88, 10, 0, 0, 0, 2, 0, 0, 0,
            7, 0, 0, 7, 0, 0, 65, 78, 73, 77, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 65, 78, 77, 70, 40, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 7, 0, 0, 100, 0, 0, 2, 86, 80, 56, 76, 15, 0, 0, 0,
            47, 7, 192, 1, 0, 7, 16, 253, 143, 254, 7, 34, 162, 255, 1, 0, 65, 78, 77, 70, 40, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 7, 0, 0, 200, 0, 0, 0, 86, 80, 56, 76, 15, 0, 0, 0,
            47, 7, 192, 1, 0, 7, 16, 209, 255, 254, 7, 34, 162, 255, 1, 0,
        ];
        let (l, t, bingkai) = dekode_animasi(ANIM, 100).unwrap().unwrap();
        assert_eq!((l, t), (8, 8));
        assert_eq!(bingkai.len(), 2);
        assert_eq!(bingkai[0].1, 100);
        assert_eq!(bingkai[1].1, 200);
        assert_eq!(&bingkai[0].0[..4], &[255, 0, 0, 255]);
        assert_eq!(&bingkai[1].0[..4], &[0, 0, 255, 255]);
    }

    #[test]
    fn gambar_diam_bukan_animasi() {
        let mut png = Vec::new();
        image::RgbaImage::new(4, 4)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert_eq!(dekode_animasi(&png, 100), Ok(None));
        assert_eq!(dekode_animasi(b"bukan gambar", 100), Ok(None));
    }

    #[test]
    fn ekstensi_dari_nama_lalu_mime_lalu_jenis() {
        assert_eq!(
            ekstensi(
                JenisMedia::Dokumen,
                Some("application/pdf"),
                Some("Lap.PDF")
            ),
            "pdf"
        );
        assert_eq!(
            ekstensi(JenisMedia::Dokumen, Some("application/pdf"), None),
            "pdf"
        );
        assert_eq!(
            ekstensi(JenisMedia::PesanSuara, Some("audio/ogg; codecs=opus"), None),
            "ogg"
        );
        assert_eq!(ekstensi(JenisMedia::Stiker, None, None), "webp");
        assert_eq!(
            ekstensi(JenisMedia::Dokumen, None, Some("tanpa-ekstensi")),
            "bin"
        );
        // Ekstensi aneh dari pengirim tidak dipakai.
        assert_eq!(ekstensi(JenisMedia::Dokumen, None, Some("x.e x e")), "bin");
    }

    #[test]
    fn jenis_berkas_menurut_ekstensi() {
        assert_eq!(
            jenis_berkas("Liburan.JPG"),
            (JenisMedia::Gambar, "image/jpeg")
        );
        assert_eq!(jenis_berkas("klip.mp4").0, JenisMedia::Video);
        assert_eq!(jenis_berkas("lagu.mp3").0, JenisMedia::Audio);
        assert_eq!(
            jenis_berkas("laporan.pdf"),
            (JenisMedia::Dokumen, "application/pdf")
        );
        assert_eq!(jenis_berkas("tanpa_ekstensi").1, "application/octet-stream");
    }

    #[test]
    fn foto_dikonversi_ke_jpeg_dengan_gambar_kecil() {
        let img = image::RgbaImage::from_pixel(300, 200, image::Rgba([200, 30, 30, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let (jpeg, l, t, thumb) = siapkan_foto(&png).unwrap();
        assert_eq!((l, t), (300, 200));
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
        let thumb = thumb.unwrap();
        let kecil = image::load_from_memory(&thumb).unwrap();
        assert!(kecil.width() <= 100 && kecil.height() <= 100);
        assert!(siapkan_foto(b"bukan foto").is_err());
    }

    #[test]
    fn lokasi_berkas_aman_untuk_windows() {
        let p = lokasi_berkas(Path::new("m"), "1203@g.us", "3EB0:AB/..", "jpg");
        assert_eq!(p, Path::new("m").join("1203_g_us_3EB0_AB___.jpg"));
    }

    #[test]
    fn ukuran_tampil_mengikuti_rasio_dengan_batas() {
        assert_eq!(ukuran_tampil(1600, 1200, 300.0), (300.0, 225.0));
        // Potret sangat tinggi dibatasi.
        assert_eq!(ukuran_tampil(100, 1000, 300.0), (300.0, 375.0));
        // Panorama sangat lebar juga.
        assert_eq!(ukuran_tampil(1000, 100, 300.0), (300.0, 105.0));
        assert_eq!(ukuran_tampil(0, 0, 300.0), (300.0, 225.0));
    }
}
