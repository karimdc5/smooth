// What this copy is built from. An update puts a finished program in the place of this one, so whoever has changed the
// code must not lose that by a click. Shared by the build script and its test.
use std::path::Path;
use std::process::Command;

pub const HOME: &str = "github.com/karimdc5/smooth";
/// What ends up in the program. Somebody who only changed a text beside it has the same one.
pub const CODE: [&str; 4] = ["crates", "Cargo.toml", "Cargo.lock", ".cargo"];

pub fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// The name git has here for the place that releases come from.
pub fn remote(root: &Path) -> Option<String> {
    git(root, &["config", "--get-regexp", r"^remote\..*\.url$"])?.lines().find_map(|l| {
        let (key, url) = l.split_once(' ')?;
        let url = url.trim().trim_end_matches('/').trim_end_matches(".git").replace(':', "/").to_lowercase();
        url.ends_with(HOME).then(|| key.strip_prefix("remote.")?.strip_suffix(".url").map(String::from)).flatten()
    })
}
/// `clean`: the code is one that was published. `own`: it was changed. `unknown`: nobody can tell, so better be careful.
pub fn from(root: &Path) -> &'static str {
    let same = || {
        // The folder may be part of something larger.
        if !git(root, &["rev-parse", "--show-prefix"])?.is_empty() {
            return None;
        }
        let base = git(root, &["merge-base", "HEAD", &format!("refs/remotes/{}/main", remote(root)?)])?;
        let mut look = vec!["-c", "core.safecrlf=false", "diff", "--name-only", &base, "--"];
        look.extend(CODE);
        let mut new = vec!["ls-files", "--others", "--exclude-standard", "--"];
        new.extend(CODE);
        Some(git(root, &look)?.is_empty() && git(root, &new)?.is_empty())
    };
    match same() {
        Some(true) => "clean",
        Some(false) => "own",
        None => "unknown",
    }
}
