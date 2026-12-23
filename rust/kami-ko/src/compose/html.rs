//! 완성된 HTML에서 넣을 그림과 허용하지 않는 외부 참조를 찾는다.
//!
//! 원문의 바이트를 그대로 두고 필요한 자리만 바꾸기 위해 HTML을 다시 직렬화하지 않는다.
use crate::Result;
use std::ops::Range;

/// 안의 글을 태그로 읽지 않는 요소.
const RAW_TEXT: &[&str] = &["style", "script", "textarea", "title"];
/// `url()`을 담을 수 있는 속성.
const CSS_ATTRIBUTES: &[&str] = &["style", "fill", "stroke", "filter", "mask", "clip-path"];

/// 파일로 가리킨 `<img src>` 하나.
#[derive(Debug, PartialEq, Eq)]
pub struct ImageRef {
    /// 원문에서 속성값이 놓인 자리(따옴표 제외).
    pub value: Range<usize>,
    /// HTML 파일의 폴더를 기준으로 한 경로.
    pub path: String,
}

/// 결과 HTML을 만드는 데 필요한 원문의 자리.
#[derive(Debug)]
pub struct Page {
    pub images: Vec<ImageRef>,
    /// `section.slide`의 수.
    pub slides: usize,
    /// `<main>` 안에 `<pre>`가 있는지.
    pub pre_in_main: bool,
    /// `</head>`가 시작하는 자리.
    pub head_end: usize,
}

struct Attribute {
    name: String,
    value: Range<usize>,
}

struct Tag {
    start: usize,
    end: usize,
    closing: bool,
    name: String,
    attributes: Vec<Attribute>,
}

fn find(raw: &str, from: usize, matches: impl Fn(u8) -> bool) -> usize {
    raw.as_bytes()[from..]
        .iter()
        .position(|b| matches(*b))
        .map_or(raw.len(), |offset| from + offset)
}

/// `start`의 `<`에서 시작하는 태그를 읽는다. 태그가 아니면 `None`이다.
fn read_tag(raw: &str, start: usize) -> Option<Tag> {
    let bytes = raw.as_bytes();
    let closing = bytes.get(start + 1) == Some(&b'/');
    let name_start = start + 1 + usize::from(closing);
    if !bytes.get(name_start)?.is_ascii_alphabetic() {
        return None;
    }
    let mut at = find(raw, name_start, |b| {
        b.is_ascii_whitespace() || matches!(b, b'/' | b'>')
    });
    let name = raw[name_start..at].to_ascii_lowercase();
    let mut attributes = Vec::new();
    loop {
        at = find(raw, at, |b| !b.is_ascii_whitespace() && b != b'/');
        if *bytes.get(at)? == b'>' {
            break;
        }
        let name_start = at;
        // `=`로 시작하는 이름도 한 글자는 읽어야 앞으로 나아간다.
        at = find(raw, at + 1, |b| {
            b.is_ascii_whitespace() || matches!(b, b'/' | b'>' | b'=')
        });
        let name = raw[name_start..at].to_ascii_lowercase();
        let equals = find(raw, at, |b| !b.is_ascii_whitespace());
        let mut value = at..at;
        if bytes.get(equals) == Some(&b'=') {
            let open = find(raw, equals + 1, |b| !b.is_ascii_whitespace());
            let quote = *bytes.get(open)?;
            if matches!(quote, b'"' | b'\'') {
                value = open + 1..find(raw, open + 1, |b| b == quote);
                at = value.end + 1;
            } else {
                value = open..find(raw, open, |b| b.is_ascii_whitespace() || b == b'>');
                at = value.end;
            }
            if at > raw.len() {
                return None;
            }
        }
        attributes.push(Attribute { name, value });
    }
    Some(Tag {
        start,
        end: at + 1,
        closing,
        name,
        attributes,
    })
}

/// 속성값의 기본 문자 참조를 푼다.
fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// 파일 안에서 끝나는 참조(`data:`, `#id`)인지 본다.
fn is_embedded(reference: &str) -> bool {
    reference.starts_with('#') || starts_with_ignore_case(reference, "data:")
}

/// `http:`나 `C:`처럼 앞에 붙은 이름, 또는 루트에서 시작하는 경로인지 본다.
fn is_absolute(reference: &str) -> bool {
    let scheme = reference.split(['/', '\\', '?', '#']).next();
    reference.starts_with(['/', '\\']) || scheme.is_some_and(|head| head.contains(':'))
}

fn outside<T>(what: &str) -> Result<T> {
    Err(format!("HTML에 외부 참조를 둘 수 없습니다: {what}").into())
}

/// `url(` 바로 뒤에서 시작하는 값과 그 값이 끝나는 자리를 돌려준다.
fn css_url(css: &str) -> (&str, usize) {
    let start = find(css, 0, |b| !b.is_ascii_whitespace());
    let Some(quote @ (b'"' | b'\'')) = css.as_bytes().get(start).copied() else {
        let end = find(css, start, |b| b == b')');
        return (css[start..end].trim_end(), end);
    };
    let mut end = start + 1;
    while let Some(byte) = css.as_bytes().get(end).filter(|byte| **byte != quote) {
        // 역슬래시 다음 글자는 따옴표라도 값의 일부다.
        end += 1 + usize::from(*byte == b'\\');
    }
    let end = end.min(css.len());
    (css[start + 1..end].trim(), end)
}

/// `data:` 그림 안의 `url()`을 읽도록 CSS의 역슬래시와 `"`, `'`, `#`, 괄호의 퍼센트 인코딩을 푼다.
///
/// base64로 넣은 그림은 풀지 않는다.
fn decode_data(uri: &str) -> String {
    uri.replace('\\', "")
        .replace("%22", "\"")
        .replace("%27", "'")
        .replace("%23", "#")
        .replace("%28", "(")
        .replace("%29", ")")
}

fn check_css(css: &str) -> Result<()> {
    let mut plain = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        plain.push_str(&rest[..open]);
        rest = rest[open + 2..]
            .split_once("*/")
            .map_or("", |(_, tail)| tail);
    }
    plain.push_str(rest);
    let lower = plain.to_ascii_lowercase();
    if lower.contains("@import") {
        return outside("CSS @import");
    }
    let mut cursor = 0;
    while let Some(offset) = lower[cursor..].find("url(") {
        let start = cursor + offset + "url(".len();
        let (target, length) = css_url(&plain[start..]);
        cursor = start + length;
        if !is_embedded(target) {
            return outside(&format!("CSS url({target})"));
        }
        if starts_with_ignore_case(target, "data:") {
            check_css(&decode_data(target))?;
        }
    }
    Ok(())
}

/// 외부 참조를 거절하고, 넣어야 할 그림이면 돌려준다.
fn check_attribute(raw: &str, tag: &Tag, attribute: &Attribute) -> Result<Option<ImageRef>> {
    let value = unescape(&raw[attribute.value.clone()]);
    let value = value.trim();
    let shown = || format!("<{} {}=\"{value}\">", tag.name, attribute.name);
    match (tag.name.as_str(), attribute.name.as_str()) {
        ("img", "src") if is_embedded(value) => {}
        ("img", "src") if value.is_empty() || is_absolute(value) => return outside(&shown()),
        ("img", "src") => {
            return Ok(Some(ImageRef {
                value: attribute.value.clone(),
                path: value.to_owned(),
            }));
        }
        ("a" | "area", "href") => {}
        ("script", "src") | (_, "srcset") => return outside(&shown()),
        (_, "src" | "href" | "xlink:href" | "poster" | "background") | ("object", "data")
            if !is_embedded(value) =>
        {
            return outside(&shown());
        }
        (_, name) if CSS_ATTRIBUTES.contains(&name) => check_css(value)?,
        _ => {}
    }
    Ok(None)
}

fn is_slide(raw: &str, tag: &Tag) -> bool {
    tag.name == "section"
        && tag.attributes.iter().any(|a| {
            a.name == "class"
                && raw[a.value.clone()]
                    .split_ascii_whitespace()
                    .any(|class| class == "slide")
        })
}

impl Page {
    /// HTML 원문을 훑는다. 외부 참조가 있거나 `</head>`가 없으면 오류다.
    pub fn scan(raw: &str) -> Result<Self> {
        let mut images = Vec::new();
        let mut slides = 0;
        let mut pre_in_main = false;
        let mut in_main = false;
        let mut head_end = None;
        let mut cursor = 0;
        while let Some(offset) = raw[cursor..].find('<') {
            let start = cursor + offset;
            if raw[start..].starts_with("<!--") {
                cursor = raw[start..]
                    .find("-->")
                    .map_or(raw.len(), |close| start + close + 3);
                continue;
            }
            let Some(tag) = read_tag(raw, start) else {
                cursor = start + 1;
                continue;
            };
            cursor = tag.end;
            if tag.name == "main" {
                in_main = !tag.closing;
            }
            if tag.closing {
                if tag.name == "head" && head_end.is_none() {
                    head_end = Some(tag.start);
                }
                continue;
            }
            slides += usize::from(is_slide(raw, &tag));
            pre_in_main |= in_main && tag.name == "pre";
            for attribute in &tag.attributes {
                images.extend(check_attribute(raw, &tag, attribute)?);
            }
            if RAW_TEXT.contains(&tag.name.as_str()) {
                let close = format!("</{}", tag.name);
                let end = raw[cursor..]
                    .match_indices("</")
                    .map(|(at, _)| cursor + at)
                    .find(|at| starts_with_ignore_case(&raw[*at..], &close))
                    .unwrap_or(raw.len());
                if tag.name == "style" {
                    check_css(&raw[cursor..end])?;
                }
                cursor = end;
            }
        }
        Ok(Self {
            images,
            slides,
            pre_in_main,
            head_end: head_end.ok_or("HTML에 </head>가 없습니다")?,
        })
    }

    /// 그림 자리에 `uris`를 차례로 넣고 머리 끝에 `head`를 더한 사본을 만든다.
    pub fn assemble(&self, raw: &str, head: &str, uris: &[String]) -> String {
        let mut edits: Vec<(Range<usize>, &str)> = self
            .images
            .iter()
            .zip(uris)
            .map(|(image, uri)| (image.value.clone(), uri.as_str()))
            .collect();
        edits.push((self.head_end..self.head_end, head));
        edits.sort_by_key(|(range, _)| range.start);
        let mut out = String::new();
        let mut cursor = 0;
        for (range, text) in edits {
            out.push_str(&raw[cursor..range.start]);
            out.push_str(text);
            cursor = range.end;
        }
        out.push_str(&raw[cursor..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(body: &str) -> Result<Page> {
        Page::scan(&format!("<head></head>{body}"))
    }

    #[test]
    fn only_image_values_and_the_head_end_change() -> Result<()> {
        let raw = "<HEAD><title>a<img src=x></title></HEAD><!--<img src=\"c\">--><IMG alt='>' src='가 &amp; 나.png'><img src=b.png><section class=\"slide wide\">1 < 2</section>";
        let page = Page::scan(raw)?;
        let paths: Vec<&str> = page.images.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(paths, ["가 & 나.png", "b.png"]);
        assert_eq!(page.slides, 1);
        assert_eq!(
            page.assemble(raw, "<style></style>", &["data:1".into(), "data:2".into()]),
            "<HEAD><title>a<img src=x></title><style></style></HEAD><!--<img src=\"c\">--><IMG alt='>' src='data:1'><img src=data:2><section class=\"slide wide\">1 < 2</section>"
        );
        Ok(())
    }

    #[test]
    fn references_that_stay_inside_the_file_are_allowed() -> Result<()> {
        scan("<a href=\"https://example.com\">글</a><img src=\"data:image/png;base64,AA\">")?;
        scan("<svg><use href=\"#a\"/><path fill=\"url(#b)\"/></svg>")?;
        scan(
            "<style>/* @import url(x.css) */ p{background:url( 'data:image/png;base64,AA' )}</style>",
        )?;
        scan(
            "<style>p{background:url(\"data:image/svg+xml,%3Csvg%3E%3Crect fill='url(%23g)' mask='url(#m)'/%3E%3C/svg%3E\")}</style>",
        )?;
        Ok(())
    }

    #[test]
    fn references_that_leave_the_file_are_rejected() {
        for body in [
            "<img src=\"//example.com/a.png\">",
            "<img src=\"/etc/a.png\">",
            "<img src=\"C:\\a.png\">",
            "<img src=\"\">",
            "<img src=\"data:image/png;base64,AA\" srcset=\"b.png 2x\">",
            "<LINK REL=stylesheet HREF=theme.css>",
            "<iframe src=\"a.html\"></iframe>",
            "<object data=\"a.svg\"></object>",
            "<p style=\"background:URL(&quot;a.png&quot;)\">글</p>",
            "<svg><image xlink:href=\"a.png\"/></svg>",
            "<style>p{background:url(\"data:image/svg+xml,%3Crect fill='url(a.svg%23g)'/%3E\")}</style>",
            "<style>p{background:url(\"data:image/svg+xml,%3Crect fill='url(%23g)'/%3E\"),url(a.png)}</style>",
        ] {
            assert!(scan(body).is_err(), "{body}");
        }
    }
}
