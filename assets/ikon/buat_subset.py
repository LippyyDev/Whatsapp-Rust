"""Membuat font ikon kecil dari Fluent UI System Icons (Microsoft, MIT).

Sumber: paket npm @fluentui/react-icons, folder lib/utils/fonts/
(FluentSystemIcons-Regular.ttf/.json dan FluentSystemIcons-Filled.ttf/.json).

Pemakaian (butuh fontTools: pip install fonttools):
    python3 buat_subset.py <folder-fonts-dari-paket-npm>

Hasil:
    assets/ikon/fluent-regular.ttf, assets/ikon/fluent-filled.ttf
    src/ikon_fluent.rs  (konstanta karakter per ikon)

Hanya glyph yang dipakai aplikasi yang diambil, jadi ukurannya beberapa KB.
Untuk menambah ikon: tambahkan namanya ke daftar di bawah lalu jalankan ulang.
"""

import json
import os
import subprocess
import sys

# Nama di aplikasi -> nama glyph Fluent (ukuran 24).
REGULAR = {
    "CHAT": "Chat24Regular",
    "TELEPON": "Call24Regular",
    "VIDEO": "Video24Regular",
    "CARI": "Search24Regular",
    "MENU": "MoreVertical24Regular",
    "STATUS": "CircleHint24Regular",
    "SALURAN": "MegaphoneLoud24Regular",
    "KOMUNITAS": "PeopleCommunity24Regular",
    "ARSIP": "Archive24Regular",
    "KELUAR": "SignOut24Regular",
    "TAMBAH": "Add24Regular",
    "EMOJI": "Emoji24Regular",
    "MIKROFON": "Mic24Regular",
    "SEMATKAN": "Pin24Regular",
    "BISU": "SpeakerMute24Regular",
    "KEMBALI": "ArrowLeft24Regular",
    "TUTUP": "Dismiss24Regular",
    "TERUSKAN": "ArrowForward24Regular",
    "DILARANG": "Prohibited24Regular",
    "UNDUH": "ArrowDownload24Regular",
    "DOKUMEN": "Document24Regular",
    "GALAT": "ErrorCircle24Regular",
    "JAM": "Clock24Regular",
    "PENGATURAN": "Settings24Regular",
    "LAMPIRAN": "Attach24Regular",
    "SALIN": "Copy24Regular",
    "BALAS": "ArrowReply24Regular",
    "EDIT": "Edit24Regular",
    "HAPUS": "Delete24Regular",
    "BINTANG": "Star24Regular",
    "PILIH": "CheckboxChecked24Regular",
    "BALAS_PRIBADI": "PersonArrowLeft24Regular",
    "PANGGILAN_MASUK": "CallInbound24Regular",
    "PANGGILAN_KELUAR": "CallOutbound24Regular",
    "PANGGILAN_TAK_TERJAWAB": "CallMissed24Regular",
    "GRUP": "People24Regular",
    "MATA": "Eye24Regular",
    "PANAH_BAWAH": "ChevronDown24Regular",
    "KAMERA_GALERI": "Image24Regular",
    "PROFIL": "PersonCircle24Regular",
    "KUNCI": "LockClosed24Regular",
    "LONCENG": "Alert24Regular",
    "TEMA": "DarkTheme24Regular",
    "PENYIMPANAN": "Storage24Regular",
    "BANTUAN": "QuestionCircle24Regular",
    "KAMERA": "Camera24Regular",
    "POLLING": "Poll24Regular",
    "TAUTAN": "Link24Regular",
    "INFO": "Info24Regular",
    "STIKER": "Sticker24Regular",
    "PONSEL": "Phone24Regular",
    "EKSPOR": "ArrowExportLtr24Regular",
    "TEKS": "TextT24Regular",
    "PAPAN_KETIK": "Keyboard24Regular",
    "ZOOM_MASUK": "ZoomIn24Regular",
    "ZOOM_KELUAR": "ZoomOut24Regular",
    "PANAH_KIRI": "ChevronLeft24Regular",
    "PANAH_KANAN": "ChevronRight24Regular",
    "SIMPAN": "Save24Regular",
    "BUKA_LUAR": "Open24Regular",
    "PDF": "DocumentPdf24Regular",
}
FILLED = {
    "CHAT_ISI": "Chat24Filled",
    "KIRIM": "Send24Filled",
    "LOKASI": "Location24Filled",
    "PUTAR": "Play24Filled",
    "SEMATKAN_ISI": "Pin24Filled",
    "BINTANG_ISI": "Star24Filled",
    "CENTANG_BULAT": "CheckmarkCircle24Filled",
    "JEDA": "Pause24Filled",
    "MIKROFON_ISI": "Mic24Filled",
    "HEADPHONE": "Headphones24Filled",
}


def subset(src_dir, gaya, ikon, keluar_ttf):
    peta = json.load(open(os.path.join(src_dir, f"FluentSystemIcons-{gaya}.json")))
    kode = {}
    for nama, glyph in ikon.items():
        if glyph not in peta:
            sys.exit(f"glyph tidak ada: {glyph}")
        kode[nama] = peta[glyph]
    unicodes = ",".join(f"U+{c:04X}" for c in sorted(set(kode.values())))
    subprocess.run(
        [
            "pyftsubset",
            os.path.join(src_dir, f"FluentSystemIcons-{gaya}.ttf"),
            f"--unicodes={unicodes}",
            f"--output-file={keluar_ttf}",
            "--no-hinting",
            "--layout-features=",
            "--name-IDs=*",
        ],
        check=True,
    )
    return kode


def main():
    src = sys.argv[1]
    akar = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    akar = os.path.dirname(akar)
    out = os.path.join(akar, "assets", "ikon")
    reg = subset(src, "Regular", REGULAR, os.path.join(out, "fluent-regular.ttf"))
    isi = subset(src, "Filled", FILLED, os.path.join(out, "fluent-filled.ttf"))
    baris = [
        "//! Dibuat oleh assets/ikon/buat_subset.py; jangan diubah manual.",
        "//! Titik kode glyph Fluent UI System Icons (Microsoft, lisensi MIT).",
        "",
    ]
    for nama, c in reg.items():
        baris.append(f"pub const {nama}: char = '\\u{{{c:X}}}';")
    baris.append("")
    baris.append("// Gaya terisi (font fluent-filled.ttf).")
    for nama, c in isi.items():
        baris.append(f"pub const {nama}: char = '\\u{{{c:X}}}';")
    baris.append("")
    baris.append("/// Semua ikon: (nama, karakter, gaya terisi?). Dipakai uji.")
    baris.append("pub const SEMUA: &[(&str, char, bool)] = &[")
    for nama in reg:
        baris.append(f'    ("{nama}", {nama}, false),')
    for nama in isi:
        baris.append(f'    ("{nama}", {nama}, true),')
    baris.append("];")
    with open(os.path.join(akar, "src", "ikon_fluent.rs"), "w") as f:
        f.write("\n".join(baris) + "\n")


if __name__ == "__main__":
    main()
