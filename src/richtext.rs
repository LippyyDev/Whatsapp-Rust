//! Format teks gaya WhatsApp: `*tebal*`, `_miring_`, `~coret~`, `` `mono` ``,
//! blok ```` ```mono``` ````, dan tautan. Murni, tanpa UI.
//!
//! Aturan penanda mengikuti WhatsApp: pembuka harus di awal teks atau setelah
//! karakter bukan huruf/angka dan diikuti bukan spasi; penutup harus didahului
//! bukan spasi dan diikuti bukan huruf/angka. Jadi `snake_case_kata` dan `2*3*4`
//! tidak diformat, sedangkan `(*tebal*)` ya. Format boleh bersarang.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Gaya {
    pub tebal: bool,
    pub miring: bool,
    pub coret: bool,
    pub mono: bool,
    /// Sebutan `@nama` (berwarna aksen, seperti WhatsApp).
    pub sebutan: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Potongan {
    pub teks: String,
    pub gaya: Gaya,
    /// Alamat yang dibuka bila potongan ini diklik.
    pub tautan: Option<String>,
}

impl Potongan {
    fn biasa(teks: String, gaya: Gaya) -> Self {
        Self {
            teks,
            gaya,
            tautan: None,
        }
    }
}

enum Segmen {
    Teks(String),
    Tautan { teks: String, url: String },
}

fn awal_tautan(chars: &[char], i: usize) -> bool {
    let batas = i == 0 || !chars[i - 1].is_alphanumeric();
    if !batas {
        return false;
    }
    let sisa: String = chars[i..].iter().take(8).collect::<String>().to_lowercase();
    sisa.starts_with("http://") || sisa.starts_with("https://") || sisa.starts_with("www.")
}

/// Memisahkan teks menjadi bagian biasa dan tautan.
fn pisah_tautan(teks: &str) -> Vec<Segmen> {
    let chars: Vec<char> = teks.chars().collect();
    let mut hasil = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        if awal_tautan(&chars, i) {
            let mut j = i;
            while j < chars.len() && !chars[j].is_whitespace() {
                j += 1;
            }
            // Tanda baca di ujung kalimat bukan bagian dari alamat.
            while j > i + 1
                && matches!(
                    chars[j - 1],
                    '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '>' | '\'' | '"'
                )
            {
                j -= 1;
            }
            let teks_tautan: String = chars[i..j].iter().collect();
            // Harus ada isi setelah awalan ("www." atau "https://" saja bukan tautan).
            let punya_isi = teks_tautan
                .split_once("://")
                .map_or(
                    teks_tautan.strip_prefix("www.").or(Some("")).unwrap_or(""),
                    |(_, sisa)| sisa,
                )
                .chars()
                .any(char::is_alphanumeric);
            if punya_isi {
                if !buf.is_empty() {
                    hasil.push(Segmen::Teks(std::mem::take(&mut buf)));
                }
                let url = if teks_tautan.to_lowercase().starts_with("www.") {
                    format!("https://{teks_tautan}")
                } else {
                    teks_tautan.clone()
                };
                hasil.push(Segmen::Tautan {
                    teks: teks_tautan,
                    url,
                });
                i = j;
                continue;
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    if !buf.is_empty() {
        hasil.push(Segmen::Teks(buf));
    }
    hasil
}

fn terapkan(c: char, mut gaya: Gaya) -> Option<Gaya> {
    match c {
        '*' => gaya.tebal = true,
        '_' => gaya.miring = true,
        '~' => gaya.coret = true,
        '`' => gaya.mono = true,
        _ => return None,
    }
    Some(gaya)
}

fn cari_penutup(chars: &[char], buka: usize, c: char) -> Option<usize> {
    for j in (buka + 2)..chars.len() {
        if chars[j] == '\n' {
            return None;
        }
        if chars[j] == c
            && !chars[j - 1].is_whitespace()
            && chars.get(j + 1).is_none_or(|n| !n.is_alphanumeric())
        {
            return Some(j);
        }
    }
    None
}

fn cari_blok(chars: &[char], dari: usize) -> Option<usize> {
    (dari..chars.len().saturating_sub(2)).find(|&j| chars[j..j + 3] == ['`', '`', '`'])
}

fn tambah(out: &mut Vec<Potongan>, teks: String, gaya: Gaya) {
    if teks.is_empty() {
        return;
    }
    if let Some(terakhir) = out.last_mut()
        && terakhir.tautan.is_none()
        && terakhir.gaya == gaya
    {
        terakhir.teks.push_str(&teks);
        return;
    }
    out.push(Potongan::biasa(teks, gaya));
}

fn urai_gaya(chars: &[char], gaya: Gaya, out: &mut Vec<Potongan>) {
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Blok mono tiga tanda kutip terbalik (boleh banyak baris).
        if c == '`'
            && chars[i..].starts_with(&['`', '`', '`'])
            && let Some(j) = cari_blok(chars, i + 3)
        {
            tambah(out, std::mem::take(&mut buf), gaya);
            let isi: String = chars[i + 3..j].iter().collect();
            let mono = Gaya { mono: true, ..gaya };
            tambah(out, isi.trim_matches('\n').to_owned(), mono);
            i = j + 3;
            continue;
        }
        if let Some(gaya_baru) = terapkan(c, gaya) {
            let sebelum_ok = i == 0 || !chars[i - 1].is_alphanumeric();
            let sesudah_ok = chars
                .get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != c);
            if sebelum_ok
                && sesudah_ok
                && let Some(j) = cari_penutup(chars, i, c)
            {
                tambah(out, std::mem::take(&mut buf), gaya);
                let dalam = &chars[i + 1..j];
                if c == '`' {
                    tambah(out, dalam.iter().collect(), gaya_baru);
                } else {
                    urai_gaya(dalam, gaya_baru, out);
                }
                i = j + 1;
                continue;
            }
        }
        buf.push(c);
        i += 1;
    }
    tambah(out, buf, gaya);
}

/// Menguraikan teks pesan menjadi potongan berformat dan tautan.
pub fn urai(teks: &str) -> Vec<Potongan> {
    let mut out = Vec::new();
    for segmen in pisah_tautan(teks) {
        match segmen {
            Segmen::Teks(t) => {
                let chars: Vec<char> = t.chars().collect();
                urai_gaya(&chars, Gaya::default(), &mut out);
            }
            Segmen::Tautan { teks, url } => out.push(Potongan {
                teks,
                gaya: Gaya::default(),
                tautan: Some(url),
            }),
        }
    }
    out
}

/// Teks tanpa penanda format (`*`, `_`, `~`, `` ` ``), untuk pratinjau dan
/// hasil pencarian.
pub fn teks_polos(teks: &str) -> String {
    urai(teks).into_iter().map(|p| p.teks).collect()
}

/// Tautan pada urutan karakter ke-`indeks` (hitungan karakter, bukan byte).
pub fn tautan_pada(potongan: &[Potongan], indeks: usize) -> Option<&str> {
    let mut awal = 0;
    for p in potongan {
        let panjang = p.teks.chars().count();
        if indeks >= awal && indeks < awal + panjang {
            return p.tautan.as_deref();
        }
        awal += panjang;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teks_polos_membuang_penanda() {
        assert_eq!(
            teks_polos("sudah *diperbaiki* ya _kok_"),
            "sudah diperbaiki ya kok"
        );
        assert_eq!(teks_polos("2*3*4 snake_case"), "2*3*4 snake_case");
    }

    fn polos(teks: &str) -> Vec<(String, Gaya, Option<String>)> {
        urai(teks)
            .into_iter()
            .map(|p| (p.teks, p.gaya, p.tautan))
            .collect()
    }

    const T: Gaya = Gaya {
        tebal: true,
        miring: false,
        coret: false,
        mono: false,
        sebutan: false,
    };
    const M: Gaya = Gaya {
        tebal: false,
        miring: true,
        coret: false,
        mono: false,
        sebutan: false,
    };
    const C: Gaya = Gaya {
        tebal: false,
        miring: false,
        coret: true,
        mono: false,
        sebutan: false,
    };
    const O: Gaya = Gaya {
        tebal: false,
        miring: false,
        coret: false,
        mono: true,
        sebutan: false,
    };
    const B: Gaya = Gaya {
        tebal: false,
        miring: false,
        coret: false,
        mono: false,
        sebutan: false,
    };

    #[test]
    fn teks_biasa_tidak_berubah() {
        assert_eq!(polos("halo dunia"), [("halo dunia".into(), B, None)]);
        assert!(urai("").is_empty());
    }

    #[test]
    fn empat_gaya_dasar() {
        assert_eq!(
            polos("a *tebal* b _miring_ c ~coret~ d `mono` e"),
            [
                ("a ".into(), B, None),
                ("tebal".into(), T, None),
                (" b ".into(), B, None),
                ("miring".into(), M, None),
                (" c ".into(), B, None),
                ("coret".into(), C, None),
                (" d ".into(), B, None),
                ("mono".into(), O, None),
                (" e".into(), B, None),
            ]
        );
    }

    #[test]
    fn format_bersarang() {
        let hasil = polos("*tebal _dan miring_*");
        assert_eq!(hasil[0], ("tebal ".into(), T, None));
        assert_eq!(
            hasil[1],
            (
                "dan miring".into(),
                Gaya {
                    tebal: true,
                    miring: true,
                    ..B
                },
                None
            )
        );
    }

    #[test]
    fn penanda_di_dalam_kata_tidak_diformat() {
        assert_eq!(
            polos("snake_case_kata"),
            [("snake_case_kata".into(), B, None)]
        );
        assert_eq!(polos("2*3*4"), [("2*3*4".into(), B, None)]);
    }

    #[test]
    fn penanda_tanpa_pasangan_atau_berspasi_diabaikan() {
        assert_eq!(
            polos("* bukan tebal *"),
            [("* bukan tebal *".into(), B, None)]
        );
        assert_eq!(
            polos("*tidak ditutup"),
            [("*tidak ditutup".into(), B, None)]
        );
        assert_eq!(polos("**"), [("**".into(), B, None)]);
    }

    #[test]
    fn tanda_baca_di_sekitar_penanda_boleh() {
        let hasil = polos("(*tebal*).");
        assert_eq!(hasil[1], ("tebal".into(), T, None));
        assert_eq!(hasil[2], (").".into(), B, None));
    }

    #[test]
    fn format_tidak_melintasi_baris() {
        assert_eq!(polos("*satu\ndua*"), [("*satu\ndua*".into(), B, None)]);
    }

    #[test]
    fn mono_tidak_diurai_lagi_dan_blok_banyak_baris() {
        assert_eq!(
            polos("`*bukan tebal*`"),
            [("*bukan tebal*".into(), O, None)]
        );
        let hasil = polos("```baris1\nbaris2```");
        assert_eq!(hasil, [("baris1\nbaris2".into(), O, None)]);
    }

    #[test]
    fn tautan_dikenali_dan_tanda_baca_akhir_dibuang() {
        let hasil = polos("lihat https://contoh.com/a_b_c, ya");
        assert_eq!(hasil[1].0, "https://contoh.com/a_b_c");
        assert_eq!(hasil[1].2.as_deref(), Some("https://contoh.com/a_b_c"));
        assert_eq!(hasil[2].0, ", ya");
        // Garis bawah di dalam alamat tidak memicu huruf miring.
        assert!(hasil.iter().all(|(_, g, _)| !g.miring));
    }

    #[test]
    fn www_diberi_awalan_https_dan_awalan_kosong_bukan_tautan() {
        let hasil = polos("buka www.contoh.id/x.");
        assert_eq!(hasil[1].0, "www.contoh.id/x");
        assert_eq!(hasil[1].2.as_deref(), Some("https://www.contoh.id/x"));
        assert_eq!(polos("https://"), [("https://".into(), B, None)]);
        assert_eq!(polos("www."), [("www.".into(), B, None)]);
    }

    #[test]
    fn tautan_di_kurung_dan_di_tengah_kata_tidak_salah_potong() {
        let hasil = polos("(https://a.co/x)");
        assert_eq!(hasil[1].0, "https://a.co/x");
        assert_eq!(hasil[2].0, ")");
        assert_eq!(polos("xhttps://a.co"), [("xhttps://a.co".into(), B, None)]);
    }

    #[test]
    fn tautan_pada_indeks_karakter_termasuk_emoji() {
        let potongan = urai("😀 buka https://a.co ok");
        // "😀 buka " = 7 karakter (emoji dihitung satu); alamat 12 karakter: indeks 7..=18.
        assert_eq!(tautan_pada(&potongan, 6), None);
        assert_eq!(tautan_pada(&potongan, 7), Some("https://a.co"));
        assert_eq!(tautan_pada(&potongan, 18), Some("https://a.co"));
        assert_eq!(tautan_pada(&potongan, 19), None);
        assert_eq!(tautan_pada(&potongan, 999), None);
    }

    #[test]
    fn karakter_multibyte_aman() {
        let hasil = polos("*héllo 日本語* ok");
        assert_eq!(hasil[0], ("héllo 日本語".into(), T, None));
    }
}
