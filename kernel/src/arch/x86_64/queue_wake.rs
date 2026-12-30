// Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
// SPDX-License-Identifier: MIT

//! Optional Q35 COM2 wake for one outstanding supervisor queue wait. A byte
//! can shorten a sleep. Only the shared receipt can complete a frame.

use super::*;

pub(super) const irq: u8 = 3;
const line: u8 = 1 << irq;
const data: u16 = 0x2f8;
const interrupt_enable: u16 = data + 1;
const interrupt_id: u16 = data + 2;
const fifo_control: u16 = data + 2;
const line_control: u16 = data + 3;
const modem_control: u16 = data + 4;
const line_status: u16 = data + 5;
const scratch: u16 = data + 7;

const offline: u8 = 0;
const idle: u8 = 1;
const waiting: u8 = 2;
const received: u8 = 3;
const empty: u8 = 4;

struct receiver<'a> {
    phase: AtomicU8,
    mask: &'a AtomicU8,
}

impl<'a> receiver<'a> {
    const fn new(mask: &'a AtomicU8) -> Self {
        Self {
            phase: AtomicU8::new(offline),
            mask,
        }
    }

    fn initialize(&self, ports: &mut impl pic_ports, available: bool) -> bool {
        if !available
            || self.phase.load(Ordering::Acquire) != offline
            || self.mask.load(Ordering::Relaxed) & line == 0
            || ports.read(line_status) == 0xff
            || ports.read(line_control) & 0x80 != 0
            || ports.read(interrupt_enable) != 0
        {
            return false;
        }
        // Confirm a writable 16550 scratch register before changing the UART.
        let saved = ports.read(scratch);
        ports.write(scratch, !saved);
        let present = ports.read(scratch) == !saved;
        ports.write(scratch, saved);
        if !present {
            return false;
        }
        ports.write(line_control, 0x80); // DLAB, divisor 3 for 38,400 baud
        ports.write(data, 3);
        ports.write(interrupt_enable, 0);
        ports.write(line_control, 3); // 8N1, DLAB clear
        ports.write(fifo_control, 0x07); // clear both FIFOs, trigger on one byte
        ports.write(modem_control, 0x0b); // OUT2 routes the interrupt to the PIC
        self.phase.store(idle, Ordering::Release);
        true
    }

    fn arm(&self, ports: &mut impl pic_ports, available: bool) -> bool {
        let mask = self.mask.load(Ordering::Relaxed);
        if !available || mask & line == 0 || self.phase.load(Ordering::Acquire) != idle {
            return false;
        }
        // Flush delayed hints before the caller's first receipt check. A
        // completion already published at this point needs no wakeup.
        ports.write(fifo_control, 0x03);
        self.phase.store(waiting, Ordering::Release);
        ports.write(interrupt_enable, 1); // received data only
        write_master_mask_with(ports, self.mask, mask & !line);
        true
    }

    fn quiet(&self, ports: &mut impl pic_ports) {
        // Other IRQs may have changed their masks during this wait.
        write_master_mask_with(ports, self.mask, self.mask.load(Ordering::Relaxed) | line);
        ports.write(interrupt_enable, 0);
    }

    fn interrupt(&self, ports: &mut impl pic_ports) {
        // Sample the cause before disabling RX interrupts. A latched PIC
        // edge can outlive its byte. Even that case consumes the one shot.
        let cause = ports.read(interrupt_id) & 0x0f;
        self.quiet(ports);
        let valid = matches!(cause, 0x04 | 0x0c) && ports.read(line_status) & 0x1f == 1;
        if valid {
            let _ = ports.read(data);
        }
        // A single FIFO reset bounds the work even on a continuous stream.
        ports.write(fifo_control, 0x03);
        self.phase
            .store(if valid { received } else { empty }, Ordering::Release);
    }

    fn disarm(&self, ports: &mut impl pic_ports) -> bool {
        let phase = self.phase.load(Ordering::Acquire);
        match phase {
            waiting => self.quiet(ports),
            received | empty => {}
            _ => return false,
        }
        self.phase.store(idle, Ordering::Release);
        phase == received
    }
}

#[cfg(feature = "workspace_gpu_queue")]
static device: receiver<'static> = receiver::new(&master_mask);

#[cfg(not(test))]
fn available() -> bool {
    !cfg!(feature = "native_setup_bridge_test")
        && initialization.load(Ordering::Acquire) == initialization_ready
        && !super::super::network_interrupt::is_ours(irq)
}

/// # Safety
/// Sole BSP with IF clear, after the Q35 launcher explicitly dedicates COM2.
#[cfg(not(test))]
pub(in super::super) unsafe fn initialize() -> bool {
    device.initialize(&mut hardware_pic_ports, available())
}

/// # Safety
/// Sole BSP with IF clear. Before the first receipt check, pair a successful
/// arm with disarm on every exit from the kernel wait.
#[cfg(not(test))]
pub(in super::super) unsafe fn arm() -> bool {
    device.phase.load(Ordering::Acquire) == idle && device.arm(&mut hardware_pic_ports, available())
}

/// # Safety
/// Sole BSP with IF clear, after a successful arm and before returning to user.
#[cfg(not(test))]
pub(in super::super) unsafe fn disarm() -> bool {
    device.disarm(&mut hardware_pic_ports)
}

#[cfg(feature = "workspace_gpu_queue")]
pub(super) fn armed() -> bool {
    device.phase.load(Ordering::Acquire) == waiting
}

#[cfg(feature = "workspace_gpu_queue")]
pub(super) fn interrupt() {
    device.interrupt(&mut hardware_pic_ports);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::collections::VecDeque;
    use std::vec::Vec;

    #[derive(Default)]
    struct uart {
        reads: VecDeque<(u16, u8)>,
        writes: Vec<(u16, u8)>,
    }

    impl pic_ports for uart {
        fn read(&mut self, port: u16) -> u8 {
            let (expected, value) = self.reads.pop_front().expect("unexpected port read");
            assert_eq!(port, expected);
            value
        }

        fn write(&mut self, port: u16, value: u8) {
            self.writes.push((port, value));
        }
    }

    fn initialized(mask: &AtomicU8) -> (receiver<'_>, uart) {
        let source = receiver::new(mask);
        let mut ports = uart::default();
        ports.reads.extend([
            (line_status, 0x60),
            (line_control, 3),
            (interrupt_enable, 0),
            (scratch, 0x5a),
            (scratch, 0xa5),
        ]);
        assert!(source.initialize(&mut ports, true));
        assert_eq!(
            ports.writes,
            [
                (scratch, 0xa5),
                (scratch, 0x5a),
                (line_control, 0x80),
                (data, 3),
                (interrupt_enable, 0),
                (line_control, 3),
                (fifo_control, 7),
                (modem_control, 0x0b),
            ]
        );
        assert!(ports.reads.is_empty());
        ports.writes.clear();
        (source, ports)
    }

    #[test]
    fn unavailable_or_occupied_sources_never_arm() {
        let mask = AtomicU8::new(0xfc);
        let source = receiver::new(&mask);
        let mut ports = uart::default();
        assert!(!source.arm(&mut ports, true));
        assert!(!source.initialize(&mut ports, false));
        mask.store(0xf4, Ordering::Relaxed);
        assert!(!source.initialize(&mut ports, true));
        mask.store(0xfc, Ordering::Relaxed);
        ports.reads.extend([
            (line_status, 0xff),
            (line_status, 0x60),
            (line_control, 0x80),
            (line_status, 0x60),
            (line_control, 3),
            (interrupt_enable, 1),
        ]);
        for _ in 0..3 {
            assert!(!source.initialize(&mut ports, true));
        }
        assert!(ports.writes.is_empty());
        ports.reads.extend([
            (line_status, 0),
            (line_control, 0),
            (interrupt_enable, 0),
            (scratch, 0),
            (scratch, 0),
        ]);
        assert!(!source.initialize(&mut ports, true));
        assert!(!source.arm(&mut ports, true));
        assert_eq!(ports.writes, [(scratch, 0xff), (scratch, 0)]);
        assert_eq!(mask.load(Ordering::Relaxed), 0xfc);
    }

    #[test]
    fn rx_masks_once_and_preserves_intervening_input_changes() {
        let mask = AtomicU8::new(0xf8);
        let (source, mut ports) = initialized(&mask);
        assert!(!source.arm(&mut ports, false));
        mask.store(0xf0, Ordering::Relaxed);
        assert!(!source.arm(&mut ports, true));
        assert!(ports.writes.is_empty());
        mask.store(0xf8, Ordering::Relaxed);
        assert!(source.arm(&mut ports, true));
        assert!(!source.arm(&mut ports, true));
        assert_eq!(mask.load(Ordering::Relaxed), 0xf0);
        // The pointer path masks the cascade during this wait.
        mask.store(0xf4, Ordering::Relaxed);
        ports
            .reads
            .extend([(interrupt_id, 0xc4), (line_status, 0x61), (data, 0x42)]);
        source.interrupt(&mut ports);
        assert_eq!(mask.load(Ordering::Relaxed), 0xfc);
        assert!(!source.arm(&mut ports, true));
        assert!(source.disarm(&mut ports));
        assert!(!source.disarm(&mut ports));
        assert!(ports.reads.is_empty());
        assert_eq!(
            ports.writes,
            [
                (fifo_control, 3),
                (interrupt_enable, 1),
                (pic_master_data_port, 0xf0),
                (pic_master_data_port, 0xfc),
                (interrupt_enable, 0),
                (fifo_control, 3),
            ]
        );
    }

    #[test]
    fn early_exit_latched_edge_and_bad_rx_leave_the_next_wait_clean() {
        let mask = AtomicU8::new(0xfe);
        let (source, mut ports) = initialized(&mask);
        assert!(source.arm(&mut ports, true));
        assert!(!source.disarm(&mut ports));
        assert_eq!(
            ports.writes,
            [
                (fifo_control, 3),
                (interrupt_enable, 1),
                (pic_master_data_port, 0xf6),
                (pic_master_data_port, 0xfe),
                (interrupt_enable, 0),
            ]
        );
        for (cause, status) in [
            (0xc1, None),
            (0xc4, Some(0x60)),
            (0xc4, Some(0xff)),
            (0xc4, Some(3)),
        ] {
            assert!(source.arm(&mut ports, true));
            ports.reads.push_back((interrupt_id, cause));
            if let Some(value) = status {
                ports.reads.push_back((line_status, value));
            }
            source.interrupt(&mut ports);
            assert!(!source.disarm(&mut ports));
            assert_eq!(mask.load(Ordering::Relaxed), 0xfe);
        }
        assert!(source.arm(&mut ports, true));
        ports
            .reads
            .extend([(interrupt_id, 0xcc), (line_status, 1), (data, 0)]);
        source.interrupt(&mut ports);
        assert!(source.disarm(&mut ports));
        assert!(ports.reads.is_empty());
    }
}
