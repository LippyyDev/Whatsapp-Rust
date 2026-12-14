# Berkontribusi ke RustWA

Terima kasih sudah mau membantu! RustWA adalah proyek belajar, jadi pertanyaan dan saran kecil juga dipersilakan.

## Melapor bug

Buka [issue baru](https://github.com/LippyyDev/Whatsapp-Rust/issues/new/choose) dengan templat **Laporan bug** dan sertakan:
- versi RustWA dan versi Windows;
- langkah untuk mengulang masalahnya;
- potongan `%APPDATA%\RustWA\rustwa.log` yang relevan.

> [!CAUTION]
> Jangan pernah melampirkan `sesi.db`, `riwayat.db`, isi folder `media\`, kode QR, atau tangkapan layar yang memperlihatkan nomor dan isi chat orang lain. Periksa log sebelum dibagikan.

## Mengirim perubahan

1. Fork repositori dan buat cabang dari `main`.
2. Pastikan semuanya lolos sebelum membuka pull request:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
3. Untuk perubahan tampilan, periksa dengan pratinjau (tanpa akun dan jaringan), lalu lampirkan tangkapan layarnya:
   ```bash
   cargo run --example pratinjau -- chat
   ```
4. Tulis pesan commit dan teks antarmuka dalam bahasa Indonesia.

## Pedoman kode

- Logika (model, penyimpanan, konversi) dipisah dari UI dan diberi uji unit.
- Jangan pernah menautkan akun WhatsApp sungguhan di CI atau menyimpan data sesi di repositori.
- Jangan memakai logo, nama, atau aset milik WhatsApp/Meta.
