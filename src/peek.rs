//! What a file is, as far as it can be said without opening it in its own program. No Windows calls here.
use crate::stash::{ending, name, picture};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind { Picture, Pdf, Text, Sound, Film, Zip, Folder, #[default] Other }
/// What a file can be turned into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form { Jpg, Png, Pdf, Mp3, M4a, Wav, Mp4 }
impl Form {
    pub fn ending(self) -> &'static str { match self { Self::Jpg => "jpg", Self::Png => "png", Self::Pdf => "pdf", Self::Mp3 => "mp3", Self::M4a => "m4a", Self::Wav => "wav", Self::Mp4 => "mp4" } }
    pub fn read(s: &str) -> Option<Self> { [Self::Jpg, Self::Png, Self::Pdf, Self::Mp3, Self::M4a, Self::Wav, Self::Mp4].into_iter().find(|f| f.ending() == s) }
    /// Whether it can be smaller and worse.
    pub fn bends(self) -> bool { !matches!(self, Self::Png | Self::Wav) }
}
impl Kind {
    pub fn of(path: &str, dir: bool) -> Self {
        if dir { return Self::Folder }
        match ending(path).as_str() {
            "pdf" => Self::Pdf,
            "ico" => Self::Other,
            e if picture(e) => Self::Picture,
            "mp3" | "wav" | "flac" | "m4a" | "wma" | "aac" | "ogg" | "opus" => Self::Sound,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "3gp" => Self::Film,
            "zip" | "jar" | "apk" | "epub" | "cbz" => Self::Zip,
            "txt" | "md" | "log" | "csv" | "tsv" | "json" | "xml" | "html" | "htm" | "css" | "js" | "ts" | "tsx" | "jsx" | "rs" | "py" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt" | "go" | "rb" | "php" | "swift" | "sql" | "sh" | "bat" | "cmd" | "ps1" | "ini" | "toml" | "yaml" | "yml" | "cfg" | "conf" | "srt" | "vtt" | "ics" | "vcf" | "tex" | "reg" | "url" => Self::Text,
            _ => Self::Other,
        }
    }
    pub fn forms(self) -> &'static [Form] { match self { Self::Picture => &[Form::Jpg, Form::Png, Form::Pdf], Self::Sound => &[Form::Mp3, Form::M4a, Form::Wav], Self::Film => &[Form::Mp4, Form::Mp3], _ => &[] } }
    /// What one most likely wants: another one than it is.
    pub fn first(self, path: &str) -> Option<Form> { let e = ending(path); self.forms().iter().find(|f| f.ending() != e && !(**f == Form::Jpg && matches!(e.as_str(), "jpeg" | "jfif"))).copied() }
}
/// 4:47, 1:02:09.
pub fn long(seconds: f64) -> String { let s = seconds.max(0.0).round() as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
pub fn pages(n: u32, he: bool) -> String { match (he, n) { (true, 1) => "עמוד אחד".into(), (true, n) => format!("{n} עמודים"), (_, 1) => "1 page".into(), (_, n) => format!("{n} pages") } }
pub fn files(n: usize, he: bool) -> String { match (he, n) { (true, 0) => "ריק".into(), (true, 1) => "קובץ אחד".into(), (true, n) => format!("{n} קבצים"), (_, 0) => "Empty".into(), (_, 1) => "1 file".into(), (_, n) => format!("{n} files") } }
/// About how heavy sound or film gets, in bytes. `quality`: 20 to 100. `now`: how heavy it is now.
pub fn weigh(form: Form, now: u64, seconds: f64, quality: u8) -> u64 { (rate(form, now, seconds, quality) as f64 * seconds / 8.0) as u64 }
/// Bits for a second of it, picture and sound together. A film gets its part of what it has now, but no less than can be looked at.
pub fn rate(form: Form, now: u64, seconds: f64, quality: u8) -> u32 {
    let q = quality.clamp(20, 100) as u32;
    match form {
        // Only these are known to every player.
        Form::Mp3 => match q { ..35 => 96_000, 35..55 => 128_000, 55..75 => 192_000, 75..90 => 256_000, _ => 320_000 },
        Form::M4a => match q { ..40 => 96_000, 40..65 => 128_000, 65..85 => 160_000, _ => 192_000 },
        Form::Wav => 1_411_200,
        Form::Mp4 => (now as f64 * 8.0 / seconds.max(0.5) * q as f64 / 100.0).clamp(500_000.0, 40_000_000.0) as u32,
        _ => 0,
    }
}
/// The beginning of a text, as it was written: with a mark in front, without one, or in none of these ways.
pub fn words(b: &[u8]) -> Option<String> {
    let wide = |b: &[u8], big: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    if let Some(b) = b.strip_prefix(&[0xef, 0xbb, 0xbf]) { return Some(String::from_utf8_lossy(b).into_owned()) }
    if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) { return Some(wide(b, false)) }
    if let Some(b) = b.strip_prefix(&[0xfe, 0xff]) { return Some(wide(b, true)) }
    // It may be cut in the middle of a letter.
    match std::str::from_utf8(b) { Ok(s) => Some(s.into()), Err(e) if b.len() - e.valid_up_to() < 4 && e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned()), _ => None }
}
/// The names in a zip, from the list at its end, and how many files there are. `b`: the last part of the file, `from`: where that begins.
/// Names that are not in our letters come as they are written.
pub fn zipped(b: &[u8], from: u64, most: usize) -> Option<(Vec<Vec<u8>>, usize)> {
    let u16_ = |i: usize| b.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_ = |i: usize| b.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64);
    let end = (0..=b.len().checked_sub(22)?).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let many = u16_(end + 10)?;
    let mut i = u32_(end + 16)?.checked_sub(from)? as usize;
    let (mut all, mut files) = (vec![], 0);
    for _ in 0..many {
        if !b.get(i..)?.starts_with(b"PK\x01\x02") { break }
        let (n, x, c) = (u16_(i + 28)?, u16_(i + 30)?, u16_(i + 32)?);
        let name = b.get(i + 46..i + 46 + n)?;
        if !name.ends_with(b"/") { files += 1; if all.len() < most { all.push(name.to_vec()) } }
        i += 46 + n + x + c;
    }
    Some((all, files))
}
/// A new name beside the old one, that nothing has yet.
pub fn beside(path: &str, form: Form, there: impl Fn(&str) -> bool) -> String {
    let n = name(path);
    let base = path.strip_suffix(n).unwrap_or("");
    let stem = n.rsplit_once('.').filter(|s| !s.0.is_empty()).map_or(n, |s| s.0);
    free(&format!("{base}{stem}.{}", form.ending()), there)
}
/// The same name, or with a number when it is taken.
pub fn free(path: &str, there: impl Fn(&str) -> bool) -> String {
    if !there(path) { return path.into() }
    let e = ending(path);
    let stem = if e.is_empty() { path } else { &path[..path.len() - e.len() - 1] };
    let dot = &path[stem.len()..];
    (2..).map(|i| format!("{stem} ({i}){dot}")).find(|p| !there(p)).unwrap()
}
/// A page for each picture, as large as it is, in one file. They come as JPG: how wide, how high, and the bytes.
pub fn pdf(all: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut o = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    let mut put = |o: &mut Vec<u8>, head: String, data: Option<&[u8]>| { at.push(o.len()); o.extend(format!("{} 0 obj\n{head}\n", at.len()).bytes()); if let Some(d) = data { o.extend(b"stream\n"); o.extend(d); o.extend(b"\nendstream\n") } o.extend(b"endobj\n") };
    let n = all.len();
    put(&mut o, "<</Type/Catalog/Pages 2 0 R>>".into(), None);
    put(&mut o, format!("<</Type/Pages/Count {n}/Kids[{}]>>", (0..n).map(|i| format!("{} 0 R ", 3 + i * 3)).collect::<String>()), None);
    for (i, (w, h, b)) in all.iter().enumerate() {
        // The longer side is as long as that of a common sheet.
        let k = 842.0 / (*w).max(*h).max(1) as f32;
        let (pw, ph, me) = (*w as f32 * k, *h as f32 * k, 3 + i * 3);
        put(&mut o, format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Resources<</XObject<</P {} 0 R>>>>/Contents {} 0 R>>", me + 1, me + 2), None);
        put(&mut o, format!("<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>", b.len()), Some(b));
        let draw = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /P Do Q");
        put(&mut o, format!("<</Length {}>>", draw.len()), Some(draw.as_bytes()));
    }
    let end = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n{}trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{end}\n%%EOF\n", at.len() + 1, at.iter().map(|a| format!("{a:010} 00000 n \n")).collect::<String>(), at.len() + 1).bytes());
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_it_is() {
        let k = |p: &str| Kind::of(p, false);
        assert_eq!([k("C:\\a\\b.JPG"), k("x.pdf"), k("x.Md"), k("x.wav"), k("x.mov"), k("x.zip"), k("x.docx"), k(".txt"), Kind::of("C:\\a.jpg", true)], [Kind::Picture, Kind::Pdf, Kind::Text, Kind::Sound, Kind::Film, Kind::Zip, Kind::Other, Kind::Other, Kind::Folder]);
        assert_eq!((k("a.png").first("a.png"), k("a.jpeg").first("a.jpeg"), k("a.wav").first("a.wav"), k("a.mp4").first("a.mp4"), k("a.mkv").first("a.mkv"), k("a.txt").first("a.txt")), (Some(Form::Jpg), Some(Form::Png), Some(Form::Mp3), Some(Form::Mp3), Some(Form::Mp4), None));
        for f in [Form::Jpg, Form::Mp4, Form::Wav] { assert_eq!(Form::read(f.ending()), Some(f)) }
        assert_eq!((long(287.4), long(3729.0), long(-3.0)), ("4:47".into(), "1:02:09".into(), "0:00".into()));
        assert_eq!((pages(1, true), pages(6, true), files(14, false)), ("עמוד אחד".into(), "6 עמודים".into(), "14 files".into()));
        assert_eq!((weigh(Form::Mp3, 9, 60.0, 80), weigh(Form::Mp4, 80_000_000, 100.0, 50), weigh(Form::Mp4, 1000, 8.0, 50)), (1_920_000, 40_000_000, 500_000));
        let mut last = 0; for q in 20..=100 { let r = rate(Form::Mp4, 90_000_000, 60.0, q); assert!(r >= last); last = r }
    }
    #[test]
    fn texts_of_every_kind() {
        assert_eq!(words("\u{feff}שלום".as_bytes()).unwrap(), "שלום");
        assert_eq!(words(&[0xff, 0xfe, 0xe9, 0x05, 0x41, 0]).unwrap(), "שA");
        assert_eq!(words(&[0xfe, 0xff, 0x05, 0xe9]).unwrap(), "ש");
        assert_eq!(words(&"אבג".as_bytes()[..5]).unwrap(), "אב");
        // Letters of an old Windows.
        assert_eq!(words(&[0xf9, 0xec, 0xe5, 0xed, 0x20]), None);
    }
    #[test]
    fn names_in_a_zip() {
        let mut b = b"junk in front of it".to_vec();
        let from = b.len();
        for n in ["fonts/", "fonts/Heebo.ttf", "גופן.ttf", "c.txt"] { b.extend(b"PK\x01\x02"); b.extend([0; 24]); b.extend((n.len() as u16).to_le_bytes()); b.extend([3, 0, 1, 0]); b.extend([0; 12]); b.extend(n.bytes()); b.extend([7; 4]) }
        let end = b.len();
        b.extend(b"PK\x05\x06\0\0\0\0"); b.extend([4, 0, 4, 0]); b.extend(((end - from) as u32).to_le_bytes()); b.extend((from as u32 + 1000).to_le_bytes()); b.extend([2, 0]); b.extend(b"hi");
        let (all, n) = zipped(&b, 1000, 2).unwrap();
        assert_eq!((all, n), (vec![b"fonts/Heebo.ttf".to_vec(), "גופן.ttf".into()], 3));
        assert_eq!((zipped(&b[..end], 1000, 2), zipped(b"", 0, 1), zipped(&b, 5000, 2)), (None, None, None));
        for cut in 0..b.len() { let _ = zipped(&b[cut..], 1000 + cut as u64, 9); }
    }
    #[test]
    fn a_name_nothing_has() {
        let has = ["C:\\p\\a.png", "C:\\p\\a (2).png", "C:\\p\\no"];
        let there = |p: &str| has.contains(&p);
        assert_eq!(beside("C:\\p\\a.b.jpg", Form::Png, there), "C:\\p\\a.b.png");
        assert_eq!(beside("C:\\p\\a.jpg", Form::Png, there), "C:\\p\\a (3).png");
        assert_eq!((free("C:\\p\\no", there), free("C:\\p\\yes.x", there)), ("C:\\p\\no (2)".into(), "C:\\p\\yes.x".into()));
    }
    #[test]
    fn pictures_as_a_document() {
        let b = pdf(&[(400, 200, vec![1, 2, 3]), (10, 20, vec![9; 5])]);
        let t = String::from_utf8_lossy(&b);
        assert!(t.starts_with("%PDF-1.4") && t.ends_with("%%EOF\n") && t.contains("/Count 2/Kids[3 0 R 6 0 R ]") && t.contains("MediaBox[0 0 842.00 421.00]"));
        // Each part is where the list says.
        let x = b.windows(5).rposition(|w| w == b"xref\n" ).map(|i| if b[i - 5..i] == *b"start" { b[..i - 5].windows(5).rposition(|w| w == b"xref\n").unwrap() } else { i }).unwrap();
        for (i, l) in String::from_utf8_lossy(&b[x..]).lines().skip(3).take(8).enumerate() { let at: usize = l[..10].parse().unwrap(); assert!(b[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "{i} {l}") }
    }
}
