//! Tampilan halaman Pengaturan (daftar bagian di kiri, isi di kanan).

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Sense, pos2, vec2};

use crate::avatar::AvatarView;
use crate::ikon_fluent as ikon;
use crate::model::format_nomor;
use crate::pengaturan::{KategoriPrivasi, NilaiPrivasi, PengaturanLokal, ProfilSaya, Tema};
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BagianPengaturan {
    #[default]
    Profil,
    Privasi,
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
    BukaFolderData,
    HapusMedia,
    Keluar,
}

const BAGIAN: [(BagianPengaturan, char, &str, &str); 5] = [
    (
        BagianPengaturan::Privasi,
        ikon::KUNCI,
        "Akun & privasi",
        "Terakhir dilihat, foto profil, centang biru",
    ),
    (
        BagianPengaturan::Chat,
        ikon::TEMA,
        "Chat",
        "Tema, unduh otomatis",
    ),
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
                BagianPengaturan::Chat => {
                    judul_panel(ui, pal, "Chat");
                    kartu(ui, pal, |ui| {
                        ui.label(RichText::new("Tema").size(14.5).color(pal.text));
                        for t in [Tema::Sistem, Tema::Terang, Tema::Gelap] {
                            if ui.radio(d.lokal.tema == t, t.label()).clicked() && d.lokal.tema != t {
                                d.lokal.tema = t;
                                aksi = Some(AksiPengaturan::LokalBerubah);
                            }
                        }
                    });
                    ui.add_space(10.0);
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
