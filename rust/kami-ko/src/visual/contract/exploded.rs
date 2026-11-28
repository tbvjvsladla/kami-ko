//! exploded: 한 물체의 부품을 수직축으로만 분리한 분해 축측도(상류 `scripts/verify-exploded.py`의 상자 판정).
//!
//! Kami판은 상자 부품만 다룬다. 원통(원호 실루엣)은 상자 근사 대신 실물 검수로 넘긴다.
use super::iso::{self, Solid};
use super::{
    EPS, Findings, Point, attr, describe, focal_limit, forbid_transform, index, near, number,
    tagged, text,
};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

/// 라벨 이름 사이 최소 세로 간격(상류 18px × Kami 배율 2).
const LABEL_SPACING: f64 = 36.0;
/// 지시선 시작이 부품 오른쪽 끝에서 벗어날 수 있는 거리.
const LEADER_GAP: f64 = 2.0;
/// 층 간격 하한: 가장 두꺼운 부품의 3배(상류 공식의 두께 항).
const GAP_PER_THICKNESS: f64 = 3.0;
/// 층 간격은 4 단위 격자에 맞춘다.
const GAP_GRID: f64 = 4.0;

struct Part<'a, 'input> {
    node: Node<'a, 'input>,
    name: &'a str,
    level: usize,
    solid: Solid,
    hull: [Point; 6],
    right: (Point, Point),
}

/// 볼록 외곽선이 수평선 `y`와 만나는 x 구간.
fn span_at(hull: &[Point; 6], y: f64) -> Option<(f64, f64)> {
    let mut xs = Vec::new();
    for (i, a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        if (a.1 - b.1).abs() > f64::EPSILON && y >= a.1.min(b.1) && y <= a.1.max(b.1) {
            xs.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
        }
    }
    let low = xs.iter().copied().reduce(f64::min)?;
    let high = xs.iter().copied().reduce(f64::max)?;
    Some((low, high))
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let roots = tagged(doc, "data-exploded");
    let [root] = roots.as_slice() else {
        return Err("data-exploded 요소가 하나 필요합니다".into());
    };
    let origin = iso::origin(*root)?;
    let gap = number(*root, "data-gap")?;
    let mut parts: BTreeMap<&str, Part<'_, '_>> = BTreeMap::new();
    for node in tagged(doc, "data-part") {
        let id = attr(node, "data-part")?;
        let solid = Solid::of(node, "data-t")?;
        let hull = iso::hull(origin, &solid.rect, solid.z, solid.height);
        iso::silhouette(node, &hull, out)?;
        let part = Part {
            node,
            name: attr(node, "data-name")?,
            level: index(node, "data-level")?,
            solid,
            hull,
            right: (hull[1], hull[2]),
        };
        out.require(parts.insert(id, part).is_none(), || {
            format!("부품 ID 중복: {id}")
        });
    }
    if parts.len() < 2 {
        return Err("분해도에는 부품(g data-part)이 둘 이상 필요합니다".into());
    }
    check_levels(&parts, gap, out);
    check_labels(doc, &parts, out)?;
    let nodes: Vec<Node<'_, '_>> = parts.values().map(|p| p.node).collect();
    focal_limit(&nodes, 1, "부품", out);
    for trace in doc
        .descendants()
        .filter(|n| n.attribute("data-role") == Some("trace"))
    {
        out.require(
            near(number(trace, "x1")?, number(trace, "x2")?, EPS),
            || format!("{}: 분리 추적선은 수직입니다", describe(trace)),
        );
    }
    Ok(())
}

/// 같은 층은 같은 z, 맨 아래 층은 z=0, 층 사이 간격은 `data-gap`으로 같다.
fn check_levels(parts: &BTreeMap<&str, Part<'_, '_>>, gap: f64, out: &mut Findings) {
    let mut levels: BTreeMap<usize, f64> = BTreeMap::new();
    for p in parts.values() {
        let z = *levels.entry(p.level).or_insert(p.solid.z);
        out.require(near(z, p.solid.z, EPS), || {
            format!(
                "{}: 같은 층 부품은 함께 분리합니다(같은 z)",
                describe(p.node)
            )
        });
    }
    let zs: Vec<f64> = levels.values().copied().collect();
    out.require(zs.first().is_some_and(|z| near(*z, 0.0, EPS)), || {
        "맨 아래 층은 z=0".into()
    });
    out.require(zs.windows(2).all(|w| near(w[1] - w[0], gap, EPS)), || {
        format!("층 간격은 모두 data-gap {gap}")
    });
    let thickest = parts.values().map(|p| p.solid.height).fold(0.0, f64::max);
    out.require(
        gap >= GAP_PER_THICKNESS * thickest && near(gap % GAP_GRID, 0.0, 1e-9),
        || format!("층 간격 {gap}은 최대 두께의 {GAP_PER_THICKNESS}배 이상인 {GAP_GRID}의 배수"),
    );
}

fn check_labels(
    doc: &Document<'_>,
    parts: &BTreeMap<&str, Part<'_, '_>>,
    out: &mut Findings,
) -> Result<(), String> {
    let mut labelled: BTreeMap<&str, usize> = BTreeMap::new();
    let mut names: Vec<(f64, f64)> = Vec::new();
    let mut leader_end = f64::MIN;
    for label in doc
        .descendants()
        .filter(|n| n.attribute("data-role") == Some("label"))
    {
        let target = attr(label, "data-for")?;
        *labelled.entry(target).or_default() += 1;
        let Some(part) = parts.get(target) else {
            out.push(format!("{}: 없는 부품의 라벨", describe(label)));
            continue;
        };
        let leader = label
            .descendants()
            .find(|n| n.attribute("data-role") == Some("leader"))
            .ok_or("지시선(line data-role=\"leader\") 없음")?;
        let name = label
            .descendants()
            .find(|n| n.attribute("data-role") == Some("name"))
            .ok_or("라벨 이름(text data-role=\"name\") 없음")?;
        let (x1, y1, x2, y2) = (
            number(leader, "x1")?,
            number(leader, "y1")?,
            number(leader, "x2")?,
            number(leader, "y2")?,
        );
        let (top, bottom) = (
            part.right.0.1.min(part.right.1.1),
            part.right.0.1.max(part.right.1.1),
        );
        out.require(near(y1, y2, EPS) && x2 > x1, || {
            format!("{}: 지시선은 오른쪽으로 가는 수평선", describe(leader))
        });
        out.require(
            near(x1, part.right.0.0, LEADER_GAP)
                && y1 >= top - LEADER_GAP
                && y1 <= bottom + LEADER_GAP,
            || {
                format!(
                    "{}: 지시선은 부품 오른쪽 끝 모서리에서 시작합니다",
                    describe(leader)
                )
            },
        );
        for other in parts.values().filter(|o| o.name != part.name) {
            let crosses = span_at(&other.hull, y1)
                .is_some_and(|(low, high)| x1.max(low) + EPS < x2.min(high));
            out.require(!crosses, || {
                format!(
                    "{}: 지시선이 다른 부품 {}을 지납니다",
                    describe(leader),
                    other.name
                )
            });
        }
        out.require(text(name) == part.name, || {
            format!("{}: 라벨 이름은 data-name `{}`", describe(name), part.name)
        });
        leader_end = leader_end.max(x2);
        names.push((number(name, "x")?, number(name, "y")?));
    }
    for (id, part) in parts {
        out.require(labelled.get(id) == Some(&1), || {
            format!("{}: 부품마다 라벨 하나", describe(part.node))
        });
    }
    if let Some(first) = names.first().copied() {
        out.require(
            names
                .iter()
                .all(|n| near(n.0, first.0, EPS) && n.0 >= leader_end),
            || "라벨은 지시선 끝 오른쪽 한 열에 둡니다".into(),
        );
    }
    names.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.require(
        names.windows(2).all(|w| w[1].1 - w[0].1 >= LABEL_SPACING),
        || format!("라벨 사이 세로 간격은 {LABEL_SPACING} 이상"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("exploded");
    }

    #[test]
    fn broken_projection_and_levels_fail() {
        rejects(
            "exploded",
            "exploded",
            "data-z=\"112\"",
            "data-z=\"100\"",
            "투영과 다릅니다",
        );
        rejects(
            "exploded",
            "exploded",
            "data-gap=\"112\"",
            "data-gap=\"116\"",
            "data-gap",
        );
        rejects(
            "exploded",
            "exploded-boundary",
            "data-level=\"1\"",
            "data-level=\"0\"",
            "같은 z",
        );
        rejects("exploded", "exploded", ">덮개<", ">뚜껑<", "data-name");
        rejects(
            "exploded",
            "exploded",
            "data-for=\"lid\"",
            "data-for=\"base\"",
            "라벨 하나",
        );
    }
}
