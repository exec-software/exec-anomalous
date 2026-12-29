# ADR 0298 — Separate Windows code and imports

- Status — Accepted for the planned Windows peer
- Date — 2026-12-28
- Related decisions — [0256](0256-plan-a-windows-image-in-a-ny-user-task.md) and [0257](0257-deliver-a-windows-image-after-boot.md)

## Context

GetKey used one executable mapping for both code and bound import addresses.
Each task already owns three mappings for its image, writable state and
stack. Splitting the image into two independently owned mappings would
exceed that budget. GetKey also used to require specific caller stack
offsets for the byte and the transferred count.

The vessel moved to a newer NIL SDK while the Windows planner still
checked its own list of older hashes. A checkout that passed either
check failed the other.

## Decision

Keep ownership and teardown at the extent level. Permit one read-only
image extent with a nonempty executable prefix and a nonempty
non-executable suffix. Derive each leaf's flags from its page index.
Check those flags when walking, detaching and restoring the extent.
Keep uniform permissions for other clients.

Only the prepared Windows task selects the split. Require the executable
bytes and all five import targets on page one and the import table and
read-only tail on page two. Keep the two runtime helpers used for peer
I/O on the first page. Leave the native task and Ny planner free to
execute both of their own pages. Before entry, verify physical addresses,
effective permissions and processor protection state. Report the result
as `kernel.ny_vessel.image.sections`.

Accept disjoint, bounded byte and DWORD locations in the live caller
stack beyond the Win64 argument area. Reserve space for the native call
chain. The one-byte write can also read initialized data after the five
bound pointers. Check the whole handle, direction, count and synchronous
calling convention before calling a native rite.

Expose the existing Rust artifact check as `cargo xtask ny-vessel-sdk-path`.
The Ny planner build uses its resolved directory. Centralizing this check
in the existing artifact tool keeps the source of trust identical for both
builds. The read-only transcript verifier gains a separate sectioned
profile so earlier logs keep their original contract.

## Tradeoffs

The image must fit two pages. The packaging checks now depend on the
particular layout of the native vessel and the pinned runtime. A future
runtime change may require another link layout. This profile neither
parses arbitrary PE permissions nor adds a general memory protection API.

The NIL source workspace now pins independent units. Updating those
sources is separate from qualifying a compiled SDK generation for a
guest. The older Ny object proof retains its own generation.

## Verification

Run `cargo xtask ny-vessel-sdk-path`, `./djinn run -- ny-vessel-inspect`,
`cargo test -p kernel --lib` and `cargo test -p xtask ny_vessel`.
Run `./djinn run -- windows-x64-getkey-smoke`. A successful transcript
has 51 records, including the page check immediately after preparation.
The trace for input A must enter the publisher's code, return from both
native I/O calls and exit with 97. Repeat with the previous SDK in an
isolated checkout to verify that the build stops before compiling Ny.
