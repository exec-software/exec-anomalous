#![allow(non_camel_case_types, non_upper_case_globals)]
#![no_std]

mod arch;
mod boot_omen;
mod console;
mod input;
mod memory;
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
/// remain readable until the kernel establishes its own memory manager. Any
/// advertised framebuffer must name its complete writable aperture, and the
/// loader must transfer exclusive software write access for the kernel's use.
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
        console::draw_memory_failure();
        arch::qemu_exit_failure();
        arch::halt_forever();
    }

    // SAFETY: Threshold passes a naturally aligned pointer to its statically
    // allocated handoff record and transfers read-only ownership to the kernel.
    let omen = unsafe { ptr::read(omen_address) };
    if !omen.has_valid_header() {
        reject_memory(&mut serial, "handoff_schema", None);
    }
    let framebuffer = match omen.framebuffer() {
        Ok(framebuffer) => framebuffer,
        Err(error) => reject_memory(&mut serial, error.reason(), None),
    };
    let diagnostic_framebuffer =
        framebuffer.filter(|framebuffer| memory::framebuffer_is_safe_for_diagnostics(*framebuffer));
    if !omen.is_valid() {
        reject_memory(&mut serial, "handoff_schema", diagnostic_framebuffer);
    }

    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.omen.accepted","level":"info","version":{},"boot_drive":{}}}"#,
        omen.version, omen.boot_drive
    );

    // SAFETY: The validated Threshold handoff owns the bounded descriptor table
    // until this one-time copy completes, and the bootstrap identity map keeps
    // it readable throughout the copy.
    let memory_map = match unsafe { omen.memory_map() } {
        Ok(memory_map) => memory_map,
        Err(error) => reject_memory(&mut serial, error.reason(), diagnostic_framebuffer),
    };
    if !arch::initialize_memory_protections() {
        reject_memory(
            &mut serial,
            "paging_protection_unavailable",
            diagnostic_framebuffer,
        );
    }
    let memory = match memory::initialize(memory_map.regions(), framebuffer) {
        Ok(memory) => memory,
        Err(error) => reject_memory(&mut serial, error.reason(), diagnostic_framebuffer),
    };
    let usable_bytes = memory.accounting.free as u64 * memory.frame_size;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.memory.map","level":"info","regions":{},"usable_bytes":{}}}"#,
        memory.region_count, usable_bytes
    );
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":{},"address_limit":{},"total_frames":{},"free_frames":{},"unavailable_frames":{},"data_owned_frames":{},"table_owned_frames":{}}}"#,
        memory.frame_size,
        memory.address_limit,
        memory.total_frames,
        memory.accounting.free,
        memory.accounting.unavailable,
        memory.accounting.data_owned,
        memory.accounting.table_owned
    );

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
    #[cfg(all(feature = "memory_test", not(test)))]
    arch::run_memory_test();

    // QEMU terminates here for smoke images. In normal images this is a no-op,
    // and the same built kernel enters the interactive environment.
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

fn reject_memory(
    serial: &mut console::serial_port,
    reason: &str,
    framebuffer: Option<boot_omen::framebuffer_info>,
) -> ! {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.memory.invalid","level":"fatal","reason":"{reason}"}}"#
    );
    if let Some(framebuffer) = framebuffer {
        // SAFETY: The handoff parser validated the complete pixel layout, and
        // the diagnostic layout check proved the aperture disjoint from low
        // and linked kernel memory before allocator publication.
        unsafe { console::draw_memory_failure_surface(framebuffer) };
    } else {
        console::draw_memory_failure();
    }
    arch::qemu_exit_failure();
    arch::halt_forever()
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
