fn main() {
    // The Windows program icon is compiled into the executable. Rebuild it whenever an icon
    // changes, or the installer keeps shipping the old one.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
