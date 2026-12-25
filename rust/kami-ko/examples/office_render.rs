//! Windows Office의 COM 전문 API로 실제 최종 파일을 PDF 렌더한다.
//! 파일 탐색·실행·결과 계약은 Rust, PowerShell은 COM 호출 경계에만 사용한다.
use std::{error::Error, fs, path::PathBuf, process::Command};
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}
fn main() -> Result<(), Box<dyn Error>> {
    let input = fs::canonicalize(
        std::env::args()
            .nth(1)
            .ok_or("사용법: office_render 입력.docx|pptx 출력폴더")?,
    )?;
    let out = PathBuf::from(std::env::args().nth(2).ok_or("출력폴더 필요")?);
    fs::create_dir_all(&out)?;
    let out = fs::canonicalize(out)?;
    let windows = |p: &std::path::Path| -> Result<String, Box<dyn Error>> {
        let o = Command::new("wslpath").arg("-w").arg(p).output()?;
        if !o.status.success() {
            return Err("Windows 경로 변환 실패".into());
        }
        Ok(String::from_utf8(o.stdout)?.trim().to_owned())
    };
    let target = out
        .join(input.file_stem().ok_or("파일명 없음")?)
        .with_extension("pdf");
    if target.exists() {
        return Err("렌더 PDF가 이미 있습니다".into());
    }
    let source = quoted(&windows(&input)?);
    let dest = quoted(&windows(&target)?);
    let operation = match input.extension().and_then(|s| s.to_str()) {
        Some("docx") => format!(
            "$app=New-Object -ComObject Word.Application; $app.Visible=$false; $app.DisplayAlerts=0; try {{ $doc=$app.Documents.Open({source},$false,$true); $doc.ExportAsFixedFormat({dest},17); $version=$app.Version; $doc.Close(0) }} finally {{ $app.Quit() }}"
        ),
        Some("pptx") => format!(
            "$app=New-Object -ComObject PowerPoint.Application; try {{ $doc=$app.Presentations.Open({source},$true,$false,$false); $doc.SaveAs({dest},32); $version=$app.Version; $doc.Close() }} finally {{ $app.Quit() }}"
        ),
        _ => return Err("DOCX/PPTX만 지원합니다".into()),
    };
    let project = match std::env::var_os("KAMI_KO_ROOT") {
        Some(path) => PathBuf::from(path),
        None => std::env::current_exe()?
            .ancestors()
            .find(|p| p.join("SKILL.md").is_file() && p.join("runtime/pyproject.toml").is_file())
            .ok_or("패키지 root 없음")?
            .to_path_buf(),
    };
    let fonts = project.join("assets/fonts");
    let mut font_paths = Vec::new();
    for face in ["Regular", "Medium", "SemiBold", "Bold"] {
        font_paths.push(quoted(&windows(
            &fonts.join(format!("Pretendard-{face}.ttf")),
        )?));
    }
    for face in ["Regular", "Bold"] {
        font_paths.push(quoted(&windows(
            &fonts.join(format!("D2Coding-{face}.ttf")),
        )?));
    }
    // 세션 글꼴은 검증 중에만 등록한다. 사용자 Font 폴더·레지스트리에 설치하지 않는다.
    let interop = r#"Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class KamiFont { [DllImport("gdi32.dll", CharSet=CharSet.Unicode)] public static extern int AddFontResourceEx(string p,uint f,IntPtr r); [DllImport("gdi32.dll", CharSet=CharSet.Unicode)] public static extern bool RemoveFontResourceEx(string p,uint f,IntPtr r); }';"#;
    let script = format!(
        "$ErrorActionPreference='Stop'; {interop} $fonts=@({}); $loaded=@(); $copies=@(); $temp=[IO.Path]::Combine([IO.Path]::GetTempPath(),'kami-font-'+[guid]::NewGuid().ToString()); [void][IO.Directory]::CreateDirectory($temp); try {{ foreach($font in $fonts) {{ $local=[IO.Path]::Combine($temp,[IO.Path]::GetFileName($font)); [IO.File]::Copy($font,$local); $copies+=$local; $count=[KamiFont]::AddFontResourceEx($local,0,[IntPtr]::Zero); if($count -eq 0) {{ throw 'Font registration failed' }}; $loaded+=$local }}; {operation}; Write-Output $version }} finally {{ foreach($font in $loaded) {{ [void][KamiFont]::RemoveFontResourceEx($font,0,[IntPtr]::Zero) }}; foreach($copy in $copies) {{ [IO.File]::Delete($copy) }}; [IO.Directory]::Delete($temp) }}",
        font_paths.join(",")
    );
    let output = Command::new("timeout")
        .arg("180")
        .arg("/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "Office 렌더 실패: {} {}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        )
        .into());
    }
    if !target.is_file() {
        return Err("Office 렌더 PDF 없음".into());
    }
    fs::write(
        out.join("office-render.json"),
        serde_json::to_string_pretty(
            &serde_json::json!({"input":input.file_name().map(|s|s.to_string_lossy()),"pdf":target.file_name().map(|s|s.to_string_lossy()),"renderer":"Microsoft Office COM","version":String::from_utf8(output.stdout)?.trim()}),
        )?,
    )?;
    println!("{}", target.display());
    Ok(())
}
