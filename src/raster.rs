//! A tiny painter of its own: outlines to pixels with exact edges, in plain memory. What is on screen all day is drawn with this,
//! so that no graphics driver has to be loaded while nothing moves.
use crate::shape::{self, P, Seg};

/// Collects outlines. Every edge adds the exact area it covers in the pixels it crosses.
pub struct Raster { pub w: usize, pub h: usize, a: Vec<f32> }
impl Raster {
    pub fn new(w: usize, h: usize) -> Self { Self { w, h, a: vec![0.0; (w + 2) * h] } }
    pub fn line(&mut self, p: P, q: P) {
        if p.1 == q.1 { return }
        let (dir, p, q) = if p.1 < q.1 { (1.0, p, q) } else { (-1.0, q, p) };
        let slope = (q.0 - p.0) / (q.1 - p.1);
        let (y0, y1, right) = (p.1.max(0.0), q.1.min(self.h as f32), self.w as f32);
        if y0 >= y1 { return }
        let mut x = p.0 + (y0 - p.1) * slope;
        for y in y0 as usize..(y1.ceil() as usize).min(self.h) {
            let row = y * (self.w + 2);
            let dy = (y as f32 + 1.0).min(y1) - (y as f32).max(y0);
            let next = x + slope * dy;
            let d = dy * dir;
            // Outside on the left still counts for the whole row, outside on the right for nothing.
            let (a, b) = (x.min(next).clamp(0.0, right), x.max(next).clamp(0.0, right));
            x = next;
            let (i, last) = (a as usize, b.ceil() as usize);
            if last <= i + 1 {
                let mid = (a + b) / 2.0 - i as f32;
                self.a[row + i] += d * (1.0 - mid);
                self.a[row + i + 1] += d * mid;
            } else {
                let s = 1.0 / (b - a);
                let f = a - i as f32;
                let first = 0.5 * s * (1.0 - f) * (1.0 - f);
                let end = b - last as f32 + 1.0;
                let tail = 0.5 * s * end * end;
                self.a[row + i] += d * first;
                if last == i + 2 { self.a[row + i + 1] += d * (1.0 - first - tail) } else {
                    let second = s * (1.5 - f);
                    self.a[row + i + 1] += d * (second - first);
                    for k in i + 2..last - 1 { self.a[row + k] += d * s }
                    let before = second + (last - i - 3) as f32 * s;
                    self.a[row + last - 1] += d * (1.0 - before - tail);
                }
                self.a[row + last] += d * tail;
            }
        }
    }
    pub fn cubic(&mut self, p: P, a: P, b: P, q: P) {
        // As many pieces as the bend needs to stay within a tenth of a pixel.
        let bend = ((p.0 - 2.0 * a.0 + b.0).abs() + (p.1 - 2.0 * a.1 + b.1).abs()).max((a.0 - 2.0 * b.0 + q.0).abs() + (a.1 - 2.0 * b.1 + q.1).abs());
        let n = ((bend * 7.5).sqrt().ceil() as usize).clamp(1, 200);
        let mut last = p;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let at = if i == n { q } else { (k[0] * p.0 + k[1] * a.0 + k[2] * b.0 + k[3] * q.0, k[0] * p.1 + k[1] * a.1 + k[2] * b.1 + k[3] * q.1) };
            self.line(last, at);
            last = at;
        }
    }
    /// A whole outline, `k` times larger and moved.
    pub fn path(&mut self, segs: &[Seg], k: f32, dx: f32, dy: f32) {
        let on = |p: P| (p.0 * k + dx, p.1 * k + dy);
        let (mut from, mut at) = ((0.0, 0.0), (0.0, 0.0));
        for s in segs {
            match *s {
                Seg::M(p) => { self.line(on(at), on(from)); from = p; at = p }
                Seg::L(p) => { self.line(on(at), on(p)); at = p }
                Seg::Q(a, p) => { let third = |c: P, e: P| (e.0 + (c.0 - e.0) * 2.0 / 3.0, e.1 + (c.1 - e.1) * 2.0 / 3.0); self.cubic(on(at), on(third(a, at)), on(third(a, p)), on(p)); at = p }
                Seg::C(a, b, p) => { self.cubic(on(at), on(a), on(b), on(p)); at = p }
                Seg::A(..) => for c in shape::arc(at, *s) { if let Seg::C(a, b, p) = c { self.cubic(on(at), on(a), on(b), on(p)); at = p } },
                Seg::Z => { self.line(on(at), on(from)); at = from }
            }
        }
        self.line(on(at), on(from));
    }
    /// How much of every pixel is inside, 0..255.
    pub fn cover(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.w * self.h);
        for y in 0..self.h { let mut sum = 0.0f32; for x in 0..self.w { sum += self.a[y * (self.w + 2) + x]; v.push((sum.abs().min(1.0) * 255.0 + 0.5) as u8) } }
        v
    }
}

/// Lays one colour over premultiplied BGRA through a cover, optionally weakened by a second one (0 lets nothing through).
pub fn lay(out: &mut [u8], cover: &[u8], color: [f32; 4], hold: Option<&[u8]>) {
    let c = [color[2], color[1], color[0], 1.0].map(|v| (v * color[3] * 255.0 + 0.5) as u32);
    for (i, p) in out.chunks_exact_mut(4).enumerate() {
        let mut a = cover[i] as u32;
        if let Some(h) = hold { a = (a * h[i] as u32 + 127) / 255 }
        if a == 0 { continue }
        let left = 255 - (c[3] * a + 127) / 255;
        for (o, c) in p.iter_mut().zip(c) { *o = ((c * a + 127) / 255 + (*o as u32 * left + 127) / 255).min(255) as u8 }
    }
}

/// A smaller copy of a picture without see-through parts, `max` at its longer side: every new pixel is the mean of those it stands for. `pitch`: bytes from one row to the next.
pub fn shrink(data: &[u8], pitch: usize, (w, h): (usize, usize), max: usize) -> (usize, usize, Vec<u8>) {
    let k = (max as f32 / w.max(h) as f32).min(1.0);
    let (nw, nh) = (((w as f32 * k) as usize).max(1), ((h as f32 * k) as usize).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        let (top, end) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (a, b) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            let mut sum = [0u32; 3];
            for row in top..end { for p in data[row * pitch + a * 4..row * pitch + b * 4].chunks_exact(4) { for i in 0..3 { sum[i] += p[i] as u32 } } }
            let n = ((end - top) * (b - a)) as u32;
            out.extend(sum.map(|v| ((v + n / 2) / n) as u8));
            out.push(255);
        }
    }
    (nw, nh, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sum(r: &Raster) -> f32 { r.cover().iter().map(|v| *v as f32 / 255.0).sum() }
    #[test]
    fn a_box_covers_exactly_its_area() {
        let mut r = Raster::new(20, 10);
        r.path(&[Seg::M((2.25, 1.5)), Seg::L((12.75, 1.5)), Seg::L((12.75, 6.0)), Seg::L((2.25, 6.0)), Seg::Z], 1.0, 0.0, 0.0);
        let c = r.cover();
        assert!((sum(&r) - 10.5 * 4.5).abs() < 0.1);
        assert_eq!((c[3 * 20 + 5], c[20 + 5], c[3 * 20 + 2], c[3 * 20 + 15]), (255, 128, 191, 0));
    }
    #[test]
    fn a_circle_with_a_hole_and_any_size() {
        for k in [1.0f32, 7.3] {
            let ring = |r: f32, way: bool| vec![Seg::M((10.0 - r, 10.0)), Seg::A((r, r), 0.0, false, way, (10.0 + r, 10.0)), Seg::A((r, r), 0.0, false, way, (10.0 - r, 10.0)), Seg::Z];
            let mut r = Raster::new((20.0 * k) as usize + 1, (20.0 * k) as usize + 1);
            r.path(&ring(8.0, true), k, 0.0, 0.0);
            r.path(&ring(4.0, false), k, 0.0, 0.0);
            let want = std::f32::consts::PI * 48.0 * k * k;
            assert!((sum(&r) - want).abs() < want * 0.01, "{} {want}", sum(&r));
            let mid = (10.0 * k) as usize;
            assert_eq!(r.cover()[mid * r.w + mid], 0);
        }
    }
    #[test]
    fn what_leaves_the_picture_is_cut_and_breaks_nothing() {
        let mut r = Raster::new(10, 10);
        r.path(&[Seg::M((-30.0, -5.0)), Seg::L((5.0, -5.0)), Seg::L((40.0, 30.0)), Seg::L((-30.0, 30.0)), Seg::Z], 1.0, 0.0, 0.0);
        let c = r.cover();
        assert_eq!((c[0], c[9 * 10], c[99]), (255, 255, 255));
        r.path(&[Seg::M((90.0, -90.0)), Seg::C((-300.0, 0.0), (300.0, 7.0), (-90.0, 90.0)), Seg::Z], 1.0, 0.0, 0.0);
        r.cover();
    }
    #[test]
    fn colours_mix_and_a_hold_hides() {
        let mut o = [0u8, 0, 0, 0, 10, 20, 30, 255, 10, 20, 30, 255];
        lay(&mut o, &[255, 255, 128], [1.0, 0.0, 0.0, 1.0], Some(&[255, 0, 255]));
        assert_eq!(o, [0, 0, 255, 255, 10, 20, 30, 255, 5, 10, 143, 255]);
    }
    #[test]
    fn a_smaller_copy_is_the_mean_and_leaves_out_what_lies_beside() {
        // Four wide in rows of five: the fifth is another part of the screen.
        let row = [[0u8, 0, 0, 0], [100, 0, 0, 0], [40, 80, 0, 0], [60, 80, 0, 0], [255; 4]].concat();
        let (w, h, p) = shrink(&row.repeat(2), 20, (4, 2), 2);
        assert_eq!((w, h, p), (2, 1, vec![50, 0, 0, 255, 50, 80, 0, 255]));
        let (w, h, p) = shrink(&row[..16], 20, (4, 1), 900);
        assert_eq!((w, h, p.len(), p[7]), (4, 1, 16, 255), "never larger than it is");
    }
}
