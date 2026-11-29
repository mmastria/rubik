const {chromium}=require('playwright');const path=require('path');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-webgl','--ignore-gpu-blocklist']});
const p=await (await b.newContext({viewport:{width:390,height:844}})).newPage();const errs=[];p.on('pageerror',e=>errs.push(e.message));
await p.goto('file://'+path.resolve(__dirname,'../dist/rubik.html'));await p.waitForTimeout(1500);
const info=async()=>p.evaluate(()=>{const v=__vm();return {off:[...document.querySelectorAll('#simAlg .tk.off, .tk.off')].map(e=>e.textContent),k:v.sim&&v.sim.controls&&v.sim.controls.label,all:[...document.querySelectorAll('.tk')].map(e=>e.textContent).join(' ')}});
async function run(on){
  await p.click('#setBtn').catch(()=>{});await p.waitForTimeout(300);
  const c=await p.$('#setNoRot');if(await c.isChecked()!==on)await c.click();
  await p.click('#setOk');await p.waitForTimeout(300);}
await run(true);

const res=await p.evaluate(async()=>{
  const out=[];
  for(const tab of document.querySelectorAll('[id^=tab-]')){tab.click();await new Promise(r=>setTimeout(r,200));
    const n=__vm().lists?Object.values(__vm().lists).length:0;
    const cards=document.querySelectorAll('.card');
    for(let i=0;i<Math.min(cards.length,60);i++){ __send({t:'CardClick',stage:tab.id.slice(4),i});await new Promise(r=>setTimeout(r,60));
      const v=__vm().sim; if(!v) continue;
      const rot=[...document.querySelectorAll('#simCol .tk')].filter(e=>/^[xyz]/.test(e.textContent));
      if(rot.length){out.push({tab:tab.id,i,rot:rot.map(e=>e.textContent+(e.classList.contains('off')?'(off)':'')),label:v.controls.label,toks:[...document.querySelectorAll('#simCol .tk:not(.off)')].length});__send({t:'SimBack'});break;}
      __send({t:'SimBack'});}
  }
  return out;});
console.log(JSON.stringify(res));
console.log(errs);
await b.close();})();
