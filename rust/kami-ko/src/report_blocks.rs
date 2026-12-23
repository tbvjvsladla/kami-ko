//! 장문 원고의 전용 블록: 목차 앞 쪽(`kami-before-toc`)과 터미널 창(`kami-terminal`).
//!
//! HTML에 남긴 주석을 [`office_markers`]가 표지 문단으로 바꾸고, `scripts/docx_report_blocks.py`가
//! 그 문단을 Word의 쪽 나눔과 창으로 바꾼다.
use crate::{Result, esc};
use serde_json::{Value, json};

const BEFORE_TOC: &str = "kami-before-toc";
const TERMINAL: &str = "kami-terminal";
const BEFORE_TOC_START: &str = "<!--kami-before-toc-start-->";
const BEFORE_TOC_END: &str = "<!--kami-before-toc-end-->";
const TERMINAL_START: &str = "<!--kami-terminal-start-->";
const TERMINAL_END: &str = "<!--kami-terminal-end-->";
/// 창이 아니라 그림으로 바뀌는 코드 블록의 종류.
const PICTURE_CODE: [&str; 2] = ["kami-visual", "mermaid"];

const BEFORE_TOC_CSS: &str = ".kami-before-toc{break-before:page;break-after:page}.kami-before-toc>:first-child{margin-top:0}";
/// Word 창의 색은 `scripts/docx_report_blocks.py`에 있다. 기본색을 바꾸면 함께 바꾼다.
const TERMINAL_CSS: &str = ":root{--kami-terminal-bg:#141413;--kami-terminal-bar:#3d3d3a;--kami-terminal-text:#faf9f5;--kami-terminal-comment:#b8b7b0}\
.kami-terminal{background:var(--kami-terminal-bg);border-radius:6pt;margin:10pt 0;break-inside:avoid;print-color-adjust:exact}\
.kami-terminal-bar{display:flex;align-items:center;min-height:20pt;padding:4pt 12pt;background:var(--kami-terminal-bar);border-radius:6pt 6pt 0 0}\
.kami-terminal-buttons{flex:none;margin-right:10pt;line-height:0}\
.kami-terminal-buttons i{display:inline-block;width:7pt;height:7pt;margin-right:4pt;border-radius:50%;background:#6b6a64}\
.kami-terminal-buttons i:first-child{background:#e8e6dc}.kami-terminal-buttons i:nth-child(2){background:#b8b7b0}\
.kami-terminal-title{margin:0;font-size:9pt;line-height:1.35;color:var(--kami-terminal-text)}\
.kami-terminal pre{margin:0;padding:9pt 12pt;background:transparent;border-radius:0;color:var(--kami-terminal-text)}\
.kami-terminal pre+pre{padding-top:3pt}.kami-terminal code{color:inherit}\
.kami-terminal-comment{color:var(--kami-terminal-comment)}";

fn has_class(node: &Value, class: &str) -> bool {
    node["c"][0][1]
        .as_array()
        .is_some_and(|classes| classes.iter().any(|name| name == class))
}

fn is_div(node: &Value, class: &str) -> bool {
    node["t"] == "Div" && has_class(node, class)
}

/// 깊이와 상관없이 그 클래스의 블록을 센다.
fn count(value: &Value, class: &str) -> usize {
    match value {
        Value::Array(items) => items.iter().map(|item| count(item, class)).sum(),
        Value::Object(fields) => {
            usize::from(is_div(value, class))
                + fields
                    .values()
                    .map(|item| count(item, class))
                    .sum::<usize>()
        }
        _ => 0,
    }
}

/// 본문의 차례에 놓인 터미널 블록을 센다. 목록·인용·표 안은 보지 않는다.
fn count_terminals_in_flow(blocks: &Value) -> usize {
    let Some(blocks) = blocks.as_array() else {
        return 0;
    };
    blocks
        .iter()
        .filter(|block| block["t"] == "Div")
        .map(|block| usize::from(is_div(block, TERMINAL)) + count_terminals_in_flow(&block["c"][1]))
        .sum()
}

/// 원고에서 목차 앞 블록을 꺼낸다.
///
/// # Errors
///
/// 블록이 둘 이상이거나, 다른 블록 안에 있거나, 비어 있을 때.
pub fn take_before_toc(blocks: &mut Value) -> Result<Option<Value>> {
    let total = count(blocks, BEFORE_TOC);
    if total == 0 {
        return Ok(None);
    }
    if total > 1 {
        return Err(format!("{BEFORE_TOC} 블록은 문서에 하나만 둘 수 있습니다: {total}개").into());
    }
    let blocks = blocks.as_array_mut().ok_or("문서 blocks 없음")?;
    let Some(index) = blocks.iter().position(|block| is_div(block, BEFORE_TOC)) else {
        return Err(format!(
            "{BEFORE_TOC} 블록은 본문 최상위에만 둘 수 있습니다. 목록·인용·다른 블록 밖으로 옮기세요"
        )
        .into());
    };
    let mut block = blocks.remove(index);
    let content = block["c"][1]
        .as_array_mut()
        .filter(|content| !content.is_empty())
        .ok_or_else(|| format!("{BEFORE_TOC} 블록이 비어 있습니다"))?;
    for item in content.iter_mut().filter(|item| item["t"] == "Plain") {
        // 빈 줄 없이 쓴 문단은 HTML에서 `<p>`가 되지 않아 원자료 대조에서 빠진다.
        item["t"] = json!("Para");
    }
    Ok(Some(block))
}

/// 맨 앞에 옮겨 놓은 목차 앞 블록의 끝을 표시한다. [`split_before_toc`]가 이 자리에서 나눈다.
pub fn mark_before_toc(blocks: &mut Value) -> Result<()> {
    let blocks = blocks.as_array_mut().ok_or("문서 blocks 없음")?;
    blocks.insert(1, json!({"t":"RawBlock","c":["html",BEFORE_TOC_END]}));
    blocks.insert(0, json!({"t":"RawBlock","c":["html",BEFORE_TOC_START]}));
    Ok(())
}

/// 본문 HTML을 목차 앞과 뒤로 나눈다. 블록이 없으면 앞은 빈 글이다.
pub fn split_before_toc(fragment: &str) -> (&str, &str) {
    fragment.find(BEFORE_TOC_END).map_or(("", fragment), |at| {
        fragment.split_at(at + BEFORE_TOC_END.len())
    })
}

/// 목차 앞 쪽에 가로 쪽이 섞이면 한 쪽이 되지 못한다. 넓은 표가 저절로 가로가 된 경우도 거절한다.
pub fn check_before_toc(office_source: &str) -> Result<()> {
    let (front, _) = split_before_toc(office_source);
    if front.contains("<!--kami-landscape-start-->") {
        return Err(format!(
            "{BEFORE_TOC} 블록에는 가로 쪽을 넣을 수 없습니다. 가로 블록·가로 시각자료·7열 이상의 표를 본문으로 옮기세요"
        )
        .into());
    }
    Ok(())
}

/// 터미널 블록이 창을 그릴 수 있는 자리에 있는지 확인한다.
pub fn check_terminals(blocks: &Value) -> Result<()> {
    if count(blocks, TERMINAL) != count_terminals_in_flow(blocks) {
        return Err(format!(
            "{TERMINAL} 블록은 목록·인용·표 안에 둘 수 없습니다. 본문으로 옮기세요"
        )
        .into());
    }
    Ok(())
}

pub fn is_terminal(node: &Value) -> bool {
    is_div(node, TERMINAL)
}

/// 터미널 블록을 창 모양의 HTML로 바꾼다. 명령에 글자를 더하지 않는다.
///
/// # Errors
///
/// 블록에 코드 블록이 아닌 것이 있거나 코드 블록이 없을 때.
pub fn terminal_html(node: &Value) -> Result<String> {
    let attributes = &node["c"][0];
    let title = attributes[2]
        .as_array()
        .and_then(|pairs| pairs.iter().find(|pair| pair[0] == "title"))
        .and_then(|pair| pair[1].as_str())
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(|title| format!("<p class=\"kami-terminal-title\">{}</p>", esc(title)))
        .unwrap_or_default();
    let id = attributes[0]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(|id| format!(" id=\"{}\"", esc(id)))
        .unwrap_or_default();
    let classes: Vec<&str> = attributes[1]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut codes = String::new();
    for block in node["c"][1].as_array().ok_or("Pandoc Div 구조 오류")? {
        if block["t"] != "CodeBlock" || PICTURE_CODE.iter().any(|kind| has_class(block, kind)) {
            return Err(format!(
                "{TERMINAL} 블록에는 명령을 적은 코드 블록만 넣을 수 있습니다. 설명은 블록 밖에 쓰세요"
            )
            .into());
        }
        let code = block["c"][1].as_str().ok_or("Pandoc CodeBlock 구조 오류")?;
        if code.trim().is_empty() {
            return Err(format!("{TERMINAL} 블록에 빈 코드 블록이 있습니다").into());
        }
        codes.push_str(&format!("<pre><code>{}</code></pre>", mark_comments(code)));
    }
    if codes.is_empty() {
        return Err(format!("{TERMINAL} 블록에 코드 블록이 없습니다").into());
    }
    Ok(format!(
        "{TERMINAL_START}<div{id} class=\"{}\"><div class=\"kami-terminal-bar\"><span class=\"kami-terminal-buttons\" aria-hidden=\"true\"><i></i><i></i><i></i></span>{title}</div>{codes}</div>{TERMINAL_END}",
        esc(&classes.join(" "))
    ))
}

fn mark_comments(code: &str) -> String {
    let lines: Vec<String> = code
        .split('\n')
        .map(|line| {
            if line.trim_start().starts_with('#') {
                format!("<span class=\"kami-terminal-comment\">{}</span>", esc(line))
            } else {
                esc(line)
            }
        })
        .collect();
    lines.join("\n")
}

/// 문서가 쓴 블록의 CSS만 돌려준다. 쓰지 않은 문서의 결과는 달라지지 않는다.
pub fn css(fragment: &str) -> String {
    let mut css = String::new();
    if fragment.contains(BEFORE_TOC_START) {
        css.push_str(BEFORE_TOC_CSS);
    }
    if fragment.contains(TERMINAL_START) {
        css.push_str(TERMINAL_CSS);
    }
    css
}

/// Pandoc이 HTML 주석을 버리므로 DOCX로 바꿀 때는 자리를 문단으로 표시한다.
pub fn office_markers(html: &str) -> String {
    html.replace(BEFORE_TOC_START, "<p>KAMI_BEFORE_TOC_BEGIN</p>")
        .replace(BEFORE_TOC_END, "<p>KAMI_BEFORE_TOC_END</p>")
        .replace(TERMINAL_START, "<p>KAMI_TERMINAL_BEGIN</p>")
        .replace(TERMINAL_END, "<p>KAMI_TERMINAL_END</p>")
}

/// 목차를 뺀 DOCX용 HTML에서 목차 앞 쪽을 `<main>` 안으로 옮긴다. Pandoc은 `<main>` 밖의 글을 버린다.
pub fn join_before_toc(docx_html: &str) -> String {
    docx_html
        .replacen(
            "<p>KAMI_BEFORE_TOC_BEGIN</p>",
            "<main><p>KAMI_BEFORE_TOC_BEGIN</p>",
            1,
        )
        .replacen(
            "<p>KAMI_BEFORE_TOC_END</p><main>",
            "<p>KAMI_BEFORE_TOC_END</p>",
            1,
        )
}
