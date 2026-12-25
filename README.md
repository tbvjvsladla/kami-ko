# kami-ko

> **한국어·영어 자료를 Pretendard · D2Coding 기반의 일관된 보고서와 16:9 발표자료로 조판하고, HTML · PDF · Office(DOCX/PPTX)로 전달하는 하네스 중립 문서 제작 스킬입니다.**
>
> 배포 버전 **1.22.0-ko.1** · 호스트 에이전트용 전체 폴더 패키지
>
> 호환성 검증 완료: **4종 이너 하네스(`Antigravity CLI (agy)` · `Claude Code` · `Codex CLI` · `Hermes`)** × **3종 OS(`Windows 10/11 네이티브 x64` · `Ubuntu WSL2` · `Ubuntu Linux x86_64`)**

---

## 1. 왜 kami-ko인가 — 일관된 디자인 위에 쌓아 올린 4단계 확장

회의 메모, 실험 수치, 논문 수식, 실행 명령어가 모여 있어도 바로 전달할 수 있는 문서가 되지는 않습니다. 보고서에는 논거의 흐름이, 발표자료에는 장별 주장이 필요하고, HTML에서 잘 보이던 표와 코드가 PDF·Word에서 깨지기 쉽습니다.

`kami-ko`는 이 문제를 **네 단계의 분명한 설계 방향**으로 해결합니다.

<img src="./assets/readme-evolution.svg" width="100%" alt="kami-ko 4단계 설계 진화: Kami의 디자인 일관성, diagram-design 54종 시각화, LaTeX 수식·의사코드, D2Coding·VS Code 55번째 코드블록 시각디자인과 report-form-manager 선택형 파트너 확장">

1. **원류 ① — [Tw93의 Kami](https://github.com/tw93/Kami): 디자인 품질의 일관성 보증**
   어떤 에이전트가, 어떤 환경에서 문서를 만들어도 동일한 품질의 조판이 나오도록 따뜻한 종이 톤(`#faf9f5`)·잉크 블루(`#1b365d`)·번들 Pretendard 글꼴·HTML/PDF/Office 3포맷 공통 파이프라인과 `facts.json`·`inspect`·`browser-check` 마감 검증을 고정했습니다.
2. **원류 ② — [diagram-design](https://github.com/cathrynlavery/diagram-design): 시각화 디자인의 풍부함 확장**
   텍스트와 마크다운 표만으로는 전달하기 어려운 시스템 구조·흐름·관계·일정·수량 비교를 풍부하게 표현하기 위해 **54종**의 의미 기반 시각화 문법을 Kami 스타일 SVG로 재작성하고, JSON 스펙 기반 데이터 차트(`kami-ko chart`)를 통합했습니다.
3. **확장 ③ — 논문·기술 문서를 위한 LaTeX 수식 및 의사코드 교정**
   인라인·블록 수식의 글자 크기와 기준선을 본문과 맞추고, `\tag`/`\eqref` 식 번호 참조, HTML·PDF 벡터 SVG와 DOCX 편집 가능 Word 수식(OMML) 자동 변환, 그리고 `pseudocode`·`algpseudocode` 논문형 의사코드 조판을 보강했습니다.
4. **확장 ④ — 코드·터미널 전용 폰트와 시각디자인 (`1.22.0-ko.1`)**
   코드와 터미널 명령이 본문 글꼴에 섞이지 않도록 NAVER 공식 **D2Coding 비합자** 고정폭 글꼴을 번들하고, WCAG AA(`>= 4.5:1`) **VS Code Light+/Dark+** 단일 색상 정본을 HTML·PDF·DOCX 전반에 적용했습니다. 핵심 명령과 한글 주석을 한눈에 보여 주는 **55번째 `kami-visual` 유형 `code-block`**(`kami-ko code-block` CLI + drift 검증)도 신설했습니다.

> 회사 전용 로고·표지·문서분류(대외비/내부용)·한국어 윤문이 필요하다면, 마지막 장의 권장 파트너 스킬 **[report-form-manager](#8-회사목적별-스타일-확장--report-form-manager-권장)** 를 함께 연결할 수 있습니다.

---

## 2. 큰 그림 — 두 가지 문서 모드, 각각 세 가지 전달 파일

<img src="./assets/workflow.svg" width="100%" alt="사용자 자료를 호스트 에이전트가 구성하고 장문 보고서 또는 발표자료로 조판한 뒤 렌더와 검수를 거쳐 세 가지 파일로 전달한다.">

| 필요한 결과 | 모드 | 전달 파일 | 특징 |
|---|---|---|---|
| 논지·근거·표·수식·코드를 충분히 읽는 보고서 | `long-doc` | HTML · PDF · DOCX | 표지·목차·가로 구역·OMML 수식·`Source Code` 코드블록·글꼴 내장(`--embed-fonts`) |
| 장별 주장과 발표자 설명이 이어지는 발표 | `slides` (16:9) | HTML · PDF · PPTX | HTML 노트 펼침 · PDF 발표 화면 · PPTX 편집 가능 본문/표와 발표자 노트 연결 |

`kami-ko`는 에이전트끼리 원격 호출하는 제어 도구가 아닙니다. **사용자가 선택한 이너 하네스 하나가 공통 `SKILL.md`와 로컬 Rust 실행기를 사용해** `원고 확정 → 3포맷 변환 → inspect · browser-check 실제 결과 검수`를 완결합니다. 변환 성공 자체를 사실 검증이나 집필 품질 보증으로 과장하지 않습니다.

<details>
<summary>사용자와 에이전트의 가상 대화로 보는 기본 흐름</summary>

> **사용자**: 이 메모와 실험 표를 경영진이 읽을 보고서로 만들어 줘. 수치는 바꾸지 말고 HTML·PDF·Word 파일로 줘.
>
> **에이전트**: 결론과 근거를 먼저 정리하고 표의 수치·출처를 `facts.json`에 보존하겠습니다. 3포맷 생성 뒤 `inspect`와 `browser-check`로 전 페이지 이미지와 글꼴·표 대조 결과를 확인하겠습니다.

> **사용자**: 같은 자료로 10분 발표도 준비해 줘. 자세한 설명은 발표자 노트에 넣어 줘.
>
> **에이전트**: 화면에는 장별 주장과 핵심 시각자료만 두고 근거는 노트에 연결하겠습니다. 16:9 HTML·PDF·PPTX를 만든 뒤 장수·표 값·노트를 대조하고, PowerPoint 실화면 미검증 범위도 함께 보고하겠습니다.

</details>

---

## 3. 55종 시각화 디자인 카탈로그 — 카드로 한눈에 보고 링크로 열기

`kami-ko`는 **총 55종**의 의미 기반 `kami-visual` 유형(diagram-design 기반 54종 + kami-ko 고유 `code-block` 1종)을 장문 보고서와 16:9 발표자료에 공통 계약으로 제공합니다. 전체 목록을 이 페이지에 길게 나열하지 않고 6개 영역 카드로 요약했습니다.

| 영역 | 종수 | 대표 유형 | 바로 보기 |
|---|---:|---|---|
| **시스템 · 아키텍처** | 10종 | `architecture` · `it-state` · `deployment` · `layers` · `data-flow` · `architecture-delta` · `dp-integration` | [유형 선택 가이드](references/visuals/index.md) |
| **흐름 · 프로세스 · 일정** | 13종 | `flowchart` · `sequence` · `state` · `swimlane` · `timeline` · `gantt` · `steps` · `schedule-network` · `kanban` | [유형 선택 가이드](references/visuals/index.md) |
| **계층 · 분류 · 전략** | 11종 | `tree` · `org-chart` · `quadrant` · `venn` · `pyramid` · `nested` · `wardley` · `journey` · `story-map` · `service-blueprint` | [유형 선택 가이드](references/visuals/index.md) |
| **데이터 · 수량 · 차트** | 11종 | `bar` · `line` · `waterfall` · `radar` · `polar` · `scatter` · `treemap` · `sankey` · `heatmap` · `unit-grid` (`kami-ko chart`) | [차트 · 수식 지침](references/diagrams.md) |
| **도메인 · 특수 도식** | 9종 | `er` · `db-schema` · `uml-class` · `git-graph` · `event-modeling` · `requirement-traceability` · `packet-structure` · `procedure-chart` · `exploded` | [유형 선택 가이드](references/visuals/index.md) |
| **코드 · 터미널 카드 (NEW)** | **1종** | **`code-block`** — D2Coding · VS Code Dark+/Light+ · 줄번호 · 강조 행 · 우측 `→` 한글 주석 (`kami-ko code-block`) | [코드 카드 상세](references/visuals/type-code-block.md) |

- **실제 장문·슬라이드 55종 전체 미리보기**: **[55종 시각화 갤러리 (GALLERY.md)](GALLERY.md)**
- **의미 기반 선택·보존·가로 배치 규칙**: **[시각화 지침 (references/visuals.md)](references/visuals.md)** · **[55종 전체 인덱스 (references/visuals/index.md)](references/visuals/index.md)**

---

## 4. 논문 수식·의사코드 & 코드·터미널 전용 시각디자인

### 4.1 논문용 LaTeX 수식과 의사코드
본문 인라인·블록 수식의 크기와 기준선을 주변 한글·영문 텍스트에 맞추고, 논문의 식 번호(`\tag`, `\eqref`)를 유지합니다.

```markdown
식 \eqref{eq:ratio}에서 $b$는 0이 아닙니다.

$$r = \frac{a}{b}\tag{A.2}\label{eq:ratio}$$
```

- **[LaTeX 수식](references/diagrams.md)**: HTML·PDF에는 MathJax 벡터 SVG로, DOCX에는 편집 가능한 Word 수식(OMML)으로 변환합니다. 복잡한 식 번호 배치로 그림 대체가 필요한 경우 `build.json`의 `docx.math`에 사유를 기록합니다.
- **[논문형 의사코드](references/long-doc.md#논문형-의사코드)**: `pseudocode` 펜스 또는 `algorithmic`·`algpseudocode` 명령으로 제목·입출력 조건(`Require`/`Ensure`)·줄번호·들여쓰기 범위를 조판합니다.

### 4.2 코드블록 전용 폰트(D2Coding)와 VS Code 구문 강조 (`1.22.0-ko.1`)
`1.22.0-ko.1`에서는 **일반 마크다운 펜스 코드블록**과 **고급 코드·터미널 시각카드(`code-block`)**를 함께 지원합니다.

<img src="./assets/readme-code-block-demo.png" width="100%" alt="kami-ko 1.22.0-ko.1 code-block CLI로 생성한 Ubuntu bash Dark+ 터미널 카드: D2Coding 고정폭 글꼴, 줄번호, 3행 강조, 우측 정렬 한글 주석">

- **일반 펜스 코드블록 (`<pre><code>`)**:
  - NAVER 공식 **D2Coding 비합자**(`Regular`·`Bold`)를 적용하고 본문·표의 인라인 `` `code` ``는 Pretendard를 유지합니다.
  - **WCAG AA(`>= 4.5:1`)** 기준을 만족하는 단일 정본(`scripts/vscode_theme.py`)으로 **5대 핵심 언어(`bash`, `powershell`, `python`, `rust`, `typescript`)**, Pygments 내장 언어(`json`, `yaml`, `toml`, `sql`, `diff` 등), 미지원 언어 단색 원문 보존을 HTML·PDF·DOCX(`Source Code` 스타일·음영·토큰 색상)에 공통 적용합니다.
  - 기본 테마는 Kami 종이 톤에 맞춘 **VS Code Light+(`#faf9f5`)**이며, frontmatter `code_theme: dark` 또는 블록별 ```` ```bash {.dark} ````·```` ```python {.light} ````로 전환할 수 있습니다.
  - 문서에 코드블록이 있을 때만 HTML에 D2Coding을 조건부 Base64 임베딩하며, `--embed-fonts` 지정 시 DOCX에도 Pretendard와 D2Coding을 함께 내장합니다.
- **55번째 시각자료 `code-block` (`kami-ko code-block SPEC.json OUTPUT.svg`)**:
  - `ubuntu-bash`·`powershell` 터미널 프레임, 줄번호, 행 강조, Pillow D2Coding 실측 기반 자동 줄바꿈, **우측 정렬 `→` 한글 주석**을 순수 SVG로 결정론 생성합니다.
  - `data-kami-code-block`·`data-kami-code-spec` 속성으로 차트(`data-kami-spec`)와 충돌 없이 `kami-ko visual` 단계에서 수동 변조(drift)를 자동 차단합니다.
- **전용 장문 블록**: 목차 앞 명령어 치트시트(`kami-before-toc`), 어두운 터미널 창(`kami-terminal`), Word 열 너비 고정 표(`kami-fixed-columns`)와 A4 가로 구역(`kami-landscape`)도 함께 지원합니다([장문 지침](references/long-doc.md)).

---

## 5. 통합 호환성 및 설치 — 4종 이너 하네스 × 3종 OS 환경

**`Antigravity CLI (agy)` · `Claude Code` · `Codex CLI` · `Hermes` 4종의 이너 하네스**와 **Windows 10/11 네이티브 x64 · Ubuntu WSL2 · Ubuntu Linux x86_64 3종의 OS 환경**에서 호환성 체크를 완료했습니다.

<img src="./assets/readme-compatibility.svg" width="100%" alt="Antigravity CLI(agy), Claude Code, Codex CLI, Hermes 4종 이너 하네스가 단일 kami-ko 1.22.0-ko.1 로컬 엔진으로 Windows 네이티브, Ubuntu WSL2, Ubuntu Linux에서 동작한다">

### 한 번에 끝내는 설치 및 환경 점검
받은 **`kami-ko` 폴더 전체**가 배포 단위입니다(`SKILL.md`만 복사하면 실행기·폰트·계약이 누락됩니다). 사용할 하네스의 스킬 폴더에 전체 폴더를 두고 패키지 루트에서 한 번만 설치 스크립트를 실행합니다.

| 환경 | 사전 준비 (최초 설치 시 네트워크 필요) | 설치 및 점검 명령 |
|---|---|---|
| **Ubuntu Linux (22.04/24.04+) · Ubuntu WSL2** | Rust(`1.85+`, edition 2024) · `uv` · Node.js(`>=20`, 22.12+ 권장) · Fontconfig · Pango · librsvg · Chromium 공유 라이브러리 | `bash scripts/setup.sh && ./target/release/kami-ko doctor` |
| **Windows 10/11 네이티브 x64** | Rust MSVC · C++ Build Tools · `uv` · Node.js(`>=20`) · MSYS2 UCRT64(Pango · librsvg · Fontconfig) | `& .\scripts\setup.ps1 -NativeBin "C:\msys64\ucrt64\bin"` 후 환경변수 지정 및 `doctor` |

```bash
# Ubuntu Linux / WSL2 — 패키지 루트에서 실행
bash scripts/setup.sh
./target/release/kami-ko doctor
```

```powershell
# Windows 10/11 PowerShell — 실제 MSYS2 경로에 맞게 조정
& .\scripts\setup.ps1 -NativeBin "C:\msys64\ucrt64\bin"
$env:KAMI_NATIVE_BIN = "C:\msys64\ucrt64\bin"
$env:WEASYPRINT_DLL_DIRECTORIES = $env:KAMI_NATIVE_BIN
& .\target\release\kami-ko.exe doctor
```

- 상세 OS 패키지 준비·하네스별 발견 경로·재설치 절차는 **[설치 안내](references/installation.md)** 를 따릅니다.
- Linux/WSL과 Windows의 `runtime/`(venv · Node 모듈 · 브라우저 캐시)은 서로 공유하지 않습니다. ARM64·macOS 설치기는 제공하지 않습니다.
- `doctor`는 Python/Node 의존성, MathJax, Mermaid, `Pretendard`·`D2Coding` Fontconfig 해석, 로컬 PDF 렌더와 Chromium 경로를 점검합니다.

### 검증 범위와 솔직한 한계 (`1.22.0-ko.1` 기준)

| 환경 / 하네스 | 확인된 범위 |
|---|---|
| **Ubuntu WSL2 / Linux x86_64 · `Antigravity CLI (agy)`** | Rust 200건 + 55종 `gallery` 실렌더(장문 59쪽·슬라이드 57쪽) + Python `test_code_block.py` 15/15 PASS, 5개 언어 6포맷 `inspect`·`browser-check` 및 육안 검수 통과 |
| **Ubuntu WSL2 / Linux x86_64 · `Codex CLI`** | 별도 워커 프로젝트 동기화(`runtime/` 보존), `doctor`, 5개 언어 장문·슬라이드 6포맷 `deliver.ready: true`, `fallback_spans: 0`, `outside: 0`, `browser-check` 및 육안 검수 통과 |
| **Windows 10/11 네이티브 x64 · `Hermes`** | `tools\kami-ko`·`.hermes\skills\kami-ko` 동기화 및 Windows 릴리스 빌드(`PANGOCAIRO_BACKEND=fc` Fontconfig 보정 포함), 기본 인코딩 Python 15/15 PASS, 6포맷 `deliver.ready: true`, DOCX 4종 폰트 내장 및 D2Coding 렌더 육안 검수 통과 |
| **Ubuntu WSL2 + Windows Word · `Claude Code`** | `kami-ko 1.22.0-ko.1` + `report-form-manager` 혼합 실문서(PDF 26쪽 · Windows Microsoft Word 실렌더 DOCX 28쪽)에서 D2Coding 내장(`.odttf`)·VS Code 강조·`code-block` 카드·RFM 표지/바닥글 공존 및 전 쪽 육안 검수 통과 |
| **미검증 한계** | Microsoft PowerPoint 데스크톱 앱 실화면은 미검증입니다(`inspect`의 PPTX OOXML·폰트·노트·16:9 구조 검사, PDF·Chromium `browser-check`로 확인). |

> 이전 버전의 상세 검증 기록도 그대로 보존합니다: [1.20.0-ko.2](references/검증_26121018_1_20_0_ko_2.md) · [1.20.0-ko.1](references/검증_26112816_1_20_0_ko_1.md) · [1.15.0-ko.5](references/검증_26100120_현지회신교정.md) · [ko.3](references/검증_26100115_배포업데이트.md) · [ko.2](references/verification.md).

---

## 6. 실무 핵심 CLI와 패키징 기능

```bash
# 1) 결정론 패키지 생성 (호출 작업 디렉터리의 Generation_docs/ 아래에 KST 명명으로 생성)
/설치된/kami-ko/target/release/kami-ko package-path "원본 한글 제목" --at 2026-10-01T14:00:00+09:00
/설치된/kami-ko/target/release/kami-ko report-package 원고.md

# 2) 코드·터미널 카드(55번째 유형) 및 데이터 차트 생성
/설치된/kami-ko/target/release/kami-ko code-block figures/cli.spec.json figures/cli.svg
/설치된/kami-ko/target/release/kami-ko chart figures/metrics.json figures/metrics.svg

# 3) 슬라이드 덱 추출 및 렌더
/설치된/kami-ko/target/release/kami-ko extract-slides 원고.md deck/source-slides.json
/설치된/kami-ko/target/release/kami-ko slides deck

# 4) 작업 회차 확정 복사 (adopt-package) · 완성 디자인 직접 조판 (compose)
/설치된/kami-ko/target/release/kami-ko adopt-package 작업폴더/3회차 "원본 한글 제목"
/설치된/kami-ko/target/release/kami-ko compose SPEC.json 출력폴더

# 5) 실제 파일 파싱·전 페이지 이미지 검수 및 브라우저 화면 검사
/설치된/kami-ko/target/release/kami-ko inspect 출력폴더
/설치된/kami-ko/target/release/kami-ko browser-check 출력폴더
```

### DOCX · PPTX 선택 옵션

| 옵션 | 지원 명령 | 동작 |
|---|---|---|
| `--embed-fonts` | `report`, `report-package`, `compose` | 번들 **Pretendard** Regular·Bold(코드블록 포함 시 **D2Coding** Regular·Bold까지)를 DOCX·PPTX에 내장합니다. 글꼴이 없는 PC의 Word·PowerPoint에서도 같은 글꼴로 보입니다. |
| `--docx-marks` | `report`, `report-package` | `--form-spec`의 바닥글(`page.footer_*`)과 표지 부제·추가 정보(`cover.subtitle`, `cover.meta_extra`)를 DOCX에 반영합니다. |
| `--docx-landscape` | `report`, `report-package` | DOCX 전체 구역을 A4 가로로 조판합니다(HTML·PDF 방향은 유지). |

- **공개 합성 예제 (`1.15.0-ko.2` 기준 보존)**: [보고서 원고](examples/report.md) · [PDF](examples/results/report/report.pdf) · [DOCX](examples/results/report/report.docx) · [HTML](examples/results/report/report.html) | [발표 원고](examples/slides/source.md) · [PDF](examples/results/slides/slides.pdf) · [PPTX](examples/results/slides/slides.pptx) · [HTML](examples/results/slides/slides.html) · [52종 초기 회귀 지표](examples/results/release-1.20.0-ko.1/render-checks.json)

---

## 7. 계승 기반과 릴리스 연혁

`kami-ko`는 **[Tw93의 Kami](https://github.com/tw93/Kami)** 를 fork하여 한국어·영어 장문 보고서와 16:9 발표자료에 집중하고, **[diagram-design](https://github.com/cathrynlavery/diagram-design)** 의 시각화 문법을 Kami 스타일로 재작성해 통합한 독립 배포판입니다.

<details>
<summary>Kami에서 이어받은 기반과 kami-ko에서 바꾼 부분 · 릴리스 연혁 (1.20.0-ko.1 ~ 1.22.0-ko.1)</summary>

| 항목 | Kami에서 이어받은 것 | kami-ko에서 변경·확장한 것 |
|---|---|---|
| 디자인 | 따뜻한 종이색·잉크 블루, 조판과 검수 기준 | 한·영 본문 Pretendard + 코드·터미널 D2Coding 비합자 번들 및 VS Code Light+/Dark+ |
| 문서 범위 | 다수 템플릿과 랜딩페이지 체계 | `long-doc`과 16:9 `slides` 두 모드에 집중 |
| 시각화 | 차트·도표 기본 기반 | diagram-design 54종 Kami 재작성 + `code-block` 1종(총 55종) 공통 계약 |
| 수식·코드 | MathJax·Mermaid 기반 | LaTeX 식 번호·OMML 편집 수식·논문형 의사코드·`kami-terminal`·`code-block` CLI |
| Office | DOCX·PPTX 제작 지침 | 3포맷 자동 생성, `--embed-fonts`, `--docx-marks`, `--docx-landscape`, `compose`, `adopt-package` |
| 실행·설치 | 스크립트·템플릿 구성 | Rust 실행기와 독립 runtime, 4종 하네스 × Windows/WSL2/Ubuntu Linux 설치 경로 |

- **1.22.0-ko.1**: NAVER D2Coding 비합자 번들(SIL OFL 1.1), WCAG AA VS Code Light+/Dark+ 단일 색상 정본과 HTML·PDF·DOCX 공통 구문 강조(조건부 임베딩 및 `--embed-fonts` DOCX D2Coding 내장), Windows `PANGOCAIRO_BACKEND=fc` 보정, 55번째 `kami-visual` 유형 `code-block` CLI 및 drift 검증.
- **1.21.0-ko.10**: 긴 식별자·금액·날짜 열 폭 상한 및 부호 뒤 줄바꿈 개선.
- **1.21.0-ko.9**: HTML·SVG 모든 일반 표의 글자 폭 기반 열 너비 통일(부분 강조 제한 및 SVG 폴백 경고 해제).
- **1.21.0-ko.7 ~ ko.8**: DOCX 그림 파일 절대경로 속성 제거, PDF 로컬 파일 링크 비활성화.
- **1.21.0-ko.4 ~ ko.6**: `facts.json` `blank_cells` 및 깊은 제목·목록 정합성, `kami-fixed-columns` Word 열 비율 고정, `--docx-marks` 표지 부제 반영.
- **1.21.0-ko.3**: `compose`, `--embed-fonts`, `--docx-marks`, `--docx-landscape`, `adopt-package`, `kami-before-toc`, `kami-terminal` 도입.
- **1.21.0-ko.1 ~ ko.2**: Kami 1.21.0 기반, 54종 시각화(`packet-structure`·`procedure-chart`), 선택형 `--form-spec` 계약, LaTeX 수식·의사코드 강화.
- **1.20.0-ko.1 ~ ko.2**: Kami 1.20.0 계승, diagram-design 2.6.181 12종 통합(52종), 범위 호환성 및 `fontconfig` `.uuid` 격리.

</details>

---

## 8. 회사·목적별 스타일 확장 — `report-form-manager` 권장

`kami-ko`는 모든 문서에서 흔들리지 않는 **공통 디자인 패턴과 조판 품질의 바닥선**을 고정하는 데 집중합니다. 특정 회사명이나 사내 양식을 `kami-ko` 내부에 직접 하드코딩하지 않으므로 업스트림 유지보수성과 범용성이 그대로 유지됩니다.

**여기에 회사 브랜드(로고 · 표지 CSS · 머리글/바닥글 · 대외비/내부용/외부용 문서분류)나 목적별 양식, 한국어 윤문·도메인 용어 교정·최종 발행 게이트를 적용하려면 독립 파트너 스킬인 [report-form-manager](https://github.com/tbvjvsladla/report-form-manager) 를 함께 사용하는 것을 권장합니다.**

<img src="./assets/form-spec-hook.svg" width="100%" alt="kami-ko 단독 실행과 선택형 --form-spec 외부 양식 오버레이 계약 흐름">

- **단독 실행 100% 보장**: `--form-spec`을 생략하면 `kami-ko`는 외부 스킬 없이 기본 Kami 디자인으로 완결 동작합니다.
- **중립 Fail-Closed 오버레이(`--form-spec`)**: `report-form-manager`가 생성한 중립 JSON(`schema_version: 1`)을 `kami-ko report ... --form-spec form-spec.json`으로 전달하면 로고 매직바이트·CSS 보안·경로를 Fail-Closed로 검증한 뒤 표지·로고·머리글/바닥글·브랜드 색·DOCX 속성에 적용합니다.
- **회사/목적별 L1~L4 계층 확장**:
  - **2계층 분리**: 공개 가능한 공통 엔진(윤문·용어 교정·4대 발행 게이트·Word/LibreOffice `export-check`)과 로컬 격리 Culture Layer(사명·로고·표지 CSS·사내 용어 사전)를 분리해 기밀 유출 없이 조직별 스타일을 운영합니다.
  - **완벽한 `kami-ko 1.22.0-ko.1` 공존**: `kami-ko`의 55종 시각자료·D2Coding 코드블록·`--embed-fonts`·`facts.json` 대조를 그대로 유지한 채 회사 양식과 문서분류(`internal` / `confidential` / `external`)를 얹어 최종 `Generation_docs/` 패키지로 확정할 수 있습니다.

```bash
# report-form-manager가 생성한 회사 양식 SPEC을 kami-ko에 느슨하게 연결하는 예시
/설치된/kami-ko/target/release/kami-ko report polished.md 출력폴더 --form-spec form-spec.json --embed-fonts --docx-marks
```

---

## 더 읽을 문서

| 문서 | 읽는 이유 |
|---|---|
| [SKILL.md](SKILL.md) | 4종 이너 하네스가 공통으로 따르는 작성·변환·검수 계약 |
| [55종 시각화 갤러리 (GALLERY.md)](GALLERY.md) | 55종 시각자료의 실제 장문·슬라이드 출력 미리보기 |
| [설치 안내](references/installation.md) | Windows · WSL2 · Ubuntu Linux OS 준비, 폴더 복사, 하네스별 등록 |
| [장문](references/long-doc.md) · [슬라이드](references/slides.md) | 모드별 원고 작성, `kami-before-toc`·`kami-terminal`·의사코드 계약 |
| [의미 기반 시각화](references/visuals.md) · [55종 인덱스](references/visuals/index.md) | 55종 유형 선택과 SVG 보존 계약 |
| [코드·터미널 카드 (type-code-block.md)](references/visuals/type-code-block.md) | 55번째 `code-block` JSON 스펙·터미널 프롬프트·우측 주석 규칙 |
| [수식·차트 (diagrams.md)](references/diagrams.md) | LaTeX 수식·Mermaid·`kami-ko chart` 적용 기준 |
| [완성 디자인 조판 (compose.md)](references/compose.md) | `compose` SPEC, HTML 규칙, Office 모델 계약 |
| [실행·검수 (production.md)](references/production.md) | 구조 검사와 실제 화면 확인의 차이 |
| [유지관리 (maintenance.md)](references/maintenance.md) | 기준 버전, 출처·라이선스, 선별 변경과 업데이트 경계 |

---

## 보안 고지 · 감사와 라이선스

신뢰할 수 있는 로컬 자료만 변환하세요. 렌더러는 보안 격리 서비스가 아니며 호스트 도구의 권한으로 파일을 읽습니다. 누락 이미지·잘못된 수식·미지원 Mermaid·필수 의존성 실패가 발생하면 일부 파일이 생성되었더라도 완성 결과로 전달하지 않습니다. 소스·자산 상태는 별도 해시 매니페스트 대신 Git(`git status --porcelain`, `git diff`)으로 확인합니다.

문서 디자인 체계와 템플릿·렌더링 기반을 공개해 주신 **Tw93와 Kami 기여자 여러분**, 풍부한 시각화 문법의 토대를 제공한 **diagram-design 기여자 여러분**, 그리고 한·영 본문과 고정폭 코드 정렬을 위해 훌륭한 오픈소스 글꼴을 공개해 주신 **Pretendard 제작자와 기여자 여러분**, **NAVER Corporation(D2Coding)과 기여자 여러분**께 깊이 감사드립니다.

- Kami 코드·템플릿: [MIT LICENSE](LICENSE)
- 시각화 54종 원 출처: [diagram-design](https://github.com/cathrynlavery/diagram-design) ([LICENSE.diagram-design](LICENSE.diagram-design)) — 55번째 `code-block` 유형은 kami-ko에서 신설
- Pretendard 글꼴: [SIL OFL 1.1 (assets/fonts/LICENSE)](assets/fonts/LICENSE) (무수정 번들)
- NAVER D2Coding 비합자 글꼴: [SIL OFL 1.1 (assets/fonts/LICENSE.D2Coding)](assets/fonts/LICENSE.D2Coding) (무수정 번들)
- 주요 제3자 저작권·라이선스 요약: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
