# 코드·터미널 카드 · code-block

[예제 SVG](../../assets/visuals/code-block.svg)와 [입력](../../assets/visuals/code-block.json)은 Ubuntu bash 터미널 명령과 우측 `→` 한글 주석을 VS Code Dark+ 테마와 번들 D2Coding 고정폭 글꼴로 배치한 예다. 본문 흐름 속 일반 코드 인용은 Markdown 펜스 코드블록을 쓰고, 장문·슬라이드에서 터미널 창 프레임·줄번호·행 강조·우측 한글 설명을 시각 카드로 강조할 때 `code-block`을 쓴다.

## 작성 경로

좌표와 줄바꿈을 손으로 적지 않는다. JSON 스펙을 작성한 뒤 전용 CLI로 결정론적 SVG를 생성하고 [공통 전달 계약](../visuals.md)에서 `kind: "code-block"`으로 참조한다.

```bash
./target/release/kami-ko code-block figures/deploy.spec.json figures/deploy.svg
```

| 필드 | 필수 | 기본값 | 설명 |
|---|---|---|---|
| `code` | 필수 | — | 표시할 코드·명령 원문 문자열(비어 있지 않음). |
| `language` | 선택 | `"text"` | 핵심 5종(`bash`·`powershell`·`python`·`rust`·`typescript` 및 별칭), Pygments 내장 언어(`json`·`yaml`·`toml`·`sql`·`diff` 등), 미등록 언어는 단색 원문 보존. |
| `theme` | 선택 | `"dark"` | `"dark"`(VS Code Dark+, `#1e1e1e`) 또는 `"light"`(VS Code Light+, `#faf9f5`). 모든 토큰·프롬프트·주석은 WCAG AA(`>= 4.5:1`) 대비를 충족하며 기울임을 쓰지 않는다. |
| `mode` | 선택 | `"code"` | `"code"`(소스 코드 카드) 또는 `"terminal"`(상단 창 점 3개와 셸 프롬프트 색상을 포함한 터미널 프레임). |
| `shell` | 선택 | `"ubuntu-bash"` | `mode: "terminal"` 전용. `"ubuntu-bash"` 또는 `"powershell"`. |
| `prompt` | 선택 | 자동 | `mode: "terminal"` 전용. 예: `"ash@ash:~$"`, `"PS C:\\workspace>"`. 생략 시 줄 선두 프롬프트를 인식하거나 기본 프롬프트를 붙인다. |
| `title` | 선택 | 생략 | 카드 상단 타이틀바 문구. 생략하면 언어·셸 배지만 표시한다. |
| `line_numbers` | 선택 | `false` | 1-based 줄번호 거터 표시 여부. |
| `highlight_lines` | 선택 | `[]` | 강조 배경과 왼쪽 막대를 붙일 1-based 행 번호 배열. |
| `annotations` | 선택 | `[]` | `{"line": 2, "text": "한글 설명"}` 배열. 코드 오른쪽에 정렬된 `→ ` 주석 열로 배치한다. |
| `size` | 선택 | `"normal"` | `"normal"`(폭 `960`, 코드 `20px`) 또는 반폭·고밀도 슬라이드용 `"compact"`(폭 `720`, 코드 `18px`). |

## 구성과 drift 검사

- 생성기는 Pillow `ImageFont`로 번들 `D2Coding-Regular.ttf`·`D2Coding-Bold.ttf` 폭을 실측해 긴 코드 줄과 우측 `→` 한글 주석을 viewBox 안에서 자동 줄바꿈하며, 연속 줄의 시각적 들여쓰기를 보존한다.
- 순수 presentation 속성만 사용하고 `<style>`·`style=`·`<foreignObject>`·`<script>`를 쓰지 않는다. 제목·배지는 `Pretendard`, 코드·프롬프트·줄번호·주석은 `D2Coding`을 사용한다.
- 루트 `<svg>`에 `data-kami-code-block="1"`과 정규화 스펙 `data-kami-code-spec="..."`을 기록한다(데이터 차트의 `data-kami-chart`·`data-kami-spec`과 충돌하지 않는다).
- 생성한 SVG를 손으로 편집하지 않는다. `kami-ko visual`, `report`, `slides`는 내장 스펙을 다시 렌더해 속성·공백·텍스트·색상 차이를 drift 오류로 거부한다. 내용을 고치려면 JSON 스펙을 수정해 `kami-ko code-block`으로 재생성한다.

## 경계 사례

- 슬라이드 `visual` 배치에서 인쇄 글자 크기가 `18px` 미만으로 줄어들지 않도록 한 카드에 과도한 행 수를 몰아넣지 않는다(높이가 커지면 논리 단위로 카드를 나누거나 본문 코드블록으로 분리한다).
- `mode: "code"`에서 `shell`이나 `prompt`를 지정하거나, `highlight_lines`·`annotations[].line`이 코드 행 수 범위를 벗어나면 생성기가 거부한다.

kami-ko 1.22.0-ko.1에서 신설한 고유 시각 유형이다(기존 54종은 diagram-design 기반). D2Coding 비합자 TTF의 SIL OFL 1.1 고지는 [LICENSE.D2Coding](../../assets/fonts/LICENSE.D2Coding)과 [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)에 보존한다.
