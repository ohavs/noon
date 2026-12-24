//! The widgets on the desktop: which there are, how large, and where. All sizes are in units of the screen; the place to put them is the screen without its taskbar.

/// One side of a small one, the gap between two, and the margin of the screen.
pub const U: f32 = 150.0;
pub const GAP: f32 = 14.0;
pub const EDGE: f32 = 24.0;
/// How near something has to come to be pulled in.
const NEAR: f32 = 9.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind { Clock, Date, Sky, Next, Todo, Song, Focus, Power }
pub const KINDS: [Kind; 8] = [Kind::Clock, Kind::Date, Kind::Sky, Kind::Next, Kind::Todo, Kind::Song, Kind::Focus, Kind::Power];
impl Kind {
    pub fn id(self) -> &'static str { ["clock", "date", "weather", "meetings", "tasks", "music", "focus", "batteries"][self as usize] }
    pub fn icon(self) -> &'static str { ["clock", "calendar-days", "cloud-sun", "video", "list-todo", "music", "timer", "battery"][self as usize] }
    pub fn name(self, he: bool) -> &'static str { let n = [("שעון", "Clock"), ("תאריך", "Date"), ("מזג אוויר", "Weather"), ("פגישות", "Meetings"), ("משימות", "Tasks"), ("מוזיקה", "Music"), ("מיקוד", "Focus"), ("סוללות", "Batteries")][self as usize]; if he { n.0 } else { n.1 } }
}

/// Left, top, width, height.
pub type Box4 = [f32; 4];
pub type Area = (f32, f32);
fn meet(a: &Box4, b: &Box4) -> bool { a[0] < b[0] + b[2] - 0.5 && b[0] < a[0] + a[2] - 0.5 && a[1] < b[1] + b[3] - 0.5 && b[1] < a[1] + a[3] - 0.5 }
fn inside(a: &Box4, s: Area) -> bool { a[0] >= -0.5 && a[1] >= -0.5 && a[0] + a[2] <= s.0 + 0.5 && a[1] + a[3] <= s.1 + 0.5 }

/// Where one stands: how far from the nearer edges, so that it keeps its corner when the screen changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot { pub right: bool, pub x: f32, pub low: bool, pub y: f32 }
impl Spot {
    fn of(b: &Box4, s: Area) -> Self {
        let (r, l) = (s.0 - b[0] - b[2], s.1 - b[1] - b[3]);
        Self { right: r < b[0], x: r.min(b[0]).round(), low: l < b[1], y: l.min(b[1]).round() }
    }
    fn at(&self, (w, h): (f32, f32), s: Area) -> Box4 {
        let x = if self.right { s.0 - self.x - w } else { self.x };
        let y = if self.low { s.1 - self.y - h } else { self.y };
        [x.min(s.0 - w).max(0.0), y.min(s.1 - h).max(0.0), w, h]
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Widget { pub kind: Kind, pub on: bool, pub big: bool, pub at: Option<Spot> }
impl Widget { pub fn size(&self) -> (f32, f32) { (if self.big { U * 2.0 + GAP } else { U }, U) } }

/// All of them, in the order in which they came. `was`: how everything stood before one grew and moved the others aside, for when it shrinks again.
#[derive(Clone, PartialEq, Debug)]
pub struct Board { pub all: Vec<Widget>, was: Option<(Kind, Vec<Widget>)> }
impl Default for Board {
    fn default() -> Self {
        let first = [(Kind::Date, false), (Kind::Sky, true), (Kind::Next, false), (Kind::Todo, true), (Kind::Song, false)];
        let more = [(Kind::Clock, false), (Kind::Focus, false), (Kind::Power, true)];
        Self { all: first.iter().map(|k| (k, true)).chain(more.iter().map(|k| (k, false))).map(|(k, on)| Widget { kind: k.0, on, big: k.1, at: None }).collect(), was: None }
    }
}
impl Board {
    pub fn read(text: &str) -> Self {
        let mut all: Vec<Widget> = vec![];
        for l in text.lines() {
            let p: Vec<&str> = l.split(' ').collect();
            let Some(kind) = p.first().and_then(|k| KINDS.into_iter().find(|w| w.id() == *k)) else { continue };
            if all.iter().any(|w| w.kind == kind) || p.len() < 3 { continue }
            let side = |i: usize, far: &str| Some((*p.get(i)? == far, p.get(i + 1)?.parse::<f32>().ok().filter(|v| (0.0..=20_000.0).contains(v))?));
            let at = side(3, "right").zip(side(5, "bottom")).map(|((right, x), (low, y))| Spot { right, x, low, y });
            all.push(Widget { kind, on: p[1] == "on", big: p[2] == "large", at });
        }
        if all.is_empty() { return Self::default() }
        for w in Self::default().all { if !all.iter().any(|a| a.kind == w.kind) { all.push(Widget { on: false, ..w }) } }
        Self { all, was: None }
    }
    pub fn text(&self) -> String {
        self.all.iter().map(|w| {
            let at = w.at.map_or(String::new(), |s| format!(" {} {} {} {}", if s.right { "right" } else { "left" }, s.x, if s.low { "bottom" } else { "top" }, s.y));
            format!("{} {} {}{at}\n", w.kind.id(), if w.on { "on" } else { "off" }, if w.big { "large" } else { "small" })
        }).collect()
    }
    pub fn get(&self, k: Kind) -> &Widget { self.all.iter().find(|w| w.kind == k).unwrap() }
    fn mine(&mut self, k: Kind) -> &mut Widget { self.all.iter_mut().find(|w| w.kind == k).unwrap() }
    /// Where those that are on stand. The ones nobody moved fill the lowest rows, beginning at the `right` or the left.
    pub fn places(&self, s: Area, right: bool) -> Vec<(Kind, Box4)> {
        let mut out: Vec<(Kind, Box4)> = vec![];
        for w in self.all.iter().filter(|w| w.on) {
            let Some(p) = w.at else { continue };
            let b = p.at(w.size(), s);
            let others: Vec<Box4> = out.iter().map(|o| o.1).collect();
            let (x, y) = settle(b, &others, s);
            out.push((w.kind, [x, y, b[2], b[3]]));
        }
        let step = U + GAP;
        let cols = (((s.0 - EDGE * 2.0 + GAP) / step) as usize).max(1);
        for w in self.all.iter().filter(|w| w.on && w.at.is_none()) {
            let ((bw, bh), n) = (w.size(), 1 + w.big as usize);
            let free = (0..cols * 40).filter(|i| i % cols + n <= cols).map(|i| {
                let (x, y) = (EDGE + (i % cols) as f32 * step, s.1 - EDGE - U - (i / cols) as f32 * step);
                [if right { s.0 - x - bw } else { x }, y, bw, bh]
            }).find(|b| inside(b, s) && !out.iter().any(|o| meet(&o.1, b)));
            let b = free.unwrap_or_else(|| { let others: Vec<Box4> = out.iter().map(|o| o.1).collect(); let b = [EDGE, EDGE, bw, bh]; let (x, y) = settle(b, &others, s); [x, y, bw, bh] });
            out.push((w.kind, b));
        }
        out
    }
    /// Shows one or hides it. Whoever comes back comes last.
    pub fn turn(&mut self, k: Kind) {
        self.was = None;
        let w = self.mine(k);
        w.on = !w.on;
        if w.on { let w = *w; self.all.retain(|a| a.kind != k); self.all.push(w) }
    }
    /// One was moved to here. From now on every one of them stays where it is.
    pub fn put(&mut self, k: Kind, (x, y): (f32, f32), s: Area, right: bool) {
        self.was = None;
        let all = self.places(s, right);
        let (w, h) = self.get(k).size();
        let others: Vec<Box4> = all.iter().filter(|a| a.0 != k).map(|a| a.1).collect();
        let (x, y) = settle([x, y, w, h], &others, s);
        for (o, b) in all { let b = if o == k { [x, y, w, h] } else { b }; self.mine(o).at = Some(Spot::of(&b, s)) }
    }
    /// The other size. One that was put somewhere stays there, and its neighbours make room; where that is not possible it goes to the nearest place that is free.
    pub fn grow(&mut self, k: Kind, s: Area, right: bool) {
        if let Some((_, was)) = self.was.take_if(|w| w.0 == k) { self.all = was; self.was = None; return }
        let (old, was) = (self.places(s, right), self.all.clone());
        self.was = None;
        let w = self.mine(k);
        w.big = !w.big;
        let Some(p) = w.at else { return };
        let (b, now) = (p.at(w.size(), s), old.iter().find(|o| o.0 == k).map_or(p.at(w.size(), s), |o| o.1));
        let others: Vec<(Kind, Box4)> = old.iter().filter(|a| a.0 != k).copied().collect();
        if !others.iter().any(|o| meet(&o.1, &b)) && inside(&b, s) { return }
        let ways = [[now[0] + now[2] - b[2], now[1], b[2], b[3]], [now[0], now[1], b[2], b[3]]].into_iter().zip([false, true]);
        let best = ways.filter_map(|(b, on)| Some((b, push(&b, &others, s, on)?))).min_by(|a, b| a.1.1.total_cmp(&b.1.1));
        let Some((b, (moved, _))) = best else {
            let others: Vec<Box4> = others.iter().map(|o| o.1).collect();
            let (x, y) = settle(b, &others, s);
            self.mine(k).at = Some(Spot::of(&[x, y, b[2], b[3]], s));
            return;
        };
        self.mine(k).at = Some(Spot::of(&b, s));
        for (o, b) in moved { self.mine(o).at = Some(Spot::of(&b, s)) }
        self.was = Some((k, was));
    }
    /// All of them in their rows again.
    pub fn tidy(&mut self) { self.was = None; for w in &mut self.all { w.at = None } }
}

/// Moves everything that is in the way of `b` sideways, to the right or to the left, and what is in the way of that as well. Returns who stands where, and how much was moved; nothing when the screen is too small.
#[allow(clippy::type_complexity)]
fn push(b: &Box4, others: &[(Kind, Box4)], s: Area, on: bool) -> Option<(Vec<(Kind, Box4)>, f32)> {
    if !inside(b, s) { return None }
    let (mut line, mut placed, mut far, mut out) = (others.to_vec(), vec![*b], 0.0, vec![]);
    line.sort_by(|p, q| if on { p.1[0].total_cmp(&q.1[0]) } else { (q.1[0] + q.1[2]).total_cmp(&(p.1[0] + p.1[2])) });
    for (k, mut o) in line {
        let x = o[0];
        while let Some(p) = placed.iter().find(|p| meet(p, &o)) { o[0] = if on { p[0] + p[2] + GAP } else { p[0] - GAP - o[2] }; if !inside(&o, s) { return None } }
        far += (o[0] - x).abs();
        placed.push(o);
        out.push((k, o));
    }
    Some((out, far))
}
/// The nearest place where nothing else is: beside a neighbour, or at an edge.
pub fn settle(b: Box4, others: &[Box4], s: Area) -> (f32, f32) {
    let [x, y, w, h] = b;
    let ok = |x: f32, y: f32| { let b = [x, y, w, h]; inside(&b, s) && !others.iter().any(|o| meet(o, &b)) };
    if ok(x, y) { return (x, y) }
    let (mut xs, mut ys) = (vec![x.clamp(0.0, (s.0 - w).max(0.0)), EDGE, s.0 - EDGE - w], vec![y.clamp(0.0, (s.1 - h).max(0.0)), EDGE, s.1 - EDGE - h]);
    for o in others { xs.extend([o[0], o[0] + o[2] + GAP, o[0] - GAP - w]); ys.extend([o[1], o[1] + o[3] + GAP, o[1] - GAP - h]) }
    let mut best: Option<(f32, f32, f32)> = None;
    for &a in &xs { for &c in &ys { let d = (a - x).hypot(c - y); if best.is_none_or(|b| d < b.0) && ok(a, c) { best = Some((d, a, c)) } } }
    best.map_or((xs[0], ys[0]), |b| (b.1, b.2))
}

/// Pulls one that is being moved to the edges, the middle, and its neighbours at an even gap. Returns the lines to show too: one across and one down.
pub fn pull(b: Box4, others: &[Box4], s: Area) -> (f32, f32, Option<f32>, Option<f32>) {
    let [x, y, w, h] = b;
    // A place for the near edge, and where its line is.
    let mut xs = vec![(EDGE, EDGE), (s.0 - EDGE - w, s.0 - EDGE), ((s.0 - w) / 2.0, s.0 / 2.0)];
    let mut ys = vec![(EDGE, EDGE), (s.1 - EDGE - h, s.1 - EDGE), ((s.1 - h) / 2.0, s.1 / 2.0)];
    for o in others {
        let (r, l) = (o[0] + o[2], o[1] + o[3]);
        xs.extend([(o[0], o[0]), (r - w, r), (r + GAP, r + GAP), (o[0] - GAP - w, o[0] - GAP)]);
        ys.extend([(o[1], o[1]), (l - h, l), (l + GAP, l + GAP), (o[1] - GAP - h, o[1] - GAP)]);
    }
    let near = |v: f32, all: Vec<(f32, f32)>| all.into_iter().min_by(|a, b| (a.0 - v).abs().total_cmp(&(b.0 - v).abs())).filter(|a| (a.0 - v).abs() < NEAR);
    let (a, c) = (near(x, xs), near(y, ys));
    ((a.map_or(x, |a| a.0)).clamp(0.0, (s.0 - w).max(0.0)), (c.map_or(y, |c| c.0)).clamp(0.0, (s.1 - h).max(0.0)), a.map(|a| a.1), c.map(|c| c.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Area = (1920.0, 1032.0);
    fn apart(all: &[(Kind, Box4)], s: Area) { for (i, a) in all.iter().enumerate() { assert!(inside(&a.1, s), "{a:?}"); for b in &all[..i] { assert!(!meet(&a.1, &b.1), "{a:?} {b:?}") } } }
    #[test]
    fn they_begin_in_a_row_at_the_bottom() {
        let b = Board::default();
        let p = b.places(S, false);
        assert_eq!(p.iter().map(|p| (p.0, p.1[0], p.1[2])).collect::<Vec<_>>(), vec![(Kind::Date, 24.0, 150.0), (Kind::Sky, 188.0, 314.0), (Kind::Next, 516.0, 150.0), (Kind::Todo, 680.0, 314.0), (Kind::Song, 1008.0, 150.0)]);
        assert!(p.iter().all(|p| p.1[1] == 1032.0 - 24.0 - 150.0));
        // From the other side the same, mirrored.
        for (a, b) in p.iter().zip(b.places(S, true)) { assert_eq!(a.1[0], S.0 - b.1[0] - b.1[2]) }
    }
    #[test]
    fn a_small_screen_makes_more_rows() {
        let mut b = Board::default();
        for w in &mut b.all { (w.on, w.big) = (true, true) }
        for s in [(1280.0, 672.0), (900.0, 700.0), (360.0, 1400.0)] { apart(&b.places(s, false), s) }
    }
    #[test]
    fn written_and_read_again() {
        let mut b = Board::default();
        b.turn(Kind::Clock); b.turn(Kind::Next); b.grow(Kind::Date, S, true);
        b.put(Kind::Song, (1500.0, 40.0), S, true);
        assert_eq!(Board::read(&b.text()).all, b.all);
        assert_eq!(b.get(Kind::Song).at, Some(Spot { right: true, x: 270.0, low: false, y: 40.0 }));
        assert!(!b.get(Kind::Next).on && b.get(Kind::Clock).on && b.get(Kind::Date).big);
        assert_eq!(Board::read(""), Board::default());
        assert_eq!(Board::read("nonsense on small\nclock on large left NaN top 3\nclock off small").get(Kind::Clock), &Widget { kind: Kind::Clock, on: true, big: true, at: None });
        assert_eq!(Board::read("clock on small").all.iter().filter(|w| w.on).count(), 1, "the others were not chosen");
    }
    #[test]
    fn a_corner_is_kept_when_the_screen_changes() {
        let mut b = Board::default();
        b.put(Kind::Date, (1746.0, 24.0), S, false);
        let small = (1280.0, 672.0);
        let at = b.places(small, false);
        apart(&at, small);
        assert_eq!(at.iter().find(|p| p.0 == Kind::Date).unwrap().1, [1280.0 - 24.0 - 150.0, 24.0, 150.0, 150.0]);
        assert_eq!(b.places(S, false).iter().find(|p| p.0 == Kind::Date).unwrap().1[0], 1746.0);
    }
    #[test]
    fn neighbours_make_room_and_come_back() {
        let mut b = Board::default();
        // All in one row, held where they are.
        b.put(Kind::Song, (1008.0, 858.0), S, false);
        let x = |b: &Board| b.places(S, false).iter().map(|p| (p.0, p.1[0], p.1[1])).collect::<Vec<_>>();
        let before = b.places(S, false);
        b.grow(Kind::Next, S, false);
        let after = b.places(S, false);
        apart(&after, S);
        assert!(after.iter().all(|p| p.1[1] == 858.0), "the row stays a row: {after:?}");
        let moved: f32 = after.iter().zip(&before).map(|(a, b)| (a.1[0] - b.1[0]).abs()).sum();
        assert_eq!(moved, 164.0 * 2.0, "{after:?}");
        b.grow(Kind::Next, S, false);
        assert_eq!(b.places(S, false), before);
        // Not when something was moved in between.
        b.grow(Kind::Next, S, false);
        b.put(Kind::Date, (24.0, 100.0), S, false);
        let there = x(&b);
        b.grow(Kind::Next, S, false);
        assert_eq!(x(&b).iter().find(|p| p.0 == Kind::Date), there.iter().find(|p| p.0 == Kind::Date));
    }
    #[test]
    fn two_never_lie_on_each_other() {
        let mut b = Board::default();
        for w in &mut b.all { w.on = true }
        let mut n = 7u32;
        for _ in 0..400 {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let k = KINDS[(n >> 16) as usize % 8];
            if n >> 20 & 3 == 0 { b.grow(k, S, false) } else { b.put(k, ((n >> 8 & 2047) as f32, (n >> 19 & 1023) as f32), S, false) }
            apart(&b.places(S, false), S);
        }
        b.tidy();
        assert!(b.places(S, false).iter().all(|p| p.1[1] > 600.0));
    }
    #[test]
    fn the_magnet() {
        let o = [[500.0, 400.0, 150.0, 150.0]];
        assert_eq!(pull([30.0, 300.0, 150.0, 150.0], &o, S), (24.0, 300.0, Some(24.0), None));
        // Beside a neighbour, level with it.
        assert_eq!(pull([660.0, 404.0, 150.0, 150.0], &o, S), (664.0, 400.0, Some(664.0), Some(400.0)));
        assert_eq!(pull([330.0, 391.5, 150.0, 150.0], &o, S), (336.0, 400.0, Some(486.0), Some(400.0)));
        assert_eq!(pull([-80.0, 2000.0, 150.0, 150.0], &o, S), (0.0, 882.0, None, None));
        assert_eq!(pull([888.0, 100.0, 150.0, 150.0], &o, S), (885.0, 100.0, Some(960.0), None));
    }
}
