//! Names for where the sound comes from and where it goes. No Windows calls here.

/// A place sound can go to, as Windows tells it: what it looks like, its short name, and the name of the thing behind it.
pub struct Place { pub form: u32, pub short: String, pub long: String }
/// The sign of each, and a short name that no other one has.
pub fn places(all: &[Place], he: bool) -> Vec<(&'static str, String)> {
    let plain = |p: &Place| match p.form { 1 => (if p.long.to_lowercase().contains("monitor") { "monitor" } else { "speaker" }, if he { "רמקולים" } else { "Speakers" }), 3 => ("headphones", if he { "אוזניות" } else { "Headphones" }), 5 | 6 => ("headphones", if he { "אוזניות" } else { "Headset" }), 9 => ("monitor", if he { "מסך" } else { "Screen" }), _ => ("volume-2", "") };
    all.iter().map(|p| {
        let (icon, word) = plain(p);
        let alone = all.iter().filter(|o| plain(o).1 == word).count() == 1;
        // The name of the device says more than "speakers" when there are two of them, and always for ones of a kind we have no word for.
        let own = [&p.long, &p.short].into_iter().map(|s| s.trim()).find(|s| !s.is_empty()).unwrap_or(if he { "צליל" } else { "Sound" });
        (icon, if alone && !word.is_empty() { word.into() } else { own.into() })
    }).collect()
}
/// What a program is called: how it describes itself, or the name of its file.
pub fn program(says: &str, path: &str) -> String {
    let says = says.trim();
    // Some leave a sentence or a way to a text there.
    if !says.is_empty() && !says.starts_with('@') && says.chars().count() <= 40 { return says.into() }
    let n = crate::stash::name(path);
    let n = n.rsplit_once('.').map_or(n, |n| n.0);
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(form: u32, short: &str, long: &str) -> Place { Place { form, short: short.into(), long: long.into() } }
    #[test]
    fn short_names_when_there_is_one_of_a_kind() {
        let v = places(&[p(1, "Speakers", "Realtek Audio"), p(3, "Headphones", "WH-1000XM4"), p(9, "DELL", "NVIDIA HDMI")], true);
        assert_eq!(v, [("speaker", "רמקולים".into()), ("headphones", "אוזניות".into()), ("monitor", "מסך".into())]);
    }
    #[test]
    fn own_names_when_there_are_two() {
        let v = places(&[p(3, "Headphones", "WH-1000XM4"), p(5, "Headset", "Buds"), p(7, "Digital", ""), p(1, "Speakers", "Realtek")], true);
        assert_eq!(v, [("headphones", "WH-1000XM4".into()), ("headphones", "Buds".into()), ("volume-2", "Digital".into()), ("speaker", "רמקולים".into())]);
    }
    #[test]
    fn programs_by_name() { assert_eq!([program("Google Chrome", "C:\\x\\chrome.exe"), program("", "C:\\x\\spotify.exe"), program("@%SystemRoot%\\x.dll,-1", "C:\\w\\game.win64.exe")], ["Google Chrome", "Spotify", "Game.win64"]) }
}
