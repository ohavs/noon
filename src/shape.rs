//! Outlines: the notch body with continuous corners, the drop that tears off it, rounded tiles, and SVG icon paths.

pub type P = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    M(P),
    L(P),
    Q(P, P),
    C(P, P, P),
    /// Elliptic arc: radii, rotation in degrees, large, clockwise, end.
    A(P, f32, bool, bool, P),
    Z,
}
use Seg::*;

/// One corner whose curvature grows gradually, as on a phone. `c` corner point, `u` direction in, `v` direction out.
fn corner(out: &mut Vec<Seg>, c: P, u: P, v: P, r: f32, room: f32, cw: bool) {
    if r < 0.3 || room < 0.3 {
        out.push(L(c));
        return;
    }
    let r = r.min(room);
    let s = (room / r - 1.0).clamp(0.0, 0.6);
    let p = (1.0 + s) * r;
    let arc = 90.0 * (1.0 - s);
    let l = (arc / 2.0).to_radians().sin() * r * std::f32::consts::SQRT_2;
    let q = r * ((90.0 - arc) / 4.0).to_radians().tan();
    let k = q * (45.0 * s).to_radians().cos();
    let d = k * (45.0 * s).to_radians().tan();
    let b = (p - l - k - d) / 3.0;
    let a = 2.0 * b;
    let at = |o: P, x: f32, y: f32| (o.0 + u.0 * x + v.0 * y, o.1 + u.1 * x + v.1 * y);
    let p0 = (c.0 - u.0 * p, c.1 - u.1 * p);
    out.push(L(p0));
    let p1 = at(p0, a + b + k, d);
    out.push(C(at(p0, a, 0.0), at(p0, a + b, 0.0), p1));
    let p2 = at(p1, l, l);
    if arc > 0.5 {
        out.push(A((r, r), 0.0, false, cw, p2));
    }
    out.push(C(at(p2, d, k), at(p2, d, b + k), at(p2, d, a + b + k)));
}

/// The body. `e` > 0: ears that melt into the screen edge. `e` < 0: rounded top, for the floating pill.
pub fn notch(cx: f32, w: f32, h: f32, r: f32, e: f32, y: f32) -> Vec<Seg> {
    let (l, rt, b) = (cx - w / 2.0, cx + w / 2.0, y + h);
    // A body that is almost flat keeps corners that fit it.
    let (ear, k) = (e > 0.0, e.abs().min(h * 0.45));
    let side = (h - k * if ear { 1.6 } else { 1.0 }).max(1.0);
    let room = side.min(w / 2.0);
    let top = if ear { k * 1.6 } else { (h / 2.0).min(w / 2.0) };
    let mut o = vec![M((cx, y))];
    corner(&mut o, (l, y), if ear { (1.0, 0.0) } else { (-1.0, 0.0) }, (0.0, 1.0), k, top, ear);
    corner(&mut o, (l, b), (0.0, 1.0), (1.0, 0.0), r, room, false);
    corner(&mut o, (rt, b), (1.0, 0.0), (0.0, -1.0), r, room, false);
    corner(&mut o, (rt, y), (0.0, -1.0), if ear { (1.0, 0.0) } else { (-1.0, 0.0) }, k, top, ear);
    o.push(Z);
    o
}

/// A tile with continuous corners.
pub fn tile(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Seg> {
    notch(x + w / 2.0, w, h, r, -r, y)
}

/// The neck between the body edge and a drop at `x`: thins with distance, then breaks. `side` is +1 right, -1 left.
pub fn neck(edge: f32, cy: f32, x: f32, r: f32, side: f32) -> Option<Vec<Seg>> {
    let gap = (x - edge) * side - r;
    let t = ((gap + r) / (r + 9.0)).clamp(0.0, 1.0);
    if t >= 1.0 || gap < -2.0 * r {
        return None;
    }
    let a = (1.0 - t) * 1.15 + 0.25;
    let hb = (r - 3.0) * (1.0 - t * 0.35);
    let bx = edge - side * 5.0;
    let (px, py) = (x - side * a.cos() * r, a.sin() * r);
    let (m, n) = ((edge + x - side * r) / 2.0, (1.0 - t) * r * 0.8);
    Some(vec![M((bx, cy - hb)), Q((m, cy - n), (px, cy - py)), L((px, cy + py)), Q((m, cy + n), (bx, cy + hb)), Z])
}

/// An elliptical arc as cubic curves, each no more than a quarter turn.
pub fn arc(from: P, seg: Seg) -> Vec<Seg> {
    let Seg::A((mut rx, mut ry), rot, large, sweep, to) = seg else { return vec![] };
    let (s, c) = rot.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x, y) = (c * dx + s * dy, c * dy - s * dx);
    if x.abs() + y.abs() < 1e-6 { return vec![] }
    (rx, ry) = (rx.abs().max(1e-6), ry.abs().max(1e-6));
    let grow = (x * x / (rx * rx) + y * y / (ry * ry)).sqrt();
    if grow > 1.0 { rx *= grow; ry *= grow }
    let q = rx * rx * y * y + ry * ry * x * x;
    let k = ((rx * rx * ry * ry - q).max(0.0) / q).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (ux, uy) = (k * rx * y / ry, -k * ry * x / rx);
    let (cx, cy) = (c * ux - s * uy + (from.0 + to.0) / 2.0, s * ux + c * uy + (from.1 + to.1) / 2.0);
    let a0 = ((y - uy) / ry).atan2((x - ux) / rx);
    let mut turn = ((-y - uy) / ry).atan2((-x - ux) / rx) - a0;
    let tau = std::f32::consts::TAU;
    if sweep && turn < 0.0 { turn += tau } else if !sweep && turn > 0.0 { turn -= tau }
    let n = (turn.abs() / (tau / 4.0) - 1e-3).ceil().max(1.0) as usize;
    let d = turn / n as f32;
    let h = 4.0 / 3.0 * (d / 4.0).tan();
    let at = |x: f32, y: f32| (cx + c * rx * x - s * ry * y, cy + s * rx * x + c * ry * y);
    (0..n).map(|i| {
        let (a, b) = (a0 + d * i as f32, a0 + d * (i + 1) as f32);
        let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos());
        Seg::C(at(ca - h * sa, sa + h * ca), at(cb + h * sb, sb - h * cb), if i + 1 == n { to } else { at(cb, sb) })
    }).collect()
}
/// Parses the subset of SVG path syntax that the icons use.
pub fn svg(d: &str) -> Vec<Seg> {
    let b = d.as_bytes();
    let (mut i, mut out) = (0, Vec::new());
    let (mut cur, mut start, mut ctl, mut turn): (P, P, Option<P>, Option<P>) = ((0.0, 0.0), (0.0, 0.0), None, None);
    let mut cmd = b'M';
    let skip = |i: &mut usize| while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') { *i += 1 };
    let num = |i: &mut usize| -> f32 {
        skip(i);
        let s = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') { *i += 1 }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
            dot |= b[*i] == b'.';
            *i += 1;
        }
        d[s..*i].parse().unwrap_or(0.0)
    };
    let flag = |i: &mut usize| -> bool {
        skip(i);
        *i += 1;
        b.get(*i - 1) == Some(&b'1')
    };
    loop {
        skip(&mut i);
        if i >= b.len() { break }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        let o = if rel { cur } else { (0.0, 0.0) };
        let pt = |i: &mut usize| { let x = num(i); (o.0 + x, o.1 + num(i)) };
        let (mut keep, mut bend) = (None, None);
        match cmd.to_ascii_uppercase() {
            b'M' => { cur = pt(&mut i); start = cur; out.push(M(cur)); cmd = if rel { b'l' } else { b'L' } }
            b'L' => { cur = pt(&mut i); out.push(L(cur)) }
            b'H' => { cur.0 = o.0 + num(&mut i); out.push(L(cur)) }
            b'V' => { cur.1 = o.1 + num(&mut i); out.push(L(cur)) }
            b'C' => { let (a, c) = (pt(&mut i), pt(&mut i)); cur = pt(&mut i); out.push(C(a, c, cur)); keep = Some(c) }
            b'S' => { let a = ctl.map_or(cur, |k| (2.0 * cur.0 - k.0, 2.0 * cur.1 - k.1)); let c = pt(&mut i); cur = pt(&mut i); out.push(C(a, c, cur)); keep = Some(c) }
            // Curves with one handle become ones with two: not everything that draws an outline knows them.
            b'Q' | b'T' => {
                let (from, a) = (cur, if cmd.eq_ignore_ascii_case(&b'Q') { pt(&mut i) } else { turn.map_or(cur, |k| (2.0 * cur.0 - k.0, 2.0 * cur.1 - k.1)) });
                cur = pt(&mut i);
                let near = |p: P| (p.0 + (a.0 - p.0) * 2.0 / 3.0, p.1 + (a.1 - p.1) * 2.0 / 3.0);
                out.push(C(near(from), near(cur), cur));
                bend = Some(a);
            }
            b'A' => { let r = (num(&mut i), num(&mut i)); let rot = num(&mut i); let (lg, sw) = (flag(&mut i), flag(&mut i)); cur = pt(&mut i); out.push(A(r, rot, lg, sw, cur)) }
            b'Z' => { out.push(Z); cur = start }
            _ => break,
        }
        (ctl, turn) = (keep, bend);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ends(p: &[Seg]) -> Vec<P> {
        p.iter().filter_map(|s| match *s { M(p) | L(p) | Q(_, p) | C(_, _, p) | A(_, _, _, _, p) => Some(p), Z => None }).collect()
    }
    #[test]
    fn arcs_become_true_circles() {
        for (large, sweep, to) in [(false, true, (0.0, 10.0)), (true, true, (0.0, 10.0)), (true, false, (0.0, 10.0)), (false, false, (-10.0, 0.0001))] {
            let mut last = (10.0, 0.0);
            let curves = arc(last, Seg::A((10.0, 10.0), 0.0, large, sweep, to));
            // All four ways share this start; find the centre from the first curve's end and check the radius along the way.
            let centre = if large == sweep || to.0 != 0.0 { if large && sweep { (10.0, 10.0) } else { (0.0, 0.0) } } else if large { (0.0, 0.0) } else { (0.0, 0.0) };
            for c in &curves {
                let Seg::C(a, b, p) = *c else { panic!() };
                let mid = (0.125 * (last.0 + 3.0 * a.0 + 3.0 * b.0 + p.0), 0.125 * (last.1 + 3.0 * a.1 + 3.0 * b.1 + p.1));
                let r = ((mid.0 - centre.0) as f32).hypot(mid.1 - centre.1);
                assert!((r - 10.0).abs() < 0.01, "{large} {sweep} {to:?}: {r}");
                last = p;
            }
            assert_eq!(last, to);
            assert_eq!(curves.len(), if large { 3 } else if to.0 == 0.0 { 1 } else { 2 });
        }
    }
    #[test]
    fn body_is_symmetric_and_reaches_its_size() {
        for (h, r, e) in [(36.0, 14.0, 10.0), (236.0, 38.0, 17.0), (36.0, 18.0, -18.0)] {
            let pts = ends(&notch(460.0, 400.0, h, r, e, 0.0));
            let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
            assert!((lo + hi - 920.0).abs() < 0.01);
            let want = if e > 0.0 { 200.0 + e * 1.6 } else { 200.0 };
            assert!((hi - 460.0 - want).abs() < 0.01, "{hi}");
            assert!((pts.iter().map(|p| p.1).fold(0.0, f32::max) - h).abs() < 0.01);
        }
    }
    #[test]
    fn every_icon_parses_and_stays_in_its_box() {
        for (n, d) in crate::icons::ICONS {
            let s = svg(d);
            assert!(s.len() > 1, "{n}");
            assert!(d.chars().all(|c| !c.is_ascii_alphabetic() || "MLHVCSQTAZ".contains(c.to_ascii_uppercase())), "{n} has a curve that is not known");
            for p in ends(&s) {
                assert!((-0.5..=24.5).contains(&p.0) && (-0.5..=24.5).contains(&p.1), "{n}: {p:?}");
            }
        }
    }
    #[test]
    fn a_smooth_curve_goes_on_from_the_one_before() {
        let s = svg("M12 3q1 4 4 6.5t3 5.5");
        assert!(matches!(s[2], C(a, b, p) if (a.0 - 18.0).abs() < 1e-4 && (b.1 - 13.0).abs() < 1e-4 && p == (19.0, 15.0)), "{:?}", ends(&s));
    }
    #[test]
    fn neck_breaks_when_the_drop_is_far() {
        assert!(neck(100.0, 18.0, 112.0, 17.0, 1.0).is_some());
        assert!(neck(100.0, 18.0, 140.0, 17.0, 1.0).is_none());
    }
}
