# Audit fitur: WhatsApp Desktop vs RustWA

Dokumen ini membandingkan fitur WhatsApp Desktop (Windows) dengan RustWA,
fitur demi fitur, lalu mencatat apakah pustaka `whatsapp-rust` 0.8 sudah
menyediakan API-nya. Tujuannya supaya jelas apa yang sudah jalan, apa yang
belum, dan apa yang memang tidak mungkin dari klien tidak resmi.

Keterangan status:

- ✅ **Ada**: sudah berfungsi di RustWA.
- 🟡 **Sebagian**: ada, tetapi belum selengkap WhatsApp.
- ❌ **Belum**: belum dibuat di RustWA.
- ⛔ **Tidak bisa**: tidak tersedia untuk perangkat tertaut, atau pustaka belum mendukung.

Kolom "Pustaka" merujuk ke `whatsapp-rust` 0.8: ✔ ada API-nya, ✖ tidak ada.

Terakhir diperbarui bersama commit yang menambahkan panel info, cari di dalam chat, polling, tautan dengan nomor telepon, pratinjau tautan, stiker bergerak, dan ekspor chat.

## 1. Akun dan koneksi

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Tautkan dengan kode QR | ✅ | ✔ | QR di jendela, diperbarui otomatis. |
| Tautkan dengan nomor telepon (kode 8 karakter) | ✅ | ✔ `pair_with_code` | Layar penautan → "Tautkan dengan nomor telepon". |
| Sesi tersimpan, sambung ulang otomatis | ✅ | ✔ | `sesi.db` di `%APPDATA%\RustWA`. |
| Keluar (logout) dan hapus data lokal | ✅ | ✔ | Sesi, riwayat, foto, dan lampiran dihapus. |
| Banyak akun dalam satu jendela | ❌ | ✔ (satu klien per akun) | Butuh pemilih akun. |
| Kunci aplikasi (PIN/sandi) | ❌ | — | Fitur lokal; tahap berikutnya. |

## 2. Daftar chat

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Daftar chat pribadi dan grup, urut terbaru | ✅ | ✔ | |
| Nama kontak, subjek grup | ✅ | ✔ | Dari riwayat, buku kontak, daftar grup. |
| Nomor lengkap untuk yang bukan kontak (`+62 812-…`) | ✅ | ✔ peta LID↔nomor | Dulu tampil "Kontak …1234". |
| Foto profil | ✅ | ✔ `pictures().lookup` | Diperbaiki: dulu tidak pernah dicoba ulang setelah gagal saat aplikasi baru dibuka. |
| Pratinjau pesan terakhir, centang, jam | ✅ | ✔ | Lampiran tampil sebagai "📷 Foto", "📄 nama.pdf", dll. |
| Lencana jumlah belum dibaca | ✅ | ✔ | |
| Cari chat (nama, isi, nomor) | ✅ | — | Nomor bisa dicari tanpa spasi/tanda hubung, juga `08…`. |
| Filter Semua / Belum dibaca / Grup | ✅ | — | |
| Filter Favorit, Daftar (label) | ❌ | ✔ label | |
| Arsipkan / batalkan arsip | ✅ | ✔ `chat_actions().archive_chat` | Menu klik-kanan; ikut berubah di ponsel. |
| Sematkan chat | ✅ | ✔ `pin_chat` | Chat disematkan di atas dengan ikon paku. |
| Bisukan (8 jam, 1 minggu, selalu) | ✅ | ✔ `mute_chat_until` | Ikon bisu, lencana abu-abu. |
| Tandai belum dibaca / sudah dibaca | ✅ | ✔ `mark_chat_as_read` | |
| Hapus chat, kosongkan chat | ✅ | ✔ `delete_chat`, `clear_chat_with_options` | Menu ⋮ atau panel info; ikut ke ponsel, dan sebaliknya. Pesan berbintang disimpan saat mengosongkan. |
| Kunci chat | ❌ | ✔ `lock_chat` | |
| Indikator "sedang mengetik…" | ✅ | ✔ `ChatPresence`, `chatstate()` | Tampil di header dan daftar chat; status mengetik kita juga dikirim. |

## 3. Percakapan dan pesan

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Kirim dan terima teks | ✅ | ✔ | |
| Format teks (*tebal*, _miring_, ~coret~, ```mono```) | ✅ | — | |
| Tautan bisa diklik | ✅ | — | |
| Pratinjau tautan (judul + gambar) | 🟡 | ✔ `ExtendedTextMessage` | Kartu pratinjau tampil untuk pesan masuk yang membawanya; pesan yang dikirim dari RustWA belum membuat pratinjau. |
| Emoji berwarna | ✅ | — | Font Segoe UI Emoji. Urutan ZWJ (keluarga, warna kulit) dan bendera belum digabung menjadi satu gambar. |
| Pemilih emoji | ✅ | — | Di kotak ketik dan tombol "+" pada reaksi. |
| Centang: terkirim, sampai, dibaca (biru) | ✅ | ✔ | |
| Mengirim tanda "dibaca" ke pengirim | ✅ | ✔ `mark_as_read` | Saat chat dibuka. |
| Balasan dengan kutipan (tampil) | ✅ | ✔ | |
| Membalas dengan kutipan (kirim) | ✅ | ✔ `build_quote_context` | Klik kanan pesan → Balas; Esc membatalkan. |
| Pesan diteruskan (tampil) | ✅ | ✔ | |
| Meneruskan pesan (kirim) | ✅ | ✔ `forward_message` | Dialog pilih chat; lampiran diteruskan tanpa unggah ulang. |
| Pesan diedit (tampil) | ✅ | ✔ | |
| Mengedit pesan sendiri | ✅ | ✔ `edit_message` | Pesan teks, dalam 15 menit. |
| Pesan dihapus untuk semua (tampil) | ✅ | ✔ | |
| Menghapus pesan (untuk saya / semua) | ✅ | ✔ `revoke_message`, `delete_message_for_me` | Untuk semua: pesan sendiri, ± 2 hari. |
| Reaksi emoji (tampil dan kirim) | ✅ | ✔ `send_reaction` | Pil reaksi di bawah gelembung (arahkan kursor untuk melihat siapa); 6 reaksi cepat di menu klik kanan. Reaksi dari riwayat lama belum ikut. |
| Bintangi pesan | ✅ | ✔ `star_message` | Bintang tampil di gelembung; ikut ke ponsel. Daftar "Pesan berbintang" per chat di menu ⋮ dan panel info. |
| Sematkan pesan | ❌ | ✔ `pin_message` | |
| Salin teks pesan | ✅ | — | Klik kanan → Salin, atau seleksi teks. |
| Mention `@nama` | ✅ | ✔ `mentioned_jid` | `@angka` tampil sebagai `@Nama` berwarna; menyebut orang saat mengetik belum ada. |
| Pesan sementara (disappearing) | 🟡 | ✔ | Pesan tampil; pengaturan timer belum ada. |
| Pesan sekali lihat | ❌ | ✔ | |
| Muat pesan lebih lama dari ponsel | ✅ | ✔ `fetch_message_history` | Tombol di atas percakapan dan menu ⋮; "Perbarui pesan dari ponsel" melengkapi foto/stiker/kutipan pesan lama. |
| Menu pesan lewat panah ⌄ saat kursor di atas pesan | ✅ | — | Juga tombol emoji di samping gelembung dan klik kanan. |
| Pilih banyak pesan | ✅ | — | Salin, teruskan, bintangi, hapus. |
| Balas secara pribadi / kirim pesan ke anggota grup | ✅ | — | |
| Cari di dalam chat | ✅ | — | Ikon kaca pembesar / Ctrl+Shift+F; klik hasil untuk melompat dan menyorot pesannya. |

## 4. Lampiran

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Foto (lihat) | ✅ | ✔ `download` | Diunduh otomatis saat terlihat; klik membuka penampil layar penuh (zoom, geser, berikut/sebelumnya, simpan sebagai). |
| Stiker (lihat) | ✅ | ✔ | Tampil tanpa gelembung; stiker WebP bergerak diputar (maks. 90 bingkai). Stiker Lottie tampil sebagai penanda. |
| Video, GIF (lihat) | ✅ | ✔ | Diputar di dalam aplikasi (MP4/H.264 + suara AAC): putar/jeda, bilah waktu. Format selain H.264 dibuka di aplikasi lain. |
| Pesan suara, audio | ✅ | ✔ | Diputar di gelembung: gelombang suara, lompat, kecepatan 1×/1,5×/2× (nada ikut naik). |
| Dokumen | ✅ | ✔ | Nama, jenis, halaman, ukuran, gambar halaman pertama; klik membuka pratinjau (PDF per halaman, berkas teks) atau aplikasi lain. |
| Lokasi | ✅ | — | Nama + alamat; klik membuka Google Maps. |
| Kartu kontak | ✅ | — | |
| Polling | ✅ | ✔ `polls()` | Memilih (satu/banyak), jumlah suara, nama pemilih, membuat polling (tombol +). Polling yang tersimpan oleh versi lama tidak bisa dipilih karena kuncinya tidak tersimpan. |
| Mengirim foto, video, audio, dokumen | ✅ | ✔ `upload` + `media::*_message` | Tombol + (dialog berkas) atau seret ke jendela; keterangan dan balasan ikut. Video dikirim tanpa gambar kecil. |
| Mengirim stiker, merekam pesan suara | ❌ | ✔ | |
| Pesan lama sebelum versi ini | ⛔ | — | Tersimpan sebagai penanda teks tanpa data unduhan; tautkan ulang untuk mengambil riwayat baru. |

## 5. Grup dan komunitas

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Daftar grup yang diikuti | ✅ | ✔ | |
| Nama dan avatar pengirim di grup | ✅ | ✔ | |
| Info grup (anggota, admin, deskripsi) | ✅ | ✔ `fetch_metadata` | Panel info: deskripsi, pembuat, anggota dengan admin; subjudul header berisi nama anggota. |
| Keluar grup | ✅ | ✔ `leave` | Panel info grup. |
| Buat grup, tambah/keluarkan anggota | ❌ | ✔ | |
| Tautan undangan | ❌ | ✔ | |
| Komunitas | ✅ | ✔ `community()` | Tab Komunitas: komunitas dan grupnya dari daftar grup; klik untuk membuka chat. |

## 6. Status, saluran, panggilan

| Fitur | Status | Pustaka | Catatan |
|---|---|---|---|
| Melihat status kontak | ✅ | ✔ (pesan `status@broadcast`) | Tab Status: daftar 24 jam terakhir dan penampil (teks berwarna, foto). Status dari sebelum versi ini tidak ada. |
| Membuat status | ❌ | ✔ `status()` | Pustaka mewajibkan daftar penerima disusun sendiri dari privasi status dan buku kontak; ditunda supaya status tidak terkirim ke orang yang salah. |
| Saluran (channels) | 🟡 | ✔ `newsletter()` | Tab Saluran: daftar yang diikuti dan 40 kiriman terbaru (hanya baca, gambar kecil). |
| Notifikasi panggilan masuk + tolak | ✅ | ✔ `IncomingCall`, `voip().reject_call` | Kotak di atas jendela dengan tombol Tolak; tab Panggilan mencatat masuk/tak terjawab/ditolak. |
| Panggilan suara/video | ⛔ | 🟡 fitur `voip` eksperimental | Belum layak untuk aplikasi ini. |

## 7. Aplikasi desktop

| Fitur | Status | Catatan |
|---|---|---|
| Tema gelap/terang ikut Windows, bilah judul ikut tema | ✅ | |
| Warna aksen, ukuran tampilan, wallpaper chat | ✅ | Pengaturan → Tampilan: 7 aksen, 80–150%, pola/polos/gradien/gambar sendiri. |
| Liquid Glass (di luar WhatsApp Desktop) | ✅ | Kaca cair liquid-rust di panel, header, kotak ketik, gelembung; tingkat transparansi, penyatuan, pembiasan, keburaman, dispersi, kilau bisa diatur. |
| Notifikasi Windows untuk pesan baru | ✅ | Saat jendela tidak aktif; chat bisu tidak; isi bisa disembunyikan. Klik notifikasi belum membuka chat. |
| Jumlah belum dibaca di judul jendela/taskbar | ✅ | |
| Ikon di system tray | ❌ | |
| Pengaturan (privasi, notifikasi, unduh otomatis, tema, penyimpanan) | ✅ | Halaman Pengaturan di rel kiri. |
| Profil sendiri (nama, info, foto) | ✅ | Pengaturan → Profil. |
| Blokir kontak | ✅ | Panel info kontak, dengan konfirmasi. |
| Pintasan keyboard | ✅ | Ctrl+N, Ctrl+F, Ctrl+Shift+F, Ctrl+Tab, Ctrl+E, Ctrl+Shift+M/U, Esc; daftar di Pengaturan → Bantuan. |
| Ekspor chat | ✅ | Menu ⋮ → Ekspor chat (berkas .txt, tanpa lampiran). |
| Penginstal Windows | ✅ | NSIS, per pengguna. |

## Rujukan klien lain

Proyek lain yang dipakai sebagai pembanding fitur (bukan sumber kode):

- **ZapFast** ([crmne/zapfast](https://github.com/crmne/zapfast), MIT):
  klien egui di atas `whatsapp-rust`, sama seperti RustWA. README-nya
  menyebut balasan, edit, reaksi, teruskan, kirim foto/berkas/stiker/GIF/
  polling/pesan suara, pemutaran video dan pesan suara di dalam aplikasi,
  memuat riwayat lama saat menggulir, ekspor riwayat, beberapa akun, kunci
  aplikasi/chat, notifikasi tray, tema kustom, dan bahasa Indonesia.
- **rust-meow** ([thinkter/rust-meow](https://github.com/thinkter/rust-meow)):
  klien Tauri dengan proses whatsmeow (Go).
- **Papo** ([codeberg AmanoTeam/Papo](https://codeberg.org/AmanoTeam/Papo)):
  klien GTK berbahasa Rust.
- **wptui** ([Andiveli/wptui](https://github.com/Andiveli/wptui)):
  klien terminal (Ratatui).

## Dibandingkan ZapFast

Fitur ZapFast yang sudah ada di RustWA: balasan, edit, reaksi, teruskan,
kirim foto/berkas, polling (memilih dan membuat), stiker bergerak, memuat
riwayat lama dari ponsel, ekspor riwayat, tautan dengan kode nomor telepon,
pintasan keyboard, notifikasi, tema terang/gelap/sistem, bahasa Indonesia.
Juga sudah: memutar video dan pesan suara di dalam aplikasi. Yang belum:
merekam dan mengirim pesan suara; mengirim stiker dan GIF; beberapa akun dalam satu
jendela; kunci aplikasi/kunci chat; ikon di system tray; pilih teks lintas
pesan.

## Urutan pengerjaan berikutnya

1. Merekam dan mengirim pesan suara (penyandi Opus Rust murni sudah
   tersedia; perlu diuji dengan mikrofon di Windows).
2. Mengirim stiker dari stiker yang pernah diterima.
3. Ikon di system tray dan klik notifikasi membuka chatnya.
4. Membuat status dengan daftar penerima yang mengikuti privasi status.
5. Kunci aplikasi (PIN) dan beberapa akun.
