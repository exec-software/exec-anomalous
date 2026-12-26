# ADR 0171: Adopt Effigy as the native still-image codec direction

- Status: Proposed
- Date: 2026-12-22
- Builds on: ADRs 0006, 0017 and 0045

## Context

Image data entering Anomalous today is raw RGB8: the Rite display patch
(ADR 0024), the window-surface profile (ADR 0038), and the kernel framebuffer.
The only parsed image file is the strict P6 PPM subset in Eidolon, and PNG
appears solely as an externally produced screenshot with header-only checks.
There is no image decoder, no alpha at any boundary, and HDR, color
management, and alpha are recorded non-goals in ADRs 0017, 0026 and 0038.

Two structural problems with the existing still-image format family cannot be
patched away at the implementation layer:

1. **Embedded data by design.** PNG and its relatives make room for ancillary
   chunks, text profiles, ICC blobs, palettes, interlacing, and trailing
   payloads. The metadata, polyglot, and appended-data attack classes exist
   because the schema invites them. The threat model already treats embedded
   artifact context as untrusted even when well formed or signed.
2. **Transfer layered on afterwards.** Integrity, addressing, and compression
   are retrofitted through transport encodings and external containers rather
   than carried by the format. Meanwhile the world's dominant payloads are
   video and image transfer; a schema that cannot describe its own framing,
   ranges, and verification forces every transport to reinvent them.

PNG also cannot express HDR, and the RGB8 canonical boundary — correct for the
ADR 0024 proof — is not a promise about future color management. Anomalous has
the chance to define the still-image format before any decoder exists, with
nothing to preserve.

ADR 0017 already established the template: a codec draft with budgeted
fail-closed parsing, no privileged parser, CRC32C that is explicitly not
authenticity, and provenance deferred to a governed outer container. Eidolon
covers lossless framebuffer traces; no format covers general still images.

## Decision

Adopt **Effigy** as the working name and direction for the Anomalous native
still-image codec, specified in the
[exec-anomalous-grimoire-effigy](https://github.com/exec-software/exec-anomalous-grimoire-effigy)
repository, checked out at
[grimoire/effigy](../../grimoire/effigy/README.md) under the gigarepo layout
([ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)),
with the term recorded in [nomenclature](../nomenclature.md) as proposed.

The format's non-negotiable properties:

- **Four channels, always.** Packed RGBA with straight or premultiplied alpha
  declared file-wide; there is no RGB-only wire format.
- **HDR from draft 1.** Pixel formats `rgba8`, `rgba16_unorm`, `rgba16_float`
  and `rgba32_float`, with explicit transfer-function and color-primaries tags.
- **Transfer in the schema.** A fixed header followed by a fixed-size tile
  directory, absolute per-tile offsets, per-tile stored and decoded CRC32C,
  independent tiles for parallel transfer and decode, and a contiguous
  gap-free layout with no trailing bytes — so the file is self-delimiting,
  range-addressable, and verifiable in flight without any transport patching
  it on.
- **Compression in the schema.** Raw and zstd (RFC 8878) profiles per tile,
  replacing deflate; transfer layers must not re-compress.
- **No payload surface.** No metadata sections, ancillary chunks, palettes,
  interlacing modes, animation, or trailing data. What cannot be expressed
  cannot be smuggled.
- **Integrity, not authenticity.** CRC32C detects corruption; signatures,
  provenance, SBOMs, and disclosure policy belong to Reliquary (ADR 0006),
  following the ADR 0017 separation. Effigy must not grow codec flags that
  pretend otherwise.
- **The ADR 0017 parser doctrine applies verbatim:** budgets before
  arithmetic or allocation, unknown versions/flags/reserved fields fail
  closed, no privileged component parses the format, failures are structured
  and attributable without emitting pixel contents, and publication happens
  only after every check passes.

Foreign formats (PNG, JPEG, AVIF) become constrained import adapters: input
is accepted under the same hostile-input rules, output is Effigy. The Rite
RGB8 boundary and the ADR 0024 proof are unchanged; decoding Effigy to RGBA
or HDR surfaces is future work above that boundary.

The hostile-input corpus and acceptance gates are specified alongside the
draft in
[hostile-input-plan.md](../../grimoire/effigy/hostile-input-plan.md).

## Validation and limits

Nothing is implemented yet. This ADR records direction, name, and gates; the
byte layout remains an experimental draft that incompatible revisions may
replace while this record is Proposed.

Before this ADR may move to Accepted, and before any performance or security
claim leaves the notebook:

1. A reference oracle encodes and decodes the draft byte-exactly, with
   deterministic golden vectors.
2. The hostile-input plan's case inventory passes as rejection tests, and
   mutation plus coverage-guided fuzzing run under explicit memory and time
   budgets without a crash, unbounded allocation, or partial publication.
3. Compression ratio and encode/decode time are measured against PNG on a
   named corpus; "better than PNG" is a measurement result in a log, not a
   property of this document.
4. A decoder's isolation boundary is decided (host tool today, unprivileged
   vessel later) with the same never-parse-privileges rule as ADR 0017.

Explicit non-goals for draft 1: metadata carriers, EXIF/ICC/XMP, animation,
lossy coding, encryption, signatures, provenance, RGB-only encodings, and any
change to the Rite display ABI. Lossy coding, if ever wanted, is a separate
profile decision with its own measurement gate.

The
[Effigy draft log](../../notebook/Development/2026-12-22%20Effigy%20Format%20Draft%20Log.md)
records the evaluation, the reorganization this ADR sits in, and what remains
unknown.
