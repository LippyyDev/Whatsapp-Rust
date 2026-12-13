//! Pratinjau tampilan dengan data contoh. Tanpa backend dan tanpa jaringan:
//! tidak ada koneksi ke WhatsApp sama sekali. Dipakai untuk memeriksa tata
//! letak, bukan bagian dari aplikasi.
//!
//! Jalankan: `cargo run --example pratinjau -- <layar>`
//! dengan layar salah satu dari: qr, lama, kedaluwarsa, daftar, chat, grup, logout

use std::sync::{Arc, Mutex};

use eframe::egui;
use obrolan::app::ObrolanApp;
use obrolan::events::BackendEvent;
use obrolan::model::{ChatKind, ChatMessage, MessageStatus, NameSource};
use obrolan::store::{NewMessage, SharedStore, Store};

const BUDI: &str = "62811000111@s.whatsapp.net";
const GRUP: &str = "120363000000000001@g.us";

fn pesan(
    chat: &str,
    id: &str,
    pengirim: &str,
    nama: Option<&str>,
    ts: i64,
    teks: &str,
    saya: bool,
) -> NewMessage {
    NewMessage {
        message: ChatMessage {
            id: id.into(),
            chat_id: chat.into(),
            sender: pengirim.into(),
            sender_name: nama.map(str::to_owned),
            from_me: saya,
            text: teks.into(),
            timestamp: ts,
            status: if saya {
                MessageStatus::Terkirim
            } else {
                MessageStatus::Diterima
            },
        },
        kind: ChatKind::from_jid(chat).unwrap(),
        read: saya,
    }
}

fn data_contoh() -> SharedStore {
    let mut store = Store::open_in_memory().unwrap();
    let sekarang = chrono::Utc::now().timestamp();
    let (m, h) = (60, 3600);
    let batch = vec![
        pesan(
            BUDI,
            "b1",
            BUDI,
            Some("Budi"),
            sekarang - 26 * h,
            "Besok jadi ketemu?",
            false,
        ),
        pesan(
            BUDI,
            "b2",
            "me",
            None,
            sekarang - 25 * h,
            "Jadi, jam 9 di kantor ya",
            true,
        ),
        pesan(
            BUDI,
            "b3",
            BUDI,
            Some("Budi"),
            sekarang - 3 * h,
            "Oke siap. Aku bawa laptop yang tadi kubilang.",
            false,
        ),
        pesan(
            BUDI,
            "b4",
            "me",
            None,
            sekarang - 2 * h,
            "Mantap 👍\nJangan lupa chargernya",
            true,
        ),
        pesan(
            BUDI,
            "b5",
            BUDI,
            Some("Budi"),
            sekarang - 5 * m,
            "Sip, sampai ketemu besok!",
            false,
        ),
        pesan(
            GRUP,
            "g1",
            "62822000222@s.whatsapp.net",
            Some("Sari"),
            sekarang - 40 * m,
            "Selamat pagi semuanya",
            false,
        ),
        pesan(
            GRUP,
            "g2",
            "62833000333@s.whatsapp.net",
            Some("Andi"),
            sekarang - 30 * m,
            "Pagi! Ada yang tahu rapat dimulai jam berapa?",
            false,
        ),
        pesan(
            GRUP,
            "g3",
            "me",
            None,
            sekarang - 20 * m,
            "Jam 10 di ruang rapat lantai 2",
            true,
        ),
        pesan(
            GRUP,
            "g4",
            "62822000222@s.whatsapp.net",
            Some("Sari"),
            sekarang - 2 * m,
            "Terima kasih, aku siapkan slidenya",
            false,
        ),
        pesan(
            "62844000444@s.whatsapp.net",
            "x1",
            "62844000444@s.whatsapp.net",
            None,
            sekarang - 8 * 86400,
            "[Gambar] foto liburan",
            false,
        ),
    ];
    store.insert_batch(&batch).unwrap();
    store
        .offer_name(BUDI, "Budi Santoso", NameSource::Resmi)
        .unwrap();
    store
        .offer_name(GRUP, "Tim Proyek Kantor", NameSource::Resmi)
        .unwrap();
    store
        .ensure_chat("120363000000000002@g.us", ChatKind::Group)
        .unwrap();
    store
        .offer_name(
            "120363000000000002@g.us",
            "Keluarga Besar",
            NameSource::Resmi,
        )
        .unwrap();
    Arc::new(Mutex::new(store))
}

fn main() -> eframe::Result {
    let layar = std::env::args().nth(1).unwrap_or_else(|| "chat".into());
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Obrolan (pratinjau)")
            .with_inner_size([1040.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Obrolan pratinjau",
        opsi,
        Box::new(move |cc| {
            ObrolanApp::setup(&cc.egui_ctx);
            let mut app = ObrolanApp::new(data_contoh(), None, None);
            match layar.as_str() {
                "qr" => {
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.apply_event(BackendEvent::Qr {
                        code: "2@Zm9udG9oLXBhaXJpbmctY29udG9oLWJ1a2FuLWt1bmNpLWFzbGkseHl6MTIzNDU2Nzg5MCxhYmNkZWZnaGlqa2xtbm9wcXJzdHV2d3h5ekFCQ0RFRkdISUpLTE1O,Y29udG9oLXB1YmxpYw==,bm9uY2U=,c2VjcmV0".into(),
                    });
                }
                "lama" => {
                    app.set_data_dir(std::path::PathBuf::from(
                        r"C:\Users\contoh\AppData\Roaming\Obrolan",
                    ));
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.set_waiting_for(std::time::Duration::from_secs(30));
                }
                "kedaluwarsa" => {
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.apply_event(BackendEvent::QrExpired);
                }
                other => {
                    app.apply_event(BackendEvent::Ready { paired: true });
                    app.apply_event(BackendEvent::Connected);
                    match other {
                        "chat" => app.open_chat_by_id(BUDI),
                        "grup" => app.open_chat_by_id(GRUP),
                        "logout" => {
                            app.open_chat_by_id(BUDI);
                            app.set_confirm_logout(true);
                        }
                        _ => {}
                    }
                }
            }
            Ok(Box::new(app))
        }),
    )
}
