# Riwayat perubahan

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/); versi mengikuti [SemVer](https://semver.org/lang/id/).

## [Belum dirilis]

### Ditambahkan
- Panel info kontak/grup di kanan percakapan: info/deskripsi, media dan dokumen, pesan berbintang, anggota grup dengan admin, bisukan, blokir/buka blokir, keluar grup, kosongkan chat, hapus chat.
- Cari di dalam chat (Ctrl+Shift+F) dengan lompat ke pesan dan sorotan.
- Polling: memilih jawaban, hasil suara per pilihan, nama pemilih, dan membuat polling baru.
- Tautkan dengan nomor telepon (kode 8 karakter) selain kode QR.
- Kartu pratinjau tautan pada pesan yang membawanya.
- Stiker WebP bergerak diputar di dalam chat.
- Ekspor chat ke berkas teks.
- Subjudul grup berisi nama anggota; toast untuk kabar berhasil.

### Diperbaiki
- Kartu di halaman Pengaturan melebar melewati jendela sehingga tombol "Simpan" tersembunyi.
- Tema terang: kolom cari, sakelar, dan sorotan ikon rel kini terlihat.
- Hapus/kosongkan chat dari ponsel ikut diterapkan di RustWA.

## [0.1.0-beta] — belum dirilis

Rilis beta pertama dengan nama **RustWA** (sebelumnya "Obrolan").

### Ditambahkan
- Penautan lewat kode QR, sambung ulang otomatis, logout yang menghapus data lokal.
- Daftar chat pribadi/grup dengan foto profil, nomor lengkap, pencarian, filter, chat baru dengan nomor.
- Arsip, sematkan, bisukan, tandai dibaca/belum dibaca (tersinkron dengan ponsel).
- Pesan: format teks, emoji berwarna, sebutan, centang baca, indikator mengetik.
- Menu pesan: reaksi, balas, balas pribadi, salin, teruskan, bintangi, pilih banyak, edit, hapus.
- Lampiran: lihat foto dan stiker; kirim foto, video, audio, dan dokumen (tombol + atau seret berkas).
- Tab Status, Saluran, Komunitas, dan Panggilan.
- Pengaturan: profil, privasi, tema, unduh otomatis, notifikasi, penyimpanan.
- Notifikasi Windows, pintasan keyboard, installer per pengguna.
- Ikon aplikasi baru dan ikon antarmuka Fluent UI.

### Diubah
- Nama aplikasi menjadi RustWA (`rustwa.exe`). Folder data `%APPDATA%\Obrolan` dipindah otomatis ke `%APPDATA%\RustWA`; installer mencopot versi Obrolan.

### Keterbatasan yang diketahui
Lihat bagian [Keterbatasan versi beta](README.md#keterbatasan-versi-beta) di README.
