# 방사형 수량 · polar

범주별 수량을 공통 반경 척도로 비교한다.

## 구성

radial lollipop은 r=R×v/max인 길이로 표시한다. 부채꼴 면적이 수량인 polar area는 r=R×sqrt(v/max)로 계산한다. 각도는 같은 범주 폭이며 부호화 방식을 캡션에 적는다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

## 의미와 수치 검수

음수 불허, 0·최댓값 처리, 동일 척도와 반경/면적 계산을 확인한다.

## 경계 사례

면적 차트에서 반경을 값에 선형 비례시켜 차이를 제곱으로 과장하지 않는다.

출처: diagram-design `8d8b2993ee2256ee7dfc0eeb3b5713aba3b60792`, `references/type-polar.md`의 의미·구성 지침을 한국어로 재작성. 상류의 색·폰트·강제 노드 수·기본 생략 정책은 이식하지 않았다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/polar.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
