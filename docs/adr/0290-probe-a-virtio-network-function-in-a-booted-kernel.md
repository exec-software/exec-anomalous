# ADR 0290 — Probe a virtio network function in a booted kernel

- Status: Accepted; the probe is selected by a feature and absent by default
- Date: 2026-12-29
- Follows: [ADR 0289](0289-prepare-a-virtio-network-function.md)

## Context

ADRs 0285 through 0289 decide how a virtio network function is found,
described, measured and checked. Every one of them is settled against
synthetic configuration space, and every one of them ends with the same
sentence: nothing selects the module into a built kernel.

That is five records of logic which has never read a device. The standing rule
in this repository is that being supported in code is not the same as being
present in the running system, and until this record none of it was present.

## Decision

Add `virtio_network_probe`, a kernel feature that supplies the one
implementation which performs port I/O, runs the preparation against real
hardware, and reports what came back. Add a smoke test that boots the kernel
with a virtio network function attached and checks the record.

**The probe runs where its constraints already hold.** ADR 0288 requires the
bootstrap processor with interrupts masked. It therefore runs immediately after
the fault path is reported and before anything enables interrupts, rather than
acquiring a guarantee it would then have to defend.

**The selector latch is saved and restored around the whole probe**, as
`display_pci` already does, because other code reads that latch without
expecting another user and the measurement leaves it pointing somewhere of its
own choosing.

**The report is flat and owns no pointer.** The probe returns values and
`kernel_main` writes the record, matching `initialize_fault_path`. A refusal
carries every address as zero, so a reader is never offered an address that
was not checked.

**A refusal is a fixed pair of words**, a reason and the structure it concerns,
so a log line never carries a message that moves when the code is rearranged.
Every reason is distinct, which a test asserts pairwise.

**Only the modules the probe uses are selected by the feature.** The handshake
is not among them: `virtio_device` stays host-test only, because the probe does
not run it, and compiling it in would be claiming a capability the boot does
not exercise. The first attempt did select it, and the twenty-one dead-code
warnings that followed are what said so.

**The device is attached to a restricted backend.** The guest has no network
stack and this adds none, so nothing the guest could do would reach the host or
any network. `disable-legacy=on` forces the modern layout, because a
transitional device carries a different identity and would be a different
proof.

## Tradeoffs

The probe reads one device and stops. It does not enumerate, does not prefer
one function over another, and refuses outright when two carry the identity.
For a boot that must find its network interface this will not be enough, but
choosing between candidates needs a policy that nothing here can supply.

The port I/O implementation is the one part of this sequence no host test
covers, and it cannot be: its whole content is two instructions per access. It
is covered instead by the smoke test, which is why that test exists rather than
being an optional extra. What the host tests cover and the smoke test cannot is
every refusal path; what the smoke test covers and they cannot is that the
addresses are real.

The default kernel is unchanged: without the feature the modules are not
compiled, and the target build is warning-free in both configurations.

## Verification

The smoke test boots the kernel with `virtio-net-pci` present and the kernel
reported:

```
"found":true,"refusal":"","address":2147487744,
"common_base":4261412864,"common_length":4096,
"notify_base":4261425152,"notify_length":4096,"notify_multiplier":4
```

The common structure is at 0xfe000000 and notify at 0xfe003000, each spanning
0x1000, with a multiplier of four — the layout the host fixtures assumed,
confirmed against a real device rather than asserted about one.

The record is checked for the properties any correct modern virtio device must
satisfy, not the numbers this QEMU happens to use: a test pinned to those would
fail on an unrelated QEMU change while still passing if the fields were read in
the wrong order. A zero in any address or length is refused, a zero multiplier
is refused because it would send every queue's notification to one address, and
the two structures are refused if they overlap, which is the failure an
otherwise plausible record would hide.

That the test can fail was established by removing the device and running it
again. The probe reported `"found":false,"refusal":"absent"` with every address
zero, and the verification refused it: *field `found` is false; expected true*.
Both directions are therefore known, not assumed.

`cargo test --package kernel --lib` passes 858 tests. `cargo fmt --all
--check`, `cargo clippy --package kernel --lib` and `cargo clippy --package
xtask` are all clean, and the target builds warning-free with and without the
feature. `test_djinn_docs`, `test_djinn_quality`, `test_djinn_components` and
`test_djinn_source_units` pass.
