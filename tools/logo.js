// renders the svg files to exact pixel sizes: node sizes.js SVGDIR OUTDIR
const {chromium}=require('playwright'),fs=require('fs');(async()=>{const [,,src,out]=process.argv;const b=await chromium.launch();const p=await b.newPage();
const one=async(f,w,h,o)=>{await p.setViewportSize({width:w,height:h});await p.setContent(`<style>*{margin:0}svg{display:block;width:${w}px;height:${h}px}</style>`+fs.readFileSync(`${src}/${f}.svg`,'utf8'));await p.screenshot({path:`${out}/${o}.png`,omitBackground:true})};
for(const s of [16,20,24,32]) await one('noon-icon-small',s,s,'i'+s);for(const s of [40,48,64,128,256,512]) await one('noon-icon',s,s,'i'+s);
const vb=fs.readFileSync(`${src}/noon-word.svg`,'utf8').match(/viewBox="-2 -2 ([\d.]+)/)[1];await one('noon-word',Math.round(vb*3),312,'word');await b.close()})()
