<div align="center">

<img src="assets/icon.png" width="128" alt="Ikon RustWA">

# RustWA

**Klien WhatsApp Desktop tidak resmi untuk Windows, ditulis dengan Rust.**
Antarmuka native (egui, bukan WebView), ringan, dan berbahasa Indonesia.

[![Windows](https://github.com/LippyyDev/Whatsapp-Rust/actions/workflows/windows.yml/badge.svg)](https://github.com/LippyyDev/Whatsapp-Rust/actions/workflows/windows.yml)
![Status](https://img.shields.io/badge/status-beta-orange)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6)
![Rust](https://img.shields.io/badge/Rust-1.95%2B%20%C2%B7%20edition%202024-B7410E)
![UI](https://img.shields.io/badge/UI-egui%20%2B%20wgpu-25D366)

</div>

> [!WARNING]
> RustWA adalah **proyek belajar** dan **tidak berafiliasi** dengan WhatsApp atau Meta. Memakai klien tidak resmi bisa melanggar ketentuan WhatsApp dan **berisiko akun dibatasi atau diblokir**. Gunakan nomor cadangan dan tanggung risikonya sendiri.

<p align="center">
  <img src="docs/screenshots/chat.png" width="49%" alt="Percakapan">
  <img src="docs/screenshots/grup.png" width="49%" alt="Grup dengan polling">
  <img src="docs/screenshots/info-grup.png" width="49%" alt="Info grup">
  <img src="docs/screenshots/cari.png" width="49%" alt="Cari di dalam chat">
  <img src="docs/screenshots/lampiran.png" width="49%" alt="Lampiran">
  <img src="docs/screenshots/status.png" width="49%" alt="Status">
  <img src="docs/screenshots/saluran.png" width="49%" alt="Saluran">
  <img src="docs/screenshots/pengaturan.png" width="49%" alt="Pengaturan">
</p>

## Daftar isi

- [Fitur](#fitur)
- [Keterbatasan versi beta](#keterbatasan-versi-beta)
- [Unduh dan pasang](#unduh-dan-pasang)
- [Data dan privasi](#data-dan-privasi)
- [Pemecahan masalah](#pemecahan-masalah)
- [Membangun dari kode sumber](#membangun-dari-kode-sumber)
- [Arsitektur](#arsitektur)
- [Status pengujian](#status-pengujian)
- [Berkontribusi](#berkontribusi)
- [Lisensi dan kredit](#lisensi-dan-kredit)

## Fitur

**Akun**
- Tautkan lewat **kode QR** atau **nomor telepon** (kode 8 karakter dimasukkan di ponsel); sesi tersimpan dan tersambung ulang otomatis.
- Keluar (logout) mencabut perangkat dan menghapus seluruh data lokal.

**Chat**
- Daftar chat pribadi dan grup dari pesan masuk dan sinkronisasi riwayat ponsel, dengan nama kontak, foto profil, dan nomor lengkap (`+62 812-3456-7890 ~NamaProfil`).
- Cari chat (nama, isi, nomor), filter Semua/Belum dibaca/Grup, **chat baru dengan nomor**.
- **Arsipkan, sematkan, bisukan, tandai dibaca/belum dibaca**, ikut tersinkron dengan ponsel.
- Indikator **"sedang mengetik…"** dua arah.
- **Panel info kontak/grup** (klik nama di atas chat): foto, nomor, info/deskripsi, media dan dokumen, pesan berbintang, anggota grup beserta admin, bisukan, **blokir**, **keluar grup**, **kosongkan** dan **hapus chat**.
- **Cari di dalam chat** (Ctrl+Shift+F): klik hasil untuk melompat ke pesannya.
- **Ekspor chat** ke berkas `.txt`.

**Pesan**
- Kirim dan terima teks dengan format WhatsApp (`*tebal*`, `_miring_`, `~coret~`, ``` `mono` ```), tautan dengan **kartu pratinjau**, emoji berwarna, dan sebutan `@nama`.
- Centang terkirim/sampai/dibaca (biru); tanda dibaca dikirim saat chat dibuka.
- Menu pesan lewat panah ⌄ (atau klik kanan): **reaksi** (+ pemilih emoji), **balas**, balas secara pribadi, **salin**, **teruskan**, **bintangi**, **pilih banyak pesan**, **edit** (15 menit), **hapus** untuk saya/untuk semua orang.
- Ambil pesan lama dari ponsel; lengkapi foto dan kutipan pada pesan lama.

**Lampiran**
- Lihat foto dan stiker (**stiker bergerak ikut diputar**); video, dokumen, dan pesan suara dibuka dengan aplikasi bawaan Windows; lokasi dan kartu kontak ditampilkan.
- **Polling**: pilih jawaban, lihat jumlah suara dan siapa yang memilih, dan **buat polling** sendiri.
- **Kirim foto, video, audio, dan dokumen** lewat tombol **+** atau seret berkas ke jendela.

**Tab lain**
- **Status** (24 jam terakhir, Terbaru/Sudah dilihat, maju otomatis), **Saluran** (kiriman terbaru, foto dan jumlah pengikut), **Komunitas** (beserta grupnya), **Panggilan** (catatan panggilan; panggilan masuk bisa ditolak).

**Aplikasi**
- **Pengaturan**: profil (foto, nama, info), privasi akun, tema terang/gelap/ikuti Windows, unduh otomatis, notifikasi, penyimpanan.
- **Notifikasi Windows** untuk pesan baru dan jumlah belum dibaca di judul jendela.
- **Pintasan keyboard** seperti WhatsApp Desktop (Ctrl+N, Ctrl+F, Ctrl+Shift+F, Ctrl+Tab, Ctrl+E, …).
- Installer per pengguna (tanpa hak admin) dengan pencopot.

Status lengkap per fitur dibanding WhatsApp Desktop ada di [docs/AUDIT-FITUR.md](docs/AUDIT-FITUR.md).

## Keterbatasan versi beta

Versi ini masih **beta**. Yang perlu diketahui sebelum memakainya:

- **Panggilan suara/video belum bisa** dilakukan atau dijawab; panggilan masuk hanya bisa ditolak.
- **Video, GIF, dan pesan suara tidak diputar di dalam aplikasi**; semuanya dibuka di pemutar Windows. Stiker animasi Lottie tampil sebagai penanda.
- **Belum bisa merekam pesan suara**, mengirim stiker/GIF, atau membuat status (pustaka mewajibkan daftar penerima status disusun sendiri; ditunda supaya status tidak terkirim ke orang yang salah).
- **Saluran hanya bisa dibaca** (tanpa reaksi dan balasan).
- Polling yang tersimpan sebelum versi ini tidak bisa dipilih dari RustWA (kuncinya tidak ikut tersimpan); pilih lewat ponsel.
- **Satu akun saja**; belum ada kunci aplikasi/chat atau ikon di system tray.
- **Riwayat lokal tidak terenkripsi** (`riwayat.db`); lindungi akun Windows Anda.
- Pesan yang tersimpan oleh versi lama dapat tampil sebagai penanda (`[Gambar]`) sampai dilengkapi lewat **⋮ → Perbarui pesan dari ponsel**.
- Emoji gabungan (keluarga, warna kulit, bendera) tampil terpecah.
- Hanya **Windows 10/11 64-bit**. Installer belum bertanda tangan digital (SmartScreen akan memperingatkan).
- Bisa berhenti bekerja bila WhatsApp mengubah protokolnya, sampai pustaka `whatsapp-rust` diperbarui.

## Unduh dan pasang

Tidak perlu memasang Rust; semua berkas dibangun oleh GitHub Actions.

1. Buka tab **[Actions](https://github.com/LippyyDev/Whatsapp-Rust/actions/workflows/windows.yml)**, pilih run terbaru yang hijau.
2. Di bagian **Artifacts**, unduh `rustwa-installer-windows-x64` (installer, disarankan) atau `rustwa-windows-x64` (`.exe` portabel). Perlu masuk ke akun GitHub; hasilnya `.zip`, ekstrak dulu.
3. Jalankan `RustWA-Setup-<versi>.exe`. Dipasang per pengguna di `%LOCALAPPDATA%\Programs\RustWA`, tanpa hak administrator.
4. Bila SmartScreen menampilkan "Windows protected your PC": **More info → Run anyway**.
5. Di ponsel: **WhatsApp → Pengaturan → Perangkat Tertaut → Tautkan Perangkat**, lalu pindai kode QR.

> [!NOTE]
> Memperbarui dari versi lama yang bernama **Obrolan**: cukup pasang RustWA. Installer mencopot Obrolan, dan data (sesi, riwayat) dipindahkan otomatis saat RustWA pertama kali dibuka, jadi tidak perlu memindai QR lagi.

`.exe` sudah menyertakan runtime C (tidak butuh *Visual C++ Redistributable*). Grafis memakai wgpu (DirectX 12/Vulkan/OpenGL).

## Data dan privasi

Tidak ada server perantara: RustWA tersambung langsung ke WhatsApp seperti WhatsApp Web. Semua data ada di `%APPDATA%\RustWA`:

| Berkas | Isi |
| --- | --- |
| `sesi.db` | Kunci dan sesi WhatsApp (**rahasia**, jangan dibagikan) |
| `riwayat.db` | Chat, pesan, nama kontak (tanpa enkripsi) |
| `foto\`, `media\` | Foto profil dan lampiran yang sudah diunduh |
| `pengaturan.txt` | Pengaturan lokal (tema, notifikasi) |
| `rustwa.log` | Log aplikasi tanpa isi pesan; tetap periksa sebelum dibagikan |

Folder bisa dipindah dengan variabel lingkungan `RUSTWA_DATA_DIR`. **Pengaturan → Keluar** mencabut perangkat dari akun lalu menghapus semua berkas di atas.

## Pemecahan masalah

**Kode QR tidak muncul / "Menunggu kode QR dari server…"** — layar menampilkan galat terakhir dan dugaan penyebab setelah 12 detik, dengan tombol **Coba lagi** dan **Buka folder log**. Penyebab umum:
- Antivirus yang memindai HTTPS (Kaspersky, ESET, Avast, Bitdefender), VPN, atau proxy kantor. Matikan sementara lalu **Coba lagi**.
- Jaringan memblokir `web.whatsapp.com` (versi WhatsApp Web diambil dari sana sebelum menyambung).
- DNS, firewall, atau IPv6 bermasalah. Coba jaringan lain (mis. hotspot ponsel).

**Foto profil atau lampiran tidak muncul** — pastikan tersambung. Kegagalan tercatat di `rustwa.log` (cari `foto profil` atau `lampiran`).

**Jendela gagal terbuka** — biasanya driver grafis; aplikasi menampilkan kotak pesan berisi penyebabnya.

Saat melapor masalah, sertakan potongan `rustwa.log` yang relevan (lihat [CONTRIBUTING.md](CONTRIBUTING.md)).

## Membangun dari kode sumber

Butuh Rust 1.95 atau lebih baru.

```bash
cargo test                               # semua uji (200+)
cargo run --release                      # jalankan (akan menyambung ke WhatsApp)
cargo run --example pratinjau -- chat    # lihat UI dengan data contoh, tanpa jaringan
```

Layar pratinjau: `qr`, `nomor`, `kode`, `kedaluwarsa`, `chat`, `grup`, `info`, `infogrup`, `cari`, `berbintang`, `polling`, `media`, `balas`, `status`, `saluran`, `komunitas`, `panggilan`, `pengaturan`, `privasi`, `logout`. Tambahkan `RUSTWA_TEMA=terang` untuk tema terang.

Installer dibuat dengan NSIS (`installer/rustwa.nsi`); lihat workflow [`.github/workflows/windows.yml`](.github/workflows/windows.yml).

## Arsitektur

UI berjalan di thread utama (egui), sedangkan koneksi WhatsApp ([whatsapp-rust](https://crates.io/crates/whatsapp-rust)) berjalan di thread tokio terpisah; keduanya berkomunikasi lewat channel (`Command` ke backend, `BackendEvent` ke UI). Pesan disimpan ke SQLite **sebelum** pustaka mengonfirmasi ke server, jadi tidak ada pesan yang hilang bila aplikasi tertutup mendadak. Logika dipisah dari UI supaya bisa diuji tanpa jaringan dan tanpa jendela.

| Modul | Peran |
| --- | --- |
| `model`, `state` | Tipe data, aturan nama/nomor, keadaan layar (murni, teruji) |
| `store` | SQLite: chat, pesan, nama, reaksi, lampiran, panggilan (idempoten, migrasi skema) |
| `convert` | Penerjemah tipe pustaka (protobuf WhatsApp) ke model aplikasi |
| `backend`, `net`, `diag` | Thread tokio: bot, unduh/unggah, aksi chat, dialer jaringan, diagnosis |
| `app`, `chatview`, `panel_info`, `bagian`, `layar_pengaturan` | UI: daftar chat, percakapan, panel info/cari, tab Status/Saluran/Komunitas/Panggilan, Pengaturan |
| `media`, `avatar`, `emoji`, `richtext`, `icons`, `theme` | Lampiran, foto profil, pemilih emoji, format teks, ikon, tema |
| `pengaturan`, `notifikasi`, `paths`, `titlebar` | Pengaturan lokal, notifikasi Windows, lokasi data, bilah judul |

## Status pengujian

- **Otomatis (CI, setiap push):** 200+ uji unit dan UI tanpa jendela di Windows, build rilis, pemeriksaan `.exe` bisa dimulai, serta uji pasang dan copot installer secara senyap.
- **Manual:** penautan QR, sinkronisasi riwayat, mengirim/menerima pesan, foto profil, dan lampiran sudah dicoba pemilik repositori di Windows dengan akun sungguhan pada versi-versi sebelumnya.
- **Belum teruji di dunia nyata:** fitur yang lebih baru (kirim berkas, notifikasi, Pengaturan, saluran, status, panel info, blokir, keluar grup, hapus/kosongkan chat, polling, tautan dengan nomor telepon, stiker bergerak) baru diuji lewat uji otomatis dan pratinjau tanpa akun sungguhan; laporkan bila ada yang tidak berjalan.

Lihat [CHANGELOG.md](CHANGELOG.md) untuk riwayat perubahan.

## Berkontribusi

Laporan bug, ide, dan pull request dipersilakan. Baca [CONTRIBUTING.md](CONTRIBUTING.md); untuk masalah keamanan lihat [SECURITY.md](SECURITY.md).

## Lisensi dan kredit

Lisensi kode **belum ditentukan** oleh pemilik repositori; sampai ada lisensi, kode ini secara bawaan belum boleh dipakai ulang pihak lain.

- [whatsapp-rust](https://crates.io/crates/whatsapp-rust) — pustaka protokol WhatsApp Web.
- [egui / eframe](https://github.com/emilk/egui) — antarmuka.
- [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) (Microsoft, MIT) — ikon; lihat `assets/ikon/LISENSI-FLUENT.txt`.
- [ZapFast](https://github.com/crmne/zapfast) — rujukan fitur klien egui lain.

WhatsApp adalah merek dagang WhatsApp LLC/Meta. RustWA tidak berafiliasi, didukung, atau disponsori oleh mereka; ikon dan nama aplikasi ini adalah desain sendiri.
