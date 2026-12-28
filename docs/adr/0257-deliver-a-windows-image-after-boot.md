# ADR 0257 — Deliver a Windows image after boot

- Status — Accepted for the GetKey x64 proof
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0255](0255-run-a-released-windows-utility-as-a-serial-peer.md) and [0256](0256-plan-a-windows-image-in-a-ny-user-task.md)

## Context

[ADR 0256](0256-plan-a-windows-image-in-a-ny-user-task.md) put PE parsing
and import resolution in an isolated Ny task. The build still linked the
complete executable into the kernel. Even a refusal test required changing
the boot disk. We need to build without the publisher's file and show that
the guest inspects and runs the bytes supplied to that particular boot.

## Decision

Keep the existing optional `ny_planned_peer_test` profile. Its disk carries
the Ny planner, the native template with empty destinations, the independent
placement policy and a 32-byte digest of the reviewed release. The
[packaging check](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/plan/package.sh) reads the linked
digest and planner back from kernel read-only data and verifies the template
before saving the disk and its accompanying files.

### Receive one file

After `kernel.ny_vessel.ready`, read one binary frame from COM1. Reuse the
serial driver with a limit of one million polls per header, body, trailer
and key. These machine-to-machine transfers start with all input already
staged on the host. The longer interactive setup budget stays unchanged.
The length check precedes the body read.

| Field | Bytes | Required value |
| --- | ---: | --- |
| Version | 4 | ASCII `NYI1` |
| Length | 4 | Little-endian unsigned 9,864 |
| File | 9,864 | Complete PE, including bytes outside the loaded ranges |
| Trailer | 4 | ASCII `END1` |

The [receiver](../../kernel/src/arch/x86_64/ny_peer_plan.rs) fills a fixed
slice in three supervisor-only pages. The sender cannot choose an allocation
size. Neither a zero byte nor a copy of the trailer inside the body ends
the transfer.

### Admit and release

Give the planner a separate, non-executable copy. After it exits, verify
that copy, retire the task and check its seven proposed transfers as in
ADR 0256. Checking the proposal first keeps failures in name lookup and
placement distinguishable. A matching proposal alone cannot authorize
execution. The [supervisor](../../kernel/src/arch/x86_64/ny_vessel_planner.rs)
also hashes the complete original buffer and compares the result with
the linked digest before creating the peer.

Use the workspace's pinned `sha2` implementation with default features
disabled and the software backend. Only the planned peer test enables
this kernel dependency. It gives the freestanding guest a whole-file
identity check without another digest implementation or a dependency on
host CPU feature detection. The digest identifies one accepted file.
There is no certificate validation or general publisher trust policy.

On success emit `kernel.ny_vessel.image.accepted` with the transport,
length and computed digest. The driver checks that record before sending
one printable key. Populate the peer from the original bytes and approved
bindings, then check the mapped image. Keep all borrows within the source
lease. Clear, verify and release it on success or refusal. Check frame
accounting on refusal. Emit `kernel.ny_vessel.image.prepared` only after
the source has been released. The existing six runs still check recovery.

### Build and launch separately

Extend the existing Djinn adapter and shell driver with separate image and
launch commands. Launch copies seven named data files into a private run,
compares their hashes with the build manifest and performs the hosted Ny
inspection of the supplied file. Use trusted locally built bundles. This
manifest detects accidental changes and carries no signature.

The existing Rust xtask transcript checker handles the two additional
records so the boot, task and cleanup checks stay common across profiles.
Older transcript formats remain separate. Dispatch these read-only Ny
vessel and peer checks alongside the other host inspectors. They read
only the file named by the caller. Acquiring the workspace build lock
made verification of a completed launch fail whenever a separate image
build was active. Commands that create or modify shared artifacts still
require that lock. The PE reader and resolver
remain in Ny. This adds no public Dimension operation or service.

## Tradeoffs

The same disk now supports positive and negative tests without a rebuild.
This costs three temporary supervisor pages, serial transfer time and a
whole-file hash. The COM1 protocol handles one file per boot. It supplies
no guest filesystem, generic program selection or Windows process
environment. The pinned release, fixed RX placement and five bindings
remain specific to this proof.

## Verification

Use the [separate build and launch commands](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#build-once-and-launch-a-separate-file).
Build with `ANOMALOUS_GETKEY_EXE` set to a missing file and the hosted
SDK unset. Launch twice with different keys, compare the disk hashes and
replay a successful 50-record transcript. With a concurrent build holding
the workspace lock, verify that replay succeeds, a changed log fails and
a second image build still refuses the lock. Run the guest smoke test and
compare the printable sweep with Wine. Require all seven refusal cases to
stop before GetKey entry. See the [measurements](../../notebook/Development/2026-12-27%20GetKey%20external%20image.md).

```sh
cargo test --locked -p kernel --lib ny_peer_plan
cargo test --locked -p xtask ny_vessel
./djinn run -- ny-vessel-smoke
./djinn run -- normal-exclusion
```
