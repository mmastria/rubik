// Etapa 5: simulador livre completo, no navegador.
const {chromium}=require('playwright');const path=require('path');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-webgl','--ignore-gpu-blocklist']});
const p=await (await b.newContext({viewport:{width:390,height:844},deviceScaleFactor:2})).newPage();const errs=[];p.on('pageerror',e=>errs.push(e.message));p.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await p.goto('file://'+path.resolve(__dirname,'../dist/rubik.html'));await p.waitForTimeout(1500);
const out={};const wait=async(f,ms=20000)=>{for(let i=0;i<ms/200;i++){if(await p.evaluate(f))return true;await p.waitForTimeout(200);}return false;};
await p.click('.tab[aria-selected="true"]');await p.waitForTimeout(500);
out.defaults=await p.evaluate(()=>[document.getElementById('lineBtn').getAttribute('aria-pressed'),document.getElementById('freeAlgs').getAttribute('aria-pressed')]);
await p.evaluate(()=>{document.getElementById('lineBtn').click();document.getElementById('freeAlgs').click()});
out.buttons=await p.$$eval('.fbtn',bs=>bs.map(b=>(b.textContent||b.getAttribute('aria-label'))+(b.hidden?'(oculto)':'')));
out.circlesHidden=await p.evaluate(()=>document.getElementById('cvOv').style.display);
out.circlesShown=await p.evaluate(()=>document.getElementById('cvOv').style.display);
// tap the top centre circle (positions are on screen; find the U centre marker)
const pos=await p.evaluate(()=>{const k=__vm().sim.circles.find(c=>c.txt==='Y'&&c.n[1]===1&&c.p[0]===0&&c.p[2]===0).key;const q=markerPos.get(k);const r=document.getElementById('cv').getBoundingClientRect();return {x:r.left+q.x*r.width,y:r.top+q.y*r.height};});
await p.mouse.click(pos.x,pos.y);await p.waitForTimeout(400);
out.circlesShown=await p.evaluate(()=>document.getElementById('cvOv').style.display);
out.pickCentre=await p.$$eval('#cvPick button',bs=>bs.map(b=>b.textContent));
await p.screenshot({path:path.resolve(__dirname,'../dist/e5_circulos.png')});
// paint the cube solved through the colour choice (each colour must be offered), then scramble and solve
out.painted=await p.evaluate(()=>{const want={'0,1,0':'Y','0,-1,0':'W','0,0,1':'R','0,0,-1':'O','1,0,0':'G','-1,0,0':'B'};let n=0;
  for(const c of __vm().sim.circles){ if(c.c) continue; __send({t:'FreeSticker',key:c.key}); const L=want[c.n.join(',')]; const pk=__vm().sim.pick; if(pk&&pk.options.some(o=>o.c===L)){__send({t:'FreeColour',key:c.key,c:L});n++;} }
  return n;});
await p.click('#freeScramble');await wait(()=>!document.getElementById('freeScramble').disabled&&__vm().sim.scene.stickers.some(s=>s.c!=='g'));
await p.waitForTimeout(300);
await p.click('#freeSolve');await wait(()=>__vm().sim.controls.enabled);
out.toastSolve=await p.evaluate(()=>document.getElementById('toast').hidden?'':document.getElementById('toast').textContent);
await p.click('#playBtn');await wait(()=>document.getElementById('stepLbl').textContent.endsWith('✓'),60000);
out.endPlain=await p.textContent('#stepLbl');
// Algs: scramble again (lupa / ? / scramble start from the cube as shown) and solve with the method
await p.click('#freeScramble');await wait(()=>!document.getElementById('freeScramble').disabled);await p.waitForTimeout(300);
await p.evaluate(()=>{if(document.getElementById('freeAlgs').getAttribute('aria-pressed')!=='true')document.getElementById('freeAlgs').click()});await p.click('#freeSolve');await wait(()=>__vm().sim.controls.enabled);
out.titles=await p.$$eval('.solTitle',t=>t.slice(0,4).map(x=>x.textContent));
out.toastAlgs=await p.evaluate(()=>document.getElementById('toast').hidden?'':document.getElementById('toast').textContent);
await p.screenshot({path:path.resolve(__dirname,'../dist/e5_algs.png')});
console.log(JSON.stringify(out,null,1));console.log(errs);await b.close();})();
