// v0 x v1: tamanho e tempo até a primeira tela (abas desenhadas) no mesmo navegador.
const {chromium}=require('playwright');const path=require('path');const fs=require('fs');
(async()=>{const b=await chromium.launch({args:['--use-gl=swiftshader','--enable-webgl','--ignore-gpu-blocklist']});const res={};
for(const [k,f] of [['v0',process.argv[2]],['v1',path.resolve(__dirname,'../dist/rubik.html')]]){const ts=[];
 for(let n=0;n<3;n++){const p=await (await b.newContext({viewport:{width:390,height:844}})).newPage();const t0=Date.now();
  await p.goto('file://'+path.resolve(f));await p.waitForFunction(()=>document.querySelectorAll('.tab').length>0&&document.querySelectorAll('.card').length>0,null,{timeout:60000});ts.push(Date.now()-t0);await p.close();}
 res[k]={bytes:fs.statSync(f).size,load_ms:ts};}
console.log(JSON.stringify(res));await b.close();})();
