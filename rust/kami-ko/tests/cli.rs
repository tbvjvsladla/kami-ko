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
    assert!(String::from_utf8(output.stdout)?.contains("verify-package"));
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
fn manifest_detects_changed_bytes_and_extra_files() -> Result<()> {
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = std::env::temp_dir().join(format!("kami-ko manifest {}-{id}", std::process::id()));
    fs::create_dir(&temp)?;
    fs::create_dir_all(temp.join("runtime"))?;
    fs::create_dir_all(temp.join("rust/kami-ko"))?;
    for name in [
        "SKILL.md",
        "runtime/pyproject.toml",
        "rust/kami-ko/Cargo.toml",
    ] {
        fs::write(temp.join(name), "fixture")?;
    }
    let invoke = |mode| {
        Command::new(support::binary())
            .arg("--root")
            .arg(&temp)
            .arg(mode)
            .output()
    };
    fs::write(
        temp.join("VERSION"),
        fs::read_to_string(support::root().join("VERSION"))?,
    )?;
    assert!(invoke("manifest")?.status.success());
    assert!(invoke("verify-package")?.status.success());
    fs::write(temp.join("SKILL.md"), "tampered")?;
    assert!(!invoke("verify-package")?.status.success());
    fs::write(temp.join("SKILL.md"), "fixture")?;
    fs::write(temp.join("extra.txt"), "unlisted")?;
    assert!(!invoke("verify-package")?.status.success());
    fs::write(temp.join("VERSION"), "stale-version")?;
    assert!(!invoke("manifest")?.status.success());
    assert!(!invoke("verify-package")?.status.success());
    fs::remove_dir_all(temp)?;
    Ok(())
}
