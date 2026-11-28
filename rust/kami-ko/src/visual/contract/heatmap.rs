//! heatmap: 행×열 교차표의 단일 잉크 램프. 상류 `scripts/verify-heatmap.py`의 판정을 옮기고 램프 범위를 더했다.
use super::{
    ACCENT, Findings, PAPER, Rect, Rgb, attr, composite, contrast, describe, fill,
    forbid_transform, is_focal, number, printed_numbers, tagged, text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 같은 값의 불투명도 차와 값 순서 역전의 허용폭. 상류 검증기의 부동소수 흡수값과 같다.
const TOLERANCE: f64 = 0.03;
/// 비포컬 셀이 종이와 구별되는 최저 불투명도(상류 문서 규칙).
const RAMP_FLOOR: f64 = 0.05;
/// 비포컬 셀이 포컬 영역을 침범하지 않는 최고 불투명도(상류 문서 규칙).
const RAMP_CEILING: f64 = 0.70;
/// 포컬 셀 안 글자의 WCAG AA 대비.
const TEXT_CONTRAST: f64 = 4.5;
/// 포컬 셀은 색과 함께 굵은 테두리로도 구분한다(Kami 강조와 선 잉크가 같은 계열이라서).
const FOCAL_STROKE: f64 = 3.0;

struct Cell<'a, 'input> {
    node: Node<'a, 'input>,
    row: &'a str,
    col: &'a str,
    value: f64,
    rgb: Rgb,
    alpha: f64,
    rect: Rect,
}

fn labels<'a>(
    nodes: &[Node<'a, '_>],
    key: &str,
    what: &str,
    out: &mut Findings,
) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    for node in nodes {
        if let Some(value) = node.attribute(key) {
            out.require(seen.insert(value), || format!("{what} 라벨 중복: {value}"));
        }
    }
    out.require(!seen.is_empty(), || {
        format!("{what} 라벨(text {key})이 필요합니다")
    });
    seen
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let texts: Vec<Node<'_, '_>> = doc
        .descendants()
        .filter(|n| n.has_tag_name("text"))
        .collect();
    let rows = labels(&texts, "data-row-label", "행", out);
    let cols = labels(&texts, "data-col", "열", out);
    let mut cells = Vec::new();
    for node in tagged(doc, "data-value") {
        let value = number(node, "data-value")?;
        if value < 0.0 {
            out.push(format!(
                "{}: data-value는 0 이상이어야 합니다",
                describe(node)
            ));
        }
        let (rgb, alpha) = fill(node)?;
        cells.push(Cell {
            node,
            row: attr(node, "data-row")?,
            col: attr(node, "data-col")?,
            value,
            rgb,
            alpha,
            rect: Rect::of(node)?,
        });
    }
    if cells.is_empty() {
        return Err("데이터 셀(rect data-row·data-col·data-value)이 없습니다".into());
    }
    let mut pairs = BTreeSet::new();
    for c in &cells {
        out.require(rows.contains(c.row) && cols.contains(c.col), || {
            format!(
                "{}: 선언되지 않은 행·열 {}×{}",
                describe(c.node),
                c.row,
                c.col
            )
        });
        out.require(pairs.insert((c.row, c.col)), || {
            format!("셀 중복: {}×{}", c.row, c.col)
        });
    }
    out.require(cells.len() == rows.len() * cols.len(), || {
        format!(
            "셀 {}개는 행 {}×열 {}과 같아야 합니다. 제외한 칸은 각주로 밝힙니다",
            cells.len(),
            rows.len(),
            cols.len()
        )
    });
    let (focal, plain): (Vec<&Cell<'_, '_>>, Vec<&Cell<'_, '_>>) =
        cells.iter().partition(|c| is_focal(c.node));
    out.require(focal.len() <= 1, || {
        format!("포컬 셀은 1개 이하여야 합니다: {}개", focal.len())
    });
    for c in &focal {
        let stroke = if c.node.has_attribute("stroke-width") {
            number(c.node, "stroke-width")?
        } else {
            0.0
        };
        out.require(stroke >= FOCAL_STROKE, || {
            format!(
                "{}: 포컬 셀은 stroke-width {FOCAL_STROKE} 이상의 테두리로도 구분합니다",
                describe(c.node)
            )
        });
    }
    check_ramp(&plain, out);
    check_notes(doc, &focal, &plain, out)?;
    for t in texts {
        let (Some(x), Some(y)) = (t.attribute("x"), t.attribute("y")) else {
            continue;
        };
        let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>()) else {
            continue;
        };
        // 상류처럼 포컬 셀 글자만 잰다. 램프 중간 구간은 잉크·종이 글자 모두 4.5:1이 안 될 수 있어 실물 검수로 넘긴다.
        if let Some(c) = focal.iter().find(|c| c.rect.contains((x, y), 0.0)) {
            let under = composite(c.rgb, c.alpha, PAPER);
            let (ink, alpha) = fill(t)?;
            let ratio = contrast(composite(ink, alpha, under), under);
            out.require(ratio >= TEXT_CONTRAST, || {
                format!(
                    "{}: 포컬 셀 글자 대비 {ratio:.2} < {TEXT_CONTRAST}",
                    describe(t)
                )
            });
        }
    }
    Ok(())
}

fn check_ramp(plain: &[&Cell<'_, '_>], out: &mut Findings) {
    let hues: BTreeSet<(u8, u8, u8)> = plain.iter().map(|c| (c.rgb.0, c.rgb.1, c.rgb.2)).collect();
    out.require(hues.len() <= 1, || {
        "비포컬 셀은 한 잉크 색의 불투명도 램프만 씁니다".into()
    });
    for c in plain {
        out.require(c.rgb != ACCENT, || {
            format!("{}: 포컬이 아닌 셀에 강조색 채움", describe(c.node))
        });
    }
    let mut by_value: BTreeMap<u64, Vec<f64>> = BTreeMap::new();
    for c in plain {
        // 0 이상 유한값이므로 비트 순서가 수 순서와 같다.
        by_value.entry(c.value.to_bits()).or_default().push(c.alpha);
    }
    let mut previous: Option<(f64, f64)> = None;
    for (bits, alphas) in &by_value {
        let value = f64::from_bits(*bits);
        let (low, high) = alphas
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), a| (l.min(*a), h.max(*a)));
        out.require(high - low <= TOLERANCE, || {
            format!("값 {value}의 셀 불투명도가 다릅니다({low:.3}~{high:.3})")
        });
        let mean = alphas.iter().sum::<f64>() / alphas.len() as f64;
        if let Some((before, before_mean)) = previous {
            out.require(mean >= before_mean - TOLERANCE, || {
                format!("값 {value}의 불투명도 {mean:.3}가 더 작은 값 {before}의 {before_mean:.3}보다 낮습니다")
            });
        }
        previous = Some((value, mean));
    }
    let alphas = plain.iter().map(|c| c.alpha);
    if let (Some(min), Some(max)) = (alphas.clone().reduce(f64::min), alphas.reduce(f64::max)) {
        out.require(min >= RAMP_FLOOR - 1e-9, || {
            format!("비포컬 최저 불투명도 {min:.3} < {RAMP_FLOOR}")
        });
        out.require(max <= RAMP_CEILING + 1e-9, || {
            format!("비포컬 최고 불투명도 {max:.3} > {RAMP_CEILING}")
        });
    }
}

/// 램프 범위 표기(`data-ramp="min|max"`)가 실제 비포컬 최소·최대와 같고, 포컬 값이 글자로 적혀 있다.
fn check_notes(
    doc: &Document<'_>,
    focal: &[&Cell<'_, '_>],
    plain: &[&Cell<'_, '_>],
    out: &mut Findings,
) -> Result<(), String> {
    let values = plain.iter().map(|c| c.value);
    let (Some(min), Some(max)) = (values.clone().reduce(f64::min), values.reduce(f64::max)) else {
        return Ok(());
    };
    for (key, expected) in [("min", min), ("max", max)] {
        let printed: Vec<String> = doc
            .descendants()
            .filter(|n| n.attribute("data-ramp") == Some(key))
            .map(text)
            .collect();
        out.require(printed.len() == 1, || {
            format!("램프 범위 글자 data-ramp=\"{key}\"가 하나 필요합니다")
        });
        for t in printed {
            out.require(printed_numbers(&t).contains(&expected), || {
                format!("램프 {key} 표기 `{t}`가 실제 비포컬 값 {expected}와 다릅니다")
            });
        }
    }
    for c in focal {
        let stated = doc
            .descendants()
            .filter(|n| n.has_attribute("data-focal-note"))
            .any(|n| printed_numbers(&text(n)).contains(&c.value));
        out.require(stated, || {
            format!(
                "포컬 셀 값 {}을 data-focal-note 글자로 밝혀야 합니다",
                c.value
            )
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{passes, rejects};

    #[test]
    fn gallery_specimens_pass() {
        passes("heatmap");
    }

    #[test]
    fn broken_ramps_and_grids_fail() {
        rejects(
            "heatmap",
            "heatmap",
            "fill-opacity=\"0.65\"",
            "fill-opacity=\"0.10\"",
            "보다 낮습니다",
        );
        rejects(
            "heatmap",
            "heatmap",
            "fill-opacity=\"0.65\"",
            "fill-opacity=\"0.80\"",
            "최고 불투명도",
        );
        rejects(
            "heatmap",
            "heatmap-boundary",
            "fill-opacity=\"0.05\"",
            "fill-opacity=\"0.02\"",
            "최저 불투명도",
        );
        rejects(
            "heatmap",
            "heatmap",
            "data-focal=\"true\"",
            "data-focal=\"false\"",
            "강조색",
        );
        rejects(
            "heatmap",
            "heatmap",
            "data-row=\"검색\" data-col=\"3월\"",
            "data-row=\"검색\" data-col=\"2월\"",
            "셀 중복",
        );
        rejects(
            "heatmap",
            "heatmap",
            "data-row-label=\"검색\"",
            "data-row-label=\"결제\"",
            "행 라벨 중복",
        );
        rejects(
            "heatmap",
            "heatmap",
            "data-value=\"18\"",
            "data-value=\"-1\"",
            "0 이상",
        );
        rejects(
            "heatmap",
            "heatmap",
            "<rect x=\"0\"",
            "<rect transform=\"translate(1 0)\" x=\"0\"",
            "transform",
        );
        rejects("heatmap", "heatmap", ">최고 18<", ">최고 19<", "램프 max");
    }

    #[test]
    fn equal_values_need_equal_opacity() {
        rejects(
            "heatmap",
            "heatmap-boundary",
            "fill-opacity=\"0.25\"",
            "fill-opacity=\"0.31\"",
            "불투명도가 다릅니다",
        );
    }
}
