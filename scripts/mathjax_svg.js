#!/usr/bin/env node
/* 표준 입력의 TeX 배열을 외부 자산이 필요 없는 SVG 배열로 변환한다.
 * 입력: [{"tex":"x^2", "display":true}, ...]
 * 출력: ["<mjx-container ...>...</mjx-container>", ...]
 */
const fs = require("fs");
const path = require("path");

const nodeMajor = Number.parseInt(process.versions.node.split(".")[0], 10);
if (!Number.isInteger(nodeMajor) || nodeMajor < 20 || nodeMajor === 21) {
  process.stderr.write(
    "MathJax render failed: strict LaTeX rendering requires Node.js 20 or Node.js 22+\n",
  );
  process.exit(1);
}

const runtimePackage = require("./mathjax-runtime/package.json");
const mathJaxVersion = runtimePackage.dependencies["@mathjax/src"];
// 홈 캐시나 전역 설치로 대체하지 않는다. Rust 진입점이 프로젝트 경로를 지정한다.
const mathRoot = process.env.KAMI_RUNTIME_ROOT;
if (!mathRoot || !path.isAbsolute(mathRoot)) {
  throw new Error("KAMI_RUNTIME_ROOT가 없습니다. kami-ko 진입점을 사용하세요.");
}
const modulesRoot = fs.realpathSync(path.join(mathRoot, "node_modules"));
const load = (id) => {
  const resolved = fs.realpathSync(require.resolve(id, { paths: [mathRoot] }));
  const relative = path.relative(modulesRoot, resolved);
  if (relative === ".." || relative.startsWith(".." + path.sep) || path.isAbsolute(relative)) {
    throw new Error("패키지 외부 MathJax 의존성: " + resolved);
  }
  return require(resolved);
};

const packageModules = [
  "ams/AmsConfiguration.js",
  "boldsymbol/BoldsymbolConfiguration.js",
  "braket/BraketConfiguration.js",
  "cancel/CancelConfiguration.js",
  "cases/CasesConfiguration.js",
  "centernot/CenternotConfiguration.js",
  "empheq/EmpheqConfiguration.js",
  "enclose/EncloseConfiguration.js",
  "extpfeil/ExtpfeilConfiguration.js",
  "gensymb/GensymbConfiguration.js",
  "mathtools/MathtoolsConfiguration.js",
  "mhchem/MhchemConfiguration.js",
  "newcommand/NewcommandConfiguration.js",
  "physics/PhysicsConfiguration.js",
  "tagformat/TagFormatConfiguration.js",
  "textcomp/TextcompConfiguration.js",
  "textmacros/TextMacrosConfiguration.js",
  "unicode/UnicodeConfiguration.js",
  "units/UnitsConfiguration.js",
  "upgreek/UpgreekConfiguration.js",
];
const packages = [
  "base", "ams", "boldsymbol", "braket", "cancel", "cases", "centernot",
  "empheq", "enclose", "extpfeil", "gensymb", "mathtools",
  "mhchem", "newcommand", "physics", "tagformat", "textcomp", "textmacros",
  "unicode", "units", "upgreek",
];

function parseSemver(version) {
  if (typeof version !== "string") {
    return null;
  }
  const match = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(version);
  if (!match) {
    return null;
  }
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

function satisfiesRange(installedVersion, requiredSpec) {
  const installed = parseSemver(installedVersion);
  if (!installed || typeof requiredSpec !== "string") {
    return false;
  }
  const isCaret = requiredSpec.startsWith("^");
  const required = parseSemver(isCaret ? requiredSpec.slice(1) : requiredSpec);
  if (!required) {
    return false;
  }
  const [major, minor, patch] = installed;
  const [reqMajor, reqMinor, reqPatch] = required;
  if (!isCaret) {
    return major === reqMajor && minor === reqMinor && patch === reqPatch;
  }
  if (reqMajor > 0) {
    return major === reqMajor && (minor > reqMinor || (minor === reqMinor && patch >= reqPatch));
  }
  if (reqMinor > 0) {
    return major === 0 && minor === reqMinor && patch >= reqPatch;
  }
  return major === 0 && minor === 0 && patch === reqPatch;
}

// MathJax positions the equation and its tag in two browser-sized viewports.
// Map their alignment points into the minimum intrinsic width for print.
function fixTaggedLayout(adaptor, node) {
  for (const root of adaptor.childNodes(node)) {
    if (adaptor.kind(root) !== "svg") continue;
    const box = adaptor.getAttribute(root, "data-mjx-viewBox");
    if (!box) continue;
    const width = Number(box.split(" ")[2]);
    const layers = adaptor.tags(root, "svg").filter(el =>
      adaptor.hasAttribute(el, "data-table") || adaptor.hasAttribute(el, "data-labels"));
    if (layers.length !== 2 || !(width > 0)) throw Error("unsupported responsive math layout");
    adaptor.setAttribute(root, "viewBox", box);
    adaptor.removeAttribute(root, "data-mjx-viewBox");
    adaptor.setAttribute(root, "width", adaptor.getStyle(root, "min-width"));
    adaptor.setAttribute(adaptor.firstChild(root), "transform", "scale(1,-1)");
    const group = adaptor.parent(layers[0]);
    adaptor.removeAttribute(group, "transform");
    for (const layer of layers) {
      const align = adaptor.getAttribute(layer, "preserveAspectRatio");
      const anchor = {xMinYMid: 0, xMidYMid: width / 2, xMaxYMid: width}[align];
      const offset = Number(adaptor.getAttribute(layer, "viewBox").split(" ")[0]);
      if (!Number.isFinite(anchor - offset)) throw Error("invalid math alignment");
      const inner = adaptor.firstChild(layer);
      adaptor.setAttribute(inner, "transform", `translate(${anchor - offset},0)`);
      adaptor.replace(inner, layer);
    }
  }
}

// 추가 글리프 로더와 Promise API가 모두 필요하다. 단순한 x만으로 검사하지 않는다.
async function main() {
  const installed = load("@mathjax/src/package.json");
  if (!satisfiesRange(installed.version, mathJaxVersion)) {
    throw new Error(`expected @mathjax/src ${mathJaxVersion}, found ${installed.version}`);
  }
  const { mathjax } = load("@mathjax/src/js/mathjax.js");
  load("@mathjax/src/js/util/asyncLoad/node.js");
  const { TeX } = load("@mathjax/src/js/input/tex.js");
  const { SVG } = load("@mathjax/src/js/output/svg.js");
  const { liteAdaptor } = load("@mathjax/src/js/adaptors/liteAdaptor.js");
  const { RegisterHTMLHandler } = load("@mathjax/src/js/handlers/html.js");
  const { SafeHandler } = load("@mathjax/src/js/ui/safe/SafeHandler.js");
  for (const moduleName of packageModules) {
    load(`@mathjax/src/js/input/tex/${moduleName}`);
  }

  const adaptor = liteAdaptor();
  const handler = RegisterHTMLHandler(adaptor);
  SafeHandler(handler);
  const tex = new TeX({
    packages,
    maxBuffer: 10 * 1024,
    formatError(_jax, err) {
      throw err;
    },
  });
  // 수식 간 ID 참조를 없애 각 SVG를 독립적으로 Office에 넣을 수 있게 한다.
  const svg = new SVG({ fontCache: "none", linebreaks: { inline: false } });
  const doc = mathjax.document("", {
    InputJax: tex,
    OutputJax: svg,
    compileError(_document, _math, err) {
      throw err;
    },
    safeOptions: {
      allow: { URLs: "none", classes: "none", cssIDs: "none", styles: "none" },
    },
  });
  if (process.argv.includes("--probe")) {
    const probeNode = await doc.convertPromise("\\mathbb{R} + \\mathcal{L} + \\text{검증}", { display: false });
    const probeOutput = adaptor.outerHTML(probeNode);
    if (!probeOutput.startsWith("<mjx-container") || !probeOutput.includes("<svg")) {
      throw new Error("locked MathJax runtime failed its SVG smoke render");
    }
    process.stdout.write(JSON.stringify({ version: installed.version, root: mathRoot }));
    process.exit(0);
  }

  const formulas = JSON.parse(fs.readFileSync(0, "utf8"));
  if (!Array.isArray(formulas)) {
    throw new Error("input must be a JSON array");
  }
  const rendered = [];
  for (const [index, { tex: source, display }] of formulas.entries()) {
    if (typeof source !== "string" || typeof display !== "boolean") {
      throw new Error(`formula ${index + 1} must contain string tex and boolean display`);
    }
    const node = await doc.convertPromise(source, { display });
    if (tex.parseOptions.tags.redo) throw Error(`formula ${index + 1}: unresolved reference`);
    fixTaggedLayout(adaptor, node);
    // MathJax SVG coordinates use 1000 units per em. Align the bottom
    // of the inline box once, independently of the surrounding font's ex.
    const root = adaptor.childNodes(node).find(el => adaptor.kind(el) === "svg");
    let [x, y, width, height] = adaptor.getAttribute(root, "viewBox").split(/\s+/).map(Number);
    // A slanted base can push a tilde beyond the nominal advance (e.g. \tilde f).
    if (adaptor.tags(root, "path").some(el => adaptor.getAttribute(el, "data-c") === "2DC")) {
      x -= 120;
      width += 240;
    }
    // Pretendard's fallback text ascenders exceed the TeX text box.
    if (adaptor.tags(root, "text").length) {
      y -= 150;
      height += 300;
    }
    adaptor.setAttribute(root, "viewBox", [x, y, width, height].join(" "));
    const depth = (y + height) / 1000;
    adaptor.setAttribute(root, "width", width / 1000 + "em");
    adaptor.setAttribute(root, "height", height / 1000 + "em");
    adaptor.setAttribute(root, "style", `display:block;max-width:100%;height:${height / 1000}em;margin:auto`);
    adaptor.setAttribute(node, "style", display ? "display:block" :
      `display:inline-block;overflow:hidden;position:relative;max-width:100%;vertical-align:${-depth}em`);
    // 수학 기호 path는 유지하고 SVG의 한·영 텍스트 fallback은 Pretendard로 지정한다.
    const output = adaptor.serializeXML(node).replace(/font-family="[^"]*"/g, 'font-family="Pretendard, sans-serif"');
    if (output.includes("data-mjx-error") || output.includes("<merror")) {
      throw new Error(`formula ${index + 1} produced a MathJax error node`);
    }
    rendered.push(output);
  }
  process.stdout.write(JSON.stringify(rendered));
}
main().catch((err) => {
  process.stderr.write(`MathJax render failed: ${err.stack || err.message}\n`);
  process.exit(1);
});
