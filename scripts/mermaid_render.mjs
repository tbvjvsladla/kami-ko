// Mermaid 배치 라이브러리를 프로젝트 내부에서만 해석한다.
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const root = process.env.KAMI_RUNTIME_ROOT;
if (!root) throw Error('KAMI_RUNTIME_ROOT가 없습니다. kami-ko 진입점을 사용하세요.');
const {renderMermaidSVG} = await import(pathToFileURL(join(root,'node_modules/beautiful-mermaid/dist/index.js')));
process.stdout.write(renderMermaidSVG(readFileSync(0, 'utf8'), {
  bg:'#f5f4ed',fg:'#141413',line:'#504e49',accent:'#1B365D',muted:'#6b6a64',surface:'#faf9f5',border:'#e8e6dc',
  font:'Pretendard',padding:12,nodeSpacing:20,layerSpacing:30
}));
