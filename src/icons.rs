//! Ikon vektor sederhana, digambar langsung dengan painter sehingga tidak
//! bergantung pada glyph font. Semua ikon dirancang di kotak 24x24 dan
//! diskalakan ke ukuran `s`, berpusat di `c`.

use std::f32::consts::PI;

use eframe::egui::epaint::PathShape;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};

fn arc(center: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    const N: usize = 16;
    (0..=N)
        .map(|i| {
            let t = a0 + (a1 - a0) * i as f32 / N as f32;
            pos2(center.x + r * t.cos(), center.y + r * t.sin())
        })
        .collect()
}

fn line(p: &Painter, pts: Vec<Pos2>, w: f32, c: Color32) {
    p.add(PathShape::line(pts, Stroke::new(w, c)));
}

fn fill(p: &Painter, pts: Vec<Pos2>, c: Color32) {
    p.add(PathShape::convex_polygon(pts, c, Stroke::NONE));
}

/// Gelembung chat dengan dua garis di dalamnya.
pub fn chat(p: &Painter, c: Pos2, s: f32, col: Color32, cutout: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    p.rect_filled(
        Rect::from_two_pos(q(-10.0, -10.0), q(10.0, 5.0)),
        5.0 * u,
        col,
    );
    fill(p, vec![q(-6.0, 4.0), q(-6.0, 10.0), q(0.0, 4.0)], col);
    line(p, vec![q(-5.0, -5.0), q(5.0, -5.0)], 1.7 * u, cutout);
    line(p, vec![q(-5.0, -1.0), q(2.0, -1.0)], 1.7 * u, cutout);
}

pub fn search(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_stroke(
        pos2(c.x - 2.0 * u, c.y - 2.0 * u),
        6.5 * u,
        Stroke::new(1.9 * u, col),
    );
    line(
        p,
        vec![
            pos2(c.x + 2.8 * u, c.y + 2.8 * u),
            pos2(c.x + 9.0 * u, c.y + 9.0 * u),
        ],
        2.0 * u,
        col,
    );
}

pub fn dots_vertical(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    for dy in [-6.5, 0.0, 6.5] {
        p.circle_filled(pos2(c.x, c.y + dy * u), 1.9 * u, col);
    }
}

pub fn send(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    fill(
        p,
        vec![q(-9.0, -8.0), q(10.0, 0.0), q(-9.0, 8.0), q(-6.0, 0.0)],
        col,
    );
}

pub fn mic(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    p.rect_filled(
        Rect::from_two_pos(q(-3.5, -10.0), q(3.5, 2.0)),
        3.5 * u,
        col,
    );
    line(p, arc(q(0.0, -1.0), 7.5 * u, 0.0, PI), 1.8 * u, col);
    line(p, vec![q(0.0, 6.5), q(0.0, 10.5)], 1.8 * u, col);
    line(p, vec![q(-3.0, 10.5), q(3.0, 10.5)], 1.8 * u, col);
}

pub fn emoji(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_stroke(c, 9.0 * u, Stroke::new(1.8 * u, col));
    for dx in [-3.2, 3.2] {
        p.circle_filled(pos2(c.x + dx * u, c.y - 2.5 * u), 1.3 * u, col);
    }
    line(
        p,
        arc(pos2(c.x, c.y + 0.5 * u), 5.2 * u, 0.2 * PI, 0.8 * PI),
        1.8 * u,
        col,
    );
}

/// Penjepit kertas.
pub fn attach(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let (sin, cos) = 0.7_f32.sin_cos();
    let rot = |pt: Pos2| {
        let (x, y) = (pt.x, pt.y);
        pos2(c.x + (x * cos - y * sin) * u, c.y + (x * sin + y * cos) * u)
    };
    let mut pts = vec![pos2(4.0, -6.0), pos2(4.0, 3.0)];
    pts.extend(arc(pos2(0.0, 3.0), 4.0, 0.0, PI));
    pts.push(pos2(-4.0, -7.0));
    pts.extend(arc(pos2(-1.5, -7.0), 2.5, PI, 2.0 * PI));
    pts.push(pos2(1.0, 2.0));
    line(p, pts.into_iter().map(rot).collect(), 1.8 * u, col);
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

/// Jam: pesan sedang dikirim.
pub fn clock(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_stroke(c, 7.5 * u, Stroke::new(1.7 * u, col));
    line(p, vec![c, pos2(c.x, c.y - 4.5 * u)], 1.7 * u, col);
    line(p, vec![c, pos2(c.x + 3.2 * u, c.y + 2.0 * u)], 1.7 * u, col);
}

/// Tanda seru dalam lingkaran: pengiriman gagal.
pub fn alert(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_filled(c, 8.0 * u, col);
    line(
        p,
        vec![pos2(c.x, c.y - 4.0 * u), pos2(c.x, c.y + 1.0 * u)],
        1.9 * u,
        Color32::WHITE,
    );
    p.circle_filled(pos2(c.x, c.y + 4.2 * u), 1.1 * u, Color32::WHITE);
}

/// Pintu dengan panah keluar.
pub fn logout(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    line(
        p,
        vec![q(2.0, -9.0), q(-8.0, -9.0), q(-8.0, 9.0), q(2.0, 9.0)],
        1.9 * u,
        col,
    );
    line(p, vec![q(-2.0, 0.0), q(9.5, 0.0)], 1.9 * u, col);
    line(
        p,
        vec![q(5.5, -4.0), q(9.5, 0.0), q(5.5, 4.0)],
        1.9 * u,
        col,
    );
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

/// Panah "diteruskan".
pub fn forward(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    line(
        p,
        vec![q(-8.0, 6.0), q(-8.0, 0.0), q(1.0, -4.0)],
        1.9 * u,
        col,
    );
    fill(p, vec![q(1.0, -9.0), q(10.0, -2.0), q(1.0, 5.0)], col);
}

/// Lingkaran dicoret: pesan dihapus.
pub fn blocked(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_stroke(c, 8.0 * u, Stroke::new(1.7 * u, col));
    line(
        p,
        vec![
            pos2(c.x - 5.6 * u, c.y - 5.6 * u),
            pos2(c.x + 5.6 * u, c.y + 5.6 * u),
        ],
        1.7 * u,
        col,
    );
}

/// Gagang telepon (panggilan suara).
pub fn phone(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    let mut pts = vec![q(-8.0, -8.0)];
    pts.extend(arc(q(-3.0, -3.0), 7.0 * u, PI * 1.15, PI * 0.15 + PI));
    line(p, pts, 1.9 * u, col);
    line(
        p,
        vec![
            q(-8.0, -8.0),
            q(-8.0, -4.0),
            q(-4.5, 1.0),
            q(1.0, 4.5),
            q(5.0, 4.5),
            q(8.0, 8.0),
        ],
        1.9 * u,
        col,
    );
}

/// Kamera video (panggilan video).
pub fn video(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    p.rect_stroke(
        Rect::from_two_pos(q(-10.0, -6.0), q(3.0, 6.0)),
        2.5 * u,
        Stroke::new(1.8 * u, col),
        eframe::egui::StrokeKind::Inside,
    );
    fill(
        p,
        vec![q(5.0, -2.0), q(10.0, -6.0), q(10.0, 6.0), q(5.0, 2.0)],
        col,
    );
}

/// Cincin status (tab Status).
pub fn status_ring(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    for (a0, a1) in [(0.1, 1.9), (2.2, 4.0), (4.3, 6.1)] {
        line(p, arc(c, 9.0 * u, a0, a1), 1.9 * u, col);
    }
    p.circle_stroke(c, 4.5 * u, Stroke::new(1.9 * u, col));
}

/// Gelembung dengan gelombang suara (tab Saluran).
pub fn channels(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    p.circle_stroke(c, 2.2 * u, Stroke::new(1.9 * u, col));
    line(p, arc(c, 6.0 * u, -0.9, 0.9), 1.8 * u, col);
    line(p, arc(c, 6.0 * u, PI - 0.9, PI + 0.9), 1.8 * u, col);
    line(p, arc(c, 10.0 * u, -0.75, 0.75), 1.8 * u, col);
    line(p, arc(c, 10.0 * u, PI - 0.75, PI + 0.75), 1.8 * u, col);
}

/// Tiga orang (tab Komunitas).
pub fn people(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    for (dx, r) in [(-7.0, 2.6), (7.0, 2.6), (0.0, 3.4)] {
        p.circle_stroke(
            pos2(c.x + dx * u, c.y - 3.5 * u),
            r * u,
            Stroke::new(1.7 * u, col),
        );
    }
    line(
        p,
        arc(pos2(c.x, c.y + 9.0 * u), 6.5 * u, PI * 1.12, PI * 1.88),
        1.8 * u,
        col,
    );
    line(
        p,
        arc(
            pos2(c.x - 9.5 * u, c.y + 8.0 * u),
            4.5 * u,
            PI * 1.3,
            PI * 1.95,
        ),
        1.7 * u,
        col,
    );
    line(
        p,
        arc(
            pos2(c.x + 9.5 * u, c.y + 8.0 * u),
            4.5 * u,
            PI * 1.05,
            PI * 1.7,
        ),
        1.7 * u,
        col,
    );
}

/// Kotak arsip dengan panah ke bawah.
pub fn archive(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    p.rect_stroke(
        Rect::from_two_pos(q(-9.0, -9.0), q(9.0, -4.0)),
        1.5 * u,
        Stroke::new(1.7 * u, col),
        eframe::egui::StrokeKind::Inside,
    );
    line(
        p,
        vec![q(-7.5, -4.0), q(-7.5, 9.0), q(7.5, 9.0), q(7.5, -4.0)],
        1.7 * u,
        col,
    );
    line(p, vec![q(0.0, -1.0), q(0.0, 5.5)], 1.7 * u, col);
    line(
        p,
        vec![q(-3.0, 2.5), q(0.0, 5.5), q(3.0, 2.5)],
        1.7 * u,
        col,
    );
}

/// Segitiga "putar" (video, pesan suara).
pub fn play(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    fill(p, vec![q(-5.0, -8.0), q(8.0, 0.0), q(-5.0, 8.0)], col);
}

/// Panah unduh dengan garis dasar.
pub fn unduh(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    let w = 2.0 * u;
    line(p, vec![q(0.0, -8.0), q(0.0, 5.0)], w, col);
    line(p, vec![q(-5.5, 0.0), q(0.0, 5.5), q(5.5, 0.0)], w, col);
    line(p, vec![q(-7.0, 9.0), q(7.0, 9.0)], w, col);
}

/// Lembar dokumen dengan sudut terlipat.
pub fn dokumen(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    let w = 1.6 * u;
    line(
        p,
        vec![
            q(2.0, -10.0),
            q(-7.0, -10.0),
            q(-7.0, 10.0),
            q(7.0, 10.0),
            q(7.0, -5.0),
            q(2.0, -10.0),
        ],
        w,
        col,
    );
    line(p, vec![q(2.0, -10.0), q(2.0, -5.0), q(7.0, -5.0)], w, col);
    line(p, vec![q(-4.0, 1.0), q(4.0, 1.0)], w, col);
    line(p, vec![q(-4.0, 5.0), q(4.0, 5.0)], w, col);
}

/// Penanda lokasi (pin).
pub fn pin(p: &Painter, c: Pos2, s: f32, col: Color32, lubang: Color32) {
    let u = s / 24.0;
    let kepala = pos2(c.x, c.y - 3.0 * u);
    p.circle_filled(kepala, 7.0 * u, col);
    fill(
        p,
        vec![
            pos2(c.x - 6.0 * u, c.y),
            pos2(c.x + 6.0 * u, c.y),
            pos2(c.x, c.y + 10.0 * u),
        ],
        col,
    );
    p.circle_filled(kepala, 2.8 * u, lubang);
}

/// Panah kembali (kiri).
pub fn kembali(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    let w = 2.0 * u;
    line(p, vec![q(8.0, 0.0), q(-7.0, 0.0)], w, col);
    line(p, vec![q(-1.0, -6.5), q(-7.5, 0.0), q(-1.0, 6.5)], w, col);
}

/// Paku penanda (chat disematkan).
pub fn sematan(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    // Kepala paku miring 45°, batang ke kiri bawah.
    fill(
        p,
        vec![
            q(1.0, -9.0),
            q(9.0, -1.0),
            q(5.0, 1.0),
            q(1.5, 4.5),
            q(-4.5, -1.5),
            q(-1.0, -5.0),
        ],
        col,
    );
    line(p, vec![q(-1.5, 1.5), q(-8.0, 8.0)], 1.8 * u, col);
}

/// Pengeras suara dicoret (chat dibisukan).
pub fn bisu(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let u = s / 24.0;
    let q = |x: f32, y: f32| pos2(c.x + x * u, c.y + y * u);
    fill(
        p,
        vec![
            q(-9.0, -3.5),
            q(-5.0, -3.5),
            q(1.0, -8.5),
            q(1.0, 8.5),
            q(-5.0, 3.5),
            q(-9.0, 3.5),
        ],
        col,
    );
    let w = 1.8 * u;
    line(p, vec![q(4.5, -3.5), q(11.0, 3.5)], w, col);
    line(p, vec![q(4.5, 3.5), q(11.0, -3.5)], w, col);
}
