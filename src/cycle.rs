//! Backgrounds that change by themselves: after how long, which of them take part, and which one comes next.
//! Nothing here waits for anything: once a minute, when the clock moves on anyway, it is asked whether it is time.

/// The times to choose from, in minutes. Codes of presets know them by their value.
pub const EVERY: [u16; 19] = [1, 2, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 360, 480, 720, 1440, 2880, 10080];
pub const USUAL: u16 = 30;
const DAY: i64 = 1440;

/// A time as it was written down; what cannot be one is the usual one.
pub fn every(v: &str) -> u16 { v.parse().ok().filter(|m| EVERY.contains(m)).unwrap_or(USUAL) }
/// The next longer or shorter time, as far as there is one.
pub fn step(m: u16, up: bool) -> u16 { let i = EVERY.iter().position(|e| *e >= m).unwrap_or(EVERY.len() - 1); EVERY[if up { (i + 1).min(EVERY.len() - 1) } else { i.saturating_sub(1) }] }
/// How it is said after "every".
pub fn name(m: u16, he: bool) -> String {
    let (h, d) = (m / 60, m / 1440);
    match (m, he) {
        (1, true) => "דקה".into(), (1, _) => "minute".into(), (2, true) => "שתי דקות".into(),
        (90, true) => "שעה וחצי".into(), (90, _) => "hour and a half".into(),
        (10080, true) => "שבוע".into(), (10080, _) => "week".into(),
        (_, true) if d == 1 => "יום".into(), (_, _) if d == 1 => "day".into(), (_, true) if d == 2 => "יומיים".into(), (_, _) if d > 1 => format!("{d} days"),
        (_, true) if h == 1 => "שעה".into(), (_, _) if h == 1 => "hour".into(), (_, true) if h == 2 => "שעתיים".into(), (_, true) if h > 2 => format!("{h} שעות"), (_, _) if h > 1 => format!("{h} hours"),
        (_, true) => format!("{m} דקות"), _ => format!("{m} minutes"),
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cycle {
    /// The minute, by the user's own clock, since which the present one is there.
    pub since: i64,
    /// Those that do not take part. Whatever is new does.
    out: Vec<String>,
    /// Those that still come before any comes again; the last of them is the next.
    left: Vec<String>,
}
impl Cycle {
    pub fn read(t: &str) -> Self {
        let mut c = Self::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once(' ')) {
            let words = || v.split_whitespace().map(String::from).collect();
            match k { "since" => c.since = v.trim().parse().unwrap_or(0), "out" => c.out = words(), "left" => c.left = words(), _ => {} }
        }
        c
    }
    pub fn text(&self) -> String { format!("since {}\nout {}\nleft {}\n", self.since, self.out.join(" "), self.left.join(" ")) }
    pub fn takes(&self, id: &str) -> bool { !self.out.iter().any(|o| o == id) }
    pub fn turn(&mut self, id: &str) { if self.takes(id) { self.out.push(id.into()) } else { self.out.retain(|o| o != id) } }
    /// All of these, or none of them.
    pub fn all(&mut self, ids: &[&str], on: bool) { self.out.retain(|o| !ids.contains(&o.as_str())); if !on { self.out.extend(ids.iter().map(|i| i.to_string())) } }
    /// One that is no more.
    pub fn lost(&mut self, id: &str) { self.out.retain(|o| o != id); self.left.retain(|o| o != id) }
    /// When the next one comes. A new day begins at midnight, not at the hour of the last change.
    pub fn at(&self, every: u16) -> i64 { let e = every.max(1) as i64; if e % DAY == 0 { (self.since.div_euclid(DAY) + e / DAY) * DAY } else { self.since + e } }
    /// Whether it is time. A clock that was set back begins anew.
    pub fn due(&mut self, now: i64, every: u16) -> bool { if self.since == 0 || now < self.since { self.since = now } now >= self.at(every) }
    /// The one after `now` among those that take part: one after the other as they stand, or `mixed` so that all of them come before any comes again. `luck` gives a number below the one it gets.
    pub fn next<'a>(&mut self, all: &[&'a str], now: &str, mixed: bool, luck: &mut impl FnMut(usize) -> usize) -> Option<&'a str> {
        let all: Vec<&'a str> = all.iter().copied().filter(|i| self.takes(i)).collect();
        if !all.iter().any(|i| *i != now) { return None }
        if !mixed { return Some(all[all.iter().position(|i| *i == now).map_or(0, |i| (i + 1) % all.len())]) }
        for _ in 0..2 {
            while let Some(id) = self.left.pop() { if id != now && let Some(i) = all.iter().find(|i| **i == id) { return Some(i) } }
            self.left = all.iter().map(|i| i.to_string()).collect();
            for i in (1..self.left.len()).rev() { self.left.swap(i, luck(i + 1).min(i)) }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luck() -> impl FnMut(usize) -> usize { let mut n = 7u32; move |of| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as usize % of } }
    #[test]
    fn times() {
        assert!(EVERY.windows(2).all(|w| w[0] < w[1]) && EVERY.contains(&USUAL));
        assert_eq!((every("60"), every("61"), every(""), every("-5")), (60, USUAL, USUAL, USUAL));
        assert_eq!((step(30, true), step(30, false), step(1, false), step(10080, true)), (45, 20, 1, 10080));
        assert_eq!([1, 2, 5, 60, 90, 120, 180, 720, 1440, 2880, 10080].map(|m| name(m, true)), ["דקה", "שתי דקות", "5 דקות", "שעה", "שעה וחצי", "שעתיים", "3 שעות", "12 שעות", "יום", "יומיים", "שבוע"]);
        assert_eq!([1, 2, 60, 90, 120, 1440, 2880, 10080].map(|m| name(m, false)), ["minute", "2 minutes", "hour", "hour and a half", "2 hours", "day", "2 days", "week"]);
        let mut all: Vec<String> = EVERY.iter().map(|m| name(*m, true)).collect();
        all.dedup();
        assert_eq!(all.len(), EVERY.len());
    }
    #[test]
    fn when() {
        let mut c = Cycle::default();
        assert!(!c.due(5000, 30) && c.since == 5000 && !c.due(5029, 30) && c.due(5030, 30));
        // Back after a night: once, not as often as was missed.
        assert!(c.due(9000, 30));
        c.since = 9000;
        assert!(!c.due(9001, 30));
        // By days it changes at midnight.
        c.since = 10 * DAY + 600;
        assert!(!c.due(11 * DAY - 1, 1440) && c.due(11 * DAY, 1440) && !c.due(11 * DAY, 2880) && c.due(12 * DAY, 2880) && c.at(10080) == 17 * DAY);
        // The clock was set back.
        assert!(!c.due(300, 1440) && c.since == 300);
    }
    #[test]
    fn who() {
        let all = ["a", "b", "c", "d", "e"];
        let (mut c, mut l) = (Cycle::default(), luck());
        // In their order, and from the start when the present one is none of them.
        assert_eq!((c.next(&all, "b", false, &mut l), c.next(&all, "e", false, &mut l), c.next(&all, "z", false, &mut l)), (Some("c"), Some("a"), Some("a")));
        c.turn("c");
        assert!(!c.takes("c") && c.next(&all, "b", false, &mut l) == Some("d"));
        // Mixed: never the same twice in a row, and all of them come equally often.
        let mut now = "a";
        let mut seen = std::collections::HashMap::new();
        for _ in 0..400 { let n = c.next(&all, now, true, &mut l).unwrap(); assert!(n != now && n != "c"); now = n; *seen.entry(n).or_insert(0) += 1 }
        assert!(seen.len() == 4 && seen.values().all(|n| (80..=120).contains(n)), "{seen:?}");
        // The round goes on after a new start.
        let mut again = Cycle::read(&c.text());
        assert_eq!(again, c);
        assert_eq!(again.next(&all, now, true, &mut luck()), c.next(&all, now, true, &mut luck()));
        // One is not enough, and none at all neither.
        c.all(&all, false);
        assert!(all.iter().all(|i| !c.takes(i)) && c.next(&all, "a", true, &mut l).is_none());
        c.turn("a");
        assert!(c.next(&all, "a", true, &mut l).is_none() && c.next(&all, "a", false, &mut l).is_none() && c.next(&all, "b", true, &mut l) == Some("a"));
        c.all(&all, true);
        assert!(all.iter().all(|i| c.takes(i)));
        c.turn("b");
        c.lost("b");
        assert!(c.takes("b") && c.next(&[], "a", true, &mut l).is_none());
        assert_eq!(Cycle::read("nonsense\nsince x\n"), Cycle::default());
    }
}
