//! Cups of water at one side, and what was spent this month at the other.
use super::*;
use noon::field::Field;
use noon::purse::{KINDS, NAMES, Water, read, sum};

const TOP: f32 = 54.0;
const PAD: f32 = 18.0;
const SOFT_INK: Rgba = hex(0xc3c6cf, 1.0);
/// How wide the water is next to the money, and how high they are together.
const SEA: f32 = 212.0;
const HIGH: f32 = 252.0;

pub struct Tally {
    pub water: Water, pub goal: u8,
    /// Which of the two are wanted.
    pub has: (bool, bool),
    /// This month by its kinds, and the one before it altogether.
    pub sums: [i64; KINDS], pub before: i64,
    pub field: Field, pub typing: bool,
    /// What was written last, as long as the page is open: it can be taken back, or moved to another kind.
    pub last: Option<(String, i64, u8)>,
    /// The kind of what stands in the field now.
    pub guess: u8, pub sign: String,
    /// Enter came before a number did.
    pub how_much: bool,
    /// How high the water stands, from 0 to 1.
    pub level: Spring,
}
impl Default for Tally { fn default() -> Self { Self { water: Water::default(), goal: 8, has: (false, false), sums: [0; KINDS], before: 0, field: Field::default(), typing: false, last: None, guess: 0, how_much: false, sign: "₪".into(), level: Spring::new(0.0) } } }
impl Tally {
    pub fn size(&self) -> (f32, f32) { (680.0, TOP + if self.has.1 { HIGH } else { 142.0 } + PAD) }
    pub fn part(&self) -> f32 { (self.water.cups as f32 / self.goal.max(1) as f32).min(1.0) }
    pub fn money(&self, cents: i64) -> String { format!("\u{2066}{}{}\u{2069}", self.sign, sum(cents)) }
}
/// How many are still to be drunk.
fn left(n: u8, he: bool) -> String { match (n, he) { (0, true) => "השלמת את היום, יפה".into(), (0, _) => "That is all for today, well done".into(), (1, true) => "נשארה כוס אחת".into(), (1, _) => "One cup to go".into(), (n, true) => format!("נשארו {n} כוסות"), (n, _) => format!("{n} cups to go") } }

impl Ctx<'_> {
    pub(super) fn tally(&mut self) {
        let (t, all) = (&self.d.kit.tally, self.w - 2.0 * PAD);
        match t.has {
            (true, true) => { self.sea(PAD, SEA, HIGH); self.money(PAD + SEA + 12.0, all - SEA - 12.0) }
            (_, true) => self.money(PAD, all),
            _ => self.sea(PAD, all, 142.0),
        }
    }
    fn sea(&mut self, a: f32, w: f32, h: f32) {
        let (rtl, x, y) = (self.m.rtl, self.x(a, w), TOP);
        self.piece(How::Rise, x + w / 2.0, y + h / 2.0, |c| {
            let t = &c.d.kit.tally;
            let (v, cups, goal) = (t.level.v.clamp(0.0, 1.03), t.water.cups, t.goal);
            c.g.tile(x, y, w, h, 20.0, white(0.07));
            if v > 0.005 {
                // The crests move along while the water rises, and stand still when it does.
                let (r, top) = (20.0f32, y + h - (h + 4.0) * v);
                let n = (w / 50.0).round().max(2.0);
                let (one, shift) = (w / n, (v * 9.0).fract());
                let deep = |at: f32| { // Inside the round corners.
                    let k = (y + r - at).max(0.0).min(r).max((at - (y + h - r)).max(0.0).min(r)); r - (r * r - k * k).max(0.0).sqrt() };
                // The wave from the left, down the right side, along the bottom and up the left one.
                let mut all: Vec<(f32, f32)> = vec![];
                let steps = (w / 3.0) as usize;
                for i in 0..=steps {
                    let px = i as f32 * w / steps as f32;
                    let wave = ((px / one + shift) * std::f32::consts::TAU).cos() * 2.6 * (1.0 - (2.0 * v - 1.0).abs().powi(8));
                    let py = (top + wave).clamp(y, y + h);
                    let edge = deep(py);
                    all.push((px.clamp(edge, w - edge), py));
                }
                let side = |from: f32| -> Vec<(f32, f32)> { (0..=20).map(|i| y + r * (1.0 - (i as f32 / 20.0 * std::f32::consts::FRAC_PI_2).sin())).rev().chain((0..=20).map(|i| y + h - r + r * (i as f32 / 20.0 * std::f32::consts::FRAC_PI_2).sin())).filter(|at| *at > from).map(|at| (deep(at), at)).collect() };
                let (left, right) = (all[0].1, all[steps].1);
                all.extend(side(right).into_iter().map(|p| (w - p.0, p.1)));
                all.extend(side(left).into_iter().rev());
                let mut line: Vec<_> = all.into_iter().enumerate().map(|(i, p)| { let p = (x + p.0, p.1); if i == 0 { shape::Seg::M(p) } else { shape::Seg::L(p) } }).collect();
                line.push(shape::Seg::Z);
                c.g.shade(&line, (x, top), (x, y + h), hex(0x2f8fe0, 1.0), hex(0x1c4fa8, 1.0));
            }
            let s = c.start(&cups.to_string(), a + 16.0, y + 31.0, 44.0, 700, WHITE, 80.0);
            c.start(&if rtl { format!("מתוך {goal} כוסות") } else { format!("of {goal} cups") }, a + 16.0 + s + 8.0, y + 38.0, 17.0, 600, WHITE, w - 40.0 - s);
            c.start(&left(goal.saturating_sub(cups), rtl), a + 16.0, y + 66.0, 14.5, 600, WHITE, w - 28.0);
        });
        let word = if rtl { "שתיתי כוס" } else { "A cup" };
        let l = self.g.width(word, 14.0, 700) + 50.0;
        let cy = y + h - 34.0;
        self.pill(Some("plus"), word, self.w - a - 14.0 - l, cy, 40.0, true, Act::Cup(true));
        if self.d.kit.tally.water.cups > 0 { let cx = self.x(a + 14.0 + l + 9.0, 40.0) + 20.0; self.piece(How::Pop, cx, cy, |c| { c.g.dot(cx, cy, 20.0, white(if c.d.hover == Some(Act::Cup(false)) { 0.34 } else { 0.22 })); c.g.icon("minus", cx - 8.0, cy - 8.0, 16.0, WHITE, false); c.hit(cx - 22.0, cy - 25.0, 47.0, 50.0, Act::Cup(false)) }) }
    }
    fn money(&mut self, a: f32, w: f32) {
        let (rtl, x, y) = (self.m.rtl, self.x(a, w), TOP);
        self.piece(How::Rise, x + w / 2.0, y + HIGH / 2.0, |c| {
            let t = &c.d.kit.tally;
            c.g.tile(x, y, w, HIGH, 20.0, white(0.07));
            // What for and how much, in one line; what was understood of it shows at once.
            let (b, l, cy) = (a + 12.0, w - 24.0, y + 32.0);
            let bx = c.x(b, l);
            c.g.bar(bx, cy - 20.0, l, 40.0, 14.0, white(if c.d.hover == Some(Act::Spend) || t.typing { 0.13 } else { 0.1 }));
            if t.typing { c.g.frame(bx + 1.0, cy - 19.0, l - 2.0, 38.0, 13.0, 2.0, GREEN) }
            c.g.icon("wallet", c.x(b + 12.0, 18.0), cy - 9.0, 18.0, MUTE, false);
            let mut room = l - 42.0 - 12.0;
            if let Some((_, n)) = read(&t.field.text) { room -= c.chip(NAMES[t.guess as usize].2, &t.money(n), c.w - a - w + 12.0 + 8.0, cy, (fade(GREEN, 0.2), hex(0x9be8b8, 1.0))) + 8.0 }
            else if t.how_much { room -= c.chip("wallet", if rtl { "כמה זה עלה?" } else { "How much was it?" }, c.w - a - w + 12.0 + 8.0, cy, (hex(0xff9a62, 0.22), hex(0xffc9a3, 1.0))) + 8.0 }
            let tx = c.x(b + 40.0, room);
            c.line(&t.field, tx, cy, room, 15.5, t.typing, if rtl { "על מה וכמה, למשל: קפה 18" } else { "What for and how much, like: coffee 18" });
            c.hit(bx, cy - 20.0, l, 40.0, Act::Spend);
            // The month.
            let cy = y + 74.0;
            let s = c.start(&t.money(t.sums.iter().sum()), a + 14.0, cy, 25.0, 700, WHITE, 220.0);
            let s = s + 8.0 + c.start(if rtl { "החודש" } else { "this month" }, a + 14.0 + s + 8.0, cy + 3.0, 14.5, 500, MUTE, 100.0);
            let end = c.w - a - w + 14.0;
            if t.last.is_none() && t.before > 0 { c.end(&format!("{} {}", if rtl { "בחודש שעבר" } else { "last month" }, t.money(t.before)), end, cy + 3.0, 13.5, 500, MUTE); }
            let _ = s;
            let most = t.sums.iter().copied().max().unwrap_or(0).max(1) as f32;
            for (i, (he, en, icon)) in NAMES.into_iter().enumerate() {
                let (act, cy) = (Act::Kind(i as u8), y + 112.0 + i as f32 * 28.0);
                let to = t.last.as_ref().is_some_and(|l| l.2 != i as u8);
                let (over, mine) = (to && c.d.hover == Some(act), t.last.as_ref().is_some_and(|l| l.2 == i as u8));
                if over { c.g.tile(c.x(a + 6.0, w - 12.0), cy - 14.0, w - 12.0, 28.0, 10.0, white(0.08)) }
                c.g.icon(icon, c.x(a + 14.0, 16.0), cy - 8.0, 16.0, if mine { GREEN } else { MUTE }, false);
                c.start(if rtl { he } else { en }, a + 40.0, cy, 14.5, 600, INK, 108.0);
                let n = if over { if rtl { "להעביר לכאן" } else { "Move here" }.to_string() } else { t.money(t.sums[i]) };
                c.end(&n, end, cy, 14.0, 600, if over { GREEN } else if t.sums[i] == 0 { MUTE } else { SOFT_INK });
                let (from, all) = (a + 152.0, w - 152.0 - 108.0);
                let part = (all * t.sums[i] as f32 / most).max(if t.sums[i] > 0 { 6.0 } else { 0.0 });
                c.g.bar(c.x(from, all), cy - 3.5, all, 7.0, 3.5, white(0.07));
                if part > 0.0 { c.g.bar(c.x(from, part), cy - 3.5, part, 7.0, 3.5, GREEN) }
                if to { c.hit(c.x(a + 6.0, w - 12.0), cy - 14.0, w - 12.0, 28.0, act) }
            }
        });
        if self.d.kit.tally.last.is_some() { self.pill(Some("undo-2"), if rtl { "בטל אחרונה" } else { "Undo" }, self.w - a - w + 12.0, y + 74.0, 30.0, false, Act::Unspend); }
    }
    /// It has been a while since the last cup.
    pub(super) fn thirst(&mut self) {
        let (rtl, t) = (self.m.rtl, &self.d.kit.tally);
        let sub = left(t.goal.saturating_sub(t.water.cups), rtl);
        let l = self.pill(Some("plus"), if rtl { "שתיתי" } else { "Done" }, 16.0, 41.0, 36.0, true, Act::Drunk);
        self.tell("droplets", hex(0x8fc3ff, 1.0), 16.0 + l, if rtl { "זמן לכוס מים" } else { "Time for some water" }, "", &[&sub]);
    }
}
