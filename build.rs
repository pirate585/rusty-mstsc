fn main() {
    // embed manifest: enables visual styles (comctl32 v6) so tabs look like mstsc
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let d = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}\\app.manifest", d);
        // Windows DLLs are loaded from System32 only, never from the folder the exe is in (a planted dwmapi.dll, for example)
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rerun-if-changed=app.manifest");
        println!("cargo:rerun-if-changed=build.rs");
        // embed the app icon (resource 1): used for the exe in Explorer and the window icons
        println!("cargo:rerun-if-changed=app.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon("app.ico");
        res.compile().expect("failed to embed app.ico");
    }
}