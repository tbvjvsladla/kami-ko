//! 두 문서 모드의 프로젝트 전용 실행 진입점.
mod chart;
mod deliver;
mod geometry;
mod hangul;
mod inventory;
mod package;
mod process;
mod report;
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
        let node = runtime.join(if cfg!(windows) {
            "node/node.exe"
        } else {
            "node/bin/node"
        });
        if !python.is_file() || !node.is_file() {
            return Err(
                "패키지 runtime이 없습니다. README의 scripts/setup.sh 또는 setup.ps1을 실행하세요."
                    .into(),
            );
        }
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
        fs::write(
            &font_config,
            format!(
                "<?xml version=\"1.0\"?><!DOCTYPE fontconfig SYSTEM \"fonts.dtd\"><fontconfig><include ignore_missing=\"yes\">{}</include><dir>{}</dir><cachedir>{}</cachedir><alias><family>sans-serif</family><prefer><family>Pretendard</family></prefer></alias></fontconfig>",
                font_path(&system_config),
                font_path(&skill.join("assets/fonts")),
                font_path(&cache.join("fontconfig"))
            ),
        )?;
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
        let npm = self.runtime.join(if cfg!(windows) {
            "node/node_modules/npm/bin/npm-cli.js"
        } else {
            "node/lib/node_modules/npm/bin/npm-cli.js"
        });
        node["npm"] = json!({
            "path": npm,
            "version": call(self.command(&self.node, 20).arg(&npm).arg("--version"), None)?.trim()
        });
        let mut native = serde_json::Map::new();
        for (name, command, arg) in [
            ("librsvg", "rsvg-convert", "--version"),
            ("fontconfig", "fc-match", "Pretendard"),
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

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--root") {
        // Root override is passed explicitly, never written into a global profile.
        let root = args.get(1).ok_or("--root 뒤에 패키지 경로가 필요합니다")?;
        inventory::set_root(PathBuf::from(root))?;
        args.drain(..2);
    }
    if args
        .first()
        .is_some_and(|s| s == "manifest" || s == "verify-package")
    {
        let value = inventory::manifest(args[0] == "manifest")?;
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    if args.is_empty() || args[0] == "--help" {
        println!(
            "kami-ko {}: [--root PACKAGE] doctor | report INPUT.md OUTPUT | package-path SUBJECT [--at RFC3339] | prepare-package SUBJECT [--at RFC3339] | report-package INPUT.md [SUBJECT] [--at RFC3339] | slides DECK | extract-slides INPUT.md OUTPUT.json | import-pptx INPUT.pptx OUTPUT | inspect OUTPUT | browser-check OUTPUT | check-content CONTENT.json OUTPUT.html | visual CONTRACT.json OUTPUT.svg | chart SPEC.json OUTPUT.svg | mermaid INPUT.mmd OUTPUT.svg | verify-package",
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
    let ctx = Context::new()?;
    let result = match args.first().map(String::as_str) {
        Some("doctor") if args.len() == 1 => ctx.doctor()?,
        Some("report") if args.len() == 3 => report::build(&ctx, Path::new(&args[1]), Path::new(&args[2]))?,
        Some("package-path") if args.len() == 2 || args.len() == 4 && args[2] == "--at" => package::resolve(&ctx, &args[1], args.get(3).map(String::as_str))?,
        Some("prepare-package") if args.len() == 2 || args.len() == 4 && args[2] == "--at" => { let (path, record) = package::create(&ctx, &args[1], args.get(3).map(String::as_str))?; json!({"package_path":path,"record":record}) },
        Some("report-package") if args.len() == 2 || args.len() == 3 && args[2] != "--at" || args.len() == 4 && args[2] == "--at" || args.len() == 5 && args[2] != "--at" && args[3] == "--at" => {
            let source = Path::new(&args[1]);
            let subject = match args.get(2).filter(|value| *value != "--at") {
                Some(value) => value.clone(),
                None => package::source_subject(source)?,
            };
            let at_index = args.iter().position(|value| value == "--at");
            let (path, record) = package::create(&ctx, &subject, at_index.and_then(|i| args.get(i + 1)).map(String::as_str))?;
            let mut result = report::build(&ctx, source, &path)?;
            result["package"] = record;
            result
        },
        Some("slides") if args.len() == 2 => slides::build(&ctx, Path::new(&args[1]))?,
        Some("extract-slides") if args.len() == 3 => slides::extract(Path::new(&args[1]), Path::new(&args[2]))?,
        Some("import-pptx") if args.len() == 3 => serde_json::from_str(&ctx.adapter("import-pptx", &[Path::new(&args[1]),Path::new(&args[2])], None)?)?,
        Some("fixture-pptx") if args.len() == 3 => serde_json::from_str(&ctx.adapter("import-fixture", &[Path::new(&args[1]),Path::new(&args[2])], None)?)?,
        Some("inspect") if args.len() == 2 => serde_json::from_str(&ctx.adapter("inspect", &[Path::new(&args[1])], None)?)?,
        Some("browser-check") if args.len()>=2 => {let mut reports=Vec::<Value>::new(); for dir in &args[1..]{reports.push(serde_json::from_str(&call(ctx.command(&ctx.node,300).arg(ctx.skill.join("scripts/browser_check.mjs")).arg(dir),None)?)?);}json!(reports)},
        Some("check-content") if args.len() == 3 => serde_json::from_str(&ctx.adapter("check-content", &[Path::new(&args[1]), Path::new(&args[2])], None)?)?,
        Some("mermaid") if args.len() == 3 => { ctx.mermaid(&fs::read_to_string(&args[1])?, Path::new(&args[2]))?; json!({"svg":args[2]}) },
        Some("visual") if args.len() == 3 => { let (v,w,h)=visual::prepare(&ctx,Path::new(&args[1]),Path::new(&args[2]))?; json!({"kind":v.kind,"width":w,"height":h,"svg":args[2]}) },
        _ => return Err("명령이나 인자가 잘못되었습니다. --help로 report, slides, visual, chart, package-path, prepare-package, report-package 등의 사용법을 확인하세요.".into()),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
