//! JSON 스펙에서 결정적으로 만드는 데이터 차트와 그 drift 검사.
//!
//! 막대 높이·눈금 좌표를 손으로 놓는 곳에서 틀린 수치가 조용히 생긴다. 그래서
//! 기하는 여기서만 계산한다. 차트는 루트의 `data-kami-spec`에 자기 스펙을 지니고,
//! [`compare`]는 그 스펙으로 다시 만든 그림과 실제 그림을 비교해 손으로 고친 라벨이나
//! 오래된 막대를 찾아낸다.
//!
//! 상류 Kami 1.20.0 `scripts/chart.py`의 스펙·한도·눈금·크기 규칙을 옮겼다. kami-ko의
//! SVG 계약(글자 16 좌표 단위 이상, Pretendard, `<title>`·`<desc>`)을 지키려고 Kami
//! 기하 전체를 [`SCALE`]배로 키운다. 같은 열 폭에 놓으면 물리 크기는 Kami와 같다.
//! 중국어 단어·글꼴과 donut 유형은 kami-ko 범위 밖이라 옮기지 않았다.
use serde_json::{Map, Value};
use std::fmt;

/// Kami 눈금 글자 11 단위를 kami-ko 최소 글자 16 단위로 맞추는 배율.
pub const SCALE: f64 = 16.0 / 11.0;

const PARCHMENT: &str = "#f5f4ed";
const NEAR_BLACK: &str = "#141413";
const CHARCOAL: &str = "#4d4c48";
const OLIVE: &str = "#504e49";
const STONE: &str = "#6b6a64";
const LIGHT_STONE: &str = "#b8b7b0";
const BRAND: &str = "#1B365D";
const GRID: &str = "#e8e6dc";
const SERIES: [&str; 3] = [BRAND, OLIVE, STONE];
const FONT: &str = "Pretendard, sans-serif";

// 모든 차트가 같은 배치를 쓴다(Kami 단위). 680 단위 차트를 약 170mm 열에 놓으면
// 12 단위 라벨이 약 8.5pt로 인쇄된다.
const TOP: f64 = 24.0;
const BASE: f64 = 224.0;
const PLOT_H: f64 = BASE - TOP;
const LABEL_Y: f64 = BASE + 22.0;
const LEGEND_Y: f64 = BASE + 44.0;
const FS_TICK: f64 = 11.0;
const FS_LABEL: f64 = 12.0;
const FS_VALUE: f64 = 12.0;
const FS_LEGEND: f64 = 12.0;
const FS_NOTE: f64 = 11.0;

/// 스펙이 차트 계약을 어겼다.
#[derive(Debug)]
pub struct ChartError(String);

impl fmt::Display for ChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ChartError {}

type ChartResult<T> = Result<T, ChartError>;

fn fail<T>(message: impl Into<String>) -> ChartResult<T> {
    Err(ChartError(message.into()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartKind {
    Bar,
    Line,
    Hbar,
    Candlestick,
    Waterfall,
}

impl ChartKind {
    const ALL: [Self; 5] = [
        Self::Bar,
        Self::Line,
        Self::Hbar,
        Self::Candlestick,
        Self::Waterfall,
    ];

    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// 스펙의 `type`과 SVG의 `data-kami-chart` 값.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Line => "line",
            Self::Hbar => "hbar",
            Self::Candlestick => "candlestick",
            Self::Waterfall => "waterfall",
        }
    }

    /// 이 차트를 담는 `visual` 계약의 유형 ID. 가로 막대는 bar 유형의 변형이다.
    pub fn visual_kind(self) -> &'static str {
        match self {
            Self::Bar | Self::Hbar => "bar",
            Self::Line => "line",
            Self::Candlestick => "candlestick",
            Self::Waterfall => "waterfall",
        }
    }

    /// (최대 항목 수, 최대 계열 수).
    fn limits(self) -> (usize, usize) {
        match self {
            Self::Bar => (8, 3),
            Self::Line => (12, 3),
            Self::Hbar => (12, 1),
            Self::Candlestick => (30, 1),
            Self::Waterfall => (8, 1),
        }
    }
}

/// 생성한 차트. 크기는 SVG viewBox 단위다.
#[derive(Debug)]
pub struct Chart {
    pub kind: ChartKind,
    pub svg: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Ko,
    En,
}

struct Words {
    up: &'static str,
    down: &'static str,
    increase: &'static str,
    decrease: &'static str,
    total: &'static str,
}

impl Lang {
    fn words(self) -> Words {
        match self {
            Self::Ko => Words {
                up: "상승",
                down: "하락",
                increase: "증가",
                decrease: "감소",
                total: "합계",
            },
            Self::En => Words {
                up: "Up (close above open)",
                down: "Down (close below open)",
                increase: "Increase",
                decrease: "Decrease",
                total: "Total",
            },
        }
    }
}

// ------------------------------------------------------------------ 보조 함수

/// 좌표 글자: Kami 단위 값을 배율로 키워 소수 한 자리로 쓰고 끝의 0을 뗀다.
fn n(value: f64) -> String {
    coordinate(value * SCALE)
}

fn coordinate(value: f64) -> String {
    let text = format!("{value:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name.strip_prefix('#').and_then(|code| {
                    match code.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => code.parse().ok(),
                    }
                    .and_then(char::from_u32)
                }),
            };
            c.map(|c| (c, end + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// 동아시아 넓은 글자(W·F). 글자 폭 추정에만 쓴다.
fn is_wide(c: char) -> bool {
    matches!(u32::from(c),
        0x1100..=0x115F | 0x231A..=0x231B | 0x2329..=0x232A | 0x23E9..=0x23EC | 0x23F0 | 0x23F3
        | 0x25FD..=0x25FE | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1
        | 0x26AA..=0x26AB | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26CE | 0x26D4 | 0x26EA
        | 0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A..=0x270B | 0x2728
        | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF
        | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55 | 0x2E80..=0x303E | 0x3041..=0x33FF
        | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xA000..=0xA4CF | 0xA960..=0xA97F
        | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE10..=0xFE19 | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x16FE0..=0x16FE4 | 0x17000..=0x18CFF
        | 0x1B000..=0x1B2FF | 0x1F004 | 0x1F0CF | 0x1F18E | 0x1F191..=0x1F19A
        | 0x1F200..=0x1F2FF | 0x1F300..=0x1F64F | 0x1F680..=0x1F6FF | 0x1F900..=0x1F9FF
        | 0x1FA70..=0x1FAFF | 0x20000..=0x2FFFD | 0x30000..=0x3FFFD)
}

/// 글자 폭 추정(Kami 단위). 넓은 글자는 1em, 그 밖에는 0.56em.
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|c| if is_wide(c) { size } else { size * 0.56 })
        .sum()
}

/// Python 참·거짓 판정과 같다. 스펙의 선택 플래그에 쓴다.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(number) => number.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(items) => !items.is_empty(),
    }
}

fn number(value: Option<&Value>, at: &str) -> ChartResult<f64> {
    match value.and_then(Value::as_f64) {
        Some(v) if v.is_finite() => Ok(v),
        _ => fail(format!(
            "{at}: 숫자가 필요합니다. 받은 값: {}",
            value.map_or("없음".into(), Value::to_string)
        )),
    }
}

fn label(value: Option<&Value>, at: &str) -> ChartResult<String> {
    match value.and_then(Value::as_str) {
        Some(s) if !s.trim().is_empty() => Ok(s.into()),
        _ => fail(format!("{at}: 라벨은 비어 있지 않은 문자열이어야 합니다")),
    }
}

/// 축 눈금과 값 라벨. 천 단위 쉼표, 음수 부호, 선택적 + 부호.
pub fn fmt_value(value: f64, decimals: usize, prefix: &str, suffix: &str, sign: bool) -> String {
    let body = group_thousands(&format!("{:.decimals$}", value.abs()));
    let negative = value < 0.0 && body.replace(',', "").parse::<f64>().is_ok_and(|v| v != 0.0);
    let lead = if negative {
        "-"
    } else if sign && value > 0.0 {
        "+"
    } else {
        ""
    };
    format!("{lead}{prefix}{body}{suffix}")
}

fn group_thousands(digits: &str) -> String {
    let (whole, fraction) = digits
        .split_once('.')
        .map_or((digits, None), |(w, f)| (w, Some(f)));
    let mut grouped = String::new();
    for (index, c) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if let Some(fraction) = fraction {
        grouped.push('.');
        grouped.push_str(fraction);
    }
    grouped
}

/// [lo, hi]를 1/2/2.5/5 단계의 4~8 눈금 축으로 넓힌다. (하한, 상한, 단계)를 돌려준다.
pub fn nice_scale(lo: f64, hi: f64, include_zero: bool) -> (f64, f64, f64) {
    let (mut lo, mut hi) = (lo, hi);
    if include_zero {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    if hi == lo {
        hi = lo + if lo == 0.0 { 1.0 } else { lo.abs() };
    }
    let raw = (hi - lo) / 6.0;
    let magnitude = 10f64.powi(raw.log10().floor() as i32);
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|step| *step >= raw - 1e-12)
        .unwrap_or(10.0 * magnitude);
    let low = (lo / step + 1e-9).floor() * step;
    let high = (hi / step - 1e-9).ceil() * step;
    (low, high, step)
}

/// 눈금 라벨은 데이터가 아니라 단계의 정밀도를 쓴다(0.0~20.0이 아니라 0~20, 5 단계).
pub fn step_decimals(step: f64) -> usize {
    (0..5)
        .find(|dec| {
            let scaled = step * 10f64.powi(*dec as i32);
            (scaled - scaled.round()).abs() < 1e-9
        })
        .unwrap_or(4)
}

/// 값 라벨의 소수 자리. `decimals`가 정수면 0~4로 자르고, 없으면 데이터에서 최대 2자리.
fn value_decimals(spec: &Map<String, Value>, values: &[f64]) -> usize {
    if let Some(decimals) = spec.get("decimals").and_then(Value::as_i64) {
        return decimals.clamp(0, 4) as usize;
    }
    let digits = |v: f64| {
        // Python repr이 지수 표기를 쓰는 값은 세지 않는다.
        if v != 0.0 && (v.abs() < 1e-4 || v.abs() >= 1e16) {
            return 0;
        }
        let text = format!("{v}");
        text.split_once('.')
            .map_or(0, |(_, fraction)| fraction.trim_end_matches('0').len())
    };
    values.iter().map(|v| digits(*v)).max().unwrap_or(0).min(2)
}

fn canonical(value: &Value) -> String {
    match value {
        Value::Object(items) => {
            let mut keys: Vec<_> = items.keys().collect();
            keys.sort();
            let body: Vec<String> = keys
                .into_iter()
                .map(|key| format!("{}:{}", Value::String(key.clone()), canonical(&items[key])))
                .collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        other => other.to_string(),
    }
}

// ------------------------------------------------------------------ SVG 조립

struct TextStyle<'a> {
    size: f64,
    fill: &'a str,
    anchor: &'a str,
    weight: Option<&'a str>,
    extra: String,
}

impl Default for TextStyle<'_> {
    fn default() -> Self {
        Self {
            size: FS_LABEL,
            fill: NEAR_BLACK,
            anchor: "start",
            weight: None,
            extra: String::new(),
        }
    }
}

/// Kami 단위로 그리고 출력할 때 배율을 곱한다.
struct Canvas {
    kind: ChartKind,
    width: f64,
    height: f64,
    parts: Vec<String>,
}

impl Canvas {
    fn new(kind: ChartKind, width: f64, height: f64) -> Self {
        Self {
            kind,
            width,
            height,
            parts: Vec::new(),
        }
    }

    fn add(&mut self, part: String) {
        self.parts.push(part);
    }

    fn text(&mut self, x: f64, y: f64, value: &str, style: TextStyle<'_>) {
        let mut attrs = format!(
            "x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"{}\" font-family=\"{FONT}\"",
            n(x),
            n(y),
            style.fill,
            n(style.size)
        );
        if style.anchor != "start" {
            attrs.push_str(&format!(" text-anchor=\"{}\"", style.anchor));
        }
        if let Some(weight) = style.weight {
            attrs.push_str(&format!(" font-weight=\"{weight}\""));
        }
        if !style.extra.is_empty() {
            attrs.push(' ');
            attrs.push_str(&style.extra);
        }
        self.add(format!("<text {attrs}>{}</text>", esc(value)));
    }

    fn hline(&mut self, x0: f64, x1: f64, y: f64, stroke: &str, extra: &str) {
        self.add(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke}\" stroke-width=\"{}\"{extra}/>",
            n(x0),
            n(y),
            n(x1),
            n(y),
            n(0.8)
        ));
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str, rx: f64) {
        self.add(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\" rx=\"{}\"/>",
            n(x),
            n(y),
            n(w),
            n(h),
            n(rx)
        ));
    }

    fn render(self, spec: &Value, title: &str, desc: &str) -> Chart {
        let (width, height) = (self.width * SCALE, self.height * SCALE);
        let mut svg = format!(
            "<svg viewBox=\"0 0 {} {}\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"kami-chart-title kami-chart-desc\" data-kami-chart=\"{}\" data-kami-spec=\"{}\">\n",
            coordinate(width),
            coordinate(height),
            self.kind.name(),
            esc(&canonical(spec))
        );
        let head = [
            format!("<title id=\"kami-chart-title\">{}</title>", esc(title)),
            format!("<desc id=\"kami-chart-desc\">{}</desc>", esc(desc)),
            format!(
                "<rect width=\"{}\" height=\"{}\" fill=\"{PARCHMENT}\"/>",
                coordinate(width),
                coordinate(height)
            ),
        ];
        for part in head.iter().chain(&self.parts) {
            svg.push_str("  ");
            svg.push_str(part);
            svg.push('\n');
        }
        svg.push_str("</svg>\n");
        Chart {
            kind: self.kind,
            svg,
            width,
            height,
        }
    }
}

fn square(color: &str) -> impl Fn(f64, f64) -> String + '_ {
    move |x, y| {
        format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{color}\" rx=\"{}\"/>",
            n(x),
            n(y),
            n(12.0),
            n(12.0),
            n(2.0)
        )
    }
}

/// 스펙에서 읽은 공통 선택 항목.
struct Common<'a> {
    spec: &'a Map<String, Value>,
    prefix: &'a str,
    suffix: &'a str,
    unit: Option<&'a str>,
    source: Option<&'a str>,
}

impl<'a> Common<'a> {
    fn read(spec: &'a Map<String, Value>) -> ChartResult<Self> {
        let text = |key: &str| -> ChartResult<&'a str> {
            match spec.get(key) {
                None => Ok(""),
                Some(Value::String(s)) => Ok(s.as_str()),
                Some(_) => fail(format!("{key}: 문자열이어야 합니다")),
            }
        };
        let (prefix, suffix, unit) = (text("prefix")?, text("suffix")?, text("unit")?);
        let source = spec
            .get("source")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        Ok(Self {
            spec,
            prefix,
            suffix,
            unit: Some(unit).filter(|u| !u.is_empty()),
            source,
        })
    }

    fn width(&self, base: f64) -> ChartResult<f64> {
        match self.spec.get("size").map(|v| v.as_str()) {
            None | Some(Some("full")) => Ok(base),
            Some(Some("compact")) => Ok((base * 0.65).round()),
            Some(_) => fail("size는 \"full\" 또는 \"compact\"여야 합니다"),
        }
    }

    /// 그림 영역, 라벨, 선택적 범례 행, 선택적 출처 줄을 더한 높이.
    fn height(&self, legend: bool) -> f64 {
        let height = if legend {
            LEGEND_Y + 32.0
        } else {
            LABEL_Y + 16.0
        };
        height + if self.source.is_some() { 22.0 } else { 0.0 }
    }

    fn lang(&self, labels: &[&str]) -> Lang {
        match self.spec.get("lang").and_then(Value::as_str) {
            Some("ko") => Lang::Ko,
            Some("en") => Lang::En,
            _ if labels
                .iter()
                .flat_map(|l| l.chars())
                .any(|c| matches!(c, '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}')) =>
            {
                Lang::Ko
            }
            _ => Lang::En,
        }
    }

    fn value(&self, v: f64, decimals: usize, sign: bool) -> String {
        fmt_value(v, decimals, self.prefix, self.suffix, sign)
    }

    /// 출처 줄은 높이 계산에서 남긴 마지막 행에 둔다.
    fn source_line(&self, canvas: &mut Canvas) {
        if let Some(source) = self.source {
            let y = canvas.height - 6.0;
            canvas.text(
                0.0,
                y,
                source,
                TextStyle {
                    size: FS_NOTE,
                    fill: STONE,
                    ..TextStyle::default()
                },
            );
        }
    }
}

fn limit(kind: ChartKind, count: usize, series: usize) -> ChartResult<()> {
    let (max_items, max_series) = kind.limits();
    let name = kind.name();
    if count == 0 {
        return fail(format!("{name}: 데이터가 없습니다"));
    }
    if count > max_items {
        return fail(format!("{name}: 항목 {count}개, 최대 {max_items}개"));
    }
    if series > max_series {
        return fail(format!("{name}: 계열 {series}개, 최대 {max_series}개"));
    }
    Ok(())
}

/// 눈금 라벨이 차트 왼쪽 끝에서 시작하도록 그림 영역 왼쪽을 정한다.
fn plot_left(lo: f64, hi: f64, step: f64, unit: Option<&str>) -> f64 {
    let decimals = step_decimals(step);
    let ticks = ((hi - lo) / step).round() as usize;
    let widest = (0..=ticks)
        .map(|i| {
            text_width(
                &fmt_value(lo + i as f64 * step, decimals, "", "", false),
                FS_TICK,
            )
        })
        .fold(0.0, f64::max);
    let caption = if unit.is_some() { 22.0 } else { 0.0 };
    caption + widest + 10.0
}

struct Axis {
    lo: f64,
    hi: f64,
    step: f64,
}

impl Axis {
    fn y(&self, v: f64) -> f64 {
        BASE - (v - self.lo) / (self.hi - self.lo) * PLOT_H
    }

    fn draw(&self, canvas: &mut Canvas, x0: f64, x1: f64, unit: Option<&str>) {
        let decimals = step_decimals(self.step);
        let ticks = ((self.hi - self.lo) / self.step).round() as usize;
        for i in 0..=ticks {
            let v = self.lo + i as f64 * self.step;
            let y = self.y(v);
            canvas.hline(x0, x1, y, GRID, "");
            canvas.text(
                x0 - 8.0,
                y + 4.0,
                &fmt_value(v, decimals, "", "", false),
                TextStyle {
                    size: FS_TICK,
                    fill: STONE,
                    anchor: "end",
                    ..TextStyle::default()
                },
            );
        }
        if let Some(unit) = unit {
            let mid = (TOP + BASE) / 2.0;
            canvas.text(
                8.0,
                mid,
                unit,
                TextStyle {
                    size: FS_NOTE,
                    fill: STONE,
                    anchor: "middle",
                    extra: format!("transform=\"rotate(-90 {} {})\"", n(8.0), n(mid)),
                    ..TextStyle::default()
                },
            );
        }
    }
}

/// 색 사각형 견본과 이름의 범례 행.
fn legend(canvas: &mut Canvas, x0: f64, x1: f64, y: f64, entries: &[(&str, &str)]) {
    canvas.hline(x0, x1, y, GRID, "");
    let mut x = x0;
    for (color, name) in entries {
        canvas.add(square(color)(x, y + 13.0));
        let tx = x + 18.0;
        canvas.text(
            tx,
            y + 24.0,
            name,
            TextStyle {
                size: FS_LEGEND,
                fill: OLIVE,
                ..TextStyle::default()
            },
        );
        x = tx + text_width(name, FS_LEGEND) + 32.0;
    }
}

// --------------------------------------------------------------- bar / line

struct Series {
    name: String,
    values: Vec<f64>,
}

fn python_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        other => other.to_string(),
    }
}

fn series_spec(
    spec: &Map<String, Value>,
    kind: ChartKind,
) -> ChartResult<(Vec<String>, Vec<Series>)> {
    let (Some(Value::Array(categories)), Some(Value::Array(series))) =
        (spec.get("categories"), spec.get("series"))
    else {
        return fail(format!(
            "{}: 'categories'와 비어 있지 않은 'series' 목록이 필요합니다",
            kind.name()
        ));
    };
    if series.is_empty() {
        return fail(format!(
            "{}: 'categories'와 비어 있지 않은 'series' 목록이 필요합니다",
            kind.name()
        ));
    }
    let categories = categories
        .iter()
        .enumerate()
        .map(|(i, c)| label(Some(c), &format!("categories[{i}]")))
        .collect::<ChartResult<Vec<_>>>()?;
    let mut out = Vec::new();
    for (si, s) in series.iter().enumerate() {
        let Some(values) = s.get("values").and_then(Value::as_array) else {
            return fail(format!("series[{si}]: 'values'가 필요합니다"));
        };
        let values = values
            .iter()
            .enumerate()
            .map(|(i, v)| number(Some(v), &format!("series[{si}].values[{i}]")))
            .collect::<ChartResult<Vec<_>>>()?;
        if values.len() != categories.len() {
            return fail(format!(
                "series[{si}]: 범주 {}개에 값 {}개",
                categories.len(),
                values.len()
            ));
        }
        let name = s.get("name").map_or_else(String::new, python_str);
        out.push(Series { name, values });
    }
    limit(kind, categories.len(), out.len())?;
    Ok((categories, out))
}

fn all_values(series: &[Series]) -> Vec<f64> {
    series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .collect()
}

fn min_max(values: &[f64]) -> (f64, f64) {
    values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(*v), hi.max(*v))
        })
}

fn bar(spec: &Map<String, Value>, value: &Value, common: &Common<'_>) -> ChartResult<Chart> {
    let (categories, series) = series_spec(spec, ChartKind::Bar)?;
    let values = all_values(&series);
    let decimals = value_decimals(spec, &values);
    let (lo, hi) = min_max(&values);
    let (lo, hi, step) = nice_scale(lo, hi, true);
    let axis = Axis { lo, hi, step };
    let legend_row = series.len() > 1;
    let mut canvas = Canvas::new(
        ChartKind::Bar,
        common.width(680.0)?,
        common.height(legend_row),
    );
    let x0 = plot_left(lo, hi, step, common.unit);
    let x1 = canvas.width - 4.0;
    axis.draw(&mut canvas, x0, x1, common.unit);
    let zero = axis.y(0.0);
    canvas.hline(x0, x1, zero, NEAR_BLACK, "");
    let (count, lanes) = (categories.len() as f64, series.len());
    let slot = (x1 - x0) / count;
    // 계열 하나는 칸의 약 절반 폭, 묶음 막대는 좁게 두어 범주 사이 간격이 보이게 한다.
    let bar_width = if lanes == 1 {
        56f64.min(slot * 0.5)
    } else {
        32f64.min((slot * 0.7 - 8.0 * (lanes - 1) as f64) / lanes as f64)
    };
    let total = lanes as f64 * bar_width + 8.0 * (lanes - 1) as f64;
    for (i, category) in categories.iter().enumerate() {
        let cx = x0 + slot * (i as f64 + 0.5);
        for (si, s) in series.iter().enumerate() {
            let v = s.values[i];
            let bx = cx - total / 2.0 + si as f64 * (bar_width + 8.0);
            let (top, bottom) = if v >= 0.0 {
                (axis.y(v), zero)
            } else {
                (zero, axis.y(v))
            };
            canvas.rect(bx, top, bar_width, bottom - top, SERIES[si], 2.0);
            let label_y = if v >= 0.0 { top - 4.0 } else { bottom + 12.0 };
            canvas.text(
                bx + bar_width / 2.0,
                label_y,
                &common.value(v, decimals, false),
                TextStyle {
                    size: FS_VALUE,
                    anchor: "middle",
                    weight: (si == 0).then_some("500"),
                    ..TextStyle::default()
                },
            );
        }
        canvas.text(
            cx,
            LABEL_Y,
            category,
            TextStyle {
                anchor: "middle",
                ..TextStyle::default()
            },
        );
    }
    if legend_row {
        let entries: Vec<_> = series
            .iter()
            .enumerate()
            .map(|(i, s)| (SERIES[i], s.name.as_str()))
            .collect();
        legend(&mut canvas, x0, x1, LEGEND_Y, &entries);
    }
    common.source_line(&mut canvas);
    let desc = series_desc(common, &categories, &series, decimals);
    Ok(canvas.render(value, &title(spec)?, &desc))
}

/// (선 굵기, 점선 속성, 채운 점 여부).
const LINE_STYLES: [(f64, &str, bool); 3] = [
    (2.0, "", true),
    (1.5, " stroke-dasharray=\"7.3 4.4\"", false),
    (1.5, " stroke-dasharray=\"2.9 4.4\"", false),
];

fn line(spec: &Map<String, Value>, value: &Value, common: &Common<'_>) -> ChartResult<Chart> {
    let (categories, series) = series_spec(spec, ChartKind::Line)?;
    let values = all_values(&series);
    let decimals = value_decimals(spec, &values);
    let (lo, hi) = min_max(&values);
    let include_zero = lo >= 0.0 && spec.get("zero").is_none_or(truthy);
    let (lo, hi, step) = nice_scale(lo, hi, include_zero);
    let axis = Axis { lo, hi, step };
    let legend_row = series.len() > 1;
    let mut canvas = Canvas::new(
        ChartKind::Line,
        common.width(680.0)?,
        common.height(legend_row),
    );
    let last = |s: &Series| *s.values.last().expect("series_spec가 빈 계열을 거부함");
    let end_width = series
        .iter()
        .map(|s| text_width(&common.value(last(s), decimals, false), FS_VALUE))
        .fold(0.0, f64::max);
    let x0 = plot_left(lo, hi, step, common.unit);
    let x1 = canvas.width - end_width - 12.0;
    let count = categories.len();
    let xs: Vec<f64> = if count == 1 {
        vec![(x0 + x1) / 2.0]
    } else {
        (0..count)
            .map(|i| x0 + i as f64 * (x1 - x0) / (count - 1) as f64)
            .collect()
    };
    axis.draw(&mut canvas, x0, x1, common.unit);
    for x in xs.iter().skip(1).take(count.saturating_sub(2)) {
        canvas.add(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{GRID}\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>",
            n(*x),
            n(TOP),
            n(*x),
            n(BASE),
            n(0.5),
            n(3.0),
            n(4.0)
        ));
    }
    canvas.hline(x0, x1, BASE, NEAR_BLACK, "");
    let mut ends = Vec::new();
    for (si, s) in series.iter().enumerate() {
        let (width, dash, filled) = LINE_STYLES[si];
        let color = SERIES[si];
        let points: Vec<String> = xs
            .iter()
            .zip(&s.values)
            .map(|(x, v)| format!("{},{}", n(*x), n(axis.y(*v))))
            .collect();
        canvas.add(format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\"{dash} stroke-linejoin=\"round\" stroke-linecap=\"round\"/>",
            points.join(" "),
            n(width)
        ));
        for (i, (x, v)) in xs.iter().zip(&s.values).enumerate() {
            let y = axis.y(*v);
            if filled {
                let r = if i == count - 1 { 5.5 } else { 4.0 };
                canvas.add(format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\" stroke=\"{PARCHMENT}\" stroke-width=\"{}\"/>",
                    n(*x),
                    n(y),
                    n(r),
                    n(1.5)
                ));
            } else {
                canvas.add(format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{PARCHMENT}\" stroke=\"{color}\" stroke-width=\"{}\"/>",
                    n(*x),
                    n(y),
                    n(3.5),
                    n(1.5)
                ));
            }
        }
        ends.push((axis.y(last(s)) + 4.0, si, last(s)));
    }
    ends.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // 끝값 라벨은 서로 12 단위 이상 띄운다.
    for i in 1..ends.len() {
        ends[i].0 = ends[i].0.max(ends[i - 1].0 + 12.0);
    }
    let last_x = *xs.last().expect("범주가 하나 이상임");
    for (y, si, v) in ends {
        canvas.text(
            last_x + 8.0,
            y,
            &common.value(v, decimals, false),
            TextStyle {
                size: FS_VALUE,
                fill: SERIES[si],
                weight: (si == 0).then_some("500"),
                ..TextStyle::default()
            },
        );
    }
    for (x, category) in xs.iter().zip(&categories) {
        canvas.text(
            *x,
            LABEL_Y,
            category,
            TextStyle {
                anchor: "middle",
                ..TextStyle::default()
            },
        );
    }
    if legend_row {
        legend_lines(&mut canvas, x0, x1, LEGEND_Y, &series);
    }
    common.source_line(&mut canvas);
    let desc = series_desc(common, &categories, &series, decimals);
    Ok(canvas.render(value, &title(spec)?, &desc))
}

fn legend_lines(canvas: &mut Canvas, x0: f64, x1: f64, y: f64, series: &[Series]) {
    canvas.hline(x0, x1, y, GRID, "");
    let (mut x, cy) = (x0, y + 18.0);
    for (si, s) in series.iter().enumerate() {
        let (width, dash, filled) = LINE_STYLES[si];
        let color = SERIES[si];
        canvas.add(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-width=\"{}\"{dash} stroke-linecap=\"round\"/>",
            n(x),
            n(cy),
            n(x + 24.0),
            n(cy),
            n(width)
        ));
        if filled {
            canvas.add(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\"/>",
                n(x + 12.0),
                n(cy),
                n(3.5)
            ));
        } else {
            canvas.add(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{PARCHMENT}\" stroke=\"{color}\" stroke-width=\"{}\"/>",
                n(x + 12.0),
                n(cy),
                n(3.0),
                n(1.5)
            ));
        }
        canvas.text(
            x + 32.0,
            cy + 4.0,
            &s.name,
            TextStyle {
                size: FS_LEGEND,
                fill: OLIVE,
                ..TextStyle::default()
            },
        );
        x = x + 32.0 + text_width(&s.name, FS_LEGEND) + 32.0;
    }
}

// --------------------------------------------------------------------- hbar

fn items(spec: &Map<String, Value>, kind: ChartKind) -> ChartResult<Vec<(String, f64)>> {
    let Some(Value::Array(items)) = spec.get("items") else {
        return fail(format!("{}: 'items' 목록이 필요합니다", kind.name()));
    };
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if !item.is_object() {
            return fail(format!("items[{i}]: 객체가 필요합니다"));
        }
        out.push((
            label(item.get("label"), &format!("items[{i}]"))?,
            number(item.get("value"), &format!("items[{i}].value"))?,
        ));
    }
    limit(kind, out.len(), 1)?;
    Ok(out)
}

fn hbar(spec: &Map<String, Value>, value: &Value, common: &Common<'_>) -> ChartResult<Chart> {
    let items = items(spec, ChartKind::Hbar)?;
    if items.iter().any(|(_, v)| *v < 0.0) {
        return fail("hbar: 값은 0 이상이어야 합니다");
    }
    let values: Vec<f64> = items.iter().map(|(_, v)| *v).collect();
    let decimals = value_decimals(spec, &values);
    let focus = match spec.get("focus") {
        None => Some(0),
        Some(Value::Null) => None,
        Some(v) => match v.as_u64().map(|i| i as usize) {
            Some(i) if i < items.len() => Some(i),
            _ => return fail("hbar: focus는 항목 번호 또는 null이어야 합니다"),
        },
    };
    let (row, bar_height) = (30.0, 18.0);
    let top = if common.unit.is_some() { 34.0 } else { 10.0 };
    let height =
        top + items.len() as f64 * row + 6.0 + if common.source.is_some() { 26.0 } else { 0.0 };
    let mut canvas = Canvas::new(ChartKind::Hbar, common.width(680.0)?, height);
    let label_width = items
        .iter()
        .map(|(l, _)| text_width(l, FS_LABEL))
        .fold(0.0, f64::max)
        .min(200.0);
    let x0 = label_width + 14.0;
    let vmax = values.iter().copied().fold(0.0, f64::max);
    let vmax = if vmax == 0.0 { 1.0 } else { vmax };
    let labels: Vec<String> = values
        .iter()
        .map(|v| common.value(*v, decimals, false))
        .collect();
    let widest = labels
        .iter()
        .map(|t| text_width(t, FS_VALUE))
        .fold(0.0, f64::max);
    let span = canvas.width - 20.0 - x0 - widest - 10.0;
    if let Some(unit) = common.unit {
        canvas.text(
            x0,
            top - 14.0,
            unit,
            TextStyle {
                size: FS_NOTE,
                fill: STONE,
                ..TextStyle::default()
            },
        );
    }
    for (i, (name, v)) in items.iter().enumerate() {
        let y = top + i as f64 * row;
        let w = v / vmax * span;
        let focused = focus == Some(i);
        canvas.text(
            x0 - 14.0,
            y + 14.0,
            name,
            TextStyle {
                anchor: "end",
                ..TextStyle::default()
            },
        );
        canvas.rect(
            x0,
            y + 1.0,
            w,
            bar_height,
            if focused { BRAND } else { LIGHT_STONE },
            2.0,
        );
        canvas.text(
            x0 + w + 8.0,
            y + 14.0,
            &labels[i],
            TextStyle {
                size: FS_VALUE,
                weight: focused.then_some("500"),
                ..TextStyle::default()
            },
        );
    }
    canvas.add(format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{NEAR_BLACK}\" stroke-width=\"{}\"/>",
        n(x0),
        n(top - 3.0),
        n(x0),
        n(top + items.len() as f64 * row - 7.0),
        n(0.8)
    ));
    common.source_line(&mut canvas);
    let desc = items
        .iter()
        .zip(&labels)
        .map(|((name, _), shown)| format!("{name} {shown}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(canvas.render(value, &title(spec)?, &desc))
}

// -------------------------------------------------------------- candlestick

fn short(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

fn candlestick(
    spec: &Map<String, Value>,
    value: &Value,
    common: &Common<'_>,
) -> ChartResult<Chart> {
    let Some(Value::Array(points)) = spec.get("points") else {
        return fail("candlestick: 'points' 목록이 필요합니다");
    };
    struct Candle {
        label: String,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
    }
    let mut rows = Vec::new();
    for (i, point) in points.iter().enumerate() {
        if !point.is_object() {
            return fail(format!("points[{i}]: 객체가 필요합니다"));
        }
        let get = |key: &str| number(point.get(key), &format!("points[{i}].{key}"));
        let (open, high, low, close) = (get("open")?, get("high")?, get("low")?, get("close")?);
        if high < open.max(close) || low > open.min(close) {
            return fail(format!(
                "points[{i}]: 고가 {} / 저가 {}가 시가 {}와 종가 {}를 포함하지 않습니다",
                short(high),
                short(low),
                short(open),
                short(close)
            ));
        }
        rows.push(Candle {
            label: label(point.get("label"), &format!("points[{i}]"))?,
            open,
            high,
            low,
            close,
        });
    }
    limit(ChartKind::Candlestick, rows.len(), 1)?;
    let values: Vec<f64> = rows
        .iter()
        .flat_map(|r| [r.open, r.high, r.low, r.close])
        .collect();
    let decimals = value_decimals(spec, &values);
    let lo = rows.iter().map(|r| r.low).fold(f64::INFINITY, f64::min);
    let hi = rows
        .iter()
        .map(|r| r.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let (lo, hi, step) = nice_scale(lo, hi, false);
    let axis = Axis { lo, hi, step };
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    let words = common.lang(&labels).words();
    let mut canvas = Canvas::new(
        ChartKind::Candlestick,
        common.width(760.0)?,
        common.height(true),
    );
    let x0 = plot_left(lo, hi, step, common.unit);
    let x1 = canvas.width - 4.0;
    axis.draw(&mut canvas, x0, x1, common.unit);
    let count = rows.len();
    let step_x = (x1 - x0) / count as f64;
    let body = 16f64.min(step_x * 0.5);
    let every = count.div_ceil(5).max(1);
    for (i, row) in rows.iter().enumerate() {
        let cx = x0 + step_x * (i as f64 + 0.5);
        let color = if row.close >= row.open { BRAND } else { STONE };
        canvas.add(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{color}\" stroke-width=\"{}\"/>",
            n(cx),
            n(axis.y(row.high)),
            n(cx),
            n(axis.y(row.low)),
            n(1.2)
        ));
        let top = axis.y(row.open.max(row.close));
        let bottom = axis.y(row.open.min(row.close));
        canvas.rect(
            cx - body / 2.0,
            top,
            body,
            (bottom - top).max(1.0),
            color,
            1.0,
        );
        let last_label = i == count - 1 && ((count - 1) % every) as f64 >= every as f64 / 2.0;
        if i % every == 0 || last_label {
            canvas.text(
                cx,
                LABEL_Y,
                &row.label,
                TextStyle {
                    size: FS_TICK,
                    fill: STONE,
                    anchor: "middle",
                    ..TextStyle::default()
                },
            );
        }
    }
    legend(
        &mut canvas,
        x0,
        x1,
        LEGEND_Y,
        &[(BRAND, words.up), (STONE, words.down)],
    );
    common.source_line(&mut canvas);
    let (first, last) = (&rows[0], &rows[count - 1]);
    let desc = format!(
        "{} {}~{}: 시가 {}, 종가 {}, 최고 {}, 최저 {}",
        count,
        first.label,
        last.label,
        common.value(first.open, decimals, false),
        common.value(last.close, decimals, false),
        common.value(
            rows.iter()
                .map(|r| r.high)
                .fold(f64::NEG_INFINITY, f64::max),
            decimals,
            false
        ),
        common.value(
            rows.iter().map(|r| r.low).fold(f64::INFINITY, f64::min),
            decimals,
            false
        ),
    );
    Ok(canvas.render(value, &title(spec)?, &desc))
}

// ---------------------------------------------------------------- waterfall

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Total,
    Delta,
}

fn waterfall(spec: &Map<String, Value>, value: &Value, common: &Common<'_>) -> ChartResult<Chart> {
    let Some(Value::Array(items)) = spec.get("items") else {
        return fail("waterfall: 'items' 목록이 필요합니다");
    };
    limit(ChartKind::Waterfall, items.len(), 1)?;
    // (라벨, 종류, 표시 값, 앞 수준, 뒤 수준)
    let mut rows: Vec<(String, Step, f64, f64, f64)> = Vec::new();
    let mut level = 0.0_f64;
    for (i, item) in items.iter().enumerate() {
        if !item.is_object() {
            return fail(format!("items[{i}]: 객체가 필요합니다"));
        }
        let name = label(item.get("label"), &format!("items[{i}]"))?;
        if item.get("total").is_some_and(truthy) {
            if item.get("value").is_some() {
                let v = number(item.get("value"), &format!("items[{i}].value"))?;
                if i > 0 && (v - level).abs() > 1e-9 * level.abs().max(1.0) {
                    return fail(format!(
                        "items[{i}] '{name}': 합계 {}가 누적 합 {}와 다릅니다",
                        short(v),
                        short(level)
                    ));
                }
                level = v;
            } else if i == 0 {
                return fail("items[0]: 시작 합계에는 값이 필요합니다");
            }
            rows.push((name, Step::Total, level, 0.0, level));
        } else {
            let delta = number(item.get("value"), &format!("items[{i}].value"))?;
            rows.push((name, Step::Delta, delta, level, level + delta));
            level += delta;
        }
    }
    let shown: Vec<f64> = rows.iter().map(|r| r.2).collect();
    let decimals = value_decimals(spec, &shown);
    let levels: Vec<f64> = rows.iter().flat_map(|r| [r.3, r.4]).collect();
    let (lo, hi) = min_max(&levels);
    let (lo, hi, step) = nice_scale(lo, hi, true);
    let axis = Axis { lo, hi, step };
    let labels: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let words = common.lang(&labels).words();
    let mut canvas = Canvas::new(
        ChartKind::Waterfall,
        common.width(720.0)?,
        common.height(true),
    );
    let x0 = plot_left(lo, hi, step, common.unit);
    let x1 = canvas.width - 4.0;
    axis.draw(&mut canvas, x0, x1, common.unit);
    let step_x = (x1 - x0) / rows.len() as f64;
    let bar_width = 64f64.min(step_x * 0.75);
    let mut previous_edge: Option<f64> = None;
    let mut desc = Vec::new();
    for (i, (name, kind, v, before, after)) in rows.iter().enumerate() {
        let cx = x0 + step_x * (i as f64 + 0.5);
        let bx = cx - bar_width / 2.0;
        if let Some(edge) = previous_edge {
            let y = axis.y(if *kind == Step::Delta {
                *before
            } else {
                *after
            });
            canvas.add(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{LIGHT_STONE}\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>",
                n(edge),
                n(y),
                n(bx),
                n(y),
                n(0.8),
                n(3.0),
                n(2.0)
            ));
        }
        let (a, b) = if *kind == Step::Total {
            (0.0, *after)
        } else {
            (*before, *after)
        };
        let top = axis.y(a.max(b));
        let bottom = axis.y(a.min(b));
        let color = match kind {
            Step::Total => CHARCOAL,
            Step::Delta if *v >= 0.0 => BRAND,
            Step::Delta => STONE,
        };
        canvas.rect(bx, top, bar_width, (bottom - top).max(1.0), color, 2.0);
        let text = common.value(*v, decimals, *kind == Step::Delta);
        let label_y = if *kind == Step::Delta && *v < 0.0 {
            bottom + 14.0
        } else {
            top - 8.0
        };
        canvas.text(
            cx,
            label_y,
            &text,
            TextStyle {
                size: FS_VALUE,
                anchor: "middle",
                weight: Some("500"),
                ..TextStyle::default()
            },
        );
        canvas.text(
            cx,
            LABEL_Y,
            name,
            TextStyle {
                anchor: "middle",
                ..TextStyle::default()
            },
        );
        desc.push(format!("{name} {text}"));
        previous_edge = Some(bx + bar_width);
    }
    legend(
        &mut canvas,
        x0,
        x1,
        LEGEND_Y,
        &[
            (BRAND, words.increase),
            (STONE, words.decrease),
            (CHARCOAL, words.total),
        ],
    );
    common.source_line(&mut canvas);
    Ok(canvas.render(value, &title(spec)?, &desc.join(", ")))
}

fn series_desc(
    common: &Common<'_>,
    categories: &[String],
    series: &[Series],
    decimals: usize,
) -> String {
    series
        .iter()
        .map(|s| {
            let values: Vec<String> = categories
                .iter()
                .zip(&s.values)
                .map(|(c, v)| format!("{c} {}", common.value(*v, decimals, false)))
                .collect();
            if s.name.is_empty() {
                values.join(", ")
            } else {
                format!("{}: {}", s.name, values.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// kami-ko SVG 계약의 `<title>`. 그림에는 그리지 않고 캡션이 요지를 맡는다.
fn title(spec: &Map<String, Value>) -> ChartResult<String> {
    match spec.get("title").and_then(Value::as_str) {
        Some(t) if !t.trim().is_empty() => Ok(t.into()),
        _ => fail("title: 접근성 이름으로 쓸 비어 있지 않은 문자열이 필요합니다"),
    }
}

/// 스펙 하나로 차트 SVG를 만든다.
pub fn render(spec: &Value) -> ChartResult<Chart> {
    let Some(map) = spec.as_object() else {
        return fail("스펙은 JSON 객체여야 합니다");
    };
    let kind_name = map.get("type").and_then(Value::as_str).unwrap_or_default();
    let Some(kind) = ChartKind::parse(kind_name) else {
        let names: Vec<_> = ChartKind::ALL.iter().map(|k| k.name()).collect();
        return fail(format!(
            "type은 {} 중 하나여야 합니다. 받은 값: {}",
            names.join(", "),
            map.get("type").map_or("없음".into(), Value::to_string)
        ));
    };
    let common = Common::read(map)?;
    let mut chart = match kind {
        ChartKind::Bar => bar(map, spec, &common)?,
        ChartKind::Line => line(map, spec, &common)?,
        ChartKind::Hbar => hbar(map, spec, &common)?,
        ChartKind::Candlestick => candlestick(map, spec, &common)?,
        ChartKind::Waterfall => waterfall(map, spec, &common)?,
    };
    if let Some(desc) = map
        .get("desc")
        .and_then(Value::as_str)
        .filter(|d| !d.trim().is_empty())
    {
        let generated = chart
            .svg
            .split("<desc id=\"kami-chart-desc\">")
            .nth(1)
            .and_then(|rest| rest.split("</desc>").next())
            .map(str::to_owned)
            .unwrap_or_default();
        chart.svg = chart.svg.replacen(
            &format!("<desc id=\"kami-chart-desc\">{generated}</desc>"),
            &format!("<desc id=\"kami-chart-desc\">{}</desc>", esc(desc)),
            1,
        );
    }
    Ok(chart)
}

// ------------------------------------------------------------------ drift 검사

/// 글 안의 생성 차트 SVG(`data-kami-chart`가 있는 루트부터 첫 `</svg>`까지).
pub fn find_charts(text: &str) -> Vec<&str> {
    let lower = text.to_ascii_lowercase();
    let mut charts = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = lower[cursor..].find("<svg") {
        let start = cursor + offset;
        cursor = start + 4;
        let boundary = lower[cursor..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let Some(open_end) = lower[cursor..].find('>').map(|p| cursor + p + 1) else {
            break;
        };
        let open = &lower[start..open_end];
        let marked = open.match_indices("data-kami-chart=\"").any(|(at, _)| {
            open[..at]
                .chars()
                .next_back()
                .is_some_and(|c| !(c.is_alphanumeric() || c == '_'))
                && open[at + 17..].contains('"')
        });
        if !boundary || !marked {
            continue;
        }
        let Some(close) = lower[open_end..].find("</svg>") else {
            break;
        };
        let end = open_end + close + 6;
        charts.push(&text[start..end]);
        cursor = end;
    }
    charts
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let token = format!("{name}=\"");
    tag.match_indices(&token).find_map(|(at, _)| {
        let before_ok = tag[..at]
            .chars()
            .next_back()
            .is_some_and(|c| !(c.is_alphanumeric() || c == '_'));
        let rest = &tag[at + token.len()..];
        before_ok.then(|| rest.split('"').next()).flatten()
    })
}

/// 그린 내용만 비교한다. 문서에 넣으며 루트 태그 속성은 바뀔 수 있지만 표식은 바뀌면 안 된다.
fn inner(svg: &str) -> String {
    let start = svg.find('>').map_or(0, |p| p + 1);
    let end = svg.rfind("</svg>").unwrap_or(svg.len()).max(start);
    let body = &svg[start..end];
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find('>') {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        let gap = rest.len() - rest.trim_start().len();
        if gap > 0 && rest[gap..].starts_with('<') {
            rest = &rest[gap..];
        }
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// 생성 차트의 루트 `data-kami-chart` 값.
pub fn chart_kind(svg: &str) -> Option<&str> {
    attribute(&svg[..svg.find('>')? + 1], "data-kami-chart")
}

/// 생성 차트 루트의 내장 스펙 JSON 원문(문자 참조를 푼 값). 없으면 빈 문자열.
pub fn spec_text(svg: &str) -> String {
    let root = &svg[..svg.find('>').map_or(svg.len(), |p| p + 1)];
    attribute(root, "data-kami-spec")
        .map(unescape)
        .unwrap_or_default()
}

/// 그린 차트가 내장 스펙과 같으면 `None`, 다르면 그 이유.
pub fn compare(svg: &str) -> Option<String> {
    let root = &svg[..svg.find('>').map_or(svg.len(), |p| p + 1)];
    let Some(raw) = attribute(root, "data-kami-spec") else {
        return Some("차트 루트에 data-kami-spec이 없습니다".into());
    };
    let expected = match serde_json::from_str::<Value>(&unescape(raw)) {
        Ok(spec) => match render(&spec) {
            Ok(chart) => chart.svg,
            Err(error) => return Some(format!("내장 스펙이 잘못되었습니다: {error}")),
        },
        Err(error) => return Some(format!("내장 스펙이 잘못되었습니다: {error}")),
    };
    let (want, got) = (inner(&expected), inner(svg));
    if want == got {
        return None;
    }
    let want_parts: Vec<&str> = want.split("><").collect();
    let got_parts: Vec<&str> = got.split("><").collect();
    for (i, (a, b)) in want_parts.iter().zip(&got_parts).enumerate() {
        if a != b {
            let at = a
                .char_indices()
                .zip(b.chars())
                .find(|((_, x), y)| x != y)
                .map_or(a.len().min(b.len()), |((index, _), _)| index);
            let window = |s: &str| {
                let lo = floor_boundary(s, at.saturating_sub(24));
                let hi = floor_boundary(s, (at + 24).min(s.len()));
                s[lo..hi].to_owned()
            };
            return Some(format!(
                "그린 표식 {i}이 스펙과 다릅니다: 기대 ...{}..., 실제 ...{}...",
                window(a),
                window(b)
            ));
        }
    }
    Some(format!(
        "생성 뒤 표식 {}개가 추가되거나 삭제되었습니다",
        want_parts.len().abs_diff(got_parts.len())
    ))
}

fn floor_boundary(s: &str, index: usize) -> usize {
    let mut index = index.min(s.len());
    while !s.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// 글 안의 모든 생성 차트를 검사한다. (검사한 차트 수, 차트별 문제)를 돌려준다.
pub fn check_text(text: &str) -> (usize, Vec<String>) {
    let charts = find_charts(text);
    let issues = charts
        .iter()
        .enumerate()
        .filter_map(|(i, svg)| {
            compare(svg).map(|reason| {
                format!(
                    "차트 {} ({}): {reason}; 스펙을 고쳐 `kami-ko chart`로 다시 만드세요. SVG를 손으로 고치지 않습니다",
                    i + 1,
                    chart_kind(svg).unwrap_or("?")
                )
            })
        })
        .collect();
    (charts.len(), issues)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nice_scale_rounds_out_to_friendly_steps() {
        assert_eq!(nice_scale(44.0, 60.0, true), (0.0, 60.0, 10.0));
        assert_eq!(nice_scale(0.0, 0.0, true), (0.0, 1.0, 0.2));
        assert_eq!(nice_scale(116.0, 128.0, false), (116.0, 128.0, 2.0));
        let (lo, hi, step) = nice_scale(-12.0, 37.0, true);
        assert_eq!((lo, hi, step), (-20.0, 40.0, 10.0));
        let (_, _, step) = nice_scale(0.0, 15.0, true);
        assert_eq!(step, 2.5);
    }

    #[test]
    fn tick_precision_follows_the_step() {
        assert_eq!(step_decimals(5.0), 0);
        assert_eq!(step_decimals(2.5), 1);
        assert_eq!(step_decimals(0.25), 2);
        assert_eq!(step_decimals(0.2), 1);
    }

    #[test]
    fn values_format_like_upstream() {
        assert_eq!(fmt_value(1234.5, 1, "$", "", false), "$1,234.5");
        assert_eq!(fmt_value(-0.004, 2, "", "%", false), "0.00%");
        assert_eq!(fmt_value(-3.0, 0, "", "", true), "-3");
        assert_eq!(fmt_value(30.0, 0, "", "", true), "+30");
        assert_eq!(fmt_value(1_000_000.0, 0, "", "", false), "1,000,000");
        assert_eq!(coordinate(-0.04), "0");
        assert_eq!(coordinate(12.0), "12");
        assert_eq!(coordinate(12.25), "12.2");
    }

    #[test]
    fn decimals_come_from_the_data_unless_given() {
        let spec = json!({}).as_object().cloned().unwrap_or_default();
        assert_eq!(value_decimals(&spec, &[44.0, 60.5]), 1);
        assert_eq!(value_decimals(&spec, &[1.23456]), 2);
        let spec = json!({"decimals": 9})
            .as_object()
            .cloned()
            .unwrap_or_default();
        assert_eq!(value_decimals(&spec, &[1.0]), 4);
    }

    fn bar_spec() -> Value {
        json!({"type":"bar","title":"연도별 매출","categories":["2022","2023"],
               "series":[{"name":"매출","values":[44,60]}],"unit":"억 원"})
    }

    #[test]
    fn generated_chart_meets_the_svg_contract() -> Result<(), ChartError> {
        let chart = render(&bar_spec())?;
        let doc = roxmltree::Document::parse(&chart.svg).map_err(|e| ChartError(e.to_string()))?;
        let root = doc.root_element();
        assert_eq!(root.attribute("role"), Some("img"));
        assert_eq!(root.attribute("data-kami-chart"), Some("bar"));
        assert!(root.attribute("data-kami-spec").is_some());
        assert_eq!(
            (chart.width.round(), chart.kind.visual_kind()),
            (989.0, "bar")
        );
        for text in root.descendants().filter(|n| n.has_tag_name("text")) {
            let size: f64 = text
                .attribute("font-size")
                .unwrap_or("0")
                .parse()
                .unwrap_or(0.0);
            assert!(size >= 16.0, "글자 {size} 단위");
            assert_eq!(
                text.attribute("font-family"),
                Some("Pretendard, sans-serif")
            );
        }
        assert!(chart.svg.contains(">60</text>") && chart.svg.contains(">억 원</text>"));
        assert!(
            chart
                .svg
                .contains("<title id=\"kami-chart-title\">연도별 매출</title>")
        );
        Ok(())
    }

    #[test]
    fn compact_size_narrows_the_canvas() -> Result<(), ChartError> {
        let mut spec = bar_spec();
        spec["size"] = json!("compact");
        assert_eq!(render(&spec)?.width.round(), (442.0 * SCALE).round());
        spec["size"] = json!("huge");
        assert!(render(&spec).is_err());
        Ok(())
    }

    #[test]
    fn drift_is_detected_and_untouched_charts_pass() -> Result<(), ChartError> {
        let chart = render(&bar_spec())?;
        assert_eq!(compare(&chart.svg), None);
        let embedded = format!(
            "<p>앞</p><figure>{}</figure>",
            chart.svg.replace("\n  ", "\n      ")
        );
        assert_eq!(check_text(&embedded), (1, Vec::new()));
        let edited = chart.svg.replace(">60</text>", ">65</text>");
        assert!(compare(&edited).is_some_and(|r| r.contains("표식")));
        let added = chart
            .svg
            .replace("</svg>", "<circle cx=\"1\" cy=\"1\" r=\"1\"/></svg>");
        assert!(compare(&added).is_some());
        let (count, issues) = check_text(&edited);
        assert_eq!((count, issues.len()), (1, 1));
        Ok(())
    }

    #[test]
    fn every_type_renders_and_limits_hold() -> Result<(), ChartError> {
        let specs = [
            json!({"type":"line","title":"추세","categories":["1월","2월","3월"],
                   "series":[{"name":"A","values":[3,5,4]},{"name":"B","values":[2,2.5,6]}]}),
            json!({"type":"hbar","title":"순위","items":[{"label":"긴 한글 범주 이름","value":31},{"label":"B","value":12}],"focus":null}),
            json!({"type":"waterfall","title":"증감","items":[{"label":"시작","value":120,"total":true},
                   {"label":"증가","value":30},{"label":"감소","value":-12},{"label":"끝","total":true}]}),
            json!({"type":"candlestick","title":"시세","source":"합성 자료",
                   "points":[{"label":"D1","open":120,"high":128,"low":116,"close":126},
                             {"label":"D2","open":126,"high":127,"low":119,"close":121}]}),
        ];
        for spec in &specs {
            let chart = render(spec)?;
            assert_eq!(compare(&chart.svg), None, "{}", chart.kind.name());
        }
        let too_many = json!({"type":"bar","title":"t","categories":["a","b","c","d","e","f","g","h","i"],
            "series":[{"values":[1,2,3,4,5,6,7,8,9]}]});
        assert!(render(&too_many).is_err());
        let bad_total = json!({"type":"waterfall","title":"t","items":[{"label":"a","value":1,"total":true},
            {"label":"b","value":2},{"label":"c","value":4,"total":true}]});
        assert!(render(&bad_total).is_err());
        let bad_candle = json!({"type":"candlestick","title":"t","points":[{"label":"a","open":5,"high":4,"low":1,"close":3}]});
        assert!(render(&bad_candle).is_err());
        assert!(render(&json!({"type":"donut","title":"t"})).is_err());
        assert!(
            render(&json!({"type":"bar","categories":["a"],"series":[{"values":[1]}]})).is_err()
        );
        Ok(())
    }
}
