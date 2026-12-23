//! From sound to bars: how strong the low, the middle and the high tones are right now. No Windows here.
use std::f32::consts::PI;

const N: usize = 1024;
/// The lowest and the highest tone that get a bar.
const FROM: f32 = 45.0;
const TO: f32 = 13_000.0;

/// Keeps the last moment of sound and tells how strong each part of it is.
pub struct Ear { ring: [f32; N], at: usize, quiet: usize, rate: f32, top: f32 }
impl Ear {
    pub fn new(rate: f32) -> Self { Self { ring: [0.0; N], at: 0, quiet: N, rate, top: 0.02 } }
    /// One sample, all channels together.
    pub fn add(&mut self, v: f32) { self.ring[self.at] = v; self.at = (self.at + 1) % N; self.quiet = if v.abs() > 1e-5 { 0 } else { self.quiet.saturating_add(1) }; }
    pub fn silent(&self) -> bool { self.quiet >= N }
    /// Strength of each part, low tones first, 0..1. Follows how loud the music is, so that quiet music moves the bars too.
    pub fn bars(&mut self, out: &mut [f32]) {
        if self.silent() { out.fill(0.0); return }
        let (mut re, mut im) = ([0f32; N], [0f32; N]);
        for i in 0..N { re[i] = self.ring[(self.at + i) % N] * (0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()); }
        turn(&mut re, &mut im);
        let n = out.len() as f32;
        let bin = |f: f32| f * N as f32 / self.rate;
        let mut most = 0f32;
        for (i, o) in out.iter_mut().enumerate() {
            let (a, b) = (bin(FROM * (TO / FROM).powf(i as f32 / n)), bin(FROM * (TO / FROM).powf((i + 1) as f32 / n)));
            let size = |k: usize| if k < N / 2 { re[k].hypot(im[k]) * 4.0 / N as f32 } else { 0.0 };
            // Low bars are narrower than what can be told apart: what lies between two is mixed from both.
            let v = if b - a < 1.5 { let m = (a + b) / 2.0; let k = m as usize; size(k) * (1.0 - m.fract()) + size(k + 1) * m.fract() } else { (a.round() as usize..(b.round() as usize).max(a.round() as usize + 1)).map(size).fold(0.0, f32::max) };
            // High tones are weaker in all music. Without this only the left side would move.
            *o = v * (1.0 + 5.0 * (i as f32 / n).powf(1.4));
            most = most.max(*o);
        }
        self.top = if most > self.top { self.top + (most - self.top) * 0.5 } else { (self.top * 0.994).max(most).max(0.004) };
        for o in out { *o = (1.0 + (*o / self.top).max(1e-4).log10() / 1.7).clamp(0.0, 1.0); }
    }
}
/// The bars on screen: up at once, down slowly.
pub fn follow(shown: &mut [f32], now: &[f32], step: f32) {
    let (up, down) = (1.0 - (-step / 0.022).exp(), 1.0 - (-step / 0.13).exp());
    for (s, n) in shown.iter_mut().zip(now) { *s += (n - *s) * if n > s { up } else { down } }
}
/// The fast Fourier transform, in place.
fn turn(re: &mut [f32; N], im: &mut [f32; N]) {
    let mut j = 0;
    for i in 1..N { let mut b = N >> 1; while j & b != 0 { j ^= b; b >>= 1 } j |= b; if i < j { re.swap(i, j); im.swap(i, j) } }
    let mut len = 2;
    while len <= N {
        let (wr, wi) = ((-2.0 * PI / len as f32).cos(), (-2.0 * PI / len as f32).sin());
        for s in (0..N).step_by(len) {
            let (mut cr, mut ci) = (1f32, 0f32);
            for k in s..s + len / 2 {
                let o = k + len / 2;
                let (tr, ti) = (re[o] * cr - im[o] * ci, re[o] * ci + im[o] * cr);
                (re[o], im[o]) = (re[k] - tr, im[k] - ti);
                re[k] += tr; im[k] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f32, loud: f32) -> [f32; 24] {
        let mut e = Ear::new(48_000.0);
        let mut b = [0.0; 24];
        for i in 0..4096 { e.add((i as f32 * f * 2.0 * PI / 48_000.0).sin() * loud); if i % 512 == 511 { e.bars(&mut b) } }
        b
    }
    fn top(b: &[f32]) -> usize { (0..b.len()).max_by(|a, c| b[*a].total_cmp(&b[*c])).unwrap() }
    #[test]
    fn low_tones_are_first_and_high_ones_last() {
        let at = [60.0, 250.0, 1000.0, 4000.0, 10_000.0].map(|f| top(&tone(f, 0.5)));
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        assert!(at[0] <= 3 && at[4] >= 20, "{at:?}");
    }
    #[test]
    fn quiet_music_moves_the_bars_too() { let (a, b) = (tone(440.0, 0.8), tone(440.0, 0.02)); assert!(a[top(&a)] > 0.9 && b[top(&b)] > 0.8, "{} {}", a[top(&a)], b[top(&b)]) }
    #[test]
    fn one_tone_leaves_the_far_bars_down() { let b = tone(440.0, 0.5); assert!(b[22] < 0.35 && b[0] < 0.5, "{b:?}") }
    #[test]
    fn silence_is_silence() { let mut e = Ear::new(44_100.0); let mut b = [1.0; 5]; e.bars(&mut b); assert_eq!(b, [0.0; 5]) }
    #[test]
    fn bars_jump_up_and_sink_slowly() { let mut s = [0.0, 1.0]; follow(&mut s, &[1.0, 0.0], 0.033); assert!(s[0] > 0.7 && s[1] > 0.7, "{s:?}") }
}
