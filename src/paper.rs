//! Paints a widget in plain memory: letters, icons, rings and a small picture. No graphics driver is loaded for it.
use crate::desk::outline;
use crate::gfx::{Pixels, Type, leans};
use noon::face::{Ink, Op, Side};
use noon::icons::ICONS;
use noon::raster::Patch;
use noon::shape::{self, Seg};
use std::f32::consts::TAU;

/// `k` pixels for one unit; everything stands `dx` units further to the right, and is as see-through as `alpha` says.
pub struct Paper<'a> { pub out: &'a mut [u8], pub w: usize, pub h: usize, pub k: f32, pub dx: f32, pub alpha: f32, pub ty: &'a Type, pub cover: Option<&'a Pixels> }
impl Paper<'_> {
    pub fn draw(&mut self, ops: &[Op]) { for o in ops { self.one(o) } }
    fn size(&self) -> (usize, usize) { (self.w, self.h) }
    fn lay(&mut self, p: Option<Patch>, c: Ink) { if let Some(p) = p { p.lay(self.out, self.w, [c[0], c[1], c[2], c[3] * self.alpha]) } }
    fn fill(&mut self, s: &[Seg], c: Ink) { let p = Patch::fill(s, self.k, self.dx * self.k, 0.0, self.size()); self.lay(p, c) }
    fn stroke(&mut self, s: &[Seg], line: f32, c: Ink) { let p = Patch::stroke(s, self.k, self.dx * self.k, 0.0, line * self.k, self.size()); self.lay(p, c) }
    fn one(&mut self, o: &Op) {
        match o {
            Op::Tile { b, r, line, c } => { let s = shape::tile(b[0], b[1], b[2], b[3], *r); if *line > 0.0 { self.stroke(&s, *line, *c) } else { self.fill(&s, *c) } }
            Op::Bar { b, c } => self.fill(&bar(*b), *c),
            Op::Dot { x, y, r, c } => self.fill(&circle(*x, *y, *r), *c),
            Op::Ring { x, y, r, part, line, c } => {
                let s = if *part > 0.998 { circle(*x, *y, *r) } else { let a = part * TAU; vec![Seg::M((*x, y - r)), Seg::A((*r, *r), 0.0, *part > 0.5, true, (x + a.sin() * r, y - a.cos() * r))] };
                self.stroke(&s, *line, *c)
            }
            Op::Line { a, b, line, c } => self.stroke(&[Seg::M(*a), Seg::L(*b)], *line, *c),
            Op::Icon { name, x, y, s, line, full, c } => self.icon(name, (*x, *y), *s, *line, *full, *c),
            Op::Text { s, x, y, size, weight, c, side, max, struck } => {
                let Some((from, w)) = self.words(s, *x, *y, (*size, *weight), *c, *side, *max) else { return };
                if *struck { self.stroke(&[Seg::M((from, y + 0.5)), Seg::L((from + w, y + 0.5))], 1.2, *c) }
            }
            Op::Label { icon, s, x, y, c } => {
                let (side, gap) = if icon.is_empty() { (0.0, 0.0) } else { (15.0, 6.0) };
                let Some((_, w)) = self.ty.line(s, 13.5, 700, 200.0) else { return };
                let (left, rtl) = (x - (w + side + gap) / 2.0, leans(s));
                self.words(s, if rtl { left } else { left + side + gap }, *y, (13.5, 700), *c, Side::Left, 200.0);
                if side > 0.0 { self.icon(icon, (if rtl { left + w + gap } else { left }, y - side / 2.0), side, 2.2, matches!(*icon, "play" | "pause"), *c) }
            }
            Op::Cover { b, r, .. } => if let Some(p) = self.cover { self.photo(p, *b, *r) },
        }
    }
    /// Returns where the words begin on the left, and how wide they are.
    fn words(&mut self, s: &str, x: f32, y: f32, (size, weight): (f32, u32), c: Ink, side: Side, max: f32) -> Option<(f32, f32)> {
        let (mut l, mut w) = self.ty.line(s, size, weight, 4000.0)?;
        // What does not fit ends in dots, as many letters before them as there is room for.
        if w > max + 0.5 {
            let ends: Vec<usize> = s.char_indices().map(|c| c.0).collect();
            let short = |n: usize| self.ty.line(&format!("{}…", s[..ends[n]].trim_end()), size, weight, 4000.0);
            let (mut lo, mut hi) = (0, ends.len() - 1);
            while lo < hi { let mid = (lo + hi).div_ceil(2); if short(mid)?.1 <= max { lo = mid } else { hi = mid - 1 } }
            (l, w) = short(lo)?;
        }
        let x = match side { Side::Left => x, Side::Mid => x - w / 2.0, Side::Right => x - w };
        let segs = outline(&l, x, y - unsafe { l.GetMaxHeight() } / 2.0).ok()?;
        self.fill(&segs, c);
        Some((x, w))
    }
    fn icon(&mut self, name: &str, (x, y): (f32, f32), s: f32, line: f32, full: bool, c: Ink) {
        let Some(i) = ICONS.iter().find(|i| i.0 == name) else { return };
        let (segs, k) = (shape::svg(i.1), s / 24.0 * self.k);
        let (dx, dy, size) = ((x + self.dx) * self.k, y * self.k, self.size());
        if full { let p = Patch::fill(&segs, k, dx, dy, size); self.lay(p, c) }
        let p = Patch::stroke(&segs, k, dx, dy, line * k, size);
        self.lay(p, c);
    }
    /// A picture that fills a tile with soft corners. What is too much on two sides is left out.
    fn photo(&mut self, p: &Pixels, b: [f32; 4], r: f32) {
        let Some(m) = Patch::fill(&shape::tile(b[0], b[1], b[2], b[3], r), self.k, self.dx * self.k, 0.0, self.size()) else { return };
        let (w, h) = (b[2] * self.k, b[3] * self.k);
        let k = (p.w as f32 / w).min(p.h as f32 / h);
        let (ox, oy) = ((p.w as f32 - w * k) / 2.0, (p.h as f32 - h * k) / 2.0);
        let (left, top) = ((b[0] + self.dx) * self.k, b[1] * self.k);
        for (j, row) in m.cover.chunks_exact(m.w).enumerate() {
            for (i, a) in row.iter().enumerate().filter(|a| *a.1 > 0) {
                let (x, y) = (m.x as usize + i, m.y as usize + j);
                let at = |v: f32, from: f32, o: f32, max: u32| ((v + 0.5 - from) * k + o - 0.5).clamp(0.0, max as f32 - 1.0);
                let (u, v) = (at(x as f32, left, ox, p.w), at(y as f32, top, oy, p.h));
                let (u0, v0) = (u as usize, v as usize);
                let (u1, v1) = ((u0 + 1).min(p.w as usize - 1), (v0 + 1).min(p.h as usize - 1));
                let (fu, fv) = (u - u0 as f32, v - v0 as f32);
                let px = |x: usize, y: usize, c: usize| p.data[(y * p.w as usize + x) * 4 + c] as f32;
                let (o, a) = ((y * self.w + x) * 4, *a as f32 / 255.0 * self.alpha);
                let mut s = [0f32; 4];
                for (c, s) in s.iter_mut().enumerate() { *s = ((px(u0, v0, c) * (1.0 - fu) + px(u1, v0, c) * fu) * (1.0 - fv) + (px(u0, v1, c) * (1.0 - fu) + px(u1, v1, c) * fu) * fv) * a }
                for (c, s) in s.iter().enumerate() { let d = &mut self.out[o + c]; *d = (s + *d as f32 * (1.0 - px(u0, v0, 3) / 255.0 * a) + 0.5).min(255.0) as u8 }
            }
        }
    }
}
fn circle(x: f32, y: f32, r: f32) -> Vec<Seg> { vec![Seg::M((x - r, y)), Seg::A((r, r), 0.0, true, true, (x + r, y)), Seg::A((r, r), 0.0, true, true, (x - r, y)), Seg::Z] }
fn bar([x, y, w, h]: [f32; 4]) -> Vec<Seg> {
    let r = (w / 2.0).min(h / 2.0);
    let a = |p| Seg::A((r, r), 0.0, false, true, p);
    vec![Seg::M((x + r, y)), Seg::L((x + w - r, y)), a((x + w, y + r)), Seg::L((x + w, y + h - r)), a((x + w - r, y + h)), Seg::L((x + r, y + h)), a((x, y + h - r)), Seg::L((x, y + r)), a((x + r, y)), Seg::Z]
}
/// Every pixel as much as the card covers it, and all of it as much as `alpha` says.
pub fn cut(out: &mut [u8], w: usize, h: usize, k: f32, wide: f32, alpha: f32) {
    let Some(m) = Patch::fill(&shape::tile(0.0, 0.0, wide, h as f32 / k, 34.0), k, 0.0, 0.0, (w, h)) else { return };
    for y in 0..h { for x in 0..w {
        let (i, j) = (x as i32 - m.x, y as i32 - m.y);
        let a = if i >= 0 && j >= 0 && (i as usize) < m.w { m.cover.get(j as usize * m.w + i as usize).copied().unwrap_or(0) } else { 0 };
        let f = a as f32 / 255.0 * alpha;
        if f < 1.0 { for c in &mut out[(y * w + x) * 4..][..4] { *c = (*c as f32 * f + 0.5) as u8 } }
    } }
}
