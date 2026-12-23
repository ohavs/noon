//! Is the program that fills the screen a game? Told from where it lives, from what Windows says, and first of all from what the user said.

/// Programs that fill the screen and are not games, whatever Windows thinks of them.
const NOT: &[&str] = &[
    "chrome", "msedge", "msedgewebview2", "firefox", "brave", "opera", "vivaldi", "arc", "iexplore", "waterfox", "librewolf", "chromium", "vlc", "mpc-hc", "mpc-hc64", "mpc-be64", "mpv", "mpvnet", "potplayermini64", "potplayer64", "wmplayer", "video.ui", "microsoft.media.player", "plex", "plexhtpc", "kodi", "stremio", "netflix", "spotify",
    "powerpnt", "soffice.bin", "zoom", "ms-teams", "teams", "discord", "obs64", "mstsc", "vmware", "vmware-vmx", "virtualboxvm", "vmconnect", "photoshop", "blender", "code", "devenv", "explorer", "searchhost", "lockapp", "logonui", "applicationframehost", "steam", "steamwebhelper", "epicgameslauncher", "eadesktop", "battle.net", "galaxyclient", "riotclientux", "wallpaper32", "wallpaper64", "noon",
];
/// Folders where stores put games, and nothing else.
const PLACES: &[&str] = &["\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\riot games\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\rockstar games\\", "\\world of warcraft\\", "\\overwatch\\", "\\diablo iv\\", "\\hearthstone\\", "\\starcraft ii\\", "\\call of duty\\", "\\roblox\\versions\\"];

/// "C:\Games\Doom\Doom.exe" -> "doom"
pub fn name(path: &str) -> String {
    let f = path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    f.strip_suffix(".exe").map(str::to_string).unwrap_or(f)
}
/// Without the user's word: by its name, its folder, then Windows' own list of games.
pub fn looks(path: &str, listed: impl FnOnce() -> bool) -> bool {
    let (n, p) = (name(path), path.to_lowercase());
    !n.is_empty() && !never(&n) && (PLACES.iter().any(|d| p.contains(d)) || listed())
}
pub fn never(name: &str) -> bool { NOT.contains(&name) }

/// What is kept between runs: the user's own word on programs, the last one that filled the screen, and what game mode took.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Notes { pub said: Vec<(String, bool)>, pub last: Option<(String, bool)>, pub took: Option<usize> }
impl Notes {
    pub fn read(s: &str) -> Self {
        let mut n = Self::default();
        for l in s.lines() {
            let Some((k, v)) = l.split_once(' ') else { continue };
            match k {
                "game" => n.said.push((v.into(), true)),
                "other" => n.said.push((v.into(), false)),
                "last-game" => n.last = Some((v.into(), true)),
                "last-other" => n.last = Some((v.into(), false)),
                "took" => n.took = v.parse().ok(),
                _ => {}
            }
        }
        n
    }
    pub fn text(&self) -> String {
        let mut s: String = self.said.iter().map(|(n, g)| format!("{} {n}\n", if *g { "game" } else { "other" })).collect();
        if let Some((n, g)) = &self.last { s += &format!("{} {n}\n", if *g { "last-game" } else { "last-other" }) }
        if let Some(b) = self.took { s += &format!("took {b}\n") }
        s
    }
    pub fn word(&self, name: &str) -> Option<bool> { self.said.iter().find(|s| s.0 == name).map(|s| s.1) }
    /// The user says what the last one is.
    pub fn say(&mut self, game: bool) {
        let Some(l) = &mut self.last else { return };
        l.1 = game;
        self.said.retain(|s| s.0 != l.0);
        self.said.push(l.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tells_games_from_films() {
        assert!(looks("D:\\SteamLibrary\\steamapps\\common\\Hades II\\Ship\\Hades2.exe", || false));
        assert!(looks("C:\\Program Files\\Epic Games\\Fortnite\\FortniteClient-Win64-Shipping.exe", || false));
        assert!(looks("C:\\Somewhere\\javaw.exe", || true));
        assert!(!looks("C:\\Somewhere\\javaw.exe", || false));
        // Windows sometimes lists a browser as a game, and a live wallpaper is sold next to games.
        assert!(!looks("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", || true));
        assert!(!looks("C:\\Steam\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe", || true));
        assert!(!looks("", || true));
    }
    #[test]
    fn keeps_the_users_word() {
        let mut n = Notes { last: Some(("doom".into(), true)), took: Some(700_000), ..Default::default() };
        n.say(false);
        n.say(false);
        assert_eq!(n.said, vec![("doom".to_string(), false)]);
        assert_eq!(n.word("doom"), Some(false));
        assert_eq!(n.word("quake"), None);
        assert_eq!(Notes::read(&n.text()), n);
        assert_eq!(Notes::read("junk\n\ntook x\n"), Notes::default());
        assert_eq!(name("C:\\a b\\Some Game.EXE"), "some game");
    }
}
