---
title: "Supervised Shell Vessel Composition Log"
date: 2026-09-13
tags: [development, kernel, shell, vessels, scheduler, supervision, rites, x86-64]
status: proposed
domain: operating-system
---

# Supervised Shell Vessel Composition Log

## Goal

Compose the accepted scheduler, one-restart supervision relationship, and
native x86-64 rite admission path around one fixed ring-3 shell-vessel fixture.
The experiment should also test the architectural rule that a human-readable
projection and a machine-direct projection reach the same low-level semantic
request and policy result.

This is not yet a user-space shell, Canticle, exec-hag, physical input path,
stable syscall ABI, service runtime, display manager, or package lifecycle.

## Proposed slice

**Proposed:** ADR 0020 adds a removable `shell_vessel_test` image. The first
incarnation projects one compiled exact `echo` form into `console_write`, polls
empty input, is preempted once by the PIT, and faults through the accepted
contained `#UD` path. Its supervisor consumes the fault observation and reaches
the safe restart checkpoint.

**Proposed:** only after the original kernel stack and processor state are
restored does the kernel retire the first rite channel and destructively clear
the failed incarnation. The replacement receives fresh task/circle identities,
cleared storage, the same minimal rights, and rite sequence one.

**Proposed:** the replacement models a machine client by constructing the same
console tuple directly. Equality includes the operation, payload kind, declared
right, size bounds, body, and result while preserving distinct private trace
identity. Serial reports only a static projection label and
`semantic_equal=true`.

**Proposed:** zero-status `task_exit` is terminal. It must settle rite admission,
complete the scheduled replacement, publish `successful_exit`, and wake the
supervisor atomically. No reply is copied and no `iretq` targets the exited
vessel; the rite entry selects the supervisor's saved frame.

## Initial design findings

- Keep `shell_vessel_test` independent from the terminal proof features and
  widen reusable feature gates explicitly. This prevents an all-features build
  from accidentally running two terminal harnesses.
- Reuse the scheduler's user-window, saved-frame, task-space, and enter/resume
  machinery and the supervision harness's two-session kernel checkpoint.
- Extract the fixed rite mailbox copying and clearing helpers rather than
  duplicating unsafe transport code.
- Reserve the entire mailbox page for valid rite envelopes. Put the post-PIT
  fixture marker in unused private stack storage and wipe that page at
  withdrawal.
- The current input rite can honestly prove only empty `would_block` behavior.
  A later decision must design nonempty typed delivery and blocking before a
  real interactive shell vessel is claimed.
- Strict evidence must exclude the source line, human-visible output, trace
  values, mailbox bytes, addresses, registers, and private markers from COM1
  and from the ordinary kernel image.

## Intended evidence

| Layer | Required observation |
| --- | --- |
| Architecture-neutral | Existing scheduler, supervision, task, circle, and rite invariants remain unchanged; any extracted transport has exact layout and bounds tests. |
| x86-64 | Both incarnations invoke native rites while scheduled; a real PIT, contained fault, safe restart, fresh channel, terminal supervisor wake, and complete teardown occur in one image. |
| Coequal clients | Fixed human-source and machine-direct projections produce the same console semantic tuple and result without equating their attribution. |
| Privacy | A closed-world structured transcript contains no source, output, trace, mailbox content, pointers, roots, physical addresses, registers, or canaries. |
| Exclusion | The normal image contains no feature namespace, gate/fixture symbols, source/output bytes, or private marker. |
| Regression | Every accepted host and QEMU proof remains green, including the standalone rite and supervision images. |

## Open during proposal

- Freeze the exact closed-world record schema before implementing the verifier
  so runtime events and mutation tests share one explicit contract.
- Re-audit every nonlocal Rust frame on terminal exit: no abandoned frame may
  own a destructor, live exclusive borrow, or state that depends on unwinding.
- Keep the fixed projection claim narrow. It is evidence for one shared
  mechanism, not evidence that a shell grammar or canonical machine encoding
  has been designed.
