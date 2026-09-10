# Ny feature ledger for Eidolon

## Purpose

Eidolon is a production-shaped language proving ground, not a syntax showcase.
Every Ny feature below has a codec responsibility, an observable oracle, and a
route-specific gate. Features that cannot yet meet the contract remain blocked
rather than being replaced with unchecked casts or no-op placeholders.

This ledger records the toolchain state observed on 2026-09-09. It is not a
permanent statement about Ny; update it only with a reproducer and evidence.

| Capability | Eidolon responsibility | Current state | Completion evidence |
| --- | --- | --- | --- |
| Fixed-width octets | Headers, pixels, CRC input, exact file bytes | Partial: interpreter byte-file intrinsics now round-trip `array<u8>`, while the first codec slice deliberately uses range-checked `i32` logical octets and `ptr<i32>` scratch buffers | Values 0..255 round-trip through codec arrays, typed byte arrays, pointers, NIL, and native files with exact byte counts |
| Checked integer arithmetic | Geometry, offsets, allocation budgets | Partial: the Ny slice bounds geometry, frame bytes, tile count, payload bytes, offsets, and runs before use | Overflow and boundary vectors agree in compiler, `nyinterpreter`, and native execution |
| Arrays and indexing | Frame and tile buffers | Textual and binary interpreted NIL reproduce both committed frames, including clipped edge tiles | The same golden edge tiles and bounds failures agree on the native route |
| Bitwise operators | CRC32C and XOR prediction | Interpreted slice passes: CRC check value `e3069283`, both payload CRCs, and XOR-RLE bytes match the Python oracle | The same vectors pass native execution and randomized differential testing |
| Structs and enums | File/frame headers, modes, typed failures | Interpreted slice uses typed tile choices, owned payload/frame records, modes, and attributable failure statuses; native aggregate lowering remains open | Encode/decode conformance with no representation-dependent casts on the native route |
| Results and propagation | Recoverable parser and I/O failure | Incomplete; `Result`/`?` behavior is not yet an enforced end-to-end contract | Every malformed vector returns the expected typed error without partial output |
| Byte file I/O | PPM and `.eidolon` streaming | Partial: `nyinterpreter` now has checked whole-file `read_bytes`/`write_bytes` behavior, but Eidolon has not yet connected it to complete file/frame records and streaming handles remain incomplete | Truncated reads, partial writes, flush, close, and size limits pass on both routes |
| Process arguments | Safe CLI paths and options | Interpreter argument access is exercised by Ny's byte-I/O test; the Eidolon CLI and native route remain open | Native CLI accepts explicit argument vectors without reparsing shell text |
| Pointers and allocation | Bounded scratch buffers and native performance | Textual and binary interpreted NIL pass pointer allocation, indexed writes/reads, ownership cleanup, and decoder candidate discard; native behavior remains open | Equivalent native tests pass under sanitizers where available |
| Inline assembly | Optional accelerated CRC or transforms | Blocked safely: syntax is recognized, but compilation now rejects it because no backend lowering exists | Typed operands/clobbers, architecture guard, CPUID dispatch, disassembly inspection, and portable-oracle equivalence |
| Modules and generics | Separated codec layers and reusable bounded buffers | `main.ny` imports the reusable checked `codec.ny` module; generic bounded buffers are not yet used | A larger multi-module build and binary-library consumption work without hidden fallback or unchecked standard library |
| AI annotations | Intent, invariants, test links, governed context | Parsed in current examples; executable embedding and disclosure contract remain under review | Manifest/executable inspection proves exact retained metadata, size bounds, independent trust, and opt-in disclosure |
| Runtime logging | Attributable phase, limit, and failure records | Design work | Structured records omit pixels and paths by default and agree for human and machine clients |

## Route matrix

Each production slice passes in this order:

1. The Python oracle encodes, decodes, and rejects the committed vectors.
2. Ny implements the same operation in memory and is exercised by
   `nyinterpreter`; decoded pixels and deterministic bytes match the oracle.
3. `nycompiler` emits checked NIL and `nyinterpreter` runs that artifact with
   identical results.
4. Ny's native route performs real byte I/O and matches the same vectors.
5. An optional assembly path is enabled only on a detected compatible CPU and
   matches the portable Ny path for every vector and randomized corpus.

A passing parser or successful code generation does not substitute for runtime
behavior. A passing interpreter does not imply that the native route works.

## Evidence recorded 2026-09-09

The first Ny vertical slice is now observed working. The harness compiles
`src/main.ny` plus `src/codec.ny` without the standard library and without
`--no-typecheck`, once as textual NIL and once as binary NIL, and executes both
with `nyinterpreter`. Six Python differential tests establish:

- exact CRC32C check value `0xe3069283` and exact key/delta payload CRCs;
- byte-for-byte key payload equality for raw and solid edge tiles;
- byte-for-byte delta payload equality for unchanged and XOR-RLE tiles;
- exact pixel-RLE record bytes and deterministic tie behavior;
- exact reconstruction of both 5-by-3 oracle frames and the RLE vector; and
- structured rejection of short raw data, zero and overflowing runs, an
  unknown mode, a trailing byte, and a temporal mode in a key frame.

Run the evidence from `eidolon/` with `make check-ny` after `make sdk`, or set
`NY_COMPILER` and `NY_INTERPRETER` to a checked Ny build when developing the
two repositories together. The current local non-LLVM compiler reports
`Native backend (LLVM) is not compiled in this build` for `--native`; no native
result is claimed.

## Deliberate sequencing

The first Ny slice is an in-memory CRC32C plus raw/solid/pixel-RLE tile codec
using fixed input arrays and owned pointer buffers. It also includes the first
temporal step: unchanged and XOR-RLE tiles read only the explicit prior frame.
Complete file/frame records and the PPM CLI come next, using the new interpreted
byte-array file intrinsics. Native pointers and optional assembly follow the
portable implementation, not the other way around.

Language features without a natural codec role belong in focused Ny
conformance applications. They should not be forced into Eidolon merely to
claim coverage; the aggregate project test ledger can link those results.
