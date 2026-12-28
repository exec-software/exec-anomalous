# ADR 0212 — Start Android with the native NDK

- Status — Accepted for the x86-64 experiments described here
- Date — 2026-12-25
- Related — [ADR 0008](0008-isolate-foreign-platform-compatibility.md), [ADR 0052](0052-prove-linux-startup-and-record-device-syscalls.md), [ADR 0074](0074-plan-linux-images-and-initial-stacks.md) and [ADR 0211](0211-copy-linux-standard-input-through-cat.md)

## Context

With three pinned Linux commands reaching exit, the next compatibility
target is Android, followed by macOS, iOS and Windows. Keep the Linux
baselines available throughout. The Apple feasibility review still applies.
This sequence sets research priorities and makes no compatibility promise.

An Android x86-64 program can share ELF geometry and the Linux syscall
convention with our existing examples. Its runtime expects a different
interpreter, libraries and services. The native development kit (NDK) gives
us a way to measure the compiler boundary independently of the runtime.

## Decision

Keep two opt-in tests with separate evidence.

1. **Guest execution.** Build the existing entry assembly and a freestanding
   C startup function with the Android API 35 x86-64 compiler. The C function
   checks the initial stack against the NDK's LP64 and auxiliary vector types.
   It makes the first unsupported syscall through the assembled wrapper and
   must observe `-ENOSYS`. The Rust editor checks the result and continues
   the existing native comparison. Preserve the second register probe, normal
   and fault paths, loader admission, native peer, frame comparison and
   teardown. Only a private source tree selects this build. Require the
   direct calls in the inspected client as well as the guest transcript.
2. **Android runtime planning.** Use the default-off `android_image` feature
   over the borrowed `linux_image` geometry. Select each role explicitly.
   Review a dynamically linked API 35 PIE, the Android linker and the two
   supplied Bionic libraries. Never follow an interpreter or library name
   into a host search path. Check the declared dependency graph below.
   Accept either order of the two dependencies and preserve the observed
   order. A duplicate cannot stand in for a missing dependency.

| Role | Required SONAME | Required DT_NEEDED names |
| --- | --- | --- |
| Program | absent | `libdl.so`, `libc.so` |
| Linker | `ld-android.so` | none |
| C library | `libc.so` | `ld-android.so`, `libdl.so` |
| Dynamic loading library | `libdl.so` | `ld-android.so` |

Require ELF64 x86-64 ET_DYN, loaded program headers, the designated
entry roles and an executable entry for each of the first two images.
Only the main program carries the PIE flag and requests
`/system/bin/linker64`. Require its single Android type-1 identity note
with API 35 and two 64-byte NDK labels. Bound its note data to 16 KiB
and each dynamic table to 256 entries. Read the string table through
one initialized LOAD at its unrelocated virtual address. Reject search
paths, audit hooks, auxiliary and filter tags. Other dynamic data,
including relocation tables, remains unqualified.

Charge the four retained ELF sources against one 512 MiB input budget.
Check disjoint mappings across all four images and the stack. Share the
existing initial stack builder and explicit core auxiliary facts. Enter
the linker in the plan while `AT_ENTRY` identifies the main image. Use a
guest filename independent of the source path. Hash the supplied bytes
and publish the report and stack only in a new directory. The plan is
inert. No new kernel interface, stable SDK contract or mapping authority
follows from it.

## Alternatives

Treating all ELF programs as Linux programs would allow a glibc launch
to stand in for Bionic. Requiring a complete Android application stack
before testing NDK code would obscure which boundary failed. Separate
experiments let the guest establish a real control transfer while the
host checks actual runtime inputs.

## Consequences

A matching note or SONAME cannot prove provenance. The four images
cover the explicit dependency graph only. Library loading at runtime,
namespace policy, Bionic relocation and TLS, Android services, Binder,
ART, JNI, APK launch and ARM translation remain open. The next execution
gate is the first request made by the actual Android linker under
Anomalous. Keep it separate from Linux's fixed loader transcript.

[Run the proofs](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Measured results](../../notebook/Development/2026-12-25%20Android%20NDK%20Log.md)
