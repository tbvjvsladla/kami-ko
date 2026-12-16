use super::*;
use std::collections::HashSet;

fn label(node: Node<'_, '_>, expected: &str) -> Result<(), String> {
    if !node.has_tag_name("text") || required_text(node)? != expected {
        return Err(format!("{}: 표시값 {expected} 필요", describe(node)));
    }
    Ok(())
}

pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let axes = tagged(doc, "data-packet-axis");
    let [axis] = axes.as_slice() else {
        return Err("비트 눈금 한 개 필요".into());
    };
    let bits = index(*axis, "data-packet-axis")?;
    if !matches!(bits, 8 | 16 | 32 | 64) {
        return Err("행 너비는 8·16·32·64비트".into());
    }
    attr(*axis, "data-packet-source")?;
    let ticks = tagged_in(*axis, "data-bit-boundary");
    let [first, .., last] = ticks.as_slice() else {
        return Err("시작·끝 눈금 필요".into());
    };
    let left = number(*first, "x")?;
    let unit = (number(*last, "x")? - left) / bits as f64;
    if unit <= 0.
        || index(*first, "data-bit-boundary")? != 0
        || index(*last, "data-bit-boundary")? != bits
    {
        return Err("비트 눈금 경계 오류".into());
    }
    let mut prev = None;
    for tick in ticks {
        let bit = index(tick, "data-bit-boundary")?;
        label(tick, &bit.to_string())?;
        if prev.is_some_and(|p| bit <= p)
            || !near(number(tick, "x")?, left + bit as f64 * unit, EPS)
        {
            return Err("눈금 순서·간격 오류".into());
        }
        prev = Some(bit);
    }
    let mut ids = HashSet::new();
    let rows = tagged(doc, "data-packet-row");
    let first_row = rows.first().ok_or("행 안에 필드를 선언하세요")?;
    let mut offset = index(*first_row, "data-packet-row")?;
    if offset % bits != 0 {
        return Err("행 오프셋 정렬 오류".into());
    }
    let mut bottom = view_box(doc)?.top;
    for row in rows {
        let start = index(row, "data-packet-row")?;
        if start != offset || start.checked_add(bits).is_none() {
            return Err("행 오프셋 오류".into());
        }
        let labels = tagged_in(row, "data-packet-row-label");
        let [row_label] = labels.as_slice() else {
            return Err("행 시작 표시 필요".into());
        };
        label(*row_label, &start.to_string())?;
        let mut band = None;
        for field in tagged_in(row, "data-packet-field") {
            let id = attr(field, "data-packet-field")?;
            let n = index(field, "data-bit-width")?;
            if !ids.insert(id)
                || n == 0
                || n > bits - (offset - start)
                || index(field, "data-bit-offset")? != offset
            {
                return Err(format!("{id} 비트 공백·중첩·경계 오류"));
            }
            let children: Vec<_> = field.children().filter(Node::is_element).collect();
            let [rect, name, range] = children.as_slice() else {
                return Err(format!("{id} 사각형·이름·범위 필요"));
            };
            require_visible(*rect)?;
            let r = Rect::of(*rect)?;
            if !r.within(&view_box(doc)?, EPS)
                || r.width <= 0.
                || r.height <= 0.
                || r.top < bottom
                || band.is_some_and(|b| b != (r.top, r.height))
                || !near(r.left, left + (offset - start) as f64 * unit, EPS)
                || !near(r.width, n as f64 * unit, EPS)
            {
                return Err(format!("{id} 위치·폭 오류"));
            }
            band = Some((r.top, r.height));
            label(*name, attr(field, "data-field-name")?)?;
            label(*range, &format!("{offset}–{} / {n}b", offset + n - 1))?;
            for item in [name, range] {
                out.require(
                    r.contains((number(*item, "x")?, number(*item, "y")?), 0.),
                    || format!("{id} 라벨 위치 오류"),
                );
            }
            offset += n;
        }
        if offset - start != bits {
            return Err("행의 비트 합계 오류".into());
        }
        if let Some((y, h)) = band {
            bottom = y + h;
            if !(y..=bottom).contains(&number(*row_label, "y")?) {
                return Err("행 시작 표시 위치 오류".into());
            }
        }
    }
    if ids.len() != tagged(doc, "data-packet-field").len() {
        return Err("행 안에 필드를 선언하세요".into());
    }
    Ok(())
}
