//! 고정 54종 견본 전체를 장문(HTML·PDF·DOCX)과 슬라이드(HTML·PDF·PPTX)로 렌더하고 검사한다.
//!
//! 실제 패키지 runtime으로 수 분이 걸리므로 `#[ignore]`로 두고 배포 전에
//! `cargo test --test gallery -- --ignored`로 실행한다. 산출물은
//! `target/gallery-e2e/<run>/report/`와 `target/gallery-e2e/<run>/slides/`에만 쓴다.
//! 기계 검사는 접촉시트의 육안 검수를 대체하지 않는다.
mod support;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// 장문에서 가로 그림을 감싸는 세로 쪽: 표지·목차·도입 절·복귀 절.
const PORTRAIT_PAGES: usize = 4;
const DECK_NAME: &str = "gallery";
const DECK_LABEL: &str = "공개 합성 배포 검증";
/// 슬라이드에서 그림 속 글자가 인쇄되어야 하는 최소 크기(px). `references/design.md`의
/// 슬라이드 캡션 18px과 `references/visuals.md`의 "슬라이드에서 약 18px 이상"을 따른다.
const SLIDE_MIN_TEXT_PX: f64 = 18.0;

/// 견본 SVG에서 가장 작은 글자 크기(좌표 단위)와 viewBox 너비를 읽는다.
fn smallest_text(svg: &str) -> Result<(f64, f64)> {
    let doc = roxmltree::Document::parse(svg)?;
    let root = doc.root_element();
    let width: f64 = root
        .attribute("viewBox")
        .and_then(|v| v.split_whitespace().nth(2))
        .ok_or("viewBox 너비 없음")?
        .parse()?;
    let mut smallest = f64::INFINITY;
    for text in doc.descendants().filter(|n| n.has_tag_name("text")) {
        let size = text
            .ancestors()
            .find_map(|n| n.attribute("font-size"))
            .ok_or("글자 크기 없음")?
            .parse::<f64>()?;
        smallest = smallest.min(size);
    }
    Ok((smallest, width))
}

/// 슬라이드 HTML의 `<img data-visual-type>` 배치 너비(px)를 종류별로 읽는다.
fn slide_widths(html: &str) -> Result<Vec<(String, f64)>> {
    let mut widths = Vec::new();
    for tag in html.split("<img ").skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let Some(kind) = tag
            .split("data-visual-type=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
        else {
            continue;
        };
        let width: f64 = tag
            .split("width:")
            .nth(1)
            .and_then(|rest| rest.split("px").next())
            .ok_or("그림 너비 없음")?
            .parse()?;
        widths.push((kind.to_owned(), width));
    }
    Ok(widths)
}

/// 견본 폴더의 본 견본(경계 변형·기하 계약 제외)을 종류 이름순으로 돌려준다.
fn gallery_kinds(fixtures: &Path) -> Result<Vec<String>> {
    let mut kinds = Vec::new();
    for entry in fs::read_dir(fixtures)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".json") else {
            continue;
        };
        if stem.ends_with(".checks") || stem.ends_with("-boundary") {
            continue;
        }
        kinds.push(stem.to_owned());
    }
    kinds.sort();
    Ok(kinds)
}

fn contract(fixtures: &Path, kind: &str) -> Result<Value> {
    Ok(serde_json::from_str(&fs::read_to_string(
        fixtures.join(format!("{kind}.json")),
    )?)?)
}

fn kami(root: &Path, args: &[&Path]) -> Result<Value> {
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(root)
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "kami-ko {:?} 실패\n{}\n{}",
            args,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn report_manuscript(fixtures: &Path, kinds: &[String]) -> String {
    let mut text = format!(
        "---\ntitle: \"Kami-ko {count}종 시각화 배포 검증\"\nlang: ko\n---\n\n\
         # 시각자료 계약과 가로 페이지\n\n\
         이 문서의 그림은 실제 업무 자료가 아니라 공개 합성 견본이다. \
         고정 {count}종 계약을 장문에 한 번씩 넣어 가로 페이지 배치, DOCX 구역 전환, \
         브라우저 표시를 함께 확인한다.\n\n\
         | 조건 | 건수 |\n|---|---:|\n\
         | 시각화 종류 | {count} |\n| A4 가로 그림 | {count} |\n| 세로 절 | 2 |\n\n",
        count = kinds.len()
    );
    for kind in kinds {
        let path = fixtures.join(format!("{kind}.json"));
        text.push_str(&format!("```kami-visual\n{}\n```\n\n", path.display()));
    }
    text.push_str(
        "# 세로 본문 복귀\n\n\
         가로 그림 묶음이 끝나면 본문은 다시 A4 세로로 돌아온다. \
         이 절은 PDF와 DOCX에서 세로→가로→세로 구역 전환이 유지되는지 확인하는 자리다.\n",
    );
    text
}

fn slide_manuscript(fixtures: &Path, kinds: &[String]) -> Result<String> {
    let mut text = format!("# {DECK_LABEL}\n");
    for (index, kind) in kinds.iter().enumerate() {
        let caption = contract(fixtures, kind)?["caption"]
            .as_str()
            .ok_or("계약 caption 없음")?
            .to_owned();
        text.push_str(&format!(
            "\n## Slide {number}. {kind} 시각화\n\n### 본문\n\n{caption}\n\n\
             ### Speaker Note\n\n{kind} 견본은 공개 합성 자료다. 화면에는 그림과 캡션만 두고, \
             라벨과 수치는 계약의 SVG에서 그대로 읽는다.\n",
            number = index + 1
        ));
    }
    Ok(text)
}

fn deck(fixtures: &Path, kinds: &[String]) -> Value {
    let slides: Vec<Value> = kinds
        .iter()
        .map(|kind| {
            json!({
                "layout": "visual",
                "visual": fixtures.join(format!("{kind}.json")),
            })
        })
        .collect();
    json!({
        "name": DECK_NAME,
        "deck_label": DECK_LABEL,
        "source": "source.md",
        "lang": "ko",
        "slides": slides,
    })
}

/// python-docx로 DOCX 구역의 용지 방향과 크기를 읽는다(Rust 쪽에 zip 의존성을 두지 않는다).
fn docx_sections(root: &Path, docx: &Path) -> Result<Value> {
    const SCRIPT: &str = "import json,sys\nfrom docx import Document\nfrom docx.oxml.ns import qn\n\
        print(json.dumps([{'orientation':s._sectPr.find(qn('w:pgSz')).get(qn('w:orient')),\
        'width':s._sectPr.find(qn('w:pgSz')).get(qn('w:w')),\
        'height':s._sectPr.find(qn('w:pgSz')).get(qn('w:h'))} for s in Document(sys.argv[1]).sections]))";
    let python = root.join(if cfg!(windows) {
        "runtime/.venv/Scripts/python.exe"
    } else {
        "runtime/.venv/bin/python"
    });
    let output = Command::new(python)
        .arg("-B")
        .arg("-c")
        .arg(SCRIPT)
        .arg(docx)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// `inspect`와 `browser-check`를 돌리고 두 보고서의 공통 수치를 단정한 뒤 돌려준다.
fn verify(root: &Path, dir: &Path) -> Result<(Value, Value)> {
    kami(root, &[Path::new("inspect"), dir])?;
    kami(root, &[Path::new("browser-check"), dir])?;
    let review = dir.join("verification");
    let inspection: Value =
        serde_json::from_str(&fs::read_to_string(review.join("inspection.json"))?)?;
    let browser: Value = serde_json::from_str(&fs::read_to_string(review.join("browser.json"))?)?;
    let pages = inspection["pdf"][0]["pages"]
        .as_array()
        .ok_or("PDF 쪽 정보 없음")?;
    let outside: usize = pages
        .iter()
        .map(|p| p["outside"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(outside, 0, "{}: PDF 경계 밖 텍스트", dir.display());
    let files = browser["files"].as_array().ok_or("browser files 없음")?;
    assert!(!files.is_empty(), "{}: 검사한 HTML 없음", dir.display());
    for file in files {
        assert_eq!(file["external"], json!([]), "외부 요청: {}", file["file"]);
        assert_eq!(file["errors"], json!([]), "페이지 오류: {}", file["file"]);
        for view in file["views"].as_array().ok_or("views 없음")? {
            assert_eq!(
                view["overflow"],
                json!([]),
                "넘침: {} {}",
                file["file"],
                view["width"]
            );
            assert_eq!(view["missing"], json!([]), "누락 이미지: {}", file["file"]);
        }
    }
    Ok((inspection, browser))
}

fn landscape_pages(inspection: &Value) -> Result<usize> {
    let pages = inspection["pdf"][0]["pages"]
        .as_array()
        .ok_or("PDF 쪽 정보 없음")?;
    Ok(pages
        .iter()
        .filter(|p| {
            let size = &p["size"];
            let width = size[2].as_f64().unwrap_or(0.0) - size[0].as_f64().unwrap_or(0.0);
            let height = size[3].as_f64().unwrap_or(0.0) - size[1].as_f64().unwrap_or(0.0);
            width > height
        })
        .count())
}

fn render_checks(
    sample: &str,
    inspection: &Value,
    browser: &Value,
    sections: Value,
) -> Result<Value> {
    let files = browser["files"].as_array().ok_or("browser files 없음")?;
    let count = |key: &str| -> usize {
        files
            .iter()
            .map(|f| f[key].as_array().map_or(0, Vec::len))
            .sum()
    };
    let missing: usize = files
        .iter()
        .flat_map(|f| f["views"].as_array().into_iter().flatten())
        .map(|v| v["missing"].as_array().map_or(0, Vec::len))
        .sum();
    Ok(json!({
        "sample": sample,
        "pdf_pages": inspection["pdf"][0]["pages"].as_array().map_or(0, Vec::len),
        "landscape_pages": landscape_pages(inspection)?,
        "docx_sections": sections,
        "outside_text": 0,
        "external_requests": count("external"),
        "page_errors": count("errors"),
        "missing_images": missing,
        "browser_viewports": [1400, 800],
        "chromium_sandbox": browser["chromium_sandbox"],
    }))
}

fn render_report(root: &Path, fixtures: &Path, kinds: &[String], dir: &Path) -> Result<()> {
    let input = dir.join("input");
    fs::create_dir_all(&input)?;
    let manuscript = input.join("gallery.md");
    fs::write(&manuscript, report_manuscript(fixtures, kinds))?;
    kami(root, &[Path::new("report"), &manuscript, dir])?;
    let (inspection, browser) = verify(root, dir)?;

    let html = fs::read_to_string(dir.join("report.html"))?;
    let types: BTreeSet<&str> = html
        .split("data-visual-type=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let expected: BTreeSet<&str> = kinds.iter().map(String::as_str).collect();
    assert_eq!(types, expected, "장문 HTML의 시각화 종류");
    let pages = inspection["pdf"][0]["pages"].as_array().map_or(0, Vec::len);
    assert_eq!(pages, kinds.len() + PORTRAIT_PAGES, "장문 PDF 쪽 수");
    assert_eq!(landscape_pages(&inspection)?, kinds.len(), "가로 쪽 수");
    let images = inspection["docx"][0]["images"].as_u64().unwrap_or(0);
    assert!(images as usize >= kinds.len(), "DOCX 그림 {images}개");
    let sections = docx_sections(root, &dir.join("report.docx"))?;
    let orientations: Vec<&str> = sections
        .as_array()
        .ok_or("DOCX 구역 없음")?
        .iter()
        .map(|s| s["orientation"].as_str().unwrap_or("portrait"))
        .collect();
    assert_eq!(
        orientations,
        ["portrait", "landscape", "portrait"],
        "DOCX 구역"
    );
    let checks = render_checks("gallery-report", &inspection, &browser, sections)?;
    fs::write(
        dir.join("verification/render-checks.json"),
        serde_json::to_string_pretty(&checks)?,
    )?;
    Ok(())
}

fn render_slides(root: &Path, fixtures: &Path, kinds: &[String], dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let source = dir.join("source.md");
    fs::write(&source, slide_manuscript(fixtures, kinds)?)?;
    kami(
        root,
        &[
            Path::new("extract-slides"),
            &source,
            &dir.join("source-slides.json"),
        ],
    )?;
    fs::write(
        dir.join("deck.json"),
        serde_json::to_string_pretty(&deck(fixtures, kinds))?,
    )?;
    kami(root, &[Path::new("slides"), dir])?;
    let (inspection, browser) = verify(root, dir)?;

    let html = fs::read_to_string(dir.join(format!("{DECK_NAME}.html")))?;
    let types: BTreeSet<&str> = html
        .split("data-visual-type=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let expected: BTreeSet<&str> = kinds.iter().map(String::as_str).collect();
    assert_eq!(types, expected, "슬라이드 HTML의 시각화 종류");
    let mut small = Vec::new();
    for (kind, width) in slide_widths(&html)? {
        let (size, view_width) =
            smallest_text(&fs::read_to_string(fixtures.join(format!("{kind}.svg")))?)?;
        let printed = size * width / view_width;
        if printed < SLIDE_MIN_TEXT_PX {
            small.push(format!("{kind} {printed:.1}px"));
        }
    }
    assert!(small.is_empty(), "슬라이드에서 작은 그림 글자: {small:?}");
    let slides = inspection["pptx"][0]["slides"]
        .as_array()
        .ok_or("PPTX 슬라이드 없음")?;
    assert_eq!(slides.len(), kinds.len(), "PPTX 장 수");
    for slide in slides {
        let notes = slide["notes"].as_str().unwrap_or_default();
        assert!(
            !notes.trim().is_empty(),
            "발표자 노트 없음: {}",
            slide["slide"]
        );
    }
    let pages = inspection["pdf"][0]["pages"].as_array().map_or(0, Vec::len);
    assert_eq!(pages, kinds.len(), "슬라이드 PDF 쪽 수");
    let checks = render_checks("gallery-slides", &inspection, &browser, json!([]))?;
    fs::write(
        dir.join("verification/render-checks.json"),
        serde_json::to_string_pretty(&checks)?,
    )?;
    Ok(())
}

#[test]
#[ignore = "실제 runtime으로 54종 두 모드를 렌더한다. 배포 전 --ignored로 실행"]
fn gallery_renders_every_visual_in_both_modes() -> Result<()> {
    let root = support::root();
    let fixtures = root.join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let kinds = gallery_kinds(&fixtures)?;
    let catalog: Value = serde_json::from_str(&fs::read_to_string(
        root.join("references/visuals/catalog.json"),
    )?)?;
    assert_eq!(kinds.len(), 54);
    assert_eq!(catalog.as_array().map(Vec::len), Some(54));
    let catalog: BTreeSet<&str> = catalog
        .as_array()
        .ok_or("catalog 배열 필요")?
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .collect();
    let found: BTreeSet<&str> = kinds.iter().map(String::as_str).collect();
    assert_eq!(found, catalog, "견본과 catalog의 종류가 같아야 한다");
    for kind in &kinds {
        let contract = contract(&fixtures, kind)?;
        assert_eq!(contract["kind"], json!(kind), "계약 kind와 파일 이름");
        assert_eq!(
            contract["landscape"],
            json!(true),
            "갤러리 견본은 가로: {kind}"
        );
    }

    let runs = root.join("target/gallery-e2e");
    fs::create_dir_all(&runs)?;
    let run = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let out: PathBuf = runs.join(run.to_string());
    fs::create_dir(&out)?;
    eprintln!("gallery output: {}", out.display());
    render_report(&root, &fixtures, &kinds, &out.join("report"))?;
    render_slides(&root, &fixtures, &kinds, &out.join("slides"))?;
    Ok(())
}
