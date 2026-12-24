//! Things to do: written in plain words, kept as lines of text, and when each has to be said.
//! Times are minutes since 1970 on the user's own clock.
use crate::dates::Date;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Again { #[default] No, Day, Week, Month }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Task { pub id: u32, pub text: String, pub at: Option<i64>, /// Only the day was said, not the hour.
    pub whole: bool, pub again: Again, pub done: Option<i64>, /// It was already said for this time.
    pub said: bool, /// When one that comes again was meant for at first: its hour and its day of the month stay, also after it was put off.
    pub base: Option<i64> }

/// What was understood from what is being written.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Read { pub text: String, pub at: Option<i64>, pub whole: bool, pub again: Again }

/// A reminder for a day without an hour comes in the morning.
const MORNING: i64 = 9 * 60;

/// One word less its first letters, if they are such: ״ב-9״, ״ל9״, ״בשעה״.
fn bare<'a>(w: &'a str, first: &[&str]) -> &'a str { for f in first { if let Some(r) = w.strip_prefix(f) { return r.trim_start_matches(['-', '־']) } } w }
/// 9, 9:30, 21.30, 9am, 9:30pm. Returns minutes, and whether it can only be an hour.
fn hour(w: &str) -> Option<(i64, bool)> {
    let l = w.to_lowercase();
    let (n, half) = if let Some(n) = l.strip_suffix("am") { (n, Some(0)) } else if let Some(n) = l.strip_suffix("pm") { (n, Some(12)) } else { (l.as_str(), None) };
    let (h, m) = match n.split_once([':', '.']) { Some((h, m)) if m.len() == 2 => (h, m.parse::<i64>().ok()?), Some(_) => return None, None => (n, 0) };
    if h.is_empty() || h.len() > 2 || !h.bytes().all(|b| b.is_ascii_digit()) { return None }
    let mut h = h.parse::<i64>().ok()?;
    if let Some(p) = half { if !(1..=12).contains(&h) { return None } h = h % 12 + p }
    (h < 24 && m < 60).then_some((h * 60 + m, half.is_some() || n.contains(':')))
}
/// ״5״ or ״5:30״ says nothing about which half of the day it is; ״05:30״ and ״17:30״ do.
fn vague(w: &str) -> bool { !w.starts_with('0') && !w.to_lowercase().ends_with('m') && hour(w).is_some_and(|h| (60..720).contains(&h.0)) }
/// 24.12, 24/12, 24.12.2026
fn day(w: &str, now: Date) -> Option<Date> {
    let p: Vec<&str> = w.split(['.', '/']).collect();
    if !(2..=3).contains(&p.len()) || p.iter().any(|p| p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit())) { return None }
    let n: Vec<i32> = p.iter().filter_map(|p| p.parse().ok()).collect();
    let y = n.get(2).map(|y| if *y < 100 { 2000 + y } else { *y });
    if !(1..=12).contains(&n[1]) || n[0] < 1 { return None }
    let d = Date { y: y.unwrap_or(now.y), m: n[1] as u32, d: n[0] as u32 };
    if d.d > d.length() { return None }
    Some(if y.is_none() && d.days() < now.days() { Date { y: d.y + 1, ..d } } else { d })
}
/// The words of one part of the day, and the hour that is meant by them alone.
fn part(w: &str) -> Option<i64> { Some(match w { "בבוקר" | "morning" => 9 * 60, "בצהריים" | "בצהרים" | "noon" => 12 * 60, "אחהצ" | "אחה״צ" | "אחה\"צ" | "afternoon" => 16 * 60, "בערב" | "הערב" | "evening" | "tonight" => 19 * 60, "בלילה" | "הלילה" | "night" => 21 * 60, _ => return None }) }
/// An hour together with a part of the day: ״9 בערב״ is 21:00, ״2 בלילה״ stays.
fn late(t: i64, p: i64) -> i64 { if p >= 12 * 60 && t < 12 * 60 && !(p == 21 * 60 && t < 5 * 60) { t + 720 } else { t } }
fn week(w: &str) -> Option<usize> {
    const HE: [&str; 7] = ["ראשון", "שני", "שלישי", "רביעי", "חמישי", "שישי", "שבת"];
    const EN: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    HE.iter().position(|d| *d == w).or(EN.iter().position(|d| *d == w))
}

/// Reads ״מחר ב-9 להתקשר למוסך״ or ״call the garage tomorrow at 9״: what is about the time is taken out, the rest is the thing to do.
pub fn read(words: &str, now: i64) -> Read {
    let w: Vec<&str> = words.split_whitespace().collect();
    let low: Vec<String> = w.iter().map(|w| w.trim_matches([',', '.', '!', ';']).to_lowercase()).collect();
    let (today, clock) = (Date::of(now.div_euclid(1440)), now.rem_euclid(1440));
    let mut used = vec![false; w.len()];
    let (mut date, mut time, mut soft, mut again, mut soon, mut weekday, mut half) = (None::<Date>, None::<i64>, None::<i64>, Again::No, None::<i64>, false, false);
    let get = |i: usize| low.get(i).map_or("", |s| s.as_str());
    let to = |d: usize| { let by = (d as i64 - today.weekday() as i64).rem_euclid(7); today.plus(if by == 0 { 7 } else { by }) };
    let mut i = 0;
    while i < w.len() {
        let (a, b, c) = (get(i), get(i + 1), get(i + 2));
        let mut n = 0;
        // Each day, each week; every Monday.
        if again == Again::No && matches!(a, "כל" | "every") {
            (again, n) = match b { "יום" if week(c).is_some() => (Again::Week, 3), "יום" | "day" | "בוקר" | "ערב" | "morning" | "evening" => (Again::Day, 2), "שבוע" | "week" => (Again::Week, 2), "חודש" | "month" => (Again::Month, 2), b if week(b).is_some() => (Again::Week, 2), _ => (Again::No, 0) };
            if let Some(d) = week(if n == 3 { c } else { b }) && n > 0 { (date, weekday) = (Some(to(d)), true) }
            if matches!(b, "בוקר" | "morning") { soft = Some(9 * 60) } else if matches!(b, "ערב" | "evening") { soft = Some(19 * 60) }
        }
        // In ten minutes, in an hour.
        if n == 0 && soon.is_none() && matches!(a, "בעוד" | "עוד" | "in") {
            let unit = |u: &str| Some(match u { "דקה" | "דקות" | "minute" | "minutes" | "min" => 1, "שעה" | "שעות" | "hour" | "hours" => 60, "יום" | "ימים" | "day" | "days" => 1440, "שבוע" | "שבועות" | "week" | "weeks" => 10080, _ => return None });
            let many = match b { "חצי" | "half" => None, "an" | "a" | "one" => Some(1), b => b.parse::<i64>().ok().filter(|n| (1..1000).contains(n)) };
            if let Some(k) = many && let Some(u) = unit(c) { (soon, n) = (Some(k * u), 3) }
            else if b == "חצי" && c == "שעה" { (soon, n) = (Some(30), 3) }
            else if b == "שעתיים" { (soon, n) = (Some(120), 2) } else if b == "יומיים" { (soon, n) = (Some(2880), 2) } else if b == "שבועיים" { (soon, n) = (Some(20160), 2) }
            else if let Some(u) = unit(b).filter(|_| a != "in") { (soon, n) = (Some(u), 2) }
            else if b == "רבע" && c == "שעה" { (soon, n) = (Some(15), 3) }
            // ״עוד 10 דקות״ alone is a time; ״עוד חלב״ is not.
        }
        // A day.
        if n == 0 && date.is_none() {
            (date, n) = match a {
                "היום" | "today" => (Some(today), 1), "מחר" | "tomorrow" => (Some(today.plus(1)), 1), "מחרתיים" => (Some(today.plus(2)), 1),
                "הערב" | "הלילה" | "tonight" => { soft = part(a); (Some(today), 1) }
                "ביום" | "יום" if week(b).is_some() => (Some(to(week(b).unwrap())), if matches!(c, "הבא" | "הקרוב") { 3 } else { 2 }),
                "on" | "next" | "this" if week(b).is_some() => (Some(to(week(b).unwrap())), 2),
                "בשבת" => (Some(to(6)), 1),
                "saturday" | "sunday" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday" => (week(a).map(to), 1),
                "בשבוע" | "שבוע" if b == "הבא" => (Some(today.plus(7)), 2), "next" if b == "week" => (Some(today.plus(7)), 2),
                _ => match day(bare(a, &["בתאריך", "ב", "ל"]), today) { Some(d) if hour(bare(a, &["ב", "ל"])).is_none() || !a.starts_with('ב') || d.m != 0 && a.contains('/') || a.matches('.').count() == 2 => (Some(d), 1), _ => (None, 0) },
            };
            weekday |= n > 0 && week(if n >= 2 { b } else { a }).is_some();
        }
        // An hour.
        if n == 0 && time.is_none() {
            let said = |i: usize| hour(get(i));
            if matches!(a, "בשעה" | "at" | "ב" | "ב-") && let Some(h) = said(i + 1) { (time, n, half) = (Some(h.0), 2, vague(b)) }
            else if a != bare(a, &["ב"]) && let Some(h) = hour(bare(a, &["בשעה", "ב"])) { (time, n, half) = (Some(h.0), 1, vague(bare(a, &["בשעה", "ב"]))) }
            else if let Some(h) = said(i).filter(|h| h.1) { (time, n, half) = (Some(h.0), 1, vague(a)) }
            if n > 0 && matches!(get(i + n), "am" | "pm") && let Some(h) = time { (time, half) = (Some(h % 720 + if get(i + n) == "pm" { 720 } else { 0 }), false); n += 1 }
        }
        // ״9 בערב״ is 21:00; ״בערב״ alone is about seven.
        if n == 0 && let Some(p) = part(a) && (time.is_some() || soft.is_none()) && (time.is_some() && i > 0 && used[i - 1] || a.starts_with('ב') || a.starts_with("אחה") || i > 0 && matches!(get(i - 1), "in" | "at" | "the" | "this")) {
            // ״at noon״, ״in the evening״: the small words before it go too.
            for back in (0..i).rev().take(2) { if matches!(get(back), "in" | "at" | "the") { used[back] = true } else { break } }
            match time { Some(t) if i > 0 && used[i - 1] => (time, half) = (Some(late(t, p)), false), _ => soft = Some(p) }
            n = 1;
        }
        for u in used.iter_mut().skip(i).take(n) { *u = true }
        i += n.max(1);
    }
    let text = w.iter().zip(&used).filter(|u| !u.1).map(|u| *u.0).collect::<Vec<_>>().join(" ").trim_matches([',', ' ', '-']).to_string();
    // ״הערב ב-9״ is 21:00, ״כל בוקר ב-7״ is 7:00. Nobody means five in the morning without saying so, and of two hours still ahead today it is the first.
    if half && let Some(t) = time {
        time = Some(match soft { Some(p) => late(t, p), None if t < 6 * 60 => t + 720, None if again == Again::No && date.is_none_or(|d| d == today) && t <= clock && t + 720 > clock => t + 720, _ => t });
    }
    let mut r = Read { text, again, ..Default::default() };
    if let Some(s) = soon { (r.at, r.whole) = if s >= 1440 { (Some((today.days() + s / 1440) * 1440 + time.or(soft).unwrap_or(MORNING)), time.or(soft).is_none()) } else { (Some(now + s), false) }; return r }
    let t = time.or(soft);
    if date.is_none() && t.is_none() && again == Again::No { return r }
    let mut d = date.unwrap_or(today);
    // An hour that has passed today is meant for tomorrow.
    if date.is_none() && t.unwrap_or(MORNING) <= clock { d = today.plus(1) }
    // The day of the week of today, later today.
    if weekday && again == Again::Week && d == today.plus(7) && t.unwrap_or(MORNING) > clock { d = today }
    (r.at, r.whole) = (Some(d.days() * 1440 + t.unwrap_or(MORNING)), t.is_none());
    r
}

/// How it is said on a task: ״היום 16:00״, ״מחר״, ״יום שלישי״, ״24.12״.
pub fn label(at: i64, whole: bool, now: i64, he: bool) -> String {
    let (d, today) = (at.div_euclid(1440), now.div_euclid(1440));
    let date = Date::of(d);
    let day = match (d - today, he) {
        (0, true) => "היום".to_string(), (0, _) => "Today".into(), (1, true) => "מחר".into(), (1, _) => "Tomorrow".into(), (-1, true) => "אתמול".into(), (-1, _) => "Yesterday".into(),
        (2..=6, _) => date.weekday_name(he).into(),
        (_, true) => format!("{}.{}", date.d, date.m), _ => date.write(3, false),
    };
    if whole { day } else { format!("{day} {}", clock(at)) }
}
pub fn clock(at: i64) -> String { let m = at.rem_euclid(1440); format!("{}:{:02}", m / 60, m % 60) }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tasks { pub all: Vec<Task> }
impl Tasks {
    pub fn read(text: &str) -> Self {
        let mut s = Self::default();
        for l in text.lines() {
            let p: Vec<&str> = l.splitn(5, '\t').collect();
            let [id, at, how, done, text] = p[..] else { continue };
            let Ok(id) = id.parse() else { continue };
            let (at, base) = at.split_once('/').unwrap_or((at, at));
            // Nothing but times between 1970 and some thousand years from now.
            let n = |s: &str| s.parse().ok().filter(|n| (0..1 << 30).contains(n));
            s.all.push(Task { id, at: n(at), base: n(base).filter(|_| how.contains(['d', 'k', 'm'])), whole: how.contains('w'), said: how.contains('s'), again: if how.contains('d') { Again::Day } else if how.contains('k') { Again::Week } else if how.contains('m') { Again::Month } else { Again::No }, done: n(done), text: text.into() });
        }
        s
    }
    pub fn text(&self) -> String {
        let n = |v: Option<i64>| v.map_or("-".into(), |v| v.to_string());
        let at = |t: &Task| if t.base.is_some() && t.base != t.at { format!("{}/{}", n(t.at), n(t.base)) } else { n(t.at) };
        self.all.iter().map(|t| format!("{}\t{}\t{}{}{}-\t{}\t{}\n", t.id, at(t), if t.whole { "w" } else { "" }, if t.said { "s" } else { "" }, match t.again { Again::No => "", Again::Day => "d", Again::Week => "k", Again::Month => "m" }, n(t.done), t.text.replace(['\t', '\n', '\r'], " "))).collect()
    }
    /// Adds what was written. False if nothing was.
    pub fn add(&mut self, words: &str, now: i64) -> bool {
        let r = read(words, now);
        let r = if r.text.is_empty() { Read { text: words.trim().into(), ..Default::default() } } else { r };
        if r.text.is_empty() || self.all.len() >= 200 { return false }
        let id = self.all.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        self.all.push(Task { id, text: r.text.chars().take(200).collect(), at: r.at, whole: r.whole, again: r.again, done: None, said: false, base: r.at.filter(|_| r.again != Again::No) });
        true
    }
    pub fn remove(&mut self, id: u32) { self.all.retain(|t| t.id != id) }
    /// Done, or not done after all. One that comes again moves on to its next time instead.
    pub fn check(&mut self, id: u32, now: i64) {
        let Some(t) = self.all.iter_mut().find(|t| t.id == id) else { return };
        if t.done.take().is_some() { return }
        match (t.again, t.at) { (Again::No, _) | (_, None) => t.done = Some(now), (g, Some(at)) => { (t.at, t.said) = (Some(next(t.base.unwrap_or(at), g, now.max(at))), false) } }
    }
    /// Said again a little later.
    pub fn later(&mut self, id: u32, at: i64) { if let Some(t) = self.all.iter_mut().find(|t| t.id == id) { (t.at, t.whole, t.said) = (Some(at), false, false) } }
    /// Those that have to be said now. What was missed while the computer was off is said once.
    pub fn due(&mut self, now: i64) -> Vec<Task> {
        let mut out = vec![];
        // One that comes again does so also when nobody said that the last one was done.
        for t in self.all.iter_mut().filter(|t| t.done.is_none() && t.again != Again::No) {
            let Some(at) = t.at.filter(|a| *a <= now) else { continue };
            let last = last(t.base.unwrap_or(at), t.again, now);
            if last > at { (t.at, t.said) = (Some(last), false) }
        }
        for t in self.all.iter_mut().filter(|t| t.done.is_none() && !t.said && t.at.is_some_and(|a| a <= now)) { t.said = true; out.push(t.clone()) }
        out
    }
    /// When the next one has to be said.
    pub fn next(&self) -> Option<i64> { self.all.iter().filter(|t| t.done.is_none() && !t.said).filter_map(|t| t.at).min() }
    /// What was done before today leaves.
    pub fn clean(&mut self, now: i64) -> bool { let n = self.all.len(); self.all.retain(|t| t.done.is_none_or(|d| d.div_euclid(1440) >= now.div_euclid(1440))); n != self.all.len() }
    /// In the order they are shown, and how many of them belong to today: those late or without a day come with it.
    pub fn shown(&self, now: i64) -> (Vec<&Task>, usize) {
        let end = (now.div_euclid(1440) + 1) * 1440;
        let mut v: Vec<&Task> = self.all.iter().collect();
        let later = |t: &Task| t.at.is_some_and(|a| a >= end);
        v.sort_by_key(|t| (later(t), t.done.is_some(), t.at.unwrap_or(end), t.id));
        let n = v.iter().filter(|t| !later(t)).count();
        (v, n)
    }
    pub fn left(&self) -> usize { self.all.iter().filter(|t| t.done.is_none()).count() }
}
/// The last time until now.
fn last(at: i64, g: Again, now: i64) -> i64 {
    let step = match g { Again::Day => 1440, Again::Week => 10080, _ => 0 };
    if step > 0 { return at + step * (now - at).div_euclid(step).max(0) }
    let mut t = at;
    loop { let n = next(at, g, t); if n > now || n <= t { return t } t = n }
}
/// The next time after now.
fn next(at: i64, g: Again, now: i64) -> i64 {
    let step = match g { Again::Day => 1440, Again::Week => 10080, _ => 0 };
    if step > 0 { return at + step * ((now - at).div_euclid(step).max(0) + 1) }
    let (d, clock) = (Date::of(at.div_euclid(1440)), at.rem_euclid(1440));
    (1..2400).map(|i| { let m = d.month(i); Date { d: d.d.min(m.length()), ..m }.days() * 1440 + clock }).find(|t| *t > now).unwrap_or(at + 43200)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Wednesday, 23 December 2026, 10:38.
    fn now() -> i64 { Date { y: 2026, m: 12, d: 23 }.days() * 1440 + 638 }
    fn r(s: &str) -> (String, String, Again) { let r = read(s, now()); (r.text, r.at.map_or(String::new(), |a| { let d = Date::of(a.div_euclid(1440)); format!("{}.{}{}", d.d, d.m, if r.whole { String::new() } else { format!(" {}", clock(a)) }) }), r.again) }
    #[test]
    fn hebrew_words() {
        for (s, text, at) in [
            ("מחר ב-9 להתקשר למוסך", "להתקשר למוסך", "24.12 9:00"), ("לקנות חלב", "לקנות חלב", ""), ("לקנות 3 חלב", "לקנות 3 חלב", ""), ("לשלם ארנונה מחר", "לשלם ארנונה", "24.12"),
            ("להתקשר לאמא ב9 בערב", "להתקשר לאמא", "23.12 21:00"), ("ב-9 לצאת", "לצאת", "23.12 21:00"), ("ב-11 לצאת", "לצאת", "23.12 11:00"), ("ב-09:00 לצאת", "לצאת", "24.12 9:00"), ("ב-5 לאסוף את נועם", "לאסוף את נועם", "23.12 17:00"), ("מחר ב-4 רופא", "רופא", "24.12 16:00"), ("מחר ב-5 בבוקר טיסה", "טיסה", "24.12 5:00"), ("הערב ב-9 סרט", "סרט", "23.12 21:00"), ("מחר בערב ב-8:30 סרט", "סרט", "24.12 20:30"), ("ב-2 בלילה מונית", "מונית", "24.12 2:00"), ("היום ב-7 כושר", "כושר", "23.12 19:00"), ("ב-16:30 לצאת", "לצאת", "23.12 16:30"), ("ביום שלישי מתנה לאבא", "מתנה לאבא", "29.12"),
            ("יום רביעי בשעה 8 רופא", "רופא", "30.12 8:00"), ("בעוד 10 דקות להוציא מהתנור", "להוציא מהתנור", "23.12 10:48"), ("בעוד שעה לצאת", "לצאת", "23.12 11:38"), ("בעוד שעתיים לצאת", "לצאת", "23.12 12:38"), ("בעוד חצי שעה לצאת", "לצאת", "23.12 11:08"),
            ("מחרתיים בצהריים לאכול עם תמר", "לאכול עם תמר", "25.12 12:00"), ("הערב לנוח", "לנוח", "23.12 19:00"), ("ב-3.1 לחדש דרכון", "לחדש דרכון", "3.1"), ("24/12 טיסה", "טיסה", "24.12"), ("עוד חלב", "עוד חלב", ""), ("בשבת לנוח", "לנוח", "26.12"), ("לסיים פרק 9", "לסיים פרק 9", ""),
        ] { let g = r(s); assert_eq!((g.0.as_str(), g.1.as_str()), (text, at), "{s}") }
        assert_eq!(r("כל יום ב-8 כדור"), ("כדור".into(), "24.12 8:00".into(), Again::Day));
        assert_eq!(r("כל בוקר ב-5 ריצה"), ("ריצה".into(), "24.12 5:00".into(), Again::Day));
        assert_eq!(r("כל ערב ב-8 לקרוא"), ("לקרוא".into(), "23.12 20:00".into(), Again::Day));
        assert_eq!(r("כל שבוע להשקות את העציצים"), ("להשקות את העציצים".into(), "24.12".into(), Again::Week));
        assert_eq!(r("כל יום ראשון ב-20:00 לזרוק זבל"), ("לזרוק זבל".into(), "27.12 20:00".into(), Again::Week));
        assert_eq!(r("כל יום רביעי ב-20:00 לזרוק זבל"), ("לזרוק זבל".into(), "23.12 20:00".into(), Again::Week));
    }
    #[test]
    fn english_words() {
        for (s, text, at) in [("call the garage tomorrow at 9", "call the garage", "24.12 9:00"), ("tomorrow at 9:30 pm call mum", "call mum", "24.12 21:30"), ("buy milk", "buy milk", ""), ("in 10 minutes tea", "tea", "23.12 10:48"), ("put it in a box", "put it in a box", ""), ("pay on friday", "pay", "25.12"), ("lunch at noon", "lunch", "23.12 12:00"), ("meet at 5pm", "meet", "23.12 17:00"), ("meet at 5", "meet", "23.12 17:00"), ("tomorrow at 5 am flight", "flight", "24.12 5:00"), ("tonight at 9 film", "film", "23.12 21:00")] { let g = r(s); assert_eq!((g.0.as_str(), g.1.as_str()), (text, at), "{s}") }
        assert_eq!(r("every monday at 8 gym"), ("gym".into(), "28.12 8:00".into(), Again::Week));
        for s in ["", "   ", "ב-", "ב-99", "כל", "בעוד", "24.13", "31.2 x", "״״", "at at at 9 9 9 9"] { read(s, now()); }
    }
    #[test]
    fn kept_said_and_done() {
        let mut t = Tasks::default();
        assert!(!t.add("  ", now()));
        for s in ["ב-11 לצאת", "כל יום ב-10:40 כדור", "מחר דרכון", "לנשום"] { assert!(t.add(s, now())) }
        assert_eq!(t.next(), Some(now() + 2));
        assert!(t.due(now()).is_empty());
        assert_eq!(t.due(now() + 30).len(), 2);
        assert!(t.due(now() + 30).is_empty(), "each is said once");
        assert_eq!(Tasks::read(&t.text()), t);
        t.later(1, now() + 40);
        assert_eq!(t.due(now() + 41).len(), 1);
        t.check(2, now() + 41);
        assert_eq!((t.all[1].at, t.all[1].done, t.all[1].said), (Some(now() + 2 + 1440), None, false), "it moves on to tomorrow");
        t.check(1, now() + 41);
        let (v, n) = t.shown(now());
        assert_eq!((v.iter().map(|t| t.id).collect::<Vec<_>>(), n, t.left()), (vec![4, 1, 3, 2], 2, 3));
        assert!(!t.clean(now() + 60) && t.clean(now() + 1440));
        assert_eq!(t.all.len(), 3);
        t.remove(4);
        assert_eq!(Tasks::read(&format!("{}\nrubbish\n1\t2", t.text())), t);
    }
    #[test]
    fn what_comes_again_keeps_its_hour() {
        let mut t = Tasks::default();
        assert!(t.add("כל יום ב-10:40 כדור", now()));
        assert_eq!(t.due(now() + 2).len(), 1);
        t.later(1, now() + 12);
        assert_eq!(Tasks::read(&t.text()), t);
        assert_eq!((t.due(now() + 11).len(), t.due(now() + 12).len()), (0, 1));
        t.check(1, now() + 13);
        assert_eq!((t.all[0].at, t.all[0].said), (Some(now() + 2 + 1440), false), "putting it off once does not move it for ever");
        // Nobody says that it was done, and the computer is off for a while: each time that comes is said, but only the last of those missed.
        assert_eq!((t.due(now() + 2 + 1440).len(), t.due(now() + 2 + 1441).len(), t.due(now() + 2 + 2 * 1440).len(), t.due(now() + 9 + 6 * 1440).len()), (1, 0, 1, 1));
        assert_eq!(t.all[0].at, Some(now() + 2 + 6 * 1440));
        // Done before its time: the one after it is next.
        t.check(1, now() + 6 * 1440 + 9);
        t.check(1, now() + 6 * 1440 + 10);
        assert_eq!(t.all[0].at, Some(now() + 2 + 8 * 1440));
        let mut t = Tasks { all: vec![Task { id: 1, text: "rent".into(), at: Some(Date { y: 2027, m: 1, d: 31 }.days() * 1440 + 540), base: Some(Date { y: 2027, m: 1, d: 31 }.days() * 1440 + 540), again: Again::Month, ..Default::default() }] };
        let days: Vec<_> = (0..4).map(|_| { let a = t.all[0].at.unwrap(); t.check(1, a); let d = Date::of(a.div_euclid(1440)); (d.d, d.m) }).collect();
        assert_eq!(days, [(31, 1), (28, 2), (31, 3), (30, 4)], "a short month does not cut the others");
    }
    #[test]
    fn months_and_labels() {
        let a = Date { y: 2027, m: 1, d: 31 }.days() * 1440 + 540;
        assert_eq!(Date::of(next(a, Again::Month, a + 5).div_euclid(1440)), Date { y: 2027, m: 2, d: 28 });
        assert_eq!(next(a, Again::Day, a + 5 * 1440 + 9), a + 6 * 1440);
        let l = |by: i64, w| label(now().div_euclid(1440) * 1440 + by * 1440 + 960, w, now(), true);
        assert_eq!([l(0, false), l(1, false), l(6, true), l(12, true), l(-1, true)], ["היום 16:00", "מחר 16:00", "יום שלישי", "4.1", "אתמול"]);
    }
}
