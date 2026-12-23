//! Versions, and swapping one program file for the next without ever being left with none.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EXE: &str = "Noon.exe";
const NEW: &str = "Noon.new.exe";
const OLD: &str = "Noon.old.exe";
const READY: &str = "ready.txt";
const TRIAL: &str = "trial.txt";
const SKIP: &str = "skip.txt";
/// Everything this app ever puts next to itself. Removing it means removing these and nothing else.
pub const FILES: [&str; 6] = [EXE, NEW, OLD, READY, TRIAL, SKIP];

/// `1.2.3` as numbers that compare the right way round.
pub fn number(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim().trim_start_matches('v').split('.').map(|n| n.parse().ok());
    let n = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(n)
}
pub fn newer(a: &str, b: &str) -> bool { matches!((number(a), number(b)), (Some(a), Some(b)) if a > b) }

/// What the download page says about the newest version: `latest.txt`, one `name value` on a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Latest { pub version: String, pub file: String, pub size: u64, pub sha256: String }
impl Latest {
    pub fn read(s: &str) -> Option<Self> {
        let get = |k: &str| s.lines().filter_map(|l| l.trim().split_once(' ')).find(|l| l.0 == k).map(|l| l.1.trim().to_string());
        let l = Self { version: get("version")?, file: get("file")?, size: get("size")?.parse().ok()?, sha256: get("sha256")?.to_lowercase() };
        // Only a plain file name next to latest.txt, and nothing absurdly large.
        let plain = !l.file.is_empty() && l.file.len() < 80 && l.file.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && !l.file.starts_with('.');
        (number(&l.version).is_some() && plain && (1..200_000_000).contains(&l.size) && l.sha256.len() == 64 && l.sha256.chars().all(|c| c.is_ascii_hexdigit())).then_some(l)
    }
}

#[derive(Debug, PartialEq)]
pub enum Start { Fine, WentBack }

/// The folder the app is installed in.
pub struct Home(pub PathBuf);
impl Home {
    pub fn at(&self, name: &str) -> PathBuf { self.0.join(name) }
    pub fn exe(&self) -> PathBuf { self.at(EXE) }
    fn read(&self, name: &str) -> Option<String> { fs::read_to_string(self.at(name)).ok().map(|s| s.trim().to_string()) }

    /// Puts a checked download next to the running program, for later.
    pub fn keep(&self, bytes: &[u8], version: &str) -> io::Result<()> {
        let _ = fs::remove_file(self.at(READY));
        fs::create_dir_all(&self.0)?;
        fs::write(self.at(NEW), bytes)?;
        fs::write(self.at(READY), version)
    }
    /// The version that waits here, if it is still worth having.
    pub fn waiting(&self, now: &str) -> Option<String> { self.read(READY).filter(|v| newer(v, now) && self.at(NEW).exists()) }
    /// A version that was tried here and did not start.
    pub fn skipped(&self, v: &str) -> bool { self.read(SKIP).is_some_and(|s| s == v) }

    /// The new file takes the name of the running one. Windows allows renaming a running program, not replacing it.
    pub fn swap(&self) -> io::Result<()> {
        let (exe, new, old) = (self.exe(), self.at(NEW), self.at(OLD));
        if !new.exists() { return Err(io::ErrorKind::NotFound.into()) }
        if old.exists() { fs::remove_file(&old)? }
        let had = exe.exists();
        if had { fs::rename(&exe, &old)? }
        if let Err(e) = fs::rename(&new, &exe) { if had { let _ = fs::rename(&old, &exe); } return Err(e) }
        let _ = fs::remove_file(self.at(READY));
        Ok(())
    }
    /// An update: swaps, and watches whether the new version really starts.
    pub fn update(&self) -> io::Result<()> { fs::write(self.at(TRIAL), "0")?; self.swap().inspect_err(|_| { let _ = fs::remove_file(self.at(TRIAL)); }) }
    /// Called first thing. A new version that twice did not get through its first seconds makes room for the old one.
    pub fn starting(&self, version: &str) -> Start {
        let Some(n) = self.read(TRIAL).map(|s| s.parse::<u32>().unwrap_or(0)) else { return Start::Fine };
        if n < 2 || !self.at(OLD).exists() { let _ = fs::write(self.at(TRIAL), (n + 1).to_string()); return Start::Fine }
        if self.back(version) { Start::WentBack } else { Start::Fine }
    }
    /// The version before takes its place again, and `version` is not fetched a second time by itself.
    pub fn back(&self, version: &str) -> bool {
        let (exe, new, old) = (self.exe(), self.at(NEW), self.at(OLD));
        if !old.exists() { return false }
        let _ = fs::remove_file(&new);
        if fs::rename(&exe, &new).is_err() { return false }
        if fs::rename(&old, &exe).is_err() { let _ = fs::rename(&new, &exe); return false }
        let _ = fs::write(self.at(SKIP), version);
        let _ = fs::remove_file(self.at(TRIAL));
        let _ = fs::remove_file(self.at(READY));
        true
    }
    /// It runs. The old version is no longer needed.
    pub fn settled(&self) {
        let _ = fs::remove_file(self.at(TRIAL));
        let _ = fs::remove_file(self.at(OLD));
        if self.read(READY).is_none() { let _ = fs::remove_file(self.at(NEW)); }
    }
}
pub fn same(a: &Path, b: &Path) -> bool { matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }

#[cfg(test)]
mod tests {
    use super::*;
    fn home(name: &str) -> Home {
        let p = std::env::temp_dir().join(format!("noon-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Home(p)
    }
    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9") && newer("v1.0.0", "0.99.99"));
        assert!(!newer("0.1.0", "0.1.0") && !newer("0.1", "0.0.1") && !newer("1.0.0-x", "0.1.0") && !newer("", "0.1.0"));
    }
    #[test]
    fn only_a_sane_page_is_accepted() {
        let sha = "ab".repeat(32);
        let page = |file: &str, size: &str, sha: &str| Latest::read(&format!("version 0.2.0\r\nfile {file}\r\nsize {size}\r\nsha256 {sha}\r\n"));
        assert_eq!(page("Noon.exe", "10", &sha).unwrap().version, "0.2.0");
        for bad in [page("../Noon.exe", "10", &sha), page("a/b.exe", "10", &sha), page("Noon.exe", "0", &sha), page("Noon.exe", "10", "zz"), Latest::read("<html>not found</html>")] { assert!(bad.is_none()) }
    }
    #[test]
    fn an_update_swaps_and_settles() {
        let h = home("swap");
        fs::write(h.exe(), "one").unwrap();
        h.keep(b"two", "0.2.0").unwrap();
        assert_eq!(h.waiting("0.1.0").as_deref(), Some("0.2.0"));
        assert_eq!(h.waiting("0.2.0"), None);
        h.update().unwrap();
        assert_eq!((fs::read_to_string(h.exe()).unwrap().as_str(), h.waiting("0.1.0")), ("two", None));
        assert_eq!(h.starting("0.2.0"), Start::Fine);
        h.settled();
        assert_eq!(fs::read_dir(&h.0).unwrap().count(), 1, "only the program is left");
        fs::remove_dir_all(&h.0).unwrap();
    }
    #[test]
    fn a_version_that_never_starts_makes_room_for_the_old_one() {
        let h = home("back");
        fs::write(h.exe(), "good").unwrap();
        h.keep(b"bad", "0.2.0").unwrap();
        h.update().unwrap();
        assert_eq!([h.starting("0.2.0"), h.starting("0.2.0"), h.starting("0.2.0")], [Start::Fine, Start::Fine, Start::WentBack]);
        assert_eq!(fs::read_to_string(h.exe()).unwrap(), "good");
        assert!(h.skipped("0.2.0") && !h.skipped("0.2.1"));
        assert_eq!(h.starting("0.1.0"), Start::Fine);
        h.settled();
        assert_eq!(fs::read_to_string(h.exe()).unwrap(), "good");
        fs::remove_dir_all(&h.0).unwrap();
    }
    #[test]
    fn a_missing_download_changes_nothing() {
        let h = home("none");
        fs::write(h.exe(), "one").unwrap();
        assert!(h.update().is_err());
        assert_eq!((fs::read_to_string(h.exe()).unwrap().as_str(), h.at(TRIAL).exists()), ("one", false));
        fs::remove_dir_all(&h.0).unwrap();
    }
}
