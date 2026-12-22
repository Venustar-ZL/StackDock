fn main() {
    // Without this, a cached build keeps the old icon embedded in the Windows executable.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
