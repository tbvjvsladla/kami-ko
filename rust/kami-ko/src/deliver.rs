//! 완성 산출물의 마감 검사 기록.
//!
//! 상류 Kami 1.20.0 `scripts/deliver.py`의 `--deliver` 흐름 중 장문·슬라이드에
//! 해당하는 부분이다. 개별 검사는 `report`·`slides`가 제 순서에 부르고, 이 모듈은
//! 그 결과를 한 판정으로 모은다. ERROR는 전달을 막고, WARN은 쪽 이미지에서 볼
//! 곳이며, `gaps`는 마감 보고에 그대로 나열할 `[DATA NEEDED]` 표시다.
use serde::Serialize;
use serde_json::{Value, json};

/// 쪽 이미지를 보며 사람이 확인할 항목. 스크립트가 판정하지 못하는 부분이다.
pub const REVIEW_CHECKLIST: &[&str] = &[
    "글꼴: 대체 글꼴 상자나 섞인 글꼴이 없고, 굵은 한글이 합성 굵기가 아니라 실제 굵기다",
    "그림: 라벨이 겹치지 않고, 화살표가 모듈 가장자리에 닿지 않으며, 화살촉이 보인다",
    "쪽 나눔: 쪽 끝에 홀로 남은 제목이 없고, 표·카드가 본문 중간에서 갈리지 않는다",
    "강조: 브랜드 색은 숫자나 고유한 구절에만 쓰고 한 줄에 2개를 넘지 않는다",
    "밀도: 본문 쪽은 60~80% 차고(표지 제외, 마지막 본문 쪽은 40~60%), 외톨이 줄이 없다",
    "줄바꿈: 한 단어 차이로 넘친 줄이나 칸을 채우기 전에 꺾인 줄이 없고, 한글 어절이 줄 끝에서 쪼개지지 않는다",
    "정렬: 열이 기준선을 공유하고 여백이 고르며 쪽 가장자리에 붙은 요소가 없다",
    "표: 중립 구분선 한 색과 가는 선을 쓰고, 행마다 위아래 여백이 있으며, 바깥 열이 본문 가장자리에 맞는다",
    "덜어내기: 장식용 눈금·짧은 선·옆 강조가 없고, 보이는 선은 모두 데이터·영역·관계·상태를 나눈다",
];

/// 검토 반복 안내. 한 라운드에 가장 눈에 띄는 결함 세 개를 고치고 세 라운드에서 멈춘다.
pub const REVIEW_LOOP: &str = "`kami-ko inspect 출력폴더`로 쪽 이미지와 접촉 시트를 만들어 모든 쪽을 위 항목으로 본다. 한 항목에서 하나가 보이면 문서 전체에서 같은 종류를 찾는다. 한 라운드에 가장 눈에 띄는 결함 세 개를 고치고 새 출력 폴더로 다시 만든다. 세 라운드 뒤에는 멈추고 남은 결함을 보고한다.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    Ok,
    Warn,
    Error,
    Skip,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub status: Status,
    pub check: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct Delivery {
    checks: Vec<Check>,
    gaps: Vec<String>,
}

fn facts_input(raw: &str) -> crate::Result<String> {
    let source: Value = serde_json::from_str(raw)?;
    let mut charts = serde_json::Map::new();
    if let Some(visuals) = source["visuals"].as_object() {
        for (key, visual) in visuals {
            if let Some(spec) = visual.get("chart") {
                let chart = crate::chart::render(spec)?;
                charts.insert(key.clone(), Value::String(chart.svg));
            }
        }
    }
    Ok(json!({"raw": raw, "charts": charts}).to_string())
}

impl Delivery {
    pub fn line(&mut self, status: Status, check: &str, detail: impl Into<String>) {
        self.checks.push(Check {
            status,
            check: check.into(),
            detail: detail.into(),
        });
    }

    /// 문제가 없으면 OK, 있으면 ERROR 한 줄로 기록한다.
    pub fn issues(&mut self, check: &str, ok_detail: impl Into<String>, issues: &[String]) {
        if issues.is_empty() {
            self.line(Status::Ok, check, ok_detail);
        } else {
            self.line(Status::Error, check, issues.join("; "));
        }
    }

    /// HTML 쪽 공통 검사: 채우지 않은 자리표시와 `[DATA NEEDED]` 공백.
    pub fn scan_html(&mut self, html: &str) {
        let found = placeholders(html);
        if found.is_empty() {
            self.line(Status::Ok, "placeholders", "자리표시 없음");
        } else {
            self.line(
                Status::Error,
                "placeholders",
                format!("채우지 않은 자리표시: {}", found.join(", ")),
            );
        }
        self.gaps = gaps(html);
    }

    /// 표의 `kami-grid` SVG 렌더 커버리지와 HTML 폴백 예외 사유를 검사한다.
    pub fn table_svg_coverage(
        &mut self,
        tables: usize,
        exceptions: &[String],
        exception_reason: &str,
    ) {
        if exceptions.is_empty() {
            let detail = if tables == 0 {
                "표 없음".to_owned()
            } else {
                format!("표 {tables}개 모두 kami-grid SVG로 렌더됨")
            };
            self.line(Status::Ok, "table_svg_coverage", detail);
            return;
        }
        let count = exceptions.len();
        let summary = unique(exceptions.to_vec()).join(", ");
        let reason = exception_reason.trim();
        if reason.is_empty() {
            self.line(
                Status::Warn,
                "table_svg_coverage",
                format!(
                    "표 {count}건이 일반 HTML 표로 폴백됨({summary}): 셀 부분 강조(**...**)를 제거하거나 복합 표 사유(svg_exception_reason)를 기록하세요"
                ),
            );
        } else {
            self.line(
                Status::Ok,
                "table_svg_coverage",
                format!("SVG 표 예외 {count}건({summary}) 사유 기록됨: {reason}"),
            );
        }
    }

    /// 다수 표가 있는 장문에서 의미 기반 시각자료(`visuals`/`charts`) 무음 생략을 검사한다.
    pub fn visuals_coverage(
        &mut self,
        tables: usize,
        visuals: usize,
        total_charts: usize,
        no_visuals_reason: &str,
    ) {
        let reason = no_visuals_reason.trim();
        if visuals > 0 || total_charts > 0 {
            self.line(
                Status::Ok,
                "visuals_coverage",
                format!("시각자료 {visuals}개, 차트 {total_charts}개 포함됨"),
            );
        } else if !reason.is_empty() {
            self.line(
                Status::Ok,
                "visuals_coverage",
                format!("시각자료 생략 사유 기록됨: {reason}"),
            );
        } else if tables >= 4 {
            self.line(
                Status::Warn,
                "visuals_coverage",
                format!(
                    "표 {tables}개가 있으나 시각자료(visuals/charts)가 0개입니다. 의미 기반 kami-visual·chart로 재구성하거나 의도적 생략 시 frontmatter에 no_visuals_reason을 기록하세요"
                ),
            );
        } else if tables == 0 {
            self.line(Status::Ok, "visuals_coverage", "표·시각자료 없음");
        } else {
            self.line(
                Status::Ok,
                "visuals_coverage",
                format!("표 {tables}개(4개 미만)로 시각자료 필수 임계치 미만"),
            );
        }
    }

    pub fn facts(
        &mut self,
        ctx: &crate::Context,
        source: &std::io::Result<String>,
        html: &std::path::Path,
        mode: &str,
    ) {
        let raw = match source {
            Ok(raw) => raw,
            Err(error) => {
                self.line(
                    Status::Error,
                    "source facts",
                    format!("facts.json 미검증: {error}"),
                );
                return;
            }
        };
        let result = facts_input(raw).and_then(|input| {
            ctx.adapter("facts", &[html, std::path::Path::new(mode)], Some(&input))
        });
        match result {
            Ok(raw) => self.line(Status::Ok, "source facts", raw.trim()),
            Err(error) => self.line(
                Status::Error,
                "source facts",
                failure_summary(&error.to_string()),
            ),
        }
    }

    pub fn finish(self) -> Value {
        let count = |status| self.checks.iter().filter(|c| c.status == status).count();
        let (errors, warnings) = (count(Status::Error), count(Status::Warn));
        let verdict = if errors > 0 {
            format!("NOT READY: 오류 {errors}건, 경고 {warnings}건")
        } else {
            format!(
                "READY: 오류 0건, 경고 {warnings}건, 보고할 자료 공백 {}건",
                self.gaps.len()
            )
        };
        json!({
            "checks": self.checks,
            "gaps": self.gaps,
            "review_checklist": REVIEW_CHECKLIST,
            "review_loop": REVIEW_LOOP,
            "ready": errors == 0,
            "verdict": verdict,
        })
    }
}

/// 어댑터 실패 출력에서 판정에 필요한 마지막 의미 있는 줄(검사 결과 JSON 또는 예외 메시지).
pub fn failure_summary(error: &str) -> String {
    let lines: Vec<&str> = error
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines
        .iter()
        .rev()
        .find(|l| l.starts_with('{'))
        .or_else(|| lines.last())
        .map_or_else(|| error.trim().to_owned(), |l| (*l).to_owned())
}

fn unique(found: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    for item in found {
        if !seen.contains(&item) {
            seen.push(item);
        }
    }
    seen
}

/// 최종 HTML의 `<!-- SVG exception: ... -->` 폴백 주석에서 사유 목록을 순서대로 추출한다.
#[must_use]
pub fn svg_exceptions(html: &str) -> Vec<String> {
    const MARKER: &str = "<!-- SVG exception:";
    let mut reasons = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(MARKER) {
        let after = &rest[at + MARKER.len()..];
        let Some(end) = after.find("-->") else {
            break;
        };
        let raw = after[..end].trim();
        let clean = raw
            .strip_suffix(", preserving native HTML table semantics")
            .unwrap_or(raw)
            .trim();
        reasons.push(if clean.is_empty() {
            "unknown".to_owned()
        } else {
            clean.to_owned()
        });
        rest = &after[end + 3..];
    }
    reasons
}

/// `{{...}}` 자리표시. 정규식 `\{\{[^}]+\}\}`와 같다.
pub fn placeholders(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("{{") {
        let body = &rest[at + 2..];
        let inner = body.find('}').unwrap_or(body.len());
        if inner > 0 && body[inner..].starts_with("}}") {
            found.push(format!("{{{{{}}}}}", &body[..inner]));
            rest = &body[inner + 2..];
        } else {
            rest = &rest[at + 1..];
        }
    }
    unique(found)
}

/// 태그를 공백으로 바꾼 본문의 `[DATA NEEDED...]` 표시.
pub fn gaps(html: &str) -> Vec<String> {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        text.push_str(&rest[..at]);
        match rest[at + 1..].find('>').filter(|p| *p > 0) {
            Some(end) => {
                text.push(' ');
                rest = &rest[at + 1 + end + 1..];
            }
            None => {
                text.push('<');
                rest = &rest[at + 1..];
            }
        }
    }
    text.push_str(rest);
    let mut found = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("[DATA NEEDED") {
        let body = &rest[at..];
        match body.find(']') {
            Some(end) => {
                found.push(body[..=end].to_owned());
                rest = &body[end + 1..];
            }
            None => break,
        }
    }
    unique(found)
}

/// PDF 목차 링크에서 읽은 후보: 목적지, 행 글자, 번호 글자, 링크가 가리키는 쪽.
#[derive(Debug, serde::Deserialize)]
pub struct TocCandidate {
    pub dest: String,
    pub row: String,
    pub number: String,
    pub page: u32,
}

/// 목차 행마다 인쇄된 쪽 번호가 링크 목적지 쪽과 같은지 대조한다.
///
/// WeasyPrint는 `target-counter`를 조판 때 풀기 때문에 해석에 실패해도 그럴듯한
/// 숫자를 찍는다(목차 앵커가 flex면 모든 행이 0). 글자 수준 검사로는 모르므로
/// 숫자와 링크 목적지를 비교한다. 제목과 후보 글자는 어댑터가 같은 방식으로 정규화한다.
pub fn toc_issues(rows: &[(String, String)], mut candidates: Vec<TocCandidate>) -> Vec<String> {
    let mut issues = Vec::new();
    for (dest, title) in rows {
        let found = candidates.iter().position(|c| {
            &c.dest == dest
                && (c.row == format!("{}{title}", c.number)
                    || c.row == format!("{title}{}", c.number))
        });
        let Some(index) = found else {
            issues.push(format!("목차 행 '{dest}'에 쪽 번호 링크가 없습니다"));
            continue;
        };
        let candidate = candidates.remove(index);
        let digits =
            !candidate.number.is_empty() && candidate.number.chars().all(|c| c.is_ascii_digit());
        if !digits {
            issues.push(format!(
                "목차 행 '{dest}'에 쪽 번호가 찍히지 않았습니다(링크는 {}쪽)",
                candidate.page
            ));
        } else if candidate.number.parse::<u32>().ok() != Some(candidate.page) {
            issues.push(format!(
                "목차 행 '{dest}'가 {}쪽으로 찍혔지만 링크는 {}쪽입니다",
                candidate.number, candidate.page
            ));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_and_gaps_are_listed_once() {
        let html = "<p>{{이름}} {{이름}} {x} [DATA <b>NEEDED</b>] [DATA NEEDED: 2025 매출]</p><i>[DATA NEEDED: 2025 매출]</i>";
        assert_eq!(placeholders(html), vec!["{{이름}}"]);
        assert_eq!(gaps(html), vec!["[DATA NEEDED: 2025 매출]"]);
        assert!(placeholders("a{b}c{{}}").is_empty());
    }

    fn candidate(dest: &str, row: &str, number: &str, page: u32) -> TocCandidate {
        TocCandidate {
            dest: dest.into(),
            row: row.into(),
            number: number.into(),
            page,
        }
    }

    #[test]
    fn toc_numbers_must_match_their_destinations() {
        let rows = vec![
            ("intro".to_owned(), "서론".to_owned()),
            ("body".to_owned(), "본론".to_owned()),
            ("end".to_owned(), "결론".to_owned()),
            ("lost".to_owned(), "부록".to_owned()),
        ];
        let issues = toc_issues(
            &rows,
            vec![
                candidate("intro", "서론3", "3", 3),
                candidate("body", "본론0", "0", 5),
                candidate("end", "결론", "", 7),
            ],
        );
        assert_eq!(issues.len(), 3, "{issues:?}");
        assert!(issues[0].contains("0쪽으로 찍혔지만 링크는 5쪽"));
        assert!(issues[1].contains("찍히지 않았습니다"));
        assert!(issues[2].contains("'lost'"));
    }

    #[test]
    fn verdict_blocks_on_errors_only() {
        let mut delivery = Delivery::default();
        delivery.scan_html("<p>[DATA NEEDED: 표본 수]</p>");
        delivery.line(Status::Warn, "render", "확인");
        let ready = delivery.finish();
        assert_eq!(ready["ready"], true);
        assert!(
            ready["verdict"]
                .as_str()
                .is_some_and(|v| v.starts_with("READY"))
        );
        let mut delivery = Delivery::default();
        delivery.issues("data charts", "", &["drift".into()]);
        assert_eq!(delivery.finish()["ready"], false);
    }

    #[test]
    fn svg_exceptions_and_coverage_gates_track_fallbacks_and_visual_omission() {
        let html = "<div><!-- SVG exception: partial emphasis, preserving native HTML table semantics --><table></table><!-- SVG exception: partial emphasis, preserving native HTML table semantics --></div>";
        let exceptions = svg_exceptions(html);
        assert_eq!(exceptions.len(), 2);
        assert_eq!(exceptions[0], "partial emphasis");

        let mut warn_delivery = Delivery::default();
        warn_delivery.table_svg_coverage(4, &exceptions, "");
        warn_delivery.visuals_coverage(4, 0, 0, "");
        let warn_out = warn_delivery.finish();
        assert_eq!(warn_out["ready"], true);
        assert!(
            warn_out["verdict"]
                .as_str()
                .is_some_and(|v| v.contains("경고 2건"))
        );

        let mut ok_delivery = Delivery::default();
        ok_delivery.table_svg_coverage(4, &exceptions, "병합 표 유지");
        ok_delivery.visuals_coverage(4, 0, 0, "단위 시험 문서");
        let ok_out = ok_delivery.finish();
        assert_eq!(ok_out["ready"], true);
        assert!(
            ok_out["verdict"]
                .as_str()
                .is_some_and(|v| v.contains("경고 0건"))
        );
    }
}
