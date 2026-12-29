//! Cups of water and what was spent. The list of expenses is in the memory only while its page is open.
use crate::app::Settings;
use crate::day::{Day, Say, lock, locked, minutes};
use crate::view::Act;
use crate::win::{Ev, Notch};
use noon::field::Go;
use noon::model::{Page, View};
use noon::purse::{Purse, Water, read};
use std::path::PathBuf;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{FOLDERID_Documents, ILCreateFromPathW, ILFree, KF_FLAG_CREATE, SHGetKnownFolderPath, SHOpenFolderAndSelectItems};

const MONEY: &str = "money.bin";
const WATER: &str = "water.txt";

fn purse() -> Purse { locked(MONEY).map_or(Purse::default(), |t| Purse::read(&t)) }
/// Whether anything was written down.
pub fn any() -> bool { crate::app::folder().join(MONEY).exists() }
/// All of it as a file for Excel, in the documents; the folder opens with it chosen.
pub fn table(he: bool) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_CREATE, None).ok()?;
        let dir = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast()));
        let to = crate::drop::free(&PathBuf::from(dir?), if he { "הוצאות Noon.csv" } else { "Noon expenses.csv" });
        std::fs::write(&to, purse().table(he, crate::services::here(crate::services::LIST).chars().next().unwrap_or(','))).ok()?;
        crate::app::guest(|| { let id = ILCreateFromPathW(&windows::core::HSTRING::from(to.as_os_str())); if !id.is_null() { let _ = SHOpenFolderAndSelectItems(id, None, 0); ILFree(Some(id)) } });
        Some(to)
    }
}

#[derive(Default)]
pub struct Tally {
    shown: bool, took: Option<f64>, half: u16, purse: Purse, minute: i64,
    /// Since when somebody is here, or was last told to drink.
    here: i64,
}
impl Tally {
    pub fn begin(&mut self, n: &mut Notch, set: &Settings) {
        let t = &mut n.d.kit.tally;
        t.water = std::fs::read_to_string(crate::app::folder().join(WATER)).map_or(Water::default(), |w| Water::read(&w));
        self.here = minutes();
        t.water.at(self.here);
        self.choose(n, set);
    }
    pub fn choose(&mut self, n: &mut Notch, set: &Settings) {
        let t = &mut n.d.kit.tally;
        (t.has, t.goal) = ((set.water, set.money), set.goal);
        t.level.to(t.part());
        n.size_up();
    }
    /// All the expenses are gone.
    pub fn forget(&mut self, n: &mut Notch) { lock(MONEY, ""); self.purse = Purse::default(); n.d.kit.tally.last = None; self.sums(n) }
    fn sums(&mut self, n: &mut Notch) {
        let (t, now) = (&mut n.d.kit.tally, minutes());
        (t.sums, t.before) = (self.purse.month(now, 0), self.purse.month(now, 1).iter().sum());
        n.again();
    }
    fn write(&mut self, n: &mut Notch) { lock(MONEY, &self.purse.text()); self.sums(n) }
    fn cup(&mut self, n: &mut Notch, more: bool) {
        let t = &mut n.d.kit.tally;
        t.water.drink(more, minutes());
        crate::app::put(&crate::app::folder().join(WATER), t.water.text().as_bytes());
        t.level.tune(0.55, 0.72);
        t.level.to(t.part());
        n.again();
    }
    fn add(&mut self, n: &mut Notch) {
        let t = &mut n.d.kit.tally;
        if !self.purse.add(&t.field.text, minutes()) { t.how_much = !t.field.text.trim().is_empty(); return n.again() }
        t.field.clear();
        t.last = self.purse.all.last().map(|s| (s.text.clone(), s.cents, s.kind));
        self.write(n);
        // Written down: it may go, unless more is written.
        n.m.held = false;
        n.m.leave(n.now() + 3.0);
    }
    pub fn on(&mut self, n: &mut Notch, set: &Settings, day: &mut Day, e: &Ev) {
        let now = n.now();
        match *e {
            Ev::Beat if set.water && minutes() != self.minute => {
                self.minute = minutes();
                let t = &mut n.d.kit.tally;
                if t.water.at(self.minute) { t.level.to(0.0); if self.shown { self.sums(n); } }
                let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
                // Nobody is here: the two hours begin when they are back.
                if unsafe { GetLastInputInfo(&mut i) }.as_bool() && unsafe { GetTickCount() }.wrapping_sub(i.dwTime) > 600_000 { self.here = self.minute }
                if set.drink && n.d.kit.tally.water.thirsty(self.minute, set.goal, self.here) { self.here = self.minute; day.say(Say::Drink) }
            }
            Ev::Tool(a) => match a {
                Act::Cup(more) => self.cup(n, more),
                Act::Drunk => { self.cup(n, true); n.m.inside = false; n.m.close(now); n.again() }
                Act::Spend => { (n.d.kit.tally.typing, n.m.held, self.took) = (true, true, Some(now)); n.focus(false); n.again() }
                Act::Unspend => { self.purse.all.pop(); n.d.kit.tally.last = None; self.write(n) }
                Act::Kind(k) => if let (Some(s), Some(l)) = (self.purse.all.last_mut(), &mut n.d.kit.tally.last) { (s.kind, l.2) = (k, k); self.write(n) },
                _ => {}
            },
            Ev::Blur if n.d.kit.tally.typing && n.m.is_open() && self.took.take().is_some_and(|k| now - k < 0.5) => n.focus(true),
            Ev::Blur if n.d.kit.tally.typing => { (n.d.kit.tally.typing, n.m.held) = (false, false); if !n.m.inside && n.m.is_open() { n.shut() } n.again() }
            Ev::Type(c, _) if n.d.kit.tally.typing => {
                let feel = n.feel();
                if n.d.kit.tally.field.typed(c, &mut self.half, || crate::services::pasted(feel)) { n.m.held = true; self.guess(n) }
            }
            Ev::Key(c, ..) if n.d.kit.tally.typing => {
                let f = &mut n.d.kit.tally.field;
                let rtl = f.rtl().unwrap_or(set.rtl);
                match VIRTUAL_KEY(c) {
                    VK_RETURN => return self.add(n),
                    VK_ESCAPE => if f.text.is_empty() { return n.shut() } else { f.clear() },
                    VK_LEFT => f.go(if rtl { Go::After } else { Go::Before }),
                    VK_RIGHT => f.go(if rtl { Go::Before } else { Go::After }),
                    VK_HOME => f.go(Go::Home), VK_END => f.go(Go::End), VK_DELETE => f.go(Go::Delete),
                    _ => return,
                }
                self.guess(n);
            }
            _ => {}
        }
    }
    fn guess(&mut self, n: &mut Notch) { let t = &mut n.d.kit.tally; t.how_much = false; if let Some((w, _)) = read(&t.field.text) { t.guess = self.purse.guess(&w) } n.again() }
    pub fn run(&mut self, n: &mut Notch, set: &Settings) {
        let shown = n.m.view == View::Page(Page::Tally) && !n.m.hidden;
        if shown == self.shown { return }
        self.shown = shown;
        if shown {
            let t = &mut n.d.kit.tally;
            t.water.at(minutes());
            // The water comes up as the page does.
            (t.level, t.sign) = (noon::motion::Spring::new(0.0), crate::services::here(crate::services::MONEY));
            t.level.tune(0.7, 0.8);
            t.level.to(t.part());
            if set.money { self.purse = purse() }
            self.sums(n);
        } else {
            let t = &mut n.d.kit.tally;
            if std::mem::take(&mut t.typing) { n.m.held = false; n.unfocus(); }
            let t = &mut n.d.kit.tally;
            t.field.clear();
            t.last = None;
            self.purse = Purse::default();
        }
    }
}
