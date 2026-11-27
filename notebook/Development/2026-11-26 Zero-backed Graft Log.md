# Zero-backed graft — 2026-11-26

## Starting point

The isolated loader checkout started at `bfb28be7870ebd0a903f6b5218bd3fd9dcd87a9a`.
[ADR 0123](../../docs/adr/0123-prepare-pinned-linux-zero-backing.md)
qualified the detached storage owner and the pinned anonymous geometry.
[ADR 0124](../../docs/adr/0124-publish-and-withdraw-a-zero-backed-graft.md)
brings the backing into the controlled caller's page tables under a
fresh sealed reply.

The controlled fixture reserves seventeen pages and starts with six
file-backed pages. Two prior writable pages hold caller changes before
the anonymous reply. The fresh region replaces two read-only pages and
populates eleven absent pages. The actual Linux case still has a
531-page reservation and six prior writable pages.

## Controlled observation

The four controlled boots completed the creation, execute, writable,
and anonymous replies. Every reply retained the full saved caller
frame except RAX. The zero transaction verified 53,248 fresh bytes and
8,192 snapshot bytes. The caller scanned the complete fresh interval
in ring 3, wrote and read back both endpoints, and preserved its
earlier writable bytes. The kernel read, wrote, read back, and restored
an exact two-byte pair across the old and new backing.

The fresh region remained NX. The actual fetch at `0x100004000`
produced page fault vector 14, error code 21, and the same RIP and CR2.
The peer continued and the allocator, task, circle, CPU, and TLS
state returned to the starting state. The standalone verifier refused
72 deliberate mutations across the four controlled captures.

Host tests exercised 39 uncertain leaf store and readback outcomes
and three uncertain parent publication outcomes. Retained cleanup
rejects release before both withdrawal and candidate table scrubbing.
The first focused compile exposed a feature attribute placed on a
call operand. The corrected version uses feature-gated local bindings
and passes the focused tests and freestanding lint.

## Evidence locations

The run directory is
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-zero-graft-2026-11-26`.
It retains the source freeze, packaged fixtures, QEMU logs, emitted
reviews, and qualification receipts. The zero profile's emitted review
covers trusted stack selection, normalized entry frames, both CR3
reloads, the sealed reply, and the cleanup order. Its kernel stack
measurements cover resolved paths with documented formatter and
stack-domain limits.

The original Linux executable, interpreter, libc, and controlled
writable fixture inputs match the preceding checkpoint. The rebuilt
Linux and controlled writable kernels and boot images have new hashes.
Those profiles therefore receive fresh regression boots.

## Regression evidence

The controlled zero, controlled writable, and pinned Linux profiles each
passed four boots at 96 and 320 MiB under TCG and KVM. The standalone
audit checked 4 zero, 16 writable, and 44 Linux lifetimes. All Linux
record fields matched their preceding qualified captures at the same
backend and RAM size. The unchanged loader again reached
`mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)` at sequence 15.
That request remains pending in the Linux profile.

## Qualification retries

The first full `make check` run exposed eleven tooling precedence
failures. The affected selectors now recognize the new proof flag
when called directly. The targeted feature and selection tests
pass. The three proof images, kernel ELFs, and input sets rebuilt
byte-for-byte after the host-only correction. The emitted and
independent transcript audits were rerun against the corrected
813-file source freeze.

The next run stopped at the disk headroom guard. Clearing the
isolated worktree's regenerable Rust incremental cache raised
available space from 2.4 to 19.4 GiB. The repository checks then
restarted with the same frozen source and proof artifacts.

## Checkpoint

All 21 repository checks passed. The direct zero and writable
mapping smoke targets also passed at both RAM sizes. The final
audit checked the 813-file source freeze, the twelve independent
guest captures, both retained qualification stops, and preservation
of the original checkout. The qualification summary is
`qualification/summary.json` in the run directory, with SHA-256
`18e1918da19374b94e2297d7a49bb84aa332960cecbb1c3711123e55e2a002bc`.
