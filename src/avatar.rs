//! Foto profil: cache di disk, validasi alamat unduhan, dekode gambar, dan
//! penggambaran avatar bulat (foto bila ada, siluet bawaan bila belum).

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use eframe::egui::{self, CornerRadius, Pos2, Rect, vec2};

use crate::icons;
use crate::theme::{self, Palette};

/// Foto yang sudah tersimpan dianggap segar selama ini.
pub const TTL_FOTO: Duration = Duration::from_secs(7 * 24 * 3600);
/// "Tidak ada foto / tidak boleh dilihat" diingat sebentar saja.
pub const TTL_KOSONG: Duration = Duration::from_secs(24 * 3600);
/// Gambar dengan piksel lebih banyak dari ini ditolak (cegah bom dekompresi).
const MAKS_PIKSEL: u64 = 4096 * 4096;

/// Nama berkas aman untuk sebuah JID (tanpa pemisah folder atau karakter aneh).
pub fn nama_berkas(jid: &str) -> String {
    let mut nama: String = jid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    nama.truncate(120);
    nama
}

/// Hanya alamat HTTPS di domain WhatsApp/Meta yang boleh diunduh.
pub fn url_foto_aman(url: &str) -> bool {
    let Some(sisa) = url.strip_prefix("https://") else {
        return false;
    };
    let otoritas = sisa.split(['/', '?', '#']).next().unwrap_or("");
    if otoritas.is_empty() || otoritas.contains('@') {
        return false;
    }
    let host = otoritas
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    ["whatsapp.net", "whatsapp.com", "fbcdn.net"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsiCache {
    Foto(Vec<u8>),
    /// Diketahui tidak punya foto / tidak boleh dilihat (belum kedaluwarsa).
    Kosong,
    /// Belum ada di cache atau sudah kedaluwarsa: tanyakan ke server.
    Belum,
}

#[derive(Debug, Clone)]
pub struct CacheFoto {
    dir: PathBuf,
}

impl CacheFoto {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn jalur(&self, jid: &str, akhiran: &str) -> PathBuf {
        self.dir.join(format!("{}.{akhiran}", nama_berkas(jid)))
    }

    fn umur(jalur: &std::path::Path, sekarang: SystemTime) -> Option<Duration> {
        let diubah = std::fs::metadata(jalur).ok()?.modified().ok()?;
        // Jam mundur dianggap baru saja disimpan.
        Some(sekarang.duration_since(diubah).unwrap_or(Duration::ZERO))
    }

    /// Membaca cache. `sekarang` diberikan dari luar agar kedaluwarsa bisa diuji.
    pub fn baca(&self, jid: &str, sekarang: SystemTime) -> IsiCache {
        let foto = self.jalur(jid, "jpg");
        if Self::umur(&foto, sekarang).is_some_and(|u| u < TTL_FOTO)
            && let Ok(bytes) = std::fs::read(&foto)
            && !bytes.is_empty()
        {
            return IsiCache::Foto(bytes);
        }
        if Self::umur(&self.jalur(jid, "none"), sekarang).is_some_and(|u| u < TTL_KOSONG) {
            return IsiCache::Kosong;
        }
        IsiCache::Belum
    }

    pub fn simpan(&self, jid: &str, bytes: &[u8]) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let _ = std::fs::remove_file(self.jalur(jid, "none"));
        std::fs::write(self.jalur(jid, "jpg"), bytes)
    }

    pub fn simpan_kosong(&self, jid: &str) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let _ = std::fs::remove_file(self.jalur(jid, "jpg"));
        std::fs::write(self.jalur(jid, "none"), b"")
    }
}

/// Gambar hasil dekode, siap dijadikan tekstur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dekode {
    pub lebar: usize,
    pub tinggi: usize,
    pub rgba: Vec<u8>,
}

/// Mendekode JPEG/PNG/WebP. Gambar yang terlalu besar ditolak sebelum didekode,
/// dan yang melebihi `maks_sisi` diperkecil.
pub fn dekode_gambar(bytes: &[u8], maks_sisi: u32) -> Result<Dekode, String> {
    let pembaca = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let (l, t) = pembaca.into_dimensions().map_err(|e| e.to_string())?;
    if u64::from(l) * u64::from(t) > MAKS_PIKSEL || l == 0 || t == 0 {
        return Err(format!("ukuran gambar tidak wajar ({l}x{t})"));
    }
    let mut gambar = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    if gambar.width().max(gambar.height()) > maks_sisi {
        gambar = gambar.resize(maks_sisi, maks_sisi, image::imageops::FilterType::Triangle);
    }
    let rgba = gambar.to_rgba8();
    Ok(Dekode {
        lebar: rgba.width() as usize,
        tinggi: rgba.height() as usize,
        rgba: rgba.into_raw(),
    })
}

/// Keadaan foto sebuah kontak/grup di sisi tampilan.
pub enum AvatarSlot {
    Menunggu,
    Kosong,
    Tekstur(egui::TextureHandle),
}

/// Akses baca ke foto yang ada, dan pencatat permintaan untuk yang belum ada.
pub struct AvatarView<'a> {
    pub slots: &'a HashMap<String, AvatarSlot>,
    /// (JID, apakah grup) yang perlu diminta ke backend setelah frame ini.
    pub minta: &'a RefCell<Vec<(String, bool)>>,
    /// Lampiran pesan (foto, stiker, ...). `None` di tampilan tanpa lampiran.
    pub media: Option<&'a crate::media::MediaView<'a>>,
    /// Buku nama, untuk memakai foto nomor telepon bagi LID yang dipetakan.
    pub names: Option<&'a crate::model::NameBook>,
    /// Aksi yang dipilih dari menu sebuah pesan pada frame ini.
    pub aksi: Option<&'a RefCell<Option<crate::chatview::AksiPesan>>>,
    /// Mode pilih: ID pesan yang terpilih di chat terbuka.
    pub dipilih: Option<&'a std::collections::HashSet<String>>,
    /// Mode Liquid Glass: tempat gelembung mendaftarkan bentuk kacanya.
    pub kaca: Option<&'a RefCell<Vec<crate::kaca::BentukTerdaftar>>>,
}

impl AvatarView<'_> {
    /// Menggambar avatar bulat. Bila foto belum ada, dicatat sebagai permintaan
    /// dan sementara dipakai siluet bawaan.
    pub fn gambar(
        &self,
        ui: &egui::Ui,
        pusat: Pos2,
        radius: f32,
        jid: &str,
        grup: bool,
        pal: &Palette,
    ) {
        // LID yang nomornya diketahui memakai foto milik nomor itu (permintaan
        // foto lewat LID sering ditolak server).
        let jid = if grup {
            jid
        } else {
            self.names.and_then(|n| n.nomor_jid(jid)).unwrap_or(jid)
        };
        if jid == crate::model::SENDER_SAYA {
            let (bg, fg) = theme::avatar_colors(jid, pal.dark);
            icons::avatar(ui.painter(), pusat, radius, bg, fg, false);
            return;
        }
        if let Some(AvatarSlot::Tekstur(tekstur)) = self.slots.get(jid) {
            let sisi = radius * 2.0;
            let rect = Rect::from_center_size(pusat, vec2(sisi, sisi));
            egui::Image::new(egui::load::SizedTexture::new(
                tekstur.id(),
                vec2(sisi, sisi),
            ))
            .corner_radius(CornerRadius::same(radius.round() as u8))
            .paint_at(ui, rect);
            return;
        }
        if !self.slots.contains_key(jid) {
            let mut minta = self.minta.borrow_mut();
            if !minta.iter().any(|(j, _)| j == jid) {
                minta.push((jid.to_owned(), grup));
            }
        }
        let (bg, fg) = theme::avatar_colors(jid, pal.dark);
        icons::avatar(ui.painter(), pusat, radius, bg, fg, grup);
    }
}

#[cfg(test)]
// `RawInput` bertanda `non_exhaustive`; uji mengisi bidangnya setelah `default()`.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn png_kecil(l: u32, t: u32) -> Vec<u8> {
        let mut buf = Vec::new();
        let img = image::RgbaImage::from_pixel(l, t, image::Rgba([10, 200, 90, 255]));
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }

    #[test]
    fn nama_berkas_aman_dari_pemisah_folder() {
        assert_eq!(nama_berkas("62811@s.whatsapp.net"), "62811_s.whatsapp.net");
        assert_eq!(nama_berkas("../../etc/passwd"), ".._.._etc_passwd");
        assert!(!nama_berkas("a/b\\c:d").contains(['/', '\\', ':']));
        assert!(nama_berkas(&"x".repeat(500)).len() <= 120);
    }

    #[test]
    fn hanya_domain_whatsapp_dan_meta_yang_diizinkan() {
        for ok in [
            "https://pps.whatsapp.net/v/t61/abc.jpg?stp=dst-jpg",
            "https://media-xyz1-1.cdn.whatsapp.net/v/x",
            "https://scontent.xx.fbcdn.net/v/t39/a.jpg",
            "https://web.whatsapp.com/x",
        ] {
            assert!(url_foto_aman(ok), "seharusnya aman: {ok}");
        }
        for buruk in [
            "http://pps.whatsapp.net/a.jpg",
            "https://evil.com/pps.whatsapp.net/a.jpg",
            "https://pps.whatsapp.net.evil.com/a.jpg",
            "https://evilwhatsapp.net/a.jpg",
            "https://pps.whatsapp.net@evil.com/a.jpg",
            "https://localhost/a.jpg",
            "https://127.0.0.1/a.jpg",
            "ftp://pps.whatsapp.net/a",
            "",
        ] {
            assert!(!url_foto_aman(buruk), "seharusnya ditolak: {buruk}");
        }
    }

    #[test]
    fn cache_menyimpan_membaca_dan_kedaluwarsa() {
        let tmp = TempDir::new("avatar-cache");
        let cache = CacheFoto::new(tmp.path().join("foto"));
        let jid = "62811@s.whatsapp.net";
        let sekarang = SystemTime::now();
        assert_eq!(cache.baca(jid, sekarang), IsiCache::Belum);
        cache.simpan(jid, b"jpegdata").unwrap();
        assert_eq!(
            cache.baca(jid, sekarang),
            IsiCache::Foto(b"jpegdata".to_vec())
        );
        // Lewat TTL: harus diminta ulang ke server.
        let nanti = sekarang + TTL_FOTO + Duration::from_secs(60);
        assert_eq!(cache.baca(jid, nanti), IsiCache::Belum);
    }

    #[test]
    fn penanda_kosong_diingat_sebentar_dan_digantikan_foto() {
        let tmp = TempDir::new("avatar-kosong");
        let cache = CacheFoto::new(tmp.path().join("foto"));
        let jid = "1203@g.us";
        let sekarang = SystemTime::now();
        cache.simpan_kosong(jid).unwrap();
        assert_eq!(cache.baca(jid, sekarang), IsiCache::Kosong);
        let besok = sekarang + TTL_KOSONG + Duration::from_secs(60);
        assert_eq!(cache.baca(jid, besok), IsiCache::Belum);
        // Foto yang baru ditemukan menghapus penanda kosong.
        cache.simpan(jid, b"x").unwrap();
        assert_eq!(cache.baca(jid, sekarang), IsiCache::Foto(b"x".to_vec()));
        // Dan sebaliknya.
        cache.simpan_kosong(jid).unwrap();
        assert_eq!(cache.baca(jid, sekarang), IsiCache::Kosong);
    }

    #[test]
    fn berkas_kosong_di_cache_tidak_dianggap_foto() {
        let tmp = TempDir::new("avatar-rusak");
        let cache = CacheFoto::new(tmp.path().join("foto"));
        cache.simpan("a@s.whatsapp.net", b"").unwrap();
        assert_eq!(
            cache.baca("a@s.whatsapp.net", SystemTime::now()),
            IsiCache::Belum
        );
    }

    #[test]
    fn dekode_png_dan_perkecil_gambar_besar() {
        let kecil = dekode_gambar(&png_kecil(8, 6), 128).unwrap();
        assert_eq!((kecil.lebar, kecil.tinggi), (8, 6));
        assert_eq!(kecil.rgba.len(), 8 * 6 * 4);
        assert_eq!(&kecil.rgba[..4], &[10, 200, 90, 255]);
        let besar = dekode_gambar(&png_kecil(400, 200), 100).unwrap();
        assert_eq!((besar.lebar, besar.tinggi), (100, 50));
    }

    #[test]
    fn dekode_menolak_sampah_dan_ukuran_tidak_wajar() {
        assert!(dekode_gambar(b"bukan gambar", 128).is_err());
        assert!(dekode_gambar(&[], 128).is_err());
        // Header PNG yang mengaku 100000x100000 harus ditolak sebelum dialokasikan.
        let mut png = png_kecil(2, 2);
        png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
        png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
        assert!(dekode_gambar(&png, 128).is_err());
    }

    #[test]
    fn tampilan_meminta_foto_sekali_dan_memakai_tekstur_bila_ada() {
        let ctx = egui::Context::default();
        let minta = RefCell::new(Vec::new());
        let mut slots: HashMap<String, AvatarSlot> = HashMap::new();
        let pal = Palette::DARK;
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)));
        let mut keluaran = ctx.run_ui(raw, |ui| {
            let tampilan = AvatarView {
                slots: &slots,
                minta: &minta,
                media: None,
                names: None,
                aksi: None,
                dipilih: None,
                kaca: None,
            };
            tampilan.gambar(
                ui,
                Pos2::new(50.0, 50.0),
                24.0,
                "a@s.whatsapp.net",
                false,
                &pal,
            );
            tampilan.gambar(
                ui,
                Pos2::new(50.0, 50.0),
                24.0,
                "a@s.whatsapp.net",
                false,
                &pal,
            );
            tampilan.gambar(ui, Pos2::new(90.0, 50.0), 24.0, "g@g.us", true, &pal);
        });
        keluaran.textures_delta.clear();
        assert_eq!(
            minta.borrow().as_slice(),
            [
                ("a@s.whatsapp.net".to_owned(), false),
                ("g@g.us".to_owned(), true)
            ]
        );
        // Sesudah diminta (menunggu) tidak diminta lagi; dengan tekstur tidak panik.
        slots.insert("a@s.whatsapp.net".into(), AvatarSlot::Menunggu);
        let d = dekode_gambar(&png_kecil(4, 4), 64).unwrap();
        let tekstur = ctx.load_texture(
            "uji",
            egui::ColorImage::from_rgba_unmultiplied([d.lebar, d.tinggi], &d.rgba),
            egui::TextureOptions::LINEAR,
        );
        slots.insert("g@g.us".into(), AvatarSlot::Tekstur(tekstur));
        minta.borrow_mut().clear();
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0)));
        let mut keluaran = ctx.run_ui(raw, |ui| {
            let tampilan = AvatarView {
                slots: &slots,
                minta: &minta,
                media: None,
                names: None,
                aksi: None,
                dipilih: None,
                kaca: None,
            };
            tampilan.gambar(
                ui,
                Pos2::new(50.0, 50.0),
                24.0,
                "a@s.whatsapp.net",
                false,
                &pal,
            );
            tampilan.gambar(ui, Pos2::new(90.0, 50.0), 24.0, "g@g.us", true, &pal);
        });
        keluaran.textures_delta.clear();
        assert!(minta.borrow().is_empty());
    }
}
