//! Notifikasi Windows untuk pesan baru.
//!
//! Supaya notifikasi bernama "Obrolan" (bukan "Windows PowerShell"),
//! aplikasi mendaftarkan AppUserModelID-nya sendiri di
//! `HKCU\Software\Classes\AppUserModelId` beserta nama dan ikon. Tidak perlu
//! hak admin, dan tidak ada yang dikirim ke luar komputer.

use std::path::Path;

use crate::model::{ChatKind, ChatMessage, NameBook, display_sender, display_title};

/// ID aplikasi untuk notifikasi Windows.
pub const APP_ID: &str = "LippyyDev.Obrolan";

/// Judul dan isi notifikasi untuk sebuah pesan masuk.
pub fn isi_notifikasi(
    msg: &ChatMessage,
    kind: ChatKind,
    names: &NameBook,
    pratinjau: bool,
) -> (String, String) {
    let judul = display_title(&msg.chat_id, kind, names);
    let isi = if !pratinjau {
        "Pesan baru".to_owned()
    } else {
        let teks = crate::chatview::teks_sebutan(&msg.preview(), names);
        if kind == ChatKind::Group {
            format!("{}: {teks}", display_sender(msg, names))
        } else {
            teks
        }
    };
    let isi: String = isi.chars().take(200).collect();
    (judul, isi)
}

/// Mendaftarkan nama dan ikon notifikasi (sekali saat aplikasi mulai).
pub fn siapkan(dir_data: &Path) {
    #[cfg(windows)]
    {
        let ikon = dir_data.join("ikon-notifikasi.png");
        if !ikon.exists() {
            let _ = std::fs::create_dir_all(dir_data);
            let _ = std::fs::write(&ikon, include_bytes!("../assets/icon.png"));
        }
        let hasil = (|| -> std::io::Result<()> {
            let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
            let (kunci, _) =
                hkcu.create_subkey(format!("Software\\Classes\\AppUserModelId\\{APP_ID}"))?;
            kunci.set_value("DisplayName", &"Obrolan")?;
            kunci.set_value("IconUri", &ikon.display().to_string())?;
            Ok(())
        })();
        if let Err(e) = hasil {
            log::warn!("nama notifikasi tidak terdaftar: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = dir_data;
}

/// Menampilkan notifikasi di utas terpisah (tidak menahan UI).
pub fn tampilkan(judul: String, isi: String) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        if let Err(e) = notify_rust::Notification::new()
            .app_id(APP_ID)
            .summary(&judul)
            .body(&isi)
            .show()
        {
            log::warn!("notifikasi gagal: {e}");
        }
    });
    #[cfg(not(windows))]
    log::debug!("notifikasi: {judul}: {isi}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NameSource;

    #[test]
    fn isi_notifikasi_pribadi_grup_dan_tanpa_pratinjau() {
        let mut names = NameBook::new();
        names.offer("62811@s.whatsapp.net", "Budi", NameSource::Resmi);
        names.offer("1203@g.us", "Keluarga", NameSource::Resmi);
        let pribadi = ChatMessage {
            chat_id: "62811@s.whatsapp.net".into(),
            sender: "62811@s.whatsapp.net".into(),
            text: "halo".into(),
            ..Default::default()
        };
        assert_eq!(
            isi_notifikasi(&pribadi, ChatKind::Direct, &names, true),
            ("Budi".to_owned(), "halo".to_owned())
        );
        let grup = ChatMessage {
            chat_id: "1203@g.us".into(),
            ..pribadi.clone()
        };
        assert_eq!(
            isi_notifikasi(&grup, ChatKind::Group, &names, true),
            ("Keluarga".to_owned(), "Budi: halo".to_owned())
        );
        assert_eq!(
            isi_notifikasi(&grup, ChatKind::Group, &names, false).1,
            "Pesan baru"
        );
    }
}
