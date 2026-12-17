//! Warna, font, dan gaya umum. Meniru tampilan WhatsApp Desktop (tema gelap
//! dan terang) memakai palet buatan sendiri.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Mode Liquid Glass: panel tanpa warna latar (kacanya digambar di bawah).
    pub kaca: bool,
    /// Rel navigasi di paling kiri.
    pub rail: Color32,
    pub list_bg: Color32,
    pub chat_bg: Color32,
    pub header_bg: Color32,
    pub composer_bg: Color32,
    /// Kolom cari dan kotak ketik berbentuk pil.
    pub input_bg: Color32,
    pub row_selected: Color32,
    pub row_hover: Color32,
    pub bubble_in: Color32,
    pub bubble_out: Color32,
    pub pill_bg: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_dark: Color32,
    pub on_accent: Color32,
    pub divider: Color32,
    pub doodle: Color32,
    pub danger: Color32,
}

impl Palette {
    pub const DARK: Palette = Palette {
        dark: true,
        kaca: false,
        rail: Color32::from_rgb(31, 32, 32),
        list_bg: Color32::from_rgb(23, 24, 24),
        chat_bg: Color32::from_rgb(19, 21, 21),
        header_bg: Color32::from_rgb(31, 32, 32),
        composer_bg: Color32::from_rgb(31, 32, 32),
        input_bg: Color32::from_rgb(46, 47, 47),
        row_selected: Color32::from_rgb(45, 47, 47),
        row_hover: Color32::from_rgb(34, 36, 36),
        bubble_in: Color32::from_rgb(36, 38, 38),
        bubble_out: Color32::from_rgb(20, 77, 55),
        pill_bg: Color32::from_rgb(36, 38, 38),
        text: Color32::from_rgb(233, 237, 239),
        text_secondary: Color32::from_rgb(158, 163, 166),
        accent: Color32::from_rgb(33, 192, 99),
        accent_dark: Color32::from_rgb(16, 53, 41),
        on_accent: Color32::from_rgb(11, 20, 15),
        divider: Color32::from_rgb(52, 54, 54),
        doodle: Color32::from_rgb(30, 33, 33),
        danger: Color32::from_rgb(241, 92, 109),
    };

    pub const LIGHT: Palette = Palette {
        dark: false,
        kaca: false,
        rail: Color32::from_rgb(240, 242, 245),
        list_bg: Color32::from_rgb(255, 255, 255),
        chat_bg: Color32::from_rgb(239, 234, 226),
        header_bg: Color32::from_rgb(240, 242, 245),
        composer_bg: Color32::from_rgb(240, 242, 245),
        input_bg: Color32::from_rgb(255, 255, 255),
        row_selected: Color32::from_rgb(240, 242, 245),
        row_hover: Color32::from_rgb(245, 246, 246),
        bubble_in: Color32::from_rgb(255, 255, 255),
        bubble_out: Color32::from_rgb(217, 253, 211),
        pill_bg: Color32::from_rgb(255, 255, 255),
        text: Color32::from_rgb(17, 27, 33),
        text_secondary: Color32::from_rgb(102, 119, 129),
        accent: Color32::from_rgb(33, 192, 99),
        accent_dark: Color32::from_rgb(217, 253, 211),
        on_accent: Color32::from_rgb(11, 20, 15),
        divider: Color32::from_rgb(233, 237, 239),
        doodle: Color32::from_rgb(230, 224, 214),
        danger: Color32::from_rgb(234, 0, 56),
    };

    /// Palet tema dengan warna aksen pilihan pengguna (lihat [`set_aksen`]).
    pub fn of(dark: bool) -> Self {
        let dasar = if dark { Self::DARK } else { Self::LIGHT };
        dasar.dengan_aksen(aksen())
    }

    /// Palet dengan warna aksen lain. Hijau bawaan tidak mengubah apa pun;
    /// warna lain ikut mewarnai gelembung keluar dan sorotan.
    pub fn dengan_aksen(mut self, rgb: [u8; 3]) -> Self {
        if rgb == AKSEN_BAWAAN {
            return self;
        }
        let a = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        self.accent = a;
        let terang =
            0.2126 * f32::from(rgb[0]) + 0.7152 * f32::from(rgb[1]) + 0.0722 * f32::from(rgb[2]);
        self.on_accent = if terang > 150.0 {
            Color32::from_rgb(11, 20, 15)
        } else {
            Color32::WHITE
        };
        if self.dark {
            self.bubble_out = campur(Color32::from_rgb(24, 26, 26), a, 0.38);
            self.accent_dark = campur(self.chat_bg, a, 0.22);
        } else {
            self.bubble_out = campur(Color32::WHITE, a, 0.2);
            self.accent_dark = campur(Color32::WHITE, a, 0.2);
        }
        self
    }

    /// Palet mode kaca: panel transparan, sorotan dan isian setengah tembus.
    pub fn dengan_kaca(mut self, gelembung_kaca: bool) -> Self {
        self.kaca = true;
        let t = Color32::TRANSPARENT;
        self.rail = t;
        self.list_bg = t;
        self.chat_bg = t;
        self.header_bg = t;
        self.composer_bg = t;
        if self.dark {
            self.row_hover = Color32::from_white_alpha(14);
            self.row_selected = Color32::from_white_alpha(28);
            self.input_bg = Color32::from_white_alpha(22);
            self.pill_bg = Color32::from_black_alpha(90);
            self.divider = Color32::from_white_alpha(24);
        } else {
            self.row_hover = Color32::from_black_alpha(10);
            self.row_selected = Color32::from_black_alpha(20);
            self.input_bg = Color32::from_white_alpha(150);
            self.pill_bg = Color32::from_white_alpha(170);
            self.divider = Color32::from_black_alpha(22);
        }
        if gelembung_kaca {
            self.bubble_in = t;
            self.bubble_out = t;
        }
        self
    }

    /// Latar kolom isian yang terletak di atas panel daftar (kolom cari,
    /// kotak kode). Di tema terang panelnya putih, jadi kolomnya abu-abu muda
    /// seperti WhatsApp; di tema gelap sama dengan `input_bg`.
    pub fn isian(&self) -> Color32 {
        if self.dark || self.kaca {
            self.input_bg
        } else {
            self.rail
        }
    }

    /// Latar ikon rel yang sedang aktif. Di tema terang rel sendiri sudah
    /// abu-abu muda, jadi latarnya sedikit lebih gelap supaya terlihat.
    pub fn rel_aktif(&self) -> Color32 {
        if self.kaca || self.dark {
            self.row_selected
        } else {
            Color32::from_rgb(217, 219, 223)
        }
    }

    /// Latar ikon rel saat kursor di atasnya.
    pub fn rel_hover(&self) -> Color32 {
        if self.kaca || self.dark {
            self.row_hover
        } else {
            Color32::from_rgb(229, 231, 234)
        }
    }

    /// Pita pemisah antar-bagian di panel info.
    pub fn pita(&self) -> Color32 {
        if self.dark { self.chat_bg } else { self.rail }
    }
}

/// Warna aksen bawaan (hijau WhatsApp).
pub const AKSEN_BAWAAN: [u8; 3] = [33, 192, 99];

static AKSEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(
    ((AKSEN_BAWAAN[0] as u32) << 16) | ((AKSEN_BAWAAN[1] as u32) << 8) | AKSEN_BAWAAN[2] as u32,
);

/// Warna aksen yang dipakai [`Palette::of`].
pub fn aksen() -> [u8; 3] {
    let v = AKSEN.load(std::sync::atomic::Ordering::Relaxed);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// Mengganti warna aksen; panggil [`terapkan_gaya`] sesudahnya.
pub fn set_aksen(rgb: [u8; 3]) {
    let v = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
    AKSEN.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// Campuran dua warna (t = 0 → a, t = 1 → b).
pub fn campur(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Keluarga font untuk judul (semibold). Selalu terdaftar; bila font
/// semibold sistem tidak ada, dipakai font biasa.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Membaca berkas font dari folder font Windows. Di sistem lain tidak ada.
#[cfg(windows)]
fn system_font(file: &str) -> Option<Vec<u8>> {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    std::fs::read(std::path::Path::new(&windir).join("Fonts").join(file)).ok()
}

#[cfg(not(windows))]
fn system_font(_file: &str) -> Option<Vec<u8>> {
    None
}

/// Font emoji berwarna milik sistem: Segoe UI Emoji di Windows, Noto Color
/// Emoji di Linux (dipakai pratinjau pengembangan).
fn emoji_font() -> Option<Vec<u8>> {
    if cfg!(windows) {
        system_font("seguiemj.ttf")
    } else {
        std::fs::read("/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf").ok()
    }
}

/// Sisipkan font emoji berwarna sebelum font emoji hitam-putih bawaan egui,
/// atau tepat setelah font utama bila bawaan itu tidak ada.
fn sisipkan_emoji(daftar: &mut Vec<String>) {
    let posisi = daftar
        .iter()
        .position(|n| n == "NotoEmoji-Regular" || n == "emoji-icon-font")
        .unwrap_or(daftar.len().min(1));
    daftar.insert(posisi, "emoji-warna".to_owned());
}

fn font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let bawaan = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // WhatsApp Desktop di Windows memakai Segoe UI.
    let mut biasa = bawaan.clone();
    if let Some(bytes) = system_font("segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe-ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        biasa.insert(0, "segoe-ui".to_owned());
    }
    let mut tebal = biasa.clone();
    if let Some(bytes) = system_font("seguisb.ttf") {
        fonts.font_data.insert(
            "segoe-ui-semibold".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        tebal.insert(0, "segoe-ui-semibold".to_owned());
    }
    if let Some(bytes) = emoji_font() {
        fonts.font_data.insert(
            "emoji-warna".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        sisipkan_emoji(&mut biasa);
        sisipkan_emoji(&mut tebal);
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            sisipkan_emoji(mono);
        }
    }
    // Keluarga khusus emoji: font emoji berwarna lebih dulu, supaya karakter
    // seperti ☀ atau ❤ tidak diambil dari Segoe UI dalam versi hitam-putih.
    let mut emoji = biasa.clone();
    if let Some(i) = emoji.iter().position(|n| n == "emoji-warna") {
        let nama = emoji.remove(i);
        emoji.insert(0, nama);
    }
    fonts.families.insert(emoji_family(), emoji);
    // Ikon Fluent UI System Icons (subset kecil, lihat assets/ikon/).
    for (nama, data, family) in [
        (
            "fluent-regular",
            &include_bytes!("../assets/ikon/fluent-regular.ttf")[..],
            ikon_family(),
        ),
        (
            "fluent-filled",
            &include_bytes!("../assets/ikon/fluent-filled.ttf")[..],
            ikon_isi_family(),
        ),
    ] {
        fonts
            .font_data
            .insert(nama.to_owned(), Arc::new(FontData::from_static(data)));
        fonts.families.insert(family, vec![nama.to_owned()]);
    }
    fonts.families.insert(FontFamily::Proportional, biasa);
    fonts.families.insert(semibold(), tebal);
    fonts
}

/// Keluarga font ikon Fluent bergaya garis.
pub fn ikon_family() -> FontFamily {
    FontFamily::Name("ikon".into())
}

/// Keluarga font ikon Fluent bergaya terisi.
pub fn ikon_isi_family() -> FontFamily {
    FontFamily::Name("ikon-isi".into())
}

/// Label menu berikon: glyph Fluent lalu teks, seperti menu WhatsApp.
pub fn label_ikon(kode: char, teks: &str, warna: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &kode.to_string(),
        0.0,
        egui::TextFormat {
            font_id: FontId::new(18.0, ikon_family()),
            color: warna,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        teks,
        10.0,
        egui::TextFormat {
            font_id: font(14.5),
            color: warna,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job
}

/// Keluarga font untuk potongan teks berisi emoji.
pub fn emoji_family() -> FontFamily {
    FontFamily::Name("emoji".into())
}

/// Apakah karakter ini biasanya tampil sebagai emoji bergambar. Rentang ini
/// sengaja longgar; karakter lain yang diikuti U+FE0F juga dianggap emoji
/// oleh [`bagi_emoji`].
pub fn adalah_emoji(c: char) -> bool {
    matches!(u32::from(c),
        0x1F000..=0x1FAFF   // simbol & piktograf, emotikon, bendera, dll.
        | 0x2600..=0x27BF   // simbol lain-lain & dingbat (☀ ❤ ✅ ✨)
        | 0x2300..=0x23FF   // ⌚ ⏰ ⏳
        | 0x2B00..=0x2BFF   // ⭐ ⬆
        | 0x2190..=0x21FF   // panah ↔ ↩
        | 0x200D            // penyambung (ZWJ)
        | 0xFE0F            // pemilih variasi emoji
        | 0x20E3            // keycap
        | 0xE0020..=0xE007F // tag bendera wilayah
        | 0x3030 | 0x303D | 0x3297 | 0x3299)
}

/// Memecah teks menjadi potongan `(isi, emoji?)` berurutan.
pub fn bagi_emoji(teks: &str) -> Vec<(&str, bool)> {
    let mut hasil: Vec<(&str, bool)> = Vec::new();
    let mut awal = 0;
    let mut mode: Option<bool> = None;
    let mut iter = teks.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let berikut_fe0f = iter
            .peek()
            .is_some_and(|&(_, n)| n == '\u{FE0F}' || n == '\u{20E3}');
        let e = adalah_emoji(c) || berikut_fe0f;
        match mode {
            Some(m) if m == e => {}
            Some(m) => {
                hasil.push((&teks[awal..i], m));
                awal = i;
                mode = Some(e);
            }
            None => mode = Some(e),
        }
    }
    if let Some(m) = mode {
        hasil.push((&teks[awal..], m));
    }
    hasil
}

/// Menambahkan teks ke `job`, dengan potongan emoji memakai font emoji
/// berwarna dan sisanya memakai `format` apa adanya.
pub fn tambah_teks(job: &mut egui::text::LayoutJob, teks: &str, format: egui::TextFormat) {
    for (isi, emoji) in bagi_emoji(teks) {
        let mut f = format.clone();
        if emoji {
            f.font_id = FontId::new(format.font_id.size, emoji_family());
            f.italics = false;
        }
        job.append(isi, 0.0, f);
    }
}

/// Seperti `LayoutJob::simple`, tetapi emoji tampil berwarna.
pub fn job_teks(teks: &str, font: FontId, warna: Color32, lebar: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = lebar;
    tambah_teks(
        &mut job,
        teks,
        egui::TextFormat {
            font_id: font,
            color: warna,
            ..Default::default()
        },
    );
    job
}

/// Dipanggil sekali saat aplikasi dibuat.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
    terapkan_gaya(ctx);
}

/// Menerapkan warna palet (termasuk aksen) ke gaya egui kedua tema.
pub fn terapkan_gaya(ctx: &egui::Context) {
    for (theme, pal) in [
        (egui::Theme::Dark, Palette::of(true)),
        (egui::Theme::Light, Palette::of(false)),
    ] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles.insert(TextStyle::Body, font(14.5));
            style.text_styles.insert(TextStyle::Button, font(14.5));
            style.text_styles.insert(TextStyle::Small, font(12.0));
            style
                .text_styles
                .insert(TextStyle::Heading, font_semibold(22.0));
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            let v = &mut style.visuals;
            v.panel_fill = pal.list_bg;
            v.window_fill = pal.header_bg;
            v.extreme_bg_color = pal.input_bg;
            v.faint_bg_color = pal.row_hover;
            v.window_stroke = Stroke::new(1.0, pal.divider);
            v.selection.bg_fill = pal.accent_dark;
            v.selection.stroke = Stroke::new(1.0, pal.accent);
            v.hyperlink_color = pal.accent;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.divider);
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
            v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
            v.widgets.inactive.weak_bg_fill = pal.input_bg;
            v.widgets.hovered.weak_bg_fill = pal.row_selected;
            v.widgets.active.weak_bg_fill = pal.row_selected;
        });
    }
}

/// Warna latar dan siluet avatar bawaan, stabil untuk satu JID.
pub fn avatar_colors(seed: &str, dark: bool) -> (Color32, Color32) {
    const GELAP: [(u8, u8, u8); 8] = [
        (74, 48, 42),
        (58, 64, 74),
        (50, 70, 62),
        (72, 60, 40),
        (66, 52, 76),
        (42, 62, 80),
        (80, 50, 62),
        (60, 68, 48),
    ];
    let mut hash: u32 = 0x811c_9dc5;
    for b in seed.bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    if dark {
        let (r, g, b) = GELAP[(hash as usize) % GELAP.len()];
        let latar = Color32::from_rgb(r, g, b);
        let siluet = Color32::from_rgb(
            r.saturating_add(120),
            g.saturating_add(120),
            b.saturating_add(120),
        );
        (latar, siluet)
    } else {
        (Color32::from_rgb(223, 229, 231), Color32::WHITE)
    }
}

/// Warna nama pengirim di grup, stabil untuk satu JID.
pub fn sender_color(sender: &str, dark: bool) -> Color32 {
    const GELAP: [Color32; 8] = [
        Color32::from_rgb(255, 110, 140),
        Color32::from_rgb(255, 170, 80),
        Color32::from_rgb(190, 215, 90),
        Color32::from_rgb(90, 210, 130),
        Color32::from_rgb(70, 210, 210),
        Color32::from_rgb(110, 170, 255),
        Color32::from_rgb(180, 140, 255),
        Color32::from_rgb(240, 120, 210),
    ];
    const TERANG: [Color32; 8] = [
        Color32::from_rgb(200, 40, 80),
        Color32::from_rgb(190, 100, 10),
        Color32::from_rgb(110, 130, 10),
        Color32::from_rgb(20, 140, 70),
        Color32::from_rgb(10, 140, 140),
        Color32::from_rgb(30, 100, 200),
        Color32::from_rgb(110, 70, 200),
        Color32::from_rgb(190, 50, 150),
    ];
    let mut hash: u32 = 0x811c_9dc5;
    for b in sender.bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    let palet = if dark { &GELAP } else { &TERANG };
    palet[(hash as usize) % palet.len()]
}

/// Pola corat-coret tipis di latar percakapan, seperti wallpaper WhatsApp.
pub fn paint_doodles(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    use egui::epaint::PathShape;
    use egui::{Shape, pos2, vec2};
    const SEL: f32 = 92.0;
    let stroke = Stroke::new(1.3, color);
    let (x0, y0) = (rect.left(), rect.top());
    let kolom = (rect.width() / SEL).ceil() as i32 + 1;
    let baris = (rect.height() / SEL).ceil() as i32 + 1;
    for gy in 0..baris {
        for gx in 0..kolom {
            let mut h =
                (gx as u32).wrapping_mul(0x9E37_79B1) ^ (gy as u32).wrapping_mul(0x85EB_CA6B);
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 13;
            let c = pos2(
                x0 + gx as f32 * SEL + 16.0 + ((h >> 8) % 60) as f32,
                y0 + gy as f32 * SEL + 16.0 + ((h >> 16) % 60) as f32,
            );
            match h % 6 {
                0 => {
                    painter.circle_stroke(c, 8.0, stroke);
                }
                1 => {
                    painter.line_segment([c - vec2(8.0, 0.0), c + vec2(8.0, 0.0)], stroke);
                    painter.line_segment([c - vec2(0.0, 8.0), c + vec2(0.0, 8.0)], stroke);
                }
                2 => {
                    painter.add(Shape::Path(PathShape::closed_line(
                        vec![c + vec2(0.0, -9.0), c + vec2(9.0, 7.0), c + vec2(-9.0, 7.0)],
                        stroke,
                    )));
                }
                3 => {
                    let pts: Vec<_> = (0..=16)
                        .map(|i| {
                            let t = i as f32 / 16.0;
                            c + vec2(
                                -14.0 + 28.0 * t,
                                5.0 * (t * 6.0 * std::f32::consts::PI / 1.5).sin(),
                            )
                        })
                        .collect();
                    painter.add(Shape::line(pts, stroke));
                }
                4 => {
                    painter.rect_stroke(
                        egui::Rect::from_center_size(c, vec2(15.0, 15.0)),
                        4.0,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
                _ => {
                    for k in 0..3 {
                        let a = k as f32 * std::f32::consts::PI / 3.0;
                        let d = vec2(a.cos(), a.sin()) * 8.0;
                        painter.line_segment([c - d, c + d], stroke);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aksen_mewarnai_palet_dan_kaca_membuat_panel_transparan() {
        let hijau = Palette::DARK.dengan_aksen(AKSEN_BAWAAN);
        assert_eq!(
            hijau.bubble_out,
            Palette::DARK.bubble_out,
            "hijau bawaan tidak berubah"
        );
        let ungu = Palette::DARK.dengan_aksen([139, 92, 246]);
        assert_eq!(ungu.accent, Color32::from_rgb(139, 92, 246));
        assert_ne!(ungu.bubble_out, Palette::DARK.bubble_out);
        assert_eq!(ungu.on_accent, Color32::WHITE, "teks putih di atas ungu");
        let kaca = Palette::LIGHT.dengan_kaca(true);
        assert!(kaca.kaca);
        assert_eq!(kaca.list_bg, Color32::TRANSPARENT);
        assert_eq!(kaca.bubble_in, Color32::TRANSPARENT);
        assert_eq!(
            Palette::LIGHT.dengan_kaca(false).bubble_in,
            Palette::LIGHT.bubble_in
        );
        assert_eq!(
            campur(Color32::BLACK, Color32::WHITE, 0.5),
            Color32::from_rgb(128, 128, 128)
        );
    }

    #[test]
    fn emoji_dipisah_dari_teks_biasa() {
        assert_eq!(
            bagi_emoji("Halo 👍😂 ya"),
            vec![("Halo ", false), ("👍😂", true), (" ya", false)]
        );
        // ☀ diikuti FE0F; angka keycap 1️⃣ juga emoji.
        assert_eq!(bagi_emoji("☀️"), vec![("☀️", true)]);
        assert_eq!(bagi_emoji("a1️⃣"), vec![("a", false), ("1️⃣", true)]);
        // Keluarga ZWJ tetap satu potongan.
        assert_eq!(bagi_emoji("👨‍👩‍👧"), vec![("👨‍👩‍👧", true)]);
        assert!(bagi_emoji("").is_empty());
        assert_eq!(bagi_emoji("biasa saja"), vec![("biasa saja", false)]);
    }

    #[test]
    fn keluarga_emoji_selalu_terdaftar() {
        let defs = font_definitions();
        let emoji = defs.families.get(&emoji_family()).expect("keluarga emoji");
        assert!(!emoji.is_empty());
        if defs.font_data.contains_key("emoji-warna") {
            assert_eq!(emoji[0], "emoji-warna");
        }
    }

    #[test]
    fn palet_gelap_dan_terang_berbeda_dan_konsisten() {
        assert!(Palette::of(true).dark);
        assert!(!Palette::of(false).dark);
        assert_ne!(Palette::DARK.chat_bg, Palette::LIGHT.chat_bg);
        // Teks harus kontras dengan latarnya di kedua tema.
        let kontras = |a: Color32, b: Color32| {
            let l = |c: Color32| {
                0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b())
            };
            (l(a) - l(b)).abs()
        };
        for pal in [Palette::DARK, Palette::LIGHT] {
            assert!(kontras(pal.text, pal.list_bg) > 120.0);
            assert!(kontras(pal.text, pal.bubble_in) > 120.0);
            assert!(kontras(pal.text, pal.bubble_out) > 100.0);
            assert!(kontras(pal.text_secondary, pal.list_bg) > 60.0);
        }
    }

    #[test]
    fn warna_avatar_dan_pengirim_stabil() {
        assert_eq!(
            avatar_colors("a@s.whatsapp.net", true),
            avatar_colors("a@s.whatsapp.net", true)
        );
        assert_eq!(sender_color("a", true), sender_color("a", true));
        let beda: std::collections::HashSet<_> = (0..40)
            .map(|i| avatar_colors(&format!("{i}@s.whatsapp.net"), true).0)
            .collect();
        assert!(beda.len() >= 4);
    }

    #[test]
    fn keluarga_semibold_selalu_terdaftar() {
        let fonts = font_definitions();
        assert!(fonts.families.contains_key(&semibold()));
        assert!(fonts.families.contains_key(&FontFamily::Proportional));
    }
}
