//! Dibuat oleh assets/ikon/buat_subset.py; jangan diubah manual.
//! Titik kode glyph Fluent UI System Icons (Microsoft, lisensi MIT).

pub const CHAT: char = '\u{F287}';
pub const TELEPON: char = '\u{E271}';
pub const VIDEO: char = '\u{F84D}';
pub const CARI: char = '\u{F690}';
pub const MENU: char = '\u{F557}';
pub const STATUS: char = '\u{F05C4}';
pub const SALURAN: char = '\u{E7F0}';
pub const KOMUNITAS: char = '\u{F5B1}';
pub const ARSIP: char = '\u{F13A}';
pub const KELUAR: char = '\u{F6DA}';
pub const TAMBAH: char = '\u{F10A}';
pub const EMOJI: char = '\u{F3E1}';
pub const MIKROFON: char = '\u{E7FA}';
pub const SEMATKAN: char = '\u{F602}';
pub const BISU: char = '\u{EB4B}';
pub const KEMBALI: char = '\u{F15C}';
pub const TUTUP: char = '\u{F36A}';
pub const TERUSKAN: char = '\u{F158}';
pub const DILARANG: char = '\u{F62E}';
pub const UNDUH: char = '\u{F151}';
pub const DOKUMEN: char = '\u{F379}';
pub const GALAT: char = '\u{F3F2}';
pub const JAM: char = '\u{F2DE}';
pub const PENGATURAN: char = '\u{F6AA}';
pub const LAMPIRAN: char = '\u{F1AA}';
pub const SALIN: char = '\u{F32C}';
pub const BALAS: char = '\u{F178}';
pub const EDIT: char = '\u{F3DE}';
pub const HAPUS: char = '\u{F34D}';
pub const BINTANG: char = '\u{F710}';
pub const PILIH: char = '\u{F28E}';
pub const BALAS_PRIBADI: char = '\u{F5C5}';
pub const PANGGILAN_MASUK: char = '\u{F24C}';
pub const PANGGILAN_KELUAR: char = '\u{F250}';
pub const PANGGILAN_TAK_TERJAWAB: char = '\u{F24E}';
pub const GRUP: char = '\u{F5A9}';
pub const MATA: char = '\u{E5F3}';
pub const PANAH_BAWAH: char = '\u{F2A4}';
pub const KAMERA_GALERI: char = '\u{F489}';
pub const PROFIL: char = '\u{E929}';
pub const KUNCI: char = '\u{E790}';
pub const LONCENG: char = '\u{F115}';
pub const TEMA: char = '\u{F33C}';
pub const PENYIMPANAN: char = '\u{F72C}';
pub const BANTUAN: char = '\u{F63E}';
pub const KAMERA: char = '\u{F255}';
pub const POLLING: char = '\u{F60D}';
pub const TAUTAN: char = '\u{F4E5}';
pub const INFO: char = '\u{F4A4}';
pub const STIKER: char = '\u{F727}';
pub const PONSEL: char = '\u{F5E1}';
pub const EKSPOR: char = '\u{E0C8}';
pub const TEKS: char = '\u{ED64}';
pub const PAPAN_KETIK: char = '\u{F4B9}';
pub const ZOOM_MASUK: char = '\u{F8C5}';
pub const ZOOM_KELUAR: char = '\u{F8C7}';
pub const PANAH_KIRI: char = '\u{F2AB}';
pub const PANAH_KANAN: char = '\u{F2B1}';
pub const SIMPAN: char = '\u{F680}';
pub const BUKA_LUAR: char = '\u{F583}';
pub const PDF: char = '\u{F3AD}';

// Gaya terisi (font fluent-filled.ttf).
pub const CHAT_ISI: char = '\u{F287}';
pub const KIRIM: char = '\u{F6A3}';
pub const LOKASI: char = '\u{F503}';
pub const PUTAR: char = '\u{F610}';
pub const SEMATKAN_ISI: char = '\u{F60C}';
pub const BINTANG_ISI: char = '\u{F719}';
pub const CENTANG_BULAT: char = '\u{F299}';
pub const JEDA: char = '\u{F5AC}';
pub const MIKROFON_ISI: char = '\u{E808}';
pub const HEADPHONE: char = '\u{F476}';

/// Semua ikon: (nama, karakter, gaya terisi?). Dipakai uji.
pub const SEMUA: &[(&str, char, bool)] = &[
    ("CHAT", CHAT, false),
    ("TELEPON", TELEPON, false),
    ("VIDEO", VIDEO, false),
    ("CARI", CARI, false),
    ("MENU", MENU, false),
    ("STATUS", STATUS, false),
    ("SALURAN", SALURAN, false),
    ("KOMUNITAS", KOMUNITAS, false),
    ("ARSIP", ARSIP, false),
    ("KELUAR", KELUAR, false),
    ("TAMBAH", TAMBAH, false),
    ("EMOJI", EMOJI, false),
    ("MIKROFON", MIKROFON, false),
    ("SEMATKAN", SEMATKAN, false),
    ("BISU", BISU, false),
    ("KEMBALI", KEMBALI, false),
    ("TUTUP", TUTUP, false),
    ("TERUSKAN", TERUSKAN, false),
    ("DILARANG", DILARANG, false),
    ("UNDUH", UNDUH, false),
    ("DOKUMEN", DOKUMEN, false),
    ("GALAT", GALAT, false),
    ("JAM", JAM, false),
    ("PENGATURAN", PENGATURAN, false),
    ("LAMPIRAN", LAMPIRAN, false),
    ("SALIN", SALIN, false),
    ("BALAS", BALAS, false),
    ("EDIT", EDIT, false),
    ("HAPUS", HAPUS, false),
    ("BINTANG", BINTANG, false),
    ("PILIH", PILIH, false),
    ("BALAS_PRIBADI", BALAS_PRIBADI, false),
    ("PANGGILAN_MASUK", PANGGILAN_MASUK, false),
    ("PANGGILAN_KELUAR", PANGGILAN_KELUAR, false),
    ("PANGGILAN_TAK_TERJAWAB", PANGGILAN_TAK_TERJAWAB, false),
    ("GRUP", GRUP, false),
    ("MATA", MATA, false),
    ("PANAH_BAWAH", PANAH_BAWAH, false),
    ("KAMERA_GALERI", KAMERA_GALERI, false),
    ("PROFIL", PROFIL, false),
    ("KUNCI", KUNCI, false),
    ("LONCENG", LONCENG, false),
    ("TEMA", TEMA, false),
    ("PENYIMPANAN", PENYIMPANAN, false),
    ("BANTUAN", BANTUAN, false),
    ("KAMERA", KAMERA, false),
    ("POLLING", POLLING, false),
    ("TAUTAN", TAUTAN, false),
    ("INFO", INFO, false),
    ("STIKER", STIKER, false),
    ("PONSEL", PONSEL, false),
    ("EKSPOR", EKSPOR, false),
    ("TEKS", TEKS, false),
    ("PAPAN_KETIK", PAPAN_KETIK, false),
    ("ZOOM_MASUK", ZOOM_MASUK, false),
    ("ZOOM_KELUAR", ZOOM_KELUAR, false),
    ("PANAH_KIRI", PANAH_KIRI, false),
    ("PANAH_KANAN", PANAH_KANAN, false),
    ("SIMPAN", SIMPAN, false),
    ("BUKA_LUAR", BUKA_LUAR, false),
    ("PDF", PDF, false),
    ("CHAT_ISI", CHAT_ISI, true),
    ("KIRIM", KIRIM, true),
    ("LOKASI", LOKASI, true),
    ("PUTAR", PUTAR, true),
    ("SEMATKAN_ISI", SEMATKAN_ISI, true),
    ("BINTANG_ISI", BINTANG_ISI, true),
    ("CENTANG_BULAT", CENTANG_BULAT, true),
    ("JEDA", JEDA, true),
    ("MIKROFON_ISI", MIKROFON_ISI, true),
    ("HEADPHONE", HEADPHONE, true),
];
