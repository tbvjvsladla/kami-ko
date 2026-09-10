# 기준 소스와 유지관리

기반 upstream은 [Tw93/Kami](https://github.com/tw93/Kami), Kami 1.15.0, commit `6dda23fa598a6af4381bb85d95686dd9dd2630c0`이다. `skills/kami`의 두 모드와 공통 렌더링을 선별했다. 이 독립 배포 버전은 `1.15.0-ko.2`이며 기반 kami-ko는 `1.15.0-ko.1`이다. 실행기는 `rust/kami-ko`, 라이브러리는 `runtime`이다.

| 항목 | 선택 |
|---|---|
| 집필·콘텐츠·coverage·표 | 최신 Kami의 단독 문서 엔진 방향 |
| 문서 모드 | long-doc / slides, 한·영 템플릿 |
| Mermaid | 최신 beautiful-mermaid·normalizer + Markdown 입력 자동화 |
| LaTeX | 최신 MathJax, Node 로더·비동기 변환 수정 |
| DOCX | 최신 production의 HTML→PNG 자산→Pandoc 지침 자동화 |
| PPTX | 최신 python-pptx helper와 수용된 기준선의 배치·노트 연결 |
| 폰트·radar | 구 kami-ko의 Pretendard 파일·radar 예시 선별 보존 |
| RFM·OPC·managed lifecycle·콘텐츠 책임 위임 | 실행 의존성에서 제외 |
| 홈 캐시·전역 패키지·구형 uv | 사용하지 않음 |

`references/schemas`와 `content.py`는 최신 내용 계약을 두 모드로 줄였다. 완성 장문에 예시용 6~15쪽 목표를 강제하지 않는다. 긴 원고를 작은 schema 예시에 끼워 넣기 위해 줄이지 않는다.

혼합 한·영 제목의 줄바꿈 coverage 오탐을 수정했다. 수치 누락·더 큰 토큰의 일부·숨긴 텍스트가 통과하지 않는 회귀 검사를 유지한다. DOCX 수식은 중첩 SVG 바깥 경계를 보존한다.

업데이트 요청이 오면 기준 commit과 새 commit의 diff를 내용 지침·템플릿·렌더러·의존성·추가 모드로 나눠 검토한다. 두 모드에 필요한 변경만 선별하고 버전·잠금 파일·`source-manifest.json`을 갱신한다. 폐기한 모드·언어·관리 스킬을 복구하지 않는다. 기존 결과를 덮어쓰지 않고 공개 합성 예제와 Mermaid/LaTeX/radar/candle 사례를 새 폴더에서 검증한다.

Kami `LICENSE` 원문을 보존한다. Pretendard TTF는 수정하지 않으며 `assets/fonts/LICENSE`에 [공식 OFL 원문](https://github.com/orioncactus/pretendard/blob/main/LICENSE)을 둔다. npm·uv의 외부 라이브러리 라이선스는 해당 패키지에서 유지한다. 글꼴 이름·저작권·재배포 조건을 한국어 번역으로 대체하지 않는다.

## 독립 배포판의 변경

- 패키지 root를 실행 위치 또는 `--root`/`KAMI_KO_ROOT`에서 해소한다. 개발 경로를 컴파일 상수로 쓰지 않는다.
- Windows Python·Node·Pandoc 경로와 UTF-8, UCRT64 DLL 검색을 연결했다. base64는 Rust 라이브러리로 처리한다.
- 유한한 프로세스 대기와 동시 pipe 소비, Linux 프로세스 그룹/Windows taskkill 트리 종료를 사용한다. Windows의 트리 종료는 실환경 미검증이며 보안 격리가 아니다.
- Puppeteer 24.43.1 의존성의 extract-zip 보안 경고를 확인하여 배포본에서만 25.10.0으로 변경했다. 원본 잠금 파일은 변경하지 않았다.
- Codex·Claude Code·Hermes의 전체 폴더 등록 안내와 합성 예제를 추가했다. upstream 자동 덮어쓰기 업데이트는 없다.

소스 배포에는 의존성 바이너리·브라우저·venv를 포함하지 않는다. 자체 Rust 코드의 base64는 MIT OR Apache-2.0, sha2는 MIT OR Apache-2.0 라이선스 의존성이다. 설치된 의존성은 각 패키지 LICENSE를 유지한다. npm/uv audit은 취약성이 전혀 없음을 인증하지 않는다.
