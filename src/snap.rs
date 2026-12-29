//! Screenshots: caught from the clipboard or taken off the screen, kept as small files, drawn on, and handed on.
//! Whatever takes time runs aside and reports back. A large picture is never kept in memory: it lies in a file and is read piece by piece.
use crate::gfx::*;
use crate::retouch;
use crate::services::{News, Post};
use noon::marks::{Low, Sheet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_BITMAP, CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SNAPSHOT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, Result, w};

/// One screenshot. The picture itself is `file`; with things drawn on it, `made` is the finished one.
pub struct Shot { pub id: u32, pub file: PathBuf, pub made: Option<PathBuf>, pub size: (u32, u32), pub thumb: Pixels, pub art: Option<ID2D1Bitmap1>, pub sheet: Option<Sheet>, pub k: f32, pub at: f64, pub ready: bool }
impl Shot {
    /// The file to hand on.
    pub fn best(&self) -> &Path { self.made.as_deref().unwrap_or(&self.file) }
    /// How wide it is in the island, for its height there.
    pub fn wide(&self, h: f32, max: f32) -> f32 { (h * self.thumb.w as f32 / self.thumb.h as f32).clamp(h * 0.5, max) }
}
/// How high and how wide at most the small pictures in the island are, in units.
pub const TALL: f32 = 76.0;
pub const WIDE: f32 = 130.0;

/// What comes back from the side.
pub enum Mail {
    /// A new screenshot. `copied`: it came from the clipboard, so it is there already. `ready`: its file is there. If not, `Ready` follows, with how long that took.
    New { file: PathBuf, size: (u32, u32), thumb: Pixels, copied: bool, ready: bool }, Ready(PathBuf, u128),
    /// The finished picture of a shot that was drawn on. `none`: nothing is on it any more.
    Made { id: u32, file: Option<PathBuf>, thumb: Pixels },
    /// A picture from among the copies, to be drawn on.
    Given { file: PathBuf, size: (u32, u32), thumb: Pixels },
    Copy(Clip), Saved(bool), Failed(String),
}

/// What Windows takes over when something is copied: the picture the old way, and as a file for programs that know it.
pub struct Clip { dib: usize, png: usize }
impl Drop for Clip { fn drop(&mut self) { for h in [self.dib, self.png] { if h != 0 { unsafe { let _ = GlobalFree(Some(HGLOBAL(h as _))); } } } } }
pub fn png_format() -> u32 { unsafe { RegisterClipboardFormatW(w!("PNG")) } }
pub fn lump(n: usize, fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<usize> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, n)?;
        let r = fill(std::slice::from_raw_parts_mut(GlobalLock(h).cast(), n));
        let _ = GlobalUnlock(h);
        if let Err(e) = r { let _ = GlobalFree(Some(h)); return Err(e) }
        Ok(h.0 as usize)
    }
}
impl Clip {
    fn new(pics: &Pics, file: &Path) -> Result<Self> {
        let (src, w, h) = pics.slow(file)?;
        let row = (w as usize * 3).div_ceil(4) * 4;
        let dib = lump(40 + row * h as usize, |out| {
            let head = [40u32, w, h, 1 | 24 << 16, 0, (row * h as usize) as u32, 3780, 3780, 0, 0];
            for (i, v) in head.iter().enumerate() { out[i * 4..][..4].copy_from_slice(&v.to_le_bytes()) }
            // From the last row to the first, as this format wants it.
            let mut some = vec![0u8; w as usize * 4 * 64];
            for y in (0..h).step_by(64) {
                let n = 64.min(h - y);
                unsafe { src.CopyPixels(&windows::Win32::Graphics::Imaging::WICRect { X: 0, Y: y as i32, Width: w as i32, Height: n as i32 }, w * 4, &mut some[..(w * 4 * n) as usize])? }
                for i in 0..n { let to = &mut out[40 + row * (h - 1 - y - i) as usize..][..row]; for (a, b) in to.chunks_exact_mut(3).zip(some[(i * w * 4) as usize..][..w as usize * 4].chunks_exact(4)) { a.copy_from_slice(&b[..3]) } }
            }
            Ok(())
        })?;
        let mut c = Self { dib, png: 0 };
        if let Ok(b) = std::fs::read(file) { c.png = lump(b.len(), |o| { o.copy_from_slice(&b); Ok(()) })? }
        Ok(c)
    }
    /// Gives it to Windows. From then on it is no longer ours.
    pub fn give(mut self, owner: HWND) -> bool {
        unsafe {
            if !open(Some(owner)) { return false }
            let _ = EmptyClipboard();
            let mut done = false;
            for (kind, h) in [(png_format(), &mut self.png), (CF_DIB.0 as u32, &mut self.dib)] { if *h != 0 && SetClipboardData(kind, Some(HANDLE(*h as _))).is_ok() { *h = 0; done = true } }
            let _ = CloseClipboard();
            done
        }
    }
}
/// The clipboard is one for all programs, so it may take a few tries.
pub fn open(owner: Option<HWND>) -> bool { (0..12).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(25)) } unsafe { OpenClipboard(owner).is_ok() } }) }

fn program(h: HWND) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 512], 512u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_err() { return String::new() }
        String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}
/// Whether what was copied just now is a screenshot made by Windows, and not a picture copied somewhere. It is not opened for that.
pub fn is_shot(own: HWND) -> bool {
    unsafe {
        let has = |f: u32| IsClipboardFormatAvailable(f).is_ok();
        if !has(CF_BITMAP.0 as u32) && !has(CF_DIB.0 as u32) || has(crate::clip::ours()) { return false }
        let owner = GetClipboardOwner().ok().filter(|h| !h.is_invalid());
        if owner == Some(own) { return false }
        // The lamp says whether the key was pressed since it was last asked.
        let key = GetAsyncKeyState(VK_SNAPSHOT.0 as i32) != 0;
        if owner.is_some_and(|h| matches!(program(h).as_str(), "snippingtool.exe" | "screenclippinghost.exe" | "screensketch.exe")) { return true }
        // A picture copied in a program comes with words, files or a description of itself. One from the keyboard comes alone, and usually from nobody.
        let more = [CF_UNICODETEXT.0 as u32, CF_HDROP.0 as u32].into_iter().chain([w!("HTML Format"), w!("Rich Text Format"), w!("Embed Source"), w!("Object Descriptor")].map(|n| RegisterClipboardFormatW(n)));
        (owner.is_none() || key) && !more.into_iter().any(has)
    }
}

/// Where the shots lie while they are at hand.
pub fn folder() -> PathBuf { let p = crate::app::folder().join("shots"); let _ = std::fs::create_dir_all(&p); p }
/// Lets go of files nobody can need any more. A program one was dragged into may still be reading, so not at once.
pub fn sweep(keep: &[&Path]) {
    let Ok(all) = std::fs::read_dir(folder()) else { return };
    for f in all.flatten() { if !keep.contains(&f.path().as_path()) && f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a > Duration::from_secs(1200))) { let _ = std::fs::remove_file(f.path()); } }
}
/// A name that is still free there.
fn free(dir: &Path, name: &str) -> PathBuf { (1..).map(|i| dir.join(if i == 1 { format!("{name}.png") } else { format!("{name} ({i}).png") })).find(|p| !p.exists()).unwrap() }
fn name(he: bool) -> String { let t = crate::services::now(); format!("{} {}-{:02}-{:02} {:02}.{:02}.{:02}", if he { "צילום מסך" } else { "Screenshot" }, t.y, t.mo, t.d, t.h, t.m, t.s) }
/// The longer side of the small picture: so large that it fills its place in the island and no larger.
fn longest((w, h): (u32, u32), scale: f32) -> u32 { let k = (TALL * scale / h as f32).max(WIDE * 0.5 * scale / w as f32).min(1.0); ((w.max(h) as f32 * k) as u32).clamp(1, 900) }
fn small(pics: &Pics, file: &Path, size: (u32, u32), scale: f32) -> Result<Pixels> { pics.decode_file(&file.to_string_lossy(), longest(size, scale)) }

/// Does something aside and sends what comes of it.
fn aside(post: Post, f: impl FnOnce(&Pics) -> Result<Mail> + Send + 'static) {
    let _ = std::thread::Builder::new().name("shot".into()).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = Pics::new().and_then(|p| f(&p));
        post.send(News::Snap(r.unwrap_or_else(|e| Mail::Failed(format!("{e:?}")))));
        unsafe { CoUninitialize() }
    });
}
/// Takes the screenshot that lies on the clipboard.
pub fn catch(post: Post, he: bool, scale: f32) {
    aside(post, move |pics| {
        let to = free(&folder(), &name(he));
        let mut size = (0, 0);
        // What lies there is copied quickly and the clipboard given back; the rest happens after.
        unsafe {
            if !open(None) { return Err(windows::core::Error::from_thread()) }
            let ready = GetClipboardData(png_format()).ok().map(|h| { let g = HGLOBAL(h.0); let b = std::slice::from_raw_parts(GlobalLock(g).cast::<u8>(), GlobalSize(g)).to_vec(); let _ = GlobalUnlock(g); b });
            if let Some(b) = ready.filter(|b| pics.size(b).inspect(|s| size = *s).is_ok()) {
                let _ = CloseClipboard();
                std::fs::write(&to, b).map_err(|_| windows::core::Error::from_thread())?;
            } else {
                let got = GetClipboardData(CF_BITMAP.0 as u32).and_then(|h| bits(HBITMAP(h.0)));
                let _ = CloseClipboard();
                let (w, h, b) = got?;
                size = (w, h);
                let mut p = pics.png(&to, w, h)?;
                p.rows(&b, w as usize * 4)?;
                p.end()?;
            }
        }
        Ok(Mail::New { thumb: small(pics, &to, size, scale)?, file: to, size, copied: true, ready: true })
    });
}
/// Puts a picture beside the screenshots, as a file like theirs. It is read piece by piece there too.
pub fn given(b: Vec<u8>, he: bool, scale: f32) -> Mail {
    let lay = || -> Result<Mail> {
        let (pics, to) = (Pics::new()?, free(&folder(), &name(he)));
        // Kinds of such a file that can be seen through.
        let thin = matches!(b.get(25), Some(3 | 4 | 6));
        std::fs::write(&to, &b).map_err(|_| windows::core::Error::from_thread())?;
        drop(b);
        if thin { solid(&pics, &to)? }
        let size = pics.size_file(&to.to_string_lossy())?;
        Ok(Mail::Given { thumb: small(&pics, &to, size, scale)?, file: to, size })
    };
    lay().unwrap_or_else(|e| Mail::Failed(format!("{e:?}")))
}
/// Where one can see through a picture it becomes white, as it was on the page it came from. Most need nothing.
fn solid(pics: &Pics, file: &Path) -> Result<()> {
    const BAND: u32 = 128;
    let (src, w, h) = pics.slow(file)?;
    let mut some = vec![0u8; (w * BAND * 4) as usize];
    let mut read = |y: u32, out: &mut dyn FnMut(&mut [u8]) -> Result<bool>| unsafe {
        let n = BAND.min(h - y);
        let part = &mut some[..(w * n * 4) as usize];
        src.CopyPixels(&windows::Win32::Graphics::Imaging::WICRect { X: 0, Y: y as i32, Width: w as i32, Height: n as i32 }, w * 4, part)?;
        out(part)
    };
    let mut any = false;
    for y in (0..h).step_by(BAND as usize) { if read(y, &mut |p| Ok(p.chunks_exact(4).any(|c| c[3] < 255)))? { any = true; break } }
    if !any { return Ok(()) }
    let to = free(&folder(), "white");
    let mut out = pics.png(&to, w, h)?;
    for y in (0..h).step_by(BAND as usize) {
        read(y, &mut |p| { for c in p.chunks_exact_mut(4) { let a = 255 - c[3]; for v in c { *v = v.saturating_add(a) } } out.rows(p, w as usize * 4)?; Ok(true) })?;
    }
    out.end()?;
    drop(src);
    std::fs::rename(&to, file).map_err(|_| windows::core::Error::from_thread())
}
/// Any bitmap as plain rows from the top.
pub fn bits(b: HBITMAP) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut o = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some((&raw mut o).cast())) == 0 { return Err(windows::core::Error::from_thread()) }
        let (w, h) = (o.bmWidth, o.bmHeight.abs());
        let mut out = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(out.as_mut_ptr().cast()), &mut top_down(w, h), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 { Err(windows::core::Error::from_thread()) } else { Ok((w as u32, h as u32, out)) }
    }
}
pub fn top_down(w: i32, h: i32) -> BITMAPINFO { BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() } }

/// The whole screen as it was at one moment. It exists only while a part of it is being chosen.
pub struct Frozen { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub data: Vec<u8> }
impl Frozen {
    pub fn new() -> Result<Self> {
        unsafe {
            let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let (screen, dc) = (GetDC(None), CreateCompatibleDC(None));
            // In bands, so that the screen is never in memory twice.
            let (mut data, band, mut p) = (Vec::with_capacity(w as usize * h as usize * 4), 128, std::ptr::null_mut());
            let r = CreateDIBSection(Some(dc), &top_down(w, band), DIB_RGB_COLORS, &mut p, None, 0).and_then(|b| {
                let old = SelectObject(dc, b.into());
                let r = (0..h).step_by(band as usize).try_for_each(|top| {
                    let n = band.min(h - top);
                    BitBlt(dc, 0, 0, w, n, Some(screen), x, y + top, SRCCOPY)?;
                    let _ = GdiFlush();
                    data.extend_from_slice(std::slice::from_raw_parts(p.cast::<u8>(), w as usize * n as usize * 4));
                    Ok(())
                });
                SelectObject(dc, old);
                let _ = DeleteObject(b.into());
                r
            });
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            r.map(|_| Self { x, y, w, h, data })
        }
    }
    /// Keeps one part of it, given in its own pixels, and lets the rest go.
    pub fn keep(self, r: RECT, post: Post, he: bool, scale: f32) {
        let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32);
        if w == 0 || h == 0 { return }
        let again = post.clone();
        aside(post, move |pics| {
            let t = std::time::Instant::now();
            let to = free(&folder(), &name(he));
            // It is seen at once. Writing it takes a moment longer.
            let start = (r.top as usize * self.w as usize + r.left as usize) * 4;
            let (tw, th, data) = noon::raster::shrink(&self.data[start..], self.w as usize * 4, (w as usize, h as usize), longest((w, h), scale) as usize);
            let thumb = Pixels { w: tw as u32, h: th as u32, data };
            again.send(News::Snap(Mail::New { file: to.clone(), size: (w, h), thumb, copied: false, ready: false }));
            let mut p = pics.png(&to, w, h)?;
            for y in (r.top..r.bottom).step_by(128) {
                let n = 128.min(r.bottom - y) as usize;
                let a = (y as usize * self.w as usize + r.left as usize) * 4;
                p.rows(&self.data[a..][..(n - 1) * self.w as usize * 4 + w as usize * 4], self.w as usize * 4)?;
            }
            drop(self);
            p.end()?;
            Ok(Mail::Ready(to, t.elapsed().as_millis()))
        });
    }
}

/// Puts a picture file on the clipboard.
pub fn copy(post: Post, file: PathBuf) { aside(post, move |pics| Ok(Mail::Copy(Clip::new(pics, &file)?))) }
/// Puts a copy where Windows keeps screenshots.
pub fn save(post: Post, file: PathBuf) { aside(post, move |_| Ok(Mail::Saved(store(&file)))) }
fn store(file: &Path) -> bool {
    let name = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    pictures().is_some_and(|d| { let _ = std::fs::create_dir_all(&d); std::fs::copy(file, free(&d, &name)).is_ok() })
}
fn pictures() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None).or_else(|_| SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_CREATE, None)).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}

/// The very small copy a blur is made from.
pub fn low(pics: &Pics, file: &Path) -> Result<Low> { let p = pics.decode_file(&file.to_string_lossy(), 320)?; Ok(Low { w: p.w as usize, h: p.h as usize, data: p.data }) }
/// Draws a shot with everything on it into a new file, a band at a time.
fn draw(pics: &Pics, file: &Path, sheet: &Sheet, k: f32, to: &Path) -> Result<(u32, u32)> {
    const BAND: u32 = 256;
    let (src, sw, sh) = pics.slow(file)?;
    let low = low(pics, file)?;
    let mut sheet = sheet.clone();
    sheet.cut = None;
    let part = sheet.part();
    let (x, y) = (((part.x * k).round() as u32).min(sw - 1), ((part.y * k).round() as u32).min(sh - 1));
    let (w, h) = (((part.w * k).round() as u32).clamp(1, sw - x), ((part.h * k).round() as u32).clamp(1, sh - y));
    let mut g = Gfx::new(Device::new(Need::Ui)?, true)?;
    let mut out = pics.png(to, w, h)?;
    let target = g.target(w, BAND)?;
    let cpu = unsafe { g.dc.CreateBitmap(D2D_SIZE_U { width: w, height: BAND }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))? };
    let mut rows = Pixels { w, h: BAND, data: vec![0; (w * BAND * 4) as usize] };
    for top in (0..h).step_by(BAND as usize) {
        let n = BAND.min(h - top);
        rows.h = n;
        rows.data.truncate((w * n * 4) as usize);
        unsafe {
            src.CopyPixels(&windows::Win32::Graphics::Imaging::WICRect { X: x as i32, Y: (y + top) as i32, Width: w as i32, Height: n as i32 }, w * 4, &mut rows.data)?;
            let b = g.bitmap(&rows)?;
            g.dc.SetTarget(&target);
            g.dc.BeginDraw();
            g.set(shift(0.0, 0.0));
            g.dc.DrawBitmap(&b, None, 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            g.set(scale_at(k, 0.0, 0.0) * shift(-(x as f32), -((y + top) as f32)));
            retouch::marks(&mut g, &sheet, &low, None);
            g.dc.EndDraw(None, None)?;
            g.dc.SetTarget(None);
            cpu.CopyFromBitmap(None, &target, None)?;
            let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let r = out.rows(std::slice::from_raw_parts(m.bits, (m.pitch * n) as usize), m.pitch as usize);
            cpu.Unmap()?;
            r?;
        }
    }
    out.end()?;
    Ok((w, h))
}
/// Makes the finished picture of a shot. A plain one needs none.
pub fn make(post: Post, id: u32, file: PathBuf, sheet: Sheet, k: f32, scale: f32) {
    aside(post, move |pics| {
        if sheet.plain() { let size = pics.size_file(&file.to_string_lossy())?; return Ok(Mail::Made { id, file: None, thumb: small(pics, &file, size, scale)? }) }
        let to = free(&folder(), &file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let size = draw(pics, &file, &sheet, k, &to)?;
        Ok(Mail::Made { id, thumb: small(pics, &to, size, scale)?, file: Some(to) })
    });
}
/// Noon ends while something is being drawn: the picture as it is goes where screenshots are kept. This one waits.
pub fn rescue(file: &Path, sheet: &Sheet, k: f32) {
    let to = free(&folder(), &file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    match Pics::new().and_then(|p| draw(&p, file, sheet, k, &to)) { Ok(_) => { store(&to); } Err(e) => crate::app::log(&format!("shot: {e:?}")) }
}
