//! The second Noon that looks into a file: a picture of it, what it is, how it sounds, and the same file in another form.
//! It lives as long as the peek is open, or as long as it takes to turn a file into another.
use crate::gfx::{Pics, Pixels};
use crate::second::{asked, far, tell};
use noon::front::held;
use noon::peek::{self, Form, Kind};
use std::cell::{Cell, RefCell};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HRESULT, HSTRING, PCWSTR, Result, s, w};

/// How many bars a sound is drawn with.
pub const BARS: usize = 64;
const WAKE: u32 = WM_APP + 1;

fn picture(p: &Pixels, page: u32) { let h: Vec<u8> = [page as u16, p.w as u16, p.h as u16].iter().flat_map(|v| v.to_le_bytes()).collect(); tell(b'P', &[&h, &p.data]) }
fn fault(s: &str) { tell(b'X', &[s.as_bytes()]) }

pub fn work() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let me = GetCurrentThreadId();
        // There has to be somewhere to wake it.
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        let from = asked(move || { let _ = PostThreadMessageW(me, WAKE, WPARAM(0), LPARAM(0)); });
        // What takes its time, and what wants a thread that is not in the way of a window.
        let (to, jobs) = channel();
        std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); aside(jobs) });
        let mut play: Option<Player> = None;
        let mut path = String::new();
        loop {
            while let Ok(l) = from.try_recv() {
                let (c, rest) = l.split_once(' ').unwrap_or((&l, ""));
                match c {
                    "o" => { let mut p = rest.splitn(3, ' '); if let (Some(w), Some(h), Some(f)) = (p.next().and_then(|w| w.parse().ok()), p.next().and_then(|h| h.parse().ok()), p.next()) { path = f.into(); look(f, w, h, &to) } }
                    "f" => { let v: Vec<isize> = rest.split(' ').filter_map(|v| v.parse().ok()).collect(); if play.is_none() { play = Player::new(&path, v.try_into().ok()); if play.is_none() { fault("play") } } else if let Some(p) = &mut play { p.turn() } }
                    "j" => if let (Some(p), Ok(t)) = (&play, rest.parse::<f64>()) { p.jump(t) },
                    "h" => play = None,
                    _ => { let _ = to.send(l); }
                }
            }
            if let Some(p) = &mut play && !p.tell() { play = None }
            // While something plays it looks after it, and sleeps otherwise.
            let _ = MsgWaitForMultipleObjects(None, false, if play.is_some() { 120 } else { u32::MAX }, QS_ALLINPUT);
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
        }
    }
}

// ---------- what it is ----------
fn look(path: &str, w: u32, h: u32, to: &Sender<String>) {
    let m = std::fs::metadata(path).ok();
    let Some(m) = m else { return fault("gone") };
    let kind = Kind::of(path, m.is_dir());
    let (mut wide, mut high, mut secs, mut many, mut more) = (0, 0, 0.0, 0, String::new());
    let mut art = None;
    match kind {
        Kind::Picture => if let Ok(p) = Pics::new() {
            art = p.upright(path, |a, b| { (wide, high) = (a, b); let full = fit((a, b), (w, h)); Ok((full, (0, 0, full.0, full.1))) }).ok();
        },
        Kind::Folder => if let Ok(d) = std::fs::read_dir(path) {
            for e in d.filter_map(|e| e.ok()) { many += 1; if many <= 60 { more += &format!("{}{}\n", e.file_name().to_string_lossy(), if e.file_type().is_ok_and(|t| t.is_dir()) { "\\" } else { "" }) } else if many > 9999 { break } }
        },
        Kind::Zip => if let Some((names, n)) = zip(path) { many = n; for n in names { more += &format!("{}\n", wide_text(&n)) } },
        Kind::Text => {
            let mut b = vec![];
            let _ = std::fs::File::open(path).and_then(|f| f.take(6 << 10).read_to_end(&mut b));
            more = peek::words(&b).unwrap_or_else(|| old_text(&b)).replace('\0', "");
        }
        Kind::Sound | Kind::Film => {
            let (d, a, b) = told(path);
            (secs, wide, high) = (d, a, b);
        }
        _ => {}
    }
    if art.is_none() && !matches!(kind, Kind::Text | Kind::Sound | Kind::Folder | Kind::Zip | Kind::Pdf) { art = shell(path, w.max(h)) }
    tell(b'F', &[format!("{kind:?}\t{}\t{wide}\t{high}\t{secs}\t{many}\n{more}", m.len()).as_bytes()]);
    if let Some(p) = &art { picture(p, 0) }
    match kind { Kind::Pdf => { let _ = to.send(format!("d {w} {h} {path}")); } Kind::Sound => { let _ = to.send(format!("w {path}")); } _ => {} }
}
/// As large as it can be in there, and never larger than it is.
fn fit((w, h): (u32, u32), (a, b): (u32, u32)) -> (u32, u32) { let k = (a as f32 / w.max(1) as f32).min(b as f32 / h.max(1) as f32).min(1.0); (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1)) }
/// How long it is, and how large its picture, as Windows knows it: seconds, width, height.
fn told(path: &str) -> (f64, u32, u32) {
    use windows::Win32::Storage::EnhancedStorage::{PKEY_Media_Duration, PKEY_Video_FrameHeight, PKEY_Video_FrameWidth, PKEY_Video_Orientation};
    unsafe {
        let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(path), None) else { return (0.0, 0, 0) };
        let (w, h) = (i.GetUInt32(&PKEY_Video_FrameWidth).unwrap_or(0), i.GetUInt32(&PKEY_Video_FrameHeight).unwrap_or(0));
        let turned = i.GetUInt32(&PKEY_Video_Orientation).is_ok_and(|o| o == 90 || o == 270);
        (i.GetUInt64(&PKEY_Media_Duration).unwrap_or(0) as f64 / 1e7, if turned { h } else { w }, if turned { w } else { h })
    }
}
/// What Windows shows for it: its first picture, or the sign of its program.
fn shell(path: &str, max: u32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let m = max.min(1600) as i32;
        let b = f.GetImage(SIZE { cx: m, cy: m }, SIIGBF_THUMBNAILONLY).or_else(|_| f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY)).ok()?;
        crate::ears::pixels(b)
    }
}
/// A text that is written the way old programs here did.
fn old_text(b: &[u8]) -> String {
    use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
    let mut o = vec![0u16; b.len()];
    let n = unsafe { MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut o)) };
    String::from_utf16_lossy(&o[..n.max(0) as usize])
}
fn wide_text(b: &[u8]) -> String { std::str::from_utf8(b).map_or_else(|_| old_text(b), |s| s.into()) }
fn zip(path: &str) -> Option<(Vec<Vec<u8>>, usize)> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    // The list is at the end. How long it is stands behind it.
    let mut read = |n: u64| { let from = size.saturating_sub(n); let mut b = vec![]; f.seek(SeekFrom::Start(from)).ok()?; (&mut f).take(n).read_to_end(&mut b).ok()?; Some((b, from)) };
    let (b, from) = read(66_000)?;
    if let Some(r) = peek::zipped(&b, from, 60) { return Some(r) }
    let (b, from) = read(8 << 20)?;
    peek::zipped(&b, from, 60)
}

// ---------- aside ----------
fn aside(jobs: Receiver<String>) {
    let mut doc: Option<(PdfDocument, u32, u32)> = None;
    while let Ok(mut l) = jobs.recv() {
        // Of those that only ask how heavy it would be, or for another page, the last one counts.
        while l.starts_with(['e', 'p']) && let Ok(n) = jobs.try_recv() { l = n }
        let (c, rest) = l.split_once(' ').unwrap_or((&l, ""));
        match c {
            "d" => { let mut p = rest.splitn(3, ' '); if let (Some(w), Some(h), Some(f)) = (p.next().and_then(|w| w.parse().ok()), p.next().and_then(|h| h.parse().ok()), p.next()) { match open(f) { Ok(d) => { tell(b'N', &[d.PageCount().unwrap_or(0).to_string().as_bytes()]); page(&d, 0, w, h); doc = Some((d, w, h)) } Err(e) => fault(if e.code() == ERROR_WRONG_PASSWORD.to_hresult() { "locked" } else { "read" }) } } }
            "p" => if let (Some((d, w, h)), Ok(i)) = (&doc, rest.parse()) { page(d, i, *w, *h) },
            "w" => match wave(rest) { Ok((b, s)) => { tell(b'W', &[&b]); tell(b'S', &[s.to_string().as_bytes()]) } Err(_) => tell(b'W', &[&[]]) },
            // How heavy it would be, and the thing itself.
            "e" => { let mut p = rest.splitn(3, ' '); if let (Some(f), Some(q), Some(from)) = (p.next().and_then(Form::read), p.next().and_then(|q| q.parse().ok()), p.next()) && let Ok(b) = turned(from, f, q) { tell(b'E', &[format!("{} {q} {}", f.ending(), b.len()).as_bytes()]) } }
            "c" => { let mut p = rest.splitn(3, ' '); if let (Some(f), Some(q), Some(from)) = (p.next().and_then(Form::read), p.next().and_then(|q| q.parse().ok()), p.next()) { convert(from, f, q) } }
            _ => {}
        }
    }
}
fn open(path: &str) -> Result<PdfDocument> { PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?)?.join() }
fn page(d: &PdfDocument, i: u32, w: u32, h: u32) {
    let go = || -> Result<Pixels> {
        let p = d.GetPage(i)?;
        let s = p.Size()?;
        let k = (w as f32 / s.Width.max(1.0)).min(h as f32 / s.Height.max(1.0));
        let (o, m) = (PdfPageRenderOptions::new()?, InMemoryRandomAccessStream::new()?);
        o.SetDestinationWidth(((s.Width * k) as u32).max(1))?;
        o.SetDestinationHeight(((s.Height * k) as u32).max(1))?;
        p.RenderWithOptionsToStreamAsync(&m, &o)?.join()?;
        let n = m.Size()? as u32;
        let r = DataReader::CreateDataReader(&m.GetInputStreamAt(0)?)?;
        let mut b = vec![0; r.LoadAsync(n)?.join()? as usize];
        r.ReadBytes(&mut b)?;
        Pics::new()?.decode(&b, w.max(h))
    };
    match go() { Ok(p) => picture(&p, i), Err(_) => fault("read") }
}

// ---------- sound ----------
/// The parts of Windows that open sound and film are there: not every Windows has them.
fn media() -> bool { unsafe { far::<unsafe extern "system" fn(u32, u32) -> HRESULT>(w!("mfplat.dll"), s!("MFStartup")).is_some_and(|f| f(MF_VERSION, MFSTARTUP_LITE).is_ok()) } }
/// How loud it is from its beginning to its end, and how long it takes.
fn wave(path: &str) -> Result<(Vec<u8>, f64)> {
    unsafe {
        if !media() { return Err(E_NOTIMPL.into()) }
        let (Some(open), Some(kind)) = (far::<unsafe extern "system" fn(PCWSTR, *mut core::ffi::c_void, *mut Option<IMFSourceReader>) -> HRESULT>(w!("mfreadwrite.dll"), s!("MFCreateSourceReaderFromURL")), far::<unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT>(w!("mfplat.dll"), s!("MFCreateMediaType"))) else { return Err(E_NOTIMPL.into()) };
        let (mut r, mut t) = (None, None);
        open(PCWSTR(HSTRING::from(path).as_ptr()), std::ptr::null_mut(), &mut r).ok()?;
        kind(&mut t).ok()?;
        let (Some(r), Some(t)) = (r, t) else { return Err(E_POINTER.into()) };
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        let one = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        r.SetStreamSelection(one, true)?;
        r.SetCurrentMediaType(one, None, &t)?;
        let long = r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok().and_then(|v| u64::try_from(&v).ok()).unwrap_or(0) as f64 / 1e7;
        if long <= 0.0 { return Err(E_FAIL.into()) }
        let mut all = vec![0f32; BARS];
        // A long one is only tasted, at the place of each bar.
        let taste = long > 420.0;
        let mut put = |at: f64, s: &IMFSample| -> Result<()> {
            let b = s.ConvertToContiguousBuffer()?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n))?;
            let v = std::slice::from_raw_parts(p.cast::<i16>(), n as usize / 2);
            let loud = (v.iter().map(|v| (*v as f32 / 32768.0).powi(2)).sum::<f32>() / v.len().max(1) as f32).sqrt();
            b.Unlock()?;
            let i = ((at / long * BARS as f64) as usize).min(BARS - 1);
            all[i] = all[i].max(loud);
            Ok(())
        };
        let mut bar = 0;
        loop {
            if taste { if bar == BARS { break } r.SetCurrentPosition(&windows::core::GUID::zeroed(), &PROPVARIANT::from(((bar as f64 + 0.3) * long / BARS as f64 * 1e7) as i64))?; }
            let (mut got, mut end) = (0, false);
            while got < if taste { 4 } else { u32::MAX } {
                let (mut flags, mut at, mut s) = (0u32, 0i64, None);
                r.ReadSample(one, 0, None, Some(&mut flags), Some(&mut at), Some(&mut s))?;
                if let Some(s) = &s { put(if taste { (bar as f64 + 0.5) * long / BARS as f64 } else { at as f64 / 1e7 }, s)?; got += 1 }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { end = true; break }
            }
            if !taste || end && bar + 1 >= BARS { break }
            bar += 1;
        }
        let top = all.iter().fold(0.001f32, |a, b| a.max(*b));
        Ok((all.iter().map(|v| ((v / top).powf(0.7) * 255.0) as u8).collect(), long))
    }
}

/// Plays sound, or a film in a window of its own right under the one that feels the mouse.
struct Player { it: IMFPMediaPlayer, win: HWND, over: HWND, was: u8, since: std::time::Instant, long: f64 }
impl Player {
    /// `at`: the window it goes under, and where: left, top, width, height.
    fn new(path: &str, at: Option<[isize; 5]>) -> Option<Self> {
        unsafe {
            if !media() { return None }
            let make = far::<unsafe extern "system" fn(PCWSTR, BOOL, MFP_CREATION_OPTIONS, *mut core::ffi::c_void, HWND, *mut Option<IMFPMediaPlayer>) -> HRESULT>(w!("mfplay.dll"), s!("MFPCreateMediaPlayer"))?;
            let win = match at { Some([over, x, y, w, h]) if w > 0 => screen(HWND(over as _), x as i32, y as i32, w as i32, h as i32)?, _ => HWND::default() };
            let mut it = None;
            let ok = make(PCWSTR(HSTRING::from(path).as_ptr()), true.into(), MFP_OPTION_NONE, std::ptr::null_mut(), win, &mut it).is_ok();
            let Some(it) = it.filter(|_| ok) else { if !win.is_invalid() { let _ = DestroyWindow(win); } return None };
            let _ = it.SetBorderColor(COLORREF(0x1c1715));
            if !win.is_invalid() { SCREEN.with(|s| *s.borrow_mut() = Some(it.clone())) }
            Some(Self { it, win, over: HWND(at.map_or(0, |a| a[0]) as _), was: 9, since: std::time::Instant::now(), long: 0.0 })
        }
    }
    fn turn(&mut self) { unsafe { let _ = if self.it.GetState().is_ok_and(|s| s == MFP_MEDIAPLAYER_STATE_PLAYING) { self.it.Pause() } else { self.it.Play() }; } }
    fn jump(&self, t: f64) { unsafe { let _ = self.it.SetPosition(&windows::core::GUID::zeroed(), &PROPVARIANT::from((t.max(0.0) * 1e7) as i64)); } }
    /// Says where it is. False once it is over.
    fn tell(&mut self) -> bool {
        unsafe {
            let s = self.it.GetState().unwrap_or(MFP_MEDIAPLAYER_STATE_SHUTDOWN);
            let time = |v: Result<PROPVARIANT>| v.ok().and_then(|v| i64::try_from(&v).ok().or_else(|| u64::try_from(&v).ok().map(|v| v as i64))).unwrap_or(0) as f64 / 1e7;
            let zero = windows::core::GUID::zeroed();
            if s == MFP_MEDIAPLAYER_STATE_EMPTY { if self.since.elapsed().as_secs() < 6 { return true } fault("play"); return false }
            let on = s == MFP_MEDIAPLAYER_STATE_PLAYING;
            // Before it has begun it also stands still.
            if s == MFP_MEDIAPLAYER_STATE_STOPPED && self.was == 9 { if self.since.elapsed().as_secs() < 6 { return true } fault("play"); return false }
            if self.long == 0.0 { self.long = time(self.it.GetDuration(&zero)); if !self.win.is_invalid() { let _ = ShowWindow(self.win, SW_SHOWNOACTIVATE); let _ = self.it.UpdateVideo(); } }
            if !self.win.is_invalid() && GetWindow(self.win, GW_HWNDPREV).ok() != Some(self.over) { let _ = SetWindowPos(self.win, Some(self.over), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE); }
            let over = s == MFP_MEDIAPLAYER_STATE_STOPPED || s == MFP_MEDIAPLAYER_STATE_SHUTDOWN;
            if on || self.was != on as u8 { tell(b'T', &[format!("{} {} {}", if over { 0.0 } else { time(self.it.GetPosition(&zero)) }, self.long, if over { 2 } else { on as u8 }).as_bytes()]) }
            self.was = on as u8;
            !over
        }
    }
}
impl Drop for Player { fn drop(&mut self) { unsafe { SCREEN.with(|s| *s.borrow_mut() = None); let _ = self.it.Shutdown(); if !self.win.is_invalid() { let _ = DestroyWindow(self.win); } } } }
thread_local! { static SCREEN: RefCell<Option<IMFPMediaPlayer>> = const { RefCell::new(None) }; static MADE: Cell<bool> = const { Cell::new(false) }; }
fn screen(over: HWND, x: i32, y: i32, w: i32, h: i32) -> Option<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        if !MADE.replace(true) { RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(film), hInstance: inst, hbrBackground: CreateSolidBrush(COLORREF(0x1c1715)), lpszClassName: w!("NoonFilm"), ..Default::default() }); }
        let win = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("NoonFilm"), None, WS_POPUP, x, y, w, h, None, None, Some(inst), None).ok()?;
        // Round where Windows knows how, and without its line around it.
        let (round, none) = (DWMWCP_ROUND, 0xffff_fffeu32);
        let _ = DwmSetWindowAttribute(win, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        let _ = DwmSetWindowAttribute(win, DWMWA_BORDER_COLOR, (&raw const none).cast(), 4);
        let _ = SetWindowPos(win, Some(over), x, y, w, h, SWP_NOACTIVATE);
        Some(win)
    }
}
unsafe extern "system" fn film(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => { let mut p = PAINTSTRUCT::default(); BeginPaint(h, &mut p); SCREEN.with(|s| if let Some(p) = &*s.borrow() { let _ = p.UpdateVideo(); }); let _ = EndPaint(h, &p); LRESULT(0) }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

// ---------- another form ----------
/// The picture in another form, all of it in memory.
fn turned(path: &str, form: Form, q: u8) -> std::result::Result<Vec<u8>, String> {
    let e = |e: windows::core::Error| e.message();
    let pics = Pics::new().map_err(e)?;
    let mut head = vec![];
    let _ = std::fs::File::open(path).and_then(|f| f.take(1 << 18).read_to_end(&mut head));
    let (b, w, h) = pics.again(path, held(&head), (form != Form::Png).then_some(q as f32 / 100.0)).map_err(e)?;
    Ok(if form == Form::Pdf { peek::pdf(&[(w, h, b)]) } else { b })
}
fn convert(path: &str, form: Form, q: u8) {
    // Beside the old one, or among what was downloaded when nothing can be written there.
    let there = |p: &str| Path::new(p).exists();
    let mut to = peek::beside(path, form, there);
    if std::fs::File::create_new(&to).is_err() {
        let Some(d) = crate::drop::downloads() else { return fault("write") };
        to = peek::beside(&d.join(noon::stash::name(path)).to_string_lossy(), form, there);
        if std::fs::File::create_new(&to).is_err() { return fault("write") }
    }
    // The first one knows of it, and clears it away if this one does not come to its end.
    tell(b'B', &[to.as_bytes()]);
    let r = if Kind::of(path, false) == Kind::Picture { turned(path, form, q).and_then(|b| std::fs::write(&to, b).map_err(|e| e.to_string())) } else { media_turned(path, &to, form, q) };
    match r {
        Ok(()) => tell(b'D', &[format!("{}\t{to}", std::fs::metadata(&to).map_or(0, |m| m.len())).as_bytes()]),
        Err(e) => { let _ = std::fs::remove_file(&to); fault(&format!("turn {e}")) }
    }
}
fn media_turned(path: &str, to: &str, form: Form, q: u8) -> std::result::Result<(), String> {
    let go = || -> Result<Option<String>> {
        let (from, into) = (StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?, StorageFile::GetFileFromPathAsync(&HSTRING::from(to))?.join()?);
        let size = std::fs::metadata(path).map_or(0, |m| m.len());
        let secs = told(path).0;
        let p = match form { Form::Mp4 => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto)?, Form::Mp3 => MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High)?, Form::M4a => MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High)?, _ => MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)? };
        let rate = peek::rate(form, size, secs, q);
        match form { Form::Mp4 => { p.Video()?.SetBitrate(rate.saturating_sub(128_000).max(300_000))?; p.Audio()?.SetBitrate(128_000)? } Form::Wav => {} _ => p.Audio()?.SetBitrate(rate)? }
        let t = MediaTranscoder::new()?;
        let r = t.PrepareFileTranscodeAsync(&from, &into, &p)?.join()?;
        if !r.CanTranscode()? { return Ok(Some(format!("{:?}", r.FailureReason()?))) }
        let a = r.TranscodeAsync()?;
        a.SetProgress(&windows_future::AsyncActionProgressHandler::new(|_, p: windows::core::Ref<'_, f64>| { tell(b'C', &[&[p.clamp(0.0, 100.0) as u8]]); Ok(()) }))?;
        a.join()?;
        Ok(None)
    };
    match go() { Ok(None) => Ok(()), Ok(Some(w)) => Err(w), Err(e) => Err(format!("{:?} {}", e.code(), e.message())) }
}
