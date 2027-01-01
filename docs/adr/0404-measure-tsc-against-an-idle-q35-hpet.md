# 0404 Measure the TSC against an idle q35 HPET

## Status

Proposed for the opt-in x86-64 timebase image. Extends the read-only
[capability report](0398-read-hpet-capabilities-before-calibration.md).
The [deadline route](0393-tsc-deadline-timer-as-periodic-interrupt-timebase.md)
remains a separate proposal.

## Problem

The HPET capabilities register supplies a nominal reference frequency.
It cannot establish whether the counter advances, whether the TSC rate is
plausible or whether the kernel can return the timer in its initial state.
Enabling an apparently idle HPET can also start configured comparators.
The [QEMU 8.2.2 HPET implementation](https://github.com/qemu/qemu/blob/v8.2.2/hw/timer/hpet.c)
schedules comparators on enable and handles legacy replacement independently.
A calibration must leave the PIT and interrupt path alone.

## Decision

Keep the hardware operation inside the privileged timebase image. The
existing Rust boot runner owns the machine configuration, image, exit
status and transcript. The separate platform discovery image continues
to read capabilities only.

1. Require the sole, interrupt-masked BSP, TCG identity, the q35 host
   bridge and the exact [fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html)
   item `opt/anomalous/timebase` with value `q35-hpet-v1`. Share the
   bounded reader with the other opt-in platform diagnostics. Require
   a unique name and selector, exact length, read-only file selector
   and a directory of at most 128 entries. The fixture selects a trusted
   emulator experiment. It provides no user or hardware authentication.
2. Verify TSC and SSE2 support. Require a clean, checksummed ACPI walk,
   one HPET table and block zero at `0xfed00000` with ID `0x8086a201`.
   Borrow one supervisor-only, non-executable UC page. Compare the ID
   and 10,000,000 fs period to the expected register profile.
3. Twice require a disabled zero counter, no pending status, no legacy
   replacement and three inactive comparators with their original
   route capabilities, all-ones comparison values and zero FSB routes.
   Enable only the main counter. Never modify any comparator or interrupt
   register.
4. Measure three independent windows of at least 100,000 reference ticks
   (1 ms at 100 MHz). Use the midpoint of two low HPET reads around an
   LFENCE-ordered RDTSC. Reuse the bounded integer calibration from 0398,
   including its 65,536-poll ceiling per window and checks on wrap,
   monotonicity and the 100 MHz to 5 GHz range. Return the median only
   when another window agrees within two percent.
5. Attempt retirement on every sampling path. Check identity and
   ownership before clearing the enable bit. Require a halted block with
   untouched timer configuration before writing both counter halves
   back to zero. Verify the entire initial profile, return the mapping
   and only then publish a result. An uncertain stop or changed owner
   precludes counter writes and a success report.

The register contract follows [IA-PC HPET 1.0a](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/software-developers-hpet-spec-1-0a.pdf).
Neither a measurement nor its failure changes clock selection. The
kernel keeps PIT delivery and never writes IA32_TSC_DEADLINE here.

## Tradeoffs

The fixture deliberately declines a running timer, a nonzero retained
counter or a different comparator layout. Poll counts bound work, without
guaranteeing a wall-clock deadline. The measured rate describes this
emulated boot only. It establishes neither invariant TSC behavior across
sleep or processors nor physical platform support. A changing register
owner is outside this profile. If ownership is lost, the diagnostic reports
failed restoration and avoids further timer writes.

## Verification

Run `cargo test -p kernel --lib --features timebase` and
`make timebase-smoke`. The positive boot must report exactly one
`platform.tsc.calibrated` record with three samples, a valid measured
rate, verified restoration and unmapping, and PIT delivery. Omission
of the host permit, HPET, PAT or TSC must produce the corresponding
refusal while completing the platform boot. Host models exercise stale
or active state, changed ownership, ignored writes, a frozen counter,
unstable rates and retirement after a bad sample. Re-run
`make dma-recovery-smoke` after changes to the shared permit reader.
