//! PDF 조판에서 한국어 어절이 줄 끝에서 쪼개지지 않게 한다.
//!
//! 브라우저는 `word-break: keep-all`로 어절 단위 줄바꿈을 지키지만 WeasyPrint는
//! 이를 무시하고 어절 안에서 줄을 나눈다("파이프라 / 인을"). 원고에 글자마다
//! 결합 문자나 어절 span을 넣으면 HTML을 읽을 수 없게 되므로, PDF 전용 사본에만
//! 한글이 든 어절의 글자 사이에 U+2060 WORD JOINER를 넣는다. 이 문자는 그려지지
//! 않고 PDF 텍스트 층에도 남지 않아 추출·검색·검사가 같은 단어를 읽는다.
//!
//! 상류 Kami 1.20.0 `scripts/hangul.py`의 외부 동작을 그대로 옮겼다.

/// 그려지지 않는 단어 결합 문자.
pub const JOINER: char = '\u{2060}';
/// 이보다 긴 어절은 좁은 표 칸에서 넘치지 않도록 끊을 수 있게 둔다.
const MAX_WORD_UNITS: usize = 16;

/// 안의 텍스트가 산문이 아니거나 텍스트가 아닌 요소.
const SKIP: &[&str] = &[
    "head", "style", "script", "svg", "math", "pre", "code", "textarea", "title",
];
/// 어절이 이어질 수 있는 인라인 요소. 그 밖의 태그는 어절을 끝낸다.
const INLINE: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "cite", "data", "dfn", "em", "i", "kbd", "mark", "q", "s",
    "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr", "font",
];

fn is_hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

/// Python `str.isspace`와 같은 판정. Rust의 공백 정의에 정보 구분 문자 네 개를 더한다.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1C}'..='\u{1F}').contains(&c)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 문자 참조(`&amp;`, `&#44;`)는 한 단위, 그 밖에는 문자 하나가 한 단위다.
fn units(text: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let len = entity_len(rest).unwrap_or(first.len_utf8());
        result.push(&rest[..len]);
        rest = &rest[len..];
    }
    result
}

fn entity_len(text: &str) -> Option<usize> {
    let body = text.strip_prefix('&')?;
    let body = body.strip_prefix('#').unwrap_or(body);
    let name_len: usize = body
        .chars()
        .take_while(|c| is_word_char(*c))
        .map(char::len_utf8)
        .sum();
    if name_len == 0 || !body[name_len..].starts_with(';') {
        return None;
    }
    Some(text.len() - body.len() + name_len + 1)
}

fn unit_is_space(unit: &str) -> bool {
    let mut chars = unit.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if is_space(c))
}

fn unit_is_hangul(unit: &str) -> bool {
    unit.chars().next().is_some_and(is_hangul)
}

/// 한글 어절 안의 단위 사이를 잇는다. `carry`는 앞 텍스트가 한글 어절 중간에서
/// 끝나 이 텍스트가 그 어절을 이어 간다는 뜻이다. 끝 어절이 열린 채인지도 돌려준다.
fn join_text(text: &str, carry: bool) -> (String, bool) {
    let units = units(text);
    let mut out = String::with_capacity(text.len() * 2);
    let mut i = 0;
    let mut first_word = true;
    let mut tail_open = false;
    while i < units.len() {
        if unit_is_space(units[i]) {
            out.push_str(units[i]);
            i += 1;
            first_word = false;
            continue;
        }
        let end = units[i..]
            .iter()
            .position(|u| unit_is_space(u))
            .map_or(units.len(), |p| i + p);
        let word = &units[i..end];
        let continues = first_word && carry;
        let hangul = word.iter().any(|u| unit_is_hangul(u));
        if (hangul || continues) && word.len() <= MAX_WORD_UNITS {
            if continues {
                out.push(JOINER);
            }
            for (index, unit) in word.iter().enumerate() {
                if index > 0 {
                    out.push(JOINER);
                }
                out.push_str(unit);
            }
        } else {
            word.iter().for_each(|u| out.push_str(u));
        }
        tail_open = end == units.len() && (hangul || continues);
        i = end;
        first_word = false;
    }
    (out, tail_open)
}

fn starts_hangul_word(text: &str) -> bool {
    let word: String = text.chars().take_while(|c| !is_space(*c)).collect();
    word.chars().any(is_hangul)
}

/// HTML을 주석·태그와 텍스트 조각으로 나눈다. 정규식 `(<!--.*?-->|<[^>]+>)`과 같다.
fn tokens(html: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut text_start = 0;
    let mut cursor = 0;
    while let Some(offset) = html[cursor..].find('<') {
        let start = cursor + offset;
        let rest = &html[start..];
        let end = if let Some(close) = rest.strip_prefix("<!--").and_then(|body| body.find("-->")) {
            Some(start + 4 + close + 3)
        } else {
            rest[1..]
                .find('>')
                .filter(|p| *p > 0)
                .map(|p| start + 1 + p + 1)
        };
        match end {
            Some(end) => {
                parts.push(&html[text_start..start]);
                parts.push(&html[start..end]);
                text_start = end;
                cursor = end;
            }
            None => cursor = start + 1,
        }
    }
    parts.push(&html[text_start..]);
    parts
}

/// 태그의 (닫기 여부, 소문자 이름). 정규식 `<\s*(/?)\s*([a-zA-Z][\w:-]*)`와 같다.
fn tag_name(tag: &str) -> Option<(bool, String)> {
    let rest = tag.strip_prefix('<')?.trim_start_matches(is_space);
    let (closing, rest) = match rest.strip_prefix('/') {
        Some(rest) => (true, rest.trim_start_matches(is_space)),
        None => (false, rest),
    };
    let first = rest.chars().next().filter(char::is_ascii_alphabetic)?;
    let name: String = std::iter::once(first)
        .chain(
            rest[first.len_utf8()..]
                .chars()
                .take_while(|c| is_word_char(*c) || *c == ':' || *c == '-'),
        )
        .collect();
    Some((closing, name.to_lowercase()))
}

/// 한글이 든 어절의 글자 사이에 [`JOINER`]를 넣은 사본을 돌려준다. 한글이 없으면 그대로다.
pub fn join_hangul_words(html: &str) -> String {
    if !html.chars().any(is_hangul) {
        return html.to_owned();
    }
    let mut skip_stack: Vec<String> = Vec::new();
    // 앞 텍스트가 한글 어절 안에서 끝났다.
    let mut carry = false;
    // 앞 텍스트가 한글 어절이 이어 붙을 수 있는 일반 어절 안에서 끝났다.
    let mut pending_plain = false;
    let mut out = String::with_capacity(html.len() * 2);
    for part in tokens(html) {
        if part.is_empty() {
            continue;
        }
        if part.starts_with('<') {
            out.push_str(part);
            if part.starts_with("<!--") {
                continue;
            }
            let Some((closing, name)) = tag_name(part) else {
                continue;
            };
            let self_closing = part.trim_end_matches(is_space).ends_with("/>");
            if SKIP.contains(&name.as_str()) && !self_closing {
                if closing {
                    if skip_stack.last() == Some(&name) {
                        skip_stack.pop();
                    }
                } else {
                    skip_stack.push(name.clone());
                }
            }
            if !INLINE.contains(&name.as_str()) {
                carry = false;
                pending_plain = false;
            }
            continue;
        }
        if !skip_stack.is_empty() {
            out.push_str(part);
            continue;
        }
        let starts_word = part.chars().next().is_some_and(|c| !is_space(c));
        let joined_carry = starts_word && (carry || (pending_plain && starts_hangul_word(part)));
        let (text, tail) = join_text(part, joined_carry);
        out.push_str(&text);
        let ends_word = part.chars().next_back().is_some_and(|c| !is_space(c));
        carry = tail;
        pending_plain = ends_word && !tail;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{JOINER, join_hangul_words};

    fn shown(html: &str) -> String {
        join_hangul_words(html).replace(JOINER, "|")
    }

    /// 기대값은 상류 `hangul.py`를 같은 입력으로 실행한 결과다.
    #[test]
    fn matches_upstream_hangul_joining() {
        let cases = [
            (
                "<p>파이프라인을 실행한다</p>",
                "<p>파|이|프|라|인|을 실|행|한|다</p>",
            ),
            (
                "<p><b>파이프</b>라인을 ok</p>",
                "<p><b>파|이|프</b>|라|인|을 ok</p>",
            ),
            ("<p>abc<b>한글</b></p>", "<p>abc<b>|한|글</b></p>"),
            (
                "<pre>한글 코드</pre><p>한 글</p>",
                "<pre>한글 코드</pre><p>한 글</p>",
            ),
            (
                "<p>가나다라마바사아자차카타파하가나다</p>",
                "<p>가나다라마바사아자차카타파하가나다</p>",
            ),
            ("<p>&amp;한글 &nbsp;값</p>", "<p>&amp;|한|글 &nbsp;|값</p>"),
            (
                "<svg><text>한글</text></svg><p>한글</p>",
                "<svg><text>한글</text></svg><p>한|글</p>",
            ),
            ("<p>ab<br>한글</p>", "<p>ab<br>한|글</p>"),
            ("<!-- 주석 --><p>x한</p>", "<!-- 주석 --><p>x|한</p>"),
            ("a < b 한글", "a < b 한|글"),
        ];
        for (input, expected) in cases {
            assert_eq!(shown(input), expected, "input: {input}");
        }
    }

    #[test]
    fn text_without_hangul_is_returned_unchanged() {
        let html = "<p>plain English words</p>";
        assert_eq!(join_hangul_words(html), html);
    }

    #[test]
    fn skipped_elements_nest_and_close_by_name() {
        assert_eq!(
            shown("<head><title>제목</title></head><p>본문</p>"),
            "<head><title>제목</title></head><p>본|문</p>"
        );
        assert_eq!(
            shown("<code>코드</code> <span>한글</span>"),
            "<code>코드</code> <span>한|글</span>"
        );
    }
}
