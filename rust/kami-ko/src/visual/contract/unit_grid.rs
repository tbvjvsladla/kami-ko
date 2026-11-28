//! unit-grid: 10×10 와플. 한 칸이 한 단위이고 읽기 순서로 채운다(상류 `scripts/verify-unit-grid.py`).
use super::{
    ACCENT, Findings, Rect, attr, describe, fill, forbid_transform, index, is_focal, near, tagged,
    text,
};
use roxmltree::{Document, Node};
use std::collections::BTreeSet;

/// 상류 1판의 고정 격자. 분모가 100이 아니면 이 유형이 아니다.
const SIDE: usize = 10;
const TOTAL: usize = SIDE * SIDE;

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let roots = tagged(doc, "data-unit-grid");
    let [root] = roots.as_slice() else {
        return Err(format!(
            "data-unit-grid 요소는 하나여야 합니다: {}개",
            roots.len()
        ));
    };
    for (key, expected) in [
        ("data-unit-total", TOTAL),
        ("data-unit-rows", SIDE),
        ("data-unit-columns", SIDE),
    ] {
        out.require(index(*root, key)? == expected, || {
            format!("{key}는 {expected}이어야 합니다")
        });
    }
    let filled = index(*root, "data-unit-filled")?;
    if filled > TOTAL {
        return Err(format!(
            "data-unit-filled {filled}는 0~{TOTAL}이어야 합니다"
        ));
    }
    let nodes = tagged(doc, "data-unit-cell");
    if nodes.len() != TOTAL {
        return Err(format!(
            "칸은 정확히 {TOTAL}개여야 합니다: {}개",
            nodes.len()
        ));
    }
    let mut cells: Vec<(usize, Node<'_, '_>, Rect)> = Vec::with_capacity(TOTAL);
    let mut seen = BTreeSet::new();
    for node in nodes {
        let at = index(node, "data-unit-index")?;
        out.require(at < TOTAL && seen.insert(at), || {
            format!("{}: data-unit-index는 0~99에서 한 번씩", describe(node))
        });
        cells.push((at, node, Rect::of(node)?));
    }
    cells.sort_by_key(|c| c.0);
    check_geometry(&cells, out);
    check_fill(&cells, filled, out)?;
    for node in tagged(doc, "data-unit-cell") {
        for n in node.ancestors().filter(|n| n.is_element()) {
            out.require(
                !n.has_attribute("opacity") && !n.has_attribute("fill-opacity"),
                || {
                    format!(
                        "{}: 칸과 조상에 불투명도를 쓰지 않습니다. 개수가 값을 나릅니다",
                        describe(n)
                    )
                },
            );
        }
    }
    let percent = format!("{filled}%");
    let count = format!("{filled} 완료 · {} 남음", TOTAL - filled);
    for (key, expected) in [("data-unit-percent", percent), ("data-unit-count", count)] {
        let printed: Vec<String> = tagged(doc, key).into_iter().map(text).collect();
        out.require(printed == [expected.clone()], || {
            format!("{key} 글자는 `{expected}` 하나여야 합니다: {printed:?}")
        });
    }
    Ok(())
}

/// 같은 크기 칸이 같은 피치로 10×10에 놓이고 index가 왼쪽→오른쪽, 위→아래 순서다.
fn check_geometry(cells: &[(usize, Node<'_, '_>, Rect)], out: &mut Findings) {
    let first = cells[0].2;
    let pitch_x = cells[1].2.left - first.left;
    let pitch_y = cells[SIDE].2.top - first.top;
    out.require(pitch_x >= first.width && pitch_y >= first.height, || {
        "칸 간격이 칸 크기보다 작아 칸이 겹칩니다".into()
    });
    for (at, node, rect) in cells {
        let (row, col) = (at / SIDE, at % SIDE);
        let expected = (
            first.left + col as f64 * pitch_x,
            first.top + row as f64 * pitch_y,
        );
        out.require(
            near(rect.left, expected.0, 0.01)
                && near(rect.top, expected.1, 0.01)
                && near(rect.width, first.width, 0.01)
                && near(rect.height, first.height, 0.01),
            || {
                format!(
                    "{}: 같은 크기·간격의 10×10 읽기 순서 위치가 아닙니다",
                    describe(*node)
                )
            },
        );
    }
}

fn check_fill(
    cells: &[(usize, Node<'_, '_>, Rect)],
    filled: usize,
    out: &mut Findings,
) -> Result<(), String> {
    let mut filled_fills = BTreeSet::new();
    let mut empty_fills = BTreeSet::new();
    let mut focal = 0;
    for (at, node, _) in cells {
        let state = attr(*node, "data-unit-cell")?;
        let expected = if *at < filled { "filled" } else { "empty" };
        out.require(state == expected, || {
            format!(
                "{}: 채운 칸은 index 0..{filled}에 읽기 순서로 놓습니다",
                describe(*node)
            )
        });
        let (rgb, _) = fill(*node)?;
        if is_focal(*node) {
            focal += 1;
            out.require(state == "filled", || {
                format!("{}: 포컬은 채운 칸이어야 합니다", describe(*node))
            });
        } else if state == "filled" {
            filled_fills.insert((rgb.0, rgb.1, rgb.2));
        } else {
            out.require(rgb != ACCENT, || {
                format!("{}: 남은 칸에 강조색", describe(*node))
            });
            empty_fills.insert((rgb.0, rgb.1, rgb.2));
        }
    }
    out.require(focal <= 1, || format!("포컬 칸은 1개 이하: {focal}개"));
    out.require(filled_fills.len() <= 1 && empty_fills.len() <= 1, || {
        "채운 칸과 남은 칸은 각각 한 색입니다".into()
    });
    out.require(filled_fills.is_disjoint(&empty_fills), || {
        "채운 칸과 남은 칸의 색이 같습니다".into()
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("unit-grid");
    }

    #[test]
    fn miscounted_or_misplaced_cells_fail() {
        rejects(
            "unit-grid",
            "unit-grid",
            "data-unit-filled=\"64\"",
            "data-unit-filled=\"63\"",
            "읽기 순서",
        );
        rejects(
            "unit-grid",
            "unit-grid",
            ">64%<",
            ">65%<",
            "data-unit-percent",
        );
        rejects(
            "unit-grid",
            "unit-grid",
            "data-unit-index=\"5\"",
            "data-unit-index=\"4\"",
            "한 번씩",
        );
        rejects(
            "unit-grid",
            "unit-grid",
            "data-unit-index=\"0\" x=\"340\"",
            "data-unit-index=\"0\" x=\"341\"",
            "10×10",
        );
        rejects(
            "unit-grid",
            "unit-grid",
            "data-unit-index=\"1\" ",
            "data-unit-index=\"1\" data-focal=\"true\" ",
            "포컬 칸은 1개",
        );
        rejects(
            "unit-grid",
            "unit-grid-boundary",
            "data-unit-index=\"99\" ",
            "data-unit-index=\"99\" opacity=\"0.5\" ",
            "불투명도",
        );
    }
}
