# ADR 0285 — Read device base addresses and capabilities

- Status: Accepted for the read-only decode; no device is granted anything here
- Date: 2026-12-29
- Follows: [ADR 0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)

## Context

The native Atoma surface in the Oculus guest shows "No agent host connected",
and [its ADR 0002](https://github.com/exec-software/exec-anomalous-vessels-atoma/blob/main/docs/adr/0002-decide-the-native-connection-state.md)
settled what the desktop may show once something observes a host. Nothing
observes one, because the guest has no way to reach a host that is not already
on the other end of a serial cable.

What the guest has today was measured, not assumed. The kernel drives two
`isa-serial` chardevs — the renderer bridge and the setup bridge — over a UART
that both transmits and receives, with versioned framing. Beyond that, QEMU is
given an `isa-ide` disk, `isa-debug-exit`, and a display. There is no
`-netdev`, no `-nic`, and no virtio device of any kind. A search of the kernel
and of `tools/xtask` for `virtio`, `netdev`, `e1000` or `ethernet` returns
nothing. The one file that looked like transport security, `owned_tls_smoke`,
is thread-local storage.

So an agent transport has two possible routes: a conversation carried over the
existing framed UART to a host-side broker, or a network device. The second is
the one worth having foundations for, and it begins before any device exists,
because a driver cannot address a device whose registers it cannot find.

`display_pci` already reads configuration space, and deliberately refuses to
help here. Its own header says so: *"No BARs, capability lists, ROMs or
addresses are exposed. No configuration-data port writes."* It answers one
question — which display is present — and a device driver needs the three
things it withholds.

## Decision

Add `device_pci`, a bounded read-only layer that locates one explicitly
identified device function and decodes its base address registers and its
capability list.

It still performs **no configuration-data port writes**. It therefore cannot
size a region, enable memory or port decoding, or make a device a bus master.
Those are what turn a located device into one that can read and write host
memory, and granting them is a separate decision with its own record, under the
principal, attendance, capability and approval checks ADR 0179 requires. This
record adds the ability to *find* a device's registers and nothing else.

Four properties are deliberate, and each is a refusal rather than a best guess:

- **Ambiguity is not the first match.** Two functions carrying the same identity
  returns `ambiguous`, as `display_pci` does for two displays. A caller cannot
  mistake it for absence and continue.
- **A function that changes under the read is `unstable`, not absent.** The
  identity is read again after the header, so a selector is never returned for
  an identity that has already gone.
- **The capability walk is bounded.** A chain that points at itself, or into
  the 64-byte header, terminates instead of spinning. Configuration space is
  256 bytes, so 48 aligned offsets above the header is a sufficient bound. A
  malformed device cannot hang the boot.
- **Several capabilities may share one identifier.** A device can describe
  itself with more than one capability of the same identifier, distinguished by
  a field inside each; virtio does exactly this, with one vendor capability per
  configuration structure. Returning only the first would identify none of
  them, so `capabilities` reports every match into a fixed array, up to a
  capacity this kernel has no heap to exceed. `capability` remains for the
  single-match case and still stops at the first.
- **Reserved encodings are refused.** A memory base address register with type
  3 yields nothing, a 64-bit region cannot begin in the last register because
  its upper half would fall outside the header, and a register reading as zero
  is unassigned rather than an address at zero.

Every entry point is a total function over an injected reader, following
`display_pci`'s test shape, so the decode is exercised against synthetic
configuration space with no hardware and no boot.

## Tradeoffs

This is foundation work ahead of its milestone. The roadmap places networking
in [Milestone 8](../roadmap.md), and nothing here advances the Milestone 2
vessel work it sits among. The justification is that the agent transport needs
it and the decode is inert: it reads, it refuses, and it grants nothing, so
carrying it costs a reader's attention and no runtime surface.

Not sizing regions is a real limitation and an intentional one. A driver that
needs a region's extent will need a config write, performed with interrupts
masked and the original value restored, and that belongs with the decision that
grants the device bus mastering rather than smuggled in beside a decode.

The alternative was to extend `display_pci`. It was rejected because its value
is its narrowness: a file that promises no BARs and no addresses is worth more
than one that sometimes exposes them, and a reader of either should not have to
check which call they are looking at.

Nothing selects this module into a built kernel. It compiles for its host tests
only, which keeps the boot artifact unchanged until a driver asks for it.

## Verification

`cargo test --package kernel --lib device_pci` runs thirteen tests covering the
identity match, a multifunction header, ambiguity, instability, a bridge
header, each base address register kind, the reserved type, an unassigned
register, the 64-bit tail, the status bit gate, and a circular chain.

Two further properties are asserted rather than described: an absent slot costs
exactly one read, and a header that denies multifunction is never probed for a
second function.

That the tests can fail was established by mutation, not assumed. Nine
mutations were each introduced in turn and each was caught. Two of them
survived the first attempt and the tests were corrected: the circular-chain
test had asserted its bound against `capability_limit` itself, so widening the
constant widened the assertion, and the header-pointer test had returned
`None` for an unrelated reason, passing while blind to the check it named.
Both now fail when their check is removed.

`cargo test --package kernel --lib` passes 809 tests, `cargo fmt --all --check`
is clean, and `cargo clippy --package kernel --lib` reports nothing.
