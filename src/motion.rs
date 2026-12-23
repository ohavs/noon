//! Motion: the same springs the approved prototype uses.

/// A real, interruptible spring. `response` is in seconds; damping 1 means no overshoot.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub v: f32,
    pub t: f32,
    pub d: f32,
    k: f32,
    c: f32,
}

impl Spring {
    pub fn new(v: f32) -> Self {
        let mut s = Self { v, t: v, d: 0.0, k: 0.0, c: 0.0 };
        s.tune(0.38, 0.8);
        s
    }
    pub fn tune(&mut self, response: f32, damping: f32) {
        let w = std::f32::consts::TAU / response;
        self.k = w * w;
        self.c = 2.0 * damping * w;
    }
    pub fn to(&mut self, t: f32) {
        self.t = t;
    }
    /// Fixed small steps, so motion is the same at 60, 144 and 240 Hz.
    pub fn step(&mut self, mut dt: f32) {
        const H: f32 = 1.0 / 480.0;
        while dt > 0.0 {
            let h = dt.min(H);
            self.d += ((self.t - self.v) * self.k - self.d * self.c) * h;
            self.v += self.d * h;
            dt -= H;
        }
    }
    pub fn rest(&self, eps: f32) -> bool {
        (self.t - self.v).abs() < eps && self.d.abs() < eps * 20.0
    }
    pub fn snap(&mut self) {
        self.v = self.t;
        self.d = 0.0;
    }
}

/// Spring-shaped easing over 0..1 for content that only plays once.
#[derive(Clone, Copy, Debug)]
pub struct Ease(pub f32, pub f32);
pub const SOFT: Ease = Ease(0.86, 1.0);
pub const FLY: Ease = Ease(0.8, 1.1);
pub const POP: Ease = Ease(0.6, 1.3);
pub const SNAPPY: Ease = Ease(0.68, 1.15);

impl Ease {
    pub fn at(self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let (z, w) = (self.0, std::f32::consts::TAU * self.1);
        let wd = w * (1.0 - z * z).sqrt();
        1.0 - (-z * w * x).exp() * ((wd * x).cos() + z * w / wd * (wd * x).sin())
    }
}

/// Progress of something that began at `start` (seconds), after `delay`, over `dur`.
pub fn progress(now: f64, start: f64, delay: f64, dur: f64) -> f32 {
    ((now - start - delay) / dur).clamp(0.0, 1.0) as f32
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(hz: f32) -> (f32, f32) {
        let mut s = Spring::new(236.0);
        s.tune(0.40, 0.80);
        s.to(640.0);
        let (mut peak, mut at) = (0.0f32, 0.0);
        for i in 1..(hz as usize) {
            s.step(1.0 / hz);
            if s.v > peak {
                (peak, at) = (s.v, i as f32 / hz);
            }
        }
        (peak, at)
    }
    #[test]
    fn opening_overshoots_a_little_and_early() {
        let (peak, at) = run(240.0);
        let over = (peak - 640.0) / (640.0 - 236.0);
        assert!((0.010..0.022).contains(&over), "overshoot {over}");
        assert!((0.28..0.38).contains(&at), "peak at {at}");
    }
    #[test]
    fn same_motion_at_any_refresh_rate() {
        // Exact answer for an underdamped spring after 0.1 s: response .38, damping .8.
        let (w, z) = (std::f32::consts::TAU / 0.38, 0.8f32);
        let wd = w * (1.0 - z * z).sqrt();
        let exact = 100.0 * (1.0 - (-z * w * 0.1).exp() * ((wd * 0.1).cos() + z * w / wd * (wd * 0.1).sin()));
        for hz in [60.0f32, 120.0, 240.0] {
            let mut a = Spring::new(0.0);
            a.to(100.0);
            for _ in 0..(hz * 0.1).round() as usize {
                a.step(1.0 / hz);
            }
            assert!((a.v - exact).abs() < 1.5, "{hz} Hz -> {} instead of {exact}", a.v);
        }
    }
    #[test]
    fn turning_back_keeps_speed() {
        let mut s = Spring::new(0.0);
        s.to(100.0);
        s.step(0.12);
        let (v, d) = (s.v, s.d);
        s.to(0.0);
        s.step(1.0 / 240.0);
        assert!(d > 0.0 && s.v > v, "keeps going a moment before it turns");
        s.step(2.0);
        assert!(s.rest(0.01));
    }
    #[test]
    fn easing_starts_and_ends_exactly() {
        for e in [SOFT, FLY, POP, SNAPPY] {
            assert_eq!((e.at(0.0), e.at(1.0)), (0.0, 1.0));
            assert!((e.at(0.98) - 1.0).abs() < 0.03);
        }
    }
}
