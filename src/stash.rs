//! The shelf: files at hand. It only remembers where they are; the files themselves stay where they were. No Windows calls here.

/// More than this many are never kept.
const MOST: usize = 60;

/// Paths, the last one first.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Stash { pub all: Vec<String> }
impl Stash {
    pub fn read(text: &str) -> Self { let mut s = Self::default(); for l in text.lines().map(str::trim_end).filter(|l| !l.is_empty()) { if !s.has(l) && s.all.len() < MOST { s.all.push(l.into()) } } s }
    pub fn text(&self) -> String { self.all.iter().map(|p| format!("{p}\n")).collect() }
    /// The same file, however its letters are written.
    fn at(&self, p: &str) -> Option<usize> { let p = p.to_lowercase(); self.all.iter().position(|a| a.to_lowercase() == p) }
    pub fn has(&self, p: &str) -> bool { self.at(p).is_some() }
    /// Puts files in front, in the order they came. One that is there already only moves.
    pub fn add(&mut self, new: &[String]) {
        for p in new.iter().rev().filter(|p| !p.trim().is_empty() && !p.contains(['\n', '\r'])) { if let Some(i) = self.at(p) { self.all.remove(i); } self.all.insert(0, p.clone()) }
        self.all.truncate(MOST);
    }
    pub fn remove(&mut self, p: &str) { if let Some(i) = self.at(p) { self.all.remove(i); } }
}

/// The last part of a path, also of a whole disk.
pub fn name(p: &str) -> &str { p.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(p) }
/// What comes after the last dot, in small letters. Nothing for a name that only begins with one.
pub fn ending(p: &str) -> String { match name(p).rsplit_once('.') { Some((a, b)) if !a.is_empty() && !b.is_empty() && b.len() <= 8 && b.chars().all(|c| c.is_alphanumeric()) => b.to_lowercase(), _ => String::new() } }
/// The sheet a file is drawn as: the letters on it and its colour.
pub fn sheet(ending: &str) -> (String, u32) {
    let c = match ending {
        "pdf" => 0xd63f45,
        "doc" | "docx" | "odt" | "rtf" | "psd" | "ai" => 0x2f6fed,
        "xls" | "xlsx" | "csv" | "ods" => 0x1f8f59,
        "ppt" | "pptx" | "key" | "odp" => 0xd0622a,
        "zip" | "rar" | "7z" | "gz" | "tar" | "iso" => 0xa8721a,
        "exe" | "msi" | "bat" | "cmd" | "ps1" => 0x5b6472,
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "wma" => 0xb8467f,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" => 0x2b8a94,
        e if picture(e) => 0x8a55d8,
        _ => 0x6b7280,
    };
    (ending.chars().take(4).collect::<String>().to_uppercase(), c)
}
/// Whether Windows can show it as a small picture by itself.
pub fn picture(ending: &str) -> bool { matches!(ending, "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "ico" | "heic" | "jfif") }
/// 3.4 MB, 88 KB.
pub fn size(bytes: u64) -> String {
    let mut v = bytes as f64;
    for u in ["B", "KB", "MB", "GB"] { if v < 999.5 { return if v < 9.95 && u != "B" { format!("{v:.1} {u}") } else { format!("{v:.0} {u}") } } v /= 1024.0 }
    format!("{v:.1} TB")
}
/// A name for a file made of words: the first of them, without what Windows does not allow.
pub fn called(words: &str, or: &str) -> String {
    let line = words.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean: String = line.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    let mut out = String::new();
    for w in clean.split_whitespace() { if out.chars().count() + w.chars().count() > 40 { if out.is_empty() { out = w.chars().take(40).collect() } break } if !out.is_empty() { out.push(' ') } out += w }
    safe(&out, or)
}
/// A name Windows takes: none of the words it keeps for itself, and no dot at the end.
pub fn safe(name: &str, or: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let n = n.trim().trim_end_matches(['.', ' ']).to_string();
    let first = n.split('.').next().unwrap_or("").to_uppercase();
    let own = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL") || first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.ends_with(|c: char| c.is_ascii_digit());
    if n.is_empty() || own { or.into() } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }
    #[test]
    fn the_last_ones_come_first_and_none_twice() {
        let mut a = Stash::default();
        a.add(&s(&["C:\\a.txt", "C:\\b.txt"]));
        a.add(&s(&["D:\\c.txt", "c:\\B.TXT"]));
        assert_eq!(a.all, s(&["D:\\c.txt", "c:\\B.TXT", "C:\\a.txt"]));
        assert_eq!(Stash::read(&a.text()), a);
        a.remove("C:\\A.txt");
        assert_eq!(a.all.len(), 2);
        a.add(&(0..90).map(|i| format!("C:\\{i}")).collect::<Vec<_>>());
        assert_eq!((a.all.len(), a.all[0].as_str()), (MOST, "C:\\0"));
    }
    #[test]
    fn names_and_endings() {
        assert_eq!(name("C:\\חוזה חתום.pdf"), "חוזה חתום.pdf");
        assert_eq!((name("D:\\"), name("C:\\x\\")), ("D:", "x"));
        assert_eq!((ending("C:\\a.b\\Photo.JPG").as_str(), ending("C:\\.gitignore").as_str(), ending("C:\\a.b\\none").as_str(), ending("x.a b").as_str()), ("jpg", "", "", ""));
        assert_eq!(sheet("jpeg"), ("JPEG".into(), 0x8a55d8));
        assert_eq!(sheet("torrent").0, "TORR");
    }
    #[test]
    fn sizes_are_short() { assert_eq!([0, 900, 1024, 90_000, 3_600_000, 25 << 20, 5 << 40].map(size), ["0 B", "900 B", "1.0 KB", "88 KB", "3.4 MB", "25 MB", "5.0 TB"]) }
    #[test]
    fn words_become_a_name() {
        assert_eq!(called("\n  שלום: עולם?\nעוד", "x"), "שלום עולם");
        assert_eq!(called("///", "קטע"), "קטע");
        assert_eq!(called(&"מילה ".repeat(30), "x").chars().count(), 39);
        assert_eq!(called(&"ארוך".repeat(30), "x").chars().count(), 40);
        assert_eq!([safe("con.txt", "x"), safe("a/b.png. ", "x"), safe("com1", "x"), safe("comma", "x")], ["x", "a_b.png", "x", "comma"]);
    }
}
