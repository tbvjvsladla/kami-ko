# 역할별 권한 · dp-security-matrix

구성요소와 역할의 권한 교차를 설명한다.

## 구성

행은 자원·구성요소, 열은 역할·그룹으로 고정한다. 각 셀의 read/write/admin/없음 등을 텍스트·기호 및 범례로 표시한다. 긴 행·열 라벨은 줄바꿈하고 반복 헤더를 유지한다.

[공통 Kami 스타일](../visuals.md)의 색·Pretendard·실제 지면 가독성을 적용한다. 유형의 의미 문법을 유지하면서 표현과 배치는 재구성할 수 있다.

## 의미와 수치 검수

각 자원×역할 셀의 권한과 상속·예외, 미정과 거부의 차이를 확인한다.

## 경계 사례

빈 셀을 자동 허용이나 거부로 단정하지 않는다. 과도한 열은 상세 표로 나눈다.

출처: diagram-design `8d8b2993ee2256ee7dfc0eeb3b5713aba3b60792`, `references/type-dp-security-matrix.md`의 의미·구성 지침을 한국어로 재작성. 상류의 색·폰트·강제 노드 수·기본 생략 정책은 이식하지 않았다. MIT 라이선스는 [고지](../../LICENSE.diagram-design)에 보존한다.

## 검증 견본

[Kami SVG 예제](../../assets/visuals/dp-security-matrix.svg)는 출력 검증용 가상 자료다. 실제 원고에 사용할 때는 해당 원고의 의미·수치로 새로 작성한다.
