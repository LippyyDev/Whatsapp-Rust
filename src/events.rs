//! Pesan yang dipertukarkan antara thread UI dan thread backend.
//! Tipe-tipe ini sengaja tidak memuat tipe dari pustaka WhatsApp.

use crate::model::{ChatId, ChatKind, ChatMessage, MessageStatus, NameSource};

/// Perintah dari UI ke backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SendText {
        chat_id: ChatId,
        text: String,
        /// Pesan yang dibalas (dikutip), bila ada.
        balasan: Option<crate::model::Balasan>,
    },
    /// Kabari lawan bicara bahwa kita sedang/berhenti mengetik.
    Mengetik {
        chat_id: ChatId,
        aktif: bool,
    },
    /// Muat profil sendiri dan pengaturan privasi dari server.
    MuatPengaturan,
    SetNama(String),
    SetInfo(String),
    /// Ganti foto profil dari berkas gambar (dipotong persegi).
    SetFotoProfil(std::path::PathBuf),
    HapusFotoProfil,
    SetPrivasi(
        crate::pengaturan::KategoriPrivasi,
        crate::pengaturan::NilaiPrivasi,
    ),
    /// Kirim berkas (foto, video, audio, dokumen) dari disk.
    KirimBerkas {
        chat_id: ChatId,
        path: std::path::PathBuf,
        keterangan: String,
        balasan: Option<crate::model::Balasan>,
    },
    /// Beri (atau cabut, bila `emoji` kosong) reaksi pada sebuah pesan.
    Reaksi {
        target: TargetPesan,
        emoji: String,
    },
    /// Beri atau cabut bintang sebuah pesan (ikut ke ponsel).
    Bintangi {
        target: TargetPesan,
        ya: bool,
    },
    /// Teruskan pesan ke chat-chat lain.
    Teruskan {
        target: TargetPesan,
        ke: Vec<ChatId>,
    },
    /// Minta ponsel mengirim ulang 50 pesan sebelum pesan tertua yang
    /// tersimpan (`terbaru: false`), atau sebelum pesan terbaru (`true`,
    /// untuk melengkapi pesan lama yang tersimpan tanpa lampiran/kutipan).
    AmbilRiwayat {
        chat_id: ChatId,
        terbaru: bool,
    },
    /// Tolak panggilan masuk yang sedang berdering.
    TolakPanggilan {
        call_id: String,
    },
    /// Unduh lampiran dari pesan lampiran yang dibawa UI (kiriman saluran).
    UnduhMediaProto {
        chat_id: String,
        msg_id: String,
        jenis: crate::model::JenisMedia,
        proto: Vec<u8>,
        buka: bool,
    },
    /// Muat daftar saluran yang diikuti.
    MuatSaluran,
    /// Muat kiriman terbaru sebuah saluran.
    BukaSaluran {
        jid: String,
    },
    /// Ubah isi pesan teks milik sendiri.
    EditPesan {
        target: TargetPesan,
        text: String,
    },
    /// Hapus pesan: untuk semua orang (pesan sendiri) atau untuk saya.
    HapusPesan {
        target: TargetPesan,
        untuk_semua: bool,
        ts: i64,
    },
    /// Minta foto profil untuk (JID, apakah grup). Diantrekan dan dibatasi lajunya.
    Avatars(Vec<(String, bool)>),
    /// Unduh lampiran sebuah pesan. `buka`: setelah siap, buka dengan
    /// aplikasi bawaan Windows (video, dokumen, pesan suara).
    UnduhMedia {
        chat_id: ChatId,
        msg_id: String,
        buka: bool,
    },
    /// Arsipkan/sematkan/bisukan/tandai dibaca sebuah chat (ikut ke ponsel).
    AturChat {
        chat_id: ChatId,
        aksi: crate::model::AksiChat,
    },
    /// Kirim tanda "dibaca" (centang biru) untuk pesan-pesan ini:
    /// (pengirim, id pesan).
    TandaiDibaca {
        chat_id: ChatId,
        pesan: Vec<(String, String)>,
    },
    /// Pilih jawaban polling (pilihan kosong mencabut suara).
    PilihPolling {
        target: TargetPesan,
        pilihan: Vec<String>,
    },
    /// Buat polling baru. `banyak`: boleh memilih lebih dari satu.
    BuatPolling {
        chat_id: ChatId,
        pertanyaan: String,
        pilihan: Vec<String>,
        banyak: bool,
    },
    /// Minta kode tautan 8 karakter untuk menautkan lewat nomor telepon
    /// (nomor berkode negara, hanya angka).
    MintaKodeTautan {
        nomor: String,
    },
    /// Muat info chat: info dan status blokir kontak, atau metadata grup.
    MuatInfoChat {
        chat_id: ChatId,
    },
    /// Blokir (`ya`) atau buka blokir kontak.
    Blokir {
        jid: String,
        ya: bool,
    },
    /// Keluar dari grup.
    KeluarGrup {
        chat_id: ChatId,
    },
    /// Kosongkan chat (ikut ke ponsel). Pesan berbintang disimpan bila
    /// `simpan_bintang`.
    KosongkanChat {
        chat_id: ChatId,
        simpan_bintang: bool,
    },
    /// Hapus chat beserta pesannya (ikut ke ponsel).
    HapusChat {
        chat_id: ChatId,
    },
    /// Cabut perangkat dari akun, hapus sesi dan riwayat lokal, mulai dari awal.
    Logout,
    /// Mulai ulang sesi tanpa menghapus apa pun (mis. setelah QR kedaluwarsa).
    Restart,
    /// Tutup dengan rapi.
    Quit,
}

/// Pesan yang dituju sebuah perintah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPesan {
    pub chat_id: ChatId,
    pub msg_id: String,
    /// Pengirim (JID) atau [`crate::model::SENDER_SAYA`].
    pub sender: String,
    pub from_me: bool,
}

impl TargetPesan {
    pub fn dari(msg: &crate::model::ChatMessage) -> Self {
        Self {
            chat_id: msg.chat_id.clone(),
            msg_id: msg.id.clone(),
            sender: msg.sender.clone(),
            from_me: msg.from_me,
        }
    }
}

/// Kabar dari backend ke UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendEvent {
    /// Seseorang sedang mengetik (1), merekam suara (2), atau berhenti (0).
    Mengetik {
        chat_id: ChatId,
        siapa: String,
        aktivitas: u8,
    },
    /// Profil sendiri.
    Profil(crate::pengaturan::ProfilSaya),
    /// Kode tautan untuk dimasukkan di ponsel (menautkan lewat nomor).
    KodeTautan(String),
    /// Kode tautan gagal diminta.
    KodeTautanGagal(String),
    /// JID akun sendiri (nomor dan LID), diketahui setelah tersambung.
    Saya(Vec<String>),
    /// Info sebuah chat untuk panel info.
    InfoChat(crate::model::InfoChat),
    /// Pengaturan privasi akun.
    Privasi(
        Vec<(
            crate::pengaturan::KategoriPrivasi,
            crate::pengaturan::NilaiPrivasi,
        )>,
    ),
    /// Panggilan masuk sedang berdering (belum bisa dijawab di RustWA).
    PanggilanMasuk {
        call_id: String,
        dari: String,
        video: bool,
    },
    /// Panggilan itu sudah berakhir, dijawab, atau ditolak.
    PanggilanSelesai {
        call_id: String,
    },
    /// Catatan panggilan berubah (muat ulang tab Panggilan).
    PanggilanBerubah,
    /// Daftar saluran yang diikuti.
    DaftarSaluran(Vec<crate::model::Saluran>),
    /// Info lengkap satu saluran (jumlah pengikut terbaru).
    InfoSaluran(crate::model::Saluran),
    /// Kiriman terbaru sebuah saluran.
    PesanSaluran {
        jid: String,
        pesan: Vec<crate::model::PesanSaluran>,
    },
    /// Hasil mengunduh lampiran sebuah pesan.
    Media {
        chat_id: ChatId,
        msg_id: String,
        hasil: crate::media::HasilMedia,
    },
    /// Nomor telepon untuk sebuah LID baru diketahui.
    Alias {
        lid: String,
        pn: String,
    },
    /// Backend mulai menyiapkan sesi.
    Starting,
    /// Bot siap. `paired` benar bila perangkat ini sudah tertaut sebelumnya.
    Ready {
        paired: bool,
    },
    /// Kode QR baru untuk dipindai.
    Qr {
        code: String,
    },
    /// Semua kode QR sudah habis masa berlakunya tanpa dipindai.
    QrExpired,
    /// Penautan berhasil.
    Paired,
    Connected,
    Disconnected,
    /// Sesi berakhir (logout dari aplikasi, atau perangkat dicabut dari ponsel).
    /// Data lokal sudah dihapus oleh backend.
    LoggedOut {
        message: String,
    },
    /// Satu pesan baru sudah tersimpan.
    Message {
        message: ChatMessage,
        kind: ChatKind,
    },
    StatusChanged {
        chat_id: ChatId,
        msg_id: String,
        status: MessageStatus,
    },
    /// Sebuah nama baru diketahui.
    Name {
        jid: String,
        name: String,
        source: NameSource,
    },
    /// Banyak data berubah sekaligus di penyimpanan (riwayat, daftar grup);
    /// UI sebaiknya memuat ulang dari penyimpanan.
    Reload,
    /// Foto profil (berkas gambar mentah) untuk sebuah kontak atau grup.
    Avatar {
        jid: String,
        bytes: Vec<u8>,
    },
    /// Kontak/grup tidak punya foto atau tidak boleh dilihat.
    AvatarKosong {
        jid: String,
    },
    /// Kemajuan sinkronisasi riwayat, 0 sampai 100.
    HistoryProgress(u32),
    /// Informasi atau galat ringan untuk ditampilkan ke pengguna.
    Notice(String),
    /// Kabar berhasil (mis. "Kontak diblokir"), tampil sebentar di bawah.
    Kabar(String),
    /// Galat yang menghentikan sesi; butuh `Restart` atau `Quit`.
    Fatal(String),
}
