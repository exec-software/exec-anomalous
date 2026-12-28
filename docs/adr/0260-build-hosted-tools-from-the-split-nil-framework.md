# ADR 0260 — Build hosted tools from the split NIL framework

Accepted 2026-12-28 for Djinn and Uniscreen development.

## Context

The NIL framework now assembles its compiler, runtime, standard library
and other tools from [pinned source units](https://github.com/exec-software/exec-nilf/blob/master/nilf.units.json).
The host SDK can change independently of the freestanding guest. The
default Anomalous setup also omits some sources that a desktop boot needs.

## Decision

Build the host SDK after Djinn initializes the pinned source units. Allow Djinn to bootstrap
from that installed SDK or the compiler and standard library in a built
tree. Qualify ambiguous Matrix calls against the I/O module. Keep the
Linux preview's display provider selection consistent with Oculus.

Check the source units needed by each desktop target before invoking its
tools. A guest image needs Oculus, Radeon, EDID and Atoma plus the mounted
Cargo workspace members that xtask resolves. The strict VM proofs need
only Oculus and Atoma. The CPU raster tests invoke rustc directly, so
they need only the workspace service that owns the renderer.
Continue checking the guest runtime against its own artifact manifest.

## Consequences

The hosted and guest SDKs may occupy separate installations. This allows
host upgrades while retaining the tested guest ABI. Replacing the guest
runtime with the latest hosted SDK would invalidate the guest evidence.
Requiring every dependency for every test would also make the standalone
renderer depend on unrelated display drivers.

## Verification

Follow the [runtime guide](../optional-runtime.md) to build the host SDK.
Rebuild Djinn from the source checkout and installed SDK, compare the
executables and run the [provider tests](../djinn.md). Run the hosted
desk and profile tests, then build the guest with its own pinned runtime
and run the Uniscreen QEMU scenarios.
