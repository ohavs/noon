//! Reads the file every calendar can give out as a link, piece by piece as it comes in, and keeps only what happens around now.
//! Times are minutes since 1970 on the wall clock of the place they belong to.
use crate::dates::Date;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Event { pub start: i64, pub end: i64, pub whole: bool, pub title: String, pub place: String, pub link: Option<String> }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Kind { #[default] Float, Date, Utc, Zone(usize) }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Stamp { min: i64, kind: Kind }

/// How something comes again. Days of the week: which one of the month, and 0 for Sunday.
#[derive(Clone, Default, Debug)]
struct Rule { freq: Freq, every: i64, count: Option<u32>, until: Option<(i64, bool)>, days: Vec<(i32, usize)>, dates: Vec<i32>, months: Vec<u32>, pos: Vec<i32>, week: usize }
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Freq { #[default] Never, Daily, Weekly, Monthly, Yearly }

fn stamp(v: &str) -> Option<(i64, bool, bool)> {
    let n = |a: usize, b: usize| v.get(a..b)?.parse::<i64>().ok();
    let d = Date { y: n(0, 4)? as i32, m: n(4, 6)? as u32, d: n(6, 8)? as u32 };
    if !(1..=12).contains(&d.m) || !(1..=31).contains(&d.d) { return None }
    if v.as_bytes().get(8) != Some(&b'T') { return Some((d.days() * 1440, true, false)) }
    Some((d.days() * 1440 + n(9, 11)? * 60 + n(11, 13)?, false, v.ends_with('Z')))
}
/// P1DT2H30M, in minutes.
fn span(v: &str) -> i64 {
    let (back, mut n, mut all) = (v.starts_with('-'), 0i64, 0i64);
    for c in v.chars() { match c { '0'..='9' => n = (n * 10 + c as i64 - 48).min(1 << 30), 'W' | 'D' | 'H' | 'M' => { all += n * match c { 'W' => 10080, 'D' => 1440, 'H' => 60, _ => 1 }; n = 0 } _ => n = 0 } }
    if back { -all } else { all }
}
const WEEK: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

impl Rule {
    fn read(v: &str) -> Self {
        let mut r = Self { every: 1, week: 1, ..Default::default() };
        for p in v.split(';') {
            let Some((k, v)) = p.split_once('=') else { continue };
            let nums = || v.split(',').filter_map(|n| n.parse::<i32>().ok());
            let day = |d: &str| { let at = d.len().checked_sub(2)?; Some((d.get(..at)?.parse().unwrap_or(0), WEEK.iter().position(|w| Some(*w) == d.get(at..))?)) };
            match k {
                "FREQ" => r.freq = match v { "DAILY" => Freq::Daily, "WEEKLY" => Freq::Weekly, "MONTHLY" => Freq::Monthly, "YEARLY" => Freq::Yearly, _ => Freq::Never },
                "INTERVAL" => r.every = v.parse().unwrap_or(1).clamp(1, 10_000),
                "COUNT" => r.count = v.parse().ok(),
                "UNTIL" => r.until = stamp(v).map(|(m, whole, utc)| (if whole { m + 1439 } else { m }, utc)),
                "BYDAY" => r.days = v.split(',').filter_map(day).collect(),
                "BYMONTHDAY" => r.dates = nums().collect(),
                "BYMONTH" => r.months = nums().map(|n| n as u32).collect(),
                "BYSETPOS" => r.pos = nums().collect(),
                "WKST" => r.week = day(v).map_or(1, |d| d.1),
                _ => {}
            }
        }
        r
    }
    /// Days of a stretch that are the ones meant: the month, or a whole year when no month is named.
    fn within(&self, from: Date, len: i64, start: Date) -> Vec<i64> {
        let a = from.days();
        let named = |d: i64| self.days.iter().any(|(nth, w)| Date::of(d).weekday() == *w && match nth { 0 => true, n if *n > 0 => (d - a) / 7 + 1 == *n as i64, n => (a + len - 1 - d) / 7 + 1 == -*n as i64 });
        match (self.dates.is_empty(), self.days.is_empty()) {
            (false, any) => self.dates.iter().filter_map(|n| { let d = if *n > 0 { *n as i64 - 1 } else { len + *n as i64 }; (d >= 0 && d < len && (any || self.days.iter().any(|w| w.1 == Date::of(a + d).weekday()))).then_some(a + d) }).collect(),
            (_, false) => (a..a + len).filter(|d| named(*d)).collect(),
            _ => if start.d as i64 <= len { vec![a + start.d as i64 - 1] } else { vec![] },
        }
    }
    /// The days of one round, counted from the start.
    fn round(&self, i: i64, start: Date) -> Vec<i64> {
        let s = start.days();
        let month = |m: u32| self.months.is_empty() || self.months.contains(&m);
        let mut v = match self.freq {
            Freq::Never => vec![s],
            Freq::Daily => { let d = Date::of(s + i * self.every); if month(d.m) && (self.dates.is_empty() || self.dates.contains(&(d.d as i32)) || self.dates.contains(&(d.d as i32 - d.length() as i32 - 1))) && (self.days.is_empty() || self.days.iter().any(|w| w.1 == d.weekday())) { vec![d.days()] } else { vec![] } }
            Freq::Weekly => {
                let w = s - (start.weekday() as i64 - self.week as i64).rem_euclid(7) + i * self.every * 7;
                (w..w + 7).filter(|d| { let d = Date::of(*d); month(d.m) && if self.days.is_empty() { d.weekday() == start.weekday() } else { self.days.iter().any(|w| w.1 == d.weekday()) } }).collect()
            }
            Freq::Monthly => { let m = start.month((i * self.every) as i32); if month(m.m) { self.within(m, m.length() as i64, start) } else { vec![] } }
            Freq::Yearly => {
                let y = start.y + (i * self.every) as i32;
                let first = Date { y, m: 1, d: 1 };
                if self.months.is_empty() && !self.days.is_empty() && self.dates.is_empty() { self.within(first, first.month(12).days() - first.days(), start) }
                else { let ms = if self.months.is_empty() { vec![start.m] } else { self.months.clone() }; ms.into_iter().filter(|m| (1..=12).contains(m)).flat_map(|m| { let m = Date { y, m, d: 1 }; self.within(m, m.length() as i64, start) }).collect() }
            }
        };
        v.sort_unstable();
        v.dedup();
        if self.pos.is_empty() { return v }
        let mut v: Vec<i64> = self.pos.iter().filter_map(|p| v.get(if *p > 0 { *p as usize - 1 } else { (v.len() as i64 + *p as i64).try_into().ok()? }).copied()).collect();
        v.sort_unstable();
        v
    }
    /// About how many days a round takes. Never more than it really does.
    fn step(&self) -> i64 { self.every * match self.freq { Freq::Weekly => 7, Freq::Monthly => 28, Freq::Yearly => 365, _ => 1 } }
    /// The first day of a round. Nothing of it is earlier.
    fn begins(&self, i: i64, start: Date) -> i64 { match self.freq { Freq::Monthly => start.month((i * self.every) as i32).days(), Freq::Yearly => Date { y: start.y + (i * self.every) as i32, m: 1, d: 1 }.days(), Freq::Weekly => start.days() - 6 + i * self.step(), _ => start.days() + i * self.step() } }
    /// All days up to `to`, and only those from `from` on.
    fn days(&self, start: Date, from: i64, to: i64, lets: impl Fn(i64) -> bool) -> Vec<i64> {
        let (s, mut out, mut n) = (start.days(), vec![], 0u32);
        if self.freq == Freq::Never { return if (from..=to).contains(&s) { vec![s] } else { vec![] } }
        // With no number to count to, all that is long over is skipped.
        let far = if self.freq == Freq::Yearly { 366 } else if self.freq == Freq::Monthly { 31 } else { self.step() / self.every };
        let mut i = if self.count.is_none() { ((from - s) / (far * self.every) - 2).max(0) } else { 0 };
        for _ in 0..60_000 {
            if self.begins(i, start) > to { break }
            for d in self.round(i, start) {
                if d < s { continue }
                if self.count.is_some_and(|c| n >= c) || !lets(d) { return out }
                n += 1;
                if d >= from && d <= to { out.push(d) }
            }
            i += 1;
        }
        out
    }
}

/// When the clock of a place is moved, and to how many minutes from Greenwich.
#[derive(Default, Debug)]
struct Shift { start: i64, before: i64, after: i64, rule: Option<Rule> }
#[derive(Default, Debug)]
struct Zone { id: String, all: Vec<Shift> }
impl Zone {
    fn offset(&self, t: i64) -> i64 {
        let last = |s: &Shift| -> Option<i64> {
            if t < s.start { return None }
            let Some(r) = &s.rule else { return Some(s.start) };
            let (d, clock) = (Date::of(s.start.div_euclid(1440)), s.start.rem_euclid(1440));
            let y = Date::of(t.div_euclid(1440)).y;
            let over = |d: i64| r.until.is_some_and(|u| d * 1440 + clock > u.0 + 1440);
            (0..3).filter(|b| y - b >= d.y).flat_map(|b| r.round((y - b - d.y) as i64, d)).map(|x| (x, x * 1440 + clock)).filter(|x| x.1 <= t && x.0 >= d.days() && !over(x.0)).map(|x| x.1).max().or(Some(s.start))
        };
        match self.all.iter().filter_map(|s| Some((last(s)?, s.after))).max() { Some(m) => m.1, None => self.all.iter().min_by_key(|s| s.start).map_or(0, |s| s.before) }
    }
}

#[derive(Default)]
struct Raw { uid: u64, start: Option<Stamp>, end: Option<Stamp>, span: Option<i64>, rule: Option<Rule>, also: Vec<Stamp>, not: Vec<Stamp>, of: Option<Stamp>, title: String, place: String, link: Option<String>, off: bool }
#[derive(PartialEq, Clone, Copy)]
enum In { Other, Event, Alarm, Zone, Shift }

/// `offset`: how many minutes the user's own clock is ahead of Greenwich, at a minute counted there.
pub struct Reader<'a> { from: i64, to: i64, offset: &'a dyn Fn(i64) -> i64, line: Vec<u8>, ended: bool, zones: Vec<Zone>, raw: Raw, at: In, found: Vec<(u64, i64, bool, Event)>, moved: Vec<(u64, i64)>, seen: bool, whole: bool,
    /// The name the calendar gives itself.
    pub name: String }

pub(crate) fn hash(s: &str) -> u64 { s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) }
fn plain(v: &str, max: usize) -> String {
    let (mut out, mut c) = (String::new(), v.chars());
    while let Some(x) = c.next() { let x = if x == '\\' { match c.next() { Some('n' | 'N') => ' ', Some(y) => y, None => break } } else { x }; if !(x.is_whitespace() && (out.is_empty() || out.ends_with(' '))) { out.push(if x.is_whitespace() { ' ' } else { x }) } if out.len() >= max { break } }
    out.trim_end().into()
}
/// Where a meeting is held on the net. Only the places everybody knows: nothing else is ever opened.
pub fn meeting(text: &str) -> Option<String> {
    let text = text.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ").replace("\\N", " ").replace("&amp;", "&");
    text.match_indices("https://").find_map(|(i, _)| {
        let u: &str = text[i..].split(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}')).next()?;
        let u = u.trim_end_matches(['.', ',', ')', ']', ';', '\'']);
        joinable(u).then(|| u.to_string())
    })
}
/// Where it is, in words: a link says only whose it is. Without a place, whoever holds the meeting is told.
fn place(p: &str, link: Option<&str>) -> String {
    let of = if p.starts_with("https://") || p.starts_with("http://") { Some(p) } else if p.is_empty() { link } else { None };
    let Some(host) = of.and_then(|u| u.split_once("://")).and_then(|u| u.1.split('/').next()) else { return p.into() };
    [("zoom.us", "Zoom"), ("meet.google.com", "Google Meet"), ("teams.microsoft.com", "Teams"), ("teams.live.com", "Teams"), ("webex.com", "Webex"), ("whereby.com", "Whereby"), ("meet.jit.si", "Jitsi")].iter().find(|n| host == n.0 || host.strip_suffix(n.0).is_some_and(|b| b.ends_with('.'))).map_or(host.trim_start_matches("www."), |n| n.1).into()
}
/// Whether a link leads to a meeting. Asked once more before it is opened.
pub fn joinable(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if u.len() > 1500 || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { return false }
    let is = |h: &str| host == h || host.strip_suffix(h).is_some_and(|b| b.ends_with('.'));
    is("zoom.us") && ["j/", "my/", "w/", "s/"].iter().any(|p| path.starts_with(p)) || is("meet.google.com") && !path.is_empty() || (is("teams.microsoft.com") || is("teams.live.com")) && (path.starts_with("l/meetup-join") || path.starts_with("meet/")) || is("webex.com") && path.len() > 1 || is("whereby.com") && !path.is_empty() || is("meet.jit.si") && !path.is_empty()
}

impl<'a> Reader<'a> {
    /// Keeps what touches the time between the two, on the user's own clock.
    pub fn new(from: i64, to: i64, offset: &'a dyn Fn(i64) -> i64) -> Self { Self { from, to, offset, line: vec![], ended: false, zones: vec![], raw: Raw::default(), at: In::Other, found: vec![], moved: vec![], seen: false, whole: false, name: String::new() } }
    pub fn feed(&mut self, bytes: &[u8]) {
        for b in bytes {
            // A line goes on when the next one begins with a space.
            if self.ended { self.ended = false; if matches!(b, b' ' | b'\t') { continue } let l = std::mem::take(&mut self.line); self.read(&String::from_utf8_lossy(&l)); self.line = l; self.line.clear(); }
            match b { b'\n' => self.ended = true, b'\r' => {} b => if self.line.len() < 60_000 { self.line.push(*b) } }
        }
    }
    /// None: this was no calendar at all.
    pub fn finish(mut self) -> Option<(String, Vec<Event>)> {
        let l = std::mem::take(&mut self.line);
        self.read(&String::from_utf8_lossy(&l));
        // Without its last line it broke off on the way: what was read before is better.
        if !self.seen || !self.whole { return None }
        let moved = self.moved;
        let mut all: Vec<Event> = self.found.into_iter().filter(|f| f.2 || !moved.contains(&(f.0, f.1))).map(|f| f.3).collect();
        all.sort_by(|a, b| (a.start, !a.whole, &a.title).cmp(&(b.start, !b.whole, &b.title)));
        all.truncate(5000);
        Some((self.name, all))
    }
    fn read(&mut self, line: &str) {
        // The value begins at the first colon that is not inside quotes.
        let mut quoted = false;
        let Some(at) = line.char_indices().find(|(_, c)| { quoted ^= *c == '"'; *c == ':' && !quoted }).map(|c| c.0) else { return };
        let (head, v) = (&line[..at], line[at + 1..].trim_end());
        let mut parts = head.split(';');
        let key = parts.next().unwrap_or("").to_ascii_uppercase();
        let zone = || parts.clone().find_map(|p| p.strip_prefix("TZID=")).map(|z| z.trim_matches('"').to_string());
        match (key.as_str(), v) {
            ("BEGIN", "VCALENDAR") => self.seen = true,
            ("END", "VCALENDAR") => self.whole = true,
            ("BEGIN", "VEVENT") => (self.raw, self.at) = (Raw::default(), In::Event),
            ("BEGIN", "VALARM") if self.at == In::Event => self.at = In::Alarm,
            ("END", "VALARM") if self.at == In::Alarm => self.at = In::Event,
            ("END", "VEVENT") => { self.at = In::Other; let r = std::mem::take(&mut self.raw); self.take(r) }
            ("BEGIN", "VTIMEZONE") => { self.at = In::Zone; if self.zones.len() < 400 { self.zones.push(Zone::default()) } }
            ("BEGIN", "STANDARD" | "DAYLIGHT") if self.at == In::Zone => { self.at = In::Shift; if let Some(z) = self.zones.last_mut() { z.all.push(Shift::default()) } }
            ("END", "STANDARD" | "DAYLIGHT") if self.at == In::Shift => self.at = In::Zone,
            ("END", "VTIMEZONE") => self.at = In::Other,
            _ => match self.at {
                In::Other => if key == "X-WR-CALNAME" { self.name = plain(v, 60) },
                In::Alarm => {}
                In::Zone => if key == "TZID" && let Some(z) = self.zones.last_mut() { z.id = v.trim_matches('"').into() },
                In::Shift => if let Some(s) = self.zones.last_mut().and_then(|z| z.all.last_mut()) {
                    let min = |v: &str| { let (m, d) = if let Some(d) = v.strip_prefix('-') { (-1, d) } else { (1, v.trim_start_matches('+')) }; m * (d.get(..2).and_then(|h| h.parse::<i64>().ok()).unwrap_or(0) * 60 + d.get(2..4).and_then(|h| h.parse::<i64>().ok()).unwrap_or(0)) };
                    match key.as_str() { "DTSTART" => s.start = stamp(v).map_or(0, |s| s.0), "TZOFFSETFROM" => s.before = min(v), "TZOFFSETTO" => s.after = min(v), "RRULE" => s.rule = Some(Rule::read(v)).filter(|r| r.freq == Freq::Yearly), _ => {} }
                },
                In::Event => {
                    let zone = zone();
                    let when = |v: &str| stamp(v.split('/').next().unwrap_or(v)).map(|(min, whole, utc)| Stamp { min, kind: if whole { Kind::Date } else if utc { Kind::Utc } else { zone.as_ref().and_then(|z| self.zones.iter().position(|o| o.id == *z)).map_or(Kind::Float, Kind::Zone) } });
                    let r = &mut self.raw;
                    match key.as_str() {
                        "UID" => r.uid = hash(v),
                        "DTSTART" => r.start = when(v),
                        "DTEND" => r.end = when(v),
                        "DURATION" => r.span = Some(span(v)),
                        "RRULE" => r.rule = Some(Rule::read(v)),
                        "RDATE" => r.also.extend(v.split(',').filter_map(when)),
                        "EXDATE" => r.not.extend(v.split(',').filter_map(when)),
                        "RECURRENCE-ID" => r.of = when(v),
                        "SUMMARY" => r.title = plain(v, 160),
                        "LOCATION" => { r.place = plain(v, 120); if r.link.is_none() { r.link = meeting(v) } }
                        // What was made for this comes before what is found in the words.
                        "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL" => r.link = meeting(v).or(r.link.take()),
                        "URL" | "DESCRIPTION" => if r.link.is_none() { r.link = meeting(v) },
                        "STATUS" => r.off |= v.eq_ignore_ascii_case("CANCELLED"),
                        // The user said no. Google gives the calendar the address of whom it belongs to as its name.
                        "ATTENDEE" => r.off |= self.name.contains('@') && parts.any(|p| p.eq_ignore_ascii_case("PARTSTAT=DECLINED")) && v.rsplit(':').next().is_some_and(|a| a.eq_ignore_ascii_case(&self.name)),
                        _ => {}
                    }
                }
            },
        }
    }
    fn utc(&self, s: Stamp) -> i64 { match s.kind { Kind::Zone(z) => s.min - self.zones[z].offset(s.min), Kind::Utc => s.min, _ => s.min - (self.offset)(s.min) } }
    /// On the user's own clock.
    fn here(&self, s: Stamp) -> i64 { match s.kind { Kind::Date | Kind::Float => s.min, _ => { let u = self.utc(s); u + (self.offset)(u) } } }
    fn take(&mut self, r: Raw) {
        let Some(s) = r.start else { return };
        if let Some(o) = r.of { self.moved.push((r.uid, self.here(o))) }
        if r.off { return }
        let whole = s.kind == Kind::Date;
        let long = r.span.unwrap_or_else(|| r.end.map_or(if whole { 1440 } else { 0 }, |e| if whole || e.kind == s.kind { e.min - s.min } else { self.utc(e) - self.utc(s) })).clamp(if whole { 1440 } else { 0 }, 60 * 1440);
        let (day, clock) = (Date::of(s.min.div_euclid(1440)), s.min.rem_euclid(1440));
        // Two days of room: where the user is, the day may be another one.
        let (from, to) = ((self.from - long).div_euclid(1440) - 2, self.to.div_euclid(1440) + 2);
        let mut all: Vec<Stamp> = match &r.rule {
            Some(rule) => { let until = rule.until; rule.days(day, from, to, |d| until.is_none_or(|(u, utc)| { let o = Stamp { min: d * 1440 + clock, kind: s.kind }; if utc { self.utc(o) <= u } else { o.min <= u } })).into_iter().map(|d| Stamp { min: d * 1440 + clock, kind: s.kind }).collect() }
            None => vec![s],
        };
        all.extend(&r.also);
        let not: Vec<i64> = r.not.iter().map(|n| self.here(*n)).collect();
        for o in all {
            let a = self.here(o);
            if a + long.max(1) <= self.from || a >= self.to || not.contains(&a) || r.not.iter().any(|n| n.kind == Kind::Date && n.min == o.min.div_euclid(1440) * 1440) || self.found.len() > 20_000 { continue }
            self.found.push((r.uid, a, r.of.is_some(), Event { start: a, end: a + long, whole, title: r.title.clone(), place: place(&r.place, r.link.as_deref()), link: r.link.clone() }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i32, m: u32, d: u32, h: i64, min: i64) -> i64 { Date { y, m, d }.days() * 1440 + h * 60 + min }
    fn read(body: &str, a: (i32, u32, u32), b: (i32, u32, u32)) -> Vec<Event> {
        // The user is in Israel, in winter.
        let two = |_: i64| 120;
        let mut r = Reader::new(at(a.0, a.1, a.2, 0, 0), at(b.0, b.1, b.2, 0, 0), &two);
        // In pieces of every size, as the net gives them.
        for c in format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Home\r\n{body}END:VCALENDAR\r\n").as_bytes().chunks(7) { r.feed(c) }
        r.finish().unwrap().1
    }
    fn days(rule: &str, start: &str, a: (i32, u32, u32), b: (i32, u32, u32)) -> Vec<String> {
        read(&format!("BEGIN:VEVENT\r\nUID:1\r\nDTSTART:{start}\r\nRRULE:{rule}\r\nEND:VEVENT\r\n"), a, b).iter().map(|e| { let d = Date::of(e.start.div_euclid(1440)); format!("{}.{}", d.d, d.m) }).collect()
    }
    #[test]
    fn one_meeting_with_all_its_parts() {
        let e = read("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261223T085000Z\r\nDTEND:20261223T093500Z\r\nSUMMARY:Design review\\, part 2\r\nDESCRIPTION:Join here: https://us02web.zoom.us/j/8123\r\n 456789?pwd=abc\\nThanks\r\nLOCATION:Room 4\\nFloor 2\r\nBEGIN:VALARM\r\nDESCRIPTION:no\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\nEND:VEVENT\r\n", (2026, 12, 1), (2027, 1, 1));
        assert_eq!(e, [Event { start: at(2026, 12, 23, 10, 50), end: at(2026, 12, 23, 11, 35), whole: false, title: "Design review, part 2".into(), place: "Room 4 Floor 2".into(), link: Some("https://us02web.zoom.us/j/8123456789?pwd=abc".into()) }]);
    }
    #[test]
    fn only_known_places_can_be_joined() {
        for u in ["https://meet.google.com/abc-defg-hij", "https://teams.microsoft.com/l/meetup-join/19%3ameeting", "https://zoom.us/j/1", "https://corp.webex.com/meet/x"] { assert_eq!(meeting(&format!("x {u}, y")).as_deref(), Some(u)) }
        for u in ["http://zoom.us/j/1", "https://zoom.us.evil.com/j/1", "https://evilzoom.us/j/1", "https://zoom.us@evil.com/j/1", "https://zoom.us/signin", "https://example.com/zoom.us/j/1", "https://meet.google.com"] { assert_eq!(meeting(u), None, "{u}") }
    }
    #[test]
    fn a_whole_day_and_several() {
        let e = read("BEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:x\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART;VALUE=DATE:20261130\r\nDTEND;VALUE=DATE:20261203\r\nSUMMARY:y\r\nEND:VEVENT\r\n", (2026, 12, 1), (2027, 1, 1));
        assert_eq!(e.iter().map(|e| (e.whole, e.title.as_str(), e.end - e.start)).collect::<Vec<_>>(), [(true, "y", 3 * 1440), (true, "x", 1440)]);
    }
    #[test]
    fn a_link_is_said_in_words() {
        for (p, l, is) in [("https://meet.google.com/abc", None, "Google Meet"), ("", Some("https://us02web.zoom.us/j/8"), "Zoom"), ("Room 4", Some("https://us02web.zoom.us/j/8"), "Room 4"), ("https://www.example.org/map", None, "example.org"), ("", None, "")] { assert_eq!(place(p, l), is) }
    }
    #[test]
    fn comes_again() {
        let (a, b) = ((2026, 12, 1), (2027, 1, 1));
        assert_eq!(days("FREQ=WEEKLY;BYDAY=TU,TH", "20200107T100000", a, b), ["1.12", "3.12", "8.12", "10.12", "15.12", "17.12", "22.12", "24.12", "29.12", "31.12"]);
        assert_eq!(days("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO", "20261207T100000", a, b), ["7.12", "21.12"]);
        assert_eq!(days("FREQ=DAILY;COUNT=5", "20261129T100000", a, b), ["1.12", "2.12", "3.12"]);
        assert_eq!(days("FREQ=DAILY;UNTIL=20261203T080000Z", "20261101T100000", a, b), ["1.12", "2.12", "3.12"]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=-1FR", "20200131T100000", a, b), ["25.12"]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=2TU", "20200114T100000", a, b), ["8.12"]);
        assert_eq!(days("FREQ=MONTHLY;BYMONTHDAY=-1", "20200131T100000", a, b), ["31.12"]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "20200131T100000", a, b), ["31.12"]);
        assert_eq!(days("FREQ=MONTHLY", "20260831T100000", (2026, 9, 1), (2027, 1, 1)), ["31.10", "31.12"], "a month without that day is left out");
        assert_eq!(days("FREQ=YEARLY", "19801224T100000", a, b), ["24.12"]);
        assert_eq!(days("FREQ=YEARLY;BYMONTH=12;BYDAY=3SU", "20001217T100000", a, b), ["20.12"]);
        assert_eq!(days("FREQ=MONTHLY;INTERVAL=5", "20190101T100000", a, (2027, 12, 1)), ["1.12", "1.5", "1.10"]);
        assert_eq!(days("FREQ=SECONDLY", "20261224T100000", a, b), ["24.12"]);
    }
    #[test]
    fn some_are_left_out_moved_or_called_off() {
        let e = read("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261201T080000Z\r\nDTEND:20261201T090000Z\r\nRRULE:FREQ=WEEKLY\r\nEXDATE:20261208T080000Z\r\nSUMMARY:team\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20261215T080000Z\r\nDTSTART:20261216T120000Z\r\nSUMMARY:moved\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20261222T080000Z\r\nDTSTART:20261222T080000Z\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\n", (2026, 12, 1), (2027, 1, 1));
        assert_eq!(e.iter().map(|e| (e.title.as_str(), e.start)).collect::<Vec<_>>(), [("team", at(2026, 12, 1, 10, 0)), ("moved", at(2026, 12, 16, 14, 0)), ("team", at(2026, 12, 29, 10, 0))]);
    }
    #[test]
    fn what_was_declined_or_broke_off() {
        let e = |who: &str, how: &str| format!("BEGIN:VEVENT\r\nUID:{how}\r\nDTSTART:20261224T080000Z\r\nATTENDEE;CUTYPE=INDIVIDUAL;PARTSTAT={how};CN=\"A: b\":mailto:{who}\r\nSTATUS:CONFIRMED\r\nSUMMARY:{how}\r\nEND:VEVENT\r\n");
        let read = |t: String| { let zero = |_: i64| 0; let mut r = Reader::new(at(2026, 12, 1, 0, 0), at(2027, 1, 1, 0, 0), &zero); r.feed(t.as_bytes()); r.finish().map(|r| r.1.len()) };
        let head = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:me@example.com\r\n";
        assert_eq!(read(format!("{head}{}{}{}END:VCALENDAR\r\n", e("me@example.com", "DECLINED"), e("me@example.com", "ACCEPTED"), e("other@example.com", "DECLINED"))), Some(2));
        assert_eq!(read(format!("{head}{}", e("me@example.com", "ACCEPTED"))), None, "it broke off");
    }
    #[test]
    fn the_clock_of_another_place() {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
        let e = |d: &str| read(&format!("{zone}BEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=\"America/New_York\":{d}T090000\r\nDURATION:PT1H30M\r\nEND:VEVENT\r\n"), (2026, 1, 1), (2027, 1, 1))[0].clone();
        assert_eq!((e("20261223").start, e("20261223").end), (at(2026, 12, 23, 16, 0), at(2026, 12, 23, 17, 30)));
        // The test's own clock stays two hours ahead; only New York moves.
        assert_eq!((e("20260701").start, e("20260307").start, e("20260309").start, e("20261031").start, e("20261102").start), (at(2026, 7, 1, 15, 0), at(2026, 3, 7, 16, 0), at(2026, 3, 9, 15, 0), at(2026, 10, 31, 15, 0), at(2026, 11, 2, 16, 0)));
    }
    #[test]
    fn nonsense_does_no_harm() {
        let zero = |_: i64| 0;
        for t in ["", "<html>no</html>", ":::", "BEGIN:VEVENT\nDTSTART:2026\nEND:VEVENT"] { let mut r = Reader::new(0, 9, &zero); r.feed(t.as_bytes()); assert!(r.finish().is_none()) }
        let bad = ["DTSTART:99999999T999999", "DTSTART:20261224T100000\r\nRRULE:FREQ=YEARLY;BYMONTH=77;BYDAY=9XX;INTERVAL=0", "DTSTART:20261224T100000\r\nRRULE:FREQ=MONTHLY;BYMONTHDAY=0,99,-99;BYSETPOS=0,99,-99", "DTSTART:20261224T100000\r\nDURATION:P99999999999999W", "DTSTART:א2261224", "RRULE", "DTSTART;TZID=Nowhere:20261224T100000\r\nRRULE:FREQ=DAILY;COUNT=4000000000;BYMONTH=13"];
        for b in bad { read(&format!("BEGIN:VEVENT\r\n{b}\r\nEND:VEVENT\r\n"), (2026, 12, 1), (2027, 1, 1)); }
    }
}
