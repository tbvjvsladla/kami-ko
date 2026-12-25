use crate::Result;
use chrono::{DateTime, FixedOffset, Utc};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn config(ctx: &crate::Context) -> Result<Value> {
    Ok(serde_yaml_ng::from_str(&fs::read_to_string(
        ctx.skill.join("config/package-naming.yaml"),
    )?)?)
}

fn subject(subject: &str) -> Result<String> {
    let normalized: String = subject
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    if normalized.trim().is_empty() || normalized == "." || normalized == ".." {
        return Err("subject는 비어 있거나 . 또는 ..일 수 없습니다".into());
    }
    Ok(normalized)
}

fn kst(at: Option<&str>) -> Result<DateTime<FixedOffset>> {
    let offset = FixedOffset::east_opt(9 * 3600).ok_or("KST offset 없음")?;
    match at {
        Some(value) => Ok(DateTime::parse_from_rfc3339(value)?.with_timezone(&offset)),
        None => Ok(Utc::now().with_timezone(&offset)),
    }
}

pub fn resolve(ctx: &crate::Context, original: &str, at: Option<&str>) -> Result<Value> {
    let config = config(ctx)?;
    let skill = config["skill"].as_str().ok_or("package skill 누락")?;
    let output_root = config["output_root"]
        .as_str()
        .ok_or("package output_root 누락")?;
    let normalized = subject(original)?;
    let timestamp = kst(at)?;
    let hour = timestamp.format("%y%m%d%H").to_string();
    let base_name = format!("{skill}_{hour}_{normalized}");
    // 독립 설치 위치와 사용자의 작업공간을 구별한다.
    let root = std::env::current_dir()?.join(output_root);
    let base_path = root.join(&base_name);
    let collision_expanded = base_path.exists();
    let folder_name = if collision_expanded {
        format!(
            "{skill}_{}_{normalized}",
            timestamp.format("%y%m%d%H_%M_%S")
        )
    } else {
        base_name
    };
    let path = root.join(&folder_name);
    if collision_expanded && path.exists() {
        return Err("같은 초에 이미 존재하는 산출물 패키지입니다".into());
    }
    Ok(json!({
        "original_subject": original,
        "normalized_subject": normalized,
        "kst_timestamp": timestamp.to_rfc3339(),
        "collision_expanded": collision_expanded,
        "folder_name": folder_name,
        "package_path": path,
    }))
}

pub fn create(ctx: &crate::Context, original: &str, at: Option<&str>) -> Result<(PathBuf, Value)> {
    let record = resolve(ctx, original, at)?;
    let path = PathBuf::from(record["package_path"].as_str().ok_or("package path 누락")?);
    fs::create_dir_all(path.parent().ok_or("package parent 없음")?)?;
    fs::create_dir(&path)?;
    fs::write(
        path.join("package-run.json"),
        serde_json::to_string_pretty(&record)?,
    )?;
    Ok((path, record))
}

/// 만드는 중인 패키지 폴더. 이름을 바꾸기 전에 멈추면 지운다.
struct Staging(PathBuf);

impl Staging {
    fn new(path: PathBuf) -> Result<Self> {
        fs::create_dir(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self(path))
    }

    fn publish(self, target: &Path) -> Result<()> {
        fs::rename(&self.0, target).map_err(|e| format!("{}: {e}", target.display()).into())
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if self.0.exists()
            && let Err(error) = fs::remove_dir_all(&self.0)
        {
            eprintln!("임시 폴더가 남았습니다: {}: {error}", self.0.display());
        }
    }
}

fn copy_folder(source: &Path, target: &Path) -> Result<()> {
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    for entry in fs::read_dir(source).map_err(|e| failed(source, e))? {
        let entry = entry.map_err(|e| failed(source, e))?;
        let (from, to) = (entry.path(), target.join(entry.file_name()));
        if !fs::metadata(&from).map_err(|e| failed(&from, e))?.is_dir() {
            fs::copy(&from, &to).map_err(|e| failed(&from, e))?;
            continue;
        }
        // 상위 폴더를 가리키는 링크를 따라가면 복사가 끝나지 않는다.
        if entry
            .file_type()
            .map_err(|e| failed(&from, e))?
            .is_symlink()
        {
            return Err(format!(
                "폴더를 가리키는 링크는 옮길 수 없습니다: {}",
                from.display()
            )
            .into());
        }
        fs::create_dir(&to).map_err(|e| failed(&to, e))?;
        copy_folder(&from, &to)?;
    }
    Ok(())
}

/// 발행할 수 있는 렌더의 기록.
struct Render {
    build: Value,
    /// `build.json`에서 Office 결과를 적은 키이자 파일의 확장자.
    office: &'static str,
    office_name: String,
}

impl Render {
    /// `build.json`과 세 산출물이 갖춰졌는지 확인한다.
    fn load(folder: &Path) -> Result<Self> {
        let record = folder.join("build.json");
        let raw = fs::read_to_string(&record).map_err(|e| format!("{}: {e}", record.display()))?;
        let build: Value =
            serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", record.display()))?;
        if build["deliver"]["ready"] != true {
            return Err(format!(
                "deliver.ready가 true인 렌더만 패키지로 확정합니다: {}",
                record.display()
            )
            .into());
        }
        let office = ["docx", "pptx"]
            .into_iter()
            .find(|key| build[key][key].is_string())
            .ok_or_else(|| format!("Office 파일 기록이 없습니다: {}", record.display()))?;
        let stem = build["form_spec"]["stem"].as_str().unwrap_or("report");
        let office_name = format!("{stem}.{office}");
        for name in [
            &format!("{stem}.html"),
            &format!("{stem}.pdf"),
            &office_name,
        ] {
            let path = folder.join(name);
            let meta = fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if !meta.is_file() || meta.len() == 0 {
                return Err(format!("산출물이 비었습니다: {}", path.display()).into());
            }
        }
        Ok(Self {
            build,
            office,
            office_name,
        })
    }

    /// 산출물 경로를 새 폴더로 고친 `build.json`의 내용.
    fn relocated(mut self, package: &Path) -> Value {
        self.build["output"] = json!(package);
        self.build[self.office][self.office] = json!(package.join(&self.office_name));
        self.build
    }
}

/// 렌더가 끝난 폴더를 정식 이름의 새 패키지로 복사한다. 원본 폴더는 그대로 둔다.
pub fn adopt(
    ctx: &crate::Context,
    source: &Path,
    original: &str,
    at: Option<&str>,
) -> Result<(PathBuf, Value)> {
    let source = fs::canonicalize(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let render = Render::load(&source)?;
    let record = resolve(ctx, original, at)?;
    let path = PathBuf::from(record["package_path"].as_str().ok_or("package path 누락")?);
    let folder_name = record["folder_name"].as_str().ok_or("folder name 누락")?;
    let root = path.parent().ok_or("package parent 없음")?;
    let real_root = if root.exists() {
        fs::canonicalize(root)?
    } else {
        root.to_path_buf()
    };
    if real_root.starts_with(&source) {
        return Err(format!(
            "패키지를 만들 {}가 원본 폴더 안에 있습니다. 렌더를 별도 폴더에 두세요: {}",
            root.display(),
            source.display()
        )
        .into());
    }
    fs::create_dir_all(root)?;
    let staging = Staging::new(root.join(format!(".{folder_name}.{}", std::process::id())))?;
    copy_folder(&source, &staging.0)?;
    for (name, value) in [
        ("build.json", &render.relocated(&path)),
        ("package-run.json", &record),
    ] {
        fs::write(staging.0.join(name), serde_json::to_string_pretty(value)?)?;
    }
    staging.publish(&path)?;
    Ok((path, record))
}

pub fn source_subject(source: &Path) -> Result<String> {
    source
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_owned)
        .ok_or_else(|| "입력 파일명에서 subject를 만들 수 없습니다".into())
}

#[cfg(test)]
mod tests {
    use super::subject;
    #[test]
    fn preserves_korean_and_spaces() {
        assert_eq!(subject("원본 한글 제목").unwrap(), "원본 한글 제목");
    }
    #[test]
    fn replaces_only_path_forbidden_characters() {
        assert_eq!(subject("가/나:다").unwrap(), "가_나_다");
    }
    #[test]
    fn rejects_empty_and_dot_subjects() {
        for value in ["", "   ", ".", ".."] {
            assert!(subject(value).is_err());
        }
    }
}
