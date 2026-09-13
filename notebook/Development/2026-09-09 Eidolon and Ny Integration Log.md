---
title: "Eidolon and Ny Integration Log"
date: 2026-09-09
tags: [eidolon, ny, codec, sdk, framebuffer, experiment]
status: active
domain: tooling
---

# Eidolon and Ny integration log

## Direction

The serious Ny proving project belongs in Anomalous rather than beside it.
Eidolon is a lossless framebuffer-trace codec: an immediately useful host tool
for QEMU visual evidence and a future candidate for governed display, recovery,
and Oracle artifacts. Proposed ADRs 0016 and 0017 hold the normative language,
SDK, format, isolation, and privacy decisions while they remain under review.

The key architectural fit is not only performance. Both projects treat runtime
diagnostics and AI-facing context as designed data rather than incidental text.
Ny annotations could eventually carry codec invariants, schema identities, and
test-vector links into a Reliquary, but code and embedded context need
independent trust, provenance, disclosure, retention, and stripping policy.
That should be proved with an inspection tool before the metadata grows.

## Initial implementation

The first checked implementation is a standard-library-only Python oracle under
`eidolon/reference`. Experimental draft 1 has fixed little-endian file and frame
headers, RGB8 geometry, rational timing, 16-by-16 default tiles, raw, solid,
pixel-RLE, unchanged, and XOR-RLE modes, and CRC32C for headers, payloads, and
decoded frames. It is deterministic for identical inputs and options.

The decoder treats all wire values as hostile. It checks arithmetic and local
budgets before allocation, validates exact frame and tile structure, forbids
unknown modes and flags, rejects trailing bytes, and returns no frames until the
entire trace is checked. This whole-trace behavior is safe enough for the first
oracle but bounds useful duration through its total-output limit. A future
streaming API should preserve a last-verified reference and isolated candidate
buffer so one corrupt frame cannot become visible.

The first corpus is deliberately small and committed as pixels plus a golden
container digest rather than an opaque generated binary. Tests also build edge
tiles, temporal changes, CRC-valid structural corruption, zero-length runs,
resource-limit failures, and a CLI PPM round trip.

## SDK contract

Eidolon refreshes Ny from the sibling checkout into ignored immutable
generations under `eidolon/.sdk`. `eidolon/sdk` is an atomically changed symlink.
The SDK root contains all canonical `ny*` tools directly, with `nyinterpreter`
as the sole runtime name and no `bin/` indirection. `nylib`, `nystd`, compiled
docs, manifest, and license complete the payload.

Strict standard-library compilation is intentional. If any `nystd` module
cannot produce checked binary NIL, refresh fails and the previous generation
remains active. An unchecked SDK would hide exactly the incomplete language
surface Eidolon is meant to find.

## Observed Ny gates

The initial audit found declarations for byte and handle APIs without complete
runtime behavior, route-inconsistent byte-width and pointer semantics, missing
native argument/file behavior, and partial aggregate and result lowering. At
that checkpoint the honest Ny entry point reported that it was not an encoder.
Inline-assembly syntax is now recognized but compile-rejected fail-closed
because no backend lowering exists; no emitted behavior is claimed. The feature
ledger maps each blocker to a codec test instead of guessing around it.

The first implementation slice should be portable in-memory CRC32C and keyframe
tile coding through `nyinterpreter`. File I/O follows true octets. Native code
follows interpreter cross-conformance. Assembly follows portable Ny plus CPU
feature dispatch and disassembly inspection.

## Interpreted vertical slice observed

On 2026-09-09 the placeholder entry point was replaced by a reusable Ny codec
module and a deterministic conformance entry point. The slice implements
table-free CRC32C plus clipped raw, solid, pixel-RLE, unchanged, and XOR-RLE
tile selection, emission, and strict decode. It uses Ny arrays for caller-owned
frames, pointer-backed candidate and payload buffers, structs for owned results
and tile geometry, enums for wire modes and attributable failures, and bitwise
operations for CRC and temporal deltas.

The fixture is useful because it is small without being trivial: the key frame
chooses raw/raw/raw/solid across four clipped tiles, and the delta frame chooses
XOR-RLE/unchanged/unchanged/solid. A separate four-pixel vector forces
pixel-RLE. The Python harness independently extracts the oracle payloads and
compares every Ny-emitted byte rather than trusting a Ny self-test message.

Observed command:

```sh
NY_COMPILER=/home/execute/exec/code/exec-ny/build/cmake/bin/nycompiler \
NY_INTERPRETER=/home/execute/exec/code/exec-ny/build/cmake/bin/nyinterpreter \
python3 -m unittest discover -s tests -p 'test_ny_codec.py' -v
```

All six differential tests passed through both textual and binary NIL. The
portable CRC returned `0xe3069283`; key and delta payload bytes and CRCs matched
the oracle; all decoded pixels matched; and malformed lengths, runs, modes,
trailing data, and temporal misuse produced the expected typed statuses. The
Ny compilation did not use `--no-typecheck`.

During the same toolchain iteration, `nyinterpreter` gained real whole-file
`array<u8>` reads and writes plus interpreter argument access. Eidolon has not
yet claimed that work as a file codec: its current public slice intentionally
uses range-checked `i32` logical octets around pointer buffers, and complete
file/frame records are still absent. The next falsifiable step is to emit and
consume one complete draft-1 container through the Ny byte APIs, then compare
the file itself and decoded PPM raster against Python. The current compiler used
for this run has LLVM disabled, so native behavior remains unobserved.

## Integration audit and resource hardening

Later on 2026-09-09, a bounded audit tightened the reference tool without
changing draft-1 bytes. PPM and container inputs are now opened as regular
files and read with a hard maximum on the opened descriptor, so a special or
growing input cannot evade a path-size check. Aggregate decoded-frame and
incremental encoded-payload budgets are checked before materialization or
buffer growth. Wire-width inputs now reject non-integer values with the codec's
structured exception rather than leaking a `struct` failure.

**Observed:** `make test` passed 26 tests: 20 Python oracle/CLI tests and the six
Ny differential tests discovered through the sibling non-LLVM build. The added
tests cover pre-materialization aggregate rejection, strict wire integer types,
pixel-RLE zero/underfill/overflow rejection, nonblocking refusal of a FIFO,
private-path redaction on failure, and dangling output-symlink refusal.
`python3 -m py_compile reference/*.py tests/*.py` and
`bash -n tools/refresh_ny_sdk.sh` also passed. An ad hoc, uncommitted
`python3 -` diagnostic (size/option seed `0xe1d010`, so not retained as
conformance evidence) completed 1,000 randomized small-frame round trips and
5,000 malformed-input decodes without an unexpected exception.

## Vendored SDK activation observed

On 2026-09-13, `make -C eidolon sdk` built and activated clean Ny revision
`7ecb2568ff742850284280c8782e36c1df62a82e`. The build detected LLVM 18.1.3
and passed all 124 registered Ny CTests before publication. The immutable
generation is
`18302cceefd3c36994274bc91591678fa6881ca3e15e96b6c968875e6a97c505`;
`eidolon/sdk` points to it under `.sdk/versions`.

The manifest records a clean source tree, 63 standard-library source files,
15 strictly checked logical modules, 77 binary library artifacts, and 17 HTML
documentation pages. The SDK root contains `nycompiler`, `nyinterpreter`,
`nyassembler`, `nylinker`, `nylsp`, `nydebugger`, `nyschema`, and `nyagent`
directly, followed by `nylib`, `nystd`, `docs`, `manifest.json`, and `LICENSE`.
There is no `bin/` indirection or retired runtime alias.

`make -C eidolon check` then passed all 26 codec tests using that activation;
the six Ny differential tests also passed independently through the SDK-local
compiler and interpreter. This closes the refresh and interpreter integration
gates. The current Eidolon Ny slice still intentionally tests textual and
binary NIL execution rather than claiming native codec parity or optimized
inline assembly; those remain explicit next stages.

## Conformance transcript idea

The machine-readable numeric transcript used by the first harness is a useful
pattern beyond this fixture: each route can project the same named evidence
(payload bytes, mode decisions, CRCs, rejection categories) while an external
driver owns comparison and provenance. A later harness could encode that
projection as bounded NyData with compiler/SDK manifest identity and corpus
digest. It should remain test evidence rather than a second codec API, and it
must never include ambient pixels, private paths, prompts, or model context.

## Open questions

- Should a streaming trace permit independently recoverable frame groups, and
  what exact state may survive a damaged group?
- Which display surface owns pixel normalization before capture when Anomalous
  supports formats beyond RGB8?
- Should frame timing remain rational ticks or bind to an attributable Anomalous
  monotonic timebase identity in a later revision?
- Which context annotations materially improve machine repair without leaking
  private source or making executables too large?
- When real traces exist, do palettes, spatial predictors, or motion search earn
  their complexity under measured ratio and latency?
- Can an Eidolon payload be chunked inside Reliquary without making either
  parser depend on the other's optional features?
