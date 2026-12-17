//! Tampilan halaman Pengaturan (daftar bagian di kiri, isi di kanan).

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Sense, pos2, vec2};

use crate::avatar::AvatarView;
use crate::ikon_fluent as ikon;
use crate::model::format_nomor;
use crate::pengaturan::{
    Aksen, GRADIEN, Kaca, KategoriPrivasi, Latar, NilaiPrivasi, PengaturanLokal, ProfilSaya, Tema,
};
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BagianPengaturan {
    #[default]
    Profil,
    Privasi,
    Tampilan,
    Chat,
    Notifikasi,
    Penyimpanan,
    Bantuan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AksiPengaturan {
    Pilih(BagianPengaturan),
    SimpanNama(String),
    SimpanInfo(String),
    GantiFoto,
    HapusFoto,
    Privasi(KategoriPrivasi, NilaiPrivasi),
    /// Pengaturan lokal berubah (simpan ke berkas).
    LokalBerubah,
    /// Pilih gambar wallpaper sendiri.
    PilihGambarLatar,
    BukaFolderData,
    HapusMedia,
    Keluar,
}

const BAGIAN: [(BagianPengaturan, char, &str, &str); 6] = [
    (
        BagianPengaturan::Privasi,
        ikon::KUNCI,
        "Akun & privasi",
        "Terakhir dilihat, foto profil, centang biru",
    ),
    (
        BagianPengaturan::Tampilan,
        ikon::TEMA,
        "Tampilan",
        "Tema, warna, wallpaper, Liquid Glass",
    ),
    (BagianPengaturan::Chat, ikon::CHAT, "Chat", "Unduh otomatis"),
    (
        BagianPengaturan::Notifikasi,
        ikon::LONCENG,
        "Notifikasi",
        "Pesan baru, pratinjau isi",
    ),
    (
        BagianPengaturan::Penyimpanan,
        ikon::PENYIMPANAN,
        "Penyimpanan & data",
        "Lampiran, folder data",
    ),
    (
        BagianPengaturan::Bantuan,
        ikon::BANTUAN,
        "Bantuan",
        "Tentang RustWA, risiko akun",
    ),
];

/// Daftar bagian di panel kiri.
pub fn daftar(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    profil: Option<&ProfilSaya>,
    terpilih: BagianPengaturan,
) -> Option<AksiPengaturan> {
    let mut aksi = None;
    crate::bagian::judul_tab(ui, pal, "Pengaturan");
    // Kartu profil.
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 88.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let isi = rect.shrink2(vec2(8.0, 4.0));
    if terpilih == BagianPengaturan::Profil {
        ui.painter().rect_filled(isi, 10.0, pal.row_selected);
    } else if resp.hovered() {
        ui.painter().rect_filled(isi, 10.0, pal.row_hover);
    }
    let jid = profil.map(|p| p.jid.as_str()).unwrap_or("");
    if !jid.is_empty() {
        view.gambar(
            ui,
            pos2(rect.left() + 48.0, rect.center().y),
            30.0,
            jid,
            false,
            pal,
        );
    }
    let kiri = rect.left() + 92.0;
    let nama = profil.map_or("Profil", |p| {
        if p.nama.is_empty() {
            "Profil"
        } else {
            p.nama.as_str()
        }
    });
    let info = profil
        .and_then(|p| p.info.clone())
        .unwrap_or_else(|| "Klik untuk melihat profil".to_owned());
    let p = ui.painter();
    p.text(
        pos2(kiri, rect.center().y - 11.0),
        egui::Align2::LEFT_CENTER,
        nama,
        theme::font(17.0),
        pal.text,
    );
    let g = crate::app::satu_baris(
        ui,
        &info,
        theme::font(13.5),
        pal.text_secondary,
        rect.right() - kiri - 16.0,
    );
    ui.painter()
        .galley(pos2(kiri, rect.center().y + 3.0), g, pal.text_secondary);
    if resp.clicked() {
        aksi = Some(AksiPengaturan::Pilih(BagianPengaturan::Profil));
    }
    ui.add_space(6.0);
    for (b, kode, judul, ket) in BAGIAN {
        if baris(ui, pal, kode, judul, ket, terpilih == b, pal.text).clicked() {
            aksi = Some(AksiPengaturan::Pilih(b));
        }
    }
    ui.add_space(4.0);
    if baris(
        ui,
        pal,
        ikon::KELUAR,
        "Keluar",
        "Cabut perangkat ini dan hapus data lokal",
        false,
        pal.danger,
    )
    .clicked()
    {
        aksi = Some(AksiPengaturan::Keluar);
    }
    aksi
}

fn baris(
    ui: &mut egui::Ui,
    pal: &Palette,
    kode: char,
    judul: &str,
    ket: &str,
    terpilih: bool,
    warna: Color32,
) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 62.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let isi = rect.shrink2(vec2(8.0, 2.0));
    if terpilih {
        ui.painter().rect_filled(isi, 10.0, pal.row_selected);
    } else if resp.hovered() {
        ui.painter().rect_filled(isi, 10.0, pal.row_hover);
    }
    let p = ui.painter();
    p.text(
        pos2(rect.left() + 40.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        kode,
        egui::FontId::new(22.0, theme::ikon_family()),
        if warna == pal.danger {
            warna
        } else {
            pal.text_secondary
        },
    );
    p.text(
        pos2(rect.left() + 76.0, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        judul,
        theme::font(15.5),
        warna,
    );
    p.text(
        pos2(rect.left() + 76.0, rect.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        ket,
        theme::font(12.5),
        pal.text_secondary,
    );
    resp
}

fn judul_panel(ui: &mut egui::Ui, pal: &Palette, judul: &str) {
    ui.add_space(22.0);
    ui.label(
        RichText::new(judul)
            .font(theme::font_semibold(20.0))
            .color(pal.text),
    );
    ui.add_space(14.0);
}

fn kartu<R>(ui: &mut egui::Ui, pal: &Palette, isi: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal.list_bg)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            isi(ui)
        })
        .inner
}

/// Data yang bisa diubah di panel kanan.
pub struct DataPanel<'a> {
    pub profil: Option<&'a ProfilSaya>,
    pub privasi: &'a [(KategoriPrivasi, NilaiPrivasi)],
    pub lokal: &'a mut PengaturanLokal,
    pub edit_nama: &'a mut String,
    pub edit_info: &'a mut String,
    pub folder_data: Option<&'a std::path::Path>,
    pub ukuran_media: u64,
    pub online: bool,
    /// Mode Liquid Glass bisa dipakai di perangkat ini, atau galatnya.
    pub kaca_tersedia: Result<(), String>,
}

pub fn panel(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    bagian: BagianPengaturan,
    d: DataPanel,
) -> Option<AksiPengaturan> {
    let mut aksi = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(40, 0)).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(640.0));
            match bagian {
                BagianPengaturan::Profil => {
                    judul_panel(ui, pal, "Profil");
                    let Some(profil) = d.profil else {
                        ui.label(RichText::new(if d.online {
                            "Memuat profil…"
                        } else {
                            "Profil dimuat setelah tersambung."
                        })
                        .color(pal.text_secondary));
                        return;
                    };
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(140.0, 140.0), Sense::hover());
                        view.gambar(ui, r.center(), 70.0, &profil.jid, false, pal);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space((ui.available_width() - 230.0).max(0.0) / 2.0);
                            if ui.button(theme::label_ikon(ikon::KAMERA, "Ganti foto", pal.text)).clicked() {
                                aksi = Some(AksiPengaturan::GantiFoto);
                            }
                            if ui.button(theme::label_ikon(ikon::HAPUS, "Hapus foto", pal.text)).clicked() {
                                aksi = Some(AksiPengaturan::HapusFoto);
                            }
                        });
                    });
                    ui.add_space(16.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Nama").size(12.5).color(pal.accent));
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(d.edit_nama).desired_width(ui.available_width() - 90.0).char_limit(25));
                            if ui.add_enabled(!d.edit_nama.trim().is_empty() && *d.edit_nama != profil.nama, egui::Button::new("Simpan")).clicked() {
                                aksi = Some(AksiPengaturan::SimpanNama(d.edit_nama.clone()));
                            }
                        });
                        ui.label(RichText::new("Nama ini terlihat oleh orang yang belum menyimpan nomor Anda.").size(12.0).color(pal.text_secondary));
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Info").size(12.5).color(pal.accent));
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(d.edit_info).desired_width(ui.available_width() - 90.0).char_limit(139));
                            let lama = profil.info.clone().unwrap_or_default();
                            if ui.add_enabled(*d.edit_info != lama, egui::Button::new("Simpan")).clicked() {
                                aksi = Some(AksiPengaturan::SimpanInfo(d.edit_info.clone()));
                            }
                        });
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Nomor telepon").size(12.5).color(pal.accent));
                        ui.label(RichText::new(format_nomor(crate::model::jid_user(&profil.jid))).size(15.0).color(pal.text));
                    });
                }
                BagianPengaturan::Privasi => {
                    judul_panel(ui, pal, "Akun & privasi");
                    if d.privasi.is_empty() {
                        ui.label(RichText::new(if d.online { "Memuat pengaturan privasi…" } else { "Pengaturan privasi dimuat setelah tersambung." }).color(pal.text_secondary));
                    }
                    for (k, v) in d.privasi {
                        kartu(ui, pal, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k.label()).size(14.5).color(pal.text));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    egui::ComboBox::from_id_salt(("privasi", *k as u8))
                                        .selected_text(v.label())
                                        .width(220.0)
                                        .show_ui(ui, |ui| {
                                            for pilihan in k.pilihan() {
                                                if ui.selectable_label(pilihan == v, pilihan.label()).clicked() && pilihan != v {
                                                    aksi = Some(AksiPengaturan::Privasi(*k, *pilihan));
                                                }
                                            }
                                        });
                                });
                            });
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new("Perubahan disimpan di akun WhatsApp Anda dan berlaku juga di ponsel.").size(12.5).color(pal.text_secondary));
                }
                BagianPengaturan::Tampilan => {
                    if let Some(a) = tampilan(ui, pal, d.lokal, &d.kaca_tersedia) {
                        aksi = Some(a);
                    }
                }
                BagianPengaturan::Chat => {
                    judul_panel(ui, pal, "Chat");
                    kartu(ui, pal, |ui| {
                        if ui.checkbox(&mut d.lokal.unduh_otomatis, "Unduh foto dan stiker otomatis").changed() {
                            aksi = Some(AksiPengaturan::LokalBerubah);
                        }
                        ui.label(RichText::new("Bila mati, foto tampil buram sampai diklik.").size(12.0).color(pal.text_secondary));
                    });
                }
                BagianPengaturan::Notifikasi => {
                    judul_panel(ui, pal, "Notifikasi");
                    kartu(ui, pal, |ui| {
                        if ui.checkbox(&mut d.lokal.notifikasi, "Tampilkan notifikasi Windows untuk pesan baru").changed() {
                            aksi = Some(AksiPengaturan::LokalBerubah);
                        }
                        ui.add_enabled_ui(d.lokal.notifikasi, |ui| {
                            if ui.checkbox(&mut d.lokal.pratinjau_notifikasi, "Tampilkan isi pesan di notifikasi").changed() {
                                aksi = Some(AksiPengaturan::LokalBerubah);
                            }
                        });
                        ui.label(RichText::new("Chat yang dibisukan tidak memunculkan notifikasi. Notifikasi tidak muncul saat jendela RustWA sedang aktif.").size(12.0).color(pal.text_secondary));
                    });
                }
                BagianPengaturan::Penyimpanan => {
                    judul_panel(ui, pal, "Penyimpanan & data");
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Lampiran yang sudah diunduh").size(14.5).color(pal.text));
                        ui.label(RichText::new(crate::model::ukuran_berkas(d.ukuran_media)).size(13.0).color(pal.text_secondary));
                        if ui.button("Hapus lampiran yang diunduh").clicked() {
                            aksi = Some(AksiPengaturan::HapusMedia);
                        }
                        ui.label(RichText::new("Pesan tidak terhapus; lampiran diunduh lagi saat dibuka.").size(12.0).color(pal.text_secondary));
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Folder data").size(14.5).color(pal.text));
                        if let Some(dir) = d.folder_data {
                            ui.label(RichText::new(dir.display().to_string()).size(12.5).color(pal.text_secondary));
                        }
                        if ui.button("Buka folder data").clicked() {
                            aksi = Some(AksiPengaturan::BukaFolderData);
                        }
                    });
                }
                BagianPengaturan::Bantuan => {
                    judul_panel(ui, pal, "Bantuan");
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new(format!("RustWA {} (beta)", env!("CARGO_PKG_VERSION"))).font(theme::font_semibold(15.0)).color(pal.text));
                        ui.label(RichText::new("Klien WhatsApp Desktop tidak resmi untuk belajar, ditulis dengan Rust (egui) di atas pustaka whatsapp-rust. Tidak berafiliasi dengan WhatsApp atau Meta.").size(13.0).color(pal.text_secondary));
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Risiko akun").font(theme::font_semibold(15.0)).color(pal.danger));
                        ui.label(RichText::new("Memakai klien tidak resmi bisa melanggar ketentuan WhatsApp dan berisiko akun diblokir sementara atau permanen. Gunakan dengan risiko sendiri.").size(13.0).color(pal.text_secondary));
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Pintasan keyboard").font(theme::font_semibold(15.0)).color(pal.text));
                        for (k, arti) in [
                            ("Ctrl+N", "Chat baru"),
                            ("Ctrl+F", "Cari chat"),
                            ("Ctrl+Shift+F", "Cari di dalam chat"),
                            ("Ctrl+Tab / Ctrl+Shift+Tab", "Chat berikut / sebelumnya"),
                            ("Ctrl+E", "Arsipkan chat"),
                            ("Ctrl+Shift+M", "Bisukan / bunyikan chat"),
                            ("Ctrl+Shift+U", "Tandai belum dibaca"),
                            ("Ctrl+P", "Profil"),
                            ("Ctrl+,", "Pengaturan"),
                            ("Enter / Shift+Enter", "Kirim / baris baru"),
                            ("Esc", "Batal membalas, menutup dialog"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k).monospace().size(12.5).color(pal.accent));
                                ui.label(RichText::new(arti).size(12.5).color(pal.text_secondary));
                            });
                        }
                    });
                    ui.add_space(10.0);
                    kartu(ui, pal, |ui| {
                        ui.hyperlink_to("Kode sumber dan panduan (GitHub)", "https://github.com/LippyyDev/Whatsapp-Rust");
                        ui.label(RichText::new("Ikon: Fluent UI System Icons (Microsoft, MIT).").size(12.0).color(pal.text_secondary));
                    });
                }
            }
        });
    });
    aksi
}

/// Penggeser bernilai pecahan dengan label kiri-kanan; `true` bila nilainya
/// berubah dan pengguna selesai menggeser (saatnya disimpan).
fn penggeser(
    ui: &mut egui::Ui,
    pal: &Palette,
    judul: &str,
    ket: &str,
    nilai: &mut f32,
    rentang: std::ops::RangeInclusive<f32>,
    format: impl Fn(f32) -> String,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(judul).size(14.0).color(pal.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format(*nilai)).size(13.0).color(pal.accent));
        });
    });
    if !ket.is_empty() {
        ui.label(RichText::new(ket).size(12.0).color(pal.text_secondary));
    }
    ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
    let resp = ui.add(egui::Slider::new(nilai, rentang).show_value(false));
    ui.add_space(8.0);
    resp.drag_stopped() || (resp.changed() && !resp.dragged())
}

/// Halaman Tampilan: tema, warna aksen, ukuran, wallpaper, Liquid Glass.
fn tampilan(
    ui: &mut egui::Ui,
    pal: &Palette,
    l: &mut PengaturanLokal,
    kaca_tersedia: &Result<(), String>,
) -> Option<AksiPengaturan> {
    let mut aksi = None;
    let mut ubah = false;
    judul_panel(ui, pal, "Tampilan");

    // Tema.
    kartu(ui, pal, |ui| {
        ui.label(RichText::new("Tema").size(14.5).color(pal.text));
        ui.horizontal(|ui| {
            for t in [Tema::Sistem, Tema::Terang, Tema::Gelap] {
                if ui.radio(l.tema == t, t.label()).clicked() && l.tema != t {
                    l.tema = t;
                    ubah = true;
                }
            }
        });
    });
    ui.add_space(10.0);

    // Warna aksen: lingkaran berwarna, yang terpilih bercincin.
    kartu(ui, pal, |ui| {
        ui.label(RichText::new("Warna aksen").size(14.5).color(pal.text));
        ui.label(
            RichText::new("Tombol, tanda baca, sorotan, dan gelembung pesan keluar.")
                .size(12.0)
                .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for a in Aksen::SEMUA {
                let [r, g, b] = a.rgb();
                let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(a.label());
                let c = rect.center();
                ui.painter()
                    .circle_filled(c, 15.0, Color32::from_rgb(r, g, b));
                if l.aksen == a {
                    ui.painter()
                        .circle_stroke(c, 19.0, egui::Stroke::new(2.5, pal.text));
                    crate::icons::check(ui.painter(), c, 14.0, Color32::WHITE);
                }
                if resp.clicked() && l.aksen != a {
                    l.aksen = a;
                    ubah = true;
                }
            }
        });
    });
    ui.add_space(10.0);

    // Ukuran tampilan.
    kartu(ui, pal, |ui| {
        ui.label(RichText::new("Ukuran tampilan").size(14.5).color(pal.text));
        ui.label(
            RichText::new("Memperbesar atau memperkecil seluruh teks dan tombol.")
                .size(12.0)
                .color(pal.text_secondary),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for n in [80u32, 90, 100, 110, 125, 150] {
                let label = if n == 100 {
                    "100% (bawaan)".to_owned()
                } else {
                    format!("{n}%")
                };
                if ui.selectable_label(l.skala == n, label).clicked() && l.skala != n {
                    l.skala = n;
                    ubah = true;
                }
            }
        });
    });
    ui.add_space(10.0);

    // Wallpaper.
    kartu(ui, pal, |ui| {
        ui.label(RichText::new("Wallpaper").size(14.5).color(pal.text));
        ui.label(
            RichText::new(
                "Latar percakapan. Pada mode Liquid Glass, wallpaper ini yang dibiaskan kaca \
                 (pola dan polos diganti gradien Aurora).",
            )
            .size(12.0)
            .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let mut pilihan: Vec<(Latar, String)> = vec![
                (Latar::Pola, "Pola WhatsApp".into()),
                (Latar::Polos, "Polos".into()),
            ];
            for (i, (nama, _)) in GRADIEN.iter().enumerate() {
                pilihan.push((Latar::Gradien(i as u8), (*nama).to_owned()));
            }
            for (latar, nama) in pilihan {
                if contoh_latar(ui, pal, latar, &nama, l.latar == latar).clicked()
                    && l.latar != latar
                {
                    l.latar = latar;
                    ubah = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .button(theme::label_ikon(
                    ikon::KAMERA_GALERI,
                    "Pilih gambar sendiri…",
                    pal.text,
                ))
                .clicked()
            {
                aksi = Some(AksiPengaturan::PilihGambarLatar);
            }
            if let Some(g) = &l.gambar_latar {
                let nama = g
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if ui
                    .selectable_label(l.latar == Latar::Gambar, format!("Gambar: {nama}"))
                    .clicked()
                    && l.latar != Latar::Gambar
                {
                    l.latar = Latar::Gambar;
                    ubah = true;
                }
            }
        });
    });
    ui.add_space(10.0);

    // Liquid Glass.
    kartu(ui, pal, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Liquid Glass")
                    .font(theme::font_semibold(16.0))
                    .color(pal.text),
            );
            ui.label(RichText::new("beta").size(11.0).color(pal.accent));
        });
        ui.label(
            RichText::new(
                "Panel, header, kotak ketik, dan gelembung chat menjadi kaca cair yang \
                 membiaskan wallpaper, seperti iOS 26. Memakai kartu grafis (wgpu).",
            )
            .size(12.0)
            .color(pal.text_secondary),
        );
        ui.add_space(6.0);
        let tersedia = kaca_tersedia.is_ok();
        if let Err(e) = kaca_tersedia {
            ui.label(
                RichText::new(format!("Tidak tersedia di perangkat ini: {e}"))
                    .size(12.5)
                    .color(pal.danger),
            );
        }
        ui.add_enabled_ui(tersedia, |ui| {
            if ui
                .checkbox(&mut l.kaca.aktif, "Aktifkan Liquid Glass")
                .changed()
            {
                ubah = true;
            }
        });
        if !(tersedia && l.kaca.aktif) {
            return;
        }
        ui.add_space(8.0);
        let k = &mut l.kaca;
        let persen = |x: f32| format!("{:.0}%", x * 100.0);
        ubah |= penggeser(
            ui,
            pal,
            "Transparansi",
            "Kiri: kaca jernih. Kanan: kaca berwarna pekat (teks lebih mudah dibaca).",
            &mut k.transparansi,
            0.0..=1.0,
            persen,
        );
        ubah |= penggeser(
            ui,
            pal,
            "Tingkat cair",
            "Jarak saat kaca yang berdekatan mulai menyatu seperti cairan (0 = tidak menyatu).",
            &mut k.cair,
            0.0..=crate::pengaturan::CAIR_MAKS,
            |x| format!("{x:.0} pt"),
        );
        ubah |= penggeser(
            ui,
            pal,
            "Pembiasan",
            "Lensa di tepi kaca.",
            &mut k.pembiasan,
            0.0..=2.0,
            persen,
        );
        ubah |= penggeser(
            ui,
            pal,
            "Keburaman",
            "Seberapa buram wallpaper di balik kaca.",
            &mut k.buram,
            0.0..=2.0,
            persen,
        );
        ubah |= penggeser(
            ui,
            pal,
            "Dispersi warna",
            "Pelangi tipis di tepi kaca.",
            &mut k.dispersi,
            0.0..=2.0,
            persen,
        );
        ubah |= penggeser(
            ui,
            pal,
            "Kilau tepi",
            "Pantulan cahaya di pinggir kaca.",
            &mut k.kilau,
            0.0..=2.0,
            persen,
        );
        ubah |= ui
            .checkbox(&mut k.gelembung, "Gelembung chat dari kaca")
            .changed();
        ubah |= ui
            .checkbox(&mut k.animasi, "Animasi pegas (tekan, muncul, menyatu)")
            .changed();
        ubah |= ui
            .checkbox(&mut k.kontras, "Kontras tinggi (tepi lebih tegas)")
            .changed();
        ui.add_space(6.0);
        if ui.button("Kembalikan bawaan").clicked() {
            *k = Kaca {
                aktif: true,
                ..Kaca::default()
            };
            ubah = true;
        }
    });
    ui.add_space(24.0);
    if ubah && aksi.is_none() {
        aksi = Some(AksiPengaturan::LokalBerubah);
    }
    aksi
}

/// Contoh kecil wallpaper yang bisa dipilih.
fn contoh_latar(
    ui: &mut egui::Ui,
    pal: &Palette,
    latar: Latar,
    nama: &str,
    terpilih: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(74.0, 74.0), Sense::click());
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(nama);
    let kotak = egui::Rect::from_min_size(rect.min, vec2(74.0, 54.0));
    let p = ui.painter();
    match latar {
        Latar::Gradien(i) => {
            let (_, w) = GRADIEN[usize::from(i).min(GRADIEN.len() - 1)];
            let c = |x: [u8; 3]| Color32::from_rgb(x[0], x[1], x[2]);
            let mut mesh = egui::Mesh::default();
            for (pos, warna) in [
                (kotak.left_top(), c(w[0])),
                (kotak.right_top(), c(w[2])),
                (kotak.right_bottom(), c(w[3])),
                (kotak.left_bottom(), c(w[1])),
            ] {
                mesh.colored_vertex(pos, warna);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(egui::Shape::mesh(mesh));
        }
        Latar::Pola => {
            p.rect_filled(
                kotak,
                8.0,
                if pal.dark {
                    Palette::DARK.chat_bg
                } else {
                    Palette::LIGHT.chat_bg
                },
            );
            theme::paint_doodles(
                &ui.painter_at(kotak),
                kotak,
                if pal.dark {
                    Palette::DARK.doodle
                } else {
                    Palette::LIGHT.doodle
                },
            );
        }
        _ => {
            p.rect_filled(
                kotak,
                8.0,
                if pal.dark {
                    Palette::DARK.chat_bg
                } else {
                    Palette::LIGHT.chat_bg
                },
            );
        }
    }
    let p = ui.painter();
    p.rect_stroke(
        kotak,
        8.0,
        egui::Stroke::new(
            if terpilih { 2.5 } else { 1.0 },
            if terpilih { pal.accent } else { pal.divider },
        ),
        egui::StrokeKind::Inside,
    );
    p.text(
        pos2(kotak.center().x, kotak.bottom() + 10.0),
        egui::Align2::CENTER_CENTER,
        nama,
        theme::font(11.5),
        if terpilih {
            pal.accent
        } else {
            pal.text_secondary
        },
    );
    resp
}
