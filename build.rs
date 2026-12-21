fn main() {
    println!("cargo:rerun-if-changed=assets/waffle.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/waffle.ico").exists() {
            res.set_icon("assets/waffle.ico");
        }
        res.set("ProductName", "Waffle");
        res.set("FileDescription", "Waffle — Local Meeting Notes & Live Transcriber");
        res.set("LegalCopyright", "MIT License — Waffle Open Source");
        let _ = res.compile();
    }
}
