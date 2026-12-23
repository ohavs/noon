#!/bin/sh
# Compares our Hebrew calendar with the one built into Node, day by day, 1950 to 2100.
cd "$(dirname "$0")/.." && cargo test --lib print_all -- --ignored --nocapture 2>/dev/null | grep -o '@.*' | node -e '
const names={"Tishri":"תשרי","Heshvan":"חשוון","Kislev":"כסלו","Tevet":"טבת","Shevat":"שבט","Adar I":"אדר א׳","Adar II":"אדר ב׳","Adar":"אדר","Nisan":"ניסן","Iyar":"אייר","Sivan":"סיוון","Tamuz":"תמוז","Av":"אב","Elul":"אלול"};
const f=new Intl.DateTimeFormat("en-u-ca-hebrew",{day:"numeric",month:"long",year:"numeric",timeZone:"UTC"});let n=0,bad=0;
for(const l of require("fs").readFileSync(0,"utf8").split("\n")){const m=l.match(/^@(\S+) (\d) (\d+) (.+) (\d+)$/);if(!m)continue;n++;const[y,mo,d]=m[1].split("-").map(Number),t=new Date(Date.UTC(y,mo-1,d)),p=Object.fromEntries(f.formatToParts(t).map(x=>[x.type,x.value]));if(t.getUTCDay()!=m[2]||p.year!=m[3]||names[p.month]!=m[4]||p.day!=m[5]){if(bad++<5)console.log(l,JSON.stringify(p))}}
console.log(n+" days, "+bad+" different")'
