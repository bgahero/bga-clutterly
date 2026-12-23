use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let assets = manifest_dir.join("assets");
    let rc = assets.join("app.rc");
    let obj = out_dir.join("bga-clutterly-res.o");
    let target = env::var("TARGET").unwrap_or_default();

    let windres = find_windres(&target).unwrap_or_else(|| {
        panic!(
            "Could not find windres to embed assets/icon.ico. Install MinGW binutils for GNU targets."
        )
    });

    let status = Command::new(&windres)
        .current_dir(&assets)
        .arg(rc.file_name().unwrap())
        .args(["-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap_or_else(|err| panic!("failed to run {windres}: {err}"));

    if !status.success() {
        panic!("{windres} failed to compile assets/app.rc");
    }

    println!("cargo:rustc-link-arg-bins={}", obj.display());
}

fn find_windres(target: &str) -> Option<String> {
    let mut candidates = Vec::new();
    if target.contains("x86_64") && target.contains("windows-gnu") {
        candidates.push("x86_64-w64-mingw32-windres".to_string());
    }
    candidates.push("windres".to_string());
    if let Ok(prefix) = env::var("WINDRES") {
        candidates.insert(0, prefix);
    }
    candidates.into_iter().find(|cmd| {
        Command::new(cmd)
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    })
}
