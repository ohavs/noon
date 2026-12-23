//! What the computer plays right now, as bars from the low tones to the high ones. Runs only while the bars are on the screen and music plays.
use noon::sound::Ear;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::Result;

pub const BARS: usize = 34;
struct Shared { bars: [AtomicU32; BARS], end: AtomicBool, over: AtomicBool, heard: AtomicBool }
/// Listening ends when this is dropped.
pub struct Listen(Arc<Shared>);
impl Drop for Listen { fn drop(&mut self) { self.0.end.store(true, Ordering::Relaxed) } }
impl Listen {
    pub fn new() -> Option<Self> {
        let s = Arc::new(Shared { bars: [const { AtomicU32::new(0) }; BARS], end: AtomicBool::new(false), over: AtomicBool::new(false), heard: AtomicBool::new(false) });
        let t = s.clone();
        std::thread::Builder::new().name("sound".into()).stack_size(128 << 10).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            if let Err(e) = hear(&t) { crate::app::log(&format!("listening: {e:?}")) }
            t.over.store(true, Ordering::Relaxed);
            unsafe { CoUninitialize() }
        }).ok()?;
        Some(Self(s))
    }
    /// The device went away, or sound cannot be listened to here.
    pub fn over(&self) -> bool { self.0.over.load(Ordering::Relaxed) }
    /// Whether anything was heard. Some players do not let their sound be listened to.
    pub fn heard(&self) -> bool { self.0.heard.load(Ordering::Relaxed) }
    pub fn bars(&self) -> [f32; BARS] { std::array::from_fn(|i| f32::from_bits(self.0.bars[i].load(Ordering::Relaxed))) }
}
fn hear(s: &Shared) -> Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        // Where nothing lets itself be listened to (Wine), a test build listens to what is recorded.
        let test = cfg!(debug_assertions) && std::env::var_os("NOON_RECORD").is_some();
        let c: IAudioClient = all.GetDefaultAudioEndpoint(if test { eCapture } else { eRender }, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let (rate, ch, bits, size) = ((*f).nSamplesPerSec as f32, (*f).nChannels.max(1) as usize, (*f).wBitsPerSample, (*f).nBlockAlign as usize);
        // Two tenths of a second, so that a late look loses nothing.
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, if test { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK }, 2_000_000, 0, f, None);
        CoTaskMemFree(Some(f.cast()));
        r?;
        let q: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let (mut ear, mut out, mut last) = (Ear::new(rate), [0.0; BARS], Instant::now());
        while !s.end.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(18));
            let mut any = false;
            while q.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                q.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let n = n as usize;
                let quiet = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                for i in 0..n {
                    let at = p.add(i * size);
                    let v = if quiet { 0.0 } else { (0..ch).map(|k| if bits == 32 { at.cast::<f32>().add(k).read_unaligned() } else { at.cast::<i16>().add(k).read_unaligned() as f32 / 32768.0 }).sum::<f32>() / ch as f32 };
                    ear.add(v);
                }
                q.ReleaseBuffer(n as u32)?;
                any |= n > 0;
            }
            // Nothing plays: nothing comes at all, not even silence.
            if any { last = Instant::now() } else if last.elapsed().as_millis() > 60 { for _ in 0..1024 { ear.add(0.0) } }
            ear.bars(&mut out);
            if !ear.silent() { s.heard.store(true, Ordering::Relaxed) }
            for (a, v) in s.bars.iter().zip(out) { a.store(v.to_bits(), Ordering::Relaxed) }
        }
        c.Stop()
    }
}
