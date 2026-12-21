# ADR 0210 — Capture Linux echo output and exit

- Status — Accepted for the opt-in, pinned echo launch
- Date — 2026-12-21
- Extends — [ADR 0206](0206-return-the-stack-limit-and-retire-the-linux-caller.md) and [ADR 0209](0209-back-the-linux-echo-allocation.md)

## Context

After mapping the heap, libc inspects descriptor 1 before writing.
The read-only library service reserves the standard descriptors and
has already closed its own descriptor 3. Its file status would describe
the wrong object. The caller needs a separate output destination, and
the verifier needs to distinguish a real write from a successful return
with no captured data.

## Decision

Give each echo launch a private, bounded output capture. The userspace
Linux veil recognizes the following requests in order, each after the
preceding reply has been acknowledged. Keep the earlier stopping points
and add one launch for each new stopping point.

| Call | Linux request | Effect |
| ---: | --- | --- |
| 32 | `fstat(1, 0x7fff0000faf0)` | Deliver the 144-byte x86-64 status on the caller stack and return zero. |
| 33 | `write(1, 0x1800002f0, 10)` | Capture ten bytes from the live private allocation and return ten. |
| 34 | `close(1)` | Close the producer once and retain its output. Return zero. |
| 35 | `close(2)` | Close the second standard stream once and return zero. |
| 36 | `exit_group(0)` | Accept status zero and retire the caller and veil without resuming the caller. |

Describe descriptor 1 as a FIFO with owner read and write permissions,
inode and link count 1, the launch UID and GID of 1000 and a preferred
block size of 4096. Zero every other byte, including padding. Use the
existing stack delivery path. Bind the staged bytes, prior contents,
destination and result to the same held request. Leave the library
service closed throughout.

For the write, the veil reads the requested bytes in order through the
existing caller-byte operation. The supervisor checks the entire extent
against the live heap and compares the copy journal with a second read
under the same suspended caller authority. A premature completion or a
short result publishes nothing. Commit the capture once with the prepared
scheduler reply. Retain it across both closes, emit it with its request
and neighboring correlations, then clear it.

The last launch must acknowledge both closes before requesting exit.
Require the final frame, the accepted status and retirement evidence.
Preserve the independent peer and release the heap, thread pages and
older mappings in order. Keep the silent `true` profile's exit at call 26.

## Consequences

The host verifies the complete pipe status and compares the captured
bytes to `Anomalous\n`, including the final newline. The two-size smoke test
displays the final capture once after both boots agree. Earlier launches
still exercise containment at each intermediate request.

The existing native operations and request format suffice. This decision
covers a single fixed invocation. Interactive terminals, general pipe
semantics, partial writes, arbitrary programs and a general descriptor
table remain separate work.
