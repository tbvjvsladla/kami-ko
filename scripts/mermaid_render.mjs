// Mermaid 배치 라이브러리를 프로젝트 내부에서만 해석한다.
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
const root = process.env.KAMI_RUNTIME_ROOT;
if (!root) throw Error('KAMI_RUNTIME_ROOT가 없습니다. kami-ko 진입점을 사용하세요.');
const {renderMermaidSVG} = await import(pathToFileURL(join(root,'node_modules/beautiful-mermaid/dist/index.js')));
let source = readFileSync(0, 'utf8');
if (/^\s*stateDiagram(?:-v2)?\s*$/m.test(source)) {
  // 상태 ID 뒤 주석만 제거한다. 설명과 인용 문자열의 %%는 보존한다.
  source = source.replace(/^(\s*(?:\[\*\]|[\w\p{L}-]+)\s*-->\s*(?:\[\*\]|[\w\p{L}-]+))[ \t]*%%.*$/gmu, '$1');
}
const svg = renderMermaidSVG(source, {
  bg:'#f5f4ed',fg:'#141413',line:'#504e49',accent:'#1B365D',muted:'#6b6a64',surface:'#faf9f5',border:'#e8e6dc',
  font:'Pretendard',padding:12,nodeSpacing:20,layerSpacing:30
});
if (/viewBox="0 0 0 0"/.test(svg)) throw Error("Mermaid에서 표시할 관계를 찾지 못했습니다");
process.stdout.write(svg);
