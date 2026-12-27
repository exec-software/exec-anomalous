# ADR 0250 — Select Atoma as the default agent

Accepted 2026-12-27. Updates the agent choice in ADRs 0184 and 0185.

## Context

Anomalous treats agents as participants in the same system model people use.
The desktop design used Agnes as a name for this role. Atoma already owns a
personalizable assistant identity and durable conversations in Antimatter.
Anomalous needs an entry point for Atoma and an integration boundary that can
run on the native OS as its runtime grows.

## Decision

Atoma is the default system agent and Antimatter remains the official editor.
Ship the native Atoma integration in `exec-anomalous-vessels-atoma`, mounted
at `vessels/atoma`. Version and audit the package separately. The core owns
this decision and the existing operation contracts. Uniscreen imports the
package's identity and presents its connection status in the command palette.

The conversation host owns Atoma's profile, chat identities, history and
model routing. A host can use a local model or route inference to another
machine. The native integration can act as a client of that host once a
qualified transport exists. An operator can also run a host on the native OS
once its userspace and provider dependencies are qualified. Both deployments
have one authoritative conversation host per profile.

Use the OS operation model for native actions. The current Anomalous
principal, target, attendance and grants determine what can be inspected,
previewed or applied. Keep audit, cancellation and revocation on that path.
Use the same decision and result surfaces for a person and an agent. A paired
chat credential, a model's response and the name Atoma convey no native
warrant. See [transaction authority](../../specs/system/transaction-authority.md).

## Consequences

Atoma's public setup and the existing account's personalized profile have the
same role with distinct settings. Existing saved profiles continue to resolve
on their own host. The native guest can identify Atoma before it can reach a
host. It reports the disconnected state without waiting during boot. The first
package contains the discovery and presentation slice. A separately supervised
process, authenticated native transport and governed agent action dispatch still
need qualification. The build adds the Ny package to the existing guest compiler
input list. The kernel ABI and default image keep their current dependencies.

## Verification

Initialize the pinned package with `git submodule update --init vessels/atoma`.
Build and boot `./djinn run -- uniscreen-smoke`. In the command palette find **Atoma**,
open it and verify that the scanout shows the default name and disconnected
status. Escape should return to the same desk. The hosted Antimatter setup
checks cover fresh defaults and saved profile persistence separately. The
[Dimension kit](https://github.com/exec-software/exec-anomalous-dimension)
documents the qualification state of the integration.
