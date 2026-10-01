# 수식과 보완 차트

## Mermaid

새 문서에서는 [의미 기반 시각화](visuals.md)로 Mermaid를 읽고 적합한 유형의 SVG로 재구성한다. flowchart·state·sequence·class·ER의 관계·조건·소유 의미를 보존한다. 기존 `beautiful-mermaid`와 normalizer는 원문 문법 진단·기존 결과 비교를 위한 호환 도구다.

```bash
./target/release/kami-ko mermaid 흐름도.mmd 출력.svg
```

미지원 pie·xychart를 다른 엔진에 몰래 보내지 않는다. 원문과 오류를 남기고 데이터 차트는 아래 SVG 경로로 작성한다. raw Mermaid 코드가 보이는 결과는 변환 완료가 아니다.

긴 그래프는 실제 발표 크기에서 읽어 본다. 지나치게 작으면 의미별로 나누거나 요약도를 만들고 차이는 캡션·노트에 밝힌다. 원본 전체도는 보존한다. PDF에서 화살표 방향·조건·라벨·겹침을 직접 확인한다.

## LaTeX

MathJax 4.1.3을 사용한다. Pandoc AST로 `$...$`, `$$...$$`, `\(...\)`, `\[...\]`, equation·align 계열을 HTML 수식에 연결한다. 코드 fence·코드 span은 변환하지 않는다.

Node의 추가 글리프 로더와 `convertPromise()`를 함께 사용한다. `\mathcal{L}`뿐 아니라 `\mathbb{R}`·행렬·한국어 설명으로 검사한다. 잘못된 명령·구분자·렌더 오류는 실패이며 raw TeX로 대체하지 않는다.

HTML/PDF에는 SVG, DOCX/PPTX에는 PNG를 넣는다. 긴 식은 먼저 aligned 등으로 줄을 나눈다. 의미를 바꾸는 대수 변형·수치 생략은 조판을 위한 자동 조정이 아니다. SVG 텍스트로 남는 한·영 설명은 Pretendard, 수학 기호는 MathJax 벡터 글리프다. MathJax가 경로로 만든 라틴 문자는 font-family 지정으로 바뀌지 않으므로 수식 안의 모든 영문이 Pretendard라고 설명하지 않는다.

슬라이드 수식은 같은 경로로 만든 PNG를 `figure`에 넣는다. `report`가 만든 `assets/math-NNN.png` 또는 완전한 SVG에서 변환한 자산을 사용한다. 부분 SVG 복사는 중첩 수식을 자를 수 있다.

## 차트

중복 차트인 radar·bar·line·waterfall 등은 [40종 지침](visuals/index.md)에서 선택·작성한다. `assets/diagrams`의 과거 예제는 비교 자료이며 새 중복 유형의 기본 경로가 아니다. 40종과 중복되지 않는 candlestick은 기존 예제를 참고해 유지한다. 실제 수치로 축·좌표·범례를 작성하고 근거 표를 보존한다.

| 종류 | 용도 | 검증 |
|---|---|---|
| radar | 같은 척도의 지표 프로필 | 축 순서·범위 통일, 1계열/다계열, 범례·수치·닫힌 다각형 |
| candlestick | 시가·고가·저가·종가 또는 명시한 유사 분포 | OHLC 의미·단위·범위·상승과 하락·시간축 |
| bar/line/donut/waterfall | 범주·추이·비중·누적 기여 | 0점·합계·축 척도·범례 |

단위가 다른 지표를 정규화 근거 없이 radar에 놓지 않는다. 지표 구간을 candle 모양으로 표시할 때는 OHLC 시세인 것처럼 설명하지 않는다.

SVG에는 외부 font import 없이 `font-family="Pretendard, sans-serif"`를 사용한다. librsvg에는 프로젝트 fontconfig를 지정한다. 장문에는 SVG Markdown 이미지, 슬라이드에는 같은 SVG의 PNG를 `figure`로 넣는다. 수치를 Office에서 편집하려면 `table`도 제공한다.
