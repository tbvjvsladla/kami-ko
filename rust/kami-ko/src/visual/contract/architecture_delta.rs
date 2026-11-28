//! architecture-delta: 같은 격자의 전·후 스냅숏과 변경 목록(상류 `scripts/verify-architecture-delta.py`의 구조 판정).
use super::{
    EPS, Findings, Point, Rect, attr, bounds, describe, forbid_transform, near, number, path,
    tagged, tagged_in, text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 변경어와 목록 첫머리에 쓰는 한국어 고정 사전.
const WORDS: [(&str, &str); 5] = [
    ("added", "추가"),
    ("removed", "삭제"),
    ("changed", "변경"),
    ("moved", "이동"),
    ("rewired", "재배선"),
];
/// 관계 끝점이 구성요소 둘레에서 벗어날 수 있는 거리.
const END_GAP: f64 = 2.0;

struct Object<'a, 'input> {
    node: Node<'a, 'input>,
    status: BTreeSet<&'a str>,
    signature: &'a str,
    rect: Rect,
    ends: (&'a str, &'a str),
}

#[derive(Default)]
struct Snapshot<'a, 'input> {
    components: BTreeMap<&'a str, Object<'a, 'input>>,
    relationships: BTreeMap<&'a str, Object<'a, 'input>>,
}

fn is_translate(value: &str) -> bool {
    value
        .trim()
        .strip_prefix("translate(")
        .and_then(|v| v.strip_suffix(')'))
        .is_some_and(|v| crate::geometry::numbers(v).is_ok_and(|n| n.len() == 2))
}

fn statuses<'a>(
    node: Node<'a, '_>,
    allowed: &[&str],
    out: &mut Findings,
) -> Result<BTreeSet<&'a str>, String> {
    let set: BTreeSet<&str> = attr(node, "data-status")?.split_whitespace().collect();
    out.require(set.iter().all(|s| allowed.contains(s)), || {
        format!("{}: data-status는 {allowed:?} 중에서", describe(node))
    });
    out.require(!set.contains("unchanged") || set.len() == 1, || {
        format!(
            "{}: unchanged는 다른 상태와 함께 쓰지 않습니다",
            describe(node)
        )
    });
    Ok(set)
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |n| {
        n.has_attribute("data-snapshot") && n.attribute("transform").is_some_and(is_translate)
    });
    let mut snapshots: BTreeMap<&str, Snapshot<'_, '_>> = BTreeMap::new();
    let mut grids = BTreeSet::new();
    for group in tagged(doc, "data-snapshot") {
        let side = attr(group, "data-snapshot")?;
        let grid = number(group, "data-grid")?;
        grids.insert(grid.to_bits());
        if snapshots
            .insert(side, read_snapshot(group, grid, out)?)
            .is_some()
        {
            out.push(format!("스냅숏 중복: {side}"));
        }
    }
    out.require(grids.len() == 1, || {
        "두 스냅숏은 같은 data-grid를 씁니다".into()
    });
    let (Some(before), Some(after)) = (snapshots.get("before"), snapshots.get("after")) else {
        return Err("before·after 스냅숏(g data-snapshot)이 각각 필요합니다".into());
    };
    out.require(snapshots.len() == 2, || {
        "스냅숏은 before·after 둘뿐입니다".into()
    });
    for (side, snap) in [("before", before), ("after", after)] {
        out.require(!snap.components.is_empty(), || {
            format!("{side} 스냅숏에 구성요소가 없습니다")
        });
    }
    out.require(
        !(before.relationships.is_empty() && after.relationships.is_empty()),
        || "관계가 하나 이상 필요합니다".into(),
    );
    let mut derived = BTreeSet::new();
    compare(
        &before.components,
        &after.components,
        true,
        &mut derived,
        out,
    );
    compare(
        &before.relationships,
        &after.relationships,
        false,
        &mut derived,
        out,
    );
    let mut listed = BTreeSet::new();
    let items = tagged(doc, "data-change");
    out.require(!items.is_empty(), || {
        "변경 목록 항목(text data-change)이 필요합니다".into()
    });
    for item in items {
        let change = attr(item, "data-change")?;
        let target = attr(item, "data-target")?;
        out.require(
            listed.insert((target.to_owned(), change.to_owned())),
            || format!("{}: 목록 항목 중복", describe(item)),
        );
        let word = WORDS.iter().find(|(k, _)| *k == change).map(|(_, w)| *w);
        out.require(word.is_some_and(|w| text(item).starts_with(w)), || {
            format!("{}: 항목은 변경어({change})로 시작합니다", describe(item))
        });
    }
    let missing: Vec<_> = derived.difference(&listed).collect();
    let extra: Vec<_> = listed.difference(&derived).collect();
    out.require(missing.is_empty() && extra.is_empty(), || {
        format!("변경 목록이 상태에서 유도한 변경과 다릅니다. 누락 {missing:?}, 초과 {extra:?}")
    });
    // 같은 대상은 두 스냅숏에 모두 나오므로 포컬은 ID로 센다.
    let focal: BTreeSet<&str> = snapshots
        .values()
        .flat_map(|s| s.components.iter().chain(s.relationships.iter()))
        .filter(|(_, o)| super::is_focal(o.node))
        .map(|(id, _)| *id)
        .collect();
    out.require(focal.len() <= 1, || {
        format!("편집 초점은 한 대상만 강조합니다: {focal:?}")
    });
    Ok(())
}

fn read_snapshot<'a, 'input>(
    group: Node<'a, 'input>,
    grid: f64,
    out: &mut Findings,
) -> Result<Snapshot<'a, 'input>, String> {
    let mut snap = Snapshot::default();
    let aligned = |v: f64| near((v / grid).round() * grid, v, 1e-6);
    for node in tagged_in(group, "data-kind") {
        let id = attr(node, "data-object-id")?;
        match attr(node, "data-kind")? {
            "component" => {
                let rect = bounds(node)?;
                out.require(
                    [rect.left, rect.top, rect.width, rect.height]
                        .into_iter()
                        .all(aligned),
                    || format!("{}: 구성요소 경계는 격자 {grid}에 맞춥니다", describe(node)),
                );
                let status = statuses(
                    node,
                    &["unchanged", "added", "removed", "changed", "moved"],
                    out,
                )?;
                let object = Object {
                    node,
                    status,
                    signature: attr(node, "data-signature")?,
                    rect,
                    ends: ("", ""),
                };
                out.require(snap.components.insert(id, object).is_none(), || {
                    format!("구성요소 ID 중복: {id}")
                });
            }
            "relationship" => {
                let status = statuses(node, &["unchanged", "added", "removed", "rewired"], out)?;
                let ends = (attr(node, "data-from")?, attr(node, "data-to")?);
                let object = Object {
                    node,
                    status,
                    signature: "",
                    rect: Rect {
                        left: 0.0,
                        top: 0.0,
                        width: 0.0,
                        height: 0.0,
                    },
                    ends,
                };
                out.require(snap.relationships.insert(id, object).is_none(), || {
                    format!("관계 ID 중복: {id}")
                });
            }
            other => out.push(format!(
                "{}: data-kind는 component·relationship ({other})",
                describe(node)
            )),
        }
    }
    for relation in snap.relationships.values() {
        let (Some(from), Some(to)) = (
            snap.components.get(relation.ends.0),
            snap.components.get(relation.ends.1),
        ) else {
            out.push(format!(
                "{}: 관계 끝점은 같은 스냅숏의 구성요소",
                describe(relation.node)
            ));
            continue;
        };
        let points: Vec<Point> = path(relation.node, "LHVQC")?
            .iter()
            .map(|s| s.end)
            .collect();
        out.require(
            from.rect.on_border(points[0], END_GAP)
                && to.rect.on_border(points[points.len() - 1], END_GAP),
            || {
                format!(
                    "{}: 관계선은 출발·도착 구성요소 경계에서 시작·끝납니다",
                    describe(relation.node)
                )
            },
        );
    }
    for drawn in group.descendants().filter(|n| n.has_tag_name("path")) {
        let inside = drawn
            .ancestors()
            .skip(1)
            .any(|a| a.attribute("data-kind") == Some("component"));
        out.require(
            inside || drawn.attribute("data-kind") == Some("relationship"),
            || {
                format!(
                    "{}: 스냅숏의 선은 관계 메타데이터(data-kind=\"relationship\")를 가집니다",
                    describe(drawn)
                )
            },
        );
    }
    Ok(snap)
}

/// 두 스냅숏의 같은 ID를 대조해 상태 선언을 확인하고 (대상, 변경어) 집합에 더한다.
fn compare(
    before: &BTreeMap<&str, Object<'_, '_>>,
    after: &BTreeMap<&str, Object<'_, '_>>,
    component: bool,
    derived: &mut BTreeSet<(String, String)>,
    out: &mut Findings,
) {
    let ids: BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
    for id in ids {
        let expected: BTreeSet<&str> = match (before.get(id), after.get(id)) {
            (Some(old), None) => {
                out.require(old.status == BTreeSet::from(["removed"]), || {
                    format!("{}: 뒤에 없는 {id}는 removed", describe(old.node))
                });
                BTreeSet::from(["removed"])
            }
            (None, Some(new)) => {
                out.require(new.status == BTreeSet::from(["added"]), || {
                    format!("{}: 앞에 없는 {id}는 added", describe(new.node))
                });
                BTreeSet::from(["added"])
            }
            (Some(old), Some(new)) => {
                let mut changes = BTreeSet::new();
                if component {
                    let resized = !near(old.rect.width, new.rect.width, EPS)
                        || !near(old.rect.height, new.rect.height, EPS);
                    if old.signature != new.signature || resized {
                        changes.insert("changed");
                    }
                    if !near(old.rect.left, new.rect.left, EPS)
                        || !near(old.rect.top, new.rect.top, EPS)
                    {
                        changes.insert("moved");
                    }
                } else if old.ends != new.ends {
                    changes.insert("rewired");
                }
                if changes.is_empty() {
                    changes.insert("unchanged");
                }
                for (side, object) in [("before", old), ("after", new)] {
                    out.require(object.status == changes, || {
                        format!(
                            "{}: {side}의 {id} 상태는 서명·위치·크기·끝점 비교로 {changes:?}",
                            describe(object.node)
                        )
                    });
                }
                changes
            }
            (None, None) => continue,
        };
        derived.extend(
            expected
                .into_iter()
                .filter(|s| *s != "unchanged")
                .map(|s| (id.to_owned(), s.to_owned())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("architecture-delta");
    }

    #[test]
    fn undeclared_or_mislisted_changes_fail() {
        let kind = "architecture-delta";
        rejects(
            kind,
            kind,
            "data-change=\"added\" data-target=\"cache\"",
            "data-change=\"moved\" data-target=\"cache\"",
            "변경 목록",
        );
        rejects(
            kind,
            kind,
            "data-signature=\"auth:v2\"",
            "data-signature=\"auth:v1\"",
            "상태는",
        );
        rejects(
            kind,
            kind,
            "data-grid=\"8\"",
            "data-grid=\"7\"",
            "같은 data-grid",
        );
        rejects(
            kind,
            kind,
            "transform=\"translate(40 180)\"",
            "transform=\"scale(1)\"",
            "transform",
        );
        rejects(
            kind,
            "architecture-delta-boundary",
            ">변경 · ",
            ">수정 · ",
            "변경어",
        );
    }
}
