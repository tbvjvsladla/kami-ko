//! axonometric-plan: 판 위 상자·방·이름표의 축측 평면도(상류 `scripts/verify-axonometric-plan.py`의 상자 판정).
use super::iso::{self, Solid};
use super::{
    EPS, Findings, Point, Rect, attr, describe, first_rect, focal_limit, forbid_transform,
    is_focal, near_point, point_attr, tagged, text,
};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

/// 상자 종류. building만 이름표를 지붕 위에 둔다.
const BOX_KINDS: [&str; 5] = ["wall", "furniture", "building", "tree", "rack"];
/// 이름표 중심이 투영점에서 벗어날 수 있는 거리.
const TAG_TOLERANCE: f64 = 1.0;

struct Item<'a, 'input> {
    node: Node<'a, 'input>,
    order: usize,
    kind: &'a str,
    solid: Solid,
    screen: Rect,
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let roots = tagged(doc, "data-axo-plan");
    let [root] = roots.as_slice() else {
        return Err("data-axo-plan 요소가 하나 필요합니다".into());
    };
    let origin = iso::origin(*root)?;
    let plates = tagged(doc, "data-plate");
    let [plate_node] = plates.as_slice() else {
        return Err("판(g data-plate)은 하나입니다".into());
    };
    let plate = Solid::of(*plate_node, "data-t")?;
    iso::silhouette(
        *plate_node,
        &iso::hull(origin, &plate.rect, plate.z, plate.height),
        out,
    )?;
    let floor = plate.z + plate.height;
    let mut boxes: BTreeMap<&str, Item<'_, '_>> = BTreeMap::new();
    for (order, node) in tagged(doc, "data-box").into_iter().enumerate() {
        let id = attr(node, "data-box")?;
        let kind = attr(node, "data-kind")?;
        out.require(BOX_KINDS.contains(&kind), || {
            format!("{}: 상자 종류는 {BOX_KINDS:?}", describe(node))
        });
        let solid = Solid::of(node, "data-h")?;
        iso::silhouette(
            node,
            &iso::hull(origin, &solid.rect, solid.z, solid.height),
            out,
        )?;
        out.require(solid.rect.within(&plate.rect, 0.0), || {
            format!("{}: 상자 발자국이 판 밖", describe(node))
        });
        out.require((solid.z - floor).abs() <= EPS, || {
            format!("{}: 상자는 판 윗면 z={floor}에 놓습니다", describe(node))
        });
        out.require(kind == "building" || !is_focal(node), || {
            format!("{}: 가구·벽은 포컬로 강조하지 않습니다", describe(node))
        });
        let screen = solid.screen(origin).ok_or("빈 외곽선")?;
        out.require(
            boxes
                .insert(
                    id,
                    Item {
                        node,
                        order,
                        kind,
                        solid,
                        screen,
                    },
                )
                .is_none(),
            || format!("상자 ID 중복: {id}"),
        );
    }
    let items: Vec<&Item<'_, '_>> = boxes.values().collect();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            out.require(!a.solid.rect.overlaps(&b.solid.rect), || {
                format!(
                    "{}: 상자 발자국이 {}와 겹칩니다",
                    describe(a.node),
                    describe(b.node)
                )
            });
            let (front, back) = if a.order < b.order { (b, a) } else { (a, b) };
            // 나중에 칠한 상자가 완전히 뒤에 있으면서 화면에서 겹치면 앞 상자를 가린다.
            let behind = front.solid.rect.right() <= back.solid.rect.left
                || front.solid.rect.bottom() <= back.solid.rect.top;
            out.require(!(behind && front.screen.overlaps(&back.screen)), || {
                format!("{}: 뒤에 있는 상자를 먼저 칠합니다", describe(front.node))
            });
        }
    }
    let mut named: BTreeMap<&str, (&str, Rect, f64, Node<'_, '_>)> = BTreeMap::new();
    for room in tagged(doc, "data-room") {
        let rect = Rect::declared(room, "data-rect")?;
        out.require(rect.within(&plate.rect, 0.0), || {
            format!("{}: 방이 판 밖", describe(room))
        });
        named.insert(
            attr(room, "data-room")?,
            (attr(room, "data-name")?, rect, floor, room),
        );
    }
    for (id, item) in &boxes {
        if item.kind == "building" {
            named.insert(
                id,
                (
                    attr(item.node, "data-name")?,
                    item.solid.rect,
                    item.solid.z + item.solid.height,
                    item.node,
                ),
            );
        }
    }
    check_tags(doc, origin, &named, out)?;
    let focus: Vec<Node<'_, '_>> = named.values().map(|n| n.3).collect();
    focal_limit(&focus, 1, "방·건물", out);
    Ok(())
}

fn check_tags(
    doc: &Document<'_>,
    origin: Point,
    named: &BTreeMap<&str, (&str, Rect, f64, Node<'_, '_>)>,
    out: &mut Findings,
) -> Result<(), String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut placed: Vec<(Node<'_, '_>, Rect)> = Vec::new();
    for tag in doc
        .descendants()
        .filter(|n| n.attribute("data-role") == Some("tag"))
    {
        let target = attr(tag, "data-for")?;
        *counts.entry(target).or_default() += 1;
        let Some((name, area, z, _)) = named.get(target) else {
            out.push(format!("{}: 없는 방·건물의 이름표", describe(tag)));
            continue;
        };
        let at = point_attr(tag, "data-at")?;
        out.require(area.contains(at, 0.0), || {
            format!(
                "{}: 이름표 기준점이 대상 바닥(건물은 지붕) 밖",
                describe(tag)
            )
        });
        let plate = first_rect(tag)?;
        let expected = iso::project(origin, at.0, at.1, *z);
        out.require(near_point(plate.center(), expected, TAG_TOLERANCE), || {
            format!(
                "{}: 이름표 중심은 기준점의 투영 {} {}",
                describe(tag),
                expected.0,
                expected.1
            )
        });
        out.require(
            text(tag) == *name && attr(tag, "data-name")? == *name,
            || format!("{}: 이름표 글자는 `{name}`", describe(tag)),
        );
        for (other, rect) in &placed {
            out.require(!rect.overlaps(&plate), || {
                format!(
                    "{}: 이름표가 {}와 겹칩니다",
                    describe(tag),
                    describe(*other)
                )
            });
        }
        placed.push((tag, plate));
    }
    for id in named.keys() {
        out.require(counts.get(id) == Some(&1), || {
            format!("방·건물 {id}마다 이름표 하나")
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("axonometric-plan");
    }

    #[test]
    fn broken_plans_fail() {
        let kind = "axonometric-plan";
        rejects(
            kind,
            kind,
            "data-box=\"desk\" data-rect=\"40 40 120 60\"",
            "data-box=\"desk\" data-rect=\"40 40 130 60\"",
            "투영과 다릅니다",
        );
        rejects(
            kind,
            kind,
            "data-for=\"meeting\" data-name=\"회의실\" data-at=\"",
            "data-for=\"lounge\" data-name=\"회의실\" data-at=\"",
            "이름표 하나",
        );
        rejects(kind, kind, ">회의실<", ">회의<", "이름표 글자");
        rejects(
            kind,
            "axonometric-plan-boundary",
            "data-kind=\"tree\"",
            "data-kind=\"pond\"",
            "상자 종류",
        );
    }
}
