# ADR 0213 — Observe the Android linker's first call

- Status — Accepted for the pinned x86-64 experiment
- Date — 2026-12-26
- Related — [ADR 0008](0008-isolate-foreign-platform-compatibility.md), [ADR 0074](0074-plan-linux-images-and-initial-stacks.md) and [ADR 0212](0212-start-android-with-the-native-ndk.md)

## Context

The NDK startup test enters freestanding code. A conventional Android
command starts in Bionic's dynamic linker. The Android 16 reference
requested a thread pointer before `getpid`. The pinned glibc loaders
start with `brk` and request a thread pointer much later, in a separate
mapping. Replaying their policy would miss the first Android boundary.

## Decision

Add a default-off `android_linker_test` with a dedicated native observer.
Use the established loader entry mechanism and its three tasks. Keep the
normal image free of this profile, its payload and its firmware item.

1. The host takes an explicitly supplied API 35 x86-64 PIE and Android 16
   `linker64`. Check their SHA-256 digests, ELF roles, identity and load
   geometry. Rebuild the measured argument, empty environment and auxiliary
   vector. The 16 bytes for `AT_RANDOM` are public test data. Pin the stack,
   combined source and existing 592-byte `ANLEPLN1` plan. Keep the two
   unmodified ELF inputs and all generated artifacts out of version control.
2. Only the trusted controller selects the Android limits. Import at most
   2 MiB from `opt/anomalous-android-source` and require exactly 438 caller
   pages across nine regions. Retain the two initialized executable
   intervals, private writable pages and guarded 64 KiB stack. Recheck
   admission before allocation. Linux loader entry retains its 512 KiB
   source and 128-page bounds.
3. Enter the interpreter with the PIE entry in `AT_ENTRY`. Deliver one
   sealed invocation to the observer in userspace. The observer recognizes
   `arch_prctl(ARCH_SET_FS, address)` with a stack address. The kernel
   enforces the handoff and retirement sequence without interpreting the
   foreign request. Provide no library source, file service or glibc policy.
4. Retire the caller and observer through the scheduler without publishing
   a result, installing a thread pointer or returning to the caller. Require
   the native peer to complete and the original CPU, scheduler and allocator
   state to be restored.
5. Rebuild the retained plan for verification. Match the source instruction,
   full register frame, raw request, zero committed replies and release
   evidence at 96 and 320 MiB. Treat the measured addresses as fixture
   properties. A different runtime requires a new measurement.

## Consequences

This establishes entry to the actual Android interpreter. No application
entry, dynamic library loading, relocation, full Bionic TLS, framework
services or APK support follows. The fixed source and serial records are
test infrastructure. There is no new SDK interface or persistent artifact
format.

The next decision concerns a writable stack-backed temporary thread
control block. Before returning success, prove that the caller owns its
span, that switching tasks isolates FS, and that teardown restores the
bootstrap state. A check for a canonical address alone is insufficient.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Guest measurements](../../notebook/Development/2026-12-26%20Android%20Linker%20Log.md)
