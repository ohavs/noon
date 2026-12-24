//! How far each point of a picture is: Depth Anything V2 (small), computed here and not by a library.
//! Everything is plain rows of numbers. The one heavy thing is a product of two tables, `mul`.
use std::{collections::HashMap, thread};

pub struct Weights<'a> { raw: &'a [u8], at: HashMap<&'a str, (usize, usize)> }
impl<'a> Weights<'a> {
    pub fn new(raw: &'a [u8], names: &'a str) -> Self {
        let at = names.lines().filter_map(|l| { let mut p = l.split(' '); Some((p.next()?, (p.next()?.parse().ok()?, p.next()?.parse().ok()?))) }).collect();
        Self { raw, at }
    }
    fn get(&self, name: &str) -> Vec<f32> {
        let (n, o) = self.at[name];
        self.raw[o * 2..(o + n) * 2].chunks_exact(2).map(|b| half(u16::from_le_bytes([b[0], b[1]]))).collect()
    }
}
fn half(h: u16) -> f32 {
    let (s, m) = (((h & 0x8000) as u32) << 16, (h & 0x7fff) as u32);
    f32::from_bits(s | (f32::from_bits(m << 13) * f32::from_bits(0x7780_0000)).to_bits()) // 2^112
}

// ---- the product of two tables ----
const MR: usize = 6; const NR: usize = 16; const KC: usize = 256; const MC: usize = 96;
/// c (m×n) = a (m×k) · b (k×n), rows one after another; `a` is read with steps so that it can be turned.
pub fn mul(m: usize, k: usize, n: usize, a: &[f32], (ar, ac): (usize, usize), b: &[f32], (br, bc): (usize, usize), c: &mut [f32], cores: usize) {
    c[..m * n].fill(0.0);
    let wide = fast(); let cols = n.div_ceil(NR);
    let mut packed = vec![0f32; cols * NR * KC.min(k)];
    for k0 in (0..k).step_by(KC) {
        let kc = KC.min(k - k0);
        for (j, out) in packed.chunks_mut(NR * kc).take(cols).enumerate() {
            let w = NR.min(n - j * NR);
            for (p, row) in out.chunks_mut(NR).enumerate() { row.fill(0.0); for (x, v) in row.iter_mut().take(w).enumerate() { *v = b[(k0 + p) * br + (j * NR + x) * bc]; } }
        }
        let packed = &packed; let each = m.div_ceil(cores).next_multiple_of(MR);
        thread::scope(|s| for (t, c) in c[..m * n].chunks_mut(each * n).enumerate() {
            let mut work = move || {
                let rows = c.len() / n; let mut pa = vec![0f32; MC * kc];
                for i0 in (0..rows).step_by(MC) {
                    let mc = MC.min(rows - i0);
                    for (i, out) in pa.chunks_mut(MR * kc).take(mc.div_ceil(MR)).enumerate() {
                        for (p, col) in out.chunks_mut(MR).enumerate() { for (y, v) in col.iter_mut().enumerate() { let r = i * MR + y; *v = if r < mc { a[(t * each + i0 + r) * ar + (k0 + p) * ac] } else { 0.0 }; } }
                    }
                    for j in 0..cols { let w = NR.min(n - j * NR); let pb = &packed[j * NR * kc..][..NR * kc];
                        for i in 0..mc.div_ceil(MR) { let h = MR.min(mc - i * MR);
                            let mut tile = [0f32; MR * NR]; let pa = &pa[i * MR * kc..][..MR * kc];
                            #[cfg(target_arch = "x86_64")] if wide { unsafe { tile_fma(kc, pa, pb, &mut tile) } } else { tile_any(pa, pb, &mut tile) }
                            #[cfg(not(target_arch = "x86_64"))] tile_any(pa, pb, &mut tile);
                            for y in 0..h { for (o, v) in c[(i0 + i * MR + y) * n + j * NR..][..w].iter_mut().zip(&tile[y * NR..]) { *o += v; } }
                        }
                    }
                }
            };
            if cores == 1 { work() } else { s.spawn(work); }
        });
    }
    let _ = wide;
}
fn fast() -> bool { #[cfg(target_arch = "x86_64")] { is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") } #[cfg(not(target_arch = "x86_64"))] { false } }
fn tile_any(a: &[f32], b: &[f32], c: &mut [f32; MR * NR]) {
    for (a, b) in a.as_chunks::<MR>().0.iter().zip(b.as_chunks::<NR>().0) { for y in 0..MR { let r: &mut [f32; NR] = (&mut c[y * NR..][..NR]).try_into().unwrap(); for x in 0..NR { r[x] += a[y] * b[x]; } } }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
fn tile_fma(k: usize, a: &[f32], b: &[f32], c: &mut [f32; MR * NR]) {
    use std::arch::x86_64::*;
    assert!(a.len() >= k * MR && b.len() >= k * NR);
    unsafe {
        let mut r = [_mm256_setzero_ps(); MR * 2]; let (a, b) = (a.as_ptr(), b.as_ptr());
        for p in 0..k {
            let (l, h) = (_mm256_loadu_ps(b.add(p * NR)), _mm256_loadu_ps(b.add(p * NR + 8)));
            macro_rules! row { ($($y:literal)*) => { $( let v = _mm256_broadcast_ss(&*a.add(p * MR + $y)); r[$y * 2] = _mm256_fmadd_ps(v, l, r[$y * 2]); r[$y * 2 + 1] = _mm256_fmadd_ps(v, h, r[$y * 2 + 1]); )* } }
            row!(0 1 2 3 4 5);
        }
        for (i, v) in r.iter().enumerate() { _mm256_storeu_ps(c.as_mut_ptr().add(i * 8), *v); }
    }
}
/// Splits rows of `n` numbers between the cores.
fn rows(x: &mut [f32], n: usize, cores: usize, f: impl Fn(usize, &mut [f32]) + Sync) {
    let each = (x.len() / n).div_ceil(cores).max(1);
    thread::scope(|s| for (t, part) in x.chunks_mut(each * n).enumerate() { let f = &f; s.spawn(move || for (i, r) in part.chunks_mut(n).enumerate() { f(t * each + i, r) }); });
}

// ---- pictures: channels, each h×w ----
struct Map { c: usize, h: usize, w: usize, v: Vec<f32> }
/// A convolution with same edges; its columns are laid out in strips so that little memory is held.
fn conv(x: &Map, w: &[f32], bias: Option<&[f32]>, out: usize, size: usize, pad: usize, step: usize, cores: usize) -> Map {
    let (h, wd) = ((x.h + 2 * pad - size) / step + 1, (x.w + 2 * pad - size) / step + 1);
    let mut y = Map { c: out, h, w: wd, v: vec![0.0; out * h * wd] };
    let k = x.c * size * size; let strip = (2_048 / wd).clamp(1, h);
    let (mut cols, mut part) = (vec![0f32; k * strip * wd], vec![0f32; out * strip * wd]);
    for y0 in (0..h).step_by(strip) {
        let n = strip.min(h - y0) * wd;
        rows(&mut cols[..k * n], n, cores, |i, row| { let (c, ky, kx) = (i / (size * size), i / size % size, i % size); let plane = &x.v[c * x.h * x.w..][..x.h * x.w];
            for (yy, line) in row.chunks_mut(wd).enumerate() { let sy = (y0 + yy) * step + ky; if sy < pad || sy - pad >= x.h { line.fill(0.0); continue; } let src = &plane[(sy - pad) * x.w..][..x.w];
                for (xx, v) in line.iter_mut().enumerate() { let sx = xx * step + kx; *v = if sx < pad || sx - pad >= x.w { 0.0 } else { src[sx - pad] }; } } });
        mul(out, k, n, w, (k, 1), &cols, (n, 1), &mut part, cores);
        for o in 0..out { let b = bias.map_or(0.0, |b| b[o]); for (d, s) in y.v[(o * h + y0) * wd..][..n].iter_mut().zip(&part[o * n..]) { *d = s + b; } }
    }
    y
}
/// The opposite: every point becomes a square of size×size.
fn grow(x: &Map, w: &[f32], bias: &[f32], out: usize, size: usize, cores: usize) -> Map {
    let n = x.h * x.w; let mut t = vec![0f32; out * size * size * n]; mul(out * size * size, x.c, n, w, (1, out * size * size), &x.v, (n, 1), &mut t, cores);
    let mut y = Map { c: out, h: x.h * size, w: x.w * size, v: vec![0.0; out * n * size * size] };
    for o in 0..out { for ky in 0..size { for kx in 0..size { let src = &t[(o * size * size + ky * size + kx) * n..][..n];
        for (i, v) in src.iter().enumerate() { y.v[(o * y.h + (i / x.w) * size + ky) * y.w + (i % x.w) * size + kx] = v + bias[o]; } } } }
    y
}
fn relu(mut x: Map) -> Map { for v in &mut x.v { *v = v.max(0.0); } x }
fn stretch(x: &Map, h: usize, w: usize, cores: usize) -> Map {
    let mut y = Map { c: x.c, h, w, v: vec![0.0; x.c * h * w] };
    let (sy, sx) = ((x.h - 1) as f32 / (h - 1).max(1) as f32, (x.w - 1) as f32 / (w - 1).max(1) as f32);
    rows(&mut y.v, h * w, cores, |c, plane| { let src = &x.v[c * x.h * x.w..];
        for (j, line) in plane.chunks_mut(w).enumerate() { let fy = j as f32 * sy; let y0 = (fy as usize).min(x.h - 1); let y1 = (y0 + 1).min(x.h - 1); let ty = fy - y0 as f32;
            for (i, v) in line.iter_mut().enumerate() { let fx = i as f32 * sx; let x0 = (fx as usize).min(x.w - 1); let x1 = (x0 + 1).min(x.w - 1); let tx = fx - x0 as f32;
                let (a, b) = (src[y0 * x.w + x0] * (1.0 - tx) + src[y0 * x.w + x1] * tx, src[y1 * x.w + x0] * (1.0 - tx) + src[y1 * x.w + x1] * tx); *v = a * (1.0 - ty) + b * ty; } } });
    y
}

const D: usize = 384; const HEADS: usize = 6; const HD: usize = D / HEADS;
fn norm(x: &[f32], g: &[f32], b: &[f32], cores: usize) -> Vec<f32> {
    let mut y = x.to_vec();
    rows(&mut y, D, cores, |_, r| { let m = r.iter().sum::<f32>() / D as f32; let s = 1.0 / (r.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / D as f32 + 1e-6).sqrt(); for (i, v) in r.iter_mut().enumerate() { *v = (*v - m) * s * g[i] + b[i]; } });
    y
}
fn line(x: &[f32], w: &[f32], b: &[f32], from: usize, to: usize, cores: usize) -> Vec<f32> {
    let n = x.len() / from; let mut y = vec![0f32; n * to]; mul(n, from, to, x, (from, 1), w, (1, from), &mut y, cores);
    for r in y.chunks_mut(to) { for (v, b) in r.iter_mut().zip(b) { *v += b; } } y
}
fn exp(x: f32) -> f32 { // good to one part in a million
    let x = x.max(-87.0) * std::f32::consts::LOG2_E; let i = x.round_ties_even(); let f = x - i;
    let p = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_13 + f * (0.001_333_36 + f * 0.000_154_0)))));
    p * f32::from_bits(((i as i32 + 127) as u32) << 23)
}
fn gelu(x: f32) -> f32 { // x · Φ(x), erf by Abramowitz and Stegun 7.1.26
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2; let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let e = 1.0 - t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)))) * exp(-z * z);
    0.5 * x * (1.0 + if x < 0.0 { -e } else { e })
}
fn attention(x: &[f32], w: &Weights, name: &str, cores: usize) -> Vec<f32> {
    let n = x.len() / D; let qkv = line(x, &w.get(&format!("{name}.qkv.weight")), &w.get(&format!("{name}.qkv.bias")), D, 3 * D, cores);
    let mut y = vec![0f32; n * D]; let k = 1.0 / (HD as f32).sqrt();
    // every head by itself, in strips of rows: the full table of all to all is never held
    let each = n.div_ceil(cores);
    thread::scope(|s| for (t, part) in y.chunks_mut(each * D).enumerate() { let qkv = &qkv; s.spawn(move || {
        let rows = part.len() / D; const STRIP: usize = 96; let (mut att, mut out) = (vec![0f32; STRIP * n], vec![0f32; STRIP * HD]);
        for h in 0..HEADS { for r0 in (0..rows).step_by(STRIP) { let m = STRIP.min(rows - r0);
            mul(m, HD, n, &qkv[(t * each + r0) * 3 * D + h * HD..], (3 * D, 1), &qkv[D + h * HD..], (1, 3 * D), &mut att, 1);
            for r in att[..m * n].chunks_mut(n) { let top = r.iter().fold(f32::MIN, |a, b| a.max(*b)); let mut sum = 0.0; for v in r.iter_mut() { *v = exp((*v - top) * k); sum += *v; } for v in r.iter_mut() { *v /= sum; } }
            mul(m, n, HD, &att, (n, 1), &qkv[2 * D + h * HD..], (3 * D, 1), &mut out, 1);
            for (r, o) in out[..m * HD].chunks(HD).enumerate() { part[(r0 + r) * D + h * HD..][..HD].copy_from_slice(o); }
        } }
    }); });
    line(&y, &w.get(&format!("{name}.proj.weight")), &w.get(&format!("{name}.proj.bias")), D, D, cores)
}

/// The picture is three planes (h×w, both a multiple of 14), already evened out. Near is a large number.
pub fn depth(x: Vec<f32>, h: usize, w: usize, z: &Weights, cores: usize) -> Vec<f32> {
    let (gh, gw) = (h / 14, w / 14); let g = |n: &str| z.get(&format!("pretrained.{n}"));
    let p = conv(&Map { c: 3, h, w, v: x }, &g("patch_embed.proj.weight"), Some(&g("patch_embed.proj.bias")), D, 14, 0, 14, cores);
    let (n, pos) = (gh * gw + 1, g("pos_embed")); let mut t = vec![0f32; n * D];
    t[..D].copy_from_slice(&g("cls_token")); for i in 0..n - 1 { for d in 0..D { t[(i + 1) * D + d] = p.v[d * (n - 1) + i]; } }
    for (v, p) in t.iter_mut().zip(places(&pos, gh, gw)) { *v += p; }
    let (ng, nb) = (g("norm.weight"), g("norm.bias")); let mut kept = vec![];
    for b in 0..12 {
        let q = |s: &str| g(&format!("blocks.{b}.{s}")); let add = |t: &mut Vec<f32>, y: Vec<f32>, l: Vec<f32>| for (r, y) in t.chunks_mut(D).zip(y.chunks(D)) { for i in 0..D { r[i] += y[i] * l[i]; } };
        let y = attention(&norm(&t, &q("norm1.weight"), &q("norm1.bias"), cores), z, &format!("pretrained.blocks.{b}.attn"), cores); add(&mut t, y, q("ls1.gamma"));
        let mut y = line(&norm(&t, &q("norm2.weight"), &q("norm2.bias"), cores), &q("mlp.fc1.weight"), &q("mlp.fc1.bias"), D, 4 * D, cores); rows(&mut y, 4 * D, cores, |_, r| for v in r { *v = gelu(*v) });
        let y = line(&y, &q("mlp.fc2.weight"), &q("mlp.fc2.bias"), 4 * D, D, cores); add(&mut t, y, q("ls2.gamma"));
        if b % 3 == 2 { let y = norm(&t, &ng, &nb, cores); let mut m = Map { c: D, h: gh, w: gw, v: vec![0.0; D * (n - 1)] }; for i in 0..n - 1 { for d in 0..D { m.v[d * (n - 1) + i] = y[(i + 1) * D + d]; } } kept.push(m); }
    }
    let g = |n: &str| z.get(&format!("depth_head.{n}")); let pr = |i: usize, c: usize, m: &Map| conv(m, &g(&format!("projects.{i}.weight")), Some(&g(&format!("projects.{i}.bias"))), c, 1, 0, 1, cores);
    let rn = |i: usize, m: &Map| conv(m, &g(&format!("scratch.layer{i}_rn.weight")), None, 64, 3, 1, 1, cores);
    let l4 = rn(4, &conv(&pr(3, 384, &kept.pop().unwrap()), &g("resize_layers.3.weight"), Some(&g("resize_layers.3.bias")), 384, 3, 1, 2, cores));
    let l3 = rn(3, &pr(2, 192, &kept.pop().unwrap()));
    let l2 = rn(2, &grow(&pr(1, 96, &kept.pop().unwrap()), &g("resize_layers.1.weight"), &g("resize_layers.1.bias"), 96, 2, cores));
    let l1 = rn(1, &grow(&pr(0, 48, &kept.pop().unwrap()), &g("resize_layers.0.weight"), &g("resize_layers.0.bias"), 48, 4, cores));
    let unit = |x: Map, i: usize, u: usize| { let a = |x: &Map, c: usize| conv(x, &g(&format!("scratch.refinenet{i}.resConfUnit{u}.conv{c}.weight")), Some(&g(&format!("scratch.refinenet{i}.resConfUnit{u}.conv{c}.bias"))), 64, 3, 1, 1, cores);
        let r = relu(Map { v: x.v.clone(), ..x }); let mut y = a(&relu(a(&r, 1)), 2); for (y, x) in y.v.iter_mut().zip(&x.v) { *y += x; } y };
    let fuse = |i: usize, up: Option<Map>, side: Map, h: usize, w: usize| {
        let x = match up { None => side, Some(mut u) => { let s = unit(side, i, 1); for (u, s) in u.v.iter_mut().zip(&s.v) { *u += s; } u } };
        conv(&stretch(&unit(x, i, 2), h, w, cores), &g(&format!("scratch.refinenet{i}.out_conv.weight")), Some(&g(&format!("scratch.refinenet{i}.out_conv.bias"))), 64, 1, 0, 1, cores) };
    let p = fuse(4, None, l4, l3.h, l3.w); let p = fuse(3, Some(p), l3, l2.h, l2.w); let p = fuse(2, Some(p), l2, l1.h, l1.w); let (h1, w1) = (l1.h * 2, l1.w * 2); let p = fuse(1, Some(p), l1, h1, w1);
    let p = conv(&p, &g("scratch.output_conv1.weight"), Some(&g("scratch.output_conv1.bias")), 32, 3, 1, 1, cores); let p = stretch(&p, h, w, cores);
    let p = relu(conv(&p, &g("scratch.output_conv2.0.weight"), Some(&g("scratch.output_conv2.0.bias")), 32, 3, 1, 1, cores));
    relu(conv(&p, &g("scratch.output_conv2.2.weight"), Some(&g("scratch.output_conv2.2.bias")), 1, 1, 0, 1, cores)).v
}
/// Where each square stands: learned for 37×37, and stretched (bicubic) to another shape.
fn places(p: &[f32], h: usize, w: usize) -> Vec<f32> {
    if (h, w) == (37, 37) { return p.to_vec(); }
    let cubic = |t: f32| { let a = -0.75; let f = |x: f32| { let x = x.abs(); if x <= 1.0 { ((a + 2.0) * x - (a + 3.0)) * x * x + 1.0 } else if x < 2.0 { ((x - 5.0) * x + 8.0) * x * a - 4.0 * a } else { 0.0 } }; [f(1.0 + t), f(t), f(1.0 - t), f(2.0 - t)] };
    let axis = |n: usize| -> Vec<(isize, [f32; 4])> { (0..n).map(|i| { let s = (i as f32 + 0.5) * 37.0 / n as f32 - 0.5; let f = s.floor(); (f as isize, cubic(s - f)) }).collect() };
    let (ys, xs) = (axis(h), axis(w)); let mut o = p[..D].to_vec(); o.resize((h * w + 1) * D, 0.0);
    for (j, (y, wy)) in ys.iter().enumerate() { for (i, (x, wx)) in xs.iter().enumerate() { let out = &mut o[(j * w + i + 1) * D..][..D];
        for a in 0..4 { for b in 0..4 { let (sy, sx) = ((y + a as isize - 1).clamp(0, 36) as usize, (x + b as isize - 1).clamp(0, 36) as usize); let k = wy[a] * wx[b]; for (v, s) in out.iter_mut().zip(&p[(sy * 37 + sx + 1) * D..]) { *v += k * s; } } } } }
    o
}

/// How near everything in a picture is. `pic`: blue, green, red, and one more. The picture is made small first: more would not show more.
pub fn of(pic: &crate::scene::Sheet, z: &Weights, cores: usize) -> crate::front::Deep {
    let (w, h) = size(pic.w, pic.h);
    let s = pic.small(w, h);
    let mut x = vec![0f32; 3 * w * h];
    for (k, (mean, wide)) in [(0.485, 0.229), (0.456, 0.224), (0.406, 0.225)].into_iter().enumerate() { for (o, p) in x[k * w * h..][..w * h].iter_mut().zip(s.data.chunks_exact(s.n)) { *o = (p[2 - k] as f32 / 255.0 - mean) / wide } }
    crate::front::even(&depth(x, h, w, z, cores), w, h)
}
/// The size the model sees: about 518 by 294 points in the shape of the picture, in squares of 14.
fn size(w: usize, h: usize) -> (usize, usize) {
    let k = (w as f32 / h as f32).clamp(0.4, 2.5).sqrt();
    ((k * 390.0 / 14.0).round() as usize * 14, (390.0 / k / 14.0).round() as usize * 14)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_product_is_right_in_any_shape() {
        for (m, k, n, cores) in [(1, 1, 1, 1), (7, 13, 17, 3), (6, 256, 16, 2), (5, 300, 33, 4), (100, 9, 40, 2)] {
            let (a, b): (Vec<f32>, Vec<f32>) = ((0..m * k).map(|i| (i % 7) as f32 - 3.0).collect(), (0..k * n).map(|i| (i % 5) as f32 - 2.0).collect());
            let mut c = vec![0.0; m * n]; mul(m, k, n, &a, (k, 1), &b, (n, 1), &mut c, cores);
            for y in 0..m { for x in 0..n { let r: f32 = (0..k).map(|p| a[y * k + p] * b[p * n + x]).sum(); assert!((r - c[y * n + x]).abs() < 0.01, "{m} {k} {n}: {y} {x}") } }
        }
    }
    #[test]
    fn half_numbers() { for (h, v) in [(0x0000, 0.0), (0x3c00, 1.0), (0xc000, -2.0), (0x3555, 0.333_251_95), (0x0001, 5.960_464_5e-8), (0x7bff, 65504.0)] { assert_eq!(half(h), v) } }
    #[test]
    fn the_size_follows_the_shape() { assert_eq!(size(1600, 900), (518, 294)); for (w, h) in [(100, 100), (3440, 1440), (900, 1600), (10, 4000)] { let s = size(w, h); assert!(s.0 % 14 == 0 && s.1 % 14 == 0 && s.0 * s.1 < 160_000 && s.0 >= 224 && s.1 >= 224, "{s:?}") } }
}
