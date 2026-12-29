//! How a function on the bus can be made to interrupt, if it can.
//!
//! [ADR 0337](../../../../docs/adr/0337-the-device-was-telling-us.md) measured
//! that the device signals every queue advance and nothing reads it. The next
//! step is delivery, and delivery needs a mechanism -- a vector, an entry, a
//! controller line unmasked. **Which of those applies is not a choice this
//! kernel gets to make.** It is a property of the function, and a different
//! one for each of the three ways PCI delivers an interrupt.
//!
//! So this reads what the function says about itself, before anything is
//! built on top of an assumption about it:
//!
//! - **A pin**, meaning legacy wired delivery. Zero means the function has
//!   none, and then no amount of unmasking a controller will help.
//! - **A line**, meaning which controller input firmware wired that pin to.
//!   Only meaningful if there is a pin, and `0xff` is the value firmware
//!   writes to say it did not assign one.
//! - **Message-signalled interrupts**, either kind, which need no line at all
//!   and are configured by writing an address and a vector into the function.
//!
//! Nothing here enables anything. Reading configuration space does not make a
//! device interrupt, and this module deliberately cannot: the write that would
//! is not in it.

use super::device_pci::capability;

/// Where the pin and the line are, as one word.
const interrupt_word: u32 = 0x3c;
/// Where the command and status halves are, as one word.
const command_and_status: u32 = 0x04;
/// Command bit 10: when set, the function must not use its pin.
const interrupt_disable: u32 = 1 << 10;
/// Status bit 3, in the upper half: the function's pin is asserted.
const interrupt_pending: u32 = 1 << (16 + 3);

/// The capability identifiers for the two message-signalled kinds.
const message_signalled: u8 = 0x05;
const message_signalled_extended: u8 = 0x11;

/// What firmware writes to a line it did not assign.
pub(super) const line_unassigned: u8 = 0xff;

/// How this function can be made to interrupt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct delivery {
    /// 1 to 4 for INTA# to INTD#, or 0 for a function with no pin.
    pub(super) pin: u8,
    /// Which controller input the pin was wired to, or [`line_unassigned`].
    pub(super) line: u8,
    /// Whether the function is currently forbidden from using its pin.
    pub(super) pin_disabled: bool,
    /// Whether the pin is asserted right now. Unlike the virtio status byte
    /// this does **not** clear on read: it reflects the state of the line,
    /// so it reads the same until something services the interrupt.
    pub(super) pin_asserted: bool,
    pub(super) message_signalled: bool,
    pub(super) message_signalled_extended: bool,
}

impl delivery {
    /// Whether anything at all could deliver an interrupt from this function.
    ///
    /// A function with no pin and no message-signalled capability cannot
    /// interrupt, whatever its device-specific status byte says. Worth
    /// knowing before a vector is allocated for it.
    pub(super) fn possible(&self) -> bool {
        self.wired() || self.message_signalled || self.message_signalled_extended
    }

    /// Whether legacy wired delivery is available: a pin, and a line firmware
    /// actually assigned. A pin with no line is a pin nothing is listening to.
    pub(super) fn wired(&self) -> bool {
        self.pin != 0 && self.line != line_unassigned
    }
}

/// Read how `address` can be made to interrupt.
pub(super) fn read(address: u32, mut read_word: impl FnMut(u32) -> u32) -> delivery {
    let word = read_word(address | interrupt_word);
    let state = read_word(address | command_and_status);
    delivery {
        line: (word & 0xff) as u8,
        pin: ((word >> 8) & 0xff) as u8,
        pin_disabled: state & interrupt_disable != 0,
        pin_asserted: state & interrupt_pending != 0,
        message_signalled: capability(address, message_signalled, &mut read_word).is_some(),
        message_signalled_extended: capability(address, message_signalled_extended, &mut read_word)
            .is_some(),
    }
}

/// Where a line lands on the two cascaded controllers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct placement {
    /// The vector the controller raises for this line.
    pub(super) vector: u8,
    /// Whether the line is on the second controller, which reaches the
    /// processor only through the first.
    pub(super) on_slave: bool,
    /// Which bit of that controller's mask is this line. **Not the line**: on
    /// the second controller line 11 is bit 3, and masking bit 11 of an
    /// eight-bit register would mask nothing at all.
    pub(super) bit: u8,
}

/// Where `line` lands, or `None` for a line these controllers do not have.
///
/// Refusing is the point. A line outside the range would otherwise be shifted
/// by, and `1u8 << 11` is zero -- an unmask that silently unmasks nothing,
/// which looks exactly like a device that never interrupts.
pub(super) const fn placement_for(line: u8, master_vector: u8) -> Option<placement> {
    if line >= 16 {
        return None;
    }
    Some(placement {
        vector: master_vector + line,
        on_slave: line >= 8,
        bit: line % 8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const address: u32 = 0x8000_0000;

    /// A function with no capability list, answering from a small table.
    fn plain(word: u32, state: u32) -> impl FnMut(u32) -> u32 {
        move |at| match at & 0xfc {
            0x04 => state,
            0x3c => word,
            _ => 0,
        }
    }

    #[test]
    fn a_pin_and_a_line_are_read_from_the_halves_the_specification_puts_them_in() {
        // The line is the low byte and the pin the next one up. Read the other
        // way round, a function on INTA# wired to line 11 would look like a
        // function on pin 11 -- which is not a pin at all.
        let seen = read(address, plain(0x0000_010b, 0));
        assert_eq!(seen.line, 0x0b);
        assert_eq!(seen.pin, 1);
        assert!(seen.wired());
        assert!(seen.possible());
    }

    #[test]
    fn a_function_with_no_pin_is_not_wired_however_its_line_reads() {
        // Firmware may leave a line byte behind on a function with no pin.
        // Believing it would have this kernel unmask a controller input that
        // nothing will ever assert.
        let seen = read(address, plain(0x0000_000b, 0));
        assert_eq!(seen.pin, 0);
        assert_eq!(seen.line, 0x0b);
        assert!(!seen.wired());
        assert!(!seen.possible(), "and nothing else can deliver either");
    }

    #[test]
    fn a_pin_with_no_line_assigned_is_not_wired() {
        let seen = read(address, plain(0x0000_01ff, 0));
        assert_eq!(seen.pin, 1);
        assert_eq!(seen.line, line_unassigned);
        assert!(!seen.wired(), "a pin nothing is listening to");
    }

    #[test]
    fn the_four_pins_are_all_read_as_pins() {
        for pin in 1..=4u8 {
            let seen = read(address, plain(u32::from(pin) << 8 | 0x0b, 0));
            assert_eq!(seen.pin, pin);
            assert!(seen.wired(), "INT{pin}");
        }
    }

    #[test]
    fn the_command_and_status_bits_are_read_from_the_right_halves() {
        // Both live in one word, the command in the low half and the status in
        // the high. A reader that took them from the same half would report a
        // disabled pin as an asserted one.
        let disabled = read(address, plain(0x0000_010b, interrupt_disable));
        assert!(disabled.pin_disabled);
        assert!(!disabled.pin_asserted);

        let asserted = read(address, plain(0x0000_010b, interrupt_pending));
        assert!(!asserted.pin_disabled);
        assert!(asserted.pin_asserted);

        let both = read(
            address,
            plain(0x0000_010b, interrupt_disable | interrupt_pending),
        );
        assert!(both.pin_disabled && both.pin_asserted);

        let neither = read(address, plain(0x0000_010b, 0));
        assert!(!neither.pin_disabled && !neither.pin_asserted);
    }

    #[test]
    fn a_function_with_no_capability_list_reports_no_message_signalling() {
        let seen = read(address, plain(0x0000_010b, 0));
        assert!(!seen.message_signalled);
        assert!(!seen.message_signalled_extended);
    }

    #[test]
    fn message_signalling_alone_makes_delivery_possible_without_a_pin() {
        // The case that decides the whole approach: a function with no pin can
        // still interrupt, and unmasking a controller for it would be work
        // spent on the wrong mechanism.
        const status_capability_list: u32 = 0x0010_0000;
        let with_a_list = |id: u8| {
            move |at: u32| match at & 0xfc {
                0x04 => status_capability_list,
                0x34 => 0x40,
                0x40 => u32::from(id),
                0x3c => 0,
                _ => 0,
            }
        };
        let seen = read(address, with_a_list(message_signalled));
        assert_eq!(seen.pin, 0);
        assert!(!seen.wired());
        assert!(seen.message_signalled);
        assert!(seen.possible(), "a pin is not the only way to interrupt");

        let extended = read(address, with_a_list(message_signalled_extended));
        assert!(extended.message_signalled_extended);
        assert!(extended.possible());
    }

    #[test]
    fn a_line_on_the_second_controller_is_placed_by_its_bit_and_not_its_number() {
        // Measured live: this device is on line 11. On the second controller
        // that is bit 3, and `1u8 << 11` is zero -- an unmask that unmasks
        // nothing, indistinguishable from a device that never interrupts.
        let eleven = placement_for(11, 0x20).expect("a line these controllers have");
        assert_eq!(eleven.vector, 0x2b);
        assert!(eleven.on_slave);
        assert_eq!(eleven.bit, 3);
        assert_ne!(
            1u8 << eleven.bit,
            0,
            "a bit that is actually in the register"
        );
    }

    #[test]
    fn the_first_controllers_lines_are_placed_on_it() {
        for line in 0..8u8 {
            let placed = placement_for(line, 0x20).expect("a line");
            assert!(!placed.on_slave, "line {line}");
            assert_eq!(placed.bit, line, "line {line}");
            assert_eq!(placed.vector, 0x20 + line);
        }
    }

    #[test]
    fn the_second_controllers_lines_are_placed_on_it() {
        for line in 8..16u8 {
            let placed = placement_for(line, 0x20).expect("a line");
            assert!(placed.on_slave, "line {line}");
            assert_eq!(placed.bit, line - 8, "line {line}");
            assert_eq!(placed.vector, 0x20 + line);
            assert!(placed.bit < 8, "a bit of an eight-bit register");
        }
    }

    #[test]
    fn a_line_these_controllers_do_not_have_is_refused() {
        // Including the value firmware writes for "no line assigned", which
        // would otherwise be shifted by.
        assert_eq!(placement_for(16, 0x20), None);
        assert_eq!(placement_for(line_unassigned, 0x20), None);
        for line in 16..=255u8 {
            assert_eq!(placement_for(line, 0x20), None, "line {line}");
        }
    }

    #[test]
    fn nothing_at_all_is_reported_as_nothing_at_all() {
        let seen = read(address, plain(0, 0));
        assert!(!seen.possible());
        assert!(!seen.wired());
    }
}
