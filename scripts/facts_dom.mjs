import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import path from 'node:path';

const require = createRequire(path.join(process.env.KAMI_RUNTIME_ROOT, 'package.json'));
const {default: puppeteer} = await import(pathToFileURL(require.resolve('puppeteer')));
const chunks = [];
for await (const chunk of process.stdin) chunks.push(chunk);
const expectedMath = JSON.parse(Buffer.concat(chunks).toString("utf8"));
// `compose`의 HTML은 호출자가 만든다. 그때만 자리마다 자기 글만 읽고, 자리 밖의 보이는 글을 거절한다.
const compose = process.argv[3] === 'compose';

/** 대조하려고 읽은 글이 아닌데 보이는 글을 찾는다. 브라우저 안에서 실행된다. */
function unread() {
  const {read, isShown, textNodes} = globalThis.kami;
  const found = textNodes(document.body)
    .filter(node => !read.has(node) && isShown(node) && !node.parentElement.closest('section.slide + details > summary'))
    .map(node => node.data.trim());
  // CSS로 넣은 글은 원자료의 어느 글도 아니다. 기호와 `counter()`는 목록 모양이므로 둔다.
  function addCss(value) {
    const strings = value.replace(/url\("(?:[^"\\]|\\.)*"\)/g, '').match(/"(?:[^"\\]|\\.)*"/g) ?? [];
    const added = strings.map(string => string.slice(1, -1)).join('');
    if (/[\p{L}\p{N}]/u.test(added)) found.push(added);
  }
  for (const el of [document.body, ...document.body.querySelectorAll('*')]) {
    if (!el.checkVisibility({opacityProperty:true, visibilityProperty:true})) continue;
    for (const part of ['::before', '::after', '::marker']) {
      const style = getComputedStyle(el, part);
      if (style.display !== 'none') addCss(style.content);
    }
    const style = getComputedStyle(el);
    if (style.display === 'list-item') addCss(style.listStyleType);
  }
  return found;
}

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
  const result = await page.evaluate((expected, compose) => {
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
    // 접은 `details`의 내용도 독자가 펴서 볼 수 있고 PDF에는 펴진 채로 나온다.
    if (compose) document.querySelectorAll('details').forEach(details => { details.open = true; });
    // 읽은 텍스트 노드. 따로 실행하는 `unread`가 읽도록 전역에 둔다.
    const read = new Set();
    function textNodes(el) {
      const nodes = [], walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) if (walker.currentNode.data.trim()) nodes.push(walker.currentNode);
      return nodes;
    }
    function isShown(node) {
      const range = document.createRange();
      range.selectNodeContents(node);
      return node.parentElement.checkVisibility({opacityProperty:true, visibilityProperty:true}) &&
        [...range.getClientRects()].some(box => box.width && box.height);
    }
    globalThis.kami = {read, isShown, textNodes};
    const markRead = nodes => nodes.forEach(node => read.add(node));
    /** 안에 든 다른 글 자리와 표를 뺀, 지금 화면에 보이는 글을 읽는다. */
    function readOwnText(el, places) {
      const nested = [...el.querySelectorAll(places)];
      const styles = nested.map(node => node.getAttribute('style'));
      nested.forEach(node => node.style.setProperty('display', 'none', 'important'));
      const text = el.innerText;
      markRead(textNodes(el).filter(isShown));
      nested.forEach((node, i) => styles[i] === null ? node.removeAttribute('style') : node.setAttribute('style', styles[i]));
      return text;
    }
    // `<br>`과 블록 경계에서 줄을 나눈다. 빈 줄은 버린다.
    function cellLines(cell) {
      const parts = [];
      function visit(node) {
        if (node.nodeType === Node.TEXT_NODE) {
          const keepsLines = getComputedStyle(node.parentElement).whiteSpace.startsWith('pre');
          parts.push(node.data.replace(keepsLines ? /[^\S\n]+/g : /\s+/g, ' '));
        } else if (node.nodeName === 'BR') parts.push('\n');
        else if (node.nodeType === Node.ELEMENT_NODE) {
          const edge = /^(inline|none|contents)/.test(getComputedStyle(node).display) ? '' : '\n';
          parts.push(edge);
          node.childNodes.forEach(visit);
          parts.push(edge);
        }
      }
      cell.childNodes.forEach(visit);
      return parts.join('').split('\n').map(line => line.trim()).filter(Boolean).join('\n');
    }
    return (slides.length ? slides : [document.body]).map(root => {
      const text = [], blocks = [], algorithms = {};
      let formula = 0, visual = 0;
      const headings = compose ? 'h1,h2,h3' : 'h1,h2,h3,h4,h5,h6';
      const selector = '.cover-title,.cover-meta,' + within(headings + ',p,li,figcaption');
      const rich = !slides.length && expected !== null;
      const elements = root.querySelectorAll(slides.length ? '.txt' : selector + ',' + within('pre,img'));
      const places = (slides.length ? '.txt' : selector) + ',table';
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
        if (compose) {
          const own = readOwnText(el, places);
          if (!own.trim()) continue;
          check(el);
          text.push(own);
          continue;
        }
        // 안쪽 목록과 문단은 따로 읽는다. DOCX에서도 저마다 한 문단이다.
        const nested = places + ',pre';
        if (!slides.length && el.querySelector(nested)) {
          const own = readOwnText(el, nested);
          if (!own.trim() && ![...el.querySelectorAll('mjx-container')].some(math => math.parentElement.closest(nested) === el)) continue;
          if (!rich) {
            check(el);
            text.push(own);
            continue;
          }
        }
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
          else if (node === el || !node.matches?.(nested)) node.childNodes.forEach(visit);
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
                  markRead(textNodes(t));
                }
                return [...cell.querySelectorAll('text')].map(t => t.textContent).join('');
              }));
          }
          return [...el.querySelectorAll('tr')].map(row =>
            [...row.querySelectorAll(':scope > th, :scope > td')].map(cell => {
              if (cell.textContent.trim()) check(cell);
              markRead(textNodes(cell));
              if (compose) return cellLines(cell);
              return cell.textContent.trim().replace(/\s+/g, ' ');
            }));
        });
      const images = [...root.querySelectorAll('img')].filter(el=>!el.closest('details') && !el.closest('.cover-logo')).map(el=>{
        check(el);
        if (!el.complete || !el.naturalWidth) throw Error('missing '+el.alt);
        return el.src;
      });
      const after = root.nextElementSibling;
      const notes = compose && !after?.matches('details') ? null : after?.querySelector('pre');
      if (notes) markRead(textNodes(notes));
      return {text,blocks,algorithms,tables,images,notes:notes?.textContent};
    });
  }, expectedMath, compose);
  // 화면과 인쇄 중 한쪽에만 보이는 글도 찾는다.
  for (const media of compose ? ['screen', 'print'] : []) {
    await page.emulateMediaType(media);
    const found = await page.evaluate(unread);
    if (found.length) throw Error(`text outside compared places: ${found.join(' | ').slice(0, 300)}`);
  }
  process.stdout.write(JSON.stringify(result));
} finally {
  await browser.close();
}
