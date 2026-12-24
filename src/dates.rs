//! Dates in words, in Hebrew and English, and the Hebrew calendar.
const DAYS: [(&str, &str); 7] = [("יום ראשון", "Sunday"), ("יום שני", "Monday"), ("יום שלישי", "Tuesday"), ("יום רביעי", "Wednesday"), ("יום חמישי", "Thursday"), ("יום שישי", "Friday"), ("שבת", "Saturday")];
const LETTERS: [&str; 7] = ["א׳", "ב׳", "ג׳", "ד׳", "ה׳", "ו׳", "ש׳"];
const MONTHS: [(&str, &str); 12] = [("ינואר", "January"), ("פברואר", "February"), ("מרץ", "March"), ("אפריל", "April"), ("מאי", "May"), ("יוני", "June"), ("יולי", "July"), ("אוגוסט", "August"), ("ספטמבר", "September"), ("אוקטובר", "October"), ("נובמבר", "November"), ("דצמבר", "December")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Date { pub y: i32, pub m: u32, pub d: u32 }
impl Date {
    /// Days since 1 January 1970.
    pub fn days(self) -> i64 {
        let y = self.y as i64 - (self.m <= 2) as i64;
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * ((self.m as i64 + 9) % 12) + 2) / 5 + self.d as i64 - 1;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
    }
    pub fn of(days: i64) -> Self {
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Self { y: (yoe + era * 400 + (m <= 2) as i64) as i32, m, d: (doy - (153 * mp + 2) / 5 + 1) as u32 }
    }
    pub fn plus(self, days: i64) -> Self { Self::of(self.days() + days) }
    /// The first of a month, so many months from this one.
    pub fn month(self, by: i32) -> Self { let i = self.y * 12 + self.m as i32 - 1 + by; Self { y: i.div_euclid(12), m: i.rem_euclid(12) as u32 + 1, d: 1 } }
    /// How many days its month has.
    pub fn length(self) -> u32 { (self.month(1).days() - self.month(0).days()) as u32 }
    /// 0 is Sunday.
    pub fn weekday(self) -> usize { (self.days() + 4).rem_euclid(7) as usize }
    pub fn weekday_name(self, he: bool) -> &'static str { let n = DAYS[self.weekday()]; if he { n.0 } else { n.1 } }
    pub fn month_name(self, he: bool) -> &'static str { let n = MONTHS[(self.m as usize).clamp(1, 12) - 1]; if he { n.0 } else { n.1 } }
    /// The short form in the notch header.
    pub fn brief(self, he: bool) -> String { if he { format!("{} {}.{}", LETTERS[self.weekday()], self.d, self.m) } else { format!("{} {} {}", &self.weekday_name(false)[..3], self.d, &self.month_name(false)[..3]) } }
    /// Every way the desktop can write the date.
    pub fn write(self, format: u8, he: bool) -> String {
        let (w, m) = (self.weekday_name(he), self.month_name(he));
        match (format, he) {
            (0, true) => format!("{w}, {} ב{m}", self.d),
            (0, false) => format!("{w}, {m} {}", self.d),
            (1, true) => format!("{}.{}.{}", self.d, self.m, self.y),
            (1, false) => format!("{}/{}/{}", self.m, self.d, self.y),
            (2, _) => w.into(),
            (3, true) => format!("{} ב{m}", self.d),
            (3, false) => format!("{m} {}", self.d),
            _ => format!("{}, {}", DAYS[self.weekday()].0, self.hebrew()),
        }
    }
    /// י״ג בטבת
    pub fn hebrew(self) -> String { let (_, m, d) = self.to_hebrew(); format!("{} ב{}", letters(d), m) }
    /// The feast or day of remembrance, as it is kept in Israel.
    pub fn holiday(self, he: bool) -> Option<&'static str> {
        let (_, m, d) = self.to_hebrew();
        // The weekday some other day of this month falls on.
        let on = |day: i64| (self.weekday() as i64 + day - d as i64).rem_euclid(7);
        let d = d as i64;
        // Fasts are put off when they fall on a Saturday.
        let fast = |day: i64| d == if on(day) == 6 { day + 1 } else { day };
        let n = match m {
            "תשרי" => match d { 1 | 2 => ("ראש השנה", "Rosh Hashanah"), _ if fast(3) => ("צום גדליה", "Fast of Gedaliah"), 10 => ("יום כיפור", "Yom Kippur"), 15 => ("סוכות", "Sukkot"), 16..=21 => ("חול המועד סוכות", "Sukkot"), 22 => ("שמחת תורה", "Simchat Torah"), _ => return None },
            "כסלו" if d >= 25 => ("חנוכה", "Hanukkah"),
            "טבת" if d <= 3 && (0..8).any(|n| { let (_, m, d) = self.plus(-n).to_hebrew(); (m, d) == ("כסלו", 25) }) => ("חנוכה", "Hanukkah"),
            "טבת" if d == 10 => ("עשרה בטבת", "Tenth of Tevet"),
            "שבט" if d == 15 => ("ט״ו בשבט", "Tu BiShvat"),
            "אדר" | "אדר ב׳" => match d { 14 => ("פורים", "Purim"), 15 => ("שושן פורים", "Shushan Purim"), _ if d == if on(13) == 6 { 11 } else { 13 } => ("תענית אסתר", "Fast of Esther"), _ => return None },
            "ניסן" => match d { 15 => ("פסח", "Passover"), 16..=20 => ("חול המועד פסח", "Passover"), 21 => ("שביעי של פסח", "Seventh of Passover"), _ if d == match on(27) { 5 => 26, 0 => 28, _ => 27 } => ("יום השואה", "Holocaust Remembrance Day"), _ => return None },
            "אייר" => { let free = match on(5) { 5 => 4, 6 => 3, 1 => 6, _ => 5 }; if d == free { ("יום העצמאות", "Independence Day") } else if d == free - 1 { ("יום הזיכרון", "Remembrance Day") } else if d == 18 { ("ל״ג בעומר", "Lag BaOmer") } else if d == 28 { ("יום ירושלים", "Jerusalem Day") } else { return None } }
            "סיוון" if d == 6 => ("שבועות", "Shavuot"),
            "תמוז" if fast(17) => ("י״ז בתמוז", "17th of Tammuz"),
            "אב" if fast(9) => ("תשעה באב", "Tisha B'Av"),
            _ => return None,
        };
        Some(if he { n.0 } else { n.1 })
    }
    fn to_hebrew(self) -> (i64, &'static str, u32) {
        let day = self.days() + 719163; // days since 1 January of year 1, counted from 1
        let mut y = self.y as i64 + 3760;
        while new_year(y + 1) <= day { y += 1 }
        let start = new_year(y);
        let len = new_year(y + 1) - start;
        let leap = (7 * y + 1).rem_euclid(19) < 7;
        let (long_heshvan, short_kislev) = (len % 10 == 5, len % 10 == 3);
        let mut left = day - start;
        let mut months: Vec<(&'static str, i64)> = vec![("תשרי", 30), ("חשוון", if long_heshvan { 30 } else { 29 }), ("כסלו", if short_kislev { 29 } else { 30 }), ("טבת", 29), ("שבט", 30)];
        if leap { months.extend([("אדר א׳", 30), ("אדר ב׳", 29)]) } else { months.push(("אדר", 29)) }
        months.extend([("ניסן", 30), ("אייר", 29), ("סיוון", 30), ("תמוז", 29), ("אב", 30), ("אלול", 29)]);
        for (n, l) in months { if left < l { return (y, n, left as u32 + 1) } left -= l }
        (y, "אלול", 29)
    }
}
/// Day number of the first of Tishrei, by the traditional rules.
fn new_year(y: i64) -> i64 {
    let delay = |y: i64| { let m = (235 * y - 234).div_euclid(19); let p = 12084 + 13753 * m; let d = 29 * m + p.div_euclid(25920); if (3 * (d + 1)).rem_euclid(7) < 3 { d + 1 } else { d } };
    let (a, b, c) = (delay(y - 1), delay(y), delay(y + 1));
    -1373428 + b + if c - b == 356 { 2 } else if b - a == 382 { 1 } else { 0 } + 1
}
/// Numbers up to 30 as Hebrew letters.
fn letters(n: u32) -> String {
    let one = |i: u32| ["", "א", "ב", "ג", "ד", "ה", "ו", "ז", "ח", "ט"][i as usize];
    let ten = |i: u32| ["", "י", "כ", "ל"][i as usize];
    match n { 15 => "ט״ו".into(), 16 => "ט״ז".into(), n if n % 10 == 0 => format!("{}׳", ten(n / 10)), n if n < 10 => format!("{}׳", one(n)), n => format!("{}״{}", ten(n / 10 % 4), one(n % 10)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_days() {
        let d = Date { y: 2026, m: 12, d: 23 };
        assert_eq!(d.write(0, true), "יום רביעי, 23 בדצמבר");
        assert_eq!(d.write(4, true), "יום רביעי, י״ג בטבת");
        assert_eq!(d.brief(true), "ד׳ 23.12");
        assert_eq!(Date { y: 2023, m: 9, d: 16 }.hebrew(), "א׳ בתשרי");
        assert_eq!(Date { y: 2024, m: 3, d: 24 }.hebrew(), "י״ד באדר ב׳");
    }
    #[test]
    fn holidays_fall_where_they_do() {
        for (y, m, d, n) in [
            (2026, 9, 12, "ראש השנה"), (2026, 9, 13, "ראש השנה"), (2026, 9, 14, "צום גדליה"), (2026, 9, 21, "יום כיפור"), (2026, 9, 26, "סוכות"), (2026, 10, 3, "שמחת תורה"), (2026, 12, 5, "חנוכה"), (2026, 12, 12, "חנוכה"), (2026, 12, 20, "עשרה בטבת"),
            (2027, 1, 23, "ט״ו בשבט"), (2027, 3, 23, "פורים"), (2027, 3, 22, "תענית אסתר"), (2027, 4, 22, "פסח"), (2027, 4, 28, "שביעי של פסח"), (2027, 5, 4, "יום השואה"), (2027, 5, 11, "יום הזיכרון"), (2027, 5, 12, "יום העצמאות"), (2027, 5, 25, "ל״ג בעומר"), (2027, 6, 11, "שבועות"), (2027, 7, 22, "י״ז בתמוז"), (2027, 8, 12, "תשעה באב"),
            // Moved because of the Sabbath.
            (2024, 5, 14, "יום העצמאות"), (2024, 5, 13, "יום הזיכרון"), (2024, 5, 6, "יום השואה"), (2025, 5, 1, "יום העצמאות"), (2025, 4, 24, "יום השואה"), (2025, 8, 3, "תשעה באב"), (2024, 3, 21, "תענית אסתר"), (2024, 12, 26, "חנוכה"), (2025, 1, 2, "חנוכה"), (2024, 3, 24, "פורים"),
        ] { assert_eq!(Date { y, m, d }.holiday(true), Some(n), "{d}.{m}.{y}") }
        for (y, m, d) in [(2026, 12, 4), (2026, 12, 13), (2026, 12, 23), (2025, 5, 2), (2025, 5, 3), (2024, 5, 12), (2024, 2, 23)] { assert_eq!(Date { y, m, d }.holiday(true), None, "{d}.{m}.{y}") }
    }
    #[test]
    fn there_and_back() {
        for n in (-200_000..200_000).step_by(37) { assert_eq!(Date::of(n).days(), n) }
        let d = Date { y: 2026, m: 12, d: 23 };
        assert_eq!((d.plus(9), d.month(2), d.month(-12).y, Date { y: 2028, m: 2, d: 9 }.length(), d.length()), (Date { y: 2027, m: 1, d: 1 }, Date { y: 2027, m: 2, d: 1 }, 2025, 29, 31));
    }
    /// Prints a long run of days, compared from outside with the calendar tables browsers use (tools/dates.sh).
    #[test]
    #[ignore]
    fn print_all() { for y in 1950..2101 { for m in 1..=12 { for d in 1..=28 { let t = Date { y, m, d }; let h = t.to_hebrew(); println!("@{y}-{m}-{d} {} {} {} {}", t.weekday(), h.0, h.1, h.2) } } } }
}
