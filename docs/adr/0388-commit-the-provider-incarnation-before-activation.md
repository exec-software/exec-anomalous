# ADR 0388 — Commit the provider incarnation before activation

Proposed for the native Enigma development proof.

## Context

Enigma requires a fresh incarnation on restart. Loaded grants retire
before the reopened provider can accept Studio requests. The
[fenced object](0363-qualify-a-fenced-native-enigma-object.md) can recover
one verified value, accept a generation-checked write, and quarantine an
uncertain publication. The [Android linker proof](0237-supply-the-android-linker-entropy-request.md)
already obtains bounded bytes from the current guest CPU.

## Decision

Reuse the x86-64 RDRAND helper under an independent, one-attempt grant
for the synthetic Enigma provider. The supervisor resolves the live
task and circle incarnation. The grant checks that identity before
invoking the CPU instruction. An exact owner may request one 16-byte
draw. A valid attempt spends the grant even if the source is
unavailable. A wrong owner or failed source leaves the destination
unchanged. Check CPUID, allow ten attempts per word, and erase staged
bytes. Keep the Android call's existing 40-byte behavior and admission.

The early-boot controller cold-mounts the fenced object, verifies its
generation, and acquires the writer lease for the current provider.
It refuses an incarnation equal to the published value and submits
the complete 4 KiB snapshot with the expected generation. It verifies
the committed generation and bytes before reporting activation.
Unavailable entropy leaves the medium unchanged. An uncertain
publication quarantines the owner and prevents activation. A fresh
boot verifies the selected snapshot and publishes a fresh incarnation
before activation can succeed.

Use the existing spaced polling for sustained ATA BUSY on the private
proof extent. Preserve the finite command budget and both flushes.
An exhausted budget still stops the owner without a retry.

## Consequences

This proof trusts the guest CPU and its VMM to supply fresh random
words. The report carries only the state, generation and I/O counts.
The disposable evidence disk is private. Erasure applies to explicit
temporary buffers. A hardware or VMM qualification and provisioning
of a production entropy service are separate work.

The 16-byte grant covers a single renewal. Enigma also needs draws
when it creates a store or issues a body identifier. Those operations
require their own policy. This profile uses synthetic task lifecycles,
an opaque snapshot, and a kernel-private controller. The supervised
NIL edition, request dispatch and durable retirement of actual Studio
grants still need end-to-end qualification.

## Verification

```sh
cargo test --locked -p kernel --lib --features native_provider_activation_test
cargo test --locked -p xtask native_enigma_store_smoke
./djinn run -- native-provider-activation-smoke
```

Use the existing storage topology and confirm five independent cold
boots. Seed generation one, activate at generation two, and mask
RDRAND to require refusal with zero writes. Suppress the observation of
the successful second flush in the next boot and require quarantine
with no activation. Recover the now-published generation three in the
last boot and activate after publishing generation four. The host
verifies the entire disk after each phase. The incarnation is read
only within the private fixture comparison.

## Qualification

QEMU 8.2.2 passed the five-boot sequence on q35 with 96 MiB of RAM.
Masking RDRAND left all media bytes unchanged. The uncertain run
completed two ATA flushes and remained inactive. The final cold run
activated at generation four after verifying generation three and
publishing a different incarnation. Each positive publication changed
only the permitted slot and preserved the opaque state and disk guards.
