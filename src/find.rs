//! What was typed into the search: a sum, a measure in another unit, something Noon itself does, and how well a name fits. No Windows here.

/// A sum of numbers with + - * / ( ) and %. Nothing for a number alone, or for anything else.
pub fn sum(q: &str) -> Option<f64> {
    let s: Vec<char> = q.chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' | 'x' | 'X' => '*', '÷' | ':' => '/', '−' | '–' => '-', c => c }).collect();
    let s: Vec<char> = s.iter().enumerate().filter(|(i, c)| **c != ',' || !(*i > 0 && s[i - 1].is_ascii_digit() && s.len() > i + 3 && s[i + 1..i + 4].iter().all(char::is_ascii_digit))).map(|c| *c.1).collect();
    if s.len() > 200 || !s.iter().all(|c| c.is_ascii_digit() || ".+-*/()%^".contains(*c)) { return None }
    let mut r = Reader { s: &s, i: 0, deep: 0, did: 0 };
    let v = r.add()?;
    (r.i == s.len() && r.did > 0 && v.is_finite()).then_some(v)
}
struct Reader<'a> { s: &'a [char], i: usize, deep: u8, did: u32 }
impl Reader<'_> {
    fn now(&self) -> char { self.s.get(self.i).copied().unwrap_or(' ') }
    fn add(&mut self) -> Option<f64> {
        let mut v = self.mul()?;
        while let c @ ('+' | '-') = self.now() {
            (self.i, self.did) = (self.i + 1, self.did + 1);
            // "200 + 10%" means ten percent of the two hundred.
            let from = self.i;
            let w = self.mul()?;
            let part = self.s[from..self.i].last() == Some(&'%') && self.s[from..self.i - 1].iter().all(|c| c.is_ascii_digit() || *c == '.');
            let w = if part { v * w } else { w };
            v = if c == '+' { v + w } else { v - w };
        }
        Some(v)
    }
    fn mul(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let c @ ('*' | '/') = self.now() { (self.i, self.did) = (self.i + 1, self.did + 1); let w = self.power()?; v = if c == '*' { v * w } else { v / w } }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let v = self.atom()?;
        if self.now() != '^' { return Some(v) }
        (self.i, self.did, self.deep) = (self.i + 1, self.did + 1, self.deep + 1);
        if self.deep > 40 { return None }
        let w = self.power()?;
        self.deep -= 1;
        Some(v.powf(w))
    }
    fn atom(&mut self) -> Option<f64> {
        self.deep += 1;
        if self.deep > 40 { return None }
        let v = match self.now() {
            '-' => { self.i += 1; -self.atom()? }
            '+' => { self.i += 1; self.atom()? }
            '(' => { self.i += 1; let v = self.add()?; if self.now() != ')' { return None } self.i += 1; v }
            _ => { let from = self.i; while self.now().is_ascii_digit() || self.now() == '.' { self.i += 1 } self.s[from..self.i].iter().collect::<String>().parse().ok()? }
        };
        self.deep -= 1;
        Some(if self.now() == '%' { self.i += 1; self.did += 1; v / 100.0 } else { v })
    }
}
/// As people write it: thousands apart, at most four digits after the point.
pub fn number(v: f64) -> String {
    if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-4) { return format!("{v:.4e}") }
    let s = format!("{:.4}", v.abs());
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let part = part.trim_end_matches('0');
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() { if i > 0 && (whole.len() - i).is_multiple_of(3) { out.push(',') } out.push(c) }
    if !part.is_empty() { out.push('.'); out += part }
    if v < 0.0 && out != "0" { out.insert(0, '-') }
    out
}

/// A unit: which kind it is, how many of the base it holds, what people call it, its short name in both languages, and the one it is usually turned into.
struct Unit { kind: u8, base: f64, names: &'static [&'static str], he: &'static str, en: &'static str, to: usize }
const fn u(kind: u8, base: f64, names: &'static [&'static str], he: &'static str, en: &'static str, to: usize) -> Unit { Unit { kind, base, names, he, en, to } }
const UNITS: [Unit; 27] = [
    u(0, 1000.0, &["קמ", "קילומטר", "קילומטרים", "km", "kilometer", "kilometers", "kilometre", "kilometres"], "ק״מ", "km", 1),
    u(0, 1609.344, &["מייל", "מיילים", "mile", "miles", "mi"], "מייל", "miles", 0),
    u(0, 1.0, &["מטר", "מטרים", "m", "meter", "meters", "metre", "metres"], "מטר", "m", 4),
    u(0, 0.01, &["סמ", "סנטימטר", "סנטימטרים", "cm", "centimeter", "centimeters"], "ס״מ", "cm", 5),
    u(0, 0.3048, &["רגל", "רגליים", "ft", "foot", "feet"], "רגל", "ft", 2),
    u(0, 0.0254, &["אינץ", "אינטש", "אינצים", "in", "inch", "inches"], "אינץ׳", "in", 3),
    u(0, 0.001, &["ממ", "מילימטר", "מילימטרים", "mm", "millimeter", "millimeters"], "מ״מ", "mm", 5),
    u(0, 0.9144, &["יארד", "יארדים", "yd", "yard", "yards"], "יארד", "yd", 2),
    u(1, 1000.0, &["קג", "קילו", "קילוגרם", "kg", "kilo", "kilos", "kilogram", "kilograms"], "ק״ג", "kg", 9),
    u(1, 453.59237, &["פאונד", "ליברה", "ליברות", "lb", "lbs", "pound", "pounds"], "פאונד", "lb", 8),
    u(1, 28.349523125, &["אונקיה", "אונקיות", "oz", "ounce", "ounces"], "אונקיות", "oz", 11),
    u(1, 1.0, &["גרם", "גר", "g", "gram", "grams"], "גרם", "g", 10),
    u(2, 1.0, &["צלזיוס", "מעלות", "c", "celsius"], "°C", "°C", 13),
    u(2, 1.0, &["פרנהייט", "f", "fahrenheit"], "°F", "°F", 12),
    u(3, 1.0, &["ליטר", "ליטרים", "l", "liter", "liters", "litre", "litres"], "ליטר", "L", 15),
    u(3, 3.785411784, &["גלון", "גלונים", "gallon", "gallons", "gal"], "גלון", "gal", 14),
    u(3, 0.001, &["מל", "מיליליטר", "ml", "milliliter", "milliliters"], "מ״ל", "ml", 17),
    u(3, 0.24, &["כוס", "כוסות", "cup", "cups"], "כוסות", "cups", 16),
    u(4, 1.0, &["mb", "מגה", "מגהבייט"], "MB", "MB", 19),
    u(4, 1024.0, &["gb", "גיגה", "גיגהבייט"], "GB", "GB", 18),
    u(4, 1048576.0, &["tb", "טרה", "טרהבייט"], "TB", "TB", 19),
    u(5, 1.0, &["קמש", "kmh", "kph"], "קמ״ש", "km/h", 22),
    u(5, 1.609344, &["mph"], "מייל לשעה", "mph", 21),
    u(6, 1.0, &["דקות", "דקה", "min", "minute", "minutes"], "דקות", "min", 24),
    u(6, 60.0, &["שעות", "שעה", "h", "hour", "hours"], "שעות", "hours", 23),
    u(7, 1.0, &["ממר", "מטררבוע", "sqm", "m2"], "מ״ר", "m²", 26),
    u(7, 1000.0, &["דונם", "דונמים", "dunam", "dunams"], "דונם", "dunams", 25),
];
fn plain(w: &str) -> String { w.chars().filter(|c| !"״׳\"'°./".contains(*c)).flat_map(char::to_lowercase).collect() }
fn unit(w: &str) -> Option<usize> { let w = plain(w); let find = |w: &str| UNITS.iter().position(|u| u.names.contains(&w)); find(&w).or_else(|| ["ב", "ל"].iter().find_map(|p| find(w.strip_prefix(p)?))) }
/// "5 miles", "5 miles in km", "30 ק״ג בפאונד": the number in the other unit, and the name of that.
pub fn turn(q: &str, he: bool) -> Option<(f64, &'static str)> {
    let q = q.trim();
    let end = q.find(|c: char| !c.is_ascii_digit() && !".,-".contains(c))?;
    let v: f64 = q[..end].replace(',', "").parse().ok()?;
    // "in" is a unit right after the number and a small word anywhere else.
    let words: Vec<&str> = q[end..].split_whitespace().enumerate().filter(|(i, w)| *i == 0 || !matches!(*w, "in" | "to" | "=" | "זה" | "->")).map(|w| w.1).collect();
    let from = unit(words.first()?)?;
    let to = match words[1..] { [] => UNITS[from].to, [w] => unit(w)?, _ => return None };
    let (a, b) = (&UNITS[from], &UNITS[to]);
    if a.kind != b.kind || from == to { return None }
    let out = if a.kind == 2 { if from == 12 { v * 1.8 + 32.0 } else { (v - 32.0) / 1.8 } } else { v * a.base / b.base };
    Some((out, if he { b.he } else { b.en }))
}
/// "timer 10", "טיימר 10": minutes, five when none are given.
pub fn timer(q: &str) -> Option<u32> {
    let mut w = q.split_whitespace();
    if !matches!(w.next()?.to_lowercase().as_str(), "timer" | "טיימר") { return None }
    let n = match w.next() { None => 5, Some(n) => n.parse().ok().filter(|n| (1..=600).contains(n))? };
    match w.next() { None => Some(n), Some(m) if w.next().is_none() && matches!(plain(m).as_str(), "דקות" | "דקה" | "דק" | "m" | "min" | "mins" | "minute" | "minutes") => Some(n), _ => None }
}

/// The same keys on the other keyboard: what comes out when the language was the wrong one.
pub fn keys(q: &str) -> String {
    const EN: &str = "qwertyuiopasdfghjkl;'zxcvbnm,./";
    const HE: &str = "/'קראטוןםפשדגכעיחלךף,זסבהנמצתץ.";
    let he = q.chars().any(|c| ('א'..='ת').contains(&c));
    let (from, to) = if he { (HE, EN) } else { (EN, HE) };
    q.chars().flat_map(char::to_lowercase).map(|c| from.chars().position(|f| f == c).and_then(|i| to.chars().nth(i)).unwrap_or(c)).collect()
}
/// Only the sounds that stay the same between Hebrew and Latin letters, so that "ספוטיפיי" finds Spotify.
fn bones(s: &str) -> String {
    let c: Vec<char> = s.chars().flat_map(char::to_lowercase).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let next = c.get(i + 1).copied().unwrap_or(' ');
        let (sound, long) = match (c[i], next) {
            ('p', 'h') => ("p", 2), ('s', 'h') => ("s", 2), ('c', 'h') => ("k", 2), ('t', 'h') => ("t", 2), ('c', 'k') => ("k", 2), ('t', 'z') => ("s", 2),
            ('c', 'e' | 'i' | 'y') => ("s", 1), ('x', _) => ("ks", 1),
            ('p' | 'f' | 'פ' | 'ף', _) => ("p", 1), ('t' | 'ט' | 'ת', _) => ("t", 1), ('s' | 'z' | 'ס' | 'ש' | 'צ' | 'ץ' | 'ז', _) => ("s", 1),
            ('c' | 'k' | 'q' | 'ק' | 'כ' | 'ך' | 'ח', _) => ("k", 1), ('b' | 'ב', _) => ("b", 1), ('g' | 'ג', _) => ("g", 1), ('d' | 'ד', _) => ("d", 1),
            ('l' | 'ל', _) => ("l", 1), ('m' | 'מ' | 'ם', _) => ("m", 1), ('n' | 'נ' | 'ן', _) => ("n", 1), ('r' | 'ר', _) => ("r", 1), _ => ("", 1),
        };
        for s in sound.chars() { if !out.ends_with(s) { out.push(s) } }
        i += long;
    }
    out
}
/// How well a name fits what was typed, 0 is best. `more`: other words it is known by.
pub fn fit(q: &str, name: &str, more: &str) -> Option<u8> {
    let q = q.trim().to_lowercase();
    if q.is_empty() { return None }
    let (n, m) = (name.to_lowercase(), more.to_lowercase());
    let starts = |s: &str, q: &str| s.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q));
    let straight = |q: &str| -> Option<u8> {
        if n.starts_with(q) { return Some(if n.len() == q.len() { 0 } else { 1 }) }
        // Every word that was typed begins one of its words.
        if q.split_whitespace().all(|w| starts(&n, w)) { return Some(2) }
        if q.split_whitespace().all(|w| starts(&n, w) || starts(&m, w)) { return Some(3) }
        (q.chars().count() > 2 && n.contains(q)).then_some(4)
    };
    if let Some(v) = straight(&q) { return Some(v) }
    // First letters: "vs" for Visual Studio.
    let first: String = n.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
    if q.chars().count() > 1 && first.starts_with(&q) { return Some(4) }
    if q.chars().count() > 1 && let Some(v) = straight(keys(&q).trim()) { return Some(v + 3) }
    let is = |s: &str, he: bool| s.chars().any(|c| if he { ('א'..='ת').contains(&c) } else { c.is_ascii_alphabetic() });
    if is(&q, true) && is(&n, false) {
        let b = bones(&q);
        if b.len() > 1 && n.split_whitespace().map(bones).chain([bones(&n)]).any(|w| w.starts_with(&b)) { return Some(6) }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums() {
        for (q, v) in [("18*24", 432.0), ("2+3*4", 14.0), ("(2+3)*4", 20.0), ("10/4", 2.5), ("-3+5", 2.0), ("50%*200", 100.0), ("200+10%", 220.0), ("200 - 10%", 180.0), ("2^3^2", 512.0), ("1,250 + 1", 1251.0), ("7 x 8", 56.0), ("12 ÷ 4", 3.0), ("17%", 0.17)] { assert!((sum(q).unwrap_or(f64::NAN) - v).abs() < 1e-9, "{q}: {:?}", sum(q)) }
        for q in ["", "5", "-5", "1/0", "2+", "(2+3", "spotify", "2 miles", "1..2+3", "+", ")", "3()"] { assert_eq!(sum(q), None, "{q}") }
        assert_eq!(sum(&"(".repeat(150)), None);
        assert_eq!(sum(&format!("{}1", "2^".repeat(90))), None);
    }
    #[test]
    fn numbers() { for (v, s) in [(432.0, "432"), (1234567.891, "1,234,567.891"), (0.5, "0.5"), (-1200.0, "-1,200"), (1.0 / 3.0, "0.3333"), (0.0, "0"), (-0.00001, "-1.0000e-5"), (999.0, "999")] { assert_eq!(number(v), s) } }
    #[test]
    fn measures() {
        let t = |q| turn(q, true).map(|(v, n)| format!("{} {n}", number(v)));
        assert_eq!(t("5 מייל בק״מ").unwrap(), "8.0467 ק״מ");
        assert_eq!(t("5 מייל").unwrap(), "8.0467 ק״מ");
        assert_eq!(t("30 ק\"ג בפאונד").unwrap(), "66.1387 פאונד");
        assert_eq!(t("100 f").unwrap(), "37.7778 °C");
        assert_eq!(t("20 מעלות").unwrap(), "68 °F");
        assert_eq!(turn("6 in to cm", false).map(|t| (number(t.0), t.1)), Some(("15.24".into(), "cm")));
        assert_eq!(turn("6in", false).map(|t| t.1), Some("cm"));
        assert_eq!(turn("2 gb in mb", false).map(|t| number(t.0)), Some("2,048".into()));
        assert_eq!(t("90 דקות בשעות").unwrap(), "1.5 שעות");
        for q in ["5", "5 מייל בק״ג", "מייל", "5 שולחן", "5 km in km", "5 m 3 cm 2"] { assert_eq!(t(q), None, "{q}") }
    }
    #[test]
    fn every_unit_leads_to_another_of_its_kind() { for (i, u) in UNITS.iter().enumerate() { assert!(u.to != i && UNITS[u.to].kind == u.kind, "{}", u.en); for n in u.names { assert_eq!(unit(n), Some(i), "{n}") } } }
    #[test]
    fn timers() { for (q, m) in [("טיימר 10", Some(10)), ("timer", Some(5)), ("Timer 25 min", Some(25)), ("טיימר 3 דקות", Some(3)), ("timer 0", None), ("timer x", None), ("timer 10 blue", None), ("טימר 5", None)] { assert_eq!(timer(q), m, "{q}") } }
    #[test]
    fn names() {
        assert_eq!(fit("spotify", "Spotify", ""), Some(0));
        assert!(fit("spo", "Spotify", "") < fit("spo", "My Spotter", ""));
        assert_eq!(fit("studio", "Visual Studio Code", ""), Some(2));
        assert!(fit("vis code", "Visual Studio Code", "").is_some());
        assert!(fit("vsc", "Visual Studio Code", "").is_some());
        assert!(fit("בלוטות", "Bluetooth ומכשירים", "בלוטות אוזניות").is_some());
        // Typed with the other keyboard.
        assert_eq!(keys("spotify"), "דפםאןכט");
        assert_eq!(keys("דפםאןכט"), "spotify");
        assert!(fit("דפםא", "Spotify", "").is_some());
        // Hebrew words for foreign names.
        for (q, n) in [("ספוטיפיי", "Spotify"), ("כרום", "Google Chrome"), ("ווטסאפ", "WhatsApp"), ("פוטושופ", "Adobe Photoshop 2026"), ("אקסל", "Excel"), ("דיסקורד", "Discord"), ("סטים", "Steam"), ("פיירפוקס", "Firefox"), ("טלגרם", "Telegram Desktop"), ("נוטפד", "Notepad"), ("זום", "Zoom Workplace"), ("טימס", "Microsoft Teams")] { assert!(fit(q, n, "").is_some(), "{q} {n} {} {}", bones(q), bones(n)) }
        for (q, n) in [("כרום", "Spotify"), ("xyz", "Spotify"), ("ab", "Spotify"), ("", "Spotify"), ("דיסקורד", "Discover"), ("ז", "Zoom")] { assert_eq!(fit(q, n, ""), None, "{q} {n}") }
    }
}
