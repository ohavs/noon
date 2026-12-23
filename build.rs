//! Puts the icon, the version and the manifest into the Windows program.
use std::process::Command;
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon-rest.ico");
    let is = |k: &str, v: &str| std::env::var(k).is_ok_and(|x| x == v);
    if !is("CARGO_CFG_TARGET_OS", "windows") || !is("CARGO_CFG_TARGET_ENV", "gnu") { return }
    let dir = std::env::var("OUT_DIR").unwrap();
    let (rc, out) = (format!("{dir}/app.rc"), format!("{dir}/app.o"));
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    std::fs::write(&rc, std::fs::read_to_string("assets/app.rc").unwrap().replace("@N@", &v.replace('.', ",")).replace("@V@", &v)).unwrap();
    let ok = Command::new("x86_64-w64-mingw32-windres").args(["-I", "assets", &rc, &out]).status().or_else(|_| Command::new("windres").args(["-I", "assets", &rc, &out]).status());
    assert!(ok.is_ok_and(|s| s.success()), "windres is needed for the icon and manifest");
    println!("cargo:rustc-link-arg-bins={out}");
}
