fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Visualizer v3")
            .set("FileDescription", "Visualizer v3")
            .set("LegalCopyright", "Visualizer v3");
        res.compile().expect("Failed to compile Windows resources");
    }
}
