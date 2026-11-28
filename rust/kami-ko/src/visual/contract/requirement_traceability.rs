//! requirement-traceability: 요구사항 한 행의 출처·요구·충족 설계·검증 시험(상류 `scripts/verify-requirement-traceability.py`).
use super::{
    EPS, Findings, Rect, attr, describe, first_rect, focal_limit, forbid_transform, near, tagged,
    tagged_in, text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 고정 4열.
const COLUMNS: [&str; 4] = ["source", "requirement", "design", "test"];
/// (관계, 출발 열, 연결이 없을 때 셀에 쓰는 문구).
const LINKS: [(&str, &str, Option<&str>); 3] = [
    ("derives", "source", None),
    ("satisfies", "design", Some("연결 요소 없음")),
    ("verifies", "test", Some("검증 없음")),
];

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let mut columns: BTreeMap<&str, Rect> = BTreeMap::new();
    for node in tagged(doc, "data-trace-column") {
        columns.insert(attr(node, "data-trace-column")?, Rect::of(node)?);
    }
    let headings: BTreeSet<&str> = tagged(doc, "data-trace-heading")
        .into_iter()
        .filter(|n| !text(*n).is_empty())
        .filter_map(|n| n.attribute("data-trace-heading"))
        .collect();
    out.require(COLUMNS.iter().all(|c| columns.contains_key(c) && headings.contains(c)), || {
        "출처·요구사항·충족 설계·검증 시험 4열의 영역(data-trace-column)과 제목(data-trace-heading)이 필요합니다".into()
    });
    let rows = tagged(doc, "data-trace-row");
    if rows.is_empty() {
        return Err("요구사항 행(g data-trace-row)이 필요합니다".into());
    }
    let mut row_ids = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for row in &rows {
        let row_id = attr(*row, "data-trace-row")?;
        attr(*row, "data-trace-source")?;
        out.require(row_ids.insert(row_id), || format!("행 ID 중복: {row_id}"));
        let mut cells: BTreeMap<&str, (Option<&str>, Node<'_, '_>)> = BTreeMap::new();
        let mut band: Option<Rect> = None;
        for cell in tagged_in(*row, "data-trace-kind") {
            let kind = attr(cell, "data-trace-kind")?;
            let id = if cell.attribute("data-trace-missing") == Some("true") {
                None
            } else {
                Some(attr(cell, "data-trace-id")?)
            };
            if let Some(id) = id {
                out.require(ids.insert(id), || format!("data-trace-id 중복: {id}"));
                out.require(text(cell).contains(id), || {
                    format!("{}: 셀에 ID {id}를 인쇄합니다", describe(cell))
                });
            }
            out.require(cells.insert(kind, (id, cell)).is_none(), || {
                format!("{}: 행마다 {kind} 셀은 하나", describe(*row))
            });
            let rect = first_rect(cell)?;
            if let Some(column) = columns.get(kind) {
                out.require(
                    rect.left >= column.left - EPS && rect.right() <= column.right() + EPS,
                    || format!("{}: 셀은 자기 열 제목 아래에 둡니다", describe(cell)),
                );
            }
            let first = *band.get_or_insert(rect);
            out.require(
                near(first.top, rect.top, EPS) && near(first.height, rect.height, EPS),
                || {
                    format!(
                        "{}: 한 행의 셀은 같은 행 띠에 둡니다. 행을 가로지르는 선을 쓰지 않습니다",
                        describe(cell)
                    )
                },
            );
        }
        let Some((Some(requirement), _)) = cells.get("requirement").copied() else {
            out.push(format!(
                "{}: ID가 있는 요구사항 셀이 필요합니다",
                describe(*row)
            ));
            continue;
        };
        out.require(requirement == row_id, || {
            format!("행 ID {row_id}와 요구사항 셀 ID {requirement}가 다릅니다")
        });
        let relations = tagged_in(*row, "data-trace-rel");
        for (relation, column, absent) in LINKS {
            let declared: Vec<Node<'_, '_>> = relations
                .iter()
                .copied()
                .filter(|n| n.attribute("data-trace-rel") == Some(relation))
                .collect();
            let Some((cell_id, cell)) = cells.get(column).copied() else {
                out.push(format!(
                    "{}: {column} 셀(없으면 빈칸 문구 셀)이 필요합니다",
                    describe(*row)
                ));
                continue;
            };
            let [link] = declared.as_slice() else {
                out.push(format!("{}: {relation} 관계는 하나", describe(*row)));
                continue;
            };
            out.require(link.attribute("data-trace-to") == Some(requirement), || {
                format!("{}: 대상은 이 행의 요구사항", describe(*link))
            });
            match (cell_id, absent) {
                (Some(id), _) => out.require(
                    link.attribute("data-trace-from") == Some(id)
                        && !link.has_attribute("data-trace-missing"),
                    || format!("{}: {relation} 출발은 {column} 셀 {id}", describe(*link)),
                ),
                (None, Some(phrase)) => {
                    out.require(
                        link.attribute("data-trace-missing") == Some("true")
                            && !link.has_attribute("data-trace-from"),
                        || {
                            format!(
                                "{}: 없는 관계는 data-trace-missing=\"true\"이고 출발이 없습니다",
                                describe(*link)
                            )
                        },
                    );
                    out.require(text(cell) == phrase, || {
                        format!("{}: 빈칸 셀에는 `{phrase}`라고 씁니다", describe(cell))
                    });
                }
                (None, None) => out.push(format!("{}: 출처는 생략할 수 없습니다", describe(cell))),
            }
        }
    }
    focal_limit(&rows, 1, "행", out);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("requirement-traceability");
    }

    #[test]
    fn broken_traces_fail() {
        let kind = "requirement-traceability";
        rejects(
            kind,
            kind,
            "data-trace-rel=\"verifies\" data-trace-from=\"TST-1\"",
            "data-trace-rel=\"verifies\" data-trace-from=\"TST-9\"",
            "출발은 test",
        );
        rejects(
            kind,
            kind,
            "data-trace-row=\"REQ-2\"",
            "data-trace-row=\"REQ-9\"",
            "요구사항 셀 ID",
        );
        rejects(
            kind,
            "requirement-traceability-boundary",
            ">검증 없음<",
            "><",
            "검증 없음",
        );
        rejects(
            kind,
            "requirement-traceability-boundary",
            "data-trace-missing=\"true\" data-trace-to",
            "data-trace-from=\"DSN-1\" data-trace-to",
            "data-trace-missing",
        );
        rejects(
            kind,
            kind,
            "data-trace-row=\"REQ-1\" ",
            "data-trace-row=\"REQ-1\" data-focal=\"true\" ",
            "포컬 행",
        );
    }
}
