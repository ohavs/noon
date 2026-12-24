//! The one colour of a picture: the hue that takes most of it, weighed by how strong it is.
//! Colours are mixed in OKLab, where the same step looks the same in every hue.

/// A hue in degrees and how much colour there is; a grey picture has none.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tone { pub hue: f32, pub strong: bool }
impl Tone {
    /// Red, green and blue (0 to 1) of this hue at a lightness. How colourful: `part` of what the picture has, and `more`; 0.1 together is a lot. Never leaves what a screen can show.
    pub fn at(&self, l: f32, part: f32, more: f32) -> [f32; 3] {
        let s = self.hue.to_radians().sin_cos();
        let mut c = part * if self.strong { 0.075 } else { 0.008 } + more;
        loop { let p = rgb(l, c * s.1, c * s.0); if c < 0.002 || p.iter().all(|v| (-0.001..=1.001).contains(v)) { return p.map(|v| v.clamp(0.0, 1.0)) } c *= 0.94 }
    }
    pub fn write(&self) -> String { format!("{} {}", self.hue.round(), self.strong as u8) }
    pub fn read(s: &str) -> Option<Self> { let mut p = s.split_whitespace(); Some(Self { hue: p.next()?.parse::<f32>().ok().filter(|h| (0.0..=360.0).contains(h))?, strong: p.next()? == "1" }) }
}
fn line(v: f32) -> f32 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn curve(v: f32) -> f32 { if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }
/// Lightness and the two axes of colour.
pub fn lab(r: f32, g: f32, b: f32) -> [f32; 3] {
    let (r, g, b) = (line(r), line(g), line(b));
    let (l, m, s) = ((0.41222146 * r + 0.53633255 * g + 0.051445995 * b).cbrt(), (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt(), (0.08830246 * r + 0.28171885 * g + 0.6299787 * b).cbrt());
    [0.21045426 * l + 0.7936178 * m - 0.004072047 * s, 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.025904037 * l + 0.78277177 * m - 0.80867577 * s]
}
fn rgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    let [x, y, z] = [l + 0.39633778 * a + 0.21580376 * b, l - 0.105561346 * a - 0.06385417 * b, l - 0.08948418 * a - 1.2914855 * b].map(|v| v * v * v);
    [4.0767417 * x - 3.3077116 * y + 0.23096994 * z, -1.268438 * x + 2.6097574 * y - 0.34131938 * z, -0.0041960863 * x - 0.7034186 * y + 1.7076147 * z].map(|v| if v < 0.0 { v * 12.92 } else { curve(v) })
}
/// `p`: rows of blue, green, red and one more.
pub fn of(p: &[u8]) -> Tone {
    let (mut bins, mut all, mut n) = ([0f32; 36], 0f32, 0f32);
    let step = (p.len() / 4 / 20_000).max(1);
    for c in p.chunks_exact(4).step_by(step) {
        let [l, a, b] = lab(c[2] as f32 / 255.0, c[1] as f32 / 255.0, c[0] as f32 / 255.0);
        let much = a.hypot(b);
        // What is nearly black or white has no colour anyone would name.
        bins[(b.atan2(a).to_degrees().rem_euclid(360.0) / 10.0) as usize % 36] += much * much * if l > 0.15 && l < 0.97 { 1.0 } else { 0.2 };
        all += much; n += 1.0;
    }
    let near = |j: usize, d: usize| (j + 36 + d - 1) % 36;
    let sum = |j: usize| bins[near(j, 0)] * 0.7 + bins[j] + bins[near(j, 2)] * 0.7;
    let best = (0..36).max_by(|a, b| sum(*a).total_cmp(&sum(*b))).unwrap();
    let (mut x, mut y) = (0.0, 0.0);
    for d in 0..3 { let j = near(best, d); let (s, c) = (j as f32 * 10.0 + 5.0).to_radians().sin_cos(); x += c * bins[j]; y += s * bins[j] }
    Tone { hue: if x == 0.0 && y == 0.0 { 250.0 } else { y.atan2(x).to_degrees().rem_euclid(360.0) }, strong: n > 0.0 && all / n >= 0.025 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(c: [u8; 3], n: usize) -> Vec<u8> { [c[2], c[1], c[0], 255].repeat(n) }
    #[test]
    fn the_colour_that_takes_most_wins() {
        let sea = of(&flat([20, 90, 200], 900)); let mut p = flat([20, 90, 200], 900); p.extend(flat([220, 60, 30], 200)); p.extend(flat([250, 250, 250], 3000));
        let t = of(&p); assert!(t.strong && (t.hue - sea.hue).abs() < 6.0 && t.hue > 240.0 && t.hue < 275.0, "{t:?} {sea:?}");
    }
    #[test]
    fn grey_stays_grey() {
        let t = of(&flat([120, 121, 122], 500)); assert!(!t.strong);
        let c = t.at(0.4, 1.0, 0.0); assert!(c.iter().fold(0f32, |a, b| a.max(*b)) - c.iter().fold(1f32, |a, b| a.min(*b)) < 0.06, "{c:?}");
        assert!(!of(&[]).strong);
    }
    #[test]
    fn every_hue_can_be_shown_and_read_back() {
        for h in 0..36 { for l in [0.2, 0.5, 0.95] { let t = Tone { hue: h as f32 * 10.0, strong: true }; let c = t.at(l, 1.0, 0.045); let [m, a, b] = lab(c[0], c[1], c[2]);
            assert!((m - l).abs() < 0.03, "{h} {l} {m}"); if a.hypot(b) > 0.03 { let d = (b.atan2(a).to_degrees() - t.hue).rem_euclid(360.0); assert!(d < 6.0 || d > 354.0, "{h} {l} {d}") } } }
        let t = Tone { hue: 211.0, strong: true }; assert_eq!(Tone::read(&t.write()), Some(t)); assert_eq!(Tone::read("x 1"), None); assert_eq!(Tone::read("400 1"), None);
    }
}
