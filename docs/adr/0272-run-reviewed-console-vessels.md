# ADR 0272 — Run reviewed console vessels

- Status — Accepted for x86-64 development images
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md) and [0183](0183-qualify-ny-link-admission.md)

## Context

The standard Ny test checks a specific program, its peer and their exact
exchanges. Dimension's first C guest test needed a separate kernel fixture
for HAG Info. Repeating that approach would require a privileged change
for every program and would teach the kernel what each application should
print. Application tests need to own those expectations.

## Decision

Add an opt-in `ny_console_vessel_test` image for a single reviewed,
statically linked Dimension ELF. Keep the existing Ny entry, assembly binding,
gate vector, user mappings and task teardown. Only console write and terminal
exit are granted. A console vessel has no peer, input or endpoint rights.

The existing Rust xtask already owns the ELF reader, wrapper and Threshold
image build. Extend that inspector to keep one definition of the memory map
and one checked path from a bounded file snapshot to a payload. The kernel
changes extend its existing privileged test dispatcher under the same
invariants. No guest loader, new service or replacement ABI is introduced.
Dimension owns the public build and QEMU commands. Its Ny entry calls the
linked program through the existing C ABI.

An operator supplies the complete ELF's SHA-256. The host checks the digest
and validates both load segments, section permissions, retained symbols,
entry and return sites. The console and exit labels must be distinct
and both must immediately follow an `INT 0xf3` instruction. The digest
identifies approved bytes. It conveys no
authority and provides no assurance about who produced them. Review the
compiler, runtime, source and build environment separately.

Read the completed disk back before reporting success. Compare its Threshold
manifest and both extent checksums. Compare the read-only header and
payload at their linked symbol offsets
against the in-memory build inputs. Publish the disk SHA-256 for Dimension
to check against the private copy it boots. This also detects a stale disk
or wrapper when several programs are built from the same checkout.

The inspected continuation selects write or exit at each gate. The ordinary
frame, trace, kind, operation, grant, copy and completion checks still apply.
Reserve one of the 16 decision slots for exit. Emit committed bytes as hex
so a program cannot insert supervisor records. Report the signed exit code,
byte and copy counts, then the release record and terminal success. Consumers
withhold output until all records and the emulator result agree.

## Tradeoffs

Each application needs a new test disk and an assembled kernel checkout.
The fixed address map, 8 KiB executable budget, 4 KiB arena, bounded console
and single task suit small programs. This does not qualify an installed
application launcher, a hosted C library, GPU access or interactive input.
The original Ny and fixed-output HAG tests retain their independent oracles.

## Verification

After `./setup.sh`, run `cargo test -p xtask ny_vessel_artifact::console`
and `cargo test -p kernel --lib`. With a reviewed file and its approved
digest, run the following from the OS root.

```sh
cargo xtask console-vessel-inspect "$ELF" "$SHA256"
cargo xtask console-vessel-image "$ELF" "$SHA256"
```

Set `ANOMALOUS_ROOT` to this checkout and run `make cc-console` in
[Dimension](https://github.com/exec-software/exec-anomalous-dimension).
With `HAG_ROOT` set the suite also compares the original utility against
its hosted no-device reference. Require a silent exit, variable output,
15 accepted writes, a refused 16th write, and refusal on digest mismatch.
Run the normal Ny smoke separately with its pinned SDK.
