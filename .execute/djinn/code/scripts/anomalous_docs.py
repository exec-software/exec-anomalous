# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Build the local Anomalous manual. No compiler, server or network required."""

from __future__ import annotations

from collections import defaultdict
from html import escape, unescape
import json
from pathlib import Path
import posixpath
import re
import sys
import tempfile
import tomllib
from urllib.parse import quote, unquote, urlsplit

# Djinn runs in isolated Python mode. Use the same repository map as setup.
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools"))
from source_units import UNITS, mountable, unit_url


site = Path(".execute/djinn-void/doc/v1")
repository = "https://github.com/exec-software/exec-anomalous"
repositories = {name: unit_url(name).removesuffix(".git") for name in UNITS}
navigation = {
    "Start here": {
        "index.html": "Overview",
        "development-guide.html": "Development guide",
        "djinn.html": "Djinn commands",
        "contents.html": "All pages",
    },
    "System": {
        "specs/index.html": "Specifications",
        "adr/index.html": "Decisions",
        "api/index.html": "Rust workspace",
        "nomenclature.html": "Glossary",
        "roadmap.html": "Roadmap",
        "threat-model.html": "Threat model",
    },
    "Components": {
        "source-units.html": "Source units",
        "oculus/index.html": "Oculus",
        "eidolon/index.html": "Eidolon",
        "tools/android-ndk/index.html": "Android NDK",
        "tools/windows-x64/index.html": "Windows x64",
        "optional-runtime.html": "SDK setup",
    },
    "Project": {"CONTRIBUTING.html": "Contributing", "SECURITY.html": "Security"},
}


def local(root: Path, name: str) -> Path:
    """Neither source selection nor generated output may traverse a symlink."""
    path = root / name
    if not path.is_relative_to(root) or ".." in path.parts or path.resolve() != path:
        raise ValueError(f"unsafe documentation path: {name}")
    return path


def sources(root: Path) -> dict[str, str]:
    files = {"readme.md": "index.html"}
    patterns = [
        "VISION.md",
        "CONTRIBUTING.md",
        "CONTRIBUTORS.md",
        "AUTHORS.md",
        "SECURITY.md",
        "docs/**/*.md",
        "specs/**/*.md",
    ]
    for unit in UNITS:
        if mountable(unit):
            patterns.extend((f"{unit}/*.md", f"{unit}/docs/**/*.md"))
    for pattern in patterns:
        for path in sorted(root.glob(pattern)):
            name = path.relative_to(root).as_posix()
            out = Path(name.removeprefix("docs/"))
            out = (
                out.with_name("index.html")
                if out.name.lower() == "readme.md"
                else out.with_suffix(".html")
            )
            if out.as_posix() in files.values() or out.as_posix() in (
                "contents.html",
                "api/index.html",
            ):
                raise ValueError(f"documentation output collision: {name}")
            files[name] = out.as_posix()
    return files


def remote(name: str, directory: bool = False) -> str:
    base = repository
    for prefix, url in repositories.items():
        if name == prefix or name.startswith(prefix + "/"):
            base = url
            name = name[len(prefix) :].lstrip("/")
            break
    if not name or name == ".":
        return base
    return f"{base}/{'tree' if directory else 'blob'}/main/{quote(name)}"


def relative(page: str, path: str) -> str:
    return quote(posixpath.relpath(path, posixpath.dirname(page) or "."))


class links:
    """Handle Markdown links as parsed elements, including linked screenshots."""

    def __init__(self, root, pages, output):
        self.root = root
        self.pages = pages
        self.output = output
        self.dirs = {
            posixpath.dirname(p): p for p in pages if posixpath.basename(p).lower() == "readme.md"
        }
        self.repositories = {"": repository, **repositories}

    def page(self, name: str) -> str:
        # Units can keep an existing README.md or use the kit's readme.md.
        if posixpath.basename(name).lower() == "readme.md":
            return self.dirs.get(posixpath.dirname(name), name)
        return self.dirs.get(name, name)

    def destination(self, value: str, image: bool) -> str | None:
        url = urlsplit(value)
        if url.scheme or url.netloc:
            # Public Markdown can link across repositories. Prefer a local
            # page only when it exists in this checkout's generated manual.
            if not image and not url.query:
                path = value.split("#", 1)[0].rstrip("/")
                for unit, base in self.repositories.items():
                    if path == base:
                        name = "readme.md"
                    elif path.startswith(base + "/blob/main/"):
                        name = unquote(path.removeprefix(base + "/blob/main/"))
                    else:
                        continue
                    target = self.page(posixpath.join(unit, name))
                    if target in self.pages:
                        fragment = "#" + quote(unquote(url.fragment)) if url.fragment else ""
                        return relative(self.pages[self.source], self.pages[target]) + fragment
            return value if not image and url.scheme in ("https", "http", "mailto") else None
        if not url.path:
            return None if image else value
        source = posixpath.dirname(self.source)
        name = posixpath.normpath(posixpath.join(source, unquote(url.path)))
        if name == ".." or name.startswith(("../", "/")) or "\\" in name:
            raise ValueError(f"{self.source} links outside the repository")
        page = self.pages[self.source]
        fragment = "#" + quote(unquote(url.fragment)) if url.fragment else ""
        suffix = Path(name).suffix.lower()
        if suffix in (".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg"):
            if name.split("/")[0] not in {"assets", "docs", "specs", "tools"} and not any(
                mountable(unit) and name.startswith(unit + "/") for unit in UNITS
            ):
                raise ValueError(f"image outside documentation sources: {name}")
            dest = "media/" + name
            if dest not in self.output:
                self.output[dest] = local(self.root, name).read_bytes()
            return relative(page, dest) + fragment
        if image:
            raise ValueError(f"unsupported image in {self.source}: {name}")
        if name == "docs":
            return relative(page, "contents.html")
        target = self.page(name)
        if target in self.pages:
            return relative(page, self.pages[target]) + fragment
        directory = url.path.endswith("/") or (self.root / name).is_dir()
        return remote(name, directory) + fragment

    def run(self, tree):
        self.headings = []
        for node in tree.iter():
            if node.tag in ("h1", "h2") and "id" in node.attrib:
                self.headings.append((node.tag, node.get("id"), unescape("".join(node.itertext()))))
            key = {"a": "href", "img": "src"}.get(node.tag)
            if key and key in node.attrib:
                target = self.destination(node.attrib.pop(key), node.tag == "img")
                if target is not None:
                    node.set(key, target)
        return tree


def rust_sources(root: Path) -> str:
    """Read manifests directly so even freestanding packages need no host build."""
    cargo = local(root, "Cargo.toml")
    if not cargo.is_file():
        return ""
    members = tomllib.loads(cargo.read_text("utf-8")).get("workspace", {}).get("members", [])
    rows = []
    for member in sorted(members):
        manifest = local(root, member + "/Cargo.toml")
        if member in UNITS and not manifest.is_file():
            raise ValueError(
                f"missing {member}/Cargo.toml. Run ./setup.sh before building the manual"
            )
        package = tomllib.loads(manifest.read_text("utf-8"))
        meta = package["package"]
        entry = package.get("lib", {}).get("path", "src/lib.rs")
        if not local(root, f"{member}/{entry}").is_file():
            entry = "src/main.rs"
        target = f"{member}/{entry}"
        href = remote(target) if local(root, target).is_file() else remote(member, True)
        rows.append(
            f'<tr><td><a href="{href}">{escape(meta["name"])}</a></td>'
            f"<td>{escape(meta.get('description', member))}</td></tr>"
        )
    if not rows:
        return ""
    return (
        "<h1>Rust workspace</h1><p>Open a package on GitHub to inspect its entry point, "
        "public types and module declarations. These links follow the main branch.</p>"
        "<table><thead><tr><th>Package</th><th>Purpose or location</th></tr></thead><tbody>"
        + "".join(rows)
        + "</tbody></table>"
    )


def section(path):
    return {
        "adr": "Architecture decisions",
        "specs": "Specifications",
        "api": "Rust workspace",
        "oculus": "Oculus",
        "eidolon": "Eidolon",
        "tools": "Tools",
        "crates": "Libraries",
        "vessels": "Vessels",
        "vesper": "Drivers",
        "assets": "Assets",
    }.get(path.split("/")[0], "Project")


def layout(path, title, body, headings, source, pages):
    base = "../" * path.count("/")
    nav = []
    for group, items in navigation.items():
        anchors = []
        for dest, name in items.items():
            if dest in pages:
                current = ' aria-current="page"' if path == dest else ""
                anchors.append(f'<a href="{base}{dest}"{current}>{name}</a>')
        if anchors:
            nav.append(f"<strong>{group}</strong>" + "".join(anchors))
    contents = "".join(
        f'<a href="#{quote(anchor)}">{escape(label)}</a>'
        for kind, anchor, label in headings
        if kind == "h2"
    )
    source_link = f'<a href="{remote(source)}">View source ↗</a>' if source else ""
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; base-uri 'none'">
<title>{escape(title)} · Anomalous documentation</title>
<link rel="stylesheet" href="{base}assets/site.css">
<script src="{base}assets/search-index.js" defer></script><script src="{base}assets/search.js" defer></script></head>
<body data-root="{base}"><a class="skip" href="#article">Skip to content</a>
<header><div><a class="brand" href="{base}index.html">Anomalous <span>Docs · v1</span></a>
<div role="search"><input id="search" type="search" placeholder="Search documentation    /" aria-label="Search documentation" autocomplete="off" aria-controls="results">
<div id="results" aria-live="polite" hidden></div></div></div></header>
<div class="grid"><nav aria-label="Documentation">{"".join(nav)}</nav>
<main id="article"><div class="meta"><span>{section(path)}</span>{source_link}</div>
<article>{body}</article><footer><a href="{base}contents.html">Browse all pages</a><a href="{repository}">GitHub ↗</a></footer></main>
<aside>{"<strong>On this page</strong>" if contents else ""}{contents}</aside>
</div></body></html>""".encode()


def decision_numbers(root: Path) -> None:
    """Refuse two decision records that claim the same number.

    Concurrent branches pick the next free number from whichever tree they can
    see, so two of them reach for the same one. That has happened three times,
    and each time it surfaced as a merge conflict in the index long after both
    records were written. The directory itself is the authority, so the check
    reads it rather than the index.
    """
    seen: dict[str, Path] = {}
    for path in sorted((root / "docs/adr").glob("[0-9][0-9][0-9][0-9]-*.md")):
        number = path.name[:4]
        first = seen.get(number)
        if first is not None:
            raise ValueError(
                f"decision {number} names two records: {first.name} and {path.name}. "
                "The mainline keeps its number and the branch renumbers to the first "
                "number above every live branch, including unpushed ones. Record the "
                "move in docs/adr/README.md, where the earlier renumberings are listed."
            )
        seen[number] = path


def render(root: Path) -> dict[str, bytes]:
    import markdown

    decision_numbers(root)
    packages = rust_sources(root)
    pages = sources(root)
    output = {"assets/site.css": css.encode(), "assets/search.js": search.encode()}
    md = markdown.Markdown(
        extensions=["tables", "fenced_code", "toc", "sane_lists"], output_format="html"
    )
    # Render prose and code, never executable markup supplied by a document.
    md.preprocessors.deregister("html_block")
    md.inlinePatterns.deregister("html")
    resolver = links(root, pages, output)
    md.treeprocessors.register(resolver, "site_links", -10)
    articles = {}
    for source, path in pages.items():
        resolver.source = source
        resolver.headings = []
        text = local(root, source).read_text("utf-8")
        body = md.reset().convert(text)
        title = next(
            (label for kind, _, label in resolver.headings if kind == "h1"), Path(source).stem
        )
        articles[path] = (title, body, resolver.headings, source)
    if packages:
        articles["api/index.html"] = ("Rust workspace", packages, [], "Cargo.toml")
    groups = defaultdict(list)
    index = []
    for path, (title, body, _, _) in articles.items():
        groups[section(path)].append(f'<li><a href="{quote(path)}">{escape(title)}</a></li>')
        text = " ".join(unescape(re.sub(r"<[^>]+>", " ", body)).split())
        index.append([quote(path), title, section(path), text])
    contents = "<h1>All pages</h1>" + "".join(
        f"<h2>{heading}</h2><ul>{''.join(entries)}</ul>" for heading, entries in groups.items()
    )
    articles["contents.html"] = ("All pages", contents, [], None)
    for path, article in articles.items():
        output[path] = layout(path, *article, articles)
    output["assets/search-index.js"] = ("const entries = " + json.dumps(index) + ";\n").encode()
    return output


def run(root: Path, args: list[str]) -> int:
    if args not in ([], ["build"], ["check"]):
        print("Usage: ./djinn doc [build|check]", file=sys.stderr)
        return 2
    try:
        root = root.resolve(strict=True)
        dest = local(root, site.as_posix())
        if dest.exists() and not dest.is_dir():
            raise ValueError("expected a directory for the generated manual")
        files = render(root)
        if args == ["check"]:
            actual = {
                p.relative_to(dest).as_posix()
                for p in dest.rglob("*")
                if p.is_symlink() or not p.is_dir()
            }
            changed = actual.symmetric_difference(files)
            for name in actual.intersection(files):
                path = local(dest, name)
                if not path.is_file() or path.read_bytes() != files[name]:
                    changed.add(name)
            if changed:
                print(
                    f"Documentation is missing or stale ({len(changed)} files). "
                    "Run ./djinn doc build.",
                    file=sys.stderr,
                )
                return 1
            print(f"Documentation is current: {len(files)} files.")
            return 0
        dest.parent.mkdir(parents=True, exist_ok=True)
        # Replace the generated version only after all pages and assets are ready.
        with tempfile.TemporaryDirectory(dir=dest.parent, prefix=".doc-") as scratch:
            new, old = Path(scratch) / "new", Path(scratch) / "old"
            for name, data in files.items():
                path = new / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            if dest.exists():
                dest.rename(old)
            try:
                new.rename(dest)
            except OSError:
                if old.exists():
                    old.rename(dest)
                raise
        print(f"Built {len(files)} documentation files. Open {dest / 'index.html'}")
        return 0
    except ModuleNotFoundError:
        print("Install Python-Markdown (python3-markdown) to build the manual.", file=sys.stderr)
    except (OSError, RuntimeError, ValueError, KeyError) as error:
        print(f"Documentation error: {error}", file=sys.stderr)
    return 1


# Lambda's warm field, ink and accent roles. Keep all reading and search assets local.
css = """
:root{color-scheme:light dark;--field:#f7f5f0;--ink:#332f2c;--dim:#6d635c;--accent:#9e3a30;
 --line:#dedad3;--paper:#fffefa;--code:#ebe7e0;--bar:4.5rem}
@media(prefers-color-scheme:dark){:root{--field:#272523;--ink:#ece8e2;--dim:#bdb6ad;
 --accent:#ff9987;--line:#49443f;--paper:#302e2b;--code:#393531}}
*{box-sizing:border-box}html{scroll-padding-top:calc(var(--bar) + 1.5rem)}
body{margin:0;background:var(--field);color:var(--ink);font:16px/1.65 system-ui,sans-serif}
a{color:var(--accent);text-underline-offset:.18em;text-decoration-thickness:1px}
a:hover{text-decoration-thickness:2px}a:focus-visible,input:focus-visible{outline:2px solid var(--accent);outline-offset:3px}
.skip{position:fixed;top:-5rem}.skip:focus{top:0;z-index:4;background:var(--paper);padding:.75rem}
header{position:sticky;top:0;z-index:2;background:var(--field);border-bottom:1px solid var(--line)}
header>div,.grid{width:min(92%,89rem);margin:auto}
header>div,.meta,footer{display:flex;align-items:center;justify-content:space-between;gap:1rem}
header>div{height:var(--bar)}.brand{font-size:1.23rem;font-weight:650;letter-spacing:-.04em}
.brand:before{content:'◢';color:var(--accent);margin-right:.55rem}
.brand span{font-size:.85rem;color:var(--dim);font-weight:450;letter-spacing:0;margin-left:.75rem}
[role=search]{width:min(100%,24rem);position:relative}
input{width:100%;padding:.65rem 1rem;background:var(--paper);border:1px solid var(--line);
 border-radius:.45rem;color:var(--ink);font:inherit;font-size:.92rem}
#results{position:absolute;right:0;top:calc(100% + .7rem);width:min(92vw,33rem);max-height:67vh;
 overflow:auto;background:var(--paper);box-shadow:0 16px 40px #0002;border:1px solid var(--line);padding:.6rem}
#results a{display:block;padding:.6rem;font-size:.94rem;font-weight:550}#results a:hover{background:var(--code)}
#results small{display:block;color:var(--dim);font-weight:400}
.grid{display:grid;grid-template-columns:13rem minmax(0,1fr) 13rem;gap:clamp(2rem,4vw,5rem);
 align-items:start;padding:2.6rem 0}nav,aside{position:sticky;top:calc(var(--bar) + 2rem);
 max-height:calc(100vh - var(--bar) - 3rem);overflow:auto;font-size:.875rem;line-height:1.45}
nav a,aside a,nav strong,aside strong{display:block;padding:.28rem .25rem}
nav a,aside a,header a,footer a,.meta a{text-decoration:none;color:inherit}
nav a:hover,aside a:hover,header a:hover,footer a:hover,.meta a:hover,[aria-current]{color:var(--accent)}
[aria-current]{font-weight:650}nav strong,aside strong,.meta span{font-size:.72rem;letter-spacing:.12em;
 text-transform:uppercase;color:var(--dim);font-weight:650}
nav strong:not(:first-child){margin-top:1.3rem}aside a{font-size:.81rem;color:var(--dim)}
.meta,footer{font-size:.83rem;color:var(--dim)}footer{border-top:1px solid var(--line);padding:1.5rem 0;margin-top:4rem}
article{overflow-wrap:anywhere}h1,h2,h3,h4{line-height:1.2;text-wrap:balance}
h1{margin:.65rem 0 1.5rem;font-size:clamp(2rem,3vw,3.15rem);letter-spacing:-.045em;font-weight:620}
h2{margin:2.45rem 0 1rem;padding-top:1.5rem;border-top:1px solid var(--line);font-size:1.52rem;letter-spacing:-.035em}
h3{margin:1.9rem 0 .8rem}li+li{margin-top:.4rem}ul,ol{padding-left:1.4rem}
blockquote{margin:1rem 0;padding-left:1rem;border-left:3px solid var(--accent)}
code,pre{background:var(--code);font: .89em/1.55 ui-monospace,monospace;border-radius:.25rem}
code{padding:.1em .28em}pre{padding:1.05rem 1.3rem;overflow:auto}pre code{font:inherit;padding:0}
img{display:block;max-width:100%;height:auto;border-radius:.35rem}
table{display:block;width:100%;overflow-x:auto;border-collapse:collapse;margin:1.4rem 0;font-size:.9rem}
th,td{padding:.7rem .85rem;text-align:left;border-bottom:1px solid var(--line);vertical-align:top;min-width:7em}
th{background:var(--code);font-weight:600}td:has(img){width:50%}
@media(max-width:1120px){.grid{grid-template-columns:12rem minmax(0,1fr)}aside{display:none}}
@media(max-width:760px){:root{--bar:4rem}.grid{display:block;padding-top:0}nav{display:flex;position:static;
 gap:.95rem;white-space:nowrap;border-bottom:1px solid var(--line);padding:.65rem 0;margin-bottom:1.5rem}
 nav strong,.brand span{display:none}.brand{font-size:1rem;white-space:nowrap}
 input{font-size:1rem;padding:.55rem}pre{padding:.85rem}h2{font-size:1.35rem}}
"""

search = """
const input = document.getElementById('search');
const results = document.getElementById('results');
function closeResults() { results.hidden = true; }
function search() {
  const query = input.value.trim().toLowerCase();
  results.replaceChildren();
  if (!query) return closeResults();
  const matches = [];
  for (const [path, title, section, text] of entries) {
    const at = text.toLowerCase().indexOf(query);
    const heading = title.toLowerCase().includes(query);
    if (heading || at >= 0) matches.push({path, title, section, text, at, heading});
  }
  matches.sort((a, b) => b.heading - a.heading || a.at - b.at);
  for (const hit of matches.slice(0, 12)) {
    const link = document.createElement('a');
    link.href = document.body.dataset.root + hit.path;
    link.textContent = hit.title;
    const preview = document.createElement('small');
    const start = Math.max(0, hit.at - 32);
    preview.textContent = hit.section + ' · ' + (start ? '…' : '') + hit.text.slice(start, start + 105) + '…';
    link.append(preview);
    results.append(link);
  }
  if (!matches.length) results.textContent = 'No matching pages.';
  results.hidden = false;
}
input.addEventListener('input', search);
input.addEventListener('focus', search);
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') { closeResults(); input.blur(); }
  if (e.key === '/' && e.target !== input && !e.ctrlKey && !e.metaKey) {
    e.preventDefault(); input.focus();
  }
  if (e.target === input && !results.hidden && results.firstElementChild) {
    if (e.key === 'Enter') results.firstElementChild.click();
    if (e.key === 'ArrowDown') { e.preventDefault(); results.firstElementChild.focus(); }
  }
});
document.addEventListener('click', e => {
  if (!input.parentElement.contains(e.target)) closeResults();
});
"""


if __name__ == "__main__":
    sys.exit(run(Path.cwd(), sys.argv[1:]))
