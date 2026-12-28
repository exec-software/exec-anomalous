# ADR 0273 — Check Darwin BSD replies in the caller

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0242](0242-widen-the-caller-return-to-carry-a-darwin-failure.md), [0259](0259-run-darwin-as-a-sibling-personality.md) and [0272](0272-run-a-static-darwin-program-through-a-ny-veil.md)

## Context

The original Mach-O wrote one line and exited. Its second call showed
that the first call returned, but the program never read the result.
The kernel compared the saved frame before IRETQ. We also need to know
what the caller sees after IRETQ, including when a BSD call fails.

## Decision

Extend the single static test program from ADR 0272. Keep its entry,
stack, memory permissions and separate Ny service. The 446-byte image
makes three calls from ring three.

| Call | Incoming CF | Required result in the caller |
| --- | --- | --- |
| `write(-1, message, 10)` | 0 | CF set, RAX = 9 (EBADF), RDX unchanged at 10 |
| `write(1, message, 10)` | 1 | CF clear, RAX = 10, RDX = 0 |
| `exit(0)` | — | No return |

Writing -1 to EDI puts `0x00000000ffffffff` in RDI. Both writes pass
the same valid pointer above 4 GiB. The first instruction after each
SYSCALL branches on carry. The caller then checks both full-width
registers. Any mismatch or a returning exit reaches UD2 at `0x1000001b2`.
Starting each write with the opposite carry tests both transitions.

Follow the [XNU x86-64 return path](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/dev/i386/systemcalls.c#L383-L411).
An ordinary error leaves RDX untouched. The native gate requires zero in
the unused secondary slot on failure. The kernel keeps the original RDX
in the saved frame and the caller reuses that count and RSI for its
retry. A successful [write](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/syscalls.master#L44)
returns a signed byte count and clears RDX. This refines the broader
frame allowance in ADR 0242.

Each invocation gets its own sealed handoff. The first request passes
the registers to Ny without copying any output bytes. The second stages
ten bytes from the caller under its own page tables. The Ny veil supplies
each answer and closes its previous invocation before reading the next.
The kernel checks the expected site and reply for this fixture, compares
all 22 frame words and binds any staged output to that completion. Only
the successful retry contributes bytes. Publish the result after both
tasks retire and the original resources are restored.

Extend the existing Rust xtask generator and verifier together. They
already own the embedded image, normal-kernel exclusion and strict
serial replay. A separately assembled version in the Darwin tools unit
checks all instructions and data independently. No service policy moves
into the generator or kernel. This introduces no application kit API.

## Alternatives and consequences

A second image could keep the earlier test unchanged. The combined path
also proves that the same caller and service can recover, reuse the
pointer and complete a second handoff. This changes the fixture digest
and log format. Replay earlier logs with the earlier verifier.

The test covers one descriptor error. It supplies no general descriptor
table, bad-pointer semantics, dynamic linker, Mach service or external
program loader. The original bounds on guest admission remain in force.

## Verification

With the [pinned guest SDK](../optional-runtime.md#pinned-guest-sdk),
run `./djinn run -- darwin-image-inspect`, `./djinn run -- darwin-veil-policy`
and `./djinn run -- darwin-application-smoke`. The last command checks
the normal kernel and boots at 96 and 320 MiB. Each log must have eight
boot records followed by ready, refused, held, write, exit and passed.
The verifier requires zero bytes on refusal, one ten-byte line, three
traps, two replies, one terminal exit and restored resources. The two
free-frame counts must differ by 57,344.

For a negative control, stop a disposable TCG guest immediately after
either write at `0x100000181` or `0x10000019c`. In separate boots,
invert CF, change bit 32 of RAX or set bit 32 of RDX. Also try clearing
RDX on the first return. Each should reach the caller's UD2 and report
vector 6 without a success record.
