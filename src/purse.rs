//! Cups of water, and what was spent: read from a few words, kept by kinds, and given to a table.
use crate::dates::Date;

pub const KINDS: usize = 5;
/// The kinds, in the order they are shown: what they are called and their signs.
pub const NAMES: [(&str, &str, &str); KINDS] = [("אוכל בחוץ", "Eating out", "coffee"), ("סופר", "Groceries", "shopping-basket"), ("נסיעות", "Transport", "bus"), ("בילויים", "Fun", "clapperboard"), ("אחר", "Other", "ellipsis")];
/// What is spent is kept for a little over a year, so that a whole one can always be put in a table.
const LONG: i64 = 400 * 1440;

/// Minutes on the clock of the user; hundredths of a coin.
#[derive(Clone, PartialEq, Debug)]
pub struct Spent { pub at: i64, pub text: String, pub kind: u8, pub cents: i64 }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Purse { pub all: Vec<Spent> }

const WORDS: [&[&str]; KINDS - 1] = [
    &["קפה", "קפוצ", "אספרסו", "מסעד", "פלאפל", "שווארמה", "שוורמה", "פיצה", "המבורגר", "מאפה", "סושי", "בורקס", "ארוח", "צהריים", "כריך", "סנדוויץ", "חומוס", "גלידה", "וולט", "תן ביס", "תןביס", "טייק", "מקדונלד", "coffee", "cafe", "café", "restaurant", "lunch", "dinner", "breakfast", "brunch", "pizza", "burger", "sushi", "falafel", "sandwich", "takeaway", "wolt", "ubereats", "mcdonald", "starbucks", "snack", "ice cream"],
    &["סופר", "ירקות", "פירות", "מכולת", "שוק", "לחם", "חלב", "ביצים", "קניות", "שופרסל", "רמי לוי", "ויקטורי", "יוחננוף", "מאפייה", "קצב", "בשר", "supermarket", "grocer", "market", "bread", "milk", "eggs", "vegetables", "fruit", "bakery", "butcher"],
    &["אוטובוס", "רכבת", "דלק", "מונית", "חניה", "חנייה", "חניון", "נסיע", "רב קו", "רבקו", "רב-קו", "טיסה", "קורקינט", "כביש", "מוסך", "גט", "bus", "train", "fuel", "petrol", "taxi", "cab", "parking", "flight", "metro", "tram", "subway", "uber", "toll", "ride", "scooter"],
    &["סרט", "הופע", "פאב", "בר", "משחק", "ספר", "ספרים", "קולנוע", "תיאטרון", "מוזיאון", "נטפליקס", "ספוטיפיי", "כרטיס", "כרטיסים", "בירה", "movie", "cinema", "concert", "pub", "bar", "beer", "game", "book", "books", "theatre", "theater", "museum", "netflix", "spotify", "ticket", "tickets", "show"],
];

/// The kind some words speak of. A short word counts only whole; a long one also as the beginning of a longer one.
pub fn kind(words: &str) -> u8 {
    let low = words.to_lowercase();
    let all: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // The, in, for, from: in Hebrew they are letters in front of the word, one or two.
    fn bare(w: &str) -> Option<&str> { w.chars().next().filter(|c| "הבלמו".contains(*c)).map(|c| &w[c.len_utf8()..]).filter(|b| b.chars().count() > 2) }
    let is = |w: &str, k: &str| w == k || k.chars().count() > 3 && w.starts_with(k);
    let hit = |k: &str| if k.contains([' ', '-']) { low.contains(k) } else { all.iter().any(|w| is(w, k) || std::iter::successors(bare(w), |w| bare(w)).take(2).any(|b| is(b, k))) };
    WORDS.iter().position(|l| l.iter().any(|k| hit(k))).unwrap_or(KINDS - 1) as u8
}
/// A number as people write it, in hundredths: 18, 18.9, 1,250 or 18,90.
fn cents(s: &str) -> Option<i64> {
    let s = s.trim_matches(['.', ',']);
    let (whole, part) = match s.rfind(['.', ',']) {
        Some(i) if s.len() - i - 1 < 3 => (&s[..i], &s[i + 1..]),
        _ => (s, ""),
    };
    if whole.contains('.') || whole.split(',').skip(1).any(|g| g.len() != 3) { return None }
    let whole: String = whole.chars().filter(|c| c.is_ascii_digit()).collect();
    if whole.len() > 7 || whole.is_empty() { return None }
    let part: i64 = format!("{part:0<2}").parse().ok()?;
    Some(whole.parse::<i64>().ok()? * 100 + part).filter(|c| *c > 0)
}
/// What for, and how much, from words like "קפה 18".
pub fn read(words: &str) -> Option<(String, i64)> {
    let mut s = words.replace(['₪', '$', '€', '£', '\u{200e}', '\u{200f}'], " ");
    for w in ["ש\"ח", "ש״ח", "שקלים", "שקל", "שח", "nis", "NIS", "ils", "ILS"] {
        // Only on its own or right after the number.
        while let Some(i) = s.find(w).filter(|i| { let (a, b) = (s[..*i].chars().next_back(), s[*i + w.len()..].chars().next()); a.is_none_or(|c| !c.is_alphabetic()) && b.is_none_or(|c| !c.is_alphanumeric()) }) { s.replace_range(i..i + w.len(), " ") }
    }
    let s = s.trim();
    let mut runs: Vec<(usize, usize)> = vec![];
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() || matches!(c, '.' | ',') && runs.last().is_some_and(|r| r.1 == i) { match runs.last_mut() { Some(r) if r.1 == i => r.1 = i + 1, _ => runs.push((i, i + 1)) } }
    }
    // The sum stands at the end or at the beginning; in the middle only when there is nothing else.
    let (a, b) = *match (runs.first()?, runs.last()?) { (_, l) if l.1 == s.len() => l, (f, _) if f.0 == 0 => f, (_, l) => l };
    let sum = cents(&s[a..b])?;
    let mut what = [s[..a].trim(), s[b..].trim()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    // "Coffee for 18": what stood before the sum goes with it.
    for end in ["-", "־", ":", "=", ","] { if let Some(w) = what.strip_suffix(end) { what = w.trim_end().into() } }
    for end in [" ב", " for", " at", " של", " על סך"] { if b == s.len() && let Some(w) = what.strip_suffix(end) { what = w.trim_end().into() } }
    what.chars().any(char::is_alphabetic).then_some((what.chars().take(80).collect(), sum))
}

impl Purse {
    pub fn read(text: &str) -> Self {
        Self { all: text.lines().filter_map(|l| { let mut p = l.splitn(4, ' '); Some(Spent { at: p.next()?.parse().ok()?, kind: p.next()?.parse::<u8>().ok().filter(|k| (*k as usize) < KINDS)?, cents: p.next()?.parse().ok()?, text: p.next()?.into() }) }).collect() }
    }
    pub fn text(&self) -> String { self.all.iter().map(|s| format!("{} {} {} {}\n", s.at, s.kind, s.cents, s.text)).collect() }
    /// The kind these words had the last time, or the one they speak of.
    pub fn guess(&self, what: &str) -> u8 { let low = what.to_lowercase(); self.all.iter().rev().find(|s| s.text.to_lowercase() == low).map_or_else(|| kind(what), |s| s.kind) }
    pub fn add(&mut self, words: &str, now: i64) -> bool {
        let Some((text, cents)) = read(words) else { return false };
        self.all.retain(|s| s.at > now - LONG);
        self.all.push(Spent { at: now, kind: self.guess(&text), text, cents });
        true
    }
    /// The kinds of the month that is `back` months ago.
    pub fn month(&self, now: i64, back: i32) -> [i64; KINDS] {
        let m = Date::of(now.div_euclid(1440)).month(-back);
        let mut sums = [0; KINDS];
        for s in &self.all { let d = Date::of(s.at.div_euclid(1440)); if (d.y, d.m) == (m.y, m.m) { sums[s.kind as usize] += s.cents } }
        sums
    }
    /// All of it as a file for Excel. `sep` is what this Windows puts between the cells; where that is not a comma, the comma stands in the numbers.
    pub fn table(&self, he: bool, sep: char) -> String {
        let point = if sep == ',' { '.' } else { ',' };
        // A cell that begins like a sum must not become one.
        let cell = |s: &str| { let s = if s.starts_with(['=', '+', '-', '@', '\t']) { format!("'{s}") } else { s.into() }; if s.contains([sep, '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s } };
        let mut t = String::from("\u{feff}");
        t += &if he { ["תאריך", "על מה", "סוג", "סכום"] } else { ["Date", "What for", "Kind", "Sum"] }.join(&sep.to_string());
        t += "\r\n";
        for s in &self.all {
            let d = Date::of(s.at.div_euclid(1440));
            let n = NAMES[s.kind as usize];
            t += &[format!("{:04}-{:02}-{:02}", d.y, d.m, d.d), cell(&s.text), cell(if he { n.0 } else { n.1 }), format!("{}{point}{:02}", s.cents / 100, s.cents % 100)].join(&sep.to_string());
            t += "\r\n";
        }
        t
    }
}
/// A sum for people: with commas, and with hundredths only when there are any.
pub fn sum(cents: i64) -> String {
    let (n, r) = ((cents / 100).to_string(), cents % 100);
    let mut t: String = n.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n.len() - i).is_multiple_of(3)).then_some(',').into_iter().chain([c])).collect();
    if r > 0 { t += &format!(".{r:02}") }
    t
}

/// The cups of one day, and when the last one was.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Water { pub day: i64, pub cups: u8, pub last: i64 }
impl Water {
    pub fn read(text: &str) -> Self { let mut p = text.split_whitespace().map(|n| n.parse::<i64>().unwrap_or(0)); let mut n = || p.next().unwrap_or(0); Self { day: n(), cups: n().clamp(0, 30) as u8, last: n() } }
    pub fn text(&self) -> String { format!("{} {} {}", self.day, self.cups, self.last) }
    /// A new day begins with none.
    pub fn at(&mut self, now: i64) -> bool { let d = now.div_euclid(1440); let new = self.day != d; if new { *self = Self { day: d, ..Default::default() } } new }
    pub fn drink(&mut self, more: bool, now: i64) { self.at(now); if more { (self.cups, self.last) = ((self.cups + 1).min(30), now) } else { self.cups = self.cups.saturating_sub(1) } }
    /// Whether it is time for a word: two hours without a cup, in the day, for somebody who has been here since `here`, and only until the goal.
    pub fn thirsty(&self, now: i64, goal: u8, here: i64) -> bool { (8 * 60..22 * 60).contains(&now.rem_euclid(1440)) && self.cups < goal && now - self.last.max(here) >= 120 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(w: &str) -> Option<(String, i64)> { read(w) }
    #[test]
    fn words_and_sums() {
        for (w, t, c) in [("קפה 18", "קפה", 1800), ("18 קפה", "קפה", 1800), ("קפה 18 ₪", "קפה", 1800), ("₪18.5 קפה", "קפה", 1850), ("סופר 1,250", "סופר", 125000), ("סופר 1,250.90", "סופר", 125090), ("דלק 249,90 ש\"ח", "דלק", 24990), ("ספר 2 ב-40", "ספר 2", 4000), ("7 אפ 12", "7 אפ", 1200), ("coffee for $4.20", "coffee", 420), ("קפה18", "קפה", 1800), ("קפה 18 עם דני", "קפה עם דני", 1800), ("מתנה 100 שקל", "מתנה", 10000), ("שחמט 60", "שחמט", 6000)] { assert_eq!(r(w), Some((t.into(), c)), "{w}") }
        for w in ["", "קפה", "18", "קפה 0", "... 5", "קפה 1.2.3", "רכב 123456789"] { assert_eq!(r(w), None, "{w}") }
    }
    #[test]
    fn kinds_of_words() {
        for (w, k) in [("קפה", 0), ("הקפה של הבוקר", 0), ("ארוחת צהריים", 0), ("Coffee", 0), ("סופר", 1), ("מהסופר", 1), ("רכבת לתל אביב", 2), ("רב קו", 2), ("בר", 3), ("חברים", 4), ("סרט", 3), ("ספר", 3), ("ספרדית", 4), ("barber", 4), ("bus", 2), ("business", 4), ("מתנה", 4), ("", 4)] { assert_eq!(kind(w), k, "{w}") }
    }
    #[test]
    fn kept_moved_and_learnt() {
        let mut p = Purse::default();
        let now = Date { y: 2026, m: 12, d: 23 }.days() * 1440 + 600;
        assert!(p.add("קפה 18", now) && p.add("דמי כיס 50", now + 1) && !p.add("שלום", now));
        assert_eq!(p.all[1].kind, 4);
        p.all[1].kind = 3;
        // The next time it is known where it goes.
        assert!(p.add("דמי כיס 20.50", now + 2));
        assert_eq!(p.month(now, 0), [1800, 0, 0, 7050, 0]);
        assert_eq!((Purse::read(&p.text()), p.month(now, 1)), (p.clone(), [0; 5]));
        assert_eq!(p.month(now + 20 * 1440, 1), [1800, 0, 0, 7050, 0]);
        assert_eq!(Purse::read("rubbish\n1 9 5 x\n1 2 500 a b\n").all, [Spent { at: 1, text: "a b".into(), kind: 2, cents: 500 }]);
        p.add("סופר 1", now + LONG + 1);
        assert_eq!(p.all.len(), 2);
    }
    #[test]
    fn a_table() {
        let mut p = Purse::default();
        for w in ["קפה, גדול 18", "=1+1 \"x\" 5.05"] { assert!(p.add(w, Date { y: 2026, m: 2, d: 3 }.days() * 1440), "{w}") }
        assert_eq!(p.table(true, ','), "\u{feff}תאריך,על מה,סוג,סכום\r\n2026-02-03,\"קפה, גדול\",אוכל בחוץ,18.00\r\n2026-02-03,\"'=1+1 \"\"x\"\"\",אחר,5.05\r\n");
        assert!(p.table(false, ';').ends_with(";Other;5,05\r\n"));
        assert_eq!([0, 1800, 1805, 118400, 123456789].map(sum), ["0", "18", "18.05", "1,184", "1,234,567.89"]);
    }
    #[test]
    fn cups() {
        let day = 20_000 * 1440;
        let mut w = Water::read("19999 5 1");
        w.drink(true, day + 600);
        assert_eq!(w, Water { day: 20_000, cups: 1, last: day + 600 });
        assert_eq!(Water::read(&w.text()), w);
        assert!(!w.thirsty(day + 700, 8, day) && w.thirsty(day + 720, 8, day) && !w.thirsty(day + 720, 8, day + 660) && !w.thirsty(day + 720, 1, day) && !w.thirsty(day + 1380, 8, day));
        w.drink(false, day + 601); w.drink(false, day + 602);
        assert_eq!(w.cups, 0);
        assert!(w.at(day + 1440) && !w.at(day + 1441));
    }
}
