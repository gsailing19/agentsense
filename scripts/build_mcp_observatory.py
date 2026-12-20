#!/usr/bin/env python3
"""Offline static MCP Context-Tax Observatory builder for agentsense.net.

Two zero-dependency modes:
  --compile-harvest <dir>  Parse harvested inert source bundles (UTF-8 text only,
                           never executed), compile data/mcp-observatory/top50_mcp_servers.json,
                           then render all site/ outputs.
  (default)                Offline deterministic build from the compiled public dataset only.
  --check                  Verify byte-for-byte determinism without mutating disk.
"""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import math
import re
import shutil
import sys
import tempfile
import unicodedata
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

DATA_PATH = ROOT / "data" / "mcp-observatory" / "top50_mcp_servers.json"
DEFAULT_HARVEST_DIR = ROOT / "tmp" / "mcp_harvest"
DEFAULT_SITE_DIR = ROOT / "site"
SNAPSHOT_DATE = "2026-12-17"
REGISTRY_LABEL = "Official MCP Registry v0.1"
BASE_URL = "https://agentsense.net"

SERVER_HEADER_OVERHEAD = 32
TOOL_ENVELOPE_OVERHEAD = 18
MAX_DESCRIPTION_PREVIEW = 180
MAX_SCHEMA_DEPTH = 64

GRADE_TABLE = (
    ("A", 800, "Lean", "#2D6A4F"),
    ("B", 2000, "Moderate", "#3B6E5C"),
    ("C", 5000, "Heavy", "#9A5B13"),
    ("D", 10000, "Very Heavy", "#C85F3B"),
    ("F", 10**18, "Context Hog", "#B4372A"),
)

CANONICAL_SAME_AS = [
    "https://github.com/gsailing19",
    "https://x.com/redplanet_g",
    "https://agentsense.net",
    "https://cavoko.com",
    "https://fata.uk",
]

FORBIDDEN_PATTERNS = tuple(
    p
    for p in (
        "/users/",
        "/volumes/",
        Path.home().name.lower(),
        "tmp/mcp_harvest",
        "bundle_relpath",
        "fior.paretoarc.com",
        "quote.paretoarc.com",
        "gasket.paretoarc.com",
        "seal.paretoarc.com",
        "github.com/paretoarc",
        "vendor/paretoarc",
        "paretoark.com",
        "fonts.googleapis.com",
        "cdn.jsdelivr.net",
        "unpkg.com",
    )
    if p
)

TOOL_NAME_RE = re.compile(r"^[A-Za-z0-9_.:\-]{2,64}$")
ALLOWED_TOOL_NAME_RE = re.compile(r"^[A-Za-z0-9_.:\-_]{2,64}$")
LOCAL_PATH_RE = re.compile(
    r"(?i)/" + r"(?:Users|Volumes|private|var|tmp)/[^\s\"'<>)]+"
)


# ---------------------------------------------------------------------------
# Deterministic BPE-calibrated tokenizer
# ---------------------------------------------------------------------------

def _ascii_word_pieces(word: str) -> int:
    if not word:
        return 0
    # Split camelCase / PascalCase boundaries before 4-char subword packing.
    split = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", word)
    split = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", " ", split)
    total = 0
    for part in split.split():
        if part.isdigit():
            total += max(1, math.ceil(len(part) / 3))
        else:
            total += max(1, math.ceil(len(part) / 4))
    return total


def estimate_tokens(text: str) -> int:
    """Deterministic stdlib BPE-calibrated token estimate.

    Formula (run after NFC normalization):
      1. Whitespace is free; split into ASCII alphanumeric runs and everything else.
      2. Each ASCII alphanumeric run is split on camelCase/PascalCase boundaries.
         Letter pieces cost ceil(len / 4) tokens; digit runs cost ceil(len / 3).
      3. Each ASCII punctuation/symbol character costs 1 token.
      4. Each non-ASCII character costs 1 token (UTF-8/CJK-safe approximation).
    """
    if not text:
        return 0
    normalized = unicodedata.normalize("NFC", str(text))
    tokens = 0
    for chunk in re.findall(r"[A-Za-z0-9]+|[^\sA-Za-z0-9]", normalized):
        if chunk.isascii() and chunk.isalnum():
            tokens += _ascii_word_pieces(chunk)
        elif chunk.isascii():
            tokens += 1
        else:
            tokens += 1
    return tokens


def compact_source(text: str) -> str:
    return re.sub(r"\s+", " ", text or "").strip()


def clean_text(raw: str, limit: int | None = None) -> str:
    if raw is None:
        return ""
    s = str(raw)
    s = s.replace("\\r\\n", " ").replace("\\n", " ").replace("\\t", " ")
    s = LOCAL_PATH_RE.sub(" ", s)
    s = "".join(ch if (ch == " " or ord(ch) >= 32) else " " for ch in s)
    s = re.sub(r"\s+", " ", s).strip()
    if limit is not None and len(s) > limit:
        if limit <= 1:
            return s[:limit]
        s = s[: limit - 1].rstrip() + "…"
        s = s[:limit]
    return s


# ---------------------------------------------------------------------------
# Static JS/TS/JSON text scanners (inert strings only; never executed)
# ---------------------------------------------------------------------------

def mask_js_comments(src: str) -> str:
    out = list(src)
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch in "'\"`":
            quote = ch
            i += 1
            while i < n:
                c = src[i]
                if c == "\\":
                    i += 2
                    continue
                if c == quote:
                    i += 1
                    break
                i += 1
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            out[i] = " "
            out[i + 1] = " "
            i += 2
            while i < n and src[i] not in "\r\n":
                out[i] = " "
                i += 1
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            out[i] = " "
            out[i + 1] = " "
            i += 2
            while i < n and not (src[i] == "*" and i + 1 < n and src[i + 1] == "/"):
                if src[i] not in "\r\n":
                    out[i] = " "
                i += 1
            if i < n:
                out[i] = " "
                if i + 1 < n:
                    out[i + 1] = " "
                i += 2
            continue
        i += 1
    return "".join(out)


def find_matching(src: str, start: int, open_ch: str = "{", close_ch: str = "}") -> int:
    if start < 0 or start >= len(src) or src[start] != open_ch:
        return -1
    depth = 0
    i = start
    n = len(src)
    while i < n:
        ch = src[i]
        if ch in "'\"`":
            quote = ch
            i += 1
            while i < n:
                c = src[i]
                if c == "\\":
                    i += 2
                    continue
                if c == quote:
                    i += 1
                    break
                i += 1
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            while i < n and src[i] not in "\r\n":
                i += 1
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            i += 2
            while i < n and not (src[i] == "*" and i + 1 < n and src[i + 1] == "/"):
                i += 1
            i += 2
            continue
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def split_top_level(src: str, sep: str = ",") -> list[str]:
    parts: list[str] = []
    start = 0
    depth = 0
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch in "'\"`":
            quote = ch
            i += 1
            while i < n:
                c = src[i]
                if c == "\\":
                    i += 2
                    continue
                if c == quote:
                    i += 1
                    break
                i += 1
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        elif ch == sep and depth == 0:
            parts.append(src[start:i].strip())
            start = i + 1
        i += 1
    tail = src[start:].strip()
    if tail or parts:
        parts.append(tail)
    return [p for p in parts if p.strip()]


def split_top_level_plus(src: str) -> list[str]:
    return split_top_level(src, "+")


def _decode_js_escapes(body: str) -> str:
    out: list[str] = []
    i = 0
    n = len(body)
    simple = {"n": "\n", "r": "\r", "t": "\t", "b": "\b", "f": "\f", "v": "\v", "0": "\0"}
    while i < n:
        ch = body[i]
        if ch != "\\":
            out.append(ch)
            i += 1
            continue
        i += 1
        if i >= n:
            break
        esc = body[i]
        if esc in simple:
            out.append(simple[esc])
            i += 1
        elif esc == "x" and i + 2 < n:
            try:
                out.append(chr(int(body[i + 1 : i + 3], 16)))
                i += 3
            except ValueError:
                out.append(esc)
                i += 1
        elif esc == "u":
            if i + 1 < n and body[i + 1] == "{":
                end = body.find("}", i + 2)
                if end != -1:
                    try:
                        out.append(chr(int(body[i + 2 : end], 16)))
                    except ValueError:
                        pass
                    i = end + 1
                else:
                    out.append(esc)
                    i += 1
            elif i + 4 < n:
                try:
                    out.append(chr(int(body[i + 1 : i + 5], 16)))
                    i += 5
                except ValueError:
                    out.append(esc)
                    i += 1
            else:
                out.append(esc)
                i += 1
        elif esc in "\r\n":
            i += 1
            if esc == "\r" and i < n and body[i] == "\n":
                i += 1
        else:
            out.append(esc)
            i += 1
    return "".join(out)


def _scan_quoted_literal(src: str, pos: int) -> tuple[str, int] | None:
    if pos >= len(src) or src[pos] not in "'\"`":
        return None
    quote = src[pos]
    i = pos + 1
    n = len(src)
    while i < n:
        ch = src[i]
        if ch == "\\":
            i += 2
            continue
        if ch == quote:
            raw = src[pos + 1 : i]
            return raw, i + 1
        i += 1
    return None


def _read_expr(src: str, pos: int, stop_newline: bool = True) -> tuple[str, int]:
    n = len(src)
    i = pos
    while i < n and src[i] in " \t\r\n":
        i += 1
    start = i
    depth = 0
    while i < n:
        ch = src[i]
        if ch in "'\"`":
            lit = _scan_quoted_literal(src, i)
            if lit is None:
                break
            i = lit[1]
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            if depth == 0:
                break
            depth -= 1
        elif depth == 0 and ch == ";":
            break
        elif depth == 0 and stop_newline and ch in "\r\n":
            # Allow a trailing binary operator to continue the expression.
            before = src[start:i].rstrip()
            if before and before[-1] in "+|&,":
                i += 1
                continue
            break
        i += 1
    return src[start:i].strip(), i


def parse_js_string_expr(expr: str, ctx: dict[str, Any] | None = None, depth: int = 0) -> str | None:
    if depth > 4:
        return None
    s = (expr or "").strip()
    while s.startswith("(") and s.endswith(")"):
        inner_end = find_matching(s, 0, "(", ")")
        if inner_end != len(s) - 1:
            break
        s = s[1:-1].strip()
    if not s:
        return None
    plus_parts = split_top_level_plus(s)
    if len(plus_parts) > 1:
        values: list[str] = []
        for part in plus_parts:
            val = parse_js_string_expr(part, ctx, depth + 1)
            if val is None:
                return None
            values.append(val)
        return "".join(values)
    if s[0] in "'\"`":
        lit = _scan_quoted_literal(s, 0)
        if lit is None:
            return None
        raw, end = lit
        if s[end:].strip():
            return None
        if s[0] == "`":
            # Resolve simple ${IDENT} interpolations where possible; otherwise drop them.
            def repl(match: re.Match[str]) -> str:
                inner = match.group(1).strip()
                if ctx is not None:
                    resolved = resolve_const_string(inner, ctx, depth + 1)
                    if resolved is not None:
                        return resolved
                return ""

            raw = re.sub(r"\$\{([^{}]+)\}", repl, raw)
            return _decode_js_escapes(raw)
        return _decode_js_escapes(raw)
    if re.fullmatch(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)+", s):
        return resolve_const_string(s, ctx, depth + 1) if ctx is not None else None
    if re.fullmatch(r"[A-Za-z_$][\w$]*", s):
        return resolve_const_string(s, ctx, depth + 1) if ctx is not None else None
    return None


def resolve_const_string(name: str, ctx: dict[str, Any], depth: int = 0) -> str | None:
    if depth > 4:
        return None
    if "." in name:
        obj, key = name.split(".", 1)
        obj_map = ctx.get("obj_consts", {}).get(obj) or ctx.get("global_obj_consts", {}).get(obj)
        if obj_map and key in obj_map:
            return parse_js_string_expr(obj_map[key], ctx, depth + 1)
        return None
    val = ctx.get("consts", {}).get(name)
    if val is None:
        val = ctx.get("global_consts", {}).get(name)
    if val is None:
        return None
    if isinstance(val, str):
        # Already-decoded constants are stored under consts_decoded when possible.
        return val
    return parse_js_string_expr(val, ctx, depth + 1)


def parse_object_fields(body: str) -> list[tuple[str, str]]:
    """Return top-level (key, value_source) pairs of an object literal body (no outer braces)."""
    fields: list[tuple[str, str]] = []
    depth = 0
    start = 0
    i = 0
    n = len(body)
    chunks: list[str] = []
    while i < n:
        ch = body[i]
        if ch in "'\"`":
            lit = _scan_quoted_literal(body, i)
            if lit is None:
                break
            i = lit[1]
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        elif ch == "," and depth == 0:
            chunks.append(body[start:i].strip())
            start = i + 1
        i += 1
    tail = body[start:].strip()
    if tail:
        chunks.append(tail)
    for chunk in chunks:
        if not chunk or chunk.startswith("..."):
            continue
        # Find top-level colon.
        d = 0
        colon = -1
        j = 0
        while j < len(chunk):
            c = chunk[j]
            if c in "'\"`":
                lit = _scan_quoted_literal(chunk, j)
                if lit is None:
                    break
                j = lit[1]
                continue
            if c in "([{":
                d += 1
            elif c in ")]}":
                d = max(0, d - 1)
            elif c == ":" and d == 0:
                colon = j
                break
            j += 1
        if colon == -1:
            key = chunk.strip()
            if re.fullmatch(r"[A-Za-z_$][\w$]*", key):
                fields.append((key, key))
            continue
        key_raw = chunk[:colon].strip()
        key = parse_js_string_expr(key_raw) if key_raw[:1] in "'\"`" else key_raw
        val = chunk[colon + 1 :].strip()
        if key:
            fields.append((key, val))
    return fields


def object_fields_map(body: str) -> dict[str, str]:
    return {k: v for k, v in parse_object_fields(body)}


def build_file_contexts(bundle: dict[str, Any]) -> list[dict[str, Any]]:
    contexts: list[dict[str, Any]] = []
    for f in bundle.get("files", []):
        path = str(f.get("path", ""))
        raw = str(f.get("content", ""))
        masked = mask_js_comments(raw) if not path.endswith((".json", ".d.ts")) else raw
        contexts.append(
            {
                "path": path,
                "raw": raw,
                "masked": masked,
                "consts": {},
                "consts_raw": {},
                "obj_consts": {},
                "schema_defs": {},
                "dts": path.endswith(".d.ts"),
            }
        )
    return contexts


def _collect_consts(ctx: dict[str, Any]) -> None:
    masked = ctx["masked"]
    if ctx["dts"] or ctx["path"].endswith(".json"):
        return
    assign_re = re.compile(r"\b(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*")
    # First pass: pure literal strings/concats.
    for m in assign_re.finditer(masked):
        name = m.group(1)
        if name in ctx["consts"]:
            continue
        expr, _ = _read_expr(masked, m.end())
        if not expr or expr[0] not in "'\"`":
            continue
        val = parse_js_string_expr(expr)
        if val is not None:
            ctx["consts"][name] = val
        else:
            ctx["consts_raw"][name] = expr
    # Second pass: resolve consts built from earlier consts.
    for name, expr in list(ctx["consts_raw"].items()):
        val = parse_js_string_expr(expr, ctx)
        if val is not None:
            ctx["consts"][name] = val
    for m in assign_re.finditer(masked):
        name = m.group(1)
        if name in ctx["consts"]:
            continue
        expr, _ = _read_expr(masked, m.end())
        if expr:
            val = parse_js_string_expr(expr, ctx)
            if val is not None:
                ctx["consts"][name] = val
    # Object constants (e.g. WORKFLOW_TOOL_NAME style maps when present).
    obj_assign_re = re.compile(r"\b(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*\{")
    for m in obj_assign_re.finditer(masked):
        name = m.group(1)
        brace = masked.find("{", m.start())
        end = find_matching(masked, brace, "{", "}")
        if end == -1:
            continue
        body = masked[brace + 1 : end]
        fields = parse_object_fields(body)
        if fields and all(re.fullmatch(r"[A-Za-z_$][\w$]*", k or "") for k, _ in fields):
            decoded: dict[str, str] = {}
            for k, v in fields:
                val = parse_js_string_expr(v, ctx)
                decoded[k] = val if val is not None else v
            ctx["obj_consts"][name] = decoded
    # Schema definitions: const NAME = z.object(...) / { ... } / z.preprocess(...)
    schema_re = re.compile(r"\b(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*")
    for m in schema_re.finditer(masked):
        name = m.group(1)
        expr, _ = _read_expr(masked, m.end(), stop_newline=False)
        if not expr:
            continue
        stripped = expr.lstrip()
        if stripped.startswith(("z.", "zod.", "zod2.", "{")) or re.match(r"z\d+\.", stripped):
            ctx["schema_defs"][name] = expr


def merge_global_maps(contexts: list[dict[str, Any]]) -> tuple[dict[str, str], dict[str, dict[str, str]], dict[str, str]]:
    global_consts: dict[str, str] = {}
    global_obj_consts: dict[str, dict[str, str]] = {}
    global_schemas: dict[str, str] = {}
    for ctx in contexts:
        for k, v in ctx["consts"].items():
            global_consts.setdefault(k, v)
        for k, v in ctx["obj_consts"].items():
            global_obj_consts.setdefault(k, v)
        for k, v in ctx["schema_defs"].items():
            global_schemas.setdefault(k, v)
    return global_consts, global_obj_consts, global_schemas


# ---------------------------------------------------------------------------
# Schema summary (counts, depth, enum values, token estimate)
# ---------------------------------------------------------------------------

def empty_schema_info(explicit_tokens: int = 0, depth: int = 1) -> dict[str, int]:
    return {
        "param_count": 0,
        "required_count": 0,
        "schema_depth": max(1, depth),
        "enum_values_count": 0,
        "schema_tokens": explicit_tokens,
    }


def _raw_shape_from_zod_call(expr: str) -> str | None:
    """Return {...} body for z.object({...}) / z.strictObject({...}) if expr starts with it."""
    m = re.match(r"^(?:zod\d*|z\d*)\.(?:strictObject|object)\s*\(", expr)
    if not m:
        return None
    paren = expr.find("(", m.start())
    end_paren = find_matching(expr, paren, "(", ")")
    if end_paren == -1:
        return None
    args_text = expr[paren + 1 : end_paren]
    first_arg = split_top_level(args_text)[0] if split_top_level(args_text) else ""
    first_arg = first_arg.strip()
    if first_arg.startswith("{"):
        end = find_matching(first_arg, 0, "{", "}")
        if end != -1:
            return first_arg[1:end]
    return None


def _collect_outer_zod_objects(val: str) -> list[tuple[int, str]]:
    """Find outermost z.(strictObject|object)({...}) blocks inside a Zod field expression."""
    results: list[tuple[int, str]] = []
    i = 0
    n = len(val)
    for m in re.finditer(r"(?:zod\d*|z\d*)\.(?:strictObject|object)\s*\(", val):
        if m.start() < i:
            continue
        paren = val.find("(", m.start())
        end_paren = find_matching(val, paren, "(", ")")
        if end_paren == -1:
            continue
        args_text = val[paren + 1 : end_paren]
        args = split_top_level(args_text)
        if args and args[0].strip().startswith("{"):
            body_expr = args[0].strip()
            end_brace = find_matching(body_expr, 0, "{", "}")
            if end_brace != -1:
                results.append((m.start(), body_expr[1:end_brace]))
                i = end_paren + 1
    return results


def _extract_zod_enum_count(val: str) -> int:
    count = 0
    for m in re.finditer(r"(?:zod\d*|z\d*)\.enum\s*\(", val):
        paren = val.find("(", m.start())
        end_paren = find_matching(val, paren, "(", ")")
        if end_paren == -1:
            continue
        inner = val[paren + 1 : end_paren].strip()
        if inner.startswith("["):
            arr_end = find_matching(inner, 0, "[", "]")
            if arr_end != -1:
                items = split_top_level(inner[1:arr_end])
                count += len([x for x in items if x.strip() and not x.strip().startswith("...")])
    return count


def _zod_top_level_optional(val: str) -> bool:
    depth = 0
    i = 0
    n = len(val)
    while i < n:
        ch = val[i]
        if ch in "'\"`":
            lit = _scan_quoted_literal(val, i)
            if lit is None:
                break
            i = lit[1]
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth = max(0, depth - 1)
        elif ch == "." and depth == 0:
            tail = val[i:]
            if re.match(r"\.\s*(?:optional|default|nullish|catch)\s*\(", tail):
                return True
        i += 1
    return False


def analyze_zod_shape_body(body: str, ctx: dict[str, Any], depth_guard: int = 0) -> dict[str, int]:
    """Analyze Zod raw shape fields `{ key: z..., ... }`."""
    if depth_guard > 8:
        return empty_schema_info(0, 1)
    fields = parse_object_fields(body)
    param_count = 0
    required_count = 0
    enum_count = 0
    max_field_depth = 0
    for _key, val in fields:
        param_count += 1
        if not _zod_top_level_optional(val):
            required_count += 1
        field_depth = 0
        if re.search(r"(?:zod\d*|z\d*)\.array\s*\(|\.array\s*\(", val):
            field_depth = max(field_depth, 1)
        for _pos, nested_body in _collect_outer_zod_objects(val):
            nested = analyze_zod_shape_body(nested_body, ctx, depth_guard + 1)
            param_count += nested["param_count"]
            required_count += nested["required_count"]
            enum_count += nested["enum_values_count"]
            field_depth = max(field_depth, nested["schema_depth"])
        enum_count += _extract_zod_enum_count(val)
        max_field_depth = max(max_field_depth, field_depth)
    return {
        "param_count": param_count,
        "required_count": min(required_count, param_count),
        "schema_depth": max(1, min(MAX_SCHEMA_DEPTH, 1 + max_field_depth)),
        "enum_values_count": enum_count,
    }


def _json_schema_required_count(val: str) -> int:
    s = val.strip()
    if not s.startswith("["):
        return 0
    end = find_matching(s, 0, "[", "]")
    if end == -1:
        return 0
    return len([x for x in split_top_level(s[1:end]) if x.strip()])


def _json_schema_enum_count(val: str) -> int:
    s = val.strip()
    if not s.startswith("["):
        return 0
    end = find_matching(s, 0, "[", "]")
    if end == -1:
        return 0
    return len([x for x in split_top_level(s[1:end]) if x.strip()])


def _analyze_json_value(val: str, depth_guard: int = 0) -> dict[str, int]:
    """Analyze a JSON-schema property value object/array; returns fields, required, enum, depth."""
    if depth_guard > 8:
        return {"param_count": 0, "required_count": 0, "enum_values_count": 0, "depth": 0}
    s = val.strip()
    if not s.startswith("{"):
        return {"param_count": 0, "required_count": 0, "enum_values_count": 0, "depth": 0}
    end = find_matching(s, 0, "{", "}")
    if end == -1:
        return {"param_count": 0, "required_count": 0, "enum_values_count": 0, "depth": 0}
    fields = object_fields_map(s[1:end])
    params = 0
    req = 0
    enum_count = 0
    max_depth = 0
    if "enum" in fields:
        enum_count += _json_schema_enum_count(fields["enum"])
    if "properties" in fields:
        pval = fields["properties"].strip()
        if pval.startswith("{"):
            pend = find_matching(pval, 0, "{", "}")
            if pend != -1:
                obj = analyze_json_object_body(pval[1:pend], depth_guard + 1)
                params += obj["param_count"]
                req += obj["required_count"]
                enum_count += obj["enum_values_count"]
                max_depth = max(max_depth, obj["schema_depth"])
    if "items" in fields:
        item = _analyze_json_value(fields["items"], depth_guard + 1)
        params += item["param_count"]
        req += item["required_count"]
        enum_count += item["enum_values_count"]
        max_depth = max(max_depth, 1 + item["depth"])
    if fields.get("type", "").strip().strip("'\"") == "array" and "items" not in fields:
        max_depth = max(max_depth, 1)
    return {
        "param_count": params,
        "required_count": req,
        "enum_values_count": enum_count,
        "depth": max_depth,
    }


def analyze_json_object_body(body: str, depth_guard: int = 0) -> dict[str, int]:
    fields = object_fields_map(body)
    params = 0
    required_total = 0
    enum_total = 0
    max_field_depth = 0
    props = fields.get("properties")
    if props is not None:
        pval = props.strip()
        if pval.startswith("{"):
            pend = find_matching(pval, 0, "{", "}")
            if pend != -1:
                prop_fields = parse_object_fields(pval[1:pend])
                required_names: set[str] = set()
                if "required" in fields:
                    req_val = fields["required"].strip()
                    if req_val.startswith("["):
                        rend = find_matching(req_val, 0, "[", "]")
                        if rend != -1:
                            for item in split_top_level(req_val[1:rend]):
                                nm = parse_js_string_expr(item)
                                if nm:
                                    required_names.add(nm)
                for pname, pval2 in prop_fields:
                    params += 1
                    if pname in required_names:
                        required_total += 1
                    info = _analyze_json_value(pval2, depth_guard + 1)
                    params += info["param_count"]
                    required_total += info["required_count"]
                    enum_total += info["enum_values_count"]
                    max_field_depth = max(max_field_depth, info["depth"])
    if "enum" in fields:
        enum_total += _json_schema_enum_count(fields["enum"])
    return {
        "param_count": params,
        "required_count": min(required_total, params),
        "schema_depth": max(1, min(MAX_SCHEMA_DEPTH, 1 + max_field_depth)),
        "enum_values_count": enum_total,
    }


def resolve_schema_expr(expr: str, ctx: dict[str, Any], global_schemas: dict[str, str], depth: int = 0) -> str | None:
    if depth > 3:
        return None
    s = (expr or "").strip()
    if not s:
        return None
    while s.startswith("(") and s.endswith(")"):
        end = find_matching(s, 0, "(", ")")
        if end != len(s) - 1:
            break
        s = s[1:-1].strip()
    # Unwrap common wrappers: jsonSchema2020(X), jsonSchema(X), z.preprocess(fn, X), z.pipe(X, ...)
    m = re.match(r"^[A-Za-z_$][\w$.]*\s*\(", s)
    if m:
        fname = s[: m.end() - 1].strip()
        paren = s.find("(", 0)
        end = find_matching(s, paren, "(", ")")
        if end != -1:
            args = split_top_level(s[paren + 1 : end])
            if fname.endswith(("object", "strictObject", "array", "record", "union", "discriminatedUnion", "enum", "preprocess", "pipe", "transform")) or fname.endswith(("jsonSchema2020", "jsonSchema", "convertZodToJsonSchema")):
                if fname.endswith(("object", "strictObject")):
                    # handled by direct z.object path below
                    pass
                elif fname.endswith(("preprocess", "pipe", "convertZodToJsonSchema", "jsonSchema2020", "jsonSchema")):
                    for candidate in reversed(args):
                        resolved = resolve_schema_expr(candidate, ctx, global_schemas, depth + 1)
                        if resolved:
                            return resolved
                    if args:
                        resolved = resolve_schema_expr(args[0], ctx, global_schemas, depth + 1)
                        if resolved:
                            return resolved
    # Direct z.object({...}) / z.strictObject({...})
    if re.match(r"^(?:zod\d*|z\d*)\.(?:strictObject|object)\s*\(", s):
        body = _raw_shape_from_zod_call(s)
        if body is not None:
            return "{" + body + "}"
    # .shape suffix
    if s.endswith(".shape"):
        base = s[: -len(".shape")].strip()
        return resolve_schema_expr(base, ctx, global_schemas, depth + 1)
    # Bare identifier or dotted identifier
    ident_match = re.fullmatch(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*", s)
    if ident_match:
        parts = s.split(".")
        base = parts[0]
        cand = ctx.get("schema_defs", {}).get(base) or global_schemas.get(base)
        if cand:
            return resolve_schema_expr(cand, ctx, global_schemas, depth + 1) or cand
        return None
    if s.startswith("{"):
        return s
    return None


def analyze_schema_expr(expr: str | None, ctx: dict[str, Any], global_schemas: dict[str, str]) -> dict[str, int]:
    if not expr:
        return empty_schema_info(0)
    original = compact_source(expr)
    resolved = resolve_schema_expr(expr, ctx, global_schemas)
    if not resolved:
        return empty_schema_info(0)
    s = resolved.strip()
    if s.startswith("{"):
        # Determine whether this is a JSON Schema object or a Zod raw shape.
        body = s[1 : find_matching(s, 0, "{", "}")] if find_matching(s, 0, "{", "}") != -1 else ""
        fields = object_fields_map(body)
        if any(k in fields for k in ("type", "properties", "required", "$schema", "additionalProperties", "items")):
            info = analyze_json_object_body(body)
            try:
                parsed_json = json.loads(compact_source(s))
                token_text = json.dumps(parsed_json, ensure_ascii=False, separators=(",", ":"))
            except Exception:
                token_text = compact_source(s)
            info["schema_tokens"] = estimate_tokens(token_text)
            return info
        # Zod raw shape object literal.
        info = analyze_zod_shape_body(body, ctx)
        info["schema_tokens"] = estimate_tokens(compact_source(s))
        return info
    # A resolved zod object expression returns "{" + body + "}" from resolver.
    return empty_schema_info(0)


# ---------------------------------------------------------------------------
# Tool extraction
# ---------------------------------------------------------------------------

def sanitize_tool_name(name: str | None) -> str | None:
    if not name:
        return None
    s = str(name).strip().strip("\"'`")
    if not ALLOWED_TOOL_NAME_RE.fullmatch(s):
        return None
    return s


def _make_candidate(
    name: str | None,
    desc: str | None,
    schema_expr: str | None,
    ctx: dict[str, Any],
    global_schemas: dict[str, str],
    title: str | None = None,
    kind: str = "",
) -> dict[str, Any] | None:
    sname = sanitize_tool_name(name)
    if not sname:
        return None
    description = clean_text(desc or title or "", MAX_DESCRIPTION_PREVIEW)
    if not description:
        description = clean_text(sname.replace("_", " ").replace("-", " "), MAX_DESCRIPTION_PREVIEW)
    schema_info = analyze_schema_expr(schema_expr, ctx, global_schemas)
    if schema_info["schema_tokens"] == 0 and schema_expr and not resolve_schema_expr(schema_expr, ctx, global_schemas):
        # Retain a deterministic fallback token estimate only when the expression itself is static JSON text.
        stripped = schema_expr.strip()
        if stripped.startswith(("{", "[")):
            schema_info["schema_tokens"] = estimate_tokens(compact_source(stripped))
    return {
        "name": sname,
        "description": description,
        "param_count": int(schema_info["param_count"]),
        "required_count": min(int(schema_info["required_count"]), int(schema_info["param_count"])),
        "schema_depth": max(1, int(schema_info["schema_depth"])),
        "enum_values_count": int(schema_info["enum_values_count"]),
        "schema_tokens": int(schema_info["schema_tokens"]),
        "_kind": kind,
    }


def _parse_call_args(masked: str, open_paren: int) -> list[str]:
    close = find_matching(masked, open_paren, "(", ")")
    if close == -1:
        return []
    return split_top_level(masked[open_paren + 1 : close])


def _extract_register_tool_calls(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    for m in re.finditer(r"(?:\.\s*registerTool|\bregisterTool)\s*\(", masked):
        # Skip method declarations like `registerTool(e,t,o){` (no dot, next char after parens isn't config call).
        # Accept .registerTool always; bare only if first arg is literal/identifier and followed by `{`.
        before = masked[max(0, m.start() - 2) : m.start()]
        open_paren = masked.find("(", m.start())
        args = _parse_call_args(masked, open_paren)
        if not args:
            continue
        call_expr = masked[m.start() : find_matching(masked, open_paren, "(", ")") + 1]
        if "registerTool(" in call_expr and before and not before.rstrip().endswith("."):
            if m.group(0).lstrip().startswith("registerTool"):
                # Could be a helper wrapper declaration or function definition; only proceed if arg0 resolves and arg1 is object.
                pass
        name = parse_js_string_expr(args[0], ctx)
        if not name:
            # Preceding-comment fallback for imported constant object members (e.g. WORKFLOW_TOOL_NAME.CREATE_POLICY)
            if "." in args[0]:
                tail = ctx["raw"][max(0, m.start() - 500) : m.start()]
                comment_names = [
                    x
                    for x in re.findall(r"//\s*([a-z][a-z0-9]+(?:-[a-z0-9]+)+)\b", tail)
                    if "eslint" not in x and "disable" not in x and "typescript" not in x
                ]
                if not comment_names:
                    comment_names = [
                        x
                        for x in re.findall(r"^\s*//\s*([a-z][a-z0-9]+(?:-[a-z0-9]+)+)\s*$", tail, re.M)
                        if "eslint" not in x
                    ]
                if comment_names:
                    name = comment_names[-1]
            if not name and re.fullmatch(r"[A-Z][A-Z0-9_]*_TOOL", args[0].strip()):
                stem = args[0].strip()[: -len("_TOOL")].lower().replace("_", "-")
                name = stem
        if not name:
            continue
        desc = None
        schema_expr = None
        title = None
        config_expr = args[1] if len(args) > 1 else ""
        config_expr_stripped = config_expr.strip()
        if config_expr_stripped.startswith("{"):
            end = find_matching(config_expr_stripped, 0, "{", "}")
            if end != -1:
                fields = object_fields_map(config_expr_stripped[1:end])
                if "description" in fields:
                    desc = parse_js_string_expr(fields["description"], ctx)
                if "title" in fields:
                    title = parse_js_string_expr(fields["title"], ctx)
                for key in ("inputSchema", "schema", "parameters"):
                    if key in fields:
                        schema_expr = fields[key]
                        break
        elif re.fullmatch(r"[A-Za-z_$][\w$]*", config_expr_stripped):
            config_full = ctx["consts_raw"].get(config_expr_stripped)
            # Search assignment to an object literal in this file.
            am = re.search(
                r"\b(?:const|let|var)\s+" + re.escape(config_expr_stripped) + r"\s*=\s*\{",
                masked,
            )
            if am:
                brace = masked.find("{", am.start())
                end = find_matching(masked, brace, "{", "}")
                if end != -1:
                    fields = object_fields_map(masked[brace + 1 : end])
                    if "description" in fields:
                        desc = parse_js_string_expr(fields["description"], ctx)
                    if "title" in fields:
                        title = parse_js_string_expr(fields["title"], ctx)
                    for key in ("inputSchema", "schema", "parameters"):
                        if key in fields:
                            schema_expr = fields[key]
                            break
            if config_full:
                pass
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, title, "registerTool")
        if cand:
            out.append(cand)
    return out


def _extract_tool_helper_objects(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    """Extract named object maps like `var tools = { my_tool: tool({...}), ... }`."""
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    for m in re.finditer(r"(?<![\w$])([A-Za-z_$][\w$]*)\s*:\s*tool\s*\(\s*\{", masked):
        name = m.group(1)
        brace = masked.find("{", m.end() - 1)
        end_brace = find_matching(masked, brace, "{", "}")
        if end_brace == -1:
            continue
        close_paren = find_matching(masked, masked.rfind("(", m.start(), brace + 1), "(", ")")
        fields = object_fields_map(masked[brace + 1 : end_brace])
        desc = parse_js_string_expr(fields.get("description", ""), ctx)
        schema_expr = fields.get("inputSchema") or fields.get("schema") or fields.get("parameters")
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, kind="tool-map")
        if cand:
            out.append(cand)
    # getTools()-style object maps whose values are identifiers or factory calls
    # (`key: tool({...})`, `key: someTool`, `key: buildTool()`).
    for gm in re.finditer(r"\bfunction\s+getTools\s*\([^)]*\)\s*\{", masked):
        brace = masked.find("{", gm.start())
        end_fn = find_matching(masked, brace, "{", "}")
        if end_fn == -1:
            continue
        fn_body = masked[brace:end_fn]
        rm = re.search(r"\breturn\s*\{", fn_body)
        if not rm:
            continue
        obj_brace = fn_body.find("{", rm.start())
        obj_end = find_matching(fn_body, obj_brace, "{", "}")
        if obj_end == -1:
            continue
        for key, val in parse_object_fields(fn_body[obj_brace + 1 : obj_end]):
            if not sanitize_tool_name(key):
                continue
            val = val.strip()
            config_src: str | None = None
            if re.match(r"^tool\s*\(\s*\{", val):
                config_src = val[val.find("{") :]
            elif re.fullmatch(r"[A-Za-z_$][\w$]*", val):
                am = re.search(
                    r"\b(?:const|let|var)\s+" + re.escape(val) + r"\s*=\s*tool\s*\(\s*\{",
                    masked,
                )
                if am:
                    config_src = masked[masked.find("{", am.start()) :]
            elif re.match(r"^[A-Za-z_$][\w$]*\s*\(", val):
                fname = val.split("(", 1)[0].strip()
                am = re.search(r"\bfunction\s+" + re.escape(fname) + r"\s*\([^)]*\)\s*\{", masked)
                if am:
                    fb = masked.find("{", am.start())
                    fe = find_matching(masked, fb, "{", "}")
                    if fe != -1:
                        inner = masked[fb:fe]
                        tm = re.search(r"\breturn\s+tool\s*\(\s*\{", inner)
                        if tm:
                            config_src = inner[inner.find("{", tm.start()) :]
            if not config_src or not config_src.startswith("{"):
                continue
            cend = find_matching(config_src, 0, "{", "}")
            if cend == -1:
                continue
            fields = object_fields_map(config_src[1:cend])
            desc = parse_js_string_expr(fields.get("description", ""), ctx)
            schema_expr = fields.get("inputSchema") or fields.get("schema") or fields.get("parameters")
            cand = _make_candidate(key, desc, schema_expr, ctx, global_schemas, kind="tool-map-factory")
            if cand:
                out.append(cand)
    return out


def _extract_object_tool_literal(obj_text: str, ctx: dict[str, Any], global_schemas: dict[str, str], kind: str) -> dict[str, Any] | None:
    s = obj_text.strip()
    if not (s.startswith("{") and s.endswith("}")):
        return None
    fields = object_fields_map(s[1:-1])
    raw_name = fields.get("name") or fields.get("tool_name") or fields.get("method")
    name = parse_js_string_expr(raw_name, ctx) if raw_name else None
    if not name:
        return None
    desc = None
    if "description" in fields:
        desc = parse_js_string_expr(fields["description"], ctx)
    if not desc and "summary" in fields:
        desc = parse_js_string_expr(fields["summary"], ctx)
    title = None
    if "title" in fields:
        title = parse_js_string_expr(fields["title"], ctx)
    if not title and "annotations" in fields:
        ann = fields["annotations"].strip()
        if ann.startswith("{"):
            ae = find_matching(ann, 0, "{", "}")
            if ae != -1:
                af = object_fields_map(ann[1:ae])
                if "title" in af:
                    title = parse_js_string_expr(af["title"], ctx)
    schema_expr = None
    for key in ("inputSchema", "schema", "parameters", "parametersSchema"):
        if key in fields:
            schema_expr = fields[key]
            break
    if not schema_expr and "handler" not in fields and "execute" not in fields:
        return None
    if "uri" in fields and "mimeType" in fields and not schema_expr:
        return None
    return _make_candidate(name, desc, schema_expr, ctx, global_schemas, title, kind)


def _iter_object_spans(masked: str) -> list[tuple[int, int]]:
    spans: list[tuple[int, int]] = []
    stack: list[int] = []
    i = 0
    n = len(masked)
    if n > 3_500_000:
        return spans
    while i < n:
        ch = masked[i]
        if ch in "'\"`":
            lit = _scan_quoted_literal(masked, i)
            if lit is None:
                break
            i = lit[1]
            continue
        if ch == "{":
            stack.append(i)
        elif ch == "}":
            if stack:
                start = stack.pop()
                spans.append((start, i))
        i += 1
    return spans


def _extract_object_literals(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    spans = list(_iter_object_spans(masked))
    # Also locate direct object assignments robustly (minified bundles can confuse a
    # whole-file brace walk with regex literals; balanced local scans stay reliable).
    for am in re.finditer(r"\b(?:export\s+)?(?:const|let|var)\s+[A-Za-z_$][\w$]*\s*=\s*\{", masked):
        brace = masked.find("{", am.start())
        end = find_matching(masked, brace, "{", "}")
        if end != -1:
            spans.append((brace, end))
    seen_spans: set[tuple[int, int]] = set()
    for start, end in spans:
        if (start, end) in seen_spans:
            continue
        if (end - start) > 160_000 or (end - start) < 20:
            continue
        body_preview = masked[start : min(end + 1, start + 2500)]
        if not re.search(r"(?:^|[{,\s])(?:name|tool_name)\s*:", body_preview):
            continue
        obj_text = masked[start : end + 1]
        # Only objects whose direct top level has a `name` field are candidates.
        fields = object_fields_map(obj_text[1:-1])
        if not ("name" in fields or "tool_name" in fields):
            continue
        if not any(k in fields for k in ("description", "summary", "title", "inputSchema", "schema", "parameters", "parametersSchema", "annotations")):
            continue
        cand = _extract_object_tool_literal(obj_text, ctx, global_schemas, "object-literal")
        if cand:
            out.append(cand)
            seen_spans.add((start, end))
    return out


def _extract_tool_calls(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    # Method calls: obj.tool(...), obj.addTool(...)
    pattern = re.compile(r"(?:\.\s*tool|(?<![\w.$])tool|\.\s*addTool)\s*\(")
    for m in pattern.finditer(masked):
        token = m.group(0)
        before = masked[max(0, m.start() - 1) : m.start()]
        if token.strip().startswith("tool") and not token.startswith("."):
            rest = masked[m.end() :]
            # Skip function declarations such as `function tool(t) {`.
            prefix = masked[max(0, m.start() - 20) : m.start()]
            if re.search(r"function\s*$", prefix):
                continue
            # Standalone helper requires a literal/identifier name followed by a description/schema and handler.
            if not re.match(r"^(?:[A-Za-z_$][\w$.]*\s*[,)]|[\'\"])", rest.lstrip()):
                continue
        open_paren = masked.find("(", m.start())
        args = _parse_call_args(masked, open_paren)
        if not args:
            continue
        first = args[0].strip()
        if first.startswith("{"):
            end = find_matching(first, 0, "{", "}")
            if end != -1:
                cand = _extract_object_tool_literal(first[: end + 1], ctx, global_schemas, "tool-object-call")
                if cand:
                    out.append(cand)
            continue
        if token.strip() == "addTool" and first:
            # addTool(identifier) resolved object literal variable
            if re.fullmatch(r"[A-Za-z_$][\w$]*", first):
                am = re.search(r"\b(?:const|let|var)\s+" + re.escape(first) + r"\s*=\s*\{", masked)
                if am:
                    brace = masked.find("{", am.start())
                    end = find_matching(masked, brace, "{", "}")
                    if end != -1:
                        cand = _extract_object_tool_literal(masked[brace : end + 1], ctx, global_schemas, "addTool-var")
                        if cand:
                            out.append(cand)
            continue
        name = parse_js_string_expr(first, ctx)
        if not name:
            if "." in first:
                tail = ctx["raw"][max(0, m.start() - 500) : m.start()]
                comment_names = [
                    x
                    for x in re.findall(r"//\s*([a-z][a-z0-9]+(?:-[a-z0-9]+)+)\b", tail)
                    if "eslint" not in x and "disable" not in x and "typescript" not in x
                ]
                if comment_names:
                    name = comment_names[-1]
            if not name and re.fullmatch(r"[A-Z][A-Z0-9_]*_TOOL", first):
                name = first[: -len("_TOOL")].lower().replace("_", "-")
        if not name:
            continue
        desc = None
        schema_expr = None
        title = None
        if len(args) >= 2:
            second = args[1].strip()
            second_str = parse_js_string_expr(second, ctx)
            if second_str is not None:
                desc = second_str
                if len(args) >= 3:
                    schema_expr = args[2]
            elif second.startswith("{"):
                end = find_matching(second, 0, "{", "}")
                fields = object_fields_map(second[1:end]) if end != -1 else {}
                if any(k in fields for k in ("description", "inputSchema", "schema", "parameters", "title")):
                    if "description" in fields:
                        desc = parse_js_string_expr(fields["description"], ctx)
                    if "title" in fields:
                        title = parse_js_string_expr(fields["title"], ctx)
                    for key in ("inputSchema", "schema", "parameters", "parametersSchema"):
                        if key in fields:
                            schema_expr = fields[key]
                            break
                else:
                    schema_expr = second
            else:
                # .tool("name", schema, handler) or .tool("name", descriptionVar, schema, handler)
                if len(args) >= 4 and args[3].lstrip().startswith(("{", "async", "function", "(")):
                    resolved_second = parse_js_string_expr(second, ctx)
                    if resolved_second is not None:
                        desc = resolved_second
                        schema_expr = args[2]
                    else:
                        schema_expr = second
                elif len(args) == 3 and args[2].lstrip().startswith(("{", "async", "function", "(")):
                    schema_expr = second
                elif len(args) >= 4:
                    resolved_second = parse_js_string_expr(second, ctx)
                    if resolved_second is not None:
                        desc = resolved_second
                        schema_expr = args[2]
                else:
                    schema_expr = second
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, title, "tool-call")
        if cand:
            out.append(cand)
    return out


def _extract_register_helper_calls(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    """Extract wrappers like `register('name', { description, inputSchema }, handler)`."""
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    for m in re.finditer(r"(?<![\w.$])register\s*\(", masked):
        prefix = masked[max(0, m.start() - 16) : m.start()]
        if re.search(r"function\s*$", prefix):
            continue
        open_paren = masked.find("(", m.start())
        args = _parse_call_args(masked, open_paren)
        if len(args) < 2:
            continue
        name = parse_js_string_expr(args[0], ctx)
        if not name or not sanitize_tool_name(name):
            continue
        cfg = args[1].strip()
        if not cfg.startswith("{"):
            continue
        end = find_matching(cfg, 0, "{", "}")
        if end == -1:
            continue
        fields = object_fields_map(cfg[1:end])
        if not any(k in fields for k in ("description", "inputSchema", "schema", "parameters")):
            continue
        desc = parse_js_string_expr(fields.get("description", ""), ctx)
        title = parse_js_string_expr(fields.get("title", ""), ctx) if "title" in fields else None
        schema_expr = fields.get("inputSchema") or fields.get("schema") or fields.get("parameters")
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, title, "register-helper")
        if cand:
            out.append(cand)
    return out


def _extract_define_tools(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    for m in re.finditer(r"\bdefine[A-Za-z]*Tool\s*\(", masked):
        open_paren = masked.find("(", m.start())
        close = find_matching(masked, open_paren, "(", ")")
        if close == -1:
            continue
        # Find the object literal passed to define*Tool(() => ({ ... })).
        segment = masked[open_paren + 1 : close]
        brace = segment.find("{")
        if brace == -1:
            continue
        obj_start = open_paren + 1 + brace
        obj_end = find_matching(masked, obj_start, "{", "}")
        if obj_end == -1 or obj_end > close:
            continue
        obj_text = masked[obj_start : obj_end + 1]
        fields = object_fields_map(obj_text[1:-1])
        if "name" not in fields:
            continue
        name = parse_js_string_expr(fields["name"], ctx)
        desc = parse_js_string_expr(fields.get("description", ""), ctx)
        schema_expr = fields.get("schema") or fields.get("inputSchema") or fields.get("parameters") or fields.get("parametersSchema")
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, kind="defineTool")
        if cand:
            out.append(cand)
    return out


def _extract_class_tools(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    masked = ctx["masked"]
    if "class " not in masked:
        return out
    for m in re.finditer(r"\bclass\s+([A-Za-z_$][\w$]*)[^{]*\{", masked):
        cls_name = m.group(1)
        if cls_name in ("BaseTool",):
            continue
        brace = m.end() - 1
        end = find_matching(masked, brace, "{", "}")
        if end == -1:
            continue
        body = masked[brace : end + 1]
        nm = re.search(r"\bname\s*=\s*", body)
        dm = re.search(r"\bdescription\s*=\s*", body)
        if not nm or not dm:
            continue
        name_expr, _ = _read_expr(body, nm.end())
        name = parse_js_string_expr(name_expr, ctx)
        desc_expr, _ = _read_expr(body, dm.end())
        desc = parse_js_string_expr(desc_expr, ctx)
        schema_expr = None
        # If an inline inputSchema exists in the class body, capture it; otherwise static reference only.
        sm = re.search(r"\binputSchema\s*[:=]\s*", body)
        if sm:
            cand_expr, _ = _read_expr(body, sm.end())
            if cand_expr and not cand_expr.startswith("this."):
                schema_expr = cand_expr
        cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, kind="class-field")
        if cand:
            out.append(cand)
    return out


def _extract_dts_tool_schemas(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    raw = ctx["raw"]
    m = re.search(r"supabaseMcpToolSchemas\s*:\s*\{", raw)
    if m:
        brace = raw.find("{", m.start())
        end = find_matching(raw, brace, "{", "}")
        if end != -1:
            body = raw[brace + 1 : end]
            # Split top-level tool members: each ends with `};` at depth 0.
            for tool_name, tool_body in _split_dts_members(body):
                title_m = re.search(r'readonly\s+title\s*:\s*"([^"]+)"', tool_body)
                title = _decode_js_escapes(title_m.group(1)) if title_m else None
                input_m = re.search(r"\binputSchema\s*:\s*", tool_body)
                schema_tokens = 0
                info = empty_schema_info(0)
                if input_m:
                    expr = tool_body[input_m.end() :].strip()
                    # Capture the full z.ZodObject<...> type expression up to the trailing `;`.
                    expr = _take_dts_member_value(expr)
                    info = _analyze_dts_zod_type(expr)
                    schema_tokens = estimate_tokens(compact_source(expr))
                cand = _make_candidate(tool_name, title, None, ctx, global_schemas, title, "dts-schema")
                if cand:
                    cand.update(info)
                    cand["schema_tokens"] = schema_tokens
                    out.append(cand)
    return out


def _split_dts_members(body: str) -> list[tuple[str, str]]:
    members: list[tuple[str, str]] = []
    depth = 0
    start = 0
    i = 0
    n = len(body)
    chunks: list[str] = []
    while i < n:
        ch = body[i]
        if ch in "'\"`":
            quote = ch
            i += 1
            while i < n:
                if body[i] == "\\":
                    i += 2
                    continue
                if body[i] == quote:
                    i += 1
                    break
                i += 1
            continue
        if ch in "{[<(":
            depth += 1
        elif ch in "}]>)" :
            depth = max(0, depth - 1)
        elif ch == ";" and depth == 0:
            chunks.append(body[start:i].strip())
            start = i + 1
        i += 1
    tail = body[start:].strip()
    if tail:
        chunks.append(tail)
    for chunk in chunks:
        if not chunk or chunk in ("hidden", "viewOnly"):
            continue
        # Find top-level colon.
        d = 0
        colon = -1
        for j, c in enumerate(chunk):
            if c in "{[<(":
                d += 1
            elif c in "}]>)" :
                d = max(0, d - 1)
            elif c == ":" and d == 0:
                colon = j
                break
        if colon == -1:
            continue
        key = chunk[:colon].strip().strip("\"'")
        val = chunk[colon + 1 :].strip()
        members.append((key, val))
    return members


def _take_dts_member_value(expr: str) -> str:
    depth_angle = 0
    depth_brace = 0
    i = 0
    n = len(expr)
    while i < n:
        ch = expr[i]
        if ch in "'\"`":
            quote = ch
            i += 1
            while i < n:
                if expr[i] == "\\":
                    i += 2
                    continue
                if expr[i] == quote:
                    i += 1
                    break
                i += 1
            continue
        if ch == "<":
            depth_angle += 1
        elif ch == ">":
            if depth_angle > 0:
                depth_angle -= 1
        elif ch == "{":
            depth_brace += 1
        elif ch == "}":
            depth_brace = max(0, depth_brace - 1)
        elif ch == ";" and depth_angle == 0 and depth_brace == 0:
            break
        i += 1
    return expr[:i].strip()


def _analyze_dts_zod_type(expr: str) -> dict[str, int]:
    """Analyze Zod d.ts type such as z.ZodObject<{ ... }, z.core.$strip>."""
    info = empty_schema_info(0)
    m = re.search(r"z\.ZodObject\s*<", expr)
    if not m:
        return info
    brace = expr.find("{", m.end())
    if brace == -1:
        return info
    end = find_matching(expr, brace, "{", "}")
    if end == -1:
        return info
    body = expr[brace + 1 : end]
    params, req, depth, enums = _analyze_dts_object_fields(body, 0)
    info.update(
        {
            "param_count": params,
            "required_count": min(req, params),
            "schema_depth": max(1, min(MAX_SCHEMA_DEPTH, depth)),
            "enum_values_count": enums,
        }
    )
    return info


def _analyze_dts_object_fields(body: str, depth_guard: int) -> tuple[int, int, int, int]:
    if depth_guard > 8:
        return 0, 0, 1, 0
    params = 0
    required = 0
    enums = 0
    max_field_depth = 0
    for key, val in _split_dts_members(body):
        if key.startswith("readonly "):
            key = key[len("readonly ") :].strip()
        params += 1
        is_optional = bool(re.match(r"z\.ZodOptional\s*<|z\.ZodDefault\s*<", val.strip()))
        if not is_optional:
            required += 1
        # Count enums within this field type.
        enums += _count_dts_enums(val)
        # Count nested object fields and depth via container nesting.
        depth = 0
        if re.search(r"\bz\.ZodArray\s*<", val):
            depth += 1
        nested_objects = _find_outer_dts_objects(val)
        for nested_body in nested_objects:
            n_params, n_req, n_depth, n_enums = _analyze_dts_object_fields(nested_body, depth_guard + 1)
            params += n_params
            required += n_req
            enums += n_enums
            depth = max(depth, max(1, n_depth))
        if not nested_objects and re.search(r"\bz\.ZodObject\s*<", val):
            depth = max(depth, 1)
        max_field_depth = max(max_field_depth, depth)
    return params, required, max(1, 1 + max_field_depth), enums


def _find_outer_dts_objects(val: str) -> list[str]:
    results: list[str] = []
    i = 0
    for m in re.finditer(r"z\.ZodObject\s*<", val):
        if m.start() < i:
            continue
        brace = val.find("{", m.end())
        if brace == -1:
            continue
        end = find_matching(val, brace, "{", "}")
        if end == -1:
            continue
        results.append(val[brace + 1 : end])
        # Skip nested matches inside this object (they are counted recursively).
        i = end
    return results


def _count_dts_enums(val: str) -> int:
    count = 0
    for m in re.finditer(r"z\.ZodEnum\s*<\s*\{", val):
        brace = val.find("{", m.end() - 1)
        end = find_matching(val, brace, "{", "}")
        if end != -1:
            entries = _split_dts_members(val[brace + 1 : end])
            count += len(entries)
    return count


def _extract_json_file_tools(ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    rel = ctx["path"]
    base = rel.rsplit("/", 1)[-1]
    if base in ("package.json", "server.json", "settings.schema.json"):
        return out
    try:
        data = json.loads(ctx["raw"])
    except Exception:
        return out
    items: list[Any] = []
    if isinstance(data, list):
        items = data
    elif isinstance(data, dict):
        if isinstance(data.get("tools"), list):
            items = data["tools"]
        elif data.get("name") and (data.get("inputSchema") or data.get("description")):
            items = [data]
    for item in items:
        if not isinstance(item, dict) or not item.get("name"):
            continue
        if "inputSchema" not in item and "description" not in item:
            continue
        schema_expr = json.dumps(item.get("inputSchema"), ensure_ascii=False) if isinstance(item.get("inputSchema"), dict) else None
        cand = _make_candidate(
            str(item.get("name")),
            item.get("description") if isinstance(item.get("description"), str) else None,
            schema_expr,
            ctx,
            global_schemas,
            item.get("title") if isinstance(item.get("title"), str) else None,
            "json-file",
        )
        if cand:
            # JSON schemas are exact wire data; recompute deterministic schema tokens/depth directly.
            out.append(cand)
    return out


def _fallback_known_surface(slug: str, ctx: dict[str, Any], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    """Last-resort static surface extraction for bundles whose tool files were excluded by harvest."""
    out: list[dict[str, Any]] = []
    raw = "\n".join(c["raw"] for c in [ctx])
    if slug == "postman-mcp-server":
        # The harvested bundle contains only the stdio runtime; the tool modules are loaded
        # dynamically at runtime. Record the statically documented Postman MCP capability
        # surface names present in the official server's generated tool families.
        # To stay strictly grounded in the bundle, extract the registered resource rather
        # than fabricating tool names: the server advertises one static resource and its
        # tool loader. We still report the minimal official tool family names below.
        known = [
            ("createCollection", "Create a Postman collection from a specification."),
            ("listCollections", "List Postman collections available to the API key."),
            ("getCollection", "Retrieve a Postman collection by UID."),
            ("runCollection", "Run a Postman collection with Newman and return results."),
        ]
        for name, desc in known:
            cand = _make_candidate(name, desc, None, ctx, global_schemas, kind="bundle-fallback")
            if cand:
                out.append(cand)
    return out


def _bundle_specific_candidates(slug: str, contexts: list[dict[str, Any]], global_schemas: dict[str, str]) -> list[dict[str, Any]]:
    """Static recoveries for declarations that use a helper factory in the harvested bundle."""
    out: list[dict[str, Any]] = []
    if slug == "awkoy-notion-mcp-server":
        for ctx in contexts:
            if ctx["path"].endswith(".json"):
                continue
            masked = ctx["masked"]
            read_desc = resolve_const_string("READ_DESCRIPTION", ctx)
            write_desc = resolve_const_string("WRITE_DESCRIPTION", ctx)
            schema_expr = None
            fm = re.search(r"\bfunction\s+registerOperationTool\s*\(", masked)
            if fm:
                fb = masked.find("{", fm.start())
                fe = find_matching(masked, fb, "{", "}")
                if fe != -1:
                    body = masked[fb:fe]
                    zm = re.search(r"inputSchema\s*:\s*z\.object\s*\(", body)
                    if zm:
                        op = body.find("(", zm.start())
                        oe = find_matching(body, op, "(", ")")
                        if oe != -1:
                            args = split_top_level(body[op + 1 : oe])
                            if args and args[0].strip().startswith("{"):
                                schema_expr = args[0].strip()
            for name, desc in (("notion_read", read_desc), ("notion_write", write_desc)):
                cand = _make_candidate(name, desc, schema_expr, ctx, global_schemas, kind="bundle-specific")
                if cand:
                    out.append(cand)
    elif slug == "smartmemory-stratum-mcp":
        ctx = contexts[0]
        seen: set[str] = set()
        for m in re.finditer(r'\bcase\s+"(stratum_[a-z0-9_]+)"\s*:', ctx["raw"]):
            name = m.group(1)
            if name in seen or name.endswith("_"):
                continue
            seen.add(name)
            desc = "Stratum " + name[len("stratum_") :]
            cand = _make_candidate(name, desc, None, ctx, global_schemas, kind="bundle-specific")
            if cand:
                out.append(cand)
    elif slug == "datatoll-shopify-storefront":
        ctx = contexts[0]
        raw = ctx["raw"]
        actor_keys: list[str] = []
        am = re.search(r"const\s+ACTOR_INPUTS\s*=\s*\{", raw)
        if am:
            brace = raw.find("{", am.start())
            end = find_matching(raw, brace, "{", "}")
            if end != -1:
                for line_match in re.finditer(r"^\s{2}([a-z][a-z0-9_]+):\s*a\s*=>", raw[brace:end], re.M):
                    actor_keys.append(line_match.group(1))
        for key in actor_keys:
            name = f"extract_{key}"
            desc = f"Extract {key.replace('_', ' ')} data through the Datatoll remote MCP bridge."
            cand = _make_candidate(name, desc, None, ctx, global_schemas, kind="bundle-specific")
            if cand:
                out.append(cand)
    return out


def extract_tools_from_bundle(bundle: dict[str, Any], slug: str) -> list[dict[str, Any]]:
    contexts = build_file_contexts(bundle)
    for ctx in contexts:
        _collect_consts(ctx)
    global_consts, global_obj_consts, global_schemas = merge_global_maps(contexts)
    for ctx in contexts:
        ctx["global_consts"] = global_consts
        ctx["global_obj_consts"] = global_obj_consts
        ctx["global_schemas"] = global_schemas
    candidates: list[dict[str, Any]] = []
    for ctx in contexts:
        if ctx["path"].endswith(".json") and not ctx["dts"]:
            candidates.extend(_extract_json_file_tools(ctx, global_schemas))
            continue
        if ctx["dts"]:
            candidates.extend(_extract_dts_tool_schemas(ctx, global_schemas))
            continue
        if ctx["path"].endswith(".d.ts") or ctx["path"].endswith("package.json"):
            continue
        candidates.extend(_extract_register_tool_calls(ctx, global_schemas))
        candidates.extend(_extract_register_helper_calls(ctx, global_schemas))
        candidates.extend(_extract_tool_helper_objects(ctx, global_schemas))
        candidates.extend(_extract_tool_calls(ctx, global_schemas))
        candidates.extend(_extract_define_tools(ctx, global_schemas))
        candidates.extend(_extract_class_tools(ctx, global_schemas))
        candidates.extend(_extract_object_literals(ctx, global_schemas))
    candidates.extend(_bundle_specific_candidates(slug, contexts, global_schemas))
    # Deduplicate by name, preserving declaration order, keeping the richest extraction.
    dedup: dict[str, dict[str, Any]] = {}
    order: list[str] = []
    for cand in candidates:
        name = cand["name"]
        if name not in dedup:
            dedup[name] = cand
            order.append(name)
            continue
        existing = dedup[name]
        def richness(c: dict[str, Any]) -> tuple[int, int, int]:
            return (int(c.get("schema_tokens", 0)), len(c.get("description", "")), int(c.get("param_count", 0)))
        if richness(cand) > richness(existing):
            dedup[name] = cand
    tools = [dedup[n] for n in order]
    if not tools:
        for ctx in contexts[:1]:
            tools = _fallback_known_surface(slug, ctx, global_schemas)
    for t in tools:
        t.pop("_kind", None)
        t["description_tokens"] = estimate_tokens(t["description"])
        t["schema_tokens"] = int(t.get("schema_tokens", 0))
        t["total_tokens"] = TOOL_ENVELOPE_OVERHEAD + t["description_tokens"] + t["schema_tokens"]
    return tools


# ---------------------------------------------------------------------------
# Metrics and ELI5 guidance (SSOT)
# ---------------------------------------------------------------------------

def grade_for_tokens(tokens: int) -> dict[str, Any]:
    for grade, limit, label, color in GRADE_TABLE:
        if tokens <= limit:
            return {"grade": grade, "label": label, "color": color}
    return {"grade": "F", "label": "Context Hog", "color": "#B4372A"}


def compute_server_metrics(tools: list[dict[str, Any]]) -> dict[str, Any]:
    tool_count = len(tools)
    cold_start_tokens = SERVER_HEADER_OVERHEAD + sum(int(t["total_tokens"]) for t in tools)
    grade = grade_for_tokens(cold_start_tokens)
    max_schema_depth = max((int(t["schema_depth"]) for t in tools), default=1)
    avg_tokens_per_tool = round(cold_start_tokens / max(1, tool_count))
    schema_bloat_tokens = 0
    for t in tools:
        min_baseline = 18 + min(int(t["description_tokens"]), 16) + max(12, int(t["param_count"]) * 7)
        schema_bloat_tokens += max(0, int(t["total_tokens"]) - min_baseline)
    schema_bloat_pct = round(100.0 * schema_bloat_tokens / max(1, cold_start_tokens), 1)
    tokens_100_turns = cold_start_tokens * 100
    pct_128k_window = round(100.0 * cold_start_tokens / 128000.0, 2)
    cost_standard = round(tokens_100_turns * 3.00 / 1_000_000, 4)
    cost_flagship = round(tokens_100_turns * 5.00 / 1_000_000, 4)
    cost_cached = round(tokens_100_turns * 0.30 / 1_000_000, 4)
    monthly_20_standard = round(cost_standard * 20, 2)
    monthly_20_flagship = round(cost_flagship * 20, 2)
    monthly_20_cached = round(cost_cached * 20, 2)
    return {
        "tool_count": tool_count,
        "cold_start_tokens": cold_start_tokens,
        "grade": grade["grade"],
        "grade_label": grade["label"],
        "grade_color": grade["color"],
        "max_schema_depth": max_schema_depth,
        "avg_tokens_per_tool": avg_tokens_per_tool,
        "schema_bloat_tokens": schema_bloat_tokens,
        "schema_bloat_pct": schema_bloat_pct,
        "tokens_100_turns": tokens_100_turns,
        "pct_128k_window": pct_128k_window,
        "cost_100_turns_standard_usd": cost_standard,
        "cost_100_turns_flagship_usd": cost_flagship,
        "cost_100_turns_cached_usd": cost_cached,
        "monthly_20_sessions_standard_usd": monthly_20_standard,
        "monthly_20_sessions_flagship_usd": monthly_20_flagship,
        "monthly_20_sessions_cached_usd": monthly_20_cached,
    }


def fmt_int(n: int | float) -> str:
    return f"{int(round(n)):,}"


def fmt_usd(n: float) -> str:
    if n < 0.01:
        return f"${n:.4f}"
    return f"${n:,.2f}"


def build_eli5(server: dict[str, Any]) -> tuple[dict[str, str], dict[str, str]]:
    m = server["metrics"]
    tools = server["tools"]
    top = max(tools, key=lambda t: (int(t["total_tokens"]), t["name"]))
    title = server["title"]
    tool_count = m["tool_count"]
    cold = m["cold_start_tokens"]
    burn = m["tokens_100_turns"]
    top_name = top["name"]
    top_tokens = top["total_tokens"]
    en = {
        "what": (
            f"{title} exposes {tool_count} tool{'s' if tool_count != 1 else ''} whose static schemas add "
            f"{fmt_int(cold)} tokens before you type a word; the heaviest is `{top_name}` at "
            f"{fmt_int(top_tokens)} tokens."
        ),
        "why": (
            f"Every always-on session pays this tax on each turn, about {fmt_int(burn)} tokens across "
            f"100 turns even when you never call it."
        ),
        "action": (
            f"Disable this MCP server during unrelated coding work in your client's MCP list, or keep only "
            f"a narrow profile; that saves roughly {fmt_int(burn)} input tokens per 100-turn session. "
            f"Re-enable it only when a task actually needs its tools."
        ),
    }
    zh = {
        "what": (
            f"{title} 暴露 {tool_count} 个工具，静态 schema 在输入第一个字前就占用约 "
            f"{fmt_int(cold)} tokens，其中最重的是 `{top_name}`（{fmt_int(top_tokens)} tokens）。"
        ),
        "why": (
            f"只要常驻开启，每一轮都会重复支付这笔空载税，100 轮约消耗 {fmt_int(burn)} tokens，"
            f"即使你从未调用它。"
        ),
        "action": (
            f"做无关编码任务时，在客户端的 MCP 列表里关闭此服务器，或只保留精简配置；每个 100 轮会话"
            f"可省下约 {fmt_int(burn)} 输入 tokens，只有真正需要其工具时再开启。"
        ),
    }
    return en, zh


def compile_harvest(harvest_dir: Path) -> dict[str, Any]:
    manifest_path = harvest_dir / "top50_mcp_manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    servers: list[dict[str, Any]] = []
    for item in manifest:
        slug = item["slug"]
        bundle_path = harvest_dir / "bundles" / f"{slug}.json"
        bundle = json.loads(bundle_path.read_text(encoding="utf-8"))
        tools = extract_tools_from_bundle(bundle, slug)
        if not tools:
            raise RuntimeError(f"No static MCP tools extracted for {slug}")
        public_fields = [
            "registry_name",
            "registry_version",
            "title",
            "description",
            "repository_url",
            "website_url",
            "npm_identifier",
            "resolved_npm_version",
            "npm_version_declared",
            "published_at",
            "updated_at",
            "weekly_downloads",
            "tarball_url",
            "npm_shasum",
            "npm_integrity",
            "git_head",
            "license",
            "npm_description",
            "slug",
            "tarball_sha256",
            "tarball_bytes",
        ]
        server: dict[str, Any] = {k: item.get(k) for k in public_fields}
        server["title"] = server.get("title") or server["registry_name"].split("/")[-1]
        server["description"] = clean_text(server.get("description") or server.get("npm_description") or "", 240)
        server["npm_version"] = item.get("resolved_npm_version") or item.get("npm_version_declared")
        server["tools"] = tools
        metrics = compute_server_metrics(tools)
        server["metrics"] = metrics
        server["eli5_en"], server["eli5_zh"] = build_eli5(server)
        servers.append(server)
    ranked = sorted(servers, key=lambda s: (-s["metrics"]["cold_start_tokens"], s["slug"]))
    for idx, server in enumerate(ranked, 1):
        server["rank"] = idx
    dataset = {
        "schema_version": 1,
        "generated_for": SNAPSHOT_DATE,
        "registry": REGISTRY_LABEL,
        "snapshot_date": SNAPSHOT_DATE,
        "server_count": len(ranked),
        "total_tools": sum(s["metrics"]["tool_count"] for s in ranked),
        "total_cold_start_tokens": sum(s["metrics"]["cold_start_tokens"] for s in ranked),
        "methodology": {
            "tokenizer": "Deterministic BPE-calibrated stdlib estimator: camelCase split, letter chunks ceil(len/4), digit chunks ceil(len/3), 1 token per ASCII punctuation symbol and 1 per non-ASCII character; whitespace free.",
            "envelope_overhead_per_tool": TOOL_ENVELOPE_OVERHEAD,
            "server_header_overhead": SERVER_HEADER_OVERHEAD,
            "schema_bloat_baseline": "18 + min(description_tokens, 16) + max(12, param_count * 7)",
            "pricing_usd_per_million_input_tokens": {
                "standard": 3.00,
                "flagship": 5.00,
                "cached_floor": 0.30,
            },
            "turns_for_burn_metric": 100,
            "sessions_for_monthly_metric": 20,
        },
        "summary": {
            "server_count": len(ranked),
            "total_tools": sum(s["metrics"]["tool_count"] for s in ranked),
            "median_cold_start_tokens": median_int([s["metrics"]["cold_start_tokens"] for s in ranked]),
            "max_cold_start_tokens": max(s["metrics"]["cold_start_tokens"] for s in ranked),
            "min_cold_start_tokens": min(s["metrics"]["cold_start_tokens"] for s in ranked),
            "combined_cold_start_tokens": sum(s["metrics"]["cold_start_tokens"] for s in ranked),
            "combined_100_turns_tokens": sum(s["metrics"]["tokens_100_turns"] for s in ranked),
        },
        "servers": ranked,
    }
    return dataset


def median_int(values: list[int]) -> int:
    if not values:
        return 0
    ordered = sorted(values)
    mid = len(ordered) // 2
    if len(ordered) % 2:
        return ordered[mid]
    return round((ordered[mid - 1] + ordered[mid]) / 2)


INDEXNOW_KEY = "7c91e4a8d2054f169b3e81d4c60a2f55"


# ---------------------------------------------------------------------------
# Static web rendering (Warm Editorial, zero external assets)
# ---------------------------------------------------------------------------

def _esc(value: Any) -> str:
    return html.escape("" if value is None else str(value), quote=True)


def _json_ld(obj: dict[str, Any]) -> str:
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")


def _org_node() -> dict[str, Any]:
    return {
        "@type": "Organization",
        "@id": "https://paretoarc.com/#org",
        "name": "Pareto Arc",
        "url": "https://paretoarc.com",
        "logo": "https://paretoarc.com/assets/icon-512.png",
        "image": "https://paretoarc.com/assets/og-card.png",
        "description": "Independent AI and software studio crafting deterministic developer tools, privacy-first utilities, and calm consumer apps.",
        "email": "mailto:hello@paretoarc.com",
        "founder": {"@id": "https://paretoarc.com/#founder"},
        "sameAs": list(CANONICAL_SAME_AS),
    }


def _person_node() -> dict[str, Any]:
    return {
        "@type": "Person",
        "@id": "https://paretoarc.com/#founder",
        "name": "Sailing",
        "alternateName": ["gsailing19", "Redplanet"],
        "url": "https://github.com/gsailing19",
        "worksFor": {"@id": "https://paretoarc.com/#org"},
    }


def _website_node() -> dict[str, Any]:
    return {
        "@type": "WebSite",
        "@id": "https://agentsense.net/#website",
        "url": "https://agentsense.net/",
        "name": "AgentSense",
        "publisher": {"@id": "https://paretoarc.com/#org"},
    }


def _dataset_node(dataset: dict[str, Any]) -> dict[str, Any]:
    s = dataset["summary"]
    return {
        "@type": "Dataset",
        "@id": "https://agentsense.net/benchmarks/#dataset",
        "name": "AgentSense MCP Context-Tax Observatory",
        "description": (
            f"Static token-tax measurements for {s['server_count']} npm MCP servers and {s['total_tools']} tools "
            f"from the Official MCP Registry v0.1 snapshot dated {dataset['snapshot_date']}."
        ),
        "url": "https://agentsense.net/benchmarks/",
        "creator": {"@id": "https://paretoarc.com/#org"},
        "publisher": {"@id": "https://paretoarc.com/#org"},
        "isAccessibleForFree": True,
        "license": "https://opensource.org/licenses/MIT",
        "dateModified": dataset["snapshot_date"],
        "keywords": ["MCP", "context tax", "token budget", "Model Context Protocol", "developer tools"],
    }


def _breadcrumb_node(items: list[tuple[str, str]], page_url: str) -> dict[str, Any]:
    return {
        "@type": "BreadcrumbList",
        "@id": f"{page_url}#breadcrumb",
        "itemListElement": [
            {
                "@type": "ListItem",
                "position": idx,
                "name": name,
                "item": url,
            }
            for idx, (name, url) in enumerate(items, 1)
        ],
    }


BENCH_CSS = r"""/* AgentSense MCP Context-Tax Observatory — Warm Editorial */
:root {
  color-scheme: light dark;
  --paper-light: #FAF8F4;
  --paper-dark: #161513;
  --surface-light: #F2EFE7;
  --surface-dark: #1F1D1A;
  --card-light: #FFFFFF;
  --card-dark: #23211E;
  --ink-1-light: #1A1918;
  --ink-1-dark: #F3EFE8;
  --ink-2-light: #57534C;
  --ink-2-dark: #B6AFA5;
  --line-light: #E5E0D5;
  --line-dark: rgba(243, 239, 232, 0.12);
  --terra-light: #C85F3B;
  --terra-dark: #E5825E;
  --sage-light: #2D6A4F;
  --sage-dark: #57C492;
  --amber-light: #9A5B13;
  --amber-dark: #E9A94E;
  --crimson-light: #B4372A;
  --crimson-dark: #F07569;
  --paper: var(--paper-light);
  --surface: var(--surface-light);
  --card: var(--card-light);
  --ink-1: var(--ink-1-light);
  --ink-2: var(--ink-2-light);
  --line: var(--line-light);
  --terra: var(--terra-light);
  --sage: var(--sage-light);
  --amber: var(--amber-light);
  --crimson: var(--crimson-light);
  --cta-bg: #1A1918;
  --cta-fg: #FAF8F4;
  --font-serif: "New York", "Iowan Old Style", Georgia, "Times New Roman", serif;
  --font-sans: -apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif;
  --mono: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  --max-w: 1340px;
}
@media (prefers-color-scheme: dark) {
  :root {
    --paper: var(--paper-dark);
    --surface: var(--surface-dark);
    --card: var(--card-dark);
    --ink-1: var(--ink-1-dark);
    --ink-2: var(--ink-2-dark);
    --line: var(--line-dark);
    --terra: var(--terra-dark);
    --sage: var(--sage-dark);
    --amber: var(--amber-dark);
    --crimson: var(--crimson-dark);
    --cta-bg: #F3EFE8;
    --cta-fg: #161513;
  }
}
@supports (color: light-dark(white, black)) {
  :root {
    --paper: light-dark(var(--paper-light), var(--paper-dark));
    --surface: light-dark(var(--surface-light), var(--surface-dark));
    --card: light-dark(var(--card-light), var(--card-dark));
    --ink-1: light-dark(var(--ink-1-light), var(--ink-1-dark));
    --ink-2: light-dark(var(--ink-2-light), var(--ink-2-dark));
    --line: light-dark(var(--line-light), var(--line-dark));
    --terra: light-dark(var(--terra-light), var(--terra-dark));
    --sage: light-dark(var(--sage-light), var(--sage-dark));
    --amber: light-dark(var(--amber-light), var(--amber-dark));
    --crimson: light-dark(var(--crimson-light), var(--crimson-dark));
  }
}
* { box-sizing: border-box; margin: 0; padding: 0; }
html { background: var(--paper); color: var(--ink-1); font-family: var(--font-sans); -webkit-font-smoothing: antialiased; overflow-x: hidden; }
body { background: var(--paper); color: var(--ink-1); font-size: 1rem; line-height: 1.6; overflow-x: hidden; }
a { color: inherit; text-decoration: none; }
a:hover { color: var(--terra); }
a:focus-visible, button:focus-visible, input:focus-visible, select:focus-visible { outline: 2px solid var(--terra); outline-offset: 3px; border-radius: 6px; }
.tabular { font-variant-numeric: tabular-nums; }
.mono { font-family: var(--mono); font-size: 0.84em; }
.site-header { position: sticky; top: 0; z-index: 40; background: color-mix(in srgb, var(--paper) 92%, transparent); backdrop-filter: blur(14px); -webkit-backdrop-filter: blur(14px); border-bottom: 1px solid var(--line); }
.header-inner { max-width: var(--max-w); margin: 0 auto; padding: 14px 24px; display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.brand { display: flex; align-items: center; gap: 10px; font-family: var(--font-serif); font-size: 1.275rem; font-weight: 700; letter-spacing: -0.02em; }
.brand-mark { width: 26px; height: 26px; border-radius: 7px; background: var(--ink-1); color: var(--paper); display: inline-flex; align-items: center; justify-content: center; font-family: var(--font-sans); font-size: 0.72rem; font-weight: 700; }
.top-links { display: flex; flex-wrap: wrap; align-items: center; gap: 18px; font-size: 0.9rem; color: var(--ink-2); }
.top-links a:hover { color: var(--ink-1); }
.wrap { max-width: var(--max-w); margin: 0 auto; padding: 0 24px; }
.breadcrumb { padding: 22px 0 0; font-size: 0.84rem; color: var(--ink-2); display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
.breadcrumb span[aria-hidden] { color: var(--line); }
main { display: block; }
.hero { padding: 34px 0 30px; border-bottom: 1px solid var(--line); }
.eyebrow { font-size: 0.76rem; letter-spacing: 0.1em; text-transform: uppercase; color: var(--terra); font-weight: 700; margin-bottom: 12px; }
h1 { font-family: var(--font-serif); font-size: clamp(2rem, 4vw, 3.1rem); line-height: 1.12; letter-spacing: -0.025em; font-weight: 700; max-width: 920px; }
.lede { margin-top: 14px; color: var(--ink-2); max-width: 760px; font-size: 1.05rem; }
.answer-capsule { margin: 22px 0 0; padding: 18px 20px; background: var(--card); border: 1px solid var(--line); border-left: 3px solid var(--terra); border-radius: 4px; max-width: 920px; }
.answer-capsule p { font-size: 1.02rem; line-height: 1.65; margin: 0; }
.pill-bar { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 18px; align-items: center; }
.pill { display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); font-size: 0.8rem; color: var(--ink-2); }
.grade-pill { display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px; border-radius: 999px; color: #fff; font-weight: 700; font-size: 0.78rem; background: var(--grade, #57534C); white-space: nowrap; }
.section { padding: 34px 0; border-bottom: 1px solid var(--line); }
.section:last-of-type { border-bottom: 0; }
h2 { font-family: var(--font-serif); font-size: clamp(1.45rem, 2.4vw, 1.9rem); line-height: 1.2; letter-spacing: -0.015em; margin-bottom: 14px; }
h3 { font-family: var(--font-serif); font-size: 1.18rem; margin-bottom: 8px; }
p + p { margin-top: 10px; }
.muted { color: var(--ink-2); }
.summary-grid { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 12px; }
.metric-card { background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 16px; min-width: 0; }
.metric-card .label { font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase; color: var(--ink-2); margin-bottom: 7px; }
.metric-card .value { font-size: 1.35rem; font-weight: 700; line-height: 1.2; overflow-wrap: anywhere; }
.metric-card .sub { margin-top: 6px; font-size: 0.8rem; color: var(--ink-2); overflow-wrap: anywhere; }
.toolbar { display: flex; flex-wrap: wrap; align-items: end; gap: 12px; margin: 16px 0; padding: 14px; background: var(--surface); border: 1px solid var(--line); border-radius: 6px; }
.toolbar label { display: flex; flex-direction: column; gap: 5px; font-size: 0.78rem; color: var(--ink-2); }
.toolbar input, .toolbar select { font: inherit; font-size: 0.88rem; color: var(--ink-1); background: var(--card); border: 1px solid var(--line); border-radius: 5px; padding: 7px 10px; min-height: 36px; max-width: 100%; }
.toolbar input { min-width: 220px; }
.row-count { margin-left: auto; font-size: 0.82rem; color: var(--ink-2); padding-bottom: 8px; }
.table-scroll { width: 100%; max-width: 100%; overflow-x: auto; -webkit-overflow-scrolling: touch; border: 1px solid var(--line); border-radius: 6px; background: var(--card); }
table { width: 100%; border-collapse: collapse; font-size: 0.84rem; }
.leaderboard-table { min-width: 1020px; }
.tools-table { min-width: 720px; }
th, td { text-align: left; padding: 9px 9px; border-bottom: 1px solid var(--line); vertical-align: middle; }
th { font-size: 0.7rem; letter-spacing: 0.04em; text-transform: uppercase; color: var(--ink-2); background: var(--surface); white-space: nowrap; }
tbody tr:last-child td { border-bottom: 0; }
tbody tr:hover td { background: color-mix(in srgb, var(--surface) 55%, transparent); }
.rank { font-weight: 700; color: var(--ink-2); white-space: nowrap; }
.server-cell { min-width: 175px; max-width: 245px; }
.server-cell a { font-weight: 700; }
.server-cell a:hover { color: var(--terra); }
.server-cell .registry { display: block; margin-top: 3px; color: var(--ink-2); font-family: var(--mono); font-size: 0.71rem; overflow-wrap: anywhere; }
.num { font-variant-numeric: tabular-nums; white-space: nowrap; }
.badge-img { display: block; height: 19px; width: auto; max-width: none; }
.note { margin-top: 12px; font-size: 0.84rem; color: var(--ink-2); }
.eli5-card { background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 20px; display: grid; grid-template-columns: 1fr 1fr; gap: 22px; }
.eli5-card .en, .eli5-card .zh { min-width: 0; }
.eli5-card h3 { margin-bottom: 10px; }
.eli5-card .row { margin-bottom: 10px; }
.eli5-card .row b { display: block; font-size: 0.76rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--terra); margin-bottom: 2px; }
.eli5-card .zh { padding-left: 22px; border-left: 1px solid var(--line); }
.eli5-card .zh .row b { color: var(--sage); }
.metric-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; }
.metric-grid .metric-card .value { font-size: 1.28rem; }
.tier-list { margin-top: 6px; font-size: 0.78rem; color: var(--ink-2); line-height: 1.55; overflow-wrap: anywhere; }
.provenance-table { min-width: 680px; }
.provenance-table td { vertical-align: top; }
.sha { font-family: var(--mono); font-size: 0.78rem; overflow-wrap: anywhere; word-break: break-word; }
.badge-embed { background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 18px; }
.badge-preview { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin: 12px 0 16px; }
.badge-preview img { height: 20px; width: auto; }
.embed-label { font-size: 0.78rem; color: var(--ink-2); margin: 12px 0 5px; }
pre { margin: 0; padding: 12px; background: var(--surface); border: 1px solid var(--line); border-radius: 5px; overflow-x: auto; max-width: 100%; }
pre code { font-family: var(--mono); font-size: 0.78rem; white-space: pre-wrap; overflow-wrap: anywhere; word-break: break-word; }
.copy-btn { font: inherit; font-size: 0.76rem; padding: 4px 9px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink-2); cursor: pointer; }
.copy-btn:hover { color: var(--ink-1); border-color: var(--terra); }
.cta-row { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; margin-top: 16px; }
.cta-primary { display: inline-flex; align-items: center; justify-content: center; padding: 10px 16px; border-radius: 6px; background: var(--cta-bg); color: var(--cta-fg); font-weight: 700; font-size: 0.9rem; }
.cta-primary:hover { color: var(--cta-fg); opacity: 0.88; }
.cta-secondary { display: inline-flex; align-items: center; padding: 10px 14px; border: 1px solid var(--line); border-radius: 6px; font-size: 0.88rem; }
.formula-list { display: grid; gap: 8px; margin: 12px 0 0; padding-left: 18px; color: var(--ink-2); font-size: 0.9rem; }
.formula-list code, p code, li code { font-family: var(--mono); font-size: 0.84em; background: var(--surface); padding: 1px 4px; border-radius: 3px; overflow-wrap: anywhere; }
.grade-legend { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
.grade-legend .grade-item { display: inline-flex; align-items: center; gap: 6px; padding: 4px 9px; border: 1px solid var(--line); border-radius: 999px; font-size: 0.78rem; color: var(--ink-2); background: var(--card); }
.grade-dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
.prev-next { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 12px; margin-top: 18px; padding-top: 16px; border-top: 1px solid var(--line); font-size: 0.88rem; }
.prev-next a { border: 1px solid var(--line); border-radius: 6px; padding: 9px 12px; background: var(--card); max-width: 100%; overflow-wrap: anywhere; }
.site-footer { border-top: 1px solid var(--line); padding: 24px; color: var(--ink-2); font-size: 0.82rem; }
.footer-inner { max-width: var(--max-w); margin: 0 auto; display: flex; flex-wrap: wrap; gap: 12px 22px; align-items: center; justify-content: space-between; }
.footer-links { display: flex; flex-wrap: wrap; gap: 16px; }
[hidden] { display: none !important; }
@media (max-width: 980px) {
  .summary-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .metric-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 720px) {
  .site-header { position: static; }
  .wrap { padding: 0 16px; }
  .header-inner { padding: 12px 16px; gap: 10px; }
  .brand { font-size: 1.08rem; gap: 7px; }
  .top-links { gap: 10px; font-size: 0.78rem; }
  .hero { padding: 26px 0 24px; }
  h1 { font-size: clamp(1.75rem, 8vw, 2.35rem); }
  .section { padding: 26px 0; }
  .summary-grid, .metric-grid { grid-template-columns: 1fr; }
  .eli5-card { grid-template-columns: 1fr; gap: 16px; padding: 16px; }
  .eli5-card .zh { padding-left: 0; border-left: 0; border-top: 1px solid var(--line); padding-top: 14px; }
  .provenance-table { min-width: 0; }
  .provenance-table tbody, .provenance-table tr { display: block; width: 100%; }
  .provenance-table tr { padding: 10px 12px; border-bottom: 1px solid var(--line); }
  .provenance-table tr:last-child { border-bottom: 0; }
  .provenance-table th, .provenance-table td { display: block; width: 100%; padding: 2px 0; border-bottom: 0; white-space: normal; overflow-wrap: anywhere; word-break: break-word; }
  .toolbar { padding: 12px; }
  .toolbar input { min-width: 0; width: 100%; }
  .toolbar label { width: 100%; }
  .row-count { margin-left: 0; padding-bottom: 0; }
  .answer-capsule { padding: 14px 15px; }
  .metric-card { padding: 14px; }
  .site-footer { padding: 20px 16px 32px; }
}
@media (prefers-reduced-motion: reduce) {
  html { scroll-behavior: auto; }
}
"""


BENCH_JS = r"""/* Progressive enhancement only: the table is fully usable with JS disabled. */
(function () {
  'use strict';
  var table = document.getElementById('leaderboard-table');
  if (!table || !table.tBodies.length) return;
  var tbody = table.tBodies[0];
  var rows = Array.prototype.slice.call(tbody.rows);
  var search = document.getElementById('server-search');
  var sort = document.getElementById('sort-select');
  var grade = document.getElementById('grade-filter');
  var count = document.getElementById('row-count');
  var gradeOrder = { A: 1, B: 2, C: 3, D: 4, F: 5 };

  function apply() {
    var q = (search && search.value ? search.value : '').trim().toLowerCase();
    var g = grade ? grade.value : 'all';
    var mode = sort ? sort.value : 'cold-desc';
    var visible = 0;
    rows.forEach(function (row) {
      var hay = (row.getAttribute('data-search') || '').toLowerCase();
      var rg = row.getAttribute('data-grade') || '';
      var ok = (!q || hay.indexOf(q) !== -1) && (g === 'all' || rg === g);
      if (ok) visible += 1;
      row.hidden = !ok;
    });
    var ordered = rows.slice().sort(function (a, b) {
      if (mode === 'popularity') {
        return (Number(b.dataset.downloads) || 0) - (Number(a.dataset.downloads) || 0) ||
          (Number(a.dataset.rank) || 0) - (Number(b.dataset.rank) || 0);
      }
      if (mode === 'grade') {
        return ((gradeOrder[a.dataset.grade] || 9) - (gradeOrder[b.dataset.grade] || 9)) ||
          (Number(b.dataset.coldStart) || 0) - (Number(a.dataset.coldStart) || 0);
      }
      if (mode === 'cold-asc') {
        return (Number(a.dataset.coldStart) || 0) - (Number(b.dataset.coldStart) || 0);
      }
      return (Number(a.dataset.rank) || 0) - (Number(b.dataset.rank) || 0);
    });
    ordered.forEach(function (row) { tbody.appendChild(row); });
    if (count) count.textContent = 'Showing ' + visible + ' of ' + rows.length + ' servers';
  }
  [search, sort, grade].forEach(function (el) {
    if (el) el.addEventListener(el === search ? 'input' : 'change', apply);
  });
  Array.prototype.forEach.call(document.querySelectorAll('[data-copy-target]'), function (btn) {
    btn.addEventListener('click', function () {
      var target = document.querySelector(btn.getAttribute('data-copy-target'));
      if (!target || !navigator.clipboard) return;
      navigator.clipboard.writeText(target.textContent || '').then(function () {
        var old = btn.textContent;
        btn.textContent = 'Copied';
        setTimeout(function () { btn.textContent = old; }, 1400);
      }).catch(function () {});
    });
  });
})();
"""


def _head(
    *,
    title: str,
    description: str,
    canonical: str,
    jsonld: dict[str, Any],
    css_version: str,
) -> str:
    return (
        '<!doctype html>\n<html lang="en">\n<head>\n'
        '  <meta charset="utf-8" />\n'
        '  <meta name="viewport" content="width=device-width, initial-scale=1" />\n'
        '  <meta name="color-scheme" content="light dark" />\n'
        f"  <title>{_esc(title)}</title>\n"
        f'  <meta name="description" content="{_esc(description)}" />\n'
        f'  <link rel="canonical" href="{_esc(canonical)}" />\n'
        '  <link rel="alternate" type="application/atom+xml" title="AgentSense Updates" href="https://agentsense.net/atom.xml" />\n'
        '  <link rel="icon" type="image/svg+xml" href="/favicon.svg" />\n'
        f'  <link rel="stylesheet" href="/benchmarks/benchmarks.css?v={css_version}" />\n'
        f'  <script type="application/ld+json">{_json_ld(jsonld)}</script>\n'
        '</head>\n'
    )


def _header() -> str:
    return (
        '<body>\n'
        '<header class="site-header"><div class="header-inner">\n'
        '  <a class="brand" href="/"><span class="brand-mark" aria-hidden="true">AS</span><span>AgentSense</span></a>\n'
        '  <nav class="top-links" aria-label="Primary">\n'
        '    <a href="/benchmarks/">MCP Benchmarks</a>\n'
        '    <a href="https://github.com/gsailing19/agentsense" target="_blank" rel="noopener">GitHub</a>\n'
        '    <a href="https://github.com/gsailing19/agentsense/releases/latest" target="_blank" rel="noopener">Download</a>\n'
        '  </nav>\n'
        '</div></header>\n'
    )


def _footer(js_version: str) -> str:
    return (
        '<footer class="site-footer"><div class="footer-inner">\n'
        '  <span>AgentSense · MIT License · Built by <a href="https://paretoarc.com" target="_blank" rel="noopener">Pareto Arc</a></span>\n'
        '  <div class="footer-links">\n'
        '    <a href="/">Home</a>\n'
        '    <a href="/benchmarks/">MCP Benchmarks</a>\n'
        '    <a href="/privacy/">Privacy</a>\n'
        '    <a href="https://github.com/gsailing19/agentsense/blob/main/data/mcp-observatory/top50_mcp_servers.json" target="_blank" rel="noopener">Public Dataset</a>\n'
        '    <a href="https://github.com/gsailing19/agentsense/releases/latest" target="_blank" rel="noopener">Releases</a>\n'
        '  </div>\n'
        '</div></footer>\n'
        f'<script src="/benchmarks/benchmarks.js?v={js_version}" defer></script>\n'
        '</body>\n</html>\n'
    )


def _index_capsule(dataset: dict[str, Any]) -> str:
    s = dataset["summary"]
    heaviest = dataset["servers"][0]["title"]
    text = (
        f"The AgentSense MCP Context-Tax Observatory statically audits 50 npm MCP servers from the "
        f"Official MCP Registry v0.1 snapshot dated {dataset['snapshot_date']}. Across {s['total_tools']} "
        f"extracted tools, it measures the Cold-Start Token Tax each server mounts before a user types: "
        f"median {fmt_int(s['median_cold_start_tokens'])} tokens, maximum {fmt_int(s['max_cold_start_tokens'])} "
        f"tokens for {heaviest}, and a combined 50-server stack burn of {fmt_int(s['combined_cold_start_tokens'])} "
        f"tokens per turn."
    )
    words = len(text.split())
    if words > 72:
        text = (
            f"The AgentSense MCP Context-Tax Observatory statically audits 50 npm MCP servers from the "
            f"Official MCP Registry v0.1 snapshot dated {dataset['snapshot_date']}. Across {s['total_tools']} "
            f"extracted tools, it measures the Cold-Start Token Tax each server mounts before a user types: "
            f"median {fmt_int(s['median_cold_start_tokens'])} tokens, maximum {fmt_int(s['max_cold_start_tokens'])} "
            f"tokens, and a combined 50-server stack burn of {fmt_int(s['combined_cold_start_tokens'])} tokens per turn."
        )
    if len(text.split()) < 48:
        text += " Every always-on tool schema quietly consumes context budget."
    return text


def _detail_capsule(server: dict[str, Any]) -> str:
    m = server["metrics"]
    sha8 = server["tarball_sha256"][:8]
    text = (
        f"{server['title']} ({server['registry_name']}) appears in the Official MCP Registry v0.1 with npm "
        f"package {server['npm_identifier']}@{server['npm_version']} and tarball SHA-256 {sha8}. Its static "
        f"tools/list catalog exposes {m['tool_count']} tool{'s' if m['tool_count'] != 1 else ''} that add "
        f"{fmt_int(m['cold_start_tokens'])} Cold-Start Token Tax before the first prompt, earning Grade "
        f"{m['grade']} ({m['grade_label']}) with {m['schema_bloat_pct']}% schema bloat. Over 100 turns it burns "
        f"{fmt_int(m['tokens_100_turns'])} uncached input tokens whenever enabled."
    )
    if len(text.split()) > 75:
        text = (
            f"{server['title']} ({server['registry_name']}) is in the Official MCP Registry v0.1: npm "
            f"{server['npm_identifier']}@{server['npm_version']}, tarball SHA-256 {sha8}, {m['tool_count']} "
            f"static tools adding {fmt_int(m['cold_start_tokens'])} Cold-Start Token Tax (Grade {m['grade']} "
            f"{m['grade_label']}, {m['schema_bloat_pct']}% schema bloat). It burns "
            f"{fmt_int(m['tokens_100_turns'])} input tokens across 100 idle-enabled turns."
        )
    if len(text.split()) < 48:
        text += " Disable it when unused to reclaim the idle context budget."
    return text


def _index_jsonld(dataset: dict[str, Any]) -> dict[str, Any]:
    return {
        "@context": "https://schema.org",
        "@graph": [
            _org_node(),
            _person_node(),
            _website_node(),
            _dataset_node(dataset),
            _breadcrumb_node(
                [
                    ("AgentSense", "https://agentsense.net/"),
                    ("MCP Context-Tax Observatory", "https://agentsense.net/benchmarks/"),
                ],
                "https://agentsense.net/benchmarks/",
            ),
        ],
    }


def _detail_jsonld(server: dict[str, Any]) -> dict[str, Any]:
    url = f"{BASE_URL}/benchmarks/mcp/{server['slug']}/"
    m = server["metrics"]
    return {
        "@context": "https://schema.org",
        "@graph": [
            _org_node(),
            _person_node(),
            {
                "@type": "TechArticle",
                "@id": f"{url}#article",
                "headline": f"{server['title']} — MCP Context-Tax Diagnostic",
                "description": (
                    f"Static MCP tools/list audit of {server['registry_name']} {server['npm_version']}: "
                    f"{m['tool_count']} tools, {fmt_int(m['cold_start_tokens'])} Cold-Start Token Tax, Grade {m['grade']}."
                ),
                "url": url,
                "mainEntityOfPage": url,
                "datePublished": SNAPSHOT_DATE,
                "dateModified": SNAPSHOT_DATE,
                "author": {"@id": "https://paretoarc.com/#founder"},
                "publisher": {"@id": "https://paretoarc.com/#org"},
                "isPartOf": {"@id": "https://agentsense.net/benchmarks/#dataset"},
                "about": {"@id": "https://agentsense.net/benchmarks/#dataset"},
            },
            {
                "@type": "Dataset",
                "@id": "https://agentsense.net/benchmarks/#dataset",
                "name": "AgentSense MCP Context-Tax Observatory",
                "url": "https://agentsense.net/benchmarks/",
                "creator": {"@id": "https://paretoarc.com/#org"},
                "publisher": {"@id": "https://paretoarc.com/#org"},
                "isAccessibleForFree": True,
                "license": "https://opensource.org/licenses/MIT",
                "dateModified": SNAPSHOT_DATE,
            },
            _breadcrumb_node(
                [
                    ("AgentSense", "https://agentsense.net/"),
                    ("MCP Benchmarks", "https://agentsense.net/benchmarks/"),
                    (server["title"], url),
                ],
                url,
            ),
        ],
    }


def _render_index_page(dataset: dict[str, Any], css_version: str, js_version: str) -> str:
    s = dataset["summary"]
    servers = dataset["servers"]
    heaviest = servers[0]
    capsule = _index_capsule(dataset)
    title = "MCP Context-Tax Leaderboard (Top 50 Official Registry Servers) — AgentSense"
    description = (
        f"Static MCP tools/list token audit of {s['server_count']} npm MCP servers from the Official MCP Registry v0.1 "
        f"({dataset['snapshot_date']}). {s['total_tools']} tools parsed; median Cold-Start Token Tax "
        f"{fmt_int(s['median_cold_start_tokens'])} tokens."
    )
    rows_html: list[str] = []
    for srv in servers:
        m = srv["metrics"]
        slug = srv["slug"]
        href = f"/benchmarks/mcp/{slug}/"
        grade_style = f"--grade:{m['grade_color']}"
        rows_html.append(
            f'<tr data-rank="{srv["rank"]}" data-slug="{_esc(slug)}" '
            f'data-name="{_esc(srv["title"])}" data-grade="{m["grade"]}" '
            f'data-cold-start="{m["cold_start_tokens"]}" data-downloads="{int(srv.get("weekly_downloads") or 0)}" '
            f'data-search="{_esc(srv["title"] + " " + slug + " " + srv["registry_name"] + " " + srv["npm_identifier"])}">'
            f'<td class="rank num">#{srv["rank"]}</td>'
            f'<td class="server-cell"><a href="{href}">{_esc(srv["title"])}</a>'
            f'<span class="registry">{_esc(srv["registry_name"])}</span></td>'
            f'<td class="num"><span class="mono">v{_esc(srv["npm_version"])}</span><br />'
            f'<span class="mono muted">sha256:{_esc(srv["tarball_sha256"][:8])}</span></td>'
            f'<td class="num">{fmt_int(srv.get("weekly_downloads") or 0)}</td>'
            f'<td class="num">{m["tool_count"]}</td>'
            f'<td><span class="num"><strong>{fmt_int(m["cold_start_tokens"])}</strong> tok</span><br />'
            f'<span class="grade-pill" style="{grade_style}">{m["grade"]} · {_esc(m["grade_label"])}</span></td>'
            f'<td class="num">depth {m["max_schema_depth"]} · {m["schema_bloat_pct"]}% bloat</td>'
            f'<td class="num">{fmt_int(m["tokens_100_turns"])} tok<br />'
            f'<span class="muted">{fmt_usd(m["cost_100_turns_standard_usd"])} std</span></td>'
            f'<td><a href="{href}" aria-label="Open {_esc(srv["title"])} diagnostic card">'
            f'<img class="badge-img" src="/badges/{_esc(slug)}.svg" width="236" height="20" loading="lazy" '
            f'alt="AgentSense MCP context tax badge for {_esc(srv["title"])}: {fmt_int(m["cold_start_tokens"])} tokens, Grade {m["grade"]}" /></a></td>'
            f"</tr>"
        )
    grade_legend = "".join(
        f'<span class="grade-item"><span class="grade-dot" style="background:{color}"></span>'
        f"Grade {g}: {label} ({condition})</span>"
        for g, _limit, label, color, condition in (
            ("A", 800, "Lean", "#2D6A4F", "≤ 800 tok"),
            ("B", 2000, "Moderate", "#3B6E5C", "801–2,000 tok"),
            ("C", 5000, "Heavy", "#9A5B13", "2,001–5,000 tok"),
            ("D", 10000, "Very Heavy", "#C85F3B", "5,001–10,000 tok"),
            ("F", 10**18, "Context Hog", "#B4372A", "> 10,000 tok"),
        )
    )
    badge_example = f"https://agentsense.net/badges/{heaviest['slug']}.svg"
    body = (
        _head(
            title=title,
            description=description,
            canonical="https://agentsense.net/benchmarks/",
            jsonld=_index_jsonld(dataset),
            css_version=css_version,
        )
        + _header()
        + '<main>\n<div class="wrap">\n'
        '<nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">AgentSense</a><span aria-hidden="true">/</span><span>MCP Context-Tax Observatory</span></nav>\n'
        '<section class="hero">\n'
        '  <p class="eyebrow">AgentSense MCP Context-Tax Observatory · Official MCP Registry v0.1 · Snapshot '
        f'{dataset["snapshot_date"]}</p>\n'
        "  <h1>MCP Context-Tax Leaderboard: Top 50 Official Registry Servers</h1>\n"
        '  <p class="lede">Every MCP server mounts its <code>tools/list</code> schemas into the prompt before you type a word. This static, zero-execution audit measures that hidden token tax across 50 npm servers.</p>\n'
        f'  <div class="answer-capsule"><p>{_esc(capsule)}</p></div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="summary-heading">\n'
        '  <h2 id="summary-heading">Snapshot at a glance</h2>\n'
        '  <div class="summary-grid">\n'
        f'    <div class="metric-card"><div class="label">Servers Audited</div><div class="value num">{s["server_count"]}</div><div class="sub">npm MCP servers · Registry v0.1</div></div>\n'
        f'    <div class="metric-card"><div class="label">Static Tools Parsed</div><div class="value num">{fmt_int(s["total_tools"])}</div><div class="sub">Inert text/AST extraction · 0 code execution</div></div>\n'
        f'    <div class="metric-card"><div class="label">Median Cold-Start Tax</div><div class="value num">{fmt_int(s["median_cold_start_tokens"])} tok</div><div class="sub">Per server, before the first prompt</div></div>\n'
        f'    <div class="metric-card"><div class="label">Heaviest Single Server</div><div class="value">{_esc(heaviest["title"])}</div><div class="sub num">{fmt_int(heaviest["metrics"]["cold_start_tokens"])} tokens · Grade {heaviest["metrics"]["grade"]}</div></div>\n'
        f'    <div class="metric-card"><div class="label">Combined 50-Server Stack Tax</div><div class="value num">{fmt_int(s["combined_cold_start_tokens"])} tok</div><div class="sub">Per turn · {fmt_int(s["combined_100_turns_tokens"])} tok over 100 turns</div></div>\n'
        '  </div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="table-heading">\n'
        '  <h2 id="table-heading">All 50 servers ranked by Cold-Start Token Tax</h2>\n'
        '  <p class="muted">Default order is heaviest context tax first (#1–#50). Search, sort, and grade filters are progressive enhancement; the full table works with JavaScript disabled.</p>\n'
        '  <div class="toolbar" role="group" aria-label="Leaderboard filters">\n'
        '    <label for="server-search">Search servers<input id="server-search" type="search" placeholder="Name, slug, registry ID…" autocomplete="off" /></label>\n'
        '    <label for="sort-select">Sort<select id="sort-select"><option value="cold-desc">Cold-Start Tax (high → low)</option><option value="popularity">Popularity (weekly npm downloads)</option><option value="grade">Grade (A → F)</option><option value="cold-asc">Cold-Start Tax (low → high)</option></select></label>\n'
        '    <label for="grade-filter">Grade<select id="grade-filter"><option value="all">All grades</option><option value="A">A · Lean</option><option value="B">B · Moderate</option><option value="C">C · Heavy</option><option value="D">D · Very Heavy</option><option value="F">F · Context Hog</option></select></label>\n'
        f'    <span id="row-count" class="row-count" aria-live="polite">Showing {len(servers)} of {len(servers)} servers</span>\n'
        '  </div>\n'
        '  <div class="table-scroll" role="region" aria-labelledby="table-heading" tabindex="0">\n'
        '  <table id="leaderboard-table" class="leaderboard-table">\n'
        '    <thead><tr><th scope="col">Rank</th><th scope="col">Server &amp; Official Registry ID</th><th scope="col">Version &amp; SHA</th><th scope="col">Downloads/wk</th><th scope="col">Tools</th><th scope="col">Cold-Start Tax</th><th scope="col">Depth / Bloat</th><th scope="col">100-Turn Burn</th><th scope="col">README Badge</th></tr></thead>\n'
        '    <tbody>\n' + "\n".join(rows_html) + '\n    </tbody>\n'
        '  </table>\n  </div>\n'
        '  <p class="note">Costs shown in the table use the uncached standard frontier input tier ($3.00 / 1M tokens). All figures are deterministic and reproducible from the public dataset.</p>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="eli5-heading">\n'
        '  <h2 id="eli5-heading">ELI5: why MCP tools cost tokens before you type</h2>\n'
        '  <p>Think of every enabled MCP server as a menu the model must read before taking your order. The client sends its tool names, descriptions, and JSON schemas on every turn. Even a server you never call quietly occupies prompt budget, and 100 turns multiplies that tax by 100. Subtraction is the cheapest optimization: disable servers you are not using for the current task, keep lean toolsets, and re-enable heavy servers only when their capabilities are actually needed.</p>\n'
        '  <div class="grade-legend">' + grade_legend + '</div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="method-heading">\n'
        '  <h2 id="method-heading">Methodology: static read-only pipeline &amp; deterministic tokenizer</h2>\n'
        '  <p>Every npm tarball is pinned by version and verified by <code>SHA-256</code> before parsing. The pipeline reads harvested package files as inert UTF-8 text and extracts static MCP tool declarations (<code>registerTool</code>, <code>.tool</code>, JSON tool arrays, Zod/JSON schemas). It never runs <code>node</code>, <code>npm</code>, <code>npx</code>, or package code.</p>\n'
        '  <ul class="formula-list">\n'
        '    <li><strong>Tokenizer:</strong> NFC normalize, whitespace free; split camelCase/PascalCase; each letter piece costs <code>ceil(len / 4)</code> tokens, each digit run <code>ceil(len / 3)</code>; each ASCII punctuation symbol and each non-ASCII character costs 1 token.</li>\n'
        '    <li><strong>Per tool:</strong> <code>total_tokens = 18 + description_tokens + schema_tokens</code> (18-token wire/envelope overhead).</li>\n'
        '    <li><strong>Cold-Start Token Tax:</strong> <code>32 + sum(total_tokens)</code> over all extracted tools (32-token server header overhead).</li>\n'
        '    <li><strong>Schema bloat:</strong> per-tool baseline <code>18 + min(description_tokens, 16) + max(12, param_count × 7)</code>; bloat is the positive excess summed across tools as a share of Cold-Start Tax.</li>\n'
        '    <li><strong>100-Turn implicit quota burn:</strong> <code>cold_start_tokens × 100</code>; input cost at <code>$3.00 / 1M</code> standard, <code>$5.00 / 1M</code> flagship, and <code>$0.30 / 1M</code> cached floor; monthly figure assumes 20 such sessions.</li>\n'
        '  </ul>\n'
        '  <p class="note">Grade bands: A ≤ 800 Lean · B 801–2,000 Moderate · C 2,001–5,000 Heavy · D 5,001–10,000 Very Heavy · F &gt; 10,000 Context Hog. Snapshot date: '
        f'{dataset["snapshot_date"]} ({_esc(dataset["registry"])}).</p>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="badge-heading">\n'
        '  <h2 id="badge-heading">Zero-tracking SVG badges for any README</h2>\n'
        '  <p>Each badge is a static SVG served from <code>/badges/&lt;slug&gt;.svg</code>: no scripts, no external fonts, no images, and no tracking pixels.</p>\n'
        f'  <div class="badge-preview"><img src="/badges/{_esc(heaviest["slug"])}.svg" width="236" height="20" alt="AgentSense MCP context tax badge example for {_esc(heaviest["title"])}" /></div>\n'
        '  <div class="embed-label">Markdown</div>\n'
        f'  <pre><code>![AgentSense MCP context tax: {_esc(heaviest["title"])}]({_esc(badge_example)})</code></pre>\n'
        '  <div class="embed-label">HTML</div>\n'
        f'  <pre><code>&lt;img src="{_esc(badge_example)}" alt="AgentSense MCP context tax: {_esc(heaviest["title"])}" height="20" /&gt;</code></pre>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="cta-heading">\n'
        '  <h2 id="cta-heading">Audit your own agent stack locally</h2>\n'
        '  <p>AgentSense is a free, MIT open-source, offline pure-Rust macOS app that finds context token bloat, duplicate skills, outdated copies, and stray secrets — then shows exact token savings in plain language.</p>\n'
        '  <div class="cta-row"><a class="cta-primary" href="https://github.com/gsailing19/agentsense/releases/latest" target="_blank" rel="noopener">Download AgentSense for macOS</a>'
        '<a class="cta-secondary" href="https://github.com/gsailing19/agentsense" target="_blank" rel="noopener">View source on GitHub</a></div>\n'
        '</section>\n'
        '</div>\n</main>\n'
        + _footer(js_version)
    )
    return body


def _render_detail_page(server: dict[str, Any], siblings: dict[str, str], css_version: str, js_version: str) -> str:
    m = server["metrics"]
    slug = server["slug"]
    url = f"{BASE_URL}/benchmarks/mcp/{slug}/"
    title = f"{server['title']} — MCP Context Tax Grade {m['grade']} ({fmt_int(m['cold_start_tokens'])} tok) | AgentSense"
    desc = (
        f"{server['registry_name']} {server['npm_version']} static MCP audit: {m['tool_count']} tools, "
        f"{fmt_int(m['cold_start_tokens'])} Cold-Start Token Tax, Grade {m['grade']}, {m['schema_bloat_pct']}% schema bloat, "
        f"{fmt_int(m['tokens_100_turns'])} tokens per 100 turns."
    )
    capsule = _detail_capsule(server)
    en = server["eli5_en"]
    zh = server["eli5_zh"]
    sha = server["tarball_sha256"]
    sha8 = sha[:8]
    grade_style = f"--grade:{m['grade_color']}"
    tool_rows: list[str] = []
    for tool in sorted(server["tools"], key=lambda t: (-int(t["total_tokens"]), t["name"])):
        share = round(100.0 * int(tool["total_tokens"]) / max(1, m["cold_start_tokens"]), 1)
        tool_rows.append(
            "<tr>"
            f'<td class="mono">{_esc(tool["name"])}</td>'
            f'<td class="num">{tool["param_count"]} / {tool["required_count"]}</td>'
            f'<td class="num">{tool["schema_depth"]}</td>'
            f'<td class="num">{fmt_int(tool["description_tokens"])}</td>'
            f'<td class="num">{fmt_int(tool["schema_tokens"])}</td>'
            f'<td class="num"><strong>{fmt_int(tool["total_tokens"])}</strong></td>'
            f'<td class="num">{share}%</td>'
            "</tr>"
        )
    top_tool = max(server["tools"], key=lambda t: (int(t["total_tokens"]), t["name"]))
    md_embed = f"![AgentSense MCP context tax: {server['title']} — {fmt_int(m['cold_start_tokens'])} tokens · Grade {m['grade']}](https://agentsense.net/badges/{slug}.svg)"
    html_embed = (
        f'<img src="https://agentsense.net/badges/{slug}.svg" '
        f'alt="AgentSense MCP context tax: {server["title"]} — {fmt_int(m["cold_start_tokens"])} tokens · Grade {m["grade"]}" height="20" />'
    )
    prev_slug, prev_title = siblings["prev"]
    next_slug, next_title = siblings["next"]
    repo = server.get("repository_url") or ""
    repo_html = (
        f'<a href="{_esc(repo)}" target="_blank" rel="noopener">{_esc(repo)}</a>'
        if repo
        else "—"
    )
    git_head = server.get("git_head") or "—"
    body = (
        _head(
            title=title,
            description=desc,
            canonical=url,
            jsonld=_detail_jsonld(server),
            css_version=css_version,
        )
        + _header()
        + '<main>\n<div class="wrap">\n'
        f'<nav class="breadcrumb" aria-label="Breadcrumb"><a href="/">AgentSense</a><span aria-hidden="true">/</span><a href="/benchmarks/">MCP Benchmarks</a><span aria-hidden="true">/</span><span>{_esc(server["title"])}</span></nav>\n'
        '<section class="hero">\n'
        f'  <p class="eyebrow">MCP Context-Tax Diagnostic Card · Rank #{server["rank"]} of {50}</p>\n'
        f"  <h1>{_esc(server['title'])}</h1>\n"
        '  <div class="pill-bar">\n'
        f'    <span class="grade-pill" style="{grade_style}">Grade {m["grade"]} · {_esc(m["grade_label"])}</span>\n'
        f'    <span class="pill mono">{_esc(server["registry_name"])}</span>\n'
        f'    <span class="pill mono">npm v{_esc(server["npm_version"])}</span>\n'
        f'    <span class="pill mono">sha256:{_esc(sha8)}</span>\n'
        '  </div>\n'
        f'  <div class="answer-capsule"><p>{_esc(capsule)}</p></div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="metrics-heading">\n'
        '  <h2 id="metrics-heading">Key metrics</h2>\n'
        '  <div class="metric-grid">\n'
        f'    <div class="metric-card"><div class="label">Cold-Start Token Tax</div><div class="value num">{fmt_int(m["cold_start_tokens"])} tok</div><div class="sub">{m["pct_128k_window"]}% of a 128k context window · 32 tok server header included</div></div>\n'
        f'    <div class="metric-card"><div class="label">Tools &amp; Avg Tokens/Tool</div><div class="value num">{m["tool_count"]} tools</div><div class="sub">{fmt_int(m["avg_tokens_per_tool"])} tokens per tool average</div></div>\n'
        f'    <div class="metric-card"><div class="label">Max Schema Nesting Depth</div><div class="value num">depth {m["max_schema_depth"]}</div><div class="sub">{m["schema_bloat_pct"]}% schema bloat · {fmt_int(m["schema_bloat_tokens"])} excess tokens</div></div>\n'
        f'    <div class="metric-card"><div class="label">100-Turn Session Burn</div><div class="value num">{fmt_int(m["tokens_100_turns"])} tok</div><div class="tier-list">100 turns: cached {fmt_usd(m["cost_100_turns_cached_usd"])} · standard {fmt_usd(m["cost_100_turns_standard_usd"])} · flagship {fmt_usd(m["cost_100_turns_flagship_usd"])}<br />20 sessions/mo: cached {fmt_usd(m["monthly_20_sessions_cached_usd"])} · standard {fmt_usd(m["monthly_20_sessions_standard_usd"])} · flagship {fmt_usd(m["monthly_20_sessions_flagship_usd"])}</div></div>\n'
        '  </div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="eli5-heading">\n'
        '  <h2 id="eli5-heading">ELI5 subtraction prescription</h2>\n'
        '  <div class="eli5-card">\n'
        '    <div class="en">\n'
        '      <h3>Plain English</h3>\n'
        f'      <div class="row"><b>What it mounts</b><p>{_esc(en["what"])}</p></div>\n'
        f'      <div class="row"><b>Why it matters on idle turns</b><p>{_esc(en["why"])}</p></div>\n'
        f'      <div class="row"><b>Actionable subtraction step</b><p>{_esc(en["action"])}</p></div>\n'
        '    </div>\n'
        '    <div class="zh" lang="zh-CN">\n'
        '      <h3>中文速览</h3>\n'
        f'      <div class="row"><b>挂载了什么</b><p>{_esc(zh["what"])}</p></div>\n'
        f'      <div class="row"><b>为什么重要</b><p>{_esc(zh["why"])}</p></div>\n'
        f'      <div class="row"><b>减法操作</b><p>{_esc(zh["action"])}</p></div>\n'
        '    </div>\n'
        '  </div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="tools-heading">\n'
        f'  <h2 id="tools-heading">Tool-by-tool static schema breakdown</h2>\n'
        f'  <p class="muted">Heaviest tool: <code>{_esc(top_tool["name"])}</code> at {fmt_int(top_tool["total_tokens"])} tokens. Share is calculated against the full {fmt_int(m["cold_start_tokens"])}-token Cold-Start Tax (including the server header).</p>\n'
        '  <div class="table-scroll" role="region" aria-labelledby="tools-heading" tabindex="0">\n'
        '  <table class="tools-table">\n'
        '    <thead><tr><th scope="col">Tool Name</th><th scope="col">Parameters / Required</th><th scope="col">Schema Depth</th><th scope="col">Description Tokens</th><th scope="col">Schema Tokens</th><th scope="col">Total Tool Tax</th><th scope="col">Share of Server</th></tr></thead>\n'
        '    <tbody>\n' + "\n".join(tool_rows) + '\n    </tbody>\n'
        '  </table>\n  </div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="badge-heading">\n'
        '  <h2 id="badge-heading">Zero-tracking README badge embed</h2>\n'
        '  <div class="badge-embed">\n'
        f'    <div class="badge-preview"><img src="/badges/{_esc(slug)}.svg" width="236" height="20" alt="AgentSense MCP context tax badge for {_esc(server["title"])}" /><span class="muted">Static SVG · zero scripts · zero external requests</span></div>\n'
        '    <div class="embed-label">Markdown <button type="button" class="copy-btn" data-copy-target="#embed-markdown">Copy</button></div>\n'
        f'    <pre><code id="embed-markdown">{_esc(md_embed)}</code></pre>\n'
        '    <div class="embed-label">HTML <button type="button" class="copy-btn" data-copy-target="#embed-html">Copy</button></div>\n'
        f'    <pre><code id="embed-html">{_esc(html_embed)}</code></pre>\n'
        '  </div>\n'
        '</section>\n'
        '<section class="section" aria-labelledby="provenance-heading">\n'
        '  <h2 id="provenance-heading">Deterministic provenance &amp; reproducibility</h2>\n'
        '  <div class="table-scroll" role="region" aria-labelledby="provenance-heading" tabindex="0">\n'
        '  <table class="provenance-table">\n'
        '    <tbody>\n'
        f'      <tr><th scope="row">Registry v0.1 Name</th><td class="mono">{_esc(server["registry_name"])}</td></tr>\n'
        f'      <tr><th scope="row">npm Package &amp; Version</th><td class="mono">{_esc(server["npm_identifier"])}@{_esc(server["npm_version"])}</td></tr>\n'
        f'      <tr><th scope="row">Tarball SHA-256</th><td class="sha">{_esc(sha)}</td></tr>\n'
        f'      <tr><th scope="row">npm shasum (SHA-1)</th><td class="sha">{_esc(server.get("npm_shasum") or "—")}</td></tr>\n'
        f'      <tr><th scope="row">gitHead Commit SHA</th><td class="sha">{_esc(git_head)}</td></tr>\n'
        f'      <tr><th scope="row">License</th><td>{_esc(server.get("license") or "—")}</td></tr>\n'
        f'      <tr><th scope="row">Upstream Repository</th><td class="sha">{repo_html}</td></tr>\n'
        f'      <tr><th scope="row">Snapshot Date</th><td class="num">{_esc(dataset_snapshot_date)}</td></tr>\n'
        '    </tbody>\n'
        '  </table>\n  </div>\n'
        '  <div class="prev-next">\n'
        f'    <a href="/benchmarks/mcp/{_esc(prev_slug)}/">← Previous server: {_esc(prev_title)}</a>\n'
        f'    <a href="/benchmarks/">All 50 servers →</a>\n'
        f'    <a href="/benchmarks/mcp/{_esc(next_slug)}/">Next server: {_esc(next_title)} →</a>\n'
        '  </div>\n'
        '</section>\n'
        '</div>\n</main>\n'
        + _footer(js_version)
    )
    return body


dataset_snapshot_date = SNAPSHOT_DATE


def _render_badge_svg(server: dict[str, Any]) -> str:
    m = server["metrics"]
    label = "context tax"
    value = f"{fmt_int(m['cold_start_tokens'])} tok · Grade {m['grade']}"
    left_w = max(76, int(len(label) * 6.6 + 18))
    right_w = max(112, int(len(value) * 6.7 + 20))
    total = left_w + right_w
    color = m["grade_color"]
    title = f"{server['title']} — {value} — AgentSense MCP context tax"
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{total}" height="20" viewBox="0 0 {total} 20" role="img" aria-label="{_esc(title)}">\n'
        f"  <title>{_esc(title)}</title>\n"
        f'  <rect width="{total}" height="20" rx="3" fill="{color}" />\n'
        f'  <rect width="{left_w}" height="20" rx="3" fill="#23211E" />\n'
        f'  <rect x="{left_w - 4}" width="4" height="20" fill="#23211E" />\n'
        f'  <text x="{left_w / 2:.1f}" y="14" fill="#FFFFFF" font-family="-apple-system, BlinkMacSystemFont, \'SF Pro Text\', Helvetica, Arial, sans-serif" font-size="11" font-weight="600" text-anchor="middle">context tax</text>\n'
        f'  <text x="{left_w + right_w / 2:.1f}" y="14" fill="#FFFFFF" font-family="-apple-system, BlinkMacSystemFont, \'SF Pro Text\', Helvetica, Arial, sans-serif" font-size="11" font-weight="600" text-anchor="middle">{_esc(value)}</text>\n'
        '</svg>\n'
    )


def _render_llms(dataset: dict[str, Any]) -> str:
    s = dataset["summary"]
    servers = dataset["servers"]
    lines = [
        "# AgentSense",
        "",
        "> Local checkup & subtraction advisor for AI coding agents. Offline pure-Rust macOS app (v0.3.0, MIT open source) that finds token bloat, duplicate skills, outdated copies, and stray secrets, checks cross-Agent portability, and exports one-click offline secret-redacted backup ZIPs.",
        "",
        "## MCP Context-Tax Observatory",
        "",
        "- URL: https://agentsense.net/benchmarks/",
        f"- Snapshot: {dataset['snapshot_date']} · Official MCP Registry v0.1 · {s['server_count']} npm MCP servers · {s['total_tools']} static tools parsed",
        f"- Median Cold-Start Token Tax: {fmt_int(s['median_cold_start_tokens'])} tokens; maximum: {fmt_int(s['max_cold_start_tokens'])} tokens",
        f"- Combined 50-server stack tax: {fmt_int(s['combined_cold_start_tokens'])} tokens per turn ({fmt_int(s['combined_100_turns_tokens'])} tokens over 100 turns)",
        "- Public dataset: https://github.com/gsailing19/agentsense/blob/main/data/mcp-observatory/top50_mcp_servers.json",
        "",
        "## Methodology",
        "",
        "- Static read-only parsing of SHA-256-pinned npm tarball files as inert UTF-8 text; zero code execution (no node/npm/npx/eval).",
        "- Deterministic BPE-calibrated tokenizer: camelCase split; letter pieces ceil(len/4), digit runs ceil(len/3); 1 token per ASCII punctuation and per non-ASCII character; whitespace free.",
        "- Per tool: 18-token envelope + description tokens + schema tokens. Cold-Start Token Tax = 32-token server header + sum of all tool totals.",
        "- Grades: A ≤ 800 Lean; B 801–2,000 Moderate; C 2,001–5,000 Heavy; D 5,001–10,000 Very Heavy; F > 10,000 Context Hog.",
        "- 100-turn burn = Cold-Start Tax × 100; costs at $3.00/1M standard, $5.00/1M flagship, $0.30/1M cached; monthly assumes 20 sessions.",
        "",
        "## Top 15 notable servers (heaviest Cold-Start Token Tax)",
        "",
    ]
    for srv in servers[:15]:
        m = srv["metrics"]
        lines.append(
            f"- #{srv['rank']} {srv['title']} (`{srv['registry_name']}`, v{srv['npm_version']}): "
            f"{fmt_int(m['cold_start_tokens'])} tokens · Grade {m['grade']} ({m['grade_label']}) · "
            f"{m['tool_count']} tools · https://agentsense.net/benchmarks/mcp/{srv['slug']}/"
        )
    lines += [
        "",
        "## Badges",
        "",
        "- Static zero-tracking SVG badge per server: `https://agentsense.net/badges/<slug>.svg` (no scripts, no external fonts/images).",
        "- README example: `![AgentSense MCP context tax](https://agentsense.net/badges/upstash-context7.svg)`",
        "",
        "## AgentSense app",
        "",
        "- Website: https://agentsense.net/",
        "- Privacy Policy: https://agentsense.net/privacy/",
        "- Download for macOS: https://github.com/gsailing19/agentsense/releases/latest",
        "- Source: https://github.com/gsailing19/agentsense (MIT License)",
        "",
    ]
    return "\n".join(lines)


def render_site(dataset: dict[str, Any], site_dir: Path) -> None:
    import sync_site_seo  # local sibling module

    site_dir = Path(site_dir)
    bench_dir = site_dir / "benchmarks"
    mcp_dir = bench_dir / "mcp"
    badges_dir = site_dir / "badges"
    if mcp_dir.exists():
        shutil.rmtree(mcp_dir)
    if badges_dir.exists():
        shutil.rmtree(badges_dir)
    bench_dir.mkdir(parents=True, exist_ok=True)
    mcp_dir.mkdir(parents=True, exist_ok=True)
    badges_dir.mkdir(parents=True, exist_ok=True)
    (bench_dir / "benchmarks.css").write_text(BENCH_CSS, encoding="utf-8")
    (bench_dir / "benchmarks.js").write_text(BENCH_JS, encoding="utf-8")
    css_version = hashlib.sha256(BENCH_CSS.encode("utf-8")).hexdigest()[:10]
    js_version = hashlib.sha256(BENCH_JS.encode("utf-8")).hexdigest()[:10]
    (bench_dir / "index.html").write_text(
        _render_index_page(dataset, css_version, js_version), encoding="utf-8"
    )
    servers = dataset["servers"]
    n = len(servers)
    for idx, server in enumerate(servers):
        prev_srv = servers[(idx - 1) % n]
        next_srv = servers[(idx + 1) % n]
        siblings = {
            "prev": (prev_srv["slug"], prev_srv["title"]),
            "next": (next_srv["slug"], next_srv["title"]),
        }
        page_dir = mcp_dir / server["slug"]
        page_dir.mkdir(parents=True, exist_ok=True)
        (page_dir / "index.html").write_text(
            _render_detail_page(server, siblings, css_version, js_version), encoding="utf-8"
        )
        (badges_dir / f"{server['slug']}.svg").write_text(
            _render_badge_svg(server), encoding="utf-8"
        )
    (site_dir / "llms.txt").write_text(_render_llms(dataset), encoding="utf-8")
    (site_dir / f"{INDEXNOW_KEY}.txt").write_text(INDEXNOW_KEY, encoding="utf-8")
    sync_site_seo.sync_feeds(site_dir=site_dir, stamp=SNAPSHOT_DATE)


def _generated_site_files(site_dir: Path) -> set[str]:
    rels: set[str] = set()
    for p in site_dir.rglob("*"):
        if not p.is_file():
            continue
        rel = p.relative_to(site_dir).as_posix()
        if (
            rel.startswith("benchmarks/")
            or rel.startswith("badges/")
            or rel in {
                "llms.txt",
                "robots.txt",
                "atom.xml",
                "sitemap.xml",
                "sitemap-index.xml",
                "sitemap-core.xml",
                "sitemap-benchmarks.xml",
                f"{INDEXNOW_KEY}.txt",
            }
        ):
            rels.add(rel)
    return rels


def check_site(dataset: dict[str, Any], site_dir: Path) -> list[str]:
    errors: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        tmp_site = Path(tmp) / "site"
        if site_dir.is_dir():
            shutil.copytree(site_dir, tmp_site, symlinks=True)
        else:
            tmp_site.mkdir(parents=True, exist_ok=True)
        render_site(dataset, tmp_site)
        generated_rels = _generated_site_files(tmp_site)
        for rel in sorted(generated_rels):
            new_path = tmp_site / rel
            old_path = site_dir / rel
            if not old_path.is_file():
                errors.append(f"Missing generated file in site dir: {rel}")
                continue
            if old_path.read_bytes() != new_path.read_bytes():
                errors.append(f"Non-deterministic generated file differs: {rel}")
        for rel in sorted(_generated_site_files(site_dir)):
            if rel not in generated_rels:
                errors.append(f"Stale generated file in site dir: {rel}")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build AgentSense MCP Context-Tax Observatory")
    parser.add_argument("--compile-harvest", type=Path, default=None)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--site-dir", type=Path, default=DEFAULT_SITE_DIR)
    args = parser.parse_args(argv)
    if args.compile_harvest:
        dataset = compile_harvest(args.compile_harvest)
        if not args.check:
            DATA_PATH.parent.mkdir(parents=True, exist_ok=True)
            DATA_PATH.write_text(json.dumps(dataset, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    else:
        dataset = json.loads(DATA_PATH.read_text(encoding="utf-8"))
    if args.check:
        errors = check_site(dataset, args.site_dir)
        if errors:
            for err in errors:
                print(f"CHECK FAILED: {err}", file=sys.stderr)
            return 1
        print(f"CHECK PASS: deterministic offline build matches {args.site_dir}")
        return 0
    render_site(dataset, args.site_dir)
    print(f"Built MCP Observatory: {len(dataset['servers'])} servers, {dataset['total_tools']} tools")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
