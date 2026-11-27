use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let res_path = format!("{}/app.o", out_dir);

    let status = Command::new("windres")
        .args(["assets/app.rc", "-O", "coff", "-o", &res_path])
        .status();

    if let Ok(s) = status {
        if s.success() {
            println!("cargo:rustc-link-arg={}", res_path);
        }
    }
}
