# ADR 0313 — Initialize Darwin library dependencies

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0275](0311-run-the-darwin-dimension-c-consumer.md) and [0276](0312-bind-the-darwin-c-client-to-a-dylib.md)

## Context

A library can import another library, hold a pointer to its own data
and require initialization before the client runs. The single-provider
test exercises none of those cases. Resolving names alone cannot show
that the second library ran first or that its pointers followed its
load address.

## Decision

Add the opt-in `darwin_startup_test` profile. Link the existing Dimension
C11 object to two libraries built by the [Darwin runtime](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/17b1ca2b2697e29cc5328f60f4f80d067b200226).
The executable lists bindings first and reply second. Bindings provides
`_write` and `__exit`. Reply provides `___error` to the client and a Ny
result function to bindings. Reply has a local constant pointer that
must be rebased when it moves from its preferred address of zero.

Keep the three complete Mach-O files in read-only kernel storage. The
existing Rust image builder checks sizes and digests, embeds the original
files and compares them to the final ELF symbols. Extending its existing
packaging and replay checks keeps a single path for verifying read-only
placement and boot evidence across all Darwin profiles.

After independent kernel digest checks, the privileged [Mach-O adapter](https://github.com/exec-software/exec-anomalous-crates-macho-adapter/tree/c6b96264252712ad0f3e2fe0c67ead9b1ce7921f)
matches install names and dependency ordinals, reads the export tries
and chained pointers, and orders the two `__init_offsets` entries by
dependency. It returns a bounded plan with no allocation or mapping
authority. The controller checks the exact slots, targets, entry and
constructor PCs. It copies six pages into an inactive address space,
patches five words through the supervisor alias and reads them back.
The three data pages are read-only and non-executable for the caller
throughout. All three link edits stay outside the user mappings.

Only the initial client frame receives the two user PCs in R12 and R13.
The x86-64 shim calls them in user mode, verifies the final marker,
clears the registers and calls C. These registers and the word at stack
top minus eight form a private test convention. Reply checks the rebased
pointer against its own constant and uses the pointed-to value to mark
completion. Bindings checks that value before writing the final marker.
The kernel verifies all five live words, both cleared registers and the
marker at each trap. The existing Ny veil and syscall authority stay
unchanged.

## Consequences and alternatives

Passing two checked PCs avoids giving a user loader new mapping rights
or running library code in the kernel. Keeping the compiler-generated
offset tables exercises startup ordering even when file order differs.
A fixed graph and private stack convention limit the result to this
one single-threaded program. The design adds no filesystem search,
general dyld protocol, arbitrary initializer ABI, lazy binding, teardown
callbacks or runtime loading. The original four profiles remain separate.

## Verification

Follow the [startup guide](../optional-runtime.md#darwin-library-startup)
and [readiness contract](../../specs/system/execution-readiness.md#darwin-x86-64-library-startup-2026-12-28).
Check the encoded words against the resolved guest addresses. Require
the 17-record lifecycle at both RAM sizes and reject the same evidence
under every earlier profile. Exercise reversed file order and a different
placement in the adapter tests. Run `./djinn check` and
`./djinn run -- normal-exclusion` for regression and isolation coverage.
