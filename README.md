# Obrolan

<img src="assets/icon.png" alt="Ikon Obrolan" width="96" align="right">

Klien desktop WhatsApp **tidak resmi** untuk Windows, ditulis dalam Rust. Ini proyek belajar: antarmukanya digambar sendiri (egui), bukan pembungkus `web.whatsapp.com`, dan protokolnya dijalankan oleh pustaka [whatsapp-rust](https://github.com/oxidezap/whatsapp-rust).

Tampilannya sengaja dibuat mirip WhatsApp Desktop (tata letak dan warna tema gelap/terang), tetapi nama, ikon, dan seluruh kodenya milik proyek ini. Proyek ini **bukan produk WhatsApp atau Meta** dan tidak berafiliasi dengan keduanya.

| Chat | Penautan QR |
| --- | --- |
| ![Pratinjau chat](docs/pratinjau-chat.png) | ![Pratinjau penautan](docs/pratinjau-qr.png) |

> Gambar di atas adalah pratinjau dengan **data contoh** (bukan akun nyata), dirender di Linux lewat `cargo run --example pratinjau`. Tampilan di Windows memakai font Segoe UI bila tersedia sehingga akan sedikit berbeda.

## Peringatan penting

- **Risiko akun diblokir.** Klien tidak resmi melanggar ketentuan layanan WhatsApp. Akun yang dipakai bisa dibatasi atau ditangguhkan, kapan saja, tanpa peringatan. **Pakai nomor cadangan**, bukan nomor utama Anda.
- **Database sesi berisi kunci akun** (`sesi.db`). Siapa pun yang memegang berkas itu bisa bertindak sebagai perangkat Anda. Jangan dibagikan, jangan di-commit, jangan dikirim ke siapa pun.
- **Riwayat pesan disimpan tanpa enkripsi** di komputer ini (`riwayat.db`). Perlakukan seperti data pribadi. Tombol logout menghapusnya.
- Proyek ini belum pernah diuji dengan akun WhatsApp sungguhan oleh pembuatnya (lihat [Status pengujian](#status-pengujian)). Anda yang pertama mencoba, dengan risikonya sendiri.

## Fitur (MVP)

- **Tautkan lewat QR**: kode QR tampil di jendela aplikasi. Sesi disimpan di SQLite lokal dan tersambung otomatis saat aplikasi dibuka lagi.
- **Daftar chat** dari pesan masuk dan dari sinkronisasi riwayat ponsel (didukung pustaka lewat event `HistorySync`), dengan nama kontak atau subjek grup bila tersedia. Ada pencarian dan filter *Semua / Belum dibaca / Grup*. Semua grup yang Anda ikuti ikut terdaftar.
- **Baca pesan** di chat pribadi dan grup (500 pesan terakhir per chat), dengan tampilan ala WhatsApp: balasan yang mengutip pesan asalnya, label *Diteruskan*, penanda *Diedit*, pesan yang dihapus ("Pesan ini telah dihapus"), format `*tebal*` `_miring_` `~coret~` `` `mono` ``, tautan hijau yang bisa diklik, dan emoji berwarna. Edit dan hapus dari pengirim ikut diterapkan.
- **Lampiran**: foto dan stiker diunduh otomatis lalu tampil di chat (klik foto untuk membuka ukuran penuh). Video, GIF, dokumen, dan pesan suara tampil dengan gambar kecil, durasi, atau nama berkas; klik untuk mengunduh dan membukanya dengan aplikasi bawaan Windows. Lokasi (klik membuka Google Maps), kartu kontak, dan polling (pertanyaan dan pilihan) juga tampil.
- **Nama dan nomor**: kontak tersimpan tampil dengan namanya; yang bukan kontak tampil dengan nomor lengkap (mis. `+62 812-3456-7890  ~NamaProfil`), juga untuk pengirim yang hanya dikenal lewat ID samaran WhatsApp (LID). Foto profil diambil dari server dan disimpan sementara di disk.
- **Arsip, sematkan, bisukan, tandai dibaca**: klik kanan sebuah chat. Perubahan ikut ke ponsel, dan perubahan dari ponsel ikut tampil di sini. Chat yang diarsipkan ada di baris *Diarsipkan* dan di tab arsip pada rel kiri.
- **Menu pesan** (klik kanan sebuah pesan): reaksi cepat (👍 ❤️ 😂 😮 😢 🙏), balas dengan kutipan, salin, edit pesan sendiri (15 menit), hapus untuk saya, dan hapus untuk semua orang. Reaksi orang lain tampil sebagai pil kecil di bawah gelembung.
- **Tab di rel kiri**: Panggilan (catatan panggilan masuk, tak terjawab, ditolak; panggilan masuk muncul di atas jendela dengan tombol Tolak, tetapi menjawab harus di ponsel), Status (pembaruan 24 jam terakhir dengan penampil), Saluran (daftar yang diikuti dan kiriman terbaru, hanya baca), dan Komunitas (komunitas beserta grupnya).
- **Ambil pesan dari ponsel**: tombol di atas percakapan dan menu ⋮ di header chat. "Perbarui pesan dari ponsel" melengkapi foto, stiker, dan kutipan pada pesan yang tersimpan oleh versi lama.
- **Kirim berkas**: tombol **+** di kotak ketik (Dokumen, Foto & video) atau seret berkas ke jendela chat; ada keterangan dan balasan. Foto dikirim sebagai JPEG dengan gambar kecil.
- **Pengaturan** (ikon roda gigi di rel kiri): profil (foto, nama, info), privasi akun, tema (ikuti Windows/terang/gelap), unduh otomatis, notifikasi, penyimpanan, bantuan, dan keluar.
- **Notifikasi Windows** untuk pesan baru saat jendela tidak aktif (chat bisu tidak), dan jumlah chat belum dibaca di judul jendela.
- **"Sedang mengetik…"** tampil di header dan daftar chat.
- **Kirim teks** ke chat pribadi maupun grup. Enter mengirim, Shift+Enter baris baru. Centang: jam (mengirim), satu centang (diterima server), dua centang (sampai di perangkat penerima), dua centang biru (dibaca, hanya di chat pribadi; di grup tidak dinaikkan karena tidak diketahui apakah semua anggota sudah membaca), atau tanda seru merah (gagal). Membuka chat mengirim tanda "dibaca" ke pengirim.
- **Pesan tersimpan lokal** di SQLite, jadi tidak hilang saat aplikasi ditutup. Pesan masuk disimpan dulu sebelum pustaka mengirim konfirmasi ke server (lewat `InboundDurabilityHook`).
- **Logout**: mencabut perangkat dari akun, lalu menghapus sesi, riwayat, foto profil, dan lampiran lokal.

### Belum ada

Daftar lengkap per fitur, beserta status dan rencana, ada di [docs/AUDIT-FITUR.md](docs/AUDIT-FITUR.md). Ringkasnya, yang belum ada: merekam pesan suara dan mengirim stiker; memutar video dan pesan suara di dalam aplikasi (saat ini dibuka di pemutar Windows); stiker bergerak tampil diam; memilih di polling; memulai chat baru dengan nomor; melakukan atau menjawab panggilan; membuat status; beberapa akun; kunci aplikasi. Ikon yang belum berfungsi tampil redup dengan tooltip "belum tersedia". Pesan media yang tersimpan oleh versi sebelumnya tampil sebagai penanda teks (mis. `[Gambar]`); buka chatnya lalu pilih ⋮ → **Perbarui pesan dari ponsel** agar foto, stiker, dan kutipannya diambil ulang (ponsel harus tersambung internet).

## Unduh dan jalankan (Windows 10/11, 64-bit)

Tidak perlu memasang Rust. Semua file dibangun oleh GitHub Actions. Setiap run workflow **Windows** yang hijau menghasilkan dua artifact:

| Artifact | Isi | Cocok untuk |
| --- | --- | --- |
| `obrolan-installer-windows-x64` | `Obrolan-Setup-<versi>.exe` (installer) | Pemakaian sehari-hari (disarankan) |
| `obrolan-windows-x64` | `obrolan.exe` saja | Dicoba tanpa memasang, atau dibawa di flashdisk |

Cara mengunduh: buka tab **Actions** repositori ini, pilih workflow **Windows**, buka run terbaru yang hijau, lalu unduh artifact di bagian **Artifacts** paling bawah (perlu masuk ke akun GitHub; hasilnya berkas `.zip`, ekstrak dulu).

### Memakai installer

1. Jalankan `Obrolan-Setup-<versi>.exe`. Tidak perlu hak administrator: aplikasi dipasang per pengguna di `%LOCALAPPDATA%\Programs\Obrolan`.
2. Baca halaman peringatan (risiko akun dan lokasi data), centang persetujuan, lalu **Lanjut**. Pintasan di Desktop bersifat opsional; pintasan menu Start selalu dibuat.
3. Obrolan muncul di **Pengaturan → Aplikasi → Aplikasi terpasang**. Untuk mencopot, pakai di sana (atau `Uninstall.exe` di folder pemasangan). Pencopot menanyakan apakah data (`sesi.db`, `riwayat.db`) ikut dihapus; **bawaannya tidak dihapus**. Sebelum mencopot, sebaiknya buka Obrolan dan pakai **Keluar (logout)** supaya perangkat juga dicabut dari akun WhatsApp Anda.
4. Memasang ulang versi yang lebih baru di atas yang lama bisa dilakukan; data tidak tersentuh. Bila Obrolan sedang berjalan, tutup dulu lalu pilih **Ulangi** saat diminta.

### Memakai `.exe` saja

Ekstrak `obrolan.exe` ke folder mana pun dan jalankan dengan klik ganda.

### Peringatan Windows SmartScreen

Installer dan `.exe` ini **tidak bertanda tangan digital**, sehingga Windows SmartScreen bisa menampilkan "Windows protected your PC". Pilih **More info**, lalu **Run anyway**, bila Anda memercayai sumbernya (repositori ini).

### Pertama kali dijalankan

Di jendela pertama akan muncul kode QR. Di ponsel: **WhatsApp → Pengaturan → Perangkat Tertaut → Tautkan Perangkat**, lalu pindai.

`.exe` sudah menyertakan runtime C, jadi tidak butuh *Visual C++ Redistributable*. Penggambar grafis memakai wgpu (DirectX 12/Vulkan/OpenGL), sehingga butuh driver grafis yang wajar. Bila jendela gagal terbuka, aplikasi menampilkan kotak pesan berisi penyebabnya.

### Lokasi data

Semua data ada di `%APPDATA%\Obrolan` (biasanya `C:\Users\<nama>\AppData\Roaming\Obrolan`):

| Berkas | Isi |
| --- | --- |
| `sesi.db` | Kunci dan sesi WhatsApp (**rahasia**) |
| `riwayat.db` | Chat, pesan, dan nama kontak (tanpa enkripsi) |
| `obrolan.log` | Log aplikasi (tanpa isi pesan); periksa dulu sebelum dibagikan |
| `foto\` | Foto profil kontak dan grup (tembolok, diperbarui tiap 7 hari) |
| `media\` | Lampiran yang sudah diunduh (foto, stiker, video, dokumen, pesan suara) |

Folder bisa dipindah dengan variabel lingkungan `OBROLAN_DATA_DIR`. Untuk mengeluarkan akun dari aplikasi ini, pakai tombol **Keluar (logout)**. Pustaka hanya mencabut perangkat dari akun dan tidak menghapus kunci lokal, jadi aplikasi sendiri yang menghapus `sesi.db`, `riwayat.db`, `foto\`, dan `media\`. Bila berkas masih terkunci (mis. oleh antivirus), penghapusan dituntaskan otomatis saat aplikasi dibuka lagi.

## Kode QR tidak muncul atau koneksi lama

Bila layar berhenti di "Menunggu kode QR dari server…", aplikasi belum berhasil menyambung ke WhatsApp. Setelah 12 detik (atau begitu ada galat) layar menampilkan pesan galat terakhir dari server, dugaan penyebabnya, serta tombol **Coba lagi** dan **Buka folder log**. Penyebab yang umum:

- **Antivirus yang memindai HTTPS** (fitur SSL scanning/Web Shield di Kaspersky, ESET, Avast, Bitdefender, dll.), VPN, atau proxy kantor. Pustaka hanya memercayai daftar sertifikat bawaannya sendiri, bukan daftar Windows, sehingga sambungan yang disadap ditolak. Matikan pemindaian HTTPS atau VPN sementara, lalu **Coba lagi**.
- **Pengambilan versi WhatsApp Web gagal.** Sebelum menyambung, pustaka membaca versi dari `https://web.whatsapp.com/sw.js` dan di Windows sengaja tidak melanjutkan bila itu gagal. Jaringan yang memblokir `web.whatsapp.com` atau perubahan format situsnya bisa menyebabkannya.
- **DNS, firewall, atau IPv6 bermasalah.** Coba jaringan lain (mis. hotspot ponsel).

Bagian **Rincian percobaan terakhir** di layar (dan di log) menunjukkan tiap tahap: hasil pencarian DNS, alamat IP yang dicoba (IPv6 dan IPv4 dicoba bergelombang, 250 ms berselang, supaya satu alamat yang menggantung tidak menggagalkan semuanya), kapan TCP tersambung, dan apakah server membalas. Baris "server TIDAK membalas sama sekali" berarti paket kita sampai tetapi jawabannya tidak pernah kembali, biasanya karena firewall, antivirus, atau perangkat jaringan yang menahan sambungan WebSocket/TLS.

Setiap kegagalan ditulis di `%APPDATA%\Obrolan\obrolan.log` dalam baris `Failed to connect: ...`. Setelah gagal, pustaka menunggu makin lama sebelum mencoba lagi (sampai 15 menit); tombol **Coba lagi** memulai ulang dari awal tanpa menunggu. Log tidak berisi isi pesan, tetapi periksa dulu sebelum dibagikan.

## Status pengujian

Jujur soal apa yang sudah dan belum terbukti:

**Terbukti otomatis** (`cargo test`, dijalankan di Linux oleh pembuat dan di Windows oleh GitHub Actions):

- Logika state, aturan nama kontak, penyimpanan SQLite (idempoten, urutan, belum dibaca, bertahan setelah ditutup, hapus semua), penerjemahan pesan dari tipe pustaka, penghapusan sesi, format waktu, pembuatan QR.
- `Bot` sungguhan dibangun di atas SQLite dengan hook penyimpanan pesan, dan perangkat baru terdeteksi *belum tertaut*.
- Pengiriman saat tidak tersambung berakhir `gagal` dan tersimpan, tidak menggantung.
- Semua layar UI dijalankan tanpa jendela (tema gelap dan terang) dan teks yang digambar diperiksa. Tangkapan layar di atas dari Linux.
- Workflow Windows membangun rilis dan menjalankan `obrolan.exe --versi` untuk membuktikan `.exe` bisa dimulai, lalu membangun installer dan menguji pasang serta copot secara senyap (berkas terpasang, pintasan, entri Aplikasi terpasang, data pengguna tidak ikut terhapus).

**Belum teruji sama sekali:**

- **Penautan QR sungguhan, menerima, dan mengirim pesan nyata.** Tidak ada akun WhatsApp yang dipakai saat pengembangan, sehingga seluruh jalur jaringan hanya diperiksa lewat pembacaan kode pustaka, bukan dijalankan.
- Sinkronisasi riwayat dan pembacaan nama kontak dari data nyata (hanya diuji dengan data buatan).
- Tampilan dan perilaku jendela di Windows (font, DPI, driver grafis). CI tidak membuka jendela.
- Dukungan Windows milik pustaka: README pustaka menyatakan Windows belum terkualifikasi. Build dan unit test di Windows terbukti lewat CI, tetapi koneksi nyata di Windows belum.

Bila menemukan masalah, buka issue dan sertakan potongan `obrolan.log` yang relevan.

## Membangun sendiri (opsional)

Butuh Rust 1.95 atau lebih baru.

```bash
cargo test                       # semua uji
cargo run --release              # jalankan aplikasi (akan menyambung ke WhatsApp)
cargo run --example pratinjau -- chat   # lihat UI dengan data contoh, tanpa jaringan
```

Layar pratinjau: `qr`, `kedaluwarsa`, `chat`, `grup`, `logout`.

## Struktur kode

Logika dipisah dari UI supaya bisa diuji tanpa jaringan dan tanpa jendela.

| Modul | Peran |
| --- | --- |
| `model` | Tipe data, aturan prioritas nama, fungsi tampilan murni |
| `store` | Penyimpanan SQLite (chat, pesan, nama), idempoten dan atomik per batch |
| `state` | Keadaan layar dan aturan perubahannya, murni |
| `convert` | Penerjemah tipe pustaka ke model aplikasi |
| `backend` | Thread tokio: menjalankan bot, hook penyimpanan, kirim, logout |
| `events` | Pesan antar thread UI dan backend (channel) |
| `paths` | Lokasi data dan penghapusan sesi |
| `installer/` | Skrip installer NSIS (`obrolan.nsi`) dan teks peringatan |
| `app`, `theme`, `icons`, `qr`, `format` | UI egui, warna dan font, ikon vektor, matriks QR, format waktu |

## Lisensi

Belum ditentukan oleh pemilik repositori. Tanpa lisensi, kode ini secara bawaan belum boleh dipakai ulang pihak lain.

Ikon memakai [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) dari Microsoft (lisensi MIT), dalam bentuk font kecil berisi ikon yang dipakai saja. Lihat `assets/ikon/LISENSI-FLUENT.txt` dan `assets/ikon/buat_subset.py`.
