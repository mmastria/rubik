// Etapa 4: listas, configurações e simulador de casos, de ponta a ponta no navegador.
const {chromium}=require('playwright');const path=require('path');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-webgl','--ignore-gpu-blocklist']});
const p=await (await b.newContext({viewport:{width:390,height:844},deviceScaleFactor:2})).newPage();const errs=[];p.on('pageerror',e=>errs.push(e.message));p.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await p.goto('file://'+path.resolve(__dirname,'../dist/rubik.html'));await p.waitForTimeout(1500);
const out={};
out.tabs=await p.$$eval('.tab',t=>t.map(x=>x.textContent+(x.getAttribute('aria-selected')==='true'?'*':'')));
out.cards=await p.$$eval('section.pane',ps=>ps.map(p=>p.id+':'+p.querySelectorAll('.card').length));
out.trig=await p.$$eval('.ag .nm',n=>n.filter(x=>x.textContent).length);
await p.screenshot({path:path.resolve(__dirname,'../dist/e4_lista.png')});
// OLL tab, swipe a card, open it
await p.click('#tab-OLL');await p.waitForTimeout(300);
const plate=await p.$('#pane-OLL .card:nth-of-type(2) .plate');const bb=await plate.boundingBox();
await p.mouse.move(bb.x+bb.width*0.5,bb.y+bb.height*0.08);await p.mouse.down();await p.mouse.move(bb.x+bb.width*0.8,bb.y+bb.height*0.08,{steps:5});await p.mouse.up();await p.waitForTimeout(200);
out.arrowAfterSwipe=await p.evaluate(()=>document.querySelector('#pane-OLL .card:nth-of-type(2) .plate svg polygon').getAttribute('transform'));
await p.mouse.click(bb.x+bb.width*0.5,bb.y+bb.height*0.5);await p.waitForTimeout(400);
out.sheet=await p.evaluate(()=>({open:!document.getElementById('sheet').hidden,title:document.getElementById('sheetTitle').textContent,label:document.getElementById('stepLbl').textContent}));
await p.waitForTimeout(1600);
await p.click('#playBtn');
for(let i=0;i<80;i++){await p.waitForTimeout(250);const l=await p.textContent('#stepLbl');if(l.endsWith('✓'))break;}
out.end=await p.textContent('#stepLbl');
await p.screenshot({path:path.resolve(__dirname,'../dist/e4_sim.png')});
// edge taps
await p.click('#restartBtn');const cv=await (await p.$('#cv')).boundingBox();
await p.mouse.click(cv.x+cv.width-15,cv.y+cv.height*0.45);await p.waitForTimeout(900);
await p.mouse.click(cv.x+cv.width-15,cv.y+cv.height*0.45);await p.waitForTimeout(900);
out.afterEdge=await p.textContent('#stepLbl');
// settings -> ZZ
await p.click('#setBtn');await p.waitForTimeout(200);await p.click('#algBoxes .optBox:nth-child(6)');await p.click('#setOk');await p.waitForTimeout(500);
out.zzTabs=await p.$$eval('.tab',t=>t.map(x=>x.textContent+(x.getAttribute('aria-selected')==='true'?'*':'')));
// tap selected tab again -> free simulator with centres only
const sel=await p.$('.tab[aria-selected="true"]');await sel.click();await p.waitForTimeout(500);
out.free=await p.evaluate(()=>({title:document.getElementById('sheetTitle').textContent,coloured:__vm().sim.scene.stickers.filter(s=>s.c!=='g').length}));
await p.screenshot({path:path.resolve(__dirname,'../dist/e4_livre.png')});
console.log(JSON.stringify(out,null,1));console.log(errs);await b.close();})();
