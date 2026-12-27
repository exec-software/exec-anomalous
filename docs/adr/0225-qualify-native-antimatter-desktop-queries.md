# ADR 0225 — Qualify native Antimatter desktop queries

- Status — Accepted for a default-off guest proof
- Date — 2026-12-16
- Builds on — ADRs 0131, 0221, 0222, 0223 and 0224

## Context

The Antimatter Next renderer requests desktop settings during startup.
The release-derived profile-58 edition needs 176,376 bytes of source
and a saved-state query takes 49,181 instructions. Both exceed the
appearance profile's limits. The existing version-2 session can carry
the default and saved responses.

## Decision

Select the new renderer only with `native_renderer_desktop_test`.
Method 3 in a negotiated version-2 session denotes the zero-argument
`desktop:get` query. The original version-2 image and every version-1
session retain their existing method sets. Keep 24-byte requests,
536-byte replies, monotonically increasing IDs and the eight-frame
post-open budget. The requester cannot choose a program or supply grants.

Provision the sealed desktop package through
`opt/anomalous-renderer-desktop`. An omitted package returns unsupported
without launching a task. A mismatched package fails the proof before
publication. A recognized method counts as one request even when its
edition is absent. Count actual launches separately.

Only the desktop launch may select profile 58, the 192 KiB edition cap
and the 65,536-instruction budget. Keep the 512-byte output limit. The
NIL manifest requires the desktop read at bit 10 and output at bit 0.
Run the narrowed ceiling first and require a refusal before any snapshot
read or reply attempt. Give the admitted task fresh edition and scope
handles. Continue to use the separate setup and appearance policies.

## Authority and effects

ANPG v6 keeps the 256-byte descriptor. The base program only reads the
edition. At offset 48 the extension adds desktop read bit 8 and renderer
reply bit 6. The nonzero scope handle at offset 56 must differ from the
edition handle. Retain the task identity and generation for each grant.

Operation 18 permits one desktop read at sequence 1. Check the owner,
grant, scope handle, route and transfer page before reading the object.
Only the named `opt/anomalous-desktop-state` entry can supply this input.
The proof admits a fixed set of lengths and digests up to 4,096 bytes.
These pins are fixture checks for the disposable image. They confer no
production trust on a storage provider.

Report absence separately from present data of length zero. Pass the
admitted malformed fixture to the application for normalization. Refuse
unrecognized provisioning before publication. Scrub the kernel transfer
buffer after the read. The desktop task receives no clock, console,
appearance or disk grant. Setup alone may acquire the setup device.

Operation 16 stages one complete response after a successful read.
Publish only after checking the terminal report, revoking authority and
reclaiming the task's mappings. Output and instruction exhaustion each
produce an empty service-failure frame with a distinct diagnostic.
Subsequent requests in the session remain eligible to run.

## Scope of qualification

Use `make native-renderer-desktop-inspect` for the linked vessel,
`make native-renderer-desktop-image` for the opt-in boot image and
`make native-renderer-desktop-smoke` for the disposable guest sessions.
Verify raw frames against independent Linux captures, per-task receipts,
unchanged media, refused provisioning and normal-image exclusion.
Measure the linked program and its guarded stack separately from the
standalone probe in ADR 0224.

The proof covers three read methods. A Linux relay connects the original
WebView to the guest for live startup qualification. Native window
hosting, mutable desktop preferences and a general application transport
remain separate work.
