//! 장문 원고의 전용 블록 계약: 목차 앞 쪽(`kami-before-toc`), 터미널 창(`kami-terminal`),
//! 열 너비를 지키는 표(`kami-fixed-columns`).
mod support;
use roxmltree::{Document, Node};
use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const COMMANDS: &str = "# [1] 설치 <준비>\ncd /workspace && ls\n\n  # 들여쓴 주석\necho \"a # b\"";
const MORE_COMMANDS: &str = "# [2] 확인\nnvidia-smi";
const WINDOW_TITLE: &str = "점검 <서버> & 설치";
const FRONT_TEXT: &str = "한 장 명령어 모음";

struct Workspace(PathBuf);

impl Workspace {
    fn new(name: &str) -> Result<Self> {
        let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path =
            std::env::temp_dir().join(format!("kami 블록 {name} {}-{id}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn report(&self, body: &str) -> Result<Output> {
        fs::write(
            self.0.join("input.md"),
            format!("---\ntitle: 점검 안내\n---\n\n{body}\n"),
        )?;
        Ok(Command::new(support::binary())
            .arg("--root")
            .arg(support::root())
            .args(["report", "input.md", "out"])
            .current_dir(&self.0)
            .output()?)
    }

    fn build(&self, body: &str) -> Result<Value> {
        let output = self.report(body)?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    /// 원고와 따로 적은 원자료를 원고 옆에 둔다.
    fn declare(&self, text: &Value) -> Result<()> {
        self.declare_tables(text, &json!({}), &json!({}))
    }

    /// `blank`에는 손으로 채우도록 비워 둔 칸을 표마다 적는다.
    fn declare_tables(&self, text: &Value, tables: &Value, blank: &Value) -> Result<()> {
        let keys: Vec<&String> = tables
            .as_object()
            .into_iter()
            .flat_map(|map| map.keys())
            .collect();
        let facts = json!({
            "origin": "시험용으로 지어낸 원자료",
            "tables": tables, "blank_cells": blank, "calculations": {}, "visuals": {}, "slides": [],
            "report": [{"text": text, "tables": keys, "visuals": []}],
        });
        Ok(fs::write(self.0.join("facts.json"), facts.to_string())?)
    }

    fn output(&self, name: &str) -> PathBuf {
        self.0.join("out").join(name)
    }

    fn html(&self) -> Result<String> {
        Ok(fs::read_to_string(self.output("report.html"))?)
    }

    fn docx(&self) -> Result<String> {
        python(
            "import sys,zipfile\n\
             sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read('word/document.xml'))",
            &self.output("report.docx"),
        )
    }

    fn pdf_pages(&self) -> Result<Vec<String>> {
        let text = python(
            "import json,sys,pymupdf\n\
             print(json.dumps([p.get_text().replace('\\u2060','') for p in pymupdf.open(sys.argv[1])]))",
            &self.output("report.pdf"),
        )?;
        Ok(serde_json::from_str(&text)?)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("시험 폴더가 남았습니다: {}: {error}", self.0.display());
        }
    }
}

fn python(script: &str, file: &Path) -> Result<String> {
    let interpreter = support::root().join(if cfg!(windows) {
        "runtime/.venv/Scripts/python.exe"
    } else {
        "runtime/.venv/bin/python"
    });
    let output = Command::new(interpreter)
        .args(["-IB", "-X", "utf8", "-c", script])
        .arg(file)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn assert_ready(build: &Value) {
    assert_eq!(build["deliver"]["ready"], true, "{:#}", build["deliver"]);
}

fn position(text: &str, wanted: &str) -> Result<usize> {
    text.find(wanted)
        .ok_or_else(|| format!("없음: {wanted}").into())
}

fn word<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|child| child.has_tag_name((W, name)))
}

/// Word가 보여 주는 문단의 글. 줄바꿈은 `\n`이다.
fn paragraph_text(paragraph: Node<'_, '_>) -> String {
    paragraph
        .descendants()
        .filter_map(|node| match node.tag_name().name() {
            "t" => node.text(),
            "br" => Some("\n"),
            _ => None,
        })
        .collect()
}

/// 터미널 창의 칸을 바탕색과 함께 문서 순서로 돌려준다.
fn window_cells<'a>(document: &'a Document<'a>) -> Vec<(Option<&'a str>, Node<'a, 'a>)> {
    document
        .descendants()
        .filter(|node| node.has_tag_name((W, "tbl")))
        .filter(|table| {
            word(*table, "tblPr")
                .and_then(|properties| word(properties, "tblStyle"))
                .and_then(|style| style.attribute((W, "val")))
                == Some("KamiTerminal")
        })
        .flat_map(|table| table.descendants().filter(|n| n.has_tag_name((W, "tc"))))
        .map(|cell| {
            let fill = word(cell, "tcPr")
                .and_then(|properties| word(properties, "shd"))
                .and_then(|shading| shading.attribute((W, "fill")));
            (fill, cell)
        })
        .collect()
}

fn cell_texts(cell: Node<'_, '_>) -> Vec<String> {
    cell.children()
        .filter(|node| node.has_tag_name((W, "p")))
        .map(paragraph_text)
        .collect()
}

fn paragraphs<'a>(document: &'a Document<'a>) -> Vec<Node<'a, 'a>> {
    document
        .descendants()
        .filter(|node| node.has_tag_name((W, "p")))
        .collect()
}

fn front(content: &str) -> String {
    format!("::: {{.kami-before-toc}}\n{content}\n:::")
}

fn window(attributes: &str, content: &str) -> String {
    format!(":::: {{.kami-terminal{attributes}}}\n{content}\n::::")
}

/// 마지막 열을 손으로 채우는 표. 구분선은 3:20:30:20이다.
const WIDE: &str = "| # | 항목 | 방법 | 결과 |\n|:--|:-------------------|:-----------------------------|:-------------------|\n| 1 | 전원 | 표시등을 본다 | |";

fn fixed(content: &str) -> String {
    format!("::: {{.kami-fixed-columns}}\n\n{content}\n\n:::")
}

fn fence(code: &str) -> String {
    format!("```bash\n{code}\n```")
}

#[test]
fn before_toc_block_is_a_page_between_the_cover_and_the_contents() -> Result<()> {
    let work = Workspace::new("목차 앞")?;
    work.declare(&json!([
        "점검 안내",
        FRONT_TEXT,
        "첫 장",
        "첫 본문.",
        "둘째 장",
        "둘째 본문."
    ]))?;
    // 원고에서의 자리는 상관없다.
    let build = work.build(&format!(
        "## 첫 장\n\n첫 본문.\n\n{}\n\n## 둘째 장\n\n둘째 본문.",
        front(FRONT_TEXT)
    ))?;
    assert_ready(&build);
    let toc = build["deliver"]["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|c| c["check"] == "toc page numbers"))
        .ok_or("목차 검사 없음")?;
    assert_eq!(toc["status"], "OK", "{toc}");

    let html = work.html()?;
    let body = &html[position(&html, "<body>")?..];
    let order = [
        position(body, "class=\"cover\"")?,
        position(body, FRONT_TEXT)?,
        position(body, "<nav class=\"toc\">")?,
        position(body, "첫 본문.")?,
    ];
    assert!(order.is_sorted(), "{order:?}");

    let pages = work.pdf_pages()?;
    assert_eq!(pages.len(), 4);
    assert!(pages[1].contains(FRONT_TEXT) && !pages[1].contains("목차"));
    assert!(pages[2].contains("목차") && !pages[2].contains(FRONT_TEXT));
    assert!(pages[3].contains("첫 본문."));

    let xml = work.docx()?;
    let document = Document::parse(&xml)?;
    let shown: Vec<_> = paragraphs(&document)
        .into_iter()
        .map(|paragraph| {
            let breaks = paragraph
                .descendants()
                .any(|node| node.has_tag_name((W, "pageBreakBefore")));
            (breaks, paragraph_text(paragraph))
        })
        .filter(|(breaks, text)| *breaks || !text.is_empty())
        .collect();
    let shown: Vec<_> = shown.iter().map(|(b, text)| (*b, text.as_str())).collect();
    assert_eq!(
        shown,
        [
            (false, "점검 안내"),
            (true, ""),
            (false, FRONT_TEXT),
            (true, ""),
            (false, "첫 장"),
            (false, "첫 본문."),
            (false, "둘째 장"),
            (false, "둘째 본문."),
        ]
    );
    Ok(())
}

#[test]
fn misplaced_blocks_are_rejected_with_the_reason() -> Result<()> {
    let one = front("글");
    let shell = window("", &fence("ls"));
    let cases = [
        (format!("{one}\n\n{one}"), "하나만"),
        (
            "- 항목\n\n  ::: {.kami-before-toc}\n  글\n  :::".to_owned(),
            "최상위",
        ),
        (
            "::: {.outer}\n\n:::: {.kami-before-toc}\n글\n::::\n\n:::".to_owned(),
            "최상위",
        ),
        ("::: {.kami-before-toc}\n:::".to_owned(), "비어"),
        (front("\n:::: {.kami-landscape}\n글\n::::\n"), "가로"),
        (window("", "설명 문단"), "코드 블록만"),
        (
            window("", "```mermaid\nflowchart LR\n a-->b\n```"),
            "코드 블록만",
        ),
        (window("", &fence("")), "빈 코드 블록"),
        (
            "::: {.kami-terminal}\n:::".to_owned(),
            "코드 블록이 없습니다",
        ),
        (
            format!("> 인용\n>\n> {}", shell.replace('\n', "\n> ")),
            "목록·인용·표",
        ),
        (fixed("설명 문단"), "표만"),
        (
            fixed(WIDE).replacen(".kami", ".kami-landscape .kami", 1),
            "한 블록에 함께",
        ),
        ("::: {.kami-fixed-columns}\n:::".to_owned(), "표만"),
        (
            fixed("| 가 | 나 |\n|---|---|\n| 1 | |"),
            "열 너비가 없습니다",
        ),
        (
            format!("> 인용\n>\n> {}", fixed(WIDE).replace('\n', "\n> ")),
            "목록·인용·표",
        ),
    ];
    for (index, (body, reason)) in cases.iter().enumerate() {
        let work = Workspace::new(&format!("거절 {index}"))?;
        let output = work.report(&format!("{body}\n\n본문."))?;
        assert!(!output.status.success(), "거절해야 한다: {body}");
        let message = String::from_utf8(output.stderr)?;
        assert!(message.contains(reason), "{body}\n{message}");
    }
    Ok(())
}

#[test]
fn terminal_block_becomes_a_window_with_the_same_commands() -> Result<()> {
    let work = Workspace::new("터미널")?;
    work.declare(&json!([
        "점검 안내",
        FRONT_TEXT,
        WINDOW_TITLE,
        {"code": COMMANDS},
        {"code": MORE_COMMANDS},
        "본문.",
    ]))?;
    let commands = window(
        &format!(" title=\"{WINDOW_TITLE}\""),
        &format!("{}\n\n{}", fence(COMMANDS), fence(MORE_COMMANDS)),
    );
    let build = work.build(&format!(
        "{}\n\n본문.",
        front(&format!("\n{FRONT_TEXT}\n\n{commands}\n"))
    ))?;
    assert_ready(&build);
    assert_eq!(build["docx"]["tables"], 0);

    let html = work.html()?;
    assert!(html.contains("--kami-terminal-bg:"));
    assert!(html.contains("<p class=\"kami-terminal-title\">점검 &lt;서버&gt; &amp; 설치</p>"));
    for comment in ["# [1] 설치 &lt;준비&gt;", "  # 들여쓴 주석", "# [2] 확인"] {
        let marked = format!("<span class=\"kami-terminal-comment\">{comment}</span>");
        assert!(html.contains(&marked), "{comment}");
    }
    assert_eq!(
        html.matches("<span class=\"kami-terminal-comment\">")
            .count(),
        3
    );

    let xml = work.docx()?;
    assert!(!xml.contains("KAMI_"));
    let document = Document::parse(&xml)?;
    let cells = window_cells(&document);
    assert_eq!(cells.len(), 2, "제목 줄과 명령 칸");
    let (bar_fill, bar) = cells[0];
    let (window_fill, codes) = cells[1];
    assert_eq!(cell_texts(bar), [WINDOW_TITLE]);
    assert_eq!(cell_texts(codes), [COMMANDS, MORE_COMMANDS]);
    assert!(bar_fill.is_some() && window_fill.is_some());
    assert_ne!(bar_fill, window_fill, "제목 줄과 창 바탕을 구분한다");
    let buttons = bar
        .descendants()
        .filter(|node| node.tag_name().name() == "wsp")
        .count();
    assert_eq!(buttons, 3);
    let first = word(codes, "p").ok_or("코드 문단 없음")?;
    let colors: Vec<_> = first
        .children()
        .filter(|node| node.has_tag_name((W, "r")))
        .map(|run| {
            word(run, "rPr")
                .and_then(|properties| word(properties, "color"))
                .and_then(|color| color.attribute((W, "val")))
        })
        .collect();
    assert_eq!(colors.len(), 5, "줄마다 글 조각 하나");
    assert_eq!(colors[0], colors[3], "주석끼리 같은 색");
    assert_eq!(colors[1], colors[4], "명령끼리 같은 색");
    assert_ne!(colors[0], colors[1]);
    Ok(())
}

#[test]
fn terminal_title_is_optional() -> Result<()> {
    let work = Workspace::new("제목 없음")?;
    work.declare(&json!(["점검 안내", {"code": "ls"}, "본문."]))?;
    assert_ready(&work.build(&format!("{}\n\n본문.", window("", &fence("ls"))))?);
    assert!(!work.html()?.contains("<p class=\"kami-terminal-title\">"));
    let xml = work.docx()?;
    let document = Document::parse(&xml)?;
    let texts: Vec<_> = window_cells(&document)
        .into_iter()
        .flat_map(|(_, cell)| cell_texts(cell))
        .collect();
    assert_eq!(texts, ["", "ls"]);
    Ok(())
}

#[test]
fn documents_without_the_blocks_carry_nothing_new() -> Result<()> {
    let work = Workspace::new("안 씀")?;
    work.build(&format!("본문.\n\n{}", fence("# 주석\nls")))?;
    let html = work.html()?;
    assert!(!html.contains("kami-terminal") && !html.contains("kami-before-toc"));
    let xml = work.docx()?;
    assert!(!xml.contains("KamiTerminal"));
    assert!(!xml.contains("pageBreakBefore"));
    Ok(())
}

fn facts_check(build: &Value) -> Option<&Value> {
    build["deliver"]["checks"]
        .as_array()?
        .iter()
        .find(|check| check["check"] == "source facts")
}

/// 넷째 단계 제목, 안쪽 목록, 문단이 든 항목, Pandoc이 숨은 문자를 붙이는 화살표가 든 원고.
const NESTED: &str = "## 절\n\n#### 넷째 제목\n\n가 ↔ 나\n\n- 바깥 항목:\n    - 안쪽 하나\n    - 안쪽 둘\n- 다음 항목\n\n1. 첫 문단\n\n    둘째 문단\n\n2. 끝 항목";

fn nested_text() -> Vec<&'static str> {
    vec![
        "점검 안내",
        "절",
        "넷째 제목",
        "가 ↔ 나",
        "바깥 항목:",
        "안쪽 하나",
        "안쪽 둘",
        "다음 항목",
        "첫 문단",
        "둘째 문단",
        "끝 항목",
    ]
}

#[test]
fn facts_read_deep_headings_nested_lists_and_arrows_once() -> Result<()> {
    let plain = Workspace::new("nested")?;
    plain.declare(&json!(nested_text()))?;
    assert_ready(&plain.build(NESTED)?);

    // 코드가 있으면 다른 경로로 대조한다.
    let rich = Workspace::new("nested-code")?;
    let mut text: Vec<Value> = nested_text().into_iter().map(Value::from).collect();
    text.push(json!({"code": "ls"}));
    rich.declare(&json!(text))?;
    assert_ready(&rich.build(&format!("{NESTED}\n\n{}", fence("ls")))?);

    let missing = Workspace::new("nested-missing")?;
    let text: Vec<&str> = nested_text()
        .into_iter()
        .filter(|line| *line != "안쪽 둘")
        .collect();
    missing.declare(&json!(text))?;
    assert_eq!(
        facts_check(&missing.build(NESTED)?).ok_or("no facts check")?["status"],
        "ERROR"
    );
    Ok(())
}

#[test]
fn blank_cells_pass_only_where_they_are_declared() -> Result<()> {
    let body = "| 항목 | 결과 ↔ 기준 | 서명 |\n|---|---|---|\n| 전원 | 3 | |\n| | | |";
    let tables = json!({"t1": [["항목", "결과 ↔ 기준", "서명"], ["전원", "3", ""], ["", "", ""]]});
    let right = json!({"t1": [[1, 2], [2, 0], [2, 1], [2, 2]]});
    let text = json!(["점검 안내"]);
    let declared = Workspace::new("blank")?;
    declared.declare_tables(&text, &tables, &right)?;
    assert_ready(&declared.build(body)?);

    for (name, blank, body) in [
        ("undeclared", json!({}), body),
        ("one-missing", json!({"t1": [[1, 2], [2, 0], [2, 1]]}), body),
        (
            "not-blank",
            json!({"t1": [[1, 1], [1, 2], [2, 0], [2, 1], [2, 2]]}),
            body,
        ),
        ("unknown-table", json!({"t1": right["t1"], "t9": []}), body),
        // 비었다고 적은 칸에 글이 있으면 거절한다.
        (
            "filled",
            right.clone(),
            "| 항목 | 결과 ↔ 기준 | 서명 |\n|---|---|---|\n| 전원 | 3 | 홍 |\n| | | |",
        ),
    ] {
        let work = Workspace::new(name)?;
        work.declare_tables(&text, &tables, &blank)?;
        let build = work.build(body)?;
        assert_eq!(
            facts_check(&build).ok_or("no facts check")?["status"],
            "ERROR",
            "{name}"
        );
    }

    // 보이지 않는 문자만 든 칸도 빈칸이다.
    let hidden = json!({"t1": [["항목", "서명"], ["전원", "\u{fe0e}"]]});
    let work = Workspace::new("hidden-only")?;
    work.declare_tables(&text, &hidden, &json!({}))?;
    let build = work.build("| 항목 | 서명 |\n|---|---|\n| 전원 | |")?;
    assert_eq!(
        facts_check(&build).ok_or("no facts check")?["status"],
        "ERROR"
    );
    Ok(())
}

/// 표마다 배치 방식, 표 너비, 열 너비, 행마다의 칸 너비를 돌려준다.
type Layout = (Option<String>, Option<i64>, Vec<i64>, Vec<Vec<Option<i64>>>);

fn table_layouts(xml: &str) -> Result<Vec<Layout>> {
    let document = Document::parse(xml)?;
    let number = |node: Node<'_, '_>| node.attribute((W, "w")).and_then(|w| w.parse().ok());
    let rows = |table: Node<'_, '_>, name: &str| -> Vec<Vec<Option<i64>>> {
        table
            .children()
            .filter(|node| node.has_tag_name((W, name)))
            .map(|row| {
                row.children()
                    .filter(|node| node.has_tag_name((W, "tc")))
                    .map(|cell| word(word(cell, "tcPr")?, "tcW").and_then(number))
                    .collect()
            })
            .collect()
    };
    Ok(document
        .descendants()
        .filter(|node| node.has_tag_name((W, "tbl")))
        .map(|table| {
            let properties = word(table, "tblPr");
            let layout = properties
                .and_then(|p| word(p, "tblLayout"))
                .and_then(|l| l.attribute((W, "type")))
                .map(str::to_owned);
            let width = properties
                .and_then(|p| word(p, "tblW"))
                .filter(|w| w.attribute((W, "type")) == Some("dxa"))
                .and_then(number);
            let grid = word(table, "tblGrid")
                .into_iter()
                .flat_map(|grid| grid.children())
                .filter_map(number)
                .collect();
            (layout, width, grid, rows(table, "tr"))
        })
        .collect())
}

#[test]
fn fixed_columns_keep_the_ratio_in_word_and_leave_other_tables_alone() -> Result<()> {
    let work = Workspace::new("fixed-columns")?;
    let row = json!([
        ["#", "항목", "방법", "결과"],
        ["1", "전원", "표시등을 본다", ""]
    ]);
    work.declare_tables(
        &json!(["점검 안내", "앞 글.", "뒤 글."]),
        &json!({"t1": row, "t2": row}),
        &json!({"t1": [[1, 3]], "t2": [[1, 3]]}),
    )?;
    let build = work.build(&format!("앞 글.\n\n{}\n\n뒤 글.\n\n{WIDE}", fixed(WIDE)))?;
    assert_ready(&build);
    assert_eq!(build["docx"]["tables"], 2);

    let xml = work.docx()?;
    assert!(!xml.contains("KAMI_"));
    let layouts = table_layouts(&xml)?;
    let (layout, width, grid, rows) = &layouts[0];
    assert_eq!(layout.as_deref(), Some("fixed"));
    // A4 본문 너비 166mm.
    let body = 9411;
    assert!(width.is_some_and(|w| (w - body).abs() <= 1), "{width:?}");
    assert!((grid.iter().sum::<i64>() - body).abs() <= 4, "{grid:?}");
    let total: i64 = 3 + 20 + 30 + 20;
    for (actual, ratio) in grid.iter().zip([3, 20, 30, 20]) {
        assert!((actual - body * ratio / total).abs() <= 60, "{grid:?}");
    }
    let cells: Vec<_> = grid.iter().copied().map(Some).collect();
    assert_eq!(rows, &vec![cells; 2]);

    let (layout, _, _, rows) = &layouts[1];
    assert_ne!(layout.as_deref(), Some("fixed"));
    assert!(rows.iter().flatten().all(Option::is_none), "{rows:?}");
    Ok(())
}

/// 표마다 화면의 열 너비를 백분율로 돌려준다. SVG 표와 HTML 표를 함께 읽는다.
fn screen_columns(html: &str) -> Result<Vec<Vec<f64>>> {
    let mut tables = Vec::new();
    let mut rest = html;
    loop {
        let svg = rest.find("class=\"kami-grid\"");
        let table = rest.find("<colgroup>");
        let Some(at) = svg.into_iter().chain(table).min() else {
            return Ok(tables);
        };
        rest = &rest[at..];
        let widths = if table == Some(at) {
            let (columns, _) = rest.split_once("</colgroup>").ok_or("no colgroup end")?;
            columns
                .split("width: ")
                .skip(1)
                .map(|part| Ok(part.split('%').next().ok_or("no width")?.parse()?))
                .collect::<Result<Vec<f64>>>()?
        } else {
            let (row, _) = rest.split_once("<path").ok_or("no header row")?;
            let edges = row
                .split("data-right=\"")
                .skip(1)
                .map(|part| Ok(part.split('"').next().ok_or("no edge")?.parse()?))
                .collect::<Result<Vec<f64>>>()?;
            let total = *edges.last().ok_or("no columns")?;
            let mut left = 0.0;
            edges
                .iter()
                .map(|edge| {
                    let width = (edge - left) * 100.0 / total;
                    left = *edge;
                    width
                })
                .collect()
        };
        tables.push(widths);
        rest = &rest[1..];
    }
}

/// 170×40px인 검은 PNG.
const PICTURE: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\xaa\x00\x00\x00(\x01\x00\x00\x00\x00Fu\x5c\xfc\x00\x00\x00\x11IDATx\xdac`\x18\x05\xa3`\x14\x0c6\x00\x00\x03\x98\x00\x01x\xc4Z\xc5\x00\x00\x00\x00IEND\xaeB`\x82";

const LONG_ANSWER: &str =
    "기준 방식과 견주어 동시 접속은 18.4% 늘고 1인 속도는 1.2% 줄어 최소 기준을 충족한다";

fn close(left: &[f64], right: &[f64], tolerance: f64) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| (a - b).abs() <= tolerance)
}

#[test]
fn html_tables_share_columns_by_content_like_svg_tables() -> Result<()> {
    let work = Workspace::new("html-columns")?;
    let table = |answer: &str| format!("| # | 답 |\n|---|---|\n| 1 | {answer} |");
    let body = [
        table(LONG_ANSWER),
        table(&LONG_ANSWER.replace("18.4%", "**18.4%**")),
        table(&LONG_ANSWER.replace("기준 방식", "[기준 방식](https://example.com/a)")),
    ]
    .join("\n\n가운데 글.\n\n");
    let build = work.build(&body)?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    let columns = screen_columns(&html)?;
    assert_eq!(columns.len(), 3, "{columns:?}");
    assert!(columns[0][0] < 15.0, "{columns:?}");
    for other in &columns[1..] {
        assert!(close(&columns[0], other, 3.0), "{columns:?}");
    }
    // 강조나 링크를 빼라는 경고를 내지 않는다.
    let check = build["deliver"]["checks"]
        .as_array()
        .ok_or("no checks")?
        .iter()
        .find(|check| check["check"] == "table_svg_coverage")
        .ok_or("no table check")?;
    assert_eq!(check["status"], "OK");
    assert!(
        check["detail"]
            .as_str()
            .is_some_and(|detail| detail.starts_with("HTML 표로 렌더한 표 2개"))
    );
    Ok(())
}

#[test]
fn formulas_and_pictures_get_the_width_they_need() -> Result<()> {
    let work = Workspace::new("pictures")?;
    fs::write(work.0.join("picture.png"), PICTURE)?;
    let formula = r"$L = \sum_{i=1}^{N} (y_i - \hat y_i)^2 + \lambda \lVert w \rVert_2^2$";
    let rows = |middle: &str| {
        format!(
            "| 이름 | 값 | 설명 |\n|---|---|---|\n| 손실 | {middle} | {LONG_ANSWER}. {LONG_ANSWER} |"
        )
    };
    work.build(&format!(
        "{}\n\n글.\n\n{}",
        rows(formula),
        rows("![가](picture.png)")
    ))?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    let columns = screen_columns(&html)?;
    let formula_em: f64 = html
        .split("<svg style=\"display:block")
        .nth(1)
        .and_then(|svg| svg.split(" width=\"").nth(1))
        .and_then(|width| width.split("em").next())
        .ok_or("no formula")?
        .parse()?;
    // 본문 너비 166mm, 글자 9.5pt, 가운데 열의 좌우 여백 16pt.
    let body = 166.0 * 72.0 / 25.4;
    assert!(
        columns[0][1] * body / 100.0 >= formula_em * 9.5 + 15.9,
        "{columns:?}"
    );
    // 그림은 170px(127.5pt)이다.
    assert!(columns[1][1] * body / 100.0 >= 127.5 + 15.9, "{columns:?}");
    // 수식의 SVG 속성을 다시 쓰지 않는다.
    assert!(html.contains("viewBox=") && !html.contains("viewbox="));
    Ok(())
}

#[test]
fn a_table_with_an_uncertain_or_too_wide_picture_keeps_the_browser_widths() -> Result<()> {
    let work = Workspace::new("odd-pictures")?;
    fs::write(work.0.join("picture.png"), PICTURE)?;
    fs::write(
        work.0.join("svg.png"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"/>"#,
    )?;
    let wide = format!("${}$", "a + b + ".repeat(13) + "c");
    let tables = [
        "![가](svg.png)",
        "![가](data:image/png;base64,iVBORw0KGgo=)",
        "![가](picture.png){width=100px}",
        "![가](picture.png){height=1cm}",
        &wide,
    ]
    .map(|cell| {
        format!("| 그림 | 설명 |\n|---|---|\n| {cell} | 여기서 $x$는 입력이다. {LONG_ANSWER} |")
    });
    work.build(&tables.join("\n\n글.\n\n"))?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    assert_eq!(html.matches("SVG exception").count(), tables.len());
    // 너비가 없거나 똑같으면 브라우저가 전처럼 정한다.
    let measured = screen_columns(&html)?
        .into_iter()
        .filter(|columns| !close(columns, &[50.0, 50.0], 0.5))
        .count();
    assert_eq!(measured, 0);
    Ok(())
}

#[test]
fn hand_written_html_tables_keep_their_widths() -> Result<()> {
    let work = Workspace::new("raw-table")?;
    let raw = |columns: &str, head: &str, cell: &str| {
        format!(
            "<table>{columns}<thead><tr><th{head}>가</th><th>나</th></tr></thead><tbody><tr><td>{cell}</td><td>짧다</td></tr></tbody></table>"
        )
    };
    let columns = "<colgroup><col style=\"width: 20%\" /><col style=\"width: 80%\" /></colgroup>";
    let bold = LONG_ANSWER.replace("18.4%", "<strong>18.4%</strong>");
    let bare = "<col style=\"width:20%\"><col style=\"width:80%\">";
    let on_cell = raw("", " style=\"width: 20%\"", &bold);
    let on_bare = raw(bare, "", &bold);
    work.build(&format!(
        "| 가 | 나 |\n|---|---|\n| 1 | 2 |\n\n글.\n\n{}\n\n글.\n\n{}\n\n글.\n\n{on_cell}\n\n글.\n\n{on_bare}",
        raw(columns, "", &bold),
        raw(columns, "", LONG_ANSWER)
    ))?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    // 첫 표는 마크다운 표다. 그것이 있어야 표 처리를 거친다.
    let columns = screen_columns(&html)?;
    assert_eq!(columns.len(), 3, "{columns:?}");
    for kept in &columns[1..] {
        assert!(close(kept, &[20.0, 80.0], 0.5), "{kept:?}");
    }
    assert_eq!(html.matches("<colgroup>").count(), 1);
    assert!(html.contains("<col style=\"width:20%\">"));
    Ok(())
}

#[test]
fn separator_lengths_set_columns_only_inside_the_fixed_block() -> Result<()> {
    let work = Workspace::new("separators")?;
    let table = |first: usize, second: usize, answer: &str| {
        format!(
            "| # | 답 |\n|{}|{}|\n| 1 | {answer} |",
            "-".repeat(first),
            "-".repeat(second)
        )
    };
    let bold = LONG_ANSWER.replace("18.4%", "**18.4%**");
    let body = [
        table(3, 3, LONG_ANSWER),
        table(60, 20, LONG_ANSWER),
        table(3, 3, &bold),
        table(60, 20, &bold),
        fixed(&table(60, 20, LONG_ANSWER)),
        fixed(&table(60, 20, &bold)),
    ]
    .join("\n\n가운데 글.\n\n");
    work.build(&body)?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    let columns = screen_columns(&html)?;
    assert_eq!(columns.len(), 6, "{columns:?}");
    assert!(close(&columns[0], &columns[1], 0.01), "{columns:?}");
    assert!(close(&columns[2], &columns[3], 0.01), "{columns:?}");
    for kept in &columns[4..] {
        assert!(close(kept, &[75.0, 25.0], 1.0), "{columns:?}");
    }
    Ok(())
}

#[test]
fn long_names_do_not_squeeze_the_column_with_the_most_text() -> Result<()> {
    let work = Workspace::new("long-names")?;
    let rows = |left: &str, right: &str, mark: &str| {
        format!(
            "| 단계 | 앞 | 뒤 | 조치 |\n|---|---|---|---|\n| 5/6 | {left} | {right} | {mark}{LONG_ANSWER}{mark} {LONG_ANSWER} |"
        )
    };
    let name = "example-models/Sample-Name-30B";
    let hash = "3ac58e0f1b2c3d4e5f60718293a4b5c6d7e8f901";
    // 굵은 표시가 없으면 SVG 표, 셀 일부가 굵으면 HTML로 남는 표다.
    work.build(
        &[
            rows(name, name, ""),
            rows(name, name, "**"),
            rows(hash, hash, ""),
            rows(hash, hash, "**"),
        ]
        .join("\n\n글.\n\n"),
    )?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    let tables = screen_columns(&html)?;
    assert_eq!(tables.len(), 4, "{tables:?}");
    for columns in tables {
        assert!(
            columns[3] > columns[1] && columns[3] > columns[2],
            "{columns:?}"
        );
    }
    Ok(())
}

#[test]
fn amounts_and_dates_stay_whole_and_longer_numbers_break_after_a_mark() -> Result<()> {
    let work = Workspace::new("numbers")?;
    work.build(&format!(
        "| 항목 | 금액 | 기간 | 설명 |\n|---|---|---|---|\n| 총액 | 1,234,567,890,123원 | 2026-12-24~2026-12-31 | {LONG_ANSWER}. {LONG_ANSWER}. {LONG_ANSWER} |\n\n글.\n\n| 서버 | 포트 | 설명 |\n|---|---|---|\n| 가 | 8080,8081,8082,8083,8084,8085,8086,8087,8088,8089 | {LONG_ANSWER}. {LONG_ANSWER}. {LONG_ANSWER} |"
    ))?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    for whole in ["1,234,567,890,123원", "2026-12-24~2026-12-31"] {
        assert!(
            html.contains(&format!("white-space:pre\">{whole}<")),
            "{whole}"
        );
    }
    let ports: Vec<&str> = html
        .split("white-space:pre\">")
        .filter_map(|part| part.split('<').next())
        .filter(|line| line.starts_with("80"))
        .collect();
    assert!(ports.len() > 1, "{ports:?}");
    assert!(
        ports[..ports.len() - 1]
            .iter()
            .all(|line| line.ends_with(',')),
        "{ports:?}"
    );
    Ok(())
}

#[test]
fn long_names_break_after_a_mark_and_words_stay_whole() -> Result<()> {
    let work = Workspace::new("words")?;
    let name = "--query-gpu=name,memory.total,memory.used,memory.free,utilization.gpu,temperature.gpu,power.draw,clocks.current.graphics";
    work.build(&format!(
        "| 확인할 항목 | 방식 | 명령 |\n|---|---|---|\n| 가속기 이름과 메모리를 함께 확인하는 항목 | pack-compress | `{name}` |"
    ))?;
    let html = fs::read_to_string(work.0.join("out/report.html"))?;
    let table = &html[html.find("class=\"kami-grid\"").ok_or("no table")?..];
    let table = &table[..table.find("</svg>").ok_or("no table end")?];
    let lines: Vec<&str> = table
        .split("white-space:pre\">")
        .skip(1)
        .filter_map(|part| part.split('<').next())
        .collect();
    assert!(lines.contains(&"pack-compress"), "{lines:?}");
    let first = lines
        .iter()
        .position(|line| line.starts_with("--query"))
        .ok_or("no command")?;
    let pieces: Vec<&str> = lines[first..]
        .iter()
        .copied()
        .take_while(|line| name.contains(line))
        .collect();
    assert_eq!(pieces.concat(), name);
    assert!(pieces.len() > 1, "{pieces:?}");
    for piece in &pieces[..pieces.len() - 1] {
        assert!(piece.ends_with([',', '.', '=', '-', '_']), "{pieces:?}");
    }
    Ok(())
}

/// 본문의 표, 쪽을 나누는 문단, 구역, 그 밖의 문단을 차례대로 적는다.
fn body_shape(xml: &str) -> Result<String> {
    let document = Document::parse(xml)?;
    let body = document
        .descendants()
        .find(|node| node.has_tag_name((W, "body")))
        .ok_or("no body")?;
    let has =
        |node: Node<'_, '_>, name: &str| node.descendants().any(|n| n.has_tag_name((W, name)));
    Ok(body
        .children()
        .filter(Node::is_element)
        .map(|node| match node.tag_name().name() {
            "tbl" => 'T',
            "p" if has(node, "sectPr") => 'S',
            "p" if has(node, "pageBreakBefore") || has(node, "br") => 'B',
            "p" => 'p',
            _ => '.',
        })
        .collect())
}

#[test]
fn fixed_columns_leave_the_breaks_between_tables_as_they_are() -> Result<()> {
    // 7열부터 저절로 가로 쪽이 된다.
    let dashes = "|:--------------".repeat(7);
    let seven =
        format!("| 가 | 나 | 다 | 라 | 마 | 바 | 사 |\n{dashes}|\n| 1 | 2 | 3 | 4 | 5 | 6 | |");
    let before = front("\n앞 글.\n");
    for (index, (marked, plain)) in [
        (
            format!("{0}\n\n{0}", fixed(WIDE)),
            format!("{WIDE}\n\n<!-- -->\n\n{WIDE}"),
        ),
        (
            format!("{}\n\n{WIDE}", fixed(WIDE)),
            format!("{WIDE}\n\n<!-- -->\n\n{WIDE}"),
        ),
        (
            format!("{WIDE}\n\n{}", fixed(WIDE)),
            format!("{WIDE}\n\n<!-- -->\n\n{WIDE}"),
        ),
        (
            format!("{0}\n\n{0}", fixed(&seven)),
            format!("{seven}\n\n<!-- -->\n\n{seven}"),
        ),
        (
            format!("{before}\n\n{}", fixed(&seven)),
            format!("{before}\n\n{seven}"),
        ),
    ]
    .iter()
    .enumerate()
    {
        let mut shapes = Vec::new();
        for (name, body) in [("marked", marked), ("plain", plain)] {
            let work = Workspace::new(&format!("breaks-{name}-{index}"))?;
            work.build(body)?;
            shapes.push(body_shape(&work.docx()?)?);
        }
        assert_eq!(shapes[0], shapes[1], "{marked}");
        assert!(!shapes[0].contains("TT"), "{}", shapes[0]);
    }
    Ok(())
}

#[test]
fn pdf_links_do_not_show_local_folders() -> Result<()> {
    let work = Workspace::new("링크")?;
    let text = "계획서와 상위 문서, 로컬 문서, 윈도 문서, 대문자 문서, 누리집, 전자우편, 본문";
    work.declare(&json!(["점검 안내", "본문", text]))?;
    let build = work.build(
        "# 본문 {#body}\n\n[계획서](docs/plan.md)와 [상위 문서](../notes.md), [로컬 문서](/srv/data.md), \
         [윈도 문서](C:/Users/a/b.md), [대문자 문서](FILE:///srv/c.md), \
         [누리집](https://example.com/a), [전자우편](mailto:a@example.com), [본문](#body)",
    )?;
    assert_ready(&build);
    let links = python(
        "import json,sys,pymupdf\n\
         doc=pymupdf.open(sys.argv[1])\n\
         last=doc[len(doc)-1].get_links()\n\
         print(json.dumps([[l.get('uri') or l.get('file') for l in last\n\
         if l['kind'] not in (pymupdf.LINK_GOTO,pymupdf.LINK_NAMED)],\n\
         sum(l['kind'] in (pymupdf.LINK_GOTO,pymupdf.LINK_NAMED) for l in last)]))",
        &work.output("report.pdf"),
    )?;
    let links: Value = serde_json::from_str(&links)?;
    assert_eq!(
        links,
        json!([["https://example.com/a", "mailto:a@example.com"], 1])
    );
    let pages = work.pdf_pages()?;
    assert!(pages.last().is_some_and(|page| page.contains("계획서")));
    Ok(())
}
