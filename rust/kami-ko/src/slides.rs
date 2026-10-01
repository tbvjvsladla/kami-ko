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
}
#[derive(Serialize)]
struct Scene {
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
        sources.len()
    );
    let mut scenes = Vec::new();
    for (i, (s, source)) in deck.slides.iter().zip(&sources).enumerate() {
        let n = i + 1;
        if source.number != n {
            return Err("원고 슬라이드 번호 불연속".into());
        }
        let mut e = Vec::new();
        if s.layout == "cover" {
            text(
                &mut e,
                &source.title,
                [80., 240., 1120., 160.],
                55.,
                600,
                "#1B365D",
                "center",
            );
            text(
                &mut e,
                &s.subtitle,
                [80., 425., 1120., 90.],
                27.,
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
            text(
                &mut e,
                if s.display_title.is_empty() {
                    &source.title
                } else {
                    &s.display_title
                },
                [60., 78., 1160., 100.],
                34.,
                600,
                "#1B365D",
                "left",
            );
            text(
                &mut e,
                &s.lead,
                [60., 195., 1160., 74.],
                24.,
                400,
                "#3d3d3a",
                "left",
            );
            match s.layout.as_str() {
                "visual" => {
                    let relative = format!("assets/slide-{n:02}-visual.svg");
                    let (visual, w, h) =
                        crate::visual::prepare(ctx, &dir.join(&s.visual), &dir.join(&relative))?;
                    // 설명이 없는 시각자료 중심 장은 본문 영역까지 그림에 배정한다.
                    let top = if s.lead.is_empty() { 190.0 } else { 280.0 };
                    let available = 594.0 - top;
                    let scale = (1160.0 / w).min(available / h);
                    block(
                        &mut e,
                        "svg",
                        [
                            60.0 + (1160.0 - w * scale) / 2.0,
                            top + (available - h * scale) / 2.0,
                            w * scale,
                            h * scale,
                        ],
                        "",
                        &relative,
                    );
                    text(
                        &mut e,
                        &visual.caption,
                        [60.0, 606.0, 1160.0, 32.0],
                        18.0,
                        400,
                        "#6b6a64",
                        "left",
                    );
                }
                "table" => {
                    let cols = s.rows.first().map_or(0, Vec::len);
                    if cols == 0 || s.rows.len() < 2 || s.rows.iter().any(|r| r.len() != cols) {
                        return Err("표에는 같은 열 개수의 머리행과 본문행이 필요합니다".into());
                    }
                    e.push(Element {
                        kind: "table".into(),
                        x: 60.,
                        y: 280.,
                        w: 1160.,
                        h: 330.,
                        size: 22.,
                        weight: 400,
                        color: "#141413".into(),
                        align: "left".into(),
                        text: String::new(),
                        asset: String::new(),
                        rows: s.rows.clone(),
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
                    let scale = (1160. / w).min(320. / h);
                    block(
                        &mut e,
                        "image",
                        [
                            60. + (1160. - w * scale) / 2.,
                            275. + (320. - h * scale) / 2.,
                            w * scale,
                            h * scale,
                        ],
                        "",
                        &relative,
                    );
                    text(
                        &mut e,
                        &s.caption,
                        [60., 606., 1160., 32.],
                        18.,
                        400,
                        "#6b6a64",
                        "left",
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
                    let w = (1160. - 32. * (cols - 1) as f64) / cols as f64;
                    for (j, c) in s.columns.iter().enumerate() {
                        let x = 60. + (w + 32.) * (j % cols) as f64;
                        let y = if grid {
                            278. + 169. * (j / cols) as f64
                        } else {
                            288.
                        };
                        if grid {
                            text(
                                &mut e,
                                &c.label,
                                [x, y, w, 25.],
                                16.,
                                500,
                                "#6b6a64",
                                "left",
                            );
                            text(
                                &mut e,
                                &c.title,
                                [x, y + 29., w, 42.],
                                27.,
                                600,
                                "#1B365D",
                                "left",
                            );
                            text(
                                &mut e,
                                &c.body,
                                [x, y + 77., w, 78.],
                                22.,
                                400,
                                "#3d3d3a",
                                "left",
                            );
                        } else {
                            text(
                                &mut e,
                                &c.label,
                                [x, y, w, 29.],
                                17.,
                                500,
                                "#6b6a64",
                                "left",
                            );
                            text(
                                &mut e,
                                &c.title,
                                [x, y + 52., w, 63.],
                                36.,
                                600,
                                "#1B365D",
                                "left",
                            );
                            text(
                                &mut e,
                                &c.body,
                                [x, y + 143., w, 166.],
                                23.,
                                400,
                                "#3d3d3a",
                                "left",
                            );
                        }
                    }
                }
                "diagram" => {
                    let figures: Vec<_> = s.mermaid.split("\n---FIGURE---\n").collect();
                    let slot = 310. / figures.len() as f64;
                    for (fig, code) in figures.iter().enumerate() {
                        let relative = format!("assets/slide-{n:02}-overview-{}.svg", fig + 1);
                        let (w, h) = diagram(ctx, code, &dir.join(&relative))?;
                        let scale = (1160. / w).min((slot - 12.) / h);
                        block(
                            &mut e,
                            "svg",
                            [
                                60. + (1160. - w * scale) / 2.,
                                268. + slot * fig as f64 + (slot - h * scale) / 2.,
                                w * scale,
                                h * scale,
                            ],
                            "",
                            &relative,
                        );
                    }
                    text(
                        &mut e,
                        &s.caption,
                        [60., 598., 1160., 40.],
                        18.,
                        400,
                        "#6b6a64",
                        "left",
                    );
                }
                _ => return Err(format!("미지원 배치: {}", s.layout).into()),
            }
            text(
                &mut e,
                &s.conclusion,
                [60., 648., 1125., 44.],
                20.,
                500,
                "#1B365D",
                "left",
            );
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
                    html.push_str(&format!("<img class=\"el\" alt=\"{}\" style=\"{geometry}\" src=\"data:{mime};base64,{}\">",if item.kind=="svg" {"원고 요약 흐름도"} else {"원고 시각자료"},ctx.base64(&asset)?));
                },
                "table" => {
                    html.push_str(&format!("<table class=\"el\" style=\"{geometry}border-collapse:collapse;table-layout:fixed;font-size:{}px\">",item.size));
                    for (ri,row) in item.rows.iter().enumerate() {
                        html.push_str("<tr>");
                        for cell in row { let tag=if ri==0 {"th"} else {"td"}; html.push_str(&format!("<{tag} style=\"padding:10px 12px;border-bottom:1px solid #d8d6cd;text-align:left;overflow-wrap:anywhere\">{}</{tag}>",esc(cell))); }
                        html.push_str("</tr>");
                    }
                    html.push_str("</table>");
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
            number: n,
            title: source.title.clone(),
            notes,
            elements: e,
        });
    }
    html.push_str("<script>function fit(){const w=Math.min(1280,window.innerWidth-32),s=w/1280;document.querySelectorAll('.frame').forEach(f=>{f.style.width=w+'px';const a=f.querySelector('.slide');a.style.transformOrigin='top left';a.style.transform='scale('+s+')';a.style.marginBottom=(720*s-720)+'px';f.querySelector('.notes').style.width=w+'px'})}window.addEventListener('resize',fit);fit()</script></body></html>");
    fs::write(dir.join(format!("{}.html", deck.name)), html)?;
    let scene_path = dir.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(
            &serde_json::json!({"name":deck.name,"source":deck.source,"lang":deck.lang,"width":1280,"height":720,"font":"Pretendard","slides":scenes}),
        )?,
    )?;
    let contracts:Vec<_>=deck.slides.iter().zip(&sources).map(|(s,src)|serde_json::json!({"layout":if s.layout=="cover" {"cover"} else {"content"},"title":src.title,"cap":s.lead})).collect();
    fs::write(
        dir.join("content.json"),
        serde_json::to_string_pretty(
            &serde_json::json!({"type":"slides","lang":deck.lang,"brief":{"audience":"프로젝트 이해관계자 및 기술 검토자","job":"원고를 발표 화면과 노트로 구성","template":format!("slides-weasy-{}",deck.lang),"formats":["html","pdf","pptx"],"page_target":sources.len(),"acceptance_checks":["본편 페이지 수","발표자 노트 보존","Pretendard와 16:9","페이지 넘침 및 가독성 확인"]},"content":{"title":sources[0].title,"audience":"프로젝트 이해관계자 및 기술 검토자","slides":contracts}}),
        )?,
    )?;
    let report = crate::call(
        ctx.command(&ctx.python, 300)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("FONTCONFIG_FILE", font_config)
            .arg(ctx.skill.join("scripts/library_adapter.py"))
            .arg("render-slides")
            .arg(&ctx.skill)
            .arg(scene_path),
        None,
    )?;
    Ok(serde_json::from_str(&report)?)
}
