# ADR 0211 — Copy Linux standard input through cat

- Status — Accepted for the opt-in, pinned cat launch
- Date — 2026-12-25
- Extends — [ADR 0209](0209-back-the-linux-echo-allocation.md) and [ADR 0210](0210-capture-linux-echo-output-and-exit.md)

## Context

The echo launch shows that a Linux program can write its argument to a
bounded capture. Reading two different inputs with the same executable
also lets us test whether the caller receives the right bytes and whether
the next write uses the count returned by the read. A shorter second input
can expose a stale length or a stale tail. Embedded zero and non-UTF-8
bytes exercise the entire path without relying on text rendering.

## Decision

Run the pinned `/usr/bin/cat` with no operands. The Linux veil selects
one immutable, read-only file for descriptor 0 at launch. The first
eight launches use `61 6c 70 68 61 00 ff 6f 6d 65 67 61 0a`. The last
uses `43 61 74 0a`. The caller cannot switch files. Keep the closed
library descriptor independent of all three standard streams.

| Call | Linux request | Committed effect |
| ---: | --- | --- |
| 32 | `fstat(1, 0x7fff0000fb30)` | Describe the private output pipe. |
| 33 | `fstat(0, 0x7fff0000fb30)` | Replace that status with the regular file status, including the selected size. |
| 34 | `fadvise64(0, 0, 0, 2)` | Accept the sequential access hint and leave the file position unchanged. |
| 35 | `read(0, 0x180001000, 131072)` | Deliver the selected contents and return the number of bytes delivered. |
| 36 | `write(1, 0x180001000, n)` | Require the committed read count, capture the live caller bytes and return that count. |
| 37 | `read(0, 0x180001000, 131072)` | Return zero for EOF without staging or copying any bytes. |
| 38–40 | `close(0)`, `close(1)`, `close(2)` | Close each descriptor once in order and retain the committed capture. |
| 41 | `exit_group(0)` | Accept the zero status, retire the caller and veil and preserve the independent peer. |

Use the existing 144-byte x86-64 status encoding. Both queries reach
the same stack address 168 bytes above the held stack pointer. Require
the previous status as the second delivery's original contents.
The input has inode 2, one link, mode `0100400`, UID and GID 1000,
a 4096-byte preferred block size and one allocated block. The veil
supplies the Linux encodings and the syscall policy.

Check the entire requested read span inside the live writable heap,
including overflow. Only the returned prefix may change. The supervisor
binds the bytes, original contents, destination and count to the held
request. Commit the delivery with the scheduler reply. For the write,
the veil copies from the suspended caller under the new request. Compare
the copied bytes with both a fresh readback and the committed read
before publishing the capture. A failed attempt publishes nothing.
Each subsequent operation requires the previous acknowledgment.

## Consequences

The first seven launches stop at successive pending calls 34 through 40.
The last two exercise the complete path with different file sizes.
The host verifies both captures as bytes and displays only the final
text capture after both memory sizes agree. Keep `true` and `echo` as
separate regressions.

The existing native requests and reply format suffice. This proof
provides one nonempty read and one write per completed launch. File
selection by pathname, caller-supplied input, interactive streams,
partial writes and repeated nonempty reads remain open.
