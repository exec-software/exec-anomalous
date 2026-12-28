# ADR 0247 — Advance the canvas on idle wakes

Accepted 2026-12-27 for the opt-in Uniscreen guest.

## Context

The [row compositor](0245-render-lambda-in-bounded-rows.md) submits one
frame and then waits for input. The particle field needs to move while
the pointer is still. Synthetic input would alter the Session instrument
and could interfere with capture. An unrestricted redraw loop would keep
the processor busy even when the canvas is covered.

## Decision

Keep the existing blocking path as the default. A session may opt into
motion from Canvas, command search or a remappable shortcut. Use the
same action and binding lookup for all three. Preserve the preference
on both desks and suspend idle frames on Plain, while a button is held,
in Wiring and behind inlays.

The existing Rust device adapter owns pending input and the call that
yields to the kernel. Extend that private wait with a budget of 0–16
wakes. Zero blocks until input. For a positive budget, always check
queued and device input again after the final yield. Only an empty read
can return the idle sentinel `-2`. Keep input loss and exit distinct.
This adds no public timer, scheduler operation or SDK dependency.

Ny owns the policy and rendering. Request five wakes per step, advance
the field modulo 512 and decay the click ripple. An idle step leaves the
event count, last make code, selection and undo state alone. A click on
open canvas creates one ripple. Holding the pointer freezes the field
until release. Disabling motion or choosing Plain clears the ripple.

## Consequences

The existing CPU renderer and row buffers suffice. Cadence depends on
interrupt traffic and rendering cost. This gives no fixed frame rate,
vertical synchronization or media clock. Motion starts paused so the
desktop remains still until the user asks for it. A GPU provider and
time-based playback remain separate work.

## Verification

Run `./djinn run -- uniscreen-smoke` with `ANOMALOUS_QEMU_ACCEL=kvm` and `tcg`.
The guest test compares moving field pixels, the stable UNIBAR and Session
count, and the first ripple frame. It checks that presentation stops during
capture, inlays, Plain and pause. Change the twelfth binding, verify the old
letter stays inactive and pause the moving field from command search.
Exit to the shell and check resource restoration.
