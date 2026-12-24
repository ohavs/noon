//! The page of the day in front of the screen, and of how busy the computer is.
use super::*;
use crate::load::{Heavy, Sample};
use crate::used::{LONG, SHOWN};
use noon::usage::{DAY, HOUR, Usage, sat, words};
use std::collections::VecDeque;

const TOP: f32 = 54.0;
const PAD: f32 = 18.0;
const SOFT_INK: Rgba = hex(0xc3c6cf, 1.0);
const BLUE: u32 = 0x6aa8ff;

#[derive(Default)]
pub struct Used {
    pub usage: Usage,
    /// The clock of the user in seconds; which of the two sides are wanted; and whether it is the second one that shows.
    pub now: i64, pub has: (bool, bool), pub load: bool,
    /// The last seconds of the load, and what takes the most memory.
    pub past: VecDeque<Sample>, pub heavy: Vec<Heavy>,
}
impl Used { pub fn size(&self) -> (f32, f32) { (690.0, if self.load { 278.0 } else { 292.0 }) } }

fn hm(s: u32) -> String { format!("{}:{:02}", s / 3600, s / 60 % 60) }
fn gb(b: u64) -> String { let v = b as f64 / (1u64 << 30) as f64; if v < 1.0 { format!("{:.0}", b as f64 / (1u64 << 20) as f64) } else { format!("{v:.1}") } }
/// A number a person can read at a glance.
fn round(v: f32) -> String { if v > 0.05 && v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") } }

impl Ctx<'_> {
    pub(super) fn used(&mut self) {
        let (rtl, load, has) = (self.m.rtl, self.d.kit.used.load, self.d.kit.used.has);
        if has.0 && has.1 { let (a, b) = if rtl { ("זמן מסך", "המחשב") } else { ("Screen time", "Computer") }; self.segment(16.0, &[(a, Act::Usage(false), !load), (b, Act::Usage(true), load)]); }
        if load { self.gauges() } else { self.screen() }
    }
    /// The picture of a program, or a letter until there is one.
    fn mark(&self, path: &str, name: &str, x: f32, y: f32, s: f32) {
        match self.d.kit.signs.iter().find(|g| g.0 == path).and_then(|g| g.1.as_ref()) {
            Some(b) => self.g.image(b, x, y, s, s),
            None => { self.g.tile(x, y, s, s, s * 0.31, hex(noon::toast::colour(path), 1.0)); if let Some(l) = name.chars().find(|c| c.is_alphanumeric()) { self.g.text(&l.to_uppercase().to_string(), x + s / 2.0, y + s / 2.0, s * 0.48, 700, WHITE, At::Mid, s); } }
        }
    }
    fn screen(&mut self) {
        let (rtl, u) = (self.m.rtl, &self.d.kit.used);
        let (today, at) = (u.now.div_euclid(DAY), u.now.rem_euclid(DAY));
        let hours = u.usage.day(today).map_or([0; 24], |d| d.hours);
        let all: u32 = hours.iter().sum();
        let hot = if let Some(Act::Hour(h)) = self.d.hover { Some(h as usize) } else { None };
        // The day so far.
        let more = u.usage.more(u.now).map(|m| m / 60);
        let wide = 300.0;
        let x = self.x(PAD, wide);
        self.piece(How::Rise, x + wide / 2.0, TOP + 34.0, |c| {
            let (big, unit) = if all < HOUR as u32 { ((all / 60).to_string(), if rtl { "דקות היום" } else { "minutes today" }) } else { (hm(all), if rtl { "שעות היום" } else { "hours today" }) };
            let l = c.start(&big, PAD, TOP + 22.0, 44.0, 700, WHITE, 160.0);
            c.start(unit, PAD + l + 9.0, TOP + 31.0, 17.0, 600, INK, 130.0);
            let line = match (hot, more) {
                (Some(h), _) => { let m = hours[h] as i64 / 60; let a = if rtl { format!("בין {h}:00 ל-{}:00", (h + 1) % 24) } else { format!("{h}:00 to {}:00", (h + 1) % 24) }; format!("{a} · {}", if m == 0 { if rtl { "בלי מסך" } else { "no screen" }.into() } else { words(m, rtl) }) }
                (_, None) => if rtl { "מחר אפשר יהיה להשוות" } else { "Tomorrow there is a day to compare with" }.into(),
                (_, Some(m)) if m.abs() < 5 => if rtl { "כמו אתמול בשעה הזאת" } else { "The same as yesterday at this time" }.into(),
                (_, Some(m)) => { let w = words(m.abs(), rtl); match (m > 0, rtl) { (true, true) => format!("{w} יותר מאתמול בשעה הזאת"), (_, true) => format!("{w} פחות מאתמול בשעה הזאת"), (more, _) => { let mut w = sat(m.abs(), false); w += if more { " more than yesterday by now" } else { " less than yesterday by now" }; w } } }
            };
            c.start(&line, PAD, TOP + 58.0, 14.0, 500, if hot.is_some() { SOFT_INK } else { MUTE }, wide);
        });
        // Hour by hour, from the left as every clock and chart goes.
        let first = hours.iter().position(|h| *h > 0).unwrap_or(6).min(6);
        let last = hours.iter().rposition(|h| *h > 0).unwrap_or(0).max((at / HOUR) as usize).max(20).min(23);
        let n = last - first + 1;
        let (y, h) = (TOP + 82.0, 96.0);
        self.piece(How::Rise, x + wide / 2.0, y + h / 2.0, |c| {
            let step = (wide + 3.0) / n as f32;
            for i in 0..n {
                let (hour, bx, w) = (first + i, x + i as f32 * step, step - 3.0);
                let v = hours[hour] as f32 / HOUR as f32;
                let on = hot.is_none_or(|o| o == hour);
                let t = (h * v).max(2.0);
                c.g.bar(bx, y + h - t, w, t, (w / 2.0).min(4.0).min(t / 2.0), if v == 0.0 { white(0.16) } else { hex(BLUE, if on { 1.0 } else { 0.4 }) });
                c.hit(bx - 1.5, y - 4.0, step, h + 26.0, Act::Hour(hour as u8));
            }
            c.g.bar(x, y + h + 4.0, wide, 1.0, 0.0, white(0.12));
            for k in 0..4 { let i = (k * (n - 1) + 1) / 3; c.g.text(&(first + i).to_string(), x + i as f32 * step + (step - 3.0) / 2.0, y + h + 18.0, 12.5, 500, MUTE, At::Mid, 30.0); }
        });
        // The programs.
        let u = &self.d.kit.used;
        let top: Vec<(String, String, u32)> = u.usage.top(today).into_iter().filter(|a| a.1 >= 60).take(SHOWN).map(|(i, s)| { let a = &u.usage.apps[i]; (a.path.clone(), if a.name.is_empty() { noon::voices::program("", &a.path) } else { a.name.clone() }, s) }).collect();
        let a = PAD + wide + 28.0;
        let w = self.w - a - PAD;
        if top.is_empty() { let (cx, cy) = (self.x(a, w) + w / 2.0, TOP + 100.0); return self.piece(How::Rise, cx, cy, |c| { c.g.icon("gauge", cx - 13.0, cy - 30.0, 26.0, white(0.42), false); c.g.text(if rtl { "התוכנות יופיעו כאן בעוד רגע" } else { "The programs come here in a moment" }, cx, cy + 14.0, 14.5, 500, MUTE, At::Mid, w); }) }
        let most = top[0].2.max(1) as f32;
        for (i, (path, name, s)) in top.into_iter().enumerate() {
            let y = TOP + i as f32 * 44.5;
            let x = self.x(a, w);
            self.piece(How::Rise, x + w / 2.0, y + 18.0, |c| {
                c.mark(&path, &name, c.x(a, 32.0), y + 2.0, 32.0);
                let (b, l) = (a + 43.0, w - 43.0);
                c.start(&name, b, y + 11.0, 14.5, 600, INK, l - 60.0);
                c.end(&hm(s), PAD, y + 11.0, 14.0, 600, SOFT_INK);
                let (bx, t) = (c.x(b, l), (l * s as f32 / most).max(6.0));
                c.g.bar(bx, y + 25.0, l, 6.0, 3.0, white(0.07));
                c.g.bar(if rtl { bx + l - t } else { bx }, y + 25.0, t, 6.0, 3.0, hex(BLUE, 1.0));
            });
        }
    }
    fn gauges(&mut self) {
        let (rtl, u) = (self.m.rtl, &self.d.kit.used);
        let (past, heavy): (Vec<Sample>, Vec<Heavy>) = (u.past.iter().copied().collect(), u.heavy.clone());
        let last = past.last().copied().unwrap_or_default();
        let w = (self.w - 2.0 * PAD - 30.0) / 4.0;
        let hot = if let Some(Act::Gauge(t, i)) = self.d.hover { Some((t as usize, i as usize)) } else { None };
        for t in 0..4 {
            let (a, y, h) = (PAD + t as f32 * (w + 10.0), TOP, 144.0);
            let x = self.x(a, w);
            let past = &past;
            self.piece(How::Rise, x + w / 2.0, y + h / 2.0, |c| {
                let of = |s: &Sample| [s.cpu, s.used as f32 / (1u64 << 30) as f32, s.disk / (1u64 << 20) as f32, s.net / 1e6][t];
                let (icon, name) = [("cpu", if rtl { "מעבד" } else { "Processor" }), ("memory-stick", if rtl { "זיכרון" } else { "Memory" }), ("hard-drive", if rtl { "דיסק" } else { "Disk" }), ("wifi", if rtl { "רשת" } else { "Network" })][t];
                c.g.tile(x, y, w, h, 20.0, white(0.07));
                c.g.icon(icon, c.x(a + 13.0, 16.0), y + 13.0, 16.0, SOFT_INK, false);
                c.start(name, a + 36.0, y + 21.0, 14.0, 600, SOFT_INK, w - 46.0);
                // The newest is at the right, and what was before comes in from there.
                let place = |i: usize| x + (LONG - past.len() + i) as f32 / (LONG - 1) as f32 * w;
                let over = hot.filter(|o| o.0 == t).and_then(|o| (o.1 + past.len()).checked_sub(LONG)).filter(|i| *i < past.len());
                let v = over.map_or(of(&last), |i| of(&past[i]));
                let (num, unit) = match t { 0 => (format!("{v:.0}%"), ""), 1 => (format!("{v:.1}"), "GB"), 2 => (round(v), if rtl { "\u{200f}MB לשנייה" } else { "MB/s" }), _ => (round(v), if rtl { "\u{200f}Mb לשנייה" } else { "Mb/s" }) };
                if !past.is_empty() {
                    let l = c.start(&num, a + 13.0, y + 49.0, 26.0, 700, WHITE, w - 20.0);
                    if !unit.is_empty() { c.start(unit, a + 13.0 + l + 6.0, y + 53.0, 12.5, 500, MUTE, w - 20.0 - l); }
                }
                let sub = match over { Some(i) if i + 1 < past.len() => { let n = past.len() - 1 - i; match (n, rtl) { (1, true) => "לפני שנייה".into(), (_, true) => format!("לפני {n} שניות"), (1, _) => "a second ago".into(), _ => format!("{n} seconds ago") } } _ if t == 1 && last.all > 0 => format!("{} {:.0}", if rtl { "מתוך" } else { "of" }, last.all as f32 / (1u64 << 30) as f32), _ => String::new() };
                if !sub.is_empty() { c.start(&sub, a + 13.0, y + 73.0, 12.5, 500, MUTE, w - 20.0); }
                if past.len() > 1 {
                    let most = match t { 0 => 100.0, 1 => (last.all as f32 / (1u64 << 30) as f32).max(1.0), _ => past.iter().map(&of).fold(0.0, f32::max).max(if t == 2 { 4.0 } else { 2.0 }) * 1.15 };
                    let (low, r) = (y + h - 20.0, 20.0);
                    let at = |i: usize| (place(i), low - (of(&past[i]) / most).clamp(0.0, 1.0) * 40.0);
                    let line: Vec<_> = (0..past.len()).map(|i| if i == 0 { shape::Seg::M(at(i)) } else { shape::Seg::L(at(i)) }).collect();
                    let mut under = line.clone();
                    let left = at(0).0;
                    under.extend([shape::Seg::L((x + w, low)), shape::Seg::A((r, r), 0.0, false, true, (x + w - r, y + h)), shape::Seg::L((left.max(x + r), y + h))]);
                    if left < x + r { under.extend([shape::Seg::A((r, r), 0.0, false, true, (x, low))]) }
                    under.push(shape::Seg::Z);
                    c.g.fill(&under, hex(BLUE, 0.2));
                    c.g.stroke(&line, hex(BLUE, 1.0), 2.0);
                    if let Some(i) = over { let p = at(i); c.g.bar(p.0 - 0.75, y + 82.0, 1.5, h - 84.0, 0.0, white(0.35)); c.g.dot(p.0, p.1, 4.0, WHITE) }
                }
                let one = w / LONG as f32;
                for i in 0..LONG { c.hit(x + i as f32 * one, y, one, h, Act::Gauge(t as u8, i as u8)) }
            });
        }
        if heavy.is_empty() { return }
        let (y, h) = (TOP + 154.0, 44.0);
        let word = if rtl { "הכי כבדות" } else { "Heaviest" };
        let l = self.g.width(word, 14.0, 500) + 12.0;
        let x = self.x(PAD, l);
        self.piece(How::Rise, x + l / 2.0, y + h / 2.0, |c| { c.start(word, PAD, y + h / 2.0, 14.0, 500, MUTE, l); });
        let w = (self.w - 2.0 * PAD - l - 16.0) / 3.0;
        for (i, (path, name, n)) in heavy.into_iter().enumerate() {
            let a = PAD + l + i as f32 * (w + 8.0);
            let x = self.x(a, w);
            self.piece(How::Rise, x + w / 2.0, y + h / 2.0, |c| {
                c.g.tile(x, y, w, h, 15.0, white(0.07));
                c.mark(&path, &name, c.x(a + 7.0, 30.0), y + 7.0, 30.0);
                let size = format!("{} {}", gb(n), if n < 1 << 30 { "MB" } else { "GB" });
                c.start(&name, a + 45.0, y + 15.0, 13.5, 600, INK, w - 54.0);
                c.start(&size, a + 45.0, y + 31.0, 12.5, 500, MUTE, w - 54.0);
            });
        }
    }
}
