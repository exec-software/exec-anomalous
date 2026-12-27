#!/usr/bin/env python3
"""Verify or regenerate the Uniscreen ASCII asset from a local TrueType file.

This is a host-only adapter to FontTools' Python pen API. The guest build
consumes the checked-in table directly and never runs the importer.
"""

import argparse
from hashlib import sha256
from io import BytesIO
from pathlib import Path

try:
    from fontTools.pens.basePen import BasePen
    from fontTools.ttLib import TTFont
except ImportError as error:
    raise SystemExit("The offline importer requires Python FontTools (tested with 4.63.0)") from error


source_sha256 = "89c3c497f618fdaa0b2d1e98fef93582f28c71debd2c4a8cdf41f190ced2909d"
notice_sha256 = "04b1a335f0a6ab02b2e9cbf6993fc0970c69a669c653e2d6db9c757a11f82667"
table = (Path(__file__).resolve().parents[1] /
         "vessels/anomalous-workspace-service/src/uniscreen_outlines.rs")


def quantize(point):
    x, y = point
    return round(2 * x), round(-2 * y)


def midpoint(a, b):
    return (a[0] + b[0]) / 2, (a[1] + b[1]) / 2


class outline_pen(BasePen):
    """BasePen decomposes implied TrueType points before each callback."""

    def __init__(self, glyphs):
        super().__init__(glyphs)
        self.edges = []

    def _moveTo(self, point):
        self.origin = self.cursor = point

    def _lineTo(self, point):
        a, b = quantize(self.cursor), quantize(point)
        self.cursor = point
        if a[1] == b[1]:
            return
        if a[1] > b[1]:
            a, b = b, a
        self.edges.append((a[1], b[1], a[0], b[0]))

    def _qCurveToOne(self, control, end):
        start = self.cursor
        if max(abs(start[i] - 2 * control[i] + end[i]) for i in (0, 1)) <= 4:
            self._lineTo(end)
            return
        a, b = midpoint(start, control), midpoint(control, end)
        self._qCurveToOne(a, midpoint(a, b))
        self._qCurveToOne(b, end)

    def _closePath(self):
        self._lineTo(self.origin)


def glyph_edges(glyphs, name):
    pen = outline_pen(glyphs)
    glyphs[name].draw(pen)
    edges = sorted(pen.edges)
    # The fixed-size scanline buffer must cover every horizontal ray.
    for y in {v for edge in edges for v in edge[:2]}:
        count = sum(a <= y < b for a, b, _, _ in edges)
        if count % 2 or count > 10:
            raise ValueError(f"{name} has {count} intersections at y={y}")
    return edges


def rows(values, columns):
    return "".join(
        "        " + ", ".join(map(str, values[i:i + columns])) + ",\n"
        for i in range(0, len(values), columns)
    )


def generate(font):
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    advances = []
    offsets = [0]
    contents = []
    for code in range(32, 127):
        advances.append(font["hmtx"][cmap[code]][0])
        edges = glyph_edges(glyphs, cmap[code])
        offsets.append(offsets[-1] + len(edges))
        if edges:
            contents.append(f"        // U+{code:04X} {chr(code)!r}\n")
            contents.append(rows([list(edge) for edge in edges], 3))

    # Embed the complete OFL terms. The font's name table only carries a
    # short statement and a link. Pin the notice independently of line endings.
    doc = table.with_suffix(".md").read_text(encoding="utf-8")
    notice = doc.partition("```text\n")[2].partition("```")[0]
    if sha256(notice.encode()).hexdigest() != notice_sha256:
        raise ValueError("unexpected font license notice")
    return f'''//! Printable ASCII outlines derived from Noto Sans Regular 2.004.
//! Source NotoSans-Regular.ttf, SHA-256
//! {source_sha256}.
//!
//! Expand implied on-curve points and bisect each quadratic until the
//! maximum absolute second difference is at most four font units. Round
//! (2 * x, -2 * y) to nearest, ties to even. Coordinates are relative
//! to the baseline in 1/2000 em. Advances use the original 1/1000 em.
//! Keep non-horizontal edges oriented top to bottom. Sort each glyph by
//! (top, bottom, start x, end x). Offsets include a final sentinel.
//!
//! The author and permission notice travels with the contours in the
//! immutable guest image. This asset retains its original font license.

#[repr(C)]
pub(super) struct face<storage> {{
    pub(super) advances: [u16; 95],
    pub(super) offsets: [u16; 96],
    pub(super) edges: storage,
    pub(super) notice: [u8; {len(notice)}],
}}

#[rustfmt::skip]
pub(super) static contours: face<[[i16; 4]; {offsets[-1]}]> = face {{
    advances: [
{rows(advances, 12)}    ],
    offsets: [
{rows(offsets, 12)}    ],
    edges: [
{"".join(contents)}    ],
    notice: *br#"{notice}"#,
}};
'''.encode("ascii")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("font", type=Path, help="local NotoSans-Regular.ttf, version 2.004")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--output", type=Path, help="write to a new file instead of verifying")
    mode.add_argument("--check", action="store_true", help="compare to the repository table (default)")
    args = parser.parse_args()
    try:
        raw = args.font.read_bytes()
        if sha256(raw).hexdigest() != source_sha256:
            parser.error(f"unexpected font bytes, expected SHA-256 {source_sha256}")
        with TTFont(BytesIO(raw)) as font:
            output = generate(font)
        if args.output is not None:
            with args.output.open("xb") as stream:
                stream.write(output)
            print(f"Wrote {args.output}")
        elif table.read_bytes() != output:
            parser.error(f"{table} differs from the generated outlines")
        else:
            print(f"Verified {table.name}")
        print(f"SHA-256 {sha256(output).hexdigest()}")
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
