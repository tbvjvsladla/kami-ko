//! 14종의 유형 계약. SVG의 `data-*` 선언을 실제 좌표·채움과 대조한다.
//!
//! 공통 `visual-check`(문서 구조·글꼴·외부 참조)를 통과한 SVG에만 적용한다. 계약이 없는
//! 기존 40종과 candlestick은 그대로 통과한다. 검사는 선언과 그림의 일관성을 보며, 원고의
//! 사실이 참인지나 실물 지면의 가독성은 증명하지 않는다.
mod architecture_delta;
mod axonometric_plan;
mod event_modeling;
mod exploded;
mod git_graph;
mod heatmap;
mod iso;
mod packet;
mod procedure;
mod requirement_traceability;
mod sbgn;
mod schedule_network;
mod service_blueprint;
mod steps;
mod unit_grid;

use roxmltree::{Document, Node};

/// Kami 강조색(ink-blue). 포컬 표기와 연결선 잉크가 같은 계열이라 색만으로 포컬을 세지 않는다.
pub(super) const ACCENT: Rgb = Rgb(0x1b, 0x36, 0x5d);
/// Kami 지면색. 반투명 채움과 대비 계산의 바탕이다.
pub(super) const PAPER: Rgb = Rgb(0xf5, 0xf4, 0xed);

type Rule = fn(&Document<'_>, &mut Findings) -> Result<(), String>;

/// `kind`의 유형 계약을 검사한다. 계약이 없는 유형은 `Ok`다.
///
/// # Errors
///
/// SVG를 해석할 수 없거나 계약 위반이 하나라도 있으면 위반 목록을 한 줄씩 담아 돌려준다.
pub fn check(kind: &str, svg: &str) -> Result<(), String> {
    let rule: Rule = match kind {
        "architecture-delta" => architecture_delta::check,
        "axonometric-plan" => axonometric_plan::check,
        "event-modeling" => event_modeling::check,
        "exploded" => exploded::check,
        "git-graph" => git_graph::check,
        "heatmap" => heatmap::check,
        "requirement-traceability" => requirement_traceability::check,
        "sbgn" => sbgn::check,
        "schedule-network" => schedule_network::check,
        "service-blueprint" => service_blueprint::check,
        "packet-structure" => packet::check,
        "procedure-chart" => procedure::check,
        "steps" => steps::check,
        "unit-grid" => unit_grid::check,
        _ => return Ok(()),
    };
    let document =
        Document::parse(svg).map_err(|e| format!("{kind} 유형 계약: SVG 해석 실패: {e}"))?;
    // 문서 밖 스타일이나 ID로 지정한 애니메이션도 라벨을 바꿀 수 있다.
    if matches!(kind, "packet-structure" | "procedure-chart")
        && document.descendants().any(|n| {
            n.pi().is_some_and(|pi| pi.target == "xml-stylesheet")
                || matches!(
                    n.tag_name().name(),
                    "style"
                        | "animate"
                        | "animateMotion"
                        | "animateTransform"
                        | "animateColor"
                        | "set"
                        | "discard"
                )
        })
    {
        return Err(format!("{kind}: 필수 표시 요소는 정적 SVG로 작성하세요"));
    }
    let mut findings = Findings::default();
    if let Err(reason) = rule(&document, &mut findings) {
        findings.push(reason);
    }
    if findings.0.is_empty() {
        Ok(())
    } else {
        Err(format!("{kind} 유형 계약 실패\n{}", findings.0.join("\n")))
    }
}

/// 한 유형 검사에서 모은 위반. 해석 불가 같은 중단 사유는 검사 함수의 `Err`로 따로 낸다.
#[derive(Default)]
pub(super) struct Findings(Vec<String>);

impl Findings {
    pub(super) fn push(&mut self, message: String) {
        self.0.push(message);
    }

    pub(super) fn require(&mut self, holds: bool, message: impl FnOnce() -> String) {
        if !holds {
            self.0.push(message());
        }
    }
}

pub(super) type Point = (f64, f64);

/// 좌표 비교 허용오차. 손으로 쓴 SVG의 반올림만 흡수하고 배치 오류는 잡는다.
pub(super) const EPS: f64 = 0.5;

pub(super) fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

pub(super) fn near_point(a: Point, b: Point, tolerance: f64) -> bool {
    near(a.0, b.0, tolerance) && near(a.1, b.1, tolerance)
}

/// `attr` 속성을 가진 모든 요소(문서 순서).
pub(super) fn tagged<'a, 'input>(doc: &'a Document<'input>, attr: &str) -> Vec<Node<'a, 'input>> {
    doc.descendants()
        .filter(|n| n.is_element() && n.has_attribute(attr))
        .collect()
}

/// `node` 아래(자신 제외)에서 `attr` 속성을 가진 요소.
pub(super) fn tagged_in<'a, 'input>(node: Node<'a, 'input>, attr: &str) -> Vec<Node<'a, 'input>> {
    node.descendants()
        .skip(1)
        .filter(|n| n.is_element() && n.has_attribute(attr))
        .collect()
}

/// 요소를 위반 메시지에서 찾을 수 있게 태그와 대표 속성으로 이름 붙인다.
pub(super) fn describe(node: Node<'_, '_>) -> String {
    let key = node
        .attributes()
        .find(|a| a.name().starts_with("data-") || a.name() == "id")
        .map(|a| format!(" {}=\"{}\"", a.name(), a.value()))
        .unwrap_or_default();
    format!("<{}{key}> {}행", node.tag_name().name(), line(node))
}

pub(super) fn line(node: Node<'_, '_>) -> u32 {
    node.document().text_pos_at(node.range().start).row
}

/// 비어 있지 않은 필수 속성.
pub(super) fn attr<'a>(node: Node<'a, '_>, name: &str) -> Result<&'a str, String> {
    node.attribute(name)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{}: {name} 속성이 필요합니다", describe(node)))
}

/// 숫자 하나인 필수 속성.
pub(super) fn number(node: Node<'_, '_>, name: &str) -> Result<f64, String> {
    match numbers(node, name)?.as_slice() {
        [value] => Ok(*value),
        _ => Err(format!(
            "{}: {name}에는 숫자 하나가 필요합니다",
            describe(node)
        )),
    }
}

/// 숫자 목록인 필수 속성(공백·쉼표 구분).
pub(super) fn numbers(node: Node<'_, '_>, name: &str) -> Result<Vec<f64>, String> {
    crate::geometry::numbers(attr(node, name)?)
        .map_err(|e| format!("{}: {name}: {e}", describe(node)))
}

/// 0 이상 정수인 필수 속성.
pub(super) fn index(node: Node<'_, '_>, name: &str) -> Result<usize, String> {
    attr(node, name)?
        .parse()
        .map_err(|_| format!("{}: {name}에는 0 이상의 정수가 필요합니다", describe(node)))
}

/// 하위 글자 전체를 이어 붙이고 앞뒤 공백을 지운다.
pub(super) fn text(node: Node<'_, '_>) -> String {
    node.descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn require_visible(node: Node<'_, '_>) -> Result<(), String> {
    for el in node.ancestors().filter(Node::is_element) {
        if matches!(
            el.tag_name().name(),
            "defs"
                | "symbol"
                | "marker"
                | "clipPath"
                | "mask"
                | "pattern"
                | "title"
                | "desc"
                | "metadata"
        ) || el.attribute("display").map(str::trim) == Some("none")
            || matches!(
                el.attribute("visibility").map(str::trim),
                Some("hidden" | "collapse")
            )
            || (el.has_attribute("opacity") && number(el, "opacity")? <= 0.)
        {
            return Err(format!("{}: 필수 표시 요소 숨김", describe(el)));
        }
    }
    Ok(())
}

// 검사한 text 기준점에서 그대로 이어 쓰는 tspan만 허용한다.
// 위치·가시성에 영향을 줄 수 있는 미지원 속성은 추측하지 않는다.
fn label_attributes(el: Node<'_, '_>) -> Result<(), String> {
    for a in el.attributes() {
        let value = a.value().trim();
        let supported = match a.name() {
            name if name.starts_with("data-") || name.starts_with("aria-") => true,
            "id" | "role" | "class" | "lang" | "space" | "font-weight" | "font-style"
            | "text-anchor" | "fill" | "stroke" | "stroke-width" | "stroke-opacity" => true,
            "width" | "height" | "viewBox" | "preserveAspectRatio" | "version" => {
                el == el.document().root_element()
            }
            "x" | "y" => el.has_tag_name("text"),
            "visibility" => value.eq_ignore_ascii_case("visible"),
            "display" => matches!(value, "inline" | "block"),
            "opacity" | "fill-opacity" => value.parse::<f64>().is_ok_and(|v| v > 0. && v <= 1.),
            "font-size" | "font-family" => true,
            _ => false,
        };
        if !supported {
            return Err(format!(
                "{}: 필수 표시 요소 검증 불가 {}={value}",
                describe(el),
                a.name()
            ));
        }
    }
    Ok(())
}

fn required_text(node: Node<'_, '_>) -> Result<String, String> {
    const SVG: &str = "http://www.w3.org/2000/svg";
    if !node.has_tag_name((SVG, "text")) {
        return Err(format!("{}: SVG text 필요", describe(node)));
    }
    require_visible(node)?;
    for parent in node.ancestors().skip(1).filter(Node::is_element) {
        if parent != node.document().root_element() && !parent.has_tag_name((SVG, "g")) {
            return Err(format!(
                "{}: 필수 표시 요소 상위 구조 오류",
                describe(parent)
            ));
        }
        label_attributes(parent)?;
    }
    for part in node.descendants().filter(Node::is_element) {
        if part != node && !part.has_tag_name((SVG, "tspan")) {
            return Err(format!(
                "{}: 필수 표시 요소에는 tspan만 허용",
                describe(part)
            ));
        }
        require_visible(part)?;
        label_attributes(part)?;
        if !part.children().any(|c| c.is_text()) {
            continue;
        }
        let inherited = |key: &str| part.ancestors().find_map(|n| n.attribute(key));
        let size = inherited("font-size").and_then(|v| v.trim().parse::<f64>().ok());
        if !size.is_some_and(|v| v.is_finite() && v >= 16.)
            || !inherited("font-family").is_some_and(|v| v.contains("Pretendard"))
        {
            return Err(format!(
                "{}: 필수 표시 요소는 Pretendard 및 font-size 16 이상 필요",
                describe(part)
            ));
        }
        if fill(part)?.1 <= 0. {
            return Err(format!("{}: 필수 표시 요소 숨김", describe(part)));
        }
    }
    Ok(text(node))
}

pub(super) fn is_focal(node: Node<'_, '_>) -> bool {
    node.attribute("data-focal") == Some("true")
}

/// SVG 사용자 좌표의 축 정렬 사각형.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub(super) left: f64,
    pub(super) top: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

impl Rect {
    /// `<rect>`의 x·y·width·height. x·y가 없으면 SVG 기본값 0이다.
    pub(super) fn of(node: Node<'_, '_>) -> Result<Self, String> {
        if node.tag_name().name() != "rect" {
            return Err(format!("{}: 사각형(rect)이 필요합니다", describe(node)));
        }
        let optional = |key: &str| {
            if node.has_attribute(key) {
                number(node, key)
            } else {
                Ok(0.0)
            }
        };
        Ok(Self {
            left: optional("x")?,
            top: optional("y")?,
            width: number(node, "width")?,
            height: number(node, "height")?,
        })
    }

    /// `x y width height` 네 숫자로 쓴 선언 속성(예: `data-rect`).
    pub(super) fn declared(node: Node<'_, '_>, name: &str) -> Result<Self, String> {
        match numbers(node, name)?.as_slice() {
            [left, top, width, height] if *width >= 0.0 && *height >= 0.0 => Ok(Self {
                left: *left,
                top: *top,
                width: *width,
                height: *height,
            }),
            _ => Err(format!(
                "{}: {name}에는 x y 폭 높이가 필요합니다",
                describe(node)
            )),
        }
    }

    pub(super) fn right(&self) -> f64 {
        self.left + self.width
    }

    pub(super) fn bottom(&self) -> f64 {
        self.top + self.height
    }

    pub(super) fn center(&self) -> Point {
        (self.left + self.width / 2.0, self.top + self.height / 2.0)
    }

    pub(super) fn contains(&self, point: Point, tolerance: f64) -> bool {
        self.left - tolerance <= point.0
            && point.0 <= self.right() + tolerance
            && self.top - tolerance <= point.1
            && point.1 <= self.bottom() + tolerance
    }

    pub(super) fn within(&self, outer: &Self, tolerance: f64) -> bool {
        outer.contains((self.left, self.top), tolerance)
            && outer.contains((self.right(), self.bottom()), tolerance)
    }

    /// 내부가 겹친다. 변을 맞댄 것은 겹침이 아니다.
    pub(super) fn overlaps(&self, other: &Self) -> bool {
        self.left.max(other.left) < self.right().min(other.right())
            && self.top.max(other.top) < self.bottom().min(other.bottom())
    }

    /// 점에서 사각형 둘레까지의 거리가 `tolerance` 이내다.
    pub(super) fn on_border(&self, point: Point, tolerance: f64) -> bool {
        let (x, y) = point;
        let outside_x = (self.left - x).max(x - self.right()).max(0.0);
        let outside_y = (self.top - y).max(y - self.bottom()).max(0.0);
        let distance = if outside_x > 0.0 || outside_y > 0.0 {
            outside_x.hypot(outside_y)
        } else {
            (x - self.left)
                .min(self.right() - x)
                .min(y - self.top)
                .min(self.bottom() - y)
        };
        distance <= tolerance
    }

    pub(super) fn bounding(points: &[Point]) -> Option<Self> {
        let first = points.first()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
        for (x, y) in points {
            x0 = x0.min(*x);
            y0 = y0.min(*y);
            x1 = x1.max(*x);
            y1 = y1.max(*y);
        }
        Some(Self {
            left: x0,
            top: y0,
            width: x1 - x0,
            height: y1 - y0,
        })
    }
}

/// 루트 viewBox.
pub(super) fn view_box(doc: &Document<'_>) -> Result<Rect, String> {
    let root = doc.root_element();
    match numbers(root, "viewBox")?.as_slice() {
        [left, top, width, height] => Ok(Rect {
            left: *left,
            top: *top,
            width: *width,
            height: *height,
        }),
        _ => Err("viewBox에는 숫자 네 개가 필요합니다".into()),
    }
}

/// 직속 자식 중 `data-role="bounds"` 사각형.
pub(super) fn bounds(node: Node<'_, '_>) -> Result<Rect, String> {
    let found = node
        .children()
        .find(|c| c.is_element() && c.attribute("data-role") == Some("bounds"))
        .ok_or_else(|| {
            format!(
                "{}: 직속 rect data-role=\"bounds\"가 필요합니다",
                describe(node)
            )
        })?;
    Rect::of(found)
}

/// 직속 자식 중 첫 사각형.
pub(super) fn first_rect(node: Node<'_, '_>) -> Result<Rect, String> {
    let found = node
        .children()
        .find(|c| c.is_element() && c.tag_name().name() == "rect")
        .ok_or_else(|| format!("{}: 직속 rect가 필요합니다", describe(node)))?;
    Rect::of(found)
}

/// `allowed`가 허락하지 않은 `transform`을 거부한다. 검사는 속성 좌표를 그대로 읽기 때문이다.
pub(super) fn forbid_transform(
    doc: &Document<'_>,
    out: &mut Findings,
    allowed: impl Fn(Node<'_, '_>) -> bool,
) {
    for node in tagged(doc, "transform") {
        out.require(allowed(node), || {
            format!(
                "{}: 검사 좌표를 옮기는 transform은 쓰지 않습니다. 좌표에 직접 반영하세요",
                describe(node)
            )
        });
    }
}

/// 8비트 sRGB 색.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rgb(pub(super) u8, pub(super) u8, pub(super) u8);

/// `#rgb`·`#rrggbb`·`rgb()`·`rgba()` 색과 그 알파. 그 밖의 값(`none`, `url(#..)`)은 `None`이다.
pub(super) fn paint(value: &str) -> Option<(Rgb, f64)> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let full = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 => hex.to_owned(),
            _ => return None,
        };
        let channel = |at: usize| u8::from_str_radix(full.get(at..at + 2)?, 16).ok();
        return Some((Rgb(channel(0)?, channel(2)?, channel(4)?), 1.0));
    }
    let lower = value.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let channel = |at: usize| parts.get(at)?.parse::<u8>().ok();
    let alpha = match parts.len() {
        3 => 1.0,
        4 => parts[3]
            .parse::<f64>()
            .ok()
            .filter(|a| (0.0..=1.0).contains(a))?,
        _ => return None,
    };
    Some((Rgb(channel(0)?, channel(1)?, channel(2)?), alpha))
}

/// 요소와 조상의 `opacity`를 곱한 값과 가장 가까운 `fill-opacity`의 곱.
pub(super) fn fill_alpha(node: Node<'_, '_>) -> Result<f64, String> {
    let mut alpha = 1.0;
    let mut fill_opacity = None;
    for n in node.ancestors().filter(|n| n.is_element()) {
        if n.has_attribute("opacity") {
            alpha *= number(n, "opacity")?;
        }
        if fill_opacity.is_none() && n.has_attribute("fill-opacity") {
            fill_opacity = Some(number(n, "fill-opacity")?);
        }
    }
    let total = alpha * fill_opacity.unwrap_or(1.0);
    if (0.0..=1.0).contains(&total) {
        Ok(total)
    } else {
        Err(format!("{}: 불투명도는 0~1이어야 합니다", describe(node)))
    }
}

/// 요소에 적용되는 `fill` 색과 실효 불투명도. 조상에서 상속한 fill도 따른다.
pub(super) fn fill(node: Node<'_, '_>) -> Result<(Rgb, f64), String> {
    let value = node
        .ancestors()
        .find_map(|n| n.attribute("fill"))
        .unwrap_or("#000000");
    let (rgb, alpha) =
        paint(value).ok_or_else(|| format!("{}: 해석할 수 없는 fill {value}", describe(node)))?;
    Ok((rgb, alpha * fill_alpha(node)?))
}

/// 반투명 색을 바탕 위에 합성한 색.
pub(super) fn composite(color: Rgb, alpha: f64, under: Rgb) -> Rgb {
    let mix = |c: u8, u: u8| (f64::from(c) * alpha + f64::from(u) * (1.0 - alpha)).round() as u8;
    Rgb(
        mix(color.0, under.0),
        mix(color.1, under.1),
        mix(color.2, under.2),
    )
}

/// WCAG 2 대비율.
pub(super) fn contrast(a: Rgb, b: Rgb) -> f64 {
    let luminance = |c: Rgb| {
        let linear = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.039_28 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2)
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// 절대 경로 명령 하나와 그 끝점.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Step {
    pub(super) op: char,
    pub(super) end: Point,
}

/// 한 subpath의 절대 경로를 읽는다. 첫 명령은 `M`, 그 밖은 `allowed`의 대문자만 허용한다.
pub(super) fn path(node: Node<'_, '_>, allowed: &str) -> Result<Vec<Step>, String> {
    let d = attr(node, "d")?;
    let fail = |why: &str| format!("{}: 경로 d {why}", describe(node));
    let mut groups: Vec<(char, &str)> = Vec::new();
    let mut start = None;
    for (at, c) in d.char_indices() {
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            if let Some((op, from)) = start {
                groups.push((op, &d[from..at]));
            }
            start = Some((c, at + 1));
        }
    }
    if let Some((op, from)) = start {
        groups.push((op, &d[from..]));
    }
    let mut steps: Vec<Step> = Vec::new();
    let mut current = (0.0, 0.0);
    for (i, (op, args)) in groups.into_iter().enumerate() {
        if (i == 0) != (op == 'M') {
            return Err(fail("는 M으로 시작하는 subpath 하나여야 합니다"));
        }
        if op != 'M' && op != 'Z' && !allowed.contains(op) {
            return Err(fail(&format!(
                "에 허용하지 않은 명령 {op}이 있습니다(절대 명령 {allowed}만)"
            )));
        }
        let values = if op == 'Z' {
            if !args.trim().is_empty() {
                return Err(fail("의 Z 뒤에 숫자가 있습니다"));
            }
            Vec::new()
        } else {
            crate::geometry::numbers(args).map_err(|e| fail(&e))?
        };
        let arity = match op {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'Q' => 4,
            'C' => 6,
            'A' => 7,
            'Z' => 0,
            _ => return Err(fail(&format!("에 허용하지 않은 명령 {op}이 있습니다"))),
        };
        if op == 'Z' {
            let first = steps.first().map_or(current, |s| s.end);
            steps.push(Step { op, end: first });
            current = first;
            continue;
        }
        if values.is_empty() || values.len() % arity != 0 {
            return Err(fail(&format!("의 {op} 인자 개수가 맞지 않습니다")));
        }
        for (j, chunk) in values.chunks(arity).enumerate() {
            let op = if op == 'M' && j > 0 { 'L' } else { op };
            current = match op {
                'H' => (chunk[0], current.1),
                'V' => (current.0, chunk[0]),
                _ => (chunk[arity - 2], chunk[arity - 1]),
            };
            steps.push(Step { op, end: current });
        }
    }
    if steps.len() < 2 {
        return Err(fail("에는 시작점과 선분이 필요합니다"));
    }
    Ok(steps)
}

/// `"x y"` 두 숫자 선언.
pub(super) fn point_attr(node: Node<'_, '_>, name: &str) -> Result<Point, String> {
    match numbers(node, name)?.as_slice() {
        [x, y] => Ok((*x, *y)),
        _ => Err(format!(
            "{}: {name}에는 x y 두 숫자가 필요합니다",
            describe(node)
        )),
    }
}

/// 글자 안에 인쇄된 숫자들(천 단위 쉼표 허용). 단위·한글이 붙어 있어도 숫자만 읽는다.
pub(super) fn printed_numbers(text: &str) -> Vec<f64> {
    let mut found = Vec::new();
    let mut current = String::new();
    let mut flush = |current: &mut String| {
        let cleaned: String = current.trim_end_matches(['.', ',']).replace(',', "");
        if let Ok(value) = cleaned.parse::<f64>() {
            found.push(value);
        }
        current.clear();
    };
    for c in text.chars() {
        if c.is_ascii_digit() || (!current.is_empty() && (c == '.' || c == ',')) {
            current.push(c);
        } else {
            flush(&mut current);
        }
    }
    flush(&mut current);
    found
}

/// `data-focal` 개수가 `limit` 이하인지 본다.
pub(super) fn focal_limit(nodes: &[Node<'_, '_>], limit: usize, what: &str, out: &mut Findings) {
    let count = nodes.iter().filter(|n| is_focal(**n)).count();
    out.require(count <= limit, || {
        format!("포컬 {what}은 {limit}개 이하여야 합니다: {count}개")
    });
}

#[cfg(test)]
pub(super) mod fixture {
    use std::fs;
    use std::path::PathBuf;

    /// 갤러리 견본 SVG 원문.
    pub(crate) fn svg(stem: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/visuals/gallery")
            .join(format!("{stem}.svg"));
        fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("견본 {} 읽기 실패: {e}", path.display()))
    }

    /// 견본이 통과하고, 한 곳을 바꾼 변형은 `needle`을 포함한 위반으로 실패하는지 본다.
    pub(crate) fn rejects(kind: &str, stem: &str, from: &str, to: &str, needle: &str) {
        let original = svg(stem);
        assert!(
            original.contains(from),
            "{stem}: 변형 대상 문자열 없음: {from}"
        );
        let changed = original.replacen(from, to, 1);
        match super::check(kind, &changed) {
            Ok(()) => panic!("{stem}: 변형 `{from}` → `{to}`를 통과시킴"),
            Err(e) => assert!(
                e.contains(needle),
                "{stem}: 기대한 위반 `{needle}` 없음:\n{e}"
            ),
        }
    }

    pub(crate) fn passes(kind: &str) {
        for suffix in ["", "-boundary"] {
            let stem = format!("{kind}{suffix}");
            if let Err(e) = super::check(kind, &svg(&stem)) {
                panic!("{stem} 견본이 계약을 통과해야 합니다:\n{e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_and_procedure_examples_bind_text_to_geometry() {
        for (kind, svg, old, invalid) in [
            (
                "packet-structure",
                include_str!("../../../../assets/visuals/packet-structure.svg"),
                "4–15 / 12b",
                "4–16 / 12b",
            ),
            (
                "procedure-chart",
                include_str!("../../../../assets/visuals/procedure-chart.svg"),
                "합계 15분",
                "합계 14분",
            ),
        ] {
            check(kind, svg).expect("배포 예제");
            assert!(check(kind, &svg.replace(old, invalid)).is_err());
        }
    }

    #[test]
    fn paths_keep_one_absolute_subpath() {
        let doc = Document::parse(r#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0H10V5L20 5Z"/><path d="M0 0L1 1M2 2L3 3"/><path d="m0 0l1 1"/></svg>"#)
            .expect("고정 문서");
        let paths: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("path"))
            .collect();
        let ends: Vec<Point> = path(paths[0], "LHV")
            .expect("절대 경로")
            .iter()
            .map(|s| s.end)
            .collect();
        assert_eq!(
            ends,
            [
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 5.0),
                (20.0, 5.0),
                (0.0, 0.0)
            ]
        );
        assert!(path(paths[1], "L").is_err());
        assert!(path(paths[2], "L").is_err());
    }

    #[test]
    fn paint_reads_hex_and_rgba_and_contrast_matches_wcag() {
        assert_eq!(paint("#1B365D"), Some((ACCENT, 1.0)));
        assert_eq!(paint("rgba(20,20,19,0.25)"), Some((Rgb(20, 20, 19), 0.25)));
        assert_eq!(paint("url(#a)"), None);
        let ratio = contrast(Rgb(0, 0, 0), Rgb(255, 255, 255));
        assert!((ratio - 21.0).abs() < 1e-9);
    }

    #[test]
    fn kinds_without_contract_pass_unchanged() {
        assert!(check("bar", "not xml").is_ok());
    }
}
