use super::*;
use std::collections::{HashMap, HashSet};

fn one<'a, 'b>(node: Node<'a, 'b>, key: &str) -> Result<Node<'a, 'b>, String> {
    match tagged_in(node, key).as_slice() {
        [item] => Ok(*item),
        _ => Err(format!("{}: {key} 한 개 필요", describe(node))),
    }
}

fn printed(node: Node<'_, '_>, value: &str, x: f64, y: f64) -> Result<(), String> {
    if !node.has_tag_name("text")
        || required_text(node)? != value
        || !near(number(node, "x")?, x, EPS)
        || !near(number(node, "y")?, y, EPS)
    {
        return Err(format!("{}: {value} 표시·열 위치 오류", describe(node)));
    }
    Ok(())
}

/// 한 장에서 한 서류의 이동을 추적한다. 다른 사본은 별도 도식으로 분리한다.
pub(super) fn check(doc: &Document<'_>, out: &mut Findings) -> Result<(), String> {
    forbid_transform(doc, out, |_| false);
    let root = doc.root_element();
    let artifact = attr(root, "data-proc-document")?;
    let staff = one(root, "data-proc-personnel")?;
    if !staff.has_tag_name("text") || required_text(staff)?.is_empty() {
        return Err("담당자 열 제목 필요".into());
    }
    let staff_x = number(staff, "x")?;
    let mut columns = HashMap::new();
    let mut prev_x = staff_x;
    for column in tagged(doc, "data-proc-column") {
        let id = attr(column, "data-proc-column")?;
        let x = number(column, "x")?;
        if !column.has_tag_name("text")
            || x <= prev_x
            || required_text(column)? != id
            || columns.insert(id, x).is_some()
        {
            return Err("부서 열 순서·이름 오류".into());
        }
        prev_x = x;
    }
    let steps = tagged(doc, "data-proc-step");
    let mut ids = HashSet::new();
    let mut total = 0usize;
    let mut prev_y = number(staff, "y")?;
    let mut moves = 0;
    for (i, &row) in steps.iter().enumerate() {
        let id = attr(row, "data-proc-step")?;
        let role = attr(row, "data-proc-role")?;
        let x = *columns.get(role).ok_or("미등록 역할")?;
        if !ids.insert(id) || attr(row, "data-proc-artifact")? != artifact {
            return Err("단계 ID 중복 또는 서류 불일치".into());
        }
        let time = index(row, "data-minutes")?;
        total = total.checked_add(time).ok_or("시간 범위 초과")?;
        let person = one(row, "data-person")?;
        let y = number(person, "y")?;
        if y <= prev_y {
            return Err("단계 순서 오류".into());
        }
        prev_y = y;
        printed(person, &format!("{id} · {role}"), staff_x, y)?;
        let action = attr(row, "data-action")?;
        let symbol = match action {
            "operation" => "○ 처리",
            "move" => "↓ 이동",
            "inspection" => "◇ 검사",
            "delay" => "D 지연",
            "file" => "▽ 보관",
            _ => return Err("알 수 없는 서류 기호".into()),
        };
        printed(
            one(row, "data-paper")?,
            &format!("{symbol} {artifact} · {time}분"),
            x,
            y,
        )?;
        let next = steps.get(i + 1);
        if (action == "file") != next.is_none() {
            return Err("마지막 단계에 보관 필요".into());
        }
        let receiver = next
            .map(|n| attr(*n, "data-proc-role"))
            .transpose()?
            .unwrap_or(role);
        if (action == "move") != (receiver != role) {
            return Err("부서 변경과 이동 표시 불일치".into());
        }
        if action == "move" {
            moves += 1;
            let dest = *columns.get(receiver).ok_or("미등록 수신처")?;
            let line = one(row, "data-handoff")?;
            let to = attr(steps[i + 1], "data-proc-step")?;
            require_visible(line)?;
            let marker = attr(line, "marker-end")?
                .strip_prefix("url(#")
                .and_then(|v| v.strip_suffix(')'))
                .ok_or("인계 화살촉 참조 오류")?;
            if !doc.descendants().any(|el| {
                el.has_tag_name(("http://www.w3.org/2000/svg", "marker"))
                    && el.attribute("id") == Some(marker)
            }) {
                return Err("인계 화살촉 참조 오류".into());
            }
            if !line.has_tag_name("line")
                || attr(line, "data-handoff")? != artifact
                || attr(line, "data-from")? != id
                || attr(line, "data-to")? != to
                || !near(number(line, "x1")?, x, EPS)
                || !near(number(line, "x2")?, dest, EPS)
                || !near(number(line, "y1")?, y + 44., EPS)
                || !near(number(line, "y2")?, y + 44., EPS)
            {
                return Err("인계 방향·서류·수신처 오류".into());
            }
            printed(
                one(row, "data-transfer")?,
                &format!("{artifact} {role} → {receiver}"),
                (x + dest) / 2.,
                y + 36.,
            )?;
        }
    }
    if steps.is_empty()
        || tagged(doc, "data-handoff").len() != moves
        || tagged(doc, "data-transfer").len() != moves
    {
        return Err("단계 또는 인계 수 오류".into());
    }
    let sum = one(root, "data-total")?;
    if !sum.has_tag_name("text")
        || index(sum, "data-total")? != total
        || required_text(sum)? != format!("합계 {total}분")
    {
        return Err("시간 합계 오류".into());
    }
    Ok(())
}
