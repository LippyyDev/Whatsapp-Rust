# Kebijakan keamanan

## Versi yang didukung

Hanya versi terbaru di cabang `main` yang menerima perbaikan.

## Melaporkan celah keamanan

Jangan laporkan celah keamanan lewat issue publik. Gunakan **[Report a vulnerability](https://github.com/LippyyDev/Whatsapp-Rust/security/advisories/new)** (GitHub Security Advisories) agar laporan hanya terlihat oleh pengelola.

## Data sensitif

- `%APPDATA%\RustWA\sesi.db` berisi kunci perangkat tertaut. Siapa pun yang memilikinya dapat membaca dan mengirim pesan atas nama Anda. Jangan bagikan, jangan unggah, dan jangan commit.
- `riwayat.db` dan folder `media\` berisi chat Anda **tanpa enkripsi**.
- Bila berkas tersebut bocor: buka WhatsApp di ponsel → **Perangkat Tertaut**, lalu keluarkan perangkat RustWA.

## Catatan

RustWA tidak berafiliasi dengan WhatsApp atau Meta. Masalah pada protokol WhatsApp itu sendiri harus dilaporkan ke [program bug bounty Meta](https://bugbounty.meta.com/).
