# Lambda rendering in the Uniscreen guest

[ADR 0245](../../docs/adr/0245-render-lambda-in-bounded-rows.md) records
the rendering decision. The [guest controls](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous)
and [capture instructions](../../docs/development-guide.md) cover the
interactive image and the optional reference tools.

## Reference

The reference used the local Antimatter worktree based on
`23c36a11a5c2deb5d918bd880c18e07849111148`, including its uncommitted
Lambda UI edits. A checkout of that revision alone will differ. The
[fixture](../../scripts/uniscreen-reference.tsx) imports the actual
Bar, Settings, Palette and Background components. It supplies an empty
Geometry lattice, an empty plugin catalogue, no saved state and still
motion. Chrome 158.0.8127.107 rendered the resulting static markup at
1024 × 768 with a device scale of 1. The host resolved system UI text
to Noto Sans. No Electron process or live plugin ran in the fixture.

The [capture tool](../../scripts/uniscreen-reference.cjs) reproduced all
six independent reference PNGs byte for byte. Its `sources.json` records
the browser and the hashes of the imported Lambda source files, styles
and fixture. For this measurement, the first twelve SHA-256 digits were
`dffc9b5537bf` for Bar, `d5466ae63ed6` for Palette, `222e87099b71` for
Settings, `2a0dccc5a7bd` for Background and `2abb725dc221` for theme.css.

## Measured regions

The [comparison tool](../../scripts/uniscreen-compare.py) takes each
pixel's largest absolute red, green or blue difference on a 0–255 scale.
Mean is the average of those values. Within 3 counts pixels where every
channel differs by at most three levels. The tool never shifts, scales
or crops a frame to improve its alignment.

| Region | Pixels | Mean | Exact | Within 3 |
| --- | ---: | ---: | ---: | ---: |
| Previous dark bar from the first vector guest | 33,792 | 21.26 | 0.0% | 0.0% |
| New dark bar on the opening desk | 33,792 | 4.55 | 61.8% | 89.6% |
| New light bar on the plain desk | 33,792 | 4.84 | 33.4% | 88.0% |
| Dark plain field above the cards | 98,784 | 0.21 | 78.5% | 100.0% |
| Light plain field above the cards | 98,784 | 0.43 | 57.3% | 100.0% |
| Dark palette input | 23,310 | 2.15 | 49.8% | 95.7% |
| Dark Settings heading | 5,928 | 8.40 | 0.8% | 86.8% |

The full bar measurement includes the guest desk tabs and system tools.
The field measurement uses **Plain background** on the guest. The default
canvas adds pointer-responsive light and particles. Live cards, command
availability, text shaping, antialiasing and the backdrop filter differ
from the fixture. These measurements establish no whole-screen match.

## Guest verification

The service payload was 161,808 bytes. Threshold staged a 299,008-byte
kernel including the payload, within the existing 393,216-byte limit.
The inspected image had SHA-256
`c784571eeb8a96dd767fa2bbf5983708371e1c307b99f9e786df4c2fe16da87d`.

Twenty renderer tests passed. On both KVM and TCG the guest smoke checked
70 frame acknowledgements through shell recovery, five with a second VGA
device and 90 in a fresh session covering layers and shortcuts. The 44
saved scanouts matched byte for byte between the runs. The test checks
that an inactive tool leaves Settings open, changing desks cancels a drag,
a stationary click preserves history with Snap on and a remapped Undo
frees its old chord. The initial frame also matches after relaunch.

The [Radeon pin](https://github.com/exec-software/exec-anomalous-vesper-radeon/tree/673c7aae519266b59ef2eb2afbcfb608085773a1)
passed Djinn inspection, audit, the NIL project check and host tests from
a clean clone. A read-only Linux probe identified the Radeon 8060S.
QEMU reported standard VGA or multiple candidates, as expected.
The guest still uses CPU rendering and the inherited framebuffer.
