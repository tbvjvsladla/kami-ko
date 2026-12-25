---
name: kami-ko
description: 한국어·영어 자료를 Pretendard 기반 장문보고서(HTML·PDF·DOCX) 또는 16:9 발표슬라이드와 발표자 노트(HTML·PDF·PPTX)로 작성·변환한다. Markdown 원고, 메모·표·그림, 미완성 PPTX를 정리하여 배포 가능한 문서를 만들 때 사용한다.
---

# kami-ko

kami-ko 1.22.0-ko.1은 Tw93의 Kami 1.21.0에서 변경을 선별해 두 모드에 집중한 스킬이다. 호스트 에이전트가 자료 해석·내용 구성·작성·조판·렌더·검수를 이 스킬에서 수행한다. 별도 콘텐츠 관리 스킬이나 사전 승인 패키지를 요구하지 않는다.

## 모드와 산출물

| 요청 | 모드 | 최종 파일 |
|---|---|---|
| 논지·근거·표를 충분히 설명하는 보고서 | `long-doc` | HTML, PDF, DOCX |
| 발표 흐름과 장별 설명이 필요한 자료 | `slides` | 16:9 HTML, PDF, PPTX |

슬라이드 HTML은 장별 노트를 펼쳐 읽고, PDF는 발표 화면을 담는다. PPTX에는 발표자 노트를 넣는다. 본문·표는 Office에서 편집할 수 있다. 장문 DOCX는 변환 가능한 수식을 편집용 OMML로 넣고, 그림으로 대체한 식은 build.json의 docx.math에 사유를 남긴다. PPTX 수식과 일반 그림은 시각자료로 포함한다.

원고의 언어를 따라 한국어·영어를 사용한다. 본문·표·인라인 코드·차트·도표 설명과 노트에는 번들 Pretendard를, 펜스 코드블록과 `code-block` 시각자료에는 번들 D2Coding(비합자 고정폭)과 VS Code Light+/Dark+ 구문 강조를 적용한다. 수식은 MathJax의 벡터 글리프를 사용한다. SVG 텍스트로 남는 한국어·영어에는 Pretendard 또는 D2Coding을 지정하며, MathJax가 경로로 만든 라틴 문자에는 수학용 글리프가 남을 수 있다.

## 실행 환경 확인

사용자가 지정한 호스트를 우선한다. 지정이 없으면 현재 세션이 읽은 이 SKILL.md의 경로로 설치본을 확인한다. 자동 탐지 결과가 모호하면 실행을 멈추고 사용할 호스트와 경로를 묻는다. 전역 플러그인은 필요 없다.

설치본에서는 아래 CLI를 사용한다. 저장소 개발용 Cargo 시험은 [유지관리](references/maintenance.md)에서 다룬다. 이 SKILL.md가 있는 패키지 root에서 실행기를 찾는다. 다른 설치본의 `KAMI_KO_ROOT`가 남아 있으면 명령 앞에 `--root PACKAGE`를 넣어 발견한 폴더를 명시하고 같은 경로로 `doctor`와 작업 명령을 실행한다. 아래는 Linux/WSL 명령이며 Windows는 `target/release/kami-ko.exe`를 PowerShell의 `&`로 호출한다. 설치와 Windows DLL 환경변수는 [설치 안내](references/installation.md)를 읽는다. 미설치 환경은 누락과 필요한 실행 권한을 보고한다. 사용자 작업공간에서 실행기의 절대경로를 호출하거나 `--root PACKAGE`를 지정할 수 있다.

```bash
./target/release/kami-ko doctor
```

실행기는 패키지 내부의 `runtime/.venv`, `runtime/node_modules`, `runtime/browser-cache`와 시스템 Node.js(`>=20`, 또는 `KAMI_NODE`)를 사용한다. 누락·버전·경로 문제는 [실행·검수 지침](references/production.md)을 따른다. 다른 프로젝트의 설치 환경을 빌려 성공으로 표시하지 않는다.

## 자료에서 문서까지

1. **의도 추출:** 독자, 독자가 내려야 할 판단, 모드, 분량·형식, 꼭 남길 사실·자산을 원고와 요청에서 먼저 찾는다. 결과를 실질적으로 바꾸는 정보만 질문한다. 확정된 원고와 자료 초안을 구별한다. 부분 수정은 기존 원고와 모드를 유지하고 요청 범위만 고친다. 무인 실행에서 별도 스타일 지정이 없으면 장문과 슬라이드 모두 기본 Kami 스타일을 유지한다.
2. **자료 확인:** 최신 [작성 지침](references/writing.md)에 따라 주장·근거·출처·실제 자산을 정리한다. 미완성 PPTX는 아래 추출 명령으로 텍스트·표·노트·그림을 읽고 자료로 활용한다. 여러 판본이 있으면 선택한 원자료의 경로·판본과 선택 이유를 작업 기록에 남긴다. 호스트에 따라 문장 표현이 달라도 같은 원자료의 사실·수치·조건은 유지한다. 외부 사실을 추가할 때는 출처를 확인한다. 단순 조판을 위해 원고의 논지나 수치를 임의로 새로 쓰지 않는다.
3. **구조화:** 편성 전에 [원자료 대조](references/facts.md)에 따라 facts.json을 보존한다. 세 형식의 수치가 미검증이면 발행을 중지한다. 장문은 표지·목차·요약·장별 논지/근거/결론을, 슬라이드는 제목만 읽어도 논지가 이어지는 구성을 만든다. 최신 `references/schemas/long-doc.json` 또는 `slides.json`의 내용 계약을 참고하고 `content.json`에 핵심 구조·보존할 사실을 기록한다. 긴 완성 원고는 그 목차와 본문 구조를 존중한다. 내용 계약을 별도 사용자 제출물로 요구하지 않는다.
4. **조판:** [디자인 지침](references/design.md)과 선택 모드 지침을 적용한다. 장문은 [long-doc](references/long-doc.md), 슬라이드는 [slides](references/slides.md)를 읽는다. 표 처리·콘텐츠 작성은 최신 Kami를 기준으로 한다. 표의 열 너비는 렌더러가 글 길이에 맞춰 나누므로 원고에서 맞추지 않는다.
5. **시각자료:** 장문·슬라이드 모두 [의미 기반 시각화](references/visuals.md)를 적용한다. **표현은 재구성하도록 허용한다.** 원문·표·Mermaid·서술의 의미에 맞춰 55종 중 적절한 유형을 자율 선택하고 Kami 스타일 SVG를 작성한다. 시간·흐름·구조·분기처럼 관계를 보여 줘야 하는 내용은 시각자료로 그리고, 값을 찾아보거나 항목을 대조하는 내용은 표로 둔다. 사실·수치·조건·관계는 문서 전체에서 보존한다. flowchart·radar·bar 등 중복 유형도 이 경로로 통합한다. 막대·선·폭포·캔들 같은 데이터 차트는 좌표를 손으로 놓지 않는다. 수치를 JSON 스펙으로 쓰고 `kami-ko chart`로 SVG를 생성한 뒤 `visual` 계약에서 그 SVG를 참조한다. 터미널 프레임·줄번호·행 강조·우측 `→` 한글 주석이 필요한 핵심 코드는 `kami-ko code-block`으로 55번째 유형 `code-block` SVG를 생성해 참조한다. 스펙과 LaTeX는 [수식·보완 차트](references/diagrams.md)와 [코드·터미널 카드](references/visuals/type-code-block.md)를 따른다. 장문에 표가 4개 이상인데 `visuals`·`charts`가 0개이면 `deliver`의 `visuals_coverage` 경고가 발생하므로 의미 기반 시각자료로 재구성하거나 의도적 생략 사유(`no_visuals_reason`)를 frontmatter에 명시한다. 오류·누락 자산을 빈 그림이나 raw 코드로 대체하고 완료하지 않는다.
6. **렌더·검수:** 모드별 세 형식을 같은 확정 내용에서 만든다. [실행·검수 지침](references/production.md)에 따라 구조 검사와 실제 화면을 함께 확인한다. `report`·`slides` 결과(장문은 `build.json`에도 기록)의 `deliver`를 읽고, `ERROR`가 있으면 발행하지 않으며 `visuals_coverage` 등 `WARN` 항목도 원인(시각자료 무음 생략 등)을 해소하거나 명시적 예외 사유를 기록한 뒤 재검증한다. `gaps`의 `[DATA NEEDED: ...]`는 최종 보고에 나열한다. `inspect`의 페이지 이미지·접촉시트를 보고 회차마다 가장 눈에 띄는 결함 3개를 고쳐 다시 실행한다. 최대 3회차에서 멈추고 남은 결함을 보고한다. 실패를 수정한 뒤 영향받는 결과를 재검증한다.

## 자주 쓰는 명령

```bash
# 장문: 확정한 Markdown에서 HTML·PDF·DOCX를 함께 생성
./target/release/kami-ko report 원고.md Generation_docs/새보고서

# 결정론 패키지: 원본 파일명(또는 명시 subject)으로 새 Generation_docs 패키지를 만들고 렌더
./target/release/kami-ko report-package 원고.md
# 생성 없이 같은 이름을 검사한다. --at은 재현 가능한 dry-run 시각이다.
./target/release/kami-ko package-path "원본 한글 제목" --at 2026-09-12T14:30:45+09:00

# IR의 장·노트를 읽은 다음, 호스트 에이전트가 deck.json을 편성한 덱 폴더를 렌더
./target/release/kami-ko extract-slides 원고.md Generation_docs/새덱/source-slides.json
./target/release/kami-ko slides Generation_docs/새덱

# PPTX를 새로운 문서 작성의 입력 자료로 추출
./target/release/kami-ko import-pptx 초안.pptx Generation_docs/입력검토

# 디자인까지 끝낸 HTML과 Office 모델로 HTML·PDF와 DOCX 또는 PPTX를 생성
./target/release/kami-ko compose SPEC.json Generation_docs/새양식문서

# 작업 폴더에서 검수를 끝낸 렌더를 정식 이름의 새 패키지로 복사
./target/release/kami-ko adopt-package 작업폴더/3회차 "원본 한글 제목"

# 데이터 차트·코드카드: JSON 스펙에서 SVG를 생성한 뒤 visual 계약으로 참조
./target/release/kami-ko chart figures/매출.json figures/매출.svg
./target/release/kami-ko code-block figures/배포명령.spec.json figures/배포명령.svg

# 실제 파일을 파싱하고 전 페이지 검수 이미지를 생성
./target/release/kami-ko inspect Generation_docs/새보고서
./target/release/kami-ko check-content Generation_docs/새덱/content.json Generation_docs/새덱/문서.html
```

`report`는 확정 Markdown의 내용을 변환한다. 내용의 선택·구성·작성은 그 전에 호스트 에이전트가 수행한다. 자동 조판 명령 자체를 사실 검증이나 집필 품질 판정으로 설명하지 않는다. 자유 형식 자료도 호스트 에이전트가 같은 두 모드의 원고·덱으로 구성하여 처리할 수 있다.

`compose`는 표지·배치·색을 호출자가 이미 정한 문서에만 쓴다. SPEC 형식과 HTML이 지킬 규칙은 [완성된 HTML과 Office 모델의 조판](references/compose.md)에 있다. 기본 디자인으로 충분하면 `report`나 `slides`를 쓴다.

Office 파일의 선택 옵션은 필요할 때만 쓴다. 생략하면 결과가 달라지지 않는다. 받는 PC에 Pretendard가 없을 수 있으면 `report`·`report-package`·`compose`에 `--embed-fonts`를 준다. form-spec의 바닥글과 표지 추가 정보가 DOCX에도 보여야 하면 `--docx-marks`, DOCX 전체를 A4 가로로 만들려면 `--docx-landscape`를 `report`·`report-package`에 준다. 자세한 동작은 [장문 지침](references/long-doc.md)에 있다.

최종 파일은 사용자가 지정한 작업공간의 새 폴더에 둔다. `report-package`, `package-path`, `prepare-package`, `adopt-package`는 호출한 작업 디렉터리의 `Generation_docs/`와 `config/package-naming.yaml`의 `{skill}_{YYMMDDHH}_{원본 subject}` 규칙을 사용한다. 같은 시각의 기본 이름이 있으면 `_MM_SS`를 붙이며 한글과 공백은 유지한다. `package-path`는 생성하지 않는 dry-run이고 `prepare-package`는 빈 패키지와 `package-run.json`을 만든다. `adopt-package`는 `build.json`의 `deliver.ready`가 `true`이고 HTML·PDF·Office 파일이 모두 있는 폴더만 받아 복사하며 원본은 그대로 둔다. 명시 출력 경로를 쓰는 `report`도 지원한다.

패키지 예제·원고를 덮어쓰지 않는다. 호스트에 이미지 열기 도구가 없으면 검사 이미지 경로와 미검증 범위를 보고하며 화면을 봤다고 주장하지 않는다. HTML의 자산이 외부 네트워크 없이 열리는지 확인하고 세 파일 링크를 제공한다. Word/PowerPoint 실화면을 확인하지 못했다면 그 한계를 함께 밝힌다.

기준 버전·선별 이식 경계와 업데이트 방법은 [유지관리](references/maintenance.md)에 있다. 사용자 자료를 업데이트 확인 명목으로 외부에 전송하지 않는다.
