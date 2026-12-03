use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/anthill.rc");
    println!("cargo:rerun-if-changed=assets/aardvarkland.ico");
    println!("cargo:rerun-if-changed=assets/aardvarkland-defeated.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let resource = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"))
        .join("anthill-icon.o");
    let status = Command::new("llvm-windres")
        .args(["--input", "assets/anthill.rc", "--output-format=coff", "--output"])
        .arg(&resource)
        .status()
        .expect("LLVM-MinGW llvm-windres must be on PATH");
    assert!(status.success(), "Windows icon compilation failed");
    println!("cargo:rustc-link-arg={}", resource.display());
}
