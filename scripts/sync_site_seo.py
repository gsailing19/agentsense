#!/usr/bin/env python3
"""Incremental Atom 1.0 + Sitemap builder, JSON-LD QA gate, and Google WebSub publisher for agentsense.net."""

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
BASE_URL = "https://agentsense.net"
ATOM_NS = {"atom": "http://www.w3.org/2005/Atom"}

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
    "/users/",
    "/volumes/",
    "gh_agent",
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


def sync_feeds(site_dir: Path = DEFAULT_SITE_DIR, stamp: str | None = None) -> list[dict[str, str]]:
    day = stamp or date.today().isoformat()
    atom_path = site_dir / "atom.xml"
    sitemap_path = site_dir / "sitemap.xml"
    prev_map = read_existing_atom_hashes(atom_path)

    pages = [
        ("/", site_dir / "index.html"),
    ]
    benchmarks_html = site_dir / "benchmarks" / "index.html"
    if benchmarks_html.is_file():
        pages.append(("/benchmarks/", benchmarks_html))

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
                "sha256": digest,
                "updated": updated_iso,
                "lastmod": updated_iso[:10],
                "title": title,
                "summary": summary,
            }
        )

    ordered = sorted(records, key=lambda r: (r["updated"], r["url"]), reverse=True)[:30]
    feed_updated = max(r["updated"] for r in ordered)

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

    sitemap_items = "\n".join(
        "  <url>\n"
        f"    <loc>{esc(r['url'])}</loc>\n"
        f"    <lastmod>{esc(r['lastmod'])}</lastmod>\n"
        "  </url>"
        for r in records
    )
    sitemap_xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        f"{sitemap_items}\n"
        "</urlset>\n"
    )
    sitemap_path.write_text(sitemap_xml, encoding="utf-8")
    return records


def audit_site(site_dir: Path = DEFAULT_SITE_DIR) -> list[str]:
    errors: list[str] = []
    for req in ("index.html", "robots.txt", "sitemap.xml", "atom.xml", "_headers"):
        if not (site_dir / req).is_file():
            errors.append(f"Missing required site file: {req}")
    if errors:
        return errors

    for path in sorted(site_dir.rglob("*")):
        if not path.is_file() or path.suffix.lower() not in {".html", ".xml", ".txt", ".svg", ""}:
            continue
        txt = path.read_text(encoding="utf-8", errors="replace")
        low = txt.lower()
        rel = path.relative_to(site_dir)
        for bad in FORBIDDEN_SUBSTRINGS_CI:
            if bad in low:
                errors.append(f"Forbidden token '{bad}' in {rel}")
        if APPLE_DEV_REGEX.search(txt):
            errors.append(f"Forbidden Apple developer summary URL in {rel}")

    index_txt = (site_dir / "index.html").read_text(encoding="utf-8")
    if '<link rel="canonical" href="https://agentsense.net/"' not in index_txt:
        errors.append("index.html missing canonical https://agentsense.net/ link")
    if 'href="https://agentsense.net/atom.xml"' not in index_txt:
        errors.append("index.html missing Atom feed discovery link")

    ld_match = re.search(
        r'<script\s+type="application/ld\+json">\s*(.*?)\s*</script>',
        index_txt,
        re.S | re.I,
    )
    if not ld_match:
        errors.append("index.html missing application/ld+json block")
    else:
        end_bytes = len(index_txt[: ld_match.end()].encode("utf-8"))
        if end_bytes > 8192:
            errors.append(f"index.html JSON-LD ends at byte {end_bytes} (> 8192 byte head budget)")
        try:
            ld = json.loads(ld_match.group(1))
            graph = ld.get("@graph") or []
            by_id = {n.get("@id"): n for n in graph if isinstance(n, dict) and n.get("@id")}
            org = by_id.get("https://paretoarc.com/#org")
            founder = by_id.get("https://paretoarc.com/#founder")
            if not org or not founder:
                errors.append("JSON-LD missing canonical https://paretoarc.com/#org or #founder")
            elif org.get("sameAs") != CANONICAL_SAME_AS:
                errors.append(f"JSON-LD sameAs drifted from DISTRO.md: {org.get('sameAs')}")
        except json.JSONDecodeError as exc:
            errors.append(f"Invalid JSON-LD in index.html: {exc}")

    headers_txt = (site_dir / "_headers").read_text(encoding="utf-8")
    if "Content-Signal:" not in headers_txt:
        errors.append("_headers missing Content-Signal directive")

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
    atom_path = site_dir / "atom.xml"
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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Sync & verify agentsense.net feeds, JSON-LD, and WebSub.")
    parser.add_argument("--site-dir", type=Path, default=DEFAULT_SITE_DIR)
    parser.add_argument("--stamp", type=str, default=None, help="Optional YYYY-MM-DD date override")
    parser.add_argument("--sync", action="store_true", help="Regenerate incremental atom.xml & sitemap.xml")
    parser.add_argument("--audit", action="store_true", help="Run JSON-LD / leak / Atom QA gate")
    parser.add_argument("--push-websub", action="store_true", help="Publish Atom feed to Google WebSub")
    parser.add_argument("--state-file", type=Path, default=DEFAULT_STATE)
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    if not (args.sync or args.audit or args.push_websub):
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
        return rc

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
