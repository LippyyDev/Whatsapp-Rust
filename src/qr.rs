//! Matriks QR untuk digambar di jendela. Murni, tanpa UI.

use qrcode::{Color, QrCode};

/// Jumlah modul kosong di sekeliling kode (standar QR: 4; 2 cukup terbaca
/// pada layar dengan latar putih dan menghemat ruang).
pub const ZONA_TENANG: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrModules {
    width: usize,
    dark: Vec<bool>,
}

impl QrModules {
    /// Membuat matriks dari teks. `None` bila teks terlalu panjang untuk QR.
    pub fn new(data: &str) -> Option<Self> {
        let code = QrCode::new(data.as_bytes()).ok()?;
        let width = code.width();
        let dark = code
            .to_colors()
            .into_iter()
            .map(|c| c == Color::Dark)
            .collect();
        Some(Self { width, dark })
    }

    /// Lebar satu sisi, tidak termasuk zona tenang.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Lebar satu sisi termasuk zona tenang di kedua sisi.
    pub fn total_width(&self) -> usize {
        self.width + 2 * ZONA_TENANG
    }

    /// Apakah modul pada koordinat (x, y) gelap. Koordinat di luar kode
    /// (zona tenang) dianggap terang.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.width && self.dark[y * self.width + x]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ukuran_mengikuti_versi_qr() {
        // Teks pendek memakai QR versi 1: 21x21 modul.
        let qr = QrModules::new("halo").unwrap();
        assert_eq!(qr.width(), 21);
        assert_eq!(qr.total_width(), 25);
    }

    #[test]
    fn pola_pencari_ada_di_tiga_sudut() {
        let qr = QrModules::new("halo").unwrap();
        let w = qr.width();
        // Sudut pola pencari selalu gelap: kiri atas, kanan atas, kiri bawah.
        assert!(qr.is_dark(0, 0));
        assert!(qr.is_dark(w - 1, 0));
        assert!(qr.is_dark(0, w - 1));
    }

    #[test]
    fn di_luar_kode_dianggap_terang() {
        let qr = QrModules::new("halo").unwrap();
        assert!(!qr.is_dark(qr.width(), 0));
        assert!(!qr.is_dark(0, qr.width()));
    }

    #[test]
    fn isi_berbeda_menghasilkan_pola_berbeda_dan_isi_sama_sama() {
        let a = QrModules::new("abc").unwrap();
        let b = QrModules::new("abd").unwrap();
        assert_ne!(a, b);
        assert_eq!(a, QrModules::new("abc").unwrap());
    }

    #[test]
    fn muatan_pairing_ukuran_nyata_muat() {
        // Muatan pairing WhatsApp berukuran sekitar 130-160 karakter.
        let data = "2@".to_owned() + &"x".repeat(150);
        let qr = QrModules::new(&data).unwrap();
        assert!(qr.width() > 21 && qr.width() < 100);
    }

    #[test]
    fn teks_terlalu_panjang_ditolak_tanpa_panik() {
        assert!(QrModules::new(&"x".repeat(10_000)).is_none());
    }
}
