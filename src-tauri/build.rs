fn main() {
    println!("cargo:rerun-if-env-changed=ANTIGRAVITY_PANEL_REPOSITORY");
    tauri_build::build()
}
