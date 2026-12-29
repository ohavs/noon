//! The calendar, things to do and the weather, from where they are read to when something is said about them.
//! Once a minute it looks at the clock. Everything that takes time happens aside, and at rest only the next days are kept in memory.
use crate::app::{Settings, folder, keep, log};
use crate::services::{News, Post, now};
use crate::view::Act;
use crate::win::{Ev, KEY_TASK, Notch};
use noon::agenda::{self, Book};
use noon::dates::Date;
use noon::feast::{self, Rest};
use noon::field::Go;
use noon::ics::{Event, Reader, joinable};
use noon::model::{Hud, Page, View};
use noon::motion::Spring;
use noon::sky::{self, Place, Sky};
use noon::tasks::{Task, Tasks};
use std::collections::VecDeque;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::HSTRING;

/// What comes back from the side: the calendars were read, so many bytes; the weather; places with a name that was asked for.
pub enum Mail { Read(usize, bool), Sky(Option<Sky>), Places(Option<Vec<Place>>) }
/// Something to say once there is room for it.
pub enum Say { Meet(Event), Mind(Task), Wet((i64, i64, f32)), Eve(Rest), Tired(i64), Drink }

/// Meetings are kept from so many days ago until so many days ahead.
const BACK: i64 = 62;
const AHEAD: i64 = 186;
/// The largest calendar that is read, and one that is large enough to be read less often.
const MOST: usize = 40 << 20;
const LARGE: usize = 3 << 20;
/// How many calendars there can be.
pub const CALENDARS: usize = 6;

/// Minutes since 1970 on the clock of the user.
pub fn minutes() -> i64 { let n = now(); Date { y: n.y, m: n.mo as u32, d: n.d as u32 }.days() * 1440 + n.h as i64 * 60 + n.m as i64 }
fn greenwich() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 60) }
/// How far the clock of the user is ahead of Greenwich, at a minute counted there.
fn offset(at: i64) -> i64 {
    let d = Date::of(at.div_euclid(1440));
    let m = at.rem_euclid(1440);
    let from = SYSTEMTIME { wYear: d.y as u16, wMonth: d.m as u16, wDay: d.d as u16, wHour: (m / 60) as u16, wMinute: (m % 60) as u16, ..Default::default() };
    let mut to = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &from, &mut to) }.is_err() { return 0 }
    Date { y: to.wYear as i32, m: to.wMonth as u32, d: to.wDay as u32 }.days() * 1440 + to.wHour as i64 * 60 + to.wMinute as i64 - at
}
/// How light it is outside where the user is, 0 at night to 2 by day, in small steps. Without a city it is about right. `hour`: not now but then, on the clock of the user.
pub fn light(he: bool, hour: Option<f32>) -> f32 {
    let city = std::fs::read_to_string(folder().join("city.txt")).ok().and_then(|t| Place::read(&t)).map(|p| (p.lat, p.lon));
    let now = greenwich();
    let year = now - now.rem_euclid(525_960);
    let at = city.unwrap_or_else(|| if he { (32.08, 34.78) } else { (40.0, offset(year).min(offset(year + 262_980)) as f64 / 4.0) });
    let then = match hour { Some(h) => { let m = minutes(); (m - m.rem_euclid(1440) - offset(now)) as f64 + h as f64 * 60.0 } None => now as f64 };
    let v = feast::light(then, at);
    if hour.is_some() { v } else { (v * 12.0).round() / 12.0 }
}

/// A file that only this user of this computer can read.
pub fn locked(name: &str) -> Option<String> { let b = std::fs::read(folder().join(name)).ok()?; String::from_utf8(crate::clip::crypt(&b, false)?).ok() }
pub fn lock(name: &str, text: &str) {
    let to = folder().join(name);
    if text.is_empty() { let _ = std::fs::remove_file(&to); return }
    if let Some(b) = crate::clip::crypt(text.as_bytes(), true) { crate::app::put(&to, &b) }
}
/// The links of the calendars. Whoever has one can read the calendar, so they are never kept open, nor in memory.
fn links() -> Vec<String> { locked("calendars.bin").map_or(vec![], |t| t.lines().filter_map(agenda::link).take(CALENDARS).collect()) }
fn aside(post: Post, f: impl FnOnce() -> Mail + Send + 'static) { let _ = std::thread::Builder::new().name("day".into()).spawn(move || post.send(News::Day(f()))); }

/// Reads all calendars anew. What could not be read stays as it was.
fn read(post: Post, today: i64) {
    aside(post, move || {
        let (mut most, mut good) = (0, true);
        let mut book = locked("meetings.bin").map_or(Book::default(), |t| Book::read(&t));
        let all = links();
        for l in &all {
            let mut r = Reader::new((today - BACK) * 1440, (today + AHEAD) * 1440, &offset);
            let got = crate::update::pull(l, MOST, &mut |b| r.feed(b));
            let new = match got {
                Ok(n) => { most = most.max(n); let c = r.finish(); if c.is_none() { log("calendar: this is none") } c }
                Err(e) => { log(&format!("calendar: {e}")); None }
            };
            good &= new.is_some();
            book.take(agenda::key(l), new, minutes());
        }
        book.only(&all.iter().map(|l| agenda::key(l)).collect::<Vec<_>>());
        lock("meetings.bin", &book.text());
        Mail::Read(most, good)
    });
}

#[derive(Default)]
pub struct Day {
    shown: Option<Page>, minute: i64,
    /// Something is being fetched: calendars, weather, places. When to fetch again, and how often it failed in a row.
    busy: [bool; 3], next: [i64; 2], fails: [usize; 2], again: bool,
    /// All that is known of the calendars is in memory, not only the next days.
    whole: bool,
    say: VecDeque<Say>, said: Vec<(i64, String)>, dry: i64, eve: i64,
    /// The keyboard was taken at this time, by the shortcut or not, and half of a letter that needs two.
    took: Option<f64>, quick: bool, half: u16,
    /// Places to choose from, for the settings: none until somebody asked.
    pub places: Option<Vec<Place>>,
}
impl Day {
    pub fn begin(&mut self, n: &mut Notch, set: &Settings) {
        let d = &mut n.d.kit.diary;
        (d.now, d.mine, d.week) = (minutes(), offset(greenwich()), set.week);
        d.go(d.today());
        self.minute = d.now;
        d.tasks = Tasks::read(&std::fs::read_to_string(folder().join("tasks.txt")).unwrap_or_default());
        d.tasks.clean(d.now);
        d.keys = if set.cal { links().iter().map(|l| agenda::key(l)).collect() } else { vec![] };
        d.place = std::fs::read_to_string(folder().join("city.txt")).ok().and_then(|t| Place::read(&t));
        d.sky = if d.place.is_some() { std::fs::read_to_string(folder().join("weather.txt")).ok().and_then(|t| Sky::read(&t)) } else { None };
        // Not all at once with the start of Windows, when there may be no network yet.
        self.next = [d.now + 1; 2];
        self.load(n, false);
        self.feasts(n, set);
        n.size_up();
    }
    /// What the Hebrew calendar says about the chosen day: the days of rest that come, and the next feast.
    fn feasts(&self, n: &mut Notch, set: &Settings) {
        let d = &mut n.d.kit.diary;
        (d.heb, d.rests) = (set.heb, set.heb && set.rests);
        d.feast = if d.heb { feast::next(d.day, true).map(|f| f.0) } else { None };
        d.rest = d.place.as_ref().filter(|_| d.rests).and_then(|p| {
            let of = |day| feast::rest(day, (p.lat, p.lon), &offset);
            // One that is over makes room for the one after it.
            of(d.day).and_then(|r| if d.day == d.today() && r.to <= d.now { of(r.last + 1) } else { Some(r) })
        });
    }
    /// Takes the meetings from the disk: all of them for the page, or only those that can come up by themselves.
    fn load(&mut self, n: &mut Notch, whole: bool) {
        self.whole = whole;
        let d = &mut n.d.kit.diary;
        if d.keys.is_empty() { d.book = Book::default(); return }
        let mut b = locked("meetings.bin").map_or(Book::default(), |t| Book::read(&t));
        // Of a calendar that is no longer here nothing stays on the disk either, also when it was being read just then.
        if b.cals.iter().any(|c| !d.keys.contains(&c.key)) { b.only(&d.keys); if !self.busy[0] { lock("meetings.bin", &b.text()) } }
        if !whole { let (a, z) = ((d.today() - 1) * 1440, (d.today() + 3) * 1440); b.events.retain(|(_, e)| e.end >= a && e.start < z); b.events.shrink_to_fit() }
        d.book = b;
    }
    fn fetch(&mut self, n: &mut Notch, set: &Settings) {
        let d = &n.d.kit.diary;
        if set.cal && !d.keys.is_empty() && !self.busy[0] && d.now >= self.next[0] { self.busy[0] = true; read(n.post.clone(), d.today()) }
        if set.sky && !self.busy[1] && d.now >= self.next[1] && let Some(p) = &d.place {
            self.busy[1] = true;
            let url = sky::ask_sky(p);
            aside(n.post.clone(), move || Mail::Sky(crate::update::get(&url, 200_000).map_err(|e| log(&format!("weather: {e}"))).ok().and_then(|b| Sky::parse(&String::from_utf8_lossy(&b)))));
        }
    }
    /// Another minute began.
    fn tick(&mut self, n: &mut Notch, set: &Settings) {
        let (at, mine) = (minutes(), offset(greenwich()));
        let d = &mut n.d.kit.diary;
        let new = d.today() != at.div_euclid(1440);
        // Another clock, on a journey: everything is asked for anew, for this clock.
        if d.mine != mine { self.next = [at; 2] }
        (d.now, d.mine, self.minute) = (at, mine, at);
        if new {
            if self.shown != Some(Page::Cal) { d.go(d.today()) }
            if d.tasks.clean(at) { write(&d.tasks) }
            let whole = self.whole;
            self.load(n, whole);
        }
        let d = &mut n.d.kit.diary;
        if set.cal && set.meet { for (_, e) in d.book.due(at) { if !self.said.iter().any(|s| s.0 == e.start && s.1 == e.title) { self.said.push((e.start, e.title.clone())); self.say.push_back(Say::Meet(e.clone())) } } }
        self.said.retain(|s| s.0 > at - 60);
        if set.todo { let due = d.tasks.due(at); if !due.is_empty() { write(&d.tasks); if set.mind { self.say.extend(due.into_iter().map(Say::Mind)) } } }
        if set.sky && set.wet && let Some(s) = &d.sky && at >= self.dry {
            let there = d.there();
            if there - s.at < 150 && let Some((a, b)) = s.rain(there) && a - there <= 40 {
                let t = s.from_now(a).next().map_or(s.t, |h| h.t);
                self.say.push_back(Say::Wet((at + a - there, at + b - there, t)));
                self.dry = (at + b - there + 30).max(at + 120);
            }
        }
        if new || self.shown == Some(Page::Cal) { self.feasts(n, set) }
        let d = &n.d.kit.diary;
        if set.cal && set.heb && set.eve && at >= self.eve && let Some(p) = &d.place && let Some(r) = feast::rest(d.today(), (p.lat, p.lon), &offset) {
            if (1..=30).contains(&(r.from - at)) { self.say.push_back(Say::Eve(r)); self.eve = r.to } else { self.eve = if r.from > at { r.from - 30 } else { r.to } }
        }
        self.fetch(n, set);
        if n.m.is_open() { n.size_up(); n.again() }
    }
    /// Something to say when the island is free. The same thing does not wait twice.
    pub fn say(&mut self, s: Say) { if !self.say.iter().any(|o| std::mem::discriminant(o) == std::mem::discriminant(&s)) { self.say.push_back(s) } }
    /// Says what waits, one after the other, whenever the island is free.
    fn speak(&mut self, n: &mut Notch) {
        if self.say.is_empty() || n.m.is_open() || n.m.hidden || n.m.view.asks() { return }
        let (t, at) = (n.now(), n.d.kit.diary.now);
        let Some(s) = self.say.pop_front() else { return };
        let d = &mut n.d.kit.diary;
        let h = match s {
            // It waited behind a full screen until this was of no use any more.
            Say::Meet(e) if at > e.start + 5 => return,
            Say::Meet(e) => { d.meet = Some(e); Hud::Meet }
            Say::Mind(t) => { if !d.tasks.all.iter().any(|o| o.id == t.id && o.done.is_none()) { return } d.mind = Some(t); Hud::Mind }
            Say::Eve(r) => { if at >= r.from { return } d.eve = Some(r); Hud::Eve }
            Say::Tired(m) => { d.tired = m; Hud::Tired }
            // It waited, and in the meantime they drank.
            Say::Drink => { let w = &n.d.kit.tally.water; if at - w.last < 60 { return } Hud::Drink }
            Say::Wet(w) => { if at > w.0 + 10 { return } d.wet = Some(w); Hud::Wet }
        };
        n.m.hud(h, t);
        n.again();
    }
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        let t = n.now();
        match *e {
            Ev::Beat => if minutes() != self.minute { self.tick(n, set) },
            Ev::Hotkey(KEY_TASK) => if n.d.kit.diary.typing { n.shut() } else {
                n.m.visit(Page::Todo, true, t);
                n.escape(true);
                self.quick = true;
                self.write(n);
            },
            Ev::Tool(a) => self.act(n, set, a),
            Ev::Blur if n.d.kit.diary.typing && n.m.is_open() && self.took.take().is_some_and(|k| t - k < 0.5) => n.focus(true),
            Ev::Blur => if n.d.kit.diary.typing { (n.d.kit.diary.typing, n.m.held) = (false, false); if !n.m.inside && n.m.is_open() { n.shut() } n.again() },
            Ev::Type(c, _) if n.d.kit.diary.typing => {
                let feel = n.feel();
                if n.d.kit.diary.field.typed(c, &mut self.half, || crate::services::pasted(feel)) { n.m.held = true; n.again() }
            }
            Ev::Key(c, ..) if n.d.kit.diary.typing => {
                let f = &mut n.d.kit.diary.field;
                let rtl = f.rtl().unwrap_or(set.rtl);
                match VIRTUAL_KEY(c) {
                    VK_RETURN => return self.add(n, t),
                    VK_ESCAPE => if f.text.is_empty() { return n.shut() } else { f.clear() },
                    VK_LEFT => f.go(if rtl { Go::After } else { Go::Before }),
                    VK_RIGHT => f.go(if rtl { Go::Before } else { Go::After }),
                    VK_HOME => f.go(Go::Home), VK_END => f.go(Go::End), VK_DELETE => f.go(Go::Delete),
                    _ => return,
                }
                n.again();
            }
            _ => {}
        }
    }
    /// Takes the keyboard, to write something to do.
    fn write(&mut self, n: &mut Notch) { (n.d.kit.diary.typing, n.m.held, self.took) = (true, true, Some(n.now())); n.focus(false); n.again() }
    fn add(&mut self, n: &mut Notch, t: f64) {
        let d = &mut n.d.kit.diary;
        if !d.tasks.add(&d.field.text, d.now) { if self.quick { n.shut() } return }
        d.field.clear();
        write(&d.tasks);
        n.size_up();
        // The new one is seen, wherever it went.
        let d = &n.d.kit.diary;
        let id = d.tasks.all.last().map(|t| t.id);
        if let Some(i) = d.tasks.shown(d.now).0.iter().position(|t| Some(t.id) == id) { let most = n.d.kit.limit(Page::Todo); n.d.kit.scroll.tune(0.30, 1.0); n.d.kit.scroll.to((i as f32 * 40.0 - 60.0).clamp(0.0, most)) }
        // By the shortcut it was one thing in the middle of something else: back to it.
        if self.quick { (self.quick, n.d.kit.diary.typing, n.m.held) = (false, false, false); n.unfocus(); n.m.free(); n.m.leave(t + 1.8) }
        // It may go, unless more is written.
        else { n.m.held = false; n.m.leave(t + 3.0) }
        n.again();
    }
    fn act(&mut self, n: &mut Notch, set: &Settings, a: Act) {
        let t = n.now();
        let d = &mut n.d.kit.diary;
        let id = |d: &crate::view::day::Diary, i: u8| d.tasks.shown(d.now).0.get(i as usize).map(|t| t.id);
        let done = |n: &mut Notch| { n.m.inside = false; n.m.close(n.now()); n.again() };
        match a {
            Act::Write => { self.quick = false; self.write(n) }
            Act::Check(i) => if let Some(i) = id(d, i) { d.tasks.check(i, d.now); write(&d.tasks); self.count(n) },
            Act::Erase(i) => if let Some(i) = id(d, i) { d.tasks.remove(i); write(&d.tasks); self.count(n) },
            Act::Did => { if let Some(m) = d.mind.take() { d.tasks.check(m.id, d.now); write(&d.tasks) } done(n) }
            Act::Wait => { if let Some(m) = d.mind.take() { d.tasks.later(m.id, d.now + 10); write(&d.tasks) } done(n) }
            Act::Attend => { let l = d.meet.take().and_then(|e| e.link); done(n); if let Some(l) = l { go(l) } }
            Act::Join(i) => { let l = if i == u16::MAX { d.book.soon(d.now) } else { d.book.on(d.day).get(i as usize).copied() }.and_then(|e| e.1.link.clone()); if let Some(l) = l { n.shut(); go(l) } }
            Act::Day(day) => { d.go(day as i64); d.week = false; self.feasts(n, set); self.turned(n) }
            Act::Month(0) => { d.go(d.today()); self.feasts(n, set); self.turned(n) }
            Act::Month(by) => { let (to, now) = (d.month.month(by as i32), Date::of(d.today())); let far = (to.y - now.y) * 12 + to.m as i32 - now.m as i32; if (-2..=6).contains(&far) { d.month = to; n.again() } }
            Act::Week => { d.week = !d.week; d.turned = Some(d.week); d.go(d.today()); self.feasts(n, set); self.turned(n) }
            _ => {}
        }
        let _ = t;
    }
    fn turned(&mut self, n: &mut Notch) { n.d.kit.scroll = Spring::new(0.0); n.size_up(); n.again() }
    fn count(&mut self, n: &mut Notch) { n.size_up(); let most = n.d.kit.limit(Page::Todo); if n.d.kit.scroll.t > most { n.d.kit.scroll.to(most) } n.again() }

    pub fn run(&mut self, n: &mut Notch, set: &Settings) {
        for m in std::mem::take(&mut n.days) { self.mail(n, set, m) }
        let open = match n.m.view { View::Page(p @ (Page::Cal | Page::Todo | Page::Sky)) if !n.m.hidden => Some(p), _ => None };
        if open != self.shown {
            match self.shown {
                Some(Page::Todo) => { if n.d.kit.diary.typing { (n.d.kit.diary.typing, n.m.held) = (false, false); n.unfocus(); } self.quick = false }
                Some(Page::Cal) => { let d = &mut n.d.kit.diary; d.go(d.today()); d.week = set.week; self.load(n, false); self.feasts(n, set); n.size_up() }
                _ => {}
            }
            self.shown = open;
            if open.is_some() { n.d.kit.scroll = Spring::new(0.0) }
            let at = n.d.kit.diary.now;
            match open {
                // Whoever looks wants it as it is now.
                Some(Page::Cal) => { self.load(n, true); self.feasts(n, set); if n.d.kit.diary.book.cals.iter().any(|c| c.failed || c.ok < at - 5) { self.next[0] = at } self.fetch(n, set); n.size_up(); n.again() }
                Some(Page::Sky) => { let there = n.d.kit.diary.there(); if n.d.kit.diary.sky.as_ref().is_none_or(|s| s.at < there - 20) { self.next[1] = at } self.fetch(n, set) }
                _ => {}
            }
        }
        if self.again && !self.busy[0] { (self.again, self.next[0]) = (false, n.d.kit.diary.now); self.fetch(n, set) }
        self.speak(n);
    }
    fn mail(&mut self, n: &mut Notch, set: &Settings, m: Mail) {
        const WAIT: [i64; 4] = [1, 5, 15, 30];
        let at = n.d.kit.diary.now;
        let mut later = |i: usize, good: bool, usual: i64| { (self.busy[i], self.fails[i]) = (false, if good { 0 } else { self.fails[i] + 1 }); self.next[i] = at + if good { usual } else { WAIT[(self.fails[i] - 1).min(3)] } };
        match m {
            Mail::Read(size, good) => { later(0, good, if size > LARGE { 120 } else { 30 }); if n.d.kit.diary.keys.is_empty() && links().is_empty() { lock("meetings.bin", "") } let whole = self.whole; self.load(n, whole); n.size_up() }
            Mail::Sky(new) => { later(1, new.is_some(), 30); if let Some(s) = new && n.d.kit.diary.place.is_some() { keep("weather.txt", &s.text()); n.d.kit.diary.sky = Some(s); n.size_up() } }
            Mail::Places(p) => { self.busy[2] = false; self.places = Some(p.unwrap_or_default()); return }
        }
        // What was needed to fetch it is of no use until the next time.
        n.tidy();
        if n.m.is_open() { n.again() }
        // Something may be close already.
        if minutes() == self.minute { self.tick(n, set) }
    }

    // ---------- from the settings ----------
    /// A link was pasted. Says why not, if it is of no use.
    pub fn connect(&mut self, n: &mut Notch, set: &Settings, words: &str) -> Option<&'static str> {
        let t = |a: &'static str, b: &'static str| Some(if set.rtl { a } else { b });
        if agenda::page(words) { return t("זה העמוד של היומן. צריך את הכתובת הסודית שלו", "This is the page of the calendar. Its secret address is needed") }
        let Some(l) = agenda::link(words) else { return t("לא העתקת קישור של יומן", "No calendar link was copied") };
        let mut all = links();
        if all.contains(&l) { return t("היומן הזה כבר מחובר", "This calendar is already here") }
        if all.len() >= CALENDARS { return t("יש כבר שישה יומנים", "There are six calendars already") }
        n.d.kit.diary.keys.push(agenda::key(&l));
        all.push(l);
        lock("calendars.bin", &(all.join("\n") + "\n"));
        self.again = true;
        None
    }
    pub fn part(&mut self, n: &mut Notch, i: usize) {
        let mut all = links();
        if i >= all.len() { return }
        all.remove(i);
        lock("calendars.bin", &if all.is_empty() { String::new() } else { all.join("\n") + "\n" });
        let d = &mut n.d.kit.diary;
        d.keys = all.iter().map(|l| agenda::key(l)).collect();
        if all.is_empty() { lock("meetings.bin", "") }
        let whole = self.whole;
        self.load(n, whole);
        n.size_up();
    }
    pub fn searching(&self) -> bool { self.busy[2] }
    /// The forecast could not be read, last time.
    pub fn dim(&self) -> bool { self.fails[1] > 0 }
    pub fn search(&mut self, n: &Notch, set: &Settings, words: &str) {
        if words.trim().is_empty() || self.busy[2] { return }
        (self.busy[2], self.places) = (true, None);
        let url = sky::ask_place(words.trim(), set.rtl);
        aside(n.post.clone(), move || Mail::Places(crate::update::get(&url, 100_000).map_err(|e| log(&format!("places: {e}"))).ok().and_then(|b| sky::places(&String::from_utf8_lossy(&b)))));
    }
    pub fn settle(&mut self, n: &mut Notch, set: &Settings, i: usize) {
        let Some(p) = self.places.take().and_then(|mut l| (i < l.len()).then(|| l.swap_remove(i))) else { return };
        keep("city.txt", &p.text());
        let _ = std::fs::remove_file(folder().join("weather.txt"));
        let d = &mut n.d.kit.diary;
        (d.place, d.sky, self.dry, self.eve) = (Some(p), None, 0, 0);
        self.next[1] = d.now;
        self.feasts(n, set);
        self.fetch(n, set);
        n.size_up();
    }
    /// The settings changed while it runs.
    pub fn choose(&mut self, n: &mut Notch, set: &Settings) {
        let d = &mut n.d.kit.diary;
        d.week = set.week;
        d.keys = if set.cal { links().iter().map(|l| agenda::key(l)).collect() } else { vec![] };
        let whole = self.whole;
        self.load(n, whole);
        self.feasts(n, set);
        self.fetch(n, set);
        n.size_up();
    }
}
fn write(t: &Tasks) { keep("tasks.txt", &t.text()) }
/// Opens the meeting. Asked once more whether it is one: the link came from outside.
fn go(link: String) {
    if !joinable(&link) { return }
    let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); crate::app::launch(&HSTRING::from(link)); CoUninitialize(); });
}
