//! The notch as a living window: one window that is only seen, one that is only felt, and a loop that sleeps whenever nothing moves.
use crate::ears::{Ears, Say};
use crate::gfx::*;
use crate::light::{Do, Light};
use crate::listen::Listen;
use crate::services::{self, Audio, News, Order, Post};
use crate::view::{self, Act, Data, Hit, Media};
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
use noon::dates::Date;
use noon::model::*;
use noon::motion::Spring;
use noon::raster::{Raster, lay};
use noon::shape;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result, w};

pub const TRAY: u32 = WM_APP + 2;
/// Sent by a second start of the program: the one that runs opens its settings.
pub const SHOW: u32 = WM_APP + 3;
const LOST: u32 = WM_APP + 4;
/// Windows lost what we painted on the desktop. Said by another thread.
pub fn lost() { unsafe { let _ = PostMessageW(Some(HWND(services::UI.load(std::sync::atomic::Ordering::Relaxed) as _)), LOST, WPARAM(0), LPARAM(0)); } }

/// What the window procedure saw. It only notes things down; the loop acts on them, so nothing ever runs twice at once.
#[derive(Clone, Copy, Debug)]
pub enum Ev { Move(i32, i32), Leave, Down, Up, Wheel(f32, bool), Beat, Near, Power, Screen, Tray, Hotkey(i32), Colors, Lost, Update, Settings, Quit, /// Somebody is back at the computer while the clock is on the whole screen.
    Awake, /// Whatever is not written down yet: it may be too late in a moment.
    Keep, Clip, Snap(Ask),
    /// The pages that can be left out: something pressed there, something pulled off, how loud a program shall be. Then what is dragged over us, and that it was let go; and the keyboard while we have it.
    Tool(Act), Pull(Act), Level(u8, f32), Drag(Option<(i32, i32)>), Dropped, /// A key with Ctrl and with Shift, and a letter with Shift: as they were when it was pressed. A moment later a quick hand has let them go.
    Key(u16, bool, bool), Type(u16, bool), Blur,
    /// The brightness Windows told us, in hundredths; a Bluetooth device came or went; something was plugged in; a message to open.
    Bright(u32), Radio(u64, bool), Devices,
    /// One of the presets of the settings is wanted.
    Preset(u16),
    /// Something on one of the widgets of the desktop, and where on the screen.
    Widget(noon::widget::Kind, crate::board::Say, i32, i32) }
/// What was pressed on the island about screenshots. Numbers: which of them, or which way to choose.
#[derive(Clone, Copy, Debug)]
pub enum Ask { Begin, Edit(u8), Carry(u8), Keep, Clear, Way(u8), Cancel }
thread_local! { static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) } }
pub fn note(e: Ev) { EVENTS.with(|v| v.borrow_mut().push(e)) }
pub fn noted() -> Vec<Ev> { EVENTS.with(|v| std::mem::take(&mut *v.borrow_mut())) }

const HOVER: u32 = 1;
const BEAT: usize = 1;
/// Only while a page is open and the mouse is not on it: a click may be short, and Windows does not always remember one for us.
const NEAR: usize = 2;
pub const KEY_OPEN: i32 = 1;
const KEY_ESC: i32 = 2;
pub const KEY_EDIT: i32 = 3;
pub const KEY_GAME: i32 = 4;
pub const KEY_SHOT: i32 = 5;
const KEY_MIC: i32 = 6;
pub const KEY_CLIPS: i32 = 7;
pub const KEY_TASK: i32 = 8;
pub const KEY_HUE: i32 = 9;
pub const KEY_NOTE: i32 = 10;
pub const KEY_READ: i32 = 11;
pub const KEY_NEXT: i32 = 12;
/// The shortcuts that need nothing more than to be there: a colour from the screen (C), a new note (N), the teleprompter (R), the next preset (P).
pub const KEYS: [(i32, u32); 4] = [(KEY_HUE, 0x43), (KEY_NOTE, 0x4E), (KEY_READ, 0x52), (KEY_NEXT, 0x50)];

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let xy = || { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); p };
        match m {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: HOVER };
                let _ = TrackMouseEvent(&mut t);
                let p = xy();
                note(Ev::Move(p.x, p.y));
            }
            WM_MOUSELEAVE => note(Ev::Leave),
            WM_LBUTTONDOWN => { SetCapture(h); let p = xy(); note(Ev::Move(p.x, p.y)); note(Ev::Down) }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); note(Ev::Up) }
            WM_MOUSEWHEEL => note(Ev::Wheel((wp.0 >> 16) as i16 as f32 / 120.0, wp.0 & 8 != 0)),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => note(if wp.0 == NEAR { Ev::Near } else { Ev::Beat }),
            WM_POWERBROADCAST => {
                if wp.0 as u32 == PBT_POWERSETTINGCHANGE {
                    let p = &*(lp.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING);
                    if p.PowerSetting == crate::light::BRIGHT && p.DataLength >= 4 { note(Ev::Bright((&raw const p.Data).cast::<u32>().read_unaligned())) }
                } else { note(Ev::Power) }
                return LRESULT(1);
            }
            WM_DEVICECHANGE => {
                match wp.0 as u32 {
                    DBT_DEVNODES_CHANGED => note(Ev::Devices),
                    // Only the radio is held by us. Whoever takes it away waits until we let go.
                    DBT_DEVICEQUERYREMOVE | DBT_DEVICEREMOVECOMPLETE if lp.0 != 0 && (*(lp.0 as *const DEV_BROADCAST_HDR)).dbch_devicetype == DBT_DEVTYP_HANDLE => crate::ears::let_go(),
                    DBT_CUSTOMEVENT if lp.0 != 0 => {
                        let b = lp.0 as *const DEV_BROADCAST_HANDLE;
                        // The address of the device, the kind of link, and whether it is there now.
                        if (*b).dbch_devicetype == DBT_DEVTYP_HANDLE.0 && (*b).dbch_eventguid == crate::ears::LINK { let d = (&raw const (*b).dbch_data).cast::<u8>(); if d.add(8).read() != 2 { note(Ev::Radio(d.cast::<u64>().read_unaligned(), d.add(9).read() != 0)) } }
                    }
                    _ => {}
                }
                return LRESULT(1);
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => note(Ev::Screen),
            WM_HOTKEY => note(Ev::Hotkey(wp.0 as i32)),
            WM_CLOSE | WM_ENDSESSION => note(Ev::Quit),
            // Windows is about to end. After this it may stop us at any moment.
            WM_QUERYENDSESSION => { note(Ev::Keep); return LRESULT(1) }
            WM_CLIPBOARDUPDATE => note(Ev::Clip),
            WM_KEYDOWN => note(Ev::Key(wp.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0)),
            WM_CHAR => note(Ev::Type(wp.0 as u16, GetKeyState(VK_SHIFT.0 as i32) < 0)),
            WM_KILLFOCUS => note(Ev::Blur),
            services::WAKE => {}
            SHOW => note(Ev::Settings),
            LOST => note(Ev::Lost),
            crate::board::TOLD => if let Some(e) = crate::board::heard(wp, lp) { note(e) },
            TRAY => match lp.0 as u32 & 0xffff { WM_LBUTTONUP | 0x401 => note(Ev::Settings), WM_RBUTTONUP | WM_CONTEXTMENU => note(Ev::Tray), _ => {} },
            _ => {
                if m == taskbar_created() { note(Ev::Colors) }
                return DefWindowProcW(h, m, wp, lp);
            }
        }
        LRESULT(0)
    }
}
/// Explorer restarted: the tray icon and the desktop layer must come back.
fn taskbar_created() -> u32 { thread_local! { static M: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } } M.with(|m| *m) }

pub fn window(name: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, parent: Option<HWND>) -> Result<HWND> {
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("Noon"), ..Default::default() };
        RegisterClassExW(&c);
        CreateWindowExW(ex, w!("Noon"), name, style, 0, 0, 1, 1, parent, None, Some(inst), None)
    }
}

/// How finished frames reach the screen.
enum Screen {
    /// Straight from the graphics card, in step with the display.
    Composed { swap: IDXGISwapChain2, back: ID2D1Bitmap1, ready: HANDLE, _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual) },
    /// Through memory. Works everywhere, costs more.
    Layered { out: ID2D1Bitmap1, cpu: ID2D1Bitmap1, dc: HDC, bits: *mut u8, _bmp: HBITMAP },
}
impl Drop for Screen { fn drop(&mut self) { unsafe { match self { Self::Composed { ready, .. } => { let _ = CloseHandle(*ready); } Self::Layered { dc, _bmp, .. } => { let _ = DeleteDC(*dc); let _ = DeleteObject((*_bmp).into()); } } } } }

/// A window one can draw on, whichever way works on this computer.
pub struct Canvas { pub hwnd: HWND, screen: Screen, pub w: u32, pub h: u32,
    /// Where the window goes together with its next picture.
    to: std::cell::Cell<Option<(i32, i32)>>,
}
impl Drop for Canvas { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
impl Canvas {
    pub fn new(g: &Gfx, w: u32, h: u32, plain: bool, make: impl Fn(WINDOW_EX_STYLE) -> Result<HWND>) -> Result<Self> {
        let mut made = None;
        if !plain {
            let hwnd = make(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP)?;
            match Self::composed(g, hwnd, w, h) { Ok(s) => made = Some((hwnd, s)), Err(e) => { crate::app::log(&format!("composition: {e:?}")); unsafe { let _ = DestroyWindow(hwnd); } } }
        }
        let (hwnd, screen) = match made { Some(m) => m, None => (make(WS_EX_LAYERED)?, Self::layered(g, w, h)?) };
        Ok(Self { hwnd, screen, w, h, to: Default::default() })
    }
    /// Another size and place. The window changes only with the next picture, so nothing stretched or empty is ever seen.
    pub fn fit(&mut self, g: &Gfx, r: RECT) -> Result<()> {
        let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
        if (w, h) != (self.w, self.h) {
            match &mut self.screen {
                Screen::Composed { swap, back, ready, _dcomp: (_, _, visual) } => {
                    let (s, b, wait) = Self::chain(g, w, h)?;
                    unsafe { visual.SetContent(&s)?; let _ = CloseHandle(*ready); }
                    (*swap, *back, *ready) = (s, b, wait);
                }
                old => *old = Self::layered(g, w, h)?,
            }
            (self.w, self.h) = (w, h);
        }
        self.to.set(Some((r.left, r.top)));
        Ok(())
    }
    /// The window has another size already. What is kept of the old picture goes, so nothing is there twice.
    pub fn resize(&mut self, g: &Gfx, w: u32, h: u32) -> Result<()> {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) { return Ok(()) }
        match &mut self.screen {
            Screen::Composed { swap, back, .. } => unsafe {
                // Windows wants every hold on the old one gone before it makes the new one.
                *back = g.dc.CreateBitmap(D2D_SIZE_U { width: 1, height: 1 }, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET))?;
                // The picture itself lets go of it only when the graphics have done all they were asked for.
                g.dc.SetTarget(None);
                g.dev.gpu.d3d.GetImmediateContext()?.Flush();
                swap.ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT)?;
                *back = g.dc.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?;
            },
            old => *old = Self::layered(g, w, h)?,
        }
        (self.w, self.h) = (w, h);
        Ok(())
    }
    fn chain(g: &Gfx, w: u32, h: u32) -> Result<(IDXGISwapChain2, ID2D1Bitmap1, HANDLE)> {
        unsafe {
            let dxgi: IDXGIDevice = g.dev.gpu.d3d.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32, ..Default::default() };
            let swap: IDXGISwapChain2 = factory.CreateSwapChainForComposition(&g.dev.gpu.d3d, &d, None)?.cast()?;
            swap.SetMaximumFrameLatency(1)?;
            let back = g.dc.CreateBitmapFromDxgiSurface(&swap.GetBuffer::<IDXGISurface>(0)?, Some(&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?;
            let wait = swap.GetFrameLatencyWaitableObject();
            Ok((swap, back, wait))
        }
    }
    fn composed(g: &Gfx, hwnd: HWND, w: u32, h: u32) -> Result<Screen> {
        unsafe {
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)? }
            let dxgi: IDXGIDevice = g.dev.gpu.d3d.cast()?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let (swap, back, ready) = Self::chain(g, w, h)?;
            let (target, visual) = (dcomp.CreateTargetForHwnd(hwnd, true)?, dcomp.CreateVisual()?);
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;
            Ok(Screen::Composed { ready, swap, back, _dcomp: (dcomp, target, visual) })
        }
    }
    fn layered(g: &Gfx, w: u32, h: u32) -> Result<Screen> {
        unsafe {
            let cpu = g.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bmp.into());
            Ok(Screen::Layered { out: g.target(w, h)?, cpu, dc, bits: bits.cast(), _bmp: bmp })
        }
    }
    fn page(&self) -> &ID2D1Bitmap1 { match &self.screen { Screen::Composed { back, .. } => back, Screen::Layered { out, .. } => out } }
    pub fn show(&self, g: &mut Gfx, paint: impl FnOnce(&mut Gfx)) -> Result<()> {
        unsafe {
            g.dc.SetTarget(self.page());
            g.dc.BeginDraw();
            g.set(shift(0.0, 0.0));
            g.dc.Clear(None);
            paint(g);
            let done = g.dc.EndDraw(None, None);
            g.dc.SetTarget(None);
            g.dev.gpu.drew.set(Some(Instant::now()));
            done?;
        }
        self.out(&[])
    }
    /// Only these boxes of it, in whole pixels: left, top, right, bottom. The rest has to be the same in the last two pictures, because they take turns.
    /// `inside` is there already, in a picture of the same size; `edge` is painted.
    fn patch(&self, g: &mut Gfx, from: &ID2D1Bitmap1, (inside, edge): (Vec<[i32; 4]>, Vec<[i32; 4]>), paint: impl Fn(&mut Gfx, [i32; 4])) -> Result<()> {
        for b in &inside { crate::gfx::copy(self.page(), (b[0], b[1]), from, *b)? }
        if !edge.is_empty() {
            unsafe {
                g.dc.SetTarget(self.page());
                g.dc.BeginDraw();
                for b in &edge { g.set(shift(0.0, 0.0)); g.whole(*b); g.dc.Clear(None); paint(g, *b); g.pop() }
                let done = g.dc.EndDraw(None, None);
                g.dc.SetTarget(None);
                done?;
            }
        }
        g.dev.gpu.drew.set(Some(Instant::now()));
        let all: Vec<RECT> = inside.iter().chain(&edge).map(|b| RECT { left: b[0], top: b[1], right: b[2], bottom: b[3] }).collect();
        self.out(&all)
    }
    /// Onto the screen with it. `only`: what is new in it, or nothing for all of it.
    fn out(&self, only: &[RECT]) -> Result<()> {
        unsafe {
            match &self.screen {
                Screen::Composed { swap, _dcomp: (dcomp, ..), .. } => {
                    if only.is_empty() { swap.Present(1, DXGI_PRESENT(0)).ok()? } else { swap.Present1(1, DXGI_PRESENT(0), &DXGI_PRESENT_PARAMETERS { DirtyRectsCount: only.len() as u32, pDirtyRects: only.as_ptr() as *mut _, ..Default::default() }).ok()? }
                    if let Some((x, y)) = self.to.take() { SetWindowPos(self.hwnd, None, x, y, self.w as i32, self.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW)?; dcomp.Commit()?; }
                }
                Screen::Layered { out, cpu, dc, bits, .. } => {
                    cpu.CopyFromBitmap(None, out, None)?;
                    let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
                    let row = self.w as usize * 4;
                    for y in 0..self.h as usize { std::ptr::copy_nonoverlapping(map.bits.add(y * map.pitch as usize), bits.add(y * row), row) }
                    cpu.Unmap()?;
                    let (size, zero) = (SIZE { cx: self.w as i32, cy: self.h as i32 }, POINT::default());
                    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                    let to = self.to.take().map(|(x, y)| POINT { x, y });
                    UpdateLayeredWindow(self.hwnd, None, to.as_ref().map(|p| p as *const _), Some(&size), Some(*dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA)?;
                }
            }
        }
        Ok(())
    }
}

/// Hands a window its picture, drawn just now in memory that is gone right after: Windows keeps the only copy.
pub fn pixels(hwnd: HWND, w: i32, h: i32, at: Option<POINT>, fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<()> {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    sheet(w, h, fill, |dc| unsafe { UpdateLayeredWindow(hwnd, None, at.as_ref().map(|p| p as *const _), Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA) })
}
/// The same for a window that lies directly in the desktop of Windows 11 24H2 and later. Only this way reaches the screen there.
pub fn paint(hwnd: HWND, w: i32, h: i32, fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<()> { paint_at(hwnd, (0, 0), w, h, fill) }
/// Only a part of it, which begins there.
pub fn paint_at(hwnd: HWND, (x, y): (i32, i32), w: i32, h: i32, fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<()> {
    sheet(w, h, fill, |dc| unsafe { let to = GetDC(Some(hwnd)); let r = BitBlt(to, x, y, w, h, Some(dc), 0, 0, SRCCOPY); let _ = GdiFlush(); ReleaseDC(Some(hwnd), to); r })
}
fn sheet(w: i32, h: i32, fill: impl FnOnce(&mut [u8]) -> Result<()>, give: impl FnOnce(HDC) -> Result<()>) -> Result<()> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let r = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|b| {
            let old = SelectObject(dc, b.into());
            let r = fill(std::slice::from_raw_parts_mut(bits.cast(), (w * h * 4) as usize)).and_then(|_| { let _ = GdiFlush(); give(dc) });
            SelectObject(dc, old);
            let _ = DeleteObject(b.into());
            r
        });
        let _ = DeleteDC(dc);
        r
    }
}

/// Colours on the real screen, 0x00bbggrr. One look for all of them: asking for each pixel waits for a new frame every time.
pub fn seen(at: &[POINT]) -> Vec<u32> {
    let (Some(l), Some(r)) = (at.iter().map(|p| p.x).min(), at.iter().map(|p| p.x).max()) else { return vec![] };
    let (t, b) = (at.iter().map(|p| p.y).min().unwrap(), at.iter().map(|p| p.y).max().unwrap());
    let (w, h) = (r - l + 1, b - t + 1);
    let mut out = vec![0; at.len()];
    let px = std::cell::Cell::new(std::ptr::null::<u32>());
    let _ = sheet(w, h, |b| { px.set(b.as_ptr().cast()); Ok(()) }, |dc| unsafe {
        let screen = GetDC(None);
        let r = BitBlt(dc, 0, 0, w, h, Some(screen), l, t, SRCCOPY);
        ReleaseDC(None, screen);
        let _ = GdiFlush();
        for (o, p) in out.iter_mut().zip(at) { *o = (*px.get().add(((p.y - t) * w + p.x - l) as usize)).swap_bytes() >> 8 }
        r
    });
    out
}

struct Stage { g: Gfx, c: Canvas, inner: ID2D1Bitmap1 }
impl Stage {
    fn new(rtl: bool, scale: f32, plain: bool) -> Result<Self> {
        let g = Gfx::new(Device::new(Need::Ui)?, rtl)?;
        let (w, h) = ((view::W * scale).ceil() as u32, (view::H * scale).ceil() as u32);
        let c = Canvas::new(&g, w, h, plain, |ex| window(w!("Noon"), ex | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, WS_POPUP, None))?;
        let inner = g.target(w, h)?;
        Ok(Self { g, c, inner })
    }
    /// Everything once more. `keep`: from the next picture on only what moves by itself will change, so what stands still is kept for it.
    fn draw(&mut self, m: &Model, d: &Data, now: f64, scale: f32, hits: &mut Vec<Hit>, keep: bool) -> Result<()> {
        self.g.still = crate::gfx::Still { keeps: keep, ..Default::default() };
        unsafe {
            self.g.dc.SetTarget(&self.inner);
            self.g.dc.BeginDraw();
            view::content(&mut self.g, m, d, now, scale, hits);
            self.g.dc.EndDraw(None, None)?;
        }
        view::over(&mut self.g, m, d, now, scale)?;
        // Words laid on afterwards have edges a shade different: from here on always the same ones, so nothing twinkles.
        if self.g.still.over.is_some() { self.anew(m, d, now, scale)? }
        self.compose(m, d, scale)
    }
    fn compose(&mut self, m: &Model, d: &Data, scale: f32) -> Result<()> {
        let inner = &self.inner;
        self.c.show(&mut self.g, |g| view::compose(g, m, d, inner, scale, (0.0, 0.0), None))
    }
    /// What moves by itself, on what was kept under it.
    fn anew(&mut self, m: &Model, d: &Data, now: f64, scale: f32) -> Result<()> {
        for (b, kept) in &self.g.still.under { crate::gfx::copy(&self.inner, (b[0], b[1]), kept, [0, 0, b[2] - b[0], b[3] - b[1]])? }
        unsafe {
            self.g.dc.SetTarget(&self.inner);
            self.g.dc.BeginDraw();
            view::again(&mut self.g, m, d, now, scale);
            let done = self.g.dc.EndDraw(None, None);
            self.g.dc.SetTarget(None);
            done
        }
    }
    /// Only what moves by itself. `all`: the other one of the two pictures that take turns has not seen the rest yet.
    fn again(&mut self, m: &Model, d: &Data, now: f64, scale: f32, all: bool) -> Result<()> {
        self.anew(m, d, now, scale)?;
        if all { return self.compose(m, d, scale) }
        let (inner, parts) = (&self.inner, view::parted(m, scale, self.g.still.under.iter().map(|u| u.0)));
        self.c.patch(&mut self.g, inner, parts, |g, b| view::compose(g, m, d, inner, scale, (0.0, 0.0), Some(b)))
    }
}

/// How the notch behaves, as chosen in the settings.
#[derive(Clone, Copy, PartialEq)]
pub struct Manner { pub rtl: bool, pub pill: bool, pub tuck: Tuck, pub by_click: bool, pub volume: bool, pub lang: bool, pub caps: bool, pub num: bool, pub power: bool, pub song: bool, pub stay: f32,
    /// Messages of other programs, and whether only the program is told; Bluetooth; the brightness; the microphone; who uses the camera; how the bars look.
    pub toasts: bool, pub veil: bool, pub blue: bool, pub light: bool, pub mic: bool, pub uses: bool, pub look: u8,
    /// What the wheel does over the island, alone and with Ctrl: the volume, the brightness, another song, or nothing.
    pub wheels: [u8; 2],
    /// Which of the pages that can be left out are there: files, copies, sound, calendar, tasks, weather, search. Files as a list instead of cards, and a shortcut for a new task.
    /// Which pages there are, one bit for each.
    pub pages: u32, pub tools: [bool; 3], pub list: bool, pub phone: bool,
    /// What plays as a cassette; more than one that plays, and whether one that begins stops the others.
    pub tape: bool, pub many: bool, pub alone: bool, pub task_key: bool, pub keys: [bool; KEYS.len()],
    /// Whether the batteries of what is connected are wanted, also without a word when something comes or goes.
    pub around: bool,
    /// Which screen it is on: the one with the mouse, the main one, or the one with the mouse while the others show its line.
    pub screens: u8,
    /// The order of the pages, what the first one shows, and whether it is always the first to open.
    pub order: noon::model::Order, pub tiles: Tiles, pub home: bool }

pub struct Notch {
    /// Everything that needs the graphics card. Exists only while there is something to show, and a little after.
    stage: Option<Stage>,
    /// The thin line that is there the rest of the time.
    line: HWND, line_on: bool,
    /// The screen it is on, and the lines on the other ones: where they are, and for which screen.
    on: HMONITOR, film: Option<HMONITOR>, dark: bool, others: Vec<(HWND, (f32, i32, i32))>,
    feel: HWND, felt: RECT, cut: bool, plain: bool, sharp: bool, how: Manner,
    pub m: Model, pub d: Data, hits: Vec<Hit>, at: (f32, f32), last_move: Option<(f32, f32)>,
    scale: f32, mid: i32, top: i32, t0: Instant, last: f64, minute: (u16, u16), art: Option<Vec<u8>>, pub cover: u64, tint: Rgba, tag: f32, looks: u32, shown: bool,
    audio: Option<Audio>, orders: Sender<Order>, pub post: Post, news: Receiver<News>, lang: u16, plugged: Option<(u8, bool)>, dirty: bool, front: isize, seen: bool, beat: f64, level: f32, /// Another song was named that did not play yet.
    newly: bool, quiet: Option<f64>, gap: Option<f32>,
    /// When it came to rest, when to give memory back, and what is known about the card.
    /// The body is another window's for now; the clipboard is listened to; the shortcut for screenshots, and whether it is free; what came back about them.
    /// What listens to Windows, to the music and to the screens, and only when there is a reason to; whose messages stay away; and the programs that wrote just now.
    hears: Ears, sound: Option<Listen>, deaf: f64, unseen: f64, lights: Light, pub choice: noon::toast::Choice, pub wrote: Vec<String>, pub turned: bool, pressed: Option<(POINT, bool)>,
    /// A message that waits for its turn; when a copied code may go; since when Windows tells the brightness, and what it said last; the shortcut of the microphone.
    waits: bool, copied_at: Option<f64>, songs: f64, told: Option<windows::Win32::System::Power::HPOWERNOTIFY>, bright: Option<u32>, calm_until: f64, key_mic: bool, pub mic_free: bool,
    lent: bool, ears: bool, key: bool, pub free: bool, pub mail: Vec<crate::snap::Mail>,
    /// What came back for the pages that can be left out; files can be dropped here; something is being dragged now; the shortcut of the copies; Escape is ours for now; who had the keyboard before us.
    pub kits: Vec<crate::tools::Mail>, pub days: Vec<crate::day::Mail>, pub loads: Vec<crate::load::Mail>, pub finds: Vec<crate::scout::Mail>, pub peers: Vec<crate::peer::Mail>, near: Option<bool>, secret: bool, again: Option<(POINT, f64)>, takes: bool, strip: bool, key_clips: bool, pub clips_free: bool, key_task: bool, pub task_free: bool, keys: [bool; KEYS.len()], pub keys_free: [bool; KEYS.len()], esc: bool, before: isize,
    rest_at: Option<f64>, trim_at: Option<f64>, pub card: String, lamps: f64, above: f64, pub woke: Vec<f32>, pub drew: Vec<f32>,
    /// How many pictures nothing but what moves by itself has changed, two at most; and when the whole is due again.
    whole: (u8, i64),
}

/// Between two pictures of what moves by itself, in seconds.
const EASY: f64 = 0.030;
enum Pace { Full, /// So many seconds apart.
    Easy(f64), Until(f64), Sleep }
/// How long the card is kept after the last movement, in case the mouse comes right back.
fn linger() -> f64 { if cfg!(debug_assertions) && std::env::var_os("NOON_HURRY").is_some() { 0.4 } else { 12.0 } }

impl Notch {
    pub fn new(how: Manner, plain: bool) -> Result<Self> {
        let (tx, news) = channel();
        let post = Post(tx);
        let on = screen_of(how.screens);
        let (scale, mid, top) = place(on);
        let locks = services::locks().unwrap_or_default();
        let feel = window(w!("Noon input"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, WS_POPUP, None)?;
        let line = window(w!("Noon line"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, WS_POPUP, None)?;
        unsafe {
            // Invisible, but still felt by the mouse.
            SetLayeredWindowAttributes(feel, COLORREF(0), 1, LWA_ALPHA)?;
            services::UI.store(feel.0 as isize, std::sync::atomic::Ordering::Relaxed);
            SetCoalescableTimer(Some(feel), BEAT, 300, None, 100);
            if let Err(e) = RegisterHotKey(Some(feel), KEY_OPEN, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32) { crate::app::log(&format!("shortcut: {e:?}")) }
            let _ = RegisterHotKey(Some(feel), KEY_EDIT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_E.0 as u32);
            let _ = RegisterHotKey(Some(feel), KEY_GAME, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_G.0 as u32);
        }
        let audio = Audio::new(post.clone()).ok();
        let (volume, muted) = audio.as_ref().and_then(|a| a.level()).unwrap_or((0.5, false));
        let battery = services::battery();
        let mut m = Model::new(how.rtl);
        m.calm = calm();
        let d = Data {
            clock: String::new(), date: String::new(), weekday: String::new(), day: String::new(), month: String::new(), hebrew: String::new(), battery, volume, shown_volume: Spring::new(volume), muted,
            lang: Default::default(), caps: locks.0, num: locks.1, game: false, media: None, timer: Timer { total: 600.0, left: 600.0, run: false, mode: 0 }, odo: [Spring::new(1.0), Spring::new(0.0), Spring::new(0.0), Spring::new(0.0)],
            eq: [0.0; 5], update: None, note: ("check", String::new()), shots: vec![], way: 0, count: 0.0, done: (false, false), hot: Default::default(), hover: None, down: None,
            bars: [0.0; crate::listen::BARS], look: how.look, bands: vec![], who: 0, tape: how.tape, pile: Default::default(), sign: None, code: None, copied: false, veil: how.veil, blue: None, around: vec![], light: Spring::new(0.5), turned: None, hushed: false, uses: vec![], sample: false, kit: Default::default(),
        };
        let mut n = Self {
            stage: None, line, line_on: false, on, film: None, dark: false, others: vec![], feel, felt: RECT::default(), cut: false, plain, sharp: false, how, m, d, hits: vec![], at: (0.0, -99.0), last_move: None, scale, mid, top, t0: Instant::now(), last: 0.0, minute: (99, 99), art: None, cover: 0, tint: hex(0x8fb4ff, 1.0), tag: 0.0, looks: 0, shown: true,
            audio, orders: services::music(post.clone()), post, news, lang: services::keyboard().unwrap_or(0), plugged: battery, dirty: true, front: 0, seen: false, beat: 0.0, level: 0.0, newly: false, quiet: None, gap: None,
            hears: Ears::default(), sound: None, deaf: 0.0, unseen: 0.0, lights: Light::default(), choice: Default::default(), wrote: vec![], turned: false, pressed: None, waits: false, copied_at: None, songs: 0.0, told: None, bright: None, calm_until: 0.0, key_mic: false, mic_free: true,
            lent: false, ears: false, key: false, free: true, mail: vec![],
            kits: vec![], days: vec![], loads: vec![], finds: vec![], peers: vec![], near: None, again: None, takes: false, strip: false, key_clips: false, clips_free: true, key_task: false, task_free: true, keys: [false; KEYS.len()], secret: false, keys_free: [true; KEYS.len()], esc: false, before: 0,
            rest_at: None, trim_at: Some(3.0), card: String::new(), lamps: 0.0, above: 0.0, woke: vec![], drew: vec![], whole: (0, 0),
        };
        n.behave(how);
        // It starts out of the way, without a flight there.
        n.m.settle();
        n.touch();
        Ok(n)
    }
    /// Takes on new settings while it runs.
    pub fn manner(&self) -> Manner { self.how }
    pub fn behave(&mut self, how: Manner) {
        let moved = self.how.screens != how.screens;
        self.how = how;
        if moved && !self.lent { let to = screen_of(how.screens); if to != self.on && !to.is_invalid() { self.on = to; self.rebuild() } }
        (self.m.rtl, self.m.pill, self.m.tuck, self.m.by_click, self.m.stay) = (how.rtl, how.pill, how.tuck, how.by_click, how.stay);
        if let Some(s) = &mut self.stage { s.g.rtl = how.rtl }
        (self.d.look, self.d.veil, self.d.tape, self.m.tape) = (how.look, how.veil, how.tape, how.tape);
        let _ = self.orders.send(Order::Many(how.many, how.alone));
        self.m.band = if how.look < 3 { 62.0 } else { 0.0 };
        if !how.uses { self.d.uses.clear(); self.m.dot = false }
        let there = |p: &Page| how.pages & 1 << *p as u32 != 0;
        let (row, gone): (Vec<Page>, Vec<Page>) = (how.order.all.into_iter().filter(|p| there(p) && !how.order.hides(*p)).collect(), how.order.all.into_iter().filter(|p| !there(p)).collect());
        (self.m.tiles, self.m.home) = (how.tiles, how.home);
        self.m.offer(row, &gone, self.t0.elapsed().as_secs_f64());
        (self.d.kit.list, self.d.kit.phone, self.d.kit.mixer, self.d.kit.aloud, self.d.kit.diary.has) = (how.list, how.phone, how.tools[2], there(&Page::Read), [Page::Cal, Page::Todo, Page::Sky].map(|p| there(&p)));
        self.m.grown = self.d.kit.sizes();
        if how.tools[0] != self.takes { self.takes = how.tools[0]; crate::drop::welcome(self.feel, self.takes) }
        self.hears.want(crate::ears::Wants { toasts: how.toasts, uses: how.uses, blue: how.blue || how.around, around: how.around }, &self.post, self.feel);
        if let Some(a) = &mut self.audio && how.mic != a.hears() { a.hear(how.mic); self.d.hushed = a.hushed().unwrap_or(false) }
        unsafe {
            if how.mic != self.key_mic { self.key_mic = how.mic; if how.mic { self.mic_free = RegisterHotKey(Some(self.feel), KEY_MIC, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_M.0 as u32).is_ok() } else { let _ = UnregisterHotKey(Some(self.feel), KEY_MIC); self.mic_free = true } }
            if how.tools[1] != self.key_clips { self.key_clips = how.tools[1]; if self.key_clips { self.clips_free = RegisterHotKey(Some(self.feel), KEY_CLIPS, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_V.0 as u32).is_ok() } else { let _ = UnregisterHotKey(Some(self.feel), KEY_CLIPS); self.clips_free = true } }
            let task = there(&Page::Todo) && how.task_key;
            if task != self.key_task { self.key_task = task; if task { self.task_free = RegisterHotKey(Some(self.feel), KEY_TASK, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_T.0 as u32).is_ok() } else { let _ = UnregisterHotKey(Some(self.feel), KEY_TASK); self.task_free = true } }
            for (i, (id, key)) in KEYS.into_iter().enumerate() {
                if how.keys[i] == self.keys[i] { continue }
                self.keys[i] = how.keys[i];
                self.keys_free[i] = if how.keys[i] { RegisterHotKey(Some(self.feel), id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key).is_ok() } else { let _ = UnregisterHotKey(Some(self.feel), id); true };
            }
            if how.light != self.told.is_some() {
                match self.told.take() { Some(t) => { let _ = windows::Win32::System::Power::UnregisterPowerSettingNotification(t); } None => { self.bright = None; self.told = windows::Win32::System::Power::RegisterPowerSettingNotification(HANDLE(self.feel.0), &crate::light::BRIGHT, DEVICE_NOTIFY_WINDOW_HANDLE).ok() } }
            }
        }
        self.minute = (99, 99);
        self.words();
        self.m.aim();
        self.dirty = true;
        self.touch();
        // The lines of the other screens look like ours.
        for (h, _) in std::mem::take(&mut self.others) { unsafe { let _ = DestroyWindow(h); } }
        self.lines();
    }
    /// The colour of what stands out.
    pub fn dye(&mut self, hot: crate::view::Hot) { if self.d.hot != hot { self.d.hot = hot; if !self.asleep() { self.again() } } }
    pub fn asleep(&self) -> bool { self.stage.is_none() }
    /// Something large was just closed: give its memory back soon.
    pub fn tidy(&mut self) { self.trim_at = Some(self.now() + 1.0) }
    /// Gets the card and everything drawn with it. Takes a moment, so what was planned waits as long.
    fn wake(&mut self) -> Result<()> {
        let from = Instant::now();
        let mut s = Stage::new(self.m.rtl, self.scale, self.plain)?;
        if self.sharp { s.g.stop_blur() }
        self.card = s.g.dev.gpu.name.clone();
        self.stage = Some(s);
        self.upload();
        self.put()?;
        if self.secret { self.veil(false) }
        (self.shown, self.seen, self.rest_at) = (true, false, None);
        let took = from.elapsed().as_secs_f64();
        self.m.delay(took);
        self.last = self.now();
        self.woke.push(took as f32 * 1000.0);
        Ok(())
    }
    /// Lets the card go. The line stays: the one drawn by hand is there before the other one leaves.
    pub fn sleep(&mut self) {
        if let Err(e) = self.draw_line() { crate::app::log(&format!("line: {e:?}")) }
        self.stage = None;
        if let Some(m) = &mut self.d.media { m.art = None }
        for b in &mut self.d.bands { b.art = None }
        for s in &mut self.d.shots { s.art = None }
        if let Some(s) = &mut self.d.sign { s.1 = None }
        self.d.kit.rest();
        // The words were read. Nothing of them stays.
        if !self.waits && self.m.view != View::Hud(Hud::Toast) { self.d.pile.all.clear(); (self.d.sign, self.d.code) = (None, None) }
        self.rest_at = None;
        self.trim_at = Some(self.now() + 1.0);
    }
    /// The resting line, in a small window of its own.
    fn draw_line(&mut self) -> Result<()> {
        let (line, dot) = (self.m.tuck == Tuck::Line, self.m.drop().is_some());
        let on = self.m.low() && (line || dot) && !self.m.hidden;
        if on {
            let (s, (w, h)) = (self.scale, LINE);
            let y = if line { self.m.y.t } else { 0.0 };
            let (pw, ph) = if dot { (((w + 2.0 * DROP + 36.0) * s).ceil() as usize, (24.0 * s).ceil() as usize) } else { (((w + 24.0) * s).ceil() as usize, ((h + y) * s).ceil() as usize + 1) };
            let mut r = Raster::new(pw, ph);
            if line { r.path(&shape::notch(0.0, w, h, self.m.r.t, self.m.e.t, y), s, pw as f32 / 2.0, 0.0); }
            let beside = view::drop(self.m.side() * (self.m.w.t / 2.0 + DROP), if self.m.pill { y.max(3.0) } else { 0.0 }, 1.0, self.m.pill);
            if dot { r.path(&beside.0, s, pw as f32 / 2.0, 0.0) }
            let body = r.cover();
            let lamp = dot.then(|| { let (x, y, d) = beside.1; let mut r = Raster::new(pw, ph); r.path(&shape::tile(x - d, y - d, 2.0 * d, 2.0 * d, d), s, pw as f32 / 2.0, 0.0); (r.cover(), view::lamp(&self.d.uses)) });
            let mark = self.d.line().filter(|_| line).map(|(part, tint)| {
                let t = view::line_mark(w, h, part, self.m.rtl);
                let mut r = Raster::new(pw, ph);
                r.path(&shape::tile(t[0], y + t[1], t[2], t[3], t[3] / 2.0), s, pw as f32 / 2.0, 0.0);
                (r.cover(), tint)
            });
            pixels(self.line, pw as i32, ph as i32, Some(POINT { x: self.mid - pw as i32 / 2, y: self.top }), |out| {
                lay(out, &body, BODY, None);
                for (c, tint) in mark.iter().chain(&lamp) { lay(out, c, *tint, None) }
                Ok(())
            })?;
        }
        if on != self.line_on { self.line_on = on; unsafe { let _ = ShowWindow(self.line, if on { SW_SHOWNA } else { SW_HIDE }); } }
        Ok(())
    }
    pub fn now(&self) -> f64 { self.t0.elapsed().as_secs_f64() }
    /// Puts both windows where they belong on the main screen.
    fn put(&mut self) -> Result<()> {
        if let Some(s) = &self.stage { unsafe { SetWindowPos(s.c.hwnd, Some(HWND_TOPMOST), self.mid - s.c.w as i32 / 2, self.top, s.c.w as i32, s.c.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW)? } }
        self.felt = RECT::default();
        self.touch();
        Ok(())
    }
    /// The part that feels the mouse is always exactly the body, never the empty space around it.
    fn touch(&mut self) {
        let (l, t, w, h) = self.m.bounds();
        let s = self.scale;
        let mut r = RECT { left: self.mid + (l * s) as i32, top: self.top + (t * s).min(0.0) as i32, right: self.mid + ((l + w) * s) as i32, bottom: self.top + ((t + h) * s) as i32 };
        // While something is dragged it finds a wider place to go to, and once it is there no edge is near.
        let far = |x: f32| (x * s) as i32;
        if self.m.view == View::Hud(Hud::Drop) { r = RECT { left: r.left - far(40.0), top: r.top, right: r.right + far(40.0), bottom: r.bottom + far(40.0) } }
        else if self.strip { r = RECT { left: r.left.min(self.mid - far(150.0)), top: self.top, right: r.right.max(self.mid + far(150.0)), bottom: r.bottom.max(self.top + far(12.0)) } }
        let drop = self.m.drop().filter(|_| !self.strip).map(|(l, t, w, h)| RECT { left: self.mid + (l * s) as i32, top: self.top + (t * s) as i32, right: self.mid + ((l + w) * s) as i32, bottom: self.top + ((t + h) * s) as i32 });
        let body = r;
        if let Some(d) = drop { r = RECT { left: r.left.min(d.left), top: r.top.min(d.top), right: r.right.max(d.right), bottom: r.bottom.max(d.bottom) } }
        if r == self.felt && drop.is_some() == self.cut { return }
        self.felt = r;
        // Beside the drop there is nothing of ours, so nothing there may be felt.
        if drop.is_some() || self.cut {
            self.cut = drop.is_some();
            unsafe {
                let part = |q: RECT| CreateRectRgn(q.left - r.left, q.top - r.top, q.right - r.left, q.bottom - r.top);
                let whole = drop.map(|d| { let (a, b) = (part(body), part(d)); CombineRgn(Some(a), Some(a), Some(b), RGN_OR); let _ = DeleteObject(b.into()); a });
                SetWindowRgn(self.feel, whole, false);
            }
        }
        unsafe { let _ = SetWindowPos(self.feel, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | if self.m.hidden { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW }); }
    }
    /// Goes to the screen with the mouse, while there is nothing to see of it but the line.
    pub fn follow(&mut self) {
        if self.lent || !self.m.idle() { return }
        let to = screen_of(self.how.screens);
        if to == self.on || to.is_invalid() { return }
        self.on = to;
        self.rebuild();
        self.lines();
    }
    /// All screens are dark for now, or not any more.
    pub fn dark(&mut self, on: bool) { self.dark = on; self.lines() }
    /// The line on the screens where the island is not.
    fn lines(&mut self) {
        let mut want: Vec<_> = if self.how.screens == 2 && self.m.tuck == Tuck::Line && !self.lent && !self.dark { screens().into_iter().filter(|m| *m != self.on && Some(*m) != self.film).map(place).collect() } else { vec![] };
        self.others.retain(|(h, at)| match want.iter().position(|w| w == at) { Some(i) => { want.swap_remove(i); true } None => { unsafe { let _ = DestroyWindow(*h); } false } });
        for at in want {
            let (s, (w, h), y) = (at.0, LINE, if self.m.pill { 3.0 } else { 0.0 });
            let (pw, ph) = (((w + 24.0) * s).ceil() as usize, ((h + y) * s).ceil() as usize + 1);
            let mut r = Raster::new(pw, ph);
            r.path(&shape::notch(0.0, w, h, 2.0, if self.m.pill { -2.0 } else { 1.1 }, y), s, pw as f32 / 2.0, 0.0);
            let body = r.cover();
            let made = window(w!("Noon line"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, WS_POPUP, None).and_then(|o| {
                pixels(o, pw as i32, ph as i32, Some(POINT { x: at.1 - pw as i32 / 2, y: at.2 }), |out| { lay(out, &body, BODY, None); Ok(()) }).inspect_err(|_| unsafe { let _ = DestroyWindow(o); })?;
                unsafe { let _ = ShowWindow(o, SW_SHOWNA); }
                Ok(o)
            });
            match made { Ok(o) => self.others.push((o, at)), Err(e) => crate::app::log(&format!("line: {e:?}")) }
        }
    }
    /// Starts drawing anew, wherever the screen is now.
    pub fn rebuild(&mut self) {
        (self.scale, self.mid, self.top) = place(self.on);
        self.stage = None;
        for s in &mut self.d.shots { s.art = None }
        for b in &mut self.d.bands { b.art = None }
        if let Some(s) = &mut self.d.sign { s.1 = None }
        self.d.kit.lose();
        (self.felt, self.dirty) = (RECT::default(), true);
        self.touch();
    }
    /// What the island needs to know about the screenshots at hand: how wide it gets, and their small pictures.
    pub fn lay(&mut self) { self.hits.clear(); self.m.shots = view::shots(&self.d); self.m.aim(); self.upload(); self.again() }
    /// The pages that can be left out are as high now as what is on them.
    pub fn size_up(&mut self) {
        let t = self.d.kit.sizes();
        // It may have become smaller than where the mouse stands: that is not leaving, just as when a page is turned.
        if t != self.m.grown { self.m.grown = t; if self.m.is_open() { if self.m.inside { self.m.turned = self.now() } self.m.aim(); self.again() } }
    }
    /// The mouse is not on us. When it did not move since it pressed something, it was us who moved: then it is given time to come back.
    fn gone(&mut self, now: f64) {
        if let Some((at, kept)) = &mut self.pressed && self.m.is_open() {
            if *at == cursor() { *kept = true; return }
            if *kept { self.m.turned = now }
        }
        self.pressed = None;
        self.m.pointer(None, now);
        self.dirty |= self.d.hover.take().is_some();
    }
    /// A picture as it is drawn. None while nothing is.
    pub fn art(&self, p: &Pixels) -> Option<ID2D1Bitmap1> { self.stage.as_ref()?.g.bitmap(p).ok() }
    /// Whether a point of the screen is on the body.
    pub fn within(&self, x: i32, y: i32) -> bool { let (l, t, w, h) = self.m.bounds(); let (x, y) = ((x - self.mid) as f32 / self.scale, (y - self.top) as f32 / self.scale); x >= l && x < l + w && y < t + h }
    /// What is under the mouse while files are dragged: their sheets, and how many.
    pub fn ghost(&mut self, which: &[usize]) -> Pixels {
        let (s, files) = (self.scale, &self.d.kit.files);
        let made = self.stage.as_mut().and_then(|t| t.g.aside((88.0 * s) as u32, (72.0 * s) as u32, |g| {
            g.set(scale_at(s, 0.0, 0.0));
            for (i, n) in which.iter().take(3).enumerate().rev() { let f = &files[*n]; let (x, y) = (22.0 + 8.0 * i as f32, 14.0 - 5.0 * i as f32); match &f.art { Some(b) => g.photo(b, x - 5.0, y, 48.0, 48.0, 9.0), None => view::kit::doc(g, x, y, 48.0, &f.path, f.dir, 1.0) } }
            if which.len() > 1 { g.dot(24.0, 58.0, 11.0, hex(0x8fb4ff, 1.0)); g.text(&which.len().to_string(), 24.0, 58.0, 12.5, 700, hex(0x0a1430, 1.0), At::Mid, 22.0); }
        }).ok());
        made.unwrap_or(Pixels { w: 1, h: 1, data: vec![0; 4] })
    }
    /// A second press at the same place, quickly after this one, is the other half of a double one.
    pub fn twice(&mut self) { self.again = Some((cursor(), self.now() + unsafe { GetDoubleClickTime() } as f64 / 1000.0)) }
    /// Where something on the open island is on the screen: left, top, width, height.
    pub fn place_of(&self, (x, y, w, h): (f32, f32, f32, f32)) -> (i32, i32, i32, i32) {
        let ((l, t, _, _), s, r) = (self.m.bounds(), self.scale, |v: f32| v.round() as i32);
        (self.mid + r((l + x) * s), self.top + r((t + y) * s), r(w * s), r(h * s))
    }
    /// The last click was ours, even if it was not on the island: it closes nothing.
    pub fn clicked(&self) { let _ = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) }; }
    /// While files of ours are dragged: the island gets out of the way once they left it. Called again and again on the way.
    pub fn during(&mut self) {
        let now = self.now();
        if now - self.last < 0.012 { return }
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        if self.m.is_open() && !has(&self.felt, p) { self.m.inside = false; self.shut(); self.dirty = true }
        if self.dirty || self.m.moving(now) { if now - self.last > 0.1 { self.last = now - 0.008 } if let Err(e) = self.frame() { crate::app::log(&format!("island: {e:?}")) } }
    }
    /// Takes the keyboard, and gives it back to whoever had it. Returns the window the user writes in.
    pub fn focus(&mut self, again: bool) { unsafe { let h = GetForegroundWindow(); if h != self.feel { if !again { self.before = h.0 as isize } let _ = SetForegroundWindow(self.feel); let _ = SetFocus(Some(self.feel)); } } }
    pub fn unfocus(&mut self) -> isize { unsafe { let h = GetForegroundWindow(); if h != self.feel { return h.0 as isize } let _ = SetForegroundWindow(HWND(self.before as _)); self.before } }
    /// Escape closes the island, but only while it is open: every other program needs it too.
    pub fn escape(&mut self, on: bool) { if on != self.esc { self.esc = on; unsafe { if on { let _ = RegisterHotKey(Some(self.feel), KEY_ESC, MOD_NOREPEAT, VK_ESCAPE.0 as u32); } else { let _ = UnregisterHotKey(Some(self.feel), KEY_ESC); } } } }
    pub fn again(&mut self) { self.dirty = true; self.touch() }
    /// Size of the body as it wants to be, and where it hangs: size of a unit, middle and top.
    pub fn body(&self) -> (f32, f32) { (self.m.w.t, self.m.h.t) }
    pub fn stand(&self) -> (f32, i32, i32) { (self.scale, self.mid, self.top) }
    fn mine(&self) -> impl Iterator<Item = HWND> { self.stage.as_ref().map(|s| s.c.hwnd).into_iter().chain([self.line, self.feel]).chain(self.others.iter().map(|o| o.0)) }
    /// Above every other window.
    pub fn climb(&self) { for w in self.mine() { unsafe { let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER); } } }
    /// Seen by the user as always, but not by the screenshot that is taken now.
    pub fn veil(&self, on: bool) {
        let mut any = false;
        for w in self.mine() { any |= unsafe { SetWindowDisplayAffinity(w, if on || self.secret { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_ok() } }
        if on && any { for _ in 0..2 { unsafe { let _ = DwmFlush(); } } }
    }
    /// What is on it now is nobody else's business: whoever sees the screen from elsewhere does not see the island.
    pub fn secret(&mut self, on: bool) { if on != self.secret { self.secret = on; self.veil(false) } }
    /// The editor has taken over the body, at the very place, or gives it back as large as the view of a screenshot.
    pub fn lend(&mut self, on: bool) {
        let now = self.now();
        (self.lent, self.m.hidden, self.m.inside) = (on, on, false);
        if on { self.m.settle(); self.sleep() } else { self.m.hud(Hud::Shot, now); self.m.settle(); self.m.born = now }
        (self.felt, self.dirty) = (RECT::default(), true);
        self.touch();
    }
    /// Draws right now, so that no moment passes without an island.
    pub fn at_once(&mut self) -> Result<()> { self.frame() }
    /// Where the mouse is, after another part had it.
    pub fn here(&mut self) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        (self.d.down, self.last_move) = (None, None);
        note(if has(&self.felt, p) { Ev::Move(p.x, p.y) } else { Ev::Leave });
        self.dirty = true;
    }
    /// Whether to hear about new pictures on the clipboard, and to have a shortcut for screenshots.
    pub fn listen(&mut self, ears: bool, key: bool) {
        unsafe {
            if ears != self.ears { self.ears = ears; let r = if ears { AddClipboardFormatListener(self.feel) } else { RemoveClipboardFormatListener(self.feel) }; if let Err(e) = r { crate::app::log(&format!("clipboard: {e:?}")) } }
            if key != self.key { self.key = key; if key { self.free = RegisterHotKey(Some(self.feel), KEY_SHOT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_S.0 as u32).is_ok() } else { let _ = UnregisterHotKey(Some(self.feel), KEY_SHOT); self.free = true } }
        }
    }
    fn upload(&mut self) {
        if let Some(s) = &self.stage { for p in &mut self.d.shots { if p.art.is_none() { p.art = s.g.bitmap(&p.thumb).ok() } } }
        if let (Some(s), Some(p)) = (&self.stage, &mut self.d.sign) && p.1.is_none() { p.1 = s.g.bitmap(&p.0).ok() }
        if let Some(s) = &self.stage { for b in &mut self.d.bands { b.art = b.sign.as_ref().and_then(|p| s.g.bitmap(p).ok()) } }
        let (Some(s), Some(m)) = (&self.stage, &mut self.d.media) else { return };
        m.art = self.art.as_ref().and_then(|a| s.g.dev.pics.decode(a, 480).ok()).and_then(|a| s.g.bitmap(&a).ok());
    }

    /// Clock and date, once a minute.
    fn words(&mut self) {
        let n = services::now();
        if (n.h, n.m) == self.minute { return }
        self.minute = (n.h, n.m);
        let (date, he) = (Date { y: n.y, m: n.mo as u32, d: n.d as u32 }, self.m.rtl);
        self.d.clock = format!("{}:{:02}", n.h, n.m);
        self.d.date = date.brief(he);
        self.d.weekday = date.weekday_name(he).into();
        self.d.day = date.d.to_string();
        self.d.month = format!("{} {}", date.month_name(he), date.y);
        self.d.hebrew = if he { date.hebrew() } else { String::new() };
        self.dirty = true;
    }
    fn alive(&mut self) { let (now, d) = (self.now(), &self.d); let (a, b) = (d.media.as_ref().is_some_and(|m| m.playing) || self.quiet.is_some_and(|q| now < q), d.timer.active()); self.m.activity(a, b, now) }

    pub fn on(&mut self, e: Ev) {
        let now = self.now();
        let was = (self.m.view, self.m.hidden, self.m.low());
        match e {
            Ev::Move(x, y) => {
                // What was dragged is gone, and with it the wider place: nothing of ours is there.
                if self.strip && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) | GetAsyncKeyState(VK_RBUTTON.0 as i32) } >= 0 { self.strip = false; self.touch(); if !has(&self.felt, POINT { x, y }) { return } }
                self.at = ((x - self.mid) as f32 / self.scale, (y - self.top) as f32 / self.scale);
                if self.pressed.is_some_and(|p| p.0 != POINT { x, y }) { self.pressed = None }
                if let Some((x, y, w, h)) = self.m.drop() && self.d.down.is_none() && (x..x + w).contains(&self.at.0) && (y..y + h).contains(&self.at.1) && !self.d.uses.is_empty() { self.m.using = view::using(&self.d, self.m.rtl); self.m.hud(Hud::Using, now) }
                self.m.pointer(Some(self.at), now);
                self.drag();
                // Pulled away while pressed: it goes along to wherever it is let go.
                if let (Some(Act::Shot(i)), Some(p)) = (self.d.down, self.last_move) && (self.at.0 - p.0).hypot(self.at.1 - p.1) > 6.0 { (self.d.down, self.last_move) = (None, None); note(Ev::Snap(Ask::Carry(i))) }
                if let (Some(a @ (Act::File(_) | Act::All)), Some(p)) = (self.d.down, self.last_move) && (self.at.0 - p.0).hypot(self.at.1 - p.1) > 6.0 { (self.d.down, self.last_move) = (None, None); note(Ev::Pull(a)) }
                let h = self.find();
                if h != self.d.hover { self.d.hover = h; self.dirty = true }
            }
            Ev::Leave => if !self.m.drag { self.gone(now) },
            Ev::Down if self.again.take().is_some_and(|(p, t)| { let c = cursor(); now < t && (c.x - p.x).abs() < 5 && (c.y - p.y).abs() < 5 }) => { self.d.down = None; note(Ev::Tool(Act::Launch)) }
            Ev::Down => {
                self.d.down = self.find();
                self.last_move = Some(self.at);
                self.pressed = Some((cursor(), false));
                match self.d.down {
                    Some(Act::Seek) => { self.m.drag = true; self.drag() }
                    Some(Act::Ruler) => { self.m.drag = true; self.d.timer.run = false; if self.d.timer.mode == 2 { self.d.timer.choose(0) } self.tag = self.d.timer.left / 60.0 }
                    Some(Act::Slide | Act::Level(_) | Act::Track | Act::Spot | Act::Good | Act::Fast | Act::Big) => { self.m.drag = true; self.drag() }
                    Some(a @ Act::Paper) => { self.m.drag = true; self.d.kit.pad.press = self.spot(a); note(Ev::Tool(a)) }
                    None if !self.m.is_open() && !self.m.view.asks() => self.m.open(self.m.page, false, now),
                    _ => {}
                }
                self.dirty = true;
            }
            Ev::Up => {
                let was = self.d.down.take();
                if self.m.drag {
                    self.m.drag = false;
                    match was {
                        Some(Act::Seek) => if let Some(m) = &self.d.media { let _ = self.orders.send(Order::Seek(m.pos / m.dur.max(1.0))); },
                        Some(Act::Ruler) => self.d.timer.set(self.tag.round()),
                        Some(a @ (Act::Track | Act::Spot | Act::Good)) => note(Ev::Tool(a)),
                        _ => {}
                    }
                    // Let go outside the notch: it may close now.
                    let mut p = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut p); }
                    let r = self.felt;
                    if !has(&r, p) { self.m.inside = true; self.m.pointer(None, now) }
                } else if was.is_some() && was == self.find() { self.act(was.unwrap()) }
                self.last_move = None;
                self.alive();
                self.dirty = true;
            }
            Ev::Wheel(n, _) if self.m.view == View::Hud(Hud::Light) => self.lights.ask(Do::Add(n * 0.05), &self.post),
            Ev::Wheel(n, true) => self.wheel(self.how.wheels[1], n),
            Ev::Wheel(n, _) => if self.m.is_open() {
                let pages: Vec<Page> = self.m.pages().collect();
                let i = pages.iter().position(|p| *p == self.m.page).unwrap_or(0) as i32 - n.signum() as i32;
                // A page that is longer than what is seen of it moves; the line of signs above it turns the pages.
                if self.m.view == View::Page(Page::Find) {}
                else if self.m.view == View::Page(Page::Read) && (self.m.stays || self.at.1 > 46.0) { self.d.kit.read.wheel(n); self.dirty = true }
                else if self.spot(Act::Paper).is_some_and(|p| p.0 >= 0.0 && p.1 >= 0.0 && p.0 < 400.0) { self.d.kit.pad.wheel(n); self.dirty = true }
                else if self.at.1 > 46.0 && self.d.kit.limit(self.m.page) > 0.5 { self.d.kit.wheel(self.m.page, n); self.dirty = true }
                else if now - self.m.born > 0.25 && let Some(p) = pages.get(i as usize) { self.m.open(*p, false, now) }
            } else { self.wheel(self.how.wheels[0], n) },
            Ev::Hotkey(KEY_OPEN) => if self.how.pages & 1 << Page::Find as u32 != 0 {} else if self.m.is_open() { self.shut() } else { self.m.open(self.m.page, true, now); self.escape(true) },
            Ev::Hotkey(KEY_ESC) => self.shut(),
            Ev::Hotkey(KEY_MIC) => self.hush(),
            Ev::Radio(a, on) => self.hears.say(Say::Radio(a, on)),
            Ev::Devices => self.hears.say(Say::Devices),
            // Said once when we begin to listen, and also when the cable is pulled: that is not somebody turning it.
            Ev::Bright(v) => if self.bright.replace(v).is_some_and(|w| w != v) && now > self.calm_until && self.d.down != Some(Act::Slide) && (self.d.light.t - v as f32 / 100.0).abs() > 0.012 { self.shine(v as f32 / 100.0) },
            Ev::Power => {
                let b = services::battery();
                if b.map(|b| b.1) != self.plugged.map(|b| b.1) { self.calm_until = now + 3.0 }
                self.d.battery = b;
                if let (Some((_, was)), Some((v, is))) = (self.plugged, b) {
                    if !self.how.power {} else if is != was { self.m.hud(if is { Hud::Charge } else { Hud::Unplugged }, now) } else if !is && v <= 20 && self.plugged.unwrap().0 > 20 { self.m.hud(Hud::LowBattery, now) }
                }
                self.plugged = b;
                self.dirty = true;
            }
            Ev::Beat => self.beat(now),
            Ev::Near => self.near(now, false),
            Ev::Screen => { self.on = screen_of(self.how.screens); if place(self.on) != (self.scale, self.mid, self.top) { self.rebuild() } self.lines() }
            _ => {}
        }
        self.dirty |= self.m.moving(now) || was != (self.m.view, self.m.hidden, self.m.low());
        self.touch();
    }
    /// Silences the microphone or lets it be heard, for all programs.
    fn hush(&mut self) {
        let Some(a) = &self.audio else { return };
        let now = self.now();
        match a.hushed() {
            Some(is) => { a.hush(!is); self.d.hushed = !is; self.m.hud(Hud::Mic, now) }
            None => self.say("mic-off", if self.m.rtl { "לא מצאתי מיקרופון" } else { "No microphone here" }.into()),
        }
        self.dirty = true;
    }
    /// The wheel over the island does what was chosen for it.
    fn wheel(&mut self, what: u8, n: f32) {
        let now = self.now();
        match what {
            0 => if let Some(a) = self.audio.as_ref().filter(|a| a.level().is_some()) { a.set(self.d.volume + n * 0.04); self.turn(false) },
            1 => self.lights.ask(Do::Add(n * 0.05), &self.post),
            // One song for a turn, not one for every notch of it.
            2 => if n != 0.0 && now - self.songs > 0.5 { let _ = self.orders.send(if n < 0.0 { Order::Next } else { Order::Prev }); self.songs = now },
            _ => return,
        }
    }
    /// Over an open page there is no moment of its own to show it, so a small bar comes over the page.
    fn turn(&mut self, light: bool) {
        let now = self.now();
        if self.m.is_open() { self.d.turned = Some((light, self.d.turned.filter(|t| t.0 == light).map_or(now, |t| t.1), now)); self.dirty = true }
    }
    /// Shows how bright it is now.
    fn shine(&mut self, v: f32) {
        let now = self.now();
        if self.m.view != View::Hud(Hud::Light) { self.d.light = Spring::new(v) }
        self.d.light.tune(0.22, 1.0);
        self.d.light.to(v);
        self.m.hud(Hud::Light, now);
        self.turn(true);
        self.dirty = true;
    }
    /// Shows the messages at hand: now, or when what is on is over.
    fn ring(&mut self) {
        let now = self.now();
        if self.d.pile.all.is_empty() { self.waits = false; return }
        self.waits = self.m.is_open() || self.m.hidden || matches!(self.m.view, View::Hud(Hud::Shot | Hud::Pick | Hud::Count | Hud::Light | Hud::Mic | Hud::Update | Hud::Drop | Hud::Aim));
        if !self.waits { self.m.toast = view::toast(&self.d); self.m.aim(); self.m.hud(Hud::Toast, now) }
        self.dirty = true;
    }
    /// The messages were dealt with. Those that were opened also leave the list of Windows.
    fn over(&mut self, read: bool) {
        if read { self.hears.say(Say::Gone(self.d.pile.all.iter().map(|t| t.id).collect())) }
        let now = self.now();
        (self.waits, self.copied_at) = (false, None);
        if self.m.view == View::Hud(Hud::Toast) { self.m.inside = false; self.m.close(now) }
    }
    /// Shows a moment as an example, right when it is chosen in the settings.
    pub fn example(&mut self, h: Hud) {
        let he = self.m.rtl;
        match h {
            Hud::Blue => { self.d.blue = Some(crate::ears::Blue { name: if he { "האוזניות שלי" } else { "My headphones" }.into(), kind: noon::gear::Kind::Ears, battery: Some(86), told: crate::ears::Told::On }); self.m.blue = (360.0, 82.0) }
            Hud::Using => { if self.d.uses.is_empty() { self.d.uses = vec![noon::gear::Use { who: if he { "תוכנה" } else { "A program" }.into(), cam: true, mic: true }]; self.d.sample = true } self.m.using = view::using(&self.d, he) }
            Hud::Toast => { self.d.pile.add(noon::toast::Toast { id: 0, app: "Noon".into(), key: "noon".into(), title: if he { "נועה" } else { "Noa" }.into(), body: if he { "ככה נראית הודעה באי. לוחצים והתוכנה נפתחת" } else { "This is how a message looks. Press it to open the program" }.into() }, false); (self.d.sign, self.d.code) = (None, None); self.m.toast = view::toast(&self.d) }
            Hud::Meet => self.d.kit.diary.meet = Some(noon::ics::Event { start: crate::day::minutes() + 5, end: 0, title: if he { "סקירת עיצוב" } else { "Design review" }.into(), place: "Google Meet".into(), link: Some(String::new()), whole: false }),
            Hud::Tired => self.d.kit.diary.tired = 60,
            Hud::Mind => self.d.kit.diary.mind = Some(noon::tasks::Task { text: if he { "להתקשר למוסך" } else { "Call the garage" }.into(), at: Some(crate::day::minutes()), ..Default::default() }),
            Hud::Wet => { let at = crate::day::minutes(); self.d.kit.diary.wet = Some((at + 20, at + 110, 13.0)) }
            Hud::Eve => { let k = &mut self.d.kit.diary; let at = crate::day::minutes(); k.eve = Some(noon::feast::Rest { from: at + 30, ..k.rest.unwrap_or(noon::feast::Rest { first: 2, last: 2, from: 0, to: 0 }) }) }
            Hud::Mic => self.d.hushed = self.audio.as_ref().and_then(|a| a.hushed()).unwrap_or(false),
            _ => {}
        }
        if h == Hud::Lang { self.d.lang = (services::language(0x409), services::language(0x40d)) }
        let now = self.now();
        self.m.hud(h, now);
        self.dirty = true;
        self.touch();
    }
    /// Says that game mode began or ended. The one word that may show above a full screen.
    pub fn game(&mut self, on: bool) {
        let now = self.now();
        self.m.close(now);
        (self.d.game, self.above, self.m.hidden) = (on, now + GAME_SAYS + 0.6, false);
        self.m.hud(Hud::Game, now);
        self.felt = RECT::default();
        self.dirty = true;
        self.touch();
    }
    /// A timer that went on while Noon was away.
    pub fn go_on(&mut self, t: Timer) { self.d.timer = t; self.alive(); self.dirty = true }
    pub fn say(&mut self, icon: &'static str, words: String) { let now = self.now(); self.d.note = (icon, words); self.m.hud(Hud::Note, now); self.dirty = true }
    pub fn shut(&mut self) { let now = self.now(); self.m.close(now); self.escape(false) }
    fn find(&self) -> Option<Act> {
        if !self.m.is_open() && !self.m.view.asks() { return None }
        let (x, y) = (self.at.0 + view::W / 2.0, self.at.1);
        self.hits.iter().rev().find(|h| x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h).map(|h| h.act)
    }
    /// Where the mouse is, from the corner of something.
    pub fn spot(&self, a: Act) -> Option<(f32, f32)> { self.hits.iter().rev().find(|h| h.act == a).map(|h| (self.at.0 + view::W / 2.0 - h.x, self.at.1 - h.y)) }
    fn drag(&mut self) {
        if !self.m.drag { return }
        match self.d.down {
            Some(Act::Seek) => if let (Some(m), Some(h)) = (&mut self.d.media, self.hits.iter().find(|h| h.act == Act::Seek)) { m.pos = ((self.at.0 + view::W / 2.0 - h.x - 4.0) / (h.w - 8.0)).clamp(0.0, 1.0) * m.dur },
            Some(Act::Slide) => if let Some(h) = self.hits.iter().find(|h| h.act == Act::Slide) { let v = ((self.at.0 + view::W / 2.0 - h.x - 6.0) / (h.w - 12.0)).clamp(0.0, 1.0); if (v - self.d.light.t).abs() > 0.004 { self.d.light = Spring::new(v); self.lights.ask(Do::Set(v), &self.post) } },
            Some(a @ Act::Level(i)) => if let Some(h) = self.hits.iter().find(|h| h.act == a) { let v = ((self.at.0 + view::W / 2.0 - h.x - 6.0) / (h.w - 12.0)).clamp(0.0, 1.0); if self.d.kit.voices.get(i as usize).is_some_and(|s| (s.level - v).abs() > 0.004 || s.mute) { note(Ev::Level(i, v)) } },
            Some(a @ (Act::Track | Act::Spot)) => if let Some(h) = self.hits.iter().find(|h| h.act == a) { let e = if a == Act::Track { 6.0 } else { 8.0 }; self.d.kit.peek.hand = Some(((self.at.0 + view::W / 2.0 - h.x - e) / (h.w - 2.0 * e)).clamp(0.0, 1.0)) },
            Some(Act::Good) => if let Some(h) = self.hits.iter().find(|h| h.act == Act::Good) {
                let v = ((self.at.0 + view::W / 2.0 - h.x - 14.0) / (h.w - 28.0)).clamp(0.0, 1.0);
                let v = 20 + ((if self.m.rtl { 1.0 - v } else { v }) * 80.0).round() as u8;
                if v != self.d.kit.peek.good { self.d.kit.peek.good = v; note(Ev::Tool(Act::Good)) }
            },
            Some(a @ (Act::Fast | Act::Big)) => if let Some(h) = self.hits.iter().find(|h| h.act == a) {
                let v = ((self.at.0 + view::W / 2.0 - h.x - 14.0) / (h.w - 28.0)).clamp(0.0, 1.0);
                let v = if self.m.rtl { 1.0 - v } else { v };
                if a == Act::Fast { self.d.kit.read.fast = v } else { let ty = self.types(); self.d.kit.read.grow(v, ty.as_deref(), self.m.rtl) }
                note(Ev::Tool(a))
            },
            Some(Act::Paper) => if self.last_move != Some(self.at) { self.last_move = Some(self.at); note(Ev::Tool(Act::Trace)) },
            Some(Act::Ruler) => if let Some(p) = self.last_move && p != self.at { self.tag = (self.tag - (self.at.0 - p.0) / 11.0).clamp(1.0, 90.0); self.d.timer.total = self.tag * 60.0; self.d.timer.left = self.d.timer.total; self.last_move = Some(self.at) },
            _ => {}
        }
        self.dirty = true;
    }
    /// What plays and what is counted go on while nothing is drawn. Before something changes there, the time until now has to be in it.
    fn pass(&mut self, now: f64) -> bool {
        let done = self.d.timer.tick((now - self.beat) as f32);
        let pos = self.song_at();
        if let Some(m) = &mut self.d.media { m.pos = pos }
        self.beat = now;
        done
    }
    /// Where in the song we are, in seconds, and what is left on the timer: also between two pictures.
    pub fn song_at(&self) -> f32 { self.d.media.as_ref().map_or(0.0, |m| if m.playing && !self.m.drag { let p = m.pos + (self.now() - self.beat).max(0.0) as f32; if m.dur > 0.0 { p.min(m.dur) } else { p } } else { m.pos }) }
    pub fn left(&self) -> f32 { let t = &self.d.timer; if t.run { (t.left - (self.now() - self.beat).max(0.0) as f32).max(0.0) } else { t.left } }
    /// The picture of the song as it came.
    pub fn sleeve(&self) -> Option<&[u8]> { self.art.as_deref() }
    /// Something pressed that is not on the island.
    pub fn press(&mut self, a: Act) { let now = self.now(); self.pass(now); self.act(a); self.alive(); self.again() }
    fn act(&mut self, a: Act) {
        let now = self.now();
        match a {
            Act::Go(p) | Act::Tile(p) => self.m.open(p, false, now),
            Act::Play => { if let Some(m) = &mut self.d.media { m.playing = !m.playing } let _ = self.orders.send(Order::Toggle); }
            Act::Player(i) => { let _ = self.orders.send(Order::Pick(i)); }
            Act::Next => { let _ = self.orders.send(Order::Next); }
            Act::Prev => { let _ = self.orders.send(Order::Prev); }
            Act::Timer => { let t = &mut self.d.timer; if t.left <= 0.0 { t.left = t.total } t.run = !t.run }
            Act::Mode(m) => self.d.timer.choose(m),
            Act::Seek | Act::Ruler | Act::Slide | Act::Level(_) | Act::Paper | Act::Trace | Act::Track | Act::Spot | Act::Good | Act::Fast | Act::Big => {}
            Act::Mic => self.hush(),
            Act::Row(_) => {}
            Act::Hour(_) | Act::Gauge(..) => {}
            Act::Cup(_) | Act::Drunk | Act::Spend | Act::Unspend | Act::Kind(_) | Act::Usage(_) | Act::Connect(_) | Act::Month(_) | Act::Day(_) | Act::Week | Act::Join(_) | Act::Attend | Act::Write | Act::Check(_) | Act::Erase(_) | Act::Did | Act::Wait => note(Ev::Tool(a)),
            Act::Shut => self.over(false),
            Act::Open => { if let Some(t) = self.d.pile.all.last() && t.id != 0 { crate::ears::open(t.key.clone()) } self.over(true) }
            Act::Code => if let Some(c) = &self.d.code { self.d.copied = services::copy(self.feel, c, true); if self.d.copied { self.copied_at = Some(now + 1.1) } },
            Act::Update => note(Ev::Update),
            Act::Shots => { self.d.done = (false, false); self.lay(); self.m.hud(Hud::Shot, now) }
            Act::Shot(i) => note(Ev::Snap(Ask::Edit(i))),
            Act::Edit => note(Ev::Snap(Ask::Edit(self.d.shots.len().saturating_sub(1) as u8))),
            Act::Keep => note(Ev::Snap(Ask::Keep)),
            Act::Clear => note(Ev::Snap(Ask::Clear)),
            Act::Way(w) => note(Ev::Snap(Ask::Way(w))),
            Act::Cancel => note(Ev::Snap(Ask::Cancel)),
            Act::File(_) | Act::Rid(_) | Act::All | Act::Clean | Act::Paste(_) | Act::Pin(_) | Act::Retouch(_) | Act::Of(_) | Act::Find | Act::Quiet(_) | Act::Out(_) | Act::Ask | Act::Take(_) | Act::Used(_) | Act::Aim | Act::Rest | Act::Copy(_) | Act::Back(_) | Act::Jot | Act::Aloud | Act::Read | Act::Again | Act::Fill | Act::Leaf(_) | Act::Fresh | Act::Bin | Act::Undo | Act::Stain(_) | Act::Phone | Act::Side(_) | Act::Form(_) | Act::Make | Act::Halt | Act::Launch | Act::Roll | Act::Sheet(_) => note(Ev::Tool(a)),
        }
    }
    /// A page is open and the mouse is elsewhere: a click there closes it. `click`: Windows says there was one.
    fn near(&mut self, now: f64, click: bool) {
        let on = self.m.is_open() && !self.m.inside && !self.m.stays && !self.m.came;
        if on != self.near.is_some() { unsafe { if on { SetTimer(Some(self.feel), NEAR, 30, None); } else { let _ = KillTimer(Some(self.feel), NEAR); } } self.near = on.then_some(true); return self.clicked() }
        let Some(was) = self.near else { return };
        let k = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 };
        let down = k & 0x8000 != 0;
        self.near = Some(down);
        // The press that turned a page was not elsewhere, even if the page moved in from under it.
        if (click || k & 1 != 0 || down && !was) && !self.m.drag && now - self.m.turned > 1.2 { self.shut() }
    }
    /// Three times a second: the few things Windows has no message for.
    fn beat(&mut self, now: f64) {
        self.words();
        unsafe {
            let h = GetForegroundWindow();
            if h.0 as isize != self.front {
                self.front = h.0 as isize;
                // Another window may have climbed above us.
                if !self.lent { self.climb() }
            }
            self.follow();
            let filled = filled(h);
            if self.how.screens == 2 && filled != self.film { self.film = filled; self.lines() }
            let full = self.lent || !self.m.stays && now > self.above && filled == Some(self.on);
            if full != self.m.hidden {
                self.m.hidden = full;
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                crate::app::log(&format!("{} for {} {}x{}", if full { "hides" } else { "is back" }, class_of(h), r.right - r.left, r.bottom - r.top));
                if full { self.shut() }
                self.m.aim();
                self.felt = RECT::default();
            }
            // Windows does not always say that the mouse left, when the window changed under it.
            if self.m.inside && !self.m.drag && !has(&self.felt, cursor()) { self.gone(now) }
            // Opened from the keyboard: a click anywhere else closes it.
            let (left, right) = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16, GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16);
            let click = left & 1 != 0;
            // Something is on its way, maybe to us. Looked at only while a button is held.
            self.strip = self.takes && !self.m.hidden && (left | right) & 0x8000 != 0 && crate::drop::going();
            // Closed in some other way than by the key.
            if self.esc && !self.m.is_open() { self.escape(false) }
            self.near(now, click);
        }
        // While we have the keyboard its language is our own business.
        if self.front != self.feel.0 as isize && let Some(l) = services::keyboard() && l != self.lang {
            if self.lang != 0 {
                self.d.lang = (services::language(self.lang), services::language(l));
                if self.how.lang { self.m.hud(Hud::Lang, now); self.dirty = true }
            }
            self.lang = l;
        }
        // Asking is not free, so only after a press, and now and then in case one was missed.
        if services::locked() { self.lamps = 0.0 }
        let locks = if now >= self.lamps { self.lamps = now + 5.0; services::locks() } else { None }.unwrap_or((self.d.caps, self.d.num));
        if locks != (self.d.caps, self.d.num) {
            let caps = locks.0 != self.d.caps;
            (self.d.caps, self.d.num) = locks;
            if if caps { self.how.caps } else { self.how.num } { self.m.hud(if caps { Hud::Caps } else { Hud::Num }, now); self.dirty = true }
        }
        if self.quiet.is_some_and(|q| now >= q) { self.quiet = None; self.alive() }
        if self.copied_at.is_some_and(|t| now >= t) { self.over(false) }
        // Nobody sees the bars any more, so nobody listens either.
        if self.sound.is_some() && now > self.unseen + 1.5 { self.sound = None }
        if self.d.sample && self.m.view != View::Hud(Hud::Using) { self.d.uses.clear(); self.d.sample = false }
        self.prove(now);
        if self.stage.is_none() && self.trim_at.is_some_and(|t| now >= t) { self.trim_at = None; services::trim() }
    }
    /// Looks at the real screen the first time it is down: is the notch truly there? If not, draws it the simple way.
    fn prove(&mut self, now: f64) {
        // While others may not see it, neither can we.
        if self.looks > 3 || self.plain || self.secret || self.stage.is_none() || self.m.hidden || self.m.low() || self.m.moving(now) { return }
        let y = self.top + ((self.m.y.v + self.m.h.v - 5.0) * self.scale) as i32;
        let dark = seen(&[-40.0f32, 0.0, 40.0].map(|x| POINT { x: self.mid + (x * self.scale) as i32, y })).iter().all(|c| [0, 8, 16].iter().all(|s| (c >> s) & 255 < 40));
        if dark { self.looks = 9; return }
        self.looks += 1;
        if self.looks == 4 { crate::app::log("the notch did not show; drawing it the simple way"); self.plain = true; self.rebuild() }
    }
    fn hear(&mut self) {
        while let Ok(n) = self.news.try_recv() {
            let now = self.now();
            self.dirty = true;
            match n {
                News::Volume(v, mute) => {
                    let new = (v - self.d.volume).abs() > 0.002 || mute != self.d.muted;
                    (self.d.volume, self.d.muted) = (v, mute);
                    self.d.shown_volume.tune(0.22, 1.0);
                    self.d.shown_volume.to(v);
                    if new && self.how.volume { self.waits |= self.m.view == View::Hud(Hud::Toast); self.m.hud(Hud::Volume, now) }
                }
                News::Device => if let Some(a) = &mut self.audio { a.follow(); if let Some((v, m)) = a.level() { (self.d.volume, self.d.muted) = (v, m); self.d.shown_volume = Spring::new(v) } },
                News::Update(crate::update::Found::Ready(v)) => if self.d.update.as_ref() != Some(&v) { self.d.update = Some(v); self.m.hud(Hud::Update, now) },
                News::Snap(m) => self.mail.push(m),
                News::Kit(m) => self.kits.push(m),
                News::Day(m) => self.days.push(m),
                News::Load(m) => self.loads.push(m),
                News::Find(m) => self.finds.push(m),
                News::Peer(m) => self.peers.push(m),
                News::Mic(off) => if off != self.d.hushed { self.d.hushed = off; if self.how.mic { self.m.hud(Hud::Mic, now) } },
                News::Light(Some(v)) => if self.d.down != Some(Act::Slide) { self.bright = Some((v * 100.0).round() as u32); self.shine(v) },
                News::Light(None) => self.say("sun", if self.m.rtl { "המסך הזה לא מאפשר" } else { "This screen does not allow it" }.into()),
                News::Uses(u) => {
                    let more = u.iter().any(|n| !self.d.uses.iter().any(|o| o.who == n.who && (o.cam || !n.cam) && (o.mic || !n.mic)));
                    (self.d.uses, self.d.sample) = (u, false);
                    self.m.dot = !self.d.uses.is_empty();
                    self.m.using = view::using(&self.d, self.m.rtl);
                    if more { self.m.hud(Hud::Using, now) } else if self.m.view == View::Hud(Hud::Using) && !self.m.dot { self.m.close(now) }
                    self.m.aim();
                    self.dirty = true;
                }
                News::Around(a) => self.d.around = a,
                News::Blue(b) => {
                    if !self.how.blue { continue }
                    use crate::ears::Told;
                    // The battery is often known only a little later: then it joins what is on show, or says nothing.
                    let shown = self.m.view == View::Hud(Hud::Blue) && self.d.blue.as_ref().is_some_and(|o| o.name == b.name);
                    if b.told == Told::More { if let Some(o) = self.d.blue.as_mut().filter(|_| shown) { o.battery = b.battery; self.m.blue = (360.0, 82.0); self.m.aim() } continue }
                    self.m.blue = if b.told == Told::Off { (300.0, 58.0) } else if b.battery.is_some() { (360.0, 82.0) } else { (310.0, 74.0) };
                    self.d.blue = Some(b);
                    self.m.aim();
                    self.m.hud(Hud::Blue, now);
                }
                News::Toast(t, art) => {
                    if !self.choice.lets(&t.key) || !self.how.toasts { continue }
                    if !self.wrote.contains(&t.key) { self.wrote.push(t.key.clone()) }
                    let joins = self.waits || self.m.view == View::Hud(Hud::Toast);
                    self.d.code = noon::toast::code(&t.title, &t.body);
                    (self.d.copied, self.copied_at) = (false, None);
                    self.d.sign = art.map(|a| (a, None));
                    self.d.pile.add(t, joins);
                    self.upload();
                    self.ring();
                }
                News::Update(crate::update::Found::Newest) => { let v = noon::release::VERSION; self.say("check", if self.m.rtl { format!("הגרסה הכי חדשה, {v}") } else { format!("Up to date, {v}") }) }
                News::Update(crate::update::Found::Failed) => self.say("globe", if self.m.rtl { "לא הצלחתי לבדוק כרגע" } else { "Could not check right now" }.into()),
                News::Players(all, who) => {
                    let mut was = std::mem::take(&mut self.d.bands);
                    self.d.bands = all.into_iter().map(|p| { let b = was.iter().position(|b| b.id == p.id).map(|i| was.swap_remove(i)).unwrap_or_else(|| view::deck::Band { name: noon::players::name(&p.id), id: p.id, ..Default::default() }); view::deck::Band { title: p.title, on: p.on, ..b } }).collect();
                    self.d.who = who;
                    let n = self.d.bands.len();
                    // The page grows or shrinks under the mouse: that is not leaving.
                    if n != self.m.players { self.m.players = n; if self.m.is_open() { if self.m.inside { self.m.turned = now } self.m.aim() } }
                }
                News::Face(id, name, sign) => {
                    let art = sign.as_ref().and_then(|p| self.art(p));
                    if let Some(b) = self.d.bands.iter_mut().find(|b| b.id == id) { if let Some(n) = name { b.name = n } (b.sign, b.art) = (sign, art) }
                }
                News::Music(None) => { self.d.media = None; (self.art, self.cover) = (None, 0); self.quiet = None; self.alive() }
                News::Music(Some(t)) => {
                    // Many players name a song a moment before it plays. It counts as new until it does.
                    if t.new { self.newly = now > 5.0 }
                    let (new, music) = (self.newly && t.playing, !noon::players::film(&t.by) && self.m.pages().any(|p| p == Page::Music));
                    if new { self.newly = false }
                    if t.new { (self.art, self.cover) = (None, 0) }
                    // The picture itself waits as the small file it came in, until there is something to draw it with.
                    if let Some(a) = t.art { self.tint = Pics::new().and_then(|p| p.decode(&a, 96)).map_or(self.tint, |a| a.accent()); self.cover = crate::board::mark(&a); self.art = Some(a) }
                    let was = self.d.media.as_ref().is_some_and(|m| m.playing);
                    let tint = if self.art.is_some() { self.tint } else { hex(0x8fb4ff, 1.0) };
                    let pos = if self.m.drag { self.d.media.as_ref().map_or(t.pos, |m| m.pos) } else { t.pos };
                    self.d.media = Some(Media { by: t.by, title: t.title, artist: t.artist, pos, dur: t.dur, playing: t.playing, art: None, tint });
                    self.upload();
                    // Paused: keep the cover on show for a while, then let it go.
                    self.quiet = if t.playing { None } else if was { Some(now + 12.0) } else { self.quiet };
                    self.alive();
                    // Another song: its page comes by itself for a moment. For a film only the little picture.
                    if new && self.how.song { if music { self.m.come(Page::Music, 3.8 * self.m.stay as f64, now) } else { self.m.peek(3.2, now) } }
                }
            }
        }
        self.touch();
    }
    fn pace(&self) -> Pace {
        if self.dirty { return Pace::Full }
        let (now, low) = (self.now(), self.m.low() || self.m.hidden);
        let music = self.d.media.as_ref().is_some_and(|m| m.playing);
        let shown = !low && matches!(self.m.view, View::Rest(Rest::Music) | View::Page(Page::Music));
        // Something moves in the sky. Clouds drift so slowly that nobody sees more pictures than these; rain and snow fall fast.
        if !low && !self.m.calm && self.m.view == View::Page(Page::Sky) && let Some(s) = &self.d.kit.diary.sky { return Pace::Easy(if s.falls(self.d.kit.diary.there()) { EASY } else { 0.1 }) }
        if self.m.view == View::Page(Page::Read) && !self.m.hidden && self.d.kit.read.goes() { return Pace::Easy(EASY) }
        if let Some(t) = self.copied_at && now >= t { return Pace::Full }
        if self.waits && matches!(self.m.view, View::Rest(_)) && !self.m.hidden { return Pace::Full }
        if music && shown || shown && self.d.bars.iter().any(|b| *b > 0.01) || self.level > 0.01 && !low && self.m.view == View::Rest(Rest::Music) { return Pace::Easy(EASY) }
        let mut t = self.m.next();
        let mut at = |n: f64| t = Some(t.map_or(n, |t| t.min(n)));
        // On the line only whole steps can be seen: a pixel of the song, a pixel of the timer.
        let step = |all: f32| (all as f64 / (LINE.0 * self.scale) as f64).max(1.0);
        if view::fresh(&self.d, self.m.view, self.last) > 0.0 && let Some(t) = view::since(&self.d, self.m.view) { at((t + view::FRESH.0 + if self.m.calm { view::FRESH.1 } else { 0.0 }).max(self.last) + 0.01) }
        if self.d.timer.run { at(if low { self.last + step(self.d.timer.total).min(self.d.timer.left.max(0.0) as f64 + 0.01) } else { now + 0.05f64.max((self.d.timer.left % 1.0) as f64 + 0.01) }) }
        if music && !low && self.m.view == View::Page(Page::Home) { at(self.last + 1.0) }
        if low && !self.m.hidden && self.m.tuck == Tuck::Line && music && !self.d.timer.active() { at(self.last + step(self.d.media.as_ref().map_or(0.0, |m| m.dur)).max(2.0)) }
        if self.stage.is_some() && let Some(r) = self.rest_at { at(r + linger()) }
        t.map_or(Pace::Sleep, Pace::Until)
    }
    /// The bars follow what plays. Listens only while they are seen, and a moment longer in case the mouse comes right back.
    fn tune(&mut self, now: f64, step: f32) {
        let plays = self.d.media.as_ref().is_some_and(|m| m.playing);
        let seen = self.d.look < 3 && !self.m.low() && !self.m.hidden && matches!(self.m.view, View::Rest(Rest::Music) | View::Page(Page::Music));
        if seen && plays { self.unseen = now }
        // It ends when the speakers change: then again. Where it never worked, not again and again.
        if let Some(s) = self.sound.as_ref().filter(|s| s.over()) { (self.deaf, self.sound) = (now + if s.heard() { 1.0 } else { 60.0 }, None) }
        if seen && plays && self.sound.is_none() && now >= self.deaf { self.sound = Listen::new() }
        if self.sound.is_some() && now > self.unseen + 1.5 { self.sound = None }
        if !seen { return }
        let mut to = [0.0; crate::listen::BARS];
        match &self.sound {
            Some(s) if plays && s.heard() => to = s.bars(),
            // Not every player lets its sound be heard. Then at least how loud it is moves them.
            _ if plays => { let l = self.audio.as_ref().map_or(0.0, |a| a.loud()).sqrt(); for (i, b) in to.iter_mut().enumerate() { let k = i as f64; *b = l * (1.0 - 0.45 * i as f32 / crate::listen::BARS as f32) * (0.55 + 0.45 * ((now * (5.0 + k * 0.37 % 4.0) + k * 1.7).sin() * (now * 2.3 + k * 0.6).cos()) as f32) } }
            _ => {}
        }
        noon::sound::follow(&mut self.d.bars, &to, step);
    }
    /// Moves everything on by the time that really passed, and draws it.
    fn frame(&mut self) -> Result<()> {
        let now = self.now();
        let step = (now - self.last).min(0.05) as f32;
        let changed = self.dirty;
        self.gap = (self.dirty && self.seen).then_some((now - self.last) as f32 * 1000.0);
        self.last = now;
        let mut moving = self.m.tick(now, step);
        if self.pass(now) { self.m.hud(Hud::TimerDone, now); self.alive(); moving = true; unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } }
        // The big digits roll, always the short way round.
        let s = self.d.timer.shown() as u32;
        for (i, d) in [s / 600 % 10, s / 60 % 10, s / 10 % 6, s % 10].into_iter().enumerate() {
            let o = &mut self.d.odo[i];
            let delta = (d as f32 - o.t).rem_euclid(10.0);
            if delta.abs() > 0.01 && delta < 9.99 { let t = o.t + if delta > 5.0 { delta - 10.0 } else { delta }; o.tune(0.36, 0.86); o.to(t) }
            o.step(step);
            if o.rest(0.004) { o.snap() } else if self.m.view == View::Page(Page::Focus) { moving = true }
        }
        self.d.shown_volume.step(step);
        if self.d.shown_volume.rest(0.002) { self.d.shown_volume.snap() } else { moving = true }
        if self.waits && matches!(self.m.view, View::Rest(_)) && !self.m.hidden { self.ring() }
        if let Some((.., last)) = self.d.turned { if now > last + view::TURNED { self.d.turned = None } moving = true }
        // The white edge of the newest picture goes.
        if !self.m.calm { let k = view::fresh(&self.d, self.m.view, now); if k > 0.0 && k < 1.0 { moving = true } }
        self.d.light.step(step);
        if self.d.light.rest(0.002) { self.d.light.snap() } else { moving = true }
        self.d.kit.scroll.step(step);
        if self.d.kit.scroll.rest(0.3) { self.d.kit.scroll.snap() } else { moving = true }
        self.d.kit.tally.level.step(step);
        if self.d.kit.tally.level.rest(0.002) { self.d.kit.tally.level.snap() } else { moving = true }
        self.d.kit.pad.scroll.step(step);
        if self.d.kit.pad.scroll.rest(0.3) { self.d.kit.pad.scroll.snap() } else { moving = true }
        if self.m.view == View::Page(Page::Read) && self.d.kit.read.step(step, self.m.calm) { moving = true }
        self.tune(now, step);
        // How they look is only read once they are seen.
        if self.m.view == View::Page(Page::Music) { for b in self.d.bands.iter_mut().filter(|b| !b.asked) { b.asked = true; services::face(self.post.clone(), b.id.clone()) } }
        if self.m.view == View::Rest(Rest::Music) && (self.d.look > 2 || self.sound.as_ref().is_none_or(|s| !s.heard())) {
            let on = self.d.media.as_ref().is_some_and(|m| m.playing);
            let loud = if on { self.audio.as_ref().map_or(0.0, |a| a.loud()).sqrt() } else { 0.0 };
            self.level += (loud - self.level) * (1.0 - (-step / if loud > self.level { 0.03 } else { 0.16 }).exp());
            for (i, b) in self.d.eq.iter_mut().enumerate() {
                let w = 0.62 + 0.38 * ((now * [7.3, 9.1, 11.7, 8.3, 10.1][i] + i as f64 * 1.7).sin() as f32) * [0.8, 0.9, 1.0, 0.9, 0.8][i];
                *b = (self.level * 1.15 * w).clamp(0.0, 1.0);
            }
        }
        self.touch();
        self.dirty = moving;
        let out = self.m.low() || self.m.hidden;
        if self.stage.is_none() {
            // Out of the way and asleep: the line is all there is, no need to wake the card for a flight nobody sees.
            if out { self.m.settle(); self.dirty = false; return self.draw_line() }
            self.wake()?;
            self.whole = (0, 0);
        }
        // Nothing of ours stays above a film or a game, not even an empty window.
        let show = !(self.m.hidden && !moving);
        let repeats = matches!(self.pace(), Pace::Easy(_)) && matches!(self.m.view, View::Page(_));
        let s = self.stage.as_mut().unwrap();
        if show != self.shown { self.shown = show; unsafe { let _ = ShowWindow(s.c.hwnd, if show { SW_SHOWNA } else { SW_HIDE }); } }
        let from = Instant::now();
        // Once the whole, and then only what moves by itself. The whole again when the song is a second older, and now and then, should anything else have changed.
        let tick = match (self.m.view, &self.d.media) { (View::Page(Page::Music), Some(m)) => m.pos as i64, _ => (now / 10.0) as i64 };
        if changed || moving || tick != self.whole.1 { self.whole = (0, tick) }
        self.whole.0 = match self.whole.0 {
            n if n > 0 && !s.g.still.under.is_empty() => { s.again(&self.m, &self.d, self.last, self.scale, n == 1)?; 2 }
            _ => { s.draw(&self.m, &self.d, self.last, self.scale, &mut self.hits, repeats)?; repeats as u8 }
        };
        if self.drew.len() < 2000 { self.drew.push(from.elapsed().as_secs_f32() * 1000.0) }
        // The line made by hand leaves once this one is surely there.
        if self.seen && self.line_on { self.line_on = false; unsafe { let _ = ShowWindow(self.line, SW_HIDE); } }
        // The buttons may have moved under a resting mouse.
        let h = if self.m.inside { self.find() } else { None };
        if h != self.d.hover && !self.m.drag { self.d.hover = h; self.dirty = true }
        self.seen = true;
        self.rest_at = if out && !moving { Some(self.rest_at.unwrap_or(now)) } else { None };
        if self.rest_at.is_some_and(|r| now >= r + linger()) { self.sleep() }
        Ok(())
    }
    /// For the report: which way it draws, and whether the screen really showed it.
    pub fn how(&self) -> String {
        let way = if self.woke.is_empty() { "not opened yet".into() } else { format!("{}, soft edges {}, seen on screen {}", if self.plain { "simple" } else { "composition" }, !self.sharp, self.looks == 9) };
        let mut w = self.woke.clone();
        w.sort_by(f32::total_cmp);
        if w.is_empty() { way } else { format!("{way}\nWaking the graphics: {} times, usual {:.0} ms, longest {:.0} ms", w.len(), w[w.len() / 2], w[w.len() - 1]) }
    }
    pub fn simpler(&mut self) { self.sharp = true; if let Some(s) = &mut self.stage { s.g.stop_blur() } self.dirty = true }
    /// Milliseconds between the last two frames of one movement.
    pub fn took(&mut self) -> Option<f32> { self.gap.take() }
    /// What words are measured with, while there is something to draw on.
    pub fn types(&self) -> Option<std::rc::Rc<crate::gfx::Type>> { self.stage.as_ref().map(|s| s.g.dev.ty.clone()) }
    pub fn feel(&self) -> HWND { self.feel }
    pub fn scale(&self) -> f32 { self.scale }
}

fn cursor() -> POINT { let mut p = POINT::default(); let _ = unsafe { GetCursorPos(&mut p) }; p }
fn has(r: &RECT, p: POINT) -> bool { p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom }
fn main_screen() -> HMONITOR { unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) } }
/// The screen the island belongs on now.
fn screen_of(which: u8) -> HMONITOR { if which == 1 { main_screen() } else { unsafe { MonitorFromPoint(cursor(), MONITOR_DEFAULTTONEAREST) } } }
/// Every screen there is.
pub fn screens() -> Vec<HMONITOR> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> windows::core::BOOL { unsafe { (*(p.0 as *mut Vec<HMONITOR>)).push(m) } true.into() }
    let mut v: Vec<HMONITOR> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut v as isize)) };
    v
}
/// Scale, centre and top of a screen.
fn place(m: HMONITOR) -> (f32, i32, i32) {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (x as f32 / 96.0, (i.rcMonitor.left + i.rcMonitor.right) / 2, i.rcMonitor.top)
    }
}
/// The user asked Windows for less motion.
fn calm() -> bool {
    if cfg!(debug_assertions) && std::env::var_os("NOON_CALM").is_some() { return true }
    let mut on = windows::core::BOOL(1);
    unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&mut on as *mut windows::core::BOOL).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    !on.as_bool()
}
pub fn class_of(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
/// The part of its screen a window of ours may fill: all but the taskbar.
pub fn room(h: HWND) -> RECT { room_on(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY) }) }
/// The corner of the screen it is on.
pub fn home(h: HWND) -> POINT { unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut i); POINT { x: i.rcMonitor.left, y: i.rcMonitor.top } } }
pub fn room_on(m: HMONITOR) -> RECT {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() { return RECT { right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) - 2, ..Default::default() } }
        let mut r = i.rcWork;
        // A taskbar that hides itself needs a line to come back by, and a window that covers everything would be taken for a film.
        if r == i.rcMonitor { r.bottom -= 2 }
        r
    }
}
/// The screen that a film, a game or a presentation covers. The desktop itself does not count.
fn filled(h: HWND) -> Option<HMONITOR> { covers(h).then(|| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONULL) }) }
/// The windows of programs that can be seen now, the front one first.
pub fn windows() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> windows::core::BOOL {
        unsafe {
            let (mut hidden, mut r, ex) = (0u32, RECT::default(), GetWindowLongW(h, GWL_EXSTYLE) as u32);
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || GetWindowRect(h, &mut r).is_err() || r.right - r.left < 60 || r.bottom - r.top < 40 { return true.into() }
            let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
            if hidden == 0 && !matches!(class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Noon") { (*(p.0 as *mut Vec<isize>)).push(h.0 as isize) }
            true.into()
        }
    }
    let mut all: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all
}
/// The same on any screen.
pub fn covers(h: HWND) -> bool {
    unsafe {
        if h.is_invalid() || !IsWindowVisible(h).as_bool() { return false }
        let mut r = RECT::default();
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if m.is_invalid() || GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(m, &mut i).as_bool() { return false }
        let s = i.rcMonitor;
        if r.left > s.left || r.top > s.top || r.right < s.right || r.bottom < s.bottom { return false }
        // A maximised window with a title bar is not a film, even when the taskbar hides itself.
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { return false }
        !matches!(class_of(h).as_str(), "Progman" | "#32769" | "WorkerW" | "Noon" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "NoonPick" | "NoonLens" | "NoonDim" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging")
    }
}

/// One round of the loop after another, wherever it is asked for.
struct Rounds<'a> { n: &'a mut Notch, other: &'a mut dyn FnMut(&mut Notch, &[Ev]) -> Option<f64>, ready: bool, last: f64, over: Option<Result<()>> }
impl Rounds<'_> {
    /// Does what there is to do, and says in how many seconds there is more.
    fn go(&mut self) -> f64 {
        match self.round() { Ok(Some(w)) => w, Ok(None) => { self.over = Some(Ok(())); 0.0 } Err(e) => { self.over = Some(Err(e)); 0.0 } }
    }
    fn round(&mut self) -> Result<Option<f64>> {
        let n = &mut *self.n;
        let ev = noted();
        // What opens by a key opens where the mouse is.
        if ev.iter().any(|e| matches!(e, Ev::Hotkey(_))) { n.follow() }
        for e in &ev { if matches!(e, Ev::Quit) { return Ok(None) } n.on(*e) }
        n.hear();
        // What the rest of the program made of it has to be seen too, right away and also when nothing on the way there moves.
        let was = (n.m.view, n.m.hidden, n.m.low());
        let again = (self.other)(n, &ev);
        if was != (n.m.view, n.m.hidden, n.m.low()) { n.again() }
        let now = n.now();
        let pace = n.pace();
        // Without the card there is nothing to wait for.
        if n.stage.is_none() { self.ready = true }
        let due = match pace { Pace::Full => true, Pace::Easy(e) => now - self.last >= e, Pace::Until(t) => now >= t, Pace::Sleep => false };
        if due && self.ready {
            self.last = now;
            // Woken after a rest: do not count the sleep as motion.
            if matches!(pace, Pace::Full) && now - n.last > 0.1 { n.last = now - 0.008; n.seen = false }
            n.frame()?;
            self.ready = false;
        }
        let now = n.now();
        let mut wait = match n.pace() { Pace::Full => 0.1, Pace::Easy(e) => (self.last + e - now).max(0.0), Pace::Until(t) => (t - now).max(0.0), Pace::Sleep => 1e6 };
        if let Some(a) = again { wait = wait.min(a) }
        // Something was noted down while the last notes were read.
        if EVENTS.with(|v| !v.borrow().is_empty()) { wait = 0.0 }
        Ok(Some(wait))
    }
}
thread_local! { static LIVE: std::cell::Cell<Option<*mut Rounds<'static>>> = const { std::cell::Cell::new(None) } }
/// While a window is held by its top or its edge, Windows runs a loop of its own and ours stands still. From inside it this lets everything go on.
pub fn live() {
    // Nobody else may come in here on the way.
    let Some(r) = LIVE.with(|l| l.take()) else { return };
    // SAFETY: it is there only while `run` hands a message to a window, and touches nothing of it until that is done.
    let s = unsafe { &mut *r };
    if s.over.is_none() {
        match s.n.stage.as_ref().map(|s| &s.c.screen) { Some(Screen::Composed { ready: h, .. }) => s.ready |= unsafe { windows::Win32::System::Threading::WaitForSingleObject(*h, 0) } == WAIT_OBJECT_0, _ => s.ready = true }
        s.go();
        // It ends here, so what holds the window has to let go.
        if s.over.is_some() { unsafe { let _ = ReleaseCapture(); } }
    }
    LIVE.with(|l| l.set(Some(r)));
}

/// The loop. `other` gets every note first and may ask to be called again after so many seconds.
pub fn run(n: &mut Notch, mut other: impl FnMut(&mut Notch, &[Ev]) -> Option<f64>) -> Result<()> {
    let mut r = Rounds { n, other: &mut other, ready: false, last: -1.0, over: None };
    // Whether Windows said that there is something for us.
    let mut called = false;
    loop {
        let mut got = false;
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                got = true;
                if msg.message == WM_QUIT { return Ok(()) }
                let _ = TranslateMessage(&msg);
                LIVE.with(|l| l.set(Some((&raw mut r).cast())));
                DispatchMessageW(&msg);
                LIVE.with(|l| l.set(None));
                if let Some(o) = r.over.take() { return o }
            }
        }
        let wait = r.go();
        if let Some(o) = r.over.take() { return o }
        let ms = if wait > 1e5 { u32::MAX } else { (wait * 1000.0).ceil() as u32 };
        // It says so for the mouse of other windows too. Then only what comes from now on counts, or we would ask again and again without a pause.
        let how = if called && !got { MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0) } else { MWMO_INPUTAVAILABLE };
        called = false;
        unsafe {
            match (r.n.stage.as_ref().map(|s| &s.c.screen), r.ready) {
                (Some(Screen::Composed { ready: h, .. }), false) => { match MsgWaitForMultipleObjectsEx(Some(&[*h]), ms.min(1000), QS_ALLINPUT, how) { WAIT_OBJECT_0 => r.ready = true, w => called = w.0 == 1 } }
                (Some(Screen::Layered { .. }), false) => { if DwmFlush().is_err() { std::thread::sleep(std::time::Duration::from_millis(8)) } r.ready = true }
                _ => if ms > 0 { called = MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, how).0 == 0 }
            }
        }
    }
}

// ---------- tray ----------
/// Puts the icon near the clock, or takes it away. `icon` is 1, or 2 for the grey one of game mode.
pub fn tray(h: HWND, add: bool, icon: u16, tip: &str) {
    unsafe {
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: TRAY, ..Default::default() };
        if !add { let _ = Shell_NotifyIconW(NIM_DELETE, &d); return }
        // Windows picks the drawing made for this very size.
        let (inst, size) = (GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).ok(), GetSystemMetrics(SM_CXSMICON));
        d.hIcon = LoadImageW(inst, PCWSTR(icon as _), IMAGE_ICON, size, size, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        for (i, c) in tip.encode_utf16().take(127).enumerate() { d.szTip[i] = c }
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
    }
}
pub enum Item<'a> { Do(usize, &'a str), /// One of several, and whether it is the one that is on.
    Mark(usize, &'a str, bool), Line }
unsafe fn build(items: &[Item]) -> Result<HMENU> {
    unsafe {
        let m = CreatePopupMenu()?;
        let z = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        for i in items {
            match i {
                Item::Do(id, t) => AppendMenuW(m, MF_STRING, *id, PCWSTR(z(t).as_ptr()))?,
                Item::Mark(id, t, on) => AppendMenuW(m, if *on { MF_STRING | MF_CHECKED } else { MF_STRING }, *id, PCWSTR(z(t).as_ptr()))?,
                Item::Line => AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null())?,
            }
        }
        Ok(m)
    }
}
/// Shows a menu at the mouse and returns what was chosen.
pub fn menu(h: HWND, items: &[Item], rtl: bool) -> usize {
    unsafe {
        let Ok(m) = build(items) else { return 0 };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h);
        let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0 | if rtl { TPM_LAYOUTRTL.0 } else { 0 }, p.x, p.y, h, None);
        let _ = DestroyMenu(m);
        r.0 as usize
    }
}
