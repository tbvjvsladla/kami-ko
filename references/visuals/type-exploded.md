# 분해 축측도 · exploded

한 물체의 부품 층과 조립 관계를 수직으로 분리한 축측도로 보여 준다.

## 구성

2:1 dimetric 투영(화면 x = 원점 x + x − y, 화면 y = 원점 y + (x + y)/2 − z)으로 부품 2~5개를 수직축으로만 분리한다. 같은 층 부품은 함께 분리하고 층 간격은 같다. 오른쪽 한 열에 부품 이름과 부제를 두고 수평 지시선으로 잇는다.

- 부품은 발자국(x y 폭 깊이)·바닥 z·두께로 선언하고 외곽선은 그 상자의 투영 여섯 꼭짓점으로 그린다. 윗면은 보조 표면, 왼면은 밝게(`#e8e6dc`), 오른면은 어둡게(`#d8d6cd`) 칠하고 외곽선을 굵게 긋는다.
- 맨 아래 층 z = 0, 층 간격 = `data-gap`이며 가장 두꺼운 부품의 3배 이상인 4의 배수다. 아래 층부터 칠한다.
- 지시선은 부품 오른쪽 끝 모서리에서 수평으로 나가 다른 부품을 지나지 않는다. 라벨은 한 열, 세로 간격 36 이상이다.
- 포컬 부품은 하나 이하다. Kami판은 상자 부품만 다루며 원통은 실물 검수로 넘긴다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `g data-exploded data-origin="x y" data-gap` | 투영 원점과 층 간격 |
| `g data-part data-name data-rect data-z data-t data-level` | 부품. 직속 `path data-role="silhouette"` |
| `g data-role="label" data-for` | 라벨. `line data-role="leader"`·`text data-role="name"` |
| `line data-role="trace"` | 분리 추적선(수직) |

## 의미와 수치 검수

부품 이름·층 순서·같은 층 묶음, 라벨 대상을 확인한다.

유형 계약은 외곽선 꼭짓점이 선언 상자의 투영과 같은지(±1), 같은 층의 같은 z·맨 아래 z = 0·층 간격 일정·하한 공식, 지시선이 수평이고 부품 오른쪽 끝에서 시작해 다른 부품 외곽을 지나지 않는지, 라벨 한 열·간격 36 이상·이름 = `data-name`·부품마다 라벨 하나, 추적선 수직, 포컬 1개 이하, `transform` 없음을 본다.

부품이 서로 가려 형태를 읽기 어렵지 않은지 최종 지면에서 확인한다.

## 경계 사례

추상 계층은 layers, 공간 배치는 axonometric-plan을 쓴다. 화살표로 조립 동작을 그리지 않는다. 한 층에 부품 둘(같은 z, 경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-exploded.md`의 의미·구성 지침과 `scripts/verify-exploded.py`의 판정을 한국어·Kami 스타일로 재작성. 이식하지 않은 것: 상류의 coral, 면 음영 수치표의 상류 색(Kami 잉크·종이로 재계산), Geist 10~16px, 240px 라벨 열 수치, 조립→분해 motion, dark, 생성 스크립트, 원통 원호 실루엣. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/exploded.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
