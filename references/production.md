# 실행 환경과 최종 검수

패키지 root에서 Rust 진입점을 사용한다. 원고·경로·실행 제어는 `rust/kami-ko`, 문서 전문 API는 Python, Mermaid·MathJax·Puppeteer는 Node가 담당한다.

## 패키지 환경 복원

[OS별 설치 안내](installation.md)에 따라 전체 폴더에서 setup을 실행한다. 의존성 정본은 `Cargo.toml`, `Cargo.lock`, `runtime/pyproject.toml`, `runtime/package.json`이다. Python(`>=3.12,<3.15`), 시스템 Node.js(`>=20`: 20 LTS 또는 22+, Puppeteer 25.x는 22.12+ 권장)와 패키지 전용 `runtime/.venv`·`runtime/node_modules`·`runtime/browser-cache`(Chromium)를 사용한다. 다른 프로젝트의 설치 환경을 빌려오지 않는다.

`doctor`는 Python·Node 모듈 경로, 실제 MathJax/Mermaid 렌더, 한글 PDF, Fontconfig, 브라우저 파일을 확인한다. 브라우저 기동·Office 실화면 확인은 별도다. 초기 설치에는 네트워크가 필요하고 생성 HTML은 글꼴·이미지를 포함한다.

Windows는 `KAMI_NATIVE_BIN`과 `WEASYPRINT_DLL_DIRECTORIES`에 실제 UCRT64 bin을 지정한다. 아래 예는 Linux/WSL이며 Windows 실행 파일은 `target/release/kami-ko.exe`다.

## 검수 루프

변경할 때마다 아래 순서를 반복한다. 검증하지 않은 결과는 완료가 아니다.

1. `report` 또는 `slides`로 세 형식을 만든다.
2. 명령 결과의 `deliver`를 읽는다. `report`는 같은 내용을 출력 폴더의 `build.json`에도 남긴다.
3. `inspect`로 전 페이지 이미지와 접촉시트를 만든다.
4. `verification/`의 접촉시트로 전체 흐름을 살핀다. 임시 미리보기로 각 페이지 PNG를 열고 최종 PDF도 실제 크기(100%)로 보며 글자 가독성·잘림·겹침을 확인한다. 그림은 본문에 배치된 크기에서 읽히는지 살핀다. 이때 `deliver.review_checklist`를 확인한다. 한 곳에서 결함을 찾으면 문서 전체에서 같은 종류를 찾는다.
5. 원고·계약·스펙을 고치고 1번부터 다시 실행한다.

한 회차에는 가장 눈에 띄는 결함 3개를 고친다. 최대 3회차에서 멈추고 남은 결함을 목록으로 보고한다. 결과가 바뀌지 않는 수정을 반복하지 않는다. 호스트가 이미지를 볼 수 없으면 이미지 경로와 점검 목록을 사용자에게 넘기고 화면 확인을 생략했다고 밝힌다.

`deliver`는 `checks`, `gaps`, `review_checklist`, `ready`, `verdict`로 구성한다. 각 check는 `status`(`OK`·`WARN`·`ERROR`·`SKIP`), `check`, `detail`을 가진다.

| 모드 | 검사 |
|---|---|
| `report` | 남은 `{{...}}` 자리표시자, 수식, 데이터 차트 drift, 페이지 렌더, 목차 페이지 번호와 링크 대상 페이지 대조, 입력 옆에 `content.json`이 있을 때 내용 대조 |
| `slides` | 남은 자리표시자, 데이터 차트 drift, 렌더 페이지 수와 장수 일치, 생성한 `assets/composed-content.json`과 덱에 원래 있던 `content.json`(있는 경우)의 내용 대조 |

`ERROR`가 하나라도 있으면 `ready`는 false이고 `verdict`는 `NOT READY: ...`로 시작한다. 이 상태로 발행하지 않는다. `WARN`은 해당 페이지 이미지를 직접 보라는 신호다. `gaps`는 원고에 남은 `[DATA NEEDED: ...]` 표시이며, 비어 있지 않으면 최종 보고에 모두 나열한다. `READY: ...`도 자동 검사의 범위만 말하며 화면 검수를 대신하지 않는다.

## 실제 산출물 검사

```bash
./target/release/kami-ko inspect Generation_docs/문서폴더
./target/release/kami-ko browser-check Generation_docs/문서폴더
./target/release/kami-ko check-content Generation_docs/새덱/content.json Generation_docs/새덱/slides.html
```

- `inspect`: PDF 전 페이지 이미지·접촉시트, 경계 밖 텍스트, DOCX의 표 셀·폰트, PPTX의 본문·노트·표를 `verification/inspection.json`에 저장한다. 페이지 안의 겹침·작은 그림까지 자동 통과시키는 검사는 아니다.
- `browser-check`: 패키지 Chromium에서 1400px·800px 화면, Pretendard·이미지 로딩, 셀·텍스트 상자 넘침, 노트 토글을 확인한다. HTTP 요청은 차단하고 외부 의존으로 기록한다. Chromium 소켓이 샌드박스에 차단되면 해당 도구 실행 권한이 필요하다.
- Chromium 자체 sandbox는 기본 활성이다. 격리된 환경에서 신뢰한 합성 자료만 검사하며 OS가 정상 sandbox 기동을 지원하지 않는 경우 `KAMI_BROWSER_NO_SANDBOX=1`을 호출에 명시할 수 있다. 이 설정은 검사 기록의 `chromium_sandbox`에 남으며 임의 자료에 자동 적용하지 않는다.
- `check-content`: 최신 내용 계약의 구조와 HTML의 보이는 값·자산을 대조한다. 긴 산문의 의미나 출처의 사실을 재검증하는 도구는 아니다. 혼합 한·영 제목의 화면 줄바꿈과 배치 메타데이터를 구분한다.

표는 HTML과 DOCX/PPTX에서 모든 행·열·셀 값을 대조하고 PDF의 반복 머리행·긴 식별자·페이지 분할을 직접 본다. 브라우저 성공만으로 PDF의 표를 통과시키지 않는다. 열·수치를 지워 넘침을 해결하지 않는다. 기본 너비의 표는 셀 길이를 참고해 공간을 배분하되 원고의 명시 너비와 셀 값은 유지한다.

슬라이드의 장수·16:9·노트 내용도 실제 파일에서 대조한다. 사용자 지정 이미지 전체를 넣은 장은 native 본문과 구분한다. HTML은 폰트·이미지를 포함하며 PDF 폰트는 `pdffonts`로 확인한다. Office 파일은 Pretendard를 명시하되 글꼴 파일 자체를 내장하지 않는다. Word/PowerPoint 실화면을 보지 못하면 구조 확인과 시각 확인의 범위를 나눠 보고한다.

정적 내용 검사에는 이미지 OCR이 없다. 이미지 안의 제목·값을 누락으로 보고하면 원본 자산과 실제 화면을 대조하고 자동 검사 결과와 수동 확인 근거를 함께 남긴다. 검사 통과용 숨은 텍스트를 넣지 않는다. 큰 원본 Mermaid가 페이지에 맞춰 작아진 경우도 화면 검수 대상으로 남긴다. 렌더 성공이 가독성 통과를 뜻하지 않는다.

Pretendard에 없는 원문의 유니코드 수학 기호·이모지·상자 선은 OS 보조 글꼴로 표시될 수 있다. 실제 PDF의 해당 글리프와 한·영 본문의 글꼴을 구분해 확인한다. 중국어·일본어 템플릿을 지원한다는 뜻은 아니며, 모든 글리프가 Pretendard만으로 출력된다고 보고하지 않는다.

## 렌더 연결과 오류

새 도식은 [visuals.md](visuals.md)의 공통 계약으로 삽입한다. `visual` 명령의 SVG 구조·표시 라벨 검사와 타입별 테스트를 통과해도 최종 지면의 의미·가독성을 직접 확인한다. 장문 가로는 A4 크기 반전과 세로 복귀를 PDF·DOCX에서 모두 검사한다.

Windows Office가 있는 WSL 검증 환경에서는 `cargo build --release --offline -p kami-ko --example office_render` 후 `target/release/examples/office_render 문서.docx 검증폴더` 또는 PPTX를 실행할 수 있다. 실제 Word·PowerPoint로 PDF를 만들고 렌더러 버전을 기록한다. 검증 중 번들 폰트를 Windows 임시 폴더에서 세션 등록한 뒤 해제한다. 영구 글꼴 설치나 배포본 설치는 수행하지 않는다. 이 도구는 제작 엔진의 필수 의존성이 아니며 Office 사용 권한·설치 여부는 환경별로 확인한다.

최신 Kami의 DOCX 지침은 SVG를 PNG로 만든 HTML을 Pandoc에 넘기는 방식이다. `report`가 이를 자동화한다. 중첩 SVG는 완전한 바깥 SVG 단위로 옮긴다. DOCX에 A4·Pretendard·제목 스타일·반복 머리행을 적용하지만 웹과 동일한 줄·페이지는 보장하지 않는다.

Mermaid의 `marker orient="auto"`는 WeasyPrint에서 방향이 달라질 수 있다. librsvg로 marker·글자를 경로로 펼친 `print.svg`를 PDF에, PNG를 Office에 넣는다. `.mmd`, raw SVG, 정규화 SVG도 보존한다.

미지원 Mermaid·잘못된 수식·결측 자산·라이브러리 누락은 실패다. 실패 폴더에 일부 파일이 존재해도 세 형식의 완료 결과로 발행하지 않는다. 수정 후 새 폴더에서 재검증한다.

## WeasyPrint·PDF 함정

번호는 Kami `production.md`의 함정 번호를 따른다. kami-ko 파이프라인이 이미 처리하는 항목도 원인과 금지 사항을 남긴다.

### 24. 목차 행을 flex 컨테이너로 만들지 않는다

WeasyPrint 70.0은 `display:flex`인 앵커의 `::after`에서 `target-counter()`를 계산하지 못하고 모든 목차 번호를 `0`으로 출력한다. 번호 형식은 정상이라 글자 검사로는 드러나지 않는다. kami-ko는 목차 앵커를 block으로 두고 `::after`의 번호를 `float:right`로 배치한다. 목차를 고칠 때 `margin-left:auto`나 flex 정렬로 바꾸지 않는다. `report`의 `deliver`는 각 목차 행의 번호를 그 행이 링크하는 실제 페이지와 대조하므로 `0`이나 어긋난 번호는 `ERROR`가 된다.

### 25. 일부 PDF 리더에서 한글이 보이지 않는다

CID-keyed CFF 글꼴(OTF)을 WeasyPrint가 subset하면 텍스트 추출과 글꼴 내장은 정상이어도 MuPDF·macOS 미리보기 같은 리더에서 한글이 빈 칸으로 그려질 수 있다. Poppler는 같은 파일을 그리므로 한 리더의 성공은 근거가 되지 않는다. kami-ko는 Pretendard TrueType(glyf) 글꼴을 base64로 내장한다. CID-keyed CFF/OTF 글꼴로 바꾸지 않는다. `pdffonts`의 글꼴 이름과 텍스트 추출만으로 한글 표시를 판단하지 않고 렌더된 페이지 이미지를 본다.

### 26. 한글 단어가 줄 끝에서 중간에 끊긴다

WeasyPrint는 `word-break: keep-all`을 무시하므로 ‘파이프라 / 인을’처럼 어절 중간에서 줄이 바뀐다. kami-ko는 PDF 전용 사본인 `assets/<name>.pdf-source.html`에서만 한글을 포함한 단어의 글자 사이에 U+2060 WORD JOINER를 넣는다. HTML·DOCX·PPTX 입력은 바꾸지 않는다. 16단위(문자 하나 또는 `&amp;` 같은 문자 참조 하나가 1단위)보다 긴 단어는 좁은 셀에서 넘치지 않도록 끊을 수 있게 남긴다. `head`·`style`·`script`·`svg`·`math`·`pre`·`code`·`textarea`·`title` 안은 건너뛴다. `a`·`b`·`em`·`strong`·`span`·`sub`·`sup` 같은 인라인 태그를 사이에 둔 단어도 한 단어로 이어서 처리한다. 원본에 joiner나 단어별 span을 직접 넣지 않는다. 어절 단위 줄바꿈은 음절 단위보다 줄을 덜 채우므로 페이지 한도에 가까운 문서는 한두 줄을 줄여야 할 수 있다.

### 27. 음수 grid 선 번호가 무시된다

WeasyPrint는 `grid-column: 1 / -1`처럼 음수 grid 선 번호를 경고 없이 버린다. 두 열에 걸쳐야 할 항목이 첫 열에 남아 오른쪽 끝 요소가 페이지 중간에서 멈춘다. 브라우저는 정상으로 보이므로 PDF 페이지 이미지에서 확인한다. PDF용 CSS는 `grid-column: span 2`나 `1 / 3`처럼 양수로 명시한다.
