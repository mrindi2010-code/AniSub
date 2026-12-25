//! Le pone al .exe el icono de AniSub, para que se vea en el Explorador y la barra de tareas.

fn main() {
    println!("cargo:rerun-if-changed=arte/anisub.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new()
            .set_icon("arte/anisub.ico")
            .set("ProductName", "AniSub")
            .set("FileDescription", "AniSub")
            .set("LegalCopyright", "© 2026 MrIndi. Licencia Apache 2.0")
            .compile()
            .unwrap();
    }
}
