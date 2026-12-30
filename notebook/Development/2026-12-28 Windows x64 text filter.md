# Windows x64 text filter qualification

Measured on 2026-12-28 with QEMU 8.2.2 on x86-64 Linux. Wine 9.0 ran
only as a host reference. See [the run instructions](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/166cad8e56cb2c6c40d9aa3f84281170c186b90d/README.md#run-rot13)
and [ADR 0299](../../docs/adr/0299-run-a-windows-text-filter.md).

## Inputs

The [LTR Data archive](https://static.ltr-data.se/files/win64/exefiles.zip)
contains the x64 `rot13.exe` used for both runs. Keep the file separate
from the loader. A digest match identifies these bytes. The guest does
not validate publisher certificates.

| Input | Bytes | SHA-256 |
| --- | ---: | --- |
| exefiles.zip | 2,172,956 | `36744cdec89c29b59c15b09ac78da8733064ce05194cd5da6f478bfd7393ef0a` |
| rot13.exe | 9,864 | `990842d8ea734d2756a2ec3636a9c09b88036e58295f02b244ee7f5c35ce49b7` |

Anomalous main at `21951e54` already included the GetKey loader. It
selected Oculus `136cb508` and Eidolon `7d87b419`. The NIL Framework root
at `76668871` recorded 21 units in `nilf.units.json`. Each path, repository
and selected commit agreed with its Git configuration, Git link and
remote HEAD at inspection. A second check at `5d709736` verified the 21
selected source commits again, including updated agent, debugger and
linker pins. Some component branches had moved ahead of the parent.
The Windows branch also picked up the bounded transcript reader and
source setup instructions from Anomalous `17b5601e`.
The installed freestanding SDK has a separate
identity. Its [vessel pin](../../tools/xtask/src/ny_vessel_artifact.rs)
begins `5ce04b9c771b`. The previous planner's `7292b787e330` pin failed
vessel inspection. Both builds now use the vessel check.

## Guest observations

The image built without the publisher file had the same SHA-256 as the
disk built for the smoke run. Its planner occupied 8,179 of 8,192 bytes.
The application template occupied 8,168 bytes. The sealed disk carried
a digest, placement policy and empty destination ranges.

The Ny task proposed seven transfers. The supervisor prepared 288 bytes
of original code, five 8-byte import pointers and 196 bytes of read-only
data. It checked the application's entire 8,192-byte writable buffer for
zeroes. Native state ended at `0x6000000031dc`. The buffer occupied
`[0x600000003ba0, 0x600000005ba0)` before the mailbox at `0x600000006000`.

| Input | Observed output | Exit |
| --- | --- | ---: |
| `A` | `N` | 0 |
| `Hello, Ny!` | `Uryyb, Al!` | 0 |
| `Az-Mn 09!!` | `Nm-Za 09!!` | 0 |
| `0123456789ABCDef` | `0123456789NOPQrs` | 0 |

Six additional chunks covered bytes 32 through 126 in order. The ten
boots alternated between 96 and 320 MiB. Every captured byte and exit
code matched Wine. All ten transcripts contained 51 records. Each TCG
trace showed one entry at `0x600000001ba0`, two calls to GetStdHandle,
two reads with one native input delivery, one zero-duration sleep, one
write, one EOF return and one ExitProcess. The host rejected the sample
log when asked to accept an echo, a changed input or a changed output.

Sixteen additional KVM boots at 96 MiB exercised every supported input
length, including leading and trailing spaces, a quote, a backslash and
shell metacharacters. Each returned the expected number of bytes and
exit code 0. The KVM cases used serial checks without TCG tracing.

The seven file refusal checks covered version, length, trailer, short
body, unknown import, reordered imports and changed code. The traces
showed no application entry. The text refusal checks sent a length of 17, a line feed in a one-byte
frame and a truncated two-byte frame. Each guest accepted the correct
file, rejected the input and stopped before the application entry.

## Scope of the first run

The evidence covers one chunk per boot and one file identity per
image. The guest cannot load other Windows programs through this
profile. The follow-up below exercises the same loop with a second delivery.

## Follow-up after the source split

Anomalous at `0f24885b` mounts the Windows tools and Ny vessel separately.
The [Windows package](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/05b3ee549a5e42ad7aecdaea3f99c4c789a3dd0a/README.md#run-rot13)
is now `v1-rc.3`. Default setup fetched and verified 47 public units.
The component selection verified 51. The NIL Framework verifier at
`ef38b5d6` accepted all 21 pinned units. The vessel SDK stayed at the
generation recorded above.

[ADR 0300](../../docs/adr/0300-repeat-windows-console-input.md) extends
the maximum frame to 32 printable bytes. The 13 TCG cases alternated
between 96 and 320 MiB and matched Wine byte for byte. The three
additional inputs exercised writes of 16 + 1, 16 + 15 and 16 + 16 bytes.
The 31-byte case retained its final space. All three had 52 serial
records. Each trace showed three calls to ReadFile, two writes, two
zero-duration sleeps, one EOF and exit 0. The peer's two writes had
sequences 2 and 4 and delivery numbers 1 and 2. Exit followed at 5.

All 32 lengths also passed under KVM at 96 MiB. The ten guest refusals
included a length of 33, a 17th byte containing a line feed and a missing
17th byte. A valid 16-byte prefix never led to partial output. The five
traced GetKey runs and seven GetKey refusals still passed.

In buffered mode the host supplies the entire frame after image approval
and before entry. Independent handle lifetimes and general application
loading remain open.

## Interactive follow-up

[ADR 0301](../../docs/adr/0301-accept-windows-input-after-a-write.md)
adds a second protocol to this disk. In a terminal test the guest
processed `Hello, ` and displayed `Uryyb, ` before receiving `Ny!`.
The same running program returned `Uryyb, Al!` and exited 0. The host
verifier requires a prompt containing the actual first output before the
ordinary deferred records, then matches the writes independently.

| First input | Response | Write sizes | Exit |
| --- | --- | --- | ---: |
| `AB` | EOF | 2 | 0 |
| `Az!` | ` y ` | 3, 3 | 0 |
| `0123456789ABCDef` | `ZYXWVUTSRQPONMLK` | 16, 16 | 0 |
| `Hello, Ny!` | `Z` | 10, 1 | 0 |

The four TCG launches alternated between 96 and 320 MiB. Three more
launches began with `AB`. A length of three, a line feed and an incomplete
two-byte response each left the original `NO` intact. Each trace contained
one write and an EOF. The guest exited the peer, restored the frame counts,
released both tasks and reported the refusal before another run started.

The same image ran all 152 length pairs under KVM at 96 MiB. For each
first length from 1 through 16, the response length ranged from zero to
that length. Independent replay checked the prompt, byte counts, output,
exit code and all six releases in every run. A separate TCG relaunch
used the same disk for 31 buffered bytes. All 13 buffered samples matched
Wine byte for byte across the 95 printable ASCII characters.
