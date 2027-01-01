# ADR 0390 — Match host profile selection and Ny replay to the guest

- Status — Accepted for the host qualification tools
- Date — 2026-12-31
- Related decisions — [Boot reports](0358-verify-boot-reports-by-profile.md) and [console replay](0372-expand-the-reviewed-console-map.md)

## Context

The Android regression run exposed two disagreements in the shared host
tools. Cargo enables native setup for a mixed Matrix and Ny image. Several
host selectors saw the raw mixed feature before dependency expansion and
chose a lower priority profile. Separately, the Ny transcript command
removed a network report before handing the transcript to the shared
boot verifier. This rejected complete historical captures and discarded
the original line endings.

## Decision

Give the mixed feature the same precedence as setup when a selector
receives raw flags. Include the manifest dependency. Higher priority
document, ELF and relaunch profiles filter the mixed flag along with
the rest of the setup family before checking the underlying application.

Pass the complete Ny serial capture to the shared replay verifier once.
Live verification still requires the current boot reports. Only offline
replay accepts the complete older prefix. A misplaced, duplicated or
opened device report must fail on both paths.

## Tradeoffs

Explicit selectors keep the existing build order and image layout.
They require tests for each new child of the setup profile. Centralizing
boot parsing removes a second source of framing rules and makes the
Ny command depend on the shared verifier's historical capture policy.

## Verification

Run `cargo test --locked -p xtask`. Check raw feature pairs, the mixed
profile's implicit dependencies and the Ny fixtures with both LF and
CRLF. Include complete legacy prefixes, altered device reports and
unterminated current captures. Run `./djinn check` to cover the existing
image builders and profile exclusions.
