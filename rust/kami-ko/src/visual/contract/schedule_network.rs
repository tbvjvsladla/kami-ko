//! schedule-network: 작업-노드(AON) 임계 경로망. 상류 `scripts/verify-schedule-network.py`처럼 CPM을 정확 십진으로 다시 계산한다.
use super::{
    EPS, Findings, Rect, attr, describe, first_rect, forbid_transform, near, number, path, tagged,
    text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 기간의 소수 자릿수 한도(상류 계약). 10^6배 정수로 바꿔 부동소수 오차 없이 비교한다.
const SCALE: i64 = 1_000_000;
/// 화살표 끝이 도착 상자 왼쪽 변 앞에서 멈출 수 있는 거리(화살촉 몫).
const HEAD_GAP: f64 = 12.0;

/// `12`, `2.5` 같은 0 이상 십진수를 10^6배 정수로 읽는다.
fn fixed(raw: &str) -> Option<i64> {
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    if whole.is_empty()
        || whole.len() > 9
        || fraction.len() > 6
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let padded = format!("{fraction:0<6}");
    Some(whole.parse::<i64>().ok()? * SCALE + padded.parse::<i64>().ok()?)
}

/// 글자 안 마지막 십진수.
fn fixed_in(printed: &str) -> Option<i64> {
    printed
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .rfind(|t| !t.is_empty())
        .and_then(|t| fixed(t.trim_end_matches('.')))
}

fn show(value: i64) -> String {
    let (whole, fraction) = (value / SCALE, value % SCALE);
    if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{}", format!("{fraction:06}").trim_end_matches('0'))
    }
}

struct Task<'a, 'input> {
    node: Node<'a, 'input>,
    duration: i64,
    rect: Rect,
    critical: bool,
}

struct Link<'a, 'input> {
    node: Node<'a, 'input>,
    from: &'a str,
    to: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Timing {
    es: i64,
    ef: i64,
    ls: i64,
    lf: i64,
}

fn stroke(node: Node<'_, '_>) -> Result<f64, String> {
    if node.has_attribute("stroke-width") {
        number(node, "stroke-width")
    } else {
        Ok(1.0)
    }
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let roots = tagged(doc, "data-schedule-network");
    let [root] = roots.as_slice() else {
        return Err("data-schedule-network 요소가 하나 필요합니다".into());
    };
    attr(*root, "data-time-unit")?;
    let mut tasks: BTreeMap<&str, Task<'_, '_>> = BTreeMap::new();
    for node in tagged(doc, "data-task-id") {
        let id = attr(node, "data-task-id")?;
        let duration = fixed(attr(node, "data-duration")?).filter(|d| *d > 0).ok_or_else(|| {
            format!("{}: data-duration은 양의 십진수(소수 6자리 이하)입니다. 0기간 마일스톤은 다루지 않습니다", describe(node))
        })?;
        let task = Task {
            node,
            duration,
            rect: first_rect(node)?,
            critical: node.attribute("data-critical") == Some("true"),
        };
        if tasks.insert(id, task).is_some() {
            out.push(format!("작업 ID 중복: {id}"));
        }
    }
    if tasks.len() < 2 {
        return Err("작업(g data-task-id)이 둘 이상 필요합니다".into());
    }
    let mut links = Vec::new();
    let mut pairs = BTreeSet::new();
    for node in tagged(doc, "data-from") {
        let (from, to) = (attr(node, "data-from")?, attr(node, "data-to")?);
        if !(tasks.contains_key(from) && tasks.contains_key(to)) || from == to {
            out.push(format!(
                "{}: 연결 끝점이 서로 다른 작업이어야 합니다",
                describe(node)
            ));
            continue;
        }
        out.require(pairs.insert((from, to)), || {
            format!("연결 중복: {from}→{to}")
        });
        links.push(Link { node, from, to });
    }
    let order = topological(&tasks, &links)?;
    connected(&tasks, &links, out);
    let timing = schedule(&tasks, &links, &order);
    let finish = timing.values().map(|t| t.ef).max().unwrap_or(0);
    for (id, task) in &tasks {
        let t = timing[id];
        let float = t.ls - t.es;
        let critical = float == 0;
        out.require(task.critical == critical, || {
            format!(
                "작업 {id}: 여유 {}이므로 data-critical={critical}",
                show(float)
            )
        });
        for (field, expected) in [
            ("es", t.es),
            ("ef", t.ef),
            ("ls", t.ls),
            ("lf", t.lf),
            ("tf", float),
            ("duration", task.duration),
        ] {
            let printed = field_text(task.node, field)?;
            out.require(fixed_in(&printed) == Some(expected), || {
                format!("작업 {id}의 {field} 표기 `{printed}` ≠ {}", show(expected))
            });
        }
        let status = field_text(task.node, "status")?;
        let expected = if critical { "임계" } else { "여유" };
        out.require(status == expected, || {
            format!("작업 {id} 상태 표기는 `{expected}`")
        });
        out.require(
            field_text(task.node, "name")?.contains(attr(task.node, "data-task-name")?),
            || format!("작업 {id}: 이름 글자가 data-task-name과 다릅니다"),
        );
    }
    out.require(
        fixed(attr(*root, "data-project-duration")?) == Some(finish),
        || format!("data-project-duration은 최대 EF {}", show(finish)),
    );
    let summary: Vec<String> = doc
        .descendants()
        .filter(|n| n.attribute("data-schedule-summary") == Some("duration"))
        .map(text)
        .collect();
    out.require(
        summary.len() == 1 && summary.iter().all(|s| fixed_in(s) == Some(finish)),
        || {
            format!(
                "전체 기간 요약 글자(data-schedule-summary=\"duration\")는 {} 하나",
                show(finish)
            )
        },
    );
    check_links(&tasks, &links, &timing, out)?;
    check_ranks(&tasks, &links, &order, out)?;
    Ok(())
}

fn field_text(task: Node<'_, '_>, field: &str) -> Result<String, String> {
    let found: Vec<Node<'_, '_>> = task
        .descendants()
        .filter(|n| n.attribute("data-schedule-field") == Some(field))
        .collect();
    match found.as_slice() {
        [one] => Ok(text(*one)),
        _ => Err(format!(
            "{}: data-schedule-field=\"{field}\" 글자가 하나 필요합니다",
            describe(task)
        )),
    }
}

fn topological<'a>(
    tasks: &BTreeMap<&'a str, Task<'_, '_>>,
    links: &[Link<'a, '_>],
) -> Result<Vec<&'a str>, String> {
    let mut indegree: BTreeMap<&str, usize> = tasks.keys().map(|k| (*k, 0)).collect();
    for l in links {
        *indegree.entry(l.to).or_default() += 1;
    }
    let mut ready: Vec<&str> = indegree
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(k, _)| *k)
        .collect();
    let mut order = Vec::with_capacity(tasks.len());
    while let Some(id) = ready.pop() {
        order.push(id);
        for l in links.iter().filter(|l| l.from == id) {
            let d = indegree.entry(l.to).or_default();
            *d -= 1;
            if *d == 0 {
                ready.push(l.to);
            }
        }
    }
    if order.len() == tasks.len() {
        Ok(order)
    } else {
        Err("선후행 연결에 순환이 있습니다".into())
    }
}

fn connected(tasks: &BTreeMap<&str, Task<'_, '_>>, links: &[Link<'_, '_>], out: &mut Findings) {
    let Some(first) = tasks.keys().next() else {
        return;
    };
    let mut seen = BTreeSet::from([*first]);
    let mut stack = vec![*first];
    while let Some(id) = stack.pop() {
        for l in links {
            for (a, b) in [(l.from, l.to), (l.to, l.from)] {
                if a == id && seen.insert(b) {
                    stack.push(b);
                }
            }
        }
    }
    out.require(seen.len() == tasks.len(), || {
        "작업망이 하나로 연결되어 있지 않습니다. 따로 그립니다".into()
    });
}

fn schedule<'a>(
    tasks: &BTreeMap<&'a str, Task<'_, '_>>,
    links: &[Link<'a, '_>],
    order: &[&'a str],
) -> BTreeMap<&'a str, Timing> {
    let mut timing: BTreeMap<&str, Timing> = BTreeMap::new();
    for id in order {
        let es = links
            .iter()
            .filter(|l| l.to == *id)
            .filter_map(|l| timing.get(l.from))
            .map(|t| t.ef)
            .max()
            .unwrap_or(0);
        timing.insert(
            id,
            Timing {
                es,
                ef: es + tasks[id].duration,
                ..Timing::default()
            },
        );
    }
    let finish = timing.values().map(|t| t.ef).max().unwrap_or(0);
    for id in order.iter().rev() {
        let lf = links
            .iter()
            .filter(|l| l.from == *id)
            .filter_map(|l| timing.get(l.to))
            .map(|t| t.ls)
            .min()
            .unwrap_or(finish);
        let entry = timing.entry(id).or_default();
        entry.lf = lf;
        entry.ls = lf - tasks[id].duration;
    }
    timing
}

fn check_links(
    tasks: &BTreeMap<&str, Task<'_, '_>>,
    links: &[Link<'_, '_>],
    timing: &BTreeMap<&str, Timing>,
    out: &mut Findings,
) -> Result<(), String> {
    let (mut critical_widths, mut other_widths) = (Vec::new(), Vec::new());
    for l in links {
        let (source, target) = (&tasks[l.from], &tasks[l.to]);
        let critical = timing[l.from].ls == timing[l.from].es
            && timing[l.to].ls == timing[l.to].es
            && timing[l.from].ef == timing[l.to].es;
        out.require((l.node.attribute("data-critical") == Some("true")) == critical, || {
            format!("{}: 임계 연결은 양끝이 임계이고 EF(선행)=ES(후행)일 때만입니다(data-critical={critical})", describe(l.node))
        });
        let shaft = if l.node.has_tag_name("path") {
            l.node
        } else {
            l.node
                .descendants()
                .find(|n| n.has_tag_name("path"))
                .ok_or_else(|| format!("{}: 연결 경로가 필요합니다", describe(l.node)))?
        };
        let steps = path(shaft, "HVLQ")?;
        let (start, end) = (steps[0].end, steps[steps.len() - 1].end);
        out.require(
            near(start.0, source.rect.right(), EPS) && source.rect.contains(start, EPS),
            || {
                format!(
                    "{}: 화살표는 선행 상자 오른쪽 변에서 출발합니다",
                    describe(l.node)
                )
            },
        );
        let gap = target.rect.left - end.0;
        out.require(
            (-EPS..=HEAD_GAP + EPS).contains(&gap)
                && end.1 > target.rect.top
                && end.1 < target.rect.bottom(),
            || {
                format!(
                    "{}: 화살표는 후행 상자 왼쪽 변에 닿습니다",
                    describe(l.node)
                )
            },
        );
        if critical {
            critical_widths.push(stroke(shaft)?)
        } else {
            other_widths.push(stroke(shaft)?)
        }
    }
    let (mut critical_boxes, mut other_boxes) = (Vec::new(), Vec::new());
    for task in tasks.values() {
        let rect = task
            .node
            .children()
            .find(|n| n.has_tag_name("rect"))
            .ok_or("작업 상자 없음")?;
        if task.critical {
            critical_boxes.push(stroke(rect)?)
        } else {
            other_boxes.push(stroke(rect)?)
        }
    }
    for (what, heavy, light) in [
        ("화살표", critical_widths, other_widths),
        ("상자", critical_boxes, other_boxes),
    ] {
        let thinnest = heavy.iter().copied().reduce(f64::min);
        let thickest = light.iter().copied().reduce(f64::max);
        if let (Some(a), Some(b)) = (thinnest, thickest) {
            out.require(a > b, || {
                format!("임계 {what}는 비임계보다 굵게 그립니다. 색만으로 구분하지 않습니다")
            });
        }
    }
    Ok(())
}

/// rank는 가장 긴 선행 사슬의 길이다. 같은 rank는 같은 x, rank가 크면 오른쪽이다.
fn check_ranks(
    tasks: &BTreeMap<&str, Task<'_, '_>>,
    links: &[Link<'_, '_>],
    order: &[&str],
    out: &mut Findings,
) -> Result<(), String> {
    let mut rank: BTreeMap<&str, usize> = BTreeMap::new();
    for id in order {
        let r = links
            .iter()
            .filter(|l| l.to == *id)
            .filter_map(|l| rank.get(l.from))
            .map(|r| r + 1)
            .max()
            .unwrap_or(0);
        rank.insert(id, r);
    }
    let mut columns: BTreeMap<usize, f64> = BTreeMap::new();
    for (id, task) in tasks {
        let declared = super::index(task.node, "data-rank")?;
        out.require(declared == rank[id], || {
            format!("작업 {id}: data-rank는 최장 선행 사슬 {}", rank[id])
        });
        let x = *columns.entry(rank[id]).or_insert(task.rect.left);
        out.require(near(x, task.rect.left, EPS), || {
            format!("작업 {id}: 같은 rank의 상자는 같은 x")
        });
    }
    let xs: Vec<f64> = columns.values().copied().collect();
    out.require(xs.windows(2).all(|w| w[1] > w[0]), || {
        "rank가 커질수록 오른쪽에 둡니다".into()
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};
    use super::fixed;

    #[test]
    fn decimals_are_exact() {
        assert_eq!(fixed("2.5"), Some(2_500_000));
        assert_eq!(fixed("0.000001"), Some(1));
        assert_eq!(fixed("1e3"), None);
        assert_eq!(fixed("1.0000001"), None);
    }

    #[test]
    fn gallery_specimens_pass() {
        passes("schedule-network");
    }

    #[test]
    fn wrong_cpm_values_fail() {
        rejects(
            "schedule-network",
            "schedule-network",
            ">LF 2<",
            ">LF 3<",
            "lf 표기",
        );
        rejects(
            "schedule-network",
            "schedule-network",
            "data-project-duration=\"10\"",
            "data-project-duration=\"9\"",
            "최대 EF",
        );
        rejects(
            "schedule-network",
            "schedule-network",
            "data-duration=\"2\"",
            "data-duration=\"0\"",
            "양의 십진수",
        );
        rejects(
            "schedule-network",
            "schedule-network-boundary",
            "data-from=\"A\" data-to=\"D\" data-critical=\"false\"",
            "data-from=\"A\" data-to=\"D\" data-critical=\"true\"",
            "임계 연결",
        );
    }
}
