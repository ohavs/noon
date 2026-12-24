//! What is connected to the computer and who uses the camera: names and kinds. No Windows here.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Ears, Mouse, Keys, Pad, Phone, Laptop, Other }
impl Kind {
    pub fn icon(self) -> &'static str { match self { Self::Ears => "headphones", Self::Mouse => "mouse", Self::Keys => "keyboard", Self::Pad => "gamepad-2", Self::Phone => "smartphone", Self::Laptop => "laptop", Self::Other => "bluetooth" } }
    /// What it is in one word, or nothing when that is not known.
    pub fn name(self, he: bool) -> Option<&'static str> {
        let n = match self { Self::Ears => ("אוזניות", "Headphones"), Self::Mouse => ("עכבר", "Mouse"), Self::Keys => ("מקלדת", "Keyboard"), Self::Pad => ("שלט", "Controller"), Self::Phone => ("טלפון", "Phone"), _ => return None };
        Some(if he { n.0 } else { n.1 })
    }
    /// Goes to sleep by itself and wakes with the first touch: no news each time.
    pub fn naps(self) -> bool { matches!(self, Self::Mouse | Self::Keys) }
}
/// From the class a Bluetooth device tells about itself, what Windows made of it, and its name. The class may be missing.
pub fn kind(class: Option<u32>, child: &str, name: &str) -> Kind {
    if let Some(c) = class {
        match (c >> 8 & 31, c >> 2 & 63) {
            (1, _) => return Kind::Laptop,
            (2, _) => return Kind::Phone,
            // Glasses and televisions are here too, but whatever one listens to gets the headphones.
            (4, _) => return Kind::Ears,
            (5, m) => match (m & 15, m >> 4) { (1 | 2, _) => return Kind::Pad, (_, 2) => return Kind::Mouse, (_, 1 | 3) => return Kind::Keys, _ => {} },
            _ => {}
        }
    }
    let n = name.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
    if has(&["controller", "gamepad", "dualsense", "dualshock", "joy-con", "xbox"]) { return Kind::Pad }
    match child { "Mouse" => return Kind::Mouse, "Keyboard" => return Kind::Keys, "MEDIA" | "AudioEndpoint" => return Kind::Ears, _ => {} }
    if has(&["mouse", "עכבר", "mx master", "mx anywhere"]) { Kind::Mouse } else if has(&["keyboard", "מקלדת", "keys"]) { Kind::Keys } else if has(&["buds", "airpods", "headphone", "headset", "earphone", "אוזני", "speaker", "wh-1000", "wf-1000"]) { Kind::Ears } else if has(&["phone", "galaxy", "pixel"]) { Kind::Phone } else { Kind::Other }
}
/// The address inside the long name Windows gives a device.
pub fn address(id: &str) -> Option<u64> {
    let up = id.to_ascii_uppercase();
    up.split(|c: char| !c.is_ascii_hexdigit()).filter(|w| w.len() == 12).filter_map(|w| u64::from_str_radix(w, 16).ok()).find(|a| *a != 0 && *a != COMMON)
}
/// The tail of every Bluetooth service's number. It looks like an address and is none.
const COMMON: u64 = 0x0080_5f9b_34fb;

/// How people call a program, from what Windows wrote down: the path of its file with # between the folders, or the name of its package.
pub fn program(id: &str) -> String {
    let last = id.rsplit(['#', '\\', '/']).next().unwrap_or(id);
    let base = last.strip_suffix(".exe").or(last.strip_suffix(".EXE")).unwrap_or(last);
    // A package: publisher.Name_code
    let base = if base == last { let p = base.split('_').next().unwrap_or(base); let n = p.rsplit('.').next().unwrap_or(p); if n.len() < 3 { p } else { n } } else { base };
    let low = base.to_lowercase();
    for (k, n) in [("msedgewebview2", "Edge"), ("msedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("opera", "Opera"), ("brave", "Brave"), ("ms-teams", "Teams"), ("msteams", "Teams"), ("teams", "Teams"), ("obs64", "OBS"), ("obs32", "OBS"), ("whatsapp", "WhatsApp"), ("windowscamera", "Camera"), ("soundrecorder", "Recorder"), ("telegram", "Telegram"), ("discord", "Discord"), ("zoom", "Zoom"), ("slack", "Slack"), ("skype", "Skype")] { if low.starts_with(k) || k.len() > 5 && low.contains(k) { return n.into() } }
    let mut c = base.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

#[derive(Clone, PartialEq, Debug)]
pub struct Use { pub who: String, pub cam: bool, pub mic: bool }
/// Puts together who uses what. The camera comes first.
pub fn uses(cam: Vec<String>, mic: Vec<String>) -> Vec<Use> {
    let mut all: Vec<Use> = vec![];
    for (names, is) in [(cam, true), (mic, false)] {
        for who in names { match all.iter_mut().find(|u| u.who == who) { Some(u) => if is { u.cam = true } else { u.mic = true }, None => all.push(Use { who, cam: is, mic: !is }) } }
    }
    all
}
/// One sentence about it.
pub fn sentence(all: &[Use], he: bool) -> String {
    let (cam, mic) = (all.iter().any(|u| u.cam), all.iter().any(|u| u.mic));
    let what = match (cam, mic, he) { (true, true, true) => "במצלמה ובמיקרופון", (true, _, true) => "במצלמה", (_, _, true) => "במיקרופון", (true, true, _) => "the camera and microphone", (true, _, _) => "the camera", _ => "the microphone" };
    match (all, he) {
        ([], _) => String::new(),
        ([a], true) => format!("{} משתמשת {what}", a.who),
        ([a], false) => format!("{} uses {what}", a.who),
        ([a, b], true) => format!("{} ו־{} משתמשות {what}", a.who, b.who),
        ([a, b], false) => format!("{} and {} use {what}", a.who, b.who),
        ([a, r @ ..], true) => format!("{} ועוד {} משתמשות {what}", a.who, r.len()),
        ([a, r @ ..], false) => format!("{} and {} more use {what}", a.who, r.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds_of_devices() {
        for (c, k) in [(0x240404, Kind::Ears), (0x240418, Kind::Ears), (0x002580, Kind::Mouse), (0x002540, Kind::Keys), (0x0025c0, Kind::Keys), (0x002508, Kind::Pad), (0x5a020c, Kind::Phone), (0x2a010c, Kind::Laptop)] { assert_eq!(kind(Some(c), "", "?"), k, "{c:x}") }
        assert_eq!(kind(None, "Mouse", "MX Master 3S"), Kind::Mouse);
        assert_eq!(kind(None, "HIDClass", "Xbox Wireless Controller"), Kind::Pad);
        assert_eq!(kind(None, "", "Galaxy Buds2 Pro"), Kind::Ears);
        assert_eq!(kind(None, "", "Thing"), Kind::Other);
    }
    #[test]
    fn addresses() {
        assert_eq!(address("BTHENUM\\Dev_A1B2C3D4E5F6\\7&1234&0&BluetoothDevice_A1B2C3D4E5F6"), Some(0xa1b2c3d4e5f6));
        assert_eq!(address("BTHENUM\\{0000111e-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&2014\\7&1&0&A1B2C3D4E5F6_C00000000"), Some(0xa1b2c3d4e5f6));
        assert_eq!(address("BTHLE\\Dev_a1b2c3d4e5f6\\8&2"), Some(0xa1b2c3d4e5f6));
        assert_eq!(address("USB\\VID_046D"), None);
    }
    #[test]
    fn names_of_programs() {
        for (a, b) in [("C:#Users#me#AppData#Roaming#Zoom#bin#Zoom.exe", "Zoom"), ("Microsoft.WindowsCamera_8wekyb3d8bbwe", "Camera"), ("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", "WhatsApp"), ("MSTeams_8wekyb3d8bbwe", "Teams"), ("C:#Program Files#obs-studio#bin#64bit#obs64.exe", "OBS"), ("C:#x#recorder.exe", "Recorder"), ("C:#a#msedge.exe", "Edge")] { assert_eq!(program(a), b) }
    }
    #[test]
    fn who_uses_what() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(sentence(&uses(s(&["Zoom"]), s(&["Zoom"])), true), "Zoom משתמשת במצלמה ובמיקרופון");
        assert_eq!(sentence(&uses(s(&[]), s(&["Discord"])), true), "Discord משתמשת במיקרופון");
        assert_eq!(sentence(&uses(s(&["Camera"]), s(&["OBS"])), false), "Camera and OBS use the camera and microphone");
        assert_eq!(uses(s(&["A"]), s(&["B", "A"])).len(), 2);
    }
}
