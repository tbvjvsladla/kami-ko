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
