//! Real CLI failure boundaries; runtime dependencies are installed by setup first.
mod support;
use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[test]
fn help_does_not_need_a_runtime_and_bad_root_is_rejected() -> Result<()> {
    let output = Command::new(support::binary())
        .arg("--help")
        .env_remove("KAMI_KO_ROOT")
        .output()?;
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout)?;
    assert!(help.contains("doctor"));
    assert!(help.contains("report INPUT.md OUTPUT"));
    assert!(help.contains("mermaid INPUT.mmd OUTPUT.svg"));
    assert!(!help.contains("verify-package"));
    assert!(!help.contains("manifest"));
    for removed in ["verify-package", "manifest"] {
        let output = Command::new(support::binary())
            .args(["--root", &support::root().to_string_lossy(), removed])
            .output()?;
        assert!(!output.status.success(), "{removed} should be rejected");
    }
    let output = Command::new(support::binary())
        .args(["--root", "missing-package", "doctor"])
        .output()?;
    assert!(!output.status.success());
    Ok(())
}
#[test]
fn bad_report_inputs_fail_in_space_and_korean_paths() -> Result<()> {
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!("kami-ko 입력 경계 {}-{id}", std::process::id()));
    fs::create_dir(&temp)?;
    for (name, text) in [
        ("missing", "# Image\n\n![Missing](not-present.png)"),
        ("math", "# Math\n\n$$\\unknowncommand{x}$$"),
        (
            "mermaid",
            "# Mermaid\n\n```mermaid\npie title Unsupported\n\"A\" : 30\n```",
        ),
    ] {
        let source = temp.join(format!("{name}.md"));
        fs::write(&source, text)?;
        let output = Command::new(support::binary())
            .arg("--root")
            .arg(support::root())
            .arg("report")
            .arg(&source)
            .arg(temp.join(name))
            .current_dir(&temp)
            .output()?;
        assert!(!output.status.success(), "{name} unexpectedly succeeded");
        assert!(!output.stderr.is_empty());
    }
    // Only this test-created, exact directory is removed.
    fs::remove_dir_all(&temp)?;
    Ok(())
}

#[test]
fn short_deck_checks_structure_and_visible_facts() -> Result<()> {
    use serde_json::json;
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!("kami-ko short deck {}-{id}", std::process::id()));
    fs::create_dir(&temp)?;
    let html = temp.join("slides.html");
    fs::write(
        &html,
        "<html lang=ko><body><h1>비교 결과를 보존한다</h1><p>검증 담당자</p><h2>처리량은 40건이다</h2><h2>처리량은 70건이다</h2></body></html>",
    )?;
    let contract = temp.join("content.json");
    let all_slides = json!([{"layout":"content","title":"처리량은 40건이다"},{"layout":"content","title":"처리량은 70건이다"}]);
    for count in [1, 2, 0] {
        let slides: Vec<_> = all_slides
            .as_array()
            .ok_or("slides")?
            .iter()
            .take(count)
            .cloned()
            .collect();
        fs::write(
            &contract,
            serde_json::to_vec(
                &json!({"type":"slides","lang":"ko","content":{"title":"비교 결과를 보존한다","audience":"검증 담당자","slides":slides}}),
            )?,
        )?;
        let output = Command::new(support::binary())
            .arg("--root")
            .arg(support::root())
            .arg("check-content")
            .arg(&contract)
            .arg(&html)
            .output()?;
        assert_eq!(
            output.status.success(),
            count > 0,
            "{count}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let content = json!({"type":"slides","lang":"ko","content":{"title":"비교 결과를 보존한다","audience":"검증 담당자","slides":all_slides}});
    fs::write(&contract, serde_json::to_vec(&content)?)?;
    // The two-slide allowance must not turn 140 into evidence for the requested 40.
    fs::write(
        &html,
        "<h1>비교 결과를 보존한다</h1><p>검증 담당자</p><h2>처리량은 140건이다</h2><h2>처리량은 70건이다</h2>",
    )?;
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .arg("check-content")
        .arg(&contract)
        .arg(&html)
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("coverage"));
    fs::remove_dir_all(temp)?;
    Ok(())
}

#[test]
fn report_retains_lists_without_preceding_blank_lines() -> Result<()> {
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!("kami-ko list {}-{id}", std::process::id()));
    fs::create_dir(&temp)?;
    let source = temp.join("lists.md");
    fs::write(
        &source,
        "# 목록 검증\n\n보존 항목이다.\n- 정확도는 72%다\n- 비교값은 84%다\n\n순서가 있는 절차다.\n1. 첫 단계에서 40건을 확인한다\n2. 둘째 단계에서 70건을 확인한다\n",
    )?;
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .arg("report")
        .arg(&source)
        .arg(temp.join("output"))
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = fs::read_to_string(temp.join("output/report.html"))?;
    assert!(html.contains("<ul>") && (html.contains("<ol>") || html.contains("<ol ")));
    assert_eq!(html.matches("<li>").count(), 4);
    for fact in ["72%", "84%", "40건", "70건"] {
        assert!(html.contains(fact));
    }
    fs::remove_dir_all(temp)?;
    Ok(())
}
