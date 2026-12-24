//! 글꼴 내장(`--embed-fonts`), DOCX 표식(`--docx-marks`), DOCX 가로 용지(`--docx-landscape`),
//! 패키지 확정(`adopt-package`)의 계약.
mod support;
use base64::Engine;
use roxmltree::{Document, Node};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Files = BTreeMap<String, Vec<u8>>;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const FONT_RELATIONSHIP: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font";
const OBFUSCATED_FONT: &str = "application/vnd.openxmlformats-officedocument.obfuscatedFont";

const AT: &str = "2026-10-01T05:30:45Z";
const FIRST_BODY_TEXT: &str = "Report v2.5 (A-1): 처리 1,234건 · 56%";
/// 세로, 가로, 세로 세 구역이 된다.
const MANUSCRIPT: &str = "---\ntitle: 점검 결과 Report 2026\nauthor: 운영팀\ndate: 2026-10-01\n---\n\n\
    Report v2.5 (A-1): 처리 1,234건 · 56%\n\n\
    **굵은 Total #78 [B/2]; 90.1%**\n\n\
    ::: {.kami-landscape}\n\n가로 구역 Landscape 34건\n\n:::\n\n\
    ## 마무리 Summary\n\n세로 구역으로 돌아온다.\n";
/// 원고의 글을 순서대로 옮긴 원자료. 없으면 `deliver.ready`가 거짓이다.
const FACT_TEXT: [&str; 7] = [
    "점검 결과 Report 2026",
    "운영팀 2026-10-01",
    FIRST_BODY_TEXT,
    "굵은 Total #78 [B/2]; 90.1%",
    "가로 구역 Landscape 34건",
    "마무리 Summary",
    "세로 구역으로 돌아온다.",
];
const SUBTITLE: &str = "분기 점검 <요약> & RTX 6000";
const META_EXTRA: [&str; 2] = ["문서분류 : 내부용 <R&D>", "문서번호 DOC-001"];
const FOOTER: [&str; 3] = ["내부용 <R&D>", "가상 자료", "운영팀 2026"];

struct Workspace(PathBuf);

impl Workspace {
    fn new(name: &str) -> Result<Self> {
        let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path =
            std::env::temp_dir().join(format!("kami 확정 {name} {}-{id}", std::process::id()));
        fs::create_dir(&path)?;
        fs::write(path.join("input.md"), MANUSCRIPT)?;
        let facts = json!({
            "origin": "시험용으로 지어낸 원자료",
            "tables": {}, "calculations": {}, "visuals": {}, "slides": [],
            "report": [{"text": FACT_TEXT, "tables": [], "visuals": []}],
        });
        fs::write(path.join("facts.json"), facts.to_string())?;
        let spec = json!({
            "schema_version": 1,
            "cover": {"subtitle": SUBTITLE, "meta_extra": META_EXTRA},
            "page": {
                "footer_left": FOOTER[0],
                "footer_center": FOOTER[1],
                "footer_right": FOOTER[2],
            },
            "output": {"stem": "sample"},
        });
        fs::write(path.join("form-spec.json"), spec.to_string())?;
        Ok(Self(path))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn try_kami(&self, args: &[&str]) -> Result<Output> {
        Ok(Command::new(support::binary())
            .arg("--root")
            .arg(support::root())
            .args(args)
            .current_dir(&self.0)
            .output()?)
    }

    fn kami(&self, args: &[&str]) -> Result<Value> {
        let output = self.try_kami(args)?;
        if !output.status.success() {
            return Err(format!("{args:?}: {}", String::from_utf8_lossy(&output.stderr)).into());
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    /// 원자료 대조까지 통과한 렌더를 만든다.
    fn render(&self, folder: &str) -> Result<()> {
        assert_ready(&self.kami(&[
            "report",
            "input.md",
            folder,
            "--form-spec",
            "form-spec.json",
        ])?);
        Ok(())
    }

    fn rejection(&self, args: &[&str]) -> Result<String> {
        let output = self.try_kami(args)?;
        assert!(!output.status.success(), "거절해야 한다: {args:?}");
        Ok(String::from_utf8(output.stderr)?)
    }

    /// `Generation_docs` 바로 아래의 이름. 숨긴 임시 폴더도 센다.
    fn packages(&self) -> Result<Vec<String>> {
        let root = self.path("Generation_docs");
        if !root.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(root)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.sort();
        Ok(names)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("시험 폴더가 남았습니다: {}: {error}", self.0.display());
        }
    }
}

/// 폴더 안의 모든 파일을 상대 경로와 내용으로 읽는다.
fn files(root: &Path) -> Result<Files> {
    fn collect(root: &Path, folder: &Path, found: &mut Files) -> Result<()> {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                collect(root, &path, found)?;
            } else {
                let name = path.strip_prefix(root)?.to_string_lossy().into_owned();
                found.insert(name, fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut found = Files::new();
    collect(root, root, &mut found)?;
    Ok(found)
}

fn copy_folder(source: &Path, target: &Path) -> Result<()> {
    for (name, data) in files(source)? {
        let path = target.join(name);
        fs::create_dir_all(path.parent().ok_or("상위 폴더 없음")?)?;
        fs::write(path, data)?;
    }
    Ok(())
}

/// 패키지 Python으로 Office 파일의 파트를 읽는다(Rust 쪽에 zip 의존성을 두지 않는다).
fn office_parts(file: &Path) -> Result<Files> {
    const SCRIPT: &str = "import base64,json,sys,zipfile\n\
        z=zipfile.ZipFile(sys.argv[1])\n\
        assert len(z.namelist())==len(set(z.namelist())), 'duplicate part'\n\
        print(json.dumps({n:base64.b64encode(z.read(n)).decode() for n in z.namelist()}))";
    let python = support::root().join(if cfg!(windows) {
        "runtime/.venv/Scripts/python.exe"
    } else {
        "runtime/.venv/bin/python"
    });
    let output = Command::new(python)
        .args(["-IB", "-c", SCRIPT])
        .arg(file)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    let encoded: BTreeMap<String, String> = serde_json::from_slice(&output.stdout)?;
    let mut parts = Files::new();
    for (name, data) in encoded {
        parts.insert(
            name,
            base64::engine::general_purpose::STANDARD.decode(data)?,
        );
    }
    Ok(parts)
}

fn part_text<'a>(parts: &'a Files, name: &str) -> Result<&'a str> {
    let data = parts
        .get(name)
        .ok_or_else(|| format!("파트 없음: {name}"))?;
    Ok(std::str::from_utf8(data)?)
}

fn changed_parts(before: &Files, after: &Files) -> Vec<String> {
    before
        .keys()
        .chain(after.keys().filter(|name| !before.contains_key(*name)))
        // 만든 시각이 들어 있어 실행마다 다르다.
        .filter(|name| *name != "docProps/core.xml")
        .filter(|name| before.get(*name) != after.get(*name))
        .cloned()
        .collect()
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name((W, name)))
}

fn text(node: Node) -> String {
    node.descendants()
        .filter(|n| n.has_tag_name((W, "t")))
        .filter_map(|n| n.text())
        .collect()
}

/// 관계 파일에서 ID가 가리키는 파트의 이름과 관계 유형을 찾는다. `folder`는 상대 경로의 기준이다.
fn relationship(rels: &str, folder: &str, id: &str) -> Result<(String, String)> {
    let rels = Document::parse(rels)?;
    let found = rels
        .descendants()
        .find(|n| n.attribute("Id") == Some(id))
        .ok_or_else(|| format!("관계 없음: {id}"))?;
    let target = found.attribute("Target").ok_or("Target 없음")?;
    let part = match target.strip_prefix('/') {
        Some(absolute) => absolute.to_owned(),
        None => format!("{folder}/{target}"),
    };
    Ok((part, found.attribute("Type").unwrap_or_default().to_owned()))
}

/// ECMA-376 Part 4의 글꼴 난독화를 푼다. 앞 32바이트를 뒤집은 GUID와 XOR한다.
fn reveal(font: &[u8], key: &str) -> Result<Vec<u8>> {
    let hex: String = key.chars().filter(char::is_ascii_hexdigit).collect();
    assert_eq!(hex.len(), 32, "fontKey가 GUID가 아니다: {key}");
    let mut mask = (0..32)
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    mask.reverse();
    let mut revealed = font.to_vec();
    for (index, byte) in revealed.iter_mut().take(32).enumerate() {
        *byte ^= mask[index % 16];
    }
    Ok(revealed)
}

fn shipped_font(face: &str) -> Result<Vec<u8>> {
    Ok(fs::read(
        support::root().join(format!("assets/fonts/Pretendard-{face}.ttf")),
    )?)
}

fn has_default_type(parts: &Files, extension: &str, content_type: &str) -> Result<bool> {
    let types = Document::parse(part_text(parts, "[Content_Types].xml")?)?;
    Ok(types.descendants().any(|n| {
        n.attribute("Extension") == Some(extension)
            && n.attribute("ContentType") == Some(content_type)
    }))
}

fn assert_docx_fonts_embedded(parts: &Files) -> Result<()> {
    let table = Document::parse(part_text(parts, "word/fontTable.xml")?)?;
    let entries: Vec<_> = table
        .descendants()
        .filter(|n| n.has_tag_name((W, "font")) && n.attribute((W, "name")) == Some("Pretendard"))
        .collect();
    assert_eq!(entries.len(), 1, "Pretendard 글꼴 항목은 하나다");
    let entry = entries[0];
    // Word는 이름만 적힌 항목의 내장 글꼴을 무시한다. 순서는 CT_Font 스키마를 따른다.
    let described: Vec<_> = entry
        .children()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    assert_eq!(
        described,
        [
            "panose1",
            "charset",
            "family",
            "pitch",
            "sig",
            "embedRegular",
            "embedBold"
        ]
    );
    let value = |name| child(entry, name).and_then(|n| n.attribute((W, "val")));
    assert_eq!(value("charset"), Some("81"));
    assert_eq!(value("panose1").map(str::len), Some(20));
    let signature = child(entry, "sig").ok_or("sig 없음")?;
    for name in ["usb0", "usb1", "usb2", "usb3", "csb0", "csb1"] {
        assert_eq!(
            signature.attribute((W, name)).map(str::len),
            Some(8),
            "{name}"
        );
    }

    let rels = part_text(parts, "word/_rels/fontTable.xml.rels")?;
    for face in ["Regular", "Bold"] {
        let embed = child(entry, &format!("embed{face}")).ok_or("내장 글꼴 참조 없음")?;
        let id = embed.attribute((R, "id")).ok_or("r:id 없음")?;
        let (part, kind) = relationship(rels, "word", id)?;
        assert_eq!(kind, FONT_RELATIONSHIP);
        assert!(part.ends_with(".odttf"), "{part}");
        let hidden = parts
            .get(&part)
            .ok_or_else(|| format!("파트 없음: {part}"))?;
        let shipped = shipped_font(face)?;
        assert!(*hidden != shipped, "{face}: 난독화하지 않았다");
        let key = embed.attribute((W, "fontKey")).ok_or("fontKey 없음")?;
        // 배포 글꼴 전체가 들어가야 한글과 함께 영문·숫자·문장부호도 그릴 수 있다.
        assert!(
            reveal(hidden, key)? == shipped,
            "{face}: 배포 글꼴과 다르다"
        );
    }

    assert!(has_default_type(parts, "odttf", OBFUSCATED_FONT)?);

    let settings = Document::parse(part_text(parts, "word/settings.xml")?)?;
    let names: Vec<_> = settings
        .root_element()
        .children()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    let position = |name| names.iter().position(|n| *n == name);
    let embed = position("embedTrueTypeFonts").ok_or("embedTrueTypeFonts 없음")?;
    assert!(position("zoom") < Some(embed), "{names:?}");
    assert!(
        position("embedSystemFonts").is_none_or(|next| embed < next),
        "{names:?}"
    );
    Ok(())
}

/// PowerPoint는 압축과 XOR이 없는 EOT 2.1로 감싼 글꼴을 읽는다.
fn assert_pptx_fonts_embedded(parts: &Files) -> Result<()> {
    let presentation = Document::parse(part_text(parts, "ppt/presentation.xml")?)?;
    let root = presentation.root_element();
    assert_eq!(root.attribute("embedTrueTypeFonts"), Some("1"));
    let names: Vec<_> = root
        .children()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    let list = names
        .iter()
        .position(|n| *n == "embeddedFontLst")
        .ok_or("embeddedFontLst 없음")?;
    assert_eq!(names[list - 1], "notesSz", "스키마 순서: {names:?}");

    let entries: Vec<_> = root
        .descendants()
        .filter(|n| n.has_tag_name((P, "embeddedFont")))
        .collect();
    assert_eq!(entries.len(), 1, "Pretendard 글꼴 항목은 하나다");
    let described: Vec<_> = entries[0].children().filter(Node::is_element).collect();
    let tags: Vec<_> = described.iter().map(|n| n.tag_name().name()).collect();
    assert_eq!(tags, ["font", "regular", "bold"]);
    assert_eq!(described[0].attribute("typeface"), Some("Pretendard"));

    let rels = part_text(parts, "ppt/_rels/presentation.xml.rels")?;
    for (face, reference) in ["Regular", "Bold"].into_iter().zip(&described[1..]) {
        let id = reference.attribute((R, "id")).ok_or("r:id 없음")?;
        let (part, kind) = relationship(rels, "ppt", id)?;
        assert_eq!(kind, FONT_RELATIONSHIP);
        assert!(part.ends_with(".fntdata"), "{part}");
        let eot = parts
            .get(&part)
            .ok_or_else(|| format!("파트 없음: {part}"))?;
        let shipped = shipped_font(face)?;
        let number = |at: usize| -> Result<u32> {
            Ok(u32::from_le_bytes(
                eot.get(at..at + 4).ok_or("EOT 머리 없음")?.try_into()?,
            ))
        };
        assert_eq!(usize::try_from(number(0)?)?, eot.len(), "EOTSize");
        assert_eq!(usize::try_from(number(4)?)?, shipped.len(), "FontDataSize");
        assert_eq!(number(8)?, 0x0002_0001, "Version");
        assert_eq!(number(12)?, 0, "Flags");
        assert_eq!(eot[34..36], [0x4C, 0x50], "MagicNumber");
        assert!(eot.ends_with(&shipped), "{face}: 배포 글꼴과 다르다");
    }
    assert!(has_default_type(
        parts,
        "fntdata",
        "application/x-fontdata"
    )?);

    for name in parts
        .keys()
        .filter(|name| name.starts_with("ppt/slides/slide"))
    {
        let slide = Document::parse(part_text(parts, name)?)?;
        for run in slide.descendants().filter(|n| n.has_tag_name((A, "r"))) {
            for range in ["latin", "ea", "cs"] {
                let typeface = run
                    .descendants()
                    .find(|n| n.has_tag_name((A, range)))
                    .and_then(|n| n.attribute("typeface"));
                assert_eq!(typeface, Some("Pretendard"), "{name}: {range}");
            }
        }
    }
    Ok(())
}

/// 영문·숫자·문장부호가 다른 글꼴로 빠지지 않으려면 모든 run이 네 문자 범위에 같은 글꼴을 적어야 한다.
fn assert_text_uses_pretendard(xml: &str) -> Result<()> {
    let document = Document::parse(xml)?;
    for run in document
        .descendants()
        .filter(|n| n.has_tag_name((W, "r")) && !text(*n).trim().is_empty())
    {
        let fonts = child(run, "rPr").and_then(|n| child(n, "rFonts"));
        for range in ["ascii", "hAnsi", "eastAsia", "cs"] {
            assert_eq!(
                fonts.and_then(|n| n.attribute((W, range))),
                Some("Pretendard"),
                "{range}: {}",
                text(run)
            );
        }
    }
    Ok(())
}

/// 구역마다 실제로 보이는 바닥글 파트의 이름. 참조가 없는 구역은 앞 구역의 것을 쓴다.
fn section_footers(parts: &Files) -> Result<Vec<Option<String>>> {
    let document = Document::parse(part_text(parts, "word/document.xml")?)?;
    let rels = part_text(parts, "word/_rels/document.xml.rels")?;
    let mut footers = Vec::new();
    let mut current = None;
    for section in document
        .descendants()
        .filter(|n| n.has_tag_name((W, "sectPr")))
    {
        // DOCX에는 표지 쪽이 따로 없어 첫 쪽에도 바닥글이 보여야 한다.
        assert!(child(section, "titlePg").is_none(), "첫 쪽 바닥글이 빠진다");
        let reference = section.children().find(|n| {
            n.has_tag_name((W, "footerReference")) && n.attribute((W, "type")) == Some("default")
        });
        if let Some(reference) = reference {
            let id = reference.attribute((R, "id")).ok_or("r:id 없음")?;
            current = Some(relationship(rels, "word", id)?.0);
        }
        footers.push(current.clone());
    }
    Ok(footers)
}

/// 구역마다 용지의 방향과 너비·높이(twip).
fn section_papers(parts: &Files) -> Result<Vec<(String, u32, u32)>> {
    let document = Document::parse(part_text(parts, "word/document.xml")?)?;
    let mut papers = Vec::new();
    for section in document
        .descendants()
        .filter(|n| n.has_tag_name((W, "sectPr")))
    {
        let page = child(section, "pgSz").ok_or("pgSz 없음")?;
        let value = |name| page.attribute((W, name));
        papers.push((
            value("orient").unwrap_or("portrait").to_owned(),
            value("w").ok_or("w:w 없음")?.parse()?,
            value("h").ok_or("w:h 없음")?.parse()?,
        ));
    }
    Ok(papers)
}

/// 표식을 넣은 DOCX도 원자료 대조를 통과해야 발행할 수 있다.
fn assert_ready(build: &Value) {
    assert_eq!(build["deliver"]["ready"], true, "{}", build["deliver"]);
}

fn assert_docx_marked(parts: &Files) -> Result<()> {
    let footers = section_footers(parts)?;
    assert_eq!(footers.len(), 3, "세로·가로·세로 구역");
    for footer in footers {
        let xml = part_text(parts, &footer.ok_or("바닥글 없는 구역이 있다")?)?;
        let shown = text(Document::parse(xml)?.root());
        let positions = FOOTER.map(|mark| shown.find(mark));
        assert!(positions.iter().all(Option::is_some), "{shown}");
        assert!(positions.is_sorted(), "왼쪽·가운데·오른쪽 순서: {shown}");
        assert_text_uses_pretendard(xml)?;
    }

    let xml = part_text(parts, "word/document.xml")?;
    let document = Document::parse(xml)?;
    let paragraphs: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name((W, "p")))
        .map(text)
        .collect();
    let place = |wanted: &str| paragraphs.iter().position(|p| p == wanted);
    let order = [
        "점검 결과 Report 2026",
        SUBTITLE,
        "운영팀 2026-10-01",
        META_EXTRA[0],
        META_EXTRA[1],
        FIRST_BODY_TEXT,
    ]
    .map(place);
    assert!(order.iter().all(Option::is_some), "{paragraphs:?}");
    assert!(
        order.is_sorted(),
        "제목, 부제, 추가 정보, 본문 순서: {paragraphs:?}"
    );
    assert_text_uses_pretendard(xml)
}

#[test]
fn help_lists_the_new_command_and_options() -> Result<()> {
    let output = Command::new(support::binary()).arg("--help").output()?;
    let help = String::from_utf8(output.stdout)?;
    for wanted in [
        "--embed-fonts",
        "--docx-marks",
        "--docx-landscape",
        "adopt-package DIR SUBJECT [--at RFC3339]",
    ] {
        assert!(help.contains(wanted), "{wanted}");
    }
    Ok(())
}

#[test]
fn options_without_effect_are_rejected() -> Result<()> {
    let work = Workspace::new("거절")?;
    for (args, option) in [
        (vec!["doctor", "--embed-fonts"], "--embed-fonts"),
        (vec!["doctor", "--docx-marks"], "--docx-marks"),
        (vec!["doctor", "--docx-landscape"], "--docx-landscape"),
        // compose의 용지 방향은 모델의 구역마다 정한다.
        (
            vec!["compose", "spec.json", "out", "--docx-landscape"],
            "--docx-landscape",
        ),
        // 넣을 값은 form-spec에만 있다.
        (
            vec!["report", "input.md", "out", "--docx-marks"],
            "--form-spec",
        ),
    ] {
        let message = work.rejection(&args)?;
        assert!(message.contains(option), "{args:?}: {message}");
    }
    assert!(!work.path("out").exists());
    Ok(())
}

#[test]
fn embed_fonts_changes_only_the_font_parts() -> Result<()> {
    let work = Workspace::new("내장")?;
    work.kami(&["report", "input.md", "plain"])?;
    work.kami(&["report", "input.md", "embedded", "--embed-fonts"])?;
    let plain = office_parts(&work.path("plain/report.docx"))?;
    let embedded = office_parts(&work.path("embedded/report.docx"))?;

    assert!(!plain.keys().any(|name| name.starts_with("word/fonts/")));
    assert!(!part_text(&plain, "word/settings.xml")?.contains("embedTrueTypeFonts"));
    assert_docx_fonts_embedded(&embedded)?;
    assert_text_uses_pretendard(part_text(&embedded, "word/document.xml")?)?;

    let changed: Vec<_> = changed_parts(&plain, &embedded)
        .into_iter()
        .filter(|name| !name.starts_with("word/fonts/"))
        .collect();
    assert_eq!(
        changed,
        [
            "[Content_Types].xml",
            "word/fontTable.xml",
            "word/settings.xml",
            "word/_rels/fontTable.xml.rels",
        ]
    );
    assert!(
        fs::read(work.path("plain/report.html"))? == fs::read(work.path("embedded/report.html"))?,
        "HTML은 옵션과 무관하다"
    );
    Ok(())
}

/// 입력은 references/compose.md의 계약을 따른다. 원자료 대조는 여기서 보지 않는다.
#[test]
fn compose_embeds_fonts_in_docx_and_pptx() -> Result<()> {
    let work = Workspace::new("조판")?;
    fs::write(
        work.path("page.html"),
        "<!doctype html><html lang=\"ko\"><head><meta charset=\"utf-8\"><title>조판 Report 2026</title>\
         <style>@page{size:1280px 720px;margin:0}body{margin:0;font-family:Pretendard}</style></head><body>\
         <main><section class=\"slide\"><p class=\"txt\">조판 Report 2026</p></section></main></body></html>",
    )?;
    let common = |kind: &str| {
        json!({
            "schema_version": 1, "kind": kind, "title": "조판 Report 2026",
            "source": "input.md", "html": "page.html",
        })
    };
    let mut document = common("document");
    document["document"] = json!({"sections": [{"blocks": [
        {"type": "title", "text": "조판 Report 2026"},
    ]}]});
    let mut slides = common("slides");
    slides["slides"] = json!({"pages": [{"elements": [
        {"type": "text", "x": 60, "y": 40, "w": 1160, "h": 60, "size_px": 40, "bold": true,
         "text": "조판 Report 2026"},
    ]}]});

    for (kind, spec, office) in [
        ("document", document, "report.docx"),
        ("slides", slides, "report.pptx"),
    ] {
        let spec_file = format!("{kind}.json");
        fs::write(work.path(&spec_file), spec.to_string())?;
        let (plain, embedded) = (format!("{kind}-plain"), format!("{kind}-embedded"));
        work.kami(&["compose", &spec_file, &plain])?;
        work.kami(&["compose", &spec_file, &embedded, "--embed-fonts"])?;
        let plain = office_parts(&work.path(&plain).join(office))?;
        assert!(!plain.keys().any(|name| name.contains("/fonts/")), "{kind}");
        let embedded = office_parts(&work.path(&embedded).join(office))?;
        if kind == "document" {
            assert_docx_fonts_embedded(&embedded)?;
        } else {
            assert_pptx_fonts_embedded(&embedded)?;
        }
    }
    Ok(())
}

#[test]
fn docx_marks_adds_footers_and_cover_lines_only_when_asked() -> Result<()> {
    let work = Workspace::new("표식")?;
    let spec = ["--form-spec", "form-spec.json"];
    work.kami(&["report", "input.md", "plain", spec[0], spec[1]])?;
    let build = work.kami(&[
        "report",
        "input.md",
        "marked",
        spec[0],
        spec[1],
        "--docx-marks",
    ])?;
    assert_ready(&build);
    let again = work.kami(&["check-facts", "report", "facts.json", "marked/sample.html"])?;
    assert_ready(&again);
    let plain = office_parts(&work.path("plain/sample.docx"))?;
    let marked = office_parts(&work.path("marked/sample.docx"))?;

    assert_eq!(section_footers(&plain)?, [None, None, None]);
    let plain_text = part_text(&plain, "word/document.xml")?;
    assert!(!plain_text.contains("DOC-001") && !plain_text.contains("RTX 6000"));
    assert_docx_marked(&marked)?;
    assert!(!marked.keys().any(|name| name.starts_with("word/fonts/")));
    assert!(
        fs::read(work.path("plain/sample.html"))? == fs::read(work.path("marked/sample.html"))?,
        "HTML은 옵션과 무관하다"
    );
    Ok(())
}

/// 전용 스타일이 원자료 대조를 피하는 길이 되면 안 된다.
#[test]
fn docx_marks_must_match_the_cover_of_the_html() -> Result<()> {
    let work = Workspace::new("표식 대조")?;
    work.kami(&[
        "report",
        "input.md",
        "marked",
        "--form-spec",
        "form-spec.json",
        "--docx-marks",
    ])?;
    let page = work.path("marked/sample.html");
    let html = fs::read_to_string(&page)?;
    for (shown, changed) in [
        (META_EXTRA[1], "문서번호 DOC-002"),
        ("RTX 6000", "RTX 5000"),
    ] {
        assert!(html.contains(shown));
        fs::write(&page, html.replace(shown, changed))?;
        let check = work.kami(&["check-facts", "report", "facts.json", "marked/sample.html"])?;
        assert_eq!(check["deliver"]["ready"], false);
        let message = check["deliver"].to_string();
        assert!(message.contains("DOCX cover line"), "{message}");
    }
    Ok(())
}

#[test]
fn docx_landscape_turns_every_section_only_when_asked() -> Result<()> {
    const PORTRAIT: (&str, u32, u32) = ("portrait", 11906, 16838);
    const LANDSCAPE: (&str, u32, u32) = ("landscape", 16838, 11906);
    let work = Workspace::new("가로")?;
    work.kami(&["report", "input.md", "plain"])?;
    work.kami(&["report", "input.md", "wide", "--docx-landscape"])?;
    let build = work.kami(&[
        "report",
        "input.md",
        "marked",
        "--docx-landscape",
        "--docx-marks",
        "--form-spec",
        "form-spec.json",
    ])?;
    assert_ready(&build);

    for (folder, stem, wanted) in [
        ("plain", "report", [PORTRAIT, LANDSCAPE, PORTRAIT]),
        ("wide", "report", [LANDSCAPE; 3]),
        ("marked", "sample", [LANDSCAPE; 3]),
    ] {
        let parts = office_parts(&work.path(&format!("{folder}/{stem}.docx")))?;
        let papers = section_papers(&parts)?;
        let papers: Vec<_> = papers
            .iter()
            .map(|(orient, width, height)| (orient.as_str(), *width, *height))
            .collect();
        assert_eq!(papers, wanted, "{folder}");
        if folder == "marked" {
            assert_docx_marked(&parts)?;
        }
    }
    let plain = office_parts(&work.path("plain/report.docx"))?;
    let wide = office_parts(&work.path("wide/report.docx"))?;
    assert_eq!(changed_parts(&plain, &wide), ["word/document.xml"]);
    assert!(
        fs::read(work.path("plain/report.html"))? == fs::read(work.path("wide/report.html"))?,
        "HTML은 옵션과 무관하다"
    );
    Ok(())
}

/// 가로 용지로 바꾸면 세로 용지에 맞춘 긴 그림이 본문을 넘는다. 비율을 지켜 줄인다.
#[test]
fn docx_landscape_fits_tall_pictures_to_the_page() -> Result<()> {
    const BODY_HEIGHT_EMU: u64 = 168 * 36_000;
    let work = Workspace::new("긴 그림")?;
    let sizes = |folder: &str| -> Result<Vec<(u64, u64)>> {
        let parts = office_parts(&work.path(&format!("{folder}/report.docx")))?;
        let xml = Document::parse(part_text(&parts, "word/document.xml")?)?;
        xml.descendants()
            .filter(|node| node.tag_name().name() == "extent")
            .map(|node| {
                let side = |name| -> Result<u64> {
                    Ok(node.attribute(name).ok_or("그림 크기 없음")?.parse()?)
                };
                Ok((side("cx")?, side("cy")?))
            })
            .collect()
    };
    fs::write(
        work.path("tall.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"600\" height=\"900\"><rect width=\"600\" height=\"900\"/></svg>",
    )?;
    let png = Command::new("rsvg-convert")
        .args(["-o", "tall.png", "tall.svg"])
        .current_dir(&work.0)
        .status()?;
    assert!(png.success());
    fs::write(
        work.path("tall.md"),
        "---\ntitle: 긴 그림\n---\n\n# 그림\n\n![긴 그림](tall.png)\n\n끝.\n",
    )?;
    work.kami(&["report", "tall.md", "plain"])?;
    work.kami(&["report", "tall.md", "wide", "--docx-landscape"])?;
    let parts = office_parts(&work.path("plain/report.docx"))?;
    let xml = Document::parse(part_text(&parts, "word/document.xml")?)?;
    let described = |name| -> Vec<_> {
        xml.descendants()
            .filter(|node| node.tag_name().name() == name)
            .map(|node| node.attribute("descr"))
            .collect()
    };
    assert_eq!(described("docPr"), [Some("긴 그림")]);
    assert_eq!(described("cNvPr"), [None], "그림 파일의 경로가 남았다");
    let (plain, wide) = (sizes("plain")?, sizes("wide")?);
    let ([(plain_w, plain_h)], [(wide_w, wide_h)]) = (&plain[..], &wide[..]) else {
        return Err(format!("그림 하나가 필요하다: {plain:?} {wide:?}").into());
    };
    assert!(*plain_h > BODY_HEIGHT_EMU, "시험 그림이 짧다: {plain_h}");
    assert!(*wide_h <= BODY_HEIGHT_EMU, "본문을 넘는다: {wide_h}");
    let drift = (plain_w * wide_h).abs_diff(plain_h * wide_w);
    assert!(drift < plain_w * plain_h / 1000, "비율이 바뀌었다");
    Ok(())
}

#[test]
fn report_package_accepts_the_options_together() -> Result<()> {
    let work = Workspace::new("함께")?;
    let build = work.kami(&[
        "report-package",
        "input.md",
        "함께",
        "--embed-fonts",
        "--at",
        AT,
        "--docx-marks",
        "--form-spec",
        "form-spec.json",
    ])?;
    assert_ready(&build);
    let docx = work.path("Generation_docs/kami-ko_26100114_함께/sample.docx");
    let parts = office_parts(&docx)?;
    assert_docx_fonts_embedded(&parts)?;
    assert_docx_marked(&parts)
}

#[test]
fn adopt_package_copies_a_finished_render_under_the_package_name() -> Result<()> {
    let work = Workspace::new("이름")?;
    work.render("round")?;
    // 렌더 뒤에 호출자가 더한 폴더도 함께 옮긴다.
    fs::create_dir(work.path("round/extra"))?;
    fs::write(work.path("round/extra/note.txt"), "검사 기록")?;
    let source = files(&work.path("round"))?;

    let result = work.kami(&["adopt-package", "round", "가/나: 결과", "--at", AT])?;
    let folder = "kami-ko_26100114_가_나_ 결과";
    assert_eq!(work.packages()?, [folder]);
    let package = work.path("Generation_docs").join(folder);
    assert_eq!(result["package_path"], json!(package));
    assert_eq!(result["record"]["folder_name"], folder);

    let mut adopted = files(&package)?;
    let record = adopted
        .remove("package-run.json")
        .ok_or("package-run.json 없음")?;
    assert_eq!(serde_json::from_slice::<Value>(&record)?, result["record"]);
    // 작업 폴더가 지워져도 기록이 맞도록 산출물 경로만 새 폴더를 가리킨다.
    let build: Value =
        serde_json::from_slice(&adopted.remove("build.json").ok_or("build.json 없음")?)?;
    let mut expected_files = source.clone();
    let mut expected: Value = serde_json::from_slice(
        &expected_files
            .remove("build.json")
            .ok_or("build.json 없음")?,
    )?;
    expected["output"] = json!(package);
    expected["docx"]["docx"] = json!(package.join("sample.docx"));
    assert_eq!(build, expected);
    assert!(adopted == expected_files, "나머지 파일은 그대로다");
    assert!(
        files(&work.path("round"))? == source,
        "작업 폴더는 바꾸지 않는다"
    );
    Ok(())
}

#[test]
fn adopt_package_accepts_composed_slides() -> Result<()> {
    let work = Workspace::new("슬라이드")?;
    let fixture = support::root().join("rust/kami-ko/tests/fixtures/compose/slides");
    copy_folder(&fixture, &work.path("deck"))?;
    fs::copy(
        support::root().join("examples/slides/radar.png"),
        work.path("deck/photo.png"),
    )?;
    assert_ready(&work.kami(&["compose", "deck/spec.json", "round", "--embed-fonts"])?);
    let source = files(&work.path("round"))?;

    work.kami(&["adopt-package", "round", "발표", "--at", AT])?;
    let package = work.path("Generation_docs/kami-ko_26100114_발표");
    let adopted = files(&package)?;
    assert!(adopted["report.pptx"] == source["report.pptx"]);
    let build: Value = serde_json::from_slice(&adopted["build.json"])?;
    let mut expected: Value = serde_json::from_slice(&source["build.json"])?;
    expected["output"] = json!(package);
    expected["pptx"]["pptx"] = json!(package.join("report.pptx"));
    assert_eq!(build, expected);

    fs::remove_file(work.path("round/report.pptx"))?;
    let message = work.rejection(&["adopt-package", "round", "발표 둘", "--at", AT])?;
    assert!(message.contains("report.pptx"), "{message}");
    Ok(())
}

#[test]
fn adopt_package_never_overwrites_an_existing_package() -> Result<()> {
    let work = Workspace::new("충돌")?;
    work.render("round")?;
    let args = ["adopt-package", "round", "결과", "--at", AT];
    let names = ["kami-ko_26100114_30_45_결과", "kami-ko_26100114_결과"];
    work.kami(&args)?;
    assert_eq!(work.packages()?, names[1..]);
    work.kami(&args)?;
    assert_eq!(work.packages()?, names);

    let before = files(&work.path("Generation_docs"))?;
    let message = work.rejection(&args)?;
    assert!(message.contains("이미 존재"), "{message}");
    assert_eq!(work.packages()?, names);
    assert!(files(&work.path("Generation_docs"))? == before);
    Ok(())
}

#[test]
fn adopt_package_rejects_unfinished_renders_and_leaves_nothing() -> Result<()> {
    let work = Workspace::new("미완")?;
    work.render("round")?;
    let mut failed: Value = serde_json::from_slice(&fs::read(work.path("round/build.json"))?)?;
    failed["deliver"]["ready"] = json!(false);
    let failed = failed.to_string();

    // 오류 문구에는 문제가 된 파일이나 값이 나와야 한다.
    for (index, (file, content, wanted)) in [
        ("build.json", None, "build.json"),
        ("build.json", Some("{"), "build.json"),
        ("build.json", Some(failed.as_str()), "deliver"),
        ("sample.html", None, "sample.html"),
        ("sample.pdf", None, "sample.pdf"),
        ("sample.docx", Some(""), "sample.docx"),
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("case{index}");
        copy_folder(&work.path("round"), &work.path(&name))?;
        let path = work.path(&name).join(file);
        match content {
            Some(content) => fs::write(path, content)?,
            None => fs::remove_file(path)?,
        }
        let message = work.rejection(&["adopt-package", &name, "결과", "--at", AT])?;
        assert!(message.contains(wanted), "{file}: {message}");
        assert_eq!(work.packages()?, [""; 0], "{file}");
    }

    let message = work.rejection(&["adopt-package", "없는 폴더", "결과", "--at", AT])?;
    assert!(message.contains("없는 폴더"), "{message}");
    assert_eq!(work.packages()?, [""; 0]);
    Ok(())
}

#[test]
fn adopt_package_rejects_a_source_that_contains_the_output_root() -> Result<()> {
    let work = Workspace::new("안쪽")?;
    work.render(".")?;
    let message = work.rejection(&["adopt-package", ".", "결과", "--at", AT])?;
    assert!(message.contains("Generation_docs"), "{message}");
    assert_eq!(work.packages()?, [""; 0]);
    Ok(())
}

#[cfg(unix)]
#[test]
fn adopt_package_leaves_nothing_when_the_copy_fails() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let work = Workspace::new("중단")?;
    work.render("round")?;

    let blocked = work.path("round/assets/blocked.txt");
    fs::write(&blocked, "읽을 수 없는 파일")?;
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000))?;
    let message = work.rejection(&["adopt-package", "round", "결과", "--at", AT])?;
    assert!(message.contains("blocked.txt"), "{message}");
    assert_eq!(work.packages()?, [""; 0]);

    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o600))?;
    symlink("missing-target", work.path("round/assets/dangling.png"))?;
    let message = work.rejection(&["adopt-package", "round", "결과", "--at", AT])?;
    assert!(message.contains("dangling.png"), "{message}");
    assert_eq!(work.packages()?, [""; 0]);
    Ok(())
}
