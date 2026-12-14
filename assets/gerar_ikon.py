#!/usr/bin/env python3
"""Membuat ikon aplikasi RustWA.

Desain sendiri (bukan logo WhatsApp): kotak membulat bergradasi hijau,
gelembung chat putih, dan roda gigi Rust hijau dengan tiga titik "mengetik"
di tengahnya.

Keluaran:
  assets/icon.png      512x512, untuk README
  assets/icon.ico      ikon .exe (16..256 px), dipakai build.rs di Windows
  assets/icon-128.rgba 128x128 RGBA mentah, ikon jendela saat berjalan

Jalankan ulang hanya bila desain berubah (butuh Pillow): python3 assets/gerar_ikon.py
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

S = 1024  # digambar besar lalu diperkecil agar tepinya halus
OUT = Path(__file__).resolve().parent


def gradasi(ukuran, a, b):
    """Gradasi diagonal dari kiri-atas (a) ke kanan-bawah (b)."""
    img = Image.new("RGB", (ukuran, ukuran))
    px = img.load()
    for y in range(ukuran):
        for x in range(ukuran):
            t = (x * 0.45 + y * 0.55) / (ukuran - 1)
            px[x, y] = tuple(round(p + (q - p) * t) for p, q in zip(a, b))
    return img


def topeng_kotak(ukuran, jari):
    m = Image.new("L", (ukuran, ukuran), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, ukuran - 1, ukuran - 1], radius=jari, fill=255)
    return m


def roda_gigi(d, cx, cy, r_luar, r_dalam, gigi, warna):
    """Roda gigi: lingkaran dengan `gigi` tonjolan trapesium."""
    titik = []
    langkah = 2 * math.pi / gigi
    for i in range(gigi):
        a = i * langkah
        for frac, r in ((0.00, r_dalam), (0.16, r_luar), (0.44, r_luar), (0.60, r_dalam)):
            t = a + frac * langkah
            titik.append((cx + r * math.cos(t), cy + r * math.sin(t)))
    d.polygon(titik, fill=warna)
    d.ellipse([cx - r_dalam, cy - r_dalam, cx + r_dalam, cy + r_dalam], fill=warna)


def gambar():
    # Latar: kotak membulat hijau bergradasi, dengan kilau halus di atas.
    latar = gradasi(S, (64, 232, 140), (8, 128, 104)).convert("RGBA")
    kilau = Image.new("L", (S, S), 0)
    ImageDraw.Draw(kilau).ellipse([-S * 0.3, -S * 0.75, S * 1.3, S * 0.42], fill=46)
    kilau = kilau.filter(ImageFilter.GaussianBlur(S * 0.05))
    putih = Image.new("RGBA", (S, S), (255, 255, 255, 255))
    latar = Image.composite(putih, latar, kilau)
    ikon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ikon.paste(latar, (0, 0), topeng_kotak(S, int(S * 0.23)))

    # Bayangan lembut gelembung.
    bayangan = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    db = ImageDraw.Draw(bayangan)
    kotak = [S * 0.18, S * 0.18, S * 0.82, S * 0.76]
    db.rounded_rectangle([kotak[0], kotak[1] + 22, kotak[2], kotak[3] + 22], radius=S * 0.2, fill=(0, 60, 40, 110))
    bayangan = bayangan.filter(ImageFilter.GaussianBlur(26))
    ikon = Image.alpha_composite(ikon, bayangan)

    # Gelembung chat putih dengan ekor di kiri bawah.
    d = ImageDraw.Draw(ikon)
    d.rounded_rectangle(kotak, radius=S * 0.2, fill=(255, 255, 255, 255))
    d.polygon(
        [(S * 0.25, S * 0.66), (S * 0.17, S * 0.86), (S * 0.43, S * 0.74)],
        fill=(255, 255, 255, 255),
    )

    # Roda gigi Rust bergradasi hijau di tengah gelembung.
    cx, cy = S * 0.5, S * 0.47
    gigi = Image.new("L", (S, S), 0)
    roda_gigi(ImageDraw.Draw(gigi), cx, cy, S * 0.215, S * 0.172, 10, 255)
    hijau = gradasi(S, (40, 205, 120), (6, 120, 96)).convert("RGBA")
    ikon.paste(hijau, (0, 0), gigi)
    d = ImageDraw.Draw(ikon)
    r = S * 0.118
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 255, 255, 255))
    # Tiga titik "sedang mengetik".
    for k in (-1, 0, 1):
        x = cx + k * S * 0.068
        rr = S * 0.026
        d.ellipse([x - rr, cy - rr, x + rr, cy + rr], fill=(18, 140, 100, 255))
    return ikon


def main():
    besar = gambar()
    besar.resize((512, 512), Image.LANCZOS).save(OUT / "icon.png")
    daftar = [16, 24, 32, 48, 64, 128, 256]
    besar.resize((256, 256), Image.LANCZOS).save(
        OUT / "icon.ico", format="ICO", sizes=[(s, s) for s in daftar]
    )
    (OUT / "icon-128.rgba").write_bytes(besar.resize((128, 128), Image.LANCZOS).tobytes())


if __name__ == "__main__":
    main()
