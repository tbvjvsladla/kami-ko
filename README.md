# kami-ko

> **한국어·영어 자료를 Pretendard 기반 보고서와 발표자료로 정리하고, HTML·PDF·Office 파일로 전달하는 문서 제작 스킬입니다.**
>
> 원본 프로젝트인 [Tw93의 Kami](https://github.com/tw93/Kami)에 [diagram-design](https://github.com/cathrynlavery/diagram-design) 를 함께 혼합하여 시각화 디자인(블록다이어그램)기능을 강화했다.
>
> 배포 버전 **1.21.0-ko.1** · 호스트 에이전트용 전체 폴더 패키지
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

발표 HTML에서는 장별 노트를 펼쳐 읽습니다. PDF는 발표 화면을 담고, PPTX는 발표자 노트를 보존합니다. 본문과 표는 Office에서 편집할 수 있지만 그림·수식의 내부 요소까지 Office 객체로 바꾸지는 않습니다.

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

### 표와 도식, 가로 페이지, 새 패키지

관계와 수량에 맞춰 54종 중 유형을 선택하고 SVG와 시각자료 계약을 작성합니다. 같은 `kami-visual` 계약이 보고서·발표자료에 연결됩니다. 넓은 표·그림은 A4 가로 구역에 배치하고 본문은 다시 세로로 이어집니다. [시각화 지침](references/visuals.md)에서 선택·보존·검수 기준을 확인합니다.

사용자 작업공간에서 설치된 실행기를 호출하면 `report-package`가 새 `Generation_docs/kami-ko_YYMMDDHH_원본제목` 폴더를 만듭니다. 출력 위치는 호출한 작업 디렉터리이며 설치 폴더에 고정되지 않습니다. `package-path`로 생성 없이 이름을 확인하고, `--at`으로 KST 명명을 재현할 수 있습니다.

```bash
# 사용자 작업공간에서 실제 설치 위치로 바꿔 호출
/설치된/kami-ko/target/release/kami-ko package-path "원본 한글 제목" --at 2026-10-01T14:00:00+09:00
/설치된/kami-ko/target/release/kami-ko report-package 원고.md
```

### 3. 변환 성공과 읽을 수 있는 결과를 구분합니다

`inspect`는 PDF 전 페이지 이미지, DOCX 표·폰트, PPTX 본문·노트·16:9 구조를 확인합니다. `browser-check`는 1400px·800px 화면에서 글꼴·이미지·표·노트를 검사합니다. 에이전트는 생성된 이미지를 직접 보고 넘침과 작은 그림도 확인해야 합니다.

HTML에는 로컬 폰트·그림을 포함합니다. PDF는 글꼴을 포함하지만 Office 파일은 Pretendard를 **지정할 뿐 글꼴 파일을 내장하지 않습니다**. Word·PowerPoint에서 같은 글꼴을 보려면 수신 환경에도 Pretendard가 있어야 합니다. HTML·PDF·Office의 페이지·줄바꿈이 완전히 같다는 보장은 없습니다.

### 장문과 발표로 보는 시각화 54종

같은 자료를 종이와 화면에서 어떻게 읽는지 비교해 보세요. 먼저 합성 실험의 본문과 표를 보여 주고, 이어서 [시각화 목록](references/visuals/catalog.json) 순서로 그림을 소개합니다. 각 쌍의 첫 그림은 장문, 두 번째는 발표입니다. 그림을 누르면 96dpi 원본이 열립니다.

[장문 PDF 전체 58쪽](examples/results/gallery/report.pdf) · [발표 PDF 전체 56장](examples/results/gallery/slides.pdf) · [합성 실험 원자료](examples/facts/facts.json)

[본문](#본문-body) · [일반 표](#일반-표-table) · [시스템 구성](#시스템-구성-architecture) · [IT 현황](#it-현황-it-state) · [분기 흐름](#분기-흐름-flowchart) · [메시지 순서](#메시지-순서-sequence) · [상태 전이](#상태-전이-state) · [개체 관계](#개체-관계-er) · [시간 흐름](#시간-흐름-timeline) · [담당자별 인계](#담당자별-인계-swimlane) · [두 축 분류](#두-축-분류-quadrant) · [다축 프로필](#다축-프로필-radar) · [방사형 수량](#방사형-수량-polar) · [순환과 피드백](#순환과-피드백-loop) · [포함 관계](#포함-관계-nested) · [계층 트리](#계층-트리-tree) · [조직과 보고선](#조직과-보고선-org-chart) · [계층 스택](#계층-스택-layers) · [집합과 교집합](#집합과-교집합-venn) · [피라미드와 퍼널](#피라미드와-퍼널-pyramid) · [막대 비교](#막대-비교-bar) · [증감 누적](#증감-누적-waterfall) · [면적 비중](#면적-비중-treemap) · [연속 추이](#연속-추이-line) · [일정과 의존성](#일정과-의존성-gantt) · [두 변수 분포](#두-변수-분포-scatter) · [플랫폼 전체 흐름](#플랫폼-전체-흐름-high-level) · [단계와 조직 매트릭스](#단계와-조직-매트릭스-process) · [데이터 정제 단계](#데이터-정제-단계-medallion) · [데이터 이동](#데이터-이동-data-flow) · [플랫폼 통합](#플랫폼-통합-dp-integration) · [역할별 권한](#역할별-권한-dp-security-matrix) · [분기 수량 흐름](#분기-수량-흐름-sankey) · [원인 분석](#원인-분석-fishbone) · [가치와 진화 지도](#가치와-진화-지도-wardley) · [작업 상태 보드](#작업-상태-보드-kanban) · [사용자 여정](#사용자-여정-journey) · [배포 구성](#배포-구성-deployment) · [공유 의존성과 순환](#공유-의존성과-순환-dependency) · [클래스 구조](#클래스-구조-uml-class) · [출시 범위 지도](#출시-범위-지도-story-map) · [물리 데이터베이스](#물리-데이터베이스-db-schema) · [행×열 강도](#gallery-heatmap) · [단위 격자](#단위-격자-unit-grid) · [단계 레일](#단계-레일-steps) · [브랜치 이력](#브랜치-이력-git-graph) · [임계 경로망](#임계-경로망-schedule-network) · [이벤트 모델링](#이벤트-모델링-event-modeling) · [요구사항 추적](#요구사항-추적-requirement-traceability) · [서비스 청사진](#서비스-청사진-service-blueprint) · [구성 변경 비교](#구성-변경-비교-architecture-delta) · [생화학 공정도](#생화학-공정도-sbgn) · [분해 축측도](#분해-축측도-exploded) · [축측 평면도](#축측-평면도-axonometric-plan) · [패킷 구조](#패킷-구조-packet-structure) · [서류 절차](#서류-절차-procedure-chart)

#### 본문 (body)

[장문 58쪽](examples/results/gallery/report.pdf#page=58) · [발표 56장](examples/results/gallery/slides.pdf#page=56)

<a href="examples/results/gallery/body-report.png"><img src="examples/results/gallery/body-report.png" width="560" alt="본문 · 장문"></a> <a href="examples/results/gallery/body-slides.png"><img src="examples/results/gallery/body-slides.png" width="768" alt="본문 · 발표"></a>

#### 일반 표 (table)

[장문 3쪽](examples/results/gallery/report.pdf#page=3) · [발표 1장](examples/results/gallery/slides.pdf#page=1)

<a href="examples/results/gallery/table-report.png"><img src="examples/results/gallery/table-report.png" width="560" alt="일반 표 · 장문"></a> <a href="examples/results/gallery/table-slides.png"><img src="examples/results/gallery/table-slides.png" width="768" alt="일반 표 · 발표"></a>

#### 시스템 구성 (architecture)

[장문 4쪽](examples/results/gallery/report.pdf#page=4) · [발표 2장](examples/results/gallery/slides.pdf#page=2)

<a href="examples/results/gallery/architecture-report.png"><img src="examples/results/gallery/architecture-report.png" width="720" alt="시스템 구성 · 장문"></a> <a href="examples/results/gallery/architecture-slides.png"><img src="examples/results/gallery/architecture-slides.png" width="768" alt="시스템 구성 · 발표"></a>

#### IT 현황 (it-state)

[장문 5쪽](examples/results/gallery/report.pdf#page=5) · [발표 3장](examples/results/gallery/slides.pdf#page=3)

<a href="examples/results/gallery/it-state-report.png"><img src="examples/results/gallery/it-state-report.png" width="720" alt="IT 현황 · 장문"></a> <a href="examples/results/gallery/it-state-slides.png"><img src="examples/results/gallery/it-state-slides.png" width="768" alt="IT 현황 · 발표"></a>

#### 분기 흐름 (flowchart)

[장문 6쪽](examples/results/gallery/report.pdf#page=6) · [발표 4장](examples/results/gallery/slides.pdf#page=4)

<a href="examples/results/gallery/flowchart-report.png"><img src="examples/results/gallery/flowchart-report.png" width="720" alt="분기 흐름 · 장문"></a> <a href="examples/results/gallery/flowchart-slides.png"><img src="examples/results/gallery/flowchart-slides.png" width="768" alt="분기 흐름 · 발표"></a>

#### 메시지 순서 (sequence)

[장문 7쪽](examples/results/gallery/report.pdf#page=7) · [발표 5장](examples/results/gallery/slides.pdf#page=5)

<a href="examples/results/gallery/sequence-report.png"><img src="examples/results/gallery/sequence-report.png" width="720" alt="메시지 순서 · 장문"></a> <a href="examples/results/gallery/sequence-slides.png"><img src="examples/results/gallery/sequence-slides.png" width="768" alt="메시지 순서 · 발표"></a>

#### 상태 전이 (state)

[장문 8쪽](examples/results/gallery/report.pdf#page=8) · [발표 6장](examples/results/gallery/slides.pdf#page=6)

<a href="examples/results/gallery/state-report.png"><img src="examples/results/gallery/state-report.png" width="720" alt="상태 전이 · 장문"></a> <a href="examples/results/gallery/state-slides.png"><img src="examples/results/gallery/state-slides.png" width="768" alt="상태 전이 · 발표"></a>

#### 개체 관계 (er)

[장문 9쪽](examples/results/gallery/report.pdf#page=9) · [발표 7장](examples/results/gallery/slides.pdf#page=7)

<a href="examples/results/gallery/er-report.png"><img src="examples/results/gallery/er-report.png" width="720" alt="개체 관계 · 장문"></a> <a href="examples/results/gallery/er-slides.png"><img src="examples/results/gallery/er-slides.png" width="768" alt="개체 관계 · 발표"></a>

#### 시간 흐름 (timeline)

[장문 10쪽](examples/results/gallery/report.pdf#page=10) · [발표 8장](examples/results/gallery/slides.pdf#page=8)

<a href="examples/results/gallery/timeline-report.png"><img src="examples/results/gallery/timeline-report.png" width="720" alt="시간 흐름 · 장문"></a> <a href="examples/results/gallery/timeline-slides.png"><img src="examples/results/gallery/timeline-slides.png" width="768" alt="시간 흐름 · 발표"></a>

#### 담당자별 인계 (swimlane)

[장문 11쪽](examples/results/gallery/report.pdf#page=11) · [발표 9장](examples/results/gallery/slides.pdf#page=9)

<a href="examples/results/gallery/swimlane-report.png"><img src="examples/results/gallery/swimlane-report.png" width="720" alt="담당자별 인계 · 장문"></a> <a href="examples/results/gallery/swimlane-slides.png"><img src="examples/results/gallery/swimlane-slides.png" width="768" alt="담당자별 인계 · 발표"></a>

#### 두 축 분류 (quadrant)

[장문 12쪽](examples/results/gallery/report.pdf#page=12) · [발표 10장](examples/results/gallery/slides.pdf#page=10)

<a href="examples/results/gallery/quadrant-report.png"><img src="examples/results/gallery/quadrant-report.png" width="720" alt="두 축 분류 · 장문"></a> <a href="examples/results/gallery/quadrant-slides.png"><img src="examples/results/gallery/quadrant-slides.png" width="768" alt="두 축 분류 · 발표"></a>

#### 다축 프로필 (radar)

[장문 13쪽](examples/results/gallery/report.pdf#page=13) · [발표 11장](examples/results/gallery/slides.pdf#page=11)

<a href="examples/results/gallery/radar-report.png"><img src="examples/results/gallery/radar-report.png" width="720" alt="다축 프로필 · 장문"></a> <a href="examples/results/gallery/radar-slides.png"><img src="examples/results/gallery/radar-slides.png" width="768" alt="다축 프로필 · 발표"></a>

#### 방사형 수량 (polar)

[장문 14쪽](examples/results/gallery/report.pdf#page=14) · [발표 12장](examples/results/gallery/slides.pdf#page=12)

<a href="examples/results/gallery/polar-report.png"><img src="examples/results/gallery/polar-report.png" width="720" alt="방사형 수량 · 장문"></a> <a href="examples/results/gallery/polar-slides.png"><img src="examples/results/gallery/polar-slides.png" width="768" alt="방사형 수량 · 발표"></a>

#### 순환과 피드백 (loop)

[장문 15쪽](examples/results/gallery/report.pdf#page=15) · [발표 13장](examples/results/gallery/slides.pdf#page=13)

<a href="examples/results/gallery/loop-report.png"><img src="examples/results/gallery/loop-report.png" width="720" alt="순환과 피드백 · 장문"></a> <a href="examples/results/gallery/loop-slides.png"><img src="examples/results/gallery/loop-slides.png" width="768" alt="순환과 피드백 · 발표"></a>

#### 포함 관계 (nested)

[장문 16쪽](examples/results/gallery/report.pdf#page=16) · [발표 14장](examples/results/gallery/slides.pdf#page=14)

<a href="examples/results/gallery/nested-report.png"><img src="examples/results/gallery/nested-report.png" width="720" alt="포함 관계 · 장문"></a> <a href="examples/results/gallery/nested-slides.png"><img src="examples/results/gallery/nested-slides.png" width="768" alt="포함 관계 · 발표"></a>

#### 계층 트리 (tree)

[장문 17쪽](examples/results/gallery/report.pdf#page=17) · [발표 15장](examples/results/gallery/slides.pdf#page=15)

<a href="examples/results/gallery/tree-report.png"><img src="examples/results/gallery/tree-report.png" width="720" alt="계층 트리 · 장문"></a> <a href="examples/results/gallery/tree-slides.png"><img src="examples/results/gallery/tree-slides.png" width="768" alt="계층 트리 · 발표"></a>

#### 조직과 보고선 (org-chart)

[장문 18쪽](examples/results/gallery/report.pdf#page=18) · [발표 16장](examples/results/gallery/slides.pdf#page=16)

<a href="examples/results/gallery/org-chart-report.png"><img src="examples/results/gallery/org-chart-report.png" width="720" alt="조직과 보고선 · 장문"></a> <a href="examples/results/gallery/org-chart-slides.png"><img src="examples/results/gallery/org-chart-slides.png" width="768" alt="조직과 보고선 · 발표"></a>

#### 계층 스택 (layers)

[장문 19쪽](examples/results/gallery/report.pdf#page=19) · [발표 17장](examples/results/gallery/slides.pdf#page=17)

<a href="examples/results/gallery/layers-report.png"><img src="examples/results/gallery/layers-report.png" width="720" alt="계층 스택 · 장문"></a> <a href="examples/results/gallery/layers-slides.png"><img src="examples/results/gallery/layers-slides.png" width="768" alt="계층 스택 · 발표"></a>

#### 집합과 교집합 (venn)

[장문 20쪽](examples/results/gallery/report.pdf#page=20) · [발표 18장](examples/results/gallery/slides.pdf#page=18)

<a href="examples/results/gallery/venn-report.png"><img src="examples/results/gallery/venn-report.png" width="720" alt="집합과 교집합 · 장문"></a> <a href="examples/results/gallery/venn-slides.png"><img src="examples/results/gallery/venn-slides.png" width="768" alt="집합과 교집합 · 발표"></a>

#### 피라미드와 퍼널 (pyramid)

[장문 21쪽](examples/results/gallery/report.pdf#page=21) · [발표 19장](examples/results/gallery/slides.pdf#page=19)

<a href="examples/results/gallery/pyramid-report.png"><img src="examples/results/gallery/pyramid-report.png" width="720" alt="피라미드와 퍼널 · 장문"></a> <a href="examples/results/gallery/pyramid-slides.png"><img src="examples/results/gallery/pyramid-slides.png" width="768" alt="피라미드와 퍼널 · 발표"></a>

#### 막대 비교 (bar)

[장문 22쪽](examples/results/gallery/report.pdf#page=22) · [발표 20장](examples/results/gallery/slides.pdf#page=20)

<a href="examples/results/gallery/bar-report.png"><img src="examples/results/gallery/bar-report.png" width="720" alt="막대 비교 · 장문"></a> <a href="examples/results/gallery/bar-slides.png"><img src="examples/results/gallery/bar-slides.png" width="768" alt="막대 비교 · 발표"></a>

#### 증감 누적 (waterfall)

[장문 23쪽](examples/results/gallery/report.pdf#page=23) · [발표 21장](examples/results/gallery/slides.pdf#page=21)

<a href="examples/results/gallery/waterfall-report.png"><img src="examples/results/gallery/waterfall-report.png" width="720" alt="증감 누적 · 장문"></a> <a href="examples/results/gallery/waterfall-slides.png"><img src="examples/results/gallery/waterfall-slides.png" width="768" alt="증감 누적 · 발표"></a>

#### 면적 비중 (treemap)

[장문 24쪽](examples/results/gallery/report.pdf#page=24) · [발표 22장](examples/results/gallery/slides.pdf#page=22)

<a href="examples/results/gallery/treemap-report.png"><img src="examples/results/gallery/treemap-report.png" width="720" alt="면적 비중 · 장문"></a> <a href="examples/results/gallery/treemap-slides.png"><img src="examples/results/gallery/treemap-slides.png" width="768" alt="면적 비중 · 발표"></a>

#### 연속 추이 (line)

[장문 25쪽](examples/results/gallery/report.pdf#page=25) · [발표 23장](examples/results/gallery/slides.pdf#page=23)

<a href="examples/results/gallery/line-report.png"><img src="examples/results/gallery/line-report.png" width="720" alt="연속 추이 · 장문"></a> <a href="examples/results/gallery/line-slides.png"><img src="examples/results/gallery/line-slides.png" width="768" alt="연속 추이 · 발표"></a>

#### 일정과 의존성 (gantt)

[장문 26쪽](examples/results/gallery/report.pdf#page=26) · [발표 24장](examples/results/gallery/slides.pdf#page=24)

<a href="examples/results/gallery/gantt-report.png"><img src="examples/results/gallery/gantt-report.png" width="720" alt="일정과 의존성 · 장문"></a> <a href="examples/results/gallery/gantt-slides.png"><img src="examples/results/gallery/gantt-slides.png" width="768" alt="일정과 의존성 · 발표"></a>

#### 두 변수 분포 (scatter)

[장문 27쪽](examples/results/gallery/report.pdf#page=27) · [발표 25장](examples/results/gallery/slides.pdf#page=25)

<a href="examples/results/gallery/scatter-report.png"><img src="examples/results/gallery/scatter-report.png" width="720" alt="두 변수 분포 · 장문"></a> <a href="examples/results/gallery/scatter-slides.png"><img src="examples/results/gallery/scatter-slides.png" width="768" alt="두 변수 분포 · 발표"></a>

#### 플랫폼 전체 흐름 (high-level)

[장문 28쪽](examples/results/gallery/report.pdf#page=28) · [발표 26장](examples/results/gallery/slides.pdf#page=26)

<a href="examples/results/gallery/high-level-report.png"><img src="examples/results/gallery/high-level-report.png" width="720" alt="플랫폼 전체 흐름 · 장문"></a> <a href="examples/results/gallery/high-level-slides.png"><img src="examples/results/gallery/high-level-slides.png" width="768" alt="플랫폼 전체 흐름 · 발표"></a>

#### 단계와 조직 매트릭스 (process)

[장문 29쪽](examples/results/gallery/report.pdf#page=29) · [발표 27장](examples/results/gallery/slides.pdf#page=27)

<a href="examples/results/gallery/process-report.png"><img src="examples/results/gallery/process-report.png" width="720" alt="단계와 조직 매트릭스 · 장문"></a> <a href="examples/results/gallery/process-slides.png"><img src="examples/results/gallery/process-slides.png" width="768" alt="단계와 조직 매트릭스 · 발표"></a>

#### 데이터 정제 단계 (medallion)

[장문 30쪽](examples/results/gallery/report.pdf#page=30) · [발표 28장](examples/results/gallery/slides.pdf#page=28)

<a href="examples/results/gallery/medallion-report.png"><img src="examples/results/gallery/medallion-report.png" width="720" alt="데이터 정제 단계 · 장문"></a> <a href="examples/results/gallery/medallion-slides.png"><img src="examples/results/gallery/medallion-slides.png" width="768" alt="데이터 정제 단계 · 발표"></a>

#### 데이터 이동 (data-flow)

[장문 31쪽](examples/results/gallery/report.pdf#page=31) · [발표 29장](examples/results/gallery/slides.pdf#page=29)

<a href="examples/results/gallery/data-flow-report.png"><img src="examples/results/gallery/data-flow-report.png" width="720" alt="데이터 이동 · 장문"></a> <a href="examples/results/gallery/data-flow-slides.png"><img src="examples/results/gallery/data-flow-slides.png" width="768" alt="데이터 이동 · 발표"></a>

#### 플랫폼 통합 (dp-integration)

[장문 32쪽](examples/results/gallery/report.pdf#page=32) · [발표 30장](examples/results/gallery/slides.pdf#page=30)

<a href="examples/results/gallery/dp-integration-report.png"><img src="examples/results/gallery/dp-integration-report.png" width="720" alt="플랫폼 통합 · 장문"></a> <a href="examples/results/gallery/dp-integration-slides.png"><img src="examples/results/gallery/dp-integration-slides.png" width="768" alt="플랫폼 통합 · 발표"></a>

#### 역할별 권한 (dp-security-matrix)

[장문 33쪽](examples/results/gallery/report.pdf#page=33) · [발표 31장](examples/results/gallery/slides.pdf#page=31)

<a href="examples/results/gallery/dp-security-matrix-report.png"><img src="examples/results/gallery/dp-security-matrix-report.png" width="720" alt="역할별 권한 · 장문"></a> <a href="examples/results/gallery/dp-security-matrix-slides.png"><img src="examples/results/gallery/dp-security-matrix-slides.png" width="768" alt="역할별 권한 · 발표"></a>

#### 분기 수량 흐름 (sankey)

[장문 34쪽](examples/results/gallery/report.pdf#page=34) · [발표 32장](examples/results/gallery/slides.pdf#page=32)

<a href="examples/results/gallery/sankey-report.png"><img src="examples/results/gallery/sankey-report.png" width="720" alt="분기 수량 흐름 · 장문"></a> <a href="examples/results/gallery/sankey-slides.png"><img src="examples/results/gallery/sankey-slides.png" width="768" alt="분기 수량 흐름 · 발표"></a>

#### 원인 분석 (fishbone)

[장문 35쪽](examples/results/gallery/report.pdf#page=35) · [발표 33장](examples/results/gallery/slides.pdf#page=33)

<a href="examples/results/gallery/fishbone-report.png"><img src="examples/results/gallery/fishbone-report.png" width="720" alt="원인 분석 · 장문"></a> <a href="examples/results/gallery/fishbone-slides.png"><img src="examples/results/gallery/fishbone-slides.png" width="768" alt="원인 분석 · 발표"></a>

#### 가치와 진화 지도 (wardley)

[장문 36쪽](examples/results/gallery/report.pdf#page=36) · [발표 34장](examples/results/gallery/slides.pdf#page=34)

<a href="examples/results/gallery/wardley-report.png"><img src="examples/results/gallery/wardley-report.png" width="720" alt="가치와 진화 지도 · 장문"></a> <a href="examples/results/gallery/wardley-slides.png"><img src="examples/results/gallery/wardley-slides.png" width="768" alt="가치와 진화 지도 · 발표"></a>

#### 작업 상태 보드 (kanban)

[장문 37쪽](examples/results/gallery/report.pdf#page=37) · [발표 35장](examples/results/gallery/slides.pdf#page=35)

<a href="examples/results/gallery/kanban-report.png"><img src="examples/results/gallery/kanban-report.png" width="720" alt="작업 상태 보드 · 장문"></a> <a href="examples/results/gallery/kanban-slides.png"><img src="examples/results/gallery/kanban-slides.png" width="768" alt="작업 상태 보드 · 발표"></a>

#### 사용자 여정 (journey)

[장문 38쪽](examples/results/gallery/report.pdf#page=38) · [발표 36장](examples/results/gallery/slides.pdf#page=36)

<a href="examples/results/gallery/journey-report.png"><img src="examples/results/gallery/journey-report.png" width="720" alt="사용자 여정 · 장문"></a> <a href="examples/results/gallery/journey-slides.png"><img src="examples/results/gallery/journey-slides.png" width="768" alt="사용자 여정 · 발표"></a>

#### 배포 구성 (deployment)

[장문 39쪽](examples/results/gallery/report.pdf#page=39) · [발표 37장](examples/results/gallery/slides.pdf#page=37)

<a href="examples/results/gallery/deployment-report.png"><img src="examples/results/gallery/deployment-report.png" width="720" alt="배포 구성 · 장문"></a> <a href="examples/results/gallery/deployment-slides.png"><img src="examples/results/gallery/deployment-slides.png" width="768" alt="배포 구성 · 발표"></a>

#### 공유 의존성과 순환 (dependency)

[장문 40쪽](examples/results/gallery/report.pdf#page=40) · [발표 38장](examples/results/gallery/slides.pdf#page=38)

<a href="examples/results/gallery/dependency-report.png"><img src="examples/results/gallery/dependency-report.png" width="720" alt="공유 의존성과 순환 · 장문"></a> <a href="examples/results/gallery/dependency-slides.png"><img src="examples/results/gallery/dependency-slides.png" width="768" alt="공유 의존성과 순환 · 발표"></a>

#### 클래스 구조 (uml-class)

[장문 41쪽](examples/results/gallery/report.pdf#page=41) · [발표 39장](examples/results/gallery/slides.pdf#page=39)

<a href="examples/results/gallery/uml-class-report.png"><img src="examples/results/gallery/uml-class-report.png" width="720" alt="클래스 구조 · 장문"></a> <a href="examples/results/gallery/uml-class-slides.png"><img src="examples/results/gallery/uml-class-slides.png" width="768" alt="클래스 구조 · 발표"></a>

#### 출시 범위 지도 (story-map)

[장문 42쪽](examples/results/gallery/report.pdf#page=42) · [발표 40장](examples/results/gallery/slides.pdf#page=40)

<a href="examples/results/gallery/story-map-report.png"><img src="examples/results/gallery/story-map-report.png" width="720" alt="출시 범위 지도 · 장문"></a> <a href="examples/results/gallery/story-map-slides.png"><img src="examples/results/gallery/story-map-slides.png" width="768" alt="출시 범위 지도 · 발표"></a>

#### 물리 데이터베이스 (db-schema)

[장문 43쪽](examples/results/gallery/report.pdf#page=43) · [발표 41장](examples/results/gallery/slides.pdf#page=41)

<a href="examples/results/gallery/db-schema-report.png"><img src="examples/results/gallery/db-schema-report.png" width="720" alt="물리 데이터베이스 · 장문"></a> <a href="examples/results/gallery/db-schema-slides.png"><img src="examples/results/gallery/db-schema-slides.png" width="768" alt="물리 데이터베이스 · 발표"></a>

<a name="gallery-heatmap"></a>

#### 행×열 강도 (heatmap)

[장문 44쪽](examples/results/gallery/report.pdf#page=44) · [발표 42장](examples/results/gallery/slides.pdf#page=42)

<a href="examples/results/gallery/heatmap-report.png"><img src="examples/results/gallery/heatmap-report.png" width="720" alt="행×열 강도 · 장문"></a> <a href="examples/results/gallery/heatmap-slides.png"><img src="examples/results/gallery/heatmap-slides.png" width="768" alt="행×열 강도 · 발표"></a>

#### 단위 격자 (unit-grid)

[장문 45쪽](examples/results/gallery/report.pdf#page=45) · [발표 43장](examples/results/gallery/slides.pdf#page=43)

<a href="examples/results/gallery/unit-grid-report.png"><img src="examples/results/gallery/unit-grid-report.png" width="720" alt="단위 격자 · 장문"></a> <a href="examples/results/gallery/unit-grid-slides.png"><img src="examples/results/gallery/unit-grid-slides.png" width="768" alt="단위 격자 · 발표"></a>

#### 단계 레일 (steps)

[장문 46쪽](examples/results/gallery/report.pdf#page=46) · [발표 44장](examples/results/gallery/slides.pdf#page=44)

<a href="examples/results/gallery/steps-report.png"><img src="examples/results/gallery/steps-report.png" width="720" alt="단계 레일 · 장문"></a> <a href="examples/results/gallery/steps-slides.png"><img src="examples/results/gallery/steps-slides.png" width="768" alt="단계 레일 · 발표"></a>

#### 브랜치 이력 (git-graph)

[장문 47쪽](examples/results/gallery/report.pdf#page=47) · [발표 45장](examples/results/gallery/slides.pdf#page=45)

<a href="examples/results/gallery/git-graph-report.png"><img src="examples/results/gallery/git-graph-report.png" width="720" alt="브랜치 이력 · 장문"></a> <a href="examples/results/gallery/git-graph-slides.png"><img src="examples/results/gallery/git-graph-slides.png" width="768" alt="브랜치 이력 · 발표"></a>

#### 임계 경로망 (schedule-network)

[장문 48쪽](examples/results/gallery/report.pdf#page=48) · [발표 46장](examples/results/gallery/slides.pdf#page=46)

<a href="examples/results/gallery/schedule-network-report.png"><img src="examples/results/gallery/schedule-network-report.png" width="720" alt="임계 경로망 · 장문"></a> <a href="examples/results/gallery/schedule-network-slides.png"><img src="examples/results/gallery/schedule-network-slides.png" width="768" alt="임계 경로망 · 발표"></a>

#### 이벤트 모델링 (event-modeling)

[장문 49쪽](examples/results/gallery/report.pdf#page=49) · [발표 47장](examples/results/gallery/slides.pdf#page=47)

<a href="examples/results/gallery/event-modeling-report.png"><img src="examples/results/gallery/event-modeling-report.png" width="720" alt="이벤트 모델링 · 장문"></a> <a href="examples/results/gallery/event-modeling-slides.png"><img src="examples/results/gallery/event-modeling-slides.png" width="768" alt="이벤트 모델링 · 발표"></a>

#### 요구사항 추적 (requirement-traceability)

[장문 50쪽](examples/results/gallery/report.pdf#page=50) · [발표 48장](examples/results/gallery/slides.pdf#page=48)

<a href="examples/results/gallery/requirement-traceability-report.png"><img src="examples/results/gallery/requirement-traceability-report.png" width="720" alt="요구사항 추적 · 장문"></a> <a href="examples/results/gallery/requirement-traceability-slides.png"><img src="examples/results/gallery/requirement-traceability-slides.png" width="768" alt="요구사항 추적 · 발표"></a>

#### 서비스 청사진 (service-blueprint)

[장문 51쪽](examples/results/gallery/report.pdf#page=51) · [발표 49장](examples/results/gallery/slides.pdf#page=49)

<a href="examples/results/gallery/service-blueprint-report.png"><img src="examples/results/gallery/service-blueprint-report.png" width="720" alt="서비스 청사진 · 장문"></a> <a href="examples/results/gallery/service-blueprint-slides.png"><img src="examples/results/gallery/service-blueprint-slides.png" width="768" alt="서비스 청사진 · 발표"></a>

#### 구성 변경 비교 (architecture-delta)

[장문 52쪽](examples/results/gallery/report.pdf#page=52) · [발표 50장](examples/results/gallery/slides.pdf#page=50)

<a href="examples/results/gallery/architecture-delta-report.png"><img src="examples/results/gallery/architecture-delta-report.png" width="720" alt="구성 변경 비교 · 장문"></a> <a href="examples/results/gallery/architecture-delta-slides.png"><img src="examples/results/gallery/architecture-delta-slides.png" width="768" alt="구성 변경 비교 · 발표"></a>

#### 생화학 공정도 (sbgn)

[장문 53쪽](examples/results/gallery/report.pdf#page=53) · [발표 51장](examples/results/gallery/slides.pdf#page=51)

<a href="examples/results/gallery/sbgn-report.png"><img src="examples/results/gallery/sbgn-report.png" width="720" alt="생화학 공정도 · 장문"></a> <a href="examples/results/gallery/sbgn-slides.png"><img src="examples/results/gallery/sbgn-slides.png" width="768" alt="생화학 공정도 · 발표"></a>

#### 분해 축측도 (exploded)

[장문 54쪽](examples/results/gallery/report.pdf#page=54) · [발표 52장](examples/results/gallery/slides.pdf#page=52)

<a href="examples/results/gallery/exploded-report.png"><img src="examples/results/gallery/exploded-report.png" width="720" alt="분해 축측도 · 장문"></a> <a href="examples/results/gallery/exploded-slides.png"><img src="examples/results/gallery/exploded-slides.png" width="768" alt="분해 축측도 · 발표"></a>

#### 축측 평면도 (axonometric-plan)

[장문 55쪽](examples/results/gallery/report.pdf#page=55) · [발표 53장](examples/results/gallery/slides.pdf#page=53)

<a href="examples/results/gallery/axonometric-plan-report.png"><img src="examples/results/gallery/axonometric-plan-report.png" width="720" alt="축측 평면도 · 장문"></a> <a href="examples/results/gallery/axonometric-plan-slides.png"><img src="examples/results/gallery/axonometric-plan-slides.png" width="768" alt="축측 평면도 · 발표"></a>

#### 패킷 구조 (packet-structure)

[장문 56쪽](examples/results/gallery/report.pdf#page=56) · [발표 54장](examples/results/gallery/slides.pdf#page=54)

<a href="examples/results/gallery/packet-structure-report.png"><img src="examples/results/gallery/packet-structure-report.png" width="720" alt="패킷 구조 · 장문"></a> <a href="examples/results/gallery/packet-structure-slides.png"><img src="examples/results/gallery/packet-structure-slides.png" width="768" alt="패킷 구조 · 발표"></a>

#### 서류 절차 (procedure-chart)

[장문 57쪽](examples/results/gallery/report.pdf#page=57) · [발표 55장](examples/results/gallery/slides.pdf#page=55)

<a href="examples/results/gallery/procedure-chart-report.png"><img src="examples/results/gallery/procedure-chart-report.png" width="720" alt="서류 절차 · 장문"></a> <a href="examples/results/gallery/procedure-chart-slides.png"><img src="examples/results/gallery/procedure-chart-slides.png" width="768" alt="서류 절차 · 발표"></a>

### 이전 버전의 공개 예제

합성 원고와 번들 차트 데모로 이전 배포본 `1.15.0-ko.2`에서 생성한 공개 결과입니다. `1.15.0-ko.3`에서도 같은 원고를 새 출력 폴더에서 다시 생성하고 대조했습니다. 실제 업무 성과나 금융 시세가 아닙니다.

- [보고서 원고](examples/report.md) · [보고서 PDF](examples/results/report/report.pdf) · [보고서 DOCX](examples/results/report/report.docx) · [보고서 HTML](examples/results/report/report.html)
- [발표 원고](examples/slides/source.md) · [발표 PDF](examples/results/slides/slides.pdf) · [발표 PPTX](examples/results/slides/slides.pptx) · [발표 HTML](examples/results/slides/slides.html)

`1.20.0-ko.1`에서는 52종 견본 전체를 장문과 슬라이드로 한 번씩 렌더해 접촉시트로 확인했습니다. 장문은 56쪽(A4 가로 52쪽)·DOCX 그림 52개·세로→가로→세로 3구역이고, 슬라이드는 52장 모두 발표자 노트를 갖습니다. 그림 속 글자는 슬라이드에서 18px 이상으로 인쇄되도록 맞췄습니다. 회귀는 `cargo test --offline --test gallery -- --ignored`로 다시 실행하며 수치는 [render-checks.json](examples/results/release-1.20.0-ko.1/render-checks.json)에 있습니다.

## Kami에서 kami-ko로 — 물려받은 기반과 바꾼 부분

**1.21.0-ko.1**에는 Kami 1.21.0(`e2e167c17a0646d49504cb030e044bc6cf659cb0`)과 diagram-design(`f2013f5efdaedc65706aaf4fecedce7687c1223e`)에서 두 모드에 필요한 변경을 선별해 반영했습니다. 패킷 구조와 서류 절차를 추가하고 장문과 발표자료의 표·수치를 원자료와 대조합니다.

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
| [실행·검수](references/production.md) | 구조 검사와 실제 화면 확인의 차이 |
| [의미 기반 시각화](references/visuals.md) | 54종 SVG 선택·계약·가로 페이지 |
| [수식·다이어그램](references/diagrams.md) | Mermaid·MathJax·차트의 적용 기준 |
| [유지관리](references/maintenance.md) | 기반 버전, 출처·라이선스, 선별 변경, 업데이트 경계 |

## 감사와 라이선스

문서를 위한 디자인 체계와 템플릿, 렌더링·검수 기반을 공개해 주신 **Tw93와 Kami 기여자 여러분께 깊이 감사드립니다.** kami-ko가 한국어·영어 보고서와 발표자료에 집중할 수 있었던 것은 Kami가 좋은 출발점을 제공해 주었기 때문입니다. 그 설계와 기여를 존중하며, 원저작권과 라이선스 고지를 함께 보존합니다.

또한 한·영 문서를 일관된 글꼴로 읽을 수 있도록 Pretendard를 공개해 주신 제작자와 기여자 여러분께 감사드립니다.

Kami 코드·템플릿의 [MIT LICENSE 원문](LICENSE)과 Pretendard의 [OFL LICENSE 원문](assets/fonts/LICENSE)을 보존했습니다. 번들 TTF는 수정하지 않았습니다. Rust·Python·Node의 외부 의존성은 각각의 라이선스를 따르며 설치한 패키지의 고지를 유지합니다.

54종 시각화 지침의 원 출처([diagram-design](https://github.com/cathrynlavery/diagram-design))와 [diagram-design LICENSE](LICENSE.diagram-design)도 보존했습니다. 해당 통합은 의미·구성 지침을 Kami 스타일로 재작성한 것이며 외부 시각화 서비스를 실행하지 않습니다.
