//! Titik masuk aplikasi desktop RustWA.

// Di Windows, build rilis berjalan tanpa jendela konsol.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use eframe::egui;
use rustwa::app::{IKON_RGBA, IKON_UKURAN, RustWaApp};
use rustwa::backend::{Backend, Waker};
use rustwa::diag;
use rustwa::paths::DataDirs;
use rustwa::store::{SharedStore, Store};

fn main() {
    // Untuk pemeriksaan otomatis (CI): cukup membuktikan program bisa dimulai.
    // Tidak membuka jendela, folder data, maupun koneksi jaringan.
    if std::env::args().any(|a| a == "--versi" || a == "--version") {
        println!("rustwa {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let dirs = match DataDirs::default_location() {
        Some(dirs) => dirs,
        None => {
            tampilkan_galat("Tidak bisa menentukan folder data pengguna di komputer ini.");
            return;
        }
    };
    if let Err(e) = dirs.ensure() {
        tampilkan_galat(&format!(
            "Tidak bisa membuat folder data:\n{}\n\n{e}",
            dirs.root().display()
        ));
        return;
    }
    mulai_log(&dirs);
    log::info!("RustWA {} dimulai", env!("CARGO_PKG_VERSION"));

    // Riwayat pesan dibuka di sini; sesi WhatsApp dibuka oleh backend.
    let (store, galat_awal) = match Store::open(&dirs.history_db()) {
        Ok(store) => (store, None),
        Err(e) => {
            log::error!("gagal membuka riwayat: {e}");
            match Store::open_in_memory() {
                Ok(store) => (
                    store,
                    Some(format!(
                        "Database riwayat tidak bisa dibuka ({e}). Pesan tidak akan disimpan \
                         pada sesi ini."
                    )),
                ),
                Err(e) => {
                    tampilkan_galat(&format!("Database riwayat tidak bisa dibuka:\n{e}"));
                    return;
                }
            }
        }
    };
    let store: SharedStore = Arc::new(Mutex::new(store));

    let ikon = egui::IconData {
        rgba: IKON_RGBA.to_vec(),
        width: IKON_UKURAN,
        height: IKON_UKURAN,
    };
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustWA")
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([760.0, 480.0])
            .with_icon(Arc::new(ikon)),
        ..Default::default()
    };

    let dirs_app = dirs.clone();
    let dirs_app_root = dirs.root().to_path_buf();
    let hasil = eframe::run_native(
        "RustWA",
        opsi,
        Box::new(move |cc| {
            RustWaApp::setup(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let waker: Waker = Arc::new(move || ctx.request_repaint());
            let backend = match Backend::spawn(dirs_app, store.clone(), waker) {
                Ok(backend) => Some(backend),
                Err(e) => {
                    log::error!("gagal memulai backend: {e}");
                    None
                }
            };
            let galat = galat_awal.or_else(|| {
                backend
                    .is_none()
                    .then(|| "Proses latar belakang tidak bisa dimulai.".to_owned())
            });
            let mut app = RustWaApp::new(store, backend, galat);
            app.set_data_dir(dirs_app_root);
            // Format layar wgpu untuk mode Liquid Glass.
            if let Some(rs) = &cc.wgpu_render_state {
                app.set_format_layar(rs.target_format);
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = hasil {
        log::error!("jendela gagal dibuka: {e}");
        tampilkan_galat(&format!(
            "Jendela aplikasi tidak bisa dibuka:\n{e}\n\n\
             Penyebab umum: driver grafis belum terpasang atau terlalu lama. \
             Perbarui driver kartu grafis lalu coba lagi."
        ));
    }
}

/// Log ke berkas `rustwa.log` di folder data (konsol tidak ada di Windows).
/// Berkas lama dipangkas bila terlalu besar. Sengaja hanya `warn` untuk
/// pustaka lain dan `info` untuk aplikasi ini.
fn mulai_log(dirs: &DataDirs) {
    let path = dirs.root().join("rustwa.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::remove_file(&path);
    }
    let mut builder = env_logger::Builder::new();
    builder.parse_filters(&std::env::var("RUSTWA_LOG").unwrap_or_else(|_| {
        // Pustaka lain hanya peringatan/galat; untuk koneksi, jeda mencoba ulang
        // dari modul lifecycle juga dicatat karena membantu mendiagnosis.
        "warn,rustwa=info,whatsapp_rust::client::lifecycle=info".to_owned()
    }));
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        builder.target(env_logger::Target::Pipe(Box::new(file)));
    }
    let inner = builder.build();
    log::set_max_level(inner.filter());
    // TeeLogger juga menangkap kegagalan koneksi untuk ditampilkan di UI.
    let _ = log::set_boxed_logger(Box::new(diag::TeeLogger { inner }));
}

/// Menampilkan galat fatal ke pengguna. Di Windows memakai kotak pesan karena
/// build rilis tidak punya konsol; di tempat lain mencetak ke stderr.
fn tampilkan_galat(pesan: &str) {
    eprintln!("RustWA: {pesan}");
    #[cfg(windows)]
    kotak_pesan_windows("RustWA", pesan);
}

#[cfg(windows)]
fn kotak_pesan_windows(judul: &str, pesan: &str) {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn MessageBoxW(hwnd: *mut c_void, teks: *const u16, judul: *const u16, jenis: u32) -> i32;
    }
    fn lebar(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
    const MB_OK: u32 = 0x0;
    const MB_ICONERROR: u32 = 0x10;
    let (teks, judul) = (lebar(pesan), lebar(judul));
    // SAFETY: kedua buffer berakhir dengan NUL dan hidup selama pemanggilan.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            teks.as_ptr(),
            judul.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
