//! The second Noon that hands files to a phone and takes some from it, over the network at home and nowhere else.
//! Only who has the link gets anything, only the files that were chosen, and after ten minutes it is over.
use crate::second::{asked, far, tell};
use noon::share::{self, Ask};
use noon::stash;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::core::{BOOL, s, w};

/// It ends this long after it began, and gives whoever is in the middle of something so much more.
const LIVES: Duration = Duration::from_secs(600);
const MORE: Duration = Duration::from_secs(1200);
struct Desk { key: String, files: Vec<(String, u64)>, he: bool, seen: AtomicUsize, busy: AtomicUsize, last: AtomicU64, begun: Instant }

pub fn work() {
    let lines = asked(|| {});
    let (mut files, mut he, mut any) = (vec![], true, false);
    // Which files, and then in which language: that begins it.
    for l in lines { match l.split_once(' ') { Some(("f", p)) => if let Ok(m) = std::fs::metadata(p) && m.is_file() { files.push((p.to_string(), m.len())) }, Some(("g", l)) => { (he, any) = (l == "he", true); break } _ => {} } }
    if !any { return }
    // Only the network this computer is in: where there is none, there is no phone either.
    let ips = here();
    let Some(ip) = ips.first().copied() else { return tell(b'X', &[b"net"]) };
    let Ok(door) = TcpListener::bind((ip, 0)) else { return tell(b'X', &[b"net"]) };
    let Ok(at) = door.local_addr() else { return tell(b'X', &[b"net"]) };
    let mut chance = [0u8; 26];
    let ok = unsafe { far::<unsafe extern "system" fn(*mut u8, usize) -> BOOL>(w!("bcryptprimitives.dll"), s!("ProcessPrng")).is_some_and(|f| f(chance.as_mut_ptr(), chance.len()).as_bool()) };
    if !ok { return tell(b'X', &[b"net"]) }
    let d = Arc::new(Desk { key: share::word(&chance), files, he, seen: AtomicUsize::new(0), busy: AtomicUsize::new(0), last: AtomicU64::new(0), begun: Instant::now() });
    tell(b'U', &[format!("http://{at}/{}", d.key).as_bytes()]);
    let k = d.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let t = k.begun.elapsed();
        if t > LIVES && k.busy.load(Relaxed) == 0 || t > LIVES + MORE { tell(b'O', &[]); std::process::exit(0) }
    });
    for c in door.incoming() {
        let Ok(c) = c else { continue };
        if !c.peer_addr().is_ok_and(near) || d.busy.load(Relaxed) >= 12 { continue }
        let d = d.clone();
        d.busy.fetch_add(1, Relaxed);
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || { let _ = serve(c, &d); d.busy.fetch_sub(1, Relaxed); }).map_err(|_| ());
    }
}
/// From the same network or this very computer, never from outside.
fn near(a: SocketAddr) -> bool { match a.ip() { IpAddr::V4(a) => a.is_private() || a.is_link_local() || a.is_loopback() || (a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64) || here().iter().any(|h| h.octets()[..3] == a.octets()[..3]), _ => false } }
/// The addresses of this computer where others are: those with a way out first, a real cable or radio before what programs pretend.
fn here() -> Vec<Ipv4Addr> {
    unsafe {
        type Ask = unsafe extern "system" fn(u32, u32, *const core::ffi::c_void, *mut IP_ADAPTER_ADDRESSES_LH, *mut u32) -> u32;
        let mut all: Vec<((bool, bool, bool, u32), Ipv4Addr)> = vec![];
        if let Some(f) = far::<Ask>(w!("iphlpapi.dll"), s!("GetAdaptersAddresses")) {
            let mut n = 32u32 << 10;
            let mut b: Vec<u64> = vec![];
            for _ in 0..3 { b = vec![0; n as usize / 8 + 1]; if f(AF_INET.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS.0 | GAA_FLAG_SKIP_ANYCAST.0 | GAA_FLAG_SKIP_MULTICAST.0 | GAA_FLAG_SKIP_DNS_SERVER.0, std::ptr::null(), b.as_mut_ptr().cast(), &mut n) == 0 { break } b.clear() }
            let mut p: *const IP_ADAPTER_ADDRESSES_LH = if b.is_empty() { std::ptr::null() } else { b.as_ptr().cast() };
            while let Some(a) = p.as_ref() {
                p = a.Next;
                if a.OperStatus != IfOperStatusUp || a.IfType == 24 || a.IfType == 131 { continue }
                let Some(u) = a.FirstUnicastAddress.as_ref() else { continue };
                let sa = u.Address.lpSockaddr;
                if sa.is_null() || (*sa).sa_family != AF_INET { continue }
                let ip = Ipv4Addr::from(u32::from_be((*sa.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr));
                let said = format!("{} {}", a.Description.to_string().unwrap_or_default(), a.FriendlyName.to_string().unwrap_or_default()).to_lowercase();
                let made = ["virtual", "vpn", "hyper-v", "vethernet", "vmware", "tap-", "tunnel", "wireguard", "tailscale", "zerotier", "bluetooth"].iter().any(|w| said.contains(w));
                all.push(((a.FirstGatewayAddress.is_null(), made, !matches!(a.IfType, 6 | 71), a.Ipv4Metric), ip));
            }
        }
        all.sort_by_key(|a| a.0);
        all.into_iter().map(|a| a.1).collect()
    }
}
fn say(c: &mut TcpStream, code: &str, more: &str, body: &[u8], head: bool) -> std::io::Result<()> {
    c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\n{more}\r\n", body.len()).as_bytes())?;
    if !head { c.write_all(body)? }
    c.flush()
}
fn serve(mut c: TcpStream, d: &Desk) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(20)))?;
    c.set_write_timeout(Some(Duration::from_secs(40)))?;
    let (mut b, mut got) = (vec![0u8; 16 << 10], 0);
    let end = loop {
        let n = c.read(&mut b[got..])?;
        if n == 0 { return Ok(()) }
        got += n;
        if let Some(i) = b[..got].windows(4).position(|w| w == b"\r\n\r\n") { break i }
        if got == b.len() { return say(&mut c, "431 Too Large", "", b"", false) }
    };
    let head = String::from_utf8_lossy(&b[..end]).into_owned();
    match share::ask(&head, &d.key) {
        Ask::Nothing => say(&mut c, "404 Not Found", "", b"", false),
        _ if d.begun.elapsed() > LIVES => say(&mut c, "410 Gone", "", b"", false),
        Ask::Page => {
            if d.seen.fetch_add(1, Relaxed) == 0 { tell(b'V', &[]) }
            let list: Vec<(String, u64)> = d.files.iter().map(|f| (stash::name(&f.0).to_string(), f.1)).collect();
            say(&mut c, "200 OK", "Content-Type: text/html; charset=utf-8\r\n", share::page(&d.key, &list, d.he).as_bytes(), false)
        }
        Ask::File { i, see, part } => {
            let Some((path, _)) = d.files.get(i) else { return say(&mut c, "404 Not Found", "", b"", false) };
            let Ok(mut f) = std::fs::File::open(path) else { return say(&mut c, "404 Not Found", "", b"", false) };
            let size = f.metadata()?.len();
            let name = stash::name(path);
            let kind = share::mime(name);
            // Only a picture is shown right there. Everything else is kept as a file.
            let see = see && kind.starts_with("image/");
            let (code, from, n, more) = match part { None => ("200 OK", 0, size, String::new()), Some(p) => match share::part(p, size) { Some((a, n)) => ("206 Partial Content", a, n, format!("Content-Range: bytes {a}-{}/{size}\r\n", a + n - 1)), None => return say(&mut c, "416 Range Not Satisfiable", &format!("Content-Range: bytes */{size}\r\n"), b"", false) } };
            c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {n}\r\nContent-Type: {kind}\r\nContent-Disposition: {}\r\nAccept-Ranges: bytes\r\n{more}Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; sandbox\r\n\r\n", share::called(name, see)).as_bytes())?;
            f.seek(SeekFrom::Start(from))?;
            let (mut left, mut b) = (n, vec![0u8; 64 << 10]);
            while left > 0 { let want = (b.len() as u64).min(left) as usize; let k = f.read(&mut b[..want])?; if k == 0 { return Err(std::io::ErrorKind::UnexpectedEof.into()) } c.write_all(&b[..k])?; left -= k as u64 }
            c.flush()?;
            if !see { tell(b'S', &[name.as_bytes()]) }
            Ok(())
        }
        Ask::Up { name, size } => {
            let Some(dir) = crate::drop::downloads() else { return say(&mut c, "500 No Room", "", b"", false) };
            let name = share::landed(&name, if d.he { "קובץ מהטלפון" } else { "From the phone" });
            // Under another name until all of it is there.
            let half = crate::drop::free(&dir, &format!("{name}.part"));
            let mut go = || -> std::io::Result<()> {
                let mut f = std::fs::File::create_new(&half)?;
                let first = &b[end + 4..got];
                let first = &first[..first.len().min(size as usize)];
                f.write_all(first)?;
                let (mut left, mut b) = (size - first.len() as u64, vec![0u8; 64 << 10]);
                while left > 0 {
                    let want = (b.len() as u64).min(left) as usize;
                    let k = c.read(&mut b[..want])?;
                    if k == 0 { return Err(std::io::ErrorKind::UnexpectedEof.into()) }
                    f.write_all(&b[..k])?;
                    left -= k as u64;
                    // How far it is, a few times a second.
                    let (now, part) = (d.begun.elapsed().as_millis() as u64, ((size - left) * 100 / size.max(1)) as u8);
                    if now - d.last.load(Relaxed) > 250 { d.last.store(now, Relaxed); tell(b'C', &[&[part]]) }
                }
                f.flush()
            };
            if let Err(e) = go() { let _ = std::fs::remove_file(&half); let _ = say(&mut c, "500 Not Kept", "", b"", false); return Err(e) }
            let to = crate::drop::free(&dir, &name);
            std::fs::rename(&half, &to)?;
            // It came from somewhere else, and Windows should know that before it is opened.
            let _ = std::fs::write(format!("{}:Zone.Identifier", to.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
            tell(b'G', &[to.to_string_lossy().as_bytes()]);
            say(&mut c, "200 OK", "", b"", false)
        }
    }
}
