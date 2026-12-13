//! Tampilan satu pesan di percakapan (gelembung), bergaya WhatsApp Desktop.

use eframe::egui::epaint::PathShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Pos2, RichText, Sense,
    Stroke, pos2, vec2,
};

use crate::avatar::AvatarView;
use crate::format;
use crate::icons;
use crate::model::{
    ChatKind, ChatMessage, MessageStatus, NameBook, Quote, SENDER_SAYA, TEKS_DIHAPUS_MASUK,
    TEKS_DIHAPUS_SAYA, display_title, sender_label,
};
use crate::richtext::{self, Potongan};
use crate::theme::{self, Palette};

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
        let warna = if p.tautan.is_some() {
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
    if msg.from_me {
        ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
            bubble(ui, pal, names, msg, kind, awal, offset, maks);
        });
    } else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if grup_masuk {
                let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                if awal {
                    view.gambar(ui, rect.center(), 14.0, &msg.sender, false, pal);
                }
            }
            bubble(ui, pal, names, msg, kind, awal, offset, maks);
        });
    }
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
    names: &NameBook,
    msg: &ChatMessage,
    kind: ChatKind,
    awal: bool,
    offset: i32,
    maks_luar: f32,
) {
    const PAD_X: f32 = 9.0;
    const CELAH: f32 = 10.0;
    let grup_masuk = kind == ChatKind::Group && !msg.from_me;
    let warna_isi = if msg.from_me {
        pal.bubble_out
    } else {
        pal.bubble_in
    };
    let maks_dalam = (maks_luar - 2.0 * PAD_X).max(80.0);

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
        let p = richtext::urai(&msg.text);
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
    let lebar_meta = lebar_diedit + galley_jam.size().x + lebar_centang;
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
            &q.text,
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
    let perlu = perlu.min(maks_dalam);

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
                if !sebaris {
                    ui.add_space(tinggi_meta);
                    bawah = ui.min_rect().bottom();
                }
                let kanan = kiri + perlu;
                let painter = ui.painter();
                let y = bawah - tinggi_meta / 2.0 + 1.0;
                let mut x = kanan - lebar_meta;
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
                    &q.text,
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
