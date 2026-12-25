# 장문보고서

한국어는 `assets/templates/long-doc-ko.html`, 영어는 `long-doc-en.html`을 사용한다. 표·목차·페이지 처리의 기준은 [디자인](design.md), 내용 구성의 기준은 [작성](writing.md)이다.

입력이 이미 완성 원고이면 제목·목차·논지·근거·표를 유지하며 조판한다. IR·회의 메모·미완성 PPTX이면 호스트 에이전트가 장문 논증에 맞는 본문을 먼저 작성한다. 자동 변환 명령에 IR 제목을 붙인 결과를 집필이 끝난 보고서로 간주하지 않는다.

확정 Markdown에는 제목과 필요한 작성자·날짜, 언어를 frontmatter로 기록할 수 있다. 존재하지 않는 작성자나 승인일을 넣지 않는다. 이미지 경로는 원고 폴더에 대한 상대 경로 또는 실제 로컬 경로로 지정한다. 외부 이미지는 출처를 확인해 로컬로 준비한다.

```yaml
title: 보고서 제목
author: 실제 작성자
date: 2026-09-08
lang: ko
```

`report 원고.md 출력폴더`는 Pandoc으로 구조를 읽고 Mermaid를 그림으로, LaTeX를 MathJax SVG로 바꾼 뒤 최신 Kami 렌더러로 PDF를 생성한다. 최종 HTML의 같은 본문에서 SVG를 PNG로 바꿔 DOCX를 만든다. 이것은 최신 `production.md`의 HTML→DOCX 지침을 실행 경로로 연결한 것이다.

일반 표는 Markdown 표로 쓴다. 첫 행에 항목과 단위를 쓰고 수치 열을 오른쪽 정렬한다. 합계·총계·소계는 첫 열에 표기하고 강조할 값은 **굵게** 쓴다. 셀의 일부만 굵게 써도 된다.

HTML과 PDF의 열 너비는 렌더러가 Pretendard 글자 폭으로 재서 나눈다. `#`·`구분` 같은 짧은 열은 좁히고 긴 서술 열에 지면을 주며, 되도록 낱말이 중간에서 끊기지 않게 한다. **원고에서 열 너비를 맞추려고 하지 않는다.** 구분선(`|---|`)의 길이는 너비에 영향을 주지 않는다. 비율을 직접 정해야 하는 표만 아래 `kami-fixed-columns` 블록으로 감싼다.

글자만 있는 표는 SVG(`kami-grid`)로, 부분 강조·코드·링크·수식·줄바꿈처럼 서식이 섞인 표는 HTML 표로 그린다. 두 방식은 같은 계산으로 열을 나누고 모양도 맞추므로, SVG로 만들려고 원고의 강조나 서식을 빼지 않는다. 수식과 크기를 따로 적지 않은 그림은 그 너비를 열의 최소 너비로 잡는다. 그림 옆에 글이 들어갈 자리가 모자라거나 그림의 크기를 알 수 없으면 다시 나누지 않는다. 셀을 병합한 표와 직접 쓴 HTML 표(`<table>`)는 다시 나누지 않는다. 긴 표는 머리행을 반복하고 7열부터 자동 가로 배치한다. 더 적은 열도 폭이 필요하면 아래 가로 블록을 쓴다. 여백과 compact 조건은 [디자인](design.md)을 따른다.

시간·흐름·구조·분기처럼 관계를 보여 줘야 하는 내용은 [의미 기반 시각화](visuals.md)의 `kami-visual` 55종 다이어그램이나 `kami-ko chart`로 그린다. 값을 찾아보거나 항목을 대조하는 내용은 표로 둔다. 히트맵은 값의 강도 비교에만 쓴다. 표가 4개 이상인 장문에서 `visuals`와 `charts`가 모두 0개이면 `deliver.checks`에 `visuals_coverage` 경고가 발생한다. 의도적으로 시각자료를 생략하면 frontmatter에 `no_visuals_reason`을 기록한다.

펜스 코드블록(`pre`, `pre code`)은 번들 D2Coding 비합자 고정폭 글꼴과 VS Code Light+/Dark+ 구문 강조를 HTML·PDF·DOCX(`Source Code` 스타일 보존, 음영·토큰 색상 적용)에 공통 적용한다. 본문·표의 인라인 `` `code` ``는 Pretendard를 유지하며, 문서에 펜스 코드블록이 1개 이상 있을 때만 HTML에 D2Coding 폰트를 조건부 임베딩하고 `--embed-fonts` 시 DOCX에도 D2Coding을 함께 내장한다. 기본 테마는 `light`이며 frontmatter의 `code_theme: dark`로 문서 전체를 전환하거나 개별 펜스 블록에 ```` ```bash {.dark} ````·```` ```python {.light} ```` 속성으로 블록별 테마를 지정한다. 터미널 프레임·줄번호·행 강조·우측 `→` 한글 주석이 필요한 핵심 코드는 [코드·터미널 카드](visuals/type-code-block.md)(`kami-ko code-block`)를 사용한다.

DOCX는 문단·제목·목록·표·그림을 포함하는 협업 파일이다. HTML의 좌표·모든 CSS·페이지 구성이 Word와 동일하지는 않다. 본문·표의 편집성과 내용 대응을 확인한다. 노트·탐색 UI를 본문에 중복시키지 않는다.

최종 세 파일은 `report.html`, `report.pdf`, `report.docx`다. 사용자가 지정한 이름이 있으면 패키지 내 연결을 유지하며 이름을 맞춘다. 중간 파일·실패 기록과 최종 산출물을 구분한다. 이미 최종 파일이 있는 폴더는 새 결과로 덮어쓰지 않는다.

## DOCX 선택 옵션

`report`와 `report-package`에서 쓴다. 생략하면 DOCX가 달라지지 않고, HTML과 PDF는 어느 경우에도 같다.

- `--embed-fonts`: 배포용 Pretendard Regular와 Bold 전체를 난독화한 `odttf`로 넣는다. 받는 PC에 글꼴이 없어도 Word가 같은 글꼴로 그린다.
- `--docx-marks`: `--form-spec`의 `page.footer_*`를 첫 쪽을 포함한 모든 구역의 바닥글에, `cover.subtitle`을 제목 바로 아래에, `cover.meta_extra`를 제목·작성자 아래에 넣는다. 부제 문단은 `Kami Cover Subtitle`, 추가 정보 문단은 `Kami Cover Extra` 스타일이다. 원자료 대조는 두 문단을 본문에서 빼고 HTML 표지의 것과 비교한다. 이 스타일을 본문에 쓰면 대조가 실패한다.
- `--docx-landscape`: 모든 구역을 A4 가로로 만든다. 가로 본문 높이(168mm)를 넘는 그림은 캡션이 같은 쪽에 놓이도록 비율을 지켜 높이 140mm로 줄인다. PDF를 가로로 만들려면 form-spec의 추가 CSS에서 `@page` 크기를 정한다.

## 목차 앞 쪽

명령어 치트시트처럼 목차보다 먼저 보여 줄 내용은 `kami-before-toc` 블록에 쓴다. HTML과 PDF에서는 표지와 목차 사이의 쪽이 되고, 목차가 없는 DOCX에서는 제목 다음, 본문 앞의 쪽이 된다. 목차의 쪽 번호는 이 쪽을 센 실제 번호다.

- 문서에 하나만, 본문 최상위에 둔다. 원고에서의 자리는 상관없다. 둘 이상이거나 목록·인용·다른 블록 안에 있거나 비어 있으면 오류다.
- 가로 블록, `landscape:true` 시각자료, 7열 이상의 표는 넣을 수 없다.
- 이 블록 안의 제목은 목차에 나오지 않는다.
- 내용이 한 쪽을 넘으면 줄이지 않고 다음 쪽으로 이어진다. PDF와 Word에서 한 쪽인지 확인하고 내용을 줄인다.
- facts.json의 `text`에는 표지 다음, 본문 앞의 순서로 적는다.

## 터미널 창

명령을 모아 보여 줄 때 `kami-terminal` 블록으로 코드 블록을 감싸면 어두운 터미널 창으로 그린다. 목차 앞 블록 안에 둘 때는 바깥 블록보다 콜론을 하나 더 쓴다.

````markdown
::: {.kami-before-toc}

**명령어 치트시트**

:::: {.kami-terminal title="설치와 점검"}
```bash
# [1] 설치
cd /workspace && bash install.sh
```
::::

:::
````

- 코드 블록만 넣는다. 여러 개를 넣으면 한 창에 이어서 보인다. 설명 문단, `kami-visual`, `mermaid`, 의사코드를 넣으면 오류다. 목록·인용·표 안에는 둘 수 없다.
- 명령에 프롬프트 같은 글자를 더하지 않는다. `#`으로 시작하는 줄은 주석 색으로 구분한다.
- `title`은 제목 줄에 보이는 글이다. facts.json에는 코드 앞의 문단으로 적는다. 생략하면 제목 줄에 단추만 있다.
- 창의 색은 CSS 변수 `--kami-terminal-bg`(바탕), `--kami-terminal-bar`(제목 줄), `--kami-terminal-text`, `--kami-terminal-comment`로 바꾼다. 바탕을 바꾸면 글자와의 대비를 확인한다. DOCX의 색은 기본색으로 고정된다.
- DOCX에서는 표 스타일 `Kami Terminal`(ID `KamiTerminal`)을 준 배치용 표이고 글자를 고칠 수 있다. 편집 가능한 표의 수와 표 대조에는 넣지 않고 글은 본문 문단으로 대조한다. 본문의 표에 이 스타일을 쓰지 않는다.

## Word에서도 열 너비를 지키는 표

Word는 글 길이에 맞춰 열을 다시 나눈다. 손으로 채울 빈 열은 머리글 너비까지 줄어 인쇄해서 쓸 수 없다. 이런 표는 `kami-fixed-columns` 블록으로 감싼다.

```markdown
::: {.kami-fixed-columns}

| # | 확인할 항목 | 확인 방법 | 결과 |
|:---|:--------------------|:-----------------------------|:--------------------|
| 1 | 전원 | 표시등을 본다 | |

:::
```

- 구분선의 길이가 열 너비의 비율이다. 표에 폭이 72칸(한글은 2칸)을 넘는 줄이 하나도 없으면 Pandoc이 비율을 버리므로 오류로 알린다. 구분선을 늘린다.
- 표만 넣는다. 목록·인용·표 안에는 둘 수 없다. 가로 쪽에 둘 때는 `kami-landscape` 블록 안에 이 블록을 넣는다.
- 이 블록 안에서만 구분선 길이가 HTML, PDF, DOCX의 열 너비가 된다. 모든 구분선의 길이가 같으면 DOCX는 같은 너비로 고정하지만 HTML과 PDF는 글 길이에 맞출 수 있다.
- 비율이 너무 작은 열은 글이 여러 줄로 나뉜다. Word에서 확인하고 비율을 조절한다.

## 콘텐츠에 따른 용지 방향

넓은 관계도·표·그림은 먼저 실제 표시 크기를 판단한다. 세로에서 글씨를 과도하게 줄여야 하면 관련 콘텐츠를 가로 페이지로 배치하거나 의미별로 분할한다. 가로는 같은 A4의 210×297mm → 297×210mm 전환이며 슬라이드 16:9가 아니다. 가로 콘텐츠 뒤에는 세로 본문으로 복귀한다.

[시각자료 계약](visuals.md)의 `landscape:true`는 그림과 캡션을 함께 가로 페이지에 놓고 HTML/PDF·DOCX section에 반영한다. PDF 페이지 치수와 DOCX section을 검사하고 두 파일의 실제 렌더에서 캡션·앞뒤 본문·페이지 경계를 확인한다. 이미지를 90도 회전하거나 전체 문서를 가로화한 결과는 이 요구를 충족하지 않는다.

넓은 표·이미지·관련 설명을 함께 배치하려면 확정 Markdown의 `::: {.kami-landscape}`와 닫는 `:::`로 묶는다. 블록은 중첩하지 않는다. 블록 내부의 시각자료 계약은 `landscape:false`로 두어 경계를 이중으로 만들지 않는다. 이것도 사용자가 작성해야 하는 원시 문서 문법이 아니라 에이전트의 조판 입력이다.

## 논문형 의사코드

장문 원고의 최상위 블록에 다음처럼 쓴다. 첫 행에는 Algorithm, 정수 번호, 제목을 차례로 둔다. Require와 Ensure는 들여쓰지 않고 본문 중간에도 쓸 수 있다. 본문 줄번호는 블록마다 1부터 시작한다. 한 블록 안에서 같은 수의 공백으로 한 단계씩 들여쓴다.

```pseudocode
Algorithm 7 양수 합
Require: 입력 $x$
Ensure: 합 $s$
$s=0$
for 각 항 $a$
  if $a>0$
    $s=s+a$
  end if
end for
return $s$
```

for, while, if, procedure, function은 end 또는 end와 시작 키워드로 닫는다. else와 else if는 if와 같은 깊이에 둔다. 행 안에서 인라인 식을 달러 기호 한 쌍으로 감싼다. 빈 줄은 건너뛴다. 제목과 전제는 다음 행과 함께 두고 긴 알고리즘은 행 사이에서 쪽을 나눈다. Word에서는 번호와 본문을 탭으로 구분한 문단을 편집할 수 있다.

LaTeX는 아래처럼 독립 환경으로 쓰거나 algorithmic 또는 algpseudocode 펜스에 넣는다. 명령은 한 줄에 하나씩 쓰며 들여쓰기는 명령으로 계산한다.

```algpseudocode
\begin{algorithm}
\caption{검산}
\begin{algorithmic}[1]
\Require $s$
\If{$s>0$}
\State \Return $\frac{s}{2}$
\EndIf
\end{algorithmic}
\end{algorithm}
```

Require, Ensure, State, Return, For, While, If, ElsIf, Else, Procedure, Function과 대응하는 End 명령을 지원한다. 대문자 명령도 허용한다. Procedure와 Function에는 이름과 인자를 각각 중괄호로 감싸고 조건식은 달러 기호까지 중괄호 안에 둔다. caption에 Algorithm 7처럼 번호와 제목을 함께 주면 그 번호를 유지한다. 생략한 번호에는 문서의 의사코드 등장 순서를 쓴다. 지원하지 않는 명령, 닫히지 않은 식, 잘못된 블록 짝은 빌드 오류다. [원자료 작성법](facts.md#의사코드-원자료)을 함께 따른다.
