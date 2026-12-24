//! A colour from the screen, from the shortcut to the page that shows it.
use crate::app::{Settings, folder, keep, log};
use crate::lens::{Got, Lens};
use crate::snap::Frozen;
use crate::view::Act;
use crate::win::{Ask, Ev, KEY_HUE, Notch};
use noon::hue::{Hues, text};
use noon::model::{Hud, Page, View};

#[derive(Default)]
pub struct Aim { lens: Option<Lens> }
fn copy(n: &mut Notch, c: u32, way: u8) { let ok = crate::services::copy(n.feel(), &text(c, way, true), false); let t = n.now(); n.d.kit.tone.copied = ok.then_some((way, t + 1.4)) }
impl Aim {
    pub fn on(&mut self, n: &mut Notch, set: &Settings, e: &Ev) {
        if !set.hue_key { return }
        match *e {
            Ev::Hotkey(KEY_HUE) => if self.lens.is_some() { self.end(n) } else { self.begin(n) },
            Ev::Tool(Act::Aim) => self.begin(n),
            Ev::Tool(Act::Copy(w)) => { let c = n.d.kit.tone.now; copy(n, c, w); n.again() }
            Ev::Tool(Act::Back(i)) => if let Some(c) = n.d.kit.tone.was.0.get(i as usize).copied() { n.d.kit.tone.now = c; copy(n, c, 0); n.again() },
            // Something else of ours wants the screen.
            Ev::Snap(Ask::Begin) | Ev::Hotkey(crate::win::KEY_SHOT) => self.lens = None,
            _ => {}
        }
    }
    fn begin(&mut self, n: &mut Notch) {
        self.lens = None;
        let t = n.now();
        n.m.close(t);
        // The island is not in the picture.
        n.veil(true);
        let still = Frozen::new();
        n.veil(false);
        match still.and_then(|f| Lens::open(f, n.scale())) {
            Ok(l) => { self.lens = Some(l); n.m.hud(Hud::Aim, t); n.climb(); n.again() }
            Err(e) => log(&format!("a colour from the screen: {e:?}")),
        }
    }
    fn end(&mut self, n: &mut Notch) { self.lens = None; let t = n.now(); if n.m.view == View::Hud(Hud::Aim) { n.m.close(t) } n.tidy() }
    /// Lets the glass follow the mouse, and takes the colour. Returns when it wants to be asked again.
    pub fn run(&mut self, n: &mut Notch) -> Option<f64> {
        let t = n.now();
        if let Some(l) = &mut self.lens {
            match l.run() {
                Got::Cancel => self.end(n),
                // The words go away where the mouse comes near: there may be a colour under them.
                Got::Wait => if n.m.view == View::Hud(Hud::Aim) { let (x, y) = l.mouse(); if n.within(x, y - 90) || n.within(x, y) { n.m.close(t) } },
                Got::Colour(c) => {
                    self.lens = None;
                    n.clicked();
                    let mut was = read();
                    was.add(c);
                    keep("colours.txt", &was.write());
                    n.m.visit(Page::Hue, false, t);
                    n.m.leave(t + 6.0);
                    n.d.kit.tone = crate::view::ask::Tone { now: c, was, copied: None };
                    copy(n, c, 0);
                    n.tidy();
                    n.again();
                }
            }
        }
        // It opens by itself only after a colour was taken; whoever comes back to it finds the last ones.
        if n.m.view == View::Page(Page::Hue) && n.d.kit.tone.was.0.is_empty() { let was = read(); n.d.kit.tone.now = was.0.first().copied().unwrap_or(0xff9a62); n.d.kit.tone.was = was }
        let c = n.d.kit.tone.copied?;
        if t >= c.1 { n.d.kit.tone.copied = None; n.again(); return None }
        Some(c.1 - t)
    }
}
fn read() -> Hues { Hues::read(&std::fs::read_to_string(folder().join("colours.txt")).unwrap_or_default()) }
