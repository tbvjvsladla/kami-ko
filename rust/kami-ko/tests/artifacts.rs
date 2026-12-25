//! Reparse shipped examples rather than trusting previously generated inspection JSON.
mod support;
use serde_json::{Value, json};
use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[test]
fn shipped_office_pdf_and_html_preserve_sample_values() -> Result<()> {
    let root = support::root();
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!("kami-ko artifacts {}-{id}", std::process::id()));
    fs::create_dir(&temp)?;
    for (mode, formats, count) in [
        ("report", ["html", "pdf", "docx"], 4),
        ("slides", ["html", "pdf", "pptx"], 6),
    ] {
        let out = temp.join(mode);
        fs::create_dir(&out)?;
        for ext in formats {
            let file = format!("{mode}.{ext}");
            fs::copy(
                root.join("examples/results").join(mode).join(&file),
                out.join(file),
            )?;
        }
        let output = Command::new(support::binary())
            .arg("--root")
            .arg(&root)
            .arg("inspect")
            .arg(&out)
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let data: Value =
            serde_json::from_slice(&fs::read(out.join("verification/inspection.json"))?)?;
        let pages = data["pdf"][0]["pages"]
            .as_array()
            .ok_or("PDF pages missing")?;
        assert_eq!(pages.len(), count);
        assert!(pages.iter().all(|p| p["outside"] == json!([])));
        let text = fs::read_to_string(out.join(format!("verification/{mode}.pdf-text.txt")))?;
        for value in ["72", "84", "100", "84%", "12"] {
            assert!(text.contains(value), "PDF value missing: {value}");
        }
        if mode == "report" {
            assert_eq!(data["html"][0]["tables"], data["docx"][0]["tables"]);
            assert_eq!(
                data["docx"][0]["tables"][0][2],
                json!(["변경 Candidate", "84", "100", "84%"])
            );
            assert_eq!(data["docx"][0]["images"], 5);
            assert_eq!(data["docx"][0]["fonts"], json!(["Pretendard"]));
        } else {
            let deck = &data["pptx"][0];
            assert_eq!(deck["size"], json!([12192000, 6858000]));
            assert_eq!(deck["fonts"], json!(["Pretendard"]));
            let slides = deck["slides"].as_array().ok_or("PPTX slides missing")?;
            assert_eq!(slides.len(), 6);
            let sources: Value = serde_json::from_slice(&fs::read(
                root.join("examples/slides/source-slides.json"),
            )?)?;
            for (slide, source) in slides
                .iter()
                .zip(sources.as_array().ok_or("source missing")?)
            {
                assert!(
                    slide["notes"]
                        .as_str()
                        .ok_or("notes missing")?
                        .starts_with(source["notes"].as_str().ok_or("source notes missing")?)
                );
            }
            assert_eq!(slides[1]["tables"], data["html"][0]["tables"]);
            assert_eq!(
                slides[1]["tables"][0][2],
                json!(["Candidate", "84", "100", "84%"])
            );
        }
    }
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn code_block_report_and_slides_preserve_d2coding_and_text() -> Result<()> {
    let root = support::root();
    let fixtures = root.join("rust/kami-ko/tests/fixtures/visuals/gallery");
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!(
        "kami-ko code-artifacts {}-{id}",
        std::process::id()
    ));
    fs::create_dir(&temp)?;

    // 1) Report with fenced code block + code-block visual
    let report_in = temp.join("report.md");
    let report_out = temp.join("report");
    let contract_path = fixtures.join("code-block.json");
    fs::write(
        &report_in,
        format!(
            "---\ntitle: 코드 아티팩트 검증\nauthor: 검증팀\ndate: 2026-12-25\nlang: ko\n---\n\n\
             # 코드블록 보존\n\n인라인 `keep_inline()`은 본문 글꼴을 유지한다.\n\n\
             ```python\n# 한글 주석 확인\ndef check_code(n: int) -> int:\n    return n + 122\n```\n\n\
             ```kami-visual\n{}\n```\n",
            contract_path.display()
        ),
    )?;
    let report_cmd = Command::new(support::binary())
        .arg("--root")
        .arg(&root)
        .arg("report")
        .arg(&report_in)
        .arg(&report_out)
        .output()?;
    assert!(
        report_cmd.status.success(),
        "{}",
        String::from_utf8_lossy(&report_cmd.stderr)
    );
    let inspect_report = Command::new(support::binary())
        .arg("--root")
        .arg(&root)
        .arg("inspect")
        .arg(&report_out)
        .output()?;
    assert!(
        inspect_report.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect_report.stderr)
    );
    let report_data: Value =
        serde_json::from_slice(&fs::read(report_out.join("verification/inspection.json"))?)?;
    let report_pages = report_data["pdf"][0]["pages"]
        .as_array()
        .ok_or("report PDF pages missing")?;
    assert!(report_pages.iter().all(|p| p["outside"] == json!([])));
    assert!(
        report_pages
            .iter()
            .all(|p| p["fallback_spans"] == json!([]))
    );
    let report_pdf_text = fs::read_to_string(report_out.join("verification/report.pdf-text.txt"))?;
    assert!(report_pdf_text.contains("def check_code(n: int) -> int:"));
    assert!(report_pdf_text.contains("return n + 122"));
    assert_eq!(
        report_data["docx"][0]["fonts"],
        json!(["D2Coding", "Pretendard"])
    );
    let report_html = fs::read_to_string(report_out.join("report.html"))?;
    assert!(report_html.contains("kami-code-light"));
    assert!(report_html.contains("data-kami-highlighted=\"1\""));
    assert!(report_html.contains("data-visual-type=\"code-block\""));

    // 2) Slides with code-block visual
    let slides_dir = temp.join("slides");
    fs::create_dir(&slides_dir)?;
    for file in ["code-block.json", "code-block.svg"] {
        fs::copy(fixtures.join(file), slides_dir.join(file))?;
    }
    fs::write(
        slides_dir.join("source-slides.json"),
        json!([{"number": 1, "title": "배포 점검 터미널", "manuscript": "배포 점검 절차", "notes": "D2Coding 코드카드 검수"}]).to_string(),
    )?;
    fs::write(
        slides_dir.join("deck.json"),
        json!({
            "name": "slides",
            "deck_label": "KAMI-KO · CODE",
            "source": "source.md",
            "lang": "ko",
            "slides": [{"layout": "visual", "visual": "code-block.json"}]
        })
        .to_string(),
    )?;
    let slides_cmd = Command::new(support::binary())
        .arg("--root")
        .arg(&root)
        .arg("slides")
        .arg(&slides_dir)
        .output()?;
    assert!(
        slides_cmd.status.success(),
        "{}",
        String::from_utf8_lossy(&slides_cmd.stderr)
    );
    let inspect_slides = Command::new(support::binary())
        .arg("--root")
        .arg(&root)
        .arg("inspect")
        .arg(&slides_dir)
        .output()?;
    assert!(
        inspect_slides.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect_slides.stderr)
    );
    let slides_data: Value =
        serde_json::from_slice(&fs::read(slides_dir.join("verification/inspection.json"))?)?;
    let slides_pages = slides_data["pdf"][0]["pages"]
        .as_array()
        .ok_or("slides PDF pages missing")?;
    assert_eq!(slides_pages.len(), 1);
    assert!(slides_pages.iter().all(|p| p["outside"] == json!([])));
    assert!(
        slides_pages
            .iter()
            .all(|p| p["fallback_spans"] == json!([]))
    );
    let slides_html = fs::read_to_string(slides_dir.join("slides.html"))?;
    assert!(slides_html.contains("data-visual-type=\"code-block\""));

    fs::remove_dir_all(temp)?;
    Ok(())
}
