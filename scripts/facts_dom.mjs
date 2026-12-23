import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import path from 'node:path';

const require = createRequire(path.join(process.env.KAMI_RUNTIME_ROOT, 'package.json'));
const {default: puppeteer} = await import(pathToFileURL(require.resolve('puppeteer')));
const chunks = [];
for await (const chunk of process.stdin) chunks.push(chunk);
const expectedMath = JSON.parse(Buffer.concat(chunks).toString("utf8"));
const browser = await puppeteer.launch({headless:true,
  args:process.env.KAMI_BROWSER_NO_SANDBOX === '1' ? ['--no-sandbox'] : []});
try {
  const page = await browser.newPage();
  await page.setViewport({width:1400, height:900});
  await page.setRequestInterception(true);
  const url = pathToFileURL(path.resolve(process.argv[2])).href;
  page.on('request', r => r.url() === url || r.url().startsWith('data:') ? r.continue() : r.abort());
  await page.goto(url);
  await page.evaluate(() => document.fonts.ready);
  const result = await page.evaluate(expected => {
    const probe = new OffscreenCanvas(1, 1).getContext('2d', {willReadFrequently:true});
    const visibleColors = new Map();
    function painted(color, opacity = 1) {
      if (color === 'none' || Number(opacity) <= 0) return false;
      if (!visibleColors.has(color)) {
        probe.clearRect(0, 0, 1, 1);
        // Invalid canvas colors leave fillStyle unchanged.
        probe.fillStyle = 'transparent';
        probe.fillStyle = color;
        probe.fillRect(0, 0, 1, 1);
        visibleColors.set(color, probe.getImageData(0, 0, 1, 1).data[3] > 0);
      }
      return visibleColors.get(color);
    }
    function check(el, cell) {
      el.scrollIntoView({block:'center',inline:'center'});
      const box = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      if (!el.checkVisibility({opacityProperty:true, visibilityProperty:true}) ||
          !box.width || !box.height || style.color === 'rgba(0, 0, 0, 0)' ||
          style.fill === 'none' && el.tagName === 'text' ||
          el.scrollWidth > el.clientWidth+2 && el.clientWidth > 0 && el.matches('.txt')) {
        throw Error('hidden/overflow '+el.textContent.slice(0,80));
      }
      if (cell) {
        const svg = el.ownerSVGElement, frame = svg.getBoundingClientRect();
        const scale = frame.width/svg.viewBox.baseVal.width;
        if (box.left < frame.left+scale*Number(cell.dataset.left)-1 ||
            box.right > frame.left+scale*Number(cell.dataset.right)+1 ||
            box.top < frame.top-1 || box.bottom > frame.bottom+1) throw Error('clipped '+el.textContent);
      }
      for (const x of [.08,.5,.92]) for (const y of [.25,.5,.75]) {
        const px = box.left+x*box.width, py = box.top+y*box.height;
        if (py < 0 || py >= innerHeight) continue;
        const top = document.elementFromPoint(px,py);
        if (!top || !el.contains(top)) throw Error('covered '+el.tagName+' by '+top?.tagName+' '+el.textContent.slice(0,80));
      }
      return box;
    }
    // 목차 앞 쪽도 본문이다.
    const within = names => names.split(',').flatMap(name => ['main', '.kami-before-toc'].map(root => `${root} ${name}`)).join(',');
    const slides = [...document.querySelectorAll('section.slide')];
    return (slides.length ? slides : [document.body]).map(root => {
      const text = [], blocks = [], algorithms = {};
      let formula = 0, visual = 0;
      const selector = '.cover-title,.cover-meta,' + within('h1,h2,h3,p,li,figcaption');
      const rich = !slides.length && expected !== null;
      const elements = root.querySelectorAll(slides.length ? '.txt' : selector + ',' + within('pre,img'));
      for (const el of elements) {
        if (!slides.length && el.closest('table')) continue;
        if (el.matches('img')) {
          if (rich) blocks.push([{visual: visual++}]);
          continue;
        }
        if (el.matches('pre')) {
          check(el);
          if (!rich) throw Error('undeclared code block');
          blocks.push({code: el.innerText});
          continue;
        }
        const row = el.parentElement.closest('.kami-algorithm');
        if (row) {
          if (!rich) throw Error('undeclared algorithm');
          const name = row.dataset.customStyle;
          const [,role,depth] = name.split('-');
          const number = row.querySelector('.line-number');
          const indent = ['body','last'].includes(role) ? 30+14*Number(depth) : 0;
          const box = el.getBoundingClientRect();
          if (Math.abs(box.left-row.getBoundingClientRect().left-indent*4/3) > 1 ||
              el.scrollWidth > el.clientWidth+2 || !!number !== !!indent ||
              number && check(number).right >= box.left)
            throw Error('algorithm indentation or number overlap');
          algorithms[blocks.length] = name;
        }
        if (!el.textContent.trim() && !el.querySelector('mjx-container')) continue;
        check(el);
        if (!rich) {
          text.push(el.innerText);
          continue;
        }
        const parts = [];
        function visit(node) {
          if (node.nodeType === Node.TEXT_NODE) {
            if (node.data.trim()) {
              const range = document.createRange();
              range.selectNodeContents(node);
              const parent = node.parentElement;
              if (!range.getBoundingClientRect().width ||
                  !parent.checkVisibility({opacityProperty:true, visibilityProperty:true}) ||
                  !painted(getComputedStyle(parent).webkitTextFillColor))
                throw Error('hidden report text');
            }
            parts.push(node.data);
          } else if (node.nodeName === 'MJX-CONTAINER') {
            const template = document.createElement('template');
            template.innerHTML = expected[formula];
            if (!node.isEqualNode(template.content.firstChild)) throw Error('math SVG '+formula);
            check(node);
            for (const svg of node.querySelectorAll(':scope > svg')) {
              const frame = svg.getBoundingClientRect();
              if (!frame.width || !frame.height) throw Error('empty math');
              for (const glyph of svg.querySelectorAll('path,text')) {
                const box = glyph.getBoundingClientRect();
                const style = getComputedStyle(glyph);
                if (!painted(style.fill, style.fillOpacity) &&
                    !(parseFloat(style.strokeWidth) > 0 && painted(style.stroke, style.strokeOpacity)))
                  throw Error('unpainted math glyph');
                if (!glyph.checkVisibility({opacityProperty:true,visibilityProperty:true}) ||
                    box.left < frame.left-1 || box.right > frame.right+1 ||
                    box.top < frame.top-1 || box.bottom > frame.bottom+1)
                  throw Error('hidden or clipped math glyph');
              }
            }
            parts.push({math:formula++});
          } else if (node.nodeName === 'BR') parts.push(' ');
          else node.childNodes.forEach(visit);
        }
        visit(el);
        blocks.push(parts);
      }
      if (!slides.length && root.querySelectorAll('mjx-container').length !== formula)
        throw Error('unexpected math');
      const tables = [...root.querySelectorAll('table, svg.kami-grid')]
        .filter(el => el.tagName.toLowerCase() === 'svg' || !el.closest('svg'))
        .map(el => {
          if (el.tagName.toLowerCase() === 'svg') {
            return [...el.querySelectorAll('g[role=row]')].map(row =>
              [...row.querySelectorAll('g[data-col]')].map(cell => {
                for (const t of cell.querySelectorAll('text')) {
                  if (!t.textContent.trim()) continue;
                  check(t, cell);
                }
                return [...cell.querySelectorAll('text')].map(t => t.textContent).join('');
              }));
          }
          return [...el.querySelectorAll('tr')].map(row =>
            [...row.querySelectorAll(':scope > th, :scope > td')].map(cell => {
              if (cell.textContent.trim()) check(cell);
              return cell.textContent.trim().replace(/\s+/g, ' ');
            }));
        });
      const images = [...root.querySelectorAll('img')].filter(el=>!el.closest('details') && !el.closest('.cover-logo')).map(el=>{
        check(el);
        if (!el.complete || !el.naturalWidth) throw Error('missing '+el.alt);
        return el.src;
      });
      return {text,blocks,algorithms,tables,images,notes:root.nextElementSibling?.querySelector('pre')?.textContent};
    });
  }, expectedMath);
  process.stdout.write(JSON.stringify(result));
} finally {
  await browser.close();
}
