#!/usr/bin/env python3
"""Incremental Atom 1.0, sharded sitemaps, JSON-LD QA gate, WebSub and IndexNow helpers for agentsense.net."""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from datetime import date
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_SITE_DIR = ROOT / "site"
DEFAULT_HUB = "https://pubsubhubbub.appspot.com/"
DEFAULT_STATE = ROOT / "tmp" / "websub_state.json"
DEFAULT_HASH_STORE = ROOT / "data" / "mcp-observatory" / "content_hashes.json"
BASE_URL = "https://agentsense.net"
ATOM_NS = {"atom": "http://www.w3.org/2005/Atom"}
SITEMAP_NS = {"sm": "http://www.sitemaps.org/schemas/sitemap/0.9"}
INDEXNOW_KEY = "7c91e4a8d2054f169b3e81d4c60a2f55"
INDEXNOW_ENDPOINT = "https://api.indexnow.org/indexnow"
ROBOTS_EXPECTED = (
    "User-agent: *\n"
    "Allow: /\n"
    "\n"
    "Sitemap: https://agentsense.net/sitemap-index.xml\n"
    "Sitemap: https://agentsense.net/sitemap.xml\n"
)

CANONICAL_SAME_AS = [
    "https://github.com/gsailing19",
    "https://x.com/redplanet_g",
    "https://agentsense.net",
    "https://cavoko.com",
    "https://fata.uk",
]

FORBIDDEN_SUBSTRINGS_CI = (
    "fior.paretoarc.com",
    "quote.paretoarc.com",
    "gasket.paretoarc.com",
    "seal.paretoarc.com",
    "apps.apple.com/developer",
    "itunes.apple.com/developer",
    "github.com/paretoarc",
    "vendor/paretoarc",
    "paretoark.com",
    "fonts.googleapis.com",
    "cdn.jsdelivr.net",
    "unpkg.com",
    "/users/",
    "/volumes/",
    Path.home().name.lower(),
    "tmp/mcp_harvest",
    "bundle_relpath",
)

APPLE_DEV_REGEX = re.compile(
    r"(?i)(?:apps|itunes)\.apple\.com/(?:[a-z]{2}(?:-[a-z]{2,4})?/)?developer\b"
)


def esc(value: str) -> str:
    return html.escape(value, quote=True)


def compute_main_sha256(html_text: str) -> str:
    match = re.search(r"<main\b[^>]*>(.*?)</main>", html_text, re.S | re.I)
    body = match.group(1) if match else html_text
    normalized = re.sub(r"\s+", " ", body).strip()
    return hashlib.sha256(normalized.encode("utf-8")).hexdigest()[:16]


def extract_page_meta(html_text: str) -> tuple[str, str]:
    title_match = re.search(r"<title>(.*?)</title>", html_text, re.S | re.I)
    desc_match = re.search(
        r'<meta\s+name="description"\s+content="(.*?)"\s*/?>',
        html_text,
        re.S | re.I,
    )
    raw_title = html.unescape(title_match.group(1).strip()) if title_match else "AgentSense"
    raw_desc = html.unescape(desc_match.group(1).strip()) if desc_match else raw_title
    return raw_title, raw_desc


def read_existing_atom_hashes(atom_path: Path) -> dict[str, tuple[str, str]]:
    """Return mapping url -> (sha256, updated_iso) from an existing atom.xml."""
    if not atom_path.is_file():
        return {}
    try:
        root = ET.fromstring(atom_path.read_text(encoding="utf-8"))
    except ET.ParseError:
        return {}
    out: dict[str, tuple[str, str]] = {}
    for entry in root.findall("atom:entry", ATOM_NS):
        url = (entry.findtext("atom:id", default="", namespaces=ATOM_NS) or "").strip()
        updated = (entry.findtext("atom:updated", default="", namespaces=ATOM_NS) or "").strip()
        digest = ""
        for cat in entry.findall("atom:category", ATOM_NS):
            term = (cat.attrib.get("term") or "").strip()
            if term.startswith("sha256:"):
                digest = term.split(":", 1)[1]
                break
        if url and digest and updated:
            out[url] = (digest, updated)
    return out


def discover_pages(site_dir: Path = DEFAULT_SITE_DIR) -> list[tuple[str, Path]]:
    """Discover /, /benchmarks/, /privacy/, and all sorted /benchmarks/mcp/<slug>/ pages."""
    pages: list[tuple[str, Path]] = []
    index_path = site_dir / "index.html"
    if index_path.is_file():
        pages.append(("/", index_path))
    bench_path = site_dir / "benchmarks" / "index.html"
    if bench_path.is_file():
        pages.append(("/benchmarks/", bench_path))
    privacy_path = site_dir / "privacy" / "index.html"
    if privacy_path.is_file():
        pages.append(("/privacy/", privacy_path))
    mcp_root = site_dir / "benchmarks" / "mcp"
    if mcp_root.is_dir():
        for page in sorted(mcp_root.glob("*/index.html")):
            slug = page.parent.name
            pages.append((f"/benchmarks/mcp/{slug}/", page))
    return pages


def _resolve_hash_store(site_dir: Path, hash_store: Path | None) -> Path:
    if hash_store is not None:
        return Path(hash_store)
    try:
        is_live = site_dir.resolve() == DEFAULT_SITE_DIR.resolve()
    except OSError:
        is_live = False
    if is_live:
        return DEFAULT_HASH_STORE
    return site_dir.parent / "mcp_observatory_hashes.json"


def _read_hash_store(path: Path) -> dict[str, tuple[str, str]]:
    if not path.is_file():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    pages = data.get("pages") if isinstance(data, dict) else None
    if not isinstance(pages, dict):
        pages = data if isinstance(data, dict) else {}
    out: dict[str, tuple[str, str]] = {}
    for url, rec in pages.items():
        if isinstance(rec, dict) and rec.get("sha256") and rec.get("updated"):
            out[str(url)] = (str(rec["sha256"]), str(rec["updated"]))
    return out


def _write_hash_store(path: Path, records: list[dict[str, str]]) -> None:
    payload = {
        "pages": {
            rec["url"]: {"sha256": rec["sha256"], "updated": rec["updated"]}
            for rec in sorted(records, key=lambda r: r["url"])
        }
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def _urlset_xml(records: list[dict[str, str]]) -> str:
    items = "\n".join(
        "  <url>\n"
        f"    <loc>{esc(r['url'])}</loc>\n"
        f"    <lastmod>{esc(r['lastmod'])}</lastmod>\n"
        "  </url>"
        for r in records
    )
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        f"{items}\n"
        "</urlset>\n"
    )


def sync_feeds(
    site_dir: Path = DEFAULT_SITE_DIR,
    stamp: str | None = None,
    hash_store: Path | None = None,
) -> list[dict[str, str]]:
    site_dir = Path(site_dir)
    day = stamp or date.today().isoformat()
    atom_path = site_dir / "atom.xml"
    store_path = _resolve_hash_store(site_dir, hash_store)
    prev_atom = read_existing_atom_hashes(atom_path)
    prev_store = _read_hash_store(store_path)
    prev_map = dict(prev_atom)
    prev_map.update(prev_store)

    pages = discover_pages(site_dir)
    records: list[dict[str, str]] = []
    for rel_url, html_path in pages:
        url = f"{BASE_URL}{rel_url}"
        text = html_path.read_text(encoding="utf-8")
        digest = compute_main_sha256(text)
        title, summary = extract_page_meta(text)
        prev = prev_map.get(url)
        if prev and prev[0] == digest:
            updated_iso = prev[1]
        else:
            updated_iso = f"{day}T00:00:00Z"
        records.append(
            {
                "url": url,
                "rel_url": rel_url,
                "sha256": digest,
                "updated": updated_iso,
                "lastmod": updated_iso[:10],
                "title": title,
                "summary": summary,
            }
        )

    _write_hash_store(store_path, records)

    ordered = sorted(records, key=lambda r: (r["updated"], r["url"]), reverse=True)[:30]
    feed_updated = max((r["updated"] for r in ordered), default=f"{day}T00:00:00Z")
    entries_xml = "\n".join(
        "  <entry>\n"
        f"    <id>{esc(r['url'])}</id>\n"
        f"    <title>{esc(r['title'])}</title>\n"
        f'    <link rel="alternate" type="text/html" href="{esc(r["url"])}"/>\n'
        f"    <updated>{esc(r['updated'])}</updated>\n"
        f'    <category term="sha256:{esc(r["sha256"])}" scheme="{BASE_URL}/ns/content-hash"/>\n'
        f"    <summary>{esc(r['summary'])}</summary>\n"
        "  </entry>"
        for r in ordered
    )
    atom_xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<feed xmlns="http://www.w3.org/2005/Atom">\n'
        f"  <id>{BASE_URL}/</id>\n"
        "  <title>AgentSense — Local Checkup &amp; Subtraction Advisor Updates</title>\n"
        "  <subtitle>Offline pure-Rust macOS checkup and context subtraction advisor for AI coding agents.</subtitle>\n"
        f"  <updated>{esc(feed_updated)}</updated>\n"
        f'  <link rel="self" type="application/atom+xml" href="{BASE_URL}/atom.xml"/>\n'
        f'  <link rel="hub" href="{esc(DEFAULT_HUB)}"/>\n'
        f'  <link rel="alternate" type="text/html" href="{BASE_URL}/"/>\n'
        "  <author>\n"
        "    <name>Sailing (Pareto Arc)</name>\n"
        "    <uri>https://paretoarc.com/</uri>\n"
        "  </author>\n"
        f"{entries_xml}\n"
        "</feed>\n"
    )
    atom_path.write_text(atom_xml, encoding="utf-8")

    detail_records = [r for r in records if r["rel_url"].startswith("/benchmarks/mcp/")]
    core_records = [r for r in records if not r["rel_url"].startswith("/benchmarks/mcp/")]
    (site_dir / "sitemap-core.xml").write_text(_urlset_xml(core_records), encoding="utf-8")
    (site_dir / "sitemap-benchmarks.xml").write_text(_urlset_xml(detail_records), encoding="utf-8")
    (site_dir / "sitemap.xml").write_text(_urlset_xml(records), encoding="utf-8")

    def group_lastmod(group: list[dict[str, str]]) -> str:
        return max((r["lastmod"] for r in group), default=day)

    sitemap_index_xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        "  <sitemap>\n"
        f"    <loc>{BASE_URL}/sitemap-core.xml</loc>\n"
        f"    <lastmod>{esc(group_lastmod(core_records))}</lastmod>\n"
        "  </sitemap>\n"
        "  <sitemap>\n"
        f"    <loc>{BASE_URL}/sitemap-benchmarks.xml</loc>\n"
        f"    <lastmod>{esc(group_lastmod(detail_records))}</lastmod>\n"
        "  </sitemap>\n"
        "</sitemapindex>\n"
    )
    (site_dir / "sitemap-index.xml").write_text(sitemap_index_xml, encoding="utf-8")
    (site_dir / "robots.txt").write_text(ROBOTS_EXPECTED, encoding="utf-8")
    return records


def _strip_tags(fragment: str) -> str:
    text = re.sub(r"<[^>]+>", " ", fragment)
    return re.sub(r"\s+", " ", html.unescape(text)).strip()


def _sitemap_locs(path: Path, tag: str = "url") -> list[str]:
    root = ET.fromstring(path.read_text(encoding="utf-8"))
    return [
        (el.findtext("sm:loc", default="", namespaces=SITEMAP_NS) or "").strip()
        for el in root.findall(f"sm:{tag}", SITEMAP_NS)
    ]


def audit_site(site_dir: Path = DEFAULT_SITE_DIR) -> list[str]:
    site_dir = Path(site_dir)
    errors: list[str] = []
    required_files = (
        "index.html",
        "benchmarks/index.html",
        "robots.txt",
        "sitemap.xml",
        "sitemap-index.xml",
        "sitemap-core.xml",
        "sitemap-benchmarks.xml",
        "atom.xml",
        "_headers",
        "llms.txt",
        f"{INDEXNOW_KEY}.txt",
    )
    for req in required_files:
        if not (site_dir / req).is_file():
            errors.append(f"Missing required site file: {req}")
    if errors:
        return errors

    for path in sorted(site_dir.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in {".html", ".xml", ".txt", ".svg", ".css", ".js", ""}:
            continue
        txt = path.read_text(encoding="utf-8", errors="replace")
        low = txt.lower()
        rel = path.relative_to(site_dir)
        for bad in FORBIDDEN_SUBSTRINGS_CI:
            if bad in low:
                errors.append(f"Forbidden token '{bad}' in {rel}")
        if APPLE_DEV_REGEX.search(txt):
            errors.append(f"Forbidden Apple developer summary URL in {rel}")

    pages = discover_pages(site_dir)
    detail_pages = [(rel, p) for rel, p in pages if rel.startswith("/benchmarks/mcp/")]
    if len(pages) != 53 or len(detail_pages) != 50:
        errors.append(f"Expected 53 canonical pages (3 core + 50 detail), found {len(pages)} total / {len(detail_pages)} detail")

    for idx, (rel_url, html_path) in enumerate(pages):
        page_txt = html_path.read_text(encoding="utf-8")
        rel = html_path.relative_to(site_dir)
        expected_url = f"{BASE_URL}{rel_url}"
        if f'<link rel="canonical" href="{expected_url}"' not in page_txt:
            errors.append(f"{rel} missing self-referencing canonical {expected_url}")
        if f'href="{BASE_URL}/atom.xml"' not in page_txt:
            errors.append(f"{rel} missing Atom feed discovery link")
        if not re.search(r'<meta\s+name="color-scheme"\s+content="light dark"\s*/?>', page_txt, re.I):
            errors.append(f"{rel} missing color-scheme meta")
        h1_count = len(re.findall(r"<h1\b", page_txt, re.I))
        if h1_count != 1:
            errors.append(f"{rel} must contain exactly one <h1> (found {h1_count})")

        ld_match = re.search(
            r'<script\s+type="application/ld\+json">\s*(.*?)\s*</script>',
            page_txt,
            re.S | re.I,
        )
        if not ld_match:
            errors.append(f"{rel} missing application/ld+json block")
        else:
            end_bytes = len(page_txt[: ld_match.end()].encode("utf-8"))
            if end_bytes >= 8192:
                errors.append(f"{rel} JSON-LD ends at byte {end_bytes} (>= 8192 byte head budget)")
            try:
                ld = json.loads(ld_match.group(1))
                graph = ld.get("@graph") or []
                by_id = {n.get("@id"): n for n in graph if isinstance(n, dict) and n.get("@id")}
                org = by_id.get("https://paretoarc.com/#org")
                founder = by_id.get("https://paretoarc.com/#founder")
                if not org or not founder:
                    errors.append(f"{rel} JSON-LD missing canonical https://paretoarc.com/#org or #founder")
                elif org.get("sameAs") != CANONICAL_SAME_AS:
                    errors.append(f"{rel} JSON-LD sameAs drifted from DISTRO.md: {org.get('sameAs')}")
                types = {n.get("@type") for n in graph if isinstance(n, dict)}
                if rel_url == "/benchmarks/":
                    if not {"WebSite", "Dataset", "BreadcrumbList"}.issubset(types):
                        errors.append(f"{rel} JSON-LD missing WebSite/Dataset/BreadcrumbList graph nodes")
                elif rel_url.startswith("/benchmarks/mcp/"):
                    if not {"TechArticle", "Dataset", "BreadcrumbList"}.issubset(types):
                        errors.append(f"{rel} JSON-LD missing TechArticle/Dataset/BreadcrumbList graph nodes")
                elif rel_url == "/privacy/":
                    if not {"WebPage", "BreadcrumbList"}.issubset(types):
                        errors.append(f"{rel} JSON-LD missing WebPage/BreadcrumbList graph nodes")
            except json.JSONDecodeError as exc:
                errors.append(f"Invalid JSON-LD in {rel}: {exc}")

        if rel_url == "/benchmarks/" or rel_url.startswith("/benchmarks/mcp/"):
            cap_match = re.search(
                r'<div\s+class="answer-capsule">(.*?)</div>',
                page_txt,
                re.S | re.I,
            )
            if not cap_match:
                errors.append(f"{rel} missing .answer-capsule")
            else:
                words = len(_strip_tags(cap_match.group(1)).split())
                if not (45 <= words <= 75):
                    errors.append(f"{rel} answer-capsule word count out of 45..75 bounds: {words}")

    detail_slugs = [p.parent.name for _rel, p in detail_pages]
    expected_detail_urls = {f"{BASE_URL}/benchmarks/mcp/{slug}/" for slug in detail_slugs}
    badges_dir = site_dir / "badges"
    badge_files = sorted(badges_dir.glob("*.svg")) if badges_dir.is_dir() else []
    if len(badge_files) != 50:
        errors.append(f"Expected 50 SVG badges, found {len(badge_files)}")
    if {p.stem for p in badge_files} != set(detail_slugs):
        errors.append("Badge filenames do not exactly match the 50 detail page slugs")
    for badge in badge_files:
        try:
            root = ET.fromstring(badge.read_text(encoding="utf-8"))
        except ET.ParseError as exc:
            errors.append(f"Malformed SVG badge {badge.name}: {exc}")
            continue
        if not root.tag.endswith("svg"):
            errors.append(f"Badge {badge.name} root is not <svg>")
        txt = badge.read_text(encoding="utf-8")
        if "<script" in txt.lower():
            errors.append(f"Badge {badge.name} contains <script>")

    try:
        core_locs = _sitemap_locs(site_dir / "sitemap-core.xml")
        bench_locs = _sitemap_locs(site_dir / "sitemap-benchmarks.xml")
        all_locs = _sitemap_locs(site_dir / "sitemap.xml")
        index_locs = _sitemap_locs(site_dir / "sitemap-index.xml", "sitemap")
        expected_core = {
            f"{BASE_URL}/",
            f"{BASE_URL}/benchmarks/",
            f"{BASE_URL}/privacy/",
        }
        if len(core_locs) != 3 or set(core_locs) != expected_core:
            errors.append(f"sitemap-core.xml expected 3 core URLs, found {len(core_locs)}")
        if len(bench_locs) != 50 or set(bench_locs) != expected_detail_urls:
            errors.append(f"sitemap-benchmarks.xml expected 50 detail URLs, found {len(bench_locs)}")
        expected_all = expected_core | expected_detail_urls
        if len(all_locs) != 53 or set(all_locs) != expected_all:
            errors.append(f"sitemap.xml expected 53 canonical URLs, found {len(all_locs)}")
        if set(index_locs) != {f"{BASE_URL}/sitemap-core.xml", f"{BASE_URL}/sitemap-benchmarks.xml"}:
            errors.append(f"sitemap-index.xml references drifted: {index_locs}")
    except ET.ParseError as exc:
        errors.append(f"Malformed sitemap XML: {exc}")

    robots_txt = (site_dir / "robots.txt").read_text(encoding="utf-8")
    if robots_txt != ROBOTS_EXPECTED:
        errors.append("robots.txt does not match the required sitemap declarations")

    headers_txt = (site_dir / "_headers").read_text(encoding="utf-8")
    if "Content-Signal:" not in headers_txt:
        errors.append("_headers missing Content-Signal directive")
    for token in ("/badges/*", "image/svg+xml", "/llms.txt", "/sitemap*.xml", "application/xml"):
        if token not in headers_txt:
            errors.append(f"_headers missing required rule token: {token}")

    llms_txt = (site_dir / "llms.txt").read_text(encoding="utf-8")
    if "/benchmarks/" not in llms_txt or len(llms_txt.strip()) < 100:
        errors.append("llms.txt missing substantial benchmark context")

    key_path = site_dir / f"{INDEXNOW_KEY}.txt"
    key_bytes = key_path.read_bytes()
    if len(key_bytes) != 32 or key_bytes != INDEXNOW_KEY.encode("ascii"):
        errors.append(f"IndexNow key file must contain exactly 32 bytes '{INDEXNOW_KEY}' with no newline")

    try:
        atom_root = ET.fromstring((site_dir / "atom.xml").read_text(encoding="utf-8"))
        hubs = [
            el.attrib.get("href", "")
            for el in atom_root.findall("atom:link", ATOM_NS)
            if el.attrib.get("rel") == "hub"
        ]
        selfs = [
            el.attrib.get("href", "")
            for el in atom_root.findall("atom:link", ATOM_NS)
            if el.attrib.get("rel") == "self"
        ]
        if DEFAULT_HUB not in hubs:
            errors.append(f"atom.xml missing WebSub hub link {DEFAULT_HUB}")
        if f"{BASE_URL}/atom.xml" not in selfs:
            errors.append(f"atom.xml missing self link {BASE_URL}/atom.xml")
        entries = atom_root.findall("atom:entry", ATOM_NS)
        if not (1 <= len(entries) <= 30):
            errors.append(f"atom.xml entry count out of 1..30 bounds: {len(entries)}")
    except ET.ParseError as exc:
        errors.append(f"Malformed atom.xml: {exc}")

    return errors


def push_websub(
    site_dir: Path = DEFAULT_SITE_DIR,
    hub_url: str = DEFAULT_HUB,
    state_file: Path | None = DEFAULT_STATE,
    force: bool = False,
    dry_run: bool = False,
    timeout: float = 20.0,
) -> tuple[int, dict[str, Any]]:
    atom_path = Path(site_dir) / "atom.xml"
    current_map = {url: pair[0] for url, pair in read_existing_atom_hashes(atom_path).items()}
    prev_hashes: dict[str, str] = {}
    if state_file and state_file.is_file():
        try:
            prev_hashes = json.loads(state_file.read_text(encoding="utf-8")).get("entry_hashes") or {}
        except (OSError, json.JSONDecodeError):
            prev_hashes = {}

    changed = sorted(u for u, h in current_map.items() if prev_hashes.get(u) != h)
    feed_url = f"{BASE_URL}/atom.xml"
    summary = {
        "hub": hub_url,
        "hub.mode": "publish",
        "hub.url": feed_url,
        "entry_count": len(current_map),
        "changed_count": len(changed),
        "changed_urls": changed,
    }
    if dry_run:
        return 0, summary
    if not changed and not force:
        summary["status"] = "NOOP"
        return 0, summary

    encoded = urllib.parse.urlencode({"hub.mode": "publish", "hub.url": feed_url}).encode("utf-8")
    req = urllib.request.Request(
        hub_url,
        data=encoded,
        headers={
            "Content-Type": "application/x-www-form-urlencoded",
            "User-Agent": "AgentSense-WebSub-Publisher/1.0",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = getattr(resp, "status", resp.getcode())
    except urllib.error.HTTPError as exc:
        status = exc.code
    except (urllib.error.URLError, OSError) as exc:
        summary["error"] = str(exc)
        return 1, summary

    summary["http_status"] = status
    if status in (200, 202, 204):
        if state_file:
            state_file.parent.mkdir(parents=True, exist_ok=True)
            state_file.write_text(
                json.dumps({"feed_url": feed_url, "entry_hashes": current_map}, indent=2) + "\n",
                encoding="utf-8",
            )
        return 0, summary
    return 1, summary


def push_indexnow(
    site_dir: Path = DEFAULT_SITE_DIR,
    dry_run: bool = False,
    timeout: float = 20.0,
) -> tuple[int, dict[str, Any]]:
    pages = discover_pages(Path(site_dir))
    urls = [f"{BASE_URL}{rel}" for rel, _path in pages]
    key_location = f"{BASE_URL}/{INDEXNOW_KEY}.txt"
    summary: dict[str, Any] = {
        "endpoint": INDEXNOW_ENDPOINT,
        "host": "agentsense.net",
        "key": INDEXNOW_KEY,
        "key_location": key_location,
        "url_count": len(urls),
        "urls": urls,
    }
    if dry_run:
        summary["dry_run"] = True
        return 0, summary
    payload = {
        "host": "agentsense.net",
        "key": INDEXNOW_KEY,
        "keyLocation": key_location,
        "urlList": urls,
    }
    req = urllib.request.Request(
        INDEXNOW_ENDPOINT,
        data=json.dumps(payload).encode("utf-8"),
        headers={
            "Content-Type": "application/json; charset=utf-8",
            "User-Agent": "AgentSense-IndexNow-Publisher/1.0",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            status = getattr(resp, "status", resp.getcode())
    except urllib.error.HTTPError as exc:
        summary["http_status"] = exc.code
        return 1, summary
    except (urllib.error.URLError, OSError) as exc:
        summary["error"] = str(exc)
        return 1, summary
    summary["http_status"] = status
    return (0 if status in (200, 202, 204) else 1), summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Sync & verify agentsense.net feeds, JSON-LD, sitemaps, and IndexNow.")
    parser.add_argument("--site-dir", type=Path, default=DEFAULT_SITE_DIR)
    parser.add_argument("--stamp", type=str, default=None, help="Optional YYYY-MM-DD date override")
    parser.add_argument("--sync", action="store_true", help="Regenerate incremental atom.xml & sharded sitemaps")
    parser.add_argument("--audit", action="store_true", help="Run JSON-LD / leak / Atom / sitemap QA gate")
    parser.add_argument("--audit-only", action="store_true", help="Alias for --audit without auto-sync")
    parser.add_argument("--push-websub", action="store_true", help="Publish Atom feed to Google WebSub")
    parser.add_argument("--push-indexnow", action="store_true", help="Submit canonical URLs to IndexNow")
    parser.add_argument("--state-file", type=Path, default=DEFAULT_STATE)
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    if args.audit_only:
        args.audit = True
    if not (args.sync or args.audit or args.push_websub or args.push_indexnow):
        args.sync = True
        args.audit = True

    if args.sync:
        sync_feeds(site_dir=args.site_dir, stamp=args.stamp)

    if args.audit:
        errs = audit_site(args.site_dir)
        if errs:
            print(f"SITE QA FAILED ({len(errs)}):", file=sys.stderr)
            for err in errs:
                print(f"  - {err}", file=sys.stderr)
            return 1
        print(f"SITE QA PASS (0 violations): {args.site_dir}")

    if args.push_websub:
        rc, info = push_websub(
            site_dir=args.site_dir,
            state_file=args.state_file,
            force=args.force,
            dry_run=args.dry_run,
        )
        print(json.dumps(info, ensure_ascii=False, indent=2))
        if rc != 0:
            return rc

    if args.push_indexnow:
        rc, info = push_indexnow(site_dir=args.site_dir, dry_run=args.dry_run)
        print(json.dumps(info, ensure_ascii=False, indent=2))
        if rc != 0:
            return rc

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
