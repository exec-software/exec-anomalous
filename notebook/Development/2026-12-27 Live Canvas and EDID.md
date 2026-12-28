# Live canvas and EDID in the Uniscreen guest

The [guest controls](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous)
cover motion, remapping and the Display inlay. The implementation follows
[ADR 0246](../../docs/adr/0246-observe-the-preferred-display-timing.md)
and [ADR 0247](../../docs/adr/0247-advance-the-canvas-on-idle-wakes.md).

## Reference machine

The read-only Linux Radeon probe identified the Radeon 8060S and one
enabled eDP panel. The independent Vesper EDID probe decoded a preferred
2880 × 1800 at 120.001 Hz. This measurement describes the first detailed
timing in the panel's base block. It cannot establish the active refresh
rate. We did not change the host display or boot this BIOS image on the
physical laptop.

The OS pins Vesper EDID at `0b0fcbd1b4465c3fd26ae667af8aa30c1f9d7d1e`.
The clean checkout passed Djinn inspection and audit, the strict Ny VM
tests and six synthetic collector tests. The guest compiles only the Ny
decoder. The Linux collector supplies no build inputs.

## Guest observations

| QEMU setup | Settings → Display | Active output |
| --- | --- | --- |
| One VGA adapter, 1280 × 800 requested at 75 Hz | 1280 × 800 at 74.99 Hz | 1024 × 768 |
| One VGA adapter, 1920 × 1080 requested at 75 Hz | 1920 × 1080 at 75.00 Hz | 1024 × 768 |
| EDID disabled | Unavailable | 1024 × 768 |
| Two VGA adapters | Unavailable | 1024 × 768 |

The requested rate and the decoded rate can differ because the descriptor
quantizes the pixel clock in 10 kHz units. The renderer was Oculus CPU
vectors and the scanout was the Threshold framebuffer in every case.

The [guest smoke](../../scripts/uniscreen-smoke.py) passed on KVM and TCG.
In the final pair of runs 49 of 57 captures matched byte for byte. The
eight differences were views of the field after different numbers of idle
steps. Animation tests compare behavior across frames, including a stable
input counter, instead of assuming that a host delay determines the phase.
The initial frame matched the preceding Lambda build exactly. The earlier
Workspace disk and its Threshold stage two also matched their prior builds.

The Uniscreen image SHA-256 was
`ece141aba1f3cf7c141c7fb8972609bb01966a0c31b6772898ebab786a878d17`.
The kernel occupied 307,200 bytes of the 384 KiB staging budget.
VirtualBox refused to start its hardened headless process in this host
session. That boot path and native AMD scanout remain unverified.
