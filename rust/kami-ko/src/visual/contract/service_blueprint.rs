//! service-blueprint: 단계 열 × 층 행과 가시선(상류 `scripts/verify-service-blueprint.py`).
use super::{
    ACCENT, EPS, Findings, PAPER, Rect, attr, contrast, describe, fill, first_rect, focal_limit,
    forbid_transform, near, number, paint, tagged, tagged_in, text,
};
use roxmltree::{Document, Node};
use std::collections::{BTreeMap, BTreeSet};

/// 위→아래 층 순서. 증거와 지원은 선택 층이다.
const LAYERS: [&str; 5] = ["evidence", "customer", "frontstage", "backstage", "support"];
const REQUIRED: [&str; 3] = ["customer", "frontstage", "backstage"];
/// 가시선이 지면에서 읽히는 최소 대비(WCAG 비글자 요소).
const LINE_CONTRAST: f64 = 3.0;
/// 가시선 위치·폭의 허용오차.
const LINE_TOLERANCE: f64 = 2.0;

struct Layer<'a, 'input> {
    name: &'a str,
    cells: Vec<(Node<'a, 'input>, &'a str, Rect)>,
}

impl Layer<'_, '_> {
    fn top(&self) -> f64 {
        self.cells.iter().map(|c| c.2.top).fold(f64::MAX, f64::min)
    }

    fn bottom(&self) -> f64 {
        self.cells
            .iter()
            .map(|c| c.2.bottom())
            .fold(f64::MIN, f64::max)
    }
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let mut heads: Vec<(&str, Rect)> = Vec::new();
    for node in tagged(doc, "data-stage-head") {
        heads.push((attr(node, "data-stage-head")?, Rect::of(node)?));
    }
    if heads.is_empty() {
        return Err("단계 머리(rect data-stage-head)가 필요합니다".into());
    }
    heads.sort_by(|a, b| a.1.left.total_cmp(&b.1.left));
    let pitch = heads.get(1).map(|h| h.1.left - heads[0].1.left);
    for (i, (name, rect)) in heads.iter().enumerate() {
        out.require(near(rect.width, heads[0].1.width, EPS), || {
            format!("단계 {name}: 열 폭은 같게")
        });
        if let Some(p) = pitch {
            out.require(near(rect.left, heads[0].1.left + i as f64 * p, EPS), || {
                format!("단계 {name}: 열 간격은 같게")
            });
        }
    }
    let head_of: BTreeMap<&str, Rect> = heads.iter().copied().collect();
    let mut layers: Vec<Layer<'_, '_>> = Vec::new();
    let mut all_cells = Vec::new();
    for node in tagged(doc, "data-layer") {
        let name = attr(node, "data-layer")?;
        out.require(LAYERS.contains(&name), || {
            format!("{}: 알 수 없는 층 {name}", describe(node))
        });
        let mut cells = Vec::new();
        let mut stages = BTreeSet::new();
        for cell in tagged_in(node, "data-stage") {
            let stage = attr(cell, "data-stage")?;
            let rect = first_rect(cell)?;
            out.require(stages.insert(stage), || {
                format!("{}: 층·단계마다 셀 하나", describe(cell))
            });
            out.require(text(cell).contains(attr(cell, "data-name")?), || {
                format!("{}: 셀 글자에 data-name을 씁니다", describe(cell))
            });
            match head_of.get(stage) {
                Some(head) => out.require(
                    rect.left >= head.left - EPS && rect.right() <= head.right() + EPS,
                    || format!("{}: 셀은 자기 단계 열 안에 둡니다", describe(cell)),
                ),
                None => out.push(format!("{}: 없는 단계 {stage}", describe(cell))),
            }
            let shape = cell
                .children()
                .find(|n| n.has_tag_name("rect"))
                .ok_or("셀 사각형 없음")?;
            out.require(super::is_focal(cell) || fill(shape)?.0 != ACCENT, || {
                format!("{}: 포컬이 아닌 셀에 강조색", describe(cell))
            });
            cells.push((cell, stage, rect));
            all_cells.push(cell);
        }
        if cells.is_empty() {
            out.push(format!("{}: 층에 셀이 없습니다", describe(node)));
            continue;
        }
        out.require(layers.iter().all(|l| l.name != name), || {
            format!("층 중복: {name}")
        });
        layers.push(Layer { name, cells });
    }
    layers.sort_by(|a, b| a.top().total_cmp(&b.top()));
    let order: Vec<&str> = layers.iter().map(|l| l.name).collect();
    let canonical: Vec<&str> = LAYERS
        .iter()
        .copied()
        .filter(|l| order.contains(l))
        .collect();
    out.require(order == canonical, || {
        format!("층은 위에서부터 증거·고객·전면·후면·지원 순서: {order:?}")
    });
    for required in REQUIRED {
        match layers.iter().find(|l| l.name == required) {
            Some(layer) => {
                for (stage, _) in &heads {
                    out.require(layer.cells.iter().any(|c| c.1 == *stage), || {
                        format!("단계 {stage}에 {required} 셀이 없습니다. 비면 `—`나 `해당 없음`으로 밝힙니다")
                    });
                }
            }
            None => out.push(format!("필수 층 {required}이 없습니다")),
        }
    }
    check_visibility(doc, &layers, out)?;
    focal_limit(&all_cells, 1, "셀", out);
    Ok(())
}

fn check_visibility(
    doc: &Document<'_>,
    layers: &[Layer<'_, '_>],
    out: &mut Findings,
) -> Result<(), String> {
    let lines: Vec<Node<'_, '_>> = tagged(doc, "data-role")
        .into_iter()
        .filter(|n| n.has_tag_name("line"))
        .collect();
    let visibility: Vec<Node<'_, '_>> = lines
        .iter()
        .copied()
        .filter(|n| n.attribute("data-role") == Some("visibility"))
        .collect();
    let [line] = visibility.as_slice() else {
        return Err(format!(
            "가시선(line data-role=\"visibility\")은 정확히 하나: {}개",
            visibility.len()
        ));
    };
    let (x1, x2, y) = (
        number(*line, "x1")?,
        number(*line, "x2")?,
        number(*line, "y1")?,
    );
    out.require(near(y, number(*line, "y2")?, EPS), || {
        "가시선은 수평선입니다".into()
    });
    let left = layers
        .iter()
        .flat_map(|l| &l.cells)
        .map(|c| c.2.left)
        .fold(f64::MAX, f64::min);
    let right = layers
        .iter()
        .flat_map(|l| &l.cells)
        .map(|c| c.2.right())
        .fold(f64::MIN, f64::max);
    out.require(
        x1.min(x2) <= left + LINE_TOLERANCE && x1.max(x2) >= right - LINE_TOLERANCE,
        || "가시선은 플롯 폭 전체를 가로지릅니다".into(),
    );
    let find = |name: &str| layers.iter().find(|l| l.name == name);
    if let (Some(front), Some(back)) = (find("frontstage"), find("backstage")) {
        out.require(
            y >= front.bottom() - LINE_TOLERANCE && y <= back.top() + LINE_TOLERANCE,
            || "가시선은 전면 층과 후면 층 사이에 둡니다".into(),
        );
    }
    for layer in layers {
        let above = LAYERS.iter().position(|l| *l == layer.name)
            < LAYERS.iter().position(|l| *l == "backstage");
        let ok = if above {
            layer.bottom() <= y + LINE_TOLERANCE
        } else {
            layer.top() >= y - LINE_TOLERANCE
        };
        out.require(ok, || {
            format!("층 {}의 셀이 가시선의 반대편에 있습니다", layer.name)
        });
    }
    let stroke = line
        .attribute("stroke")
        .and_then(paint)
        .ok_or("가시선 stroke 색이 필요합니다")?;
    let ratio = contrast(super::composite(stroke.0, stroke.1, PAPER), PAPER);
    out.require(ratio >= LINE_CONTRAST, || {
        format!("가시선 대비 {ratio:.2} < {LINE_CONTRAST}")
    });
    let width = |n: Node<'_, '_>| {
        if n.has_attribute("stroke-width") {
            number(n, "stroke-width")
        } else {
            Ok(1.0)
        }
    };
    let main = width(*line)?;
    for other in lines
        .iter()
        .filter(|n| n.attribute("data-role") != Some("visibility"))
    {
        out.require(width(*other)? < main, || {
            format!(
                "{}: 가시선이 다른 구분선보다 굵어야 합니다",
                describe(*other)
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
        passes("service-blueprint");
    }

    #[test]
    fn broken_layers_fail() {
        let kind = "service-blueprint";
        rejects(
            kind,
            kind,
            "data-role=\"visibility\"",
            "data-role=\"interaction\"",
            "정확히 하나",
        );
        rejects(
            kind,
            kind,
            "data-role=\"visibility\" x1=\"200\" y1=\"296\" x2=\"1190\" y2=\"296\"",
            "data-role=\"visibility\" x1=\"200\" y1=\"180\" x2=\"1190\" y2=\"180\"",
            "사이에 둡니다",
        );
        rejects(
            kind,
            kind,
            "data-stage=\"s2\" data-name=\"주문서\"",
            "data-stage=\"s1\" data-name=\"주문서\"",
            "셀 하나",
        );
        rejects(
            kind,
            "service-blueprint-boundary",
            "data-stage=\"s3\" data-name=\"—\"",
            "data-stage=\"s9\" data-name=\"—\"",
            "없는 단계",
        );
        rejects(
            kind,
            kind,
            "data-layer=\"backstage\"",
            "data-layer=\"support\"",
            "필수 층",
        );
    }
}
