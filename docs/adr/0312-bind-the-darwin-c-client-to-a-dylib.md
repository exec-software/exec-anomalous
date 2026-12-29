# ADR 0312 — Bind the Darwin C client to a dylib

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0274](0310-link-an-independent-darwin-runtime.md) and [0275](0311-run-the-darwin-dimension-c-consumer.md)

## Context

The static C test resolves all symbols on the build host. A program that
imports a dimension at load time needs the guest to identify its provider,
read its exports and install pointers before user code starts. The
earlier admission plan allows returns into only one executable prefix.
Extending that prefix through a second image would also admit addresses
in the pointer table and the gap between images.

## Decision

Add an opt-in `darwin_dynamic_test` controller. The [Darwin dimension](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/5a062b502aa3633b2e9c6766bca8ebba06235e3a)
uses the same C11 object as the static test and links a separate Ny
dylib. LLD emits chained fixups in a position-independent executable,
which the controller places at its preferred address. The host preserves
both files in full, including the encoded pointers. The kernel checks
both digests before resolving anything.

Use the existing privileged [Mach-O adapter](https://github.com/exec-software/exec-anomalous-crates-macho-adapter/tree/edf6bba0323b19439ed21fed1318ea2f8e41b3fb)
to read the entry, dependency, install name, import ordinals, chained
fixups and export trie. This keeps format validation in the same
allocation-free Rust reader that checks the segment envelope. It returns
a plan and has no mapping authority. The host packaging and replay code
extend the existing image builder. The runtime function and the separate
service remain Ny. The x86-64 bindings and entry shim stay unchanged.

Match exactly one embedded provider by its install name,
`@rpath/libanomalous_darwin.dylib`. The name and the executable's
`/usr/lib/dyld` command are metadata. Neither initiates a path search.
Only the three strong functions in the public Dimension test are eligible.
The controller checks the slot order, addresses, unique targets, entry
and code extent. It fills and reads back the private global offset table
(GOT) through the supervisor alias before activating the root. User
permissions are read-only and non-executable from the beginning. At each
trap the kernel checks all three words again through the live caller's
copy authority.

Use three exact executable intervals for the client instructions,
jump stubs and dylib code. Recheck these intervals and the complete
mapping plan before allocating pages. Give the selected caller four
mappings. The native veil keeps its three mappings and the ordinary
circle limit stays unchanged. Both link-edit segments stay unmapped.

## Consequences and alternatives

Host patching would leave guest resolution untested. A general userspace
linker would also need a library namespace, multiple-image lifetimes and
rules for requesting mappings. This decision bounds the new privileged
work to one authenticated pair with no filesystem access, lazy binding,
rebases, re-exports, callbacks or additional native authority. Other
images and threads require separate decisions. The static profiles
still validate direct linkage and the raw syscall contract.

## Verification

Follow the [dynamic guest guide](../optional-runtime.md#darwin-dynamic-linking).
Compare the original chained words with the three pointers reported by
the guest. Require both writes to trap inside the dylib, both signed
results to reach the C frame, and status zero with all resources returned.
Replay each transcript under its own profile and reject all substitutions.
Run `./djinn check` for parser, mapping, admission and replay tests, and
`./djinn run -- normal-exclusion` to check the ordinary disk. The
[readiness specification](../../specs/system/execution-readiness.md#darwin-x86-64-dynamic-linking-2026-12-28)
lists the expected addresses.
