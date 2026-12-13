//! Tampilan (egui), bergaya WhatsApp Desktop. Tipis: semua aturan ada di
//! [`crate::state`] dan [`crate::store`]; di sini hanya menggambar dan
//! meneruskan klik pengguna.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use eframe::egui::epaint::PathShape;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Pos2, RichText, Sense, Vec2, pos2, vec2,
};

use crate::backend::Backend;
use crate::diag;
use crate::events::{BackendEvent, Command};
use crate::format;
use crate::icons;
use crate::model::{
    ChatKind, ChatMessage, ChatSummary, MessageStatus, NameBook, display_sender, jid_user,
};
use crate::qr::{QrModules, ZONA_TENANG};
use crate::state::{AppState, ChatFilter, Effect, Phase};
use crate::store::{SharedStore, lock_store};
use crate::theme::{self, Palette};

/// Ikon aplikasi (RGBA mentah 128x128), dipakai jendela dan layar penautan.
pub const IKON_RGBA: &[u8] = include_bytes!("../assets/icon-128.rgba");
pub const IKON_UKURAN: u32 = 128;

/// Jumlah pesan terakhir yang dimuat saat membuka chat.
pub const BATAS_PESAN: usize = 500;

const LEBAR_REL: f32 = 64.0;
const TINGGI_BARIS_CHAT: f32 = 72.0;
const RADIUS_AVATAR: f32 = 24.0;

pub struct ObrolanApp {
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
}

impl ObrolanApp {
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

    pub fn set_filter(&mut self, filter: ChatFilter) {
        self.filter = filter;
    }

    /// Folder data aplikasi (tempat `obrolan.log`), untuk tombol "Buka folder log".
    pub fn set_data_dir(&mut self, dir: PathBuf) {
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
    }

    fn run_effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::MarkRead(chat_id) => {
                    if let Err(e) = lock_store(&self.store).mark_read(&chat_id) {
                        log::warn!("gagal menandai dibaca: {e}");
                    }
                }
                Effect::Reload => self.reload_from_store(),
            }
        }
    }

    /// Mengambil semua kabar yang menunggu dari backend.
    pub fn pump(&mut self) {
        loop {
            let event = match &self.backend {
                Some(backend) => backend.events.try_recv(),
                None => return,
            };
            match event {
                Ok(event) => {
                    let pesan_keluar = matches!(
                        &event,
                        BackendEvent::Message { message, .. } if message.from_me
                    );
                    let efek = self.state.apply(event);
                    self.run_effects(efek);
                    if pesan_keluar {
                        self.jump_to_bottom = true;
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.backend = None;
                    self.state.apply(BackendEvent::Fatal(
                        "Proses latar belakang berhenti tak terduga. Tutup lalu buka lagi aplikasi."
                            .into(),
                    ));
                    return;
                }
            }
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
        let efek = self.state.open_chat(chat.id.clone(), chat.kind, messages);
        self.run_effects(vec![efek]);
        self.jump_to_bottom = true;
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
        self.command(Command::SendText { chat_id, text });
        self.input.clear();
        self.jump_to_bottom = true;
    }

    /// Seluruh tampilan. Dipisah dari `eframe::App::ui` agar bisa diuji tanpa jendela.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.pump();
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
        let pal = Palette::of(ui.visuals().dark_mode);
        if self.state.paired {
            self.main_screen(ui, &pal);
        } else {
            self.pairing_screen(ui, &pal);
        }
        self.logout_dialog(ui.ctx(), &pal);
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
                                RichText::new("Obrolan · klien WhatsApp tidak resmi untuk belajar")
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(18.0);

                            match &phase {
                                Phase::Pairing { qr: Some(code), .. } => {
                                    self.draw_qr(ui, code, 280.0);
                                    ui.add_space(16.0);
                                    Self::pairing_steps(ui, pal);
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
                            ui.set_max_width(520.0);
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
            ui.set_max_width(520.0);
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
                    RichText::new(format!("Log: {}", dir.join("obrolan.log").display()))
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

    fn main_screen(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        egui::Panel::left("rel")
            .exact_size(LEBAR_REL)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(pal.rail))
            .show(ui, |ui| self.rail(ui, pal));
        egui::Panel::left("daftar_chat")
            .resizable(true)
            .default_size(400.0)
            .size_range(300.0..=520.0)
            .frame(egui::Frame::new().fill(pal.list_bg))
            .show(ui, |ui| self.chat_list(ui, pal));
        if self.state.open.is_some() {
            egui::Panel::top("header_chat")
                .exact_size(60.0)
                .resizable(false)
                .frame(egui::Frame::new().fill(pal.header_bg))
                .show(ui, |ui| self.chat_header(ui, pal));
            egui::Panel::bottom("kotak_ketik")
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.composer_bg)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| self.composer(ui, pal));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.chat_bg))
            .show(ui, |ui| self.conversation(ui, pal));
    }

    /// Rel navigasi sempit di kiri: chat (aktif) dan keluar.
    fn rail(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let area = ui.max_rect();
        ui.allocate_rect(area, Sense::hover());
        let belum_dibaca = self.state.unread_chat_count();

        // Tombol chat (selalu aktif karena hanya ada satu layar).
        let tombol = egui::Rect::from_center_size(
            pos2(area.center().x, area.top() + 38.0),
            vec2(44.0, 44.0),
        );
        ui.painter().rect_filled(tombol, 22.0, pal.row_selected);
        icons::chat(
            ui.painter(),
            tombol.center(),
            24.0,
            pal.text,
            pal.row_selected,
        );
        if belum_dibaca > 0 {
            badge(
                ui.painter(),
                pal,
                pos2(tombol.right() - 2.0, tombol.top() + 4.0),
                belum_dibaca as u32,
            );
        }

        // Tombol keluar di bawah.
        let bawah = egui::Rect::from_center_size(
            pos2(area.center().x, area.bottom() - 38.0),
            vec2(44.0, 44.0),
        );
        let resp = ui
            .interact(bawah, egui::Id::unique(("rel", "keluar")), Sense::click())
            .on_hover_text("Keluar (logout)")
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() {
            ui.painter().rect_filled(bawah, 22.0, pal.row_selected);
        }
        icons::logout(ui.painter(), bawah.center(), 24.0, pal.text_secondary);
        if resp.clicked() {
            self.confirm_logout = true;
        }
    }

    fn chat_list(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let mut mau_keluar = false;
        egui::Frame::new()
            .inner_margin(Margin::symmetric(16, 0))
            .show(ui, |ui| {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Chat")
                            .font(theme::font_semibold(24.0))
                            .color(pal.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let resp = icon_button(ui, pal, 36.0, |p, c| {
                            icons::dots_vertical(p, c, 22.0, pal.text_secondary)
                        })
                        .on_hover_text("Menu");
                        egui::Popup::menu(&resp).show(|ui| {
                            if ui.button("Keluar (logout)").clicked() {
                                mau_keluar = true;
                            }
                        });
                    });
                });
                ui.add_space(8.0);
                self.status_banner(ui, pal);
                self.search_box(ui, pal);
                ui.add_space(8.0);
                self.filter_chips(ui, pal);
                ui.add_space(6.0);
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
        let mut dipilih: Option<ChatSummary> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, TINGGI_BARIS_CHAT, daftar.len(), |ui, rentang| {
                for chat in &daftar[rentang] {
                    let judul = self.state.title_of(&chat.id, chat.kind);
                    let terpilih = dibuka.as_deref() == Some(chat.id.as_str());
                    let waktu = format::chat_list_time(chat.last_timestamp, sekarang, offset);
                    if chat_row(ui, pal, chat, &judul, &waktu, terpilih).clicked() {
                        dipilih = Some(chat.clone());
                    }
                }
            });
        if let Some(chat) = dipilih {
            self.open_chat(&chat);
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
            .fill(pal.input_bg)
            .corner_radius(20)
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 24.0), Sense::hover());
                    icons::search(ui.painter(), rect.center(), 18.0, pal.text_secondary);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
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

    fn chat_header(&self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(open) = &self.state.open else {
            return;
        };
        let judul = self.state.title_of(&open.id, open.kind);
        let anak = match open.kind {
            ChatKind::Group => Some("Grup".to_owned()),
            ChatKind::Direct if open.id.ends_with("@s.whatsapp.net") => {
                let nomor = format!("+{}", jid_user(&open.id));
                (nomor != judul).then_some(nomor)
            }
            ChatKind::Direct => None,
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let (bg, fg) = theme::avatar_colors(&open.id, pal.dark);
        icons::avatar(
            &painter,
            pos2(rect.left() + 16.0 + 20.0, rect.center().y),
            20.0,
            bg,
            fg,
            open.kind == ChatKind::Group,
        );
        let x = rect.left() + 16.0 + 40.0 + 14.0;
        let lebar = rect.right() - x - 16.0;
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
            let g = satu_baris(ui, &anak, theme::font(13.0), pal.text_secondary, lebar);
            painter.galley(
                pos2(x, rect.center().y + y_anak - g.size().y / 2.0),
                g,
                pal.text_secondary,
            );
        }
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0, pal.divider),
        );
    }

    fn conversation(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        theme::paint_doodles(&ui.painter_at(ui.max_rect()), ui.max_rect(), pal.doodle);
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
        let Some(open) = &self.state.open else {
            return;
        };
        let names = &self.state.names;
        egui::Frame::new()
            .inner_margin(Margin::symmetric(18, 0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.add_space(8.0);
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
                                    p.from_me != msg.from_me || p.sender != msg.sender
                                });
                            ui.add_space(if awal_rangkaian { 8.0 } else { 2.0 });
                            message_row(ui, pal, names, msg, open.kind, awal_rangkaian, offset);
                        }
                        ui.add_space(10.0);
                        if lompat {
                            ui.scroll_to_cursor(Some(Align::BOTTOM));
                        }
                    });
            });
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
        let id = egui::Id::unique(("kotak", "pesan"));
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
            // Lampiran dan emoji belum tersedia: tampil redup agar tata letaknya sama.
            let redup = pal.text_secondary.gamma_multiply(0.5);
            icon_button(ui, pal, 40.0, |p, c| icons::attach(p, c, 24.0, redup))
                .on_hover_text("Lampiran belum tersedia");
            icon_button(ui, pal, 40.0, |p, c| icons::emoji(p, c, 24.0, redup))
                .on_hover_text("Emoji belum tersedia");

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

    // ----------------------------------------------------------------- logout

    fn logout_dialog(&mut self, ctx: &egui::Context, pal: &Palette) {
        if !self.confirm_logout {
            return;
        }
        let mut keluar = false;
        let mut batal = false;
        egui::Modal::new(egui::Id::unique(("dialog", "logout"))).show(ctx, |ui| {
            ui.set_max_width(380.0);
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

impl eframe::App for ObrolanApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
        // Cadangan bila ada kabar yang datang tanpa membangunkan UI.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}

impl Drop for ObrolanApp {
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
fn chat_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    chat: &ChatSummary,
    judul: &str,
    waktu: &str,
    terpilih: bool,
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

    let (bg, fg) = theme::avatar_colors(&chat.id, pal.dark);
    icons::avatar(
        ui.painter(),
        pos2(rect.left() + 20.0 + RADIUS_AVATAR, rect.center().y),
        RADIUS_AVATAR,
        bg,
        fg,
        chat.kind == ChatKind::Group,
    );

    let kiri = rect.left() + 20.0 + RADIUS_AVATAR * 2.0 + 14.0;
    let kanan = rect.right() - 22.0;
    let belum_dibaca = chat.unread > 0;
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

    let ruang_lencana = if belum_dibaca { 34.0 } else { 0.0 };
    let pratinjau = if chat.preview.is_empty() {
        "Belum ada pesan"
    } else {
        chat.preview.as_str()
    };
    let galley_pratinjau = satu_baris(
        ui,
        pratinjau,
        theme::font(14.0),
        pal.text_secondary,
        kanan - kiri - ruang_lencana,
    );
    ui.painter().galley(
        pos2(kiri, rect.top() + 39.0),
        galley_pratinjau,
        pal.text_secondary,
    );
    if belum_dibaca {
        badge(
            ui.painter(),
            pal,
            pos2(kanan - 10.0, rect.top() + 48.0),
            chat.unread,
        );
    }
    resp
}

/// Satu pesan di percakapan: gelembung, plus avatar pengirim di grup.
fn message_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    names: &NameBook,
    msg: &ChatMessage,
    kind: ChatKind,
    awal: bool,
    offset: i32,
) {
    let grup_masuk = kind == ChatKind::Group && !msg.from_me;
    let slot_avatar = if grup_masuk { 36.0 } else { 0.0 };
    let maks = ((ui.available_width() - slot_avatar) * 0.78).clamp(200.0, 640.0);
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
                    let (bg, fg) = theme::avatar_colors(&msg.sender, pal.dark);
                    icons::avatar(ui.painter(), rect.center(), 14.0, bg, fg, false);
                }
            }
            bubble(ui, pal, names, msg, kind, awal, offset, maks);
        });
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

    // Ukur dulu agar tahu apakah jam muat di baris terakhir.
    let font_isi = theme::font(14.5);
    let galley = ui
        .painter()
        .layout(msg.text.clone(), font_isi.clone(), pal.text, maks_dalam);
    let galley_jam = ui.painter().layout_no_wrap(
        format::clock(msg.timestamp, offset),
        theme::font(11.5),
        pal.text_secondary,
    );
    let lebar_meta = galley_jam.size().x + if msg.from_me { 6.0 + 15.0 } else { 0.0 };
    let tinggi_meta = 14.0;
    let lebar_baris_akhir = galley.rows.last().map_or(0.0, |r| r.rect().width());
    let sebaris = lebar_baris_akhir + CELAH + lebar_meta <= maks_dalam;
    let mut perlu = if sebaris {
        galley.size().x.max(lebar_baris_akhir + CELAH + lebar_meta)
    } else {
        galley.size().x.max(lebar_meta)
    };

    let nama = grup_masuk.then(|| display_sender(msg, names));
    let warna_nama = theme::sender_color(&msg.sender, pal.dark);
    let galley_nama = nama.as_ref().map(|n| {
        ui.painter()
            .layout_no_wrap(n.clone(), theme::font_semibold(13.0), warna_nama)
    });
    if let Some(g) = &galley_nama {
        perlu = perlu.max(g.size().x);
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
    let hasil = egui::Frame::new()
        .fill(warna_isi)
        .corner_radius(radius)
        .inner_margin(Margin {
            left: 9,
            right: 9,
            top: 6,
            bottom: 5,
        })
        .show(ui, |ui| {
            ui.set_max_width(maks_dalam);
            ui.set_min_width(perlu);
            // Isi gelembung selalu vertikal dan rata kiri, apa pun tata letak induknya
            // (baris horizontal untuk pesan masuk, rata kanan untuk pesan keluar).
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(n) = nama {
                    ui.label(
                        RichText::new(n)
                            .font(theme::font_semibold(13.0))
                            .color(warna_nama),
                    );
                }
                let teks = ui.add(
                    egui::Label::new(RichText::new(&msg.text).font(font_isi).color(pal.text))
                        .selectable(true)
                        .wrap(),
                );
                let kiri = teks.rect.left();
                let mut bawah = teks.rect.bottom();
                if !sebaris {
                    ui.add_space(tinggi_meta);
                    bawah = ui.min_rect().bottom();
                }
                let kanan = kiri + perlu;
                let painter = ui.painter();
                let y = bawah - tinggi_meta / 2.0 + 1.0;
                let x_jam = kanan - lebar_meta;
                painter.galley(
                    pos2(x_jam, y - galley_jam.size().y / 2.0),
                    galley_jam,
                    pal.text_secondary,
                );
                if msg.from_me {
                    let pusat = pos2(kanan - 7.5, y);
                    match msg.status {
                        MessageStatus::Mengirim => {
                            icons::clock(painter, pusat, 14.0, pal.text_secondary)
                        }
                        MessageStatus::Gagal => icons::alert(painter, pusat, 15.0, pal.danger),
                        MessageStatus::Terkirim | MessageStatus::Diterima => {
                            icons::check(painter, pusat, 16.0, pal.text_secondary)
                        }
                    }
                }
            });
        });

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
        ui.painter().add(PathShape::convex_polygon(
            titik,
            warna_isi,
            egui::Stroke::NONE,
        ));
    }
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
fn satu_baris(
    ui: &egui::Ui,
    teks: &str,
    font: egui::FontId,
    warna: Color32,
    lebar: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(teks.to_owned(), font, warna, lebar.max(10.0));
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
    use crate::model::{ChatMessage, NameSource};
    use crate::store::{NewMessage, Store};
    use std::sync::Mutex;

    fn app_uji() -> ObrolanApp {
        let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().unwrap()));
        ObrolanApp::new(store, None, None)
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
        }
    }

    /// Menjalankan satu frame tanpa jendela dan mengembalikan semua teks yang digambar.
    fn gambar_teks(app: &mut ObrolanApp) -> Vec<String> {
        gambar_teks_tema(app, true)
    }

    fn gambar_teks_tema(app: &mut ObrolanApp, gelap: bool) -> Vec<String> {
        let ctx = egui::Context::default();
        ObrolanApp::setup(&ctx);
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

    fn app_online_dengan_data() -> ObrolanApp {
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
        app.set_data_dir(PathBuf::from("/data/Obrolan"));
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
        assert!(ada(&teks, "obrolan.log"));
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
        assert!(ada(&teks, "+62811"));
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
        let mut app = ObrolanApp::new(store, None, Some("Folder data tidak bisa dibuat".into()));
        assert!(ada(&gambar_teks(&mut app), "Folder data tidak bisa dibuat"));
    }
}
