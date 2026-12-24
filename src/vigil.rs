//! The screen while nobody is at the computer: where the big clock stands, the light behind it, and how a card turns. Only numbers here, no drawing.
use std::f32::consts::TAU;

/// How it can look: a sun that rises, cards that turn, or nothing but the clock.
pub const LOOKS: [&str; 3] = ["sun", "cards", "plain"];
/// After how many minutes without a hand on the computer.
pub const AFTER: [u8; 4] = [5, 10, 20, 30];

pub type C3 = [f32; 3];
const fn rgb(h: u32) -> C3 { [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0] }
fn mix(a: C3, b: C3, t: f32) -> C3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// A card: left, top, width, height, how round, and how large its digits are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Card { pub b: [f32; 4], pub r: f32, pub px: f32 }
/// Where everything stands on a screen of this size. The clock and the date by their middle, and how large they are.
#[derive(Clone, PartialEq, Debug)]
pub struct Plan { pub w: f32, pub h: f32, pub clock: (f32, f32, f32), pub date: (f32, f32, f32), pub cards: Vec<Card>, /// Middle and radius.
    pub sun: Option<(f32, f32, f32)> }

/// How far from its place everything is in this minute, -1 to 1: slowly around, so that no point of the screen shines all night.
pub fn drift(minute: i64) -> (f32, f32) { let a = |n: i64| (minute.rem_euclid(n) as f32 / n as f32 * TAU).sin(); (a(37), a(25)) }

/// `scale`: how much larger things are on this screen, for words that must stay readable. `moves`: whether it wanders.
pub fn plan(look: u8, w: f32, h: f32, scale: f32, minute: i64, moves: bool) -> Plan {
    let least = |a: f32, b: f32| (a * w).min(b * h);
    let (dx, dy) = if moves { drift(minute) } else { (0.0, 0.0) };
    // The bare clock has the whole black screen to wander on.
    let far = if look == 0 { (0.012, 0.012) } else { (0.045, 0.05) };
    let (dx, dy) = (dx * far.0 * w, dy * far.1 * h);
    let (cx, cy, words) = (w / 2.0 + dx, h / 2.0 + dy, (0.022 * w).max(17.0 * scale).min(0.05 * h));
    let mut p = Plan { w, h, clock: (cx, cy, least(0.30, 0.56)), date: (cx, h * 0.89 + dy, words), cards: vec![], sun: None };
    match look {
        0 => {
            // Up and down in forty minutes.
            let up = 0.5 - 0.5 * (minute.rem_euclid(40) as f32 / 40.0 * TAU).cos();
            let r = least(0.34, 0.60) / 2.0;
            (p.clock.2, p.date.1) = (least(0.24, 0.46), h * 0.145 + dy);
            p.sun = Some((cx, h + r * (-1.0 + 2.0 * (0.46 - 0.22 * up)), r));
        }
        1 => {
            let (big, small) = ((least(0.25, 0.46), least(0.28, 0.51)), (least(0.12, 0.22), least(0.14, 0.255)));
            let gap = 0.016 * w;
            let (l, t) = (cx - (2.0 * big.0 + small.0 + 2.0 * gap) / 2.0, cy - big.1 / 2.0);
            let card = |x: f32, y: f32, s: (f32, f32), r: f32, px: f32| Card { b: [x.round(), y.round(), s.0.round(), (s.1 / 2.0).round() * 2.0], r, px };
            p.cards = vec![card(l, t, big, 0.034 * w, least(0.24, 0.44)), card(l + big.0 + gap, t, big, 0.034 * w, least(0.24, 0.44)), card(l + 2.0 * (big.0 + gap), t + big.1 - small.1, small, 0.02 * w, least(0.086, 0.156))];
        }
        _ => {}
    }
    p
}

/// The colour behind the clock at every height, from night above to the first light below.
fn heaven(y: f32) -> C3 {
    const C: [(f32, C3); 4] = [(0.0, rgb(0x05060b)), (0.62, rgb(0x141a35)), (0.86, rgb(0x51305a)), (1.0, rgb(0xc0623f))];
    let i = (0..2).find(|i| y < C[i + 1].0).unwrap_or(2);
    mix(C[i].1, C[i + 1].1, ((y - C[i].0) / (C[i + 1].0 - C[i].0)).clamp(0.0, 1.0))
}
impl Plan {
    /// Some rows of the picture without letters, blue green red alpha. `r`: which part of the screen, left, top, width.
    pub fn back(&self, (l, t, w): (usize, usize, usize), out: &mut [u8]) {
        let Some((sx, sy, sr)) = self.sun else { for p in out.chunks_exact_mut(4) { p.copy_from_slice(&[0, 0, 0, 255]) } return };
        let glow = 0.105 * self.w;
        for (j, row) in out.chunks_exact_mut(w * 4).enumerate() {
            let y = (t + j) as f32 + 0.5;
            let sky = heaven(y / self.h);
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let x = (l + i) as f32 + 0.5;
                let (dx, dy) = (x - sx, y - sy);
                let mut c = sky;
                let far = dx * dx + dy * dy;
                if far < (sr + glow) * (sr + glow) {
                    let d = far.sqrt();
                    c = mix(c, rgb(0xff8c50), 0.38 * (1.0 - smooth(sr - glow * 0.4, sr + glow, d)));
                    let on = (sr + 0.5 - d).clamp(0.0, 1.0);
                    if on > 0.0 { let k = d / sr * 0.707; c = mix(c, if k < 0.58 { mix(rgb(0xffd79a), rgb(0xff9a62), k / 0.58) } else { mix(rgb(0xff9a62), rgb(0xf2673f), (k - 0.58) / 0.42) }, on) }
                }
                // A trace of noise, so that the wide sky shows no steps.
                let mut n = ((l + i) as u32).wrapping_mul(0x9e37_79b1) ^ ((t + j) as u32).wrapping_mul(0x85eb_ca77);
                n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
                let n = (n >> 24) as f32 / 256.0;
                for k in 0..3 { p[2 - k] = (c[k] * 255.0 + n) as u8 }
                p[3] = 255;
            }
        }
    }
}

/// How long a card takes to turn, in seconds.
pub const TURN: f32 = 0.46;
/// A card on its way from one picture to the next, `part` of the way. Both `w` wide and `h` high, blue green red alpha: the upper half of the old one falls, and lands as the lower half of the new one.
pub fn turn(old: &[u8], new: &[u8], w: usize, h: usize, part: f32, out: &mut [u8]) {
    let (row, half) = (w * 4, h / 2);
    out[..half * row].copy_from_slice(&new[..half * row]);
    out[half * row..].copy_from_slice(&old[half * row..h * row]);
    let part = part.clamp(0.0, 1.0);
    // Slowly at first, then it falls.
    let angle = part * part * std::f32::consts::PI;
    let high = angle.cos().abs();
    let n = (half as f32 * high).round() as usize;
    if n == 0 { return }
    let shade = 0.45 + 0.55 * high;
    for y in 0..n {
        let from = ((y as f32 + 0.5) / n as f32 * half as f32) as usize;
        // From the seam up, or from the seam down.
        let (to, from, of) = if angle.cos() > 0.0 { (half - 1 - y, half - 1 - from.min(half - 1), old) } else { (half + y, half + from.min(half - 1), new) };
        for (o, s) in out[to * row..(to + 1) * row].iter_mut().zip(&of[from * row..(from + 1) * row]) { *o = (*s as f32 * shade) as u8 }
        for p in out[to * row..(to + 1) * row].chunks_exact_mut(4) { p[3] = 255 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREENS: [(f32, f32, f32); 6] = [(1920.0, 1080.0, 1.0), (3840.0, 2160.0, 2.0), (1366.0, 768.0, 1.0), (3440.0, 1440.0, 1.0), (1080.0, 1920.0, 1.0), (2880.0, 1800.0, 2.0)];
    #[test]
    fn everything_stays_on_every_screen() {
        for (w, h, s) in SCREENS { for look in 0..3 { for m in 0..2000 {
            let p = plan(look, w, h, s, m, true);
            // Digits are about 0.72 of their size high, and four of them with a colon about 2.3 wide.
            let (x, y, px) = p.clock;
            if look != 1 { assert!(x - px * 1.2 > 0.0 && x + px * 1.2 < w && y - px * 0.4 > 0.0 && y + px * 0.4 < h, "{look} {w}x{h}: {:?}", p.clock) }
            assert!(p.date.1 - p.date.2 > 0.0 && p.date.1 + p.date.2 < h && p.date.2 >= 17.0 * s, "{look} {w}x{h}: {:?}", p.date);
            for c in &p.cards { assert!(c.b[0] > 0.0 && c.b[1] > 0.0 && c.b[0] + c.b[2] < w && c.b[1] + c.b[3] < p.date.1 - p.date.2 * 0.6, "{w}x{h}: {c:?}") }
            for c in p.cards.windows(2) { assert!(c[0].b[0] + c[0].b[2] < c[1].b[0]) }
        } } }
    }
    #[test]
    fn it_wanders_slowly_and_far() {
        let all: Vec<_> = (0..37 * 25).map(drift).collect();
        for d in all.windows(2) { assert!(d[0] != d[1] && (d[0].0 - d[1].0).abs() < 0.2 && (d[0].1 - d[1].1).abs() < 0.26) }
        assert!(all.iter().any(|d| d.0 > 0.95) && all.iter().any(|d| d.1 < -0.95));
        assert_eq!(plan(2, 1920.0, 1080.0, 1.0, 5, false), plan(2, 1920.0, 1080.0, 1.0, 9, false));
    }
    #[test]
    fn parts_of_the_picture_fit_together() {
        let p = plan(0, 320.0, 180.0, 1.0, 20, true);
        let mut all = vec![0; 320 * 180 * 4];
        p.back((0, 0, 320), &mut all);
        let mut part = vec![0; 100 * 30 * 4];
        p.back((60, 140, 100), &mut part);
        for y in 0..30 { assert_eq!(part[y * 400..(y + 1) * 400], all[((140 + y) * 320 + 60) * 4..][..400]) }
        // Night above, the sun below in the middle.
        assert!(all[2] < 12 && all[(178 * 320 + 160) * 4 + 2] > 240 && all.chunks_exact(4).all(|p| p[3] == 255));
        let mut black = vec![7; 40]; plan(2, 320.0, 180.0, 1.0, 0, true).back((0, 0, 10), &mut black); assert_eq!(black[..4], [0, 0, 0, 255]);
    }
    #[test]
    fn a_card_turns_from_one_to_the_next() {
        let (w, h) = (4, 20);
        let (old, new) = (vec![200u8; w * h * 4], [40u8, 40, 40, 255].repeat(w * h));
        let mut out = vec![0; w * h * 4];
        turn(&old, &new, w, h, 0.0, &mut out); assert!(out.chunks_exact(4).all(|p| p[0] == 200));
        turn(&old, &new, w, h, 1.0, &mut out); assert!(out.chunks_exact(4).all(|p| p[0].abs_diff(40) < 2));
        // On the way: the new one shows above, the old one below, and what falls is between them.
        turn(&old, &new, w, h, 0.5, &mut out);
        assert!(out[0] == 40 && out[(h - 1) * w * 4] == 200 && out[(h / 2 - 1) * w * 4] > 100 && out[(h / 2 - 1) * w * 4] < 200);
        turn(&old, &new, w, h, 0.9, &mut out);
        assert!(out[0] == 40 && out[(h - 1) * w * 4] == 200 && out[h / 2 * w * 4] < 41);
    }
}
