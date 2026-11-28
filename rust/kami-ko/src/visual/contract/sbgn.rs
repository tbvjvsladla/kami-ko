//! sbgn: 종과 공정의 이분 그래프, 구획, 호 종류(상류 `scripts/verify-sbgn.py`의 구조 판정).
//!
//! 상류의 호 교차·접촉 표본 검사는 옮기지 않았다. 교차는 실물 검수에서 본다.
use super::{
    EPS, Findings, Rect, attr, bounds, describe, focal_limit, forbid_transform, path, tagged,
};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

/// 종 glyph 종류. 공정과 이어지는 쪽이다.
const ENTITIES: [&str; 2] = ["macromolecule", "source-sink"];
/// 호 끝이 glyph 둘레에서 벗어날 수 있는 거리.
const END_GAP: f64 = 2.0;
/// 포컬 glyph 상한(상류 규칙).
const FOCAL_LIMIT: usize = 2;

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Entity,
    Process,
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let mut compartments: BTreeMap<&str, Rect> = BTreeMap::new();
    let mut glyphs: BTreeMap<&str, (Glyph, Rect, Node<'_, '_>)> = BTreeMap::new();
    let mut members = Vec::new();
    for node in tagged(doc, "data-kind")
        .into_iter()
        .filter(|n| n.has_tag_name("g"))
    {
        let kind = attr(node, "data-kind")?;
        let rect = bounds(node)?;
        let (id, glyph) = match kind {
            "compartment" => {
                let id = attr(node, "data-compartment")?;
                out.require(compartments.insert(id, rect).is_none(), || {
                    format!("구획 중복: {id}")
                });
                continue;
            }
            "process" => (attr(node, "data-process-id")?, Glyph::Process),
            k if ENTITIES.contains(&k) => (attr(node, "data-entity-id")?, Glyph::Entity),
            _ => {
                out.push(format!("{}: 알 수 없는 glyph 종류 {kind}", describe(node)));
                continue;
            }
        };
        out.require(glyphs.insert(id, (glyph, rect, node)).is_none(), || {
            format!("glyph ID 중복: {id}")
        });
        if kind == "macromolecule" {
            members.push((node, rect));
        }
    }
    for (node, rect) in members {
        match compartments.get(attr(node, "data-compartment")?) {
            Some(area) => out.require(rect.within(area, 0.0), || {
                format!("{}: 종은 자기 구획 안에 둡니다", describe(node))
            }),
            None => out.push(format!("{}: 선언되지 않은 구획", describe(node))),
        }
    }
    let arcs: Vec<Node<'_, '_>> = tagged(doc, "data-from")
        .into_iter()
        .filter(|n| n.has_tag_name("path"))
        .collect();
    out.require(!arcs.is_empty(), || {
        "호(path data-kind·data-from·data-to)가 필요합니다".into()
    });
    for arc in &arcs {
        check_arc(*arc, &glyphs, out)?;
    }
    for node in doc.descendants().filter(|n| {
        matches!(
            n.tag_name().name(),
            "path" | "line" | "polyline" | "polygon"
        )
    }) {
        let exempt = node.ancestors().any(|a| {
            a.has_tag_name("defs")
                || a.attribute("data-role") == Some("legend")
                || (a.has_tag_name("g") && a.has_attribute("data-kind"))
        });
        out.require(exempt || node.has_attribute("data-from"), || {
            format!("{}: 지도 안의 선은 선언한 호이거나 범례(g data-role=\"legend\") 안에 있어야 합니다", describe(node))
        });
    }
    let nodes: Vec<Node<'_, '_>> = glyphs.values().map(|g| g.2).collect();
    focal_limit(&nodes, FOCAL_LIMIT, "glyph", out);
    Ok(())
}

fn check_arc(
    arc: Node<'_, '_>,
    glyphs: &BTreeMap<&str, (Glyph, Rect, Node<'_, '_>)>,
    out: &mut Findings,
) -> Result<(), String> {
    let kind = attr(arc, "data-kind")?;
    let (Some(from), Some(to)) = (
        glyphs.get(attr(arc, "data-from")?),
        glyphs.get(attr(arc, "data-to")?),
    ) else {
        out.push(format!("{}: 호 끝점 glyph가 없습니다", describe(arc)));
        return Ok(());
    };
    let (ends, markers) = match kind {
        "consumption" => ((Glyph::Entity, Glyph::Process), (false, false)),
        "modulation" => ((Glyph::Entity, Glyph::Process), (false, true)),
        "production" => ((Glyph::Process, Glyph::Entity), (false, true)),
        "reversible" => ((from.0, to.0), (true, true)),
        _ => {
            out.push(format!(
                "{}: 호 종류는 consumption·production·reversible·modulation",
                describe(arc)
            ));
            return Ok(());
        }
    };
    out.require((from.0, to.0) == ends && from.0 != to.0, || {
        format!("{}: {kind} 호는 종과 공정을 잇습니다(consumption·modulation은 종→공정, production은 공정→종)", describe(arc))
    });
    let has = |key: &str| arc.has_attribute(key);
    out.require((has("marker-start"), has("marker-end")) == markers, || {
        format!(
            "{}: {kind} 호의 머리 표지가 규칙과 다릅니다(회색조에서도 종류가 읽혀야 합니다)",
            describe(arc)
        )
    });
    let steps = path(arc, "LHV")?;
    let (start, end) = (steps[0].end, steps[steps.len() - 1].end);
    out.require(
        from.1.on_border(start, END_GAP) && to.1.on_border(end, END_GAP + EPS),
        || {
            format!(
                "{}: 호는 출발 glyph 변에서 시작해 도착 glyph 변에서 끝납니다",
                describe(arc)
            )
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("sbgn");
    }

    #[test]
    fn broken_arcs_fail() {
        rejects(
            "sbgn",
            "sbgn",
            "data-kind=\"production\" data-from=\"p1\" data-to=\"b\"",
            "data-kind=\"production\" data-from=\"a\" data-to=\"p1\"",
            "종과 공정을",
        );
        rejects(
            "sbgn",
            "sbgn",
            "data-kind=\"consumption\"",
            "data-kind=\"inhibition\"",
            "호 종류",
        );
        rejects(
            "sbgn",
            "sbgn",
            "data-from=\"p1\"",
            "data-from=\"zz\"",
            "glyph가 없습니다",
        );
        rejects(
            "sbgn",
            "sbgn-boundary",
            "data-kind=\"modulation\" data-from=\"e\" data-to=\"p2\"",
            "data-kind=\"consumption\" data-from=\"e\" data-to=\"p2\"",
            "머리 표지",
        );
        rejects(
            "sbgn",
            "sbgn",
            "<g data-role=\"legend\"",
            "<g data-role=\"key\"",
            "범례",
        );
    }
}
