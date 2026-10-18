# ADR 0097: Resume a caller with a retained source mapping

- Status: Proposed; source implementation under review, no new guest qualification
- Date: 2026-10-18
- Builds on: ADRs 0090, 0091 and 0096

## Decision

Extend the bounded Linux interpreter proof to return its exact first libc
mapping address through the existing native completion operation. Keep Linux
syscall interpretation in the userspace veil. The kernel authenticates native
ownership, source, mapping geometry, pending caller and reply effects.

Publication and inspection do not permit execution. A separate one-use resume
ticket binds the creation sequence, sealed scheduler correlation, caller
identity, root, incarnation and exact result address. Admit the complete
composed mapping while the caller remains blocked and an independent root is
current. Commit the ticket after the prepared scheduler reply and RAX-only
frame update, before selecting the caller. A mismatched commit cannot select a
root or discard retained ownership. Refuse premature, altered and replayed
completions without advancing the pending request.

Hardware admission belongs to the graft, not the candidate's private root.
Hardware may set Accessed on the exact installed parent and the candidate's
directory and present leaf entries. This read-only, non-executable candidate
never admits Dirty, or changes to its unused private PML4/PDPT ancestry.
Complete tree verification compares expected owner-derived entries with only
those permitted hardware additions. Retain every source and mapping lease
through admission, execution, faults and uncertain withdrawal.

The actual retained owner selects the ten-mapping caller admission. Current
copies bind that exact caller and current root; suspended copies use the new
sealed scheduler authorization. Creation handles remain bound to their original
invocation and cannot control the mapping from the next request. This proof
captures that next real request and retires without applying its Linux policy.
Timer entry returns the same current frame; caller root selection is only from
an independent root. Same-root reselection is outside this contract.

At terminal bootstrap continuation, revoke selection, withdraw the exact edge,
validate the original complete tree and invalidate translations before cleanup.
Hardware A/D changes in the original caller tree are validated against its
owned permissions; a raw pre-execution fingerprint is no longer an equality
gate. Fingerprints remain diagnostics rather than authority. Release the source
and mapping only after all consumers are quiescent, both original and runtime
trees are accounted for, and the extra circle attachment is removed. The
existing sole-BSP, IF-clear/NMI-masked, no-PCID/no-global contract remains.

## Qualification required

Run owner and copy tests covering exact and malformed admission, hardware-bit
changes at every level, active-root refusal during withdrawal, uncertain stores,
invalidation and source-retention fences. Exercise native premature, altered,
stale-sequence and replay probes, including creation handles presented during
the fresh invocation and premature retirement before inspection. Preserve all
six prior file-service fault lifetimes and add a veil UD2 after the actual
mapping return and fresh invocation. Its dependent caller and veil must retire
before the peer completes and the retained mapping and source are reclaimed.

Review the freshly emitted kernel and native code, stack bounds and owner
transfers before executing the changed proof. Require serial guarded TCG/KVM
boots at 96/320 MiB, complete transcript validation, all repository and affected
regressions, and separately reported VirtualBox capability results. Keep failed
attempts and resource-pressure observations. This record remains proposed until
those results are recorded.

Returning one read-only libc mapping does not establish dynamic linking, main
`true` entry, Linux exit, executable remapping or Antimatter execution. The next
request must be observed before selecting another Linux policy.

Reaching the fresh request proves actual root selection and resumed interpreter
execution. It does not by itself prove that a candidate leaf acquired Accessed;
the interpreter may proceed using previously read headers. Hardware-bit mutation
tests and observed guest execution are distinct evidence.
