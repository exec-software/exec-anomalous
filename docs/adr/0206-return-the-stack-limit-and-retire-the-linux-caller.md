# ADR 0206 — Return the stack limit and retire the Linux caller

- Status — Accepted for the opt-in single-caller Linux proof
- Date — 2026-12-21
- Extends — [ADR 0205](0205-protect-the-launched-linux-images.md) and [ADR 0130](0130-return-the-pinned-linux-loader-tid.md)

## Context

After the three relocation protections, libc asks for the process's
stack limit. The original launch supplies a fixed sixteen-page stack.
Its mapping already determines both the current allocation and the
largest stack that this caller can use. The host's limits are irrelevant
to this guest. The [Linux resource-limit interface](https://man7.org/linux/man-pages/man2/getrlimit.2.html)
allows the caller to read both limits without changing either.

## Decision

Keep scenario 20 at the unanswered query. Extend scenario 21 through two
existing native operations, staged output and completion. Keep the Linux
syscall numbers, argument meanings, limit encoding and exit policy in the
userspace veil.

### Read the stack limit

After acknowledgement 24 the veil accepts only sequence 25, syscall 302,
with arguments `(0, RLIMIT_STACK, NULL, 0x7fff0000faa0)`. Encode the soft
and hard limits as two little-endian 64-bit values of 65,536 bytes each.
The other two argument registers have no meaning for this request. Admit
no limit update, cross-process query or stack growth.

Hold the caller throughout staging and completion. Require the committed
interpreter protection, the same suspended request, a closed descriptor
report and a destination eight bytes above the saved stack pointer.
Check the entire 16-byte range against the original stack and verify
the caller's writable translation. Capture the bytes before staging.
Keep the output separate from the four completed file deliveries.

Refuse completion without a stage token. Refused stages and completions
must preserve the original bytes, request and authority to reply. Before
the prepared reply can commit, check those observations again. Verify
the physical output by reading it back. Return zero in RAX, preserve
the remaining saved registers and clear the stage and scratch storage.

### Accept a terminal status

After acknowledgement 25 the veil accepts only sequence 26, syscall 231
with status zero. The other five argument registers are unspecified.
Submit `retire_caller` with zero status and no stage token. Bind the
receipt to the actual held request and scheduler authorization. Retire
the caller and veil and select the surviving peer before recording a
successful exit. Never resume the caller or manufacture a reply to this
request.

Keep the held sequence at 26 and the last committed reply at 25.
The verifier requires the exit receipt, the original suspended frame,
the terminal boundary and cleanup to agree. An unanswered request or
a fault alone cannot establish a successful exit. Preserve the private
TID word and robust-list registration until teardown under ADR 0130.
No other thread observes them. Shared TID clearing, futex wakes and
robust-lock recovery remain outside this proof.

## Memory and lifetime checks

Compare the complete data regions across each permission change. After
the program runs, recheck every translation path and compare the protected
prefixes byte for byte. The writable suffixes can change during process
startup and exit. In scenario 21 the before, after and terminal digests
for each image cover the same protected prefix.

| Owner | Bytes checked across protection | Bytes checked at exit |
| --- | ---: | ---: |
| libc | 24,576 | 16,384 |
| Executable | 8,192 | 4,096 |
| Interpreter | 16,384 | 8,192 |

Keep the earlier scenarios' comparison lengths. Restore the original
launch mappings only after retirement, release all three tasks and verify
the original CPU and allocator state. This decision covers one pinned
program and one zero-status exit. Other programs, output services and
thread groups require separate evidence.
