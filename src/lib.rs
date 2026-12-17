//! RustWA: klien desktop WhatsApp tidak resmi untuk belajar.
//!
//! Logika dipisah dari UI supaya bisa diuji tanpa jaringan maupun jendela:
//!
//! - [`model`]: tipe data, aturan nama, dan fungsi tampilan murni
//! - [`store`]: penyimpanan SQLite lokal untuk chat dan pesan
//! - [`state`]: keadaan layar dan aturan perubahannya
//! - [`events`]: pesan antara thread UI dan thread backend
//! - [`paths`]: lokasi data dan penghapusan sesi

pub mod app;
pub mod avatar;
pub mod backend;
pub mod bagian;
pub mod chatview;
pub mod convert;
pub mod diag;
pub mod emoji;
pub mod events;
pub mod format;
pub mod icons;
pub mod ikon_fluent;
pub mod kaca;
pub mod layar_pengaturan;
pub mod media;
pub mod model;
pub mod net;
pub mod notifikasi;
pub mod panel_info;
pub mod paths;
pub mod pemutar;
pub mod penampil;
pub mod pengaturan;
pub mod qr;
pub mod richtext;
pub mod state;
pub mod store;
pub mod theme;
pub mod titlebar;

#[cfg(test)]
pub mod testutil;
