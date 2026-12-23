//! Messages of other programs: what of them to show, codes to copy, and many of them as one. No Windows here.

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Toast { pub id: u32, pub app: String, pub key: String, pub title: String, pub body: String }

/// Words that say that a number beside them is a code to type somewhere.
const HINTS: [&str; 22] = ["קוד", "אימות", "סיסמה חד", "סיסמא חד", "סיסמתך", "code", "otp", "passcode", "one-time", "one time", "verification", "verify", "2fa", "pin", "código", "codigo", "codice", "kode", "kod", "код", "رمز", "验证码"];

/// The code in a message, only when the message speaks of one. Spaces and dashes inside it are left out.
pub fn code(title: &str, body: &str) -> Option<String> {
    let all = format!("{title} \n {body}");
    let low = all.to_lowercase();
    // Where each hint stands, counted in letters. Short ones must be whole words, so that a pinned message is no PIN.
    let letters: Vec<char> = low.chars().collect();
    let mut near: Vec<usize> = vec![];
    for h in HINTS {
        let h: Vec<char> = h.chars().collect();
        for i in 0..letters.len().saturating_sub(h.len() - 1) {
            let whole = |i: Option<usize>| i.and_then(|i| letters.get(i)).is_none_or(|c| !c.is_alphanumeric());
            // Hebrew puts letters before a word: הקוד, וקוד.
            if letters[i..i + h.len()] == h[..] && (h.len() > 4 || h[0] >= '\u{590}' || whole(i.checked_sub(1)) && whole(Some(i + h.len()))) { near.push(i) }
        }
    }
    if near.is_empty() { return None }
    let raw: Vec<char> = all.chars().collect();
    let digit = |i: usize| raw.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut best: Option<(usize, String)> = None;
    let mut i = 0;
    while i < raw.len() {
        if !digit(i) { i += 1; continue }
        let from = i;
        let mut parts = vec![0usize];
        while i < raw.len() {
            if digit(i) { *parts.last_mut().unwrap() += 1; i += 1 } else if matches!(raw[i], ' ' | '-' | '\u{a0}') && digit(i + 1) { parts.push(0); i += 1 } else { break }
        }
        let text: String = raw[from..i].iter().collect();
        let n: usize = parts.iter().sum();
        // 482913, 482 913, 12-34-56. Not a phone number, not 1234 5678 1234.
        let shape = parts.len() == 1 || parts.windows(2).all(|w| w[0] == w[1]) && (2..=4).contains(&parts[0]) && parts.len() <= 3;
        let (before, after) = (from.checked_sub(1).map(|i| raw[i]), raw.get(i).copied());
        let money = |c: Option<char>| matches!(c, Some('₪' | '$' | '€' | '£' | '%'));
        let joined = |a: Option<char>, b: bool| matches!(a, Some('.' | ':' | '/' | ',')) && b;
        // A date, a time, a sum, a part of a longer word or of an address.
        let other = money(before) || money(after) || joined(before, from > 1 && digit(from - 2)) || joined(after, digit(i + 1))
            || before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '=' | '#' | '+' | '*' | '_')) || after.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if (4..=8).contains(&n) && shape && !other {
            let far = near.iter().map(|k| k.abs_diff(from)).min().unwrap_or(usize::MAX);
            if best.as_ref().is_none_or(|b| far < b.0) { best = Some((far, text.chars().filter(char::is_ascii_digit).collect())) }
        }
    }
    best.map(|b| b.1)
}

/// The words of a message as one line of text: no breaks, no invisible marks, not endless.
pub fn tidy(s: &str) -> String {
    let mut out = String::new();
    for w in s.split_whitespace() {
        let w: String = w.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).collect();
        if w.is_empty() { continue }
        if !out.is_empty() { out.push(' ') }
        out.push_str(&w);
        if out.chars().count() > 220 { break }
    }
    out
}

/// What came lately. Those that come while one is still on show join it.
#[derive(Default, Debug)]
pub struct Pile { pub all: Vec<Toast>, seen: Vec<u32>, ready: bool }
impl Pile {
    /// What there was before we began to listen is not news.
    pub fn begin(&mut self, ids: impl IntoIterator<Item = u32>) { self.seen = ids.into_iter().collect(); self.ready = true; }
    /// Which of those that Windows holds now are new. Forgets the ones that are gone.
    pub fn fresh(&mut self, ids: &[u32]) -> Vec<u32> {
        if !self.ready { self.begin(ids.iter().copied()); return vec![] }
        let new: Vec<u32> = ids.iter().copied().filter(|i| !self.seen.contains(i)).collect();
        self.seen.retain(|i| ids.contains(i));
        self.seen.extend(&new);
        new
    }
    /// Takes one in. `joins`: the last one is still on show.
    pub fn add(&mut self, t: Toast, joins: bool) {
        if !joins { self.all.clear() }
        // A program that changes what it said, says it again: it stays one.
        self.all.retain(|o| !(o.key == t.key && o.title == t.title && o.body == t.body));
        self.all.push(t);
        if self.all.len() > 99 { self.all.remove(0); }
    }
    /// Who wrote, each once, the last one first.
    pub fn names(&self) -> String {
        let mut n: Vec<&str> = vec![];
        for t in self.all.iter().rev() { let w = if t.title.is_empty() { &t.app } else { &t.title }; if !n.contains(&w.as_str()) { n.push(w) } }
        n.join(", ")
    }
    /// The program all of them come from, if it is one.
    pub fn one(&self) -> Option<&Toast> { let l = self.all.last()?; self.all.iter().all(|t| t.key == l.key).then_some(l) }
}

/// What was chosen for each program: whose messages stay away from the island, and what stood in Windows before its own window for them was turned off.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Choice { pub off: Vec<String>, pub hushed: Vec<(String, Option<u32>)> }
impl Choice {
    pub fn read(text: &str) -> Self {
        let mut c = Self::default();
        for l in text.lines() {
            match l.split_once(' ') {
                Some(("off", k)) => c.off.push(k.into()),
                Some(("hushed", r)) => if let Some((v, k)) = r.split_once(' ') { c.hushed.push((k.into(), v.parse().ok())) },
                _ => {}
            }
        }
        c
    }
    pub fn text(&self) -> String { self.off.iter().map(|k| format!("off {k}\n")).chain(self.hushed.iter().map(|(k, v)| format!("hushed {} {k}\n", v.map_or("-".into(), |v| v.to_string())))).collect() }
    pub fn turn(&mut self, key: &str) { match self.off.iter().position(|k| k == key) { Some(i) => { self.off.remove(i); } None => self.off.push(key.into()) } }
    pub fn lets(&self, key: &str) -> bool { !self.off.iter().any(|k| k == key) }
}

/// Numbers with a space between them stay in their order, also in a line read from the right.
pub fn joined(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(|c| c.is_ascii_digit());
    (0..c.len()).map(|i| if c[i] == ' ' && i > 0 && digit(i - 1) && digit(i + 1) { '\u{a0}' } else { c[i] }).collect()
}

/// The colour behind a program's sign: always the same one for the same program.
pub fn colour(key: &str) -> u32 {
    let k = key.to_lowercase();
    for (w, c) in [("whatsapp", 0x1f7a4d), ("telegram", 0x2a7fb8), ("discord", 0x5561d6), ("slack", 0x6b2f6e), ("teams", 0x5358b0), ("outlook", 0x1f66b5), ("mail", 0x3b5bdb), ("chrome", 0x3a7d44), ("edge", 0x1b7f8c), ("spotify", 0x1d7d43)] { if k.contains(w) { return c } }
    const C: [u32; 7] = [0x3b5bdb, 0x1f7a4d, 0x9a4a1f, 0x7a3b8f, 0x1b7f8c, 0xa83a4f, 0x5a6472];
    C[(k.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32) % 7) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn is(t: &str, b: &str) -> String { code(t, b).unwrap_or_default() }
    #[test]
    fn finds_the_code_and_only_the_code() {
        assert_eq!(is("הבנק", "קוד הכניסה שלך: 482 913"), "482913");
        assert_eq!(is("Google", "G-551203 is your Google verification code."), "551203");
        assert_eq!(is("", "Your code is 0042. It expires in 10 minutes"), "0042");
        assert_eq!(is("קוד אימות", "771204 תקף עד 14:30 ביום 24.12.2026"), "771204");
        assert_eq!(is("Bank", "Code 88213 for a payment of ₪1,860.00 to 0505550134"), "88213");
        assert_eq!(is("", "הסיסמה החד פעמית: הקוד 12-34-56"), "123456");
    }
    #[test]
    fn a_number_without_a_word_for_it_is_no_code() {
        for (t, b) in [("נועה", "ניפגש ב-1830 ליד 4412"), ("Shop", "Order 48291 was sent"), ("Dana", "I pinned 4821 pictures"), ("", "Call 050-555-0134, the code is with me"), ("", "code: https://a.b/c?x=48291"), ("Work", "the code costs $4500")] { assert_eq!(code(t, b), None, "{t} {b}") }
    }
    #[test]
    fn only_new_ones_are_news() {
        let mut p = Pile::default();
        assert!(p.fresh(&[1, 2, 3]).is_empty(), "those from before");
        assert_eq!(p.fresh(&[2, 3, 4]), [4]);
        assert!(p.fresh(&[2, 3, 4]).is_empty());
        assert_eq!(p.fresh(&[1]), [1], "the numbers may come back after they were gone");
    }
    #[test]
    fn many_become_one() {
        let t = |id, key: &str, title: &str| Toast { id, key: key.into(), app: key.into(), title: title.into(), body: format!("{id}") };
        let mut p = Pile::default();
        p.add(t(1, "a", "נועה"), false);
        p.add(t(2, "a", "עומר"), true);
        p.add(t(3, "a", "נועה"), true);
        assert_eq!((p.all.len(), p.names().as_str()), (3, "נועה, עומר"));
        assert!(p.one().is_some());
        p.add(t(4, "b", "Mail"), true);
        assert!(p.one().is_none());
        p.add(t(5, "b", "Mail"), false);
        assert_eq!(p.all.len(), 1);
        p.add(Toast { id: 6, ..p.all[0].clone() }, true);
        assert_eq!(p.all.len(), 1, "the same words again are the same message");
    }
    #[test]
    fn choices_are_kept() {
        let mut c = Choice::default();
        c.turn("{1AC1}\\Windows Power Shell\\x.exe");
        c.hushed = vec![("Chrome".into(), None), ("a b!App".into(), Some(1))];
        assert_eq!(Choice::read(&c.text()), c);
        assert!(!c.lets("{1AC1}\\Windows Power Shell\\x.exe") && c.lets("Chrome"));
        c.turn("{1AC1}\\Windows Power Shell\\x.exe");
        assert!(c.off.is_empty());
    }
    #[test]
    fn text_becomes_one_clean_line() { assert_eq!(tidy("  שלום\r\n\u{200f}נועה \u{200b} \t!"), "שלום נועה !"); assert!(tidy(&"מילה ".repeat(400)).chars().count() < 260) }
    #[test]
    fn a_code_in_parts_is_read_in_order() {
        assert_eq!(joined("קוד: 482 913 תודה"), "קוד: 482\u{a0}913 תודה");
        assert_eq!(joined(" 1 2 "), " 1\u{a0}2 ");
    }
}
