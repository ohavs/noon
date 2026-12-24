//! Notes: a few words of the user, each on a paper of its own colour.
use crate::field::leans;
/// The colours a paper can have.
pub const INKS: usize = 4;
/// So many notes at most, so that all of them stay small.
pub const MANY: usize = 60;
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Note { pub text: String, pub ink: u8 }
impl Note {
    pub fn empty(&self) -> bool { self.text.trim().is_empty() }
    /// Its name, which is the first line with something on it, and the line after that.
    pub fn head(&self) -> (&str, &str) { let mut l = self.text.lines().map(str::trim).filter(|l| !l.is_empty()); (l.next().unwrap_or(""), l.next().unwrap_or("")) }
    pub fn rtl(&self) -> Option<bool> { leans(&self.text) }
}
/// All of them, the newest first, and which one lies open.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Notes { pub all: Vec<Note>, pub at: usize }
impl Notes {
    /// One line says which colour the paper has, those after it begin with a bar.
    pub fn read(s: &str) -> Self {
        let mut n = Self::default();
        for l in s.lines() {
            if let Some(t) = l.strip_prefix('|') { if let Some(o) = n.all.last_mut() { if !o.text.is_empty() || o.ink & 0x80 != 0 { o.text.push('\n') } o.ink |= 0x80; o.text.push_str(t) } }
            else if let Some(i) = l.strip_prefix("note ") && n.all.len() < MANY { n.all.push(Note { text: String::new(), ink: i.trim().parse::<u8>().unwrap_or(0) % INKS as u8 }) }
            else if let Some(i) = l.strip_prefix("open ") { n.at = i.trim().parse().unwrap_or(0) }
        }
        for o in &mut n.all { o.ink &= 0x7f }
        n.tidy();
        n
    }
    pub fn write(&self) -> String {
        let mut s = String::new();
        for n in self.all.iter().filter(|n| !n.empty()) { s += &format!("note {}\n", n.ink); for l in n.text.split('\n') { s.push('|'); s += l; s.push('\n') } }
        if !s.is_empty() { s += &format!("open {}\n", self.all.iter().take(self.at).filter(|n| !n.empty()).count()) }
        s
    }
    /// Papers with nothing on them go away, but not the open one if it stays open.
    fn tidy(&mut self) { let before = self.all.iter().take(self.at).filter(|n| !n.empty()).count(); self.all.retain(|n| !n.empty()); self.at = before.min(self.all.len().saturating_sub(1)) }
    pub fn now(&self) -> Option<&Note> { self.all.get(self.at) }
    /// A clean paper on top, in the colour that comes next. One that is open already is enough. False when there is no more room.
    pub fn add(&mut self) -> bool {
        if self.now().is_some_and(Note::empty) { return true }
        self.tidy();
        if self.all.len() >= MANY { return false }
        let ink = self.all.first().map_or(0, |n| (n.ink + 1) % INKS as u8);
        self.all.insert(0, Note { text: String::new(), ink });
        self.at = 0;
        true
    }
    /// Opens another one.
    pub fn turn(&mut self, to: usize) { if to >= self.all.len() || to == self.at { return } let gone = self.all[self.at].empty(); if gone { self.all.remove(self.at); } self.at = to - (gone && to > self.at) as usize }
    /// Takes the open one away. The one that comes in its place lies open.
    pub fn bin(&mut self) -> Option<(usize, Note)> { if self.at >= self.all.len() { return None } let at = self.at; let n = self.all.remove(at); self.at = at.min(self.all.len().saturating_sub(1)); Some((at, n)) }
    /// And brings it back.
    pub fn back(&mut self, (at, n): (usize, Note)) { let at = at.min(self.all.len()); self.all.insert(at, n); self.at = at }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn n(t: &str, ink: u8) -> Note { Note { text: t.into(), ink } }
    #[test]
    fn kept_as_they_are() {
        let all = Notes { all: vec![n("קניות\nחלב\n\n|bar| note 3\n", 0), n("\n\n  second\nopen 7", 3), n("one", 2)], at: 2 };
        assert_eq!(Notes::read(&all.write()), all);
        assert_eq!((all.all[1].head(), all.all[2].head()), (("second", "open 7"), ("one", "")));
        assert_eq!((Notes::read(""), Notes::default().write()), (Notes::default(), String::new()));
        assert_eq!(Notes::read("|x\nnote 9\n|\n|a\nopen 40"), Notes { all: vec![n("\na", 1)], at: 0 });
        // Papers with nothing on them are not kept, and the open one stays the open one.
        assert_eq!(Notes::read(&Notes { all: vec![n(" \n", 1), n("a", 1), n("b", 1)], at: 2 }.write()), Notes { all: vec![n("a", 1), n("b", 1)], at: 1 });
    }
    #[test]
    fn papers() {
        let mut a = Notes::default();
        assert!(a.add() && a.add());
        assert_eq!((a.all.len(), a.all[0].ink), (1, 0));
        a.all[0].text = "a".into();
        a.add();
        assert_eq!((a.all.len(), a.at, a.all[0].ink), (2, 0, 1));
        // Whoever leaves a clean paper leaves nothing behind.
        a.turn(1);
        assert_eq!((a.all.len(), a.at, a.now().unwrap().text.as_str()), (1, 0, "a"));
        a.add(); a.all[0].text = "b".into(); a.add(); a.all[0].text = "c".into(); a.turn(1);
        let gone = a.bin().unwrap();
        assert_eq!((gone.0, gone.1.text.as_str(), a.now().unwrap().text.as_str()), (1, "b", "a"));
        a.back(gone);
        assert_eq!((a.at, a.now().unwrap().text.as_str(), a.all.len()), (1, "b", 3));
        a.at = 2; a.bin(); assert_eq!(a.at, 1); a.bin(); a.bin();
        assert_eq!((a.bin(), a.now(), a.at), (None, None, 0));
        for i in 0..MANY { a.add(); a.all[0].text = i.to_string() }
        assert!(!a.add() && a.all.len() == MANY);
    }
}
