//! Pandoc의 Markdown AST를 최신 Kami HTML·수식 렌더러에 연결한다.
use crate::{Context, Result, call, esc, report_blocks};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn plain(value: &Value) -> String {
    match value {
        Value::Array(items) => items.iter().map(plain).collect::<String>(),
        Value::Object(item) => match item.get("t").and_then(Value::as_str) {
            Some("Str" | "MetaString") => item
                .get("c")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            Some("Space" | "SoftBreak" | "LineBreak") => " ".into(),
            Some("Code" | "Math") => item
                .get("c")
                .and_then(Value::as_array)
                .and_then(|c| c.get(1))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            _ => item.get("c").map(plain).unwrap_or_default(),
        },
        _ => String::new(),
    }
}

struct Assets {
    diagrams: usize,
    charts: usize,
    visuals: usize,
    math: usize,
    images: usize,
    tables: usize,
    default_code_theme: String,
    code_blocks: Vec<Value>,
    docx_replacements: Vec<(String, String)>,
}

fn code_block_meta(classes: &[Value], default_theme: &str) -> (String, String) {
    let mut theme = default_theme.to_owned();
    let mut lang_prefixed: Option<String> = None;
    let mut bare_lang: Option<String> = None;

    for raw in classes.iter().filter_map(Value::as_str) {
        let lower = raw.to_ascii_lowercase();
        match lower.as_str() {
            "dark" | "kami-code-dark" => {
                theme = "dark".into();
                continue;
            }
            "light" | "kami-code-light" => {
                theme = "light".into();
                continue;
            }
            "sourcecode" | "numberlines" => continue,
            _ => {}
        }
        if let Some(rest) = lower.strip_prefix("language-") {
            if !rest.is_empty() && lang_prefixed.is_none() {
                lang_prefixed = Some(rest.to_owned());
            }
        } else if !lower.is_empty() && bare_lang.is_none() {
            bare_lang = Some(lower);
        }
    }

    let language = lang_prefixed
        .or(bare_lang)
        .unwrap_or_else(|| "text".to_owned());
    (language, theme)
}

fn visit(
    ctx: &Context,
    node: &mut Value,
    source_dir: &Path,
    output: &Path,
    assets: &mut Assets,
) -> Result<()> {
    match node.get("t").and_then(Value::as_str) {
        Some("Div")
            if node["c"][0][1]
                .as_array()
                .is_some_and(|classes| classes.iter().any(|s| s == "kami-landscape")) =>
        {
            visit(ctx, &mut node["c"][1], source_dir, output, assets)?;
            let protocol: Value =
                serde_json::from_str(&ctx.pandoc(&["-f", "markdown", "-t", "json"], "")?)?;
            let document = json!({"pandoc-api-version":protocol["pandoc-api-version"],"meta":{},"blocks":node["c"][1]});
            let content = ctx.pandoc(
                &[
                    "-f",
                    "json",
                    "-t",
                    "html5",
                    "--mathjax",
                    "--wrap=none",
                    "--syntax-highlighting=none",
                ],
                &serde_json::to_string(&document)?,
            )?;
            if content.contains("<!--kami-landscape-start-->") {
                return Err("가로 페이지 블록을 중첩할 수 없습니다".into());
            }
            *node = json!({"t":"RawBlock","c":["html",format!("<!--kami-landscape-start--><div class=\"kami-landscape\">{content}</div><!--kami-landscape-end-->")]});
            return Ok(());
        }
        Some("Div") if report_blocks::is_terminal(node) => {
            *node = json!({"t":"RawBlock","c":["html",report_blocks::terminal_html(node)?]});
            return Ok(());
        }
        Some("Div") if report_blocks::is_fixed_columns(node) => {
            visit(ctx, &mut node["c"][1], source_dir, output, assets)?;
            return report_blocks::mark_fixed_columns(node);
        }
        Some("CodeBlock") => {
            let c = node["c"].as_array().ok_or("Pandoc CodeBlock 구조 오류")?;
            if c[0][1]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s == "kami-visual"))
            {
                let contract =
                    source_dir.join(c[1].as_str().ok_or("시각자료 계약 경로 없음")?.trim());
                assets.diagrams += 1;
                assets.visuals += 1;
                let dest = output.join(format!("assets/visual-{:03}.svg", assets.diagrams));
                let (visual, width, height) = crate::visual::prepare(ctx, &contract, &dest)?;
                assets.charts += crate::chart::find_charts(&fs::read_to_string(&dest)?).len();
                let uri = format!(
                    "data:image/svg+xml;base64,{}",
                    ctx.base64(&dest.with_extension("print.svg"))?
                );
                assets.docx_replacements.push((
                    uri.clone(),
                    dest.with_extension("png").to_string_lossy().into(),
                ));
                let available_width = if visual.landscape { 253.0 } else { 166.0 };
                let available_height = if visual.landscape { 140.0 } else { 210.0 };
                let scale = (available_width / width).min(available_height / height);
                let figure = format!(
                    "<figure class=\"kami-visual\" data-visual-type=\"{}\"><img alt=\"{}\" src=\"{}\" style=\"width:{}mm;height:{}mm\" width=\"{}\" height=\"{}\"><figcaption>{}</figcaption></figure>",
                    esc(&visual.kind),
                    esc(&visual.caption),
                    uri,
                    width * scale,
                    height * scale,
                    width * scale * 96.0 / 25.4,
                    height * scale * 96.0 / 25.4,
                    esc(&visual.caption)
                );
                let figure = if visual.landscape {
                    format!(
                        "<!--kami-landscape-start--><div class=\"kami-landscape\">{figure}</div><!--kami-landscape-end-->"
                    )
                } else {
                    figure
                };
                *node = json!({"t":"RawBlock","c":["html",figure]});
                return Ok(());
            }
            let is_mermaid = c[0][1].as_array().is_some_and(|a| {
                a.iter().any(|s| {
                    s.as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("mermaid"))
                })
            });
            if is_mermaid {
                let code = c[1].as_str().ok_or("Mermaid 원문 없음")?;
                assets.diagrams += 1;
                let dest = output.join(format!("assets/mermaid-{:03}.svg", assets.diagrams));
                ctx.mermaid(code, &dest)?;
                let uri = format!(
                    "data:image/svg+xml;base64,{}",
                    ctx.base64(&dest.with_extension("print.svg"))?
                );
                assets.docx_replacements.push((
                    uri.clone(),
                    dest.with_extension("png").to_string_lossy().into(),
                ));
                *node = json!({"t":"RawBlock","c":["html",format!("<figure class=\"mermaid-figure\"><img alt=\"원문 Mermaid 다이어그램 {}\" src=\"{}\"></figure>",assets.diagrams,uri)]});
                return Ok(());
            }
            let classes = c[0][1].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let code = c[1].as_str().unwrap_or_default();
            let (language, theme) = code_block_meta(classes, &assets.default_code_theme);
            assets.code_blocks.push(json!({
                "language": language,
                "theme": theme,
                "code": code,
            }));
        }
        Some("Math") => {
            assets.math += 1;
        }
        Some("RawBlock" | "RawInline") => {
            let c = &node["c"];
            if c[0].as_str().is_some_and(|s| s == "tex" || s == "latex") {
                let text = c[1].as_str().ok_or("LaTeX 원문 없음")?;
                if text.trim_start().starts_with("\\begin{") {
                    assets.math += 1;
                    let kind = node["t"].as_str().ok_or("LaTeX 노드 유형 없음")?;
                    let tag = if kind == "RawInline" { "span" } else { "div" };
                    *node =
                        json!({"t":kind,"c":["html",format!("<{tag}>\\[{}\\]</{tag}>",esc(text))]});
                    return Ok(());
                }
                return Err(format!(
                    "HTML에서 조용히 누락될 LaTeX 명령입니다: {}",
                    text.chars().take(100).collect::<String>()
                )
                .into());
            }
        }
        Some("Table") => {
            assets.tables += 1;
            let columns = node["c"][2].as_array().map_or(0, Vec::len);
            // 원고에 명시한 열 너비는 존중한다. 기본 너비일 때만 긴 식별자·설명에
            // 더 많은 공간을 배분하며 셀 내용과 숫자는 바꾸지 않는다.
            let mut weights = vec![4.0_f64; columns];
            let mut table_rows = Vec::new();
            if let Some(head) = node["c"][3][1].as_array() {
                table_rows.extend(head.iter());
            }
            if let Some(bodies) = node["c"][4].as_array() {
                for body in bodies {
                    for index in [2, 3] {
                        if let Some(rows) = body[index].as_array() {
                            table_rows.extend(rows.iter());
                        }
                    }
                }
            }
            for row in table_rows {
                if let Some(cells) = row[1].as_array() {
                    for (index, cell) in cells.iter().take(columns).enumerate() {
                        let count = plain(&cell[4])
                            .chars()
                            .map(|c| if c.is_ascii() { 1.0 } else { 1.6 })
                            .sum::<f64>();
                        weights[index] = weights[index].max(count.clamp(4.0, 40.0));
                    }
                }
            }
            let sum = weights.iter().sum::<f64>();
            if sum > 0.0
                && let Some(specs) = node["c"][2].as_array_mut()
            {
                let all_default = specs.iter().all(|s| s[1]["t"] == "ColWidthDefault");
                if all_default {
                    for (spec, weight) in specs.iter_mut().zip(weights) {
                        spec[1] = json!({"t":"ColWidth","c":weight/sum});
                    }
                }
            }
            let rows = node["c"][4].as_array().map_or(0, |bodies| {
                bodies
                    .iter()
                    .map(|b| b[3].as_array().map_or(0, Vec::len))
                    .sum::<usize>()
            });
            if let Some(classes) = node["c"][0][1].as_array_mut() {
                classes.push(json!("kami-table"));
                if columns >= 5 || rows >= 8 {
                    classes.push(json!("compact"));
                }
                if rows >= 12 {
                    classes.push(json!("long-table"));
                }
            }
        }
        Some("Image") => {
            let target = node["c"][2][0]
                .as_str()
                .ok_or("이미지 경로 없음")?
                .to_owned();
            if target.starts_with("data:") {
                return Ok(());
            }
            if target.starts_with("http:") || target.starts_with("https:") {
                return Err(
                    format!("외부 이미지를 로컬 자산으로 준비해야 합니다: {target}").into(),
                );
            }
            let decoded = target.replace("%20", " ");
            let path = if decoded.starts_with("file://") {
                PathBuf::from(decoded.trim_start_matches("file://"))
            } else {
                source_dir.join(decoded)
            };
            let path = fs::canonicalize(&path)
                .map_err(|e| format!("입력 이미지가 없습니다: {}: {e}", path.display()))?;
            assets.images += 1;
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .ok_or("이미지 확장자 없음")?;
            let dest = output.join(format!("assets/image-{:03}.{ext}", assets.images));
            fs::copy(&path, &dest)?;
            let mime = match ext.to_ascii_lowercase().as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => return Err(format!("지원하지 않는 이미지: {ext}").into()),
            };
            let uri = format!("data:{mime};base64,{}", ctx.base64(&dest)?);
            if ext.eq_ignore_ascii_case("svg") {
                call(
                    ctx.command(crate::native("rsvg-convert"), 45)
                        .args(["-w", "1600", "-o"])
                        .arg(dest.with_extension("png"))
                        .arg(&dest),
                    None,
                )?;
                assets.docx_replacements.push((
                    uri.clone(),
                    dest.with_extension("png").to_string_lossy().into(),
                ));
            }
            node["c"][2][0] = json!(uri);
        }
        _ => {}
    }
    match node {
        Value::Array(items) => {
            for child in items {
                visit(ctx, child, source_dir, output, assets)?;
            }
        }
        Value::Object(items) => {
            for child in items.values_mut() {
                visit(ctx, child, source_dir, output, assets)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn attr<'a>(svg: &'a str, name: &str) -> Result<&'a str> {
    let token = format!("{name}=\"");
    svg.split(&token)
        .nth(1)
        .and_then(|s| s.split('"').next())
        .ok_or_else(|| format!("SVG {name} 없음").into())
}

fn office_html(
    ctx: &Context,
    html: &str,
    output: &Path,
    replacements: &[(String, String)],
) -> Result<String> {
    let mut result = String::new();
    let mut cursor = 0;
    let mut count = 0;
    while let Some(start) = html[cursor..].find("<svg") {
        let start = cursor + start;
        let end = svg_end(html, start)?;
        let svg = &html[start..end];
        let dims: Vec<f64> = attr(svg, "viewBox")?
            .split_whitespace()
            .map(str::parse)
            .collect::<std::result::Result<_, _>>()?;
        if dims.len() != 4 || dims[2] <= 0.0 || dims[3] <= 0.0 {
            return Err("SVG viewBox 크기 오류".into());
        }
        count += 1;
        let asset = output.join(format!("assets/math-{count:03}.svg"));
        fs::write(&asset, svg)?;
        let width = (dims[2] * 14.0 / 1000.0).clamp(5.0, 600.0);
        let height = width * dims[3] / dims[2];
        call(
            ctx.command(crate::native("rsvg-convert"), 45)
                .arg("-w")
                .arg((width * 4.0).ceil().to_string())
                .arg("-o")
                .arg(asset.with_extension("png"))
                .arg(&asset),
            None,
        )?;
        result.push_str(&html[cursor..start]);
        result.push_str(&format!(
            "<img src=\"{}\" width=\"{}\" height=\"{}\" alt=\"수식 {count}\">",
            esc(&asset.with_extension("png").to_string_lossy()),
            width.round(),
            height.round()
        ));
        cursor = end;
    }
    result.push_str(&html[cursor..]);
    for (from, to) in replacements {
        result = result.replace(from, &esc(to));
    }
    Ok(report_blocks::office_markers(&result)
        .replace(
            "<!--kami-landscape-start-->",
            "<p>KAMI_SECTION_LANDSCAPE_BEGIN</p>",
        )
        .replace(
            "<!--kami-landscape-end-->",
            "<p>KAMI_SECTION_LANDSCAPE_END</p>",
        ))
}

// MathJax의 행렬·줄바꿈은 SVG 안에 다시 SVG를 만든다.
// 첫 닫기 태그에서 자르면 PDF는 성공해도 DOCX용 SVG가 잘린다.
fn svg_end(html: &str, start: usize) -> Result<usize> {
    let mut depth = 1;
    let mut cursor = start + 4;
    while depth > 0 {
        let close = html[cursor..]
            .find("</svg>")
            .map(|p| p + cursor)
            .ok_or("SVG 닫기 없음")?;
        let open = html[cursor..].find("<svg").map(|p| p + cursor);
        if let Some(open) = open.filter(|p| *p < close) {
            depth += 1;
            cursor = open + 4;
        } else {
            depth -= 1;
            cursor = close + 6;
        }
    }
    Ok(cursor)
}

/// `report`와 `report-package`의 선택 옵션. 기본값은 옵션이 없던 때와 같은 결과를 낸다.
#[derive(Default)]
pub struct Options {
    pub form_spec: Option<PathBuf>,
    /// form-spec의 바닥글과 표지 추가 정보를 DOCX에도 넣는다.
    pub docx_marks: bool,
    /// DOCX의 모든 구역을 A4 가로로 만든다.
    pub docx_landscape: bool,
    /// 배포용 글꼴을 DOCX에 내장한다.
    pub embed_fonts: bool,
}

pub fn build(ctx: &Context, source: &Path, output: &Path, options: &Options) -> Result<Value> {
    let loaded_spec = options
        .form_spec
        .as_deref()
        .map(crate::form_spec::LoadedFormSpec::load)
        .transpose()?;
    let stem = loaded_spec.as_ref().map_or("report", |s| s.stem());
    let pdf_name = format!("{stem}.pdf");
    let docx_name = format!("{stem}.docx");
    let html_name = format!("{stem}.html");
    let source = fs::canonicalize(source)?;
    fs::create_dir_all(output.join("assets"))?;
    let output = fs::canonicalize(output)?;
    if output.join(&pdf_name).exists() || output.join(&docx_name).exists() {
        return Err("최종 산출물이 이미 있습니다. 새 출력 폴더를 사용하세요.".into());
    }
    let source_dir = source.parent().ok_or("입력 디렉터리 없음")?;
    let facts = fs::read_to_string(source_dir.join("facts.json"));
    let markdown = fs::read_to_string(&source)?;
    fs::write(output.join("source.md"), &markdown)?;
    let mut ast: Value = serde_json::from_str(&ctx.pandoc(
        &[
            "-f",
            "markdown+tex_math_dollars+tex_math_single_backslash+raw_tex+lists_without_preceding_blankline",
            "-t",
            "json",
        ],
        &markdown,
    )?)?;
    let meta = ast["meta"].clone();
    let mut title = plain(&meta["title"]);
    if title.is_empty() {
        title = ast["blocks"]
            .as_array()
            .and_then(|a| a.iter().find(|b| b["t"] == "Header"))
            .map(|h| plain(&h["c"][2]))
            .unwrap_or_else(|| {
                source
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into()
            });
    }
    let input_lang = plain(&meta["lang"]);
    let lang = match input_lang.as_str() {
        "en" | "en-US" | "en-GB" => "en",
        "" | "ko" | "ko-KR" => "ko",
        other => return Err(format!("지원 언어는 ko/en입니다: {other}").into()),
    };
    let input_code_theme = plain(&meta["code_theme"]).trim().to_ascii_lowercase();
    let code_theme = match input_code_theme.as_str() {
        "" | "light" => "light",
        "dark" => "dark",
        other => return Err(format!("지원 code_theme는 light/dark입니다: {other}").into()),
    };
    let before_toc = report_blocks::take_before_toc(&mut ast["blocks"])?;
    // 표지에서 이미 표시한 원고 제목만 본문에서 중복하지 않는다.
    // 연속 H1이 제목만 있는 빈 페이지를 만드는 것을 방지한다.
    if let Some(blocks) = ast["blocks"].as_array_mut()
        && blocks
            .first()
            .is_some_and(|b| b["t"] == "Header" && b["c"][0] == 1 && plain(&b["c"][2]) == title)
    {
        blocks.remove(0);
    }
    let has_before_toc = before_toc.is_some();
    if let (Some(block), Some(blocks)) = (before_toc, ast["blocks"].as_array_mut()) {
        // 원자료 대조와 수식 번호가 보이는 순서를 따르도록 document.json보다 먼저 옮긴다.
        blocks.insert(0, block);
    }
    report_blocks::check_blocks(&ast["blocks"])?;
    let mut assets = Assets {
        diagrams: 0,
        charts: 0,
        visuals: 0,
        math: 0,
        images: 0,
        tables: 0,
        default_code_theme: code_theme.to_owned(),
        code_blocks: Vec::new(),
        docx_replacements: Vec::new(),
    };
    fs::write(output.join("document.json"), serde_json::to_vec(&ast)?)?;
    ast["blocks"] = serde_json::from_str(&ctx.adapter(
        "report-references",
        &[],
        Some(&serde_json::to_string(&ast["blocks"])?),
    )?)?;
    visit(ctx, &mut ast["blocks"], source_dir, &output, &mut assets)?;
    if has_before_toc {
        report_blocks::mark_before_toc(&mut ast["blocks"])?;
    }
    let ast_json = serde_json::to_string(&ast)?;
    let fragment = ctx.pandoc(
        &[
            "-f",
            "json",
            "-t",
            "html5",
            "--mathjax",
            "--wrap=none",
            "--syntax-highlighting=none",
        ],
        &ast_json,
    )?;
    let template = fs::read_to_string(
        ctx.skill
            .join(format!("assets/templates/long-doc-{lang}.html")),
    )?;
    let mut css = template
        .split("<style>")
        .nth(1)
        .and_then(|s| s.split("</style>").next())
        .ok_or("장문 템플릿 CSS 없음")?
        .to_owned();
    // 최종 HTML은 폰트까지 포함하여 상대 경로·네트워크 없이 열 수 있다.
    for (name, _) in [
        ("Regular", 400),
        ("Medium", 500),
        ("SemiBold", 600),
        ("Bold", 700),
    ] {
        css = css.replace(
            &format!("../fonts/Pretendard-{name}.ttf"),
            &format!(
                "data:font/ttf;base64,{}",
                ctx.base64(
                    &ctx.skill
                        .join(format!("assets/fonts/Pretendard-{name}.ttf"))
                )?
            ),
        );
    }
    if !assets.code_blocks.is_empty() || fragment.contains("<pre") {
        let mut d2_faces = String::new();
        for (name, weight) in [("Regular", 400), ("Bold", 700)] {
            let b64 = ctx.base64(&ctx.skill.join(format!("assets/fonts/D2Coding-{name}.ttf")))?;
            d2_faces.push_str(&format!(
                "@font-face{{font-family:D2Coding;src:url(\"data:font/ttf;base64,{b64}\") format(\"truetype\");font-weight:{weight};font-style:normal;}}\n"
            ));
        }
        css = format!("{d2_faces}{css}");
    }
    css = css
        .replace("{{문서 제목}}", &esc(&title))
        .replace("{{DOC_TITLE}}", &esc(&title))
        .replace("{{Document title}}", &esc(&title));
    css.push_str(".toc-entry{font-size:9pt;line-height:1.35}.toc .toc-entry a{padding:3pt 0}");
    css.push_str("@page kami-landscape{size:297mm 210mm;margin:20mm 22mm 22mm}.kami-landscape{page:kami-landscape;break-before:page;break-after:page}.kami-visual{margin:8mm 0;break-inside:avoid}.kami-visual img{display:block;margin:auto;max-width:100%;object-fit:contain}.kami-visual figcaption{font-size:9pt;color:#504e49;margin-top:4mm}@media screen{.kami-landscape{width:253mm;max-width:none;background:#f5f4ed;padding:10mm;margin:10mm 0}} ");
    css.push_str("table{table-layout:fixed}td code,th code{font-size:inherit;word-break:break-all;display:inline-block;max-width:100%;vertical-align:top}figure.mermaid-figure{break-inside:avoid}figure.mermaid-figure img{max-height:200mm;object-fit:contain}.cover-title{word-break:keep-all}");
    css.push_str("\n/* 최신 production의 긴 표 분할·그림 비율·코드 줄바꿈 지침을 적용한다. */\nbody{overflow-wrap:break-word}.long-table{break-inside:auto}tr{break-inside:avoid}thead{display:table-header-group}td,th{overflow-wrap:anywhere}td code,th code{overflow-wrap:anywhere;white-space:normal}code{font-family:Pretendard,sans-serif}pre{white-space:pre-wrap;overflow-wrap:anywhere;font-family:D2Coding,monospace;break-inside:auto;border:.5pt solid #e5e3d8;-webkit-print-color-adjust:exact;print-color-adjust:exact}pre code{font-family:D2Coding,monospace;background:transparent;padding:0;color:inherit}pre.kami-code-light{background:#faf9f5;border-color:#e5e3d8;color:#1f1f1d}pre.kami-code-dark{background:#1e1e1e;border-color:#333333;color:#d4d4d4}.mermaid-figure img{max-width:100%;height:auto}.MathJax text{font-family:Pretendard,sans-serif}.MathJax svg{max-width:100%;height:auto}hr{border:0;border-top:.5pt solid #e8e6dc;margin:16pt 0}.cover{min-height:220mm}.cover-title{overflow-wrap:anywhere}main>h1{break-before:page}.toc-entry a{display:block;color:#504e49;text-decoration:none;border-bottom:.25pt solid #e8e6dc;padding:5pt 0}.toc-entry a::after{content:target-counter(attr(href),page);float:right}.toc-entry{break-inside:avoid}@media screen{.toc-entry a::after{content:none}}");
    css.push_str(&report_blocks::css(&fragment));
    if let Some(ref spec) = loaded_spec {
        css.push_str(&spec.extra_css());
    }
    let mut toc = String::new();
    let mut toc_rows = Vec::new();
    for block in ast["blocks"].as_array().ok_or("문서 blocks 없음")? {
        if block["t"] == "Header" && block["c"][0].as_i64().is_some_and(|v| v <= 2) {
            let id = block["c"][1][0].as_str().unwrap_or_default();
            let heading = plain(&block["c"][2]);
            toc.push_str(&format!(
                "<div class=\"toc-entry\"><a href=\"#{}\">{}</a></div>",
                esc(id),
                esc(&heading)
            ));
            toc_rows.push((id.to_owned(), heading));
        }
    }
    let author = plain(&meta["author"]);
    let date = plain(&meta["date"]);
    let svg_exception_reason = plain(&meta["svg_exception_reason"]).trim().to_owned();
    let no_visuals_reason = plain(&meta["no_visuals_reason"]).trim().to_owned();
    let cover_section = match loaded_spec {
        Some(ref spec) => spec.cover_html(&title, &author, &date),
        None => format!(
            "<section class=\"cover\"><div><div class=\"cover-eyebrow\">KAMI · REPORT</div><h1 class=\"cover-title\">{}</h1></div><p class=\"cover-meta\">{}<br>{}</p></section>",
            esc(&title),
            esc(&author),
            esc(&date),
        ),
    };
    let (front, main) = report_blocks::split_before_toc(&fragment);
    let html = format!(
        "<!doctype html><html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><meta name=\"author\" content=\"{}\"><style>{css}</style></head><body>{cover_section}{front}<nav class=\"toc\"><h2>{}</h2>{toc}</nav><main>{main}</main></body></html>",
        esc(&title),
        esc(&author),
        if lang == "en" { "Contents" } else { "목차" }
    );
    let html_path = output.join(&html_name);
    fs::write(&html_path, &html)?;
    call(
        ctx.command(&ctx.python, 300)
            .arg(ctx.skill.join("scripts/math_render.py"))
            .arg("--in-place")
            .arg(&html_path),
        None,
    )?;
    if !assets.code_blocks.is_empty() || fragment.contains("<pre") {
        ctx.adapter("highlight-html", &[&html_path, Path::new(code_theme)], None)?;
    }
    let office_source = if assets.tables > 0 {
        ctx.adapter("report-tables", &[&html_path], None)?
    } else {
        fs::read_to_string(&html_path)?
    };
    report_blocks::check_before_toc(&office_source)?;
    let html = fs::read_to_string(&html_path)?;
    // WeasyPrint는 keep-all을 무시하므로 PDF 전용 사본에만 한글 어절 결합 문자를 넣는다.
    let pdf_source = output.join(format!("assets/{stem}.pdf-source.html"));
    fs::write(&pdf_source, crate::hangul::join_hangul_words(&html))?;
    let pdf_path = output.join(&pdf_name);
    let pdf: Value =
        serde_json::from_str(&ctx.adapter("render-pdf", &[&pdf_source, &pdf_path], None)?)?;
    let docx_html = office_html(ctx, &office_source, &output, &assets.docx_replacements)?;
    // HTML의 목차 UI는 Word 본문에서 중복시키지 않는다. 실제 제목·본문은 같은 HTML이다.
    let docx_html = if let (Some(a), Some(b)) = (docx_html.find("<nav "), docx_html.find("</nav>"))
    {
        format!("{}{}", &docx_html[..a], &docx_html[b + 6..])
    } else {
        docx_html
    };
    let docx_html = if has_before_toc {
        report_blocks::join_before_toc(&docx_html)
    } else {
        docx_html
    };
    let docx_html = if loaded_spec.is_some() && !author.is_empty() && !date.is_empty() {
        let old_meta = format!("<meta name=\"author\" content=\"{}\">", esc(&author));
        let new_meta = format!(
            "<meta name=\"author\" content=\"{} {}\">",
            esc(&author),
            esc(&date)
        );
        docx_html.replacen(&old_meta, &new_meta, 1)
    } else {
        docx_html
    };
    fs::write(output.join(format!("{stem}.docx-source.html")), &docx_html)?;
    let docx_path = output.join(&docx_name);
    ctx.pandoc(
        &[
            "-f",
            "html",
            "-t",
            "docx",
            "-o",
            docx_path.to_str().ok_or("DOCX 경로 인코딩 오류")?,
        ],
        &docx_html,
    )?;
    let mut docx_style = loaded_spec
        .as_ref()
        .map_or_else(|| json!({}), |spec| spec.docx_style());
    if options.docx_landscape {
        docx_style["landscape"] = json!(true);
    }
    if options.docx_marks {
        let spec = loaded_spec
            .as_ref()
            .ok_or("--docx-marks에는 --form-spec이 필요합니다")?;
        docx_style["marks"] = spec.docx_marks();
    }
    if !assets.code_blocks.is_empty() {
        docx_style["code_theme"] = json!(code_theme);
        docx_style["code_blocks"] = Value::Array(assets.code_blocks.clone());
    }
    let docx: Value = serde_json::from_str(&ctx.adapter(
        "docx-format",
        &[&docx_path, Path::new(lang)],
        Some(&docx_style.to_string()),
    )?)?;
    if options.embed_fonts {
        ctx.embed_fonts(&docx_path)?;
    }
    call(
        ctx.command(&ctx.python, 45)
            .arg(ctx.skill.join("scripts/math_render.py"))
            .arg("--check")
            .arg(&html_path),
        None,
    )?;
    let svg_exceptions = crate::deliver::svg_exceptions(&html);
    let delivery = deliver(
        ctx,
        &DeliverInputs {
            html: &html,
            html_path: &html_path,
            pdf_path: &pdf_path,
            pages: pdf["pages"].as_u64().unwrap_or(0),
            tables: assets.tables,
            visuals: assets.visuals,
            charts: assets.charts,
            math: assets.math,
            svg_exceptions: &svg_exceptions,
            svg_exception_reason: &svg_exception_reason,
            no_visuals_reason: &no_visuals_reason,
            toc_rows: &toc_rows,
            facts,
            content: source_dir.join("content.json"),
        },
    );
    let mut result = json!({"source":source,"title":title,"lang":lang,"output":output,"pdf":pdf,"docx":docx,"mermaid":assets.diagrams-assets.visuals,"visuals":assets.visuals,"charts":assets.charts,"math":assets.math,"source_images":assets.images,"tables":assets.tables,"svg_exceptions":svg_exceptions.len(),"deliver":delivery});
    if !svg_exception_reason.is_empty() {
        result["svg_exception_reason"] = json!(svg_exception_reason);
    }
    if !no_visuals_reason.is_empty() {
        result["no_visuals_reason"] = json!(no_visuals_reason);
    }
    if let Some(ref spec) = loaded_spec {
        result["form_spec"] = json!({
            "applied": true,
            "path": spec.source_path,
            "stem": stem
        });
    }
    fs::write(
        output.join("build.json"),
        serde_json::to_string_pretty(&result)?,
    )?;
    Ok(result)
}

struct DeliverInputs<'a> {
    html: &'a str,
    html_path: &'a Path,
    pdf_path: &'a Path,
    pages: u64,
    tables: usize,
    visuals: usize,
    charts: usize,
    math: usize,
    svg_exceptions: &'a [String],
    svg_exception_reason: &'a str,
    no_visuals_reason: &'a str,
    toc_rows: &'a [(String, String)],
    facts: std::io::Result<String>,
    content: PathBuf,
}

/// 장문 마감 검사. 수식 검사 실패는 이미 build를 멈추므로 여기서는 결과만 적는다.
fn deliver(ctx: &Context, inputs: &DeliverInputs<'_>) -> Value {
    use crate::deliver::{Delivery, Status, TocCandidate, toc_issues};
    let mut delivery = Delivery::default();
    delivery.scan_html(inputs.html);
    delivery.line(
        Status::Ok,
        "math",
        format!("수식 {}개를 SVG로 렌더하고 원문 TeX 잔여 없음", inputs.math),
    );
    let (inline, issues) = crate::chart::check_text(inputs.html);
    delivery.issues(
        "data charts",
        format!(
            "생성 차트 {}개가 스펙과 일치(시각자료 {}, 본문 내 {inline})",
            inputs.charts + inline,
            inputs.charts
        ),
        &issues,
    );
    delivery.table_svg_coverage(
        inputs.tables,
        inputs.svg_exceptions,
        inputs.svg_exception_reason,
    );
    delivery.visuals_coverage(
        inputs.tables,
        inputs.visuals,
        inputs.charts + inline,
        inputs.no_visuals_reason,
    );
    if inputs.pages > 0 {
        let pdf_label = inputs
            .pdf_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("report.pdf");
        delivery.line(
            Status::Ok,
            "render",
            format!("{pdf_label} ({}쪽)", inputs.pages),
        );
    } else {
        delivery.line(Status::Error, "render", "PDF 쪽 수를 읽지 못했습니다");
    }
    if inputs.toc_rows.is_empty() {
        delivery.line(Status::Skip, "toc page numbers", "목차 행 없음");
    } else {
        let titles: Vec<&str> = inputs.toc_rows.iter().map(|r| r.1.as_str()).collect();
        let read = serde_json::to_string(&titles)
            .map_err(|e| e.to_string())
            .and_then(|input| {
                ctx.adapter("toc-pages", &[inputs.pdf_path], Some(&input))
                    .map_err(|e| e.to_string())
            });
        match read.and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| e.to_string())) {
            Ok(found) => {
                let titles = found["titles"].as_array().cloned().unwrap_or_default();
                let rows: Vec<(String, String)> = inputs
                    .toc_rows
                    .iter()
                    .zip(titles)
                    .map(|((id, _), title)| {
                        (id.clone(), title.as_str().unwrap_or_default().to_owned())
                    })
                    .collect();
                let candidates: Vec<TocCandidate> =
                    serde_json::from_value(found["candidates"].clone()).unwrap_or_default();
                delivery.issues(
                    "toc page numbers",
                    format!("목차 {}행의 쪽 번호가 링크 목적지와 일치", rows.len()),
                    &toc_issues(&rows, candidates),
                );
            }
            Err(error) => delivery.line(
                Status::Warn,
                "toc page numbers",
                format!("검사 생략: {error}"),
            ),
        }
    }
    if inputs.content.is_file() {
        match ctx.adapter(
            "check-content",
            &[inputs.content.as_path(), inputs.html_path],
            None,
        ) {
            Ok(raw) => delivery.line(
                Status::Ok,
                "content coverage",
                raw.trim().chars().take(300).collect::<String>(),
            ),
            Err(error) => delivery.line(
                Status::Error,
                "content coverage",
                crate::deliver::failure_summary(&error.to_string()),
            ),
        }
    } else {
        delivery.line(
            Status::Skip,
            "content coverage",
            "입력 옆에 content.json 없음",
        );
    }
    delivery.facts(ctx, &inputs.facts, inputs.html_path, "report");
    delivery.finish()
}

#[cfg(test)]
mod tests {
    use super::{code_block_meta, svg_end};
    use serde_json::json;
    #[test]
    fn matrix_svg_is_not_truncated_at_nested_close() -> crate::Result<()> {
        let input = "prefix<svg><g><svg><path/></svg></g></svg>suffix";
        let end = svg_end(input, 6)?;
        assert_eq!(&input[end..], "suffix");
        assert!(svg_end("<svg><svg></svg>", 0).is_err());
        Ok(())
    }

    #[test]
    fn code_block_meta_extracts_language_and_theme_priority() {
        assert_eq!(
            code_block_meta(&[json!("python")], "light"),
            ("python".into(), "light".into())
        );
        assert_eq!(
            code_block_meta(&[json!("bash"), json!("dark")], "light"),
            ("bash".into(), "dark".into())
        );
        assert_eq!(
            code_block_meta(&[json!("language-rust"), json!("light")], "dark"),
            ("rust".into(), "light".into())
        );
        assert_eq!(
            code_block_meta(&[json!("dark")], "light"),
            ("text".into(), "dark".into())
        );
        assert_eq!(code_block_meta(&[], "dark"), ("text".into(), "dark".into()));
    }
}
