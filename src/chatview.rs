//! Tampilan satu pesan di percakapan (gelembung), bergaya WhatsApp Desktop.

use eframe::egui::epaint::PathShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, pos2, vec2,
};

use crate::avatar::AvatarView;
use crate::format;
use crate::icons;
use crate::ikon_fluent as ikon;
use crate::media::{self as lampiran, MediaSlot, MediaView};
use crate::model::{
    ChatKind, ChatMessage, InfoMedia, JenisMedia, MessageStatus, NameBook, Quote, SENDER_SAYA,
    TEKS_DIHAPUS_MASUK, TEKS_DIHAPUS_SAYA, display_sender, display_title, durasi, sender_label,
    ukuran_berkas,
};
use crate::richtext::{self, Potongan};
use crate::theme::{self, Palette};
use eframe::egui::Align2;

/// Biru centang "dibaca" ala WhatsApp.
pub const BIRU_CENTANG: Color32 = Color32::from_rgb(83, 189, 235);

/// Gambar centang status pesan keluar di `pusat`.
pub fn gambar_centang(painter: &egui::Painter, pal: &Palette, status: MessageStatus, pusat: Pos2) {
    match status {
        MessageStatus::Mengirim => icons::clock(painter, pusat, 14.0, pal.text_secondary),
        MessageStatus::Gagal => icons::alert(painter, pusat, 15.0, pal.danger),
        MessageStatus::Sampai => icons::double_check(painter, pusat, 18.0, pal.text_secondary),
        MessageStatus::Dibaca => icons::double_check(painter, pusat, 18.0, BIRU_CENTANG),
        MessageStatus::Terkirim | MessageStatus::Diterima => {
            icons::check(painter, pusat, 16.0, pal.text_secondary)
        }
    }
}

/// Teks pesan berformat (tebal, miring, coret, mono, tautan) sebagai `LayoutJob`.
pub fn job_dari_potongan(
    potongan: &[Potongan],
    pal: &Palette,
    ukuran: f32,
    lebar: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = lebar;
    for p in potongan {
        let font = if p.gaya.mono {
            FontId::new(ukuran - 1.0, FontFamily::Monospace)
        } else if p.gaya.tebal {
            theme::font_semibold(ukuran)
        } else {
            theme::font(ukuran)
        };
        let warna = if p.tautan.is_some() || p.gaya.sebutan {
            pal.accent
        } else {
            pal.text
        };
        let coret = if p.gaya.coret {
            Stroke::new(1.2, warna)
        } else {
            Stroke::NONE
        };
        let garis_bawah = if p.tautan.is_some() {
            Stroke::new(1.0, warna)
        } else {
            Stroke::NONE
        };
        theme::tambah_teks(
            &mut job,
            &p.teks,
            TextFormat {
                font_id: font,
                color: warna,
                italics: p.gaya.miring,
                strikethrough: coret,
                underline: garis_bawah,
                ..Default::default()
            },
        );
    }
    job
}

/// Nama untuk sebutan `@angka` di teks pesan: nama kontak, atau nomor lengkap
/// bila angkanya LID yang nomornya diketahui. `None` bila tidak dikenal.
pub fn nama_sebutan(angka: &str, names: &NameBook) -> Option<String> {
    for jid in [format!("{angka}@lid"), format!("{angka}@s.whatsapp.net")] {
        if let Some(nama) = names.get(&jid) {
            return Some(nama.to_owned());
        }
        if jid.ends_with("@lid")
            && let Some(nomor) = crate::model::nomor_tampil(&jid, names)
        {
            return Some(nomor);
        }
    }
    None
}

/// Mengganti `@angka` (sebutan WhatsApp, berisi ID pengguna) dengan
/// `@Nama` dan menandainya agar berwarna aksen. Potongan tautan dibiarkan.
pub fn ganti_sebutan(potongan: Vec<Potongan>, names: &NameBook) -> Vec<Potongan> {
    let mut out = Vec::with_capacity(potongan.len());
    for p in potongan {
        if p.tautan.is_some() || !p.teks.contains('@') {
            out.push(p);
            continue;
        }
        let mut sisa = p.teks.as_str();
        let mut biasa = String::new();
        while let Some(i) = sisa.find('@') {
            let setelah = &sisa[i + 1..];
            let panjang = setelah.bytes().take_while(u8::is_ascii_digit).count();
            // Sebutan: '@' di awal kata, diikuti sedikitnya 5 angka.
            let awal_kata = sisa[..i]
                .chars()
                .last()
                .is_none_or(|c| !c.is_alphanumeric())
                && (biasa.is_empty() || !biasa.ends_with(|c: char| c.is_alphanumeric()));
            if panjang >= 5 && awal_kata {
                let angka = &setelah[..panjang];
                biasa.push_str(&sisa[..i]);
                if !biasa.is_empty() {
                    out.push(Potongan {
                        teks: std::mem::take(&mut biasa),
                        gaya: p.gaya,
                        tautan: None,
                    });
                }
                let nama = nama_sebutan(angka, names).unwrap_or_else(|| angka.to_owned());
                out.push(Potongan {
                    teks: format!("@{nama}"),
                    gaya: richtext::Gaya {
                        sebutan: true,
                        ..p.gaya
                    },
                    tautan: None,
                });
                sisa = &setelah[panjang..];
            } else {
                biasa.push_str(&sisa[..=i]);
                sisa = setelah;
            }
        }
        biasa.push_str(sisa);
        if !biasa.is_empty() {
            out.push(Potongan {
                teks: biasa,
                gaya: p.gaya,
                tautan: None,
            });
        }
    }
    out
}

/// Teks polos dengan sebutan `@angka` diganti nama (untuk kutipan dan pratinjau).
pub fn teks_sebutan(teks: &str, names: &NameBook) -> String {
    if !teks.contains('@') {
        return teks.to_owned();
    }
    ganti_sebutan(
        vec![Potongan {
            teks: teks.to_owned(),
            gaya: Default::default(),
            tautan: None,
        }],
        names,
    )
    .into_iter()
    .map(|p| p.teks)
    .collect()
}

/// Satu pesan di percakapan: gelembung, plus avatar pengirim di grup.
#[allow(clippy::too_many_arguments)]
pub fn message_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    msg: &ChatMessage,
    kind: ChatKind,
    awal: bool,
    offset: i32,
) {
    let grup_masuk = kind == ChatKind::Group && !msg.from_me;
    let slot_avatar = if grup_masuk { 36.0 } else { 0.0 };
    // WhatsApp membatasi gelembung sekitar 65% lebar panel di jendela lebar;
    // di jendela sempit batasnya lebih longgar agar teks tidak cepat terlipat.
    let lebar = ui.available_width() - slot_avatar;
    let porsi = 0.85 - 0.20 * ((lebar - 450.0) / 450.0).clamp(0.0, 1.0);
    let maks = (lebar * porsi).clamp(200.0, 900.0);
    let gambar_baris = |ui: &mut egui::Ui| -> egui::Rect {
        if msg.from_me {
            ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                bubble(ui, pal, view, names, msg, kind, awal, offset, maks)
            })
            .inner
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if grup_masuk {
                    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    if awal {
                        view.gambar(ui, rect.center(), 14.0, &msg.sender, false, pal);
                    }
                }
                bubble(ui, pal, view, names, msg, kind, awal, offset, maks)
            })
            .inner
        }
    };
    let id = ui.scope_id().with(("pesan", &msg.id));

    // Mode pilih: lingkaran centang di kiri, klik di mana saja pada baris.
    if let Some(dipilih) = view.dipilih {
        let terpilih = dipilih.contains(&msg.id);
        let baris = ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            centang_pilih(ui.painter(), pal, r.center(), terpilih);
            ui.vertical(|ui| gambar_baris(ui)).inner
        });
        let rect = baris.inner;
        if !msg.reaksi.is_empty() {
            gambar_reaksi(ui, pal, names, msg, rect);
        }
        let resp = ui.interact(baris.response.rect, id.with("pilih"), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked()
            && let Some(aksi) = view.aksi
        {
            *aksi.borrow_mut() = Some(AksiPesan::TogglePilih(msg.clone()));
        }
        return;
    }

    let rect = gambar_baris(ui);
    if !msg.reaksi.is_empty() {
        gambar_reaksi(ui, pal, names, msg, rect);
    }
    let Some(aksi) = view.aksi else {
        return;
    };
    // Seperti WhatsApp Desktop: saat kursor di atas pesan, muncul panah ⌄ di
    // pojok kanan atas gelembung (membuka menu) dan tombol emoji di sampingnya
    // (membuka reaksi). Klik kanan juga membuka menu.
    let r_emoji = Rect::from_center_size(
        if msg.from_me {
            pos2(rect.left() - 22.0, rect.center().y)
        } else {
            pos2(rect.right() + 22.0, rect.center().y)
        },
        vec2(28.0, 28.0),
    );
    let r_panah = Rect::from_min_size(
        pos2(rect.right() - 30.0, rect.top() + 2.0),
        vec2(28.0, 22.0),
    );
    let resp_bubble = ui.interact(rect, id, Sense::click());
    let resp_panah = ui.interact(r_panah, id.with("panah"), Sense::click());
    let resp_emoji = ui.interact(r_emoji, id.with("emoji"), Sense::click());
    let ctx = ui.ctx().clone();
    let id_menu = egui::Popup::default_response_id(&resp_panah);
    let id_reaksi = egui::Popup::default_response_id(&resp_emoji);
    let terbuka =
        egui::Popup::is_id_open(&ctx, id_menu) || egui::Popup::is_id_open(&ctx, id_reaksi);
    let hover = ui.rect_contains_pointer(rect.union(r_emoji));
    if hover || terbuka {
        let p = ui.painter();
        p.rect_filled(
            r_panah,
            CornerRadius::same(8),
            warna_gelembung(pal, msg).gamma_multiply(0.92),
        );
        icons::panah_bawah(p, r_panah.center(), 18.0, pal.text_secondary);
        if !msg.deleted {
            p.circle_filled(r_emoji.center(), 14.0, pal.pill_bg);
            icons::emoji(p, r_emoji.center(), 18.0, pal.text_secondary);
        }
        if resp_panah.hovered() || resp_emoji.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let mut pilih = None;
    egui::Popup::menu(&resp_panah).show(|ui| {
        pilih = menu_pesan(ui, pal, names, msg, kind, id.with("emoji-menu"));
        if pilih.is_some() {
            ui.close();
        }
    });
    if !msg.deleted {
        egui::Popup::menu(&resp_emoji)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                pilih = bar_reaksi(ui, pal, msg, id.with("emoji-bar"));
                if pilih.is_some() {
                    ui.close();
                }
            });
    }
    resp_bubble.context_menu(|ui| {
        pilih = menu_pesan(ui, pal, names, msg, kind, id.with("emoji-klik-kanan"));
        if pilih.is_some() {
            ui.close();
        }
    });
    if pilih.is_some() {
        *aksi.borrow_mut() = pilih;
    }
}

/// Lingkaran centang mode pilih.
fn centang_pilih(p: &egui::Painter, pal: &Palette, c: Pos2, terpilih: bool) {
    if terpilih {
        icons::centang_bulat(p, c, 24.0, pal.accent);
    } else {
        p.circle_stroke(c, 9.5, Stroke::new(1.6, pal.text_secondary));
    }
}

/// Aksi dari menu sebuah pesan, dijalankan oleh aplikasi setelah frame.
#[derive(Debug, Clone, PartialEq)]
pub enum AksiPesan {
    Balas(ChatMessage),
    /// Membalas pesan grup lewat chat pribadi dengan pengirimnya.
    BalasPribadi(ChatMessage),
    /// Membuka chat pribadi dengan JID ini.
    KirimPesanKe(String),
    Salin(String),
    /// Emoji kosong berarti mencabut reaksi sendiri.
    Reaksi(ChatMessage, String),
    /// Buka dialog teruskan untuk pesan-pesan ini.
    Teruskan(Vec<ChatMessage>),
    Bintangi(Vec<ChatMessage>, bool),
    /// Masuk mode pilih dengan pesan ini terpilih.
    Pilih(ChatMessage),
    TogglePilih(ChatMessage),
    Edit(ChatMessage),
    /// Buka dialog hapus untuk pesan-pesan ini.
    Hapus(Vec<ChatMessage>),
    HapusUntukSaya(ChatMessage),
    HapusUntukSemua(ChatMessage),
    /// Kirim pilihan polling (seluruh pilihan sendiri; kosong = cabut).
    PilihPolling(ChatMessage, Vec<String>),
    /// Buka lampiran (foto, video, dokumen) di penampil layar penuh.
    Lihat(ChatMessage),
    /// Putar atau jeda pesan suara/audio.
    PutarAudio(ChatMessage),
    /// Lompat ke posisi (0..1) pesan suara/audio.
    CariAudio(ChatMessage, f32),
    /// Ganti kecepatan putar (1× → 1,5× → 2×).
    KecepatanAudio,
}

/// Reaksi cepat seperti di WhatsApp.
pub const REAKSI_CEPAT: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// Batas waktu mengedit (15 menit) dan menghapus untuk semua orang (± 2 hari),
/// mengikuti WhatsApp.
pub const BATAS_EDIT: i64 = 15 * 60;
pub const BATAS_HAPUS_SEMUA: i64 = 60 * 3600;

/// Boleh dihapus untuk semua orang: pesan sendiri, belum dihapus, belum lama.
pub fn bisa_hapus_untuk_semua(msg: &ChatMessage) -> bool {
    msg.from_me && !msg.deleted && format::now_secs() - msg.timestamp < BATAS_HAPUS_SEMUA
}

/// Baris reaksi cepat dan tombol "+" yang membuka pemilih emoji lengkap.
fn bar_reaksi(
    ui: &mut egui::Ui,
    pal: &Palette,
    msg: &ChatMessage,
    id: egui::Id,
) -> Option<AksiPesan> {
    let mut aksi = None;
    let milik_saya = msg
        .reaksi
        .iter()
        .find(|(_, siapa)| siapa == SENDER_SAYA)
        .map(|(e, _)| e.clone());
    let mut lengkap: bool = ui.memory(|m| m.data.get_temp(id).unwrap_or(false));
    ui.horizontal(|ui| {
        for emoji in REAKSI_CEPAT {
            let dipilih = milik_saya.as_deref() == Some(emoji);
            let tombol = egui::Button::new(
                RichText::new(emoji)
                    .family(theme::emoji_family())
                    .size(22.0),
            )
            .selected(dipilih)
            .frame(dipilih)
            .min_size(vec2(36.0, 36.0));
            if ui.add(tombol).clicked() {
                let e = if dipilih {
                    String::new()
                } else {
                    emoji.to_owned()
                };
                aksi = Some(AksiPesan::Reaksi(msg.clone(), e));
            }
        }
        if icon_tombol(ui, pal, crate::ikon_fluent::TAMBAH, lengkap)
            .on_hover_text("Emoji lain")
            .clicked()
        {
            lengkap = !lengkap;
        }
    });
    ui.memory_mut(|m| m.data.insert_temp(id, lengkap));
    if lengkap && let Some(e) = crate::emoji::pemilih(ui, pal, id.with("pemilih")) {
        let sama = milik_saya.as_deref() == Some(e.as_str());
        aksi = Some(AksiPesan::Reaksi(
            msg.clone(),
            if sama { String::new() } else { e },
        ));
    }
    if aksi.is_some() {
        ui.memory_mut(|m| m.data.insert_temp(id, false));
    }
    aksi
}

/// Tombol kecil berikon Fluent.
fn icon_tombol(ui: &mut egui::Ui, pal: &Palette, kode: char, aktif: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(kode.to_string())
                .family(theme::ikon_family())
                .size(20.0)
                .color(pal.text_secondary),
        )
        .selected(aktif)
        .min_size(vec2(36.0, 36.0)),
    )
}

fn menu_pesan(
    ui: &mut egui::Ui,
    pal: &Palette,
    names: &NameBook,
    msg: &ChatMessage,
    kind: ChatKind,
    id_emoji: egui::Id,
) -> Option<AksiPesan> {
    use crate::ikon_fluent as ikon;
    let mut aksi = None;
    let umur = format::now_secs() - msg.timestamp;
    let warna = ui.visuals().text_color();
    let item = |ui: &mut egui::Ui, kode: char, teks: &str| {
        ui.add(
            egui::Button::new(theme::label_ikon(kode, teks, warna))
                .frame(false)
                .min_size(vec2(220.0, 32.0)),
        )
        .clicked()
    };
    if !msg.deleted {
        aksi = bar_reaksi(ui, pal, msg, id_emoji);
        ui.separator();
        if item(ui, ikon::BALAS, "Balas") {
            aksi = Some(AksiPesan::Balas(msg.clone()));
        }
        if kind == ChatKind::Group && !msg.from_me {
            if item(ui, ikon::BALAS_PRIBADI, "Balas secara pribadi") {
                aksi = Some(AksiPesan::BalasPribadi(msg.clone()));
            }
            let nama = display_sender(msg, names);
            if item(ui, ikon::CHAT, &format!("Kirim pesan ke {nama}")) {
                aksi = Some(AksiPesan::KirimPesanKe(msg.sender.clone()));
            }
        }
        if !msg.text.is_empty() && item(ui, ikon::SALIN, "Salin") {
            aksi = Some(AksiPesan::Salin(msg.text.clone()));
        }
        if item(ui, ikon::TERUSKAN, "Teruskan") {
            aksi = Some(AksiPesan::Teruskan(vec![msg.clone()]));
        }
        let (label, ya) = if msg.starred {
            ("Hapus bintang", false)
        } else {
            ("Bintangi", true)
        };
        if item(ui, ikon::BINTANG, label) {
            aksi = Some(AksiPesan::Bintangi(vec![msg.clone()], ya));
        }
        if msg.from_me
            && msg.media.is_none()
            && !msg.text.is_empty()
            && umur < BATAS_EDIT
            && item(ui, ikon::EDIT, "Edit")
        {
            aksi = Some(AksiPesan::Edit(msg.clone()));
        }
    }
    if item(ui, ikon::PILIH, "Pilih") {
        aksi = Some(AksiPesan::Pilih(msg.clone()));
    }
    ui.separator();
    if item(ui, ikon::HAPUS, "Hapus") {
        aksi = Some(AksiPesan::Hapus(vec![msg.clone()]));
    }
    aksi
}

/// Pil reaksi yang menempel di bawah gelembung.
fn gambar_reaksi(
    ui: &mut egui::Ui,
    pal: &Palette,
    names: &NameBook,
    msg: &ChatMessage,
    gelembung: egui::Rect,
) {
    let (emoji, total) = crate::model::ringkas_reaksi(&msg.reaksi);
    let mut teks = emoji.concat();
    if total > 1 {
        teks.push_str(&format!(" {total}"));
    }
    let galley = ui.painter().layout_job(theme::job_teks(
        &teks,
        theme::font(13.0),
        pal.text_secondary,
        f32::INFINITY,
    ));
    let ukuran = galley.size() + vec2(14.0, 6.0);
    let x = if msg.from_me {
        gelembung.right() - 10.0 - ukuran.x
    } else {
        gelembung.left() + 10.0
    };
    let pil = egui::Rect::from_min_size(pos2(x, gelembung.bottom() - 5.0), ukuran);
    // Ruang di bawah gelembung supaya pil tidak menimpa pesan berikutnya.
    ui.add_space(ukuran.y - 3.0);
    let p = ui.painter();
    p.rect_filled(pil.expand(1.5), 12, pal.chat_bg);
    p.rect_filled(pil, 11, warna_gelembung(pal, msg));
    p.galley(pil.min + vec2(7.0, 3.0), galley, pal.text_secondary);
    let siapa: Vec<String> = msg
        .reaksi
        .iter()
        .map(|(e, s)| {
            let nama = if s == SENDER_SAYA {
                "Anda".to_owned()
            } else {
                display_title(s, ChatKind::Direct, names)
            };
            format!("{e}  {nama}")
        })
        .collect();
    ui.interact(pil, ui.scope_id().with(("reaksi", &msg.id)), Sense::hover())
        .on_hover_text(siapa.join("\n"));
}

/// Teks satu-dua baris yang dipotong "…" dan diukur tanpa menggambarnya.
fn galley_ringkas(
    ui: &egui::Ui,
    teks: &str,
    font: FontId,
    warna: Color32,
    lebar: f32,
    baris: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = theme::job_teks(teks, font, warna, lebar.max(20.0));
    job.wrap.max_rows = baris;
    // Pecah per kata; hanya kata yang lebih panjang dari baris yang dipotong paksa.
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

fn nama_kutipan(q: &Quote, names: &NameBook) -> String {
    if q.sender == SENDER_SAYA {
        "Anda".to_owned()
    } else if q.sender.is_empty() {
        String::new()
    } else {
        display_title(&q.sender, ChatKind::Direct, names)
    }
}

/// Gelembung pesan. Teks bisa diseleksi/disalin; jam dan status digambar di
/// sudut kanan bawah, di baris terakhir bila muat, kalau tidak di baris sendiri.
#[allow(clippy::too_many_arguments)]
fn bubble(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    msg: &ChatMessage,
    kind: ChatKind,
    awal: bool,
    offset: i32,
    maks_luar: f32,
) -> egui::Rect {
    let mv = view.media;
    const PAD_X: f32 = 9.0;
    const CELAH: f32 = 10.0;
    let grup_masuk = kind == ChatKind::Group && !msg.from_me;
    let warna_isi = if msg.from_me {
        pal.bubble_out
    } else {
        pal.bubble_in
    };
    let maks_dalam = (maks_luar - 2.0 * PAD_X).max(80.0);
    let media = msg.media.as_deref().filter(|_| !msg.deleted);
    if let Some(m) = media
        && m.jenis == JenisMedia::Stiker
        && msg.quote.is_none()
    {
        return bubble_stiker(ui, pal, mv, msg, m, kind, offset);
    }
    // Lampiran bergambar (foto, video, GIF, lokasi) mengisi lebar gelembung.
    let bergambar = media.is_some_and(|m| {
        matches!(
            m.jenis,
            JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif
        ) || (m.jenis == JenisMedia::Lokasi && m.thumb.is_some())
    });

    // Isi teks: pesan dihapus diganti keterangan; selain itu berformat.
    let (potongan, galley_isi, ukuran_isi) = if msg.deleted {
        let teks = if msg.from_me {
            TEKS_DIHAPUS_SAYA
        } else {
            TEKS_DIHAPUS_MASUK
        };
        let p = vec![Potongan {
            teks: teks.to_owned(),
            gaya: richtext::Gaya {
                miring: true,
                ..Default::default()
            },
            tautan: None,
        }];
        let job = job_dari_potongan(&p, pal, 14.5, maks_dalam - 22.0);
        (p, ui.painter().layout_job(job), 14.5)
    } else {
        let p = ganti_sebutan(richtext::urai(&msg.text), names);
        let job = job_dari_potongan(&p, pal, 14.5, maks_dalam);
        (p, ui.painter().layout_job(job), 14.5)
    };
    let teks_kosong = msg.text.is_empty() && !msg.deleted;

    // Jam dan centang.
    let teks_meta = format::clock(msg.timestamp, offset);
    let galley_jam = ui
        .painter()
        .layout_no_wrap(teks_meta, theme::font(11.5), pal.text_secondary);
    let galley_diedit = (msg.edited && !msg.deleted).then(|| {
        ui.painter()
            .layout_no_wrap("Diedit".to_owned(), theme::font(11.5), pal.text_secondary)
    });
    let lebar_diedit = galley_diedit.as_ref().map_or(0.0, |g| g.size().x + 5.0);
    let lebar_centang = if msg.from_me { 4.0 + 17.0 } else { 0.0 };
    let lebar_bintang = if msg.starred && !msg.deleted {
        16.0
    } else {
        0.0
    };
    let lebar_meta = lebar_bintang + lebar_diedit + galley_jam.size().x + lebar_centang;
    let tinggi_meta = 14.0;
    let lebar_baris_akhir = galley_isi.rows.last().map_or(0.0, |r| r.rect().width())
        + if msg.deleted { 22.0 } else { 0.0 };
    let sebaris = !teks_kosong && lebar_baris_akhir + CELAH + lebar_meta <= maks_dalam;
    let lebar_teks = galley_isi.size().x + if msg.deleted { 22.0 } else { 0.0 };
    let mut perlu = if sebaris {
        lebar_teks.max(lebar_baris_akhir + CELAH + lebar_meta)
    } else {
        lebar_teks.max(lebar_meta)
    };

    // Nama pengirim (grup), penanda diteruskan, dan kutipan menambah lebar minimum.
    let nama = grup_masuk.then(|| sender_label(msg, names));
    let warna_nama = theme::sender_color(&msg.sender, pal.dark);
    // Baris nama: nomor/nama berwarna, lalu "~NamaProfil" abu-abu di kanannya.
    let baris_nama = nama.as_ref().map(|label| {
        let utama = ui.painter().layout_job(theme::job_teks(
            &label.utama,
            theme::font_semibold(13.0),
            warna_nama,
            f32::INFINITY,
        ));
        let profil = label.nama_profil.as_ref().map(|p| {
            ui.painter().layout_job(theme::job_teks(
                p,
                theme::font(12.5),
                pal.text_secondary,
                f32::INFINITY,
            ))
        });
        (utama, profil)
    });
    if let Some((utama, profil)) = &baris_nama {
        let lebar = utama.size().x + profil.as_ref().map_or(0.0, |p| 14.0 + p.size().x);
        perlu = perlu.max(lebar.min(maks_dalam));
    }
    let kutipan = msg.quote.as_ref().filter(|_| !msg.deleted);
    let lebar_dalam_kutipan = (maks_dalam - 20.0).max(60.0);
    if let Some(q) = kutipan {
        let gn = ui.painter().layout_no_wrap(
            nama_kutipan(q, names),
            theme::font_semibold(13.0),
            pal.text,
        );
        let gt = galley_ringkas(
            ui,
            &teks_sebutan(&q.text, names),
            theme::font(13.0),
            pal.text_secondary,
            lebar_dalam_kutipan,
            2,
        );
        perlu = perlu.max(gn.size().x.max(gt.size().x) + 20.0);
    }
    if msg.forwarded && !msg.deleted {
        perlu = perlu.max(96.0);
    }
    if let Some(m) = media {
        let lebar_media: f32 = if bergambar { 300.0 } else { 270.0 };
        perlu = perlu.max(lebar_media.min(maks_dalam));
        let _ = m;
    }
    let perlu = perlu.min(maks_dalam);
    // Foto tanpa keterangan: jam ditaruh di atas foto, seperti WhatsApp.
    let meta_di_gambar = bergambar && teks_kosong;
    let sebaris = sebaris && !meta_di_gambar;

    // Sudut yang "menempel" ke pengirim pada pesan pertama dalam rangkaian.
    let radius = match (awal, msg.from_me) {
        (true, false) => CornerRadius {
            nw: 0,
            ne: 8,
            sw: 8,
            se: 8,
        },
        (true, true) => CornerRadius {
            nw: 8,
            ne: 0,
            sw: 8,
            se: 8,
        },
        (false, _) => CornerRadius::same(8),
    };
    let mut indeks_tautan: Option<(egui::Rect, std::sync::Arc<egui::Galley>)> = None;
    let hasil = egui::Frame::new()
        .fill(warna_isi)
        .corner_radius(radius)
        .inner_margin(Margin {
            left: 9,
            right: 9,
            top: 6,
            bottom: 7,
        })
        .show(ui, |ui| {
            // Lebar persis selebar isi. (Dulu hanya lebar minimum yang dipasang,
            // sehingga gelembung pendek ikut melebar sampai batas maksimum.)
            ui.set_width(perlu);
            // Isi gelembung selalu vertikal dan rata kiri, apa pun tata letak induknya.
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let ada_nama = baris_nama.is_some();
                if let Some((utama, profil)) = baris_nama {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.add(egui::Label::new(utama).truncate());
                        if let Some(p) = profil {
                            ui.add(egui::Label::new(p).truncate());
                        }
                    });
                }
                if msg.forwarded && !msg.deleted {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        icons::forward(ui.painter(), r.center(), 14.0, pal.text_secondary);
                        ui.label(
                            RichText::new("Diteruskan")
                                .italics()
                                .size(12.5)
                                .color(pal.text_secondary),
                        );
                    });
                }
                if let Some(q) = kutipan {
                    kotak_kutipan(ui, pal, names, q, msg.from_me, perlu, lebar_dalam_kutipan);
                }
                let mut rect_media = None;
                if let Some(m) = media {
                    let pertama = !ada_nama && !msg.forwarded && kutipan.is_none();
                    rect_media = Some(kotak_media(ui, pal, view, msg, m, perlu, pertama));
                    if !teks_kosong {
                        ui.add_space(3.0);
                    }
                }

                let kiri;
                let mut bawah;
                if msg.deleted {
                    let baris = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (r, _) = ui.allocate_exact_size(vec2(17.0, 17.0), Sense::hover());
                        icons::blocked(ui.painter(), r.center(), 17.0, pal.text_secondary);
                        ui.add(
                            egui::Label::new(
                                RichText::new(if msg.from_me {
                                    TEKS_DIHAPUS_SAYA
                                } else {
                                    TEKS_DIHAPUS_MASUK
                                })
                                .italics()
                                .size(ukuran_isi)
                                .color(pal.text_secondary),
                            )
                            .wrap(),
                        );
                    });
                    kiri = baris.response.rect.left();
                    bawah = baris.response.rect.bottom();
                } else if !teks_kosong {
                    let teks = ui.add(
                        egui::Label::new(job_dari_potongan(&potongan, pal, ukuran_isi, perlu))
                            .selectable(true)
                            .wrap(),
                    );
                    kiri = teks.rect.left();
                    bawah = teks.rect.bottom();
                    indeks_tautan = Some((teks.rect, galley_isi.clone()));
                } else {
                    kiri = ui.next_widget_position().x;
                    bawah = ui.min_rect().bottom();
                }
                if meta_di_gambar && let Some(r) = rect_media {
                    meta_di_atas_gambar(ui, pal, msg, r, galley_jam.clone());
                    return;
                }
                if !sebaris {
                    ui.add_space(tinggi_meta);
                    bawah = ui.min_rect().bottom();
                }
                let kanan = kiri + perlu;
                let painter = ui.painter();
                let y = bawah - tinggi_meta / 2.0 + 1.0;
                let mut x = kanan - lebar_meta;
                if lebar_bintang > 0.0 {
                    icons::bintang(painter, pos2(x + 6.0, y), 13.0, pal.text_secondary);
                    x += lebar_bintang;
                }
                if let Some(g) = galley_diedit {
                    let lebar = g.size().x;
                    painter.galley(pos2(x, y - g.size().y / 2.0), g, pal.text_secondary);
                    x += lebar + 5.0;
                }
                painter.galley(
                    pos2(x, y - galley_jam.size().y / 2.0),
                    galley_jam,
                    pal.text_secondary,
                );
                if msg.from_me {
                    gambar_centang(painter, pal, msg.status, pos2(kanan - 8.5, y));
                }
            });
        });

    // Tautan: kursor tangan saat di atasnya, dan buka saat diklik.
    if let Some((rect, galley)) = indeks_tautan
        && let Some(pos) = ui.ctx().pointer_hover_pos()
        && rect.contains(pos)
    {
        let indeks: usize = galley.cursor_from_pos(pos - rect.min).index.0;
        if let Some(url) = richtext::tautan_pada(&potongan, indeks) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary)) {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
    }

    // Mode kaca: gelembungnya dari kaca (bagian yang terlihat saja), tanpa ekor.
    if pal.kaca && warna_isi == Color32::TRANSPARENT {
        if let Some(k) = view.kaca {
            let terlihat = hasil.response.rect.intersect(ui.clip_rect());
            if terlihat.height() > 4.0 && terlihat.width() > 4.0 {
                k.borrow_mut().push((
                    format!("g:{}:{}", msg.chat_id, msg.id),
                    terlihat,
                    if msg.from_me {
                        crate::kaca::JenisKaca::Keluar
                    } else {
                        crate::kaca::JenisKaca::Masuk
                    },
                ));
            }
        }
        return hasil.response.rect;
    }
    // Ekor kecil di sudut atas untuk pesan pertama dalam rangkaian.
    if awal {
        let r = hasil.response.rect;
        let titik = if msg.from_me {
            vec![
                pos2(r.right() - 0.5, r.top()),
                pos2(r.right() + 7.0, r.top()),
                pos2(r.right() - 0.5, r.top() + 9.0),
            ]
        } else {
            vec![
                pos2(r.left() + 0.5, r.top()),
                pos2(r.left() - 7.0, r.top()),
                pos2(r.left() + 0.5, r.top() + 9.0),
            ]
        };
        ui.painter()
            .add(PathShape::convex_polygon(titik, warna_isi, Stroke::NONE));
    }
    hasil.response.rect
}

/// Area gambar yang memotong tekstur agar menutupi `rect` (seperti
/// `object-fit: cover`), dengan sudut membulat.
fn gambar_menutupi(ui: &egui::Ui, tekstur: &egui::TextureHandle, rect: egui::Rect, sudut: u8) {
    let [tw, th]: [f32; 2] = tekstur.resolution_vec2().max(vec2(1.0, 1.0)).into();
    let skala = (rect.width() / tw).max(rect.height() / th);
    let (lu, tu) = (rect.width() / skala / tw, rect.height() / skala / th);
    let uv = egui::Rect::from_center_size(pos2(0.5, 0.5), vec2(lu, tu));
    egui::Image::from_texture(tekstur)
        .uv(uv)
        .corner_radius(sudut)
        .paint_at(ui, rect);
}

/// Lingkaran gelap transparan dengan ikon di tengahnya (putar/unduh/coba lagi).
fn tombol_bulat(p: &egui::Painter, c: Pos2, r: f32) {
    p.circle_filled(c, r, Color32::from_black_alpha(140));
}

/// Lampiran di dalam gelembung. Mengembalikan kotak tempat lampiran digambar.
fn kotak_media(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    msg: &ChatMessage,
    m: &InfoMedia,
    lebar: f32,
    pertama: bool,
) -> egui::Rect {
    let mv = view.media;
    let slot = mv.and_then(|v| v.slot(&msg.chat_id, &msg.id));
    let minta = |buka: bool| {
        if let Some(v) = mv {
            v.minta(&msg.chat_id, &msg.id, buka);
        }
    };
    // Foto dan stiker diunduh otomatis begitu terlihat.
    // Berkas kita yang masih dikirim belum bisa "diunduh" (belum ada di server).
    let masih_dikirim = msg.from_me && msg.status == MessageStatus::Mengirim;
    let otomatis = mv.is_some_and(|v| v.otomatis);
    if otomatis
        && m.jenis.unduh_otomatis()
        && slot.is_none()
        && !masih_dikirim
        && ui.is_rect_visible(ui.max_rect())
    {
        minta(false);
    }
    match m.jenis {
        JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif => {
            let (l, t) = lampiran::ukuran_tampil(m.lebar, m.tinggi, lebar);
            let (rect, resp) = ui.allocate_exact_size(vec2(l, t), Sense::click());
            // Foto hampir memenuhi gelembung: hanya 4 px dari tepinya.
            let mut tampil = rect.expand2(vec2(5.0, 0.0));
            if pertama {
                tampil.min.y -= 2.0;
            }
            // Tanpa keterangan, foto juga mendekati tepi bawah gelembung.
            if msg.text.is_empty() {
                tampil.max.y += 3.0;
            }
            let penuh = match slot {
                Some(MediaSlot::Gambar { tekstur, .. }) => Some(tekstur.clone()),
                _ => None,
            };
            let tekstur = penuh.clone().or_else(|| {
                mv.and_then(|v| v.thumb(ui.ctx(), &msg.chat_id, &msg.id, m.thumb.as_deref()))
            });
            match &tekstur {
                Some(t) => gambar_menutupi(ui, t, tampil, 6),
                None => {
                    ui.painter().rect_filled(tampil, 6, pal.input_bg);
                }
            }
            let p = ui.painter().clone();
            let p = &p;
            let pusat = tampil.center();
            match (m.jenis, slot) {
                (_, Some(MediaSlot::Menunggu)) => {
                    tombol_bulat(p, pusat, 22.0);
                    ui.put(
                        egui::Rect::from_center_size(pusat, vec2(24.0, 24.0)),
                        egui::Spinner::new().size(22.0).color(Color32::WHITE),
                    );
                }
                (_, Some(MediaSlot::Gagal(e))) => {
                    tombol_bulat(p, pusat, 22.0);
                    icons::unduh(p, pusat, 22.0, Color32::WHITE);
                    resp.clone()
                        .on_hover_text(format!("{e}\nKlik untuk mencoba lagi."));
                }
                (JenisMedia::Video | JenisMedia::Gif, _) => {
                    tombol_bulat(p, pusat, 24.0);
                    icons::play(p, pusat + vec2(1.5, 0.0), 26.0, Color32::WHITE);
                }
                (_, None) if penuh.is_none() => {
                    tombol_bulat(p, pusat, 22.0);
                    icons::unduh(p, pusat, 22.0, Color32::WHITE);
                }
                _ => {}
            }
            // Durasi video di kiri bawah.
            if matches!(m.jenis, JenisMedia::Video | JenisMedia::Gif) {
                let label = if m.jenis == JenisMedia::Gif {
                    "GIF".to_owned()
                } else {
                    durasi(m.detik)
                };
                let g = p.layout_no_wrap(label, theme::font(11.5), Color32::WHITE);
                let pos = pos2(tampil.left() + 8.0, tampil.bottom() - 6.0 - g.size().y);
                let latar =
                    egui::Rect::from_min_size(pos - vec2(4.0, 1.0), g.size() + vec2(8.0, 2.0));
                p.rect_filled(latar, 4, Color32::from_black_alpha(110));
                p.galley(pos, g, Color32::WHITE);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                match view.aksi {
                    Some(aksi) => *aksi.borrow_mut() = Some(AksiPesan::Lihat(msg.clone())),
                    None => minta(true),
                }
            }
            tampil
        }
        JenisMedia::PesanSuara | JenisMedia::Audio => pemutar_suara(ui, pal, view, msg, m, lebar),
        JenisMedia::Lokasi => {
            let (lat_lon, alamat) = m
                .detail
                .as_deref()
                .and_then(|d| d.split_once('\n'))
                .unwrap_or(("", ""));
            let mut atas = None;
            if let Some(t) =
                mv.and_then(|v| v.thumb(ui.ctx(), &msg.chat_id, &msg.id, m.thumb.as_deref()))
            {
                let (rect, _) = ui.allocate_exact_size(vec2(lebar, lebar * 0.55), Sense::hover());
                let mut tampil = rect.expand2(vec2(5.0, 0.0));
                if pertama {
                    tampil.min.y -= 2.0;
                }
                gambar_menutupi(ui, &t, tampil, 6);
                icons::pin(
                    ui.painter(),
                    tampil.center(),
                    30.0,
                    pal.danger,
                    Color32::WHITE,
                );
                atas = Some(tampil);
            }
            let baris = ui.horizontal(|ui| {
                if atas.is_none() {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 30.0), Sense::hover());
                    icons::pin(
                        ui.painter(),
                        r.center(),
                        26.0,
                        pal.danger,
                        warna_gelembung(pal, msg),
                    );
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let judul = m.nama.as_deref().unwrap_or("Lokasi");
                    ui.add(
                        egui::Label::new(
                            RichText::new(judul)
                                .font(theme::font_semibold(14.0))
                                .color(pal.text),
                        )
                        .truncate(),
                    );
                    if !alamat.trim().is_empty() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(alamat).size(12.5).color(pal.text_secondary),
                            )
                            .truncate(),
                        );
                    }
                });
            });
            let rect = atas.map_or(baris.response.rect, |a| a.union(baris.response.rect));
            let resp = ui.interact(
                rect,
                ui.scope_id().with(("lokasi", &msg.id)),
                Sense::click(),
            );
            if !lat_lon.is_empty() {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                        "https://www.google.com/maps/search/?api=1&query={lat_lon}"
                    )));
                }
            }
            atas.unwrap_or(rect)
        }
        JenisMedia::Tautan => kartu_tautan(ui, pal, view, msg, m, lebar),
        JenisMedia::Polling => {
            let opsi: Vec<&str> = m.detail.as_deref().unwrap_or("").lines().collect();
            let (jumlah, milik_saya, pemilih) = crate::model::hasil_polling(&opsi, &msg.suara);
            let banyak = m.detik != 1;
            let terbesar = jumlah.iter().copied().max().unwrap_or(0).max(1);
            let r = ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(
                    egui::Label::new(theme::job_teks(
                        m.nama.as_deref().unwrap_or("Polling"),
                        theme::font_semibold(14.5),
                        pal.text,
                        lebar,
                    ))
                    .wrap(),
                );
                ui.label(
                    RichText::new(if banyak {
                        "Pilih satu atau lebih"
                    } else {
                        "Pilih satu"
                    })
                    .size(12.0)
                    .color(pal.text_secondary),
                );
                ui.add_space(4.0);
                let mut pilihan_baru: Option<Vec<String>> = None;
                for (i, o) in opsi.iter().enumerate() {
                    let dipilih = milik_saya.iter().any(|x| x == o);
                    let (baris, resp) =
                        ui.allocate_exact_size(vec2(lebar.max(220.0), 44.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    if resp.hovered() {
                        p.rect_filled(
                            baris.expand2(vec2(4.0, 0.0)),
                            6.0,
                            pal.row_hover.gamma_multiply(0.5),
                        );
                    }
                    // Kotak centang (banyak) atau tombol radio (satu).
                    let c = pos2(baris.left() + 10.0, baris.top() + 14.0);
                    if dipilih {
                        if banyak {
                            p.rect_filled(
                                egui::Rect::from_center_size(c, vec2(18.0, 18.0)),
                                4.0,
                                pal.accent,
                            );
                        } else {
                            p.circle_filled(c, 9.0, pal.accent);
                        }
                        crate::icons::check(p, c, 12.0, pal.on_accent);
                    } else if banyak {
                        p.rect_stroke(
                            egui::Rect::from_center_size(c, vec2(17.0, 17.0)),
                            4.0,
                            Stroke::new(1.5, pal.text_secondary),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        p.circle_stroke(c, 8.5, Stroke::new(1.5, pal.text_secondary));
                    }
                    let x = baris.left() + 30.0;
                    let n = jumlah.get(i).copied().unwrap_or(0);
                    let g_n =
                        p.layout_no_wrap(n.to_string(), theme::font(13.0), pal.text_secondary);
                    let g = crate::app::satu_baris(
                        ui,
                        o,
                        theme::font(14.0),
                        pal.text,
                        baris.right() - x - g_n.size().x - 10.0,
                    );
                    let p = ui.painter();
                    p.galley(pos2(x, c.y - g.size().y / 2.0), g, pal.text);
                    p.galley(
                        pos2(baris.right() - g_n.size().x, c.y - g_n.size().y / 2.0),
                        g_n,
                        pal.text_secondary,
                    );
                    // Bilah hasil.
                    let bilah = egui::Rect::from_min_max(
                        pos2(x, baris.top() + 30.0),
                        pos2(baris.right(), baris.top() + 35.0),
                    );
                    p.rect_filled(bilah, 3.0, pal.text_secondary.gamma_multiply(0.25));
                    if n > 0 {
                        let mut isi = bilah;
                        isi.set_right(bilah.left() + bilah.width() * n as f32 / terbesar as f32);
                        p.rect_filled(isi, 3.0, pal.accent);
                    }
                    if n > 0
                        && let Some(names) = view.names
                    {
                        let siapa: Vec<String> = msg
                            .suara
                            .iter()
                            .filter(|(_, d)| d.iter().any(|x| x == o))
                            .map(|(v, _)| {
                                if v == crate::model::SENDER_SAYA {
                                    "Anda".to_owned()
                                } else {
                                    crate::model::display_title(v, ChatKind::Direct, names)
                                }
                            })
                            .collect();
                        resp.clone().on_hover_text(siapa.join("\n"));
                    }
                    if resp.clicked() {
                        let mut baru: Vec<String> = if banyak {
                            milik_saya.clone()
                        } else {
                            Vec::new()
                        };
                        if dipilih {
                            baru.retain(|x| x != o);
                        } else {
                            baru.push((*o).to_owned());
                        }
                        // Urutkan seperti urutan pilihan.
                        baru.sort_by_key(|x| opsi.iter().position(|p| p == x));
                        pilihan_baru = Some(baru);
                    }
                }
                ui.add_space(2.0);
                ui.label(
                    RichText::new(match pemilih {
                        0 => "Belum ada suara".to_owned(),
                        n => format!("{n} orang memilih"),
                    })
                    .size(12.0)
                    .color(pal.text_secondary),
                );
                pilihan_baru
            });
            if let Some(baru) = r.inner
                && let Some(aksi) = view.aksi
            {
                *aksi.borrow_mut() = Some(AksiPesan::PilihPolling(msg.clone(), baru));
            }
            r.response.rect
        }
        _ => {
            // Dokumen dan kartu kontak: satu baris berikon. Dokumen yang
            // membawa gambar halaman pertama menampilkannya di atas, seperti
            // WhatsApp.
            let latar = if pal.dark {
                Color32::from_black_alpha(45)
            } else {
                Color32::from_black_alpha(14)
            };
            let mut atas_dok = None;
            if m.jenis == JenisMedia::Dokumen
                && let Some(t) =
                    mv.and_then(|v| v.thumb(ui.ctx(), &msg.chat_id, &msg.id, m.thumb.as_deref()))
            {
                let tinggi = (lebar * 0.5).clamp(80.0, 150.0);
                let (r, resp_t) = ui.allocate_exact_size(vec2(lebar, tinggi), Sense::click());
                let mut tampil = r.expand2(vec2(5.0, 0.0));
                if pertama {
                    tampil.min.y -= 2.0;
                }
                // Bagian atas halaman (judul dokumen biasanya di sana).
                let u = t.resolution_vec2().max(vec2(1.0, 1.0));
                let skala = tampil.width() / u.x;
                let uv_h = (tampil.height() / (u.y * skala)).min(1.0);
                egui::Image::from_texture(&t)
                    .uv(egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, uv_h)))
                    .corner_radius(egui::CornerRadius {
                        nw: 6,
                        ne: 6,
                        sw: 0,
                        se: 0,
                    })
                    .paint_at(ui, tampil);
                if resp_t.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp_t.clicked()
                    && let Some(aksi) = view.aksi
                {
                    *aksi.borrow_mut() = Some(AksiPesan::Lihat(msg.clone()));
                }
                atas_dok = Some(tampil);
            }
            let tinggi = if matches!(m.jenis, JenisMedia::Kontak) {
                52.0
            } else {
                58.0
            };
            let (rect, resp) = ui.allocate_exact_size(vec2(lebar, tinggi), Sense::click());
            let p = ui.painter().clone();
            let p = &p;
            p.rect_filled(rect, 6, latar);
            let ikon_c = pos2(rect.left() + 26.0, rect.center().y);
            let (judul, sub) = match m.jenis {
                JenisMedia::Dokumen => {
                    let nama = m.nama.clone().unwrap_or_else(|| "Dokumen".to_owned());
                    let ext = nama
                        .rsplit_once('.')
                        .map(|(_, e)| e.to_uppercase())
                        .filter(|e| e.len() <= 5)
                        .unwrap_or_else(|| "BERKAS".to_owned());
                    let mut bagian = vec![ext];
                    if m.detik > 0 {
                        bagian.push(format!("{} halaman", m.detik));
                    }
                    if m.ukuran > 0 {
                        bagian.push(ukuran_berkas(m.ukuran));
                    }
                    icons::dokumen(p, ikon_c, 30.0, pal.text_secondary);
                    (nama, bagian.join(" • "))
                }
                _ => {
                    let (bg, fg) = theme::avatar_colors(m.nama.as_deref().unwrap_or("?"), pal.dark);
                    icons::avatar(p, ikon_c, 18.0, bg, fg, false);
                    (
                        m.nama.clone().unwrap_or_else(|| "Kontak".to_owned()),
                        "Kartu kontak".to_owned(),
                    )
                }
            };
            let kiri = rect.left() + 52.0;
            let lebar_teks = rect.right() - kiri - 34.0;
            let gj = p.layout_job(theme::job_teks(
                &judul,
                theme::font_semibold(14.0),
                pal.text,
                lebar_teks,
            ));
            let gs = p.layout_no_wrap(sub, theme::font(12.0), pal.text_secondary);
            p.galley(
                pos2(kiri, rect.center().y - gj.size().y + 1.0),
                gj,
                pal.text,
            );
            p.galley(pos2(kiri, rect.center().y + 3.0), gs, pal.text_secondary);
            if m.jenis.bisa_diunduh() {
                let c = pos2(rect.right() - 20.0, rect.center().y);
                match slot {
                    Some(MediaSlot::Menunggu) => {
                        ui.put(
                            egui::Rect::from_center_size(c, vec2(18.0, 18.0)),
                            egui::Spinner::new().size(16.0).color(pal.text_secondary),
                        );
                    }
                    Some(MediaSlot::Berkas(_) | MediaSlot::Gambar { .. }) => {}
                    Some(MediaSlot::Gagal(e)) => {
                        icons::alert(p, c, 18.0, pal.danger);
                        resp.clone()
                            .on_hover_text(format!("{e}\nKlik untuk mencoba lagi."));
                    }
                    None => {
                        p.circle_stroke(c, 13.0, Stroke::new(1.2, pal.text_secondary));
                        icons::unduh(p, c, 16.0, pal.text_secondary);
                    }
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    match view.aksi {
                        Some(aksi) => *aksi.borrow_mut() = Some(AksiPesan::Lihat(msg.clone())),
                        None => minta(true),
                    }
                }
                resp.on_hover_text("Klik untuk membuka pratinjau");
            }
            atas_dok.map_or(rect, |a| a.union(rect))
        }
    }
}

/// Pemutar pesan suara/audio di gelembung, seperti WhatsApp: tombol putar,
/// gelombang suara (bagian yang sudah diputar berwarna), waktu, dan foto
/// pengirim (pesan suara) atau ikon headphone (audio) yang diganti tombol
/// kecepatan saat diputar.
fn pemutar_suara(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    msg: &ChatMessage,
    m: &InfoMedia,
    lebar: f32,
) -> egui::Rect {
    let mv = view.media;
    let kunci = (msg.chat_id.clone(), msg.id.clone());
    let status = mv.and_then(|v| v.audio).filter(|a| a.kunci == kunci);
    let slot = mv.and_then(|v| v.slot(&msg.chat_id, &msg.id));
    let memuat = matches!(slot, Some(MediaSlot::Menunggu)) || status.is_some_and(|s| s.memuat);
    let main = status.is_some_and(|s| s.main);
    let lebar = lebar.clamp(240.0, 340.0);
    let (rect, _) = ui.allocate_exact_size(vec2(lebar, 50.0), Sense::hover());
    let p = ui.painter().clone();
    let ptt = m.jenis == JenisMedia::PesanSuara;
    let atur_aksi = |a: AksiPesan| {
        if let Some(aksi) = view.aksi {
            *aksi.borrow_mut() = Some(a);
        }
    };

    // Kanan: foto pengirim / headphone, atau tombol kecepatan saat diputar.
    let c_kanan = pos2(rect.right() - 22.0, rect.top() + 22.0);
    if status.is_some() {
        let k = status.map_or(1.0, |s| s.kecepatan);
        let teks = if (k - 1.0).abs() < 0.01 {
            "1×".to_owned()
        } else if (k - 1.5).abs() < 0.01 {
            "1,5×".to_owned()
        } else {
            format!("{k:.0}×")
        };
        let r = egui::Rect::from_center_size(c_kanan, vec2(40.0, 24.0));
        let resp = ui
            .interact(
                r,
                ui.scope_id().with(("kecepatan", &msg.id)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Kecepatan putar");
        p.rect_filled(
            r,
            12.0,
            if resp.hovered() {
                pal.text_secondary.gamma_multiply(0.6)
            } else {
                pal.text_secondary.gamma_multiply(0.45)
            },
        );
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            teks,
            theme::font_semibold(12.5),
            Color32::WHITE,
        );
        if resp.clicked() {
            atur_aksi(AksiPesan::KecepatanAudio);
        }
    } else if ptt && !msg.from_me {
        view.gambar(ui, c_kanan, 21.0, &msg.sender, false, pal);
        p.circle_filled(c_kanan + vec2(14.0, 14.0), 9.0, warna_gelembung(pal, msg));
        p.text(
            c_kanan + vec2(14.0, 14.0),
            Align2::CENTER_CENTER,
            ikon::MIKROFON_ISI,
            egui::FontId::new(13.0, theme::ikon_isi_family()),
            pal.accent,
        );
    } else {
        p.circle_filled(
            c_kanan,
            21.0,
            if ptt {
                pal.accent
            } else {
                Color32::from_rgb(255, 143, 44)
            },
        );
        p.text(
            c_kanan,
            Align2::CENTER_CENTER,
            if ptt {
                ikon::MIKROFON_ISI
            } else {
                ikon::HEADPHONE
            },
            egui::FontId::new(20.0, theme::ikon_isi_family()),
            Color32::WHITE,
        );
    }

    // Kiri: putar/jeda.
    let c_tombol = pos2(rect.left() + 16.0, rect.top() + 22.0);
    let r_tombol = egui::Rect::from_center_size(c_tombol, vec2(32.0, 32.0));
    let resp = ui
        .interact(
            r_tombol,
            ui.scope_id().with(("putar", &msg.id)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if memuat {
        ui.put(
            egui::Rect::from_center_size(c_tombol, vec2(22.0, 22.0)),
            egui::Spinner::new().size(20.0).color(pal.text_secondary),
        );
    } else {
        p.text(
            c_tombol,
            Align2::CENTER_CENTER,
            if main { ikon::JEDA } else { ikon::PUTAR },
            egui::FontId::new(26.0, theme::ikon_isi_family()),
            pal.text_secondary,
        );
    }
    let galat = match slot {
        Some(MediaSlot::Gagal(e)) => Some(e.clone()),
        _ => status.and_then(|s| s.galat.clone()),
    };
    if let Some(e) = &galat {
        resp.clone()
            .on_hover_text(format!("{e}\nKlik untuk mencoba lagi."));
    }
    if resp.clicked() {
        atur_aksi(AksiPesan::PutarAudio(msg.clone()));
    }

    // Tengah: gelombang suara.
    let x0 = r_tombol.right() + 8.0;
    let x1 = c_kanan.x - 30.0;
    let jalur = egui::Rect::from_min_max(pos2(x0, rect.top() + 8.0), pos2(x1, rect.top() + 36.0));
    let n = ((jalur.width() / 4.0) as usize).clamp(10, 64);
    let batang: Vec<f32> = match status {
        Some(s) if !s.gelombang.is_empty() => crate::pemutar::gelombang_wa(
            &s.gelombang
                .iter()
                .map(|x| (x * 100.0) as u8)
                .collect::<Vec<_>>(),
            n,
        ),
        _ => match m.thumb.as_deref() {
            Some(w) if !w.is_empty() => crate::pemutar::gelombang_wa(w, n),
            _ => Vec::new(),
        },
    };
    let durasi_total = status.map_or(f64::from(m.detik), |s| s.durasi.max(f64::from(m.detik)));
    let detik = status.map_or(0.0, |s| s.detik);
    let frac = if durasi_total > 0.0 {
        (detik / durasi_total).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let warna_sudah = if ptt {
        Color32::from_rgb(83, 189, 235)
    } else {
        pal.accent
    };
    let warna_belum = pal.text_secondary.gamma_multiply(0.55);
    let x_kepala = jalur.left() + jalur.width() * frac;
    if batang.is_empty() {
        // Tanpa data gelombang: garis seperti WhatsApp untuk audio biasa.
        let y = jalur.center().y;
        p.line_segment(
            [pos2(jalur.left(), y), pos2(jalur.right(), y)],
            Stroke::new(3.0, warna_belum),
        );
        p.line_segment(
            [pos2(jalur.left(), y), pos2(x_kepala, y)],
            Stroke::new(3.0, warna_sudah),
        );
    } else {
        let langkah = jalur.width() / n as f32;
        for (i, b) in batang.iter().enumerate() {
            let x = jalur.left() + langkah * (i as f32 + 0.5);
            let h = (b * jalur.height()).max(3.0);
            let warna = if x <= x_kepala {
                warna_sudah
            } else {
                warna_belum
            };
            p.line_segment(
                [
                    pos2(x, jalur.center().y - h / 2.0),
                    pos2(x, jalur.center().y + h / 2.0),
                ],
                Stroke::new(2.4, warna),
            );
        }
    }
    p.circle_filled(pos2(x_kepala, jalur.center().y), 6.0, warna_sudah);
    let resp_jalur = ui
        .interact(
            jalur.expand2(vec2(0.0, 4.0)),
            ui.scope_id().with(("jalur", &msg.id)),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if (resp_jalur.clicked() || resp_jalur.drag_stopped())
        && let Some(ptr) = resp_jalur.interact_pointer_pos()
    {
        let f = ((ptr.x - jalur.left()) / jalur.width()).clamp(0.0, 1.0);
        atur_aksi(AksiPesan::CariAudio(msg.clone(), f));
    }

    // Waktu di bawah gelombang: posisi saat diputar, durasi saat diam.
    let waktu = if status.is_some_and(|s| s.main || s.detik > 0.0) {
        crate::pemutar::waktu(detik)
    } else {
        durasi(m.detik)
    };
    p.text(
        pos2(jalur.left(), rect.bottom() - 4.0),
        Align2::LEFT_BOTTOM,
        waktu,
        theme::font(11.5),
        pal.text_secondary,
    );
    rect
}

/// Kartu pratinjau tautan di atas teks pesan: gambar kecil, judul,
/// deskripsi, dan nama situs. Klik membuka tautannya.
fn kartu_tautan(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    msg: &ChatMessage,
    m: &InfoMedia,
    lebar: f32,
) -> egui::Rect {
    let detail = m.detail.as_deref().unwrap_or("");
    let (alamat, deskripsi) = detail.split_once('\n').unwrap_or((detail, ""));
    let situs = alamat
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned();
    let tekstur = view
        .media
        .and_then(|mv| mv.thumb(ui.ctx(), &msg.chat_id, &msg.id, m.thumb.as_deref()));
    let lebar = lebar.max(240.0);
    let sisi = if tekstur.is_some() { 76.0 } else { 0.0 };
    let x_teks = if tekstur.is_some() { sisi + 10.0 } else { 10.0 };
    let lebar_teks = lebar - x_teks - 10.0;
    let mut job_judul = theme::job_teks(
        m.nama.as_deref().unwrap_or(&situs),
        theme::font_semibold(13.5),
        pal.text,
        lebar_teks,
    );
    job_judul.wrap.max_rows = 2;
    job_judul.wrap.overflow_character = Some('…');
    let g_judul = ui.painter().layout_job(job_judul);
    let g_desk = (!deskripsi.trim().is_empty()).then(|| {
        let mut j = theme::job_teks(deskripsi, theme::font(12.5), pal.text_secondary, lebar_teks);
        j.wrap.max_rows = 2;
        j.wrap.overflow_character = Some('…');
        ui.painter().layout_job(j)
    });
    let g_situs = crate::app::satu_baris(
        ui,
        &situs,
        theme::font(12.0),
        pal.text_secondary,
        lebar_teks,
    );
    let tinggi_teks = 8.0
        + g_judul.size().y
        + g_desk.as_ref().map_or(0.0, |g| g.size().y + 2.0)
        + 2.0
        + g_situs.size().y
        + 8.0;
    let tinggi = tinggi_teks.max(sisi);
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, tinggi), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let latar = if pal.dark {
        Color32::from_black_alpha(55)
    } else {
        Color32::from_black_alpha(16)
    };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, latar);
    if let Some(t) = &tekstur {
        let kotak = egui::Rect::from_min_size(rect.min, vec2(sisi, tinggi));
        gambar_menutupi(ui, t, kotak, 6);
    }
    let mut y = rect.top() + 8.0;
    let x = rect.left() + x_teks;
    let p = ui.painter();
    let tinggi_judul = g_judul.size().y;
    p.galley(pos2(x, y), g_judul, pal.text);
    y += tinggi_judul;
    if let Some(g) = g_desk {
        y += 2.0;
        let t = g.size().y;
        p.galley(pos2(x, y), g, pal.text_secondary);
        y += t;
    }
    p.galley(pos2(x, y + 2.0), g_situs, pal.text_secondary);
    if resp.clicked() && !alamat.is_empty() {
        let url = if alamat.starts_with("http") {
            alamat.to_owned()
        } else {
            format!("https://{alamat}")
        };
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
    rect
}

fn warna_gelembung(pal: &Palette, msg: &ChatMessage) -> Color32 {
    if msg.from_me {
        pal.bubble_out
    } else {
        pal.bubble_in
    }
}

/// Jam (dan centang) di pojok kanan bawah foto, di atas latar gelap.
fn meta_di_atas_gambar(
    ui: &egui::Ui,
    pal: &Palette,
    msg: &ChatMessage,
    rect: egui::Rect,
    jam: std::sync::Arc<egui::Galley>,
) {
    let p = ui.painter();
    let lebar_centang = if msg.from_me { 20.0 } else { 0.0 };
    let ukuran = vec2(jam.size().x + lebar_centang + 12.0, 18.0);
    let kotak = egui::Rect::from_min_size(rect.max - ukuran - vec2(6.0, 6.0), ukuran);
    p.rect_filled(kotak, 9, Color32::from_black_alpha(100));
    p.galley(
        pos2(kotak.left() + 6.0, kotak.center().y - jam.size().y / 2.0),
        jam,
        Color32::WHITE,
    );
    if msg.from_me {
        let status_pal = Palette {
            text_secondary: Color32::WHITE,
            ..*pal
        };
        gambar_centang(
            p,
            &status_pal,
            msg.status,
            pos2(kotak.right() - 13.0, kotak.center().y),
        );
    }
}

/// Stiker: tanpa gelembung, ukuran tetap, jam dalam pil kecil di bawahnya.
fn bubble_stiker(
    ui: &mut egui::Ui,
    pal: &Palette,
    mv: Option<&MediaView>,
    msg: &ChatMessage,
    m: &InfoMedia,
    kind: ChatKind,
    offset: i32,
) -> egui::Rect {
    const SISI: f32 = 160.0;
    let slot = mv.and_then(|v| v.slot(&msg.chat_id, &msg.id));
    if slot.is_none()
        && let Some(v) = mv
    {
        v.minta(&msg.chat_id, &msg.id, false);
    }
    let _ = kind;
    let mut kotak_stiker = egui::Rect::NOTHING;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(SISI, SISI), Sense::click());
        kotak_stiker = rect;
        let tekstur = match slot {
            Some(MediaSlot::Gambar {
                tekstur, animasi, ..
            }) => match animasi {
                // Stiker bergerak: bingkai menurut waktu, gambar ulang saat berganti.
                Some(a) if ui.is_rect_visible(rect) => {
                    let (t, sisa) = a.pada(ui.input(|i| i.time));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(u64::from(sisa)));
                    Some(t.clone())
                }
                _ => Some(tekstur.clone()),
            },
            _ => mv.and_then(|v| v.thumb(ui.ctx(), &msg.chat_id, &msg.id, m.thumb.as_deref())),
        };
        match &tekstur {
            Some(t) => {
                // Stiker dipertahankan rasionya (contain), tanpa dipotong.
                let [tw, th]: [f32; 2] = t.resolution_vec2().max(vec2(1.0, 1.0)).into();
                let skala = (SISI / tw).min(SISI / th);
                let r = egui::Rect::from_center_size(rect.center(), vec2(tw * skala, th * skala));
                egui::Image::from_texture(t).paint_at(ui, r);
            }
            None => {
                ui.painter().rect_filled(rect, 12, pal.input_bg);
                let g = ui.painter().layout_no_wrap(
                    "Stiker".to_owned(),
                    theme::font(12.5),
                    pal.text_secondary,
                );
                let pos = rect.center() - g.size() / 2.0;
                ui.painter().galley(pos, g, pal.text_secondary);
                if matches!(slot, Some(MediaSlot::Menunggu)) {
                    ui.put(
                        egui::Rect::from_center_size(
                            rect.center() + vec2(0.0, 22.0),
                            vec2(16.0, 16.0),
                        ),
                        egui::Spinner::new().size(14.0).color(pal.text_secondary),
                    );
                }
            }
        }
        if let Some(MediaSlot::Gagal(e)) = slot {
            resp.clone()
                .on_hover_text(format!("Stiker belum bisa diunduh: {e}"));
        }
        if m.animasi {
            resp.clone()
                .on_hover_text("Stiker bergerak ditampilkan sebagai gambar diam.");
        }
        if resp.clicked()
            && let Some(v) = mv
        {
            v.minta(&msg.chat_id, &msg.id, true);
        }
        // Jam dalam pil berwarna gelembung, rata kanan di bawah stiker.
        let jam = ui.painter().layout_no_wrap(
            format::clock(msg.timestamp, offset),
            theme::font(11.0),
            pal.text_secondary,
        );
        let lebar_centang = if msg.from_me { 18.0 } else { 0.0 };
        let ukuran = vec2(jam.size().x + lebar_centang + 12.0, 18.0);
        let (baris, _) = ui.allocate_exact_size(vec2(SISI, ukuran.y), Sense::hover());
        let kotak = if msg.from_me {
            egui::Rect::from_min_size(pos2(baris.right() - ukuran.x, baris.top()), ukuran)
        } else {
            egui::Rect::from_min_size(baris.min, ukuran)
        };
        let p = ui.painter().clone();
        p.rect_filled(kotak, 9, warna_gelembung(pal, msg));
        p.galley(
            pos2(kotak.left() + 6.0, kotak.center().y - jam.size().y / 2.0),
            jam,
            pal.text_secondary,
        );
        if msg.from_me {
            gambar_centang(
                &p,
                pal,
                msg.status,
                pos2(kotak.right() - 12.0, kotak.center().y),
            );
        }
    });
    kotak_stiker
}

/// Blok kutipan balasan di atas teks: batang berwarna di kiri, nama, dan isi.
fn kotak_kutipan(
    ui: &mut egui::Ui,
    pal: &Palette,
    names: &NameBook,
    q: &Quote,
    dari_saya: bool,
    lebar: f32,
    lebar_teks: f32,
) {
    let latar = Color32::from_black_alpha(if pal.dark {
        if dari_saya { 55 } else { 45 }
    } else {
        14
    });
    let warna_batang = if q.sender == SENDER_SAYA {
        pal.accent
    } else {
        theme::sender_color(&q.sender, pal.dark)
    };
    let hasil = egui::Frame::new()
        .fill(latar)
        .corner_radius(6)
        .inner_margin(Margin {
            left: 12,
            right: 8,
            top: 5,
            bottom: 5,
        })
        .show(ui, |ui| {
            ui.set_width((lebar - 20.0).max(40.0));
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let nama = nama_kutipan(q, names);
                if !nama.is_empty() {
                    ui.label(
                        RichText::new(nama)
                            .font(theme::font_semibold(13.0))
                            .color(warna_batang),
                    );
                }
                let g = galley_ringkas(
                    ui,
                    &teks_sebutan(&q.text, names),
                    theme::font(13.0),
                    pal.text_secondary,
                    lebar_teks,
                    2,
                );
                let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(r.min, g, pal.text_secondary);
            });
        });
    let r = hasil.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(r.min, vec2(4.0, r.height())),
        CornerRadius {
            nw: 6,
            sw: 6,
            ne: 0,
            se: 0,
        },
        warna_batang,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potongan_menjadi_job_dengan_gaya_dan_tautan() {
        let pal = Palette::DARK;
        let potongan = richtext::urai("a *tebal* https://x.co");
        let job = job_dari_potongan(&potongan, &pal, 14.0, 300.0);
        assert_eq!(job.text, "a tebal https://x.co");
        // Tautan berwarna aksen dan bergaris bawah; teks biasa tidak.
        let tautan = job.sections.last().unwrap();
        assert_eq!(tautan.format.color, pal.accent);
        assert_ne!(tautan.format.underline, Stroke::NONE);
        assert_eq!(job.sections[0].format.underline, Stroke::NONE);
        assert_eq!(job.wrap.max_width, 300.0);
    }

    #[test]
    fn sebutan_diganti_nama_atau_nomor() {
        let mut names = NameBook::new();
        names.offer(
            "138470416716023@lid",
            "Chairul S2",
            crate::model::NameSource::Riwayat,
        );
        names.set_alias("555666777888@lid", "6285397606282@s.whatsapp.net");
        let p = ganti_sebutan(
            richtext::urai("@138470416716023 apaji, @555666777888 dan @99999999 a@12345"),
            &names,
        );
        let teks: String = p.iter().map(|x| x.teks.as_str()).collect();
        assert_eq!(
            teks,
            "@Chairul S2 apaji, @+62 853-9760-6282 dan @99999999 a@12345"
        );
        assert!(p[0].gaya.sebutan);
        assert_eq!(p[0].teks, "@Chairul S2");
        assert!(!p[1].gaya.sebutan);
        // Angka tak dikenal tetap ditandai sebagai sebutan; surel tidak.
        assert!(p.iter().any(|x| x.gaya.sebutan && x.teks == "@99999999"));
        assert!(!p.iter().any(|x| x.gaya.sebutan && x.teks.contains("12345")));
    }

    #[test]
    fn nama_kutipan_mengenali_diri_sendiri_dan_nomor() {
        let names = NameBook::new();
        let saya = Quote {
            sender: SENDER_SAYA.into(),
            text: "x".into(),
        };
        assert_eq!(nama_kutipan(&saya, &names), "Anda");
        let orang = Quote {
            sender: "6281234567890@s.whatsapp.net".into(),
            text: "x".into(),
        };
        assert_eq!(nama_kutipan(&orang, &names), "+62 812-3456-7890");
        let kosong = Quote {
            sender: String::new(),
            text: "x".into(),
        };
        assert_eq!(nama_kutipan(&kosong, &names), "");
    }
}
