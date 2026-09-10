# Eidolon security and privacy contract

## Boundary

An Eidolon file is hostile rich input. Parsing belongs in a constrained
host-side tool today and eventually in an unprivileged vessel. Threshold, the
kernel, an interrupt handler, or another privileged recovery path must never
parse this container.

The reference decoder checks its complete input before returning frames. It
uses checked geometry arithmetic, explicit allocation budgets, exact record
counts, length-before-slice validation, known-mode enforcement, CRC32C over
headers and payloads, decoded-frame CRC32C, contiguous frame indexes, and
trailing-data rejection. Tests mutate framing, payloads, modes, runs, lengths,
and resource limits.

The reference CLI accepts only regular PPM and container input files. Reads are
bounded on the opened descriptor rather than trusting a prior path-size check,
so a growing file cannot make the process read beyond its configured byte
budget. Aggregate frame and encoded-payload limits are checked before the
corresponding allocations or buffer growth.

These checks reduce parser and accidental-corruption risk. Python memory safety
does not establish production isolation, and CRC32C provides no authenticity.
Signed provenance, if needed, belongs in a governed outer artifact such as a
future Reliquary rather than in an ad hoc codec flag.

## Capture policy

Framebuffer pixels may contain credentials, private messages, source code,
personal images, protected media, prompts, model output, or other sensitive
context. A valid image is not automatically safe to retain or transmit.

Eidolon therefore has no ambient capture behavior. A caller must explicitly
select each input frame and output path. The codec does not automatically
collect keyboard or pointer input, command text, window titles, accessibility
text, clipboard data, prompts, model context, object identities, or sigils.
Adding any of those would require a separate typed schema, disclosure policy,
retention rule, and architectural review; it must not be smuggled in as codec
metadata.

Current traces stay local development artifacts and must not enter Oracle
telemetry automatically. A future framebuffer familiar or compositor may
provide an explicitly bounded read-only capture surface under a narrow sigil.
The Oracle may receive only policy-approved artifacts with principal, purpose,
retention, and redaction decisions made outside the codec.

Human and machine clients must request the same capture rite and see the same
scope and effects. A machine client cannot infer capture authority from access
to Ny, the codec library, or an output directory.

## Decode and publication

A future streaming decoder needs two complete frame buffers or equivalent
transactional storage: a previously verified reference and a candidate output.
It must not expose a candidate surface to a renderer, consumer, or shared
memory recipient until all tile records and the decoded-frame CRC pass. On
failure it retains the last verified frame, discards candidate state, and
reports the failing frame and check without logging pixel contents.

Output creation should be failure-atomic. The reference CLI writes an encoded
file through a same-directory temporary followed by atomic replacement. Decode
builds a new staging directory and renames it only after every output PPM has
been written; it rejects a destination path, including a dangling symlink,
that exists before publication. These portable publication steps assume the
output parent is not concurrently writable by an untrusted principal; a future
vessel needs an exclusive transaction or platform no-replace primitive at that
boundary.

## Required future evidence

- Differential decode and byte-for-byte deterministic encode between the
  Python oracle and Ny interpreter route.
- The same conformance vectors through Ny's native route.
- Mutation and coverage-guided fuzzing under explicit memory and time budgets.
- Measured peak memory, decode time, compression ratio, and frame latency on
  named Anomalous traces.
- Capability and disclosure tests before any system capture rite exists.
- CPU feature gating and oracle equivalence before optimized assembly can run.
