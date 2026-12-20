fn main() {
    // embed manifest: enables visual styles (comctl32 v6) so tabs look like mstsc
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let d = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}\\app.manifest", d);
        println!("cargo:rerun-if-changed=app.manifest");
		println!("cargo:rerun-if-changed=build.rs");
    }
}