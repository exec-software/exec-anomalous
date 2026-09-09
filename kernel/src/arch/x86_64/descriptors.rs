use core::mem;
use core::ptr;

pub const kernel_code_selector: u16 = 0x08;
#[cfg_attr(
    not(any(test, feature = "circle_test", feature = "control_test")),
    allow(dead_code)
)]
pub const user_data_selector: u16 = 0x2b;
#[cfg_attr(
    not(any(test, feature = "circle_test", feature = "control_test")),
    allow(dead_code)
)]
pub const user_code_selector: u16 = 0x33;

const kernel_data_selector: u16 = 0x10;
const kernel_tss_selector: u16 = 0x18;
const kernel_code_descriptor: u64 = 0x00af_9a00_0000_ffff;
const kernel_data_descriptor: u64 = 0x00cf_9200_0000_ffff;
const user_data_descriptor: u64 = 0x00cf_f200_0000_ffff;
const user_code_descriptor: u64 = 0x00af_fa00_0000_ffff;
const descriptor_count: usize = 7;
const exception_stack_size: usize = 16 * 1024;

#[derive(Clone, Copy)]
#[repr(C, packed)]
struct task_state_segment {
    reserved_1: u32,
    privilege_stacks: [u64; 3],
    reserved_2: u64,
    interrupt_stacks: [u64; 7],
    reserved_3: u64,
    reserved_4: u16,
    io_map_base: u16,
}

impl task_state_segment {
    const fn empty() -> Self {
        Self {
            reserved_1: 0,
            privilege_stacks: [0; 3],
            reserved_2: 0,
            interrupt_stacks: [0; 7],
            reserved_3: 0,
            reserved_4: 0,
            io_map_base: mem::size_of::<Self>() as u16,
        }
    }

    fn with_stacks(
        privilege_stack_top: u64,
        double_fault_stack_top: u64,
        nmi_stack_top: u64,
    ) -> Self {
        Self {
            reserved_1: 0,
            privilege_stacks: [privilege_stack_top, 0, 0],
            reserved_2: 0,
            interrupt_stacks: [double_fault_stack_top, nmi_stack_top, 0, 0, 0, 0, 0],
            reserved_3: 0,
            reserved_4: 0,
            io_map_base: mem::size_of::<Self>() as u16,
        }
    }
}

#[derive(Clone, Copy)]
#[repr(C, packed)]
struct descriptor_table_pointer {
    limit: u16,
    base: u64,
}

#[repr(C, align(4096))]
struct aligned_stack([u8; exception_stack_size]);

pub struct descriptor_state {
    pub code_selector: u16,
    pub double_fault_ist: u8,
    pub nmi_ist: u8,
}

static mut kernel_gdt: [u64; descriptor_count] = [0; descriptor_count];
static mut kernel_tss: task_state_segment = task_state_segment::empty();
static mut privilege_stack: aligned_stack = aligned_stack([0; exception_stack_size]);
static mut double_fault_stack: aligned_stack = aligned_stack([0; exception_stack_size]);
static mut nmi_stack: aligned_stack = aligned_stack([0; exception_stack_size]);

unsafe extern "C" {
    fn x86_64_load_descriptor_tables(
        pointer: *const descriptor_table_pointer,
        code_selector: u64,
        data_selector: u64,
        tss_selector: u64,
    );
}

pub fn initialize() -> descriptor_state {
    let tss = task_state_segment::with_stacks(
        stack_top(ptr::addr_of!(privilege_stack)),
        stack_top(ptr::addr_of!(double_fault_stack)),
        stack_top(ptr::addr_of!(nmi_stack)),
    );
    // SAFETY: Initialization runs once on the bootstrap processor while
    // interrupts remain disabled. No other code can observe the tables until
    // the assembly routine loads GDTR and TR below.
    unsafe { ptr::write(ptr::addr_of_mut!(kernel_tss), tss) };

    let tss_address = ptr::addr_of!(kernel_tss) as usize as u64;
    let (tss_low, tss_high) = encode_tss_descriptor(tss_address);
    let entries = [
        0,
        kernel_code_descriptor,
        kernel_data_descriptor,
        tss_low,
        tss_high,
        user_data_descriptor,
        user_code_descriptor,
    ];
    // SAFETY: This is the same single-processor initialization window. The GDT
    // remains static and writable because the processor marks the TSS busy.
    unsafe { ptr::write(ptr::addr_of_mut!(kernel_gdt), entries) };

    let pointer = descriptor_table_pointer {
        limit: (mem::size_of::<[u64; descriptor_count]>() - 1) as u16,
        base: ptr::addr_of!(kernel_gdt) as usize as u64,
    };
    // SAFETY: The table contains present ring-0 code/data descriptors and an
    // available 64-bit TSS whose backing storage lives for the whole boot.
    unsafe {
        x86_64_load_descriptor_tables(
            ptr::addr_of!(pointer),
            u64::from(kernel_code_selector),
            u64::from(kernel_data_selector),
            u64::from(kernel_tss_selector),
        )
    };

    descriptor_state {
        code_selector: kernel_code_selector,
        double_fault_ist: 1,
        nmi_ist: 2,
    }
}

#[cfg(any(feature = "circle_test", feature = "control_test"))]
pub fn wipe_privilege_stack() -> bool {
    let stack = ptr::addr_of_mut!(privilege_stack).cast::<u8>();
    for offset in 0..exception_stack_size {
        // SAFETY: The fixed prototype calls this only after it has abandoned
        // the TSS RSP0 stack and restored the original kernel stack.
        unsafe { ptr::write_volatile(stack.add(offset), 0) };
    }
    for offset in 0..exception_stack_size {
        // SAFETY: The static backing remains allocated for the whole boot.
        if unsafe { ptr::read_volatile(stack.add(offset)) } != 0 {
            return false;
        }
    }
    true
}

fn stack_top(stack: *const aligned_stack) -> u64 {
    stack as usize as u64 + exception_stack_size as u64
}

fn encode_tss_descriptor(base: u64) -> (u64, u64) {
    let limit = (mem::size_of::<task_state_segment>() - 1) as u64;
    let low = (limit & 0xffff)
        | ((base & 0x00ff_ffff) << 16)
        | (0x89_u64 << 40)
        | (((limit >> 16) & 0x0f) << 48)
        | (((base >> 24) & 0xff) << 56);
    (low, base >> 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_state_segment_layout_matches_x86_64() {
        assert_eq!(mem::size_of::<task_state_segment>(), 104);
        assert_eq!(mem::offset_of!(task_state_segment, privilege_stacks), 4);
        assert_eq!(mem::offset_of!(task_state_segment, interrupt_stacks), 36);
        assert_eq!(mem::offset_of!(task_state_segment, io_map_base), 102);
    }

    #[test]
    fn tss_descriptor_preserves_base_limit_and_type() {
        let base = 0x1234_5678_9abc_def0;
        let (low, high) = encode_tss_descriptor(base);
        let decoded_base = ((low >> 16) & 0x00ff_ffff) | ((low >> 32) & 0xff00_0000) | (high << 32);

        assert_eq!(decoded_base, base);
        assert_eq!(low & 0xffff, 103);
        assert_eq!((low >> 40) & 0xff, 0x89);
    }

    #[test]
    fn descriptor_selectors_match_the_kernel_gdt_slots() {
        assert_eq!(kernel_code_selector, 1 * 8);
        assert_eq!(kernel_data_selector, 2 * 8);
        assert_eq!(kernel_tss_selector, 3 * 8);
        assert_eq!(user_data_selector, 5 * 8 | 3);
        assert_eq!(user_code_selector, 6 * 8 | 3);
    }

    #[test]
    fn user_descriptors_are_present_at_dpl_three() {
        assert_eq!((user_data_descriptor >> 45) & 0x03, 3);
        assert_eq!((user_code_descriptor >> 45) & 0x03, 3);
        assert_eq!((user_data_descriptor >> 47) & 0x01, 1);
        assert_eq!((user_code_descriptor >> 47) & 0x01, 1);
    }
}
