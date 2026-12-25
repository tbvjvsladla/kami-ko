//! 고정 55종의 의미별 기하 계약과 실패 변형을 검사한다. 실물 검수를 대체하지 않는다.
use roxmltree::Document;
use serde::Deserialize;
use serde_json::Value;
mod support;
use std::{error::Error, fs};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Deserialize)]
struct Check {
    id: String,
    attribute: String,
    expected: Value,
}
fn checks(svg: &str, expected: &[Check]) -> Result<()> {
    let document = Document::parse(svg)?;
    for c in expected {
        let node = document
            .descendants()
            .find(|n| n.attribute("id") == Some(&c.id))
            .ok_or("검증 요소 누락")?;
        let actual = node
            .attribute(c.attribute.as_str())
            .ok_or("검증 속성 누락")?;
        if let Some(number) = c.expected.as_f64() {
            let actual = actual.parse::<f64>()?;
            if !actual.is_finite() || (actual - number).abs() > 0.001 {
                return Err(format!("{}의 {}: {actual} != {number}", c.id, c.attribute).into());
            }
        } else if c.expected.as_str() != Some(actual) {
            return Err(format!("{}의 관계·기하 불일치", c.id).into());
        }
    }
    Ok(())
}
fn run(kind: &str) -> Result<()> {
    let root = support::root().join("rust/kami-ko/tests/fixtures/visuals/gallery");
    for suffix in ["", "-boundary"] {
        let stem = format!("{kind}{suffix}");
        let svg = fs::read_to_string(root.join(format!("{stem}.svg")))?;
        let expected: Vec<Check> = serde_json::from_str(&fs::read_to_string(
            root.join(format!("{stem}.checks.json")),
        )?)?;
        assert!(!expected.is_empty(), "유형별 기하 계약 필요: {stem}");
        checks(&svg, &expected)?;
        let contract: Value =
            serde_json::from_str(&fs::read_to_string(root.join(format!("{stem}.json")))?)?;
        assert_eq!(contract["kind"], kind);
        let doc = Document::parse(&svg)?;
        let text = doc
            .descendants()
            .filter(|n| n.is_text())
            .filter_map(|n| n.text())
            .collect::<String>();
        for label in contract["labels"].as_array().ok_or("labels 없음")? {
            assert!(
                text.contains(label.as_str().ok_or("라벨 문자열 필요")?),
                "표시 라벨 누락: {stem}"
            );
        }
        // 소유·조건·척도를 나타내는 검증 요소를 실제 SVG에서 제거한 실패 fixture.
        for c in &expected {
            let node = doc
                .descendants()
                .find(|n| n.attribute("id") == Some(&c.id))
                .ok_or("요소 없음")?;
            let range = node.range();
            let invalid = format!("{}{}", &svg[..range.start], &svg[range.end..]);
            assert!(
                checks(&invalid, &expected).is_err(),
                "{stem}: {} 누락을 놓침",
                c.id
            );
            // 존재 검사와 별도로 잘못된 수치·방향·영역도 탐지한다.
            let original = &svg[range.clone()];
            let attribute = format!(
                "{}=\"{}\"",
                c.attribute,
                node.attribute(c.attribute.as_str()).ok_or("속성 없음")?
            );
            let replacement = format!(
                "{}=\"{}\"",
                c.attribute,
                if c.expected.is_number() {
                    "-9999"
                } else {
                    "M0 0H1"
                }
            );
            let changed = original.replacen(&attribute, &replacement, 1);
            let invalid = format!("{}{}{}", &svg[..range.start], changed, &svg[range.end..]);
            assert!(
                checks(&invalid, &expected).is_err(),
                "{stem}: {} 변경을 놓침",
                c.id
            );
        }
    }
    Ok(())
}

#[test]
fn actual_visual_cli_rejects_invalid_contracts_and_svg() -> Result<()> {
    let fixture = support::root().join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let dir = std::env::temp_dir().join(format!("kami-visual-contract-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let base: Value = serde_json::from_str(&fs::read_to_string(fixture.join("bar.json"))?)?;
    let original = fs::read_to_string(fixture.join("bar.svg"))?;
    for case in [
        "valid",
        "unknown-kind",
        "missing-fact",
        "missing-label",
        "nonfinite",
        "broken-reference",
        "tiny-text",
    ] {
        let mut contract = base.clone();
        contract["svg"] = Value::String("input.svg".into());
        let mut svg = original.clone();
        match case {
            "unknown-kind" => contract["kind"] = Value::String("unknown".into()),
            "missing-fact" => contract["facts"] = serde_json::json!([]),
            "missing-label" => contract["labels"] = serde_json::json!(["존재하지 않는 숫자 123"]),
            "nonfinite" => svg = svg.replace("0 0 1100 440", "0 0 NaN 440"),
            "broken-reference" => svg = svg.replace("url(#arrow)", "url(#absent)"),
            "tiny-text" => svg = svg.replace("font-size=\"26\"", "font-size=\"8\""),
            _ => {}
        }
        if case == "broken-reference" {
            svg = svg.replace("id=\"a\"", "id=\"a\" clip-path=\"url(#absent)\"");
        }
        fs::write(dir.join("input.svg"), svg)?;
        fs::write(dir.join("contract.json"), serde_json::to_string(&contract)?)?;
        let output = std::process::Command::new(support::binary())
            .current_dir(support::root())
            .arg("visual")
            .arg(dir.join("contract.json"))
            .arg(dir.join(format!("{case}.svg")))
            .output()?;
        assert_eq!(
            output.status.success(),
            case == "valid",
            "{case}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if case != "valid" {
            assert!(!dir.join(format!("{case}.png")).exists());
        }
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}
macro_rules! cases { ($($name:ident => $id:literal),* $(,)?) => { $(#[test] fn $name()->Result<()>{run($id)})* }; }
cases! {
    architecture=>"architecture",it_state=>"it-state",flowchart=>"flowchart",sequence=>"sequence",
    state=>"state",er=>"er",timeline=>"timeline",swimlane=>"swimlane",quadrant=>"quadrant",radar=>"radar",
    polar=>"polar",cycle=>"loop",nested=>"nested",tree=>"tree",org_chart=>"org-chart",layers=>"layers",
    venn=>"venn",pyramid=>"pyramid",bar=>"bar",waterfall=>"waterfall",treemap=>"treemap",line=>"line",
    gantt=>"gantt",scatter=>"scatter",high_level=>"high-level",process=>"process",medallion=>"medallion",
    data_flow=>"data-flow",dp_integration=>"dp-integration",dp_security_matrix=>"dp-security-matrix",
    sankey=>"sankey",fishbone=>"fishbone",wardley=>"wardley",kanban=>"kanban",journey=>"journey",
    deployment=>"deployment",dependency=>"dependency",uml_class=>"uml-class",story_map=>"story-map",db_schema=>"db-schema",
    heatmap=>"heatmap",unit_grid=>"unit-grid",steps=>"steps",git_graph=>"git-graph",schedule_network=>"schedule-network",
    event_modeling=>"event-modeling",requirement_traceability=>"requirement-traceability",service_blueprint=>"service-blueprint",
    architecture_delta=>"architecture-delta",sbgn=>"sbgn",exploded=>"exploded",axonometric_plan=>"axonometric-plan",
    packet_structure=>"packet-structure",procedure_chart=>"procedure-chart",code_block=>"code-block"
}

/// diagram-design에서 들여온 14종. 유형 계약(`visual` 명령)이 의미 선언과 좌표를 대조한다.
const CONTRACT_TYPES: [&str; 14] = [
    "heatmap",
    "unit-grid",
    "steps",
    "git-graph",
    "schedule-network",
    "event-modeling",
    "requirement-traceability",
    "service-blueprint",
    "architecture-delta",
    "sbgn",
    "exploded",
    "axonometric-plan",
    "packet-structure",
    "procedure-chart",
];

fn visual_cli(
    contract: &std::path::Path,
    output: &std::path::Path,
) -> Result<std::process::Output> {
    Ok(std::process::Command::new(support::binary())
        .current_dir(support::root())
        .arg("visual")
        .arg(contract)
        .arg(output)
        .output()?)
}

#[test]
fn contract_types_pass_visual_and_reject_broken_semantics() -> Result<()> {
    let gallery = support::root().join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let dir = std::env::temp_dir().join(format!("kami-visual-semantic-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    for kind in CONTRACT_TYPES {
        for suffix in ["", "-boundary"] {
            let stem = format!("{kind}{suffix}");
            let output = visual_cli(
                &gallery.join(format!("{stem}.json")),
                &dir.join(format!("{stem}.svg")),
            )?;
            assert!(
                output.status.success(),
                "{stem}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                dir.join(format!("{stem}.png")).is_file(),
                "{stem}: PNG 없음"
            );
        }
    }
    // 공통 구조 검사는 통과하지만 램프 단조성을 깨뜨린 heatmap은 유형 계약에서 멈춘다.
    let mut contract: Value =
        serde_json::from_str(&fs::read_to_string(gallery.join("heatmap.json"))?)?;
    contract["svg"] = Value::String("input.svg".into());
    let svg = fs::read_to_string(gallery.join("heatmap.svg"))?.replacen(
        "fill-opacity=\"0.65\"",
        "fill-opacity=\"0.10\"",
        1,
    );
    fs::write(dir.join("input.svg"), svg)?;
    fs::write(dir.join("broken.json"), serde_json::to_string(&contract)?)?;
    let output = visual_cli(&dir.join("broken.json"), &dir.join("broken.svg"))?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("heatmap 유형 계약 실패"));
    assert!(!dir.join("broken.png").exists());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn slide_visual_keeps_visual_type_in_html() -> Result<()> {
    let gallery = support::root().join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("kami-slide-visual-{}-{id}", std::process::id()));
    fs::create_dir_all(&dir)?;
    for file in ["heatmap.json", "heatmap.svg"] {
        fs::copy(gallery.join(file), dir.join(file))?;
    }
    let deck = serde_json::json!({"name":"slides","deck_label":"KAMI-KO · TEST","source":"source.md","lang":"ko",
        "slides":[{"layout":"visual","visual":"heatmap.json","conclusion":"결제 3월이 두드러진다"}]});
    let sources = serde_json::json!([{"number":1,"title":"월간 장애 분포","manuscript":"결제 3월 47건","notes":"검증용"}]);
    fs::write(dir.join("deck.json"), deck.to_string())?;
    fs::write(dir.join("source-slides.json"), sources.to_string())?;
    let output = std::process::Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .arg("slides")
        .arg(&dir)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = fs::read_to_string(dir.join("slides.html"))?;
    assert_eq!(html.matches("data-visual-type=\"heatmap\"").count(), 1);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn quantity_encodings_keep_common_scale_and_conservation() -> Result<()> {
    let root = support::root().join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let number = |stem: &str, id: &str, attr: &str| -> Result<f64> {
        let svg = fs::read_to_string(root.join(format!("{stem}.svg")))?;
        let doc = Document::parse(&svg)?;
        Ok(doc
            .descendants()
            .find(|n| n.attribute("id") == Some(id))
            .ok_or("수치 요소 없음")?
            .attribute(attr)
            .ok_or("수치 속성 없음")?
            .parse()?)
    };
    assert_eq!(
        number("bar", "a", "width")? / 40.,
        number("bar", "b", "width")? / 70.
    );
    assert_eq!(number("bar-boundary", "a", "width")?, 0.);
    assert_eq!(
        number("treemap", "a", "width")? + number("treemap", "b", "width")?,
        900.
    );
    assert_eq!(
        number("treemap", "a", "width")? / number("treemap", "b", "width")?,
        40. / 60.
    );
    for stem in ["sankey", "sankey-boundary"] {
        assert_eq!(
            number(stem, "source", "height")?,
            number(stem, "a", "height")? + number(stem, "b", "height")?
        );
        assert_eq!(
            number(stem, "source", "height")?,
            number(stem, "sink", "height")?
        );
    }
    assert_eq!(number("waterfall", "total", "height")?, (40. + 30.) * 3.);
    assert_eq!(number("waterfall-boundary", "total", "height")?, 20. * 3.);
    assert_eq!(number("waterfall-boundary", "total", "y")?, 290.);
    assert_eq!(number("polar-boundary", "value", "cy")?, 220.);
    assert_eq!(
        number("timeline-boundary", "first", "cx")?,
        number("timeline-boundary", "second", "cx")?
    );
    assert_eq!(number("gantt-boundary", "task", "width")?, 0.);
    Ok(())
}

#[test]
fn generated_charts_and_marked_geometry_are_checked_by_visual() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("kami-chart-visual-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let spec = serde_json::json!({"type":"hbar","title":"처리 건수","items":[{"label":"긴 한글 범주","value":31},{"label":"짧은 범주","value":12}]});
    fs::write(dir.join("spec.json"), spec.to_string())?;
    let run = |args: &[&std::path::Path]| {
        std::process::Command::new(support::binary())
            .current_dir(support::root())
            .args(args)
            .output()
    };
    let chart = run(&[
        "chart".as_ref(),
        &dir.join("spec.json"),
        &dir.join("chart.svg"),
    ])?;
    assert!(
        chart.status.success(),
        "{}",
        String::from_utf8_lossy(&chart.stderr)
    );
    let printed: Value = serde_json::from_slice(&chart.stdout)?;
    assert_eq!(
        (printed["kind"].as_str(), printed["chart"].as_str()),
        (Some("bar"), Some("hbar"))
    );
    let generated = fs::read_to_string(dir.join("chart.svg"))?;
    let marked = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 200" role="img" aria-labelledby="t d" font-family="Pretendard, sans-serif" font-size="20"><title id="t">구성</title><desc id="d">두 노드</desc><rect data-node="a" x="10" y="50" width="200" height="60" fill="#faf9f5"/><rect data-node="b" x="390" y="50" width="200" height="60" fill="#faf9f5"/><line data-edge="ab" data-from="a" data-to="b" x1="214" y1="80" x2="386" y2="80" stroke="#1B365D"/><text x="30" y="90">입력</text><text x="410" y="90">출력</text></svg>"##;
    let cases = [
        ("valid", "bar", generated.clone(), "31"),
        (
            "drift",
            "bar",
            generated.replace(">31</text>", ">35</text>"),
            "12",
        ),
        ("kind", "line", generated.clone(), "31"),
        ("geometry-ok", "architecture", marked.to_owned(), "입력"),
        (
            "geometry-bad",
            "architecture",
            marked.replace("x1=\"214\"", "x1=\"100\""),
            "입력",
        ),
    ];
    for (case, kind, svg, label) in cases {
        fs::write(dir.join("input.svg"), svg)?;
        let contract = serde_json::json!({"kind":kind,"svg":"input.svg","caption":"캡션","reason":"검사",
            "facts":[{"source":"원고","statement":"수치","represented_at":"그림"}],"labels":[label]});
        fs::write(dir.join("contract.json"), contract.to_string())?;
        let output = run(&[
            "visual".as_ref(),
            &dir.join("contract.json"),
            &dir.join(format!("{case}.svg")),
        ])?;
        assert_eq!(
            output.status.success(),
            case == "valid" || case == "geometry-ok",
            "{case}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn generated_code_block_is_checked_by_visual_for_drift() -> Result<()> {
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "kami-code-block-visual-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&dir)?;
    let spec = serde_json::json!({
        "code": "export MODE=\"prod\"\n./target/release/kami-ko doctor",
        "language": "bash",
        "mode": "terminal",
        "shell": "ubuntu-bash",
        "prompt": "ops@kami:~$",
        "theme": "dark",
        "title": "운영 점검",
        "line_numbers": true,
        "highlight_lines": [2],
        "annotations": [{"line": 2, "text": "런타임 점검"}]
    });
    fs::write(dir.join("spec.json"), spec.to_string())?;
    let run = |args: &[&std::path::Path]| {
        std::process::Command::new(support::binary())
            .current_dir(support::root())
            .args(args)
            .output()
    };
    let generated_out = run(&[
        "code-block".as_ref(),
        &dir.join("spec.json"),
        &dir.join("code.svg"),
    ])?;
    assert!(
        generated_out.status.success(),
        "{}",
        String::from_utf8_lossy(&generated_out.stderr)
    );
    let printed: Value = serde_json::from_slice(&generated_out.stdout)?;
    assert_eq!(printed["kind"].as_str(), Some("code-block"));
    let generated = fs::read_to_string(dir.join("code.svg"))?;
    let (open_tag, body) = generated.split_once('>').ok_or("svg open tag 없음")?;
    let drifted = format!("{open_tag}>{}", body.replace("런타임 점검", "변조 주석"));
    let unmarked = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 200" role="img" aria-labelledby="t d" font-family="D2Coding, monospace" font-size="20"><title id="t">수동</title><desc id="d">표식 없음</desc><rect x="0" y="0" width="600" height="200" fill="#1e1e1e"/><text x="20" y="80" fill="#d4d4d4">운영 점검</text></svg>"##;
    let cases = [
        ("valid", "code-block", generated.clone(), "운영 점검"),
        ("drift", "code-block", drifted, "운영 점검"),
        ("wrong-kind", "architecture", generated, "운영 점검"),
        ("unmarked", "code-block", unmarked.to_owned(), "운영 점검"),
    ];
    for (case, kind, svg, label) in cases {
        fs::write(dir.join("input.svg"), svg)?;
        let contract = serde_json::json!({
            "kind": kind,
            "svg": "input.svg",
            "caption": "운영 점검 터미널",
            "reason": "drift 검증",
            "facts": [{"source": "원고", "statement": "운영 점검 명령", "represented_at": "그림"}],
            "labels": [label]
        });
        fs::write(dir.join("contract.json"), contract.to_string())?;
        let output = run(&[
            "visual".as_ref(),
            &dir.join("contract.json"),
            &dir.join(format!("{case}.svg")),
        ])?;
        assert_eq!(
            output.status.success(),
            case == "valid",
            "{case}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}
