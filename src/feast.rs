//! Days of rest and feasts, as they are kept in Israel: when they come in, when they go out, and which one is next.
//! Everything is counted here from the sun and the calendar; nobody is asked.
use crate::dates::Date;

/// From sunset until three small stars are out, in degrees of the sun below the horizon, and at sunset itself.
const STARS: f64 = -8.5;
const SET: f64 = -0.833;
/// Where candles are lit earlier than eighteen minutes before sunset: Jerusalem, Petah Tikva, Haifa, Zikhron Ya'akov.
const EARLY: [(f64, f64, i64); 4] = [(31.769, 35.2163, 40), (32.0871, 34.8875, 40), (32.8184, 34.9885, 30), (32.571, 34.9529, 30)];

/// Some days of rest in a row: a Saturday, a feast, or both beside each other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rest { pub first: i64, pub last: i64, pub from: i64, pub to: i64 }
impl Rest {
    /// The name of the feast in it, or nothing for an ordinary Saturday.
    pub fn feast(&self, he: bool) -> Option<&'static str> { (self.first..=self.last).map(Date::of).find(|d| d.solemn()).and_then(|d| d.holiday(he)) }
}

/// Where the sun is at a minute in Greenwich: how far it is north, in radians, and how many minutes it is ahead of an even clock.
fn place(at: f64) -> (f64, f64) {
    let t = (at / 1440.0 - 10957.5) / 36525.0; // centuries since noon of 1 January 2000
    let (mean, m) = ((280.46646 + t * (36000.76983 + t * 0.0003032)).rem_euclid(360.0).to_radians(), (357.52911 + t * (35999.05029 - t * 0.0001537)).to_radians());
    let round = 0.016708634 - t * (0.000042037 + t * 0.0000001267);
    let more = (1.914602 - t * 0.004817) * m.sin() + (0.019993 - t * 0.000101) * (2.0 * m).sin() + 0.000289 * (3.0 * m).sin();
    let moon = (125.04 - 1934.136 * t).to_radians();
    let long = mean + (more - 0.00569 - 0.00478 * moon.sin()).to_radians();
    let lean = (23.43929 - 0.013004 * t + 0.00256 * moon.cos()).to_radians();
    let y = (lean / 2.0).tan().powi(2);
    let ahead = y * (2.0 * mean).sin() - 2.0 * round * m.sin() + 4.0 * round * y * m.sin() * (2.0 * mean).cos() - 0.5 * y * y * (4.0 * mean).sin() - 1.25 * round * round * (2.0 * m).sin();
    ((lean.sin() * long.sin()).asin(), 4.0 * ahead.to_degrees())
}
/// When the sun stands so many degrees over the horizon in the evening of that day (`side` 1) or in its morning (-1), in minutes since 1970 in Greenwich. Not every place has such a moment every day.
fn stands(day: i64, (lat, lon): (f64, f64), degrees: f64, side: f64) -> Option<f64> {
    let (noon, lat) = (day as f64 * 1440.0 + 720.0 - 4.0 * lon, lat.to_radians());
    let mut at = noon + side * 360.0;
    // The sun moves on while one counts.
    for _ in 0..3 {
        let (north, ahead) = place(at);
        let c = (degrees.to_radians().sin() - lat.sin() * north.sin()) / (lat.cos() * north.cos());
        if c.abs() > 1.0 { return None }
        at = noon - ahead + side * 4.0 * c.acos().to_degrees();
    }
    Some(at)
}
fn sun(day: i64, at: (f64, f64), degrees: f64) -> Option<f64> { stands(day, at, degrees, 1.0) }
/// How light it is there, for a picture that goes through the day: 0 at night, 1 when the sun rises or sets, 2 by day. `now` in minutes since 1970 in Greenwich.
pub fn light(now: f64, at: (f64, f64)) -> f32 {
    let day = ((now + 4.0 * at.1) / 1440.0).floor() as i64;
    let (Some(up), Some(down)) = (stands(day, at, SET, -1.0), stands(day, at, SET, 1.0)) else {
        // Far in the north or the south: a day or a night that lasts for weeks.
        return if place(now).0 * at.0 > 0.0 { 2.0 } else { 0.0 };
    };
    let along = |s: [(f64, f64); 4], x: f64| { let i = (0..3).find(|i| x < s[i + 1].0).unwrap_or(2); let ((a, u), (b, v)) = (s[i], s[i + 1]); u + (v - u) * ((x - a) / (b - a)).clamp(0.0, 1.0) };
    let morning = along([(-84.0, 0.0), (6.0, 1.0), (54.0, 1.0), (156.0, 2.0)], now - up);
    let evening = along([(-84.0, 0.0), (-12.0, 1.0), (24.0, 1.0), (132.0, 2.0)], down - now);
    morning.min(evening) as f32
}
/// How many minutes before sunset candles are lit there.
pub fn early(at: (f64, f64)) -> i64 { EARLY.iter().find(|e| (e.0 - at.0).abs() < 0.04 && (e.1 - at.1).abs() < 0.04).map_or(18, |e| e.2) }

/// The days of rest that `day` lies in, or the next ones. `offset`: how far the clock of the user is ahead of Greenwich at a minute counted there.
pub fn rest(day: i64, at: (f64, f64), offset: &dyn Fn(i64) -> i64) -> Option<Rest> {
    let free = |d: i64| { let d = Date::of(d); d.weekday() == 6 || d.solemn() };
    let mut first = (day..day + 8).find(|d| free(*d))?;
    while free(first - 1) { first -= 1 }
    let mut last = first;
    while free(last + 1) { last += 1 }
    let mine = |m: i64| m + offset(m);
    Some(Rest { first, last, from: mine(sun(first - 1, at, SET)?.floor() as i64 - early(at)), to: mine(sun(last, at, STARS)?.ceil() as i64) })
}
/// The first feast or fast from that day on, and how many days are left until then.
pub fn next(day: i64, he: bool) -> Option<(i64, &'static str)> { (0..400).find_map(|n| Some((n, Date::of(day + n).holiday(he)?))) }
/// Which candle is lit in the evening of a day, from the evening before the first day on.
pub fn candle(day: i64) -> Option<u32> {
    let feast = |d: i64| Date::of(d).holiday(false) == Some("Hanukkah");
    if !feast(day + 1) { return None }
    Some((0..8).take_while(|n| feast(day - n)).count() as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    const JERUSALEM: (f64, f64) = (31.76904, 35.21633);
    fn day(y: i32, m: u32, d: u32) -> i64 { Date { y, m, d }.days() }
    fn clock(m: i64) -> (i64, i64, i64) { (m.div_euclid(1440), m.rem_euclid(1440) / 60, m.rem_euclid(60)) }
    #[test]
    fn light_follows_the_sun() {
        let d = day(2026, 12, 24);
        // Two hours ahead of Greenwich: in Jerusalem the sun rises at 6:35 and sets at 16:41.
        let at = |h: f64| light(d as f64 * 1440.0 + (h - 2.0) * 60.0, JERUSALEM);
        assert_eq!([at(0.5), at(3.0), at(12.0), at(19.0), at(23.9)], [0.0, 0.0, 2.0, 0.0, 0.0]);
        assert!((at(7.0) - 1.0).abs() < 0.01 && (at(16.6) - 1.0).abs() < 0.01, "{} {}", at(7.0), at(16.6));
        assert!(at(5.8) > 0.2 && at(5.8) < 0.8 && at(8.4) > 1.2 && at(8.4) < 1.9 && at(17.4) > 0.2 && at(17.4) < 0.8);
        // Never a jump, also over midnight and where days are very short or very long.
        for (lat, d) in [(31.8, 172), (31.8, 355), (64.1, 355), (64.1, 172), (-35.0, 10), (69.6, 172), (69.6, 355)] {
            let v: Vec<f32> = (0..2880).map(|m| light(((d + 20450) * 1440 + m) as f64, (lat, 20.0))).collect();
            assert!(v.windows(2).all(|w| (w[0] - w[1]).abs() < 0.03), "{lat} {d}");
        }
        assert_eq!((light(d as f64 * 1440.0, (78.0, 15.0)), light((d - 180) as f64 * 1440.0, (78.0, 15.0))), (0.0, 2.0));
    }
    #[test]
    fn a_saturday_and_feasts_beside_it_are_one_rest() {
        let r = |d| { let r = rest(d, JERUSALEM, &|_| 120).unwrap(); (r.first, r.last, r.feast(true)) };
        let sat = day(2026, 12, 26);
        assert_eq!(r(day(2026, 12, 24)), (sat, sat, None));
        assert_eq!(r(sat), (sat, sat, None), "while it lasts");
        assert_eq!(r(sat + 1).0, sat + 7);
        // New Year 2026 is on Saturday and Sunday; the feast of weeks of 2026 on a Friday, before Saturday.
        assert_eq!(r(day(2026, 9, 10)), (day(2026, 9, 12), day(2026, 9, 13), Some("ראש השנה")));
        assert_eq!(r(day(2026, 5, 20)), (day(2026, 5, 22), day(2026, 5, 23), Some("שבועות")));
        // In the middle of the week.
        assert_eq!(r(day(2026, 9, 20)), (day(2026, 9, 21), day(2026, 9, 21), Some("יום כיפור")));
    }
    #[test]
    fn it_comes_in_before_sunset_and_goes_out_with_the_stars() {
        let r = rest(day(2026, 12, 24), JERUSALEM, &|_| 120).unwrap();
        // The sun sets there at 16:40 on that Friday, a minute more or less.
        let (d, h, m) = clock(r.from);
        assert!(d == day(2026, 12, 25) && h * 60 + m >= 15 * 60 + 59 && h * 60 + m <= 16 * 60 + 1, "{h}:{m}");
        let (d, h, m) = clock(r.to);
        assert!(d == day(2026, 12, 26) && h == 17 && (18..=24).contains(&m), "{h}:{m}");
        assert_eq!((early((32.08088, 34.78057)), early(JERUSALEM), early((32.81841, 34.9885))), (18, 40, 30));
        // In summer the clock is an hour ahead, and the change counts for the moment itself.
        let s = rest(day(2026, 6, 25), JERUSALEM, &|m| if m > 0 { 180 } else { 0 }).unwrap();
        assert!((19 * 60 + 5..=19 * 60 + 12).contains(&s.from.rem_euclid(1440)), "{:?}", clock(s.from));
        assert!(rest(day(2026, 6, 25), (69.65, 18.96), &|_| 0).is_none(), "where the sun does not set");
    }
    #[test]
    fn what_comes_next() {
        assert_eq!(next(day(2026, 12, 24), true), Some((30, "ט״ו בשבט")));
        assert_eq!(next(day(2027, 3, 23), false), Some((0, "Purim")));
        // The first evening of 2026 is the fourth of December.
        for (d, n) in [(3, None), (4, Some(1)), (5, Some(2)), (11, Some(8)), (12, None)] { assert_eq!(candle(day(2026, 12, d)), n, "{d}") }
    }
    /// Prints sunsets and stars for a few places, compared from outside with a library for them.
    #[test]
    #[ignore]
    fn print_suns() { for (n, at) in [("Jerusalem", JERUSALEM), ("Haifa", (32.81841, 34.9885)), ("Eilat", (29.55805, 34.94821)), ("New York", (40.71427, -74.00597))] { for i in 0..730 { let d = day(2026, 1, 1) + i; println!("@{n} {d} {:.2} {:.2}", sun(d, at, SET).unwrap(), sun(d, at, STARS).unwrap()) } } }
}
