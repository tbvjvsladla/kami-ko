# 임계 경로망 · schedule-network

기간과 선후행에서 계산한 임계 경로와 작업별 여유를 보여 준다.

## 구성

작업-노드(AON) 상자에 이름·기간·ES/EF·LS/LF·TF·임계/여유를 쓰고 완료-시작(FS) 연결로 잇는다. 같은 순위(가장 긴 선행 사슬)는 같은 x, 왼쪽→오른쪽이다. 임계 상자·화살표는 굵게 그린다.

- 입력은 연결된 비순환 작업망이다. 기간은 양의 십진수, 단위 하나를 밝힌다. 달력·자원 제약·지연/선행·확률 추정·0기간 마일스톤은 추측하지 않고 거절한다.
- 원점 0에서 ES = 선행 EF 최대, EF = ES + 기간, LF = 후행 LS 최소(끝 작업은 전체 기간), LS = LF − 기간, TF = LS − ES다. TF = 0인 작업만 임계다. 연결은 양끝이 임계이고 EF(선행) = ES(후행)일 때만 임계다. 동률 임계 경로는 모두 보존한다.
- 상자는 같은 크기로 순위별 열에 둔다. 화살표는 선행 상자 오른쪽 변에서 나와 후행 상자 왼쪽 변에 닿는다. 임계는 색이 아니라 굵기로 구별한다.
- 요약에 전체 기간, 가정(단위·원점·FS·지연 0), "상자 폭·간격은 시간에 비례하지 않음"을 적는다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

SVG에는 다음 선언을 단다. `kami-ko visual`이 이 선언과 실제 좌표·채움을 대조한다. 이 유형에는 [구성도 기하 표식](../visuals.md#구성도-기하-표식)(`data-node`·`data-edge`)을 달지 않는다.

| 선언 | 뜻 |
|---|---|
| `g data-schedule-network data-time-unit data-project-duration` | 작업망 선언 |
| `g data-task-id data-task-name data-duration data-critical data-rank` | 작업. 첫 `rect`가 상자 |
| `text data-schedule-field="name|duration|es|ef|ls|lf|tf|status"` | 상자 안 표기. 상태는 `임계`·`여유` |
| `path data-from data-to data-critical` | FS 연결 |
| `text data-schedule-summary="duration"` | 전체 기간 요약 |

## 의미와 수치 검수

작업 기간·선후행을 다시 계산해 ES·EF·LS·LF·TF·임계 여부와 전체 기간이 표기와 같은지 확인한다.

유형 계약은 작업 ID 유일·기간 양수·단위 선언, 연결 끝점·중복·순환·연결성, 10^6배 정수로 정확히 다시 계산한 ES·EF·LS·LF·TF·기간 표기와 `data-critical`, 연결 임계 여부, 전체 기간 선언·요약 글자, 순위와 열 x, 임계 상자·화살표가 비임계보다 굵은지, 화살표가 선행 오른쪽 변에서 나와 후행 왼쪽 변에 닿는지, `transform` 없음을 본다.

기간이 원고와 같은지, 연결이 빠지지 않았는지는 계산으로 증명되지 않으므로 원고와 대조한다.

## 경계 사례

날짜·달력 겹침은 gantt, 기간 없는 의존과 순환은 dependency를 쓴다. 지연·자원·0기간 마일스톤은 다루지 않는다. 동률 임계 경로 둘과 임계가 아닌 지름길 연결(경계 견본).

출처: diagram-design `795eec47fd376e5dda0b9e056a49520060cd2f13`(plugin 2.6.181), `references/type-schedule-network.md`의 의미·구성 지침과 `scripts/verify-schedule-network.py`의 판정을 한국어·Kami 스타일로 재작성. 이식하지 않은 것: 상류의 Geist Mono 12px, 1200×H 고정, 상자 192~240×176·필드 좌표표, 작업 2~8·연결 12 이하·순위 5 이하 강제 수, ASCII 이름 규칙, 열린 화살촉 좌표 공식, dark. 좌표는 글자 16 단위 이상에 맞춰 다시 설계했다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/schedule-network.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
