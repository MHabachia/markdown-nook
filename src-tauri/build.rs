use std::env;
use std::process::Command;

fn main() {
    println!("cargo:rustc-env=RUST_VERSION_USED={}", rust_version());
    tauri_build::build()
}

/// Version des Compilers, der gerade baut, zum Beispiel aus "rustc 1.94.0 (...)".
fn rust_version() -> String {
    let rustc = env::var_os("RUSTC").expect("Cargo setzt RUSTC");
    let output = Command::new(rustc)
        .arg("--version")
        .output()
        .expect("rustc ist ausführbar");
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .nth(1)
        .expect("rustc nennt seine Version")
        .to_string()
}
