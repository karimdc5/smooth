//! Gives the program its icon, its manifest, what Explorer says about it, and whether its code was changed.
use std::path::Path;

#[path = "built.rs"]
mod built;

fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=built.rs");
    source();
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico").set_manifest_file("res/smooth.manifest").set("ProductName", "Smooth").set("FileDescription", "Smooth").set("LegalCopyright", "Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}

fn source() {
    println!("cargo:rerun-if-env-changed=SMOOTH_BUILT");
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let root = Path::new(&here).ancestors().nth(2).unwrap_or(Path::new("."));
    let mut watch: Vec<_> = built::CODE.iter().map(|p| root.join(p)).collect();
    // What was a change of one's own is none once it is published.
    let main = built::remote(root).map(|r| format!("refs/remotes/{r}/main"));
    for p in ["logs/HEAD", "HEAD"].into_iter().chain(main.as_deref()) {
        watch.extend(built::git(root, &["rev-parse", "--git-path", p]).map(|p| root.join(p)));
    }
    for p in watch.iter().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    // Only the release workflow says `release`.
    let how = if std::env::var("SMOOTH_BUILT").is_ok_and(|b| b == "release") { "release" } else { built::from(root) };
    println!("cargo:rustc-env=SMOOTH_BUILT={how}");
    // Where the code is, for the message to Claude. A published program says nothing about the computer it was built on.
    let folder = if matches!(how, "own" | "unknown") { root.display().to_string() } else { String::new() };
    println!("cargo:rustc-env=SMOOTH_SOURCE={folder}");
}
