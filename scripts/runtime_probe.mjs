// 실제 해석된 Node 모듈·브라우저 경로와 두 렌더러를 확인한다.
import {existsSync, realpathSync} from 'node:fs';
import {join, relative, isAbsolute, sep} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createRequire} from 'node:module';
const inside = (root, path) => { const rel = relative(root,path); return rel !== '..' && !rel.startsWith('..'+sep) && !isAbsolute(rel); };
const major = Number.parseInt(process.versions.node.split('.')[0], 10);
if (!Number.isInteger(major) || major < 20 || major === 21) {
  throw Error(`지원하지 않는 Node.js 버전: ${process.versions.node} (Node 20 LTS 또는 22+ 필요)`);
}
const root = realpathSync(process.env.KAMI_RUNTIME_ROOT);
const require = createRequire(pathToFileURL(join(root,'package.json')));
const paths = {};
for (const name of ['beautiful-mermaid', '@mathjax/src', 'puppeteer']) {
  const path = realpathSync(name === 'beautiful-mermaid' ? join(root, 'node_modules/beautiful-mermaid/dist/index.js') : name === '@mathjax/src' ? require.resolve(name+'/package.json') : require.resolve(name));
  if (!inside(root,path)) throw Error('프로젝트 외부 모듈: '+path);
  paths[name] = path;
}
const {renderMermaidSVG} = await import(pathToFileURL(paths['beautiful-mermaid']));
const svg = renderMermaidSVG('flowchart LR\nA["한글 Raw"] --> B["검증 Check"]', {font:'Pretendard'});
if (!svg.includes('<svg')) throw Error('Mermaid 실제 렌더 실패');
const {default: puppeteer} = await import(pathToFileURL(paths.puppeteer));
const browser = realpathSync(await puppeteer.executablePath());
if (!inside(root,browser) || !existsSync(browser)) throw Error('프로젝트 브라우저 누락');
console.log(JSON.stringify({node:process.execPath,version:process.versions.node,modules:paths,browser,mermaid_rendered:true}));
