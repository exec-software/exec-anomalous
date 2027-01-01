# ADR 0399 — Pass explicit inputs to Darwin main

- Status — Proposed
- Date — 2026-12-31
- Related decisions — [0314](0314-discover-darwin-images-at-boot.md), [0368](0368-run-a-returning-darwin-c-main.md) and [0375](0375-resume-a-darwin-caller-after-each-write.md)

## Context

The discovery profile can start a returning C program but has no way
to tell it what to do. A different invocation of one executable should
be observable in the C program and independently verifiable from a log.
Inheriting the machine running QEMU's environment would make execution
depend on unrelated host settings and could expose credentials to a guest.

## Decision

Add an optional launch file to the existing discovery disk. Require
an explicit argument zero and an ordered list of arguments followed by
environment entries. The [wire contract](../../specs/system/execution-readiness.md#darwin-c-process-inputs-2026-12-31)
bounds the input, defines the two vectors and binds replay to the
exact file. Accept a supplied file only with the returning main shim.
A missing firmware entry preserves the original launch. Reject a
present but malformed file before allocating the task's mappings.

Construct the two pointer vectors and their strings in the low 656
bytes of the caller's existing private stack. Write and read back
the entire region before committing the task. Keep the upper end of
the stack fixed so the guard, errno, initializer stamp and saved
return addresses retain their existing locations. Check the stack
pointer against the new lower limit on each observed caller frame.
Leave the independent Ny task's stack and registers alone.

Set EDI, RSI and RDX to the count and the two guest addresses. The
[linked runtime test](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/ef40efe1918e655e4007f740f535c9cb950e63b2/test_startup.S)
checks the exact startup instructions with live input registers.
Both digest-pinned initializers and the admitted shim preserve them
until the direct call to main. This is a private agreement. An
arbitrary initializer can clobber these registers. Admitting such a
provider would require an explicit save and restore in the shim.

Extend the existing Rust xtask that builds and boots the discovery
image and checks its typed transcript. Live execution and replay must
use the same Mach-O resolver, boot checks and argument file snapshot.
The kernel validates the wire data independently. The Ny service
continues to own call policy. No new service or guest call is needed.

## Consequences

The input occupies part of the original 8 KiB writable stack. A C
program can change its own strings. The receipt describes what the
loader installed, and cannot prove which bytes the program read.
The public example checks the contents and chooses a different write
sequence for each launch. The digest detects accidental substitution
and provides neither secrecy nor authentication. Keep secrets out of
these files. This convention supplies no shell, general libc, Apple
auxiliary vector or system dynamic loader.

## Verification

Follow the [two-launch guide](../optional-runtime.md#arguments-and-environment-for-darwin-c).
Use the same executable and both memory sizes. Check for an empty
argument and environment value on the longer path and an empty
environment vector on the shorter one. Swap the launch files on
replay and require rejection. Run the earlier no-input discovery
checks and the kernel tests below.

```sh
cargo test --locked -p kernel --lib --features darwin_discovery_test darwin_discovery
cargo test --locked -p xtask darwin
./djinn run -- darwin-discovery-smoke
```
