//! Pengaturan: profil sendiri, privasi akun (disimpan di WhatsApp), dan
//! pengaturan lokal aplikasi (tema, notifikasi, unduh otomatis) yang disimpan
//! di berkas `pengaturan.txt` di folder data.

use std::path::Path;

/// Pengaturan lokal aplikasi.
#[derive(Debug, Clone, PartialEq)]
pub struct PengaturanLokal {
    pub tema: Tema,
    /// Tampilkan notifikasi Windows untuk pesan baru.
    pub notifikasi: bool,
    /// Tampilkan isi pesan di notifikasi (kalau tidak: "Pesan baru").
    pub pratinjau_notifikasi: bool,
    /// Unduh foto dan stiker otomatis saat terlihat.
    pub unduh_otomatis: bool,
    /// Warna aksen (tombol, centang, gelembung keluar).
    pub aksen: Aksen,
    /// Skala tampilan dalam persen (80–150).
    pub skala: u32,
    /// Latar percakapan (dan latar kaca pada mode Liquid Glass).
    pub latar: Latar,
    /// Gambar latar pilihan sendiri, untuk [`Latar::Gambar`].
    pub gambar_latar: Option<std::path::PathBuf>,
    /// Mode Liquid Glass dan tingkat-tingkatnya.
    pub kaca: Kaca,
}

impl Default for PengaturanLokal {
    fn default() -> Self {
        Self {
            tema: Tema::Sistem,
            notifikasi: true,
            pratinjau_notifikasi: true,
            unduh_otomatis: true,
            aksen: Aksen::Hijau,
            skala: 100,
            latar: Latar::Pola,
            gambar_latar: None,
            kaca: Kaca::default(),
        }
    }
}

/// Batas skala tampilan (persen).
pub const SKALA_MIN: u32 = 80;
pub const SKALA_MAKS: u32 = 150;

/// Warna aksen yang bisa dipilih.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Aksen {
    Hijau,
    Biru,
    Ungu,
    Merah,
    Oranye,
    MerahMuda,
    Toska,
}

impl Aksen {
    pub const SEMUA: [Aksen; 7] = [
        Self::Hijau,
        Self::Biru,
        Self::Ungu,
        Self::MerahMuda,
        Self::Merah,
        Self::Oranye,
        Self::Toska,
    ];

    pub fn kode(self) -> &'static str {
        match self {
            Self::Hijau => "hijau",
            Self::Biru => "biru",
            Self::Ungu => "ungu",
            Self::Merah => "merah",
            Self::Oranye => "oranye",
            Self::MerahMuda => "merahmuda",
            Self::Toska => "toska",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hijau => "Hijau",
            Self::Biru => "Biru",
            Self::Ungu => "Ungu",
            Self::Merah => "Merah",
            Self::Oranye => "Oranye",
            Self::MerahMuda => "Merah muda",
            Self::Toska => "Toska",
        }
    }

    /// Warna RGB aksen.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Hijau => [33, 192, 99],
            Self::Biru => [59, 130, 246],
            Self::Ungu => [139, 92, 246],
            Self::Merah => [239, 68, 68],
            Self::Oranye => [245, 158, 11],
            Self::MerahMuda => [236, 72, 153],
            Self::Toska => [20, 184, 166],
        }
    }

    fn dari_kode(v: &str) -> Self {
        Self::SEMUA
            .into_iter()
            .find(|a| a.kode() == v)
            .unwrap_or(Self::Hijau)
    }
}

/// Latar percakapan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Latar {
    /// Pola garis WhatsApp (bawaan).
    Pola,
    /// Warna polos.
    Polos,
    /// Gradien bawaan ke-n (lihat [`GRADIEN`]).
    Gradien(u8),
    /// Gambar pilihan sendiri ([`PengaturanLokal::gambar_latar`]).
    Gambar,
}

/// Gradien latar bawaan: nama dan titik-titik warnanya (RGB).
pub const GRADIEN: [(&str, [[u8; 3]; 4]); 6] = [
    (
        "Aurora",
        [[12, 20, 46], [24, 160, 140], [120, 70, 200], [20, 90, 160]],
    ),
    (
        "Senja",
        [
            [255, 122, 89],
            [255, 196, 102],
            [190, 70, 140],
            [60, 40, 110],
        ],
    ),
    (
        "Laut",
        [[0, 70, 140], [0, 170, 200], [120, 220, 230], [10, 40, 90]],
    ),
    (
        "Hutan",
        [[16, 60, 40], [70, 160, 90], [200, 220, 120], [20, 90, 70]],
    ),
    (
        "Permen",
        [
            [255, 170, 200],
            [170, 200, 255],
            [255, 230, 170],
            [200, 160, 255],
        ],
    ),
    (
        "Malam",
        [[10, 10, 24], [60, 30, 110], [200, 60, 120], [20, 30, 70]],
    ),
];

impl Latar {
    fn kode(self) -> String {
        match self {
            Self::Pola => "pola".into(),
            Self::Polos => "polos".into(),
            Self::Gradien(i) => format!("gradien{i}"),
            Self::Gambar => "gambar".into(),
        }
    }

    fn dari_kode(v: &str) -> Self {
        match v {
            "polos" => Self::Polos,
            "gambar" => Self::Gambar,
            _ => match v.strip_prefix("gradien").and_then(|n| n.parse::<u8>().ok()) {
                Some(i) if usize::from(i) < GRADIEN.len() => Self::Gradien(i),
                _ => Self::Pola,
            },
        }
    }

    /// Latar untuk kaca: kaca butuh latar berwarna untuk dibiaskan, jadi pola
    /// dan polos diganti gradien pertama.
    pub fn untuk_kaca(self) -> Self {
        match self {
            Self::Pola | Self::Polos => Self::Gradien(0),
            lain => lain,
        }
    }
}

/// Pengaturan Liquid Glass (lihat `kaca.rs`). Nilai pengali 1,0 = bawaan
/// material "regular" Apple.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kaca {
    pub aktif: bool,
    /// Penggeser transparansi iOS 27: 0 jernih, 0,5 bawaan, 1 berwarna penuh.
    pub transparansi: f32,
    /// Kekuatan pembiasan (lensa di tepi kaca), pengali 0..2.
    pub pembiasan: f32,
    /// Keburaman latar di balik kaca, pengali 0..2.
    pub buram: f32,
    /// Pemisahan warna (dispersi) di tepi, pengali 0..2.
    pub dispersi: f32,
    /// Kilau tepi (specular), pengali 0..2.
    pub kilau: f32,
    /// Tingkat cair: jarak (pt) saat bentuk kaca mulai menyatu seperti cairan.
    pub cair: f32,
    /// Animasi pegas (tekan, muncul, pindah).
    pub animasi: bool,
    /// Kontras tinggi: tepi lebih tegas.
    pub kontras: bool,
    /// Gelembung chat juga dari kaca.
    pub gelembung: bool,
}

impl Default for Kaca {
    fn default() -> Self {
        Self {
            aktif: false,
            transparansi: 0.5,
            pembiasan: 1.0,
            buram: 1.0,
            dispersi: 1.0,
            kilau: 1.0,
            cair: 12.0,
            animasi: true,
            kontras: false,
            gelembung: true,
        }
    }
}

/// Batas tingkat cair (pt).
pub const CAIR_MAKS: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tema {
    Sistem,
    Terang,
    Gelap,
}

impl Tema {
    pub fn kode(self) -> &'static str {
        match self {
            Self::Sistem => "sistem",
            Self::Terang => "terang",
            Self::Gelap => "gelap",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sistem => "Ikuti Windows",
            Self::Terang => "Terang",
            Self::Gelap => "Gelap",
        }
    }
}

impl PengaturanLokal {
    /// Membaca dari teks `kunci=nilai`; kunci tak dikenal diabaikan.
    pub fn dari_teks(teks: &str) -> Self {
        let mut p = Self::default();
        for baris in teks.lines() {
            let Some((k, v)) = baris.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let ya = v == "1" || v.eq_ignore_ascii_case("ya");
            match k {
                "tema" => {
                    p.tema = match v {
                        "terang" => Tema::Terang,
                        "gelap" => Tema::Gelap,
                        _ => Tema::Sistem,
                    }
                }
                "notifikasi" => p.notifikasi = ya,
                "pratinjau_notifikasi" => p.pratinjau_notifikasi = ya,
                "unduh_otomatis" => p.unduh_otomatis = ya,
                "aksen" => p.aksen = Aksen::dari_kode(v),
                "skala" => {
                    if let Ok(n) = v.parse::<u32>() {
                        p.skala = n.clamp(SKALA_MIN, SKALA_MAKS);
                    }
                }
                "latar" => p.latar = Latar::dari_kode(v),
                "gambar_latar" if !v.is_empty() => p.gambar_latar = Some(v.into()),
                "kaca" => p.kaca.aktif = ya,
                "kaca_transparansi" => {
                    p.kaca.transparansi = angka(v, 0.0, 1.0, p.kaca.transparansi)
                }
                "kaca_pembiasan" => p.kaca.pembiasan = angka(v, 0.0, 2.0, p.kaca.pembiasan),
                "kaca_buram" => p.kaca.buram = angka(v, 0.0, 2.0, p.kaca.buram),
                "kaca_dispersi" => p.kaca.dispersi = angka(v, 0.0, 2.0, p.kaca.dispersi),
                "kaca_kilau" => p.kaca.kilau = angka(v, 0.0, 2.0, p.kaca.kilau),
                "kaca_cair" => p.kaca.cair = angka(v, 0.0, CAIR_MAKS, p.kaca.cair),
                "kaca_animasi" => p.kaca.animasi = ya,
                "kaca_kontras" => p.kaca.kontras = ya,
                "kaca_gelembung" => p.kaca.gelembung = ya,
                _ => {}
            }
        }
        if p.latar == Latar::Gambar && p.gambar_latar.is_none() {
            p.latar = Latar::Pola;
        }
        p
    }

    pub fn ke_teks(&self) -> String {
        let b = |x: bool| if x { "1" } else { "0" };
        let k = &self.kaca;
        let mut t = format!(
            "tema={}\nnotifikasi={}\npratinjau_notifikasi={}\nunduh_otomatis={}\n\
             aksen={}\nskala={}\nlatar={}\n",
            self.tema.kode(),
            b(self.notifikasi),
            b(self.pratinjau_notifikasi),
            b(self.unduh_otomatis),
            self.aksen.kode(),
            self.skala,
            self.latar.kode(),
        );
        if let Some(g) = &self.gambar_latar {
            t.push_str(&format!("gambar_latar={}\n", g.display()));
        }
        t.push_str(&format!(
            "kaca={}\nkaca_transparansi={:.2}\nkaca_pembiasan={:.2}\nkaca_buram={:.2}\n\
             kaca_dispersi={:.2}\nkaca_kilau={:.2}\nkaca_cair={:.1}\nkaca_animasi={}\n\
             kaca_kontras={}\nkaca_gelembung={}\n",
            b(k.aktif),
            k.transparansi,
            k.pembiasan,
            k.buram,
            k.dispersi,
            k.kilau,
            k.cair,
            b(k.animasi),
            b(k.kontras),
            b(k.gelembung),
        ));
        t
    }

    /// Faktor zoom egui dari skala tampilan.
    pub fn zoom(&self) -> f32 {
        self.skala.clamp(SKALA_MIN, SKALA_MAKS) as f32 / 100.0
    }

    pub fn muat(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("pengaturan.txt"))
            .map(|t| Self::dari_teks(&t))
            .unwrap_or_default()
    }

    pub fn simpan(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("pengaturan.txt"), self.ke_teks())
    }
}

/// Angka pecahan dari teks, dibatasi `min..=maks`; teks rusak memakai `lama`.
fn angka(v: &str, min: f32, maks: f32, lama: f32) -> f32 {
    v.parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .map_or(lama, |x| x.clamp(min, maks))
}

/// Kategori privasi akun (disimpan di server WhatsApp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KategoriPrivasi {
    TerakhirDilihat,
    Online,
    FotoProfil,
    Info,
    TambahGrup,
    TandaBaca,
    Panggilan,
}

/// Nilai privasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NilaiPrivasi {
    Semua,
    Kontak,
    KontakKecuali,
    TidakAda,
    SamaDenganTerakhirDilihat,
    Dikenal,
}

impl NilaiPrivasi {
    pub fn label(self) -> &'static str {
        match self {
            Self::Semua => "Semua orang",
            Self::Kontak => "Kontak saya",
            Self::KontakKecuali => "Kontak saya, kecuali…",
            Self::TidakAda => "Tidak ada",
            Self::SamaDenganTerakhirDilihat => "Sama dengan terakhir dilihat",
            Self::Dikenal => "Nomor yang dikenal",
        }
    }
}

impl KategoriPrivasi {
    pub const SEMUA: [Self; 7] = [
        Self::TerakhirDilihat,
        Self::Online,
        Self::FotoProfil,
        Self::Info,
        Self::TambahGrup,
        Self::TandaBaca,
        Self::Panggilan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TerakhirDilihat => "Terakhir dilihat",
            Self::Online => "Online",
            Self::FotoProfil => "Foto profil",
            Self::Info => "Info",
            Self::TambahGrup => "Grup (siapa yang bisa menambahkan saya)",
            Self::TandaBaca => "Laporan dibaca (centang biru)",
            Self::Panggilan => "Panggilan (siapa yang bisa menelepon)",
        }
    }

    /// Nilai yang boleh dipilih, mengikuti WhatsApp.
    pub fn pilihan(self) -> &'static [NilaiPrivasi] {
        use NilaiPrivasi::*;
        match self {
            Self::TerakhirDilihat | Self::FotoProfil | Self::Info | Self::TambahGrup => {
                &[Semua, Kontak, TidakAda]
            }
            Self::Online => &[Semua, SamaDenganTerakhirDilihat],
            Self::TandaBaca => &[Semua, TidakAda],
            Self::Panggilan => &[Semua, Dikenal],
        }
    }
}

/// Profil akun sendiri.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfilSaya {
    /// JID nomor telepon sendiri.
    pub jid: String,
    pub nama: String,
    pub info: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn pengaturan_lokal_tersimpan_dan_terbaca() {
        let dir = TempDir::new("pengaturan");
        assert_eq!(
            PengaturanLokal::muat(dir.path()),
            PengaturanLokal::default()
        );
        let p = PengaturanLokal {
            tema: Tema::Gelap,
            notifikasi: false,
            pratinjau_notifikasi: false,
            unduh_otomatis: true,
            aksen: Aksen::Ungu,
            skala: 120,
            latar: Latar::Gambar,
            gambar_latar: Some(dir.path().join("latar saya.jpg")),
            kaca: Kaca {
                aktif: true,
                transparansi: 0.25,
                pembiasan: 1.5,
                buram: 0.5,
                dispersi: 2.0,
                kilau: 0.75,
                cair: 30.0,
                animasi: false,
                kontras: true,
                gelembung: false,
            },
        };
        p.simpan(dir.path()).unwrap();
        assert_eq!(PengaturanLokal::muat(dir.path()), p);
        // Kunci tak dikenal dan baris rusak diabaikan.
        let q = PengaturanLokal::dari_teks("tema=terang\nxyz\nlain=1\nnotifikasi=0");
        assert_eq!(q.tema, Tema::Terang);
        assert!(!q.notifikasi);
        assert!(q.pratinjau_notifikasi);
    }

    #[test]
    fn nilai_rusak_atau_di_luar_batas_dikoreksi() {
        let p = PengaturanLokal::dari_teks(
            "skala=500\nkaca_cair=-3\nkaca_buram=abc\nkaca_pembiasan=NaN\naksen=emas\n\
             latar=gradien99\nkaca_transparansi=0.9",
        );
        assert_eq!(p.skala, SKALA_MAKS);
        assert_eq!(p.kaca.cair, 0.0);
        assert_eq!(p.kaca.buram, 1.0, "teks rusak memakai bawaan");
        assert_eq!(p.kaca.pembiasan, 1.0);
        assert_eq!(p.aksen, Aksen::Hijau);
        assert_eq!(p.latar, Latar::Pola);
        assert_eq!(p.kaca.transparansi, 0.9);
        // Gambar tanpa berkas kembali ke pola.
        assert_eq!(
            PengaturanLokal::dari_teks("latar=gambar").latar,
            Latar::Pola
        );
        assert_eq!(
            PengaturanLokal::dari_teks("latar=gradien3").latar,
            Latar::Gradien(3)
        );
        assert_eq!(Latar::Polos.untuk_kaca(), Latar::Gradien(0));
        assert_eq!(PengaturanLokal::dari_teks("skala=120").zoom(), 1.2);
    }

    #[test]
    fn pilihan_privasi_sesuai_kategori() {
        assert!(
            KategoriPrivasi::TandaBaca
                .pilihan()
                .contains(&NilaiPrivasi::TidakAda)
        );
        assert!(
            !KategoriPrivasi::Online
                .pilihan()
                .contains(&NilaiPrivasi::Kontak)
        );
        for k in KategoriPrivasi::SEMUA {
            assert!(k.pilihan().contains(&NilaiPrivasi::Semua), "{k:?}");
        }
    }
}
