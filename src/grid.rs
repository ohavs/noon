//! How the large windows divide their space. Only numbers, so that every shape of screen can be tried in a test.

/// Around everything, below the first line, and between the parts.
pub const PAD: f32 = 24.0;
pub const TOP: f32 = 66.0;
pub const GAP: f32 = 20.0;
pub const NEAR: f32 = 14.0;
/// Between small pictures.
const BIT: f32 = 10.0;
/// In a line that moves sideways: the first small one and the air behind it.
pub const FIRST: f32 = 132.0 + 16.0;

/// The ways to look at the backgrounds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// The picture, and one line of small ones that moves sideways. The first of them stays where it is.
    Strip,
    /// The picture as large as it can be, and every background under it at once. Clocks and controls in two columns.
    Lines,
    /// The picture with large clocks under it, and beside it larger backgrounds that move up and down.
    Side,
    /// Only backgrounds, large. The chosen one is the picture.
    Wall,
}
/// The background editor in units. Everything as [x, y, wide, high], from where reading starts.
#[derive(Clone, PartialEq, Debug)]
pub struct Room {
    pub shape: Shape,
    /// How many dots of the screen one unit takes, the window in units, and the free space at both sides.
    pub s: f32, pub w: f32, pub h: f32, pub left: f32,
    /// The picture, at most; all the small ones, how many in a line, and one of them.
    pub view: [f32; 4], pub wall: [f32; 4], pub cols: usize, pub tile: (f32, f32),
    /// Where the clocks to choose from are, when they have a place of their own.
    pub faces: [f32; 4],
    /// The columns of controls, and whether a single one holds those of the background and of the clock together.
    pub pads: Vec<f32>, pub pad: f32, pub both: bool,
}
impl Room {
    /// For reading from right to left.
    pub fn mirror(mut self) -> Self {
        for r in [&mut self.view, &mut self.wall, &mut self.faces] { r[0] = self.w - r[0] - r[2] }
        for x in &mut self.pads { *x = self.w - *x - self.pad }
        self
    }
    /// Where a small picture is, moved up by `scroll`.
    pub fn place(&self, he: bool, i: usize, scroll: f32) -> (f32, f32) {
        let (a, [x, y, w, _]) = ((i % self.cols) as f32 * (self.tile.0 + BIT), self.wall);
        (if he { x + w - a - self.tile.0 } else { x + a }, y + (i / self.cols) as f32 * (self.tile.1 + BIT) - scroll)
    }
    /// How far `n` of them can be moved.
    pub fn limit(&self, n: usize) -> f32 { (n.div_ceil(self.cols) as f32 * (self.tile.1 + BIT) - BIT - self.wall[3]).max(0.0) }
    /// How far to move for this one to be in the middle.
    pub fn onto(&self, i: usize, n: usize) -> f32 { ((i / self.cols) as f32 * (self.tile.1 + BIT) + self.tile.1 / 2.0 - self.wall[3] / 2.0).clamp(0.0, self.limit(n)) }
}

/// The window in the middle of the screen, always as large as this.
pub const SMALL: (f32, f32) = (1204.0, 656.0);
pub fn small(size: u8, s: f32) -> Room {
    let ((w, h), pad, wide) = (SMALL, 308.0, 828.0);
    let high = h - TOP - PAD;
    let shape = if size == 0 { Shape::Strip } else { Shape::Wall };
    let (cols, tile, wall) = match size { 0 => (1, (132.0, 74.0), [PAD + FIRST, h - PAD - 84.0, wide - FIRST, 74.0]), n => (if n == 1 { 4 } else { 2 }, (0.0, 0.0), [PAD, TOP, wide, high]) };
    let tile = if size == 0 { tile } else { let t = (wide - BIT * (cols as f32 - 1.0)) / cols as f32; (t, t * 9.0 / 16.0) };
    Room { shape, s, w, h, left: PAD, view: [PAD, TOP, wide, 466.0], wall, cols, tile, faces: [0.0; 4], pads: vec![w - PAD - pad], pad, both: false }
}
/// As large as the screen. `px`: the room there is. `dpi`: the size the user likes things to have. `ratio`: height by width of the picture. `n`: how many backgrounds.
pub fn large(size: u8, px: (f32, f32), dpi: f32, ratio: f32, n: usize) -> Room {
    // Never larger than what fits, a little larger on very large screens.
    let fit = |least: (f32, f32)| { let s = dpi.max(px.1 / 1080.0).min(px.1 / least.1).min(px.0 / least.0); (s, px.0 / s, px.1 / s) };
    let hold = Room { shape: Shape::Lines, s: 1.0, w: 0.0, h: 0.0, left: PAD, view: [0.0; 4], wall: [0.0; 4], cols: 1, tile: (0.0, 0.0), faces: [0.0; 4], pads: vec![], pad: 0.0, both: false };
    if size == 0 {
        let (s, w, h) = fit((1400.0, 800.0));
        let high = h - TOP - PAD;
        let fits = |v: f32| (4..=n.max(4)).filter_map(|c| {
            let tw = (v - BIT * (c as f32 - 1.0)) / c as f32;
            let th = tw * 9.0 / 16.0;
            (tw >= 80.0 && v * ratio + 16.0 + n.div_ceil(c) as f32 * (th + BIT) - BIT <= high).then_some((c, tw, th))
        }).next();
        // The largest picture that leaves room for all the small ones, unless it makes them hard to see.
        let most = w - 2.0 * PAD - GAP - 2.0 * 268.0 - NEAR;
        let good = |v: f32, tw: f32| v * (tw / 125.0).min(1.0).powf(0.8);
        let (v, cols, tw, th) = (0..).map(|i| most - 2.0 * i as f32).take_while(|v| *v >= 380.0).filter_map(|v| fits(v).map(|f| (v, f.0, f.1, f.2))).max_by(|a, b| good(a.0, a.2).total_cmp(&good(b.0, b.2))).unwrap_or((380.0, 4, 87.5, 49.0));
        let pad = ((w - 2.0 * PAD - GAP - NEAR - v) / 2.0).min(340.0);
        let left = (w - v - GAP - NEAR - 2.0 * pad) / 2.0;
        let (one, y) = (left + v + GAP, TOP + v * ratio + 16.0);
        let two = one + pad + NEAR;
        return Room { shape: Shape::Lines, s, w, h, left, view: [left, TOP, v, v * ratio], wall: [left, y, v, h - PAD - y], cols, tile: (tw, th), faces: [two + 16.0, TOP + 52.0, pad - 32.0, 0.0], pads: vec![one, two], pad, ..hold };
    }
    if size == 1 {
        let (s, w, h) = fit((1260.0, 656.0));
        let (high, pad, cols) = (h - TOP - PAD, if w > 1700.0 { 330.0 } else { 304.0 }, if w >= 1480.0 { 2 } else { 1 });
        // The picture may not push the clocks out.
        let most = (high - 16.0 - 176.0) / ratio;
        let tile = (w * 0.143).clamp(220.0, 330.0);
        let rest = |t: f32| w - 2.0 * PAD - 2.0 * GAP - pad - (cols as f32 * (t + BIT) - BIT);
        let tile = if rest(tile) > most { (tile + (rest(tile) - most) / cols as f32).min(420.0) } else { tile };
        let g = cols as f32 * (tile + BIT) - BIT;
        let v = rest(tile).min(most);
        let left = (w - v - g - pad - 2.0 * GAP) / 2.0;
        let (mid, y) = (left + g + GAP, TOP + v * ratio + 16.0);
        return Room { shape: Shape::Side, s, w, h, left, view: [mid, TOP, v, v * ratio], wall: [left, TOP, g, high], cols, tile: (tile, tile * 9.0 / 16.0), faces: [mid, y, v, h - PAD - y], pads: vec![mid + v + GAP], pad, both: h >= 916.0 };
    }
    let (s, w, h) = fit((1160.0, 656.0));
    let pad = if w > 1700.0 { 330.0 } else { 304.0 };
    let wide = w - 2.0 * PAD - GAP - pad;
    let cols = ((wide / 440.0).round() as usize).max(2);
    let t = (wide - BIT * (cols as f32 - 1.0)) / cols as f32;
    let wall = [PAD, TOP, wide, h - TOP - PAD];
    Room { shape: Shape::Wall, s, w, h, left: PAD, view: wall, wall, cols, tile: (t, t * 9.0 / 16.0), pads: vec![PAD + wide + GAP], pad, ..hold }
}
/// Shares `n` things out over a space so that each is as large as it can be. Returns how many in a line, and one of them.
pub fn share(wide: f32, high: f32, n: usize, gap: f32) -> (usize, f32, f32) {
    let of = |c: usize| ((wide + gap) / c as f32 - gap, (high + gap) / n.div_ceil(c) as f32 - gap);
    let good = |c: usize| { let (w, h) = of(c); (w / 1.35).min(h) };
    let c = (1..=n.max(1)).max_by(|a, b| good(*a).total_cmp(&good(*b))).unwrap_or(1);
    (c, of(c).0, of(c).1)
}

/// Shares out parts of these heights over `n` columns, in their order inside each: the lowest whole there can be,
/// and when one part alone is that tall, the others as even as they get.
/// Returns the column of every part and the height of all.
pub fn columns(tall: &[f32], n: usize, gap: f32) -> (Vec<usize>, f32) {
    let n = n.max(1);
    let mut best: (Vec<usize>, f32) = (vec![0; tall.len()], f32::MAX);
    let mut even = f32::MAX;
    for k in 0..n.pow(tall.len() as u32) {
        let (mut k, mut of, mut sum) = (k, vec![], vec![-gap; n]);
        for t in tall { of.push(k % n); sum[k % n] += t + gap; k /= n }
        let all = sum.iter().copied().fold(0.0, f32::max);
        // The first part starts the first column, the next new one the second, and so on.
        let mut next = 0;
        if of.iter().any(|c| { let bad = *c > next; next = next.max(c + 1); bad }) { continue }
        let spread = sum.iter().map(|s| s * s).sum::<f32>();
        if all < best.1 - 0.5 || all < best.1 + 0.5 && spread < even { (best, even) = ((of, all), spread) }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREENS: [(f32, f32, f32); 14] = [(1920.0, 1080.0, 1.0), (1920.0, 1080.0, 1.25), (1920.0, 1080.0, 1.5), (1366.0, 768.0, 1.0), (1280.0, 720.0, 1.0), (1600.0, 900.0, 1.0), (2560.0, 1440.0, 1.0), (2560.0, 1440.0, 1.5), (3840.0, 2160.0, 1.5), (3840.0, 2160.0, 2.0), (3440.0, 1440.0, 1.0), (1920.0, 1200.0, 1.0), (1280.0, 1024.0, 1.0), (2880.0, 1800.0, 2.0)];
    /// Nothing may stand on another thing or outside.
    fn apart(r: &Room, about: &str) {
        let mut all = vec![r.wall];
        if r.shape != Shape::Wall { all.push(r.view) }
        if r.shape == Shape::Side { all.push(r.faces) }
        for x in &r.pads { all.push([*x, TOP, r.pad, r.h - TOP - PAD]) }
        for (i, a) in all.iter().enumerate() {
            assert!(a[0] >= PAD - 0.1 && a[1] >= TOP - 0.1 && a[0] + a[2] <= r.w - PAD + 0.1 && a[1] + a[3] <= r.h - PAD + 0.1, "{about}: {a:?} outside of {r:?}");
            for b in &all[i + 1..] { assert!(a[0] + a[2] <= b[0] + 0.1 || b[0] + b[2] <= a[0] + 0.1 || a[1] + a[3] <= b[1] + 0.1 || b[1] + b[3] <= a[1] + 0.1, "{about}: {a:?} on {b:?}") }
        }
    }
    #[test]
    fn every_way_to_look_fits_every_screen() {
        for (w, h, dpi) in SCREENS { for bar in [48.0 * dpi, 2.0] { for size in 0..3u8 { for he in [false, true] {
            let r = large(size, (w, h - bar), dpi, h / w, 26);
            let about = format!("{w}x{h} at {dpi}, {size}: {:?} s {:.2} {:.0}x{:.0} view {:.0?} tile {:.0?} x{} faces {:.0?} pad {:.0}", r.shape, r.s, r.w, r.h, r.view, r.tile, r.cols, r.faces, r.pad);
            if bar > 2.0 && !he { println!("{about}") }
            let r = if he { r.mirror() } else { r };
            apart(&r, &about);
            assert!((r.w * r.s - w).abs() < 1.0 && (r.h * r.s - h + bar).abs() < 1.0, "{about}");
            assert!((r.cols as f32 * (r.tile.0 + BIT) - BIT - r.wall[2]).abs() < 0.2, "{about}");
            for i in [0, 25] { let (x, _) = r.place(he, i, 0.0); assert!(x >= r.wall[0] - 0.1 && x + r.tile.0 <= r.wall[0] + r.wall[2] + 0.1, "{about}") }
            // The last one can be reached, and nothing beyond it.
            assert!((r.place(he, 25, r.limit(26)).1 + r.tile.1 - r.wall[1] - r.wall[3]).abs() < 0.2 || r.limit(26) == 0.0, "{about}");
            match r.shape {
                Shape::Lines => assert!(r.limit(26) == 0.0 && r.view[2] >= 640.0 && r.pad >= 267.9, "{about}"),
                Shape::Side => assert!(r.tile.0 >= 219.0 && r.view[2] >= 460.0 && r.faces[3] >= 170.0, "{about}"),
                _ => assert!(r.tile.0 >= 320.0, "{about}"),
            }
            // Never much smaller than the user likes things, on screens of a usual size.
            if h / dpi >= 700.0 && w / dpi >= 1240.0 { assert!(r.s >= dpi * if size == 0 { 0.79 } else { 0.95 }, "{about}") }
        } } } }
        for size in 0..3 { for he in [false, true] { let r = small(size, 1.0); apart(&if he { r.mirror() } else { r }, "small") } }
    }
    #[test]
    fn things_get_the_most_room() {
        assert_eq!(share(288.0, 644.0, 27, 6.0).0, 3);
        let (c, w, h) = share(900.0, 320.0, 27, 6.0);
        assert!(w > 85.0 && h > 60.0, "{c} {w} {h}");
    }
    #[test]
    fn parts_go_into_columns_as_low_as_they_can() {
        let (of, all) = columns(&[284.0, 304.0, 324.0, 334.0, 396.0], 2, 24.0);
        let sum = |c| of.iter().zip([284.0, 304.0, 324.0, 334.0, 396.0]).filter(|(o, _)| **o == c).map(|(_, t)| t + 24.0).sum::<f32>() - 24.0;
        assert_eq!((of[0], all), (0, sum(0).max(sum(1))));
        assert!(all < 975.0, "{all}");
        assert_eq!(columns(&[10.0, 20.0], 1, 5.0), (vec![0, 0], 35.0));
        assert_eq!(columns(&[10.0, 20.0], 3, 5.0).1, 20.0);
        // One long part: the rest is still shared evenly.
        assert_eq!(columns(&[20.0, 25.0, 30.0, 140.0, 25.0, 30.0], 3, 5.0).0.iter().filter(|c| **c == 1).count(), 2);
    }
}
