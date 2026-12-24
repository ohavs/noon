//! What to call several screens: by where they stand beside the main one.
type At = (i32, i32, i32, i32);
/// Left, top, width and height of every screen, the main one first. Hebrew and English.
pub fn names(at: &[At]) -> Vec<(String, String)> {
    let Some(m) = at.first() else { return vec![] };
    let side = |a: &At| -> (&'static str, &'static str) {
        if a == m { ("המסך הראשי", "Main screen") } else if a.0 + a.2 <= m.0 { ("המסך משמאל", "Left screen") } else if a.0 >= m.0 + m.2 { ("המסך מימין", "Right screen") } else if a.1 + a.3 <= m.1 { ("המסך למעלה", "Upper screen") } else { ("המסך למטה", "Lower screen") }
    };
    let all: Vec<_> = at.iter().map(side).collect();
    all.iter().enumerate().map(|(i, n)| {
        let many = all.iter().filter(|o| *o == n).count() > 1;
        let which = if many { format!(" {}", all[..=i].iter().filter(|o| *o == n).count()) } else { String::new() };
        (format!("{}{which}", n.0), format!("{}{which}", n.1))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screens_are_called_by_where_they_stand() {
        let s = |x, y| (x, y, 1920, 1080);
        let n: Vec<_> = names(&[s(0, 0), s(-1920, 100), s(1920, 0), s(3840, 0), s(300, -1080), s(0, 1080)]).into_iter().map(|n| n.1).collect();
        assert_eq!(n, ["Main screen", "Left screen", "Right screen 1", "Right screen 2", "Upper screen", "Lower screen"]);
        assert_eq!(names(&[s(0, 0)]).len(), 1);
        assert!(names(&[]).is_empty());
    }
}
