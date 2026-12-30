# ADR 0304 — Select a Windows program after boot

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-28
- Related decisions — [0257](0257-deliver-a-windows-image-after-boot.md), [0264](0298-separate-windows-code-and-imports.md), [0268](0301-accept-windows-input-after-a-write.md) and [0270](0303-share-windows-image-placement.md)

## Context

GetKey and ROT13 each used a separate boot image. Both executable files
are 9,864 bytes long and both use five imports. They require distinct
binding targets, return addresses, writable extents and input semantics.
A single-byte ROT13 request can look like a keystroke. Neither the file
length nor the first input determines the requested application.

## Decision

Add a default-off `ny_selectable_peer_test` profile. One Threshold disk
boots one kernel. After `boot.ready`, the kernel asks for a choice on
COM1 with `kernel.ny_vessel.select`. The driver sends the four ASCII
bytes `NYS1` and one binary identifier. Accept exactly one selection,
acknowledge it with `kernel.ny_vessel.selected`, then use the existing
`kernel.ny_vessel.ready`, `NYI1` and `END1` exchange. Invalid or
incomplete requests end the test before allocating a file receive
buffer or starting a user task. The dedicated images keep their original
protocol.

| ID | Profile | RW/NX pages before planner input | Mailbox VA | Application input |
| --- | --- | ---: | --- | --- |
| 1 | GetKey | 3 | `0x600000005000` | One unframed printable byte |
| 2 | ROT13 | 4 | `0x600000006000` | Buffered or live frame |

The build links each profile separately from the common Ny placement
source. It takes the inspected GetKey header, empty template, planner,
digest and terminal return address from an intermediate link. The final
kernel carries those ranges alongside the corresponding ROT13 ranges
in read-only storage. The build reads all ten ranges back from the final
link and verifies them against their inputs. Neither Windows executable
is included. Only the final disk is retained.

A supervisor-owned layout selects the complete set before the file
arrives. It travels with the checked vessel header and fixes the task
extent, guard, mailbox, planner input address and gate checks throughout
the boot. Only the selected planner runs. It retires before the receiver
compares all seven transfers against the selected template and checks the
original file digest. There is no retry with the other profile. The
application gets one RX page and one read-only NX page. Only ROT13 gets
the extra writable page and the 8,192-byte zero-fill check.

The key request has a distinct input tag. It permits one echo and a
byte-sized exit code. ROT13 retains one or two length-preserving writes
followed by EOF and exit zero. Only a live filter can wait for another
delivery. The host checks the requested profile and the result of each
write independently, including one-byte inputs for both programs.

## Tradeoffs

A single disk supports either program without rebuilding or changing
the user memory budget. It adds one selection round trip and keeps two
small, independently compiled planners in the kernel's read-only data.
Building it requires an intermediate link. The kernel does no PE parsing
and gains no new production syscall. Each boot still runs one reviewed
program. A second launch within the same boot needs its own retirement
and state-isolation evidence.

## Verification

Run `./djinn run -- windows-x64-selectable-smoke`. Require the same disk
hash before and after every test group. Compare the program-specific
planner traces, successful writes and exits. Send each release to the
opposite profile. Neither attempt may emit a transfer or enter the
application. Check bad selector versions, IDs and short reads before
user entry, then check the existing file, policy, digest and input
refusals. Run the original three application smoke commands and
`normal-exclusion` to check the dedicated and ordinary kernels.

The [qualification log](../../notebook/Development/2026-12-28%20Windows%20x64%20shared%20disk.md)
records disk identity, launches and rejection results.
