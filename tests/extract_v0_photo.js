// Fixture: the v0 app reads a real photo; we keep the analysis canvas, GrabCut's hull, the camera and v0's readings per stage.
const {chromium}=require('playwright');const fs=require('fs');const path=require('path');
(async()=>{const photo=process.argv[2], v0=process.argv[3], out=process.argv[4];
const b=await chromium.launch();const p=await (await b.newContext({viewport:{width:390,height:844}})).newPage();
await p.goto('file://'+path.resolve(v0));await p.waitForTimeout(600);
const b64=fs.readFileSync(photo).toString('base64');const res={};
for(const stage of [null,'F2L','OLL','PLL']){
 const r=await p.evaluate(async([b64,stage])=>{ if(typeof closeRes==='function')closeRes(); if(stage){selectTab(stage);}else{ if(curTab){tabTap(curTab);} }
  loadCv();for(let i=0;i<400&&!cvReady();i++)await new Promise(r=>setTimeout(r,100));
  const img=new Image();await new Promise(r=>{img.onload=r;img.src='data:image/jpeg;base64,'+b64;});
  const c=document.getElementById('camPhoto'),x=c.getContext('2d',{willReadFrequently:true});x.fillStyle='#000';x.fillRect(0,0,640,640);
  const k=Math.min(640/img.naturalWidth,640/img.naturalHeight),w=img.naturalWidth*k,h=img.naturalHeight*k;x.drawImage(img,(640-w)/2,(640-h)/2,w,h);
  camRect={w:w/640,h:h/640,ox:(640-w)/1280,oy:(640-h)/1280};lastImg=img;camSheet.hidden=false;usePhoto(c);
  for(let i=0;i<100&&resSheet.hidden;i++)await new Promise(r=>setTimeout(r,200));
  let raw=reading&&reading.out&&reading.out.raw; if(!raw){const o=recognize(curTab,c,alignMap);raw=o.raw;}
  const grid={};VIS.forEach(([pp,n])=>{const k=skey(pp,n);const v=raw.viol&&raw.viol.get(k);grid[k]=v?('X'+(v.photo||'')):(raw.get(k)||'?');});
  const out=reading&&reading.out; const m=out&&out.matches?out.matches.map(x=>x.name):(out&&out.error?['ERR '+out.error]:[]);
  const px=stage===null?Array.from(c.getContext('2d').getImageData(0,0,640,640).data):null;
  return {grid,matches:m,hull:window.__gh,pcam:PCAM.slice(),rect:camRect,px};},[b64,stage]);
 if(r.px){fs.writeFileSync(out+'.rgba',Buffer.from(r.px));delete r.px;}
 res[String(stage)]=r;}
fs.writeFileSync(out+'.json',JSON.stringify(res));console.log(Object.entries(res).map(([k,v])=>k+': '+v.matches.slice(0,3).join(',')).join(' | '));
await b.close();})();
