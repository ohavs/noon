//! How long each program was in front of the user, by the hour, for a week. Time is counted from one touch of the mouse or the keyboard to the next,
//! so nothing has to be taken back when the user turns out to have left. No Windows calls here.

pub const HOUR: i64 = 3600;
pub const DAY: i64 = 24 * HOUR;
/// Without a touch for longer than this, the user was away.
pub const AWAY: i64 = 5 * 60;
/// So long one may watch something that plays without a touch.
pub const WATCH: i64 = 3 * HOUR;
/// How many days are kept, with today.
const KEPT: i64 = 8;

/// A program: the file it is, and what it is called once somebody looked.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct App { pub path: String, pub name: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Day { pub day: i64, pub hours: [u32; 24], pub apps: Vec<(usize, u32)> }
impl Day { pub fn all(&self) -> u32 { self.hours.iter().sum() } }

#[derive(Default)]
pub struct Usage {
    pub apps: Vec<App>, pub days: Vec<Day>,
    /// The program in front, the last touch that was counted, how long may pass until the next, and since when the user sits here.
    front: Option<usize>, last: i64, room: i64, since: i64, told: i64,
    pub changed: bool,
    /// Since when Noon is away for a game, and which.
    pub gone: Option<(i64, String)>,
}
impl Usage {
    pub fn read(text: &str, today: i64) -> Self {
        let mut s = Self::default();
        for l in text.lines() {
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            match k {
                "p" => { let (path, name) = v.split_once('\t').unwrap_or((v, "")); s.apps.push(App { path: path.into(), name: name.into() }) }
                "d" => {
                    let mut w = v.split(' ');
                    let Some(day) = w.next().and_then(|d| d.parse().ok()) else { continue };
                    let mut d = Day { day, ..Default::default() };
                    for (h, n) in d.hours.iter_mut().zip(w.next().unwrap_or("").split(',')) { *h = n.parse().unwrap_or(0).min(HOUR as u32) }
                    d.apps = w.filter_map(|p| { let (i, n) = p.split_once(':')?; Some((i.parse().ok()?, n.parse().ok()?)) }).filter(|a| a.0 < s.apps.len()).collect();
                    s.days.push(d);
                }
                "g" => s.gone = v.split_once(' ').and_then(|(t, p)| Some((t.parse().ok()?, p.into()))),
                _ => {}
            }
        }
        s.clean(today);
        s
    }
    pub fn text(&self) -> String {
        let mut t = String::new();
        for a in &self.apps { t += &format!("p {}\t{}\n", a.path, a.name) }
        for d in &self.days { t += &format!("d {} {}{}\n", d.day, d.hours.map(|h| h.to_string()).join(","), d.apps.iter().map(|a| format!(" {}:{}", a.0, a.1)).collect::<String>()) }
        if let Some((at, p)) = &self.gone { t += &format!("g {at} {p}\n") }
        t
    }
    /// Days that are over a week ago go, and programs that are in none of the others.
    fn clean(&mut self, today: i64) {
        self.days.retain(|d| (today - KEPT + 1..=today).contains(&d.day));
        let keep: Vec<bool> = (0..self.apps.len()).map(|i| self.front == Some(i) || self.days.iter().any(|d| d.apps.iter().any(|a| a.0 == i))).collect();
        if keep.iter().all(|k| *k) { return }
        let to: Vec<usize> = keep.iter().scan(0, |n, k| { *n += *k as usize; Some(*n) }).map(|n| n.saturating_sub(1)).collect();
        let mut k = keep.iter();
        self.apps.retain(|_| *k.next().unwrap());
        for a in self.days.iter_mut().flat_map(|d| &mut d.apps) { a.0 = to[a.0] }
        self.front = self.front.map(|f| to[f]);
    }
    fn add(&mut self, mut from: i64, to: i64) {
        while from < to {
            let (day, end) = (from.div_euclid(DAY), to.min((from.div_euclid(HOUR) + 1) * HOUR));
            let n = (end - from) as u32;
            if self.days.last().is_none_or(|d| d.day != day) {
                let i = self.days.iter().position(|d| d.day > day).unwrap_or(self.days.len());
                if !self.days.iter().any(|d| d.day == day) { self.days.insert(i, Day { day, ..Default::default() }) }
                self.clean(self.days.last().map_or(day, |d| d.day));
            }
            let front = self.front;
            if let Some(d) = self.days.iter_mut().find(|d| d.day == day) {
                let h = &mut d.hours[(from.rem_euclid(DAY) / HOUR) as usize];
                *h = (*h + n).min(HOUR as u32);
                if let Some(f) = front { match d.apps.iter_mut().find(|a| a.0 == f) { Some(a) => a.1 += n, None => d.apps.push((f, n)) } }
            }
            self.changed = true;
            from = end;
        }
    }
    /// What is in front now, when the user last touched something, and whether something plays there. `None`: nobody can see a program, as when the computer is locked.
    /// All in seconds, by the clock of the user.
    pub fn see(&mut self, now: i64, touch: i64, path: Option<&str>, plays: bool) {
        let Some(path) = path else { (self.front, self.last, self.room) = (None, now, 0); return };
        let touch = touch.min(now);
        let first = self.last == 0;
        // The clock was moved back.
        if now < self.last - 60 { self.last = now }
        self.room = self.room.max(if plays { WATCH } else { AWAY });
        if touch > self.last || first {
            let gap = touch - self.last;
            // What was before the first look is not known, and is not counted.
            let touch = if first { now } else { touch };
            if first || gap > self.room { (self.since, self.told) = (touch, touch) } else { let from = self.last; self.add(from, touch) }
            (self.last, self.room) = (touch, if plays { WATCH } else { AWAY });
        }
        if self.front.is_none_or(|f| self.apps[f].path != path) {
            self.front = Some(self.apps.iter().position(|a| a.path == path).unwrap_or_else(|| { self.apps.push(App { path: path.into(), name: String::new() }); self.apps.len() - 1 }));
        }
    }
    /// Minutes in front of the screen without a rest, once in every so many of them.
    pub fn tired(&mut self, now: i64, every: i64) -> Option<i64> {
        if every <= 0 || self.last == 0 || now - self.last > 60.min(self.room) || self.last - self.told < every * 60 { return None }
        self.told = self.last;
        Some((self.last - self.since) / 60)
    }
    /// Noon is here again after a game: that was in front all the time.
    pub fn back(&mut self, now: i64) {
        let Some((from, path)) = self.gone.take().filter(|(from, p)| !p.is_empty() && (0..=DAY / 2).contains(&(now - from))) else { return };
        self.see(from, from, Some(&path), true);
        self.add(from, now);
        (self.last, self.since, self.told) = (now, from, now);
    }
    pub fn named(&mut self, path: &str, name: &str) { if let Some(a) = self.apps.iter_mut().find(|a| a.path == path) { a.name = name.into(); self.changed = true } }
    pub fn day(&self, day: i64) -> Option<&Day> { self.days.iter().find(|d| d.day == day) }
    /// The programs of a day, the longest first. What goes by one name is one program, also when an update moved it to another folder.
    pub fn top(&self, day: i64) -> Vec<(usize, u32)> {
        let mut all: Vec<(usize, u32)> = vec![];
        for (i, n) in self.day(day).map_or(&[][..], |d| &d.apps) {
            match all.iter_mut().find(|a| !self.apps[*i].name.is_empty() && self.apps[a.0].name == self.apps[*i].name) { Some(a) => { a.1 += n; a.0 = a.0.max(*i) } None => all.push((*i, *n)) }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        all
    }
    /// How much more or less than yesterday at this time, in seconds. None if yesterday was not counted.
    pub fn more(&self, now: i64) -> Option<i64> {
        let (day, at) = (now.div_euclid(DAY), now.rem_euclid(DAY));
        let d = self.day(day - 1)?;
        let h = (at / HOUR) as usize;
        let then = d.hours[..h].iter().sum::<u32>() as i64 + d.hours[h] as i64 * (at % HOUR) / HOUR;
        Some(self.day(day).map_or(0, |d| d.all() as i64) - then)
    }
}

/// Whether what plays, as Windows calls it, is this program: by the name of its file, or by a longer name with that in it. One of them has only a number.
pub fn plays(by: &str, path: &str) -> bool {
    let name = crate::stash::name(path).to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    let by = by.to_lowercase();
    !name.is_empty() && !by.is_empty() && (by.contains(name) || name == "firefox" && by == "308046b0af4a39cb")
}

/// Minutes in words, on their own or after hours.
pub fn words(min: i64, he: bool) -> String {
    match (min / 60, min % 60, he) {
        (0, 1, true) => "דקה".into(), (0, m, true) => format!("{m} דקות"), (0, 1, _) => "a minute".into(), (0, m, _) => format!("{m} minutes"),
        (h, m, true) => {
            let h = match h { 1 => "שעה".to_string(), 2 => "שעתיים".into(), h => format!("{h} שעות") };
            match m { 0 => h, 1 => format!("{h} ודקה"), m => format!("{h} ו-{m} דקות") }
        }
        (h, m, _) => {
            let h = if h == 1 { "an hour".to_string() } else { format!("{h} hours") };
            match m { 0 => h, m => format!("{h} and {}", words(m, false)) }
        }
    }
}
/// How long somebody sits here already, for the word about a rest.
pub fn sat(min: i64, he: bool) -> String { let w = words(min, he); if he { w } else { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Ten in the morning of a day.
    const T: i64 = 20_000 * DAY + 10 * HOUR;
    /// Somebody who touches something every few seconds.
    fn work(u: &mut Usage, from: i64, to: i64, path: &str) { let mut t = from; while t <= to { u.see(t, t, Some(path), false); t += 7 } u.see(to, to, Some(path), false) }
    #[test]
    fn what_was_before_the_first_look_is_not_counted() {
        let mut u = Usage::default();
        u.see(T, T - 200, Some("a"), false);
        u.see(T + 10, T + 10, Some("a"), false);
        assert_eq!(of(&u, 20_000), [("a", 10)]);
        // The clock goes back an hour: nothing is counted twice, and it goes on from there.
        u.see(T - HOUR, T + 10, Some("a"), false);
        u.see(T - HOUR + 20, T - HOUR + 20, Some("a"), false);
        assert_eq!(of(&u, 20_000), [("a", 30)]);
    }
    fn of(u: &Usage, day: i64) -> Vec<(&str, u32)> { u.top(day).into_iter().map(|(i, n)| (u.apps[i].path.as_str(), n)).collect() }
    #[test]
    fn time_in_words() {
        assert_eq!([0, 1, 45, 60, 61, 120, 135, 200].map(|m| words(m, true)), ["0 דקות", "דקה", "45 דקות", "שעה", "שעה ודקה", "שעתיים", "שעתיים ו-15 דקות", "3 שעות ו-20 דקות"]);
        assert_eq!([sat(60, false), sat(95, false), sat(125, false)], ["An hour", "An hour and 35 minutes", "2 hours and 5 minutes"]);
    }
    #[test]
    fn who_plays() {
        assert_eq!([("Chrome", "C:\\x\\chrome.exe"), ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "C:\\y\\Spotify.exe"), ("308046B0AF4A39CB", "D:\\firefox.exe"), ("Spotify.exe", "C:\\x\\chrome.exe"), ("", "a.exe")].map(|(b, p)| plays(b, p)), [true, true, true, false, false]);
    }
    #[test]
    fn counts_programs_and_hours() {
        let mut u = Usage::default();
        work(&mut u, T + 3000, T + 4200, "a");
        work(&mut u, T + 4200, T + 4500, "b");
        assert_eq!(of(&u, 20_000), [("a", 1200), ("b", 300)]);
        assert_eq!((u.days[0].hours[10], u.days[0].hours[11], u.days[0].all()), (600, 900, 1500));
    }
    #[test]
    fn who_left_is_not_counted() {
        let mut u = Usage::default();
        work(&mut u, T, T + 600, "a");
        // The mouse rests, the program stays in front.
        for i in 1..4000 { u.see(T + 600 + i, T + 600, Some("a"), false) }
        assert_eq!(u.days[0].all(), 600);
        // Reading for four minutes is fine.
        work(&mut u, T + 5000, T + 5100, "a");
        u.see(T + 5340, T + 5340, Some("a"), false);
        assert_eq!(u.days[0].all(), 600 + 340);
    }
    #[test]
    fn a_film_counts_without_a_touch() {
        let mut u = Usage::default();
        work(&mut u, T, T + 60, "film");
        for i in 1..5000 { u.see(T + 60 + i, T + 60, Some("film"), true) }
        // The touch that stops it.
        u.see(T + 5060, T + 5060, Some("film"), false);
        assert_eq!(u.days[0].all(), 5060);
    }
    #[test]
    fn a_locked_computer_is_not_the_screen() {
        let mut u = Usage::default();
        work(&mut u, T, T + 60, "a");
        for i in 60..200 { u.see(T + i, T + i, None, false) }
        work(&mut u, T + 200, T + 260, "a");
        assert!((120..=121).contains(&u.days[0].all()), "{}", u.days[0].all());
    }
    #[test]
    fn over_midnight_and_a_week() {
        let mut u = Usage::default();
        let m = 20_001 * DAY;
        work(&mut u, m - 600, m + 300, "a");
        assert_eq!((u.day(20_000).unwrap().hours[23], u.day(20_001).unwrap().hours[0]), (600, 300));
        work(&mut u, m + 9 * DAY, m + 9 * DAY + 60, "b");
        assert_eq!((u.days.len(), of(&u, 20_010)), (1, vec![("b", 60)]));
        assert_eq!(u.apps.len(), 1);
    }
    #[test]
    fn rest_after_an_hour_without_one() {
        let mut u = Usage::default();
        let mut said = vec![];
        let mut go = |u: &mut Usage, from: i64, to: i64| { let mut t = from; while t <= to { u.see(t, t, Some("a"), false); if let Some(m) = u.tired(t, 60) { said.push((t - T, m)) } t += 5 } };
        go(&mut u, T, T + 7300);
        // A rest of ten minutes: the hour begins anew.
        go(&mut u, T + 7900, T + 7900 + 3500);
        go(&mut u, T + 7900 + 3505, T + 7900 + 3700);
        assert_eq!(said, [(3600, 60), (7200, 120), (7900 + 3600, 60)]);
        assert_eq!(u.tired(T + 90_000, 0), None);
    }
    #[test]
    fn written_and_read() {
        let mut u = Usage::default();
        work(&mut u, T, T + 100, "C:\\Program Files\\a b.exe");
        u.named("C:\\Program Files\\a b.exe", "A program");
        work(&mut u, T + 100, T + 150, "c");
        let r = Usage::read(&u.text(), 20_000);
        assert_eq!((&r.apps, &r.days), (&u.apps, &u.days));
        assert!(Usage::read(&u.text(), 20_008).days.is_empty());
        assert!(Usage::read("nonsense\nd x 1\np\nd 20000 5,x 7:9", 20_000).days[0].apps.is_empty());
    }
    #[test]
    fn one_name_is_one_program() {
        let mut u = Usage::default();
        work(&mut u, T, T + 100, "v1\\w.exe"); work(&mut u, T + 100, T + 160, "z"); work(&mut u, T + 160, T + 300, "v2\\w.exe");
        for p in ["v1\\w.exe", "v2\\w.exe"] { u.named(p, "W") }
        assert_eq!(of(&u, 20_000), [("v2\\w.exe", 240), ("z", 60)]);
    }
    #[test]
    fn beside_yesterday() {
        let mut u = Usage::default();
        assert_eq!(u.more(T), None);
        work(&mut u, T - DAY, T - DAY + 1800, "a");
        work(&mut u, T, T + 600, "a");
        // Yesterday the half hour was over by half past; ten minutes in, a sixth of that hour's use had passed.
        assert_eq!((u.more(T + 600), u.more(T + 1800), u.more(T + HOUR)), (Some(600 - 300), Some(600 - 900), Some(600 - 1800)));
    }
    #[test]
    fn a_game_while_noon_was_away() {
        let mut u = Usage::default();
        u.gone = Some((T, "C:\\A game\\game.exe".into()));
        let mut u = Usage::read(&u.text(), 20_000);
        u.back(T + 5000);
        assert_eq!(u.gone, None);
        work(&mut u, T + 5000, T + 5100, "a");
        assert_eq!(of(&u, 20_000), [("C:\\A game\\game.exe", 5000), ("a", 100)]);
    }
}
