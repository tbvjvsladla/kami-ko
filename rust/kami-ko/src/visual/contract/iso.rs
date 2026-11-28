//! exploded·axonometric-plan이 함께 쓰는 2:1 dimetric 투영과 상자 외곽선 대조.
use super::{Findings, Point, Rect, describe, near_point, number, path, point_attr};
use roxmltree::Node;

/// 외곽선 꼭짓점 허용오차. 정수 좌표로 반올림한 손 작성 SVG를 받아들인다.
const VERTEX_TOLERANCE: f64 = 1.0;

/// 평면 좌표 (x, y, z)의 화면 좌표: `[ox + x − y, oy + (x + y)/2 − z]`.
pub(super) fn project(origin: Point, x: f64, y: f64, z: f64) -> Point {
    (origin.0 + x - y, origin.1 + (x + y) / 2.0 - z)
}

/// 발자국 `rect`, 바닥 높이 `z`, 두께 `height`인 상자의 화면 외곽 여섯 꼭짓점(위 꼭짓점부터 시계 방향).
pub(super) fn hull(origin: Point, rect: &Rect, z: f64, height: f64) -> [Point; 6] {
    let (x0, y0, x1, y1) = (rect.left, rect.top, rect.right(), rect.bottom());
    let top = z + height;
    [
        project(origin, x0, y0, top),
        project(origin, x1, y0, top),
        project(origin, x1, y0, z),
        project(origin, x1, y1, z),
        project(origin, x0, y1, z),
        project(origin, x0, y1, top),
    ]
}

/// 루트의 `data-origin`(화면 원점).
pub(super) fn origin(root: Node<'_, '_>) -> Result<Point, String> {
    point_attr(root, "data-origin")
}

/// 직속 `path data-role="silhouette"`의 꼭짓점이 `expected`와 같은 집합인지 본다.
pub(super) fn silhouette(
    group: Node<'_, '_>,
    expected: &[Point; 6],
    out: &mut Findings,
) -> Result<Vec<Point>, String> {
    let node = group
        .children()
        .find(|n| n.attribute("data-role") == Some("silhouette"))
        .ok_or_else(|| {
            format!(
                "{}: 직속 path data-role=\"silhouette\"가 필요합니다",
                describe(group)
            )
        })?;
    let mut vertices: Vec<Point> = path(node, "L")?
        .iter()
        .filter(|s| s.op != 'Z')
        .map(|s| s.end)
        .collect();
    if vertices.len() > 1 && near_point(vertices[0], vertices[vertices.len() - 1], VERTEX_TOLERANCE)
    {
        vertices.pop();
    }
    let matches = vertices.len() == expected.len()
        && expected.iter().all(|e| {
            vertices
                .iter()
                .any(|v| near_point(*v, *e, VERTEX_TOLERANCE))
        });
    out.require(matches, || {
        let shown: Vec<String> = expected
            .iter()
            .map(|p| format!("{} {}", p.0, p.1))
            .collect();
        format!(
            "{}: 외곽선이 선언 상자의 투영과 다릅니다. 기대 꼭짓점 {}",
            describe(group),
            shown.join(", ")
        )
    });
    Ok(vertices)
}

/// 상자 선언 한 개: 발자국·바닥 z·두께.
pub(super) struct Solid {
    pub(super) rect: Rect,
    pub(super) z: f64,
    pub(super) height: f64,
}

impl Solid {
    pub(super) fn of(group: Node<'_, '_>, height_key: &str) -> Result<Self, String> {
        let solid = Self {
            rect: Rect::declared(group, "data-rect")?,
            z: number(group, "data-z")?,
            height: number(group, height_key)?,
        };
        if solid.height < 0.0 {
            return Err(format!("{}: {height_key}는 0 이상", describe(group)));
        }
        Ok(solid)
    }

    pub(super) fn screen(&self, origin: Point) -> Option<Rect> {
        Rect::bounding(&hull(origin, &self.rect, self.z, self.height))
    }
}
