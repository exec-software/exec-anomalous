# ADR 0270 — Register the Android linker's alternate signal stack

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [Thread registration](0234-register-the-android-linker-exit-word.md), [additional stacks](0263-map-the-android-linker-additional-stacks.md) and [stack guard](0267-protect-the-android-linker-stack-prefix.md)

## Context

Bionic asks to register the eight pages above its four-page guard as
the initial thread's alternate signal stack. Returning zero requires a
registration that belongs to this thread and outlives the temporary
descriptor. Neither the descriptor nor a reply ticket alone proves that
the guarded mapping still belongs to the caller.

## Decision

Keep the first thirteen launch boundaries. In launch fourteen the Linux
veil reads one 24-byte x86-64 `stack_t` at the address in request 14.
The old-stack destination must be null. The observer checks the base,
the 32-bit flags and the size. The four padding bytes have no meaning.

The supervisor checks that the source follows the return address on
the caller's original stack. It verifies the delivered bytes against
the writable suffix derived from the retained mapping. It clears the
copy journal. A proposed result of 1 must leave the same call pending
and the thread unregistered.

Before accepting zero, check the guard and the entire writable span
through the suspended copy paths. Read the descriptor again under the
prepared reply. Revalidate the caller and veil identities, incarnation,
page-table root, FS base, range and scheduler ticket. Publish the binding
at commit before the thread runs. Keep only the owner, range and ticket.
A subsequent change to the caller's temporary descriptor cannot change
the registered stack.

The next call must come from that thread on the adjacent ticket. Repeat
the access checks and match the requested name's range to the active
binding. Hold the naming call, retire the binding with the thread and
keep only the range as evidence. A contained fault clears the binding
and disqualifies the run.

## Tradeoffs

This extends the existing Rust observer, kernel test and Rust verifier
together. The existing caller-read and completion operations already
carry the required evidence. A separate service would change the
qualified path. No new native operation or Dimension SDK contract is
needed. The shared receipt and naming checks and Cargo size optimization
for this observer keep it within one executable page. Other profiles
retain their build settings.

The verifier accepts up to 256 KiB per boot and 4 KiB per record. It
checks the projected replies and the label in the retained interpreter.
Only live execution checks private memory. The test covers one initial
registration. It does not query, replace or disable the stack, deliver a
signal, apply the requested label or reach the program's entry point.

## Verification

Use the [pinned fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/317280ca446f224c0a0a29f25936c910e876bc07/README.md).
Run `./djinn run -- android-linker-smoke` and compare launches thirteen
and fourteen at both memory sizes. The fourteenth must contain one
`altstack_reply` and hold sequence 15 with five projected arguments.
Check [the guest measurements](../../notebook/Development/2026-12-28%20Android%20Linker%20Signal%20Stack.md).

Run `cargo test --locked -p kernel --lib --features android_linker_test`
for descriptor, ownership, transition and projection tests. Run
`cargo test --locked -p xtask android` for retained-input and transcript
checks.
