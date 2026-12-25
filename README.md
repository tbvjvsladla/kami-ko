# kami-ko

> **한국어·영어 자료를 Pretendard 기반 보고서와 발표자료로 정리하고, HTML·PDF·Office 파일로 전달하는 문서 제작 스킬입니다.**
>
> 원본 프로젝트인 [Tw93의 Kami](https://github.com/tw93/Kami)에 [diagram-design](https://github.com/cathrynlavery/diagram-design) 를 함께 혼합하여 시각화 디자인(블록다이어그램)기능을 강화했다.
>
> 배포 버전 **1.22.0-ko.1** · 호스트 에이전트용 전체 폴더 패키지
>
> 설치 대상: **Windows 네이티브 · Linux · WSL의 x86_64**. 실제 확인 범위와 미검증 환경은 아래에 구분합니다.

## 해결하려는 문제 — 원고가 있다는 것과 전달할 문서가 있다는 것은 다릅니다

회의 메모와 실험 표, 설명에 쓸 수식과 그림이 모였다고 가정해 봅시다. 보고서에는 충분한 논거가 필요하고, 발표자료에는 한 장씩 이어지는 주장이 필요합니다. 같은 자료여도 읽는 상황은 다릅니다.

파일 형식이 바뀌면 또 다른 일이 생깁니다. HTML에서 읽히던 표가 PDF의 페이지를 넘고, 슬라이드의 근거가 화면에서 줄어들며, Word에서 글꼴이 바뀝니다. 자료를 예쁘게 꾸미는 것만으로는 이런 차이가 해결되지 않습니다.

kami-ko는 **내용 구성, 일관된 조판, 실제 결과 검수**를 한 흐름으로 연결합니다. 에이전트가 독자와 목적에 맞게 원고를 구성하고, 로컬 실행기가 같은 원고를 여러 형식으로 만듭니다. 변환 성공을 사실 확인이나 집필 품질 보증으로 설명하지 않습니다.

## 큰 그림 — 두 가지 읽기 방식, 각각 세 가지 파일

<img src="./assets/workflow.svg" width="100%" alt="사용자 자료를 호스트 에이전트가 구성하고 장문 보고서 또는 발표자료로 조판한 뒤 렌더와 검수를 거쳐 세 가지 파일로 전달한다.">

| 필요한 결과 | 모드 | 전달 파일 |
|---|---|---|
| 논지·근거·표를 충분히 읽는 보고서 | long-doc | HTML · PDF · DOCX |
| 장별 주장과 설명이 이어지는 발표 | slides, 16:9 | HTML · PDF · PPTX |

발표 HTML에서는 장별 노트를 펼쳐 읽습니다. PDF는 발표 화면을 담고, PPTX는 발표자 노트를 보존합니다. PPTX에서는 본문과 표를 편집할 수 있으며 그림과 수식은 이미지로 들어갑니다. 장문 DOCX에서는 지원하는 수식을 Word 수식으로 편집할 수 있습니다.

이것은 세 에이전트를 서로 호출하는 제어 도구가 아닙니다. **사용자가 선택한 에이전트 하나가 공통 스킬과 로컬 실행기를 사용**합니다. 모델 API 키나 별도 문서 작성 서버를 패키지에 넣지 않습니다.

## 사용자와 에이전트의 대화로 보는 사용법

다음은 흐름을 설명하는 **가상 대화이며 실제 실행 기록이 아닙니다.**

> **사용자**: 이 메모와 표를 경영진이 읽을 보고서로 만들어 줘. 수치는 바꾸지 말고, HTML·PDF·Word 파일로 줘.
>
> **에이전트**: 자료의 결론과 근거를 먼저 정리하겠습니다. 빠진 사실을 임의로 채우지 않고, 표의 값과 출처를 원고에 보존하겠습니다. 변환 뒤에는 세 파일의 내용과 PDF 페이지를 확인하겠습니다.

> **사용자**: 이번에는 같은 자료로 10분 발표를 준비해 줘. 자세한 설명은 노트에 넣어 줘.
>
> **에이전트**: 화면에는 장별 주장을 남기고 근거와 설명을 발표자 노트로 연결하겠습니다. 16:9 HTML·PDF·PPTX를 만든 뒤 장수와 표 값, 노트를 대조하겠습니다. PowerPoint 실화면을 확인하지 못하면 그 한계도 함께 알려 드리겠습니다.

## 설치 여정 1 — 전체 폴더를 사용할 에이전트에 놓습니다

받은 **kami-ko 폴더 전체**가 배포 단위입니다. `SKILL.md`만 옮기면 실행기·폰트·설치 계약이 빠집니다. 설치할 최종 위치에 먼저 복사하고, 그곳에서 의존성을 준비하세요. 기존 같은 이름의 스킬은 덮어쓰지 않습니다.

[설치 안내](references/installation.md)에서 호스트별 발견 경로와 호출 예시를 확인하고 Bash 또는 PowerShell 복사 절차를 따르세요. 새 세션에서 실제로 읽은 스킬 경로와 실행기의 패키지 위치가 일치하는지 확인하세요.

호스트 에이전트의 설치·인증은 별도입니다. 파일 읽기·터미널 실행 권한이 필요하며, 이미지 열기 기능이 없으면 에이전트가 화면을 확인했다고 보고해서는 안 됩니다. 스킬 목록 등재와 렌더 성공도 서로 다른 확인입니다.

## 설치 여정 2 — 문서 제작 환경을 준비합니다

소스와 범위 의존성 매니페스트를 배포하므로 **최초 설치에는 네트워크가 필요**합니다. Rust(1.85+, edition 2024), uv, Node.js(>=20; 20 LTS 또는 22+, Puppeteer 25.x는 22.12+ 권장), OS의 문서 렌더용 라이브러리를 먼저 준비합니다. 설치기는 시스템 패키지나 전역 프로필을 자동 변경하지 않습니다.

| 환경 | 준비와 설치 |
|---|---|
| Ubuntu 22.04 / 24.04+ / Debian 계열 Linux · Ubuntu WSL2 | Rust·uv·Node.js(>=20)·unzip·C 링커, Fontconfig·Pango·librsvg 및 Chromium 공유 라이브러리 준비 후 `bash scripts/setup.sh` |
| Windows 10/11 네이티브 x64 | Rust MSVC·C++ Build Tools·uv·Node.js(>=20), MSYS2 UCRT64의 Pango·librsvg·Fontconfig 준비 후 `scripts/setup.ps1` |

정확한 OS 설치 명령은 [설치 안내](references/installation.md#os-준비)를 따릅니다. Windows 지원을 WSL 설치로 대신하는 안내가 아닙니다. 두 환경의 venv·Node 모듈은 서로 공유하지 않습니다. ARM64·macOS 설치기는 제공하지 않습니다.

패키지 root에서 실행합니다:

```bash
# Linux / WSL
bash scripts/setup.sh
./target/release/kami-ko doctor
```

```powershell
# Windows PowerShell — 실제 MSYS2 위치에 맞게 조정
& .\scripts\setup.ps1 -NativeBin "C:\msys64\ucrt64\bin"
$env:KAMI_NATIVE_BIN = "C:\msys64\ucrt64\bin"
$env:WEASYPRINT_DLL_DIRECTORIES = $env:KAMI_NATIVE_BIN
& .\target\release\kami-ko.exe doctor
```

Windows의 두 환경변수는 이후 에이전트를 시작하는 프로세스에도 적용합니다. 전역 설정을 설치기가 대신 바꾸지 않습니다.

`doctor`는 실제 라이브러리 경로, 수식·Mermaid, 한글 PDF와 브라우저 파일을 확인합니다. 브라우저 기동과 최종 문서 화면 확인은 다음 단계입니다. 폴더를 이동했다면 venv를 그대로 휴대할 수 있다고 가정하지 말고 설치 안내에 따라 재구성하세요.

## 실제 작업 여정 — 원고 확정 → 변환 → 파일과 화면 대조

### 1. 무엇을 보존할지 먼저 정합니다

완성 원고라면 논지·수치·표·출처를 보존하여 조판합니다. 메모나 미완성 PPTX라면 에이전트가 필요한 내용을 읽어 원고를 구성합니다. PPTX 추출은 텍스트·표·그림·노트를 읽는 기능이지 기존 디자인을 그대로 복원하는 기능이 아닙니다.

### 2. 같은 확정 내용에서 파일을 만듭니다

[공통 합성 예제](references/facts.md#공통-합성-예제)에서 장문과 발표자료를 만들어 봅니다. Linux/WSL에서 패키지 루트로 이동한 뒤 사용자 작업공간의 새 경로를 지정합니다. Windows에서는 PowerShell에서 `& .\target\release\kami-ko.exe`로 같은 하위 명령을 실행합니다.

### 논문을 장문 보고서로 옮길 때 — LaTeX 수식과 의사코드

본문에 넣은 수식의 크기와 기준선을 주변 글자에 맞추고, 논문의 식 번호를 유지할 수 있도록 보강했습니다. 예를 들어 아래 원고에서 첫 문장의 참조는 뒤에 나오는 식의 번호 `(A.2)`로 표시됩니다.

```markdown
식 \eqref{eq:ratio}에서 $b$는 0이 아닙니다.

$$r = \frac{a}{b}\tag{A.2}\label{eq:ratio}$$
```

- **[LaTeX 수식](references/diagrams.md)** — HTML과 PDF에는 SVG로 표시합니다. DOCX에는 편집 가능한 Word 수식(OMML)을 넣습니다. 복잡한 번호 배치 등으로 그림을 사용한 경우에는 `build.json`의 `docx.math`에 해당 식과 대체 사유를 기록합니다.
- **[논문형 의사코드](references/long-doc.md#논문형-의사코드)** — `pseudocode` 코드 블록이나 지원하는 `algorithmic`·`algpseudocode` 명령으로 작성합니다. 제목과 입출력 조건을 구분하고, 줄 번호와 들여쓰기로 반복문과 조건문의 범위를 표시합니다. 짧은 블록은 한 쪽에 모으고 긴 블록은 행 사이에서 나눕니다.

### 표와 도식, 코드·터미널 카드, 가로 페이지, 새 패키지

관계와 수량, 코드·터미널 설명에 맞춰 55종(diagram-design 기반 54종 + kami-ko 고유 `code-block` 1종) 중 유형을 선택하고 SVG와 시각자료 계약을 작성합니다. 같은 `kami-visual` 계약이 보고서·발표자료에 연결됩니다. 본문 펜스 코드블록에는 번들 D2Coding 비합자 글꼴과 VS Code Light+/Dark+ 구문 강조가 HTML·PDF·DOCX에 공통 적용되며(`code_theme: light|dark`, 블록별 `{.dark}`/`{.light}`), 터미널 프레임·줄번호·강조 행·우측 `→` 한글 주석이 필요한 핵심 코드는 `kami-ko code-block SPEC.json OUTPUT.svg`로 생성합니다. 넓은 표·그림은 A4 가로 구역에 배치하고 본문은 다시 세로로 이어집니다. [시각화 지침](references/visuals.md)과 [코드·터미널 카드](references/visuals/type-code-block.md)에서 선택·보존·검수 기준을 확인합니다.

사용자 작업공간에서 설치된 실행기를 호출하면 `report-package`가 새 `Generation_docs/kami-ko_YYMMDDHH_원본제목` 폴더를 만듭니다. 출력 위치는 호출한 작업 디렉터리이며 설치 폴더에 고정되지 않습니다. `package-path`로 생성 없이 이름을 확인하고, `--at`으로 KST 명명을 재현할 수 있습니다.

```bash
# 사용자 작업공간에서 실제 설치 위치로 바꿔 호출
/설치된/kami-ko/target/release/kami-ko package-path "원본 한글 제목" --at 2026-10-01T14:00:00+09:00
/설치된/kami-ko/target/release/kami-ko report-package 원고.md
```

### 선택형 외부 양식 오버레이 계약 (`--form-spec`)

`report`와 `report-package` 하위 명령은 선택형 `--form-spec SPEC.json` 옵션을 지원합니다. 이 옵션은 특정 기관명이나 외부 도구를 알지 않는 중립 JSON 스키마(`schema_version: 1`)만 수신합니다.

<img src="./assets/form-spec-hook.svg" width="100%" alt="kami-ko 단독 실행과 선택형 --form-spec 외부 양식 오버레이 계약 흐름">

- **단독 실행 보장**: `--form-spec`을 생략하면 기존 판본과 100% 동일한 표지·스타일·파일명으로 출력됩니다.
- **Fail-Closed 검증**: `--form-spec`을 전달했을 때 JSON 형식 오류, 로고 파일 누락·손상(PNG/JPEG/WebP/SVG 매직바이트 검사), 허용되지 않은 CSS 구문이 있으면 기본 양식으로 폴백하지 않고 즉시 실패합니다.
- **지원 범위**: 표지 상단 문구(`cover.eyebrow`)·로고(`cover.logo_path`)·부제·기관명·추가 메타(`cover.meta_extra`), 쪽 머리글/바닥글(`page.*`), 브랜드 색상·추가 CSS(`style.brand_color`, `style.extra_css_path`), DOCX 제목색·속성(`docx.*`), 출력 파일 접두어(`output.stem`).
- **`facts.json` 정합**: 표지 로고(`.cover-logo img`)는 본문 그림 수 검증에서 제외되며, DOCX 메타데이터(`author`+`date`)도 표지 문단과 일치시켜 `deliver.ready: true`를 유지합니다.

```bash
/설치된/kami-ko/target/release/kami-ko report 원고.md 출력폴더 --form-spec form-spec.json
```

### DOCX와 PPTX의 선택 옵션

| 옵션 | 명령 | 동작 |
|---|---|---|
| `--embed-fonts` | `report`, `report-package`, `compose` | Pretendard Regular와 Bold를 DOCX·PPTX에 내장합니다. 글꼴이 없는 PC의 Word·PowerPoint에서도 같은 글꼴로 보입니다. 파일이 약 2.5MB 커집니다 |
| `--docx-marks` | `report`, `report-package` | form-spec의 `page.footer_*`를 DOCX의 모든 구역 바닥글에, `cover.meta_extra`를 제목 아래에 넣습니다. `--form-spec`이 필요합니다 |
| `--docx-landscape` | `report`, `report-package` | DOCX 전체를 A4 가로로 만듭니다. HTML과 PDF의 방향은 바꾸지 않습니다 |

### 끝난 렌더를 패키지로 확정하기 (`adopt-package`)

여러 번 고쳐 렌더한 뒤 고른 폴더를 `Generation_docs`의 정식 이름으로 복사합니다. `build.json`의 `deliver.ready`가 `true`가 아니거나 HTML·PDF·Office 파일 중 없거나 빈 것이 있으면 거절합니다. 원본 폴더는 바꾸지 않습니다. 복사가 실패하면 만들던 폴더를 지우며, 이미 있는 패키지는 덮어쓰지 않습니다.

```bash
/설치된/kami-ko/target/release/kami-ko adopt-package 작업폴더/3회차 "원본 한글 제목" --at 2026-10-01T14:00:00+09:00
```

### 완성된 디자인을 그대로 조판하기 (`compose`)

표지와 배치를 직접 정한 문서는 `compose`로 만듭니다. 디자인을 끝낸 HTML과 같은 내용의 Office 모델을 JSON으로 주면 HTML·PDF와 DOCX 또는 PPTX가 나옵니다. 표는 Office에서 고칠 수 있는 표로 들어가고, 세 파일의 내용은 `facts.json`과 대조합니다. 입력 형식은 [compose 계약](references/compose.md)에 있습니다.

```bash
/설치된/kami-ko/target/release/kami-ko compose SPEC.json 출력폴더
```

### 3. 변환 성공과 읽을 수 있는 결과를 구분합니다

`inspect`는 PDF 전 페이지 이미지, DOCX 표·폰트, PPTX 본문·노트·16:9 구조를 확인합니다. `browser-check`는 1400px·800px 화면에서 글꼴·이미지·표·노트를 검사합니다. 에이전트는 생성된 이미지를 직접 보고 넘침과 작은 그림도 확인해야 합니다.

HTML에는 로컬 폰트·그림을 포함합니다(D2Coding은 펜스 코드블록이 있을 때만 조건부 임베딩). PDF는 글꼴을 포함하지만 Office 파일은 Pretendard·D2Coding을 **지정할 뿐 글꼴 파일을 내장하지 않습니다**. Word·PowerPoint에서 같은 글꼴을 보려면 수신 환경에도 Pretendard(코드블록은 D2Coding)가 있어야 합니다. HTML·PDF·Office의 페이지·줄바꿈이 완전히 같다는 보장은 없습니다.

### 장문과 발표로 보는 시각화 55종

[장문과 발표 예제 보기](GALLERY.md)

### 이전 버전의 공개 예제

합성 원고와 번들 차트 데모로 이전 배포본 `1.15.0-ko.2`에서 생성한 공개 결과입니다. `1.15.0-ko.3`에서도 같은 원고를 새 출력 폴더에서 다시 생성하고 대조했습니다. 실제 업무 성과나 금융 시세가 아닙니다.

- [보고서 원고](examples/report.md) · [보고서 PDF](examples/results/report/report.pdf) · [보고서 DOCX](examples/results/report/report.docx) · [보고서 HTML](examples/results/report/report.html)
- [발표 원고](examples/slides/source.md) · [발표 PDF](examples/results/slides/slides.pdf) · [발표 PPTX](examples/results/slides/slides.pptx) · [발표 HTML](examples/results/slides/slides.html)

`1.20.0-ko.1`에서는 52종 견본 전체를 장문과 슬라이드로 한 번씩 렌더해 접촉시트로 확인했습니다. 장문은 56쪽(A4 가로 52쪽)·DOCX 그림 52개·세로→가로→세로 3구역이고, 슬라이드는 52장 모두 발표자 노트를 갖습니다. 그림 속 글자는 슬라이드에서 18px 이상으로 인쇄되도록 맞췄습니다. 회귀는 `cargo test --offline --test gallery -- --ignored`로 다시 실행하며 수치는 [render-checks.json](examples/results/release-1.20.0-ko.1/render-checks.json)에 있습니다.

## Kami에서 kami-ko로 — 물려받은 기반과 바꾼 부분

**1.22.0-ko.1**은 `1.21.0-ko.10` 기반 위에 NAVER 공식 D2Coding 비합자 Regular·Bold TTF 번들(SIL OFL 1.1 고지), WCAG AA(`>= 4.5:1`) VS Code Light+/Dark+ 단일 색상 정본과 HTML·PDF·DOCX 공통 구문 강조(조건부 D2Coding 임베딩, DOCX `Source Code` 스타일 보존, `--embed-fonts` 시 D2Coding 자동 내장), Windows Fontconfig(`PANGOCAIRO_BACKEND=fc`) SVG 렌더 보정, 그리고 55번째 `kami-visual` 유형 `code-block`(`kami-ko code-block` CLI, `ubuntu-bash`·`powershell` 터미널 프레임, Pillow D2Coding 실측 줄바꿈, 우측 `→` 한글 주석, `data-kami-code-block`/`data-kami-code-spec` drift 검증)을 추가했습니다.

**1.21.0-ko.10**은 긴 이름이 든 열이 너무 넓어져 글이 많은 열을 누르던 것을 고칩니다. 한 이름이 잡는 자리를 10글자 폭까지로 줄였고, 금액과 날짜처럼 나뉘면 잘못 읽히는 수에는 16글자 폭까지 줍니다. 그보다 긴 수는 쉼표 같은 부호 뒤에서 나뉩니다.

**1.21.0-ko.9**는 모든 일반 표의 열 너비를 글 길이에 맞춰 나눕니다. 전에는 SVG로 그리는 표만 그랬고, 셀 일부를 굵게 쓰거나 코드·링크가 섞여 HTML로 남는 표는 열이 똑같이 나뉘었습니다. 원고의 구분선 길이는 이제 너비에 영향을 주지 않습니다(`kami-fixed-columns` 블록은 예외). 표를 SVG로 만들려고 두었던 부분 강조 금지와 경고도 거뒀습니다. DOCX는 바뀌지 않습니다.

**1.21.0-ko.8**은 PDF에서 다른 파일로 가는 링크를 글자로만 남깁니다. 이런 링크에는 만든 PC의 폴더 경로가 적혔습니다. 웹 주소, 메일, 전화, 문서 안의 링크는 그대로입니다.

**1.21.0-ko.7**은 장문 DOCX의 그림 속성에 남던 그림 파일의 전체 경로를 지웁니다. 그림 설명과 화면, 인쇄는 바뀌지 않습니다.

**1.21.0-ko.6**은 `--docx-marks`를 쓸 때 DOCX 표지에도 form-spec의 부제를 넣습니다. 이 옵션을 쓰지 않는 결과는 바뀌지 않습니다.

**1.21.0-ko.5**는 원고의 열 너비 비율을 Word에서도 지키는 블록 `kami-fixed-columns`를 더했습니다. 이 블록을 쓰지 않는 문서의 결과는 바뀌지 않습니다.

**1.21.0-ko.4**는 원자료 대조가 넷째 단계 이하 제목, 안쪽 목록, `↔`가 든 정상 문서를 거절하던 문제를 고치고, 손으로 채울 빈칸을 `facts.json`의 `blank_cells`로 받습니다. 결과 파일의 모양은 바뀌지 않습니다.

**1.21.0-ko.3**은 완성된 HTML과 Office 모델을 조판하는 `compose`, Office 파일 글꼴 내장(`--embed-fonts`), DOCX 표식과 가로 용지(`--docx-marks`, `--docx-landscape`), 끝난 렌더를 정식 이름의 패키지로 복사하는 `adopt-package`를 더했습니다. 새 옵션을 쓰지 않으면 `report`와 `slides`의 결과는 `1.21.0-ko.2`와 같습니다.

이전 배포 **1.21.0-ko.2**는 `1.21.0-ko.1`(Kami 1.21.0 `e2e167c17a0646d49504cb030e044bc6cf659cb0`, diagram-design `f2013f5efdaedc65706aaf4fecedce7687c1223e`) 기반 위에 장문 `kami-grid` 콘텐츠 길이 가중 열 폭 배분과 머리행 배경·구분선 대비 강화, 표 셀 부분 강조 폴백 경고(`table_svg_coverage`), 다수 표 문서의 시각자료 무음 생략 경고(`visuals_coverage`), 그리고 HTML 폴백 표가 섞인 문서의 `source facts` 대조기 파서 정합성을 반영했습니다. 패킷 구조와 서류 절차를 포함해 장문과 발표자료의 표·수치를 원자료와 대조합니다.

kami-ko는 **[Tw93의 Kami](https://github.com/tw93/Kami)를 fork하여 만든 프로젝트**입니다. 처음 fork한 기반은 Kami **1.15.0**, commit `6dda23fa598a6af4381bb85d95686dd9dd2630c0`입니다. `1.20.0-ko.1`에서 Kami **1.20.0**(commit `ad1de198c4721902d4601a839b7c85b72fa0e15e`)까지의 장문·슬라이드 관련 변경(PDF 한글 어절 보존, JSON 스펙 기반 데이터 차트, 도식 기하 검사, 마감 판정)을 계승하고, [diagram-design](https://github.com/cathrynlavery/diagram-design) **2.6.181**(commit `795eec47fd376e5dda0b9e056a49520060cd2f13`)의 신규 12종(heatmap 포함)을 Kami 스타일로 재작성해 시각화를 52종으로 넓혔습니다. 이전 배포 **1.20.0-ko.2**는 별도 해시 매니페스트 검증을 제거해 Git 기준으로 정리하고, 시스템 Node.js(>=20)·Rust(>=1.85)·Python(>=3.12,<3.15) 범위 호환성과 Ubuntu 22.04/24.04+ 설치 안내·fontconfig `.uuid` 격리를 반영했습니다.

| 항목 | Kami에서 이어받은 것 | kami-ko에서 변경한 것 |
|---|---|---|
| 디자인 | 따뜻한 종이색·잉크 블루, 조판과 검수 기준 | 한·영 문서의 본문·표·노트를 번들 Pretendard 중심으로 조정 |
| 문서 범위 | 여러 문서 템플릿과 랜딩페이지 체계 | 장문 보고서와 16:9 발표자료의 두 모드에 집중 |
| 내용 보존 | 작성 지침·내용 schema·coverage 검사 | 두 모드의 계약으로 선별, 한·영 혼합 줄바꿈 오탐 조정 |
| 수식·도표 | MathJax·Mermaid·SVG 기반 | 로컬 경로 고정, Markdown 연결, PDF/Office용 변환과 누락 실패 처리 |
| Office | DOCX 제작 지침·python-pptx helper | 보고서 세 형식 자동 생성, 발표 화면과 발표자 노트 연결 |
| 실행·설치 | 원본의 스크립트·템플릿 구성 | Rust 실행기와 독립 runtime, 세 에이전트 안내, Windows/Linux/WSL 설치 경로 |

**한국어·PPTX·Mermaid·수식이 kami-ko에서 처음 생긴 기능이라는 뜻은 아닙니다.** 원본에도 관련 지원과 경로가 있습니다. kami-ko는 사용 범위를 좁히고 그 흐름을 조정·자동화한 fork이며, 원본의 모든 기능을 포함하는 대체판은 아닙니다.

이번 배포 작업에서는 개발 프로젝트의 원본 스킬·실행기·runtime 소스를 교정하지 않았습니다. 개발 경로 의존 제거, OS 분기, 설치·검증 안내와 보안 의존성 조정은 배포본에만 반영했습니다. upstream을 자동 업데이트하여 이 fork를 덮어쓰지 않습니다.

## 검증과 한계 — 확인한 범위만 말합니다

이전 판본 `1.20.0-ko.2`의 검증 내역은 [1.20.0-ko.2 검증 기록](references/검증_26121018_1_20_0_ko_2.md)에 두고, 직전 [1.20.0-ko.1 검증 기록](references/검증_26112816_1_20_0_ko_1.md)을 보존합니다. 현지 회신 분석과 그때의 교정은 [1.15.0-ko.5 검증 기록](references/검증_26100120_현지회신교정.md)에 있습니다. [ko.3 검증 기록](references/검증_26100115_배포업데이트.md)과 [ko.2 검증 기록](references/verification.md)은 당시 결과로 보존합니다. 아래 현지 결과는 해당 설치본의 증거이며 ko.5의 현지 재검증 결과로 바꾸어 읽지 않습니다.

| 구분 | 이번에 확인한 범위 |
|---|---|
| WSL2 / Ubuntu 24.04 x86_64 (1.20.0-ko.2) | 해시 무결성 제거·범위 호환성(`cargo 1.98.1`, `node v24.15.0`, `Python 3.12.3`, `uv 0.12.4`) `setup.sh`·`doctor`·`assets/fonts/.uuid` 부재, Rust 시험 124건(`gallery.rs` 1건 제외), 번들 장문·슬라이드 6형식 및 `03_Report_Gen` 워커 동기화 장문·슬라이드 6형식 E2E(`inspect`·`browser-check`·`check-content`·PPTX 노트). 52종 갤러리 전체 재실행은 미수행 |
| WSL2 / Ubuntu 24.04 x86_64 (1.20.0-ko.1) | 52종 갤러리의 장문 56쪽·DOCX 그림 52·3구역, 슬라이드 52장·노트 52의 6형식 렌더와 `inspect`·`browser-check`(sandbox 활성, 외부 요청·오류·넘침·누락 0) |
| WSL2 / Ubuntu 24.04 x86_64 | ko.5 독립 venv·Node 모듈 재설치·doctor·회귀 64건, 시각화 보고서 7쪽·발표 2장·목록 보고서 4쪽의 6형식 렌더 및 브라우저 sandbox 활성 검사. ko.3의 40종 갤러리 검사 기록도 보존 |
| Windows 11 네이티브 x64 + Hermes | 현지 ko.3(일부 설치 안내·검사 범위 현지 조정)의 설치·실제 skill_view 호출·기본/시각화 6형식 렌더 증거 확인. sandbox 활성. 2장 덱 check-content는 최소 5장 제한으로 실패했으며 ko.5에서 교정 |
| Ubuntu 호스트 + Claude Code | 현지 ko.4의 실제 Skill 호출·렌더 증거 확인. 실행 userland는 Ubuntu 24.04.4 Docker 컨테이너이고 Chromium sandbox 비활성 조건. 2장 덱 검사도 실패. Ubuntu 22.04 네이티브 성공 증거는 없음 |
| Codex | 공통 스킬 구조·검색 경로 확인. 사용자 프로필의 실제 세션 호출은 미검증 |
| Word / PowerPoint | 파일 재파싱·표·폰트·노트·슬라이드 크기 확인. 앱 실화면은 미검증 |

신뢰할 수 있는 로컬 자료만 변환하세요. 렌더러는 보안 격리 서비스가 아니며, 호스트 도구의 권한으로 파일을 읽습니다. 처음 보는 HTML·스크립트를 무검토 실행하지 않습니다. 누락 이미지·잘못된 수식·미지원 Mermaid·필수 의존성 실패가 나면 일부 파일이 있어도 완성 결과로 전달하지 않습니다.

소스·자산의 변경 여부와 배포 파일 상태는 별도 해시 매니페스트 대신 Git(`git status --porcelain`, `git diff`)으로 확인합니다. `.gitattributes`가 Git 체크아웃의 텍스트를 LF로 유지하고 폰트·그림·Office 바이너리를 그대로 보존합니다.

## 더 읽을 문서

| 문서 | 읽는 이유 |
|---|---|
| [SKILL.md](SKILL.md) | 에이전트가 따르는 공통 작성·변환 흐름 |
| [설치 안내](references/installation.md) | OS 준비, 폴더 복사, 에이전트 등록, 재설치 |
| [장문](references/long-doc.md) · [슬라이드](references/slides.md) | 모드별 원고와 입력 계약 |
| [완성된 HTML과 Office 모델의 조판](references/compose.md) | `compose`의 SPEC, HTML 규칙, 결과 기록 |
| [실행·검수](references/production.md) | 구조 검사와 실제 화면 확인의 차이 |
| [의미 기반 시각화](references/visuals.md) | 55종 SVG 선택·계약·가로 페이지 |
| [수식·다이어그램](references/diagrams.md) | Mermaid·MathJax·차트의 적용 기준 |
| [유지관리](references/maintenance.md) | 기반 버전, 출처·라이선스, 선별 변경, 업데이트 경계 |

## 감사와 라이선스

문서를 위한 디자인 체계와 템플릿, 렌더링·검수 기반을 공개해 주신 **Tw93와 Kami 기여자 여러분께 깊이 감사드립니다.** kami-ko가 한국어·영어 보고서와 발표자료에 집중할 수 있었던 것은 Kami가 좋은 출발점을 제공해 주었기 때문입니다. 그 설계와 기여를 존중하며, 원저작권과 라이선스 고지를 함께 보존합니다.

또한 한·영 문서를 일관된 글꼴로 읽을 수 있도록 Pretendard를 공개해 주신 제작자와 기여자 여러분, 그리고 한·영 고정폭 코드 정렬을 위해 D2Coding을 공개해 주신 NAVER Corporation과 기여자 여러분께 감사드립니다.

Kami 코드·템플릿의 [MIT LICENSE 원문](LICENSE), Pretendard의 [OFL LICENSE 원문](assets/fonts/LICENSE), D2Coding의 [OFL LICENSE 원문](assets/fonts/LICENSE.D2Coding)을 보존했습니다. 번들 TTF는 수정하지 않았습니다. 주요 제3자 구성 요소의 저작권과 라이선스 요약은 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 정리했으며, Rust·Python·Node의 외부 의존성은 각각의 라이선스를 따르고 설치한 패키지의 고지를 유지합니다.

55종 시각화 중 54종 지침의 원 출처([diagram-design](https://github.com/cathrynlavery/diagram-design))와 [diagram-design LICENSE](LICENSE.diagram-design)를 보존했으며, 55번째 `code-block` 유형은 kami-ko에서 신설했습니다. 해당 통합은 의미·구성 지침을 Kami 스타일로 재작성한 것이며 외부 시각화 서비스를 실행하지 않습니다.
