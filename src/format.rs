//! Format waktu dalam bahasa Indonesia. Murni: zona waktu dan "sekarang"
//! diberikan dari luar supaya bisa diuji.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Timelike, Weekday};

const BULAN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

fn hari_singkat(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Sen",
        Weekday::Tue => "Sel",
        Weekday::Wed => "Rab",
        Weekday::Thu => "Kam",
        Weekday::Fri => "Jum",
        Weekday::Sat => "Sab",
        Weekday::Sun => "Min",
    }
}

fn local(ts: i64, offset_secs: i32) -> Option<DateTime<FixedOffset>> {
    let offset = FixedOffset::east_opt(offset_secs)?;
    Some(DateTime::from_timestamp(ts, 0)?.with_timezone(&offset))
}

/// Selisih hari kalender antara `ts` dan `now` (positif = `ts` lebih lama).
fn selisih_hari(ts: NaiveDate, now: NaiveDate) -> i64 {
    now.signed_duration_since(ts).num_days()
}

/// Selisih zona waktu lokal perangkat saat ini, dalam detik dari UTC.
pub fn local_offset_secs() -> i32 {
    use chrono::Offset;
    chrono::Local::now().offset().fix().local_minus_utc()
}

pub fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Jam pesan, mis. `14:05`.
pub fn clock(ts: i64, offset_secs: i32) -> String {
    match local(ts, offset_secs) {
        Some(t) => format!("{:02}:{:02}", t.hour(), t.minute()),
        None => String::new(),
    }
}

/// Waktu di daftar chat: jam bila hari ini, `Kemarin`, nama hari bila dalam
/// seminggu terakhir, selain itu tanggal `dd/mm/yy`. Kosong bila `ts` nol.
pub fn chat_list_time(ts: i64, now: i64, offset_secs: i32) -> String {
    if ts <= 0 {
        return String::new();
    }
    let (Some(t), Some(n)) = (local(ts, offset_secs), local(now, offset_secs)) else {
        return String::new();
    };
    match selisih_hari(t.date_naive(), n.date_naive()) {
        d if d <= 0 => format!("{:02}:{:02}", t.hour(), t.minute()),
        1 => "Kemarin".to_owned(),
        2..=6 => hari_singkat(t.weekday()).to_owned(),
        _ => format!("{:02}/{:02}/{:02}", t.day(), t.month(), t.year() % 100),
    }
}

/// Judul pemisah hari di dalam percakapan.
pub fn day_label(ts: i64, now: i64, offset_secs: i32) -> String {
    let (Some(t), Some(n)) = (local(ts, offset_secs), local(now, offset_secs)) else {
        return String::new();
    };
    match selisih_hari(t.date_naive(), n.date_naive()) {
        d if d <= 0 => "Hari ini".to_owned(),
        1 => "Kemarin".to_owned(),
        _ => format!("{} {} {}", t.day(), BULAN[t.month0() as usize], t.year()),
    }
}

/// Tanggal dan jam lengkap seperti ekspor WhatsApp: `17/12/26 14.05`.
pub fn tanggal_jam(ts: i64, offset_secs: i32) -> String {
    match local(ts, offset_secs) {
        Some(t) => format!(
            "{:02}/{:02}/{:02} {:02}.{:02}",
            t.day(),
            t.month(),
            t.year() % 100,
            t.hour(),
            t.minute()
        ),
        None => String::new(),
    }
}

/// Hari kalender (untuk mendeteksi pergantian hari antar pesan).
pub fn day_key(ts: i64, offset_secs: i32) -> i64 {
    local(ts, offset_secs).map_or(0, |t| i64::from(t.date_naive().num_days_from_ce()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-13 10:30:00 UTC.
    const SEKARANG: i64 = 1_797_157_800;
    const WIB: i32 = 7 * 3600;

    #[test]
    fn jam_mengikuti_zona_waktu() {
        assert_eq!(clock(SEKARANG, 0), "10:30");
        assert_eq!(clock(SEKARANG, WIB), "17:30");
        assert_eq!(clock(SEKARANG, -5 * 3600), "05:30");
    }

    #[test]
    fn daftar_chat_hari_ini_menampilkan_jam() {
        assert_eq!(chat_list_time(SEKARANG - 3600, SEKARANG, WIB), "16:30");
    }

    #[test]
    fn batas_hari_mengikuti_zona_waktu_bukan_utc() {
        // 20:00 UTC = 03:00 WIB hari berikutnya; "sekarang" 10:30 UTC = 17:30 WIB.
        let semalam_utc = SEKARANG - (14 * 3600 + 30 * 60); // 20:00 UTC kemarin
        assert_eq!(chat_list_time(semalam_utc, SEKARANG, WIB), "03:00");
        assert_eq!(chat_list_time(semalam_utc, SEKARANG, 0), "Kemarin");
    }

    #[test]
    fn kemarin_nama_hari_dan_tanggal() {
        let hari = 86_400;
        assert_eq!(chat_list_time(SEKARANG - hari, SEKARANG, 0), "Kemarin");
        // 13 Des 2026 hari Minggu; 3 hari sebelumnya = Kamis 10 Des.
        assert_eq!(chat_list_time(SEKARANG - 3 * hari, SEKARANG, 0), "Kam");
        assert_eq!(chat_list_time(SEKARANG - 6 * hari, SEKARANG, 0), "Sen");
        assert_eq!(chat_list_time(SEKARANG - 7 * hari, SEKARANG, 0), "06/12/26");
        assert_eq!(
            chat_list_time(SEKARANG - 400 * hari, SEKARANG, 0),
            "08/11/25"
        );
    }

    #[test]
    fn waktu_nol_atau_tidak_valid_kosong() {
        assert_eq!(chat_list_time(0, SEKARANG, 0), "");
        assert_eq!(chat_list_time(-5, SEKARANG, 0), "");
        assert_eq!(clock(i64::MAX, 0), "");
        assert_eq!(day_label(i64::MAX, SEKARANG, 0), "");
    }

    #[test]
    fn label_hari_di_percakapan() {
        let hari = 86_400;
        assert_eq!(day_label(SEKARANG, SEKARANG, 0), "Hari ini");
        assert_eq!(day_label(SEKARANG - hari, SEKARANG, 0), "Kemarin");
        assert_eq!(day_label(SEKARANG - 20 * hari, SEKARANG, 0), "23 Nov 2026");
    }

    #[test]
    fn kunci_hari_berubah_tepat_di_tengah_malam_lokal() {
        // 16:59 UTC dan 17:01 UTC berbeda hari di WIB (tengah malam = 17:00 UTC).
        let sebelum = 1_797_094_740; // 2026-12-12 16:59:00 UTC
        let sesudah = sebelum + 120;
        assert_ne!(day_key(sebelum, WIB), day_key(sesudah, WIB));
        assert_eq!(day_key(sebelum, 0), day_key(sesudah, 0));
    }
}
