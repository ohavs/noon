//! Moving, sizing and arranging the desktop's elements. Pure logic: the caller says where things are and draws the result.
use crate::layout::*;

/// An element as it is on screen now: its ink and its letter size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot { pub id: u32, pub r: Rect, pub px: f32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grip { Move, Size }
struct Drag { spot: Spot, grip: Grip, from: (f32, f32), reach: f32, moved: bool, held: [Option<Snap>; 2], lines: [Vec<Line>; 2], before: Desk }

#[derive(Default)]
pub struct Editor { pub sel: u32, undo: Vec<Desk>, drag: Option<Drag>, pub guides: [Option<f32>; 2] }

/// Smallest and largest letters, relative to the picture's height.
pub fn limits(k: Kind) -> (f32, f32) { if k == Kind::Clock { (0.06, 1.0) } else { (0.012, 0.4) } }

impl Editor {
    pub fn mark(&mut self, doc: &Desk) { if self.undo.last() != Some(doc) { self.undo.push(doc.clone()); if self.undo.len() > 80 { self.undo.remove(0); } } }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn undo(&mut self, doc: &mut Desk) { if let Some(d) = self.undo.pop() { *doc = d; if doc.get(self.sel).is_none() { self.sel = doc.els.first().map_or(0, |e| e.id) } } }
    pub fn dragging(&self) -> bool { self.drag.is_some() }

    /// What is under the pointer. Corners of the chosen element come first, then the smallest element.
    pub fn find(&self, spots: &[Spot], x: f32, y: f32, unit: f32) -> Option<(u32, Grip)> {
        let pad = 9.0 * unit;
        if let Some(s) = spots.iter().find(|s| s.id == self.sel) {
            let r = s.r;
            for (cx, cy) in [(r.l - pad, r.t - pad), (r.r + pad, r.t - pad), (r.l - pad, r.b + pad), (r.r + pad, r.b + pad)] { if (x - cx).hypot(y - cy) < 16.0 * unit { return Some((s.id, Grip::Size)) } }
        }
        spots.iter().filter(|s| s.r.has(x, y, 10.0 * unit)).min_by(|a, b| (a.r.w() * a.r.h()).total_cmp(&(b.r.w() * b.r.h()))).map(|s| (s.id, Grip::Move))
    }
    pub fn down(&mut self, doc: &Desk, spots: &[Spot], screen: (f32, f32), x: f32, y: f32, unit: f32) -> bool {
        let Some((id, grip)) = self.find(spots, x, y, unit) else { return false };
        let spot = *spots.iter().find(|s| s.id == id).unwrap();
        self.sel = id;
        // A date that still follows the clock moves with it, so it is nothing to line up with.
        let clock = doc.get(id).is_some_and(|e| e.kind == Kind::Clock);
        let rest: Vec<&Spot> = spots.iter().filter(|s| s.id != id && !(clock && doc.get(s.id).is_some_and(|e| e.kind == Kind::Date && e.at.is_none()))).collect();
        let lines = [lines(screen.0, unit, &rest.iter().map(|s| (s.r.l, s.r.r)).collect::<Vec<_>>()), lines(screen.1, unit, &rest.iter().map(|s| (s.r.t, s.r.b)).collect::<Vec<_>>())];
        self.drag = Some(Drag { spot, grip, from: (x, y), reach: (x - spot.r.cx()).hypot(y - spot.r.cy()).max(1.0), moved: false, held: [None; 2], lines, before: doc.clone() });
        true
    }
    /// `free` turns the magnet off.
    pub fn drag(&mut self, doc: &mut Desk, f: &Frame, x: f32, y: f32, free: bool, unit: f32) {
        let Some(d) = &mut self.drag else { return };
        if !d.moved { if (x - d.from.0).hypot(y - d.from.1) < 3.0 * unit { return } d.moved = true }
        let r = d.spot.r;
        let Some(e) = doc.get_mut(d.spot.id) else { return };
        let (lo, hi) = limits(e.kind);
        match d.grip {
            Grip::Move => {
                let mut by = [x - d.from.0, y - d.from.1];
                for (i, (a, m, b)) in [(r.l, r.cx(), r.r), (r.t, r.cy(), r.b)].into_iter().enumerate() {
                    d.held[i] = if free { None } else { magnet(Some(a + by[i]), Some(m + by[i]), Some(b + by[i]), &d.lines[i], d.held[i], unit) };
                    by[i] += d.held[i].map_or(0.0, |s| s.by);
                }
                e.at = Some(pin(f, (r.cx() + by[0]).clamp(0.0, f.sw), (r.cy() + by[1]).clamp(0.0, f.sh), d.spot.px));
            }
            Grip::Size => {
                // Grows from its middle, so it stays where it was put.
                let (cx, half) = (r.cx(), (r.w() / 2.0).max(1.0));
                let mut k = (x - cx).hypot(y - r.cy()) / d.reach;
                let edges: Vec<Line> = d.lines[0].iter().filter(|l| l.s || l.e).copied().collect();
                d.held[0] = if free { None } else { magnet(Some(cx - half * k), None, Some(cx + half * k), &edges, d.held[0], unit) };
                if let Some(s) = d.held[0] { k = (s.v - cx).abs() / half }
                e.at = Some(pin(f, cx, r.cy(), (d.spot.px * k).clamp(lo * f.h, hi * f.h)));
            }
        }
        self.guides = [d.held[0].map(|s| s.v), d.held[1].map(|s| s.v)];
    }
    pub fn up(&mut self) { self.guides = [None; 2]; if let Some(d) = self.drag.take() && d.moved { self.mark(&d.before) } }
    pub fn nudge(&mut self, doc: &mut Desk, f: &Frame, spots: &[Spot], dx: f32, dy: f32) {
        let Some(s) = spots.iter().find(|s| s.id == self.sel) else { return };
        self.mark(doc);
        if let Some(e) = doc.get_mut(self.sel) { e.at = Some(pin(f, (s.r.cx() + dx).clamp(0.0, f.sw), (s.r.cy() + dy).clamp(0.0, f.sh), s.px)) }
    }
    /// Text goes away; the date only hides; the clock stays.
    pub fn remove(&mut self, doc: &mut Desk) {
        let Some(k) = doc.get(self.sel).map(|e| e.kind) else { return };
        if k == Kind::Clock { return }
        self.mark(doc);
        if k == Kind::Date { doc.get_mut(self.sel).unwrap().on = false } else { doc.els.retain(|e| e.id != self.sel); self.sel = doc.els.iter().find(|e| e.kind == Kind::Clock).map_or(0, |e| e.id) }
    }
}
/// Screen place to picture place.
pub fn pin(f: &Frame, cx: f32, cy: f32, px: f32) -> (f32, f32, f32) { ((cx - f.x) / f.w, (cy - f.y) / f.h, px / f.h) }

/// Size slider, 0..1. Each step feels the same whether the text is small or huge.
pub fn to_size(k: Kind, v: f32) -> f32 { let (lo, hi) = limits(k); lo * (hi / lo).powf(v.clamp(0.0, 1.0)) }
pub fn from_size(k: Kind, s: f32) -> f32 { let (lo, hi) = limits(k); ((s / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0) }

#[cfg(test)]
mod tests {
    use super::*;
    const F: Frame = Frame { x: -20.0, y: -10.0, w: 1640.0, h: 922.0, sw: 1600.0, sh: 900.0 };
    fn spots(d: &Desk) -> Vec<Spot> {
        d.els.iter().filter(|e| e.on).map(|e| { let (x, y, s) = e.at.map_or(if e.kind == Kind::Clock { (800.0, 300.0, 400.0) } else { (800.0, 100.0, 30.0) }, |p| (F.x + p.0 * F.w, F.y + p.1 * F.h, p.2 * F.h)); Spot { id: e.id, r: Rect::around(x, y, s * 1.5, s * 0.7), px: s } }).collect()
    }
    #[test]
    fn drag_sticks_to_the_middle_and_undo_brings_back() {
        let (mut d, mut e) = (Desk::default(), Editor::default());
        let first = d.clone();
        let s = spots(&d);
        assert!(e.down(&d, &s, (1600.0, 900.0), 700.0, 300.0, 1.0));
        e.drag(&mut d, &F, 705.0, 380.0, false, 1.0);
        let c = spots(&d)[0].r;
        assert!((c.cx() - 800.0).abs() < 0.01 && e.guides[0] == Some(800.0));
        assert!((c.cy() - 380.0).abs() < 0.01);
        e.drag(&mut d, &F, 705.0, 380.0, true, 1.0);
        assert!((spots(&d)[0].r.cx() - 805.0).abs() < 0.01, "free movement ignores the magnet");
        e.up();
        assert!(e.guides == [None; 2] && e.can_undo());
        e.undo(&mut d);
        assert_eq!(d, first);
    }
    #[test]
    fn a_click_changes_nothing() {
        let (mut d, mut e) = (Desk::default(), Editor::default());
        let first = d.clone();
        e.down(&d, &spots(&d), (1600.0, 900.0), 700.0, 300.0, 1.0);
        e.drag(&mut d, &F, 701.0, 301.0, false, 1.0);
        e.up();
        assert!(d == first && !e.can_undo());
    }
    #[test]
    fn corner_resizes_around_the_middle_within_limits() {
        let (mut d, mut e) = (Desk::default(), Editor::default());
        let s = spots(&d);
        let r = s[0].r;
        assert_eq!(e.find(&s, r.r + 9.0, r.b + 9.0, 1.0), Some((0, Grip::Size)));
        e.down(&d, &s, (1600.0, 900.0), r.r + 9.0, r.b + 9.0, 1.0);
        e.drag(&mut d, &F, r.r + 150.0, r.b + 70.0, true, 1.0);
        let n = spots(&d)[0];
        assert!(n.px > 500.0 && (n.r.cx() - r.cx()).abs() < 0.01 && (n.r.cy() - r.cy()).abs() < 0.01);
        e.drag(&mut d, &F, r.cx(), r.cy(), true, 1.0);
        assert!(spots(&d)[0].px >= 0.06 * F.h - 0.01);
    }
    #[test]
    fn small_things_win_over_big_ones_and_removal_is_kind() {
        let (mut d, mut e) = (Desk::default(), Editor::default());
        let id = d.add_text("שלום");
        d.get_mut(id).unwrap().at = Some(pin(&F, 800.0, 300.0, 40.0));
        assert_eq!(e.find(&spots(&d), 800.0, 300.0, 1.0), Some((id, Grip::Move)));
        e.sel = id;
        e.remove(&mut d);
        assert!(d.get(id).is_none() && e.sel == 0);
        e.remove(&mut d);
        assert!(d.get(0).is_some(), "the clock cannot be deleted by mistake");
        e.sel = 1;
        e.remove(&mut d);
        assert!(!d.get(1).unwrap().on);
    }
    #[test]
    fn size_slider_goes_both_ways() { for k in [Kind::Clock, Kind::Text] { for v in [0.0, 0.3, 1.0] { assert!((from_size(k, to_size(k, v)) - v).abs() < 1e-4) } } }
}
