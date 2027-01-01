# ADR 0412 — Inherit setup priority before feature expansion

- Status — Accepted for the host qualification tools
- Date — 2026-12-31
- Related decision — [Live boot records and profile priority](0389-check-live-desktop-boot-records-before-replay.md)

## Context

Qualifying Android alongside the mixed Matrix and Ny profile exposed a
difference between two ways of selecting an image. Cargo enables native
setup for a mixed image. Host checks can see the raw mixed feature before
dependency expansion. ADR 0389 covers the lower priority proof profiles.
The manifest, application and document selectors need the same rule.

## Decision

Treat the mixed feature like setup for manifest selection and for
excluding lower priority native application, native program and desktop
profiles. The higher priority document, ELF and relaunch profiles
filter out the mixed flag with the rest of the setup family before
checking the underlying application.

Keep the shared Ny replay policy from ADR 0389. Complete line-terminated
archives and extracted rows follow their existing, distinct rules.

## Tradeoffs

Explicit selectors keep the existing build order and guest feature
grants. Adding a new child of setup requires checking the raw flags as
well as their expanded dependencies.

## Verification

Run `cargo test --locked -p xtask` and `./djinn check`. The test
`mixed_inherits_setup_precedence_before_dependency_expansion` checks
the manifest dependency, the excluded lower priority profiles and the
four higher priority profiles with both forms of the setup request.
