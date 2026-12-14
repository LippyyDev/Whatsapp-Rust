//! Warna bilah judul jendela.
//!
//! Bilah judul digambar Windows, bukan aplikasi, sehingga secara bawaan
//! mengikuti warna aksen sistem (mis. biru) dan tidak cocok dengan tema gelap
//! atau terang aplikasi. Di Windows 11 kita bisa meminta DWM memakai warna
//! tertentu; di Windows 10 hanya mode gelap/terang yang berlaku.

use eframe::egui::Color32;

use crate::theme::Palette;

/// Format `COLORREF` Windows: `0x00BBGGRR`.
pub fn colorref(warna: Color32) -> u32 {
    u32::from(warna.r()) | (u32::from(warna.g()) << 8) | (u32::from(warna.b()) << 16)
}

/// Menyetel warna bilah judul agar cocok dengan palet. Mengembalikan `true`
/// bila jendela ditemukan (di sistem selain Windows selalu `true`, tanpa efek).
#[cfg(windows)]
pub fn terapkan(frame: &eframe::Frame, pal: &Palette) -> bool {
    use std::ffi::c_void;

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            atribut: u32,
            nilai: *const c_void,
            ukuran: u32,
        ) -> i32;
    }
    // Windows 10 versi awal memakai 19, versi sesudahnya 20; yang tidak dikenal diabaikan.
    const DWMWA_USE_IMMERSIVE_DARK_MODE_LAMA: u32 = 19;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    // Hanya Windows 11 (build 22000 ke atas).
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;

    let Ok(handle) = frame.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return false;
    };
    let hwnd = win.hwnd.get() as *mut c_void;
    let atur = |atribut: u32, nilai: u32| {
        // SAFETY: `hwnd` milik jendela kita yang masih hidup selama `frame`
        // dipinjam, dan `nilai` adalah 4 byte valid selama pemanggilan.
        let hasil =
            unsafe { DwmSetWindowAttribute(hwnd, atribut, (&nilai as *const u32).cast(), 4) };
        if hasil != 0 {
            log::debug!("DwmSetWindowAttribute({atribut}) ditolak: {hasil:#x}");
        }
    };
    atur(DWMWA_USE_IMMERSIVE_DARK_MODE_LAMA, u32::from(pal.dark));
    atur(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(pal.dark));
    atur(DWMWA_CAPTION_COLOR, colorref(pal.header_bg));
    atur(DWMWA_TEXT_COLOR, colorref(pal.text));
    atur(DWMWA_BORDER_COLOR, colorref(pal.divider));
    true
}

#[cfg(not(windows))]
pub fn terapkan(_frame: &eframe::Frame, _pal: &Palette) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_berurutan_biru_hijau_merah() {
        assert_eq!(colorref(Color32::from_rgb(0x11, 0x22, 0x33)), 0x0033_2211);
        assert_eq!(colorref(Color32::BLACK), 0);
        assert_eq!(colorref(Color32::WHITE), 0x00FF_FFFF);
    }
}
