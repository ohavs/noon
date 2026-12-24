//! What was typed into the search: a sum, a measure in another unit, something Noon itself does, and how well a name fits. No Windows here.

/// A sum of numbers with + - * / ( ) and %. Nothing for a number alone, or for anything else.
pub fn sum(q: &str) -> Option<f64> {
    // "15% of 240" is a sum too.
    let of = q.split_once('%').and_then(|(a, b)| { let b = b.trim_start(); ["of ", "מתוך ", "מ-", "מ־", "מ "].iter().find_map(|w| b.strip_prefix(w)).map(|b| format!("({a}%)*({b})")) });
    let s: Vec<char> = of.as_deref().unwrap_or(q).chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' | 'x' | 'X' => '*', '÷' | ':' => '/', '−' | '–' => '-', c => c }).collect();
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
        // "wifi" for Wi-Fi, "7zip" for 7-Zip.
        if q.chars().count() > 2 && n.replace(['-', '.', ' ', '\''], "").starts_with(&q.replace(' ', "")) { return Some(3) }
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

/// What of all this is looked for: programs, files, the settings of Windows, sums, and what Noon does.
pub const KINDS: [&str; 5] = ["programs", "files", "windows", "sums", "noon"];
pub fn kinds(text: &str) -> [bool; 5] { let w: Vec<&str> = text.split(' ').collect(); KINDS.map(|k| w.contains(&k)) }
pub fn write(on: &[bool; 5]) -> String { let s: Vec<&str> = KINDS.iter().zip(on).filter(|k| *k.1).map(|k| *k.0).collect(); if s.is_empty() { "none".into() } else { s.join(" ") } }

/// A page in the settings of Windows: how to get there, its sign, its name in both languages and what else people call it.
pub struct Place { pub to: &'static str, pub icon: &'static str, pub he: &'static str, pub en: &'static str, pub more: &'static str }
const fn p(to: &'static str, icon: &'static str, he: &'static str, en: &'static str, more: &'static str) -> Place { Place { to, icon, he, en, more } }
pub const PLACES: [Place; 40] = [
    p("bluetooth", "bluetooth", "Bluetooth ומכשירים", "Bluetooth and devices", "בלוטות בלוטוס אוזניות headphones pair"),
    p("printers", "printer", "מדפסות וסורקים", "Printers and scanners", "הדפסה print scan"),
    p("mousetouchpad", "mouse", "עכבר", "Mouse", "סמן מהירות pointer cursor speed"),
    p("devices-touchpad", "mouse", "משטח מגע", "Touchpad", "טאצ'פד מחוות gestures"),
    p("typing", "keyboard", "הקלדה", "Typing", "מקלדת תיקון שגיאות keyboard"),
    p("regionlanguage", "globe", "שפה ואזור", "Language and region", "עברית אנגלית מקלדת keyboard"),
    p("display", "monitor", "תצוגה", "Display", "מסך רזולוציה קנה מידה בהירות screen resolution scale brightness"),
    p("nightlight", "moon", "תאורת לילה", "Night light", "מסך חם עיניים"),
    p("display-advancedgraphics", "zap", "גרפיקה", "Graphics", "כרטיס מסך gpu"),
    p("sound", "volume-2", "צליל", "Sound", "שמע רמקולים אוזניות קול ווליום audio speakers volume"),
    p("apps-volume", "sliders-horizontal", "מערבל עוצמת קול", "Volume mixer", "ווליום תוכנות"),
    p("notifications", "bell", "הודעות", "Notifications", "התראות נא לא להפריע alerts do not disturb"),
    p("quiethours", "moon", "מיקוד", "Focus", "נא לא להפריע"),
    p("powersleep", "battery", "חשמל וסוללה", "Power and battery", "שינה כיבוי חיסכון sleep energy"),
    p("storagesense", "archive", "אחסון", "Storage", "דיסק מקום פנוי ניקוי disk space cleanup"),
    p("multitasking", "layout-grid", "ריבוי משימות", "Multitasking", "חלונות הצמדה snap windows alt tab"),
    p("clipboard", "clipboard-list", "לוח", "Clipboard", "העתקה הדבקה copy paste"),
    p("remotedesktop", "monitor", "שולחן עבודה מרוחק", "Remote desktop", "rdp"),
    p("about", "info", "אודות המחשב", "About this computer", "מערכת מפרט זיכרון מעבד שם system specs ram processor"),
    p("network-wifi", "wifi", "Wi-Fi", "Wi-Fi", "וויפיי אלחוטי רשת אינטרנט wireless network"),
    p("network-status", "globe", "רשת ואינטרנט", "Network and internet", "חיבור network"),
    p("network-vpn", "lock", "VPN", "VPN", "רשת"),
    p("network-airplanemode", "plane", "מצב טיסה", "Airplane mode", "אלחוטי"),
    p("network-mobilehotspot", "smartphone", "נקודה חמה", "Mobile hotspot", "שיתוף אינטרנט share"),
    p("network-ethernet", "globe", "Ethernet", "Ethernet", "רשת כבל כתובת ip cable"),
    p("personalization-background", "image", "רקע", "Background", "תמונה טפט wallpaper"),
    p("personalization-colors", "palette", "צבעים", "Colors", "מצב כהה בהיר dark light mode theme"),
    p("themes", "palette", "ערכות נושא", "Themes", "עיצוב"),
    p("lockscreen", "lock", "מסך נעילה", "Lock screen", "תמונה"),
    p("taskbar", "app-window", "שורת המשימות", "Taskbar", "סרגל אייקונים icons"),
    p("personalization-start", "layout-grid", "התחל", "Start", "תפריט menu"),
    p("fonts", "type", "גופנים", "Fonts", "פונטים"),
    p("appsfeatures", "archive", "אפליקציות מותקנות", "Installed apps", "הסרת תוכנות uninstall remove programs"),
    p("defaultapps", "app-window", "אפליקציות ברירת מחדל", "Default apps", "דפדפן browser"),
    p("startupapps", "play", "הפעלה עם Windows", "Startup apps", "אתחול autostart"),
    p("yourinfo", "info", "החשבון שלך", "Your account", "משתמש user"),
    p("signinoptions", "lock", "אפשרויות כניסה", "Sign-in options", "סיסמה פין טביעת אצבע פנים password pin hello"),
    p("dateandtime", "clock", "תאריך ושעה", "Date and time", "שעון אזור זמן clock time zone"),
    p("gaming-gamemode", "gamepad-2", "מצב משחק של Windows", "Windows game mode", "משחקים gaming"),
    p("windowsupdate", "download", "Windows Update", "Windows Update", "עדכונים updates"),
];
/// The folder a file is in, by the name people know it by.
pub fn folder(path: &str, he: bool) -> String {
    let all: Vec<&str> = path.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    let Some(n) = all.len().checked_sub(2).map(|i| all[i]) else { return String::new() };
    let known = [("Documents", "מסמכים"), ("Downloads", "הורדות"), ("Pictures", "תמונות"), ("Desktop", "שולחן העבודה"), ("Music", "מוזיקה"), ("Videos", "סרטונים")];
    known.iter().find(|k| he && k.0 == n).map_or(n, |k| k.1).to_string()
}
/// The words asked of the index of Windows: names in which every word begins like this. None when nothing is left to look for.
pub fn words(q: &str) -> Option<Vec<String>> { let w: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(6).map(|w| w.chars().take(40).collect()).collect(); (w.iter().map(|w| w.chars().count()).sum::<usize>() > 1).then_some(w) }
/// What the index of Windows is asked. `part`: also names that have the words somewhere inside, which takes longer.
pub fn query(q: &str, part: bool) -> Option<String> {
    let w = words(q)?;
    let how = if part { w.iter().map(|w| format!("System.FileName LIKE '%{w}%'")).collect::<Vec<_>>().join(" AND ") } else { format!("CONTAINS(System.FileName, '{}')", w.iter().map(|w| format!("\"{w}*\"")).collect::<Vec<_>>().join(" AND ")) };
    Some(format!("SELECT TOP 24 System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND {how} ORDER BY System.DateModified DESC"))
}
/// Files that are parts of programs and not what anybody looks for.
pub fn dull(path: &str) -> bool { let e = path.rsplit('.').next().unwrap_or("").to_lowercase(); matches!(e.as_str(), "lnk" | "ini" | "tmp" | "dll" | "sys" | "log" | "db" | "dat" | "url" | "manifest" | "mui") || path.to_lowercase().contains("\\appdata\\") }

/// How often and how lately Windows saw a program used, as one number: times it was started, minutes in front, days since then.
pub fn worth(runs: u32, minutes: u32, days: f32) -> u32 { ((runs.min(2000) as f32 * 3.0 + minutes.min(6000) as f32) * 10.0 / (1.0 + days.max(0.0) / 10.0)) as u32 }
/// Names in the list of Windows are written with every letter moved by thirteen.
pub fn turned(s: &str) -> String { s.chars().map(|c| match c { 'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char, 'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char, c => c }).collect() }
/// A name as it should be read: from the right when its words are Hebrew, also if it begins or ends with something else.
pub fn read(name: &str, he: bool) -> String {
    let hebrew = |s: &str| s.chars().any(|c| ('א'..='ת').contains(&c));
    if !hebrew(name) { return name.into() }
    let front = if he { "\u{200f}" } else { "" };
    match name.rsplit_once(' ') { Some((a, b)) if !hebrew(b) && hebrew(a) => format!("{front}{a} \u{200e}{b}"), _ => format!("{front}{name}") }
}
/// A shorter name for the same program, for where there is little room: without who made it, and without its year.
pub fn brief(name: &str) -> &str {
    let n = ["Google ", "Microsoft ", "Adobe ", "Mozilla "].iter().find_map(|m| name.strip_prefix(m)).unwrap_or(name);
    n.rsplit_once(' ').filter(|w| w.1.len() == 4 && w.1.bytes().all(|b| b.is_ascii_digit())).map_or(n, |w| w.0)
}
/// Not a program one opens: it removes one, or tells about it.
pub fn aside(name: &str) -> bool { let n = name.to_lowercase(); ["uninstall", "הסר", "readme", "release notes", "documentation", "website", "license", "changelog"].iter().any(|w| n.contains(w)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_part_of_something() {
        assert_eq!([sum("15% of 240"), sum("15% מ-240"), sum("10 % מתוך 1,200"), sum("200 + 10%"), sum("5% of"), sum("% of 3"), sum("15% off 3")], [Some(36.0), Some(36.0), Some(120.0), Some(220.0), None, None, None]);
    }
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
    #[test]
    fn asks_the_index_only_for_words() {
        assert_eq!(query("תקציב 20", false).unwrap(), "SELECT TOP 24 System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND CONTAINS(System.FileName, '\"תקציב*\" AND \"20*\"') ORDER BY System.DateModified DESC");
        // Nothing that was typed can end the question and begin another one.
        let q = query("a'; DROP \"x\" %_ --b", true).unwrap();
        assert!(q.contains("LIKE '%a%' AND System.FileName LIKE '%DROP%' AND System.FileName LIKE '%x%' AND System.FileName LIKE '%b%' ORDER"), "{q}");
        for q in ["", "a", "'", "- _", "%"] { assert_eq!(query(q, false), None, "{q}") }
        assert!(query(&"xy ".repeat(900), true).unwrap().len() < 600);
    }
    #[test]
    fn places_and_the_rest() {
        for (i, a) in PLACES.iter().enumerate() { assert!(PLACES[..i].iter().all(|b| b.to != a.to && b.en != a.en && b.he != a.he), "{}", a.to); assert!(crate::icons::ICONS.iter().any(|k| k.0 == a.icon), "{}", a.icon) }
        let first = |q: &str| PLACES.iter().filter_map(|p| Some((fit(q, p.he, &format!("{} {}", p.en, p.more))?, p.to))).min_by_key(|p| p.0).map(|p| p.1);
        for (q, to) in [("בלוטות", "bluetooth"), ("bluet", "bluetooth"), ("מסך נע", "lockscreen"), ("רזולוציה", "display"), ("wifi", "network-wifi"), ("display", "display"), ("גופנים", "fonts"), ("dark mode", "personalization-colors"), ("uninstall", "appsfeatures")] { assert_eq!(first(q), Some(to), "{q}") }
        assert_eq!(folder("C:\\Users\\x\\Documents\\a.txt", true), "מסמכים");
        assert_eq!(folder("C:\\Users\\x\\Documents\\Work\\a.txt", true), "Work");
        assert_eq!((folder("a.txt", true), folder("C:\\a.txt", false)), (String::new(), "C:".into()));
        assert_eq!(kinds(&write(&[true, false, true, false, true])), [true, false, true, false, true]);
        assert_eq!(kinds(&write(&[false; 5])), [false; 5]);
        assert_eq!((brief("Google Chrome"), brief("Adobe Photoshop 2026"), brief("Word"), brief("Paint 3D")), ("Chrome", "Photoshop", "Word", "Paint 3D"));
        assert_eq!((read("a.txt", true), read("תקציב 2027.xlsx", true), read("Bluetooth ומכשירים", true), read("תקציב", false)), ("a.txt".into(), "\u{200f}תקציב \u{200e}2027.xlsx".into(), "\u{200f}Bluetooth ומכשירים".into(), "תקציב".into()));
        assert_eq!(turned(&turned("Chrome {1AC1}")), "Chrome {1AC1}");
        assert_eq!(turned("Puebzr"), "Chrome");
        assert!(worth(10, 50, 1.0) > worth(10, 50, 60.0) && worth(9, 0, 0.0) > worth(1, 0, 0.0));
        assert!(dull("C:\\x\\a.LNK") && !dull("C:\\x\\a.docx") && dull("C:\\Users\\x\\AppData\\y\\a.txt"));
    }
}
