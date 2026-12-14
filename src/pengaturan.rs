//! Pengaturan: profil sendiri, privasi akun (disimpan di WhatsApp), dan
//! pengaturan lokal aplikasi (tema, notifikasi, unduh otomatis) yang disimpan
//! di berkas `pengaturan.txt` di folder data.

use std::path::Path;

/// Pengaturan lokal aplikasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PengaturanLokal {
    pub tema: Tema,
    /// Tampilkan notifikasi Windows untuk pesan baru.
    pub notifikasi: bool,
    /// Tampilkan isi pesan di notifikasi (kalau tidak: "Pesan baru").
    pub pratinjau_notifikasi: bool,
    /// Unduh foto dan stiker otomatis saat terlihat.
    pub unduh_otomatis: bool,
}

impl Default for PengaturanLokal {
    fn default() -> Self {
        Self {
            tema: Tema::Sistem,
            notifikasi: true,
            pratinjau_notifikasi: true,
            unduh_otomatis: true,
        }
    }
}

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
                _ => {}
            }
        }
        p
    }

    pub fn ke_teks(&self) -> String {
        let b = |x: bool| if x { "1" } else { "0" };
        format!(
            "tema={}\nnotifikasi={}\npratinjau_notifikasi={}\nunduh_otomatis={}\n",
            self.tema.kode(),
            b(self.notifikasi),
            b(self.pratinjau_notifikasi),
            b(self.unduh_otomatis)
        )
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
