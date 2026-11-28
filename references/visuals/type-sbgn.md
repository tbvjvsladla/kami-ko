# 생화학 공정도 · sbgn

종과 공정의 소비·생성·조절 관계를 SBGN 문법으로 보여 준다.

## 구성

종(둥근 사각형)과 공정(작은 정사각형)의 이분 그래프다. 구획을 먼저 그리고 출처·소멸(∅)을 쓴다. 호는 소비(머리 없음)·생성(채운 머리)·가역(양쪽 머리)·조절(빈 원 머리)로 구별하고 주 흐름은 왼쪽→오른쪽 직교 연결이다.

- 소비·조절은 종→공정, 생성은 공정→종, 가역은 종↔공정이다. 종끼리·공정끼리 직접 잇지 않는다.
- 호 머리 모양으로 종류를 구별해 회색조에서도 읽히게 한다. 범례는 `g data-role="legend"` 안에 둔다.
- 종은 자기 구획 사각형 안에 둔다. 포컬 glyph는 2개 이하다.
- 종 7·공정 6·구획 1·∅ 2·호 16을 넘으면 경로별로 나눈다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `g data-kind="compartment" data-compartment` | 구획 |
| `g data-kind="macromolecule" data-entity-id data-compartment` | 종 |
| `g data-kind="source-sink" data-entity-id` | 출처·소멸(∅) |
| `g data-kind="process" data-process-id` | 공정 |
| `path data-kind="consumption|production|reversible|modulation" data-from data-to` | 호 |

## 의미와 수치 검수

종·공정 ID, 호 종류와 방향, 구획 소속, 범례를 확인한다.

유형 계약은 glyph마다 직속 `rect data-role="bounds"`와 유일 ID, 호 끝점 해석, 호 종류 네 가지, 이분 규칙, 종류별 머리 표지(`marker-start`·`marker-end`), 호가 출발 glyph 변에서 시작해 도착 glyph 변에서 끝나는지, 종이 자기 구획 안인지, 지도 안 모든 선이 선언한 호이거나 glyph·범례 안인지, 포컬 2개 이하, `transform` 없음을 본다.

상류의 호 교차·접촉 표본 검사는 옮기지 않았으므로 호가 서로 교차하거나 glyph를 스치는지 최종 지면에서 확인한다.

## 경계 사례

일반 데이터 흐름은 data-flow, 상태 전이는 state를 쓴다. SBML 파일을 가져오지 않는다. 출처·소멸 ∅와 조절이 있는 공정(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-sbgn.md`의 의미·구성 지침과 `scripts/verify-sbgn.py`의 판정을 한국어·Kami 스타일로 재작성. 이식하지 않은 것: 상류의 coral, 144×64·32×32 고정 치수, glyph 수 상한의 강제, 교차 브리지(hop) 세부, dark, CSS 가드. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/sbgn.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
