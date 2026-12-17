//! Penyimpanan lokal (SQLite) untuk chat, pesan, dan nama kontak.
//!
//! Ini database terpisah dari database sesi milik pustaka WhatsApp. Isinya
//! teks pesan **tanpa enkripsi** di disk, jadi perlakukan seperti data pribadi.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::model::{
    AksiChat, AnggotaGrup, CatatanPanggilan, ChatId, ChatKind, ChatMessage, ChatSummary, InfoMedia,
    JenisMedia, MessageStatus, NameBook, NameSource, PengaturanChat, PeranAnggota, Quote,
    SENDER_SAYA, StatusPanggilan, should_replace_name,
};

const FLAG_DITERUSKAN: i64 = 1;
const FLAG_DIEDIT: i64 = 2;
const FLAG_DIHAPUS: i64 = 4;
const FLAG_BINTANG: i64 = 8;

fn flags_dari(m: &ChatMessage) -> i64 {
    (if m.forwarded { FLAG_DITERUSKAN } else { 0 })
        | (if m.edited { FLAG_DIEDIT } else { 0 })
        | (if m.deleted { FLAG_DIHAPUS } else { 0 })
        | (if m.starred { FLAG_BINTANG } else { 0 })
}

const VERSI_SKEMA: i64 = 8;

#[derive(Debug)]
pub enum StoreError {
    Sql(rusqlite::Error),
    /// Database dibuat oleh versi aplikasi yang lebih baru.
    VersiTerlaluBaru(i64),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sql(e) => write!(f, "kesalahan database: {e}"),
            Self::VersiTerlaluBaru(v) => write!(
                f,
                "database riwayat dibuat oleh versi aplikasi yang lebih baru (skema {v})"
            ),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sql(e) => Some(e),
            Self::VersiTerlaluBaru(_) => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

/// Pembuat, rahasia, dan pilihan sebuah polling.
pub type DataPolling = (String, Vec<u8>, Vec<String>);

/// Penyimpanan yang dipakai bersama thread UI dan thread backend.
pub type SharedStore = Arc<Mutex<Store>>;

/// Mengunci penyimpanan. Bila thread lain sempat panik saat memegang kunci,
/// datanya tetap dipakai: transaksi SQLite sudah menjaga konsistensinya.
pub fn lock_store(store: &SharedStore) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Satu pesan yang akan disimpan.
#[derive(Debug, Clone)]
pub struct NewMessage {
    pub message: ChatMessage,
    pub kind: ChatKind,
    /// `true` bila pesan dianggap sudah dibaca (riwayat lama, pesan sendiri).
    pub read: bool,
    /// Pesan lampiran asli (protobuf) untuk mengunduh berkasnya nanti.
    pub media_proto: Option<Vec<u8>>,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> StoreResult<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> StoreResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> StoreResult<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let versi: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if versi > VERSI_SKEMA {
            return Err(StoreError::VersiTerlaluBaru(versi));
        }
        if versi < 1 {
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS chats(
                     id TEXT PRIMARY KEY,
                     kind INTEGER NOT NULL,
                     last_ts INTEGER NOT NULL DEFAULT 0,
                     preview TEXT NOT NULL DEFAULT ''
                 );
                 CREATE TABLE IF NOT EXISTS messages(
                     chat_id TEXT NOT NULL,
                     msg_id TEXT NOT NULL,
                     sender TEXT NOT NULL,
                     sender_name TEXT,
                     from_me INTEGER NOT NULL,
                     body TEXT NOT NULL,
                     ts INTEGER NOT NULL,
                     status INTEGER NOT NULL,
                     is_read INTEGER NOT NULL DEFAULT 1,
                     UNIQUE(chat_id, sender, msg_id)
                 );
                 CREATE INDEX IF NOT EXISTS idx_messages_chat_ts ON messages(chat_id, ts);
                 CREATE TABLE IF NOT EXISTS names(
                     jid TEXT PRIMARY KEY,
                     name TEXT NOT NULL,
                     rank INTEGER NOT NULL
                 );
                 PRAGMA user_version = 1;
                 COMMIT;",
            )?;
        }
        if versi < 2 {
            // v2: balasan yang mengutip, penanda diteruskan/diedit/dihapus.
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE messages ADD COLUMN quote_sender TEXT;
                 ALTER TABLE messages ADD COLUMN quote_text TEXT;
                 ALTER TABLE messages ADD COLUMN flags INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?;
        }
        if versi < 3 {
            // v3: pemetaan LID (ID samaran WhatsApp) ke nomor telepon, supaya
            // pengirim yang hanya dikenal lewat LID bisa ditampilkan nomornya.
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS aliases(
                     lid TEXT PRIMARY KEY,
                     pn TEXT NOT NULL
                 );
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        if versi < 4 {
            // v4: lampiran (foto, stiker, video, dokumen, ...). `media_proto`
            // menyimpan pesan asli supaya berkasnya bisa diunduh nanti.
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE messages ADD COLUMN media_kind INTEGER;
                 ALTER TABLE messages ADD COLUMN media_thumb BLOB;
                 ALTER TABLE messages ADD COLUMN media_w INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE messages ADD COLUMN media_h INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE messages ADD COLUMN media_secs INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE messages ADD COLUMN media_name TEXT;
                 ALTER TABLE messages ADD COLUMN media_size INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE messages ADD COLUMN media_detail TEXT;
                 ALTER TABLE messages ADD COLUMN media_anim INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE messages ADD COLUMN media_proto BLOB;
                 PRAGMA user_version = 4;
                 COMMIT;",
            )?;
        }
        if versi < 5 {
            // v5: pengaturan chat yang disinkronkan dengan ponsel.
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE chats ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE chats ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE chats ADD COLUMN muted_until INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE chats ADD COLUMN marked_unread INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 5;
                 COMMIT;",
            )?;
        }
        if versi < 6 {
            // v6: reaksi emoji, satu per orang per pesan.
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS reactions(
                     chat_id TEXT NOT NULL,
                     msg_id TEXT NOT NULL,
                     reactor TEXT NOT NULL,
                     emoji TEXT NOT NULL,
                     ts INTEGER NOT NULL,
                     PRIMARY KEY(chat_id, msg_id, reactor)
                 );
                 PRAGMA user_version = 6;
                 COMMIT;",
            )?;
        }
        if versi < 7 {
            // v7: catatan panggilan dan hubungan grup–komunitas.
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS panggilan(
                     call_id TEXT PRIMARY KEY,
                     peer TEXT NOT NULL,
                     ts INTEGER NOT NULL,
                     video INTEGER NOT NULL,
                     status INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS hierarki(
                     group_id TEXT PRIMARY KEY,
                     parent TEXT,
                     komunitas INTEGER NOT NULL DEFAULT 0
                 );
                 PRAGMA user_version = 7;
                 COMMIT;",
            )?;
        }
        if versi < 8 {
            // v8: anggota grup, rahasia polling, dan suara polling.
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS anggota(
                     group_id TEXT NOT NULL,
                     jid TEXT NOT NULL,
                     peran INTEGER NOT NULL,
                     PRIMARY KEY(group_id, jid)
                 );
                 CREATE TABLE IF NOT EXISTS polling(
                     chat_id TEXT NOT NULL,
                     msg_id TEXT NOT NULL,
                     creator TEXT NOT NULL,
                     secret BLOB NOT NULL,
                     PRIMARY KEY(chat_id, msg_id)
                 );
                 CREATE TABLE IF NOT EXISTS suara(
                     chat_id TEXT NOT NULL,
                     poll_id TEXT NOT NULL,
                     voter TEXT NOT NULL,
                     pilihan TEXT NOT NULL,
                     ts INTEGER NOT NULL,
                     PRIMARY KEY(chat_id, poll_id, voter)
                 );
                 PRAGMA user_version = 8;
                 COMMIT;",
            )?;
        }
        Ok(Self { conn })
    }

    /// Menyimpan satu batch pesan secara atomik (semua atau tidak sama sekali),
    /// dan idempoten: pesan yang sudah ada (kunci chat + pengirim + id) dilewati.
    /// Hasilnya sejajar dengan `items`: `true` berarti pesan itu baru disimpan.
    pub fn insert_batch(&mut self, items: &[NewMessage]) -> StoreResult<Vec<bool>> {
        let tx = self.conn.transaction()?;
        let mut baru = Vec::with_capacity(items.len());
        {
            let mut insert = tx.prepare_cached(
                "INSERT OR IGNORE INTO messages
                    (chat_id, msg_id, sender, sender_name, from_me, body, ts, status, is_read,
                     quote_sender, quote_text, flags,
                     media_kind, media_thumb, media_w, media_h, media_secs, media_name,
                     media_size, media_detail, media_anim, media_proto)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                        ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22
                 WHERE NOT EXISTS (
                     SELECT 1 FROM messages WHERE chat_id = ?1 AND msg_id = ?2
                       AND (sender = ?3 OR (sender LIKE '%@lid') <> (?3 LIKE '%@lid'))
                 )",
            )?;
            // Pengirim yang sama bisa tercatat sebagai LID di satu salinan dan
            // nomor di salinan lain; keduanya dianggap pesan yang sama. (Dua
            // pengirim berbeda bertipe sama tetap dibedakan.) Kutipan dan tanda
            // diteruskan yang belum tersimpan (versi lama) dilengkapi.
            let mut lengkapi_kutipan = tx.prepare_cached(
                "UPDATE messages SET quote_sender = ?3, quote_text = ?4, flags = flags | ?5
                 WHERE chat_id = ?1 AND msg_id = ?2
                   AND (sender = ?6 OR (sender LIKE '%@lid') <> (?6 LIKE '%@lid'))
                   AND ((quote_text IS NULL AND ?4 IS NOT NULL) OR (flags & ?5) <> ?5)",
            )?;
            // Pesan lama yang tersimpan sebagai penanda teks ("[Stiker]") dan
            // datang lagi dengan lampirannya dilengkapi, tanpa dihitung baru.
            let mut lengkapi = tx.prepare_cached(
                "UPDATE messages SET body = ?4,
                     media_kind = ?5, media_thumb = ?6, media_w = ?7, media_h = ?8,
                     media_secs = ?9, media_name = ?10, media_size = ?11,
                     media_detail = ?12, media_anim = ?13, media_proto = ?14
                 WHERE chat_id = ?1 AND msg_id = ?3 AND media_kind IS NULL
                   AND (sender = ?2 OR (sender LIKE '%@lid') <> (?2 LIKE '%@lid'))",
            )?;
            let mut chat = tx.prepare_cached(
                "INSERT INTO chats(id, kind, last_ts, preview) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                     last_ts = CASE WHEN excluded.last_ts >= chats.last_ts
                                    THEN excluded.last_ts ELSE chats.last_ts END,
                     preview = CASE WHEN excluded.last_ts >= chats.last_ts
                                    THEN excluded.preview ELSE chats.preview END",
            )?;
            for item in items {
                let m = &item.message;
                let md = m.media.as_deref();
                let n = insert.execute(params![
                    m.chat_id,
                    m.id,
                    m.sender,
                    m.sender_name,
                    m.from_me,
                    m.text,
                    m.timestamp,
                    m.status.code(),
                    item.read,
                    m.quote.as_ref().map(|q| q.sender.as_str()),
                    m.quote.as_ref().map(|q| q.text.as_str()),
                    flags_dari(m),
                    md.map(|x| x.jenis.code()),
                    md.and_then(|x| x.thumb.as_deref()),
                    md.map_or(0, |x| x.lebar),
                    md.map_or(0, |x| x.tinggi),
                    md.map_or(0, |x| x.detik),
                    md.and_then(|x| x.nama.as_deref()),
                    md.map_or(0, |x| x.ukuran as i64),
                    md.and_then(|x| x.detail.as_deref()),
                    md.is_some_and(|x| x.animasi),
                    item.media_proto.as_deref(),
                ])?;
                if n == 0 && (m.quote.is_some() || m.forwarded) {
                    lengkapi_kutipan.execute(params![
                        m.chat_id,
                        m.id,
                        m.quote.as_ref().map(|q| q.sender.as_str()),
                        m.quote.as_ref().map(|q| q.text.as_str()),
                        if m.forwarded { FLAG_DITERUSKAN } else { 0 },
                        m.sender,
                    ])?;
                }
                if n == 0
                    && let Some(x) = md
                {
                    lengkapi.execute(params![
                        m.chat_id,
                        m.sender,
                        m.id,
                        m.text,
                        x.jenis.code(),
                        x.thumb.as_deref(),
                        x.lebar,
                        x.tinggi,
                        x.detik,
                        x.nama.as_deref(),
                        x.ukuran as i64,
                        x.detail.as_deref(),
                        x.animasi,
                        item.media_proto.as_deref(),
                    ])?;
                }
                if n == 1 {
                    chat.execute(params![
                        m.chat_id,
                        item.kind.code(),
                        m.timestamp,
                        m.preview(),
                    ])?;
                }
                baru.push(n == 1);
            }
        }
        tx.commit()?;
        Ok(baru)
    }

    pub fn insert_message(&mut self, item: &NewMessage) -> StoreResult<bool> {
        Ok(self.insert_batch(std::slice::from_ref(item))?[0])
    }

    /// Mengubah status pesan keluar. `true` bila ada baris yang berubah.
    pub fn set_status(
        &self,
        chat_id: &str,
        msg_id: &str,
        status: MessageStatus,
    ) -> StoreResult<bool> {
        let n = self.conn.execute(
            "UPDATE messages SET status = ?3
             WHERE chat_id = ?1 AND msg_id = ?2 AND from_me = 1",
            params![chat_id, msg_id, status.code()],
        )?;
        Ok(n > 0)
    }

    /// Menaikkan status pesan keluar menurut tanda terima: terkirim -> sampai
    /// -> dibaca. Tidak pernah menurunkan dan tidak menyentuh pesan gagal.
    /// Dicari lewat ID pesan saja (unik untuk kiriman kita) karena alamat chat
    /// di tanda terima bisa berbeda bentuk (nomor vs LID). Mengembalikan chat
    /// yang berubah.
    pub fn advance_status(&self, msg_id: &str, target: MessageStatus) -> StoreResult<Vec<ChatId>> {
        let dari: &[MessageStatus] = match target {
            MessageStatus::Sampai => &[MessageStatus::Mengirim, MessageStatus::Terkirim],
            MessageStatus::Dibaca => &[
                MessageStatus::Mengirim,
                MessageStatus::Terkirim,
                MessageStatus::Sampai,
            ],
            _ => return Ok(Vec::new()),
        };
        let daftar: Vec<String> = dari.iter().map(|s| s.code().to_string()).collect();
        let sql = format!(
            "UPDATE messages SET status = ?1
             WHERE msg_id = ?2 AND from_me = 1 AND status IN ({})
             RETURNING chat_id",
            daftar.join(",")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![target.code(), msg_id], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Menandai pesan sebagai dihapus untuk semua orang. Isinya dikosongkan.
    /// Mengembalikan chat yang terpengaruh.
    pub fn mark_deleted(&mut self, msg_id: &str, from_me: bool) -> StoreResult<Vec<ChatId>> {
        let tx = self.conn.transaction()?;
        let chats: Vec<String> = {
            let mut stmt = tx.prepare(
                "UPDATE messages SET body = '', flags = flags | ?3,
                        quote_sender = NULL, quote_text = NULL
                 WHERE msg_id = ?1 AND from_me = ?2
                 RETURNING chat_id",
            )?;
            let rows = stmt.query_map(params![msg_id, from_me, FLAG_DIHAPUS], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for chat in &chats {
            refresh_preview(&tx, chat)?;
        }
        tx.commit()?;
        Ok(chats)
    }

    /// Mengganti isi pesan karena diedit pengirimnya. Pesan yang sudah dihapus
    /// tidak diubah. Mengembalikan chat yang terpengaruh.
    pub fn apply_edit(
        &mut self,
        msg_id: &str,
        from_me: bool,
        teks_baru: &str,
    ) -> StoreResult<Vec<ChatId>> {
        let tx = self.conn.transaction()?;
        let chats: Vec<String> = {
            let mut stmt = tx.prepare(
                "UPDATE messages SET body = ?3, flags = flags | ?4
                 WHERE msg_id = ?1 AND from_me = ?2 AND flags & ?5 = 0
                 RETURNING chat_id",
            )?;
            let rows = stmt.query_map(
                params![msg_id, from_me, teks_baru, FLAG_DIEDIT, FLAG_DIHAPUS],
                |r| r.get(0),
            )?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for chat in &chats {
            refresh_preview(&tx, chat)?;
        }
        tx.commit()?;
        Ok(chats)
    }

    /// Pesan keluar yang masih berstatus "mengirim" saat aplikasi dibuka lagi
    /// tidak akan pernah selesai (prosesnya sudah mati); tandai sebagai gagal.
    pub fn fail_stuck_sending(&self) -> StoreResult<usize> {
        Ok(self.conn.execute(
            "UPDATE messages SET status = ?1 WHERE status = ?2",
            params![MessageStatus::Gagal.code(), MessageStatus::Mengirim.code()],
        )?)
    }

    /// Mendaftarkan chat tanpa pesan (mis. grup yang diikuti). `true` bila baru.
    pub fn ensure_chat(&self, id: &str, kind: ChatKind) -> StoreResult<bool> {
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO chats(id, kind) VALUES (?1, ?2)",
            params![id, kind.code()],
        )?;
        Ok(n == 1)
    }

    /// Daftar chat, yang terbaru di atas, lengkap dengan jumlah belum dibaca.
    pub fn load_chats(&self) -> StoreResult<Vec<ChatSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.kind, c.last_ts, c.preview,
                    (SELECT COUNT(*) FROM messages m
                      WHERE m.chat_id = c.id AND m.is_read = 0 AND m.from_me = 0),
                    (SELECT m.msg_id FROM messages m WHERE m.chat_id = c.id
                      ORDER BY m.ts DESC, m.rowid DESC LIMIT 1),
                    (SELECT m.from_me FROM messages m WHERE m.chat_id = c.id
                      ORDER BY m.ts DESC, m.rowid DESC LIMIT 1),
                    (SELECT m.status FROM messages m WHERE m.chat_id = c.id
                      ORDER BY m.ts DESC, m.rowid DESC LIMIT 1),
                    c.archived, c.pinned, c.muted_until, c.marked_unread
             FROM chats c
             WHERE c.id <> 'status@broadcast'
             ORDER BY c.pinned DESC, c.last_ts DESC, c.id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ChatSummary {
                id: r.get(0)?,
                kind: ChatKind::from_code(r.get(1)?),
                last_timestamp: r.get(2)?,
                preview: r.get(3)?,
                unread: r.get::<_, i64>(4)?.max(0) as u32,
                last_id: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                last_from_me: r.get::<_, Option<bool>>(6)?.unwrap_or(false),
                last_status: MessageStatus::from_code(r.get::<_, Option<i64>>(7)?.unwrap_or(0)),
                pengaturan: PengaturanChat {
                    diarsipkan: r.get(8)?,
                    disematkan: r.get(9)?,
                    bisu_sampai: r.get(10)?,
                    tandai_belum_dibaca: r.get(11)?,
                },
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// `limit` pesan terakhir sebuah chat, urut dari yang terlama.
    pub fn load_messages(&self, chat_id: &str, limit: usize) -> StoreResult<Vec<ChatMessage>> {
        let sql = format!(
            "SELECT {KOLOM_PESAN} FROM messages WHERE chat_id = ?1
             ORDER BY ts DESC, rowid DESC LIMIT ?2"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![chat_id, limit as i64], baris_pesan)?;
        let mut out = rows.collect::<Result<Vec<_>, _>>()?;
        out.reverse();
        drop(stmt);
        self.lampirkan_reaksi(chat_id, &mut out)?;
        self.lampirkan_suara(chat_id, &mut out)?;
        Ok(out)
    }

    fn lampirkan_suara(&self, chat_id: &str, pesan: &mut [ChatMessage]) -> StoreResult<()> {
        if !pesan.iter().any(|m| {
            m.media
                .as_deref()
                .is_some_and(|x| x.jenis == JenisMedia::Polling)
        }) {
            return Ok(());
        }
        let mut stmt = self
            .conn
            .prepare("SELECT poll_id, voter, pilihan FROM suara WHERE chat_id = ?1 ORDER BY ts")?;
        let mut suara: std::collections::HashMap<String, Vec<(String, Vec<String>)>> =
            std::collections::HashMap::new();
        for baris in stmt.query_map(params![chat_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (poll, voter, pilihan) = baris?;
            let pilihan = pilihan
                .lines()
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            suara.entry(poll).or_default().push((voter, pilihan));
        }
        for m in pesan {
            if let Some(s) = suara.remove(&m.id) {
                m.suara = s;
            }
        }
        Ok(())
    }

    /// Menyimpan rahasia sebuah polling (untuk memilih dan membuka suara).
    pub fn set_polling(
        &self,
        chat_id: &str,
        msg_id: &str,
        creator: &str,
        secret: &[u8],
    ) -> StoreResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO polling(chat_id, msg_id, creator, secret)
             VALUES (?1, ?2, ?3, ?4)",
            params![chat_id, msg_id, creator, secret],
        )?;
        Ok(())
    }

    /// Rahasia, pembuat, dan pilihan sebuah polling.
    pub fn polling(&self, chat_id: &str, msg_id: &str) -> StoreResult<Option<DataPolling>> {
        let baris: Option<(String, Vec<u8>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT p.creator, p.secret, m.media_detail FROM polling p
                 LEFT JOIN messages m ON m.chat_id = p.chat_id AND m.msg_id = p.msg_id
                 WHERE p.chat_id = ?1 AND p.msg_id = ?2 LIMIT 1",
                params![chat_id, msg_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(baris.map(|(creator, secret, detail)| {
            let opsi = detail
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect();
            (creator, secret, opsi)
        }))
    }

    /// Menyimpan suara seseorang pada polling; suara yang lebih lama dari
    /// yang tersimpan diabaikan. Pilihan kosong berarti suaranya dicabut.
    /// `true` bila berubah.
    pub fn set_suara(
        &self,
        chat_id: &str,
        poll_id: &str,
        voter: &str,
        pilihan: &[String],
        ts: i64,
    ) -> StoreResult<bool> {
        let n = self.conn.execute(
            "INSERT INTO suara(chat_id, poll_id, voter, pilihan, ts) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(chat_id, poll_id, voter) DO UPDATE
             SET pilihan = excluded.pilihan, ts = excluded.ts
             WHERE excluded.ts >= suara.ts AND suara.pilihan <> excluded.pilihan",
            params![chat_id, poll_id, voter, pilihan.join("\n"), ts],
        )?;
        Ok(n > 0)
    }

    fn lampirkan_reaksi(&self, chat_id: &str, pesan: &mut [ChatMessage]) -> StoreResult<()> {
        let mut stmt = self.conn.prepare(
            "SELECT msg_id, emoji, reactor FROM reactions WHERE chat_id = ?1 ORDER BY ts",
        )?;
        let mut reaksi: std::collections::HashMap<String, Vec<(String, String)>> =
            std::collections::HashMap::new();
        for baris in stmt.query_map(params![chat_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (msg_id, emoji, reactor) = baris?;
            reaksi.entry(msg_id).or_default().push((emoji, reactor));
        }
        for m in pesan {
            if let Some(r) = reaksi.remove(&m.id) {
                m.reaksi = r;
            }
        }
        Ok(())
    }

    /// Pesan di sebuah chat yang teks, keterangan, atau nama berkasnya memuat
    /// `kata` (tanpa membedakan huruf besar/kecil), terbaru dulu.
    pub fn cari_pesan(
        &self,
        chat_id: &str,
        kata: &str,
        batas: usize,
    ) -> StoreResult<Vec<ChatMessage>> {
        let kata = kata.trim();
        if kata.is_empty() {
            return Ok(Vec::new());
        }
        let pola = format!("%{}%", escape_like(kata));
        let sql = format!(
            "SELECT {KOLOM_PESAN} FROM messages
             WHERE chat_id = ?1 AND (flags & ?2) = 0
               AND (body LIKE ?3 ESCAPE '\\' OR media_name LIKE ?3 ESCAPE '\\')
             ORDER BY ts DESC, rowid DESC LIMIT ?4"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(
            params![chat_id, FLAG_DIHAPUS, pola, batas as i64],
            baris_pesan,
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Pesan berbintang di sebuah chat (atau semua chat), terbaru dulu.
    pub fn pesan_berbintang(&self, chat_id: Option<&str>) -> StoreResult<Vec<ChatMessage>> {
        let sql = format!(
            "SELECT {KOLOM_PESAN} FROM messages
             WHERE (flags & ?1) <> 0 AND (flags & ?2) = 0 AND (?3 IS NULL OR chat_id = ?3)
             ORDER BY ts DESC, rowid DESC LIMIT 500"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![FLAG_BINTANG, FLAG_DIHAPUS, chat_id], baris_pesan)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Lampiran foto, video, dan dokumen di sebuah chat (terbaru dulu, paling
    /// banyak `batas`), beserta jumlah seluruhnya.
    pub fn pesan_media(
        &self,
        chat_id: &str,
        batas: usize,
    ) -> StoreResult<(Vec<ChatMessage>, usize)> {
        let jenis = format!(
            "({}, {}, {})",
            JenisMedia::Gambar.code(),
            JenisMedia::Video.code(),
            JenisMedia::Dokumen.code()
        );
        let total: i64 = self.conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM messages WHERE chat_id = ?1 AND (flags & ?2) = 0
                 AND media_kind IN {jenis}"
            ),
            params![chat_id, FLAG_DIHAPUS],
            |r| r.get(0),
        )?;
        let sql = format!(
            "SELECT {KOLOM_PESAN} FROM messages
             WHERE chat_id = ?1 AND (flags & ?2) = 0 AND media_kind IN {jenis}
             ORDER BY ts DESC, rowid DESC LIMIT ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![chat_id, FLAG_DIHAPUS, batas as i64], baris_pesan)?;
        Ok((rows.collect::<Result<Vec<_>, _>>()?, total.max(0) as usize))
    }

    /// Jumlah pesan sebuah chat yang sama atau lebih baru dari `ts`: berapa
    /// pesan yang perlu dimuat supaya pesan pada waktu itu ikut tampil.
    pub fn jumlah_sejak(&self, chat_id: &str, ts: i64) -> StoreResult<usize> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat_id = ?1 AND ts >= ?2",
            params![chat_id, ts],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as usize)
    }

    /// Mengosongkan chat: pesan (sampai `sampai_ts` bila ada) dan reaksinya
    /// dihapus, chatnya tetap di daftar. Pesan berbintang disimpan bila
    /// `simpan_bintang`. Hasilnya jumlah pesan yang dihapus.
    pub fn kosongkan_chat(
        &mut self,
        chat_id: &str,
        sampai_ts: Option<i64>,
        simpan_bintang: bool,
    ) -> StoreResult<usize> {
        let tx = self.conn.transaction()?;
        let bintang = if simpan_bintang { FLAG_BINTANG } else { 0 };
        tx.execute(
            "DELETE FROM reactions WHERE chat_id = ?1 AND msg_id IN (
                 SELECT msg_id FROM messages WHERE chat_id = ?1
                 AND (?2 IS NULL OR ts <= ?2) AND (flags & ?3) = 0)",
            params![chat_id, sampai_ts, bintang],
        )?;
        let n = tx.execute(
            "DELETE FROM messages WHERE chat_id = ?1 AND (?2 IS NULL OR ts <= ?2)
             AND (flags & ?3) = 0",
            params![chat_id, sampai_ts, bintang],
        )?;
        refresh_preview(&tx, chat_id)?;
        tx.commit()?;
        Ok(n)
    }

    /// Menghapus chat beserta pesannya (sampai `sampai_ts` bila ada). Bila
    /// tidak ada pesan tersisa, chat hilang dari daftar. `true` bila berubah.
    pub fn hapus_chat(&mut self, chat_id: &str, sampai_ts: Option<i64>) -> StoreResult<bool> {
        let n = self.kosongkan_chat(chat_id, sampai_ts, false)?;
        let sisa: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat_id = ?1",
            params![chat_id],
            |r| r.get(0),
        )?;
        let mut berubah = n > 0;
        if sisa == 0 {
            berubah |= self
                .conn
                .execute("DELETE FROM chats WHERE id = ?1", params![chat_id])?
                > 0;
        }
        Ok(berubah)
    }

    /// Mengganti daftar anggota sebuah grup.
    pub fn set_anggota(&mut self, group_id: &str, anggota: &[AnggotaGrup]) -> StoreResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM anggota WHERE group_id = ?1", params![group_id])?;
        for a in anggota {
            tx.execute(
                "INSERT OR REPLACE INTO anggota(group_id, jid, peran) VALUES (?1, ?2, ?3)",
                params![group_id, a.jid, a.peran as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Anggota sebuah grup yang terakhir diketahui.
    pub fn anggota(&self, group_id: &str) -> StoreResult<Vec<AnggotaGrup>> {
        let mut stmt = self
            .conn
            .prepare("SELECT jid, peran FROM anggota WHERE group_id = ?1")?;
        let rows = stmt.query_map(params![group_id], |r| {
            Ok(AnggotaGrup {
                jid: r.get(0)?,
                peran: PeranAnggota::from_code(r.get(1)?),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Menyimpan reaksi seseorang pada sebuah pesan; emoji kosong berarti
    /// reaksinya dicabut. Reaksi yang lebih lama dari yang tersimpan diabaikan.
    /// `true` bila ada yang berubah.
    pub fn set_reaksi(
        &self,
        chat_id: &str,
        msg_id: &str,
        reactor: &str,
        emoji: &str,
        ts: i64,
    ) -> StoreResult<bool> {
        let n = if emoji.is_empty() {
            self.conn.execute(
                "DELETE FROM reactions WHERE chat_id = ?1 AND msg_id = ?2 AND reactor = ?3
                 AND ts <= ?4",
                params![chat_id, msg_id, reactor, ts],
            )?
        } else {
            self.conn.execute(
                "INSERT INTO reactions(chat_id, msg_id, reactor, emoji, ts)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(chat_id, msg_id, reactor) DO UPDATE
                 SET emoji = excluded.emoji, ts = excluded.ts
                 WHERE excluded.ts >= reactions.ts AND reactions.emoji <> excluded.emoji",
                params![chat_id, msg_id, reactor, emoji, ts],
            )?
        };
        Ok(n > 0)
    }

    /// Pesan tertua (atau terbaru) sebuah chat sebagai jangkar permintaan
    /// riwayat ke ponsel: (id, dari saya, detik).
    pub fn pesan_jangkar(
        &self,
        chat_id: &str,
        terbaru: bool,
    ) -> StoreResult<Option<(String, bool, i64)>> {
        let sql = if terbaru {
            "SELECT msg_id, from_me, ts FROM messages WHERE chat_id = ?1
             ORDER BY ts DESC, rowid DESC LIMIT 1"
        } else {
            "SELECT msg_id, from_me, ts FROM messages WHERE chat_id = ?1
             ORDER BY ts ASC, rowid ASC LIMIT 1"
        };
        Ok(self
            .conn
            .query_row(sql, params![chat_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?)
    }

    /// Mencatat atau memperbarui panggilan. Status hanya naik (mis. dari
    /// "masuk" ke "tak terjawab"), tidak pernah turun. `true` bila berubah.
    pub fn catat_panggilan(&self, c: &CatatanPanggilan) -> StoreResult<bool> {
        let n = self.conn.execute(
            "INSERT INTO panggilan(call_id, peer, ts, video, status) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(call_id) DO UPDATE SET status = excluded.status
             WHERE excluded.status > panggilan.status",
            params![c.call_id, c.peer, c.ts, c.video, c.status as i64],
        )?;
        Ok(n > 0)
    }

    pub fn load_panggilan(&self, batas: usize) -> StoreResult<Vec<CatatanPanggilan>> {
        let mut stmt = self.conn.prepare(
            "SELECT call_id, peer, ts, video, status FROM panggilan ORDER BY ts DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![batas as i64], |r| {
            Ok(CatatanPanggilan {
                call_id: r.get(0)?,
                peer: r.get(1)?,
                ts: r.get(2)?,
                video: r.get(3)?,
                status: StatusPanggilan::from_code(r.get(4)?),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Mencatat kedudukan sebuah grup: komunitas, anak komunitas, atau biasa.
    pub fn set_hierarki(
        &self,
        group_id: &str,
        parent: Option<&str>,
        komunitas: bool,
    ) -> StoreResult<()> {
        self.conn.execute(
            "INSERT INTO hierarki(group_id, parent, komunitas) VALUES (?1, ?2, ?3)
             ON CONFLICT(group_id) DO UPDATE SET parent = excluded.parent,
                 komunitas = excluded.komunitas",
            params![group_id, parent, komunitas],
        )?;
        Ok(())
    }

    /// Apakah JID grup ini induk sebuah komunitas.
    pub fn adalah_komunitas(&self, group_id: &str) -> StoreResult<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT komunitas FROM hierarki WHERE group_id = ?1",
                params![group_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    /// Komunitas beserta grup-grupnya: (komunitas, [grup]).
    pub fn load_komunitas(&self) -> StoreResult<Vec<(String, Vec<String>)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT group_id FROM hierarki WHERE komunitas = 1 ORDER BY group_id")?;
        let induk: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut stmt = self
            .conn
            .prepare("SELECT group_id FROM hierarki WHERE parent = ?1 ORDER BY group_id")?;
        let mut out = Vec::new();
        for k in induk {
            let anak: Vec<String> = stmt
                .query_map(params![k], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            out.push((k, anak));
        }
        Ok(out)
    }

    /// Menyimpan pesan lampiran asli setelah berkas terkirim (untuk dibuka dan
    /// diteruskan nanti).
    pub fn set_media_proto(&self, chat_id: &str, msg_id: &str, proto: &[u8]) -> StoreResult<()> {
        self.conn.execute(
            "UPDATE messages SET media_proto = ?3 WHERE chat_id = ?1 AND msg_id = ?2",
            params![chat_id, msg_id, proto],
        )?;
        Ok(())
    }

    /// ID pembaruan status yang sudah dilihat.
    pub fn status_dilihat(&self) -> StoreResult<std::collections::HashSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT msg_id FROM messages WHERE chat_id = 'status@broadcast' AND is_read = 1",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Menandai satu pembaruan status sudah dilihat.
    pub fn tandai_status_dilihat(&self, msg_id: &str) -> StoreResult<()> {
        self.conn.execute(
            "UPDATE messages SET is_read = 1 WHERE chat_id = 'status@broadcast' AND msg_id = ?1",
            params![msg_id],
        )?;
        Ok(())
    }

    /// Menandai/mencabut bintang sebuah pesan. `true` bila berubah.
    pub fn set_bintang(&self, chat_id: &str, msg_id: &str, ya: bool) -> StoreResult<bool> {
        let n = self.conn.execute(
            "UPDATE messages SET flags = CASE WHEN ?3 THEN flags | ?4 ELSE flags & ~?4 END
             WHERE chat_id = ?1 AND msg_id = ?2 AND ((flags & ?4) <> 0) <> ?3",
            params![chat_id, msg_id, ya, FLAG_BINTANG],
        )?;
        Ok(n > 0)
    }

    /// Isi pesan untuk diteruskan: teksnya, dan pesan lampiran asli bila ada.
    pub fn isi_untuk_diteruskan(
        &self,
        chat_id: &str,
        msg_id: &str,
    ) -> StoreResult<Option<(String, Option<Vec<u8>>)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT body, media_proto FROM messages
                 WHERE chat_id = ?1 AND msg_id = ?2 AND (flags & ?3) = 0 LIMIT 1",
                params![chat_id, msg_id, FLAG_DIHAPUS],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// Menyalin pesan sebagai pesan keluar yang diteruskan ke chat lain
    /// (dengan ID baru dari server), lengkap dengan lampirannya.
    pub fn salin_terusan(
        &mut self,
        dari_chat: &str,
        msg_id: &str,
        ke_chat: &str,
        id_baru: &str,
        ts: i64,
    ) -> StoreResult<bool> {
        let Some(kind) = ChatKind::from_jid(ke_chat) else {
            return Ok(false);
        };
        let tx = self.conn.transaction()?;
        let n = tx.execute(
            "INSERT OR IGNORE INTO messages
                (chat_id, msg_id, sender, sender_name, from_me, body, ts, status, is_read,
                 quote_sender, quote_text, flags,
                 media_kind, media_thumb, media_w, media_h, media_secs, media_name,
                 media_size, media_detail, media_anim, media_proto)
             SELECT ?3, ?4, ?5, NULL, 1, body, ?6, ?7, 1, NULL, NULL, ?8,
                    media_kind, media_thumb, media_w, media_h, media_secs, media_name,
                    media_size, media_detail, media_anim, media_proto
             FROM messages WHERE chat_id = ?1 AND msg_id = ?2 LIMIT 1",
            params![
                dari_chat,
                msg_id,
                ke_chat,
                id_baru,
                SENDER_SAYA,
                ts,
                MessageStatus::Terkirim.code(),
                FLAG_DITERUSKAN
            ],
        )?;
        if n > 0 {
            tx.execute(
                "INSERT INTO chats(id, kind, last_ts, preview) VALUES (?1, ?2, ?3, '')
                 ON CONFLICT(id) DO UPDATE SET last_ts = MAX(chats.last_ts, excluded.last_ts)",
                params![ke_chat, kind.code(), ts],
            )?;
            refresh_preview(&tx, ke_chat)?;
        }
        tx.commit()?;
        Ok(n > 0)
    }

    /// Menghapus satu pesan dari riwayat lokal (hapus untuk saya).
    pub fn hapus_pesan(&mut self, chat_id: &str, msg_id: &str) -> StoreResult<bool> {
        let tx = self.conn.transaction()?;
        let n = tx.execute(
            "DELETE FROM messages WHERE chat_id = ?1 AND msg_id = ?2",
            params![chat_id, msg_id],
        )?;
        tx.execute(
            "DELETE FROM reactions WHERE chat_id = ?1 AND msg_id = ?2",
            params![chat_id, msg_id],
        )?;
        if n > 0 {
            refresh_preview(&tx, chat_id)?;
        }
        tx.commit()?;
        Ok(n > 0)
    }

    /// Pesan lampiran asli (protobuf) untuk diunduh, beserta jenisnya.
    pub fn media_proto(
        &self,
        chat_id: &str,
        msg_id: &str,
    ) -> StoreResult<Option<(JenisMedia, Vec<u8>)>> {
        let baris: Option<(Option<i64>, Option<Vec<u8>>)> = self
            .conn
            .query_row(
                "SELECT media_kind, media_proto FROM messages
                 WHERE chat_id = ?1 AND msg_id = ?2 AND media_proto IS NOT NULL LIMIT 1",
                params![chat_id, msg_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(baris.and_then(|(kind, proto)| Some((JenisMedia::from_code(kind?)?, proto?))))
    }

    /// Menerapkan satu perubahan pengaturan chat. Chat yang belum ada
    /// dibuat dulu (mis. arsip dari ponsel untuk chat tanpa pesan lokal).
    /// `sekarang` dipakai sebagai waktu sematan. `true` bila ada yang berubah.
    pub fn atur_chat(&mut self, chat_id: &str, aksi: AksiChat, sekarang: i64) -> StoreResult<bool> {
        let Some(kind) = ChatKind::from_jid(chat_id) else {
            return Ok(false);
        };
        self.ensure_chat(chat_id, kind)?;
        let n = match aksi {
            AksiChat::Arsipkan(ya) => self.conn.execute(
                "UPDATE chats SET archived = ?2 WHERE id = ?1 AND archived <> ?2",
                params![chat_id, ya],
            )?,
            AksiChat::Sematkan(ya) => self.conn.execute(
                "UPDATE chats SET pinned = ?2 WHERE id = ?1 AND (pinned > 0) <> ?3",
                params![chat_id, if ya { sekarang.max(1) } else { 0 }, ya],
            )?,
            AksiChat::Bisukan(sampai) => self.conn.execute(
                "UPDATE chats SET muted_until = ?2 WHERE id = ?1 AND muted_until <> ?2",
                params![chat_id, sampai.unwrap_or(0)],
            )?,
            AksiChat::TandaiDibaca(true) => {
                let a = self.mark_read(chat_id)?;
                let b = self.conn.execute(
                    "UPDATE chats SET marked_unread = 0 WHERE id = ?1 AND marked_unread <> 0",
                    params![chat_id],
                )?;
                a + b
            }
            AksiChat::TandaiDibaca(false) => self.conn.execute(
                "UPDATE chats SET marked_unread = 1 WHERE id = ?1 AND marked_unread = 0",
                params![chat_id],
            )?,
        };
        Ok(n > 0)
    }

    /// Pesan masuk yang belum dibaca di sebuah chat: (pengirim, id), untuk
    /// dikirimi tanda "dibaca" (centang biru) ke pengirimnya.
    pub fn belum_dibaca(&self, chat_id: &str) -> StoreResult<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT sender, msg_id FROM messages
             WHERE chat_id = ?1 AND is_read = 0 AND from_me = 0
             ORDER BY ts LIMIT 500",
        )?;
        let rows = stmt.query_map(params![chat_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// ID chat yang dipakai di sini untuk sebuah JID dari server: dirinya
    /// sendiri, atau nomor telepon bila JID itu LID yang sudah dipetakan.
    pub fn chat_kanonik(&self, jid: &str) -> StoreResult<String> {
        if jid.ends_with("@lid") {
            let pn: Option<String> = self
                .conn
                .query_row("SELECT pn FROM aliases WHERE lid = ?1", params![jid], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(pn) = pn {
                return Ok(pn);
            }
        }
        Ok(jid.to_owned())
    }

    /// Menandai semua pesan masuk sebuah chat sebagai sudah dibaca.
    pub fn mark_read(&self, chat_id: &str) -> StoreResult<usize> {
        Ok(self.conn.execute(
            "UPDATE messages SET is_read = 1 WHERE chat_id = ?1 AND is_read = 0",
            params![chat_id],
        )?)
    }

    /// Menyimpan nama sesuai aturan prioritas. `true` bila tersimpan/berubah.
    pub fn offer_name(&self, jid: &str, name: &str, source: NameSource) -> StoreResult<bool> {
        let name = name.trim();
        if jid.is_empty() {
            return Ok(false);
        }
        let lama: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT name, rank FROM names WHERE jid = ?1",
                params![jid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let lama_ref = lama
            .as_ref()
            .map(|(n, rank)| (n.as_str(), NameSource::from_code(*rank)));
        if !should_replace_name(lama_ref, name, source) {
            return Ok(false);
        }
        self.conn.execute(
            "INSERT INTO names(jid, name, rank) VALUES (?1, ?2, ?3)
             ON CONFLICT(jid) DO UPDATE SET name = excluded.name, rank = excluded.rank",
            params![jid, name, source.code()],
        )?;
        Ok(true)
    }

    /// Menyimpan pemetaan LID → nomor. `true` bila baru atau berubah.
    pub fn offer_alias(&self, lid: &str, pn: &str) -> StoreResult<bool> {
        if !crate::model::alias_sah(lid, pn) {
            return Ok(false);
        }
        let n = self.conn.execute(
            "INSERT INTO aliases(lid, pn) VALUES (?1, ?2)
             ON CONFLICT(lid) DO UPDATE SET pn = excluded.pn WHERE pn <> excluded.pn",
            params![lid, pn],
        )?;
        Ok(n > 0)
    }

    /// Semua JID ber-LID (pengirim grup atau chat pribadi) yang belum punya
    /// pemetaan nomor.
    pub fn lid_tanpa_alias(&self) -> StoreResult<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT jid FROM (
                 SELECT sender AS jid FROM messages
                 UNION SELECT id FROM chats
                 UNION SELECT quote_sender FROM messages WHERE quote_sender IS NOT NULL
             )
             WHERE jid LIKE '%@lid' AND jid NOT IN (SELECT lid FROM aliases)",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn load_names(&self) -> StoreResult<NameBook> {
        let mut stmt = self.conn.prepare("SELECT jid, name, rank FROM names")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                NameSource::from_code(r.get(2)?),
            ))
        })?;
        let mut book = NameBook::new();
        for row in rows {
            let (jid, name, source) = row?;
            book.offer(&jid, &name, source);
        }
        drop(stmt);
        let mut stmt = self.conn.prepare("SELECT lid, pn FROM aliases")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (lid, pn) = row?;
            book.set_alias(&lid, &pn);
        }
        Ok(book)
    }

    pub fn message_count(&self) -> StoreResult<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?)
    }

    /// Menghapus seluruh riwayat lokal (dipakai saat logout) dan memadatkan
    /// berkas supaya isi lamanya tidak tersisa di disk.
    pub fn clear_all(&mut self) -> StoreResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM messages; DELETE FROM chats; DELETE FROM names; DELETE FROM aliases;
             DELETE FROM reactions; DELETE FROM panggilan; DELETE FROM hierarki;
             DELETE FROM anggota; DELETE FROM polling; DELETE FROM suara;",
        )?;
        tx.commit()?;
        self.conn.execute_batch("VACUUM;")?;
        // Hasil PRAGMA ini berupa baris, jadi jangan lewat execute_batch yang ketat.
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        Ok(())
    }
}

/// Kolom pesan yang dibaca [`baris_pesan`], dalam urutan itu.
const KOLOM_PESAN: &str = "msg_id, sender, sender_name, from_me, body, ts, status,
    quote_sender, quote_text, flags,
    media_kind, media_thumb, media_w, media_h, media_secs, media_name,
    media_size, media_detail, media_anim, chat_id";

fn baris_pesan(r: &rusqlite::Row<'_>) -> rusqlite::Result<ChatMessage> {
    let flags: i64 = r.get(9)?;
    Ok(ChatMessage {
        id: r.get(0)?,
        chat_id: r.get(19)?,
        sender: r.get(1)?,
        sender_name: r.get(2)?,
        from_me: r.get(3)?,
        text: r.get(4)?,
        timestamp: r.get(5)?,
        status: MessageStatus::from_code(r.get(6)?),
        quote: match (
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
        ) {
            (Some(sender), Some(text)) => Some(Quote { sender, text }),
            _ => None,
        },
        forwarded: flags & FLAG_DITERUSKAN != 0,
        starred: flags & FLAG_BINTANG != 0,
        edited: flags & FLAG_DIEDIT != 0,
        deleted: flags & FLAG_DIHAPUS != 0,
        media: match r.get::<_, Option<i64>>(10)?.and_then(JenisMedia::from_code) {
            Some(jenis) => Some(Box::new(InfoMedia {
                jenis,
                thumb: r.get(11)?,
                lebar: r.get(12)?,
                tinggi: r.get(13)?,
                detik: r.get(14)?,
                nama: r.get(15)?,
                ukuran: r.get::<_, i64>(16)?.max(0) as u64,
                detail: r.get(17)?,
                animasi: r.get(18)?,
            })),
            None => None,
        },
        reaksi: Vec::new(),
        suara: Vec::new(),
    })
}

/// Meloloskan `%`, `_`, dan `\` untuk pola `LIKE ... ESCAPE '\'`.
fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Menghitung ulang pratinjau chat dari pesan terakhirnya (setelah pesan
/// dihapus atau diedit).
fn refresh_preview(tx: &rusqlite::Transaction<'_>, chat_id: &str) -> rusqlite::Result<()> {
    let terakhir: Option<ChatMessage> = tx
        .query_row(
            "SELECT body, from_me, flags, media_kind, media_name, media_secs
             FROM messages WHERE chat_id = ?1
             ORDER BY ts DESC, rowid DESC LIMIT 1",
            params![chat_id],
            |r| {
                let flags: i64 = r.get(2)?;
                let media = r
                    .get::<_, Option<i64>>(3)?
                    .and_then(JenisMedia::from_code)
                    .map(|jenis| -> rusqlite::Result<Box<InfoMedia>> {
                        Ok(Box::new(InfoMedia {
                            jenis,
                            nama: r.get(4)?,
                            detik: r.get(5)?,
                            ..Default::default()
                        }))
                    })
                    .transpose()?;
                Ok(ChatMessage {
                    text: r.get(0)?,
                    from_me: r.get(1)?,
                    deleted: flags & FLAG_DIHAPUS != 0,
                    media,
                    ..Default::default()
                })
            },
        )
        .optional()?;
    // Tanpa pesan tersisa (semua dihapus untuk saya), pratinjau dikosongkan.
    let pratinjau = terakhir.map(|p| p.preview()).unwrap_or_default();
    tx.execute(
        "UPDATE chats SET preview = ?2 WHERE id = ?1",
        params![chat_id, pratinjau],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AksiChat, STATUS_JID};
    use crate::testutil::TempDir;

    fn pesan(chat: &str, id: &str, ts: i64, text: &str, dari_saya: bool) -> NewMessage {
        NewMessage {
            message: ChatMessage {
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
            },
            kind: ChatKind::from_jid(chat).unwrap(),
            read: dari_saya,
            media_proto: None,
        }
    }

    const BUDI: &str = "62811@s.whatsapp.net";
    const GRUP: &str = "1203@g.us";

    #[test]
    fn cari_pesan_tanpa_beda_huruf_dan_meloloskan_wildcard() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "Rapat jam 9", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "b", 20, "diskon 50% hari ini", true))
            .unwrap();
        s.insert_message(&pesan(BUDI, "c", 30, "rapat dipindah", false))
            .unwrap();
        s.insert_message(&pesan(GRUP, "d", 40, "rapat grup", false))
            .unwrap();
        let hasil = s.cari_pesan(BUDI, "RAPAT", 10).unwrap();
        let id: Vec<_> = hasil.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(id, ["c", "a"], "terbaru dulu, hanya chat itu");
        assert_eq!(hasil[0].chat_id, BUDI);
        let persen = s.cari_pesan(BUDI, "50%", 10).unwrap();
        assert_eq!(persen.len(), 1);
        assert!(s.cari_pesan(BUDI, "%", 10).unwrap().len() == 1);
        assert!(s.cari_pesan(BUDI, "  ", 10).unwrap().is_empty());
    }

    #[test]
    fn berbintang_media_dan_jumlah_sejak() {
        let mut s = Store::open_in_memory().unwrap();
        for i in 0..5 {
            let mut p = pesan(BUDI, &format!("m{i}"), i * 10, &format!("t{i}"), false);
            if i % 2 == 0 {
                p.message.media = Some(Box::new(InfoMedia {
                    jenis: if i == 4 {
                        JenisMedia::Stiker
                    } else {
                        JenisMedia::Gambar
                    },
                    ..Default::default()
                }));
            }
            s.insert_message(&p).unwrap();
        }
        assert!(s.set_bintang(BUDI, "m1", true).unwrap());
        assert!(s.set_bintang(BUDI, "m3", true).unwrap());
        let bintang = s.pesan_berbintang(Some(BUDI)).unwrap();
        let id: Vec<_> = bintang.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(id, ["m3", "m1"]);
        assert!(s.pesan_berbintang(Some(GRUP)).unwrap().is_empty());
        assert_eq!(s.pesan_berbintang(None).unwrap().len(), 2);
        let (media, total) = s.pesan_media(BUDI, 1).unwrap();
        assert_eq!(total, 2, "stiker tidak dihitung");
        assert_eq!(media[0].id, "m2");
        assert_eq!(s.jumlah_sejak(BUDI, 20).unwrap(), 3);
    }

    #[test]
    fn kosongkan_dan_hapus_chat() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "satu", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "b", 20, "dua", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "c", 30, "tiga", true))
            .unwrap();
        s.set_bintang(BUDI, "a", true).unwrap();
        s.set_reaksi(BUDI, "b", "x@s.whatsapp.net", "👍", 21)
            .unwrap();
        // Sampai ts 20, pesan berbintang disimpan.
        assert_eq!(s.kosongkan_chat(BUDI, Some(20), true).unwrap(), 1);
        let sisa: Vec<_> = s
            .load_messages(BUDI, 10)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(sisa, ["a", "c"]);
        assert_eq!(s.load_chats().unwrap()[0].preview, "tiga");
        // Kosongkan semuanya: chat tetap ada, pratinjau kosong.
        assert_eq!(s.kosongkan_chat(BUDI, None, false).unwrap(), 2);
        let chats = s.load_chats().unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].preview, "");
        // Hapus chat: hilang dari daftar.
        assert!(s.hapus_chat(BUDI, None).unwrap());
        assert!(s.load_chats().unwrap().is_empty());
    }

    #[test]
    fn polling_rahasia_dan_suara_terakhir_menang() {
        let mut s = Store::open_in_memory().unwrap();
        let mut p = pesan(GRUP, "p1", 10, "", false);
        p.message.sender = "62822@s.whatsapp.net".into();
        p.message.media = Some(Box::new(InfoMedia {
            jenis: JenisMedia::Polling,
            nama: Some("Makan di mana?".into()),
            detail: Some("Bakso\nSoto\nNasi Padang".into()),
            detik: 1,
            ..Default::default()
        }));
        s.insert_message(&p).unwrap();
        s.set_polling(GRUP, "p1", "62822@s.whatsapp.net", &[7u8; 32])
            .unwrap();
        let (creator, secret, opsi) = s.polling(GRUP, "p1").unwrap().unwrap();
        assert_eq!(creator, "62822@s.whatsapp.net");
        assert_eq!(secret, vec![7u8; 32]);
        assert_eq!(opsi, ["Bakso", "Soto", "Nasi Padang"]);
        assert!(s.polling(GRUP, "lain").unwrap().is_none());

        let v = |x: &str| vec![x.to_owned()];
        assert!(s.set_suara(GRUP, "p1", "a@lid", &v("Soto"), 20).unwrap());
        assert!(s.set_suara(GRUP, "p1", "me", &v("Bakso"), 21).unwrap());
        // Suara lama tidak menimpa yang baru.
        assert!(!s.set_suara(GRUP, "p1", "a@lid", &v("Bakso"), 15).unwrap());
        assert!(
            s.set_suara(GRUP, "p1", "a@lid", &v("Nasi Padang"), 30)
                .unwrap()
        );
        let m = s.load_messages(GRUP, 10).unwrap().remove(0);
        assert_eq!(m.suara.len(), 2);
        let opsi: Vec<&str> = ["Bakso", "Soto", "Nasi Padang"].to_vec();
        let (jumlah, milik, pemilih) = crate::model::hasil_polling(&opsi, &m.suara);
        assert_eq!(jumlah, [1, 0, 1]);
        assert_eq!(milik, ["Bakso"]);
        assert_eq!(pemilih, 2);
    }

    #[test]
    fn anggota_grup_diganti_seluruhnya() {
        let mut s = Store::open_in_memory().unwrap();
        let a = |jid: &str, peran| AnggotaGrup {
            jid: jid.into(),
            peran,
        };
        s.set_anggota(
            GRUP,
            &[
                a("1@lid", PeranAnggota::Admin),
                a("2@lid", PeranAnggota::Anggota),
            ],
        )
        .unwrap();
        s.set_anggota(GRUP, &[a("3@lid", PeranAnggota::Pembuat)])
            .unwrap();
        assert_eq!(
            s.anggota(GRUP).unwrap(),
            [a("3@lid", PeranAnggota::Pembuat)]
        );
        s.clear_all().unwrap();
        assert!(s.anggota(GRUP).unwrap().is_empty());
    }

    #[test]
    fn menyimpan_dan_memuat_pesan_berurutan() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "b", 20, "kedua", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "pertama", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "c", 30, "ketiga", true))
            .unwrap();
        let pesan_chat = s.load_messages(BUDI, 100).unwrap();
        let teks: Vec<_> = pesan_chat.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(teks, ["pertama", "kedua", "ketiga"]);
    }

    #[test]
    fn batas_memuat_mengambil_pesan_terakhir() {
        let mut s = Store::open_in_memory().unwrap();
        for i in 0..10 {
            s.insert_message(&pesan(BUDI, &format!("m{i}"), i, &format!("t{i}"), false))
                .unwrap();
        }
        let hasil = s.load_messages(BUDI, 3).unwrap();
        let teks: Vec<_> = hasil.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(teks, ["t7", "t8", "t9"]);
    }

    #[test]
    fn penyimpanan_idempoten() {
        let mut s = Store::open_in_memory().unwrap();
        let item = pesan(BUDI, "a", 10, "halo", false);
        assert!(s.insert_message(&item).unwrap());
        assert!(!s.insert_message(&item).unwrap());
        assert_eq!(s.message_count().unwrap(), 1);
        assert_eq!(s.load_chats().unwrap().len(), 1);
    }

    #[test]
    fn id_sama_dari_pengirim_berbeda_di_grup_keduanya_tersimpan() {
        let mut s = Store::open_in_memory().unwrap();
        let mut a = pesan(GRUP, "x", 10, "dari A", false);
        a.message.sender = "62811@s.whatsapp.net".into();
        let mut b = pesan(GRUP, "x", 11, "dari B", false);
        b.message.sender = "62822@s.whatsapp.net".into();
        assert_eq!(s.insert_batch(&[a, b]).unwrap(), vec![true, true]);
        assert_eq!(s.message_count().unwrap(), 2);
    }

    #[test]
    fn hasil_batch_menandai_mana_yang_baru() {
        let mut s = Store::open_in_memory().unwrap();
        let a = pesan(BUDI, "a", 10, "satu", false);
        s.insert_message(&a).unwrap();
        let b = pesan(BUDI, "b", 11, "dua", false);
        assert_eq!(s.insert_batch(&[a, b]).unwrap(), vec![false, true]);
    }

    #[test]
    fn pratinjau_mengikuti_pesan_terbaru_bukan_urutan_masuk() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "b", 50, "baru", false))
            .unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "lama", false))
            .unwrap();
        let chat = &s.load_chats().unwrap()[0];
        assert_eq!(chat.preview, "baru");
        assert_eq!(chat.last_timestamp, 50);
    }

    #[test]
    fn pratinjau_pesan_sendiri_menyimpan_isi_dan_penanda_terakhir() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "halo", true))
            .unwrap();
        let chat = &s.load_chats().unwrap()[0];
        assert_eq!(chat.preview, "halo");
        assert!(chat.last_from_me);
        assert_eq!(chat.last_id, "a");
        assert_eq!(chat.last_status, MessageStatus::Terkirim);
    }

    #[test]
    fn kutipan_diteruskan_dan_penanda_tersimpan_dan_terbaca_lagi() {
        let mut s = Store::open_in_memory().unwrap();
        let mut item = pesan(BUDI, "a", 10, "setuju", false);
        item.message.quote = Some(Quote {
            sender: "me".into(),
            text: "Besok jadi?".into(),
        });
        item.message.forwarded = true;
        s.insert_message(&item).unwrap();
        let muat = &s.load_messages(BUDI, 10).unwrap()[0];
        assert_eq!(
            muat.quote,
            Some(Quote {
                sender: "me".into(),
                text: "Besok jadi?".into()
            })
        );
        assert!(muat.forwarded && !muat.edited && !muat.deleted);
    }

    #[test]
    fn centang_naik_bertahap_dan_tidak_pernah_turun() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "halo", true))
            .unwrap();
        let status = |s: &Store| s.load_messages(BUDI, 5).unwrap()[0].status;
        assert_eq!(
            s.advance_status("a", MessageStatus::Sampai).unwrap(),
            vec![BUDI.to_owned()]
        );
        assert_eq!(status(&s), MessageStatus::Sampai);
        assert_eq!(
            s.advance_status("a", MessageStatus::Dibaca).unwrap().len(),
            1
        );
        assert_eq!(status(&s), MessageStatus::Dibaca);
        // Tanda terima "sampai" yang datang terlambat tidak menurunkan.
        assert!(
            s.advance_status("a", MessageStatus::Sampai)
                .unwrap()
                .is_empty()
        );
        assert_eq!(status(&s), MessageStatus::Dibaca);
        // ID yang tidak dikenal atau pesan masuk tidak berubah.
        assert!(
            s.advance_status("tidak-ada", MessageStatus::Dibaca)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn centang_tidak_menyentuh_pesan_gagal_atau_masuk() {
        let mut s = Store::open_in_memory().unwrap();
        let mut gagal = pesan(BUDI, "g", 10, "x", true);
        gagal.message.status = MessageStatus::Gagal;
        s.insert_message(&gagal).unwrap();
        s.insert_message(&pesan(BUDI, "m", 11, "masuk", false))
            .unwrap();
        assert!(
            s.advance_status("g", MessageStatus::Dibaca)
                .unwrap()
                .is_empty()
        );
        assert!(
            s.advance_status("m", MessageStatus::Dibaca)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn pesan_dihapus_dikosongkan_dan_pratinjau_diperbarui() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "rahasia", false))
            .unwrap();
        assert_eq!(s.mark_deleted("a", false).unwrap(), vec![BUDI.to_owned()]);
        let muat = &s.load_messages(BUDI, 5).unwrap()[0];
        assert!(muat.deleted);
        assert_eq!(muat.text, "");
        assert_eq!(
            s.load_chats().unwrap()[0].preview,
            "Pesan ini telah dihapus"
        );
        // Idempoten, dan pesan milik pihak lain (from_me berbeda) tidak tersentuh.
        assert_eq!(s.mark_deleted("a", false).unwrap().len(), 1);
        assert!(s.mark_deleted("a", true).unwrap().is_empty());
    }

    #[test]
    fn pesan_diedit_berganti_isi_diberi_tanda_dan_pratinjau_ikut() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "salah ketik", false))
            .unwrap();
        s.apply_edit("a", false, "benar").unwrap();
        let muat = &s.load_messages(BUDI, 5).unwrap()[0];
        assert_eq!(muat.text, "benar");
        assert!(muat.edited);
        assert_eq!(s.load_chats().unwrap()[0].preview, "benar");
        // Pesan yang sudah dihapus tidak bisa dihidupkan lewat edit.
        s.mark_deleted("a", false).unwrap();
        assert!(s.apply_edit("a", false, "hidup lagi").unwrap().is_empty());
        assert!(s.load_messages(BUDI, 5).unwrap()[0].deleted);
    }

    #[test]
    fn database_skema_v1_dimigrasi_tanpa_kehilangan_data() {
        let dir = TempDir::new("store-migrasi");
        let path = dir.path().join("riwayat.db");
        {
            // Persis skema v1 yang dipakai versi sebelumnya.
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE chats(id TEXT PRIMARY KEY, kind INTEGER NOT NULL,
                     last_ts INTEGER NOT NULL DEFAULT 0, preview TEXT NOT NULL DEFAULT '');
                 CREATE TABLE messages(chat_id TEXT NOT NULL, msg_id TEXT NOT NULL,
                     sender TEXT NOT NULL, sender_name TEXT, from_me INTEGER NOT NULL,
                     body TEXT NOT NULL, ts INTEGER NOT NULL, status INTEGER NOT NULL,
                     is_read INTEGER NOT NULL DEFAULT 1, UNIQUE(chat_id, sender, msg_id));
                 CREATE TABLE names(jid TEXT PRIMARY KEY, name TEXT NOT NULL, rank INTEGER NOT NULL);
                 INSERT INTO chats VALUES ('62811@s.whatsapp.net', 0, 10, 'Anda: lama');
                 INSERT INTO messages VALUES ('62811@s.whatsapp.net','m1','me',NULL,1,'lama',10,2,1);
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        let lama = &s.load_messages(BUDI, 5).unwrap()[0];
        assert_eq!(lama.text, "lama");
        assert!(lama.quote.is_none() && !lama.forwarded && !lama.deleted);
        // Kolom baru bisa dipakai setelah migrasi, dan membuka ulang tidak mengulang migrasi.
        let mut baru = pesan(BUDI, "m2", 20, "baru", false);
        baru.message.quote = Some(Quote {
            sender: "me".into(),
            text: "lama".into(),
        });
        s.insert_message(&baru).unwrap();
        drop(s);
        let s = Store::open(&path).unwrap();
        assert_eq!(s.load_messages(BUDI, 5).unwrap().len(), 2);
    }

    #[test]
    fn daftar_chat_urut_terbaru_dan_hitung_belum_dibaca() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "lama", false))
            .unwrap();
        s.insert_message(&pesan(GRUP, "g1", 99, "grup 1", false))
            .unwrap();
        s.insert_message(&pesan(GRUP, "g2", 100, "grup 2", false))
            .unwrap();
        s.insert_message(&pesan(GRUP, "g3", 101, "saya", true))
            .unwrap();
        let chats = s.load_chats().unwrap();
        assert_eq!(chats[0].id, GRUP);
        assert_eq!(chats[0].unread, 2, "pesan sendiri tidak dihitung");
        assert_eq!(chats[1].id, BUDI);
        assert_eq!(chats[1].unread, 1);
        s.mark_read(GRUP).unwrap();
        assert_eq!(s.load_chats().unwrap()[0].unread, 0);
        assert_eq!(s.load_chats().unwrap()[1].unread, 1, "chat lain tidak ikut");
    }

    #[test]
    fn pesan_riwayat_yang_ditandai_dibaca_tidak_menambah_belum_dibaca() {
        let mut s = Store::open_in_memory().unwrap();
        let mut item = pesan(BUDI, "a", 10, "dulu", false);
        item.read = true;
        s.insert_message(&item).unwrap();
        assert_eq!(s.load_chats().unwrap()[0].unread, 0);
    }

    #[test]
    fn status_pesan_keluar_bisa_diubah() {
        let mut s = Store::open_in_memory().unwrap();
        let mut item = pesan(BUDI, "a", 10, "halo", true);
        item.message.status = MessageStatus::Mengirim;
        s.insert_message(&item).unwrap();
        assert!(s.set_status(BUDI, "a", MessageStatus::Terkirim).unwrap());
        assert_eq!(
            s.load_messages(BUDI, 10).unwrap()[0].status,
            MessageStatus::Terkirim
        );
        assert!(
            !s.set_status(BUDI, "tidak-ada", MessageStatus::Gagal)
                .unwrap()
        );
    }

    #[test]
    fn status_hanya_berlaku_untuk_pesan_sendiri() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "masuk", false))
            .unwrap();
        assert!(!s.set_status(BUDI, "a", MessageStatus::Gagal).unwrap());
    }

    #[test]
    fn pesan_yang_macet_mengirim_ditandai_gagal() {
        let mut s = Store::open_in_memory().unwrap();
        let mut item = pesan(BUDI, "a", 10, "halo", true);
        item.message.status = MessageStatus::Mengirim;
        s.insert_message(&item).unwrap();
        assert_eq!(s.fail_stuck_sending().unwrap(), 1);
        assert_eq!(
            s.load_messages(BUDI, 10).unwrap()[0].status,
            MessageStatus::Gagal
        );
        assert_eq!(s.fail_stuck_sending().unwrap(), 0);
    }

    #[test]
    fn chat_tanpa_pesan_bisa_didaftarkan_dan_tidak_menimpa() {
        let mut s = Store::open_in_memory().unwrap();
        assert!(s.ensure_chat(GRUP, ChatKind::Group).unwrap());
        assert!(!s.ensure_chat(GRUP, ChatKind::Group).unwrap());
        let chat = &s.load_chats().unwrap()[0];
        assert_eq!((chat.last_timestamp, chat.preview.as_str()), (0, ""));
        s.insert_message(&pesan(GRUP, "g", 7, "halo grup", false))
            .unwrap();
        s.ensure_chat(GRUP, ChatKind::Group).unwrap();
        assert_eq!(s.load_chats().unwrap()[0].preview, "halo grup");
    }

    #[test]
    fn nama_mengikuti_aturan_prioritas_di_database() {
        let s = Store::open_in_memory().unwrap();
        assert!(s.offer_name(BUDI, "bud", NameSource::PushName).unwrap());
        assert!(
            s.offer_name(BUDI, "Budi Santoso", NameSource::Resmi)
                .unwrap()
        );
        assert!(
            !s.offer_name(BUDI, "bud lagi", NameSource::PushName)
                .unwrap()
        );
        assert!(!s.offer_name(BUDI, "  ", NameSource::Resmi).unwrap());
        let buku = s.load_names().unwrap();
        assert_eq!(buku.get(BUDI), Some("Budi Santoso"));
        assert_eq!(buku.len(), 1);
    }

    #[test]
    fn alias_lid_disimpan_dan_dipakai_buku_nama() {
        let mut s = Store::open_in_memory().unwrap();
        const LID: &str = "555000111@lid";
        let mut m = pesan(GRUP, "g1", 5, "halo", false);
        m.message.sender = LID.into();
        s.insert_message(&m).unwrap();
        s.insert_message(&pesan("777@lid", "d1", 6, "hai", false))
            .unwrap();
        let mut belum = s.lid_tanpa_alias().unwrap();
        belum.sort();
        assert_eq!(
            belum,
            vec!["555000111@lid".to_owned(), "777@lid".to_owned()]
        );

        assert!(s.offer_alias(LID, "6281234567890@s.whatsapp.net").unwrap());
        assert!(!s.offer_alias(LID, "6281234567890@s.whatsapp.net").unwrap());
        assert!(!s.offer_alias("bukan-lid@s.whatsapp.net", BUDI).unwrap());
        assert_eq!(s.lid_tanpa_alias().unwrap(), vec!["777@lid".to_owned()]);

        s.offer_name("6281234567890@s.whatsapp.net", "Rina", NameSource::Resmi)
            .unwrap();
        let buku = s.load_names().unwrap();
        assert_eq!(buku.get(LID), Some("Rina"));
        assert_eq!(buku.nomor_jid(LID), Some("6281234567890@s.whatsapp.net"));

        s.clear_all().unwrap();
        assert_eq!(s.load_names().unwrap().nomor_jid(LID), None);
    }

    #[test]
    fn pengaturan_chat_tersimpan_dan_mengatur_urutan() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "lama", false))
            .unwrap();
        s.insert_message(&pesan(GRUP, "g", 20, "baru", false))
            .unwrap();
        assert_eq!(s.load_chats().unwrap()[0].id, GRUP);

        // Disematkan naik ke atas walau pesannya lebih lama.
        assert!(s.atur_chat(BUDI, AksiChat::Sematkan(true), 100).unwrap());
        assert!(!s.atur_chat(BUDI, AksiChat::Sematkan(true), 200).unwrap());
        let chats = s.load_chats().unwrap();
        assert_eq!(chats[0].id, BUDI);
        assert_eq!(chats[0].pengaturan.disematkan, 100);

        assert!(s.atur_chat(GRUP, AksiChat::Arsipkan(true), 0).unwrap());
        assert!(s.atur_chat(GRUP, AksiChat::Bisukan(Some(-1)), 0).unwrap());
        assert!(s.atur_chat(GRUP, AksiChat::TandaiDibaca(false), 0).unwrap());
        let grup = s
            .load_chats()
            .unwrap()
            .into_iter()
            .find(|c| c.id == GRUP)
            .unwrap();
        assert!(grup.pengaturan.diarsipkan);
        assert!(grup.pengaturan.bisu(1_000_000));
        assert!(grup.pengaturan.tandai_belum_dibaca);

        // Tandai dibaca membersihkan tanda dan pesan belum dibaca.
        assert_eq!(
            s.belum_dibaca(GRUP).unwrap(),
            vec![(GRUP.to_owned(), "g".to_owned())]
        );
        assert!(s.atur_chat(GRUP, AksiChat::TandaiDibaca(true), 0).unwrap());
        assert!(s.belum_dibaca(GRUP).unwrap().is_empty());
        let grup = s
            .load_chats()
            .unwrap()
            .into_iter()
            .find(|c| c.id == GRUP)
            .unwrap();
        assert!(!grup.pengaturan.tandai_belum_dibaca);
        assert_eq!(grup.unread, 0);

        // Chat yang belum ada dibuat (arsip dari ponsel untuk chat tanpa pesan).
        assert!(
            s.atur_chat("777@g.us", AksiChat::Arsipkan(true), 0)
                .unwrap()
        );
        // JID tak dikenal diabaikan.
        assert!(
            !s.atur_chat("status@broadcast", AksiChat::Arsipkan(true), 0)
                .unwrap()
        );
        // LID yang dipetakan dipakai sebagai nomornya.
        s.offer_alias("9@lid", "62811@s.whatsapp.net").unwrap();
        assert_eq!(s.chat_kanonik("9@lid").unwrap(), BUDI);
        assert_eq!(s.chat_kanonik("8@lid").unwrap(), "8@lid");
    }

    #[test]
    fn reaksi_disimpan_diganti_dicabut_dan_ikut_dimuat() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "halo", false))
            .unwrap();
        assert!(s.set_reaksi(BUDI, "a", BUDI, "👍", 11).unwrap());
        assert!(s.set_reaksi(BUDI, "a", "me", "❤️", 12).unwrap());
        // Reaksi yang lebih lama tidak menimpa yang lebih baru.
        assert!(!s.set_reaksi(BUDI, "a", BUDI, "😂", 5).unwrap());
        assert!(s.set_reaksi(BUDI, "a", BUDI, "😂", 13).unwrap());
        let m = &s.load_messages(BUDI, 10).unwrap()[0];
        assert_eq!(
            m.reaksi,
            vec![
                ("❤️".to_owned(), "me".to_owned()),
                ("😂".to_owned(), BUDI.to_owned())
            ]
        );
        // Emoji kosong mencabut reaksi.
        assert!(s.set_reaksi(BUDI, "a", "me", "", 20).unwrap());
        assert_eq!(s.load_messages(BUDI, 10).unwrap()[0].reaksi.len(), 1);
        // Hapus untuk saya membuang pesan beserta reaksinya.
        assert!(s.hapus_pesan(BUDI, "a").unwrap());
        assert!(s.load_messages(BUDI, 10).unwrap().is_empty());
        assert_eq!(s.load_chats().unwrap()[0].preview, "");
    }

    #[test]
    fn bintang_dan_isi_untuk_diteruskan() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "penting", false))
            .unwrap();
        assert!(s.set_bintang(BUDI, "a", true).unwrap());
        assert!(!s.set_bintang(BUDI, "a", true).unwrap());
        assert!(s.load_messages(BUDI, 5).unwrap()[0].starred);
        assert!(s.set_bintang(BUDI, "a", false).unwrap());
        assert!(!s.load_messages(BUDI, 5).unwrap()[0].starred);
        assert_eq!(
            s.isi_untuk_diteruskan(BUDI, "a").unwrap(),
            Some(("penting".to_owned(), None))
        );
        assert_eq!(s.isi_untuk_diteruskan(BUDI, "x").unwrap(), None);
        // Salinan terusan muncul di chat tujuan sebagai pesan keluar.
        assert!(s.salin_terusan(BUDI, "a", GRUP, "BARU1", 50).unwrap());
        let m = &s.load_messages(GRUP, 5).unwrap()[0];
        assert!(m.from_me && m.forwarded);
        assert_eq!(m.text, "penting");
        assert_eq!(s.load_chats().unwrap()[0].id, GRUP);
    }

    #[test]
    fn pesan_lama_dilengkapi_kutipan_tanpa_duplikat() {
        let mut s = Store::open_in_memory().unwrap();
        // Versi lama menyimpan pesan grup tanpa kutipan, pengirimnya LID.
        let mut lama = pesan(GRUP, "q1", 10, "Kencang memang", false);
        lama.message.sender = "138@lid".into();
        assert!(s.insert_message(&lama).unwrap());
        // Datang lagi dari riwayat dengan kutipan, pengirimnya kini nomor.
        let mut baru = lama.clone();
        baru.message.sender = "62853@s.whatsapp.net".into();
        baru.message.quote = Some(Quote {
            sender: "555@lid".into(),
            text: "@138 apaji ku blgg".into(),
        });
        assert!(!s.insert_message(&baru).unwrap());
        let m = s.load_messages(GRUP, 10).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].quote.as_ref().unwrap().text, "@138 apaji ku blgg");
        // Kutipan yang sudah ada tidak ditimpa.
        let mut lain = baru.clone();
        lain.message.quote = Some(Quote {
            sender: "x".into(),
            text: "lain".into(),
        });
        s.insert_message(&lain).unwrap();
        assert_eq!(
            s.load_messages(GRUP, 10).unwrap()[0]
                .quote
                .as_ref()
                .unwrap()
                .text,
            "@138 apaji ku blgg"
        );
        assert_eq!(
            s.pesan_jangkar(GRUP, false).unwrap(),
            Some(("q1".into(), false, 10))
        );
        assert_eq!(s.pesan_jangkar(BUDI, true).unwrap(), None);
    }

    #[test]
    fn panggilan_komunitas_dan_status_tersimpan() {
        let mut s = Store::open_in_memory().unwrap();
        let mut c = CatatanPanggilan {
            call_id: "C1".into(),
            peer: BUDI.into(),
            ts: 100,
            video: true,
            status: StatusPanggilan::Masuk,
        };
        assert!(s.catat_panggilan(&c).unwrap());
        c.status = StatusPanggilan::TakTerjawab;
        assert!(s.catat_panggilan(&c).unwrap());
        // Status tidak turun lagi ke "masuk".
        c.status = StatusPanggilan::Masuk;
        assert!(!s.catat_panggilan(&c).unwrap());
        let log = s.load_panggilan(10).unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].status, StatusPanggilan::TakTerjawab);
        assert!(log[0].video);

        s.set_hierarki("k@g.us", None, true).unwrap();
        s.set_hierarki("a@g.us", Some("k@g.us"), false).unwrap();
        s.set_hierarki("b@g.us", None, false).unwrap();
        assert_eq!(
            s.load_komunitas().unwrap(),
            vec![("k@g.us".to_owned(), vec!["a@g.us".to_owned()])]
        );

        // Pembaruan status tersimpan tetapi tidak tampil di daftar chat.
        let mut st = pesan(BUDI, "s1", 50, "status saya", false);
        st.message.chat_id = STATUS_JID.into();
        s.insert_message(&st).unwrap();
        assert!(s.load_chats().unwrap().iter().all(|c| c.id != STATUS_JID));
        assert_eq!(s.load_messages(STATUS_JID, 10).unwrap().len(), 1);

        // Logout menghapus semuanya, termasuk reaksi.
        s.set_reaksi(BUDI, "s1", BUDI, "👍", 1).unwrap();
        s.clear_all().unwrap();
        assert!(s.load_panggilan(10).unwrap().is_empty());
        assert!(s.load_komunitas().unwrap().is_empty());
        let sisa: i64 = s
            .conn
            .query_row("SELECT COUNT(*) FROM reactions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sisa, 0);
    }

    #[test]
    fn hapus_semua_mengosongkan_semuanya() {
        let mut s = Store::open_in_memory().unwrap();
        s.insert_message(&pesan(BUDI, "a", 10, "rahasia", false))
            .unwrap();
        s.offer_name(BUDI, "Budi", NameSource::Resmi).unwrap();
        s.clear_all().unwrap();
        assert_eq!(s.message_count().unwrap(), 0);
        assert!(s.load_chats().unwrap().is_empty());
        assert!(s.load_names().unwrap().is_empty());
        // Tetap bisa dipakai setelah dihapus.
        assert!(
            s.insert_message(&pesan(BUDI, "a", 10, "baru", false))
                .unwrap()
        );
    }

    #[test]
    fn data_bertahan_setelah_ditutup_dan_dibuka_lagi() {
        let dir = TempDir::new("store-bertahan");
        let path = dir.path().join("riwayat.db");
        {
            let mut s = Store::open(&path).unwrap();
            s.insert_message(&pesan(BUDI, "a", 10, "tersimpan", false))
                .unwrap();
            s.offer_name(BUDI, "Budi", NameSource::Resmi).unwrap();
        }
        let s = Store::open(&path).unwrap();
        let hasil = s.load_messages(BUDI, 10).unwrap();
        assert_eq!(hasil.len(), 1);
        assert_eq!(hasil[0].text, "tersimpan");
        assert_eq!(s.load_chats().unwrap()[0].unread, 1);
        assert_eq!(s.load_names().unwrap().get(BUDI), Some("Budi"));
    }

    #[test]
    fn teks_unicode_dan_multibaris_utuh() {
        let mut s = Store::open_in_memory().unwrap();
        let teks = "Halo 👋\nbaris kedua — “kutipan” 日本語";
        s.insert_message(&pesan(BUDI, "a", 10, teks, false))
            .unwrap();
        assert_eq!(s.load_messages(BUDI, 1).unwrap()[0].text, teks);
    }

    #[test]
    fn database_dari_versi_lebih_baru_ditolak() {
        let dir = TempDir::new("store-versi");
        let path = dir.path().join("riwayat.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        match Store::open(&path) {
            Err(StoreError::VersiTerlaluBaru(99)) => {}
            Err(other) => panic!("galat tak terduga: {other}"),
            Ok(_) => panic!("seharusnya ditolak"),
        }
    }
}
