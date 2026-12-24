//! Puts the icon into the Windows exe, for Explorer and the taskbar. The window
//! icon is set separately in `gui.rs`.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    #[cfg(windows)]
    embed_resource::compile("assets/icon.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
