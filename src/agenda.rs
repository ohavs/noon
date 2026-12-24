//! The meetings of all calendars together, as they are kept between one look and the next.
//! Times are minutes since 1970 on the user's own clock.
use crate::ics::Event;

/// So long before a meeting it is said.
pub const BEFORE: i64 = 5;
/// A calendar: a number made from its link, when it was last read, whether the last try failed, and its name.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Of { pub key: u64, pub ok: i64, pub failed: bool, pub name: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Book { pub cals: Vec<Of>, pub events: Vec<(u64, Event)> }

pub fn key(link: &str) -> u64 { crate::ics::hash(link) }
/// A link as somebody copied it, or nothing if it is none that can be read safely.
pub fn link(s: &str) -> Option<String> {
    let s = s.trim().trim_matches(['"', '<', '>']);
    let s = match s.get(..9) { Some(p) if p.eq_ignore_ascii_case("webcal://") => format!("https://{}", &s[9..]), _ => s.to_string() };
    let (host, path) = s.strip_prefix("https://")?.split_once('/')?;
    (s.len() < 2000 && host.contains('.') && !host.contains('@') && path.len() > 1 && !s.contains(char::is_whitespace) && s.is_ascii()).then_some(s)
}
/// The page of a calendar, where only its owner can see it, instead of its link. The commonest mistake.
pub fn page(s: &str) -> bool { let s = s.trim(); s.starts_with("https://calendar.google.com/calendar/u/") || s.starts_with("https://calendar.google.com/calendar/r") || s.starts_with("https://outlook.live.com/calendar") && !s.contains(".ics") || s.starts_with("https://outlook.office.com/calendar") && !s.contains(".ics") || s.starts_with("https://www.icloud.com/calendar") }

impl Book {
    pub fn text(&self) -> String {
        let c = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut o = String::new();
        for k in &self.cals { o += &format!("c\t{}\t{}\t{}\t{}\n", k.key, k.ok, k.failed as u8, c(&k.name)) }
        for (k, e) in &self.events { o += &format!("e\t{k}\t{}\t{}\t{}\t{}\t{}\t{}\n", e.start, e.end, e.whole as u8, e.link.as_deref().unwrap_or(""), c(&e.place), c(&e.title)) }
        o
    }
    pub fn read(text: &str) -> Self {
        let mut b = Self::default();
        for l in text.lines() {
            let p: Vec<&str> = l.split('\t').collect();
            let n = |i: usize| p[i].parse::<i64>().unwrap_or(0);
            match p[..] {
                ["c", key, _, failed, name] => b.cals.push(Of { key: key.parse().unwrap_or(0), ok: n(2), failed: failed == "1", name: name.into() }),
                ["e", key, _, _, whole, link, place, title] => b.events.push((key.parse().unwrap_or(0), Event { start: n(2), end: n(3), whole: whole == "1", title: title.into(), place: place.into(), link: (!link.is_empty()).then(|| link.into()) })),
                _ => {}
            }
        }
        b
    }
    /// Takes in what was just read of one calendar. None: it could not be read, and what was known stays.
    pub fn take(&mut self, key: u64, new: Option<(String, Vec<Event>)>, now: i64) {
        let at = match self.cals.iter().position(|c| c.key == key) { Some(i) => i, None => { self.cals.push(Of { key, ..Default::default() }); self.cals.len() - 1 } };
        let c = &mut self.cals[at];
        c.failed = new.is_none();
        let Some((name, all)) = new else { return };
        if !name.is_empty() { c.name = name }
        c.ok = now;
        self.events.retain(|e| e.0 != key);
        self.events.extend(all.into_iter().map(|e| (key, e)));
        self.sort();
    }
    /// Only these calendars stay.
    pub fn only(&mut self, keys: &[u64]) { self.cals.retain(|c| keys.contains(&c.key)); self.events.retain(|e| keys.contains(&e.0)) }
    fn sort(&mut self) { self.events.sort_by(|(_, a), (_, b)| (a.start, !a.whole, &a.title).cmp(&(b.start, !b.whole, &b.title))) }
    /// What there is on a day, whole days first.
    pub fn on(&self, day: i64) -> Vec<&(u64, Event)> {
        let (a, b) = (day * 1440, (day + 1) * 1440);
        let mut v: Vec<_> = self.events.iter().filter(|(_, e)| e.start < b && (e.end > a || e.start >= a)).collect();
        v.sort_by_key(|(_, e)| (!(e.whole || e.start < a && e.end >= b), e.start));
        // The same meeting in two calendars is one meeting.
        v.dedup_by(|x, kept| { let same = (x.1.start, x.1.end, &x.1.title) == (kept.1.start, kept.1.end, &kept.1.title); if same && kept.1.link.is_none() { *kept = *x } same });
        v
    }
    pub fn busy(&self, day: i64) -> bool { self.events.iter().any(|(_, e)| e.start < (day + 1) * 1440 && (e.end > day * 1440 || e.start >= day * 1440)) }
    /// The meeting one thinks of now: the next, or the one that has just begun. Not later than tomorrow.
    pub fn soon(&self, now: i64) -> Option<&(u64, Event)> {
        let of = || self.events.iter().filter(|(_, e)| !e.whole);
        let end = (now.div_euclid(1440) + 2) * 1440;
        of().find(|(_, e)| e.start >= now - 10 && e.end.max(e.start + 10) > now && e.start < end).or_else(|| of().find(|(_, e)| e.start <= now && e.end > now))
    }
    /// Those to say now.
    pub fn due(&self, now: i64) -> Vec<&(u64, Event)> { self.events.iter().filter(|(_, e)| !e.whole && e.start - BEFORE <= now && now < e.start + 3).collect() }
    /// When the next one has to be said.
    pub fn next(&self, now: i64) -> Option<i64> { self.events.iter().filter(|(_, e)| !e.whole).map(|(_, e)| e.start - BEFORE).find(|a| *a > now) }
}

/// ״בעוד 12 דקות״, or the hour when it is not that close.
pub fn until(at: i64, now: i64, he: bool) -> String {
    let n = at - now;
    match (n, he) {
        (..=0, true) => "עכשיו".into(), (..=0, _) => "Now".into(),
        (1, true) => "בעוד דקה".into(), (1, _) => "In a minute".into(),
        (2..=59, true) => format!("בעוד {n} דקות"), (2..=59, _) => format!("In {n} minutes"),
        (60..=74, true) => "בעוד שעה".into(), (60..=74, _) => "In an hour".into(),
        _ => crate::tasks::label(at, false, now, he),
    }
}
/// 10:50–11:35, from left to right also among Hebrew words.
pub fn hours(e: &Event, he: bool) -> String {
    if e.whole { return if he { "כל היום" } else { "All day" }.into() }
    let (a, b) = (crate::tasks::clock(e.start), crate::tasks::clock(e.end));
    if e.end <= e.start { a } else { format!("\u{200e}{a}\u{200e}–\u{200e}{b}\u{200e}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::Date;
    fn at(d: i64, h: i64, m: i64) -> i64 { (Date { y: 2026, m: 12, d: 23 }.days() + d) * 1440 + h * 60 + m }
    fn e(t: &str, start: i64, end: i64) -> Event { Event { start, end, title: t.into(), ..Default::default() } }
    fn book() -> Book {
        let mut b = Book::default();
        b.take(1, Some(("Work".into(), vec![e("coffee", at(0, 8, 0), at(0, 9, 0)), Event { link: Some("https://zoom.us/j/1".into()), place: "a\tb".into(), ..e("review", at(0, 10, 50), at(0, 11, 35)) }])), at(0, 7, 0));
        b.take(2, Some((String::new(), vec![Event { whole: true, ..e("trip", at(0, 0, 0), at(2, 0, 0)) }, e("dinner", at(1, 23, 0), at(2, 1, 0))])), at(0, 7, 0));
        b
    }
    #[test]
    fn days_and_what_comes_next() {
        let b = book();
        let day = at(0, 0, 0) / 1440;
        let on = |d: i64| b.on(day + d).iter().map(|e| e.1.title.as_str()).collect::<Vec<_>>();
        assert_eq!((on(0), on(1), on(2), on(3)), (vec!["trip", "coffee", "review"], vec!["trip", "dinner"], vec!["dinner"], vec![]));
        assert_eq!((b.busy(day - 1), b.busy(day + 2), b.busy(day + 3)), (false, true, false));
        let soon = |t: i64| b.soon(t).map(|e| e.1.title.as_str());
        assert_eq!((soon(at(0, 8, 5)), soon(at(0, 8, 30)), soon(at(0, 10, 55)), soon(at(0, 11, 20)), soon(at(2, 2, 0))), (Some("coffee"), Some("review"), Some("review"), Some("dinner"), None));
        assert_eq!((b.next(at(0, 9, 0)), b.due(at(0, 10, 45)).len(), b.due(at(0, 10, 44)).len(), b.due(at(0, 10, 53)).len()), (Some(at(0, 10, 45)), 1, 0, 0));
    }
    #[test]
    fn kept_and_read_again() {
        let mut b = book();
        let r = Book::read(&b.text());
        assert_eq!((r.cals.clone(), r.events.len(), r.events[2].1.place.as_str()), (b.cals.clone(), 4, "a b"));
        assert_eq!(Book::read(&r.text()), r);
        b.take(1, None, at(0, 9, 0));
        assert!(b.cals[0].failed && b.cals[0].ok == at(0, 7, 0) && b.events.len() == 4, "what was known stays");
        b.only(&[2]);
        assert_eq!((b.cals.len(), b.events.len()), (1, 2));
        assert_eq!(Book::read("x\ne\t1\nc\n"), Book::default());
    }
    #[test]
    fn links() {
        assert_eq!(link(" webcal://p01.icloud.com/published/2/abc\n").as_deref(), Some("https://p01.icloud.com/published/2/abc"));
        assert_eq!(link("https://calendar.google.com/calendar/ical/x%40group/private-abc/basic.ics").as_deref(), Some("https://calendar.google.com/calendar/ical/x%40group/private-abc/basic.ics"));
        for bad in ["", "hello", "http://a.com/b.ics", "https://a.com", "https://a.com/", "https://me@a.com/x.ics", "https://a.com/x y", "file:///c:/x.ics", "ftp://a.b/c", "https://a.com/ש"] { assert_eq!(link(bad), None, "{bad}") }
        assert!(page("https://calendar.google.com/calendar/u/0/r?pli=1") && !page("https://calendar.google.com/calendar/ical/x/basic.ics"));
    }
    #[test]
    fn in_words() {
        let n = at(0, 10, 38);
        assert_eq!([until(at(0, 10, 50), n, true), until(n + 65, n, true), until(n - 3, n, true), until(at(0, 16, 0), n, true), until(at(1, 9, 30), n, false)], ["בעוד 12 דקות", "בעוד שעה", "עכשיו", "היום 16:00", "Tomorrow 9:30"]);
        assert_eq!(hours(&e("", at(0, 8, 0), at(0, 8, 0)), true), "8:00");
    }
}
