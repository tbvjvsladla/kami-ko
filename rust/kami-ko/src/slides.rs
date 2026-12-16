//! 수용된 기준선의 슬라이드 조판을 프로젝트 환경과 일반 덱 입력으로 적응한다.
use crate::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path};

#[derive(Serialize, Deserialize)]
struct SourceSlide {
    number: usize,
    title: String,
    manuscript: String,
    notes: String,
}

pub fn extract(source: &Path, out: &Path) -> Result<Value, Box<dyn Error>> {
    let input = fs::read_to_string(source)?;
    let mut slides = Vec::<SourceSlide>::new();
    for block in input.split("\n## Slide ").skip(1) {
        let (heading, body) = block.split_once('\n').ok_or("슬라이드 제목 없음")?;
        let (number, title) = heading.split_once('.').ok_or("슬라이드 번호 없음")?;
        let number = number.parse::<usize>()?;
        let body = body.split("\n## ").next().ok_or("슬라이드 본문 없음")?;
        let notes = body
            .split("### Speaker Note")
            .nth(1)
            .ok_or("발표자 노트 없음")?
            .split("\n### ")
            .next()
            .ok_or("발표자 노트 경계 없음")?
            .trim();
        slides.push(SourceSlide {
            number,
            title: title.trim().into(),
            manuscript: body.into(),
            notes: notes.into(),
        });
    }
    if slides.is_empty() {
        return Err("원고에서 슬라이드를 찾지 못함".into());
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, serde_json::to_string_pretty(&slides)?)?;
    Ok(json!({"slides":slides.len(),"output":out}))
}

#[derive(Deserialize)]
struct Deck {
    name: String,
    deck_label: String,
    source: String,
    #[serde(default = "default_lang")]
    lang: String,
    slides: Vec<Slide>,
}
fn default_lang() -> String {
    "ko".into()
}
#[derive(Deserialize)]
struct Column {
    label: String,
    title: String,
    body: String,
}
#[derive(Deserialize)]
struct Slide {
    layout: String,
    #[serde(default)]
    display_title: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    lead: String,
    #[serde(default)]
    columns: Vec<Column>,
    #[serde(default)]
    mermaid: String,
    #[serde(default)]
    visual: String,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    conclusion: String,
    #[serde(default)]
    image: String,
    #[serde(default)]
    rows: Vec<Vec<String>>,
    #[serde(default)]
    emphasis_rows: Vec<usize>,
}
#[derive(Deserialize, Serialize)]
struct TablePage {
    #[serde(skip_serializing)]
    svg: String,
    #[serde(skip_serializing)]
    rows: Vec<Vec<String>>,
    heights: Vec<f64>,
    right: Vec<bool>,
    bold: Vec<Vec<bool>>,
}
#[derive(Serialize)]
struct Element {
    kind: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    size: f64,
    weight: u16,
    color: String,
    align: String,
    text: String,
    asset: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rows: Vec<Vec<String>>,
    /// `visual` 배치의 계약 유형. HTML `data-visual-type`으로 남겨 장문과 같은 추적을 한다.
    #[serde(skip_serializing_if = "String::is_empty")]
    visual_type: String,
}
#[derive(Serialize)]
struct Scene<'a> {
    source_number: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    table_layout: Option<&'a TablePage>,
    number: usize,
    title: String,
    notes: String,
    elements: Vec<Element>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
// Kami slides-weasy(280mm 폭)의 pt 크기를 1280px 장면으로 환산한다(1pt≈1.613px).
const TITLE: f64 = 52.;
const LEAD: f64 = 26.;
const BODY: f64 = 21.;
const COVER_TITLE: f64 = 71.;
const COVER_SUBTITLE: f64 = 27.;
const TAKEAWAY: f64 = 23.;
const CAPTION: f64 = 18.;
/// 결론 아래 끝: 바닥에서 22mm(≈100px) 위.
const TAKEAWAY_BOTTOM: f64 = 620.;
const LINE_HEIGHT: f64 = 1.3;

/// 한 줄 글상자의 높이. 브라우저 반올림으로 넘침 판정이 나지 않게 여유를 둔다.
fn line_box(size: f64) -> f64 {
    (size * LINE_HEIGHT + 4.).ceil()
}

/// Pretendard 글자 폭 추정(em). 한글·전각 1, 대문자·숫자 0.64, 공백 0.3, 그 밖 0.56.
fn glyph_em(c: char) -> f64 {
    if c.is_whitespace() {
        0.3
    } else if crate::chart::text_width(&c.to_string(), 1.) >= 1. {
        1.
    } else if c.is_ascii_uppercase() || c.is_ascii_digit() {
        0.64
    } else {
        0.56
    }
}

/// `keep-all` 어절 단위 줄바꿈을 흉내 낸 줄 수 추정. 명시 줄바꿈은 새 줄로 센다.
fn line_count(text: &str, size: f64, width: f64) -> usize {
    text.split('\n')
        .map(|paragraph| {
            let mut lines = 1;
            let mut used = 0.;
            for word in paragraph.split(' ').filter(|w| !w.is_empty()) {
                let w: f64 = word.chars().map(glyph_em).sum::<f64>() * size;
                let space = if used > 0. { 0.3 * size } else { 0. };
                if used > 0. && used + space + w > width {
                    lines += 1;
                    used = w;
                } else {
                    used += space + w;
                }
            }
            lines
        })
        .sum()
}

/// 추정 줄 수만큼 늘린 글상자 높이.
fn text_height(text: &str, size: f64, width: f64) -> f64 {
    (line_count(text, size, width) as f64 * size * LINE_HEIGHT + 4.).ceil()
}
fn text(
    e: &mut Vec<Element>,
    value: &str,
    rect: [f64; 4],
    size: f64,
    weight: u16,
    color: &str,
    align: &str,
) {
    if !value.is_empty() {
        e.push(Element {
            kind: "text".into(),
            x: rect[0],
            y: rect[1],
            w: rect[2],
            h: rect[3],
            size,
            weight,
            color: color.into(),
            align: align.into(),
            text: value.into(),
            asset: String::new(),
            rows: Vec::new(),
            visual_type: String::new(),
        });
    }
}
fn block(e: &mut Vec<Element>, kind: &str, rect: [f64; 4], color: &str, asset: &str) {
    e.push(Element {
        kind: kind.into(),
        x: rect[0],
        y: rect[1],
        w: rect[2],
        h: rect[3],
        size: 0.,
        weight: 400,
        color: color.into(),
        align: "left".into(),
        text: String::new(),
        asset: asset.into(),
        rows: Vec::new(),
        visual_type: String::new(),
    });
}
fn dimension(svg: &str, name: &str) -> Result<f64, Box<dyn Error>> {
    let token = format!("{name}=\"");
    Ok(svg
        .split(&token)
        .nth(1)
        .ok_or("SVG 크기 없음")?
        .split('"')
        .next()
        .ok_or("SVG 크기 닫힘 없음")?
        .parse()?)
}
fn diagram(ctx: &Context, code: &str, dest: &Path) -> Result<(f64, f64), Box<dyn Error>> {
    ctx.mermaid(code, dest)?;
    let svg = fs::read_to_string(dest)?;
    Ok((dimension(&svg, "width")?, dimension(&svg, "height")?))
}
fn source_details(source: &SourceSlide) -> String {
    let mut result = source.notes.clone();
    result.push_str("\n\n[원고 상세와 근거 — 발표 화면에서 축약한 내용]\n");
    for section in source.manuscript.split("\n### ").skip(1) {
        let title = section.lines().next().unwrap_or_default();
        if ["레이아웃", "NotebookLM", "Speaker Note", "최종 변환 시각"]
            .iter()
            .any(|prefix| title.starts_with(prefix))
        {
            continue;
        }
        result.push_str(section.trim());
        result.push_str("\n\n");
    }
    result
}
pub fn build(ctx: &Context, dir: &Path) -> Result<Value, Box<dyn Error>> {
    let dir = fs::canonicalize(dir)?;
    let font_dir = ctx.skill.join("assets/fonts");
    let facts = fs::read_to_string(dir.join("facts.json"));
    let deck: Deck = serde_json::from_str(&fs::read_to_string(dir.join("deck.json"))?)?;
    let sources: Vec<SourceSlide> =
        serde_json::from_str(&fs::read_to_string(dir.join("source-slides.json"))?)?;
    if sources.is_empty() || deck.slides.len() != sources.len() {
        return Err("편성 수와 원고 슬라이드 수 불일치".into());
    }
    if !["ko", "en"].contains(&deck.lang.as_str()) {
        return Err("지원 언어는 ko/en입니다".into());
    }
    if deck.name.is_empty() || Path::new(&deck.name).components().count() != 1 {
        return Err("덱 이름에는 경로를 넣을 수 없습니다".into());
    }
    if ["pdf", "pptx"]
        .iter()
        .any(|ext| dir.join(format!("{}.{ext}", deck.name)).exists())
    {
        return Err("최종 산출물이 이미 있습니다. 새 출력 폴더를 사용하세요.".into());
    }
    let mut pages = Vec::new();
    for (i, (s, source)) in deck.slides.iter().zip(&sources).enumerate() {
        if source.number != i + 1 {
            return Err("원고 슬라이드 번호 불연속".into());
        }
        if s.layout != "table" {
            pages.push((s, source, None));
            continue;
        }
        let title = if s.display_title.is_empty() {
            &source.title
        } else {
            &s.display_title
        };
        let mut limit = TAKEAWAY_BOTTOM - 16. - 70. - text_height(title, TITLE, 1160.) - 24.;
        if !s.lead.is_empty() {
            limit -= 12. + text_height(&s.lead, LEAD, 1160.);
        }
        if !s.conclusion.is_empty() {
            limit -= 10. + text_height(&s.conclusion, TAKEAWAY, 1125.);
        }
        let input = json!({"rows":s.rows, "limit":limit, "emphasis":s.emphasis_rows});
        let parts: Vec<TablePage> =
            serde_json::from_str(&ctx.adapter("slide-tables", &[], Some(&input.to_string()))?)?;
        pages.extend(parts.into_iter().map(|page| (s, source, Some(page))));
    }
    let assets = dir.join("assets");
    fs::create_dir_all(&assets)?;
    let font_config = &ctx.font_config;
    let mut css = String::new();
    for (name, weight) in [
        ("Regular", 400),
        ("Medium", 500),
        ("SemiBold", 600),
        ("Bold", 700),
    ] {
        css.push_str(&format!("@font-face{{font-family:Pretendard;src:url(data:font/ttf;base64,{});font-weight:{weight};}}", ctx.base64(&font_dir.join(format!("Pretendard-{name}.ttf")))?));
    }
    css.push_str("@page{size:1280px 720px;margin:0;background:#f5f4ed}*{box-sizing:border-box;margin:0;padding:0}body{font-family:Pretendard,sans-serif;color:#141413;background:#e8e6dc;font-synthesis:none}.frame{width:1280px;margin:24px auto}.slide{width:1280px;height:720px;position:relative;background:#f5f4ed;break-after:page}.el{position:absolute}.txt{white-space:pre-wrap;line-height:1.3;overflow-wrap:normal;word-break:keep-all;font-family:Pretendard,sans-serif;font-synthesis:none}.notes{padding:20px 30px;background:#faf9f5;font-size:17px;line-height:1.6}.notes pre{font:inherit;white-space:pre-wrap;overflow-wrap:anywhere}.notes summary{cursor:pointer;color:#1B365D}.source-diagram{max-width:100%;height:auto}.toolbar{padding:16px 24px;color:#1B365D;background:#faf9f5;font-size:16px;display:flex;gap:24px;align-items:center;position:sticky;top:0;z-index:5}button{font:inherit;padding:7px 14px;background:#1B365D;color:#fff;border:0;cursor:pointer}@media print{body{background:#f5f4ed}.toolbar,.notes{display:none!important}.frame{width:1280px;height:720px!important;margin:0!important;break-after:page}.frame:last-child{break-after:auto}.slide{transform:none!important;break-after:auto}} ");
    css.push_str(".frame{overflow:hidden}@media print{.slide{margin-bottom:0!important}.frame{width:1280px!important}}");
    let mut html = format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><meta name=\"author\" content=\"Kami-ko\"><style>{css}</style></head><body><div class=\"toolbar\"><span>{}장 · 각 장 아래에서 발표자 노트 열기</span><button onclick=\"window.print()\">인쇄 / PDF</button></div>",
        deck.lang,
        esc(&sources[0].title),
        pages.len()
    );
    let mut scenes = Vec::new();
    let mut charts = 0;
    for (i, (s, source, table)) in pages.iter().enumerate() {
        let n = i + 1;
        let mut e = Vec::new();
        if s.layout == "cover" {
            // 표지 제목과 부제를 한 덩어리로 세로 가운데에 둔다.
            let title_h = text_height(&source.title, COVER_TITLE, 1120.);
            let subtitle_h = if s.subtitle.is_empty() {
                0.
            } else {
                text_height(&s.subtitle, COVER_SUBTITLE, 1120.)
            };
            let gap = if s.subtitle.is_empty() { 0. } else { 32. };
            let top = ((720. - title_h - gap - subtitle_h) / 2.).max(40.);
            text(
                &mut e,
                &source.title,
                [80., top, 1120., title_h],
                COVER_TITLE,
                600,
                "#1B365D",
                "center",
            );
            text(
                &mut e,
                &s.subtitle,
                [80., top + title_h + gap, 1120., subtitle_h],
                COVER_SUBTITLE,
                400,
                "#504e49",
                "center",
            );
        } else if s.layout == "image" {
            let ext = Path::new(&s.image)
                .extension()
                .and_then(|e| e.to_str())
                .ok_or("이미지 확장자 없음")?;
            if !["png", "jpg", "jpeg"].contains(&ext) {
                return Err("image 배치는 PNG/JPEG를 사용하세요".into());
            }
            let relative = format!("assets/slide-{n:02}-source.{ext}");
            let image = Path::new(&s.image);
            let image = if image.is_absolute() {
                image.to_path_buf()
            } else {
                dir.join(image)
            };
            fs::copy(image, dir.join(&relative))?;
            block(&mut e, "image", [0., 0., 1280., 720.], "", &relative);
        } else {
            text(
                &mut e,
                &deck.deck_label,
                [60., 35., 1140., 27.],
                16.,
                500,
                "#6b6a64",
                "left",
            );
            let title = if s.display_title.is_empty() {
                &source.title
            } else {
                &s.display_title
            };
            let title_h = text_height(title, TITLE, 1160.);
            text(
                &mut e,
                title,
                [60., 70., 1160., title_h],
                TITLE,
                600,
                "#1B365D",
                "left",
            );
            let mut cursor = 70. + title_h;
            if !s.lead.is_empty() {
                let lead_h = text_height(&s.lead, LEAD, 1160.);
                text(
                    &mut e,
                    &s.lead,
                    [60., cursor + 12., 1160., lead_h],
                    LEAD,
                    400,
                    "#3d3d3a",
                    "left",
                );
                cursor += 12. + lead_h;
            }
            let content_top = cursor + 24.;
            // 결론(takeaway)은 아래 끝을 바닥에서 100px 위에 맞추고, 캡션은 그 바로 위에 둔다.
            let conclusion_h = if s.conclusion.is_empty() {
                0.
            } else {
                text_height(&s.conclusion, TAKEAWAY, 1125.)
            };
            let conclusion_top = TAKEAWAY_BOTTOM - conclusion_h;
            text(
                &mut e,
                &s.conclusion,
                [60., conclusion_top, 1125., conclusion_h],
                TAKEAWAY,
                500,
                "#1B365D",
                "left",
            );
            let above_conclusion = if s.conclusion.is_empty() {
                TAKEAWAY_BOTTOM
            } else {
                conclusion_top - 10.
            };
            let caption = match s.layout.as_str() {
                "visual" => None,
                "figure" | "diagram" => Some(s.caption.as_str()),
                _ => Some(""),
            };
            // visual 배치의 캡션은 계약에서 읽으므로 아래에서 계산한다.
            let place_caption = |e: &mut Vec<Element>, caption: &str| -> f64 {
                if caption.is_empty() {
                    return above_conclusion;
                }
                let h = text_height(caption, CAPTION, 1160.);
                text(
                    e,
                    caption,
                    [60., above_conclusion - h, 1160., h],
                    CAPTION,
                    400,
                    "#6b6a64",
                    "left",
                );
                above_conclusion - h
            };
            let mut content_bottom =
                caption.map_or(above_conclusion, |c| place_caption(&mut e, c)) - 16.;
            match s.layout.as_str() {
                "visual" => {
                    let relative = format!("assets/slide-{n:02}-visual.svg");
                    let (visual, w, h) =
                        crate::visual::prepare(ctx, &dir.join(&s.visual), &dir.join(&relative))?;
                    charts +=
                        crate::chart::find_charts(&fs::read_to_string(dir.join(&relative))?).len();
                    content_bottom = place_caption(&mut e, &visual.caption) - 16.;
                    let available = (content_bottom - content_top).max(80.);
                    let scale = (1160.0 / w).min(available / h);
                    block(
                        &mut e,
                        "svg",
                        [
                            60.0 + (1160.0 - w * scale) / 2.0,
                            content_top + (available - h * scale) / 2.0,
                            w * scale,
                            h * scale,
                        ],
                        "",
                        &relative,
                    );
                    if let Some(element) = e.last_mut() {
                        element.visual_type.clone_from(&visual.kind);
                    }
                }
                "table" => {
                    let part = table.as_ref().ok_or("표 조판 정보 없음")?;
                    e.push(Element {
                        kind: "table".into(),
                        x: 60.,
                        y: content_top,
                        w: 1160.,
                        h: part.heights.iter().sum(),
                        size: BODY,
                        weight: 400,
                        color: "#141413".into(),
                        align: "left".into(),
                        text: String::new(),
                        asset: String::new(),
                        rows: part.rows.clone(),
                        visual_type: String::new(),
                    });
                }
                "figure" => {
                    // 차트·수식 등 이미 조판한 시각자료를 제목·설명과 함께 넣는다.
                    let ext = Path::new(&s.image)
                        .extension()
                        .and_then(|e| e.to_str())
                        .ok_or("그림 확장자 없음")?;
                    if !["png", "jpg", "jpeg"].contains(&ext) {
                        return Err("figure에는 PNG/JPEG를 사용하세요".into());
                    }
                    let relative = format!("assets/slide-{n:02}-figure.{ext}");
                    fs::copy(dir.join(&s.image), dir.join(&relative))?;
                    let info: Value = serde_json::from_str(&ctx.adapter(
                        "image-size",
                        &[&dir.join(&s.image)],
                        None,
                    )?)?;
                    let w = info["width"].as_f64().ok_or("이미지 너비 없음")?;
                    let h = info["height"].as_f64().ok_or("이미지 높이 없음")?;
                    let available = (content_bottom - content_top).max(80.);
                    let scale = (1160. / w).min(available / h);
                    block(
                        &mut e,
                        "image",
                        [
                            60. + (1160. - w * scale) / 2.,
                            content_top + (available - h * scale) / 2.,
                            w * scale,
                            h * scale,
                        ],
                        "",
                        &relative,
                    );
                }
                "columns" | "grid" => {
                    let count = s.columns.len();
                    if !(2..=6).contains(&count) {
                        return Err("열 개수는 2~6이어야 함".into());
                    }
                    let grid = s.layout == "grid";
                    let cols = if grid {
                        if count > 4 { 3 } else { 2 }
                    } else {
                        count
                    };
                    let rows = count.div_ceil(cols);
                    let w = (1160. - 32. * (cols - 1) as f64) / cols as f64;
                    let row_h = (content_bottom - content_top) / rows as f64;
                    let (label_size, title_size) = if grid { (16., 27.) } else { (17., 36.) };
                    for (j, c) in s.columns.iter().enumerate() {
                        let x = 60. + (w + 32.) * (j % cols) as f64;
                        let y = content_top + row_h * (j / cols) as f64;
                        let label_h = line_box(label_size);
                        text(
                            &mut e,
                            &c.label,
                            [x, y, w, label_h],
                            label_size,
                            500,
                            "#6b6a64",
                            "left",
                        );
                        let title_top = y + label_h + 6.;
                        let title_h = text_height(&c.title, title_size, w);
                        text(
                            &mut e,
                            &c.title,
                            [x, title_top, w, title_h],
                            title_size,
                            600,
                            "#1B365D",
                            "left",
                        );
                        let body_top = title_top + title_h + 10.;
                        let body_h = (y + row_h - 14. - body_top).max(line_box(BODY));
                        text(
                            &mut e,
                            &c.body,
                            [x, body_top, w, body_h],
                            BODY,
                            400,
                            "#3d3d3a",
                            "left",
                        );
                    }
                }
                "diagram" => {
                    let figures: Vec<_> = s.mermaid.split("\n---FIGURE---\n").collect();
                    let slot = (content_bottom - content_top).max(80.) / figures.len() as f64;
                    for (fig, code) in figures.iter().enumerate() {
                        let relative = format!("assets/slide-{n:02}-overview-{}.svg", fig + 1);
                        let (w, h) = diagram(ctx, code, &dir.join(&relative))?;
                        let scale = (1160. / w).min((slot - 12.) / h);
                        block(
                            &mut e,
                            "svg",
                            [
                                60. + (1160. - w * scale) / 2.,
                                content_top + slot * fig as f64 + (slot - h * scale) / 2.,
                                w * scale,
                                h * scale,
                            ],
                            "",
                            &relative,
                        );
                    }
                }
                _ => return Err(format!("미지원 배치: {}", s.layout).into()),
            }
            text(
                &mut e,
                &n.to_string(),
                [1190., 680., 30., 23.],
                16.,
                400,
                "#6b6a64",
                "right",
            );
        }
        html.push_str(&format!(
            "<div class=\"frame\"><section class=\"slide\" aria-label=\"{}\">",
            esc(&source.title)
        ));
        for item in &e {
            let geometry = format!(
                "left:{}px;top:{}px;width:{}px;height:{}px;",
                item.x, item.y, item.w, item.h
            );
            match item.kind.as_str() {
                "text" => html.push_str(&format!("<div class=\"el txt\" style=\"{geometry}font-size:{}px;font-weight:{};color:{};text-align:{}\">{}</div>",item.size,item.weight,item.color,item.align,esc(&item.text))),
                "rect" => html.push_str(&format!("<div class=\"el\" style=\"{geometry}background:{}\"></div>",item.color)),
                "svg"|"image" => {
                    let mime=if item.kind=="svg" {"image/svg+xml"} else if item.asset.ends_with(".png") {"image/png"} else {"image/jpeg"};
                    let asset=if item.kind=="svg" {dir.join(&item.asset).with_extension("print.svg")} else {dir.join(&item.asset)};
                    let visual_type=if item.visual_type.is_empty() {String::new()} else {format!(" data-visual-type=\"{}\"",esc(&item.visual_type))};
                    html.push_str(&format!("<img class=\"el\"{visual_type} alt=\"{}\" style=\"{geometry}\" src=\"data:{mime};base64,{}\">",if item.kind=="svg" {"원고 요약 흐름도"} else {"원고 시각자료"},ctx.base64(&asset)?));
                },
                "table" => {
                    let part = table.as_ref().ok_or("표 조판 정보 없음")?;
                    html.push_str(&format!("<div class=\"el\" style=\"{geometry}\">{}</div>",part.svg));
                }, _=>return Err("알 수 없는 요소".into()),
            }
        }
        let notes = source_details(source);
        // 이미지로 확정한 장은 접근 가능한 캡션에서도 원고 제목을 읽을 수 있게 한다.
        let image_title = if s.layout == "image" {
            format!("{} · ", esc(&source.title))
        } else {
            String::new()
        };
        html.push_str(&format!("</section><details class=\"notes\"><summary>{n:02} · {image_title}발표자 노트와 원고 상세</summary><pre>{}</pre>",esc(&notes)));
        for (j, block) in source.manuscript.split("```mermaid").skip(1).enumerate() {
            let original = block.split("```").next().ok_or("Mermaid 닫힘 없음")?.trim();
            let dest = assets.join(format!("slide-{n:02}-source-{}.svg", j + 1));
            diagram(ctx, original, &dest)?;
            html.push_str(&format!("<p>원본 Mermaid 전체도 — 발표 화면 요약도와 별도 보존</p><img class=\"source-diagram\" alt=\"원본 Mermaid 전체 흐름도\" src=\"data:image/svg+xml;base64,{}\">",ctx.base64(&dest)?));
        }
        html.push_str("</details></div>");
        scenes.push(Scene {
            source_number: source.number,
            table_layout: table.as_ref(),
            number: n,
            title: source.title.clone(),
            notes,
            elements: e,
        });
    }
    html.push_str("<script>function fit(){const w=Math.min(1280,window.innerWidth-32),s=w/1280;document.querySelectorAll('.frame').forEach(f=>{f.style.width=w+'px';const a=f.querySelector('.slide');a.style.transformOrigin='top left';a.style.transform='scale('+s+')';a.style.marginBottom=(720*s-720)+'px';f.querySelector('.notes').style.width=w+'px'})}window.addEventListener('resize',fit);fit()</script></body></html>");
    let html_path = dir.join(format!("{}.html", deck.name));
    fs::write(&html_path, &html)?;
    // WeasyPrint는 keep-all을 무시한다. 수식을 먼저 SVG로 바꾼 PDF 전용 사본에만
    // 한글 어절 결합 문자를 넣는다(상류 render 순서: 수식 → 강조 → 한글).
    let pdf_source = assets.join(format!("{}.pdf-source.html", deck.name));
    fs::write(&pdf_source, &html)?;
    crate::call(
        ctx.command(&ctx.python, 300)
            .arg(ctx.skill.join("scripts/math_render.py"))
            .arg("--in-place")
            .arg(&pdf_source),
        None,
    )?;
    fs::write(
        &pdf_source,
        crate::hangul::join_hangul_words(&fs::read_to_string(&pdf_source)?),
    )?;
    let scene_path = dir.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(
            &serde_json::json!({"name":deck.name,"source":deck.source,"lang":deck.lang,"width":1280,"height":720,"font":"Pretendard","slides":scenes}),
        )?,
    )?;
    let contracts:Vec<_>=pages.iter().map(|(s,src,_)|serde_json::json!({"layout":if s.layout=="cover" {"cover"} else {"content"},"title":if s.display_title.is_empty() {&src.title} else {&s.display_title},"cap":s.lead})).collect();
    fs::write(
        assets.join("composed-content.json"),
        serde_json::to_string_pretty(
            &serde_json::json!({"type":"slides","lang":deck.lang,"brief":{"audience":"프로젝트 이해관계자 및 기술 검토자","job":"원고를 발표 화면과 노트로 구성","template":format!("slides-weasy-{}",deck.lang),"formats":["html","pdf","pptx"],"page_target":pages.len(),"acceptance_checks":["본편 페이지 수","발표자 노트 보존","Pretendard와 16:9","페이지 넘침 및 가독성 확인"]},"content":{"title":sources[0].title,"audience":"프로젝트 이해관계자 및 기술 검토자","slides":contracts}}),
        )?,
    )?;
    let report = crate::call(
        ctx.command(&ctx.python, 300)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("FONTCONFIG_FILE", font_config)
            .arg(ctx.skill.join("scripts/library_adapter.py"))
            .arg("render-slides")
            .arg(&ctx.skill)
            .arg(scene_path)
            .arg(&pdf_source),
        None,
    )?;
    let mut result: Value = serde_json::from_str(&report)?;
    result["deliver"] = deliver(
        ctx,
        &html,
        &html_path,
        &assets.join("composed-content.json"),
        &result,
        &facts,
        charts,
    );
    Ok(result)
}

/// 슬라이드 마감 검사. 쪽 수 불일치는 어댑터가 이미 build를 멈춘다.
fn deliver(
    ctx: &Context,
    html: &str,
    html_path: &Path,
    content: &Path,
    rendered: &Value,
    facts: &std::io::Result<String>,
    charts: usize,
) -> Value {
    use crate::deliver::{Delivery, Status};
    let mut delivery = Delivery::default();
    delivery.scan_html(html);
    let (inline, issues) = crate::chart::check_text(html);
    delivery.issues(
        "data charts",
        format!("생성 차트 {}개가 스펙과 일치", charts + inline),
        &issues,
    );
    delivery.line(
        Status::Ok,
        "render",
        format!(
            "슬라이드 {}장, PDF {}쪽",
            rendered["slides"], rendered["pdf_pages"]
        ),
    );
    let original = html_path.with_file_name("content.json");
    let mut contracts = vec![(content, "content coverage")];
    if original.exists() {
        contracts.push((&original, "original content coverage"));
    }
    for (path, check) in contracts {
        match ctx.adapter("check-content", &[path, html_path], None) {
            Ok(raw) => delivery.line(
                Status::Ok,
                check,
                raw.trim().chars().take(300).collect::<String>(),
            ),
            Err(error) => delivery.line(
                Status::Error,
                check,
                crate::deliver::failure_summary(&error.to_string()),
            ),
        }
    }
    delivery.facts(ctx, facts, html_path, "slides");
    delivery.finish()
}
