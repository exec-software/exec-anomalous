//! A bounded, read-only PCI snapshot for the opt-in workspace guest.
//! Only segment zero and type-zero display functions. No BARs, capability
//! lists, ROMs or addresses are exposed. No configuration-data port writes.

const selector: u32 = 0x8000_0000;

fn present(id: u32) -> bool {
    !matches!(id & 0xffff, 0 | 0xffff)
}

// The selector accepted by read() contains a fully formed, aligned BDF and
// offset. Restrict the transfer to five public fields and a saturating count.
// More than one display is ambiguous without a verified output association.
fn discover(mut read: impl FnMut(u32) -> u32) -> [u32; 6] {
    let mut words = [0; 6];
    for slot in 0..(256 * 32) {
        let base = selector | (slot << 11);
        let first = read(base);
        if !present(first) {
            continue;
        }
        let header = read(base | 12);
        let functions = if header & 0x0080_0000 != 0 { 8 } else { 1 };
        for function in 0..functions {
            let address = base | (function << 8);
            let id = if function == 0 { first } else { read(address) };
            if !present(id) {
                continue;
            }
            let class = read(address | 8);
            if class >> 24 != 3 {
                continue;
            }
            let kind = if function == 0 {
                header
            } else {
                read(address | 12)
            };
            if kind & 0x007f_0000 != 0 {
                continue;
            }
            if words[5] != 0 {
                return [0, 0, 0, 0, 0, 2];
            }
            let command = read(address | 4);
            let subsystem = read(address | 44);
            // Discard a device that disappeared or changed during the read.
            if read(address) != id || command == u32::MAX || subsystem == u32::MAX {
                return [0, 0, 0, 0, 0, 3];
            }
            words = [id, command & 2, class, kind & 0x00ff_0000, subsystem, 1];
        }
    }
    words
}

#[cfg(not(test))]
pub(super) fn snapshot() -> [u32; 6] {
    use core::arch::asm;
    // SAFETY: run_owned is on the single BSP with interrupts masked and
    // no competing selector user. Only the address latch at CF8 is written.
    // Restore even when discovery terminates early. CFC is input-only here.
    unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        let words = discover(|address| {
            let value: u32;
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
            value
        });
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") before, options(nostack, preserves_flags));
        words
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const display: u32 = selector | (0xc3 << 16);
    fn config(a: u32) -> u32 {
        match a & 255 {
            0 => 0x1586_1002,
            4 => 0x0010_0407,
            8 => 0x0380_00d1,
            12 => 0x0080_4210,
            44 => 0x8d01_103c,
            _ => panic!("unexpected config offset"),
        }
    }

    #[test]
    fn only_one_read_per_absent_slot() {
        let mut calls = 0;
        let result = discover(|address| {
            assert_eq!(address, selector | (calls << 11));
            calls += 1;
            u32::MAX
        });
        assert_eq!(calls, 8192);
        assert_eq!(result, [0; 6]);
    }

    #[test]
    fn high_bus_and_second_function_are_visible_without_bar_or_status_bits() {
        for function in [0, 7] {
            let result = discover(|a| {
                if a & !255 == display | (function << 8) {
                    config(a)
                } else if a & !255 == display {
                    if a & 255 == 8 { 0x0403_0000 } else { config(a) }
                } else {
                    u32::MAX
                }
            });
            assert_eq!(
                result,
                [0x1586_1002, 2, 0x0380_00d1, 0x0080_0000, 0x8d01_103c, 1]
            );
        }
    }

    #[test]
    fn reject_bridge_ambiguity_and_changed_function() {
        let bridge = discover(|a| match a {
            a if a & !255 != display => u32::MAX,
            a if a & 255 == 12 => 1 << 16,
            a => config(a),
        });
        assert_eq!(bridge, [0; 6]);
        assert_eq!(discover(config), [0, 0, 0, 0, 0, 2]);
        let mut seen = false;
        let changed = discover(|a| {
            if a == display && core::mem::replace(&mut seen, true) {
                return u32::MAX;
            }
            if a & !255 == display {
                config(a)
            } else {
                u32::MAX
            }
        });
        assert_eq!(changed, [0, 0, 0, 0, 0, 3]);
    }
}
