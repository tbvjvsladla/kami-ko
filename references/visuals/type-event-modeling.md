# 이벤트 모델링 · event-modeling

명령이 만든 도메인 이벤트와 그 읽기 모델 투영을 단계별로 보여 준다.

## 구성

번호 붙은 단계를 왼쪽→오른쪽에 두고 위에서부터 명령·이벤트·읽기 모델의 고정 3레인에 배치한다. 단계 안에서 명령→이벤트(emits), 이벤트→읽기 모델(projects) 방향 연결을 그린다.

- 단계는 시나리오 순서이며 경과 시간이 아니다. 단계 간격을 시간에 비례시키지 않는다. 분기하면 시나리오를 나누거나 flowchart를 쓴다.
- 단계마다 명령·이벤트·읽기 모델 노드가 하나씩이고 노드 안에 ID를 인쇄한다. 같은 종류는 같은 레인(같은 y)에 둔다. 레인 제목 셋을 모두 쓴다.
- 원고가 연결을 주지 않았으면 선을 긋지 않고 그 자리에 "투영 연결 미확인"처럼 모르는 연결을 글자로 밝힌다.
- 단계는 6개 이하로 개요를 만들고 더 많으면 개요·상세로 나눈다. 강조는 2곳 이하다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `text data-event-lane="command|event|read-model"` | 레인 제목 |
| `g data-event-stage data-stage-order` | 단계(1..n) |
| `g data-event-kind data-event-id` | 노드. 첫 `rect`가 상자 |
| `path data-event-rel="emits|projects" data-from data-to` | 연결 |
| `text data-event-missing="emits|projects"` | 모르는 연결의 표기 |

## 의미와 수치 검수

명령(명령형)·이벤트(과거형)·읽기 모델(투영)의 역할과 ID, 단계 순서, 원고가 준 연결만 그렸는지 확인한다.

유형 계약은 단계 순서 1..n, 단계마다 세 종류 노드 하나씩·ID 유일·노드 안 ID 인쇄, 단계마다 emits·projects가 하나씩이거나 모르는 연결 글자 하나인지, 연결이 같은 단계의 올바른 종류를 잇는지, 화살표가 출발 노드 변에서 도착 노드 변으로 가는지, 단계가 순서대로 오른쪽으로 가는지, 레인 위→아래 순서와 같은 y, 레인 제목, `transform` 없음을 본다.

명령은 명령형, 이벤트는 과거형으로 이름 지었는지와 예시 자료임을 밝혔는지 확인한다.

## 경계 사례

행위자 간 호출 순서는 sequence, 시스템 간 데이터 이동은 data-flow, 날짜 사건은 timeline을 쓴다. 저장소·브로커를 추론하지 않는다. 1단계, 투영 연결을 모르는 경우(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-event-modeling.md`의 의미·구성 지침과 `scripts/verify-event-modeling.py`의 판정을 한국어·Kami 스타일로 재작성. 상류 계약에 없던 "모르는 연결" 표기(`data-event-missing`)를 상류 문서의 "빈칸을 라벨로 밝힌다" 규칙에 맞춰 추가했다. 이식하지 않은 것: 상류의 Geist, 단계 6 이하 강제 수(개요·상세 분할 안내로 대체), dark, HTML 셸. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/event-modeling.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
