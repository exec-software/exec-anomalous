# ADR 0376 — Own floating-point state for reviewed console programs

- Status — Accepted for the x86-64 development loader
- Date — 2026-12-30
- Related decisions — [0048](0048-prove-bounded-application-cpu-copy-and-fault-profile.md), [0295](0295-deliver-reviewed-console-programs-after-boot.md) and [0372](0372-expand-the-reviewed-console-map.md)

## Context

The original console sets CR0.TS on entry to deny inherited numeric
registers. A C application using x86 extended precision or a C++ application
passing doubles between translation units needs a target that owns that
state. The original HAG standalone allocator test uses typed long double
stores and loads. Its integer-only port required a source substitution.

## Decision

Give a dedicated post-boot loader the existing eager application CPU
owner with a single user image. A global absolute large or expanded binding
marker equal to two requests this loader. Require the same CPU profile for
every approved executable. The catalog builder inspects the marker in the
same snapshot as the digest, gate addresses and memory layout. Old tools
reject the new value. No wire bytes, grants or catalog records change.

Preflight CPU admission and complete restoration before advertising
`cpu_profile` equal to `x87_sse2`. Enforce the existing CPUID, control
register and error pointer requirements. Use a fresh resident supervisor
owner for each task. Validate the clean initial image before entry.
Capture user x87, MMX, XMM and MXCSR state and restore the clean handler
image before interpreting a gate. Restore the user image on a returning
call. On terminal exit restore and check the saved bootstrap state and
controls and wipe retained images before the continuation can retire
the task. Fail the proof on any uncertainty.

## Tradeoffs

This keeps the general-register loader and its TS exclusion as the
default. It costs three aligned 512-byte images plus metadata per active
task and adds a save and restore path at each gate. Use separate disks
for the two CPU profiles. Extended state, AVX, threading, application
exception delivery and an OS-wide floating-point ABI remain out of scope.

## Verification

Run `cargo test -p xtask ny_vessel_artifact::console` for approved
versions, incompatible catalogs, extents and disk checks. Run
`cargo test -p kernel --lib` with and without
`--features ny_console_fp_loader_test`. In Dimension run
`make cc-fp` with the matching driver, QEMU and pinned application
sources. Check fresh state, preservation across console writes, restoration
on repeated launches, the unmodified HAG regression and scalar conversions
compared with NIL. A general-register disk must decline the new session
before transfer.
