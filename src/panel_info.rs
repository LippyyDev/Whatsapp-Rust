//! Panel di kanan percakapan, seperti WhatsApp Desktop: info kontak/grup,
//! pesan berbintang, media, dan pencarian di dalam chat. Fungsi di sini
//! hanya menggambar dan mengembalikan aksi; data dan perintah diurus `app`.

use eframe::egui::{self, Align2, Color32, Margin, RichText, Sense, pos2, vec2};

use crate::app::satu_baris;
use crate::avatar::AvatarView;
use crate::format;
use crate::ikon_fluent as ikon;
use crate::model::{
    AnggotaGrup, ChatKind, ChatMessage, InfoChat, JenisMedia, NameBook, PeranAnggota,
    display_sender, nomor_tampil,
};
use crate::theme::{self, Palette};

/// Lebar panel kanan.
pub const LEBAR_PANEL: f32 = 400.0;

/// Isi panel kanan yang sedang dibuka, beserta datanya dari penyimpanan.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelKanan {
    Info {
        /// Lampiran terbaru untuk pratinjau (paling banyak beberapa).
        media: Vec<ChatMessage>,
        media_total: usize,
        bintang: usize,
    },
    Berbintang(Vec<ChatMessage>),
    Media(Vec<ChatMessage>),
    Cari {
        kata: String,
        /// Kata yang hasilnya sedang ditampilkan.
        dicari: String,
        hasil: Vec<ChatMessage>,
    },
}

impl PanelKanan {
    pub fn cari() -> Self {
        Self::Cari {
            kata: String::new(),
            dicari: String::new(),
            hasil: Vec::new(),
        }
    }
}

/// Aksi dari panel kanan.
#[derive(Debug, Clone, PartialEq)]
pub enum AksiPanel {
    Tutup,
    /// Kembali ke info dari daftar berbintang/media.
    KeInfo,
    KeBerbintang,
    KeMedia,
    /// Gulir percakapan ke pesan ini dan sorot sebentar.
    LompatKe(Box<ChatMessage>),
    /// Bisukan selamanya (`true`) atau bunyikan lagi.
    Bisukan(bool),
    Blokir(bool),
    KeluarGrup,
    Kosongkan,
    Hapus,
    /// Buka chat pribadi dengan anggota grup.
    ChatPribadi(String),
    /// Isi kolom cari berubah: cari ulang.
    Cari(String),
}

/// Data chat yang ditampilkan di panel info.
pub struct DataInfo<'a> {
    pub chat_id: &'a str,
    pub kind: ChatKind,
    pub judul: &'a str,
    pub info: Option<&'a InfoChat>,
    /// Anggota grup, sudah diurutkan.
    pub anggota: &'a [AnggotaGrup],
    pub names: &'a NameBook,
    pub saya: &'a [String],
    pub bisu: bool,
    pub offset: i32,
}

/// Menggambar panel kanan; aksi yang dipilih dikembalikan.
pub fn panel(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    panel: &mut PanelKanan,
    data: &DataInfo,
) -> Option<AksiPanel> {
    let mut aksi = None;
    let (judul, kembali) = match panel {
        PanelKanan::Info { .. } => (
            if data.kind == ChatKind::Group {
                "Info grup"
            } else {
                "Info kontak"
            },
            false,
        ),
        PanelKanan::Berbintang(_) => ("Pesan berbintang", true),
        PanelKanan::Media(_) => ("Media dan dokumen", true),
        PanelKanan::Cari { .. } => ("Cari pesan", false),
    };
    if let Some(a) = kepala(ui, pal, judul, kembali) {
        aksi = Some(a);
    }
    match panel {
        PanelKanan::Info {
            media,
            media_total,
            bintang,
        } => {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(a) = isi_info(ui, pal, view, data, media, *media_total, *bintang) {
                        aksi = Some(a);
                    }
                });
        }
        PanelKanan::Berbintang(daftar) => {
            if daftar.is_empty() {
                kosong(
                    ui,
                    pal,
                    ikon::BINTANG,
                    "Tidak ada pesan berbintang",
                    "Bintangi pesan lewat menunya supaya mudah ditemukan lagi di sini.",
                );
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        for m in daftar.iter() {
                            if hasil_pesan(ui, pal, data, m, None).clicked() {
                                aksi = Some(AksiPanel::LompatKe(Box::new(m.clone())));
                            }
                        }
                    });
            }
        }
        PanelKanan::Media(daftar) => {
            if daftar.is_empty() {
                kosong(
                    ui,
                    pal,
                    ikon::KAMERA_GALERI,
                    "Belum ada media",
                    "Foto, video, dan dokumen di chat ini akan tampil di sini.",
                );
            } else {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(a) = kisi_media(ui, pal, view, data, daftar) {
                            aksi = Some(a);
                        }
                    });
            }
        }
        PanelKanan::Cari {
            kata,
            dicari,
            hasil,
        } => {
            if let Some(a) = isi_cari(ui, pal, data, kata, dicari, hasil) {
                aksi = Some(a);
            }
        }
    }
    aksi
}

/// Kepala panel: tombol tutup (atau kembali) dan judul, setinggi header chat.
fn kepala(ui: &mut egui::Ui, pal: &Palette, judul: &str, kembali: bool) -> Option<AksiPanel> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.header_bg);
    let tombol =
        egui::Rect::from_center_size(pos2(rect.left() + 32.0, rect.center().y), vec2(40.0, 40.0));
    let resp = ui
        .interact(
            tombol,
            ui.scope_id().with(("panel-tutup", judul)),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if kembali { "Kembali" } else { "Tutup" });
    if resp.hovered() {
        p.circle_filled(tombol.center(), 20.0, pal.row_hover);
    }
    p.text(
        tombol.center(),
        Align2::CENTER_CENTER,
        if kembali { ikon::KEMBALI } else { ikon::TUTUP },
        egui::FontId::new(20.0, theme::ikon_family()),
        pal.text_secondary,
    );
    p.text(
        pos2(rect.left() + 68.0, rect.center().y),
        Align2::LEFT_CENTER,
        judul,
        theme::font_semibold(16.5),
        pal.text,
    );
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, pal.divider),
    );
    resp.clicked().then_some(if kembali {
        AksiPanel::KeInfo
    } else {
        AksiPanel::Tutup
    })
}

/// Pemisah antar-bagian: pita tipis berwarna latar percakapan.
fn pemisah(ui: &mut egui::Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, pal.pita());
}

fn kosong(ui: &mut egui::Ui, pal: &Palette, kode: char, judul: &str, ket: &str) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(kode.to_string())
                .font(egui::FontId::new(44.0, theme::ikon_family()))
                .color(pal.text_secondary.gamma_multiply(0.7)),
        );
        ui.add_space(10.0);
        ui.label(
            RichText::new(judul)
                .font(theme::font_semibold(16.0))
                .color(pal.text),
        );
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(ket).size(13.5).color(pal.text_secondary)).wrap());
    });
}

/// Baris aksi berikon (Pesan berbintang, Bisukan, Blokir, ...).
fn baris_aksi(
    ui: &mut egui::Ui,
    pal: &Palette,
    kode: char,
    judul: &str,
    kanan: Option<&str>,
    warna: Color32,
) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 52.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, pal.row_hover);
    }
    let p = ui.painter();
    p.text(
        pos2(rect.left() + 34.0, rect.center().y),
        Align2::CENTER_CENTER,
        kode,
        egui::FontId::new(20.0, theme::ikon_family()),
        if warna == pal.danger {
            warna
        } else {
            pal.text_secondary
        },
    );
    p.text(
        pos2(rect.left() + 68.0, rect.center().y),
        Align2::LEFT_CENTER,
        judul,
        theme::font(15.0),
        warna,
    );
    if let Some(kanan) = kanan {
        p.text(
            pos2(rect.right() - 22.0, rect.center().y),
            Align2::RIGHT_CENTER,
            kanan,
            theme::font(13.5),
            pal.text_secondary,
        );
    }
    resp
}

/// Sakelar bulat seperti WhatsApp.
fn sakelar(p: &egui::Painter, pal: &Palette, c: egui::Pos2, nyala: bool) {
    let r = egui::Rect::from_center_size(c, vec2(36.0, 20.0));
    p.rect_filled(
        r,
        10.0,
        if nyala {
            pal.accent
        } else {
            pal.text_secondary.gamma_multiply(0.35)
        },
    );
    let x = if nyala {
        r.right() - 10.0
    } else {
        r.left() + 10.0
    };
    p.circle_filled(
        pos2(x, c.y),
        7.0,
        if nyala || !pal.dark {
            Color32::WHITE
        } else {
            pal.text_secondary
        },
    );
}

fn label_bagian(
    ui: &mut egui::Ui,
    pal: &Palette,
    teks: &str,
    kanan: Option<&str>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let p = ui.painter();
    p.text(
        pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        teks,
        theme::font(13.5),
        pal.text_secondary,
    );
    if let Some(kanan) = kanan {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        p.text(
            pos2(rect.right() - 22.0, rect.center().y),
            Align2::RIGHT_CENTER,
            kanan,
            theme::font(13.5),
            if resp.hovered() {
                pal.accent
            } else {
                pal.text_secondary
            },
        );
    }
    resp
}

#[allow(clippy::too_many_arguments)]
fn isi_info(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    data: &DataInfo,
    media: &[ChatMessage],
    media_total: usize,
    bintang: usize,
) -> Option<AksiPanel> {
    let mut aksi = None;
    let grup = data.kind == ChatKind::Group;
    // Foto besar, nama, dan nomor / jumlah anggota.
    ui.add_space(26.0);
    let lebar = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(lebar, 170.0), Sense::hover());
    view.gambar(ui, rect.center(), 80.0, data.chat_id, grup, pal);
    ui.add_space(14.0);
    ui.vertical_centered(|ui| {
        let g = satu_baris(
            ui,
            data.judul,
            theme::font_semibold(21.0),
            pal.text,
            lebar - 40.0,
        );
        ui.label(g);
        ui.add_space(4.0);
        let sub = if grup {
            if data.anggota.is_empty() {
                Some("Grup".to_owned())
            } else {
                Some(format!("Grup · {} anggota", data.anggota.len()))
            }
        } else {
            nomor_tampil(data.chat_id, data.names).filter(|n| n != data.judul)
        };
        if let Some(sub) = sub {
            ui.label(
                RichText::new(sub)
                    .font(theme::font(15.0))
                    .color(pal.text_secondary),
            );
        }
        if data.info.is_some_and(|i| i.bisnis) {
            ui.add_space(2.0);
            ui.label(RichText::new("Akun bisnis").size(13.0).color(pal.accent));
        }
    });
    ui.add_space(18.0);
    pemisah(ui, pal);

    // Info (about) kontak, atau deskripsi grup.
    let (label, isi) = if grup {
        (
            "Deskripsi grup",
            data.info.and_then(|i| i.deskripsi.clone()),
        )
    } else {
        ("Info", data.info.and_then(|i| i.info.clone()))
    };
    let isi_kosong = match data.info {
        None => "Memuat…",
        Some(_) if grup => "Belum ada deskripsi",
        Some(_) => "—",
    };
    egui::Frame::new()
        .inner_margin(Margin::symmetric(24, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).size(13.5).color(pal.text_secondary));
            ui.add_space(6.0);
            let teks = isi.as_deref().unwrap_or(isi_kosong);
            let job = theme::job_teks(
                teks,
                theme::font(15.0),
                if isi.is_some() {
                    pal.text
                } else {
                    pal.text_secondary
                },
                ui.available_width(),
            );
            ui.label(job);
            if grup && let Some(info) = data.info {
                if let Some(ts) = info.dibuat {
                    ui.add_space(8.0);
                    let oleh = info
                        .pembuat
                        .as_deref()
                        .map(|j| nama_orang(j, data.names, data.saya));
                    let tanggal = format::day_label(ts, format::now_secs(), data.offset);
                    let teks = match oleh {
                        Some(o) => format!("Dibuat oleh {o}, {tanggal}"),
                        None => format!("Dibuat {tanggal}"),
                    };
                    ui.label(RichText::new(teks).size(12.5).color(pal.text_secondary));
                }
                if info.hanya_admin {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Hanya admin yang dapat mengirim pesan")
                            .size(12.5)
                            .color(pal.text_secondary),
                    );
                }
            }
        });
    pemisah(ui, pal);

    // Media: label dengan jumlah, lalu deretan gambar kecil.
    ui.add_space(6.0);
    let kanan = format!("{media_total} ›");
    if label_bagian(ui, pal, "Media dan dokumen", Some(&kanan)).clicked() {
        aksi = Some(AksiPanel::KeMedia);
    }
    if !media.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            let sisi = ((ui.available_width() - 20.0 - 16.0) / 3.0).clamp(60.0, 110.0);
            for m in media.iter().take(3) {
                if kotak_media(ui, pal, view, m, sisi).clicked() {
                    aksi = Some(AksiPanel::LompatKe(Box::new(m.clone())));
                }
            }
        });
        ui.add_space(12.0);
    }
    pemisah(ui, pal);

    // Aksi umum.
    let bintang_teks = format!("{bintang} ›");
    if baris_aksi(
        ui,
        pal,
        ikon::BINTANG,
        "Pesan berbintang",
        Some(&bintang_teks),
        pal.text,
    )
    .clicked()
    {
        aksi = Some(AksiPanel::KeBerbintang);
    }
    let resp = baris_aksi(ui, pal, ikon::BISU, "Bisukan notifikasi", None, pal.text);
    sakelar(
        ui.painter(),
        pal,
        pos2(resp.rect.right() - 40.0, resp.rect.center().y),
        data.bisu,
    );
    if resp.clicked() {
        aksi = Some(AksiPanel::Bisukan(!data.bisu));
    }
    pemisah(ui, pal);

    // Anggota grup.
    if grup && !data.anggota.is_empty() {
        ui.add_space(6.0);
        label_bagian(ui, pal, &format!("{} anggota", data.anggota.len()), None);
        for a in data.anggota {
            if let Some(x) = baris_anggota(ui, pal, view, data, a) {
                aksi = Some(x);
            }
        }
        ui.add_space(6.0);
        pemisah(ui, pal);
    }

    // Aksi berbahaya (merah).
    let saya_anggota = data
        .anggota
        .iter()
        .any(|a| sendiri(&a.jid, data.names, data.saya));
    if grup {
        if saya_anggota
            && baris_aksi(ui, pal, ikon::KELUAR, "Keluar grup", None, pal.danger).clicked()
        {
            aksi = Some(AksiPanel::KeluarGrup);
        }
    } else {
        let diblokir = data.info.and_then(|i| i.diblokir).unwrap_or(false);
        let teks = if diblokir {
            format!("Buka blokir {}", data.judul)
        } else {
            format!("Blokir {}", data.judul)
        };
        if baris_aksi(ui, pal, ikon::DILARANG, &teks, None, pal.danger).clicked() {
            aksi = Some(AksiPanel::Blokir(!diblokir));
        }
    }
    if baris_aksi(ui, pal, ikon::HAPUS, "Kosongkan chat", None, pal.danger).clicked() {
        aksi = Some(AksiPanel::Kosongkan);
    }
    if baris_aksi(ui, pal, ikon::HAPUS, "Hapus chat", None, pal.danger).clicked() {
        aksi = Some(AksiPanel::Hapus);
    }
    ui.add_space(24.0);
    aksi
}

/// Apakah `jid` adalah akun sendiri.
fn sendiri(jid: &str, names: &NameBook, saya: &[String]) -> bool {
    let nomor = names.nomor_jid(jid).unwrap_or(jid);
    saya.iter().any(|s| s == jid || s == nomor)
}

/// Nama orang untuk ditampilkan: "Anda", nama kontak, atau nomornya.
fn nama_orang(jid: &str, names: &NameBook, saya: &[String]) -> String {
    if sendiri(jid, names, saya) {
        return "Anda".to_owned();
    }
    crate::model::display_title(jid, ChatKind::Direct, names)
}

fn baris_anggota(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    data: &DataInfo,
    a: &AnggotaGrup,
) -> Option<AksiPanel> {
    let saya = sendiri(&a.jid, data.names, data.saya);
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 62.0), Sense::click());
    if !saya {
        resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if resp.hovered() && !saya {
        ui.painter().rect_filled(rect, 0.0, pal.row_hover);
    }
    view.gambar(
        ui,
        pos2(rect.left() + 44.0, rect.center().y),
        20.0,
        &a.jid,
        false,
        pal,
    );
    let p = ui.painter();
    let x = rect.left() + 78.0;
    let kanan_lebar = if a.peran.admin() { 96.0 } else { 0.0 };
    let lebar_teks = rect.right() - x - 18.0 - kanan_lebar;
    let nama = nama_orang(&a.jid, data.names, data.saya);
    let nomor = nomor_tampil(&a.jid, data.names).filter(|n| *n != nama && !saya);
    let y_nama = if nomor.is_some() { -9.0 } else { 0.0 };
    let g = satu_baris(ui, &nama, theme::font(15.5), pal.text, lebar_teks);
    p.galley(
        pos2(x, rect.center().y + y_nama - g.size().y / 2.0),
        g,
        pal.text,
    );
    if let Some(nomor) = nomor {
        let g = satu_baris(
            ui,
            &nomor,
            theme::font(12.5),
            pal.text_secondary,
            lebar_teks,
        );
        p.galley(
            pos2(x, rect.center().y + 11.0 - g.size().y / 2.0),
            g,
            pal.text_secondary,
        );
    }
    if a.peran.admin() {
        let teks = if a.peran == PeranAnggota::Pembuat {
            "Pembuat grup"
        } else {
            "Admin grup"
        };
        let g = p.layout_no_wrap(teks.to_owned(), theme::font(11.5), pal.accent);
        let kotak = egui::Rect::from_min_size(
            pos2(
                rect.right() - 18.0 - g.size().x - 14.0,
                rect.center().y - 11.0,
            ),
            vec2(g.size().x + 14.0, 22.0),
        );
        p.rect_filled(kotak, 6.0, pal.accent.gamma_multiply(0.15));
        p.galley(
            pos2(kotak.left() + 7.0, kotak.center().y - g.size().y / 2.0),
            g,
            pal.accent,
        );
    }
    (resp.clicked() && !saya).then(|| AksiPanel::ChatPribadi(a.jid.clone()))
}

/// Kotak gambar kecil lampiran (foto/video) atau ikon dokumen.
fn kotak_media(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    m: &ChatMessage,
    sisi: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(sisi, sisi), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    p.rect_filled(rect, 8.0, pal.isian());
    let Some(media) = m.media.as_deref() else {
        return resp;
    };
    let tekstur = view
        .media
        .and_then(|mv| mv.thumb(ui.ctx(), &m.chat_id, &m.id, media.thumb.as_deref()));
    match tekstur {
        Some(t) if media.jenis != JenisMedia::Dokumen => {
            // Potong tengah supaya persegi.
            let ukuran = t.resolution_vec2();
            let (w, h) = (ukuran.x.max(1.0), ukuran.y.max(1.0));
            let skala = (sisi / w).max(sisi / h);
            let (uw, uh) = (sisi / (w * skala), sisi / (h * skala));
            let uv = egui::Rect::from_center_size(pos2(0.5, 0.5), vec2(uw, uh));
            let gambar = egui::Image::new(&t)
                .uv(uv)
                .corner_radius(8)
                .fit_to_exact_size(rect.size());
            gambar.paint_at(ui, rect);
        }
        _ => {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                if media.jenis == JenisMedia::Dokumen {
                    ikon::DOKUMEN
                } else {
                    ikon::KAMERA_GALERI
                },
                egui::FontId::new(sisi * 0.32, theme::ikon_family()),
                pal.text_secondary,
            );
        }
    }
    if media.jenis == JenisMedia::Video {
        let c = pos2(rect.left() + 16.0, rect.bottom() - 14.0);
        p.text(
            c,
            Align2::CENTER_CENTER,
            ikon::PUTAR,
            egui::FontId::new(14.0, theme::ikon_isi_family()),
            Color32::WHITE,
        );
    }
    if resp.hovered() {
        p.rect_filled(rect, 8.0, Color32::from_black_alpha(40));
    }
    resp
}

fn kisi_media(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    data: &DataInfo,
    daftar: &[ChatMessage],
) -> Option<AksiPanel> {
    let mut aksi = None;
    let (gambar, dokumen): (Vec<_>, Vec<_>) = daftar.iter().partition(|m| {
        m.media
            .as_deref()
            .is_some_and(|x| x.jenis != JenisMedia::Dokumen)
    });
    ui.add_space(12.0);
    if !gambar.is_empty() {
        label_bagian(ui, pal, "Media", None);
        let kolom = 3usize;
        let jarak = 6.0;
        let sisi =
            ((ui.available_width() - 40.0 - jarak * (kolom as f32 - 1.0)) / kolom as f32).max(40.0);
        for baris in gambar.chunks(kolom) {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                ui.spacing_mut().item_spacing.x = jarak;
                for m in baris {
                    if kotak_media(ui, pal, view, m, sisi)
                        .on_hover_text(format::day_label(
                            m.timestamp,
                            format::now_secs(),
                            data.offset,
                        ))
                        .clicked()
                    {
                        aksi = Some(AksiPanel::LompatKe(Box::new((*m).clone())));
                    }
                }
            });
            ui.add_space(jarak);
        }
        ui.add_space(10.0);
    }
    if !dokumen.is_empty() {
        label_bagian(ui, pal, "Dokumen", None);
        for m in dokumen {
            let info = m.media.as_deref();
            let nama = info.and_then(|i| i.nama.as_deref()).unwrap_or("Dokumen");
            let ket = format!(
                "{} · {}",
                info.map(|i| crate::model::ukuran_berkas(i.ukuran))
                    .unwrap_or_default(),
                format::day_label(m.timestamp, format::now_secs(), data.offset)
            );
            let lebar = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 58.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                ui.painter().rect_filled(rect, 0.0, pal.row_hover);
            }
            let p = ui.painter();
            p.text(
                pos2(rect.left() + 38.0, rect.center().y),
                Align2::CENTER_CENTER,
                ikon::DOKUMEN,
                egui::FontId::new(24.0, theme::ikon_family()),
                pal.text_secondary,
            );
            let x = rect.left() + 66.0;
            let g = satu_baris(
                ui,
                nama,
                theme::font(14.5),
                pal.text,
                rect.right() - x - 18.0,
            );
            p.galley(
                pos2(x, rect.center().y - 9.0 - g.size().y / 2.0),
                g,
                pal.text,
            );
            p.text(
                pos2(x, rect.center().y + 11.0),
                Align2::LEFT_CENTER,
                ket,
                theme::font(12.5),
                pal.text_secondary,
            );
            if resp.clicked() {
                aksi = Some(AksiPanel::LompatKe(Box::new(m.clone())));
            }
        }
    }
    aksi
}

/// Potongan teks di sekitar kata yang dicari, supaya kata itu terlihat.
pub fn potongan_sekitar(teks: &str, kata: &str, sebelum: usize) -> String {
    let teks = teks.replace('\n', " ");
    let kecil = teks.to_lowercase();
    let kata = kata.trim().to_lowercase();
    // Huruf kecil yang panjang byte-nya berubah tidak bisa dipetakan balik.
    if kata.is_empty() || kecil.len() != teks.len() {
        return teks;
    }
    let Some(mulai) = kecil.find(&kata) else {
        return teks;
    };
    let awal_char = teks[..mulai].chars().count();
    if awal_char <= sebelum {
        return teks;
    }
    let lewati = awal_char - sebelum;
    let sisa: String = teks.chars().skip(lewati).collect();
    format!("…{}", sisa.trim_start())
}

/// Teks dengan kata yang dicari ditebalkan dan diberi warna aksen.
fn job_sorot(teks: &str, kata: &str, pal: &Palette, lebar: f32) -> egui::text::LayoutJob {
    let biasa = egui::TextFormat::simple(theme::font(14.0), pal.text_secondary);
    let sorot = egui::TextFormat::simple(theme::font_semibold(14.0), pal.accent);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = lebar;
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    let kecil = teks.to_lowercase();
    let kata = kata.trim().to_lowercase();
    if kata.is_empty() || kecil.len() != teks.len() {
        theme::tambah_teks(&mut job, teks, biasa);
        return job;
    }
    let mut pos = 0;
    while let Some(i) = kecil[pos..].find(&kata) {
        let a = pos + i;
        let b = a + kata.len();
        if !teks.is_char_boundary(a) || !teks.is_char_boundary(b) {
            break;
        }
        theme::tambah_teks(&mut job, &teks[pos..a], biasa.clone());
        theme::tambah_teks(&mut job, &teks[a..b], sorot.clone());
        pos = b;
    }
    theme::tambah_teks(&mut job, &teks[pos..], biasa);
    job
}

/// Satu hasil (pencarian atau berbintang): pengirim + tanggal, lalu teks.
fn hasil_pesan(
    ui: &mut egui::Ui,
    pal: &Palette,
    data: &DataInfo,
    m: &ChatMessage,
    kata: Option<&str>,
) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 74.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, pal.row_hover);
    }
    let x = rect.left() + 24.0;
    let lebar_teks = rect.right() - x - 20.0;
    let p = ui.painter();
    let pengirim = if m.from_me {
        "Anda".to_owned()
    } else if data.kind == ChatKind::Group {
        display_sender(m, data.names)
    } else {
        data.judul.to_owned()
    };
    let tanggal = format::chat_list_time(m.timestamp, format::now_secs(), data.offset);
    let g_tgl = p.layout_no_wrap(tanggal, theme::font(12.0), pal.text_secondary);
    let g = satu_baris(
        ui,
        &pengirim,
        theme::font_semibold(13.5),
        pal.text,
        lebar_teks - g_tgl.size().x - 10.0,
    );
    p.galley(pos2(x, rect.top() + 12.0), g, pal.text);
    p.galley(
        pos2(rect.right() - 20.0 - g_tgl.size().x, rect.top() + 13.0),
        g_tgl,
        pal.text_secondary,
    );
    let teks = if let Some(media) = m.media.as_deref() {
        media.ringkasan(&m.text)
    } else {
        m.text.clone()
    };
    let teks = crate::chatview::teks_sebutan(&crate::richtext::teks_polos(&teks), data.names);
    let job = match kata {
        Some(k) => job_sorot(&potongan_sekitar(&teks, k, 24), k, pal, lebar_teks),
        None => {
            let mut j = theme::job_teks(
                &teks.replace('\n', " "),
                theme::font(14.0),
                pal.text_secondary,
                lebar_teks,
            );
            j.wrap.max_rows = 2;
            j.wrap.overflow_character = Some('…');
            j
        }
    };
    let g = ui.painter().layout_job(job);
    ui.painter()
        .galley(pos2(x, rect.top() + 33.0), g, pal.text_secondary);
    if m.starred && kata.is_none() {
        crate::icons::bintang(
            ui.painter(),
            pos2(rect.right() - 26.0, rect.bottom() - 16.0),
            13.0,
            pal.text_secondary,
        );
    }
    ui.painter().line_segment(
        [
            pos2(x, rect.bottom() - 0.5),
            pos2(rect.right(), rect.bottom() - 0.5),
        ],
        egui::Stroke::new(1.0, pal.divider),
    );
    resp
}

fn isi_cari(
    ui: &mut egui::Ui,
    pal: &Palette,
    data: &DataInfo,
    kata: &mut String,
    dicari: &str,
    hasil: &[ChatMessage],
) -> Option<AksiPanel> {
    let mut aksi = None;
    egui::Frame::new()
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(pal.isian())
                .corner_radius(20)
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(ikon::CARI.to_string())
                                .font(egui::FontId::new(16.0, theme::ikon_family()))
                                .color(pal.text_secondary),
                        );
                        let id = egui::Id::unique("cari-dalam-chat");
                        let resp = ui.add(
                            egui::TextEdit::singleline(kata)
                                .id(id)
                                .frame(egui::Frame::NONE)
                                .hint_text("Cari…")
                                .desired_width(f32::INFINITY),
                        );
                        if !resp.has_focus() && kata.is_empty() && hasil.is_empty() {
                            resp.request_focus();
                        }
                    });
                });
        });
    if kata.trim() != dicari {
        aksi = Some(AksiPanel::Cari(kata.trim().to_owned()));
    }
    if dicari.is_empty() {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("Cari pesan di chat {}", data.judul))
                    .size(13.5)
                    .color(pal.text_secondary),
            );
        });
        return aksi;
    }
    if hasil.is_empty() {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Tidak ada pesan yang cocok")
                    .size(13.5)
                    .color(pal.text_secondary),
            );
        });
        return aksi;
    }
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.label(
            RichText::new(if hasil.len() >= crate::app::BATAS_HASIL_CARI {
                format!("{}+ pesan ditemukan", hasil.len())
            } else {
                format!("{} pesan ditemukan", hasil.len())
            })
            .size(12.5)
            .color(pal.text_secondary),
        );
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for m in hasil {
                if hasil_pesan(ui, pal, data, m, Some(dicari)).clicked() {
                    aksi = Some(AksiPanel::LompatKe(Box::new(m.clone())));
                }
            }
        });
    aksi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potongan_menampilkan_kata_yang_dicari() {
        let teks = "Selamat pagi semuanya, jangan lupa rapat jam 10 di ruang rapat lantai dua";
        let hasil = potongan_sekitar(teks, "RUANG", 10);
        assert!(hasil.starts_with('…'));
        assert!(hasil.contains("ruang rapat"));
        // Kata di awal: tidak dipotong.
        assert_eq!(potongan_sekitar("rapat pagi", "rapat", 10), "rapat pagi");
        // Tidak ketemu: teks utuh tanpa baris baru.
        assert_eq!(potongan_sekitar("a\nb", "z", 10), "a b");
    }
}
