# ADR 0188 — Qualify freestanding Antimatter conversation loading

- Status — Accepted for standalone qualification
- Date — 2026-12-20
- Builds on — ADRs 0131, 0181, 0184, 0186 and 0187

## Context

The host implementation of `conversations:load` needs 1,299,608 bytes
for validation alone. A native renderer task has a 320-page arena for
the package, transfer buffers, validation and execution together. A
future five-method vessel must accommodate the largest existing package
even when it runs the smaller conversation edition.

## Decision

Enable profile 60 in the freestanding manifest, Flow and executor crates
under the default-off `native_conversation_preferences` feature. Reuse
the desktop validator's storage. Keep sidebar support independently
selectable. Require exactly one scoped conversation read grant and
console output. Enabling multiple profiles must never make a sidebar
snapshot available to a conversation program.

Keep ADR 0187's language, service and resource limits. Use the extended
preference entry point with a 4,096-byte snapshot, 4,096 instructions
and at most 2,048 bytes of staged output. Preserve the ordinary limit
of 128 array descriptors. Publish only after successful termination.
Accept application results 42 and 43 for malformed JSON and invalid
snapshots. Result 44 belongs to sidebar validation.

Qualify two configurations of the standalone process.

| Build feature | Package space reserved | Maximum accepted package |
| --- | ---: | ---: |
| `conversation-probe` | 66,208 bytes | 66,208 bytes |
| `conversation-shared-probe` | 197,280 bytes | 66,208 bytes |

The shared configuration includes sidebar support and reserves the
largest desktop package. Both builds select conversation admission and
the provider at compile time. A test request cannot change either.
Keep one page each for input and output and a separate 256-page stack.

## Qualification boundary

Run `make conversation-preferences-freestanding-proof` on Linux x86-64
with the absolute fixture directory in
`ANOMALOUS_CONVERSATION_PREFERENCES_FIXTURES`. Retain each executable
under its feature name before building the next configuration. Inspect
the loadable segments and guard pages. The parent holds the independent
Linux responses. Each fresh `x86_64-unknown-none` process receives only
the package, snapshot or provider condition, limits and authority ceiling.

Compare status, instructions, source line, reads, writes and published
bytes with the host. Check arena usage and record observed stack use.
A snapshot larger than the input page fails at the pipe boundary before
execution. Test the full input and output together, then verify that
exhaustion after an acknowledged write publishes nothing.

This qualification defines a test transport. It leaves the native ABI,
boot images and four guest methods unchanged. A fifth method needs a
separate scoped read operation, launch policy, edition delivery, linked
image and stack checks, and task retirement before publication. Saving
requires its own authority and revision policy.
