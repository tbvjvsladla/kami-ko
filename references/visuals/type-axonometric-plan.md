# 축측 평면도 · axonometric-plan

한 층이나 한 부지의 공간 배치와 이름을 위에서 비스듬히 본 평면으로 보여 준다.

## 구성

exploded와 같은 2:1 투영으로 판 위에 벽(책상 높이에서 자름)·가구·건물·나무·랙을 상자로, 방 바닥은 두께 없는 면으로 그린다. 뒤 상자부터 칠하고 방·건물 이름표는 종이 바탕 수평 글자로 방 바닥 또는 지붕 위에 둔다.

- 판과 상자는 발자국·바닥 z·높이로 선언하고 외곽선을 투영 여섯 꼭짓점으로 그린다. 상자는 판 윗면에 놓고 판 밖으로 나가거나 서로 겹치지 않는다.
- 완전히 뒤에 있는 상자(오른쪽 끝 ≤ 다른 상자 왼쪽 끝 또는 아래쪽 끝 ≤ 다른 상자 위쪽 끝)를 먼저 칠한다.
- 이름표는 방·건물마다 하나이며 기준점(`data-at`)의 투영에 중심을 둔다. 이름표끼리 겹치지 않는다. 이름은 짧게 쓴다.
- 포컬은 방이나 건물 하나 이하다. 가구·벽·랙은 강조하지 않는다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `g data-axo-plan data-origin="x y"` | 투영 원점 |
| `g data-plate data-rect data-z data-t` | 판. 직속 `path data-role="silhouette"` |
| `g data-box data-rect data-z data-h data-kind` | 상자(wall·furniture·building·tree·rack). 건물은 `data-name` |
| `g data-room data-name data-rect` | 방(바닥 면) |
| `g data-role="tag" data-for data-name data-at="x y"` | 이름표. 첫 `rect`가 바탕 |

## 의미와 수치 검수

방·건물 이름과 위치, 상자 종류, 포컬 공간을 확인한다.

유형 계약은 판·상자 외곽선이 투영과 같은지, 상자가 판 안·판 윗면에 있고 겹치지 않는지, 칠 순서, 상자 종류, 방이 판 안인지, 이름표가 방·건물마다 하나이고 기준점이 대상 안·중심이 투영점(±1)·글자 = 이름인지, 이름표끼리 겹치지 않는지, 포컬 1개 이하·가구 비강조, `transform` 없음을 본다.

이름표가 가구나 벽을 가려 공간을 오해하게 하지 않는지 확인한다.

## 경계 사례

포함 관계는 nested, 배포 위치는 deployment, 부품 분리는 exploded를 쓴다. 치수가 핵심이면 축척 도면을 쓴다. 건물 둘과 나무가 있는 부지, 포컬 건물(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-axonometric-plan.md`의 의미·구성 지침과 `scripts/verify-axonometric-plan.py`의 판정을 한국어·Kami 스타일로 재작성. 이식하지 않은 것: 상류의 coral, 상류 면 음영 색, Geist, 단계별 공개 motion, dark, 생성 스크립트, 영어 두 단어 이하 강제(짧은 한국어 이름으로 대체), 나무의 +8 높이 예외. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/axonometric-plan.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
