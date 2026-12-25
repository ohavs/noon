//! The presets on the disk. They are read when somebody looks at them or moves to one, and are not in memory after that.
use crate::app;
use noon::preset::Shelf;

const FILE: &str = "presets.txt";
/// `any`: whether there are some at all. `told`: what to say about the last thing that was done, until when, and about which.
pub struct Sets { pub any: bool, open: Option<Shelf>, pub told: Told, pub until: f64, pub about: String, /// They look otherwise than when they were shown last.
    pub fresh: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Told { #[default] Nothing, Copied, Added, Changed, Bad, Newer, NoCode, Full }

fn file() -> std::path::PathBuf { app::folder().join(FILE) }
pub fn read() -> Shelf { std::fs::read_to_string(file()).map_or_else(|_| Shelf::default(), |t| Shelf::read(&t)) }
impl Sets {
    pub fn new() -> Self { Self { any: std::fs::metadata(file()).is_ok_and(|m| m.len() > 0) && !read().all.is_empty(), open: None, told: Told::Nothing, until: 0.0, about: String::new(), fresh: true } }
    pub fn shelf(&mut self) -> &mut Shelf { self.open.get_or_insert_with(read) }
    /// Writes them down after something was changed.
    pub fn keep(&mut self) {
        let s = self.open.get_or_insert_with(read);
        (self.any, self.fresh) = (!s.all.is_empty(), true);
        app::keep(FILE, &s.text());
    }
    pub fn rest(&mut self) { (self.open, self.told, self.fresh) = (None, Told::Nothing, true) }
    pub fn say(&mut self, t: Told, about: &str, until: f64) { (self.told, self.about, self.until) = (t, about.into(), until) }
}
