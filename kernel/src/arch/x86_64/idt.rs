use core::arch::asm;
use core::mem;
use core::ptr;

const idt_entry_count: usize = 256;
pub(super) const interrupt_gate_attributes: u8 = 0x8e;
#[cfg(any(
    test,
    feature = "circle_test",
    feature = "control_test",
    feature = "rite_test",
    feature = "shell_vessel_test",
    feature = "input_wait_test",
    feature = "display_vessel_test",
    feature = "supervised_renderer_test",
    feature = "semantic_surface_transport_test",
    feature = "workspace_dev",
    feature = "dispatcher_test"
))]
pub(super) const user_interrupt_gate_attributes: u8 = 0xee;

#[derive(Clone, Copy)]
#[repr(C)]
struct idt_gate {
    offset_low: u16,
    selector: u16,
    interrupt_stack: u8,
    attributes: u8,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

impl idt_gate {
    const fn missing() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            interrupt_stack: 0,
            attributes: 0,
            offset_middle: 0,
            offset_high: 0,
            reserved: 0,
        }
    }

    fn new(handler: u64, selector: u16, interrupt_stack: u8, attributes: u8) -> Self {
        Self {
            offset_low: handler as u16,
            selector,
            interrupt_stack: interrupt_stack & 0x07,
            attributes,
            offset_middle: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }

    #[cfg(test)]
    fn handler(&self) -> u64 {
        u64::from(self.offset_low)
            | (u64::from(self.offset_middle) << 16)
            | (u64::from(self.offset_high) << 32)
    }
}

#[derive(Clone, Copy)]
#[repr(C, packed)]
struct descriptor_table_pointer {
    limit: u16,
    base: u64,
}

static mut kernel_idt: [idt_gate; idt_entry_count] = [idt_gate::missing(); idt_entry_count];

/// Install one gate while no asynchronous observer can use the table.
///
/// # Safety
///
/// The caller must run on the bootstrap processor with maskable interrupts
/// disabled and NMI masked. It must also provide a resident handler using the
/// entry convention described by `attributes`.
pub(super) unsafe fn install_gate(
    vector: usize,
    handler: u64,
    selector: u16,
    interrupt_stack: u8,
    attributes: u8,
) -> bool {
    if vector >= idt_entry_count {
        return false;
    }
    let gate = idt_gate::new(handler, selector, interrupt_stack, attributes);
    let table = ptr::addr_of_mut!(kernel_idt).cast::<idt_gate>();
    // SAFETY: The caller owns mutation of the static table and `vector` was
    // checked against its exact capacity above.
    unsafe { ptr::write(table.add(vector), gate) };
    true
}

/// Load the kernel-owned IDT after its required gates have been populated.
///
/// # Safety
///
/// The caller must run on the bootstrap processor with maskable interrupts
/// disabled and NMI masked. All gates that can currently be delivered must
/// already name live handlers.
pub(super) unsafe fn load() {
    let pointer = descriptor_table_pointer {
        limit: (mem::size_of::<[idt_gate; idt_entry_count]>() - 1) as u16,
        base: ptr::addr_of!(kernel_idt) as usize as u64,
    };
    // SAFETY: The caller established the table lifetime and initialization
    // contract stated above.
    unsafe {
        asm!(
            "lidt [{pointer}]",
            pointer = in(reg) ptr::addr_of!(pointer),
            options(readonly, nostack, preserves_flags)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_encodes_handler_selector_and_ist() {
        let gate = idt_gate::new(0x1234_5678_9abc_def0, 0x08, 2, interrupt_gate_attributes);

        assert_eq!(mem::size_of::<idt_gate>(), 16);
        assert_eq!(gate.handler(), 0x1234_5678_9abc_def0);
        assert_eq!(gate.selector, 0x08);
        assert_eq!(gate.interrupt_stack, 2);
        assert_eq!(gate.attributes, interrupt_gate_attributes);
    }

    #[test]
    fn user_gate_is_present_at_dpl_three() {
        let gate = idt_gate::new(0x1234, 0x08, 0, user_interrupt_gate_attributes);

        assert_eq!(gate.attributes & 0x80, 0x80);
        assert_eq!((gate.attributes >> 5) & 0x03, 3);
        assert_eq!(gate.attributes & 0x0f, 0x0e);
    }
}
