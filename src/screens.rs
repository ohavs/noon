//! More than one screen: which there are, what each one is called, and a background with its clock on every screen that is not the main one.
//! The main screen has its own way in `app`; here nothing moves, so what Windows is once given costs nothing afterwards.
use crate::app::{folder, keep, log};
use crate::desk::{Layer, Pic, clock_x};
use crate::picture::{self, Cut, Ready};
use noon::dates::Date;
use noon::layout::Desk;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME;
use windows::core::PCWSTR;

#[derive(Clone, PartialEq, Debug)]
pub struct Screen { /// The same as long as it is plugged in at the same place. 0 is the main one.
    pub id: u32, pub at: (i32, i32, i32, i32), pub unit: f32, pub name: (String, String) }
fn info(m: HMONITOR) -> Option<Screen> {
    unsafe {
        let mut i = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
        if !GetMonitorInfoW(m, (&raw mut i).cast()).as_bool() { return None }
        let r: RECT = i.monitorInfo.rcMonitor;
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let known = EnumDisplayDevicesW(PCWSTR(i.szDevice.as_ptr()), 0, &mut d, EDD_GET_DEVICE_INTERFACE_NAME).as_bool() && d.DeviceID[0] != 0;
        // Only a number of it is kept: which screens somebody has is nobody's business.
        let id = if known { &d.DeviceID[..] } else { &i.szDevice[..] }.iter().take_while(|c| **c != 0).fold(0x811c_9dc5u32, |h, c| (h ^ *c as u32).wrapping_mul(0x0100_0193)).max(1);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        Some(Screen { id: if (r.left, r.top) == (0, 0) { 0 } else { id }, at: (r.left, r.top, r.right - r.left, r.bottom - r.top), unit: x as f32 / 96.0, name: Default::default() })
    }
}
/// All of them, the main one first, the others from left to right; each called by where it stands.
pub fn all() -> Vec<Screen> {
    let mut v: Vec<Screen> = crate::win::screens().into_iter().filter_map(info).collect();
    v.sort_by_key(|s| (s.id != 0, s.at.0, s.at.1));
    name(&mut v);
    v
}
fn name(v: &mut [Screen]) {
    let Some(m) = v.first().map(|s| s.at) else { return };
    let side = |a: (i32, i32, i32, i32)| -> (&'static str, &'static str) {
        if a.0 + a.2 <= m.0 { ("המסך משמאל", "Left screen") } else if a.0 >= m.0 + m.2 { ("המסך מימין", "Right screen") } else if a.1 + a.3 <= m.1 { ("המסך למעלה", "Upper screen") } else { ("המסך למטה", "Lower screen") }
    };
    let names: Vec<_> = v.iter().map(|s| if s.id == 0 { ("המסך הראשי", "Main screen") } else { side(s.at) }).collect();
    for (i, s) in v.iter_mut().enumerate() {
        let (n, k) = (names.iter().filter(|n| **n == names[i]).count(), names[..=i].iter().filter(|n| **n == names[i]).count());
        s.name = if n > 1 { (format!("{} {k}", names[i].0), format!("{} {k}", names[i].1)) } else { (names[i].0.into(), names[i].1.into()) };
    }
}

/// How everything looks that all screens share.
#[derive(Clone, Copy, PartialEq)]
pub struct Style { pub he: bool, pub dye: bool, pub time: (u16, u16), pub date: Date }
/// One screen with something of ours on it. `key`: which picture; `doc`: the letters on it.
struct Side { screen: Screen, layer: Layer, key: String, doc: Desk, style: (bool, bool) }
#[derive(Default)]
pub struct Sides {
    /// What the user wants on which screen. One that is not here keeps what Windows shows.
    pub want: Vec<(u32, Pic)>, on: Vec<Side>,
    /// When to try again what did not work, and what a picture is being made for.
    pub later: Option<f64>, pub making: Option<u32>, pub minute: (u16, u16),
}
/// What has to be made before a screen can show it.
pub struct Make { pub scene: &'static noon::scene::Scene, pub look: noon::scene::Look, pub clock_x: f32, pub cut: Cut, pub on: u32 }
const FILE: &str = "screens.txt";
impl Sides {
    pub fn read() -> Self {
        let t = std::fs::read_to_string(folder().join(FILE)).unwrap_or_default();
        Self { want: t.lines().filter_map(|l| l.split_once(' ')).filter_map(|(id, p)| Some((u32::from_str_radix(id, 16).ok()?, Pic::read(p)?))).collect(), ..Self::default() }
    }
    fn write(&self) { keep(FILE, &self.want.iter().map(|(id, p)| format!("{id:08x} {}\n", p.word())).collect::<String>()) }
    pub fn pic(&self, id: u32) -> Option<Pic> { self.want.iter().find(|w| w.0 == id).map(|w| w.1) }
    /// Chooses for one screen, or gives it back to Windows.
    pub fn choose(&mut self, id: u32, pic: Option<Pic>) {
        self.want.retain(|w| w.0 != id);
        match pic { Some(p) => self.want.push((id, p)), None => picture::forget(id) }
        self.later = None;
        self.write();
    }
    /// A picture of the user's own is no more.
    pub fn lost(&mut self, id: &str) { let n = self.want.len(); self.want.retain(|w| !matches!(w.1, Pic::Scene(s) if s == id)); if n != self.want.len() { self.write() } }
    pub fn busy(&self) -> bool { self.making.is_some() }
    pub fn hours(&self) -> bool { self.want.iter().any(|w| w.1.scene().is_some_and(|s| s.hours())) }
    pub fn gone(&self) -> bool { self.on.iter().any(|s| s.layer.gone()) }
    /// Brings every other screen up to date. `anew`: Windows lost what it was given. Returns a picture that has to be made first; until then what is there stays.
    pub fn show(&mut self, now: f64, style: &Style, anew: bool, dock: &Desk) -> Option<Make> {
        if self.want.is_empty() && self.on.is_empty() { return None }
        // At the start of Windows its desktop may not be there yet; the main screen hears when it is.
        if crate::desk::find_place().is_none() { return None }
        let screens = all();
        let mut old = std::mem::take(&mut self.on);
        self.later = None;
        let mut first = None;
        for s in screens.into_iter().filter(|s| s.id != 0) {
            let Some(pic) = self.pic(s.id) else { continue };
            let (mut look, doc) = picture::read(pic.any(), dock);
            if pic.scene().is_some_and(|s| s.hours()) { look.day = crate::day::light(style.he, None) }
            let worn = pic.scene().map_or_else(|| doc.clone(), |s| s.worn(&look, &doc));
            let size = (s.at.2 as f32, s.at.3 as f32);
            let x = clock_x(&doc);
            let cut = pic.scene().map(|p| Cut::of(&Cut::frame(p, size)));
            let key = match (pic.scene(), &cut) { (Some(p), Some(c)) => picture::key(p, &look, c, x), _ => "own".into() };
            let was = old.iter().position(|o| o.screen.id == s.id).map(|i| old.swap_remove(i));
            let mut was = match was {
                Some(mut o) if !anew && o.key == key && o.screen == s && o.style == (style.he, style.dye) && !o.layer.gone() => {
                    if o.doc != worn { o.doc = worn.clone(); o.layer.plan().doc = worn; }
                    o.time(style);
                    self.on.push(o);
                    continue;
                }
                o => o,
            };
            let mut ready = None;
            if let (Some(p), Some(c)) = (pic.scene(), cut) {
                match Ready::find(&key, &c, s.id) {
                    Some(r) => ready = Some((p, look, r)),
                    None => {
                        if first.is_none() && self.making.is_none() { first = Some(Make { scene: p, look, clock_x: x, cut: c, on: s.id }) }
                        // The picture that is there goes on until then, on the same screen.
                        if let Some(o) = was.take().filter(|o| o.screen == s && !anew && !o.layer.gone()) { self.on.push(o) }
                        continue;
                    }
                }
            }
            match Layer::still(ready, (POINT { x: s.at.0, y: s.at.1 }, size), s.unit, worn.clone(), style.he, style.time, style.date, (style.dye, None), now) {
                Ok(layer) => {
                    log("another screen has its background");
                    if let Some(o) = was.take() { o.layer.leave(&layer) }
                    self.on.push(Side { screen: s, layer, key, doc: worn, style: (style.he, style.dye) });
                }
                Err(e) => { log(&format!("another screen: {e:?}")); picture::forget(s.id); self.later = Some(now + 60.0) }
            }
        }
        first
    }
    /// The minute that begins now.
    pub fn time(&mut self, style: &Style) { for s in &mut self.on { s.time(style) } }
}
impl Side {
    fn time(&mut self, style: &Style) { let p = self.layer.plan(); (p.time, p.date) = (style.time, style.date); if let Err(e) = self.layer.refresh() { log(&format!("another screen: {e:?}")) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screens_are_called_by_where_they_stand() {
        let s = |id, x, y| Screen { id, at: (x, y, 1920, 1080), unit: 1.0, name: Default::default() };
        let mut v = vec![s(0, 0, 0), s(5, -1920, 100), s(6, 1920, 0), s(7, 3840, 0), s(8, 300, -1080), s(9, 0, 1080)];
        name(&mut v);
        let n: Vec<_> = v.iter().map(|s| s.name.1.as_str()).collect();
        assert_eq!(n, ["Main screen", "Left screen", "Right screen 1", "Right screen 2", "Upper screen", "Lower screen"]);
    }
}
