//! Menyematkan ikon dan info versi ke berkas `.exe` Windows.
//! Kegagalan di sini hanya membuat `.exe` tanpa ikon berkas; aplikasi tetap
//! berfungsi dan jendelanya tetap memakai ikon yang dimuat saat berjalan.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "RustWA");
    res.set(
        "FileDescription",
        "RustWA - klien WhatsApp tidak resmi (proyek belajar)",
    );
    res.set(
        "LegalCopyright",
        "Proyek belajar; tidak berafiliasi dengan WhatsApp atau Meta",
    );
    if let Err(e) = res.compile() {
        println!("cargo:warning=gagal menyematkan ikon ke .exe: {e}");
    }
}
