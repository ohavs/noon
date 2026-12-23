//! Dates in words, in Hebrew and English, and the Hebrew calendar.
const DAYS: [(&str, &str); 7] = [("יום ראשון", "Sunday"), ("יום שני", "Monday"), ("יום שלישי", "Tuesday"), ("יום רביעי", "Wednesday"), ("יום חמישי", "Thursday"), ("יום שישי", "Friday"), ("שבת", "Saturday")];
const LETTERS: [&str; 7] = ["א׳", "ב׳", "ג׳", "ד׳", "ה׳", "ו׳", "ש׳"];
const MONTHS: [(&str, &str); 12] = [("ינואר", "January"), ("פברואר", "February"), ("מרץ", "March"), ("אפריל", "April"), ("מאי", "May"), ("יוני", "June"), ("יולי", "July"), ("אוגוסט", "August"), ("ספטמבר", "September"), ("אוקטובר", "October"), ("נובמבר", "November"), ("דצמבר", "December")];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Date { pub y: i32, pub m: u32, pub d: u32 }
impl Date {
    /// Days since 1 January 1970.
    fn days(self) -> i64 {
        let y = self.y as i64 - (self.m <= 2) as i64;
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * ((self.m as i64 + 9) % 12) + 2) / 5 + self.d as i64 - 1;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
    }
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
    /// Prints a long run of days, compared from outside with the calendar tables browsers use (tools/dates.sh).
    #[test]
    #[ignore]
    fn print_all() { for y in 1950..2101 { for m in 1..=12 { for d in 1..=28 { let t = Date { y, m, d }; let h = t.to_hebrew(); println!("@{y}-{m}-{d} {} {} {} {}", t.weekday(), h.0, h.1, h.2) } } } }
}
