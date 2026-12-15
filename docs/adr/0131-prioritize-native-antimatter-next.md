# ADR 0131: Prioritize native Antimatter Next

- Status: Accepted
- Date: 2026-12-02
- Builds on: ADRs 0045, 0092, 0093, 0099, 0103, 0104 and 0130
- Updates: The first application milestone in ADR 0073

## Context

Antimatter Next already runs on Linux as two compiled NIL programs. Its Matrix
service provides the workspace and its Matrix desktop host opens the existing
renderer through a platform WebView provider. The Linux launcher supplies the
hosted NIL interpreter, provider and renderer assets. This gives Anomalous an
application and a reference build that share the same source.

Anomalous has a native launch contract, task-bound console and edition reads,
and a supervised userspace loader that verifies bounded program manifests.
[ADR 0099](0099-boot-a-ny-vessel-on-the-rite-abi.md) also proves that an
SDK-generated vessel can use the native rite ABI. The interpreter candidate
currently runs in host checks. [ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
requires the unmodified Matrix execution corpus before native integration.

## Decision

Make Antimatter Next the first application to run on the native Anomalous ABI.
Use the native userspace NIL interpreter route from
[ADR 0092](0092-run-nil-on-anomalous-with-a-native-interpreter.md). Reuse the
application service and renderer. Supply the Anomalous platform bindings for
the runtime services and desktop hosting that the application exercises.
Keep code and package assessment in userspace, derive required services from
the program and enforce task-bound grants.

Pause Linux ELF implementation at [ADR 0130](0130-return-the-pinned-linux-loader-tid.md).
Keep the exact resume point in the
[current-state notebook](../../notebook/Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration).
Resume the Linux backend from its pinned loader and use the native application
as the reference for running Antimatter Next's Linux ELF distribution.

## Acceptance

1. Qualify the NIL runtime against the unmodified Matrix corpus. Admit a
   compiler-produced edition into a native task, deliver its effects through
   the Anomalous ABI and verify retirement.
2. Start the Antimatter Next service and renderer in the guest. Exercise the
   actual window, input and workspace through the application. Verify an edit,
   save, exit and reopen with the exact saved bytes.
3. Compare the same workflows with the Linux host build. Record the application,
   SDK and renderer identities and use those workflows for the later ELF run.

Track the runtime and application results independently. A native rite smoke
verifies the SDK and ABI boundary, and an application milestone requires the
actual Antimatter Next artifact and rendered interface.
