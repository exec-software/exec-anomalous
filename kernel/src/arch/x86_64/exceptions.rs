use core::arch::asm;
use core::fmt::Write;
use core::mem;
use core::ptr;
#[cfg(feature = "fault_test")]
use core::sync::atomic::AtomicU64;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::console::serial_port;

const architectural_exception_count: usize = 32;
const idt_entry_count: usize = 256;
const interrupt_gate_attributes: u8 = 0x8e;
#[cfg(feature = "circle_test")]
const user_interrupt_gate_attributes: u8 = 0xee;
#[cfg(feature = "circle_test")]
pub(super) const circle_report_vector: usize = 0xf0;
#[cfg(any(test, feature = "fault_test"))]
const invalid_opcode_vector: u64 = 6;
const double_fault_vector: usize = 8;
const page_fault_vector: u64 = 14;
const nmi_vector: usize = 2;
#[cfg(any(test, feature = "fault_test"))]
const no_expected_fault: u64 = u64::MAX;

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

    fn new(handler: u64, selector: u16, interrupt_stack: u8) -> Self {
        Self::with_attributes(
            handler,
            selector,
            interrupt_stack,
            interrupt_gate_attributes,
        )
    }

    fn with_attributes(handler: u64, selector: u16, interrupt_stack: u8, attributes: u8) -> Self {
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

#[derive(Clone, Copy)]
#[repr(C)]
pub(super) struct exception_frame {
    accumulator: u64,
    base: u64,
    counter: u64,
    data: u64,
    frame_pointer: u64,
    source_index: u64,
    destination_index: u64,
    register_8: u64,
    register_9: u64,
    register_10: u64,
    register_11: u64,
    register_12: u64,
    register_13: u64,
    register_14: u64,
    register_15: u64,
    vector: u64,
    error_code: u64,
    instruction_pointer: u64,
    code_segment: u64,
    flags: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct page_fault_cause {
    protection_violation: bool,
    write: bool,
    user: bool,
    reserved_bit: bool,
    instruction_fetch: bool,
    protection_key: bool,
    shadow_stack: bool,
    enclave: bool,
}

impl page_fault_cause {
    fn decode(error_code: u64) -> Self {
        Self {
            protection_violation: error_code & (1 << 0) != 0,
            write: error_code & (1 << 1) != 0,
            user: error_code & (1 << 2) != 0,
            reserved_bit: error_code & (1 << 3) != 0,
            instruction_fetch: error_code & (1 << 4) != 0,
            protection_key: error_code & (1 << 5) != 0,
            shadow_stack: error_code & (1 << 6) != 0,
            enclave: error_code & (1 << 15) != 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct exception_snapshot {
    #[cfg_attr(not(feature = "circle_test"), allow(dead_code))]
    pub accumulator: u64,
    pub vector: u64,
    pub error_code: u64,
    pub instruction_pointer: u64,
    pub code_segment: u64,
    pub flags: u64,
    pub stack_pointer: u64,
    pub stack_segment: Option<u64>,
    pub fault_address: Option<u64>,
}

#[cfg(any(test, feature = "fault_test"))]
#[derive(Clone, Copy)]
struct expected_fault {
    vector: u64,
    instruction_pointer: u64,
    code_segment: u64,
}

static mut exception_idt: [idt_gate; idt_entry_count] = [idt_gate::missing(); idt_entry_count];
static exception_active: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "fault_test")]
static expected_fault_vector: AtomicU64 = AtomicU64::new(no_expected_fault);
#[cfg(feature = "fault_test")]
static expected_fault_instruction_pointer: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "fault_test")]
static expected_fault_code_segment: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" {
    fn x86_64_exception_stub_0();
    fn x86_64_exception_stub_1();
    fn x86_64_exception_stub_2();
    fn x86_64_exception_stub_3();
    fn x86_64_exception_stub_4();
    fn x86_64_exception_stub_5();
    fn x86_64_exception_stub_6();
    fn x86_64_exception_stub_7();
    fn x86_64_exception_stub_8();
    fn x86_64_exception_stub_9();
    fn x86_64_exception_stub_10();
    fn x86_64_exception_stub_11();
    fn x86_64_exception_stub_12();
    fn x86_64_exception_stub_13();
    fn x86_64_exception_stub_14();
    fn x86_64_exception_stub_15();
    fn x86_64_exception_stub_16();
    fn x86_64_exception_stub_17();
    fn x86_64_exception_stub_18();
    fn x86_64_exception_stub_19();
    fn x86_64_exception_stub_20();
    fn x86_64_exception_stub_21();
    fn x86_64_exception_stub_22();
    fn x86_64_exception_stub_23();
    fn x86_64_exception_stub_24();
    fn x86_64_exception_stub_25();
    fn x86_64_exception_stub_26();
    fn x86_64_exception_stub_27();
    fn x86_64_exception_stub_28();
    fn x86_64_exception_stub_29();
    fn x86_64_exception_stub_30();
    fn x86_64_exception_stub_31();
    #[cfg(feature = "fault_test")]
    fn x86_64_fault_test_invalid_opcode();
    #[cfg(feature = "circle_test")]
    fn x86_64_circle_report_entry();
}

const exception_stubs: [unsafe extern "C" fn(); architectural_exception_count] = [
    x86_64_exception_stub_0,
    x86_64_exception_stub_1,
    x86_64_exception_stub_2,
    x86_64_exception_stub_3,
    x86_64_exception_stub_4,
    x86_64_exception_stub_5,
    x86_64_exception_stub_6,
    x86_64_exception_stub_7,
    x86_64_exception_stub_8,
    x86_64_exception_stub_9,
    x86_64_exception_stub_10,
    x86_64_exception_stub_11,
    x86_64_exception_stub_12,
    x86_64_exception_stub_13,
    x86_64_exception_stub_14,
    x86_64_exception_stub_15,
    x86_64_exception_stub_16,
    x86_64_exception_stub_17,
    x86_64_exception_stub_18,
    x86_64_exception_stub_19,
    x86_64_exception_stub_20,
    x86_64_exception_stub_21,
    x86_64_exception_stub_22,
    x86_64_exception_stub_23,
    x86_64_exception_stub_24,
    x86_64_exception_stub_25,
    x86_64_exception_stub_26,
    x86_64_exception_stub_27,
    x86_64_exception_stub_28,
    x86_64_exception_stub_29,
    x86_64_exception_stub_30,
    x86_64_exception_stub_31,
];

pub fn initialize(code_selector: u16, double_fault_ist: u8, nmi_ist: u8) {
    let table = ptr::addr_of_mut!(exception_idt).cast::<idt_gate>();
    for (vector, stub) in exception_stubs.iter().enumerate() {
        let interrupt_stack = match vector {
            double_fault_vector => double_fault_ist,
            nmi_vector => nmi_ist,
            _ => 0,
        };
        let gate = idt_gate::new(*stub as usize as u64, code_selector, interrupt_stack);
        // SAFETY: Initialization is single-threaded with maskable interrupts
        // disabled, and `vector` is bounded by the fixed IDT allocation.
        unsafe { ptr::write(table.add(vector), gate) };
    }

    #[cfg(feature = "circle_test")]
    {
        let gate = idt_gate::with_attributes(
            x86_64_circle_report_entry as *const () as usize as u64,
            code_selector,
            0,
            user_interrupt_gate_attributes,
        );
        // SAFETY: The feature-local vector lies within the fixed IDT and its
        // assembly entry is linked only for the same feature.
        unsafe { ptr::write(table.add(circle_report_vector), gate) };
    }

    let pointer = descriptor_table_pointer {
        limit: (mem::size_of::<[idt_gate; idt_entry_count]>() - 1) as u16,
        base: ptr::addr_of!(exception_idt) as usize as u64,
    };
    // SAFETY: Every entry in the described static table was initialized above
    // and the table remains resident for the lifetime of the kernel.
    unsafe {
        asm!(
            "lidt [{pointer}]",
            pointer = in(reg) ptr::addr_of!(pointer),
            options(readonly, nostack, preserves_flags)
        );
    }
}

#[cfg(feature = "fault_test")]
pub fn run_invalid_opcode_test(code_selector: u16) {
    let instruction_pointer = x86_64_fault_test_invalid_opcode as *const () as usize as u64;
    expected_fault_instruction_pointer.store(instruction_pointer, Ordering::Relaxed);
    expected_fault_code_segment.store(u64::from(code_selector), Ordering::Relaxed);
    expected_fault_vector.store(invalid_opcode_vector, Ordering::Release);
    // SAFETY: The test-only assembly entry contains `ud2`. The installed IDT
    // must transfer control to the fatal dispatcher and cannot return here.
    unsafe { x86_64_fault_test_invalid_opcode() };
    super::qemu_exit_failure();
    super::halt_forever();
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum exception_disposition {
    fatal,
    fault_test,
    circle_test,
}

impl exception_disposition {
    const fn level(self) -> &'static str {
        match self {
            Self::fatal => "fatal",
            Self::fault_test | Self::circle_test => "info",
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::fatal => "halted",
            Self::fault_test => "expected_test",
            Self::circle_test => "contained_test",
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_exception_dispatch(frame: *const exception_frame) -> ! {
    if exception_active.swap(true, Ordering::SeqCst) {
        write_nested_exception_record();
        super::qemu_exit_failure();
        super::halt_forever();
    }

    // SAFETY: All exception stubs save the same normalized prefix before
    // passing its address. The dispatcher never returns or outlives that frame.
    let snapshot = unsafe { snapshot_from_frame(frame) };
    #[cfg(feature = "circle_test")]
    let expected_circle_fault = super::circle_test::matches_expected_fault(snapshot);
    #[cfg(not(feature = "circle_test"))]
    let expected_circle_fault = false;
    let expected_fault_test = consume_expected_fault(snapshot);
    let disposition = if expected_circle_fault {
        exception_disposition::circle_test
    } else if expected_fault_test {
        exception_disposition::fault_test
    } else {
        exception_disposition::fatal
    };
    let mut serial = serial_port::com1();
    serial.initialize();
    write_exception_record(&mut serial, snapshot, disposition);

    #[cfg(feature = "circle_test")]
    if expected_circle_fault {
        super::circle_test::contain_expected_fault(snapshot, &mut serial);
    }

    if expected_fault_test {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.fault_test.passed","level":"info","vector":{},"kind":"{}"}}"#,
            snapshot.vector,
            exception_name(snapshot.vector)
        );
        super::qemu_exit_success();
    } else {
        super::qemu_exit_failure();
    }
    super::halt_forever()
}

/// Read the normalized prefix and any processor-pushed outer stack fields.
///
/// # Safety
///
/// `frame_address` must point to the live frame built by an Anomalous exception
/// or feature-local interrupt entry. Its optional RSP and SS words must exist
/// whenever the saved selector or vector indicates a stack switch.
pub(super) unsafe fn snapshot_from_frame(
    frame_address: *const exception_frame,
) -> exception_snapshot {
    // SAFETY: The caller provides the assembly-created frame described above.
    let frame = unsafe { ptr::read(frame_address) };
    let uses_interrupt_stack = matches!(frame.vector as usize, nmi_vector | double_fault_vector);
    let changed_privilege = frame.code_segment & 0x03 != 0;
    let stack_switched = uses_interrupt_stack || changed_privilege;
    let (stack_pointer, stack_segment) = if stack_switched {
        // SAFETY: x86-64 pushes the interrupted RSP immediately after the
        // prefix and SS in the following word whenever a stack switch occurs.
        (
            unsafe { ptr::read(frame_address.cast::<u64>().add(20)) },
            Some(unsafe { ptr::read(frame_address.cast::<u64>().add(21)) }),
        )
    } else {
        (
            frame_address as usize as u64 + mem::size_of::<exception_frame>() as u64,
            None,
        )
    };
    let fault_address = if frame.vector == page_fault_vector {
        Some(read_cr2())
    } else {
        None
    };

    exception_snapshot {
        accumulator: frame.accumulator,
        vector: frame.vector,
        error_code: frame.error_code,
        instruction_pointer: frame.instruction_pointer,
        code_segment: frame.code_segment,
        flags: frame.flags,
        stack_pointer,
        stack_segment,
        fault_address,
    }
}

#[cfg(feature = "circle_test")]
pub(super) fn reset_after_contained_fault() {
    exception_active.store(false, Ordering::Release);
}

#[cfg(feature = "fault_test")]
fn consume_expected_fault(snapshot: exception_snapshot) -> bool {
    let expected = expected_fault {
        vector: expected_fault_vector.swap(no_expected_fault, Ordering::AcqRel),
        instruction_pointer: expected_fault_instruction_pointer.load(Ordering::Relaxed),
        code_segment: expected_fault_code_segment.load(Ordering::Relaxed),
    };
    expected_fault_matches(snapshot, expected)
}

#[cfg(not(feature = "fault_test"))]
fn consume_expected_fault(_snapshot: exception_snapshot) -> bool {
    false
}

#[cfg(any(test, feature = "fault_test"))]
fn expected_fault_matches(snapshot: exception_snapshot, expected: expected_fault) -> bool {
    expected.vector != no_expected_fault
        && snapshot.vector == expected.vector
        && snapshot.instruction_pointer == expected.instruction_pointer
        && snapshot.code_segment == expected.code_segment
}

fn write_exception_record(
    serial: &mut serial_port,
    snapshot: exception_snapshot,
    disposition: exception_disposition,
) {
    let level = disposition.level();
    let disposition = disposition.name();
    let origin = match snapshot.code_segment & 0x03 {
        0 => "kernel",
        3 => "user",
        _ => "other",
    };
    let stack_segment = snapshot.stack_segment.unwrap_or(0);
    let stack_switched = snapshot.stack_segment.is_some();
    if let Some(fault_address) = snapshot.fault_address {
        let cause = page_fault_cause::decode(snapshot.error_code);
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.exception","level":"{level}","vector":{},"kind":"{}","error_code":"0x{:016x}","instruction_pointer":"0x{:016x}","stack_pointer":"0x{:016x}","stack_segment":"0x{stack_segment:04x}","stack_switched":{stack_switched},"code_segment":"0x{:04x}","flags":"0x{:016x}","origin":"{origin}","disposition":"{disposition}","fault_address":"0x{fault_address:016x}","protection_violation":{},"write":{},"user":{},"reserved_bit":{},"instruction_fetch":{},"protection_key":{},"shadow_stack":{},"enclave":{}}}"#,
            snapshot.vector,
            exception_name(snapshot.vector),
            snapshot.error_code,
            snapshot.instruction_pointer,
            snapshot.stack_pointer,
            snapshot.code_segment,
            snapshot.flags,
            cause.protection_violation,
            cause.write,
            cause.user,
            cause.reserved_bit,
            cause.instruction_fetch,
            cause.protection_key,
            cause.shadow_stack,
            cause.enclave
        );
    } else {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.exception","level":"{level}","vector":{},"kind":"{}","error_code":"0x{:016x}","instruction_pointer":"0x{:016x}","stack_pointer":"0x{:016x}","stack_segment":"0x{stack_segment:04x}","stack_switched":{stack_switched},"code_segment":"0x{:04x}","flags":"0x{:016x}","origin":"{origin}","disposition":"{disposition}","fault_address":null}}"#,
            snapshot.vector,
            exception_name(snapshot.vector),
            snapshot.error_code,
            snapshot.instruction_pointer,
            snapshot.stack_pointer,
            snapshot.code_segment,
            snapshot.flags
        );
    }
}

fn write_nested_exception_record() {
    let mut serial = serial_port::com1();
    serial.initialize();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.exception.nested","level":"fatal","disposition":"halted"}}"#
    );
}

fn read_cr2() -> u64 {
    let address: u64;
    // SAFETY: CR2 is readable at ring 0 and records the current page-fault
    // linear address without changing processor state.
    unsafe {
        asm!(
            "mov {address}, cr2",
            address = out(reg) address,
            options(nomem, nostack, preserves_flags)
        );
    }
    address
}

fn exception_name(vector: u64) -> &'static str {
    match vector {
        0 => "divide_error",
        1 => "debug",
        2 => "non_maskable_interrupt",
        3 => "breakpoint",
        4 => "overflow",
        5 => "bound_range_exceeded",
        6 => "invalid_opcode",
        7 => "device_not_available",
        8 => "double_fault",
        9 => "coprocessor_segment_overrun",
        10 => "invalid_tss",
        11 => "segment_not_present",
        12 => "stack_segment_fault",
        13 => "general_protection_fault",
        14 => "page_fault",
        15 => "reserved",
        16 => "x87_floating_point",
        17 => "alignment_check",
        18 => "machine_check",
        19 => "simd_floating_point",
        20 => "virtualization",
        21 => "control_protection",
        22..=27 => "reserved",
        28 => "hypervisor_injection",
        29 => "vmm_communication",
        30 => "security",
        31 => "reserved",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_snapshot(vector: u64, instruction_pointer: u64) -> exception_snapshot {
        exception_snapshot {
            accumulator: 0,
            vector,
            error_code: 0,
            instruction_pointer,
            code_segment: 0x08,
            flags: 0x02,
            stack_pointer: 0x2000,
            stack_segment: None,
            fault_address: None,
        }
    }

    #[test]
    fn idt_gate_encodes_handler_selector_and_ist() {
        let gate = idt_gate::new(0x1234_5678_9abc_def0, 0x08, 2);

        assert_eq!(mem::size_of::<idt_gate>(), 16);
        assert_eq!(gate.handler(), 0x1234_5678_9abc_def0);
        assert_eq!(gate.selector, 0x08);
        assert_eq!(gate.interrupt_stack, 2);
        assert_eq!(gate.attributes, interrupt_gate_attributes);
    }

    #[test]
    fn user_interrupt_gate_is_present_at_dpl_three() {
        let gate = idt_gate::with_attributes(0x1234, 0x08, 0, 0xee);

        assert_eq!(gate.attributes & 0x80, 0x80);
        assert_eq!((gate.attributes >> 5) & 0x03, 3);
        assert_eq!(gate.attributes & 0x0f, 0x0e);
    }

    #[test]
    fn assembly_frame_prefix_matches_the_rust_layout() {
        assert_eq!(mem::size_of::<exception_frame>(), 20 * 8);
        assert_eq!(mem::offset_of!(exception_frame, vector), 15 * 8);
        assert_eq!(
            mem::offset_of!(exception_frame, instruction_pointer),
            17 * 8
        );
    }

    #[test]
    fn page_fault_error_code_is_decoded_without_losing_bits() {
        let cause = page_fault_cause::decode(0x806f);

        assert!(cause.protection_violation);
        assert!(cause.write);
        assert!(cause.user);
        assert!(cause.reserved_bit);
        assert!(!cause.instruction_fetch);
        assert!(cause.protection_key);
        assert!(cause.shadow_stack);
        assert!(cause.enclave);
    }

    #[test]
    fn expected_fault_requires_the_exact_vector_address_and_selector() {
        let expected = expected_fault {
            vector: invalid_opcode_vector,
            instruction_pointer: 0x1234,
            code_segment: 0x08,
        };

        assert!(expected_fault_matches(test_snapshot(6, 0x1234), expected));
        assert!(!expected_fault_matches(test_snapshot(13, 0x1234), expected));
        assert!(!expected_fault_matches(test_snapshot(6, 0x1235), expected));
        let mut user_fault = test_snapshot(6, 0x1234);
        user_fault.code_segment = 0x1b;
        assert!(!expected_fault_matches(user_fault, expected));
    }

    #[test]
    fn vector_names_are_static_and_total() {
        assert_eq!(exception_name(2), "non_maskable_interrupt");
        assert_eq!(exception_name(14), "page_fault");
        assert_eq!(exception_name(31), "reserved");
        assert_eq!(exception_name(255), "unknown");
    }
}
