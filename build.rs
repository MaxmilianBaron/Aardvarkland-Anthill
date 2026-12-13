use std::{env, path::PathBuf, process::Command};

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|e| panic!("Could not start {command:?}: {e}"));
    assert!(status.success(), "Build tool failed: {command:?}");
}

fn main() {
    let target = env::var("TARGET").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    if target.contains("windows") {
        for file in ["anthill.rc", "anthill.manifest", "aardvarkland.ico", "aardvarkland-defeated.ico"] {
            println!("cargo:rerun-if-changed=assets/{file}");
        }
        let prefix = match arch.as_str() {
            "x86" => "i686",
            "x86_64" => "x86_64",
            "aarch64" => "aarch64",
            _ => panic!("Unsupported Windows CPU"),
        };
        let msvc = target.ends_with("-msvc");
        let format = if msvc { "res" } else { "coff" };
        let res = out.join(if msvc { "anthill-icon.res" } else { "anthill-icon.o" });
        run(Command::new(format!("{prefix}-w64-mingw32-windres"))
            .args(["-i", "assets/anthill.rc", "-O", format, "-o"])
            .arg(&res));
        println!("cargo:rustc-link-arg={}", res.display());
        if msvc && target.contains("-win7-") {
            for (bin, subsystem) in
                [("aardvarkland", "CONSOLE"), ("anthill_launcher", "WINDOWS"), ("anthill-setup", "WINDOWS")]
            {
                println!("cargo:rustc-link-arg-bin={bin}=/SUBSYSTEM:{subsystem},6.01");
            }
        }
        return;
    }
    let mac = target.ends_with("apple-darwin");
    assert!(mac || target.contains("-linux-"), "Unsupported desktop target: {target}");
    let source = if mac { "src/native/macos.m" } else { "src/native/linux.c" };
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-changed=src/native/desktop.h");
    println!("cargo:rerun-if-env-changed=CC");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let obj = out.join("anthill-desktop.o");
    let mut cc = Command::new(env::var_os("CC").unwrap_or_else(|| "cc".into()));
    cc.args(["-O2", "-fPIC", "-Wall", "-Wextra", "-c", source, "-o"]).arg(&obj);
    if mac {
        cc.args(["-arch", if arch == "aarch64" { "arm64" } else { "x86_64" }]);
    }
    run(&mut cc);
    // A static archive keeps desktop symbols out of executables which do not use them.
    run(Command::new("ar").arg("crs").arg(out.join("libanthill_desktop.a")).arg(obj));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=anthill_desktop");
    if mac {
        for framework in ["Cocoa", "QuartzCore", "CoreGraphics", "AudioToolbox"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    } else {
        println!("cargo:rustc-link-lib=X11");
        println!("cargo:rustc-link-lib=asound");
    }
}
