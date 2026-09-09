use core::arch::asm;

const data_port: u16 = 0x60;
const status_port: u16 = 0x64;

/// A decoded key press accepted by the bootstrap shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum key_event {
    character(u8),
    enter,
    backspace,
}

/// Polling decoder for the PC-compatible PS/2 keyboard scan-code set 1.
///
/// Threshold enters the kernel with interrupts disabled and without an IDT, so
/// this first input path deliberately polls instead of enabling keyboard IRQs.
pub struct ps2_keyboard {
    left_shift: bool,
    right_shift: bool,
    caps_lock: bool,
    extended: bool,
}

impl ps2_keyboard {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            left_shift: false,
            right_shift: false,
            caps_lock: false,
            extended: false,
        }
    }

    /// Return the next supported key press, if the controller has one ready.
    pub fn poll(&mut self) -> Option<key_event> {
        let status = read_port(status_port);
        if status & 0x01 == 0 {
            return None;
        }

        let scan_code = read_port(data_port);
        // Bit 5 identifies auxiliary-device data; bits 6 and 7 report timeout
        // and parity errors. Consume such bytes so they cannot clog the
        // controller, but never let them carry a keyboard prefix forward.
        if status & 0xe0 != 0 {
            self.extended = false;
            return None;
        }
        self.decode(scan_code)
    }

    fn decode(&mut self, scan_code: u8) -> Option<key_event> {
        if scan_code == 0xe0 {
            self.extended = true;
            return None;
        }

        let released = scan_code & 0x80 != 0;
        let code = scan_code & 0x7f;
        if self.extended {
            self.extended = false;
            // No extended keys are part of the bounded milestone-zero editor.
            return None;
        }

        match code {
            0x2a => {
                self.left_shift = !released;
                return None;
            }
            0x36 => {
                self.right_shift = !released;
                return None;
            }
            0x3a if !released => {
                self.caps_lock = !self.caps_lock;
                return None;
            }
            _ => {}
        }

        if released {
            return None;
        }
        match code {
            0x1c => Some(key_event::enter),
            0x0e => Some(key_event::backspace),
            _ => self.decode_character(code).map(key_event::character),
        }
    }

    fn decode_character(&self, scan_code: u8) -> Option<u8> {
        let shifted = self.left_shift || self.right_shift;
        let letter_uppercase = shifted ^ self.caps_lock;
        let letter = match scan_code {
            0x1e => Some(b'a'),
            0x30 => Some(b'b'),
            0x2e => Some(b'c'),
            0x20 => Some(b'd'),
            0x12 => Some(b'e'),
            0x21 => Some(b'f'),
            0x22 => Some(b'g'),
            0x23 => Some(b'h'),
            0x17 => Some(b'i'),
            0x24 => Some(b'j'),
            0x25 => Some(b'k'),
            0x26 => Some(b'l'),
            0x32 => Some(b'm'),
            0x31 => Some(b'n'),
            0x18 => Some(b'o'),
            0x19 => Some(b'p'),
            0x10 => Some(b'q'),
            0x13 => Some(b'r'),
            0x1f => Some(b's'),
            0x14 => Some(b't'),
            0x16 => Some(b'u'),
            0x2f => Some(b'v'),
            0x11 => Some(b'w'),
            0x2d => Some(b'x'),
            0x15 => Some(b'y'),
            0x2c => Some(b'z'),
            _ => None,
        };
        if let Some(letter) = letter {
            return Some(if letter_uppercase {
                letter.to_ascii_uppercase()
            } else {
                letter
            });
        }

        let pair = match scan_code {
            0x02 => (b'1', b'!'),
            0x03 => (b'2', b'@'),
            0x04 => (b'3', b'#'),
            0x05 => (b'4', b'$'),
            0x06 => (b'5', b'%'),
            0x07 => (b'6', b'^'),
            0x08 => (b'7', b'&'),
            0x09 => (b'8', b'*'),
            0x0a => (b'9', b'('),
            0x0b => (b'0', b')'),
            0x0c => (b'-', b'_'),
            0x0d => (b'=', b'+'),
            0x1a => (b'[', b'{'),
            0x1b => (b']', b'}'),
            0x27 => (b';', b':'),
            0x28 => (b'\'', b'"'),
            0x29 => (b'`', b'~'),
            0x2b => (b'\\', b'|'),
            0x33 => (b',', b'<'),
            0x34 => (b'.', b'>'),
            0x35 => (b'/', b'?'),
            0x39 => (b' ', b' '),
            _ => return None,
        };
        Some(if shifted { pair.1 } else { pair.0 })
    }
}

fn read_port(port: u16) -> u8 {
    let value: u8;
    // SAFETY: Ports 0x60 and 0x64 are the legacy PS/2 controller interface.
    // This polling driver only reads them after checking the controller status.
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

#[cfg(test)]
mod tests {
    use super::{key_event, ps2_keyboard};

    #[test]
    fn decoder_tracks_shift_and_release() {
        let mut keyboard = ps2_keyboard::new();
        assert_eq!(keyboard.decode(0x1e), Some(key_event::character(b'a')));
        assert_eq!(keyboard.decode(0x2a), None);
        assert_eq!(keyboard.decode(0x1e), Some(key_event::character(b'A')));
        assert_eq!(keyboard.decode(0xaa), None);
        assert_eq!(keyboard.decode(0x9e), None);
    }

    #[test]
    fn decoder_ignores_extended_keys() {
        let mut keyboard = ps2_keyboard::new();
        assert_eq!(keyboard.decode(0xe0), None);
        assert_eq!(keyboard.decode(0x1c), None);
        assert_eq!(keyboard.decode(0x1c), Some(key_event::enter));
    }
}
