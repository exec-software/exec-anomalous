//! A trusted Ny header selects a complete map. Neither the executable
//! length nor the sender can independently size an extent.
#![forbid(unsafe_code)]
pub(super) const page_size: u64 = 4096;
pub(super) const user_window_address: u64 = 0x6000_0000_0000;
pub(super) const code_address: u64 = user_window_address + page_size;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct vessel_layout {
    pub(super) code_pages: u64,
    pub(super) state_pages: u64,
    arena_pages: u64,
    pub(super) stack_pages: u64,
}

impl vessel_layout {
    pub(super) const compact: Self = Self {
        code_pages: 2,
        state_pages: 1,
        arena_pages: 1,
        stack_pages: 1,
    };
    #[cfg(any(test, feature = "ny_console_loader_test"))]
    pub(super) const large: Self = Self {
        code_pages: 8,
        state_pages: 2,
        arena_pages: 4,
        stack_pages: 1,
    };
    #[cfg(any(test, feature = "ny_console_loader_test"))]
    pub(super) const expanded: Self = Self {
        code_pages: 32,
        state_pages: 160,
        arena_pages: 64,
        stack_pages: 16,
    };

    pub(super) fn from_magic(magic: u64) -> Result<Self, &'static str> {
        match magic {
            0x4e59_5f56_4553_5331 => Ok(Self::compact),
            #[cfg(any(test, feature = "ny_console_loader_test"))]
            0x4e59_5f56_4553_5332 => Ok(Self::large),
            #[cfg(any(test, feature = "ny_console_loader_test"))]
            0x4e59_5f56_4553_5333 => Ok(Self::expanded),
            _ => Err("ny_vessel_header_magic_invalid"),
        }
    }

    pub(super) const fn writable_address(self) -> u64 {
        code_address + self.code_pages * page_size
    }

    pub(super) const fn mailbox_address(self) -> u64 {
        self.writable_address() + (self.state_pages + self.arena_pages) * page_size
    }

    // Any launch snapshot starts immediately after the mailbox.
    pub(super) const fn writable_pages(self) -> u64 {
        self.state_pages + self.arena_pages + 1
    }

    pub(super) const fn stack_top(self, stack_base: u64) -> u64 {
        stack_base + self.stack_pages * page_size
    }

    pub(super) fn valid_mode_cell(self, address: u64) -> bool {
        // Startup always puts the mode cell in the first state page.
        let base = self.writable_address();
        (base..base + page_size).contains(&address) && address.is_multiple_of(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_each_map_independently_of_payload_size() {
        for (tag, layout, state, arena, mailbox, stack_bytes) in [
            (
                0x4e59_5f56_4553_5331,
                vessel_layout::compact,
                0x3000,
                0x4000,
                0x5000,
                0x1000,
            ),
            (
                0x4e59_5f56_4553_5332,
                vessel_layout::large,
                0x9000,
                0xb000,
                0xf000,
                0x1000,
            ),
            (
                0x4e59_5f56_4553_5333,
                vessel_layout::expanded,
                0x21000,
                0xc1000,
                0x101000,
                0x10000,
            ),
        ] {
            let start = user_window_address + state;
            assert_eq!(vessel_layout::from_magic(tag), Ok(layout));
            assert_eq!(layout.writable_address(), start);
            assert_eq!(
                start + layout.state_pages * page_size,
                user_window_address + arena
            );
            assert_eq!(layout.mailbox_address(), user_window_address + mailbox);
            assert_eq!(
                start + layout.writable_pages() * page_size,
                user_window_address + mailbox + page_size
            );
            // With all 16 snapshot pages present, the stack and both guards
            // must still fit the single 512-leaf branch owned by the task.
            let stack = layout.mailbox_address() + (1 + 16 + 1) * page_size;
            assert_eq!(layout.stack_top(stack), stack + stack_bytes);
            assert!(layout.stack_top(stack) + page_size <= user_window_address + 512 * page_size);
            assert!(layout.valid_mode_cell(start));
            assert!(layout.valid_mode_cell(start + 4088));
            for addr in [
                start - 8,
                start + 1,
                start + 4096,
                layout.mailbox_address(),
                u64::MAX,
            ] {
                assert!(!layout.valid_mode_cell(addr));
            }
        }
        assert!(vessel_layout::from_magic(0x4e59_5f56_4553_5334).is_err());
    }
}
