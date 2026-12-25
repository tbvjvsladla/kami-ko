//! 완성된 HTML과 Office 모델을 HTML·PDF와 DOCX 또는 PPTX로 만든다.
//!
//! 입력은 결과 폴더를 만들기 전에 모두 검증한다. 계약은 `references/compose.md`에 있다.
mod html;
mod model;

use crate::deliver::{Delivery, Status, failure_summary};
use crate::{Context, Result, call};
use html::Page;
use model::{Head, Model};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// 이 중 하나라도 있으면 앞선 결과로 보고 덮어쓰지 않는다.
const RESULT_FILES: &[&str] = &["report.html", "report.pdf", "report.docx", "report.pptx"];
const PDF_SOURCE: &str = "assets/report.pdf-source.html";
/// `compose_facts.py`가 대조를 통과한 뒤 남긴다.
const FACTS_RECORD: &str = "assets/report.facts.json";

/// HTML이나 모델이 가리킨 그림 파일 하나. 같은 파일은 한 번만 옮긴다.
struct Image {
    source: PathBuf,
    /// 결과 폴더 기준 경로.
    asset: String,
    mime: &'static str,
}

impl Image {
    /// 결과 폴더에 쓰는 파일. SVG는 화면용 SVG와 Office용 PNG를 더 만든다.
    fn files(&self) -> Vec<PathBuf> {
        let asset = PathBuf::from(&self.asset);
        let mut files = vec![asset.clone()];
        if self.mime == "image/svg+xml" {
            files.push(asset.with_extension("print.svg"));
            files.push(asset.with_extension("png"));
        }
        files
    }
}

#[derive(Default)]
struct Images(Vec<Image>);

impl Images {
    /// 그림을 등록하고 번호를 돌려준다.
    fn add(&mut self, at: &str, path: &Path) -> Result<usize> {
        let source = fs::canonicalize(path)
            .ok()
            .filter(|path| path.is_file())
            .ok_or_else(|| format!("{at}: 그림 파일이 없습니다: {}", path.display()))?;
        if let Some(index) = self.0.iter().position(|image| image.source == source) {
            return Ok(index);
        }
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let mime = match extension.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "svg" => "image/svg+xml",
            _ => {
                return Err(format!(
                    "{at}: 지원하는 그림은 png, jpg, jpeg, svg입니다: {}",
                    path.display()
                )
                .into());
            }
        };
        let index = self.0.len();
        self.0.push(Image {
            source,
            asset: format!("assets/image-{:03}.{extension}", index + 1),
            mime,
        });
        Ok(index)
    }

    /// 모든 그림을 실제로 열어 원본 크기를 읽는다.
    fn sizes(&self, ctx: &Context) -> Result<Vec<(f64, f64)>> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Measured {
            Size { width: f64, height: f64 },
            Broken { error: String },
        }
        let paths: Vec<&Path> = self.0.iter().map(|image| image.source.as_path()).collect();
        let raw = ctx.adapter("compose-images", &[], Some(&serde_json::to_string(&paths)?))?;
        let measured: Vec<Measured> = serde_json::from_str(&raw)?;
        measured
            .into_iter()
            .zip(&paths)
            .map(|(size, path)| match size {
                Measured::Size { width, height } => Ok((width, height)),
                Measured::Broken { error } => {
                    Err(format!("그림을 읽을 수 없습니다({}): {error}", path.display()).into())
                }
            })
            .collect()
    }

    /// 원본을 옮기고 HTML에 넣을 data URI를 만든다.
    fn stage(&self, ctx: &Context, output: &Path) -> Result<Vec<String>> {
        self.0
            .iter()
            .map(|image| {
                let asset = output.join(&image.asset);
                fs::copy(&image.source, &asset)?;
                let mut screen = asset.clone();
                if image.mime == "image/svg+xml" {
                    // 브라우저는 그림 속 SVG에 문서의 글꼴을 주지 않으므로 글자를 경로로 바꾼다.
                    screen = asset.with_extension("print.svg");
                    convert_svg(ctx, &["--format", "svg"], &asset, &screen)?;
                    convert_svg(ctx, &["-z", "3"], &asset, &asset.with_extension("png"))?;
                }
                Ok(format!(
                    "data:{};base64,{}",
                    image.mime,
                    ctx.base64(&screen)?
                ))
            })
            .collect()
    }
}

fn convert_svg(ctx: &Context, options: &[&str], source: &Path, target: &Path) -> Result<()> {
    call(
        ctx.command(crate::native("rsvg-convert"), 45)
            .args(options)
            .arg("-o")
            .arg(target)
            .arg(source),
        None,
    )?;
    Ok(())
}

/// 검증을 마친 입력.
struct Plan {
    spec: PathBuf,
    head: Head,
    model: Model,
    source: PathBuf,
    html_path: PathBuf,
    html: String,
    page: Page,
    images: Images,
    /// `page.images`의 순서대로 적은 그림 번호.
    html_images: Vec<usize>,
}

fn input_file(folder: &Path, key: &str, name: &str) -> Result<PathBuf> {
    let path = folder.join(name);
    fs::canonicalize(&path)
        .ok()
        .filter(|path| path.is_file())
        .ok_or_else(|| format!("{key}: 파일이 없습니다: {}", path.display()).into())
}

fn folder_of(path: &Path) -> Result<&Path> {
    path.parent()
        .ok_or_else(|| format!("상위 폴더가 없습니다: {}", path.display()).into())
}

impl Plan {
    fn load(ctx: &Context, spec: &Path) -> Result<Self> {
        let spec = fs::canonicalize(spec)
            .map_err(|e| format!("SPEC을 열 수 없습니다({}): {e}", spec.display()))?;
        let (head, mut model) = model::load(&spec)?;
        let folder = folder_of(&spec)?;
        let source = input_file(folder, "source", &head.source)?;
        let html_path = input_file(folder, "html", &head.html)?;
        let html = fs::read_to_string(&html_path)
            .map_err(|e| format!("HTML을 읽을 수 없습니다({}): {e}", html_path.display()))?;
        let page = Page::scan(&html)?;
        if let Some(pages) = model.pages().filter(|pages| *pages != page.slides) {
            return Err(format!(
                "HTML의 section.slide는 {}개인데 slides.pages는 {pages}개입니다",
                page.slides
            )
            .into());
        }
        // 슬라이드는 노트에 `<pre>`를 쓴다.
        if page.pre_in_main && matches!(model, Model::Document(_)) {
            return Err(
                "HTML의 <main> 안에 <pre>를 둘 수 없습니다. 원자료와 대조하지 못합니다. <p>에 적고 줄은 <br>로 나누세요"
                    .into(),
            );
        }
        call(
            ctx.command(&ctx.python, 45)
                .arg(ctx.skill.join("scripts/math_render.py"))
                .arg("--check")
                .arg(&html_path),
            None,
        )
        .map_err(|e| format!("HTML에 TeX 수식을 둘 수 없습니다. 그림으로 넣으세요: {e}"))?;

        let mut images = Images::default();
        let html_folder = folder_of(&html_path)?;
        let html_images = page
            .images
            .iter()
            .map(|image| images.add("HTML <img>", &html_folder.join(&image.path)))
            .collect::<Result<Vec<_>>>()?;
        let slots = model
            .pictures()
            .into_iter()
            .map(|slot| Ok((images.add(&slot.at, &folder.join(&*slot.src))?, slot)))
            .collect::<Result<Vec<_>>>()?;
        let sizes = images.sizes(ctx)?;
        for (index, slot) in slots {
            let (width, height) = sizes[index];
            slot.check_size(width, height)?;
            slot.src.clone_from(&images.0[index].asset);
        }
        Ok(Self {
            spec,
            head,
            model,
            source,
            html_path,
            html,
            page,
            images,
            html_images,
        })
    }

    /// 앞선 결과나 입력 파일을 덮어쓰게 될 OUTPUT을 거절한다.
    fn check_output(&self, output: &Path) -> Result<()> {
        let (record, office) = self.model.file_names();
        let images = &self.images.0;
        let targets = ["source.md", "report.html", "report.pdf", "build.json"]
            .into_iter()
            .chain([record, office, PDF_SOURCE, FACTS_RECORD])
            .map(PathBuf::from)
            .chain(images.iter().flat_map(Image::files))
            .map(|name| output.join(name));
        let folder = folder_of(&self.source)?;
        let mut inputs = vec![
            self.spec.clone(),
            self.source.clone(),
            self.html_path.clone(),
            folder.join("facts.json"),
            folder.join("content.json"),
        ];
        inputs.extend(images.iter().map(|image| image.source.clone()));
        inputs.retain(|input| input.exists());
        for target in targets.filter(|target| target.exists()) {
            for input in &inputs {
                if is_same_file(&target, input)? {
                    return Err(format!(
                        "입력 파일({})을 덮어쓰게 됩니다: {}. 다른 출력 폴더를 사용하세요.",
                        input.display(),
                        target.display()
                    )
                    .into());
                }
            }
        }
        if RESULT_FILES.iter().any(|name| output.join(name).exists()) {
            return Err("최종 산출물이 이미 있습니다. 새 출력 폴더를 사용하세요.".into());
        }
        Ok(())
    }
}

/// 링크를 따라가 같은 파일인지 본다. 하드 링크는 Unix에서만 알 수 있다.
fn is_same_file(a: &Path, b: &Path) -> Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let (a, b) = (fs::metadata(a)?, fs::metadata(b)?);
        Ok((a.dev(), a.ino()) == (b.dev(), b.ino()))
    }
    #[cfg(not(unix))]
    Ok(fs::canonicalize(a)? == fs::canonicalize(b)?)
}

/// 결과 HTML이 파일 하나로 열리도록 Pretendard 두 굵기를 넣는 스타일.
fn font_style(ctx: &Context) -> Result<String> {
    let mut style = String::from("<style>");
    for (name, weight) in [("Regular", 400), ("Bold", 700)] {
        let font = ctx
            .skill
            .join(format!("assets/fonts/Pretendard-{name}.ttf"));
        style.push_str(&format!(
            "@font-face{{font-family:Pretendard;font-weight:{weight};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}",
            ctx.base64(&font)?
        ));
    }
    style.push_str("</style>");
    Ok(style)
}

/// `compose SPEC.json OUTPUT`: 입력을 모두 검증한 뒤 산출물과 `build.json`을 만든다.
pub fn build(ctx: &Context, spec: &Path, output: &Path, embed_fonts: bool) -> Result<Value> {
    let plan = Plan::load(ctx, spec)?;
    plan.check_output(output)?;
    fs::create_dir_all(output.join("assets"))?;
    let output = fs::canonicalize(output)?;
    fs::copy(&plan.source, output.join("source.md"))?;

    let uris = plan.images.stage(ctx, &output)?;
    let html_uris: Vec<String> = plan
        .html_images
        .iter()
        .map(|index| uris[*index].clone())
        .collect();
    let html = plan
        .page
        .assemble(&plan.html, &font_style(ctx)?, &html_uris);
    let html_path = output.join("report.html");
    fs::write(&html_path, &html)?;
    let pdf_source = output.join(PDF_SOURCE);
    fs::write(&pdf_source, crate::hangul::join_hangul_words(&html))?;
    let pdf: Value = serde_json::from_str(&ctx.adapter(
        "render-pdf",
        &[&pdf_source, &output.join("report.pdf")],
        None,
    )?)?;
    let pages = pdf["pages"].as_u64().ok_or("PDF 쪽수를 읽지 못했습니다")?;
    if let Some(slides) = plan.model.pages().filter(|slides| *slides as u64 != pages) {
        return Err(format!("슬라이드는 {slides}장인데 PDF는 {pages}쪽입니다").into());
    }

    let (record_name, office_name) = plan.model.file_names();
    let record = output.join(record_name);
    fs::write(
        &record,
        serde_json::to_string_pretty(&plan.model.record(&plan.head)?)?,
    )?;
    let office_path = output.join(office_name);
    let office: Value =
        serde_json::from_str(&ctx.adapter("compose-office", &[&record, &office_path], None)?)?;
    if embed_fonts {
        ctx.embed_fonts(&office_path)?;
    }

    let counts = plan.model.counts();
    let head = &plan.head;
    let mut result = json!({
        "form_spec": {"applied": true, "path": plan.spec, "stem": "report"},
        "kind": plan.model.kind(),
        "source": plan.source,
        "title": head.title,
        "lang": head.lang,
        "output": output,
        "pdf": pdf,
        "tables": counts.tables,
        "visuals": counts.visuals,
        "source_images": counts.source_images,
        "deliver": deliver(ctx, &plan, &html, &html_path, pages)?,
    });
    result[office_name.trim_start_matches("report.")] = office;
    if !head.no_visuals_reason.trim().is_empty() {
        result["no_visuals_reason"] = json!(head.no_visuals_reason.trim());
    }
    fs::write(
        output.join("build.json"),
        serde_json::to_string_pretty(&result)?,
    )?;
    Ok(result)
}

fn deliver(ctx: &Context, plan: &Plan, html: &str, html_path: &Path, pages: u64) -> Result<Value> {
    let counts = plan.model.counts();
    let folder = folder_of(&plan.source)?;
    let mut delivery = Delivery::default();
    delivery.scan_html(html);
    delivery.line(Status::Ok, "render", format!("report.pdf ({pages}쪽)"));
    delivery.line(
        Status::Ok,
        "table_svg_coverage",
        format!("편집 가능한 표 {}개", counts.tables),
    );
    delivery.visuals_coverage(
        counts.tables,
        counts.visuals,
        0,
        &plan.head.no_visuals_reason,
    );
    let content = folder.join("content.json");
    if content.is_file() {
        match ctx.adapter("check-content", &[&content, html_path], None) {
            Ok(raw) => delivery.line(Status::Ok, "content coverage", raw.trim()),
            Err(error) => delivery.line(
                Status::Error,
                "content coverage",
                failure_summary(&error.to_string()),
            ),
        }
    } else {
        delivery.line(
            Status::Skip,
            "content coverage",
            "원고 옆에 content.json 없음",
        );
    }
    delivery.facts(
        ctx,
        &fs::read_to_string(folder.join("facts.json")),
        html_path,
        &format!("compose-{}", plan.model.kind()),
    );
    Ok(delivery.finish())
}
