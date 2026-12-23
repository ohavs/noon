//! Things that are dragged onto the island. Windows tells our window when something is over it; the mouse itself is never watched.
use crate::win::{Ev, note};
use noon::copies::{self, Kind};
use noon::stash;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
use windows::core::{HSTRING, PCWSTR, Ref, Result, implement, w};

/// What was let go: files that are somewhere already, or words that have to become one.
pub enum Got { Files(Vec<String>), Words(String) }
thread_local! {
    static GOT: RefCell<Option<Got>> = const { RefCell::new(None) };
    /// What is being dragged comes from the island itself.
    pub static OURS: Cell<bool> = const { Cell::new(false) };
    /// What the two objects below know: Windows calls them only on the thread that has the window, and there is one of each.
    static HERE: Cell<isize> = const { Cell::new(0) };
    static HELP: RefCell<Option<IDropTargetHelper>> = const { RefCell::new(None) };
    static GOOD: Cell<bool> = const { Cell::new(false) };
    static STEP: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
}
pub fn take() -> Option<Got> { GOT.with(|g| g.borrow_mut().take()) }

/// Whether something is being dragged with a picture under the mouse, anywhere. Asked only while a button is held.
pub fn going() -> bool { !OURS.get() && unsafe { FindWindowW(w!("SysDragImage"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) } }

fn want(kind: u32, index: i32, how: TYMED) -> FORMATETC { FORMATETC { cfFormat: kind as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: index, tymed: how.0 as u32 } }
fn named(n: PCWSTR) -> u32 { unsafe { RegisterClipboardFormatW(n) } }
fn has(d: &IDataObject, kind: u32) -> bool { unsafe { d.QueryGetData(&want(kind, -1, TYMED_HGLOBAL)).is_ok() } }
fn lump(d: &IDataObject, kind: u32) -> Option<Vec<u8>> {
    unsafe {
        let mut m = d.GetData(&want(kind, -1, TYMED_HGLOBAL)).ok()?;
        let b = bytes(m.u.hGlobal);
        ReleaseStgMedium(&mut m);
        b
    }
}
pub fn bytes(h: HGLOBAL) -> Option<Vec<u8>> {
    unsafe {
        let p = GlobalLock(h).cast::<u8>();
        if p.is_null() { return None }
        let b = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
        let _ = GlobalUnlock(h);
        Some(b)
    }
}
/// The paths in a list of files as Windows hands it around.
pub fn paths(h: HDROP) -> Vec<String> {
    unsafe {
        (0..DragQueryFileW(h, u32::MAX, None).min(200)).filter_map(|i| {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
            (n > 0).then(|| String::from_utf16_lossy(&b[..n]))
        }).collect()
    }
}
pub fn wide(b: &[u8]) -> String { let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) }

/// Where files that did not exist before are put.
pub fn downloads() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}
/// A name that is still free there.
pub fn free(dir: &Path, name: &str) -> PathBuf {
    let (a, b) = match name.rsplit_once('.') { Some((a, b)) if !a.is_empty() => (a, format!(".{b}")), _ => (name, String::new()) };
    (1..).map(|i| dir.join(if i == 1 { name.to_string() } else { format!("{a} ({i}){b}") })).find(|p| !p.exists()).unwrap()
}

/// Files that are only offered, like a picture on a web page or something attached to a mail: written now, while they can be read.
fn offered(d: &IDataObject) -> Option<Vec<String>> {
    let list = lump(d, named(CFSTR_FILEDESCRIPTORW))?;
    let (dir, one) = (downloads()?, size_of::<FILEDESCRIPTORW>());
    let n = u32::from_le_bytes(list.get(..4)?.try_into().ok()?).min(60) as usize;
    let mut out = vec![];
    for i in 0..n {
        let Some(b) = list.get(4 + i * one..4 + (i + 1) * one) else { break };
        // SAFETY: as many bytes as this plain description has.
        let f = unsafe { b.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() };
        let (flags, attributes, name) = (f.dwFlags, f.dwFileAttributes, f.cFileName);
        if flags & FD_ATTRIBUTES.0 as u32 != 0 && attributes & 16 != 0 { continue }
        let name: Vec<u16> = name.iter().copied().take_while(|c| *c != 0).collect();
        let to = free(&dir, &stash::safe(stash::name(&String::from_utf16_lossy(&name)), "file"));
        match write(d, i as i32, &to) { Ok(()) => { foreign(&to); out.push(to.to_string_lossy().into_owned()) } Err(e) => { crate::app::log(&format!("dropped file {i}: {e:?}")); let _ = std::fs::remove_file(&to); } }
    }
    (!out.is_empty()).then_some(out)
}
/// Windows asks before it runs what came from elsewhere, as long as somebody wrote down that it did.
fn foreign(p: &Path) { let mut p = p.as_os_str().to_owned(); p.push(":Zone.Identifier"); let _ = std::fs::write(p, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
fn write(d: &IDataObject, i: i32, to: &Path) -> Result<()> {
    use std::io::Write;
    let bad = |_| windows::core::Error::from_thread();
    unsafe {
        let mut m = d.GetData(&want(named(CFSTR_FILECONTENTS), i, TYMED(TYMED_ISTREAM.0 | TYMED_HGLOBAL.0)))?;
        let r = (|| {
            let mut f = std::fs::File::create(to).map_err(bad)?;
            if m.tymed == TYMED_HGLOBAL.0 as u32 { return f.write_all(&bytes(m.u.hGlobal).unwrap_or_default()).map_err(bad) }
            let s = m.u.pstm.as_ref().ok_or_else(windows::core::Error::empty)?;
            // Some leave it at its end.
            let _ = s.Seek(0, STREAM_SEEK_SET, None);
            let mut b = vec![0u8; 256 << 10];
            loop {
                let mut n = 0;
                s.Read(b.as_mut_ptr().cast(), b.len() as u32, Some(&mut n)).ok()?;
                if n == 0 { return Ok(()) }
                f.write_all(&b[..n as usize]).map_err(bad)?;
            }
        })();
        ReleaseStgMedium(&mut m);
        r
    }
}
/// Words become a file: a way to a page if they are one, or else plain text. Not for the main thread.
pub fn save(words: &str, he: bool) -> Option<String> {
    let dir = downloads()?;
    let link = copies::kind(words) == Kind::Link && words.contains("://");
    let (name, text) = if link { (words.trim().split("://").nth(1).unwrap_or("").split(['/', '?']).next().unwrap_or("").to_string() + ".url", format!("[InternetShortcut]\r\nURL={}\r\n", words.trim())) } else { (stash::called(words, if he { "קטע" } else { "Text" }) + ".txt", words.to_string()) };
    let to = free(&dir, &stash::safe(&name, "text.txt"));
    std::fs::write(&to, text).ok()?;
    Some(to.to_string_lossy().into_owned())
}
/// What lies among passing files would soon be gone, so it gets a copy that stays. Not for the main thread.
pub fn settle(path: String) -> String {
    let p = Path::new(&path);
    let low = |p: &Path| p.to_string_lossy().to_lowercase();
    if !p.is_file() || !low(p).starts_with(&low(&std::env::temp_dir())) { return path }
    downloads().map(|d| free(&d, stash::name(&path))).filter(|to| std::fs::copy(p, to).is_ok()).map_or(path.clone(), |to| to.to_string_lossy().into_owned())
}

#[implement(IDropTarget)]
struct Target;
impl Target {
    /// Always a copy: nothing may vanish from where it was.
    fn answer(&self, may: DROPEFFECT) -> DROPEFFECT { if !GOOD.get() { DROPEFFECT_NONE } else if may.0 & DROPEFFECT_COPY.0 != 0 { DROPEFFECT_COPY } else if may.0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else { DROPEFFECT_NONE } }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let d = data.ok()?;
            GOOD.set(!OURS.get() && (has(d, CF_HDROP.0 as u32) || has(d, named(CFSTR_FILEDESCRIPTORW)) || has(d, CF_UNICODETEXT.0 as u32)));
            *effect = self.answer(*effect);
            // The picture under the mouse goes on over our window.
            let help: Option<IDropTargetHelper> = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
            if let Some(h) = &help { let _ = h.DragEnter(HWND(HERE.get() as _), d, &POINT { x: pt.x, y: pt.y }, *effect); }
            HELP.set(help);
            if *effect != DROPEFFECT_NONE { note(Ev::Drag(Some((pt.x, pt.y)))) }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *effect = self.answer(*effect);
            HELP.with(|h| if let Some(h) = &*h.borrow() { let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *effect); });
            if *effect != DROPEFFECT_NONE { note(Ev::Drag(Some((pt.x, pt.y)))) }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(h) = HELP.take() { unsafe { let _ = h.DragLeave(); } }
        if GOOD.replace(false) { note(Ev::Drag(None)) }
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let d = data.ok()?;
            *effect = self.answer(*effect);
            if let Some(h) = HELP.take() { let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, *effect); }
            if !GOOD.replace(false) || *effect == DROPEFFECT_NONE { return Ok(()) }
            let files = lump(d, CF_HDROP.0 as u32).is_some().then(|| d.GetData(&want(CF_HDROP.0 as u32, -1, TYMED_HGLOBAL)).ok()).flatten().map(|mut m| { let p = paths(HDROP(m.u.hGlobal.0)); ReleaseStgMedium(&mut m); p }).filter(|p| !p.is_empty());
            let got = files.or_else(|| offered(d)).map(Got::Files).or_else(|| lump(d, CF_UNICODETEXT.0 as u32).map(|b| wide(&b)).filter(|t| !t.trim().is_empty()).map(Got::Words));
            if got.is_none() { *effect = DROPEFFECT_NONE; note(Ev::Drag(None)); return Ok(()) }
            GOT.with(|g| *g.borrow_mut() = got);
            note(Ev::Dropped);
        }
        Ok(())
    }
}
/// Lets things be dropped on a window, or no more.
pub fn welcome(h: HWND, on: bool) {
    unsafe {
        let r = if on { let _ = OleInitialize(None); HERE.set(h.0 as isize); let t: IDropTarget = Target.into(); RegisterDragDrop(h, &t) } else { RevokeDragDrop(h) };
        if let Err(e) = r { crate::app::log(&format!("dropping: {e:?}")) }
    }
}

/// Watches a drag that began here, for the moment it leaves the island.
#[implement(IDropSource)]
struct Source;
impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: windows::core::BOOL, keys: MODIFIERKEYS_FLAGS) -> windows::core::HRESULT {
        if escape.as_bool() || keys.0 & 2 != 0 { return DRAGDROP_S_CANCEL }
        if keys.0 & 1 == 0 { return DRAGDROP_S_DROP }
        STEP.with(|s| if let Ok(mut f) = s.try_borrow_mut() && let Some(f) = &mut *f { f() });
        S_OK
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> windows::core::HRESULT { DRAGDROP_S_USEDEFAULTCURSORS }
}
/// Lets the user drag files into another program or folder, with a small picture under the mouse. Returns when they were let go.
/// `step` is called again and again on the way.
pub fn carry(files: &[&Path], thumb: &crate::gfx::Pixels, step: impl FnMut()) -> Result<bool> {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let _ = OleInitialize(None);
        let mut ids = vec![];
        for f in files { let mut p = std::ptr::null_mut(); if SHParseDisplayName(&HSTRING::from(f.as_os_str()), None, &mut p, 0, None).is_ok() { ids.push(p as *const Common::ITEMIDLIST) } }
        let data = if ids.is_empty() { Err(windows::core::Error::from(ERROR_FILE_NOT_FOUND)) } else { SHCreateShellItemArrayFromIDLists(&ids).and_then(|a| a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)) };
        for p in ids { ILFree(Some(p)) }
        let data = data?;
        let mut p = std::ptr::null_mut();
        if let (Ok(help), Ok(b)) = (CoCreateInstance::<_, IDragSourceHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER), CreateDIBSection(None, &crate::snap::top_down(thumb.w as i32, thumb.h as i32), DIB_RGB_COLORS, &mut p, None, 0)) {
            std::ptr::copy_nonoverlapping(thumb.data.as_ptr(), p.cast(), thumb.data.len());
            let i = SHDRAGIMAGE { sizeDragImage: SIZE { cx: thumb.w as i32, cy: thumb.h as i32 }, ptOffset: POINT { x: thumb.w as i32 / 2, y: thumb.h as i32 / 2 }, hbmpDragImage: b, crColorKey: COLORREF(0xffff_ffff) };
            if help.InitializeFromBitmap(&i, &data).is_err() { let _ = DeleteObject(b.into()); }
        }
        // SAFETY: it is taken out again below, before what it borrows can be gone.
        let step: Box<dyn FnMut()> = std::mem::transmute::<Box<dyn FnMut() + '_>, Box<dyn FnMut() + 'static>>(Box::new(step));
        STEP.set(Some(step));
        let from: IDropSource = Source.into();
        OURS.set(true);
        let r = SHDoDragDrop(None, &data, &from, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0));
        OURS.set(false);
        STEP.set(None);
        Ok(r?.0 != 0)
    }
}
