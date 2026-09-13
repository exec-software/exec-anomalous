---
title: "Supervised Vessel Rite ABI Log"
date: 2026-09-13
tags: [kernel, abi, rites, shell, display, vessels, supervision]
status: active
domain: operating-system
---

# Supervised Vessel Rite ABI Log

## Goal

Create the first narrow kernel/user boundary that can support a supervised shell
vessel and a supervised display-manager vessel without turning either into a
ring-0 subsystem.

## Initial slice

Added allocation-free `rite_call` and `rite_reply` prefixes to
`anomalous-abi`, with explicit operation IDs, payload classifications, status
values, rights bits, and host tests for failure-closed prefix validation.

The minimum grants are intentionally separate:

- shell vessel: `console_write`, `input_read`, `task_exit`;
- display manager vessel: `display_update`, `input_read`, `task_exit`.

This is not yet a syscall gate. It is the shared wire/layout contract that a
feature-only x86-64 proof can consume next.

## Evidence to collect

- `cargo test --package anomalous-abi`
- `make check`
- Future `rite-smoke` QEMU proof with no private payload leakage
- Future normal-image exclusion for feature-only rite gate payloads

## Design notes

Unknown operation numbers are data and fail as `bad_operation`, not undefined
behavior. Unknown payload kinds or rights bits fail as `bad_payload`. Missing
rights fail as `denied`. Claimed payload length greater than the caller-supplied
limit fails as `limit_exceeded` before any payload interpretation.
