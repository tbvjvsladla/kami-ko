//! git-graph: 브랜치 레인 위 커밋과 분기·병합 연결(상류 `scripts/verify-git-graph.py`의 핵심 판정).
use super::{
    EPS, Findings, Point, Rect, attr, describe, focal_limit, forbid_transform, index, near,
    near_point, number, path, tagged, view_box,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 레인 사이 최소 여유(커밋 지름에 더한다). 레인이 붙으면 분기선이 커밋과 겹쳐 보인다.
const LANE_GAP: f64 = 8.0;
/// 포컬 커밋 상한(상류 규칙). 분기 시작과 병합 같은 한 쌍까지만 강조한다.
const FOCAL_LIMIT: usize = 2;

struct Commit<'a, 'input> {
    node: Node<'a, 'input>,
    lane: &'a str,
    column: usize,
    center: Point,
    merge: bool,
}

/// 축에 평행한 선분. 수평이면 `fixed`가 y, 수직이면 x다.
struct Segment {
    link: usize,
    horizontal: bool,
    fixed: f64,
    low: f64,
    high: f64,
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let grid = tagged(doc, "data-git-graph");
    let [grid] = grid.as_slice() else {
        return Err("data-git-graph 요소(열 원점·피치 선언)가 하나 필요합니다".into());
    };
    let origin = number(*grid, "data-column-origin")?;
    let pitch = number(*grid, "data-column-pitch")?;
    let frame = view_box(doc)?;
    let mut lanes: BTreeMap<&str, f64> = BTreeMap::new();
    let mut strokes = BTreeSet::new();
    for line in tagged(doc, "data-y") {
        let name = attr(line, "data-lane")?;
        let y = number(line, "data-y")?;
        out.require(lanes.insert(name, y).is_none(), || {
            format!("레인 중복: {name}")
        });
        out.require(
            near(number(line, "y1")?, y, EPS) && near(number(line, "y2")?, y, EPS),
            || format!("{}: 레인 선은 data-y 높이의 수평선입니다", describe(line)),
        );
        out.require(frame.contains((frame.left, y), 0.0), || {
            format!("{}: 레인이 viewBox 밖", describe(line))
        });
        strokes.insert(line.attribute("stroke").unwrap_or_default());
    }
    if lanes.is_empty() {
        return Err("레인(line data-lane·data-y)이 필요합니다".into());
    }
    out.require(strokes.len() == 1, || {
        "레인마다 다른 색을 쓰지 않습니다. 레인 이름이 정체를 나릅니다".into()
    });
    let mut commits: BTreeMap<&str, Commit<'_, '_>> = BTreeMap::new();
    let mut slots = BTreeSet::new();
    let mut radius: f64 = 0.0;
    for node in tagged(doc, "data-commit")
        .into_iter()
        .filter(|n| n.has_tag_name("circle"))
    {
        let id = attr(node, "data-commit")?;
        let lane = attr(node, "data-lane")?;
        let column = index(node, "data-column")?;
        let center = (number(node, "cx")?, number(node, "cy")?);
        radius = radius.max(number(node, "r")?);
        match lanes.get(lane) {
            Some(y) => out.require(near(center.1, *y, EPS), || {
                format!("{}: 커밋 cy는 레인 data-y", describe(node))
            }),
            None => out.push(format!("{}: 선언되지 않은 레인 {lane}", describe(node))),
        }
        let x = origin + column as f64 * pitch;
        out.require(near(center.0, x, EPS), || {
            format!("{}: 커밋 cx는 원점+열×피치 = {x}", describe(node))
        });
        out.require(slots.insert((lane, column)), || {
            format!("{}: 같은 레인·열에 커밋 둘", describe(node))
        });
        let merge = node.attribute("data-kind") == Some("merge");
        if commits
            .insert(
                id,
                Commit {
                    node,
                    lane,
                    column,
                    center,
                    merge,
                },
            )
            .is_some()
        {
            out.push(format!("커밋 ID 중복: {id}"));
        }
    }
    if commits.is_empty() {
        return Err("커밋(circle data-commit)이 필요합니다".into());
    }
    let mut ys: Vec<f64> = lanes.values().copied().collect();
    ys.sort_by(f64::total_cmp);
    for pair in ys.windows(2) {
        out.require(pair[1] - pair[0] >= 2.0 * radius + LANE_GAP, || {
            "레인 간격이 커밋 지름+여유보다 좁습니다".into()
        });
    }
    let segments = check_links(doc, &commits, out)?;
    for (i, a) in segments.iter().enumerate() {
        for b in &segments[i + 1..] {
            let shared = a.link != b.link
                && a.horizontal == b.horizontal
                && near(a.fixed, b.fixed, EPS)
                && a.high.min(b.high) - a.low.max(b.low) > EPS;
            out.require(!shared, || "두 연결선이 같은 선분을 공유합니다".into());
        }
    }
    for tag in tagged(doc, "data-tag") {
        let target = attr(tag, "data-commit")?;
        let Some(commit) = commits.get(target) else {
            out.push(format!("{}: 없는 커밋 {target}의 태그", describe(tag)));
            continue;
        };
        out.require(
            near(number(tag, "x")?, commit.center.0, EPS)
                && number(tag, "y")? < commit.center.1 - radius,
            || format!("{}: 태그는 해당 커밋 바로 위에 둡니다", describe(tag)),
        );
    }
    let circles: Vec<Node<'_, '_>> = commits.values().map(|c| c.node).collect();
    focal_limit(&circles, FOCAL_LIMIT, "커밋", out);
    Ok(())
}

fn check_links(
    doc: &Document<'_>,
    commits: &BTreeMap<&str, Commit<'_, '_>>,
    out: &mut Findings,
) -> Result<Vec<Segment>, String> {
    let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut segments = Vec::new();
    let links: Vec<Node<'_, '_>> = tagged(doc, "data-from")
        .into_iter()
        .filter(|n| n.has_tag_name("path"))
        .collect();
    for (link, node) in links.iter().enumerate() {
        let (from, to) = (attr(*node, "data-from")?, attr(*node, "data-to")?);
        let (Some(parent), Some(child)) = (commits.get(from), commits.get(to)) else {
            out.push(format!("{}: 연결 끝점 커밋이 없습니다", describe(*node)));
            continue;
        };
        parents.entry(to).or_default().push(from);
        out.require(parent.column < child.column, || {
            format!("{}: 부모 열이 자식 열보다 앞서야 합니다", describe(*node))
        });
        let points: Vec<Point> = path(*node, "HVL")?.iter().map(|s| s.end).collect();
        let (start, end) = (points[0], points[points.len() - 1]);
        out.require(
            near_point(start, parent.center, EPS) && near_point(end, child.center, EPS),
            || {
                format!(
                    "{}: 연결은 부모 커밋 중심에서 자식 커밋 중심으로",
                    describe(*node)
                )
            },
        );
        out.require(points.windows(2).all(|w| w[1].0 >= w[0].0 - EPS), || {
            format!("{}: 연결선이 시간 역방향", describe(*node))
        });
        let expected: Vec<Point> = if parent.lane == child.lane {
            vec![parent.center, child.center]
        } else if child.merge {
            vec![
                parent.center,
                (child.center.0, parent.center.1),
                child.center,
            ]
        } else {
            vec![
                parent.center,
                (parent.center.0, child.center.1),
                child.center,
            ]
        };
        let corners: Vec<Point> = points
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, p)| {
                *i == 0 || *i == points.len() - 1 || !collinear(points[i - 1], *p, points[i + 1])
            })
            .map(|(_, p)| p)
            .collect();
        let shaped = corners.len() == expected.len()
            && corners
                .iter()
                .zip(&expected)
                .all(|(a, b)| near_point(*a, *b, EPS));
        out.require(shaped, || {
            format!(
                "{}: 같은 레인은 수평, 분기는 수직→수평, 병합은 수평→수직으로 꺾습니다",
                describe(*node)
            )
        });
        for w in corners.windows(2) {
            let horizontal = near(w[0].1, w[1].1, EPS);
            let (fixed, a, b) = if horizontal {
                (w[0].1, w[0].0, w[1].0)
            } else {
                (w[0].0, w[0].1, w[1].1)
            };
            segments.push(Segment {
                link,
                horizontal,
                fixed,
                low: a.min(b),
                high: a.max(b),
            });
            let Some(span) = Rect::bounding(&[w[0], w[1]]) else {
                continue;
            };
            for other in commits.values() {
                let p = other.center;
                let passes = !near_point(p, start, EPS)
                    && !near_point(p, end, EPS)
                    && span.contains(p, EPS)
                    && (if horizontal {
                        near(p.1, fixed, EPS)
                    } else {
                        near(p.0, fixed, EPS)
                    });
                out.require(!passes, || {
                    format!(
                        "{}: 연결선이 다른 커밋 {}을 지납니다",
                        describe(*node),
                        describe(other.node)
                    )
                });
            }
        }
    }
    for (id, commit) in commits {
        let incoming = parents.get(id).map_or(&[][..], Vec::as_slice);
        if commit.merge {
            let lanes: BTreeSet<&str> = incoming
                .iter()
                .filter_map(|p| commits.get(p))
                .map(|p| p.lane)
                .collect();
            out.require(incoming.len() == 2 && lanes.len() == 2, || {
                format!(
                    "{}: 병합 커밋은 서로 다른 레인의 부모 둘을 가집니다",
                    describe(commit.node)
                )
            });
        } else {
            out.require(incoming.len() <= 1, || {
                format!("{}: 병합이 아닌 커밋의 부모는 하나", describe(commit.node))
            });
        }
    }
    Ok(segments)
}

fn collinear(a: Point, b: Point, c: Point) -> bool {
    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() <= EPS
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("git-graph");
    }

    #[test]
    fn broken_history_fails() {
        rejects(
            "git-graph",
            "git-graph",
            "data-kind=\"merge\"",
            "",
            "부모는 하나",
        );
        rejects(
            "git-graph",
            "git-graph",
            "data-from=\"f2\" data-to=\"m1\"",
            "data-from=\"c2\" data-to=\"m1\"",
            "다른 레인",
        );
        rejects(
            "git-graph",
            "git-graph",
            "data-column=\"1\"",
            "data-column=\"2\"",
            "원점+열×피치",
        );
        rejects(
            "git-graph",
            "git-graph-boundary",
            "data-y=\"260\"",
            "data-y=\"250\"",
            "레인 data-y",
        );
        rejects(
            "git-graph",
            "git-graph",
            "data-tag=\"v1.0\" data-commit=\"m1\"",
            "data-tag=\"v1.0\" data-commit=\"zz\"",
            "없는 커밋",
        );
    }

    #[test]
    fn link_shapes_follow_branch_and_merge_grammar() {
        rejects(
            "git-graph",
            "git-graph",
            "d=\"M340 140V280H480\"",
            "d=\"M340 140H480V280\"",
            "분기는 수직",
        );
    }
}
