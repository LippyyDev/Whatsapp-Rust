//! Diagnosis koneksi. Pustaka WhatsApp hanya menulis kegagalan menyambung ke
//! log ("Failed to connect: ... Will retry..."), bukan ke event, sehingga UI
//! tidak tahu mengapa layar berhenti di "menunggu kode QR". Modul ini menangkap
//! pesan itu dari log dan menerjemahkannya menjadi petunjuk yang bisa dibaca.

use std::sync::{Mutex, PoisonError};

use log::{Level, Log, Metadata, Record};

static GALAT_TERAKHIR: Mutex<Option<String>> = Mutex::new(None);
static JEJAK: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Uji yang menyentuh jejak global harus memegang kunci ini agar tidak saling
/// menghapus saat berjalan paralel.
#[cfg(test)]
pub static KUNCI_UJI: Mutex<()> = Mutex::new(());

/// Jumlah baris jejak yang disimpan (yang terbaru).
const MAKS_JEJAK: usize = 8;

const MAKS_PANJANG: usize = 300;

/// Merapikan pesan galat dari pustaka: membuang bungkus "Failed to connect: ...
/// Will retry..." dan memotong yang terlalu panjang.
pub fn ringkas(pesan: &str) -> String {
    let isi = pesan.trim();
    let isi = isi.strip_prefix("Failed to connect:").unwrap_or(isi).trim();
    let isi = isi.strip_suffix("Will retry...").unwrap_or(isi).trim();
    let isi = isi.trim_end_matches('.').trim();
    if isi.chars().count() <= MAKS_PANJANG {
        return isi.to_owned();
    }
    let mut dipotong: String = isi.chars().take(MAKS_PANJANG).collect();
    dipotong.push('…');
    dipotong
}

/// Dugaan penyebab dalam bahasa Indonesia berdasarkan isi pesan galat.
/// Hanya dugaan: pesan aslinya tetap ditampilkan di sebelahnya.
pub fn dugaan_penyebab(pesan: &str) -> Option<&'static str> {
    let p = pesan.to_lowercase();
    let punya = |kata: &[&str]| kata.iter().any(|k| p.contains(k));
    if punya(&[
        "unknownissuer",
        "invalid peer certificate",
        "certificate",
        "self-signed",
        "self signed",
    ]) {
        Some(
            "Sertifikat HTTPS tidak dipercaya. Biasanya karena antivirus yang memindai \
             HTTPS (fitur SSL/Web Shield), VPN, atau proxy kantor. Coba matikan pemindaian \
             HTTPS di antivirus atau jangan pakai VPN, lalu klik Coba lagi.",
        )
    } else if punya(&[
        "dns",
        "lookup",
        "resolve",
        "no such host",
        "name or service not known",
    ]) {
        Some(
            "Nama server WhatsApp tidak bisa dicari (masalah DNS). Periksa koneksi internet \
             atau coba ganti DNS (mis. 1.1.1.1 atau 8.8.8.8).",
        )
    } else if punya(&["timed out", "timeout", "time out"]) {
        Some(
            "Waktu habis saat menyambung. Periksa internet, matikan VPN/proxy, atau coba \
             jaringan lain (mis. hotspot ponsel). Bila IPv6 di jaringan Anda bermasalah, \
             matikan IPv6 sementara.",
        )
    } else if punya(&[
        "refused",
        "reset",
        "aborted",
        "unreachable",
        "forcibly closed",
    ]) {
        Some(
            "Koneksi ditolak atau diputus di tengah jalan. Firewall, antivirus, atau jaringan \
             mungkin memblokir akses ke web.whatsapp.com.",
        )
    } else if punya(&["sw.js", "version", "status 4", "status 5"]) {
        Some(
            "Gagal mengambil versi WhatsApp Web dari server. Bisa karena jaringan memblokir \
             web.whatsapp.com, atau format situsnya berubah (perlu pembaruan aplikasi).",
        )
    } else {
        None
    }
}

fn simpan(pesan: String) {
    *GALAT_TERAKHIR
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(pesan);
}

/// Galat koneksi terakhir yang dilaporkan pustaka (sudah dirapikan).
pub fn galat_koneksi_terakhir() -> Option<String> {
    GALAT_TERAKHIR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Dipanggil saat berhasil tersambung agar galat lama tidak menyesatkan.
pub fn hapus_galat() {
    *GALAT_TERAKHIR
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
    mulai_jejak();
}

/// Mengosongkan jejak; dipanggil di awal setiap percobaan menyambung.
pub fn mulai_jejak() {
    JEJAK.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// Mencatat satu langkah percobaan menyambung (DNS, TCP, balasan server), ke
/// log dan ke jejak yang ditampilkan di layar. Hanya berisi alamat server dan
/// waktu, tidak ada isi pesan.
pub fn catat_jejak(baris: impl Into<String>) {
    let baris = baris.into();
    log::info!(target: "obrolan::net", "{baris}");
    let mut jejak = JEJAK.lock().unwrap_or_else(PoisonError::into_inner);
    jejak.push(baris);
    if jejak.len() > MAKS_JEJAK {
        let lebih = jejak.len() - MAKS_JEJAK;
        jejak.drain(..lebih);
    }
}

/// Jejak percobaan menyambung terakhir, dari yang lama ke yang baru.
pub fn jejak_koneksi() -> Vec<String> {
    JEJAK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Logger yang meneruskan semuanya ke logger asli, sambil mencatat kegagalan
/// menyambung dari pustaka untuk ditampilkan di UI.
pub struct TeeLogger<L: Log> {
    pub inner: L,
}

impl<L: Log> Log for TeeLogger<L> {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.inner.enabled(metadata) || metadata.level() == Level::Error
    }

    fn log(&self, record: &Record) {
        if record.level() == Level::Error && record.target().starts_with("whatsapp_rust") {
            let pesan = record.args().to_string();
            if pesan.starts_with("Failed to connect") {
                simpan(ringkas(&pesan));
            }
        }
        self.inner.log(record);
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ringkas_membuang_bungkus_dan_titik() {
        assert_eq!(
            ringkas("Failed to connect: handshake: io error: timed out. Will retry..."),
            "handshake: io error: timed out"
        );
        assert_eq!(ringkas("  pesan biasa.  "), "pesan biasa");
    }

    #[test]
    fn ringkas_memotong_pesan_panjang_dengan_aman() {
        let panjang = "é".repeat(1000);
        let hasil = ringkas(&panjang);
        assert_eq!(hasil.chars().count(), MAKS_PANJANG + 1);
        assert!(hasil.ends_with('…'));
    }

    #[test]
    fn dugaan_penyebab_dikenali_dari_isi_pesan() {
        let kenal = |p: &str| dugaan_penyebab(p).unwrap_or("");
        assert!(kenal("invalid peer certificate: UnknownIssuer").contains("antivirus"));
        assert!(kenal("Dns Failed: resolve dns name 'web.whatsapp.com:443'").contains("DNS"));
        assert!(kenal("connect timed out after 20s").contains("Waktu habis"));
        assert!(
            kenal("connection refused (os error 10061)").contains("firewall")
                || kenal("connection refused").contains("Firewall")
        );
        assert!(kenal("HTTP request to https://web.whatsapp.com/sw.js failed").contains("versi"));
        assert!(dugaan_penyebab("sesuatu yang tidak dikenal").is_none());
    }

    struct Diam;
    impl Log for Diam {
        fn enabled(&self, _: &Metadata) -> bool {
            true
        }
        fn log(&self, _: &Record) {}
        fn flush(&self) {}
    }

    #[test]
    fn jejak_dibatasi_dan_bisa_dikosongkan() {
        let _kunci = KUNCI_UJI.lock().unwrap_or_else(PoisonError::into_inner);
        // Memakai awalan unik karena jejak bersifat global antar uji.
        mulai_jejak();
        for i in 0..(MAKS_JEJAK + 4) {
            catat_jejak(format!("uji-jejak {i}"));
        }
        let jejak = jejak_koneksi();
        let milik_uji: Vec<_> = jejak
            .iter()
            .filter(|b| b.starts_with("uji-jejak"))
            .collect();
        assert!(milik_uji.len() <= MAKS_JEJAK);
        assert!(jejak.len() <= MAKS_JEJAK);
        assert!(
            jejak
                .last()
                .is_some_and(|b| b.ends_with(&format!("{}", MAKS_JEJAK + 3)))
        );
        mulai_jejak();
        assert!(jejak_koneksi().iter().all(|b| !b.starts_with("uji-jejak")));
    }

    #[test]
    fn logger_menangkap_hanya_kegagalan_koneksi_dari_pustaka() {
        hapus_galat();
        let tee = TeeLogger { inner: Diam };
        let rekam = |level, target: &str, pesan: &str| {
            tee.log(
                &Record::builder()
                    .level(level)
                    .target(target)
                    .args(format_args!("{pesan}"))
                    .build(),
            );
        };
        // Bukan dari pustaka, atau bukan galat koneksi: diabaikan.
        rekam(
            Level::Error,
            "obrolan::backend",
            "Failed to connect: x. Will retry...",
        );
        rekam(Level::Error, "whatsapp_rust::client", "hal lain yang rusak");
        rekam(
            Level::Warn,
            "whatsapp_rust::client",
            "Failed to connect: peringatan. Will retry...",
        );
        assert_eq!(galat_koneksi_terakhir(), None);
        // Yang dicari.
        rekam(
            Level::Error,
            "whatsapp_rust::client::lifecycle",
            "Failed to connect: io error: timed out. Will retry...",
        );
        assert_eq!(
            galat_koneksi_terakhir().as_deref(),
            Some("io error: timed out")
        );
        hapus_galat();
        assert_eq!(galat_koneksi_terakhir(), None);
    }
}
