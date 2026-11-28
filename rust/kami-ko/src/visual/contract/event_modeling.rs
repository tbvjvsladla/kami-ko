//! event-modeling: 단계별 명령→이벤트→읽기 모델(상류 `scripts/verify-event-modeling.py`).
use super::{
    Findings, Rect, attr, describe, first_rect, forbid_transform, index, near, path, tagged,
    tagged_in, text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 위→아래 고정 레인 순서.
const KINDS: [&str; 3] = ["command", "event", "read-model"];
/// 관계와 그 (출발 종류, 도착 종류).
const RELATIONS: [(&str, &str, &str); 2] = [
    ("emits", "command", "event"),
    ("projects", "event", "read-model"),
];
/// 화살표 끝이 도착 상자 앞에서 멈출 수 있는 거리(화살촉 몫).
const HEAD_GAP: f64 = 12.0;
/// 화살표 시작점이 출발 상자 둘레에서 벗어날 수 있는 거리.
const START_GAP: f64 = 2.0;

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let lanes: BTreeSet<&str> = tagged(doc, "data-event-lane")
        .iter()
        .filter_map(|n| n.attribute("data-event-lane"))
        .collect();
    out.require(KINDS.iter().all(|k| lanes.contains(k)), || {
        "레인 제목 command·event·read-model 셋을 모두 표시합니다".into()
    });
    let mut stages: Vec<(usize, Node<'_, '_>)> = Vec::new();
    for stage in tagged(doc, "data-event-stage") {
        stages.push((index(stage, "data-stage-order")?, stage));
    }
    if stages.is_empty() {
        return Err("단계(g data-event-stage)가 필요합니다".into());
    }
    stages.sort_by_key(|s| s.0);
    let orders: Vec<usize> = stages.iter().map(|s| s.0).collect();
    out.require(orders == (1..=stages.len()).collect::<Vec<_>>(), || {
        format!("data-stage-order는 1..{}: {orders:?}", stages.len())
    });
    let mut ids = BTreeSet::new();
    let mut lane_tops: BTreeMap<&str, f64> = BTreeMap::new();
    let mut previous_x = f64::MIN;
    for (_, stage) in &stages {
        let mut nodes: BTreeMap<&str, (&str, Rect)> = BTreeMap::new();
        let mut kinds: BTreeMap<&str, Rect> = BTreeMap::new();
        for node in tagged_in(*stage, "data-event-kind") {
            let kind = attr(node, "data-event-kind")?;
            let id = attr(node, "data-event-id")?;
            out.require(KINDS.contains(&kind), || {
                format!("{}: 알 수 없는 종류 {kind}", describe(node))
            });
            out.require(ids.insert(id), || format!("data-event-id 중복: {id}"));
            out.require(text(node).contains(id), || {
                format!("{}: 노드 안에 ID {id}를 인쇄합니다", describe(node))
            });
            let rect = first_rect(node)?;
            out.require(kinds.insert(kind, rect).is_none(), || {
                format!("{}: 단계마다 {kind}는 하나", describe(*stage))
            });
            nodes.insert(id, (kind, rect));
            let top = *lane_tops.entry(kind).or_insert(rect.top);
            out.require(near(top, rect.top, 0.5), || {
                format!("{}: 같은 종류는 한 레인(같은 y)에 둡니다", describe(node))
            });
        }
        out.require(KINDS.iter().all(|k| kinds.contains_key(k)), || {
            format!(
                "{}: 명령·이벤트·읽기 모델이 하나씩 필요합니다",
                describe(*stage)
            )
        });
        if let Some(command) = kinds.get("command") {
            out.require(command.left > previous_x, || {
                format!("{}: 단계는 순서대로 왼쪽→오른쪽", describe(*stage))
            });
            previous_x = command.left;
        }
        check_relations(*stage, &nodes, out)?;
    }
    let tops: Vec<f64> = KINDS
        .iter()
        .filter_map(|k| lane_tops.get(k))
        .copied()
        .collect();
    out.require(
        tops.len() == 3 && tops.windows(2).all(|w| w[0] < w[1]),
        || "레인은 위에서부터 명령·이벤트·읽기 모델".into(),
    );
    Ok(())
}

fn check_relations(
    stage: Node<'_, '_>,
    nodes: &BTreeMap<&str, (&str, Rect)>,
    out: &mut Findings,
) -> Result<(), String> {
    for (relation, from_kind, to_kind) in RELATIONS {
        let links: Vec<Node<'_, '_>> = tagged_in(stage, "data-event-rel")
            .into_iter()
            .filter(|n| n.attribute("data-event-rel") == Some(relation))
            .collect();
        let missing: Vec<Node<'_, '_>> = tagged_in(stage, "data-event-missing")
            .into_iter()
            .filter(|n| n.attribute("data-event-missing") == Some(relation))
            .collect();
        let declared = links.len() == 1 && missing.is_empty()
            || links.is_empty() && missing.len() == 1 && !text(missing[0]).is_empty();
        out.require(declared, || {
            format!("{}: {relation} 연결 하나 또는 모르는 연결을 밝힌 data-event-missing 글자 하나가 필요합니다", describe(stage))
        });
        for link in links {
            let ends = (
                nodes.get(attr(link, "data-from")?),
                nodes.get(attr(link, "data-to")?),
            );
            let (Some((fk, from)), Some((tk, to))) = ends else {
                out.push(format!(
                    "{}: 끝점은 같은 단계의 노드여야 합니다",
                    describe(link)
                ));
                continue;
            };
            out.require(*fk == from_kind && *tk == to_kind, || {
                format!("{}: {relation}는 {from_kind}→{to_kind}", describe(link))
            });
            let steps = path(link, "LHV")?;
            let (start, end) = (steps[0].end, steps[steps.len() - 1].end);
            out.require(
                from.on_border(start, START_GAP)
                    && to.on_border(end, HEAD_GAP)
                    && !to.contains(end, -1.0),
                || {
                    format!(
                        "{}: 화살표는 출발 노드 변에서 도착 노드 변으로",
                        describe(link)
                    )
                },
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("event-modeling");
    }

    #[test]
    fn broken_roles_and_links_fail() {
        rejects(
            "event-modeling",
            "event-modeling",
            "data-event-rel=\"emits\" data-from=\"C1\" data-to=\"E1\"",
            "data-event-rel=\"emits\" data-from=\"E1\" data-to=\"C1\"",
            "command→event",
        );
        rejects(
            "event-modeling",
            "event-modeling",
            "data-stage-order=\"2\"",
            "data-stage-order=\"3\"",
            "data-stage-order",
        );
        rejects(
            "event-modeling",
            "event-modeling",
            "data-event-kind=\"event\" data-event-id=\"E2\"",
            "data-event-kind=\"command\" data-event-id=\"E2\"",
            "하나",
        );
        rejects(
            "event-modeling",
            "event-modeling-boundary",
            "data-event-missing=\"projects\"",
            "data-event-missing=\"other\"",
            "projects 연결",
        );
        rejects("event-modeling", "event-modeling", ">C1 ", ">", "ID C1");
    }
}
