# 배포 검증 기록

검사일: 2026-09-10. 대상: kami-ko 1.15.0-ko.2. 수행·자기 점검: Codex. 독립 검토나 세 에이전트의 실제 세션 실행으로 표현하지 않는다.

## 환경과 결과

| 항목 | 실제 확인 | 상태 |
|---|---|---|
| WSL2, Ubuntu 24.04 x86_64 | 새 패키지의 Node·Python·라이브러리·Chromium 설치, Rust 빌드, doctor | 통과 |
| 경로 이동 | 공백·한글 경로로 전체 패키지를 이동하고 venv를 재생성. 기존 다운로드 캐시로 offline setup, doctor, 별도 cwd에서 보고서 생성과 PPTX 추출 | 통과 |
| Windows 네이티브 | Windows PowerShell 5.1.26100.9444의 Parser로 setup.ps1 문법 검사 | 통과(문법만) |
| Windows 네이티브 설치·렌더·트리 종료 | Windows PATH에 필요한 Rust 환경이 준비되지 않았고 UCRT64 시스템 설치를 수행하지 않음 | 미검증 |
| Linux 네이티브 | 별도 Linux OS·컨테이너 실행을 수행하지 않음. WSL의 Linux 라이브러리 실행과 구별 | 미검증 |
| Codex·Claude Code·Hermes | 공식 스킬 검색 경로와 공통 본체 확인, skill-creator 구조 검사 | 안내·구조 확인; 각 호스트 실제 세션은 미검증 |
| Word·PowerPoint 실화면 | Office 앱에서 직접 열지 않음 | 미검증 |

초기 source build에서 Rust 1.98.1, Node 24.15.0/npm 11.12.1, Python 3.12, WeasyPrint 68.1, MathJax 4.1.3, beautiful-mermaid 1.1.3을 사용했다. Puppeteer는 25.10.0, 실제 Chromium은 152.0.7977.75다. 패키지의 잠금 파일이 해소 버전의 정본이며 OS 패키지는 별도다.

## 실제 공개 산출물

| 예제 | 검사 |
|---|---|
| [보고서](../examples/results/report/report.pdf) | HTML/PDF/DOCX 생성, A4 PDF 4쪽, 표 1개, Mermaid 1개·수식 2개·차트 2개, DOCX 이미지 5개 |
| [슬라이드](../examples/results/slides/slides.pdf) | HTML/PDF/PPTX 생성, 6장, 16:9(12192000 × 6858000 EMU), 원본 발표자 노트 6개 보존 |

새 테스트가 배포 예제의 실제 바이너리 파일을 임시 폴더에 복사해 **다시 파싱**한다. 기존 inspection.json의 성공을 그대로 믿는 검사가 아니다. HTML/Office 표 셀 전체 일치, PDF의 72·84·100·84%·12, Pretendard 명시, PDF 페이지 경계 밖 텍스트 없음, PPTX 노트 원문 포함을 대조한다.

[보고서 구조 결과](../examples/results/report/inspection.json)와 [발표 구조 결과](../examples/results/slides/inspection.json), 각 PDF의 전 페이지 [보고서 미리보기](../examples/results/report/preview.png)·[발표 미리보기](../examples/results/slides/preview.png)를 제공한다. 전 페이지 접촉시트를 직접 확인했으며 발표용 차트 축·작은 범례는 실제 상영 크기에서 추가 조정할 수 있다. 이미지 속 문자열의 OCR 전수 대조를 수행했다는 뜻은 아니다.

최종 브라우저 검사에서는 1400px·800px 모두 표/텍스트 상자 넘침 0, 누락 이미지 0, 외부 HTTP 요청 0, 페이지 오류 0이었다. Pretendard가 로드되고 HTML 노트 토글 6개가 동작했다. **최종 검사는 Chromium 자체 sandbox 활성 상태**로 실행했다. WSL 도구 sandbox의 소켓 차단 때문에 해당 실행에는 외부 실행 권한을 사용했다. 두 sandbox는 서로 다르다.

## 재현할 검사

설치된 패키지 root에서 실행한다. 테스트는 전문 라이브러리와 번들 예제를 사용하므로 setup이 먼저 필요하다.

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --offline --locked -- -D warnings
cargo test --offline --locked
./target/release/kami-ko doctor
./target/release/kami-ko verify-package
```

Windows는 해당 실행 파일을 `kami-ko.exe`로 바꾸고 DLL 환경변수를 지정한다. `CARGO_TARGET_DIR`을 패키지 밖으로 지정한 개발 테스트는 `KAMI_KO_ROOT`도 패키지 root로 설정한다.

회귀 범위는 중첩 SVG, 양방향 pipe 처리·timeout·비정상 종료, 동적 수학 글리프·한영 수식, 라이브러리 부재·잘못된 수식·Mermaid, 한영 줄바꿈 coverage와 잘못된 수치/숨김 텍스트 거절, 두 모드·템플릿, CLI 누락 이미지, manifest 변조·추가 파일, 문서 링크, 실제 예제 재파싱이다. POSIX 프로세스 검사와 Windows 문법 검사를 Windows runtime 테스트로 합산하지 않는다.

## 실패에서 수정한 내용

- 최초 npm audit은 extract-zip 계열 취약성으로 high 4개를 보고했다. 배포본 Puppeteer를 24.43.1 → 25.10.0으로 변경하고 새 import 경로와 비동기 executablePath API를 반영했다. 최종 npm audit은 알려진 경고 0개다. 이는 모든 의존성의 보안 인증이 아니다. [상위 릴리스](https://github.com/puppeteer/puppeteer/releases/tag/puppeteer-v25.10.0), [관련 advisory](https://github.com/advisories/GHSA-7pqw-9j4j-h8q3).
- 없는 runtime 하위 경로에서도 Node가 상위 node_modules를 찾는 문제가 회귀 검사에서 드러났다. MathJax의 실제 해소 경로를 패키지 node_modules 내부로 제한했다.
- 패키지 이동 뒤 이전 빌드 캐시의 테스트가 컴파일 당시 경로를 기억했다. 테스트도 현재 실행 위치 또는 명시한 root를 해소하도록 변경했다. 운영 CLI는 처음부터 빌드 경로를 사용하지 않는다.
- 초안 예제의 마지막 짧은 문단이 별도 페이지로 넘어가 공개 합성 원고를 간결하게 다듬고 차트 글자를 키웠다. 사용자 원고를 줄여 검사를 통과시킨 것이 아니다.

## 남는 한계

모든 3 OS × 3 에이전트 조합을 실증하지 않았다. 각 미검증 환경에서는 설치 → doctor → 새 예제 생성 → inspect → browser-check → 실제 호스트 호출을 재현해야 한다. 구조 검사만으로 Office 실화면이나 모든 문서의 가독성을 보장하지 않는다. 임의 HTML을 안전하게 격리하는 시스템도 아니다.

이 패키지는 소스 배포본이다. target·venv·node_modules·브라우저·다운로드 캐시는 포함하지 않는다. 예제의 중간 AST·로그·개발 경로가 들어간 진단 파일은 제외하고 입력·최종 파일·미리보기·경로 독립적인 구조 결과를 보존했다.
