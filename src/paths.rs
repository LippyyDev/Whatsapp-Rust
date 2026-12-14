//! Lokasi berkas data pengguna dan penghapusan sesi saat logout.
//!
//! Pustaka WhatsApp **tidak** menghapus kunci sesi saat `logout()`; ia hanya
//! mencabut perangkat dari server dan menutup koneksi. Kunci di berkas sesi
//! tetap ada. Karena itu aplikasi sendiri yang wajib menghapus berkas sesi.
//!
//! Di Windows, berkas yang masih terbuka tidak bisa dihapus. Bila penghapusan
//! gagal setelah beberapa percobaan, kita menulis berkas penanda dan
//! menyelesaikannya saat aplikasi dibuka lagi, sebelum database apa pun dibuka.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Folder data aplikasi. Bisa diganti lewat variabel lingkungan
/// `RUSTWA_DATA_DIR` (berguna untuk uji coba atau mode portabel).
pub const ENV_FOLDER_DATA: &str = "RUSTWA_DATA_DIR";
const NAMA_FOLDER: &str = "RustWA";
/// Nama folder data versi lama (sebelum berganti nama menjadi RustWA).
const NAMA_FOLDER_LAMA: &str = "Obrolan";

#[derive(Debug, Clone)]
pub struct DataDirs {
    root: PathBuf,
}

impl DataDirs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%APPDATA%\RustWA` di Windows (`~/.local/share/RustWA` di Linux).
    pub fn default_location() -> Option<Self> {
        if let Some(custom) = std::env::var_os(ENV_FOLDER_DATA)
            && !custom.is_empty()
        {
            return Some(Self::new(PathBuf::from(custom)));
        }
        dirs::data_dir().map(|base| {
            let baru = base.join(NAMA_FOLDER);
            // Aplikasi ini dulu bernama "Obrolan": pindahkan datanya (sesi,
            // riwayat, foto) sekali, supaya tidak perlu menautkan ulang.
            let lama = base.join(NAMA_FOLDER_LAMA);
            if !baru.exists()
                && lama.is_dir()
                && let Err(e) = std::fs::rename(&lama, &baru)
            {
                log::warn!("folder data lama tidak bisa dipindah: {e}");
                return Self::new(lama);
            }
            Self::new(baru)
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn ensure(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.root)
    }

    /// Database sesi milik pustaka WhatsApp (berisi kunci akun!).
    pub fn session_db(&self) -> PathBuf {
        self.root.join("sesi.db")
    }

    /// Folder cache foto profil.
    pub fn photo_dir(&self) -> PathBuf {
        self.root.join("foto")
    }

    /// Lampiran yang sudah diunduh (foto, stiker, video, dokumen).
    pub fn media_dir(&self) -> PathBuf {
        self.root.join("media")
    }

    /// Database riwayat pesan milik aplikasi ini.
    pub fn history_db(&self) -> PathBuf {
        self.root.join("riwayat.db")
    }

    fn pending_wipe_marker(&self) -> PathBuf {
        self.root.join("hapus-sesi.tandai")
    }

    /// Semua berkas yang termasuk database sesi (termasuk pendamping SQLite).
    pub fn session_files(&self) -> Vec<PathBuf> {
        let base = self.session_db();
        let name = base
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        ["", "-wal", "-shm", "-journal"]
            .iter()
            .map(|suffix| self.root.join(format!("{name}{suffix}")))
            .collect()
    }
}

/// Menghapus berkas sesi. Berkas yang tidak ada dianggap sudah terhapus.
/// Bila gagal, dicoba lagi sampai `attempts` kali dengan jeda `delay`.
/// Fungsi ini memblokir thread pemanggil selama menunggu.
pub fn wipe_session_files(dirs: &DataDirs, attempts: u32, delay: Duration) -> io::Result<()> {
    let attempts = attempts.max(1);
    let mut last_error = None;
    for attempt in 0..attempts {
        let mut failed = None;
        for file in dirs.session_files() {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => failed = Some(e),
            }
        }
        match failed {
            None => return Ok(()),
            Some(e) => last_error = Some(e),
        }
        if attempt + 1 < attempts {
            std::thread::sleep(delay);
        }
    }
    Err(last_error.unwrap_or_else(|| io::Error::other("gagal menghapus berkas sesi")))
}

/// Menulis penanda: "sesi harus dihapus saat aplikasi dibuka berikutnya".
pub fn set_pending_wipe(dirs: &DataDirs) -> io::Result<()> {
    dirs.ensure()?;
    std::fs::write(dirs.pending_wipe_marker(), b"hapus\n")
}

pub fn has_pending_wipe(dirs: &DataDirs) -> bool {
    dirs.pending_wipe_marker().exists()
}

pub fn clear_pending_wipe(dirs: &DataDirs) -> io::Result<()> {
    match std::fs::remove_file(dirs.pending_wipe_marker()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn dirs_uji(tag: &str) -> (TempDir, DataDirs) {
        let tmp = TempDir::new(tag);
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        (tmp, dirs)
    }

    #[test]
    fn nama_berkas_sesuai_rancangan() {
        let dirs = DataDirs::new("/x/RustWA");
        assert!(dirs.session_db().ends_with("sesi.db"));
        assert!(dirs.history_db().ends_with("riwayat.db"));
        let nama: Vec<String> = dirs
            .session_files()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            nama,
            ["sesi.db", "sesi.db-wal", "sesi.db-shm", "sesi.db-journal"]
        );
    }

    #[test]
    fn folder_dibuat_bila_belum_ada() {
        let tmp = TempDir::new("paths-buat");
        let dirs = DataDirs::new(tmp.path().join("a").join("b"));
        assert!(!dirs.root().exists());
        dirs.ensure().unwrap();
        assert!(dirs.root().is_dir());
    }

    #[test]
    fn menghapus_semua_berkas_sesi_dan_tidak_menyentuh_riwayat() {
        let (_tmp, dirs) = dirs_uji("paths-hapus");
        for f in dirs.session_files() {
            std::fs::write(f, b"x").unwrap();
        }
        std::fs::write(dirs.history_db(), b"riwayat").unwrap();
        wipe_session_files(&dirs, 1, Duration::ZERO).unwrap();
        assert!(dirs.session_files().iter().all(|f| !f.exists()));
        assert!(dirs.history_db().exists());
    }

    #[test]
    fn menghapus_ketika_berkas_tidak_ada_dianggap_berhasil() {
        let (_tmp, dirs) = dirs_uji("paths-kosong");
        wipe_session_files(&dirs, 1, Duration::ZERO).unwrap();
    }

    #[test]
    fn kegagalan_menghapus_dilaporkan_setelah_percobaan_habis() {
        let (_tmp, dirs) = dirs_uji("paths-gagal");
        // Folder berisi tidak bisa dihapus dengan remove_file: meniru berkas terkunci.
        let penghalang = dirs.session_db();
        std::fs::create_dir_all(&penghalang).unwrap();
        std::fs::write(penghalang.join("isi"), b"x").unwrap();
        let hasil = wipe_session_files(&dirs, 3, Duration::from_millis(1));
        assert!(hasil.is_err());
    }

    #[test]
    fn penanda_hapus_tertunda_bisa_dipasang_dan_dicabut() {
        let (_tmp, dirs) = dirs_uji("paths-penanda");
        assert!(!has_pending_wipe(&dirs));
        set_pending_wipe(&dirs).unwrap();
        assert!(has_pending_wipe(&dirs));
        clear_pending_wipe(&dirs).unwrap();
        assert!(!has_pending_wipe(&dirs));
        clear_pending_wipe(&dirs).unwrap();
    }

    #[test]
    fn lokasi_bawaan_bisa_diganti_lewat_variabel_lingkungan() {
        // Variabel lingkungan bersifat global proses; uji ini satu-satunya yang memakainya.
        let tmp = TempDir::new("paths-env");
        let lokasi = tmp.path().join("kustom");
        // SAFETY: hanya uji ini yang membaca/menulis variabel tersebut.
        unsafe { std::env::set_var(ENV_FOLDER_DATA, &lokasi) };
        let dirs = DataDirs::default_location().unwrap();
        unsafe { std::env::remove_var(ENV_FOLDER_DATA) };
        assert_eq!(dirs.root(), lokasi);
    }
}
