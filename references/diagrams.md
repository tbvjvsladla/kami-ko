# 수식과 보완 차트

## Mermaid

새 문서에서는 [의미 기반 시각화](visuals.md)로 Mermaid를 읽고 적합한 유형의 SVG로 재구성한다. flowchart·state·sequence·class·ER의 관계·조건·소유 의미를 보존한다. 기존 `beautiful-mermaid`와 normalizer는 원문 문법 진단·기존 결과 비교를 위한 호환 도구다.

```bash
./target/release/kami-ko mermaid 흐름도.mmd 출력.svg
```

미지원 pie·xychart를 다른 엔진에 몰래 보내지 않는다. 원문과 오류를 남기고 데이터 차트는 아래 차트 생성기로 작성한다. raw Mermaid 코드가 보이는 결과는 변환 완료가 아니다.

긴 그래프는 실제 발표 크기에서 읽어 본다. 지나치게 작으면 의미별로 나누거나 요약도를 만들고 차이는 캡션·노트에 밝힌다. 원본 전체도는 보존한다. PDF에서 화살표 방향·조건·라벨·겹침을 직접 확인한다.

## LaTeX

MathJax 4.1.3을 사용한다. Pandoc AST로 `$...$`, `$$...$$`, `\(...\)`, `\[...\]`, equation·align 계열을 HTML 수식에 연결한다. 코드 fence·코드 span은 변환하지 않는다.

Node의 추가 글리프 로더와 `convertPromise()`를 함께 사용한다. `\mathcal{L}`뿐 아니라 `\mathbb{R}`·행렬·한국어 설명으로 검사한다. 잘못된 명령·구분자·렌더 오류는 실패이며 raw TeX로 대체하지 않는다.

장문에서는 `식 \eqref{eq:ratio}`처럼 앞이나 뒤에서 참조한다. 독립식 `$$\frac{a}{b}\tag{A.2}\label{eq:ratio}$$`의 키는 `eq:ratio`이고 표시 번호는 `(A.2)`다. 참조할 번호는 문자·숫자와 점, 밑줄, 콜론, 더하기·빼기 기호로 명시한다. 중복 키, 같은 행에 두 번 선언한 번호, 정의되지 않았거나 번호가 없는 참조는 실패한다. 코드에서는 참조를 치환하지 않는다.

장문 HTML/PDF는 본문 크기에 맞춘 SVG를 사용한다. DOCX는 Pandoc으로 변환한 편집용 OMML을 사용한다. 변환 경고가 있거나 수식 구조를 얻지 못한 경우, 여러 행의 번호 등 원번호 보존을 보장하기 어려운 경우에는 해당 식을 PNG로 넣는다. `build.json`의 `docx.math`에서 문서 순번과 형식, 대체 사유를 확인한다. MathJax 렌더나 변환기 실행 자체가 실패하면 중단한다.

긴 식은 먼저 aligned 등으로 줄을 나눈다. 의미를 바꾸는 대수 변형·수치 생략은 조판을 위한 자동 조정이 아니다. SVG 텍스트로 남는 한·영 설명은 Pretendard, 수학 기호는 MathJax 벡터 글리프다. MathJax가 경로로 만든 라틴 문자는 font-family 지정으로 바뀌지 않으므로 수식 안의 모든 영문이 Pretendard라고 설명하지 않는다.

슬라이드 수식은 같은 경로로 만든 PNG를 `figure`에 넣는다. `report`가 만든 `assets/math-NNN.png` 또는 완전한 SVG에서 변환한 자산을 사용한다. 부분 SVG 복사는 중첩 수식을 자를 수 있다.

## 데이터 차트

막대·선·폭포·캔들 차트는 막대 높이·점·좌표를 손으로 SVG에 적지 않는다. 손으로 놓은 좌표는 막대와 값 라벨이 서로 어긋나는 원인이 된다. 수치를 JSON 스펙으로 쓰고 생성기로 SVG를 만든다. 수치를 바꿀 때도 스펙을 고치고 다시 생성한다.

```bash
./target/release/kami-ko chart 매출.json figures/매출.svg
```

`chart`는 SVG를 쓰고 `{kind, chart, width, height, svg}` JSON을 출력한다. 스펙 하나가 차트 하나다.

```json
{"type": "bar", "title": "연도별 매출과 매출총이익",
 "categories": ["2022", "2023", "2024"],
 "series": [{"name": "매출", "values": [44, 60, 72]},
            {"name": "매출총이익", "values": [18, 27, 35]}],
 "unit": "억 원", "source": "회사 공시, 2024 회계연도"}
```

| `type` | 데이터 필드 | 한도·규칙 |
|---|---|---|
| `bar` | `categories`, `series[].name`, `series[].values` | 범주 8개, 계열 3개. 축은 0을 포함한다. |
| `line` | `bar`와 같다 | 범주 12개, 계열 3개. 끝값 라벨을 붙인다. 모든 값이 0 이상일 때 `"zero": false`로 0 강제를 끈다. |
| `hbar` | `items[].label`, `items[].value`; `focus`는 강조할 항목 번호(기본 0, 없으면 `null`) | 항목 12개, 값 0 이상. 긴 한국어 범주명에 적합하다. |
| `waterfall` | `items[].label`, `items[].value`; 총계는 `"total": true` | 항목 8개. 첫 항목은 값이 있는 시작 총계일 수 있다. 값이 있는 총계는 누적합과 같아야 하고, 값이 없는 총계는 누적합을 표시한다. |
| `candlestick` | `points[].label`, `open`, `high`, `low`, `close` | 점 30개 |

`title`은 비어 있지 않은 문자열로 반드시 쓴다. SVG `<title>`이 되며 차트 안에 그리지 않는다. 화면의 제목 역할은 캡션이 맡는다. `desc`를 생략하면 데이터 요약을 생성한다. 모든 유형에서 `unit`(축 설명), `prefix`·`suffix`(값 라벨), `decimals`(0~4, 생략하면 데이터에서 추정하며 최대 2), `source`(각주 줄), `lang`(`ko`·`en`, 생략하면 라벨에 한글이 있을 때 `ko`), `size`(`full`·`compact`)를 선택해 쓸 수 있다.

생성기는 정직하게 그릴 수 없는 데이터를 거부한다. 누적합과 다른 waterfall 총계, 음수 hbar 값, 한도를 넘는 항목이 그 예다. 데이터를 고치거나 요청하고, 오류를 피하려고 스펙을 느슨하게 만들지 않는다.

### 크기와 기하

기하는 Kami `chart.py`의 값을 16/11배 한 것이다. 글자는 좌표 단위 16 이상이고 실제 지면 크기는 Kami와 같다. 전체 폭은 bar·line·hbar 989, waterfall 1047, candlestick 1105 단위다. 장문 단 너비에 맞춰 넣고 `height`·`max-height`를 주지 않는다. 높이를 제한하면 라벨도 함께 작아진다. 반 폭 슬라이드나 두 차트를 나란히 놓을 때는 SVG를 축소하지 않고 스펙에 `"size": "compact"`를 쓴다. compact는 전체 폭의 0.65배다.

축은 1·2·2.5·5 단계로 반올림하고 눈금 라벨은 그 단계의 정밀도를 쓴다. 예: 0, 5, 10이며 0.0, 5.0, 10.0이 아니다. 계열 색은 kami-ko 팔레트를 따르고 증가·상승은 ink-blue, 감소·하락은 stone 계열이다. SVG는 kami-ko SVG 계약(`title`·`desc` id, `role="img"`, `aria-labelledby`, `font-family="Pretendard, sans-serif"`)을 따르며 루트에 `data-kami-chart`와 `data-kami-spec`을 가진다.

### 문서 연결과 drift 검사

생성한 SVG는 [공통 전달 계약](visuals.md)으로 연결한다. 계약의 `kind`는 `bar`(`bar`·`hbar` 스펙), `line`, `waterfall`, `candlestick` 중 생성한 차트와 같은 값이다. `kami-ko visual 계약.json 출력.svg`는 루트에 `data-kami-chart`가 있는 SVG를 내장 스펙에서 다시 생성해 비교한다. 라벨 수정, 막대 이동, 표식 추가·삭제 같은 차이가 있거나 `kind`가 맞지 않으면 실패한다. 이때 SVG를 손으로 고치지 않고 스펙을 고쳐 다시 생성한다. `report`는 보고서 HTML에 들어간 차트도 같은 방식으로 검사하며 결과는 `deliver`의 데이터 차트 항목에 남는다.

candlestick은 55종 목록에 없는 추가 유형이며 위 생성기로만 작성한다. 지표 구간을 candle 모양으로 표시할 때는 OHLC 시세인 것처럼 설명하지 않는다. 터미널 프레임·줄번호·행 강조·우측 `→` 한글 주석 코드카드는 `kami-ko code-block` 생성기와 [코드·터미널 카드](visuals/type-code-block.md) 지침을 따른다.

## 수동 차트

radar·scatter·polar·treemap·sankey·quadrant 등 생성기가 없는 차트는 [55종 지침](visuals/index.md)에서 선택해 SVG를 직접 작성한다. `assets/diagrams`의 과거 예제는 비교 자료이며 새 문서의 기본 경로가 아니다. 실제 수치로 축·좌표·범례를 계산하고 근거 표를 보존한다. 수치 축은 1·2·2.5·5 단계의 보기 좋은 눈금 4~8개를 쓰고 눈금 라벨은 단계의 정밀도를 따른다.

| 종류 | 용도 | 검증 |
|---|---|---|
| radar | 같은 척도의 지표 프로필 | 축 순서·범위 통일, 1계열/다계열, 범례·수치·닫힌 다각형 |
| donut·treemap | 부분·전체 비중 | 합계 100, 면적·각도 계산, 라벨 대응 |
| scatter·polar·sankey·quadrant | 분포·방사형 수량·흐름·분류 | 축 척도·면적·유량 보존 |

단위가 다른 지표를 정규화 근거 없이 radar에 놓지 않는다.

SVG에는 외부 font import 없이 `font-family="Pretendard, sans-serif"`를 사용한다. librsvg에는 프로젝트 fontconfig를 지정한다. 장문에는 SVG Markdown 이미지, 슬라이드에는 같은 SVG의 PNG를 `figure`로 넣는다. 수치를 Office에서 편집하려면 `table`도 제공한다.

## 구성도 기하 표식

architecture 등 상자와 연결선으로 된 SVG는 `data-node`·`data-edge`·`data-label-for` 표식을 달아 `kami-ko visual`의 기하 검사를 받을 수 있다. 문법과 규칙은 [의미 기반 시각화](visuals.md)의 구성도 기하 표식을 따른다.
