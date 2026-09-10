# 발표슬라이드와 노트

최신 Kami의 발표용 내용·디자인 판단에 수용된 초기 기준선의 HTML/PPTX 출력 연결을 적용한다. 입력 원고의 발표 내용과 제작 지시를 구분한다.

## 편성 입력

덱 폴더에 두 파일을 준비한다. 이것은 renderer의 내부 입력이며 사용자가 별도 관리 스킬을 통해 작성해야 하는 계약이 아니다.

- `source-slides.json`: `number`, `title`, `manuscript`, `notes`의 배열. 번호는 1부터 연속이다. `extract-slides`는 `## Slide 1. 제목`과 `### Speaker Note` 구조의 IR에서 이 파일을 만든다. 다른 자료는 호스트 에이전트가 읽고 같은 구조로 편성한다.
- `deck.json`: 문서 이름·맥락·원본 경로와 장별 배치 내용. 원고 장과 같은 순서·개수를 가진다.

```json
{
  "name": "발표자료",
  "deck_label": "평가 결과와 다음 결정",
  "source": "원고.md",
  "lang": "ko",
  "slides": [
    {"layout":"cover", "subtitle":"발표 범위", "lead":"핵심 판단"},
    {"layout":"columns", "lead":"주장을 뒷받침하는 비교", "columns":[
      {"label":"01", "title":"첫 근거", "body":"확인된 사실"},
      {"label":"02", "title":"둘째 근거", "body":"확인된 차이"}
    ], "conclusion":"이 비교가 뜻하는 것"}
  ]
}
```

예시는 구조 설명용이다. 실제 발표의 장수·배치·문구를 이 두 장으로 고정하지 않는다. `layout`은 `cover`, `columns`, `grid`, `diagram`, `image`, `figure`, `table`을 지원한다. `diagram`에는 `mermaid`, `caption`, `conclusion`을 사용하며, 둘로 나눌 때 `---FIGURE---`로 구분한다. `image`에는 실제 로컬 `image` 경로를 넣는다. `display_title`은 의미를 유지하는 화면 줄바꿈용이다.

수식·차트는 [시각자료 지침](diagrams.md)에 따라 렌더한 그림을 넣을 수 있다. 모든 수치를 이미지로 바꾸는 것은 아니다. 편집할 표는 native 표 요소를 사용하고 실제 셀·수치를 대조한다.

`figure`는 `image` 경로의 PNG/JPEG를 원래 비율로 제목·lead 아래에 배치하고 `caption`을 붙인다. `image`는 사용자 지정 완성 화면을 한 장 전체에 넣는다. `table`은 `rows`에 머리행을 포함한 같은 열 개수의 문자열 배열을 넣는다. 예: `[["지표","값"],["정확도","80"]]`. 긴 표는 한 장에 억지로 넣지 말고 의미별로 편성한다.

## 출력과 검수

`slides 덱폴더`가 같은 편성에서 HTML·PDF·PPTX를 생성한다. 기존 Speaker Note를 보존하고 화면에서 축약한 근거를 노트에 구분하여 넣는다. PDF에 제작 메모·Mermaid 코드·노트 토글을 인쇄하지 않는다.

HTML에서 창 너비를 바꾸고 노트를 열어 본다. PDF는 전 장을 이미지로 확인한다. PPTX의 본문·노트를 실제 파일에서 추출해 편성과 대조한다. Word/PowerPoint에 Pretendard가 없으면 글꼴 대체가 일어날 수 있으므로 실행 환경과 PDF 포함 여부를 구분해 보고한다. PPTX 내부에 글꼴을 넣었다고 별도 검증 없이 주장하지 않는다.

`image`와 `figure`의 상대 경로는 덱 폴더 기준으로 해소한다. 절대경로도 허용하지만 배포 예제에는 상대경로를 사용한다. 실행 가능한 작은 편성은 [합성 슬라이드 입력](../examples/slides/deck.json)을 참고한다.
