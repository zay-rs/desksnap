fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    // Eigenes Manifest: Per-Monitor-V2-DPI gilt ab Prozessstart, damit alle
    // Win32-Koordinaten echte physische Pixel sind.
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri-build fehlgeschlagen");
}
