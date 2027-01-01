# ADR 0404 — Navigate workbenches below the UNIBAR

Accepted 2027-01-01 for the Uniscreen development guest.

## Context

A project has its own working layout as well as task-specific arrangements.
Reactor is a good place to browse what is available. Returning to it for
every task change interrupts the work. A live desk and a named project
have distinct lifetimes, as described in [ADR 0403](0403-remember-reactor-views.md).

The guest image was already close to its executable limit before adding
the editor and strip. The pinned freestanding runtime exports an empty
profiling function. Calling it at every site consumes executable space and
makes the guest save registers that the function cannot change.

## Decision

Keep the UNIBAR as the main control surface. In the desktop margin beneath
it, show the current project and its children in a single strip. Choosing
the project restores its own view. Choosing a child restores its composition
and changes the active instrument in the UNIBAR. Use the same Ny model for
Reactor results, pointer hits and contextual keyboard commands. Honor
assigned shortcuts first. Move the selection line with the card transition
and honor the user's card motion setting. Do not reallocate any card space.

Keep the display and interaction code in Oculus. Dimension projects the
hosted strip from currently visible desks and typed project links. It returns
the selected desk context to the host, which still controls navigation.
Oculus currently applies the guest's own snapshots to the active desk.

Extend the existing Rust image verifier in xtask because it already owns
the exact runtime digest, LLVM lowering and object import checks. Preserve
the original LLVM IR and direct object and check the latter first. For the
reviewed freestanding archive only, annotate the single exact declaration
of `nyrt_profile_site` as `nounwind willreturn memory(none)` in a separate
scalar input. The pinned function contains only `endbr64` and `ret`.
Require the optimized imports to exclude that hook and match every other
expected import. Disable switch lookup tables in this lowering to avoid
relocated pointer tables in the read-only image. Retain scalar register,
linked entry point, page protection and size checks.

## Consequences

Two levels fit the guest without another row or nested flyout. Only two
children per project are available. Snapshots are explicit and preserve
layout, not a running process. Installing a different runtime or changing
the declaration requires review before building. This specialization has
no effect on other NIL programs or profiled hosted builds.

## Verification

- Run `cargo test --locked --package xtask` for the accepted declaration,
  wrong digest, changed signature and duplicate declaration. Inspect the
  pinned archive with `objdump -d --disassemble=nyrt_profile_site`.
- Build `./djinn run -- uniscreen-queue-image`. Check the direct and scalar
  undefined symbols with `nm -u` and inspect the linked service with
  `readelf -lW`. Run the CPU and queued guest smoke checks.
- Run `python3 -IB scripts/uniscreen-queue.py views-check`. Confirm a
  project and both children can be recalled, a cancelled removal changes
  nothing and a confirmed removal promotes the remaining child. Repeat
  with a queue host. Switch by pointer and exercise **Ctrl+0**, **Ctrl+1**
  and **Ctrl+2** with different selected instruments and card arrangements.
