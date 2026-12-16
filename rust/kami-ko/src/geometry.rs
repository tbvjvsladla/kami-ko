//! 명시적으로 표식한 SVG 구성도의 관계·기하 검사. 브라우저 글자 경계는 추측하지 않는다.
//!
//! SVG가 유일한 기하 원본이다. 표식이 없는 SVG는 검사 밖이다. 사각형 노드·라벨
//! 마스크와 line/polyline 연결선은 SVG 사용자 좌표를 그대로 쓴다.
//! 상류 Kami 1.20.0 `scripts/diagram_geometry.py`의 외부 동작을 옮겼다.

const MARKS: [&str; 4] = ["data-node", "data-edge", "data-label-for", "data-label-box"];

/// (왼쪽, 위, 오른쪽, 아래).
type Rect = [f64; 4];
type Point = (f64, f64);

/// 검사 결과 한 건: SVG 원문의 줄 번호와 이유.
#[derive(Debug, PartialEq)]
pub struct Issue {
    pub line: u32,
    pub message: String,
}

struct Edge {
    line: u32,
    points: Vec<Point>,
    arrow: Option<Rect>,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Default)]
struct Scope {
    nodes: Vec<(String, u32, Rect)>,
    edges: Vec<(String, Edge)>,
    labels: Vec<(String, u32, Rect)>,
    standalone: Vec<String>,
    unmarked_edges: Vec<u32>,
}

/// 숫자 토큰 하나의 길이. `[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?`와 같다.
fn number_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(at);
    if whole > 0 {
        at += whole;
        if bytes.get(at) == Some(&b'.') {
            at += 1 + digits(at + 1);
        }
    } else if bytes.get(at) == Some(&b'.') && digits(at + 1) > 0 {
        at += 1 + digits(at + 1);
    } else {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let exponent = digits(at + 1 + sign);
        if exponent > 0 {
            at += 1 + sign + exponent;
        }
    }
    Some(at)
}

/// 공백·쉼표로 구분한 유한 숫자 목록. 단위나 다른 글자가 섞이면 거부한다.
pub(crate) fn numbers(value: &str) -> Result<Vec<f64>, String> {
    let mut found = Vec::new();
    let mut rest = String::new();
    let mut cursor = 0;
    while cursor < value.len() {
        if let Some(len) = number_len(&value[cursor..]) {
            found.push(&value[cursor..cursor + len]);
            cursor += len;
        } else {
            let c = value[cursor..].chars().next().unwrap_or_default();
            rest.push(c);
            cursor += c.len_utf8();
        }
    }
    if !rest.trim_matches([' ', ',', '\t', '\r', '\n']).is_empty() {
        return Err("기하 값은 숫자 SVG 사용자 좌표여야 합니다".into());
    }
    let result: Vec<f64> = found.iter().filter_map(|n| n.parse().ok()).collect();
    if result.is_empty() || result.len() != found.len() || !result.iter().all(|n| n.is_finite()) {
        return Err("기하 값에는 유한한 숫자가 필요합니다".into());
    }
    Ok(result)
}

fn scalar(node: roxmltree::Node<'_, '_>, key: &str) -> Result<f64, String> {
    match numbers(node.attribute(key).unwrap_or("0"))?.as_slice() {
        [value] => Ok(*value),
        _ => Err(format!("{key}에는 숫자 하나가 필요합니다")),
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a[0].max(b[0]) < a[2].min(b[2]) && a[1].max(b[1]) < a[3].min(b[3])
}

/// 열린 사각형 기준 교차: 경계를 스치는 것은 내용을 지나는 것이 아니다.
fn crosses(start: Point, end: Point, rect: &Rect) -> bool {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for (axis, (s, e)) in [(start.0, end.0), (start.1, end.1)].into_iter().enumerate() {
        let delta = e - s;
        if delta == 0.0 {
            if !(rect[axis] < s && s < rect[axis + 2]) {
                return false;
            }
            continue;
        }
        let a = (rect[axis] - s) / delta;
        let b = (rect[axis + 2] - s) / delta;
        low = low.max(a.min(b));
        high = high.min(a.max(b));
    }
    low < high
}

/// 끝점이 노드의 한 변에 8 단위 이내로 붙고, 이전 점이 그 변의 바깥쪽에 있다.
fn endpoint_ok(point: Point, other: Point, rect: &Rect) -> bool {
    let (x, y) = point;
    let [left, top, right, bottom] = *rect;
    // 8 단위까지는 보드형 구성도의 의도적인 4px 간격을 허용한다.
    let sides = [
        (
            (x - left).abs(),
            top <= y && y <= bottom && x <= left,
            (-1.0, 0.0),
        ),
        (
            (x - right).abs(),
            top <= y && y <= bottom && x >= right,
            (1.0, 0.0),
        ),
        (
            (y - top).abs(),
            left <= x && x <= right && y <= top,
            (0.0, -1.0),
        ),
        (
            (y - bottom).abs(),
            left <= x && x <= right && y >= bottom,
            (0.0, 1.0),
        ),
    ];
    let (dx, dy) = (other.0 - x, other.1 - y);
    sides
        .iter()
        .any(|(distance, within, (nx, ny))| *distance <= 8.0 && *within && dx * nx + dy * ny > 0.0)
}

/// 직교 연결선의 auto 마커 경계를 끝점 기준으로 사용자 좌표에 투영한다.
fn arrow_box(node: roxmltree::Node<'_, '_>, points: &[Point]) -> Result<Option<Rect>, String> {
    let inherited = |key| node.ancestors().find_map(|n| n.attribute(key));
    let Some(id) = inherited("marker-end")
        .and_then(|v| v.strip_prefix("url(#"))
        .and_then(|v| v.strip_suffix(')'))
    else {
        return Ok(None);
    };
    let marker = node
        .document()
        .descendants()
        .find(|m| m.has_tag_name("marker") && m.attribute("id") == Some(id))
        .ok_or_else(|| format!("화살표 {id} 누락"))?;
    if marker.attribute("orient") != Some("auto") || marker.has_attribute("viewBox") {
        return Ok(None);
    }
    let scale = if marker.attribute("markerUnits") == Some("userSpaceOnUse") {
        1.
    } else {
        inherited("stroke-width")
            .unwrap_or("1")
            .parse::<f64>()
            .map_err(|_| "화살표 선 두께 오류")?
    };
    let (x, y) = points[points.len() - 1];
    let (px, py) = points[points.len() - 2];
    if x != px && y != py {
        return Ok(None);
    }
    let w = if marker.has_attribute("markerWidth") {
        scalar(marker, "markerWidth")?
    } else {
        3.
    };
    let h = if marker.has_attribute("markerHeight") {
        scalar(marker, "markerHeight")?
    } else {
        3.
    };
    let a = -scalar(marker, "refX")? * scale;
    let b = -scalar(marker, "refY")? * scale;
    let (c, d) = (a + w * scale, b + h * scale);
    Ok(Some(if x > px {
        [x + a, y + b, x + c, y + d]
    } else if x < px {
        [x - c, y - d, x - a, y - b]
    } else if y > py {
        [x - d, y + a, x - b, y + c]
    } else {
        [x + b, y - c, x + d, y - a]
    }))
}

struct Scanner<'a> {
    doc: &'a roxmltree::Document<'a>,
    scopes: Vec<Scope>,
    issues: Vec<Issue>,
}

impl Scanner<'_> {
    fn line(&self, node: roxmltree::Node<'_, '_>) -> u32 {
        self.doc.text_pos_at(node.range().start).row
    }

    fn visit(&mut self, node: roxmltree::Node<'_, '_>, inherited: bool, scope: Option<usize>) {
        let name = node.tag_name().name();
        let scope = if name == "svg" {
            self.scopes.push(Scope::default());
            Some(self.scopes.len() - 1)
        } else {
            scope
        };
        let unsupported =
            inherited || node.has_attribute("transform") || node.has_attribute("style");
        if let Some(index) = scope {
            let line = self.line(node);
            if let Err(message) = self.record(node, unsupported, index, line) {
                self.issues.push(Issue { line, message });
            }
        }
        for child in node.children().filter(roxmltree::Node::is_element) {
            self.visit(child, unsupported && scope.is_some(), scope);
        }
    }

    fn record(
        &mut self,
        node: roxmltree::Node<'_, '_>,
        unsupported: bool,
        index: usize,
        line: u32,
    ) -> Result<(), String> {
        let marked: Vec<&str> = MARKS
            .into_iter()
            .filter(|key| node.has_attribute(*key))
            .collect();
        let scope = &mut self.scopes[index];
        let [kind] = marked.as_slice() else {
            if marked.is_empty() {
                if node.has_attribute("data-from") || node.has_attribute("data-to") {
                    scope.unmarked_edges.push(line);
                }
                return Ok(());
            }
            return Err("요소마다 비어 있지 않은 의미 표식을 하나만 쓰세요".into());
        };
        let id = node.attribute(*kind).unwrap_or_default();
        if id.is_empty() {
            return Err("요소마다 비어 있지 않은 의미 표식을 하나만 쓰세요".into());
        }
        if unsupported {
            return Err("표식한 기하는 조상 transform/style 없이 직접 좌표를 써야 합니다".into());
        }
        let duplicate = match *kind {
            "data-node" => scope.nodes.iter().any(|n| n.0 == id),
            "data-edge" => scope.edges.iter().any(|e| e.0 == id),
            _ => scope.labels.iter().any(|l| l.0 == id),
        };
        if duplicate {
            return Err(format!("{kind} '{id}'가 중복됩니다"));
        }
        let tag = node.tag_name().name();
        if *kind == "data-edge" {
            let points: Vec<Point> = match tag {
                "line" => vec![
                    (scalar(node, "x1")?, scalar(node, "y1")?),
                    (scalar(node, "x2")?, scalar(node, "y2")?),
                ],
                "polyline" => {
                    let coords = numbers(node.attribute("points").unwrap_or_default())?;
                    if coords.len() < 4 || coords.len() % 2 != 0 {
                        return Err("polyline에는 완전한 점이 둘 이상 필요합니다".into());
                    }
                    coords.chunks(2).map(|p| (p[0], p[1])).collect()
                }
                _ => {
                    return Err("화살촉이나 path가 아니라 line/polyline 선분에 표식하세요".into());
                }
            };
            if points.windows(2).any(|w| w[0] == w[1]) {
                return Err("연결선에 길이 0인 구간이 있습니다".into());
            }
            scope.edges.push((
                id.into(),
                Edge {
                    line,
                    arrow: arrow_box(node, &points)?,
                    points,
                    from: node.attribute("data-from").map(str::to_owned),
                    to: node.attribute("data-to").map(str::to_owned),
                },
            ));
            return Ok(());
        }
        if tag != "rect" {
            return Err("노드와 라벨 마스크는 rect 요소여야 합니다".into());
        }
        let (x, y) = (scalar(node, "x")?, scalar(node, "y")?);
        let (w, h) = (scalar(node, "width")?, scalar(node, "height")?);
        if w <= 0.0 || h <= 0.0 || !(x + w).is_finite() || !(y + h).is_finite() {
            return Err("사각형 너비와 높이는 양수여야 합니다".into());
        }
        let entry = (id.to_owned(), line, [x, y, x + w, y + h]);
        if *kind == "data-node" {
            scope.nodes.push(entry);
        } else {
            if *kind == "data-label-box" {
                scope.standalone.push(id.to_owned());
            }
            scope.labels.push(entry);
        }
        Ok(())
    }

    fn validate(&mut self) {
        for scope in &self.scopes {
            let mut push = |line, message: String| self.issues.push(Issue { line, message });
            if !(scope.nodes.is_empty() && scope.edges.is_empty() && scope.labels.is_empty()) {
                for line in &scope.unmarked_edges {
                    push(*line, "관계 끝점에는 data-edge 표식이 필요합니다".into());
                }
            }
            for (group, kind) in [(&scope.nodes, "노드"), (&scope.labels, "라벨 마스크")] {
                for (i, (name, line, rect)) in group.iter().enumerate() {
                    for (other, _, other_rect) in &group[i + 1..] {
                        if overlaps(rect, other_rect) {
                            push(
                                *line,
                                format!(
                                    "{kind} '{name}'와 '{other}'가 겹칩니다 {rect:?} / {other_rect:?}. 간격을 늘리세요"
                                ),
                            );
                        }
                    }
                }
            }
            for (name, line, rect) in &scope.labels {
                if !scope.standalone.contains(name) && !scope.edges.iter().any(|e| &e.0 == name) {
                    push(
                        *line,
                        format!("라벨 마스크 '{name}'에 맞는 연결선이 없습니다"),
                    );
                }
                for (node, _, node_rect) in &scope.nodes {
                    if overlaps(rect, node_rect) {
                        push(
                            *line,
                            format!(
                                "라벨 마스크 '{name}'가 노드 '{node}'와 겹칩니다 {rect:?} / {node_rect:?}. 라벨을 옮기세요"
                            ),
                        );
                    }
                }
            }
            let node_rect = |id: &Option<String>| {
                id.as_ref()
                    .and_then(|id| scope.nodes.iter().find(|n| &n.0 == id))
                    .map(|n| (n.0.as_str(), n.2))
            };
            for (name, edge) in &scope.edges {
                let (Some(source), Some(target)) = (node_rect(&edge.from), node_rect(&edge.to))
                else {
                    push(
                        edge.line,
                        format!(
                            "연결선 '{name}'가 없는 노드를 가리킵니다: {:?} -> {:?}",
                            edge.from, edge.to
                        ),
                    );
                    continue;
                };
                let p = &edge.points;
                let ends = [
                    (source, p[0], p[1]),
                    (target, p[p.len() - 1], p[p.len() - 2]),
                ];
                for ((node, rect), point, other) in ends {
                    if !endpoint_ok(point, other, &rect) {
                        push(
                            edge.line,
                            format!(
                                "연결선 '{name}'가 노드 '{node}'의 바깥쪽 변에 붙지 않습니다. 끝점이나 경로를 옮기세요"
                            ),
                        );
                    }
                }
                let crosses_rect = |rect: &Rect| p.windows(2).any(|w| crosses(w[0], w[1], rect));
                for (node, _, rect) in &scope.nodes {
                    if node != target.0 && edge.arrow.is_some_and(|arrow| overlaps(&arrow, rect)) {
                        push(
                            edge.line,
                            format!(
                                "연결선 '{name}' 화살표가 노드 '{node}'와 충돌합니다 {rect:?}. 경로를 옮기세요"
                            ),
                        );
                    }
                    if crosses_rect(rect) {
                        push(
                            edge.line,
                            format!(
                                "연결선 '{name}'가 노드 '{node}'를 가로지릅니다 {p:?} / {rect:?}. 경로나 노드를 옮기세요"
                            ),
                        );
                    }
                }
                for (label, _, rect) in &scope.labels {
                    if (label != name || scope.standalone.contains(label)) && crosses_rect(rect) {
                        push(
                            edge.line,
                            format!(
                                "연결선 '{name}'가 라벨 마스크 '{label}'를 가로지릅니다. 경로나 마스크를 옮기세요"
                            ),
                        );
                    }
                }
            }
        }
    }
}

/// SVG 문서에 기하 표식이 하나라도 있는가.
pub fn has_marks(svg: &str) -> bool {
    MARKS.iter().any(|mark| svg.contains(mark))
}

/// 독립 SVG 문서의 표식 기하를 검사한다. XML 해석 실패는 오류다.
pub fn scan(svg: &str) -> Result<Vec<Issue>, roxmltree::Error> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(svg, options)?;
    let mut scanner = Scanner {
        doc: &doc,
        scopes: Vec::new(),
        issues: Vec::new(),
    };
    scanner.visit(doc.root_element(), false, None);
    scanner.validate();
    Ok(scanner.issues)
}

#[cfg(test)]
mod tests {
    use super::{numbers, scan};

    fn messages(svg: &str) -> Vec<String> {
        scan(svg)
            .map(|issues| issues.into_iter().map(|i| i.message).collect())
            .unwrap_or_else(|e| vec![e.to_string()])
    }

    const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 200">"#;

    #[test]
    fn sibling_figures_have_independent_node_scopes() {
        let card = r#"<rect data-node="a" x="20" y="20" width="100" height="60"/>"#;
        let other = r#"<rect data-node="b" x="110" y="30" width="60" height="30"/>"#;
        let page =
            |extra: &str| format!("<body>\n{HEAD}{card}</svg>\n{HEAD}{card}{extra}</svg>\n</body>");
        assert!(scan(&page("")).unwrap().is_empty());
        let issues = scan(&page(other)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].line, 3);
        assert!(issues[0].message.contains("노드 'a'와 'b'가 겹칩니다"));
    }

    #[test]
    fn attached_edges_between_separate_nodes_pass() {
        let svg = format!(
            "{HEAD}<rect data-node=\"a\" x=\"10\" y=\"50\" width=\"100\" height=\"60\"/>\
             <rect data-node=\"b\" x=\"250\" y=\"50\" width=\"100\" height=\"60\"/>\
             <line data-edge=\"ab\" data-from=\"a\" data-to=\"b\" x1=\"114\" y1=\"80\" x2=\"246\" y2=\"80\"/>\
             <rect data-label-for=\"ab\" x=\"150\" y=\"60\" width=\"50\" height=\"16\"/></svg>"
        );
        assert_eq!(messages(&svg), Vec::<String>::new());
    }

    #[test]
    fn crossing_detached_and_overlapping_geometry_fail() {
        let svg = format!(
            "{HEAD}<rect data-node=\"a\" x=\"10\" y=\"50\" width=\"100\" height=\"60\"/>\
             <rect data-node=\"m\" x=\"150\" y=\"40\" width=\"40\" height=\"80\"/>\
             <rect data-node=\"b\" x=\"250\" y=\"50\" width=\"100\" height=\"60\"/>\
             <rect data-node=\"c\" x=\"300\" y=\"90\" width=\"50\" height=\"50\"/>\
             <line data-edge=\"ab\" data-from=\"a\" data-to=\"b\" x1=\"60\" y1=\"80\" x2=\"246\" y2=\"80\"/>\
             <line data-from=\"a\" data-to=\"b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"/></svg>"
        );
        let found = messages(&svg);
        let overlap = concat!(
            "노드 'b'와 'c'가 겹칩니다 [250.0, 50.0, 350.0, 110.0] / ",
            "[300.0, 90.0, 350.0, 140.0]. 간격을 늘리세요"
        );
        assert!(found.iter().any(|m| m == overlap), "{found:?}");
        assert!(
            found.iter().any(|m| m.contains("노드 'a'의 바깥쪽")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|m| m.contains("노드 'm'를 가로지릅니다")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|m| m.contains("data-edge 표식이 필요")),
            "{found:?}"
        );
    }

    #[test]
    fn markers_need_direct_rectangles_and_lines() {
        let svg = format!(
            "{HEAD}<g transform=\"translate(5 0)\"><rect data-node=\"a\" x=\"0\" y=\"0\" width=\"5\" height=\"5\"/></g>\
             <circle data-node=\"b\" cx=\"1\" cy=\"1\" r=\"1\"/>\
             <path data-edge=\"p\" data-from=\"a\" data-to=\"b\" d=\"M0 0L1 1\"/>\
             <rect data-label-for=\"zz\" x=\"100\" y=\"100\" width=\"5\" height=\"5\"/></svg>"
        );
        let found = messages(&svg);
        assert!(
            found.iter().any(|m| m.contains("transform/style")),
            "{found:?}"
        );
        assert!(found.iter().any(|m| m.contains("rect 요소")), "{found:?}");
        assert!(
            found.iter().any(|m| m.contains("line/polyline")),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|m| m.contains("'zz'에 맞는 연결선이 없습니다")),
            "{found:?}"
        );
    }

    #[test]
    fn coordinate_lists_follow_the_upstream_number_grammar() {
        assert_eq!(numbers("1,2 3.5 -.5e1"), Ok(vec![1.0, 2.0, 3.5, -5.0]));
        assert!(numbers("10px").is_err());
        assert!(numbers("").is_err());
    }
}
