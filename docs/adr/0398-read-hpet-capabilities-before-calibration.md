# 0398 Read HPET capabilities before calibration

## Status

Proposed for QEMU q35. This corrects the firmware and calibration assumptions
of [the platform timebase proposal](0393-establish-a-monotonic-platform-timebase.md)
and [the deadline timer experiment](0393-tsc-deadline-timer-as-periodic-interrupt-timebase.md).

## Problem

The previous reader required a 56-byte body after the ACPI header. The
revision-one HPET table is 56 bytes in total. It describes the address of
the timer block. Reading a period from the address bytes gave no valid
reference for TSC calibration. The calibration loop could also wait forever
on a stopped counter.

## Decision

Use the checksummed ACPI walk to locate one timer table. Check the revision,
length and system-memory address structure. Preserve the full 64-bit address,
block identity, timer number, minimum tick and page protection. Accept the
unspecified width used by QEMU. Duplicate descriptions, unsupported address
spaces or unexpected bases never authorize register reads.

The diagnostic admits only timer zero at 0xfed00000. Borrow one read-only
page from [the scoped MMIO probe](0397-probe-storage-and-virtio-without-activation.md).
Read the fixed general capabilities register as two dwords. Compare the
low word with the firmware block ID. Derive frequency from the high word
only if the period is in 1 through 100,000,000 femtoseconds. Return the
mapping before emitting the report. Do not write configuration, arm a timer,
reset the main counter or transfer interrupt delivery.

The calibration routine accepts paired reference and TSC samples from its
owner. After the initial sample it allows at most 65,536 polls. It handles
one low-counter rollover and rejects backwards samples, ambiguous jumps,
invalid rates, implausible frequencies and arithmetic overflow. The boot
path has no admitted running reference or deadline interrupt route, so it
keeps the PIT. The report describes the advertised timer frequency only.

The field layouts follow [IA-PC HPET 1.0a, sections 2.3.4 and 3.2.4](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/software-developers-hpet-spec-1-0a.pdf).

## Tradeoffs

The strict profile can decline valid timers on other platforms. A poll count
bounds work without promising a wall-clock timeout. An actual handoff still
needs a running reference, invariant TSC and deadline support, an owned
interrupt route, and a tested recovery path. No new application interface
or Vesper package is implied. The existing Rust xtask owns the Threshold
image, QEMU lifetime and exit checks, so its in-place smoke test checks
the same serial transcript as the other privileged platform proofs.

## Verification

Run `cargo test -p kernel --lib` and repeat with `--features platform_probe`
and `--features timebase`. Run `make platform-probe-smoke`. Three boots require
the matching HPET identity, a 10,000,000 fs period and a 100 MHz advertised
frequency. One boot disables HPET at the machine level and must report
absence exactly once while completing the same platform walk. Another boot
exposes the timer without CPU PAT support and must decline its mapping. The normal
image exclusion check rejects any HPET diagnostic marker.
