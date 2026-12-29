//! The three pages that can be left out, from what is pressed on them to what Windows does: files at hand, what was copied, the sound of each program.
//! Each reads what it shows when it is opened, and forgets it when the island rests.
use crate::app::{Settings, folder, log};
use crate::drop::{self, Got};
use crate::gfx::{Pics, Pixels};
use crate::mix::{Do, Mix};
use crate::services::{News, Post};
use crate::view::Act;
use crate::view::kit::{Copied, Filed, Out, Voice};
use crate::win::{Ev, KEY_CLIPS, Notch};
use crate::clip;
use noon::copies::Copy;
use noon::model::{Hud, Page, View};
use noon::motion::Spring;
use noon::stash::{self, Stash};
use std::path::Path;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::core::HSTRING;

/// What a file on the shelf is, as found just now.
pub struct Found { path: String, size: Option<String>, there: bool, dir: bool, art: Option<Pixels> }
/// What comes back from the side.
pub enum Mail { Files(Vec<Found>), Landed(Vec<String>),
    /// They came by themselves: nothing opens for them.
    Kept(Vec<String>), Clips(Vec<(Copy, Option<Pixels>)>),
    /// So many copies are kept now; and one that could not be put back.
    Copied(usize), Gone,
    Voices(Vec<Voice>, Vec<Out>), Sign(String, Option<Pixels>) }

/// Which of the three it is. The other pages are not from here.
fn own(p: Page) -> Option<usize> { p.tool().filter(|i| *i < 3) }
fn list() -> Stash { Stash::read(&std::fs::read_to_string(folder().join("shelf.txt")).unwrap_or_default()) }
fn write(s: &Stash) { crate::app::keep("shelf.txt", &s.text()) }
fn aside(post: Post, f: impl FnOnce() -> Mail + Send + 'static) {
    let _ = std::thread::Builder::new().name("shelf".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        post.send(News::Kit(f()));
        CoUninitialize();
    });
}
/// Looks at each file aside: a disk on the network may take its time.
fn find(post: Post, all: Vec<String>) {
    aside(post, move || {
        let pics = Pics::new().ok();
        Mail::Files(all.into_iter().map(|path| {
            let m = std::fs::metadata(&path).ok();
            let dir = m.as_ref().is_some_and(|m| m.is_dir());
            let art = if !dir && m.is_some() && stash::picture(&stash::ending(&path)) { pics.as_ref().and_then(|p| p.decode_file(&path, 200).ok()) } else { None };
            Found { size: m.as_ref().map(|m| stash::size(m.len())), there: m.is_some(), dir, art, path }
        }).collect())
    });
}

#[derive(Default)]
pub struct Tools {
    /// The page that is open, and which ones were asked for and did not answer yet.
    shown: Option<Page>, asked: [bool; 3], mix: Option<Mix>,
    /// What was dragged here left again at this time; so many files are about to land; the last press on a file.
    left: Option<f64>, landing: usize, click: Option<(String, f64)>,
    /// How loud a program was made just now: until the mixer says the same.
    turned: Option<(String, f64)>,
    /// The keyboard was taken at this time. Lost right away without anybody asking for it, it is taken once more.
    took: Option<f64>,
}
impl Tools {
    /// At the start, and when what is chosen in the settings changes.
    pub fn begin(&mut self, n: &mut Notch, set: &Settings, anew: bool) {
        n.d.kit.many[0] = list().all.len();
        if set.clips { clip::start(n.post.clone(), set.clips_stay || !anew) } else { clip::forget(n.post.clone()) }
        n.size_up();
    }
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        let now = n.now();
        match *e {
            Ev::Clip => if set.clips { clip::look(n.post.clone()) },
            Ev::Drag(Some((x, y))) => {
                self.left = None;
                if n.m.view != View::Hud(Hud::Drop) { n.m.hud(Hud::Drop, now) }
                let over = n.within(x, y);
                if over != n.d.kit.over { n.d.kit.over = over }
                n.again();
            }
            Ev::Drag(None) => self.left = Some(now + 0.22),
            Ev::Dropped => {
                (self.left, n.d.kit.over) = (None, true);
                let he = set.rtl;
                match drop::take() {
                    Some(Got::Files(f)) => aside(n.post.clone(), move || Mail::Landed(f.into_iter().map(drop::settle).collect())),
                    Some(Got::Words(w)) => aside(n.post.clone(), move || Mail::Landed(drop::save(&w, he).into_iter().collect())),
                    None => self.left = Some(now),
                }
            }
            Ev::Hotkey(KEY_CLIPS) => if n.m.view == View::Page(Page::Clips) { n.shut() } else {
                n.m.visit(Page::Clips, true, now);
                n.escape(true);
                self.write(n);
            },
            Ev::Tool(a) => self.act(n, set, a),
            Ev::Pull(a) => self.carry(n, a),
            Ev::Level(i, v) => if let Some(s) = n.d.kit.voices.get_mut(i as usize) {
                (s.level, s.mute) = (v, s.mute && v == 0.0);
                self.turned = Some((s.key.clone(), now + 0.8));
                if let Some(m) = &self.mix { m.ask(Do::Level(s.key.clone(), v)) }
                n.again();
            },
            Ev::Blur if n.d.kit.typing && n.m.is_open() && self.took.take().is_some_and(|t| now - t < 0.5) => n.focus(true),
            Ev::Blur => if n.d.kit.typing { (n.d.kit.typing, n.m.held) = (false, false); if !n.m.inside && n.m.is_open() { n.shut() } n.again() },
            Ev::Type(c, _) if n.d.kit.typing => {
                let k = &mut n.d.kit;
                match c { 8 => { k.find.pop(); } 127 => k.find.clear(), 32.. if k.find.chars().count() < 60 => if let Some(c) = char::from_u32(c as u32).filter(|c| *c != ' ' || !k.find.is_empty()) { k.find.push(c) }, _ => return }
                k.sel = 0;
                k.sift();
                k.follow();
                n.again();
            }
            Ev::Key(c, ..) if n.d.kit.typing => {
                let (rtl, many) = (set.rtl, n.d.kit.shown.len());
                let k = &mut n.d.kit;
                let to = match VIRTUAL_KEY(c) {
                    VK_RETURN => { if let Some(i) = k.shown.get(k.sel) { let i = *i as u8; self.act(n, set, Act::Paste(i)) } return }
                    VK_LEFT => k.sel as i32 + if rtl { 1 } else { -1 },
                    VK_RIGHT => k.sel as i32 + if rtl { -1 } else { 1 },
                    VK_DOWN => if k.sel / 4 == (many.max(1) - 1) / 4 { k.sel as i32 } else { (k.sel as i32 + 4).min(many as i32 - 1) },
                    VK_UP => k.sel as i32 - if k.sel >= 4 { 4 } else { 0 },
                    _ => return,
                };
                k.sel = to.clamp(0, many.max(1) as i32 - 1) as usize;
                k.follow();
                n.again();
            }
            _ => {}
        }
    }
    /// Takes the keyboard, to look for words in what was copied.
    fn write(&mut self, n: &mut Notch) { (n.d.kit.typing, n.m.held, self.took) = (true, true, Some(n.now())); n.focus(false); n.again() }
    fn act(&mut self, n: &mut Notch, set: &Settings, a: Act) {
        let now = n.now();
        match a {
            // A press looks into it. Without that, twice opens it.
            Act::File(_) if set.peek => {}
            Act::File(i) => if let Some(f) = n.d.kit.files.get(i as usize) {
                let twice = self.click.take().is_some_and(|(p, t)| p == f.path && now - t < unsafe { GetDoubleClickTime() } as f64 / 1000.0);
                if !twice { self.click = Some((f.path.clone(), now)); return }
                let p = HSTRING::from(f.path.as_str());
                let _ = std::thread::Builder::new().name("open".into()).spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); crate::app::launch(&p); CoUninitialize(); });
                n.shut();
            },
            Act::Rid(i) => if (i as usize) < n.d.kit.files.len() {
                let f = n.d.kit.files.remove(i as usize);
                let mut s = list();
                s.remove(&f.path);
                write(&s);
                self.count(n, 0, s.all.len());
            },
            Act::Clean => { write(&Stash::default()); n.d.kit.files.clear(); self.count(n, 0, 0) }
            Act::Paste(i) => if let Some(c) = n.d.kit.clips.get(i as usize) {
                let id = c.c.id;
                let to = n.unfocus();
                n.shut();
                clip::paste(n.post.clone(), id, to);
            },
            Act::Pin(i) => if let Some(c) = n.d.kit.clips.get(i as usize) { clip::pin(n.post.clone(), c.c.id) },
            // The island becomes the editor, just as with a screenshot. The one that was copied stays as it is.
            Act::Retouch(i) => if let Some(c) = n.d.kit.clips.get(i as usize) { clip::retouch(n.post.clone(), c.c.id, set.rtl, n.scale()) },
            // Among pictures alone it is shown once more which one is the newest.
            Act::Of(k) => { if k == 4 && let Some(l) = &mut n.d.kit.lit { l.1 = now } (n.d.kit.kind, n.d.kit.sel) = (k, 0); n.d.kit.sift(); n.d.kit.scroll = Spring::new(0.0); n.again() }
            Act::Find => self.write(n),
            Act::Quiet(i) => if let Some(v) = n.d.kit.voices.get_mut(i as usize) {
                v.mute = !v.mute;
                self.turned = Some((v.key.clone(), now + 0.8));
                if let Some(m) = &self.mix { m.ask(Do::Mute(v.key.clone(), v.mute)) }
                n.again();
            },
            Act::Out(i) => if let Some(o) = n.d.kit.outs.get(i as usize) {
                if let Some(m) = &self.mix { m.ask(Do::Out(o.id.clone())) }
                for (k, o) in n.d.kit.outs.iter_mut().enumerate() { o.on = k == i as usize }
                n.again();
            },
            _ => {}
        }
    }
    /// So many there are now. The page is as high as they need.
    fn count(&mut self, n: &mut Notch, i: usize, many: usize) {
        n.d.kit.many[i] = many;
        if i == 0 { n.d.kit.fresh = 0 }
        n.size_up();
        if let View::Page(p) = n.m.view && own(p) == Some(i) { let most = n.d.kit.limit(p); if n.d.kit.scroll.t > most { n.d.kit.scroll.to(most) } n.again() }
    }
    /// Files are pulled off the shelf: one, or all that are still there.
    fn carry(&mut self, n: &mut Notch, a: Act) {
        let k = &n.d.kit;
        let which: Vec<usize> = match a { Act::File(i) => vec![i as usize], _ => (0..k.files.len()).collect() }.into_iter().filter(|i| k.files.get(*i).is_some_and(|f| f.there)).collect();
        if which.is_empty() { return }
        let paths: Vec<String> = which.iter().map(|i| k.files[*i].path.clone()).collect();
        let paths: Vec<&Path> = paths.iter().map(Path::new).collect();
        let ghost = n.ghost(&which);
        unsafe { let _ = ReleaseCapture(); }
        if let Err(e) = drop::carry(&paths, &ghost, || n.during()) { log(&format!("dragging: {e:?}")) }
        n.here();
    }
    fn load(&mut self, n: &mut Notch, set: &Settings, p: Page) {
        let Some(i) = own(p) else { return };
        self.asked[i] = true;
        match p {
            Page::Shelf => find(n.post.clone(), list().all),
            Page::Clips => clip::show(n.post.clone()),
            _ => { self.mix = None; self.mix = Some(Mix::new(n.post.clone(), set.rtl)) }
        }
    }
    /// Takes in what came back from the side, and reads what a page needs. Returns when to ask again.
    pub fn run(&mut self, n: &mut Notch, set: &Settings) -> Option<f64> {
        let now = n.now();
        for m in std::mem::take(&mut n.kits) { self.mail(n, set, m, now) }
        let mut again = None;
        if let Some(t) = self.left { if now >= t { self.left = None; n.d.kit.over = false; if n.m.view == View::Hud(Hud::Drop) { n.m.close(now); n.again() } } else { again = Some(t - now) } }
        let open = match n.m.view { View::Page(p) if own(p).is_some() && !n.m.hidden => Some(p), _ => None };
        if open != self.shown {
            match self.shown {
                Some(Page::Clips) => { let k = &mut n.d.kit; (k.typing, k.kind, k.sel) = (false, 0, 0); k.find.clear(); k.sift(); n.m.held = false; n.unfocus(); }
                Some(Page::Sound) => (self.mix, self.asked[2]) = (None, false),
                _ => {}
            }
            self.shown = open;
            if let Some(p) = open { n.d.kit.lit = None; n.d.kit.scroll = Spring::new(0.0); if p != Page::Shelf || self.landing == 0 { if p == Page::Shelf { n.d.kit.fresh = 0 } self.load(n, set, p) } self.landing = 0; }
        } else if let Some(p) = open && let Some(i) = own(p) && !n.d.kit.ready[i] && !self.asked[i] { self.load(n, set, p) }
        again
    }
    fn mail(&mut self, n: &mut Notch, set: &Settings, m: Mail, now: f64) {
        match m {
            Mail::Landed(new) => {
                if new.is_empty() { self.left = Some(now); return n.say("globe", if set.rtl { "את זה לא הצלחתי לשמור" } else { "This could not be kept" }.into()) }
                let mut s = list();
                s.add(&new);
                write(&s);
                self.landing = new.len();
                find(n.post.clone(), s.all);
            }
            Mail::Kept(new) => {
                let mut s = list();
                s.add(&new);
                write(&s);
                if n.m.is_open() { find(n.post.clone(), s.all) } else { self.count(n, 0, s.all.len()) }
            }
            Mail::Files(all) => {
                self.asked[0] = false;
                let mut k = std::mem::take(&mut n.d.kit.files);
                k.clear();
                for f in all { k.push(Filed { art: f.art.as_ref().and_then(|p| n.art(p)), path: f.path, size: f.size, there: f.there, dir: f.dir }) }
                n.d.kit.files = k;
                n.d.kit.ready[0] = true;
                let many = n.d.kit.files.len();
                self.count(n, 0, many);
                // Just let go here: the shelf opens and shows them coming in.
                if self.landing > 0 && self.shown != Some(Page::Shelf) {
                    (n.d.kit.fresh, n.d.kit.over) = (self.landing, false);
                    n.m.visit(Page::Shelf, false, now);
                    n.m.leave(now + 2.8);
                    n.here();
                } else { self.landing = 0 }
                n.again();
            }
            Mail::Clips(all) => {
                self.asked[1] = false;
                n.d.kit.time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                let many = all.len();
                n.d.kit.clips = all.into_iter().map(|(c, p)| Copied { art: p.as_ref().and_then(|p| n.art(p)), c }).collect();
                n.d.kit.ready[1] = true;
                // The newest picture shows itself when the page opens, and when another one comes.
                let new = noon::copies::newest(n.d.kit.clips.iter().map(|c| &c.c));
                if new != n.d.kit.lit.map(|l| l.0) { n.d.kit.lit = new.map(|id| (id, now)) }
                n.d.kit.sift();
                self.count(n, 1, many);
                n.again();
            }
            // Something new while the page is open: read it again.
            Mail::Copied(many) => { if self.shown == Some(Page::Clips) { if n.d.kit.ready[1] { self.load(n, set, Page::Clips) } } else { n.d.kit.ready[1] = false; self.count(n, 1, many) } }
            Mail::Gone => n.say("clipboard-list", if set.rtl { "זה כבר לא נמצא" } else { "This is not there any more" }.into()),
            Mail::Voices(mut v, o) => {
                self.asked[2] = false;
                if self.shown != Some(Page::Sound) { return }
                // What the hand is on is not moved under it.
                if let Some((k, t)) = &self.turned { if now < *t || n.m.drag { if let (Some(new), Some(old)) = (v.iter_mut().find(|v| v.key == *k), n.d.kit.voices.iter().find(|v| v.key == *k)) { (new.level, new.mute) = (old.level, old.mute) } } else { self.turned = None } }
                let many = v.len();
                (n.d.kit.voices, n.d.kit.outs) = (v, o);
                n.d.kit.ready[2] = true;
                self.count(n, 2, many);
                n.again();
            }
            Mail::Sign(k, p) => { let a = p.as_ref().and_then(|p| n.art(p)); n.d.kit.signs.push((k, a)); n.again() }
        }
    }
}
