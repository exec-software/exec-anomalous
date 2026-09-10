# Eidolon

Eidolon is an experimental lossless framebuffer-trace codec for Anomalous. It
is a real workload for bringing Ny to production readiness: exact byte layout,
checked arithmetic, bitwise CRC32C, tile prediction, temporal state, file I/O,
pointers, native compilation, and eventually constrained SIMD assembly all
have observable correctness criteria here.

The dependency-free Python implementation remains the independent reference
oracle. Ny now has a checked, portable in-memory vertical slice in
`src/codec.ny`: it encodes and decodes clipped raw, solid, pixel-RLE,
unchanged, and XOR-RLE tile records, computes CRC32C, enforces local geometry
and record bounds, and reports typed status values. Its conformance entry point
is compiled without `--no-typecheck` and run through both textual and binary
NIL under `nyinterpreter`; Python compares every encoded byte, decoded pixel,
mode decision, and rejection status.

This is not yet the complete product codec. The slice uses checked `i32` values
as logical octets around pointer-backed scratch/output buffers. It does not yet
encode the file and frame headers, expose a PPM/file CLI, establish native
octet and aggregate layout, or provide an optimized assembly path. The
[feature ledger](docs/ny-feature-ledger.md) records those boundaries and the
evidence needed to close them.

Eidolon is host-side development tooling today. It is not linked into
Threshold or the kernel, and no current Anomalous boot path parses the format.

## Try the reference codec

QEMU's monitor can produce binary P6 PPM screenshots with `screendump`. Given a
sequence of equally sized screenshots:

```sh
cd eidolon
make test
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

With a refreshed project SDK, exercise the Ny oracle comparison as well:

```sh
make check-ny
```

The test harness invokes `nycompiler` and `nyinterpreter` directly. It never
uses Python to produce the result attributed to Ny; Python only computes the
independent expected bytes and checks the Ny transcript.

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
   against the oracle through `nyinterpreter`. **First tile-payload slice
   complete for textual and binary NIL.**
3. Extend the Ny slice through complete file/frame records, byte streams, and a
   PPM/file CLI, then validate both interpreted NIL and native compilation
   routes against P6 inputs from QEMU.
4. Measure the existing unchanged/XOR temporal modes on Anomalous traces, then
   add predictors only where named-corpus evidence justifies their complexity.
5. Add an optional, CPU-gated optimized CRC or transform only after the portable
   Ny implementation remains the conformance authority.

Draft-1 `.eidolon` files are experimental test artifacts. They are not a stable
compatibility promise and should not contain sensitive framebuffer data.
