//! Ikon aplikasi. Sebagian besar memakai Fluent UI System Icons (Microsoft,
//! lisensi MIT; font subset di `assets/ikon/`), gaya ikon yang juga dipakai
//! WhatsApp Desktop di Windows. Centang status pesan dan siluet avatar bawaan
//! digambar sendiri. Semua ikon digambar di kotak berukuran `s` berpusat di `c`.

use eframe::egui::epaint::PathShape;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, pos2};

use crate::ikon_fluent as ikon;

/// Ikon dari font Fluent UI System Icons (Microsoft, MIT), digambar di
/// tengah kotak berukuran `s` yang berpusat di `c`.
fn glyph(p: &Painter, c: Pos2, s: f32, col: Color32, kode: char, isi: bool) {
    let family = if isi {
        crate::theme::ikon_isi_family()
    } else {
        crate::theme::ikon_family()
    };
    p.text(c, Align2::CENTER_CENTER, kode, FontId::new(s, family), col);
}

/// Panah ke bawah (pembuka menu pesan).
pub fn panah_bawah(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::PANAH_BAWAH, false);
}

/// Bintang terisi (pesan berbintang).
pub fn bintang(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::BINTANG_ISI, true);
}

/// Centang dalam lingkaran terisi (pesan terpilih).
pub fn centang_bulat(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::CENTANG_BULAT, true);
}

/// Tutup (silang).
pub fn tutup(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::TUTUP, false);
}

/// Pengaturan (roda gigi).
pub fn pengaturan(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::PENGATURAN, false);
}

fn line(p: &Painter, pts: Vec<Pos2>, w: f32, c: Color32) {
    p.add(PathShape::line(pts, Stroke::new(w, c)));
}

/// Chat (aktif: terisi).
pub fn chat(p: &Painter, c: Pos2, s: f32, col: Color32, _cutout: Color32) {
    glyph(p, c, s, col, ikon::CHAT_ISI, true);
}

/// Cari.
pub fn search(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::CARI, false);
}

/// Menu tiga titik.
pub fn dots_vertical(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::MENU, false);
}

/// Kirim pesan.
pub fn send(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::KIRIM, true);
}

/// Mikrofon (pesan suara).
pub fn mic(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::MIKROFON, false);
}

/// Emoji.
pub fn emoji(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::EMOJI, false);
}

/// Tambah lampiran (tanda +, seperti WhatsApp Desktop).
pub fn attach(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::TAMBAH, false);
}

/// Satu centang: pesan sudah diterima server.
pub fn check(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    line(
        p,
        vec![q(-6.0, 0.5), q(-2.0, 4.5), q(6.0, -4.5)],
        2.0 * u,
        col,
    );
}

/// Jam (pesan sedang dikirim).
pub fn clock(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::JAM, false);
}

/// Tanda seru dalam lingkaran (gagal).
pub fn alert(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::GALAT, false);
}

/// Keluar (logout).
pub fn logout(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::KELUAR, false);
}

/// Satu siluet orang di dalam lingkaran avatar berpusat `c` berjari-jari `r`.
/// `dx`/`dy` menggeser (dalam satuan `r`), `skala` mengubah ukuran. Badannya
/// dipotong mengikuti tepi lingkaran, sehingga menyatu seperti WhatsApp.
/// Cakupan (0..1) siluet satu orang pada titik ternormalisasi `(x, y)` di
/// lingkaran satuan. `(dx, dy)` menggeser orang, `skala` mengecilkannya.
fn di_orang(x: f32, y: f32, dx: f32, dy: f32, skala: f32) -> bool {
    let (x, y) = ((x - dx) / skala, (y - dy) / skala);
    // Kepala.
    if x * x + (y + 0.24).powi(2) <= 0.30 * 0.30 {
        return true;
    }
    // Badan: setengah elips atas yang memanjang ke bawah.
    let (pusat_y, rx, ry) = (0.80, 0.62, 0.50);
    if y >= pusat_y {
        x.abs() <= rx
    } else {
        (x / rx).powi(2) + ((y - pusat_y) / ry).powi(2) <= 1.0
    }
}

/// Nilai alfa siluet bawaan pada titik ternormalisasi. Bagian di luar
/// lingkaran avatar selalu 0 sehingga tepi bawah badan ikut melengkung.
fn alfa_siluet(x: f32, y: f32, grup: bool) -> f32 {
    if x * x + y * y > 1.0 {
        return 0.0;
    }
    if !grup {
        return if di_orang(x, y, 0.0, 0.02, 1.0) {
            1.0
        } else {
            0.0
        };
    }
    if di_orang(x, y, 0.0, 0.12, 0.78) {
        return 1.0;
    }
    // Celah tipis di sekeliling orang depan agar kedua orang belakang
    // tampak terpisah.
    if di_orang(x, y, 0.0, 0.12, 0.90) {
        return 0.0;
    }
    if di_orang(x, y, -0.42, -0.10, 0.60) || di_orang(x, y, 0.42, -0.10, 0.60) {
        return 0.62;
    }
    0.0
}

/// Masker siluet `sisi`x`sisi` piksel, dihaluskan dengan 4x4 sampel per
/// piksel. Warna putih; diwarnai saat digambar.
pub fn masker_siluet(sisi: usize, grup: bool) -> eframe::egui::ColorImage {
    const SS: usize = 4;
    let mut px = Vec::with_capacity(sisi * sisi);
    for j in 0..sisi {
        for i in 0..sisi {
            let mut total = 0.0;
            for sj in 0..SS {
                for si in 0..SS {
                    let fx = (i as f32 + (si as f32 + 0.5) / SS as f32) / sisi as f32;
                    let fy = (j as f32 + (sj as f32 + 0.5) / SS as f32) / sisi as f32;
                    total += alfa_siluet(fx * 2.0 - 1.0, fy * 2.0 - 1.0, grup);
                }
            }
            let a = (total / (SS * SS) as f32 * 255.0).round() as u8;
            px.push(Color32::from_white_alpha(a));
        }
    }
    eframe::egui::ColorImage::new([sisi, sisi], px)
}

/// Gambar siluet bawaan di lingkaran berjari-jari `r`. Teksturnya dibuat
/// sekali per ukuran piksel lalu disimpan di memori egui.
fn siluet(p: &Painter, c: Pos2, r: f32, col: Color32, grup: bool) {
    use eframe::egui::{Id, TextureHandle, TextureOptions, Vec2};
    let ctx = p.ctx();
    let sisi = ((2.0 * r * ctx.pixels_per_point()).round() as usize).clamp(8, 512);
    let id = Id::unique(("siluet-avatar", grup, sisi));
    let tex: TextureHandle = match ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        Some(t) => t,
        None => {
            let t = ctx.load_texture(
                format!("siluet-{grup}-{sisi}"),
                masker_siluet(sisi, grup),
                TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    let rect = Rect::from_center_size(c, Vec2::splat(2.0 * r));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(tex.id(), rect, uv, col);
}

/// Avatar bawaan satu orang di dalam lingkaran berjari-jari `r`.
pub fn person(p: &Painter, c: Pos2, r: f32, col: Color32) {
    siluet(p, c, r, col, false);
}

/// Avatar bawaan grup: satu orang di depan, dua lebih redup di belakang.
pub fn group(p: &Painter, c: Pos2, r: f32, col: Color32) {
    siluet(p, c, r, col, true);
}

/// Avatar lengkap: lingkaran berwarna + siluet bawaan.
pub fn avatar(p: &Painter, c: Pos2, r: f32, bg: Color32, fg: Color32, is_group: bool) {
    p.circle_filled(c, r, bg);
    if is_group {
        group(p, c, r, fg);
    } else {
        person(p, c, r, fg);
    }
}

/// Dua centang: pesan sudah sampai (abu-abu) atau dibaca (biru).
pub fn double_check(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    line(
        p,
        vec![q(-10.0, 0.5), q(-6.0, 4.5), q(2.0, -4.5)],
        1.9 * u,
        col,
    );
    line(
        p,
        vec![q(-3.0, 3.5), q(-1.5, 4.5), q(7.0, -4.5)],
        1.9 * u,
        col,
    );
}

/// Panah diteruskan.
pub fn forward(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::TERUSKAN, false);
}

/// Lingkaran dicoret (pesan dihapus).
pub fn blocked(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::DILARANG, false);
}

/// Gagang telepon (panggilan suara).
pub fn phone(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::TELEPON, false);
}

/// Kamera video (panggilan video).
pub fn video(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::VIDEO, false);
}

/// Status (lingkaran putus-putus).
pub fn status_ring(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::STATUS, false);
}

/// Saluran (pengeras suara).
pub fn channels(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::SALURAN, false);
}

/// Komunitas.
pub fn people(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::KOMUNITAS, false);
}

/// Arsip.
pub fn archive(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::ARSIP, false);
}

/// Putar (video, pesan suara).
pub fn play(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::PUTAR, true);
}

/// Unduh.
pub fn unduh(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::UNDUH, false);
}

/// Dokumen.
pub fn dokumen(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::DOKUMEN, false);
}

/// Penanda lokasi (terisi).
pub fn pin(p: &Painter, c: Pos2, s: f32, col: Color32, _lubang: Color32) {
    glyph(p, c, s, col, ikon::LOKASI, true);
}

/// Panah kembali.
pub fn kembali(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::KEMBALI, false);
}

/// Paku sematan (chat disematkan).
pub fn sematan(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::SEMATKAN, false);
}

/// Pengeras suara dicoret (chat dibisukan).
pub fn bisu(p: &Painter, c: Pos2, s: f32, col: Color32) {
    glyph(p, c, s, col, ikon::BISU, false);
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    /// Setiap ikon yang dipakai benar-benar ada di font subset (bukan kotak kosong).
    #[test]
    fn semua_ikon_ada_di_font() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            for (nama, kode, isi) in crate::ikon_fluent::SEMUA {
                let family = if *isi {
                    crate::theme::ikon_isi_family()
                } else {
                    crate::theme::ikon_family()
                };
                let g = ui.painter().layout_no_wrap(
                    kode.to_string(),
                    egui::FontId::new(24.0, family),
                    egui::Color32::WHITE,
                );
                let glyph = &g.rows[0].glyphs[0];
                assert_eq!(glyph.chr, *kode, "{nama}");
                assert!(!glyph.uv_rect.is_nothing(), "ikon {nama} tidak ada di font");
                assert!(glyph.advance_width > 20.0, "ikon {nama} terlalu sempit");
            }
        });
        out.textures_delta.clear();
    }
}
