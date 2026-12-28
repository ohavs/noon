//! The programs that play: how they are called when Windows does not say, and the cassette that shows what they play.

/// A name for a program that plays, from what Windows calls it. Used until Windows tells the real one, and where it has none.
pub fn name(id: &str) -> String {
    let id = id.split('\t').next().unwrap_or(id);
    let k = id.to_lowercase();
    for (w, n) in [("spotify", "Spotify"), ("msedge", "Edge"), ("microsoftedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("308046b0af4a39cb", "Firefox"), ("brave", "Brave"), ("opera", "Opera"), ("vivaldi", "Vivaldi"), ("vlc", "VLC"), ("foobar", "foobar2000"),
        ("musicbee", "MusicBee"), ("aimp", "AIMP"), ("applemusic", "Apple Music"), ("itunes", "iTunes"), ("tidal", "TIDAL"), ("deezer", "Deezer"), ("zunemusic", "Media Player"), ("zunevideo", "Films"), ("potplayer", "PotPlayer"), ("mpc-hc", "MPC-HC"), ("youtube", "YouTube Music"), ("discord", "Discord"), ("telegram", "Telegram"), ("whatsapp", "WhatsApp")] { if k.contains(w) { return n.into() } }
    // C:\...\player.exe, Company.Player_abc123!App
    let s = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let s = if let Some((pack, _)) = s.split_once('!') { pack.split('_').next().unwrap_or(pack).rsplit('.').next().unwrap_or(pack) } else { s };
    let s = if s.len() > 4 && s.is_char_boundary(s.len() - 4) && s[s.len() - 4..].eq_ignore_ascii_case(".exe") { &s[..s.len() - 4] } else { s };
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().chain(c).collect(), None => String::new() }
}

/// Whether what plays there is mostly to be looked at: a browser, a player of films.
pub fn film(id: &str) -> bool { matches!(name(id).as_str(), "Edge" | "Chrome" | "Firefox" | "Brave" | "Opera" | "Vivaldi" | "VLC" | "Films" | "PotPlayer" | "MPC-HC") }

/// How large the cassette is, and where its reels and the window over them are.
pub const TAPE: (f32, f32) = (290.0, 184.0);
pub const REELS: (f32, f32, f32) = (98.0, 192.0, 88.0);
pub const HUB: f32 = 16.0;
const FULL: f32 = 37.0;
/// How much is wound on both reels, by how far the song is: what leaves one comes to the other, and there is always as much of it.
pub fn wound(far: f32) -> (f32, f32) { let r = |v: f32| (HUB * HUB + v * (FULL * FULL - HUB * HUB)).sqrt(); let f = far.clamp(0.0, 1.0); (r(1.0 - f), r(f)) }
/// The three stripes of the label, from the colour of the cover.
pub fn stripes(c: [f32; 3]) -> [[f32; 3]; 3] {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d < 0.04 { 24.0 } else if hi == c[0] { 60.0 * ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { 60.0 * ((c[2] - c[0]) / d + 2.0) } else { 60.0 * ((c[0] - c[1]) / d + 4.0) };
    let of = |h: f32, s: f32, l: f32| { let (h, a) = (h.rem_euclid(360.0) / 30.0, s * l.min(1.0 - l)); [0.0, 8.0, 4.0].map(|n: f32| { let k = (n + h) % 12.0; l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) }) };
    // A cover without colour makes a cassette in the orange of Noon.
    [of(h, 0.72, 0.55), of(h + 26.0, 0.78, 0.62), of(h - 44.0, 0.46, 0.38)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs_have_names() {
        for (id, n) in [("Spotify.exe", "Spotify"), ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"), ("308046B0AF4A39CB", "Firefox"), ("C:\\Program Files\\Thing\\radio.exe", "Radio"), ("Acme.Podcasts_8wekyb!App", "Podcasts"), ("Chrome\t1", "Chrome"), ("", ""), ("נגן.exe", "נגן")] { assert_eq!(name(id), n, "{id}") }
    }
    #[test]
    fn the_tape_goes_from_one_reel_to_the_other() {
        assert_eq!(wound(0.0), (FULL, HUB));
        assert_eq!(wound(1.0), (HUB, FULL));
        for i in 0..=20 { let (a, b) = wound(i as f32 / 20.0); assert!((a * a + b * b - FULL * FULL - HUB * HUB).abs() < 0.01); assert!(a <= FULL && b >= HUB) }
        // The window is higher than the reels are, so they never lie over each other in it.
        let (a, b) = wound(0.5); assert!(a + b < REELS.1 - REELS.0);
    }
    #[test]
    fn stripes_are_colours_and_differ() {
        for c in [[1.0, 0.6, 0.4], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.2, 0.4, 0.9], [0.1, 0.8, 0.3]] {
            let s = stripes(c);
            assert!(s.iter().flatten().all(|v| (0.0..=1.0).contains(v)), "{s:?}");
            assert!(s[0].iter().zip(s[2]).map(|(a, b)| (a - b).abs()).sum::<f32>() > 0.2);
        }
        // An orange cover: the first stripe is orange too.
        let s = stripes([1.0, 0.6, 0.38])[0]; assert!(s[0] > s[1] && s[1] > s[2]);
    }
}
