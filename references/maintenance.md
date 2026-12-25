# 기준 소스와 유지관리

이전 기반 upstream은 [Tw93/Kami](https://github.com/tw93/Kami), Kami 1.20.0, commit `ad1de198c4721902d4601a839b7c85b72fa0e15e`이다. `skills/kami`의 두 모드와 공통 렌더링을 선별했다. 이전 기준은 Kami 1.15.0, commit `6dda23fa598a6af4381bb85d95686dd9dd2630c0`이었다. 독립 배포 버전 `1.15.0-ko.3`은 최신 프로젝트 스킬 `1.15.0-ko.2`의 40종 시각화·가로 페이지·패키지 명명을 반영했다. 실행기는 `rust/kami-ko`, 라이브러리는 `runtime`이다.

현재 독립 배포는 `1.22.0-ko.1`이다. `1.21.0-ko.10` 기반 위에 NAVER 공식 D2Coding 비합자 Regular·Bold TTF 번들(SIL OFL 1.1), WCAG AA(`>= 4.5:1`) VS Code Light+/Dark+ 단일 색상 정본(`scripts/vscode_theme.py`)과 HTML·PDF·DOCX 공통 구문 강조(`scripts/highlight.py`, 조건부 D2Coding 임베딩, DOCX `Source Code` 스타일 보존, `--embed-fonts` 시 D2Coding 자동 내장), Windows Fontconfig(`PANGOCAIRO_BACKEND=fc`) SVG 렌더 보정, 그리고 55번째 `kami-visual` 유형 `code-block`(`kami-ko code-block` CLI 및 `data-kami-code-block`/`data-kami-code-spec` drift 검증)을 추가했다.

`1.21.0-ko.10`은 이름 하나가 열의 최소 너비로 잡는 자리를 10글자 폭까지로 줄이고, 금액과 날짜 같은 수는 16글자 폭까지 잡게 했다.

`1.21.0-ko.9`는 다음을 바꿨다. HTML로 남는 표에도 SVG 표와 같은 글자 폭 계산으로 열 너비를 나누고, `kami-fixed-columns` 밖의 구분선 길이는 너비로 쓰지 않으며, 낱말이 중간에서 끊기는 것을 줄인다. 그래서 `1.21.0-ko.2`의 부분 강조 금지, HTML 표 경고(`table_svg_coverage`의 `WARN`), 핵심 표를 시각자료로 먼저 바꾸라는 지침을 거뒀다. `1.21.0-ko.8`의 PDF에는 웹 주소, 메일, 전화, 문서 안의 링크만 남기고 나머지 링크는 글자만 남긴다. `1.21.0-ko.7`은 DOCX의 그림 속성(`pic:cNvPr`의 `descr`)에 남던 그림 파일의 전체 경로를 지운다. `1.21.0-ko.6`은 `1.21.0-ko.5`의 `--docx-marks`가 빠뜨리던 표지 부제를 DOCX에 넣는다. `1.21.0-ko.5`는 `1.21.0-ko.4`에 Word에서도 열 너비를 지키는 블록 `kami-fixed-columns`를 더했다. `1.21.0-ko.4`는 `1.21.0-ko.3`의 원자료 대조가 정상 문서를 거절하던 문제를 고치고 `blank_cells`를 더했다. `1.21.0-ko.3`은 `1.21.0-ko.2`에 완성된 HTML과 Office 모델을 조판하는 `compose`, Office 파일 글꼴 내장(`--embed-fonts`), DOCX 표식과 가로 용지(`--docx-marks`, `--docx-landscape`), 끝난 렌더를 정식 이름의 패키지로 복사하는 `adopt-package`를 더했다. 새 옵션을 쓰지 않는 `report`와 `slides`의 결과는 바뀌지 않는다.

이전 독립 배포 `1.21.0-ko.2`는 `1.21.0-ko.1`(Kami 1.21.0 `e2e167c17a0646d49504cb030e044bc6cf659cb0`, diagram-design `f2013f5efdaedc65706aaf4fecedce7687c1223e`) 기반 위에 장문 `kami-grid` 가중 열 폭·머리행 시각 구분, `table_svg_coverage`·`visuals_coverage` 마감 경고 게이트, HTML 폴백 표가 섞인 문서의 `source facts` 대조기 파서 정합성을 반영했다. 두 모드 모두 원자료 대조를 수행한다.

그 앞의 독립 배포는 `1.20.0-ko.2`이다. `1.20.0-ko.1`(Kami 1.16~1.20 계승, diagram-design 2.6.181 12종 추가로 52종 확장, Puppeteer 25.19.0 갱신)을 바탕으로 해시 무결성 검증을 전면 제거하고 시스템 Node.js(`>=20`)·Rust(`>=1.85`)·Python(`>=3.12,<3.15`) 범위 호환성, Ubuntu 22.04/24.04+ 설치 트러블슈팅 안내, fontconfig `.uuid` 격리를 반영했다. 해당 판본의 검증 기록은 [1.20.0-ko.2 검증 기록](검증_26121018_1_20_0_ko_2.md)에 두고, 직전 배포 결과는 [1.20.0-ko.1 검증 기록](검증_26112816_1_20_0_ko_1.md)에 보존한다.

이전 배포 `1.15.0-ko.5`는 Windows/Hermes ko.3 및 Ubuntu 컨테이너/Claude Code ko.4 회신에서 확인한 짧은 발표 계약·줄바꿈·권한·Markdown 목록·날짜 눈금 문제를 ko.3 기반에서 교정했다. 현지 ko.4의 전체 소스·패치는 수신되지 않아 그 커밋을 병합한 버전으로 표현하지 않는다. [현지 회신 교정 기록](검증_26100120_현지회신교정.md)에 증거 범위와 재검증 결과를 구분한다. 개발 프로젝트의 연결 스킬·실행기·runtime 소스는 변경하지 않았다.

| 항목 | 선택 |
|---|---|
| 집필·콘텐츠·coverage·표 | 최신 Kami의 단독 문서 엔진 방향 |
| 문서 모드 | long-doc / slides, 한·영 템플릿 |
| 시각화 | diagram-design 54종 의미·구성 지침의 Kami 재작성 + kami-ko 고유 `code-block` 1종(총 55종), 두 모드 공통 SVG 계약 |
| Mermaid | 의미 입력으로 해석·재구성, beautiful-mermaid는 호환·진단 도구로 유지 |
| LaTeX | 최신 MathJax, Node 로더·비동기 변환 수정 |
| DOCX | 최신 production의 HTML→PNG 자산→Pandoc 지침 자동화 |
| PPTX | 최신 python-pptx helper와 수용된 기준선의 배치·노트 연결 |
| 폰트·radar | Pretendard(본문·표·노트·인라인 코드)와 D2Coding 비합자(펜스 코드블록·코드카드) 번들 및 radar 예시 보존 |
| 외부 양식 관리 도구·OPC·managed lifecycle·콘텐츠 책임 위임 | 실행 의존성에서 제외 |
| 홈 캐시·전역 패키지·구형 uv | 사용하지 않음 |

`references/schemas`와 `content.py`는 최신 내용 계약을 두 모드로 줄였다. 완성 장문에 예시용 6~15쪽 목표를 강제하지 않는다. 긴 원고를 작은 schema 예시에 끼워 넣기 위해 줄이지 않는다.

혼합 한·영 제목의 줄바꿈 coverage 오탐을 수정했다. 수치 누락·더 큰 토큰의 일부·숨긴 텍스트가 통과하지 않는 회귀 검사를 유지한다. DOCX 수식은 중첩 SVG 바깥 경계를 보존한다.

업데이트 요청이 오면 기준 commit과 새 commit의 diff를 내용 지침·템플릿·렌더러·의존성·추가 모드로 나눠 검토한다. 두 모드에 필요한 변경만 선별하고 `VERSION`, 의존성 매니페스트(`Cargo.toml`, `Cargo.lock`, `runtime/pyproject.toml`, `runtime/package.json`), 이 출처·유지관리 기록을 갱신한다. 폐기한 모드·언어·관리 스킬을 복구하지 않는다. 기존 결과를 덮어쓰지 않고 공개 합성 장문·슬라이드와 Mermaid/LaTeX/radar/candle 사례를 새 폴더에서 검증한다.

Kami `LICENSE` 원문을 보존한다. Pretendard TTF는 수정하지 않으며 `assets/fonts/LICENSE`에 [공식 OFL 원문](https://github.com/orioncactus/pretendard/blob/main/LICENSE)을 둔다. D2Coding 비합자 TTF도 수정하지 않으며 `assets/fonts/LICENSE.D2Coding`에 SIL OFL 1.1 전문을, `THIRD_PARTY_NOTICES.md`에 주요 제3자 저작권 요약을 둔다. npm·uv의 외부 라이브러리 라이선스는 해당 패키지에서 유지한다. 글꼴 이름·저작권·재배포 조건을 한국어 번역으로 대체하지 않는다.

이전 diagram-design 원본은 commit `795eec47fd376e5dda0b9e056a49520060cd2f13`, plugin `2.6.181`이다. 52종의 의미·구성 문법을 `references/visuals/`에 재작성했으며 `LICENSE.diagram-design`을 보존한다. 원본의 폰트·팔레트·dark/motion·강제 노드 수·정보 생략 기본값은 가져오지 않았다. 이전 기준은 commit `8d8b2993ee2256ee7dfc0eeb3b5713aba3b60792`, plugin `2.6.22`, 40종이었다. 상류 업데이트 시 유형별 의미 문법과 Kami 스타일을 별도로 비교한다. `catalog.json`은 선택 안내이며 자동 유형 선택기가 아니다.

## 저장소 개발 전용 시험

설치본의 문서 생성에는 이 시험이 필요하지 않다. 소스 저장소 루트에서 `cargo test -p kami-ko`, `cargo clippy -p kami-ko --all-targets -- -D warnings`를 실행한다. 55종 단위 계약은 `rust/kami-ko/tests/visual_types.rs`, 고정 견본은 `rust/kami-ko/tests/fixtures/visuals/gallery/`다. 견본·예상 기하 검사는 실제 에이전트 선택이나 실물 검수를 대체하지 않는다. 배포 검증에서는 갤러리 양 모드 6형식(`cargo test --offline --test gallery -- --ignored`, 출력 `target/gallery-e2e/<run>/{report,slides}`)과 번들 공개 합성 원고의 보고서·슬라이드 E2E를 별도로 수행한다. 각 실행은 새 폴더를 만들며 `--ignored --nocapture`로 경로를 확인한다. 갤러리 시험은 55종을 장문·슬라이드로 렌더해 `inspect`·`browser-check`를 실행하고, 장문 쪽수·가로 쪽·DOCX 3구역·슬라이드 노트와 슬라이드 그림 글자 18px 이상을 단정한다. 접촉시트는 사람이 직접 본다. 개발 프로젝트의 비공개 지정 원고 5종은 배포·검증 입력에 포함하지 않는다.

## 독립 배포와 최신 기능의 연결

- 실행기의 패키지 위치는 실행 파일의 현재 위치 또는 `--root`/`KAMI_KO_ROOT`로 해소한다. 개발 머신의 경로를 컴파일 상수로 사용하지 않는다.
- Node 실행 파일은 `KAMI_NODE` 또는 `PATH`의 시스템 `node`(`>=20`, 21 제외)를 탐색하며, `runtime/node_modules`와 `runtime/browser-cache`의 패키지 내부 격리 검증은 그대로 유지한다.
- Windows Python·Node·Pandoc과 네이티브 DLL 경로, UTF-8, 유한한 프로세스 대기·pipe 소비·트리 종료는 기존 독립 배포 구현을 유지했다.
- Unix에서는 `fontconfig` 검색 경로를 `runtime/cache/fonts`(TTF 심볼릭 링크)로 격리해 `assets/fonts/.uuid` 생성을 방지한다.
- 55종 SVG는 `visual`과 `kami-visual` 계약으로 장문·슬라이드에 공통 삽입한다. A4 가로 블록과 세로 복귀를 PDF·DOCX에 반영한다.
- `package-path`/`prepare-package`/`report-package`/`adopt-package`의 산출물 root는 설치 폴더가 아니라 호출 작업 디렉터리의 `Generation_docs`다.
- 배포판의 Puppeteer(`^25.19.0`)와 패키지 내부 모듈 검사, Chromium sandbox 기본 활성 설정을 유지한다. 최신 원본의 고정 Linux 경로·개발 실행 경로로 되돌리지 않는다.
- `VERSION`과 실행기 `--help`의 버전을 일치시킨다.

소스 배포에는 `target`, `runtime/.venv`, `runtime/node_modules`, `runtime/browser-cache`, `runtime/uv.lock`, `runtime/package-lock.json`, 다운로드 캐시를 포함하지 않는다. 파일 상태와 변경 여부는 별도 해시 매니페스트 대신 Git(`git status --porcelain`, `git diff`)으로 확인하고 배포본에서 실제 렌더·검사를 수행한다. 이전 검사 내역은 [1.20.0-ko.2 검증 기록](검증_26121018_1_20_0_ko_2.md)에 두고, 기존 [배포 검증 기록](verification.md)과 [1.20.0-ko.1 검증 기록](검증_26112816_1_20_0_ko_1.md)은 과거 검사 기록으로 보존한다.
