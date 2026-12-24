//! A colour in the ways it is written, and the last ones that were taken.

pub fn parts(c: u32) -> [u8; 3] { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
/// Written as HEX, RGB or HSL. `with`: as a program reads it, not only the numbers.
pub fn text(c: u32, way: u8, with: bool) -> String {
    let [r, g, b] = parts(c);
    match way {
        0 => format!("#{:06X}", c & 0xffffff),
        1 if with => format!("rgb({r}, {g}, {b})"),
        1 => format!("{r}, {g}, {b}"),
        _ => { let [h, s, l] = hsl(c); if with { format!("hsl({h}, {s}%, {l}%)") } else { format!("{h}, {s}%, {l}%") } }
    }
}
pub fn hsl(c: u32) -> [u32; 3] {
    let [r, g, b] = parts(c).map(|v| v as f32 / 255.0);
    let (a, z) = (r.max(g).max(b), r.min(g).min(b));
    let (d, l) = (a - z, (a + z) / 2.0);
    let s = if d > 0.0 { d / (1.0 - (2.0 * l - 1.0).abs()) } else { 0.0 };
    let h = if d == 0.0 { 0.0 } else if a == r { ((g - b) / d).rem_euclid(6.0) } else if a == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [(h * 60.0).round() as u32 % 360, (s * 100.0).round() as u32, (l * 100.0).round() as u32]
}
/// Whether dark words are better read on it than white ones.
pub fn light(c: u32) -> bool { let [r, g, b] = parts(c).map(|v| v as u32); r * 299 + g * 587 + b * 114 > 150_000 }

/// The last ones, the newest first.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Hues(pub Vec<u32>);
impl Hues {
    pub const MOST: usize = 12;
    pub fn read(s: &str) -> Self { Self(s.split_whitespace().filter_map(|w| w.strip_prefix('#').filter(|w| w.len() == 6).and_then(|w| u32::from_str_radix(w, 16).ok())).take(Self::MOST).collect()) }
    pub fn write(&self) -> String { self.0.iter().map(|c| text(*c, 0, false)).collect::<Vec<_>>().join(" ") }
    pub fn add(&mut self, c: u32) { self.0.retain(|o| *o != c); self.0.insert(0, c); self.0.truncate(Self::MOST) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writes_a_colour_in_three_ways() {
        assert_eq!([0, 1, 2].map(|w| text(0xff9a62, w, false)), ["#FF9A62", "255, 154, 98", "21, 100%, 69%"]);
        assert_eq!([0, 1, 2].map(|w| text(0xff9a62, w, true)), ["#FF9A62", "rgb(255, 154, 98)", "hsl(21, 100%, 69%)"]);
        for (c, h) in [(0, [0, 0, 0]), (0xffffff, [0, 0, 100]), (0x808080, [0, 0, 50]), (0xff0000, [0, 100, 50]), (0x00ff00, [120, 100, 50]), (0x0000ff, [240, 100, 50]), (0xff0001, [0, 100, 50]), (0x800080, [300, 100, 25])] { assert_eq!(hsl(c), h, "{c:06x}") }
    }
    #[test]
    fn keeps_the_last_ones_once_each() {
        let mut h = Hues::default();
        for i in 0..20 { h.add(i) }
        h.add(15);
        assert_eq!((h.0.len(), h.0[0], h.0[1]), (Hues::MOST, 15, 19));
        assert_eq!(Hues::read(&h.write()), h);
        assert_eq!(Hues::read("#12 junk #GGGGGG #00FF00"), Hues(vec![0xff00]));
    }
}
