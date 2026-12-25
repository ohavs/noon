//! How the window of the background editor divides its space. Only numbers, so that every shape of screen can be tried in a test.

/// Around everything, below the first line, and between the parts.
pub const PAD: f32 = 24.0;
pub const TOP: f32 = 66.0;
pub const GAP: f32 = 20.0;
pub const NEAR: f32 = 14.0;
/// Between small pictures.
const BIT: f32 = 10.0;

/// The background editor in units: the picture as large as it can be, every background under it, and beside it the controls of the background and those of the letters.
/// Everything as [x, y, wide, high], from where reading starts.
#[derive(Clone, PartialEq, Debug)]
pub struct Room {
    /// How many dots of the screen one unit takes, the window in units, and the free space at both sides.
    pub s: f32, pub w: f32, pub h: f32, pub left: f32,
    /// The picture; all the small ones, how many in a line, and one of them.
    pub view: [f32; 4], pub wall: [f32; 4], pub cols: usize, pub tile: (f32, f32),
    /// The two columns of controls: where each begins, and how wide they are.
    pub pads: [f32; 2], pub pad: f32,
}
impl Room {
    /// For reading from right to left.
    pub fn mirror(mut self) -> Self {
        for r in [&mut self.view, &mut self.wall] { r[0] = self.w - r[0] - r[2] }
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

/// So many of the small pictures are in sight at once. The others come with the wheel, so that more backgrounds never make them smaller.
const SEEN: usize = 27;
/// `px`: the room there is. `dpi`: the size the user likes things to have. `ratio`: height by width of the picture. `n`: how many backgrounds.
pub fn room(px: (f32, f32), dpi: f32, ratio: f32, n: usize) -> Room {
    // Never larger than what fits, a little larger on very large screens.
    let s = dpi.max(px.1 / 1080.0).min(px.1 / 800.0).min(px.0 / 1400.0);
    let (w, h) = (px.0 / s, px.1 / s);
    let high = h - TOP - PAD;
    let n = n.min(SEEN);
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
    Room { s, w, h, left, view: [left, TOP, v, v * ratio], wall: [left, y, v, h - PAD - y], cols, tile: (tw, th), pads: [one, one + pad + NEAR], pad }
}
/// Shares `n` things out over a space so that each is as large as it can be. Returns how many in a line, and one of them.
pub fn share(wide: f32, high: f32, n: usize, gap: f32) -> (usize, f32, f32) {
    let of = |c: usize| ((wide + gap) / c as f32 - gap, (high + gap) / n.div_ceil(c) as f32 - gap);
    let good = |c: usize| { let (w, h) = of(c); (w / 1.35).min(h) };
    let c = (1..=n.max(1)).max_by(|a, b| good(*a).total_cmp(&good(*b))).unwrap_or(1);
    (c, of(c).0, of(c).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREENS: [(f32, f32, f32); 14] = [(1920.0, 1080.0, 1.0), (1920.0, 1080.0, 1.25), (1920.0, 1080.0, 1.5), (1366.0, 768.0, 1.0), (1280.0, 720.0, 1.0), (1600.0, 900.0, 1.0), (2560.0, 1440.0, 1.0), (2560.0, 1440.0, 1.5), (3840.0, 2160.0, 1.5), (3840.0, 2160.0, 2.0), (3440.0, 1440.0, 1.0), (1920.0, 1200.0, 1.0), (1280.0, 1024.0, 1.0), (2880.0, 1800.0, 2.0)];
    /// How many backgrounds there are to choose from: ours, and the user's own.
    const N: usize = 27;
    #[test]
    fn everything_fits_every_screen() {
        for (w, h, dpi) in SCREENS { for bar in [48.0 * dpi, 2.0] { for he in [false, true] {
            let r = room((w, h - bar), dpi, h / w, N);
            let about = format!("{w}x{h} at {dpi}: s {:.2} {:.0}x{:.0} view {:.0?} tile {:.0?} x{} pad {:.0}", r.s, r.w, r.h, r.view, r.tile, r.cols, r.pad);
            if bar > 2.0 && !he { println!("{about}") }
            let r = if he { r.mirror() } else { r };
            // Nothing may stand on another thing or outside.
            let mut all = vec![r.wall, r.view];
            for x in r.pads { all.push([x, TOP, r.pad, r.h - TOP - PAD]) }
            for (i, a) in all.iter().enumerate() {
                assert!(a[0] >= PAD - 0.1 && a[1] >= TOP - 0.1 && a[0] + a[2] <= r.w - PAD + 0.1 && a[1] + a[3] <= r.h - PAD + 0.1, "{about}: {a:?} outside of {r:?}");
                for b in &all[i + 1..] { assert!(a[0] + a[2] <= b[0] + 0.1 || b[0] + b[2] <= a[0] + 0.1 || a[1] + a[3] <= b[1] + 0.1 || b[1] + b[3] <= a[1] + 0.1, "{about}: {a:?} on {b:?}") }
            }
            assert!((r.w * r.s - w).abs() < 1.0 && (r.h * r.s - h + bar).abs() < 1.0, "{about}");
            assert!((r.cols as f32 * (r.tile.0 + BIT) - BIT - r.wall[2]).abs() < 0.2, "{about}");
            for i in [0, N - 1] { let (x, _) = r.place(he, i, 0.0); assert!(x >= r.wall[0] - 0.1 && x + r.tile.0 <= r.wall[0] + r.wall[2] + 0.1, "{about}") }
            assert!(r.limit(N) == 0.0 && r.view[2] >= 640.0 && r.pad >= 267.9, "{about}");
            // Never much smaller than the user likes things, on screens of a usual size.
            if h / dpi >= 700.0 && w / dpi >= 1240.0 { assert!(r.s >= dpi * 0.79, "{about}") }
        } } }
    }
    #[test]
    fn more_of_them_than_there_is_room_for_can_be_moved() {
        let (r, few) = (room((1920.0, 1032.0), 1.0, 0.5625, 90), room((1920.0, 1032.0), 1.0, 0.5625, SEEN));
        assert!(r.tile == few.tile && r.view == few.view && r.tile.0 >= 110.0 && r.limit(90) > 0.0, "{r:?}");
        // The last one can be reached, and nothing beyond it.
        assert!((r.place(false, 89, r.limit(90)).1 + r.tile.1 - r.wall[1] - r.wall[3]).abs() < 0.2 || r.limit(90) == 0.0, "{r:?}");
    }
    #[test]
    fn things_get_the_most_room() {
        assert_eq!(share(288.0, 644.0, 27, 6.0).0, 3);
        let (c, w, h) = share(900.0, 320.0, 27, 6.0);
        assert!(w > 85.0 && h > 60.0, "{c} {w} {h}");
    }
}
