//! Windows: embed the WGc icon and version information into `wgctui.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/wgctui.ico");
    println!("cargo:rerun-if-changed=build.rs");
    // `cfg!(windows)` would describe the machine running the build, not the target.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/wgctui.ico");
        res.set("ProductName", "WGc TUI");
        res.set("FileDescription", "WGc TUI - WireGuard tunnel manager");
        if let Err(e) = res.compile() {
            // The program still works without an icon.
            println!("cargo:warning=could not embed the icon: {e}");
        }
    }
}
