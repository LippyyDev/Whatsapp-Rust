//! Tab-tab di rel kiri selain Chat: Panggilan, Status, Saluran, Komunitas.
//! Fungsi di sini hanya menggambar dan mengembalikan aksi; data dan
//! perintah ke backend diurus `app`.

use std::collections::BTreeMap;

use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, RichText, Sense, pos2, vec2};

use crate::app::{RADIUS_AVATAR, satu_baris};
use crate::avatar::AvatarView;
use crate::format;
use crate::icons;
use crate::ikon_fluent as ikon;
use crate::media::MediaSlot;
use crate::model::{
    CatatanPanggilan, ChatKind, ChatMessage, NameBook, PesanSaluran, SENDER_SAYA, STATUS_JID,
    Saluran, StatusPanggilan, display_title,
};
use crate::theme::{self, Palette};

/// Tab yang sedang dibuka di rel kiri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Chat,
    Panggilan,
    Status,
    Saluran,
    Komunitas,
    Pengaturan,
}

/// Aksi dari tab-tab ini, dijalankan oleh aplikasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AksiBagian {
    /// Buka chat (pribadi atau grup) di tab Chat.
    BukaChat(String),
    BukaStatus(String),
    BukaSaluran(String),
    MuatSaluran,
    TolakPanggilan(String),
}

/// Pembaruan status berlaku 24 jam.
pub const MASA_STATUS: i64 = 24 * 3600;

const TINGGI_BARIS: f32 = 72.0;

/// Judul tab di atas daftar.
pub fn judul_tab(ui: &mut egui::Ui, pal: &Palette, judul: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(
            RichText::new(judul)
                .font(theme::font_semibold(24.0))
                .color(pal.text),
        );
    });
    ui.add_space(10.0);
}

/// Satu baris daftar bergaya daftar chat: avatar, judul, keterangan, kanan.
#[allow(clippy::too_many_arguments)]
fn baris(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    jid: &str,
    grup: bool,
    judul: &str,
    keterangan: &str,
    warna_keterangan: Color32,
    kanan: &str,
    ikon_keterangan: Option<(char, Color32)>,
    terpilih: bool,
) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, TINGGI_BARIS), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let isi = rect.shrink2(vec2(8.0, 2.0));
    if terpilih {
        ui.painter().rect_filled(isi, 10.0, pal.row_selected);
    } else if resp.hovered() {
        ui.painter().rect_filled(isi, 10.0, pal.row_hover);
    }
    view.gambar(
        ui,
        pos2(rect.left() + 20.0 + RADIUS_AVATAR, rect.center().y),
        RADIUS_AVATAR,
        jid,
        grup,
        pal,
    );
    let kiri = rect.left() + 20.0 + RADIUS_AVATAR * 2.0 + 14.0;
    let kanan_x = rect.right() - 22.0;
    let g_kanan =
        ui.painter()
            .layout_no_wrap(kanan.to_owned(), theme::font(12.0), pal.text_secondary);
    let lebar_kanan = g_kanan.size().x;
    ui.painter().galley(
        pos2(kanan_x - lebar_kanan, rect.top() + 15.0),
        g_kanan,
        pal.text_secondary,
    );
    let g = satu_baris(
        ui,
        judul,
        theme::font(16.0),
        pal.text,
        kanan_x - kiri - lebar_kanan - 10.0,
    );
    ui.painter()
        .galley(pos2(kiri, rect.top() + 12.0), g, pal.text);
    let mut x = kiri;
    if let Some((kode, warna)) = ikon_keterangan {
        ui.painter().text(
            pos2(x + 8.0, rect.top() + 48.0),
            Align2::CENTER_CENTER,
            kode,
            egui::FontId::new(16.0, theme::ikon_family()),
            warna,
        );
        x += 22.0;
    }
    let g = satu_baris(
        ui,
        keterangan,
        theme::font(14.0),
        warna_keterangan,
        kanan_x - x,
    );
    ui.painter()
        .galley(pos2(x, rect.top() + 39.0), g, warna_keterangan);
    resp
}

fn catatan(ui: &mut egui::Ui, pal: &Palette, teks: &str) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 6))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(teks).size(13.0).color(pal.text_secondary)).wrap(),
            );
        });
}

// ---------------------------------------------------------------- panggilan

pub fn daftar_panggilan(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    log: &[CatatanPanggilan],
) -> Option<AksiBagian> {
    let mut aksi = None;
    judul_tab(ui, pal, "Panggilan");
    catatan(
        ui,
        pal,
        "RustWA mencatat panggilan masuk dan bisa menolaknya, tetapi belum bisa \
         melakukan atau menjawab panggilan suara/video. Jawab di ponsel.",
    );
    if log.is_empty() {
        catatan(ui, pal, "Belum ada catatan panggilan sejak RustWA dipakai.");
        return None;
    }
    ui.add_space(4.0);
    let sekarang = format::now_secs();
    let offset = format::local_offset_secs();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for c in log {
                let nama = display_title(&c.peer, ChatKind::Direct, names);
                let (kode, warna, label) = match c.status {
                    StatusPanggilan::TakTerjawab => {
                        (ikon::PANGGILAN_TAK_TERJAWAB, pal.danger, "Tak terjawab")
                    }
                    StatusPanggilan::Ditolak => (ikon::PANGGILAN_MASUK, pal.danger, "Ditolak"),
                    StatusPanggilan::Dijawab => {
                        (ikon::PANGGILAN_MASUK, pal.accent, "Dijawab di ponsel")
                    }
                    StatusPanggilan::Masuk => (ikon::PANGGILAN_MASUK, pal.text_secondary, "Masuk"),
                };
                let jenis = if c.video { "video" } else { "suara" };
                let waktu = format::chat_list_time(c.ts, sekarang, offset);
                let warna_teks = if c.status == StatusPanggilan::TakTerjawab {
                    pal.danger
                } else {
                    pal.text_secondary
                };
                if baris(
                    ui,
                    pal,
                    view,
                    &c.peer,
                    false,
                    &nama,
                    &format!("{label} · panggilan {jenis}"),
                    warna_teks,
                    &waktu,
                    Some((kode, warna)),
                    false,
                )
                .on_hover_text("Buka chat")
                .clicked()
                {
                    aksi = Some(AksiBagian::BukaChat(c.peer.clone()));
                }
            }
        });
    aksi
}

/// Kotak panggilan masuk di atas jendela. Mengembalikan aksi tolak.
pub fn panggilan_masuk(
    ctx: &egui::Context,
    pal: &Palette,
    names: &NameBook,
    panggilan: &(String, String, bool),
) -> Option<AksiBagian> {
    let (call_id, dari, video) = panggilan;
    let mut aksi = None;
    egui::Area::new(egui::Id::unique("panggilan-masuk"))
        .anchor(Align2::CENTER_TOP, vec2(0.0, 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(pal.header_bg)
                .stroke(egui::Stroke::new(1.0, pal.divider))
                .corner_radius(14)
                .inner_margin(Margin::symmetric(18, 12))
                .shadow(egui::Shadow {
                    offset: [0, 4],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(90),
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let kode = if *video { ikon::VIDEO } else { ikon::TELEPON };
                        ui.label(
                            RichText::new(kode.to_string())
                                .family(theme::ikon_family())
                                .size(26.0)
                                .color(pal.accent),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(display_title(dari, ChatKind::Direct, names))
                                    .font(theme::font_semibold(15.5))
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Panggilan {} masuk · jawab di ponsel",
                                    if *video { "video" } else { "suara" }
                                ))
                                .size(12.5)
                                .color(pal.text_secondary),
                            );
                        });
                        ui.add_space(16.0);
                        let tolak = egui::Button::new(
                            RichText::new("Tolak").color(Color32::WHITE).size(14.0),
                        )
                        .fill(pal.danger)
                        .corner_radius(18)
                        .min_size(vec2(84.0, 34.0));
                        if ui.add(tolak).clicked() {
                            aksi = Some(AksiBagian::TolakPanggilan(call_id.clone()));
                        }
                    });
                });
        });
    aksi
}

// ------------------------------------------------------------------- status

/// Pembaruan status yang masih berlaku, dikelompokkan per pengirim:
/// (pengirim, daftar urut lama→baru). Pengirim dengan status terbaru di atas;
/// status sendiri ("me") dipisah ke depan.
pub fn kelompok_status(status: &[ChatMessage], sekarang: i64) -> Vec<(String, Vec<ChatMessage>)> {
    let mut per: BTreeMap<String, Vec<ChatMessage>> = BTreeMap::new();
    for m in status
        .iter()
        .filter(|m| !m.deleted && sekarang - m.timestamp < MASA_STATUS)
    {
        per.entry(m.sender.clone()).or_default().push(m.clone());
    }
    let mut out: Vec<(String, Vec<ChatMessage>)> = per.into_iter().collect();
    for (_, daftar) in &mut out {
        daftar.sort_by_key(|m| m.timestamp);
    }
    out.sort_by(|a, b| {
        let saya = |s: &str| s == SENDER_SAYA;
        saya(&b.0).cmp(&saya(&a.0)).then_with(|| {
            let t = |v: &Vec<ChatMessage>| v.last().map_or(0, |m| m.timestamp);
            t(&b.1).cmp(&t(&a.1))
        })
    });
    out
}

pub fn daftar_status(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    kelompok: &[(String, Vec<ChatMessage>)],
    dibuka: Option<&str>,
    dilihat: &std::collections::HashSet<String>,
) -> Option<AksiBagian> {
    let mut aksi = None;
    judul_tab(ui, pal, "Status");
    if kelompok.is_empty() {
        catatan(
            ui,
            pal,
            "Belum ada pembaruan status dalam 24 jam terakhir. Status kontak yang \
             masuk saat RustWA tersambung akan tampil di sini.",
        );
        return None;
    }
    let sekarang = format::now_secs();
    let offset = format::local_offset_secs();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Seperti WhatsApp: yang punya pembaruan belum dilihat di atas.
            let semua_dilihat =
                |d: &Vec<ChatMessage>| d.iter().all(|m| m.from_me || dilihat.contains(&m.id));
            let mut urut: Vec<&(String, Vec<ChatMessage>)> = kelompok.iter().collect();
            urut.sort_by_key(|(p, d)| (p != SENDER_SAYA, semua_dilihat(d)));
            let mut bagian_sebelumnya: Option<bool> = None;
            for (pengirim, daftar) in urut {
                let sudah = semua_dilihat(daftar) && pengirim != SENDER_SAYA;
                if pengirim != SENDER_SAYA && bagian_sebelumnya != Some(sudah) {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new(if sudah { "SUDAH DILIHAT" } else { "TERBARU" })
                                .size(12.5)
                                .color(if sudah {
                                    pal.text_secondary
                                } else {
                                    pal.accent
                                }),
                        );
                    });
                    bagian_sebelumnya = Some(sudah);
                }
                let nama = if pengirim == SENDER_SAYA {
                    "Status saya".to_owned()
                } else {
                    let m = &daftar[0];
                    crate::model::display_sender(m, names)
                };
                let terakhir = daftar.last().map_or(0, |m| m.timestamp);
                let ket = format!(
                    "{} · {} pembaruan",
                    format::chat_list_time(terakhir, sekarang, offset),
                    daftar.len()
                );
                let resp = baris(
                    ui,
                    pal,
                    view,
                    pengirim,
                    false,
                    &nama,
                    &ket,
                    pal.text_secondary,
                    "",
                    None,
                    dibuka == Some(pengirim.as_str()),
                );
                // Cincin hijau di sekeliling avatar, terbagi per pembaruan.
                let c = pos2(
                    resp.rect.left() + 20.0 + RADIUS_AVATAR,
                    resp.rect.center().y,
                );
                cincin_status(
                    ui.painter(),
                    c,
                    RADIUS_AVATAR + 3.5,
                    daftar.len(),
                    if sudah {
                        pal.text_secondary.gamma_multiply(0.6)
                    } else {
                        pal.accent
                    },
                );
                if resp.clicked() {
                    aksi = Some(AksiBagian::BukaStatus(pengirim.clone()));
                }
            }
        });
    aksi
}

/// Cincin status: `n` busur dengan celah kecil, seperti WhatsApp.
fn cincin_status(p: &egui::Painter, c: egui::Pos2, r: f32, n: usize, warna: Color32) {
    let n = n.clamp(1, 30);
    let celah = if n == 1 { 0.0 } else { 0.12 };
    let langkah = std::f32::consts::TAU / n as f32;
    for i in 0..n {
        let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 * langkah + celah / 2.0;
        let a1 = a0 + langkah - celah;
        let titik: Vec<egui::Pos2> = (0..=16)
            .map(|k| {
                let t = a0 + (a1 - a0) * k as f32 / 16.0;
                pos2(c.x + r * t.cos(), c.y + r * t.sin())
            })
            .collect();
        p.add(egui::epaint::PathShape::line(
            titik,
            egui::Stroke::new(2.2, warna),
        ));
    }
}

/// Warna latar status teks, stabil per pesan.
fn warna_status(id: &str) -> Color32 {
    const WARNA: [Color32; 6] = [
        Color32::from_rgb(0x8F, 0x5E, 0xD4),
        Color32::from_rgb(0x24, 0x8E, 0x7E),
        Color32::from_rgb(0xC0, 0x5A, 0x3D),
        Color32::from_rgb(0x3D, 0x6F, 0xC0),
        Color32::from_rgb(0xB0, 0x3E, 0x7A),
        Color32::from_rgb(0x55, 0x7A, 0x2E),
    ];
    let h = id
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(u32::from(b)));
    WARNA[(h as usize) % WARNA.len()]
}

/// Penampil status di panel kanan. Mengembalikan `Some(delta)` untuk
/// berpindah ke status sebelum/sesudah, atau `Some(0)` untuk menutup.
pub fn penampil_status(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    daftar: &[ChatMessage],
    indeks: usize,
    kemajuan: f32,
) -> Option<i32> {
    let mut geser = None;
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_rgb(17, 17, 17));
    let Some(m) = daftar.get(indeks) else {
        return Some(0);
    };
    // Garis kemajuan di atas.
    let n = daftar.len().max(1);
    let lebar_seg = (rect.width() - 40.0 - (n as f32 - 1.0) * 4.0) / n as f32;
    for i in 0..n {
        let x = rect.left() + 20.0 + i as f32 * (lebar_seg + 4.0);
        let r = egui::Rect::from_min_size(pos2(x, rect.top() + 12.0), vec2(lebar_seg, 3.0));
        ui.painter()
            .rect_filled(r, 2.0, Color32::from_white_alpha(70));
        let isi = match i.cmp(&indeks) {
            std::cmp::Ordering::Less => 1.0,
            std::cmp::Ordering::Equal => kemajuan.clamp(0.0, 1.0),
            std::cmp::Ordering::Greater => 0.0,
        };
        if isi > 0.0 {
            let terisi = egui::Rect::from_min_size(r.min, vec2(r.width() * isi, r.height()));
            ui.painter().rect_filled(terisi, 2.0, Color32::WHITE);
        }
    }
    // Kepala: avatar, nama, waktu, tombol tutup.
    let kepala = egui::Rect::from_min_size(
        pos2(rect.left(), rect.top() + 22.0),
        vec2(rect.width(), 52.0),
    );
    view.gambar(
        ui,
        pos2(kepala.left() + 40.0, kepala.center().y),
        20.0,
        &m.sender,
        false,
        pal,
    );
    let nama = if m.from_me {
        "Status saya".to_owned()
    } else {
        crate::model::display_sender(m, names)
    };
    let waktu = format::clock(m.timestamp, format::local_offset_secs());
    ui.painter().text(
        pos2(kepala.left() + 72.0, kepala.center().y - 9.0),
        Align2::LEFT_CENTER,
        nama,
        theme::font_semibold(15.5),
        Color32::WHITE,
    );
    ui.painter().text(
        pos2(kepala.left() + 72.0, kepala.center().y + 11.0),
        Align2::LEFT_CENTER,
        waktu,
        theme::font(12.5),
        Color32::from_white_alpha(180),
    );
    let tutup = egui::Rect::from_center_size(
        pos2(kepala.right() - 32.0, kepala.center().y),
        vec2(36.0, 36.0),
    );
    let resp_tutup = ui.interact(tutup, ui.scope_id().with("tutup-status"), Sense::click());
    icons::tutup(ui.painter(), tutup.center(), 24.0, Color32::WHITE);
    if resp_tutup.on_hover_text("Tutup (Esc)").clicked() {
        geser = Some(0);
    }

    // Isi: teks berwarna, atau gambar/lampiran.
    let isi = egui::Rect::from_center_size(
        pos2(rect.center().x, (kepala.bottom() + rect.bottom()) / 2.0),
        vec2(
            (rect.width() - 160.0).max(200.0),
            (rect.bottom() - kepala.bottom() - 70.0).max(160.0),
        ),
    );
    let mut teks_bawah = m.text.clone();
    match m.media.as_deref() {
        None => {
            ui.painter().rect_filled(isi, 12.0, warna_status(&m.id));
            let job = theme::job_teks(
                &m.text,
                theme::font(26.0),
                Color32::WHITE,
                isi.width() - 60.0,
            );
            let mut job = job;
            job.halign = Align::Center;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(
                isi.center() - vec2(0.0, g.size().y / 2.0),
                g,
                Color32::WHITE,
            );
            teks_bawah.clear();
        }
        Some(media) => {
            let tekstur = view.media.and_then(|mv| match mv.slot(STATUS_JID, &m.id) {
                Some(MediaSlot::Gambar { tekstur, .. }) => Some(tekstur.clone()),
                _ => {
                    if media.jenis.unduh_otomatis() && mv.slot(STATUS_JID, &m.id).is_none() {
                        mv.minta(STATUS_JID, &m.id, false);
                    }
                    mv.thumb(ui.ctx(), STATUS_JID, &m.id, media.thumb.as_deref())
                }
            });
            match tekstur {
                Some(t) => {
                    let [tw, th]: [f32; 2] = t.resolution_vec2().max(vec2(1.0, 1.0)).into();
                    let skala = (isi.width() / tw).min(isi.height() / th);
                    let r =
                        egui::Rect::from_center_size(isi.center(), vec2(tw * skala, th * skala));
                    egui::Image::from_texture(&t)
                        .corner_radius(8)
                        .paint_at(ui, r);
                }
                None => {
                    ui.painter().rect_filled(isi, 12.0, Color32::from_gray(40));
                    ui.painter().text(
                        isi.center(),
                        Align2::CENTER_CENTER,
                        media.ringkasan(""),
                        theme::font(18.0),
                        Color32::WHITE,
                    );
                }
            }
            if !media.jenis.unduh_otomatis() && media.jenis.bisa_diunduh() {
                ui.painter()
                    .circle_filled(isi.center(), 30.0, Color32::from_black_alpha(150));
                icons::play(
                    ui.painter(),
                    isi.center() + vec2(2.0, 0.0),
                    34.0,
                    Color32::WHITE,
                );
                let resp = ui.interact(
                    isi,
                    ui.scope_id().with(("status-isi", &m.id)),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.on_hover_text("Klik untuk memutar").clicked() {
                    match (view.aksi, view.media) {
                        (Some(aksi), _) => {
                            *aksi.borrow_mut() = Some(crate::chatview::AksiPesan::Lihat(m.clone()));
                        }
                        (None, Some(mv)) => mv.minta(STATUS_JID, &m.id, true),
                        _ => {}
                    }
                }
            }
        }
    }
    if !teks_bawah.trim().is_empty() {
        let g = ui.painter().layout_job(theme::job_teks(
            &teks_bawah,
            theme::font(15.0),
            Color32::WHITE,
            isi.width(),
        ));
        let pos = pos2(rect.center().x - g.size().x / 2.0, isi.bottom() + 10.0);
        ui.painter().galley(pos, g, Color32::WHITE);
    }
    // Panah kiri/kanan dan papan ketik.
    for (arah, x, label) in [(-1, rect.left() + 40.0, "‹"), (1, rect.right() - 40.0, "›")] {
        let ada = if arah < 0 {
            indeks > 0
        } else {
            indeks + 1 < daftar.len()
        };
        if !ada {
            continue;
        }
        let r = egui::Rect::from_center_size(pos2(x, isi.center().y), vec2(44.0, 44.0));
        let resp = ui.interact(r, ui.scope_id().with(("geser", arah)), Sense::click());
        ui.painter().circle_filled(
            r.center(),
            22.0,
            Color32::from_white_alpha(if resp.hovered() { 60 } else { 30 }),
        );
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            label,
            theme::font(30.0),
            Color32::WHITE,
        );
        if resp.clicked() {
            geser = Some(arah);
        }
    }
    ui.input(|i| {
        if i.key_pressed(egui::Key::ArrowLeft) && indeks > 0 {
            geser = Some(-1);
        }
        if i.key_pressed(egui::Key::ArrowRight) && indeks + 1 < daftar.len() {
            geser = Some(1);
        }
        if i.key_pressed(egui::Key::Escape) {
            geser = Some(0);
        }
    });
    geser
}

// ------------------------------------------------------------------ saluran

pub fn daftar_saluran(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    saluran: Option<&[Saluran]>,
    online: bool,
    dibuka: Option<&str>,
) -> Option<AksiBagian> {
    let mut aksi = None;
    judul_tab(ui, pal, "Saluran");
    let Some(saluran) = saluran else {
        if online {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.spinner();
                ui.label(RichText::new("Memuat saluran…").color(pal.text_secondary));
            });
            aksi = Some(AksiBagian::MuatSaluran);
        } else {
            catatan(ui, pal, "Saluran dimuat setelah tersambung.");
        }
        return aksi;
    };
    if saluran.is_empty() {
        catatan(ui, pal, "Anda belum mengikuti saluran apa pun.");
        return None;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for s in saluran {
                let ket = match &s.deskripsi {
                    Some(d) => d.lines().next().unwrap_or("").to_owned(),
                    None => format!("{} pengikut", angka_ringkas(s.pengikut)),
                };
                let resp = baris(
                    ui,
                    pal,
                    view,
                    &s.jid,
                    true,
                    &s.nama,
                    &ket,
                    pal.text_secondary,
                    "",
                    None,
                    dibuka == Some(s.jid.as_str()),
                );
                if resp.clicked() {
                    aksi = Some(AksiBagian::BukaSaluran(s.jid.clone()));
                }
            }
        });
    aksi
}

/// "1,2 rb", "3,4 jt" untuk jumlah pengikut.
pub fn angka_ringkas(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1} rb", n as f64 / 1_000.0).replace('.', ","),
        _ => format!("{:.1} jt", n as f64 / 1_000_000.0).replace('.', ","),
    }
}

/// Lampiran sebuah kiriman (saluran atau status) di dalam kotak `lebar`.
/// Foto diunduh otomatis; video/dokumen diunduh lalu dibuka saat diklik.
fn lampiran_kiriman(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    kunci_chat: &str,
    id: &str,
    media: &crate::model::InfoMedia,
    lebar: f32,
) {
    use crate::model::JenisMedia;
    let Some(mv) = view.media else {
        return;
    };
    let slot = mv.slot(kunci_chat, id);
    match media.jenis {
        JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif => {
            if media.jenis == JenisMedia::Gambar && slot.is_none() {
                mv.minta(kunci_chat, id, false);
            }
            let tekstur = match slot {
                Some(MediaSlot::Gambar { tekstur, .. }) => Some(tekstur.clone()),
                _ => mv.thumb(ui.ctx(), kunci_chat, id, media.thumb.as_deref()),
            };
            let (l, t) = crate::media::ukuran_tampil(media.lebar, media.tinggi, lebar);
            let (r, resp) = ui.allocate_exact_size(vec2(l, t), Sense::click());
            match &tekstur {
                Some(tx) => {
                    let [tw, th]: [f32; 2] = tx.resolution_vec2().max(vec2(1.0, 1.0)).into();
                    let skala = (r.width() / tw).max(r.height() / th);
                    let uv = egui::Rect::from_center_size(
                        pos2(0.5, 0.5),
                        vec2(r.width() / skala / tw, r.height() / skala / th),
                    );
                    egui::Image::from_texture(tx)
                        .uv(uv)
                        .corner_radius(6)
                        .paint_at(ui, r);
                }
                None => {
                    ui.painter().rect_filled(r, 6.0, pal.input_bg);
                }
            }
            let p = ui.painter();
            if matches!(slot, Some(MediaSlot::Menunggu)) {
                p.circle_filled(r.center(), 22.0, Color32::from_black_alpha(140));
                ui.put(
                    egui::Rect::from_center_size(r.center(), vec2(24.0, 24.0)),
                    egui::Spinner::new().size(22.0).color(Color32::WHITE),
                );
            } else if media.jenis != JenisMedia::Gambar {
                p.circle_filled(r.center(), 24.0, Color32::from_black_alpha(140));
                icons::play(p, r.center() + vec2(1.5, 0.0), 26.0, Color32::WHITE);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp
                .on_hover_text(if media.jenis == JenisMedia::Gambar {
                    "Klik untuk membuka ukuran penuh"
                } else {
                    "Klik untuk memutar di pemutar Windows"
                })
                .clicked()
            {
                mv.minta(kunci_chat, id, true);
            }
        }
        _ => {
            let teks = media.ringkasan("");
            let resp = ui.add(
                egui::Button::new(RichText::new(teks).color(pal.text))
                    .fill(Color32::from_black_alpha(40))
                    .min_size(vec2(lebar, 44.0)),
            );
            if media.jenis.bisa_diunduh() && resp.on_hover_text("Klik untuk membuka").clicked() {
                mv.minta(kunci_chat, id, true);
            }
        }
    }
}

/// Isi saluran di panel kanan: kepala dan kiriman terbaru (hanya baca).
pub fn isi_saluran(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    saluran: &Saluran,
    pesan: Option<&[PesanSaluran]>,
) {
    egui::Frame::new()
        .fill(pal.header_bg)
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                view.gambar(ui, r.center(), 20.0, &saluran.jid, true, pal);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new(&saluran.nama)
                            .font(theme::font_semibold(16.5))
                            .color(pal.text),
                    );
                    let pengikut = if saluran.pengikut > 0 {
                        format!("Saluran · {} pengikut", angka_ringkas(saluran.pengikut))
                    } else {
                        "Saluran".to_owned()
                    };
                    ui.label(RichText::new(pengikut).size(12.5).color(pal.text_secondary));
                });
            });
        });
    let area = ui.available_rect_before_wrap();
    theme::paint_doodles(&ui.painter_at(area), area, pal.doodle);
    let Some(pesan) = pesan else {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.spinner();
        });
        return;
    };
    let offset = format::local_offset_secs();
    let mut urut: Vec<&PesanSaluran> = pesan.iter().collect();
    urut.sort_by_key(|p| p.ts);
    let kunci = format!("saluran:{}", saluran.jid);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let tepi = (ui.available_width() * 0.025).clamp(12.0, 28.0) as i8;
            egui::Frame::new()
                .inner_margin(Margin {
                    left: tepi,
                    right: tepi,
                    top: 12,
                    bottom: 12,
                })
                .show(ui, |ui| {
                    if let Some(d) = &saluran.deskripsi {
                        ui.vertical_centered(|ui| {
                            egui::Frame::new()
                                .fill(pal.pill_bg)
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.set_max_width(ui.available_width().min(420.0));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(d).size(12.5).color(pal.text_secondary),
                                        )
                                        .wrap(),
                                    );
                                });
                        });
                        ui.add_space(10.0);
                    }
                    if urut.is_empty() {
                        ui.label(RichText::new("Belum ada kiriman.").color(pal.text_secondary));
                    }
                    let maks = (ui.available_width() * 0.75).clamp(260.0, 520.0);
                    for p in urut {
                        let id = p.id.to_string();
                        egui::Frame::new()
                            .fill(pal.bubble_in)
                            .corner_radius(8)
                            .inner_margin(Margin::same(4))
                            .show(ui, |ui| {
                                ui.set_width(maks);
                                ui.spacing_mut().item_spacing.y = 4.0;
                                if let Some(media) = &p.media {
                                    lampiran_kiriman(ui, pal, view, &kunci, &id, media, maks);
                                }
                                egui::Frame::new()
                                    .inner_margin(Margin::symmetric(5, 2))
                                    .show(ui, |ui| {
                                        if !p.teks.is_empty() {
                                            let potongan = crate::richtext::urai(&p.teks);
                                            ui.add(
                                                egui::Label::new(
                                                    crate::chatview::job_dari_potongan(
                                                        &potongan,
                                                        pal,
                                                        14.5,
                                                        maks - 10.0,
                                                    ),
                                                )
                                                .wrap(),
                                            );
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                            ui.label(
                                                RichText::new(format::clock(p.ts, offset))
                                                    .size(11.5)
                                                    .color(pal.text_secondary),
                                            );
                                        });
                                    });
                            });
                        ui.add_space(10.0);
                    }
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(
                                "Reaksi dan balasan ke saluran belum tersedia di RustWA.",
                            )
                            .size(12.0)
                            .italics()
                            .color(pal.text_secondary),
                        );
                    });
                });
        });
}

// ---------------------------------------------------------------- komunitas

pub fn daftar_komunitas(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    names: &NameBook,
    komunitas: &[(String, Vec<String>)],
    pratinjau: &dyn Fn(&str) -> Option<String>,
) -> Option<AksiBagian> {
    let mut aksi = None;
    judul_tab(ui, pal, "Komunitas");
    if komunitas.is_empty() {
        catatan(
            ui,
            pal,
            "Belum ada komunitas. Daftar diambil dari grup yang Anda ikuti setelah tersambung.",
        );
        return None;
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (k, grup) in komunitas {
                // Kepala komunitas: foto, nama, jumlah grup.
                let nama = display_title(k, ChatKind::Group, names);
                let ket = format!("{} grup", grup.len());
                if baris(
                    ui,
                    pal,
                    view,
                    k,
                    true,
                    &nama,
                    &ket,
                    pal.text_secondary,
                    "",
                    None,
                    false,
                )
                .on_hover_text("Buka pengumuman komunitas")
                .clicked()
                {
                    aksi = Some(AksiBagian::BukaChat(k.clone()));
                }
                // Grup-grupnya, lebih kecil dan menjorok.
                for g in grup {
                    let lebar = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 56.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect.shrink2(vec2(8.0, 2.0)), 10.0, pal.row_hover);
                    }
                    let c = pos2(rect.left() + 56.0, rect.center().y);
                    view.gambar(ui, c, 17.0, g, true, pal);
                    let kiri = rect.left() + 84.0;
                    let lebar_teks = rect.right() - kiri - 20.0;
                    let nama = display_title(g, ChatKind::Group, names);
                    let gj = satu_baris(ui, &nama, theme::font(15.0), pal.text, lebar_teks);
                    let ket = pratinjau(g).unwrap_or_else(|| "Grup di komunitas".to_owned());
                    let gk =
                        satu_baris(ui, &ket, theme::font(13.0), pal.text_secondary, lebar_teks);
                    let p = ui.painter();
                    p.galley(pos2(kiri, rect.top() + 9.0), gj, pal.text);
                    p.galley(pos2(kiri, rect.top() + 31.0), gk, pal.text_secondary);
                    if resp.clicked() {
                        aksi = Some(AksiBagian::BukaChat(g.clone()));
                    }
                }
                ui.add_space(4.0);
                let y = ui.cursor().top();
                let x = ui.max_rect();
                ui.painter().line_segment(
                    [pos2(x.left() + 20.0, y), pos2(x.right() - 20.0, y)],
                    egui::Stroke::new(1.0, pal.divider),
                );
                ui.add_space(6.0);
            }
        });
    aksi
}

/// Panel kanan kosong untuk tab tanpa isi terpilih.
pub fn panel_kosong(ui: &mut egui::Ui, pal: &Palette, kode: char, judul: &str, ket: &str) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 90.0).max(20.0));
            ui.label(
                RichText::new(kode.to_string())
                    .family(theme::ikon_family())
                    .size(72.0)
                    .color(pal.text_secondary.gamma_multiply(0.6)),
            );
            ui.add_space(12.0);
            ui.label(
                RichText::new(judul)
                    .font(theme::font_semibold(22.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(ket).size(14.0).color(pal.text_secondary));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(id: &str, dari: &str, ts: i64) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            chat_id: STATUS_JID.into(),
            sender: dari.into(),
            from_me: dari == SENDER_SAYA,
            text: "x".into(),
            timestamp: ts,
            ..Default::default()
        }
    }

    #[test]
    fn status_dikelompokkan_dan_yang_kedaluwarsa_dibuang() {
        let sekarang = 100_000;
        let daftar = vec![
            st("1", "a@s.whatsapp.net", sekarang - 100),
            st("2", "b@s.whatsapp.net", sekarang - 50),
            st("3", "a@s.whatsapp.net", sekarang - 10),
            st("4", "c@s.whatsapp.net", sekarang - MASA_STATUS - 1),
            st("5", SENDER_SAYA, sekarang - 500),
        ];
        let k = kelompok_status(&daftar, sekarang);
        let urutan: Vec<&str> = k.iter().map(|(s, _)| s.as_str()).collect();
        // Status sendiri dulu, lalu yang terbaru.
        assert_eq!(
            urutan,
            vec![SENDER_SAYA, "a@s.whatsapp.net", "b@s.whatsapp.net"]
        );
        assert_eq!(
            k[1].1.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["1", "3"]
        );
    }

    #[test]
    fn angka_pengikut_ringkas() {
        assert_eq!(angka_ringkas(950), "950");
        assert_eq!(angka_ringkas(1_250), "1,2 rb");
        assert_eq!(angka_ringkas(3_400_000), "3,4 jt");
    }
}
