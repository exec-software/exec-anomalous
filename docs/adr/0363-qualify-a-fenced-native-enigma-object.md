# ADR 0363 — Qualify a fenced native Enigma object

Proposed for a disposable x86-64 QEMU proof.

## Context

Enigma publishes record data and authority changes together. Recovery that
selects an older value after the newest publication fails validation could
restore an older permission state. The [native setup fixture](0219-qualify-durable-native-antimatter-setup.md)
provides 444 opaque bytes. One hosted Studio preference needs more space
even before its first data write. The [existing PIO transport](0063-prove-native-durable-document-storage.md)
can move complete sectors and observe ATA flush completion.

## Decision

Use one opt-in kernel coordinator on a dedicated 1 MiB secondary IDE
disk. Require exact 512-byte logical sectors and restrict the adapter to
LBAs 32 through 50. The first sector is a read-only provisioning header.
The remaining sectors hold two sets of eight data sectors and one
publication marker. Each value has an exact length from zero through
4,096 bytes. A fresh disk has no value. A published zero-length value has
a generation and is present.

The controller supplies a live task identity, including its incarnation.
The mounted owner grants one boot-local writer at a time and checks its
lease and expected durable generation before touching the disk. After
retirement, a successor receives a new lease. Disk metadata carries no
task identity or grant. The profile exposes no block operation, syscall
or guest service.

Write the zero-padded inactive data slot and flush it. Then write a
generation-bound marker and flush again. Confirm the published marker
and exact padded value before acknowledging. If staging fails before
the first marker attempt, the write is unpublished. A failure from the
marker attempt through verification means the outcome is unknown. Both
outcomes quarantine the mounted owner and prevent additional I/O. The
coordinator cannot drop the ATA owner and reacquire it in the same boot.

On a cold mount, verify the provisioning header and both markers before
selecting the newest publication. A lone marker must be generation one
in the first slot. Two markers must have adjacent generations and
correct slot parity. A nonzero invalid marker, unreadable medium, or
corrupt selected value stops recovery. An older data slot may contain
partial staging from a subsequent write, so an older marker does not
cause that slot to be read. Mounting performs no writes.

## Consequences and alternatives

The exact 4 KiB budget covers the measured single-preference Studio
fixture. General Enigma stores require a different capacity plan. This
proof keeps the owner and fixed disk transport on the existing kernel
side of the boundary. The development runner extends the existing Rust
xtask so image construction, disposable disk attachment, deadlines and
serial verification use the existing QEMU helpers.

Fail-closed recovery can require operator intervention after a torn
marker. Automatically picking the older slot would trade availability
for the possibility of restoring older authority. CRC32C detects
accidental corruption. The storage model trusts an exclusive backend to
honor flushes and preserve completed marker sectors. It cannot detect
replacement of the entire disk by an older valid image or silent
erasure of the second marker from a generation-two disk. Physical
power-loss and hostile media are outside the qualification.

## Verification

```sh
cargo test --locked -p kernel --lib --features native_enigma_store_test native_enigma_store
cargo test --locked -p xtask native_enigma_store_smoke
./djinn run -- native-enigma-store-smoke
```

The host drives independent cold QEMU processes and verifies exact
publications and untouched surrounding bytes from the raw media. The
guest checks writer retirement, stale expected generation, exact
recovery, and refusal after an injected lost commit response. The
injection discards the second successful ATA flush result at the
store boundary. It is a deterministic loss of completion evidence for
the store, with the underlying flush already completed. Fault-model
tests exercise failures before and after publication and the rejection
of damaged media.

## Qualification

QEMU 8.2.2 ran four separate q35 boots with 96 MiB of RAM and no network
device. The first commit wrote nine sectors and completed two flushes.
The second completed the same device operations and reported
`outcome_unknown`. A fresh boot recovered generation two byte for byte.
A fourth boot used a copy with one byte changed in the newest slot and
both publication markers intact. The last two boots issued zero writes
and flushes. The original boot image and all bytes outside the data
extent matched the host oracle.
