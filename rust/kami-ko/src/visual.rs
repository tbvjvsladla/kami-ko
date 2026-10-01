//! 에이전트가 선택·작성한 시각자료의 전달 계약. 유형 선택은 수행하지 않는다.
use crate::{Context, Result, call};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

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
    let info: serde_json::Value = serde_json::from_str(&ctx.adapter(
        "visual-check",
        &[&source],
        Some(&serde_json::to_string(&visual.labels)?),
    )?)?;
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
