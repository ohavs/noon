//! What a category of the settings is about, above its switches: that very page of the island, drawn by the island's own hand with things made up for it. Its parts can be pressed, and what was turned off stays faintly in its place.
//! It is there only while it is seen.
use crate::app::Settings;
use crate::gfx::*;
use crate::prefs::{Facts, Want};
use crate::view::{self, Act, Data, Hit};
use crate::{picture, shot};
use noon::model::*;
use noon::motion::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::core::Result;

const DARK: Rgba = hex(0x090b0e, 1.0);
const SUN: Rgba = hex(0xff9a62, 1.0);
const GREEN: Rgba = hex(0x5fd08a, 1.0);
const GREY: Rgba = hex(0x8b9099, 1.0);
/// The line below the picture: what to do with it, and the other pictures of the category.
pub const UNDER: f32 = 42.0;
/// Room for the shadow beside the island and below it, in its own units.
const EDGE: f32 = 34.0;
const LOW: f32 = 62.0;

/// Where a part is: a box in the island as it is in Hebrew, turned round for English; what the island itself has to press there; or all of it.
#[derive(Clone, Copy)]
enum Place { Box(f32, f32, f32, f32), Press(Act), All }
/// What covers a part that is off.
#[derive(Clone, Copy, PartialEq)]
enum Veil { Dark, Light, /// Nothing: it is there all the same.
    Bare }
/// A part of the picture that is one of the settings below it. `of`: every press that is about it there; `go`: what a press here does.
pub struct Spot { of: Vec<Want>, go: Want, at: Place, round: f32, on: Option<bool>, say: String, veil: Veil, far: bool }
impl Spot {
    /// Its dot is where reading begins, because at the other end there is one already.
    fn far(mut self) -> Self { self.far = true; self }
    pub fn is(&self, w: &Want) -> bool { self.of.contains(w) || self.go == *w }
    fn bare(mut self) -> Self { self.veil = Veil::Bare; self }
    fn light(mut self) -> Self { self.veil = Veil::Light; self }
    fn also(mut self, of: &[Want]) -> Self { self.of.extend_from_slice(of); self }
}
/// One picture of a category: its name on the button for it, which of the things made up it shows, and its parts.
pub struct Look { pub title: &'static str, name: &'static str, spots: Vec<Spot> }
impl Look {
    /// What a press on one of its parts does.
    pub fn at(&self, i: usize) -> Option<Want> { self.spots.get(i.min(self.spots.len().saturating_sub(1))).map(|s| s.go) }
}

/// Which categories have pictures of the island.
pub fn has(page: usize) -> bool { !matches!(page, 1 | 16 | 18 | 20) && page < 21 }
/// The alerts, as they stand in their page: their switch, and what shows them.
pub const ALERTS: [(Want, &str, &str, &str); 10] = [(Want::Volume, "ווליום", "Volume", "h_vol"), (Want::Song, "שיר חדש", "New song", "c_song"), (Want::Keys, "שפת מקלדת", "Keyboard language", "h_lang"), (Want::Power, "טעינה וסוללה", "Battery", "h_chg"), (Want::Caps, "Caps Lock", "Caps Lock", "h_caps"), (Want::Num, "Num Lock", "Num Lock", "h_num"), (Want::Blue, "Bluetooth", "Bluetooth", "b_on"), (Want::Light, "בהירות", "Brightness", "h_light"), (Want::Mic, "מיקרופון", "Microphone", "h_mic"), (Want::Uses, "מצלמה בשימוש", "Camera in use", "h_cam")];
fn alert(s: &Settings, i: usize) -> bool { [s.volume, s.song, s.lang, s.power, s.caps, s.num, s.blue, s.light, s.mic, s.uses][i] }

/// How large the island is with it, for the height that a category needs from the start.
fn size(name: &str) -> (f32, f32) {
    match name {
        "home" => (650.0, 226.0), "d_cal" => (690.0, 306.0), "d_heb" => (742.0, 342.0), "d_week" | "d_heb_week" => (760.0, 342.0), "d_todo" => (600.0, 340.0), "d_sky" => (650.0, 308.0),
        "c_two" => (660.0, 388.0), "k_shelf" | "k_list" => (620.0, 252.0), "v_pic" | "v_turn" | "v_phone" => (700.0, 346.0), "k_clip" => (620.0, 288.0), "k_mix" => (620.0, 242.0), "u_hue" => (430.0, 211.0),
        "n_notes" => (640.0, 318.0), "p_ready" => (620.0, 250.0), "f_word" => (620.0, 344.0), "f_sum" => (620.0, 128.0), "y_time" | "y_load" => (690.0, 292.0), "z_both" => (680.0, 324.0),
        "h_shot" | "h_shots" => (510.0, 104.0), "t_long" | "t_code" => (470.0, 88.0), _ => (520.0, 82.0),
    }
}
/// How much smaller than on the screen it is drawn. Small ones are as large as they are there.
fn fit((w, h): (f32, f32), (wide, high): (f32, f32)) -> f32 { ((wide - 16.0) / w).min((high - 12.0) / h).min(if h < 112.0 { 1.0 } else { 0.86 }) }
/// How high the picture of a category is, in a page this wide.
pub fn high(page: usize, wide: f32, big: bool, looks: &[Look]) -> f32 {
    let most = if big { 330.0 } else { 250.0 };
    match page {
        17 => { let u = grid(wide, most); u * 2.0 + 33.0 }
        2 => 226.0 * fit(size("home"), (wide, most)) + 14.0,
        7 => 148.0,
        // It is as high with one look of the calendar as with the other, so that nothing below it moves.
        4 => ["d_cal", "d_heb", "d_week"].map(|n| { let s = size(n); s.1 * fit(s, (wide, most)) }).into_iter().fold(0.0, f32::max) + 14.0,
        _ => { let h = looks.iter().map(|l| { let s = size(l.name); s.1 * fit(s, (wide, most)) }).fold(0.0, f32::max); (h + if h < 120.0 { 44.0 } else { 14.0 }).max(110.0) }
    }
}
/// How large a widget is, four beside each other in two lines.
fn grid(wide: f32, most: f32) -> f32 { ((wide - 51.0) / 4.0).min((most - 33.0) / 2.0) }

struct Hand<'a> { f: &'a Facts, s: &'a Settings, he: bool }
impl Hand<'_> {
    fn t(&self, he: &'static str, en: &'static str) -> &'static str { if self.he { he } else { en } }
    fn say(&self, name: &str, on: bool) -> String { format!("{name}: {}", if on { self.t("דולק", "on") } else { self.t("כבוי", "off") }) }
    fn sw(&self, go: Want, on: bool, at: Place, round: f32, name: &str) -> Spot { Spot { of: vec![go], go, at, round, on: Some(on), say: self.say(name, on), veil: Veil::Dark, far: false } }
    /// One of a few: a press takes the next one.
    fn pk(&self, of: &[(&str, Want, bool)], at: Place, round: f32, name: &str) -> Spot {
        let i = of.iter().position(|o| o.2).unwrap_or(0);
        Spot { of: of.iter().map(|o| o.1).collect(), go: of[(i + 1) % of.len()].1, at, round, on: None, say: format!("{name}: {}", of[i].0), veil: Veil::Dark, far: false }
    }
    /// All of it is one switch. It may need others, that are turned on first.
    fn whole(&self, of: &[(Want, bool)], name: &str) -> Spot { let on = of.iter().all(|o| o.1); self.sw(of.iter().find(|o| !o.1).or(of.last()).unwrap().0, on, Place::All, 0.0, name).also(&[of.last().unwrap().0]) }
    fn tab(&self, p: Page, go: Want, name: &str) -> Spot { self.sw(go, true, Place::Press(Act::Go(p)), 99.0, name) }
    /// A page that can be left out: the sign with its name is the switch for it, and while it is off, all of it.
    fn page(&self, title: &'static str, name: &'static str, p: Page, tab: (Want, bool, &str), spots: Vec<Spot>) -> Look {
        let spots = if tab.1 { std::iter::once(self.tab(p, tab.0, tab.2)).chain(spots).collect() } else { vec![self.whole(&[(tab.0, false)], tab.2)] };
        Look { title, name, spots }
    }
    fn one(&self, title: &'static str, name: &'static str, spot: Spot) -> Look { Look { title, name, spots: vec![spot] } }
}

/// The pictures of a category.
pub fn looks(page: usize, f: &Facts, nth: usize) -> Vec<Look> {
    use Place::*;
    let h = Hand { f, s: &f.set, he: f.set.rtl };
    let (s, t) = (h.s, |a, b| h.t(a, b));
    match page {
        0 => {
            let lang = h.pk(&[("עברית", Want::Lang(true), s.rtl), ("English", Want::Lang(false), !s.rtl)], Press(Act::Go(Page::Home)), 99.0, t("שפה", "Language"));
            let mut all = vec![h.one(t("הבית", "Home"), "home", lang)];
            if h.f.updates { all.push(h.one(t("עדכון", "Update"), "h_update", h.whole(&[(Want::Auto, s.auto)], t("עדכון אוטומטי", "Update by itself")))) }
            all
        }
        2 => vec![Look { title: "", name: "home", spots: vec![] }],
        3 => {
            let names = |t: &Tile| match t { Tile::Song => h.t("השיר", "The song"), Tile::Date => h.t("תאריך", "The date"), Tile::Next => h.t("פגישות", "Meetings"), Tile::Todo => h.t("משימות", "Tasks"), Tile::Sky => h.t("מזג אוויר", "Weather"), Tile::Volume => h.t("ווליום", "Volume") };
            let wide = s.tiles.wide();
            let spots = s.tiles.all().iter().enumerate().map(|(i, k)| { let (a, w) = s.tiles.place(i); Spot { of: vec![Want::Tile(TILES.iter().position(|t| t == k).unwrap_or(0) as u8)], go: Want::Swap(i as u8), at: Box(wide - a - w, 54.0, w, 154.0), round: 20.0, on: None, say: format!("{}: {}", h.t("האריח", "The tile"), names(k)), veil: Veil::Dark, far: false } });
            vec![Look { title: "", name: "home", spots: spots.collect() }]
        }
        4 => {
            let tab = (Want::Cal, s.cal, t("יומן באי", "Calendar on the island"));
            let look = |at| h.pk(&[(h.t("חודש ויום", "Month and day"), Want::Week(false), !s.week), (h.t("שבוע", "Week"), Want::Week(true), s.week)], at, 99.0, h.t("איך היומן נראה", "How it looks"));
            let (week, heb, meet) = (look(Press(Act::Week)), t("תאריך עברי וחגים", "Hebrew dates and feasts"), t("התראה לפני פגישה", "A word before a meeting"));
            let spots = match (s.week, s.heb) {
                (true, true) => vec![week, h.sw(Want::Heb, true, Box(15.0, 78.0, 730.0, 19.0), 8.0, heb)],
                (true, false) => vec![week, h.sw(Want::Heb, false, Box(15.0, 60.0, 730.0, 19.0), 8.0, heb)],
                (_, false) => vec![week, h.sw(Want::Heb, false, Box(436.0, 52.0, 236.0, 186.0), 14.0, heb).light(), h.sw(Want::Meet, s.meet, Box(18.0, 144.0, 398.0, 51.0), 14.0, meet).bare()],
                _ => { let mut v = vec![week, h.sw(Want::Heb, true, Box(432.0, 54.0, 290.0, 226.0), 14.0, heb), h.sw(Want::Meet, s.meet, Box(18.0, 163.0, 391.0, 52.0), 14.0, meet).bare()]; v.push(h.sw(Want::Rests, s.rests, Box(162.0, 268.0, 247.0, 59.0), 14.0, h.t("כניסת שבת ויציאתה", "When Shabbat begins and ends"))); v }
            };
            vec![
                h.page(t("היומן", "The page"), match (s.week, s.heb) { (true, true) => "d_heb_week", (true, false) => "d_week", (false, true) => "d_heb", _ => "d_cal" }, Page::Cal, tab, spots),
                h.one(t("לפני פגישה", "Before a meeting"), "h_meet", h.whole(&[(Want::Cal, s.cal), (Want::Meet, s.meet)], t("התראה 5 דקות לפני", "A word 5 minutes before"))),
                h.one(t("לפני שבת", "Before Shabbat"), "h_eve", h.whole(&[(Want::Cal, s.cal), (Want::Heb, s.heb), (Want::Rests, s.rests), (Want::Eve, s.eve)], t("הודעה חצי שעה לפני", "A word half an hour before"))),
            ]
        }
        5 => vec![
            h.page(t("משימות", "Tasks"), "d_todo", Page::Todo, (Want::Todo, s.todo, t("משימות באי", "Tasks on the island")), vec![h.sw(Want::TodoKey, s.todo_key, Box(17.0, 54.0, 566.0, 42.0), 14.0, t("קיצור Ctrl+Alt+T", "Shortcut Ctrl+Alt+T")).bare(), h.sw(Want::Mind, s.mind, Box(54.0, 136.0, 106.0, 28.0), 99.0, t("תזכורת יורדת מהאי", "Reminders come down")).bare()]),
            h.one(t("תזכורת", "Reminder"), "h_mind", h.whole(&[(Want::Todo, s.todo), (Want::Mind, s.mind)], t("תזכורת יורדת מהאי", "Reminders come down"))),
            h.page(t("מזג אוויר", "Weather"), "d_sky", Page::Sky, (Want::Sky, s.sky, t("מזג אוויר באי", "Weather on the island")), vec![h.sw(Want::Wet, s.wet, Box(98.0, 90.0, 60.0, 30.0), 99.0, t("התראה לפני גשם", "A word before it rains")).bare()]),
            h.one(t("גשם", "Rain"), "h_wet", h.whole(&[(Want::Sky, s.sky), (Want::Wet, s.wet)], t("התראה לפני גשם", "A word before it rains"))),
        ],
        6 => {
            // The two ways it looks are of different sizes, and without the equalizer all is lower.
            let (bars, tape) = (s.bars < 3, s.tape);
            let low = if bars { 0.0 } else { 62.0 };
            let looks = h.pk(&[(t("עטיפה", "Cover"), Want::Tape(false), !tape), (t("קסטה", "Cassette"), Want::Tape(true), tape)], if tape { Box(353.0, 60.0, 290.0, 186.0) } else { Box(299.0, 60.0, 151.0, 150.0) }, if tape { 16.0 } else { 30.0 }, t("מראה הנגן", "How it looks"));
            let eq = [t("פסים", "Bars"), t("גל", "Wave"), t("נקודות", "Dots"), t("כבוי", "Off")];
            let mut spots = vec![looks];
            let y = if tape { 252.0 } else { 222.0 };
            let mut e = h.pk(&[0u8, 1, 2, 3].map(|n| (eq[n as usize], Want::Bars(n), s.bars == n)), if tape { Box(14.0, y, 632.0, if bars { 72.0 } else { 14.0 }) } else { Box(16.0, y, 438.0, if bars { 68.0 } else { 14.0 }) }, 14.0, t("אקולייזר", "Equalizer"));
            if !bars { e.on = Some(false) }
            spots.push(e);
            let row = if tape { (14.0, 328.0, 632.0, 50.0) } else { (14.0, 296.0, 441.0, 49.0) };
            if s.many {
                spots.push(h.sw(Want::Many, true, Box(row.0, row.1 - low, row.2, row.3), 14.0, t("כמה נגנים במקביל", "Several players")).far());
                spots.push(h.sw(Want::Alone, s.alone, Box(row.0 + 6.0, row.1 - low + 9.0, 32.0, 32.0), 99.0, t("רק אחד מנגן", "Only one plays")).bare());
            } else { spots.push(h.sw(Want::Many, false, Box(row.0, row.1 - low - 62.0, row.2, 40.0), 14.0, t("כמה נגנים במקביל", "Several players"))) }
            vec![Look { title: "", name: "c_two", spots }]
        }
        7 => { let (want, he, en, name) = ALERTS[nth]; vec![Look { title: "", name, spots: vec![h.whole(&[(want, alert(s, nth))], h.t(he, en))] }] }
        8 => {
            let tab = (Want::Toasts, s.toasts, t("הודעות באי", "Messages on the island"));
            let all = |spots| if s.toasts { spots } else { vec![h.whole(&[(tab.0, false)], tab.2)] };
            let mut first = vec![];
            if let Some((name, on)) = f.writers.first() { first.push(h.sw(Want::Writer(0), *on, if s.veil { Box(297.0, 13.0, 46.0, 46.0) } else { Box(406.0, 20.0, 48.0, 48.0) }, 14.0, &format!("{} \u{2068}{name}\u{2069}", h.t("הודעות של", "Messages of")))) }
            let mut who = h.sw(Want::Veil, s.veil, if s.veil { Box(195.0, 12.0, 92.0, 48.0) } else { Box(59.0, 12.0, 338.0, 62.0) }, 14.0, t("רק מי כתב, בלי התוכן", "Only who wrote, not what")).bare();
            if !s.veil { who.on = None; who.say = t("התוכן מוצג. לחיצה מסתירה אותו", "What was written shows. Press to hide it").into() }
            first.push(who);
            vec![Look { title: t("הודעה", "A message"), name: if s.veil { "t_veil" } else { "t_long" }, spots: all(first) }, Look { title: t("קוד כניסה", "A code"), name: "t_code", spots: all(vec![]) }]
        }
        9 => vec![
            Look { title: t("אחרי צילום", "After one"), name: "h_shot", spots: vec![h.sw(Want::ShotFile, s.shot_file, Press(Act::Keep), 99.0, t("שמירה גם כקובץ", "Also save as a file")).bare(), h.sw(Want::Shots, s.shots, Press(Act::Shot(0)), 14.0, t("גם צילומים של Windows", "Screenshots of Windows too")).bare()] },
            h.one(t("בחירת אזור", "Choosing"), "h_pick", h.whole(&[(Want::ShotKey, s.shot_key)], t("קיצור Ctrl+Alt+S", "Shortcut Ctrl+Alt+S"))),
            h.one(t("כמה צילומים", "Several"), "h_shots", h.sw(Want::Shots, s.shots, All, 0.0, t("גם צילומים של Windows", "Screenshots of Windows too")).bare()),
        ],
        10 => {
            let files = h.pk(&[(t("כרטיסים", "Cards"), Want::List(false), !s.list), (t("רשימה", "List"), Want::List(true), s.list)], if s.list { Box(16.0, 52.0, 588.0, 184.0) } else { Box(165.0, 52.0, 440.0, 107.0) }, 16.0, t("איך הקבצים נראים", "How the files look"));
            let phone = |at, r| h.sw(Want::Phone, s.phone, at, r, h.t("לטלפון ובחזרה", "To the phone and back"));
            let look = (Want::Peek, s.peek, t("הצצה בלחיצה", "A look with one press"));
            vec![
                h.page(t("המדף", "The shelf"), if s.list { "k_list" } else { "k_shelf" }, Page::Shelf, (Want::Shelf, s.shelf, t("מדף קבצים", "File shelf")), vec![files, phone(Press(Act::Phone), 99.0)]),
                Look { title: t("הצצה", "A look"), name: "v_pic", spots: if s.shelf && s.peek { vec![h.sw(look.0, true, Box(252.0, 71.0, 430.0, 243.0), 18.0, look.2), h.sw(Want::Turn, s.turn, Press(Act::Side(1)), 14.0, t("המרה לסוג אחר", "Turn it into another kind")), phone(Press(Act::Side(2)), 14.0)] } else { vec![h.whole(&[(Want::Shelf, s.shelf), (look.0, s.peek)], look.2)] } },
                h.one(t("המרה", "Another kind"), "v_turn", h.whole(&[(Want::Shelf, s.shelf), (Want::Peek, s.peek), (Want::Turn, s.turn)], t("המרה לסוג אחר", "Turn it into another kind"))),
                h.one(t("לטלפון", "To the phone"), "v_phone", h.whole(&[(Want::Shelf, s.shelf), (Want::Phone, s.phone)], t("לטלפון ובחזרה", "To the phone and back"))),
            ]
        }
        11 => vec![
            h.page(t("העתקות", "Copied"), "k_clip", Page::Clips, (Want::Clips, s.clips, t("היסטוריית העתקות", "Copy history")), vec![h.sw(Want::ClipsStay, s.clips_stay, Box(16.0, 54.0, 588.0, 218.0), 18.0, t("נשארת גם אחרי כיבוי", "Stays after a restart")).bare()]),
            h.one(t("צליל", "Sound"), "k_mix", h.whole(&[(Want::Mixer, s.mixer)], t("צליל לכל תוכנה", "Sound of each program"))),
            h.one(t("צבע מהמסך", "Colour"), "u_hue", h.whole(&[(Want::HueKey, s.hue_key)], t("צבע מהמסך", "Colour from the screen"))),
        ],
        12 => vec![
            h.page(t("פתקים", "Notes"), "n_notes", Page::Notes, (Want::Notes, s.notes, t("פתקים", "Notes")), vec![h.sw(Want::NoteKey, s.note_key, Press(Act::Fresh), 99.0, t("קיצור Ctrl+Alt+N", "Shortcut Ctrl+Alt+N")).bare()]),
            h.page(t("הקראה", "Reading out"), "p_ready", Page::Read, (Want::Prompt, s.prompt, t("טלפרומפטר", "Teleprompter")), vec![h.sw(Want::Unseen, s.unseen, Box(16.0, 10.0, 64.0, 29.0), 99.0, t("לא נראה בשיתוף מסך", "Not seen when you share the screen")).bare(), h.sw(Want::PromptKey, s.prompt_key, Press(Act::Read), 99.0, t("קיצור Ctrl+Alt+R", "Shortcut Ctrl+Alt+R")).bare()]),
        ],
        13 => {
            let line = |n: u8, y: f32, tall: f32, name| h.sw(Want::Seek(n), s.seeks[n as usize], Box(9.0, y, 602.0, tall), 14.0, name);
            let tab = |spots| if s.find { std::iter::once(h.sw(Want::Find, true, Box(506.0, 14.0, 100.0, 40.0), 14.0, h.t("חיפוש והפעלה", "Search and start"))).chain(spots).collect() } else { vec![h.whole(&[(Want::Find, false)], h.t("חיפוש והפעלה", "Search and start"))] };
            vec![
                Look { title: t("חיפוש", "Search"), name: "f_word", spots: tab(vec![line(0, 62.0, 51.0, t("תוכנות", "Programs")), line(4, 117.0, 50.0, t("פעולות של Noon", "What Noon does")), line(2, 171.0, 104.0, t("הגדרות Windows", "Windows settings")), line(1, 279.0, 48.0, t("קבצים", "Files"))]) },
                Look { title: t("חישוב", "A sum"), name: "f_sum", spots: tab(vec![line(3, 62.0, 51.0, t("חישובים והמרות", "Sums and units"))]) },
            ]
        }
        14 => {
            let mut rest = h.pk(&[(t("כבוי", "Off"), Want::Breaks(0), s.breaks == 0), (t("45 דק׳", "45 min"), Want::Breaks(45), s.breaks == 45), (t("שעה", "1 hour"), Want::Breaks(60), s.breaks == 60), (t("שעה וחצי", "1½ hours"), Want::Breaks(90), s.breaks == 90)], All, 0.0, t("תזכורת להפסקה", "A word about a rest"));
            rest.on = Some(s.breaks > 0);
            vec![h.one(t("זמן מסך", "Screen time"), "y_time", h.whole(&[(Want::Screen, s.screen)], t("כמה זמן בכל תוכנה", "How long in each program"))), h.one(t("המחשב", "The computer"), "y_load", h.whole(&[(Want::Gauge, s.gauge)], t("עומס המחשב", "The load of the computer"))), h.one(t("הפסקה", "A rest"), "h_tired", rest)]
        }
        15 => vec![
            Look { title: t("העמוד", "The page"), name: "z_both", spots: vec![h.sw(Want::Water, s.water, Box(450.0, 52.0, 213.0, 254.0), 20.0, t("כוסות מים", "Cups of water")), h.sw(Want::Money, s.money, Box(17.0, 52.0, 421.0, 254.0), 20.0, t("רישום הוצאות", "Expenses"))] },
            h.one(t("תזכורת", "A word"), "h_drink", h.whole(&[(Want::Water, s.water), (Want::Drink, s.drink)], t("תזכורת עדינה לשתות", "A gentle word to drink"))),
        ],
        17 => vec![Look { title: "", name: "", spots: noon::widget::KINDS.iter().enumerate().map(|(i, k)| { let on = s.wall && f.cells[i]; h.sw(Want::Cell(i as u8), on, All, 0.0, k.name(h.he)) }).collect() }],
        19 => vec![h.one("", "h_game", h.whole(&[(Want::Games, s.game)], t("לבד, כשמשחק נפתח", "By itself, when a game opens")))],
        _ => vec![],
    }
}
/// What to do with the picture.
pub fn hint(page: usize, f: &Facts, nth: usize) -> String {
    let t = |a: &'static str, b: &'static str| if f.set.rtl { a } else { b };
    match page {
        2 if f.set.click => t("לוחצים על האי והוא נפתח, כמו באמת", "Press the island and it opens, as it really does").into(),
        2 => t("מצביעים על האי והוא נפתח, כמו באמת", "Point at the island and it opens, as it really does").into(),
        3 => t("גוררים סמל כדי לסדר, לוחצים כדי להסתיר", "Drag a sign to arrange, press to hide").into(),
        7 => format!("{}{}, {}", t("\u{200f}", ""), t(ALERTS[nth].1, ALERTS[nth].2), if f.set.rtl { format!("\u{200f}{} מתוך {}", nth + 1, ALERTS.len()) } else { format!("{} of {}", nth + 1, ALERTS.len()) }),
        17 => t("לוחצים על ווידג׳ט כדי להוסיף או להוריד", "Press a widget to add it or take it away").into(),
        _ => t("לוחצים על התמונה כדי לשנות", "Press the picture to change it").into(),
    }
}

/// What a picture was drawn from. The same again needs no new one.
#[derive(Clone, PartialEq)]
struct Key { name: &'static str, he: bool, k: f32, tape: bool, bars: u8, many: bool, tiles: Tiles, order: Order, writer: String }
/// The island as it was drawn: how large it is in its own units, and what it had to press, from its own corner.
struct Cast { art: ID2D1Bitmap1, w: f32, h: f32, r: f32, k: f32, hits: Vec<Hit> }
/// The island that opens and closes as the real one does, for the category that is about how it does that.
struct Live { m: Model, d: Data, t: f64, inner: ID2D1Bitmap1, out: ID2D1Bitmap1, k: f32, hits: Vec<Hit> }

#[derive(Default)]
pub struct Stage {
    /// What was made up for the pictures of this category.
    made: Vec<(&'static str, Data)>,
    key: Option<Key>, now: Option<Cast>, was: Option<Cast>, since: f64, falls: bool,
    live: Option<Live>, open: bool, last: f64, soon: bool,
    wids: Vec<ID2D1Bitmap1>, wid: (bool, u32),
    ground: Option<(ID2D1Bitmap1, u32)>,
}
/// Where it is in the window, in the units of the window, and how many pixels one of them has.
#[derive(Clone, Copy)]
pub struct Room { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub s: f32, pub big: bool }
/// Who points at what: the press under the mouse and the one that is held, and where the mouse is.
pub struct Mouse { pub over: Option<Want>, pub at: (f32, f32), pub held: Option<Want> }

impl Stage {
    /// Another category, or another picture of it.
    pub fn turn(&mut self, whole: bool) { self.key = None; self.falls = true; self.was = None; self.now = None; self.soon = false; if whole { self.made.clear(); self.live = None; self.open = false; self.wids.clear() } }
    pub fn opens(&mut self) { self.open ^= true }

    /// Draws what is needed before the window is drawn. Returns whether it goes on by itself.
    pub fn ready(&mut self, g: &mut Gfx, f: &Facts, page: usize, look: &Look, r: Room, over: bool, now: f64) -> Result<bool> {
        let he = f.set.rtl;
        let px = (r.w * r.s).round() as u32;
        if self.ground.as_ref().is_none_or(|b| b.1 != px) { self.ground = g.dev.pics.decode(picture::bare(), px).and_then(|p| g.bitmap(&p)).ok().map(|b| (b, px)) }
        if page == 17 { let size = (grid(r.w, if r.big { 330.0 } else { 250.0 }) * r.s).round() as u32; if self.wids.is_empty() || self.wid != (he, size) { self.wids = widgets(g, he, size)?; self.wid = (he, size) } return Ok(false) }
        if page == 2 { return self.alive(g, f, r, over, now) }
        let k = fit(if page == 3 { size("home") } else if page == 6 { (660.0, 388.0) } else { size(look.name) }, (r.w, if r.big { 330.0 } else { 250.0 })) * r.s;
        let song = look.name == "c_song";
        let k = if song { 134.0 / 298.0 * r.s } else { k };
        let key = Key { name: look.name, he, k, tape: f.set.tape && (page == 6 || song), bars: if page == 6 || song { f.set.bars } else { 0 }, many: f.set.many && page == 6, tiles: if page == 3 { f.set.tiles } else { Default::default() }, order: if page == 3 { f.set.order } else { Default::default() }, writer: if page == 8 { f.writers.first().map(|w| w.0.clone()).unwrap_or_default() } else { String::new() } };
        if self.key.as_ref() != Some(&key) {
            // The switch that was pressed answers first, and its picture comes right after it.
            if self.now.is_some() && self.key.as_ref().is_some_and(|o| o.k == key.k) && !std::mem::replace(&mut self.soon, true) { return Ok(true) }
            self.soon = false;
            let name = if song { "music" } else { look.name };
            if !self.made.iter().any(|m| m.0 == name) { self.made.push((name, shot::sample(g, name, he))) }
            let d = &mut self.made.iter_mut().find(|m| m.0 == name).unwrap().1;
            if page == 6 || song { (d.tape, d.look) = (key.tape, key.bars); if !key.many { d.bands.clear() } else if d.bands.is_empty() { d.bands = shot::sample(g, name, he).bands } }
            if page == 8 && let Some(t) = d.pile.all.last_mut() && !key.writer.is_empty() && look.name != "t_code" { (t.app, t.key) = (key.writer.clone(), key.writer.clone()) }
            let (mut m, t) = shot::stand(d, name, he);
            if page == 6 || song { m.band = if key.bars < 3 { 62.0 } else { 0.0 } }
            if page == 3 { m.tiles = key.tiles; m.row = key.order.all.to_vec() }
            m.settle();
            let k_was = self.key.as_ref().map(|k| k.k);
            let new = cast(g, &m, d, t + 9.0, k)?;
            // Another size of the window is no change of the picture.
            self.was = self.now.take().filter(|_| k_was == Some(k));
            (self.key, self.now) = (Some(key), Some(new));
            if self.was.is_some() || self.falls { self.since = now }
        }
        let on = now - self.since < if self.falls { 0.45 } else { 0.2 };
        if !on { self.was = None; self.falls = false }
        Ok(on)
    }
    /// The island as it is with these settings, at rest or open.
    fn alive(&mut self, g: &mut Gfx, f: &Facts, r: Room, over: bool, now: f64) -> Result<bool> {
        let (s, he) = (&f.set, f.set.rtl);
        let k = fit(size("home"), (r.w, if r.big { 330.0 } else { 250.0 })) * r.s;
        if self.live.as_ref().is_none_or(|l| l.k != k || l.m.rtl != he) {
            let (d, mut m, t) = shot::pose(g, "home", he);
            m.close(t);
            m.settle();
            let (w, h) = ((view::W * k) as u32, (view::H * k) as u32);
            self.live = Some(Live { m, d, t, inner: g.target(w, h)?, out: g.target(w, h)?, k, hits: vec![] });
            self.last = now;
        }
        let l = self.live.as_mut().unwrap();
        let first = l.hits.is_empty() && l.m.born == -9.0;
        let dt = (now - self.last).clamp(0.0, 0.05);
        self.last = now;
        l.t += dt;
        // Pointing at it is enough, or it takes a press; away from it, it goes back.
        if !s.click { self.open = over } else if !over { self.open = false }
        let was = (l.m.tuck, l.m.pill);
        (l.m.tuck, l.m.pill, l.m.tiles) = (s.tuck, s.pill, s.tiles);
        if was != (s.tuck, s.pill) && !l.m.is_open() { l.m.close(l.t) }
        if self.open != l.m.is_open() { if self.open { l.m.open(Page::Home, true, l.t) } else { l.m.close(l.t) } }
        let moves = l.m.tick(l.t, dt as f32) || l.m.old.is_some() || l.t - l.m.born < 1.2;
        if moves || first || was != (s.tuck, s.pill) {
            unsafe { g.dc.SetTarget(&l.inner); g.dc.BeginDraw(); }
            view::content(g, &l.m, &l.d, l.t, k, &mut l.hits);
            unsafe { g.dc.EndDraw(None, None)?; g.dc.SetTarget(&l.out); g.dc.BeginDraw(); g.dc.Clear(None); }
            view::compose(g, &l.m, &l.d, &l.inner, k, (0.0, 0.0), None);
            unsafe { g.dc.EndDraw(None, None)?; g.dc.SetTarget(None); }
        }
        Ok(moves)
    }

    /// Into the window. `say`: a word beside the mouse is drawn by `tip`, over everything. Returns what can be pressed.
    pub fn draw(&self, g: &mut Gfx, f: &Facts, page: usize, look: &Look, r: Room, mouse: &Mouse, now: f64) -> (Vec<(Want, [f32; 4])>, Option<([f32; 4], String)>) {
        let (mut hits, mut tip) = (vec![], None);
        let Room { x, y, w, h, s, .. } = r;
        if let Some((b, _)) = &self.ground { g.photo(b, x, y, w, h, 20.0) }
        let keep = g.xf;
        g.clip(x, y, w, h, |g| {
            if page == 17 { return self.grid(g, look, r, mouse, &mut hits, &mut tip) }
            if page == 2 {
                if let Some(l) = &self.live {
                    let (iw, ih) = (view::W * l.k / s, view::H * l.k / s);
                    g.image(&l.out, x + w / 2.0 - iw / 2.0, y, iw, ih);
                    // Where it opens: the island itself and a little around it, as on the screen.
                    let (bw, bh) = (l.m.w.v.max(120.0) * l.k / s, (l.m.y.v + l.m.h.v).max(16.0) * l.k / s + 6.0);
                    hits.push((Want::Touch, [x + w / 2.0 - bw / 2.0, y, bw, bh]));
                }
                return;
            }
            let Some(c) = &self.now else { return };
            let p = progress(now, self.since, 0.0, if self.falls { 0.42 } else { 0.18 });
            let k = c.k / s;
            let up = if self.falls { (SNAPPY.at(p) - 1.0) * (c.h * k + 24.0) } else { 0.0 };
            let put = |g: &mut Gfx, c: &Cast| { let k = c.k / s; g.image(&c.art, x + w / 2.0 - (c.w / 2.0 + EDGE) * k, y + up, (c.w + 2.0 * EDGE) * k, (c.h + LOW) * k) };
            let a = g.alpha;
            if let Some(o) = &self.was { put(g, o); g.alpha = a * p }
            put(g, c);
            g.alpha = a;
            if self.falls && p < 1.0 { return }
            g.set(shift(x + w / 2.0 - c.w / 2.0 * k, y) * keep);
            let he = f.set.rtl;
            if page == 3 { self.signs(g, f, c, k, (x + w / 2.0 - c.w / 2.0 * k, y), mouse, &mut hits, &mut tip) }
            for spot in &look.spots {
                let Some(b) = place(spot.at, c, he) else { continue };
                let b = b.map(|v| v * k);
                part(g, spot, b, (k, c.r), mouse, (x + w / 2.0 - c.w / 2.0 * k, y), he, &mut hits, &mut tip);
            }
            g.set(keep);
        });
        g.set(keep);
        if page == 7 {
            for (d, icon, right) in [(-1i8, if f.set.rtl { "chevron-right" } else { "chevron-left" }, f.set.rtl), (1, if f.set.rtl { "chevron-left" } else { "chevron-right" }, !f.set.rtl)] {
                let (cx, cy, want) = (if right { x + w - 30.0 } else { x + 30.0 }, y + h - 32.0, Want::Step(d));
                g.dot(cx, cy, 16.0, fade(DARK, if mouse.over == Some(want) { 0.9 } else { 0.62 }));
                g.icon(icon, cx - 8.0, cy - 8.0, 16.0, WHITE, false);
                hits.push((want, [cx - 22.0, cy - 22.0, 44.0, 44.0]));
            }
        }
        g.frame(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 19.5, 1.0, white(0.09));
        (hits, tip)
    }
    /// The widgets as they are on the desktop, two lines of four.
    fn grid(&self, g: &mut Gfx, look: &Look, r: Room, mouse: &Mouse, hits: &mut Vec<(Want, [f32; 4])>, tip: &mut Option<([f32; 4], String)>) {
        let u = self.wid.1 as f32 / r.s;
        let (step, he) = ((r.w - 24.0 - u) / 3.0, self.wid.0);
        for (i, (spot, b)) in look.spots.iter().zip(&self.wids).enumerate() {
            let a = 12.0 + (i % 4) as f32 * step;
            let (x, y) = (if he { r.x + r.w - a - u } else { r.x + a }, r.y + 12.0 + (i / 4) as f32 * (u + 9.0));
            let (on, keep) = (spot.on == Some(true), g.alpha);
            g.alpha = keep * if on { 1.0 } else { 0.22 };
            g.image(b, x, y, u, u);
            g.alpha = keep;
            let k = u / 150.0;
            if !on { let t = if he { "כבוי" } else { "Off" }; g.text(t, x + u / 2.0, y + u / 2.0, 13.0, 600, white(0.85), At::Mid, u); g.dashed(x + 0.75, y + 0.75, u - 1.5, u - 1.5, u * 0.15, 1.5, white(0.42)) }
            let lit = mouse.over == Some(spot.go);
            if lit { g.frame(x - 1.0, y - 1.0, u + 2.0, u + 2.0, u * 0.15 + 1.0, 2.0, SUN) }
            sign(g, if he { x + 3.0 } else { x + u - 3.0 }, y + 3.0, if on { GREEN } else { GREY }, lit);
            hits.push((spot.go, [x, y, u, u]));
            if lit && within(mouse.at, [x, y, u, u]) { *tip = Some(([x, y, u, u], spot.say.clone())) }
            let _ = k;
        }
    }
    /// The signs of all pages in the row where they stand: a press hides one or brings it back, and one that is held goes where it is put.
    fn signs(&self, g: &mut Gfx, f: &Facts, c: &Cast, k: f32, from: (f32, f32), mouse: &Mouse, hits: &mut Vec<(Want, [f32; 4])>, tip: &mut Option<([f32; 4], String)>) {
        let he = f.set.rtl;
        let mut held = None;
        for hit in &c.hits {
            let Act::Go(p) = hit.act else { continue };
            let n = PAGES.iter().position(|q| *q == p).unwrap_or(0) as u8;
            let b = [hit.x, 9.0, hit.w, 32.0].map(|v| v * k);
            let on = f.set.there(p) && !f.set.order.hides(p);
            let (go, of, name) = if p == Page::Home { (Want::Home, [Want::Home; 2], if he { "האי נפתח תמיד בבית" } else { "Always opens at Home" }) } else { (Want::Sign(n), [Want::Eye(n), Want::Lift(n)], page_name(p, he)) };
            let lit = mouse.over.is_some_and(|o| o == go || of.contains(&o));
            let at = [from.0 + b[0], from.1 + b[1], b[2], b[3]];
            hits.push((go, at));
            if mouse.held == Some(Want::Sign(n)) && p != Page::Home {
                g.bar(b[0], b[1], b[2], b[3], b[3] / 2.0, hex(0x0b0d10, 1.0));
                g.dashed(b[0] + 1.0, b[1] + 1.0, b[2] - 2.0, b[3] - 2.0, 8.0 * k, 1.2, white(0.4));
                held = Some((p, on));
                continue;
            }
            if !on && p != Page::Home {
                g.bar(b[0], b[1], b[2], b[3], b[3] / 2.0, hex(0x0b0d10, 1.0));
                g.icon("eye-off", b[0] + b[2] / 2.0 - 7.5 * k, b[1] + b[3] / 2.0 - 7.5 * k, 15.0 * k, white(0.45), false);
            }
            if lit { g.bar(b[0], b[1], b[2], b[3], 9.0 * k, fade(SUN, 0.13)); g.frame(b[0], b[1], b[2], b[3], 9.0 * k, 1.8, SUN) }
            sign(g, if he { b[0] + 4.0 * k } else { b[0] + b[2] - 4.0 * k }, b[1] + 3.0 * k, if if p == Page::Home { f.set.home } else { on } { GREEN } else { GREY }, lit);
            if lit && mouse.held.is_none() && within(mouse.at, at) {
                let say = if p == Page::Home { format!("{name}: {}", if f.set.home { if he { "דולק" } else { "on" } } else if he { "כבוי" } else { "off" }) } else { format!("{name}: {}", if on { if he { "מופיע" } else { "shows" } } else if he { "מוסתר" } else { "hidden" }) };
                *tip = Some((at, say));
            }
        }
        if let Some((p, _)) = held {
            let (x, y, u) = (mouse.at.0 - from.0, mouse.at.1 - from.1, 38.0 * k);
            g.bar(x - u / 2.0, y - u / 2.0, u, u, 10.0 * k, hex(0x33261f, 1.0));
            g.frame(x - u / 2.0, y - u / 2.0, u, u, 10.0 * k, 2.0, SUN);
            g.icon(page_icon(p), x - 9.0 * k, y - 9.0 * k, 18.0 * k, WHITE, false);
        }
    }
}
fn within(p: (f32, f32), b: [f32; 4]) -> bool { p.0 >= b[0] && p.0 < b[0] + b[2] && p.1 >= b[1] && p.1 < b[1] + b[3] }
fn page_icon(p: Page) -> &'static str { match p { Page::Home => "house", Page::Music => "music", Page::Focus => "timer", Page::Cal => "calendar-days", Page::Todo => "list-todo", Page::Used => "gauge", Page::Tally => "droplets", Page::Notes => "sticky-note", Page::Read => "scroll-text", Page::Sky => "cloud-sun", Page::Shelf | Page::Peek => "archive", Page::Clips => "clipboard-list", Page::Sound => "volume-2", _ => "search" } }
fn page_name(p: Page, he: bool) -> &'static str { let (a, b) = match p { Page::Home => ("בית", "Home"), Page::Music => ("מוזיקה", "Music"), Page::Focus => ("מיקוד", "Focus"), Page::Cal => ("יומן", "Calendar"), Page::Todo => ("משימות", "Tasks"), Page::Used => ("זמן מסך", "Screen time"), Page::Tally => ("מים והוצאות", "Water, money"), Page::Notes => ("פתקים", "Notes"), Page::Read => ("טלפרומפטר", "Teleprompter"), Page::Sky => ("מזג אוויר", "Weather"), Page::Shelf | Page::Peek => ("קבצים", "Files"), Page::Clips => ("העתקות", "Copied"), Page::Sound => ("צליל", "Sound"), _ => ("חיפוש", "Search") }; if he { a } else { b } }
/// The small dot at the corner of a part: green for on, grey for off, orange for one of a few.
fn sign(g: &Gfx, x: f32, y: f32, c: Rgba, lit: bool) { let r = if lit { 5.0 } else { 4.0 }; g.dot(x, y, r + 2.0, hex(0x0b0d10, 1.0)); g.dot(x, y, r, c) }
/// Where a part is, in the island from its own corner.
fn place(at: Place, c: &Cast, he: bool) -> Option<[f32; 4]> {
    match at {
        Place::Box(x, y, w, h) => Some([if he { x } else { c.w - x - w }, y, w, h]),
        Place::Press(a) => c.hits.iter().find(|h| h.act == a).map(|h| [h.x, h.y, h.w, h.h]),
        Place::All => Some([0.0, 0.0, c.w, c.h]),
    }
}
/// A part that can be pressed, drawn over the picture. `b`: where, from the corner of the island; `from`: where that corner is in the window.
#[allow(clippy::too_many_arguments)]
fn part(g: &mut Gfx, spot: &Spot, b: [f32; 4], (k, corner): (f32, f32), mouse: &Mouse, from: (f32, f32), he: bool, hits: &mut Vec<(Want, [f32; 4])>, tip: &mut Option<([f32; 4], String)>) {
    let [x, y, w, h] = b;
    let (all, off) = (matches!(spot.at, Place::All), spot.on == Some(false));
    let at = [from.0 + x, from.1 + y, w, h];
    let lit = mouse.over.is_some_and(|o| spot.is(&o));
    let round = (if all { corner } else { spot.round } * k).min(h / 2.0).min(w / 2.0);
    // All of the island begins at the edge of the screen, where it has no corners.
    let up = if all { round + 4.0 } else { 0.0 };
    g.clip(x - 3.0, y - if all { 0.0 } else { 3.0 }, w + 6.0, h + 8.0, |g| {
        let (y, h) = (y - up, h + up);
        if off && spot.veil != Veil::Bare {
            g.bar(x, y, w, h, round, fade(DARK, if spot.veil == Veil::Light { 0.55 } else { 0.84 }));
            if !lit { g.dashed(x + 0.75, y + 0.75, w - 1.5, h - 1.5, round, 1.5, white(0.42)) }
        }
        if lit { g.bar(x, y, w, h, round, fade(SUN, 0.13)); g.frame(x + 1.0, y + 1.0, w - 2.0, h - 2.0, round, 2.0, SUN) }
    });
    if off && spot.veil != Veil::Bare && w > 70.0 && h > 24.0 {
        let word = match (all, he) { (true, true) => "כבוי, לחיצה מדליקה", (true, _) => "Off. Press to turn it on", (_, true) => "כבוי", _ => "Off" };
        g.text(word, x + w / 2.0, y + h / 2.0, 13.0, 600, white(0.82), At::Mid, w - 8.0);
    }
    // At the corner where reading ends; of the whole island at its edge, where nothing is written.
    let left = he != spot.far;
    let (end, inn) = if left { (x, 1.0) } else { (x + w, -1.0) };
    let (dx, dy) = if all { (end, y + h / 2.0) } else { (end + inn * 2.0, y + 2.0) };
    sign(g, dx, dy, match spot.on { Some(true) => GREEN, Some(false) => GREY, None => SUN }, lit);
    hits.push((spot.go, at));
    if lit && within(mouse.at, at) { *tip = Some((at, spot.say.clone())) }
}
/// The word beside a part, over everything else.
pub fn tip(g: &Gfx, (b, say): ([f32; 4], String), r: Room) {
    let w = g.width(&say, 13.0, 600) + 24.0;
    let x = (b[0] + b[2] / 2.0 - w / 2.0).clamp(r.x + 6.0, (r.x + r.w - w - 6.0).max(r.x + 6.0));
    let y = if b[1] + b[3] + 34.0 < r.y + r.h { b[1] + b[3] + 6.0 } else if b[3] > 70.0 { b[1] + b[3] - 36.0 } else { (b[1] - 34.0).max(r.y + 4.0) };
    g.bar(x, y + 2.0, w, 28.0, 14.0, [0.0, 0.0, 0.0, 0.35]);
    g.bar(x, y, w, 28.0, 14.0, WHITE);
    g.text(&say, x + w / 2.0, y + 14.0, 13.0, 600, hex(0x14161a, 1.0), At::Mid, w);
}

/// Draws the island once, with a little of what is around it.
fn cast(g: &mut Gfx, m: &Model, d: &Data, now: f64, k: f32) -> Result<Cast> {
    let (w, h) = (m.w.v, m.h.v + m.y.v);
    let inner = g.target((view::W * k).ceil() as u32, ((h + 2.0) * k).ceil() as u32)?;
    let art = g.target(((w + 2.0 * EDGE) * k).ceil() as u32, ((h + LOW) * k).ceil() as u32)?;
    let mut hits = vec![];
    unsafe { g.dc.SetTarget(&inner); g.dc.BeginDraw(); }
    view::content(g, m, d, now, k, &mut hits);
    unsafe { g.dc.EndDraw(None, None)?; g.dc.SetTarget(&art); g.dc.BeginDraw(); g.dc.Clear(None); }
    let left = view::W / 2.0 - w / 2.0;
    view::compose(g, m, d, &inner, k, (EDGE - left, 0.0), None);
    unsafe { g.dc.EndDraw(None, None)?; g.dc.SetTarget(None); }
    for h in &mut hits { h.x -= left }
    Ok(Cast { art, w, h, r: m.r.v, k, hits })
}
/// All widgets, small, with something in them.
fn widgets(g: &Gfx, he: bool, px: u32) -> Result<Vec<ID2D1Bitmap1>> {
    use noon::face::{Charge, Paint, draw};
    let d = shot::sample(g, "home", he);
    let art = g.dev.pics.decode(&picture::small("dawn"), 200)?;
    let power = [("laptop", if he { "מחשב" } else { "Computer" }, 82, true), ("headphones", if he { "אוזניות" } else { "Headphones" }, 64, false), ("mouse", if he { "עכבר" } else { "Mouse" }, 91, false)].map(|(icon, n, level, fills)| Charge { icon, name: n.into(), level, fills });
    noon::widget::KINDS.iter().map(|kind| {
        let sheet = crate::board::news(&d, 74.0, d.timer.left, 1, &power, he, |n| draw(*kind, false, n, &Paint::default(), None));
        let mut data = vec![0u8; (px * px * 4) as usize];
        crate::paper::Paper { out: &mut data, w: px as usize, h: px as usize, k: px as f32 / noon::widget::U, dx: 0.0, alpha: 1.0, ty: g.types(), cover: Some(&art) }.draw(&sheet.ops);
        g.bitmap(&Pixels { w: px, h: px, data })
    }).collect()
}
