# ADR 0177 — Qualify the native Antimatter renderer setup query

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0131, 0174 and 0176

## Context

The pinned Antimatter Next renderer calls `setup:get` on mount over its
same-origin `POST /api/bridge` transport. The native guest already runs the
shared Matrix setup code and recovers the setup object from a disposable
disk. A renderer-facing request now needs to initiate that native read and
receive its application bytes with correlation.

## Decision

The opt-in `native_setup_bridge_test` controller receives one framed request
from an external client through QEMU's second serial port. The client waits
for the dedicated readiness marker. The ordinary kernel diagnostic serial
port retains the boot and report events. The renderer's exact zero-argument
setup query maps to method 1. No HTTP server or renderer runs inside this
guest profile.

The 24-byte request begins with `ANMRQ001`, version 1 and its encoded width.
Its little-endian method starts at offset 12, and its nonzero request ID
at offset 16. The 280-byte reply begins with `ANMRS001`, version 1 and its
encoded width. It carries a status and body length at offsets 12 and 14,
the matching ID at offset 16, and a body of up to 256 bytes from offset 24.
The rest of the reply is zero-filled. An unsupported method retains its
original ID. A complete frame with invalid fields emits an empty reply
with ID zero. Both controls return before task admission. An incomplete
transfer times out at the guest UART.

The known request selects the sealed profile-55 `setup:get` witness.
ANPG version 4 keeps the existing 256-byte launch width and binds the
handle at offset 56 to the scope's setup-state read and renderer-reply
grants, in service bits 3 and 6. This launch carries no console-write grant.
The trusted loader collects the admitted program's existing console effect
in a private buffer. It stages one complete reply through operation 16,
and the controller validates the terminal report and retires the task
before publishing the correlated response.

The loader reads the setup object over the existing five-sector device
transport. It can recover the durable object produced by the setup
completion proof. The profile has no write or clock operation. The same
edition also runs under a ceiling with the reply grant withheld so
admission can be verified before any state access.

## Acceptance

Observe the original Linux renderer's setup query with the pinned
WebView startup smoke. Drive the corresponding request from outside QEMU
into the native guest. Compare the complete first-run and completed-state
body with Linux, and require the completed-state guest to recover its data
from the provisioned disk. Compare the whole disk before and after each
request. Verify the unsupported and malformed request controls, missing
reply grant, task retirement and normal-image exclusion. Run at both
memory sizes under TCG and KVM.

Guest WebView hosting, further renderer routes and multiple requests per
guest session remain separate work. The proof retains private renderer
captures, raw replies and disk images outside the public repository.
