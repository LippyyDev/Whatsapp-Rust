//! Tampilan (egui), bergaya WhatsApp Desktop. Tipis: semua aturan ada di
//! [`crate::state`] dan [`crate::store`]; di sini hanya menggambar dan
//! meneruskan klik pengguna.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, Layout, Margin, Pos2, RichText, Sense, Vec2, pos2, vec2,
};

use crate::avatar::{self, AvatarSlot, AvatarView};
use crate::backend::Backend;
use crate::bagian::{self, AksiBagian, Tab};
use crate::chatview;
use crate::chatview::AksiPesan;
use crate::diag;
use crate::events::TargetPesan;
use crate::events::{BackendEvent, Command};
use crate::format;
use crate::icons;
use crate::ikon_fluent as ikon;
use crate::layar_pengaturan::{self, AksiPengaturan, BagianPengaturan};
use crate::media::{HasilMedia, KunciMedia, MediaSlot, MediaView};
use crate::model::{AksiChat, Balasan, ChatKind, ChatMessage, ChatSummary, JenisMedia};
use crate::panel_info::{self, AksiPanel, PanelKanan};
use crate::qr::{QrModules, ZONA_TENANG};
use crate::state::{AppState, ChatFilter, Effect, Phase};
use crate::store::{SharedStore, lock_store};
use crate::theme::{self, Palette};

/// Ikon aplikasi (RGBA mentah 128x128), dipakai jendela dan layar penautan.
pub const IKON_RGBA: &[u8] = include_bytes!("../assets/icon-128.rgba");
pub const IKON_UKURAN: u32 = 128;

/// Jumlah pesan terakhir yang dimuat saat membuka chat.
pub const BATAS_PESAN: usize = 500;

/// Paling banyak hasil pencarian di dalam chat.
pub const BATAS_HASIL_CARI: usize = 200;

/// Lama sorotan pesan setelah melompat ke sana.
const LAMA_SOROT: Duration = Duration::from_millis(1600);

/// Fungsi penggambar ikon vektor dari [`crate::icons`].
type GambarIkon = fn(&egui::Painter, Pos2, f32, Color32);

const LEBAR_REL: f32 = 64.0;
const TINGGI_BARIS_CHAT: f32 = 72.0;
pub(crate) const RADIUS_AVATAR: f32 = 24.0;

pub struct RustWaApp {
    state: AppState,
    store: SharedStore,
    backend: Option<Backend>,
    input: String,
    search: String,
    filter: ChatFilter,
    qr: Option<(String, Option<QrModules>)>,
    icon: Option<egui::TextureHandle>,
    confirm_logout: bool,
    jump_to_bottom: bool,
    /// Sejak kapan layar menunggu koneksi/QR (untuk menampilkan petunjuk bila lama).
    wait_started: Option<Instant>,
    data_dir: Option<PathBuf>,
    /// Tema yang terakhir diterapkan ke bilah judul (`true` = gelap).
    tema_bilah_judul: Option<bool>,
    /// Foto profil per JID (menunggu, kosong, atau tekstur siap pakai).
    avatars: HashMap<String, AvatarSlot>,
    /// Lampiran pesan di chat yang terbuka (unduhan dan teksturnya).
    media: HashMap<KunciMedia, MediaSlot>,
    /// Gambar kecil lampiran yang sudah didekode.
    thumbs: RefCell<HashMap<KunciMedia, Option<egui::TextureHandle>>>,
    /// Pesan yang sedang dibalas (kutipan di atas kotak ketik).
    balas: Option<ChatMessage>,
    /// Pesan sendiri yang sedang diedit.
    edit: Option<ChatMessage>,
    /// Mode pilih: ID pesan terpilih di chat terbuka.
    dipilih: Option<HashSet<String>>,
    /// Dialog "Hapus pesan?" yang sedang terbuka.
    dialog_hapus: Option<Vec<ChatMessage>>,
    /// Dialog teruskan yang sedang terbuka.
    dialog_teruskan: Option<DialogTeruskan>,
    /// Tab rel kiri yang dibuka.
    tab: Tab,
    /// Tab yang datanya terakhir dimuat dari penyimpanan.
    bagian_dimuat: Option<Tab>,
    log_panggilan: Vec<crate::model::CatatanPanggilan>,
    /// Pembaruan status tersimpan (disaring 24 jam saat ditampilkan).
    status: Vec<ChatMessage>,
    komunitas: Vec<(String, Vec<String>)>,
    /// ID pembaruan status yang sudah dilihat.
    status_dilihat: HashSet<String>,
    /// Status yang sedang dilihat: (pengirim, indeks).
    status_dibuka: Option<(String, usize)>,
    saluran_dibuka: Option<String>,
    /// Daftar saluran sudah diminta ke backend pada sesi ini.
    saluran_diminta: bool,
    /// Status yang sedang tampil dan sejak kapan (untuk maju otomatis).
    status_mulai: Option<((Option<String>, usize), Instant)>,
    /// Pengaturan lokal (tema, notifikasi, unduh otomatis).
    lokal: crate::pengaturan::PengaturanLokal,
    /// Tema yang terakhir diterapkan ke egui.
    tema_diterapkan: Option<crate::pengaturan::Tema>,
    bagian_pengaturan: BagianPengaturan,
    pengaturan_diminta: bool,
    edit_nama: String,
    edit_info: String,
    /// Profil yang terakhir dipakai mengisi isian nama/info.
    profil_isian: Option<crate::pengaturan::ProfilSaya>,
    ukuran_media: Option<u64>,
    pilih_foto_profil: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
    /// Terakhir kali "sedang mengetik" dikirim: (chat, waktu).
    mengetik_terkirim: Option<(String, Instant)>,
    /// Jumlah chat belum dibaca yang terakhir ditulis di judul jendela.
    judul_belum_dibaca: Option<usize>,
    /// Isian nomor di dialog "Chat baru".
    dialog_chat_baru: Option<String>,
    /// Hasil dialog pilih berkas yang sedang terbuka.
    pilih_berkas: Option<std::sync::mpsc::Receiver<Vec<PathBuf>>>,
    /// Dialog kirim berkas.
    dialog_kirim: Option<DialogKirim>,
    /// Panel di kanan percakapan (info, cari, berbintang, media).
    panel_kanan: Option<PanelKanan>,
    /// Pesan yang harus digulir ke tengah pada frame berikutnya.
    lompat_ke: Option<String>,
    /// Pesan yang sedang disorot dan sejak kapan.
    sorot: Option<(String, Instant)>,
    /// Dialog konfirmasi aksi chat yang sedang terbuka.
    konfirmasi: Option<Konfirmasi>,
    /// Chat yang infonya sudah diminta ke server pada sesi ini.
    info_diminta: HashSet<String>,
    /// Dialog "Buat polling" yang sedang terbuka.
    dialog_polling: Option<DialogPolling>,
    /// Toast yang sedang tampil dan sejak kapan.
    toast: Option<(String, Instant)>,
    /// Penampil lampiran layar penuh yang sedang terbuka.
    penampil: Option<crate::penampil::Penampil>,
    /// Keluaran suara, dibuka saat pertama kali memutar sesuatu.
    suara: Option<crate::pemutar::Suara>,
    /// Pesan suara/audio yang sedang aktif di pemutar gelembung.
    audio: Option<AudioAktif>,
    /// Kecepatan putar pesan suara (1×, 1,5×, 2×), berlaku untuk semua.
    kecepatan_audio: f32,
    /// Hasil dialog "Simpan sebagai…" yang sedang terbuka.
    simpan: Option<std::sync::mpsc::Receiver<Option<Result<PathBuf, String>>>>,
    /// Mode Liquid Glass (liquid-rust lewat wgpu).
    kaca: crate::kaca::Kaca,
    /// Mode kaca aktif pada frame sebelumnya (untuk membersihkan saat dimatikan).
    kaca_tadi: bool,
    /// Skala tampilan dan warna aksen yang terakhir diterapkan.
    zoom_diterapkan: Option<f32>,
    aksen_diterapkan: Option<[u8; 3]>,
    /// Wallpaper percakapan (gradien/gambar) di luar mode kaca.
    latar_chat: LatarChat,
    /// Hasil dialog pilih gambar wallpaper.
    pilih_latar: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
    /// Hasil ekspor chat yang sedang berjalan (dialog simpan berkas).
    ekspor: Option<std::sync::mpsc::Receiver<Option<Result<PathBuf, String>>>>,
    /// Mode tautkan dengan nomor telepon: isian nomornya dan apakah kode
    /// sedang diminta.
    tautan_nomor: Option<(String, bool)>,
}

/// Isi dialog buat polling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogPolling {
    pub chat_id: String,
    pub pertanyaan: String,
    pub pilihan: Vec<String>,
    pub banyak: bool,
}

impl DialogPolling {
    fn baru(chat_id: String) -> Self {
        Self {
            chat_id,
            pertanyaan: String::new(),
            pilihan: vec![String::new(), String::new()],
            banyak: true,
        }
    }

    /// Pilihan yang terisi, tanpa spasi tepi dan tanpa yang kembar.
    pub fn pilihan_sah(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &self.pilihan {
            let p = p.trim();
            if !p.is_empty() && !out.iter().any(|x| x == p) {
                out.push(p.to_owned());
            }
        }
        out
    }

    pub fn bisa_dikirim(&self) -> bool {
        !self.pertanyaan.trim().is_empty() && (2..=12).contains(&self.pilihan_sah().len())
    }
}

/// Wallpaper percakapan yang sudah dibuat (di luar mode kaca).
#[derive(Default)]
struct LatarChat {
    kunci: Option<(crate::pengaturan::Latar, Option<PathBuf>)>,
    rx: Option<std::sync::mpsc::Receiver<Result<crate::kaca::GambarLatar, String>>>,
    tekstur: Option<egui::TextureHandle>,
}

/// Pesan suara/audio yang sedang aktif: suara hasil dekodenya (setelah
/// diunduh) dan gelombangnya.
struct AudioAktif {
    msg: ChatMessage,
    pcm: Option<Arc<crate::pemutar::Pcm>>,
    rx: Option<std::sync::mpsc::Receiver<Result<crate::pemutar::Pcm, String>>>,
    gelombang: Vec<f32>,
    /// Mulai memutar dari posisi ini (0..1) begitu suaranya siap.
    mulai: Option<f32>,
    galat: Option<String>,
}

/// Aksi chat yang perlu dikonfirmasi dulu.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Konfirmasi {
    Kosongkan {
        chat_id: String,
        judul: String,
    },
    Hapus {
        chat_id: String,
        judul: String,
    },
    Blokir {
        jid: String,
        judul: String,
        ya: bool,
    },
    KeluarGrup {
        chat_id: String,
        judul: String,
    },
}

/// Isi dialog kirim berkas.
struct DialogKirim {
    chat_id: String,
    berkas: Vec<PathBuf>,
    keterangan: String,
}

/// Isi dialog teruskan.
struct DialogTeruskan {
    pesan: Vec<ChatMessage>,
    tujuan: Vec<String>,
    cari: String,
}

/// Esc ditekan (menutup dialog).
fn ui_escape(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

impl RustWaApp {
    pub fn new(
        store: SharedStore,
        backend: Option<Backend>,
        startup_error: Option<String>,
    ) -> Self {
        let mut app = Self {
            state: AppState::new(),
            store,
            backend,
            input: String::new(),
            search: String::new(),
            filter: ChatFilter::Semua,
            qr: None,
            icon: None,
            confirm_logout: false,
            jump_to_bottom: false,
            wait_started: None,
            data_dir: None,
            tema_bilah_judul: None,
            avatars: HashMap::new(),
            media: HashMap::new(),
            thumbs: RefCell::new(HashMap::new()),
            balas: None,
            edit: None,
            dipilih: None,
            dialog_hapus: None,
            dialog_teruskan: None,
            tab: Tab::Chat,
            bagian_dimuat: None,
            log_panggilan: Vec::new(),
            status: Vec::new(),
            komunitas: Vec::new(),
            status_dibuka: None,
            status_dilihat: HashSet::new(),
            saluran_dibuka: None,
            saluran_diminta: false,
            status_mulai: None,
            pilih_berkas: None,
            dialog_chat_baru: None,
            judul_belum_dibaca: None,
            mengetik_terkirim: None,
            dialog_kirim: None,
            lokal: Default::default(),
            tema_diterapkan: None,
            bagian_pengaturan: BagianPengaturan::Profil,
            pengaturan_diminta: false,
            edit_nama: String::new(),
            edit_info: String::new(),
            profil_isian: None,
            ukuran_media: None,
            pilih_foto_profil: None,
            panel_kanan: None,
            lompat_ke: None,
            sorot: None,
            konfirmasi: None,
            info_diminta: HashSet::new(),
            dialog_polling: None,
            tautan_nomor: None,
            ekspor: None,
            toast: None,
            penampil: None,
            suara: None,
            audio: None,
            kecepatan_audio: 1.0,
            simpan: None,
            kaca: crate::kaca::Kaca::new(),
            kaca_tadi: false,
            zoom_diterapkan: None,
            aksen_diterapkan: None,
            latar_chat: LatarChat::default(),
            pilih_latar: None,
        };
        app.reload_from_store();
        if let Some(error) = startup_error {
            app.state.apply(BackendEvent::Fatal(error));
        }
        app
    }

    /// Memasang font dan gaya. Panggil sekali saat membuat jendela.
    pub fn setup(ctx: &egui::Context) {
        theme::install(ctx);
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// Menerapkan satu kabar seolah datang dari backend. Dipakai pratinjau dan uji.
    pub fn apply_event(&mut self, event: BackendEvent) {
        let efek = self.state.apply(event);
        self.run_effects(efek);
    }

    /// Membuka chat berdasarkan id-nya bila ada di daftar.
    pub fn open_chat_by_id(&mut self, id: &str) {
        if let Some(chat) = self.state.chats.iter().find(|c| c.id == id).cloned() {
            self.open_chat(&chat);
        }
    }

    pub fn set_confirm_logout(&mut self, tampil: bool) {
        self.confirm_logout = tampil;
    }

    /// Membuka tab rel kiri (dipakai pratinjau dan uji).
    pub fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
    }

    /// Membuka bagian pengaturan tertentu (dipakai pratinjau dan uji).
    pub fn set_bagian_pengaturan(&mut self, b: BagianPengaturan) {
        self.tab = Tab::Pengaturan;
        self.bagian_pengaturan = b;
    }

    /// Membuka penampil status seorang pengirim (dipakai pratinjau dan uji).
    pub fn buka_status(&mut self, pengirim: &str) {
        self.tab = Tab::Status;
        self.status_dibuka = Some((pengirim.to_owned(), 0));
    }

    /// Membuka sebuah saluran (dipakai pratinjau dan uji).
    pub fn buka_saluran(&mut self, jid: &str) {
        self.tab = Tab::Saluran;
        self.saluran_dibuka = Some(jid.to_owned());
    }

    pub fn set_filter(&mut self, filter: ChatFilter) {
        self.filter = filter;
    }

    /// Folder data aplikasi (tempat `rustwa.log`), untuk tombol "Buka folder log".
    pub fn set_data_dir(&mut self, dir: PathBuf) {
        self.lokal = crate::pengaturan::PengaturanLokal::muat(&dir);
        crate::notifikasi::siapkan(&dir);
        self.data_dir = Some(dir);
    }

    /// Menyetel sudah berapa lama layar menunggu. Hanya untuk uji.
    pub fn set_waiting_for(&mut self, lama: Duration) {
        self.wait_started = Instant::now().checked_sub(lama);
    }

    /// Memuat ulang daftar chat, nama, dan pesan chat yang sedang terbuka.
    fn reload_from_store(&mut self) {
        let open_id = self.state.open.as_ref().map(|o| o.id.clone());
        let loaded = {
            let store = lock_store(&self.store);
            (|| {
                let chats = store.load_chats()?;
                let names = store.load_names()?;
                let messages = match &open_id {
                    Some(id) => Some(store.load_messages(id, BATAS_PESAN)?),
                    None => None,
                };
                Ok::<_, crate::store::StoreError>((chats, names, messages))
            })()
        };
        match loaded {
            Ok((chats, names, messages)) => self.state.load_snapshot(chats, names, messages),
            Err(e) => {
                self.state
                    .apply(BackendEvent::Notice(format!("Gagal memuat riwayat: {e}")));
            }
        }
        self.segarkan_panel();
    }

    /// Memuat ulang data panel kanan (media, berbintang, hasil cari) dari
    /// penyimpanan untuk chat yang terbuka.
    fn segarkan_panel(&mut self) {
        let Some(open) = &self.state.open else {
            self.panel_kanan = None;
            return;
        };
        let id = open.id.clone();
        let store = lock_store(&self.store);
        match &mut self.panel_kanan {
            None => {}
            Some(PanelKanan::Info {
                media,
                media_total,
                bintang,
            }) => {
                if let Ok((m, total)) = store.pesan_media(&id, 3) {
                    *media = m;
                    *media_total = total;
                }
                *bintang = store
                    .pesan_berbintang(Some(&id))
                    .map(|b| b.len())
                    .unwrap_or(0);
            }
            Some(PanelKanan::Berbintang(daftar)) => {
                *daftar = store.pesan_berbintang(Some(&id)).unwrap_or_default();
            }
            Some(PanelKanan::Media(daftar)) => {
                *daftar = store.pesan_media(&id, 300).map(|r| r.0).unwrap_or_default();
            }
            Some(PanelKanan::Cari { dicari, hasil, .. }) => {
                *hasil = store
                    .cari_pesan(&id, dicari, BATAS_HASIL_CARI)
                    .unwrap_or_default();
            }
        }
    }

    /// Membuka panel kanan (atau berganti isi) lalu memuat datanya.
    pub fn buka_panel(&mut self, panel: PanelKanan) {
        if self.state.open.is_none() {
            return;
        }
        if matches!(panel, PanelKanan::Info { .. }) {
            self.minta_info_chat(true);
        }
        self.panel_kanan = Some(panel);
        self.segarkan_panel();
    }

    /// Membuka pencarian di chat yang terbuka dengan kata ini (pratinjau dan uji).
    pub fn cari_di_chat(&mut self, kata: &str) {
        self.buka_panel(PanelKanan::cari());
        if let Some(PanelKanan::Cari { kata: k, .. }) = &mut self.panel_kanan {
            *k = kata.to_owned();
        }
        self.jalankan_aksi_panel(AksiPanel::Cari(kata.to_owned()));
    }

    /// Minta info chat yang terbuka ke server (sekali per sesi, kecuali `lagi`).
    fn minta_info_chat(&mut self, lagi: bool) {
        let Some(open) = &self.state.open else {
            return;
        };
        let id = open.id.clone();
        if !self.state.can_send() || (!lagi && self.info_diminta.contains(&id)) {
            return;
        }
        self.info_diminta.insert(id.clone());
        self.command(Command::MuatInfoChat { chat_id: id });
    }

    /// Menggulir percakapan ke sebuah pesan dan menyorotnya. Pesan yang lebih
    /// tua dari yang sedang dimuat ikut dimuat dulu.
    pub fn lompat_ke_pesan(&mut self, msg: &ChatMessage) {
        let Some(open) = &self.state.open else {
            return;
        };
        if open.id != msg.chat_id {
            return;
        }
        if !open.messages.iter().any(|m| m.id == msg.id) {
            let store = lock_store(&self.store);
            let perlu = store.jumlah_sejak(&msg.chat_id, msg.timestamp).unwrap_or(0) + 20;
            if let Ok(pesan) = store.load_messages(&msg.chat_id, perlu.max(BATAS_PESAN))
                && let Some(open) = &mut self.state.open
            {
                open.messages = pesan;
            }
        }
        self.lompat_ke = Some(msg.id.clone());
        self.sorot = Some((msg.id.clone(), Instant::now()));
        self.jump_to_bottom = false;
    }

    fn jalankan_aksi_panel(&mut self, aksi: AksiPanel) {
        let Some(open) = &self.state.open else {
            return;
        };
        let chat_id = open.id.clone();
        let judul = self.state.title_of(&open.id, open.kind);
        match aksi {
            AksiPanel::Tutup => self.panel_kanan = None,
            AksiPanel::KeInfo => self.buka_panel(PanelKanan::Info {
                media: Vec::new(),
                media_total: 0,
                bintang: 0,
            }),
            AksiPanel::KeBerbintang => self.buka_panel(PanelKanan::Berbintang(Vec::new())),
            AksiPanel::KeMedia => self.buka_panel(PanelKanan::Media(Vec::new())),
            AksiPanel::LompatKe(m) => self.lompat_ke_pesan(&m),
            AksiPanel::Bisukan(ya) => self.command(Command::AturChat {
                chat_id,
                aksi: AksiChat::Bisukan(ya.then_some(-1)),
            }),
            AksiPanel::Blokir(ya) => {
                self.konfirmasi = Some(Konfirmasi::Blokir {
                    jid: chat_id,
                    judul,
                    ya,
                })
            }
            AksiPanel::KeluarGrup => {
                self.konfirmasi = Some(Konfirmasi::KeluarGrup { chat_id, judul })
            }
            AksiPanel::Kosongkan => {
                self.konfirmasi = Some(Konfirmasi::Kosongkan { chat_id, judul })
            }
            AksiPanel::Hapus => self.konfirmasi = Some(Konfirmasi::Hapus { chat_id, judul }),
            AksiPanel::ChatPribadi(jid) => self.buka_chat_dengan(&jid),
            AksiPanel::Cari(kata) => {
                let hasil = lock_store(&self.store)
                    .cari_pesan(&chat_id, &kata, BATAS_HASIL_CARI)
                    .unwrap_or_default();
                if let Some(PanelKanan::Cari {
                    dicari, hasil: h, ..
                }) = &mut self.panel_kanan
                {
                    *dicari = kata;
                    *h = hasil;
                }
            }
        }
    }

    /// Dialog konfirmasi kosongkan/hapus chat, blokir, keluar grup.
    fn dialog_konfirmasi_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(k) = self.konfirmasi.clone() else {
            return;
        };
        let (judul, ket, tombol) = match &k {
            Konfirmasi::Kosongkan { judul, .. } => (
                format!("Kosongkan chat {judul}?"),
                "Semua pesan di chat ini akan dihapus dari RustWA dan perangkat Anda yang lain. \
                 Pesan berbintang tetap disimpan."
                    .to_owned(),
                "Kosongkan chat",
            ),
            Konfirmasi::Hapus { judul, .. } => (
                format!("Hapus chat {judul}?"),
                "Chat dan semua pesannya akan dihapus dari RustWA dan perangkat Anda yang lain."
                    .to_owned(),
                "Hapus chat",
            ),
            Konfirmasi::Blokir {
                judul, ya: true, ..
            } => (
                format!("Blokir {judul}?"),
                "Kontak yang diblokir tidak bisa menelepon atau mengirim pesan kepada Anda. \
                 Mereka tidak diberi tahu."
                    .to_owned(),
                "Blokir",
            ),
            Konfirmasi::Blokir {
                judul, ya: false, ..
            } => (
                format!("Buka blokir {judul}?"),
                "Kontak ini akan bisa menelepon dan mengirim pesan kepada Anda lagi.".to_owned(),
                "Buka blokir",
            ),
            Konfirmasi::KeluarGrup { judul, .. } => (
                format!("Keluar dari grup {judul}?"),
                "Anda tidak akan menerima pesan dari grup ini lagi. Riwayat chat tetap tersimpan."
                    .to_owned(),
                "Keluar grup",
            ),
        };
        let mut pilihan: Option<bool> = None;
        egui::Modal::new(egui::Id::unique("dialog-konfirmasi")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(
                RichText::new(judul)
                    .font(theme::font_semibold(17.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(RichText::new(ket).size(14.0).color(pal.text_secondary)).wrap(),
            );
            ui.add_space(18.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let tombol = egui::Button::new(RichText::new(tombol).color(Color32::WHITE))
                    .fill(pal.danger)
                    .corner_radius(18)
                    .min_size(vec2(0.0, 34.0));
                if ui.add(tombol).clicked() {
                    pilihan = Some(true);
                }
                if ui
                    .add(
                        egui::Button::new("Batal")
                            .corner_radius(18)
                            .min_size(vec2(0.0, 34.0)),
                    )
                    .clicked()
                {
                    pilihan = Some(false);
                }
            });
        });
        if ui_escape(ctx) {
            pilihan = Some(false);
        }
        let Some(ya) = pilihan else {
            return;
        };
        self.konfirmasi = None;
        if !ya {
            return;
        }
        match k {
            Konfirmasi::Kosongkan { chat_id, .. } => self.command(Command::KosongkanChat {
                chat_id,
                simpan_bintang: true,
            }),
            Konfirmasi::Hapus { chat_id, .. } => {
                if self.state.open.as_ref().is_some_and(|o| o.id == chat_id) {
                    self.state.open = None;
                    self.panel_kanan = None;
                }
                self.command(Command::HapusChat { chat_id });
            }
            Konfirmasi::Blokir { jid, ya, .. } => self.command(Command::Blokir { jid, ya }),
            Konfirmasi::KeluarGrup { chat_id, .. } => self.command(Command::KeluarGrup { chat_id }),
        }
    }

    fn run_effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::MarkRead(chat_id) => {
                    // Kumpulkan dulu pesan yang baru dibaca untuk tanda "dibaca"
                    // (centang biru) ke pengirimnya, lalu tandai di penyimpanan.
                    let (pesan, ditandai) = {
                        let store = lock_store(&self.store);
                        let pesan = store.belum_dibaca(&chat_id).unwrap_or_default();
                        if let Err(e) = store.mark_read(&chat_id) {
                            log::warn!("gagal menandai dibaca: {e}");
                        }
                        let ditandai = self
                            .state
                            .chats
                            .iter()
                            .any(|c| c.id == chat_id && c.pengaturan.tandai_belum_dibaca);
                        (pesan, ditandai)
                    };
                    if !pesan.is_empty() {
                        self.command(Command::TandaiDibaca {
                            chat_id: chat_id.clone(),
                            pesan,
                        });
                    }
                    if ditandai {
                        if let Some(c) = self.state.chats.iter_mut().find(|c| c.id == chat_id) {
                            c.pengaturan.tandai_belum_dibaca = false;
                        }
                        self.command(Command::AturChat {
                            chat_id,
                            aksi: AksiChat::TandaiDibaca(true),
                        });
                    }
                }
                Effect::Reload => self.reload_from_store(),
            }
        }
    }

    /// Mendekode foto profil dari backend menjadi tekstur. Foto rusak dianggap kosong.
    pub fn terima_foto(&mut self, ctx: &egui::Context, jid: String, bytes: &[u8]) {
        match avatar::dekode_gambar(bytes, 160) {
            Ok(d) => {
                let gambar = egui::ColorImage::from_rgba_unmultiplied([d.lebar, d.tinggi], &d.rgba);
                let tekstur =
                    ctx.load_texture(format!("foto-{jid}"), gambar, egui::TextureOptions::LINEAR);
                self.avatars.insert(jid, AvatarSlot::Tekstur(tekstur));
            }
            Err(e) => {
                log::warn!("foto profil tidak bisa dibaca: {e}");
                self.avatars.insert(jid, AvatarSlot::Kosong);
            }
        }
    }

    /// Menyimpan hasil unduhan lampiran (untuk chat yang masih terbuka).
    pub fn terima_media(
        &mut self,
        ctx: &egui::Context,
        chat_id: String,
        msg_id: String,
        hasil: HasilMedia,
    ) {
        // Lampiran untuk chat yang sudah ditutup dibuang, kecuali status dan saluran.
        if chat_id != crate::model::STATUS_JID
            && !chat_id.starts_with("saluran:")
            && self.state.open.as_ref().is_none_or(|o| o.id != chat_id)
        {
            return;
        }
        let slot = match hasil {
            HasilMedia::Gambar {
                lebar,
                tinggi,
                rgba,
                berkas,
            } => {
                let gambar = egui::ColorImage::from_rgba_unmultiplied([lebar, tinggi], &rgba);
                let tekstur = ctx.load_texture(
                    format!("media-{chat_id}-{msg_id}"),
                    gambar,
                    egui::TextureOptions::LINEAR,
                );
                MediaSlot::Gambar {
                    tekstur,
                    berkas,
                    animasi: None,
                }
            }
            HasilMedia::Animasi {
                lebar,
                tinggi,
                bingkai,
                berkas,
            } => {
                let mut tekstur = Vec::with_capacity(bingkai.len());
                let mut jeda = Vec::with_capacity(bingkai.len());
                for (i, (rgba, j)) in bingkai.iter().enumerate() {
                    let gambar = egui::ColorImage::from_rgba_unmultiplied([lebar, tinggi], rgba);
                    tekstur.push(ctx.load_texture(
                        format!("media-{chat_id}-{msg_id}-{i}"),
                        gambar,
                        egui::TextureOptions::LINEAR,
                    ));
                    jeda.push(*j);
                }
                match tekstur.first().cloned() {
                    Some(pertama) => MediaSlot::Gambar {
                        tekstur: pertama,
                        berkas,
                        animasi: Some(std::sync::Arc::new(crate::media::Animasi {
                            bingkai: tekstur,
                            jeda,
                        })),
                    },
                    None => MediaSlot::Gagal("stiker kosong".into()),
                }
            }
            HasilMedia::Berkas(berkas) => MediaSlot::Berkas(berkas),
            HasilMedia::Gagal(e) => MediaSlot::Gagal(e),
        };
        self.media.insert((chat_id, msg_id), slot);
    }

    /// Mengambil semua kabar yang menunggu dari backend.
    pub fn pump(&mut self, ctx: &egui::Context) {
        // Banyak "muat ulang" dalam satu frame (mis. saat sinkronisasi penuh
        // dari ponsel) cukup dikerjakan sekali di akhir.
        let mut muat_ulang = false;
        // Jumlah notifikasi yang sudah dimunculkan dalam putaran ini.
        let mut notif = 0usize;
        // Batasi kerja per frame agar UI tetap responsif saat banjir kabar.
        for putaran in 0.. {
            if putaran == 2000 {
                ctx.request_repaint();
                break;
            }
            let event = match &self.backend {
                Some(backend) => backend.events.try_recv(),
                None => break,
            };
            match event {
                Ok(BackendEvent::Avatar { jid, bytes }) => self.terima_foto(ctx, jid, &bytes),
                Ok(BackendEvent::AvatarKosong { jid }) => {
                    self.avatars.insert(jid, AvatarSlot::Kosong);
                }
                Ok(BackendEvent::Media {
                    chat_id,
                    msg_id,
                    hasil,
                }) => self.terima_media(ctx, chat_id, msg_id, hasil),
                Ok(event) => {
                    if let BackendEvent::Message { message, kind } = &event {
                        self.mungkin_beri_notifikasi(ctx, message, *kind, &mut notif);
                    }
                    let pesan_keluar = matches!(
                        &event,
                        BackendEvent::Message { message, .. } if message.from_me
                    );
                    let mut efek = self.state.apply(event);
                    if efek.contains(&Effect::Reload) {
                        muat_ulang = true;
                        efek.retain(|e| *e != Effect::Reload);
                    }
                    self.run_effects(efek);
                    if pesan_keluar {
                        self.jump_to_bottom = true;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.backend = None;
                    self.state.apply(BackendEvent::Fatal(
                        "Proses latar belakang berhenti tak terduga. Tutup lalu buka lagi aplikasi."
                            .into(),
                    ));
                    break;
                }
            }
        }
        if muat_ulang {
            self.reload_from_store();
        }
    }

    /// Notifikasi Windows untuk pesan masuk: hanya bila jendela tidak aktif,
    /// chat tidak dibisukan, pesannya baru (bukan sinkronisasi riwayat), dan
    /// paling banyak 3 sekaligus.
    fn mungkin_beri_notifikasi(
        &self,
        ctx: &egui::Context,
        msg: &ChatMessage,
        kind: ChatKind,
        notif: &mut usize,
    ) {
        if !self.lokal.notifikasi
            || msg.from_me
            || msg.chat_id == crate::model::STATUS_JID
            || *notif >= 3
            || format::now_secs() - msg.timestamp > 120
        {
            return;
        }
        let fokus = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if fokus {
            return;
        }
        let sekarang = format::now_secs();
        if self
            .state
            .chats
            .iter()
            .any(|c| c.id == msg.chat_id && c.pengaturan.bisu(sekarang))
        {
            return;
        }
        let (judul, isi) = crate::notifikasi::isi_notifikasi(
            msg,
            kind,
            &self.state.names,
            self.lokal.pratinjau_notifikasi,
        );
        crate::notifikasi::tampilkan(judul, isi);
        *notif += 1;
    }

    /// Mengirim "sedang mengetik" paling sering tiap 4 detik selama kotak ketik
    /// berisi, dan "berhenti" sekali saat kosong lagi.
    fn kabari_mengetik(&mut self) {
        let Some(open) = &self.state.open else {
            return;
        };
        let ada = !self.input.trim().is_empty();
        let sekarang = Instant::now();
        match (&self.mengetik_terkirim, ada) {
            (Some((chat, t)), true)
                if *chat == open.id && sekarang.duration_since(*t) < Duration::from_secs(4) => {}
            (_, true) => {
                self.mengetik_terkirim = Some((open.id.clone(), sekarang));
                self.command(Command::Mengetik {
                    chat_id: open.id.clone(),
                    aktif: true,
                });
            }
            (Some((chat, _)), false) => {
                let chat_id = chat.clone();
                self.mengetik_terkirim = None;
                self.command(Command::Mengetik {
                    chat_id,
                    aktif: false,
                });
            }
            (None, false) => {}
        }
    }

    fn command(&self, command: Command) {
        if let Some(backend) = &self.backend {
            backend.send(command);
        }
    }

    fn open_chat(&mut self, chat: &ChatSummary) {
        let messages = match lock_store(&self.store).load_messages(&chat.id, BATAS_PESAN) {
            Ok(messages) => messages,
            Err(e) => {
                self.state
                    .apply(BackendEvent::Notice(format!("Gagal membuka chat: {e}")));
                return;
            }
        };
        if self.state.open.as_ref().is_none_or(|o| o.id != chat.id) {
            self.balas = None;
            self.dipilih = None;
            self.panel_kanan = None;
            self.sorot = None;
            self.lompat_ke = None;
            if self.edit.take().is_some() {
                self.input.clear();
            }
        }
        // Tekstur lampiran chat lain dilepas supaya memori tidak menumpuk.
        self.media.retain(|(c, _), _| *c == chat.id);
        self.thumbs.get_mut().retain(|(c, _), _| *c == chat.id);
        if chat.kind == ChatKind::Group && !self.state.anggota.contains_key(&chat.id) {
            let anggota = lock_store(&self.store)
                .anggota(&chat.id)
                .unwrap_or_default();
            if !anggota.is_empty() {
                self.state.anggota.insert(chat.id.clone(), anggota);
            }
        }
        let efek = self.state.open_chat(chat.id.clone(), chat.kind, messages);
        self.run_effects(vec![efek]);
        self.jump_to_bottom = true;
        // Anggota grup untuk subjudul header, sekali per sesi.
        if chat.kind == ChatKind::Group {
            self.minta_info_chat(false);
        }
        self.segarkan_panel();
    }

    /// Membuka dialog pilih berkas bawaan sistem di utas terpisah (supaya
    /// jendela tetap digambar); hasilnya diambil di `pump`.
    fn buka_pemilih_berkas(&mut self, media: bool) {
        if self.pilih_berkas.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.pilih_berkas = Some(rx);
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title(if media {
                "Pilih foto atau video"
            } else {
                "Pilih dokumen"
            });
            if media {
                dialog = dialog.add_filter(
                    "Foto & video",
                    &["jpg", "jpeg", "png", "webp", "mp4", "m4v", "3gp"],
                );
            }
            let hasil = dialog.pick_files().unwrap_or_default();
            let _ = tx.send(hasil);
        });
    }

    /// Membuka keluaran suara bila belum; galatnya dilaporkan sekali.
    fn pastikan_suara(&mut self) -> bool {
        if self.suara.is_none() {
            match crate::pemutar::Suara::buka() {
                Ok(s) => self.suara = Some(s),
                Err(e) => {
                    self.state.apply(BackendEvent::Notice(format!(
                        "Suara tidak bisa diputar: {e}"
                    )));
                    return false;
                }
            }
        }
        true
    }

    /// Klik putar/jeda pada pesan suara/audio.
    fn putar_audio(&mut self, msg: ChatMessage) {
        if let Some(a) = &mut self.audio
            && a.msg.id == msg.id
            && a.msg.chat_id == msg.chat_id
        {
            match (&self.suara, &a.pcm) {
                (Some(s), Some(pcm)) => {
                    let mut p = s.kunci();
                    if p.pcm.as_ref().is_some_and(|x| Arc::ptr_eq(x, pcm)) {
                        p.main = !p.main;
                        p.selesai = false;
                        p.kecepatan = self.kecepatan_audio;
                    } else {
                        drop(p);
                        s.putar(pcm.clone(), 0.0);
                        s.kunci().kecepatan = self.kecepatan_audio;
                    }
                    return;
                }
                _ if a.galat.is_none() => return, // masih dimuat
                _ => {}
            }
            // Gagal sebelumnya: coba lagi dari awal.
            let kunci = (msg.chat_id.clone(), msg.id.clone());
            if matches!(self.media.get(&kunci), Some(MediaSlot::Gagal(_))) {
                self.media.remove(&kunci);
            }
        }
        if let Some(s) = &self.suara {
            s.henti();
        }
        self.audio = Some(AudioAktif {
            msg,
            pcm: None,
            rx: None,
            gelombang: Vec::new(),
            mulai: Some(0.0),
            galat: None,
        });
    }

    /// Klik pada gelombang suara: lompat ke posisi itu.
    fn cari_audio(&mut self, msg: ChatMessage, f: f32) {
        let aktif = self
            .audio
            .as_ref()
            .is_some_and(|a| a.msg.id == msg.id && a.msg.chat_id == msg.chat_id);
        if !aktif {
            self.putar_audio(msg);
            if let Some(a) = &mut self.audio {
                a.mulai = Some(f);
            }
            return;
        }
        let Some(a) = &mut self.audio else {
            return;
        };
        match (&self.suara, &a.pcm) {
            (Some(s), Some(pcm)) => {
                let mut p = s.kunci();
                if !p.pcm.as_ref().is_some_and(|x| Arc::ptr_eq(x, pcm)) {
                    drop(p);
                    s.putar(pcm.clone(), f64::from(f) * pcm.durasi());
                    s.kunci().kecepatan = self.kecepatan_audio;
                } else {
                    p.posisi = f64::from(f) * pcm.frame() as f64;
                    p.selesai = false;
                }
            }
            _ => a.mulai = Some(f),
        }
    }

    /// Setiap frame: unduh lalu dekode pesan suara yang aktif, dan mulai
    /// memutarnya begitu siap.
    fn siapkan_audio(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.audio.take() else {
            return;
        };
        let kunci = (a.msg.chat_id.clone(), a.msg.id.clone());
        if a.pcm.is_none() && a.rx.is_none() && a.galat.is_none() {
            match self.media.get(&kunci) {
                Some(MediaSlot::Berkas(path)) => {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let path = path.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::pemutar::dekode_audio(
                            &path,
                            crate::pemutar::MAKS_SAMPEL,
                        ));
                    });
                    a.rx = Some(rx);
                }
                Some(MediaSlot::Gagal(e)) => a.galat = Some(e.clone()),
                Some(MediaSlot::Menunggu) => {}
                _ => {
                    self.media.insert(kunci.clone(), MediaSlot::Menunggu);
                    self.command(Command::UnduhMedia {
                        chat_id: kunci.0.clone(),
                        msg_id: kunci.1.clone(),
                        buka: false,
                    });
                }
            }
        }
        if let Some(rx) = &a.rx {
            match rx.try_recv() {
                Ok(Ok(pcm)) => {
                    a.rx = None;
                    a.gelombang = crate::pemutar::gelombang(&pcm, 64);
                    if pcm.terpotong {
                        self.state.apply(BackendEvent::Kabar(
                            "Audio sangat panjang: hanya bagian awalnya yang diputar".into(),
                        ));
                    }
                    let pcm = Arc::new(pcm);
                    a.pcm = Some(pcm.clone());
                    if let Some(f) = a.mulai.take()
                        && self.pastikan_suara()
                        && let Some(s) = &self.suara
                    {
                        s.putar(pcm.clone(), f64::from(f) * pcm.durasi());
                        s.kunci().kecepatan = self.kecepatan_audio;
                    }
                }
                Ok(Err(e)) => {
                    a.rx = None;
                    a.galat = Some(e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    a.rx = None;
                    a.galat = Some("dekode suara terhenti".into());
                }
            }
        }
        if a.pcm.is_none() && a.galat.is_none() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.audio = Some(a);
    }

    /// Keadaan pemutar pesan suara untuk gelembung.
    fn status_audio(&self) -> Option<crate::media::StatusAudio> {
        let a = self.audio.as_ref()?;
        let (detik, main) = match (&self.suara, &a.pcm) {
            (Some(s), Some(pcm)) => {
                let p = s.kunci();
                if p.pcm.as_ref().is_some_and(|x| Arc::ptr_eq(x, pcm)) {
                    (p.detik(), p.main)
                } else {
                    (0.0, false)
                }
            }
            _ => (0.0, false),
        };
        Some(crate::media::StatusAudio {
            kunci: (a.msg.chat_id.clone(), a.msg.id.clone()),
            detik,
            durasi: a.pcm.as_ref().map_or(0.0, |p| p.durasi()),
            main,
            memuat: a.pcm.is_none() && a.galat.is_none(),
            kecepatan: self.kecepatan_audio,
            gelombang: a.gelombang.clone(),
            galat: a.galat.clone(),
        })
    }

    /// Membuka penampil untuk pesan di chat yang terbuka (pratinjau dan uji).
    pub fn lihat_media_id(&mut self, msg_id: &str) {
        let msg = self
            .state
            .open
            .as_ref()
            .and_then(|o| o.messages.iter().find(|m| m.id == msg_id))
            .cloned();
        if let Some(m) = msg {
            self.lihat_media(m);
        }
    }

    /// Membuka penampil layar penuh untuk foto, video, atau dokumen.
    pub fn lihat_media(&mut self, msg: ChatMessage) {
        let jenis = msg.media.as_deref().map(|m| m.jenis);
        let galeri = matches!(
            jenis,
            Some(JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif)
        );
        // Status tidak punya galeri (tiap pembaruan dibuka sendiri-sendiri).
        let daftar = if galeri && msg.chat_id != crate::model::STATUS_JID {
            let mut d: Vec<ChatMessage> = lock_store(&self.store)
                .pesan_media(&msg.chat_id, 500)
                .map(|r| r.0)
                .unwrap_or_default()
                .into_iter()
                .filter(|m| {
                    m.media.as_deref().is_some_and(|x| {
                        matches!(
                            x.jenis,
                            JenisMedia::Gambar | JenisMedia::Video | JenisMedia::Gif
                        )
                    })
                })
                .collect();
            d.reverse();
            if !d.iter().any(|m| m.id == msg.id) {
                d.push(msg.clone());
            }
            d
        } else {
            Vec::new()
        };
        self.tutup_penampil();
        // Video memakai keluaran suara yang sama dengan pesan suara.
        if matches!(jenis, Some(JenisMedia::Video | JenisMedia::Gif)) {
            if let Some(s) = &self.suara {
                s.henti();
            }
            self.audio = None;
            self.pastikan_suara();
        }
        self.penampil = Some(crate::penampil::Penampil {
            msg,
            isi: crate::penampil::IsiPenampil::Memuat,
            daftar,
        });
        self.siapkan_penampil();
    }

    /// Mengisi penampil begitu berkasnya ada (meminta unduhan bila belum).
    fn siapkan_penampil(&mut self) {
        let Some(mut p) = self.penampil.take() else {
            return;
        };
        if p.isi.memuat() {
            let kunci = (p.msg.chat_id.clone(), p.msg.id.clone());
            match self.media.get(&kunci) {
                Some(MediaSlot::Gambar {
                    tekstur, berkas, ..
                }) => {
                    p.isi = crate::penampil::siapkan(&p.msg, berkas.clone(), Some(tekstur.clone()));
                }
                Some(MediaSlot::Berkas(b)) => {
                    p.isi = crate::penampil::siapkan(&p.msg, b.clone(), None);
                    // Video langsung diputar, seperti WhatsApp Desktop.
                    if let crate::penampil::IsiPenampil::Video(v) = &mut p.isi {
                        v.putar(self.suara.as_ref());
                    }
                }
                Some(MediaSlot::Gagal(e)) => p.isi = crate::penampil::IsiPenampil::Gagal(e.clone()),
                Some(MediaSlot::Menunggu) => {}
                None => {
                    self.media.insert(kunci.clone(), MediaSlot::Menunggu);
                    self.command(Command::UnduhMedia {
                        chat_id: kunci.0,
                        msg_id: kunci.1,
                        buka: false,
                    });
                }
            }
        }
        self.penampil = Some(p);
    }

    fn tutup_penampil(&mut self) {
        if let Some(p) = self.penampil.take()
            && matches!(p.isi, crate::penampil::IsiPenampil::Video(_))
            && let Some(s) = &self.suara
        {
            s.henti();
        }
    }

    /// Berkas lampiran yang sedang ditampilkan penampil.
    fn berkas_penampil(&self) -> Option<PathBuf> {
        let p = self.penampil.as_ref()?;
        match self.media.get(&(p.msg.chat_id.clone(), p.msg.id.clone()))? {
            MediaSlot::Gambar { berkas, .. } | MediaSlot::Berkas(berkas) => Some(berkas.clone()),
            _ => None,
        }
    }

    fn jalankan_aksi_penampil(&mut self, ctx: &egui::Context, aksi: crate::penampil::AksiPenampil) {
        use crate::penampil::AksiPenampil as A;
        match aksi {
            A::Tutup => self.tutup_penampil(),
            A::Ke(m) => self.lihat_media(*m),
            A::BukaLuar => {
                if let Some(b) = self.berkas_penampil() {
                    buka_folder(&b);
                }
            }
            A::Simpan => {
                let (Some(b), Some(p)) = (self.berkas_penampil(), &self.penampil) else {
                    return;
                };
                if self.simpan.is_some() {
                    return;
                }
                let ext = b
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("bin")
                    .to_owned();
                let nama = p
                    .msg
                    .media
                    .as_deref()
                    .and_then(|m| m.nama.clone())
                    .filter(|n| n.contains('.'))
                    .unwrap_or_else(|| format!("RustWA-{}.{ext}", p.msg.id));
                let nama = crate::model::nama_berkas_aman(&nama);
                let (tx, rx) = std::sync::mpsc::channel();
                self.simpan = Some(rx);
                std::thread::spawn(move || {
                    let hasil = rfd::FileDialog::new()
                        .set_title("Simpan sebagai")
                        .set_file_name(&nama)
                        .save_file()
                        .map(|tujuan| {
                            std::fs::copy(&b, &tujuan)
                                .map(|_| tujuan)
                                .map_err(|e| e.to_string())
                        });
                    let _ = tx.send(hasil);
                });
            }
            A::LihatDiChat => {
                if let Some(p) = &self.penampil {
                    let m = p.msg.clone();
                    self.tutup_penampil();
                    self.lompat_ke_pesan(&m);
                }
            }
            A::Teruskan => {
                if let Some(p) = &self.penampil {
                    let m = p.msg.clone();
                    self.tutup_penampil();
                    self.jalankan_aksi_pesan(ctx, AksiPesan::Teruskan(vec![m]));
                }
            }
            A::CobaLagi => {
                if let Some(p) = &mut self.penampil {
                    let kunci = (p.msg.chat_id.clone(), p.msg.id.clone());
                    self.media.remove(&kunci);
                    p.isi = crate::penampil::IsiPenampil::Memuat;
                }
                self.siapkan_penampil();
            }
        }
    }

    /// Format layar egui-wgpu; tanpa ini mode Liquid Glass tidak tersedia.
    pub fn set_format_layar(&mut self, format: eframe::egui_wgpu::wgpu::TextureFormat) {
        self.kaca.set_format_layar(format);
    }

    /// Mengubah pengaturan lokal (pratinjau dan uji); tidak disimpan ke disk.
    pub fn atur_lokal(&mut self, ubah: impl FnOnce(&mut crate::pengaturan::PengaturanLokal)) {
        ubah(&mut self.lokal);
    }

    /// Mode Liquid Glass sedang dipakai: diaktifkan, GPU mendukung, dan
    /// sudah tertaut (layar penautan tetap biasa).
    fn kaca_aktif(&self) -> bool {
        self.lokal.kaca.aktif && self.kaca.tersedia() && self.state.paired
    }

    /// Menerapkan skala tampilan dan warna aksen bila berubah.
    fn terapkan_tampilan(&mut self, ctx: &egui::Context) {
        let zoom = self.lokal.zoom();
        if self.zoom_diterapkan != Some(zoom) {
            self.zoom_diterapkan = Some(zoom);
            ctx.set_zoom_factor(zoom);
        }
        let aksen = self.lokal.aksen.rgb();
        if self.aksen_diterapkan != Some(aksen) {
            self.aksen_diterapkan = Some(aksen);
            theme::set_aksen(aksen);
            theme::terapkan_gaya(ctx);
            // Bilah judul Windows mengikuti palet baru.
            self.tema_bilah_judul = None;
        }
    }

    /// Latar percakapan di luar mode kaca: pola WhatsApp, polos, gradien,
    /// atau gambar sendiri (menutupi area, di tengah).
    fn gambar_latar_chat(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        use crate::pengaturan::Latar;
        let area = ui.max_rect();
        let latar = self.lokal.latar;
        match latar {
            Latar::Pola => {
                theme::paint_doodles(&ui.painter_at(area), area, pal.doodle);
                return;
            }
            Latar::Polos => return,
            Latar::Gradien(_) | Latar::Gambar => {}
        }
        let kunci = (latar, self.lokal.gambar_latar.clone());
        let lc = &mut self.latar_chat;
        if lc.kunci.as_ref() != Some(&kunci) {
            lc.kunci = Some(kunci.clone());
            let (tx, rx) = std::sync::mpsc::channel();
            lc.rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(crate::kaca::buat_latar(kunci.0, kunci.1.as_deref()));
            });
        }
        if let Some(rx) = &lc.rx {
            match rx.try_recv() {
                Ok(Ok(g)) => {
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [g.lebar as usize, g.tinggi as usize],
                        &g.rgba,
                    );
                    lc.tekstur = Some(ui.ctx().load_texture(
                        "latar-chat",
                        img,
                        egui::TextureOptions::LINEAR,
                    ));
                    lc.rx = None;
                }
                Ok(Err(e)) => {
                    log::warn!("wallpaper gagal dibuat: {e}");
                    lc.tekstur = None;
                    lc.rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(50));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => lc.rx = None,
            }
        }
        match &lc.tekstur {
            Some(t) => {
                let u = t.resolution_vec2().max(vec2(1.0, 1.0));
                let s = (area.width() / u.x).max(area.height() / u.y);
                let uv = egui::Rect::from_center_size(
                    pos2(0.5, 0.5),
                    vec2(area.width() / (u.x * s), area.height() / (u.y * s)),
                );
                ui.painter_at(area).image(t.id(), area, uv, Color32::WHITE);
            }
            None => theme::paint_doodles(&ui.painter_at(area), area, pal.doodle),
        }
    }

    /// Toast di bawah tengah jendela, seperti WhatsApp Desktop; hilang
    /// sendiri setelah beberapa detik.
    fn gambar_toast(&mut self, ctx: &egui::Context) {
        if let Some(k) = self.state.kabar.take() {
            self.toast = Some((k, Instant::now()));
        }
        let Some((teks, sejak)) = &self.toast else {
            return;
        };
        const LAMA: f32 = 4.0;
        let umur = sejak.elapsed().as_secs_f32();
        if umur > LAMA {
            self.toast = None;
            return;
        }
        // Memudar di setengah detik terakhir.
        let alfa = ((LAMA - umur) / 0.5).clamp(0.0, 1.0);
        let pal = Palette::of(ctx.global_style().visuals.dark_mode);
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -86.0))
            .interactable(false)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                ui.set_opacity(alfa);
                egui::Frame::new()
                    .fill(if pal.dark {
                        Color32::from_rgb(233, 237, 239)
                    } else {
                        Color32::from_rgb(32, 44, 51)
                    })
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(18, 12))
                    .shadow(egui::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    })
                    .show(ui, |ui| {
                        ui.label(RichText::new(teks.as_str()).size(14.0).color(if pal.dark {
                            Color32::from_rgb(17, 27, 33)
                        } else {
                            Color32::WHITE
                        }));
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    /// Ekspor seluruh pesan chat yang terbuka ke berkas teks pilihan pengguna.
    fn ekspor_chat(&mut self) {
        let Some(open) = &self.state.open else {
            return;
        };
        if self.ekspor.is_some() {
            return;
        }
        let judul = self.state.title_of(&open.id, open.kind);
        let pesan = match lock_store(&self.store).load_messages(&open.id, 1_000_000) {
            Ok(p) => p,
            Err(e) => {
                self.state
                    .apply(BackendEvent::Notice(format!("Chat gagal diekspor: {e}")));
                return;
            }
        };
        let isi = crate::model::teks_ekspor(
            &judul,
            &pesan,
            open.kind,
            &self.state.names,
            format::local_offset_secs(),
        );
        let nama = format!(
            "Chat WhatsApp dengan {}.txt",
            crate::model::nama_berkas_aman(&judul)
        );
        let (tx, rx) = std::sync::mpsc::channel();
        self.ekspor = Some(rx);
        std::thread::spawn(move || {
            let tujuan = rfd::FileDialog::new()
                .set_title("Ekspor chat")
                .set_file_name(&nama)
                .add_filter("Teks", &["txt"])
                .save_file();
            let hasil = tujuan.map(|path| {
                // BOM UTF-8 supaya Notepad lama membaca emoji dan huruf dengan benar.
                let mut data = vec![0xEF, 0xBB, 0xBF];
                data.extend_from_slice(isi.replace('\n', "\r\n").as_bytes());
                std::fs::write(&path, data)
                    .map(|()| path)
                    .map_err(|e| e.to_string())
            });
            let _ = tx.send(hasil);
        });
    }

    /// Menampung berkas yang dipilih atau diseret ke jendela.
    fn siapkan_kirim(&mut self, berkas: Vec<PathBuf>) {
        let Some(open) = &self.state.open else {
            return;
        };
        let berkas: Vec<PathBuf> = berkas.into_iter().filter(|p| p.is_file()).collect();
        if berkas.is_empty() {
            return;
        }
        let keterangan = std::mem::take(&mut self.input);
        self.dialog_kirim = Some(DialogKirim {
            chat_id: open.id.clone(),
            berkas,
            keterangan,
        });
    }

    /// Pintasan keyboard seperti WhatsApp Desktop.
    fn pintasan(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut as P, Modifiers as M};
        let tekan = |m: M, k: Key| ctx.input_mut(|i| i.consume_shortcut(&P::new(m, k)));
        let shift = M::COMMAND | M::SHIFT;
        if tekan(M::COMMAND, Key::N) {
            self.dialog_chat_baru = Some(String::new());
        }
        // Ctrl+Shift+F dulu: Ctrl+F juga cocok bila Shift ikut ditekan.
        if tekan(shift, Key::F) {
            if self.state.open.is_some() {
                self.tab = Tab::Chat;
                self.buka_panel(PanelKanan::cari());
            }
        } else if tekan(M::COMMAND, Key::F) {
            self.tab = Tab::Chat;
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("kotak", "cari"))));
        }
        if tekan(M::COMMAND, Key::P) {
            self.tab = Tab::Pengaturan;
            self.bagian_pengaturan = BagianPengaturan::Profil;
        }
        if tekan(M::COMMAND, Key::Comma) {
            self.tab = Tab::Pengaturan;
            self.bagian_pengaturan = BagianPengaturan::Privasi;
        }
        // Chat berikut/sebelumnya di daftar yang tampil.
        let maju = tekan(M::COMMAND, Key::Tab);
        let mundur = tekan(shift, Key::Tab);
        if maju || mundur {
            let daftar: Vec<String> = self
                .state
                .filtered_chats(&self.search, self.filter)
                .into_iter()
                .map(|c| c.id.clone())
                .collect();
            if !daftar.is_empty() {
                let i = self
                    .state
                    .open
                    .as_ref()
                    .and_then(|o| daftar.iter().position(|c| *c == o.id));
                let j = match (i, maju) {
                    (Some(i), true) => (i + 1) % daftar.len(),
                    (Some(i), false) => (i + daftar.len() - 1) % daftar.len(),
                    (None, _) => 0,
                };
                self.tab = Tab::Chat;
                self.open_chat_by_id(&daftar[j]);
            }
        }
        // Aksi untuk chat yang terbuka.
        let Some(open) = self.state.open.as_ref().map(|o| o.id.clone()) else {
            return;
        };
        let pengaturan = self
            .state
            .chats
            .iter()
            .find(|c| c.id == open)
            .map(|c| c.pengaturan)
            .unwrap_or_default();
        let aksi = if tekan(M::COMMAND, Key::E) {
            Some(AksiChat::Arsipkan(!pengaturan.diarsipkan))
        } else if tekan(shift, Key::M) {
            Some(AksiChat::Bisukan(if pengaturan.bisu(format::now_secs()) {
                None
            } else {
                Some(-1)
            }))
        } else if tekan(shift, Key::U) {
            Some(AksiChat::TandaiDibaca(false))
        } else {
            None
        };
        if let Some(aksi) = aksi {
            self.command(Command::AturChat {
                chat_id: open,
                aksi,
            });
        }
    }

    /// Dialog "Chat baru": ketik nomor telepon (08…, 62…, atau +62 …).
    fn dialog_chat_baru_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(mut nomor) = self.dialog_chat_baru.take() else {
            return;
        };
        let mut selesai: Option<bool> = None;
        let jid = crate::model::jid_dari_nomor(&nomor);
        egui::Modal::new(egui::Id::unique(("dialog", "chat-baru"))).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(
                RichText::new("Chat baru")
                    .font(theme::font_semibold(17.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut nomor)
                    .hint_text("Nomor telepon, mis. 0812 3456 7890")
                    .desired_width(f32::INFINITY),
            );
            resp.request_focus();
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && jid.is_some() {
                selesai = Some(true);
            }
            ui.add_space(4.0);
            let ket = match &jid {
                Some(j) => format!(
                    "Buka chat dengan {}",
                    crate::model::format_nomor(crate::model::jid_user(j))
                ),
                None => "Nomor Indonesia boleh diawali 0; nomor negara lain diawali kode negara."
                    .to_owned(),
            };
            ui.label(RichText::new(ket).size(12.5).color(pal.text_secondary));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Batal").clicked() {
                    selesai = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if jid.is_some() && primary_button(ui, pal, "Buka chat").clicked() {
                        selesai = Some(true);
                    }
                });
            });
        });
        if ui_escape(ctx) {
            selesai = Some(false);
        }
        match selesai {
            None => self.dialog_chat_baru = Some(nomor),
            Some(false) => {}
            Some(true) => {
                if let Some(j) = jid {
                    self.tab = Tab::Chat;
                    self.buka_chat_dengan(&j);
                }
            }
        }
    }

    /// Membuka dialog buat polling untuk chat yang terbuka (pratinjau dan uji).
    pub fn buka_dialog_polling(&mut self, isi: Option<DialogPolling>) {
        if let Some(open) = &self.state.open {
            self.dialog_polling = Some(isi.unwrap_or_else(|| DialogPolling::baru(open.id.clone())));
        }
    }

    /// Dialog "Buat polling": pertanyaan, 2–12 pilihan, boleh banyak jawaban.
    fn dialog_polling_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(mut d) = self.dialog_polling.take() else {
            return;
        };
        let mut selesai: Option<bool> = None;
        egui::Modal::new(egui::Id::unique(("dialog", "polling"))).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(ikon::POLLING.to_string())
                        .font(egui::FontId::new(20.0, theme::ikon_family()))
                        .color(pal.accent),
                );
                ui.label(
                    RichText::new("Buat polling")
                        .font(theme::font_semibold(17.0))
                        .color(pal.text),
                );
            });
            ui.add_space(12.0);
            ui.label(
                RichText::new("Pertanyaan")
                    .size(13.0)
                    .color(pal.text_secondary),
            );
            ui.add_space(4.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut d.pertanyaan)
                    .hint_text("Ajukan pertanyaan")
                    .char_limit(255)
                    .desired_width(f32::INFINITY),
            );
            if d.pertanyaan.is_empty() && !ui.ctx().memory(|m| m.focused().is_some()) {
                resp.request_focus();
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new("Pilihan")
                    .size(13.0)
                    .color(pal.text_secondary),
            );
            ui.add_space(4.0);
            let mut hapus = None;
            let n = d.pilihan.len();
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for (i, p) in d.pilihan.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(p)
                                    .hint_text("+ Tambah pilihan")
                                    .char_limit(100)
                                    .desired_width(ui.available_width() - 34.0),
                            );
                            let kosong_terakhir = i + 1 == n && p.trim().is_empty();
                            if n > 2
                                && !kosong_terakhir
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(ikon::TUTUP.to_string()).font(
                                                egui::FontId::new(14.0, theme::ikon_family()),
                                            ),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Hapus pilihan")
                                    .clicked()
                            {
                                hapus = Some(i);
                            }
                        });
                    }
                });
            if let Some(i) = hapus {
                d.pilihan.remove(i);
            }
            // Seperti WhatsApp: kotak kosong baru muncul saat yang terakhir diisi.
            if d.pilihan.len() < 12 && d.pilihan.last().is_some_and(|p| !p.trim().is_empty()) {
                d.pilihan.push(String::new());
            }
            ui.add_space(10.0);
            ui.checkbox(&mut d.banyak, "Izinkan beberapa jawaban");
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.button("Batal").clicked() {
                    selesai = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let bisa = d.bisa_dikirim() && self.state.can_send();
                    let tombol = ui.add_enabled_ui(bisa, |ui| primary_button(ui, pal, "Kirim"));
                    if tombol.inner.clicked() {
                        selesai = Some(true);
                    }
                    if !bisa {
                        ui.label(
                            RichText::new(if self.state.can_send() {
                                "Isi pertanyaan dan minimal 2 pilihan"
                            } else {
                                "Belum tersambung"
                            })
                            .size(12.0)
                            .color(pal.text_secondary),
                        );
                    }
                });
            });
        });
        if ui_escape(ctx) {
            selesai = Some(false);
        }
        match selesai {
            None => self.dialog_polling = Some(d),
            Some(false) => {}
            Some(true) => {
                let pilihan = d.pilihan_sah();
                self.command(Command::BuatPolling {
                    chat_id: d.chat_id,
                    pertanyaan: d.pertanyaan.trim().to_owned(),
                    pilihan,
                    banyak: d.banyak,
                });
            }
        }
    }

    /// Dialog sebelum mengirim berkas: daftar berkas dan keterangan.
    fn dialog_kirim_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(mut dialog) = self.dialog_kirim.take() else {
            return;
        };
        let mut selesai: Option<bool> = None;
        let judul = self.state.title_of(
            &dialog.chat_id,
            ChatKind::from_jid(&dialog.chat_id).unwrap_or(ChatKind::Direct),
        );
        egui::Modal::new(egui::Id::unique(("dialog", "kirim"))).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                RichText::new(format!("Kirim ke {judul}"))
                    .font(theme::font_semibold(17.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    let mut hapus = None;
                    for (i, p) in dialog.berkas.iter().enumerate() {
                        let nama = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let (jenis, _) = crate::media::jenis_berkas(&nama);
                        let ukuran = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(jenis.ikon())
                                    .family(theme::emoji_family())
                                    .size(20.0),
                            );
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(&nama).color(pal.text))
                                        .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        jenis.label(),
                                        crate::model::ukuran_berkas(ukuran)
                                    ))
                                    .size(12.0)
                                    .color(pal.text_secondary),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, pal, 28.0, |pt, c| {
                                    icons::tutup(pt, c, 16.0, pal.text_secondary)
                                })
                                .on_hover_text("Hapus dari daftar")
                                .clicked()
                                {
                                    hapus = Some(i);
                                }
                            });
                        });
                    }
                    if let Some(i) = hapus {
                        dialog.berkas.remove(i);
                    }
                });
            ui.add_space(8.0);
            let resp = ui.add(
                egui::TextEdit::singleline(&mut dialog.keterangan)
                    .hint_text("Tambahkan keterangan…")
                    .desired_width(f32::INFINITY),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                selesai = Some(true);
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Batal").clicked() {
                    selesai = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = format!("Kirim ({})", dialog.berkas.len());
                    if !dialog.berkas.is_empty() && primary_button(ui, pal, &label).clicked() {
                        selesai = Some(true);
                    }
                });
            });
        });
        if ui_escape(ctx) {
            selesai = Some(false);
        }
        match selesai {
            None => self.dialog_kirim = Some(dialog),
            Some(false) => {
                if self.input.is_empty() {
                    self.input = dialog.keterangan;
                }
            }
            Some(true) => {
                if !self.state.can_send() {
                    self.state.apply(BackendEvent::Notice(
                        "Belum tersambung; berkas belum bisa dikirim.".into(),
                    ));
                    self.dialog_kirim = Some(dialog);
                    return;
                }
                let mut balasan = self.balas.take().map(|m| Balasan {
                    text: m.preview(),
                    msg_id: m.id,
                    sender: m.sender,
                });
                for (i, path) in dialog.berkas.into_iter().enumerate() {
                    self.command(Command::KirimBerkas {
                        chat_id: dialog.chat_id.clone(),
                        path,
                        keterangan: if i == 0 {
                            dialog.keterangan.clone()
                        } else {
                            String::new()
                        },
                        balasan: balasan.take(),
                    });
                }
                self.jump_to_bottom = true;
            }
        }
    }

    /// Menjalankan pilihan dari menu sebuah pesan.
    pub fn jalankan_aksi_pesan(&mut self, ctx: &egui::Context, aksi: AksiPesan) {
        match aksi {
            AksiPesan::Lihat(m) => self.lihat_media(m),
            AksiPesan::PutarAudio(m) => self.putar_audio(m),
            AksiPesan::CariAudio(m, f) => self.cari_audio(m, f),
            AksiPesan::KecepatanAudio => {
                self.kecepatan_audio = match self.kecepatan_audio {
                    k if k < 1.25 => 1.5,
                    k if k < 1.75 => 2.0,
                    _ => 1.0,
                };
                if let Some(s) = &self.suara {
                    s.kunci().kecepatan = self.kecepatan_audio;
                }
            }
            AksiPesan::PilihPolling(m, pilihan) => {
                // Tampilkan pilihan sendiri langsung; server menyusul.
                if let Some(open) = &mut self.state.open
                    && let Some(x) = open.messages.iter_mut().find(|x| x.id == m.id)
                {
                    x.suara.retain(|(v, _)| v != crate::model::SENDER_SAYA);
                    x.suara
                        .push((crate::model::SENDER_SAYA.to_owned(), pilihan.clone()));
                }
                self.command(Command::PilihPolling {
                    target: TargetPesan::dari(&m),
                    pilihan,
                });
            }
            AksiPesan::Balas(m) => {
                self.edit = None;
                self.balas = Some(m);
                ctx.memory_mut(|mem| mem.request_focus(id_kotak_pesan()));
            }
            AksiPesan::BalasPribadi(m) => {
                self.buka_chat_dengan(&m.sender.clone());
                self.edit = None;
                self.balas = Some(m);
                ctx.memory_mut(|mem| mem.request_focus(id_kotak_pesan()));
            }
            AksiPesan::KirimPesanKe(jid) => {
                self.buka_chat_dengan(&jid);
                ctx.memory_mut(|mem| mem.request_focus(id_kotak_pesan()));
            }
            AksiPesan::Salin(teks) => ctx.copy_text(teks),
            AksiPesan::Edit(m) => {
                self.balas = None;
                self.input = m.text.clone();
                self.edit = Some(m);
                ctx.memory_mut(|mem| mem.request_focus(id_kotak_pesan()));
            }
            AksiPesan::Reaksi(m, emoji) => self.command(Command::Reaksi {
                target: TargetPesan::dari(&m),
                emoji,
            }),
            AksiPesan::Teruskan(pesan) => {
                self.dialog_teruskan = Some(DialogTeruskan {
                    pesan,
                    tujuan: Vec::new(),
                    cari: String::new(),
                });
            }
            AksiPesan::Bintangi(pesan, ya) => {
                for m in pesan.iter().filter(|m| m.starred != ya && !m.deleted) {
                    self.command(Command::Bintangi {
                        target: TargetPesan::dari(m),
                        ya,
                    });
                }
                self.dipilih = None;
            }
            AksiPesan::Pilih(m) => {
                self.dipilih = Some(std::iter::once(m.id).collect());
            }
            AksiPesan::TogglePilih(m) => {
                if let Some(dipilih) = &mut self.dipilih
                    && !dipilih.remove(&m.id)
                {
                    dipilih.insert(m.id);
                }
            }
            AksiPesan::Hapus(pesan) => self.dialog_hapus = Some(pesan),
            AksiPesan::HapusUntukSaya(m) => self.command(Command::HapusPesan {
                target: TargetPesan::dari(&m),
                untuk_semua: false,
                ts: m.timestamp,
            }),
            AksiPesan::HapusUntukSemua(m) => self.command(Command::HapusPesan {
                target: TargetPesan::dari(&m),
                untuk_semua: true,
                ts: m.timestamp,
            }),
        }
    }

    /// Membuka (atau membuat) chat pribadi dengan sebuah JID. LID yang
    /// nomornya diketahui dibuka sebagai chat nomor telepon.
    fn buka_chat_dengan(&mut self, jid: &str) {
        let id = self.state.names.nomor_jid(jid).unwrap_or(jid).to_owned();
        if !self.state.chats.iter().any(|c| c.id == id) {
            let kind = ChatKind::from_jid(&id).unwrap_or(ChatKind::Direct);
            if let Err(e) = lock_store(&self.store).ensure_chat(&id, kind) {
                self.state
                    .apply(BackendEvent::Notice(format!("Chat tidak bisa dibuat: {e}")));
                return;
            }
            self.reload_from_store();
        }
        self.state.lihat_arsip = false;
        self.open_chat_by_id(&id);
    }

    /// Pesan-pesan yang sedang dipilih (mode pilih), urut seperti di chat.
    fn pesan_terpilih(&self) -> Vec<ChatMessage> {
        match (&self.dipilih, &self.state.open) {
            (Some(ids), Some(open)) => open
                .messages
                .iter()
                .filter(|m| ids.contains(&m.id))
                .cloned()
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Bilah bawah saat mode pilih: jumlah terpilih dan aksinya.
    fn bilah_pilih(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let terpilih = self.pesan_terpilih();
        let mut aksi = None;
        let mut batal = ui.input(|i| i.key_pressed(egui::Key::Escape));
        ui.horizontal(|ui| {
            ui.set_min_height(44.0);
            if icon_button(ui, pal, 40.0, |p, c| {
                icons::tutup(p, c, 22.0, pal.text_secondary)
            })
            .on_hover_text("Batal (Esc)")
            .clicked()
            {
                batal = true;
            }
            ui.label(
                RichText::new(format!("{} dipilih", terpilih.len()))
                    .size(15.0)
                    .color(pal.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ada = !terpilih.is_empty();
                let tombol = |ui: &mut egui::Ui, kode: char, tip: &str| {
                    ui.add_enabled(
                        ada,
                        egui::Button::new(
                            RichText::new(kode.to_string())
                                .family(theme::ikon_family())
                                .size(22.0)
                                .color(pal.text_secondary),
                        )
                        .frame(false)
                        .min_size(vec2(40.0, 40.0)),
                    )
                    .on_hover_text(tip)
                    .clicked()
                };
                if tombol(ui, ikon::HAPUS, "Hapus") {
                    aksi = Some(AksiPesan::Hapus(terpilih.clone()));
                }
                if tombol(ui, ikon::TERUSKAN, "Teruskan") {
                    aksi = Some(AksiPesan::Teruskan(terpilih.clone()));
                }
                let semua_bintang = terpilih.iter().all(|m| m.starred);
                if tombol(
                    ui,
                    ikon::BINTANG,
                    if semua_bintang {
                        "Hapus bintang"
                    } else {
                        "Bintangi"
                    },
                ) {
                    aksi = Some(AksiPesan::Bintangi(terpilih.clone(), !semua_bintang));
                }
                if tombol(ui, ikon::SALIN, "Salin") {
                    let teks: Vec<&str> = terpilih
                        .iter()
                        .filter(|m| !m.deleted && !m.text.is_empty())
                        .map(|m| m.text.as_str())
                        .collect();
                    aksi = Some(AksiPesan::Salin(teks.join("\n")));
                }
            });
        });
        if batal {
            self.dipilih = None;
        }
        if let Some(a) = aksi {
            if matches!(a, AksiPesan::Salin(_)) {
                self.dipilih = None;
            }
            self.jalankan_aksi_pesan(ui.ctx(), a);
        }
    }

    /// Dialog "Hapus pesan?" seperti WhatsApp.
    fn dialog_hapus_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(pesan) = self.dialog_hapus.clone() else {
            return;
        };
        let untuk_semua = !pesan.is_empty() && pesan.iter().all(chatview::bisa_hapus_untuk_semua);
        let mut pilihan: Option<Option<bool>> = None;
        egui::Modal::new(egui::Id::unique(("dialog", "hapus"))).show(ctx, |ui| {
            ui.set_width(380.0);
            let judul = if pesan.len() == 1 {
                "Hapus pesan?".to_owned()
            } else {
                format!("Hapus {} pesan?", pesan.len())
            };
            ui.label(
                RichText::new(judul)
                    .font(theme::font_semibold(17.0))
                    .color(pal.text),
            );
            ui.add_space(14.0);
            ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                if untuk_semua && primary_button(ui, pal, "Hapus untuk semua orang").clicked() {
                    pilihan = Some(Some(true));
                }
                if primary_button(ui, pal, "Hapus untuk saya").clicked() {
                    pilihan = Some(Some(false));
                }
                if ui.button("Batal").clicked() {
                    pilihan = Some(None);
                }
            });
        });
        if ui_escape(ctx) {
            pilihan = Some(None);
        }
        let Some(pilihan) = pilihan else {
            return;
        };
        self.dialog_hapus = None;
        self.dipilih = None;
        if let Some(semua) = pilihan {
            for m in pesan {
                let a = if semua {
                    AksiPesan::HapusUntukSemua(m)
                } else {
                    AksiPesan::HapusUntukSaya(m)
                };
                self.jalankan_aksi_pesan(ctx, a);
            }
        }
    }

    /// Dialog "Teruskan pesan ke": cari dan centang chat tujuan.
    fn dialog_teruskan_ui(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(mut dialog) = self.dialog_teruskan.take() else {
            return;
        };
        let mut selesai: Option<bool> = None;
        let daftar: Vec<(String, String)> = self
            .state
            .chats
            .iter()
            .map(|c| (c.id.clone(), self.state.title_of(&c.id, c.kind)))
            .filter(|(_, judul)| {
                dialog.cari.trim().is_empty()
                    || judul
                        .to_lowercase()
                        .contains(&dialog.cari.trim().to_lowercase())
            })
            .collect();
        egui::Modal::new(egui::Id::unique(("dialog", "teruskan"))).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(
                RichText::new("Teruskan pesan ke")
                    .font(theme::font_semibold(17.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut dialog.cari)
                    .hint_text("Cari nama atau nomor")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for (id, judul) in &daftar {
                        let mut centang = dialog.tujuan.contains(id);
                        if ui
                            .checkbox(
                                &mut centang,
                                theme::job_teks(judul, theme::font(14.5), pal.text, 360.0),
                            )
                            .changed()
                        {
                            if centang {
                                dialog.tujuan.push(id.clone());
                            } else {
                                dialog.tujuan.retain(|t| t != id);
                            }
                        }
                    }
                    if daftar.is_empty() {
                        ui.label(
                            RichText::new("Tidak ada chat yang cocok.").color(pal.text_secondary),
                        );
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Batal").clicked() {
                    selesai = Some(false);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = format!("Kirim ({})", dialog.tujuan.len());
                    if !dialog.tujuan.is_empty() && primary_button(ui, pal, &label).clicked() {
                        selesai = Some(true);
                    }
                });
            });
        });
        if ui_escape(ctx) {
            selesai = Some(false);
        }
        match selesai {
            None => self.dialog_teruskan = Some(dialog),
            Some(kirim) => {
                self.dipilih = None;
                if kirim {
                    for m in dialog.pesan.iter().filter(|m| !m.deleted) {
                        self.command(Command::Teruskan {
                            target: TargetPesan::dari(m),
                            ke: dialog.tujuan.clone(),
                        });
                    }
                }
            }
        }
    }

    fn send_input(&mut self) {
        let Some(open) = &self.state.open else {
            return;
        };
        let text = self.input.trim().to_owned();
        if text.is_empty() || !self.state.can_send() {
            return;
        }
        let chat_id = open.id.clone();
        if let Some(m) = self.edit.take() {
            if text != m.text {
                self.command(Command::EditPesan {
                    target: TargetPesan::dari(&m),
                    text,
                });
            }
            self.input.clear();
            return;
        }
        let balasan = self.balas.take().map(|m| Balasan {
            text: m.preview(),
            msg_id: m.id,
            sender: m.sender,
        });
        self.command(Command::SendText {
            chat_id,
            text,
            balasan,
        });
        self.input.clear();
        self.jump_to_bottom = true;
    }

    /// Seluruh tampilan. Dipisah dari `eframe::App::ui` agar bisa diuji tanpa jendela.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.pump(&ui.ctx().clone());
        let menunggu = matches!(
            self.state.phase,
            Phase::Starting
                | Phase::Connecting
                | Phase::Pairing {
                    qr: None,
                    expired: false
                }
        );
        match (menunggu, self.wait_started) {
            (true, None) => self.wait_started = Some(Instant::now()),
            (false, Some(_)) => self.wait_started = None,
            _ => {}
        }
        self.terapkan_tampilan(ui.ctx());
        let kaca_aktif = self.kaca_aktif();
        let mut pal = Palette::of(ui.visuals().dark_mode);
        if kaca_aktif {
            pal = pal.dengan_kaca(self.lokal.kaca.gelembung);
            let gambar = self.lokal.gambar_latar.clone();
            self.kaca
                .mulai(ui.ctx(), self.lokal.latar, gambar.as_deref());
        } else if self.kaca_tadi {
            self.kaca.kosongkan();
        }
        self.kaca_tadi = kaca_aktif;
        let bentuk_kaca = RefCell::new(Vec::new());
        self.siapkan_audio(ui.ctx());
        self.siapkan_penampil();
        if let Some(rx) = &self.simpan {
            match rx.try_recv() {
                Ok(hasil) => {
                    self.simpan = None;
                    match hasil {
                        Some(Ok(path)) => {
                            self.state.apply(BackendEvent::Kabar(format!(
                                "Disimpan ke {}",
                                path.display()
                            )));
                        }
                        Some(Err(e)) => {
                            self.state
                                .apply(BackendEvent::Notice(format!("Gagal menyimpan: {e}")));
                        }
                        None => {}
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.simpan = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
            }
        }
        if let Some(rx) = &self.pilih_latar {
            match rx.try_recv() {
                Ok(hasil) => {
                    self.pilih_latar = None;
                    if let Some(path) = hasil {
                        self.lokal.gambar_latar = Some(path);
                        self.lokal.latar = crate::pengaturan::Latar::Gambar;
                        self.jalankan_aksi_pengaturan(AksiPengaturan::LokalBerubah);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pilih_latar = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
            }
        }
        if self.penampil.as_ref().is_some_and(|p| p.isi.memuat()) {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        // Peta foto dipinjam ke tampilan selama frame ini; permintaan foto yang
        // belum ada dikumpulkan lalu dikirim ke backend sesudahnya.
        let avatars = std::mem::take(&mut self.avatars);
        let minta = RefCell::new(Vec::new());
        let media = std::mem::take(&mut self.media);
        let thumbs = std::mem::take(&mut self.thumbs);
        let minta_media = RefCell::new(Vec::new());
        let aksi_pesan = RefCell::new(None);
        let dipilih = self.dipilih.clone();
        let names_view = self.state.names.clone();
        let status_audio = self.status_audio();
        if status_audio.as_ref().is_some_and(|s| s.main) {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let mut aksi_penampil = None;
        {
            let media_view = MediaView {
                slots: &media,
                thumbs: &thumbs,
                minta: &minta_media,
                otomatis: self.lokal.unduh_otomatis,
                audio: status_audio.as_ref(),
            };
            let view = AvatarView {
                slots: &avatars,
                minta: &minta,
                media: Some(&media_view),
                names: Some(&names_view),
                aksi: Some(&aksi_pesan),
                dipilih: dipilih.as_ref(),
                kaca: (kaca_aktif && self.lokal.kaca.gelembung).then_some(&bentuk_kaca),
            };
            if self.state.paired {
                self.main_screen(ui, &pal, &view);
            } else {
                self.pairing_screen(ui, &pal);
            }
            if let Some(mut p) = self.penampil.take() {
                // Kotak ketik tidak boleh ikut menerima tombol (spasi, panah).
                ui.ctx().memory_mut(|m| {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                });
                let judul_pengirim = if p.msg.from_me {
                    "Anda".to_owned()
                } else if p.msg.chat_id.ends_with("@g.us") {
                    crate::model::display_sender(&p.msg, &self.state.names)
                } else {
                    self.state.title_of(&p.msg.chat_id, ChatKind::Direct)
                };
                let data = crate::penampil::DataPenampil {
                    judul_pengirim,
                    offset: format::local_offset_secs(),
                    suara: self.suara.as_ref(),
                };
                aksi_penampil = crate::penampil::tampil(ui.ctx(), &pal, &view, &mut p, &data);
                self.penampil = Some(p);
            }
        }
        self.avatars = avatars;
        self.media = media;
        self.thumbs = thumbs;
        if kaca_aktif {
            for (kunci, rect, jenis) in bentuk_kaca.into_inner() {
                self.kaca.daftar(kunci, rect, jenis);
            }
            let gelap = ui.visuals().dark_mode;
            self.kaca
                .selesai(ui.ctx(), &self.lokal.kaca, gelap, self.lokal.aksen.rgb());
        }
        if let Some(aksi) = aksi_penampil {
            self.jalankan_aksi_penampil(ui.ctx(), aksi);
        }
        if let Some(aksi) = aksi_pesan.into_inner() {
            self.jalankan_aksi_pesan(ui.ctx(), aksi);
        }
        for (chat_id, msg_id, buka) in minta_media.into_inner() {
            let kunci = (chat_id.clone(), msg_id.clone());
            match self.media.get(&kunci) {
                // Sudah ada di disk: langsung dibuka dengan aplikasi bawaan.
                Some(MediaSlot::Gambar { berkas, .. } | MediaSlot::Berkas(berkas)) => {
                    if buka {
                        buka_folder(berkas);
                    }
                    continue;
                }
                Some(MediaSlot::Menunggu) if !buka => continue,
                _ => {}
            }
            // Kiriman saluran tidak tersimpan; pesan lampirannya dibawa dari sini.
            if let Some(jid) = chat_id.strip_prefix("saluran:") {
                let proto = self.state.pesan_saluran.get(jid).and_then(|daftar| {
                    daftar
                        .iter()
                        .find(|p| p.id.to_string() == msg_id)
                        .and_then(|p| Some((p.media.as_ref()?.jenis, p.proto.clone()?)))
                });
                if let Some((jenis, proto)) = proto {
                    self.media.insert(kunci, MediaSlot::Menunggu);
                    self.command(Command::UnduhMediaProto {
                        chat_id,
                        msg_id,
                        jenis,
                        proto,
                        buka,
                    });
                }
                continue;
            }
            self.media.insert(kunci, MediaSlot::Menunggu);
            self.command(Command::UnduhMedia {
                chat_id,
                msg_id,
                buka,
            });
        }
        let mut minta = minta.into_inner();
        // Foto saluran datang bersama daftar saluran, bukan lewat pencarian foto.
        minta.retain(|(jid, _)| !jid.ends_with("@newsletter"));
        if !minta.is_empty() {
            for (jid, _) in &minta {
                self.avatars.insert(jid.clone(), AvatarSlot::Menunggu);
            }
            self.command(Command::Avatars(minta));
        }
        self.logout_dialog(ui.ctx(), &pal);
        self.dialog_hapus_ui(ui.ctx(), &pal);
        self.dialog_konfirmasi_ui(ui.ctx(), &pal);
        self.dialog_polling_ui(ui.ctx(), &pal);
        self.dialog_teruskan_ui(ui.ctx(), &pal);
        if let Some(rx) = &self.ekspor {
            match rx.try_recv() {
                Ok(hasil) => {
                    self.ekspor = None;
                    match hasil {
                        Some(Ok(path)) => {
                            self.state.apply(BackendEvent::Kabar(format!(
                                "Chat diekspor ke {}",
                                path.display()
                            )));
                        }
                        Some(Err(e)) => {
                            self.state
                                .apply(BackendEvent::Notice(format!("Chat gagal diekspor: {e}")));
                        }
                        None => {}
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.ekspor = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
        // Berkas dari dialog pilih berkas, atau yang diseret ke jendela.
        if let Some(rx) = &self.pilih_berkas {
            match rx.try_recv() {
                Ok(berkas) => {
                    self.pilih_berkas = None;
                    self.siapkan_kirim(berkas);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pilih_berkas = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
            }
        }
        let diseret: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !diseret.is_empty() {
            self.siapkan_kirim(diseret);
        }
        let melayang = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        if melayang && self.state.open.is_some() && self.tab == Tab::Chat {
            egui::Area::new(egui::Id::unique("seret-berkas"))
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(pal.header_bg)
                        .corner_radius(14)
                        .inner_margin(Margin::symmetric(28, 20))
                        .stroke(egui::Stroke::new(2.0, pal.accent))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Lepaskan untuk mengirim ke chat ini")
                                    .font(theme::font_semibold(16.0))
                                    .color(pal.text),
                            );
                        });
                });
        }
        self.dialog_kirim_ui(ui.ctx(), &pal);
        self.dialog_chat_baru_ui(ui.ctx(), &pal);
        if self.state.paired {
            self.pintasan(ui.ctx());
        }
        if let Some(rx) = &self.pilih_foto_profil
            && let Ok(hasil) = rx.try_recv()
        {
            self.pilih_foto_profil = None;
            if let Some(path) = hasil {
                self.command(Command::SetFotoProfil(path));
            }
        }
        if let Some(p) = self.state.panggilan_masuk.clone()
            && let Some(a) = bagian::panggilan_masuk(ui.ctx(), &pal, &self.state.names, &p)
        {
            self.jalankan_aksi_bagian(a);
        }
    }

    // ---------------------------------------------------------------- penautan

    fn pairing_screen(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let phase = self.state.phase.clone();
        let notice = self.state.notice.clone();
        if self.icon.is_none() {
            let gambar = egui::ColorImage::from_rgba_unmultiplied(
                [IKON_UKURAN as usize, IKON_UKURAN as usize],
                IKON_RGBA,
            );
            self.icon = Some(
                ui.ctx()
                    .load_texture("ikon", gambar, egui::TextureOptions::LINEAR),
            );
        }
        let ikon = self.icon.clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.list_bg))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(28.0);
                            if let Some(ikon) = &ikon {
                                ui.image(egui::load::SizedTexture::new(
                                    ikon.id(),
                                    vec2(64.0, 64.0),
                                ));
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Tautkan perangkat ini")
                                    .font(theme::font_semibold(26.0))
                                    .color(pal.text),
                            );
                            ui.label(
                                RichText::new("RustWA · klien WhatsApp tidak resmi untuk belajar")
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(18.0);

                            match &phase {
                                Phase::Pairing { .. } if self.tautan_nomor.is_some() => {
                                    self.tautan_dengan_nomor(ui, pal);
                                }
                                Phase::Pairing { qr: Some(code), .. } => {
                                    self.draw_qr(ui, code, 280.0);
                                    ui.add_space(16.0);
                                    Self::pairing_steps(ui, pal);
                                    ui.add_space(10.0);
                                    if ui
                                        .link(
                                            RichText::new("Tautkan dengan nomor telepon")
                                                .color(pal.accent)
                                                .size(14.5),
                                        )
                                        .clicked()
                                    {
                                        self.tautan_nomor = Some((String::new(), false));
                                        self.state.kode_tautan = None;
                                    }
                                }
                                Phase::Pairing { expired: true, .. } => {
                                    ui.label(
                                        RichText::new("Kode QR sudah kedaluwarsa.")
                                            .font(theme::font_semibold(16.0))
                                            .color(pal.text),
                                    );
                                    ui.add_space(8.0);
                                    if primary_button(ui, pal, "Buat kode baru").clicked() {
                                        self.command(Command::Restart);
                                    }
                                }
                                Phase::Fatal(message) => {
                                    ui.add(
                                        egui::Label::new(RichText::new(message).color(pal.danger))
                                            .wrap(),
                                    );
                                    ui.add_space(8.0);
                                    if primary_button(ui, pal, "Coba lagi").clicked() {
                                        self.command(Command::Restart);
                                    }
                                }
                                Phase::Pairing { .. } => {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Menunggu kode QR dari server…")
                                            .color(pal.text_secondary),
                                    );
                                    self.bantuan_koneksi(ui, pal);
                                }
                                _ => {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Menyiapkan…").color(pal.text_secondary),
                                    );
                                    self.bantuan_koneksi(ui, pal);
                                }
                            }

                            if let Some(notice) = notice {
                                ui.add_space(10.0);
                                ui.add(
                                    egui::Label::new(RichText::new(notice).color(pal.danger))
                                        .wrap(),
                                );
                            }
                            ui.add_space(22.0);
                            ui.set_max_width(ui.available_width().min(520.0));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Klien tidak resmi: memakainya bisa melanggar ketentuan \
                                     WhatsApp dan berisiko membuat akun dibatasi. Gunakan nomor \
                                     cadangan.",
                                    )
                                    .size(12.5)
                                    .color(pal.text_secondary),
                                )
                                .wrap(),
                            );
                        });
                    });
            });
    }

    /// Menyetel tema (pratinjau dan uji); tidak disimpan ke disk.
    pub fn set_tema(&mut self, tema: crate::pengaturan::Tema) {
        self.lokal.tema = tema;
    }

    /// Menyetel mode tautan nomor telepon (pratinjau dan uji).
    pub fn set_tautan_nomor(&mut self, nomor: Option<&str>) {
        self.tautan_nomor = nomor.map(|n| (n.to_owned(), false));
    }

    /// Tautkan dengan nomor telepon: isi nomor, lalu tampilkan kode 8
    /// karakter untuk dimasukkan di ponsel.
    fn tautan_dengan_nomor(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let mut kembali = false;
        match self.state.kode_tautan.clone() {
            Some(Ok(kode)) => {
                ui.label(
                    RichText::new("Masukkan kode ini di ponsel")
                        .font(theme::font_semibold(17.0))
                        .color(pal.text),
                );
                ui.add_space(14.0);
                // Kode dalam kotak-kotak, dipisah tanda hubung di tengah.
                let huruf: Vec<char> = kode.chars().filter(|c| c.is_alphanumeric()).collect();
                let sisi = 40.0;
                let jarak = 6.0;
                let lebar = huruf.len() as f32 * (sisi + jarak) + 18.0;
                let (rect, _) = ui.allocate_exact_size(vec2(lebar, sisi + 8.0), Sense::hover());
                let p = ui.painter();
                let mut x = rect.left();
                for (i, c) in huruf.iter().enumerate() {
                    if i == 4 {
                        p.text(
                            pos2(x + 6.0, rect.center().y),
                            Align2::CENTER_CENTER,
                            "-",
                            theme::font_semibold(22.0),
                            pal.text_secondary,
                        );
                        x += 18.0;
                    }
                    let kotak =
                        egui::Rect::from_min_size(pos2(x, rect.top()), vec2(sisi, sisi + 8.0));
                    p.rect_filled(kotak, 8.0, pal.isian());
                    p.text(
                        kotak.center(),
                        Align2::CENTER_CENTER,
                        c,
                        theme::font_semibold(24.0),
                        pal.text,
                    );
                    x += sisi + jarak;
                }
                ui.add_space(18.0);
                ui.set_max_width(ui.available_width().min(440.0));
                for (i, langkah) in [
                    "Buka WhatsApp di ponsel Anda",
                    "Ketuk Menu ⋮ atau Pengaturan, lalu Perangkat tertaut",
                    "Ketuk Tautkan perangkat, lalu Tautkan dengan nomor telepon saja",
                    "Masukkan kode di atas di ponsel Anda",
                ]
                .iter()
                .enumerate()
                {
                    ui.label(
                        RichText::new(format!("{}. {langkah}", i + 1))
                            .size(14.0)
                            .color(pal.text_secondary),
                    );
                }
            }
            hasil => {
                ui.label(
                    RichText::new("Masukkan nomor telepon")
                        .font(theme::font_semibold(17.0))
                        .color(pal.text),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Nomor akun WhatsApp yang akan ditautkan ke RustWA.")
                        .size(13.5)
                        .color(pal.text_secondary),
                );
                ui.add_space(12.0);
                let Some((mut isian, diminta)) = self.tautan_nomor.clone() else {
                    return;
                };
                let diminta = diminta && hasil.is_none();
                let mut minta = false;
                let jid = crate::model::jid_dari_nomor(&isian);
                ui.allocate_ui(vec2(320.0, 44.0), |ui| {
                    egui::Frame::new()
                        .fill(pal.isian())
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.add_enabled(
                                !diminta,
                                egui::TextEdit::singleline(&mut isian)
                                    .frame(egui::Frame::NONE)
                                    .hint_text("mis. 0812 3456 7890")
                                    .font(theme::font(17.0))
                                    .desired_width(290.0),
                            );
                        });
                });
                ui.add_space(4.0);
                let ket = match (&jid, &hasil) {
                    (_, Some(Err(e))) => {
                        RichText::new(format!("Gagal meminta kode: {e}")).color(pal.danger)
                    }
                    (Some(j), _) => {
                        RichText::new(crate::model::format_nomor(crate::model::jid_user(j)))
                            .color(pal.text_secondary)
                    }
                    (None, _) => RichText::new(
                        "Nomor Indonesia boleh diawali 0; nomor lain diawali kode negara.",
                    )
                    .color(pal.text_secondary),
                };
                ui.label(ket.size(12.5));
                ui.add_space(12.0);
                if diminta {
                    ui.spinner();
                    ui.label(RichText::new("Meminta kode…").color(pal.text_secondary));
                } else if ui
                    .add_enabled_ui(
                        jid.is_some() && matches!(self.state.phase, Phase::Pairing { .. }),
                        |ui| primary_button(ui, pal, "Berikutnya"),
                    )
                    .inner
                    .clicked()
                    && let Some(j) = &jid
                {
                    self.state.kode_tautan = None;
                    self.command(Command::MintaKodeTautan {
                        nomor: crate::model::jid_user(j).to_owned(),
                    });
                    minta = true;
                }
                self.tautan_nomor = Some((isian, diminta || minta));
            }
        }
        ui.add_space(14.0);
        if ui
            .link(
                RichText::new("Tautkan dengan kode QR")
                    .color(pal.accent)
                    .size(14.5),
            )
            .clicked()
        {
            kembali = true;
        }
        if kembali {
            self.tautan_nomor = None;
            self.state.kode_tautan = None;
        }
    }

    /// Petunjuk saat koneksi lama atau gagal: galat terakhir dari pustaka,
    /// dugaan penyebab, tombol coba lagi, dan jalan pintas ke berkas log.
    fn bantuan_koneksi(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let lama = self.wait_started.map_or(0, |t| t.elapsed().as_secs());
        let galat = diag::galat_koneksi_terakhir();
        if lama < 12 && galat.is_none() {
            return;
        }
        ui.add_space(12.0);
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(520.0));
            match &galat {
                Some(g) => {
                    ui.label(
                        RichText::new("Koneksi ke WhatsApp gagal. Pesan dari server:")
                            .font(theme::font_semibold(14.0))
                            .color(pal.danger),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(g).size(13.0).color(pal.text_secondary))
                            .selectable(true)
                            .wrap(),
                    );
                    if let Some(dugaan) = diag::dugaan_penyebab(g) {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(RichText::new(dugaan).size(13.5).color(pal.text))
                                .wrap(),
                        );
                    }
                }
                None => {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Sudah {lama} detik dan server belum menjawab. Pastikan internet \
                                 aktif. Bila memakai VPN, proxy, atau antivirus yang memindai \
                                 HTTPS, coba matikan dulu."
                            ))
                            .size(13.5)
                            .color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                }
            }
            let jejak = diag::jejak_koneksi();
            if !jejak.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Rincian percobaan terakhir")
                        .font(theme::font_semibold(13.0))
                        .color(pal.text),
                );
                for baris in jejak {
                    ui.add(
                        egui::Label::new(RichText::new(baris).size(12.0).color(pal.text_secondary))
                            .selectable(true)
                            .wrap(),
                    );
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, pal, "Coba lagi").clicked() {
                    diag::hapus_galat();
                    self.wait_started = Some(Instant::now());
                    self.command(Command::Restart);
                }
                if let Some(dir) = self.data_dir.clone()
                    && ui.button("Buka folder log").clicked()
                {
                    buka_folder(&dir);
                }
            });
            if let Some(dir) = &self.data_dir {
                ui.label(
                    RichText::new(format!("Log: {}", dir.join("rustwa.log").display()))
                        .size(12.0)
                        .color(pal.text_secondary),
                );
            }
        });
    }

    fn pairing_steps(ui: &mut egui::Ui, pal: &Palette) {
        let langkah = [
            "Buka WhatsApp di ponsel Anda",
            "Ketuk Pengaturan, lalu Perangkat Tertaut",
            "Ketuk Tautkan Perangkat dan pindai kode ini",
        ];
        for (i, teks) in langkah.iter().enumerate() {
            ui.label(
                RichText::new(format!("{}.  {teks}", i + 1))
                    .size(15.0)
                    .color(pal.text_secondary),
            );
        }
    }

    fn draw_qr(&mut self, ui: &mut egui::Ui, code: &str, size: f32) {
        let perlu_hitung = self.qr.as_ref().is_none_or(|(c, _)| c != code);
        if perlu_hitung {
            self.qr = Some((code.to_owned(), QrModules::new(code)));
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 12.0, Color32::WHITE);
        let Some((_, Some(modules))) = &self.qr else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Kode QR tidak bisa dibuat",
                theme::font(16.0),
                Color32::BLACK,
            );
            return;
        };
        let cell = size / modules.total_width() as f32;
        for y in 0..modules.width() {
            for x in 0..modules.width() {
                if modules.is_dark(x, y) {
                    let min = rect.min
                        + Vec2::new(
                            (x + ZONA_TENANG) as f32 * cell,
                            (y + ZONA_TENANG) as f32 * cell,
                        );
                    // Sedikit lebih besar dari sel agar tidak ada garis tipis di antara modul.
                    let kotak = egui::Rect::from_min_size(min, Vec2::splat(cell + 0.5));
                    painter.rect_filled(kotak, 0.0, Color32::BLACK);
                }
            }
        }
    }

    // ------------------------------------------------------------ layar utama

    fn main_screen(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        use crate::kaca::JenisKaca;
        // Mode kaca: panel melayang dengan celah, wallpaper terlihat di antaranya.
        let m: i8 = if pal.kaca { 6 } else { 0 };
        let mf = f32::from(m);
        let r = egui::Panel::left("rel")
            .exact_size(LEBAR_REL + 2.0 * mf)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(pal.rail).outer_margin(m))
            .show(ui, |ui| self.rail(ui, pal, view));
        if pal.kaca {
            self.kaca
                .daftar("panel:rel", r.response.rect.shrink(mf), JenisKaca::Panel);
        }
        let r = egui::Panel::left("daftar_chat")
            .resizable(true)
            .default_size(400.0)
            .size_range(300.0..=520.0)
            .show_separator_line(!pal.kaca)
            .frame(egui::Frame::new().fill(pal.list_bg).outer_margin(m))
            .show(ui, |ui| self.daftar_kiri(ui, pal, view));
        if pal.kaca {
            self.kaca
                .daftar("panel:daftar", r.response.rect.shrink(mf), JenisKaca::Panel);
        }
        if self.tab != Tab::Chat {
            let r = egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.chat_bg).outer_margin(m))
                .show(ui, |ui| self.panel_kanan_bagian(ui, pal, view));
            if pal.kaca && !matches!(self.tab, Tab::Status) {
                self.kaca
                    .daftar("panel:bagian", r.response.rect.shrink(mf), JenisKaca::Panel);
            }
            return;
        }
        if let Some(mut panel) = self.panel_kanan.take()
            && let Some(open) = &self.state.open
        {
            let mut anggota = self
                .state
                .anggota
                .get(&open.id)
                .cloned()
                .unwrap_or_default();
            crate::model::urutkan_anggota(&mut anggota, &self.state.saya, &self.state.names);
            let judul = self.state.title_of(&open.id, open.kind);
            let bisu = self
                .state
                .chats
                .iter()
                .find(|c| c.id == open.id)
                .is_some_and(|c| c.pengaturan.bisu(format::now_secs()));
            let data = panel_info::DataInfo {
                chat_id: &open.id,
                kind: open.kind,
                judul: &judul,
                info: self.state.info_chat.get(&open.id),
                anggota: &anggota,
                names: &self.state.names,
                saya: &self.state.saya,
                bisu,
                offset: format::local_offset_secs(),
            };
            let mut aksi = None;
            let r = egui::Panel::right("panel_kanan")
                .exact_size(panel_info::LEBAR_PANEL + 2.0 * mf)
                .resizable(false)
                .show_separator_line(!pal.kaca)
                .frame(egui::Frame::new().fill(pal.list_bg).outer_margin(m).stroke(
                    egui::Stroke::new(if pal.kaca { 0.0 } else { 1.0 }, pal.divider),
                ))
                .show(ui, |ui| {
                    aksi = panel_info::panel(ui, pal, view, &mut panel, &data);
                });
            if pal.kaca {
                self.kaca
                    .daftar("panel:kanan", r.response.rect.shrink(mf), JenisKaca::Panel);
            }
            self.panel_kanan = Some(panel);
            if let Some(aksi) = aksi {
                self.jalankan_aksi_panel(aksi);
            }
        }
        if self.state.open.is_some() {
            let r = egui::Panel::top("header_chat")
                .exact_size(60.0 + 2.0 * mf)
                .resizable(false)
                .show_separator_line(!pal.kaca)
                .frame(egui::Frame::new().fill(pal.header_bg).outer_margin(m))
                .show(ui, |ui| self.chat_header(ui, pal, view));
            if pal.kaca {
                self.kaca
                    .daftar("bilah:header", r.response.rect.shrink(mf), JenisKaca::Bilah);
            }
            let r = egui::Panel::bottom("kotak_ketik")
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.composer_bg)
                        .outer_margin(m)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| {
                    if self.dipilih.is_some() {
                        self.bilah_pilih(ui, pal);
                    } else {
                        self.composer(ui, pal);
                    }
                });
            if pal.kaca {
                self.kaca
                    .daftar("bilah:ketik", r.response.rect.shrink(mf), JenisKaca::Bilah);
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.chat_bg))
            .show(ui, |ui| self.conversation(ui, pal, view));
    }

    /// Isi panel daftar sesuai tab yang dibuka di rel.
    fn daftar_kiri(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        self.muat_bagian();
        let aksi = match self.tab {
            Tab::Chat => {
                self.chat_list(ui, pal, view);
                None
            }
            Tab::Panggilan => {
                bagian::daftar_panggilan(ui, pal, view, &self.state.names, &self.log_panggilan)
            }
            Tab::Status => {
                let kelompok = bagian::kelompok_status(&self.status, format::now_secs());
                bagian::daftar_status(
                    ui,
                    pal,
                    view,
                    &self.state.names,
                    &kelompok,
                    self.status_dibuka.as_ref().map(|(s, _)| s.as_str()),
                    &self.status_dilihat,
                )
            }
            Tab::Saluran => bagian::daftar_saluran(
                ui,
                pal,
                view,
                self.state.saluran.as_deref(),
                self.state.can_send(),
                self.saluran_dibuka.as_deref(),
            ),
            Tab::Pengaturan => {
                if !self.pengaturan_diminta && self.state.can_send() {
                    self.pengaturan_diminta = true;
                    self.command(Command::MuatPengaturan);
                }
                let a = layar_pengaturan::daftar(
                    ui,
                    pal,
                    view,
                    self.state.profil.as_ref(),
                    self.bagian_pengaturan,
                );
                if let Some(a) = a {
                    self.jalankan_aksi_pengaturan(a);
                }
                None
            }
            Tab::Komunitas => {
                let chats = &self.state.chats;
                let names = &self.state.names;
                let pratinjau = |id: &str| -> Option<String> {
                    chats
                        .iter()
                        .find(|c| c.id == id && !c.preview.is_empty())
                        .map(|c| chatview::teks_sebutan(&c.preview, names))
                };
                bagian::daftar_komunitas(ui, pal, view, names, &self.komunitas, &pratinjau)
            }
        };
        if let Some(a) = aksi {
            self.jalankan_aksi_bagian(a);
        }
    }

    /// Panel kanan untuk tab selain Chat.
    fn panel_kanan_bagian(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        match self.tab {
            Tab::Status => {
                let kelompok = bagian::kelompok_status(&self.status, format::now_secs());
                let terbuka = self.status_dibuka.clone().and_then(|(s, i)| {
                    kelompok
                        .iter()
                        .find(|(p, _)| *p == s)
                        .map(|(_, d)| (d.clone(), i))
                });
                match terbuka {
                    Some((daftar, i)) => {
                        let i = i.min(daftar.len().saturating_sub(1));
                        // Maju otomatis tiap 6 detik untuk teks dan foto, seperti
                        // WhatsApp; video menunggu diklik.
                        const DURASI: f32 = 6.0;
                        let kunci = (self.status_dibuka.clone().map(|(s, _)| s), i);
                        if self.status_mulai.as_ref().is_none_or(|(k, _)| *k != kunci) {
                            self.status_mulai = Some((kunci, Instant::now()));
                        }
                        // Tandai dilihat (sekali per pembaruan).
                        let id = daftar[i].id.clone();
                        if !self.status_dilihat.contains(&id) {
                            let _ = lock_store(&self.store).tandai_status_dilihat(&id);
                            self.status_dilihat.insert(id);
                        }
                        let video = daftar[i]
                            .media
                            .as_deref()
                            .is_some_and(|m| !m.jenis.unduh_otomatis() && m.jenis.bisa_diunduh());
                        let lewat = self
                            .status_mulai
                            .as_ref()
                            .map_or(0.0, |(_, t)| t.elapsed().as_secs_f32());
                        let kemajuan = if video { 0.0 } else { lewat / DURASI };
                        let mut geser = bagian::penampil_status(
                            ui,
                            pal,
                            view,
                            &self.state.names,
                            &daftar,
                            i,
                            kemajuan,
                        );
                        if !video && kemajuan >= 1.0 && geser.is_none() {
                            geser = Some(if i + 1 < daftar.len() { 1 } else { 0 });
                        }
                        if !video {
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(50));
                        }
                        match geser {
                            Some(0) => self.status_dibuka = None,
                            Some(d) => {
                                if let Some((_, idx)) = &mut self.status_dibuka {
                                    *idx = (i as i64 + i64::from(d))
                                        .clamp(0, daftar.len() as i64 - 1)
                                        as usize;
                                }
                            }
                            None => {}
                        }
                    }
                    None => bagian::panel_kosong(
                        ui,
                        pal,
                        ikon::STATUS,
                        "Status",
                        "Pilih kontak di kiri untuk melihat pembaruan statusnya.",
                    ),
                }
            }
            Tab::Saluran => {
                let s = self.saluran_dibuka.as_ref().and_then(|j| {
                    self.state
                        .saluran
                        .as_ref()
                        .and_then(|d| d.iter().find(|s| s.jid == *j))
                        .cloned()
                });
                match s {
                    Some(s) => {
                        let pesan = self.state.pesan_saluran.get(&s.jid).map(Vec::as_slice);
                        bagian::isi_saluran(ui, pal, view, &s, pesan);
                    }
                    None => bagian::panel_kosong(
                        ui,
                        pal,
                        ikon::SALURAN,
                        "Saluran",
                        "Pilih saluran di kiri untuk membaca kiriman terbarunya.",
                    ),
                }
            }
            Tab::Panggilan => bagian::panel_kosong(
                ui,
                pal,
                ikon::TELEPON,
                "Panggilan",
                "Panggilan suara dan video dari RustWA belum didukung; jawab di ponsel.",
            ),
            Tab::Komunitas => bagian::panel_kosong(
                ui,
                pal,
                ikon::KOMUNITAS,
                "Komunitas",
                "Pilih grup komunitas di kiri untuk membuka chatnya.",
            ),
            Tab::Pengaturan => {
                // Isian nama/info diisi dari profil sekali setiap profil berubah.
                if let Some(p) = &self.state.profil
                    && self.profil_isian.as_ref() != Some(p)
                {
                    self.edit_nama = p.nama.clone();
                    self.edit_info = p.info.clone().unwrap_or_default();
                    self.profil_isian = Some(p.clone());
                }
                if self.bagian_pengaturan == BagianPengaturan::Penyimpanan
                    && self.ukuran_media.is_none()
                {
                    self.ukuran_media = Some(
                        self.data_dir
                            .as_ref()
                            .map(|d| ukuran_folder(&d.join("media")))
                            .unwrap_or(0),
                    );
                }
                let profil = self.state.profil.clone();
                let privasi = self.state.privasi.clone();
                let data = layar_pengaturan::DataPanel {
                    profil: profil.as_ref(),
                    privasi: &privasi,
                    lokal: &mut self.lokal,
                    edit_nama: &mut self.edit_nama,
                    edit_info: &mut self.edit_info,
                    folder_data: self.data_dir.as_deref(),
                    ukuran_media: self.ukuran_media.unwrap_or(0),
                    online: self.state.can_send(),
                    kaca_tersedia: match (self.kaca.tersedia(), self.kaca.galat()) {
                        (true, _) => Ok(()),
                        (false, Some(e)) => Err(e),
                        (false, None) => Err("perender wgpu tidak aktif".to_owned()),
                    },
                };
                if let Some(a) =
                    layar_pengaturan::panel(ui, pal, view, self.bagian_pengaturan, data)
                {
                    self.jalankan_aksi_pengaturan(a);
                }
            }
            Tab::Chat => {}
        }
    }

    fn jalankan_aksi_pengaturan(&mut self, aksi: AksiPengaturan) {
        match aksi {
            AksiPengaturan::Pilih(b) => {
                self.bagian_pengaturan = b;
                if b == BagianPengaturan::Penyimpanan {
                    self.ukuran_media = None;
                }
            }
            AksiPengaturan::SimpanNama(n) => self.command(Command::SetNama(n)),
            AksiPengaturan::SimpanInfo(i) => self.command(Command::SetInfo(i)),
            AksiPengaturan::HapusFoto => self.command(Command::HapusFotoProfil),
            AksiPengaturan::GantiFoto => {
                let (tx, rx) = std::sync::mpsc::channel();
                self.pilih_foto_profil = Some(rx);
                std::thread::spawn(move || {
                    let hasil = rfd::FileDialog::new()
                        .set_title("Pilih foto profil")
                        .add_filter("Foto", &["jpg", "jpeg", "png", "webp"])
                        .pick_file();
                    let _ = tx.send(hasil);
                });
            }
            AksiPengaturan::Privasi(k, v) => self.command(Command::SetPrivasi(k, v)),
            AksiPengaturan::LokalBerubah => {
                if let Some(dir) = &self.data_dir
                    && let Err(e) = self.lokal.simpan(dir)
                {
                    log::warn!("pengaturan tidak tersimpan: {e}");
                }
            }
            AksiPengaturan::PilihGambarLatar => {
                if self.pilih_latar.is_none() {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.pilih_latar = Some(rx);
                    std::thread::spawn(move || {
                        let hasil = rfd::FileDialog::new()
                            .set_title("Pilih gambar wallpaper")
                            .add_filter("Gambar", &["jpg", "jpeg", "png", "webp"])
                            .pick_file();
                        let _ = tx.send(hasil);
                    });
                }
            }
            AksiPengaturan::BukaFolderData => {
                if let Some(dir) = &self.data_dir {
                    buka_folder(dir);
                }
            }
            AksiPengaturan::HapusMedia => {
                if let Some(dir) = &self.data_dir {
                    let _ = std::fs::remove_dir_all(dir.join("media"));
                }
                self.media.clear();
                self.ukuran_media = None;
            }
            AksiPengaturan::Keluar => self.confirm_logout = true,
        }
    }

    /// Memuat data tab dari penyimpanan saat tab dibuka atau datanya berubah.
    fn muat_bagian(&mut self) {
        let perlu = self.bagian_dimuat != Some(self.tab) || self.state.bagian_berubah;
        if !perlu || self.tab == Tab::Chat {
            return;
        }
        self.state.bagian_berubah = false;
        self.bagian_dimuat = Some(self.tab);
        let store = lock_store(&self.store);
        match self.tab {
            Tab::Panggilan => self.log_panggilan = store.load_panggilan(300).unwrap_or_default(),
            Tab::Status => {
                self.status = store
                    .load_messages(crate::model::STATUS_JID, 500)
                    .unwrap_or_default();
                self.status_dilihat = store.status_dilihat().unwrap_or_default();
            }
            Tab::Komunitas => self.komunitas = store.load_komunitas().unwrap_or_default(),
            Tab::Saluran | Tab::Chat | Tab::Pengaturan => {}
        }
    }

    fn jalankan_aksi_bagian(&mut self, aksi: AksiBagian) {
        match aksi {
            AksiBagian::BukaChat(jid) => {
                self.tab = Tab::Chat;
                self.buka_chat_dengan(&jid);
            }
            AksiBagian::BukaStatus(pengirim) => self.status_dibuka = Some((pengirim, 0)),
            AksiBagian::BukaSaluran(jid) => {
                if !self.state.pesan_saluran.contains_key(&jid) {
                    self.command(Command::BukaSaluran { jid: jid.clone() });
                }
                self.saluran_dibuka = Some(jid);
            }
            AksiBagian::MuatSaluran => {
                if !self.saluran_diminta {
                    self.saluran_diminta = true;
                    self.command(Command::MuatSaluran);
                }
            }
            AksiBagian::TolakPanggilan(call_id) => {
                self.state.panggilan_masuk = None;
                self.command(Command::TolakPanggilan { call_id });
            }
        }
    }

    /// Rel navigasi sempit di kiri: chat (aktif) dan keluar.
    fn rail(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        let area = ui.max_rect();
        ui.allocate_rect(area, Sense::hover());
        let belum_dibaca = self.state.unread_chat_count();
        let x = area.center().x;
        let kotak =
            |y: f32| egui::Rect::from_center_size(pos2(x, area.top() + y), vec2(44.0, 44.0));

        // Tab Chat.
        let chat = kotak(38.0);
        let resp_chat = ui.interact(chat, egui::Id::unique(("rel", "chat")), Sense::click());
        let chat_aktif = self.tab == Tab::Chat && !self.state.lihat_arsip;
        if chat_aktif {
            ui.painter().rect_filled(chat, 22.0, pal.rel_aktif());
        } else if resp_chat.hovered() {
            ui.painter().rect_filled(chat, 22.0, pal.rel_hover());
        }
        if chat_aktif {
            icons::chat(
                ui.painter(),
                chat.center(),
                24.0,
                pal.text,
                pal.row_selected,
            );
        } else {
            ui.painter().text(
                chat.center(),
                Align2::CENTER_CENTER,
                ikon::CHAT,
                egui::FontId::new(24.0, theme::ikon_family()),
                pal.text_secondary,
            );
        }
        if resp_chat
            .on_hover_text("Chat")
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.tab = Tab::Chat;
            self.state.lihat_arsip = false;
        }
        if belum_dibaca > 0 {
            badge(
                ui.painter(),
                pal,
                pos2(chat.right() - 2.0, chat.top() + 4.0),
                belum_dibaca as u32,
            );
        }

        let tab_lain: [(Tab, &str, GambarIkon, f32); 4] = [
            (Tab::Panggilan, "Panggilan", icons::phone, 86.0),
            (Tab::Status, "Status", icons::status_ring, 134.0),
            (Tab::Saluran, "Saluran", icons::channels, 182.0),
            (Tab::Komunitas, "Komunitas", icons::people, 230.0),
        ];
        for (tab, nama, gambar, y) in tab_lain {
            let r = kotak(y);
            let resp = ui
                .interact(r, egui::Id::unique(("rel", nama)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if self.tab == tab {
                ui.painter().rect_filled(r, 22.0, pal.rel_aktif());
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 22.0, pal.rel_hover());
            }
            let warna = if self.tab == tab {
                pal.text
            } else {
                pal.text_secondary
            };
            gambar(ui.painter(), r.center(), 24.0, warna);
            if resp.on_hover_text(nama).clicked() {
                self.tab = tab;
            }
        }
        // Tab Diarsipkan: membuka daftar chat yang diarsipkan.
        let arsip = kotak(308.0);
        let resp_arsip = ui.interact(arsip, egui::Id::unique(("rel", "arsip")), Sense::click());
        let arsip_aktif = self.tab == Tab::Chat && self.state.lihat_arsip;
        if arsip_aktif {
            ui.painter().rect_filled(arsip, 22.0, pal.row_selected);
        } else if resp_arsip.hovered() {
            ui.painter().rect_filled(arsip, 22.0, pal.row_hover);
        }
        icons::archive(
            ui.painter(),
            arsip.center(),
            24.0,
            if arsip_aktif {
                pal.text
            } else {
                pal.text_secondary
            },
        );
        if resp_arsip
            .on_hover_text("Diarsipkan")
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.tab = Tab::Chat;
            self.state.lihat_arsip = !arsip_aktif;
        }
        // Garis pemisah antara tab utama dan arsip, seperti di WhatsApp.
        let y_garis = area.top() + 268.0;
        ui.painter().line_segment(
            [pos2(x - 14.0, y_garis), pos2(x + 14.0, y_garis)],
            egui::Stroke::new(1.0, pal.divider),
        );

        // Pengaturan dan foto profil sendiri di bawah, seperti WhatsApp.
        let gir = egui::Rect::from_center_size(pos2(x, area.bottom() - 90.0), vec2(44.0, 44.0));
        let resp = ui
            .interact(gir, egui::Id::unique(("rel", "pengaturan")), Sense::click())
            .on_hover_text("Pengaturan")
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let aktif =
            self.tab == Tab::Pengaturan && self.bagian_pengaturan != BagianPengaturan::Profil;
        if aktif {
            ui.painter().rect_filled(gir, 22.0, pal.row_selected);
        } else if resp.hovered() {
            ui.painter().rect_filled(gir, 22.0, pal.row_hover);
        }
        icons::pengaturan(
            ui.painter(),
            gir.center(),
            24.0,
            if aktif { pal.text } else { pal.text_secondary },
        );
        if resp.clicked() {
            self.tab = Tab::Pengaturan;
            if self.bagian_pengaturan == BagianPengaturan::Profil {
                self.bagian_pengaturan = BagianPengaturan::Privasi;
            }
        }
        let bawah = egui::Rect::from_center_size(pos2(x, area.bottom() - 38.0), vec2(44.0, 44.0));
        let resp = ui
            .interact(bawah, egui::Id::unique(("rel", "profil")), Sense::click())
            .on_hover_text("Profil")
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        match self.state.profil.as_ref().map(|p| p.jid.clone()) {
            Some(jid) if !jid.is_empty() => view_avatar(ui, view, bawah.center(), &jid, pal),
            _ => {
                ui.painter().text(
                    bawah.center(),
                    Align2::CENTER_CENTER,
                    ikon::PROFIL,
                    egui::FontId::new(28.0, theme::ikon_family()),
                    pal.text_secondary,
                );
            }
        }
        if resp.clicked() {
            self.tab = Tab::Pengaturan;
            self.bagian_pengaturan = BagianPengaturan::Profil;
        }
    }

    fn chat_list(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        let mut mau_keluar = false;
        egui::Frame::new()
            .inner_margin(Margin::symmetric(16, 0))
            .show(ui, |ui| {
                ui.add_space(14.0);
                let mut tutup_arsip = false;
                ui.horizontal(|ui| {
                    if self.state.lihat_arsip
                        && icon_button(ui, pal, 36.0, |p, c| icons::kembali(p, c, 22.0, pal.text))
                            .on_hover_text("Kembali ke Chat")
                            .clicked()
                    {
                        tutup_arsip = true;
                    }
                    ui.label(
                        RichText::new(if self.state.lihat_arsip {
                            "Diarsipkan"
                        } else {
                            "Chat"
                        })
                        .font(theme::font_semibold(24.0))
                        .color(pal.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let resp = icon_button(ui, pal, 36.0, |p, c| {
                            icons::dots_vertical(p, c, 22.0, pal.text_secondary)
                        })
                        .on_hover_text("Menu");
                        egui::Popup::menu(&resp).show(|ui| {
                            if ui
                                .button(theme::label_ikon(
                                    ikon::KELUAR,
                                    "Keluar (logout)",
                                    ui.visuals().text_color(),
                                ))
                                .clicked()
                            {
                                mau_keluar = true;
                            }
                        });
                        // Chat baru dengan nomor telepon (ikon pensil, seperti WhatsApp).
                        if icon_button(ui, pal, 36.0, |p, c| {
                            p.text(
                                c,
                                Align2::CENTER_CENTER,
                                ikon::EDIT,
                                egui::FontId::new(22.0, theme::ikon_family()),
                                pal.text_secondary,
                            );
                        })
                        .on_hover_text("Chat baru")
                        .clicked()
                        {
                            self.dialog_chat_baru = Some(String::new());
                        }
                    });
                });
                if tutup_arsip {
                    self.state.lihat_arsip = false;
                }
                ui.add_space(8.0);
                self.status_banner(ui, pal);
                if self.state.lihat_arsip {
                    // Seperti WhatsApp: tanpa pencarian/penyaring, dengan keterangan.
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Chat ini tetap diarsipkan walau ada pesan baru. \
                                 Klik kanan sebuah chat untuk membatalkan pengarsipan.",
                            )
                            .size(12.5)
                            .color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                } else {
                    self.search_box(ui, pal);
                    ui.add_space(8.0);
                    self.filter_chips(ui, pal);
                    ui.add_space(6.0);
                }
            });
        if mau_keluar {
            self.confirm_logout = true;
        }

        let daftar: Vec<ChatSummary> = self
            .state
            .filtered_chats(&self.search, self.filter)
            .into_iter()
            .cloned()
            .collect();
        let dibuka = self.state.open.as_ref().map(|o| o.id.clone());
        let offset = format::local_offset_secs();
        let sekarang = format::now_secs();

        if daftar.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                let pesan = if !self.search.trim().is_empty() {
                    "Tidak ada chat yang cocok."
                } else if self.filter != ChatFilter::Semua {
                    "Tidak ada chat pada filter ini."
                } else {
                    "Belum ada chat.\nPesan yang masuk akan muncul di sini."
                };
                ui.label(RichText::new(pesan).color(pal.text_secondary));
            });
        }
        // Baris "Diarsipkan" di atas daftar, seperti WhatsApp.
        if !self.state.lihat_arsip && self.search.trim().is_empty() {
            let arsip: Vec<&ChatSummary> = self.state.chat_arsip().collect();
            if !arsip.is_empty() {
                let belum = arsip
                    .iter()
                    .filter(|c| crate::state::belum_dibaca(c))
                    .count();
                if baris_arsip(ui, pal, belum).clicked() {
                    self.state.lihat_arsip = true;
                }
            }
        }
        if self.state.lihat_arsip && daftar.is_empty() && self.search.trim().is_empty() {
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Tidak ada chat yang diarsipkan.").color(pal.text_secondary),
                );
            });
        }
        let mut dipilih: Option<ChatSummary> = None;
        let mut aksi: Option<(String, AksiChat)> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, TINGGI_BARIS_CHAT, daftar.len(), |ui, rentang| {
                for chat in &daftar[rentang] {
                    let judul = self.state.title_of(&chat.id, chat.kind);
                    let terpilih = dibuka.as_deref() == Some(chat.id.as_str());
                    let waktu = format::chat_list_time(chat.last_timestamp, sekarang, offset);
                    let resp = chat_row(
                        ui,
                        pal,
                        view,
                        chat,
                        &self.state.names,
                        &judul,
                        &waktu,
                        terpilih,
                        self.state
                            .teks_mengetik(&chat.id, chat.kind == ChatKind::Group)
                            .as_deref(),
                    );
                    if resp.clicked() {
                        dipilih = Some(chat.clone());
                    }
                    resp.context_menu(|ui| {
                        if let Some(a) = menu_chat(ui, chat, sekarang) {
                            aksi = Some((chat.id.clone(), a));
                            ui.close();
                        }
                    });
                }
            });
        if let Some(chat) = dipilih {
            self.open_chat(&chat);
        }
        if let Some((chat_id, aksi)) = aksi {
            self.command(Command::AturChat { chat_id, aksi });
        }
    }

    /// Pita status di atas daftar: hanya tampil bila belum "tersambung".
    fn status_banner(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let (teks, warna): (String, Color32) = match &self.state.phase {
            Phase::Online => match self.state.history_progress {
                Some(p) => (format!("Menyinkronkan riwayat… {p}%"), pal.text_secondary),
                None => return,
            },
            Phase::Connecting | Phase::Starting => ("Menyambung…".to_owned(), pal.text_secondary),
            Phase::Offline => (
                "Terputus, mencoba menyambung ulang…".to_owned(),
                Color32::from_rgb(230, 170, 50),
            ),
            Phase::Fatal(m) => (m.clone(), pal.danger),
            Phase::Pairing { .. } => return,
        };
        let galat = matches!(self.state.phase, Phase::Fatal(_));
        let koneksi = matches!(
            self.state.phase,
            Phase::Starting | Phase::Connecting | Phase::Offline
        );
        ui.add(egui::Label::new(RichText::new(teks).size(13.0).color(warna)).wrap());
        if galat && ui.small_button("Coba lagi").clicked() {
            self.command(Command::Restart);
        }
        if koneksi {
            self.bantuan_koneksi(ui, pal);
        }
        ui.add_space(6.0);
    }

    fn search_box(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        egui::Frame::new()
            .fill(pal.isian())
            .corner_radius(20)
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
                    icons::search(ui.painter(), rect.center(), 18.0, pal.text_secondary);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .id(egui::Id::unique(("kotak", "cari")))
                            .frame(egui::Frame::NONE)
                            .hint_text(RichText::new("Cari chat").color(pal.text_secondary))
                            .text_color(pal.text)
                            .desired_width(f32::INFINITY),
                    );
                });
            });
    }

    fn filter_chips(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let belum = self.state.unread_chat_count();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let pilihan = [
                (ChatFilter::Semua, "Semua".to_owned()),
                (
                    ChatFilter::BelumDibaca,
                    if belum > 0 {
                        format!("Belum dibaca {belum}")
                    } else {
                        "Belum dibaca".to_owned()
                    },
                ),
                (ChatFilter::Grup, "Grup".to_owned()),
            ];
            for (filter, label) in pilihan {
                if chip(ui, pal, &label, self.filter == filter).clicked() {
                    self.filter = filter;
                }
            }
        });
    }

    fn chat_header(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        let Some(open) = &self.state.open else {
            return;
        };
        let judul = self.state.title_of(&open.id, open.kind);
        let mengetik = self
            .state
            .teks_mengetik(&open.id, open.kind == ChatKind::Group);
        let anak = match open.kind {
            _ if mengetik.is_some() => mengetik.clone(),
            ChatKind::Group => Some(
                self.state
                    .anggota
                    .get(&open.id)
                    .map(|a| {
                        crate::model::ringkasan_anggota(a, &self.state.saya, &self.state.names, 40)
                    })
                    .filter(|r| !r.is_empty())
                    .unwrap_or_else(|| "Klik di sini untuk info grup".to_owned()),
            ),
            // Nomor lengkap di bawah nama, juga untuk chat ber-LID yang
            // nomornya sudah diketahui.
            ChatKind::Direct => crate::model::nomor_tampil(&open.id, &self.state.names)
                .filter(|nomor| *nomor != judul),
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
        let painter = ui.painter_at(rect);
        view.gambar(
            ui,
            pos2(rect.left() + 16.0 + 20.0, rect.center().y),
            20.0,
            &open.id,
            open.kind == ChatKind::Group,
            pal,
        );
        // Ikon aksi di kanan, seperti WhatsApp. Panggilan belum berfungsi
        // (redup); cari dan menu ⋮ aktif.
        let redup = pal.text_secondary.gamma_multiply(0.6);
        let aksi: [(&str, GambarIkon, bool); 4] = [
            ("Panggilan video", icons::video, false),
            ("Panggilan suara", icons::phone, false),
            ("Cari di chat", icons::search, true),
            ("Menu chat", icons::dots_vertical, true),
        ];
        let mut buka_cari = false;
        let mut kanan_aksi = rect.right() - 12.0;
        let mut pilihan_menu: Option<MenuHeader> = None;
        let chat_ini = self.state.chats.iter().find(|c| c.id == open.id).cloned();
        for (nama, gambar, aktif) in aksi.into_iter().rev() {
            let r = egui::Rect::from_center_size(
                pos2(kanan_aksi - 20.0, rect.center().y),
                vec2(40.0, 40.0),
            );
            let sense = if aktif {
                Sense::click()
            } else {
                Sense::hover()
            };
            let resp = ui.interact(r, egui::Id::unique(("header", nama)), sense);
            if resp.hovered() {
                painter.circle_filled(r.center(), 20.0, pal.row_hover);
            }
            gambar(
                &painter,
                r.center(),
                22.0,
                if aktif { pal.text_secondary } else { redup },
            );
            if nama == "Cari di chat" {
                if resp.on_hover_text("Cari di chat (Ctrl+Shift+F)").clicked() {
                    buka_cari = true;
                }
            } else if aktif {
                egui::Popup::menu(&resp).show(|ui| {
                    pilihan_menu = menu_header(ui, chat_ini.as_ref());
                    if pilihan_menu.is_some() {
                        ui.close();
                    }
                });
            } else {
                resp.on_hover_text(format!("{nama}: belum tersedia di RustWA"));
            }
            kanan_aksi -= 40.0;
        }
        // Nama dan foto bisa diklik untuk membuka info kontak/grup.
        let area_info = egui::Rect::from_min_max(rect.min, pos2(kanan_aksi - 8.0, rect.max.y));
        let klik_info = ui
            .interact(area_info, egui::Id::unique("header-info"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if open.kind == ChatKind::Group {
                "Info grup"
            } else {
                "Info kontak"
            })
            .clicked();
        let x = rect.left() + 16.0 + 40.0 + 14.0;
        let lebar = kanan_aksi - x - 8.0;
        let (y_judul, y_anak) = if anak.is_some() {
            (-10.0, 11.0)
        } else {
            (0.0, 0.0)
        };
        let g = satu_baris(ui, &judul, theme::font_semibold(16.5), pal.text, lebar);
        painter.galley(
            pos2(x, rect.center().y + y_judul - g.size().y / 2.0),
            g,
            pal.text,
        );
        if let Some(anak) = anak {
            let warna = if mengetik.is_some() {
                pal.accent
            } else {
                pal.text_secondary
            };
            let g = satu_baris(ui, &anak, theme::font(13.0), warna, lebar);
            painter.galley(
                pos2(x, rect.center().y + y_anak - g.size().y / 2.0),
                g,
                warna,
            );
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0, pal.divider),
        );
        let chat_id = open.id.clone();
        let judul_chat = judul.clone();
        if klik_info {
            if matches!(self.panel_kanan, Some(PanelKanan::Info { .. })) {
                self.panel_kanan = None;
            } else {
                pilihan_menu = Some(MenuHeader::Info);
            }
        }
        if buka_cari {
            pilihan_menu = Some(MenuHeader::Cari);
        }
        match pilihan_menu {
            Some(MenuHeader::Info) => self.jalankan_aksi_panel(AksiPanel::KeInfo),
            Some(MenuHeader::Ekspor) => self.ekspor_chat(),
            Some(MenuHeader::Cari) => self.buka_panel(PanelKanan::cari()),
            Some(MenuHeader::Berbintang) => self.jalankan_aksi_panel(AksiPanel::KeBerbintang),
            Some(MenuHeader::Kosongkan) => {
                self.konfirmasi = Some(Konfirmasi::Kosongkan {
                    chat_id,
                    judul: judul_chat,
                })
            }
            Some(MenuHeader::Hapus) => {
                self.konfirmasi = Some(Konfirmasi::Hapus {
                    chat_id,
                    judul: judul_chat,
                })
            }
            Some(MenuHeader::Riwayat(terbaru)) => {
                self.command(Command::AmbilRiwayat { chat_id, terbaru })
            }
            Some(MenuHeader::Pilih) => self.dipilih = Some(HashSet::new()),
            Some(MenuHeader::Atur(aksi)) => self.command(Command::AturChat { chat_id, aksi }),
            Some(MenuHeader::Tutup) => {
                self.state.open = None;
                self.dipilih = None;
                self.balas = None;
                self.panel_kanan = None;
            }
            None => {}
        }
    }

    fn conversation(&mut self, ui: &mut egui::Ui, pal: &Palette, view: &AvatarView) {
        if !pal.kaca {
            self.gambar_latar_chat(ui, pal);
        }
        if self.state.open.is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Pilih chat di sebelah kiri untuk mulai membaca.")
                        .size(16.0)
                        .color(pal.text_secondary),
                );
            });
            return;
        }

        let mut tutup_notice = false;
        if let Some(notice) = self.state.notice.clone() {
            egui::Frame::new()
                .fill(pal.danger.gamma_multiply(0.22))
                .inner_margin(Margin::symmetric(14, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(RichText::new(notice).color(pal.text)).wrap());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Tutup").clicked() {
                                tutup_notice = true;
                            }
                        });
                    });
                });
        }
        if tutup_notice {
            self.state.notice = None;
        }

        let offset = format::local_offset_secs();
        let sekarang = format::now_secs();
        let lompat = std::mem::take(&mut self.jump_to_bottom);
        let lompat_ke = self.lompat_ke.take();
        if self
            .sorot
            .as_ref()
            .is_some_and(|(_, sejak)| sejak.elapsed() > LAMA_SOROT)
        {
            self.sorot = None;
        }
        let sorot = self.sorot.as_ref().map(|(id, sejak)| {
            (
                id.clone(),
                sejak.elapsed().as_secs_f32() / LAMA_SOROT.as_secs_f32(),
            )
        });
        if sorot.is_some() {
            ui.ctx().request_repaint();
        }
        let Some(open) = &self.state.open else {
            return;
        };
        let online = self.state.can_send();
        let mut minta_lama = false;
        let names = &self.state.names;
        // Tepi responsif seperti WhatsApp Desktop; kanan diberi ruang untuk scrollbar.
        // Scrollbar menempel di tepi kanan panel (seperti WhatsApp), jadi
        // tepi kiri-kanan dipasang di dalam area gulir, bukan di luarnya.
        let tepi = (ui.available_width() * 0.025).clamp(12.0, 28.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(lompat_ke.is_none() && sorot.is_none())
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(Margin {
                        left: tepi as i8,
                        right: tepi as i8,
                        top: 0,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        ui.add_space(8.0);
                        // Seperti WhatsApp: pesan yang lebih lama diambil dari ponsel.
                        if online && !open.messages.is_empty() {
                            ui.vertical_centered(|ui| {
                                let tombol = egui::Button::new(
                                    RichText::new(
                                        "Klik untuk mengambil pesan lebih lama dari ponsel",
                                    )
                                    .size(12.5)
                                    .color(pal.text_secondary),
                                )
                                .fill(pal.pill_bg)
                                .corner_radius(8);
                                if ui.add(tombol).clicked() {
                                    minta_lama = true;
                                }
                            });
                            ui.add_space(4.0);
                        }
                        if open.messages.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                date_pill(ui, pal, "Belum ada pesan di chat ini");
                            });
                        }
                        for (i, msg) in open.messages.iter().enumerate() {
                            let sebelumnya = i.checked_sub(1).map(|j| &open.messages[j]);
                            let hari = format::day_key(msg.timestamp, offset);
                            let hari_baru = sebelumnya
                                .is_none_or(|p| format::day_key(p.timestamp, offset) != hari);
                            if hari_baru {
                                ui.add_space(8.0);
                                ui.vertical_centered(|ui| {
                                    date_pill(
                                        ui,
                                        pal,
                                        &format::day_label(msg.timestamp, sekarang, offset),
                                    );
                                });
                            }
                            let awal_rangkaian = hari_baru
                                || sebelumnya.is_none_or(|p| {
                                    p.from_me != msg.from_me
                                        || names.nomor_jid(&p.sender).unwrap_or(&p.sender)
                                            != names.nomor_jid(&msg.sender).unwrap_or(&msg.sender)
                                });
                            ui.add_space(if awal_rangkaian { 12.0 } else { 2.0 });
                            let atas = ui.cursor().top();
                            chatview::message_row(
                                ui,
                                pal,
                                view,
                                names,
                                msg,
                                open.kind,
                                awal_rangkaian,
                                offset,
                            );
                            let baris = egui::Rect::from_x_y_ranges(
                                ui.max_rect().x_range(),
                                atas..=ui.cursor().top(),
                            );
                            if lompat_ke.as_deref() == Some(msg.id.as_str()) {
                                ui.scroll_to_rect(baris, Some(Align::Center));
                            }
                            if let Some((id, t)) = &sorot
                                && *id == msg.id
                            {
                                // Kilasan hijau yang memudar, seperti WhatsApp.
                                let alfa = 0.22 * (1.0 - t.clamp(0.0, 1.0));
                                ui.painter().rect_filled(
                                    baris.expand2(vec2(tepi, 2.0)),
                                    0.0,
                                    pal.accent.gamma_multiply(alfa),
                                );
                            }
                        }
                        ui.add_space(10.0);
                        if lompat {
                            ui.scroll_to_cursor(Some(Align::BOTTOM));
                        }
                    });
            });
        if minta_lama && let Some(open) = &self.state.open {
            self.command(Command::AmbilRiwayat {
                chat_id: open.id.clone(),
                terbaru: false,
            });
        }
    }

    fn composer(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let bisa_kirim = self.state.can_send();
        if !bisa_kirim {
            ui.label(
                RichText::new("Belum tersambung. Pesan baru bisa dikirim setelah tersambung.")
                    .size(12.5)
                    .color(pal.danger),
            );
        }
        let id = id_kotak_pesan();
        self.bilah_balas_edit(ui, pal);
        let fokus = ui.memory(|m| m.has_focus(id));
        let shift = ui.input(|i| i.modifiers.shift);
        // Enter mengirim; Shift+Enter membuat baris baru. Tombol dimakan sebelum
        // TextEdit melihatnya supaya tidak ikut menyisipkan baris kosong.
        let enter = fokus
            && !shift
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        let mut kirim = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tombol_lampiran = icon_button(ui, pal, 40.0, |p, c| {
                icons::attach(p, c, 24.0, pal.text_secondary)
            })
            .on_hover_text("Lampirkan");
            let mut pilih: Option<bool> = None;
            let mut polling = false;
            egui::Popup::menu(&tombol_lampiran).show(|ui| {
                let warna = ui.visuals().text_color();
                if ui
                    .button(theme::label_ikon(ikon::DOKUMEN, "Dokumen", warna))
                    .clicked()
                {
                    pilih = Some(false);
                }
                if ui
                    .button(theme::label_ikon(
                        ikon::KAMERA_GALERI,
                        "Foto & video",
                        warna,
                    ))
                    .clicked()
                {
                    pilih = Some(true);
                }
                if ui
                    .button(theme::label_ikon(ikon::POLLING, "Polling", warna))
                    .clicked()
                {
                    polling = true;
                }
            });
            if let Some(media) = pilih {
                self.buka_pemilih_berkas(media);
            }
            if polling && let Some(open) = &self.state.open {
                self.dialog_polling = Some(DialogPolling::baru(open.id.clone()));
            }
            let tombol_emoji = icon_button(ui, pal, 40.0, |p, c| {
                icons::emoji(p, c, 24.0, pal.text_secondary)
            })
            .on_hover_text("Emoji");
            egui::Popup::menu(&tombol_emoji)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if let Some(e) =
                        crate::emoji::pemilih(ui, pal, egui::Id::unique("pemilih-emoji-ketik"))
                    {
                        self.input.push_str(&e);
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                });

            let lebar_tombol = 44.0;
            egui::Frame::new()
                .fill(pal.input_bg)
                .corner_radius(22)
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - lebar_tombol - 8.0).max(120.0));
                    egui::ScrollArea::vertical()
                        .max_height(110.0)
                        .min_scrolled_height(0.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.input)
                                    .id(id)
                                    .frame(egui::Frame::NONE)
                                    .desired_rows(1)
                                    .desired_width(f32::INFINITY)
                                    .text_color(pal.text)
                                    .hint_text(
                                        RichText::new("Ketik pesan").color(pal.text_secondary),
                                    ),
                            );
                            self.kabari_mengetik();
                        });
                });

            let ada_isi = !self.input.trim().is_empty();
            let aktif = ada_isi && bisa_kirim;
            let resp = icon_button(ui, pal, 44.0, |p, c| {
                if ada_isi {
                    let warna = if aktif {
                        pal.accent
                    } else {
                        pal.text_secondary.gamma_multiply(0.5)
                    };
                    icons::send(p, c, 26.0, warna);
                } else {
                    icons::mic(p, c, 24.0, pal.text_secondary.gamma_multiply(0.5));
                }
            });
            if aktif && resp.clicked() {
                kirim = true;
            }
            if !ada_isi {
                resp.on_hover_text("Pesan suara belum tersedia");
            }
        });
        if kirim || (enter && bisa_kirim) {
            self.send_input();
            ui.memory_mut(|m| m.request_focus(id));
        }
    }

    /// Kutipan pesan yang dibalas, atau penanda "Edit pesan", di atas kotak ketik.
    fn bilah_balas_edit(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let (judul, isi, warna) = match (&self.balas, &self.edit) {
            (Some(m), _) => {
                let nama = if m.from_me {
                    "Anda".to_owned()
                } else {
                    crate::model::display_sender(m, &self.state.names)
                };
                (nama, m.preview(), theme::sender_color(&m.sender, pal.dark))
            }
            (None, Some(m)) => ("Edit pesan".to_owned(), m.text.clone(), pal.accent),
            (None, None) => return,
        };
        let mut tutup = ui.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Frame::new()
            .fill(pal.input_bg)
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (garis, _) = ui.allocate_exact_size(vec2(4.0, 36.0), Sense::hover());
                    ui.painter().rect_filled(garis, 2.0, warna);
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 40.0).max(60.0));
                        ui.label(
                            RichText::new(judul)
                                .font(theme::font_semibold(13.0))
                                .color(warna),
                        );
                        ui.add(
                            egui::Label::new(theme::job_teks(
                                &crate::model::preview_text(&isi, false),
                                theme::font(13.0),
                                pal.text_secondary,
                                f32::INFINITY,
                            ))
                            .truncate(),
                        );
                    });
                    if icon_button(ui, pal, 30.0, |p, c| {
                        icons::tutup(p, c, 20.0, pal.text_secondary)
                    })
                    .on_hover_text("Batal (Esc)")
                    .clicked()
                    {
                        tutup = true;
                    }
                });
            });
        ui.add_space(4.0);
        if tutup {
            if self.edit.take().is_some() {
                self.input.clear();
            }
            self.balas = None;
        }
    }

    // ----------------------------------------------------------------- logout

    fn logout_dialog(&mut self, ctx: &egui::Context, pal: &Palette) {
        if !self.confirm_logout {
            return;
        }
        let mut keluar = false;
        let mut batal = false;
        egui::Modal::new(egui::Id::unique(("dialog", "logout"))).show(ctx, |ui| {
            ui.set_max_width(ui.available_width().min(380.0));
            ui.label(
                RichText::new("Keluar dari akun?")
                    .font(theme::font_semibold(20.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Perangkat ini akan dicabut dari akun WhatsApp Anda. Sesi dan seluruh riwayat \
                     pesan yang tersimpan di komputer ini akan dihapus. Untuk memakai lagi, Anda \
                     perlu memindai kode QR dari awal.",
                )
                .color(pal.text_secondary),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("Keluar dan hapus data lokal").color(pal.danger))
                    .clicked()
                {
                    keluar = true;
                }
                if ui.button("Batal").clicked() {
                    batal = true;
                }
            });
        });
        if keluar {
            self.confirm_logout = false;
            self.command(Command::Logout);
        } else if batal {
            self.confirm_logout = false;
        }
    }
}

impl eframe::App for RustWaApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // Tema dari pengaturan (Ikuti Windows / Terang / Gelap).
        if self.tema_diterapkan != Some(self.lokal.tema) {
            use crate::pengaturan::Tema;
            ui.ctx().set_theme(match self.lokal.tema {
                Tema::Sistem => egui::ThemePreference::System,
                Tema::Terang => egui::ThemePreference::Light,
                Tema::Gelap => egui::ThemePreference::Dark,
            });
            self.tema_diterapkan = Some(self.lokal.tema);
        }
        // Samakan warna bilah judul Windows dengan tema (sekali, dan tiap tema berganti).
        let gelap = ui.visuals().dark_mode;
        if self.tema_bilah_judul != Some(gelap)
            && crate::titlebar::terapkan(frame, &Palette::of(gelap))
        {
            self.tema_bilah_judul = Some(gelap);
        }
        self.show(ui);
        self.gambar_toast(ui.ctx());
        // Jumlah chat belum dibaca di judul jendela (terlihat di taskbar).
        let belum = self.state.unread_chat_count();
        if self.judul_belum_dibaca != Some(belum) {
            self.judul_belum_dibaca = Some(belum);
            let judul = if belum > 0 {
                format!("RustWA ({belum})")
            } else {
                "RustWA".to_owned()
            };
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(judul));
        }
        // Cadangan bila ada kabar yang datang tanpa membangunkan UI.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}

impl Drop for RustWaApp {
    fn drop(&mut self) {
        if let Some(backend) = self.backend.take() {
            backend.shutdown(Duration::from_secs(10));
        }
    }
}

// --------------------------------------------------------------- komponen kecil

/// Tombol ikon bulat; `paint` menggambar ikon di tengahnya.
fn icon_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    ukuran: f32,
    paint: impl FnOnce(&egui::Painter, Pos2),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ukuran), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter()
            .circle_filled(rect.center(), ukuran / 2.0, pal.row_selected);
    }
    paint(ui.painter(), rect.center());
    resp
}

/// Tombol utama hijau.
fn primary_button(ui: &mut egui::Ui, pal: &Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .color(pal.on_accent)
                .font(theme::font_semibold(15.0)),
        )
        .fill(pal.accent)
        .corner_radius(20)
        .min_size(vec2(140.0, 38.0)),
    )
}

/// Chip filter di bawah kolom cari.
fn chip(ui: &mut egui::Ui, pal: &Palette, label: &str, terpilih: bool) -> egui::Response {
    let warna = if terpilih {
        pal.accent
    } else {
        pal.text_secondary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::font(14.0), warna);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter();
    if terpilih {
        painter.rect_filled(rect, 16.0, pal.accent_dark);
    } else {
        let isi = if resp.hovered() {
            pal.row_hover
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, 16.0, isi);
        painter.rect_stroke(
            rect,
            16.0,
            egui::Stroke::new(1.0, pal.divider),
            egui::StrokeKind::Inside,
        );
    }
    let pos = pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, warna);
    resp
}

/// Lencana hijau berisi angka.
fn badge(painter: &egui::Painter, pal: &Palette, pusat: Pos2, jumlah: u32) {
    let label = if jumlah > 99 {
        "99+".to_owned()
    } else {
        jumlah.to_string()
    };
    let galley = painter.layout_no_wrap(label, theme::font_semibold(11.5), pal.on_accent);
    let lebar = (galley.size().x + 10.0).max(20.0);
    let rect = egui::Rect::from_center_size(pusat, vec2(lebar, 20.0));
    painter.rect_filled(rect, 10.0, pal.accent);
    painter.galley(rect.center() - galley.size() / 2.0, galley, pal.on_accent);
}

/// Pil tanggal di tengah percakapan ("Hari ini", "Kemarin", ...).
/// Digambar manual supaya lebarnya pas dengan teks.
fn date_pill(ui: &mut egui::Ui, pal: &Palette, teks: &str) {
    let galley =
        ui.painter()
            .layout_no_wrap(teks.to_owned(), theme::font(12.5), pal.text_secondary);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(24.0, 10.0), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, pal.pill_bg);
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        pal.text_secondary,
    );
}

/// Satu baris di daftar chat. Mengembalikan respons klik.
#[allow(clippy::too_many_arguments)]
fn chat_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    view: &AvatarView,
    chat: &ChatSummary,
    names: &crate::model::NameBook,
    judul: &str,
    waktu: &str,
    terpilih: bool,
    mengetik: Option<&str>,
) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, TINGGI_BARIS_CHAT), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let isi = rect.shrink2(vec2(8.0, 1.0));
    if terpilih {
        ui.painter().rect_filled(isi, 10.0, pal.row_selected);
    } else if resp.hovered() {
        ui.painter().rect_filled(isi, 10.0, pal.row_hover);
    }

    view.gambar(
        ui,
        pos2(rect.left() + 20.0 + RADIUS_AVATAR, rect.center().y),
        RADIUS_AVATAR,
        &chat.id,
        chat.kind == ChatKind::Group,
        pal,
    );

    let kiri = rect.left() + 20.0 + RADIUS_AVATAR * 2.0 + 14.0;
    let kanan = rect.right() - 22.0;
    let belum_dibaca = crate::state::belum_dibaca(chat);
    let warna_waktu = if belum_dibaca {
        pal.accent
    } else {
        pal.text_secondary
    };

    let galley_waktu =
        ui.painter()
            .layout_no_wrap(waktu.to_owned(), theme::font(12.0), warna_waktu);
    let lebar_waktu = galley_waktu.size().x;
    ui.painter().galley(
        pos2(kanan - lebar_waktu, rect.top() + 15.0),
        galley_waktu,
        warna_waktu,
    );
    let galley_judul = satu_baris(
        ui,
        judul,
        theme::font(16.0),
        pal.text,
        kanan - kiri - lebar_waktu - 10.0,
    );
    ui.painter()
        .galley(pos2(kiri, rect.top() + 12.0), galley_judul, pal.text);

    // Ikon bisu dan sematan di kanan baris pratinjau, sebelum lencana.
    let bisu = chat.pengaturan.bisu(format::now_secs());
    let mut x_ikon = kanan - if belum_dibaca { 30.0 } else { 0.0 };
    let y_ikon = rect.top() + 48.0;
    for (aktif, gambar) in [
        (chat.pengaturan.disematkan > 0, icons::sematan as GambarIkon),
        (bisu, icons::bisu as GambarIkon),
    ] {
        if aktif {
            gambar(
                ui.painter(),
                pos2(x_ikon - 9.0, y_ikon),
                17.0,
                pal.text_secondary,
            );
            x_ikon -= 22.0;
        }
    }
    let ruang_lencana = kanan - x_ikon;
    let ada_pratinjau = !chat.preview.is_empty();
    let pratinjau = if ada_pratinjau {
        // Di grup, pesan terakhir kita diberi awalan "Anda:" (di chat pribadi cukup centang).
        if chat.last_from_me && chat.kind == ChatKind::Group {
            format!("Anda: {}", chatview::teks_sebutan(&chat.preview, names))
        } else {
            chatview::teks_sebutan(&chat.preview, names)
        }
    } else {
        "Belum ada pesan".to_owned()
    };
    // Centang status untuk pesan terakhir yang kita kirim.
    let ruang_centang = if ada_pratinjau && chat.last_from_me {
        21.0
    } else {
        0.0
    };
    if ruang_centang > 0.0 {
        chatview::gambar_centang(
            ui.painter(),
            pal,
            chat.last_status,
            pos2(kiri + 8.0, rect.top() + 48.0),
        );
    }
    // "sedang mengetik…" menggantikan pratinjau, berwarna hijau.
    let (pratinjau, warna_pratinjau, ruang_centang) = match mengetik {
        Some(t) => (t.to_owned(), pal.accent, 0.0),
        None => (pratinjau, pal.text_secondary, ruang_centang),
    };
    let galley_pratinjau = satu_baris(
        ui,
        &pratinjau,
        theme::font(14.0),
        warna_pratinjau,
        kanan - kiri - ruang_lencana - ruang_centang,
    );
    ui.painter().galley(
        pos2(kiri + ruang_centang, rect.top() + 39.0),
        galley_pratinjau,
        warna_pratinjau,
    );
    if belum_dibaca {
        // Chat yang dibisukan memakai lencana abu-abu, seperti WhatsApp.
        let pal_lencana = if bisu {
            Palette {
                accent: pal.text_secondary.gamma_multiply(0.8),
                ..*pal
            }
        } else {
            *pal
        };
        if chat.unread > 0 {
            badge(
                ui.painter(),
                &pal_lencana,
                pos2(kanan - 10.0, rect.top() + 48.0),
                chat.unread,
            );
        } else {
            // Ditandai belum dibaca: titik hijau tanpa angka.
            ui.painter().circle_filled(
                pos2(kanan - 10.0, rect.top() + 48.0),
                6.0,
                pal_lencana.accent,
            );
        }
    }
    resp
}

/// Pilihan menu ⋮ di header chat.
enum MenuHeader {
    Info,
    Cari,
    Berbintang,
    Riwayat(bool),
    Pilih,
    Atur(AksiChat),
    Kosongkan,
    Hapus,
    Ekspor,
    Tutup,
}

fn menu_header(ui: &mut egui::Ui, chat: Option<&ChatSummary>) -> Option<MenuHeader> {
    let warna = ui.visuals().text_color();
    let mut pilih = None;
    let grup = chat.is_some_and(|c| c.kind == ChatKind::Group);
    if ui
        .button(theme::label_ikon(
            ikon::PROFIL,
            if grup { "Info grup" } else { "Info kontak" },
            warna,
        ))
        .clicked()
    {
        pilih = Some(MenuHeader::Info);
    }
    if ui
        .button(theme::label_ikon(ikon::CARI, "Cari pesan", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Cari);
    }
    if ui
        .button(theme::label_ikon(ikon::BINTANG, "Pesan berbintang", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Berbintang);
    }
    ui.separator();
    if ui
        .button(theme::label_ikon(
            ikon::UNDUH,
            "Muat pesan lebih lama dari ponsel",
            warna,
        ))
        .clicked()
    {
        pilih = Some(MenuHeader::Riwayat(false));
    }
    if ui
        .button(theme::label_ikon(
            ikon::JAM,
            "Perbarui pesan dari ponsel",
            warna,
        ))
        .on_hover_text(
            "Meminta ulang pesan dari ponsel untuk melengkapi foto, stiker, dan \
             kutipan pada pesan yang tersimpan oleh versi lama.",
        )
        .clicked()
    {
        pilih = Some(MenuHeader::Riwayat(true));
    }
    if ui
        .button(theme::label_ikon(ikon::PILIH, "Pilih pesan", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Pilih);
    }
    if let Some(chat) = chat {
        ui.separator();
        if let Some(a) = menu_chat(ui, chat, format::now_secs()) {
            pilih = Some(MenuHeader::Atur(a));
        }
    }
    if ui
        .button(theme::label_ikon(ikon::EKSPOR, "Ekspor chat", warna))
        .on_hover_text("Simpan semua pesan chat ini sebagai berkas teks (.txt)")
        .clicked()
    {
        pilih = Some(MenuHeader::Ekspor);
    }
    ui.separator();
    if ui
        .button(theme::label_ikon(ikon::HAPUS, "Kosongkan chat", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Kosongkan);
    }
    if ui
        .button(theme::label_ikon(ikon::HAPUS, "Hapus chat", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Hapus);
    }
    if ui
        .button(theme::label_ikon(ikon::TUTUP, "Tutup chat", warna))
        .clicked()
    {
        pilih = Some(MenuHeader::Tutup);
    }
    pilih
}

/// Baris "Diarsipkan" di atas daftar chat.
fn baris_arsip(ui: &mut egui::Ui, pal: &Palette, belum_dibaca: usize) -> egui::Response {
    let lebar = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(lebar, 50.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let isi = rect.shrink2(vec2(8.0, 2.0));
    if resp.hovered() {
        ui.painter().rect_filled(isi, 10.0, pal.row_hover);
    }
    let p = ui.painter();
    icons::archive(
        p,
        pos2(rect.left() + 20.0 + RADIUS_AVATAR, rect.center().y),
        22.0,
        pal.accent,
    );
    let kiri = rect.left() + 20.0 + RADIUS_AVATAR * 2.0 + 14.0;
    p.text(
        pos2(kiri, rect.center().y),
        Align2::LEFT_CENTER,
        "Diarsipkan",
        theme::font(16.0),
        pal.text,
    );
    if belum_dibaca > 0 {
        p.text(
            pos2(rect.right() - 22.0, rect.center().y),
            Align2::RIGHT_CENTER,
            belum_dibaca.to_string(),
            theme::font(13.0),
            pal.accent,
        );
    }
    resp
}

/// Menu klik-kanan sebuah chat. Mengembalikan aksi yang dipilih.
fn menu_chat(ui: &mut egui::Ui, chat: &ChatSummary, sekarang: i64) -> Option<AksiChat> {
    let p = chat.pengaturan;
    let warna = ui.visuals().text_color();
    let mut aksi = None;
    if ui
        .button(theme::label_ikon(
            ikon::ARSIP,
            if p.diarsipkan {
                "Batalkan pengarsipan"
            } else {
                "Arsipkan chat"
            },
            warna,
        ))
        .clicked()
    {
        aksi = Some(AksiChat::Arsipkan(!p.diarsipkan));
    }
    if ui
        .button(theme::label_ikon(
            ikon::SEMATKAN,
            if p.disematkan > 0 {
                "Lepas sematan"
            } else {
                "Sematkan chat"
            },
            warna,
        ))
        .clicked()
    {
        aksi = Some(AksiChat::Sematkan(p.disematkan == 0));
    }
    if p.bisu(sekarang) {
        if ui
            .button(theme::label_ikon(ikon::BISU, "Bunyikan notifikasi", warna))
            .clicked()
        {
            aksi = Some(AksiChat::Bisukan(None));
        }
    } else {
        ui.menu_button(
            theme::label_ikon(ikon::BISU, "Bisukan notifikasi", warna),
            |ui| {
                for (label, detik) in [("8 jam", 8 * 3600), ("1 minggu", 7 * 86_400)] {
                    if ui.button(label).clicked() {
                        aksi = Some(AksiChat::Bisukan(Some(sekarang + detik)));
                    }
                }
                if ui.button("Selalu").clicked() {
                    aksi = Some(AksiChat::Bisukan(Some(-1)));
                }
            },
        );
    }
    if crate::state::belum_dibaca(chat) {
        if ui
            .button(theme::label_ikon(ikon::CHAT, "Tandai sudah dibaca", warna))
            .clicked()
        {
            aksi = Some(AksiChat::TandaiDibaca(true));
        }
    } else if ui
        .button(theme::label_ikon(ikon::CHAT, "Tandai belum dibaca", warna))
        .clicked()
    {
        aksi = Some(AksiChat::TandaiDibaca(false));
    }
    aksi
}

/// Avatar bulat kecil di rel (foto profil sendiri).
fn view_avatar(ui: &egui::Ui, view: &AvatarView, c: Pos2, jid: &str, pal: &Palette) {
    view.gambar(ui, c, 16.0, jid, false, pal);
}

/// Ukuran total berkas di sebuah folder (tidak rekursif).
fn ukuran_folder(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(Result::ok)
                .filter_map(|e| e.metadata().ok())
                .filter(|m| m.is_file())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// ID kotak ketik pesan (untuk fokus dari menu balas/edit).
fn id_kotak_pesan() -> egui::Id {
    egui::Id::unique(("kotak", "pesan"))
}

/// Membuka folder di pengelola berkas sistem (Explorer di Windows).
fn buka_folder(path: &Path) {
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let program = "xdg-open";
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        log::warn!("tidak bisa membuka folder: {e}");
    }
}

/// Teks satu baris yang dipotong dengan "…" bila melebihi lebar.
pub(crate) fn satu_baris(
    ui: &egui::Ui,
    teks: &str,
    font: egui::FontId,
    warna: Color32,
    lebar: f32,
) -> Arc<egui::Galley> {
    let mut job = theme::job_teks(teks, font, warna, lebar.max(10.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    ui.painter().layout_job(job)
}

#[cfg(test)]
// Tipe pustaka bertanda `non_exhaustive` tidak bisa dibuat dengan `..Default::default()`
// dari luar crate-nya, jadi uji mengisi bidangnya setelah `default()`.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::model::{ChatMessage, MessageStatus, NameSource};
    use crate::store::{NewMessage, Store};
    use std::sync::Mutex;

    fn app_uji() -> RustWaApp {
        let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().unwrap()));
        RustWaApp::new(store, None, None)
    }

    fn pesan(chat: &str, id: &str, ts: i64, text: &str, dari_saya: bool) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            chat_id: chat.into(),
            sender: if dari_saya { "me".into() } else { chat.into() },
            sender_name: None,
            from_me: dari_saya,
            text: text.into(),
            timestamp: ts,
            status: if dari_saya {
                MessageStatus::Terkirim
            } else {
                MessageStatus::Diterima
            },
            ..Default::default()
        }
    }

    /// Menjalankan satu frame tanpa jendela dan mengembalikan semua teks yang digambar.
    fn gambar_teks(app: &mut RustWaApp) -> Vec<String> {
        gambar_teks_tema(app, true)
    }

    fn gambar_teks_tema(app: &mut RustWaApp, gelap: bool) -> Vec<String> {
        let ctx = egui::Context::default();
        RustWaApp::setup(&ctx);
        ctx.set_theme(if gelap {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0)));
        let mut output = ctx.run_ui(raw, |ui| app.show(ui));
        // Tanpa penggambar sungguhan, tekstur tidak pernah diterapkan; buang dengan sengaja.
        output.textures_delta.clear();
        let mut teks = Vec::new();
        for clipped in &output.shapes {
            kumpulkan(&clipped.shape, &mut teks);
        }
        teks
    }

    fn kumpulkan(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            egui::Shape::Vec(list) => list.iter().for_each(|s| kumpulkan(s, out)),
            _ => {}
        }
    }

    fn ada(teks: &[String], potongan: &str) -> bool {
        teks.iter().any(|t| t.contains(potongan))
    }

    fn app_online_dengan_data() -> RustWaApp {
        let mut app = app_uji();
        {
            let mut store = lock_store(&app.store);
            for (chat, id, ts, teks, saya, pengirim, nama) in [
                (
                    "1203@g.us",
                    "1",
                    100,
                    "selamat pagi semua",
                    false,
                    "62822@s.whatsapp.net",
                    Some("Sari"),
                ),
                ("1203@g.us", "2", 200, "pagi juga", true, "me", None),
                (
                    "62811@s.whatsapp.net",
                    "3",
                    300,
                    "Rapat jam 9 ya",
                    false,
                    "62811@s.whatsapp.net",
                    None,
                ),
            ] {
                let mut m = pesan(chat, id, ts, teks, saya);
                m.sender = pengirim.into();
                m.sender_name = nama.map(str::to_owned);
                store
                    .insert_message(&NewMessage {
                        message: m,
                        kind: ChatKind::from_jid(chat).unwrap(),
                        read: saya,
                        media_proto: None,
                    })
                    .unwrap();
            }
            store
                .offer_name("1203@g.us", "Keluarga", NameSource::Resmi)
                .unwrap();
            store
                .offer_name("62811@s.whatsapp.net", "Budi Santoso", NameSource::Resmi)
                .unwrap();
        }
        app.reload_from_store();
        app.apply_event(BackendEvent::Ready { paired: true });
        app.apply_event(BackendEvent::Connected);
        app
    }

    #[test]
    fn panel_info_kontak_dan_grup_tampil_dengan_aksi() {
        let mut app = app_online_dengan_data();
        app.open_chat_by_id("62811@s.whatsapp.net");
        app.apply_event(BackendEvent::InfoChat(crate::model::InfoChat {
            chat_id: "62811@s.whatsapp.net".into(),
            info: Some("Sedang sibuk".into()),
            diblokir: Some(false),
            ..Default::default()
        }));
        app.buka_panel(PanelKanan::Info {
            media: Vec::new(),
            media_total: 0,
            bintang: 0,
        });
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Info kontak"));
        assert!(ada(&teks, "Sedang sibuk"));
        assert!(ada(&teks, "Blokir Budi Santoso"));
        assert!(ada(&teks, "Kosongkan chat"));
        // Grup: anggota, admin, dan subjudul header berisi nama anggota.
        app.apply_event(BackendEvent::Saya(vec!["62899@s.whatsapp.net".into()]));
        app.apply_event(BackendEvent::InfoChat(crate::model::InfoChat {
            chat_id: "1203@g.us".into(),
            anggota: vec![
                crate::model::AnggotaGrup {
                    jid: "62822@s.whatsapp.net".into(),
                    peran: crate::model::PeranAnggota::Admin,
                },
                crate::model::AnggotaGrup {
                    jid: "62899@s.whatsapp.net".into(),
                    peran: crate::model::PeranAnggota::Anggota,
                },
            ],
            ..Default::default()
        }));
        app.open_chat_by_id("1203@g.us");
        assert!(app.panel_kanan.is_none(), "panel ditutup saat ganti chat");
        app.buka_panel(PanelKanan::Info {
            media: Vec::new(),
            media_total: 0,
            bintang: 0,
        });
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Info grup"));
        assert!(ada(&teks, "2 anggota"));
        assert!(ada(&teks, "Admin grup"));
        assert!(ada(&teks, "Keluar grup"));
        assert!(ada(&teks, "Anda"));
    }

    #[test]
    fn cari_di_chat_lalu_lompat_ke_pesan_lama() {
        let mut app = app_uji();
        {
            let mut store = lock_store(&app.store);
            let budi = "62811@s.whatsapp.net";
            let mut batch = Vec::new();
            for i in 0..(BATAS_PESAN as i64 + 50) {
                let teks = if i == 3 { "kunci rahasia" } else { "isi biasa" };
                batch.push(NewMessage {
                    message: pesan(budi, &format!("m{i}"), 1000 + i, teks, false),
                    kind: ChatKind::Direct,
                    read: true,
                    media_proto: None,
                });
            }
            store.insert_batch(&batch).unwrap();
        }
        app.reload_from_store();
        app.apply_event(BackendEvent::Ready { paired: true });
        app.open_chat_by_id("62811@s.whatsapp.net");
        assert!(
            !app.state
                .open
                .as_ref()
                .unwrap()
                .messages
                .iter()
                .any(|m| m.id == "m3")
        );
        app.cari_di_chat("RAHASIA");
        let Some(PanelKanan::Cari { hasil, .. }) = &app.panel_kanan else {
            panic!("panel cari tidak terbuka");
        };
        assert_eq!(hasil.len(), 1);
        let target = hasil[0].clone();
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "1 pesan ditemukan"));
        app.lompat_ke_pesan(&target);
        let open = app.state.open.as_ref().unwrap();
        assert!(
            open.messages.iter().any(|m| m.id == "m3"),
            "pesan lama ikut dimuat"
        );
        assert_eq!(app.lompat_ke.as_deref(), Some("m3"));
        gambar_teks(&mut app);
        assert!(app.lompat_ke.is_none(), "lompatan dipakai sekali");
        assert!(app.sorot.is_some());
    }

    #[test]
    fn konfirmasi_hapus_chat_menutup_chat_yang_terbuka() {
        let mut app = app_online_dengan_data();
        app.open_chat_by_id("62811@s.whatsapp.net");
        app.konfirmasi = Some(Konfirmasi::Hapus {
            chat_id: "62811@s.whatsapp.net".into(),
            judul: "Budi Santoso".into(),
        });
        // Jendela modal baru tampil setelah frame pertama mengukur isinya.
        let ctx = egui::Context::default();
        RustWaApp::setup(&ctx);
        let mut teks = Vec::new();
        for _ in 0..2 {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0)));
            let mut output = ctx.run_ui(raw, |ui| app.show(ui));
            output.textures_delta.clear();
            teks.clear();
            for clipped in &output.shapes {
                kumpulkan(&clipped.shape, &mut teks);
            }
        }
        assert!(ada(&teks, "Hapus chat Budi Santoso?"));
        assert!(app.konfirmasi.is_some(), "menunggu jawaban");
    }

    #[test]
    fn dialog_polling_menyaring_pilihan_kosong_dan_kembar() {
        let mut d = DialogPolling::baru("1203@g.us".into());
        assert!(!d.bisa_dikirim());
        d.pertanyaan = "  Makan di mana? ".into();
        d.pilihan = vec![" Bakso ".into(), "".into(), "Bakso".into(), "Soto".into()];
        assert_eq!(d.pilihan_sah(), ["Bakso", "Soto"]);
        assert!(d.bisa_dikirim());
        d.pilihan = vec!["Bakso".into(), "Bakso".into()];
        assert!(!d.bisa_dikirim(), "dua pilihan sama dihitung satu");
    }

    #[test]
    fn polling_menampilkan_hasil_dan_mengirim_pilihan() {
        let mut app = app_online_dengan_data();
        {
            let store = lock_store(&app.store);
            let mut s = store;
            let mut p = pesan("1203@g.us", "p1", 400, "", false);
            p.sender = "62822@s.whatsapp.net".into();
            p.media = Some(Box::new(crate::model::InfoMedia {
                jenis: crate::model::JenisMedia::Polling,
                nama: Some("Makan di mana?".into()),
                detail: Some("Bakso\nSoto".into()),
                detik: 1,
                ..Default::default()
            }));
            s.insert_message(&NewMessage {
                message: p,
                kind: ChatKind::Group,
                read: true,
                media_proto: None,
            })
            .unwrap();
            s.set_suara(
                "1203@g.us",
                "p1",
                "62822@s.whatsapp.net",
                &["Soto".into()],
                5,
            )
            .unwrap();
        }
        app.open_chat_by_id("1203@g.us");
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Makan di mana?"));
        assert!(ada(&teks, "Pilih satu"));
        assert!(ada(&teks, "1 orang memilih"));
        let m = app
            .state
            .open
            .as_ref()
            .unwrap()
            .messages
            .iter()
            .find(|m| m.id == "p1")
            .unwrap()
            .clone();
        app.jalankan_aksi_pesan(
            &egui::Context::default(),
            AksiPesan::PilihPolling(m, vec!["Bakso".into()]),
        );
        let teks = gambar_teks(&mut app);
        assert!(
            ada(&teks, "2 orang memilih"),
            "pilihan sendiri langsung tampil"
        );
    }

    fn lampiran_uji(
        app: &mut RustWaApp,
        id: &str,
        jenis: JenisMedia,
        nama: Option<&str>,
    ) -> ChatMessage {
        let mut m = pesan("62811@s.whatsapp.net", id, 500, "", false);
        m.media = Some(Box::new(crate::model::InfoMedia {
            jenis,
            nama: nama.map(str::to_owned),
            detik: 1,
            ..Default::default()
        }));
        lock_store(&app.store)
            .insert_message(&NewMessage {
                message: m.clone(),
                kind: ChatKind::Direct,
                read: true,
                media_proto: None,
            })
            .unwrap();
        app.reload_from_store();
        m
    }

    fn data_uji(nama: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data")
            .join(nama)
    }

    #[test]
    fn penampil_menunggu_unduhan_lalu_membuka_pdf() {
        let mut app = app_online_dengan_data();
        let m = lampiran_uji(&mut app, "d1", JenisMedia::Dokumen, Some("laporan.pdf"));
        app.open_chat_by_id("62811@s.whatsapp.net");
        app.lihat_media(m.clone());
        let p = app.penampil.as_ref().unwrap();
        assert!(p.isi.memuat());
        assert!(p.daftar.is_empty(), "dokumen tanpa galeri");
        assert!(
            matches!(
                app.media.get(&(m.chat_id.clone(), m.id.clone())),
                Some(MediaSlot::Menunggu)
            ),
            "unduhan diminta"
        );
        let ctx = egui::Context::default();
        app.terima_media(
            &ctx,
            m.chat_id.clone(),
            m.id.clone(),
            HasilMedia::Berkas(data_uji("dokumen.pdf")),
        );
        // Area di atas aplikasi baru tampil setelah frame pertama mengukurnya.
        let ctx_ui = egui::Context::default();
        RustWaApp::setup(&ctx_ui);
        let mut teks = Vec::new();
        for _ in 0..2 {
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0)));
            let mut output = ctx_ui.run_ui(raw, |ui| app.show(ui));
            output.textures_delta.clear();
            teks.clear();
            for clipped in &output.shapes {
                kumpulkan(&clipped.shape, &mut teks);
            }
        }
        assert!(matches!(
            app.penampil.as_ref().unwrap().isi,
            crate::penampil::IsiPenampil::Pdf(_)
        ));
        assert!(ada(&teks, "2 halaman"), "{teks:?}");
        app.jalankan_aksi_penampil(&ctx, crate::penampil::AksiPenampil::Tutup);
        assert!(app.penampil.is_none());
    }

    #[test]
    fn penampil_foto_punya_galeri_dan_bisa_pindah() {
        let mut app = app_online_dengan_data();
        let a = lampiran_uji(&mut app, "f1", JenisMedia::Gambar, None);
        let mut b = pesan("62811@s.whatsapp.net", "f2", 600, "", false);
        b.media = a.media.clone();
        lock_store(&app.store)
            .insert_message(&NewMessage {
                message: b.clone(),
                kind: ChatKind::Direct,
                read: true,
                media_proto: None,
            })
            .unwrap();
        app.open_chat_by_id("62811@s.whatsapp.net");
        app.lihat_media(a.clone());
        let ids: Vec<_> = app
            .penampil
            .as_ref()
            .unwrap()
            .daftar
            .iter()
            .map(|m| m.id.clone())
            .collect();
        assert_eq!(ids, ["f1", "f2"], "lama ke baru");
        let ctx = egui::Context::default();
        app.jalankan_aksi_penampil(&ctx, crate::penampil::AksiPenampil::Ke(Box::new(b)));
        assert_eq!(app.penampil.as_ref().unwrap().msg.id, "f2");
        // Gagal diunduh: tampil galat, coba lagi meminta ulang.
        app.terima_media(
            &ctx,
            a.chat_id.clone(),
            "f2".into(),
            HasilMedia::Gagal("putus".into()),
        );
        gambar_teks(&mut app);
        assert!(matches!(
            app.penampil.as_ref().unwrap().isi,
            crate::penampil::IsiPenampil::Gagal(_)
        ));
        app.jalankan_aksi_penampil(&ctx, crate::penampil::AksiPenampil::CobaLagi);
        assert!(app.penampil.as_ref().unwrap().isi.memuat());
    }

    #[test]
    fn pesan_suara_diunduh_lalu_didekode_dengan_gelombang() {
        let mut app = app_online_dengan_data();
        let m = lampiran_uji(&mut app, "v1", JenisMedia::PesanSuara, None);
        app.open_chat_by_id("62811@s.whatsapp.net");
        app.putar_audio(m.clone());
        gambar_teks(&mut app);
        assert!(app.status_audio().unwrap().memuat);
        assert!(matches!(
            app.media.get(&(m.chat_id.clone(), m.id.clone())),
            Some(MediaSlot::Menunggu)
        ));
        let ctx = egui::Context::default();
        app.terima_media(
            &ctx,
            m.chat_id.clone(),
            m.id.clone(),
            HasilMedia::Berkas(data_uji("suara.ogg")),
        );
        let batas = Instant::now();
        while app.audio.as_ref().unwrap().pcm.is_none() && batas.elapsed().as_secs() < 20 {
            gambar_teks(&mut app);
            std::thread::sleep(Duration::from_millis(5));
        }
        let st = app.status_audio().unwrap();
        assert!(!st.memuat);
        assert!((st.durasi - 1.0).abs() < 0.05);
        assert_eq!(st.gelombang.len(), 64);
        // Kecepatan berputar 1× → 1,5× → 2× → 1×.
        for k in [1.5, 2.0, 1.0] {
            app.jalankan_aksi_pesan(&ctx, AksiPesan::KecepatanAudio);
            assert_eq!(app.kecepatan_audio, k);
        }
    }

    #[test]
    fn halaman_tampilan_dan_kaca_tanpa_gpu() {
        let mut app = app_online_dengan_data();
        app.atur_lokal(|l| l.kaca.aktif = true);
        assert!(
            !app.kaca_aktif(),
            "tanpa format layar wgpu, kaca tidak dipakai"
        );
        app.set_bagian_pengaturan(BagianPengaturan::Tampilan);
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Warna aksen"));
        assert!(ada(&teks, "Wallpaper"));
        assert!(ada(&teks, "Ukuran tampilan"));
        // Skala diterapkan ke konteks (aksen dibiarkan bawaan: aksen bersifat
        // global dan uji lain berjalan bersamaan).
        app.atur_lokal(|l| l.skala = 125);
        let ctx = egui::Context::default();
        app.terapkan_tampilan(&ctx);
        // egui menerapkan zoom pada frame berikutnya.
        assert_eq!(app.zoom_diterapkan, Some(1.25));
    }

    #[test]
    fn layar_awal_menampilkan_persiapan() {
        let mut app = app_uji();
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Tautkan perangkat ini"));
        assert!(ada(&teks, "Menyiapkan"));
        assert!(ada(&teks, "tidak resmi"));
    }

    #[test]
    fn menunggu_lama_menampilkan_petunjuk_dan_tombol_coba_lagi() {
        let mut app = app_uji();
        app.set_data_dir(PathBuf::from("/data/RustWA"));
        app.state.apply(BackendEvent::Ready { paired: false });
        // Baru menunggu sebentar: belum ada petunjuk.
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Menunggu kode QR"));
        assert!(!ada(&teks, "server belum menjawab"));
        // Sudah lama: petunjuk, tombol, dan lokasi log tampil.
        app.set_waiting_for(Duration::from_secs(30));
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "server belum menjawab") || ada(&teks, "Koneksi ke WhatsApp gagal"));
        assert!(ada(&teks, "Coba lagi"));
        assert!(ada(&teks, "Buka folder log"));
        assert!(ada(&teks, "rustwa.log"));
    }

    #[test]
    fn layar_penautan_menampilkan_kode_qr_dan_langkah() {
        let mut app = app_uji();
        app.state.apply(BackendEvent::Ready { paired: false });
        app.state.apply(BackendEvent::Qr {
            code: "2@contoh-muatan-qr".into(),
        });
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Perangkat Tertaut"));
        assert!(ada(&teks, "pindai kode"));
        let (_, modul) = app.qr.as_ref().expect("QR harus dihitung");
        assert!(modul.is_some());
    }

    #[test]
    fn layar_penautan_qr_kedaluwarsa_dan_galat() {
        let mut app = app_uji();
        app.state.apply(BackendEvent::Ready { paired: false });
        app.state.apply(BackendEvent::QrExpired);
        assert!(ada(&gambar_teks(&mut app), "kedaluwarsa"));
        app.state
            .apply(BackendEvent::Fatal("Database rusak".into()));
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Database rusak"));
        assert!(ada(&teks, "Coba lagi"));
    }

    #[test]
    fn layar_utama_menampilkan_daftar_chat_filter_dan_pratinjau() {
        let mut app = app_online_dengan_data();
        for gelap in [true, false] {
            let teks = gambar_teks_tema(&mut app, gelap);
            assert!(ada(&teks, "Chat"), "judul daftar");
            assert!(ada(&teks, "Budi Santoso"));
            assert!(ada(&teks, "Rapat jam 9 ya"));
            assert!(ada(&teks, "Keluarga"));
            assert!(ada(&teks, "Anda: pagi juga"));
            assert!(ada(&teks, "Semua"));
            assert!(ada(&teks, "Belum dibaca 2"), "dua chat belum dibaca");
            assert!(ada(&teks, "Grup"));
            assert!(ada(&teks, "Pilih chat"));
            assert!(
                !ada(&teks, "Menyambung"),
                "tidak ada pita status saat online"
            );
        }
    }

    #[test]
    fn pita_status_muncul_saat_belum_tersambung() {
        let mut app = app_online_dengan_data();
        app.apply_event(BackendEvent::Disconnected);
        assert!(ada(&gambar_teks(&mut app), "Terputus"));
        app.apply_event(BackendEvent::Connected);
        app.apply_event(BackendEvent::HistoryProgress(40));
        assert!(ada(&gambar_teks(&mut app), "Menyinkronkan riwayat… 40%"));
    }

    #[test]
    fn penyaring_mengubah_isi_daftar() {
        let mut app = app_online_dengan_data();
        app.set_filter(ChatFilter::Grup);
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Keluarga"));
        assert!(!ada(&teks, "Budi Santoso"));
        app.set_filter(ChatFilter::BelumDibaca);
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Budi Santoso"));
        app.search = "tidak ada yang cocok".into();
        assert!(ada(&gambar_teks(&mut app), "Tidak ada chat yang cocok"));
    }

    #[test]
    fn semua_jenis_gelembung_tampil_tanpa_panik_dengan_tanda_yang_benar() {
        use crate::model::Quote;
        let mut app = app_online_dengan_data();
        {
            let mut store = lock_store(&app.store);
            let chat = "62811@s.whatsapp.net";
            let mut tambah =
                |id: &str, ts: i64, teks: &str, saya: bool, ubah: &dyn Fn(&mut ChatMessage)| {
                    let mut m = pesan(chat, id, ts, teks, saya);
                    ubah(&mut m);
                    store
                        .insert_message(&NewMessage {
                            message: m,
                            kind: ChatKind::Direct,
                            read: true,
                            media_proto: None,
                        })
                        .unwrap();
                };
            tambah("t1", 1000, "balasan saya", true, &|m| {
                m.quote = Some(Quote {
                    sender: "62811@s.whatsapp.net".into(),
                    text: "pertanyaan awal".into(),
                });
                m.status = MessageStatus::Dibaca;
            });
            tambah("t2", 1001, "kabar dari grup", false, &|m| {
                m.forwarded = true
            });
            tambah("t3", 1002, "", false, &|m| m.deleted = true);
            tambah("t4", 1003, "anda hapus", true, &|m| m.deleted = true);
            tambah("t5", 1004, "sudah *diperbaiki* ya", true, &|m| {
                m.edited = true;
                m.status = MessageStatus::Sampai;
            });
            tambah("t6", 1005, "cek https://contoh.com/a_b ya", false, &|_| {});
            tambah("t7", 1006, "gagal kirim", true, &|m| {
                m.status = MessageStatus::Gagal
            });
            tambah("t8", 1007, "masih jalan", true, &|m| {
                m.status = MessageStatus::Mengirim
            });
        }
        app.reload_from_store();
        app.open_chat_by_id("62811@s.whatsapp.net");
        for gelap in [true, false] {
            let teks = gambar_teks_tema(&mut app, gelap);
            assert!(ada(&teks, "balasan saya"));
            assert!(ada(&teks, "pertanyaan awal"), "isi kutipan tampil");
            assert!(ada(&teks, "Diteruskan"));
            assert!(ada(&teks, "Pesan ini telah dihapus"));
            assert!(ada(&teks, "Anda menghapus pesan ini"));
            assert!(ada(&teks, "Diedit"));
            assert!(
                ada(&teks, "https://contoh.com/a_b"),
                "tautan utuh, tidak terpecah oleh garis bawah"
            );
        }
    }

    #[test]
    fn pratinjau_grup_pesan_sendiri_diberi_awalan_anda_dan_chat_pribadi_tidak() {
        let mut app = app_online_dengan_data();
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Anda: pagi juga"), "grup: awalan Anda");
        // Chat pribadi terakhir dari lawan bicara: tanpa awalan.
        assert!(ada(&teks, "Rapat jam 9 ya"));
        assert!(!ada(&teks, "Anda: Rapat"));
    }

    fn png_uji() -> Vec<u8> {
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            16,
            16,
            image::Rgba([200, 80, 40, 255]),
        ))
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .unwrap();
        buf
    }

    #[test]
    fn daftar_chat_meminta_foto_untuk_baris_yang_terlihat_sekali_saja() {
        let mut app = app_online_dengan_data();
        gambar_teks(&mut app);
        let diminta: Vec<&String> = app
            .avatars
            .iter()
            .filter(|(_, s)| matches!(s, AvatarSlot::Menunggu))
            .map(|(j, _)| j)
            .collect();
        assert!(diminta.iter().any(|j| j.as_str() == "1203@g.us"));
        assert!(diminta.iter().any(|j| j.as_str() == "62811@s.whatsapp.net"));
        // Frame berikutnya tidak meminta lagi (sudah berstatus menunggu).
        let jumlah = app.avatars.len();
        gambar_teks(&mut app);
        assert_eq!(app.avatars.len(), jumlah);
    }

    #[test]
    fn foto_yang_diterima_menjadi_tekstur_dan_yang_rusak_menjadi_kosong() {
        let ctx = egui::Context::default();
        let mut app = app_online_dengan_data();
        app.terima_foto(&ctx, "62811@s.whatsapp.net".into(), &png_uji());
        assert!(matches!(
            app.avatars.get("62811@s.whatsapp.net"),
            Some(AvatarSlot::Tekstur(_))
        ));
        app.terima_foto(&ctx, "1203@g.us".into(), b"bukan gambar");
        assert!(matches!(
            app.avatars.get("1203@g.us"),
            Some(AvatarSlot::Kosong)
        ));
        // Dengan foto di tangan, layar tetap tergambar tanpa panik (chat terbuka juga).
        app.open_chat_by_id("62811@s.whatsapp.net");
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Budi Santoso"));
    }

    #[test]
    fn rel_menampilkan_tab_lain_sebagai_tidak_tersedia() {
        // Tooltip hanya muncul saat dihover, jadi yang diperiksa: rel tergambar tanpa panik
        // dan layar tetap berisi daftar chat.
        let mut app = app_online_dengan_data();
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Chat"));
    }

    #[test]
    fn membuka_chat_menampilkan_header_pesan_dan_nama_pengirim_grup() {
        let mut app = app_online_dengan_data();
        app.open_chat_by_id("1203@g.us");
        for gelap in [true, false] {
            let teks = gambar_teks_tema(&mut app, gelap);
            assert!(ada(&teks, "Keluarga"));
            assert!(ada(&teks, "selamat pagi semua"));
            assert!(ada(&teks, "pagi juga"));
            assert!(ada(&teks, "Sari"), "nama pengirim grup tampil");
            assert!(ada(&teks, "Ketik pesan"));
            assert!(ada(&teks, "Grup"), "subjudul header");
        }
        assert!(
            app.state
                .chats
                .iter()
                .find(|c| c.id == "1203@g.us")
                .unwrap()
                .unread
                == 0
        );
    }

    #[test]
    fn header_chat_pribadi_menampilkan_nomor_bila_nama_diketahui() {
        let mut app = app_online_dengan_data();
        app.open_chat_by_id("62811@s.whatsapp.net");
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "+62 811"));
        assert!(ada(&teks, "Rapat jam 9 ya"));
    }

    #[test]
    fn pesan_panjang_dan_banyak_baris_tidak_membuat_panik() {
        let mut app = app_online_dengan_data();
        {
            let mut store = lock_store(&app.store);
            let panjang = "kata ".repeat(300);
            let lima_ratus_x = "x".repeat(500);
            let isi = [
                panjang.as_str(),
                "a",
                "baris1\nbaris2\n\nbaris4",
                "😀😀😀 emoji",
                lima_ratus_x.as_str(),
            ];
            for (i, teks) in isi.iter().enumerate() {
                store
                    .insert_message(&NewMessage {
                        message: pesan(
                            "62811@s.whatsapp.net",
                            &format!("p{i}"),
                            1000 + i as i64,
                            teks,
                            i % 2 == 0,
                        ),
                        kind: ChatKind::Direct,
                        read: true,
                        media_proto: None,
                    })
                    .unwrap();
            }
        }
        app.reload_from_store();
        app.open_chat_by_id("62811@s.whatsapp.net");
        // Frame pertama menampilkan bagian atas riwayat; yang penting tidak panik.
        let teks = gambar_teks(&mut app);
        assert!(ada(&teks, "Rapat jam 9 ya"));
    }

    #[test]
    fn menandai_dibaca_tersimpan_di_database_saat_chat_dibuka() {
        let mut app = app_uji();
        {
            let mut store = lock_store(&app.store);
            store
                .insert_message(&NewMessage {
                    message: pesan("62811@s.whatsapp.net", "a", 10, "halo", false),
                    kind: ChatKind::Direct,
                    read: false,
                    media_proto: None,
                })
                .unwrap();
        }
        app.reload_from_store();
        assert_eq!(app.state.chats[0].unread, 1);
        let chat = app.state.chats[0].clone();
        app.open_chat(&chat);
        assert_eq!(lock_store(&app.store).load_chats().unwrap()[0].unread, 0);
    }

    #[test]
    fn galat_awal_tampil_di_layar_penautan() {
        let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().unwrap()));
        let mut app = RustWaApp::new(store, None, Some("Folder data tidak bisa dibuat".into()));
        assert!(ada(&gambar_teks(&mut app), "Folder data tidak bisa dibuat"));
    }
}
