#!/usr/bin/env python3
"""Unit tests for agentsense.net JSON-LD alignment, incremental Atom feed, and WebSub push."""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path
import sys

SCRIPTS_DIR = Path(__file__).resolve().parent
ROOT = SCRIPTS_DIR.parent
sys.path.insert(0, str(SCRIPTS_DIR))

import sync_site_seo  # noqa: E402


class TestAgentSenseSiteSeo(unittest.TestCase):
    def test_live_site_dir_passes_audit_and_incremental_atom_is_idempotent(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            site_copy = Path(tmp) / "site"
            shutil.copytree(ROOT / "site", site_copy)

            sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-17")
            self.assertEqual(sync_site_seo.audit_site(site_copy), [])
            atom_first = (site_copy / "atom.xml").read_text(encoding="utf-8")

            # Re-running on a later date without modifying <main> MUST preserve timestamps
            sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-25")
            atom_second = (site_copy / "atom.xml").read_text(encoding="utf-8")
            self.assertEqual(atom_first, atom_second)

            # Modifying <main> advances timestamp to new stamp
            idx = site_copy / "index.html"
            idx.write_text(
                idx.read_text(encoding="utf-8").replace("macOS 12+", "macOS 12.0+"),
                encoding="utf-8",
            )
            sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-25")
            atom_third = (site_copy / "atom.xml").read_text(encoding="utf-8")
            self.assertIn("2026-12-25T00:00:00Z", atom_third)

    def test_audit_rejects_probe_and_apple_developer_leak(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            site_copy = Path(tmp) / "site"
            shutil.copytree(ROOT / "site", site_copy)
            sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-17")
            idx = site_copy / "index.html"
            idx.write_text(
                idx.read_text(encoding="utf-8")
                + "\n<!-- https://fior.paretoarc.com https://apps.apple.com/tw/developer/id999 -->\n",
                encoding="utf-8",
            )
            errs = sync_site_seo.audit_site(site_copy)
            self.assertTrue(any("fior.paretoarc.com" in e for e in errs), errs)
            self.assertTrue(any("developer" in e.lower() for e in errs), errs)

    def test_websub_dry_run_and_state_diff(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            site_copy = Path(tmp) / "site"
            state_path = Path(tmp) / "state.json"
            shutil.copytree(ROOT / "site", site_copy)
            sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-17")

            rc, info = sync_site_seo.push_websub(
                site_dir=site_copy,
                state_file=state_path,
                dry_run=True,
            )
            self.assertEqual(rc, 0)
            self.assertEqual(info["hub"], "https://pubsubhubbub.appspot.com/")
            self.assertEqual(info["hub.url"], "https://agentsense.net/atom.xml")
            self.assertEqual(info["changed_count"], 30)

    def test_sharded_sitemaps_have_exact_53_url_parity(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            site_copy = Path(tmp) / "site"
            shutil.copytree(ROOT / "site", site_copy)
            records = sync_site_seo.sync_feeds(site_dir=site_copy, stamp="2026-12-17")
            self.assertEqual(len(records), 53)
            self.assertEqual(len(sync_site_seo.discover_pages(site_copy)), 53)
            self.assertEqual(sync_site_seo.audit_site(site_copy), [])
            core = sync_site_seo._sitemap_locs(site_copy / "sitemap-core.xml")
            bench = sync_site_seo._sitemap_locs(site_copy / "sitemap-benchmarks.xml")
            all_locs = sync_site_seo._sitemap_locs(site_copy / "sitemap.xml")
            self.assertEqual(len(core), 3)
            self.assertEqual(len(bench), 50)
            self.assertEqual(len(all_locs), 53)
            self.assertEqual(len(set(all_locs)), 53)
            self.assertEqual(set(core) | set(bench), set(all_locs))
            self.assertIn("https://agentsense.net/privacy/", core)
            self.assertIn("https://agentsense.net/privacy/", all_locs)
            robots = (site_copy / "robots.txt").read_text(encoding="utf-8")
            self.assertIn("Sitemap: https://agentsense.net/sitemap-index.xml", robots)
            self.assertIn("Sitemap: https://agentsense.net/sitemap.xml", robots)
            key_bytes = (site_copy / f"{sync_site_seo.INDEXNOW_KEY}.txt").read_bytes()
            self.assertEqual(key_bytes, sync_site_seo.INDEXNOW_KEY.encode("ascii"))
            self.assertEqual(len(key_bytes), 32)

    def test_indexnow_dry_run_lists_all_canonical_urls(self) -> None:
        rc, info = sync_site_seo.push_indexnow(dry_run=True)
        self.assertEqual(rc, 0)
        self.assertTrue(info["dry_run"])
        self.assertEqual(info["host"], "agentsense.net")
        self.assertEqual(info["key"], sync_site_seo.INDEXNOW_KEY)
        self.assertEqual(info["key_location"], f"https://agentsense.net/{sync_site_seo.INDEXNOW_KEY}.txt")
        self.assertEqual(info["url_count"], 53)
        self.assertEqual(len(info["urls"]), 53)
        self.assertIn("https://agentsense.net/", info["urls"])
        self.assertIn("https://agentsense.net/benchmarks/", info["urls"])
        self.assertIn("https://agentsense.net/privacy/", info["urls"])
        self.assertEqual(sum(1 for u in info["urls"] if "/benchmarks/mcp/" in u), 50)


if __name__ == "__main__":
    unittest.main()
