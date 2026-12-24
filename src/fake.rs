//! A stand-in for Explorer's desktop, to try the depth layer where there is no real one. Only in test builds.
//! Classic is Windows until 24H2: icons in one window, wallpaper in the next. Raised is 24H2: both inside Progman.
pub fn start(raised: bool) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = shell(raised, || { let _ = tx.send(()); }); });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
}
fn shell(raised: bool, ready: impl FnOnce()) -> windows::core::Result<()> {
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};
    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_PAINT {
                let mut b = [0u16; 32];
                let n = GetClassNameW(h, &mut b);
                let class = String::from_utf16_lossy(&b[..n as usize]);
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                if class == "SHELLDLL_DefView" {
                    // Icons, with see-through space between them.
                    for i in 0..5 { let br = CreateSolidBrush(COLORREF([0x4fc3f7, 0x81c784, 0xffb74d, 0xba68c8, 0xe57373][i as usize])); FillRect(dc, &RECT { left: 30, top: 30 + i * 100, right: 86, bottom: 86 + i * 100 }, br); let _ = DeleteObject(br.into()); }
                } else { let br = CreateSolidBrush(COLORREF(0x805020)); FillRect(dc, &p.rcPaint, br); let _ = DeleteObject(br.into()); }
                let _ = EndPaint(h, &p);
                return LRESULT(0);
            }
            if m == WM_ERASEBKGND { return LRESULT(1) }
            DefWindowProcW(h, m, wp, lp)
        }
    }
    unsafe {
                let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        for c in [w!("Progman"), w!("WorkerW"), w!("SHELLDLL_DefView")] { RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: c, ..Default::default() }); }
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let make = |ex: WINDOW_EX_STYLE, c: PCWSTR, st: WINDOW_STYLE, p: Option<HWND>| CreateWindowExW(ex, c, w!(""), st | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, w, h, p, None, Some(inst), None);
        let progman = make(WS_EX_TOOLWINDOW | if raised { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) }, w!("Progman"), WS_POPUP, None)?;
        if raised {
            make(Default::default(), w!("WorkerW"), WS_CHILD, Some(progman))?;
            let v = make(Default::default(), w!("SHELLDLL_DefView"), WS_CHILD, Some(progman))?;
            SetWindowPos(v, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE)?;
            icons(v);
        } else {
            // The last one made is on top.
            make(WS_EX_TOOLWINDOW, w!("WorkerW"), WS_POPUP, None)?;
            let icon_host = make(WS_EX_TOOLWINDOW, w!("WorkerW"), WS_POPUP, None)?;
            let v = make(Default::default(), w!("SHELLDLL_DefView"), WS_CHILD, Some(icon_host))?;
            icons(icon_host);
            icons(v);
        }
        ready();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
        // Real icons have empty space between them; here a window region stands in for that.
        unsafe fn icons(h: HWND) {
            unsafe {
                let all = CreateRectRgn(0, 0, 0, 0);
                for i in 0..5 { let r = CreateRectRgn(30, 30 + i * 100, 86, 86 + i * 100); CombineRgn(Some(all), Some(all), Some(r), RGN_OR); let _ = DeleteObject(r.into()); }
                SetWindowRgn(h, Some(all), true);
            }
        }
    }
    Ok(())
}

/// Things that happen one after another, to see them where they cannot really happen: "4 note;9 code;14 cam".
pub fn moments(post: crate::services::Post, plan: &str) {
    use crate::ears::{Blue, Told};
    use crate::services::News;
    use noon::gear::{Kind, Use};
    let plan: Vec<(f32, String)> = plan.split(';').filter_map(|s| { let (t, n) = s.trim().split_once(['_', ' '])?; Some((t.parse().ok()?, n.into())) }).collect();
    std::thread::spawn(move || {
        let (from, mut id) = (std::time::Instant::now(), 100);
        for (t, n) in plan {
            std::thread::sleep(std::time::Duration::from_secs_f32(t).saturating_sub(from.elapsed()));
            id += 1;
            let note = |app: &str, title: &str, body: &str| News::Toast(noon::toast::Toast { id, app: app.into(), key: app.into(), title: title.into(), body: body.into() }, None);
            let blue = |name: &str, kind, battery, told| News::Blue(Blue { name: name.into(), kind, battery, told });
            post.send(match n.as_str() {
                "note" => note("WhatsApp", "נועה לוי", "הגעתי מוקדם, אני בבית הקפה למטה. לקחת לך משהו או לחכות שתרד?"),
                "short" => note("Telegram", "עומר", "בסדר גמור"),
                "code" => note("Outlook", "הבנק שלך", "קוד הכניסה: 482 913"),
                "cam" => News::Uses(vec![Use { who: "Zoom".into(), cam: true, mic: true }]),
                "mic" => News::Uses(vec![Use { who: "Discord".into(), cam: false, mic: true }]),
                "nobody" => News::Uses(vec![]),
                "on" => blue("האוזניות שלי", Kind::Ears, None, Told::On),
                "more" => blue("האוזניות שלי", Kind::Ears, Some(86), Told::More),
                "low" => blue("MX Master 3S", Kind::Mouse, Some(12), Told::Low),
                "off" => blue("האוזניות שלי", Kind::Ears, None, Told::Off),
                "song" => News::Music(Some(crate::services::Track { by: "song.exe".into(), title: "אור ראשון".into(), artist: "להקת הבוקר".into(), playing: true, pos: 74.0, dur: 214.0, art: Some(crate::picture::small("dawn").to_vec()), new: true })),
                "dark" => News::Light(None),
                b => match b.strip_prefix("light") { Some(v) => News::Light(v.trim().parse().ok()), None => continue },
            });
        }
    });
}
