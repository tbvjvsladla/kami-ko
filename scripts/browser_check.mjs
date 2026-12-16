// 프로젝트 Puppeteer에서 실제 폰트·이미지·표·노트의 표시를 검사한다.
import fs from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';
const runtime = process.env.KAMI_RUNTIME_ROOT;
const require = createRequire(pathToFileURL(path.join(runtime,'package.json')));
const {default: puppeteer} = await import(pathToFileURL(require.resolve('puppeteer')));
const base = path.resolve(process.argv[2]);
const noSandbox = process.env.KAMI_BROWSER_NO_SANDBOX === '1';
const browser = await puppeteer.launch({headless:true,args:['--disable-dev-shm-usage', ...(noSandbox ? ['--no-sandbox'] : [])]});
const result = [];
try {
  for (const name of (await fs.readdir(base)).filter(n=>n.endsWith('.html')&&!n.endsWith('.docx-source.html'))) {
    const page = await browser.newPage();
    const external = [], errors = [];
    await page.setRequestInterception(true);
    page.on('request',req=>{
      if (/^https?:/i.test(req.url())) { external.push(req.url()); req.abort(); }
      else req.continue();
    });
    page.on('pageerror',e=>errors.push(e.message));
    await page.setViewport({width:1400,height:900});
    await page.goto(pathToFileURL(path.join(base,name)).href,{waitUntil:'networkidle0',timeout:120000});
    await page.evaluate(()=>document.fonts.ready);
    const views=[];
    for (const width of [1400,800]) {
      await page.setViewport({width,height:900});
      const state = await page.evaluate(async()=>{
        await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
        const overflow=[...document.querySelectorAll('.txt,td,th')].filter(e=>e.scrollWidth>e.clientWidth+2 || e.scrollHeight>e.clientHeight+2).map(e=>e.textContent.trim().slice(0,120));
        const missing=[...document.images].filter(i=>!i.complete||i.naturalWidth===0).map(i=>i.alt);
        const fonts=[...document.fonts].map(f=>({family:f.family,weight:f.weight,status:f.status}));
        document.querySelectorAll('details.notes').forEach(e=>e.open=true);
        const notes=[...document.querySelectorAll('details.notes')].map(e=>({open:e.open,text:e.querySelector('pre').textContent}));
        document.querySelectorAll('details.notes').forEach(e=>e.open=false);
        const typography = selector => {
          const element = document.querySelector(selector);
          if (!element) return null;
          const style = getComputedStyle(element);
          return [parseFloat(style.fontSize), parseFloat(style.lineHeight)/parseFloat(style.fontSize)];
        };
        const grids = [...document.querySelectorAll('svg.kami-grid')].map(svg => {
          const view = svg.viewBox.baseVal;
          const rows = [...svg.querySelectorAll('g[role=row]')].map(row =>
            [...row.querySelectorAll('g[data-col]')].map(cell => {
              const left = Number(cell.dataset.left), right = Number(cell.dataset.right);
              const lines = [...cell.querySelectorAll('text')].map(t => {
                const {x,y,width,height} = t.getBBox();
                const style = getComputedStyle(t);
                const box = t.getBoundingClientRect(), frame = svg.getBoundingClientRect();
                const scale = frame.width / view.width;
                if (t.textContent.trim() && (x < left-1 || x+width > right+1 || y < -1 ||
                    y+height > view.height+1 || box.left < frame.left+left*scale-1 ||
                    box.right > frame.left+right*scale+1 || box.top < frame.top-1 || box.bottom > frame.bottom+1 ||
                    !width || !height || style.fill==='none' || parseFloat(style.fillOpacity) <= 0 ||
                    !t.checkVisibility({opacityProperty:true,visibilityProperty:true}))) {
                  overflow.push(t.textContent);
                }
                return {text:t.textContent,x,y,width,height,size:parseFloat(style.fontSize),
                        weight:Number(style.fontWeight),anchor:style.textAnchor};
              });
              return {left,right,lines};
            }));
          const rect = svg.getBoundingClientRect();
          const slide = svg.closest('.slide')?.getBoundingClientRect();
          if (!rect.width || !rect.height || (slide && (rect.right>slide.right+1 || rect.bottom>slide.bottom+1))) {
            overflow.push(svg.getAttribute('aria-label'));
          }
          return {label:svg.getAttribute('aria-label'),rows};
        });
        return {overflow,missing,fonts,notes,grids,body:typography('body'),meta:typography('.cover-meta'),
                slides:document.querySelectorAll('.slide').length,tables:document.querySelectorAll('table').length+grids.length};
      });
      views.push({width,...state});
    }
    const review=path.join(base,'verification');
    await fs.mkdir(review,{recursive:true});
    await page.setViewport({width:1400,height:900});
    await page.screenshot({path:path.join(review,name+'.browser.png')});
    const elements=await page.$$('.slide, figure.kami-visual, main svg.kami-grid');
    const figures=[];
    for(let index=0;index<elements.length;index++){
      const file=name+'.item-'+String(index+1).padStart(3,'0')+'.png';
      await elements[index].screenshot({path:path.join(review,file)});
      figures.push({index:index+1,screenshot:file});
    }
    result.push({file:name,views,external,errors,figures});
    await page.close();
  }
} finally { await browser.close(); }
const report={browser:await puppeteer.executablePath(),chromium_sandbox:!noSandbox,files:result};
await fs.writeFile(path.join(base,'verification/browser.json'),JSON.stringify(report,null,2));
const failed=result.some(r=>r.external.length||r.errors.length||r.views.some(v=>v.overflow.length||v.missing.length||!v.fonts.some(f=>f.family==='Pretendard'&&f.status==='loaded')));
process.stdout.write(JSON.stringify({files:result.length,failed,report:path.join(base,'verification/browser.json')}));
if(failed)process.exitCode=1;
