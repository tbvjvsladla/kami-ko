use crate::Result;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

static ROOT: OnceLock<PathBuf> = OnceLock::new();

pub fn set_root(path: PathBuf) -> Result<()> {
    ROOT.set(path)
        .map_err(|_| "root가 이미 지정되었습니다".into())
}

fn valid(path: &Path) -> bool {
    path.join("SKILL.md").is_file()
        && path.join("runtime/pyproject.toml").is_file()
        && path.join("rust/kami-ko/Cargo.toml").is_file()
}

fn canonical(path: &Path) -> Result<PathBuf> {
    let resolved = fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        // Native tools and file URLs need ordinary drive/UNC paths, not \\?\ prefixes.
        let text = resolved.to_str().ok_or("패키지 경로 인코딩 오류")?;
        if let Some(tail) = text.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{tail}")));
        }
        if let Some(tail) = text.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(tail));
        }
    }
    Ok(resolved)
}

pub fn root() -> Result<PathBuf> {
    if let Some(path) = ROOT
        .get()
        .cloned()
        .or_else(|| std::env::var_os("KAMI_KO_ROOT").map(PathBuf::from))
    {
        if !valid(&path) {
            return Err(
                format!("유효한 kami-ko 패키지 root가 아닙니다: {}", path.display()).into(),
            );
        }
        return canonical(&path);
    }
    let executable = std::env::current_exe()?;
    for ancestor in executable.ancestors().skip(1) {
        if valid(ancestor) {
            return canonical(ancestor);
        }
    }
    Err("패키지 root를 찾지 못했습니다. --root PACKAGE 또는 KAMI_KO_ROOT를 지정하세요.".into())
}
