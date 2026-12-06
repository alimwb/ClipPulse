use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=native");
    let target = env::var("TARGET").unwrap();
    assert!(target.ends_with("apple-darwin"), "ClipPulse requires macOS");
    let arch = if target.starts_with("aarch64") {
        "arm64"
    } else {
        "x86_64"
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for source in ["platform", "interface"] {
        let object = out.join(format!("{source}.o"));
        let status = Command::new("xcrun")
            .args([
                "--sdk",
                "macosx",
                "clang",
                "-arch",
                arch,
                "-mmacosx-version-min=13.0",
                "-fobjc-arc",
                "-O2",
                "-Wall",
                "-Wextra",
                "-c",
            ])
            .arg(format!("native/{source}.m"))
            .arg("-o")
            .arg(&object)
            .status()
            .expect("Run xcrun; install Apple command line tools if needed");
        assert!(status.success(), "Compiling {source}.m failed");
        println!("cargo:rustc-link-arg={}", object.display());
    }
    for framework in [
        "AppKit",
        "Carbon",
        "ApplicationServices",
        "CoreWLAN",
        "IOBluetooth",
        "ImageIO",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=sqlite3");
}
