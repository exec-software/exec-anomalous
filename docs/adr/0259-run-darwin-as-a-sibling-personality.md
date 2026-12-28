# ADR 0259 — Run Darwin as a sibling personality, not a Linux variant

- Status — Proposed
- Date — 2026-12-27
- Related decisions — [0053](0053-prove-a-supervised-userspace-syscall-veil.md), [0079](0079-reach-an-unchanged-linux-interpreter-service-boundary.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0241](0241-admit-a-bounded-thin-mach-o-subset.md) and [0242](0242-widen-the-caller-return-to-carry-a-darwin-failure.md)

## Context

ADR 0241 admitted a bounded Mach-O subset and ADR 0242 designed the return
widening a Darwin failure needs. Neither says where Darwin execution lives
relative to the Linux work, and the answer is not obvious: Android reached its
checkpoint as a 143-line observer inside `linux_loader_entry_runtime`, because
Android *is* Linux at the trap boundary and differs above it.

Darwin is not. ADR 0241 recorded the divergences; the load-bearing ones here
are that the call class sits in the top byte of RAX, that a BSD failure is the
carry flag rather than a negative return, and that the real surface bottoms out
in Mach message passing rather than a call table. Reusing the Linux decode by
widening it would mean a conditional in every one of those places, in code whose
whole value is that it is small enough to audit.

Reading the tree for where a personality actually attaches found the seam is
already in the right place, and narrower than expected:

- `artifact.linux` is a `bool`, but every one of its twelve use sites is the
  same predicate — is this a foreign application rather than the native loader
  — and the field itself is `#[cfg(feature = "linux_application_test")]`.
- `linux_syscall.rs` states in its own header that it is "feature-private
  long-mode SYSCALL entry ownership, not Linux service policy". The entry
  builds a frame and returns by `IRETQ`. Nothing in it is Linux-specific; the
  name is history. A Darwin caller on x86-64 issues the same `syscall`
  instruction and arrives the same way.
- `application_profile_runtime.rs` already permits the carry flag in its user
  flags mask, so no privilege decision has to change for ADR 0242 to land.

## Decision

Darwin is a sibling personality beside Linux, not a mode within it.

Personalities are selected by feature and are never co-resident. A kernel is
built with the Linux personality or the Darwin personality; `darwin_*` features
do not enable `linux_application_test`, so the `linux` field and its twelve use
sites do not compile into a Darwin kernel and need no widening. This is what
choosing "alongside" buys: two personalities each small enough to read, rather
than one carrying a conditional for both. It also means the Linux proofs are
untouched by Darwin work, which matters while Linux is the regression that
keeps the foreign path honest.

Share the mechanism, split the meaning. The SYSCALL entry, the scheduler, the
owner model, task setup, blocking and retirement are personality-neutral and
are reused as they stand. What splits is the part that reads a foreign number
and writes a foreign answer: a `darwin_application_profile` beside
`linux_application_profile`, and Darwin's own decode beside `linux_syscall`'s.

Keep the format in the kernel and the call policy in the veil, as the ELF path
already does. `anomalous-elf-adapter` is a kernel dependency and the ELF parse
happens kernel-side, while syscall policy lives in the veil under ADR 0053.
Darwin follows that split exactly, which is why `anomalous-macho-adapter` was
written as geometry (`macho`, `universal`, `identity`) separate from ABI policy
(`darwin_trap`): the first group is kernel-side, the second is the veil's.

## Consequences

The first Darwin guest checkpoint can be narrow, and deliberately is: map an
admitted thin image, enter ring three at the entry the image declares, and hold
the first trap without answering it. That reaches real Darwin instructions
executing under this kernel without needing the ADR 0242 widening, a Mach
message implementation, or any Apple component, because a held trap is not yet
a reply. It is the same shape of checkpoint as the Android one, for the same
reason: it proves arrival before it claims service.

A Darwin veil vessel is a later and separate question, and a real one. New code
above the kernel starts in Ny under ADR 0045, and the Ny toolchain could not
express this policy when this record was written. The gap was measured rather
than assumed, and it was not the one `vessels/anomalous-ny-vessel/vessel.ny`
names: the absent array ABI is a real limit but not the binding one. Two others
were, each only visible at a later stage than the last.

A declaration taking `ptr<u8>` type-checked, appeared in reflection correctly
typed, and lowered to NIL; only native codegen refused the operand, because the
host-call profile admitted just `i64`, `f64` and `text`. Behind that,
`allocate<T>` lowered to `calloc` and `deallocate` to `free` even under
`--freestanding`, so any allocating vessel object carried libc names its own
import check exists to reject. A byte buffer could neither be passed nor
obtained.

Both are now fixed in the NIL framework rather than worked around here, as the
project's rule requires: `exec-nil-framework` NIL-0040 admits `ptr<T>` as a
host-call argument and routes freestanding allocation through `nyrt_alloc`,
the region a host installs. `array<T>` is deliberately still excluded, because
a native array is a runtime descriptor carrying element kind and stride and
passing one would hand the host an opaque runtime object rather than bytes —
which is why the copy-into-a-buffer shape is the right one and the pixel-buffer
framing was the wrong diagnosis.

That generation is now the one this repository builds against, and the veil is
written in Ny accordingly: `vessels/anomalous-darwin-veil/darwin_veil.ny`
carries the selector decode, the class table and the failure shape ADR 0242
designed. It builds through the vessel pipeline to an object that imports its
three host symbols, the runtime ABI, and no libc name.

What the veil decides is checked rather than asserted, through
`darwin-veil-policy`: fourteen cases, each with the outcome it must answer, and
the test provokes a wrong answer as well as a right one. The policy
distinguishes an undefined call class from a declined one, which matters
because on x86-64 the class byte is the only thing separating a Darwin BSD call
from a bare Linux syscall number; collapsing them would hide a misrouted caller
behind the answer given to a Mach trap.

The vessel is not yet delivered to a guest — it has no entry stub or linker
script, and no artifact build. Until that lands the kernel-side checkpoint
holds traps rather than serving them, which needs no vessel at all.

Nothing here commits the carry-flag widening. ADR 0242 still lands with the
profile that drives it, and a held trap does not drive it.

## Refusals

A Darwin kernel does not build the Linux personality, and a Linux kernel does
not build Darwin's. A build that selects both is a configuration error rather
than a composition, because the two define the same seam differently and there
is no caller that needs them at once.
