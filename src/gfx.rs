//! Drawing: a thin, immediate layer over Direct2D and DirectWrite. All colour alpha goes through `alpha`, so fading needs no layers.
use std::cell::RefCell;
use std::collections::HashMap;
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
pub fn fade(c: Rgba, a: f32) -> Rgba { [c[0], c[1], c[2], c[3] * a] }

/// The GPU device and factories. Lives as long as the app, or until the driver restarts.
pub struct Device {
    pub d3d: ID3D11Device,
    pub d2d: ID2D1Device,
    pub factory: ID2D1Factory1,
    pub dwrite: IDWriteFactory5,
    pub wic: IWICImagingFactory,
    pub fonts: IDWriteFontCollection1,
    pub gpu: String,
    _loader: IDWriteInMemoryFontFileLoader,
}

macro_rules! faces { ($($n:literal)*) => { &[$(include_bytes!(concat!("../assets/faces/", $n, ".ttf"))),*] } }
/// The desktop's own faces: digits for the clock, full Hebrew and Latin for text.
const FACES: &[&[u8]] = faces!("classic" "round" "tall" "poster" "heavy" "soft" "book" "fine" "thin" "wide" "tech" "dots" "neon" "lines" "deco" "block" "hand" "rubik" "heebo" "frank" "suez" "secular" "karantina" "amatic" "varela" "bella" "playpen" "fredoka");
const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/ui400.ttf"), include_bytes!("../assets/ui500.ttf"), include_bytes!("../assets/ui600.ttf"), include_bytes!("../assets/ui700.ttf"),
];

impl Device {
    pub fn new() -> Result<Self> {
        unsafe {
            let (mut d3d, mut gpu) = (None, String::from("software"));
            let make = |a: Option<&IDXGIAdapter>, kind, out: &mut Option<ID3D11Device>| D3D11CreateDevice(a, kind, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(out), None, None);
            // The integrated GPU first, so a gaming card can stay asleep.
            let low: Result<IDXGIAdapter1> = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)).and_then(|f| f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER));
            if let Ok(a) = &low {
                let _ = make(Some(&a.cast()?), D3D_DRIVER_TYPE_UNKNOWN, &mut d3d);
            }
            if d3d.is_none() && make(None, D3D_DRIVER_TYPE_HARDWARE, &mut d3d).is_err() {
                make(None, D3D_DRIVER_TYPE_WARP, &mut d3d)?;
            }
            let d3d = d3d.ok_or_else(windows::core::Error::empty)?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            if let Ok(d) = dxgi.GetAdapter().and_then(|a| a.GetDesc()) {
                gpu = String::from_utf16_lossy(&d.Description).split('\0').next().unwrap_or("").to_string();
            }
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = dwrite.CreateInMemoryFontFileLoader()?;
            dwrite.RegisterFontFileLoader(&loader)?;
            let set = dwrite.CreateFontSetBuilder()?;
            for f in FONTS.iter().chain(FACES) {
                let file = loader.CreateInMemoryFontFileReference(&dwrite, f.as_ptr().cast(), f.len() as u32, None)?;
                set.AddFontFile(&file)?;
            }
            let fonts = dwrite.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self { d3d, d2d, factory, dwrite, wic, fonts, gpu, _loader: loader })
        }
    }
    pub fn alive(&self) -> bool { unsafe { self.d3d.GetDeviceRemovedReason().is_ok() } }

    /// Decodes picture bytes to premultiplied BGRA, no side larger than `max`.
    pub fn decode(&self, bytes: &[u8], max: u32) -> Result<Pixels> {
        unsafe {
            let s = self.wic.CreateStream()?;
            s.InitializeFromMemory(bytes)?;
            let dec = self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            self.pixels(&dec.GetFrame(0)?.cast()?, max)
        }
    }
    pub fn decode_file(&self, path: &str, max: u32) -> Result<Pixels> {
        unsafe {
            let dec = self.wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            self.pixels(&dec.GetFrame(0)?.cast()?, max)
        }
    }
    unsafe fn pixels(&self, src: &IWICBitmapSource, max: u32) -> Result<Pixels> {
        unsafe {
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let k = (max as f32 / w.max(h) as f32).min(1.0);
            let (nw, nh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            let scaled: IWICBitmapSource = if k < 1.0 {
                let s = self.wic.CreateBitmapScaler()?;
                s.Initialize(src, nw, nh, WICBitmapInterpolationModeFant)?;
                s.cast()?
            } else { src.clone() };
            let c = self.wic.CreateFormatConverter()?;
            c.Initialize(&scaled, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            let mut data = vec![0u8; (nw * nh * 4) as usize];
            c.CopyPixels(std::ptr::null(), nw * 4, &mut data)?;
            Ok(Pixels { w: nw, h: nh, data })
        }
    }
}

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
    pub dev: std::rc::Rc<Device>,
    pub dc: ID2D1DeviceContext,
    pub alpha: f32,
    pub xf: Matrix3x2,
    pub rtl: bool,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle1,
    blur: Option<ID2D1Effect>,
    texts: RefCell<HashMap<(String, u32, u32), (IDWriteTextLayout, f32)>>,
    icons: RefCell<HashMap<&'static str, ID2D1PathGeometry1>>,
    glows: RefCell<HashMap<u32, ID2D1Bitmap1>>,
}

impl Gfx {
    pub fn new(dev: std::rc::Rc<Device>, rtl: bool) -> Result<Self> {
        unsafe {
            let dc = dev.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = dc.CreateSolidColorBrush(&color(WHITE), None)?;
            let round = dev.factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            let blur = dc.CreateEffect(&CLSID_D2D1GaussianBlur).ok();
            let mut g = Self { dev, dc, alpha: 1.0, xf: shift(0.0, 0.0), rtl, brush, round, blur, texts: Default::default(), icons: Default::default(), glows: Default::default() };
            if g.blur.is_some() && !g.try_blur().unwrap_or(false) { g.blur = None }
            Ok(g)
        }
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
            let g = self.dev.factory.CreatePathGeometry()?;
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
    pub fn bar(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 { return }
        let r = r.min(w / 2.0).min(h / 2.0);
        unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c)) }
    }
    pub fn frame(&self, x: f32, y: f32, w: f32, h: f32, r: f32, line: f32, c: Rgba) {
        unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c), line, None) }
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
        unsafe {
            let f = self.dev.dwrite.CreateTextFormat(w!("Google Sans"), &self.dev.fonts, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("he-IL")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            let rtl = s.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..='\u{6ff}').contains(&c));
            f.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            let sign = self.dev.dwrite.CreateEllipsisTrimmingSign(&f).ok();
            let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, sign.as_ref());
            let t: Vec<u16> = s.encode_utf16().collect();
            let probe = self.dev.dwrite.CreateTextLayout(&t, &f, 4000.0, 0.0).ok()?;
            // Equal-width digits, so clocks and timers do not jitter.
            let digits = s.chars().any(|c| c.is_ascii_digit());
            let even = |l: &IDWriteTextLayout| if digits && let Ok(ty) = self.dev.dwrite.CreateTypography() {
                let _ = ty.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 });
                let _ = l.SetTypography(&ty, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 });
            };
            even(&probe);
            let mut tm = DWRITE_TEXT_METRICS::default();
            probe.GetMetrics(&mut tm).ok()?;
            let wd = (tm.widthIncludingTrailingWhitespace + 0.6).min(max);
            let l = self.dev.dwrite.CreateTextLayout(&t, &f, wd, tm.height).ok()?;
            even(&l);
            let mut c = self.texts.borrow_mut();
            if c.len() > 160 { c.clear() }
            c.insert(key, (l.clone(), wd));
            Some((l, wd))
        }
    }
    /// One line of text, vertically centred on `cy`. Returns its width.
    pub fn text(&self, s: &str, x: f32, cy: f32, size: f32, weight: u32, c: Rgba, at: At, max: f32) -> f32 {
        let Some((l, wd)) = self.layout(s, size, weight, max) else { return 0.0 };
        let x = match at { At::Left => x, At::Mid => x - wd / 2.0, At::Right => x - wd };
        unsafe { self.dc.DrawTextLayout(v2((x, cy - l.GetMaxHeight() / 2.0)), &l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_CLIP) }
        wd
    }
    pub fn width(&self, s: &str, size: f32, weight: u32) -> f32 { self.layout(s, size, weight, 4000.0).map_or(0.0, |l| l.1) }

    /// Big desktop text. Returns the layout and its ink: left, top, width and height of what the eye really sees.
    pub fn face(&self, id: &str, track: f32, s: &str, px: f32) -> Option<(IDWriteTextLayout, [f32; 4])> {
        unsafe {
            let fam = if id == "gs" { "Google Sans".to_string() } else { format!("tz{id}") };
            let rtl = s.chars().any(|c| ('\u{590}'..='\u{6ff}').contains(&c));
            let f = self.dev.dwrite.CreateTextFormat(&HSTRING::from(fam), &self.dev.fonts, DWRITE_FONT_WEIGHT(if id == "gs" { 600 } else { 400 }), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("he-IL")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            f.SetReadingDirection(if rtl { DWRITE_READING_DIRECTION_RIGHT_TO_LEFT } else { DWRITE_READING_DIRECTION_LEFT_TO_RIGHT }).ok()?;
            let t: Vec<u16> = s.encode_utf16().collect();
            let size = px * (t.len() as f32 + 2.0) * 1.6;
            let l = self.dev.dwrite.CreateTextLayout(&t, &f, size, px * 3.0).ok()?;
            if track != 0.0 && let Ok(l1) = l.cast::<IDWriteTextLayout1>() { let _ = l1.SetCharacterSpacing(0.0, track * px, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: t.len() as u32 }); }
            let o = l.GetOverhangMetrics().ok()?;
            Some((l, [-o.left, -o.top, size + o.right + o.left, px * 3.0 + o.bottom + o.top]))
        }
    }
    pub fn face_at(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: Rgba) { unsafe { self.dc.DrawTextLayout(v2((x, y)), l, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } }
    pub fn image(&self, b: &ID2D1Bitmap1, x: f32, y: f32, w: f32, h: f32) { unsafe { self.dc.DrawBitmap(b, Some(&rect(x, y, w, h)), self.alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) } }
    /// A picture cropped to fill a tile with continuous corners.
    pub fn picture(&self, b: &ID2D1Bitmap1, x: f32, y: f32, s: f32, r: f32) {
        unsafe {
            let sz = b.GetSize();
            let k = (s / sz.width).max(s / sz.height);
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            let t = D2D1_BRUSH_PROPERTIES { opacity: self.alpha, transform: m(k, 0.0, 0.0, k, x + (s - sz.width * k) / 2.0, y + (s - sz.height * k) / 2.0) };
            if let (Ok(br), Ok(g)) = (self.dc.CreateBitmapBrush(b, Some(&p), Some(&t)), self.geometry(&shape::tile(x, y, s, s, r))) { self.dc.FillGeometry(&g, &br, None) }
        }
    }
    /// Fills an outline with a same-sized picture of its inside.
    pub fn stencil(&self, path: &ID2D1PathGeometry1, inner: &ID2D1Bitmap1, k: f32) {
        unsafe {
            let p = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR };
            if let Ok(b) = self.dc.CreateBitmapBrush(inner, Some(&p), Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: m(k, 0.0, 0.0, k, 0.0, 0.0) })) { self.dc.FillGeometry(path, &b, None) }
        }
    }
    pub fn clip(&mut self, x: f32, y: f32, w: f32, h: f32, f: impl FnOnce(&mut Self)) {
        unsafe { self.dc.PushAxisAlignedClip(&rect(x, y, w, h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
        f(self);
        unsafe { self.dc.PopAxisAlignedClip() }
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
            if m.len() > 7 { m.clear() }
            let Ok(b) = self.bitmap(&Pixels { w: N, h: N, data }) else { return };
            m.insert(key, b);
        }
        unsafe { self.dc.DrawBitmap(&m[&key], Some(&rect(x - rx, y - ry, rx * 2.0, ry * 2.0)), c[3] * self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None) }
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

pub fn props(o: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() }
}
