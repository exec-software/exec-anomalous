use core::arch::asm;
use core::fmt;

/// Minimal polling driver for the PC-compatible 16550 UART.
pub struct serial_port {
    base: u16,
}

impl serial_port {
    const com_1: u16 = 0x3F8;

    #[must_use]
    pub const fn com1() -> Self {
        Self { base: Self::com_1 }
    }

    #[cfg(feature = "native_setup_bridge_test")]
    pub(crate) const fn com2() -> Self {
        Self { base: 0x2f8 }
    }

    #[cfg(any(
        feature = "native_setup_bridge_test",
        all(feature = "ny_console_loader_test", not(test))
    ))]
    const frame_polls: u32 = 25_000_000;

    #[cfg(any(
        feature = "native_setup_bridge_test",
        all(feature = "ny_console_loader_test", not(test))
    ))]
    pub(crate) fn receive_raw(&mut self, destination: &mut [u8]) -> Result<(), &'static str> {
        self.receive_frame(destination, Self::frame_polls, false, || {})
    }

    /// A handoff requires an empty receive FIFO and no pending line error.
    #[cfg(all(feature = "ny_selectable_peer_test", not(test)))]
    pub(crate) fn receive_idle(&self) -> bool {
        self.read_register(5) & 0x1f == 0
    }

    /// A fixed-size transfer with a caller-selected total polling budget.
    #[cfg(all(feature = "ny_serial_peer_test", not(test)))]
    pub(crate) fn receive_bounded(
        &mut self,
        destination: &mut [u8],
        polls: u32,
    ) -> Result<(), &'static str> {
        self.receive_frame(destination, polls, false, || {})
    }

    /// Service local input only while waiting for the first byte of a frame.
    /// An open interactive session can remain idle indefinitely. Once its
    /// first byte arrives the usual finite transfer budget applies in full.
    #[cfg(all(feature = "native_renderer_baseline_test", not(test)))]
    pub(crate) fn receive_raw_with_idle(
        &mut self,
        destination: &mut [u8],
        idle: impl FnMut(),
    ) -> Result<(), &'static str> {
        self.receive_frame(destination, Self::frame_polls, true, idle)
    }

    /// Model progress has a finite transfer budget even before byte zero.
    /// Poll the keyboard while waiting for the next fixed-width record.
    #[cfg(all(feature = "native_renderer_baseline_test", not(test)))]
    pub(crate) fn receive_progress(
        &mut self,
        destination: &mut [u8],
        poll: impl FnMut(),
    ) -> Result<(), &'static str> {
        self.receive_frame(destination, Self::frame_polls, false, poll)
    }

    #[cfg(any(
        feature = "native_setup_bridge_test",
        all(
            any(feature = "ny_serial_peer_test", feature = "ny_console_loader_test"),
            not(test)
        )
    ))]
    fn receive_frame(
        &mut self,
        destination: &mut [u8],
        polls: u32,
        interactive: bool,
        mut idle: impl FnMut(),
    ) -> Result<(), &'static str> {
        let mut budget = polls;
        for (index, byte) in destination.iter_mut().enumerate() {
            loop {
                if budget == 0 {
                    return Err("setup_bridge_uart_receive_timeout");
                }
                budget -= 1;
                let status = self.read_register(5);
                if status & 0x1e != 0 {
                    return Err("setup_bridge_uart_receive_line");
                }
                if status & 1 != 0 {
                    *byte = self.read_register(0);
                    break;
                }
                if index == 0 && budget.is_multiple_of(256) {
                    idle();
                    if interactive {
                        budget = polls;
                    }
                }
                core::hint::spin_loop();
            }
        }
        Ok(())
    }

    #[cfg(feature = "native_setup_bridge_test")]
    pub(crate) fn send_raw(&mut self, source: &[u8]) -> Result<(), &'static str> {
        for &byte in source {
            self.wait_transmit(0x20)?;
            self.write_register(0, byte);
        }
        self.wait_transmit(0x40)
    }

    #[cfg(feature = "native_setup_bridge_test")]
    fn wait_transmit(&self, mask: u8) -> Result<(), &'static str> {
        for _ in 0..100_000 {
            let status = self.read_register(5);
            if status == u8::MAX {
                return Err("setup_bridge_uart_unavailable");
            }
            if status & mask != 0 {
                return Ok(());
            }
            core::hint::spin_loop();
        }
        Err("setup_bridge_uart_transmit_timeout")
    }

    pub fn initialize(&mut self) {
        // The sequence disables UART interrupts, selects a 38,400 baud divisor,
        // configures 8N1, enables FIFO, and asserts RTS/DTR.
        self.write_register(1, 0x00);
        self.write_register(3, 0x80);
        self.write_register(0, 0x03);
        self.write_register(1, 0x00);
        self.write_register(3, 0x03);
        self.write_register(2, 0xC7);
        self.write_register(4, 0x0B);
    }

    fn write_byte(&mut self, byte: u8) {
        // Bound the poll so missing emulated hardware cannot deadlock boot.
        for _ in 0..100_000 {
            if self.read_register(5) & 0x20 != 0 {
                break;
            }
            core::hint::spin_loop();
        }
        self.write_register(0, byte);
    }

    fn write_register(&self, offset: u16, value: u8) {
        let port = self.base + offset;
        // SAFETY: The kernel owns the selected legacy UART range. `out`
        // touches only the selected port and does not access memory or the stack.
        unsafe {
            asm!(
                "out dx, al",
                in("dx") port,
                in("al") value,
                options(nomem, nostack, preserves_flags)
            );
        }
    }

    fn read_register(&self, offset: u16) -> u8 {
        let port = self.base + offset;
        let value: u8;
        // SAFETY: The kernel owns the selected legacy UART range. `in`
        // reads only the selected port and returns the byte in AL.
        unsafe {
            asm!(
                "in al, dx",
                in("dx") port,
                out("al") value,
                options(nomem, nostack, preserves_flags)
            );
        }
        value
    }
}

impl fmt::Write for serial_port {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        for byte in value.bytes() {
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
        Ok(())
    }
}
