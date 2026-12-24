//! A second, short Noon for one thing: what Windows loads for it goes away with it, and it can end without harm to the first one.
//! It is told what to do in lines, and answers in pieces: one letter, the length, and what there is to say.
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{PCSTR, PCWSTR};

// ---------- the first one ----------
pub struct Second { child: Option<Child>, to: ChildStdin }
impl Second {
    /// `each` hears what comes back, on a thread of its own, and none once it has ended.
    pub fn start(flag: &str, mut each: impl FnMut(Option<(u8, Vec<u8>)>) + Send + 'static) -> std::io::Result<Self> {
        // Whatever else runs comes first: the mouse, and the program somebody works in.
        let mut c = Command::new(std::env::current_exe()?).arg(flag).creation_flags(windows::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (to, from) = (c.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?, c.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?);
        std::thread::Builder::new().name(flag.trim_start_matches('-').into()).stack_size(128 << 10).spawn(move || { let mut r = BufReader::new(from); while let Some(m) = read(&mut r) { each(Some(m)) } each(None) })?;
        Ok(Self { child: Some(c), to })
    }
    /// Ends it now, and comes back once what it held is free.
    pub fn end(&mut self) { if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); } }
    pub fn say(&mut self, s: &str) { let _ = self.to.write_all(s.replace(['\n', '\r'], " ").as_bytes()).and_then(|_| self.to.write_all(b"\n")).and_then(|_| self.to.flush()); }
}
impl Drop for Second { fn drop(&mut self) { if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = std::thread::Builder::new().spawn(move || c.wait()); } } }
fn read(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    r.read_exact(&mut head).ok()?;
    let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if n > 64 << 20 { return None }
    let mut b = vec![0; n];
    r.read_exact(&mut b).ok()?;
    Some((head[0], b))
}

// ---------- the second one ----------
pub fn tell(kind: u8, b: &[&[u8]]) {
    let mut o = std::io::stdout().lock();
    let mut all = vec![kind];
    all.extend((b.iter().map(|b| b.len()).sum::<usize>() as u32).to_le_bytes());
    for b in b { all.extend(*b) }
    // Nobody listens any more.
    if o.write_all(&all).and_then(|_| o.flush()).is_err() { std::process::exit(0) }
}
/// What is asked, line by line. With the end of the first one this one ends at once, whatever it is doing.
#[allow(dead_code)]
pub fn asked(wake: impl Fn() + Send + 'static) -> Receiver<String> {
    let (to, from) = channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(|l| l.ok()) { if to.send(l).is_err() { break } wake() }
        std::process::exit(0)
    });
    from
}
/// Something from a part of Windows that not every Windows has, or that would otherwise be loaded at the start by all of us.
///
/// # Safety
/// `T` has to be the kind of function it is.
#[allow(dead_code)]
pub unsafe fn far<T: Copy>(dll: PCWSTR, name: PCSTR) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<usize>()) }
    unsafe {
        let m = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, name).map(|f| std::mem::transmute_copy::<_, T>(&f))
    }
}
