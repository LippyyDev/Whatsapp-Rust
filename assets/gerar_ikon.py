#!/usr/bin/env python3
"""Membuat ikon aplikasi Obrolan (desain sendiri, bukan logo WhatsApp).

Keluaran:
  assets/icon.png      256x256, untuk README
  assets/icon.ico      ikon .exe (16..256 px), dipakai build.rs di Windows
  assets/icon-128.rgba 128x128 RGBA mentah, dipakai untuk ikon jendela saat berjalan

Jalankan ulang hanya bila desain berubah (butuh Pillow): python3 assets/gerar_ikon.py
"""
from pathlib import Path
from PIL import Image, ImageDraw

BESAR = 1024  # digambar besar lalu diperkecil agar tepinya halus
OUT = Path(__file__).resolve().parent


def gradasi(ukuran):
    atas_kiri = (59, 47, 143)   # indigo
    bawah_kanan = (31, 166, 160)  # teal
    img = Image.new("RGB", (ukuran, ukuran))
    px = img.load()
    for y in range(ukuran):
        for x in range(ukuran):
            t = (x + y) / (2 * (ukuran - 1))
            px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(atas_kiri, bawah_kanan))
    return img


def gambar():
    latar = gradasi(BESAR).convert("RGBA")
    topeng = Image.new("L", (BESAR, BESAR), 0)
    ImageDraw.Draw(topeng).rounded_rectangle((0, 0, BESAR - 1, BESAR - 1), radius=int(BESAR * 0.22), fill=255)
    kanvas = Image.new("RGBA", (BESAR, BESAR), (0, 0, 0, 0))
    kanvas.paste(latar, (0, 0), topeng)

    d = ImageDraw.Draw(kanvas)
    putih = (255, 255, 255, 255)
    # gelembung chat
    kiri, atas, kanan, bawah = 190, 250, 834, 700
    d.rounded_rectangle((kiri, atas, kanan, bawah), radius=120, fill=putih)
    # ekor gelembung di kiri bawah
    d.polygon([(290, 660), (290, 840), (470, 690)], fill=putih)
    # tiga titik
    warna_titik = (59, 47, 143, 255)
    for cx in (350, 512, 674):
        d.ellipse((cx - 44, 475 - 44, cx + 44, 475 + 44), fill=warna_titik)
    return kanvas


def main():
    besar = gambar()
    besar.resize((256, 256), Image.LANCZOS).save(OUT / "icon.png")
    daftar = [16, 24, 32, 48, 64, 128, 256]
    besar.resize((256, 256), Image.LANCZOS).save(
        OUT / "icon.ico", format="ICO", sizes=[(s, s) for s in daftar]
    )
    (OUT / "icon-128.rgba").write_bytes(besar.resize((128, 128), Image.LANCZOS).tobytes())
    print("ikon dibuat di", OUT)


if __name__ == "__main__":
    main()
