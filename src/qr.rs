//! A code a phone reads with its camera, made of a short text. One way of writing (bytes), one strength (a seventh of it may be hidden), versions 1 to 10.
/// The squares, row by row. True is dark.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Code { pub n: usize, dots: Vec<bool>, fixed: Vec<bool> }
/// For each version: how many words check a block, and how many blocks there are.
const CHECK: [usize; 10] = [10, 16, 26, 18, 24, 16, 18, 22, 22, 26];
const BLOCKS: [usize; 10] = [1, 1, 1, 2, 2, 4, 4, 4, 5, 5];

/// How many words fit into a version, those that check included.
fn room(v: usize) -> usize { let mut b = (16 * v + 128) * v + 64; if v >= 2 { let a = v / 7 + 2; b -= (25 * a - 10) * a - 55; if v >= 7 { b -= 36 } } b / 8 }
fn mul(a: u8, b: u8) -> u8 { let mut z = 0u8; for i in (0..8).rev() { z = (z << 1) ^ if z & 0x80 != 0 { 0x1d } else { 0 }; if b >> i & 1 != 0 { z ^= a } } z }
/// The words that check others.
fn check(data: &[u8], n: usize) -> Vec<u8> {
    let mut by = vec![0u8; n];
    by[n - 1] = 1;
    let mut root = 1;
    for _ in 0..n { for j in 0..n { by[j] = mul(by[j], root); if j + 1 < n { by[j] ^= by[j + 1] } } root = mul(root, 2) }
    let mut left = vec![0u8; n];
    for b in data { let f = b ^ left.remove(0); left.push(0); for (l, d) in left.iter_mut().zip(&by) { *l ^= mul(*d, f) } }
    left
}
impl Code {
    pub fn new(text: &str) -> Option<Self> {
        let t = text.as_bytes();
        let v = (1..=10).find(|v| { let have = room(*v) - CHECK[v - 1] * BLOCKS[v - 1]; 4 + if *v < 10 { 8 } else { 16 } + t.len() * 8 <= have * 8 })?;
        let have = room(v) - CHECK[v - 1] * BLOCKS[v - 1];
        // The text as bits, filled up to the end.
        let mut bits: Vec<bool> = vec![];
        let put = |bits: &mut Vec<bool>, x: usize, n: usize| for i in (0..n).rev() { bits.push(x >> i & 1 != 0) };
        put(&mut bits, 4, 4);
        put(&mut bits, t.len(), if v < 10 { 8 } else { 16 });
        for b in t { put(&mut bits, *b as usize, 8) }
        let end = (have * 8 - bits.len()).min(4);
        put(&mut bits, 0, end);
        while bits.len() % 8 != 0 { bits.push(false) }
        let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |a, b| a << 1 | *b as u8)).collect();
        for p in [0xec, 0x11].into_iter().cycle() { if data.len() >= have { break } data.push(p) }
        // Blocks, each with its own check, one word of each in turn.
        let (blocks, by) = (BLOCKS[v - 1], CHECK[v - 1]);
        let (short, whole) = (blocks - room(v) % blocks, room(v) / blocks - by);
        let (mut parts, mut at) = (vec![], 0);
        for i in 0..blocks { let n = whole + (i >= short) as usize; let d = &data[at..at + n]; at += n; parts.push((d.to_vec(), check(d, by))) }
        let mut all = vec![];
        for i in 0..=whole { for p in &parts { if let Some(b) = p.0.get(i) { all.push(*b) } } }
        for i in 0..by { for p in &parts { all.push(p.1[i]) } }
        let n = v * 4 + 17;
        let mut c = Self { n, dots: vec![false; n * n], fixed: vec![false; n * n] };
        c.frame(v);
        c.fill(&all);
        let mask = (0..8).min_by_key(|m| { let mut t = c.clone(); t.mask(*m); t.form(*m); t.bad() })?;
        c.mask(mask);
        c.form(mask);
        Some(c)
    }
    pub fn dark(&self, x: usize, y: usize) -> bool { self.dots[y * self.n + x] }
    fn set(&mut self, x: usize, y: usize, on: bool) { let i = y * self.n + x; (self.dots[i], self.fixed[i]) = (on, true) }
    fn frame(&mut self, v: usize) {
        let n = self.n;
        for i in 0..n { self.set(6, i, i % 2 == 0); self.set(i, 6, i % 2 == 0) }
        for (cx, cy) in [(3i32, 3i32), (n as i32 - 4, 3), (3, n as i32 - 4)] {
            for dy in -4..=4i32 { for dx in -4..=4i32 { let (x, y, d) = (cx + dx, cy + dy, dx.abs().max(dy.abs())); if (0..n as i32).contains(&x) && (0..n as i32).contains(&y) { self.set(x as usize, y as usize, d != 2 && d != 4) } } }
        }
        if v > 1 {
            let many = v / 7 + 2;
            let step = (v * 4 + 4).div_ceil(2 * many - 2) * 2;
            let mut at: Vec<usize> = (0..many - 1).map(|i| n - 7 - i * step).collect();
            at.push(6);
            for (i, cx) in at.iter().enumerate() { for (j, cy) in at.iter().enumerate() {
                // Not where the three large eyes are. The last place is the first line.
                if (i == many - 1 && j == many - 1) || (i == 0 && j == many - 1) || (i == many - 1 && j == 0) { continue }
                for dy in 0..5usize { for dx in 0..5usize { let d = (dx as i32 - 2).abs().max((dy as i32 - 2).abs()); self.set(cx + dx - 2, cy + dy - 2, d != 1) } }
            } }
        }
        self.form(0);
        if v >= 7 {
            let mut r = v;
            for _ in 0..12 { r = (r << 1) ^ ((r >> 11) * 0x1f25) }
            let b = v << 12 | r;
            for i in 0..18 { let (on, x, y) = (b >> i & 1 != 0, n - 11 + i % 3, i / 3); self.set(x, y, on); self.set(y, x, on) }
        }
    }
    /// Which mask it has, twice.
    fn form(&mut self, mask: usize) {
        let (n, data) = (self.n, mask);
        let mut r = data;
        for _ in 0..10 { r = (r << 1) ^ ((r >> 9) * 0x537) }
        let b = (data << 10 | r) ^ 0x5412;
        let on = |i: usize| b >> i & 1 != 0;
        for i in 0..6 { self.set(8, i, on(i)) }
        self.set(8, 7, on(6)); self.set(8, 8, on(7)); self.set(7, 8, on(8));
        for i in 9..15 { self.set(14 - i, 8, on(i)) }
        for i in 0..8 { self.set(n - 1 - i, 8, on(i)) }
        for i in 8..15 { self.set(8, n - 15 + i, on(i)) }
        self.set(8, n - 8, true);
    }
    fn fill(&mut self, data: &[u8]) {
        let (n, mut i) = (self.n, 0);
        let mut right = n as i32 - 1;
        while right >= 1 {
            if right == 6 { right = 5 }
            for v in 0..n { for j in 0..2 {
                let x = (right - j) as usize;
                let y = if (right + 1) & 2 == 0 { n - 1 - v } else { v };
                if !self.fixed[y * n + x] && i < data.len() * 8 { self.dots[y * n + x] = data[i >> 3] >> (7 - (i & 7)) & 1 != 0; i += 1 }
            } }
            right -= 2;
        }
    }
    fn mask(&mut self, m: usize) {
        for y in 0..self.n { for x in 0..self.n {
            let on = match m { 0 => (x + y) % 2, 1 => y % 2, 2 => x % 3, 3 => (x + y) % 3, 4 => (x / 3 + y / 2) % 2, 5 => x * y % 2 + x * y % 3, 6 => (x * y % 2 + x * y % 3) % 2, _ => ((x + y) % 2 + x * y % 3) % 2 } == 0;
            let i = y * self.n + x;
            if on && !self.fixed[i] { self.dots[i] ^= true }
        } }
    }
    /// How hard it is to read.
    fn bad(&self) -> usize {
        let n = self.n;
        let mut b = 0;
        for turn in [false, true] { for a in 0..n {
            let line: Vec<bool> = (0..n).map(|i| if turn { self.dark(a, i) } else { self.dark(i, a) }).collect();
            for r in line.chunk_by(|a, b| a == b) { if r.len() >= 5 { b += r.len() - 2 } }
            for w in line.windows(11) { if w == [true, false, true, true, true, false, true, false, false, false, false] || w == [false, false, false, false, true, false, true, true, true, false, true] { b += 40 } }
        } }
        for y in 0..n - 1 { for x in 0..n - 1 { let c = self.dark(x, y); if c == self.dark(x + 1, y) && c == self.dark(x, y + 1) && c == self.dark(x + 1, y + 1) { b += 3 } } }
        let dark = self.dots.iter().filter(|d| **d).count();
        b + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_large_as_it_has_to_be() {
        for (len, n) in [(1, 21), (14, 21), (15, 25), (26, 25), (27, 29), (42, 29), (43, 33), (62, 33), (84, 37), (106, 41), (122, 45), (152, 49), (180, 53), (213, 57)] { assert_eq!(Code::new(&"a".repeat(len)).unwrap().n, n, "{len}") }
        assert_eq!(Code::new(&"a".repeat(214)), None);
        assert_eq!((1..=10).map(room).collect::<Vec<_>>(), [26, 44, 70, 100, 134, 172, 196, 242, 292, 346]);
    }
    #[test]
    fn the_eyes_are_where_they_belong() {
        let c = Code::new("http://192.168.1.23:50817/abcdefghijklmnop").unwrap();
        for (x, y) in [(0, 0), (c.n - 7, 0), (0, c.n - 7)] { for i in 0..7 { assert!(c.dark(x + i, y) && c.dark(x, y + i) && c.dark(x + 6, y + i) && c.dark(x + 3, y + 3) && !c.dark(x + 1, y + 1)) } }
        assert!(c.dark(8, c.n - 8));
    }
    /// Writes them for a reader outside: `NOON_QR=dir cargo test`.
    #[test]
    fn for_a_reader_outside() {
        let Ok(d) = std::env::var("NOON_QR") else { return };
        for t in ["http://10.0.0.7:49152/k3v9", "http://192.168.1.23:50817/abcdefghijklmnop", "שלום 😀", "x", &"0123456789abcdef".repeat(13)] {
            let c = Code::new(t).unwrap();
            let (k, m) = (6, 4);
            let w = (c.n + 2 * m) * k;
            let mut s = format!("P1\n# {t}\n{w} {w}\n");
            for y in 0..w { for x in 0..w { let (a, b) = ((x / k).wrapping_sub(m), (y / k).wrapping_sub(m)); s += if a < c.n && b < c.n && c.dark(a, b) { "1 " } else { "0 " } } s += "\n" }
            std::fs::write(format!("{d}/{}.pbm", c.n), s).unwrap();
        }
    }
}
