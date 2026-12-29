# ADR 0323 — Read a file from a server

- Status: Accepted; a file arrives in blocks and its bytes are the bytes that
  were sent
- Date: 2026-12-29
- Follows: [ADR 0322](0322-claim-the-address-and-use-it.md)

## Context

Every exchange so far has been one this kernel dictated the shape of. It sent
bytes and looked for an answer, or read a reply whose every field it had
written moments before — a transaction identifier it chose, an address it
asked for, an echo payload it supplied. Nothing had yet checked a number
computed by somebody else over bytes this kernel had not seen.

ADR 0321 proved the outbound pseudo-header by a server answering at all. The
other direction — whether this kernel correctly checks a sum a server
computed — had no evidence either way.

## Decision

Read a file from the backend's own file server.

This needs **no listening socket on the host and nothing forwarded into the
guest**: the backend serves the file from inside the emulator process, so the
restriction that nothing is reachable off this machine is untouched. The
directory holds exactly the one file the guest asks for, written by the same
function the verification compares against, so the two cannot drift.

**A short block ends the transfer.** There is no length field anywhere, so a
file whose length is a whole number of blocks ends with a block carrying
nothing. That is not a special case in the code: an empty block is a short one.
The file served is deliberately *not* a whole number of blocks, so the partial
case is the one exercised, and a test asserts that property of the fixture so a
later change cannot quietly stop exercising it.

**A block out of order is refused rather than appended.** A repeat means an
acknowledgement was lost, and appending it would corrupt the file with a
duplicate 512 bytes while the length still looked right.

**An error from the server is told apart from silence.** A server that refuses
has given a real answer: the file is not coming and waiting longer will not
help.

**The content is checked, not just the length.** The kernel reports a sum over
what it read; the verification computes the same sum over the file it served,
with its own implementation of the arithmetic written from the specification
rather than copied. Agreement means the file arrived, rather than that one
function agrees with itself.

## Consequences

The inbound checksum path is now exercised by a real peer. The transfer also
depends on both things this kernel learned rather than assumed — the gateway's
hardware address and its own granted address — so it is a test of those too.

The lease is still never renewed or released, as in ADR 0322.

## Evidence

Live, stable over three runs: 1500 bytes of `probe.bin` read in 3 blocks,
summing to 51660, which is what the file the backend was given sums to.

**The control for this record's claim.** Reading each block's datagram under a
*different* source address, so the pseudo-header this kernel rebuilds no longer
matches the one the server summed, refused every block and the transfer never
finished. So the inbound sum is genuinely checked against the server's
arithmetic. Dropping one byte from the last block was caught as a length
mismatch.

### Two things measured that were not what I expected, recorded rather than quietly fixed

**This server answers from the port the request was sent to.** The protocol
says a server picks a fresh port for each transfer and expects the rest of the
conversation there; this backend uses port 69 throughout. The verification
originally refused port 69 on the reasoning that a kernel reporting it must
have assumed it — and that assertion failed against a working transfer.

It was also never evidence of what it claimed. It asserts a property of the
*server*, not of this kernel: a kernel that hardcoded 69 would pass it here
too. So the check is now only that a port was read from a block at all, and
**that the port is learned rather than assumed rests on a host test alone**,
over a server that does use a fresh port. This run cannot distinguish the two
behaviours. That is the inverse of ADR 0321's situation, where the live run
supplied what host tests could not.

**Removing the block-ordering guard changes nothing live.** The backend never
repeats or reorders a block, so the guard is never reached in a passing run.
Its only evidence is its host tests. Stated here because a guard whose live
control is silent should be known to be untested live rather than assumed
covered.

**A swapped pair of addresses is invisible to the pseudo-header.** Found while
building the control above: the pseudo-header is a *sum*, and addition does not
care about order, so exchanging the source and destination produces an
identical sum. A live transfer read with the addresses swapped completed
normally. This is a property of the checksum rather than a fault, and it is now
asserted by a test so it is a known limitation rather than a surprise: anything
that needs to know which address is which must read the header, not trust the
sum to have checked.

`cargo test --package kernel --lib` passes 981 and `cargo test --package xtask`
passes 707, with 38 transcript tests. `cargo fmt --all --check` is clean, all
three clippy runs are silent, `tools/source_units.py verify` passes, the djinn
suites pass and both images build.
