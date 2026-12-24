//! Looks for a newer version, fetches it, checks it. Runs on its own thread and only ever writes into the app's folder.
use crate::services::{News, Post};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;
use noon::release::{Home, Latest, VERSION, newer};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::core::{HSTRING, PCWSTR, w};

/// Whether to look without being asked.
pub static AUTO: AtomicBool = AtomicBool::new(true);
pub enum Found { Ready(String), Newest, Failed }

/// Where new versions are published. Empty until there is such a place; then nothing is ever asked for.
pub fn feed() -> String {
    #[cfg(debug_assertions)]
    if let Ok(v) = std::env::var("NOON_FEED") { return v }
    include_str!("../assets/feed.txt").trim().to_string()
}

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
fn open(h: *mut core::ffi::c_void) -> Result<Handle, String> { if h.is_null() { Err(windows::core::Error::from_thread().to_string()) } else { Ok(Handle(h)) } }

/// A plain GET. Follows redirects, never from a safe address to an unsafe one, and stops at `max` bytes.
pub fn get(url: &str, max: usize) -> Result<Vec<u8>, String> { let mut all = Vec::new(); pull(url, max, &mut |b| all.extend_from_slice(b))?; Ok(all) }
/// The same, handed over piece by piece. Returns how many bytes there were.
pub fn pull(url: &str, max: usize, take: &mut dyn FnMut(&[u8])) -> Result<usize, String> {
    // While trying it out everything is asked of a server on this computer.
    #[cfg(debug_assertions)]
    let there = match std::env::var("NOON_NET") { Ok(v) => url.replacen("https://", &v, 1), _ => url.to_string() };
    #[cfg(debug_assertions)]
    let url = there.as_str();
    let (safe, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) { (Some(r), _) => (true, r), (_, Some(r)) if cfg!(debug_assertions) => (false, r), _ => return Err("not a safe address".into()) };
    let (host, path) = rest.split_once('/').ok_or("no path")?;
    let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().map_err(|_| "port")?), None => (host, if safe { 443 } else { 80 }) };
    unsafe {
        let s = open(WinHttpOpen(&HSTRING::from(format!("Noon/{VERSION}")), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let _ = WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 30_000);
        let c = open(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        let no = |e: windows::core::Error| e.to_string();
        // Packed on the way it is a tenth of the size. Where Windows cannot, it comes as it is.
        // Only gzip: "deflate" means two different things, and Windows gives up on the one that the weather sends.
        let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&WINHTTP_DECOMPRESSION_FLAG_GZIP.to_ne_bytes()));
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(no)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(no)?;
        let (mut code, mut n, mut i) = (0u32, 4u32, 0u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut code as *mut u32).cast()), &mut n, &mut i).map_err(no)?;
        if code != 200 { return Err(format!("the server answered {code}")) }
        let mut all = 0;
        let mut b = vec![0u8; 65536];
        loop {
            let mut n = 0u32;
            WinHttpReadData(r.0, b.as_mut_ptr().cast(), b.len() as u32, &mut n).map_err(no)?;
            if n == 0 { return Ok(all) }
            all += n as usize;
            if all > max { return Err("larger than announced".into()) }
            take(&b[..n as usize]);
        }
    }
}
pub fn sha256(b: &[u8]) -> String {
    let mut h = [0u8; 32];
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut h) }.is_err() { return String::new() }
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn look(feed: &str, home: &Home, asked: bool) -> Result<Option<String>, String> {
    let page = get(&format!("{feed}latest.txt"), 4096)?;
    let l = Latest::read(&String::from_utf8_lossy(&page)).ok_or("the page makes no sense")?;
    if !newer(&l.version, VERSION) || !asked && home.skipped(&l.version) { return Ok(None) }
    if home.waiting(VERSION).as_deref() == Some(&l.version) { return Ok(Some(l.version)) }
    let bytes = get(&format!("{feed}{}", l.file), l.size as usize)?;
    if bytes.len() as u64 != l.size || sha256(&bytes) != l.sha256 { return Err("the download is damaged".into()) }
    home.keep(&bytes, &l.version).map_err(|e| e.to_string())?;
    crate::app::log(&format!("version {} is ready", l.version));
    Ok(Some(l.version))
}

/// Starts looking. Send to the returned end to look right now.
pub fn start(feed: String, home: Home, post: Post) -> Sender<()> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut wait = Duration::from_secs(if cfg!(debug_assertions) { 3 } else { 25 });
        loop {
            let asked = match rx.recv_timeout(wait) { Ok(()) => true, Err(RecvTimeoutError::Timeout) => false, Err(_) => return };
            wait = Duration::from_secs(6 * 3600);
            if !asked && !AUTO.load(Ordering::Relaxed) { continue }
            match look(&feed, &home, asked) {
                Ok(Some(v)) => post.send(News::Update(Found::Ready(v))),
                Ok(None) => if asked { post.send(News::Update(Found::Newest)) },
                Err(e) => {
                    crate::app::log(&format!("update: {e}"));
                    wait = Duration::from_secs(1800);
                    if asked { post.send(News::Update(Found::Failed)) }
                }
            }
        }
    });
    tx
}
