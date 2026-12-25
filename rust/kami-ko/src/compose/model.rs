//! `compose` SPEC의 자료형과 값 검증.
//!
//! 검증을 통과한 모델은 색이 `RRGGBB`로, 생략한 표 치수가 실제 값으로 채워진다.
//! Office 작성기는 이 모델을 그대로 적은 JSON을 읽으므로 기본값을 다시 정하지 않는다.
use crate::Result;
use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{Error as DeError, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::fmt;
use std::fs;
use std::marker::PhantomData;
use std::ops::RangeInclusive;
use std::path::Path;

/// A4의 짧은 변과 긴 변(mm).
const A4_MM: (f64, f64) = (210.0, 297.0);
/// 본문 너비와 높이의 하한(mm). 이보다 좁으면 여백 입력의 실수로 본다.
const MIN_BODY_MM: f64 = 20.0;
/// PowerPoint가 받는 슬라이드 한 변의 범위(1~56인치)를 px로 적은 값.
const SLIDE_SIDE_PX: RangeInclusive<f64> = 96.0..=5376.0;
const FONT_SIZE: RangeInclusive<f64> = 1.0..=400.0;
const LINE_HEIGHT: RangeInclusive<f64> = 0.5..=5.0;
const PARAGRAPH_SPACE_PT: RangeInclusive<f64> = 0.0..=400.0;
/// Word가 받는 표 선 굵기의 상한이 12pt다.
const BORDER_PT: RangeInclusive<f64> = 0.0..=12.0;
const CELL_MARGIN_PT: RangeInclusive<f64> = 0.0..=50.0;
const STROKE_PX: RangeInclusive<f64> = 0.1..=100.0;
/// 치수의 합을 비교할 때 소수 반올림으로 보고 넘기는 차이.
const SUM_TOLERANCE: f64 = 0.05;
/// 그림 틀과 원본의 비율이 달라도 되는 정도.
const RATIO_TOLERANCE: f64 = 0.01;
/// 배너 로고가 본문의 너비와 높이에서 차지할 수 있는 몫.
const BANNER_LOGO_SHARE: f64 = 0.5;
/// 배너에서 로고를 뺀 너비의 하한(mm). 안쪽 여백을 빼고도 글이 들어가는 너비다.
const MIN_BANNER_TEXT_MM: f64 = 35.0;

fn fail<T>(at: &str, what: impl fmt::Display) -> Result<T> {
    Err(format!("{at}: {what}").into())
}

fn check_range(at: &str, value: f64, range: &RangeInclusive<f64>) -> Result<()> {
    if range.contains(&value) {
        return Ok(());
    }
    fail(
        at,
        format!("{}~{} 범위여야 합니다: {value}", range.start(), range.end()),
    )
}

fn check_optional(at: &str, value: Option<f64>, range: &RangeInclusive<f64>) -> Result<()> {
    value.map_or(Ok(()), |value| check_range(at, value, range))
}

/// `#RGB`와 `#RRGGBB`를 Office가 받는 `RRGGBB`로 바꾼다.
fn normalize_color(at: &str, color: &mut String) -> Result<()> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    if !matches!(digits.len(), 3 | 6) || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return fail(at, format!("색은 #RGB 또는 #RRGGBB로 적습니다: {color}"));
    }
    let repeat = if digits.len() == 3 { 2 } else { 1 };
    *color = digits
        .chars()
        .flat_map(|c| std::iter::repeat_n(c.to_ascii_uppercase(), repeat))
        .collect();
    Ok(())
}

fn normalize_optional(at: &str, color: &mut Option<String>) -> Result<()> {
    color
        .as_mut()
        .map_or(Ok(()), |color| normalize_color(at, color))
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Valign {
    Top,
    Middle,
    Bottom,
}

/// 서식이 같은 글 한 조각.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Run {
    text: String,
    bold: Option<bool>,
    color: Option<String>,
}

impl Run {
    fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            bold: None,
            color: None,
        }
    }
}

/// 글 배열의 원소. 문자열이나 [`Run`] 객체로 적는다.
struct Piece(Run);

impl<'de> Deserialize<'de> for Piece {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct PieceVisitor;
        impl<'de> Visitor<'de> for PieceVisitor {
            type Value = Piece;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("문자열 또는 {text, bold, color}")
            }
            fn visit_str<E: DeError>(self, text: &str) -> std::result::Result<Piece, E> {
                Ok(Piece(Run::plain(text)))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> std::result::Result<Piece, A::Error> {
                Run::deserialize(MapAccessDeserializer::new(map)).map(Piece)
            }
        }
        deserializer.deserialize_any(PieceVisitor)
    }
}

/// 문자열 하나 또는 조각의 배열로 적는 글.
#[derive(Debug, Serialize)]
struct Text(Vec<Run>);

impl Text {
    fn normalize_colors(&mut self, at: &str) -> Result<()> {
        for (i, run) in self.0.iter_mut().enumerate() {
            normalize_optional(&format!("{at}.text[{i}].color"), &mut run.color)?;
        }
        Ok(())
    }

    fn check(&mut self, at: &str) -> Result<()> {
        if self.0.iter().all(|run| run.text.trim().is_empty()) {
            return fail(at, "글이 비어 있습니다");
        }
        self.normalize_colors(at)
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct TextVisitor;
        impl<'de> Visitor<'de> for TextVisitor {
            type Value = Text;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("글(문자열 또는 조각의 배열)")
            }
            fn visit_str<E: DeError>(self, text: &str) -> std::result::Result<Text, E> {
                Ok(Text(vec![Run::plain(text)]))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Text, A::Error> {
                let mut runs = Vec::new();
                while let Some(Piece(run)) = seq.next_element()? {
                    runs.push(run);
                }
                Ok(Text(runs))
            }
        }
        deserializer.deserialize_any(TextVisitor)
    }
}

/// 글만 적거나, 글에 속성을 붙인 객체로 적는 값.
#[derive(Debug, Serialize)]
#[serde(transparent)]
struct TextOr<T>(T);

impl<'de, T: Deserialize<'de> + From<Text>> Deserialize<'de> for TextOr<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct TextOrVisitor<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de> + From<Text>> Visitor<'de> for TextOrVisitor<T> {
            type Value = TextOr<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("글(문자열 또는 조각의 배열) 또는 text가 있는 객체")
            }
            fn visit_str<E: DeError>(self, text: &str) -> std::result::Result<TextOr<T>, E> {
                Ok(TextOr(Text(vec![Run::plain(text)]).into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                seq: A,
            ) -> std::result::Result<TextOr<T>, A::Error> {
                let text = Text::deserialize(SeqAccessDeserializer::new(seq))?;
                Ok(TextOr(text.into()))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                map: A,
            ) -> std::result::Result<TextOr<T>, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(TextOr)
            }
        }
        deserializer.deserialize_any(TextOrVisitor(PhantomData))
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cell {
    text: Text,
    bold: Option<bool>,
    color: Option<String>,
    fill: Option<String>,
    #[serde(default)]
    align: Align,
    #[serde(default = "Cell::default_valign")]
    valign: Valign,
}

impl Cell {
    fn default_valign() -> Valign {
        Valign::Middle
    }

    fn normalize_colors(&mut self, at: &str) -> Result<()> {
        self.text.normalize_colors(at)?;
        normalize_optional(&format!("{at}.color"), &mut self.color)?;
        normalize_optional(&format!("{at}.fill"), &mut self.fill)
    }
}

impl From<Text> for Cell {
    fn from(text: Text) -> Self {
        Self {
            text,
            bold: None,
            color: None,
            fill: None,
            align: Align::default(),
            valign: Self::default_valign(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Item {
    text: Text,
    #[serde(default)]
    level: u8,
}

impl From<Text> for Item {
    fn from(text: Text) -> Self {
        Self { text, level: 0 }
    }
}

/// 오류에 몇 번째인지 적어야 찾을 수 있는 긴 배열의 원소.
trait Listed {
    /// SPEC에서 배열을 담은 키.
    const KEY: &'static str;
}

/// 배열을 읽는다. 원소의 오류 앞에 `blocks[2]: `처럼 자리를 붙인다.
fn listed<'de, D, T>(deserializer: D) -> std::result::Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Listed + serde::de::DeserializeOwned,
{
    Vec::<Value>::deserialize(deserializer)?
        .into_iter()
        .enumerate()
        .map(|(i, value)| {
            serde_json::from_value(value)
                .map_err(|e| D::Error::custom(format!("{}[{i}]: {e}", T::KEY)))
        })
        .collect()
}

type Cells = Vec<TextOr<Cell>>;

/// 표에 열과 본문 행이 있는지 검사한다. `rows`는 머리행을 포함한 행 수다.
fn check_shape(at: &str, columns: usize, rows: usize, header_rows: usize) -> Result<()> {
    if columns == 0 {
        return fail(at, "표가 비어 있습니다");
    }
    if header_rows >= rows {
        return fail(at, "머리행을 뺀 본문 행이 하나 이상 필요합니다");
    }
    Ok(())
}

/// 행 하나의 열 수와 셀 색을 검사한다.
fn check_cells(at: &str, cells: &mut Cells, columns: usize) -> Result<()> {
    if cells.len() != columns {
        return fail(
            at,
            format!("열 수가 표와 다릅니다: {columns}/{}", cells.len()),
        );
    }
    for (i, TextOr(cell)) in cells.iter_mut().enumerate() {
        cell.normalize_colors(&format!("{at}[{i}]"))?;
    }
    Ok(())
}

/// 생략한 치수를 같은 크기로 채우고, 적은 치수는 개수와 부호를 검사한다.
fn fill_sizes(at: &str, sizes: &mut Vec<f64>, count: usize, total: f64) -> Result<()> {
    if sizes.is_empty() {
        *sizes = vec![total / count as f64; count];
    }
    if sizes.len() != count {
        return fail(at, format!("{count}개가 필요합니다: {}개", sizes.len()));
    }
    if sizes.iter().any(|size| *size <= 0.0) {
        return fail(at, "0보다 큰 수여야 합니다");
    }
    Ok(())
}

fn check_total(at: &str, sizes: &[f64], total: f64) -> Result<()> {
    let sum: f64 = sizes.iter().sum();
    if (sum - total).abs() > SUM_TOLERANCE {
        return fail(at, format!("합이 {total}이어야 합니다: {sum}"));
    }
    Ok(())
}

fn one() -> usize {
    1
}

fn border_color() -> String {
    "#E8E6DC".into()
}

fn border_pt() -> f64 {
    0.5
}

/// 그림이 들어갈 자리. 원본 크기를 안 뒤에 비율과 높이를 검사한다.
#[derive(Debug)]
enum Fit {
    /// 너비만 정한다. 높이는 원본 비율을 따르고 `max_height`를 넘지 못한다.
    Width { width: f64, max_height: f64 },
    /// 너비와 높이를 모두 정한다.
    Frame { width: f64, height: f64 },
}

/// 모델 안의 그림 하나. `src`는 파일을 옮긴 뒤 결과 폴더 기준 경로로 바꿔 적는다.
#[derive(Debug)]
pub struct PictureSlot<'a> {
    pub at: String,
    pub src: &'a mut String,
    fit: Fit,
}

impl PictureSlot<'_> {
    /// 원본 크기(px)가 자리에 맞는지 검사한다.
    pub fn check_size(&self, width: f64, height: f64) -> Result<()> {
        let natural = height / width;
        match self.fit {
            Fit::Width { width, max_height } => {
                let height = width * natural;
                if height > max_height + SUM_TOLERANCE {
                    return fail(
                        &self.at,
                        format!("그림 높이 {height:.1}mm가 허용 높이 {max_height:.1}mm를 넘습니다"),
                    );
                }
            }
            Fit::Frame { width, height } => {
                let framed = height / width;
                if (framed / natural - 1.0).abs() > RATIO_TOLERANCE {
                    return fail(
                        &self.at,
                        format!(
                            "그림의 비율이 원본과 다릅니다. 너비 {width}이면 높이는 {:.1}입니다: {height}",
                            width * natural
                        ),
                    );
                }
            }
        }
        Ok(())
    }
}

fn check_picture_role(at: &str, visual: Option<&str>, decorative: bool) -> Result<()> {
    if visual.is_some() && decorative {
        return fail(at, "visual과 decorative는 함께 쓸 수 없습니다");
    }
    Ok(())
}

fn check_picture_width(at: &str, width: f64, limit: f64) -> Result<()> {
    if width <= 0.0 || width > limit + SUM_TOLERANCE {
        return fail(
            &format!("{at}.width_mm"),
            format!("0보다 크고 {limit}mm 이하여야 합니다: {width}"),
        );
    }
    Ok(())
}

/// `build.json`과 마감 검사에 적는 요소의 수.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub tables: usize,
    pub visuals: usize,
    pub source_images: usize,
}

impl Counts {
    fn add_picture(&mut self, visual: Option<&str>, decorative: bool) {
        if visual.is_some() {
            self.visuals += 1;
        } else if !decorative {
            self.source_images += 1;
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct DocumentStyle {
    size_pt: f64,
    line_height: f64,
    color: String,
    heading_color: String,
}

impl Default for DocumentStyle {
    fn default() -> Self {
        Self {
            size_pt: 10.5,
            line_height: 1.55,
            color: "#141413".into(),
            heading_color: "#1B365D".into(),
        }
    }
}

impl DocumentStyle {
    fn check(&mut self, at: &str) -> Result<()> {
        check_range(&format!("{at}.size_pt"), self.size_pt, &FONT_SIZE)?;
        check_range(&format!("{at}.line_height"), self.line_height, &LINE_HEIGHT)?;
        normalize_color(&format!("{at}.color"), &mut self.color)?;
        normalize_color(&format!("{at}.heading_color"), &mut self.heading_color)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Margins {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: 20.0,
            right: 22.0,
            bottom: 22.0,
            left: 22.0,
        }
    }
}

/// 머리글이나 바닥글의 세 자리.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Band {
    left: Option<String>,
    center: Option<String>,
    right: Option<String>,
}

/// 열 전부를 덮는 셀 하나로 이뤄진 행.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BandRow {
    band: TextOr<Cell>,
}

/// 문서 표의 행. 셀의 배열이나 [`BandRow`] 객체로 적는다.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum DocumentRow {
    Cells(Cells),
    Band(BandRow),
}

impl<'de> Deserialize<'de> for DocumentRow {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct RowVisitor;
        impl<'de> Visitor<'de> for RowVisitor {
            type Value = DocumentRow;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("셀의 배열 또는 {band}")
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                seq: A,
            ) -> std::result::Result<DocumentRow, A::Error> {
                Cells::deserialize(SeqAccessDeserializer::new(seq)).map(DocumentRow::Cells)
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                map: A,
            ) -> std::result::Result<DocumentRow, A::Error> {
                BandRow::deserialize(MapAccessDeserializer::new(map)).map(DocumentRow::Band)
            }
        }
        deserializer.deserialize_any(RowVisitor)
    }
}

/// 셀 테두리와 글 사이의 간격.
#[derive(Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct CellMargins {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

impl Default for CellMargins {
    fn default() -> Self {
        Self {
            top: 3.0,
            right: 5.0,
            bottom: 3.0,
            left: 5.0,
        }
    }
}

impl CellMargins {
    fn check(&self, at: &str) -> Result<()> {
        for (side, margin) in [
            ("top", self.top),
            ("right", self.right),
            ("bottom", self.bottom),
            ("left", self.left),
        ] {
            check_range(&format!("{at}.{side}"), margin, &CELL_MARGIN_PT)?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DocumentTable {
    rows: Vec<DocumentRow>,
    #[serde(default = "one")]
    header_rows: usize,
    #[serde(default)]
    columns_mm: Vec<f64>,
    #[serde(default = "DocumentTable::default_size")]
    size_pt: f64,
    #[serde(default = "DocumentTable::default_line_height")]
    line_height: f64,
    #[serde(default)]
    cell_margins_pt: CellMargins,
    header_fill: Option<String>,
    header_color: Option<String>,
    #[serde(default = "border_color")]
    border_color: String,
    #[serde(default = "border_pt")]
    border_pt: f64,
}

impl DocumentTable {
    fn default_size() -> f64 {
        9.5
    }

    fn default_line_height() -> f64 {
        1.4
    }

    /// 행을 검사하고 열 수를 돌려준다. 열 수는 띠가 아닌 첫 행이 정한다.
    fn check_rows(&mut self, at: &str) -> Result<usize> {
        let Some(columns) = self.rows.iter().find_map(|row| match row {
            DocumentRow::Cells(cells) => Some(cells.len()),
            DocumentRow::Band(_) => None,
        }) else {
            return fail(at, "띠가 아닌 행이 하나 이상 필요합니다");
        };
        let count = self.rows.len();
        check_shape(at, columns, count, self.header_rows)?;
        for (i, row) in self.rows.iter_mut().enumerate() {
            let at = format!("{at}.rows[{i}]");
            match row {
                DocumentRow::Cells(cells) => check_cells(&at, cells, columns)?,
                DocumentRow::Band(_) if i < self.header_rows => {
                    return fail(&at, "머리행에는 띠를 쓸 수 없습니다");
                }
                DocumentRow::Band(_) if i + 1 == count => {
                    return fail(&at, "띠 다음에는 행이 있어야 합니다");
                }
                DocumentRow::Band(BandRow { band: TextOr(cell) }) => {
                    let at = format!("{at}.band");
                    cell.text.check(&at)?;
                    cell.normalize_colors(&at)?;
                }
            }
        }
        Ok(columns)
    }

    fn check(&mut self, at: &str, body_width: f64) -> Result<()> {
        let columns = self.check_rows(at)?;
        let widths_at = format!("{at}.columns_mm");
        fill_sizes(&widths_at, &mut self.columns_mm, columns, body_width)?;
        let sum: f64 = self.columns_mm.iter().sum();
        if sum > body_width + SUM_TOLERANCE {
            return fail(
                &widths_at,
                format!("합 {sum}mm가 본문 너비 {body_width}mm를 넘습니다"),
            );
        }
        check_range(&format!("{at}.size_pt"), self.size_pt, &FONT_SIZE)?;
        check_range(&format!("{at}.line_height"), self.line_height, &LINE_HEIGHT)?;
        self.cell_margins_pt
            .check(&format!("{at}.cell_margins_pt"))?;
        check_range(&format!("{at}.border_pt"), self.border_pt, &BORDER_PT)?;
        normalize_optional(&format!("{at}.header_fill"), &mut self.header_fill)?;
        normalize_optional(&format!("{at}.header_color"), &mut self.header_color)?;
        normalize_color(&format!("{at}.border_color"), &mut self.border_color)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DocumentPicture {
    src: String,
    #[serde(default)]
    alt: String,
    width_mm: f64,
    #[serde(default)]
    align: Align,
    visual: Option<String>,
    #[serde(default)]
    decorative: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Heading {
    level: u8,
    text: Text,
    size_pt: Option<f64>,
    color: Option<String>,
    #[serde(default)]
    align: Align,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Title {
    text: Text,
    size_pt: Option<f64>,
    color: Option<String>,
    fill: Option<String>,
    #[serde(default)]
    align: Align,
}

/// 배너 왼쪽의 장식 그림.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BannerLogo {
    src: String,
    #[serde(default)]
    alt: String,
    width_mm: f64,
}

/// 바탕색 띠 하나에 로고와 제목, 부제를 놓은 머리.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Banner {
    text: Text,
    subtitle: Option<Text>,
    logo: Option<BannerLogo>,
    fill: String,
    #[serde(default = "Banner::default_color")]
    color: String,
    size_pt: Option<f64>,
}

impl Banner {
    fn default_color() -> String {
        "#FFFFFF".into()
    }

    fn check(&mut self, at: &str, body_width: f64) -> Result<()> {
        self.text.check(at)?;
        if let Some(subtitle) = &mut self.subtitle {
            subtitle.check(&format!("{at}.subtitle"))?;
        }
        normalize_color(&format!("{at}.fill"), &mut self.fill)?;
        normalize_color(&format!("{at}.color"), &mut self.color)?;
        check_optional(&format!("{at}.size_pt"), self.size_pt, &FONT_SIZE)?;
        if let Some(logo) = &self.logo {
            let limit = body_width * BANNER_LOGO_SHARE;
            check_picture_width(&format!("{at}.logo"), logo.width_mm, limit)?;
            let rest = body_width - logo.width_mm;
            if rest < MIN_BANNER_TEXT_MM {
                return fail(
                    &format!("{at}.logo.width_mm"),
                    format!("글 자리가 {rest}mm입니다. {MIN_BANNER_TEXT_MM}mm 이상 남겨야 합니다"),
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Paragraph {
    text: Text,
    size_pt: Option<f64>,
    color: Option<String>,
    fill: Option<String>,
    #[serde(default)]
    align: Align,
    space_before_pt: Option<f64>,
    space_after_pt: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct List {
    #[serde(default)]
    ordered: bool,
    items: Vec<TextOr<Item>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Title(Title),
    Banner(Banner),
    Heading(Heading),
    Paragraph(Paragraph),
    List(List),
    Table(DocumentTable),
    Picture(DocumentPicture),
}

impl Listed for Block {
    const KEY: &'static str = "blocks";
}

fn check_text_look(
    at: &str,
    text: &mut Text,
    size_pt: Option<f64>,
    color: &mut Option<String>,
) -> Result<()> {
    text.check(at)?;
    check_optional(&format!("{at}.size_pt"), size_pt, &FONT_SIZE)?;
    normalize_optional(&format!("{at}.color"), color)
}

impl Block {
    fn check(&mut self, at: &str, body_width: f64) -> Result<()> {
        match self {
            Self::Title(title) => {
                check_text_look(at, &mut title.text, title.size_pt, &mut title.color)?;
                normalize_optional(&format!("{at}.fill"), &mut title.fill)
            }
            Self::Banner(banner) => banner.check(at, body_width),
            Self::Heading(heading) => {
                if !(1..=3).contains(&heading.level) {
                    return fail(
                        &format!("{at}.level"),
                        format!("1~3이어야 합니다: {}", heading.level),
                    );
                }
                check_text_look(at, &mut heading.text, heading.size_pt, &mut heading.color)
            }
            Self::Paragraph(p) => {
                check_text_look(at, &mut p.text, p.size_pt, &mut p.color)?;
                normalize_optional(&format!("{at}.fill"), &mut p.fill)?;
                for (key, space) in [
                    ("space_before_pt", p.space_before_pt),
                    ("space_after_pt", p.space_after_pt),
                ] {
                    check_optional(&format!("{at}.{key}"), space, &PARAGRAPH_SPACE_PT)?;
                }
                Ok(())
            }
            Self::List(list) => {
                if list.items.is_empty() {
                    return fail(&format!("{at}.items"), "항목이 하나 이상 필요합니다");
                }
                for (i, TextOr(item)) in list.items.iter_mut().enumerate() {
                    let at = format!("{at}.items[{i}]");
                    item.text.check(&at)?;
                    if item.level > 2 {
                        return fail(
                            &format!("{at}.level"),
                            format!("0~2여야 합니다: {}", item.level),
                        );
                    }
                }
                Ok(())
            }
            Self::Table(table) => table.check(at, body_width),
            Self::Picture(picture) => {
                check_picture_role(at, picture.visual.as_deref(), picture.decorative)?;
                check_picture_width(at, picture.width_mm, body_width)
            }
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Section {
    #[serde(default)]
    orientation: Orientation,
    #[serde(default)]
    margins_mm: Margins,
    header: Option<Band>,
    footer: Option<Band>,
    #[serde(deserialize_with = "listed")]
    blocks: Vec<Block>,
}

impl Listed for Section {
    const KEY: &'static str = "sections";
}

impl Section {
    /// 여백을 뺀 본문의 너비와 높이(mm).
    fn body_mm(&self) -> (f64, f64) {
        let (width, height) = match self.orientation {
            Orientation::Portrait => A4_MM,
            Orientation::Landscape => (A4_MM.1, A4_MM.0),
        };
        let margins = &self.margins_mm;
        (
            width - margins.left - margins.right,
            height - margins.top - margins.bottom,
        )
    }

    fn check(&mut self, at: &str) -> Result<()> {
        let margins = &self.margins_mm;
        let negative = [margins.top, margins.right, margins.bottom, margins.left]
            .iter()
            .any(|margin| *margin < 0.0);
        let (body_width, body_height) = self.body_mm();
        if negative || body_width < MIN_BODY_MM || body_height < MIN_BODY_MM {
            return fail(
                &format!("{at}.margins_mm"),
                format!("0 이상이고 본문이 {MIN_BODY_MM}mm 이상 남아야 합니다"),
            );
        }
        if self.blocks.is_empty() {
            return fail(&format!("{at}.blocks"), "내용이 하나 이상 필요합니다");
        }
        for (i, block) in self.blocks.iter_mut().enumerate() {
            block.check(&format!("{at}.blocks[{i}]"), body_width)?;
        }
        Ok(())
    }
}

/// 구역과 블록으로 이뤄진 DOCX 모델.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    #[serde(default)]
    style: DocumentStyle,
    #[serde(deserialize_with = "listed")]
    sections: Vec<Section>,
}

impl Document {
    fn check(&mut self) -> Result<()> {
        self.style.check("document.style")?;
        if self.sections.is_empty() {
            return fail("document.sections", "구역이 하나 이상 필요합니다");
        }
        for (i, section) in self.sections.iter_mut().enumerate() {
            section.check(&format!("document.sections[{i}]"))?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TextBox {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    text: Text,
    size_px: f64,
    #[serde(default)]
    bold: bool,
    #[serde(default = "TextBox::default_color")]
    color: String,
    #[serde(default)]
    align: Align,
    #[serde(default = "TextBox::default_valign")]
    valign: Valign,
    #[serde(default = "TextBox::default_line_height")]
    line_height: f64,
}

impl TextBox {
    fn default_color() -> String {
        "#141413".into()
    }

    fn default_valign() -> Valign {
        Valign::Top
    }

    fn default_line_height() -> f64 {
        1.3
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ShapeKind {
    Rect,
    RoundRect,
    Ellipse,
    RightArrow,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    shape: ShapeKind,
    fill: Option<String>,
    stroke: Option<String>,
    #[serde(default = "Shape::default_stroke")]
    stroke_px: f64,
    radius_px: Option<f64>,
}

impl Shape {
    fn default_stroke() -> f64 {
        1.0
    }

    fn check(&mut self, at: &str) -> Result<()> {
        if self.fill.is_none() && self.stroke.is_none() {
            return fail(at, "fill과 stroke 중 하나가 필요합니다");
        }
        normalize_optional(&format!("{at}.fill"), &mut self.fill)?;
        normalize_optional(&format!("{at}.stroke"), &mut self.stroke)?;
        check_range(&format!("{at}.stroke_px"), self.stroke_px, &STROKE_PX)?;
        if let Some(radius) = self.radius_px {
            let radius_at = format!("{at}.radius_px");
            if self.shape != ShapeKind::RoundRect {
                return fail(&radius_at, "round_rect에만 쓸 수 있습니다");
            }
            check_range(&radius_at, radius, &(0.0..=self.w.min(self.h) / 2.0))?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SlideTable {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rows: Vec<Cells>,
    #[serde(default = "one")]
    header_rows: usize,
    #[serde(default)]
    columns: Vec<f64>,
    #[serde(default)]
    row_heights: Vec<f64>,
    #[serde(default = "SlideTable::default_size")]
    size_px: f64,
    header_fill: Option<String>,
    header_color: Option<String>,
    #[serde(default = "border_color")]
    border_color: String,
    #[serde(default = "border_pt")]
    border_pt: f64,
}

impl SlideTable {
    fn default_size() -> f64 {
        16.0
    }

    fn check(&mut self, at: &str) -> Result<()> {
        let columns = self.rows.first().map_or(0, Vec::len);
        let rows = self.rows.len();
        check_shape(at, columns, rows, self.header_rows)?;
        for (i, cells) in self.rows.iter_mut().enumerate() {
            check_cells(&format!("{at}.rows[{i}]"), cells, columns)?;
        }
        for (key, sizes, count, total) in [
            ("columns", &mut self.columns, columns, self.w),
            ("row_heights", &mut self.row_heights, rows, self.h),
        ] {
            let at = format!("{at}.{key}");
            fill_sizes(&at, sizes, count, total)?;
            check_total(&at, sizes, total)?;
        }
        check_range(&format!("{at}.size_px"), self.size_px, &FONT_SIZE)?;
        check_range(&format!("{at}.border_pt"), self.border_pt, &BORDER_PT)?;
        normalize_optional(&format!("{at}.header_fill"), &mut self.header_fill)?;
        normalize_optional(&format!("{at}.header_color"), &mut self.header_color)?;
        normalize_color(&format!("{at}.border_color"), &mut self.border_color)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SlidePicture {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    src: String,
    #[serde(default)]
    alt: String,
    visual: Option<String>,
    #[serde(default)]
    decorative: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Element {
    Text(TextBox),
    Shape(Shape),
    Table(SlideTable),
    Picture(SlidePicture),
}

impl Listed for Element {
    const KEY: &'static str = "elements";
}

impl Element {
    fn frame(&self) -> [f64; 4] {
        match self {
            Self::Text(e) => [e.x, e.y, e.w, e.h],
            Self::Shape(e) => [e.x, e.y, e.w, e.h],
            Self::Table(e) => [e.x, e.y, e.w, e.h],
            Self::Picture(e) => [e.x, e.y, e.w, e.h],
        }
    }

    fn check(&mut self, at: &str, width: f64, height: f64) -> Result<()> {
        let [x, y, w, h] = self.frame();
        if w <= 0.0 || h <= 0.0 {
            return fail(at, "w와 h는 0보다 커야 합니다");
        }
        if x < 0.0 || y < 0.0 || x + w > width + SUM_TOLERANCE || y + h > height + SUM_TOLERANCE {
            return fail(at, format!("슬라이드 {width}×{height} 밖으로 나갑니다"));
        }
        match self {
            Self::Text(text) => {
                text.text.check(at)?;
                check_range(&format!("{at}.size_px"), text.size_px, &FONT_SIZE)?;
                check_range(&format!("{at}.line_height"), text.line_height, &LINE_HEIGHT)?;
                normalize_color(&format!("{at}.color"), &mut text.color)
            }
            Self::Shape(shape) => shape.check(at),
            Self::Table(table) => table.check(at),
            Self::Picture(picture) => {
                check_picture_role(at, picture.visual.as_deref(), picture.decorative)
            }
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Slide {
    #[serde(default)]
    notes: String,
    #[serde(deserialize_with = "listed")]
    elements: Vec<Element>,
}

impl Listed for Slide {
    const KEY: &'static str = "pages";
}

/// 절대 위치의 요소로 이뤄진 PPTX 모델. 길이는 모두 px이다.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    #[serde(default = "Deck::default_width")]
    width: f64,
    #[serde(default = "Deck::default_height")]
    height: f64,
    #[serde(default = "Deck::default_background")]
    background: String,
    #[serde(deserialize_with = "listed")]
    pages: Vec<Slide>,
}

impl Deck {
    fn default_width() -> f64 {
        1280.0
    }

    fn default_height() -> f64 {
        720.0
    }

    fn default_background() -> String {
        "#FFFFFF".into()
    }

    fn check(&mut self) -> Result<()> {
        check_range("slides.width", self.width, &SLIDE_SIDE_PX)?;
        check_range("slides.height", self.height, &SLIDE_SIDE_PX)?;
        normalize_color("slides.background", &mut self.background)?;
        if self.pages.is_empty() {
            return fail("slides.pages", "슬라이드가 하나 이상 필요합니다");
        }
        for (pi, page) in self.pages.iter_mut().enumerate() {
            let at = format!("slides.pages[{pi}].elements");
            if page.elements.is_empty() {
                return fail(&at, "요소가 하나 이상 필요합니다");
            }
            for (ei, element) in page.elements.iter_mut().enumerate() {
                element.check(&format!("{at}[{ei}]"), self.width, self.height)?;
            }
        }
        Ok(())
    }
}

/// 만들 Office 파일의 모델.
#[derive(Debug)]
pub enum Model {
    Document(Document),
    Slides(Deck),
}

impl Model {
    /// SPEC과 `build.json`에 적는 종류 이름.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Document(_) => "document",
            Self::Slides(_) => "slides",
        }
    }

    /// 결과 폴더에 쓰는 모델 기록과 Office 파일의 이름.
    pub fn file_names(&self) -> (&'static str, &'static str) {
        match self {
            Self::Document(_) => ("document.json", "report.docx"),
            Self::Slides(_) => ("scene.json", "report.pptx"),
        }
    }

    /// HTML과 PDF가 맞춰야 할 쪽수. 문서는 정하지 않는다.
    pub fn pages(&self) -> Option<usize> {
        match self {
            Self::Document(_) => None,
            Self::Slides(deck) => Some(deck.pages.len()),
        }
    }

    pub fn pictures(&mut self) -> Vec<PictureSlot<'_>> {
        let mut slots = Vec::new();
        match self {
            Self::Document(document) => {
                for (si, section) in document.sections.iter_mut().enumerate() {
                    let (_, body_height) = section.body_mm();
                    for (bi, block) in section.blocks.iter_mut().enumerate() {
                        let at = format!("document.sections[{si}].blocks[{bi}]");
                        match block {
                            Block::Picture(picture) => slots.push(PictureSlot {
                                at,
                                src: &mut picture.src,
                                fit: Fit::Width {
                                    width: picture.width_mm,
                                    max_height: body_height,
                                },
                            }),
                            Block::Banner(Banner {
                                logo: Some(logo), ..
                            }) => slots.push(PictureSlot {
                                at: format!("{at}.logo"),
                                src: &mut logo.src,
                                fit: Fit::Width {
                                    width: logo.width_mm,
                                    max_height: body_height * BANNER_LOGO_SHARE,
                                },
                            }),
                            _ => {}
                        }
                    }
                }
            }
            Self::Slides(deck) => {
                for (pi, page) in deck.pages.iter_mut().enumerate() {
                    for (ei, element) in page.elements.iter_mut().enumerate() {
                        if let Element::Picture(picture) = element {
                            slots.push(PictureSlot {
                                at: format!("slides.pages[{pi}].elements[{ei}]"),
                                src: &mut picture.src,
                                fit: Fit::Frame {
                                    width: picture.w,
                                    height: picture.h,
                                },
                            });
                        }
                    }
                }
            }
        }
        slots
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        match self {
            Self::Document(document) => {
                for block in document.sections.iter().flat_map(|s| &s.blocks) {
                    match block {
                        Block::Table(_) => counts.tables += 1,
                        Block::Picture(p) => counts.add_picture(p.visual.as_deref(), p.decorative),
                        _ => {}
                    }
                }
            }
            Self::Slides(deck) => {
                for element in deck.pages.iter().flat_map(|p| &p.elements) {
                    match element {
                        Element::Table(_) => counts.tables += 1,
                        Element::Picture(p) => {
                            counts.add_picture(p.visual.as_deref(), p.decorative);
                        }
                        _ => {}
                    }
                }
            }
        }
        counts
    }

    /// Office 작성기와 원자료 대조기가 읽는 JSON.
    pub fn record(&self, head: &Head) -> Result<Value> {
        let mut record = match self {
            Self::Document(document) => serde_json::to_value(document)?,
            Self::Slides(deck) => serde_json::to_value(deck)?,
        };
        record["title"] = json!(head.title);
        record["author"] = json!(head.author);
        record["lang"] = json!(head.lang);
        Ok(record)
    }
}

/// SPEC에서 Office 모델을 뺀 나머지.
#[derive(Debug)]
pub struct Head {
    pub title: String,
    pub author: String,
    pub lang: String,
    pub source: String,
    pub html: String,
    pub no_visuals_reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    schema_version: u32,
    kind: String,
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default = "Spec::default_lang")]
    lang: String,
    source: String,
    html: String,
    #[serde(default)]
    no_visuals_reason: String,
    document: Option<Document>,
    slides: Option<Deck>,
}

impl Spec {
    fn default_lang() -> String {
        "ko".into()
    }
}

/// SPEC을 읽어 값까지 검증한다. 그림과 원고 파일의 존재는 호출자가 확인한다.
pub fn load(path: &Path) -> Result<(Head, Model)> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("SPEC을 읽을 수 없습니다({}): {e}", path.display()))?;
    parse(&raw).map_err(|e| format!("compose SPEC 오류({}): {e}", path.display()).into())
}

fn parse(raw: &str) -> Result<(Head, Model)> {
    // 문법 오류만 줄과 열로 알 수 있게 나눠 읽는다. 구조 오류의 줄은 바깥 배열의 끝을 가리킨다.
    let value: Value = serde_json::from_str(raw)?;
    let spec: Spec = serde_json::from_value(value)?;
    if spec.schema_version != 1 {
        return fail(
            "schema_version",
            format!("지원하는 값은 1입니다: {}", spec.schema_version),
        );
    }
    if !matches!(spec.lang.as_str(), "ko" | "en") {
        return fail("lang", format!("ko 또는 en이어야 합니다: {}", spec.lang));
    }
    if spec.title.trim().is_empty() {
        return fail("title", "제목이 비어 있습니다");
    }
    let model = match (spec.kind.as_str(), spec.document, spec.slides) {
        ("document", Some(mut document), None) => {
            document.check()?;
            Model::Document(document)
        }
        ("slides", None, Some(mut deck)) => {
            deck.check()?;
            Model::Slides(deck)
        }
        (kind @ ("document" | "slides"), ..) => {
            return fail(
                "kind",
                format!("{kind}이면 {kind} 모델 하나만 있어야 합니다"),
            );
        }
        (other, ..) => {
            return fail("kind", format!("document 또는 slides여야 합니다: {other}"));
        }
    };
    let head = Head {
        title: spec.title,
        author: spec.author,
        lang: spec.lang,
        source: spec.source,
        html: spec.html,
        no_visuals_reason: spec.no_visuals_reason,
    };
    Ok((head, model))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(blocks: &str) -> String {
        format!(
            "{{\"schema_version\":1,\"kind\":\"document\",\"title\":\"가\",\"source\":\"a\",\"html\":\"b\",\n\"document\":{{\"sections\":[{{\"blocks\":[\n{blocks}\n]}}]}}}}"
        )
    }

    #[test]
    fn unknown_keys_are_reported_with_their_name_and_place() {
        for blocks in [
            r#"{"type":"paragraph","text":"가","font":"x"}"#,
            r#"{"type":"paragraph","text":["가",{"text":"나","font":"x"}]}"#,
            r#"{"type":"table","rows":[["가"],[{"text":"나","font":"x"}]]}"#,
            r#"{"type":"list","items":[{"text":"나","font":"x"}]}"#,
        ] {
            let error = parse(&document(blocks)).expect_err(blocks).to_string();
            assert!(error.contains("`font`"), "{error}");
            assert!(error.contains("sections[0]: blocks[0]: "), "{error}");
        }
        let error = parse("{\n  \"kind\" 1}")
            .expect_err("문법 오류")
            .to_string();
        assert!(error.contains("line 2"), "{error}");
    }

    #[test]
    fn omitted_sizes_and_short_colors_are_filled_in() -> Result<()> {
        let spec =
            document(r##"{"type":"table","header_fill":"#1af","rows":[["가","나"],["",""]]}"##);
        let (head, model) = parse(&spec)?;
        let table = &model.record(&head)?["sections"][0]["blocks"][0];
        assert_eq!(table["columns_mm"], json!([83.0, 83.0]));
        assert_eq!(table["header_fill"], "11AAFF");
        assert_eq!(table["border_color"], "E8E6DC");
        assert_eq!(table["rows"][0][0]["align"], "left");
        assert_eq!(table["rows"][0][0]["valign"], "middle");
        Ok(())
    }
}
