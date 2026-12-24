//! A line somebody writes in: the words and where the writing goes on.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Field { pub text: String, /// Counted in letters from the start.
    pub at: usize }
/// What a key does here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Back, Delete, Word, Before, After, Home, End }
impl Field {
    pub const MOST: usize = 160;
    fn byte(&self, at: usize) -> usize { self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0) }
    fn len(&self) -> usize { self.text.chars().count() }
    /// Lines and tabs become spaces, what cannot be seen is left out.
    pub fn put(&mut self, s: &str) {
        for c in s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control()) {
            if self.len() >= Self::MOST || c == ' ' && self.text.is_empty() { continue }
            let b = self.byte(self.at);
            self.text.insert(b, c);
            self.at += 1;
        }
    }
    pub fn go(&mut self, g: Go) {
        let cut = |s: &mut Self, a: usize, b: usize| { let (a, b) = (s.byte(a), s.byte(b)); s.text.replace_range(a..b, "") };
        match g {
            Go::Back => if self.at > 0 { cut(self, self.at - 1, self.at); self.at -= 1 },
            Go::Delete => if self.at < self.len() { cut(self, self.at, self.at + 1) },
            Go::Word => { let mut from = self.at; let c: Vec<char> = self.text.chars().collect(); while from > 0 && c[from - 1] == ' ' { from -= 1 } while from > 0 && c[from - 1] != ' ' { from -= 1 } cut(self, from, self.at); self.at = from }
            Go::Before => self.at = self.at.saturating_sub(1),
            Go::After => self.at = (self.at + 1).min(self.len()),
            Go::Home => self.at = 0,
            Go::End => self.at = self.len(),
        }
    }
    pub fn clear(&mut self) { *self = Self::default() }
    /// Where the writing goes on, in the units Windows counts text in.
    pub fn units(&self) -> u32 { self.text[..self.byte(self.at)].encode_utf16().count() as u32 }
    /// Whether it is written from right to left. None while nothing says so.
    pub fn rtl(&self) -> Option<bool> { self.text.chars().find(|c| c.is_alphabetic()).map(|c| ('\u{590}'..='\u{8ff}').contains(&c)) }
}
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
        for g in [Go::Back, Go::Delete, Go::Word, Go::Before, Go::After, Go::Home, Go::End] { f.go(g) }
        assert_eq!((f.at, f.rtl()), (0, None));
    }
}
