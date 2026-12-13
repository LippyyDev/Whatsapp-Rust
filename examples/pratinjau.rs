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
use obrolan::model::{ChatKind, ChatMessage, MessageStatus, NameSource, Quote};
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
            ..Default::default()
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
            "Mantap 👍😂🔥❤️\nJangan lupa chargernya 🙏",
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
            "Selamat pagi semuanya ☀️😊",
            false,
        ),
        pesan(
            GRUP,
            "g2",
            "180000000000001@lid",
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
            "6285712345678@s.whatsapp.net",
            "x1",
            "6285712345678@s.whatsapp.net",
            None,
            sekarang - 8 * 86400,
            "[Gambar] foto liburan",
            false,
        ),
    ];
    // Variasi gelembung untuk memeriksa tampilan: kutipan, diteruskan, tautan,
    // format, diedit, dihapus, dan tiap tingkat centang.
    let variasi = |id: &str, ts: i64, teks: &str, saya: bool, ubah: &dyn Fn(&mut ChatMessage)| {
        let mut n = pesan(
            BUDI,
            id,
            if saya { "me" } else { BUDI },
            Some("Budi"),
            ts,
            teks,
            saya,
        );
        ubah(&mut n.message);
        n
    };
    let mut batch = batch;
    batch.push(variasi(
        "v1",
        sekarang - 90 * m,
        "Setuju, nanti saya kabari ya",
        true,
        &|m| {
            m.status = MessageStatus::Dibaca;
            m.quote = Some(Quote {
                sender: BUDI.into(),
                text: "Besok jadi ketemu? Kalau jadi, kabari jam berapa kira-kira bisa.".into(),
            });
        },
    ));
    batch.push(variasi("v2", sekarang - 80 * m, "Ini *pengumuman penting* dari kampus, _harap dibaca_. Info lengkap: https://contoh.ac.id/info/semester_baru", false, &|m| m.forwarded = true));
    batch.push(variasi(
        "v3",
        sekarang - 70 * m,
        "Pesan yang tadi salah ketik",
        false,
        &|m| m.deleted = true,
    ));
    batch.push(variasi(
        "v4",
        sekarang - 60 * m,
        "Rapat dipindah ke jam 10, sudah *diperbaiki* ya",
        true,
        &|m| {
            m.edited = true;
            m.status = MessageStatus::Sampai;
        },
    ));
    batch.push(variasi("v5", sekarang - 50 * m, "oke", true, &|m| {
        m.status = MessageStatus::Terkirim
    }));
    batch.push(variasi(
        "v6",
        sekarang - 45 * m,
        "Pesan ini dihapus",
        true,
        &|m| m.deleted = true,
    ));
    store.insert_batch(&batch).unwrap();
    store
        .offer_name(BUDI, "Budi Santoso", NameSource::Resmi)
        .unwrap();
    store
        .offer_name(GRUP, "Tim Proyek Kantor", NameSource::Resmi)
        .unwrap();
    // Sari tersimpan di kontak; Andi bukan kontak dan hanya dikenal lewat LID
    // yang nomornya sudah dipetakan, jadi tampil "+62 813-… ~Andi".
    store
        .offer_name("62822000222@s.whatsapp.net", "Sari", NameSource::Resmi)
        .unwrap();
    store
        .offer_alias("180000000000001@lid", "6281398765432@s.whatsapp.net")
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
            let ctx = cc.egui_ctx.clone();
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
            // Foto profil buatan (gradien warna) agar tampilan avatar bulat terlihat.
            for (jid, a, b) in [
                (BUDI, [230u8, 160, 60], [200u8, 60, 90]),
                (GRUP, [60, 150, 220], [40, 200, 160]),
                (
                    "62822000222@s.whatsapp.net",
                    [150, 90, 220],
                    [230, 120, 180],
                ),
            ] {
                let mut png = Vec::new();
                let gambar = image::RgbaImage::from_fn(96, 96, |x, y| {
                    let t = (x + y) as f32 / 190.0;
                    let m = |i: usize| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8;
                    image::Rgba([m(0), m(1), m(2), 255])
                });
                image::DynamicImage::ImageRgba8(gambar)
                    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                    .unwrap();
                app.terima_foto(&ctx, jid.to_owned(), &png);
            }
            Ok(Box::new(app))
        }),
    )
}
