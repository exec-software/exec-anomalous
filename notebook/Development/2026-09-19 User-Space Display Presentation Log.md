---
title: "User-Space Display Presentation Log"
date: 2026-09-19
tags: [development, display, user-space, desktop, privacy, security]
status: proposed
domain: graphics
---

# User-Space Display Presentation Log

## Starting point

Threshold transfers one validated 1024x768 packed-pixel framebuffer to the
kernel, and the kernel has one private canvas for boot diagnostics and the
bootstrap shell. ADR 0019 reserves display-update authority and a display-patch
payload class, but no versioned body or handler exists. Every current ring-3
proof maps only code, mailbox, and stack; the normal image has no user-space
Rite runtime.

The immediate goal is not to smuggle a desktop into the kernel. It is to prove
the smallest protected presentation mechanism on which a later user-space
semantic compositor can rely, while producing a visible artifact that Nathan
can review as an end user.

## Proposed experiment

ADR 0024 proposes a removable `display_vessel_test` image. One fixed ring-3
client receives only display-update and task-exit rights. It submits exact,
versioned RGB8 rectangles through its existing one-page RW+NX Rite mailbox;
the kernel copies and validates each complete patch before an exclusive
presenter converts it to the boot framebuffer.

The client never receives the framebuffer address, pitch, channel masks, or a
user mapping of the aperture. Rejected, malformed, stale, and out-of-bounds
requests must leave the framebuffer byte-for-byte unchanged. Valid requests
will assemble one declared nonsecret desktop-shaped fixture and then retire the
task and all feature-owned state.

The QEMU acceptance harness will retain the completed pixels after teardown,
capture a strict P6 screenshot, compare every pixel with an independent public
fixture oracle, and keep the artifact under ignored `build/`. A companion
interactive command will leave the same proved frame visible in a QEMU window
for subjective layout and visual-direction review.

## Architectural boundary

Pixels remain a presentation projection, not authoritative desktop state. A
later user-space scene model must derive both accessible human rendering and a
machine-readable semantic projection from one revision. This slice adds no
focus, input, accessibility tree, action model, screenshots-as-authority,
telemetry, window protocol, or compositor claim.

## Acceptance status

**Proposed.** No implementation or evidence has been accepted yet.
