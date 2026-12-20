#!/usr/bin/env python3
"""Unit tests for the offline MCP Context-Tax Observatory, rendered site, badges and SEO audit."""

from __future__ import annotations

import html
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent
ROOT = SCRIPTS_DIR.parent
sys.path.insert(0, str(SCRIPTS_DIR))

import build_mcp_observatory as obs  # noqa: E402
import sync_site_seo  # noqa: E402


class TestMcpObservatory(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.dataset = json.loads(obs.DATA_PATH.read_text(encoding="utf-8"))
        cls.servers = cls.dataset["servers"]

    def test_offline_deterministic_build_into_temp_dir_and_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            tmp_site = tmp_path / "site"
            tmp_site.mkdir()
            # Default (non-harvest) mode must not need tmp/mcp_harvest at all.
            with mock.patch.object(obs, "DEFAULT_HARVEST_DIR", tmp_path / "missing_harvest"):
                rc = obs.main(["--site-dir", str(tmp_site)])
            self.assertEqual(rc, 0)
            self.assertEqual(len(list((tmp_site / "benchmarks" / "mcp").glob("*/index.html"))), 50)
            self.assertEqual(len(list((tmp_site / "badges").glob("*.svg"))), 50)
            for rel in (
                "benchmarks/index.html",
                "benchmarks/benchmarks.css",
                "benchmarks/benchmarks.js",
                "llms.txt",
                "robots.txt",
                "atom.xml",
                "sitemap.xml",
                "sitemap-index.xml",
                "sitemap-core.xml",
                "sitemap-benchmarks.xml",
                f"{obs.INDEXNOW_KEY}.txt",
            ):
                self.assertTrue((tmp_site / rel).is_file(), rel)
            first = (tmp_site / "benchmarks" / "index.html").read_bytes()
            # Re-rendering is byte-identical.
            with mock.patch.object(obs, "DEFAULT_HARVEST_DIR", tmp_path / "missing_harvest"):
                rc = obs.main(["--site-dir", str(tmp_site)])
            self.assertEqual(rc, 0)
            self.assertEqual(first, (tmp_site / "benchmarks" / "index.html").read_bytes())

        # The live --check mode must pass without mutating the repository site.
        before = (ROOT / "site" / "benchmarks" / "index.html").read_bytes()
        proc = subprocess.run(
            [sys.executable, "-W", "error", str(SCRIPTS_DIR / "build_mcp_observatory.py"), "--check"],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr + proc.stdout)
        self.assertEqual(before, (ROOT / "site" / "benchmarks" / "index.html").read_bytes())

    def test_dataset_ssot_invariants_and_rendered_parity(self) -> None:
        self.assertEqual(self.dataset["server_count"], 50)
        self.assertEqual(len(self.servers), 50)
        self.assertEqual(len({s["slug"] for s in self.servers}), 50)
        self.assertEqual(len({s["registry_name"] for s in self.servers}), 50)
        total_tools = 0
        total_cold = 0
        registry_re = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._-]*$")
        for idx, srv in enumerate(self.servers, 1):
            self.assertEqual(srv["rank"], idx)
            self.assertRegex(srv["registry_name"], registry_re)
            self.assertTrue(str(srv["npm_version"]).strip())
            self.assertRegex(srv["tarball_sha256"], r"^[0-9a-f]{64}$")
            self.assertTrue(srv["npm_identifier"])
            self.assertGreaterEqual(int(srv.get("weekly_downloads") or 0), 0)
            self.assertGreaterEqual(len(srv["tools"]), 1)
            for tool in srv["tools"]:
                self.assertTrue(re.fullmatch(r"[A-Za-z0-9_.:\-_]{2,64}", tool["name"]), tool["name"])
                self.assertLessEqual(len(tool["description"]), 180)
                self.assertTrue(tool["description"])
                self.assertGreaterEqual(tool["param_count"], 0)
                self.assertGreaterEqual(tool["required_count"], 0)
                self.assertLessEqual(tool["required_count"], tool["param_count"])
                self.assertGreaterEqual(tool["schema_depth"], 1)
                self.assertGreaterEqual(tool["enum_values_count"], 0)
                self.assertGreaterEqual(tool["description_tokens"], 0)
                self.assertGreaterEqual(tool["schema_tokens"], 0)
                self.assertEqual(
                    tool["total_tokens"],
                    obs.TOOL_ENVELOPE_OVERHEAD + tool["description_tokens"] + tool["schema_tokens"],
                )
                self.assertEqual(tool["description_tokens"], obs.estimate_tokens(tool["description"]))
            m = srv["metrics"]
            self.assertEqual(m["tool_count"], len(srv["tools"]))
            self.assertEqual(
                m["cold_start_tokens"],
                obs.SERVER_HEADER_OVERHEAD + sum(t["total_tokens"] for t in srv["tools"]),
            )
            self.assertEqual(m["tokens_100_turns"], m["cold_start_tokens"] * 100)
            self.assertEqual(m["pct_128k_window"], round(100.0 * m["cold_start_tokens"] / 128000.0, 2))
            self.assertEqual(m["grade"], obs.grade_for_tokens(m["cold_start_tokens"])["grade"])
            self.assertEqual(m["max_schema_depth"], max(t["schema_depth"] for t in srv["tools"]))
            self.assertEqual(m["avg_tokens_per_tool"], round(m["cold_start_tokens"] / len(srv["tools"])))
            self.assertEqual(
                m["cost_100_turns_standard_usd"],
                round(m["tokens_100_turns"] * 3.00 / 1_000_000, 4),
            )
            self.assertEqual(
                m["cost_100_turns_flagship_usd"],
                round(m["tokens_100_turns"] * 5.00 / 1_000_000, 4),
            )
            self.assertEqual(
                m["cost_100_turns_cached_usd"],
                round(m["tokens_100_turns"] * 0.30 / 1_000_000, 4),
            )
            self.assertEqual(
                m["monthly_20_sessions_standard_usd"],
                round(m["cost_100_turns_standard_usd"] * 20, 2),
            )
            # Tailored ELI5 advice references actual stats and heaviest tool.
            top = max(srv["tools"], key=lambda t: t["total_tokens"])
            joined_en = " ".join(srv["eli5_en"].values())
            joined_zh = " ".join(srv["eli5_zh"].values())
            self.assertIn(obs.fmt_int(m["cold_start_tokens"]), joined_en)
            self.assertIn(obs.fmt_int(m["tokens_100_turns"]), joined_en)
            self.assertIn(top["name"], joined_en)
            self.assertIn(top["name"], joined_zh)
            total_tools += m["tool_count"]
            total_cold += m["cold_start_tokens"]

        summary = self.dataset["summary"]
        self.assertEqual(summary["total_tools"], total_tools)
        self.assertEqual(summary["combined_cold_start_tokens"], total_cold)
        self.assertEqual(summary["median_cold_start_tokens"], obs.median_int([s["metrics"]["cold_start_tokens"] for s in self.servers]))
        self.assertEqual(summary["max_cold_start_tokens"], max(s["metrics"]["cold_start_tokens"] for s in self.servers))

        index_html = (ROOT / "site" / "benchmarks" / "index.html").read_text(encoding="utf-8")
        self.assertEqual(len(re.findall(r'<tr data-rank="\d+"', index_html)), 50)
        self.assertIn(obs.fmt_int(summary["total_tools"]), index_html)
        self.assertIn(obs.fmt_int(summary["median_cold_start_tokens"]), index_html)
        self.assertIn(obs.fmt_int(summary["combined_cold_start_tokens"]), index_html)
        for srv in self.servers:
            slug = srv["slug"]
            m = srv["metrics"]
            self.assertIn(f'href="/benchmarks/mcp/{slug}/"', index_html)
            detail = (ROOT / "site" / "benchmarks" / "mcp" / slug / "index.html").read_text(encoding="utf-8")
            capsule_match = re.search(r'<div class="answer-capsule"><p>(.*?)</p></div>', detail, re.S)
            self.assertIsNotNone(capsule_match, slug)
            capsule = html.unescape(capsule_match.group(1))
            self.assertIn(srv["title"], capsule)
            self.assertIn(srv["registry_name"], capsule)
            self.assertIn(srv["npm_version"], capsule)
            self.assertIn(srv["tarball_sha256"][:8], capsule)
            self.assertIn(obs.fmt_int(m["cold_start_tokens"]), capsule)
            self.assertIn(f"Grade {m['grade']}", capsule)
            self.assertIn(f"{m['schema_bloat_pct']}% schema bloat", capsule)
            self.assertIn(obs.fmt_int(m["tokens_100_turns"]), capsule)
            self.assertIn(f"/badges/{slug}.svg", detail)
            self.assertIn(srv["tarball_sha256"], detail)
            badge = (ROOT / "site" / "badges" / f"{slug}.svg").read_text(encoding="utf-8")
            value = f"{obs.fmt_int(m['cold_start_tokens'])} tok · Grade {m['grade']}"
            self.assertIn(value, html.unescape(badge))
            self.assertIn("context tax", badge)

    def test_capsules_jsonld_badges_and_audit_pass(self) -> None:
        pages = [
            ROOT / "site" / "index.html",
            ROOT / "site" / "benchmarks" / "index.html",
            ROOT / "site" / "privacy" / "index.html",
        ]
        pages += sorted((ROOT / "site" / "benchmarks" / "mcp").glob("*/index.html"))
        self.assertEqual(len(pages), 53)
        for page in pages:
            text = page.read_text(encoding="utf-8")
            self.assertEqual(len(re.findall(r"<h1\b", text, re.I)), 1, str(page))
            ld = re.search(r'<script type="application/ld\+json">(.*?)</script>', text, re.S)
            self.assertIsNotNone(ld, str(page))
            end_bytes = len(text[: ld.end()].encode("utf-8"))
            self.assertLess(end_bytes, 8192, str(page))
            data = json.loads(ld.group(1))
            by_id = {n.get("@id"): n for n in data.get("@graph", [])}
            self.assertIn("https://paretoarc.com/#org", by_id)
            self.assertIn("https://paretoarc.com/#founder", by_id)
            self.assertEqual(by_id["https://paretoarc.com/#org"]["sameAs"], sync_site_seo.CANONICAL_SAME_AS)
            if "benchmarks" in page.as_posix():
                cap = re.search(r'<div class="answer-capsule">(.*?)</div>', text, re.S)
                self.assertIsNotNone(cap, str(page))
                words = len(re.sub(r"<[^>]+>", " ", html.unescape(cap.group(1))).split())
                self.assertGreaterEqual(words, 45, f"{page}: {words}")
                self.assertLessEqual(words, 75, f"{page}: {words}")
                self.assertTrue(48 <= words <= 72, f"{page}: {words}")
        badges = sorted((ROOT / "site" / "badges").glob("*.svg"))
        self.assertEqual(len(badges), 50)
        for badge in badges:
            txt = badge.read_text(encoding="utf-8")
            root = ET.fromstring(txt)
            self.assertTrue(root.tag.endswith("svg"))
            self.assertNotIn("<script", txt.lower())
            self.assertIn('role="img"', txt)
            self.assertIn("<title>", txt)
        self.assertEqual(sync_site_seo.audit_site(ROOT / "site"), [])

    def test_zero_local_paths_or_private_leaks(self) -> None:
        forbidden = [
            "/users/",
            "/volumes/",
            Path.home().name.lower(),
            "tmp/mcp_harvest",
            "bundle_relpath",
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
        ]
        scanned = 0
        for root_dir in (ROOT / "data" / "mcp-observatory", ROOT / "site"):
            for path in sorted(root_dir.rglob("*")):
                if not path.is_file():
                    continue
                if path.suffix.lower() not in {".json", ".html", ".xml", ".txt", ".svg", ".css", ".js", ""}:
                    continue
                text = path.read_text(encoding="utf-8", errors="replace")
                low = text.lower()
                for token in forbidden:
                    self.assertNotIn(token, low, f"{token} leaked in {path}")
                scanned += 1
        self.assertGreater(scanned, 100)


if __name__ == "__main__":
    unittest.main()
