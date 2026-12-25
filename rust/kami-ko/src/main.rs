//! 두 문서 모드의 프로젝트 전용 실행 진입점.
mod chart;
mod compose;
mod deliver;
mod form_spec;
mod geometry;
mod hangul;
mod inventory;
mod package;
mod process;
mod report;
mod report_blocks;
mod slides;
mod visual;
use base64::Engine;
pub use process::call;
use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const VERSION: &str = include_str!("../../../VERSION");

pub struct Context {
    pub project: PathBuf,
    pub runtime: PathBuf,
    pub skill: PathBuf,
    pub python: PathBuf,
    pub node: PathBuf,
    pub font_config: PathBuf,
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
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

fn find_node(runtime: &Path) -> Result<PathBuf> {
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
        return Err(format!(
            "KAMI_NODE 경로가 실행 가능한 node가 아닙니다: {}",
            candidate.display()
        )
        .into());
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
    Err(
        "node (>=20) 실행 파일을 찾지 못했습니다. Node.js 20+를 설치하거나 KAMI_NODE를 지정한 뒤 scripts/setup.sh 또는 setup.ps1을 실행하세요."
            .into(),
    )
}

fn find_npm(node: &Path) -> Result<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["npm.cmd", "npm.exe", "npm"]
    } else {
        &["npm"]
    };
    if let Some(dir) = node.parent() {
        for name in names {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Ok(candidate);
            }
        }
    }
    find_in_path(names).ok_or_else(|| {
        "npm 실행 파일을 찾지 못했습니다. Node.js/npm 설치 상태를 확인하세요.".into()
    })
}

#[cfg(unix)]
fn stage_fonts(source_fonts: &Path, staged_fonts: &Path) -> Result<()> {
    use std::io::ErrorKind;
    use std::os::unix::fs::symlink;

    fs::create_dir_all(staged_fonts)?;
    for item in fs::read_dir(source_fonts)? {
        let item = item?;
        let src = item.path();
        let is_ttf = src
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf"));
        if !is_ttf || !src.is_file() {
            continue;
        }
        let dst = staged_fonts.join(item.file_name());
        let needs_link = match fs::symlink_metadata(&dst) {
            Ok(meta) if meta.file_type().is_symlink() => fs::read_link(&dst)
                .map(|target| target != src)
                .unwrap_or(true),
            Ok(_) => true,
            Err(err) if err.kind() == ErrorKind::NotFound => true,
            Err(err) => return Err(err.into()),
        };
        if needs_link {
            match fs::remove_file(&dst) {
                Ok(()) => {}
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
            match symlink(&src, &dst) {
                Ok(()) => {}
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(())
}

impl Context {
    fn new() -> Result<Self> {
        let project = inventory::root()?;
        let runtime = project.join("runtime");
        let skill = project.clone();
        let python = runtime.join(if cfg!(windows) {
            ".venv/Scripts/python.exe"
        } else {
            ".venv/bin/python"
        });
        if !python.is_file() {
            return Err(
                "패키지 Python runtime(.venv)이 없습니다. README의 scripts/setup.sh 또는 setup.ps1을 실행하세요."
                    .into(),
            );
        }
        let node = find_node(&runtime)?;
        let cache = runtime.join("cache");
        fs::create_dir_all(cache.join("fontconfig"))?;
        let font_config = cache.join("fonts.conf");
        let system_config = if cfg!(windows) {
            std::env::var_os("KAMI_NATIVE_BIN")
                .map(PathBuf::from)
                .and_then(|p| p.parent().map(|p| p.join("etc/fonts/fonts.conf")))
                .ok_or("Windows는 KAMI_NATIVE_BIN에 UCRT64 bin 경로가 필요합니다")?
        } else {
            PathBuf::from("/etc/fonts/fonts.conf")
        };
        let font_path = |p: &Path| esc(&p.to_string_lossy().replace('\\', "/"));
        #[cfg(unix)]
        let directories = {
            let staged = cache.join("fonts");
            stage_fonts(&skill.join("assets/fonts"), &staged)?;
            format!(
                "<dir>{}</dir><cachedir>{}</cachedir>",
                font_path(&staged),
                font_path(&cache.join("fontconfig"))
            )
        };
        // Let Windows Fontconfig resolve the package path in its native encoding.
        #[cfg(windows)]
        let directories = r#"<dir prefix="relative">../../assets/fonts</dir><cachedir prefix="xdg">fontconfig</cachedir>"#;
        let font_conf_xml = format!(
            r#"<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig><include ignore_missing="yes">{}</include>{directories}<alias><family>sans-serif</family><prefer><family>Pretendard</family></prefer></alias><alias><family>monospace</family><prefer><family>D2Coding</family></prefer></alias></fontconfig>"#,
            font_path(&system_config)
        );
        if fs::read_to_string(&font_config).ok().as_deref() != Some(font_conf_xml.as_str()) {
            fs::write(&font_config, &font_conf_xml)?;
        }
        Ok(Self {
            project,
            runtime,
            skill,
            python,
            node,
            font_config,
        })
    }

    pub fn command(&self, program: impl AsRef<std::ffi::OsStr>, seconds: u32) -> Command {
        let mut cmd = Command::new(program);
        cmd.env("KAMI_TIMEOUT_SECONDS", seconds.to_string())
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONNOUSERSITE", "1")
            .env_remove("PYTHONPATH")
            .env_remove("NODE_PATH")
            .env("KAMI_PROJECT_ROOT", &self.project)
            .env("KAMI_RUNTIME_ROOT", &self.runtime)
            .env("KAMI_NODE", &self.node)
            .env("FONTCONFIG_FILE", &self.font_config)
            .env("XDG_CACHE_HOME", self.runtime.join("cache"))
            .env("PUPPETEER_CACHE_DIR", self.runtime.join("browser-cache"));
        // Force Pango/librsvg on Windows to resolve bundled fonts via Fontconfig (FONTCONFIG_FILE).
        #[cfg(windows)]
        cmd.env("PANGOCAIRO_BACKEND", "fc");
        let mut paths = vec![self.node.parent().unwrap_or(&self.runtime).to_path_buf()];
        if let Some(native) = std::env::var_os("KAMI_NATIVE_BIN") {
            paths.push(native.into());
        }
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        if let Ok(path) = std::env::join_paths(paths) {
            cmd.env("PATH", path);
        }
        cmd
    }

    pub fn adapter(&self, mode: &str, args: &[&Path], input: Option<&str>) -> Result<String> {
        let mut cmd = self.command(&self.python, 300);
        cmd.arg(self.skill.join("scripts/library_adapter.py"))
            .arg(mode)
            .arg(&self.skill);
        cmd.args(args);
        call(&mut cmd, input)
    }

    /// 배포용 Pretendard Regular·Bold를 완성한 DOCX나 PPTX에 내장한다.
    pub fn embed_fonts(&self, office: &Path) -> Result<()> {
        self.adapter("embed-fonts", &[office], None)?;
        Ok(())
    }

    pub fn pandoc(&self, args: &[&str], input: &str) -> Result<String> {
        let info: Value = serde_json::from_str(&self.adapter("paths", &[], None)?)?;
        let path = info["pandoc"].as_str().ok_or("프로젝트 Pandoc 없음")?;
        if !Path::new(path).starts_with(&self.runtime) {
            return Err("Pandoc이 프로젝트 환경 밖에 있습니다".into());
        }
        call(self.command(path, 180).args(args), Some(input))
    }

    pub fn base64(&self, path: &Path) -> Result<String> {
        Ok(base64::engine::general_purpose::STANDARD.encode(fs::read(path)?))
    }

    pub fn mermaid(&self, code: &str, path: &Path) -> Result<()> {
        fs::write(path.with_extension("mmd"), code)?;
        let raw = call(
            self.command(&self.node, 40)
                .arg(self.skill.join("scripts/mermaid_render.mjs")),
            Some(code),
        )?;
        fs::write(path.with_extension("raw.svg"), &raw)?;
        let clean = self.adapter("normalize", &[], Some(&raw))?;
        fs::write(path, clean)?;
        call(
            self.command(native("rsvg-convert"), 45)
                .args(["--format", "svg", "-o"])
                .arg(path.with_extension("print.svg"))
                .arg(path),
            None,
        )?;
        call(
            self.command(native("rsvg-convert"), 45)
                .args(["-z", "3", "-o"])
                .arg(path.with_extension("png"))
                .arg(path),
            None,
        )?;
        Ok(())
    }

    fn doctor(&self) -> Result<Value> {
        let python: Value = serde_json::from_str(&self.adapter("doctor", &[], None)?)?;
        let mut node: Value = serde_json::from_str(&call(
            self.command(&self.node, 45)
                .arg(self.skill.join("scripts/runtime_probe.mjs")),
            None,
        )?)?;
        let npm = find_npm(&self.node)?;
        node["npm"] = json!({
            "path": npm,
            "version": call(self.command(&npm, 20).arg("--version"), None)?.trim()
        });
        let mut native = serde_json::Map::new();
        for (name, command, arg) in [
            ("librsvg", "rsvg-convert", "--version"),
            ("fontconfig", "fc-match", "Pretendard"),
            ("fontconfig_mono", "fc-match", "D2Coding"),
        ] {
            native.insert(
                name.into(),
                json!(call(self.command(crate::native(command), 20).arg(arg), None)?.trim()),
            );
        }
        Ok(
            json!({"project":self.project,"skill":self.skill,"python":python,"node":node,"native":native}),
        )
    }
}

pub fn native(name: &str) -> PathBuf {
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    };
    std::env::var_os("KAMI_NATIVE_BIN")
        .map(|p| PathBuf::from(p).join(&executable))
        .unwrap_or_else(|| executable.into())
}

pub fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 값이 없는 옵션을 인자에서 꺼낸다. 그 옵션을 쓰지 않는 명령에서는 오류다.
fn take_flag(args: &mut Vec<String>, flag: &str, commands: &[&str]) -> Result<bool> {
    let Some(position) = args.iter().position(|value| value == flag) else {
        return Ok(false);
    };
    if !commands.contains(&args[0].as_str()) {
        return Err(format!(
            "{flag} 옵션은 {} 명령에서만 사용할 수 있습니다.",
            commands.join(", ")
        )
        .into());
    }
    args.remove(position);
    Ok(true)
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--root") {
        // Root override is passed explicitly, never written into a global profile.
        let root = args.get(1).ok_or("--root 뒤에 패키지 경로가 필요합니다")?;
        inventory::set_root(PathBuf::from(root))?;
        args.drain(..2);
    }
    if args.is_empty() || args[0] == "--help" {
        println!(
            "kami-ko {}: [--root PACKAGE] doctor | report INPUT.md OUTPUT [--form-spec SPEC.json] [--docx-marks] [--docx-landscape] [--embed-fonts] | package-path SUBJECT [--at RFC3339] | prepare-package SUBJECT [--at RFC3339] | report-package INPUT.md [SUBJECT] [--at RFC3339] [--form-spec SPEC.json] [--docx-marks] [--docx-landscape] [--embed-fonts] | adopt-package DIR SUBJECT [--at RFC3339] | slides DECK | compose SPEC.json OUTPUT [--embed-fonts] | extract-slides INPUT.md OUTPUT.json | import-pptx INPUT.pptx OUTPUT | inspect OUTPUT | browser-check OUTPUT | check-content CONTENT.json OUTPUT.html | check-facts report|slides FACTS.json OUTPUT.html | visual CONTRACT.json OUTPUT.svg | chart SPEC.json OUTPUT.svg | code-block SPEC.json OUTPUT.svg | mermaid INPUT.mmd OUTPUT.svg",
            VERSION.trim()
        );
        return Ok(());
    }
    if args[0] == "chart" && args.len() == 3 {
        // 차트 생성은 순수 계산이라 패키지 runtime 없이도 동작한다.
        let result = visual::chart(Path::new(&args[1]), Path::new(&args[2]))?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let mut form_spec: Option<PathBuf> = None;
    if let Some(pos) = args.iter().position(|value| value == "--form-spec") {
        if !matches!(
            args.first().map(String::as_str),
            Some("report" | "report-package")
        ) {
            return Err(
                "--form-spec 옵션은 report 또는 report-package 명령에서만 사용할 수 있습니다."
                    .into(),
            );
        }
        let spec_path = args
            .get(pos + 1)
            .ok_or("--form-spec 뒤에 JSON 파일 경로가 필요합니다")?;
        form_spec = Some(PathBuf::from(spec_path));
        args.drain(pos..=pos + 1);
    }
    const REPORT: &[&str] = &["report", "report-package"];
    let embed_fonts = take_flag(
        &mut args,
        "--embed-fonts",
        &["report", "report-package", "compose"],
    )?;
    let options = report::Options {
        form_spec,
        docx_marks: take_flag(&mut args, "--docx-marks", REPORT)?,
        docx_landscape: take_flag(&mut args, "--docx-landscape", REPORT)?,
        embed_fonts,
    };
    if options.docx_marks && options.form_spec.is_none() {
        return Err(
            "--docx-marks로 넣을 값은 form-spec에 있습니다. --form-spec SPEC.json을 함께 주세요."
                .into(),
        );
    }
    let ctx = Context::new()?;
    let result = match args.first().map(String::as_str) {
        Some("doctor") if args.len() == 1 => ctx.doctor()?,
        Some("report") if args.len() == 3 => report::build(&ctx, Path::new(&args[1]), Path::new(&args[2]), &options)?,
        Some("package-path") if args.len() == 2 || args.len() == 4 && args[2] == "--at" => package::resolve(&ctx, &args[1], args.get(3).map(String::as_str))?,
        Some("prepare-package") if args.len() == 2 || args.len() == 4 && args[2] == "--at" => { let (path, record) = package::create(&ctx, &args[1], args.get(3).map(String::as_str))?; json!({"package_path":path,"record":record}) },
        Some("adopt-package") if args.len() == 3 || args.len() == 5 && args[3] == "--at" => { let (path, record) = package::adopt(&ctx, Path::new(&args[1]), &args[2], args.get(4).map(String::as_str))?; json!({"package_path":path,"record":record}) },
        Some("report-package") if args.len() == 2 || args.len() == 3 && args[2] != "--at" || args.len() == 4 && args[2] == "--at" || args.len() == 5 && args[2] != "--at" && args[3] == "--at" => {
            let source = Path::new(&args[1]);
            let subject = match args.get(2).filter(|value| *value != "--at") {
                Some(value) => value.clone(),
                None => package::source_subject(source)?,
            };
            if let Some(spec) = options.form_spec.as_deref() {
                form_spec::LoadedFormSpec::load(spec)?;
            }
            let at_index = args.iter().position(|value| value == "--at");
            let (path, record) = package::create(&ctx, &subject, at_index.and_then(|i| args.get(i + 1)).map(String::as_str))?;
            let mut result = report::build(&ctx, source, &path, &options)?;
            result["package"] = record;
            result
        },
        Some("slides") if args.len() == 2 => slides::build(&ctx, Path::new(&args[1]))?,
        Some("compose") if args.len() == 3 => compose::build(&ctx, Path::new(&args[1]), Path::new(&args[2]), embed_fonts)?,
        Some("extract-slides") if args.len() == 3 => slides::extract(Path::new(&args[1]), Path::new(&args[2]))?,
        Some("import-pptx") if args.len() == 3 => serde_json::from_str(&ctx.adapter("import-pptx", &[Path::new(&args[1]),Path::new(&args[2])], None)?)?,
        Some("fixture-pptx") if args.len() == 3 => serde_json::from_str(&ctx.adapter("import-fixture", &[Path::new(&args[1]),Path::new(&args[2])], None)?)?,
        Some("inspect") if args.len() == 2 => serde_json::from_str(&ctx.adapter("inspect", &[Path::new(&args[1])], None)?)?,
        Some("browser-check") if args.len()>=2 => {let mut reports=Vec::<Value>::new(); for dir in &args[1..]{reports.push(serde_json::from_str(&call(ctx.command(&ctx.node,300).arg(ctx.skill.join("scripts/browser_check.mjs")).arg(dir),None)?)?);}json!(reports)},
        Some("check-facts") if args.len() == 4 && matches!(args[1].as_str(), "report" | "slides") => {
            let html = Path::new(&args[3]);
            let mut checks = deliver::Delivery::default();
            checks.scan_html(&fs::read_to_string(html)?);
            checks.facts(&ctx, &fs::read_to_string(&args[2]), html, &args[1]);
            json!({"scope":"facts","deliver":checks.finish()})
        },
        Some("check-content") if args.len() == 3 => serde_json::from_str(&ctx.adapter("check-content", &[Path::new(&args[1]), Path::new(&args[2])], None)?)?,
        Some("mermaid") if args.len() == 3 => { ctx.mermaid(&fs::read_to_string(&args[1])?, Path::new(&args[2]))?; json!({"svg":args[2]}) },
        Some("code-block") if args.len() == 3 => visual::code_block(&ctx, Path::new(&args[1]), Path::new(&args[2]))?,
        Some("visual") if args.len() == 3 => { let (v,w,h)=visual::prepare(&ctx,Path::new(&args[1]),Path::new(&args[2]))?; json!({"kind":v.kind,"width":w,"height":h,"svg":args[2]}) },
        _ => return Err("명령이나 인자가 잘못되었습니다. --help로 report, slides, compose, visual, chart, code-block, package-path, prepare-package, report-package, adopt-package 등의 사용법을 확인하세요.".into()),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
