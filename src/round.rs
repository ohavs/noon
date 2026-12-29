//! The user's own list of backgrounds, and what changes them by itself. What comes next is decided in `noon::cycle`; here is what goes with it: the file it is kept in,
//! and the work of putting one into the list, which is done aside so that nothing waits for it.
use crate::app::{folder, keep};
use crate::desk::Pic;
use crate::easel::State;
use crate::{own, picture};
use noon::cycle::Cycle;
use noon::scene::{self, SCENES, Scene};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, TryRecvError};

const FILE: &str = "changes.txt";
/// One for the list; asked for by the editor, or by the settings. Or one of the list that was changed, whose small picture is an old one now.
#[derive(Clone, Copy, PartialEq)]
pub enum For { Editor, Settings, Changed }
/// What came of it: which one it is now, or why there is none.
pub type Came = (For, &'static Scene, std::result::Result<&'static Scene, String>);

#[derive(Default)]
pub struct Round {
    pub cycle: Cycle,
    /// The minute that was looked at last, and whether the background that is on its way was not chosen by the user.
    minute: i64, pub alone: bool,
    /// Whether the settings show the user's list and not all there is.
    pub mine: bool,
    /// One whose next press on the bin takes it away, and one that has just been put into the list; until when.
    pub asks: Option<(&'static str, f64)>, pub new: Option<(&'static str, f64)>,
    line: VecDeque<(For, State, bool)>, work: Option<(For, &'static Scene, Receiver<std::result::Result<&'static Scene, String>>)>,
}
impl Round {
    pub fn read() -> Self { Self { cycle: Cycle::read(&std::fs::read_to_string(folder().join(FILE)).unwrap_or_default()), ..Self::default() } }
    pub fn write(&self) { keep(FILE, &self.cycle.text()) }
    /// From now on: another background was chosen, or another time.
    pub fn anew(&mut self) { self.cycle.since = crate::day::minutes(); self.write() }
    /// Once in every minute: whether another one is due and somebody is there to see it.
    pub fn time(&mut self, every: u16) -> bool {
        let m = crate::day::minutes();
        if std::mem::replace(&mut self.minute, m) == m { return false }
        let was = self.cycle.since;
        let due = self.cycle.due(m, every);
        if was != self.cycle.since { self.write() }
        due && crate::idle::alone().0 < 600.0
    }
    /// When the next one comes, in words.
    pub fn when(&self, every: u16, he: bool) -> String {
        let (at, now) = (self.cycle.at(every), crate::day::minutes());
        let (days, m) = (at.div_euclid(1440) - now.div_euclid(1440), at.rem_euclid(1440));
        let t = format!("\u{200e}{}:{:02}", m / 60, m % 60);
        match (he, days, m) {
            _ if at <= now => if he { "הבא בעוד רגע".into() } else { "Next in a moment".into() },
            (true, 0, _) => format!("הבא ב־{t}"), (_, 0, _) => format!("Next at {t}"),
            (true, 1, 0) => "הבא בחצות".into(), (_, 1, 0) => "Next at midnight".into(),
            (true, 1, _) => format!("הבא מחר ב־{t}"), (_, 1, _) => format!("Next tomorrow at {t}"),
            (true, 2, _) => "הבא בעוד יומיים".into(), (true, d, _) => format!("הבא בעוד {d} ימים"), (_, d, _) => format!("Next in {d} days"),
        }
    }
    /// How many take part.
    pub fn many(&self, only: bool) -> usize { Self::all(only).into_iter().filter(|i| self.cycle.takes(i)).count() }
    /// Everything that can take its turn, by name.
    pub fn all(only: bool) -> Vec<&'static str> {
        let kept = scene::kept().into_iter().map(|s| s.id);
        if only { return kept.collect() }
        // The wallpaper of Windows with the clock in it belongs to Windows' wallpaper.
        let deep = own::followed().map(|f| f.0.id);
        scene::mine().into_iter().chain(SCENES).map(|s| s.id).filter(|i| Some(*i) != deep).chain(kept).collect()
    }
    /// The next one after `now`; `here`: only one that needs nothing from the internet.
    pub fn next(&mut self, now: Pic, only: bool, here: bool) -> Option<&'static str> {
        let all: Vec<_> = Self::all(only).into_iter().filter(|i| !here || scene::scene(i).is_some_and(picture::have)).collect();
        let mut n = unsafe { windows::Win32::System::SystemInformation::GetTickCount() } ^ (self.minute as u32).rotate_left(16);
        self.cycle.next(&all, now.any().id, !only, &mut |of| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as usize % of })
    }

    /// Puts something in line.
    pub fn ask(&mut self, why: For, st: State, he: bool) { self.line.retain(|l| !(why == For::Changed && l.0 == why && l.1.scene == st.scene)); self.line.push_back((why, st, he)) }
    /// Which background is being put into the list for the settings.
    pub fn busy(&self) -> Option<&'static str> { self.work.as_ref().map(|w| (w.0, w.1.id)).into_iter().chain(self.line.iter().map(|l| (l.0, l.1.scene.id))).find(|w| w.0 == For::Settings).map(|w| w.1) }
    /// Whether something is being done.
    pub fn works(&self) -> bool { self.work.is_some() || !self.line.is_empty() }
    /// Goes on with it, one after the other. Returns what is done.
    pub fn run(&mut self) -> Option<Came> {
        if let Some((why, of, rx)) = &self.work {
            let r = match rx.try_recv() { Err(TryRecvError::Empty) => return None, Ok(r) => r, Err(_) => Err("it stopped".into()) };
            let came = (*why, *of, r);
            self.work = None;
            return Some(came);
        }
        let (why, st, he) = self.line.pop_front()?;
        self.work = Some((why, st.scene, if why == For::Changed { own::redraw(st.scene, st.look, st.doc, he) } else { own::keep(st.scene, st.look, st.doc, he) }));
        None
    }
}
