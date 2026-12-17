//! Thread backend: menjalankan bot `whatsapp-rust` di runtime tokio sendiri
//! dan menghubungkannya ke UI lewat channel.
//!
//! Alur data:
//!
//! - Pesan masuk disimpan lewat `InboundDurabilityHook`, yaitu pustaka baru
//!   mengirim ack ke server setelah pesan tersimpan di SQLite lokal. Event
//!   biasa bersifat *lossy* (antrean penuh membuang event), jadi tidak dipakai
//!   sebagai satu-satunya jalur penyimpanan.
//! - Setelah tersimpan, UI diberi kabar lewat [`BackendEvent`].
//! - UI mengirim [`Command`] (kirim teks, logout, mulai ulang, tutup).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinSet;
use whatsapp_rust::prelude::*;
use whatsapp_rust::transport::TokioWebSocketTransportFactory;
use whatsapp_rust::{HookError, InboundDurabilityHook};

use crate::avatar::{self, CacheFoto, IsiCache};
use crate::convert::{self, NameOffer};
use crate::events::{BackendEvent, Command};
use crate::model::{
    AksiChat, CatatanPanggilan, ChatId, ChatKind, ChatMessage, MessageStatus, SENDER_SAYA,
    StatusPanggilan,
};
use crate::paths::{self, DataDirs};
use crate::store::{NewMessage, SharedStore, Store, StoreResult, lock_store};

/// Dipanggil setiap kali ada event baru, agar UI mau menggambar ulang.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

const BATAS_WAKTU_KIRIM: Duration = Duration::from_secs(60);
const JEDA_MUAT_ULANG_GRUP: i64 = 10 * 60;
const UKURAN_BATCH_RIWAYAT: usize = 500;

/// Pegangan ke thread backend, dipegang oleh UI.
pub struct Backend {
    commands: UnboundedSender<Command>,
    pub events: Receiver<BackendEvent>,
    thread: Option<JoinHandle<()>>,
}

impl Backend {
    pub fn spawn(dirs: DataDirs, store: SharedStore, waker: Waker) -> std::io::Result<Self> {
        let (event_tx, events) = channel();
        let (commands, command_rx) = unbounded_channel();
        let emitter = Emitter {
            tx: event_tx,
            waker,
        };
        let thread = std::thread::Builder::new()
            .name("rustwa-backend".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("rustwa-tokio")
                    .enable_all()
                    .build();
                match runtime {
                    Ok(rt) => rt.block_on(run(dirs, store, emitter, command_rx)),
                    Err(e) => emitter.emit(BackendEvent::Fatal(format!(
                        "Tidak bisa memulai runtime tokio: {e}"
                    ))),
                }
            })?;
        Ok(Self {
            commands,
            events,
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// Meminta backend berhenti dan menunggunya (paling lama `batas`).
    pub fn shutdown(mut self, batas: Duration) {
        let _ = self.commands.send(Command::Quit);
        let Some(thread) = self.thread.take() else {
            return;
        };
        let selesai = Arc::new(AtomicBool::new(false));
        let tanda = selesai.clone();
        let penunggu = std::thread::spawn(move || {
            let _ = thread.join();
            tanda.store(true, Ordering::Release);
        });
        let mulai = std::time::Instant::now();
        while !selesai.load(Ordering::Acquire) && mulai.elapsed() < batas {
            std::thread::sleep(Duration::from_millis(25));
        }
        if selesai.load(Ordering::Acquire) {
            let _ = penunggu.join();
        }
    }
}

#[derive(Clone)]
struct Emitter {
    tx: Sender<BackendEvent>,
    waker: Waker,
}

impl Emitter {
    fn emit(&self, event: BackendEvent) {
        let _ = self.tx.send(event);
        (self.waker)();
    }
}

/// Keadaan yang dibagi antara jalur event pustaka dan loop utama.
struct Shared {
    store: SharedStore,
    emit: Emitter,
    /// Pustaka melaporkan perangkat ini sudah keluar (dari ponsel atau server).
    logged_out: AtomicBool,
    /// Detik Unix terakhir kali daftar grup dimuat; mencegah permintaan berulang.
    last_group_refresh: AtomicI64,
    /// JID akun kita sendiri (nomor dan LID, tanpa bagian perangkat), untuk
    /// mengenali kutipan pesan sendiri.
    own: std::sync::Mutex<Vec<String>>,
    /// Pencarian nomor untuk LID sedang berjalan.
    alias_berjalan: AtomicBool,
    /// Detik Unix pencarian nomor terakhir dimulai (untuk pembatasan).
    alias_terakhir: AtomicI64,
    /// Ada permintaan pencarian baru selagi satu pencarian berjalan.
    alias_ulang: AtomicBool,
    /// `true` selama tersambung ke server. Pekerja yang butuh server (foto
    /// profil, media) menunggu nilai ini daripada gagal saat masih offline.
    online: tokio::sync::watch::Sender<bool>,
    /// Lampiran yang sedang diunduh (chat, pesan), agar tidak diunduh dua kali.
    media_jalan: std::sync::Mutex<std::collections::HashSet<(String, String)>>,
    /// Membatasi unduhan lampiran yang berjalan bersamaan.
    media_izin: tokio::sync::Semaphore,
    /// Panggilan yang sedang berdering: call_id → (lawan, pembuat panggilan).
    panggilan: std::sync::Mutex<std::collections::HashMap<String, (Jid, Jid)>>,
}

impl Shared {
    fn own_ids(&self) -> Vec<String> {
        self.own
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn refresh_own(&self, client: &Client) {
        let device = client.persistence_manager().get_device_snapshot();
        let mut ids = Vec::new();
        for jid in [device.pn.as_ref(), device.lid.as_ref()]
            .into_iter()
            .flatten()
        {
            ids.push(jid.to_non_ad_string());
        }
        *self
            .own
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = ids;
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Menjalankan pekerjaan database di thread khusus agar runtime tidak macet.
async fn db<T, F>(store: &SharedStore, work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&mut Store) -> StoreResult<T> + Send + 'static,
{
    let store = store.clone();
    tokio::task::spawn_blocking(move || work(&mut lock_store(&store)))
        .await
        .map_err(|e| format!("tugas database terhenti: {e}"))?
        .map_err(|e| e.to_string())
}

/// Menawarkan nama-nama ke penyimpanan dan mengabarkan yang berubah ke UI.
fn announce_names(store: &Store, emit: &Emitter, offers: Vec<NameOffer>) -> StoreResult<()> {
    for offer in offers {
        if store.offer_name(&offer.jid, &offer.name, offer.source)? {
            emit.emit(BackendEvent::Name {
                jid: offer.jid,
                name: offer.name,
                source: offer.source,
            });
        }
    }
    Ok(())
}

fn announce_aliases(
    store: &Store,
    emit: &Emitter,
    aliases: Vec<(String, String)>,
) -> StoreResult<()> {
    for (lid, pn) in aliases {
        if store.offer_alias(&lid, &pn)? {
            emit.emit(BackendEvent::Alias { lid, pn });
        }
    }
    Ok(())
}

/// Jeda minimum antar-pencarian nomor yang dipicu oleh pesan masuk.
const JEDA_CARI_ALIAS: i64 = 30;

/// Mencari nomor telepon untuk semua LID yang tersimpan tanpa nomor, lewat
/// peta LID↔nomor milik pustaka (diisi dari riwayat, daftar grup, dan
/// pesan). `paksa` mengabaikan jeda minimum. Hanya satu pencarian berjalan.
fn lengkapi_alias(shared: Arc<Shared>, client: Arc<Client>, paksa: bool) {
    let now = now_secs();
    if !paksa && now - shared.alias_terakhir.load(Ordering::Acquire) < JEDA_CARI_ALIAS {
        return;
    }
    if shared.alias_berjalan.swap(true, Ordering::AcqRel) {
        // Pencarian yang sedang berjalan akan diulang sekali lagi di akhir.
        shared.alias_ulang.store(true, Ordering::Release);
        return;
    }
    shared.alias_terakhir.store(now, Ordering::Release);
    tokio::spawn(async move {
        loop {
            shared.alias_ulang.store(false, Ordering::Release);
            cari_alias_sekali(&shared, &client).await;
            if !shared.alias_ulang.load(Ordering::Acquire) {
                break;
            }
        }
        shared.alias_berjalan.store(false, Ordering::Release);
    });
}

async fn cari_alias_sekali(shared: &Arc<Shared>, client: &Arc<Client>) {
    {
        let lids = db(&shared.store, |store| store.lid_tanpa_alias())
            .await
            .unwrap_or_default();
        let mut temuan = Vec::new();
        for lid in lids {
            let Ok(jid) = lid.parse::<Jid>() else {
                continue;
            };
            match client.get_lid_pn_entry(&jid).await {
                Ok(Some(entry)) => {
                    temuan.push((lid, format!("{}@s.whatsapp.net", entry.phone_number)));
                }
                Ok(None) => {}
                Err(e) => log::debug!("peta LID belum bisa dibaca: {e:?}"),
            }
        }
        if !temuan.is_empty() {
            let jumlah = temuan.len();
            let emit = shared.emit.clone();
            if let Err(e) = db(&shared.store, move |store| {
                announce_aliases(store, &emit, temuan)
            })
            .await
            {
                log::warn!("gagal menyimpan nomor kontak: {e}");
            } else {
                log::info!("{jumlah} nomor kontak ditemukan untuk ID samaran (LID)");
            }
        }
    }
}

/// Apakah batch berisi pengirim atau chat ber-LID (yang mungkin perlu dicari nomornya).
fn ada_lid(batch: &[InboundMessage]) -> bool {
    batch
        .iter()
        .any(|m| m.info.source.sender.is_lid() || m.info.source.chat.is_lid())
}

/// Menyimpan pesan masuk dan mengabari UI untuk yang benar-benar baru.
/// Idempoten, jadi aman dipanggil dari hook maupun dari event.
async fn persist_inbound(
    shared: &Arc<Shared>,
    client: Option<&Arc<Client>>,
    batch: &[InboundMessage],
) -> Result<(), String> {
    let own = shared.own_ids();
    let aksi: Vec<convert::Aksi> = batch
        .iter()
        .filter_map(|m| convert::inbound_aksi(m, &own))
        .collect();
    if aksi.is_empty() {
        return Ok(());
    }
    let mut baru = Vec::new();
    let mut mutasi = Vec::new();
    let mut suara = Vec::new();
    for a in aksi {
        match a {
            convert::Aksi::Baru(inbound) => baru.push(*inbound),
            convert::Aksi::Suara(s) => suara.push(*s),
            lain => mutasi.push(lain),
        }
    }
    let rahasia: Vec<convert::RahasiaPolling> =
        baru.iter().filter_map(|c| c.polling.clone()).collect();
    let items: Vec<NewMessage> = baru.iter().map(|c| c.new.clone()).collect();
    let aliases: Vec<(String, String)> = baru.iter().filter_map(|c| c.alias.clone()).collect();
    let names: Vec<NameOffer> = baru.into_iter().filter_map(|c| c.name).collect();
    let emit = shared.emit.clone();

    let (fresh_items, ada_perubahan) = db(&shared.store, move |store| {
        let fresh = store.insert_batch(&items)?;
        for r in &rahasia {
            store.set_polling(&r.chat_id, &r.msg_id, &r.creator, &r.secret)?;
        }
        announce_names(store, &emit, names)?;
        announce_aliases(store, &emit, aliases)?;
        // Hapus/edit dijalankan setelah penyisipan agar yang datang dalam satu
        // batch dengan pesannya tetap berlaku. Keduanya idempoten.
        let mut ada_perubahan = false;
        for aksi in mutasi {
            let chats = match aksi {
                convert::Aksi::Hapus { id, from_me } => store.mark_deleted(&id, from_me)?,
                convert::Aksi::Edit { id, from_me, text } => {
                    store.apply_edit(&id, from_me, &text)?
                }
                convert::Aksi::Reaksi {
                    chat_id,
                    target_id,
                    reactor,
                    emoji,
                    ts,
                } => {
                    if store.set_reaksi(&chat_id, &target_id, &reactor, &emoji, ts)? {
                        vec![chat_id]
                    } else {
                        Vec::new()
                    }
                }
                convert::Aksi::Baru(_) | convert::Aksi::Suara(_) => Vec::new(),
            };
            ada_perubahan |= !chats.is_empty();
        }
        let baru_disimpan = items
            .into_iter()
            .zip(fresh)
            .filter_map(|(item, is_new)| is_new.then_some(item))
            .collect::<Vec<_>>();
        Ok((baru_disimpan, ada_perubahan))
    })
    .await?;

    let mut ada_perubahan = ada_perubahan;
    if let Some(client) = client {
        for s in suara {
            ada_perubahan |= buka_suara(shared, client, s).await;
        }
    }
    for item in fresh_items {
        shared.emit.emit(BackendEvent::Message {
            message: item.message,
            kind: item.kind,
        });
    }
    if ada_perubahan {
        shared.emit.emit(BackendEvent::Reload);
    }
    Ok(())
}

/// Membuka satu suara polling terenkripsi dengan rahasia polling-nya lalu
/// menyimpannya. `true` bila hasil polling berubah. Suara untuk polling
/// yang rahasianya tidak tersimpan dilewati.
async fn buka_suara(
    shared: &Arc<Shared>,
    client: &Arc<Client>,
    s: convert::SuaraTerenkripsi,
) -> bool {
    let (chat, poll) = (s.chat_id.clone(), s.poll_id.clone());
    let Ok(Some((creator, secret, opsi))) =
        db(&shared.store, move |st| st.polling(&chat, &poll)).await
    else {
        log::info!("suara polling tanpa rahasia polling-nya dilewati");
        return false;
    };
    let (Ok(creator), Ok(voter)) = (creator.parse::<Jid>(), s.voter_jid.parse::<Jid>()) else {
        return false;
    };
    let teks = whatsapp_rust::PollVoteCiphertext {
        enc_payload: &s.payload,
        enc_iv: &s.iv,
    };
    let hash = match client
        .polls()
        .decrypt_vote_raw(teks, &secret, &s.poll_id, &creator, &voter)
        .await
    {
        Ok(h) => h,
        Err(e) => {
            log::warn!("suara polling tidak bisa dibuka: {e}");
            return false;
        }
    };
    let pilihan = convert::pilihan_dari_hash(&opsi, &hash);
    db(&shared.store, move |st| {
        st.set_suara(&s.chat_id, &s.poll_id, &s.voter, &pilihan, s.ts)
    })
    .await
    .unwrap_or(false)
}

/// Menaikkan centang pesan keluar menurut tanda terima dan mengabari UI.
async fn proses_receipt(
    shared: &Arc<Shared>,
    receipt: &whatsapp_rust::wacore::types::events::Receipt,
) {
    let Some(status) = convert::status_dari_receipt(
        &receipt.r#type,
        receipt.source.is_group,
        receipt.source.is_from_me,
    ) else {
        return;
    };
    let ids: Vec<String> = receipt
        .message_ids
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect();
    let hasil = db(&shared.store, move |store| {
        let mut berubah = Vec::new();
        for id in ids {
            for chat in store.advance_status(&id, status)? {
                berubah.push((chat, id.clone()));
            }
        }
        Ok(berubah)
    })
    .await;
    match hasil {
        Ok(berubah) => {
            for (chat_id, msg_id) in berubah {
                shared.emit.emit(BackendEvent::StatusChanged {
                    chat_id,
                    msg_id,
                    status,
                });
            }
        }
        Err(e) => log::warn!("gagal menyimpan tanda terima: {e}"),
    }
}

/// Hook durabilitas: pustaka menunda ack sampai fungsi ini mengembalikan `Ok`.
struct StoreHook {
    shared: Arc<Shared>,
}

#[async_trait::async_trait]
impl InboundDurabilityHook for StoreHook {
    async fn on_messages(
        &self,
        client: Arc<Client>,
        batch: &[InboundMessage],
    ) -> Result<(), HookError> {
        persist_inbound(&self.shared, Some(&client), batch)
            .await
            .map_err(|e| -> HookError { e.into() })?;
        if ada_lid(batch) {
            lengkapi_alias(self.shared.clone(), client, false);
        }
        Ok(())
    }
}

fn pesan_logout_dari_server() -> String {
    "Perangkat ini sudah dicabut dari akun (mungkin lewat menu Perangkat Tertaut di ponsel). \
     Sesi dan riwayat lokal sudah dihapus."
        .to_owned()
}

async fn handle_event(shared: Arc<Shared>, event: Arc<Event>, client: Arc<Client>) {
    let emit = &shared.emit;
    match &*event {
        Event::PairingQrCode(qr) => emit.emit(BackendEvent::Qr {
            code: qr.code.clone(),
        }),
        Event::PairingQrCodesExhausted(_) => emit.emit(BackendEvent::QrExpired),
        Event::PairSuccess(_) => emit.emit(BackendEvent::Paired),
        Event::PairError(e) => {
            emit.emit(BackendEvent::Notice(format!("Penautan gagal: {}", e.error)))
        }
        Event::QrScannedWithoutMultidevice(_) => emit.emit(BackendEvent::Notice(
            "Ponsel Anda belum mendukung perangkat tertaut. Perbarui WhatsApp di ponsel.".into(),
        )),
        Event::Connected(_) => {
            log::info!("tersambung ke WhatsApp");
            crate::diag::hapus_galat();
            shared.refresh_own(&client);
            emit.emit(BackendEvent::Saya(shared.own_ids()));
            shared.online.send_replace(true);
            emit.emit(BackendEvent::Connected);
            lengkapi_alias(shared.clone(), client.clone(), true);
            refresh_groups(shared.clone(), client);
        }
        Event::Disconnected(d) => {
            log::info!("koneksi terputus: {:?}", d.reason);
            shared.online.send_replace(false);
            emit.emit(BackendEvent::Disconnected);
        }
        Event::LoggedOut(info) => {
            log::warn!("perangkat keluar: {:?}", info.reason);
            shared.logged_out.store(true, Ordering::Release);
        }
        Event::StreamReplaced(_) => emit.emit(BackendEvent::Notice(
            "Sesi ini digantikan oleh klien lain yang memakai akun yang sama.".into(),
        )),
        Event::ClientOutdated(_) => emit.emit(BackendEvent::Fatal(
            "WhatsApp menolak versi klien ini karena sudah usang. \
             Perbarui aplikasi ini ke versi terbaru."
                .into(),
        )),
        Event::TemporaryBan(ban) => emit.emit(BackendEvent::Fatal(format!(
            "WhatsApp membatasi akun ini sementara ({}). Sisa waktu sekitar {} menit. \
             Jangan memaksa menyambung berulang kali.",
            ban.code,
            ban.expire.as_secs().div_ceil(60)
        ))),
        Event::ConnectFailure(failure) => {
            log::warn!("gagal menyambung: {:?}", failure.reason);
            emit.emit(BackendEvent::Notice(format!(
                "Gagal menyambung ke WhatsApp ({:?}).",
                failure.reason
            )));
        }
        Event::ContactUpdate(update) => {
            let offers = convert::contact_names(&update.jid, &update.action);
            if !offers.is_empty() {
                let emitter = emit.clone();
                if let Err(e) = db(&shared.store, move |store| {
                    announce_names(store, &emitter, offers)
                })
                .await
                {
                    log::warn!("gagal menyimpan nama kontak: {e}");
                }
            }
        }
        Event::Messages(batch) if !batch.hook_committed => {
            // Pesan yang tidak lewat hook (mis. hasil pemulihan PDO).
            if let Err(e) = persist_inbound(&shared, Some(&client), &batch.messages).await {
                log::warn!("gagal menyimpan pesan: {e}");
            }
            if ada_lid(&batch.messages) {
                lengkapi_alias(shared.clone(), client, false);
            }
        }
        Event::Receipt(receipt) => proses_receipt(&shared, receipt).await,
        Event::ChatPresence(u) => {
            use whatsapp_rust::wacore::types::presence::ChatActivity;
            let aktivitas = match u.state {
                ChatActivity::Typing => 1,
                ChatActivity::RecordingAudio => 2,
                _ => 0,
            };
            let chat = u.source.chat.to_non_ad_string();
            let siapa = u.source.sender.to_non_ad_string();
            let chat_id = db(&shared.store, move |s| s.chat_kanonik(&chat))
                .await
                .unwrap_or_default();
            if !chat_id.is_empty() {
                emit.emit(BackendEvent::Mengetik {
                    chat_id,
                    siapa,
                    aktivitas,
                });
            }
        }
        Event::IncomingCall(c) => {
            use whatsapp_rust::wacore::types::call::CallAction;
            let call_id = c.action.call_id().to_owned();
            let dari = c.from.to_non_ad_string();
            let ts = c.timestamp.map(|t| t.as_secs()).unwrap_or_else(now_secs);
            let (status, video, berdering) = match &c.action {
                CallAction::Offer { is_video, .. } | CallAction::OfferNotice { is_video, .. } => {
                    (StatusPanggilan::Masuk, *is_video, !c.offline)
                }
                CallAction::Accept { .. } => (StatusPanggilan::Dijawab, false, false),
                CallAction::Reject { .. } => (StatusPanggilan::Ditolak, false, false),
                _ => (StatusPanggilan::Masuk, false, false),
            };
            if berdering {
                shared
                    .panggilan
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(
                        call_id.clone(),
                        (c.from.clone(), c.action.call_creator().clone()),
                    );
                emit.emit(BackendEvent::PanggilanMasuk {
                    call_id: call_id.clone(),
                    dari: dari.clone(),
                    video,
                });
            } else if !matches!(
                c.action,
                CallAction::Offer { .. } | CallAction::OfferNotice { .. }
            ) {
                selesai_panggilan(&shared, &call_id);
            }
            catat_panggilan(&shared, call_id, dari, ts, video, status).await;
        }
        Event::MissedCall(m) => {
            let call_id = m.call_id.clone();
            selesai_panggilan(&shared, &call_id);
            let dari = m.from.to_non_ad_string();
            catat_panggilan(
                &shared,
                call_id,
                dari,
                m.timestamp.as_secs(),
                false,
                StatusPanggilan::TakTerjawab,
            )
            .await;
        }
        Event::CallEndedElsewhere(e) => {
            use whatsapp_rust::wacore::types::call::ElsewhereOutcome;
            let status = match e.outcome {
                ElsewhereOutcome::Accepted => StatusPanggilan::Dijawab,
                _ => StatusPanggilan::Ditolak,
            };
            selesai_panggilan(&shared, &e.call_id);
            catat_panggilan(
                &shared,
                e.call_id.clone(),
                e.from.to_non_ad_string(),
                e.timestamp.as_secs(),
                false,
                status,
            )
            .await;
        }
        Event::StarUpdate(u) => {
            let ya = u.action.starred.unwrap_or(false);
            let (jid, id) = (u.chat_jid.to_non_ad_string(), u.message_id.clone());
            let hasil = db(&shared.store, move |s| {
                let chat = s.chat_kanonik(&jid)?;
                s.set_bintang(&chat, &id, ya)
            })
            .await;
            if let Ok(true) = hasil {
                emit.emit(BackendEvent::Reload);
            }
        }
        Event::ArchiveUpdate(u) => {
            let aksi = AksiChat::Arsipkan(u.action.archived.unwrap_or(false));
            atur_dari_ponsel(&shared, &u.jid, aksi, u.timestamp.as_secs()).await;
        }
        Event::PinUpdate(u) => {
            let aksi = AksiChat::Sematkan(u.action.pinned.unwrap_or(false));
            atur_dari_ponsel(&shared, &u.jid, aksi, u.timestamp.as_secs()).await;
        }
        Event::MuteUpdate(u) => {
            let aksi = if u.action.muted.unwrap_or(false) {
                AksiChat::Bisukan(Some(convert::akhir_bisu(
                    u.action.mute_end_timestamp.unwrap_or(-1),
                )))
            } else {
                AksiChat::Bisukan(None)
            };
            atur_dari_ponsel(&shared, &u.jid, aksi, u.timestamp.as_secs()).await;
        }
        Event::DeleteChatUpdate(u) => {
            let sampai = u
                .action
                .message_range
                .as_option()
                .and_then(|r| r.last_message_timestamp);
            hapus_dari_ponsel(&shared, &u.jid, sampai, None).await;
        }
        Event::ClearChatUpdate(u) => {
            let sampai = u
                .action
                .message_range
                .as_option()
                .and_then(|r| r.last_message_timestamp);
            hapus_dari_ponsel(&shared, &u.jid, sampai, Some(!u.delete_starred)).await;
        }
        Event::MarkChatAsReadUpdate(u) => {
            let aksi = AksiChat::TandaiDibaca(u.action.read.unwrap_or(true));
            atur_dari_ponsel(&shared, &u.jid, aksi, u.timestamp.as_secs()).await;
        }
        Event::HistorySync(lazy) => {
            import_history(&shared, (**lazy).clone()).await;
            lengkapi_alias(shared.clone(), client, true);
        }
        _ => {}
    }
}

/// Memuat daftar grup (satu permintaan) supaya semua grup bisa dibuka dan
/// punya nama, walau belum ada pesannya. Dibatasi sekali per 10 menit.
fn refresh_groups(shared: Arc<Shared>, client: Arc<Client>) {
    let now = now_secs();
    let last = shared.last_group_refresh.load(Ordering::Acquire);
    if last != 0 && now - last < JEDA_MUAT_ULANG_GRUP {
        return;
    }
    shared.last_group_refresh.store(now, Ordering::Release);
    tokio::spawn(async move {
        match client.groups().list_participating().await {
            Ok(groups) => {
                let hasil = db(&shared.store, move |store| {
                    for group in groups {
                        let id = group.id.to_non_ad_string();
                        store.ensure_chat(&id, ChatKind::Group)?;
                        if let Some(subject) = group.subject.as_deref() {
                            store.offer_name(&id, subject, crate::model::NameSource::Resmi)?;
                        }
                        use whatsapp_rust::GroupHierarchy;
                        let (induk, komunitas) = match &group.hierarchy {
                            GroupHierarchy::Community => (None, true),
                            GroupHierarchy::Subgroup { parent, .. } => {
                                (Some(parent.to_non_ad_string()), false)
                            }
                            _ => (None, false),
                        };
                        store.set_hierarki(&id, induk.as_deref(), komunitas)?;
                    }
                    Ok(())
                })
                .await;
                match hasil {
                    Ok(()) => {
                        shared.emit.emit(BackendEvent::Reload);
                        // Daftar grup mengajari pustaka nomor anggota ber-LID.
                        lengkapi_alias(shared.clone(), client.clone(), true);
                    }
                    Err(e) => log::warn!("gagal menyimpan daftar grup: {e}"),
                }
            }
            Err(e) => {
                // Izinkan percobaan lagi pada sambungan berikutnya.
                shared.last_group_refresh.store(0, Ordering::Release);
                shared.emit.emit(BackendEvent::Notice(format!(
                    "Daftar grup belum bisa dimuat: {e}"
                )));
            }
        }
    });
}

async fn import_history(shared: &Arc<Shared>, lazy: LazyHistory) {
    let progress = lazy.progress();
    let store = shared.store.clone();
    let own = shared.own_ids();
    let result = tokio::task::spawn_blocking(move || -> Result<(usize, usize), String> {
        let Some(sync) = lazy.get() else {
            return Err("sebagian riwayat dari ponsel tidak bisa dibaca".to_owned());
        };
        let import = convert::import_history(sync, &own);
        let mut guard = lock_store(&store);
        let mut baru = 0;
        for chunk in import.messages.chunks(UKURAN_BATCH_RIWAYAT) {
            let fresh = guard.insert_batch(chunk).map_err(|e| e.to_string())?;
            baru += fresh.iter().filter(|f| **f).count();
        }
        for offer in &import.names {
            guard
                .offer_name(&offer.jid, &offer.name, offer.source)
                .map_err(|e| e.to_string())?;
        }
        for (chat, aksi, waktu) in &import.pengaturan {
            guard
                .atur_chat(chat, *aksi, *waktu)
                .map_err(|e| e.to_string())?;
        }
        for r in &import.polling {
            guard
                .set_polling(&r.chat_id, &r.msg_id, &r.creator, &r.secret)
                .map_err(|e| e.to_string())?;
        }
        for v in &import.suara {
            guard
                .set_suara(&v.chat_id, &v.poll_id, &v.voter, &v.pilihan, v.ts)
                .map_err(|e| e.to_string())?;
        }
        Ok((import.messages.len(), baru))
    })
    .await;

    match result {
        Ok(Ok((total, baru))) => {
            log::info!("riwayat: {total} pesan dibaca, {baru} baru");
            if let Some(percent) = progress {
                shared.emit.emit(BackendEvent::HistoryProgress(percent));
            }
            shared.emit.emit(BackendEvent::Reload);
        }
        Ok(Err(e)) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Sinkronisasi riwayat: {e}"))),
        Err(e) => log::warn!("tugas riwayat terhenti: {e}"),
    }
}

type LazyHistory = whatsapp_rust::wacore::types::events::LazyHistorySync;

enum SessionEnd {
    Quit,
    Restart,
}

async fn run(
    dirs: DataDirs,
    store: SharedStore,
    emit: Emitter,
    mut commands: UnboundedReceiver<Command>,
) {
    if let Err(e) = dirs.ensure() {
        emit.emit(BackendEvent::Fatal(format!(
            "Tidak bisa membuat folder data ({}): {e}",
            dirs.root().display()
        )));
        wait_for_quit(&mut commands).await;
        return;
    }
    // Sisa dari sesi yang mati di tengah pengiriman tidak akan pernah selesai.
    if let Err(e) = db(&store, |s| s.fail_stuck_sending().map(|_| ())).await {
        log::warn!("gagal merapikan status pesan: {e}");
    }
    loop {
        match run_session(&dirs, &store, &emit, &mut commands).await {
            SessionEnd::Quit => break,
            SessionEnd::Restart => continue,
        }
    }
}

async fn wait_for_quit(commands: &mut UnboundedReceiver<Command>) {
    while let Some(command) = commands.recv().await {
        if matches!(command, Command::Quit) {
            return;
        }
    }
}

/// Menunggu pengguna memilih setelah galat fatal.
async fn after_fatal(
    dirs: &DataDirs,
    store: &SharedStore,
    emit: &Emitter,
    commands: &mut UnboundedReceiver<Command>,
    message: String,
) -> SessionEnd {
    emit.emit(BackendEvent::Fatal(message));
    while let Some(command) = commands.recv().await {
        match command {
            Command::Restart => return SessionEnd::Restart,
            Command::Quit => return SessionEnd::Quit,
            Command::Logout => match wipe_everything(dirs, store).await {
                Ok(()) => {
                    emit.emit(BackendEvent::LoggedOut {
                        message: "Sesi dan riwayat lokal sudah dihapus.".into(),
                    });
                    return SessionEnd::Restart;
                }
                Err(e) => emit.emit(BackendEvent::Notice(format!(
                    "Sesi belum bisa dihapus: {e}"
                ))),
            },
            Command::SendText { .. }
            | Command::KirimBerkas { .. }
            | Command::Mengetik { .. }
            | Command::MuatPengaturan
            | Command::SetNama(_)
            | Command::SetInfo(_)
            | Command::SetFotoProfil(_)
            | Command::HapusFotoProfil
            | Command::SetPrivasi(..)
            | Command::Reaksi { .. }
            | Command::Bintangi { .. }
            | Command::AmbilRiwayat { .. }
            | Command::TolakPanggilan { .. }
            | Command::MuatSaluran
            | Command::BukaSaluran { .. }
            | Command::Teruskan { .. }
            | Command::EditPesan { .. }
            | Command::HapusPesan { .. }
            | Command::Blokir { .. }
            | Command::KeluarGrup { .. }
            | Command::KosongkanChat { .. }
            | Command::PilihPolling { .. }
            | Command::BuatPolling { .. }
            | Command::HapusChat { .. } => emit.emit(BackendEvent::Notice(
                "Belum tersambung, pesan tidak dikirim.".into(),
            )),
            Command::MintaKodeTautan { .. } => emit.emit(BackendEvent::KodeTautanGagal(
                "Belum tersambung ke WhatsApp.".into(),
            )),
            Command::Avatars(_)
            | Command::MuatInfoChat { .. }
            | Command::UnduhMedia { .. }
            | Command::UnduhMediaProto { .. }
            | Command::AturChat { .. }
            | Command::TandaiDibaca { .. } => {}
        }
    }
    SessionEnd::Quit
}

async fn build_bot(dirs: &DataDirs, shared: &Arc<Shared>) -> Result<Bot, String> {
    let path = dirs.session_db();
    let path = path
        .to_str()
        .ok_or_else(|| "Jalur folder data memuat karakter yang tidak didukung.".to_owned())?;
    let backend = SqliteStore::open(path)
        .await
        .map_err(|e| format!("Gagal membuka database sesi: {e}"))?;

    let event_shared = shared.clone();
    // Penyambung TCP bergelombang + jejak diagnosis (lihat modul `net`).
    let transport = TokioWebSocketTransportFactory::new().with_dialer(crate::net::DialerCepat);
    Bot::builder()
        .with_backend(backend)
        .with_transport_factory(transport)
        .with_event_delivery(EventDelivery::Ordered { capacity: 1024 })
        .with_inbound_durability_hook(StoreHook {
            shared: shared.clone(),
        })
        .on_event(move |event, client| handle_event(event_shared.clone(), event, client))
        .build()
        .await
        .map_err(|e| format!("Gagal menyiapkan klien WhatsApp: {e}"))
}

struct PermintaanAvatar {
    jid: String,
    grup: bool,
    /// Grup induk komunitas (fotonya diambil lewat jalur komunitas).
    komunitas: bool,
    /// Berapa kali permintaan ini sudah gagal.
    gagal: u8,
}

/// Batas percobaan ulang satu foto yang gagal (selain karena offline).
const MAKS_GAGAL_FOTO: u8 = 3;

/// Jeda antar permintaan foto ke server, supaya tidak tampak seperti pemindaian.
const JEDA_ANTAR_FOTO: Duration = Duration::from_millis(250);
/// Jeda bila server menolak/membatasi permintaan foto.
const JEDA_SETELAH_GALAT_FOTO: Duration = Duration::from_secs(45);

/// Mengambil foto profil dari server: mencari alamatnya lalu mengunduh.
/// `Ok(None)` berarti memang tidak ada foto atau tidak boleh dilihat.
async fn ambil_foto_dari_server(
    client: &Client,
    permintaan: &PermintaanAvatar,
) -> Result<Option<Vec<u8>>, String> {
    use whatsapp_rust::http::HttpRequest;
    use whatsapp_rust::wacore::iq::contacts::ProfilePictureLookup;
    use whatsapp_rust::{ProfilePictureRequest, ProfilePictureTarget, ProfilePictureType};

    let jid: Jid = permintaan
        .jid
        .parse()
        .map_err(|e| format!("JID tidak valid: {e}"))?;
    let target = if permintaan.komunitas {
        ProfilePictureTarget::Community(&jid)
    } else if permintaan.grup {
        ProfilePictureTarget::Group(&jid)
    } else {
        ProfilePictureTarget::Contact(&jid)
    };
    let hasil = tokio::time::timeout(
        Duration::from_secs(20),
        client.pictures().lookup(ProfilePictureRequest::new(
            target,
            ProfilePictureType::Preview,
        )),
    )
    .await
    .map_err(|_| "waktu habis mencari foto".to_owned())?
    .map_err(|e| e.to_string())?;

    let ProfilePictureLookup::Found(foto) = hasil else {
        return Ok(None);
    };
    if !avatar::url_foto_aman(&foto.url) {
        return Err("alamat foto bukan milik WhatsApp".to_owned());
    }
    let respons = tokio::time::timeout(
        Duration::from_secs(20),
        client.http_client().execute(HttpRequest::get(foto.url)),
    )
    .await
    .map_err(|_| "waktu habis mengunduh foto".to_owned())?
    .map_err(|e| e.to_string())?;
    if respons.status_code == 200 && !respons.body.is_empty() {
        Ok(Some(respons.body))
    } else {
        Err(format!("unduh foto: HTTP {}", respons.status_code))
    }
}

/// Pekerja antrean foto profil. Tiap JID diambil sekali per sesi. Pekerja
/// menunggu sampai tersambung sebelum bertanya ke server (dulu permintaan
/// yang datang saat aplikasi baru dibuka langsung gagal dan tidak pernah
/// diminta lagi, sehingga foto tidak pernah muncul). Yang gagal dicoba ulang
/// beberapa kali dengan jeda.
async fn pekerja_avatar(
    client: Arc<Client>,
    emit: Emitter,
    cache: CacheFoto,
    mut online: tokio::sync::watch::Receiver<bool>,
    ulang: UnboundedSender<PermintaanAvatar>,
    mut antrean: UnboundedReceiver<PermintaanAvatar>,
) {
    let mut sudah: std::collections::HashSet<String> = std::collections::HashSet::new();
    while let Some(permintaan) = antrean.recv().await {
        if permintaan.gagal == 0 && !sudah.insert(permintaan.jid.clone()) {
            continue;
        }
        let jid = permintaan.jid.clone();
        let c = cache.clone();
        let nama = jid.clone();
        let isi = tokio::task::spawn_blocking(move || c.baca(&nama, SystemTime::now()))
            .await
            .unwrap_or(IsiCache::Belum);
        match isi {
            IsiCache::Foto(bytes) => {
                emit.emit(BackendEvent::Avatar { jid, bytes });
                continue;
            }
            IsiCache::Kosong => {
                emit.emit(BackendEvent::AvatarKosong { jid });
                continue;
            }
            IsiCache::Belum => {}
        }
        // Tunggu tersambung; selama offline permintaan tetap di antrean.
        while !*online.borrow_and_update() {
            if online.changed().await.is_err() {
                return;
            }
        }
        match ambil_foto_dari_server(&client, &permintaan).await {
            Ok(Some(bytes)) => {
                let c = cache.clone();
                let (nama, salinan) = (jid.clone(), bytes.clone());
                let _ = tokio::task::spawn_blocking(move || c.simpan(&nama, &salinan)).await;
                emit.emit(BackendEvent::Avatar { jid, bytes });
            }
            Ok(None) => {
                let c = cache.clone();
                let nama = jid.clone();
                let _ = tokio::task::spawn_blocking(move || c.simpan_kosong(&nama)).await;
                emit.emit(BackendEvent::AvatarKosong { jid });
            }
            Err(e) => {
                let gagal = permintaan.gagal + 1;
                if gagal < MAKS_GAGAL_FOTO {
                    log::info!("foto profil {jid} belum bisa diambil ({e}); dicoba lagi nanti");
                    let tx = ulang.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(JEDA_SETELAH_GALAT_FOTO * u32::from(gagal)).await;
                        let _ = tx.send(PermintaanAvatar {
                            gagal,
                            ..permintaan
                        });
                    });
                } else {
                    log::warn!("foto profil {jid} gagal diambil: {e}");
                    // Tampilkan avatar bawaan; dicoba lagi pada sesi berikutnya.
                    emit.emit(BackendEvent::AvatarKosong { jid });
                }
                // Galat sering berarti dibatasi server: beri jeda lebih panjang.
                tokio::time::sleep(JEDA_ANTAR_FOTO * 8).await;
            }
        }
        tokio::time::sleep(JEDA_ANTAR_FOTO).await;
    }
}

/// Menerapkan pengaturan chat yang diubah di ponsel (atau perangkat lain).
async fn atur_dari_ponsel(shared: &Arc<Shared>, jid: &Jid, aksi: AksiChat, waktu: i64) {
    let jid = jid.to_non_ad_string();
    let hasil = db(&shared.store, move |s| {
        let id = s.chat_kanonik(&jid)?;
        s.atur_chat(&id, aksi, waktu)
    })
    .await;
    match hasil {
        Ok(true) => shared.emit.emit(BackendEvent::Reload),
        Ok(false) => {}
        Err(e) => log::warn!("pengaturan chat gagal disimpan: {e}"),
    }
}

/// Mengubah pengaturan chat atas permintaan pengguna: dikirim ke server
/// dulu (supaya ikut berubah di ponsel), lalu disimpan lokal.
async fn atur_chat_server(
    client: Arc<Client>,
    shared: Arc<Shared>,
    chat_id: String,
    aksi: AksiChat,
) {
    if !*shared.online.borrow() {
        shared.emit.emit(BackendEvent::Notice(
            "Belum tersambung; pengaturan chat belum bisa diubah.".into(),
        ));
        return;
    }
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    let aksi_server = client.chat_actions();
    let hasil = match aksi {
        AksiChat::Arsipkan(true) => aksi_server.archive_chat(&jid, None).await,
        AksiChat::Arsipkan(false) => aksi_server.unarchive_chat(&jid, None).await,
        AksiChat::Sematkan(true) => aksi_server.pin_chat(&jid).await,
        AksiChat::Sematkan(false) => aksi_server.unpin_chat(&jid).await,
        AksiChat::Bisukan(Some(-1)) => aksi_server.mute_chat(&jid).await,
        AksiChat::Bisukan(Some(sampai)) => aksi_server.mute_chat_until(&jid, sampai * 1000).await,
        AksiChat::Bisukan(None) => aksi_server.unmute_chat(&jid).await,
        AksiChat::TandaiDibaca(dibaca) => aksi_server.mark_chat_as_read(&jid, dibaca, None).await,
    };
    match hasil {
        Ok(()) => {
            let sekarang = now_secs();
            let id = chat_id.clone();
            match db(&shared.store, move |s| s.atur_chat(&id, aksi, sekarang)).await {
                Ok(_) => shared.emit.emit(BackendEvent::Reload),
                Err(e) => log::warn!("pengaturan chat gagal disimpan: {e}"),
            }
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Pengaturan chat gagal dikirim ke WhatsApp: {e}"
        ))),
    }
}

/// Memilih jawaban polling (pilihan kosong mencabut suara).
async fn pilih_polling(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    pilihan: Vec<String>,
) {
    if !harus_online(&shared) {
        return;
    }
    let (chat, id) = (target.chat_id.clone(), target.msg_id.clone());
    let rahasia = db(&shared.store, move |s| s.polling(&chat, &id)).await;
    let Ok(Some((creator, secret, _))) = rahasia else {
        shared.emit.emit(BackendEvent::Notice(
            "Kunci polling ini tidak tersimpan di RustWA (polling lama), jadi pilih lewat ponsel."
                .into(),
        ));
        return;
    };
    let (Ok(chat_jid), Ok(creator)) = (target.chat_id.parse::<Jid>(), creator.parse::<Jid>())
    else {
        return;
    };
    match client
        .polls()
        .vote_raw(chat_jid, &target.msg_id, &creator, &secret, &pilihan)
        .await
    {
        Ok(_) => {
            let ts = now_secs();
            let simpan = db(&shared.store, move |s| {
                s.set_suara(&target.chat_id, &target.msg_id, SENDER_SAYA, &pilihan, ts)
            })
            .await;
            if simpan.is_ok() {
                shared.emit.emit(BackendEvent::Reload);
            }
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Pilihan polling gagal dikirim: {e}"
        ))),
    }
}

/// Membuat polling baru di sebuah chat.
async fn buat_polling(
    client: Arc<Client>,
    shared: Arc<Shared>,
    chat_id: String,
    pertanyaan: String,
    pilihan: Vec<String>,
    banyak: bool,
) {
    if !harus_online(&shared) {
        return;
    }
    let (Some(kind), Ok(jid)) = (ChatKind::from_jid(&chat_id), chat_id.parse::<Jid>()) else {
        return;
    };
    let jumlah = if banyak { pilihan.len() as u32 } else { 1 };
    let dibuat = match client
        .polls()
        .create(jid, pertanyaan.trim(), &pilihan, jumlah)
        .await
    {
        Ok(d) => d,
        Err(e) => {
            shared
                .emit
                .emit(BackendEvent::Notice(format!("Polling gagal dikirim: {e}")));
            return;
        }
    };
    let (hasil, creator, secret) = dibuat.into_parts();
    let message = ChatMessage {
        id: hasil.message_id.as_str().to_owned(),
        chat_id: chat_id.clone(),
        sender: SENDER_SAYA.to_owned(),
        from_me: true,
        timestamp: now_secs(),
        status: MessageStatus::Terkirim,
        media: Some(Box::new(crate::model::InfoMedia {
            jenis: crate::model::JenisMedia::Polling,
            nama: Some(pertanyaan.trim().to_owned()),
            detail: Some(pilihan.join("\n")),
            detik: jumlah,
            ..Default::default()
        })),
        ..Default::default()
    };
    let item = NewMessage {
        message: message.clone(),
        kind,
        read: true,
        media_proto: None,
    };
    let creator = creator.to_non_ad_string();
    let secret = secret.as_bytes().to_vec();
    let simpan = db(&shared.store, move |s| {
        s.insert_message(&item)?;
        s.set_polling(&item.message.chat_id, &item.message.id, &creator, &secret)
    })
    .await;
    match simpan {
        Ok(()) => shared.emit.emit(BackendEvent::Message { message, kind }),
        Err(e) => log::warn!("polling terkirim tetapi gagal disimpan: {e}"),
    }
}

/// Chat dihapus (`simpan_bintang: None`) atau dikosongkan dari ponsel,
/// sampai pesan pada detik `sampai` (semua bila tidak disebut).
async fn hapus_dari_ponsel(
    shared: &Arc<Shared>,
    jid: &Jid,
    sampai: Option<i64>,
    simpan_bintang: Option<bool>,
) {
    let jid = jid.to_non_ad_string();
    let hasil = db(&shared.store, move |s| {
        let id = s.chat_kanonik(&jid)?;
        match simpan_bintang {
            None => s.hapus_chat(&id, sampai),
            Some(simpan) => Ok(s.kosongkan_chat(&id, sampai, simpan)? > 0),
        }
    })
    .await;
    match hasil {
        Ok(true) => shared.emit.emit(BackendEvent::Reload),
        Ok(false) => {}
        Err(e) => log::warn!("penghapusan chat dari ponsel gagal disimpan: {e}"),
    }
}

/// Memuat info chat untuk panel info: info (about) dan status blokir
/// kontak, atau deskripsi dan anggota grup. Anggota grup disimpan supaya
/// subjudul header tetap ada saat tidak tersambung.
async fn muat_info_chat(client: Arc<Client>, shared: Arc<Shared>, chat_id: String) {
    if !*shared.online.borrow() {
        return;
    }
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    let mut info = crate::model::InfoChat {
        chat_id: chat_id.clone(),
        ..Default::default()
    };
    if chat_id.ends_with("@g.us") {
        let m = match client.groups().fetch_metadata(&jid).await {
            Ok(m) => m,
            Err(e) => {
                log::warn!("info grup gagal dimuat: {e}");
                return;
            }
        };
        use whatsapp_rust::ParticipantType;
        let mut alias = Vec::new();
        for p in &m.participants {
            let peran = match p.participant_type {
                ParticipantType::SuperAdmin => crate::model::PeranAnggota::Pembuat,
                ParticipantType::Admin => crate::model::PeranAnggota::Admin,
                _ => crate::model::PeranAnggota::Anggota,
            };
            let lid = p
                .lid
                .as_ref()
                .or(Some(&p.jid).filter(|j| j.is_lid()))
                .map(|j| j.to_non_ad_string());
            let pn = p
                .phone_number
                .as_ref()
                .or(Some(&p.jid).filter(|j| !j.is_lid()))
                .map(|j| j.to_non_ad_string());
            if let (Some(lid), Some(pn)) = (&lid, &pn) {
                alias.push((lid.clone(), pn.clone()));
            }
            info.anggota.push(crate::model::AnggotaGrup {
                // Nomor bila diketahui, supaya cocok dengan buku nama.
                jid: pn.or(lid).unwrap_or_else(|| p.jid.to_non_ad_string()),
                peran,
            });
        }
        info.deskripsi = m.description.filter(|d| !d.trim().is_empty());
        info.dibuat = m.creation_time.map(|t| t as i64);
        info.pembuat = m
            .creator_pn
            .as_ref()
            .or(m.creator.as_ref())
            .map(|j| j.to_non_ad_string());
        info.hanya_admin = m.is_announcement;
        let anggota = info.anggota.clone();
        let subjek = m.subject.clone();
        let id = chat_id.clone();
        let emit = shared.emit.clone();
        let simpan = db(&shared.store, move |s| {
            announce_aliases(s, &emit, alias)?;
            if let Some(subjek) = subjek.as_deref() {
                s.offer_name(&id, subjek, crate::model::NameSource::Resmi)?;
            }
            s.set_anggota(&id, &anggota)
        })
        .await;
        if let Err(e) = simpan {
            log::warn!("anggota grup gagal disimpan: {e}");
        }
    } else {
        match client
            .contacts()
            .get_user_info(std::slice::from_ref(&jid))
            .await
        {
            Ok(hasil) => {
                if let Some(u) = hasil.into_values().next() {
                    info.info = u.status.filter(|s| !s.trim().is_empty());
                    info.bisnis = u.is_business;
                }
            }
            Err(e) => log::warn!("info kontak gagal dimuat: {e}"),
        }
        info.diblokir = client.blocking().is_blocked(&jid).await.ok();
    }
    shared.emit.emit(BackendEvent::InfoChat(info));
}

async fn blokir(client: Arc<Client>, shared: Arc<Shared>, jid: String, ya: bool) {
    if !harus_online(&shared) {
        return;
    }
    let Ok(target) = jid.parse::<Jid>() else {
        return;
    };
    let hasil = if ya {
        client.blocking().block(&target).await
    } else {
        client.blocking().unblock(&target).await
    };
    match hasil {
        Ok(()) => {
            shared.emit.emit(BackendEvent::Kabar(if ya {
                "Kontak diblokir".into()
            } else {
                "Blokir kontak dibuka".into()
            }));
            muat_info_chat(client, shared, jid).await;
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Gagal {} kontak: {e}",
            if ya { "memblokir" } else { "membuka blokir" }
        ))),
    }
}

async fn keluar_grup(client: Arc<Client>, shared: Arc<Shared>, chat_id: String) {
    if !harus_online(&shared) {
        return;
    }
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    match client.groups().leave(jid).await {
        Ok(()) => {
            let id = chat_id.clone();
            let _ = db(&shared.store, move |s| s.set_anggota(&id, &[])).await;
            shared
                .emit
                .emit(BackendEvent::Kabar("Anda keluar dari grup".into()));
            shared.emit.emit(BackendEvent::Reload);
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Gagal keluar dari grup: {e}"))),
    }
}

/// Mengosongkan (`simpan_bintang: Some`) atau menghapus (`None`) chat:
/// dikirim ke server dulu supaya ikut di ponsel, lalu dihapus lokal.
async fn kosongkan_chat(
    client: Arc<Client>,
    shared: Arc<Shared>,
    chat_id: String,
    simpan_bintang: Option<bool>,
) {
    if !harus_online(&shared) {
        return;
    }
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    let id = chat_id.clone();
    let terakhir = db(&shared.store, move |s| s.pesan_jangkar(&id, true))
        .await
        .ok()
        .flatten()
        .map(|(_, _, ts)| ts);
    let rentang = terakhir.map(|ts| whatsapp_rust::message_range(ts, None, std::iter::empty()));
    let aksi = client.chat_actions();
    let hasil = match simpan_bintang {
        None => aksi.delete_chat(&jid, true, rentang).await,
        Some(simpan) => {
            use whatsapp_rust::{ClearChatOptions, MediaDeletion, StarredMessages};
            let opsi = ClearChatOptions::default()
                .with_media(MediaDeletion::Delete)
                .with_starred_messages(if simpan {
                    StarredMessages::Keep
                } else {
                    StarredMessages::Delete
                });
            aksi.clear_chat_with_options(&jid, opsi, rentang).await
        }
    };
    if let Err(e) = hasil {
        shared.emit.emit(BackendEvent::Notice(format!(
            "Chat gagal {} di WhatsApp: {e}",
            if simpan_bintang.is_some() {
                "dikosongkan"
            } else {
                "dihapus"
            }
        )));
        return;
    }
    let hasil = db(&shared.store, move |s| match simpan_bintang {
        None => s.hapus_chat(&chat_id, terakhir),
        Some(simpan) => Ok(s.kosongkan_chat(&chat_id, terakhir, simpan)? > 0),
    })
    .await;
    match hasil {
        Ok(_) => shared.emit.emit(BackendEvent::Reload),
        Err(e) => log::warn!("chat gagal dihapus lokal: {e}"),
    }
}

/// Mengirim tanda "dibaca" (centang biru) untuk pesan yang baru dibaca.
/// Di grup, tanda dikirim per pengirim.
async fn kirim_tanda_baca(client: Arc<Client>, chat_id: String, pesan: Vec<(String, String)>) {
    let Ok(chat) = chat_id.parse::<Jid>() else {
        return;
    };
    let grup = chat_id.ends_with("@g.us");
    let mut per_pengirim: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (pengirim, id) in pesan {
        per_pengirim
            .entry(if grup { pengirim } else { String::new() })
            .or_default()
            .push(id);
    }
    for (pengirim, ids) in per_pengirim {
        let pengirim_jid = if grup {
            match pengirim.parse::<Jid>() {
                Ok(j) => Some(j),
                Err(_) => continue,
            }
        } else {
            None
        };
        for potong in ids.chunks(50) {
            let refs: Vec<&str> = potong.iter().map(String::as_str).collect();
            if let Err(e) = client
                .mark_as_read(&chat, pengirim_jid.as_ref(), &refs)
                .await
            {
                log::info!("tanda dibaca belum terkirim: {e}");
            }
        }
    }
}

/// Panggilan berhenti berdering: lupakan dan kabari UI.
fn selesai_panggilan(shared: &Shared, call_id: &str) {
    shared
        .panggilan
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(call_id);
    shared.emit.emit(BackendEvent::PanggilanSelesai {
        call_id: call_id.to_owned(),
    });
}

async fn catat_panggilan(
    shared: &Arc<Shared>,
    call_id: String,
    peer: String,
    ts: i64,
    video: bool,
    status: StatusPanggilan,
) {
    let catatan = CatatanPanggilan {
        call_id,
        peer,
        ts,
        video,
        status,
    };
    if let Ok(true) = db(&shared.store, move |s| s.catat_panggilan(&catatan)).await {
        shared.emit.emit(BackendEvent::PanggilanBerubah);
    }
}

async fn tolak_panggilan(client: Arc<Client>, shared: Arc<Shared>, call_id: String) {
    let data = shared
        .panggilan
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&call_id)
        .cloned();
    let Some((lawan, pembuat)) = data else {
        selesai_panggilan(&shared, &call_id);
        return;
    };
    match client.voip().reject_call(&call_id, &lawan, &pembuat).await {
        Ok(()) => {
            selesai_panggilan(&shared, &call_id);
            catat_panggilan(
                &shared,
                call_id,
                lawan.to_non_ad_string(),
                now_secs(),
                false,
                StatusPanggilan::Ditolak,
            )
            .await;
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Panggilan gagal ditolak: {e}"
        ))),
    }
}

async fn muat_saluran(client: Arc<Client>, shared: Arc<Shared>) {
    if !harus_online(&shared) {
        return;
    }
    match client.newsletter().list_subscribed().await {
        Ok(daftar) => {
            let saluran_url: Vec<(String, Option<String>)> = daftar
                .iter()
                .map(|n| {
                    (
                        n.jid.to_non_ad_string(),
                        n.preview_url.clone().or_else(|| n.picture_url.clone()),
                    )
                })
                .collect();
            let saluran = daftar
                .into_iter()
                .map(|n| crate::model::Saluran {
                    jid: n.jid.to_non_ad_string(),
                    nama: n.name,
                    deskripsi: n.description.filter(|d| !d.trim().is_empty()),
                    pengikut: n.subscriber_count,
                })
                .collect();
            let gambar: Vec<(String, String)> = daftar_url(&saluran_url);
            shared.emit.emit(BackendEvent::DaftarSaluran(saluran));
            // Foto saluran diambil dari alamat pratinjau yang diberikan server.
            for (jid, url) in gambar {
                if let Some(bytes) = unduh_url_foto(&client, &url).await {
                    shared.emit.emit(BackendEvent::Avatar { jid, bytes });
                }
                tokio::time::sleep(JEDA_ANTAR_FOTO).await;
            }
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Saluran belum bisa dimuat: {e}"
        ))),
    }
}

/// (jid, url) untuk saluran yang punya alamat foto.
fn daftar_url(daftar: &[(String, Option<String>)]) -> Vec<(String, String)> {
    daftar
        .iter()
        .filter_map(|(j, u)| u.clone().map(|u| (j.clone(), u)))
        .collect()
}

/// Mengunduh foto dari alamat milik WhatsApp (foto saluran).
async fn unduh_url_foto(client: &Client, url: &str) -> Option<Vec<u8>> {
    use whatsapp_rust::http::HttpRequest;
    if !avatar::url_foto_aman(url) {
        return None;
    }
    let r = tokio::time::timeout(
        Duration::from_secs(20),
        client
            .http_client()
            .execute(HttpRequest::get(url.to_owned())),
    )
    .await
    .ok()?
    .ok()?;
    (r.status_code == 200 && !r.body.is_empty()).then_some(r.body)
}

async fn buka_saluran(client: Arc<Client>, shared: Arc<Shared>, jid: String) {
    if !harus_online(&shared) {
        return;
    }
    let Ok(j) = jid.parse::<Jid>() else {
        return;
    };
    // Info lengkap (jumlah pengikut) hanya ada di metadata per saluran.
    if let Ok(n) = client.newsletter().get_metadata(&j).await {
        shared
            .emit
            .emit(BackendEvent::InfoSaluran(crate::model::Saluran {
                jid: jid.clone(),
                nama: n.name,
                deskripsi: n.description.filter(|d| !d.trim().is_empty()),
                pengikut: n.subscriber_count,
            }));
    }
    match client.newsletter().get_messages(j, 40, None).await {
        Ok(daftar) => {
            let pesan = daftar
                .into_iter()
                .filter_map(|m| {
                    let isi = convert::isi_pesan(m.message.as_ref()?)?;
                    Some(crate::model::PesanSaluran {
                        id: m.server_id,
                        ts: i64::try_from(m.timestamp).unwrap_or(0),
                        teks: isi.teks,
                        media: isi.media,
                        proto: isi.proto,
                    })
                })
                .collect();
            shared.emit.emit(BackendEvent::PesanSaluran { jid, pesan });
        }
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Kiriman saluran belum bisa dimuat: {e}"
        ))),
    }
}

/// Jumlah lampiran yang boleh diunduh bersamaan.
const UNDUHAN_SEREMPAK: usize = 3;

/// Mengunduh lampiran sebuah pesan (atau memakai salinan yang sudah ada di
/// disk) lalu mengabari UI. Foto dan stiker juga didekode di sini supaya UI
/// tidak tersendat.
async fn unduh_media(
    client: Arc<Client>,
    shared: Arc<Shared>,
    dir: std::path::PathBuf,
    chat_id: String,
    msg_id: String,
    buka: bool,
    dari_ui: Option<(crate::model::JenisMedia, Vec<u8>)>,
) {
    let kunci = (chat_id.clone(), msg_id.clone());
    let baru = shared
        .media_jalan
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(kunci.clone());
    if !baru {
        return;
    }
    let hasil = unduh_media_inti(&client, &shared, &dir, &chat_id, &msg_id, dari_ui).await;
    shared
        .media_jalan
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&kunci);
    let hasil = hasil.unwrap_or_else(|e| {
        log::warn!("lampiran {msg_id} gagal diunduh: {e}");
        crate::media::HasilMedia::Gagal(e)
    });
    if buka
        && let crate::media::HasilMedia::Gambar { berkas, .. }
        | crate::media::HasilMedia::Berkas(berkas) = &hasil
        && let Err(e) = buka_dengan_aplikasi(berkas)
    {
        shared.emit.emit(BackendEvent::Notice(format!(
            "Berkas tidak bisa dibuka: {e}"
        )));
    }
    shared.emit.emit(BackendEvent::Media {
        chat_id,
        msg_id,
        hasil,
    });
}

async fn unduh_media_inti(
    client: &Arc<Client>,
    shared: &Arc<Shared>,
    dir: &std::path::Path,
    chat_id: &str,
    msg_id: &str,
    dari_ui: Option<(crate::model::JenisMedia, Vec<u8>)>,
) -> Result<crate::media::HasilMedia, String> {
    use crate::media::{self, HasilMedia};
    use crate::model::JenisMedia;
    use whatsapp_rust::download::Downloadable;
    use whatsapp_rust::waproto::protobuf::Message as _;

    // Pesan lampiran dari UI (kiriman saluran, tidak tersimpan) atau dari
    // penyimpanan (chat dan status).
    let (jenis, proto) = match dari_ui {
        Some(x) => x,
        None => {
            let (c, m) = (chat_id.to_owned(), msg_id.to_owned());
            db(&shared.store, move |s| s.media_proto(&c, &m))
                .await?
                .ok_or_else(|| {
                    "Lampiran ini tidak bisa diunduh: pesan tersimpan sebelum RustWA \
                     mendukung lampiran. Pakai ⋮ → Perbarui pesan dari ponsel."
                        .to_owned()
                })?
        }
    };
    let pesan =
        wa::Message::decode_from_slice(&proto).map_err(|e| format!("data lampiran rusak: {e}"))?;

    let (sumber, mime, nama, ukuran): (&dyn Downloadable, Option<&str>, Option<&str>, u64) =
        if let Some(x) = pesan.image_message.as_option() {
            (x, x.mimetype.as_deref(), None, x.file_length.unwrap_or(0))
        } else if let Some(x) = pesan.video_message.as_option() {
            (x, x.mimetype.as_deref(), None, x.file_length.unwrap_or(0))
        } else if let Some(x) = pesan.audio_message.as_option() {
            (x, x.mimetype.as_deref(), None, x.file_length.unwrap_or(0))
        } else if let Some(x) = pesan.document_message.as_option() {
            (
                x,
                x.mimetype.as_deref(),
                x.file_name.as_deref(),
                x.file_length.unwrap_or(0),
            )
        } else if let Some(x) = pesan.sticker_message.as_option() {
            (x, x.mimetype.as_deref(), None, x.file_length.unwrap_or(0))
        } else {
            return Err("jenis lampiran ini tidak bisa diunduh".to_owned());
        };
    if ukuran > media::MAKS_UNDUH {
        return Err(format!(
            "berkas terlalu besar ({}); buka di ponsel",
            crate::model::ukuran_berkas(ukuran)
        ));
    }
    let ext = media::ekstensi(jenis, mime, nama);
    let berkas = media::lokasi_berkas(dir, chat_id, msg_id, &ext);

    if !berkas.exists() {
        // Tunggu tersambung; unduhan butuh server.
        let mut online = shared.online.subscribe();
        while !*online.borrow_and_update() {
            if online.changed().await.is_err() {
                return Err("sesi berakhir".to_owned());
            }
        }
        let _izin = shared
            .media_izin
            .acquire()
            .await
            .map_err(|_| "sesi berakhir".to_owned())?;
        std::fs::create_dir_all(dir).map_err(|e| format!("folder lampiran: {e}"))?;
        let sementara = berkas.with_extension(format!("{ext}.part"));
        let tulis =
            std::fs::File::create(&sementara).map_err(|e| format!("menulis berkas: {e}"))?;
        let hasil = tokio::time::timeout(
            Duration::from_secs(300),
            client.download_to_writer(sumber, tulis, Default::default()),
        )
        .await;
        match hasil {
            Ok(Ok(f)) => {
                drop(f);
                std::fs::rename(&sementara, &berkas)
                    .map_err(|e| format!("menyimpan berkas: {e}"))?;
            }
            Ok(Err(e)) => {
                let _ = std::fs::remove_file(&sementara);
                return Err(format!("unduhan gagal: {e}"));
            }
            Err(_) => {
                let _ = std::fs::remove_file(&sementara);
                return Err("waktu habis mengunduh".to_owned());
            }
        }
    }

    match jenis {
        JenisMedia::Gambar | JenisMedia::Stiker => {
            let sisi = if jenis == JenisMedia::Stiker {
                media::SISI_STIKER
            } else {
                media::SISI_GAMBAR
            };
            let path = berkas.clone();
            tokio::task::spawn_blocking(move || {
                let bytes = std::fs::read(&path).map_err(|e| format!("membaca berkas: {e}"))?;
                if jenis == JenisMedia::Stiker
                    && let Ok(Some((lebar, tinggi, bingkai))) =
                        media::dekode_animasi(&bytes, media::SISI_ANIMASI)
                {
                    return Ok(HasilMedia::Animasi {
                        lebar,
                        tinggi,
                        bingkai,
                        berkas: path,
                    });
                }
                let d = avatar::dekode_gambar(&bytes, sisi)?;
                Ok(HasilMedia::Gambar {
                    lebar: d.lebar,
                    tinggi: d.tinggi,
                    rgba: d.rgba,
                    berkas: path,
                })
            })
            .await
            .map_err(|e| format!("tugas dekode terhenti: {e}"))?
        }
        _ => Ok(HasilMedia::Berkas(berkas)),
    }
}

/// Membuka berkas dengan aplikasi bawaan sistem.
fn buka_dengan_aplikasi(berkas: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        // `explorer <berkas>` membuka dengan aplikasi yang terdaftar untuk
        // ekstensinya, tanpa melewati cmd (aman dari karakter khusus).
        std::process::Command::new("explorer")
            .arg(berkas)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(berkas)
            .spawn()
            .map(|_| ())
    }
}

/// Menghapus sesi dan riwayat lokal. Penanda ditulis dulu dan baru dicabut
/// setelah keduanya berhasil, sehingga bila proses mati di tengah jalan atau
/// berkas masih terkunci, penghapusan diselesaikan saat aplikasi dibuka lagi.
async fn wipe_everything(dirs: &DataDirs, store: &SharedStore) -> Result<(), String> {
    paths::set_pending_wipe(dirs).map_err(|e| format!("tidak bisa menulis penanda: {e}"))?;
    let d = dirs.clone();
    tokio::task::spawn_blocking(move || {
        paths::wipe_session_files(&d, 10, Duration::from_millis(300))
    })
    .await
    .map_err(|e| format!("tugas penghapusan terhenti: {e}"))?
    .map_err(|e| format!("berkas sesi masih terkunci atau tidak bisa dihapus ({e})"))?;
    db(store, |s| s.clear_all()).await?;
    // Foto profil dan lampiran juga data pribadi; hapus bersama riwayat (sebisanya).
    for folder in [dirs.photo_dir(), dirs.media_dir()] {
        if let Err(e) = std::fs::remove_dir_all(&folder)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("{} belum bisa dihapus: {e}", folder.display());
        }
    }
    paths::clear_pending_wipe(dirs).map_err(|e| format!("tidak bisa mencabut penanda: {e}"))?;
    Ok(())
}

async fn run_session(
    dirs: &DataDirs,
    store: &SharedStore,
    emit: &Emitter,
    commands: &mut UnboundedReceiver<Command>,
) -> SessionEnd {
    emit.emit(BackendEvent::Starting);

    if paths::has_pending_wipe(dirs)
        && let Err(e) = wipe_everything(dirs, store).await
    {
        return after_fatal(
            dirs,
            store,
            emit,
            commands,
            format!(
                "Logout sebelumnya belum selesai dan berkas sesi masih terkunci: {e}. \
                     Tutup semua jendela aplikasi ini lalu buka lagi."
            ),
        )
        .await;
    }

    let shared = Arc::new(Shared {
        store: store.clone(),
        emit: emit.clone(),
        logged_out: AtomicBool::new(false),
        last_group_refresh: AtomicI64::new(0),
        own: std::sync::Mutex::new(Vec::new()),
        alias_berjalan: AtomicBool::new(false),
        alias_terakhir: AtomicI64::new(0),
        alias_ulang: AtomicBool::new(false),
        online: tokio::sync::watch::Sender::new(false),
        media_jalan: std::sync::Mutex::new(std::collections::HashSet::new()),
        media_izin: tokio::sync::Semaphore::new(UNDUHAN_SEREMPAK),
        panggilan: std::sync::Mutex::new(std::collections::HashMap::new()),
    });

    let bot = match build_bot(dirs, &shared).await {
        Ok(bot) => bot,
        Err(message) => return after_fatal(dirs, store, emit, commands, message).await,
    };
    let client = bot.client();
    shared.refresh_own(&client);
    let paired = client
        .persistence_manager()
        .get_device_snapshot()
        .pn
        .is_some();
    let mut handle = bot.spawn();
    emit.emit(BackendEvent::Ready { paired });

    let mut sends: JoinSet<()> = JoinSet::new();
    // Pekerja foto profil hidup selama sesi dan dihentikan bersama `sends`.
    let (avatar_tx, avatar_rx) = unbounded_channel();
    sends.spawn(pekerja_avatar(
        client.clone(),
        emit.clone(),
        CacheFoto::new(dirs.photo_dir()),
        shared.online.subscribe(),
        avatar_tx.clone(),
        avatar_rx,
    ));
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Avatars(daftar)) => {
                    for (jid, grup) in daftar {
                        let komunitas = grup && {
                            let j = jid.clone();
                            db(&shared.store, move |s| s.adalah_komunitas(&j)).await.unwrap_or(false)
                        };
                        let _ = avatar_tx.send(PermintaanAvatar { jid, grup, komunitas, gagal: 0 });
                    }
                }
                Some(Command::SendText { chat_id, text, balasan }) => {
                    queue_send(&client, &shared, &mut sends, chat_id, text, balasan).await;
                }
                Some(Command::Mengetik { chat_id, aktif }) => {
                    if *shared.online.borrow()
                        && let Ok(jid) = chat_id.parse::<Jid>()
                    {
                        let c = client.clone();
                        sends.spawn(async move {
                            let cs = c.chatstate();
                            let _ = if aktif {
                                cs.send_composing(&jid).await
                            } else {
                                cs.send_paused(&jid).await
                            };
                        });
                    }
                }
                Some(Command::MuatPengaturan) => {
                    sends.spawn(muat_pengaturan(client.clone(), shared.clone()));
                }
                Some(Command::SetNama(nama)) => {
                    sends.spawn(ubah_profil(client.clone(), shared.clone(), UbahProfil::Nama(nama)));
                }
                Some(Command::SetInfo(info)) => {
                    sends.spawn(ubah_profil(client.clone(), shared.clone(), UbahProfil::Info(info)));
                }
                Some(Command::SetFotoProfil(path)) => {
                    sends.spawn(ubah_profil(client.clone(), shared.clone(), UbahProfil::Foto(Some(path))));
                }
                Some(Command::HapusFotoProfil) => {
                    sends.spawn(ubah_profil(client.clone(), shared.clone(), UbahProfil::Foto(None)));
                }
                Some(Command::SetPrivasi(k, v)) => {
                    sends.spawn(ubah_privasi(client.clone(), shared.clone(), k, v));
                }
                Some(Command::KirimBerkas { chat_id, path, keterangan, balasan }) => {
                    sends.spawn(kirim_berkas(
                        client.clone(),
                        shared.clone(),
                        dirs.media_dir(),
                        chat_id,
                        path,
                        keterangan,
                        balasan,
                    ));
                }
                Some(Command::Reaksi { target, emoji }) => {
                    sends.spawn(kirim_reaksi(client.clone(), shared.clone(), target, emoji));
                }
                Some(Command::TolakPanggilan { call_id }) => {
                    sends.spawn(tolak_panggilan(client.clone(), shared.clone(), call_id));
                }
                Some(Command::MuatSaluran) => {
                    sends.spawn(muat_saluran(client.clone(), shared.clone()));
                }
                Some(Command::BukaSaluran { jid }) => {
                    sends.spawn(buka_saluran(client.clone(), shared.clone(), jid));
                }
                Some(Command::AmbilRiwayat { chat_id, terbaru }) => {
                    sends.spawn(ambil_riwayat(client.clone(), shared.clone(), chat_id, terbaru));
                }
                Some(Command::Bintangi { target, ya }) => {
                    sends.spawn(bintangi(client.clone(), shared.clone(), target, ya));
                }
                Some(Command::Teruskan { target, ke }) => {
                    sends.spawn(teruskan(client.clone(), shared.clone(), target, ke));
                }
                Some(Command::EditPesan { target, text }) => {
                    sends.spawn(edit_pesan(client.clone(), shared.clone(), target, text));
                }
                Some(Command::HapusPesan { target, untuk_semua, ts }) => {
                    sends.spawn(hapus_pesan(client.clone(), shared.clone(), target, untuk_semua, ts));
                }
                Some(Command::MintaKodeTautan { nomor }) => {
                    let (client, shared) = (client.clone(), shared.clone());
                    sends.spawn(async move {
                        let opsi = whatsapp_rust::pair_code::PairCodeOptions {
                            phone_number: nomor,
                            ..Default::default()
                        };
                        let kabar = match client.pair_with_code(opsi).await {
                            Ok(kode) => BackendEvent::KodeTautan(kode),
                            Err(e) => BackendEvent::KodeTautanGagal(e.to_string()),
                        };
                        shared.emit.emit(kabar);
                    });
                }
                Some(Command::PilihPolling { target, pilihan }) => {
                    sends.spawn(pilih_polling(client.clone(), shared.clone(), target, pilihan));
                }
                Some(Command::BuatPolling { chat_id, pertanyaan, pilihan, banyak }) => {
                    sends.spawn(buat_polling(
                        client.clone(),
                        shared.clone(),
                        chat_id,
                        pertanyaan,
                        pilihan,
                        banyak,
                    ));
                }
                Some(Command::MuatInfoChat { chat_id }) => {
                    sends.spawn(muat_info_chat(client.clone(), shared.clone(), chat_id));
                }
                Some(Command::Blokir { jid, ya }) => {
                    sends.spawn(blokir(client.clone(), shared.clone(), jid, ya));
                }
                Some(Command::KeluarGrup { chat_id }) => {
                    sends.spawn(keluar_grup(client.clone(), shared.clone(), chat_id));
                }
                Some(Command::KosongkanChat { chat_id, simpan_bintang }) => {
                    sends.spawn(kosongkan_chat(
                        client.clone(),
                        shared.clone(),
                        chat_id,
                        Some(simpan_bintang),
                    ));
                }
                Some(Command::HapusChat { chat_id }) => {
                    sends.spawn(kosongkan_chat(client.clone(), shared.clone(), chat_id, None));
                }
                Some(Command::AturChat { chat_id, aksi }) => {
                    sends.spawn(atur_chat_server(client.clone(), shared.clone(), chat_id, aksi));
                }
                Some(Command::TandaiDibaca { chat_id, pesan }) => {
                    sends.spawn(kirim_tanda_baca(client.clone(), chat_id, pesan));
                }
                Some(Command::UnduhMedia { chat_id, msg_id, buka }) => {
                    sends.spawn(unduh_media(
                        client.clone(),
                        shared.clone(),
                        dirs.media_dir(),
                        chat_id,
                        msg_id,
                        buka,
                        None,
                    ));
                }
                Some(Command::UnduhMediaProto { chat_id, msg_id, jenis, proto, buka }) => {
                    sends.spawn(unduh_media(
                        client.clone(),
                        shared.clone(),
                        dirs.media_dir(),
                        chat_id,
                        msg_id,
                        buka,
                        Some((jenis, proto)),
                    ));
                }
                Some(Command::Logout) => {
                    sends.abort_all();
                    let released = client.store_release();
                    let report = client.logout().await;
                    log::info!("logout: deregistrasi {:?}", report.deregistration);
                    drop(client);
                    let _ = tokio::time::timeout(Duration::from_secs(15), &mut handle).await;
                    drop(handle);
                    let _ = tokio::time::timeout(Duration::from_secs(10), released.wait()).await;
                    return finish_logout(dirs, store, emit, commands,
                        "Anda sudah keluar. Sesi dan riwayat lokal sudah dihapus.".into()).await;
                }
                Some(Command::Restart) => {
                    sends.abort_all();
                    stop_session(handle, client).await;
                    return SessionEnd::Restart;
                }
                Some(Command::Quit) | None => {
                    sends.abort_all();
                    stop_session(handle, client).await;
                    return SessionEnd::Quit;
                }
            },
            outcome = &mut handle => {
                sends.abort_all();
                if shared.logged_out.load(Ordering::Acquire) {
                    let released = client.store_release();
                    drop(client);
                    drop(handle);
                    let _ = tokio::time::timeout(Duration::from_secs(10), released.wait()).await;
                    return finish_logout(dirs, store, emit, commands, pesan_logout_dari_server()).await;
                }
                drop(client);
                return after_fatal(dirs, store, emit, commands,
                    format!("Sambungan ke WhatsApp berhenti ({outcome:?}). \
                             Tekan \"Coba lagi\" untuk memulai ulang.")).await;
            },
            Some(_) = sends.join_next(), if !sends.is_empty() => {}
        }
    }
}

async fn finish_logout(
    dirs: &DataDirs,
    store: &SharedStore,
    emit: &Emitter,
    commands: &mut UnboundedReceiver<Command>,
    message: String,
) -> SessionEnd {
    match wipe_everything(dirs, store).await {
        Ok(()) => {
            emit.emit(BackendEvent::LoggedOut { message });
            SessionEnd::Restart
        }
        Err(e) => after_fatal(
            dirs,
            store,
            emit,
            commands,
            format!(
                "Anda sudah keluar dari akun, tetapi berkas sesi lokal belum bisa dihapus: {e}. \
                     Tutup aplikasi lalu buka lagi; penghapusan akan diselesaikan otomatis."
            ),
        )
        .await,
    }
}

async fn stop_session(handle: BotHandle, client: Arc<Client>) {
    let released = client.store_release();
    drop(client);
    let _ = tokio::time::timeout(Duration::from_secs(15), handle.shutdown()).await;
    let _ = tokio::time::timeout(Duration::from_secs(10), released.wait()).await;
}

/// Menyimpan pesan keluar (status "mengirim") lalu mengirimnya di tugas
/// terpisah, supaya loop perintah tetap tanggap dan urutan tampilan terjaga.
fn ke_privasi_pustaka(
    k: crate::pengaturan::KategoriPrivasi,
) -> whatsapp_rust::wacore::iq::privacy::PrivacyCategory {
    use crate::pengaturan::KategoriPrivasi as K;
    use whatsapp_rust::wacore::iq::privacy::PrivacyCategory as P;
    match k {
        K::TerakhirDilihat => P::Last,
        K::Online => P::Online,
        K::FotoProfil => P::Profile,
        K::Info => P::Status,
        K::TambahGrup => P::GroupAdd,
        K::TandaBaca => P::ReadReceipts,
        K::Panggilan => P::CallAdd,
    }
}

fn nilai_ke_pustaka(
    v: crate::pengaturan::NilaiPrivasi,
) -> whatsapp_rust::wacore::iq::privacy::PrivacyValue {
    use crate::pengaturan::NilaiPrivasi as N;
    use whatsapp_rust::wacore::iq::privacy::PrivacyValue as P;
    match v {
        N::Semua => P::All,
        N::Kontak => P::Contacts,
        N::KontakKecuali => P::ContactBlacklist,
        N::TidakAda => P::None,
        N::SamaDenganTerakhirDilihat => P::MatchLastSeen,
        N::Dikenal => P::Known,
    }
}

fn nilai_dari_pustaka(
    v: &whatsapp_rust::wacore::iq::privacy::PrivacyValue,
) -> Option<crate::pengaturan::NilaiPrivasi> {
    use crate::pengaturan::NilaiPrivasi as N;
    use whatsapp_rust::wacore::iq::privacy::PrivacyValue as P;
    Some(match v {
        P::All => N::Semua,
        P::Contacts => N::Kontak,
        P::ContactBlacklist => N::KontakKecuali,
        P::None => N::TidakAda,
        P::MatchLastSeen => N::SamaDenganTerakhirDilihat,
        P::Known => N::Dikenal,
        _ => return None,
    })
}

async fn muat_pengaturan(client: Arc<Client>, shared: Arc<Shared>) {
    if !harus_online(&shared) {
        return;
    }
    let jid = shared.own_ids().into_iter().next().unwrap_or_default();
    let nama = client.push_name();
    let info = match jid.parse::<Jid>() {
        Ok(j) => client
            .contacts()
            .get_user_info(std::slice::from_ref(&j))
            .await
            .ok()
            .and_then(|m| m.into_values().next())
            .and_then(|u| u.status),
        Err(_) => None,
    };
    shared
        .emit
        .emit(BackendEvent::Profil(crate::pengaturan::ProfilSaya {
            jid,
            nama,
            info,
        }));
    match client.fetch_privacy_settings().await {
        Ok(r) => {
            let daftar = crate::pengaturan::KategoriPrivasi::SEMUA
                .into_iter()
                .filter_map(|k| {
                    let target = ke_privasi_pustaka(k);
                    let s = r.settings.iter().find(|s| s.category == target)?;
                    Some((k, nilai_dari_pustaka(&s.value)?))
                })
                .collect();
            shared.emit.emit(BackendEvent::Privasi(daftar));
        }
        Err(e) => log::warn!("pengaturan privasi belum bisa dimuat: {e}"),
    }
}

enum UbahProfil {
    Nama(String),
    Info(String),
    Foto(Option<std::path::PathBuf>),
}

/// Foto profil: dipotong persegi di tengah, 640 px, JPEG.
fn siapkan_foto_profil(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let gambar = image::load_from_memory(&data).map_err(|e| format!("foto tidak terbaca: {e}"))?;
    let sisi = gambar.width().min(gambar.height());
    let x = (gambar.width() - sisi) / 2;
    let y = (gambar.height() - sisi) / 2;
    let persegi = gambar
        .crop_imm(x, y, sisi, sisi)
        .resize_exact(640, 640, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&persegi)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

async fn ubah_profil(client: Arc<Client>, shared: Arc<Shared>, ubah: UbahProfil) {
    if !harus_online(&shared) {
        return;
    }
    let profil = client.profile();
    let hasil: Result<String, String> = match ubah {
        UbahProfil::Nama(nama) => profil
            .set_push_name(nama.trim())
            .await
            .map(|_| "Nama diperbarui.".to_owned())
            .map_err(|e| e.to_string()),
        UbahProfil::Info(info) => profil
            .set_status_text(info.trim())
            .await
            .map(|_| "Info diperbarui.".to_owned())
            .map_err(|e| e.to_string()),
        UbahProfil::Foto(Some(path)) => {
            match tokio::task::spawn_blocking(move || siapkan_foto_profil(&path)).await {
                Ok(Ok(bytes)) => match profil.set_profile_picture(bytes.clone()).await {
                    Ok(_) => {
                        let jid = shared.own_ids().into_iter().next().unwrap_or_default();
                        shared.emit.emit(BackendEvent::Avatar { jid, bytes });
                        Ok("Foto profil diperbarui.".to_owned())
                    }
                    Err(e) => Err(e.to_string()),
                },
                Ok(Err(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        }
        UbahProfil::Foto(None) => match profil.remove_profile_picture().await {
            Ok(_) => {
                let jid = shared.own_ids().into_iter().next().unwrap_or_default();
                shared.emit.emit(BackendEvent::AvatarKosong { jid });
                Ok("Foto profil dihapus.".to_owned())
            }
            Err(e) => Err(e.to_string()),
        },
    };
    match hasil {
        Ok(pesan) => {
            shared.emit.emit(BackendEvent::Notice(pesan));
            muat_pengaturan(client, shared).await;
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Profil gagal diubah: {e}"))),
    }
}

async fn ubah_privasi(
    client: Arc<Client>,
    shared: Arc<Shared>,
    k: crate::pengaturan::KategoriPrivasi,
    v: crate::pengaturan::NilaiPrivasi,
) {
    if !harus_online(&shared) {
        return;
    }
    match client
        .set_privacy_setting(ke_privasi_pustaka(k), nilai_ke_pustaka(v))
        .await
    {
        Ok(_) => muat_pengaturan(client, shared).await,
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Privasi gagal diubah: {e}"))),
    }
}

/// Berkas yang sudah dibaca dan disiapkan untuk dikirim.
struct BerkasSiap {
    data: Vec<u8>,
    jenis: crate::model::JenisMedia,
    mime: &'static str,
    nama: String,
    lebar: u32,
    tinggi: u32,
    thumb: Option<Vec<u8>>,
}

fn siapkan_berkas(path: &std::path::Path) -> Result<BerkasSiap, String> {
    use crate::media;
    use crate::model::JenisMedia;
    let nama = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "berkas".to_owned());
    let ukuran = std::fs::metadata(path)
        .map_err(|e| format!("{nama}: {e}"))?
        .len();
    let (jenis, mime) = media::jenis_berkas(&nama);
    let batas = if jenis == JenisMedia::Dokumen {
        media::MAKS_KIRIM_DOKUMEN
    } else {
        media::MAKS_KIRIM_MEDIA
    };
    if ukuran > batas {
        return Err(format!(
            "{nama} terlalu besar ({}; batas {})",
            crate::model::ukuran_berkas(ukuran),
            crate::model::ukuran_berkas(batas)
        ));
    }
    let data = std::fs::read(path).map_err(|e| format!("{nama}: {e}"))?;
    if jenis == JenisMedia::Gambar {
        // Foto rusak/aneh dikirim sebagai dokumen saja.
        if let Ok((jpeg, lebar, tinggi, thumb)) = media::siapkan_foto(&data) {
            return Ok(BerkasSiap {
                data: jpeg,
                jenis,
                mime: "image/jpeg",
                nama,
                lebar,
                tinggi,
                thumb,
            });
        }
        return Ok(BerkasSiap {
            data,
            jenis: JenisMedia::Dokumen,
            mime,
            nama,
            lebar: 0,
            tinggi: 0,
            thumb: None,
        });
    }
    Ok(BerkasSiap {
        data,
        jenis,
        mime,
        nama,
        lebar: 0,
        tinggi: 0,
        thumb: None,
    })
}

/// Mengirim berkas: disimpan dulu sebagai pesan "mengirim" (tampil dengan
/// gambar kecilnya), lalu diunggah, dikirim, dan statusnya diperbarui.
#[allow(clippy::too_many_arguments)]
async fn kirim_berkas(
    client: Arc<Client>,
    shared: Arc<Shared>,
    dir: std::path::PathBuf,
    chat_id: ChatId,
    path: std::path::PathBuf,
    keterangan: String,
    balasan: Option<crate::model::Balasan>,
) {
    use crate::model::{InfoMedia, JenisMedia};
    use whatsapp_rust::media::{
        AudioOptions, DocumentOptions, ImageOptions, VideoOptions, audio_message, document_message,
        image_message, video_message,
    };
    use whatsapp_rust::waproto::protobuf::Message as _;

    let (Some(kind), Ok(jid)) = (ChatKind::from_jid(&chat_id), chat_id.parse::<Jid>()) else {
        return;
    };
    let p = path.clone();
    let siap = match tokio::task::spawn_blocking(move || siapkan_berkas(&p)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            shared.emit.emit(BackendEvent::Notice(format!(
                "Berkas tidak bisa dikirim: {e}"
            )));
            return;
        }
        Err(e) => {
            log::warn!("tugas berkas terhenti: {e}");
            return;
        }
    };
    let keterangan = keterangan.trim().to_owned();
    let message_id = client.generate_message_id();
    let msg_id = message_id.as_str().to_owned();
    let info = InfoMedia {
        jenis: siap.jenis,
        thumb: siap.thumb.clone(),
        lebar: siap.lebar,
        tinggi: siap.tinggi,
        ukuran: siap.data.len() as u64,
        nama: (siap.jenis == JenisMedia::Dokumen).then(|| siap.nama.clone()),
        detail: Some(siap.mime.to_owned()),
        ..Default::default()
    };
    let message = ChatMessage {
        id: msg_id.clone(),
        chat_id: chat_id.clone(),
        sender: SENDER_SAYA.to_owned(),
        from_me: true,
        text: if siap.jenis == JenisMedia::Audio {
            String::new()
        } else {
            keterangan.clone()
        },
        timestamp: now_secs(),
        status: MessageStatus::Mengirim,
        quote: balasan.as_ref().map(|b| crate::model::Quote {
            sender: b.sender.clone(),
            text: b.text.clone(),
        }),
        media: Some(Box::new(info)),
        ..Default::default()
    };
    // Salinan berkas di tembolok supaya langsung bisa dibuka tanpa diunduh.
    // Ekstensi sama dengan yang dihitung saat membuka lampiran nanti (nama
    // berkas hanya ada di pesan dokumen).
    let ext = crate::media::ekstensi(
        siap.jenis,
        Some(siap.mime),
        (siap.jenis == JenisMedia::Dokumen).then_some(siap.nama.as_str()),
    );
    let tembolok = crate::media::lokasi_berkas(&dir, &chat_id, &msg_id, &ext);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&tembolok, &siap.data);
    let item = NewMessage {
        message: message.clone(),
        kind,
        read: true,
        media_proto: None,
    };
    if let Err(e) = db(&shared.store, move |s| s.insert_message(&item).map(|_| ())).await {
        shared.emit.emit(BackendEvent::Notice(format!(
            "Berkas tidak bisa disimpan: {e}"
        )));
        return;
    }
    shared.emit.emit(BackendEvent::Message { message, kind });

    let konteks = balasan.map(|b| {
        let pengirim = if b.sender == SENDER_SAYA {
            shared.own_ids().into_iter().next().unwrap_or_default()
        } else {
            b.sender.clone()
        };
        Box::new(whatsapp_rust::wacore::proto_helpers::build_quote_context(
            b.msg_id,
            pengirim,
            &wa::Message::text(b.text),
        ))
    });

    let hasil: Result<wa::Message, String> = async {
        if !*shared.online.borrow() {
            return Err("belum tersambung".to_owned());
        }
        let tipe = match siap.jenis {
            JenisMedia::Gambar => whatsapp_rust::download::MediaType::Image,
            JenisMedia::Video | JenisMedia::Gif => whatsapp_rust::download::MediaType::Video,
            JenisMedia::Audio | JenisMedia::PesanSuara => whatsapp_rust::download::MediaType::Audio,
            _ => whatsapp_rust::download::MediaType::Document,
        };
        let unggah = tokio::time::timeout(
            Duration::from_secs(300),
            client.upload(siap.data, tipe, Default::default()),
        )
        .await
        .map_err(|_| "waktu habis mengunggah".to_owned())?
        .map_err(|e| format!("unggah gagal: {e}"))?;
        let mut pesan = match siap.jenis {
            JenisMedia::Gambar => {
                let mut o = ImageOptions::default().with_mimetype(siap.mime);
                if !keterangan.is_empty() {
                    o = o.with_caption(keterangan.clone());
                }
                if let Some(t) = siap.thumb.clone() {
                    o = o.with_jpeg_thumbnail(t);
                }
                if let Some(k) = konteks {
                    o = o.with_context_info(k);
                }
                let mut m = image_message(unggah, o);
                if let Some(img) = m.image_message.as_option_mut() {
                    img.width = Some(siap.lebar);
                    img.height = Some(siap.tinggi);
                }
                m
            }
            JenisMedia::Video | JenisMedia::Gif => {
                let mut o = VideoOptions::default().with_mimetype(siap.mime);
                if !keterangan.is_empty() {
                    o = o.with_caption(keterangan.clone());
                }
                if let Some(k) = konteks {
                    o = o.with_context_info(k);
                }
                video_message(unggah, o)
            }
            JenisMedia::Audio | JenisMedia::PesanSuara => {
                let mut o = AudioOptions::default().with_mimetype(siap.mime);
                if let Some(k) = konteks {
                    o = o.with_context_info(k);
                }
                audio_message(unggah, o)
            }
            _ => {
                let mut o = DocumentOptions::default()
                    .with_mimetype(siap.mime)
                    .with_file_name(siap.nama.clone())
                    .with_title(siap.nama.clone());
                if !keterangan.is_empty() {
                    o = o.with_caption(keterangan.clone());
                }
                if let Some(k) = konteks {
                    o = o.with_context_info(k);
                }
                document_message(unggah, o)
            }
        };
        let request = SendRequest::new(&jid, pesan.clone())
            .with_options(SendOptions::default().with_message_id(message_id));
        tokio::time::timeout(BATAS_WAKTU_KIRIM, client.send(request))
            .await
            .map_err(|_| "waktu habis menunggu server".to_owned())?
            .map_err(|e| e.to_string())?;
        // Simpan tanpa gambar kecil (sudah tersimpan terpisah).
        if let Some(img) = pesan.image_message.as_option_mut() {
            img.jpeg_thumbnail = None;
        }
        Ok(pesan)
    }
    .await;

    let (status, galat) = match hasil {
        Ok(pesan) => {
            let proto = pesan.encode_to_vec();
            let (c, m) = (chat_id.clone(), msg_id.clone());
            let _ = db(&shared.store, move |s| s.set_media_proto(&c, &m, &proto)).await;
            (MessageStatus::Terkirim, None)
        }
        Err(e) => (MessageStatus::Gagal, Some(e)),
    };
    let (c, m) = (chat_id.clone(), msg_id.clone());
    let _ = db(&shared.store, move |s| {
        s.set_status(&c, &m, status).map(|_| ())
    })
    .await;
    shared.emit.emit(BackendEvent::StatusChanged {
        chat_id,
        msg_id,
        status,
    });
    if let Some(e) = galat {
        shared
            .emit
            .emit(BackendEvent::Notice(format!("Berkas gagal terkirim: {e}")));
    }
}

/// Kumpulan rujukan pesan untuk API pustaka (chat, pengirim).
struct RujukanPesan {
    chat: Jid,
    pengirim: Option<Jid>,
    msg_id: String,
    from_me: bool,
}

impl RujukanPesan {
    fn dari(target: &crate::events::TargetPesan) -> Result<Self, String> {
        let chat: Jid = target
            .chat_id
            .parse()
            .map_err(|e| format!("chat tidak valid: {e}"))?;
        // Di grup, pesan orang lain harus menyebut pengirimnya.
        let pengirim = if target.chat_id.ends_with("@g.us") && !target.from_me {
            Some(
                target
                    .sender
                    .parse::<Jid>()
                    .map_err(|e| format!("pengirim tidak valid: {e}"))?,
            )
        } else {
            None
        };
        Ok(Self {
            chat,
            pengirim,
            msg_id: target.msg_id.clone(),
            from_me: target.from_me,
        })
    }

    fn rujukan(&self) -> Result<whatsapp_rust::MessageRef<'_>, String> {
        whatsapp_rust::MessageRef::new(
            &self.chat,
            whatsapp_rust::MessageId::new(&self.msg_id).map_err(|e| format!("{e:?}"))?,
            self.pengirim.as_ref(),
            self.from_me,
        )
        .map_err(|e| format!("{e:?}"))
    }
}

fn harus_online(shared: &Shared) -> bool {
    if *shared.online.borrow() {
        return true;
    }
    shared.emit.emit(BackendEvent::Notice(
        "Belum tersambung; coba lagi setelah tersambung.".into(),
    ));
    false
}

async fn kirim_reaksi(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    emoji: String,
) {
    if !harus_online(&shared) {
        return;
    }
    let hasil = async {
        let r = RujukanPesan::dari(&target)?;
        client
            .send_reaction(&r.rujukan()?, &emoji)
            .await
            .map_err(|e| e.to_string())
    }
    .await;
    match hasil {
        Ok(_) => {
            let ts = now_secs();
            let simpan = db(&shared.store, move |s| {
                s.set_reaksi(&target.chat_id, &target.msg_id, SENDER_SAYA, &emoji, ts)
            })
            .await;
            if simpan.is_ok() {
                shared.emit.emit(BackendEvent::Reload);
            }
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Reaksi gagal dikirim: {e}"))),
    }
}

/// Meminta riwayat sebuah chat dari ponsel (lewat permintaan data antar-
/// perangkat). Jawabannya datang sebagai sinkronisasi riwayat biasa, yang
/// menyimpan pesan baru dan melengkapi pesan lama.
async fn ambil_riwayat(client: Arc<Client>, shared: Arc<Shared>, chat_id: String, terbaru: bool) {
    if !harus_online(&shared) {
        return;
    }
    let id = chat_id.clone();
    let jangkar = db(&shared.store, move |s| s.pesan_jangkar(&id, terbaru)).await;
    let Ok(Some((msg_id, from_me, ts))) = jangkar else {
        shared.emit.emit(BackendEvent::Notice(
            "Belum ada pesan di chat ini untuk dijadikan titik awal.".into(),
        ));
        return;
    };
    let Ok(jid) = chat_id.parse::<Jid>() else {
        return;
    };
    match client
        .fetch_message_history(&jid, &msg_id, from_me, ts * 1000, 50)
        .await
    {
        Ok(_) => shared.emit.emit(BackendEvent::Notice(
            "Meminta pesan dari ponsel… Pastikan ponsel tersambung ke internet.".into(),
        )),
        Err(e) => shared.emit.emit(BackendEvent::Notice(format!(
            "Ponsel belum bisa dimintai pesan: {e}"
        ))),
    }
}

async fn bintangi(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    ya: bool,
) {
    if !harus_online(&shared) {
        return;
    }
    let hasil = async {
        let r = RujukanPesan::dari(&target)?;
        let aksi = client.chat_actions();
        if ya {
            aksi.star_message(&r.rujukan()?).await
        } else {
            aksi.unstar_message(&r.rujukan()?).await
        }
        .map_err(|e| e.to_string())
    }
    .await;
    match hasil {
        Ok(()) => {
            let t = target.clone();
            if db(&shared.store, move |s| {
                s.set_bintang(&t.chat_id, &t.msg_id, ya)
            })
            .await
            .is_ok()
            {
                shared.emit.emit(BackendEvent::Reload);
            }
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Bintang gagal diubah: {e}"))),
    }
}

/// Meneruskan pesan ke beberapa chat. Lampiran diteruskan dari berkas yang
/// sama di server (tidak diunggah ulang).
async fn teruskan(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    ke: Vec<ChatId>,
) {
    use whatsapp_rust::waproto::protobuf::Message as _;
    if !harus_online(&shared) {
        return;
    }
    let (c, m) = (target.chat_id.clone(), target.msg_id.clone());
    let isi = match db(&shared.store, move |s| s.isi_untuk_diteruskan(&c, &m)).await {
        Ok(Some(isi)) => isi,
        _ => {
            shared.emit.emit(BackendEvent::Notice(
                "Pesan ini tidak bisa diteruskan.".into(),
            ));
            return;
        }
    };
    let pesan = match isi {
        (_, Some(proto)) => match wa::Message::decode_from_slice(&proto) {
            Ok(m) => m,
            Err(e) => {
                shared
                    .emit
                    .emit(BackendEvent::Notice(format!("Lampiran rusak: {e}")));
                return;
            }
        },
        (teks, None) => wa::Message::text(teks),
    };
    let mut gagal = 0;
    for tujuan in &ke {
        let Ok(jid) = tujuan.parse::<Jid>() else {
            gagal += 1;
            continue;
        };
        match client.forward_message(jid, &pesan).await {
            Ok(hasil) => {
                let (c, m, t) = (
                    target.chat_id.clone(),
                    target.msg_id.clone(),
                    tujuan.clone(),
                );
                let id_baru = hasil.message_id.as_str().to_owned();
                let ts = now_secs();
                if let Err(e) = db(&shared.store, move |s| {
                    s.salin_terusan(&c, &m, &t, &id_baru, ts)
                })
                .await
                {
                    log::warn!("pesan terusan tidak tersimpan lokal: {e}");
                }
            }
            Err(e) => {
                log::warn!("gagal meneruskan ke {tujuan}: {e}");
                gagal += 1;
            }
        }
    }
    shared.emit.emit(BackendEvent::Reload);
    let pesan_notice = if gagal == 0 {
        format!("Pesan diteruskan ke {} chat.", ke.len())
    } else {
        format!("{gagal} dari {} penerusan gagal.", ke.len())
    };
    shared.emit.emit(BackendEvent::Notice(pesan_notice));
}

async fn edit_pesan(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    text: String,
) {
    let text = text.trim().to_owned();
    if text.is_empty() || !target.from_me || !harus_online(&shared) {
        return;
    }
    let hasil = async {
        let r = RujukanPesan::dari(&target)?;
        let permintaan =
            whatsapp_rust::EditRequest::new(r.rujukan()?, wa::Message::text(text.clone()));
        client
            .edit_message(permintaan)
            .await
            .map_err(|e| e.to_string())
    }
    .await;
    match hasil {
        Ok(_) => {
            let id = target.msg_id.clone();
            if db(&shared.store, move |s| s.apply_edit(&id, true, &text))
                .await
                .is_ok()
            {
                shared.emit.emit(BackendEvent::Reload);
            }
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Pesan gagal diedit: {e}"))),
    }
}

async fn hapus_pesan(
    client: Arc<Client>,
    shared: Arc<Shared>,
    target: crate::events::TargetPesan,
    untuk_semua: bool,
    ts: i64,
) {
    if !harus_online(&shared) {
        return;
    }
    let hasil = async {
        let r = RujukanPesan::dari(&target)?;
        if untuk_semua {
            client
                .revoke_message(&r.rujukan()?)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        } else {
            client
                .chat_actions()
                .delete_message_for_me(&r.rujukan()?, true, Some(ts))
                .await
                .map_err(|e| e.to_string())
        }
    }
    .await;
    match hasil {
        Ok(()) => {
            let t = target.clone();
            let simpan = db(&shared.store, move |s| {
                if untuk_semua {
                    s.mark_deleted(&t.msg_id, true).map(|_| ())
                } else {
                    s.hapus_pesan(&t.chat_id, &t.msg_id).map(|_| ())
                }
            })
            .await;
            if simpan.is_ok() {
                shared.emit.emit(BackendEvent::Reload);
            }
        }
        Err(e) => shared
            .emit
            .emit(BackendEvent::Notice(format!("Pesan gagal dihapus: {e}"))),
    }
}

async fn queue_send(
    client: &Arc<Client>,
    shared: &Arc<Shared>,
    sends: &mut JoinSet<()>,
    chat_id: ChatId,
    text: String,
    balasan: Option<crate::model::Balasan>,
) {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    let (Some(kind), Ok(jid)) = (ChatKind::from_jid(&chat_id), chat_id.parse::<Jid>()) else {
        shared.emit.emit(BackendEvent::Notice(
            "Chat tujuan tidak valid, pesan tidak dikirim.".into(),
        ));
        return;
    };

    let message_id = client.generate_message_id();
    let message = ChatMessage {
        id: message_id.as_str().to_owned(),
        chat_id: chat_id.clone(),
        sender: SENDER_SAYA.to_owned(),
        sender_name: None,
        from_me: true,
        text: text.clone(),
        timestamp: now_secs(),
        status: MessageStatus::Mengirim,
        quote: balasan.as_ref().map(|b| crate::model::Quote {
            sender: b.sender.clone(),
            text: b.text.clone(),
        }),
        ..Default::default()
    };
    // Konteks kutipan untuk server: ID pesan, pengirimnya, dan isinya.
    let konteks = balasan.map(|b| {
        let pengirim = if b.sender == SENDER_SAYA {
            shared.own_ids().into_iter().next().unwrap_or_default()
        } else {
            b.sender.clone()
        };
        whatsapp_rust::wacore::proto_helpers::build_quote_context(
            b.msg_id,
            pengirim,
            &wa::Message::text(b.text),
        )
    });
    let item = NewMessage {
        message: message.clone(),
        kind,
        read: true,
        media_proto: None,
    };
    if let Err(e) = db(&shared.store, move |s| s.insert_message(&item).map(|_| ())).await {
        shared.emit.emit(BackendEvent::Notice(format!(
            "Pesan tidak bisa disimpan, jadi tidak dikirim: {e}"
        )));
        return;
    }
    shared.emit.emit(BackendEvent::Message { message, kind });

    let client = client.clone();
    let shared = shared.clone();
    let msg_id = message_id.as_str().to_owned();
    sends.spawn(async move {
        use whatsapp_rust::wacore::proto_helpers::MessageBuilderExt as _;
        let isi = match konteks {
            Some(k) => wa::Message::text_with_context(text, k),
            None => wa::Message::text(text),
        };
        let request = SendRequest::new(&jid, isi)
            .with_options(SendOptions::default().with_message_id(message_id));
        let outcome = tokio::time::timeout(BATAS_WAKTU_KIRIM, client.send(request)).await;
        let (status, error) = match outcome {
            Ok(Ok(_)) => (MessageStatus::Terkirim, None),
            Ok(Err(e)) => (MessageStatus::Gagal, Some(e.to_string())),
            Err(_) => (
                MessageStatus::Gagal,
                Some("waktu habis menunggu server".to_owned()),
            ),
        };
        let (cid, mid) = (chat_id.clone(), msg_id.clone());
        if let Err(e) = db(&shared.store, move |s| {
            s.set_status(&cid, &mid, status).map(|_| ())
        })
        .await
        {
            log::warn!("gagal menyimpan status pesan: {e}");
        }
        shared.emit.emit(BackendEvent::StatusChanged {
            chat_id,
            msg_id,
            status,
        });
        if let Some(error) = error {
            shared.emit.emit(BackendEvent::Notice(format!(
                "Pesan gagal terkirim: {error}"
            )));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use std::sync::mpsc::Receiver;
    use whatsapp_rust::Timestamp;

    fn emitter() -> (Emitter, Receiver<BackendEvent>) {
        let (tx, rx) = channel();
        (
            Emitter {
                tx,
                waker: Arc::new(|| {}),
            },
            rx,
        )
    }

    fn shared_uji() -> (Arc<Shared>, Receiver<BackendEvent>) {
        let (emit, rx) = emitter();
        let store: SharedStore = Arc::new(std::sync::Mutex::new(Store::open_in_memory().unwrap()));
        (
            Arc::new(Shared {
                store,
                emit,
                logged_out: AtomicBool::new(false),
                last_group_refresh: AtomicI64::new(0),
                own: std::sync::Mutex::new(Vec::new()),
                alias_berjalan: AtomicBool::new(false),
                alias_terakhir: AtomicI64::new(0),
                alias_ulang: AtomicBool::new(false),
                online: tokio::sync::watch::Sender::new(false),
                media_jalan: std::sync::Mutex::new(std::collections::HashSet::new()),
                media_izin: tokio::sync::Semaphore::new(UNDUHAN_SEREMPAK),
                panggilan: std::sync::Mutex::new(std::collections::HashMap::new()),
            }),
            rx,
        )
    }

    fn pesan_masuk(id: &str, text: &str) -> InboundMessage {
        let mut info = MessageInfo::default();
        info.source.chat = Jid::pn("62811");
        info.source.sender = Jid::pn("62811");
        info.id = id.to_owned().into();
        info.push_name = "Budi".into();
        info.timestamp = Timestamp::from_secs(1000).unwrap();
        InboundMessage::builder()
            .message(Arc::new(wa::Message::text(text)))
            .info(Arc::new(info))
            .build()
    }

    fn kosongkan(rx: &Receiver<BackendEvent>) -> Vec<BackendEvent> {
        rx.try_iter().collect()
    }

    #[tokio::test]
    async fn pesan_masuk_disimpan_lalu_dikabarkan_dan_tidak_ganda() {
        let (shared, rx) = shared_uji();
        let batch = [pesan_masuk("A1", "halo"), pesan_masuk("A2", "apa kabar")];
        persist_inbound(&shared, None, &batch).await.unwrap();

        let events = kosongkan(&rx);
        let pesan: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                BackendEvent::Message { message, .. } => Some(message.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(pesan, ["halo", "apa kabar"]);
        assert!(events.iter().any(|e| matches!(
            e,
            BackendEvent::Name { name, .. } if name == "Budi"
        )));

        // Pengiriman ulang (at-least-once dari pustaka) tidak boleh menggandakan.
        persist_inbound(&shared, None, &batch).await.unwrap();
        assert!(
            kosongkan(&rx)
                .iter()
                .all(|e| !matches!(e, BackendEvent::Message { .. }))
        );
        let jumlah = lock_store(&shared.store).message_count().unwrap();
        assert_eq!(jumlah, 2);
    }

    #[tokio::test]
    async fn batch_tanpa_pesan_yang_ditampilkan_tidak_menghasilkan_apa_apa() {
        let (shared, rx) = shared_uji();
        let kosong = InboundMessage::builder()
            .message(Arc::new(wa::Message::default()))
            .info(Arc::new({
                let mut info = MessageInfo::default();
                info.source.chat = Jid::pn("62811");
                info
            }))
            .build();
        persist_inbound(&shared, None, &[kosong]).await.unwrap();
        assert!(kosongkan(&rx).is_empty());
    }

    #[tokio::test]
    async fn menghapus_sesi_dan_riwayat_lalu_mencabut_penanda() {
        let tmp = TempDir::new("backend-hapus");
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        for f in dirs.session_files() {
            std::fs::write(f, b"kunci").unwrap();
        }
        let store: SharedStore = Arc::new(std::sync::Mutex::new(Store::open_in_memory().unwrap()));
        lock_store(&store)
            .insert_message(&NewMessage {
                message: ChatMessage {
                    id: "1".into(),
                    chat_id: "62811@s.whatsapp.net".into(),
                    sender: "62811@s.whatsapp.net".into(),
                    sender_name: None,
                    from_me: false,
                    text: "rahasia".into(),
                    timestamp: 1,
                    status: MessageStatus::Diterima,
                    ..Default::default()
                },
                kind: ChatKind::Direct,
                read: false,
                media_proto: None,
            })
            .unwrap();

        wipe_everything(&dirs, &store).await.unwrap();
        assert!(dirs.session_files().iter().all(|f| !f.exists()));
        assert_eq!(lock_store(&store).message_count().unwrap(), 0);
        assert!(!paths::has_pending_wipe(&dirs));
    }

    #[tokio::test]
    async fn penghapusan_yang_gagal_meninggalkan_penanda_untuk_diselesaikan_nanti() {
        let tmp = TempDir::new("backend-hapus-gagal");
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        // Folder berisi menghalangi remove_file: meniru berkas yang terkunci di Windows.
        std::fs::create_dir_all(dirs.session_db()).unwrap();
        std::fs::write(dirs.session_db().join("isi"), b"x").unwrap();
        let store: SharedStore = Arc::new(std::sync::Mutex::new(Store::open_in_memory().unwrap()));
        let hasil = wipe_everything(&dirs, &store).await;
        assert!(hasil.is_err());
        assert!(paths::has_pending_wipe(&dirs), "penanda harus tetap ada");
    }

    /// Membangun bot sungguhan (tanpa menyambung ke jaringan): membuktikan
    /// backend SQLite pustaka menerima hook durabilitas kita dan perangkat
    /// baru terdeteksi sebagai belum tertaut.
    #[tokio::test]
    async fn bot_bisa_dibangun_dengan_hook_dan_perangkat_baru_belum_tertaut() {
        let tmp = TempDir::new("backend-bot");
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        let (shared, _rx) = shared_uji();
        let bot = build_bot(&dirs, &shared)
            .await
            .expect("bot harus terbangun");
        let client = bot.client();
        assert!(
            client
                .persistence_manager()
                .get_device_snapshot()
                .pn
                .is_none()
        );
        assert!(dirs.session_db().exists(), "database sesi harus dibuat");
        assert!(!client.generate_message_id().as_str().is_empty());
    }

    /// Tanpa koneksi, pengiriman harus berakhir "gagal" dengan jelas dan
    /// tersimpan, bukan menggantung atau hilang.
    #[tokio::test]
    async fn kirim_saat_tidak_tersambung_berakhir_gagal_dan_tersimpan() {
        let tmp = TempDir::new("backend-kirim");
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        let (shared, rx) = shared_uji();
        let bot = build_bot(&dirs, &shared).await.unwrap();
        let client = bot.client();

        let mut sends = JoinSet::new();
        queue_send(
            &client,
            &shared,
            &mut sends,
            "62811@s.whatsapp.net".into(),
            "  halo  ".into(),
            None,
        )
        .await;
        // Pesan langsung tersimpan sebagai "mengirim" sebelum ada hasil jaringan.
        let awal = kosongkan(&rx);
        let teks_awal = awal.iter().find_map(|e| match e {
            BackendEvent::Message { message, .. } => Some((message.text.clone(), message.status)),
            _ => None,
        });
        assert_eq!(
            teks_awal,
            Some(("halo".to_owned(), MessageStatus::Mengirim))
        );

        tokio::time::timeout(Duration::from_secs(90), async {
            while sends.join_next().await.is_some() {}
        })
        .await
        .expect("pengiriman tanpa koneksi tidak boleh menggantung");

        let akhir = kosongkan(&rx);
        assert!(akhir.iter().any(|e| matches!(
            e,
            BackendEvent::StatusChanged {
                status: MessageStatus::Gagal,
                ..
            }
        )));
        assert!(akhir.iter().any(|e| matches!(e, BackendEvent::Notice(_))));
        let tersimpan = lock_store(&shared.store)
            .load_messages("62811@s.whatsapp.net", 10)
            .unwrap();
        assert_eq!(tersimpan.len(), 1);
        assert_eq!(tersimpan[0].status, MessageStatus::Gagal);
    }

    #[tokio::test]
    async fn teks_kosong_atau_chat_tidak_valid_tidak_dikirim() {
        let tmp = TempDir::new("backend-kirim-tolak");
        let dirs = DataDirs::new(tmp.path().join("data"));
        dirs.ensure().unwrap();
        let (shared, rx) = shared_uji();
        let bot = build_bot(&dirs, &shared).await.unwrap();
        let client = bot.client();
        let mut sends = JoinSet::new();
        queue_send(
            &client,
            &shared,
            &mut sends,
            "62811@s.whatsapp.net".into(),
            "   ".into(),
            None,
        )
        .await;
        queue_send(
            &client,
            &shared,
            &mut sends,
            "status@broadcast".into(),
            "x".into(),
            None,
        )
        .await;
        assert!(sends.is_empty());
        let events = kosongkan(&rx);
        assert_eq!(
            events.len(),
            1,
            "hanya satu pemberitahuan untuk chat tak valid"
        );
        assert!(matches!(events[0], BackendEvent::Notice(_)));
        assert_eq!(lock_store(&shared.store).message_count().unwrap(), 0);
    }
}
