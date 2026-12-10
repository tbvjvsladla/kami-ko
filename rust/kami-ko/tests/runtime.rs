//! 실제 라이브러리로 동적 글리프·누락 의존성·coverage 오탐·실패 경계를 검사한다.
#[path = "support/root.rs"]
mod support;
use serde_json::{Value, json};
use std::{
    error::Error,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn paths() -> Result<(PathBuf, PathBuf, PathBuf)> {
    let root = support::root();
    Ok((root.clone(), root.clone(), root.join("runtime")))
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn node_bin(runtime: &Path) -> Result<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["node.exe", "node"]
    } else {
        &["node"]
    };
    if let Some(raw) = std::env::var_os("KAMI_NODE").filter(|v| !v.is_empty()) {
        let candidate = PathBuf::from(&raw);
        if is_executable(&candidate) {
            return Ok(candidate);
        }
        let has_sep = candidate.components().count() > 1 || candidate.is_absolute();
        let path_match = if has_sep {
            None
        } else {
            candidate.to_str().and_then(|name| find_in_path(&[name]))
        };
        if let Some(found) = path_match {
            return Ok(found);
        }
        return Err(format!("유효하지 않은 KAMI_NODE: {}", candidate.display()).into());
    }
    if let Some(found) = find_in_path(names) {
        return Ok(found);
    }
    let legacy = runtime.join(if cfg!(windows) {
        "node/node.exe"
    } else {
        "node/bin/node"
    });
    if is_executable(&legacy) {
        return Ok(legacy);
    }
    Err("node (>=20) 실행 파일을 찾지 못했습니다".into())
}

fn call(cmd: &mut Command, input: &str) -> Result<Output> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin 없음")?
        .write_all(input.as_bytes())?;
    Ok(child.wait_with_output()?)
}
#[test]
fn dynamic_fonts_matrix_and_korean_render() -> Result<()> {
    let (_, skill, runtime) = paths()?;
    let formulas = [
        r"\mathbb{R}",
        r"\mathcal{L}",
        r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        r"\text{정확도 Accuracy}=\frac{a}{b}",
    ];
    let output = call(
        Command::new(node_bin(&runtime)?)
            .arg(skill.join("scripts/mathjax_svg.js"))
            .env("KAMI_RUNTIME_ROOT", &runtime),
        &serde_json::to_string(&formulas.map(|tex| json!({"tex":tex,"display":true})))?,
    )?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svgs: Vec<String> = serde_json::from_slice(&output.stdout)?;
    assert_eq!(svgs.len(), 4);
    assert!(
        svgs.iter()
            .all(|s| s.contains("<svg") && !s.contains("data-mjx-error"))
    );
    assert!(svgs[3].contains("Pretendard"));
    Ok(())
}
#[test]
fn invalid_math_and_absent_local_modules_fail() -> Result<()> {
    let (root, skill, runtime) = paths()?;
    for (tex, location) in [
        (r"\unknowncommand{x}", runtime.clone()),
        ("x", root.join("runtime/cache/nonexistent-runtime")),
    ] {
        let output = call(
            Command::new(node_bin(&runtime)?)
                .arg(skill.join("scripts/mathjax_svg.js"))
                .env("KAMI_RUNTIME_ROOT", location),
            &json!([{"tex":tex,"display":true}]).to_string(),
        )?;
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    Ok(())
}
#[test]
fn coverage_handles_korean_wrap_without_accepting_wrong_facts() -> Result<()> {
    let (_, skill, runtime) = paths()?;
    for (fact, html, missing) in [
        ("평가 E2E 결과", "<p>평가 E2E<br>결과</p>", false),
        ("62%", "<p><span>62</span><span>%</span></p>", false),
        ("62%", "<p>162%</p>", true),
        ("보존 수치", "<p hidden>보존 수치</p>", true),
        ("12 34", "<p>1234</p>", true),
    ] {
        let output=call(Command::new(runtime.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" })).arg("-IB").arg("-c").arg("import sys,json;sys.path.insert(0,sys.argv[1]);from content import coverage_issues;from html_visibility import visible_html_text;d=json.load(sys.stdin);print(json.dumps(coverage_issues({'fact':d['fact']},visible_html_text(d['html']))))").arg(skill.join("scripts")),&json!({"fact":fact,"html":html}).to_string())?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(
            !result[0].as_array().ok_or("issues 배열 없음")?.is_empty(),
            missing,
            "{fact}: {html}: {result}"
        );
    }
    Ok(())
}
#[test]
fn only_two_modes_and_local_templates() -> Result<()> {
    let (_, skill, runtime) = paths()?;
    let output=Command::new(runtime.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" })).args(["-IB","-c","import sys,json;sys.path.insert(0,sys.argv[1]);import shared;print(json.dumps({'modes':sorted(shared.public_document_template_kinds()),'schemas':shared.content_schema_types(),'templates':list(shared.HTML_TEMPLATES)}))"]).arg(skill.join("scripts")).output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(result["modes"], json!(["long-doc", "slides"]));
    assert_eq!(result["schemas"], json!(["long-doc", "slides"]));
    assert_eq!(
        result["templates"]
            .as_array()
            .ok_or("templates 없음")?
            .len(),
        4
    );
    Ok(())
}
#[test]
fn unsupported_mermaid_rejects_source() -> Result<()> {
    let (_, skill, runtime) = paths()?;
    let output = call(
        Command::new(node_bin(&runtime)?)
            .arg(skill.join("scripts/mermaid_render.mjs"))
            .env("KAMI_RUNTIME_ROOT", runtime),
        "pie title Unsupported\n\"A\" : 30\n\"B\" : 70\n",
    )?;
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    Ok(())
}
