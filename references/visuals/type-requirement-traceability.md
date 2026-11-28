# 요구사항 추적 · requirement-traceability

요구사항마다 출처·충족 설계·검증 시험의 연결과 빈칸을 보여 준다.

## 구성

요구사항 한 행마다 출처·요구사항·충족 설계·검증 시험 고정 4열을 같은 행 띠에 둔다. 관계가 없으면 셀에 "연결 요소 없음"·"검증 없음"을 쓴다. 행 사이는 실선으로 나누고 행을 가로지르는 선을 긋지 않는다.

- 행은 원고의 순서를 지키고, 셀마다 ID와 짧은 이름을 인쇄한다. 관계 종류는 열 제목(충족 설계 satisfies, 검증 시험 verifies)과 셀 위치로 읽힌다.
- 관계(derives·satisfies·verifies)는 행 안의 메타데이터로 선언한다. 없는 관계를 만들지 않고 빈칸 문구와 `data-trace-missing`으로 드러낸다. 초록 상태색으로 빈칸을 가리지 않는다.
- 포컬 행은 하나 이하이며 강조 이유(예: 검증 범위 재확인)를 글자로 적는다.
- 6행을 넘거나 다대다 연결이 많으면 개요와 상세 표로 나눈다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `rect data-trace-column` · `text data-trace-heading` | 4열의 영역과 제목(source·requirement·design·test) |
| `g data-trace-row data-trace-source` | 요구사항 행. 포컬이면 `data-focal` |
| `g data-trace-kind data-trace-id` | 셀. 빈칸 셀은 `data-trace-missing="true"`(ID 없음) |
| `g data-trace-rel data-trace-from data-trace-to` | 관계. 없는 관계는 `data-trace-missing="true"`이고 `data-trace-from` 없음 |

## 의미와 수치 검수

출처 ID·인용, 요구 ID와 문장, 설계·시험 ID, 빈칸 셀, 포컬 행의 조건 문구를 확인한다.

유형 계약은 4열 영역·제목, 행 ID 유일·출처 선언, 행마다 출처·요구사항 셀과 설계·시험 셀(빈칸 포함)이 하나씩인지, ID 유일·셀 안 인쇄, 행 ID = 요구 ID, derives·satisfies·verifies가 하나씩이고 이 행의 요구를 가리키며 출발이 해당 셀인지, 빈칸 관계·셀 문구, 셀이 자기 열 영역과 같은 행 띠 안인지, 포컬 행 1개 이하, `transform` 없음을 본다.

같은 시험을 여러 요구에 반복했다면 각 요구를 실제로 검증하는지 원고로 확인한다.

## 경계 사례

요구사항 열이 없는 의존은 dependency, 칸이 값이면 heatmap을 쓴다. ID는 관계가 참이라는 증거가 아니다. 설계 없음 행과 검증 없음 행(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-requirement-traceability.md`의 의미·구성 지침과 `scripts/verify-requirement-traceability.py`의 판정을 한국어·Kami 스타일로 재작성. 이식하지 않은 것: 상류의 Geist, 행 6 이하 강제 수(분할 안내로 대체), 초록 상태색, dark. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/requirement-traceability.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
