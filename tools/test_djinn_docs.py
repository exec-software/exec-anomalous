# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Build and inspect small, offline examples of the Anomalous manual."""

import contextlib
from html.parser import HTMLParser
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from urllib.parse import unquote, urlsplit

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / ".execute/djinn/code/scripts"))
import anomalous_docs as docs


class references(HTMLParser):
    def __init__(self):
        super().__init__()
        self.entries = []
        self.ids = set()

    def handle_starttag(self, tag, attributes):
        for key, value in attributes:
            if key in ("src", "href"):
                self.entries.append(urlsplit(value))
            elif key == "id":
                self.ids.add(value)


class documentation_tests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="djinn manual ")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.site = self.root / docs.site
        self.write(
            "readme.md",
            """# Anomalous

[Build](docs/development-guide.md#boot) · [Specifications](specs/) · [Sources](kernel/src/lib.rs)

[![Lambda](assets/screen%20shot.png)](assets/screen%20shot.png)
""",
        )
        self.write("assets/screen shot.png", "screenshot")
        self.write(
            "docs/development-guide.md", "# Development\n\n## Boot\n\n~~~sh\n./djinn build\n~~~\n"
        )
        self.write("docs/adr/README.md", "# Decisions\n\n[Record](0001-detail.md)\n")
        self.write("docs/adr/0001-detail.md", "# ADR 0001\n\n[Home](../../readme.md)\n")
        self.write("specs/README.md", "# Specifications\n\n[Link](system/boot.md)\n")
        self.write(
            "specs/system/boot.md",
            "# Boot\n\n| Term | Value |\n| --- | --- |\n| Name | Threshold |\n",
        )
        self.write("oculus/README.md", "# Oculus\n")
        self.write("eidolon/README.md", "# Eidolon\n")
        self.write("Cargo.toml", '[workspace]\nmembers = ["kernel"]\n')
        self.write(
            "kernel/Cargo.toml", '[package]\nname = "kernel"\ndescription = "Boot & isolation"\n'
        )
        self.write("kernel/src/lib.rs", "//! A fixture\n")

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def invoke(self, *args):
        self.log = io.StringIO()
        with contextlib.redirect_stdout(self.log), contextlib.redirect_stderr(self.log):
            return docs.run(self.root, list(args))

    def test_two_records_cannot_claim_one_decision_number(self):
        # Three renumberings have been needed because concurrent branches each
        # took the next number they could see. The directory is the authority.
        with tempfile.TemporaryDirectory() as directory:
            tree = Path(directory)
            adr = tree / "docs/adr"
            adr.mkdir(parents=True)
            (adr / "0240-first-decision.md").write_text("# ADR 0240\n")
            docs.decision_numbers(tree)
            (adr / "0240-a-second-decision.md").write_text("# ADR 0240\n")
            with self.assertRaisesRegex(ValueError, "decision 0240 names two records"):
                docs.decision_numbers(tree)

    def test_decision_numbers_ignores_unnumbered_and_absent_directories(self):
        with tempfile.TemporaryDirectory() as directory:
            tree = Path(directory)
            docs.decision_numbers(tree)
            adr = tree / "docs/adr"
            adr.mkdir(parents=True)
            (adr / "README.md").write_text("index\n")
            (adr / "notes.md").write_text("not a record\n")
            docs.decision_numbers(tree)

    def test_cross_repository_docs_resolve_only_when_mounted(self):
        url = docs.repository + "-grimoire-eidolon/blob/main/docs/source-unit.md"
        self.write("readme.md", f"# System\n\n[Codec]({url}#format)\n")
        self.assertEqual(self.invoke(), 0, self.log.getvalue())
        self.assertIn(f'href="{url}#format"', (self.site / "index.html").read_text())
        self.write(
            "eidolon/docs/source-unit.md",
            f"# Format\n\n[System]({docs.repository}/blob/main/readme.md)\n",
        )
        self.assertEqual(self.invoke(), 0, self.log.getvalue())
        self.assertIn(
            'href="eidolon/docs/source-unit.html#format"', (self.site / "index.html").read_text()
        )
        self.assertIn(
            'href="../../index.html"', (self.site / "eidolon/docs/source-unit.html").read_text()
        )
        self.assertEqual(
            docs.remote("oculus/src/hello.mat"),
            docs.repository + "-grimoire-oculus/blob/main/src/hello.mat",
        )

    def test_public_unit_manual_and_rust_links_use_the_owning_repository(self):
        unit = "vessels/atoma"
        remote = docs.repository + "-vessels-atoma"
        self.write(
            "readme.md",
            f"# System\n\n[Unit]({remote}) [Guide]({remote}/blob/main/docs/guide.md#usage) "
            f"[Local]({unit}/readme.md)\n",
        )
        self.write(f"{unit}/README.md", "# Unit\n\n![Logo](badge.svg)\n")
        self.write(f"{unit}/badge.svg", "<svg/>")
        self.write(f"{unit}/docs/guide.md", "# Usage\n")
        self.write("grimoire/matrix/readme.md", "# Private unit\n")
        self.write("Cargo.toml", f'[workspace]\nmembers = ["{unit}"]\n')
        self.write(f"{unit}/Cargo.toml", '[package]\nname = "example"\n')
        self.write(f"{unit}/src/lib.rs", "//! Example\n")
        self.assertEqual(self.invoke(), 0, self.log.getvalue())
        home = (self.site / "index.html").read_text()
        self.assertEqual(home.count(f'href="{unit}/index.html"'), 2)
        self.assertIn(f'href="{unit}/docs/guide.html#usage"', home)
        self.assertIn(f"{remote}/blob/main/src/lib.rs", (self.site / "api/index.html").read_text())
        self.assertEqual((self.site / "media" / unit / "badge.svg").read_text(), "<svg/>")
        self.assertFalse((self.site / "grimoire/matrix/index.html").exists())
        self.assertEqual(
            docs.remote("vessels/atoma-other/file.ny"),
            docs.repository + "/blob/main/vessels/atoma-other/file.ny",
        )

    def test_missing_workspace_unit_explains_how_to_initialize_it(self):
        self.write("Cargo.toml", '[workspace]\nmembers = ["oculus"]\n')
        self.assertEqual(self.invoke(), 1)
        self.assertIn("./setup.sh", self.log.getvalue())

    def test_local_navigation_images_search_and_rust_source_index(self):
        self.assertEqual(self.invoke(), 0, self.log.getvalue())
        self.assertEqual(self.invoke("check"), 0, self.log.getvalue())
        home = (self.site / "index.html").read_text()
        self.assertIn('href="development-guide.html#boot"', home)
        self.assertIn('href="specs/index.html"', home)
        self.assertIn('src="media/assets/screen%20shot.png"', home)
        self.assertEqual((self.site / "media/assets/screen shot.png").read_text(), "screenshot")
        self.assertIn("<table>", (self.site / "specs/system/boot.html").read_text())
        self.assertIn("<pre><code", (self.site / "development-guide.html").read_text())
        api = (self.site / "api/index.html").read_text()
        self.assertIn("Boot &amp; isolation", api)
        self.assertIn(docs.repository + "/blob/main/kernel/src/lib.rs", api)
        data = (self.site / "assets/search-index.js").read_text()
        entries = json.loads(data.removeprefix("const entries = ").removesuffix(";\n"))
        index = {name: text for name, _, _, text in entries}
        self.assertIn("Threshold", index["specs/system/boot.html"])
        for name in (
            "adr/0001-detail.html",
            "oculus/index.html",
            "eidolon/index.html",
            "api/index.html",
        ):
            self.assertIn(name, index)
        parsed = {}
        for path in self.site.rglob("*.html"):
            page = references()
            page.feed(path.read_text())
            parsed[path] = page
        for path, page in parsed.items():
            for link in page.entries:
                if link.scheme:
                    continue
                target = (path.parent / unquote(link.path)).resolve() if link.path else path
                self.assertTrue(target.is_relative_to(self.site) and target.is_file(), link)
                if link.fragment:
                    self.assertIn(unquote(link.fragment), parsed[target].ids, link)

    def test_check_detects_modified_missing_and_stale_files_without_repairing_them(self):
        self.assertEqual(self.invoke("check"), 1)
        self.assertFalse(self.site.exists())
        self.assertEqual(self.invoke("build"), 0)
        for name in ("index.html", "assets/search.js", "media/assets/screen shot.png"):
            with self.subTest(name=name):
                path = self.site / name
                data = path.read_bytes()
                path.write_bytes(b"changed")
                self.assertEqual(self.invoke("check"), 1)
                self.assertEqual(path.read_bytes(), b"changed")
                path.unlink()
                self.assertEqual(self.invoke("check"), 1)
                path.write_bytes(data)
        (self.site / "obsolete.html").touch()
        self.assertEqual(self.invoke("check"), 1)
        self.assertEqual(self.invoke("build"), 0)
        self.assertFalse((self.site / "obsolete.html").exists())
        self.write("docs/development-guide.md", "# Updated\n")
        self.assertEqual(self.invoke("check"), 1)

    def test_unsafe_markup_and_remote_images_are_inert(self):
        self.write(
            "readme.md",
            """# Safe manual

<script>alert(123)</script>

[Bad](javascript:alert(1)) ![Remote](https://invalid.example/image.png)
""",
        )
        self.assertEqual(self.invoke("build"), 0)
        page = (self.site / "index.html").read_text()
        self.assertNotIn("<script>alert", page)
        self.assertNotIn('href="javascript:', page)
        self.assertNotIn('src="https:', page)

    def test_invalid_arguments_missing_assets_and_linked_paths_fail_safely(self):
        self.assertEqual(self.invoke("build", "elsewhere"), 2)
        self.assertFalse(self.site.exists())
        self.assertEqual(self.invoke("build"), 0)
        old = (self.site / "index.html").read_bytes()
        asset = self.root / "assets/screen shot.png"
        asset.unlink()
        self.assertEqual(self.invoke("build"), 1)
        asset.symlink_to(self.root / "readme.md")
        self.assertEqual(self.invoke("build"), 1)
        self.assertEqual((self.site / "index.html").read_bytes(), old)
        self.write("readme.md", "# Unsafe\n\n![Image](../private.png)\n")
        self.assertEqual(self.invoke("build"), 1)

    def test_output_symlink_cannot_redirect_a_build(self):
        self.site.parent.mkdir(parents=True)
        self.site.symlink_to(self.root, target_is_directory=True)
        self.assertEqual(self.invoke("build"), 1)
        self.assertEqual(self.invoke("check"), 1)
        self.assertFalse((self.root / "index.html").exists())


if __name__ == "__main__":
    unittest.main()
