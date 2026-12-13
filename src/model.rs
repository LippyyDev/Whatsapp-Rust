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
        preview_text(&self.text, false)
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
    names: HashMap<String, (String, NameSource)>,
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
    if name.is_empty() {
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
        self.names.insert(jid.to_owned(), (name.to_owned(), source));
        true
    }

    pub fn get(&self, jid: &str) -> Option<&str> {
        self.names.get(jid).map(|(name, _)| name.as_str())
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

/// Judul chat untuk ditampilkan. Memakai nama bila ada, kalau tidak
/// nomor telepon, kalau tidak penanda singkat.
pub fn display_title(chat_id: &str, kind: ChatKind, names: &NameBook) -> String {
    if let Some(name) = names.get(chat_id) {
        return name.to_owned();
    }
    match kind {
        ChatKind::Group => "Grup tanpa nama".to_owned(),
        ChatKind::Direct => {
            let user = jid_user(chat_id);
            if chat_id.ends_with("@s.whatsapp.net") {
                format!("+{user}")
            } else {
                let tail: String = user
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!("Kontak …{tail}")
            }
        }
    }
}

/// Nama pengirim di dalam grup: nama dari buku, lalu nama profil yang
/// menyertai pesan, lalu nomornya.
pub fn display_sender(msg: &ChatMessage, names: &NameBook) -> String {
    if let Some(name) = names.get(&msg.sender) {
        return name.to_owned();
    }
    if let Some(name) = msg.sender_name.as_deref().map(str::trim)
        && !name.is_empty()
    {
        return name.to_owned();
    }
    display_title(&msg.sender, ChatKind::Direct, names)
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
            display_title("62812345@s.whatsapp.net", ChatKind::Direct, &book),
            "+62812345"
        );
        assert_eq!(
            display_title("987654321@lid", ChatKind::Direct, &book),
            "Kontak …4321"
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
        assert_eq!(display_sender(&msg, &book), "Sari");
        book.offer("62811@s.whatsapp.net", "Sari Dewi", NameSource::Resmi);
        assert_eq!(display_sender(&msg, &book), "Sari Dewi");
        let kosong = NameBook::new();
        msg.sender_name = None;
        assert_eq!(display_sender(&msg, &kosong), "+62811");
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
