//! What somebody meant to draw: a line made by hand becomes the true circle, ellipse, four-sided form or straight line it stands for.
//! It is measured how far the drawing lies from each, once, when the hand rests at its end. Whatever is none of them stays as it was drawn. No drawing and no Windows calls here.
use crate::shape::{P, Seg};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// What a line on the picture is, and what its points say. All but the first are true forms, and stay so however they are moved, stretched or turned.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Form {
    /// Drawn by hand: every point of it.
    #[default] Free,
    /// Two ends.
    Line,
    /// Four corners.
    Four,
    /// The middle of a circle, and the ends of two half axes.
    Round,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Found { pub form: Form, pub p: Vec<P> }

type D = (f64, f64);
fn far(a: D, b: D) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }
fn mid(a: D, b: D) -> D { ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0) }
fn less(a: D, b: D) -> D { (a.0 - b.0, a.1 - b.1) }
fn cross(a: D, b: D) -> f64 { a.0 * b.1 - a.1 * b.0 }
fn dot(a: D, b: D) -> f64 { a.0 * b.0 + a.1 * b.1 }
fn angle(a: D, b: D) -> f64 { (b.1 - a.1).atan2(b.0 - a.0) }
/// How far an angle is from the next multiple of `by`.
fn off(a: f64, by: f64) -> f64 { a - (a / by).round() * by }
const fn deg(v: f64) -> f64 { v * PI / 180.0 }

/// The same way in steps of one length.
fn even(p: &[D], n: usize, closed: bool) -> Vec<D> {
    let way: Vec<D> = p.iter().copied().chain(closed.then_some(p[0])).collect();
    let step = way.windows(2).map(|w| far(w[0], w[1])).sum::<f64>() / if closed { n } else { n - 1 } as f64;
    let (mut o, mut at, mut need, mut i) = (vec![way[0]], way[0], step, 1);
    while o.len() < n {
        let Some(&to) = way.get(i) else { o.push(way[way.len() - 1]); continue };
        let s = far(at, to);
        if s >= need && s > 0.0 { let t = need / s; at = (at.0 + (to.0 - at.0) * t, at.1 + (to.1 - at.1) * t); o.push(at); need = step } else { need -= s; at = to; i += 1 }
    }
    o
}

/// The straight line that lies best between points in a row, and how far they are from it, squared and summed.
struct Fit { at: D, way: D }
impl Fit {
    fn cut(&self, o: &Fit) -> Option<D> { let c = cross(self.way, o.way); if c.abs() < 0.2 { return None } let t = cross(less(o.at, self.at), o.way) / c; Some((self.at.0 + t * self.way.0, self.at.1 + t * self.way.1)) }
    fn foot(&self, p: D) -> D { let t = dot(less(p, self.at), self.way); (self.at.0 + t * self.way.0, self.at.1 + t * self.way.1) }
}
struct Sums(Vec<[f64; 5]>);
impl Sums {
    fn new(p: impl Iterator<Item = D>) -> Self { let mut o = vec![[0.0; 5]]; for p in p { let l = o[o.len() - 1]; o.push([l[0] + p.0, l[1] + p.1, l[2] + p.0 * p.0, l[3] + p.1 * p.1, l[4] + p.0 * p.1]) } Self(o) }
    /// From the point `i` to the point `j`, both of them too: middle, spread along x and y, and together.
    fn spread(&self, i: usize, j: usize) -> (D, f64, f64, f64) {
        let (n, s) = ((j - i + 1) as f64, std::array::from_fn::<f64, 5, _>(|k| self.0[j + 1][k] - self.0[i][k]));
        let c = (s[0] / n, s[1] / n);
        (c, s[2] - n * c.0 * c.0, s[3] - n * c.1 * c.1, s[4] - n * c.0 * c.1)
    }
    fn off(&self, i: usize, j: usize) -> f64 { let (_, x, y, b) = self.spread(i, j); ((x + y) / 2.0 - ((x - y) / 2.0).hypot(b)).max(0.0) }
    fn line(&self, i: usize, j: usize) -> Fit { let (at, x, y, b) = self.spread(i, j); let a = 0.5 * (2.0 * b).atan2(x - y); Fit { at, way: (a.cos(), a.sin()) } }
}

/// So many points are looked at.
const N: usize = 96;
const M: usize = 72;
/// The best places for corners: for each number of straight sides up to `most` how far the points are from them, and where the sides begin. `near(i, j)`: that for one side.
fn split(n: usize, most: usize, start: usize, near: &dyn Fn(usize, usize) -> f64) -> Vec<(f64, Vec<usize>)> {
    const LEAST: usize = 3;
    let mut best = vec![vec![(f64::INFINITY, 0); n + 1]; most + 1];
    best[0][0] = (0.0, 0);
    for k in 1..=most { for j in LEAST..=n { for i in 0..=j - LEAST { let v = best[k - 1][i].0; if v < best[k][j].0 { let v = v + near(start + i, start + j); if v < best[k][j].0 { best[k][j] = (v, i) } } } } }
    (0..=most).map(|k| { let (mut at, mut j) = (vec![], n); for k in (1..=k).rev() { j = best[k][j].1; at.push(j) } at.reverse(); (best[k][n].0, at) }).collect()
}

/// What the line was meant to be, or nothing if it is only itself.
pub fn find(raw: &[P]) -> Option<Found> {
    let mut p: Vec<D> = vec![];
    for q in raw { let q = (q.0 as f64, q.1 as f64); if p.last().is_none_or(|l| far(*l, q) > 1e-3) { p.push(q) } }
    if p.len() < 2 { return None }
    let q = even(&p, N, false);
    let step = q.windows(2).map(|w| far(w[0], w[1])).sum::<f64>() / (N - 1) as f64;
    let (a, b) = q.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))));
    let size = far(a, b);
    if size < 1.0 { return None }
    let sums = Sums::new(q.iter().copied());
    // Straight, also when it went there and back.
    if (sums.off(0, N - 1) / N as f64).sqrt() < 0.03 * size && far(q[0], q[N - 1]) > 0.8 * size { return Some(line(q[0], q[N - 1], &sums.line(0, N - 1))) }
    // Where it closes. The hand often goes past the place where it began, or stops short of it.
    let (mut best, mut i0, mut j0) = (f64::MAX, 0, N - 1);
    for i in 0..N * 3 / 10 { for j in N * 7 / 10..N { let v = far(q[i], q[j]) + 0.35 * step * (i + N - 1 - j) as f64; if v < best { (best, i0, j0) = (v, i, j) } } }
    if far(q[i0], q[j0]) > 0.25 * size { return None }
    let (form, p) = closed(&even(&q[i0..=j0], M, true))?;
    Some(Found { form, p: p.into_iter().map(|p| (p.0 as f32, p.1 as f32)).collect() })
}
/// A straight line from about `a` to about `b`. One that is nearly level or upright is meant to be.
fn line(a: D, b: D, fit: &Fit) -> Found {
    let (a, b) = (fit.foot(a), fit.foot(b));
    let (c, n, f) = (mid(a, b), far(a, b) / 2.0, angle(a, b));
    let f = if off(f, FRAC_PI_2).abs() < deg(5.0) { f - off(f, FRAC_PI_2) } else { f };
    let (s, k) = (n * f.sin(), n * f.cos());
    Found { form: Form::Line, p: vec![((c.0 - k) as f32, (c.1 - s) as f32), ((c.0 + k) as f32, (c.1 + s) as f32)] }
}

/// Sides that are nearly level or upright become so. `sides`: the points at which they begin.
fn level(v: &mut [D], sides: &[usize], by: f64) {
    let n = v.len();
    for &i in sides {
        let (j, f) = ((i + 1) % n, angle(v[i], v[(i + 1) % n]));
        if off(f, PI).abs() < deg(by) { let y = (v[i].1 + v[j].1) / 2.0; (v[i].1, v[j].1) = (y, y) } else if off(f + FRAC_PI_2, PI).abs() < deg(by) { let x = (v[i].0 + v[j].0) / 2.0; (v[i].0, v[j].0) = (x, x) }
    }
}

fn closed(c: &[D]) -> Option<(Form, Vec<D>)> {
    let next = |i: usize| c[(i + 1) % M];
    // Its middle, how much it covers, and how that is spread.
    let area = (0..M).map(|i| cross(c[i], next(i))).sum::<f64>() / 2.0;
    let r = (area.abs() / PI).sqrt();
    let size = far(c.iter().fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1))), c.iter().fold((f64::MIN, f64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1))));
    let sums = Sums::new(c.iter().chain(c).chain(c).copied());
    if r < 0.09 * size { return None }
    let o = c[0];
    let (mut m, mut xx, mut yy, mut xy) = ((0.0, 0.0), 0.0, 0.0, 0.0);
    for i in 0..M { let (p, q) = (less(c[i], o), less(next(i), o)); let k = cross(p, q) / area; m = (m.0 + (p.0 + q.0) * k / 6.0, m.1 + (p.1 + q.1) * k / 6.0); xx += (p.0 * p.0 + p.0 * q.0 + q.0 * q.0) * k / 12.0; yy += (p.1 * p.1 + p.1 * q.1 + q.1 * q.1) * k / 12.0; xy += (p.0 * q.1 + 2.0 * p.0 * p.1 + 2.0 * q.0 * q.1 + q.0 * p.1) * k / 24.0 }
    let (xx, yy, xy, mid) = (xx - m.0 * m.0, yy - m.1 * m.1, xy - m.0 * m.1, (m.0 + o.0, m.1 + o.1));
    let (s, d, tilt) = ((xx + yy) / 2.0, ((xx - yy) / 2.0).hypot(xy), 0.5 * (2.0 * xy).atan2(xx - yy));
    let (long, short) = (2.0 * (s + d).max(0.0).sqrt(), 2.0 * (s - d).max(0.0).sqrt());
    // How far it is from the ellipse that is spread the same.
    let round = if short < 0.05 * long { f64::MAX } else { (c.iter().map(|p| { let p = less(*p, mid); ((dot(p, (tilt.cos(), tilt.sin())) / long).hypot(cross((tilt.cos(), tilt.sin()), p) / short) - 1.0).powi(2) }).sum::<f64>() / M as f64).sqrt() };
    // How often it goes around.
    let soft: Vec<D> = (0..M).map(|i| { let w = [1.0, 2.0, 3.0, 2.0, 1.0]; let at = |k: usize| c[(i + M + k - 2) % M]; ((0..5).map(|k| at(k).0 * w[k]).sum::<f64>() / 9.0, (0..5).map(|k| at(k).1 * w[k]).sum::<f64>() / 9.0) }).collect();
    let turns = (0..M).map(|i| { let (a, b) = (less(soft[(i + 1) % M], soft[i]), less(soft[(i + 2) % M], soft[(i + 1) % M])); cross(a, b).atan2(dot(a, b)) }).sum::<f64>().abs() / TAU;
    // The best corners for each number of sides, wherever the first may be.
    let near: Vec<f64> = (0..M).flat_map(|i| (0..=M).map(move |j| (i, j))).map(|(i, j)| sums.off(i, i + j)).collect();
    let mut ways: Vec<(f64, Vec<usize>)> = vec![(f64::MAX, vec![]); 7];
    for a in 0..M { for (k, w) in split(M, 6, a, &|i, j| near[(i % M) * (M + 1) + j - i]).into_iter().enumerate() { if w.0 < ways[k].0 { ways[k] = (w.0, w.1.iter().map(|i| (a + i) % M).collect()) } } }
    let e = |k: usize| (ways[k].0 / M as f64).sqrt() / r;
    if !(0.6..1.4).contains(&turns) { return None }
    // Four sides say it well, and much better than a circle does. Three, five or six that do say that it is neither.
    let says = |k: usize, most: f64| e(k) < most && e(k) < 0.55 * round;
    if says(3, 0.075) { return None }
    if says(4, 0.052) {
        let at = &ways[4].1;
        let sides: Vec<Fit> = (0..4).map(|i| { let (a, b) = (at[i], at[(i + 1) % 4]); sums.line(a, if b > a { b } else { b + M }) }).collect();
        return Some((Form::Four, four((0..4).map(|i| { let p = c[at[i]]; sides[(i + 3) % 4].cut(&sides[i]).filter(|c| far(*c, p) < 0.45 * r).unwrap_or(p) }).collect())));
    }
    if says(5, 0.034) || says(6, 0.028) { return None }
    if round < 0.09 {
        let (tilt, long, short) = if short > 0.75 * long { let r = (long * short).sqrt(); (0.0, r, r) } else if off(tilt, FRAC_PI_2).abs() < deg(15.0) { (tilt - off(tilt, FRAC_PI_2), long, short) } else { (tilt, long, short) };
        let (s, k) = tilt.sin_cos();
        return Some((Form::Round, vec![mid, (mid.0 + long * k, mid.1 + long * s), (mid.0 - short * s, mid.1 + short * k)]));
    }
    None
}

fn four(mut v: Vec<D>) -> Vec<D> {
    let side = |v: &[D], i: usize| (angle(v[i % 4], v[(i + 1) % 4]), far(v[i % 4], v[(i + 1) % 4]));
    let mid = ((v[0].0 + v[1].0 + v[2].0 + v[3].0) / 4.0, (v[0].1 + v[1].1 + v[2].1 + v[3].1) / 4.0);
    let turn = |i: usize| off(side(&v, i + 1).0 - side(&v, i).0, PI).abs();
    let right = (0..4).all(|i| turn(i) > deg(68.0));
    // How the four sides lie together, as if all of them went the same way.
    let base = side(&v, 0).0;
    let (mut sum, mut all) = (0.0, 0.0);
    for i in 0..4 { let (f, n) = side(&v, i); sum += off(f - base, FRAC_PI_2) * n; all += n }
    let lie = off(base + sum / all, FRAC_PI_2);
    // On its corner, and even on both sides: a diamond.
    let (a, b) = if off(angle(v[0], v[2]), PI).abs() < deg(45.0) { (0, 1) } else { (1, 0) };
    let (wide, high) = (far(v[a], v[a + 2]) / 2.0, far(v[b], v[b + 2]) / 2.0);
    if (!right || lie.abs() > deg(27.0)) && off(angle(v[a], v[a + 2]), PI).abs() < deg(14.0) && off(angle(v[b], v[b + 2]) + FRAC_PI_2, PI).abs() < deg(14.0) && far(self::mid(v[a], v[a + 2]), self::mid(v[b], v[b + 2])) < 0.2 * wide.min(high) {
        let (w, h) = if (wide / high).max(high / wide) < 1.17 { ((wide + high) / 2.0, (wide + high) / 2.0) } else { (wide, high) };
        return vec![(mid.0, mid.1 - h), (mid.0 + w, mid.1), (mid.0, mid.1 + h), (mid.0 - w, mid.1)];
    }
    if right {
        let (mut w, mut h) = ((side(&v, 0).1 + side(&v, 2).1) / 2.0, (side(&v, 1).1 + side(&v, 3).1) / 2.0);
        if (w / h).max(h / w) < 1.17 { w = (w + h) / 2.0; h = w }
        let lie = if lie.abs() < deg(14.0) { 0.0 } else { lie };
        // Along the first side, and across it to where the third corner is.
        let f = lie + (off(base - lie, TAU) / FRAC_PI_2).round() * FRAC_PI_2;
        let ((s, k), across) = (f.sin_cos(), cross(less(v[1], v[0]), less(v[2], v[1])).signum());
        let at = |x: f64, y: f64| (mid.0 + x * w / 2.0 * k - y * across * h / 2.0 * s, mid.1 + x * w / 2.0 * s + y * across * h / 2.0 * k);
        return vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
    }
    let apart = |v: &[D], i: usize| off(side(v, i).0 - side(v, i + 2).0, PI).abs();
    if apart(&v, 0) < deg(13.0) && apart(&v, 1) < deg(13.0) {
        // Leaning: both pairs of sides go the same way.
        let (x, y) = ((less(v[1], v[0]), less(v[2], v[3])), (less(v[3], v[0]), less(v[2], v[1])));
        let (mut x, mut y) = (self::mid(x.0, x.1), self::mid(y.0, y.1));
        for d in [&mut x, &mut y] { let f = d.1.atan2(d.0); if off(f, FRAC_PI_2).abs() < deg(12.0) { let (n, f) = (d.0.hypot(d.1), f - off(f, FRAC_PI_2)); *d = (n * f.cos(), n * f.sin()) } }
        let at = |a: f64, b: f64| (mid.0 + a * x.0 / 2.0 + b * y.0 / 2.0, mid.1 + a * x.1 / 2.0 + b * y.1 / 2.0);
        return vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
    }
    for i in 0..2 {
        // Two level sides, one longer than the other, mostly with its middle over that of the other.
        let (f, g) = (side(&v, i).0, side(&v, i + 2).0);
        if apart(&v, i) < deg(15.0) && off(f, FRAC_PI_2).abs() < deg(13.0) && off(g, FRAC_PI_2).abs() < deg(13.0) {
            level(&mut v, &[i, i + 2], 13.5);
            let flat = off(f, PI).abs() < deg(45.0);
            let get = |p: D| if flat { p.0 } else { p.1 };
            let (a, b, c, d) = (get(v[i]), get(v[i + 1]), get(v[i + 2]), get(v[(i + 3) % 4]));
            let (m, n, all) = ((a + b) / 2.0, (c + d) / 2.0, (a - b).abs().max((c - d).abs()));
            if (m - n).abs() < 0.12 * all { let o = (m + n) / 2.0; for (j, by) in [(i, o - m), (i + 1, o - m), (i + 2, o - n), ((i + 3) % 4, o - n)] { if flat { v[j].0 += by } else { v[j].1 += by } } }
            return v;
        }
    }
    let sides = [0, 1, 2, 3];
    level(&mut v, &sides, 7.0);
    v
}
/// How a form is drawn.
pub fn draw(form: Form, p: &[P]) -> Vec<Seg> {
    match form {
        Form::Free => {
            let mut o = vec![Seg::M(p[0])];
            for w in p.windows(2) { o.push(Seg::Q(w[0], ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0))) }
            o.push(Seg::L(p[p.len() - 1]));
            o
        }
        Form::Round => {
            // Four curves that nobody can tell from the true one.
            let (c, u, v) = (p[0], (p[1].0 - p[0].0, p[1].1 - p[0].1), (p[2].0 - p[0].0, p[2].1 - p[0].1));
            let at = |x: f32, y: f32| (c.0 + x * u.0 + y * v.0, c.1 + x * u.1 + y * v.1);
            const K: f32 = 0.552_284_8;
            vec![Seg::M(at(1.0, 0.0)), Seg::C(at(1.0, K), at(K, 1.0), at(0.0, 1.0)), Seg::C(at(-K, 1.0), at(-1.0, K), at(-1.0, 0.0)), Seg::C(at(-1.0, -K), at(-K, -1.0), at(0.0, -1.0)), Seg::C(at(K, -1.0), at(1.0, -K), at(1.0, 0.0)), Seg::Z]
        }
        Form::Line => vec![Seg::M(p[0]), Seg::L(p[1])],
        Form::Four => vec![Seg::M(p[0]), Seg::L(p[1]), Seg::L(p[2]), Seg::L(p[3]), Seg::Z],
    }
}
/// The same as many points along it.
pub fn along(form: Form, p: &[P]) -> Vec<P> {
    match form {
        Form::Round => (0..=64).map(|i| { let (s, k) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos(); (p[0].0 + k * (p[1].0 - p[0].0) + s * (p[2].0 - p[0].0), p[0].1 + k * (p[1].1 - p[0].1) + s * (p[2].1 - p[0].1)) }).collect(),
        Form::Four => p.iter().chain(p.first()).copied().collect(),
        _ => p.to_vec(),
    }
}
/// How far a point is from the straight way between two others.
pub fn apart(p: P, a: P, b: P) -> f32 { let q = foot(p, a, b); (p.0 - q.0).hypot(p.1 - q.1) }
fn foot(p: P, a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (a.0 + t * dx, a.1 + t * dy)
}
/// A line on its way to its form: each point goes to the nearest place on it. `t`: 0 as it was drawn, 1 there.
pub fn between(hand: &[P], form: Form, p: &[P], t: f32) -> Vec<P> {
    let to = along(form, p);
    hand.iter().map(|&q| {
        let n = to.windows(2).map(|w| foot(q, w[0], w[1])).min_by(|a, b| (a.0 - q.0).hypot(a.1 - q.1).total_cmp(&(b.0 - q.0).hypot(b.1 - q.1))).unwrap_or(q);
        (q.0 + (n.0 - q.0) * t, q.1 + (n.1 - q.1) * t)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// By hand: from corner to corner, with a shake that is always the same.
    fn hand(v: &[P], shake: f32) -> Vec<P> {
        let mut o = vec![];
        for (k, w) in v.windows(2).enumerate() { for i in 0..24 { let (t, n) = (i as f32 / 24.0, (k * 24 + i) as f32); o.push((w[0].0 + (w[1].0 - w[0].0) * t + shake * (n * 0.31).sin(), w[0].1 + (w[1].1 - w[0].1) * t + shake * (n * 0.23 + 1.0).cos())) } }
        o.push(v[v.len() - 1]);
        o
    }
    fn round(a: f32, b: f32, lie: f32, end: f32) -> Vec<P> { let (s, k) = lie.to_radians().sin_cos(); (0..=90).map(|i| { let t = i as f32 / 90.0 * end; let (x, y) = (a * t.cos() * (1.0 + 0.03 * (3.0 * t).sin()), b * t.sin()); (200.0 + x * k - y * s, 200.0 + x * s + y * k) }).collect() }
    fn axes(f: &Found) -> (f32, f32) { let n = |i: usize| (f.p[i].0 - f.p[0].0).hypot(f.p[i].1 - f.p[0].1); (n(1), n(2)) }
    /// The length of each side, and how far it is from level, in degrees.
    fn sides(f: &Found) -> Vec<(f32, f32)> { (0..4).map(|i| { let (a, b) = (f.p[i], f.p[(i + 1) % 4]); ((b.0 - a.0).hypot(b.1 - a.1), (b.1 - a.1).atan2(b.0 - a.0).to_degrees()) }).collect() }
    #[test]
    fn circles_and_ellipses() {
        for end in [6.0, 6.28, 6.9] {
            let f = find(&round(80.0, 74.0, 0.0, end)).unwrap();
            let (a, b) = axes(&f);
            assert!(f.form == Form::Round && (a - b).abs() < 0.01 && (a - 77.0).abs() < 3.0, "{end} {f:?}");
        }
        let f = find(&round(90.0, 45.0, 6.0, 6.3)).unwrap();
        assert!(f.form == Form::Round && (f.p[1].1 - f.p[0].1).abs() < 0.01 && (axes(&f).0 - 90.0).abs() < 4.0 && (axes(&f).1 - 45.0).abs() < 3.0, "nearly level is level: {f:?}");
        let f = find(&round(90.0, 45.0, 40.0, 6.3)).unwrap();
        assert!(((f.p[1].1 - f.p[0].1).atan2(f.p[1].0 - f.p[0].0).to_degrees() - 40.0).abs() < 4.0);
    }
    #[test]
    fn four_sides_of_every_kind() {
        // Nearly even sides make a square, others a rectangle, and both stand level.
        let f = find(&hand(&[(100.0, 100.0), (204.0, 95.0), (208.0, 200.0), (98.0, 196.0), (101.0, 104.0)], 1.5)).unwrap();
        let s = sides(&f);
        assert!(f.form == Form::Four && s.iter().all(|a| (a.0 - s[0].0).abs() < 0.1 && (a.1 / 90.0 - (a.1 / 90.0).round()).abs() < 1e-3), "{s:?}");
        let f = find(&hand(&[(100.0, 100.0), (300.0, 106.0), (296.0, 200.0), (103.0, 197.0), (99.0, 95.0)], 2.0)).unwrap();
        let s = sides(&f);
        assert!((s[0].0 - s[2].0).abs() < 0.1 && s[0].0.max(s[1].0) > 1.8 * s[0].0.min(s[1].0) && s.iter().all(|a| (a.1 / 90.0 - (a.1 / 90.0).round()).abs() < 1e-3), "{s:?}");
        // On its corner.
        let f = find(&hand(&[(200.0, 100.0), (262.0, 203.0), (198.0, 300.0), (140.0, 198.0), (202.0, 104.0)], 1.5)).unwrap();
        assert!(f.form == Form::Four && (f.p[0].0 - f.p[2].0).abs() < 0.01 && (f.p[1].1 - f.p[3].1).abs() < 0.01, "{f:?}");
        // Narrower above, and leaning.
        let f = find(&hand(&[(150.0, 100.0), (250.0, 104.0), (302.0, 200.0), (98.0, 197.0), (151.0, 101.0)], 1.0)).unwrap();
        assert!((f.p[0].1 - f.p[1].1).abs() < 0.01 && (f.p[2].1 - f.p[3].1).abs() < 0.01 && (sides(&f)[0].0 - sides(&f)[2].0).abs() > 60.0, "{f:?}");
        let f = find(&hand(&[(160.0, 100.0), (320.0, 103.0), (262.0, 200.0), (98.0, 198.0), (160.0, 102.0)], 1.0)).unwrap();
        assert!((sides(&f)[0].0 - sides(&f)[2].0).abs() < 0.1 && (sides(&f)[1].0 - sides(&f)[3].0).abs() < 0.1, "{f:?}");
    }
    #[test]
    fn straight_lines() {
        let f = find(&hand(&[(100.0, 100.0), (300.0, 108.0)], 2.0)).unwrap();
        assert!(f.form == Form::Line && f.p[0].1 == f.p[1].1 && f.p[0].0 < 110.0 && f.p[1].0 > 290.0, "{f:?}");
        let f = find(&hand(&[(300.0, 300.0), (120.0, 160.0)], 2.0)).unwrap();
        assert!(f.form == Form::Line && (f.p[1].0 - 120.0).hypot(f.p[1].1 - 160.0) < 6.0, "it ends where the hand is: {f:?}");
    }
    #[test]
    fn everything_else_stays_as_it_was_drawn() {
        let wave: Vec<P> = (0..200).map(|i| (100.0 + i as f32 * 1.5, 200.0 + 30.0 * (i as f32 * 0.12).sin())).collect();
        let curl: Vec<P> = (0..300).map(|i| { let t = i as f32 * 0.06; (200.0 + 5.0 * t * t.cos(), 200.0 + 5.0 * t * t.sin()) }).collect();
        let three = hand(&[(200.0, 100.0), (300.0, 260.0), (100.0, 262.0), (201.0, 103.0)], 1.5);
        let corner = hand(&[(100.0, 100.0), (200.0, 100.0), (200.0, 220.0)], 1.5);
        let star: Vec<P> = [0, 2, 4, 1, 3, 0].map(|i| { let a = i as f32 * std::f32::consts::TAU / 5.0; (200.0 + 80.0 * a.sin(), 200.0 - 80.0 * a.cos()) }).to_vec();
        for (n, v) in [("wave", wave), ("curl", curl), ("three sides", three), ("corner", corner), ("star", hand(&star, 1.0)), ("half a circle", round(80.0, 80.0, 0.0, 3.4)), ("a point", vec![(5.0, 5.0); 9]), ("nothing", vec![])] { assert_eq!(find(&v), None, "{n}") }
    }
    #[test]
    fn the_way_to_a_form_begins_as_drawn_and_ends_on_it() {
        let v = round(80.0, 74.0, 0.0, 6.4);
        let f = find(&v).unwrap();
        assert_eq!(between(&v, f.form, &f.p, 0.0), v);
        let r = axes(&f).0;
        assert!(between(&v, f.form, &f.p, 1.0).iter().all(|q| ((q.0 - f.p[0].0).hypot(q.1 - f.p[0].1) - r).abs() < 0.3));
    }
}
