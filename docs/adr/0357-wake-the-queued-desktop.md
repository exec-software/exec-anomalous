# ADR 0357 — Wake the queued desktop on renderer completion

Accepted 2026-12-29 for the hosted Q35 Uniscreen development image.

## Context

After submitting a scene, the guest can sleep until a timer or input
interrupt even when [Vesper has already published the frame](0271-queue-booted-uniscreen-scenes.md).
Polling uses a CPU while the renderer runs. The current guest uses the
legacy interrupt controller and the plain shared memory device has no
doorbell. The existing timer also bounds recovery when the renderer stalls.

## Decision

Keep the VRQ1 layout, single outstanding frame and authority checks. The
[launcher](../../scripts/uniscreen-queue.py) gives each process one end
of a private Unix socketpair. Vesper v1-rc.10 attempts one nonblocking
byte after publishing a completion, including refusal. QEMU receives it on
a dedicated ISA serial device. The existing serial log stays on COM1.

Only the Q35 queue profile may use the [COM2 receiver](../../kernel/src/arch/x86_64/queue_wake.rs).
After validating the queue and before starting the task, the supervisor
requires the exact firmware entry `opt/anomalous/uniscreen-wake` containing
`com2`. Queue memory cannot reserve a port. The supervisor checks that
COM2 is present and unused, IRQ3 is masked and the network driver has
no claim on it. The setup bridge keeps its own COM2 profile.

With interrupts excluded on the sole CPU, arm one receive interrupt
before the first receipt check. The handler masks only IRQ3, quiets the
UART, discards queued bytes and acknowledges the master controller.
The [workspace runtime](../../kernel/src/arch/x86_64/workspace_runtime.rs)
closes the wait on every result before returning to the task. The handler
never touches the frame, workspace or clock. A latched edge can consume
the one shot even when its byte is gone.

Completion still requires the matching generation, successful status,
applicable SDMA receipts, a [private snapshot and recheck](0293-stage-queued-rgb8-directly.md).
A lost or early hint leaves the existing timer, input pressure check and
bounded sleep count in force. A timeout retires the queue for the boot.
The launcher can omit the entire channel with `--timer-only`.

## Tradeoffs

The cost is a socket send per result and a small number of emulated I/O
operations per wait. Faster wakeup cannot remove presentation, readback
or scheduling costs. The channel is specific to the development machine.
Native Radeon interrupts and independent scanout remain separate work.
No new service, user rights or guest access to host hardware is needed.

## Verification

Run `cargo test --locked --package kernel --lib --features workspace_gpu_queue`.
The simulated port tests cover ownership, masking, valid and stale edges,
early exits and rearming. Run the [guest and renderer checks](../optional-runtime.md#booted-uniscreen-renderer)
with KVM and TCG. Verify real receive interrupts, early and duplicate bytes,
missing hints, incorrect receipts, a stopped renderer, delayed completion
and a clean restart. Compare full-screen captures with the timer-only path.
For timing, measure from host completion to the guest queue record separately
from the time to the final frame acknowledgement.
