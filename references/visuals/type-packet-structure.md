# 패킷 구조 · packet-structure

[예제 SVG](../../assets/visuals/packet-structure.svg)와 [입력](../../assets/visuals/packet-structure.json)은 예시 헤더다. 이름과 설명만 필요하면 표를 쓴다.

data-packet-axis에 행 폭 8·16·32·64 중 하나를 쓰고 data-packet-source에 출처를 적는다. data-bit-boundary 눈금은 왼쪽 0부터 오른쪽 배타 경계까지 증가한다. 16비트의 마지막 비트는 15다. 비트 순서에서 바이트 순서를 추론하지 않는다.

data-packet-row는 0부터 행 폭씩 증가하는 절대 시작점이다. 행 단위로 SVG를 나누면 눈금을 반복하고 후속 그림의 첫 data-packet-row에 앞 그림 다음 행의 절대 시작점을 쓴다. 예를 들어 16비트 첫 행을 분리하면 다음 그림은 16에서 시작한다. 각 그림에서 시작점은 행 폭의 배수이고 행은 빈틈없이 이어져야 한다. 그림 사이 연속성은 원문과 대조한다. data-packet-row-label의 기준점은 해당 행 높이 안에 두고 절대 시작점을 인쇄한다. 각 data-packet-field ID는 고유하다. 사각형의 x는 왼쪽 경계에 (data-bit-offset − 행 시작점) × 비트당 폭을 더한 값이고 너비는 data-bit-width × 비트당 폭이다. 이름(data-field-name)과 양끝 포함 범위·길이를 사각형 안에 순서대로 인쇄한다. 첫 행의 4+12비트 폭은 1대3이다. 예약 영역을 명시하고 공백·중첩 없이 행 폭 합계를 맞춘다. 행을 넘는 필드는 이름을 붙여 분할한다.

diagram-design f2013f5의 type-packet-structure를 [Kami 공통 문법](../visuals.md)에 맞춰 재작성했다. [MIT 고지](../../LICENSE.diagram-design)
