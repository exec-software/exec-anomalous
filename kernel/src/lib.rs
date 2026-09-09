#![allow(non_camel_case_types, non_upper_case_globals)]
#![no_std]

mod arch;
mod boot_omen;
mod console;
mod input;
mod shell;

use anomalous_abi::{abi_major, abi_minor};
use boot_omen::boot_omen as boot_omen_record;
use core::fmt::Write;
#[cfg(not(test))]
use core::panic::PanicInfo;
use core::ptr;

// Make the automated smoke image cross stage 2's 32 KiB disk-read boundary so
// every CI boot exercises multi-chunk kernel loading. Normal images omit it.
#[cfg(feature = "smoke_test")]
#[used]
#[unsafe(link_section = ".rodata.loader_chunk_probe")]
static loader_chunk_probe: [u8; 40 * 1024] = [0xa5; 40 * 1024];

#[unsafe(no_mangle)]
/// Enter the Rust kernel using the handoff created by Threshold.
///
/// # Safety
///
/// `omen_address` must point to a live, naturally aligned `boot_omen_record`
/// owned by the boot loader. The pointed-to record and referenced buffers must
/// remain readable until the kernel establishes its own memory manager.
pub unsafe extern "C" fn kernel_main(omen_address: *const boot_omen_record) -> ! {
    let mut serial = console::serial_port::com1();
    serial.initialize();

    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}}"#
    );

    let fault_path = arch::initialize_fault_path();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":{},"tss":true,"double_fault_ist":{},"nmi_ist":{},"nmi_masked":{}}}"#,
        fault_path.vector_count,
        fault_path.double_fault_ist,
        fault_path.nmi_ist,
        fault_path.nmi_masked
    );

    if omen_address.is_null() {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"boot.omen.invalid","level":"fatal","reason":"null"}}"#
        );
        arch::qemu_exit_failure();
        arch::halt_forever();
    }

    // SAFETY: Threshold passes a naturally aligned pointer to its statically
    // allocated handoff record and transfers read-only ownership to the kernel.
    let omen = unsafe { ptr::read(omen_address) };
    if !omen.is_valid() {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"boot.omen.invalid","level":"fatal","reason":"schema"}}"#
        );
        arch::qemu_exit_failure();
        arch::halt_forever();
    }

    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.omen.accepted","level":"info","version":{},"boot_drive":{}}}"#,
        omen.version, omen.boot_drive
    );

    let memory = omen.memory_summary();
    if memory.region_count == 0 || memory.usable_bytes == 0 {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"boot.memory.invalid","level":"fatal","reason":"no_usable_regions"}}"#
        );
        arch::qemu_exit_failure();
        arch::halt_forever();
    }
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.memory.map","level":"info","regions":{},"usable_bytes":{}}}"#,
        memory.region_count, memory.usable_bytes
    );

    let framebuffer = omen.framebuffer();
    let framebuffer_available = if let Some(framebuffer) = framebuffer {
        // SAFETY: Threshold's VBE handoff describes a unique physical aperture,
        // and the bootstrap identity maps the first four GiB.
        unsafe { console::draw_boot_surface(framebuffer) };
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"boot.display.ready","level":"info","width":{},"height":{},"pitch":{},"bpp":{}}}"#,
            framebuffer.width, framebuffer.height, framebuffer.pitch, framebuffer.bits_per_pixel
        );
        true
    } else {
        console::draw_text_fallback();
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"boot.display.fallback","level":"warn","mode":"vga_text"}}"#
        );
        false
    };

    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.ready","level":"info","control_abi":"{abi_major}.{abi_minor}","framebuffer":{framebuffer_available}}}"#
    );

    #[cfg(feature = "fault_test")]
    arch::run_fault_test();
    #[cfg(feature = "circle_test")]
    arch::run_circle_test();

    // QEMU terminates here for smoke images. In normal images this is a no-op,
    // and the same built kernel continues into the interactive environment.
    arch::qemu_exit_success();
    let screen = if let Some(framebuffer) = framebuffer {
        // SAFETY: Boot drawing has released its temporary canvas, leaving the
        // validated framebuffer uniquely owned by this console.
        unsafe { console::screen_console::with_framebuffer(framebuffer) }
    } else {
        console::screen_console::with_vga_text()
    };
    shell::run(screen, &mut serial)
}

#[panic_handler]
#[cfg(not(test))]
fn panic(info: &PanicInfo<'_>) -> ! {
    let mut serial = console::serial_port::com1();
    serial.initialize();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.panic","level":"fatal"}}"#
    );
    let _ = writeln!(serial, "panic detail: {info}");
    arch::qemu_exit_failure();
    arch::halt_forever()
}
