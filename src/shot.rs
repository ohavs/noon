//! Draws states to picture files without opening a window. Used to compare the app with the approved design.
use crate::gfx::*;
use crate::view::{self, Act, Data, Media};
use crate::ears::{Blue, Told};
use noon::gear::Kind;
use noon::model::*;
use noon::motion::Spring;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::Result;

pub fn save(g: &Gfx, b: &ID2D1Bitmap1, w: u32, h: u32, path: &str) -> Result<()> {
    unsafe {
        let cpu = g.dc.CreateBitmap(windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U { width: w, height: h }, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
        cpu.CopyFromBitmap(None, b, None)?;
        let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
        let mut out = Vec::with_capacity((w * h * 4 + 54) as usize);
        out.extend(b"BM");
        for v in [w * h * 4 + 54, 0, 54, 40, w, (-(h as i32)) as u32, 1 | 32 << 16, 0, w * h * 4, 2835, 2835, 0, 0] { out.extend(v.to_le_bytes()) }
        for y in 0..h { out.extend(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), (w * 4) as usize)) }
        cpu.Unmap()?;
        std::fs::write(path, out).map_err(|e| { println!("{path}: {e}"); windows::core::Error::from_hresult(windows::core::HRESULT(-1)) })
    }
}

pub fn sample(g: &Gfx, view: &str, he: bool) -> Data {
    let cover = g.dev.pics.decode(&crate::picture::small("dawn"), 480).ok();
    let tint = cover.as_ref().map_or(WHITE, |c| c.accent());
    let music = !matches!(view, "c_none" | "r_idle" | "r_timer" | "quiet" | "line" | "l_timer" | "l_pill" | "l_cam" | "l_using" | "r_cam" | "g_cam");
    Data {
        clock: "10:42".into(), date: "ד׳ 23.12".into(), weekday: "יום רביעי".into(), day: "23".into(), month: "דצמבר 2026".into(), hebrew: "י״ג בטבת".into(),
        battery: Some((82, view == "h_chg")), volume: 0.64, shown_volume: Spring::new(0.64), muted: false, lang: ("English".into(), "עברית".into()), caps: view == "h_caps", num: false, game: true,
        media: music.then(|| Media { by: String::new(), title: if view == "c_long" { "שם של שיר ארוך במיוחד שממשיך וממשיך ולא נגמר בכלל".into() } else { if he { "אור ראשון" } else { "First Light" }.into() }, artist: if he { "להקת הבוקר" } else { "The Morning Band" }.into(), pos: if view == "c_stop" { 199.0 } else { 74.0 }, dur: 214.0, playing: view != "c_stop", art: cover.as_ref().and_then(|c| g.bitmap(c).ok()), tint }),
        timer: Timer { total: 1500.0, left: if matches!(view, "line" | "l_music") { 1500.0 } else { 1104.0 }, run: !matches!(view, "line" | "l_music"), mode: 0 }, odo: [Spring::new(1.0), Spring::new(8.0), Spring::new(2.0), Spring::new(4.0)],
        eq: [0.5, 0.9, 0.6, 1.0, 0.4],
        update: matches!(view, "h_update" | "focus").then(|| "0.2.0".into()), note: ("check", "עודכן לגרסה 0.2.0".into()), shots: shots(g, view), way: 0, count: 2.4, done: (true, view == "h_shots"), hover: match view { "y_hour" => Some(Act::Hour(14)), "z_last" => Some(Act::Kind(3)), "y_load_past" => Some(Act::Gauge(3, 27)), "k_clip_new" => Some(Act::Retouch(1)), _ => None }, down: None, hot: Default::default(),
        // A song in the middle of a loud moment.
        bars: std::array::from_fn(|i| { let p = i as f32 / 33.0; (0.95 - 0.55 * p) * (0.45 + 0.55 * (i as f32 * 1.9).sin().abs()) * if i < 5 { 1.0 } else { 0.8 } }),
        // Those that play, one beside the other. The first has a picture of its own.
        bands: { let n = match view { "c_two" => 2, "c_row" => 3, "c_four" | "c_long" => 4, _ => 0 }; let some = [("Spotify.exe", "Spotify", if he { "אור ראשון" } else { "First Light" }, true), ("Chrome", "Chrome", if he { "איך בונים שולחן מעץ" } else { "How to build a table" }, true), ("Podcasts", "פודקאסט", "פרק 12: לילה בעיר", false), ("vlc.exe", "VLC", "הסרט של החופשה בגליל", false)];
            some.iter().take(n).enumerate().map(|(i, b)| view::deck::Band { id: b.0.into(), name: b.1.into(), title: b.2.into(), on: b.3, art: (i == 1).then(|| g.dev.pics.decode(&crate::picture::small("lake"), 64).ok().and_then(|p| g.bitmap(&p).ok())).flatten(), ..Default::default() }).collect() },
        who: 0, tape: matches!(view, "c_tape" | "c_row" | "c_long" | "c_stop" | "c_none"),
        look: match view { "music_wave" | "r_wave" => 1, "music_dots" | "r_dots" => 2, _ => 0 }, pile: pile(view, he), sign: None, copied: view == "t_copied", veil: view == "t_veil",
        code: matches!(view, "t_code" | "t_copied").then(|| "482913".into()),
        around: vec![("WH-1000XM5".into(), Kind::Ears, 64), ("MX Master 3S".into(), Kind::Mouse, 91), ("Keys".into(), Kind::Keys, 38)], blue: match view {
            "b_on" => Some((if he { "האוזניות שלי" } else { "My headphones" }, Kind::Ears, Some(86), Told::On)), "b_low" => Some(("MX Master 3S", Kind::Mouse, Some(12), Told::Low)), "b_off" => Some(("האוזניות שלי", Kind::Ears, None, Told::Off)), "b_plain" => Some(("Galaxy S24 Ultra של הבית", Kind::Phone, None, Told::On)), _ => None,
        }.map(|(name, kind, battery, told)| Blue { name: name.into(), kind, battery, told }),
        kit: { let mut k = kit(g, view, he); k.diary = diary(view, he); k.tally = tally(view, he); if view.starts_with("y_") { k.used = used(view, he) } k.mixer = true; k.ask = ask(g, view, he); if view.starts_with("n_") { k.pad = pad(view, he); k.aloud = true } if view.starts_with("p_") { k.read = read(view, he) } if view.starts_with("v_") { k.peek = peek(g, view, he) } if view.starts_with("u_") { k.tone = view::ask::Tone { now: 0xff9a62, was: noon::hue::Hues(vec![0xff9a62, 0x1d2a36, 0x5fd08a, 0x07080b, 0x8fc3ff, 0xf4e9d8, 0xc2571d]), copied: (view == "u_copied").then_some((0, 99.0)) } } k }, light: Spring::new(0.7), turned: match view { "w_volume" => Some((false, 0.0, 1e6)), "w_light" => Some((true, 0.0, 1e6)), _ => None }, hushed: view == "h_hushed", sample: false,
        uses: match view { "h_cam" | "l_cam" | "r_cam" | "g_cam" => noon::gear::uses(vec!["Zoom".into()], vec!["Zoom".into()]), "h_using" | "l_using" => noon::gear::uses(vec![], vec!["Discord".into()]), _ => vec![] },
    }
}

/// The search, with something found.
fn ask(g: &Gfx, view: &str, he: bool) -> view::ask::Ask {
    use view::ask::*;
    let mut a = Ask { typing: true, sure: true, ..Default::default() };
    if !view.starts_with("f_") { return a }
    let names = ["Spotify", "Google Chrome", "WhatsApp", "Adobe Photoshop 2026", "Word", "Excel", "Discord", "Steam", "Visual Studio Code"];
    a.used = names.iter().take(8).enumerate().map(|(i, n)| (i as u16, n.to_string())).collect();
    a.signs = names.iter().enumerate().map(|(i, n)| (i as u16, format!("{n}.key"), (i % 3 == 0).then(|| ["dawn", "dune", "lake"][i / 3]).and_then(|s| g.dev.pics.decode(&crate::picture::small(s), 128).ok()).and_then(|p| g.bitmap(&p).ok()))).collect();
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let icon = |i: &'static str, c: u32, name: &str, sub: &str| Row { sign: Sign::Icon(i, c), name: name.into(), sub: sub.into(), large: false };
    let app = |i: u16, sub: &str| Row { sign: Sign::Program(i), name: names[i as usize].into(), sub: sub.into(), large: false };
    let file = |p: &str, sub: &str| Row { sign: Sign::File(p.into(), false), name: p.rsplit('\\').next().unwrap().into(), sub: sub.into(), large: false };
    let (q, rows) = match view {
        "f_word" => (t("מסך", "ch"), vec![app(1, t("תוכנה", "Program")), icon("camera", ORANGE, t("צילום מסך", "Screenshot"), "Noon"), icon("monitor", GREY, t("תצוגה", "Display"), t("הגדרות Windows", "Windows settings")), icon("bluetooth", GREY, t("Bluetooth ומכשירים", "Bluetooth and devices"), t("הגדרות Windows", "Windows settings")), file(t("D:\\תקציב 2027.xlsx", "D:\\Checklist 2027.xlsx"), t("מסמכים", "Documents"))]),
        "f_sum" => (t("15% מ-240", "15% of 240"), vec![Row { large: true, ..icon("calculator", ORANGE, "36", t("Enter מעתיק את התוצאה", "Enter copies it")) }]),
        "f_timer" => ("טיימר 5", vec![icon("timer", ORANGE, "טיימר ל-5 דקות", "Noon"), app(8, "תוכנה")]),
        "f_file" => ("תקציב", vec![file("D:\\תקציב 2027.xlsx", "מסמכים"), file("D:\\תקציב משפחתי.pdf", "הורדות"), Row { sign: Sign::File("D:\\תקציב".into(), true), name: "תקציב".into(), sub: "שולחן העבודה".into(), large: false }]),
        "f_long" => ("שם ארוך מאוד שממשיך וממשיך ולא נגמר בכלל עד שאין יותר מקום בשורה הזאת", vec![file("D:\\סיכום ישיבת הנהלה מורחבת עם כל המשתתפים מהרבעון האחרון של השנה גרסה סופית.docx", "תיקייה עם שם ארוך במיוחד שלא נגמר"), app(3, "תוכנה")]),
        "f_none" => ("קשקוש", vec![]),
        _ => ("", vec![]),
    };
    a.field.put(q);
    a.rows = rows;
    a
}
/// The pages that can be left out, with something on them.
fn kit(g: &Gfx, view: &str, he: bool) -> view::kit::Kit {
    use noon::copies::{Copies, Kind::*};
    use view::kit::*;
    let mut k = Kit { phone: true, ready: [true; 3], list: view.starts_with("k_list"), time: 100_000, over: view == "k_over", ..Default::default() };
    let small = |id: &str| g.dev.pics.decode(&crate::picture::small(id), 320).ok().and_then(|p| g.bitmap(&p).ok());
    let files: &[(&str, &str)] = &[(if he { "D:\\לוגו סופי.psd" } else { "D:\\Final logo.psd" }, "24 MB"), (if he { "D:\\תקציב 2027.xlsx" } else { "D:\\Budget 2027.xlsx" }, "88 KB"), (if he { "D:\\גופנים.zip" } else { "D:\\Fonts.zip" }, "6.2 MB"), (if he { "D:\\שקיעה.jpg" } else { "D:\\Sunset.jpg" }, "3.4 MB"), ("D:\\חוזה חתום של הדירה ברחוב האלון.pdf", "1.8 MB"), ("D:\\טיול", "-"), ("E:\\Summer mix.mp3", "8.1 MB"), ("E:\\old.docx", "?"), ("D:\\x.torrent", "12 KB"), ("D:\\setup.exe", "90 MB")];
    let n = match view { "k_shelf" | "k_drag" => 3, "k_list" => 4, "k_many" | "k_list_many" => 10, _ => 0 };
    for (p, s) in &files[..n] { k.files.push(Filed { path: p.to_string(), size: Some(s.to_string()), there: *s != "?", dir: *s == "-", art: if p.ends_with("jpg") { small("dune") } else { None } }) }
    if view.starts_with("k_clip") {
        let mut c = Copies::default();
        let words = [if he { "נפגשים ב-10:30 בלובי, קומה 2" } else { "We meet at 10:30 in the lobby" }, "example.com/plan", "#FF9A62", "", if he { "רחוב האלון 14, דירה 6" } else { "14 Oak Street, flat 6" }, "#1D2A36", "https://example.org/trip/2027/long-way-round?from=here&to=there", if he { "תודה על המהירות! אחזור עם תשובה עד מחר בצהריים, ואם יהיה צורך נקבע שיחה קצרה עם כולם בשבוע הבא." } else { "Thank you for being so quick! I will answer by noon tomorrow, and if need be we talk next week." }, "D:\\תקציב 2027.xlsx\nD:\\a.pdf", "Meeting notes: ship on Tuesday"];
        for (i, w) in words.iter().enumerate().rev() { c.add(match i { 3 => Picture, 8 => Files, _ => noon::copies::kind(w) }, w.to_string(), (0, 0), 100_000 - [40, 250, 730, 1300, 3700, 4000, 7300, 9000, 30_000, 90_000][i]); }
        let id = c.all[4].id;
        c.pin(id);
        // Several pictures, and the mouse on the newest, which has just come.
        if view == "k_clip_new" { for (i, n) in ["skyline", "peaks", "dune", "arch", "valley", "lake"].iter().enumerate() { c.add(Picture, n.to_string(), (0, 0), 99_990 - 700 * (5 - i as i64)); } }
        if view == "k_clip_none" { c.all.clear() }
        k.clips = c.all.into_iter().map(|c| Copied { art: if c.kind == Picture { small(if c.text.is_empty() { "lake" } else { &c.text }) } else { None }, c }).collect();
        if view == "k_clip_new" { (k.kind, k.lit) = (4, noon::copies::newest(k.clips.iter().map(|c| &c.c)).map(|id| (id, 3.0))) }
        if view == "k_clip_kind" { (k.find, k.typing, k.kind) = ("example".into(), true, 2) }
        if view == "k_clip_find" { (k.find, k.typing) = ("example".into(), true) }
    }
    if view.starts_with("k_mix") {
        k.voices = [("Spotify", 0.8, false), ("Google Chrome", 0.45, false), ("Discord", 0.65, true), ("Hades II", 0.3, false)].map(|(n, level, mute)| Voice { key: n.into(), name: n.into(), level, mute }).into();
        if view == "k_mix_none" { k.voices.clear() }
        k.outs = [("speaker", if he { "רמקולים" } else { "Speakers" }), ("headphones", if he { "אוזניות" } else { "Headphones" }), ("monitor", if he { "מסך" } else { "Screen" })].iter().enumerate().map(|(i, (icon, n))| Out { id: String::new(), icon, name: n.to_string(), on: i == 1 }).collect();
        if view == "k_mix_long" { for (o, n) in k.outs.iter_mut().zip(["Realtek High Definition Audio", "WH-1000XM4", "NVIDIA HDMI Output"]) { o.name = n.into() } }
    }
    k.many = [k.files.len(), k.clips.len(), k.voices.len()];
    k.sift();
    k
}
/// A look into a file of each kind.
fn peek(g: &Gfx, view: &str, he: bool) -> view::peek::Peek {
    use noon::peek::{Form, Kind::*};
    use view::peek::{Link, Peek, Side};
    let art = |id: &str| g.dev.pics.decode(&crate::picture::small(id), 1000).ok().and_then(|p| g.bitmap(&p).ok());
    let name = match view { "v_tall" => "D:\\צילום.png", "v_pdf" => "D:\\חוזה חתום של הדירה ברחוב האלון.pdf", "v_text" => "D:\\סיכום.txt", "v_sound" | "v_play" | "v_fault" => "D:\\הקלטת ראיון.wav", "v_film" => "D:\\Holiday in the north.mp4", "v_zip" => "D:\\גופנים.zip", "v_none" => "D:\\old thing.xyz", "v_there" | "v_net" => "", _ => if he { "D:\\שקיעה בנמל.jpg" } else { "D:\\Sunset in the harbour.jpg" } };
    let mut p = Peek { path: name.into(), kind: noon::peek::Kind::of(name, false), known: true, size: 3_565_000, wide: 4032, high: 3024, good: 80, turns: true, phone: true, more: view != "v_tall", ..Default::default() };
    match p.kind {
        Picture => { p.art = art("dune"); p.form = Some(Form::Jpg); p.heavy = Some(1_240_000) }
        Pdf => { p.art = art("lake"); p.pages = 6; p.page = 1 }
        Text => p.words = ["סיכום הפגישה", "", "נפגשנו ביום רביעי ב-10:30. דיברנו על לוח הזמנים, על התקציב ועל מה שנשאר לסגור עד סוף החודש.", "", "1. לשלוח את החוזה", "2. To ask about the second draft, which is still missing a page", "3. לקבוע פגישה נוספת"].map(|s| s.into()).into(),
        Sound | Film => { p.secs = 287.0; (p.wide, p.high) = if p.kind == Film { (1920, 1080) } else { (0, 0) }; p.wave = (0..64).map(|i| (60.0 + 190.0 * ((i as f32 * 0.9).sin() * (i as f32 * 0.23).cos()).abs()) as u8).collect(); if p.kind == Film { p.art = art("lake") } if view == "v_play" { p.play = Some((103.0, true)) } }
        Zip => { p.many = 14; p.words = ["Heebo.ttf", "Rubik.ttf", "Assistant.ttf", "Frank Ruhl.ttf", "רישיון.txt", "more\\", "a.png", "b.png"].map(|s| s.into()).into() }
        _ => {}
    }
    match view {
        "v_turn" => p.side = Side::Turn, "v_png" => { p.side = Side::Turn; p.form = Some(Form::Png); p.heavy = None }
        "v_busy" => { p.side = Side::Turn; p.busy = Some((62, "D:\\שקיעה בנמל.pdf".into())) }
        "v_fault" => p.fault = Some("play".into()), "v_none" => (p.known, p.fault) = (false, Some("read".into())),
        "v_phone" => { p.side = Side::Phone; p.link = noon::qr::Code::new("http://192.168.1.23:49731/k7mq2x9c4tn8w3hbzr5v6ydfpa").map_or(Link::None, Link::Open) }
        "v_there" => { p.side = Side::Phone; p.link = Link::There; (p.sent, p.got, p.coming) = (1, 0, Some(40)) }
        "v_net" => { p.side = Side::Phone; p.link = Link::None }
        _ => {}
    }
    p
}
/// A day with something in it, on the 23rd of December 2026 at 10:42.
/// Some cups, and what was spent in a month.
fn tally(view: &str, he: bool) -> view::tally::Tally {
    let mut t = view::tally::Tally { has: (view != "z_money", view != "z_water"), ..Default::default() };
    t.water.cups = match view { "z_empty" => 0, "z_full" => 9, _ => 5 };
    t.level = Spring::new(t.part());
    if !he { t.sign = "$".into() }
    if view != "z_empty" { (t.sums, t.before) = ([61200, 118400, 34000, 21590, 9600], 312000) }
    if matches!(view, "z_typing") { (t.typing, t.guess) = (true, 2); t.field.put("רכבת 27.50") }
    if view == "z_last" { t.last = Some(("קפה".into(), 1800, 0)) }
    t
}
/// A day in front of the screen, and a computer that is not idle.
fn used(view: &str, he: bool) -> view::used::Used {
    use noon::usage::{App, DAY, Day};
    let today = noon::dates::Date { y: 2026, m: 12, d: 23 }.days();
    let mut u = view::used::Used { now: today * DAY + 16 * 3600 + 20 * 60, has: (true, true), load: view.starts_with("y_load"), ..Default::default() };
    if view == "y_none" { return u }
    let apps = [("chrome.exe", "Google Chrome"), ("Code.exe", "Visual Studio Code"), ("WhatsApp.exe", "WhatsApp"), ("Photoshop.exe", "Adobe Photoshop 2026"), ("explorer.exe", if he { "סייר Windows" } else { "Windows Explorer" })].map(|(p, n)| App { path: format!("C:\\x\\{p}"), name: n.into() });
    let hours = |of: [u32; 11]| std::array::from_fn(|h| if (7..18).contains(&h) { of[h - 7] * 60 } else { 0 });
    (u.usage.apps, u.usage.days) = (apps.into(), vec![Day { day: today - 1, hours: hours([14, 40, 58, 50, 45, 20, 51, 56, 46, 50, 20]), apps: vec![] }, Day { day: today, hours: hours([6, 31, 52, 44, 38, 12, 47, 55, 41, 16, 0]), apps: vec![(0, 6480), (1, 5760), (2, 2820), (3, 2340), (4, 1680)] }]);
    let wave = |i: usize, k: f32| ((i as f32 * k).sin() + (i as f32 * k * 2.3 + 1.0).sin() * 0.6 + 1.6) / 3.2;
    u.past = (0..if view == "y_load_past" { 24 } else { 40 }).map(|i| crate::load::Sample { cpu: 12.0 + 30.0 * wave(i, 0.31), used: ((9.2 + 0.4 * wave(i, 0.1)) * 1073741824.0) as u64, all: 17_094_934_528, disk: 24e6 * wave(i, 0.47).powi(3), net: 38e6 * wave(i, 0.23) }).collect();
    u.heavy = vec![("C:\\x\\chrome.exe".into(), "Google Chrome".into(), 2_254_857_830), ("C:\\x\\Photoshop.exe".into(), "Adobe Photoshop 2026".into(), 1_932_735_283), ("C:\\x\\Code.exe".into(), "Visual Studio Code".into(), 912_680_550)];
    u
}
fn diary(view: &str, he: bool) -> view::day::Diary {
    use noon::ics::Event;
    use noon::sky::{Day, Hour, Place, Sky};
    let t = |a: &'static str, b: &'static str| if he { a } else { b };
    let today = noon::dates::Date { y: 2026, m: 12, d: 23 }.days();
    let mut d = view::day::Diary { now: today * 1440 + 642, ..Default::default() };
    d.go(today);
    let none = matches!(view, "home_none" | "d_cal_none" | "d_heb_none");
    if !none {
        d.keys = vec![1, 2, 3, 4];
        d.book.cals = d.keys.iter().map(|k| noon::agenda::Of { key: *k, ok: d.now - 3, failed: false, name: t("עבודה", "Work").into() }).collect();
        // Which day, which calendar, from when to when, what, where, and whether there is a way to join.
        let of: &[(i64, u64, i64, i64, &str, &str, bool)] = &[(0, 1, 480, 540, t("קפה עם תמר", "Coffee with Tamar"), t("הבית של הקפה", "The coffee house"), false), (0, 2, 650, 695, t("סקירת עיצוב", "Design review"), "Google Meet", true), (0, 1, 780, 840, t("שיחה עם הלקוח", "Call with the client"), "Zoom", true), (1, 1, 570, 630, t("פגישת צוות", "Team meeting"), "Teams", true), (1, 4, 1080, 1140, t("אימון", "Training"), "", false), (2, 3, 720, 760, t("רופא שיניים", "Dentist"), "", false), (3, 3, 1230, 1350, t("סרט עם נועה", "A film with Noa"), "", false), (5, 2, 600, 660, t("מצגת רבעון", "Quarterly slides"), "", false), (-2, 1, 600, 660, "x", "", false), (-5, 1, 600, 660, "x", "", false), (8, 1, 1200, 1300, "x", "", false)];
        d.book.events = of.iter().map(|(day, key, a, b, n, p, l)| (*key, Event { start: (today + day) * 1440 + a, end: (today + day) * 1440 + b, whole: false, title: n.to_string(), place: p.to_string(), link: l.then(|| "https://meet.google.com/x".into()) })).collect();
        if view == "d_cal_many" { for i in 0..5 { d.book.events.push((3, Event { start: today * 1440 + 900 + i * 60, end: today * 1440 + 950 + i * 60, whole: i == 0, title: t("פגישה ארוכה מאוד עם שם שלא נכנס בשורה אחת של האי", "A very long meeting with a name that does not fit").into(), place: String::new(), link: None })) } d.book.events.sort_by_key(|e| e.1.start) }
        d.place = Some(Place { name: t("חיפה", "Haifa").into(), area: String::new(), lat: 32.8, lon: 35.0 });
        for w in if he { ["להתקשר למוסך היום ב-16:00", "לשלוח את החשבונית", "להשקות את העציצים כל שבוע", "לאשר את הלוגו", "לחדש דרכון מחר ב-9", "לקנות מתנה לנועה"] } else { ["Call the garage today at 16:00", "Send the invoice", "Water the plants every week", "Approve the logo", "Renew the passport tomorrow at 9", "A gift for Noa"] } { d.tasks.add(w, d.now); }
        if let Some(t) = d.tasks.all.iter().find(|t| t.text.contains("לוגו") || t.text.contains("logo")).map(|t| t.id) { d.tasks.check(t, d.now) }
        // Now, how it feels, the wind, the number of the weather, and whether it is light.
        let (now, feels, wind, code, day) = match view { "d_sky_rain" => (13.0, 11.0, 28.0, 63, true), "d_sky_night" => (15.0, 14.0, 6.0, 0, false), "d_sky_clouds" | "home_sky" => (18.0, 17.0, 16.0, 3, true), "d_sky_some" => (21.0, 21.0, 11.0, 2, true), "d_sky_snow" => (-2.0, -7.0, 22.0, 73, true), "d_sky_storm" => (11.0, 9.0, 41.0, 95, true), "d_sky_fog" => (9.0, 9.0, 3.0, 45, true), _ => (24.0, 25.0, 9.0, 0, true) };
        if view == "d_sky_night" { d.now += 600 }
        let from = d.now - d.now.rem_euclid(60);
        d.sky = Some(Sky { ahead: 0, at: d.now - 5, t: now, feels, wind, code, day, from, quarters: vec![0.0; 16],
            hours: (0..24).map(|i| { let h = (from / 60 + i) % 24; Hour { at: from + i * 60, t: now + (i as f32 * 0.5).sin() * 2.2, rain: if code == 63 { 90 - i as u8 * 3 } else { 5 }, code: if i < 5 { code } else if i % 4 == 1 { 2 } else { code.min(3) }, day: (6..18).contains(&h) } }).collect(),
            days: (0..7).map(|i| Day { date: today + i, hi: now + 3.0 - (i as f32 * 1.7).sin() * 3.0, lo: now - 6.0 - (i as f32).cos() * 2.0, code: [code, 2, 63, 3, 2, 0, 61][i as usize] }).collect() });
    }
    match view {
        "d_week" | "d_heb_week" => d.week = true,
        "d_heb_feast" => d.go(noon::dates::Date { y: 2026, m: 9, d: 12 }.days()),
        "d_heb_candle" => d.go(noon::dates::Date { y: 2026, m: 12, d: 6 }.days()),
        "d_heb_empty" => d.go(today + 4),
        "d_cal_other" => d.go(today + 1),
        "d_cal_empty" => d.go(today + 4),
        "d_sky_none" => (d.place, d.sky) = (None, None),
        "d_todo_type" => { d.typing = true; d.field.put(t("מחר ב-9 לקנות חלב", "Buy milk tomorrow at 9")) }
        "d_todo_none" => d.tasks = Default::default(),
        "h_meet" => d.meet = d.book.events.iter().map(|e| e.1.clone()).find(|e| e.start == today * 1440 + 650).map(|mut e| { e.start = d.now + 5; e }),
        "h_mind" => d.mind = d.tasks.all.first().cloned(),
        "h_wet" => d.wet = Some((d.now + 20, d.now + 110, 13.0)),
        _ => {}
    }
    if view.starts_with("d_heb") || view == "h_eve" {
        (d.heb, d.rests, d.feast) = (true, true, noon::feast::next(d.day, true).map(|f| f.0));
        d.rest = d.place.as_ref().and_then(|p| noon::feast::rest(d.day, (p.lat, p.lon), &|m| if (3..10).contains(&noon::dates::Date::of(m / 1440).m) { 180 } else { 120 }));
        d.eve = d.rest.map(|r| noon::feast::Rest { from: d.now + 30, ..r });
    }
    d
}
/// Messages to show.
fn pile(view: &str, he: bool) -> noon::toast::Pile {
    let mut p = noon::toast::Pile::default();
    let of: &[(&str, &str, &str)] = match view {
        "t_long" if he => &[("WhatsApp", "נועה לוי", "הגעתי מוקדם, אני בבית הקפה למטה. לקחת לך משהו או לחכות שתרד?")],
        "t_long" => &[("WhatsApp", "Noa Levi", "I am early, in the coffee place downstairs. Shall I take something for you or wait until you come down?")],
        "t_mixed" => &[("Microsoft Teams", "Design review", "Can we move the meeting to 15:30? The room is taken until then and I want everyone there")],
        "t_short" => &[("Telegram", "עומר", "בסדר גמור")],
        "t_many" => &[("WhatsApp", "קבוצת הבניין", "a"), ("WhatsApp", "עומר", "b"), ("WhatsApp", "נועה", "c"), ("WhatsApp", "נועה", "d")],
        "t_veil" => &[("WhatsApp", "נועה", "סוד")],
        "t_code" | "t_copied" if he => &[("Outlook", "הבנק שלך", "קוד הכניסה: 482 913")],
        "t_code" | "t_copied" => &[("Outlook", "Your bank", "Your code: 482 913")],
        _ => &[],
    };
    for (i, (app, title, body)) in of.iter().enumerate() { p.add(noon::toast::Toast { id: i as u32 + 1, app: app.to_string(), key: app.to_string(), title: title.to_string(), body: body.to_string() }, i > 0) }
    p
}
/// Screenshots to show, made of our own small backgrounds.
fn shots(g: &Gfx, view: &str) -> Vec<crate::snap::Shot> {
    let of: &[&str] = match view { "h_shot" | "home" | "w_light" => &["dawn"], "h_shots" => &["dune", "night", "dawn"], _ => &[] };
    of.iter().enumerate().filter_map(|(i, id)| { let thumb = g.dev.pics.decode(&crate::picture::small(id), 260).ok()?; Some(crate::snap::Shot { id: i as u32, file: Default::default(), made: None, size: (1920, 1080), art: g.bitmap(&thumb).ok(), thumb, sheet: None, k: 1.0, at: 0.0, ready: true }) }).collect()
}

/// Lets it go on for so many seconds.
pub fn go(m: &mut Model, t: &mut f64, secs: f64) -> f64 { let end = *t + secs; while *t < end { *t += 1.0 / 120.0; m.tick(*t, 1.0 / 120.0); } *t }
/// The island on its way to what `name` stands for, with things to show there. Returns its time too.
pub fn pose(g: &Gfx, name: &str, he: bool) -> (Data, Model, f64) { let d = sample(g, name, he); let (m, t) = stand(&d, name, he); (d, m, t) }
/// The same with things that are there already.
pub fn stand(d: &Data, name: &str, he: bool) -> (Model, f64) {
    let mut m = Model::new(he);
    (m.band, m.dot, m.tape, m.players) = (62.0, !d.uses.is_empty(), d.tape, d.bands.len());
    (m.toast, m.using) = (view::toast(d), view::using(d, he));
    if let Some(b) = &d.blue { m.blue = match b.told { Told::Off => (300.0, 58.0), _ if b.battery.is_none() => (310.0, 74.0), _ => (360.0, 82.0) } }
    if name == "g_cam" { m.tuck = Tuck::Gone; m.settle() }
    if name.starts_with('l') { m.tuck = Tuck::Line; m.pill = name == "l_pill"; m.settle() }
    if name.starts_with("n_") || name.starts_with("y_") || name.starts_with("z_") || name.starts_with("p_") || name.starts_with("k_") || name.starts_with("d_") || name.starts_with("f_") || name.starts_with("home") { m.row = noon::model::PAGES.to_vec(); m.grown = d.kit.sizes() }
    if name == "k_clip_few" { m.row = vec![Page::Home, Page::Music, Page::Focus, Page::Shelf, Page::Clips] }
    m.tiles = Tiles::read(match name { "home" => "song meeting tasks", "home_two" => "date weather", "home_one" => "tasks", _ => "song meeting weather" });
    let mut t = 0.0;
    m.activity(d.media.is_some(), matches!(name, "r_timer" | "r_both" | "focus" | "l_timer" | "l_cam"), 0.0);
    let now = go(&mut m, &mut t, 2.0);
    match name {
        "k_drop" | "k_over" => m.hud(Hud::Drop, now), "k_music" => m.open(Page::Music, true, now),
        n if n.starts_with("k_clip") => m.open(Page::Clips, true, now),
        n if n.starts_with("k_mix") => m.open(Page::Sound, true, now),
        "u_aim" => m.hud(Hud::Aim, now),
        n if n.starts_with("u_") => m.open(Page::Hue, true, now),
        n if n.starts_with("v_") => m.open(Page::Peek, true, now),
        n if n.starts_with("n_") => m.open(Page::Notes, true, now),
        n if n.starts_with("y_") => m.open(Page::Used, true, now),
        n if n.starts_with("z_") => m.open(Page::Tally, true, now),
        n if n.starts_with("p_") => m.open(Page::Read, true, now),
        n if n.starts_with("f_") => m.open(Page::Find, true, now),
        n if n.starts_with("k_") => m.open(Page::Shelf, true, now),
        "home" | "home_sky" | "home_none" | "home_two" | "home_one" | "quiet" | "w_light" => m.open(Page::Home, true, now),
        n if n.starts_with("d_cal") || n.starts_with("d_heb") || n == "d_week" => m.open(Page::Cal, true, now),
        n if n.starts_with("d_todo") => m.open(Page::Todo, true, now),
        n if n.starts_with("d_sky") => m.open(Page::Sky, true, now),
        "h_meet" => m.hud(Hud::Meet, now), "h_mind" => m.hud(Hud::Mind, now), "h_wet" => m.hud(Hud::Wet, now), "h_eve" => m.hud(Hud::Eve, now), "h_tired" => m.hud(Hud::Tired, now), "h_drink" => m.hud(Hud::Drink, now),
        "t_long" | "t_mixed" | "t_short" | "t_many" | "t_veil" | "t_code" | "t_copied" => m.hud(Hud::Toast, now), "b_on" | "b_low" | "b_off" | "b_plain" => m.hud(Hud::Blue, now),
        "h_light" => m.hud(Hud::Light, now), "h_mic" | "h_hushed" => m.hud(Hud::Mic, now), "h_cam" | "h_using" => m.hud(Hud::Using, now),
        "music" | "music_wave" | "music_dots" | "c_tape" | "c_row" | "c_two" | "c_four" | "c_long" | "c_stop" | "c_none" | "w_volume" => m.open(Page::Music, true, now),
        "focus" => { m.open(Page::Music, true, now); let n = go(&mut m, &mut t, 2.0); m.open(Page::Focus, true, n) }
        "h_vol" => m.hud(Hud::Volume, now), "h_chg" => m.hud(Hud::Charge, now), "h_low" => m.hud(Hud::LowBattery, now), "h_lang" => m.hud(Hud::Lang, now), "h_caps" => m.hud(Hud::Caps, now), "h_num" => m.hud(Hud::Num, now), "h_game" => m.hud(Hud::Game, now), "h_done" => m.hud(Hud::TimerDone, now), "h_update" => m.hud(Hud::Update, now), "h_note" => m.hud(Hud::Note, now), "h_shot" | "h_shots" => { m.shots = view::shots(d); m.hud(Hud::Shot, now) } "h_pick" => m.hud(Hud::Pick, now), "h_count" => m.hud(Hud::Count, now),
        _ => {}
    }
    (m, t)
}

/// `--shot DIR [scale] [milliseconds after the change]`
/// `only`: the pictures whose names begin like this, or all.
pub fn run(dir: &str, scale: f32, after: Option<f64>, only: &str) -> Result<()> {
    let mut g = Gfx::new(Device::new(Need::Ui)?, true)?;
    println!("gpu: {}  blur: {}", g.dev.gpu.name, g.can_blur());
    let (w, h) = ((view::W * scale) as u32, (view::H * scale) as u32);
    let (inner, out) = (g.target(w, h)?, g.target(w, h)?);
    for name in ["home", "music", "focus", "r_idle", "r_music", "r_timer", "r_both", "h_vol", "h_chg", "h_low", "h_lang", "h_caps", "h_num", "h_game", "h_done", "h_update", "h_note", "h_shot", "h_shots", "h_pick", "h_count", "quiet", "line", "l_music", "l_timer", "l_pill",
        "c_tape", "c_row", "c_two", "c_four", "c_long", "c_stop", "c_none", "e_c_row", "e_c_two", "music_wave", "music_dots", "r_wave", "r_dots", "t_long", "t_mixed", "t_short", "t_many", "t_veil", "t_code", "t_copied", "b_on", "b_low", "b_off", "b_plain", "h_light", "h_mic", "h_hushed", "h_cam", "h_using", "l_cam", "l_using", "r_cam", "g_cam",
        "k_drop", "k_over", "k_none", "k_shelf", "k_many", "k_list", "k_list_many", "k_clip", "k_clip_find", "k_clip_none", "k_clip_few", "k_clip_kind", "k_clip_new", "k_mix", "k_mix_long", "k_mix_none", "k_music", "e_k_drop", "e_k_shelf", "e_k_list", "e_k_clip", "e_k_mix",
        "home_sky", "home_none", "home_two", "home_one", "d_cal", "d_cal_other", "d_cal_empty", "d_cal_many", "d_cal_none", "d_week", "d_heb", "d_heb_feast", "d_heb_candle", "d_heb_empty", "d_heb_none", "d_heb_week", "h_eve", "y_time", "y_hour", "y_load", "y_load_past", "y_none", "h_tired", "e_y_time", "e_y_load", "e_h_tired", "z_both", "z_typing", "z_last", "z_water", "z_money", "z_empty", "z_full", "h_drink", "e_z_both", "e_z_last", "e_h_drink", "e_d_heb", "e_d_heb_feast", "e_d_heb_week", "e_h_eve", "d_todo", "d_todo_type", "d_todo_none", "d_sky", "d_sky_rain", "d_sky_night", "d_sky_clouds", "d_sky_some", "d_sky_snow", "d_sky_storm", "d_sky_fog", "d_sky_none", "h_meet", "h_mind", "h_wet",
        "f_empty", "f_word", "f_sum", "f_timer", "f_file", "f_none", "f_long", "u_hue", "u_copied", "u_aim", "e_u_hue", "e_u_aim", "p_ready", "p_read", "p_large", "p_other", "p_empty", "p_none", "e_p_read", "e_p_ready", "n_notes", "n_write", "n_new", "n_gone", "v_pic", "v_tall", "v_pdf", "v_text", "v_sound", "v_play", "v_film", "v_zip", "v_none", "v_turn", "v_png", "v_busy", "v_fault", "v_phone", "v_there", "v_net", "e_v_pic", "e_v_sound", "e_v_turn", "e_v_phone", "e_v_pdf", "e_n_notes", "e_f_empty", "e_f_word", "e_f_sum", "e_home", "e_home_sky", "e_d_cal", "e_d_week", "e_d_todo_type", "e_d_sky", "e_d_sky_none", "e_d_cal_none", "e_h_meet", "e_h_mind", "e_h_wet", "e_t_mixed", "e_t_many", "e_t_code", "e_b_on", "e_b_off", "e_h_light", "e_h_mic", "e_h_using", "e_l_cam", "e_music", "e_h_shot", "w_volume", "w_light", "e_w_volume"] {
        // The same in English, from left to right.
        let (file, name) = (name, name.strip_prefix("e_").unwrap_or(name));
        if !only.split(',').any(|o| file.starts_with(o)) { continue }
        let he = file == name;
        g.rtl = he;
        let (d, mut m, mut t) = pose(&g, name, he);
        let now = go(&mut m, &mut t, after.map_or(1.2, |a| a / 1000.0));
        let mut hits = Vec::new();
        unsafe {
            g.dc.SetTarget(&inner);
            g.dc.BeginDraw();
            view::content(&mut g, &m, &d, now, scale, &mut hits);
            g.dc.EndDraw(None, None)?;
            g.dc.SetTarget(&out);
            g.dc.BeginDraw();
            g.dc.Clear(None);
            view::compose(&mut g, &m, &d, &inner, scale, (0.0, 0.0), None);
            g.dc.EndDraw(None, None)?;
        }
        save(&g, &out, w, h, &format!("{dir}/{file}.bmp"))?;
        println!("{name}: {} hits", hits.len());
    }
    Ok(())
}

/// `--desk DIR`: the desktop in every clock face, and once with everything on it.
pub fn desk(dir: &str) -> Result<()> {
    use crate::desk::*;
    let dev = Device::new(Need::All)?;
    let size = (1600.0, 900.0);
    for pic in [Pic::Scene("dawn"), Pic::Scene("night")] {
        let mut p = Painter::new(dev.clone(), Apart::load(&dev.pics, pic, &pic.scene().unwrap().look(), &Default::default(), 1700)?, size, 1.0, Default::default(), true)?;
        println!("{pic:?}: summit {:.3}", p.summit);
        let one = |p: &mut Painter, name: &str, k: f32| -> Result<()> { let (b, w, h) = p.flat(k)?; save(&p.g, &b, w, h, &format!("{dir}/{name}.bmp")) };
        if pic == Pic::Scene("night") { one(&mut p, "desk-night", 1.0)?; continue }
        for f in noon::layout::FACES.iter() { p.doc.get_mut(0).unwrap().font = f.id; one(&mut p, &format!("face-{}", f.id), 0.25)?; }
        p.doc = Default::default();
        one(&mut p, "desk-plain", 1.0)?;
        p.doc.get_mut(1).unwrap().format = 4;
        for (i, f) in noon::layout::FACES.iter().filter(|f| !f.digits_only).enumerate() {
            let id = p.doc.add_text(&format!("{} יום יפה 24°", f.he));
            let e = p.doc.get_mut(id).unwrap();
            (e.font, e.at) = (f.id, Some((if i % 2 == 0 { 0.13 } else { 0.87 }, 0.1 + (i / 2) as f32 * 0.09, 0.035)));
        }
        one(&mut p, "desk-full", 1.0)?;
    }
    Ok(())
}

/// Every widget in both sizes, as they stand on the desktop.
pub fn widgets(dir: &str, k: f32) -> Result<()> {
    use noon::face::{Charge, Hit, Paint, draw};
    use noon::widget::{GAP, KINDS, U};
    let g = Gfx::new(Device::new(Need::Ui)?, true)?;
    let ty = Type::new(Need::Ui)?;
    let art = g.dev.pics.decode(&crate::picture::small("dawn"), 300)?;
    for he in [true, false] {
        for empty in [false, true] {
            let mut d = sample(&g, "home", he);
            if empty { (d.media, d.kit.diary, d.timer) = (None, Default::default(), Timer { total: 1500.0, left: 1500.0, run: false, mode: 1 }) }
            let power: Vec<Charge> = if empty { vec![] } else { [("laptop", if he { "מחשב" } else { "Computer" }, 82, true), ("headphones", if he { "אוזניות" } else { "Headphones" }, 64, false), ("mouse", if he { "עכבר" } else { "Mouse" }, 91, false), ("keyboard", if he { "מקלדת" } else { "Keyboard" }, 12, false)].map(|(icon, n, level, fills)| Charge { icon, name: n.into(), level, fills }).to_vec() };
            let (one, two) = (U + GAP, U * 3.0 + GAP * 2.0);
            let (w, h) = (((two * 2.0 + GAP * 3.0) * k) as usize, ((one * 4.0 + GAP) * k) as usize);
            let mut all: Vec<u8> = (0..w * h).flat_map(|i| { let y = (i / w) as f32 / h as f32; [150 - (y * 90.0) as u8, 92, 120 + (y * 80.0) as u8, 255] }).collect();
            for (i, kind) in KINDS.into_iter().enumerate() {
                for big in [false, true] {
                    let (x, y) = (GAP + (i % 2) as f32 * (two + GAP) + if big { one } else { 0.0 }, GAP + (i / 2) as f32 * one);
                    let sheet = crate::board::news(&d, 74.0, d.timer.left, 1, &power, he, |n| draw(kind, big, n, &Paint::default(), (kind == noon::widget::Kind::Next).then_some(Hit::Join)));
                    let (x, y, sw, sh) = ((x * k) as usize, (y * k) as usize, ((if big { U * 2.0 + GAP } else { U }) * k) as usize, (U * k) as usize);
                    let mut out = vec![0u8; sw * sh * 4];
                    crate::paper::Paper { out: &mut out, w: sw, h: sh, k, dx: 0.0, alpha: 1.0, ty: &ty, cover: Some(&art) }.draw(&sheet.ops);
                    for (j, p) in out.chunks_exact(4).enumerate() { let o = ((y + j / sw) * w + x + j % sw) * 4; for c in 0..3 { all[o + c] = (p[c] as u32 + all[o + c] as u32 * (255 - p[3] as u32) / 255).min(255) as u8 } }
                }
            }
            let mut out = Vec::with_capacity(all.len() + 54);
            out.extend(b"BM");
            for v in [(w * h * 4 + 54) as u32, 0, 54, 40, w as u32, (-(h as i32)) as u32, 1 | 32 << 16, 0, (w * h * 4) as u32, 2835, 2835, 0, 0] { out.extend(v.to_le_bytes()) }
            out.extend(all);
            let _ = std::fs::write(format!("{dir}/widgets-{}{}.bmp", if he { "he" } else { "en" }, if empty { "-empty" } else { "" }), out);
        }
    }
    Ok(())
}

/// Words for the teleprompter.
fn read(view: &str, he: bool) -> view::read::Script {
    let text = if he { "שלום לכולם, ותודה שהצטרפתם.\nהיום אני רוצה להראות לכם משהו שעבדתי עליו בחודשים האחרונים.\nזה התחיל מרעיון קטן: מה אם החלק העליון של המסך היה עושה משהו?\n\nבואו נראה את זה ביחד.\nנתחיל מהמסך הראשי, ואחר כך נעבור להגדרות. גם Noon עצמו פתוח עכשיו.\nאם יש שאלות, אפשר לעצור אותי בכל רגע." } else { "Hello everyone, and thank you for coming.\nToday I want to show you something I have been working on for the last months.\nIt began with a small idea: what if the top of the screen did something?\n\nLet us look at it together.\nWe begin with the first page and then go to the settings.\nIf there are questions, stop me at any moment." };
    let mut s = view::read::Script { on: view == "p_read" || view == "p_large", unseen: true, notes: true, none: view == "p_none", big: if view == "p_large" { 1.0 } else { 0.5 }, was: (view == "p_other").then(String::new), ..Default::default() };
    if view != "p_empty" && view != "p_none" { let none = s.none; s.set(text.into()); s.none = none; s.at = if view == "p_read" { 60.0 } else { 0.0 } }
    for _ in 0..60 { s.step(0.02, false); }
    s
}
fn pad(view: &str, he: bool) -> view::note::Pad {
    use noon::note::{Note, Notes};
    let all: &[(&str, u8)] = if he { &[("קניות\nחלב, לחם, קפה\nסוללות לעכבר AA x4\n\nWi-Fi password: ask Dana\nמשהו ארוך יותר, כדי לראות איך השורה נשברת כשאין לה עוד מקום על הנייר", 0), ("רעיון ללוגו\nשמש שעולה מתוך האי", 1), ("שאלות לפגישה\nמתי משיקים?\nמי בודק את הטקסטים?", 2), ("npm run build\ncargo test --lib", 3), ("ספרים לקרוא\nהכוכבים האחרונים", 0)] } else { &[("Groceries\nMilk, bread, coffee\nBatteries for the mouse", 0), ("An idea for the logo\nA sun that rises out of the island", 1), ("Questions for the meeting\nWhen do we begin?", 2)] };
    let mut notes = Notes { all: all.iter().map(|n| Note { text: n.0.into(), ink: n.1 }).collect(), at: 0 };
    if view.ends_with("new") { notes.add(); }
    let mut p = view::note::Pad::default();
    p.field = noon::field::Field::paper(notes.now().unwrap().text.clone());
    p.typing = !view.ends_with("notes");
    if view.ends_with("write") { p.field.to(6, false); p.field.to(52, true) }
    if view.ends_with("gone") { p.gone = notes.bin(); p.field = noon::field::Field::paper(notes.now().unwrap().text.clone()); p.typing = false }
    p.notes = notes;
    p
}
