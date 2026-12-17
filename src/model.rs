//! Tipe data inti aplikasi. Tidak bergantung pada UI maupun pustaka WhatsApp,
//! sehingga seluruh logika di sini bisa diuji tanpa jaringan.

use std::collections::HashMap;

/// Pengenal chat: JID tanpa bagian perangkat, misalnya
/// `62812xxxx@s.whatsapp.net` (pribadi) atau `1203xxxx@g.us` (grup).
pub type ChatId = String;

/// Nilai `sender` yang dipakai untuk semua pesan milik akun sendiri. Dengan
/// begitu satu pesan keluar tidak tercatat ganda walau JID akun berubah
/// bentuk (nomor telepon atau LID).
pub const SENDER_SAYA: &str = "me";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    Direct,
    Group,
}

impl ChatKind {
    /// Mengenali jenis chat dari JID bertipe teks. Mengembalikan `None` untuk
    /// yang belum didukung (status, daftar siaran, kanal, bot).
    pub fn from_jid(jid: &str) -> Option<Self> {
        let (user, server) = jid.split_once('@')?;
        if user.is_empty() {
            return None;
        }
        match server {
            "g.us" => Some(Self::Group),
            "s.whatsapp.net" | "lid" => Some(Self::Direct),
            _ => None,
        }
    }

    pub fn code(self) -> i64 {
        match self {
            Self::Direct => 0,
            Self::Group => 1,
        }
    }

    pub fn from_code(code: i64) -> Self {
        if code == 1 { Self::Group } else { Self::Direct }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageStatus {
    /// Pesan masuk.
    #[default]
    Diterima,
    /// Pesan keluar, sedang dikirim ke server.
    Mengirim,
    /// Pesan keluar, sudah diterima server (satu centang).
    Terkirim,
    /// Pesan keluar, pengiriman gagal.
    Gagal,
    /// Pesan keluar, sudah sampai di perangkat penerima (dua centang).
    Sampai,
    /// Pesan keluar, sudah dibaca penerima (dua centang biru).
    Dibaca,
}

impl MessageStatus {
    pub fn code(self) -> i64 {
        match self {
            Self::Diterima => 0,
            Self::Mengirim => 1,
            Self::Terkirim => 2,
            Self::Gagal => 3,
            Self::Sampai => 4,
            Self::Dibaca => 5,
        }
    }

    pub fn from_code(code: i64) -> Self {
        match code {
            1 => Self::Mengirim,
            2 => Self::Terkirim,
            3 => Self::Gagal,
            4 => Self::Sampai,
            5 => Self::Dibaca,
            _ => Self::Diterima,
        }
    }
}

/// Kutipan pesan yang dibalas.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quote {
    /// JID pengirim pesan yang dikutip, atau [`SENDER_SAYA`] bila milik sendiri.
    pub sender: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatMessage {
    /// ID pesan dari WhatsApp. Hanya unik per (chat, pengirim).
    pub id: String,
    pub chat_id: ChatId,
    /// JID pengirim, atau [`SENDER_SAYA`] untuk pesan sendiri.
    pub sender: String,
    /// Nama tampilan pengirim yang ikut dikirim bersama pesan (push name).
    pub sender_name: Option<String>,
    pub from_me: bool,
    pub text: String,
    /// Detik sejak epoch Unix.
    pub timestamp: i64,
    pub status: MessageStatus,
    /// Pesan yang dibalas, bila ini sebuah balasan.
    pub quote: Option<Quote>,
    pub forwarded: bool,
    pub edited: bool,
    /// Dihapus untuk semua orang; `text` dikosongkan.
    pub deleted: bool,
    /// Lampiran (foto, stiker, video, dokumen, dll). `text` berisi keterangannya.
    pub media: Option<Box<InfoMedia>>,
    /// Reaksi emoji: (emoji, siapa). Siapa = JID atau [`SENDER_SAYA`].
    pub reaksi: Vec<(String, String)>,
    /// Ditandai berbintang.
    pub starred: bool,
    /// Suara polling: (siapa, pilihannya). Siapa = JID atau [`SENDER_SAYA`].
    pub suara: Vec<(String, Vec<String>)>,
}

/// Ringkasan reaksi untuk ditampilkan: emoji berbeda (paling banyak 3,
/// urut terbanyak) dan jumlah total.
pub fn ringkas_reaksi(reaksi: &[(String, String)]) -> (Vec<String>, usize) {
    let mut hitung: Vec<(String, usize)> = Vec::new();
    for (emoji, _) in reaksi {
        match hitung.iter_mut().find(|(e, _)| e == emoji) {
            Some((_, n)) => *n += 1,
            None => hitung.push((emoji.clone(), 1)),
        }
    }
    hitung.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    (
        hitung.into_iter().take(3).map(|(e, _)| e).collect(),
        reaksi.len(),
    )
}

/// Balasan yang sedang dibuat: pesan yang dikutip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balasan {
    pub msg_id: String,
    /// Pengirim pesan yang dikutip (JID atau [`SENDER_SAYA`]).
    pub sender: String,
    pub text: String,
}

/// Jenis lampiran pesan. Kodenya disimpan di database; jangan diubah urutannya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum JenisMedia {
    #[default]
    Gambar = 1,
    Video = 2,
    Audio = 3,
    PesanSuara = 4,
    Dokumen = 5,
    Stiker = 6,
    Lokasi = 7,
    Kontak = 8,
    Polling = 9,
    Gif = 10,
    /// Pratinjau tautan (judul, deskripsi, gambar kecil) pada pesan teks.
    Tautan = 11,
}

impl JenisMedia {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Option<Self> {
        Some(match code {
            1 => Self::Gambar,
            2 => Self::Video,
            3 => Self::Audio,
            4 => Self::PesanSuara,
            5 => Self::Dokumen,
            6 => Self::Stiker,
            7 => Self::Lokasi,
            8 => Self::Kontak,
            9 => Self::Polling,
            10 => Self::Gif,
            11 => Self::Tautan,
            _ => return None,
        })
    }

    /// Label singkat seperti di WhatsApp.
    pub fn label(self) -> &'static str {
        match self {
            Self::Gambar => "Foto",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::PesanSuara => "Pesan suara",
            Self::Dokumen => "Dokumen",
            Self::Stiker => "Stiker",
            Self::Lokasi => "Lokasi",
            Self::Kontak => "Kontak",
            Self::Polling => "Polling",
            Self::Gif => "GIF",
            Self::Tautan => "Tautan",
        }
    }

    /// Ikon emoji untuk pratinjau di daftar chat.
    pub fn ikon(self) -> &'static str {
        match self {
            Self::Gambar => "📷",
            Self::Video => "🎥",
            Self::Audio => "🎵",
            Self::PesanSuara => "🎤",
            Self::Dokumen => "📄",
            Self::Stiker => "🏷️",
            Self::Lokasi => "📍",
            Self::Kontak => "👤",
            Self::Polling => "📊",
            Self::Gif => "🎞️",
            Self::Tautan => "🔗",
        }
    }

    /// Lampiran yang berupa berkas terenkripsi di server WhatsApp dan bisa
    /// diunduh (lokasi, kontak, dan polling tidak).
    pub fn bisa_diunduh(self) -> bool {
        !matches!(
            self,
            Self::Lokasi | Self::Kontak | Self::Polling | Self::Tautan
        )
    }

    /// Diunduh otomatis saat terlihat, seperti pengaturan bawaan WhatsApp
    /// untuk foto dan stiker.
    pub fn unduh_otomatis(self) -> bool {
        matches!(self, Self::Gambar | Self::Stiker)
    }
}

/// Keterangan lampiran yang disimpan bersama pesan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoMedia {
    pub jenis: JenisMedia,
    /// Gambar kecil (JPEG/PNG) yang ikut dalam pesan, bila ada.
    pub thumb: Option<Vec<u8>>,
    pub lebar: u32,
    pub tinggi: u32,
    /// Durasi video/audio dalam detik. Untuk polling: jumlah pilihan yang
    /// boleh dipilih (1 = satu saja).
    pub detik: u32,
    /// Nama berkas (dokumen), nama tempat (lokasi), nama kontak, atau
    /// pertanyaan polling.
    pub nama: Option<String>,
    /// Ukuran berkas dalam byte.
    pub ukuran: u64,
    /// Rincian tambahan: alamat dan koordinat lokasi ("lat,lon\nalamat"),
    /// pilihan polling (satu per baris), atau jenis MIME.
    pub detail: Option<String>,
    /// Stiker/GIF bergerak.
    pub animasi: bool,
}

impl InfoMedia {
    /// Teks ringkas untuk daftar chat, mis. "📷 Foto" atau "📄 laporan.pdf".
    pub fn ringkasan(&self, keterangan: &str) -> String {
        let keterangan = keterangan.trim();
        // Pesan bertautan ditampilkan sebagai teks biasa.
        if self.jenis == JenisMedia::Tautan {
            return keterangan.to_owned();
        }
        let isi = match self.jenis {
            JenisMedia::Dokumen | JenisMedia::Kontak | JenisMedia::Lokasi | JenisMedia::Polling
                if keterangan.is_empty() =>
            {
                self.nama
                    .clone()
                    .unwrap_or_else(|| self.jenis.label().to_owned())
            }
            JenisMedia::PesanSuara | JenisMedia::Audio if self.detik > 0 => {
                format!("{} ({})", self.jenis.label(), durasi(self.detik))
            }
            _ if keterangan.is_empty() => self.jenis.label().to_owned(),
            _ => keterangan.to_owned(),
        };
        format!("{} {}", self.jenis.ikon(), isi)
    }
}

/// Durasi "m:ss" atau "j:mm:ss".
pub fn durasi(detik: u32) -> String {
    let (j, m, d) = (detik / 3600, (detik / 60) % 60, detik % 60);
    if j > 0 {
        format!("{j}:{m:02}:{d:02}")
    } else {
        format!("{m}:{d:02}")
    }
}

/// Ukuran berkas yang mudah dibaca: "820 B", "1,4 MB".
pub fn ukuran_berkas(byte: u64) -> String {
    const SATUAN: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut nilai = byte as f64;
    let mut i = 0;
    while nilai >= 1024.0 && i + 1 < SATUAN.len() {
        nilai /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{byte} B")
    } else {
        format!("{:.1} {}", nilai, SATUAN[i]).replace('.', ",")
    }
}

/// "Chat" khusus tempat pembaruan status disimpan (tidak tampil di daftar chat).
pub const STATUS_JID: &str = "status@broadcast";

/// Catatan satu panggilan di tab Panggilan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatatanPanggilan {
    pub call_id: String,
    /// JID lawan bicara.
    pub peer: String,
    pub ts: i64,
    pub video: bool,
    pub status: StatusPanggilan,
}

/// Nasib sebuah panggilan masuk. Urutan menentukan prioritas pembaruan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StatusPanggilan {
    /// Sedang berdering / belum diketahui akhirnya.
    Masuk = 0,
    /// Dijawab di perangkat lain (ponsel).
    Dijawab = 1,
    Ditolak = 2,
    TakTerjawab = 3,
}

impl StatusPanggilan {
    pub fn from_code(c: i64) -> Self {
        match c {
            1 => Self::Dijawab,
            2 => Self::Ditolak,
            3 => Self::TakTerjawab,
            _ => Self::Masuk,
        }
    }
}

/// Satu saluran (newsletter) yang diikuti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saluran {
    pub jid: String,
    pub nama: String,
    pub deskripsi: Option<String>,
    pub pengikut: u64,
}

/// Satu kiriman di saluran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PesanSaluran {
    pub id: u64,
    pub ts: i64,
    pub teks: String,
    pub media: Option<InfoMedia>,
    /// Pesan lampiran asli untuk diunduh.
    pub proto: Option<Vec<u8>>,
}

/// Peran seseorang di grup. Urutan dipakai untuk mengurutkan daftar anggota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PeranAnggota {
    #[default]
    Anggota = 0,
    Admin = 1,
    Pembuat = 2,
}

impl PeranAnggota {
    pub fn from_code(c: i64) -> Self {
        match c {
            1 => Self::Admin,
            2 => Self::Pembuat,
            _ => Self::Anggota,
        }
    }

    pub fn admin(self) -> bool {
        self != Self::Anggota
    }
}

/// Satu anggota grup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnggotaGrup {
    pub jid: String,
    pub peran: PeranAnggota,
}

/// Info sebuah chat untuk panel "Info kontak" / "Info grup".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoChat {
    pub chat_id: String,
    /// Info (about) kontak.
    pub info: Option<String>,
    /// Akun bisnis.
    pub bisnis: bool,
    /// Kontak diblokir (`None`: belum diketahui).
    pub diblokir: Option<bool>,
    /// Deskripsi grup.
    pub deskripsi: Option<String>,
    /// Anggota grup (kosong untuk chat pribadi).
    pub anggota: Vec<AnggotaGrup>,
    /// Waktu grup dibuat (detik Unix) dan pembuatnya.
    pub dibuat: Option<i64>,
    pub pembuat: Option<String>,
    /// Hanya admin yang boleh mengirim pesan.
    pub hanya_admin: bool,
}

/// Urutkan anggota seperti WhatsApp: diri sendiri dulu, lalu admin, lalu
/// sisanya menurut nama.
pub fn urutkan_anggota(anggota: &mut [AnggotaGrup], saya: &[String], names: &NameBook) {
    let kunci = |a: &AnggotaGrup| {
        let nomor = names.nomor_jid(&a.jid).unwrap_or(&a.jid);
        let sendiri = saya.iter().any(|s| s == &a.jid || s == nomor);
        let nama = names
            .get(&a.jid)
            .map(|n| n.to_lowercase())
            .unwrap_or_else(|| format!("~{}", jid_user(nomor)));
        (!sendiri, !a.peran.admin(), nama)
    };
    anggota.sort_by_cached_key(kunci);
}

/// Subjudul header grup seperti WhatsApp: nama anggota dipisah koma
/// ("Andi, Sari, +62 812-…, Anda"). Anggota tanpa nama memakai nomornya.
pub fn ringkasan_anggota(
    anggota: &[AnggotaGrup],
    saya: &[String],
    names: &NameBook,
    batas: usize,
) -> String {
    let mut nama: Vec<String> = Vec::new();
    let mut ada_saya = false;
    for a in anggota {
        let nomor = names.nomor_jid(&a.jid).unwrap_or(&a.jid);
        if saya.iter().any(|s| s == &a.jid || s == nomor) {
            ada_saya = true;
            continue;
        }
        let tampil = match names.get(&a.jid) {
            Some(n) if !nama_tersamar(n) => n.to_owned(),
            _ => match nomor_tampil(&a.jid, names) {
                Some(n) if n != NOMOR_TIDAK_DIKETAHUI => n,
                _ => continue,
            },
        };
        nama.push(tampil);
    }
    nama.sort_by_key(|n| (n.starts_with('+'), n.to_lowercase()));
    nama.truncate(batas);
    if ada_saya {
        nama.push("Anda".to_owned());
    }
    nama.join(", ")
}

/// Hasil polling: jumlah suara per pilihan (urut seperti pilihannya),
/// pilihan sendiri, dan jumlah orang yang memilih.
pub fn hasil_polling(
    pilihan: &[&str],
    suara: &[(String, Vec<String>)],
) -> (Vec<usize>, Vec<String>, usize) {
    let mut jumlah = vec![0usize; pilihan.len()];
    let mut milik_saya = Vec::new();
    let mut pemilih = 0;
    for (siapa, dipilih) in suara {
        if dipilih.is_empty() {
            continue;
        }
        pemilih += 1;
        for d in dipilih {
            if let Some(i) = pilihan.iter().position(|p| p == d) {
                jumlah[i] += 1;
            }
        }
        if siapa == SENDER_SAYA {
            milik_saya = dipilih.clone();
        }
    }
    (jumlah, milik_saya, pemilih)
}

/// Isi berkas ekspor chat (teks), satu pesan per baris seperti ekspor
/// WhatsApp: `17/12/26 14.05 - Nama: teks`. Lampiran tidak disertakan.
pub fn teks_ekspor(
    judul: &str,
    pesan: &[ChatMessage],
    kind: ChatKind,
    names: &NameBook,
    offset: i32,
) -> String {
    let mut out = format!("Chat WhatsApp dengan {judul}\nDiekspor dari RustWA\n\n");
    for m in pesan {
        let siapa = if m.from_me {
            "Anda".to_owned()
        } else if kind == ChatKind::Group {
            display_sender(m, names)
        } else {
            judul.to_owned()
        };
        let isi = if m.deleted {
            m.preview()
        } else if let Some(media) = m.media.as_deref() {
            let teks = media.ringkasan(&m.text);
            if media.jenis == JenisMedia::Polling {
                let opsi = media.detail.as_deref().unwrap_or("").replace('\n', " / ");
                format!("{teks} ({opsi})")
            } else if media.jenis.bisa_diunduh() {
                format!("{teks} <lampiran tidak disertakan>")
            } else {
                teks
            }
        } else {
            m.text.clone()
        };
        out.push_str(&format!(
            "{} - {}: {}\n",
            crate::format::tanggal_jam(m.timestamp, offset),
            siapa,
            isi
        ));
    }
    out
}

/// Nama berkas aman untuk Windows dari judul chat.
pub fn nama_berkas_aman(judul: &str) -> String {
    let bersih: String = judul
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let bersih = bersih.trim().trim_end_matches('.').to_owned();
    if bersih.is_empty() {
        "chat".to_owned()
    } else {
        bersih.chars().take(80).collect()
    }
}

/// Teks pengganti untuk pesan yang dihapus.
pub const TEKS_DIHAPUS_MASUK: &str = "Pesan ini telah dihapus";
pub const TEKS_DIHAPUS_SAYA: &str = "Anda menghapus pesan ini";

impl ChatMessage {
    /// Teks yang tampil di daftar chat untuk pesan ini.
    pub fn preview(&self) -> String {
        if self.deleted {
            return if self.from_me {
                TEKS_DIHAPUS_SAYA
            } else {
                TEKS_DIHAPUS_MASUK
            }
            .to_owned();
        }
        match &self.media {
            Some(media) => preview_text(&media.ringkasan(&self.text), false),
            None => preview_text(&self.text, false),
        }
    }
}

/// Satu baris di daftar chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSummary {
    pub id: ChatId,
    pub kind: ChatKind,
    /// 0 bila belum ada pesan sama sekali (mis. grup yang baru terdaftar).
    pub last_timestamp: i64,
    pub preview: String,
    pub unread: u32,
    /// ID pesan terakhir; dipakai untuk memperbarui centang di pratinjau.
    pub last_id: String,
    /// Pesan terakhir dikirim oleh kita (pratinjau diberi centang).
    pub last_from_me: bool,
    pub last_status: MessageStatus,
    /// Diarsipkan, disematkan, dibisukan, ditandai belum dibaca.
    pub pengaturan: PengaturanChat,
}

/// Pengaturan per chat yang disinkronkan dengan ponsel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PengaturanChat {
    pub diarsipkan: bool,
    /// Detik Unix saat disematkan; 0 bila tidak disematkan.
    pub disematkan: i64,
    /// Detik Unix akhir bisu; -1 selamanya; 0 tidak dibisukan.
    pub bisu_sampai: i64,
    pub tandai_belum_dibaca: bool,
}

impl PengaturanChat {
    pub fn bisu(&self, sekarang: i64) -> bool {
        self.bisu_sampai == -1 || self.bisu_sampai > sekarang
    }
}

/// Perubahan pengaturan chat yang diminta pengguna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AksiChat {
    Arsipkan(bool),
    Sematkan(bool),
    /// `Some(detik)`: bisukan sampai detik Unix itu (-1 = selamanya);
    /// `None`: bunyikan lagi.
    Bisukan(Option<i64>),
    /// `true`: tandai sudah dibaca; `false`: tandai belum dibaca.
    TandaiDibaca(bool),
}

/// Dari mana sebuah nama berasal. Urutan menentukan prioritas: sumber yang
/// lebih tinggi tidak boleh ditimpa sumber yang lebih rendah.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameSource {
    /// Nama profil yang dipilih pengirim sendiri; bisa berubah-ubah.
    PushName = 1,
    /// Nama dari sinkronisasi riwayat.
    Riwayat = 2,
    /// Nama di buku kontak, atau subjek grup dari server.
    Resmi = 3,
}

impl NameSource {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Self {
        match code {
            3 => Self::Resmi,
            2 => Self::Riwayat,
            _ => Self::PushName,
        }
    }
}

/// Buku nama: JID -> nama terbaik yang diketahui.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameBook {
    // Dibungkus `Arc` supaya menyalin buku nama (mis. untuk tampilan tiap
    // frame) murah; perubahan memakai salin-saat-tulis.
    names: std::sync::Arc<HashMap<String, (String, NameSource)>>,
    /// LID (`…@lid`) → JID nomor telepon (`…@s.whatsapp.net`).
    aliases: std::sync::Arc<HashMap<String, String>>,
}

/// Pemetaan LID → nomor hanya sah bila kiri benar-benar LID dan kanan nomor
/// telepon yang berisi angka saja.
pub fn alias_sah(lid: &str, pn: &str) -> bool {
    let Some((lid_user, "lid")) = lid.split_once('@') else {
        return false;
    };
    let Some((pn_user, "s.whatsapp.net")) = pn.split_once('@') else {
        return false;
    };
    !lid_user.is_empty()
        && !pn_user.is_empty()
        && pn_user.len() <= 20
        && pn_user.bytes().all(|b| b.is_ascii_digit())
}

/// Nama yang sebenarnya nomor tersamar dari WhatsApp, mis. "+62·········82"
/// (dipakai untuk anggota yang nomornya disembunyikan). Nama seperti ini
/// tidak dipakai; nomor lengkapnya ditampilkan bila diketahui.
pub fn nama_tersamar(name: &str) -> bool {
    let samar = name
        .chars()
        .filter(|c| matches!(c, '·' | '•' | '∙' | '⋅' | '*'))
        .count();
    samar >= 3
        && name
            .chars()
            .all(|c| c.is_ascii_digit() || " +-()·•∙⋅*".contains(c))
}

/// Aturan tunggal penimpaan nama, dipakai oleh [`NameBook`] di memori dan oleh
/// penyimpanan SQLite supaya keduanya selalu sepakat. `name` harus sudah
/// dipangkas (trim).
///
/// Nama kosong tidak pernah dipakai. Sumber yang sama menimpa nama lama (nama
/// terbaru menang), kecuali isinya identik. Sumber yang lebih rendah tidak
/// pernah menimpa yang lebih tinggi.
pub fn should_replace_name(
    old: Option<(&str, NameSource)>,
    name: &str,
    source: NameSource,
) -> bool {
    if name.is_empty() || nama_tersamar(name) {
        return false;
    }
    match old {
        None => true,
        Some((old_name, old_source)) => {
            source > old_source || (source == old_source && old_name != name)
        }
    }
}

impl NameBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Menawarkan sebuah nama. Mengembalikan `true` bila isi buku berubah.
    /// Aturan prioritas ada di [`should_replace_name`].
    pub fn offer(&mut self, jid: &str, name: &str, source: NameSource) -> bool {
        let name = name.trim();
        if jid.is_empty() {
            return false;
        }
        let old = self.names.get(jid).map(|(n, s)| (n.as_str(), *s));
        if !should_replace_name(old, name, source) {
            return false;
        }
        std::sync::Arc::make_mut(&mut self.names).insert(jid.to_owned(), (name.to_owned(), source));
        true
    }

    /// Nama terbaik untuk `jid`. Untuk LID yang nomornya diketahui, nama
    /// milik nomor itu juga dipertimbangkan (sumber yang lebih tinggi menang).
    pub fn get(&self, jid: &str) -> Option<&str> {
        self.entry(jid).map(|(name, _)| name)
    }

    /// Nama beserta sumbernya; lihat [`NameBook::get`].
    pub fn entry(&self, jid: &str) -> Option<(&str, NameSource)> {
        let langsung = self.names.get(jid).map(|(n, s)| (n.as_str(), *s));
        let lewat_nomor = self
            .aliases
            .get(jid)
            .and_then(|pn| self.names.get(pn))
            .map(|(n, s)| (n.as_str(), *s));
        match (langsung, lewat_nomor) {
            (Some(a), Some(b)) => Some(if b.1 > a.1 { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    /// Mencatat pemetaan LID → nomor. `true` bila baru atau berubah.
    pub fn set_alias(&mut self, lid: &str, pn: &str) -> bool {
        if !alias_sah(lid, pn) || self.aliases.get(lid).is_some_and(|p| p == pn) {
            return false;
        }
        std::sync::Arc::make_mut(&mut self.aliases).insert(lid.to_owned(), pn.to_owned());
        true
    }

    /// JID nomor telepon untuk `jid`: dirinya sendiri bila sudah nomor,
    /// pemetaannya bila LID yang dikenal, selain itu `None`.
    pub fn nomor_jid<'a>(&'a self, jid: &'a str) -> Option<&'a str> {
        if jid.ends_with("@s.whatsapp.net") {
            Some(jid)
        } else {
            self.aliases.get(jid).map(String::as_str)
        }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// Bagian nomor/ID sebelum `@`.
pub fn jid_user(jid: &str) -> &str {
    jid.split_once('@').map_or(jid, |(user, _)| user)
}

/// Nomor telepon dalam format internasional yang mudah dibaca, seperti
/// tampilan WhatsApp: `+62 812-3456-7890`. Kode negara lain yang tidak
/// dikenali tetap ditampilkan lengkap tanpa pemisah.
pub fn format_nomor(digits: &str) -> String {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return format!("+{digits}");
    }
    let kelompok = |s: &str, ukuran: &[usize]| -> String {
        let mut out = Vec::new();
        let mut i = 0;
        for (n, &u) in ukuran.iter().enumerate() {
            if i >= s.len() {
                break;
            }
            let akhir = if n + 1 == ukuran.len() {
                s.len()
            } else {
                (i + u).min(s.len())
            };
            out.push(&s[i..akhir]);
            i = akhir;
        }
        out.join("-")
    };
    if let Some(sisa) = digits.strip_prefix("62") {
        // Indonesia: ponsel 8xx-xxxx-xxxx, telepon rumah 21-xxxx-xxxx dst.
        let pola: &[usize] = match (sisa.starts_with('8'), sisa.len()) {
            (true, 9) => &[3, 3, 3],
            (true, _) => &[3, 4, 5],
            (false, _) if sisa.starts_with("21") || sisa.starts_with("22") => &[2, 4, 4],
            _ => &[3, 3, 4],
        };
        return format!("+62 {}", kelompok(sisa, pola));
    }
    if let Some(sisa) = digits.strip_prefix('1')
        && sisa.len() == 10
    {
        return format!("+1 ({}) {}-{}", &sisa[..3], &sisa[3..6], &sisa[6..]);
    }
    if let Some(sisa) = digits.strip_prefix("60")
        && (9..=10).contains(&sisa.len())
    {
        // Malaysia: 1x-xxx xxxx.
        let (a, b) = sisa.split_at(2);
        let (b1, b2) = b.split_at(b.len() - 4);
        return format!("+60 {a}-{b1} {b2}");
    }
    if let Some(sisa) = digits.strip_prefix("65")
        && sisa.len() == 8
    {
        return format!("+65 {} {}", &sisa[..4], &sisa[4..]);
    }
    format!("+{digits}")
}

/// JID nomor telepon dari ketikan pengguna: angka saja, "0" di depan
/// diganti kode Indonesia 62. `None` bila panjangnya tidak wajar.
pub fn jid_dari_nomor(ketikan: &str) -> Option<String> {
    let angka: String = ketikan.chars().filter(char::is_ascii_digit).collect();
    let angka = match angka.strip_prefix('0') {
        Some(sisa) => format!("62{sisa}"),
        None => angka,
    };
    (8..=15)
        .contains(&angka.len())
        .then(|| format!("{angka}@s.whatsapp.net"))
}

/// Teks pengganti untuk pengguna yang nomornya belum diketahui (hanya LID).
pub const NOMOR_TIDAK_DIKETAHUI: &str = "Nomor belum diketahui";

/// Nomor telepon yang bisa ditampilkan untuk `jid`, bila diketahui.
pub fn nomor_tampil(jid: &str, names: &NameBook) -> Option<String> {
    names.nomor_jid(jid).map(|pn| format_nomor(jid_user(pn)))
}

/// Judul chat untuk ditampilkan: nama bila ada, kalau tidak nomor telepon
/// lengkap (juga untuk LID yang nomornya sudah dipetakan).
pub fn display_title(chat_id: &str, kind: ChatKind, names: &NameBook) -> String {
    if let Some(name) = names.get(chat_id) {
        return name.to_owned();
    }
    match kind {
        ChatKind::Group => "Grup tanpa nama".to_owned(),
        ChatKind::Direct => {
            nomor_tampil(chat_id, names).unwrap_or_else(|| NOMOR_TIDAK_DIKETAHUI.to_owned())
        }
    }
}

/// Label pengirim di grup, seperti WhatsApp: kontak tersimpan tampil dengan
/// namanya; selain itu nomor lengkapnya, ditambah `~NamaProfil` di samping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelPengirim {
    pub utama: String,
    pub nama_profil: Option<String>,
}

pub fn sender_label(msg: &ChatMessage, names: &NameBook) -> LabelPengirim {
    let profil = || {
        names
            .entry(&msg.sender)
            .filter(|(_, s)| *s == NameSource::PushName)
            .map(|(n, _)| n.to_owned())
            .or_else(|| {
                msg.sender_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
            })
    };
    if let Some((nama, sumber)) = names.entry(&msg.sender)
        && sumber > NameSource::PushName
    {
        return LabelPengirim {
            utama: nama.to_owned(),
            nama_profil: None,
        };
    }
    match nomor_tampil(&msg.sender, names) {
        Some(nomor) => LabelPengirim {
            utama: nomor,
            nama_profil: profil().map(|n| format!("~{n}")),
        },
        // Nomor belum diketahui: nama profil lebih berguna daripada teks umum.
        None => LabelPengirim {
            utama: profil()
                .map(|n| format!("~{n}"))
                .unwrap_or_else(|| NOMOR_TIDAK_DIKETAHUI.to_owned()),
            nama_profil: None,
        },
    }
}

/// Nama pengirim satu teks (dipakai di kutipan dan pratinjau grup).
pub fn display_sender(msg: &ChatMessage, names: &NameBook) -> String {
    let label = sender_label(msg, names);
    match label.nama_profil {
        // Di tempat sempit, nama profil lebih dikenali daripada nomor.
        Some(profil) => profil,
        None => label.utama,
    }
}

/// Ringkasan satu baris untuk daftar chat.
pub fn preview_text(text: &str, from_me: bool) -> String {
    const MAKS: usize = 80;
    let satu_baris: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    if from_me {
        out.push_str("Anda: ");
    }
    for (count, ch) in satu_baris.chars().enumerate() {
        if count == MAKS {
            out.push('…');
            return out;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ekspor_chat_menulis_satu_baris_per_pesan() {
        let names = NameBook::new();
        let mut a = ChatMessage {
            id: "1".into(),
            chat_id: "62811@s.whatsapp.net".into(),
            sender: "62811@s.whatsapp.net".into(),
            text: "Halo".into(),
            timestamp: 1_797_157_800,
            ..Default::default()
        };
        let mut b = a.clone();
        b.from_me = true;
        b.text = "liburan".into();
        b.media = Some(Box::new(InfoMedia {
            jenis: JenisMedia::Gambar,
            ..Default::default()
        }));
        a.id = "0".into();
        let teks = teks_ekspor("Budi", &[a, b], ChatKind::Direct, &names, 7 * 3600);
        assert!(teks.starts_with("Chat WhatsApp dengan Budi"));
        assert!(teks.contains("13/12/26 17.30 - Budi: Halo\n"));
        assert!(teks.contains("- Anda: 📷 liburan <lampiran tidak disertakan>"));
    }

    #[test]
    fn nama_berkas_membuang_karakter_terlarang() {
        assert_eq!(
            nama_berkas_aman("Tim: Proyek/Kantor?"),
            "Tim_ Proyek_Kantor_"
        );
        assert_eq!(nama_berkas_aman("  ...  "), "chat");
    }

    #[test]
    fn mengenali_jenis_chat_dari_jid() {
        assert_eq!(
            ChatKind::from_jid("62812@s.whatsapp.net"),
            Some(ChatKind::Direct)
        );
        assert_eq!(ChatKind::from_jid("999@lid"), Some(ChatKind::Direct));
        assert_eq!(ChatKind::from_jid("1203630@g.us"), Some(ChatKind::Group));
    }

    #[test]
    fn jid_yang_belum_didukung_ditolak() {
        assert_eq!(ChatKind::from_jid("status@broadcast"), None);
        assert_eq!(ChatKind::from_jid("123@newsletter"), None);
        assert_eq!(ChatKind::from_jid("123@bot"), None);
        assert_eq!(ChatKind::from_jid("@s.whatsapp.net"), None);
        assert_eq!(ChatKind::from_jid("tanpa-at"), None);
    }

    #[test]
    fn kode_status_dan_jenis_bolak_balik() {
        for status in [
            MessageStatus::Diterima,
            MessageStatus::Mengirim,
            MessageStatus::Terkirim,
            MessageStatus::Gagal,
        ] {
            assert_eq!(MessageStatus::from_code(status.code()), status);
        }
        for kind in [ChatKind::Direct, ChatKind::Group] {
            assert_eq!(ChatKind::from_code(kind.code()), kind);
        }
        for src in [NameSource::PushName, NameSource::Riwayat, NameSource::Resmi] {
            assert_eq!(NameSource::from_code(src.code()), src);
        }
    }

    #[test]
    fn nama_kosong_diabaikan() {
        let mut book = NameBook::new();
        assert!(!book.offer("a@s.whatsapp.net", "   ", NameSource::Resmi));
        assert!(!book.offer("", "Budi", NameSource::Resmi));
        assert!(book.is_empty());
    }

    #[test]
    fn sumber_lebih_rendah_tidak_menimpa_yang_lebih_tinggi() {
        let mut book = NameBook::new();
        assert!(book.offer("a@s.whatsapp.net", "Budi Santoso", NameSource::Resmi));
        assert!(!book.offer("a@s.whatsapp.net", "bud", NameSource::PushName));
        assert!(!book.offer("a@s.whatsapp.net", "Budi R", NameSource::Riwayat));
        assert_eq!(book.get("a@s.whatsapp.net"), Some("Budi Santoso"));
    }

    #[test]
    fn sumber_lebih_tinggi_dan_sama_menimpa() {
        let mut book = NameBook::new();
        assert!(book.offer("a@s.whatsapp.net", "bud", NameSource::PushName));
        assert!(book.offer("a@s.whatsapp.net", "Budi", NameSource::Resmi));
        assert!(book.offer("a@s.whatsapp.net", "Budi Santoso", NameSource::Resmi));
        assert_eq!(book.get("a@s.whatsapp.net"), Some("Budi Santoso"));
    }

    #[test]
    fn nama_sama_tidak_dihitung_berubah() {
        let mut book = NameBook::new();
        assert!(book.offer("a@s.whatsapp.net", "Budi", NameSource::PushName));
        assert!(!book.offer("a@s.whatsapp.net", " Budi ", NameSource::PushName));
    }

    #[test]
    fn judul_memakai_nama_lalu_nomor_lalu_penanda() {
        let mut book = NameBook::new();
        assert_eq!(
            display_title("6281234567890@s.whatsapp.net", ChatKind::Direct, &book),
            "+62 812-3456-7890"
        );
        // LID tanpa pemetaan: tidak ada lagi "Kontak …1234".
        assert_eq!(
            display_title("987654321@lid", ChatKind::Direct, &book),
            NOMOR_TIDAK_DIKETAHUI
        );
        // Setelah nomornya diketahui, LID tampil sebagai nomor lengkap...
        assert!(book.set_alias("987654321@lid", "6285712345678@s.whatsapp.net"));
        assert!(!book.set_alias("987654321@lid", "6285712345678@s.whatsapp.net"));
        assert_eq!(
            display_title("987654321@lid", ChatKind::Direct, &book),
            "+62 857-1234-5678"
        );
        // ...dan memakai nama kontak milik nomor itu.
        book.offer("6285712345678@s.whatsapp.net", "Rina", NameSource::Resmi);
        assert_eq!(
            display_title("987654321@lid", ChatKind::Direct, &book),
            "Rina"
        );
        assert_eq!(
            display_title("1203@g.us", ChatKind::Group, &book),
            "Grup tanpa nama"
        );
        book.offer("1203@g.us", "Keluarga", NameSource::Resmi);
        assert_eq!(
            display_title("1203@g.us", ChatKind::Group, &book),
            "Keluarga"
        );
    }

    #[test]
    fn nama_pengirim_di_grup_punya_urutan_cadangan() {
        let mut book = NameBook::new();
        let mut msg = ChatMessage {
            id: "1".into(),
            chat_id: "1203@g.us".into(),
            sender: "62811@s.whatsapp.net".into(),
            sender_name: Some("Sari".into()),
            from_me: false,
            text: "hai".into(),
            timestamp: 1,
            status: MessageStatus::Diterima,
            ..Default::default()
        };
        // Bukan kontak tersimpan: nomor + "~NamaProfil", seperti WhatsApp.
        assert_eq!(
            sender_label(&msg, &book),
            LabelPengirim {
                utama: "+62 811".into(),
                nama_profil: Some("~Sari".into()),
            }
        );
        assert_eq!(display_sender(&msg, &book), "~Sari");
        book.offer("62811@s.whatsapp.net", "Sari Dewi", NameSource::Resmi);
        assert_eq!(display_sender(&msg, &book), "Sari Dewi");
        assert_eq!(sender_label(&msg, &book).nama_profil, None);
        let kosong = NameBook::new();
        msg.sender_name = None;
        assert_eq!(display_sender(&msg, &kosong), "+62 811");
    }

    #[test]
    fn pengirim_lid_tampil_dengan_nomor_bila_diketahui() {
        let mut book = NameBook::new();
        let mut msg = ChatMessage {
            sender: "11122233344455@lid".into(),
            sender_name: Some("Andi".into()),
            ..Default::default()
        };
        // Nomor belum diketahui: nama profil saja, tanpa "Kontak …".
        assert_eq!(sender_label(&msg, &book).utama, "~Andi");
        msg.sender_name = None;
        assert_eq!(sender_label(&msg, &book).utama, NOMOR_TIDAK_DIKETAHUI);
        msg.sender_name = Some("Andi".into());
        book.set_alias("11122233344455@lid", "6281398765432@s.whatsapp.net");
        assert_eq!(
            sender_label(&msg, &book),
            LabelPengirim {
                utama: "+62 813-9876-5432".into(),
                nama_profil: Some("~Andi".into()),
            }
        );
    }

    #[test]
    fn ringkasan_reaksi_urut_terbanyak() {
        let r = |e: &str, s: &str| (e.to_owned(), s.to_owned());
        let daftar = vec![
            r("👍", "a"),
            r("❤️", "b"),
            r("❤️", "c"),
            r("😂", "d"),
            r("😮", "e"),
        ];
        let (emoji, total) = ringkas_reaksi(&daftar);
        assert_eq!(emoji[0], "❤️");
        assert_eq!(emoji.len(), 3);
        assert_eq!(total, 5);
        assert_eq!(ringkas_reaksi(&[]), (Vec::new(), 0));
    }

    #[test]
    fn nama_nomor_tersamar_tidak_dipakai() {
        assert!(nama_tersamar("+62·········82"));
        assert!(nama_tersamar("+62 •••• 82"));
        assert!(!nama_tersamar("Budi"));
        assert!(!nama_tersamar("+62 812-3456-7890"));
        assert!(!nama_tersamar("Ani · Bandung"));
        let mut book = NameBook::new();
        assert!(!book.offer("1@lid", "+62·········82", NameSource::Riwayat));
        assert_eq!(book.get("1@lid"), None);
    }

    #[test]
    fn nomor_ketikan_menjadi_jid() {
        assert_eq!(
            jid_dari_nomor("0812-3456-7890").as_deref(),
            Some("6281234567890@s.whatsapp.net")
        );
        assert_eq!(
            jid_dari_nomor("+62 812 3456 7890").as_deref(),
            Some("6281234567890@s.whatsapp.net")
        );
        assert_eq!(
            jid_dari_nomor("+1 415 555 2671").as_deref(),
            Some("14155552671@s.whatsapp.net")
        );
        assert_eq!(jid_dari_nomor("123"), None);
        assert_eq!(jid_dari_nomor(""), None);
    }

    #[test]
    fn format_nomor_seperti_whatsapp() {
        assert_eq!(format_nomor("6281234567890"), "+62 812-3456-7890");
        assert_eq!(format_nomor("628123456789"), "+62 812-3456-789");
        assert_eq!(format_nomor("62812345678"), "+62 812-345-678");
        assert_eq!(format_nomor("622155551234"), "+62 21-5555-1234");
        assert_eq!(format_nomor("14155552671"), "+1 (415) 555-2671");
        assert_eq!(format_nomor("60123456789"), "+60 12-345 6789");
        assert_eq!(format_nomor("6591234567"), "+65 9123 4567");
        assert_eq!(format_nomor("447911123456"), "+447911123456");
        assert_eq!(format_nomor(""), "+");
    }

    #[test]
    fn alias_hanya_lid_ke_nomor() {
        assert!(alias_sah("123@lid", "62812@s.whatsapp.net"));
        assert!(!alias_sah("123@s.whatsapp.net", "62812@s.whatsapp.net"));
        assert!(!alias_sah("123@lid", "abc@s.whatsapp.net"));
        assert!(!alias_sah("123@lid", "62812@lid"));
        assert!(!alias_sah("@lid", "62812@s.whatsapp.net"));
    }

    #[test]
    fn ringkasan_satu_baris_dan_terpotong() {
        assert_eq!(preview_text("halo\n\n  dunia", false), "halo dunia");
        assert_eq!(preview_text("halo", true), "Anda: halo");
        let panjang = "a".repeat(200);
        let hasil = preview_text(&panjang, false);
        assert_eq!(hasil.chars().count(), 81);
        assert!(hasil.ends_with('…'));
    }

    #[test]
    fn ringkasan_aman_untuk_karakter_multibyte() {
        let teks = "é".repeat(100);
        let hasil = preview_text(&teks, false);
        assert_eq!(hasil.chars().count(), 81);
    }
}
