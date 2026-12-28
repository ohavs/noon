//! Drawing: a thin, immediate layer over Direct2D and DirectWrite. All colour alpha goes through `alpha`, so fading needs no layers.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use noon::icons::ICONS;
use noon::shape::{self, Seg};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub type Rgba = [f32; 4];
pub const INK: Rgba = [0.961, 0.965, 0.973, 1.0];
pub const MUTE: Rgba = [0.627, 0.639, 0.678, 1.0];
pub const BODY: Rgba = [0.027, 0.031, 0.043, 1.0];
pub const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
pub const fn hex(c: u32, a: f32) -> Rgba {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, a]
}
pub const fn white(a: f32) -> Rgba { [1.0, 1.0, 1.0, a] }
/// Whether words are read from the right: by the first letter, or by the mark before it.
pub fn leans(s: &str) -> bool { match s.chars().next() { Some('\u{200f}') => true, Some('\u{200e}') => false, _ => s.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..='\u{6ff}').contains(&c)) } }
/// Between two colours.
pub fn blend(a: Rgba, b: Rgba, k: f32) -> Rgba { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
pub fn fade(c: Rgba, a: f32) -> Rgba { [c[0], c[1], c[2], c[3] * a] }

/// Whether to draw with the graphics card. Its driver brings along a few hundred megabytes of its own into our process, so by default Windows draws for us on the processor.
pub static CARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// What draws. Everyone who draws shares one, and it is let go together with the last of them.
pub struct Gpu { card: bool, pub d3d: ID3D11Device, pub d2d: ID2D1Device, pub factory: ID2D1Factory1, pub name: String }
impl Gpu {
    pub fn get() -> Result<Rc<Self>> {
        thread_local! { static LAST: RefCell<Weak<Gpu>> = const { RefCell::new(Weak::new()) } }
        LAST.with(|l| {
            let card = CARD.load(std::sync::atomic::Ordering::Relaxed);
            if let Some(g) = l.borrow().upgrade().filter(|g| g.alive() && g.card == card) { return Ok(g) }
            let g = Rc::new(Self::new(card)?);
            *l.borrow_mut() = Rc::downgrade(&g);
            Ok(g)
        })
    }
    fn new(card: bool) -> Result<Self> {
        unsafe {
            let (mut d3d, mut name) = (None, String::from("software"));
            // No threads of the driver's own: they cost memory and this draws very little.
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
            let make = |a: Option<&IDXGIAdapter>, kind, out: &mut Option<ID3D11Device>| D3D11CreateDevice(a, kind, Default::default(), flags, None, D3D11_SDK_VERSION, Some(out), None, None);
            if card {
                // The integrated one first, so a gaming card can stay asleep.
                let low: Result<IDXGIAdapter1> = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)).and_then(|f| f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER));
                if let Ok(a) = &low { let _ = make(Some(&a.cast()?), D3D_DRIVER_TYPE_UNKNOWN, &mut d3d); }
                if d3d.is_none() { let _ = make(None, D3D_DRIVER_TYPE_HARDWARE, &mut d3d); }
            }
            if d3d.is_none() && make(None, D3D_DRIVER_TYPE_WARP, &mut d3d).is_err() { make(None, D3D_DRIVER_TYPE_HARDWARE, &mut d3d)? }
            let d3d = d3d.ok_or_else(windows::core::Error::empty)?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            if let Ok(d) = dxgi.GetAdapter().and_then(|a| a.GetDesc()) {
                name = String::from_utf16_lossy(&d.Description).split('\0').next().unwrap_or("").to_string();
            }
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            Ok(Self { card, d3d, d2d, factory, name })
        }
    }
    pub fn alive(&self) -> bool { unsafe { self.d3d.GetDeviceRemovedReason().is_ok() } }
}

macro_rules! faces { ($($n:literal)*) => { &[$(($n, include_bytes!(concat!("../assets/faces/", $n, ".ttf")))),*] } }
/// The desktop's own faces: digits for the clock, full Hebrew and Latin for text.
const FACES: &[(&str, &[u8])] = faces!("classic" "round" "tall" "poster" "heavy" "soft" "book" "fine" "thin" "wide" "tech" "dots" "neon" "lines" "deco" "block" "hand" "rubik" "heebo" "frank" "suez" "secular" "karantina" "amatic" "varela" "bella" "playpen" "fredoka");
const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/ui400.ttf"), include_bytes!("../assets/ui500.ttf"), include_bytes!("../assets/ui600.ttf"), include_bytes!("../assets/ui700.ttf"),
];
/// Which fonts someone needs. Nobody pays for the others.
pub enum Need<'a> { Ui, All, Only(&'a [&'a str]) }

/// Text: the letters themselves, without any drawing.
pub struct Type { pub dwrite: IDWriteFactory5, pub fonts: IDWriteFontCollection1, loader: IDWriteInMemoryFontFileLoader }
impl Drop for Type { fn drop(&mut self) { unsafe { let _ = self.dwrite.UnregisterFontFileLoader(&self.loader); } } }
impl Type {
    pub fn new(need: Need) -> Result<Self> {
        unsafe {
            let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = dwrite.CreateInMemoryFontFileLoader()?;
            dwrite.RegisterFontFileLoader(&loader)?;
            let set = dwrite.CreateFontSetBuilder()?;
            // The letters lie in the program file itself and stay there; an owner tells Windows not to copy them.
            let owner: windows::core::IUnknown = dwrite.CreateRenderingParams()?.cast()?;
            let add = |f: &'static [u8]| -> Result<()> { set.AddFontFile(&loader.CreateInMemoryFontFileReference(&dwrite, f.as_ptr().cast(), f.len() as u32, &owner)?) };
            match need {
                Need::Only(ids) => { add(FONTS[2])?; for f in FACES.iter().filter(|f| ids.contains(&f.0)) { add(f.1)? } }
                Need::Ui => for f in FONTS { add(f)? },
                Need::All => { for f in FONTS { add(f)? } for f in FACES { add(f.1)? } }
            }
            let fonts = dwrite.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            Ok(Self { dwrite, fonts, loader })
        }
    }
    /// One line of words, and how wide it is, `max` at most: what does not fit ends in dots.
    pub fn line(&self, s: &str, size: f32, weight: u32, max: f32) -> Option<(IDWriteTextLayout, f32)> {
        unsafe {
            let f = self.dwrite.CreateTextFormat(w!("Google Sans"), &self.fonts, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("he-IL")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            f.SetReadingDirection(if leans(s) { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            let sign = self.dwrite.CreateEllipsisTrimmingSign(&f).ok();
            let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, sign.as_ref());
            let t: Vec<u16> = s.encode_utf16().collect();
            let probe = self.dwrite.CreateTextLayout(&t, &f, 4000.0, 0.0).ok()?;
            // Equal-width digits, so clocks and timers do not jitter.
            let digits = s.chars().any(|c| c.is_ascii_digit());
            let even = |l: &IDWriteTextLayout| if digits && let Ok(ty) = self.dwrite.CreateTypography() {
                let _ = ty.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 });
                let _ = l.SetTypography(&ty, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 });
            };
            even(&probe);
            let mut tm = DWRITE_TEXT_METRICS::default();
            probe.GetMetrics(&mut tm).ok()?;
            let wd = (tm.widthIncludingTrailingWhitespace + 0.6).min(max);
            let l = self.dwrite.CreateTextLayout(&t, &f, wd, tm.height).ok()?;
            even(&l);
            Some((l, wd))
        }
    }
    /// Words that go on in the next line when there is no more room, and how high they are.
    pub fn paragraph(&self, s: &str, w: f32, size: f32, weight: u32, line: f32, rtl: bool) -> Option<(IDWriteTextLayout, f32)> {
        unsafe {
            let f = self.dwrite.CreateTextFormat(w!("Google Sans"), &self.fonts, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("he-IL")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK).ok()?;
            f.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, line * 0.72).ok()?;
            let l = self.dwrite.CreateTextLayout(&s.encode_utf16().collect::<Vec<u16>>(), &f, w, 0.0).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m).ok()?;
            Some((l, m.lineCount.max(1) as f32 * line))
        }
    }
    /// Big desktop text. Returns the layout and its ink: left, top, width and height of what the eye really sees.
    pub fn face(&self, id: &str, track: f32, s: &str, px: f32) -> Option<(IDWriteTextLayout, [f32; 4])> {
        unsafe {
            let fam = if id == "gs" { "Google Sans".to_string() } else { format!("tz{id}") };
            let rtl = s.chars().any(|c| ('\u{590}'..='\u{6ff}').contains(&c));
            let f = self.dwrite.CreateTextFormat(&HSTRING::from(fam), &self.fonts, DWRITE_FONT_WEIGHT(if id == "gs" { 600 } else { 400 }), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("he-IL")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            f.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            let t: Vec<u16> = s.encode_utf16().collect();
            let size = px * (t.len() as f32 + 2.0) * 1.6;
            let l = self.dwrite.CreateTextLayout(&t, &f, size, px * 3.0).ok()?;
            if track != 0.0 && let Ok(l1) = l.cast::<IDWriteTextLayout1>() { let _ = l1.SetCharacterSpacing(0.0, track * px, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 }); }
            let o = l.GetOverhangMetrics().ok()?;
            Some((l, [-o.left, -o.top, size + o.right + o.left, px * 3.0 + o.bottom + o.top]))
        }
    }
}

/// Picture files.
pub struct Pics(IWICImagingFactory);
impl Pics {
    pub fn new() -> Result<Self> { unsafe { Ok(Self(CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?)) } }
    fn open(&self, bytes: &[u8]) -> Result<IWICBitmapSource> {
        unsafe {
            let s = self.0.CreateStream()?;
            s.InitializeFromMemory(bytes)?;
            self.0.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?.cast()
        }
    }
    fn open_file(&self, path: &str) -> Result<IWICBitmapSource> { unsafe { self.0.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?.cast() } }
    /// Decodes picture bytes to premultiplied BGRA, no side larger than `max`.
    pub fn decode(&self, bytes: &[u8], max: u32) -> Result<Pixels> { self.fit(&self.open(bytes)?, max) }
    pub fn decode_file(&self, path: &str, max: u32) -> Result<Pixels> { self.fit(&self.open_file(path)?, max) }
    /// Width and height, without decoding anything.
    pub fn size(&self, bytes: &[u8]) -> Result<(u32, u32)> { let (mut w, mut h) = (0, 0); unsafe { self.open(bytes)?.GetSize(&mut w, &mut h)? } Ok((w, h)) }
    pub fn size_file(&self, path: &str) -> Result<(u32, u32)> { let (mut w, mut h) = (0, 0); unsafe { self.open_file(path)?.GetSize(&mut w, &mut h)? } Ok((w, h)) }
    /// One rectangle of a picture file that is wanted: `choose` gets its size, the way the camera was held, and says how large all of it becomes and which part.
    pub fn upright(&self, path: &str, choose: impl FnOnce(u32, u32) -> std::result::Result<((u32, u32), (u32, u32, u32, u32)), String>) -> std::result::Result<Pixels, String> {
        use noon::front::{held, lies};
        let src = self.open_file(path).map_err(|e| e.message())?;
        // Phones do not turn the picture, they only note how they were held.
        let mut head = Vec::new();
        let _ = std::fs::File::open(path).and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, 1 << 18), &mut head));
        let held = held(&head);
        let side = |(a, b): (u32, u32)| if held > 4 { (b, a) } else { (a, b) };
        let (mut w, mut h) = (0, 0);
        unsafe { src.GetSize(&mut w, &mut h).map_err(|e| e.message())? }
        let (w, h) = side((w, h));
        let (full, (x, y, w, h)) = choose(w, h)?;
        let (a, b) = (lies(held, full, (x, y)), lies(held, full, (x + w - 1, y + h - 1)));
        let (l, t) = (a.0.min(b.0), a.1.min(b.1));
        let (sw, sh) = side((w, h));
        let mut data = vec![0u8; (w * h * 4) as usize];
        self.piece(&src, side(full), (l, t, sw, sh), WICBitmapInterpolationModeFant, &GUID_WICPixelFormat32bppPBGRA, 4, &mut data).map_err(|e| e.message())?;
        if held > 1 { let d: &[[u8; 4]] = data.as_chunks().0; data = (0..w * h).flat_map(|i| { let p = lies(held, (w, h), (i % w, i / w)); d[(p.1 * sw + p.0) as usize] }).collect(); }
        Ok(Pixels { w, h, data })
    }
    /// A picture file that is read piece by piece from top to bottom, never all at once.
    pub fn slow(&self, path: &std::path::Path) -> Result<(IWICBitmapSource, u32, u32)> {
        unsafe {
            let (src, c) = (self.open_file(&path.to_string_lossy())?, self.0.CreateFormatConverter()?);
            c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            Ok((c.cast()?, w, h))
        }
    }
    /// One rectangle (left, top, width, height) of a picture file whose whole size becomes `full`.
    pub fn part_file(&self, path: &std::path::Path, full: (u32, u32), r: (u32, u32, u32, u32)) -> Result<Pixels> {
        let mut data = vec![0u8; (r.2 * r.3 * 4) as usize];
        self.piece(&self.open_file(&path.to_string_lossy())?, full, r, WICBitmapInterpolationModeFant, &GUID_WICPixelFormat32bppPBGRA, 4, &mut data)?;
        Ok(Pixels { w: r.2, h: r.3, data })
    }
    /// A new picture file. Rows go in from top to bottom, as they come.
    pub fn png(&self, path: &std::path::Path, w: u32, h: u32) -> Result<Png> {
        unsafe {
            let s = self.0.CreateStream()?;
            s.InitializeFromFilename(&HSTRING::from(path.as_os_str()), windows::Win32::Foundation::GENERIC_WRITE.0)?;
            self.write(&s.cast()?, w, h, None)
        }
    }
    /// The same picture as such a file, but only in memory.
    pub fn pack(&self, p: &Pixels) -> Result<Vec<u8>> { self.held(|s| { let mut f = self.write(s, p.w, p.h, None)?; f.rows(&p.data, p.w as usize * 4)?; f.end() }) }
    /// The same as a JPEG that is not progressive, so that it can be read row by row. `q`: how good, 0 to 1.
    pub fn jpg(&self, p: &Pixels, q: f32) -> Result<Vec<u8>> { self.held(|s| { let mut f = self.write(s, p.w, p.h, Some(q))?; f.rows(&p.data, p.w as usize * 4)?; f.end() }) }
    /// A picture file in another form, as large as it is, with its colours as every screen knows them. `held`: how the camera was held.
    /// `q`: as a JPEG that good, on white where one could see through it; none: as a PNG that keeps all of it. Returns width and height too.
    pub fn again(&self, path: &str, held: u8, q: Option<f32>) -> Result<(Vec<u8>, u32, u32)> {
        unsafe {
            let first = self.0.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let through = self.0.CreateComponentInfo(&first.GetPixelFormat()?).and_then(|i| i.cast::<IWICPixelFormatInfo2>()).and_then(|i| i.SupportsTransparency()).is_ok_and(|b| b.as_bool());
            let mut src: IWICBitmapSource = first.cast()?;
            // Colours of a camera or a printer become those of a common screen.
            let own = || -> Option<IWICBitmapSource> {
                let mut n = 0;
                let mut all = [const { None }; 4];
                for c in &mut all { *c = Some(self.0.CreateColorContext().ok()?) }
                first.GetColorContexts(&mut all, &mut n).ok()?;
                let c = all.into_iter().take(n as usize).flatten().find(|c| c.GetType().is_ok_and(|t| t == WICColorContextProfile || c.GetExifColorSpace().is_ok_and(|s| s == 2)))?;
                let (to, t) = (self.0.CreateColorContext().ok()?, self.0.CreateColorTransformer().ok()?);
                to.InitializeFromExifColorSpace(1).ok()?;
                t.Initialize(&src, &c, &to, if through { &GUID_WICPixelFormat32bppBGRA } else { &GUID_WICPixelFormat24bppBGR }).ok()?;
                t.cast().ok()
            };
            if let Some(s) = own() { src = s }
            let format = match (through, q) { (true, Some(_)) => GUID_WICPixelFormat32bppPBGRA, (true, None) => GUID_WICPixelFormat32bppBGRA, _ => GUID_WICPixelFormat24bppBGR };
            let c = self.0.CreateFormatConverter()?;
            c.Initialize(&src, &format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            src = c.cast()?;
            if (2..=8).contains(&held) {
                let f = self.0.CreateBitmapFlipRotator()?;
                let how = match held { 2 => WICBitmapTransformFlipHorizontal, 3 => WICBitmapTransformRotate180, 4 => WICBitmapTransformFlipVertical, 5 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0), 6 => WICBitmapTransformRotate90, 7 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0), _ => WICBitmapTransformRotate270 };
                // Turning jumps about in it, so it has to lie open for that.
                f.Initialize(&self.0.CreateBitmapFromSource(&src, WICBitmapCacheOnLoad)?, how)?;
                src = f.cast()?;
            }
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let b = self.held(|s| {
                let (e, f) = self.sheet(s, w, h, q, if through && q.is_none() { GUID_WICPixelFormat32bppBGRA } else { GUID_WICPixelFormat24bppBGR })?;
                if through && q.is_some() {
                    let mut p = Png { e, f, w: w as usize, rows: vec![] };
                    let mut y = 0;
                    while y < h {
                        let n = 64.min(h - y);
                        let mut b = vec![0u8; (w * n * 4) as usize];
                        src.CopyPixels(&WICRect { X: 0, Y: y as i32, Width: w as i32, Height: n as i32 }, w * 4, &mut b)?;
                        for c in b.as_chunks_mut::<4>().0 { let a = 255 - c[3]; for v in &mut c[..3] { *v = v.saturating_add(a) } }
                        p.rows(&b, w as usize * 4)?;
                        y += n;
                    }
                    return p.end();
                }
                f.WriteSource(&src, std::ptr::null())?;
                f.Commit()?;
                e.Commit()
            })?;
            Ok((b, w, h))
        }
    }
    /// Greys, one byte a point.
    pub fn grey(&self, w: u32, h: u32, data: &[u8]) -> Result<Vec<u8>> {
        self.held(|s| unsafe {
            let (e, f) = self.sheet(s, w, h, None, GUID_WICPixelFormat8bppGray)?;
            f.WritePixels(h, w, data)?;
            f.Commit()?;
            e.Commit()
        })
    }
    fn held(&self, go: impl FnOnce(&windows::Win32::System::Com::IStream) -> Result<()>) -> Result<Vec<u8>> {
        unsafe {
            let s = windows::Win32::UI::Shell::SHCreateMemStream(None).ok_or_else(windows::core::Error::empty)?;
            go(&s)?;
            let mut n = 0;
            s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_END, Some(&mut n))?;
            s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None)?;
            let (mut out, mut got) = (vec![0u8; n as usize], 0);
            s.Read(out.as_mut_ptr().cast(), out.len() as u32, Some(&mut got)).ok()?;
            out.truncate(got as usize);
            Ok(out)
        }
    }
    fn write(&self, s: &windows::Win32::System::Com::IStream, w: u32, h: u32, q: Option<f32>) -> Result<Png> { let (e, f) = self.sheet(s, w, h, q, GUID_WICPixelFormat24bppBGR)?; Ok(Png { e, f, w: w as usize, rows: vec![] }) }
    fn sheet(&self, s: &windows::Win32::System::Com::IStream, w: u32, h: u32, q: Option<f32>, mut kind: windows::core::GUID) -> Result<(IWICBitmapEncoder, IWICBitmapFrameEncode)> {
        unsafe {
            let e = self.0.CreateEncoder(if q.is_some() { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
            e.Initialize(s, WICBitmapEncoderNoCache)?;
            let (mut f, mut more) = (None, None);
            e.CreateNewFrame(&mut f, &mut more)?;
            let f = f.ok_or_else(windows::core::Error::empty)?;
            if let (Some(q), Some(more)) = (q, &more) {
                let mut name = w!("ImageQuality").as_wide().iter().copied().chain([0]).collect::<Vec<u16>>();
                let o = windows::Win32::System::Com::StructuredStorage::PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() };
                let _ = more.Write(1, &o, &windows::Win32::System::Variant::VARIANT::from(q));
            }
            f.Initialize(more.as_ref())?;
            f.SetSize(w, h)?;
            f.SetPixelFormat(&mut kind)?;
            Ok((e, f))
        }
    }
    fn fit(&self, src: &IWICBitmapSource, max: u32) -> Result<Pixels> {
        let (mut w, mut h) = (0, 0);
        unsafe { src.GetSize(&mut w, &mut h)? }
        let k = (max as f32 / w.max(h) as f32).min(1.0);
        let (nw, nh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let mut data = vec![0u8; (nw * nh * 4) as usize];
        self.piece(src, (nw, nh), (0, 0, nw, nh), WICBitmapInterpolationModeFant, &GUID_WICPixelFormat32bppPBGRA, 4, &mut data)?;
        Ok(Pixels { w: nw, h: nh, data })
    }
    /// One rectangle (left, top, width, height) of the picture at size `full`, straight into `out`. The rest of it never exists in memory.
    pub fn part(&self, bytes: &[u8], full: (u32, u32), r: (u32, u32, u32, u32), grey: bool, out: &mut [u8]) -> Result<()> {
        self.piece(&self.open(bytes)?, full, r, WICBitmapInterpolationModeHighQualityCubic, if grey { &GUID_WICPixelFormat8bppGray } else { &GUID_WICPixelFormat32bppPBGRA }, if grey { 1 } else { 4 }, out)
    }
    fn piece(&self, src: &IWICBitmapSource, full: (u32, u32), r: (u32, u32, u32, u32), mode: WICBitmapInterpolationMode, format: &windows::core::GUID, bytes: u32, out: &mut [u8]) -> Result<()> {
        unsafe {
            let c = self.0.CreateFormatConverter()?;
            c.Initialize(src, format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let scaled: IWICBitmapSource = if (w, h) != full {
                let s = self.0.CreateBitmapScaler()?;
                if s.Initialize(&c, full.0, full.1, mode).is_err() { s.Initialize(&c, full.0, full.1, WICBitmapInterpolationModeFant)? }
                s.cast()?
            } else { c.cast()? };
            scaled.CopyPixels(&WICRect { X: r.0 as i32, Y: r.1 as i32, Width: r.2 as i32, Height: r.3 as i32 }, r.2 * bytes, out)
        }
    }
}

/// A picture file being written.
pub struct Png { e: IWICBitmapEncoder, f: IWICBitmapFrameEncode, w: usize, rows: Vec<u8> }
impl Png {
    /// The next rows, four bytes a pixel and `pitch` bytes a row. How see-through they are is left out.
    pub fn rows(&mut self, from: &[u8], pitch: usize) -> Result<()> {
        // Not too many at once, so that only little memory is needed.
        for some in from.chunks(pitch * 64) {
            self.rows.clear();
            for r in some.chunks(pitch) { for p in r[..self.w * 4].chunks_exact(4) { self.rows.extend_from_slice(&p[..3]) } }
            unsafe { self.f.WritePixels((some.len().div_ceil(pitch)) as u32, self.w as u32 * 3, &self.rows)? }
        }
        Ok(())
    }
    pub fn end(self) -> Result<()> { unsafe { self.f.Commit()?; self.e.Commit() } }
}

/// What a window needs for drawing: the card, the letters it uses, and pictures.
pub struct Device { pub gpu: Rc<Gpu>, pub ty: Rc<Type>, pub pics: Pics }
impl Device { pub fn new(need: Need) -> Result<Rc<Self>> { Ok(Rc::new(Self { gpu: Gpu::get()?, ty: Rc::new(Type::new(need)?), pics: Pics::new()? })) } }

/// Premultiplied BGRA in memory.
#[derive(Clone)]
pub struct Pixels { pub w: u32, pub h: u32, pub data: Vec<u8> }

impl Pixels {
    /// A lively colour that represents the picture, for glows and accents.
    pub fn accent(&self) -> Rgba {
        let mut bins = [[0f32; 4]; 24];
        for p in self.data.chunks_exact(4).step_by((self.data.len() / 4 / 4096).max(1)) {
            let (b, g, r) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
            let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
            let (sat, d) = ((hi - lo) / hi.max(0.001), (hi - lo).max(1e-5));
            let hue = if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
            let weight = sat * sat * hi.powf(0.8) + 0.0005;
            let bin = &mut bins[((hue * 4.0) as usize).min(23)];
            for (i, v) in [r, g, b].iter().enumerate() { bin[i] += v * weight }
            bin[3] += weight;
        }
        let best = bins.iter().max_by(|a, b| a[3].total_cmp(&b[3])).unwrap();
        let mut c = [best[0] / best[3], best[1] / best[3], best[2] / best[3]];
        // Keep it readable on black.
        let luma = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        if luma < 0.55 {
            let k = (0.55 - luma) / (1.0 - luma);
            for v in &mut c { *v += (1.0 - *v) * k }
        }
        // And lively: greyish skies still give a colour one can name.
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let sat = (hi - lo) / hi.max(0.001);
        if (0.08..0.5).contains(&sat) { let k = 0.5 / sat; for v in &mut c { *v = hi - (hi - *v) * k } }
        [c[0], c[1], c[2], 1.0]
    }
}

pub fn m(a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> Matrix3x2 { Matrix3x2 { m11: a, m12: b, m21: c, m22: d, m31: x, m32: y } }
pub fn shift(x: f32, y: f32) -> Matrix3x2 { m(1.0, 0.0, 0.0, 1.0, x, y) }
pub fn scale_at(s: f32, x: f32, y: f32) -> Matrix3x2 { m(s, 0.0, 0.0, s, x - x * s, y - y * s) }
pub fn rotate_at(deg: f32, x: f32, y: f32) -> Matrix3x2 {
    let (s, c) = deg.to_radians().sin_cos();
    m(c, s, -s, c, x - c * x + s * y, y - s * x - c * y)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F { D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h } }
fn color(c: Rgba) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] } }
fn v2(p: (f32, f32)) -> Vector2 { Vector2 { x: p.0, y: p.1 } }

#[derive(Clone, Copy, PartialEq)]
pub enum At { Left, Mid, Right }

pub struct Gfx {
    pub dev: Rc<Device>,
    pub dc: ID2D1DeviceContext,
    pub alpha: f32,
    pub xf: Matrix3x2,
    pub rtl: bool,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle1, flat: ID2D1StrokeStyle1, dash: ID2D1StrokeStyle1,
    blur: Option<ID2D1Effect>,
    texts: RefCell<HashMap<(String, u32, u32), (IDWriteTextLayout, f32)>>,
    icons: RefCell<HashMap<&'static str, ID2D1PathGeometry1>>,
    glows: RefCell<HashMap<u32, ID2D1Bitmap1>>,
    pub still: Still,
}
/// What stands still under something that moves, each with its box in whole pixels: left, top, right, bottom. And what lies over all of it. With these the next picture needs only what moves.
#[derive(Default)]
pub struct Still { pub keeps: bool, pub under: Vec<([i32; 4], ID2D1Bitmap1)>, pub over: Option<([i32; 4], ID2D1Bitmap1)>, /// Which of the boxes something lies over.
    pub low: Option<usize>, /// Without what moves under it: that is how what lies over it is drawn alone.
    pub bare: bool }

impl Gfx {
    pub fn new(dev: Rc<Device>, rtl: bool) -> Result<Self> {
        unsafe {
            let dc = dev.gpu.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = dc.CreateSolidColorBrush(&color(WHITE), None)?;
            let line = |cap, dashes: Option<&[f32]>| dev.gpu.factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: cap, endCap: cap, dashCap: cap, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: if dashes.is_some() { D2D1_DASH_STYLE_CUSTOM } else { D2D1_DASH_STYLE_SOLID }, ..Default::default() }, dashes);
            let (round, flat, dash) = (line(D2D1_CAP_STYLE_ROUND, None)?, line(D2D1_CAP_STYLE_FLAT, None)?, line(D2D1_CAP_STYLE_FLAT, Some(&[3.4, 2.8]))?);
            let blur = dc.CreateEffect(&CLSID_D2D1GaussianBlur).ok();
            let mut g = Self { dev, dc, alpha: 1.0, xf: shift(0.0, 0.0), rtl, brush, round, flat, dash, blur, texts: Default::default(), icons: Default::default(), glows: Default::default(), still: Still::default() };
            if g.blur.is_some() && !g.try_blur().unwrap_or(false) { g.blur = None }
            Ok(g)
        }
    }
    /// Nothing moves any more: what is kept only so that the next picture comes a little sooner goes back to Windows. The next one makes it again.
    pub fn rest(&self) {
        let say = |what: &str| { let m = crate::services::memory(); crate::app::log(&format!("weigh {what}: {:.1} MB in sight, {:.1} MB in all", m.0 as f32 / 1048576.0, m.1 as f32 / 1048576.0)) };
        say("before");
        self.texts.borrow_mut().clear();
        say("texts");
        self.icons.borrow_mut().clear();
        say("icons");
        unsafe {
            self.dev.gpu.d2d.ClearResources(0);
            say("clear");
            if let Ok(c) = self.dev.gpu.d3d.GetImmediateContext() { c.Flush() }
            say("flush");
            if let Ok(d) = self.dev.gpu.d3d.cast::<IDXGIDevice3>() { d.Trim() }
            say("trim");
        }
        crate::services::trim();
        say("heap");
    }
    /// Blurs one dot off screen and looks at it, so a driver that cannot do it is found out before anything is shown.
    fn try_blur(&mut self) -> Result<bool> {
        let t = self.target(64, 64)?;
        unsafe {
            self.dc.SetTarget(&t);
            self.dc.BeginDraw();
            self.dc.Clear(None);
            self.piece(1.0, shift(0.0, 0.0), 4.0, |g| g.dot(32.0, 32.0, 14.0, WHITE));
            let r = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            r?;
            let cpu = self.dc.CreateBitmap(D2D_SIZE_U { width: 64, height: 64 }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            cpu.CopyFromBitmap(None, &t, None)?;
            let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let a = |x: usize, y: usize| *map.bits.add(y * map.pitch as usize + x * 4 + 3);
            // Bright in the middle, soft just outside the edge, empty far away.
            let ok = a(32, 32) > 150 && (4..200).contains(&a(32, 14)) && a(2, 2) < 8;
            cpu.Unmap()?;
            Ok(ok)
        }
    }
    pub fn stop_blur(&mut self) { self.blur = None }
    pub fn can_blur(&self) -> bool { self.blur.is_some() }
    pub fn set(&mut self, xf: Matrix3x2) { self.xf = xf; unsafe { self.dc.SetTransform(&xf) } }

    pub fn target(&self, w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET)) }
    }
    pub fn bitmap(&self, p: &Pixels) -> Result<ID2D1Bitmap1> {
        unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.data.as_ptr().cast()), p.w * 4, &props(D2D1_BITMAP_OPTIONS_NONE)) }
    }
    fn ink(&self, c: Rgba) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(fade(c, self.alpha.clamp(0.0, 1.0)))) }
        &self.brush
    }

    pub fn geometry(&self, segs: &[Seg]) -> Result<ID2D1PathGeometry1> {
        unsafe {
            let g = self.dev.gpu.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut open = false;
            let mut last = (0.0, 0.0);
            let begin = |p: shape::P, open: &mut bool| if !*open { s.BeginFigure(v2(p), D2D1_FIGURE_BEGIN_FILLED); *open = true };
            for seg in segs {
                if !matches!(seg, Seg::M(_) | Seg::Z) { begin(last, &mut open) }
                match *seg {
                    Seg::M(p) => { if open { s.EndFigure(D2D1_FIGURE_END_OPEN); open = false } last = p }
                    Seg::L(p) => { s.AddLine(v2(p)); last = p }
                    Seg::Q(a, p) => { s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v2(a), point2: v2(p) }); last = p }
                    Seg::C(a, b, p) => { s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(a), point2: v2(b), point3: v2(p) }); last = p }
                    // Arcs become curves in our own code, so every machine draws exactly the same outline.
                    Seg::A(..) => for c in shape::arc(last, *seg) {
                        if let Seg::C(a, b, p) = c { s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(a), point2: v2(b), point3: v2(p) }); last = p }
                    },
                    Seg::Z => if open { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false },
                }
            }
            if open { s.EndFigure(D2D1_FIGURE_END_OPEN) }
            s.Close()?;
            Ok(g)
        }
    }
    pub fn fill(&self, segs: &[Seg], c: Rgba) { if let Ok(g) = self.geometry(segs) { unsafe { self.dc.FillGeometry(&g, self.ink(c), None) } } }
    pub fn stroke(&self, segs: &[Seg], c: Rgba, w: f32) { if let Ok(g) = self.geometry(segs) { unsafe { self.dc.DrawGeometry(&g, self.ink(c), w, &self.round) } } }
    /// A broad line that ends straight and only darkens what is under it, like a marker on paper. `light`: under it is something dark, so it brightens instead.
    pub fn marker(&self, segs: &[Seg], c: Rgba, w: f32, light: bool) {
        let Ok(g) = self.geometry(segs) else { return };
        unsafe {
            if light { return self.dc.DrawGeometry(&g, self.ink(fade(c, 0.38)), w, &self.flat) }
            self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_MIN);
            self.dc.DrawGeometry(&g, self.ink(fade(c, 0.55)), w, &self.flat);
            self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
    }
    /// A dashed frame, seen on any ground.
    pub fn dashes(&self, x: f32, y: f32, w: f32, h: f32, line: f32) {
        let r = rect(x, y, w, h);
        unsafe { self.dc.DrawRectangle(&r, self.ink([0.0, 0.0, 0.0, 0.5]), line, None); self.dc.DrawRectangle(&r, self.ink(WHITE), line, &self.dash) }
    }
    /// A tiny picture as large squares, with round corners.
    pub fn mosaic(&self, b: &ID2D1Bitmap1, x: f32, y: f32, w: f32, h: f32, r: f32) {
        unsafe {
            let sz = b.GetSize();
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            let t = D2D1_BRUSH_PROPERTIES { opacity: self.alpha, transform: m(w / sz.width, 0.0, 0.0, h / sz.height, x, y) };
            if let (Ok(br), Ok(g)) = (self.dc.CreateBitmapBrush(b, Some(&p), Some(&t)), self.geometry(&shape::tile(x, y, w, h, r))) { self.dc.FillGeometry(&g, &br, None) }
        }
    }
    /// A picture as it is, without making it softer.
    pub fn plain(&self, b: &ID2D1Bitmap1, x: f32, y: f32, w: f32, h: f32) { unsafe { self.dc.DrawBitmap(b, Some(&rect(x, y, w, h)), self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None) } }
    pub fn bar(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 { return }
        let r = r.min(w / 2.0).min(h / 2.0);
        unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c)) }
    }
    /// A frame of short dashes.
    pub fn dashed(&self, x: f32, y: f32, w: f32, h: f32, r: f32, line: f32, c: Rgba) { unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c), line, &self.dash) } }
    /// A block with hard edges, for what a camera reads.
    pub fn block_of(&self, x: f32, y: f32, w: f32, h: f32, c: Rgba) { unsafe { self.dc.FillRectangle(&rect(x, y, w, h), self.ink(c)) } }
    /// So many points of the screen are one of ours, while nothing moves.
    pub fn scale(&self) -> f32 { let (mut x, mut y) = (96.0, 96.0); unsafe { self.dc.GetDpi(&mut x, &mut y) } x / 96.0 * self.xf.m11.abs().max(0.01) }
    pub fn frame(&self, x: f32, y: f32, w: f32, h: f32, r: f32, line: f32, c: Rgba) {
        unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c), line, None) }
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgba) { unsafe { self.dc.DrawLine(v2(a), v2(b), self.ink(c), w, &self.round) } }
    /// A shape whose colour runs from one to another between two points.
    pub fn shade(&self, segs: &[Seg], from: (f32, f32), to: (f32, f32), a: Rgba, b: Rgba) { if let (Some(br), Ok(g)) = (self.runs(from, to, a, b), self.geometry(segs)) { unsafe { self.dc.FillGeometry(&g, &br, None) } } }
    fn runs(&self, from: (f32, f32), to: (f32, f32), a: Rgba, b: Rgba) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let all: &ID2D1RenderTarget = &self.dc;
            let stops = all.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0.0, color: color(a) }, D2D1_GRADIENT_STOP { position: 1.0, color: color(b) }], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(from), endPoint: v2(to) }, Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha.clamp(0.0, 1.0), transform: Matrix3x2::identity() }), &stops).ok()
        }
    }
    /// Words, each at its place, that fade away towards the top and the end of the box they are seen in: left, top, right, end.
    pub fn fading(&self, all: &[(&IDWriteTextLayout, f32, f32)], (l, t, r, e): (f32, f32, f32, f32), (a, b): (f32, f32), c: Rgba) {
        unsafe {
            let on: &ID2D1RenderTarget = &self.dc;
            let h = e - t;
            let stop = |position, k| D2D1_GRADIENT_STOP { position, color: color(fade(c, k)) };
            let Ok(stops) = on.CreateGradientStopCollection(&[stop(0.0, 0.0), stop(a / h, 1.0), stop(1.0 - b / h, 1.0), stop(1.0, 0.0)], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let Ok(br) = self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2((0.0, t)), endPoint: v2((0.0, e)) }, Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha.clamp(0.0, 1.0), transform: Matrix3x2::identity() }), &stops) else { return };
            self.push(l, t, r - l, h);
            // Between two pixels too: they move by less than one at a time.
            for (w, x, y) in all { self.dc.DrawTextLayout(v2((*x, *y)), *w, &br, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP) }
            self.pop();
        }
    }
    /// A tile whose colour runs from one to another, down and a little to the left.
    pub fn slope(&self, x: f32, y: f32, w: f32, h: f32, r: f32, a: Rgba, b: Rgba) {
        let (sin, cos) = (20f32.to_radians().sin(), 20f32.to_radians().cos());
        let (l, cx, cy) = ((w * sin + h * cos) / 2.0, x + w / 2.0, y + h / 2.0);
        let Some(br) = self.runs((cx + sin * l, cy - cos * l), (cx - sin * l, cy + cos * l), a, b) else { return };
        unsafe {
            if r <= 0.0 { self.dc.FillRectangle(&rect(x, y, w, h), &br) } else if let Ok(g) = self.geometry(&shape::tile(x, y, w, h, r)) { self.dc.FillGeometry(&g, &br, None) }
        }
    }
    pub fn tile(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) { self.fill(&shape::tile(x, y, w, h, r), c) }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: Rgba) { unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: v2((x, y)), radiusX: r, radiusY: r }, self.ink(c)) } }
    /// Progress ring inside a square of side `s`, clockwise from the top.
    pub fn ring(&self, x: f32, y: f32, s: f32, frac: f32, wd: f32, c: Rgba, back: Rgba) {
        let (r, cx, cy) = (s / 2.0 - wd / 2.0 - 0.5, x + s / 2.0, y + s / 2.0);
        unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: v2((cx, cy)), radiusX: r, radiusY: r }, self.ink(back), wd, None) }
        let f = frac.clamp(0.0, 1.0);
        if f > 0.998 {
            unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: v2((cx, cy)), radiusX: r, radiusY: r }, self.ink(c), wd, None) }
        } else if f > 0.002 {
            let a = f * std::f32::consts::TAU;
            self.stroke(&[Seg::M((cx, cy - r)), Seg::A((r, r), 0.0, f > 0.5, true, (cx + a.sin() * r, cy - a.cos() * r))], c, wd);
        }
    }
    pub fn icon(&mut self, name: &'static str, x: f32, y: f32, s: f32, c: Rgba, filled: bool) {
        let g = {
            let mut m = self.icons.borrow_mut();
            match m.get(name) {
                Some(g) => g.clone(),
                None => {
                    let Some(d) = ICONS.iter().find(|i| i.0 == name) else { return };
                    let Ok(g) = self.geometry(&shape::svg(d.1)) else { return };
                    m.insert(name, g.clone());
                    g
                }
            }
        };
        let keep = self.xf;
        let k = s / 24.0;
        self.set(m(k, 0.0, 0.0, k, x, y) * keep);
        unsafe {
            if filled { self.dc.FillGeometry(&g, self.ink(c), None) }
            self.dc.DrawGeometry(&g, self.ink(c), 2.0, &self.round);
        }
        self.set(keep);
    }

    fn layout(&self, s: &str, size: f32, weight: u32, max: f32) -> Option<(IDWriteTextLayout, f32)> {
        let key = (s.to_string(), (size * 10.0) as u32 * 10000 + weight, max as u32);
        if let Some(l) = self.texts.borrow().get(&key) { return Some(l.clone()) }
        let l = self.dev.ty.line(s, size, weight, max)?;
        let mut c = self.texts.borrow_mut();
        if c.len() > 160 { c.clear() }
        c.insert(key, l.clone());
        Some(l)
    }
    /// Words over a few lines from the reading start of a box, `n` at most. What does not fit ends in dots.
    pub fn block(&self, s: &str, x: f32, y: f32, w: f32, n: usize, size: f32, weight: u32, c: Rgba) { if let Some(l) = self.lines(s, w, n, size, weight) { unsafe { self.dc.DrawTextLayout(v2((x, y)), &l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } } }
    /// How many lines they take.
    pub fn rows(&self, s: &str, w: f32, n: usize, size: f32, weight: u32) -> usize { let mut all = 0; if let Some(l) = self.lines(s, w, n, size, weight) { unsafe { let _ = l.GetLineMetrics(Some(&mut [DWRITE_LINE_METRICS::default(); 8]), &mut all); } } all as usize }
    fn lines(&self, s: &str, w: f32, n: usize, size: f32, weight: u32) -> Option<IDWriteTextLayout> {
        // Its place among the other texts: no line is ever this wide.
        let key = (s.to_string(), (size * 10.0) as u32 * 10000 + weight, 100_000 + w as u32 * 20 + n as u32 * 2 + self.rtl as u32);
        let known = self.texts.borrow().get(&key).map(|l| l.0.clone());
        known.or_else(|| unsafe {
            let f = self.dev.ty.dwrite.CreateTextFormat(w!("Google Sans"), &self.dev.ty.fonts, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("he-IL")).ok()?;
            let rtl = leans(s);
            f.SetWordWrapping(if n == 1 { DWRITE_WORD_WRAPPING_CHARACTER } else { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK }).ok()?;
            f.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            f.SetTextAlignment(if rtl == self.rtl { DWRITE_TEXT_ALIGNMENT_LEADING } else { DWRITE_TEXT_ALIGNMENT_TRAILING }).ok()?;
            let mut t: Vec<u16> = s.encode_utf16().collect();
            loop {
                let l = self.dev.ty.dwrite.CreateTextLayout(&t, &f, w, 1000.0).ok()?;
                let mut lines = [DWRITE_LINE_METRICS::default(); 40];
                let mut all = 0;
                let _ = l.GetLineMetrics(Some(&mut lines), &mut all);
                if all as usize <= n { self.texts.borrow_mut().insert(key.clone(), (l.clone(), w)); return Some(l) }
                let end = lines[..n].iter().map(|l| l.length as usize).sum::<usize>().min(t.len());
                // Room for the dots, and never half a letter.
                let mut end = end.min(t.len() - 1).saturating_sub(2);
                while end > 0 && (t[end - 1] == 32 || (0xd800..0xdc00).contains(&t[end - 1])) { end -= 1 }
                t.truncate(end);
                t.push(0x2026);
                if end == 0 { return None }
            }
        })
    }
    /// Breaks words into two lines where they fit. The second keeps the direction of the whole.
    pub fn split(&self, s: &str, size: f32, weight: u32, max: f32) -> (String, String) {
        if self.width(s, size, weight) <= max { return (s.into(), String::new()) }
        let mut at = 0;
        for (i, _) in s.char_indices().filter(|c| c.1 == ' ') { if self.width(&s[..i], size, weight) > max { break } at = i }
        if at == 0 { return (s.into(), String::new()) }
        (s[..at].into(), format!("{}{}", if leans(s) { '\u{200f}' } else { '\u{200e}' }, s[at..].trim_start()))
    }
    /// One line of text, vertically centred on `cy`. Returns its width.
    pub fn text(&self, s: &str, x: f32, cy: f32, size: f32, weight: u32, c: Rgba, at: At, max: f32) -> f32 {
        let Some((l, wd)) = self.layout(s, size, weight, max) else { return 0.0 };
        let x = match at { At::Left => x, At::Mid => x - wd / 2.0, At::Right => x - wd };
        unsafe { self.dc.DrawTextLayout(v2((x, cy - l.GetMaxHeight() / 2.0)), &l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_CLIP) }
        wd
    }
    /// How far from the left of the words the place before the letter `at` is, counted as Windows does.
    pub fn caret(&self, s: &str, size: f32, weight: u32, at: u32) -> f32 {
        let Some((l, all)) = self.layout(s, size, weight, 4000.0) else { return 0.0 };
        let (rtl, long) = (leans(s), s.encode_utf16().count() as u32);
        if at == 0 || at >= long { return if rtl == (at == 0) { all } else { 0.0 } }
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        if unsafe { l.HitTestTextPosition(at, false, &mut x, &mut y, &mut m) }.is_ok() { return x }
        let part = self.width(&String::from_utf16_lossy(&s.encode_utf16().take(at as usize).collect::<Vec<_>>()), size, weight);
        if rtl { all - part } else { part }
    }
    pub fn width(&self, s: &str, size: f32, weight: u32) -> f32 { self.layout(s, size, weight, 4000.0).map_or(0.0, |l| l.1) }

    pub fn types(&self) -> &Type { &self.dev.ty }
    pub fn face(&self, id: &str, track: f32, s: &str, px: f32) -> Option<(IDWriteTextLayout, [f32; 4])> { self.dev.ty.face(id, track, s, px) }
    pub fn face_at(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: Rgba) { unsafe { self.dc.DrawTextLayout(v2((x, y)), l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } }
    pub fn image(&self, b: &ID2D1Bitmap1, x: f32, y: f32, w: f32, h: f32) { unsafe { self.dc.DrawBitmap(b, Some(&rect(x, y, w, h)), self.alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) } }
    /// A picture cropped to fill a tile with continuous corners.
    pub fn picture(&self, b: &ID2D1Bitmap1, x: f32, y: f32, s: f32, r: f32) { self.photo(b, x, y, s, s, r) }
    pub fn photo(&self, b: &ID2D1Bitmap1, x: f32, y: f32, w: f32, h: f32, r: f32) {
        unsafe {
            let sz = b.GetSize();
            let k = (w / sz.width).max(h / sz.height);
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            let t = D2D1_BRUSH_PROPERTIES { opacity: self.alpha, transform: m(k, 0.0, 0.0, k, x + (w - sz.width * k) / 2.0, y + (h - sz.height * k) / 2.0) };
            if let (Ok(br), Ok(g)) = (self.dc.CreateBitmapBrush(b, Some(&p), Some(&t)), self.geometry(&shape::tile(x, y, w, h, r))) { self.dc.FillGeometry(&g, &br, None) }
        }
    }
    /// Fills an outline with a same-sized picture of its inside.
    pub fn stencil(&self, path: &ID2D1PathGeometry1, inner: &ID2D1Bitmap1, k: f32) {
        unsafe {
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            if let Ok(b) = self.dc.CreateBitmapBrush(inner, Some(&p), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m(k, 0.0, 0.0, k, 0.0, 0.0) })) { self.dc.FillGeometry(path, &b, None) }
        }
    }
    pub fn clip(&mut self, x: f32, y: f32, w: f32, h: f32, f: impl FnOnce(&mut Self)) { self.push(x, y, w, h); f(self); self.pop() }
    /// From here on only what lies in this box is drawn, until `pop`.
    pub fn push(&self, x: f32, y: f32, w: f32, h: f32) { unsafe { self.dc.PushAxisAlignedClip(&rect(x, y, w, h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) } }
    pub fn pop(&self) { unsafe { self.dc.PopAxisAlignedClip() } }
    /// The same in whole pixels of what is drawn on: left, top, right, bottom. Boxes that touch leave no line between them.
    pub fn whole(&self, [l, t, r, b]: [i32; 4]) {
        unsafe {
            self.dc.SetTransform(&shift(0.0, 0.0));
            self.dc.PushAxisAlignedClip(&rect(l as f32, t as f32, (r - l) as f32, (b - t) as f32), D2D1_ANTIALIAS_MODE_ALIASED);
            self.dc.SetTransform(&self.xf);
        }
    }
    /// Lays what was kept as lying over it back on, pixel for pixel.
    pub fn lay(&self) {
        let Some(([l, t, r, b], over)) = &self.still.over else { return };
        unsafe { self.dc.SetTransform(&shift(0.0, 0.0)); self.dc.DrawBitmap(over, Some(&rect(*l as f32, *t as f32, (r - l) as f32, (b - t) as f32)), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None); self.dc.SetTransform(&self.xf); }
    }
    /// The same, where what comes later lies over what moves.
    pub fn beneath_all(&mut self, x: f32, y: f32, w: f32, h: f32) { if self.still.keeps { let n = self.still.under.len(); self.beneath(x, y, w, h); self.still.low = Some(n).filter(|n| self.still.under.len() > *n) } }
    /// Keeps what is drawn so far in this box: what comes now moves.
    pub fn beneath(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if !self.still.keeps { return }
        let go = || -> Result<([i32; 4], ID2D1Bitmap1)> {
            unsafe {
                let on = self.dc.GetTarget()?.cast::<ID2D1Bitmap1>()?;
                let (all, t) = (on.GetPixelSize(), &self.xf);
                let at = |v: f32, k: f32, o: f32, most: u32| ((v * k + o) as i32).clamp(0, most as i32);
                let b = [at(x, t.m11, t.m31 - 1.0, all.width), at(y, t.m22, t.m32 - 1.0, all.height), at(x + w, t.m11, t.m31 + 2.0, all.width), at(y + h, t.m22, t.m32 + 2.0, all.height)];
                if b[2] <= b[0] || b[3] <= b[1] { return Err(windows::Win32::Foundation::E_FAIL.into()) }
                // Nothing can be taken from a picture while one draws on it.
                self.dc.EndDraw(None, None)?;
                let kept = self.dc.CreateBitmap(D2D_SIZE_U { width: (b[2] - b[0]) as u32, height: (b[3] - b[1]) as u32 }, None, 0, &props(D2D1_BITMAP_OPTIONS_NONE)).and_then(|k| copy(&k, (0, 0), &on, b).map(|_| k));
                self.dc.BeginDraw();
                Ok((b, kept?))
            }
        };
        match go() { Ok(k) => self.still.under.push(k), Err(_) => { self.still.keeps = false; self.still.under.clear() } }
    }
    /// Draws something small aside, as large as said, and hands over the picture.
    pub fn aside(&mut self, w: u32, h: u32, f: impl FnOnce(&mut Self)) -> Result<Pixels> {
        let (out, keep, a) = (self.target(w, h)?, self.xf, self.alpha);
        unsafe {
            self.dc.SetTarget(&out);
            self.dc.BeginDraw();
            self.set(shift(0.0, 0.0));
            self.alpha = 1.0;
            self.dc.Clear(None);
            f(self);
            let done = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            self.alpha = a;
            self.set(keep);
            done?;
            let cpu = self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            cpu.CopyFromBitmap(None, &out, None)?;
            let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut data = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h { data.extend_from_slice(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), (w * 4) as usize)) }
            cpu.Unmap()?;
            Ok(Pixels { w, h, data })
        }
    }
    /// Only what lies inside of a shape is drawn, all of it as see-through as `alpha` says. Costs more than `clip`, so only while something moves.
    pub fn within(&mut self, segs: &[Seg], alpha: f32, f: impl FnOnce(&mut Self)) {
        let Ok(g) = self.geometry(segs) else { return };
        let all = D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 };
        let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: all, geometricMask: std::mem::ManuallyDrop::new(g.cast().ok()), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: alpha, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        unsafe {
            self.dc.PushLayer(&p, None);
            f(self);
            self.dc.PopLayer();
            std::mem::ManuallyDrop::drop(&mut p.geometricMask);
        }
    }
    /// Soft round light, stretched from one small picture per colour.
    pub fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgba) {
        const N: u32 = 128;
        let key = [c[0], c[1], c[2]].iter().fold(0u32, |k, v| k << 8 | (v * 255.0).round() as u32);
        let mut m = self.glows.borrow_mut();
        if !m.contains_key(&key) {
            let mut data = Vec::with_capacity((N * N * 4) as usize);
            for i in 0..N * N {
                let (u, v) = (((i % N) as f32 + 0.5) / N as f32 * 2.0 - 1.0, ((i / N) as f32 + 0.5) / N as f32 * 2.0 - 1.0);
                let d = (u * u + v * v).sqrt().min(1.0);
                let a = (0.5 + 0.5 * (d * std::f32::consts::PI).cos()).powf(1.15);
                for v in [c[2], c[1], c[0], 1.0] { data.push((v * a * 255.0 + 0.5) as u8) }
            }
            if m.len() > 10 { m.clear() }
            let Ok(b) = self.bitmap(&Pixels { w: N, h: N, data }) else { return };
            m.insert(key, b);
        }
        unsafe { self.dc.DrawBitmap(&m[&key], Some(&rect(x - rx, y - ry, rx * 2.0, ry * 2.0)), c[3] * self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None) }
    }
    /// A picture that is made once and kept as long as this drawing is there. `key`: above all colours, so that it is nobody else's.
    pub fn kept(&self, key: u32, make: impl FnOnce() -> Result<Pixels>) -> Option<ID2D1Bitmap1> {
        let mut m = self.glows.borrow_mut();
        if !m.contains_key(&key) { m.insert(key, self.bitmap(&make().ok()?).ok()?); }
        m.get(&key).cloned()
    }
    /// Draws `f` moved, faded and blurred, as one entering or leaving piece.
    pub fn piece(&mut self, alpha: f32, xf: Matrix3x2, blur: f32, f: impl FnOnce(&mut Self)) {
        if alpha <= 0.004 { return }
        let (keep, a0) = (self.xf, self.alpha);
        self.alpha = a0 * alpha.min(1.0);
        self.set(xf * keep);
        let list = if blur > 0.35 && self.blur.is_some() { unsafe { self.dc.CreateCommandList().ok() } } else { None };
        match (list, self.blur.clone()) {
            (Some(list), Some(fx)) => unsafe {
                let old = self.dc.GetTarget().ok();
                self.dc.SetTarget(&list);
                f(self);
                self.dc.SetTarget(old.as_ref());
                if list.Close().is_ok() {
                    fx.SetInput(0, &list, true);
                    let dev = blur * (keep.m11 * keep.m11 + keep.m12 * keep.m12).sqrt();
                    let _ = fx.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &dev.to_ne_bytes());
                    self.dc.SetTransform(&shift(0.0, 0.0));
                    if let Ok(o) = fx.GetOutput() { self.dc.DrawImage(&o, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER) }
                    fx.SetInput(0, None, true);
                }
            },
            _ => f(self),
        }
        self.alpha = a0;
        self.set(keep);
    }
}

/// Pixel for pixel from one picture into another: what is in the box, to this place.
pub fn copy(to: &ID2D1Bitmap1, at: (i32, i32), from: &ID2D1Bitmap1, [l, t, r, b]: [i32; 4]) -> Result<()> { unsafe { to.CopyFromBitmap(Some(&D2D_POINT_2U { x: at.0 as u32, y: at.1 as u32 }), from, Some(&D2D_RECT_U { left: l as u32, top: t as u32, right: r as u32, bottom: b as u32 })) } }
pub fn props(o: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() }
}
