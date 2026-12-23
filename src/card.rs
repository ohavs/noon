//! One small window that asks one question, in the look of the notch: install, update, or remove.
use crate::gfx::*;
use crate::win::Canvas;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
use noon::motion::{SOFT, progress};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, Copy)]
enum In { Move(f32, f32), Down(f32, f32), Up, Key(u16), Close, Paint }
thread_local! { static IN: RefCell<Vec<In>> = const { RefCell::new(Vec::new()) } }
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let note = |i| IN.with(|v| v.borrow_mut().push(i));
    let (x, y) = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
    match m {
        WM_MOUSEMOVE => note(In::Move(x, y)),
        WM_LBUTTONDOWN => note(In::Down(x, y)),
        WM_LBUTTONUP => note(In::Up),
        WM_KEYDOWN => note(In::Key(wp.0 as u16)),
        WM_CLOSE => note(In::Close),
        WM_SETFOCUS | WM_DISPLAYCHANGE => note(In::Paint),
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

pub struct Ask<'a> { pub he: bool, pub title: &'a str, pub lines: [&'a str; 2], pub toggle: &'a str, pub on: bool, pub yes: &'a str, pub no: &'a str }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer { Yes(bool), No, Closed }
#[derive(Clone, Copy, PartialEq)]
enum Part { Yes, No, Toggle, Close }

const W: f32 = 400.0;
const H: f32 = 366.0;
const M: f32 = 40.0;
const GREEN: Rgba = hex(0x5fd08a, 1.0);

fn paint(g: &mut Gfx, a: &Ask, art: &[windows::Win32::Graphics::Direct2D::ID2D1Bitmap1; 2], s: f32, t: f64, on: f32, hover: Option<Part>, down: Option<Part>, hits: &mut Vec<(Part, [f32; 4])>) {
    hits.clear();
    let k = SOFT.at(progress(t, 0.0, 0.0, 0.5));
    g.set(scale_at(0.94 + 0.06 * k, W / 2.0, H / 2.0) * shift(M, M) * scale_at(s, 0.0, 0.0));
    g.alpha = k.min(1.0);
    // Many faint tiles, each a little smaller and darker than the last, so that no edge shows on a bright wallpaper.
    for i in 0..26 {
        let (grow, near) = (27.0 - i as f32, i as f32 / 25.0);
        g.tile(-grow, 6.0 + 6.0 * (1.0 - near) - grow, W + 2.0 * grow, H + 2.0 * grow, 36.0 + grow, [0.0, 0.0, 0.0, 0.004 + 0.019 * near]);
    }
    g.tile(0.0, 0.0, W, H, 36.0, BODY);
    g.clip(20.0, 1.0, W - 40.0, 150.0, |g| g.glow(W / 2.0, -20.0, 190.0, 150.0, hex(0xff9a62, 0.30)));
    g.frame(0.5, 0.5, W - 1.0, H - 1.0, 35.0, 1.0, white(0.10));
    let start = if a.he { W - 30.0 } else { 30.0 };
    let side = if a.he { At::Right } else { At::Left };
    g.image(&art[0], W / 2.0 - 36.0, 32.0, 72.0, 72.0);
    // Without a title the word itself is the title.
    if a.title.is_empty() { g.image(&art[1], W / 2.0 - 62.0, 121.0, 124.0, 28.8) } else { g.text(a.title, W / 2.0, 136.0, 25.0, 700, INK, At::Mid, W - 40.0); }
    for (i, l) in a.lines.iter().enumerate() { g.text(l, W / 2.0, 169.0 + i as f32 * 21.0, 14.5, 400, MUTE, At::Mid, W - 40.0); }
    // The one choice.
    let y = 222.0;
    g.bar(20.0, y, W - 40.0, 50.0, 17.0, white(if hover == Some(Part::Toggle) { 0.11 } else { 0.07 }));
    g.text(a.toggle, if a.he { start - 6.0 } else { start + 6.0 }, y + 25.0, 14.5, 600, INK, side, W - 140.0);
    let x = if a.he { 34.0 } else { W - 34.0 - 44.0 };
    g.bar(x, y + 12.0, 44.0, 26.0, 13.0, white(0.2));
    g.bar(x, y + 12.0, 44.0, 26.0, 13.0, fade(GREEN, on));
    let k = if a.he { 1.0 - on } else { on };
    g.dot(x + 13.0 + 18.0 * k, y + 25.0, 10.0, WHITE);
    hits.push((Part::Toggle, [20.0, y, W - 40.0, 50.0]));
    // Yes is at the reading start, where the eye already is.
    let y = 292.0;
    let (wy, wn) = (222.0, W - 40.0 - 222.0 - 10.0);
    let (xy, xn) = if a.he { (W - 20.0 - wy, 20.0) } else { (20.0, W - 20.0 - wn) };
    let press = |p: Part| if down == Some(p) && hover == Some(p) { 1.5 } else { 0.0 };
    let d = press(Part::Yes);
    g.bar(xy + d, y + d, wy - 2.0 * d, 54.0 - 2.0 * d, 20.0, if hover == Some(Part::Yes) { WHITE } else { hex(0xf0f1f4, 1.0) });
    g.text(a.yes, xy + wy / 2.0, y + 27.0, 16.0, 700, hex(0x0c0d11, 1.0), At::Mid, wy - 20.0);
    let d = press(Part::No);
    g.bar(xn + d, y + d, wn - 2.0 * d, 54.0 - 2.0 * d, 20.0, white(if hover == Some(Part::No) { 0.18 } else { 0.11 }));
    g.text(a.no, xn + wn / 2.0, y + 27.0, 14.5, 600, INK, At::Mid, wn - 12.0);
    hits.push((Part::Yes, [xy, y, wy, 54.0]));
    hits.push((Part::No, [xn, y, wn, 54.0]));
    let x = if a.he { 18.0 } else { W - 18.0 - 32.0 };
    if hover == Some(Part::Close) { g.dot(x + 16.0, 34.0, 16.0, white(0.12)) }
    g.icon("x", x + 8.0, 26.0, 16.0, MUTE, false);
    hits.push((Part::Close, [x, 18.0, 32.0, 32.0]));
    g.alpha = 1.0;
}

/// Shows the card and waits for an answer.
pub fn ask(a: &Ask) -> Result<Answer> {
    unsafe {
        let mut g = Gfx::new(Rc::new(Device::new()?), a.he)?;
        let s = GetDpiForSystem() as f32 / 96.0;
        let (w, h) = (((W + 2.0 * M) * s) as u32, ((H + 2.0 * M) * s) as u32);
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, lpszClassName: w!("NoonCard"), ..Default::default() });
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w as i32) / 2, (GetSystemMetrics(SM_CYSCREEN) - h as i32) / 2);
        let c = Canvas::new(&g, w, h, false, |ex| CreateWindowExW(ex | WS_EX_APPWINDOW, w!("NoonCard"), w!("Noon"), WS_POPUP, x, y, w as i32, h as i32, None, None, Some(inst), None))?;
        let art = [g.bitmap(&g.dev.decode(include_bytes!("../assets/icon.png"), (72.0 * s) as u32 * 2)?)?, g.bitmap(&g.dev.decode(include_bytes!("../assets/word.png"), (124.0 * s) as u32 * 2)?)?];
        IN.with(|v| v.borrow_mut().clear());
        let t0 = Instant::now();
        let (mut on, mut knob, mut hover, mut down, mut hits, mut last, mut dirty) = (a.on, a.on as u8 as f32, None, None, Vec::new(), 0.0, true);
        let mut draw = |t: f64, knob: f32, hover, down, hits: &mut Vec<_>| c.show(&mut g, |g| paint(g, a, &art, s, t, knob, hover, down, hits));
        draw(0.0, knob, hover, down, &mut hits)?;
        let _ = ShowWindow(c.hwnd, SW_SHOW);
        let _ = SetForegroundWindow(c.hwnd);
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
            for e in IN.with(|v| std::mem::take(&mut *v.borrow_mut())) {
                let find = |x: f32, y: f32| { let (x, y) = (x / s - M, y / s - M); hits.iter().find(|h| x >= h.1[0] && x < h.1[0] + h.1[2] && y >= h.1[1] && y < h.1[1] + h.1[3]).map(|h| h.0) };
                let mut hit = None;
                match e {
                    In::Move(x, y) => { let n = find(x, y); dirty |= n != hover; hover = n }
                    In::Down(x, y) => { (hover, down, dirty) = (find(x, y), find(x, y), true); if down.is_none() { SendMessageW(c.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), None); } }
                    In::Up => { if down == hover { hit = down } (down, dirty) = (None, true) }
                    In::Key(k) => match VIRTUAL_KEY(k) { VK_RETURN => hit = Some(Part::Yes), VK_ESCAPE => hit = Some(Part::Close), VK_SPACE => hit = Some(Part::Toggle), _ => {} },
                    In::Close => hit = Some(Part::Close),
                    In::Paint => dirty = true,
                }
                match hit { Some(Part::Yes) => return Ok(Answer::Yes(on)), Some(Part::No) => return Ok(Answer::No), Some(Part::Close) => return Ok(Answer::Closed), Some(Part::Toggle) => (on, dirty) = (!on, true), None => {} }
            }
            let t = t0.elapsed().as_secs_f64();
            let goal = on as u8 as f32;
            knob += (goal - knob) * (1.0 - (-(t - last).min(0.05) as f32 / 0.05).exp());
            if (goal - knob).abs() < 0.004 { knob = goal }
            last = t;
            if dirty || t < 0.6 || knob != goal { dirty = false; draw(t, knob, hover, down, &mut hits)?; std::thread::sleep(std::time::Duration::from_millis(4)) } else { let _ = WaitMessage(); last = t0.elapsed().as_secs_f64() }
        }
    }
}
