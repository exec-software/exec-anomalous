# Optional language runtime and reference inputs

The public home for Ny and Matrix is the
[NIL Framework](https://github.com/exec-software/exec-nilf).
Some older Anomalous language experiments retain a historical SDK
contract with `nycompiler`, `nyinterpreter`, `nyassembler`, and `nylinker` plus
`nystd/` and `nylib/`. The current public NIL SDK uses different command names
and layout. Copying or renaming binaries cannot satisfy a version pin.

The current Rust kernel, Threshold boot loader, and Python Eidolon reference
remain available independently. Ny is the official future language direction;
privileged migration still requires the accepted contracts and validation gates.
Oculus provides an opt-in desktop guest. Archon remains experimental.

## Uniscreen guest

Initialize the display and agent packages with
`git submodule update --init vesper/radeon vesper/edid vessels/atoma`.
Their portable Ny sources enter the guest. Linux hardware checks use a
separate host SDK and are optional.

Use the same immutable `runtime/` generation as the freestanding Ny rite
vessel. The [artifact checker](../tools/xtask/src/ny_vessel_artifact.rs)
pins the manifest SHA-256
`7292b787e330aae54f4fe172f03ea436cfba09f7dae70546545c2d4eb40370ea`,
the compiler and assembler, and `nillib/native/libnilruntime_freestanding.a`.
Run `cargo xtask ny-vessel-inspect` to check this installation. The
Uniscreen targets compile without the standard library and reject a changed
toolchain or unexpected native imports. The Linux preview uses a
[separate host SDK](../oculus/README.md).

## Historical SDK route

If you maintain a compatible source checkout implementing the documented legacy
SDK builder contract, select it explicitly:

```sh
NY_REPO_DIR=/path/to/compatible-sdk-source ./scripts/refresh-ny-runtime.sh
```

The script invokes that trusted checkout's `scripts/build-sdk.sh` and validator.
It defaults to clean source and running the toolchain tests. An explicit
`NY_ALLOW_DIRTY_SOURCE=ON` requests a development SDK and must be reported as such.
Generated `runtime/` and `.runtime/` directories are ignored and never published.
No sibling checkout is selected automatically. Until a public-NIL adapter is
implemented and qualified, the historical route is optional research tooling,
not a complete public installation path.

## External application comparisons

`scripts/native-application-reference.cjs` and
`scripts/native-document-reference.cjs` compare bounded contracts against a
separately installed [Antimatter checkout](https://github.com/exec-software/exec-antimatter).
Pass its path explicitly as their first argument. They load that checkout's
build dependencies and selected source; run them only against a trusted source
version. They are optional comparison harnesses, not part of Threshold boot.
Recorded historical comparisons do not guarantee that the latest Antimatter
source still satisfies an earlier reference contract.

Linux-loader proofs likewise need the exact externally provisioned files and
hashes recorded in their proof configuration. No host executable, system
library, SDK, model weight, or generated guest image is included in this source
release. See the development guide and each runner's validation contract.
