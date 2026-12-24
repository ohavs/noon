//! What somebody writes in: the words, where the writing goes on, and what is chosen of them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Field {
    pub text: String,
    /// Counted in letters from the start: where the writing goes on, and where the choosing began.
    pub at: usize, pub from: usize,
    /// Several lines, not one.
    pub lines: bool,
}
/// What a key does here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Back, Delete, Word, Before, After, Home, End, Leap(bool) }
impl Field {
    pub const MOST: usize = 160;
    /// The longest text of several lines.
    pub const LONG: usize = 20_000;
    pub fn paper(text: String) -> Self { Self { text, lines: true, ..Default::default() } }
    fn byte(&self, at: usize) -> usize { self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0) }
    pub fn len(&self) -> usize { self.text.chars().count() }
    pub fn is_empty(&self) -> bool { self.text.is_empty() }
    fn most(&self) -> usize { if self.lines { Self::LONG } else { Self::MOST } }
    fn cut(&mut self, a: usize, b: usize) { let (x, y) = (self.byte(a), self.byte(b)); self.text.replace_range(x..y, ""); (self.at, self.from) = (a, a) }
    /// What is chosen, in letters.
    pub fn span(&self) -> (usize, usize) { (self.at.min(self.from), self.at.max(self.from)) }
    pub fn chosen(&self) -> &str { let (a, b) = self.span(); &self.text[self.byte(a)..self.byte(b)] }
    /// Takes away what is chosen. Says whether something was.
    pub fn wipe(&mut self) -> bool { let (a, b) = self.span(); if a < b { self.cut(a, b) } a < b }
    pub fn all(&mut self) { (self.from, self.at) = (0, self.len()) }
    /// To a place, choosing what is on the way.
    pub fn to(&mut self, at: usize, hold: bool) { self.at = at.min(self.len()); if !hold { self.from = self.at } }
    /// Chooses the word at a place.
    pub fn word(&mut self, at: usize) {
        let c: Vec<char> = self.text.chars().collect();
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '"' | '\u{5b0}'..='\u{5c7}' | '׳' | '״');
        let (mut a, mut b) = (at.min(c.len()), at.min(c.len()));
        while a > 0 && part(c[a - 1]) { a -= 1 }
        while b < c.len() && part(c[b]) { b += 1 }
        (self.from, self.at) = (a, b);
    }
    /// In one line, lines and tabs become spaces. What cannot be seen is left out.
    pub fn put(&mut self, s: &str) {
        self.wipe();
        let (mut have, lines) = (self.len(), self.lines);
        let mut new = String::new();
        let mut last = ' ';
        for c in s.chars() {
            // What Windows ends lines with is one end of a line here.
            let end = c == '\n' && last == '\r';
            last = c;
            let c = match c { '\r' | '\n' if lines => '\n', '\t' if lines => ' ', c if c.is_whitespace() && !(lines && c == '\u{a0}') => ' ', c => c };
            if end || c.is_control() && c != '\n' || have >= self.most() || c == ' ' && !lines && self.text.is_empty() && new.is_empty() { continue }
            new.push(c);
            have += 1;
        }
        let b = self.byte(self.at);
        self.text.insert_str(b, &new);
        self.at += new.chars().count();
        self.from = self.at;
    }
    pub fn go(&mut self, g: Go) { self.moved(g, false) }
    /// A letter as Windows sends it, in a field of one line. `half` keeps the first part of one that comes in two, and `paste` is what was copied. Whether anything was done with it.
    pub fn typed(&mut self, c: u16, half: &mut u16, paste: impl FnOnce() -> Option<String>) -> bool {
        match c {
            8 => self.go(Go::Back), 127 => self.go(Go::Word),
            22 => if let Some(s) = paste() { self.put(s.lines().next().unwrap_or("")) },
            0xd800..0xdc00 => { *half = c; return false }
            0xdc00..0xe000 => if let Some(Ok(c)) = char::decode_utf16([*half, c]).next() { self.put(c.encode_utf8(&mut [0; 4])) },
            32.. => if let Some(c) = char::from_u32(c as u32) { self.put(c.encode_utf8(&mut [0; 4])) },
            _ => return false,
        }
        true
    }
    /// The same, but it chooses what is on the way when `hold`.
    pub fn moved(&mut self, g: Go, hold: bool) {
        let (a, b) = self.span();
        let line = |s: &Self, down: bool| { let c = s.text.chars(); if !s.lines { return if down { s.len() } else { 0 } } if down { s.at + c.skip(s.at).take_while(|c| *c != '\n').count() } else { let t: Vec<char> = c.take(s.at).collect(); t.iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1) } };
        match g {
            Go::Back | Go::Delete | Go::Word if a < b => { self.wipe(); }
            Go::Back => if self.at > 0 { self.cut(self.at - 1, self.at) },
            Go::Delete => if self.at < self.len() { self.cut(self.at, self.at + 1) },
            Go::Word => { let to = self.leap(false); self.cut(to, self.at) }
            // What was chosen is let go, at the end of it one goes to.
            Go::Before if a < b && !hold => self.to(a, false),
            Go::After if a < b && !hold => self.to(b, false),
            Go::Before => self.to(self.at.saturating_sub(1), hold),
            Go::After => self.to(self.at + 1, hold),
            Go::Home => { let l = line(self, false); self.to(l, hold) }
            Go::End => { let l = line(self, true); self.to(l, hold) }
            Go::Leap(on) => { let l = self.leap(on); self.to(l, hold) }
        }
    }
    /// The beginning of the word before, or of the next one.
    fn leap(&self, on: bool) -> usize {
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.at;
        if on { while i < c.len() && !c[i].is_whitespace() { i += 1 } while i < c.len() && c[i].is_whitespace() { i += 1 } }
        else { while i > 0 && c[i - 1].is_whitespace() { i -= 1 } while i > 0 && !c[i - 1].is_whitespace() { i -= 1 } }
        i
    }
    pub fn clear(&mut self) { *self = Self { lines: self.lines, ..Default::default() } }
    /// Where the writing goes on, in the units Windows counts text in.
    pub fn units(&self) -> u32 { self.unit(self.at) }
    pub fn unit(&self, at: usize) -> u32 { self.text[..self.byte(at)].encode_utf16().count() as u32 }
    /// The letter at so many of those units.
    pub fn letter(&self, unit: u32) -> usize { let mut u = 0; self.text.chars().take_while(|c| { u += c.len_utf16() as u32; u <= unit }).count() }
    /// Whether it is written from right to left. None while nothing says so.
    pub fn rtl(&self) -> Option<bool> { leans(&self.text) }
}
/// Which way words go, by the first letter that says so.
pub fn leans(s: &str) -> Option<bool> { s.chars().find(|c| c.is_alphabetic()).map(|c| ('\u{590}'..='\u{8ff}').contains(&c)) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writing() {
        let mut f = Field::default();
        f.put(" מחר\tב-9\u{7} חלב");
        assert_eq!((f.text.as_str(), f.at, f.rtl()), ("מחר ב-9 חלב", 11, Some(true)));
        f.go(Go::Before); f.go(Go::Before); f.go(Go::Before);
        f.put("😀");
        assert_eq!((f.text.as_str(), f.units()), ("מחר ב-9 😀חלב", 10));
        f.go(Go::Back); f.go(Go::Delete); f.go(Go::End); f.go(Go::After); f.go(Go::Word); f.go(Go::Word);
        assert_eq!((f.text.as_str(), f.at), ("מחר ", 4));
        f.go(Go::Home); f.go(Go::Back); f.go(Go::Before); f.go(Go::Word); f.go(Go::End);
        f.put(&"x".repeat(500));
        assert_eq!(f.text.chars().count(), Field::MOST);
        f.clear();
        for g in [Go::Back, Go::Delete, Go::Word, Go::Before, Go::After, Go::Home, Go::End, Go::Leap(true), Go::Leap(false)] { f.go(g); f.moved(g, true) }
        assert_eq!((f.at, f.rtl()), (0, None));
    }
    #[test]
    fn several_lines() {
        let mut f = Field::paper(String::new());
        f.put("קניות\r\nחלב, לחם\n\n  oat milk 😀");
        assert_eq!((f.text.as_str(), f.at), ("קניות\nחלב, לחם\n\n  oat milk 😀", 28));
        f.go(Go::Home);
        assert_eq!(f.at, 16);
        f.go(Go::End); f.moved(Go::Leap(false), true);
        assert_eq!(f.chosen(), "😀");
        f.moved(Go::Leap(false), true);
        assert_eq!((f.chosen(), f.unit(28), f.letter(29), f.letter(28), f.letter(27)), ("milk 😀", 29, 28, 27, 27));
        // A letter takes the place of what is chosen, and so does nothing at all.
        f.put("bar");
        assert_eq!((f.text.ends_with("  oat bar"), f.span()), (true, (25, 25)));
        f.word(7);
        assert_eq!(f.chosen(), "חלב");
        f.go(Go::Before);
        assert_eq!(f.span(), (6, 6));
        f.moved(Go::End, true); f.go(Go::After);
        assert_eq!(f.span(), (14, 14));
        f.all(); f.go(Go::Back);
        assert_eq!((f.text.as_str(), f.at, f.lines), ("", 0, true));
        f.put(&"א".repeat(Field::LONG + 5));
        assert_eq!(f.len(), Field::LONG);
    }
}
