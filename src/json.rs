//! Reads the answers of servers. Just enough of it, and never deeper or larger than what is expected.
#[derive(Clone, PartialEq, Debug)]
pub enum Json { None, Bool(bool), Num(f64), Str(String), List(Vec<Json>), Map(Vec<(String, Json)>) }
const NONE: Json = Json::None;
impl Json {
    pub fn read(text: &str) -> Option<Self> { let mut p = Parser { b: text.as_bytes(), i: 0 }; let v = p.value(0)?; p.space(); (p.i == p.b.len()).then_some(v) }
    pub fn get(&self, key: &str) -> &Json { match self { Self::Map(m) => m.iter().find(|p| p.0 == key).map_or(&NONE, |p| &p.1), _ => &NONE } }
    pub fn list(&self) -> &[Json] { match self { Self::List(l) => l, _ => &[] } }
    pub fn num(&self) -> Option<f64> { match self { Self::Num(n) => Some(*n), _ => None } }
    pub fn str(&self) -> Option<&str> { match self { Self::Str(s) => Some(s), _ => None } }
}
struct Parser<'a> { b: &'a [u8], i: usize }
impl Parser<'_> {
    fn space(&mut self) { while self.b.get(self.i).is_some_and(|b| b.is_ascii_whitespace()) { self.i += 1 } }
    fn eat(&mut self, c: u8) -> Option<()> { self.space(); (self.b.get(self.i) == Some(&c)).then(|| self.i += 1) }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> { self.b[self.i..].starts_with(w.as_bytes()).then(|| { self.i += w.len(); v }) }
    fn value(&mut self, deep: u8) -> Option<Json> {
        if deep > 12 { return None }
        self.space();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = vec![];
                if self.eat(b'}').is_some() { return Some(Json::Map(m)) }
                loop { self.space(); let k = self.string()?; self.eat(b':')?; m.push((k, self.value(deep + 1)?)); if self.eat(b',').is_none() { self.eat(b'}')?; return Some(Json::Map(m)) } }
            }
            b'[' => {
                self.i += 1;
                let mut l = vec![];
                if self.eat(b']').is_some() { return Some(Json::List(l)) }
                loop { l.push(self.value(deep + 1)?); if self.eat(b',').is_none() { self.eat(b']')?; return Some(Json::List(l)) } }
            }
            b'"' => self.string().map(Json::Str),
            b't' => self.word("true", Json::Bool(true)), b'f' => self.word("false", Json::Bool(false)), b'n' => self.word("null", Json::None),
            _ => { let from = self.i; while self.b.get(self.i).is_some_and(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E')) { self.i += 1 } std::str::from_utf8(&self.b[from..self.i]).ok()?.parse().ok().filter(|n: &f64| n.is_finite()).map(Json::Num) }
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') { return None }
        self.i += 1;
        let mut out = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let c = match e {
                        b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' | b'f' => ' ',
                        b'u' => {
                            let four = |p: &mut Self| { let n = u32::from_str_radix(std::str::from_utf8(p.b.get(p.i..p.i + 4)?).ok()?, 16).ok()?; p.i += 4; Some(n) };
                            let a = four(self)?;
                            if (0xd800..0xdc00).contains(&a) && self.b[self.i..].starts_with(b"\\u") { self.i += 2; let b = four(self)?; char::from_u32(0x10000 + ((a - 0xd800) << 10) + (b.wrapping_sub(0xdc00) & 0x3ff)) } else { char::from_u32(a) }.unwrap_or('?')
                        }
                        c => c as char,
                    };
                    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => out.push(c),
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_servers_say() {
        let j = Json::read(r#" {"a":[1,-2.5e1,true,null,"\u05d7\u05d9\u05e4\u05d4 \"x\" \ud83d\ude00"],"b":{"c":{}} , "d":[]} "#).unwrap();
        assert_eq!((j.get("a").list()[1].num(), j.get("a").list()[4].str(), j.get("nothing").get("x")), (Some(-25.0), Some("חיפה \"x\" 😀"), &Json::None));
        for bad in ["", "{", "[1,]", "{\"a\" 1}", "\"\\u12\"", "nul", "1 2", "[1e999]", &"[".repeat(5000), "\"\\ud83d\\u\""] { assert_eq!(Json::read(bad), None, "{bad}") }
    }
}
