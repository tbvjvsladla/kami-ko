# 최종 파일의 원자료 대조

편성 전에 호스트가 독립 원문을 읽고 장문 원고 옆 또는 덱 폴더에 [facts.json](../examples/facts/facts.json)을 만든다. 사용자가 따로 작성할 필요는 없다. 예제처럼 구조화한 원자료 자체를 입력으로 쓰거나 origin에 원본 경로와 판본, 원문 쪽·줄·셀 위치를 적는다. 표와 식의 배열 위치는 0부터 센다. 편성본이나 결과 파일에서 원자료를 복원하지 않는다. 기존 content.json을 유지하고 덱의 편성 계약은 assets/composed-content.json에 둔다.

- tables에는 지표·기간·집단·행 키·분모·단위를 구분할 수 있는 머리행과 모든 데이터 행을 문자열로 넣는다. 표시 순서를 지키고 페이지 분할로 반복되는 머리는 한 번 적는다. 셀은 비워 두지 않는다. 인쇄한 뒤 손으로 채울 빈칸이면 최상위 `blank_cells`에 표마다 [행, 열]을 적는다(예: `"blank_cells": {"t1": [[1, 2], [2, 2]]}`). 행은 머리행을 0으로 세며 머리행은 비울 수 없다. 적지 않은 빈 셀, 적었는데 글이 있는 셀은 대조에서 막힌다. compose 문서의 표에서 열 전부를 덮는 띠는 값이 하나인 행으로 적는다([띠 행](compose.md#표)). report와 slides의 표는 모든 행의 열 수가 같아야 한다.
- calculations의 percent는 raw에 100을 곱한다. round는 원표시 숫자와 unit을 쓴다. difference_pp는 table의 두 분자와 분모를 순서대로 cells에 [행, 열]로 적는다. 앞 비율에서 뒤 비율을 빼고 100을 곱한다. places와 half-up을 명시하고 표시문에서 {이름}으로 참조한다.
- report는 문서 하나, slides는 표 분할 전 원고 장마다 객체 하나다. text에는 장문 표지 제목과 메타, 소제목(여섯째 단계까지)·문단·목록 항목·캡션을 순서대로 적는다. 안쪽 목록이 있는 항목은 바깥 글과 안쪽 항목을 따로 적는다. 덱은 표지 제목과 부제, 이후에는 덱 라벨·제목·리드·결론·캡션 순으로 빈 요소를 빼고 적는다. folio가 참이면 장 번호를 붙인다. notes는 원고 상세를 포함한 전체 노트다. tables와 visuals에는 각 키를 순서대로 넣는다. visuals 원본에는 chart 스펙 또는 검토한 svg 원문을 둔다. 본문 끝의 비필수 자료 공백만 optional_gaps에 별도로 선언한다.
- 렌더 후 deliver.ready와 checks, gaps를 함께 확인한다. 원자료가 없거나 지원하지 않는 구조나 추출 실패가 있으면 미검증으로 발행을 막는다. 정상 근거는 assets/이름.facts.json에 남는다. pdf는 쪽마다 단어의 좌상단·우하단 좌표와 표시 문자열이다. Chromium과 패키지 런타임이 필요하다.
- 특정 파일이 달라지면 기존 검증을 폐기하고 새 판본을 검증한다. kami-ko check-facts slides 원자료경로 덱.html 또는 kami-ko check-facts report 원자료경로 report.html로 같은 이름의 세 파일을 다시 대조한다. 이 명령의 scope는 facts다. 생성 시의 다른 차단 검사와 시각 검수를 별도로 확인한다.
- 추출 실패에 한해 검토자는 최종 파일과 판본의 보존본, 쪽·장·셀 또는 본문 위치, 원문 위치, 기대와 관측, 계산식, 해당 이미지, 이름과 시각을 함께 남겨 수동 일치를 판정한다. Git에 있으면 해당 ref와 대조하고 생성 파일이면 보존본과 직접 비교한다. 바뀐 파일이나 실제 불일치에는 적용하지 않는다. 자동 판정은 수동 기록으로 바뀌지 않는다.

## 공통 합성 예제

패키지 루트에서 Bash로 실행한다. 장문 입력에는 원고와 내용 계약을 함께 둔다. 슬라이드에는 장문용 content.json을 복사하지 않는다. 두 모드가 공유하는 합성 원자료는 facts.json이다.

```bash
(
set -eu
work="$HOME/Generation_docs/봄실험"
mkdir -p "$HOME/Generation_docs"
mkdir "$work" "$work/input" "$work/deck"
cli="$PWD/target/release/kami-ko"
for dir in "$work/input" "$work/deck"; do
  cp examples/facts/{facts.json,spec.json,bar.json,heatmap.json,heatmap.svg} "$dir/"
  "$cli" chart "$dir/spec.json" "$dir/bar.svg"
done
cp examples/facts/{input.md,content.json} "$work/input/"
cp examples/facts/{source.md,deck.json} "$work/deck/"
cp examples/facts/slides-content.json "$work/deck/content.json"
"$cli" report "$work/input/input.md" "$work/report"
"$cli" check-content "$work/input/content.json" "$work/report/report.html"
"$cli" extract-slides "$work/deck/source.md" "$work/deck/source-slides.json"
"$cli" slides "$work/deck"
"$cli" check-content "$work/deck/content.json" "$work/deck/slides.html"
"$cli" inspect "$work/report"
"$cli" inspect "$work/deck"
"$cli" browser-check "$work/report" "$work/deck"
)
```

장문은 report/report.{html,pdf,docx}, 발표자료는 deck/slides.{html,pdf,pptx}로 생성된다. 두 명령 결과의 deliver.ready와 원자료 검사 결과를 각각 확인하고 [검수 절차](production.md)를 따른다.

## 장문 수식과 펜스 코드

장문에 수식이나 펜스 코드가 있으면 report[0].text에 해당 문단을 원래 위치에 넣는다. 일반 문단은 문자열이다. 수식이 있는 문단은 본문 조각과 수식 객체를 순서대로 담은 배열이다. tex에는 구분자를 뺀 Pandoc 원문을 줄바꿈까지 넣고 display로 독립식을 표시한다. code에는 펜스를 뺀 본문을 들여쓰기와 줄바꿈까지 넣는다. 이 형식에서 일반 그림은 visual 객체로 위치를 적고 기존 visuals 배열과 캡션도 유지한다. 수식과 코드는 계산 자리표시자를 치환하지 않는다.

```json
["연구", "실험", ["수식 ", {"tex":"x=12","display":false}, "를 확인했다."],
 [{"tex":"c=d \\tag{7}","display":true}], {"code":"if x:\n    return x + 23"},
 {"visual":"heat"}, "heatmap · 서비스별 월간 장애 건수"]
```

재검사할 때 세 파일과 같은 폴더의 document.json과 assets도 보존한다. 원고의 수식·코드와 대조한 뒤 원자료의 TeX로 MathJax 그림을 다시 만든다. HTML의 문단과 SVG, DOCX 문단과 OMML 구조·기호·번호, 대체 그림의 내용·크기·기준선, PDF의 본문과 수식 영역을 검사한다. 미해결 수식 참조는 렌더 오류다. 문장에 쓴 `\eqref{eq:ratio}`는 facts의 일반 문자열에 표시값 `(A.2)`로 적는다. 수식 객체 안에서는 `\eqref`, `\tag`, `\label`을 포함한 원문을 유지한다.

## 의사코드 원자료

report[0].text에서 의사코드 한 블록을 다음 객체 하나로 적는다. algorithm은 펜스 언어(pseudocode, algorithmic, algpseudocode) 또는 독립 환경의 Pandoc 형식(tex 또는 latex)이다. source에는 펜스 안의 원문 또는 환경 전체를 들여쓰기까지 보존한다. rows에는 독립 원자료를 보고 표시할 각 행의 깊이와 문구를 순서대로 적는다. 깊이는 0부터 센다. 제목·Require·Ensure에는 줄번호를 붙이지 않는다. 행 안의 달러 기호와 TeX는 그대로 둔다.

```json
{"algorithm":"pseudocode","source":"Algorithm 7 합\nfor 각 항\n  더한다\nend for\nreturn $s$",
 "rows":[[0,"Algorithm 7 합"],[0,"1. for 각 항"],[1,"2. 더한다"],[0,"3. end for"],[0,"4. return $s$"]]}
```

LaTeX의 For와 While에는 do, If에는 then이 붙는다. State 자체는 표시하지 않는다. 예를 들어 첫 알고리즘의 독립 환경에서 첫 명령이 `\State \Return $x$`라면 제목과 반환 행은 `[[0,"Algorithm 1"],[0,"1. return $x$"]]`다. 일반 코드와 별도 수식은 기존 형식을 유지한다.
