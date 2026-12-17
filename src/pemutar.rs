//! Mesin pemutar media di dalam aplikasi, tanpa UI:
//!
//! - dekode audio (pesan suara Opus, MP3, AAC/M4A, OGG Vorbis, WAV, FLAC)
//!   lewat Symphonia dan `symphonia-opus` (Rust murni);
//! - keluaran suara lewat `cpal` (WASAPI di Windows);
//! - dekode video MP4/H.264 lewat `mp4` dan OpenH264;
//! - render halaman PDF lewat `hayro` (Rust murni).
//!
//! Semua kerja berat berjalan di thread terpisah; UI hanya mengambil hasil.

use std::collections::BinaryHeap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

/// Audio hasil dekode: sampel bertumpuk (interleaved) bertipe `i16`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub kanal: usize,
    pub sampel: Vec<i16>,
    /// Audio lebih panjang dari batas memori; hanya bagian awal yang didekode.
    pub terpotong: bool,
}

impl Pcm {
    pub fn frame(&self) -> usize {
        self.sampel.len() / self.kanal.max(1)
    }

    pub fn durasi(&self) -> f64 {
        self.frame() as f64 / f64::from(self.rate.max(1))
    }
}

/// Batas sampel audio yang didekode ke memori (± 120 MB): sekitar 20 menit
/// pesan suara mono 48 kHz atau 11 menit lagu stereo 44,1 kHz.
pub const MAKS_SAMPEL: usize = 60_000_000;

fn registri_codec() -> symphonia::core::codecs::registry::CodecRegistry {
    let mut reg = symphonia::core::codecs::registry::CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut reg);
    reg.register_audio_decoder::<symphonia_opus::OpusDecoder>();
    reg
}

/// Mendekode seluruh trek audio sebuah berkas (atau trek audio video MP4).
pub fn dekode_audio(path: &Path, maks_sampel: usize) -> Result<Pcm, String> {
    use symphonia::core::codecs::CodecParameters;
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;

    let berkas = std::fs::File::open(path).map_err(|e| format!("membuka berkas: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(berkas), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| format!("format audio tidak dikenali: {e}"))?;
    let trek = format
        .default_track(TrackType::Audio)
        .ok_or("berkas tidak berisi suara")?;
    let id = trek.id;
    let Some(CodecParameters::Audio(param)) = trek.codec_params.clone() else {
        return Err("trek suara tidak bisa dibaca".into());
    };
    let mut dekoder = registri_codec()
        .make_audio_decoder(&param, &AudioDecoderOptions::default())
        .map_err(|e| format!("jenis suara belum didukung: {e}"))?;
    let mut rate = param.sample_rate.unwrap_or(0);
    let mut kanal = param.channels.as_ref().map_or(0, |c| c.count());
    let mut sampel: Vec<i16> = Vec::new();
    let mut sementara: Vec<i16> = Vec::new();
    let mut terpotong = false;
    loop {
        let paket = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            // Berkas yang terpotong di akhir tetap diputar sejauh yang terbaca.
            Err(e) if !sampel.is_empty() => {
                log::info!("audio berhenti dibaca: {e}");
                break;
            }
            Err(e) => return Err(format!("membaca audio: {e}")),
        };
        if paket.track_id != id {
            continue;
        }
        match dekoder.decode(&paket) {
            Ok(buf) => {
                rate = buf.spec().rate();
                kanal = buf.spec().channels().count();
                sementara.clear();
                buf.copy_to_vec_interleaved(&mut sementara);
                if sampel.len() + sementara.len() > maks_sampel {
                    terpotong = true;
                    break;
                }
                sampel.extend_from_slice(&sementara);
            }
            // Paket rusak dilewati, seperti pemutar lain.
            Err(e) => log::debug!("paket audio dilewati: {e}"),
        }
    }
    if rate == 0 || kanal == 0 || sampel.is_empty() {
        return Err("tidak ada suara yang bisa diputar".into());
    }
    Ok(Pcm {
        rate,
        kanal,
        sampel,
        terpotong,
    })
}

/// Gelombang suara `n` batang (0..1) dari PCM: puncak RMS per potongan,
/// dinormalkan ke batang tertinggi.
pub fn gelombang(pcm: &Pcm, n: usize) -> Vec<f32> {
    let frame = pcm.frame();
    if frame == 0 || n == 0 {
        return vec![0.0; n];
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = i * frame / n;
        let b = ((i + 1) * frame / n).max(a + 1).min(frame);
        let mut jumlah = 0f64;
        for f in a..b {
            let s = f64::from(pcm.sampel[f * pcm.kanal]) / 32768.0;
            jumlah += s * s;
        }
        out.push((jumlah / (b - a) as f64).sqrt() as f32);
    }
    normalkan(&mut out);
    out
}

/// Gelombang dari data WhatsApp (`audioMessage.waveform`, 64 nilai 0..100),
/// diringkas atau direntangkan menjadi `n` batang.
pub fn gelombang_wa(data: &[u8], n: usize) -> Vec<f32> {
    if data.is_empty() || n == 0 {
        return Vec::new();
    }
    let mut out: Vec<f32> = (0..n)
        .map(|i| f32::from(data[i * data.len() / n].min(100)) / 100.0)
        .collect();
    normalkan(&mut out);
    out
}

fn normalkan(v: &mut [f32]) {
    let maks = v.iter().copied().fold(0f32, f32::max);
    if maks > 0.0 {
        for x in v.iter_mut() {
            *x = (*x / maks).clamp(0.0, 1.0);
        }
    }
}

/// Keadaan putar bersama antara UI dan callback suara.
#[derive(Debug, Default)]
pub struct Putar {
    pub pcm: Option<Arc<Pcm>>,
    /// Posisi dalam frame sumber (pecahan, karena laju bisa berbeda).
    pub posisi: f64,
    pub main: bool,
    /// 1,0 normal; 1,5 dan 2,0 seperti tombol kecepatan WhatsApp.
    pub kecepatan: f32,
    /// Sudah sampai akhir sejak terakhir diperiksa.
    pub selesai: bool,
}

impl Putar {
    pub fn detik(&self) -> f64 {
        self.pcm
            .as_ref()
            .map_or(0.0, |p| self.posisi / f64::from(p.rate.max(1)))
    }
}

/// Mengisi buffer keluaran (`f32`, bertumpuk, `kanal_out` kanal) dari keadaan
/// putar: interpolasi linear untuk menyesuaikan laju sampel dan kecepatan.
/// Kanal sumber yang lebih sedikit disalin ke kanal keluaran yang lebih banyak.
pub fn campur(out: &mut [f32], kanal_out: usize, rate_out: u32, p: &mut Putar) {
    out.fill(0.0);
    let Some(pcm) = p.pcm.clone() else {
        return;
    };
    if !p.main || kanal_out == 0 || rate_out == 0 {
        return;
    }
    let frame = pcm.frame();
    let langkah =
        f64::from(pcm.rate) / f64::from(rate_out) * f64::from(p.kecepatan.clamp(0.5, 3.0));
    for f in out.chunks_mut(kanal_out) {
        let i = p.posisi as usize;
        if i + 1 >= frame {
            p.main = false;
            p.selesai = true;
            p.posisi = 0.0;
            return;
        }
        let t = (p.posisi - i as f64) as f32;
        for (c, s) in f.iter_mut().enumerate() {
            let ks = c.min(pcm.kanal - 1);
            let a = f32::from(pcm.sampel[i * pcm.kanal + ks]) / 32768.0;
            let b = f32::from(pcm.sampel[(i + 1) * pcm.kanal + ks]) / 32768.0;
            *s = a + (b - a) * t;
        }
        p.posisi += langkah;
    }
}

/// Keluaran suara ke perangkat bawaan Windows. Satu untuk seluruh aplikasi:
/// memutar sesuatu yang baru menghentikan yang lama, seperti WhatsApp.
pub struct Suara {
    // Disimpan supaya aliran suara tetap hidup.
    _aliran: cpal::Stream,
    pub bersama: Arc<Mutex<Putar>>,
}

impl Suara {
    pub fn buka() -> Result<Self, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let perangkat = host
            .default_output_device()
            .ok_or("tidak ada perangkat suara")?;
        let konfig = perangkat
            .default_output_config()
            .map_err(|e| format!("perangkat suara: {e}"))?;
        let bersama = Arc::new(Mutex::new(Putar {
            kecepatan: 1.0,
            ..Default::default()
        }));
        let format = konfig.sample_format();
        let konfig: cpal::StreamConfig = konfig.into();
        let aliran = match format {
            cpal::SampleFormat::F32 => bangun::<f32>(&perangkat, &konfig, bersama.clone()),
            cpal::SampleFormat::I16 => bangun::<i16>(&perangkat, &konfig, bersama.clone()),
            cpal::SampleFormat::U16 => bangun::<u16>(&perangkat, &konfig, bersama.clone()),
            cpal::SampleFormat::I32 => bangun::<i32>(&perangkat, &konfig, bersama.clone()),
            cpal::SampleFormat::F64 => bangun::<f64>(&perangkat, &konfig, bersama.clone()),
            lain => return Err(format!("format suara {lain} belum didukung")),
        }?;
        aliran.play().map_err(|e| format!("memulai suara: {e}"))?;
        Ok(Self {
            _aliran: aliran,
            bersama,
        })
    }

    pub fn kunci(&self) -> std::sync::MutexGuard<'_, Putar> {
        self.bersama.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Mulai memutar `pcm` dari detik `mulai`.
    pub fn putar(&self, pcm: Arc<Pcm>, mulai: f64) {
        let mut p = self.kunci();
        p.posisi = (mulai.max(0.0) * f64::from(pcm.rate)).min(pcm.frame() as f64);
        p.pcm = Some(pcm);
        p.main = true;
        p.selesai = false;
    }

    pub fn henti(&self) {
        let mut p = self.kunci();
        p.main = false;
        p.pcm = None;
        p.posisi = 0.0;
    }
}

fn bangun<T>(
    perangkat: &cpal::Device,
    konfig: &cpal::StreamConfig,
    bersama: Arc<Mutex<Putar>>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;
    let kanal = usize::from(konfig.channels);
    let rate = konfig.sample_rate;
    let mut sementara: Vec<f32> = Vec::new();
    perangkat
        .build_output_stream(
            *konfig,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                sementara.resize(data.len(), 0.0);
                match bersama.try_lock() {
                    Ok(mut p) => campur(&mut sementara, kanal, rate, &mut p),
                    // UI sedang memegang kunci sebentar: diam satu buffer.
                    Err(_) => sementara.fill(0.0),
                }
                for (o, s) in data.iter_mut().zip(&sementara) {
                    *o = T::from_sample(*s);
                }
            },
            |e| log::warn!("aliran suara: {e}"),
            None,
        )
        .map_err(|e| format!("membuka aliran suara: {e}"))
}

/// Satu bingkai video siap tampil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bingkai {
    /// Waktu tampil dalam milidetik.
    pub ms: u64,
    pub lebar: usize,
    pub tinggi: usize,
    pub rgba: Vec<u8>,
}

/// Keterangan sebuah video MP4.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InfoVideo {
    pub lebar: u32,
    pub tinggi: u32,
    pub durasi: f64,
    pub ada_suara: bool,
}

/// Mengubah sampel MP4 (NAL berawalan panjang) menjadi Annex B (berawalan
/// kode mulai) yang dibaca OpenH264.
pub fn ke_annexb(sampel: &[u8], panjang: usize, out: &mut Vec<u8>) {
    let mut s = sampel;
    while s.len() >= panjang && panjang > 0 {
        let mut n = 0usize;
        for &b in &s[..panjang] {
            n = (n << 8) | usize::from(b);
        }
        s = &s[panjang..];
        if n == 0 || n > s.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&s[..n]);
        s = &s[n..];
    }
}

fn buka_mp4(data: &[u8]) -> Result<mp4::Mp4Reader<std::io::Cursor<&[u8]>>, String> {
    mp4::Mp4Reader::read_header(std::io::Cursor::new(data), data.len() as u64)
        .map_err(|e| format!("video tidak bisa dibaca: {e}"))
}

fn trek_h264(mp4: &mp4::Mp4Reader<std::io::Cursor<&[u8]>>) -> Option<u32> {
    mp4.tracks()
        .iter()
        .find(|(_, t)| t.media_type().ok() == Some(mp4::MediaType::H264))
        .map(|(id, _)| *id)
}

pub fn info_video(data: &[u8]) -> Result<InfoVideo, String> {
    let mp4 = buka_mp4(data)?;
    let id = trek_h264(&mp4).ok_or("video bukan H.264 (jenis ini belum didukung)")?;
    let t = &mp4.tracks()[&id];
    let ada_suara = mp4
        .tracks()
        .values()
        .any(|t| t.media_type().ok() == Some(mp4::MediaType::AAC));
    Ok(InfoVideo {
        lebar: u32::from(t.width()),
        tinggi: u32::from(t.height()),
        durasi: t.duration().as_secs_f64(),
        ada_suara,
    })
}

/// Pendekode video di thread sendiri. Bingkai dikirim berurutan menurut
/// waktu tampil ke antrean kecil; thread berhenti saat pemutar dibuang.
pub struct DekoderVideo {
    rx: Receiver<Result<Bingkai, String>>,
    henti: Arc<AtomicBool>,
    selesai: bool,
}

/// Jumlah bingkai yang boleh menunggu di antrean.
const ANTREAN_BINGKAI: usize = 6;

impl DekoderVideo {
    /// Mulai mendekode dari bingkai kunci terdekat sebelum `dari_ms`.
    pub fn mulai(path: PathBuf, dari_ms: u64) -> Self {
        let (tx, rx) = sync_channel(ANTREAN_BINGKAI);
        let henti = Arc::new(AtomicBool::new(false));
        let h = henti.clone();
        std::thread::Builder::new()
            .name("dekoder-video".into())
            .spawn(move || {
                if let Err(e) = dekode_video(&path, dari_ms, &tx, &h) {
                    let _ = tx.send(Err(e));
                }
            })
            .ok();
        Self {
            rx,
            henti,
            selesai: false,
        }
    }

    /// Bingkai berikutnya bila sudah siap. `Ok(None)` bila belum ada;
    /// [`DekoderVideo::habis`] benar setelah bingkai terakhir.
    pub fn ambil(&mut self) -> Result<Option<Bingkai>, String> {
        match self.rx.try_recv() {
            Ok(Ok(b)) => Ok(Some(b)),
            Ok(Err(e)) => {
                self.selesai = true;
                Err(e)
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                self.selesai = true;
                Ok(None)
            }
        }
    }

    pub fn habis(&self) -> bool {
        self.selesai
    }
}

impl Drop for DekoderVideo {
    fn drop(&mut self) {
        self.henti.store(true, Ordering::Release);
        // Kosongkan antrean supaya thread yang menunggu kirim bisa berhenti.
        while self.rx.try_recv().is_ok() {}
    }
}

fn dekode_video(
    path: &Path,
    dari_ms: u64,
    tx: &SyncSender<Result<Bingkai, String>>,
    henti: &AtomicBool,
) -> Result<(), String> {
    use openh264::decoder::{Decoder, DecoderConfig, Flush};
    use openh264::formats::YUVSource;
    use std::cmp::Reverse;

    let data = std::fs::read(path).map_err(|e| format!("membuka video: {e}"))?;
    let mut mp4 = buka_mp4(&data)?;
    let id = trek_h264(&mp4).ok_or("video bukan H.264 (jenis ini belum didukung)")?;
    let (avcc, skala, jumlah) = {
        let t = &mp4.tracks()[&id];
        let avc1 = t
            .trak
            .mdia
            .minf
            .stbl
            .stsd
            .avc1
            .as_ref()
            .ok_or("video tanpa konfigurasi AVC")?;
        (
            avc1.avcc.clone(),
            u64::from(t.timescale().max(1)),
            t.sample_count(),
        )
    };
    let panjang = usize::from(avcc.length_size_minus_one) + 1;
    // Video ber-B-frame menggeser waktu tampil semua bingkai (biasanya 1-2
    // bingkai; daftar edit MP4 yang mengoreksinya tidak dibaca pustaka mp4).
    // Waktu tampil sampel pertama dijadikan titik nol.
    let dasar = mp4.read_sample(id, 1).ok().flatten().map_or(0, |s| {
        (s.start_time as i64 + i64::from(s.rendering_offset)).max(0) as u64
    });
    // Cari bingkai kunci terakhir yang tidak melewati `dari_ms`.
    let mut mulai = 1u32;
    if dari_ms > 0 {
        for i in 1..=jumlah {
            let Ok(Some(s)) = mp4.read_sample(id, i) else {
                continue;
            };
            if s.start_time.saturating_sub(dasar.min(s.start_time)) * 1000 / skala > dari_ms {
                break;
            }
            if s.is_sync {
                mulai = i;
            }
        }
    }
    let konfig = DecoderConfig::new().flush_after_decode(Flush::NoFlush);
    let mut dekoder = Decoder::with_api_config(openh264::OpenH264API::from_source(), konfig)
        .map_err(|e| format!("pendekode video: {e}"))?;
    let mut buf = Vec::new();
    // Waktu tampil sampel yang sudah masuk tetapi bingkainya belum keluar
    // (B-frame keluar sesuai urutan tampil, jadi yang terkecil lebih dulu).
    let mut menunggu: BinaryHeap<Reverse<u64>> = BinaryHeap::new();
    let kirim = |img: &openh264::decoder::DecodedYUV<'_>, ms: u64| -> bool {
        if ms + 40 < dari_ms {
            return true;
        }
        let (w, h) = img.dimensions();
        let mut rgba = vec![0u8; w * h * 4];
        img.write_rgba8(&mut rgba);
        tx.send(Ok(Bingkai {
            ms,
            lebar: w,
            tinggi: h,
            rgba,
        }))
        .is_ok()
    };
    for i in mulai..=jumlah {
        if henti.load(Ordering::Acquire) {
            return Ok(());
        }
        let Some(s) = mp4
            .read_sample(id, i)
            .map_err(|e| format!("membaca video: {e}"))?
        else {
            continue;
        };
        let tampil = (s.start_time as i64 + i64::from(s.rendering_offset)).max(0) as u64;
        menunggu.push(Reverse(tampil.saturating_sub(dasar) * 1000 / skala));
        buf.clear();
        if s.is_sync {
            for sps in &avcc.sequence_parameter_sets {
                buf.extend_from_slice(&[0, 0, 0, 1]);
                buf.extend_from_slice(&sps.bytes);
            }
            for pps in &avcc.picture_parameter_sets {
                buf.extend_from_slice(&[0, 0, 0, 1]);
                buf.extend_from_slice(&pps.bytes);
            }
        }
        ke_annexb(&s.bytes, panjang, &mut buf);
        match dekoder.decode(&buf) {
            Ok(Some(img)) => {
                let ms = menunggu.pop().map_or(0, |Reverse(m)| m);
                if !kirim(&img, ms) {
                    return Ok(());
                }
            }
            Ok(None) => {}
            Err(e) => log::debug!("bingkai video {i} dilewati: {e}"),
        }
    }
    for img in dekoder.flush_remaining().unwrap_or_default() {
        let ms = menunggu.pop().map_or(0, |Reverse(m)| m);
        if !kirim(&img, ms) {
            return Ok(());
        }
    }
    Ok(())
}

/// Halaman PDF yang selesai dirender: (indeks, lebar, tinggi, RGBA), atau galat.
pub type HasilHalaman = Result<(usize, usize, usize, Vec<u8>), String>;

/// Dokumen PDF yang dirender di thread sendiri, satu halaman per permintaan.
pub struct PdfRender {
    minta: std::sync::mpsc::Sender<(usize, f32)>,
    hasil: Receiver<HasilHalaman>,
    pub halaman: usize,
    /// Ukuran halaman dalam poin PDF (lebar, tinggi), untuk tata letak.
    pub ukuran: Vec<(f32, f32)>,
}

impl PdfRender {
    pub fn buka(data: Vec<u8>) -> Result<Self, String> {
        use hayro::hayro_syntax::Pdf;
        // Uraikan sekali di sini untuk tahu jumlah dan ukuran halaman.
        let pdf = Pdf::new(data.clone()).map_err(|e| format!("PDF tidak bisa dibaca: {e:?}"))?;
        let ukuran: Vec<(f32, f32)> = pdf.pages().iter().map(|p| p.render_dimensions()).collect();
        drop(pdf);
        if ukuran.is_empty() {
            return Err("PDF tidak berisi halaman".into());
        }
        let (tx_minta, rx_minta) = std::sync::mpsc::channel::<(usize, f32)>();
        let (tx_hasil, rx_hasil) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("render-pdf".into())
            .spawn(move || {
                use hayro::hayro_interpret::InterpreterSettings;
                use hayro::vello_cpu::color::palette::css::WHITE;
                use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
                let Ok(pdf) = Pdf::new(data) else {
                    return;
                };
                let halaman = pdf.pages();
                let cache = RenderCache::new();
                let atur = InterpreterSettings::default();
                while let Ok((i, skala)) = rx_minta.recv() {
                    let Some(page) = halaman.get(i) else {
                        continue;
                    };
                    let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        render(
                            page,
                            &cache,
                            &atur,
                            &RenderSettings::default(),
                            &PixmapSettings {
                                x_scale: skala,
                                y_scale: skala,
                                bg_color: WHITE,
                            },
                        )
                    }));
                    let kabar = match hasil {
                        Ok(pix) => Ok((
                            i,
                            usize::from(pix.width()),
                            usize::from(pix.height()),
                            pix.data_as_u8_slice().to_vec(),
                        )),
                        Err(_) => Err(format!("halaman {} gagal dirender", i + 1)),
                    };
                    if tx_hasil.send(kabar).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            minta: tx_minta,
            hasil: rx_hasil,
            halaman: ukuran.len(),
            ukuran,
        })
    }

    /// Minta halaman `i` dirender dengan skala `skala` (1,0 = 72 dpi).
    pub fn minta(&self, i: usize, skala: f32) {
        let _ = self.minta.send((i, skala));
    }

    /// Halaman yang sudah selesai: (indeks, lebar, tinggi, RGBA).
    pub fn ambil(&self) -> Option<HasilHalaman> {
        self.hasil.try_recv().ok()
    }
}

/// Batas ukuran berkas teks yang dipratinjau.
pub const MAKS_TEKS: usize = 512 * 1024;

/// Ekstensi berkas yang dipratinjau sebagai teks biasa.
pub fn adalah_teks(nama: &str) -> bool {
    let ext = nama
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "txt"
            | "log"
            | "csv"
            | "tsv"
            | "md"
            | "json"
            | "xml"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "cfg"
            | "conf"
            | "rs"
            | "py"
            | "js"
            | "ts"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "go"
            | "php"
            | "rb"
            | "sh"
            | "bat"
            | "ps1"
            | "sql"
            | "html"
            | "htm"
            | "css"
            | "srt"
            | "vtt"
    )
}

/// Membaca berkas teks untuk pratinjau (paling banyak [`MAKS_TEKS`] byte).
/// Hasilnya teks dan apakah terpotong.
pub fn baca_teks(path: &Path) -> Result<(String, bool), String> {
    use std::io::Read;
    let berkas = std::fs::File::open(path).map_err(|e| format!("membuka berkas: {e}"))?;
    let mut data = Vec::new();
    berkas
        .take(MAKS_TEKS as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("membaca berkas: {e}"))?;
    let terpotong = data.len() > MAKS_TEKS;
    data.truncate(MAKS_TEKS);
    // BOM UTF-8 dibuang; teks non-UTF-8 tetap tampil dengan karakter pengganti.
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&data);
    Ok((String::from_utf8_lossy(data).into_owned(), terpotong))
}

/// Format waktu pemutar: `0:07`, `1:05:09`.
pub fn waktu(detik: f64) -> String {
    crate::model::durasi(detik.max(0.0).round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(nama: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("data")
            .join(nama)
    }

    #[test]
    fn pesan_suara_opus_didekode() {
        let pcm = dekode_audio(&data("suara.ogg"), MAKS_SAMPEL).unwrap();
        assert_eq!((pcm.rate, pcm.kanal), (48_000, 1));
        assert!((pcm.durasi() - 1.0).abs() < 0.05, "durasi {}", pcm.durasi());
        assert!(!pcm.terpotong);
        let puncak = pcm.sampel.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(puncak > 1000, "ada suaranya");
        let g = gelombang(&pcm, 40);
        assert_eq!(g.len(), 40);
        assert!(g.iter().all(|x| (0.0..=1.0).contains(x)));
        assert!(g.iter().any(|x| *x > 0.99));
    }

    #[test]
    fn audio_aac_dari_video_dan_batas_memori() {
        let pcm = dekode_audio(&data("video.mp4"), MAKS_SAMPEL).unwrap();
        assert!(pcm.durasi() > 0.8);
        let potong = dekode_audio(&data("suara.ogg"), 10_000).unwrap();
        assert!(potong.terpotong);
        assert!(potong.sampel.len() <= 10_000);
        assert!(dekode_audio(&data("dokumen.pdf"), MAKS_SAMPEL).is_err());
    }

    #[test]
    fn campur_menyesuaikan_laju_kanal_dan_berhenti_di_akhir() {
        let pcm = Arc::new(Pcm {
            rate: 10,
            kanal: 1,
            sampel: vec![0, 16384, 32767, 16384, 0],
            terpotong: false,
        });
        let mut p = Putar {
            pcm: Some(pcm),
            main: true,
            kecepatan: 1.0,
            ..Default::default()
        };
        // Keluaran 20 Hz stereo: setiap sampel sumber jadi dua frame.
        let mut out = vec![0f32; 4 * 2];
        campur(&mut out, 2, 20, &mut p);
        assert_eq!(out[0], out[1], "mono disalin ke dua kanal");
        assert!((out[2] - 0.25).abs() < 0.01, "interpolasi di tengah");
        assert!((out[4] - 0.5).abs() < 0.01);
        assert!((p.detik() - 0.2).abs() < 1e-9);
        // Kecepatan 2x melangkah dua kali lebih jauh, lalu berhenti di akhir.
        p.kecepatan = 2.0;
        let mut out = vec![0f32; 20];
        campur(&mut out, 1, 10, &mut p);
        assert!(!p.main && p.selesai);
        assert_eq!(p.posisi, 0.0);
    }

    #[test]
    fn gelombang_whatsapp_direntangkan() {
        let g = gelombang_wa(&[0, 50, 100, 25], 8);
        assert_eq!(g.len(), 8);
        assert_eq!(g[4], 1.0);
        assert!(gelombang_wa(&[], 8).is_empty());
    }

    #[test]
    fn annexb_dari_nal_berawalan_panjang() {
        let mut out = Vec::new();
        ke_annexb(&[0, 0, 0, 2, 0x65, 0xAA, 0, 0, 0, 1, 0x41], 4, &mut out);
        assert_eq!(out, [0, 0, 0, 1, 0x65, 0xAA, 0, 0, 0, 1, 0x41]);
        // Panjang yang melebihi data dihentikan tanpa panik.
        let mut out = Vec::new();
        ke_annexb(&[0, 9, 1], 2, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn video_h264_dengan_b_frame_didekode_urut() {
        let info = info_video(&std::fs::read(data("video.mp4")).unwrap()).unwrap();
        assert_eq!((info.lebar, info.tinggi), (160, 96));
        assert!(info.ada_suara);
        let mut d = DekoderVideo::mulai(data("video.mp4"), 0);
        let mut ms = Vec::new();
        let batas = std::time::Instant::now();
        while !d.habis() && batas.elapsed().as_secs() < 20 {
            match d.ambil() {
                Ok(Some(b)) => {
                    assert_eq!((b.lebar, b.tinggi, b.rgba.len()), (160, 96, 160 * 96 * 4));
                    ms.push(b.ms);
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(2)),
                Err(e) => panic!("{e}"),
            }
        }
        assert_eq!(ms.len(), 10, "semua bingkai: {ms:?}");
        assert_eq!(ms[0], 0, "bingkai pertama di titik nol: {ms:?}");
        assert!(*ms.last().unwrap() < 1000, "semua dalam durasi: {ms:?}");
        assert!(
            ms.windows(2).all(|w| w[0] < w[1]),
            "urut waktu tampil: {ms:?}"
        );
        // Mulai dari tengah: bingkai sebelum titik itu tidak dikirim.
        let mut d = DekoderVideo::mulai(data("video.mp4"), 500);
        let mut pertama = None;
        let batas = std::time::Instant::now();
        while pertama.is_none() && batas.elapsed().as_secs() < 20 {
            pertama = d.ambil().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(pertama.unwrap().ms >= 460);
    }

    #[test]
    fn pdf_dirender_per_halaman() {
        let pdf = PdfRender::buka(std::fs::read(data("dokumen.pdf")).unwrap()).unwrap();
        assert_eq!(pdf.halaman, 2);
        assert_eq!(pdf.ukuran[0], (595.0, 842.0));
        pdf.minta(1, 0.5);
        let batas = std::time::Instant::now();
        let hasil = loop {
            if let Some(h) = pdf.ambil() {
                break h.unwrap();
            }
            assert!(batas.elapsed().as_secs() < 20);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let (i, w, h, rgba) = hasil;
        assert_eq!((i, w, h), (1, 297, 421));
        assert_eq!(rgba.len(), w * h * 4);
        // Ada teks hitam dan persegi biru di halaman.
        assert!(rgba.chunks(4).any(|p| p[0] < 50 && p[2] > 200));
        assert!(PdfRender::buka(b"bukan pdf".to_vec()).is_err());
    }

    #[test]
    fn pratinjau_teks() {
        assert!(adalah_teks("Catatan.TXT"));
        assert!(adalah_teks("data.csv"));
        assert!(!adalah_teks("laporan.pdf"));
        let dir = crate::testutil::TempDir::new("teks");
        let p = dir.path().join("a.txt");
        std::fs::write(&p, b"\xEF\xBB\xBFhalo\n\xFFdunia").unwrap();
        let (t, potong) = baca_teks(&p).unwrap();
        assert!(t.starts_with("halo\n"));
        assert!(t.contains("dunia"));
        assert!(!potong);
        assert_eq!(waktu(65.4), "1:05");
    }
}
