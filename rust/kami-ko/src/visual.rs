//! 에이전트가 선택·작성한 시각자료의 전달 계약. 유형 선택은 수행하지 않는다.
use crate::{Context, Result, call, chart, geometry};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

mod contract;

/// 계약할 수 있는 55종(diagram-design 유형 문법의 Kami 재작성 + code-block). candlestick은 생성 차트 전용 예외다.
pub const TYPES: &[&str] = &[
    "architecture",
    "it-state",
    "flowchart",
    "sequence",
    "state",
    "er",
    "timeline",
    "swimlane",
    "quadrant",
    "radar",
    "polar",
    "loop",
    "nested",
    "tree",
    "org-chart",
    "layers",
    "venn",
    "pyramid",
    "bar",
    "waterfall",
    "treemap",
    "line",
    "gantt",
    "scatter",
    "high-level",
    "process",
    "medallion",
    "data-flow",
    "dp-integration",
    "dp-security-matrix",
    "sankey",
    "fishbone",
    "wardley",
    "kanban",
    "journey",
    "deployment",
    "dependency",
    "uml-class",
    "story-map",
    "db-schema",
    "heatmap",
    "unit-grid",
    "steps",
    "git-graph",
    "schedule-network",
    "event-modeling",
    "requirement-traceability",
    "service-blueprint",
    "architecture-delta",
    "sbgn",
    "exploded",
    "axonometric-plan",
    "packet-structure",
    "procedure-chart",
    "code-block",
];

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub source: String,
    pub statement: String,
    /// 그림 또는 본문·노트·상세도에서 이 사실을 확인할 위치.
    pub represented_at: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Visual {
    pub kind: String,
    pub svg: String,
    pub caption: String,
    pub reason: String,
    pub facts: Vec<Fact>,
    /// 실제 SVG에 표시되어야 할 라벨. 상세 문장 전체를 넣지 않는다.
    pub labels: Vec<String>,
    #[serde(default)]
    pub landscape: bool,
}

impl Visual {
    pub fn validate(&self) -> Result<()> {
        if !TYPES.contains(&self.kind.as_str()) && self.kind != "candlestick" {
            return Err(format!("알 수 없는 시각 유형: {}", self.kind).into());
        }
        if [self.svg.as_str(), &self.caption, &self.reason]
            .iter()
            .any(|s| s.trim().is_empty())
            || self.facts.is_empty()
            || self.labels.is_empty()
        {
            return Err("시각자료에는 SVG·캡션·선택 이유·보존 정보·표시 라벨이 필요합니다".into());
        }
        if self.facts.iter().any(|f| {
            [&f.source, &f.statement, &f.represented_at]
                .iter()
                .any(|s| s.trim().is_empty())
        }) {
            return Err("보존 정보의 출처·사실·표현 위치를 채워야 합니다".into());
        }
        let mut seen = BTreeSet::new();
        if self
            .labels
            .iter()
            .any(|s| s.trim().is_empty() || !seen.insert(s))
        {
            return Err("표시 라벨은 빈 값이나 중복일 수 없습니다".into());
        }
        Ok(())
    }
}

pub fn prepare(ctx: &Context, contract: &Path, dest: &Path) -> Result<(Visual, f64, f64)> {
    let visual: Visual = serde_json::from_str(&fs::read_to_string(contract)?)?;
    visual.validate()?;
    let source = contract
        .parent()
        .ok_or("그림 계약 디렉터리 없음")?
        .join(&visual.svg);
    if source.extension().and_then(|s| s.to_str()) != Some("svg") {
        return Err("시각자료 자산에는 SVG를 지정하세요".into());
    }
    let svg = fs::read_to_string(&source)?;
    check_generated(ctx, &visual.kind, &svg).map_err(|e| format!("{}: {e}", source.display()))?;
    let info: serde_json::Value = serde_json::from_str(&ctx.adapter(
        "visual-check",
        &[&source],
        Some(&serde_json::to_string(&visual.labels)?),
    )?)?;
    // 공통 구조를 통과한 SVG만 유형 계약으로 의미 선언과 좌표를 대조한다.
    contract::check(&visual.kind, &svg)?;
    let width = info["width"].as_f64().ok_or("SVG 너비 없음")?;
    let height = info["height"].as_f64().ok_or("SVG 높이 없음")?;
    fs::copy(&source, dest)?;
    // PDF에는 글리프 경로, Office에는 고해상도 PNG를 사용한다.
    call(
        ctx.command(crate::native("rsvg-convert"), 45)
            .args(["--format", "svg", "-o"])
            .arg(dest.with_extension("print.svg"))
            .arg(dest),
        None,
    )?;
    call(
        ctx.command(crate::native("rsvg-convert"), 45)
            .args(["-z", "3", "-o"])
            .arg(dest.with_extension("png"))
            .arg(dest),
        None,
    )?;
    fs::write(
        dest.with_extension("json"),
        serde_json::to_string_pretty(&visual)?,
    )?;
    Ok((visual, width, height))
}

/// 생성 차트·코드블록의 drift와 표식 구성도의 기하를 검사한다. 해당 표식이 없는 일반 SVG는 통과한다.
fn check_generated(ctx: &Context, kind: &str, svg: &str) -> Result<()> {
    let doc = roxmltree::Document::parse(svg).map_err(|e| format!("SVG XML 해석 실패: {e}"))?;
    let root = doc.root_element();
    let has_chart_spec_attr = doc
        .descendants()
        .any(|node| node.is_element() && node.has_attribute("data-kami-spec"));

    let (count, issues) = chart::check_text(svg);
    if !issues.is_empty() {
        return Err(issues.join("\n").into());
    }
    if count == 0 && (kind == "candlestick" || has_chart_spec_attr) {
        return Err("생성 차트 표식이 필요합니다".into());
    }
    if count > 0 {
        for generated in chart::find_charts(svg) {
            let chart_type = chart::chart_kind(generated).unwrap_or_default();
            let expected = chart::render(&serde_json::from_str(&chart::spec_text(generated))?)?
                .kind
                .visual_kind();
            if expected != kind {
                return Err(format!(
                    "생성 차트({chart_type})는 시각 유형 {expected}로 계약해야 합니다. 계약 유형: {kind}"
                )
                .into());
            }
        }
    }
    let has_code_block_mark =
        root.has_attribute("data-kami-code-block") || root.has_attribute("data-kami-code-spec");
    if has_code_block_mark {
        if kind != "code-block" {
            return Err(format!(
                "생성 코드블록은 시각 유형 code-block로 계약해야 합니다. 계약 유형: {kind}"
            )
            .into());
        }
        ctx.adapter("code-block-check", &[], Some(svg))?;
    } else if kind == "code-block" {
        return Err(
            "code-block 시각 유형은 `kami-ko code-block`으로 생성한 표식(data-kami-code-block, data-kami-code-spec)이 필요합니다"
                .into(),
        );
    }
    if geometry::has_marks(svg) {
        let issues = geometry::scan(svg)?;
        if !issues.is_empty() {
            let lines: Vec<String> = issues
                .iter()
                .map(|i| format!("{}행: {}", i.line, i.message))
                .collect();
            return Err(format!("구성도 기하 검사 실패\n{}", lines.join("\n")).into());
        }
    }
    Ok(())
}

/// `code-block SPEC.json OUTPUT.svg`: 스펙에서 코드블록 SVG를 만든다.
pub fn code_block(ctx: &Context, spec: &Path, dest: &Path) -> Result<serde_json::Value> {
    if dest.extension().and_then(|s| s.to_str()) != Some("svg") {
        return Err("코드블록 출력에는 .svg 경로를 지정하세요".into());
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let output = ctx.adapter("code-block", &[spec, dest], None)?;
    Ok(serde_json::from_str(&output)?)
}

/// `chart SPEC.json OUTPUT.svg`: 스펙에서 차트 SVG를 만든다.
pub fn chart(spec: &Path, dest: &Path) -> Result<serde_json::Value> {
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(spec)?)
        .map_err(|e| format!("{}: JSON 오류: {e}", spec.display()))?;
    let generated = chart::render(&value)?;
    if dest.extension().and_then(|s| s.to_str()) != Some("svg") {
        return Err("차트 출력에는 .svg 경로를 지정하세요".into());
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(dest, &generated.svg)?;
    Ok(serde_json::json!({
        "kind": generated.kind.visual_kind(),
        "chart": generated.kind.name(),
        "width": generated.width,
        "height": generated.height,
        "svg": dest,
    }))
}
