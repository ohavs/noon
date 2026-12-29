//! What was copied lately: what kind each is, in which order they stand, and how they are written down. No Windows calls here.

/// As many are kept, not counting those that were pinned.
pub const MANY: usize = 30;
/// And as many pinned ones.
const PINS: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Text, Link, Colour, Picture, Files }

/// One of them. For a picture the words are its fingerprint, for files their paths, one a line.
#[derive(Clone, PartialEq, Debug)]
pub struct Copy { pub id: u64, pub at: i64, pub pin: bool, pub kind: Kind, pub text: String, pub size: (u32, u32) }

/// Pinned ones first, and the last one first in each part.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Copies { pub all: Vec<Copy>, next: u64 }
impl Copies {
    fn pins(&self) -> usize { self.all.iter().take_while(|c| c.pin).count() }
    /// Adds one in its place. One that is there already moves there. Returns its number, and those that had to go.
    pub fn add(&mut self, kind: Kind, text: String, size: (u32, u32), at: i64) -> (u64, Vec<u64>) {
        if let Some(i) = self.all.iter().position(|c| c.kind == kind && c.text == text) {
            let mut c = self.all.remove(i);
            c.at = at;
            let id = c.id;
            let to = if c.pin { i } else { self.pins() };
            self.all.insert(to, c);
            return (id, vec![]);
        }
        self.next += 1;
        let (id, p) = (self.next, self.pins());
        self.all.insert(p, Copy { id, at, pin: false, kind, text, size });
        (id, self.all.drain((p + MANY).min(self.all.len())..).map(|c| c.id).collect())
    }
    /// Pins one, or lets it go back to where its time puts it. Returns those that had to go, and whether anything changed.
    pub fn pin(&mut self, id: u64) -> (Vec<u64>, bool) {
        let Some(i) = self.all.iter().position(|c| c.id == id) else { return (vec![], false) };
        if !self.all[i].pin && self.pins() >= PINS { return (vec![], false) }
        let mut c = self.all.remove(i);
        c.pin = !c.pin;
        let p = self.pins();
        let to = if c.pin { 0 } else { p + self.all[p..].iter().position(|o| o.at <= c.at).unwrap_or(self.all.len() - p) };
        self.all.insert(to, c);
        let p = self.pins();
        (self.all.drain((p + MANY).min(self.all.len())..).map(|c| c.id).collect(), true)
    }
    /// All but the pinned ones go.
    pub fn clear(&mut self) { self.all.retain(|c| c.pin) }
    /// Which ones to show: of one kind (0: all, then words, links, colours, pictures), and with these words in them.
    pub fn shown<'a>(all: impl Iterator<Item = &'a Copy>, kind: u8, find: &str) -> Vec<usize> {
        let find = find.trim().to_lowercase();
        all.enumerate().filter(|(_, c)| {
            (match kind { 0 => true, 1 => c.kind == Kind::Text, 2 => c.kind == Kind::Link, 3 => c.kind == Kind::Colour, _ => c.kind == Kind::Picture })
                && (find.is_empty() || match c.kind { Kind::Picture => false, Kind::Files => c.text.lines().any(|l| crate::stash::name(l).to_lowercase().contains(&find)), _ => c.text.to_lowercase().contains(&find) })
        }).map(|c| c.0).collect()
    }
    pub fn write(&self) -> Vec<u8> {
        let mut o = b"noon1".to_vec();
        o.extend(self.next.to_le_bytes());
        for c in &self.all {
            o.extend(c.id.to_le_bytes());
            o.extend(c.at.to_le_bytes());
            o.extend([c.pin as u8, c.kind as u8]);
            for v in [c.size.0, c.size.1, c.text.len() as u32] { o.extend(v.to_le_bytes()) }
            o.extend(c.text.as_bytes());
        }
        o
    }
    /// None: this was not written by us, or it is damaged.
    pub fn read(b: &[u8]) -> Option<Self> {
        let mut b = b.strip_prefix(b"noon1")?;
        fn take<const N: usize>(b: &mut &[u8]) -> Option<[u8; N]> { let (a, r) = b.split_first_chunk()?; *b = r; Some(*a) }
        let mut s = Self { all: vec![], next: u64::from_le_bytes(take(&mut b)?) };
        while !b.is_empty() {
            let (id, at, [pin, kind]) = (u64::from_le_bytes(take(&mut b)?), i64::from_le_bytes(take(&mut b)?), take(&mut b)?);
            let [w, h, n] = [take(&mut b)?, take(&mut b)?, take(&mut b)?].map(u32::from_le_bytes);
            let (t, r) = b.split_at_checked(n as usize)?;
            b = r;
            let kind = [Kind::Text, Kind::Link, Kind::Colour, Kind::Picture, Kind::Files].into_iter().nth(kind as usize)?;
            s.all.push(Copy { id, at, pin: pin != 0, kind, text: String::from_utf8(t.to_vec()).ok()?, size: (w, h) });
        }
        Some(s)
    }
}

/// The number of the picture that was copied last.
pub fn newest<'a>(all: impl Iterator<Item = &'a Copy>) -> Option<u64> { all.filter(|c| c.kind == Kind::Picture).reduce(|a, b| if b.at > a.at { b } else { a }).map(|c| c.id) }

/// What words are: a colour, a link, or just words.
pub fn kind(s: &str) -> Kind { if colour(s).is_some() { Kind::Colour } else if link(s) { Kind::Link } else { Kind::Text } }
fn link(s: &str) -> bool {
    let s = s.trim();
    if s.len() > 4000 || s.contains(|c: char| c.is_whitespace()) { return false }
    let l = s.to_lowercase();
    if let Some(r) = ["https://", "http://", "ftp://"].iter().find_map(|p| l.strip_prefix(p)) { return r.len() > 2 }
    if l.starts_with("mailto:") || l.starts_with("www.") && l.len() > 6 { return true }
    // example.com/plan, but not a name of a file or a number.
    let host = l.split(['/', '?', '#']).next().unwrap_or("");
    let end = host.rsplit('.').next().unwrap_or("");
    host.contains('.') && !host.contains('@') && l.len() > host.len() && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) && end.len() > 1 && end.chars().all(|c| c.is_ascii_alphabetic())
}
/// #abc, #aabbcc, #aabbccdd, rgb(1, 2, 3). What shines through is left out.
pub fn colour(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
        return match h.len() { 6 => u32::from_str_radix(h, 16).ok(), 8 => u32::from_str_radix(&h[..6], 16).ok(), 3 => h.chars().try_fold(0, |a, c| Some(a << 8 | c.to_digit(16)? * 17)), _ => None };
    }
    let l = s.to_ascii_lowercase();
    let l = l.strip_prefix("rgba(").or_else(|| l.strip_prefix("rgb("))?.strip_suffix(')')?;
    let v: Vec<&str> = l.split([',', ' ', '/']).map(str::trim).filter(|p| !p.is_empty()).collect();
    if !(3..=4).contains(&v.len()) { return None }
    v[..3].iter().try_fold(0u32, |a, p| Some(a << 8 | p.parse::<u8>().ok()? as u32))
}
/// Whether white words can be read on it.
pub fn dark(c: u32) -> bool { (c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114 < 150_000 }
/// How long ago that was, in words. Seconds.
pub fn ago(s: i64, he: bool) -> String {
    let (m, h, d) = (s / 60, s / 3600, s / 86400);
    if he { return match (m, h, d) { (..1, ..) => "עכשיו".into(), (1, ..) => "לפני דקה".into(), (_, 0, _) => format!("לפני {m} דקות"), (_, 1, _) => "לפני שעה".into(), (_, 2, _) => "לפני שעתיים".into(), (.., 0) => format!("לפני {h} שעות"), (.., 1) => "אתמול".into(), (.., 2) => "לפני יומיים".into(), (.., ..30) => format!("לפני {d} ימים"), (.., ..60) => "לפני חודש".into(), _ => format!("לפני {} חודשים", d / 30) } }
    match (m, h, d) { (..1, ..) => "now".into(), (_, 0, _) => format!("{m} min ago"), (.., 0) => format!("{h} h ago"), (.., 1) => "yesterday".into(), (.., ..30) => format!("{d} days ago"), (.., ..60) => "a month ago".into(), _ => format!("{} months ago", d / 30) }
}
/// How files are called on a card: the first, and how many more.
pub fn files(text: &str) -> (String, usize) { let mut l = text.lines(); (l.next().map(crate::stash::name).unwrap_or("").into(), l.count()) }
/// The words as they are shown: the beginning, without empty lines and wide gaps.
pub fn brief(text: &str) -> String { let mut o = String::new(); for w in text.split_whitespace() { if !o.is_empty() { o.push(' ') } o += w; if o.chars().count() > 160 { break } } o.chars().take(160).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    fn put(c: &mut Copies, n: usize) { for i in 0..n { c.add(Kind::Text, format!("t{i}"), (0, 0), i as i64); } }
    #[test]
    fn knows_the_newest_picture() {
        let mut c = Copies::default();
        put(&mut c, 3);
        assert_eq!(newest(c.all.iter()), None);
        let (a, _) = c.add(Kind::Picture, "a".into(), (9, 9), 10);
        let (b, _) = c.add(Kind::Picture, "b".into(), (9, 9), 20);
        c.add(Kind::Text, "later".into(), (0, 0), 30);
        assert_eq!(newest(c.all.iter()), Some(b));
        c.pin(a);
        assert_eq!(newest(c.all.iter()), Some(b), "one that was pinned stands first and is still older");
        c.add(Kind::Picture, "a".into(), (9, 9), 40);
        assert_eq!(newest(c.all.iter()), Some(a), "copied once more");
        let (d, _) = c.add(Kind::Picture, "d".into(), (9, 9), 50);
        let (e, _) = c.add(Kind::Picture, "e".into(), (9, 9), 50);
        assert!(d != e && newest(c.all.iter()) == Some(e), "in the same second the one in front came later");
    }
    #[test]
    fn keeps_thirty_and_every_pinned_one() {
        let mut c = Copies::default();
        put(&mut c, 3);
        assert!(c.pin(1).1);
        assert_eq!(c.all.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["t0", "t2", "t1"]);
        for i in 3..60 { c.add(Kind::Text, format!("t{i}"), (0, 0), i); }
        assert_eq!((c.all.len(), c.all[0].text.as_str(), c.all[1].text.as_str(), c.all[30].text.as_str()), (31, "t0", "t59", "t30"));
        // Let go again, it is far too old to stay.
        assert_eq!(c.pin(1).0, [1]);
        assert_eq!(c.all.len(), 30);
        c.pin(60);
        c.clear();
        assert_eq!(c.all.len(), 1);
    }
    #[test]
    fn the_same_again_only_moves() {
        let mut c = Copies::default();
        put(&mut c, 3);
        assert_eq!(c.add(Kind::Text, "t0".into(), (0, 0), 9), (1, vec![]));
        assert_eq!((c.all.len(), c.all[0].at, c.all[0].id), (3, 9, 1));
        c.pin(2);
        c.add(Kind::Text, "t1".into(), (0, 0), 10);
        assert_eq!((c.all[0].id, c.all[0].pin, c.all.len()), (2, true, 3));
    }
    #[test]
    fn written_and_read_again() {
        let mut c = Copies::default();
        c.add(Kind::Picture, "f00d".into(), (1920, 1080), 5);
        c.add(Kind::Text, "שלום\nעולם 🎈".into(), (0, 0), 6);
        c.pin(1);
        let b = c.write();
        assert_eq!(Copies::read(&b).unwrap(), c);
        for n in 1..b.len() { let _ = Copies::read(&b[..n]); }
        assert_eq!((Copies::read(&b[..b.len() - 1]), Copies::read(b"else")), (None, None));
    }
    #[test]
    fn knows_links_and_colours() {
        for s in ["https://example.com", "example.com/plan", " www.example.org ", "mailto:a@b.co", "EXAMPLE.co.il/x?y#z"] { assert_eq!(kind(s), Kind::Link, "{s}") }
        for s in ["#FF9A62", "#fff", "rgb(12, 34, 56)", "rgba(12 34 56 / 0.5)", "#11223344"] { assert_eq!(kind(s), Kind::Colour, "{s}") }
        for s in ["שלום", "a b https://example.com", "report.pdf", "10.5/2", "#hello", "#12345", "rgb(300,1,2)", "https://", "a@b.com", "1/2.5", ""] { assert_eq!(kind(s), Kind::Text, "{s}") }
        assert_eq!((colour("#f80"), colour("rgb(255,136,0)"), colour("#ff880080")), (Some(0xff8800), Some(0xff8800), Some(0xff8800)));
        assert!(dark(0x1d2a36) && !dark(0xff9a62) && !dark(0xffffff));
    }
    #[test]
    fn finds_by_kind_and_words() {
        let mut c = Copies::default();
        for (k, t) in [(Kind::Files, "C:\\Secret\\תקציב.xlsx"), (Kind::Picture, "abc"), (Kind::Text, "Hello there"), (Kind::Link, "example.com/hello"), (Kind::Colour, "#abcabc")] { c.add(k, t.into(), (0, 0), 0); }
        let f = |k, s| Copies::shown(c.all.iter(), k, s);
        assert_eq!((f(0, ""), f(0, " HELLO"), f(1, "hello"), f(4, ""), f(0, "abc"), f(0, "תקציב"), f(0, "secret")), (vec![0, 1, 2, 3, 4], vec![1, 2], vec![2], vec![3], vec![0], vec![4], vec![]));
    }
    #[test]
    fn says_how_long_ago() {
        assert_eq!([0, 70, 250, 3700, 7300, 20_000, 90_000, 180_000, 400_000, 3_000_000, 9_000_000].map(|s| ago(s, true)), ["עכשיו", "לפני דקה", "לפני 4 דקות", "לפני שעה", "לפני שעתיים", "לפני 5 שעות", "אתמול", "לפני יומיים", "לפני 4 ימים", "לפני חודש", "לפני 3 חודשים"]);
        assert_eq!([-5, 70, 7300].map(|s| ago(s, false)), ["now", "1 min ago", "2 h ago"]);
        assert_eq!((files("C:\\a\\b.txt\nC:\\c"), brief("  a\n\n b\t c ")), (("b.txt".into(), 1), "a b c".into()));
    }
}
