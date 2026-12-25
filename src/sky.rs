//! The weather of one place: what the server told, what it means, and when rain comes.
//! Times are minutes since 1970 on the clock of that place.
use crate::dates::Date;
use crate::json::Json;

#[derive(Clone, PartialEq, Debug)]
pub struct Place { pub name: String, pub area: String, pub lat: f64, pub lon: f64 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hour { pub at: i64, pub t: f32, pub rain: u8, pub code: u8, pub day: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day { pub date: i64, pub hi: f32, pub lo: f32, pub code: u8 }
/// `ahead`: how many minutes the clock of the place is ahead of Greenwich. `at`: when this was so. `quarters`: how much falls in each quarter of an hour from `from` on, in millimetres.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sky { pub ahead: i64, pub at: i64, pub t: f32, pub feels: f32, pub wind: f32, pub code: u8, pub day: bool, pub hours: Vec<Hour>, pub days: Vec<Day>, pub from: i64, pub quarters: Vec<f32> }

/// What it looks like, whatever the exact number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look { Clear, Some, Clouds, Fog, Rain, Snow, Storm }
pub fn look(code: u8) -> Look { match code { 0 | 1 => Look::Clear, 2 => Look::Some, 3 => Look::Clouds, 45 | 48 => Look::Fog, 71..=77 | 85 | 86 => Look::Snow, 95..=99 => Look::Storm, 51..=67 | 80..=82 => Look::Rain, _ => Look::Clouds } }
pub fn icon(code: u8, day: bool) -> &'static str { match (look(code), day) { (Look::Clear, true) => "sun", (Look::Clear, _) => "moon", (Look::Some, true) => "cloud-sun", (Look::Some, _) => "cloud-moon", (Look::Clouds, _) => "cloud", (Look::Fog, _) => "cloud-fog", (Look::Rain, _) => "cloud-rain", (Look::Snow, _) => "cloud-snow", _ => "cloud-lightning" } }
pub fn words(code: u8, day: bool, he: bool) -> &'static str {
    let (a, b) = match code {
        0 | 1 => if day { ("בהיר", "Clear") } else { ("לילה בהיר", "Clear night") }, 2 => ("מעונן חלקית", "Partly cloudy"), 45 | 48 => ("ערפל", "Fog"),
        51..=57 => ("טפטוף", "Drizzle"), 61 | 80 => ("גשם קל", "Light rain"), 63 | 81 | 66 => ("גשם", "Rain"), 65 | 82 | 67 => ("גשם חזק", "Heavy rain"), 71..=77 | 85 | 86 => ("שלג", "Snow"), 95..=99 => ("סופת רעמים", "Thunderstorm"), _ => ("מעונן", "Cloudy"),
    };
    if he { a } else { b }
}

/// Letters that a web address cannot carry as they are.
pub fn escape(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_') { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn ask_place(name: &str, he: bool) -> String { format!("https://geocoding-api.open-meteo.com/v1/search?count=5&language={}&format=json&name={}", if he { "he" } else { "en" }, escape(name)) }
/// Only the place that was chosen is told, to about a kilometre.
pub fn ask_sky(p: &Place) -> String {
    format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,apparent_temperature,is_day,weather_code,wind_speed_10m&hourly=temperature_2m,precipitation_probability,weather_code,is_day&minutely_15=precipitation&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7&forecast_hours=24&forecast_minutely_15=16", p.lat, p.lon)
}
/// 2026-12-23T10:45, or only the day.
fn time(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let d = Date { y: n(0, 4)? as i32, m: n(5, 7)? as u32, d: n(8, 10)? as u32 };
    if !(1..=12).contains(&d.m) || !(1..=31).contains(&d.d) { return None }
    Some(d.days() * 1440 + if s.len() >= 16 { n(11, 13)? * 60 + n(14, 16)? } else { 0 })
}
pub fn places(text: &str) -> Option<Vec<Place>> {
    let j = Json::read(text)?;
    let ok = |s: &Json| s.str().unwrap_or("").replace(['\t', '\n', '\r'], " ").chars().take(60).collect::<String>();
    Some(j.get("results").list().iter().filter_map(|r| { let (name, a, b) = (ok(r.get("name")), ok(r.get("admin1")), ok(r.get("country"))); let area = if a.is_empty() || a == name { b } else if b.is_empty() { a } else { format!("{a}, {b}") }; Some(Place { name, area, lat: r.get("latitude").num()?, lon: r.get("longitude").num()? }) }).filter(|p| !p.name.is_empty() && p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0).collect())
}

impl Place {
    pub fn text(&self) -> String { format!("{}\t{}\t{}\t{}\n", self.name, self.area, self.lat, self.lon) }
    pub fn read(s: &str) -> Option<Self> { let p: Vec<&str> = s.trim_end().split('\t').collect(); let [name, area, lat, lon] = p[..] else { return None }; Some(Self { name: name.into(), area: area.into(), lat: lat.parse().ok()?, lon: lon.parse().ok()? }) }
}
impl Sky {
    pub fn parse(text: &str) -> Option<Self> {
        let j = Json::read(text)?;
        let (c, h, d, q) = (j.get("current"), j.get("hourly"), j.get("daily"), j.get("minutely_15"));
        let f = |v: &Json| v.num().unwrap_or(0.0) as f32;
        let at = |l: &Json, i: usize| l.list().get(i).map_or(0.0, f);
        let times = |v: &Json| v.get("time").list().iter().map(|t| t.str().and_then(time)).collect::<Vec<_>>();
        let s = Self {
            ahead: f(j.get("utc_offset_seconds")) as i64 / 60, at: time(c.get("time").str()?)?, t: c.get("temperature_2m").num()? as f32, feels: f(c.get("apparent_temperature")), wind: f(c.get("wind_speed_10m")), code: f(c.get("weather_code")) as u8, day: f(c.get("is_day")) > 0.5,
            hours: times(h).into_iter().enumerate().filter_map(|(i, t)| Some(Hour { at: t?, t: at(h.get("temperature_2m"), i), rain: at(h.get("precipitation_probability"), i) as u8, code: at(h.get("weather_code"), i) as u8, day: at(h.get("is_day"), i) > 0.5 })).take(48).collect(),
            days: times(d).into_iter().enumerate().filter_map(|(i, t)| Some(Day { date: t?.div_euclid(1440), hi: at(d.get("temperature_2m_max"), i), lo: at(d.get("temperature_2m_min"), i), code: at(d.get("weather_code"), i) as u8 })).take(10).collect(),
            from: times(q).first().copied().flatten().unwrap_or(0), quarters: q.get("precipitation").list().iter().map(f).take(40).collect(),
        };
        (!s.hours.is_empty() && !s.days.is_empty()).then_some(s)
    }
    /// Kept between one look and the next, so that the page is there at once.
    pub fn text(&self) -> String {
        let mut o = format!("now {} {} {} {} {} {} {}\nrain {}", self.ahead, self.at, self.t, self.feels, self.wind, self.code, self.day as u8, self.from);
        for q in &self.quarters { o += &format!(" {q}") }
        for h in &self.hours { o += &format!("\nh {} {} {} {} {}", h.at, h.t, h.rain, h.code, h.day as u8) }
        for d in &self.days { o += &format!("\nd {} {} {} {}", d.date, d.hi, d.lo, d.code) }
        o + "\n"
    }
    pub fn read(text: &str) -> Option<Self> {
        let mut s = Self::default();
        for l in text.lines() {
            let (k, v) = l.split_once(' ')?;
            let n: Vec<f64> = v.split(' ').map(|n| n.parse().unwrap_or(0.0)).collect();
            match (k, &n[..]) {
                ("now", [ahead, at, t, feels, wind, code, day]) => (s.ahead, s.at, s.t, s.feels, s.wind, s.code, s.day) = (*ahead as i64, *at as i64, *t as f32, *feels as f32, *wind as f32, *code as u8, *day > 0.5),
                ("rain", [from, q @ ..]) => (s.from, s.quarters) = (*from as i64, q.iter().map(|q| *q as f32).collect()),
                ("h", [at, t, rain, code, day]) => s.hours.push(Hour { at: *at as i64, t: *t as f32, rain: *rain as u8, code: *code as u8, day: *day > 0.5 }),
                ("d", [date, hi, lo, code]) => s.days.push(Day { date: *date as i64, hi: *hi as f32, lo: *lo as f32, code: *code as u8 }),
                _ => {}
            }
        }
        (s.at > 0 && !s.hours.is_empty() && !s.days.is_empty()).then_some(s)
    }
    /// The hours from now on, the first of them being this one.
    pub fn from_now(&self, now: i64) -> impl Iterator<Item = &Hour> { self.hours.iter().filter(move |h| h.at + 60 > now) }
    pub fn week(&self, now: i64) -> impl Iterator<Item = &Day> { let d = now.div_euclid(1440); self.days.iter().filter(move |x| x.date >= d) }
    /// What it is now: told lately, or else as it was foreseen for this hour.
    pub fn present(&self, now: i64) -> (f32, u8, bool) { if now - self.at < 75 { return (self.t, self.code, self.day) } self.from_now(now).next().map_or((self.t, self.code, self.day), |h| (h.t, h.code, h.day)) }
    /// Something falls from it now.
    pub fn falls(&self, now: i64) -> bool { matches!(look(self.present(now).1), Look::Rain | Look::Snow | Look::Storm) }
    pub fn chance(&self, now: i64) -> u8 { self.from_now(now).next().map_or(0, |h| h.rain) }
    /// It is dry now and rain is on its way: from when, and until when.
    pub fn rain(&self, now: i64) -> Option<(i64, i64)> {
        const WET: f32 = 0.1;
        let i = (now - self.from).div_euclid(15);
        let q = |i: i64| usize::try_from(i).ok().and_then(|i| self.quarters.get(i)).copied();
        if q(i)? >= WET { return None }
        let a = (i + 1..i + 6).find(|i| q(*i).is_some_and(|q| q >= WET))?;
        let b = (a..).find(|i| q(*i).is_none_or(|q| q < WET))?;
        Some((self.from + a * 15, self.from + b * 15))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ANSWER: &str = r#"{"latitude":32.8,"utc_offset_seconds":7200,"current_units":{"time":"iso8601"},"current":{"time":"2026-12-23T10:30","interval":900,"temperature_2m":13.4,"apparent_temperature":11.2,"is_day":1,"weather_code":3,"wind_speed_10m":18.7},
      "minutely_15":{"time":["2026-12-23T10:30","2026-12-23T10:45","2026-12-23T11:00","2026-12-23T11:15","2026-12-23T11:30","2026-12-23T11:45"],"precipitation":[0.00,0.0,0.4,1.1,0.2,0.0]},
      "hourly":{"time":["2026-12-23T10:00","2026-12-23T11:00","2026-12-23T12:00"],"temperature_2m":[13.4,14,null],"precipitation_probability":[20,80,100],"weather_code":[3,61,63],"is_day":[1,1,1]},
      "daily":{"time":["2026-12-23","2026-12-24"],"weather_code":[61,0],"temperature_2m_max":[15.2,17],"temperature_2m_min":[8.1,-1.5]}}"#;
    fn at(h: i64, m: i64) -> i64 { Date { y: 2026, m: 12, d: 23 }.days() * 1440 + h * 60 + m }
    #[test]
    fn an_answer_is_read_and_kept() {
        let s = Sky::parse(ANSWER).unwrap();
        assert_eq!((s.ahead, s.at, s.t, s.code, s.day, s.hours.len(), s.days[1].lo), (120, at(10, 30), 13.4, 3, true, 3, -1.5));
        assert_eq!(Sky::read(&s.text()), Some(s.clone()));
        assert_eq!((s.from_now(at(11, 20)).count(), s.week(at(30, 0)).count(), s.present(at(12, 5)).1, s.present(at(10, 50)).1, s.chance(at(11, 5))), (2, 1, 63, 3, 80));
        for bad in ["", "{}", "[]", r#"{"error":true}"#, r#"{"current":{"time":"x"}}"#] { assert_eq!(Sky::parse(bad), None) }
        assert_eq!(Sky::read("now 1 2\n"), None);
    }
    #[test]
    fn rain_is_told_before_it_comes() {
        let s = Sky::parse(ANSWER).unwrap();
        assert_eq!(s.rain(at(10, 38)), Some((at(11, 0), at(11, 45))));
        assert_eq!((s.rain(at(11, 5)), s.rain(at(11, 50)), s.rain(at(15, 0)), s.rain(at(9, 0))), (None, None, None, None), "in it, after it, and when nothing is known");
        assert_eq!(s.rain(at(10, 38) - 15), None);
    }
    #[test]
    fn places_by_name() {
        let p = places(r#"{"results":[{"id":1,"name":"חיפה","latitude":32.81841,"longitude":34.9885,"country":"ישראל","admin1":"מחוז חיפה"},{"name":"X","latitude":1}]}"#).unwrap();
        assert_eq!(p, [Place { name: "חיפה".into(), area: "מחוז חיפה, ישראל".into(), lat: 32.81841, lon: 34.9885 }]);
        assert_eq!(Place::read(&p[0].text()), Some(p[0].clone()));
        assert!(places(r#"{"generationtime_ms":0.5}"#).unwrap().is_empty() && places("<html>").is_none());
        assert!(ask_sky(&p[0]).contains("latitude=32.82&longitude=34.99&") && ask_place("תל אביב", true).ends_with("name=%D7%AA%D7%9C%20%D7%90%D7%91%D7%99%D7%91"));
    }
    #[test]
    fn every_code_has_a_picture_and_words() { for c in 0..=255u8 { for d in [true, false] { assert!(!icon(c, d).is_empty() && !words(c, d, true).is_empty() && !words(c, d, false).is_empty()) } } assert_eq!((look(61), look(95), look(75), look(200)), (Look::Rain, Look::Storm, Look::Snow, Look::Clouds)) }
}
