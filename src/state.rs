//! Keadaan aplikasi yang tampil di layar, dan aturan perubahannya.
//! Murni logika: tidak menyentuh UI, jaringan, maupun disk. Hal-hal yang harus
//! dilakukan di luar (menandai dibaca, memuat ulang) dikembalikan sebagai
//! [`Effect`] untuk dijalankan pemanggil.

use crate::events::BackendEvent;
use crate::model::{
    ChatId, ChatKind, ChatMessage, ChatSummary, MessageStatus, NameBook, display_title,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    Starting,
    /// Belum tertaut; `qr` berisi kode yang harus dipindai bila sudah ada.
    Pairing {
        qr: Option<String>,
        expired: bool,
    },
    /// Sudah tertaut, sedang menyambung.
    Connecting,
    Online,
    /// Sudah tertaut tetapi koneksi putus; pustaka mencoba menyambung ulang.
    Offline,
    Fatal(String),
}

/// Penyaring daftar chat (chip "Semua / Belum dibaca / Grup").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatFilter {
    #[default]
    Semua,
    BelumDibaca,
    Grup,
}

impl ChatFilter {
    pub fn matches(self, chat: &ChatSummary) -> bool {
        match self {
            Self::Semua => true,
            Self::BelumDibaca => belum_dibaca(chat),
            Self::Grup => chat.kind == ChatKind::Group,
        }
    }
}

/// Ada pesan belum dibaca, atau ditandai belum dibaca dari menu.
pub fn belum_dibaca(chat: &ChatSummary) -> bool {
    chat.unread > 0 || chat.pengaturan.tandai_belum_dibaca
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChat {
    pub id: ChatId,
    pub kind: ChatKind,
    pub messages: Vec<ChatMessage>,
}

/// Pekerjaan susulan yang harus dilakukan pemanggil setelah mengubah state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Tandai chat ini sudah dibaca di penyimpanan.
    MarkRead(ChatId),
    /// Muat ulang daftar chat, nama, dan pesan chat terbuka dari penyimpanan.
    Reload,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub phase: Phase,
    /// Perangkat ini sudah tertaut ke sebuah akun.
    pub paired: bool,
    pub chats: Vec<ChatSummary>,
    pub names: NameBook,
    pub open: Option<OpenChat>,
    pub notice: Option<String>,
    pub history_progress: Option<u32>,
    /// Daftar chat sedang menampilkan arsip.
    pub lihat_arsip: bool,
    /// Panggilan yang sedang berdering: (call_id, dari, video).
    pub panggilan_masuk: Option<(String, String, bool)>,
    /// Ada pembaruan status atau catatan panggilan baru (muat ulang tab).
    pub bagian_berubah: bool,
    /// Saluran yang diikuti (`None` = belum dimuat).
    pub saluran: Option<Vec<crate::model::Saluran>>,
    /// Kiriman terakhir per saluran.
    pub pesan_saluran: std::collections::HashMap<String, Vec<crate::model::PesanSaluran>>,
    /// Siapa yang sedang mengetik per chat: (siapa, aktivitas, sampai detik).
    pub mengetik: std::collections::HashMap<String, (String, u8, i64)>,
    /// Profil sendiri (setelah dimuat dari server).
    pub profil: Option<crate::pengaturan::ProfilSaya>,
    /// JID akun sendiri (nomor dan LID).
    pub saya: Vec<String>,
    /// Kabar berhasil yang belum ditampilkan (toast).
    pub kabar: Option<String>,
    /// Kode tautan lewat nomor telepon: `Some(Ok(kode))` atau galatnya.
    pub kode_tautan: Option<Result<String, String>>,
    /// Info chat yang sudah dimuat (panel info).
    pub info_chat: std::collections::HashMap<String, crate::model::InfoChat>,
    /// Anggota grup yang diketahui (dari penyimpanan atau server).
    pub anggota: std::collections::HashMap<String, Vec<crate::model::AnggotaGrup>>,
    /// Pengaturan privasi akun (setelah dimuat dari server).
    pub privasi: Vec<(
        crate::pengaturan::KategoriPrivasi,
        crate::pengaturan::NilaiPrivasi,
    )>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            phase: Phase::Starting,
            paired: false,
            chats: Vec::new(),
            names: NameBook::new(),
            open: None,
            notice: None,
            history_progress: None,
            lihat_arsip: false,
            panggilan_masuk: None,
            bagian_berubah: false,
            saluran: None,
            pesan_saluran: std::collections::HashMap::new(),
            mengetik: std::collections::HashMap::new(),
            profil: None,
            saya: Vec::new(),
            kabar: None,
            kode_tautan: None,
            info_chat: std::collections::HashMap::new(),
            anggota: std::collections::HashMap::new(),
            privasi: Vec::new(),
        }
    }

    /// Mengganti daftar chat dan nama dengan isi penyimpanan. Chat yang sedang
    /// dibuka tetap terbuka; pesannya diganti bila `open_messages` diberikan.
    pub fn load_snapshot(
        &mut self,
        chats: Vec<ChatSummary>,
        names: NameBook,
        open_messages: Option<Vec<ChatMessage>>,
    ) {
        self.chats = chats;
        self.names = names;
        self.sort_chats();
        if let Some(open) = self.open.as_mut() {
            if let Some(messages) = open_messages {
                open.messages = messages;
            }
            let id = open.id.clone();
            if let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) {
                chat.unread = 0;
            }
        }
    }

    /// Chat yang disematkan di paling atas, lalu yang terbaru.
    fn sort_chats(&mut self) {
        self.chats.sort_by(|a, b| {
            b.pengaturan
                .disematkan
                .cmp(&a.pengaturan.disematkan)
                .then_with(|| b.last_timestamp.cmp(&a.last_timestamp))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    /// Membuka chat dengan pesan yang sudah dimuat dari penyimpanan.
    pub fn open_chat(&mut self, id: ChatId, kind: ChatKind, messages: Vec<ChatMessage>) -> Effect {
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) {
            chat.unread = 0;
        }
        self.open = Some(OpenChat {
            id: id.clone(),
            kind,
            messages,
        });
        Effect::MarkRead(id)
    }

    pub fn close_chat(&mut self) {
        self.open = None;
    }

    pub fn title_of(&self, chat_id: &str, kind: ChatKind) -> String {
        display_title(chat_id, kind, &self.names)
    }

    /// Daftar chat yang lolos penyaring dan cocok dengan kata kunci (judul atau
    /// pratinjau, tanpa membedakan huruf besar/kecil). Kata kunci kosong = semua.
    pub fn filtered_chats(&self, query: &str, filter: ChatFilter) -> Vec<&ChatSummary> {
        let query = query.trim().to_lowercase();
        // Nomor dicari tanpa spasi, tanda hubung, atau "+": "0812 345" dan
        // "62812345" sama-sama cocok dengan +62 812-345….
        let angka: String = query.chars().filter(char::is_ascii_digit).collect();
        let angka = angka.strip_prefix('0').unwrap_or(&angka).to_owned();
        let cari_angka = angka.len() >= 3
            && query
                .chars()
                .all(|c| c.is_ascii_digit() || " +-()".contains(c));
        self.chats
            .iter()
            // Pencarian juga menemukan chat yang diarsipkan, seperti WhatsApp.
            .filter(|chat| !query.is_empty() || chat.pengaturan.diarsipkan == self.lihat_arsip)
            .filter(|chat| filter.matches(chat))
            .filter(|chat| {
                query.is_empty()
                    || self
                        .title_of(&chat.id, chat.kind)
                        .to_lowercase()
                        .contains(&query)
                    || chat.preview.to_lowercase().contains(&query)
                    || (cari_angka
                        && self
                            .names
                            .nomor_jid(&chat.id)
                            .is_some_and(|pn| crate::model::jid_user(pn).contains(&angka)))
            })
            .collect()
    }

    /// Jumlah chat yang punya pesan belum dibaca.
    pub fn unread_chat_count(&self) -> usize {
        self.chats
            .iter()
            .filter(|c| !c.pengaturan.diarsipkan && belum_dibaca(c))
            .count()
    }

    /// Teks "sedang mengetik…" untuk sebuah chat, bila masih berlaku.
    pub fn teks_mengetik(&self, chat_id: &str, grup: bool) -> Option<String> {
        let (siapa, aktivitas, sampai) = self.mengetik.get(chat_id)?;
        if *sampai < crate::format::now_secs() {
            return None;
        }
        let kerja = if *aktivitas == 2 {
            "sedang merekam audio…"
        } else {
            "sedang mengetik…"
        };
        Some(if grup {
            let msg = crate::model::ChatMessage {
                sender: siapa.clone(),
                ..Default::default()
            };
            format!(
                "{} {kerja}",
                crate::model::display_sender(&msg, &self.names)
            )
        } else {
            kerja.to_owned()
        })
    }

    /// Chat yang diarsipkan (untuk baris "Diarsipkan" dan tampilan arsip).
    pub fn chat_arsip(&self) -> impl Iterator<Item = &ChatSummary> {
        self.chats.iter().filter(|c| c.pengaturan.diarsipkan)
    }

    pub fn can_send(&self) -> bool {
        self.phase == Phase::Online
    }

    /// Menerapkan satu kabar dari backend.
    pub fn apply(&mut self, event: BackendEvent) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            BackendEvent::Starting => {
                self.phase = Phase::Starting;
            }
            BackendEvent::Ready { paired } => {
                self.paired = paired;
                self.phase = if paired {
                    Phase::Connecting
                } else {
                    Phase::Pairing {
                        qr: None,
                        expired: false,
                    }
                };
            }
            BackendEvent::Qr { code } => {
                // Server hanya menerbitkan QR untuk perangkat yang belum tertaut,
                // jadi QR selalu menang atas dugaan sebelumnya.
                self.paired = false;
                self.phase = Phase::Pairing {
                    qr: Some(code),
                    expired: false,
                };
            }
            BackendEvent::QrExpired => {
                if matches!(self.phase, Phase::Pairing { .. }) {
                    self.phase = Phase::Pairing {
                        qr: None,
                        expired: true,
                    };
                }
            }
            BackendEvent::Paired => {
                self.paired = true;
                self.phase = Phase::Connecting;
                self.notice = None;
            }
            BackendEvent::Connected => {
                self.paired = true;
                self.phase = Phase::Online;
            }
            BackendEvent::Disconnected => {
                if self.paired && !matches!(self.phase, Phase::Fatal(_)) {
                    self.phase = Phase::Offline;
                }
            }
            BackendEvent::LoggedOut { message } => {
                *self = Self::new();
                self.notice = Some(message);
            }
            // Pembaruan status tidak masuk daftar chat; tab Status dimuat ulang.
            BackendEvent::Message { message, .. }
                if message.chat_id == crate::model::STATUS_JID =>
            {
                self.bagian_berubah = true;
            }
            BackendEvent::Message { message, kind } => {
                self.on_message(message, kind, &mut effects);
            }
            BackendEvent::StatusChanged {
                chat_id,
                msg_id,
                status,
            } => self.on_status(&chat_id, &msg_id, status),
            BackendEvent::PanggilanMasuk {
                call_id,
                dari,
                video,
            } => {
                self.panggilan_masuk = Some((call_id, dari, video));
            }
            BackendEvent::PanggilanSelesai { call_id } => {
                if self
                    .panggilan_masuk
                    .as_ref()
                    .is_some_and(|(c, _, _)| *c == call_id)
                {
                    self.panggilan_masuk = None;
                }
            }
            BackendEvent::PanggilanBerubah => self.bagian_berubah = true,
            BackendEvent::Profil(p) => self.profil = Some(p),
            BackendEvent::Saya(ids) => self.saya = ids,
            BackendEvent::KodeTautan(kode) => self.kode_tautan = Some(Ok(kode)),
            BackendEvent::KodeTautanGagal(e) => self.kode_tautan = Some(Err(e)),
            BackendEvent::InfoChat(info) => {
                if info.chat_id.ends_with("@g.us") {
                    self.anggota
                        .insert(info.chat_id.clone(), info.anggota.clone());
                }
                self.info_chat.insert(info.chat_id.clone(), info);
            }
            BackendEvent::Mengetik {
                chat_id,
                siapa,
                aktivitas,
            } => {
                if aktivitas == 0 {
                    self.mengetik.remove(&chat_id);
                } else {
                    let sampai = crate::format::now_secs() + 8;
                    self.mengetik.insert(chat_id, (siapa, aktivitas, sampai));
                }
            }
            BackendEvent::Privasi(p) => self.privasi = p,
            BackendEvent::DaftarSaluran(daftar) => self.saluran = Some(daftar),
            BackendEvent::InfoSaluran(info) => {
                if let Some(s) = self
                    .saluran
                    .as_mut()
                    .and_then(|d| d.iter_mut().find(|s| s.jid == info.jid))
                {
                    *s = info;
                }
            }
            BackendEvent::PesanSaluran { jid, pesan } => {
                self.pesan_saluran.insert(jid, pesan);
            }
            BackendEvent::Alias { lid, pn } => {
                self.names.set_alias(&lid, &pn);
            }
            BackendEvent::Name { jid, name, source } => {
                self.names.offer(&jid, &name, source);
            }
            BackendEvent::Reload => effects.push(Effect::Reload),
            // Foto profil ditangani tampilan (tekstur), bukan keadaan chat.
            BackendEvent::Avatar { .. }
            | BackendEvent::AvatarKosong { .. }
            | BackendEvent::Media { .. } => {}
            BackendEvent::HistoryProgress(percent) => {
                self.history_progress = if percent >= 100 { None } else { Some(percent) };
            }
            BackendEvent::Notice(text) => self.notice = Some(text),
            BackendEvent::Kabar(text) => self.kabar = Some(text),
            BackendEvent::Fatal(text) => self.phase = Phase::Fatal(text),
        }
        effects
    }

    fn on_message(&mut self, message: ChatMessage, kind: ChatKind, effects: &mut Vec<Effect>) {
        let is_open = self.open.as_ref().is_some_and(|o| o.id == message.chat_id);
        let unread_delta = u32::from(!message.from_me && !is_open);
        let preview = message.preview();

        match self.chats.iter_mut().find(|c| c.id == message.chat_id) {
            Some(chat) => {
                if message.timestamp >= chat.last_timestamp {
                    chat.last_timestamp = message.timestamp;
                    chat.preview = preview;
                    chat.last_id = message.id.clone();
                    chat.last_from_me = message.from_me;
                    chat.last_status = message.status;
                }
                chat.unread += unread_delta;
            }
            None => self.chats.push(ChatSummary {
                id: message.chat_id.clone(),
                kind,
                last_timestamp: message.timestamp,
                preview,
                unread: unread_delta,
                last_id: message.id.clone(),
                last_from_me: message.from_me,
                last_status: message.status,
                pengaturan: Default::default(),
            }),
        }
        self.sort_chats();

        if is_open {
            if let Some(open) = self.open.as_mut() {
                insert_sorted(&mut open.messages, message.clone());
            }
            if !message.from_me {
                effects.push(Effect::MarkRead(message.chat_id));
            }
        }
    }

    fn on_status(&mut self, chat_id: &str, msg_id: &str, status: MessageStatus) {
        if let Some(open) = self.open.as_mut().filter(|o| o.id == chat_id)
            && let Some(msg) = open
                .messages
                .iter_mut()
                .find(|m| m.from_me && m.id == msg_id)
        {
            msg.status = status;
        }
        // Centang di pratinjau daftar chat ikut berubah bila ini pesan terakhirnya.
        if let Some(chat) = self
            .chats
            .iter_mut()
            .find(|c| c.id == chat_id && c.last_from_me && c.last_id == msg_id)
        {
            chat.last_status = status;
        }
    }
}

/// Memasukkan pesan sesuai urutan waktu; pesan yang sudah ada diabaikan.
/// Pesan dengan waktu sama diletakkan setelah yang sudah ada.
fn insert_sorted(messages: &mut Vec<ChatMessage>, message: ChatMessage) {
    if messages
        .iter()
        .any(|m| m.id == message.id && m.sender == message.sender)
    {
        return;
    }
    let pos = messages.partition_point(|m| m.timestamp <= message.timestamp);
    messages.insert(pos, message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NameSource;

    const BUDI: &str = "62811@s.whatsapp.net";
    const SARI: &str = "62822@s.whatsapp.net";
    const GRUP: &str = "1203@g.us";

    fn msg(chat: &str, id: &str, ts: i64, text: &str, dari_saya: bool) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            chat_id: chat.into(),
            sender: if dari_saya { "me".into() } else { chat.into() },
            sender_name: None,
            from_me: dari_saya,
            text: text.into(),
            timestamp: ts,
            status: if dari_saya {
                MessageStatus::Terkirim
            } else {
                MessageStatus::Diterima
            },
            ..Default::default()
        }
    }

    fn kind_of(chat: &str) -> ChatKind {
        ChatKind::from_jid(chat).unwrap()
    }

    fn masuk(state: &mut AppState, m: ChatMessage) -> Vec<Effect> {
        let kind = kind_of(&m.chat_id);
        state.apply(BackendEvent::Message { message: m, kind })
    }

    #[test]
    fn alur_fase_perangkat_baru_sampai_online() {
        let mut s = AppState::new();
        assert_eq!(s.phase, Phase::Starting);
        s.apply(BackendEvent::Ready { paired: false });
        assert_eq!(
            s.phase,
            Phase::Pairing {
                qr: None,
                expired: false
            }
        );
        s.apply(BackendEvent::Qr {
            code: "kode-1".into(),
        });
        assert_eq!(
            s.phase,
            Phase::Pairing {
                qr: Some("kode-1".into()),
                expired: false
            }
        );
        s.apply(BackendEvent::Qr {
            code: "kode-2".into(),
        });
        assert!(matches!(&s.phase, Phase::Pairing { qr: Some(c), .. } if c == "kode-2"));
        assert!(!s.paired);
        s.apply(BackendEvent::Paired);
        assert!(s.paired);
        assert_eq!(s.phase, Phase::Connecting);
        s.apply(BackendEvent::Connected);
        assert_eq!(s.phase, Phase::Online);
        assert!(s.can_send());
    }

    #[test]
    fn sesi_tersimpan_langsung_menyambung_tanpa_qr() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: true });
        assert!(s.paired);
        assert_eq!(s.phase, Phase::Connecting);
        assert!(!s.can_send());
    }

    #[test]
    fn qr_dari_server_membuktikan_belum_tertaut_walau_dugaan_awal_salah() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: true });
        s.apply(BackendEvent::Qr { code: "x".into() });
        assert!(!s.paired);
        assert!(matches!(&s.phase, Phase::Pairing { qr: Some(c), .. } if c == "x"));
    }

    #[test]
    fn qr_kedaluwarsa_hanya_berlaku_saat_menautkan() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: false });
        s.apply(BackendEvent::Qr { code: "x".into() });
        s.apply(BackendEvent::QrExpired);
        assert_eq!(
            s.phase,
            Phase::Pairing {
                qr: None,
                expired: true
            }
        );
        let mut online = AppState::new();
        online.apply(BackendEvent::Ready { paired: true });
        online.apply(BackendEvent::Connected);
        online.apply(BackendEvent::QrExpired);
        assert_eq!(online.phase, Phase::Online);
    }

    #[test]
    fn koneksi_putus_dan_pulih() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: true });
        s.apply(BackendEvent::Connected);
        s.apply(BackendEvent::Disconnected);
        assert_eq!(s.phase, Phase::Offline);
        assert!(!s.can_send());
        s.apply(BackendEvent::Connected);
        assert_eq!(s.phase, Phase::Online);
    }

    #[test]
    fn putus_sebelum_tertaut_tidak_mengubah_fase_penautan() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: false });
        s.apply(BackendEvent::Disconnected);
        assert!(matches!(s.phase, Phase::Pairing { .. }));
    }

    #[test]
    fn galat_fatal_tidak_ditimpa_oleh_putus_koneksi() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: true });
        s.apply(BackendEvent::Fatal("rusak".into()));
        s.apply(BackendEvent::Disconnected);
        assert_eq!(s.phase, Phase::Fatal("rusak".into()));
    }

    #[test]
    fn logout_mengosongkan_semuanya_dan_menyisakan_pesan() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Ready { paired: true });
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        s.apply(BackendEvent::Name {
            jid: BUDI.into(),
            name: "Budi".into(),
            source: NameSource::Resmi,
        });
        s.apply(BackendEvent::LoggedOut {
            message: "Anda sudah keluar".into(),
        });
        assert!(!s.paired);
        assert!(s.chats.is_empty());
        assert!(s.names.is_empty());
        assert!(s.open.is_none());
        assert_eq!(s.phase, Phase::Starting);
        assert_eq!(s.notice.as_deref(), Some("Anda sudah keluar"));
    }

    #[test]
    fn pesan_masuk_membuat_chat_dan_menambah_belum_dibaca() {
        let mut s = AppState::new();
        let efek = masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        assert!(efek.is_empty());
        assert_eq!(s.chats.len(), 1);
        assert_eq!(s.chats[0].unread, 1);
        assert_eq!(s.chats[0].preview, "halo");
        masuk(&mut s, msg(BUDI, "b", 11, "apa kabar", false));
        assert_eq!(s.chats[0].unread, 2);
        assert_eq!(s.chats[0].preview, "apa kabar");
    }

    #[test]
    fn pesan_sendiri_tidak_menambah_belum_dibaca() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "halo", true));
        assert_eq!(s.chats[0].unread, 0);
        // Awalan "Anda:" dipasang oleh tampilan; yang disimpan hanya isinya.
        assert_eq!(s.chats[0].preview, "halo");
        assert!(s.chats[0].last_from_me);
        assert_eq!(s.chats[0].last_id, "a");
    }

    #[test]
    fn centang_pratinjau_mengikuti_status_pesan_terakhir_saja() {
        let mut s = AppState::new();
        let mut kirim = msg(BUDI, "k1", 10, "halo", true);
        kirim.status = MessageStatus::Terkirim;
        masuk(&mut s, kirim);
        assert_eq!(s.chats[0].last_status, MessageStatus::Terkirim);
        // Status pesan lain di chat yang sama tidak mengubah centang pratinjau.
        s.apply(BackendEvent::StatusChanged {
            chat_id: BUDI.into(),
            msg_id: "lain".into(),
            status: MessageStatus::Dibaca,
        });
        assert_eq!(s.chats[0].last_status, MessageStatus::Terkirim);
        s.apply(BackendEvent::StatusChanged {
            chat_id: BUDI.into(),
            msg_id: "k1".into(),
            status: MessageStatus::Dibaca,
        });
        assert_eq!(s.chats[0].last_status, MessageStatus::Dibaca);
        // Pesan masuk baru menggantikan penanda "terakhir dari kita".
        masuk(&mut s, msg(BUDI, "m2", 20, "balasan", false));
        assert!(!s.chats[0].last_from_me);
    }

    #[test]
    fn chat_urut_dari_aktivitas_terbaru() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "lama", false));
        masuk(&mut s, msg(SARI, "b", 20, "tengah", false));
        masuk(&mut s, msg(GRUP, "c", 30, "baru", false));
        let urutan: Vec<_> = s.chats.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(urutan, [GRUP, SARI, BUDI]);
        masuk(&mut s, msg(BUDI, "d", 40, "naik", false));
        assert_eq!(s.chats[0].id, BUDI);
    }

    #[test]
    fn pesan_lama_tidak_mengubah_pratinjau() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "b", 50, "baru", false));
        masuk(&mut s, msg(BUDI, "a", 10, "lama", false));
        assert_eq!(s.chats[0].preview, "baru");
        assert_eq!(s.chats[0].last_timestamp, 50);
        assert_eq!(s.chats[0].unread, 2);
    }

    #[test]
    fn membuka_chat_menghapus_belum_dibaca_dan_meminta_tandai_dibaca() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        let efek = s.open_chat(
            BUDI.into(),
            ChatKind::Direct,
            vec![msg(BUDI, "a", 10, "halo", false)],
        );
        assert_eq!(efek, Effect::MarkRead(BUDI.into()));
        assert_eq!(s.chats[0].unread, 0);
        assert_eq!(s.open.as_ref().unwrap().messages.len(), 1);
    }

    #[test]
    fn pesan_masuk_di_chat_terbuka_langsung_tampil_dan_dibaca() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        s.open_chat(
            BUDI.into(),
            ChatKind::Direct,
            vec![msg(BUDI, "a", 10, "halo", false)],
        );
        let efek = masuk(&mut s, msg(BUDI, "b", 11, "baru masuk", false));
        assert_eq!(efek, vec![Effect::MarkRead(BUDI.into())]);
        assert_eq!(s.chats[0].unread, 0);
        let teks: Vec<_> = s
            .open
            .as_ref()
            .unwrap()
            .messages
            .iter()
            .map(|m| m.text.clone())
            .collect();
        assert_eq!(teks, ["halo", "baru masuk"]);
    }

    #[test]
    fn pesan_di_chat_lain_tidak_masuk_ke_chat_terbuka() {
        let mut s = AppState::new();
        s.open_chat(BUDI.into(), ChatKind::Direct, vec![]);
        masuk(&mut s, msg(SARI, "a", 10, "untuk Sari", false));
        assert!(s.open.as_ref().unwrap().messages.is_empty());
        assert_eq!(s.chats.iter().find(|c| c.id == SARI).unwrap().unread, 1);
    }

    #[test]
    fn pesan_ganda_tidak_muncul_dua_kali() {
        let mut s = AppState::new();
        s.open_chat(BUDI.into(), ChatKind::Direct, vec![]);
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        assert_eq!(s.open.as_ref().unwrap().messages.len(), 1);
    }

    #[test]
    fn pesan_datang_tidak_berurutan_disisipkan_sesuai_waktu() {
        let mut s = AppState::new();
        s.open_chat(BUDI.into(), ChatKind::Direct, vec![]);
        masuk(&mut s, msg(BUDI, "b", 20, "kedua", false));
        masuk(&mut s, msg(BUDI, "a", 10, "pertama", false));
        masuk(&mut s, msg(BUDI, "c", 20, "ketiga", false));
        let teks: Vec<_> = s
            .open
            .as_ref()
            .unwrap()
            .messages
            .iter()
            .map(|m| m.text.clone())
            .collect();
        assert_eq!(teks, ["pertama", "kedua", "ketiga"]);
    }

    #[test]
    fn status_pesan_keluar_diperbarui_di_chat_terbuka() {
        let mut s = AppState::new();
        s.open_chat(BUDI.into(), ChatKind::Direct, vec![]);
        let mut kirim = msg(BUDI, "k1", 10, "halo", true);
        kirim.status = MessageStatus::Mengirim;
        masuk(&mut s, kirim);
        s.apply(BackendEvent::StatusChanged {
            chat_id: BUDI.into(),
            msg_id: "k1".into(),
            status: MessageStatus::Terkirim,
        });
        assert_eq!(
            s.open.as_ref().unwrap().messages[0].status,
            MessageStatus::Terkirim
        );
        s.apply(BackendEvent::StatusChanged {
            chat_id: BUDI.into(),
            msg_id: "tidak-ada".into(),
            status: MessageStatus::Gagal,
        });
        assert_eq!(
            s.open.as_ref().unwrap().messages[0].status,
            MessageStatus::Terkirim
        );
    }

    #[test]
    fn nama_baru_mengubah_judul_chat() {
        let mut s = AppState::new();
        assert_eq!(s.title_of(BUDI, ChatKind::Direct), "+62 811");
        s.apply(BackendEvent::Name {
            jid: BUDI.into(),
            name: "Budi".into(),
            source: NameSource::Resmi,
        });
        assert_eq!(s.title_of(BUDI, ChatKind::Direct), "Budi");
    }

    #[test]
    fn muat_ulang_diteruskan_sebagai_efek_dan_snapshot_menjaga_chat_terbuka() {
        let mut s = AppState::new();
        assert_eq!(s.apply(BackendEvent::Reload), vec![Effect::Reload]);
        s.open_chat(
            BUDI.into(),
            ChatKind::Direct,
            vec![msg(BUDI, "a", 1, "lama", false)],
        );
        let chats = vec![ChatSummary {
            id: BUDI.into(),
            kind: ChatKind::Direct,
            last_timestamp: 5,
            preview: "x".into(),
            unread: 3,
            last_id: "b".into(),
            last_from_me: false,
            last_status: MessageStatus::Diterima,
            pengaturan: Default::default(),
        }];
        s.load_snapshot(
            chats,
            NameBook::new(),
            Some(vec![
                msg(BUDI, "a", 1, "lama", false),
                msg(BUDI, "b", 5, "x", false),
            ]),
        );
        assert_eq!(
            s.chats[0].unread, 0,
            "chat yang sedang dibuka dianggap dibaca"
        );
        assert_eq!(s.open.as_ref().unwrap().messages.len(), 2);
    }

    #[test]
    fn kemajuan_riwayat_hilang_saat_selesai() {
        let mut s = AppState::new();
        s.apply(BackendEvent::HistoryProgress(40));
        assert_eq!(s.history_progress, Some(40));
        s.apply(BackendEvent::HistoryProgress(100));
        assert_eq!(s.history_progress, None);
    }

    #[test]
    fn pencarian_chat_by_nama_atau_pratinjau_tanpa_beda_huruf() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "Rapat besok jam 9", false));
        masuk(&mut s, msg(SARI, "b", 20, "oke siap", false));
        s.apply(BackendEvent::Name {
            jid: SARI.into(),
            name: "Sari Dewi".into(),
            source: NameSource::Resmi,
        });
        assert_eq!(s.filtered_chats("", ChatFilter::Semua).len(), 2);
        assert_eq!(s.filtered_chats("SARI", ChatFilter::Semua)[0].id, SARI);
        assert_eq!(s.filtered_chats("rapat", ChatFilter::Semua)[0].id, BUDI);
        assert_eq!(s.filtered_chats("62811", ChatFilter::Semua)[0].id, BUDI);
        assert_eq!(s.filtered_chats("+62 811", ChatFilter::Semua)[0].id, BUDI);
        assert_eq!(s.filtered_chats("0811", ChatFilter::Semua)[0].id, BUDI);
        assert!(s.filtered_chats("tidak ada", ChatFilter::Semua).is_empty());
    }

    #[test]
    fn chat_arsip_terpisah_kecuali_saat_mencari() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        masuk(&mut s, msg(SARI, "b", 20, "arsip", false));
        s.chats
            .iter_mut()
            .find(|c| c.id == SARI)
            .unwrap()
            .pengaturan
            .diarsipkan = true;
        let ids = |v: Vec<&ChatSummary>| v.into_iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(s.filtered_chats("", ChatFilter::Semua)),
            vec![BUDI.to_owned()]
        );
        // Chat arsip tidak dihitung di lencana rel.
        assert_eq!(s.unread_chat_count(), 1);
        assert_eq!(s.chat_arsip().count(), 1);
        s.lihat_arsip = true;
        assert_eq!(
            ids(s.filtered_chats("", ChatFilter::Semua)),
            vec![SARI.to_owned()]
        );
        s.lihat_arsip = false;
        // Pencarian menemukan chat arsip juga.
        assert_eq!(
            ids(s.filtered_chats("arsip", ChatFilter::Semua)),
            vec![SARI.to_owned()]
        );
    }

    #[test]
    fn chat_disematkan_selalu_di_atas() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "lama", false));
        s.chats[0].pengaturan.disematkan = 5;
        masuk(&mut s, msg(SARI, "b", 20, "baru", false));
        assert_eq!(s.chats[0].id, BUDI);
        // Ditandai belum dibaca tanpa pesan baru tetap dihitung belum dibaca.
        s.chats[1].unread = 0;
        s.chats[1].pengaturan.tandai_belum_dibaca = true;
        assert!(belum_dibaca(&s.chats[1]));
        assert_eq!(s.filtered_chats("", ChatFilter::BelumDibaca).len(), 2);
    }

    #[test]
    fn penyaring_belum_dibaca_dan_grup() {
        let mut s = AppState::new();
        masuk(&mut s, msg(BUDI, "a", 10, "halo", false));
        masuk(&mut s, msg(SARI, "b", 20, "oke", true));
        masuk(&mut s, msg(GRUP, "c", 30, "rapat", false));
        let ids = |f| -> Vec<String> {
            s.filtered_chats("", f)
                .iter()
                .map(|c| c.id.clone())
                .collect()
        };
        assert_eq!(ids(ChatFilter::Semua).len(), 3);
        assert_eq!(ids(ChatFilter::BelumDibaca), [GRUP, BUDI]);
        assert_eq!(ids(ChatFilter::Grup), [GRUP]);
        assert_eq!(s.unread_chat_count(), 2);
        // Penyaring dan kata kunci berlaku bersamaan.
        assert_eq!(s.filtered_chats("halo", ChatFilter::Grup).len(), 0);
        assert_eq!(s.filtered_chats("halo", ChatFilter::BelumDibaca).len(), 1);
    }

    #[test]
    fn notice_dan_fatal_disimpan() {
        let mut s = AppState::new();
        s.apply(BackendEvent::Notice("hai".into()));
        assert_eq!(s.notice.as_deref(), Some("hai"));
        s.apply(BackendEvent::Fatal("mati".into()));
        assert_eq!(s.phase, Phase::Fatal("mati".into()));
    }
}
