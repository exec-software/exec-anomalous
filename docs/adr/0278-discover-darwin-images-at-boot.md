# ADR 0278 — Discover Darwin images at boot

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md) and [0277](0277-initialize-darwin-library-dependencies.md)

## Context

The startup test ships a single executable with its two providers.
It knows the client's entry, imports, stack frame and code addresses
when it builds the kernel. That makes it hard to distinguish real
dependency resolution from replaying the layout of one link. A second
client can omit the errno accessor entirely. Its write wrapper still
needs the Ny routine from the reply library.

## Decision

Add an opt-in `darwin_discovery_test` disk containing the two reviewed
[Darwin libraries](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/93e2377574ffc3664dea39d24b6873d5b6e8182c).
Keep client executables off the disk. QEMU supplies the selected raw
file and a separate length and digest through its read-only firmware
interface. Share the bounded directory reader with the Linux source
profile. Each controller retains its own names, size limits and error
contract. The bootstrap processor copies the file into a one-use buffer
before allocating caller pages. The digest identifies the supplied bytes
for transfer and replay. The host controls both files, so it supplies
no independent evidence of authorship or trust.

Use the [Mach-O adapter](https://github.com/exec-software/exec-anomalous-crates-macho-adapter/tree/6adc97c6700606a3ca9848e302c12ba031b5fca9)
to match exact install names within the closed catalog, follow the
dependency from bindings to reply and resolve ordinals, exports,
chained fixups and initializers. Accept client code with declared
alignment of one or sixteen bytes and verify the actual offset. This
covers the layouts emitted by the tested Clang optimization levels.
The earlier pinned profiles keep their own alignment checks.

Derive a different page offset for each image from the boot memory
report. Reverse catalog order when the resulting seed is divisible by
64. The host verifier resolves the same files in the opposite order and
checks the offsets in both pinned providers.
The firmware carries no addresses or grants.

The kernel checks the resulting placement, return intervals and page
budget before activating the caller. Only supervisor aliases can patch
the inactive pages. Both library initializers run in ring 3 under the
existing startup convention. At each trap read the live table words,
shim marker, guard, errno and saved return PC through checked copies.
Follow the client's direct call to its RIP-relative stub and the
corresponding import slot. Allow different depths for C locals. Keep
the Ny service, syscall policy and existing five profiles intact.

The Rust changes extend the existing privileged loader and its
companion xtask image builder, boot runner and strict log parser. Sharing
their image checks, record schema and artifact ownership avoids a second
build and replay implementation. The public clients are freestanding
C11 interoperability tests in Dimension. The runtime still uses Ny for
reply translation and assembly at the x86-64 calling boundary.

## Tradeoffs

This makes a separately linked program replaceable without rebuilding
the disk. The reproducible placement pattern exercises relocation but
provides no address randomization guarantee. The catalog has exactly two
providers, no filesystem search and no runtime loading. The test still
requires the private shim, one thread, a ten-byte output and a prescribed
write, retry and exit sequence. A structurally valid program can still
misbehave. Only use programs intended for this isolated guest test.

## Verification

Follow the [discovery guide](../optional-runtime.md#darwin-image-discovery)
and [readiness contract](../../specs/system/execution-readiness.md#darwin-x86-64-image-discovery-2026-12-28).
Boot both clients on the same disk at 96 and 320 MiB. Check direct and
transitive imports, both slides, initializer order, the observed errno,
output, exit and resource restoration. Replay each log with the other
client and require a digest mismatch. Compile a third client at different
optimization levels and link its providers in both orders. Missing
or inconsistent firmware files and malformed fixups must fail before
the caller becomes ready.
