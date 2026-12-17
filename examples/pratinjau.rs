//! Pratinjau tampilan dengan data contoh. Tanpa backend dan tanpa jaringan:
//! tidak ada koneksi ke WhatsApp sama sekali. Dipakai untuk memeriksa tata
//! letak, bukan bagian dari aplikasi.
//!
//! Jalankan: `cargo run --example pratinjau -- <layar>`
//! dengan layar salah satu dari: qr, lama, kedaluwarsa, daftar, chat, grup, logout

use std::sync::{Arc, Mutex};

use eframe::egui;
use rustwa::app::RustWaApp;
use rustwa::events::BackendEvent;
use rustwa::media::HasilMedia;
use rustwa::model::{
    ChatKind, ChatMessage, InfoMedia, JenisMedia, MessageStatus, NameSource, Quote,
};
use rustwa::store::{NewMessage, SharedStore, Store};

const BUDI: &str = "62811000111@s.whatsapp.net";
const GRUP: &str = "120363000000000001@g.us";
const RINA: &str = "6281298765432@s.whatsapp.net";
/// Akun sendiri di data contoh.
const SAYA: &str = "6289900000999@s.whatsapp.net";

/// Gambar gradien buatan (PNG) sebagai pengganti foto sungguhan.
fn gradien(l: u32, t: u32, a: [u8; 3], b: [u8; 3]) -> image::RgbaImage {
    image::RgbaImage::from_fn(l, t, |x, y| {
        let u = (x as f32 / l as f32 + y as f32 / t as f32) / 2.0;
        let m = |i: usize| (f32::from(a[i]) * (1.0 - u) + f32::from(b[i]) * u) as u8;
        image::Rgba([m(0), m(1), m(2), 255])
    })
}

fn png(gambar: &image::RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(gambar.clone())
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// Stiker buatan: wajah tersenyum kuning dengan latar transparan.
/// Halaman dokumen tiruan: kertas putih dengan judul dan baris teks abu-abu.
fn halaman_contoh() -> image::RgbaImage {
    let mut img = image::RgbaImage::from_pixel(240, 340, image::Rgba([255, 255, 255, 255]));
    for y in 30..44 {
        for x in 24..170 {
            img.put_pixel(x, y, image::Rgba([40, 40, 40, 255]));
        }
    }
    for baris in 0..14 {
        let y0 = 70 + baris * 16;
        let panjang = if baris % 4 == 3 { 120 } else { 190 };
        for y in y0..y0 + 6 {
            for x in 24..24 + panjang {
                img.put_pixel(x, y, image::Rgba([170, 170, 170, 255]));
            }
        }
    }
    img
}

fn stiker() -> image::RgbaImage {
    image::RgbaImage::from_fn(256, 256, |x, y| {
        let (dx, dy) = (x as f32 - 128.0, y as f32 - 128.0);
        let r = (dx * dx + dy * dy).sqrt();
        let mata = ((dx.abs() - 40.0).powi(2) + (dy + 30.0).powi(2)).sqrt() < 14.0;
        let senyum = (r - 62.0).abs() < 7.0 && dy > 20.0;
        if r > 110.0 {
            image::Rgba([0, 0, 0, 0])
        } else if r > 102.0 {
            image::Rgba([255, 255, 255, 255])
        } else if mata || senyum {
            image::Rgba([70, 45, 20, 255])
        } else {
            image::Rgba([255, 204, 51, 255])
        }
    })
}

fn lampiran(
    id: &str,
    pengirim: &str,
    ts: i64,
    teks: &str,
    saya: bool,
    media: InfoMedia,
) -> NewMessage {
    let mut m = pesan(RINA, id, pengirim, None, ts, teks, saya);
    m.message.media = Some(Box::new(media));
    m
}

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
        media_proto: None,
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
    let foto = InfoMedia {
        jenis: JenisMedia::Gambar,
        thumb: Some(png(&gradien(64, 48, [40, 120, 200], [240, 180, 90]))),
        lebar: 1600,
        tinggi: 1200,
        ..Default::default()
    };
    let media = vec![
        lampiran(
            "r1",
            RINA,
            sekarang - 3 * h,
            "Pemandangan dari puncak 😍",
            false,
            foto.clone(),
        ),
        lampiran(
            "r2",
            "me",
            sekarang - 3 * h + 5 * m,
            "",
            true,
            InfoMedia {
                lebar: 1080,
                tinggi: 1350,
                ..foto.clone()
            },
        ),
        lampiran(
            "r3",
            RINA,
            sekarang - 2 * h,
            "",
            false,
            InfoMedia {
                jenis: JenisMedia::Stiker,
                ..Default::default()
            },
        ),
        lampiran(
            "r4",
            RINA,
            sekarang - 2 * h + 3 * m,
            "Lihat ini",
            false,
            InfoMedia {
                jenis: JenisMedia::Video,
                thumb: Some(png(&gradien(64, 36, [30, 30, 60], [120, 60, 160]))),
                lebar: 1280,
                tinggi: 720,
                detik: 74,
                ..Default::default()
            },
        ),
        lampiran(
            "r5",
            "me",
            sekarang - 90 * m,
            "",
            true,
            InfoMedia {
                jenis: JenisMedia::Dokumen,
                nama: Some("Laporan Proyek Q3.pdf".into()),
                ukuran: 1_468_006,
                detik: 12,
                detail: Some("application/pdf".into()),
                thumb: Some(png(&halaman_contoh())),
                ..Default::default()
            },
        ),
        lampiran(
            "r6",
            RINA,
            sekarang - 80 * m,
            "",
            false,
            InfoMedia {
                jenis: JenisMedia::PesanSuara,
                detik: 23,
                ukuran: 41_000,
                // Gelombang 64 nilai seperti kiriman WhatsApp.
                thumb: Some(
                    (0..64u32)
                        .map(|i| (20 + (i * 37 % 61) + if i % 9 < 4 { 30 } else { 0 }) as u8)
                        .collect(),
                ),
                ..Default::default()
            },
        ),
        lampiran(
            "r7",
            RINA,
            sekarang - 70 * m,
            "",
            false,
            InfoMedia {
                jenis: JenisMedia::Lokasi,
                nama: Some("Kafe Senja".into()),
                detail: Some("-6.200000,106.816666\nJl. Sudirman No. 1, Jakarta".into()),
                ..Default::default()
            },
        ),
        lampiran(
            "r8",
            RINA,
            sekarang - 60 * m,
            "",
            false,
            InfoMedia {
                jenis: JenisMedia::Polling,
                nama: Some("Makan siang di mana?".into()),
                detail: Some("Bakso Pak Kumis\nSoto Betawi\nNasi Padang".into()),
                ..Default::default()
            },
        ),
        lampiran(
            "r9",
            RINA,
            sekarang - 50 * m,
            "",
            false,
            InfoMedia {
                jenis: JenisMedia::Kontak,
                nama: Some("Dimas Pratama".into()),
                ..Default::default()
            },
        ),
    ];
    store.insert_batch(&media).unwrap();
    store.offer_name(RINA, "Rina", NameSource::Resmi).unwrap();
    // Contoh tab lain: panggilan, status, komunitas.
    use rustwa::model::{CatatanPanggilan, STATUS_JID, StatusPanggilan};
    for (i, (peer, status, video)) in [
        (BUDI, StatusPanggilan::TakTerjawab, false),
        (RINA, StatusPanggilan::Dijawab, true),
        (
            "62822000222@s.whatsapp.net",
            StatusPanggilan::Ditolak,
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        store
            .catat_panggilan(&CatatanPanggilan {
                call_id: format!("C{i}"),
                peer: peer.into(),
                ts: sekarang - (i as i64 + 1) * 3 * h,
                video,
                status,
            })
            .unwrap();
    }
    let mut st = Vec::new();
    for (id, dari, menit, teks) in [
        ("s1", RINA, 90, "Liburan dimulai! ☀️🌴"),
        ("s2", RINA, 30, "Sampai jumpa minggu depan 👋"),
        ("s3", BUDI, 200, "Kerja kerja kerja 💻"),
    ] {
        let mut m = pesan(RINA, id, dari, None, sekarang - menit * m, teks, false);
        m.message.chat_id = STATUS_JID.into();
        m.read = true;
        st.push(m);
    }
    store.insert_batch(&st).unwrap();
    store
        .set_hierarki("120363000000000009@g.us", None, true)
        .unwrap();
    store
        .set_hierarki(
            "120363000000000002@g.us",
            Some("120363000000000009@g.us"),
            false,
        )
        .unwrap();
    store
        .set_hierarki(GRUP, Some("120363000000000009@g.us"), false)
        .unwrap();
    store
        .offer_name(
            "120363000000000009@g.us",
            "Warga Perumahan Asri",
            NameSource::Resmi,
        )
        .unwrap();

    // Reaksi contoh pada beberapa pesan.
    store.set_reaksi(RINA, "r1", "me", "😍", sekarang).unwrap();
    store.set_reaksi(RINA, "r1", RINA, "🔥", sekarang).unwrap();
    store.set_reaksi(RINA, "r5", RINA, "👍", sekarang).unwrap();
    store.set_reaksi(BUDI, "b5", "me", "❤️", sekarang).unwrap();
    store.set_reaksi(BUDI, "b5", BUDI, "❤️", sekarang).unwrap();
    // Polling di grup, dengan suara.
    let mut poll = pesan(
        GRUP,
        "g5",
        "62822000222@s.whatsapp.net",
        Some("Sari"),
        sekarang - m,
        "",
        false,
    );
    poll.message.media = Some(Box::new(InfoMedia {
        jenis: JenisMedia::Polling,
        nama: Some("Makan siang setelah rapat di mana?".into()),
        detail: Some("Bakso Pak Kumis\nSoto Lamongan\nNasi Padang".into()),
        detik: 1,
        ..Default::default()
    }));
    store.insert_message(&poll).unwrap();
    store
        .set_polling(GRUP, "g5", "62822000222@s.whatsapp.net", &[1u8; 32])
        .unwrap();
    for (siapa, pilih) in [
        ("62822000222@s.whatsapp.net", "Soto Lamongan"),
        ("180000000000001@lid", "Soto Lamongan"),
        ("me", "Nasi Padang"),
    ] {
        store
            .set_suara(GRUP, "g5", siapa, &[pilih.to_owned()], sekarang)
            .unwrap();
    }
    // Pesan dengan pratinjau tautan.
    let mut tautan = pesan(
        BUDI,
        "b6",
        BUDI,
        Some("Budi"),
        sekarang - 10 * m,
        "Lihat ini, klien WA buatan sendiri https://github.com/LippyyDev/Whatsapp-Rust",
        false,
    );
    tautan.message.media = Some(Box::new(InfoMedia {
        jenis: JenisMedia::Tautan,
        thumb: Some(png(&gradien(96, 96, [40, 200, 140], [10, 110, 90]))),
        nama: Some("RustWA: klien WhatsApp Desktop dengan Rust".into()),
        detail: Some(
            "https://github.com/LippyyDev/Whatsapp-Rust\nKlien WhatsApp tidak resmi untuk Windows, antarmuka egui.".into(),
        ),
        ..Default::default()
    }));
    store.insert_message(&tautan).unwrap();
    store.set_bintang(BUDI, "b2", true).unwrap();
    store.set_bintang(BUDI, "b3", true).unwrap();
    // Contoh pengaturan chat: Budi disematkan, grup keluarga dibisukan,
    // satu chat diarsipkan.
    use rustwa::model::AksiChat;
    store
        .atur_chat(BUDI, AksiChat::Sematkan(true), sekarang)
        .unwrap();
    store
        .atur_chat(
            "120363000000000002@g.us",
            AksiChat::Bisukan(Some(-1)),
            sekarang,
        )
        .unwrap();
    store
        .atur_chat(
            "6285712345678@s.whatsapp.net",
            AksiChat::Arsipkan(true),
            sekarang,
        )
        .unwrap();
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
            .with_title("RustWA (pratinjau)")
            .with_inner_size(match layar.as_str() {
                "media2" => [1040.0, 1500.0],
                "info" | "infogrup" | "cari" | "berbintang" => [1280.0, 760.0],
                "infogrup2" => [1280.0, 1300.0],
                "tampilan" => [1280.0, 1500.0],
                _ => [1040.0, 700.0],
            }),
        ..Default::default()
    };
    eframe::run_native(
        "RustWA pratinjau",
        opsi,
        Box::new(move |cc| {
            RustWaApp::setup(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let mut app = RustWaApp::new(data_contoh(), None, None);
            if let Some(rs) = &cc.wgpu_render_state {
                app.set_format_layar(rs.target_format);
            }
            // RUSTWA_KACA=1 menyalakan mode Liquid Glass; RUSTWA_LATAR=n memilih gradien.
            if std::env::var("RUSTWA_KACA").is_ok() {
                app.atur_lokal(|l| l.kaca.aktif = true);
            }
            if let Ok(n) = std::env::var("RUSTWA_LATAR").map(|v| v.parse::<u8>().unwrap_or(0)) {
                app.atur_lokal(|l| l.latar = rustwa::pengaturan::Latar::Gradien(n));
            }
            if let Ok(a) = std::env::var("RUSTWA_AKSEN") {
                let aksen = rustwa::pengaturan::Aksen::SEMUA
                    .into_iter()
                    .find(|x| x.kode() == a)
                    .unwrap_or(rustwa::pengaturan::Aksen::Hijau);
                app.atur_lokal(|l| l.aksen = aksen);
            }
            // RUSTWA_TEMA=terang untuk melihat tema terang.
            if std::env::var("RUSTWA_TEMA").as_deref() == Ok("terang") {
                app.set_tema(rustwa::pengaturan::Tema::Terang);
            }
            match layar.as_str() {
                "qr" => {
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.apply_event(BackendEvent::Qr {
                        code: "2@Zm9udG9oLXBhaXJpbmctY29udG9oLWJ1a2FuLWt1bmNpLWFzbGkseHl6MTIzNDU2Nzg5MCxhYmNkZWZnaGlqa2xtbm9wcXJzdHV2d3h5ekFCQ0RFRkdISUpLTE1O,Y29udG9oLXB1YmxpYw==,bm9uY2U=,c2VjcmV0".into(),
                    });
                }
                "lama" => {
                    app.set_data_dir(std::path::PathBuf::from(
                        r"C:\Users\contoh\AppData\Roaming\RustWA",
                    ));
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.set_waiting_for(std::time::Duration::from_secs(30));
                }
                "nomor" | "kode" => {
                    app.apply_event(BackendEvent::Ready { paired: false });
                    app.apply_event(BackendEvent::Qr {
                        code: "2@contoh".into(),
                    });
                    app.set_tautan_nomor(Some("0812 3456 7890"));
                    if layar == "kode" {
                        app.apply_event(BackendEvent::KodeTautan("RW5A-8K2D".into()));
                    }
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
                        "panggilan" => app.set_tab(rustwa::bagian::Tab::Panggilan),
                        "pengaturan" | "privasi" | "tampilan" => {
                            use rustwa::pengaturan::{
                                KategoriPrivasi as K, NilaiPrivasi as N, ProfilSaya,
                            };
                            app.apply_event(BackendEvent::Profil(ProfilSaya {
                                jid: BUDI.into(),
                                nama: "Alif".into(),
                                info: Some("Sibuk ngoding 💻".into()),
                            }));
                            app.apply_event(BackendEvent::Privasi(vec![
                                (K::TerakhirDilihat, N::Kontak),
                                (K::Online, N::SamaDenganTerakhirDilihat),
                                (K::FotoProfil, N::Semua),
                                (K::Info, N::Kontak),
                                (K::TandaBaca, N::Semua),
                            ]));
                            app.set_tab(rustwa::bagian::Tab::Pengaturan);
                            if other == "privasi" {
                                app.set_bagian_pengaturan(
                                    rustwa::layar_pengaturan::BagianPengaturan::Privasi,
                                );
                            }
                            if other == "tampilan" {
                                app.set_bagian_pengaturan(
                                    rustwa::layar_pengaturan::BagianPengaturan::Tampilan,
                                );
                            }
                        }
                        "komunitas" => app.set_tab(rustwa::bagian::Tab::Komunitas),
                        "status" => app.buka_status(RINA),
                        "saluran" => {
                            use rustwa::model::{PesanSaluran, Saluran};
                            let jid = "120363111111111111@newsletter".to_owned();
                            app.apply_event(BackendEvent::DaftarSaluran(vec![
                                Saluran {
                                    jid: jid.clone(),
                                    nama: "Info Kampus".into(),
                                    deskripsi: Some("Pengumuman resmi kampus".into()),
                                    pengikut: 12_400,
                                },
                                Saluran {
                                    jid: "120363222222222222@newsletter".into(),
                                    nama: "Resep Harian".into(),
                                    deskripsi: None,
                                    pengikut: 3_400_000,
                                },
                            ]));
                            app.apply_event(BackendEvent::PesanSaluran {
                                jid: jid.clone(),
                                pesan: vec![
                                    PesanSaluran {
                                        id: 1,
                                        ts: chrono::Utc::now().timestamp() - 7200,
                                        teks: "*Pendaftaran semester baru* dibuka hari ini sampai 20 Desember.".into(),
                                        media: None,
                                        proto: None,
                                    },
                                    PesanSaluran {
                                        id: 2,
                                        ts: chrono::Utc::now().timestamp() - 600,
                                        teks: "Jadwal ujian sudah bisa diunduh di portal akademik 📄".into(),
                                        media: None,
                                        proto: None,
                                    },
                                ],
                            });
                            app.buka_saluran(&jid);
                        }
                        "balas" => {
                            app.open_chat_by_id(BUDI);
                            let m = rustwa::model::ChatMessage {
                                id: "b5".into(),
                                chat_id: BUDI.into(),
                                sender: BUDI.into(),
                                text: "Sip, sampai ketemu besok!".into(),
                                ..Default::default()
                            };
                            app.jalankan_aksi_pesan(&ctx, rustwa::chatview::AksiPesan::Balas(m));
                        }
                        "media" | "media2" => {
                            app.open_chat_by_id(RINA);
                            for (id, gambar) in [
                                ("r1", gradien(400, 300, [40, 120, 200], [240, 180, 90])),
                                ("r2", gradien(432, 540, [200, 80, 120], [250, 200, 120])),
                                ("r3", stiker()),
                            ] {
                                app.terima_media(
                                    &ctx,
                                    RINA.into(),
                                    id.into(),
                                    HasilMedia::Gambar {
                                        lebar: gambar.width() as usize,
                                        tinggi: gambar.height() as usize,
                                        rgba: gambar.into_raw(),
                                        berkas: "contoh.jpg".into(),
                                    },
                                );
                            }
                        }
                        "info" | "berbintang" | "cari" => {
                            use rustwa::panel_info::PanelKanan;
                            app.apply_event(BackendEvent::Saya(vec![SAYA.into()]));
                            app.open_chat_by_id(BUDI);
                            app.apply_event(BackendEvent::InfoChat(rustwa::model::InfoChat {
                                chat_id: BUDI.into(),
                                info: Some("Hidup itu indah, jangan lupa ngopi ☕".into()),
                                diblokir: Some(false),
                                ..Default::default()
                            }));
                            match other {
                                "info" => app.buka_panel(PanelKanan::Info {
                                    media: Vec::new(),
                                    media_total: 0,
                                    bintang: 0,
                                }),
                                "berbintang" => app.buka_panel(PanelKanan::Berbintang(Vec::new())),
                                _ => app.cari_di_chat("jam"),
                            }
                        }
                        "infogrup" | "infogrup2" => {
                            use rustwa::model::{AnggotaGrup, PeranAnggota};
                            use rustwa::panel_info::PanelKanan;
                            app.apply_event(BackendEvent::Saya(vec![SAYA.into()]));
                            let a = |jid: &str, peran| AnggotaGrup {
                                jid: jid.into(),
                                peran,
                            };
                            app.apply_event(BackendEvent::InfoChat(rustwa::model::InfoChat {
                                chat_id: GRUP.into(),
                                deskripsi: Some(
                                    "Koordinasi proyek kantor. Mohon gunakan grup ini untuk urusan pekerjaan saja 🙏".into(),
                                ),
                                anggota: vec![
                                    a("62822000222@s.whatsapp.net", PeranAnggota::Pembuat),
                                    a("6281398765432@s.whatsapp.net", PeranAnggota::Anggota),
                                    a(SAYA, PeranAnggota::Admin),
                                    a(BUDI, PeranAnggota::Anggota),
                                    a("6285700001111@s.whatsapp.net", PeranAnggota::Anggota),
                                ],
                                dibuat: Some(chrono::Utc::now().timestamp() - 86400 * 40),
                                pembuat: Some("62822000222@s.whatsapp.net".into()),
                                ..Default::default()
                            }));
                            app.open_chat_by_id(GRUP);
                            app.buka_panel(PanelKanan::Info {
                                media: Vec::new(),
                                media_total: 0,
                                bintang: 0,
                            });
                        }
                        "polling" => {
                            app.open_chat_by_id(GRUP);
                            app.buka_dialog_polling(Some(rustwa::app::DialogPolling {
                                chat_id: GRUP.into(),
                                pertanyaan: "Kapan rapat berikutnya?".into(),
                                pilihan: vec![
                                    "Senin pagi".into(),
                                    "Rabu siang".into(),
                                    String::new(),
                                ],
                                banyak: true,
                            }));
                        }
                        "foto" | "video" | "pdf" => {
                            app.open_chat_by_id(RINA);
                            let dir =
                                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
                            let g = gradien(1600, 1200, [40, 120, 200], [240, 180, 90]);
                            app.terima_media(
                                &ctx,
                                RINA.into(),
                                "r1".into(),
                                HasilMedia::Gambar {
                                    lebar: g.width() as usize,
                                    tinggi: g.height() as usize,
                                    rgba: g.into_raw(),
                                    berkas: "tidak-ada.jpg".into(),
                                },
                            );
                            app.terima_media(
                                &ctx,
                                RINA.into(),
                                "r4".into(),
                                HasilMedia::Berkas(dir.join("video.mp4")),
                            );
                            app.terima_media(
                                &ctx,
                                RINA.into(),
                                "r5".into(),
                                HasilMedia::Berkas(dir.join("dokumen.pdf")),
                            );
                            let id = match other {
                                "foto" => "r1",
                                "video" => "r4",
                                _ => "r5",
                            };
                            app.lihat_media_id(id);
                        }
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
