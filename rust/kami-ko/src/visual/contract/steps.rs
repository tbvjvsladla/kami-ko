//! steps: 하나의 연속 수평 레일을 같은 폭 구간으로 나눈 순서 단계(상류 `scripts/verify-steps.py`).
use super::{
    ACCENT, EPS, Findings, Rect, attr, describe, fill, forbid_transform, index, is_focal, near,
    number, tagged, text, view_box,
};
use roxmltree::{Document, Node};
use std::collections::BTreeSet;

/// 상류 의미 문법의 단계 수. 두 단계는 비교이고 여덟 단계 이상은 나눠 그린다.
const MIN_STEPS: usize = 3;
const MAX_STEPS: usize = 7;

struct Step<'a, 'input> {
    node: Node<'a, 'input>,
    order: usize,
    rail: Rect,
    rail_node: Node<'a, 'input>,
    medallion: Node<'a, 'input>,
    center: (f64, f64),
    radius: f64,
}

fn role<'a, 'input>(group: Node<'a, 'input>, name: &str) -> Result<Node<'a, 'input>, String> {
    let found: Vec<Node<'a, 'input>> = group
        .descendants()
        .filter(|n| n.attribute("data-role") == Some(name))
        .collect();
    match found.as_slice() {
        [one] => Ok(*one),
        _ => Err(format!(
            "{}: data-role=\"{name}\" 요소가 하나 필요합니다({}개)",
            describe(group),
            found.len()
        )),
    }
}

fn anchored_middle(node: Node<'_, '_>) -> bool {
    node.ancestors().find_map(|n| n.attribute("text-anchor")) == Some("middle")
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let groups = tagged(doc, "data-step");
    if !(MIN_STEPS..=MAX_STEPS).contains(&groups.len()) {
        return Err(format!(
            "단계는 {MIN_STEPS}~{MAX_STEPS}개입니다: {}개. 더 많으면 나눠 그립니다",
            groups.len()
        ));
    }
    let mut names = BTreeSet::new();
    let mut steps = Vec::new();
    for group in &groups {
        let name = attr(*group, "data-step")?;
        out.require(names.insert(name), || format!("data-step 중복: {name}"));
        let rail_node = role(*group, "rail")?;
        let medallion = role(*group, "medallion")?;
        let numeral = role(*group, "number")?;
        out.require(!text(role(*group, "title")?).is_empty(), || {
            format!("{}: 단계 제목이 비었습니다", describe(*group))
        });
        let order = index(*group, "data-index")?;
        let center = (number(medallion, "cx")?, number(medallion, "cy")?);
        out.require(text(numeral) == format!("{order:02}"), || {
            format!("{}: 번호는 두 자리 `{order:02}`", describe(numeral))
        });
        out.require(
            near(number(numeral, "x")?, center.0, EPS) && anchored_middle(numeral),
            || {
                format!(
                    "{}: 번호는 메달 중심 x에 가운데 정렬합니다",
                    describe(numeral)
                )
            },
        );
        steps.push(Step {
            node: *group,
            order,
            rail: Rect::of(rail_node)?,
            rail_node,
            medallion,
            center,
            radius: number(medallion, "r")?,
        });
    }
    steps.sort_by(|a, b| a.rail.left.total_cmp(&b.rail.left));
    let orders: Vec<usize> = steps.iter().map(|s| s.order).collect();
    let expected: Vec<usize> = (1..=steps.len()).collect();
    out.require(orders == expected, || {
        format!(
            "data-index는 왼쪽부터 1..{}이어야 합니다: {orders:?}",
            steps.len()
        )
    });
    let first = &steps[0];
    let frame = view_box(doc)?;
    for pair in steps.windows(2) {
        out.require(near(pair[0].rail.right(), pair[1].rail.left, EPS), || {
            format!(
                "{}: 레일 구간이 끊기거나 겹칩니다. 하나의 연속 레일이어야 합니다",
                describe(pair[1].rail_node)
            )
        });
    }
    for s in &steps {
        out.require(
            near(s.rail.top, first.rail.top, EPS)
                && near(s.rail.height, first.rail.height, EPS)
                && near(s.rail.width, first.rail.width, EPS),
            || {
                format!(
                    "{}: 레일 구간은 같은 y·폭·높이입니다. 간격은 순서이지 시간이 아닙니다",
                    describe(s.rail_node)
                )
            },
        );
        out.require(
            near(s.center.0, s.rail.center().0, EPS) && near(s.radius, first.radius, EPS),
            || {
                format!(
                    "{}: 메달은 구간 중심에 같은 반지름으로 둡니다",
                    describe(s.medallion)
                )
            },
        );
        let disc = Rect {
            left: s.center.0 - s.radius,
            top: s.center.1 - s.radius,
            width: 2.0 * s.radius,
            height: 2.0 * s.radius,
        };
        out.require(
            s.rail.within(&frame, 0.0) && disc.within(&frame, 0.0),
            || format!("{}: viewBox 밖", describe(s.node)),
        );
    }
    let focal: Vec<&Step<'_, '_>> = steps.iter().filter(|s| is_focal(s.node)).collect();
    out.require(focal.len() == 1, || {
        format!("포컬 단계는 정확히 1개입니다: {}개", focal.len())
    });
    for s in &steps {
        let accented = fill(s.medallion)?.0 == ACCENT && fill(s.rail_node)?.0 == ACCENT;
        let any_accent = fill(s.medallion)?.0 == ACCENT || fill(s.rail_node)?.0 == ACCENT;
        if is_focal(s.node) {
            out.require(accented, || {
                format!(
                    "{}: 포컬 단계의 레일 구간과 메달은 함께 강조합니다",
                    describe(s.node)
                )
            });
        } else {
            out.require(!any_accent, || {
                format!("{}: 포컬이 아닌 단계에 강조색", describe(s.node))
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("steps");
    }

    #[test]
    fn broken_rails_and_numbers_fail() {
        rejects(
            "steps",
            "steps",
            "data-index=\"2\"",
            "data-index=\"3\"",
            "data-index",
        );
        rejects("steps", "steps", ">02<", ">2<", "두 자리");
        rejects(
            "steps",
            "steps",
            "data-role=\"rail\" x=\"300\"",
            "data-role=\"rail\" x=\"304\"",
            "연속 레일",
        );
        rejects(
            "steps",
            "steps",
            "data-focal=\"true\"",
            "data-focal=\"false\"",
            "정확히 1개",
        );
        rejects(
            "steps",
            "steps-boundary",
            "data-step=\"s3\"",
            "data-step=\"s1\"",
            "중복",
        );
    }
}
