//! front WEIGHTS NAMES PIC OUT CUT... : how near everything in a picture is, and what stands in front of a clock at each CUT.
//! PIC is "WIDTH HEIGHT 4\n" and rows of blue, green, red and one more. Writes OUT.z, OUT.CUT.m and OUT.CUT.f the same way.
use noon::{depth, front, scene::Sheet};
use std::time::Instant;
fn load(p: &str) -> Sheet {
    let b = std::fs::read(p).expect(p); let i = b.iter().position(|c| *c == b'\n').unwrap();
    let v: Vec<usize> = std::str::from_utf8(&b[..i]).unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
    Sheet { w: v[0], h: v[1], n: v[2], data: b[i + 1..].to_vec() }
}
fn save(p: &str, w: usize, h: usize, n: usize, d: &[u8]) { let mut o = format!("{w} {h} {n}\n").into_bytes(); o.extend(d); std::fs::write(p, o).unwrap() }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let pic = load(&a[3]); let z = format!("{}.z", a[4]);
    let d = if let Ok(m) = std::fs::metadata(&z) && m.len() > 0 { let s = load(&z); front::Deep { w: s.w, h: s.h, z: s.data } } else {
        let (raw, names) = (std::fs::read(&a[1]).unwrap(), std::fs::read_to_string(&a[2]).unwrap());
        let t = Instant::now(); let d = depth::of(&pic, &depth::Weights::new(&raw, &names), 4); println!("depth {}x{} {:?}", d.w, d.h, t.elapsed()); save(&z, d.w, d.h, 1, &d.z); d };
    let t = Instant::now(); let c = front::Cutter::new(&pic, &d); print!("ready {:?}", t.elapsed()); let q = c.near(); save(&format!("{}.q", a[4]), q.w, q.h, 1, &q.data);
    let t = Instant::now(); let p = c.place(); println!("  place {:?} {p:?}", t.elapsed());
    std::fs::write(format!("{}.place", a[4]), format!("{} {} {} {} {}", p.x, p.y, p.s, p.cut, p.light)).unwrap();
    let mine = [format!("{:.3}", p.cut)];
    for cut in if a.len() > 5 { &a[5..] } else { &mine } {
        let t = Instant::now(); let m = c.front(cut.parse().unwrap()); let t1 = t.elapsed(); let f = c.plate(&m); println!("  {cut}: front {t1:?}, under it {:?}", t.elapsed() - t1);
        save(&format!("{}.{cut}.m", a[4]), m.w, m.h, 1, &m.data); save(&format!("{}.{cut}.f", a[4]), f.w, f.h, 4, &f.data);
    }
}
