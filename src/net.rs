//! Cara menyambung TCP ke server WhatsApp yang tahan terhadap jaringan
//! bermasalah, plus jejak diagnosis.
//!
//! Penyambung bawaan pustaka mencoba alamat IP satu per satu: bila alamat
//! pertama (sering IPv6) menggantung tanpa membalas, seluruh percobaan habis
//! dalam 20 detik dan diulang dengan hasil sama. Di sini alamat dicoba
//! bergelombang (RFC 8305, "Happy Eyeballs"): alamat berikutnya dimulai
//! 250 ms setelah sebelumnya, dan yang pertama berhasil dipakai.
//!
//! Setiap tahap dicatat ke [`crate::diag`] agar tampil di layar bila gagal.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use whatsapp_rust::futures::StreamExt;
use whatsapp_rust::futures::stream::FuturesUnordered;
use whatsapp_rust::transport::{BoxedStream, StreamDialer, TokioTransportError};

use crate::diag;

/// Jeda antar mulai percobaan alamat berikutnya (RFC 8305 menyarankan 250 ms).
pub const JEDA_ANTAR_PERCOBAAN: Duration = Duration::from_millis(250);
/// Batas satu alamat. Lebih kecil dari batas 20 detik milik pustaka supaya
/// alamat lain masih sempat dicoba.
pub const BATAS_PER_ALAMAT: Duration = Duration::from_secs(8);
const BATAS_DNS: Duration = Duration::from_secs(8);

/// Mengurutkan alamat selang-seling antar keluarga (IPv6/IPv4), dimulai dari
/// keluarga yang diberikan resolver lebih dulu, dan membuang duplikat.
pub fn urutkan_alamat(alamat: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut unik: Vec<SocketAddr> = Vec::new();
    for a in alamat {
        if !unik.contains(a) {
            unik.push(*a);
        }
    }
    let Some(pertama) = unik.first().copied() else {
        return unik;
    };
    let (mut sama, mut lain): (Vec<_>, Vec<_>) = unik
        .into_iter()
        .partition(|a| a.is_ipv6() == pertama.is_ipv6());
    let mut hasil = Vec::with_capacity(sama.len() + lain.len());
    sama.reverse();
    lain.reverse();
    loop {
        match (sama.pop(), lain.pop()) {
            (None, None) => break,
            (a, b) => {
                hasil.extend(a);
                hasil.extend(b);
            }
        }
    }
    hasil
}

/// Mencoba menyambung ke beberapa alamat secara bergelombang dan mengembalikan
/// yang pertama berhasil. Bila semuanya gagal, mengembalikan alasan tiap alamat.
/// Percobaan lain dibatalkan (tidak ada tugas yang tertinggal).
pub async fn balapan<S, F, Fut>(
    alamat: &[SocketAddr],
    jeda: Duration,
    batas: Duration,
    sambung: F,
) -> Result<(SocketAddr, Duration, S), Vec<(SocketAddr, String)>>
where
    F: Fn(SocketAddr) -> Fut,
    Fut: Future<Output = io::Result<S>>,
{
    let mut percobaan = FuturesUnordered::new();
    for (i, addr) in alamat.iter().copied().enumerate() {
        let sambungan = sambung(addr);
        percobaan.push(async move {
            tokio::time::sleep(jeda * i as u32).await;
            let mulai = Instant::now();
            let hasil = tokio::time::timeout(batas, sambungan).await;
            (addr, mulai.elapsed(), hasil)
        });
    }
    let mut gagal = Vec::new();
    while let Some((addr, lama, hasil)) = percobaan.next().await {
        match hasil {
            Ok(Ok(stream)) => return Ok((addr, lama, stream)),
            Ok(Err(e)) => gagal.push((addr, e.to_string())),
            Err(_) => gagal.push((addr, format!("waktu habis ({} dtk)", batas.as_secs()))),
        }
    }
    Err(gagal)
}

/// Penyambung TCP untuk transport WebSocket pustaka.
pub struct DialerCepat;

#[async_trait::async_trait]
impl StreamDialer for DialerCepat {
    async fn dial(&self, host: &str, port: u16) -> Result<BoxedStream, TokioTransportError> {
        diag::mulai_jejak();
        let mulai = Instant::now();

        let dicari = tokio::time::timeout(BATAS_DNS, tokio::net::lookup_host((host, port))).await;
        let alamat: Vec<SocketAddr> = match dicari {
            Ok(Ok(iter)) => iter.collect(),
            Ok(Err(e)) => {
                diag::catat_jejak(format!("DNS {host}: gagal ({e})"));
                return Err(io::Error::new(e.kind(), format!("DNS gagal: {e}")).into());
            }
            Err(_) => {
                diag::catat_jejak(format!(
                    "DNS {host}: waktu habis ({} dtk)",
                    BATAS_DNS.as_secs()
                ));
                return Err(io::Error::new(io::ErrorKind::TimedOut, "DNS waktu habis").into());
            }
        };
        let urut = urutkan_alamat(&alamat);
        if urut.is_empty() {
            diag::catat_jejak(format!("DNS {host}: tidak ada alamat"));
            return Err(io::Error::new(io::ErrorKind::NotFound, "DNS tanpa alamat").into());
        }
        let daftar: Vec<String> = urut.iter().map(ToString::to_string).collect();
        diag::catat_jejak(format!(
            "DNS {host}: {} alamat dalam {} ms ({})",
            urut.len(),
            mulai.elapsed().as_millis(),
            daftar.join(", ")
        ));

        match balapan(
            &urut,
            JEDA_ANTAR_PERCOBAAN,
            BATAS_PER_ALAMAT,
            TcpStream::connect,
        )
        .await
        {
            Ok((addr, lama, stream)) => {
                let _ = stream.set_nodelay(true);
                diag::catat_jejak(format!(
                    "TCP ke {addr}: tersambung dalam {} ms; menunggu balasan TLS dari server",
                    lama.as_millis()
                ));
                Ok(Box::new(StreamBerjejak::baru(stream, addr)))
            }
            Err(gagal) => {
                let rincian: Vec<String> = gagal.iter().map(|(a, e)| format!("{a}: {e}")).collect();
                for baris in &rincian {
                    diag::catat_jejak(format!("TCP gagal ke {baris}"));
                }
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("semua alamat gagal ({})", rincian.join("; ")),
                )
                .into())
            }
        }
    }
}

/// Pembungkus aliran yang menghitung byte dan mencatat kapan server pertama
/// kali membalas. Bila koneksi dibatalkan sebelum server membalas sama sekali,
/// itu dicatat: artinya paket kita tidak pernah dijawab (diblokir/ditahan).
pub struct StreamBerjejak<S> {
    dalam: S,
    alamat: SocketAddr,
    mulai: Instant,
    terkirim: Arc<AtomicU64>,
    diterima: Arc<AtomicU64>,
    balasan_pertama: Option<Duration>,
}

impl<S> StreamBerjejak<S> {
    pub fn baru(dalam: S, alamat: SocketAddr) -> Self {
        Self {
            dalam,
            alamat,
            mulai: Instant::now(),
            terkirim: Arc::new(AtomicU64::new(0)),
            diterima: Arc::new(AtomicU64::new(0)),
            balasan_pertama: None,
        }
    }

    /// (byte terkirim, byte diterima) sejauh ini.
    pub fn hitungan(&self) -> (u64, u64) {
        (
            self.terkirim.load(Ordering::Relaxed),
            self.diterima.load(Ordering::Relaxed),
        )
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for StreamBerjejak<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let sebelum = buf.filled().len();
        let hasil = Pin::new(&mut self.dalam).poll_read(cx, buf);
        if let Poll::Ready(Ok(())) = &hasil {
            let baru = (buf.filled().len() - sebelum) as u64;
            if baru > 0 {
                self.diterima.fetch_add(baru, Ordering::Relaxed);
                if self.balasan_pertama.is_none() {
                    let lama = self.mulai.elapsed();
                    self.balasan_pertama = Some(lama);
                    diag::catat_jejak(format!(
                        "Server {} mulai membalas setelah {} ms",
                        self.alamat,
                        lama.as_millis()
                    ));
                }
            }
        }
        hasil
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for StreamBerjejak<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let hasil = Pin::new(&mut self.dalam).poll_write(cx, data);
        if let Poll::Ready(Ok(n)) = &hasil {
            self.terkirim.fetch_add(*n as u64, Ordering::Relaxed);
        }
        hasil
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.dalam).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.dalam).poll_shutdown(cx)
    }
}

impl<S> Drop for StreamBerjejak<S> {
    fn drop(&mut self) {
        let (kirim, terima) = self.hitungan();
        let lama = self.mulai.elapsed();
        if terima == 0 && lama < Duration::from_secs(60) {
            diag::catat_jejak(format!(
                "Koneksi ke {} ditutup setelah {} dtk: terkirim {kirim} byte, server TIDAK membalas \
                 sama sekali (paket kemungkinan ditahan oleh firewall, antivirus, atau jaringan)",
                self.alamat,
                lama.as_secs()
            ));
        } else if lama < Duration::from_secs(30) {
            diag::catat_jejak(format!(
                "Koneksi ke {} berakhir setelah {} dtk (terkirim {kirim} byte, diterima {terima} byte)",
                self.alamat,
                lama.as_secs()
            ));
        } else {
            log::info!(
                target: "obrolan::net",
                "koneksi ke {} berakhir setelah {} dtk (terkirim {kirim} B, diterima {terima} B)",
                self.alamat,
                lama.as_secs()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn v4(oktet: u8) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, oktet)), 443)
    }

    fn v6(seg: u16) -> SocketAddr {
        SocketAddr::new(
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, seg)),
            443,
        )
    }

    #[test]
    fn urutan_selang_seling_mulai_dari_keluarga_pertama() {
        let hasil = urutkan_alamat(&[v6(1), v6(2), v4(1), v4(2), v4(3)]);
        assert_eq!(hasil, [v6(1), v4(1), v6(2), v4(2), v4(3)]);
        let hasil = urutkan_alamat(&[v4(1), v6(1), v6(2)]);
        assert_eq!(hasil, [v4(1), v6(1), v6(2)]);
    }

    #[test]
    fn urutan_membuang_duplikat_dan_tahan_daftar_kosong() {
        assert_eq!(urutkan_alamat(&[v4(1), v4(1), v4(2)]), [v4(1), v4(2)]);
        assert!(urutkan_alamat(&[]).is_empty());
    }

    #[tokio::test]
    async fn balapan_melewati_alamat_yang_menggantung() {
        // Alamat pertama tidak pernah menjawab; alamat kedua langsung berhasil.
        let hasil = balapan(
            &[v6(1), v4(1)],
            Duration::from_millis(20),
            Duration::from_secs(5),
            |addr| async move {
                if addr.is_ipv6() {
                    std::future::pending::<io::Result<&'static str>>().await
                } else {
                    Ok("ok")
                }
            },
        )
        .await;
        let (addr, _, nilai) = hasil.expect("harus berhasil lewat alamat kedua");
        assert_eq!((addr, nilai), (v4(1), "ok"));
    }

    #[tokio::test]
    async fn balapan_alamat_pertama_cepat_menang_tanpa_menunggu_jeda() {
        let mulai = Instant::now();
        let hasil = balapan(
            &[v4(1), v4(2)],
            Duration::from_secs(30),
            Duration::from_secs(5),
            |addr| async move { Ok::<_, io::Error>(addr) },
        )
        .await;
        assert_eq!(hasil.unwrap().0, v4(1));
        assert!(mulai.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn balapan_melaporkan_alasan_semua_yang_gagal() {
        let hasil = balapan(
            &[v4(1), v4(2)],
            Duration::from_millis(5),
            Duration::from_millis(50),
            |addr| async move {
                if addr == v4(1) {
                    Err::<(), _>(io::Error::new(io::ErrorKind::ConnectionRefused, "ditolak"))
                } else {
                    std::future::pending().await
                }
            },
        )
        .await;
        let gagal = hasil.expect_err("semua gagal");
        assert_eq!(gagal.len(), 2);
        assert!(
            gagal
                .iter()
                .any(|(a, e)| *a == v4(1) && e.contains("ditolak"))
        );
        assert!(
            gagal
                .iter()
                .any(|(a, e)| *a == v4(2) && e.contains("waktu habis"))
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn dialer_tersambung_ke_server_lokal_dan_mencatat_jejak() {
        let _kunci = diag::KUNCI_UJI
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pendengar = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = pendengar.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut s, _) = pendengar.accept().await.unwrap();
            let mut buf = [0u8; 5];
            s.read_exact(&mut buf).await.unwrap();
            s.write_all(&buf).await.unwrap();
        });
        let mut stream = DialerCepat
            .dial("127.0.0.1", port)
            .await
            .expect("harus tersambung");
        stream.write_all(b"halo!").await.unwrap();
        let mut balik = [0u8; 5];
        stream.read_exact(&mut balik).await.unwrap();
        assert_eq!(&balik, b"halo!");
        server.await.unwrap();
        let jejak = diag::jejak_koneksi().join("\n");
        assert!(jejak.contains("TCP ke 127.0.0.1"), "jejak: {jejak}");
        assert!(jejak.contains("mulai membalas"), "jejak: {jejak}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn dialer_gagal_dengan_pesan_jelas_bila_port_tertutup() {
        let _kunci = diag::KUNCI_UJI
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Port sementara yang dipastikan tertutup: dibuka lalu langsung ditutup.
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let galat = match DialerCepat.dial("127.0.0.1", port).await {
            Ok(_) => panic!("seharusnya gagal"),
            Err(e) => e.to_string(),
        };
        assert!(!galat.is_empty());
    }

    #[tokio::test]
    async fn aliran_berjejak_menghitung_byte_kedua_arah() {
        let (a, mut b) = tokio::io::duplex(64);
        let mut aliran = StreamBerjejak::baru(a, v4(9));
        aliran.write_all(b"abc").await.unwrap();
        let mut buf = [0u8; 3];
        b.read_exact(&mut buf).await.unwrap();
        b.write_all(b"xy").await.unwrap();
        let mut balik = [0u8; 2];
        aliran.read_exact(&mut balik).await.unwrap();
        assert_eq!(aliran.hitungan(), (3, 2));
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn aliran_yang_ditutup_tanpa_balasan_dicatat_sebagai_diblokir() {
        let _kunci = diag::KUNCI_UJI
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        diag::mulai_jejak();
        let (a, _b) = tokio::io::duplex(64);
        {
            let mut aliran = StreamBerjejak::baru(a, v4(7));
            aliran.write_all(b"ClientHello").await.unwrap();
        }
        let jejak = diag::jejak_koneksi().join("\n");
        assert!(jejak.contains("TIDAK membalas"), "jejak: {jejak}");
        assert!(jejak.contains("10.0.0.7"), "jejak: {jejak}");
    }
}
