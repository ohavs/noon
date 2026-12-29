//! Screenshots from beginning to end: from the shortcut or the clipboard, through the island and the editor, to where the user wants them.
use crate::app::{Settings, log};
use crate::pick::{Got, Pick, Way};
use crate::retouch::{Out, Retouch, Step};
use crate::snap::{self, Frozen, Mail, Shot};
use crate::win::{Ask, Ev, KEY_SHOT, Notch};
use noon::model::{Hud, View};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;

/// As many stay side by side in the island.
const MANY: usize = 6;
/// Shots this many seconds apart belong together.
const ROW: f64 = 90.0;

#[derive(Default)]
pub struct Shots { pick: Option<Pick>, edit: Option<Retouch>, wait: Option<f64>, way: u8, taken: bool, asked: Option<u32>, next: u32, then: Vec<(u32, Out)>, clean: f64, shut: bool,
    /// The one that came from the copies to be drawn on, and whether it goes again because nothing was.
    guest: Option<(u32, bool)> }
impl Shots {
    pub fn busy(&self) -> bool { self.pick.is_some() || self.edit.is_some() || self.wait.is_some() }
    pub fn editing(&self) -> bool { self.edit.is_some() }
    /// Noon ends or starts drawing anew: what was drawn and not handed on yet is kept as a file.
    pub fn rescue(&mut self, n: &mut Notch) {
        (self.pick, self.wait) = (None, None);
        if let Some(e) = self.edit.take() { if e.changed() { snap::rescue(e.file(), &e.sheet, e.k) } n.lend(false); let now = n.now(); n.m.close(now) }
    }
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev, plain: bool) {
        let now = n.now();
        match *e {
            Ev::Clip => if set.shots && snap::is_shot(n.feel()) { snap::catch(n.post.clone(), set.rtl, n.scale()) },
            Ev::Hotkey(KEY_SHOT) => if self.pick.is_some() { self.cancel(n) } else { self.begin(n) },
            // Buttons of a moment that is over: they were pressed just while something else came.
            Ev::Snap(Ask::Way(_) | Ask::Cancel) if self.taken || !matches!(n.m.view, View::Hud(Hud::Pick | Hud::Count)) => {}
            Ev::Snap(Ask::Edit(_) | Ask::Carry(_) | Ask::Keep | Ask::Clear) if n.m.view != View::Hud(Hud::Shot) => {}
            Ev::Snap(a) => match a {
                Ask::Begin => self.begin(n),
                Ask::Cancel => self.cancel(n),
                Ask::Way(3) => { (self.pick, self.wait) = (None, Some(now + 3.0)); n.m.hud(Hud::Count, now) }
                Ask::Way(w) => { (self.way, n.d.way) = (w, w); if let Some(p) = &mut self.pick { p.turn(way(w)) } }
                Ask::Edit(i) => self.open(n, set, i as usize, plain),
                Ask::Keep => if let Some(s) = n.d.shots.last().filter(|s| s.ready) { snap::save(n.post.clone(), s.best().into()) },
                Ask::Carry(i) => if let Some(s) = n.d.shots.get(i as usize).filter(|s| s.ready) {
                    unsafe { let _ = ReleaseCapture(); }
                    match crate::drop::carry(&[s.best()], &s.thumb, || {}) { Ok(_) => {} Err(e) => log(&format!("dragging: {e:?}")) }
                    n.here();
                },
                // What was sent away does not come back beside the next one.
                Ask::Clear => { self.shut = true; let k = n.d.shots.len().saturating_sub(1); n.d.shots.drain(..k); n.lay(); n.m.close(now) }
            },
            _ => {}
        }
    }
    fn begin(&mut self, n: &mut Notch) {
        if let Some(e) = &self.edit { return e.front() }
        (self.wait, self.pick, self.taken) = (None, None, false);
        // The island is not in the picture.
        n.veil(true);
        let still = Frozen::new();
        n.veil(false);
        match still.and_then(|f| Pick::open(f, way(self.way), n.scale())) {
            Ok(p) => { self.pick = Some(p); n.d.way = self.way; let now = n.now(); n.m.hud(Hud::Pick, now); n.climb() }
            Err(e) => { log(&format!("taking a screenshot: {e:?}")); self.cancel(n) }
        }
    }
    fn cancel(&mut self, n: &mut Notch) { (self.pick, self.wait, self.taken) = (None, None, false); let now = n.now(); n.m.close(now); n.tidy() }
    fn open(&mut self, n: &mut Notch, set: &Settings, i: usize, plain: bool) {
        if self.edit.is_some() { return }
        let Some(s) = n.d.shots.get(i) else { return };
        // Its file is not there yet: as soon as it is.
        if !s.ready { self.asked = Some(s.id); return }
        match Retouch::open(s, set.rtl, plain, set.pill, set.shapes, n.m.calm, n.body(), n.stand()) {
            // From the page of the copies as well: when it is done the island shows the picture.
            Ok(mut e) => { if n.m.view != View::Hud(Hud::Shot) { let now = n.now(); n.m.hud(Hud::Shot, now); e.back(n.body()) } self.edit = Some(e); n.lend(true) }
            Err(e) => log(&format!("drawing on a screenshot: {e:?}")),
        }
    }
    /// Lets the windows work and takes in what came back from the side. Returns when to ask again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings, plain: bool) -> Option<f64> {
        let now = n.now();
        for m in std::mem::take(&mut n.mail) { self.mail(n, set, plain, m, now) }
        let mut again: Option<f64> = None;
        let mut soon = |t: f64| again = Some(again.map_or(t, |a| a.min(t)));
        if let Some(t) = self.wait { if now >= t { self.begin(n) } else { n.d.count = (t - now) as f32; n.again(); soon(0.03) } }
        if let Some(p) = &mut self.pick {
            match p.run() {
                Got::Wait(t) => soon(t),
                Got::Cancel => self.cancel(n),
                Got::Part(r) => { self.taken = true; if let Some(f) = p.done() { f.keep(r, n.post.clone(), set.rtl, n.scale()) } self.pick = None }
            }
        }
        if let Some(e) = &mut self.edit {
            match e.run() {
                Ok(Step::Open(t)) => soon(t),
                Ok(Step::Leaves(out)) => {
                    if let Some(s) = n.d.shots.iter_mut().find(|s| s.id == e.id) {
                        let (post, new) = (n.post.clone(), e.changed());
                        (s.k, s.sheet) = (e.k, Some(e.sheet.clone()));
                        if out != Out::Close || new { n.d.done = (false, false) }
                        if let Some(g) = &mut self.guest { g.1 = g.0 == e.id && out == Out::Close && !new }
                        // The finished picture is made while the island gets small again.
                        if new { self.then.push((s.id, out)); snap::make(post, s.id, s.file.clone(), e.sheet.clone(), e.k, n.scale()) } else { hand(post, s, out) }
                    }
                    soon(0.0);
                }
                Ok(Step::Gone) => {
                    n.lend(false);
                    // It is among the copies anyway.
                    if let Some((id, true)) = self.guest.take() { n.d.shots.retain(|s| { if s.id == id { let _ = std::fs::remove_file(&s.file); } s.id != id }); n.lay(); n.m.close(now) }
                    if let Err(e) = n.at_once() { log(&format!("island: {e:?}")) }
                    self.edit = None;
                    n.tidy()
                }
                Err(e) => { log(&format!("drawing on a screenshot: {e:?}")); self.rescue(n) }
            }
        }
        if now > self.clean { self.clean = now + 600.0; let keep: Vec<_> = n.d.shots.iter().flat_map(|s| [Some(s.file.as_path()), s.made.as_deref()]).flatten().collect(); snap::sweep(&keep) }
        again
    }
    fn mail(&mut self, n: &mut Notch, set: &Settings, plain: bool, m: Mail, now: f64) {
        match m {
            Mail::New { file, size, thumb, copied, ready } => {
                self.next += 1;
                let s = Shot { id: self.next, file, made: None, size, thumb, art: None, sheet: None, k: 1.0, at: now, ready };
                let (seen, shut) = (n.m.view == View::Hud(Hud::Shot), std::mem::take(&mut self.shut));
                // Windows sometimes puts the same one on the clipboard twice.
                if copied && n.d.shots.last().is_some_and(|l| now - l.at < 1.5 && l.size == s.size && l.sheet.is_none()) { n.d.shots.pop(); }
                else if !seen && !self.editing() && n.d.shots.last().is_some_and(|l| shut || now - l.at > ROW) { n.d.shots.clear() }
                else if n.d.shots.len() >= MANY { n.d.shots.remove(0); }
                if ready && set.shot_file { snap::save(n.post.clone(), s.file.clone()) }
                self.taken = false;
                n.d.shots.push(s);
                n.d.done = (copied, false);
                n.lay();
                if !self.busy() { n.m.hud(Hud::Shot, now) }
            }
            Mail::Given { file, size, thumb } => {
                // Meanwhile something else is being done.
                if self.busy() { let _ = std::fs::remove_file(&file); return }
                self.next += 1;
                if n.m.view != View::Hud(Hud::Shot) && n.d.shots.last().is_some_and(|l| std::mem::take(&mut self.shut) || now - l.at > ROW) { n.d.shots.clear() } else if n.d.shots.len() >= MANY { n.d.shots.remove(0); }
                n.d.shots.push(Shot { id: self.next, file, made: None, size, thumb, art: None, sheet: None, k: 1.0, at: now, ready: true });
                (n.d.done, self.guest) = ((false, false), Some((self.next, false)));
                n.lay();
                self.open(n, set, n.d.shots.len() - 1, plain);
            }
            Mail::Ready(file, ms) => {
                snap::copy(n.post.clone(), file.clone());
                if set.shot_file { snap::save(n.post.clone(), file.clone()) }
                let Some(i) = n.d.shots.iter().position(|s| s.file == file) else { return };
                let s = &mut n.d.shots[i];
                s.ready = true;
                log(&format!("screenshot of {}x{} written in {ms} ms", s.size.0, s.size.1));
                if self.asked.take_if(|a| *a == s.id).is_some() { self.open(n, set, i, plain) }
            }
            Mail::Made { id, file, thumb } => {
                let out = self.then.iter().position(|t| t.0 == id).map(|i| self.then.remove(i).1);
                if let Some(s) = n.d.shots.iter_mut().find(|s| s.id == id) { (s.made, s.thumb, s.art) = (file, thumb, None); hand(n.post.clone(), s, out.unwrap_or(Out::Close)) }
                n.lay();
            }
            Mail::Copy(c) => { n.d.done.0 = c.give(n.feel()); if !n.d.done.0 { log("the clipboard was busy") } }
            Mail::Saved(ok) => { n.d.done.1 = ok; if !ok { log("the screenshot was not saved") } }
            Mail::Failed(e) => { log(&format!("screenshot: {e}")); self.then.clear(); self.taken = false; if matches!(n.m.view, View::Hud(Hud::Pick | Hud::Count)) { n.m.close(now) } }
        }
        n.again();
    }
}
fn way(w: u8) -> Way { [Way::Area, Way::Window, Way::Screen][w.min(2) as usize] }
fn hand(post: crate::services::Post, s: &Shot, out: Out) { match out { Out::Copy => snap::copy(post, s.best().into()), Out::Save => snap::save(post, s.best().into()), Out::Close => {} } }
