# Native editor workspace integration — 2026-10-07

Final qualification is in progress. This record retains failures and provisional
artifact review separately from any eventual accepted guest result.

## Scope

ADR 0072 connects the real desktop workspace, sole remote editor session and
durable document service in three retained native address spaces. Four copied
routes carry ANEA/ANER and ANDC. Only the workspace has physical input and
presentation; only the service has the temporary sector device. ANEW startup
metadata and the qualification-only ANDH delayed-reply marker are explicit
encodings. Full Electron Antimatter and product Milestone 1 remain open.

The protocol and proposed ADR were committed as `25140d2`. Two GitHub pushes
returned server-side internal errors; a later retry succeeded. Remaining source
and qualification will be recorded at subsequent checkpoints.

## Retained development attempts

Local evidence lives in
`/home/nathan/Documents/Codex/2026-10-03/let/work/native-editor-workspace`.
The guard uses one build job and one test thread, serialized jobs, 4 GiB
memory.high, 6 GiB memory.max, 512 MiB scope swap, a 4 GiB host-available floor,
and host/scope/ancestor PSI sampling. All attempt logs, including failures,
remain retained for the final audit.

- Initial userspace lint found a collapsible conditional; corrected.
- Kernel compile found identity accessor, conditional-method and assembly-symbol
  integration errors; corrected before linking.
- The artifact test initially shadowed a constant with a local binding; corrected.
- First link inspection rejected a linker symbol associated with the preceding
  read-only section; moved its definition inside the writable data section.
- First boot stopped in the strict host parser because the separate pointer-ready
  prelude was missing from its expected event sequence. Added exact prelude and
  rejection tests without changing the older pair's oracle.
- Second boot reached admission and rejected the workspace startup flags. Its
  XOR instruction changed the arithmetic flags before the initial gate; changed
  it to MOV, preserving RFLAGS=2, and required those exact bytes in inspection.
- Third boot rendered the demo desktop, native window and first pointer motion.
  The second pointer frame differed because the host reconstructed a fresh
  desktop for each expected image, losing the visible desktop revision history.
  The host oracle now replays expected presentation history.

The corrected oracle passed four exploratory TCG/96 MiB initial/cold boots.
Review then found an unfocused close-button fault; the pointer adapter now
focuses the native window before requesting close and suppresses requests after
a rejected pointer transaction. All 62 workspace library tests, warnings-denied
host/native checks, a rebuilt image and four more initial/cold boots pass.
Final emitted review and the complete matrix remain pending.

## Emitted review

Before the pointer-close correction, reviewed kernel ELF: `6c4563d5ca58c617d33a67258ba80fd25739a1b4db5604dbba70ea12ebb38a42`.
Workspace ELF: `a25fcb0ad8ba7da4ab100bd1658a26ea9bdea84de8b0ed4676f9e67c7aba793a`.
Editor/service ELF: `91525f16f278c70f3a9edf183079b9250a027f392dba30529af9cade2aba6eb2`.
The final qualification must reproduce these artifacts or renew the review.

| Bound | Emitted conservative bytes | Available bytes |
| --- | ---: | ---: |
| Workspace user stack | 26,688 | 65,536 |
| Shared editor/service user stack | 4,816 | 8,192 |
| Privilege gate plus one idle IRQ | 6,230 | 16,384 |
| Bootstrap plus one IRQ | 32,375 | 65,536 |

The workspace review closes 646 register transfers and 30 local tables. The
kernel review closes 222 functions, 45 manual indirect edges and 11 tables with
65 targets. No admitted unresolved transfer, call-graph cycle, dynamic stack
arithmetic or conflicting stack-height join remains. These bounds exclude
fatal panic/invalid-string diagnostics and arbitrary nested exceptions/NMI;
the evidence documents the path assumptions. The separate CPU review checks
integer-only privileged paths, eight explicit FX instructions, distinct retained
images, root/TSS ordering and terminal restoration.

The pre-correction payloads are 102,580 bytes workspace RX and 23,760 bytes application RX;
their initialized data are 208 and 4,288 bytes. The flat kernel is 294,912 bytes,
within the unchanged 393,216-byte Threshold capacity. Three owners use 144
frames in 18 leases; the complete desktop stage adds 576 frames in one lease.

## VirtualBox attempt

The isolated 320 MiB VirtualBox 7.2.6 attempt reached the kernel and rejected
`interactive_fixture_signature`: this opt-in profile currently reads the QEMU
fw_cfg fixture. It did not reach native task startup and is not a qualified
application run. Its CPU report also advertises XSaveErPtr=0, retaining the
previous capability concern. No CPU check was weakened. The runner confirms
its exact owned VM was powered off; unrelated VMs were untouched.

## Final qualification

Pending the corrected host history oracle, complete guest matrix, sixteen
repository-required checks, affected profile regressions, baseline comparison
and memory/journal audit.
