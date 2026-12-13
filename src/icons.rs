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

/// Siluet orang (kepala + bahu), berpusat di `c`, ukuran relatif terhadap `r`.
fn silhouette(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_filled(pos2(c.x, c.y - 0.22 * r), 0.27 * r, col);
    let (cx, cy, rx, ry) = (c.x, c.y + 0.72 * r, 0.55 * r, 0.5 * r);
    let body: Vec<Pos2> = (0..=18)
        .map(|i| {
            let t = PI + PI * i as f32 / 18.0;
            pos2(cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect();
    fill(p, body, col);
}

/// Avatar bawaan satu orang di dalam lingkaran berjari-jari `r`.
pub fn person(p: &Painter, c: Pos2, r: f32, col: Color32) {
    silhouette(p, c, r, col);
}

/// Avatar bawaan grup: tiga siluet.
pub fn group(p: &Painter, c: Pos2, r: f32, col: Color32) {
    silhouette(p, pos2(c.x - 0.5 * r, c.y + 0.08 * r), 0.62 * r, col);
    silhouette(p, pos2(c.x + 0.5 * r, c.y + 0.08 * r), 0.62 * r, col);
    silhouette(p, pos2(c.x, c.y + 0.05 * r), 0.8 * r, col);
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
