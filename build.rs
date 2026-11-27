fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Visualizer v3")
            .set("FileDescription", "Visualizer v3")
            .set("LegalCopyright", "Visualizer v3");
        res.compile().expect("Failed to compile Windows resources");
    }
}
