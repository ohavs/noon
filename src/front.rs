//! A picture of the user's own gets a front: what is nearer than the clock, cut along the edges of the picture, and what lies under those edges.
//! It starts from a small and rough map of how near everything is (see `depth`). Near is 1.
use crate::scene::Sheet;
use std::thread;

/// How near everything is, 0 to 255, stretched over the whole picture.
pub struct Deep { pub w: usize, pub h: usize, pub z: Vec<u8> }
/// The numbers of the model, evened out. What little is even further or nearer than nearly all of the picture counts as far or near.
pub fn even(d: &[f32], w: usize, h: usize) -> Deep {
    let mut s: Vec<f32> = d.iter().copied().filter(|v| v.is_finite()).collect();
    if s.is_empty() { return Deep { w, h, z: vec![0; w * h] } }
    s.sort_unstable_by(f32::total_cmp);
    let (lo, hi) = (s[s.len() / 200], s[s.len() - 1 - s.len() / 200]);
    let k = if hi - lo > 1e-6 { 255.0 / (hi - lo) } else { 0.0 };
    Deep { w, h, z: d.iter().map(|v| ((v - lo) * k + 0.5).clamp(0.0, 255.0) as u8).collect() }
}

// ---- planes of numbers, one after another ----
type Plane = Vec<f32>;
/// Mean over a square around each point, three times over: nearly a gaussian of width `s`. Planes go side by side.
fn blur(all: &mut [&mut Plane], w: usize, h: usize, s: f32) {
    let r = (((s * s * 4.0 + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    thread::scope(|t| for p in all { t.spawn(move || { let mut q = vec![0.0; w * h]; for _ in 0..3 { lines(p, &mut q, w, h, r); lines(&q, p, h, w, r); } }); });
}
/// The mean along each row, written turned on its side.
fn lines(p: &[f32], q: &mut [f32], w: usize, h: usize, r: usize) {
    const B: usize = 16;
    let r = r.min(w - 1);
    let mut row = vec![0f32; B * w];
    for y0 in (0..h).step_by(B) {
        let n = B.min(h - y0);
        for (i, out) in row.chunks_mut(w).take(n).enumerate() {
            let p = &p[(y0 + i) * w..][..w];
            let mut sum: f64 = p[..r].iter().map(|v| *v as f64).sum();
            for x in 0..w {
                if x + r < w { sum += p[x + r] as f64 }
                if x > r { sum -= p[x - r - 1] as f64 }
                out[x] = (sum / ((x + r).min(w - 1) - x.saturating_sub(r) + 1) as f64) as f32;
            }
        }
        for x in 0..w { for i in 0..n { q[x * h + y0 + i] = row[i * w + x] } }
    }
}
fn stretch(d: &Deep, w: usize, h: usize) -> Plane {
    let mut o = vec![0.0; w * h];
    for (y, row) in o.chunks_mut(w).enumerate() {
        let v = ((y as f32 + 0.5) / h as f32 * d.h as f32 - 0.5).clamp(0.0, d.h as f32 - 1.0);
        let (y0, fy) = (v as usize, v.fract());
        let (a, b) = (&d.z[y0 * d.w..][..d.w], &d.z[(y0 + 1).min(d.h - 1) * d.w..][..d.w]);
        for (x, o) in row.iter_mut().enumerate() {
            let u = ((x as f32 + 0.5) / w as f32 * d.w as f32 - 0.5).clamp(0.0, d.w as f32 - 1.0);
            let (x0, fx) = (u as usize, u.fract()); let x1 = (x0 + 1).min(d.w - 1);
            let l = |r: &[u8]| r[x0] as f32 * (1.0 - fx) + r[x1] as f32 * fx;
            *o = (l(a) * (1.0 - fy) + l(b) * fy) / 255.0;
        }
    }
    o
}
fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
/// The largest and the smallest value within `r` points.
fn range(p: &[f32], w: usize, h: usize, r: usize) -> (Plane, Plane) {
    let far = |most: bool| { let pick = |a: f32, b: f32| if most { a.max(b) } else { a.min(b) };
        let pass = |p: &[f32], w: usize, h: usize| { let mut q = vec![0f32; w * h]; let n = 2 * r + 1; let (mut a, mut b) = (vec![0f32; w + 2 * n], vec![0f32; w + 2 * n]);
            for y in 0..h { let row = &p[y * w..][..w]; let at = |i: usize| row[i.saturating_sub(r).min(w - 1)]; let m = (w + 2 * r).div_ceil(n) * n;
                for i in 0..m { a[i] = if i % n == 0 { at(i) } else { pick(a[i - 1], at(i)) } }
                for i in (0..m).rev() { b[i] = if i % n == n - 1 { at(i) } else { pick(b[i + 1], at(i)) } }
                for x in 0..w { q[x * h + y] = pick(b[x], a[x + 2 * r]) } }
            q };
        pass(&pass(p, w, h), h, w) };
    thread::scope(|s| { let t = s.spawn(|| far(true)); let lo = far(false); (t.join().unwrap(), lo) })
}
/// Drops islands of fewer than `n` points, dark ones in the light and light ones in the dark.
fn clean(m: &mut [bool], w: usize, n: usize) {
    for want in [true, false] {
        let mut seen = vec![false; m.len()]; let (mut todo, mut all) = (vec![], vec![]);
        for i in 0..m.len() {
            if seen[i] || m[i] != want { continue }
            todo.push(i); seen[i] = true; all.clear();
            while let Some(i) = todo.pop() {
                all.push(i); let x = i % w;
                let mut go = |j: usize| if !seen[j] && m[j] == want { seen[j] = true; todo.push(j) };
                if x > 0 { go(i - 1) } if x + 1 < w { go(i + 1) } if i >= w { go(i - w) } if i + w < m.len() { go(i + w) }
            }
            if all.len() < n { for i in &all { m[*i] = !want } }
        }
    }
}

/// How strongly the map holds to what the model said.
const HOLD: f32 = 1.0;
/// The rough map drawn towards the edges of the picture: one thing becomes one distance, and distances change where the picture changes.
/// It is the map closest to `z` whose steps are short and lie on edges (`g` small). Every height of it cuts the picture in the best place for that height,
/// so the clock can go forwards and backwards without working this out again. Chambolle and Pock, 2011, algorithm 2.
fn settle(z: &[f32], g: &[f32], w: usize, h: usize, hold: f32, times: usize) -> Plane {
    let cores = thread::available_parallelism().map_or(2, |n| n.get()).min(8); let each = h.div_ceil(cores);
    let (mut v, mut bar, mut px, mut py) = (z.to_vec(), z.to_vec(), vec![0f32; w * h], vec![0f32; w * h]);
    let (mut tau, mut sig) = (0.35f32, 0.35f32);
    for _ in 0..times {
        thread::scope(|s| for (t, (px, py)) in px.chunks_mut(each * w).zip(py.chunks_mut(each * w)).enumerate() { let bar = &bar; s.spawn(move || for (i, (px, py)) in px.chunks_mut(w).zip(py.chunks_mut(w)).enumerate() {
            let y = t * each + i; let (r, g) = (&bar[y * w..][..w], &g[y * w..][..w]); let next = if y + 1 < h { &bar[(y + 1) * w..][..w] } else { r };
            for x in 0..w {
                let (a, b) = (px[x] + sig * (if x + 1 < w { r[x + 1] - r[x] } else { 0.0 }), py[x] + sig * (next[x] - r[x]));
                let k = 1.0f32.max((a * a + b * b).sqrt() / g[x]); (px[x], py[x]) = (a / k, b / k);
            }
        }); });
        let on = 1.0 / (1.0 + 1.4 * hold * tau).sqrt(); let part = 1.0 / (1.0 + tau * hold);
        thread::scope(|s| for (t, (v, bar)) in v.chunks_mut(each * w).zip(bar.chunks_mut(each * w)).enumerate() { let (px, py) = (&px, &py); s.spawn(move || for (i, (v, bar)) in v.chunks_mut(w).zip(bar.chunks_mut(w)).enumerate() {
            let y = t * each + i; let (px, py, z) = (&px[y * w..][..w], (&py[y * w..][..w], (y > 0).then(|| &py[(y - 1) * w..][..w])), &z[y * w..][..w]);
            for x in 0..w {
                let div = px[x] - if x > 0 { px[x - 1] } else { 0.0 } + py.0[x] - py.1.map_or(0.0, |p| p[x]);
                let n = (v[x] + tau * div + tau * hold * z[x]) * part; bar[x] = n + on * (n - v[x]); v[x] = n;
            }
        }); });
        tau *= on; sig /= on;
    }
    v
}
/// How little a step costs at every point: 1 where nothing happens in the picture, near 0 on an edge.
fn edges(rgb: &[Plane; 3], w: usize, h: usize) -> Plane {
    let mut p = rgb.clone(); { let [a, b, c] = &mut p; blur(&mut [a, b, c], w, h, 0.8) }
    let mut e = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { let (l, r, u, d) = (x.saturating_sub(1), (x + 1).min(w - 1), y.saturating_sub(1), (y + 1).min(h - 1));
        e[y * w + x] = p.iter().map(|p| { let (a, b) = (p[y * w + r] - p[y * w + l], p[d * w + x] - p[u * w + x]); a * a + b * b }).sum::<f32>().sqrt(); } }
    let mut s: Vec<f32> = e.iter().step_by(17).copied().collect(); s.sort_unstable_by(f32::total_cmp);
    let k = s[s.len() * 7 / 10].max(0.03);
    e.iter().map(|v| 0.03 + 0.97 / (1.0 + (v / k) * (v / k))).collect()
}
fn half(p: &[f32], w: usize, h: usize) -> Plane { let (a, b) = (w / 2, h / 2); let mut o = Vec::with_capacity(a * b); for y in 0..b { for x in 0..a { let i = y * 2 * w + x * 2; o.push((p[i] + p[i + 1] + p[i + w] + p[i + w + 1]) / 4.0) } } o }
fn twice(p: &[f32], pw: usize, ph: usize, w: usize, h: usize) -> Plane {
    let mut o = vec![0.0; w * h];
    for (y, row) in o.chunks_mut(w).enumerate() { let v = ((y as f32 + 0.5) / h as f32 * ph as f32 - 0.5).clamp(0.0, ph as f32 - 1.0); let (y0, fy) = (v as usize, v.fract()); let (a, b) = (&p[y0 * pw..][..pw], &p[(y0 + 1).min(ph - 1) * pw..][..pw]);
        for (x, o) in row.iter_mut().enumerate() { let u = ((x as f32 + 0.5) / w as f32 * pw as f32 - 0.5).clamp(0.0, pw as f32 - 1.0); let (x0, fx) = (u as usize, u.fract()); let x1 = (x0 + 1).min(pw - 1);
            *o = (a[x0] * (1.0 - fx) + a[x1] * fx) * (1.0 - fy) + (b[x0] * (1.0 - fx) + b[x1] * fx) * fy; } }
    o
}

/// A picture that is being cut. What does not depend on where the clock stands is worked out once.
pub struct Cutter { w: usize, h: usize, rgb: [Plane; 3], z: Plane, step: Plane, band: usize }
impl Cutter {
    /// `pic`: blue, green, red, and one more.
    pub fn new(pic: &Sheet, d: &Deep) -> Self {
        let (w, h) = (pic.w, pic.h);
        let rgb: [Plane; 3] = std::array::from_fn(|k| pic.data.iter().skip(k).step_by(pic.n).map(|v| *v as f32 / 255.0).collect());
        let (a, b) = (w / 2, h / 2);
        let small: [Plane; 3] = std::array::from_fn(|k| half(&rgb[k], w, h));
        let step = edges(&small, a, b);
        let z = settle(&stretch(d, a, b), &step, a, b, HOLD, 300);
        Self { w, h, rgb, z: twice(&z, a, b, w, h), step, band: (w / 110).max(3) }
    }
    /// How near everything was found to be, after it was drawn to the edges.
    pub fn near(&self) -> Sheet { Sheet { w: self.w, h: self.h, n: 1, data: self.z.iter().map(|v| (v * 255.0 + 0.5) as u8).collect() } }
    /// What stands in front of a clock that is `cut` near (0 the furthest, 1 the nearest).
    pub fn front(&self, cut: f32) -> Sheet {
        let (w, h, n) = (self.w, self.h, self.w * self.h);
        let mut hard: Vec<bool> = self.z.iter().map(|z| *z > cut).collect();
        clean(&mut hard, w, n / 700);
        // The rough edge may lie beside the true one. The first round goes there, the second is exact.
        let first = self.split(&hard, self.band);
        let mut hard: Vec<bool> = first.iter().map(|v| *v > 0.5).collect();
        clean(&mut hard, w, n / 3000);
        let v = self.split(&hard, (self.band * 2 / 3).max(2));
        let mut o = Sheet { w, h, n: 1, data: v.iter().map(|v| (v * 255.0 + 0.5) as u8).collect() };
        // Specks that the colours left behind.
        let mut m: Vec<bool> = o.data.iter().map(|v| *v > 100).collect(); let was = m.clone();
        clean(&mut m, w, n / 6000);
        for ((v, a), b) in o.data.iter_mut().zip(was).zip(m) { if a != b { *v = if b { 255 } else { 0 } } }
        o
    }
    /// Near the edge every point is divided by the colours on both sides of it.
    fn split(&self, hard: &[bool], band: usize) -> Plane {
        let (w, h, n) = (self.w, self.h, self.w * self.h);
        let h01: Plane = hard.iter().map(|b| *b as u8 as f32).collect();
        let (hi, lo) = range(&h01, w, h, band);
        let side = |sure: &(dyn Fn(usize) -> bool + Sync)| -> [Plane; 4] {
            let mut p: [Plane; 4] = std::array::from_fn(|k| (0..n).map(|i| if sure(i) { if k == 3 { 1.0 } else { self.rgb[k][i] } } else { 0.0 }).collect());
            let [a, b, c, d] = &mut p; blur(&mut [a, b, c, d], w, h, band as f32 * 1.3); p
        };
        let (f, b) = thread::scope(|s| { let t = s.spawn(|| side(&|i| lo[i] > 0.5)); let b = side(&|i| hi[i] < 0.5); (t.join().unwrap(), b) });
        let (mut thin, mut wide) = (h01.clone(), h01); let k = w as f32 / 1600.0;
        blur(&mut [&mut thin], w, h, (1.5 * k).max(0.8)); blur(&mut [&mut wide], w, h, (5.0 * k).max(0.8));
        (0..n).map(|i| {
            if lo[i] > 0.5 { return 1.0 } if hi[i] < 0.5 { return 0.0 }
            let (fa, ba) = (f[3][i], b[3][i]);
            if fa < 0.004 || ba < 0.004 { return smooth(thin[i]) }
            let (mut dd, mut pd) = (0.0, 0.0);
            for k in 0..3 { let (cf, cb) = (f[k][i] / fa, b[k][i] / ba); dd += (cf - cb) * (cf - cb); pd += (self.rgb[k][i] - cb) * (cf - cb) }
            let near = smooth((pd / (dd + 0.002) - 0.12) / 0.76);
            // Where both sides look alike there is no edge to see: the clock goes under softly.
            let ok = ((dd - 0.004) / 0.03).clamp(0.0, 1.0);
            smooth((wide[i] - 0.1) / 0.8) * (1.0 - ok) + near * ok
        }).collect()
    }
    /// The front without what shines through at its edges: its colours go on a little under them.
    pub fn plate(&self, front: &Sheet) -> Sheet {
        let (w, h, n) = (self.w, self.h, self.w * self.h);
        let sure: Plane = front.data.iter().map(|v| (*v > 250) as u8 as f32).collect();
        let mut got = sure.clone(); let mut out: [Plane; 3] = std::array::from_fn(|k| self.rgb[k].iter().zip(&sure).map(|(v, s)| v * s).collect());
        let k = w as f32 / 1600.0;
        for s in [2.0, 5.0, 14.0, 50.0] {
            let mut p: [Plane; 4] = std::array::from_fn(|k| if k == 3 { sure.clone() } else { self.rgb[k].iter().zip(&sure).map(|(v, s)| v * s).collect() });
            { let [a, b, c, d] = &mut p; blur(&mut [a, b, c, d], w, h, (s * k).max(1.0)) }
            for i in 0..n { let t = (p[3][i] * 8.0).min(1.0) * (1.0 - got[i]); if t > 0.0 { for c in 0..3 { out[c][i] += p[c][i] / (p[3][i] + 1e-4) * t } got[i] += t } }
        }
        let mut o = Sheet { w, h, n: 4, data: vec![255; n * 4] };
        for i in 0..n { for c in 0..3 { o.data[i * 4 + c] = ((out[c][i] + self.rgb[c][i] * (1.0 - got[i])) * 255.0 + 0.5).clamp(0.0, 255.0) as u8 } }
        o
    }
    /// Where a clock stands best: behind something, easy to read, and with the end of what hides it on a true edge of the picture.
    pub fn place(&self) -> Place {
        const W: usize = 160; const H: usize = 90;
        let (mut z, mut g, mut l) = (vec![0f32; W * H], vec![0f32; W * H], vec![0f32; W * H]);
        for y in 0..H { for x in 0..W { let i = y * W + x; let (px, py) = ((2 * x + 1) * self.w / (2 * W), (2 * y + 1) * self.h / (2 * H));
            z[i] = self.z[py * self.w + px]; l[i] = 0.114 * self.rgb[0][py * self.w + px] + 0.587 * self.rgb[1][py * self.w + px] + 0.299 * self.rgb[2][py * self.w + px];
            // The strongest edge near this point.
            let (a, b, r) = (self.w / 2, self.h / 2, (self.w / 2 / W).max(1)); let (cx, cy) = (px / 2, py / 2); let mut m = 1f32;
            for v in cy.saturating_sub(r)..(cy + r + 1).min(b) { for u in cx.saturating_sub(r)..(cx + r + 1).min(a) { m = m.min(self.step[v * a + u]) } } g[i] = m; } }
        let mut best = (f32::MIN, Place { x: 0.5, y: 0.36, s: 0.5, cut: 1.0, light: 0.5 });
        for c in 1..40 { let cut = c as f32 / 50.0; for s in [0.54, 0.48, 0.42, 0.36] { for y in 0..14 { let y = 0.22 + y as f32 * 0.025; for x in [0.5, 0.42, 0.58, 0.34, 0.66] {
            let (x0, y0, x1, y1) = (x - s * 0.5, y - s * 0.36, x + s * 0.5, y + s * 0.36);
            if x0 < 0.03 || x1 > 0.97 || y0 < 0.06 { continue }
            let (mut hid, mut all, mut line, mut cost, mut lit, mut free, mut top, mut torn) = ([0f32; 4], [0f32; 4], 0f32, 0f32, 0f32, 0f32, 0f32, 0f32);
            for v in (y0 * H as f32) as usize..=((y1 * H as f32) as usize).min(H - 2) { for u in (x0 * W as f32) as usize..=((x1 * W as f32) as usize).min(W - 2) {
                let i = v * W + u; let at = ((u as f32 + 0.5) / W as f32 - x0) / s; let k = match at { a if a < 0.23 => 0, a if a < 0.46 => 1, a if a < 0.54 => continue, a if a < 0.77 => 2, _ => 3 };
                let front = z[i] > cut; all[k] += 1.0; if front { hid[k] += 1.0; if (v as f32 / H as f32) < y0 + s * 0.2 { top += 1.0 } } else { lit += l[i]; free += 1.0 }
                // What is about as near as the clock would be torn in two.
                torn += (1.0 - (z[i] - cut).abs() / 0.09).max(0.0);
                for j in [i + 1, i + W] { if (z[j] > cut) != front { line += 1.0; cost += g[i].min(g[j]) } }
            } }
            let n: f32 = all.iter().sum(); let share: f32 = hid.iter().sum::<f32>() / n; let worst = (0..4).map(|k| hid[k] / all[k].max(1.0)).fold(0.0, f32::max);
            // About a fifth hidden is the most beautiful; a digit that is half gone cannot be read.
            let mut p = -(share - 0.2).abs() * 2.2 - (worst - 0.45).max(0.0) * 6.0 - top / n * 3.0 - (x - 0.5).abs() * 0.7 + s * 0.9 - (y - 0.36).abs() * 0.5;
            if line > 0.0 { p -= cost / line * 1.6 + torn / n * 2.0 + cut * 0.35 } else { p -= 0.5 }
            if p > best.0 { best = (p, Place { x, y, s, cut: if share == 0.0 { 1.0 } else { cut }, light: if free > 0.0 { lit / free } else { 0.5 } }) }
        } } } }
        best.1
    }
}
/// A place for the clock: its middle and size as a share of the picture, how near it stands, and how light the picture is behind it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place { pub x: f32, pub y: f32, pub s: f32, pub cut: f32, pub light: f32 }

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 480; const H: usize = 270;
    /// A dark hill before a light sky, and a rough map that knows of it only about.
    fn hill(at: f32, off: f32) -> (Sheet, Deep, Vec<bool>) {
        let top = |x: f32| at + 0.10 * (x * 9.0).sin();
        let inside = |x: usize, y: usize| (y as f32 / H as f32) > top(x as f32 / W as f32);
        let mut pic = Sheet { w: W, h: H, n: 4, data: vec![] };
        for y in 0..H { for x in 0..W { let c: [u8; 4] = if inside(x, y) { [40, 60 + (x * 7 + y * 3) as u8 % 20, 50, 255] } else { [230, 200, 170 + (y / 9) as u8, 255] }; pic.data.extend(c) } }
        let (w, h) = (112, 56);
        let d: Vec<f32> = (0..w * h).map(|i| { let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32); (0.1 + 0.8 * ((y - top(x) - off) / 0.05 + 0.5).clamp(0.0, 1.0)) * 7.0 }).collect();
        (pic, even(&d, w, h), (0..W * H).map(|i| inside(i % W, i / W)).collect())
    }
    #[test]
    fn the_front_ends_where_the_picture_does() {
        // The map is off by two hundredths of the height, five points here.
        for off in [-0.02, 0.0, 0.02] {
            let (pic, d, real) = hill(0.5, off);
            let f = Cutter::new(&pic, &d).front(0.5);
            let wrong = f.data.iter().zip(&real).filter(|(a, b)| (**a > 128) != **b).count();
            assert!(wrong < W * 2, "{off}: {wrong} points");
        }
    }
    #[test]
    fn the_clock_goes_behind_and_can_be_read() {
        let (pic, d, _) = hill(0.5, 0.0);
        let p = Cutter::new(&pic, &d).place();
        assert!(p.cut > 0.05 && p.cut < 0.95 && p.light > 0.6, "{p:?}");
        assert!(p.x - p.s * 0.5 > 0.0 && p.x + p.s * 0.5 < 1.0 && p.y - p.s * 0.36 > 0.0, "{p:?}");
    }
    #[test]
    fn a_picture_without_depth_keeps_the_clock_before_it() {
        let (pic, _, _) = hill(0.5, 0.0);
        let d = even(&vec![3.0; 112 * 56], 112, 56);
        let c = Cutter::new(&pic, &d);
        assert_eq!(c.place().cut, 1.0);
        assert!(c.front(1.0).data.iter().all(|v| *v == 0));
        assert_eq!(even(&[f32::NAN; 4], 2, 2).z, [0; 4]);
    }
    #[test]
    fn under_the_edge_the_front_goes_on() {
        let (pic, d, real) = hill(0.5, 0.0);
        let c = Cutter::new(&pic, &d); let f = c.front(0.5); let p = c.plate(&f);
        // Nothing of the light sky within three points above the hill.
        for x in 10..W - 10 { let y = (0..H).find(|y| real[y * W + x]).unwrap(); for y in y - 3..y { assert!(p.data[(y * W + x) * 4] < 110, "{x} {y} {}", p.data[(y * W + x) * 4]) } }
    }
    #[test]
    fn any_shape_of_picture_goes() {
        for (w, h) in [(90, 50), (161, 90), (64, 200)] {
            let pic = Sheet { w, h, n: 4, data: (0..w * h * 4).map(|i| (i * 31 % 251) as u8).collect() };
            let c = Cutter::new(&pic, &even(&(0..14 * 9).map(|i| (i % 14) as f32).collect::<Vec<_>>(), 14, 9));
            let f = c.front(0.5); assert_eq!(c.plate(&f).data.len(), w * h * 4); c.place(); c.near();
        }
    }
}
