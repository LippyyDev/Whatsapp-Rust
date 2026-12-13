//! Penerjemah dari tipe pustaka `whatsapp-rust` ke model aplikasi.
//! Satu-satunya modul inti yang mengenal tipe protobuf WhatsApp.

use whatsapp_rust::prelude::*;

use whatsapp_rust::wacore::types::presence::ReceiptType;

use crate::model::{ChatId, ChatKind, ChatMessage, MessageStatus, NameSource, Quote, SENDER_SAYA};
use crate::store::NewMessage;

/// Sebuah nama yang ditemukan, siap ditawarkan ke buku nama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameOffer {
    pub jid: String,
    pub name: String,
    pub source: NameSource,
}

/// Hasil menerjemahkan satu pesan masuk.
#[derive(Debug, Clone)]
pub struct Inbound {
    pub new: NewMessage,
    pub name: Option<NameOffer>,
    /// Pemetaan LID → nomor yang ikut terbawa pesan ini (`sender_alt`).
    pub alias: Option<(String, String)>,
}

/// Hasil menerjemahkan satu paket sinkronisasi riwayat.
#[derive(Debug, Clone, Default)]
pub struct HistoryImport {
    pub messages: Vec<NewMessage>,
    pub names: Vec<NameOffer>,
}

/// Merapikan JID bertipe teks (membuang bagian perangkat). Bila tidak bisa
/// diurai, dikembalikan apa adanya.
pub fn normalize_jid(raw: &str) -> String {
    raw.parse::<Jid>()
        .map(|jid| jid.to_non_ad_string())
        .unwrap_or_else(|_| raw.to_owned())
}

/// Label untuk pesan non-teks yang kita tampilkan sebagai penanda saja.
fn media_label(base: &wa::Message) -> Option<&'static str> {
    if base.image_message.as_option().is_some() {
        Some("Gambar")
    } else if base.video_message.as_option().is_some() || base.ptv_message.as_option().is_some() {
        Some("Video")
    } else if let Some(audio) = base.audio_message.as_option() {
        if audio.ptt.unwrap_or(false) {
            Some("Pesan suara")
        } else {
            Some("Audio")
        }
    } else if base.document_message.as_option().is_some()
        || base.document_with_caption_message.as_option().is_some()
    {
        Some("Dokumen")
    } else if base.sticker_message.as_option().is_some()
        || base.lottie_sticker_message.as_option().is_some()
    {
        Some("Stiker")
    } else if base.location_message.as_option().is_some()
        || base.live_location_message.as_option().is_some()
    {
        Some("Lokasi")
    } else if base.contact_message.as_option().is_some()
        || base.contacts_array_message.as_option().is_some()
    {
        Some("Kontak")
    } else if base.poll_creation_message.as_option().is_some()
        || base.poll_creation_message_v2.as_option().is_some()
        || base.poll_creation_message_v3.as_option().is_some()
    {
        Some("Polling")
    } else {
        None
    }
}

/// Isi yang ditampilkan untuk sebuah pesan: teksnya, atau penanda singkat
/// untuk media (mis. `[Gambar] keterangan`). `None` untuk jenis yang memang
/// tidak ditampilkan (reaksi, hapus/edit pesan, kunci enkripsi, dll).
pub fn body_of(message: &wa::Message) -> Option<String> {
    if let Some(text) = message.text_content() {
        return Some(text.to_owned());
    }
    let base = message.get_base_message();
    let label = media_label(base)?;
    match base.get_caption().map(str::trim).filter(|c| !c.is_empty()) {
        Some(caption) => Some(format!("[{label}] {caption}")),
        None => Some(format!("[{label}]")),
    }
}

/// Chat tempat sebuah pesan masuk. Untuk chat pribadi yang beralamat LID,
/// dipakai nomor telepon bila server menyertakannya, supaya satu kontak tidak
/// terpecah jadi dua chat.
fn chat_id_of(source: &MessageSourceRef<'_>) -> ChatId {
    let chat = source.chat.to_non_ad_string();
    if source.is_group || !source.chat.is_lid() {
        return chat;
    }
    let alt = if source.is_from_me {
        source.recipient_alt
    } else {
        source.sender_alt
    };
    match alt {
        Some(pn) if pn.is_pn() => pn.to_non_ad_string(),
        _ => chat,
    }
}

/// Pinjaman bidang yang dibutuhkan dari `MessageSource` (agar mudah diuji).
struct MessageSourceRef<'a> {
    chat: &'a Jid,
    is_group: bool,
    is_from_me: bool,
    sender_alt: Option<&'a Jid>,
    recipient_alt: Option<&'a Jid>,
}

/// Info konteks (kutipan, diteruskan) dari jenis pesan yang membawanya.
fn context_of(base: &wa::Message) -> Option<&wa::ContextInfo> {
    base.extended_text_message
        .as_option()
        .and_then(|m| m.context_info.as_option())
        .or_else(|| {
            base.image_message
                .as_option()
                .and_then(|m| m.context_info.as_option())
        })
        .or_else(|| {
            base.video_message
                .as_option()
                .and_then(|m| m.context_info.as_option())
        })
        .or_else(|| {
            base.audio_message
                .as_option()
                .and_then(|m| m.context_info.as_option())
        })
        .or_else(|| {
            base.document_message
                .as_option()
                .and_then(|m| m.context_info.as_option())
        })
        .or_else(|| {
            base.sticker_message
                .as_option()
                .and_then(|m| m.context_info.as_option())
        })
}

/// Kutipan pesan yang dibalas dan penanda "diteruskan". `own` berisi JID akun
/// kita (tanpa bagian perangkat) agar kutipan pesan sendiri dikenali.
pub fn kutipan_dan_diteruskan(message: &wa::Message, own: &[String]) -> (Option<Quote>, bool) {
    let Some(ctx) = context_of(message.get_base_message()) else {
        return (None, false);
    };
    let diteruskan = ctx.is_forwarded.unwrap_or(false);
    let kutipan = ctx.quoted_message.as_option().and_then(|q| {
        let text = body_of(q)?;
        let sender = ctx
            .participant
            .as_deref()
            .map(normalize_jid)
            .map(|p| {
                if own.contains(&p) {
                    SENDER_SAYA.to_owned()
                } else {
                    p
                }
            })
            .unwrap_or_default();
        Some(Quote { sender, text })
    });
    (kutipan, diteruskan)
}

/// Status pesan keluar dari sinkronisasi riwayat.
fn status_riwayat(status: Option<wa::web_message_info::Status>) -> MessageStatus {
    use wa::web_message_info::Status;
    match status {
        Some(Status::DELIVERY_ACK) => MessageStatus::Sampai,
        Some(Status::READ | Status::PLAYED) => MessageStatus::Dibaca,
        _ => MessageStatus::Terkirim,
    }
}

/// Status baru dari tanda terima, atau `None` bila tidak relevan.
/// Di grup, "dibaca" oleh satu anggota belum berarti semua membaca, jadi tidak
/// dinaikkan melewati "sampai" (tidak ada centang biru yang menyesatkan).
pub fn status_dari_receipt(
    tipe: &ReceiptType,
    di_grup: bool,
    dari_perangkat_sendiri: bool,
) -> Option<MessageStatus> {
    if dari_perangkat_sendiri {
        return None;
    }
    match tipe {
        ReceiptType::Delivered => Some(MessageStatus::Sampai),
        ReceiptType::Read | ReceiptType::Played => Some(if di_grup {
            MessageStatus::Sampai
        } else {
            MessageStatus::Dibaca
        }),
        _ => None,
    }
}

/// Apa yang harus dilakukan terhadap penyimpanan akibat sebuah pesan masuk.
#[derive(Debug, Clone)]
pub enum Aksi {
    Baru(Box<Inbound>),
    /// Pesan dihapus untuk semua orang.
    Hapus {
        id: String,
        from_me: bool,
    },
    /// Isi pesan diedit.
    Edit {
        id: String,
        from_me: bool,
        text: String,
    },
}

/// Pesan protokol yang mengubah pesan lain (hapus atau edit).
fn aksi_protokol(m: &InboundMessage) -> Option<Aksi> {
    use wa::message::protocol_message::Type;
    let proto = m.message.get_base_message().protocol_message.as_option()?;
    let id = proto
        .key
        .as_option()?
        .id
        .clone()
        .filter(|id| !id.is_empty())?;
    // Kunci menunjuk pesan dari sudut pandang pengirim perintah ini: bila kita
    // sendiri (dari perangkat lain) yang menghapus/mengedit, targetnya milik kita.
    let from_me = m.info.source.is_from_me;
    match proto.r#type {
        Some(Type::REVOKE) => Some(Aksi::Hapus { id, from_me }),
        Some(Type::MESSAGE_EDIT) => {
            let text = proto.edited_message.as_option().and_then(body_of)?;
            Some(Aksi::Edit { id, from_me, text })
        }
        _ => None,
    }
}

/// Menerjemahkan satu pesan masuk menjadi aksi pada penyimpanan. `None` bila
/// bukan sesuatu yang kita tampilkan (status, kanal, siaran, reaksi, dll).
pub fn inbound_aksi(m: &InboundMessage, own: &[String]) -> Option<Aksi> {
    if let Some(aksi) = aksi_protokol(m) {
        return Some(aksi);
    }
    inbound_to_new(m, own).map(|i| Aksi::Baru(Box::new(i)))
}

/// Menerjemahkan satu pesan masuk. `None` bila bukan pesan yang kita tampilkan
/// (status, kanal, daftar siaran, reaksi, dll).
pub fn inbound_to_new(m: &InboundMessage, own: &[String]) -> Option<Inbound> {
    let info = &*m.info;
    if info.is_status_stanza {
        return None;
    }
    let src = &info.source;
    let chat_id = chat_id_of(&MessageSourceRef {
        chat: &src.chat,
        is_group: src.is_group,
        is_from_me: src.is_from_me,
        sender_alt: src.sender_alt.as_ref(),
        recipient_alt: src.recipient_alt.as_ref(),
    });
    let kind = ChatKind::from_jid(&chat_id)?;
    let text = body_of(&m.message)?;
    let from_me = src.is_from_me;

    let sender = if from_me {
        SENDER_SAYA.to_owned()
    } else if kind == ChatKind::Group {
        src.sender.to_non_ad_string()
    } else {
        chat_id.clone()
    };
    // Pengirim ber-LID biasanya membawa nomor teleponnya di `sender_alt`;
    // untuk chat pribadi ber-LID, nomornya ada di `chat_id` hasil konversi.
    let alias = if src.sender.is_lid() {
        src.sender_alt
            .as_ref()
            .filter(|alt| alt.is_pn())
            .map(|alt| (src.sender.to_non_ad_string(), alt.to_non_ad_string()))
    } else {
        None
    }
    .or_else(|| {
        let chat = src.chat.to_non_ad_string();
        (kind == ChatKind::Direct && chat.ends_with("@lid") && chat_id.ends_with("@s.whatsapp.net"))
            .then(|| (chat, chat_id.clone()))
    })
    .filter(|(lid, pn)| crate::model::alias_sah(lid, pn));
    let push_name = info.push_name.as_str().trim();
    let sender_name = (!from_me && !push_name.is_empty()).then(|| push_name.to_owned());
    let name = sender_name.as_ref().map(|name| NameOffer {
        jid: sender.clone(),
        name: name.clone(),
        source: NameSource::PushName,
    });
    let (quote, forwarded) = kutipan_dan_diteruskan(&m.message, own);

    Some(Inbound {
        new: NewMessage {
            message: ChatMessage {
                id: info.id.as_str().to_owned(),
                chat_id,
                sender,
                sender_name,
                from_me,
                text,
                timestamp: info.timestamp.as_secs(),
                status: if from_me {
                    MessageStatus::Terkirim
                } else {
                    MessageStatus::Diterima
                },
                quote,
                forwarded,
                ..Default::default()
            },
            kind,
            read: from_me,
        },
        name,
        alias,
    })
}

/// Menerjemahkan satu paket sinkronisasi riwayat dari ponsel.
/// Semua pesan riwayat dianggap sudah dibaca.
pub fn import_history(sync: &wa::HistorySync, own: &[String]) -> HistoryImport {
    let mut out = HistoryImport::default();

    for pushname in &sync.pushnames {
        if let (Some(id), Some(name)) = (&pushname.id, &pushname.pushname) {
            out.names.push(NameOffer {
                jid: normalize_jid(id),
                name: name.clone(),
                source: NameSource::PushName,
            });
        }
    }

    for conv in &sync.conversations {
        let Some(kind) = ChatKind::from_jid(&conv.id) else {
            continue;
        };
        // Untuk chat LID, utamakan nomor telepon bila ada (lihat `chat_id_of`).
        let chat_id = match (&conv.pn_jid, conv.id.ends_with("@lid")) {
            (Some(pn), true) if pn.ends_with("@s.whatsapp.net") => normalize_jid(pn),
            _ => normalize_jid(&conv.id),
        };

        let judul = conv
            .name
            .as_deref()
            .or(conv.display_name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty());
        if let Some(name) = judul {
            out.names.push(NameOffer {
                jid: chat_id.clone(),
                name: name.to_owned(),
                source: NameSource::Riwayat,
            });
        }

        for entry in &conv.messages {
            let Some(web) = entry.message.as_option() else {
                continue;
            };
            let Some(key) = web.key.as_option() else {
                continue;
            };
            let Some(id) = key.id.clone().filter(|id| !id.is_empty()) else {
                continue;
            };
            let Some(text) = web.message.as_option().and_then(body_of) else {
                continue;
            };
            let from_me = key.from_me.unwrap_or(false);
            let sender = if from_me {
                SENDER_SAYA.to_owned()
            } else if kind == ChatKind::Group {
                match key.participant.as_ref().or(web.participant.as_ref()) {
                    Some(p) => normalize_jid(p),
                    None => continue,
                }
            } else {
                chat_id.clone()
            };
            let push_name = web
                .push_name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty());
            let sender_name = if from_me {
                None
            } else {
                push_name.map(str::to_owned)
            };
            let timestamp = i64::try_from(web.message_timestamp.unwrap_or(0)).unwrap_or(0);
            let (quote, forwarded) = web
                .message
                .as_option()
                .map(|m| kutipan_dan_diteruskan(m, own))
                .unwrap_or_default();

            out.messages.push(NewMessage {
                message: ChatMessage {
                    id,
                    chat_id: chat_id.clone(),
                    sender,
                    sender_name,
                    from_me,
                    text,
                    timestamp,
                    status: if from_me {
                        status_riwayat(web.status)
                    } else {
                        MessageStatus::Diterima
                    },
                    quote,
                    forwarded,
                    ..Default::default()
                },
                kind,
                read: true,
            });
        }
    }
    out
}

/// Nama dari buku kontak ponsel (sinkronisasi app state).
pub fn contact_names(jid: &Jid, action: &wa::sync_action_value::ContactAction) -> Vec<NameOffer> {
    let name = action
        .full_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .or_else(|| {
            action
                .first_name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
        });
    let Some(name) = name else {
        return Vec::new();
    };
    let mut keys = vec![jid.to_non_ad_string()];
    for extra in [&action.pn_jid, &action.lid_jid].into_iter().flatten() {
        let extra = normalize_jid(extra);
        if !extra.is_empty() && !keys.contains(&extra) {
            keys.push(extra);
        }
    }
    keys.into_iter()
        .map(|jid| NameOffer {
            jid,
            name: name.to_owned(),
            source: NameSource::Resmi,
        })
        .collect()
}

#[cfg(test)]
// Tipe pustaka bertanda `non_exhaustive` tidak bisa dibuat dengan `..Default::default()`
// dari luar crate-nya, jadi uji mengisi bidangnya setelah `default()`.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use whatsapp_rust::Timestamp;

    fn teks(text: &str) -> wa::Message {
        wa::Message::text(text)
    }

    fn masuk_dm(chat: Jid, id: &str, ts: i64, push: &str, message: wa::Message) -> InboundMessage {
        let mut info = MessageInfo::default();
        info.source.chat = chat.clone();
        info.source.sender = chat;
        info.id = id.to_owned().into();
        info.push_name = push.into();
        info.timestamp = Timestamp::from_secs(ts).unwrap();
        InboundMessage::builder()
            .message(Arc::new(message))
            .info(Arc::new(info))
            .build()
    }

    #[test]
    fn teks_biasa_dan_teks_berkonteks_terbaca() {
        assert_eq!(body_of(&teks("halo")).as_deref(), Some("halo"));
        let mut ext = wa::Message::default();
        let mut e = wa::message::ExtendedTextMessage::default();
        e.text = Some("balasan".into());
        ext.extended_text_message = MessageField::some(e);
        assert_eq!(body_of(&ext).as_deref(), Some("balasan"));
    }

    #[test]
    fn pesan_non_teks_menjadi_penanda_dan_yang_tak_dikenal_diabaikan() {
        let mut gambar = wa::Message::default();
        gambar.image_message = MessageField::some(wa::message::ImageMessage::default());
        assert_eq!(body_of(&gambar).as_deref(), Some("[Gambar]"));

        let mut suara = wa::Message::default();
        let mut a = wa::message::AudioMessage::default();
        a.ptt = Some(true);
        suara.audio_message = MessageField::some(a);
        assert_eq!(body_of(&suara).as_deref(), Some("[Pesan suara]"));

        let mut stiker = wa::Message::default();
        stiker.sticker_message = MessageField::some(wa::message::StickerMessage::default());
        assert_eq!(body_of(&stiker).as_deref(), Some("[Stiker]"));

        // Pesan kosong/protokol (reaksi, hapus, kunci) tidak ditampilkan.
        assert_eq!(body_of(&wa::Message::default()), None);
        let mut reaksi = wa::Message::default();
        reaksi.reaction_message = MessageField::some(wa::message::ReactionMessage::default());
        assert_eq!(body_of(&reaksi), None);
    }

    #[test]
    fn gambar_dengan_keterangan_menampilkan_keterangan() {
        let mut gambar = wa::Message::default();
        let mut img = wa::message::ImageMessage::default();
        img.caption = Some("  liburan  ".into());
        gambar.image_message = MessageField::some(img);
        assert_eq!(body_of(&gambar).as_deref(), Some("[Gambar] liburan"));
    }

    #[test]
    fn pesan_masuk_pribadi_diterjemahkan() {
        let m = masuk_dm(Jid::pn("62811"), "ABC1", 1700, "Budi", teks("halo"));
        let hasil = inbound_to_new(&m, &[]).unwrap();
        let p = &hasil.new.message;
        assert_eq!(p.chat_id, "62811@s.whatsapp.net");
        assert_eq!(p.sender, "62811@s.whatsapp.net");
        assert_eq!(p.id, "ABC1");
        assert_eq!(p.text, "halo");
        assert_eq!(p.timestamp, 1700);
        assert!(!p.from_me);
        assert_eq!(p.sender_name.as_deref(), Some("Budi"));
        assert_eq!(hasil.new.kind, ChatKind::Direct);
        assert!(!hasil.new.read);
        let nama = hasil.name.unwrap();
        assert_eq!(nama.jid, "62811@s.whatsapp.net");
        assert_eq!(nama.name, "Budi");
        assert_eq!(nama.source, NameSource::PushName);
    }

    #[test]
    fn pesan_dari_ponsel_sendiri_masuk_ke_chat_penerima_dan_sudah_dibaca() {
        let mut info = MessageInfo::default();
        info.source.chat = Jid::pn("62822");
        info.source.sender = Jid::pn("62899");
        info.source.is_from_me = true;
        info.id = "OUT1".to_owned().into();
        info.timestamp = Timestamp::from_secs(50).unwrap();
        let m = InboundMessage::builder()
            .message(Arc::new(teks("dari HP")))
            .info(Arc::new(info))
            .build();
        let hasil = inbound_to_new(&m, &[]).unwrap();
        assert_eq!(hasil.new.message.chat_id, "62822@s.whatsapp.net");
        assert_eq!(hasil.new.message.sender, SENDER_SAYA);
        assert!(hasil.new.message.from_me);
        assert!(hasil.new.read);
        assert!(hasil.name.is_none());
    }

    #[test]
    fn pesan_grup_memakai_pengirim_sebenarnya() {
        let mut info = MessageInfo::default();
        info.source.chat = Jid::group("1203");
        info.source.sender = Jid::pn("62811");
        info.source.is_group = true;
        info.id = "G1".to_owned().into();
        info.push_name = "Sari".into();
        info.timestamp = Timestamp::from_secs(9).unwrap();
        let m = InboundMessage::builder()
            .message(Arc::new(teks("rapat jam 9")))
            .info(Arc::new(info))
            .build();
        let hasil = inbound_to_new(&m, &[]).unwrap();
        assert_eq!(hasil.new.message.chat_id, "1203@g.us");
        assert_eq!(hasil.new.message.sender, "62811@s.whatsapp.net");
        assert_eq!(hasil.new.kind, ChatKind::Group);
        assert_eq!(hasil.name.unwrap().jid, "62811@s.whatsapp.net");
    }

    #[test]
    fn chat_lid_memakai_nomor_telepon_bila_tersedia() {
        let mut info = MessageInfo::default();
        info.source.chat = Jid::lid("987654");
        info.source.sender = Jid::lid("987654");
        info.source.sender_alt = Some(Jid::pn("62811"));
        info.id = "L1".to_owned().into();
        info.timestamp = Timestamp::from_secs(5).unwrap();
        let m = InboundMessage::builder()
            .message(Arc::new(teks("hai")))
            .info(Arc::new(info))
            .build();
        let hasil = inbound_to_new(&m, &[]).unwrap();
        assert_eq!(hasil.new.message.chat_id, "62811@s.whatsapp.net");
    }

    #[test]
    fn chat_lid_tanpa_nomor_tetap_memakai_lid() {
        let m = masuk_dm(Jid::lid("987654"), "L2", 5, "", teks("hai"));
        let hasil = inbound_to_new(&m, &[]).unwrap();
        assert_eq!(hasil.new.message.chat_id, "987654@lid");
        assert!(
            hasil.name.is_none(),
            "tanpa push name tidak ada nama untuk ditawarkan"
        );
    }

    #[test]
    fn status_dan_kanal_dan_pesan_tak_tampil_dilewati() {
        let mut status = MessageInfo::default();
        status.is_status_stanza = true;
        status.source.chat = Jid::status_broadcast();
        let m = InboundMessage::builder()
            .message(Arc::new(teks("status")))
            .info(Arc::new(status))
            .build();
        assert!(inbound_to_new(&m, &[]).is_none());

        let kanal = masuk_dm(Jid::newsletter("123"), "N1", 1, "", teks("berita"));
        assert!(inbound_to_new(&kanal, &[]).is_none());

        let kosong = masuk_dm(Jid::pn("62811"), "E1", 1, "", wa::Message::default());
        assert!(inbound_to_new(&kosong, &[]).is_none());
    }

    fn web_msg(
        id: &str,
        dari_saya: bool,
        ts: u64,
        participant: Option<&str>,
        text: &str,
    ) -> wa::HistorySyncMsg {
        let mut key = wa::MessageKey::default();
        key.id = Some(id.into());
        key.from_me = Some(dari_saya);
        key.participant = participant.map(str::to_owned);
        let mut web = wa::WebMessageInfo::default();
        web.key = MessageField::some(key);
        web.message = MessageField::some(wa::Message::text(text));
        web.message_timestamp = Some(ts);
        web.push_name = Some("Pengirim".into());
        let mut entry = wa::HistorySyncMsg::default();
        entry.message = MessageField::some(web);
        entry
    }

    #[test]
    fn riwayat_diimpor_dengan_nama_dan_pesan() {
        let mut dm = wa::Conversation::default();
        dm.id = "62811@s.whatsapp.net".into();
        dm.name = Some("Budi Santoso".into());
        dm.messages = vec![
            web_msg("m1", false, 100, None, "halo"),
            web_msg("m2", true, 101, None, "hai juga"),
        ];
        let mut grup = wa::Conversation::default();
        grup.id = "1203@g.us".into();
        grup.display_name = Some("Keluarga".into());
        grup.messages = vec![web_msg(
            "g1",
            false,
            200,
            Some("62822:5@s.whatsapp.net"),
            "rapat",
        )];
        let mut status = wa::Conversation::default();
        status.id = "status@broadcast".into();
        status.messages = vec![web_msg("s1", false, 1, None, "diabaikan")];
        let mut sync = wa::HistorySync::default();
        sync.conversations = vec![dm, grup, status];
        let mut pn = wa::Pushname::default();
        pn.id = Some("62833@s.whatsapp.net".into());
        pn.pushname = Some("Dewi".into());
        sync.pushnames = vec![pn];

        let hasil = import_history(&sync, &[]);
        assert_eq!(hasil.messages.len(), 3, "status@broadcast dilewati");
        assert!(
            hasil.messages.iter().all(|m| m.read),
            "riwayat dianggap dibaca"
        );

        let m1 = &hasil.messages[0].message;
        assert_eq!(
            (m1.chat_id.as_str(), m1.sender.as_str()),
            ("62811@s.whatsapp.net", "62811@s.whatsapp.net")
        );
        assert_eq!(m1.timestamp, 100);
        let m2 = &hasil.messages[1].message;
        assert!(m2.from_me);
        assert_eq!(m2.sender, SENDER_SAYA);
        let g = &hasil.messages[2].message;
        assert_eq!(g.sender, "62822@s.whatsapp.net", "bagian perangkat dibuang");
        assert_eq!(hasil.messages[2].kind, ChatKind::Group);

        let nama = |jid: &str| {
            hasil
                .names
                .iter()
                .find(|n| n.jid == jid)
                .map(|n| (n.name.as_str(), n.source))
        };
        assert_eq!(
            nama("62811@s.whatsapp.net"),
            Some(("Budi Santoso", NameSource::Riwayat))
        );
        assert_eq!(nama("1203@g.us"), Some(("Keluarga", NameSource::Riwayat)));
        assert_eq!(
            nama("62833@s.whatsapp.net"),
            Some(("Dewi", NameSource::PushName))
        );
    }

    #[test]
    fn riwayat_melewati_pesan_tanpa_id_atau_tanpa_isi_dan_grup_tanpa_pengirim() {
        let mut conv = wa::Conversation::default();
        conv.id = "1203@g.us".into();
        let tanpa_id = web_msg("", false, 1, Some("62822@s.whatsapp.net"), "x");
        let mut kosong = web_msg("k", false, 2, Some("62822@s.whatsapp.net"), "x");
        if let Some(web) = kosong.message.as_option() {
            let mut w = web.clone();
            w.message = MessageField::some(wa::Message::default());
            kosong.message = MessageField::some(w);
        }
        let tanpa_pengirim = web_msg("p", false, 3, None, "x");
        let baik = web_msg("b", false, 4, Some("62822@s.whatsapp.net"), "ok");
        conv.messages = vec![tanpa_id, kosong, tanpa_pengirim, baik];
        let mut sync = wa::HistorySync::default();
        sync.conversations = vec![conv];
        let hasil = import_history(&sync, &[]);
        assert_eq!(hasil.messages.len(), 1);
        assert_eq!(hasil.messages[0].message.id, "b");
    }

    #[test]
    fn riwayat_chat_lid_dengan_pn_memakai_pn() {
        let mut conv = wa::Conversation::default();
        conv.id = "987654@lid".into();
        conv.pn_jid = Some("62811@s.whatsapp.net".into());
        conv.messages = vec![web_msg("m", false, 5, None, "hai")];
        let mut sync = wa::HistorySync::default();
        sync.conversations = vec![conv];
        let hasil = import_history(&sync, &[]);
        assert_eq!(hasil.messages[0].message.chat_id, "62811@s.whatsapp.net");
    }

    fn balasan(teks: &str, kutip: &str, peserta: &str, diteruskan: bool) -> wa::Message {
        let mut ctx = wa::ContextInfo::default();
        ctx.participant = Some(peserta.into());
        ctx.is_forwarded = Some(diteruskan);
        ctx.quoted_message = MessageField::some(wa::Message::text(kutip));
        let mut ext = wa::message::ExtendedTextMessage::default();
        ext.text = Some(teks.into());
        ext.context_info = MessageField::some(ctx);
        let mut msg = wa::Message::default();
        msg.extended_text_message = MessageField::some(ext);
        msg
    }

    #[test]
    fn balasan_membawa_kutipan_dan_pesan_sendiri_dikenali_dari_jid_perangkat_lain() {
        let saya = vec!["62899@s.whatsapp.net".to_owned()];
        let msg = balasan("setuju", "Besok jadi?", "62899:7@s.whatsapp.net", false);
        let (q, fwd) = kutipan_dan_diteruskan(&msg, &saya);
        assert_eq!(
            q,
            Some(Quote {
                sender: SENDER_SAYA.into(),
                text: "Besok jadi?".into()
            })
        );
        assert!(!fwd);
        // Pengirim lain dipertahankan (bagian perangkat dibuang) dan "diteruskan" terbaca.
        let msg = balasan("oke", "halo", "62811:2@s.whatsapp.net", true);
        let (q, fwd) = kutipan_dan_diteruskan(&msg, &saya);
        assert_eq!(q.unwrap().sender, "62811@s.whatsapp.net");
        assert!(fwd);
        // Pesan tanpa konteks.
        assert_eq!(kutipan_dan_diteruskan(&teks("polos"), &saya), (None, false));
    }

    #[test]
    fn kutipan_pesan_media_memakai_penanda_media() {
        let mut ctx = wa::ContextInfo::default();
        let mut gambar = wa::Message::default();
        gambar.image_message = MessageField::some(wa::message::ImageMessage::default());
        ctx.quoted_message = MessageField::some(gambar);
        let mut ext = wa::message::ExtendedTextMessage::default();
        ext.text = Some("bagus".into());
        ext.context_info = MessageField::some(ctx);
        let mut msg = wa::Message::default();
        msg.extended_text_message = MessageField::some(ext);
        let (q, _) = kutipan_dan_diteruskan(&msg, &[]);
        assert_eq!(q.unwrap().text, "[Gambar]");
    }

    #[test]
    fn pesan_masuk_balasan_tersimpan_dengan_kutipan_di_model() {
        let m = masuk_dm(
            Jid::pn("62811"),
            "R1",
            10,
            "Budi",
            balasan("siap", "Rapat jam 9", "62899@s.whatsapp.net", true),
        );
        let hasil = inbound_to_new(&m, &["62899@s.whatsapp.net".to_owned()]).unwrap();
        let p = &hasil.new.message;
        assert_eq!(p.text, "siap");
        assert_eq!(p.quote.as_ref().unwrap().sender, SENDER_SAYA);
        assert!(p.forwarded);
    }

    fn protokol(
        jenis: wa::message::protocol_message::Type,
        id: &str,
        baru: Option<&str>,
    ) -> wa::Message {
        let mut key = wa::MessageKey::default();
        key.id = Some(id.into());
        let mut proto = wa::message::ProtocolMessage::default();
        proto.key = MessageField::some(key);
        proto.r#type = Some(jenis);
        if let Some(teks) = baru {
            proto.edited_message = MessageField::some(wa::Message::text(teks));
        }
        let mut msg = wa::Message::default();
        msg.protocol_message = MessageField::some(proto);
        msg
    }

    #[test]
    fn perintah_hapus_dan_edit_dikenali_dengan_arah_yang_benar() {
        use wa::message::protocol_message::Type;
        let hapus = masuk_dm(
            Jid::pn("62811"),
            "X1",
            5,
            "",
            protokol(Type::REVOKE, "TARGET", None),
        );
        match inbound_aksi(&hapus, &[]) {
            Some(Aksi::Hapus { id, from_me }) => {
                assert_eq!((id.as_str(), from_me), ("TARGET", false))
            }
            lain => panic!("seharusnya Hapus: {lain:?}"),
        }
        let edit = masuk_dm(
            Jid::pn("62811"),
            "X2",
            6,
            "",
            protokol(Type::MESSAGE_EDIT, "TARGET", Some("sudah benar")),
        );
        match inbound_aksi(&edit, &[]) {
            Some(Aksi::Edit { id, text, .. }) => {
                assert_eq!((id.as_str(), text.as_str()), ("TARGET", "sudah benar"))
            }
            lain => panic!("seharusnya Edit: {lain:?}"),
        }
        // Dari perangkat kita sendiri yang lain: targetnya pesan milik kita.
        let mut info = MessageInfo::default();
        info.source.chat = Jid::pn("62811");
        info.source.sender = Jid::pn("62899");
        info.source.is_from_me = true;
        info.id = "X3".to_owned().into();
        info.timestamp = Timestamp::from_secs(7).unwrap();
        let sendiri = InboundMessage::builder()
            .message(Arc::new(protokol(Type::REVOKE, "MILIKKU", None)))
            .info(Arc::new(info))
            .build();
        assert!(matches!(
            inbound_aksi(&sendiri, &[]),
            Some(Aksi::Hapus { from_me: true, .. })
        ));
    }

    #[test]
    fn protokol_lain_atau_tanpa_kunci_diabaikan() {
        use wa::message::protocol_message::Type;
        let lain = masuk_dm(
            Jid::pn("62811"),
            "X4",
            5,
            "",
            protokol(Type::EPHEMERAL_SETTING, "T", None),
        );
        assert!(inbound_aksi(&lain, &[]).is_none());
        // Edit tanpa isi baru yang bisa dibaca tidak dianggap edit.
        let edit_kosong = masuk_dm(
            Jid::pn("62811"),
            "X5",
            5,
            "",
            protokol(Type::MESSAGE_EDIT, "T", None),
        );
        assert!(inbound_aksi(&edit_kosong, &[]).is_none());
    }

    #[test]
    fn pesan_biasa_tetap_menjadi_aksi_baru() {
        let m = masuk_dm(Jid::pn("62811"), "N1", 5, "Budi", teks("halo"));
        assert!(matches!(inbound_aksi(&m, &[]), Some(Aksi::Baru(_))));
    }

    #[test]
    fn aturan_status_dari_tanda_terima() {
        use ReceiptType::*;
        let s = |t: ReceiptType, grup, sendiri| status_dari_receipt(&t, grup, sendiri);
        assert_eq!(s(Delivered, false, false), Some(MessageStatus::Sampai));
        assert_eq!(s(Read, false, false), Some(MessageStatus::Dibaca));
        assert_eq!(s(Played, false, false), Some(MessageStatus::Dibaca));
        // Di grup, "dibaca" satu orang belum berarti semua: tidak jadi biru.
        assert_eq!(s(Read, true, false), Some(MessageStatus::Sampai));
        assert_eq!(s(Delivered, true, false), Some(MessageStatus::Sampai));
        // Dari perangkat kita sendiri dan jenis lain: diabaikan.
        assert_eq!(s(Read, false, true), None);
        assert_eq!(s(Retry, false, false), None);
        assert_eq!(s(Sender, false, false), None);
    }

    #[test]
    fn status_pesan_keluar_dari_riwayat_dan_kutipan_riwayat() {
        use wa::web_message_info::Status;
        let mut conv = wa::Conversation::default();
        conv.id = "62811@s.whatsapp.net".into();
        let mut entri = Vec::new();
        for (id, status) in [
            ("a", Some(Status::SERVER_ACK)),
            ("b", Some(Status::DELIVERY_ACK)),
            ("c", Some(Status::READ)),
            ("d", Some(Status::PLAYED)),
            ("e", None),
        ] {
            let mut e = web_msg(id, true, 100, None, "teks");
            if let Some(web) = e.message.as_option() {
                let mut w = web.clone();
                w.status = status;
                e.message = MessageField::some(w);
            }
            entri.push(e);
        }
        // Pesan masuk berisi balasan yang mengutip pesan kita.
        let mut balas = web_msg("f", false, 101, None, "x");
        if let Some(web) = balas.message.as_option() {
            let mut w = web.clone();
            w.message = MessageField::some(balasan(
                "setuju",
                "usul saya",
                "62899@s.whatsapp.net",
                false,
            ));
            balas.message = MessageField::some(w);
        }
        entri.push(balas);
        conv.messages = entri;
        let mut sync = wa::HistorySync::default();
        sync.conversations = vec![conv];
        let hasil = import_history(&sync, &["62899@s.whatsapp.net".to_owned()]);
        let status: Vec<_> = hasil
            .messages
            .iter()
            .take(5)
            .map(|m| m.message.status)
            .collect();
        assert_eq!(
            status,
            [
                MessageStatus::Terkirim,
                MessageStatus::Sampai,
                MessageStatus::Dibaca,
                MessageStatus::Dibaca,
                MessageStatus::Terkirim
            ]
        );
        let balasan_msg = &hasil.messages[5].message;
        assert_eq!(balasan_msg.status, MessageStatus::Diterima);
        assert_eq!(balasan_msg.quote.as_ref().unwrap().sender, SENDER_SAYA);
        assert_eq!(balasan_msg.quote.as_ref().unwrap().text, "usul saya");
    }

    #[test]
    fn nama_kontak_dari_buku_alamat_didaftarkan_di_semua_alamat() {
        let mut aksi = wa::sync_action_value::ContactAction::default();
        aksi.full_name = Some("Budi Santoso".into());
        aksi.first_name = Some("Budi".into());
        aksi.lid_jid = Some("987654@lid".into());
        aksi.pn_jid = Some("62811@s.whatsapp.net".into());
        let hasil = contact_names(&Jid::pn("62811"), &aksi);
        let kunci: Vec<_> = hasil.iter().map(|n| n.jid.as_str()).collect();
        assert_eq!(kunci, ["62811@s.whatsapp.net", "987654@lid"]);
        assert!(
            hasil
                .iter()
                .all(|n| n.name == "Budi Santoso" && n.source == NameSource::Resmi)
        );
    }

    #[test]
    fn kontak_memakai_nama_depan_bila_nama_lengkap_kosong_dan_diam_bila_tanpa_nama() {
        let mut aksi = wa::sync_action_value::ContactAction::default();
        aksi.first_name = Some("Budi".into());
        assert_eq!(contact_names(&Jid::pn("62811"), &aksi)[0].name, "Budi");
        let kosong = wa::sync_action_value::ContactAction::default();
        assert!(contact_names(&Jid::pn("62811"), &kosong).is_empty());
    }

    #[test]
    fn normalisasi_jid_membuang_perangkat_dan_tahan_masukan_aneh() {
        assert_eq!(
            normalize_jid("62811:7@s.whatsapp.net"),
            "62811@s.whatsapp.net"
        );
        assert_eq!(normalize_jid("1203@g.us"), "1203@g.us");
    }
}
