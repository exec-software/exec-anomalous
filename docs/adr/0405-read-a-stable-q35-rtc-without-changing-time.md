# 0405 Read a stable q35 RTC without changing time

## Status

Proposed for the opt-in x86-64 `rtc_test` image.

## Problem

A read across a CMOS update can combine fields from different seconds.
Firmware chooses the century register, a selector write also controls the
NMI mask, and reading status C acknowledges interrupts. A diagnostic must
respect those constraints even when the calendar or battery is invalid.
The RTC alone cannot establish a time zone or trusted wall time.

## Decision

1. Run on the sole interrupt-masked BSP with the TCG vendor signature,
   the q35 host bridge and the exact `opt/anomalous/rtc` fw_cfg permit
   `q35-rtc-v1`. Restore the PCI selector after checking the bridge.
   Require a clean ACPI walk and one checksummed
   [FADT](https://uefi.org/specs/ACPI/6.5/05_ACPI_Software_Programming_Model.html#fixed-acpi-description-table-fadt)
   of revision 3 or later covering CENTURY, IA-PC boot flags and Flags.
   Require century index `0x32`. Decline a missing CMOS RTC or a
   hardware-reduced platform before selecting a register.
2. Preserve the NMI mask request from
   [Threshold](../../boot/threshold/x86_64/stage_2.S).
   [QEMU 8.2.2](https://github.com/qemu/qemu/blob/v8.2.2/hw/rtc/mc146818rtc.c)
   returns `0xff` for reads of port `0x70` and keeps only seven index bits.
   Check this fixture behavior, keep bit 7 set on every selection and
   repeat Threshold's `0xff` write on every return from sampling. Report
   only `nmi_mask_requested`. The selector cannot verify the NMI state.
   Read only time, date, century and status A, B and D through `0x71`.
   Never write the data port or read status C.
3. Allow at most 2,048 attempts. Require a running divider, clear update
   and SET bits, valid battery status before and after reading the fields,
   and unchanged seconds, status B and status A. Require two consecutive
   matching snapshots before decoding BCD or binary and 12- or 24-hour
   time. Check digits, ranges and Gregorian leap years.
4. Emit one schema-1 `platform.rtc.sampled` or `platform.rtc.refused`
   record. Leave system time, tick delivery and clock selection unchanged.

## Tradeoffs

The permit selects a trusted emulator fixture. It supplies no proof of
physical hardware identity. This deliberately narrow profile may refuse
a working clock with different wiring or a long update. Polling bounds
the number of port operations without assuming a calibrated delay.

## Verification

Run `cargo test -p kernel --lib --features rtc_test` and `make rtc-smoke`.
The q35 boots check 29 February 2024, 1 March 2100 and refusal without
the permit. Host tests exercise all four encodings, torn samples, stalled
updates, bad battery and malformed dates, plus selector cleanup and FADT
refusals. To audit the actual port sequence, enable QEMU traces
`memory_region_ops_read` and `memory_region_ops_write`. After the permit
lookup each data read must follow an allowed, masked selection, and
the last selector write must be `0xff`. With no permit there must be
no subsequent RTC access.
