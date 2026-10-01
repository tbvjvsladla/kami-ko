//! 설치 폴더 밖의 작업공간에서 KST 명명·충돌·dry-run의 실제 효과를 검사한다.
mod support;
use serde_json::Value;
use std::{
    error::Error,
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn invoke(workspace: &Path, args: &[&str]) -> Result<Value> {
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .args(args)
        .current_dir(workspace)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}
#[test]
fn dry_run_and_collision_stay_in_the_caller_workspace() -> Result<()> {
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let workspace =
        std::env::temp_dir().join(format!("kami 명명 경로 {}-{id}", std::process::id()));
    fs::create_dir(&workspace)?;
    let at = "2026-10-01T05:30:45Z";
    let args = ["package-path", "한글 원고/표:결과", "--at", at];
    let record = invoke(&workspace, &args)?;
    let folder = "kami-ko_26100114_한글 원고_표_결과";
    assert_eq!(record["folder_name"], folder);
    assert_eq!(record["kst_timestamp"], "2026-10-01T14:30:45+09:00");
    assert_eq!(
        record["package_path"],
        workspace
            .join("Generation_docs")
            .join(folder)
            .to_string_lossy()
            .as_ref()
    );
    assert!(
        !workspace.join("Generation_docs").exists(),
        "dry-run은 파일을 생성하지 않아야 한다"
    );
    let first = invoke(
        &workspace,
        &["prepare-package", "한글 원고/표:결과", "--at", at],
    )?;
    let first_path = first["package_path"].as_str().ok_or("패키지 경로 없음")?;
    assert!(Path::new(first_path).join("package-run.json").is_file());
    fs::write(Path::new(first_path).join("preserved.txt"), "첫 결과 보존")?;
    let second = invoke(&workspace, &args)?;
    assert_eq!(
        second["folder_name"],
        "kami-ko_26100114_30_45_한글 원고_표_결과"
    );
    assert_eq!(second["collision_expanded"], true);
    invoke(
        &workspace,
        &["prepare-package", "한글 원고/표:결과", "--at", at],
    )?;
    let output = Command::new(support::binary())
        .arg("--root")
        .arg(support::root())
        .args(args)
        .current_dir(&workspace)
        .output()?;
    assert!(
        !output.status.success(),
        "동일 초의 두 번째 충돌은 덮어쓰지 않는다"
    );
    assert_eq!(
        fs::read_to_string(Path::new(first_path).join("preserved.txt"))?,
        "첫 결과 보존"
    );
    fs::remove_dir_all(workspace)?;
    Ok(())
}
