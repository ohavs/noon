//! Backgrounds painted from numbers: a sea of clouds, northern lights, a city, palms, a meadow, cut paper, balls and a neon grid.
//! Nothing of them is stored or fetched. What needs a clean outline is drawn as shapes first, the rest point by point.
use super::*;
use crate::raster::Raster;
use std::f32::consts::PI;

type P = (f32, f32);
/// Shapes in heights of the picture. All count the same way round, so that what overlaps stays full.
struct Pen { r: Raster, k: f32, d: P }
impl Pen {
    fn new(size: P, w: (usize, usize, usize, usize)) -> Self { Self { r: Raster::new(w.2, w.3), k: size.1, d: (w.0 as f32, w.1 as f32) } }
    fn shape(&mut self, p: &[P]) {
        let next = |i: usize| p[(i + 1) % p.len()];
        let area: f32 = p.iter().enumerate().map(|(i, a)| { let b = next(i); a.0 * b.1 - b.0 * a.1 }).sum();
        let at = |a: P| (a.0 * self.k - self.d.0, a.1 * self.k - self.d.1);
        for (i, a) in p.iter().enumerate() { let (a, b) = (at(*a), at(next(i))); if area > 0.0 { self.r.line(a, b) } else { self.r.line(b, a) } }
    }
    /// A band along points, each with its half width.
    fn band(&mut self, p: &[(P, f32)]) {
        let side = |i: usize, s: f32| {
            let (a, b) = (p[i.saturating_sub(1)].0, p[(i + 1).min(p.len() - 1)].0);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy).max(1e-6);
            let (c, w) = p[i];
            (c.0 - dy / l * w * s, c.1 + dx / l * w * s)
        };
        let v: Vec<P> = (0..p.len()).map(|i| side(i, 1.0)).chain((0..p.len()).rev().map(|i| side(i, -1.0))).collect();
        self.shape(&v);
    }
    fn done(self) -> Vec<u8> { self.r.cover() }
}
fn bend(a: P, b: P, c: P, t: f32) -> P { let u = 1.0 - t; (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1) }

fn palm(pen: &mut Pen, foot: P, head: P, size: f32, seed: f32) {
    let mid = (foot.0 + (head.0 - foot.0) * 0.18, foot.1 + (head.1 - foot.1) * 0.55);
    let trunk: Vec<(P, f32)> = (0..=60).map(|i| { let t = i as f32 / 60.0; (bend(foot, mid, head, t), size * (0.024 - 0.010 * t + 0.022 * (1.0 - t).powi(9)) * (1.0 + 0.10 * fract(t * 20.0))) }).collect();
    pen.band(&trunk);
    let n = 13;
    for j in 0..n {
        let h = h1(seed * 3.3 + j as f32 * 7.1);
        // All around: some up and over, some to the sides, the oldest hang.
        let a = PI * (1.20 - 1.40 * (j as f32 + 0.25 + 0.5 * h) / n as f32);
        let up = a.sin().max(0.0);
        let long = size * (0.46 + 0.20 * h1(seed + j as f32 * 3.7)) * (1.0 - 0.18 * up);
        let fall = 0.34 + 0.34 * h + 0.30 * up;
        let at = |t: f32| (head.0 + a.cos() * long * t * (1.0 - 0.10 * t * t), head.1 - a.sin() * long * 0.88 * t + fall * long * t.powf(2.3));
        pen.band(&(0..=18).map(|i| { let t = i as f32 / 18.0; (at(t), size * 0.0060 * (1.0 - 0.80 * t)) }).collect::<Vec<_>>());
        let m = 52;
        for i in 4..=m {
            let t = i as f32 / m as f32;
            let (p, q) = (at(t), at((t - 0.02).max(0.0)));
            let (dx, dy) = (p.0 - q.0, p.1 - q.1);
            let l = dx.hypot(dy).max(1e-6);
            let (dx, dy) = (dx / l, dy / l);
            let leaf = long * 0.215 * (PI * (0.13 + 0.80 * t)).sin().max(0.0).powf(0.8) * (0.62 + 0.55 * h1(i as f32 * 1.9 + j as f32 * 11.0 + seed));
            for s in [-1.0, 1.0] {
                // Leaves point ahead along the frond, and their tips hang.
                let (vx, vy) = (dx * 0.80 - dy * s * 0.62, dy * 0.80 + dx * s * 0.62);
                let mid = (p.0 + vx * leaf * 0.5, p.1 + vy * leaf * 0.5 + leaf * 0.04);
                let tip = (p.0 + vx * leaf * 0.88, p.1 + vy * leaf * 0.88 + leaf * 0.34);
                pen.band(&[(p, size * 0.0030), (mid, size * 0.0034), (tip, 0.0)]);
            }
        }
    }
    for j in 0..4 { let a = 0.6 + j as f32 * 0.75; let c = (head.0 + a.cos() * size * 0.026, head.1 + a.sin() * size * 0.026 + size * 0.012); pen.shape(&(0..14).map(|i| { let q = i as f32 / 14.0 * 2.0 * PI; (c.0 + q.cos() * size * 0.017, c.1 + q.sin() * size * 0.019) }).collect::<Vec<_>>()) }
}
fn fir(pen: &mut Pen, x: f32, foot: f32, high: f32, seed: f32) {
    let n = (high * 110.0).clamp(9.0, 34.0) as i32;
    let top = foot - high;
    let mut v = [vec![(x, top)], vec![]];
    for (s, v) in v.iter_mut().enumerate() {
        let s1 = if s == 0 { 1.0 } else { -1.0 };
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let r = high * 0.20 * t.powf(0.85) * (0.70 + 0.55 * h1(seed * 5.1 + i as f32 * 2.3 + s as f32 * 31.0));
            let y = top + high * 0.97 * t;
            v.push((x + s1 * r, y + r * 0.16));
            v.push((x + s1 * r * 0.36, y - high * 0.006));
        }
    }
    let [a, b] = v;
    pen.shape(&a.into_iter().chain([(x + high * 0.012, foot + 0.01), (x - high * 0.012, foot + 0.01)]).chain(b.into_iter().rev()).collect::<Vec<_>>());
}
/// A heap of round things seen from the light: how high it is here, and which way it leans.
fn heap(x: f32, y: f32) -> [f32; 3] {
    let (ix, iy, fx, fy) = (x.floor(), y.floor(), fract(x), fract(y));
    let mut s = [0.0f32; 4];
    for j in -1..=1 { for i in -1..=1 {
        let (i, j) = (i as f32, j as f32);
        let a = h2(ix + i + 17.0, iy + j + 5.0);
        let b = fract(a * 91.7);
        let (dx, dy) = (i + 0.5 + 0.7 * (a - 0.5) - fx, j + 0.5 + 0.7 * (b - 0.5) - fy);
        let r = 0.72 + 0.34 * fract(a * 37.3);
        let h = r * r - dx * dx - dy * dy;
        if h <= 0.0 { continue }
        // The highest counts most, the others soften the seam.
        let w = h * h * h;
        s[0] += w * h.sqrt(); s[1] -= w * dx; s[2] -= w * dy; s[3] += w;
    } }
    if s[3] < 1e-9 { return [0.0; 3] }
    [s[0] / s[3], s[1] / s[3], s[2] / s[3]]
}
const LAKE: f32 = 0.735;
const SHORE: f32 = 0.765;
const FLOOR: f32 = 0.665;

impl Bake<'_> {
    /// Shapes and places that are worked out once for the whole picture.
    pub(super) fn prepare(&mut self) {
        let (l, seed) = (self.l, self.l.seed as f32);
        let pen = || Pen::new(self.size, self.window);
        let across = |f: &dyn Fn(f32) -> f32| (0..self.window.2).map(|x| f((self.window.0 + x) as f32 / self.size.0 + 0.5 / self.size.0)).collect::<Vec<f32>>();
        let wide = self.size.0 / self.size.1;
        match self.s.paint {
            Paint::Aurora => {
                let peaks = [across(&|x| 0.64 - 0.34 * (f1(x * 2.3 + seed * 2.7) - 0.30).max(0.0) - 0.012 * n1(x * 60.0)), across(&|x| 0.705 - 0.20 * (f1(x * 3.7 + seed * 1.9 + 40.0) - 0.36).max(0.0) - 0.006 * n1(x * 90.0))];
                let mut p = pen();
                // Small ones along the far shore, large ones where the land rises at both sides.
                let bank = |x: f32| { let e = (2.0 * x - 1.0).abs(); LAKE + 0.30 - 0.285 * smooth(0.30, 0.95, e) - 0.010 * n1(x * 18.0 + seed) };
                for i in 0..260 { let x = (i as f32 + h1(i as f32 + seed)) / 260.0; fir(&mut p, x * wide, LAKE + 0.004, 0.014 + 0.022 * h1(i as f32 * 3.3 + seed * 2.0) * (0.5 + n1(x * 9.0)), i as f32 + seed) }
                p.shape(&[(0.0, LAKE - 0.004), (wide, LAKE - 0.004), (wide, LAKE + 0.0045), (0.0, LAKE + 0.0045)]);
                for i in 0..90 {
                    let x = (i as f32 + h1(i as f32 * 1.7 + seed)) / 90.0;
                    let e = (2.0 * x - 1.0).abs();
                    if e < 0.46 + 0.10 * h1(i as f32 * 9.1 + seed) { continue }
                    let high = (0.05 + 0.30 * smooth(0.45, 1.0, e)) * l.b * (0.50 + 0.80 * h1(i as f32 * 4.3 + seed * 2.0));
                    fir(&mut p, x * wide, bank(x) + 0.03, high, i as f32 * 2.0 + seed);
                }
                p.shape(&(0..=80).map(|i| { let x = i as f32 / 80.0; (x * wide, bank(x)) }).chain([(wide, 1.1), (0.0, 1.1)]).collect::<Vec<_>>());
                (self.lines, self.masks) = (peaks.into(), vec![p.done()]);
            }
            Paint::Palms => {
                let (mut near, mut far) = (pen(), pen());
                let flip = l.seed % 2 == 0;
                let at = |x: f32| if flip { 1.0 - x } else { x } * wide;
                let j = |n: f32| h1(n + seed * 4.7) - 0.5;
                let g = 0.75 + 0.5 * l.b;
                palm(&mut near, (at(0.055), 1.02), (at(0.155 + 0.03 * j(1.0)), 0.315 - 0.05 * j(2.0) - 0.05 * (g - 1.0)), 0.60 * g, seed);
                palm(&mut near, (at(0.012), 1.02), (at(0.020 + 0.03 * j(3.0)), 0.54 + 0.05 * j(4.0)), 0.50 * g, seed + 5.0);
                palm(&mut near, (at(0.965), 1.02), (at(0.885 + 0.03 * j(5.0)), 0.47 + 0.06 * j(6.0)), 0.52 * g, seed + 9.0);
                near.shape(&(0..=60).map(|i| { let x = i as f32 / 60.0; (x * wide, 0.955 - 0.030 * smooth(0.35, 1.0, (2.0 * x - 1.0).abs()) - 0.010 * n1(x * 14.0 + seed)) }).chain([(wide, 1.1), (0.0, 1.1)]).collect::<Vec<_>>());
                for i in 0..7 { let x = 0.60 + 0.055 * i as f32 + 0.03 * j(20.0 + i as f32); let h = 0.055 + 0.035 * h1(i as f32 * 2.7 + seed); palm(&mut far, (at(x), SHORE + 0.002), (at(x) + 0.02 * j(30.0 + i as f32), SHORE - h), h * 0.95, i as f32 + seed); }
                far.shape(&(0..=60).map(|i| { let x = 0.52 + 0.55 * i as f32 / 60.0; (at(x), SHORE + 0.002 - 0.020 * (PI * (i as f32 / 60.0)).sin().max(0.0).powf(0.6) - 0.004 * n1(x * 50.0)) }).chain([(at(1.07), SHORE + 0.003), (at(0.52), SHORE + 0.003)]).collect::<Vec<_>>());
                self.masks = vec![far.done(), near.done()];
            }
            Paint::Meadow => {
                self.lines = vec![across(&|x| 0.70 - 0.16 * (f1(x * 1.7 + seed * 3.1) - 0.35)), across(&|x| 0.76 - 0.12 * (f1(x * 2.2 + seed * 1.3 + 9.0) - 0.40))];
                for k in 0..3 {
                    let mut p = pen();
                    let (n, high, w) = [(520, 0.20, 0.0016), (300, 0.30, 0.0026), (120, 0.40, 0.0050)][k];
                    let high = high * (0.65 + 0.6 * l.a);
                    for i in 0..n {
                        let id = i as f32 + k as f32 * 1000.0 + seed * 77.0;
                        let x = (i as f32 + h1(id)) / n as f32 * (wide + 0.2) - 0.1;
                        // The nearest ones stay low in the middle, so that the letters can be read.
                        let h = high * (0.45 + 0.75 * h1(id * 1.7 + 3.0)) * if k == 2 { 0.66 + 0.40 * smooth(0.12, 0.40, (x / wide - 0.5).abs()) } else { 1.0 };
                        let lean = h * (l.b * 0.8 + 0.55 * (h1(id * 2.3 + 5.0) - 0.5));
                        let (foot, tip) = ((x, 1.03), (x + lean, 1.03 - h - 0.05 * k as f32));
                        let mid = (x + lean * 0.15, 1.03 - h * 0.62);
                        p.band(&(0..=12).map(|i| { let t = i as f32 / 12.0; (bend(foot, mid, tip, t), w * (1.0 - t * 0.92)) }).collect::<Vec<_>>());
                        // Some carry an ear: grains in pairs, and a hair on each.
                        if h1(id * 5.9 + 1.0) < 0.15 {
                            let (dx, dy) = { let (a, b) = (bend(foot, mid, tip, 0.94), tip); let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6); ((b.0 - a.0) / l, (b.1 - a.1) / l) };
                            let g = w * 2.7 + 0.0012;
                            for e in 0..9 {
                                let t = e as f32 / 8.0;
                                let c = (tip.0 + dx * g * (e as f32 * 1.45 - 3.0), tip.1 + dy * g * (e as f32 * 1.45 - 3.0));
                                let z = g * (0.75 + 0.45 * (PI * (0.15 + 0.75 * t)).sin());
                                for s in [-1.0, 1.0] {
                                    let (vx, vy) = (dx * 0.88 - dy * s * 0.47, dy * 0.88 + dx * s * 0.47);
                                    let q = |f: f32| (c.0 + vx * z * f, c.1 + vy * z * f);
                                    p.band(&[(q(0.0), z * 0.10), (q(0.5), z * 0.40), (q(1.1), z * 0.36), (q(1.8), z * 0.05)]);
                                    p.band(&[(q(1.6), z * 0.07), ((q(1.6).0 + (vx * 0.5 + dx * 0.5) * z * 3.2, q(1.6).1 + (vy * 0.5 + dy * 0.5) * z * 3.2), 0.0)]);
                                }
                            }
                        }
                    }
                    // Stems for the flowers of this row.
                    for i in 0..[16, 12, 5][k] {
                        let id = i as f32 * 3.0 + k as f32 * 500.0 + seed * 31.0;
                        if h1(id + 0.5) > 0.35 + 0.65 * l.d { continue }
                        let x = (i as f32 + 0.15 + 0.7 * h1(id)) / [16.0, 12.0, 5.0][k] * wide;
                        let h = high * [1.05, 1.05, 1.0][k] * (0.72 + 0.42 * h1(id * 1.3 + 2.0));
                        let lean = h * (l.b * 0.45 + 0.30 * (h1(id * 2.9) - 0.5));
                        let head = (x + lean, 1.02 - h);
                        p.band(&(0..=16).map(|i| { let t = i as f32 / 16.0; (bend((x, 1.03), (x, 1.03 - h * 0.6), head, t), w * 0.8) }).collect::<Vec<_>>());
                        self.balls.push([head.0, head.1, [0.017, 0.027, 0.046][k] * (0.8 + 0.4 * h1(id * 4.1)), k as f32, h1(id * 6.7), lean, id, 0.0]);
                    }
                    let c = p.done();
                    self.masks.push(c);
                }
            }
            Paint::Balls => {
                // Large ones first, then what still finds room.
                let mut all: Vec<[f32; 8]> = vec![];
                let mut id = seed * 13.0;
                let more = (1.0 + l.a * 4.0).round() as usize;
                for (n, lo, hi, front) in [(3, 0.17, 0.25, 0.0), (more, 0.10, 0.17, 1.0), (4, 0.06, 0.11, 0.0), (more + 2, 0.030, 0.062, 1.0)] {
                    let (mut got, mut tries) = (0, 0);
                    while got < n && tries < 400 {
                        tries += 1; id += 1.0;
                        let r = lo + (hi - lo) * h1(id * 1.1);
                        let (x, y) = (h1(id * 2.3 + 1.0) * wide, 0.02 + 0.98 * h1(id * 3.7 + 2.0));
                        // Nobody stands in the middle of the letters.
                        if front > 0.0 && ((y - self.s.y).abs() < 0.10 + 0.3 * r || r > 0.10 && (x / wide - 0.5).abs() < 0.10) { continue }
                        if all.iter().any(|b| (b[0] - x).hypot(b[1] - y) < (b[2] + r) * if b[3] == front { 1.12 } else { 0.62 }) { continue }
                        all.push([x, y, r, front, h1(id * 5.3), h1(id * 7.9), 0.0, 0.0]);
                        got += 1;
                    }
                }
                all.sort_by(|a, b| (a[3], a[2]).partial_cmp(&(b[3], b[2])).unwrap());
                self.balls = all;
            }
            Paint::Grid => {
                let ridge = |x: f32, i: f32, n: f32| { let q = x * n + seed * 3.0; let (a, b) = (q.floor(), fract(q)); mix(h1(a * 1.7 + i * 50.0), h1((a + 1.0) * 1.7 + i * 50.0), b) };
                self.lines = vec![across(&|x| { let e = (2.0 * x - 1.0).abs(); FLOOR - (0.03 + 0.34 * smooth(0.22, 1.0, e) * (0.5 + 0.7 * l.b)) * (0.25 + 0.75 * ridge(x, 0.0, 17.0)) }), across(&|x| { let e = (2.0 * x - 1.0).abs(); FLOOR - (0.004 + 0.20 * smooth(0.42, 1.0, e) * (0.5 + 0.7 * l.b)) * (0.2 + 0.8 * ridge(x, 1.0, 26.0)) })];
            }
            _ => {}
        }
    }
    fn mask(&self, i: usize, col: usize, row: usize) -> f32 { self.masks[i][row * self.window.2 + col] as f32 / 255.0 }

    pub(super) fn clouds(&self, x: f32, y: f32) -> Dot {
        const N: usize = 7;
        let l = &self.l;
        let seed = l.seed as f32;
        let (mut c, mut o, mut t, mut free) = ([0.0; 3], [0.0; 3], 1.0, 1.0);
        let (sx, sy) = if l.moon { (l.mx, l.my) } else { (0.5, 0.2) };
        let (tx, ty) = ((sx - x) * WIDE, sy - y);
        let away = tx.hypot(ty).max(0.02);
        let near = (-away * 1.9).exp();
        // From the nearest bank back, until nothing more is seen.
        for n in (0..N).rev() {
            let k = n as f32 / (N - 1) as f32;
            let base = 0.565 + 0.46 * k.powf(1.25);
            let high = mix(0.028, 0.23, k) * (0.6 + 0.8 * l.a);
            if y < base - high * 2.2 { continue }
            let f = mix(8.5, 1.75, k.powf(0.62));
            let (px, py) = (x * WIDE * f + seed * 7.0 + n as f32 * 11.3, (y - base) * f * 1.25 + n as f32 * 3.7 + 40.0);
            let lump = n1(px * 0.42 + seed) * 0.7 + n1(px * 1.1 + 9.0) * 0.3;
            let edge = (y - base) / high + lump * 1.5 - 0.35;
            if edge < -1.15 { continue }
            let (wx, wy) = (0.62 * (n2(px * 1.7, py * 1.7) - 0.5) + 0.22 * (n2(px * 5.1, py * 5.1) - 0.5), 0.62 * (n2(px * 1.7 + 31.0, py * 1.7 + 7.0) - 0.5) + 0.22 * (n2(px * 5.1 + 3.0, py * 5.1 + 9.0) - 0.5));
            let (p, q, r) = (heap(px + wx, py + wy), heap(px * 2.4 + wy * 2.0 + 13.0, py * 2.4 + wx * 2.0), heap(px * 5.6 + 5.0, py * 5.6 + 9.0));
            let fluff = f2(px * 3.1 + 2.0, py * 3.1) - 0.5;
            let h = 0.60 * p[0] + 0.27 * q[0] + 0.13 * r[0] + 0.16 * fluff;
            let d = edge + (h - 0.52) * 1.9;
            let soft = mix(0.10, 0.20, k);
            let a = smooth(0.0, soft, d);
            if a <= 0.0 { continue }
            // Light from where the sun is, and some from the sky.
            let (gx, gy) = (0.85 * p[1] + 0.42 * q[1] + 0.24 * r[1], 0.85 * p[2] + 0.42 * q[2] + 0.24 * r[2]);
            let (ux, uy) = (tx / away, (ty / away - 0.35).max(-1.0));
            let face = gx * ux + gy * uy;
            let deep = (d * 0.40).clamp(0.0, 1.0);
            let lit = smooth(-0.55, 0.75, 0.80 * face + 0.55 * fluff + 0.45 * (h - 0.6) + 0.24 - 0.42 * deep);
            let mut b = mix3(mix3(self.p[3], self.p[1], k), self.p[0], lit);
            b = mix3(b, self.p[2], (0.25 + 0.65 * near) * smooth(0.35, 1.0, lit));
            // In the folds it is darker, at the rim the light comes through.
            b = mul3(b, 0.86 + 0.14 * smooth(0.25, 0.75, h));
            b = mix3(b, mix3(self.orb, [1.0; 3], 0.3), (1.0 - smooth(soft * 0.2, soft * 2.2, d)) * (0.18 + 0.60 * near) * 0.8);
            b = mix3(b, mix3(self.sky[2], self.p[0], 0.25), (l.haze * (1.0 - k).powi(2) * 0.9).min(0.9));
            c = add3(c, b, a * free);
            free *= 1.0 - a;
            if n > l.depth as usize { o = c; t = free }
            if free < 0.004 { break }
        }
        if free >= 0.004 {
            let mut s = self.heaven((y / 0.60).clamp(0.0, 1.0));
            s = add3(s, [1.0; 3], self.stars(x, y));
            // Thin streaks high above.
            let k = smooth(0.52, 0.85, f2(x * 2.2 + seed, y * 13.0 + x * 1.5)) * smooth(0.0, 0.18, y) * smooth(0.55, 0.30, y);
            s = mix3(s, self.sky[2], 0.35 * k);
            s = self.bright(s, x, y, 2.6);
            c = add3(c, s, free);
        }
        Dot { all: c, over: o, through: t }
    }
    /// The sky with what shines in it. Light is added so that nothing burns out: the disc stays the brightest.
    fn bright(&self, c: C3, x: f32, y: f32, k: f32) -> C3 {
        let g = self.shine(x, y, k) * self.glow;
        let c: C3 = std::array::from_fn(|i| 1.0 - (1.0 - c[i].min(1.0)) * (1.0 - self.orb[i] * g).max(0.0));
        let (m, a) = self.moon(x, y);
        mix3(c, m, a)
    }

    fn north(&self, x: f32, y: f32) -> (C3, C3, f32) {
        let l = &self.l;
        let seed = l.seed as f32;
        let mut c = self.heaven((y / 0.72).clamp(0.0, 1.0));
        c = add3(c, [1.0; 3], self.stars(x, y));
        let (mut g, mut s) = ([0.0; 3], 0.0);
        for j in 0..3 {
            let i = j as f32;
            let xw = x + 0.030 * (y * 5.0 + seed + i * 2.0).sin() + 0.02 * n1(y * 4.0 + i * 7.0);
            let foot = 0.47 - 0.115 * i + 0.085 * (xw * (4.2 + 1.3 * i) + seed * 1.7 + i * 2.1).sin() + 0.075 * (n1(xw * 4.5 + i * 13.0 + seed) - 0.5);
            let up = foot - y;
            let rays = 0.30 + 0.45 * n1(xw * 46.0 + i * 31.0 + seed * 3.0) + 0.45 * n1(xw * 120.0 + i * 17.0);
            let long = (0.10 + 0.24 * n1(xw * 7.0 + i * 5.0 + seed)) * (0.7 + 0.7 * l.d);
            let v = if up > 0.0 { (-up / long).exp() * smooth(0.0, 0.035 + 0.03 * n1(xw * 11.0 + i), up) } else { 0.0 } + 0.22 * (-(up.abs()) * 16.0).exp();
            let v = v * rays * (0.25 + 0.95 * smooth(0.22, 0.75, n1(xw * 2.6 + i * 9.0 + seed * 2.3))) * [0.85, 0.70, 0.5][j] * (0.35 + 1.1 * l.a);
            let k = smooth(0.0, 1.0, (up / (long * 2.1)).clamp(0.0, 1.0));
            g = add3(g, mix3(self.p[0], self.p[2], k), v);
            s += v;
        }
        (c, g, s)
    }
    pub(super) fn aurora(&self, col: usize, row: usize, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let seed = l.seed as f32;
        let (mut c, mut o, mut t);
        if y < LAKE {
            let (sky, g, s) = self.north(x, y);
            c = add3(sky, g, 1.0);
            let (m, ma) = self.moon(x, y);
            c = mix3(c, m, ma);
            // A little of the light lies on the letters too.
            o = mul3(g, 0.55); t = 1.0 - (s * 0.42).min(0.55);
            for i in 0..2 {
                let r = self.lines[i][col];
                let a = smooth(r - 0.0012, r + 0.0012, y);
                if a <= 0.0 { continue }
                let snow = smooth(0.42, 0.62, f2(x * 26.0 + i as f32 * 9.0, (y - r) * 40.0 + x * 18.0)) * smooth(0.13, 0.0, y - r) * (1.0 - i as f32);
                let mut b = mix3(self.p[1], self.sky[1], 0.35 - 0.25 * i as f32);
                b = add3(b, mix3([1.0; 3], self.p[0], 0.45), snow * 0.20);
                b = mix3(b, mix3(self.sky[2], self.p[0], 0.18), 0.55 * smooth(0.0, 0.14, y - r) * (1.0 - 0.5 * i as f32) * (0.4 + l.haze));
                c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a;
            }
        } else {
            let d = y - LAKE;
            let z = 1.0 / (d + 0.02);
            let wv = f2((x - 0.5) * z * 1.6 + seed, z * 2.1) - 0.5;
            let u = x + wv * 0.012 * (0.3 + d * 6.0);
            let v = LAKE - d * 2.35 - wv * 0.05 * (0.2 + d * 4.0);
            let (sky, g, _) = self.north(u, v);
            c = add3(sky, g, 0.85);
            for i in 0..2 { let k = ((u * self.size.0) as isize - self.window.0 as isize).clamp(0, self.window.2 as isize - 1) as usize; let r = self.lines[i][k]; c = mix3(c, mix3(self.p[1], self.sky[1], 0.25 - 0.15 * i as f32), smooth(r - 0.004, r + 0.004, v)) }
            c = mul3(c, 0.72 - 0.30 * smooth(0.0, 0.27, d));
            c = add3(c, self.p[0], 0.10 * (-d * 60.0).exp());
            (o, t) = (c, 0.0);
        }
        let a = self.mask(0, col, row);
        if a > 0.0 { let b = add3(mul3(self.p[1], 0.42), self.p[0], 0.020 + 0.05 * smooth(1.0, 0.70, y)); c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn city(&self, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let seed = l.seed as f32;
        let mut c = self.heaven((y / 0.78).clamp(0.0, 1.0));
        c = add3(c, [1.0; 3], self.stars(x, y));
        let s = smooth(0.46, 0.80, f2(x * 2.0 + seed, y * 7.0 + x)) * smooth(0.05, 0.4, y);
        c = mix3(c, self.sky[2], 0.42 * s * (0.4 + l.haze));
        c = self.bright(c, x, y, 3.0);
        let (mut o, mut t) = ([0.0; 3], 1.0);
        let (px, py) = (1.0 / self.size.1, 1.0 / self.size.1);
        let edge = |a: f32, w: f32| (a / w + 0.5).clamp(0.0, 1.0);
        for n in 0..6 {
            let (i, k) = (n as f32, n as f32 / 5.0);
            let w = mix(0.052, 0.185, k * k * 0.75 + k * 0.25);
            let q = x * WIDE / w + i * 0.37 + seed * 0.61;
            let cell = q.floor();
            let id = cell * 1.37 + i * 101.0 + seed * 17.0;
            let hs = [h1(id), h1(id * 1.9 + 1.0), h1(id * 2.7 + 2.0), h1(id * 3.1 + 3.0)];
            // How wide it is and where in its place.
            let half = 0.5 * (0.70 + 0.27 * hs[1]);
            let mid = 0.5 + (hs[2] - 0.5) * (1.0 - 2.0 * half);
            let dx = (fract(q) - mid) * w;
            let hw = half * w;
            // The middle stays lower, so that the letters have air.
            let e = (2.0 * x - 1.0).abs();
            let tall = mix(0.25, 0.20, k) * (0.30 + 1.0 * hs[0] * hs[0].sqrt()) * mix(0.80, 1.25, smooth(0.1, 0.9, e));
            let top = mix(0.70, 1.02, k) - tall - mix(0.04, 0.02, k);
            // Its roof: flat, in steps, slanted, or with a mast.
            let kind = (hs[3] * 5.0) as i32;
            let mut roof = top;
            match kind { 1 => { let s = (dx.abs() / hw * 3.0).floor().min(2.0); roof = top + s * 0.016 * (1.0 - 0.3 * k) } 2 => roof = top + (dx / hw + 1.0) * 0.5 * hw * 0.55, 3 => roof = top + (dx.abs() / hw).powi(2) * hw * 0.5, _ => {} }
            let mut a = edge(y - roof, py * 1.2) * edge(hw - dx.abs(), px * 1.2);
            if kind == 4 || kind == 1 { let mw = 0.0011 + 0.0012 * k; a = a.max(edge(y - top + 0.055 + 0.03 * hs[1], py) * edge(mw - dx.abs(), px) * (y < top + 0.01) as u8 as f32) }
            if a <= 0.0 { continue }
            let deep = ((y - roof) / 0.42).clamp(0.0, 1.0);
            let mut b = mix3(self.p[0], self.p[1], smooth(0.0, 1.0, k * 0.92 + 0.08));
            // One side takes more of the sky.
            let side = if dx > hw * (0.10 + 0.5 * hs[2]) { 0.78 } else { 1.0 };
            b = mul3(b, side * (1.12 - 0.35 * deep));
            b = add3(b, self.sky[2], 0.05 * (1.0 - deep) * (1.0 - k));
            // Windows.
            let (ww, wh) = (mix(0.0058, 0.0125, k), mix(0.0075, 0.0165, k));
            let (u, v) = ((dx + hw) / ww, (y - top) / wh);
            let (cu, cv) = (u.floor(), v.floor());
            let last = (2.0 * hw / ww).floor();
            if y > roof + wh * 0.7 && cu >= 1.0 && cu < last - 0.5 && cv >= 1.0 && kind != 5 {
                let r = h2(cu * 0.171 + id * 0.013, cv * 0.137 + id * 0.021);
                // Whole floors are lit or dark together.
                let floor = h2(cv * 0.231 + id * 0.017, 0.37);
                let on = smooth(0.0, 0.16, l.a * 0.72 * (0.45 + 0.9 * floor) - r);
                let sz = ww * self.size.1;
                let sharp = if sz < 2.6 { 0.45 } else { let fu = 0.5 - (fract(u) - 0.5).abs(); let fv = 0.5 - (fract(v) - 0.5).abs(); ((fu - 0.20) * sz + 0.5).clamp(0.0, 1.0) * ((fv - 0.22) * wh * self.size.1 + 0.5).clamp(0.0, 1.0) };
                let h = h2(cu * 0.31 + id * 0.05, cv * 0.17);
                let glow = mix3(self.p[2], self.p[3], (h > 0.70) as u8 as f32);
                b = mix3(b, mul3(b, 0.72), sharp * 0.6);
                b = mix3(b, mul3(glow, 0.62 + 0.5 * h), sharp * on * mix(0.62, 0.95, k));
                b = add3(b, glow, on * 0.030);
            }
            // The city itself lights the mist between the houses.
            let z = l.haze * (1.0 - k * 0.80) * smooth(0.0, 0.85, deep) * 0.95;
            b = mix3(b, mix3(self.sky[2], self.p[2], 0.16), z.min(0.9));
            c = mix3(c, b, a);
            if n >= l.depth as usize { o = mix3(o, b, a); t *= 1.0 - a }
        }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn palms(&self, col: usize, row: usize, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let seed = l.seed as f32;
        let up = |x: f32, y: f32| {
            let mut c = self.heaven((y / SHORE).clamp(0.0, 1.0));
            c = add3(c, [1.0; 3], self.stars(x, y));
            c = self.bright(c, x, y, 2.6);
            let f = f2(x * 2.3 + seed, y * 15.0 + 0.8 * (x * 4.0).sin());
            let s = smooth(0.50, 0.72, f) * smooth(0.06, 0.30, y);
            // Clouds are light where the sun stands behind them.
            mix3(c, add3(mix3(self.p[0], self.sky[2], 0.40), self.orb, 0.40 * self.shine(x, y, 4.0)), l.haze * 0.85 * s)
        };
        let (mut c, mut o, mut t);
        if y < SHORE { (c, o, t) = (up(x, y), [0.0; 3], 1.0) } else {
            let d = y - SHORE;
            let z = 1.0 / (d + 0.010);
            let wv = f2((x - 0.5) * z * 1.9 + seed, z * 1.7) - 0.5;
            let w2 = n2((x - 0.5) * z * 6.0, z * 5.3 + seed) - 0.5;
            let amp = 0.30 + l.a;
            let deep = smooth(0.0, 0.24, d);
            c = mul3(up(x + wv * 0.03 * amp, (SHORE - d * 1.7 - (wv * 0.20 + w2 * 0.10) * amp * (0.2 + d * 3.0)).clamp(0.02, SHORE - 0.002)), 0.86);
            c = mix3(c, self.p[2], 0.22 + 0.50 * deep);
            if l.moon { let k = (-((x - l.mx) / (0.040 + l.mr * 0.6 + d * 0.5)).powi(2)).exp(); c = add3(c, self.orb, k * smooth(0.06, 0.34, wv + w2 * 0.8 + 0.12 * k) * 0.75) }
            c = add3(c, self.sky[2], 0.12 * smooth(0.10, 0.4, w2 + wv) * (1.0 - deep));
            (o, t) = (c, 0.0);
        }
        for (i, b) in [mix3(self.p[1], self.sky[2], 0.32), self.p[1]].into_iter().enumerate() {
            let a = self.mask(i, col, row);
            if a <= 0.0 { continue }
            let b = add3(b, self.orb, if i == 1 { 0.10 * self.shine(x, y, 3.5) } else { 0.05 });
            c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a;
        }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn meadow(&self, col: usize, row: usize, x: f32, y: f32) -> Dot {
        let mut c = self.heaven((y / 0.78).clamp(0.0, 1.0));
        c = add3(c, [1.0; 3], self.stars(x, y));
        c = self.bright(c, x, y, 2.8);
        let sun = self.shine(x, y, 2.4);
        let (mut o, mut t) = ([0.0; 3], 1.0);
        for i in 0..2 {
            let r = self.lines[i][col];
            let a = smooth(r - 0.0014, r + 0.0014, y);
            if a <= 0.0 { continue }
            let b = mix3(mix3(self.sky[2], self.p[0], 0.45 + 0.30 * i as f32), self.orb, 0.30 * sun);
            c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a;
        }
        let (px, wide) = (1.0 / self.size.1, self.size.0 / self.size.1);
        for k in 0..3 {
            let a = self.mask(k, col, row);
            let f = k as f32 / 2.0;
            if a > 0.0 {
                let mut b = mix3(self.p[0], self.p[1], 0.15 + 0.85 * f);
                // Light shines through the upper part.
                b = mix3(b, self.orb, (0.10 + 0.42 * sun) * smooth(1.0, 0.62, y) * (1.0 - 0.6 * f));
                b = mul3(b, 1.0 - 0.45 * smooth(0.82, 1.0, y));
                c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a;
            }
            for b in self.balls.iter().filter(|b| b[3] == k as f32) {
                let (dx, dy) = (x * wide - b[0], y - b[1]);
                let r = b[2];
                if dx.abs() > r * 1.35 || dy.abs() > r * 1.35 { continue }
                // An open cup seen from a little above: petals behind, the dark heart, petals before it.
                let (dx, dy) = (dx / r, dy / r);
                let lean = (b[5] * 1.6 + (b[4] - 0.5) * 0.9).clamp(-0.7, 0.7);
                let (sn, cs) = lean.sin_cos();
                let (u, v) = (dx * cs + dy * sn, -dx * sn + dy * cs);
                let e = px / r * 1.3;
                let turn = b[4] * 9.0;
                let egg = |cx: f32, cy: f32, rx: f32, ry: f32, k: f32| { let (p, q) = ((u - cx) / rx, (v - cy) / ry); let an = q.atan2(p); (p.hypot(q) - (1.0 + 0.045 * (an * 5.0 + turn + k).sin() + 0.022 * (an * 13.0 + turn * 2.0 + k).sin()), p, q) };
                let inside = |d: f32, r: f32| 1.0 - smooth(-e / r, e / r, d);
                let col = if b[4] < 0.72 { self.p[2] } else { self.p[3] };
                let light = |c: C3, k: f32| mix3(c, self.orb, k);
                let (mut q, mut a) = ([0.0; 3], 0.0f32);
                let mut put = |c: C3, m: f32| { let n = a + m * (1.0 - a); if n > 0.0 { q = mix3(q, c, m / n.max(m)) } a = n };
                for (cx, cy, rx, ry, k, dark) in [(-0.34, -0.22, 0.62, 0.56, 0.0, 0.72), (0.36, -0.20, 0.62, 0.55, 2.0, 0.66), (0.02, -0.34, 0.60, 0.50, 4.0, 0.82)] {
                    let (d, p, w) = egg(cx, cy, rx, ry, k);
                    put(light(mul3(col, dark + 0.12 * (p * 21.0 + k).sin().abs() * (1.0 - w * w) - 0.20 * smooth(-0.2, 0.9, w)), 0.10 + 0.22 * sun), inside(d, ry));
                }
                let heart = egg(0.0, -0.10, 0.30, 0.20, 1.0);
                put(mul3(self.p[1], 0.45), inside(heart.0, 0.2));
                let ring = (1.0 - smooth(0.03, 0.09, (heart.0 + 0.05).abs())) * smooth(0.2, 0.9, (u * 46.0).sin()) * (v < -0.05) as u8 as f32;
                put(mix3(self.orb, col, 0.25), ring * 0.8);
                for (cx, cy, rx, ry, k, dark) in [(0.30, 0.20, 0.62, 0.46, 3.0, 0.86), (-0.26, 0.24, 0.68, 0.48, 5.0, 1.0)] {
                    let (d, p, w) = egg(cx, cy, rx, ry, k);
                    put(light(mul3(col, dark * (0.92 + 0.10 * smooth(-1.0, 0.2, -w)) - 0.09 * (p * 17.0 + k).sin().abs() * (1.0 - w * w).max(0.0)), 0.10 + 0.30 * smooth(-0.35, -1.0, w) + 0.12 * sun), inside(d, ry));
                }
                if a <= 0.0 { continue }
                c = mix3(c, q, a); o = mix3(o, q, a); t *= 1.0 - a;
            }
        }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn paper(&self, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let seed = l.seed as f32;
        // How far from the middle, for the hole in sheet `i`.
        let far = |i: f32, x: f32, y: f32| {
            let (u, v) = ((x - 0.5) * WIDE, y - self.s.y - 0.02);
            let n = n2(u * 1.25 + i * 5.3 + seed * 2.1, v * 1.55 + i * 3.1 + seed) + 0.45 * n2(u * 2.7 + i * 9.1 + seed, v * 2.9 - i * 4.0);
            (u.abs().powf(2.3) * 0.52 + (v * if v > 0.0 { 1.78 } else { 1.50 }).abs().powf(2.3)).powf(1.0 / 2.3) + (n - 0.72) * 0.40 * l.a
        };
        let grain = (h2(x * 731.0 + y * 13.0, y * 517.0 + x * 7.0) - 0.5) * 0.014 + (n2(x * 420.0, y * 260.0) - 0.5) * 0.016;
        let g = |i: f32| 0.70 - 0.066 * i;
        // From the deepest sheet up to the nearest.
        let mut c = mix3(self.sky[0], self.sky[1], smooth(0.1, 0.9, y));
        c = mix3(c, self.sky[2], 0.55 * (-((x - 0.5) * WIDE).hypot(y - self.s.y) * 2.6).exp());
        let (mut o, mut t) = ([0.0; 3], 1.0);
        for n in (0..6).rev() {
            let i = n as f32;
            let over = n + (l.depth as usize) < 5;
            let d = far(i, x, y) - g(i);
            // The light comes from above and the left: shadow falls to the other side.
            let s = far(i, x - 0.010, y - 0.024) - g(i);
            let sh = 1.0 - l.d * (0.62 * smooth(-0.075, 0.015, s) + 0.18 * smooth(-0.20, 0.0, s));
            c = mul3(c, sh);
            if over { o = mul3(o, sh); t *= sh }
            let w = 1.4 / self.size.1;
            let a = smooth(-w, w, d);
            if a <= 0.0 { continue }
            let k = i / 5.0;
            let mut b = if k < 0.5 { mix3(self.p[0], self.p[1], k * 2.0) } else { mix3(self.p[1], self.p[2], k * 2.0 - 1.0) };
            b = mul3(b, 1.03 - 0.10 * y + grain);
            // The cut edge catches some light.
            b = add3(b, [1.0; 3], 0.20 * (1.0 - smooth(0.0, w * 2.6, d)) * smooth(0.9, 0.1, y));
            c = mix3(c, b, a);
            if over { o = mix3(o, b, a); t *= 1.0 - a }
        }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn balls(&self, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let wide = self.size.0 / self.size.1;
        let mut c = mix3(self.sky[0], self.sky[1], smooth(0.0, 1.0, 0.75 * y + 0.35 * x - 0.05));
        c = mix3(c, self.sky[2], 0.30 * (-((x - 0.20) * WIDE).hypot(y - 0.02) * 2.4).exp());
        let (mut o, mut t) = ([0.0; 3], 1.0);
        let u = x * wide;
        // Shadows on the wall, softer the further it is.
        for b in &self.balls { let r = b[2]; let d = ((u - b[0] - r * 0.55).hypot(y - b[1] - r * 0.95)) / r; c = mul3(c, 1.0 - 0.30 * l.d * smooth(1.55, 0.25, d)) }
        for b in &self.balls {
            let r = b[2];
            let front = b[3] > 0.0;
            if front { let d = (u - b[0] - r * 0.22).hypot(y - b[1] - r * 0.40) / r; let s = 1.0 - 0.42 * l.d * smooth(1.35, 0.55, d); if s < 1.0 { c = mul3(c, s); o = mul3(o, s); t *= s } }
            let (dx, dy) = ((u - b[0]) / r, (y - b[1]) / r);
            let q = dx * dx + dy * dy;
            let e = 1.3 / (self.size.1 * r);
            if q > (1.0 + e) * (1.0 + e) { continue }
            let a = 1.0 - smooth(1.0 - e, 1.0 + e, q.sqrt());
            let z = (1.0 - q).max(0.0).sqrt();
            // Two colours in one ball, along a line of its own.
            let w = (b[4] * 3.999) as usize;
            let (m, n) = (self.p[w], self.p[w ^ 1]);
            let lean = dx * (b[5] * 6.0).cos() + dy * (b[5] * 6.0).sin();
            let base = mix3(m, mix3(m, n, 0.75), smooth(-0.8, 0.9, lean));
            let light = (-0.50 * dx - 0.68 * dy + 0.54 * z).max(0.0);
            let mut k = mix3(mul3(mix3(base, n, 0.25), 0.50), mul3(base, 1.08), smooth(0.0, 0.95, light));
            // What comes back from the wall below, and the edge.
            k = add3(k, mix3(self.sky[1], base, 0.4), 0.20 * smooth(0.2, 1.0, 0.5 * dx + 0.8 * dy) * (1.0 - z));
            let rim = (1.0 - z).powi(3);
            k = mix3(k, mix3(self.sky[2], [1.0; 3], 0.4), 0.42 * rim * smooth(0.6, -0.8, dy));
            // A window that shines on it, and a small sharp light.
            let (hx, hy) = (dx + 0.40, dy + 0.50);
            let gloss = 0.35 + 0.65 * l.b;
            k = add3(k, [1.0; 3], gloss * (0.55 * (-(hx * hx * 9.0 + hy * hy * 13.0)).exp() + 0.65 * smooth(0.17, 0.10, (hx * 1.05).hypot(hy * 1.35))));
            c = mix3(c, k, a);
            if front { o = mix3(o, k, a); t *= 1.0 - a }
        }
        Dot { all: c, over: o, through: t }
    }

    pub(super) fn grid(&self, col: usize, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let (mut c, mut o, mut t);
        let px = 1.0 / self.size.1;
        if y < FLOOR {
            c = self.heaven((y / FLOOR).clamp(0.0, 1.0));
            c = add3(c, [1.0; 3], self.stars(x, y));
            // The great sun, cut into stripes.
            let (cx, cy, r) = (0.5, FLOOR - 0.265, 0.315);
            let d = ((x - cx) * WIDE).hypot(y - cy);
            c = add3(c, self.p[0], 0.55 * (-(d - r).max(0.0) * 6.5).exp());
            let k = ((y - cy + r) / (2.0 * r)).clamp(0.0, 1.0);
            let bars = if k > 0.42 { let q = (k - 0.42) * 14.5; let thick = 0.10 + 0.62 * (k - 0.42) / 0.58; ((fract(q) - thick).abs().min((1.0 - fract(q)).abs().max(0.0)) / (px / (2.0 * r) * 14.5 * 1.4)).clamp(0.0, 1.0) * (fract(q) > thick) as u8 as f32 } else { 1.0 };
            let a = (1.0 - smooth(r - px, r + px, d)) * bars;
            c = mix3(c, mix3(self.p[2], self.p[0], smooth(0.12, 0.95, k)), a);
            (o, t) = ([0.0; 3], 1.0);
        } else {
            let d = y - FLOOR;
            let z = 0.115 / (d + 0.0022);
            let u = (x - 0.5) * WIDE * z * 7.0;
            let v = z * 7.4 + l.seed as f32 * 0.13;
            // Lines thinner than a point fade instead of trembling.
            let (wu, wv) = (z * 7.0 * px * 1.6, 7.4 * z * z / 0.115 * px * 1.6);
            let line = |v: f32, w: f32| { let q = 0.5 - (fract(v) - 0.5).abs(); let w = w + 0.022; (1.0 - smooth(w * 0.5, w * 1.5, q)) * (0.030 / w).min(1.0) + 0.24 * (1.0 - smooth(0.0, 0.30, q)) * (0.12 / w).min(1.0) };
            let s = line(u, wu).max(line(v, wv));
            c = mix3(self.p[1], self.sky[1], 0.55 * (-d * 9.0).exp());
            c = add3(c, self.p[3], s * smooth(0.0, 0.03, d) * (0.45 + 0.8 * l.a));
            // The sun again, on the floor.
            c = add3(c, self.p[0], 0.40 * (-((x - 0.5) * WIDE / (0.30 + d * 0.8)).powi(2)).exp() * (-d * 7.0).exp());
            c = add3(c, self.sky[2], 0.75 * (-d * 85.0).exp());
            (o, t) = (c, 0.0);
        }
        for i in 0..2 {
            let r = self.lines[i][col];
            if y >= FLOOR { break }
            let a = smooth(r - px, r + px, y);
            // The edge is a glowing tube.
            let slope = if col > 0 && col + 1 < self.window.2 { (self.lines[i][col + 1] - self.lines[i][col - 1]) * 0.5 * self.size.1 } else { 0.0 };
            let e = (y - r) / (1.0 + slope * slope).sqrt();
            let tube = [self.p[3], self.p[0]][i];
            let b = mix3(mul3(self.p[1], 1.25 - 0.4 * i as f32), tube, 0.16 * smooth(0.16, 0.0, y - r));
            c = mix3(c, b, a); o = mix3(o, b, a); t *= 1.0 - a;
            let g = (0.40 * (-e.abs() * 85.0).exp() + (1.0 - smooth(0.0010, 0.0010 + px * 1.8, e.abs()))) * (0.45 + 0.8 * l.a);
            if g > 0.004 { let k = 1.0 - (g * 0.6).min(1.0); c = add3(mul3(c, k), tube, g); o = add3(mul3(o, k), tube, g); t *= k }
        }
        Dot { all: c, over: o, through: t }
    }
}
