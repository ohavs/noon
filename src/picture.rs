//! Backgrounds as files: the photo, fetched once when it is chosen, and the finished picture the desktop is drawn from.
//! The finished one lies on the disk and is read a few rows at a time, so a background takes no memory while it is shown.
use crate::app::{folder, keep, log};
use crate::desk::{Plan, clock_x, wallpaper};
use crate::gfx::{Need, Pics, Pixels, Type};
use crate::update;
use crate::own;
use noon::front::Cutter;
use noon::layout::{Desk, Frame, Kind};
use noon::scene::{self, Bake, Look, Paint, Photo, Scene, Sheet};
use std::borrow::Cow;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Graphics::Gdi::{COLOR_BACKGROUND, GetSysColor};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// Name, size and checksum of every photo there is to fetch.
const INDEX: &str = include_str!("../assets/scenes/index.txt");
pub const FROM: &str = "https://raw.githubusercontent.com/ohavs/noon/backgrounds/1/";
/// Always there, also without the internet.
const HERE: [(&str, &[u8]); 2] = [("dawn", include_bytes!("../assets/scenes/dawn.pack")), ("night", include_bytes!("../assets/scenes/night.pack"))];
macro_rules! small { ($($n:literal)*) => { &[$(($n, include_bytes!(concat!("../assets/scenes/small/", $n, ".jpg")))),*] } }
const SMALL: &[(&str, &[u8])] = small!("dawn" "hours" "day" "night" "dolomites" "lake" "tarn" "peaks" "valley" "teal" "dune" "nightdune" "mesa" "arch" "skyline" "frames" "colosseum" "tower" "boston" "oval" "lantern" "wave" "jelly" "pier" "saturn" "earth" "moonrise" "fullmoon" "nebula" "trails" "eclipse" "capsule" "wren" "shrike" "tea" "dahlia" "petals" "tulips" "otter" "walrus" "hills" "sea" "silk" "clouds" "aurora" "town" "palms" "meadow" "paper" "balls" "neon");
/// A small picture of a background, clock and all.
pub fn small(id: &str) -> Cow<'static, [u8]> { SMALL.iter().find(|s| s.0 == id).map(|s| s.1.into()).or_else(|| crate::own::small(id).map(Cow::from)).unwrap_or(SMALL[0].1.into()) }

/// The picture that is always there, without a clock in it.
pub fn bare() -> &'static [u8] { first(HERE[0].1).unwrap_or(SMALL[0].1) }
/// A background to choose from, about this wide. Of the user's own wallpaper there is only what Windows shows now.
/// One from the user's list has a picture of its own, with everything on it; until that is there, the one of what it is made of.
pub fn thumb(p: &Pics, s: &Scene, w: u32) -> Option<Pixels> { if s.is_windows() { p.decode_file(&wallpaper(), w).ok() } else { own::small(s.id).and_then(|b| p.decode(&b, w).ok()).or_else(|| p.decode(&small(s.photo()), w).ok()) } }

/// Small pictures of backgrounds, made aside: who asks for one goes on, and gets it when it is there. They are at work only as long as somebody holds this.
pub struct Smalls { ask: Sender<(&'static Scene, u32)>, got: Receiver<(&'static str, Option<Pixels>)> }
impl Smalls {
    pub fn new() -> Self {
        let ((ask, jobs), (tx, got)) = (channel::<(&'static Scene, u32)>(), channel());
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get() - 1).clamp(1, 3) {
            let (jobs, tx) = (jobs.clone(), tx.clone());
            let _ = std::thread::Builder::new().name("small pictures".into()).spawn(move || {
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                if let Ok(p) = Pics::new() {
                    loop {
                        let next = jobs.lock().unwrap().recv();
                        let Ok((s, w)) = next else { break };
                        if tx.send((s.id, thumb(&p, s, w))).is_err() { break }
                        crate::services::wake();
                    }
                }
                if com.is_ok() { unsafe { CoUninitialize() } }
            });
        }
        Self { ask, got }
    }
    pub fn ask(&self, s: &'static Scene, wide: f32) { let _ = self.ask.send((s, wide.ceil() as u32)); }
    /// What is there by now.
    pub fn got(&self) -> impl Iterator<Item = (&'static str, Option<Pixels>)> + '_ { self.got.try_iter() }
}

type Told<T> = std::result::Result<T, String>;
fn said(e: impl std::fmt::Debug) -> String { format!("{e:?}") }

// ---------- the photo ----------
fn listed(id: &str) -> Option<(usize, &'static str)> { INDEX.lines().map(|l| l.split(' ').collect::<Vec<_>>()).find(|v| v.len() == 3 && v[0] == id).and_then(|v| Some((v[1].parse().ok()?, v[2]))) }
fn path(id: &str) -> PathBuf { folder().join("pictures").join(format!("{id}.pack")) }
fn built_in(id: &str) -> Option<&'static [u8]> { HERE.iter().find(|h| h.0 == id).map(|h| h.1) }
/// Whether everything a background needs is on this computer, the front of a picture of the user's own cut where its clock stands.
pub fn ready(s: &Scene, l: &Look) -> bool { if s.is_windows() { true } else if own::mine(s) { own::fits(s, l.near) } else { have(s) } }
pub fn have(s: &Scene) -> bool { s.is_windows() || own::mine(s) || s.paint != Paint::Photo || s.photos().into_iter().all(here) }
fn here(id: &str) -> bool { built_in(id).is_some() || std::fs::metadata(path(id)).is_ok_and(|m| listed(id).is_some_and(|l| l.0 as u64 == m.len())) }
fn fetch(s: &Scene) -> Told<()> {
    if own::mine(s) { return if path(s.id).exists() { Ok(()) } else { Err("the picture is gone".into()) } }
    // One at a time: the desktop and the editor may want the same photo.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    if have(s) { return Ok(()) }
    for id in s.photos() { if !here(id) { bring(id)? } }
    Ok(())
}
fn bring(id: &str) -> Told<()> {
    let (size, sum) = listed(id).ok_or("no such photo")?;
    #[cfg(debug_assertions)]
    let from = std::env::var("NOON_PACKS").unwrap_or(FROM.into());
    #[cfg(not(debug_assertions))]
    let from = FROM;
    // A busy server is asked again a little later, before the user hears of it.
    let ask = || update::get(&format!("{from}{id}.pack"), size);
    let b = [700, 1800].iter().fold(ask(), |b, ms| b.or_else(|_| { std::thread::sleep(std::time::Duration::from_millis(*ms)); ask() }))?;
    if b.len() != size || update::sha256(&b) != sum { return Err("the photo arrived damaged".into()) }
    let p = path(id);
    let t = p.with_extension("new");
    p.parent().map(std::fs::create_dir_all).transpose().map_err(said)?;
    std::fs::write(&t, &b).and_then(|_| std::fs::rename(&t, &p)).map_err(said)
}
/// The photo, its front with clean edges, and the map of where the front is.
fn pack(id: &str) -> Told<(Cow<'static, [u8]>, [usize; 4])> {
    let b: Cow<[u8]> = match built_in(id) { Some(b) => b.into(), None => std::fs::read(path(id)).map_err(said)?.into() };
    if b.len() < 18 || !b.starts_with(b"NOON1\n") { return Err("not a photo of ours".into()) }
    let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let at = [18, 18 + n(6), 18 + n(6) + n(10), 18 + n(6) + n(10) + n(14)];
    if at[3] > b.len() { return Err("the photo is cut short".into()) }
    Ok((b, at))
}

/// The photo itself, out of a pack in memory.
pub fn first(b: &[u8]) -> Told<&[u8]> { let n = b.get(6..10).filter(|_| b.starts_with(b"NOON1\n")).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize).ok_or("not a photo of ours")?; b.get(18..18 + n).ok_or("the photo is cut short".into()) }

/// Which part of a background a screen shows: its place on the whole picture (left, top, width, height), and the screen itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut { pub whole: (u32, u32, u32, u32), pub size: (u32, u32) }
impl Cut {
    pub fn frame(s: &Scene, screen: (f32, f32)) -> Frame {
        if s.is_windows() { let p = Pics::new().and_then(|p| p.size_file(&wallpaper())).unwrap_or((screen.0 as u32, screen.1 as u32)); return Frame::cover((p.0 as f32, p.1 as f32), screen, (0.5, 0.5)) }
        Frame::cover((1600.0, 900.0), screen, s.focus())
    }
    pub fn of(f: &Frame) -> Self {
        let (w, h) = (f.w.round().max(f.sw) as u32, f.h.round().max(f.sh) as u32);
        Self { whole: ((-f.x).round().clamp(0.0, w as f32 - f.sw) as u32, (-f.y).round().clamp(0.0, h as f32 - f.sh) as u32, w, h), size: (f.sw as u32, f.sh as u32) }
    }
    /// The whole background, `w` wide.
    pub fn all(w: u32) -> Self { Self { whole: (0, 0, w, w * 9 / 16), size: (w, w * 9 / 16) } }
    pub fn window(&self) -> (usize, usize, usize, usize) { (self.whole.0 as usize, self.whole.1 as usize, self.size.0 as usize, self.size.1 as usize) }
    pub fn full(&self) -> (usize, usize) { (self.whole.2 as usize, self.whole.3 as usize) }
}
/// What a background is drawn from, at the size it is wanted: the photo itself, and what belongs to it.
pub struct Raw { pub pic: Vec<u8>, pub photo: Option<Photo>, pub moon: Sheet, /// To cut a picture of the user's own again while it is edited, and where it is cut now.
    pub own: Option<(Arc<Cutter>, f32)>,
    /// To go through the day while it is edited: the picture and the edges of its front, at night, at sunrise and by day.
    pub day: Vec<(Vec<u8>, Sheet)> }
impl Raw {
    /// Another moment of the day.
    pub fn light(&mut self, day: f32) {
        let ([a, b, ..], t) = (if day <= 1.0 { &self.day[..] } else { &self.day[1.min(self.day.len())..] }, scene::between(day).2) else { return };
        self.pic.copy_from_slice(&a.0);
        if t > 0.0 { scene::blend(&mut self.pic, &b.0, t) }
        if let Some(p) = &mut self.photo { p.dye(&a.1, &b.1, t) }
    }
}
pub fn moon(p: &Pics) -> Told<Sheet> { let mut m = Sheet { w: 512, h: 512, n: 1, data: vec![0; 512 * 512] }; p.part(include_bytes!("../assets/scenes/moon.jpg"), (512, 512), (0, 0, 512, 512), true, &mut m.data).map_err(said)?; Ok(m) }
/// A photo that cannot be read goes away, so that the next try fetches it again.
fn raw(p: &Pics, s: &Scene, l: &Look, c: &Cut, edit: bool) -> Told<Raw> { read_raw(p, s, l, c, edit).inspect_err(|_| if !own::mine(s) { for id in s.photos() { if built_in(id).is_none() { let _ = std::fs::remove_file(path(id)); } } }) }
pub fn sheet(p: crate::gfx::Pixels) -> Sheet { Sheet { w: p.w as usize, h: p.h as usize, n: 4, data: p.data } }
fn read_raw(p: &Pics, s: &Scene, l: &Look, c: &Cut, edit: bool) -> Told<Raw> {
    if s.is_windows() {
        let mut pic = vec![0; (c.size.0 * c.size.1 * 4) as usize];
        let read = std::fs::read(wallpaper()).map_err(said).and_then(|b| p.part(&b, (c.whole.2, c.whole.3), (c.whole.0, c.whole.1, c.size.0, c.size.1), false, &mut pic).map_err(said));
        // Without a picture there is a plain colour behind the icons.
        if read.is_err() { let k = unsafe { GetSysColor(COLOR_BACKGROUND) }; for d in pic.chunks_exact_mut(4) { d.copy_from_slice(&[(k >> 16) as u8, (k >> 8) as u8, k as u8, 255]) } }
        return Ok(Raw { pic, photo: None, moon: Sheet { w: 1, h: 1, n: 1, data: vec![0] }, own: None, day: vec![] });
    }
    let moon = moon(p)?;
    let mut pic = vec![0; (c.size.0 * c.size.1 * 4) as usize];
    if s.paint != Paint::Photo { return Ok(Raw { pic, photo: None, moon, own: None, day: vec![] }) }
    // Of three photos that differ only in their light no more than two are needed at once, unless one goes through the whole day.
    let (one, two, t) = scene::between(l.day);
    let id = if s.hours() { scene::DAY[if t < 1.0 { one } else { two }] } else { s.photo() };
    let (b, at) = pack(id)?;
    let part = |i: usize| &b[at[i]..at[i + 1]];
    p.part(part(0), (c.whole.2, c.whole.3), (c.whole.0, c.whole.1, c.size.0, c.size.1), false, &mut pic).map_err(said)?;
    let plate = p.decode(part(1), c.whole.2).map_err(said)?;
    let (w, h) = p.size(part(2)).map_err(said)?;
    let (w, h) = if w > c.whole.2 { (c.whole.2, c.whole.3) } else { (w, h) };
    let mut mask = Sheet { w: w as usize, h: h as usize, n: 1, data: vec![0; (w * h) as usize] };
    p.part(part(2), (w, h), (0, 0, w, h), true, &mut mask.data).map_err(said)?;
    let plate = sheet(plate);
    if own::mine(s) {
        let deep = own::deep(s.id)?;
        let all = sheet(p.decode(part(0), 800).map_err(said)?);
        let photo = Photo::with(plate, mask, Sheet { w: deep.w, h: deep.h, n: 1, data: deep.z.clone() }, &all);
        return Ok(Raw { pic, photo: Some(photo), moon, own: edit.then(|| (Arc::new(Cutter::again(&all, deep)), own::cut(s))), day: vec![] })
    }
    let mut r = Raw { pic, photo: Some(Photo::new(plate, mask)), moon, own: None, day: vec![] };
    if !s.hours() || !edit && matches!(t, 0.0 | 1.0) { return Ok(r) }
    drop(b);
    let other = |id: &str| -> Told<(Vec<u8>, Sheet)> {
        let (b, at) = pack(id)?;
        let mut pic = vec![0; r.pic.len()];
        p.part(&b[at[0]..at[1]], (c.whole.2, c.whole.3), (c.whole.0, c.whole.1, c.size.0, c.size.1), false, &mut pic).map_err(said)?;
        Ok((pic, sheet(p.decode(&b[at[1]..at[2]], c.whole.2).map_err(said)?)))
    };
    if edit { r.day = scene::DAY.iter().map(|id| other(id)).collect::<Told<Vec<_>>>()?; r.light(l.day) } else {
        let (pic, plate) = other(scene::DAY[two])?;
        scene::blend(&mut r.pic, &pic, t);
        if let Some(p) = &mut r.photo { p.tint(&plate, t) }
    }
    Ok(r)
}
/// The background in memory: the picture without letters, and what lies above letters. Without the shade that letters get where they touch the front.
pub fn apart(p: &Pics, s: &'static Scene, look: &Look, clock_x: f32, w: u32) -> Told<(Vec<u8>, Vec<u8>, Cut)> {
    let c = Cut::all(w);
    let mut r = raw(p, s, look, &c, false)?;
    let mut over = vec![0; r.pic.len()];
    Bake::new(s, look, r.photo.as_ref(), Some(&r.moon), c.full(), c.window(), clock_x, false).draw(0, &mut r.pic, &mut over, false);
    Ok((r.pic, over, c))
}

/// The small picture of one from the user's list: as it was made, with everything that is written on it.
pub fn portrait(s: &'static Scene, look: &Look, doc: &Desk, he: bool) -> Told<Pixels> {
    fetch(s)?;
    let look = &if s.hours() { Look { day: crate::day::light(he, None), ..*look } } else { *look };
    let pics = Pics::new().map_err(said)?;
    let c = Cut::all(640);
    let (w, h) = c.full();
    let mut r = raw(&pics, s, look, &c, false)?;
    let mut over = vec![0; r.pic.len()];
    Bake::new(s, look, r.photo.as_ref(), Some(&r.moon), (w, h), c.window(), clock_x(doc), true).draw(0, &mut r.pic, &mut over, false);
    let doc = s.worn(look, doc);
    let ty = Type::new(Need::Only(&Plan::fonts(&doc))).map_err(said)?;
    let n = crate::services::now();
    let plan = Plan { ty: Rc::new(ty), doc, frame: Cut::frame(s, (w as f32, h as f32)), summit: scene::summit(&over, w), he, unit: w as f32 / 1920.0, time: (10, 42), date: noon::dates::Date { y: n.y, m: n.mo as u32, d: n.d as u32 }, tone: (scene::grade(look), s.alpha()), home: s.desk(), tint: None };
    plan.write(&mut r.pic, &over).map_err(said)?;
    Ok(Pixels { w: w as u32, h: h as u32, data: r.pic })
}

// ---------- the finished picture ----------
const HEAD: usize = 1024;
/// One for each screen with a background of ours; the main one is 0.
fn file(on: u32) -> PathBuf { folder().join(if on == 0 { "picture.bin".into() } else { format!("picture-{on:08x}.bin") }) }
/// Says exactly which picture is meant. The same words, the same picture.
pub fn key(s: &Scene, look: &Look, c: &Cut, clock_x: f32) -> String { format!("{} {}{} {:?} {:?} {} {}", s.id, look.write().trim(), if s.hours() { format!(" {:.3}", look.day) } else { String::new() }, c.whole, c.size, s.moon_first(look, clock_x), listed(s.photo()).map_or("", |l| &l.1[..16])) }
fn make(s: &'static Scene, look: &Look, c: &Cut, clock_x: f32, on: u32) -> Told<()> {
    let t0 = std::time::Instant::now();
    let mut r = raw(&Pics::new().map_err(said)?, s, look, c, false)?;
    let b = Bake::new(s, look, r.photo.as_ref(), Some(&r.moon), c.full(), c.window(), clock_x, true);
    let row = c.size.0 as usize * 4;
    let mut over = vec![0; row * 64];
    let new = file(on).with_extension("new");
    let mut f = File::create(&new).map_err(said)?;
    let (mut summit, w) = (None, c.size.0 as usize);
    for (i, all) in r.pic.chunks_mut(row * 64).enumerate() {
        let over = &mut over[..all.len()];
        b.draw(i * 64, all, over, true);
        if summit.is_none() { summit = over.chunks_exact(row).position(|r| (w / 4..w * 3 / 4).any(|x| r[x * 4 + 3] > 128)).map(|y| (c.whole.1 as usize + i * 64 + y) as f32 / c.whole.3 as f32) }
        for (k, b) in [(0, &all[..]), (1, &over[..])] { f.seek(SeekFrom::Start((HEAD + k * row * c.size.1 as usize + i * 64 * row) as u64)).and_then(|_| f.write_all(b)).map_err(said)? }
    }
    // The first words last: only a whole file has them.
    let mut head = format!("noon picture 1\n{}\n{}\n", key(s, look, c, clock_x), summit.unwrap_or(0.5)).into_bytes();
    head.resize(HEAD, b'\n');
    f.seek(SeekFrom::Start(0)).and_then(|_| f.write_all(&head)).map_err(said)?;
    drop(f);
    std::fs::rename(&new, file(on)).map_err(said)?;
    log(&format!("background {} drawn in {} ms", s.id, t0.elapsed().as_millis()));
    Ok(())
}
/// A finished picture on the disk. Opened only for the moment it is read.
pub struct Ready { pub key: String, size: (u32, u32), pub summit: f32, on: u32 }
impl Ready {
    pub fn find(key: &str, c: &Cut, on: u32) -> Option<Self> { let (_, summit) = Self::open(key, on).ok()?; Some(Self { key: key.into(), size: c.size, summit, on }) }
    fn open(key: &str, on: u32) -> Told<(File, f32)> {
        let mut f = File::open(file(on)).map_err(said)?;
        let mut b = vec![0; HEAD];
        f.read_exact(&mut b).map_err(said)?;
        let t = String::from_utf8_lossy(&b);
        let mut l = t.lines();
        if l.next() != Some("noon picture 1") || l.next() != Some(key) { return Err("another picture".into()) }
        let summit = l.next().and_then(|s| s.parse().ok()).ok_or("no summit")?;
        Ok((f, summit))
    }
    /// The whole picture without letters.
    pub fn all(&self, out: &mut [u8]) -> Told<()> { Self::open(&self.key, self.on)?.0.read_exact(out).map_err(said) }
    /// What lies above letters, in one rectangle (left, top, width, height).
    pub fn over(&self, r: (i32, i32, i32, i32)) -> Told<Vec<u8>> {
        let mut f = Self::open(&self.key, self.on)?.0;
        let (row, n) = (self.size.0 as usize * 4, r.2 as usize * 4);
        let mut out = vec![0; n * r.3 as usize];
        for (y, o) in out.chunks_exact_mut(n).enumerate() { f.seek(SeekFrom::Start((HEAD + row * (self.size.1 as usize + r.1 as usize + y) + r.0 as usize * 4) as u64)).and_then(|_| f.read_exact(o)).map_err(said)? }
        Ok(out)
    }
}
/// The user's own wallpaper needs none of this.
pub fn forget(on: u32) { let _ = std::fs::remove_file(file(on)); }

// ---------- work that takes a moment ----------
pub fn aside<T: Send + 'static>(f: impl FnOnce() -> Told<T> + Send + 'static) -> Receiver<Told<T>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let r = f();
        if com.is_ok() { unsafe { CoUninitialize() } }
        let _ = tx.send(r);
    });
    rx
}
/// Fetches what is missing, then draws the finished picture. `None`: only fetch.
pub fn prepare(s: &'static Scene, look: Look, clock_x: f32, still: Option<Cut>, on: u32) -> Receiver<Told<()>> {
    aside(move || { fetch(s)?; if own::mine(s) { own::again(s, look.near)? } still.map_or(Ok(()), |c| make(s, &look, &c, clock_x, on)) })
}
/// The same for the editor: what to draw from, in memory.
pub fn load(s: &'static Scene, l: Look, c: Cut) -> Receiver<Told<Raw>> { aside(move || { fetch(s)?; raw(&Pics::new().map_err(said)?, s, &l, &c, true) })
 }

// ---------- what the user made of it ----------
fn notes(s: &Scene) -> String { if s.is_windows() { "desk.txt".into() } else { format!("desks/{}.txt", s.id) } }
/// A background the way the user left it, or the way it comes. `now`: the arrangement on the desktop at this moment; the user's own words move along.
pub fn read(s: &'static Scene, now: &Desk) -> (Look, Desk) {
    if let Ok(t) = std::fs::read_to_string(folder().join(notes(s))) { return (Look::read(&t, s), Desk::read(&t)) }
    // From before backgrounds had an arrangement each.
    if matches!(s.id, "dawn" | "night") && let Ok(t) = std::fs::read_to_string(folder().join("desk.txt")) { return (s.look(), Desk::read(&t)) }
    (s.look(), home(s, now))
}
/// The arrangement a background comes with, and the user's own words.
pub fn home(s: &Scene, now: &Desk) -> Desk { let mut d = s.desk(); for e in now.els.iter().filter(|e| e.kind == Kind::Text) { let mut e = e.clone(); e.id = d.next; d.next += 1; d.els.push(e) } d }
pub fn write(s: &Scene, l: &Look, d: &Desk) { let _ = std::fs::create_dir_all(folder().join("desks")); keep(&notes(s), &(if s.is_windows() { String::new() } else { l.write() } + &d.write())) }
/// Everything this made, for the removal.
pub fn remove(p: &std::path::Path) {
    for f in std::fs::read_dir(p).into_iter().flatten().flatten() { let n = f.file_name(); let n = n.to_string_lossy(); if n.starts_with("picture") && (n.ends_with(".bin") || n.ends_with(".new")) { let _ = std::fs::remove_file(f.path()); } }
    for f in ["screens.txt", "screens.new", "changes.txt", "changes.new"] { let _ = std::fs::remove_file(p.join(f)); }
    for s in noon::scene::SCENES { for (d, e) in [("desks", "txt"), ("desks", "new"), ("pictures", "pack"), ("pictures", "new")] { let _ = std::fs::remove_file(p.join(d).join(format!("{}.{e}", s.id))); } }
    own::remove(p);
    for d in ["desks", "pictures"] { let _ = std::fs::remove_dir(p.join(d)); }
}
