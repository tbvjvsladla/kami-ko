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
