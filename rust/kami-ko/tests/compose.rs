//! `compose`가 완성된 HTML과 Office 모델을 계약대로 만들고 잘못된 입력을 거절하는지 검사한다.
mod support;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// 시험마다 새로 만드는 입력 폴더. 성공과 실패 모두에서 지운다.
struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(kind: &str) -> Result<Self> {
        let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let dir =
            std::env::temp_dir().join(format!("kami-ko 조판 {kind} {}-{id}", std::process::id()));
        fs::create_dir(&dir)?;
        let case = Self { dir };
        let root = support::root();
        let fixture = root.join("rust/kami-ko/tests/fixtures/compose").join(kind);
        for name in ["source.md", "page.html", "spec.json", "facts.json"] {
            fs::copy(fixture.join(name), case.path(name))?;
        }
        fs::copy(
            root.join("examples/slides/radar.png"),
            case.path("photo.png"),
        )?;
        if kind == "document" {
            fs::copy(root.join("examples/slides/math.png"), case.path("logo.png"))?;
            fs::copy(
                root.join("examples/facts/heatmap.svg"),
                case.path("heatmap.svg"),
            )?;
            let svg = fs::read_to_string(case.path("heatmap.svg"))?;
            case.edit_json("facts.json", |facts| {
                facts["visuals"]["heat"]["svg"] = json!(svg)
            })?;
        }
        Ok(case)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn output(&self) -> PathBuf {
        self.path("output")
    }

    fn json(&self, name: &str) -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(self.path(name))?)?)
    }

    fn edit_json(&self, name: &str, edit: impl FnOnce(&mut Value)) -> Result<()> {
        let mut value = self.json(name)?;
        edit(&mut value);
        fs::write(self.path(name), serde_json::to_vec_pretty(&value)?)?;
        Ok(())
    }

    fn edit_html(&self, from: &str, to: &str) -> Result<()> {
        let html = fs::read_to_string(self.path("page.html"))?;
        assert!(html.contains(from), "견본 HTML에 바꿀 글이 없다: {from}");
        fs::write(self.path("page.html"), html.replacen(from, to, 1))?;
        Ok(())
    }

    fn run(&self) -> Result<Output> {
        self.run_into(&self.output())
    }

    fn run_into(&self, output: &Path) -> Result<Output> {
        Ok(Command::new(support::binary())
            .arg("--root")
            .arg(support::root())
            .arg("compose")
            .arg(self.path("spec.json"))
            .arg(output)
            .output()?)
    }

    fn build(&self) -> Result<Value> {
        let output = self.run()?;
        assert!(output.status.success(), "{}", stderr(&output));
        let printed: Value = serde_json::from_slice(&output.stdout)?;
        let recorded = self.json("output/build.json")?;
        assert_eq!(printed, recorded, "출력과 build.json이 같아야 한다");
        Ok(recorded)
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        // 임시 폴더 정리의 실패가 시험 결과를 가리지 않게 알리기만 한다.
        if let Err(error) = fs::remove_dir_all(&self.dir) {
            eprintln!("{}: {error}", self.dir.display());
        }
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// 패키지 Python으로 Office 파일을 다시 열어 JSON으로 읽는다.
fn read_office(script: &str, file: &Path) -> Result<Value> {
    let python = support::root().join(if cfg!(windows) {
        "runtime/.venv/Scripts/python.exe"
    } else {
        "runtime/.venv/bin/python"
    });
    let output = Command::new(python)
        .args(["-IB", "-c", script])
        .arg(file)
        .env("PYTHONUTF8", "1")
        .output()?;
    assert!(output.status.success(), "{}", stderr(&output));
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn check<'a>(build: &'a Value, name: &str) -> Result<&'a Value> {
    build["deliver"]["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|check| check["check"] == name))
        .ok_or_else(|| format!("deliver에 {name} 검사가 없다").into())
}

fn assert_ready(build: &Value) {
    assert_eq!(build["deliver"]["ready"], true, "{:#}", build["deliver"]);
}

fn assert_form_record(case: &Case, build: &Value) -> Result<()> {
    assert_eq!(
        build["form_spec"],
        json!({
            "applied": true,
            "path": fs::canonicalize(case.path("spec.json"))?,
            "stem": "report",
        })
    );
    Ok(())
}

fn assert_standalone_html(html: &str) {
    assert!(
        html.contains("data:font/ttf;base64,"),
        "글꼴이 HTML 안에 있어야 한다"
    );
    for name in ["logo.png", "photo.png", "heatmap.svg"] {
        assert!(
            !html.contains(&format!("src=\"{name}\"")),
            "{name} 참조가 남았다"
        );
    }
}

/// 파일은 만들어졌지만 원자료 대조가 `reason`을 적고 실패했는지 본다.
fn assert_facts_error(case: &Case, name: &str, reason: &str) -> Result<()> {
    let build = case.build()?;
    assert_eq!(build["deliver"]["ready"], false, "{name}");
    let facts = check(&build, "source facts")?;
    assert_eq!(facts["status"], "ERROR", "{name}");
    let detail = facts["detail"].as_str().ok_or("detail 없음")?;
    assert!(detail.contains(reason), "{name}: {detail}");
    Ok(())
}

const READ_DOCX: &str = r#"
import json, sys
from docx import Document
from docx.oxml.ns import qn
doc = Document(sys.argv[1])
body = doc.element.body
def footer(section):
    part = section.footer._element
    return {"text": "".join(t.text or "" for t in part.iter(qn("w:t"))),
            "fields": " ".join([t.text or "" for t in part.iter(qn("w:instrText"))]
                               + [f.get(qn("w:instr")) for f in part.iter(qn("w:fldSimple"))])}
print(json.dumps({
    "title": doc.core_properties.title,
    "author": doc.core_properties.author,
    "sections": [{"mm": [round(s.page_width.mm), round(s.page_height.mm)],
                  "orient": str(s.orientation).split()[0],
                  "left": round(s.left_margin.mm), "footer": footer(s)} for s in doc.sections],
    "paragraphs": [[p.style.name, p.text] for p in doc.paragraphs if p.text.strip()],
    "bold": [r.text for p in doc.paragraphs for r in p.runs if r.bold and r.text.strip()],
    "tables": [[[c.text for c in row.cells] for row in t.rows] for t in doc.tables],
    "columns_mm": [[round(c.width.mm) for c in t.columns] for t in doc.tables],
    "repeated_headers": [len(t._tbl.xpath("./w:tr[w:trPr/w:tblHeader]")) for t in doc.tables],
    "fills": [s.get(qn("w:fill")) for s in body.iter(qn("w:shd"))],
    "pictures_mm": [round(s.width.mm) for s in doc.inline_shapes],
    "alts": [e.get("descr") for e in body.iter(qn("wp:docPr"))],
    "fonts": sorted({f.get(qn("w:eastAsia")) for f in body.iter(qn("w:rFonts"))}),
}))
"#;

const READ_PPTX: &str = r#"
import json, sys
from pptx import Presentation
deck = Presentation(sys.argv[1])
px = lambda *v: [round(x / 9525) for x in v]
print(json.dumps({
    "title": deck.core_properties.title,
    "size": px(deck.slide_width, deck.slide_height),
    "slides": [{
        "notes": s.notes_slide.notes_text_frame.text,
        "texts": [[x.text_frame.text.replace("\v", "\n"), px(x.left, x.top, x.width, x.height)]
                  for x in s.shapes if x.has_text_frame and x.text_frame.text],
        "shapes": [x.auto_shape_type.name for x in s.shapes if x.shape_type == 1],
        "tables": [{"rows": [[c.text for c in r.cells] for r in x.table.rows],
                    "columns": px(*[c.width for c in x.table.columns]),
                    "heights": px(*[r.height for r in x.table.rows])}
                   for x in s.shapes if x.has_table],
        "pictures": [px(x.left, x.top, x.width, x.height) for x in s.shapes if x.shape_type == 13],
    } for s in deck.slides],
    "fonts": sorted({str(t) for s in deck.slides
                     for t in s.element.xpath(".//a:latin/@typeface|.//a:ea/@typeface")}),
}))
"#;

#[test]
fn help_names_the_command() -> Result<()> {
    let output = Command::new(support::binary()).arg("--help").output()?;
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)?.contains("compose SPEC.json OUTPUT"));
    Ok(())
}

#[test]
fn document_becomes_html_pdf_and_editable_docx() -> Result<()> {
    let case = Case::new("document")?;
    let build = case.build()?;
    assert_ready(&build);
    assert_form_record(&case, &build)?;
    assert_eq!(build["kind"], "document");
    assert_eq!(build["pdf"]["pages"], 2);
    assert_eq!(build["tables"], 2);
    assert_eq!(build["visuals"], 1);
    assert_eq!(build["source_images"], 1);
    let coverage = check(&build, "table_svg_coverage")?;
    assert_eq!(coverage["status"], "OK");
    let detail = coverage["detail"].as_str().ok_or("detail 없음")?;
    assert!(detail.contains("편집 가능한 표 2개"), "{detail}");
    assert!(!detail.contains("SVG로 렌더됨"), "{detail}");

    for name in ["report.html", "report.pdf", "report.docx", "document.json"] {
        assert!(case.output().join(name).is_file(), "{name}");
    }
    assert_eq!(
        fs::read(case.output().join("source.md"))?,
        fs::read(case.path("source.md"))?
    );
    assert_standalone_html(&fs::read_to_string(case.output().join("report.html"))?);

    let docx = read_office(READ_DOCX, &case.output().join("report.docx"))?;
    assert_eq!(docx["title"], "새벽 배합 협의 기록");
    assert_eq!(docx["author"], "가상 제과점");
    let sections = docx["sections"].as_array().ok_or("구역 없음")?;
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0]["mm"], json!([297, 210]));
    assert_eq!(sections[0]["orient"], "LANDSCAPE");
    assert_eq!(sections[0]["left"], 15);
    assert_eq!(sections[1]["mm"], json!([210, 297]));
    assert_eq!(sections[1]["orient"], "PORTRAIT");
    assert_eq!(sections[1]["left"], 22);
    let first_footer = &sections[0]["footer"];
    assert!(
        first_footer["text"]
            .as_str()
            .ok_or("바닥글 없음")?
            .contains("내부용")
    );
    let fields = first_footer["fields"].as_str().ok_or("필드 없음")?;
    assert!(
        fields.contains("PAGE") && fields.contains("NUMPAGES"),
        "{fields}"
    );
    let second_footer = sections[1]["footer"]["text"]
        .as_str()
        .ok_or("바닥글 없음")?;
    assert!(second_footer.contains("외부 배포 금지"));
    assert!(
        !second_footer.contains("내부용"),
        "앞 구역의 바닥글을 물려받았다"
    );

    assert_eq!(
        docx["paragraphs"],
        json!([
            ["Title", "새벽 배합 협의 기록"],
            ["Normal", "결정한 배합을 세 가지로 정리한다."],
            ["Heading 1", "후속 일정"],
            ["Normal", "시험 반죽은 두 번 만든다."],
            ["List Bullet", "월요일에 재료를 확인한다"],
            ["List Bullet 2", "화요일에 첫 반죽을 굽는다"],
            ["List Number", "결과를 적는다"],
            ["List Number", "배합을 확정한다"],
            ["Normal", "오븐 온도 분포"],
            ["Normal", "굽기 색 비교"],
        ])
    );
    let bold = docx["bold"].as_array().ok_or("굵은 글 없음")?;
    assert!(bold.contains(&json!("세 가지")));
    assert!(!bold.contains(&json!("결정한 배합을 ")));
    assert_eq!(
        docx["tables"][0][1],
        json!(["1", "식빵 배합", "물 68%\n소금 2%"])
    );
    assert_eq!(
        docx["tables"][1],
        json!([["담당", "기한"], ["제빵", "12월 28일"]])
    );
    assert_eq!(docx["columns_mm"], json!([[20, 100, 147], [83, 83]]));
    assert_eq!(docx["repeated_headers"], json!([1, 1]));
    let fills = docx["fills"].as_array().ok_or("배경색 없음")?;
    assert!(fills.contains(&json!("1B365D")) && fills.contains(&json!("E4ECF6")));
    assert_eq!(docx["pictures_mm"], json!([20, 120, 60]));
    assert_eq!(
        docx["alts"],
        json!(["로고", "오븐 온도 분포", "굽기 색 비교"])
    );
    assert_eq!(docx["fonts"], json!(["Pretendard"]));
    Ok(())
}

#[test]
fn slides_become_html_pdf_and_editable_pptx() -> Result<()> {
    let case = Case::new("slides")?;
    let build = case.build()?;
    assert_ready(&build);
    assert_form_record(&case, &build)?;
    assert_eq!(build["kind"], "slides");
    assert_eq!(build["lang"], "ko");
    assert_eq!(build["pdf"]["pages"], 2);
    assert_eq!(build["tables"], 1);
    for name in ["report.html", "report.pdf", "report.pptx", "scene.json"] {
        assert!(case.output().join(name).is_file(), "{name}");
    }
    assert!(!case.output().join("report.docx").exists());
    assert_standalone_html(&fs::read_to_string(case.output().join("report.html"))?);

    let deck = read_office(READ_PPTX, &case.output().join("report.pptx"))?;
    assert_eq!(deck["title"], "주간 굽기 요약");
    assert_eq!(deck["size"], json!([1280, 720]));
    assert_eq!(deck["fonts"], json!(["Pretendard"]));
    let slides = deck["slides"].as_array().ok_or("슬라이드 없음")?;
    assert_eq!(slides.len(), 2);
    let first = &slides[0];
    assert_eq!(first["notes"], "수량은 합성 값이다.");
    assert_eq!(
        first["texts"],
        json!([
            ["주간 굽기 요약", [60, 40, 1160, 60]],
            ["월요일 120개\n화요일 140개", [80, 135, 320, 60]],
        ])
    );
    let shapes = first["shapes"].as_array().ok_or("도형 없음")?;
    for shape in ["ROUNDED_RECTANGLE", "RIGHT_ARROW"] {
        assert!(shapes.contains(&json!(shape)), "{shape}: {shapes:?}");
    }
    assert_eq!(
        first["tables"],
        json!([{
            "rows": [["품목", "수량"], ["식빵", "180"], ["소금빵", "80"]],
            "columns": [300, 300],
            "heights": [50, 50, 50],
        }])
    );
    assert_eq!(first["pictures"], json!([[760, 250, 400, 259]]));
    assert_eq!(slides[1]["notes"], "계획만 말한다.");
    Ok(())
}

/// 원자료·HTML·Office 중 하나만 달라져도 파일은 남기고 발행 가능으로 적지 않는다.
#[test]
fn mismatched_content_is_built_but_not_ready() -> Result<()> {
    let missing = Case::new("slides")?;
    fs::remove_file(missing.path("facts.json"))?;

    let html = Case::new("slides")?;
    html.edit_html("<td>180</td>", "<td>190</td>")?;

    let table = Case::new("slides")?;
    table.edit_json("spec.json", |spec| {
        spec["slides"]["pages"][0]["elements"][4]["rows"][2][1] = json!("90");
    })?;

    let notes = Case::new("slides")?;
    notes.edit_json("spec.json", |spec| {
        spec["slides"]["pages"][1]["notes"] = json!("다른 노트");
    })?;

    let paragraph = Case::new("document")?;
    paragraph.edit_json("spec.json", |spec| {
        spec["document"]["sections"][1]["blocks"][1]["text"] = json!("시험 반죽은 세 번 만든다.");
    })?;

    let picture = Case::new("document")?;
    picture.edit_html("src=\"photo.png\"", "src=\"logo.png\"")?;

    for (name, case, reason) in [
        ("원자료 없음", missing, "facts.json 미검증"),
        ("HTML 셀", html, "HTML 1 table 1 row 2 col 2"),
        ("Office 셀", table, "PPTX slide 1 table 1 row 3 col 2"),
        ("Office 노트", notes, "PPTX slide 2 notes"),
        ("Office 문단", paragraph, "DOCX paragraph[4]"),
        ("다른 그림", picture, "HTML picture image-"),
    ] {
        assert_facts_error(&case, name, reason)?;
    }
    Ok(())
}

/// 한 슬라이드의 여러 표와 줄을 바꾼 셀도 원자료와 대조한다.
#[test]
fn slide_with_two_tables_and_line_breaks_is_verified() -> Result<()> {
    let case = Case::new("slides")?;
    case.edit_html(
        "</table>",
        "</table><table style=\"left:60px;top:450px;width:600px\"><tr><th>구분</th></tr><tr><td>1<br>2</td></tr></table>",
    )?;
    let rows = json!([["구분"], ["1\n2"]]);
    case.edit_json("facts.json", |facts| {
        facts["tables"]["lines"] = rows.clone();
        facts["slides"][0]["tables"] = json!(["output", "lines"]);
    })?;
    case.edit_json("spec.json", |spec| {
        if let Some(elements) = spec["slides"]["pages"][0]["elements"].as_array_mut() {
            elements.push(
                json!({"type": "table", "x": 60, "y": 450, "w": 600, "h": 120, "rows": rows}),
            );
        }
    })?;
    let build = case.build()?;
    assert_ready(&build);
    assert_eq!(build["tables"], 2);
    Ok(())
}

/// 순서 있는 목록은 목록마다, 하위 목록은 상위 항목마다 번호 묶음이 새로 시작한다.
#[test]
fn ordered_lists_restart_numbering() -> Result<()> {
    const READ_NUMBERS: &str = r#"
import json, sys
from docx import Document
print(json.dumps([p._p.pPr.numPr.numId.val for p in Document(sys.argv[1]).paragraphs
                  if p.style.name.startswith("List Number")]))
"#;
    let case = Case::new("document")?;
    case.edit_json("spec.json", |spec| {
        spec["document"]["sections"][1]["blocks"] = json!([
            {"type": "list", "ordered": true, "items": [
                "가", {"text": "나", "level": 1}, {"text": "다", "level": 1},
                "라", {"text": "마", "level": 1},
            ]},
            {"type": "list", "ordered": true, "items": ["바"]},
        ]);
    })?;
    case.build()?;
    let ids = read_office(READ_NUMBERS, &case.output().join("report.docx"))?;
    let ids: Vec<u64> = serde_json::from_value(ids)?;
    let [a, b, c, d, e, f] = ids[..] else {
        return Err(format!("번호 항목 여섯 개가 필요하다: {ids:?}").into());
    };
    assert_eq!((a, b), (d, c), "같은 목록은 번호를 이어 간다");
    assert!(b != e && a != f, "새 목록은 번호를 다시 시작한다: {ids:?}");
    Ok(())
}

#[test]
fn unfilled_placeholder_blocks_delivery() -> Result<()> {
    let case = Case::new("slides")?;
    case.edit_html("계획만 말한다.", "{{노트}}")?;
    let build = case.build()?;
    assert_eq!(check(&build, "placeholders")?["status"], "ERROR");
    assert_eq!(build["deliver"]["ready"], false);
    Ok(())
}

fn assert_rejected(case: &Case, name: &str, expected: &str) -> Result<()> {
    let output = case.run()?;
    assert!(!output.status.success(), "{name}: 거절해야 한다");
    let message = stderr(&output);
    assert!(
        message.contains(expected),
        "{name}: {expected:?} 없음: {message}"
    );
    assert!(!case.output().exists(), "{name}: OUTPUT을 만들었다");
    Ok(())
}

#[test]
fn invalid_specs_are_rejected_before_output_exists() -> Result<()> {
    type Edit = fn(&mut Value);
    let cases: &[(&str, &str, Edit, &str)] = &[
        (
            "모르는 키",
            "document",
            |s| s["brand"] = json!("x"),
            "brand",
        ),
        (
            "모르는 블록 키",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][1]["font"] = json!("Arial");
            },
            "font",
        ),
        (
            "판 번호",
            "document",
            |s| s["schema_version"] = json!(2),
            "schema_version",
        ),
        ("종류", "document", |s| s["kind"] = json!("sheet"), "kind"),
        ("언어", "document", |s| s["lang"] = json!("ja"), "lang"),
        (
            "모델 불일치",
            "document",
            |s| s["kind"] = json!("slides"),
            "slides",
        ),
        ("빈 제목", "document", |s| s["title"] = json!(" "), "title"),
        (
            "없는 원고",
            "document",
            |s| s["source"] = json!("none.md"),
            "none.md",
        ),
        (
            "없는 HTML",
            "document",
            |s| s["html"] = json!("none.html"),
            "none.html",
        ),
        (
            "구역 없음",
            "document",
            |s| s["document"]["sections"] = json!([]),
            "document.sections",
        ),
        (
            "빈 구역",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"] = json!([]);
            },
            "document.sections[1].blocks",
        ),
        (
            "제목 단계",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][0]["level"] = json!(4);
            },
            "document.sections[1].blocks[0]",
        ),
        (
            "빈 글",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][1]["text"] = json!("");
            },
            "document.sections[1].blocks[1]",
        ),
        (
            "색",
            "document",
            |s| {
                s["document"]["style"]["heading_color"] = json!("navy");
            },
            "document.style.heading_color",
        ),
        (
            "열 수",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][4]["rows"][1] = json!(["제빵"]);
            },
            "document.sections[1].blocks[4]",
        ),
        (
            "본문 행 없음",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][4]["header_rows"] = json!(2);
            },
            "document.sections[1].blocks[4]",
        ),
        (
            "넓은 표",
            "document",
            |s| {
                s["document"]["sections"][0]["blocks"][3]["columns_mm"] = json!([20, 100, 200]);
            },
            "document.sections[0].blocks[3]",
        ),
        (
            "없는 그림",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][7]["src"] = json!("none.png");
            },
            "none.png",
        ),
        (
            "그림 형식",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][7]["src"] = json!("source.md");
            },
            "document.sections[1].blocks[7]",
        ),
        (
            "장식과 시각자료",
            "document",
            |s| {
                s["document"]["sections"][1]["blocks"][5]["decorative"] = json!(true);
            },
            "document.sections[1].blocks[5]",
        ),
        (
            "화면 밖",
            "slides",
            |s| {
                s["slides"]["pages"][0]["elements"][0]["w"] = json!(1300);
            },
            "slides.pages[0].elements[0]",
        ),
        (
            "보이지 않는 도형",
            "slides",
            |s| {
                if let Some(shape) = s["slides"]["pages"][0]["elements"][1].as_object_mut() {
                    shape.remove("fill");
                }
            },
            "slides.pages[0].elements[1]",
        ),
        (
            "열 너비 합",
            "slides",
            |s| {
                s["slides"]["pages"][0]["elements"][4]["columns"] = json!([300, 200]);
            },
            "slides.pages[0].elements[4]",
        ),
        (
            "행 높이 수",
            "slides",
            |s| {
                s["slides"]["pages"][0]["elements"][4]["row_heights"] = json!([75, 75]);
            },
            "slides.pages[0].elements[4]",
        ),
        (
            "그림 비율",
            "slides",
            |s| {
                s["slides"]["pages"][0]["elements"][5]["h"] = json!(400);
            },
            "slides.pages[0].elements[5]",
        ),
        (
            "슬라이드 수",
            "slides",
            |s| {
                if let Some(pages) = s["slides"]["pages"].as_array_mut() {
                    pages.pop();
                }
            },
            "section.slide",
        ),
    ];
    for (name, kind, edit, expected) in cases {
        let case = Case::new(kind)?;
        case.edit_json("spec.json", edit)?;
        assert_rejected(&case, name, expected)?;
    }
    Ok(())
}

const READ_BANNER: &str = r#"
import json, sys
from docx import Document
from docx.oxml.ns import qn
doc = Document(sys.argv[1])
body = doc.element.body
def cell(c):
    tc = c._tc
    return {"texts": [[p.style.name, p.text] for p in c.paragraphs if p.text.strip()],
            "colors": sorted({str(r.font.color.rgb) for p in c.paragraphs for r in p.runs if r.text}),
            "sizes": [r.font.size.pt if r.font.size else None for p in c.paragraphs for r in p.runs if r.text],
            "fill": tc.tcPr.find(qn("w:shd")).get(qn("w:fill")),
            "valign": tc.tcPr.find(qn("w:vAlign")).get(qn("w:val")),
            "logos_mm": [round(int(e.get("cx")) / 36000) for e in tc.iter(qn("wp:extent"))]}
print(json.dumps({
    "banners": [{"cells": [cell(c) for c in t.rows[0].cells], "rows": len(t.rows),
                 "mm": round(sum(c.width.mm for c in t.columns)),
                 "borders": [e.get(qn("w:val")) for e in t._tbl.tblPr.find(qn("w:tblBorders"))]}
                for t in doc.tables if t.style.name == "Kami Banner"],
    "tables": len(doc.tables),
}))
"#;

/// 견본의 로고와 제목을 배너로 바꾸고, 둘째 구역은 제목만 있는 배너로 시작한다.
fn banner_case() -> Result<Case> {
    let case = Case::new("document")?;
    case.edit_html(
        "</h1>",
        "</h1><p class=\"cover-meta\">가상 제과점 | 2026-12-23</p>",
    )?;
    case.edit_html(
        "<h1>후속 일정</h1>",
        "<h1 class=\"cover-title\">후속 일정</h1>",
    )?;
    case.edit_json("facts.json", |facts| {
        if let Some(text) = facts["report"][0]["text"].as_array_mut() {
            text.insert(1, json!("가상 제과점 | 2026-12-23"));
        }
    })?;
    case.edit_json("spec.json", |spec| {
        let sections = &mut spec["document"]["sections"];
        if let Some(blocks) = sections[0]["blocks"].as_array_mut() {
            blocks.remove(0);
            blocks[0] = json!({
                "type": "banner", "text": "새벽 배합 협의 기록",
                "subtitle": "가상 제과점 | 2026-12-23",
                "logo": {"src": "logo.png", "alt": "로고", "width_mm": 30},
                "fill": "#1B365D", "color": "#FAFAFA", "size_pt": 18,
            });
        }
        sections[1]["blocks"][0] = json!({"type": "banner", "text": "후속 일정", "fill": "#036"});
    })?;
    Ok(case)
}

/// 배너는 배치용 표이므로 글은 본문으로 대조하고 편집 가능한 표로는 세지 않는다.
#[test]
fn banner_puts_logo_and_titles_on_one_filled_band() -> Result<()> {
    let case = banner_case()?;
    let build = case.build()?;
    assert_ready(&build);
    assert_eq!(build["tables"], 2);
    assert_eq!(build["docx"]["tables"], 2);
    assert_eq!(build["docx"]["paragraphs"], 11);
    assert_eq!(build["source_images"], 1, "로고는 장식이다");

    let docx = read_office(READ_BANNER, &case.output().join("report.docx"))?;
    assert_eq!(docx["tables"], 4);
    let borders = json!(["nil", "nil", "nil", "nil", "nil", "nil"]);
    assert_eq!(
        docx["banners"],
        json!([
            {
                "cells": [
                    {"texts": [], "colors": [], "sizes": [], "fill": "1B365D", "valign": "center", "logos_mm": [30]},
                    {
                        "texts": [
                            ["Title", "새벽 배합 협의 기록"],
                            ["Normal", "가상 제과점 | 2026-12-23"],
                        ],
                        "colors": ["FAFAFA"], "sizes": [18.0, null], "fill": "1B365D", "valign": "center", "logos_mm": [],
                    },
                ],
                "rows": 1, "mm": 267, "borders": borders,
            },
            {
                "cells": [{
                    "texts": [["Title", "후속 일정"]],
                    "colors": ["FFFFFF"], "sizes": [null], "fill": "003366", "valign": "center", "logos_mm": [],
                }],
                "rows": 1, "mm": 166, "borders": borders,
            },
        ])
    );
    Ok(())
}

#[test]
fn banner_text_that_differs_from_facts_is_not_ready() -> Result<()> {
    let case = banner_case()?;
    case.edit_json("spec.json", |spec| {
        spec["document"]["sections"][0]["blocks"][0]["subtitle"] = json!("다른 부제");
    })?;
    let build = case.build()?;
    assert_eq!(build["deliver"]["ready"], false);
    let detail = &check(&build, "source facts")?["detail"];
    assert!(
        detail
            .as_str()
            .is_some_and(|detail| detail.contains("DOCX paragraph[2]")),
        "{detail}"
    );
    Ok(())
}

#[test]
fn invalid_banners_are_rejected_before_output_exists() -> Result<()> {
    type Edit = fn(&mut Value);
    let cases: &[(&str, Edit, &str)] = &[
        ("빈 제목", |b| b["text"] = json!(" "), "blocks[0]"),
        (
            "빈 부제",
            |b| b["subtitle"] = json!(""),
            "blocks[0].subtitle",
        ),
        ("띠 색 없음", |b| b["fill"] = Value::Null, "blocks[0]"),
        ("글자색", |b| b["color"] = json!("white"), "blocks[0].color"),
        (
            "글자 크기",
            |b| b["size_pt"] = json!(0),
            "blocks[0].size_pt",
        ),
        (
            "넓은 로고",
            |b| b["logo"]["width_mm"] = json!(134),
            "blocks[0].logo.width_mm",
        ),
        (
            "높은 로고",
            |b| b["logo"]["src"] = json!("tall.svg"),
            "blocks[0].logo: 그림 높이 120.0mm",
        ),
        (
            "없는 로고",
            |b| b["logo"]["src"] = json!("none.png"),
            "blocks[0].logo",
        ),
        (
            "모르는 로고 키",
            |b| b["logo"]["visual"] = json!("heat"),
            "visual",
        ),
    ];
    for (name, edit, expected) in cases {
        let case = banner_case()?;
        fs::write(
            case.path("tall.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="40"><rect width="10" height="40"/></svg>"#,
        )?;
        case.edit_json("spec.json", |spec| {
            edit(&mut spec["document"]["sections"][0]["blocks"][0]);
        })?;
        assert_rejected(&case, name, expected)?;
    }

    let narrow = banner_case()?;
    narrow.edit_json("spec.json", |spec| {
        spec["document"]["sections"][0]["margins_mm"] = json!({"left": 118.5, "right": 118.5});
    })?;
    assert_rejected(&narrow, "좁은 글 자리", "글 자리가 30mm")?;
    Ok(())
}

const READ_TABLE: &str = r#"
import json, sys
from docx import Document
from docx.oxml.ns import qn
table = Document(sys.argv[1]).tables[0]
def cell(tc):
    span = tc.tcPr.find(qn("w:gridSpan"))
    shade = tc.tcPr.find(qn("w:shd"))
    return {"text": "".join(t.text for t in tc.iter(qn("w:t"))),
            "span": 1 if span is None else int(span.get(qn("w:val"))),
            "mm": round(tc.width.mm),
            "fill": None if shade is None else shade.get(qn("w:fill")),
            "bold": [r.find(qn("w:b")) is not None and r.find(qn("w:b")).get(qn("w:val")) != "0"
                     for r in tc.iter(qn("w:rPr"))],
            "colors": [c.get(qn("w:val")) for c in tc.iter(qn("w:color"))]}
print(json.dumps({
    "rows": [[cell(tc) for tc in row._tr.tc_lst] for row in table.rows],
    "keep_next": [bool(row._tr.xpath(".//w:keepNext")) for row in table.rows],
    "repeated_headers": len(table._tbl.xpath("./w:tr[w:trPr/w:tblHeader]")),
    "margins": {e.tag.split("}")[1]: int(e.get(qn("w:w"))) for e in table._tbl.tblPr.find(qn("w:tblCellMar"))},
    "line": sorted({p.paragraph_format.line_spacing for row in table.rows for c in row.cells for p in c.paragraphs}),
}))
"#;

/// 견본의 첫 표에서 본문 행마다 앞에 띠를 넣는다.
fn band_case() -> Result<Case> {
    let case = Case::new("document")?;
    for (row, band) in [("1", "1장 | 배합"), ("2", "2장 | 굽기")] {
        let start = format!("<tr><td>{row}</td>");
        case.edit_html(
            &start,
            &format!("<tr><td colspan=\"3\">{band}</td></tr>{start}"),
        )?;
    }
    case.edit_json("facts.json", |facts| {
        if let Some(rows) = facts["tables"]["decisions"].as_array_mut() {
            rows.insert(2, json!(["2장 | 굽기"]));
            rows.insert(1, json!(["1장 | 배합"]));
        }
    })?;
    case.edit_json("spec.json", |spec| {
        let table = &mut spec["document"]["sections"][0]["blocks"][3];
        if let Some(rows) = table["rows"].as_array_mut() {
            rows.insert(2, json!({"band": "2장 | 굽기"}));
            rows.insert(
                1,
                json!({"band": {"text": "1장 | 배합", "fill": "#C9D6E8", "color": "#1B365D", "bold": true}}),
            );
        }
    })?;
    Ok(case)
}

/// 띠는 Word에서 병합한 셀 하나, HTML에서 `colspan` 셀 하나이고 원자료에서도 값 하나다.
#[test]
fn band_rows_span_the_table_and_stay_with_the_next_row() -> Result<()> {
    let case = band_case()?;
    let build = case.build()?;
    assert_ready(&build);
    assert_eq!(build["tables"], 2);

    let table = read_office(READ_TABLE, &case.output().join("report.docx"))?;
    let rows = table["rows"].as_array().ok_or("행 없음")?;
    assert_eq!(rows.len(), 5);
    assert_eq!(
        rows[1],
        json!([{"text": "1장 | 배합", "span": 3, "mm": 267, "fill": "C9D6E8", "bold": [true], "colors": ["1B365D"]}])
    );
    assert_eq!(
        rows[3],
        json!([{"text": "2장 | 굽기", "span": 3, "mm": 267, "fill": null, "bold": [false], "colors": []}])
    );
    for row in [0, 2, 4] {
        assert_eq!(rows[row].as_array().map(Vec::len), Some(3), "{row}행");
    }
    assert_eq!(table["keep_next"], json!([false, true, false, true, false]));
    assert_eq!(table["repeated_headers"], 1);
    Ok(())
}

/// 띠의 글이 다르거나, 띠가 열 전부를 덮지 않거나, 띠 자리에 보통 행이 있으면 발행 가능으로 적지 않는다.
#[test]
fn band_that_differs_from_facts_is_not_ready() -> Result<()> {
    let word = band_case()?;
    word.edit_json("spec.json", |spec| {
        spec["document"]["sections"][0]["blocks"][3]["rows"][1] = json!({"band": "3장 | 배합"});
    })?;

    let split = band_case()?;
    split.edit_json("spec.json", |spec| {
        spec["document"]["sections"][0]["blocks"][3]["rows"][1] = json!(["1장 | 배합", "", ""]);
    })?;

    let html = band_case()?;
    html.edit_html("colspan=\"3\">1장 | 배합", "colspan=\"3\">3장 | 배합")?;

    let short = band_case()?;
    short.edit_html("<td colspan=\"3\">2장", "<td colspan=\"2\">2장")?;

    let missing = band_case()?;
    missing.edit_html("<td colspan=\"3\">2장", "<td>2장")?;

    for (name, case, reason) in [
        ("모자란 colspan", short, "HTML table 1 row 4 colspan"),
        ("없는 colspan", missing, "HTML table 1 row 4 colspan"),
        ("Word 띠", word, "DOCX table 1 row 2 col 1"),
        ("나뉜 행", split, "DOCX table 1 row 2 columns"),
        ("HTML 띠", html, "HTML 1 table 1 row 2 col 1"),
    ] {
        assert_facts_error(&case, name, reason)?;
    }
    Ok(())
}

/// 적지 않은 쪽의 여백은 기본값을 지킨다.
#[test]
fn table_row_spacing_comes_from_the_model() -> Result<()> {
    let case = Case::new("document")?;
    case.edit_json("spec.json", |spec| {
        let table = &mut spec["document"]["sections"][0]["blocks"][3];
        table["line_height"] = json!(1.15);
        table["cell_margins_pt"] = json!({"top": 1.5, "bottom": 0});
    })?;
    assert_ready(&case.build()?);
    let table = read_office(READ_TABLE, &case.output().join("report.docx"))?;
    assert_eq!(
        table["margins"],
        json!({"top": 30, "left": 100, "bottom": 0, "right": 100})
    );
    assert_eq!(table["line"], json!([1.15]));
    Ok(())
}

#[test]
fn invalid_bands_and_spacing_are_rejected_before_output_exists() -> Result<()> {
    type Edit = fn(&mut Value);
    let cases: &[(&str, Edit, &str)] = &[
        (
            "빈 띠",
            |t| t["rows"][1] = json!({"band": " "}),
            "blocks[3].rows[1].band",
        ),
        (
            "띠 색",
            |t| t["rows"][1]["band"]["fill"] = json!("navy"),
            "blocks[3].rows[1].band.fill",
        ),
        ("모르는 띠 키", |t| t["rows"][1]["span"] = json!(2), "span"),
        (
            "머리행의 띠",
            |t| t["header_rows"] = json!(2),
            "blocks[3].rows[1]: 머리행",
        ),
        (
            "끝에 남은 띠",
            |t| t["rows"][4] = json!({"band": "끝"}),
            "blocks[3].rows[4]: 띠 다음",
        ),
        (
            "띠만 있는 표",
            |t| {
                t["header_rows"] = json!(0);
                t["rows"] = json!([{"band": "가"}, {"band": "나"}]);
            },
            "blocks[3]: 띠가 아닌 행",
        ),
        (
            "띠 뒤의 열 수",
            |t| t["rows"][2] = json!(["1"]),
            "blocks[3].rows[2]: 열 수",
        ),
        (
            "줄 간격",
            |t| t["line_height"] = json!(0),
            "blocks[3].line_height",
        ),
        (
            "셀 여백",
            |t| t["cell_margins_pt"] = json!({"left": -1}),
            "blocks[3].cell_margins_pt.left",
        ),
    ];
    for (name, edit, expected) in cases {
        let case = band_case()?;
        case.edit_json("spec.json", |spec| {
            edit(&mut spec["document"]["sections"][0]["blocks"][3]);
        })?;
        assert_rejected(&case, name, expected)?;
    }

    let slides = Case::new("slides")?;
    slides.edit_json("spec.json", |spec| {
        spec["slides"]["pages"][0]["elements"][4]["rows"][1] = json!({"band": "식빵"});
    })?;
    assert_rejected(&slides, "슬라이드의 띠", "elements[4]")?;
    Ok(())
}

#[test]
fn html_that_compose_cannot_take_is_rejected() -> Result<()> {
    for (name, html, expected) in [
        (
            "웹 그림",
            "<img src=\"https://example.com/a.png\" alt=\"\">",
            "https://example.com/a.png",
        ),
        ("없는 그림", "<img src=\"none.png\" alt=\"\">", "none.png"),
        (
            "스타일시트",
            "<link rel=\"stylesheet\" href=\"theme.css\">",
            "theme.css",
        ),
        ("스크립트", "<script src=\"app.js\"></script>", "app.js"),
        (
            "CSS 주소",
            "<style>body{background:url(paper.png)}</style>",
            "paper.png",
        ),
        (
            "CSS 가져오기",
            "<style>@import \"theme.css\";</style>",
            "@import",
        ),
        ("수식", "<p>\\[x^2\\]</p>", "TeX"),
        ("코드 블록", "<pre>ls -al</pre>", "<pre>"),
    ] {
        let case = Case::new("document")?;
        case.edit_html("</main>", &format!("{html}</main>"))?;
        assert_rejected(&case, name, expected)?;
    }
    Ok(())
}

#[test]
fn existing_result_is_not_overwritten() -> Result<()> {
    for name in ["report.html", "report.pdf", "report.docx", "report.pptx"] {
        let case = Case::new("slides")?;
        fs::create_dir(case.output())?;
        fs::write(case.output().join(name), "앞선 결과")?;
        let output = case.run()?;
        assert!(!output.status.success(), "{name}");
        let message = stderr(&output);
        assert!(message.contains("이미 있습니다"), "{name}: {message}");
        assert_eq!(fs::read_to_string(case.output().join(name))?, "앞선 결과");
        assert_eq!(fs::read_dir(case.output())?.count(), 1, "{name}");
    }
    Ok(())
}

/// OUTPUT에 쓸 파일이 입력 파일이면, 링크로 가리킨 때에도 입력을 바꾸지 않고 거절한다.
#[test]
fn inputs_are_not_overwritten() -> Result<()> {
    const INPUTS: &[&str] = &[
        "source.md",
        "page.html",
        "spec.json",
        "facts.json",
        "photo.png",
    ];
    type Prepare = fn(&Case) -> Result<PathBuf>;
    let mut cases: Vec<(&str, Prepare)> = vec![
        ("원고 폴더", |case| Ok(case.dir.clone())),
        ("그림", |case| {
            fs::create_dir_all(case.path("output/assets"))?;
            fs::copy(
                case.path("photo.png"),
                case.path("output/assets/image-001.png"),
            )?;
            case.edit_html("photo.png", "output/assets/image-001.png")?;
            Ok(case.output())
        }),
    ];
    if cfg!(unix) {
        cases.push(("심볼릭 링크", |case| {
            fs::create_dir(case.output())?;
            link(
                Link::Symbolic,
                &case.path("spec.json"),
                &case.path("output/scene.json"),
            )?;
            Ok(case.output())
        }));
        cases.push(("하드 링크", |case| {
            fs::create_dir(case.output())?;
            link(
                Link::Hard,
                &case.path("facts.json"),
                &case.path("output/source.md"),
            )?;
            Ok(case.output())
        }));
    }
    for (name, prepare) in cases {
        let case = Case::new("slides")?;
        let output = prepare(&case)?;
        let read = || -> Result<Vec<Vec<u8>>> {
            Ok(INPUTS
                .iter()
                .map(|input| fs::read(case.path(input)))
                .collect::<std::io::Result<_>>()?)
        };
        let before = read()?;
        let result = case.run_into(&output)?;
        assert!(!result.status.success(), "{name}: 거절해야 한다");
        let message = stderr(&result);
        assert!(message.contains("입력 파일"), "{name}: {message}");
        assert!(before == read()?, "{name}: 입력이 바뀌었다");
        assert!(!output.join("report.pdf").exists(), "{name}");
    }
    Ok(())
}

enum Link {
    Hard,
    Symbolic,
}

fn link(kind: Link, original: &Path, link: &Path) -> Result<()> {
    match kind {
        Link::Hard => fs::hard_link(original, link)?,
        #[cfg(unix)]
        Link::Symbolic => std::os::unix::fs::symlink(original, link)?,
        #[cfg(not(unix))]
        Link::Symbolic => return Err("심볼릭 링크 시험은 Unix에서만 한다".into()),
    }
    Ok(())
}

#[test]
fn slide_without_notes_has_empty_notes() -> Result<()> {
    let case = Case::new("slides")?;
    case.edit_html(
        "<details class=\"notes\"><summary>노트</summary><pre>계획만 말한다.</pre></details>",
        "",
    )?;
    case.edit_json("spec.json", |spec| {
        if let Some(page) = spec["slides"]["pages"][1].as_object_mut() {
            page.remove("notes");
        }
    })?;
    case.edit_json("facts.json", |facts| {
        if let Some(page) = facts["slides"][1].as_object_mut() {
            page.remove("notes");
        }
    })?;
    assert_ready(&case.build()?);
    Ok(())
}

/// 대조하는 자리 밖에 보이는 글이 있으면 발행 가능으로 적지 않는다.
#[test]
fn visible_text_outside_the_compared_places_is_not_ready() -> Result<()> {
    for (name, kind, html) in [
        ("div", "document", "<div>매출 999억</div>"),
        ("h4", "document", "<h4>매출 999억</h4>"),
        (
            "표 제목",
            "document",
            "<ul><li>표<table><caption>매출 999억</caption></table></li></ul>",
        ),
        (
            "인쇄에만 보이는 글",
            "document",
            "<style>.p{display:none}@media print{.p{display:block}}</style><div class=\"p\">매출 999억</div>",
        ),
        (
            "CSS로 넣은 글",
            "document",
            "<style>figure::after{content:\"매출 999억\"}</style>",
        ),
        (
            "접은 글",
            "document",
            "<details><summary></summary><div>매출 999억</div></details>",
        ),
        (
            "인라인 SVG",
            "document",
            "<svg width=\"200\" height=\"30\"><text y=\"20\">매출 999억</text></svg>",
        ),
        (
            "목록 표식",
            "document",
            "<style>li{list-style-type:\"매출 999억\"}</style>",
        ),
        ("슬라이드의 div", "slides", "<div>매출 999억</div>"),
    ] {
        let case = Case::new(kind)?;
        let end = if kind == "slides" {
            "</section>"
        } else {
            "</main>"
        };
        case.edit_html(end, &format!("{html}{end}"))?;
        assert_facts_error(&case, name, "매출 999억")?;
    }
    for (name, reason, item) in [
        (
            "글 안에서 인쇄에만 보이는 글",
            "매출 999억",
            "<style>.p{display:none}@media print{.p{display:inline}}</style><li>월요일에 재료를 확인한다<span class=\"p\">매출 999억</span></li>",
        ),
        (
            "글 안의 접은 글",
            // 펴서 읽으므로 항목의 글이 원자료와 달라진다.
            "확인한다매출999억",
            "<li>월요일에 재료를 확인한다<details><summary></summary>매출 999억</details></li>",
        ),
    ] {
        let case = Case::new("document")?;
        case.edit_html("<li>월요일에 재료를 확인한다</li>", item)?;
        assert_facts_error(&case, name, reason)?;
    }
    let outside = Case::new("document")?;
    outside.edit_html("</main>", "</main><p>매출 999억</p>")?;
    assert_facts_error(&outside, "main 밖", "매출 999억")?;

    let hidden = Case::new("document")?;
    hidden.edit_html(
        "</main>",
        "<div style=\"display:none\">매출 999억</div><ul><li><span style=\"display:none\">매출</span></li></ul></main>",
    )?;
    hidden.edit_html(
        "</head>",
        "<style>p::before{content:url(\"data:image/svg+xml,%3Csvg xmlns='x'/%3E\")}p::after{content:\"매출\";display:none}</style></head>",
    )?;
    assert_ready(&hidden.build()?);
    Ok(())
}

/// 노트는 슬라이드 바로 다음 `details`에서만 읽는다.
#[test]
fn notes_outside_details_are_not_notes() -> Result<()> {
    let case = Case::new("slides")?;
    case.edit_html(
        "<details class=\"notes\"><summary>노트</summary><pre>계획만 말한다.</pre></details>",
        "<div class=\"notes\"><pre>계획만 말한다.</pre></div>",
    )?;
    assert_facts_error(&case, "div의 pre", "계획만 말한다.")
}

/// 안에 다른 목록을 품은 항목에서는 그 항목의 글만 읽는다.
#[test]
fn nested_list_items_are_read_one_by_one() -> Result<()> {
    let case = Case::new("document")?;
    case.edit_html(
        "<li>월요일에 재료를 확인한다</li><li>화요일에 첫 반죽을 굽는다</li>",
        "<li>월요일에 재료를 확인한다<ul><li>화요일에 첫 반죽을 굽는다</li></ul></li>",
    )?;
    assert_ready(&case.build()?);
    Ok(())
}

/// 이어 붙이면 같은 글이라도 줄을 바꾼 자리가 다르면 다른 값이다.
#[test]
fn line_breaks_in_cells_are_compared() -> Result<()> {
    for (name, cell) in [
        ("다른 자리", "1<br>23"),
        ("없는 줄바꿈", "123"),
        ("문단", "<p>1</p><p>23</p>"),
    ] {
        let case = Case::new("slides")?;
        case.edit_html("<td>180</td>", &format!("<td>{cell}</td>"))?;
        case.edit_json("facts.json", |facts| {
            facts["tables"]["output"][1][1] = json!("12\n3");
        })?;
        case.edit_json("spec.json", |spec| {
            spec["slides"]["pages"][0]["elements"][4]["rows"][1][1] = json!("12\n3");
        })?;
        assert_facts_error(&case, name, "HTML 1 table 1 row 2 col 2")?;
    }
    Ok(())
}

/// `inspect`도 배너를 배치용 표로 본다.
#[test]
fn inspect_reads_the_banner_as_text() -> Result<()> {
    let case = banner_case()?;
    case.build()?;
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .arg("inspect")
        .arg(case.output())
        .output()?;
    assert!(output.status.success(), "{}", stderr(&output));
    let inspection = case.json("output/verification/inspection.json")?;
    let tables = inspection["docx"][0]["tables"]
        .as_array()
        .ok_or("표 없음")?;
    assert_eq!(tables.len(), 2, "{tables:?}");
    Ok(())
}

/// Word가 한글과 숫자·영문 사이를 스스로 벌리지 않게 한다.
#[test]
fn word_does_not_space_between_scripts() -> Result<()> {
    const READ_SPACING: &str = r#"
import json, sys
from docx import Document
from docx.oxml.ns import qn
doc = Document(sys.argv[1])
def off(style, tag):
    while style is not None:
        found = style.element.xpath(f"./w:pPr/w:{tag}")
        if found:
            return found[0].get(qn("w:val")) == "0"
        style = style.base_style
    return False
parts = [doc.element.body] + [p._element for s in doc.sections for p in (s.header, s.footer)]
ids = {p.pStyle.val if p.pStyle is not None else "Normal"
       for part in parts for p in part.xpath(".//w:pPr")}
styles = {s.style_id: s for s in doc.styles}
print(json.dumps(sorted(i for i in ids if not all(off(styles[i], t) for t in ("autoSpaceDE", "autoSpaceDN")))))
"#;
    let case = banner_case()?;
    case.build()?;
    let spaced = read_office(READ_SPACING, &case.output().join("report.docx"))?;
    assert_eq!(spaced, json!([]), "자동 띄어쓰기가 켜진 문단 스타일");
    Ok(())
}
