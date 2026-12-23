//! 외부 양식 오버레이(`--form-spec`) 계약 로딩과 HTML/CSS/DOCX 변환.
//! 특정 회사명·외부 스킬명을 알지 않는 중립 스키마만 다룬다.
use crate::{Result, esc};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormSpec {
    pub schema_version: u32,
    #[serde(default)]
    pub cover: CoverSpec,
    #[serde(default)]
    pub page: PageSpec,
    #[serde(default)]
    pub style: StyleSpec,
    #[serde(default)]
    pub docx: DocxSpec,
    #[serde(default)]
    pub output: OutputSpec,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverSpec {
    pub eyebrow: Option<String>,
    pub logo_path: Option<String>,
    pub logo_alt: Option<String>,
    pub logo_max_height_mm: Option<f64>,
    pub subtitle: Option<String>,
    pub organization: Option<String>,
    #[serde(default)]
    pub meta_extra: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSpec {
    pub header_left: Option<String>,
    pub header_right: Option<String>,
    pub footer_left: Option<String>,
    pub footer_center: Option<String>,
    pub footer_right: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleSpec {
    pub brand_color: Option<String>,
    pub extra_css: Option<String>,
    pub extra_css_path: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocxSpec {
    pub heading_color: Option<String>,
    pub author: Option<String>,
    pub company: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSpec {
    pub stem: Option<String>,
}

#[derive(Debug)]
pub struct LoadedFormSpec {
    pub source_path: PathBuf,
    pub spec: FormSpec,
    logo_data_uri: Option<String>,
    extra_css_from_file: Option<String>,
    normalized_brand_color: Option<String>,
    normalized_docx_color: Option<String>,
    stem: String,
}

fn resolve_asset_path(spec_dir: &Path, raw: &str) -> PathBuf {
    let candidate = Path::new(raw);
    if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        spec_dir.join(candidate)
    }
}

fn mime_for_image(path: &Path) -> Result<&'static str> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => Ok("image/png"),
        "svg" => Ok("image/svg+xml"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "webp" => Ok("image/webp"),
        _ => Err(format!(
            "지원하지 않는 로고 이미지 형식입니다(png/svg/jpg/webp): {}",
            path.display()
        )
        .into()),
    }
}

fn validate_logo_bytes(mime: &str, bytes: &[u8], path: &Path) -> Result<()> {
    match mime {
        "image/png" => {
            const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
            if bytes.len() < 33 || &bytes[..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
                return Err(format!(
                    "손상되었거나 유효하지 않은 PNG 로고 파일입니다: {}",
                    path.display()
                )
                .into());
            }
            let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            let has_iend = bytes.windows(4).any(|w| w == b"IEND");
            if width == 0 || height == 0 || !has_iend {
                return Err(format!(
                    "PNG 로고 크기 또는 IEND 청크가 손상되었습니다: {}",
                    path.display()
                )
                .into());
            }
        }
        "image/jpeg" => {
            if bytes.len() < 16
                || !bytes.starts_with(&[0xFF, 0xD8, 0xFF])
                || !bytes.ends_with(&[0xFF, 0xD9])
            {
                return Err(format!(
                    "손상되었거나 유효하지 않은 JPEG 로고 파일입니다: {}",
                    path.display()
                )
                .into());
            }
        }
        "image/webp" => {
            if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
                return Err(format!(
                    "손상되었거나 유효하지 않은 WebP 로고 파일입니다: {}",
                    path.display()
                )
                .into());
            }
        }
        "image/svg+xml" => {
            let text = std::str::from_utf8(bytes).map_err(|_| {
                format!(
                    "SVG 로고 파일이 UTF-8 텍스트가 아닙니다: {}",
                    path.display()
                )
            })?;
            let lower = text.to_ascii_lowercase();
            if !lower.contains("<svg") || !lower.contains("</svg>") {
                return Err(format!(
                    "유효한 SVG 루트 요소가 없는 로고 파일입니다: {}",
                    path.display()
                )
                .into());
            }
        }
        _ => {
            return Err(format!("지원하지 않는 로고 MIME입니다: {mime}").into());
        }
    }
    Ok(())
}

fn validate_hex_color(raw: &str, field: &str) -> Result<String> {
    let stripped = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    let valid = matches!(stripped.len(), 3 | 6) && stripped.chars().all(|c| c.is_ascii_hexdigit());
    if !valid {
        return Err(format!("{field} 색상 형식이 올바르지 않습니다: {raw}").into());
    }
    let six = if stripped.len() == 3 {
        stripped
            .chars()
            .flat_map(|c| [c, c])
            .collect::<String>()
            .to_ascii_uppercase()
    } else {
        stripped.to_ascii_uppercase()
    };
    Ok(six)
}

fn validate_stem(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let has_forbidden = trimmed.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    });
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.ends_with('.')
        || trimmed.contains("..")
        || has_forbidden
    {
        return Err(format!("output.stem 값이 안전하지 않습니다: {raw}").into());
    }
    Ok(trimmed.to_owned())
}

fn validate_css_fragment(raw: &str, field: &str) -> Result<()> {
    if raw.to_ascii_lowercase().contains("</style") {
        return Err(format!("{field}에 </style> 태그를 포함할 수 없습니다.").into());
    }
    Ok(())
}

fn css_string(raw: &str) -> String {
    let escaped = raw
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
        .replace('<', "\\3c ")
        .replace('>', "\\3e ");
    format!("\"{escaped}\"")
}

impl LoadedFormSpec {
    pub fn load(path: &Path) -> Result<Self> {
        let canonical = fs::canonicalize(path)
            .map_err(|e| format!("form-spec 파일을 열 수 없습니다({}): {e}", path.display()))?;
        let raw = fs::read_to_string(&canonical).map_err(|e| {
            format!(
                "form-spec 파일을 읽을 수 없습니다({}): {e}",
                canonical.display()
            )
        })?;
        let spec: FormSpec = serde_json::from_str(&raw)
            .map_err(|e| format!("form-spec JSON 파싱 실패({}): {e}", canonical.display()))?;
        if spec.schema_version != 1 {
            return Err(format!(
                "지원하지 않는 form-spec schema_version입니다(기대값 1): {}",
                spec.schema_version
            )
            .into());
        }
        let spec_dir = canonical
            .parent()
            .ok_or("form-spec 상위 디렉터리를 확인할 수 없습니다")?;

        let logo_data_uri = if let Some(ref logo_raw) = spec.cover.logo_path {
            let logo_path = resolve_asset_path(spec_dir, logo_raw);
            let mime = mime_for_image(&logo_path)?;
            let bytes = fs::read(&logo_path).map_err(|e| {
                format!(
                    "form-spec 로고 파일을 읽을 수 없습니다({}): {e}",
                    logo_path.display()
                )
            })?;
            if bytes.is_empty() {
                return Err(format!(
                    "form-spec 로고 파일이 비어 있습니다: {}",
                    logo_path.display()
                )
                .into());
            }
            validate_logo_bytes(mime, &bytes, &logo_path)?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            Some(format!("data:{mime};base64,{b64}"))
        } else {
            None
        };

        if let Some(h) = spec.cover.logo_max_height_mm
            && (!h.is_finite() || h <= 0.0 || h > 80.0)
        {
            return Err(format!("cover.logo_max_height_mm 범위 오류(0 < h <= 80): {h}").into());
        }

        let normalized_brand_color = if let Some(ref color) = spec.style.brand_color {
            Some(validate_hex_color(color, "style.brand_color")?)
        } else {
            None
        };

        if let Some(ref css) = spec.style.extra_css {
            validate_css_fragment(css, "style.extra_css")?;
        }

        let extra_css_from_file = if let Some(ref css_raw) = spec.style.extra_css_path {
            let css_path = resolve_asset_path(spec_dir, css_raw);
            let content = fs::read_to_string(&css_path).map_err(|e| {
                format!(
                    "form-spec extra_css_path를 읽을 수 없습니다({}): {e}",
                    css_path.display()
                )
            })?;
            validate_css_fragment(&content, "style.extra_css_path")?;
            Some(content)
        } else {
            None
        };

        let normalized_docx_color = if let Some(ref color) = spec.docx.heading_color {
            Some(validate_hex_color(color, "docx.heading_color")?)
        } else {
            normalized_brand_color.clone()
        };

        let stem = match spec.output.stem.as_deref() {
            Some(raw_stem) => validate_stem(raw_stem)?,
            None => "report".to_owned(),
        };

        Ok(Self {
            source_path: canonical,
            spec,
            logo_data_uri,
            extra_css_from_file,
            normalized_brand_color,
            normalized_docx_color,
            stem,
        })
    }

    pub fn stem(&self) -> &str {
        &self.stem
    }

    pub fn extra_css(&self) -> String {
        let mut out = String::new();
        if let Some(ref hex) = self.normalized_brand_color {
            out.push_str(&format!("\n:root{{--brand:#{hex};}}"));
        }
        if self.logo_data_uri.is_some() {
            let max_h = self.spec.cover.logo_max_height_mm.unwrap_or(14.0);
            out.push_str(&format!(
                "\n.cover-logo{{margin-bottom:14pt;}}.cover-logo img{{display:block;max-height:{max_h}mm;max-width:65mm;width:auto;height:auto;object-fit:contain;}}"
            ));
        }
        if self.spec.cover.organization.is_some() || !self.spec.cover.meta_extra.is_empty() {
            out.push_str(
                "\n.cover-org{font-family:Pretendard,sans-serif;font-size:10.5pt;font-weight:600;color:var(--dark-warm);margin-bottom:4pt;}.cover-extra{font-family:Pretendard,sans-serif;font-size:9.5pt;color:var(--stone);margin-top:4pt;line-height:1.4;}",
            );
        }

        let mut page_boxes = String::new();
        let mut first_clear = String::new();
        for (box_name, value) in [
            ("@top-left", self.spec.page.header_left.as_deref()),
            ("@top-right", self.spec.page.header_right.as_deref()),
            ("@bottom-left", self.spec.page.footer_left.as_deref()),
            ("@bottom-center", self.spec.page.footer_center.as_deref()),
            ("@bottom-right", self.spec.page.footer_right.as_deref()),
        ] {
            if let Some(text) = value {
                page_boxes.push_str(&format!(
                    "{box_name}{{content:{};font-family:Pretendard,sans-serif;font-size:8.5pt;color:#6b6a64;}}",
                    css_string(text)
                ));
                first_clear.push_str(&format!("{box_name}{{content:\"\";}}"));
            }
        }
        if !page_boxes.is_empty() {
            out.push_str(&format!(
                "\n@page{{{page_boxes}}}\n@page:first{{{first_clear}}}"
            ));
        }
        if let Some(ref css) = self.extra_css_from_file {
            out.push('\n');
            out.push_str(css);
        }
        if let Some(ref css) = self.spec.style.extra_css {
            out.push('\n');
            out.push_str(css);
        }
        out
    }

    /// 표지에 보이는 추가 정보. 빈 줄은 뺀다.
    fn cover_lines(&self) -> impl Iterator<Item = &str> {
        self.spec
            .cover
            .meta_extra
            .iter()
            .map(String::as_str)
            .filter(|line| !line.trim().is_empty())
    }

    /// DOCX에 글자로 넣을 표지 부제, 추가 정보와 바닥글.
    pub fn docx_marks(&self) -> Value {
        let page = &self.spec.page;
        json!({
            "subtitle": self.spec.cover.subtitle.as_deref().unwrap_or_default(),
            "cover_lines": self.cover_lines().collect::<Vec<_>>(),
            "footer": {
                "left": page.footer_left,
                "center": page.footer_center,
                "right": page.footer_right,
            },
        })
    }

    pub fn cover_html(&self, title: &str, author: &str, date: &str) -> String {
        let logo_html = if let Some(ref uri) = self.logo_data_uri {
            let alt = self
                .spec
                .cover
                .logo_alt
                .as_deref()
                .unwrap_or("Organization Logo");
            format!(
                "<div class=\"cover-logo\"><img alt=\"{}\" src=\"{uri}\"></div>",
                esc(alt)
            )
        } else {
            String::new()
        };
        let eyebrow = self
            .spec
            .cover
            .eyebrow
            .as_deref()
            .unwrap_or("KAMI · REPORT");
        let subtitle_html = match self.spec.cover.subtitle.as_deref() {
            Some(sub) if !sub.trim().is_empty() => {
                format!("<p class=\"cover-sub\">{}</p>", esc(sub))
            }
            _ => String::new(),
        };
        let org_html = match self.spec.cover.organization.as_deref() {
            Some(org) if !org.trim().is_empty() => {
                format!("<div class=\"cover-org\">{}</div>", esc(org))
            }
            _ => String::new(),
        };
        let extra_lines: Vec<String> = self.cover_lines().map(esc).collect();
        let extra_html = if extra_lines.is_empty() {
            String::new()
        } else {
            format!(
                "<div class=\"cover-extra\">{}</div>",
                extra_lines.join("<br>")
            )
        };

        format!(
            "<section class=\"cover\"><div>{logo_html}<div class=\"cover-eyebrow\">{}</div><h1 class=\"cover-title\">{}</h1>{subtitle_html}</div><div class=\"cover-footer\">{org_html}<p class=\"cover-meta\">{}<br>{}</p>{extra_html}</div></section>",
            esc(eyebrow),
            esc(title),
            esc(author),
            esc(date),
        )
    }

    pub fn docx_style(&self) -> Value {
        json!({
            "heading_color": self.normalized_docx_color,
            "author": self.spec.docx.author,
            "company": self.spec.docx.company,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LoadedFormSpec;
    use base64::Engine;
    use std::{fs, time::SystemTime};

    const VALID_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("kami_form_spec_{name}_{stamp}"));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn loads_valid_form_spec_with_embedded_logo() -> crate::Result<()> {
        let dir = temp_dir("valid");
        let logo = dir.join("logo.png");
        let png = base64::engine::general_purpose::STANDARD
            .decode(VALID_PNG_B64)
            .expect("valid base64");
        fs::write(&logo, png)?;
        let spec_path = dir.join("form-spec.json");
        fs::write(
            &spec_path,
            r##"{
  "schema_version": 1,
  "cover": {
    "eyebrow": "ACME · REPORT",
    "logo_path": "logo.png",
    "logo_alt": "ACME",
    "subtitle": "Executive Summary",
    "organization": "ACME Corp"
  },
  "page": {
    "header_left": "ACME Corp",
    "footer_left": "CONFIDENTIAL"
  },
  "style": {
    "brand_color": "#0A3D62"
  },
  "output": {
    "stem": "acme_report"
  }
}"##,
        )?;
        let loaded = LoadedFormSpec::load(&spec_path)?;
        assert_eq!(loaded.stem(), "acme_report");
        let cover = loaded.cover_html("제목", "작성자", "2026-12-18");
        assert!(cover.contains("data:image/png;base64,"));
        assert!(cover.contains("ACME · REPORT"));
        assert!(cover.contains("cover-sub"));
        assert!(cover.contains("<p class=\"cover-meta\">작성자<br>2026-12-18</p>"));
        let css = loaded.extra_css();
        assert!(css.contains("--brand:#0A3D62"));
        assert!(css.contains("@top-left"));
        assert_eq!(loaded.docx_style()["heading_color"], "0A3D62");
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn fails_closed_when_logo_missing_or_corrupt() {
        let dir = temp_dir("bad_logo");
        let missing_spec = dir.join("missing.json");
        fs::write(
            &missing_spec,
            r#"{"schema_version": 1, "cover": {"logo_path": "does-not-exist.png"}}"#,
        )
        .expect("write");
        assert!(LoadedFormSpec::load(&missing_spec).is_err());

        let corrupt_logo = dir.join("corrupt.png");
        fs::write(&corrupt_logo, b"NOT A REAL PNG FILE CORRUPTED DATA").expect("write");
        let corrupt_spec = dir.join("corrupt.json");
        fs::write(
            &corrupt_spec,
            r#"{"schema_version": 1, "cover": {"logo_path": "corrupt.png"}}"#,
        )
        .expect("write");
        assert!(LoadedFormSpec::load(&corrupt_spec).is_err());
        fs::remove_dir_all(dir).expect("cleanup");
    }

    #[test]
    fn escapes_style_close_in_page_header_and_rejects_in_extra_css() -> crate::Result<()> {
        let dir = temp_dir("css_escape");
        let spec_path = dir.join("header.json");
        fs::write(
            &spec_path,
            r#"{"schema_version": 1, "page": {"header_left": "Test</style><script>alert(1)</script>\r\n"}}"#,
        )?;
        let loaded = LoadedFormSpec::load(&spec_path)?;
        let css = loaded.extra_css();
        assert!(!css.to_ascii_lowercase().contains("</style"));
        assert!(!css.contains("<script>"));
        assert!(!css.contains('\r'));

        let bad_css_spec = dir.join("bad_css.json");
        fs::write(
            &bad_css_spec,
            r#"{"schema_version": 1, "style": {"extra_css": "body{}</STYLE><script>x</script>"}}"#,
        )?;
        assert!(LoadedFormSpec::load(&bad_css_spec).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn rejects_unsafe_output_stem() {
        let dir = temp_dir("bad_stem");
        for bad in ["../escape", ".", "a:b", "bad|name"] {
            let spec_path = dir.join("form-spec.json");
            fs::write(
                &spec_path,
                format!(r#"{{"schema_version": 1, "output": {{"stem": "{bad}"}}}}"#),
            )
            .expect("write");
            assert!(
                LoadedFormSpec::load(&spec_path).is_err(),
                "stem {bad} should fail"
            );
        }
        fs::remove_dir_all(dir).expect("cleanup");
    }
}
