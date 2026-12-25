//! Draws a background into a picture file, for looking at it on any system.
//! scene ID WIDTH HEIGHT OUT.ppm [RAW-DIR] [look line] : RAW-DIR holds ID.pic, ID.plate, ID.mask and moon as "WIDTH HEIGHT BYTES\n" and rows.
use noon::scene::*;
fn load(p: &str) -> Sheet {
    let b = std::fs::read(p).expect(p);
    let i = b.iter().position(|c| *c == b'\n').unwrap();
    let v: Vec<usize> = std::str::from_utf8(&b[..i]).unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
    Sheet { w: v[0], h: v[1], n: v[2], data: b[i + 1..].to_vec() }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (s, w, h) = (scene(&a[1]).expect("no such background"), a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap());
    let dir = a.get(5).map_or(".", |s| s.as_str());
    // SKY[,name=value]… changes the look by name; the layers then go out raw, for putting real letters between them.
    let raw = a.len() > 6 && !a[6].starts_with("look ") || a.len() == 6 && !a[4].ends_with(".ppm");
    let look = a.get(6).map_or(s.look(), |l| if raw { by_name(s, l) } else { Look::read(l, s) });
    let photo = (s.paint == Paint::Photo).then(|| Photo::new(load(&format!("{dir}/{}.plate", s.id)), load(&format!("{dir}/{}.mask", s.id))));
    let moon = load(&format!("{dir}/moon"));
    let mut all = if photo.is_some() { load(&format!("{dir}/{}.pic", s.id)).small(w, h).data } else { vec![0; w * h * 4] };
    let mut over = vec![0; w * h * 4];
    let t = std::time::Instant::now();
    Bake::new(s, &look, photo.as_ref(), Some(&moon), (w, h), (0, 0, w, h), 0.5, true).draw(0, &mut all, &mut over, false);
    if !raw { println!("{} {:.0} ms", s.id, t.elapsed().as_secs_f32() * 1000.0) }
    if raw {
        let (c, at) = (look_ink(s, &look), s.desk().get(0).unwrap().at.unwrap());
        println!("{} {:.0} {} {} {} {} {} {} {}", s.id, t.elapsed().as_secs_f32() * 1000.0, c[0], c[1], c[2], at.0, at.1, at.2, s.font);
        std::fs::write(format!("{}.all", a[4]), &all).unwrap();
        return std::fs::write(format!("{}.over", a[4]), &over).unwrap();
    }
    // Letters stand in as a block, to see what lies in front of them.
    let c = look_ink(s, &look);
    let cover: Vec<u8> = (0..w * h).map(|i| { let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32); let (cx, cy, z) = s.desk().get(0).unwrap().at.unwrap(); if (y - cy).abs() < z * 0.36 && (x - cx).abs() < z * 0.5 && ((x - cx) / (z * 0.2)).rem_euclid(1.0) > 0.25 { 255 } else { 0 } }).collect();
    letters(&mut all, &over, &cover, c, s.alpha());
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    for p in all.chunks_exact(4) { out.extend([p[2], p[1], p[0]]) }
    std::fs::write(&a[4], out).unwrap();
}
fn by_name(s: &Scene, l: &str) -> Look {
    let mut k = s.look();
    for (i, w) in l.split([',', ':']).enumerate() {
        let Some((n, v)) = w.split_once('=') else { if i == 0 && !w.is_empty() { k = s.under(&k, w) } continue };
        let v: f32 = v.parse().unwrap();
        match n { "warm" => k.warm = v, "light" => k.light = v, "haze" => k.haze = v, "stars" => k.stars = v, "moon" => k.moon = v > 0.0, "mx" => k.mx = v, "my" => k.my = v, "mr" => k.mr = v, "a" => k.a = v, "b" => k.b = v, "d" => k.d = v, "depth" => k.depth = v as u8, "seed" => k.seed = v as u8, _ => panic!("{n}") }
    }
    s.tame(&k)
}
fn look_ink(s: &Scene, l: &Look) -> C3 { let (c, g) = (s.ink(l.sky), grade(l)); [16, 8, 0].map(|k| (c >> k & 255) as f32 / 255.0).iter().zip(g).map(|(a, b)| a * b).collect::<Vec<_>>().try_into().unwrap() }
