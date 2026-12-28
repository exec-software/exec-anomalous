# ADR 0237 — Supply the Android linker's entropy request

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0236](0236-check-the-android-linker-device-path.md)

## Context

After the access check, Bionic asks for 40 bytes with
`getrandom(buf, 40, GRND_NONBLOCK)`. The deterministic `AT_RANDOM`
fixture would make a successful reply misleading. A file read would
require a separate device contract. Passing the bytes through the
observer would also expose them to its memory and copy journals.

## Decision

Keep the first seven launches. In the eighth the observer accepts the
pinned argument triple only at sequence 8 after acknowledgement 7.
Native operation 42 proposes the sequence, destination and length with
three zero words. The observer supplies no payload. Only the Android
linker test dispatches this operation. The ordinary image and the Linux
command profiles gain no entropy provider.

Authenticate the suspended caller and its saved frame. Require the full
writable span in its original stack at RSP plus `0x88`. Compare the
destination with the original bytes across refused proposals and replies
and under the prepared transition. Retain only one proposal for the
current call. Require operation 20 to carry its token and the exact
result 40. Recheck TLS, the thread registration and the caller's mapping
before obtaining any output.

Check guest CPUID for RDRAND on the executing processor. Accept five
64-bit words, allowing at most ten attempts per word. Only the
instruction's success indication determines whether a word is valid.
Missing support or exhaustion stops the test with
`android_entropy_unavailable` before a caller write. Erase any partial
draw. On success, use the suspended caller's existing checked write and
readback operation, erase both temporary buffers and commit the reply.
Return the byte count to Bionic and the sequence and count to the
observer. Keep output bytes and their digests out of the transcript.

## Consequences

The test trusts the guest CPU and its virtual machine monitor. A
successful call demonstrates the copy and return path. It establishes
no entropy quality, hardware provenance, reseeding or general random
service. Replay checks the public metadata and register transitions.
It cannot independently establish the contents of a previous draw.
The explicit erasure covers the two buffers, with no guarantee about
compiler temporaries or registers.

The existing Rust observer, protocol and verifier must agree on the
same freestanding call layout and retained boot evidence. Extend those
components together to keep that contract testable on the existing
image. This adds no standalone service, application API or Dimension
operation. The Linux command probes retain their existing fallback.

## Verification

Run [the linker smoke and transcript checks](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md).
Require a stale sequence, another writable destination, a duplicate
proposal, a stale token and a short completion to leave the caller
pending. The successful return must lead to the second `mmap`. Mask
RDRAND to verify the explicit failure. Run
`cargo test --locked -p kernel --lib --features android_linker_test`
to exercise stack geometry and retry exhaustion at each word.
