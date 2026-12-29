//! Pictures of the user's own as backgrounds. The heavy part, finding out what is near and what is far, runs in a second Noon
//! that lives for a few seconds and takes all its memory with it. It says on its output how far it is.
use crate::app::{folder, log};
use crate::desk::{Plan, wallpaper};
use crate::gfx::{Need, Pics, Pixels, Type};
use crate::picture::{Cut, FROM};
use crate::update;
use noon::depth::{self, Weights};
use noon::front::{Cutter, Deep, Place};
use noon::layout::Desk;
use noon::scene::{self, Bake, Look, Of, Photo, Scene, Sheet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{PCWSTR, w};

type Told<T> = std::result::Result<T, String>;
fn said(e: impl std::fmt::Debug) -> String { format!("{e:?}") }

/// What tells near from far: Depth Anything V2 (small), as half numbers. Fetched once, when the first picture is chosen.
const NAMES: &str = include_str!("../assets/depth.txt");
const SIZE: usize = 49_421_698;
const SUM: &str = "bebe82fc060acd59e21080d564f35c9e2f2842befb11616046c5eccbd25a7bdd";
/// As many as anyone would look through.
pub const MOST: usize = 12;

// ---------- what is kept ----------
fn home() -> PathBuf { folder().join("pictures") }
fn at(id: &str, end: &str) -> PathBuf { home().join(format!("{id}.{end}")) }
/// What is known of one: where its clock belongs, and how near the front is that lies in its file now.
struct Note { place: Place, cut: f32 }
impl Note {
    fn read(id: &str) -> Option<Self> {
        let t = std::fs::read_to_string(at(id, "txt")).ok()?;
        let v: Vec<f32> = t.strip_prefix("my picture 1\n")?.split_whitespace().map_while(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
        let [x, y, s, cut, light, now] = v[..] else { return None };
        Some(Self { place: Place { x, y, s, cut, light }, cut: now })
    }
    fn write(&self, id: &str) -> Told<()> { let p = &self.place; whole(&at(id, "txt"), format!("my picture 1\n{} {} {} {} {} {}\n", p.x, p.y, p.s, p.cut, p.light, self.cut).as_bytes()) }
}
/// Never leaves half a file.
fn whole(p: &Path, b: &[u8]) -> Told<()> { let t = p.with_extension("new"); std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, p)).map_err(said) }
/// Makes everything that is kept known. Before anything asks for a background by its name.
pub fn gather() {
    let Ok(d) = std::fs::read_dir(home()) else { return };
    // First the list the user made, in its order: what is in it is not one more picture.
    let list = List::read();
    for (n, of) in &list.0 { if let Some(s) = List::one(*n, of) { scene::keep(s) } }
    for n in d.flatten().filter_map(|f| f.file_name().to_str()?.strip_prefix("my")?.strip_suffix(".txt")?.parse().ok()).filter(|n| !list.0.iter().any(|l| l.0 == *n)) { let id = format!("my{n}"); if at(&id, "pack").exists() && let Some(k) = Note::read(&id) { scene::adopt(n, &k.place); } }
}

/// The list the user made, as it is on the disk: the number of each, and what it is made of; `-` for a picture of the user's own, which it has a copy of.
struct List(Vec<(u32, String)>);
impl List {
    const FILE: &str = "kept.list";
    fn read() -> Self { Self(std::fs::read_to_string(home().join(Self::FILE)).unwrap_or_default().lines().filter_map(|l| l.split_once(' ')).filter_map(|(n, of)| Some((n.parse().ok()?, of.trim().to_string()))).collect()) }
    fn write(&self) -> Told<()> { whole(&home().join(Self::FILE), self.0.iter().map(|(n, of)| format!("{n} {of}\n")).collect::<String>().as_bytes()) }
    fn one(n: u32, of: &str) -> Option<&'static Scene> {
        if of != "-" { return scene::SCENES.iter().find(|s| s.id == of).map(|s| scene::copy(n, Of::Ours(s))) }
        let id = format!("my{n}");
        if at(&id, "pack").exists() { Note::read(&id).map(|k| scene::copy(n, Of::Own(&k.place))) } else { None }
    }
}
/// As many as there can be in it.
pub const LONG: usize = 40;
/// Puts a background into the user's list the way it is now, with its clock and everything on it. It is known only when all of it is there.
pub fn keep(s: &'static Scene, look: Look, doc: Desk, he: bool) -> Receiver<Told<&'static Scene>> {
    crate::picture::aside(move || {
        if s.is_windows() { return Err("the wallpaper of Windows is not ours to keep".into()) }
        if scene::kept().len() >= LONG { return Err("there are enough of them already".into()) }
        std::fs::create_dir_all(home()).map_err(said)?;
        let n = number()?;
        let (id, of) = (format!("my{n}"), if mine(s) { "-" } else { s.photo() });
        let r = (|| {
            if of == "-" { for e in ["pack", "deep", "txt"] { std::fs::copy(at(s.id, e), at(&id, e)).map_err(said)?; } }
            let k = List::one(n, of).ok_or("what it is made of is gone")?;
            if of == "-" { again(k, look.near)? }
            draw(k, &look, &doc, he)?;
            crate::picture::write(k, &look, &doc);
            let mut l = List::read();
            l.0.push((n, of.into()));
            l.write()?;
            Ok(k)
        })();
        match r { Ok(k) => scene::keep(k), _ => drop(&id) }
        r
    })
}
/// Its small picture again, after it was changed.
pub fn redraw(s: &'static Scene, look: Look, doc: Desk, he: bool) -> Receiver<Told<&'static Scene>> { crate::picture::aside(move || { if mine(s) { again(s, look.near)? } draw(s, &look, &doc, he).map(|_| s) }) }
fn draw(s: &'static Scene, look: &Look, doc: &Desk, he: bool) -> Told<()> { let p = crate::picture::portrait(s, look, doc, he)?; whole(&at(s.id, "jpg"), &Pics::new().and_then(|k| k.jpg(&p, 0.88)).map_err(said)?) }
/// A number for one more. None is ever given twice.
fn number() -> Told<u32> {
    let count = home().join("my.count");
    let n = scene::mine().iter().chain(&scene::kept()).filter_map(|s| s.id[2..].parse::<u32>().ok()).max().unwrap_or(0).max(std::fs::read_to_string(&count).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)) + 1;
    whole(&count, n.to_string().as_bytes())?;
    Ok(n)
}
pub fn mine(s: &Scene) -> bool { s.group == scene::Group::Mine }
/// How near the front is that lies in the file.
pub fn cut(s: &Scene) -> f32 { Note::read(s.id).map_or(f32::NAN, |n| n.cut) }
pub fn fits(s: &Scene, near: f32) -> bool { (cut(s) - near).abs() < 0.0006 && at(s.id, "pack").exists() }
/// Whether what tells near from far is on this computer already.
pub fn met() -> bool { std::fs::metadata(home().join("depth.bin")).is_ok_and(|m| m.len() == SIZE as u64) }
pub fn small(id: &str) -> Option<Vec<u8>> { std::fs::read(at(id, "jpg")).ok() }
/// How near everything is in it.
pub fn deep(id: &str) -> Told<Deep> {
    let b = std::fs::read(at(id, "deep")).map_err(said)?;
    let n = |i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) as usize;
    let (w, h) = (n(0), n(4));
    if w == 0 || h == 0 || b.len() != 8 + w * h { return Err("the depth is damaged".into()) }
    Ok(Deep { w, h, z: b[8..].to_vec() })
}
/// Takes one away for good. The user's file itself was never touched.
pub fn drop(id: &str) { scene::forget(id); let mut l = List::read(); if let Some(i) = l.0.iter().position(|l| id.strip_prefix("my") == Some(&l.0.to_string())) { l.0.remove(i); let _ = l.write(); } for e in ["pack", "deep", "jpg", "txt", "new"] { let _ = std::fs::remove_file(at(id, e)); } let _ = std::fs::remove_file(folder().join("desks").join(format!("{id}.txt"))); }
/// Everything of this kind, for the removal of Noon.
pub fn remove(p: &Path) {
    for (d, ends) in [("pictures", &["pack", "deep", "jpg", "txt", "new"][..]), ("desks", &["txt", "new"])] {
        for f in std::fs::read_dir(p.join(d)).into_iter().flatten().flatten() { let n = f.file_name(); let n = n.to_string_lossy(); if n.strip_prefix("my").and_then(|n| n.split_once('.')).is_some_and(|(n, e)| n.parse::<u32>().is_ok() && ends.contains(&e)) { let _ = std::fs::remove_file(f.path()); } }
    }
    for f in ["depth.bin", "depth.new", "my.count", "my.follow", "my.new", "kept.list", "kept.new"] { let _ = std::fs::remove_file(p.join("pictures").join(f)); }
}

/// Which picture Windows shows now. Its place alone is not enough: when Windows changes it by itself, the next one often lies in the same file.
pub fn shown() -> String {
    let p = wallpaper();
    let m = std::fs::metadata(&p).ok();
    format!("{p}|{}|{}", m.as_ref().map_or(0, |m| m.len()), m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis()))
}
/// The one that was made of Windows' own wallpaper by itself, and of which picture.
pub fn followed() -> Option<(&'static Scene, String)> { let t = std::fs::read_to_string(home().join("my.follow")).ok()?; let (id, of) = t.split_once('\n')?; Some((scene::scene(id).filter(|s| mine(s))?, of.to_string())) }
pub fn follow(s: &Scene, of: &str) { let _ = whole(&home().join("my.follow"), format!("{}\n{of}", s.id).as_bytes()); }

// ---------- asking the second one ----------
#[derive(Clone, PartialEq)]
pub enum Step { Choosing, Fetching(u8), Looking, Done(&'static Scene), Nothing, Bad(String) }
/// What to make a background of.
#[derive(Clone, Copy, PartialEq)]
pub enum Take { Ask, /// The wallpaper of Windows once more, because it changed. Goes even when there are many already.
    Follow }
fn second(a: &[&str]) -> Told<std::process::Child> {
    let c = Command::new(std::env::current_exe().map_err(said)?).arg("--own").args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(said)?;
    // Its window for choosing a file may come to the front.
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    Ok(c)
}
/// A new one. Everything on the way is told; the last word is that it is done, or why not.
pub fn add(t: Take) -> Receiver<Step> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut last = Step::Bad("it stopped".into());
        let r = (|| -> Told<()> {
            let mut c = second(match t { Take::Ask => &["new", "ask"], Take::Follow => &["new", "desktop", "one-more"] })?;
            for l in BufReader::new(c.stdout.take().ok_or("no output")?).lines().map_while(|l| l.ok()) {
                let (k, v) = l.split_once(' ').unwrap_or((&l, ""));
                let step = match k {
                    "choosing" => Step::Choosing, "fetching" => Step::Fetching(v.parse().unwrap_or(0)), "looking" => Step::Looking, "nothing" => Step::Nothing, "bad" => Step::Bad(v.into()),
                    "done" => match v.parse::<u32>().ok().and_then(|n| Some(scene::adopt(n, &Note::read(&format!("my{n}"))?.place))) { Some(s) => Step::Done(s), None => Step::Bad("it is not there".into()) },
                    _ => continue,
                };
                if matches!(step, Step::Done(_) | Step::Nothing | Step::Bad(_)) { last = step } else { let _ = tx.send(step); }
            }
            let _ = c.wait();
            Ok(())
        })();
        if let Err(e) = r { last = Step::Bad(e) }
        if let Step::Bad(e) = &last { log(&format!("own picture: {e}")) }
        let _ = tx.send(last);
        crate::services::wake();
    });
    rx
}
/// The front again, for a clock that stands nearer or further. Waits until it is done.
pub fn again(s: &Scene, near: f32) -> Told<()> {
    if fits(s, near) { return Ok(()) }
    let mut c = second(&["cut", &s.id[2..], &near.to_string()])?;
    let mut bad = String::new();
    for l in BufReader::new(c.stdout.take().ok_or("no output")?).lines().map_while(|l| l.ok()) { if let Some(e) = l.strip_prefix("bad ") { bad = e.into() } }
    let _ = c.wait();
    if fits(s, near) { Ok(()) } else { Err(if bad.is_empty() { "it stopped".into() } else { bad }) }
}

// ---------- the second one ----------
fn say(s: &str) { let mut o = std::io::stdout(); let _ = writeln!(o, "{s}"); let _ = o.flush(); }
/// `new ask`, `new desktop`, `new FILE`, or `cut NUMBER NEAR`.
pub fn work(a: &[String], he: bool) {
    let word = |i: usize| a.get(i).map_or("", |s| s.as_str());
    let r = match word(0) {
        "new" => (|| { let Some(p) = (match word(1) { "ask" => { say("choosing"); ask(he)? } "desktop" => Some(wallpaper()).filter(|p| !p.is_empty()), p => Some(p.to_string()) }) else { return Ok("nothing".to_string()) }; make(&p, he, word(2) == "one-more").map(|n| format!("done {n}")) })(),
        "cut" => match (word(1).parse(), word(2).parse()) { (Ok(n), Ok(c)) => recut(n, c).map(|_| format!("done {n}")), _ => Err("not a number".into()) },
        _ => Err("nothing to do".into()),
    };
    say(&r.unwrap_or_else(|e| { log(&format!("own picture: {e}")); format!("bad {}", e.replace(['\n', '\r'], " ")) }));
}
fn ask(he: bool) -> Told<Option<String>> {
    // For tries without anyone at the window.
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var("NOON_OWN") { return Ok(Some(p).filter(|p| !p.is_empty())) }
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(said)?;
        let kinds = [COMDLG_FILTERSPEC { pszName: if he { w!("תמונות") } else { w!("Pictures") }, pszSpec: w!("*.jpg;*.jpeg;*.jfif;*.png;*.webp;*.heic;*.heif;*.avif;*.bmp;*.tif;*.tiff") }];
        let _ = d.SetFileTypes(&kinds);
        let _ = d.SetTitle(if he { w!("תמונה לרקע") } else { w!("A picture for the background") });
        if let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) { let _ = d.SetDefaultFolder(&f); }
        let o = d.GetOptions().map_err(said)?;
        let _ = d.SetOptions(o | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT);
        // Pressing Cancel is not a mistake.
        if d.Show(None::<HWND>).is_err() { return Ok(None) }
        let p = d.GetResult().and_then(|i| i.GetDisplayName(SIGDN_FILESYSPATH)).map_err(said)?;
        let s = p.to_string().map_err(said);
        CoTaskMemFree(Some(p.0.cast()));
        s.map(Some)
    }
}
fn weights() -> Told<Vec<u8>> {
    let p = home().join("depth.bin");
    if let Ok(b) = std::fs::read(&p) { if b.len() == SIZE && update::sha256(&b) == SUM { return Ok(b) } let _ = std::fs::remove_file(&p); }
    #[cfg(debug_assertions)]
    let from = std::env::var("NOON_PACKS").unwrap_or(FROM.into());
    #[cfg(not(debug_assertions))]
    let from = FROM;
    let (mut b, mut told) = (Vec::with_capacity(SIZE), 0);
    say("fetching 0");
    update::pull(&format!("{from}depth.bin"), SIZE, &mut |part| { b.extend_from_slice(part); let n = b.len() * 100 / SIZE; if n > told { told = n; say(&format!("fetching {n}")) } })?;
    if b.len() != SIZE || update::sha256(&b) != SUM { return Err("the download is damaged".into()) }
    whole(&p, &b)?;
    Ok(b)
}
/// All processors but one, and after everything else that wants them.
fn cores() -> usize { std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 8) }
fn sheet(p: Pixels) -> Sheet { Sheet { w: p.w as usize, h: p.h as usize, n: 4, data: p.data } }
/// How wide the front is cut: fine enough for a very large screen, when the picture itself is.
fn width(pic: u32) -> u32 { if pic >= 2400 { 2400 } else { 1600 } }

fn make(path: &str, he: bool, more: bool) -> Told<u32> {
    std::fs::create_dir_all(home()).map_err(said)?;
    let pics = Pics::new().map_err(said)?;
    if !more && scene::mine().len() >= MOST { return Err("there are enough of them already".into()) }
    // First whether it is a picture at all: before anything large is fetched for it.
    let mut from = (0, 0);
    let pic = pics.upright(path, |w, h| {
        if w < 320 || h < 180 { return Err("the picture is too small".into()) }
        from = (w, h);
        // As wide as a screen is; of a high picture the part a little above its middle, where things usually are.
        let cw = w.min(h * 16 / 9);
        let pw = cw.clamp(1600, 3840) / 16 * 16;
        let (ph, k) = (pw * 9 / 16, pw as f32 / cw as f32);
        let full = ((w as f32 * k).round().max(pw as f32) as u32, (h as f32 * k).round().max(ph as f32) as u32);
        Ok((full, ((full.0 - pw) / 2, ((full.1 - ph) as f32 * if h > w { 0.4 } else { 0.5 }) as u32, pw, ph)))
    })?;
    let pw = pic.w;
    let raw = weights()?;
    say("looking");
    unsafe { let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); }
    let t = std::time::Instant::now();
    let photo = pics.jpg(&pic, 0.9).map_err(said)?;
    let bw = width(pw) as usize;
    let base = if bw == pw as usize { sheet(pic) } else { let s = sheet(pic); let b = s.small(bw, bw * 9 / 16); drop_now(s); b };
    let d = depth::of(&base, &Weights::new(&raw, NAMES), cores());
    drop_now(raw);
    let c = Cutter::new(&base, &d);
    let place = c.place();
    let n = number()?;
    let id = format!("my{n}");
    let mut z = [c.near.w as u32, c.near.h as u32].map(u32::to_le_bytes).concat();
    z.extend(&c.near.z);
    whole(&at(&id, "deep"), &z)?;
    let (plate, mask) = pack(&pics, &id, &photo, &c, place.cut)?;
    let s = scene::adopt(n, &place);
    whole(&at(&id, "jpg"), &pics.jpg(&portrait(s, &base, plate, mask, he)?, 0.86).map_err(said)?)?;
    // Last of all: only a whole one is known.
    Note { place, cut: s.look().near }.write(&id)?;
    log(&format!("own picture {id}: {}x{}, made in {} ms, {place:?}", from.0, from.1, t.elapsed().as_millis()));
    Ok(n)
}
fn drop_now<T>(_: T) {}
/// Cuts the front and puts everything into one file, the way every background is kept.
fn pack(pics: &Pics, id: &str, photo: &[u8], c: &Cutter, near: f32) -> Told<(Sheet, Sheet)> {
    let mask = c.front(near);
    let plate = c.plate(&mask);
    let plate = plate.small(1600.min(plate.w), 900.min(plate.h));
    let a = pics.jpg(&Pixels { w: plate.w as u32, h: plate.h as u32, data: plate.data.clone() }, 0.86).map_err(said)?;
    let b = pics.grey(mask.w as u32, mask.h as u32, &mask.data).map_err(said)?;
    let mut all = b"NOON1\n".to_vec();
    for p in [photo, &a, &b] { all.extend((p.len() as u32).to_le_bytes()) }
    for p in [photo, &a, &b] { all.extend(p) }
    whole(&at(id, "pack"), &all)?;
    Ok((plate, mask))
}
fn recut(n: u32, near: f32) -> Told<()> {
    let id = format!("my{n}");
    let mut note = Note::read(&id).ok_or("no such picture")?;
    let near = near.clamp(0.0, 1.0);
    unsafe { let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); }
    let t = std::time::Instant::now();
    let pics = Pics::new().map_err(said)?;
    let b = std::fs::read(at(&id, "pack")).map_err(said)?;
    let photo = crate::picture::first(&b)?;
    let (w, _) = pics.size(photo).map_err(said)?;
    let base = sheet(pics.decode(photo, width(w)).map_err(said)?);
    pack(&pics, &id, photo, &Cutter::again(&base, deep(&id)?), near)?;
    note.cut = near;
    note.write(&id)?;
    log(&format!("own picture {id}: cut at {near:.3} in {} ms", t.elapsed().as_millis()));
    Ok(())
}
/// The small picture of it to choose from, clock and all.
fn portrait(s: &'static Scene, base: &Sheet, plate: Sheet, mask: Sheet, he: bool) -> Told<Pixels> {
    let (w, h) = (640usize, 360usize);
    let mut all = base.small(w, h).data;
    let mut over = vec![0; all.len()];
    let photo = Photo::new(plate, mask);
    Bake::new(s, &s.look(), Some(&photo), None, (w, h), (0, 0, w, h), 0.5, true).draw(0, &mut all, &mut over, false);
    let ty = Type::new(Need::Only(&["poster", "gs"])).map_err(said)?;
    let mut doc = s.desk();
    doc.els.retain(|e| e.kind == noon::layout::Kind::Clock);
    let plan = Plan { ty: Rc::new(ty), doc, frame: Cut::frame(s, (w as f32, h as f32)), summit: 0.4, he, unit: w as f32 / 1920.0, time: (10, 42), date: noon::dates::Date { y: 2026, m: 1, d: 1 }, tone: ([1.0; 3], 1.0), home: Desk::default(), tint: None };
    plan.write(&mut all, &over).map_err(said)?;
    Ok(Pixels { w: w as u32, h: h as u32, data: all })
}
#[allow(unused)]
const _: PCWSTR = PCWSTR::null();
