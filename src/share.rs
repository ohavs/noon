//! What a phone asks of the computer, and the one page it gets. Only who has the word in the link gets anything. No Windows calls here.
use crate::stash;
#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Page,
    /// One of the files: as a picture to look at or to keep, and which part of it: from, and up to and with.
    File { i: usize, see: bool, part: Option<(Option<u64>, Option<u64>)> },
    /// A file for the computer.
    Up { name: String, size: u64 },
    Nothing,
}
/// Whether it is the word, in the same time whatever is wrong with it.
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0 }
/// A word nobody guesses, of chance.
pub fn word(chance: &[u8]) -> String { chance.iter().map(|b| b"abcdefghijkmnpqrstuvwxyz23456789"[(b & 31) as usize] as char).collect() }
fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = |i: usize| b.get(i).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) { (b'%', Some(h), Some(l)) => { o.push((h * 16 + l) as u8); i += 3 } (c, ..) => { o.push(c); i += 1 } }
    }
    String::from_utf8_lossy(&o).into_owned()
}
/// A name from outside, as a name of a file and never as a way to another folder.
pub fn landed(name: &str, or: &str) -> String {
    let n = stash::name(name.trim()).chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect::<String>();
    // A name Windows keeps for itself becomes another one, and the file stays what it is.
    let e = stash::ending(&n);
    let n = match stash::safe(&n, or) { o if o == or && !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()) => format!("{or}.{e}"), o => o };
    let e = stash::ending(&n);
    if n.chars().count() <= 100 { return n }
    let stem: String = n.chars().take(96 - e.len()).collect();
    if e.is_empty() { stem } else { format!("{}.{e}", stem.trim_end()) }
}
pub fn ask(head: &str, key: &str) -> Ask {
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(how), Some(path)) = (first.next(), first.next()) else { return Ask::Nothing };
    let of = |name: &str| head.split("\r\n").skip(1).filter_map(|l| l.split_once(':')).find(|l| l.0.eq_ignore_ascii_case(name)).map(|l| l.1.trim());
    let (path, more) = path.split_once('?').unwrap_or((path, ""));
    let mut p = path.trim_start_matches('/').split('/');
    if !same(p.next().unwrap_or(""), key) { return Ask::Nothing }
    match (how, p.next().unwrap_or(""), p.next(), p.next()) {
        ("GET", "", None, _) => Ask::Page,
        ("GET", "f", Some(i), _) => {
            let part = of("range").and_then(|r| r.strip_prefix("bytes=")).filter(|r| !r.contains(',')).and_then(|r| r.split_once('-')).map(|(a, b)| (a.trim().parse().ok(), b.trim().parse().ok())).filter(|p| *p != (None, None));
            i.parse().map_or(Ask::Nothing, |i| Ask::File { i, see: more == "see", part })
        }
        ("POST", "up", None, _) => match (more.strip_prefix("n="), of("content-length").and_then(|n| n.parse().ok())) { (Some(n), Some(size)) => Ask::Up { name: plain(n), size }, _ => Ask::Nothing },
        _ => Ask::Nothing,
    }
}
/// Which bytes of a file of that size are meant: the first, and how many. None: there are none such.
pub fn part(p: (Option<u64>, Option<u64>), size: u64) -> Option<(u64, u64)> {
    match p { (Some(a), b) if a < size => { let b = b.unwrap_or(u64::MAX).min(size - 1); (b >= a).then(|| (a, b - a + 1)) } (None, Some(n)) if n > 0 && size > 0 => Some((size - n.min(size), n.min(size))), _ => None }
}
/// The kind of a file, in the words of the web.
pub fn mime(name: &str) -> &'static str {
    match stash::ending(name).as_str() {
        "jpg" | "jpeg" | "jfif" => "image/jpeg", "png" => "image/png", "gif" => "image/gif", "webp" => "image/webp", "heic" => "image/heic", "bmp" => "image/bmp",
        "pdf" => "application/pdf", "mp3" => "audio/mpeg", "m4a" => "audio/mp4", "wav" => "audio/wav", "mp4" | "m4v" => "video/mp4", "mov" => "video/quicktime", "webm" => "video/webm",
        "txt" | "log" => "text/plain; charset=utf-8", _ => "application/octet-stream",
    }
}
fn quote(s: &str) -> String { s.chars().map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&#39;".into(), c => c.to_string() }).collect() }
fn coded(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// How a file is called on its way: in every alphabet.
pub fn called(name: &str, see: bool) -> String { format!("{}; filename=\"{}\"; filename*=UTF-8''{}", if see { "inline" } else { "attachment" }, name.chars().map(|c| if c.is_ascii() && !c.is_control() && !"\"\\".contains(c) { c } else { '_' }).collect::<String>(), coded(name)) }
/// The page on the phone. For each file its name and size.
pub fn page(key: &str, files: &[(String, u64)], he: bool) -> String {
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let mut cards = String::new();
    for (i, (n, s)) in files.iter().enumerate() {
        let (e, pic) = (stash::ending(n), matches!(stash::ending(n).as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp" | "jfif" | "heic" | "bmp"));
        let (word, c) = stash::sheet(&e);
        let sign = if pic { format!("<a href=\"/{key}/f/{i}?see\"><img src=\"/{key}/f/{i}?see\" alt=\"\"></a>") } else { format!("<i style=\"background:#{c:06x}\">{}</i>", quote(&word)) };
        cards += &format!("<li>{sign}<div><b dir=auto>{}</b><small dir=ltr>{}</small></div><a class=k href=\"/{key}/f/{i}\" download>{}</a></li>", quote(n), stash::size(*s), t("שמירה", "Save"));
    }
    let pics = files.iter().any(|f| mime(&f.0).starts_with("image/"));
    include_str!("../assets/phone.html")
        .replace("{dir}", t("rtl", "ltr")).replace("{lang}", t("he", "en")).replace("{key}", key)
        .replace("{to}", t("אל המחשב", "To the computer")).replace("{pick}", t("בחירת קבצים", "Choose files")).replace("{hint}", t("הם יופיעו במדף של Noon.", "They will be on the shelf of Noon."))
        .replace("{done}", t("הגיע", "There")).replace("{fail}", t("לא עבר. לנסות שוב?", "It did not get through. Again?")).replace("{over}", t("הקישור נסגר. אפשר לפתוח חדש ב-Noon.", "The link has ended. Open a new one in Noon."))
        // The names of files come last: nothing in them means anything.
        .replace("{from}", &if files.is_empty() { String::new() } else { format!("<h2>{}</h2><ul>{cards}</ul>{}", t("מהמחשב", "From the computer"), if pics { format!("<p>{}</p>", t("כדי לשמור תמונה בגלריה: נוגעים בה, ואז לחיצה ארוכה.", "To keep a picture with your photos, touch it, then press and hold.")) } else { String::new() }) })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_with_the_word() {
        let a = |s: &str| ask(s, "k3v9");
        assert_eq!((a("GET /k3v9 HTTP/1.1\r\nHost: x\r\n"), a("GET /k3v9/ HTTP/1.1")), (Ask::Page, Ask::Page));
        for s in ["", "GET", "GET / HTTP/1.1", "GET /k3v8 HTTP/1.1", "GET /k3v9x HTTP/1.1", "GET /K3V9 HTTP/1.1", "PUT /k3v9 HTTP/1.1", "GET /k3v9/f/x HTTP/1.1", "GET /k3v9/../a HTTP/1.1", "POST /k3v9/up?n=a HTTP/1.1", "GET //k3v9/x/f/0"] { assert_eq!(a(s), Ask::Nothing, "{s}") }
        assert_eq!(a("GET /k3v9/f/2?see HTTP/1.1\r\nRANGE: bytes=5-"), Ask::File { i: 2, see: true, part: Some((Some(5), None)) });
        assert_eq!(a("GET /k3v9/f/0 HTTP/1.1\r\nRange: bytes=0-1,5-6"), Ask::File { i: 0, see: false, part: None });
        assert_eq!(a("POST /k3v9/up?n=%D7%A9%20a%2 HTTP/1.1\r\ncontent-length: 12\r\n"), Ask::Up { name: "ש a%2".into(), size: 12 });
        assert_eq!(word(&[0, 31, 32, 255]), "a9a9");
    }
    #[test]
    fn parts_of_a_file() {
        assert_eq!([part((Some(0), Some(1)), 10), part((Some(4), None), 10), part((None, Some(3)), 10), part((None, Some(30)), 10), part((Some(8), Some(99)), 10)], [Some((0, 2)), Some((4, 6)), Some((7, 3)), Some((0, 10)), Some((8, 2))]);
        assert_eq!([part((Some(10), None), 10), part((Some(5), Some(4)), 10), part((None, Some(0)), 10), part((Some(0), None), 0)], [None; 4]);
    }
    #[test]
    fn a_name_is_no_way_out() {
        for n in ["..\\..\\Startup\\a.exe", "../../a.exe", "/etc/a.exe", "C:\\Windows\\a.exe"] { assert_eq!(landed(n, "x"), "a.exe") }
        assert_eq!([landed("..", "x"), landed("con", "x"), landed("a:b", "x"), landed("gpj\u{202e}.exe", "x"), landed("  תמונה 1.HEIC ", "x"), landed("a\0b", "x"), landed("con.txt", "x")], ["x", "x", "a_b", "gpj.exe", "תמונה 1.HEIC", "a_b", "x.txt"]);
        let l = landed(&format!("{}.jpeg", "א".repeat(300)), "x");
        assert!(l.chars().count() <= 100 && l.ends_with("א.jpeg"));
    }
    #[test]
    fn the_page() {
        let p = page("k3v9", &[("<b>&\"חוזה\".pdf".into(), 1 << 20), ("a.jpg".into(), 5)], true);
        assert!(p.contains("&lt;b&gt;&amp;&quot;חוזה&quot;.pdf") && !p.contains("<b>&\"") && p.contains("dir=\"rtl\"") && p.contains("/k3v9/f/1?see"));
        for w in ["dir", "lang", "key", "from", "to", "pick", "hint", "done", "fail", "over"] { assert!(!p.contains(&format!("{{{w}}}")), "{w}") }
        assert!(!page("k", &[], false).contains("From the computer"));
        assert_eq!(called("שלום \"a\".txt", false), "attachment; filename=\"____ _a_.txt\"; filename*=UTF-8''%D7%A9%D7%9C%D7%95%D7%9D%20%22a%22.txt");
        assert_eq!((mime("a.MOV"), mime("a.html"), mime("a")), ("video/quicktime", "application/octet-stream", "application/octet-stream"));
    }
}
