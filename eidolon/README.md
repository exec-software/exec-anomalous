# Eidolon

Eidolon is an experimental lossless framebuffer-trace codec for Anomalous. It
is a real workload for bringing Ny to production readiness: exact byte layout,
checked arithmetic, bitwise CRC32C, tile prediction, temporal state, file I/O,
pointers, native compilation, and eventually constrained SIMD assembly all
have observable correctness criteria here.

The dependency-free Python implementation remains the independent reference
oracle. Ny now implements the complete interpreted draft-1 data path:
`src/codec.ny` owns tile coding, `src/format.ny` owns file and frame records,
`src/ppm.ny` owns strict P6 parsing and emission, and `src/cli.ny` connects
bounded regular-file reads and atomic output to real process arguments. The
sources compile without `--no-typecheck` and run through both textual and
binary NIL under `nyinterpreter`; Python compares complete container bytes,
decoded PPM pixels, mode counts, and rejection statuses.

This is a complete interpreted milestone, not yet the final product codec. The
portable implementation still uses checked `i32` values as logical octets
inside the codec, with exact `array<u8>` conversion at file boundaries. Its
interpreter profile caps each frame, payload, container, and total decoded
output at 1 MiB. These are logical-byte acceptance limits, not RSS limits:
generic VM values and transient arrays make current memory use much larger.
The profile still accepts one 640-by-480 RGB8 frame with default tiles. Native
byte/file CLI behavior, a multi-output atomic directory transaction, streaming
handles, and an optimized assembly path remain open. The
[feature ledger](docs/ny-feature-ledger.md) records the measurements and the
evidence needed to close those boundaries.

Eidolon is host-side development tooling today. It is not linked into
Threshold or the kernel, and no current Anomalous boot path parses the format.

## Try the reference codec

QEMU's monitor can produce binary P6 PPM screenshots with `screendump`. Given a
sequence of equally sized screenshots:

```sh
cd eidolon
make test-reference
python3 -m reference.cli encode trace.eidolon frame-000.ppm frame-001.ppm
python3 -m reference.cli inspect trace.eidolon
python3 -m reference.cli decode trace.eidolon decoded-frames
cmp frame-000.ppm decoded-frames/frame-000000.ppm
```

Encoding is deterministic for identical pixels, geometry, timing, tile size,
and keyframe interval. Decoding checks every header, length, mode, CRC, resource
budget, frame index, and trailing byte before returning a trace. See the
[draft format](docs/format-draft-1.md) and
[security and privacy contract](docs/security-and-privacy.md).

Refresh the project SDK before running the Ny or complete test suites, then
exercise the Ny oracle comparison as well:

```sh
make sdk
make check-ny
make check-ny-native
make test
```

The test harness invokes `nycompiler` and `nyinterpreter` directly. It never
uses Python to produce the result attributed to Ny; Python only computes the
independent expected bytes and checks the Ny transcript. `check-ny` includes
the JIT/AOT tests; `check-ny-native` isolates those two routes. They report
skipped only when `nycompiler` explicitly identifies an LLVM-disabled build.

Build both inspectable Ny CLI routes and invoke either artifact directly:

```sh
make ny-cli
sdk/nyinterpreter --no-ai build/ny/eidolon-cli.text.nil -- \
    encode trace.eidolon frame-000.ppm frame-001.ppm
sdk/nyinterpreter --no-ai build/ny/eidolon-cli.binary.nil -- \
    inspect trace.eidolon
sdk/nyinterpreter --no-ai build/ny/eidolon-cli.binary.nil -- \
    decode-frame trace.eidolon 1 frame-000001.ppm
```

`encode` validates every input before atomically replacing one output
container. `inspect` is read-only. `decode-frame` validates the complete trace
before atomically publishing one requested canonical P6 file and refuses any
pre-existing output entry. Selecting one output per invocation is intentional:
Ny does not yet expose the directory transaction needed to promise all-or-none
publication of many PPM files.

## Project-local Ny SDK

Refresh the SDK from the sibling `exec-ny` checkout:

```sh
make sdk
```

Override that checkout with `NY_REPO_DIR=/absolute/path/to/exec-ny make sdk`.
The builder stages an immutable generation under `eidolon/.sdk/versions/` and
atomically activates `eidolon/sdk` as a symlink only after the full SDK passes
validation. Both generated paths are ignored by Git.

The activated SDK contract is exact:

```text
sdk/
├── nycompiler
├── nyinterpreter
├── nyassembler
├── nylinker
├── nylsp
├── nydebugger
├── nyschema
├── nyagent
├── nylib/          compiled standard-library .nil modules
├── nystd/          standard-library .ny source
├── docs/           compiled HTML documentation
├── manifest.json
└── LICENSE
```

There is no `bin/` directory and no retired runtime compatibility alias. SDK
creation is strict: if any standard-library source fails checked compilation,
no incomplete generation becomes active.

## Milestones

1. Keep the Python oracle and golden vector deterministic and hostile-input
   tested. **Active and checked.**
2. Implement an in-memory Ny encoder and decoder and cross-check every result
   against the oracle through `nyinterpreter`. **The tile-payload slice now
   passes textual NIL, binary NIL, LLVM JIT, and LLVM AOT against one parsed
   oracle; native struct lifetime cleanup remains open.**
3. Extend the Ny slice through complete file/frame records and a PPM/file CLI.
   **Complete for textual and binary interpreted NIL with bounded no-follow
   input and atomic single-file output; the byte/file CLI remains interpreted,
   and native and streaming routes remain.**
4. Measure the existing unchanged/XOR temporal modes on Anomalous traces, then
   add predictors only where named-corpus evidence justifies their complexity.
5. Add an optional, CPU-gated optimized CRC or transform only after the portable
   Ny implementation remains the conformance authority.

Draft-1 `.eidolon` files are experimental test artifacts. They are not a stable
compatibility promise and should not contain sensitive framebuffer data.
