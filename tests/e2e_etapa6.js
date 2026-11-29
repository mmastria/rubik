// Etapa 6: leitura por foto no navegador (OpenCV real, foto real), comparada com a leitura do v0.
const {chromium}=require('playwright');const path=require('path');const fs=require('fs');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-webgl','--ignore-gpu-blocklist']});
const p=await (await b.newContext({viewport:{width:390,height:844},deviceScaleFactor:2})).newPage();const errs=[];p.on('pageerror',e=>errs.push(e.message));p.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await p.goto('file://'+path.resolve(__dirname,'../dist/rubik.html'));await p.waitForTimeout(1500);
const wait=async(f,ms=60000)=>{for(let i=0;i<ms/200;i++){if(await p.evaluate(f))return true;await p.waitForTimeout(200);}return false;};
const out={};const photo=process.argv[2]||path.resolve(__dirname,'../../photo_new.jpg');const fx=JSON.parse(fs.readFileSync(path.resolve(__dirname,'fixtures/foto1.json')));
await p.click('#tab-OLL');await p.waitForTimeout(300);
await p.click('#camBtn');await p.waitForTimeout(300);
out.camOpen=await p.evaluate(()=>!document.getElementById('camSheet').hidden);
await p.setInputFiles('#libFile',photo);
const t0=Date.now();out.read=await wait(()=>!document.getElementById('resSheet').hidden);out.ms=Date.now()-t0;
out.camNote=await p.textContent('#camNote');
await p.waitForTimeout(2000);
const rd=await p.evaluate(()=>__vm().reading);
out.title=rd&&rd.title;out.msg=rd&&rd.msg;out.markers=rd&&rd.markers.length;
let diff=0;if(rd)for(const m of rd.markers){const w=fx.OLL.grid[m.key];if(!w.startsWith('X')&&m.txt!==w)diff++;}out.diffV0=diff;
await p.screenshot({path:path.resolve(__dirname,'../dist/e6_leitura.png')});
// tap a marker -> colours
const pos=await p.evaluate(()=>{const m=__vm().reading.markers[4];const r=document.getElementById('resOv').getBoundingClientRect();return {x:r.left+r.width*m.p[0],y:r.top+r.height*m.p[1]};});
await p.mouse.click(pos.x,pos.y);await p.waitForTimeout(300);
out.colours=await p.$$eval('#resAlgs .colbtn',bs=>bs.map(b=>b.textContent));
await p.screenshot({path:path.resolve(__dirname,'../dist/e6_cores.png')});
// the same tab again: free reading -> simulator
await p.click('#tab-OLL');await p.waitForTimeout(500);
out.freeTitle=await p.textContent('#resTitle');
out.freeBtn=await p.evaluate(()=>!!document.querySelector('#resAlgs .freeSim'));
await p.click('#resAlgs .freeSim');await p.waitForTimeout(1500);
out.sim=await p.evaluate(()=>!document.getElementById('sheet').hidden&&!document.getElementById('freeSolve').hidden);
out.painted=await p.evaluate(()=>__vm().sim.scene.stickers.filter(s=>s.c!=='g').length);
out.toast=await p.evaluate(()=>document.getElementById('toast').hidden?'':document.getElementById('toast').textContent);
await p.screenshot({path:path.resolve(__dirname,'../dist/e6_simulador.png')});
out.errs=errs;console.log(JSON.stringify(out,null,1));await b.close();})();
