// Use the Windows SDK that ships with the MSVC Rust toolchain prerequisites.
#[cfg(windows)]
fn main() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=packaging/olzi.ico");
    println!("cargo:rerun-if-changed=packaging/settings.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=packaging/settings.manifest");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:packaging/settings.manifest");
    }
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK"))
        .join(r"Windows Kits\10\bin");
    let mut kits: Vec<_> = std::fs::read_dir(sdk).into_iter().flatten().flatten()
        .filter_map(|entry| {
            let version = entry.file_name().to_str()?.split('.').map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>().ok()?;
            let rc = entry.path().join(r"x64\rc.exe");
            rc.is_file().then_some((version, rc))
        }).collect();
    kits.sort();
    let rc = kits.pop().map(|(_, rc)| rc).unwrap_or_else(|| "rc.exe".into());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("settings.res");
    let status = Command::new(rc).current_dir("packaging")
        .args(["/nologo", "/fo"]).arg(&out).arg("settings.rc")
        .status().expect("Windows SDK resource compiler");
    assert!(status.success(), "Could not compile Windows resources");
    println!("cargo:rustc-link-arg={}", out.display());
}

#[cfg(not(windows))]
fn main() {}
