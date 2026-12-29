//! The backgrounds: which there are, how far each may be changed, and how one becomes a picture with room for the clock inside it.
//! Everything is worked out on the processor, once. What stays is a flat picture, so a background costs nothing while the computer rests.
use crate::layout::{Desk, Kind, face};

mod art;

pub type C3 = [f32; 3];

/// A sky, or a set of colours for a painted scene: three colours from above to the horizon, and how the ground takes the light.
pub struct Sky { pub id: &'static str, pub he: &'static str, pub en: &'static str, ink: Option<u32>, pub c: [u32; 3], tint: C3, ex: f32, sat: f32, pub stars: bool, orb: u32, pub moon: bool, glow: f32, pub p: [u32; 4] }
const SKY: Sky = Sky { id: "", he: "", en: "", ink: None, c: [0; 3], tint: [1.0; 3], ex: 1.0, sat: 1.0, stars: false, orb: 0xfff3dc, moon: false, glow: 0.3, p: [0x888888, 0x222222, 0x334455, 0x111111] };
pub const SKIES: &[Sky] = &[
    Sky { id: "own", he: "המקור", en: "Original", c: [0x2c6cc0, 0x6ea8e2, 0xcfe4f4], ..SKY },
    Sky { id: "rose", he: "בוקר ורוד", en: "Rosy morning", c: [0x6b83c8, 0xdea6ba, 0xffdcc8], tint: [1.02, 0.90, 0.92], ex: 0.97, ..SKY },
    Sky { id: "gold", he: "שעת זהב", en: "Golden hour", c: [0x5a6ba6, 0xe6a27c, 0xffd79c], tint: [1.10, 0.89, 0.74], ex: 0.96, ..SKY },
    Sky { id: "dusk", he: "ערב סגול", en: "Purple dusk", ink: Some(0xffe9da), c: [0x1e1b4c, 0x74417f, 0xee8a6c], tint: [0.80, 0.58, 0.72], ex: 0.74, orb: 0xffe6cf, moon: true, ..SKY },
    Sky { id: "night", he: "לילה", en: "Night", ink: Some(0xeaf1ff), c: [0x050a1c, 0x0e1f45, 0x2f4c7c], tint: [0.40, 0.52, 0.84], ex: 0.60, sat: 0.72, stars: true, orb: 0xdfe8ff, moon: true, ..SKY },
    Sky { id: "mist", he: "ערפילי", en: "Misty", c: [0xaeb9c1, 0xced6da, 0xeceff0], tint: [0.93, 0.96, 1.0], ex: 0.95, sat: 0.62, ..SKY },
    Sky { id: "hDawn", he: "זריחה", en: "Sunrise", ink: Some(0xfffaf2), c: [0x5c74b8, 0xe2a7a8, 0xffe0b8], p: [0xc49ab0, 0x1f2742, 0xc49ab0, 0xc49ab0], orb: 0xffe9c2, glow: 0.24, ..SKY },
    Sky { id: "hSage", he: "בוקר ירוק", en: "Green morning", ink: Some(0x1b4a41), c: [0x8fb9b4, 0xcfe0cf, 0xf4f1dc], p: [0x9dbfae, 0x12332f, 0x9dbfae, 0x9dbfae], orb: 0xfffbe6, glow: 0.22, ..SKY },
    Sky { id: "hRust", he: "סתיו", en: "Autumn", ink: Some(0xfff6e6), c: [0xb4532f, 0xeb9a55, 0xffdf9f], p: [0xcf7646, 0x33141a, 0xcf7646, 0xcf7646], orb: 0xffeec0, glow: 0.25, ..SKY },
    Sky { id: "hNight", he: "לילה", en: "Night", ink: Some(0xeef4ff), c: [0x060b1f, 0x122650, 0x3b5e92], p: [0x2f4d7d, 0x050a18, 0x2f4d7d, 0x2f4d7d], orb: 0xe6eeff, glow: 0.30, stars: true, moon: true, ..SKY },
    Sky { id: "hPlum", he: "ערב", en: "Evening", ink: Some(0xfff0e6), c: [0x221a4d, 0x8a4a86, 0xf39a7c], p: [0x8d5585, 0x1a1030, 0x8d5585, 0x8d5585], orb: 0xffe9d2, glow: 0.42, moon: true, ..SKY },
    Sky { id: "wMoon", he: "ירח", en: "Moon", ink: Some(0xf4f8ff), c: [0x040917, 0x0c2147, 0x34578a], p: [0x1c3258, 0x0a1630, 0x061126, 0x1c3258], orb: 0xeef3ff, glow: 0.34, stars: true, moon: true, ..SKY },
    Sky { id: "wSun", he: "שקיעה", en: "Sunset", ink: Some(0xfff3e4), c: [0x3b2a66, 0xd0607a, 0xffb877], p: [0x7a4370, 0x3a2150, 0x241a45, 0x7a4370], orb: 0xffe3a6, glow: 0.34, ..SKY },
    Sky { id: "wPearl", he: "בוקר", en: "Morning", ink: Some(0x33516f), c: [0x7f9fc4, 0xd9c6cf, 0xffeeda], p: [0x8f9db8, 0x5a6d8f, 0x3f5f80, 0x8f9db8], orb: 0xfffaf0, glow: 0.13, ..SKY },
    Sky { id: "wJade", he: "ירקן", en: "Jade", ink: Some(0xeefff6), c: [0x052a33, 0x1c6a6c, 0xa9dcc0], p: [0x2a6d6c, 0x0d3c42, 0x06272e, 0x2a6d6c], orb: 0xf1fff0, glow: 0.36, moon: true, ..SKY },
    Sky { id: "kDeep", he: "ים עמוק", en: "Deep sea", ink: Some(0xffffff), c: [0x0a1230, 0x14285c, 0x4d7bd8], p: [0x3d6fd6, 0x0c1a4a, 0x7fb4ff, 0x18306f], ..SKY },
    Sky { id: "kPeach", he: "אפרסק", en: "Peach", ink: Some(0xfffaf4), c: [0xffe9d6, 0xffcdb0, 0xffffff], p: [0xff9f74, 0xb8405f, 0xffc79c, 0xe2696a], ..SKY },
    Sky { id: "kPlum", he: "שזיף", en: "Plum", ink: Some(0xfff2fb), c: [0x1d1038, 0x3f1d63, 0xc06ad0], p: [0xa24ec4, 0x24104a, 0xea8fc0, 0x5a2590], ..SKY },
    Sky { id: "kSand", he: "חול", en: "Sand", ink: Some(0x5b4632), c: [0xefe6da, 0xdccdb9, 0xffffff], p: [0xcdb598, 0x6d5642, 0xe8d6bd, 0x9b7f63], ..SKY },
    Sky { id: "kMint", he: "מנטה", en: "Mint", ink: Some(0x0f4a46), c: [0xdff3ea, 0xb7e2d2, 0xffffff], p: [0x6fc4a9, 0x0f5a55, 0xa9e4cd, 0x2c8d80], ..SKY },
    Sky { id: "cGold", he: "זהב", en: "Gold", ink: Some(0xfffaf0), c: [0x4a6aa8, 0xd9a58f, 0xffdca0], p: [0xfff0dc, 0x8a6d8f, 0xffcf8c, 0xc79aa0], orb: 0xfff0c8, glow: 0.42, ..SKY },
    Sky { id: "cRose", he: "ורוד", en: "Rose", ink: Some(0xfffafc), c: [0x6f7fc6, 0xe7a9c0, 0xffd9cf], p: [0xffeef0, 0x8c78a8, 0xffc6c0, 0xcf9fbd], orb: 0xfff2e2, glow: 0.34, ..SKY },
    Sky { id: "cDay", he: "יום", en: "Day", ink: Some(0xffffff), c: [0x1f63b8, 0x5fa3de, 0xc7e3f5], p: [0xffffff, 0x7f9cc2, 0xfffaf0, 0xb4cbe4], orb: 0xfffdf4, glow: 0.26, ..SKY },
    Sky { id: "cNight", he: "לילה", en: "Night", ink: Some(0xeef3ff), c: [0x050a1d, 0x122550, 0x3a5a93], p: [0x9db4e0, 0x17244a, 0xcfdcff, 0x2c4478], orb: 0xe9f0ff, glow: 0.34, stars: true, moon: true, ..SKY },
    Sky { id: "aGreen", he: "ירוק", en: "Green", ink: Some(0xf2fff8), c: [0x030a18, 0x08203a, 0x1b4a5e], p: [0x35f0a0, 0x04101a, 0x7a5cff, 0x35f0a0], orb: 0xeaf4ff, glow: 0.20, stars: true, moon: true, ..SKY },
    Sky { id: "aViolet", he: "סגול", en: "Violet", ink: Some(0xfdf3ff), c: [0x080618, 0x1c1240, 0x3f2f6e], p: [0x7ff0e0, 0x0a0820, 0xe04fd8, 0x7ff0e0], orb: 0xf4ecff, glow: 0.20, stars: true, moon: true, ..SKY },
    Sky { id: "aRed", he: "אדום", en: "Red", ink: Some(0xfff6f0), c: [0x0c0714, 0x2a1230, 0x5a2f4c], p: [0x9dff9a, 0x10070f, 0xff3f5c, 0x9dff9a], orb: 0xfff0ea, glow: 0.20, stars: true, moon: true, ..SKY },
    Sky { id: "tBlue", he: "כחול", en: "Blue", ink: Some(0xf4f7ff), c: [0x060d24, 0x16305e, 0x4f74a8], p: [0x35517f, 0x070d1e, 0xffd08a, 0xcfe4ff], orb: 0xeaf0ff, glow: 0.30, stars: true, moon: true, ..SKY },
    Sky { id: "tDusk", he: "ערב", en: "Evening", ink: Some(0xfff4ea), c: [0x231a4e, 0x9a4b83, 0xffa777], p: [0x8a5284, 0x170d2b, 0xffd694, 0xffb48a], orb: 0xffe8cc, glow: 0.40, moon: true, ..SKY },
    Sky { id: "tDawn", he: "בוקר", en: "Morning", ink: Some(0x2f3f63), c: [0x8fa9d4, 0xf0c3bd, 0xffe9cf], p: [0xb9aec6, 0x4a5078, 0xffe6b0, 0xffffff], orb: 0xfffaec, glow: 0.22, ..SKY },
    Sky { id: "tTeal", he: "טורקיז", en: "Teal", ink: Some(0xeafffb), c: [0x03191f, 0x0d4a52, 0x4fa79a], p: [0x2a6d70, 0x041418, 0xffe2a0, 0x9ffff0], orb: 0xecfff8, glow: 0.30, stars: true, moon: true, ..SKY },
    Sky { id: "pSun", he: "שקיעה", en: "Sunset", ink: Some(0xfff4e6), c: [0x2c2a6b, 0xd4587a, 0xffb765], p: [0x7a3a78, 0x140a24, 0x2f1d52, 0x7a3a78], orb: 0xffe7a8, glow: 0.42, ..SKY },
    Sky { id: "pPink", he: "ורוד", en: "Pink", ink: Some(0xfff8f4), c: [0x5b5cb8, 0xf08fb0, 0xffd3b0], p: [0xb0609c, 0x2a1440, 0x6a4a94, 0xb0609c], orb: 0xfff3d8, glow: 0.32, ..SKY },
    Sky { id: "pTurq", he: "טורקיז", en: "Turquoise", ink: Some(0xfffdf2), c: [0x0c5c7c, 0x3fb3b0, 0xffe6a8], p: [0x2a8a94, 0x04222c, 0x0a4a5c, 0x2a8a94], orb: 0xfffbe0, glow: 0.34, ..SKY },
    Sky { id: "pMoon", he: "לילה", en: "Night", ink: Some(0xeef4ff), c: [0x040a1c, 0x0f2854, 0x3a6299], p: [0x1b3563, 0x02060f, 0x07142c, 0x1b3563], orb: 0xeaf1ff, glow: 0.32, stars: true, moon: true, ..SKY },
    Sky { id: "mPoppy", he: "פרגים", en: "Poppies", ink: Some(0xfffaf0), c: [0x5f8fc6, 0xeab98a, 0xffdf9c], p: [0xb0a050, 0x23381c, 0xe0301e, 0xff7a4a], orb: 0xfff2c8, glow: 0.42, ..SKY },
    Sky { id: "mLilac", he: "לילך", en: "Lilac", ink: Some(0xfff8ff), c: [0x6a6fb8, 0xd9a8cf, 0xffdcd0], p: [0x8f8a86, 0x26304a, 0x8a5cd8, 0xe99ad8], orb: 0xfff0e2, glow: 0.36, ..SKY },
    Sky { id: "mFresh", he: "אביב", en: "Spring", ink: Some(0x1d4a3a), c: [0x8fcbe8, 0xd8efe8, 0xf8f6d8], p: [0xa8cc70, 0x2a6a3a, 0xffffff, 0xffd94a], orb: 0xfffde8, glow: 0.28, ..SKY },
    Sky { id: "mBlue", he: "ערב כחול", en: "Blue evening", ink: Some(0xeef4ff), c: [0x101c44, 0x3f5c98, 0xc79ab4], p: [0x3f5a70, 0x0a1420, 0x6f8cff, 0xf0b8d8], orb: 0xf4f0ff, glow: 0.28, stars: true, moon: true, ..SKY },
    Sky { id: "lOcean", he: "ים", en: "Ocean", ink: Some(0xfff6e2), c: [0x0a2740, 0x061a2e, 0x1b5a80], p: [0xbfe6dc, 0x3d9db4, 0x15506f, 0xbfe6dc], ..SKY },
    Sky { id: "lCoral", he: "אלמוג", en: "Coral", ink: Some(0xfff3e6), c: [0x451536, 0x2f0d2a, 0x8c2f55], p: [0xffd9c0, 0xf0806f, 0xa8325a, 0xffd9c0], ..SKY },
    Sky { id: "lForest", he: "יער", en: "Forest", ink: Some(0xfdf8e2), c: [0x0c2a22, 0x071c17, 0x2a6a4a], p: [0xe3e8b8, 0x7fb07a, 0x2a6650, 0xe3e8b8], ..SKY },
    Sky { id: "lNight", he: "לילה", en: "Night", ink: Some(0xffdf9c), c: [0x0c1030, 0x070a20, 0x2c3a86], p: [0x8d9ae0, 0x4552a8, 0x1d2660, 0x8d9ae0], ..SKY },
    Sky { id: "bCandy", he: "סוכרייה", en: "Candy", ink: Some(0xffffff), c: [0xffd3cf, 0xf6a9b8, 0xffffff], p: [0xff6f7d, 0xffb84d, 0x7c6cf0, 0xff9fc6], ..SKY },
    Sky { id: "bIce", he: "קרח", en: "Ice", ink: Some(0x274a7c), c: [0xe6eef8, 0xbfd2ea, 0xffffff], p: [0x8fb4ea, 0xdfe9f8, 0x4f7cd0, 0xffffff], ..SKY },
    Sky { id: "bInk", he: "לילה", en: "Night", ink: Some(0xf4f2ff), c: [0x1c1a38, 0x100e24, 0x5a4fd0], p: [0x5b4ff0, 0x20c9c0, 0x2a2850, 0xf05fa8], ..SKY },
    Sky { id: "bEarth", he: "אדמה", en: "Earth", ink: Some(0xfffaf2), c: [0xe6d3bd, 0xcfae90, 0xffffff], p: [0xb5563a, 0xeac9a0, 0x5f7a6a, 0xf0e4d4], ..SKY },
    Sky { id: "gPink", he: "ורוד", en: "Pink", ink: Some(0xffffff), c: [0x0c0628, 0x4a1a78, 0xff5fa8], p: [0xff3f98, 0x0b0420, 0xffd76a, 0x3fe6ff], orb: 0xffffff, stars: true, ..SKY },
    Sky { id: "gBlue", he: "כחול", en: "Blue", ink: Some(0xf2fbff), c: [0x020a20, 0x0b3a78, 0x38c4e8], p: [0x2a8cff, 0x02081c, 0xd8fbff, 0xc05fff], orb: 0xffffff, stars: true, ..SKY },
    Sky { id: "gSun", he: "כתום", en: "Orange", ink: Some(0xfffaf0), c: [0x1c0820, 0x7a2048, 0xff8a4a], p: [0xff4f3a, 0x14040f, 0xffe27a, 0xff9f3f], orb: 0xffffff, stars: true, ..SKY },
];
pub fn sky(id: &str) -> &'static Sky { SKIES.iter().find(|s| s.id == id).unwrap_or(&SKIES[0]) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paint { Photo, Hills, Sea, Silk, Clouds, Aurora, City, Palms, Meadow, Paper, Balls, Grid }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Mine, Mountains, Desert, City, Sea, Space, Nature, Painted }
type Span = (f32, f32);
/// How far things may go. Nothing outside can be reached, whatever is asked for.
#[derive(Clone, Copy)]
pub struct Go { pub x: Span, pub y: Span, pub s: Span, pub mx: Span, pub my: Span, pub mr: Span, pub haze: Span, pub a: Span, pub b: Span, pub d: Span, pub depth: (u8, u8), pub near: Span, pub warm: Span, pub light: Span }
/// One background as it comes.
pub struct Scene {
    pub id: &'static str, /// One the user kept is made of another one, whose photo it shows; empty when it is one by itself.
    base: &'static str, pub he: &'static str, pub en: &'static str, pub group: Group, pub paint: Paint, pub font: &'static str, pub skies: &'static [&'static str],
    /// The clock as it comes: colour, centre, size.
    ink: u32, x: f32, y: f32, s: f32, x_lock: Option<Span>,
    dark: bool, keep: f32, lum: f32, haze_y: f32, haze: f32, orb: bool, own_stars: f32, stars: f32, alpha: f32,
    /// A picture of the user's own: how near its clock stands as it comes, 0 to 1. The clock can go forwards and backwards there.
    near: Option<f32>,
}
const OWN: &[&str] = &["own"];
const LAND: &[&str] = &["own", "rose", "gold", "dusk", "night"];
const P: Scene = Scene { id: "", base: "", he: "", en: "", group: Group::Mountains, paint: Paint::Photo, font: "tall", skies: OWN, ink: 0xffffff, x: 0.5, y: 0.4, s: 0.5, x_lock: None, dark: false, keep: 0.0, lum: 0.5, haze_y: 0.55, haze: 0.0, orb: false, own_stars: 1.0, stars: 0.0, alpha: 1.0, near: None };
pub const SCENES: &[Scene] = &[
    Scene { id: "dawn", he: "הר בזריחה", en: "Mountain at sunrise", ink: 0xfff6ec, y: 0.335, haze_y: 0.62, haze: 0.6, ..P },
    Scene { id: "hours", he: "הר לאורך היום", en: "Mountain through the day", ink: 0xfff4e6, y: 0.335, haze_y: 0.62, haze: 0.6, ..P },
    Scene { id: "day", he: "הר בצהריים", en: "Mountain at noon", ink: 0x173f6e, y: 0.335, haze_y: 0.62, haze: 0.6, ..P },
    Scene { id: "night", he: "הר בלילה", en: "Mountain at night", ink: 0xeaf1ff, y: 0.335, haze_y: 0.62, haze: 0.6, dark: true, ..P },
    Scene { id: "dolomites", he: "מצוק בחורף", en: "Winter cliff", font: "classic", ink: 0x2f2b2a, y: 0.27, s: 0.46, skies: &["own", "rose", "dusk", "night"], keep: 0.7, lum: 0.74, haze_y: 0.52, haze: 0.8, orb: true, ..P },
    Scene { id: "lake", he: "אגם ופסגות", en: "Lake and peaks", font: "round", x: 0.55, y: 0.20, s: 0.34, skies: &["own", "rose", "gold", "dusk"], haze_y: 0.42, haze: 0.7, ..P },
    Scene { id: "tarn", he: "שלולית בעמק", en: "Tarn in the valley", font: "soft", x: 0.30, y: 0.31, s: 0.33, x_lock: Some((0.26, 0.32)), skies: &["own", "rose", "gold"], haze_y: 0.5, haze: 0.7, keep: 0.4, lum: 0.7, ..P },
    Scene { id: "peaks", he: "פסגות בשקיעה", en: "Peaks at sunset", ink: 0x2c2350, y: 0.27, s: 0.354, skies: &["own", "rose", "gold", "dusk"], haze_y: 0.55, haze: 0.7, orb: true, ..P },
    Scene { id: "valley", he: "עמק יוסמיטי", en: "Yosemite Valley", font: "classic", ink: 0xfff4e2, x: 0.52, y: 0.33, haze_y: 0.55, haze: 0.7, s: 0.36, ..P },
    Scene { id: "teal", he: "הר ושמי טורקיז", en: "Mountain, turquoise sky", font: "classic", ink: 0xf2ffff, y: 0.50, s: 0.403, skies: &["own", "dusk", "night"], dark: true, haze_y: 0.7, haze: 0.6, orb: true, ..P },
    Scene { id: "dune", he: "דיונה כתומה", en: "Orange dune", group: Group::Desert, font: "poster", ink: 0xfff7ef, x: 0.45, y: 0.34, s: 0.56, skies: LAND, haze_y: 0.6, haze: 0.7, orb: true, ..P },
    Scene { id: "nightdune", he: "חולות תחת כוכבים", en: "Sands under stars", group: Group::Desert, font: "fine", ink: 0xfdf3e2, y: 0.43, s: 0.58, skies: &["own", "dusk", "night"], dark: true, haze_y: 0.68, haze: 0.5, orb: true, own_stars: 0.6, stars: 0.4, ..P },
    Scene { id: "mesa", he: "עמק המונומנטים", en: "Monument Valley", group: Group::Desert, font: "poster", ink: 0xfff3e2, x: 0.52, y: 0.30, skies: &["own", "gold", "dusk", "night"], keep: 0.3, haze_y: 0.56, haze: 0.7, orb: true, ..P },
    Scene { id: "arch", he: "קניון האנטילופה", en: "Antelope Canyon", group: Group::Desert, font: "heavy", ink: 0xfff0df, x: 0.485, y: 0.47, s: 0.54, x_lock: Some((0.44, 0.52)), ..P },
    Scene { id: "skyline", he: "עיר על המים", en: "City on the water", group: Group::City, font: "poster", ink: 0xfff0f3, y: 0.275, s: 0.36, skies: &["own", "dusk"], dark: true, keep: 0.6, lum: 0.45, haze_y: 0.42, haze: 0.6, ..P },
    Scene { id: "frames", he: "מסגרות אור", en: "Frames of light", group: Group::City, font: "tech", ink: 0xd9fbff, x: 0.46, y: 0.47, dark: true, ..P },
    Scene { id: "colosseum", he: "הקולוסיאום", en: "The Colosseum", group: Group::City, font: "frank", ink: 0xfffaf0, x: 0.715, y: 0.40, s: 0.40, x_lock: Some((0.68, 0.74)), ..P },
    Scene { id: "tower", he: "מגדל ושמיים ורודים", en: "Tower, pink sky", group: Group::City, font: "poster", x: 0.43, y: 0.40, s: 0.433, ..P },
    Scene { id: "boston", he: "שקיעה מעל הגגות", en: "Sunset over the roofs", group: Group::City, font: "frank", ink: 0xfff3dc, x: 0.47, y: 0.34, s: 0.313, haze_y: 0.55, haze: 0.6, ..P },
    Scene { id: "oval", he: "חלון אל המגדל", en: "Window to the tower", group: Group::City, ink: 0x1d1f24, s: 0.389, ..P },
    Scene { id: "lantern", he: "פנס נייר", en: "Paper lantern", group: Group::City, font: "fine", ink: 0xefe9df, x: 0.63, y: 0.42, s: 0.564, x_lock: Some((0.58, 0.68)), dark: true, ..P },
    Scene { id: "wave", he: "הגל", en: "The wave", group: Group::Sea, font: "deco", ink: 0xd8402c, x: 0.45, y: 0.245, s: 0.42, ..P },
    Scene { id: "jelly", he: "מדוזה", en: "Jellyfish", group: Group::Sea, font: "varela", ink: 0xdffbff, y: 0.47, s: 0.56, alpha: 0.92, ..P },
    Scene { id: "pier", he: "מזח בשקיעה", en: "Pier at sunset", group: Group::Sea, font: "deco", ink: 0xffeede, y: 0.415, s: 0.317, ..P },
    Scene { id: "saturn", he: "שבתאי", en: "Saturn", group: Group::Space, font: "thin", ink: 0xf1e6c6, y: 0.30, s: 0.60, dark: true, own_stars: 0.5, stars: 0.35, ..P },
    Scene { id: "earth", he: "אורות כדור הארץ", en: "Lights of Earth", group: Group::Space, font: "fine", ink: 0xeaf2ff, y: 0.33, s: 0.56, dark: true, orb: true, stars: 0.5, ..P },
    Scene { id: "moonrise", he: "על הירח", en: "On the Moon", group: Group::Space, font: "wide", ink: 0xf4f4f4, x: 0.45, y: 0.33, s: 0.42, dark: true, stars: 0.5, ..P },
    Scene { id: "fullmoon", he: "ירח מלא", en: "Full moon", group: Group::Space, font: "classic", ink: 0xf6e7c6, x: 0.505, y: 0.49, s: 0.60, dark: true, ..P },
    Scene { id: "nebula", he: "ערפילית", en: "Nebula", group: Group::Space, font: "bella", ink: 0xfff3df, x: 0.42, y: 0.46, s: 0.62, dark: true, ..P },
    Scene { id: "trails", he: "שובלי כוכבים", en: "Star trails", group: Group::Space, font: "fine", ink: 0xeef4ff, y: 0.595, s: 0.579, dark: true, ..P },
    Scene { id: "eclipse", he: "ליקוי ירח", en: "Eclipse of the Moon", group: Group::Space, font: "fine", ink: 0xe9e4dc, y: 0.45, s: 0.651, dark: true, ..P },
    Scene { id: "capsule", he: "חללית מעל החוף", en: "Spacecraft over the coast", group: Group::Space, font: "tech", y: 0.50, s: 0.414, ..P },
    Scene { id: "wren", he: "ציפור על סלע", en: "Bird on a rock", group: Group::Nature, font: "bella", ink: 0x37404a, y: 0.32, s: 0.60, skies: &["own", "rose", "gold", "mist"], haze_y: 0.5, haze: 0.6, ..P },
    Scene { id: "shrike", he: "ציפור על ענף", en: "Bird on a branch", group: Group::Nature, font: "bella", y: 0.45, s: 0.60, ..P },
    Scene { id: "tea", he: "גבעות תה", en: "Tea hills", group: Group::Nature, font: "suez", ink: 0x24480f, x: 0.45, y: 0.385, skies: &["own", "rose", "gold", "mist"], haze_y: 0.5, haze: 0.8, ..P },
    Scene { id: "dahlia", he: "דליה", en: "Dahlia", group: Group::Nature, font: "bella", ink: 0xffe9f4, x: 0.755, y: 0.33, s: 0.353, x_lock: Some((0.71, 0.77)), dark: true, ..P },
    Scene { id: "petals", he: "עלי כותרת", en: "Petals", group: Group::Nature, font: "soft", ink: 0x3b3a35, x: 0.56, s: 0.363, ..P },
    Scene { id: "tulips", he: "צבעונים", en: "Tulips", group: Group::Nature, font: "round", ink: 0xfff6ea, x: 0.31, y: 0.36, s: 0.349, x_lock: Some((0.27, 0.40)), ..P },
    Scene { id: "otter", he: "לוטרה", en: "Otter", group: Group::Nature, font: "poster", ink: 0xf3fbf6, x: 0.52, y: 0.27, s: 0.346, ..P },
    Scene { id: "walrus", he: "ניבתנים", en: "Walruses", group: Group::Nature, font: "heavy", ink: 0x3a3b45, x: 0.47, y: 0.28, s: 0.331, haze_y: 0.5, haze: 0.6, ..P },
    Scene { id: "hills", he: "גבעות בערפל", en: "Hills in mist", group: Group::Painted, paint: Paint::Hills, ink: 0xfffaf2, y: 0.44, s: 0.54, skies: &["hDawn", "hSage", "hRust", "hNight", "hPlum"], stars: 0.9, ..P },
    Scene { id: "sea", he: "ירח מעל הים", en: "Moon over the sea", group: Group::Painted, paint: Paint::Sea, font: "fine", ink: 0xf4f8ff, y: 0.43, s: 0.54, skies: &["wMoon", "wSun", "wPearl", "wJade"], stars: 0.9, ..P },
    Scene { id: "silk", he: "גלי צבע", en: "Waves of colour", group: Group::Painted, paint: Paint::Silk, font: "round", y: 0.37, skies: &["kDeep", "kPeach", "kPlum", "kSand", "kMint"], ..P },
    Scene { id: "clouds", he: "מעל העננים", en: "Above the clouds", group: Group::Painted, paint: Paint::Clouds, font: "fine", ink: 0xfffaf0, y: 0.43, s: 0.607, skies: &["cGold", "cRose", "cDay", "cNight"], stars: 0.9, ..P },
    Scene { id: "aurora", he: "זוהר הצפון", en: "Northern lights", group: Group::Painted, paint: Paint::Aurora, font: "wide", ink: 0xf2fff8, y: 0.44, s: 0.296, skies: &["aGreen", "aViolet", "aRed"], stars: 1.0, ..P },
    Scene { id: "town", he: "עיר בלילה", en: "City at night", group: Group::Painted, paint: Paint::City, font: "poster", ink: 0xf4f7ff, y: 0.44, s: 0.467, skies: &["tBlue", "tDusk", "tDawn", "tTeal"], stars: 0.8, ..P },
    Scene { id: "palms", he: "דקלים בשקיעה", en: "Palms at sunset", group: Group::Painted, paint: Paint::Palms, font: "round", ink: 0xfff4e6, x: 0.51, y: 0.42, s: 0.395, skies: &["pSun", "pPink", "pTurq", "pMoon"], stars: 0.9, ..P },
    Scene { id: "meadow", he: "אחו פורח", en: "Meadow in bloom", group: Group::Painted, paint: Paint::Meadow, font: "bella", ink: 0xfffaf0, y: 0.45, s: 0.482, skies: &["mPoppy", "mLilac", "mFresh", "mBlue"], stars: 0.8, ..P },
    Scene { id: "paper", he: "שכבות נייר", en: "Paper layers", group: Group::Painted, paint: Paint::Paper, font: "heavy", ink: 0xfff6e2, y: 0.46, s: 0.441, skies: &["lOcean", "lCoral", "lForest", "lNight"], ..P },
    Scene { id: "balls", he: "כדורים", en: "Spheres", group: Group::Painted, paint: Paint::Balls, font: "round", y: 0.51, s: 0.455, skies: &["bCandy", "bIce", "bInk", "bEarth"], ..P },
    Scene { id: "neon", he: "שמש ניאון", en: "Neon sun", group: Group::Painted, paint: Paint::Grid, font: "tech", y: 0.46, s: 0.414, skies: &["gPink", "gBlue", "gSun"], stars: 0.8, ..P },
];
/// The picture Windows itself shows. It stays as it is; only the letters on it are ours.
pub static WINDOWS: Scene = Scene { id: "windows", he: "הרקע של Windows", en: "Windows wallpaper", ..P };
/// The place where a picture of the user's own comes from, among the backgrounds to choose from.
pub static NEW: Scene = Scene { id: "new", he: "תמונה שלך", en: "Your picture", ..P };
pub fn scene(id: &str) -> Option<&'static Scene> { SCENES.iter().find(|s| s.id == id).or_else(|| mine().into_iter().chain(kept()).find(|s| s.id == id)) }

/// The pictures of the user's own, the newest first. A number is never given twice, so one that is gone never comes back as another.
static MINE: std::sync::RwLock<Vec<&'static Scene>> = std::sync::RwLock::new(vec![]);
pub fn mine() -> Vec<&'static Scene> { MINE.read().map(|v| v.clone()).unwrap_or_default() }
/// Where the clock stands in such a picture, how near, and its colour. Lives as long as the program: a few words for each picture.
pub fn adopt(n: u32, at: &crate::front::Place) -> &'static Scene {
    if let Some(s) = scene(&format!("my{n}")) { return s }
    let s: &'static Scene = Box::leak(Box::new(own(n, at)));
    if let Ok(mut v) = MINE.write() { v.push(s); v.sort_by_key(|s| std::cmp::Reverse(s.id[2..].parse::<u32>().unwrap_or(0))) }
    s
}
fn own(n: u32, at: &crate::front::Place) -> Scene {
    // White on what is dark, dark on what is light.
    let ink = if at.light < 0.68 { 0xfff8ee } else { 0x222834 };
    Scene { id: format!("my{n}").leak(), he: "תמונה שלי", en: "My picture", group: Group::Mine, font: "poster", ink, x: at.x.clamp(0.2, 0.8), y: at.y.clamp(0.15, 0.75), s: at.s.clamp(0.25, 0.6), dark: at.light < 0.3, lum: at.light, haze: 1.0, near: Some(at.cut.clamp(0.0, 1.0)), ..P }
}
pub fn forget(id: &str) { for l in [&MINE, &KEPT] { if let Ok(mut v) = l.write() { v.retain(|s| s.id != id) } } }

/// The list the user made: backgrounds kept with their clock and everything that was done to them, in the order they were kept. Each is a background of its own, so the same one can be there several times.
static KEPT: std::sync::RwLock<Vec<&'static Scene>> = std::sync::RwLock::new(vec![]);
pub fn kept() -> Vec<&'static Scene> { KEPT.read().map(|v| v.clone()).unwrap_or_default() }
/// What one of them is made of: one of ours by its name, or a picture of the user's own by where its clock belongs.
#[derive(Clone, Copy)]
pub enum Of<'a> { Ours(&'a Scene), Own(&'a crate::front::Place) }
pub fn copy(n: u32, of: Of) -> &'static Scene { Box::leak(Box::new(match of { Of::Own(at) => own(n, at), Of::Ours(o) => Scene { id: format!("my{n}").leak(), base: o.photo(), ..*o } })) }
/// Puts it into the list, as the last one.
pub fn keep(s: &'static Scene) { if let Ok(mut v) = KEPT.write() { if !v.contains(&s) { v.push(s) } } }

/// The same mountain at night, at sunrise and by day.
pub const DAY: [&str; 3] = ["night", "dawn", "day"];
/// Which two of them make a moment, and how much of the second.
pub fn between(day: f32) -> (usize, usize, f32) { let d = day.clamp(0.0, 2.0); if d <= 1.0 { (0, 1, d) } else { (1, 2, d - 1.0) } }
/// Two pictures of one size into the first.
pub fn blend(a: &mut [u8], b: &[u8], t: f32) { let k = (t * 256.0).round() as u32; for (a, b) in a.iter_mut().zip(b) { *a = ((*a as u32 * (256 - k) + *b as u32 * k + 128) >> 8) as u8 } }

impl PartialEq for Scene { fn eq(&self, o: &Self) -> bool { self.id == o.id } }

/// What was changed in a background. The clock itself is an element of the desktop, like the date.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub sky: &'static str, pub warm: f32, pub light: f32, pub haze: f32, pub stars: f32, pub moon: bool, pub mx: f32, pub my: f32, pub mr: f32, pub a: f32, pub b: f32, pub d: f32, pub depth: u8, pub seed: u8, pub near: f32,
    /// For the background that goes through the day: how light it is, 0 to 2, and whether the letters change with it. The first is never kept.
    pub day: f32, pub lit: bool }

impl Scene {
    pub fn go(&self) -> Go {
        let (x, y, s) = (self.x, self.y, self.s);
        let g = Go { x: self.x_lock.unwrap_or(((x - 0.16).max(0.3), (x + 0.16).min(0.7))), y: (y - 0.05, y + 0.07), s: (s * 0.78, s * 1.12), mx: (0.08, 0.92), my: (0.10, 0.34), mr: (0.03, 0.10), haze: (0.0, self.haze), a: (0.0, 0.0), b: (0.0, 0.0), d: (0.0, 0.0), depth: (0, 0), near: (0.0, 0.0), warm: (-1.0, 1.0), light: (0.75, 1.15) };
        let p = Go { x: (0.34, 0.66), light: (0.8, 1.12), ..g };
        match self.paint {
            Paint::Photo if self.near.is_some() => Go { x: (0.12, 0.88), y: (0.10, 0.90), s: (0.16, 0.66), near: (0.0, 1.0), ..g },
            Paint::Photo => g,
            Paint::Hills => Go { y: (0.34, 0.50), s: (0.38, 0.60), mx: (0.10, 0.90), my: (0.12, 0.48), mr: (0.035, 0.13), haze: (0.25, 1.0), b: (0.0, 1.0), depth: (1, 4), ..p },
            Paint::Sea => Go { y: (0.30, 0.50), s: (0.36, 0.62), mx: (0.25, 0.75), my: (0.22, 0.60), mr: (0.06, 0.17), haze: (0.0, 1.0), a: (0.0, 1.0), ..p },
            Paint::Silk => Go { y: (0.26, 0.50), s: (0.34, 0.60), haze: (0.0, 0.0), a: (0.25, 1.0), b: (-0.55, 0.55), d: (0.2, 1.0), depth: (1, 4), ..p },
            Paint::Clouds => Go { y: (0.32, 0.50), s: (0.43, 0.69), mx: (0.10, 0.90), my: (0.10, 0.52), mr: (0.03, 0.10), haze: (0.0, 1.0), a: (0.0, 1.0), depth: (1, 3), ..p },
            Paint::Aurora => Go { y: (0.32, 0.52), s: (0.21, 0.34), my: (0.10, 0.40), mr: (0.025, 0.08), haze: (0.0, 1.0), a: (0.2, 1.0), b: (0.3, 1.2), d: (0.0, 1.0), ..p },
            Paint::City => Go { y: (0.32, 0.52), s: (0.33, 0.54), my: (0.10, 0.44), mr: (0.03, 0.12), haze: (0.0, 1.0), a: (0.0, 1.0), depth: (1, 4), ..p },
            Paint::Palms => Go { y: (0.30, 0.52), s: (0.27, 0.46), mx: (0.30, 0.74), my: (0.20, 0.72), mr: (0.05, 0.15), haze: (0.0, 1.0), a: (0.0, 1.0), b: (0.0, 1.0), ..p },
            Paint::Meadow => Go { y: (0.34, 0.56), s: (0.33, 0.55), my: (0.15, 0.60), mr: (0.03, 0.12), haze: (0.0, 0.0), a: (0.0, 1.0), b: (-0.8, 0.8), d: (0.0, 1.0), ..p },
            Paint::Paper => Go { y: (0.40, 0.54), s: (0.31, 0.52), haze: (0.0, 0.0), a: (0.2, 1.0), d: (0.2, 1.0), depth: (1, 3), ..p },
            Paint::Balls => Go { y: (0.36, 0.56), s: (0.3, 0.52), haze: (0.0, 0.0), a: (0.0, 1.0), b: (0.0, 1.0), d: (0.2, 1.0), ..p },
            Paint::Grid => Go { y: (0.34, 0.56), s: (0.28, 0.47), haze: (0.0, 0.0), a: (0.2, 1.0), b: (0.0, 1.0), ..p },
        }
    }
    pub fn look(&self) -> Look {
        let l = Look { sky: self.skies[0], warm: 0.0, light: 1.0, haze: 0.0, stars: self.stars, moon: false, mx: 0.85, my: 0.18, mr: 0.06, a: 0.0, b: 0.0, d: 0.0, depth: 0, seed: 1, near: self.near.unwrap_or(0.0), day: 0.0, lit: true };
        match self.paint {
            Paint::Photo => l,
            Paint::Hills => Look { moon: true, mx: 0.87, my: 0.22, mr: 0.05, haze: 0.7, b: 0.72, depth: 2, seed: 4, ..l },
            Paint::Sea => Look { moon: true, mx: 0.5, my: 0.40, mr: 0.13, haze: 0.45, a: 0.45, seed: 2, ..l },
            Paint::Silk => Look { a: 0.62, b: -0.22, d: 0.85, depth: 2, seed: 3, ..l },
            Paint::Clouds => Look { moon: true, mx: 0.74, my: 0.36, mr: 0.05, haze: 0.6, a: 0.5, depth: 1, seed: 3, ..l },
            Paint::Aurora => Look { mx: 0.82, my: 0.18, mr: 0.04, haze: 0.5, a: 0.65, b: 0.9, d: 0.5, seed: 2, ..l },
            Paint::City => Look { moon: true, mx: 0.80, my: 0.24, mr: 0.06, haze: 0.6, a: 0.6, depth: 2, seed: 3, ..l },
            Paint::Palms => Look { moon: true, mx: 0.5, my: 0.60, mr: 0.10, haze: 0.5, a: 0.4, b: 0.5, seed: 1, ..l },
            Paint::Meadow => Look { moon: true, mx: 0.70, my: 0.46, mr: 0.07, a: 0.5, b: 0.25, d: 0.7, seed: 2, ..l },
            Paint::Paper => Look { a: 0.65, d: 0.8, depth: 2, seed: 3, ..l },
            Paint::Balls => Look { a: 0.5, b: 0.6, d: 0.75, seed: 2, ..l },
            Paint::Grid => Look { a: 0.6, b: 0.5, seed: 2, ..l },
        }
    }
    /// The name of the background whose photo this shows.
    pub fn photo(&self) -> &'static str { if self.base.is_empty() { self.id } else { self.base } }
    /// Whether this is in the list the user made.
    pub fn is_kept(&self) -> bool { KEPT.read().is_ok_and(|v| v.iter().any(|s| s.id == self.id)) }
    /// Whether this is the one that goes through the day.
    pub fn hours(&self) -> bool { self.photo() == "hours" }
    /// The photos it is made of.
    pub fn photos(&self) -> Vec<&'static str> { if self.hours() { DAY.to_vec() } else { vec![self.photo()] } }
    /// The letters with the colour of the hour, unless the user chose another.
    pub fn worn(&self, l: &Look, d: &Desk) -> Desk {
        let mut d = d.clone();
        if self.hours() && l.lit { let (a, b, t) = between(l.day); let of = |i: usize| rgb([0xe2ecff, self.ink, 0xfffefd][i]); let c = mix3(of(a), of(b), t).map(|v| (v * 255.0).round() as u32); for e in d.els.iter_mut().filter(|e| e.color == self.ink) { e.color = c[0] << 16 | c[1] << 8 | c[2] } }
        d
    }
    /// Whether this is not ours to change.
    pub fn is_windows(&self) -> bool { self.id == WINDOWS.id }
    /// The clock and the date the way they were made for this background. On a picture nobody knows they find their own place.
    pub fn desk(&self) -> Desk {
        let mut d = Desk::default();
        if self.is_windows() { return d }
        for e in &mut d.els { e.color = self.ink; if e.kind == Kind::Clock { (e.font, e.at) = (face(self.font).id, Some((self.x, self.y, self.s))) } }
        d
    }
    /// The colour that reads well under a sky.
    pub fn ink(&self, id: &str) -> u32 { sky(id).ink.unwrap_or(self.ink) }
    pub fn alpha(&self) -> f32 { self.alpha }
    /// Whether light of the picture lies on the letters.
    pub fn glows(&self) -> bool { matches!(self.paint, Paint::Aurora | Paint::Grid) }
    /// Whether the round thing in the sky shows the face of the Moon.
    pub fn needs_moon(&self, l: &Look) -> bool { l.moon && self.has_moon(l) && (self.paint == Paint::Photo || sky(l.sky).moon) }
    /// Over the sea a moon right behind the clock comes to its front.
    pub fn moon_first(&self, l: &Look, clock_x: f32) -> bool { self.paint == Paint::Sea && l.moon && (l.mx - clock_x).abs() < 0.02 && l.mr < 0.14 }
    pub fn has_moon(&self, l: &Look) -> bool {
        match self.paint { Paint::Photo => self.orb && (matches!(l.sky, "dusk" | "night") || l.sky == "own" && self.dark), Paint::Silk | Paint::Paper | Paint::Balls | Paint::Grid => false, _ => true }
    }
    pub fn has_stars(&self, l: &Look) -> bool { match self.paint { Paint::Photo => l.sky == "night" || l.sky == "own" && self.dark && self.stars > 0.0, _ => sky(l.sky).stars } }
    /// Another sky, with what belongs to it.
    pub fn under(&self, l: &Look, id: &str) -> Look {
        let mut n = Look { sky: self.skies.iter().find(|s| **s == id).copied().unwrap_or(self.skies[0]), ..*l };
        if self.paint == Paint::Photo { (n.stars, n.moon) = (if id == "night" { 0.9 } else { self.stars }, self.orb && id == "night") }
        n
    }
    /// Everything back between its limits. Damaged numbers become the ones it came with.
    pub fn tame(&self, l: &Look) -> Look {
        let (g, o) = (self.go(), self.look());
        let k = |v: f32, s: Span, or: f32| if v.is_finite() { v.clamp(s.0, s.1) } else { or };
        Look {
            sky: if self.skies.contains(&l.sky) { l.sky } else { self.skies[0] }, warm: k(l.warm, g.warm, 0.0), light: k(l.light, g.light, 1.0), haze: k(l.haze, g.haze, o.haze), stars: k(l.stars, (0.0, 1.0), o.stars), moon: l.moon,
            mx: k(l.mx, g.mx, o.mx), my: k(l.my, g.my, o.my), mr: k(l.mr, g.mr, o.mr), a: k(l.a, g.a, o.a), b: k(l.b, g.b, o.b), d: k(l.d, g.d, o.d), depth: l.depth.clamp(g.depth.0, g.depth.1), seed: l.seed.clamp(1, 99), near: k(l.near, g.near, o.near), day: if self.hours() { k(l.day, (0.0, 2.0), 1.0) } else { 0.0 }, lit: l.lit || !self.hours(),
        }
    }
    /// Something else that still looks right: the background's own limits, and a clock near where it belongs.
    pub fn luck(&self, l: &Look, r: &mut impl FnMut() -> f32) -> (Look, (f32, f32, f32)) {
        let g = self.go();
        let mut of = |s: Span| s.0 + (s.1 - s.0) * r();
        let pick = of((0.0, self.skies.len() as f32 - 0.001)) as usize;
        let mut n = self.under(l, self.skies[pick]);
        let mut at = (if of((0.0, 1.0)) < 0.6 { self.x } else { of(g.x) }, of(g.y), of(g.s));
        (n.warm, n.light) = (of((-0.5, 0.5)), of((0.9, 1.08)));
        if self.has_moon(&n) {
            n.moon = true;
            n.mx = if self.paint == Paint::Sea { if of((0.0, 1.0)) < 0.5 { at.0 = 0.5; 0.5 } else { of(g.mx) } } else if of((0.0, 1.0)) < 0.5 { of((g.mx.0, 0.2)) } else { of((0.8, g.mx.1)) };
            (n.my, n.mr) = (of(g.my), of(g.mr));
        }
        n.haze = if self.paint == Paint::Photo && of((0.0, 1.0)) < 0.5 { 0.0 } else { of(g.haze) };
        (n.a, n.b, n.d) = (of(g.a), of(g.b), of(g.d));
        if g.depth.1 > 0 { n.depth = of((1.0, 3.999)) as u8 }
        if self.paint != Paint::Photo { n.seed = of((1.0, 90.0)) as u8 }
        (self.tame(&n), at)
    }
    /// The part that stays in sight on a screen of another shape.
    pub fn focus(&self) -> (f32, f32) { (self.x, self.y + 0.125) }
    pub fn clock(&self) -> (f32, f32, f32) { (self.x, self.y, self.s) }
}
impl Look {
    pub fn write(&self) -> String { format!("look {} {:.3} {:.3} {:.3} {:.3} {} {:.4} {:.4} {:.4} {:.3} {:.3} {:.3} {} {} {:.3}{}\n", self.sky, self.warm, self.light, self.haze, self.stars, self.moon as u8, self.mx, self.my, self.mr, self.a, self.b, self.d, self.depth, self.seed, self.near, if self.lit { "" } else { " still" }) }
    /// Reads what `write` made, for one background. Anything damaged or out of bounds is put right.
    pub fn read(s: &str, of: &Scene) -> Self {
        let v: Vec<&str> = s.lines().find(|l| l.starts_with("look ")).unwrap_or("").split(' ').collect();
        if !matches!(v.len(), 15..=17) { return of.look() }
        let n = |i: usize| v.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(f32::NAN);
        of.tame(&Self { sky: of.skies.iter().find(|s| **s == v[1]).copied().unwrap_or(of.skies[0]), warm: n(2), light: n(3), haze: n(4), stars: n(5), moon: v[6] == "1", mx: n(7), my: n(8), mr: n(9), a: n(10), b: n(11), d: n(12), depth: v[13].parse().unwrap_or(2), seed: v[14].parse().unwrap_or(1), near: n(15), day: 0.0, lit: v.get(16) != Some(&"still") })
    }
}

// ---------- numbers that look like chance ----------
fn fract(v: f32) -> f32 { v - v.floor() }
fn h1(n: f32) -> f32 { let v = (n as f64 * 127.1 + 11.7).sin() * 43758.5453; (v - v.floor()) as f32 }
fn h2(x: f32, y: f32) -> f32 { let (x, y) = (fract(x * 123.34), fract(y * 456.21)); let d = x * (x + 45.32) + y * (y + 45.32); fract((x + d) * (y + d)) }
fn n1(x: f32) -> f32 { let (i, f) = (x.floor(), fract(x)); let f = f * f * (3.0 - 2.0 * f); mix(h1(i), h1(i + 1.0), f) }
fn n2(x: f32, y: f32) -> f32 {
    let (ix, iy, fx, fy) = (x.floor(), y.floor(), fract(x), fract(y));
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    mix(mix(h2(ix, iy), h2(ix + 1.0, iy), fx), mix(h2(ix, iy + 1.0), h2(ix + 1.0, iy + 1.0), fx), fy)
}
fn f1(x: f32) -> f32 { n1(x) * 0.55 + n1(x * 2.1 + 7.0) * 0.27 + n1(x * 4.3 + 3.0) * 0.12 + n1(x * 9.7) * 0.06 }
fn f2(x: f32, y: f32) -> f32 { n2(x, y) * 0.5 + n2(x * 2.03 + 5.0, y * 2.03 + 5.0) * 0.26 + n2(x * 4.1 + 9.0, y * 4.1 + 9.0) * 0.14 + n2(x * 8.3, y * 8.3) * 0.1 }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn mix3(a: C3, b: C3, t: f32) -> C3 { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
fn add3(a: C3, b: C3, k: f32) -> C3 { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
fn mul3(a: C3, k: f32) -> C3 { [a[0] * k, a[1] * k, a[2] * k] }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn lum(c: C3) -> f32 { c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114 }
fn rgb(h: u32) -> C3 { [16, 8, 0].map(|s| (h >> s & 255) as f32 / 255.0) }

// ---------- pictures that go in ----------
/// Rows of bytes, `n` for a point.
#[derive(Clone)]
pub struct Sheet { pub w: usize, pub h: usize, pub n: usize, pub data: Vec<u8> }
impl Sheet {
    /// The value between points, `u` and `v` from 0 to 1.
    fn at<const N: usize>(&self, u: f32, v: f32) -> [f32; N] {
        let (x, y) = ((u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0), (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1, fx, fy) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1), x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize, k: usize| self.data[(y * self.w + x) * self.n + k] as f32;
        std::array::from_fn(|k| mix(mix(p(x0, y0, k), p(x1, y0, k), fx), mix(p(x0, y1, k), p(x1, y1, k), fx), fy) / 255.0)
    }
    /// The same picture, smaller: every new point is the mean of what it covers.
    pub fn small(&self, w: usize, h: usize) -> Self {
        let mut o = Self { w, h, n: self.n, data: Vec::with_capacity(w * h * self.n) };
        for y in 0..h {
            let (a, b) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1).min(self.h));
            for x in 0..w {
                let (l, r) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1).min(self.w));
                for k in 0..self.n { let mut s = 0usize; for j in a..b { for i in l..r { s += self.data[(j * self.w + i) * self.n + k] as usize } } o.data.push((s / ((b - a) * (r - l))) as u8) }
            }
        }
        o
    }
}
/// What belongs to a photo: its front with clean edges, where the front is, and how close it is. All three stretch over the whole picture. Colours are blue, green, red.
pub struct Photo { plate: Sheet, mask: Sheet, near: Sheet, deep: Option<(Sheet, C3)> }
impl Photo {
    pub fn new(plate: Sheet, mask: Sheet) -> Self { let near = mask.small(72, 41); Self { plate, mask, near, deep: None } }
    /// With how near everything is, so that mist lies on what is far. Mist takes the colour of the furthest things, a little lighter.
    pub fn with(plate: Sheet, mask: Sheet, deep: Sheet, pic: &Sheet) -> Self {
        let (mut c, mut n) = ([0f32; 3], 0f32);
        for y in 0..60 { for x in 0..100 { let (u, v) = ((x as f32 + 0.5) / 100.0, (y as f32 + 0.5) / 60.0); if deep.at::<1>(u, v)[0] < 0.12 { let p: [f32; 3] = pic.at(u, v); c = add3(c, [p[2], p[1], p[0]], 1.0); n += 1.0 } } }
        let c = if n > 0.0 { mul3(c, 1.0 / n) } else { [0.75; 3] };
        Self { deep: Some((deep, [0.27 + c[0] * 0.72, 0.29 + c[1] * 0.72, 0.31 + c[2] * 0.72])), ..Self::new(plate, mask) }
    }
    /// Other colours along the edge of the front: a moment between two.
    pub fn dye(&mut self, a: &Sheet, b: &Sheet, t: f32) { self.plate.clone_from(a); if t > 0.0 { self.tint(b, t) } }
    pub fn tint(&mut self, b: &Sheet, t: f32) { if (self.plate.w, self.plate.h) == (b.w, b.h) { blend(&mut self.plate.data, &b.data, t) } }
    /// Another front of the same picture. Without a plate the old one serves a little longer.
    pub fn wear(&mut self, mask: Sheet, plate: Option<Sheet>) { self.near = mask.small(72, 41); self.mask = mask; if let Some(p) = plate { self.plate = p } }
}

/// A background about to be drawn. The whole picture is `size`; only `window` of it (left, top, width, height) is wanted.
pub struct Bake<'a> {
    s: &'static Scene, l: Look, photo: Option<&'a Photo>, moon: Option<Sheet>, size: (f32, f32), pub window: (usize, usize, usize, usize), first: bool,
    sky: [C3; 3], own: bool, st: f32, orb: C3, glow: f32, p: [C3; 4], lines: Vec<Vec<f32>>, trees: Vec<Vec<Option<[f32; 3]>>>, shade: bool,
    masks: Vec<Vec<u8>>, balls: Vec<[f32; 8]>,
}
/// How the light and the warmth change every colour, also that of the letters.
pub fn grade(l: &Look) -> C3 { [l.light * (1.0 + 0.13 * l.warm), l.light * (1.0 + 0.01 * l.warm), l.light * (1.0 - 0.15 * l.warm)] }
/// One point: the picture without letters, then what covers letters (its light), and how much of the letters comes through.
struct Dot { all: C3, over: C3, through: f32 }

const WIDE: f32 = 16.0 / 9.0;
const HORIZON: f32 = 0.635;
impl<'a> Bake<'a> {
    /// `moon` is a square picture of the Moon, needed only when `needs_moon`. `clock_x` is where the clock stands: over the sea, a moon right behind it comes to its front. `shade`: a soft shadow where letters touch the front.
    pub fn new(s: &'static Scene, look: &Look, photo: Option<&'a Photo>, moon: Option<&Sheet>, size: (usize, usize), window: (usize, usize, usize, usize), clock_x: f32, shade: bool) -> Self {
        let l = s.tame(look);
        let k = sky(l.sky);
        let own = s.paint == Paint::Photo && l.sky == "own";
        let (w, h) = (size.0 as f32, size.1 as f32);
        let night = k.stars || s.dark && own;
        let mut b = Self {
            s, l, photo, moon: None, size: (w, h), window, first: s.moon_first(&l, clock_x), sky: k.c.map(rgb), own,
            st: l.stars * if own { s.own_stars * (s.dark && s.stars > 0.0) as u8 as f32 } else { k.stars as u8 as f32 },
            orb: if s.paint == Paint::Photo { if night { [0.93, 0.95, 1.0] } else { [1.0, 0.97, 0.90] } } else { rgb(k.orb) }, glow: if s.paint == Paint::Photo { 0.10 } else { k.glow }, p: k.p.map(rgb), lines: vec![], trees: vec![], shade, masks: vec![], balls: vec![],
        };
        b.l.moon &= s.has_moon(&l);
        if let Some(moon) = moon && s.needs_moon(&l) { let d = ((l.mr * 2.0 * h) as usize).clamp(8, moon.w); b.moon = Some(moon.small(d, d)) }
        let across = |f: &dyn Fn(f32) -> f32| (0..window.2).map(|x| f((window.0 + x) as f32 / w + 0.5 / w)).collect::<Vec<f32>>();
        let seed = l.seed as f32;
        if s.paint == Paint::Hills {
            b.lines = (0..6).map(|i| across(&|x| ridge(i as f32, x, seed))).collect();
            b.trees = (0..6).map(|i| {
                let (i, k) = (i as f32, i as f32 / 5.0);
                let w = tree_width(k);
                if i < 2.0 { return vec![] }
                (0..(1.0 / w) as usize + 4).map(|n| {
                    let id = n as f32 - 1.0;
                    if h1(id * 1.31 + i * 57.0 + seed * 13.0) > l.b { return None }
                    let x0 = (id + 0.5 + 0.5 * (h1(id * 3.1 + i) - 0.5)) * w;
                    Some([x0, w * 3.6 * (0.55 + 0.75 * h1(id * 7.7 + i * 3.0)), ridge(i, x0, seed) + 0.004])
                }).collect()
            }).collect();
        }
        if s.paint == Paint::Sea { b.lines = (0..2).map(|i| across(&|x| island(i as f32, x, seed))).collect() }
        b.prepare();
        b
    }
    fn heaven(&self, y: f32) -> C3 { if y < 0.5 { mix3(self.sky[0], self.sky[1], smooth(0.0, 0.5, y)) } else { mix3(self.sky[1], self.sky[2], smooth(0.5, 1.0, y)) } }
    fn stars(&self, x: f32, y: f32) -> f32 {
        if self.st <= 0.0 { return 0.0 }
        let (qx, qy) = (x * WIDE * 62.0, y * 62.0);
        let (ix, iy) = (qx.floor(), qy.floor());
        if h2(ix + 3.0, iy + 3.0) <= 0.52 { return 0.0 }
        let (cx, cy) = ((h2(ix + 9.0, iy + 9.0) - 0.5) * 0.7, (h2(ix + 21.0, iy + 21.0) - 0.5) * 0.7);
        let b = h2(ix + 31.0, iy + 31.0).powi(7) * 1.5 + 0.10;
        self.st * b * smooth(0.075 + 0.05 * b, 0.0, (qx - ix - 0.5 - cx).hypot(qy - iy - 0.5 - cy))
    }
    /// The moon or the sun: its colour, and how much of it is here.
    fn moon(&self, x: f32, y: f32) -> (C3, f32) {
        if !self.l.moon { return ([0.0; 3], 0.0) }
        let (dx, dy) = ((x - self.l.mx) * WIDE / self.l.mr, (y - self.l.my) / self.l.mr);
        let (r, e) = (dx.hypot(dy), 1.4 / (self.size.1 * self.l.mr));
        if r > 1.0 + e { return ([0.0; 3], 0.0) }
        let c = match &self.moon { Some(m) => mul3(self.orb, 0.32 + 0.95 * m.at::<1>(dx * 0.5 + 0.5, dy * 0.5 + 0.5)[0]), None => self.orb };
        (c, 1.0 - smooth(1.0 - e * 1.5, 1.0 + e * 0.2, r))
    }
    fn shine(&self, x: f32, y: f32, k: f32) -> f32 { if self.l.moon { (-(((x - self.l.mx) * WIDE).hypot(y - self.l.my) - self.l.mr).max(0.0) * k).exp() } else { 0.0 } }

    fn photo(&self, ph: &Photo, q: &[u8], x: f32, y: f32) -> Dot {
        let (s, l) = (self.s, &self.l);
        let a = ((ph.mask.at::<1>(x, y)[0] - 0.012) / 0.976).clamp(0.0, 1.0);
        let bgr = |c: C3| [c[2], c[1], c[0]];
        let mut p = [2, 1, 0].map(|k| q[k] as f32 / 255.0);
        // Along the edge the front has colours of its own, without any of the old sky in them.
        let mut f = if a > 0.0 && a < 0.995 { mix3(bgr(ph.plate.at::<3>(x, y)), p, smooth(0.95, 0.995, a)) } else { p };
        let mut b = p;
        let mut k = 0.0;
        if !self.own {
            b = self.heaven((y / s.haze_y).clamp(0.0, 1.0));
            b = mul3(b, mix(1.0, (lum(p) / s.lum).clamp(0.75, 1.5), s.keep * (1.0 - a)));
            let t = sky(l.sky);
            let g = lum(f);
            f = std::array::from_fn(|i| mix(g, f[i], t.sat) * t.tint[i] * t.ex);
            k = 1.0;
        }
        let st = if a < 1.0 { self.stars(x, y) * (1.0 - a) } else { 0.0 };
        if st > 0.0 { b = add3(b, [1.0; 3], st); p = add3(p, [1.0; 3], self.own as u8 as f32 * st) }
        if l.moon {
            let g = self.shine(x, y, 5.0) * self.glow;
            b = add3(b, self.orb, g);
            if self.own { p = add3(p, self.orb, g * (1.0 - a)) }
            let (c, m) = self.moon(x, y);
            b = mix3(b, c, m);
            k = f32::max(k, m);
        }
        let near = if self.shade { ph.near.at::<1>(x, y)[0] } else { 0.0 };
        let mut hz = 0.0;
        let mut hc = [0.0; 3];
        if l.haze > 0.0 {
            hz = (l.haze * (-((y - s.haze_y) / 0.15).powi(2)).exp() * (0.62 + 0.55 * f2(x * 5.0 + l.seed as f32, y * 9.0 + l.seed as f32))).clamp(0.0, 0.92);
            hc = if self.own { mix3(self.sky[2], [1.0; 3], 0.25) } else { mix3(self.sky[2], self.sky[1], 0.15) };
        }
        let mut hf = hz * 0.55;
        if let Some((deep, far)) = &ph.deep {
            // The sky itself stays clear, and nothing lies on letters.
            let d = deep.at::<1>(x, y)[0];
            (hc, hz) = (*far, l.haze * 0.9 * (d / 0.1).min(1.0) * (1.0 - d).powf(1.7));
            hf = hz;
            let (p, f) = (mix3(p, hc, hz), mix3(f, hc, hf));
            return Dot { all: p, over: mul3(f, a), through: (1.0 - a) * (1.0 - 0.30 * near * near) };
        }
        p = mix3(p, hc, mix(hz, hf, a));
        f = mix3(f, hc, hf);
        let b = mix3(b, hc, hz);
        let front = mul3(f, a);
        Dot { all: mix3(p, add3(front, b, 1.0 - a), k), over: add3(front, hc, hz * (1.0 - a)), through: (1.0 - hz) * (1.0 - a) * (1.0 - 0.30 * near * near) }
    }
    fn hills(&self, col: usize, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let px = 1.2 / self.size.0;
        // From the nearest hill back, until one covers everything.
        let mut cover = [0.0f32; 6];
        let mut from = 0;
        for i in (0..6).rev() {
            let r = self.lines[i][col];
            let mut a = smooth(r - 0.0011, r + 0.0011, y);
            if a < 1.0 && i > 1 { a = a.max(self.tree(i, x, y, px)) }
            cover[i] = a;
            if a >= 1.0 { from = i; break }
        }
        let bare = cover[from] < 1.0;
        let mut c = [0.0; 3];
        if bare {
            c = self.heaven((y / 0.72).clamp(0.0, 1.0));
            c = add3(c, [1.0; 3], self.stars(x, y));
            c = add3(c, self.orb, self.shine(x, y, 3.4) * self.glow);
            let (m, a) = self.moon(x, y);
            c = mix3(c, m, a);
        }
        let (mut o, mut t) = ([0.0; 3], 1.0);
        for i in from..6 {
            let a = cover[i];
            if a <= 0.0 { continue }
            let (r, k) = (self.lines[i][col], i as f32 / 5.0);
            let d = ((y - r) / mix(0.13, 0.26, k)).clamp(0.0, 1.0);
            let mut b = mix3(self.p[0], self.p[1], smooth(0.0, 1.0, k));
            if l.moon { b = add3(b, self.orb, (-(x - l.mx).abs() * 2.2).exp() * (1.0 - k) * 0.30 * (1.0 - d)) }
            let fog = mix3(self.sky[2], self.p[0], 0.35);
            let z = l.haze * (1.0 - k * 0.75) * smooth(0.0, 1.0, d);
            if z > 0.0 { b = mix3(b, fog, (z * (0.75 + 0.5 * f2(x * 4.0 + i as f32 * 3.0 + l.seed as f32, y * 9.0 + l.seed as f32))).clamp(0.0, 0.95)) }
            c = mix3(c, b, a);
            if i >= l.depth as usize { o = mix3(o, b, a); t *= 1.0 - a }
        }
        Dot { all: c, over: o, through: t }
    }
    fn tree(&self, i: usize, x: f32, y: f32, px: f32) -> f32 {
        let w = tree_width(i as f32 / 5.0);
        let c = (x / w).floor() as i32;
        let mut m = 0.0f32;
        for j in c - 1..=c + 1 {
            let Some(Some([x0, h, y0])) = self.trees[i].get((j + 1).max(0) as usize) else { continue };
            let t = (y0 - y) / h;
            if !(0.0..=1.0).contains(&t) { continue }
            let hw = w * 0.62 * (1.0 - t) * (0.62 + 0.38 * (1.0 - fract(t * 7.0))) + 0.0006;
            m = m.max(1.0 - smooth(hw - px * 0.6, hw + px * 0.6, (x - x0).abs()));
        }
        m
    }
    fn above(&self, x: f32, y: f32) -> (C3, (C3, f32)) {
        let l = &self.l;
        let mut c = self.heaven((y / HORIZON).clamp(0.0, 1.0));
        if l.haze > 0.0 { let cl = f2(x * 2.6 + l.seed as f32, y * 11.0); c = mix3(c, mul3(self.sky[2], 1.05), l.haze * 0.55 * smooth(0.48, 0.80, cl) * smooth(0.10, 0.5, y)) }
        c = add3(c, [1.0; 3], self.stars(x, y) * (1.0 - smooth(0.45, 0.62, y)));
        (add3(c, self.orb, self.shine(x, y, 3.2) * self.glow), self.moon(x, y))
    }
    fn sea(&self, col: usize, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let seed = l.seed as f32;
        if y < HORIZON {
            let (mut c, (m, ma)) = self.above(x, y);
            let (mut o, mut t) = ([0.0; 3], 1.0);
            if self.first { c = mix3(c, m, ma); o = mul3(m, ma); t = 1.0 - ma } else { c = mix3(c, mul3(m, if self.moon.is_some() { 0.70 } else { 1.0 }), ma) }
            for i in 0..2 {
                let r = self.lines[i][col];
                let a = smooth(r - 0.0012, r + 0.0012, y) * (r <= HORIZON - 0.0045) as u8 as f32;
                let b = mix3(mix3(self.p[0], self.p[1], 0.35 + 0.5 * i as f32), self.sky[2], 0.45 * smooth(HORIZON - 0.10, HORIZON, y) * (1.0 - 0.4 * i as f32));
                c = mix3(c, b, a);
                o = mix3(o, b, a);
                t *= 1.0 - a;
            }
            return Dot { all: c, over: o, through: t };
        }
        let d = y - HORIZON;
        let z = 1.0 / (d + 0.012);
        let wv = f2((x - 0.5) * z * 2.2 + seed, z * 1.9) - 0.5;
        let w2 = n2((x - 0.5) * z * 7.0, z * 6.3 + seed) - 0.5;
        let amp = 0.35 + l.a;
        let (r, (m, ma)) = self.above(x + wv * 0.03 * amp, (HORIZON - d * 1.15 - (wv * 0.18 + w2 * 0.10) * amp * (0.25 + d * 2.2)).clamp(0.0, HORIZON - 0.002));
        let deep = smooth(0.0, 0.42, d);
        let mut c = mix3(mul3(mix3(r, m, ma * 0.8), 0.80), self.p[2], 0.30 + 0.55 * deep);
        if l.moon {
            let col = (-((x - l.mx) / (0.045 + l.mr * 0.55 + d * 0.32)).powi(2)).exp();
            c = add3(c, self.orb, col * smooth(0.10 - 0.05 * l.a, 0.36, wv + w2 * 0.75 + 0.10 * col) * (0.85 - 0.45 * deep));
        }
        c = add3(c, self.sky[2], 0.10 * smooth(0.12, 0.4, w2 + wv) * (1.0 - deep));
        for i in 0..2 {
            // The islands, upside down and trembling.
            let k = ((col as f32 + wv * 0.02 * self.size.0).max(0.0) as usize).min(self.window.2 - 1);
            let hh = HORIZON - self.lines[i][k];
            if hh >= 0.0046 { c = mix3(c, mix3(self.p[1], self.p[2], 0.4), 0.55 * (1.0 - smooth(hh * 0.75, hh + 0.002, d))) }
        }
        c = mix3(c, self.sky[2], 0.55 * (-d * 70.0).exp());
        Dot { all: c, over: c, through: 0.0 }
    }
    fn silk(&self, x: f32, y: f32) -> Dot {
        let l = &self.l;
        let (sn, cs) = l.b.sin_cos();
        let (qx, qy) = (x - 0.5, (y - 0.5) / WIDE);
        let (u, v) = (qx * cs + qy * sn, (-qx * sn + qy * cs) * WIDE + 0.5);
        let seed = l.seed as f32;
        let mut c = mix3(self.sky[0], self.sky[1], smooth(0.0, 0.9, y + 0.25 * x));
        c = add3(c, self.sky[2], 0.30 * (-((x - 0.75) * 1.4).hypot((y - 0.05) * 1.2) * 2.6).exp());
        let (mut o, mut t) = ([0.0; 3], 1.0);
        for n in 0..6 {
            let (i, k) = (n as f32, n as f32 / 5.0);
            let (w1, w2) = (1.9 + 0.23 * i, 3.7 - 0.31 * i);
            let ((s1, c1), (s2, c2)) = ((u * w1 + seed * 1.7 + i * 1.15).sin_cos(), (u * w2 - seed * 2.3 + i * 2.1).sin_cos());
            let d = v - (0.26 + i * 0.125 + l.a * (0.15 * s1 + 0.075 * s2));
            let over = n >= l.depth as usize;
            if d < 0.0 { let s = 1.0 - 0.42 * l.d * (d * 15.0).exp(); c = mul3(c, s); if over { o = mul3(o, s); t *= s } }
            let slope = l.a * (0.15 * w1 * c1 + 0.075 * w2 * c2);
            let w = (((slope * cs + sn * WIDE) / self.size.0).abs() + ((cs - slope * sn / WIDE) / self.size.1).abs()).max(1e-5);
            let a = smooth(-w, w, d);
            if a <= 0.0 { continue }
            let fold = 0.5 + 0.5 * (u * 2.6 + i * 1.9 + seed + d * 3.0).sin();
            let mut b = mul3(mix3(mix3(self.p[0], self.p[1], k), mix3(self.p[2], self.p[3], k), smooth(0.1, 0.9, fold)), 1.0 - 0.38 * smooth(0.0, 0.42, d));
            b = add3(b, [1.0; 3], 0.17 * (-d.max(0.0) * 42.0).exp() * (0.4 + 0.8 * fold) + 0.10 * fold.powi(4));
            c = mix3(c, b, a);
            if over { o = mix3(o, b, a); t *= 1.0 - a }
        }
        Dot { all: c, over: o, through: t }
    }
    /// Draws rows `y0..` of the window. `all` holds the photo, if there is one, and gets the picture without letters; `over` gets what lies above letters, premultiplied. Both blue, green, red, alpha.
    pub fn rows(&self, y0: usize, all: &mut [u8], over: &mut [u8]) {
        let (l, t, w, _) = self.window;
        let g = grade(&self.l);
        for (r, (all, over)) in all.chunks_exact_mut(w * 4).zip(over.chunks_exact_mut(w * 4)).enumerate() {
            let row = y0 + r;
            let y = ((t + row) as f32 + 0.5) / self.size.1;
            for x in 0..w {
                let u = ((l + x) as f32 + 0.5) / self.size.0;
                let d = match (self.s.paint, self.photo) { (Paint::Photo, Some(p)) => self.photo(p, &all[x * 4..x * 4 + 3], u, y), (Paint::Photo, None) => Dot { all: [0.1; 3], over: [0.0; 3], through: 1.0 }, (Paint::Hills, _) => self.hills(x, u, y), (Paint::Sea, _) => self.sea(x, u, y), (Paint::Silk, _) => self.silk(u, y),
                    (Paint::Clouds, _) => self.clouds(u, y), (Paint::Aurora, _) => self.aurora(x, row, u, y), (Paint::City, _) => self.city(u, y), (Paint::Palms, _) => self.palms(x, row, u, y), (Paint::Meadow, _) => self.meadow(x, row, u, y), (Paint::Paper, _) => self.paper(u, y), (Paint::Balls, _) => self.balls(u, y), (Paint::Grid, _) => self.grid(x, u, y) };
                // A trace of noise, so that wide skies show no steps.
                let n = h2(x as f32 * 0.713 + 1.0, row as f32 * 0.387 + 1.0);
                for k in 0..3 {
                    all[x * 4 + 2 - k] = (d.all[k] * g[k] * 255.0 + n).clamp(0.0, 255.0) as u8;
                    over[x * 4 + 2 - k] = (d.over[k] * g[k] * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                }
                all[x * 4 + 3] = 255;
                over[x * 4 + 3] = ((1.0 - d.through) * 255.0 + 0.5) as u8;
            }
        }
    }
    /// The rows from `y0` on, on all processors but one, so that the computer stays quick. `calm`: on only half of them.
    pub fn draw(&self, y0: usize, all: &mut [u8], over: &mut [u8], calm: bool) {
        let row = self.window.2 * 4;
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get());
        let hands = if calm { hands / 2 } else { hands - 1 }.clamp(1, 12);
        let rows = (all.len() / row).div_ceil(hands * 4).max(1);
        let jobs = std::sync::Mutex::new(all.chunks_mut(rows * row).zip(over.chunks_mut(rows * row)).enumerate());
        std::thread::scope(|s| { for _ in 0..hands { s.spawn(|| loop { let Some((i, (a, o))) = jobs.lock().unwrap().next() else { return }; self.rows(y0 + i * rows, a, o) }); } });
    }
}
fn ridge(i: f32, x: f32, seed: f32) -> f32 { let k = i / 5.0; mix(0.60, 0.93, k) - mix(0.17, 0.10, k) * (f1(x * mix(2.1, 1.5, k) + seed * 3.7 + i * 19.3) - 0.22) }
fn tree_width(k: f32) -> f32 { mix(0.007, 0.030, k * k) }
fn island(i: f32, x: f32, seed: f32) -> f32 { HORIZON - 0.004 - (f1(x * (3.1 - i) + seed * 5.1 + i * 31.0) - (0.46 - 0.05 * i)).max(0.0) * (0.30 + 0.10 * i) }

/// Letters into a finished background: where a letter is, its colour takes the picture's place, and what stands in front comes over it.
/// `cover`: how much letter is on every point. All premultiplied, blue green red alpha.
pub fn letters(all: &mut [u8], over: &[u8], cover: &[u8], color: C3, alpha: f32) {
    let c = [color[2], color[1], color[0]].map(|v| v.clamp(0.0, 1.0) * 255.0);
    for ((p, o), a) in all.chunks_exact_mut(4).zip(over.chunks_exact(4)).zip(cover) {
        if *a == 0 { continue }
        let (a, t) = (*a as f32 / 255.0 * alpha, 1.0 - o[3] as f32 / 255.0);
        for k in 0..3 { p[k] = (p[k] as f32 * (1.0 - a) + a * (o[k] as f32 + c[k] * t) + 0.5).min(255.0) as u8 }
        p[3] = (p[3] as f32 * (1.0 - a) + a * 255.0 + 0.5) as u8;
    }
}
/// The same picture twice as large, softly. `w`: the width of `out`, which may be one point wider or higher than twice.
pub fn double(p: &[u8], sw: usize, sh: usize, out: &mut [u8], w: usize) {
    let near = |i: usize, n: usize| { let a = i / 2; if a >= n { (n - 1, n - 1) } else { (a, if i % 2 == 0 { a.saturating_sub(1) } else { (a + 1).min(n - 1) }) } };
    for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
        let (y0, y1) = near(y, sh);
        let (a, b) = (&p[y0 * sw * 4..][..sw * 4], &p[y1 * sw * 4..][..sw * 4]);
        for (x, o) in row.chunks_exact_mut(4).enumerate() {
            let (x0, x1) = near(x, sw);
            for k in 0..4 { o[k] = ((9 * a[x0 * 4 + k] as u32 + 3 * a[x1 * 4 + k] as u32 + 3 * b[x0 * 4 + k] as u32 + b[x1 * 4 + k] as u32 + 8) / 16) as u8 }
        }
    }
}
/// What is behind the front, guessed from around it: for a picture whose parts move a little against each other. Softer than the picture itself, for less work.
/// `glows`: the front is partly light that lies on the letters, and what is behind it shows through. That can be told exactly.
pub fn behind(all: &[u8], over: &[u8], w: usize, h: usize, glows: bool) -> Vec<u8> {
    const Q: usize = 4;
    const THIN: u8 = 150;
    let free = if glows { THIN } else { 4 };
    let under = |p: &[u8], o: &[u8], k: usize| if glows { ((p[k] as f32 - o[k] as f32) * 255.0 / (255 - o[3].min(THIN + 40)) as f32).clamp(0.0, 255.0) } else { p[k] as f32 };
    type Level = (usize, usize, Vec<[f32; 4]>);
    // Weights above one count as one: enough free points around.
    let even = |v: &mut Vec<[f32; 4]>| for p in v { if p[3] > 1.0 { let k = 1.0 / p[3]; for c in p.iter_mut() { *c *= k } } };
    let soft = |(w, h, v): &Level, x: f32, y: f32| -> [f32; 4] {
        let (x, y) = (x.clamp(0.0, *w as f32 - 1.0), y.clamp(0.0, *h as f32 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1, fx, fy) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1), x - x0 as f32, y - y0 as f32);
        std::array::from_fn(|k| mix(mix(v[y0 * w + x0][k], v[y0 * w + x1][k], fx), mix(v[y1 * w + x0][k], v[y1 * w + x1][k], fx), fy))
    };
    // Only what is free, smaller and smaller.
    let (sw, sh) = (w.div_ceil(Q), h.div_ceil(Q));
    let mut v = vec![[0.0f32; 4]; sw * sh];
    for (i, (p, o)) in all.chunks_exact(4).zip(over.chunks_exact(4)).enumerate() { if o[3] < free { let q = &mut v[i / w / Q * sw + i % w / Q]; for k in 0..3 { q[k] += under(p, o, k) } q[3] += 1.0 } }
    even(&mut v);
    let mut levels: Vec<Level> = vec![(sw, sh, v)];
    while let Some((w, h, v)) = levels.last() && w.min(h) > &2 {
        let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
        let mut n = vec![[0.0f32; 4]; nw * nh];
        for (i, a) in v.iter().enumerate() { let b = &mut n[i / w / 2 * nw + i % w / 2]; for k in 0..4 { b[k] += a[k] } }
        even(&mut n);
        levels.push((nw, nh, n));
    }
    // And back: every hole is filled from the smaller picture.
    for i in (0..levels.len() - 1).rev() {
        let (a, b) = levels.split_at_mut(i + 1);
        let (w, _, v) = &mut a[i];
        for (i, p) in v.iter_mut().enumerate() {
            if p[3] >= 1.0 { continue }
            let q = soft(&b[0], ((i % *w) as f32 - 0.5) / 2.0, ((i / *w) as f32 - 0.5) / 2.0);
            if q[3] > 0.0 { let k = (1.0 - p[3]) / q[3]; for c in 0..3 { p[c] += q[c] * k } p[3] = 1.0 }
        }
    }
    let mut out = all.to_vec();
    for (i, (p, o)) in out.chunks_exact_mut(4).zip(over.chunks_exact(4)).enumerate() {
        if o[3] < 4 { continue }
        let q = soft(&levels[0], ((i % w) as f32 + 0.5) / Q as f32 - 0.5, ((i / w) as f32 + 0.5) / Q as f32 - 0.5);
        let k = ((o[3] as f32 - free as f32) / 28.0).clamp(0.0, 1.0);
        for c in 0..3 { p[c] = mix(under(p, o, c), q[c], k) as u8 }
    }
    out
}
/// Where the front begins: the highest place, 0..1, at which it stands in the middle of the picture. For things that place themselves.
pub fn summit(over: &[u8], w: usize) -> f32 { let h = over.len() / 4 / w; (0..h).find(|y| (w / 4..w * 3 / 4).any(|x| over[(y * w + x) * 4 + 3] > 128)).unwrap_or(0) as f32 / h.max(1) as f32 }

#[cfg(test)]
mod tests {
    use super::*;
    fn moon() -> Sheet { Sheet { w: 16, h: 16, n: 1, data: vec![200; 256] } }
    fn photo(w: usize, h: usize) -> (Vec<u8>, Photo) {
        let pic = Sheet { w, h, n: 4, data: (0..w * h).flat_map(|i| if i / w < h / 2 { [230, 160, 90, 255] } else { [30, 60, 120, 255] }).collect() };
        (pic.data.clone(), Photo::new(pic, Sheet { w, h, n: 1, data: (0..w * h).map(|i| if i / w < h / 2 { 0 } else { 255 }).collect() }))
    }
    fn draw(s: &'static Scene, l: &Look, w: usize, h: usize) -> (Vec<u8>, Vec<u8>) {
        let ((mut a, p), mut o) = (photo(w, h), vec![0; w * h * 4]);
        Bake::new(s, l, (s.paint == Paint::Photo).then_some(&p), Some(&moon()), (w, h), (0, 0, w, h), 0.5, true).draw(0, &mut a, &mut o, false);
        (a, o)
    }
    #[test]
    fn every_background_is_whole() {
        assert_eq!(SCENES.len(), 51);
        for (i, s) in SCENES.iter().enumerate() {
            assert!(SCENES[..i].iter().all(|o| o.id != s.id) && face(s.font).id == s.font, "{}", s.id);
            for k in s.skies { assert_eq!(sky(k).id, *k) }
            // It comes inside its own limits.
            let (g, l) = (s.go(), s.look());
            assert_eq!(s.tame(&l), l, "{}", s.id);
            assert!(g.x.0 <= s.x && s.x <= g.x.1 && g.y.0 <= s.y && s.y <= g.y.1 && g.s.0 <= s.s && s.s <= g.s.1, "{}", s.id);
            assert_eq!(s.desk().get(0).unwrap().at, Some((s.x, s.y, s.s)));
        }
    }
    #[test]
    fn a_picture_of_the_user_goes_like_the_others() {
        let at = crate::front::Place { x: 0.42, y: 0.5, s: 0.5, cut: 0.3, light: 0.8 };
        let s = adopt(901, &at);
        assert!(scene("my901") == Some(s) && adopt(901, &at).id == "my901" && s.look().near == 0.3 && s.ink("own") == 0x222834);
        assert!(adopt(902, &at) != s && mine()[0].id == "my902");
        let mut l = s.look(); (l.near, l.haze) = (0.62, 0.5);
        assert_eq!(Look::read(&l.write(), s), l);
        // Written before there was such a number.
        let old = l.write(); assert_eq!(Look::read(old.rsplit_once(' ').unwrap().0, s).near, 0.3);
        // Mist lies on what is far, not on what is near and not on the furthest.
        let (pic, p) = photo(60, 40); let deep = Sheet { w: 1, h: 4, n: 1, data: vec![0, 60, 60, 255] };
        let p = Photo::with(p.plate, p.mask, deep, &Sheet { w: 60, h: 40, n: 4, data: pic.clone() });
        let go = |l: &Look| { let (mut a, mut o) = (pic.clone(), vec![0; pic.len()]); Bake::new(s, l, Some(&p), None, (60, 40), (0, 0, 60, 40), 0.5, false).draw(0, &mut a, &mut o, false); (a, o) };
        let (clear, misty) = (go(&Look { haze: 0.0, ..l }), go(&l));
        let at = |v: &[u8], y: usize| v[(y * 60 + 30) * 4 + 2] as i32;
        assert!(at(&misty.0, 15) > at(&clear.0, 15) + 8 && at(&misty.0, 0) - at(&clear.0, 0) < 4 && at(&misty.0, 39) - at(&clear.0, 39) < 4);
        assert!(misty.1[3] == 0 && misty.1[(39 * 60 + 30) * 4 + 3] == 255);
        forget("my901"); assert!(scene("my901").is_none()); forget("my902");
    }
    /// One of the user's list is a background of its own: it looks as the one it was made of, and goes its own way.
    #[test]
    fn the_list_of_the_user() {
        let dawn = scene("dawn").unwrap();
        let (a, b) = (copy(911, Of::Ours(dawn)), copy(912, Of::Ours(dawn)));
        keep(a); keep(b); keep(a);
        assert_eq!(kept().iter().map(|s| s.id).filter(|i| i.starts_with("my91")).collect::<Vec<_>>(), ["my911", "my912"]);
        assert!(scene("my911") == Some(a) && a != b && a != dawn && a.is_kept() && !dawn.is_kept());
        assert_eq!((a.photo(), dawn.photo(), a.look(), a.desk().write()), ("dawn", "dawn", dawn.look(), dawn.desk().write()));
        // One made of one of the list has the same photo, and not a copy of a copy.
        assert_eq!(copy(913, Of::Ours(a)).photo(), "dawn");
        assert_eq!(copy(914, Of::Ours(scene("hours").unwrap())).photos(), scene("hours").unwrap().photos());
        let own = copy(915, Of::Own(&crate::front::Place { x: 0.4, y: 0.4, s: 0.4, cut: 0.5, light: 0.5 }));
        assert!(own.photo() == "my915" && own.group == Group::Mine);
        assert!(!mine().contains(&a), "it is in the list and not among the pictures");
        forget("my911"); forget("my912"); assert!(scene("my911").is_none());
    }
    #[test]
    fn a_picture_goes_through_the_day() {
        let s = scene("hours").unwrap();
        assert_eq!((between(0.0), between(1.0), between(1.5), between(2.0)), ((0, 1, 0.0), (0, 1, 1.0), (1, 2, 0.5), (1, 2, 1.0)));
        let (mut a, b) = ([0u8, 100, 255], [255u8, 200, 255]);
        blend(&mut a, &b, 0.5); assert_eq!(a, [128, 150, 255]);
        blend(&mut a, &b, 1.0); assert_eq!(a, b);
        // The letters change with it, but not those with a colour of their own, and not when that is not wanted.
        let (mut d, mut l) = (s.desk(), s.look());
        d.els[1].color = 0x123456;
        let c = |l: &Look, d: &Desk| { let w = s.worn(l, d); (w.els[0].color, w.els[1].color) };
        assert_eq!([0.0, 1.0, 2.0].map(|day| c(&Look { day, ..l }, &d)), [(0xe2ecff, 0x123456), (0xfff4e6, 0x123456), (0xfffefd, 0x123456)]);
        l.lit = false;
        assert_eq!(c(&l, &d), (0xfff4e6, 0x123456));
        assert_eq!(Look::read(&l.write(), s), l);
        assert_eq!(Look::read(&Look { lit: true, day: 1.3, ..l }.write(), s), Look { lit: true, ..l });
        assert_eq!(s.photos(), DAY); assert_eq!(scene("dune").unwrap().photos(), ["dune"]);
    }
    #[test]
    fn luck_never_leaves_the_limits() {
        let mut n = 7u32;
        let mut r = || { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 8) as f32 / 16777216.0 };
        for s in SCENES { for _ in 0..200 {
            let (l, at) = s.luck(&s.look(), &mut r);
            assert_eq!(s.tame(&l), l);
            let g = s.go();
            assert!(at.0 >= g.x.0 - 1e-4 && at.0 <= g.x.1 + 1e-4 && at.1 >= g.y.0 - 1e-4 && at.1 <= g.y.1 + 1e-4 && at.2 <= g.s.1 + 1e-4, "{} {at:?}", s.id);
        } }
    }
    #[test]
    fn a_look_survives_saving_and_damage() {
        let s = scene("hills").unwrap();
        let mut l = s.under(&s.look(), "hPlum");
        (l.mx, l.haze, l.depth, l.seed) = (0.25, 0.5, 3, 77);
        assert_eq!(Look::read(&format!("clock 0 tall\n{}", l.write()), s), l);
        assert_eq!(Look::read("", s), s.look());
        let odd = Look::read("look nosuch NaN 9 -4 7 1 99 -5 nan 1 1 1 200 0", s);
        assert_eq!(s.tame(&odd), odd);
        assert_eq!(odd.sky, "hDawn");
        // A look of one background read for another keeps to the other's limits.
        let d = scene("dune").unwrap();
        assert_eq!(Look::read(&l.write(), d).sky, "own");
    }
    #[test]
    fn the_original_photo_stays_as_it_was() {
        let (a, o) = draw(scene("dune").unwrap(), &scene("dune").unwrap().look(), 64, 36);
        assert!(a[0].abs_diff(230) < 2 && a[2].abs_diff(90) < 2, "{:?}", &a[..4]);
        assert!(o[3] < 90 && o[(35 * 64 + 5) * 4 + 3] == 255);
    }
    #[test]
    fn letters_go_behind_the_front_and_fill_the_free_part() {
        for s in SCENES {
            let (a, o) = draw(s, &s.look(), 160, 90);
            let free = o.chunks_exact(4).filter(|p| p[3] < 90).count();
            assert!(free > 160 * 90 / 8, "{}: {free}", s.id);
            let mut b = a.clone();
            letters(&mut b, &o, &vec![255; 160 * 90], [1.0, 0.0, 1.0], 1.0);
            // Where all is covered nothing may change; where nothing is, only the letter is left.
            for ((a, b), o) in a.chunks_exact(4).zip(b.chunks_exact(4)).zip(o.chunks_exact(4)) {
                if o[3] == 255 { assert!((0..3).all(|k| a[k].abs_diff(b[k]) < 4), "{} {a:?} {b:?}", s.id) }
                if o[3] == 0 { assert_eq!((b[0], b[1], b[2]), (255, 0, 255), "{}", s.id) }
            }
            let mut same = a.clone();
            letters(&mut same, &o, &vec![0; 160 * 90], [1.0; 3], 1.0);
            assert_eq!(same, a);
        }
    }
    #[test]
    fn a_window_shows_the_same_as_the_whole() {
        for id in ["hills", "sea", "silk"] {
            let s = scene(id).unwrap();
            let (a, _) = draw(s, &s.look(), 200, 112);
            let (mut p, mut o) = (vec![0; 50 * 30 * 4], vec![0; 50 * 30 * 4]);
            Bake::new(s, &s.look(), None, Some(&moon()), (200, 112), (60, 20, 50, 30), 0.5, true).draw(0, &mut p, &mut o, false);
            let off = (0..50 * 30).filter(|i| { let j = (20 + i / 50) * 200 + 60 + i % 50; (0..3).any(|k| p[i * 4 + k].abs_diff(a[j * 4 + k]) > 3) }).count();
            assert!(off < 60, "{id}: {off}");
        }
    }
    #[test]
    fn twice_as_large_is_the_same_picture() {
        let p: Vec<u8> = (0..6 * 4).flat_map(|i| [(i % 6 * 40) as u8, (i / 6 * 60) as u8, 7, 255]).collect();
        let mut o = vec![0; 13 * 9 * 4];
        double(&p, 6, 4, &mut o, 13);
        assert_eq!((o[0], o[2], o[3]), (0, 7, 255));
        assert_eq!((o[6 * 4], o[(8 * 13 + 12) * 4]), (110, 200));
        assert!(o.chunks_exact(13 * 4).all(|r| r.chunks_exact(4).zip(r.chunks_exact(4).skip(1)).all(|(a, b)| a[0] <= b[0])));
    }
    #[test]
    fn the_back_is_filled_from_its_surroundings() {
        let (w, h) = (80, 40);
        let all: Vec<u8> = (0..w * h).flat_map(|i| if (10..20).contains(&(i % w)) { [0, 0, 0, 255] } else { [100, 150, 200, 255] }).collect();
        let over: Vec<u8> = (0..w * h).flat_map(|i| [0, 0, 0, if (10..20).contains(&(i % w)) { 255 } else { 0 }]).collect();
        let b = behind(&all, &over, w, h, false);
        assert!(b.chunks_exact(4).all(|p| p[0].abs_diff(100) < 4 && p[1].abs_diff(150) < 4 && p[2].abs_diff(200) < 4));
        // Light on the letters, half as strong as they are: what is behind it is known, line for line.
        let line = |i: usize| if i % w % 4 == 0 { 40u8 } else { 120 };
        let all: Vec<u8> = (0..w * h).flat_map(|i| [line(i) / 2 + 60, 30, 0, 255]).collect();
        let over: Vec<u8> = (0..w * h).flat_map(|_| [60, 0, 0, 128]).collect();
        let b = behind(&all, &over, w, h, true);
        assert!(b.chunks_exact(4).enumerate().all(|(i, p)| p[0].abs_diff(line(i)) < 3 && p[1].abs_diff(60) < 3));
    }
}
