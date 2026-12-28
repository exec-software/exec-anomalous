# ADR 0271 — Queue booted Uniscreen scenes for a host GPU

Accepted 2026-12-28 for opt-in development on QEMU Q35 and Linux.

## Context

[ADR 0269](0269-render-the-uniscreen-guest-on-a-hosted-radeon.md)
qualified the fixed shaders by linking the desktop into a Linux process.
That leaves the booted task, input path, Threshold scanout and recovery
untested with GPU output. Native submission still needs isolated memory,
queue ownership and a recovery path on the physical adapter.

## Decision

Build a separate `uniscreen-queue-dev.img`. The booted Ny/Matrix
presenter remains the only source of desktop state. Its workspace
service collects each scene once. Linux runs a separate Vesper renderer
with no guest executable linked into it. Only the guest supervisor
transfers commands and receives pixels.

1. The [launcher](../../scripts/uniscreen-queue.py) gives QEMU and the
   renderer a fresh, size-sealed 4 MiB shared object. The Q35 contract is
   256 MiB RAM, standard VGA and a fixed ivshmem-plain function at
   `00:08.0`. No hotplug, migration, shared sessions or alternate BAR
   layouts are supported.
2. The [kernel](../../kernel/src/arch/x86_64/workspace_queue.rs)
   requires one matching VGA candidate, reads the fixed PCI identity,
   class, decode flags and BAR twice, and checks that the mapped range
   at `0xfe000000` is supervisor-only and disjoint from the framebuffer.
   It never enables bus mastering or writes PCI configuration data.
   Only the first workspace may claim a fresh region. A missing device
   or a failed check leaves the CPU path active.
3. The [workspace service](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/624055facf97b5ce983b301f67e68ac588767ec2/docs/adr/0002-stream-uniscreen-scenes.md)
   uses its existing display right. A private version 2 body contains
   a 40-byte header followed by at most 334 records. The supervisor
   checks ordering, lengths and consistent counts for up to 24 layers
   and 1,792 commands. It publishes a sequence only after all chunks
   arrive. The public rite ABI, guest imports and Dimension API stay
   unchanged.
4. [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/b1f00d373690ccb72d4123a0931d0f209252ea4f/docs/adr/0009-render-queued-uniscreen-scenes.md)
   defines the shared words, record and pixel offsets. The renderer
   decodes a private copy, bounds work and runs fixed shaders. It
   publishes status and a matching completion after RGB8 readback.
   One outstanding request and acquire/release ordering prevent reuse
   during the transfer.
5. The [workspace runtime](../../kernel/src/arch/x86_64/workspace_runtime.rs)
   waits for at most 100 timer ticks or 4,096 wakeups. It stops
   waiting early when either input queue is half full or reports loss,
   leaving space for key and pointer releases during replay. A final
   completion check includes the last wakeup. The supervisor copies a
   successful frame to the existing private stage and rechecks the
   generation before the normal Threshold preflight and readback.
   A refusal, timeout or lost generation retires the queue for this
   boot. The service replays the same list locally. Late replies cannot
   publish pixels. A new desktop after task exit uses CPU rendering.

[Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/e342b65be6199bb135db89a8538a6086b6b059e3/docs/adr/0005-identify-queued-rendering.md)
shows provider 3 for Radeon and 4 for the explicit Mesa reference.
The guest still reports its own adapter, timing and scanout. The next
Display redraw reflects any retirement.

## Consequences

This trades 768 display calls for at most six per submitted scene.
The host still reads back 2,359,296 bytes per frame. The guest waits
synchronously, copies those bytes and verifies framebuffer publication.
The call count alone cannot establish a speedup. The shared scene and
returned pixels are visible to the trusted development host. The kernel
does not accept addresses, program text or GPU instructions from it.

The existing Rust workspace adapter owns the freestanding rasterizer
and private mailbox. Its record codec reuses the exact primitive and
layer types. Vesper extends its existing Rust packetizer and C graphics
bridge. Python extends the existing QMP harness. There is no new
application language, service or public graphics contract. Linux owns
the physical GPU, its memory management, recovery and monitor mode.

## Verification

Run the [QEMU commands](../optional-runtime.md#booted-uniscreen-renderer)
with KVM and TCG. Check the lifecycle and pixel comparisons, including
timeout, late completion, retained resize and a fresh desktop from the shell.
Run `cargo test --locked -p kernel --lib --features workspace_gpu_queue workspace_queue`
for invalid device tuples, framing, bounds and completion changes.
Run the ordinary `uniscreen-smoke` to exercise the CPU image independently.
