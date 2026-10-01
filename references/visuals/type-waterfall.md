# 증감 누적 · waterfall

시작값에서 기여분을 거쳐 최종값이 되는 과정을 설명한다.

## 구성

시작·총계 막대는 0점에 닿게, 증감 막대는 이전 누적값과 새 누적값 사이에 띄운다. 연결선을 누적 끝점에 맞춘다. subtotal은 누적값 재진술이며 다시 더하지 않는다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

## 의미와 수치 검수

running_total=시작값+누적 증감, 최종 합계, 음수·subtotal과 도형 양끝을 확인한다.

## 경계 사례

누적 부호가 0을 넘어가도 길이·기준선을 보존한다.

출처: diagram-design `8d8b2993ee2256ee7dfc0eeb3b5713aba3b60792`, `references/type-waterfall.md`의 의미·구성 지침을 한국어로 재작성. 상류의 색·폰트·강제 노드 수·기본 생략 정책은 이식하지 않았다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/waterfall.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
