# Ny feature ledger for Eidolon

## Purpose

Eidolon is a production-shaped language proving ground, not a syntax showcase.
Every Ny feature below has a codec responsibility, an observable oracle, and a
route-specific gate. Features that cannot yet meet the contract remain blocked
rather than being replaced with unchecked casts or no-op placeholders.

This ledger began with the toolchain state observed on 2026-09-09 and includes
the next complete-file observation from 2026-09-13. It is not a permanent
statement about Ny; update it only with a reproducer and evidence.

| Capability | Eidolon responsibility | Current state | Completion evidence |
| --- | --- | --- | --- |
| Fixed-width octets | Headers, pixels, CRC input, exact file bytes | Interpreted file boundaries now use exact `array<u8>` while the portable codec deliberately uses range-checked `i32` logical octets and `ptr<i32>` scratch buffers; complete containers and PPMs match the oracle byte-for-byte | Replace logical octets with a proved native-width representation and pass the same corpus through native files and ABI calls |
| Checked integer arithmetic | Geometry, offsets, allocation budgets | The interpreted complete-container path bounds PPM headers, geometry, frame bytes, tile count, aggregate decoded bytes, payloads, container bytes, offsets, and runs before use; each logical-byte budget is now 1 MiB, but these checks do not measure VM RSS | Overflow and boundary vectors agree in compiler, `nyinterpreter`, and native execution, backed by accurate VM allocation accounting |
| Arrays and indexing | Frame and tile buffers | Textual and binary interpreted NIL reproduce complete multi-frame traces and canonical PPMs; the in-memory tile slice also matches through LLVM JIT/AOT using word arrays | Byte-specialized arrays pass the complete file corpus on interpreted and native routes |
| Bitwise operators | CRC32C and XOR prediction | CRC32C and XOR/pixel modes match the oracle in textual NIL, binary NIL, LLVM JIT, and LLVM AOT for the in-memory tile slice | The same vectors pass the complete native file route and randomized differential testing |
| Structs and enums | File/frame headers, modes, typed failures | Interpreted complete records pass; tile-choice and result structs pass the bounded JIT/AOT corpus, but a native returned-struct lifetime leak remains open | Complete encode/decode conformance under leak checking with no representation-dependent casts |
| Results and propagation | Recoverable parser and I/O failure | The CLI exhaustively matches secure-I/O `Result` values and maps pure codec/parser status enums to path-redacted process failures; general `?` lowering is still not used or claimed | Native route preserves every malformed-vector category and never publishes partial output |
| Byte file I/O | PPM and `.eidolon` streaming | Complete for interpreted whole-file use: bounded no-follow regular reads reject special files and growth, atomic writes reject symlink/reparse points, encode replaces one container, and decode publishes one new PPM; stream handles and an atomic multi-file directory transaction remain incomplete | Partial-write, flush, close, size-limit, and transaction tests pass on native and streaming routes |
| Process arguments | Safe CLI paths and options | The interpreted CLI accepts exact argument vectors for `encode`, `inspect`, and `decode-frame`; failures disclose only operation, stage, and numeric status | Native CLI accepts the same vectors without reparsing shell text |
| Pointers and allocation | Bounded scratch buffers and native performance | Word-pointer allocation and indexed access match the tile oracle in textual NIL, binary NIL, LLVM JIT, and LLVM AOT; the complete native CLI and returned-struct lifetime cleanup remain open | Complete native file tests pass under sanitizers and leak checking where available |
| Inline assembly | Optional accelerated CRC or transforms | Blocked safely: syntax is recognized, but compilation now rejects it because no backend lowering exists | Typed operands/clobbers, architecture guard, CPUID dispatch, disassembly inspection, and portable-oracle equivalence |
| Modules and generics | Separated codec layers and reusable bounded buffers | The strict CLI build composes `cli.ny`, `format.ny`, `ppm.ny`, and `codec.ny` with active SDK modules; generic bounded buffers are not yet used | Binary-library consumption and a generic bounded-buffer abstraction work without hidden fallback |
| AI annotations | Intent, invariants, test links, governed context | Parsed in current examples; executable embedding and disclosure contract remain under review | Manifest/executable inspection proves exact retained metadata, size bounds, independent trust, and opt-in disclosure |
| Runtime logging | Attributable phase, limit, and failure records | CLI success is stable key/value output and failures contain operation, stage, and numeric status without paths or pixels; this bounded projection is not yet the structured runtime-logging design | Versioned structured records agree for human and machine clients and carry trace attribution without private payloads |

## Route matrix

Each production slice passes in this order:

1. The Python oracle encodes, decodes, and rejects the committed vectors.
2. Ny implements the same operation in memory and is exercised by
   `nyinterpreter`; decoded pixels and deterministic bytes match the oracle.
3. `nycompiler` emits checked NIL and `nyinterpreter` runs that artifact with
   identical results.
4. Ny's native route must perform the same bounded, no-follow and atomic byte
   I/O and match the same vectors.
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
`NY_COMPILER`, `NY_INTERPRETER`, and `NY_STDLIB` to one checked Ny build and
source tree when developing the two repositories together. Explicit overrides
fail closed when missing or unusable, and the harness prints the resolved tool
paths and executable SHA-256 values. It attempts LLVM JIT and AOT and skips
those two named tests only when the compiler emits its explicit LLVM-disabled
diagnostic.

## Native in-memory tile evidence observed 2026-09-13

An LLVM-capable Ny build now runs `src/main.ny` plus `src/codec.ny` through JIT
and AOT. Both native routes produce the same parsed evidence map as textual and
binary NIL: CRCs, payload bytes, mode choices, decoded pixels, and malformed
tile statuses all match. This exercises native structs, enums, `array<i32>`,
`ptr<i32>`, allocation, indexing, and bitwise work in one bounded application.

It does not establish a native Eidolon file CLI. Byte-specialized arrays,
secure byte-file intrinsics, arguments, complete `format.ny` records, and PPM
publication still need their own native route. A known lifetime leak involving
returned native structs also remains; the small conformance process completes,
but a long-running codec cannot claim safe aggregate ownership until leak
checking closes it.

## Complete interpreted file milestone observed 2026-09-13

The next vertical slice now parses real bounded P6 inputs, deterministically
encodes complete file and frame records, validates complete hostile containers,
reports inspect metadata and mode counts, selects any verified frame, and
atomically publishes one canonical P6 output. The CLI commands are `encode`,
`inspect`, and `decode-frame`; the last deliberately publishes one file per
invocation because Ny does not yet expose an atomic directory transaction.

Nine integration tests compile the four-module CLI with strict checking as
both textual and binary NIL. They establish byte-identical multi-frame encode
against the Python oracle, exact decoded PPMs for every frame, exact mode
histograms, full-width unsigned timestamp/timing validation, a shared inclusive
4096-byte PPM-header boundary, and matching
rejection of file CRC, payload CRC, unknown mode, decoded CRC, timestamp
regression, zero/max geometry and frame counts, file/frame flags, zero duration,
uncompressed and maximum payload sizes, truncated headers, and trailing-data
mutations. Security cases prove nonblocking FIFO
rejection, no-follow input, path-redacted failures, no-replace output including
dangling symlinks, and refusal to replace an output symlink even when encode
otherwise permits replacement. The Python publication oracle additionally
proves exact POSIX mode-0600 files and a mode-0700 decoded directory under
`umask 0777`, with no ordinary-path staging orphan.

Two compiler defects appeared and were fixed in the same Ny iteration.
`while offset < item.finish` in the PPM decimal loop was parsed as a generic
argument list and reported `Expected '>' after generic arguments`. A bounded
type-lookahead fix now accepts the natural comparison and the full suite passes
with it restored. Separately, same-named helpers in different modules were
resolved to the wrong function in emitted NIL even when source-qualified. Ny's
module-aware lookup was repaired and its exact textual and binary NIL reproducer
now passes. Eidolon retains the clearer unique `trace_status_code`,
`ppm_status_code`, and `failed_trace_*` names by choice, not as an application
blocker. Both defects have minimal reproducers in the integration notebook and
belong in Ny compiler regression tests rather than being normalized as language
behavior.

## Interpreter memory profile observed 2026-09-13

GNU `/usr/bin/time -v` measured the textual-NIL CLI on patterned RGB8 inputs:

| Operation | Logical input/output | Maximum RSS |
| --- | ---: | ---: |
| Encode 320×200, one frame | 192,000-byte raster; 193,392-byte container | 119,384 KiB |
| Encode 640×480, one frame | 921,600-byte raster; 927,692-byte container | 477,748 KiB |
| Inspect that 640×480 trace | 927,692-byte container | 477,200 KiB |
| Decode that 640×480 trace | 921,615-byte PPM | 624,612 KiB |

The prior 16/32/64 MiB logical limits could therefore imply unsafe multi-GiB
resident memory. The interpreted profile now caps frame, payload, container,
and aggregate decoded logical bytes at 1 MiB each. It deliberately retains one
practical 640×480 default-tile framebuffer case, but it is not an RSS bound or
a production-size promise. Both NIL routes reject a 1 MiB plus one byte
container at the bounded read before decoding. Ny needs byte-specialized array
storage, fewer transient whole-buffer copies, and accurate VM allocation
accounting before this profile can be raised responsibly.

## Deliberate sequencing

The interpreted portable path now spans CRC32C, all draft-1 tile modes, complete
records, strict PPM, hostile decode, arguments, and secure whole-file I/O.
Native octets and aggregates, streaming, a multi-output transaction, and
optional assembly follow this portable oracle; they are not inferred from
interpreter success.

Language features without a natural codec role belong in focused Ny
conformance applications. They should not be forced into Eidolon merely to
claim coverage; the aggregate project test ledger can link those results.
