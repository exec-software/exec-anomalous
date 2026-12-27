# Uniscreen outline asset

The [proportional ASCII table](uniscreen_outlines.rs) is a modified subset of
**Noto Sans Regular 2.004**. This is the face selected by `fc-match system-ui`
on the reference Linux host. It comes from `NotoSans-Regular.ttf` in the
Debian/Ubuntu `fonts-noto-core` package, version `20201225-2`. The SHA-256
of that source is
`89c3c497f618fdaa0b2d1e98fef93582f28c71debd2c4a8cdf41f190ced2909d`.
The importer checks the source bytes before opening the font.

## Reproduce the table offline

The [FontTools importer](../../../scripts/uniscreen-outlines.py) reads a
local TrueType file and the license notice below. These steps were tested
with Python 3.12.3 and FontTools 4.63.0. The guest and regular OS build
use only the generated table. From the repository root, run the in-memory
check with the path to your copy of the pinned font.

```sh
font=/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf
python3 -B scripts/uniscreen-outlines.py "$font" --check
```

To inspect a regenerated file separately, use a fresh output path. The
importer refuses to overwrite existing files.

```sh
mkdir -p build
python3 -B scripts/uniscreen-outlines.py "$font" --output build/uniscreen_outlines.rs
cmp build/uniscreen_outlines.rs vessels/anomalous-workspace-service/src/uniscreen_outlines.rs
```

The table SHA-256 is
`60208cdb4534cf32290fd2aca42dbba0dc922da3b9aa803fe94c3200735feb33`.
For U+0020 through U+007E the table stores 95 horizontal advances in
thousandths of an em, 96 offsets including a final boundary and 4,000
non-horizontal segments. The importer subdivides quadratic curves, rounds
endpoints to half a font unit and checks the ten-intersection scanline
bound. It preserves the left overhang on J and j. The
[renderer](uniscreen_type.rs) rounds the 0.714 em cap height to an integer
baseline and computes advances in 1/64 pixel. The subset has no kerning,
hinting or shaping tables.

## Guest representation

The readable table above is the source of truth. To leave room for the
desktop inside the existing boot limit, the Rust scan converter packs that
table at compile time. This changes the private representation of its own
immutable asset, keeping the Ny drawing interface and scan conversion math
unchanged. No build dependency or runtime allocation is needed.

Each glyph starts at y = -1532. Of the 4,000 sorted edges, 3,437 fit one
32-bit word. A top delta of 63 marks the remaining 563 edges, each stored
as two absolute endpoints. The packed offsets count words. Compilation
checks the coordinate ranges and total of 4,563 words. The guest decodes
only the prefix needed for the current row, trading a few shifts per edge
for 13,748 fewer bytes of edge data.

Run `make uniscreen-render-smoke` to compare every decoded glyph with the
source, including all advances and the full license notice. Run
`make uniscreen-smoke` to check the guest scanout in QEMU.

## Font license

The copyright line comes from name record 0. The license is identified in
name records 13 and 14. The full terms below come from the OFL-1.1 paragraph
in `/usr/share/doc/fonts-noto-core/copyright` with line wrapping adjusted.
The importer embeds this notice beside the outlines in the immutable guest
image. Keep it with redistributed copies of the data. The renderer is
separately licensed.

```text
Copyright 2015 Google LLC. All Rights Reserved.

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

PREAMBLE

The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership with
others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The fonts,
including any derivative works, can be bundled, embedded, redistributed
and/or sold with any software provided that any reserved names are not used
by derivative works. The fonts and derivatives, however, cannot be released
under any other type of license. The requirement for fonts to remain under
this license does not apply to any document created using the fonts or their
derivatives.

DEFINITIONS

"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may include
source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting, or
substituting -- in part or in whole -- any of the components of the Original
Version, by changing formats or by porting the Font Software to a new
environment.

"Author" refers to any designer, engineer, programmer, technical writer or
other person who contributed to the Font Software.

PERMISSION & CONDITIONS

Permission is hereby granted, free of charge, to any person obtaining a copy
of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font Software,
subject to the following conditions:

1) Neither the Font Software nor any of its individual components, in
Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be included
either as stand-alone text files, human-readable headers or in the
appropriate machine-readable metadata fields within text or binary files as
long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any Modified
Version, except to acknowledge the contribution(s) of the Copyright
Holder(s) and the Author(s) or with their explicit written permission.

5) The Font Software, modified or unmodified, in part or in whole, must be
distributed entirely under this license, and must not be distributed under
any other license. The requirement for fonts to remain under this license
does not apply to any document created using the Font Software.

TERMINATION

This license becomes null and void if any of the above conditions are not
met.

DISCLAIMER

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE COPYRIGHT HOLDER BE LIABLE
FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING ANY GENERAL, SPECIAL,
INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, WHETHER IN AN ACTION OF
CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF THE USE OR INABILITY TO
USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.
```
