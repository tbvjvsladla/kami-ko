# 완성된 HTML과 Office 모델의 조판

`compose`는 호출자가 디자인까지 끝낸 HTML과, 같은 내용을 담은 Office 모델을 받아 HTML·PDF와 DOCX 또는 PPTX를 만든다. 표지·목차·색·배치를 kami-ko가 정하지 않는다. 기본 디자인으로 충분한 문서는 `report`나 `slides`를 쓴다.

```bash
kami-ko compose SPEC.json OUTPUT [--embed-fonts]
```

`--embed-fonts`는 배포용 Pretendard Regular와 Bold 전체를 DOCX 또는 PPTX에 내장한다. 문서의 글과 배치는 바뀌지 않는다. 생략하면 Office 파일에는 글꼴 이름만 적힌다.

| `kind` | 산출물 | Office 모델 기록 |
|---|---|---|
| `document` | `report.html`, `report.pdf`, `report.docx` | `document.json` |
| `slides` | `report.html`, `report.pdf`, `report.pptx` | `scene.json` |

두 경우 모두 `source.md`(원고 사본), `build.json`, `assets/`를 함께 남긴다.

## SPEC

모든 객체는 아래에 없는 키를 거절한다. SPEC의 상대 경로는 SPEC 파일이 있는 폴더를, HTML의 상대 경로는 HTML 파일이 있는 폴더를 기준으로 한다.

| 키 | 필수 | 뜻 |
|---|---|---|
| `schema_version` | 예 | `1` |
| `kind` | 예 | `document` 또는 `slides` |
| `title` | 예 | 문서 제목. Office 문서 속성에 넣는다 |
| `author` | | Office 문서 속성의 작성자 |
| `lang` | | `ko`(기본) 또는 `en` |
| `source` | 예 | 원고 Markdown. `facts.json`과 `content.json`은 `report`처럼 이 파일 옆에서 찾는다 |
| `html` | 예 | 완성된 HTML 파일 |
| `no_visuals_reason` | | 표가 4개 이상인데 시각자료가 없을 때의 사유 |
| `document` | `kind`가 `document`일 때 | 문서 모델 |
| `slides` | `kind`가 `slides`일 때 | 슬라이드 모델 |

`kind`와 다른 모델을 함께 넣으면 오류다.

### 공통 값

- **글(`text`)**: 문자열, 또는 문자열과 `{"text", "bold", "color"}`를 섞은 배열. `\n`은 문단을 나누지 않는 줄바꿈이다. 빈 글은 오류다. 표의 셀은 빈 문자열을 허용한다.
- **색**: `#RGB` 또는 `#RRGGBB`.
- **정렬**: `align`은 `left`(기본)·`center`·`right`, `valign`은 `top`·`middle`·`bottom`이다. `valign`의 기본값은 슬라이드 글이 `top`, 표의 셀이 `middle`이다.
- **글꼴**: 모두 Pretendard다. 굵기는 Regular와 Bold 둘만 쓴다. 글자 크기는 1~400이다.
- **그림 파일**: `png`, `jpg`, `jpeg`, `svg`. 확장자와 실제 형식이 같아야 한다. SVG는 HTML에 글자를 경로로 바꾼 SVG로, Office에 PNG로 바꿔 넣는다.

### 문서 모델

```json
{
  "style": {"size_pt": 10.5, "line_height": 1.55, "color": "#141413", "heading_color": "#1B365D"},
  "sections": [
    {
      "orientation": "landscape",
      "margins_mm": {"top": 15, "right": 15, "bottom": 15, "left": 15},
      "footer": {"left": "내부용", "right": "{page} / {pages}"},
      "blocks": [{"type": "title", "text": "회의 기록"}]
    }
  ]
}
```

`style`의 네 값은 위가 기본값이다. `line_height`는 Word의 줄 간격 배수(0.5~5)다. 글자 크기를 생략하면 제목은 28pt, 소제목은 단계별로 21·16·12pt, 나머지는 `style.size_pt`다. 구역은 하나 이상이며 새 쪽에서 시작한다. 용지는 A4다. `orientation`은 `portrait`(기본) 또는 `landscape`, `margins_mm`의 기본값은 위 20·오른쪽 22·아래 22·왼쪽 22다. `header`와 `footer`는 `left`·`center`·`right` 글자를 받고 `{page}`와 `{pages}`를 쪽 번호 필드로 바꾼다. 적지 않은 구역의 머리글과 바닥글은 비운다. 앞 구역의 것을 물려받지 않는다. Word가 한글과 숫자·영문 사이를 스스로 벌리는 기능은 문서 전체에서 끈다. 띄어쓰기는 모델에 적은 그대로다.

| `type` | 키 |
|---|---|
| `title` | `text`, `size_pt`, `color`, `fill`, `align` |
| `banner` | `text`(제목), `subtitle`, `logo`: `{"src", "alt", "width_mm"(필수)}`, `fill`(필수), `color`(기본 `#FFFFFF`), `size_pt`(제목의 크기) |
| `heading` | `level`(1~3, 필수), `text`, `size_pt`, `color`, `align` |
| `paragraph` | `text`, `size_pt`, `color`, `fill`, `align`, `space_before_pt`, `space_after_pt` |
| `list` | `ordered`(기본 `false`), `items`: 글 또는 `{"text", "level"}`의 배열. `level`은 0~2 |
| `table` | 아래 표 모델. 열 너비는 `columns_mm`, 글자 크기는 `size_pt`. 띠 행, `line_height`, `cell_margins_pt`를 쓸 수 있다 |
| `picture` | `src`, `alt`, `width_mm`(필수), `align`, `visual`, `decorative` |

`fill`은 문단이나 배너의 배경색이다. 순서 있는 목록은 목록마다 1부터 다시 센다. 그림 높이는 원본 비율로 정한다. 표의 너비 합과 그림 너비는 구역의 본문 너비를, 그림 높이는 본문 높이를 넘을 수 없다. 본문은 가로세로 모두 20mm 이상 남아야 한다. `space_before_pt`와 `space_after_pt`는 0~400이다.

`banner`는 본문 너비의 바탕색 띠다. 왼쪽에 로고, 오른쪽에 제목과 부제를 놓고 세로로 가운데를 맞춘다. `subtitle`과 `logo`는 없어도 된다. 띠의 높이는 내용에 맞춰 늘어난다. `size_pt`를 생략하면 제목은 28pt이고, 부제는 언제나 `style.size_pt`다. 로고는 너비와 높이가 각각 본문의 절반을 넘을 수 없고, 로고를 뺀 너비가 35mm 이상 남아야 한다. 제목과 부제는 원자료 대조에서 글 두 개다. HTML의 `.cover-title`과 `.cover-meta`에 대응한다. Word에는 테두리 없는 표로 들어가지만 배치용이므로 편집 가능한 표의 수와 표 대조에서 뺀다. 이 표의 스타일 이름은 `Kami Banner`다.

### 슬라이드 모델

```json
{
  "width": 1280, "height": 720, "background": "#FFFFFF",
  "pages": [
    {"notes": "발표자 노트", "elements": [
      {"type": "text", "x": 60, "y": 40, "w": 1160, "h": 60, "text": "제목", "size_px": 40, "bold": true}
    ]}
  ]
}
```

길이와 글자 크기는 px이고 96px이 1인치다. 표의 `border_pt`만 pt다. `width`·`height`·`background`의 기본값은 위와 같다. 요소는 배열 순서대로 뒤에서 앞으로 쌓는다. 모든 요소에 `x`, `y`, `w`, `h`가 있어야 하고 슬라이드 밖으로 나가면 오류다. `notes`는 없으면 빈 노트다.

| `type` | 키 |
|---|---|
| `text` | `text`, `size_px`(필수), `bold`, `color`, `align`, `valign`, `line_height`(기본 1.3, 글자 크기의 배수인 고정 간격) |
| `shape` | `shape`: `rect`·`round_rect`·`ellipse`·`right_arrow`, `fill`, `stroke`, `stroke_px`(기본 1), `radius_px`(`round_rect`에만) |
| `table` | 아래 표 모델. 열 너비는 `columns`, 행 높이는 `row_heights`, 글자 크기는 `size_px` |
| `picture` | `src`, `alt`, `visual`, `decorative`. 그림을 `w`×`h`로 넣는다. 원본과 비율이 1% 넘게 다르면 오류다 |

`shape`에는 `fill`과 `stroke` 중 하나가 있어야 한다. 도형 안의 글은 별도 `text`로 얹는다. `radius_px`를 생략하면 PowerPoint 기본값(짧은 변의 약 1/6)이다. 슬라이드 한 변은 96~5376px이다.

### 표

표는 언제나 Office에서 고칠 수 있는 표로 들어간다. 그림으로 바꾸지 않는다.

| 키 | 뜻 |
|---|---|
| `rows` | 행의 배열. 모든 행의 열 수가 같아야 한다. 셀은 글 또는 `{"text", "bold", "color", "fill", "align", "valign"}`. 문서에서는 행 자리에 띠 `{"band": 셀}`을 둘 수 있다 |
| `header_rows` | 머리행 수. 기본 1, 본문 행이 하나 이상 남아야 한다. 문서에서는 쪽이 바뀔 때 되풀이한다 |
| `columns_mm` / `columns` | 열 너비. 없으면 같은 너비로 나눈다. 슬라이드에서는 합이 `w`와 같아야 한다 |
| `row_heights` | 슬라이드 행 높이. 없으면 같은 높이로 나눈다. 합이 `h`와 같아야 한다 |
| `size_pt` / `size_px` | 글자 크기. 기본은 9.5pt, 슬라이드는 16px |
| `line_height` | 문서 표의 줄 간격 배수(0.5~5). 기본 1.4. 띠와 머리행에도 적용한다 |
| `cell_margins_pt` | 문서 표의 셀 안쪽 여백 `{"top", "right", "bottom", "left"}`(0~50pt). 기본은 위아래 3, 좌우 5. 적지 않은 쪽은 기본값이다 |
| `header_fill`, `header_color` | 머리행 배경색과 글자색. 머리행은 굵게 쓴다 |
| `border_color`, `border_pt` | 선 색과 굵기(0~12pt). 기본 `#E8E6DC`, 0.5. 0이면 선이 없다 |

셀의 값이 표의 값보다 우선한다. 띠 행을 빼면 셀 병합은 지원하지 않는다.

`line_height`의 1은 Word가 정한 글꼴의 한 줄 높이이지 글자 크기가 아니다. Word 16에서 잰 Pretendard의 한 줄은 글자 크기의 약 1.55배이므로 CSS의 `line-height: 1.35`에 맞추려면 0.87쯤을 적는다.

띠는 열 전부를 덮는 행이다. 표를 나누지 않고 구분 제목을 넣을 때 쓴다.

```json
{"band": {"text": "1장 | 주요 결과", "fill": "#C9D6E8", "color": "#1B365D", "bold": true}}
```

- `band`의 값은 셀과 같다. 글만 적어도 되고, 굵기의 기본도 본문 셀과 같은 보통 굵기다. 빈 글은 오류다.
- 문서 표에만 쓴다. 머리행과 마지막 행에는 둘 수 없다. 열 수는 띠가 아닌 첫 행이 정한다.
- Word에서는 병합한 셀 하나이며 다음 행과 같은 쪽에 놓인다.
- HTML에서는 `colspan`으로 열 전부를 덮은 셀 하나로 적는다. 덮지 않은 열이 있으면 대조에 실패한다. PDF에서 띠가 쪽 끝에 홀로 남지 않게 하려면 그 `tr`에 `break-after: avoid`를 준다.
- `facts.json`에서는 값이 하나인 행 `["1장 | 주요 결과"]`로 적는다. `calculations`의 행 번호를 셀 때 띠도 센다.

### 그림

- `visual`은 `facts.json`의 `visuals` 키다. 원자료와 대조할 SVG에 적는다. `visuals_coverage`는 이 그림만 시각자료로 센다.
- `decorative: true`는 로고 같은 장식이다. 배너의 로고는 언제나 장식이라 `decorative`와 `visual`을 받지 않는다. HTML에서는 같은 그림을 `.cover-logo` 안에 둔다. 내용 대조에서 빠진다. `visual`과 함께 쓸 수 없다.
- 둘 다 없는 그림은 HTML과 Office에 같은 순서로 같은 파일이 들어갔는지만 확인한다.

## HTML이 지킬 것

- `<img src>`의 상대 경로 파일은 kami-ko가 결과 HTML 안에 넣는다. 파일 이름은 퍼센트 인코딩하지 않고 그대로 적는다. Pretendard Regular와 Bold의 `@font-face`도 `</head>` 앞에 넣으므로 `</head>`를 생략할 수 없다. 결과 HTML은 파일 하나로 열린다.
- 그 밖의 외부 참조는 오류다. `http(s)` 주소, 절대 경로, `srcset`, `<link>` 스타일시트, `<script src>`, CSS의 `@import`와 `data:`가 아닌 `url()`이 해당한다. CSS의 `data:` 그림이 base64가 아니면 그 안의 `url()`도 본다. `<a href>`와 파일 안의 `#id`는 쓸 수 있다.
- 문서의 `<main>` 안에는 `<pre>`를 둘 수 없다. 조판하기 전에 거절한다. `<p>`에 적고 줄은 `<br>`로 나눈다.
- TeX 수식은 처리하지 않는다. 남아 있으면 오류다. 수식은 그림으로 넣는다.
- 쪽 크기·방향·바닥글은 HTML의 `@page`로 정한다. Office 모델과 맞추는 책임은 호출자에게 있다.

[원자료 대조](facts.md)는 HTML의 다음 자리에서 글을 읽는다. 문서는 `facts.json`의 `report`를, 슬라이드는 `slides`를 쓴다.

| 내용 | `document` | `slides` |
|---|---|---|
| 글 | `.cover-title`, `.cover-meta`, `main` 안의 `h1`~`h3`·`p`·`li`·`figcaption` | `section.slide` 안의 `.txt` |
| 표 | `table`의 `th`·`td` | `section.slide` 안의 `table`의 `th`·`td` |
| 그림 | `.cover-logo` 밖의 `img` | `section.slide` 안의 `img` |
| 노트 | | `section.slide` 바로 다음 `details` 안의 첫 `pre`. 없으면 빈 노트다 |

글의 순서와 단위는 Office 모델과 같아야 한다. HTML의 글 하나가 문서 모델의 제목·문단·목록 항목 하나, 슬라이드 모델의 `text` 하나에 대응한다. 글 자리 안에 다른 글 자리나 표가 있으면 바깥 자리에서는 자기 글만 읽는다. 목록을 품은 `li`의 글에 안쪽 항목의 글은 들어가지 않는다. `facts.json`의 표 하나는 HTML 표 하나, Office 표 하나다. `text`에는 문자열만 적는다. 셀에서 줄을 바꿨으면 `facts.json`의 값에도 `\n`을 적는다. HTML 셀의 줄은 `<br>`과 블록 요소의 경계에서 나뉘며 줄마다 비교한다. `facts.json`의 셀은 `blank_cells`에 적은 자리만 비울 수 있다([표의 빈칸](facts.md)). `section.slide`의 수는 슬라이드 모델의 `pages` 수와 같아야 하고 PDF도 같은 쪽수여야 한다.

위 자리에 들지 않는 보이는 글이 HTML에 있으면 대조에 실패한다. 화면과 인쇄 중 한쪽에만 보이는 글, 접은 `details` 안의 글, 표의 `caption`, 인라인 SVG의 글자, CSS의 `content`나 `list-style-type` 문자열로 넣은 글자와 숫자도 해당한다. `display: none`처럼 보이지 않는 글, 노트 `details`의 `summary`, `content`의 기호와 `counter()`는 막지 않는다.

쪽 머리글과 바닥글은 원자료와 대조하지 않는다. HTML에서는 `@page`의 여백 상자(`@top-left` 등)에, Word에서는 모델의 `header`와 `footer`에 적는다. 두 곳의 글이 맞는지는 호출자가 확인한다.

## 결과 기록

`build.json`은 `report`와 같은 꼴이다.

| 키 | 값 |
|---|---|
| `form_spec` | `{"applied": true, "path": SPEC의 절대 경로, "stem": "report"}` |
| `kind`, `source`, `title`, `lang`, `output` | 입력과 출력 위치 |
| `pdf.pages` | PDF 쪽수 |
| `docx` 또는 `pptx` | Office 파일 경로와 만든 요소의 수 |
| `tables`, `visuals`, `source_images` | 편집 가능한 표, `visual` 그림, 그 밖의 장식이 아닌 그림의 수 |
| `deliver` | `checks`, `gaps`, `ready`, `verdict`, 검토 항목 |

`deliver.checks`에는 `placeholders`, `render`, `table_svg_coverage`, `visuals_coverage`, `content coverage`, `source facts`가 있다. `table_svg_coverage`에는 SVG 표가 아니라 `편집 가능한 표 N개`를 적는다. `visuals_coverage`의 기준은 `report`와 같다.

`deliver.ready`가 `true`인 결과 폴더는 `adopt-package DIR SUBJECT`로 정식 이름의 패키지에 복사할 수 있다. 새 `build.json`의 `output`과 Office 파일 경로는 패키지를 가리킨다.

## 오류와 미통과

다음은 종료 코드가 0이 아닌 오류다. SPEC과 입력 파일의 오류는 OUTPUT을 만들기 전에 알리고, 메시지에 잘못된 자리를 적는다. 값의 오류는 `document.sections[0].blocks[2]`처럼 적는다. 모르는 키, 자료형, 정해진 이름이 아닌 값(`align` 등)은 `sections[0]: blocks[2]: `처럼, JSON 문법 오류는 줄과 열로 적는다.

- SPEC을 읽을 수 없음, 모르는 키, 지원하지 않는 `schema_version`·`kind`·`lang`, `kind`와 모델의 불일치
- 빈 구역·슬라이드·표, 열 수가 다른 행, 본문 행이 없는 표, 범위를 벗어난 크기·색·위치
- 없는 원고·HTML·그림, 지원하지 않거나 읽을 수 없는 그림, HTML의 외부 참조나 TeX, 문서의 `<main>` 안에 있는 `<pre>`
- `section.slide` 수와 `pages` 수의 불일치
- OUTPUT에 `report.html`, `report.pdf`, `report.docx`, `report.pptx` 중 하나가 이미 있음
- OUTPUT에 쓸 파일이 입력 파일(SPEC, 원고, HTML, 그림, `facts.json`, `content.json`)과 같은 파일임. 링크로 가리킨 때도 같다
- 렌더 실패, 슬라이드 수와 PDF 쪽수의 불일치

다음은 파일을 만들고 `deliver.ready`를 `false`로 남긴다. 발행하지 않는다.

- `facts.json`이 없거나 HTML·PDF·Office 중 하나라도 원자료와 다름
- HTML에서 대조하는 자리 밖에 보이는 글이 있음
- 채우지 않은 `{{자리표시}}`, `content.json`의 내용 누락
