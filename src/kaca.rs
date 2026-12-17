//! Mode Liquid Glass lewat pustaka [`liquid_rust`] (wgpu).
//!
//! Alur satu frame:
//!
//! 1. Selama UI dibangun, panel, header, kotak ketik, dan gelembung
//!    mendaftarkan persegi kacanya lewat [`Kaca::daftar`]. Panelnya sendiri
//!    digambar tanpa warna latar.
//! 2. Di akhir frame, [`Kaca::selesai`] menyamakan [`liquid_rust::Scene`]
//!    dengan daftar itu (tambah, pindah, hapus), menerapkan pengaturan, dan
//!    menjalankan pegas animasinya.
//! 3. Saat egui merender, [`PanggilanKaca`] (callback wgpu pertama di lapisan
//!    latar) menyalin wallpaper ke tekstur konten, membiarkan liquid-rust
//!    membiaskan konten itu lewat bentuk-bentuk kaca ke tekstur target, lalu
//!    menempelkan target ke layar. Teks dan ikon egui digambar di atasnya.
//!
//! Kalau GPU menolak (shader/pipa gagal dibuat), mode kaca mati sendiri dan
//! galatnya dilaporkan; aplikasi tetap jalan dengan tampilan biasa.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use liquid_rust::{Color, ContainerId, Glass, GlassId, Material, Scene, Shape};

use crate::pengaturan::{GRADIEN, Kaca as AturKaca, Latar};

/// Jenis bentuk kaca: menentukan material, sudut, dan kelompok penyatuan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JenisKaca {
    /// Panel besar (rel, daftar chat, panel kanan).
    Panel,
    /// Bilah melayang (header chat, kotak ketik).
    Bilah,
    /// Gelembung pesan masuk.
    Masuk,
    /// Gelembung pesan keluar (diwarnai aksen).
    Keluar,
}

impl JenisKaca {
    fn sudut(self) -> Shape {
        match self {
            Self::Panel => Shape::Rounded(20.0),
            Self::Bilah => Shape::Rounded(18.0),
            Self::Masuk | Self::Keluar => Shape::Rounded(12.0),
        }
    }
}

/// Bentuk kaca yang dikumpulkan tampilan (kunci, persegi, jenis), lalu
/// diteruskan ke [`Kaca::daftar`].
pub type BentukTerdaftar = (String, egui::Rect, JenisKaca);

/// Satu bentuk kaca yang didaftarkan frame ini (dalam poin egui).
#[derive(Debug, Clone, PartialEq)]
struct Bentuk {
    kunci: String,
    rect: egui::Rect,
    jenis: JenisKaca,
}

/// Wallpaper siap unggah (RGBA, sRGB).
pub struct GambarLatar {
    pub lebar: u32,
    pub tinggi: u32,
    pub rgba: Vec<u8>,
}

/// Data bersama antara UI dan callback render.
struct Bersama {
    scene: Scene,
    /// Bentuk yang ada di scene: kunci → (id, jenis).
    ids: HashMap<String, (GlassId, JenisKaca)>,
    /// Kelompok penyatuan per jenis (gelembung masuk/keluar menyatu sesamanya).
    wadah: HashMap<JenisKaca, ContainerId>,
    latar: Option<Arc<GambarLatar>>,
    versi_latar: u64,
    /// Galat dari GPU; mode kaca dimatikan bila ada.
    galat: Option<String>,
}

/// Bagian UI dari mode kaca. Satu per aplikasi.
pub struct Kaca {
    bersama: Arc<Mutex<Bersama>>,
    format_layar: Option<wgpu::TextureFormat>,
    bentuk: Vec<Bentuk>,
    terakhir: Option<Instant>,
    /// Pengaturan dan tema yang terakhir diterapkan ke scene.
    diterapkan: Option<(AturKaca, bool, [u8; 3])>,
    /// Latar yang sedang/sudah dibuat, dan hasil pembuatannya di thread lain.
    latar_diminta: Option<(Latar, Option<std::path::PathBuf>)>,
    rx_latar: Option<std::sync::mpsc::Receiver<Result<GambarLatar, String>>>,
    /// Pointer sedang ditekan (untuk kilau tekan pada kaca).
    tekan: bool,
}

impl Default for Kaca {
    fn default() -> Self {
        Self::new()
    }
}

fn kunci_bersama(b: &Mutex<Bersama>) -> std::sync::MutexGuard<'_, Bersama> {
    b.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Kaca {
    pub fn new() -> Self {
        Self {
            bersama: Arc::new(Mutex::new(Bersama {
                scene: Scene::new(),
                ids: HashMap::new(),
                wadah: HashMap::new(),
                latar: None,
                versi_latar: 0,
                galat: None,
            })),
            format_layar: None,
            bentuk: Vec::new(),
            terakhir: None,
            diterapkan: None,
            latar_diminta: None,
            rx_latar: None,
            tekan: false,
        }
    }

    /// Format layar egui-wgpu (dari `CreationContext::wgpu_render_state`).
    /// Tanpa ini mode kaca tidak bisa dipakai.
    pub fn set_format_layar(&mut self, format: wgpu::TextureFormat) {
        self.format_layar = Some(format);
    }

    /// Mode kaca bisa dipakai (ada wgpu dan belum ada galat GPU).
    pub fn tersedia(&self) -> bool {
        self.format_layar.is_some() && kunci_bersama(&self.bersama).galat.is_none()
    }

    /// Galat GPU yang mematikan mode kaca, bila ada.
    pub fn galat(&self) -> Option<String> {
        kunci_bersama(&self.bersama).galat.clone()
    }

    /// Wallpaper sudah siap ditampilkan.
    pub fn latar_siap(&self) -> bool {
        kunci_bersama(&self.bersama).latar.is_some()
    }

    /// Awal frame: pasang callback latar kaca di lapisan paling belakang dan
    /// kosongkan daftar bentuk. Panggil hanya bila mode kaca aktif.
    pub fn mulai(&mut self, ctx: &egui::Context, latar: Latar, gambar: Option<&std::path::Path>) {
        self.bentuk.clear();
        self.minta_latar(latar.untuk_kaca(), gambar);
        let Some(format) = self.format_layar else {
            return;
        };
        let layar = ctx.content_rect();
        ctx.layer_painter(egui::LayerId::background()).add(
            egui_wgpu::Callback::new_paint_callback(
                layar,
                PanggilanKaca {
                    bersama: self.bersama.clone(),
                    format,
                },
            ),
        );
    }

    /// Daftarkan satu bentuk kaca untuk frame ini.
    pub fn daftar(&mut self, kunci: impl Into<String>, rect: egui::Rect, jenis: JenisKaca) {
        if rect.width() >= 4.0 && rect.height() >= 4.0 && rect.is_finite() {
            self.bentuk.push(Bentuk {
                kunci: kunci.into(),
                rect,
                jenis,
            });
        }
    }

    /// Akhir frame: samakan scene dengan bentuk yang terdaftar, terapkan
    /// pengaturan, teruskan pointer, dan jalankan animasi.
    pub fn selesai(&mut self, ctx: &egui::Context, atur: &AturKaca, gelap: bool, aksen: [u8; 3]) {
        self.terima_latar(ctx);
        let sekarang = Instant::now();
        let dt = self
            .terakhir
            .map_or(0.0, |t| (sekarang - t).as_secs_f32().min(0.1));
        self.terakhir = Some(sekarang);
        let (pos, turun) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let mut b = kunci_bersama(&self.bersama);
        let b = &mut *b;
        let ubah_material = self.diterapkan != Some((*atur, gelap, aksen));
        if ubah_material {
            self.diterapkan = Some((*atur, gelap, aksen));
            let a = &mut b.scene.appearance;
            a.dark = gelap;
            a.transparency = atur.transparansi.clamp(0.0, 1.0);
            a.increase_contrast = atur.kontras;
            a.reduce_motion = !atur.animasi;
            // Teks mengikuti tema, jadi kaca kecil tidak boleh berbalik warna.
            a.adapt_to_content = false;
            b.scene.physics = atur.animasi;
        }
        // Kelompok penyatuan: jarak "tingkat cair".
        for jenis in [
            JenisKaca::Panel,
            JenisKaca::Bilah,
            JenisKaca::Masuk,
            JenisKaca::Keluar,
        ] {
            let id = *b
                .wadah
                .entry(jenis)
                .or_insert_with(|| b.scene.add_container(atur.cair, 0));
            if ubah_material {
                b.scene.set_container_spacing(id, atur.cair);
            }
        }
        // Hapus yang tidak lagi terdaftar.
        let ada: std::collections::HashSet<&str> =
            self.bentuk.iter().map(|x| x.kunci.as_str()).collect();
        let hilang: Vec<String> = b
            .ids
            .keys()
            .filter(|k| !ada.contains(k.as_str()))
            .cloned()
            .collect();
        for k in hilang {
            if let Some((id, _)) = b.ids.remove(&k) {
                b.scene.remove(id);
            }
        }
        // Tambah atau pindahkan.
        for x in &self.bentuk {
            let r = liquid_rust::Rect::new(
                x.rect.left(),
                x.rect.top(),
                x.rect.width(),
                x.rect.height(),
            );
            let material = material(x.jenis, atur, aksen);
            match b.ids.get(&x.kunci) {
                Some((id, jenis)) if *jenis == x.jenis => {
                    b.scene.place(*id, r);
                    if ubah_material {
                        b.scene.set_material(*id, material);
                    }
                }
                lama => {
                    if let Some((id, _)) = lama {
                        b.scene.remove(*id);
                    }
                    let mut g = Glass::new(r)
                        .shape(x.jenis.sudut())
                        .material(material)
                        .container(b.wadah[&x.jenis]);
                    if x.jenis != JenisKaca::Panel {
                        g = g.interactive();
                    }
                    let id = b.scene.add(g);
                    b.ids.insert(x.kunci.clone(), (id, x.jenis));
                }
            }
        }
        // Kilau tekan dari pointer, seperti jari di iOS.
        if let Some(p) = pos {
            let p = liquid_rust::Vec2::new(p.x, p.y);
            match (turun, self.tekan) {
                (true, false) => {
                    b.scene.pointer_down(p);
                }
                (true, true) => b.scene.pointer_move(p),
                (false, true) => b.scene.pointer_up(),
                (false, false) => {}
            }
        }
        self.tekan = turun && pos.is_some();
        if b.scene.update(dt) {
            ctx.request_repaint();
        }
    }

    /// Mode kaca dimatikan: kosongkan scene supaya tidak ada sisa bentuk.
    pub fn kosongkan(&mut self) {
        let mut b = kunci_bersama(&self.bersama);
        let ids: Vec<GlassId> = b.ids.drain().map(|(_, (id, _))| id).collect();
        for id in ids {
            b.scene.remove(id);
        }
        self.bentuk.clear();
        self.terakhir = None;
    }

    /// Buat wallpaper (gradien atau gambar sendiri) di thread lain bila berubah.
    fn minta_latar(&mut self, latar: Latar, gambar: Option<&std::path::Path>) {
        let kunci = (latar, gambar.map(std::path::Path::to_path_buf));
        if self.latar_diminta.as_ref() == Some(&kunci) {
            return;
        }
        self.latar_diminta = Some(kunci.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx_latar = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(buat_latar(kunci.0, kunci.1.as_deref()));
        });
    }

    fn terima_latar(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx_latar else {
            return;
        };
        match rx.try_recv() {
            Ok(hasil) => {
                self.rx_latar = None;
                let gambar = match hasil {
                    Ok(g) => g,
                    Err(e) => {
                        log::warn!("wallpaper kaca gagal dibuat, memakai gradien: {e}");
                        match buat_latar(Latar::Gradien(0), None) {
                            Ok(g) => g,
                            Err(_) => return,
                        }
                    }
                };
                let mut b = kunci_bersama(&self.bersama);
                b.latar = Some(Arc::new(gambar));
                b.versi_latar += 1;
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.rx_latar = None,
        }
    }
}

/// Material untuk satu jenis bentuk, dari material "regular" Apple dikali
/// pengaturan pengguna.
pub fn material(jenis: JenisKaca, atur: &AturKaca, aksen: [u8; 3]) -> Material {
    let dasar = Material::regular();
    let mut m = Material {
        refraction: (dasar.refraction * atur.pembiasan).clamp(0.0, 1.0),
        depth: dasar.depth * atur.pembiasan.clamp(0.25, 2.0),
        dispersion: (dasar.dispersion * atur.dispersi).clamp(0.0, 1.0),
        frost: dasar.frost * atur.buram,
        specular: (dasar.specular * atur.kilau).clamp(0.0, 1.0),
        splay: dasar.splay,
        ..dasar
    };
    match jenis {
        JenisKaca::Keluar => {
            let hex =
                (u32::from(aksen[0]) << 16) | (u32::from(aksen[1]) << 8) | u32::from(aksen[2]);
            m.tint = Some(Color::hex(hex).with_alpha(0.55));
            m.depth = m.depth.min(14.0);
        }
        JenisKaca::Masuk => m.depth = m.depth.min(14.0),
        JenisKaca::Bilah => m.depth = m.depth.min(22.0),
        JenisKaca::Panel => {}
    }
    m
}

/// Sisi panjang wallpaper gradien (piksel); GPU menskalakannya ke layar.
const SISI_LATAR: u32 = 1280;
/// Batas sisi wallpaper dari gambar sendiri.
const SISI_GAMBAR: u32 = 2560;

/// Membuat wallpaper: gradien bawaan, atau gambar sendiri (diperkecil).
pub fn buat_latar(latar: Latar, gambar: Option<&std::path::Path>) -> Result<GambarLatar, String> {
    match (latar, gambar) {
        (Latar::Gambar, Some(path)) => {
            let bytes = std::fs::read(path).map_err(|e| format!("membaca gambar: {e}"))?;
            let d = crate::avatar::dekode_gambar(&bytes, SISI_GAMBAR)?;
            Ok(GambarLatar {
                lebar: d.lebar as u32,
                tinggi: d.tinggi as u32,
                rgba: d.rgba,
            })
        }
        (Latar::Gradien(i), _) => Ok(gradien(usize::from(i), SISI_LATAR, SISI_LATAR * 5 / 8)),
        _ => Ok(gradien(0, SISI_LATAR, SISI_LATAR * 5 / 8)),
    }
}

/// Gradien bawaan: empat warna di sudut, ditambah dua gumpalan warna lembut
/// supaya pembiasan kaca terlihat.
pub fn gradien(i: usize, lebar: u32, tinggi: u32) -> GambarLatar {
    let (_, w) = GRADIEN[i.min(GRADIEN.len() - 1)];
    let f = |c: [u8; 3]| [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])];
    let (c0, c1, c2, c3) = (f(w[0]), f(w[1]), f(w[2]), f(w[3]));
    let campur = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let mut rgba = Vec::with_capacity((lebar * tinggi * 4) as usize);
    for y in 0..tinggi {
        let v = y as f32 / (tinggi - 1).max(1) as f32;
        for x in 0..lebar {
            let u = x as f32 / (lebar - 1).max(1) as f32;
            let atas = campur(c0, c3, u);
            let bawah = campur(c3, c0, u);
            let mut c = campur(atas, bawah, v);
            // Gumpalan: warna kedua di kiri bawah, ketiga di kanan atas.
            for (cx, cy, r, warna) in [(0.22, 0.72, 0.55, c1), (0.78, 0.28, 0.5, c2)] {
                let dx = (u - cx) * lebar as f32 / tinggi as f32;
                let dy = v - cy;
                let d = (dx * dx + dy * dy).sqrt() / r;
                let t = (1.0 - d).clamp(0.0, 1.0);
                c = campur(c, warna, t * t * (3.0 - 2.0 * t));
            }
            rgba.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    GambarLatar {
        lebar,
        tinggi,
        rgba,
    }
}

/// Callback wgpu: wallpaper → konten → kaca → layar.
struct PanggilanKaca {
    bersama: Arc<Mutex<Bersama>>,
    format: wgpu::TextureFormat,
}

impl egui_wgpu::CallbackTrait for PanggilanKaca {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layar: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        sumber: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let mut b = kunci_bersama(&self.bersama);
        if b.galat.is_some() {
            return Vec::new();
        }
        if !sumber.contains::<GpuKaca>() {
            match GpuKaca::new(device, self.format) {
                Ok(g) => {
                    sumber.insert(g);
                }
                Err(e) => {
                    log::error!("Liquid Glass dimatikan: {e}");
                    b.galat = Some(e);
                    return Vec::new();
                }
            }
        }
        let Some(gpu) = sumber.get_mut::<GpuKaca>() else {
            return Vec::new();
        };
        let ukuran = (layar.size_in_pixels[0], layar.size_in_pixels[1]);
        let b = &mut *b;
        let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            gpu.render(
                device,
                queue,
                encoder,
                ukuran,
                layar.pixels_per_point,
                b.latar.as_deref(),
                b.versi_latar,
                &b.scene,
            )
        }));
        if hasil.is_err() {
            b.galat = Some("render kaca gagal".into());
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        sumber: &egui_wgpu::CallbackResources,
    ) {
        let Some(gpu) = sumber.get::<GpuKaca>() else {
            return;
        };
        let Some(ikat) = &gpu.ikat_tampil else {
            return;
        };
        // Seluruh layar, bukan hanya potongan callback.
        let [w, h] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, w, h);
        pass.set_pipeline(&gpu.pipa_tampil);
        pass.set_bind_group(0, ikat, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Format tekstur konten dan target liquid-rust (dibaca sebagai warna linear).
const FORMAT_KONTEN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

const SHADER: &str = r#"
struct Seragam { skala: vec2<f32>, geser: vec2<f32> };
@group(0) @binding(0) var tek: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> u: Seragam;
struct Keluar { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> Keluar {
    var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    let xy = p[i];
    var o: Keluar;
    o.pos = vec4<f32>(xy, 0.0, 1.0);
    o.uv = vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5) * u.skala + u.geser;
    return o;
}
@fragment fn fs(v: Keluar) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(tek, smp, v.uv).rgb, 1.0);
}
"#;

/// Sumber daya GPU mode kaca (disimpan di `CallbackResources` egui-wgpu).
pub struct GpuKaca {
    renderer: liquid_rust::Renderer,
    sampler: wgpu::Sampler,
    tata: wgpu::BindGroupLayout,
    pipa_sampul: wgpu::RenderPipeline,
    pipa_tampil: wgpu::RenderPipeline,
    seragam_sampul: wgpu::Buffer,
    seragam_tampil: wgpu::Buffer,
    /// Layar egui memakai format sRGB (target dibaca linear) atau tidak.
    layar_srgb: bool,
    latar: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32))>,
    versi_latar: u64,
    ukuran: (u32, u32),
    konten: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Target: tampilan sRGB untuk liquid-rust, tampilan untuk ditempel ke layar.
    target: Option<(wgpu::Texture, wgpu::TextureView, wgpu::TextureView)>,
    ikat_sampul: Option<wgpu::BindGroup>,
    ikat_tampil: Option<wgpu::BindGroup>,
}

impl GpuKaca {
    pub fn new(device: &wgpu::Device, format_layar: wgpu::TextureFormat) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let buat = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Self::buat(device, format_layar)
        }));
        let galat = tunggu(scope.pop());
        match (buat, galat) {
            (Ok(g), None) => Ok(g),
            (_, Some(e)) => Err(format!("GPU menolak pipa kaca: {e}")),
            (Err(_), None) => Err("pembuatan pipa kaca gagal".into()),
        }
    }

    fn buat(device: &wgpu::Device, format_layar: wgpu::TextureFormat) -> Self {
        let renderer = liquid_rust::Renderer::new(device, FORMAT_KONTEN);
        let modul = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kaca-tempel"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let tata = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kaca-tata"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let tata_pipa = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kaca-tata-pipa"),
            bind_group_layouts: &[Some(&tata)],
            immediate_size: 0,
        });
        let pipa = |format: wgpu::TextureFormat, nama: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(nama),
                layout: Some(&tata_pipa),
                vertex: wgpu::VertexState {
                    module: &modul,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &modul,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipa_sampul = pipa(FORMAT_KONTEN, "kaca-sampul");
        let pipa_tampil = pipa(format_layar, "kaca-tampil");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kaca-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let seragam = |nama: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(nama),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            renderer,
            sampler,
            tata,
            pipa_sampul,
            pipa_tampil,
            seragam_sampul: seragam("kaca-seragam-sampul"),
            seragam_tampil: seragam("kaca-seragam-tampil"),
            layar_srgb: format_layar.is_srgb(),
            latar: None,
            versi_latar: 0,
            ukuran: (0, 0),
            konten: None,
            target: None,
            ikat_sampul: None,
            ikat_tampil: None,
        }
    }

    fn ikat(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        seragam: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kaca-ikat"),
            layout: &self.tata,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: seragam.as_entire_binding(),
                },
            ],
        })
    }

    /// Satu frame: siapkan tekstur, salin wallpaper bila berubah, render kaca.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        ukuran: (u32, u32),
        skala: f32,
        latar: Option<&GambarLatar>,
        versi_latar: u64,
        scene: &Scene,
    ) {
        if ukuran.0 == 0 || ukuran.1 == 0 {
            return;
        }
        let mut konten_berubah = false;
        // Tekstur konten dan target mengikuti ukuran layar.
        if self.ukuran != ukuran || self.konten.is_none() {
            self.ukuran = ukuran;
            let ext = wgpu::Extent3d {
                width: ukuran.0,
                height: ukuran.1,
                depth_or_array_layers: 1,
            };
            let konten = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kaca-konten"),
                size: ext,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT_KONTEN,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let konten_view = konten.create_view(&Default::default());
            // Target berformat non-sRGB dengan tampilan sRGB: liquid-rust
            // menulis lewat tampilan sRGB; layar non-sRGB (gaya egui) membaca
            // nilai mentahnya, layar sRGB membaca nilai linear.
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kaca-target"),
                size: ext,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[FORMAT_KONTEN],
            });
            let target_srgb = target.create_view(&wgpu::TextureViewDescriptor {
                format: Some(FORMAT_KONTEN),
                ..Default::default()
            });
            let target_tampil = if self.layar_srgb {
                target.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(FORMAT_KONTEN),
                    ..Default::default()
                })
            } else {
                target.create_view(&Default::default())
            };
            queue.write_buffer(&self.seragam_tampil, 0, &byte_f32(&[1.0, 1.0, 0.0, 0.0]));
            self.ikat_tampil = Some(self.ikat(device, &target_tampil, &self.seragam_tampil));
            self.konten = Some((konten, konten_view));
            self.target = Some((target, target_srgb, target_tampil));
            konten_berubah = true;
        }
        // Wallpaper baru: unggah teksturnya.
        if let Some(l) = latar
            && (self.versi_latar != versi_latar || self.latar.is_none())
        {
            self.versi_latar = versi_latar;
            let ext = wgpu::Extent3d {
                width: l.lebar,
                height: l.tinggi,
                depth_or_array_layers: 1,
            };
            let tek = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("kaca-latar"),
                size: ext,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT_KONTEN,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                tek.as_image_copy(),
                &l.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * l.lebar),
                    rows_per_image: Some(l.tinggi),
                },
                ext,
            );
            let view = tek.create_view(&Default::default());
            self.latar = Some((tek, view, (l.lebar, l.tinggi)));
            self.ikat_sampul = None;
            konten_berubah = true;
        }
        let (Some((_, konten_view)), Some((_, target_srgb, _))) = (&self.konten, &self.target)
        else {
            return;
        };
        if konten_berubah && let Some((_, latar_view, (lw, lh))) = &self.latar {
            // Wallpaper menutupi layar (cover), di tengah.
            let s = (ukuran.0 as f32 / *lw as f32).max(ukuran.1 as f32 / *lh as f32);
            let su = ukuran.0 as f32 / (*lw as f32 * s);
            let sv = ukuran.1 as f32 / (*lh as f32 * s);
            queue.write_buffer(
                &self.seragam_sampul,
                0,
                &byte_f32(&[su, sv, (1.0 - su) / 2.0, (1.0 - sv) / 2.0]),
            );
            if self.ikat_sampul.is_none() {
                self.ikat_sampul = Some(self.ikat(device, latar_view, &self.seragam_sampul));
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kaca-sampul"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: konten_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipa_sampul);
            pass.set_bind_group(0, self.ikat_sampul.as_ref(), &[]);
            pass.draw(0..3, 0..1);
        }
        self.renderer.render(
            device,
            queue,
            encoder,
            &liquid_rust::Frame {
                content: konten_view,
                target: target_srgb,
                size: ukuran,
                scale: skala,
                content_changed: konten_berubah,
            },
            scene,
        );
    }
}

/// Empat f32 sebagai byte (urutan byte mesin) untuk buffer seragam.
fn byte_f32(v: &[f32; 4]) -> [u8; 16] {
    let mut out = [0u8; 16];
    for (i, x) in v.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_ne_bytes());
    }
    out
}

/// Menunggu future yang (di wgpu native) selesai seketika.
fn tunggu<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mulai = Instant::now();
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        if mulai.elapsed().as_secs() > 5 {
            panic!("future wgpu tidak selesai");
        }
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradien_berukuran_benar_dan_berwarna() {
        let g = gradien(1, 64, 40);
        assert_eq!(g.rgba.len(), 64 * 40 * 4);
        assert!(g.rgba.chunks(4).all(|p| p[3] == 255));
        // Tidak polos: ada variasi warna.
        let a = &g.rgba[0..3];
        assert!(g.rgba.chunks(4).any(|p| &p[0..3] != a));
        // Indeks di luar batas memakai gradien terakhir, tanpa panik.
        assert_eq!(gradien(99, 8, 8).rgba.len(), 8 * 8 * 4);
    }

    #[test]
    fn latar_gambar_rusak_galat_dan_pola_jadi_gradien() {
        let dir = crate::testutil::TempDir::new("kaca");
        let p = dir.path().join("rusak.jpg");
        std::fs::write(&p, b"bukan gambar").unwrap();
        assert!(buat_latar(Latar::Gambar, Some(&p)).is_err());
        let g = buat_latar(Latar::Pola, None).unwrap();
        assert_eq!((g.lebar, g.tinggi), (SISI_LATAR, SISI_LATAR * 5 / 8));
    }

    #[test]
    fn material_mengikuti_pengaturan() {
        let mut atur = AturKaca::default();
        let biasa = material(JenisKaca::Panel, &atur, [33, 192, 99]);
        assert_eq!(biasa.frost, Material::regular().frost);
        atur.buram = 2.0;
        atur.pembiasan = 0.0;
        let m = material(JenisKaca::Panel, &atur, [33, 192, 99]);
        assert_eq!(m.frost, Material::regular().frost * 2.0);
        assert_eq!(m.refraction, 0.0);
        let keluar = material(JenisKaca::Keluar, &atur, [33, 192, 99]);
        assert!(keluar.tint.is_some(), "gelembung keluar diwarnai aksen");
        assert!(material(JenisKaca::Masuk, &atur, [0, 0, 0]).tint.is_none());
    }

    #[test]
    fn scene_mengikuti_bentuk_yang_terdaftar() {
        let ctx = egui::Context::default();
        let mut k = Kaca::new();
        let atur = AturKaca::default();
        let r = |x: f32| egui::Rect::from_min_size(egui::pos2(x, 10.0), egui::vec2(100.0, 40.0));
        k.daftar("a", r(0.0), JenisKaca::Panel);
        k.daftar("b", r(200.0), JenisKaca::Masuk);
        k.daftar(
            "kecil",
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0)),
            JenisKaca::Masuk,
        );
        k.selesai(&ctx, &atur, true, [33, 192, 99]);
        {
            let b = kunci_bersama(&k.bersama);
            assert_eq!(b.ids.len(), 2, "bentuk terlalu kecil dilewati");
            assert!(b.scene.appearance.dark);
            assert!(!b.scene.appearance.adapt_to_content);
        }
        // Frame berikut: "a" pindah, "b" hilang.
        k.bentuk.clear();
        k.daftar("a", r(50.0), JenisKaca::Panel);
        k.selesai(&ctx, &atur, true, [33, 192, 99]);
        let b = kunci_bersama(&k.bersama);
        assert_eq!(b.ids.len(), 1);
        let (id, _) = b.ids["a"];
        assert_eq!(b.scene.current_frame(id).unwrap().x, 50.0);
    }

    /// Render sungguhan di GPU (atau perender perangkat lunak). Dilewati bila
    /// tidak ada adaptor wgpu.
    #[test]
    fn render_kaca_di_gpu() {
        let instance = wgpu::Instance::default();
        let Ok(adapter) = tunggu(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        else {
            eprintln!("tidak ada adaptor GPU; uji render kaca dilewati");
            return;
        };
        let (device, queue) =
            tunggu(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let mut gpu = GpuKaca::new(&device, format).expect("pipa kaca dibuat");
        let mut scene = Scene::new();
        scene.physics = false;
        scene.add(
            Glass::new(liquid_rust::Rect::new(20.0, 20.0, 120.0, 60.0)).shape(Shape::Rounded(18.0)),
        );
        scene.update(0.016);
        let latar = gradien(0, 64, 40);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&Default::default());
        gpu.render(
            &device,
            &queue,
            &mut encoder,
            (200, 120),
            1.0,
            Some(&latar),
            1,
            &scene,
        );
        queue.submit([encoder.finish()]);
        let galat = tunggu(scope.pop());
        assert!(galat.is_none(), "{galat:?}");
        assert!(gpu.ikat_tampil.is_some());
        // Ukuran berubah: tekstur dibuat ulang tanpa galat.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&Default::default());
        gpu.render(
            &device,
            &queue,
            &mut encoder,
            (300, 150),
            2.0,
            Some(&latar),
            1,
            &scene,
        );
        queue.submit([encoder.finish()]);
        assert!(tunggu(scope.pop()).is_none());
        assert_eq!(gpu.ukuran, (300, 150));
    }
}
