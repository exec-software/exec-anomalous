---
title: "Linux Image and Startup Log"
date: 2026-10-07
tags: [linux, elf, userspace, startup, antimatter, memory]
status: qualification-in-progress
domain: execution
---

# Linux Image and Startup Log

## Intent and implemented boundary

The user confirmed work toward running the existing Linux Antimatter application
through Anomalous, following ADR 0073. The native reference remains a regression
baseline. This slice implements ADR 0074's userspace-compatible, allocation-free
ELF64 image planning and failure-atomic Linux initial-stack construction. It
does not execute the dynamic linker or any ordinary Linux application inside
Anomalous, and it does not change kernel admission or the old ANEL contract.

The opt-in portable modules accept caller budgets and borrowed immutable source
bytes. They describe multi-segment ET_EXEC/ET_DYN layouts, exact copy/zero ranges,
entry/PHDR, interpreter, dynamic, TLS and RELRO metadata, and a caller-owned
initial-stack template. The host composition tool validates main/interpreter/
stack separation, selects the interpreter entry and keeps the main entry in
AT_ENTRY. Source hashes bind the held bytes. Credentials, CPU capabilities and
entropy quality remain caller responsibilities rather than invented defaults.

The host inspector explicitly supplies the interpreter. It records the image's
declared interpreter byte path but does not authenticate the supplied file or
resolve a guest namespace. Its empty environment and core-only auxv are an
inspection profile. No artifact is converted, patched, recompiled or loaded into
the guest; Antimatter source and installed application files are unchanged.

## Exact artifacts inspected

The independent Python oracle decodes ELF headers itself, compares every raw
program header and LOAD extent, materializes each copy/zero operation, and
decodes the generated stack without calling the Rust parser. Conventional
`readelf -W -h -l` output is retained too.

| Artifact | Bytes | LOADs | 4 KiB pages | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `/usr/bin/true` | 35,288 | 4 | 9 | `913a39cd38f353497086bcf317b12f91f93c23b51869cea763b8340b4f84cfd3` |
| `/lib64/ld-linux-x86-64.so.2` | 254,864 | 4 | 63 | `bda779ea9e9ad234f60315477d7cfd0bdde861cd8ddd9df8cdaf62f18c4cec14` |
| `/lib/x86_64-linux-gnu/libc.so.6` | 2,190,608 | 4 | 545 | `85e64f97e348786a8fb4d9f3d52fec289e2fb86bba20f0731dfe61990525e0f7` |
| Antimatter's Electron executable | 228,130,120 | 4 | 55,998 | `9578f5ece2da6cbba4b5d0fb7e7adaaf8f07d44684bddfdab92024c84d80d2f3` |

Electron is the installed file at
`/Incubator/Execute/Projects/exec-antimatter/node_modules/electron/dist/electron`.
Antimatter's earlier audit selected version 9.0.0 at source
`23b92422f87ae063c02fa07cb8f4ec5c35922754`, with Electron 44.3.0. The executable's
successful structural inspection says nothing yet about its shared libraries,
Chromium processes, display connection, graphics features or application UI.

The `true` stack uses main bias `0x40000000`, interpreter bias `0x60000000`,
initial RIP `0x60023340`, AT_ENTRY `0x40002db0`, initial RDX zero and a 64 KiB
stack at `0x7fff00000000`. The oracle checks all pointers and terminators, main
PHDR/PHENT/PHNUM, AT_BASE, AT_PAGESZ, copied argv/exec filename, exact supplied
random bytes and 16-byte RSP alignment. Only core auxv facts are emitted.

## Review and focused tests

Twenty new portable test groups cover malformed/partial images, arithmetic,
alignment, permissions, metadata containment, PHDR derivation, entry selection,
path preservation, resource budgets and all-error stack nonmutation. Together
with the nine existing ELF tests, all 29 passed. Three host-tool tests cover
cross-image interval rejection, path/JSON escaping, explicit source budgets and
preservation of existing evidence. Two Python tests cover the independent
oracle's empty-range and bounded-read behavior.

An initial focused run stopped on one Clippy `collapsible_if` warning. The
condition was rewritten and host/freestanding feature linting, xtask linting,
focused tests, xtask build and actual-artifact inspection passed. That initial
failure remains in the evidence; it was not hidden or represented as passing.

Independent read-only review found two oracle issues: empty mapped ranges were
incorrectly treated as overlapping, and Python reads/materialization needed
their own explicit resource caps. Both were corrected before the final source
freeze and regression run. Follow-up review found no further concrete defect.
No reviewer launched builds, VMs or target applications.

## Qualification and memory evidence

The local evidence root is
`/home/nathan/Documents/Codex/2026-10-03/let/work/linux-process-admission`.
`source-freeze.json` binds 452 tracked and nonignored untracked non-Markdown
source paths. `qualification.json` specifies two host oracle jobs, four affected
regression targets and all sixteen AGENTS.md-required targets. Final results
and the final audit will be recorded here after completion.

Every build/test/VM job is serialized under the retained `bounded_run.py` guard:
one Cargo build job and one test thread, MemoryHigh 4 GiB, MemoryMax 6 GiB,
MemorySwapMax 512 MiB, one-second sampling, thirty-second quiet admission,
host available-memory floor 4 GiB and host/scope/all-ancestor PSI monitoring.
Only the owned job group is terminated on a guard failure; unrelated processes
and host policy are unchanged. Initial and successful focused runs are retained
alongside final qualification. Accessible journal and unit information is
corroboration, not complete historical system telemetry.

## Next implementation work

The current eight-region mapping capacity is exhausted by main and interpreter
before adding a stack; libc makes twelve LOADs and 617 pages across the three
artifacts. Fixed native code/data geometry cannot admit these layouts. Preserve
individual owned executable intervals rather than widening one interval over
unmapped or writable holes.

TLS requires per-task ownership across syscall entry/return, interrupts,
switches and retirement. Existing FS/GS-selector operations assume zero TLS;
implementing ARCH_SET_FS alone would not preserve the required state. libc's
template is 48 initialized bytes and 128 total bytes, aligned to eight. The
unchanged interpreter should perform its own dynamic relocations (including
DT_RELR), library loading and RELRO protection once owned mapping, file and
Linux startup services exist. Current Linux policy still only supports fixed
record-device read/write/poll, yield and exit.

The next guest acceptance remains unchanged distro `true` plus its matching
loader/libc entering through the Linux ABI and exiting correctly. Progress to
ordinary file, process/thread, synchronization, signal and display behavior,
then the actual Antimatter/Electron application. Additional native editor
fixtures do not substitute for that target.
