# 시각 유형 선택

원문의 핵심 의미에 맞는 지침만 읽는다. 공통 스타일·보존 계약은 [visuals.md](../visuals.md)에 있다. 아래 55종은 diagram-design의 54종 유형 문법을 Kami 문서에 맞춰 재작성한 목록에 kami-ko 고유 유형 `code-block` 1종을 더한 것이다. 기존 12종(heatmap~axonometric-plan)은 diagram-design 2.6.181에서 들여왔으며 `kami-ko visual`이 유형 계약으로 의미 선언과 좌표를 대조하고, `code-block`은 `kami-ko code-block` CLI로 생성해 drift를 검사한다.

| 유형 | 사용 목적 |
|---|---|
| [architecture · 시스템 구성](type-architecture.md) | 구성요소의 역할·통신·신뢰 경계를 설명한다. |
| [it-state · IT 현황](type-it-state.md) | 현재 시스템의 구역·기능·연결 상태를 한 장에서 읽는다. |
| [flowchart · 분기 흐름](type-flowchart.md) | 조건에 따른 작업·결정·합류를 설명한다. |
| [sequence · 메시지 순서](type-sequence.md) | 참여자 간 호출 순서·동기성·조건 영역을 설명한다. |
| [state · 상태 전이](type-state.md) | 이벤트·조건·행동에 따른 상태 변화를 설명한다. |
| [er · 개체 관계](type-er.md) | 개념·논리 개체와 관계의 cardinality를 설명한다. |
| [timeline · 시간 흐름](type-timeline.md) | 사건·마일스톤의 실제 시간 관계를 설명한다. |
| [swimlane · 담당자별 인계](type-swimlane.md) | 작업 소유자와 팀 사이 인계를 설명한다. |
| [quadrant · 두 축 분류](type-quadrant.md) | 독립적인 두 기준의 위치·전략 차이를 비교한다. |
| [radar · 다축 프로필](type-radar.md) | 동일 척도의 지표별 프로필과 계열 차이를 비교한다. |
| [polar · 방사형 수량](type-polar.md) | 범주별 수량을 공통 반경 척도로 비교한다. |
| [loop · 순환과 피드백](type-loop.md) | 반복되는 단계와 누적·되먹임 관계를 설명한다. |
| [nested · 포함 관계](type-nested.md) | 범위·권한·디렉터리 등의 포함 계층을 설명한다. |
| [tree · 계층 트리](type-tree.md) | 단일 부모의 분류·분해·계층 관계를 설명한다. |
| [org-chart · 조직과 보고선](type-org-chart.md) | 직위·조직의 보고 관계와 책임 구분을 설명한다. |
| [layers · 계층 스택](type-layers.md) | 추상화·우선순위·기술 계층의 순서를 설명한다. |
| [venn · 집합과 교집합](type-venn.md) | 집합의 공통·고유 속성을 설명한다. |
| [pyramid · 피라미드와 퍼널](type-pyramid.md) | 계층의 희소성 또는 단계별 전환 수량을 설명한다. |
| [bar · 막대 비교](type-bar.md) | 범주별 값 또는 전후 차이를 비교한다. |
| [waterfall · 증감 누적](type-waterfall.md) | 시작값에서 기여분을 거쳐 최종값이 되는 과정을 설명한다. |
| [treemap · 면적 비중](type-treemap.md) | 양수 수량의 부분·전체 비중을 설명한다. |
| [line · 연속 추이](type-line.md) | 시간·연속 변수에 따른 값의 변화를 설명한다. |
| [gantt · 일정과 의존성](type-gantt.md) | 작업 기간·진행 순서·마일스톤을 설명한다. |
| [scatter · 두 변수 분포](type-scatter.md) | 관측치의 두 변수 관계·군집·이상치를 설명한다. |
| [high-level · 플랫폼 전체 흐름](type-high-level.md) | 수집→저장→변환→활용의 전체 단계와 공통 운영 기능을 설명한다. |
| [process · 단계와 조직 매트릭스](type-process.md) | 여러 조직의 단계별 작업·산출물 인계를 설명한다. |
| [medallion · 데이터 정제 단계](type-medallion.md) | 원시·정제·활용 데이터의 변환과 품질 경계를 설명한다. |
| [data-flow · 데이터 이동](type-data-flow.md) | 입력·처리·저장·출력 사이 데이터의 이동을 설명한다. |
| [dp-integration · 플랫폼 통합](type-dp-integration.md) | 플랫폼 내부 서비스와 외부 시스템의 통합 계약을 설명한다. |
| [dp-security-matrix · 역할별 권한](type-dp-security-matrix.md) | 구성요소와 역할의 권한 교차를 설명한다. |
| [sankey · 분기 수량 흐름](type-sankey.md) | 수량이 갈라지고 합쳐지는 비중을 설명한다. |
| [fishbone · 원인 분석](type-fishbone.md) | 문제와 가능한 원인 범주를 구조화한다. |
| [wardley · 가치와 진화 지도](type-wardley.md) | 사용자 가치 사슬과 구성요소의 성숙도를 설명한다. |
| [kanban · 작업 상태 보드](type-kanban.md) | 작업의 현재 상태·진행 제한·정체를 설명한다. |
| [journey · 사용자 여정](type-journey.md) | 한 사용자의 단계별 행동·접점·경험을 설명한다. |
| [deployment · 배포 구성](type-deployment.md) | 실행 위치·환경·복제본·네트워크 경계를 설명한다. |
| [dependency · 공유 의존성과 순환](type-dependency.md) | 다중 부모인 공유 의존성 또는 순환을 드러낸다. |
| [uml-class · 클래스 구조](type-uml-class.md) | 속성·연산·상속·소유 등 객체 구조의 의미를 설명한다. |
| [story-map · 출시 범위 지도](type-story-map.md) | 사용자 활동의 순서와 출시별 범위 결정을 설명한다. |
| [db-schema · 물리 데이터베이스](type-db-schema.md) | 실제 테이블·컬럼·SQL 타입·제약·참조 동작을 설명한다. |
| [heatmap · 행×열 강도](type-heatmap.md) | 행×열 교차표에서 어떤 조합이 두드러지는지 한눈에 비교한다. |
| [unit-grid · 단위 격자](type-unit-grid.md) | 100으로 묶인 전체에서 정확한 개수를 한 칸 한 단위로 보여 준다. |
| [steps · 단계 레일](type-steps.md) | 분기·담당·시간 없이 순서만 있는 3~7단계를 한 레일로 보여 준다. |
| [git-graph · 브랜치 이력](type-git-graph.md) | 브랜치의 분기·병합과 태그 위치를 공유 열 격자에서 보여 준다. |
| [schedule-network · 임계 경로망](type-schedule-network.md) | 기간과 선후행에서 계산한 임계 경로와 작업별 여유를 보여 준다. |
| [event-modeling · 이벤트 모델링](type-event-modeling.md) | 명령이 만든 도메인 이벤트와 그 읽기 모델 투영을 단계별로 보여 준다. |
| [requirement-traceability · 요구사항 추적](type-requirement-traceability.md) | 요구사항마다 출처·충족 설계·검증 시험의 연결과 빈칸을 보여 준다. |
| [service-blueprint · 서비스 청사진](type-service-blueprint.md) | 고객 행동과 보이지 않는 후면 처리를 가시선으로 나눠 단계별로 보여 준다. |
| [architecture-delta · 구성 변경 비교](type-architecture-delta.md) | 같은 격자의 전·후 구성과 변경 목록을 대조해 바뀐 것만 드러낸다. |
| [sbgn · 생화학 공정도](type-sbgn.md) | 종과 공정의 소비·생성·조절 관계를 SBGN 문법으로 보여 준다. |
| [exploded · 분해 축측도](type-exploded.md) | 한 물체의 부품 층과 조립 관계를 수직으로 분리한 축측도로 보여 준다. |
| [axonometric-plan · 축측 평면도](type-axonometric-plan.md) | 한 층이나 한 부지의 공간 배치와 이름을 위에서 비스듬히 본 평면으로 보여 준다. |
| [packet-structure · 패킷 구조](type-packet-structure.md) | 고정 폭 헤더의 비트 위치와 길이를 비교한다. |
| [procedure-chart · 서류 절차](type-procedure-chart.md) | 부서별 서류 인계·검사·지연·보관을 추적한다. |
| [code-block · 코드·터미널 카드](type-code-block.md) | 터미널 명령·핵심 코드·강조 행과 우측 한글 주석을 D2Coding 고정폭 카드로 보여 준다. |

[문제 조사 예](../visuals.md#문제-조사)에서는 의존성과 가설을 별도로 그린다.
