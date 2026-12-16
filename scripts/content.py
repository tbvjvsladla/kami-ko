"""최신 Kami 내용 계약의 schema·brief·표시 사실·자산 coverage를 두 모드에 적용한다. 긴 산문의 의미·사실 정확성은 에이전트가 별도로 검토한다."""
from __future__ import annotations

import json
import posixpath
import re
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit

from html_visibility import (
    _HtmlVisibilityParser,
    _css_hidden_filters,
    _document_custom_properties,
    visible_html_evidence,
    visible_html_text,
)
from shared import (
    HTML_TEMPLATES,
    MARP_TEMPLATES,
    PPTX_TEMPLATES,
    ROOT,
    SCHEMAS_DIR,
    SCREEN_TEMPLATES,
    content_schema_types,
    rel_to_root,
)

# 긴 산문은 재서술 대상으로 구분하고 짧은 이름·수치·날짜는 출력에서 직접 대조한다.
COVERAGE_MAX_LEN = 80
MAX_COVERAGE_VALUES = 5000
MAX_COVERAGE_ISSUES = 200

_CJK = re.compile(r"[\u3000-\u9fff\uf900-\ufaff\u3040-\u30ff\uac00-\ud7af]")
_LANG_TAG = re.compile(r"[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*")
_ENVELOPE_FIELDS = {"type", "lang", "brief", "content"}

_TYPE_CHECKS: dict[str, type | tuple[type, ...]] = {
    "object": dict,
    "array": list,
    "string": str,
    "number": (int, float),
    "integer": int,
    "boolean": bool,
}

BRIEF_SCHEMA = {
    "type": "object",
    "required": ["audience", "job", "template", "formats", "acceptance_checks"],
    "additionalProperties": False,
    "properties": {
        "audience": {"type": "string", "minLength": 1, "maxLength": 240},
        "job": {"type": "string", "minLength": 1, "maxLength": 240},
        "template": {"type": "string", "minLength": 1, "maxLength": 80},
        "formats": {
            "type": "array", "minItems": 1, "maxItems": 4,
            "items": {
                "type": "string",
                "enum": ["html", "pdf", "pptx", "docx"],
            },
        },
        "page_target": {"type": "integer", "minimum": 1, "maximum": 200},
        "length_target": {"type": "string", "minLength": 1, "maxLength": 120},
        "narrative": {"type": "string", "minLength": 1, "maxLength": 800},
        "required_facts": {
            "type": "array", "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 240},
        },
        "required_assets": {
            "type": "array", "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 500},
        },
        "acceptance_checks": {
            "type": "array", "minItems": 1, "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 240},
        },
        "target": {
            "type": "object", "additionalProperties": False,
            "properties": {
                "surface": {"type": "string", "minLength": 1, "maxLength": 120},
                "page": {"type": "integer", "minimum": 1, "maximum": 200},
                "viewport": {"type": "string", "minLength": 1, "maxLength": 80},
                "state": {"type": "string", "minLength": 1, "maxLength": 120},
                "element": {"type": "string", "minLength": 1, "maxLength": 160},
            },
        },
        "preserve": {
            "type": "array", "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 240},
        },
        "evidence": {
            "type": "array", "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 500},
        },
        "explicit_deviations": {
            "type": "array", "maxItems": 100,
            "items": {"type": "string", "minLength": 1, "maxLength": 240},
        },
    },
}


class _HtmlAttributeParser(_HtmlVisibilityParser):
    """자산 coverage 검사를 위해 자원 URL을 담는 HTML 속성을 수집한다."""

    _RESOURCE_ATTRS = {
        "audio": {"src"},
        "image": {"href", "xlink:href"},
        "img": {"src", "srcset"},
        "source": {"src", "srcset"},
        "use": {"href", "xlink:href"},
        "video": {"poster", "src"},
    }
    _SKIP_TAGS = {
        "clippath", "defs", "head", "mask", "metadata", "noembed", "noframes",
        "noscript", "pattern", "rp", "script", "style", "symbol", "template",
    }

    def __init__(
        self,
        hidden_classes: set[str],
        hidden_ids: set[str],
        hidden_tags: set[str],
        hidden_attrs: set[tuple[str, str | None]],
        ambiguous_classes: set[str],
        ambiguous_ids: set[str],
        ambiguous_tags: set[str],
        ambiguous_attrs: set[tuple[str, str | None]],
        visibility_ambiguous: bool,
        *,
        custom_properties: dict[str, str] | None = None,
    ) -> None:
        super().__init__(
            hidden_classes,
            hidden_ids,
            hidden_tags,
            hidden_attrs,
            ambiguous_classes,
            ambiguous_ids,
            ambiguous_tags,
            ambiguous_attrs,
            visibility_ambiguous,
            skip_tags=self._SKIP_TAGS,
            fail_closed=True,
            custom_properties=custom_properties,
        )
        self.values: set[str] = set()
        self.base_href: str | None = None
        self.ambiguous_resources = False
        self._picture_depth = 0

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        tag = tag.lower()
        if tag == "picture":
            self._picture_depth += 1
        if tag == "base" and self.base_href is None:
            self.base_href = next(
                (value.strip() for name, value in attrs
                 if name.lower() == "href" and value and value.strip()),
                None,
            )
        super().handle_starttag(tag, attrs)

    def handle_endtag(self, tag: str) -> None:
        super().handle_endtag(tag)
        if tag.lower() == "picture" and self._picture_depth:
            self._picture_depth -= 1

    def _handle_visible_starttag(
        self, tag: str, attrs: list[tuple[str, str | None]],
    ) -> None:
        attrs_map = {name.lower(): (value or "") for name, value in attrs}
        if tag in {"picture", "source"} or attrs_map.get("srcset"):
            self.ambiguous_resources = True
        if self._picture_depth or tag == "source":
            return
        if tag == "img" and attrs_map.get("srcset"):
            candidates = [
                part.strip().split()
                for part in attrs_map["srcset"].split(",")
                if part.strip()
            ]
            if len(candidates) == 1 and len(candidates[0]) == 1:
                self.values.add(candidates[0][0])
            return
        allowed = self._RESOURCE_ATTRS.get(tag, set())
        for name, value in attrs:
            if name.lower() not in allowed or not value:
                continue
            self.values.add(value.strip())

    def _handle_ambiguous_starttag(
        self,
        tag: str,
        attrs: list[tuple[str, str | None]],
    ) -> None:
        attrs_map = {name.lower(): (value or "") for name, value in attrs}
        allowed = self._RESOURCE_ATTRS.get(tag, set())
        if any(name in attrs_map and attrs_map[name] for name in allowed):
            self._visibility_ambiguous = True
        if tag in {"picture", "source"} or attrs_map.get("srcset"):
            self.ambiguous_resources = True


def load_schema(doc_type: str) -> dict:
    path = SCHEMAS_DIR / f"{doc_type}.json"
    if not path.exists():
        known = ", ".join(content_schema_types()) or "none"
        raise FileNotFoundError(f"no schema for type {doc_type!r} (known: {known})")
    return json.loads(path.read_text(encoding="utf-8"))


def _type_ok(value, expected: str) -> bool:
    py = _TYPE_CHECKS.get(expected)
    if py is None:
        return True
    if isinstance(value, bool) and expected in ("number", "integer"):
        return False
    return isinstance(value, py)


def validate_node(value, schema: dict, path: str = "content") -> list[str]:
    """지원 JSON Schema 부분집합으로 값을 검사하고 문제 문자열을 반환한다. 집필·사실 판정은 이 함수의 역할이 아니다."""
    issues: list[str] = []

    if "enum" in schema and value not in schema["enum"]:
        allowed = ", ".join(repr(v) for v in schema["enum"])
        issues.append(f"{path}: {value!r} not in ({allowed})")
        return issues

    expected = schema.get("type")
    if expected and not _type_ok(value, expected):
        issues.append(f"{path}: expected {expected}, got {type(value).__name__}")
        return issues

    if isinstance(value, str):
        n = len(value.strip())
        if "minLength" in schema and n < schema["minLength"]:
            issues.append(f"{path}: too short ({n} < {schema['minLength']} chars)")
        if "maxLength" in schema and n > schema["maxLength"]:
            issues.append(f"{path}: too long ({n} > {schema['maxLength']} chars)")

    elif isinstance(value, (int, float)) and not isinstance(value, bool):
        if "minimum" in schema and value < schema["minimum"]:
            issues.append(f"{path}: too small ({value} < {schema['minimum']})")
        if "maximum" in schema and value > schema["maximum"]:
            issues.append(f"{path}: too large ({value} > {schema['maximum']})")

    elif isinstance(value, list):
        n = len(value)
        if "minItems" in schema and n < schema["minItems"]:
            issues.append(f"{path}: too few items ({n} < {schema['minItems']})")
        if "maxItems" in schema and n > schema["maxItems"]:
            issues.append(f"{path}: too many items ({n} > {schema['maxItems']})")
        item_schema = schema.get("items")
        if isinstance(item_schema, dict):
            for i, item in enumerate(value):
                issues.extend(validate_node(item, item_schema, f"{path}[{i}]"))

    elif isinstance(value, dict):
        props = schema.get("properties", {})
        for key in schema.get("required", []):
            if key not in value:
                issues.append(f"{path}: missing required field {key!r}")
        if schema.get("additionalProperties") is False:
            for key in value:
                if key not in props:
                    issues.append(f"{path}: unknown field {key!r}")
        for key, sub in props.items():
            if key in value and isinstance(sub, dict):
                issues.extend(validate_node(value[key], sub, f"{path}.{key}"))

    return issues


def _brief_contract_issues(
    brief: dict,
    doc_type: str,
    lang: str | None = None,
) -> list[str]:
    """brief의 모드·언어·출력 형식이 선택한 내용 계약과 일치하는지 검사한다."""
    issues: list[str] = []
    if "page_target" not in brief and "length_target" not in brief:
        issues.append("brief: requires page_target or length_target")

    template_names = {
        *HTML_TEMPLATES,
        *MARP_TEMPLATES,
        *PPTX_TEMPLATES,
        *SCREEN_TEMPLATES,
    }
    template = brief.get("template")
    if not isinstance(template, str):
        return issues

    allowed_templates = {
        name for name in template_names
        if name == doc_type or name.startswith(f"{doc_type}-")
    }
    allowed_templates.add(doc_type)
    if template not in allowed_templates:
        allowed = ", ".join(sorted(allowed_templates)) or doc_type
        issues.append(
            f"brief.template: {template!r} does not match content type "
            f"{doc_type!r} (allowed: {allowed})"
        )
        return issues

    formats = brief.get("formats")
    if isinstance(formats, list):
        supported_formats = {"html", "pdf", "pptx"} if doc_type == "slides" else {"html", "pdf", "docx"}
        unsupported = sorted(
            value for value in formats
            if isinstance(value, str) and value not in supported_formats
        )
        if unsupported:
            issues.append(
                f"brief.formats: template {template!r} does not support "
                f"{', '.join(unsupported)} (allowed: "
                f"{', '.join(sorted(supported_formats)) or 'none'})"
            )

    if isinstance(lang, str):
        requested_family = lang.split("-")[0]
        if template.endswith("-en") and requested_family != "en":
            issues.append("brief.template: 영어 템플릿과 언어 불일치")
        if template.endswith("-ko") and requested_family != "ko":
            issues.append("brief.template: 한국어 템플릿과 언어 불일치")
    return issues


def validate_content_file(data) -> tuple[str | None, list[str]]:
    """해석된 내용 계약의 문서 유형과 구조 문제를 반환한다."""
    if not isinstance(data, dict):
        return None, ["content file must be a JSON object"]
    issues = [
        f"top-level: unknown field {key!r}"
        for key in sorted(set(data) - _ENVELOPE_FIELDS)
    ]
    lang = data.get("lang")
    if not isinstance(lang, str) or lang not in {"ko", "en", "ko-KR", "en-US", "en-GB"}:
        issues.append(
            "top-level 'lang' must be a language tag ko 또는 en"
        )
    doc_type = data.get("type")
    if not isinstance(doc_type, str) or doc_type not in content_schema_types():
        known = ", ".join(content_schema_types()) or "none"
        issues.append(f"top-level 'type' must be one of: {known}")
        return None, issues
    body = data.get("content")
    if not isinstance(body, dict):
        issues.append("top-level 'content' must be an object")
        return doc_type, issues
    brief = data.get("brief")
    if brief is not None:
        issues.extend(validate_node(brief, BRIEF_SCHEMA, "brief"))
        if isinstance(brief, dict):
            issues.extend(_brief_contract_issues(brief, doc_type, lang))
    issues.extend(validate_node(body, load_schema(doc_type)))
    return doc_type, issues


def _normalize(text: str, *, cjk: bool) -> str:
    """공백을 정규화한다. 한·영 혼합 문자열은 표시 줄바꿈을 제거하되 Latin 숫자 사이의 의미 있는 공백은 구분한다."""
    if cjk:
        return re.sub(r"\s+", "", text)
    return " ".join(text.split())


def _join_point_units(text: str) -> str:
    # 줄 단위 검색 전에 분리된 단위를 붙여 %만 남은 줄이 일치하지 않게 한다.
    # 붙여 쓴 %p와 달리 분리된 P는 P&L, P‑value 등의 첫 글자일 수 있다.
    # 마침표는 문장 끝과 P.M. 같은 약어를 구별한다.
    # 공백은 문장 경계다. 단, 분리된 P가 통계 비교식을 시작하면
    # 우변에도 퍼센트포인트 단위가 있는 경우에만 앞의 %와 결합한다.
    # 유니코드 유사·등호·부등호와 공백으로 나뉜 복합 기호를 함께 읽는다.
    operator = (
        r"(?:[!！]\s*[=＝]|[=＝<>＜＞~～〜∼-≚≜-≹⩽⩾﹤﹥﹦]"
        r"(?:\s*[=＝<>＜＞~～≈])?)"
    )
    number = r"(?:[+＋−－-]\s*)?(?:\d+(?:[.．,，]\d+)*|[.．]\d+)(?:[eE][+−-]?\d+)?"
    # 통계 조건절 뒤의 수량은 비교식의 우변에 포함하지 않는다.
    label = r"(?:[^\W\d]\w*\s+)*"
    quantity = re.compile(rf"{label}{number}\s*(?P<percent>%)")
    subtraction = re.compile(rf"\s*[-−－–]\s*{label}{number}\s*%")
    comparison = re.compile(rf"\s*{operator}[\ufe0e\ufe0f]?\s*")
    scalar = re.compile(number)
    # 정의가 따라오는 첨자 변수와 일반 지표명(예: α_rate)을 구별한다.
    symbol = r"(?:[αβ][0-9₀-₉]*|threshold)"
    indexed = rf"{symbol}_[a-zA-Z0-9_]+"
    condition = re.compile(rf"(?:{symbol}|{indexed})(?:인\s+경우|일\s+때|이면)\b")
    defined = rf"(?P<name>{indexed})\s*[(（]\s*(?P=name)\s*[=＝]"
    # 서술이 이어지면 한글 어절 전체를 읽는다. 단독 복합명사는 지표명으로 남긴다.
    korean_suffix = (
        r"(?:[가-힣]+(?=\s+[가-힣])|[은는이가을를와과도만의]|(?:으로|로|에서|에|보다|까지|부터|처럼)[는도만]?"
        r"|인|일|일수록|입니다|이(?:다|면|고|며|므로|지만|거나)|이?라(?:고|면|는)?)"
    )
    statistic = re.compile(rf"{defined}|{indexed}{korean_suffix}\b|{symbol}(?:{korean_suffix})?\b")
    trend = r"[←-⇿⟰-⟿⤀-⥿⬀-⬑➔-➾⭅⭆⭠-⭯▲△▴▵▼▽▾▿🔺🔻🔼🔽]"
    transition = (
        r"[~～〜∼∽≈≃≅≒∓±+＋﹢−﹣－‐‑‒–—―﹘⸺⸻﹏﹋﹌〰⁓∿=＝<>＜＞≤≥≦≧≠×÷/／-]"
        rf"[\ufe0e\ufe0f]?[>＞]?\s*{number}"
    )
    boundary = re.compile(
        r"(?=$|\s|[가-힣一-鿿ぁ-ヿ]|[,;:!?，；：！？。、…()\[\]{}（）「」『』“”\"]"
        r"|['’](?=$|\s|[.,;:!?])"
        rf"|(?:{trend}(?![\ufe0e\ufe0f]?[A-Za-z_])|{transition})"
        r"|[.．](?=$|\s|[)\]}）”’\"])(?!\s*[A-Za-z][.．]))"
    )
    candidate = re.compile(
        r"%(?:[\s\u2060\xad]*포\s*인\s*트"
        r"|[pP](?![A-Za-z0-9_]|[-/.][A-Za-z])"
        r"|(?P<separated>[\s\u2060\xad]+[pP]))"
    )
    # 연속 비교도 오른쪽부터 한 번씩 판정해 우변의 실제 단위 판정을 재사용한다.
    parts = []
    end = len(text)  # 오른쪽에서 가장 가까운 확정 단위의 % 위치
    for unit in reversed(list(candidate.finditer(text))):
        if unit["separated"]:
            op = comparison.match(text, unit.end())
            if op and condition.match(text, op.end()):
                continue
            amount = quantity.match(text, op.end()) if op else None
            if amount:
                if amount.start("percent") != end and not subtraction.match(text, amount.end()):
                    continue
            elif op and (scalar.match(text, op.end()) or statistic.match(text, op.end())):
                continue
            elif not boundary.match(text, unit.end()):
                continue
        parts.extend((text[unit.end():end], "%p"))
        end = unit.start()
    parts.append(text[:end])
    return "".join(reversed(parts))


def _contains_atomic(haystack: str, needle: str, *, required_fact: bool = False) -> bool:
    """더 큰 토큰의 일부를 잘못된 일치로 인정하지 않고 원자 값을 찾는다."""
    if not needle:
        return True
    left = r"(?<![A-Za-z0-9_])" if re.match(r"[A-Za-z0-9_]", needle[0]) else ""
    right = r"(?![A-Za-z0-9_])" if re.match(r"[A-Za-z0-9_]", needle[-1]) else ""
    if required_fact and needle.endswith("%"):
        right = r"(?![pP])"
    return re.search(left + re.escape(needle) + right, haystack) is not None


def html_resource_evidence(raw: str) -> tuple[set[str], bool]:
    custom_properties = _document_custom_properties(raw)
    parser = _HtmlAttributeParser(
        *_css_hidden_filters(
            raw,
            fail_closed=True,
            custom_properties=custom_properties,
        ),
        custom_properties=custom_properties,
    )
    parser.feed(raw)
    if parser._ambiguous_markup:
        return set(), True
    if parser.base_href:
        values = {urljoin(parser.base_href, value) for value in parser.values}
    else:
        values = parser.values
    return values, (
        parser._visibility_ambiguous or parser.ambiguous_resources
    )


def html_resource_attributes(raw: str) -> set[str]:
    return html_resource_evidence(raw)[0]


def _asset_present(needle: str, attributes: set[str]) -> bool:
    expected_url = urlsplit(needle)
    expected_path = posixpath.normpath(unquote(expected_url.path))
    expected_is_url = bool(expected_url.scheme or expected_url.netloc)
    expected_is_absolute = expected_path.startswith("/")
    for raw in attributes:
        actual_url = urlsplit(raw)
        actual_path = posixpath.normpath(unquote(actual_url.path))
        actual_is_url = bool(actual_url.scheme or actual_url.netloc)
        if expected_is_url:
            if (
                actual_url.scheme.casefold() == expected_url.scheme.casefold()
                and actual_url.netloc.casefold() == expected_url.netloc.casefold()
                and actual_path == expected_path
            ):
                return True
        elif actual_is_url:
            continue
        elif expected_is_absolute:
            if actual_path == expected_path:
                return True
        elif (
            actual_path == expected_path
            or actual_path.endswith(f"/{expected_path}")
        ):
            return True
    return False


def _leaf_values(node, path: str):
    if isinstance(node, dict):
        for key, sub in node.items():
            yield from _leaf_values(sub, f"{path}.{key}")
    elif isinstance(node, list):
        for i, sub in enumerate(node):
            yield from _leaf_values(sub, f"{path}[{i}]")
    else:
        yield path, node


def coverage_issues(
    content: dict | list,
    html_text: str,
    html_attributes: set[str] | None = None,
    *,
    root_path: str = "content",
    force_assets: bool = False,
) -> tuple[list[str], int, int]:
    """내용 계약과 HTML 표시 텍스트의 누락·검사·생략 수를 반환한다. 긴 산문은 재서술 가능하므로 원자 사실과 자산을 중심으로 확인한다."""
    required_fact = root_path == "brief.required_facts"
    if required_fact:
        html_text = _join_point_units(html_text)
    plain = _normalize(html_text, cjk=False)

    def normalize(text: str, *, cjk: bool) -> str:
        if not cjk or not required_fact or "%" not in text:
            return _normalize(text, cjk=cjk)
        # 단위 결합 후 남은 경계는 공백 제거 검색에서도 유지한다 (예: % p-value, %p growth).
        return re.sub(
            r"((?<=%)\s+(?=[pP])|(?<=%p)\s+(?=[A-Za-z0-9_]))|\s+",
            lambda m: " " if m.group(1) else "",
            text,
        )

    plain_cjk = normalize(html_text, cjk=True)
    issues: list[str] = []
    checked = skipped = 0

    def contains(text, value):
        return _contains_atomic(text, value, required_fact=required_fact)

    for index, (path, value) in enumerate(_leaf_values(content, root_path)):
        if index >= MAX_COVERAGE_VALUES:
            issues.append(f"content: too many atomic values to check (limit {MAX_COVERAGE_VALUES})")
            break
        if len(issues) >= MAX_COVERAGE_ISSUES:
            issues.append(
                f"content: coverage issue limit reached ({MAX_COVERAGE_ISSUES}); "
                "remaining values not checked"
            )
            break
        if isinstance(value, bool) or value is None:
            continue
        # 화면 문구가 아닌 schema의 편성·독자 메타데이터는 표시 요구에서 제외한다.
        if path.endswith((".layout", ".audience", ".minutes", ".kind")):
            continue
        needle = str(value).strip()
        if not needle:
            continue
        if isinstance(value, str):
            is_asset = force_assets or bool(
                re.search(r"\.image(s\[\d+\])?$", path)
                or re.search(r"\.(png|jpe?g|svg|webp)$", needle, re.I)
            )
            # Asset paths are consumed by attributes, not visible text. Check
            # them before the prose-length cutoff: a long URL is still a
            # required resource, not prose that may be rephrased.
            if is_asset:
                if html_attributes is not None:
                    checked += 1
                    if not _asset_present(needle, html_attributes):
                        issues.append(f"{path}: asset not found in document attributes: {needle!r}")
                continue
            if len(needle) > COVERAGE_MAX_LEN and not re.search(r"\d", needle) and root_path != "brief.required_facts":
                skipped += 1
                continue
        checked += 1
        if required_fact:
            needle = _join_point_units(needle)
        cjk = bool(_CJK.search(needle))
        normalized = normalize(needle, cjk=cjk)
        # 블록 경계를 보존한 비교로 영문 eyebrow와 한영 제목의 오결합을 피한다.
        present = contains(plain, _normalize(needle, cjk=False))
        if not present:
            present = any(contains(normalize(line, cjk=cjk), normalized) for line in html_text.splitlines())
        if not present:
            present = contains(plain_cjk if cjk else plain, normalized)
        # Whitespace-stripped fallback: markup can split a compact value across
        # sibling nodes ("<span>62</span><span>%</span>" extracts as "62\n%"),
        # which whitespace collapse alone cannot rejoin. Do not apply this to
        # space-separated Latin values: `12 34` is not the same fact as `1234`.
        if not present and (cjk or not re.search(r"\s", needle)):
            present = contains(plain_cjk, normalize(needle, cjk=True))
        if not present:
            issues.append(f"{path}: value not found in document text: {needle!r}")

    return issues, checked, skipped


def check_content(
    paths: list[str],
    *,
    phase_codes: dict[str, int] | None = None,
) -> int:
    """content.json과 선택적 완성 HTML을 검사하는 CLI 진입점이다."""
    def finish(phase: str, code: int) -> int:
        if phase_codes is not None:
            phase_codes[phase] = code
        return code

    args = [p for p in paths if not p.startswith("-")]
    if not args or len(args) > 2:
        known = ", ".join(content_schema_types()) or "none"
        print("ERROR: usage: --check-content content.json [filled.html]")
        print(f"  known types: {known}")
        return finish("contract", 2)

    content_path = Path(args[0])
    if not content_path.is_absolute():
        content_path = ROOT / content_path
    rel = rel_to_root(content_path)
    if not content_path.exists():
        print(f"ERROR: {args[0]}: file not found")
        return finish("contract", 2)
    try:
        data = json.loads(content_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        print(f"ERROR: {rel}: invalid JSON: {exc}")
        return finish("contract", 1)

    doc_type, issues = validate_content_file(data)
    if issues:
        print(f"ERROR: {rel}: {len(issues)} schema issue(s)")
        for issue in issues:
            print(f"  {issue}")
        return finish("contract", 1)
    print(f"OK: {rel}: valid {doc_type} content")
    finish("contract", 0)

    if len(args) == 1:
        return 0

    html_path = Path(args[1])
    if not html_path.is_absolute():
        html_path = ROOT / html_path
    html_rel = rel_to_root(html_path)
    if not html_path.exists():
        print(f"ERROR: {args[1]}: file not found")
        return finish("coverage", 2)
    html_raw = html_path.read_text(encoding="utf-8", errors="replace")
    html_text, text_ambiguous = visible_html_evidence(html_raw, fail_closed=True)
    html_attributes, resource_ambiguous = html_resource_evidence(html_raw)
    content_missing, checked, skipped = coverage_issues(
        data["content"], html_text, html_attributes
    )
    text_missing = [
        issue for issue in content_missing
        if "asset not found in document attributes" not in issue
    ]
    asset_missing = [
        issue for issue in content_missing
        if "asset not found in document attributes" in issue
    ]
    required_assets = (data.get("brief") or {}).get("required_assets", [])
    if required_assets:
        required_asset_missing, asset_checked, _ = coverage_issues(
            required_assets,
            html_text,
            html_attributes,
            root_path="brief.required_assets",
            force_assets=True,
        )
        asset_missing.extend(required_asset_missing)
        checked += asset_checked
    missing = [*text_missing, *asset_missing]
    if missing:
        definite_missing = [
            *(text_missing if not text_ambiguous else []),
            *(asset_missing if not resource_ambiguous else []),
        ]
        indeterminate = [
            *(text_missing if text_ambiguous else []),
            *(asset_missing if resource_ambiguous else []),
        ]
        if not definite_missing:
            print(
                f"ERROR: {html_rel}: content coverage is indeterminate because "
                "visibility or resource selection could not be proven statically"
            )
            for issue in missing:
                print(f"  {issue}")
            return finish("coverage", 2)
        print(
            f"ERROR: {html_rel}: {len(definite_missing)} content value(s) "
            "definitely missing from document"
        )
        for issue in definite_missing:
            print(f"  {issue}")
        if indeterminate:
            print(
                f"  NOTE: {len(indeterminate)} additional value(s) could not be "
                "proven because visibility or resource selection is indeterminate"
            )
            for issue in indeterminate:
                print(f"    {issue}")
        return finish("coverage", 1)
    note = f" ({skipped} prose field(s) not held verbatim)" if skipped else ""
    print(f"OK: {html_rel}: all {checked} atomic content values present{note}")
    return finish("coverage", 0)
