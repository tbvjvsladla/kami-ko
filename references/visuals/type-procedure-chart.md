# 서류 절차 · procedure-chart

[예제 SVG](../../assets/visuals/procedure-chart.svg)와 [입력](../../assets/visuals/procedure-chart.json)은 접수팀이 심사팀에 원본 A를 보내는 예다. 검사 ◇와 분기 결정을 구분한다. 분기는 flowchart, 담당자만 비교하면 swimlane을 쓴다.

한 장에는 서류 한 부(data-proc-document), 담당자 한 열(data-proc-personnel), 부서별 한 열(data-proc-column)을 둔다. 위에서 아래로 단계 ID(data-proc-step), 보유 부서(data-proc-role), 서류 ID(data-proc-artifact), 소요 분(data-minutes)을 적는다. 담당자와 서류 라벨의 기준선을 맞춘다. 처리 ○, 이동 ↓, 검사 ◇, 지연 D, 최종 보관 ▽을 구분한다. 0분도 표시하고 data-total과 표시 합계에 포함한다.

이동 단계의 data-handoff에 서류 ID를 쓰고 data-from과 data-to로 송신 단계와 다음 수신 단계를 연결한다. 수평 화살표는 행 기준선 44단위 아래에서 송신 열부터 수신 열까지 그린다. 그 위 8단위에 서류 ID와 인계 방향을 인쇄한다. 사본마다 별도로 그린다. 보관 외 처분은 이 예제에 억지로 맞추지 말고 별도 설명과 원문 위치를 남긴다.

diagram-design f2013f5의 type-procedure-chart를 [Kami 공통 문법](../visuals.md)에 맞춰 재작성했다. [MIT 고지](../../LICENSE.diagram-design)
