# 구성 변경 비교 · architecture-delta

같은 격자의 전·후 구성과 변경 목록을 대조해 바뀐 것만 드러낸다.

## 구성

변경 전·변경 목록·변경 후 세 패널이다. 두 스냅숏은 같은 격자·같은 좌표계를 쓰고 패널 원점만 `translate`로 옮긴다. 상태는 배지(+·−·Δ·↔)·점선·글자로 이중 표기하고 강조는 편집 초점 한 곳이다.

- 구성요소는 같은 ID로 두 스냅숏에 그리고 격자에 맞춘다. 이동은 이동(↔)으로만 표시하고 나머지 배치를 다시 섞지 않는다.
- 삭제는 점선 테두리와 −, 추가는 +, 서명 변경은 Δ, 끝점이 바뀐 관계는 점선 화살표와 재배선 항목으로 표시한다.
- 변경 목록 항목은 고정 변경어(추가·삭제·변경·이동·재배선)로 시작하고 대상을 적는다. 상태에서 유도한 변경과 목록이 정확히 같아야 한다.
- 구성요소·관계·목록이 각 8~10개를 넘으면 영역별로 나눈다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `g data-snapshot="before|after" data-grid transform="translate(x y)"` | 스냅숏(같은 격자) |
| `g data-kind="component" data-object-id data-status data-signature` | 구성요소. 직속 `rect data-role="bounds"` |
| `path data-kind="relationship" data-object-id data-from data-to data-status` | 관계(절대 M + L/H/V/Q/C) |
| `text data-change data-target` | 변경 목록 항목 |

## 의미와 수치 검수

추가·삭제·변경·이동·재배선이 상태 선언, 서명·위치·끝점 비교, 변경 목록에서 모두 같은지 확인한다.

유형 계약은 before·after 스냅숏과 같은 `data-grid`, `transform`은 스냅숏의 `translate`만, 구성요소 경계의 격자 정렬, 한쪽에만 있는 ID의 removed/added, 양쪽에 있는 ID의 상태가 서명 차이(changed)·위치 차이(moved)·크기 차이(changed)·끝점 차이(rewired) 비교와 같은지, 관계 끝점이 같은 스냅숏 구성요소이며 선이 경계에서 시작·끝나는지, 스냅숏 안 선이 관계 선언을 가지는지, 변경 목록이 유도 집합과 같고 변경어로 시작하는지, 편집 초점 1개 이하를 본다.

배지·점선이 인쇄에서도 구별되는지, 변경 목록 문구가 원고의 변경 사유와 맞는지 확인한다.

## 경계 사례

한 시점의 구성은 architecture를 쓴다. 이주 순서·중단 시간·인과는 주장하지 않는다. 한 구성요소의 "changed moved" 복합 변경 하나(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-architecture-delta.md`의 의미·구성 지침과 `scripts/verify-architecture-delta.py`의 판정을 한국어·Kami 스타일로 재작성. 변경어는 상류의 대문자 영어 대신 한국어 고정 사전으로 옮겼다. 이식하지 않은 것: 상류의 coral·상태별 다색, 336×480·4px 격자 수치, 구성 8·관계 10·목록 8 강제 수(분할 안내로 대체), 가로 스크롤 HTML 래퍼, dark, CSS 가드. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/architecture-delta.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
