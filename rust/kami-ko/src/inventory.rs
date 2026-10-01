use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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

// Only these exact generated locations are excluded. Unknown files remain detectable.
const EXCLUDES: &[&str] = &[
    "PACKAGE_MANIFEST.json",
    ".git",
    "target",
    "Generation_docs",
    "runtime/.venv",
    "runtime/node",
    "runtime/node_modules",
    "runtime/browser-cache",
    "runtime/cache",
    "runtime/uv-cache",
    "runtime/npm-cache",
    "runtime/downloads",
    "runtime/python",
];
fn excluded(path: &str) -> bool {
    EXCLUDES
        .iter()
        .any(|x| path == *x || path.starts_with(&format!("{x}/")))
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Entry {
    path: String,
    bytes: u64,
    mode: u32,
    sha256: String,
}
// Git and archives preserve executable classification, not the creator's umask.
fn canonical_mode(mode: u32) -> u32 {
    if mode & 0o111 != 0 { 0o755 } else { 0o644 }
}
fn collect(root: &Path, dir: &Path, entries: &mut Vec<Entry>) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let relative = path
            .strip_prefix(root)?
            .to_str()
            .ok_or("UTF-8 경로가 아닙니다")?
            .replace('\\', "/");
        if excluded(&relative) {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            return Err(format!("배포 파일에 심볼릭 링크가 있습니다: {relative}").into());
        }
        if meta.is_dir() {
            collect(root, &path, entries)?;
        } else if meta.is_file() {
            #[cfg(unix)]
            let mode = {
                use std::os::unix::fs::PermissionsExt;
                canonical_mode(meta.permissions().mode())
            };
            #[cfg(windows)]
            let mode = 0o644;
            entries.push(Entry {
                path: relative,
                bytes: meta.len(),
                mode,
                sha256: format!("{:x}", Sha256::digest(fs::read(path)?)),
            });
        } else {
            return Err("일반 파일이 아닌 배포 항목".into());
        }
    }
    Ok(())
}
pub fn manifest(write: bool) -> Result<Value> {
    let root = root()?;
    let version = fs::read_to_string(root.join("VERSION"))?.trim().to_owned();
    if version != crate::VERSION.trim() {
        return Err("실행기와 VERSION이 다릅니다. 현재 소스로 다시 빌드하세요.".into());
    }
    let mut entries = Vec::new();
    collect(&root, &root, &mut entries)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let target = root.join("PACKAGE_MANIFEST.json");
    if write {
        let value = json!({"manifest_version":"1.1.0","mode_policy":"executable-bit-v1","package":"kami-ko","version":version,
            "inventory_excludes":EXCLUDES,"file_count":entries.len(),"files":entries});
        fs::write(target, serde_json::to_string_pretty(&value)? + "\n")?;
        return Ok(json!({"written":true,"file_count":entries.len()}));
    }
    let value: Value = serde_json::from_slice(&fs::read(target)?)?;
    let mut expected: Vec<Entry> = serde_json::from_value(value["files"].clone())?;
    if value["manifest_version"] != "1.1.0"
        || value["mode_policy"] != "executable-bit-v1"
        || value["package"] != "kami-ko"
        || value["version"] != version
        || value["file_count"].as_u64() != Some(expected.len() as u64)
        || value["inventory_excludes"] != json!(EXCLUDES)
    {
        return Err("manifest 헤더 불일치".into());
    }
    if expected
        .iter()
        .any(|item| item.mode != canonical_mode(item.mode))
    {
        return Err("manifest mode는 0644 또는 0755여야 합니다".into());
    }
    // Windows does not preserve POSIX mode bits. Hash, bytes and full set still match.
    if cfg!(windows) {
        for item in &mut expected {
            item.mode = 0o644;
        }
    }
    if entries != expected {
        return Err("배포 파일 집합·크기·mode·SHA-256 불일치".into());
    }
    Ok(
        json!({"verified":true,"file_count":entries.len(),"mode_policy":"executable-bit-v1","posix_modes_checked":cfg!(unix),"signature":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_only_generated_subtrees() {
        assert!(excluded("runtime/.venv/bin/python"));
        assert!(!excluded("runtime/uv.lock"));
        assert!(!excluded("references/cache.md"));
        assert!(!excluded("runtime/.venv-backdoor"));
    }
}
