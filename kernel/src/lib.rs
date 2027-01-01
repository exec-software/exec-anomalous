#![allow(non_camel_case_types, non_upper_case_globals)]
// The semantic-surface presentation terminal proof has deliberate highest
// precedence in combined-feature lint builds, followed by the transport proof.
// Dispatcher/workspace checks also retain dormant workspace helpers for type
// checking while selecting the dispatcher. Single-feature checks remain strict.
#![cfg_attr(
    all(
        any(
            feature = "input_wait_test",
            feature = "display_vessel_test",
            feature = "supervised_renderer_test",
            feature = "semantic_surface_transport_test",
            feature = "semantic_surface_presentation_test",
            all(feature = "dispatcher_test", feature = "workspace_dev")
        ),
        not(test)
    ),
    allow(dead_code)
)]
#![cfg_attr(
    all(
        any(
            feature = "display_vessel_test",
            feature = "supervised_renderer_test",
            feature = "semantic_surface_transport_test",
            feature = "semantic_surface_presentation_test",
            all(feature = "dispatcher_test", feature = "workspace_dev")
        ),
        not(test)
    ),
    allow(unused_imports)
)]
#![no_std]

mod act;
#[cfg(any(
    test,
    feature = "native_application_test",
    feature = "mixed_workspace_test"
))]
mod application_channel;
mod arch;
mod boot_omen;
mod circle;
mod connect;
mod console;
#[cfg(feature = "desktop_dev")]
mod desktop_dev;
#[cfg(any(
    test,
    feature = "workspace_dev",
    all(
        feature = "display_vessel_test",
        not(feature = "supervised_renderer_test"),
        not(feature = "semantic_surface_transport_test")
    ),
    all(
        feature = "supervised_renderer_test",
        not(feature = "semantic_surface_transport_test")
    ),
    feature = "semantic_surface_presentation_test",
    feature = "native_application_test"
))]
mod display;
mod event;
mod grant;
mod identity;
mod input;
#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
mod interrupt_test;
mod ipc;
mod link_service;
mod memory;
mod object_liveness;
mod rite;
mod scheduler;
#[cfg(any(test, feature = "semantic_surface_transport_test"))]
mod semantic_surface;
#[cfg(any(test, feature = "input_wait_test"))]
mod session_input;
mod settings_slots;
mod shell;
mod sigil;
mod stored_settings;
mod supervision;
mod task;
mod time;

use anomalous_abi::{abi_major, abi_minor};
use boot_omen::boot_omen as boot_omen_record;
use core::fmt::Write;
#[cfg(not(test))]
use core::panic::PanicInfo;
use core::ptr;

// Make the automated smoke image cross stage 2's 32 KiB disk-read boundary.
// The full Linux loader and the native renderer baseline each cross it
// with their embedded workload alone. Keep the synthetic probe for the
// smaller images, including the controlled source-mapping proofs.
#[cfg(all(
    feature = "smoke_test",
    not(feature = "native_renderer_baseline_test"),
    any(
        not(feature = "linux_loader_entry_test"),
        feature = "source_mapping_execute_test"
    )
))]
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
pub unsafe extern "C" fn kernel_main(
    omen_address: *const boot_omen_record,
    #[cfg(feature = "workspace_display_probe")] _timing_low: u64,
    #[cfg(feature = "workspace_display_probe")] _timing_high: u64,
    #[cfg(feature = "workspace_display_probe")] _timing_tag: u64,
) -> ! {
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
    if !omen.is_valid() {
        reject_memory(&mut serial, "handoff_schema", None);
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
        Err(error) => reject_memory(&mut serial, error.reason(), None),
    };
    // Never paint a failure message through an aperture that the copied map
    // identifies as RAM, even when the allocator could reserve those pages.
    let diagnostic_framebuffer = framebuffer
        .filter(|info| memory::framebuffer_is_safe_for_diagnostics(memory_map.regions(), *info));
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

    // ADR 0417. Exercise only the in-memory endpoint on this BSP before
    // interrupt delivery. No device or mapping is borrowed from the host.
    #[cfg(all(feature = "radeon_owner_test", target_os = "none"))]
    arch::report_radeon_owner(&mut serial);

    // Bringing the network device up runs here rather than earlier because
    // installing a queue needs frames, and the allocator has only just been
    // published. Interrupts are still masked and this is still the only
    // processor: ordinary IRQ initialization has not begun, so the device
    // cannot interrupt anything it is about to be allowed to write to.
    //
    // Behind no feature of its own. A kernel with a network device on its bus
    // brings it up; one without reports that there was none. Nothing
    // downstream of here uses it yet, which is why what it reports is one line
    // and not a transcript -- but the device is opened by the kernel proper,
    // with the kernel's own memory, and that is the thing the probe could
    // never say.
    //
    // Stood down when the probe is built, because the probe brings the same
    // device up itself. Two drivers for one device is not something this
    // kernel can do: the second would reset a device the first had running,
    // and the frames the first took are never released.
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    {
        let network = arch::open_network_device();
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device","level":"info","opened":{},"refusal":"{}","mac":"{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}","buffers":{},"kept":{}}}"#,
            network.opened,
            network.refusal,
            network.mac[0],
            network.mac[1],
            network.mac[2],
            network.mac[3],
            network.mac[4],
            network.mac[5],
            network.buffers,
            network.kept
        );

        // Spoken to from here, which is not where it was opened. That is the
        // whole of what this reports: a device that was opened and dropped
        // reads the same as one that was kept, until somebody reaches for it.
        if network.kept {
            let spoken = arch::speak_to_network_device();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.speech","level":"info","borrowed":{},"refusal":"{}","sent":{},"sends":{},"received":{},"waited":{},"sent_again":{},"bytes":{},"polls":{},"learned":"{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}","answered":{}}}"#,
                spoken.borrowed,
                spoken.refusal,
                spoken.sent,
                spoken.sends,
                spoken.received,
                spoken.waited,
                spoken.sent_again,
                spoken.bytes,
                spoken.polls,
                spoken.learned[0],
                spoken.learned[1],
                spoken.learned[2],
                spoken.learned[3],
                spoken.learned[4],
                spoken.learned[5],
                spoken.answered
            );

            // Before anything is sent, ask the segment for an address. Every
            // protocol address in this kernel used to be a constant nobody
            // granted.
            let address = arch::ask_for_an_address();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.address","level":"info","held_before":{},"discovered":{},"discover_refusal":"{}","offered":"{}.{}.{}.{}","offer_refusal":"{}","claimed":{},"claim_refusal":"{}","granted":"{}.{}.{}.{}","granted_by":"{}.{}.{}.{}","lease_seconds":{},"lease_named":{},"held_after":{},"polls":{}}}"#,
                address.held_before,
                address.discovered,
                address.discover_refusal,
                address.offered[0],
                address.offered[1],
                address.offered[2],
                address.offered[3],
                address.offer_refusal,
                address.claimed,
                address.claim_refusal,
                address.granted[0],
                address.granted[1],
                address.granted[2],
                address.granted[3],
                address.granted_by[0],
                address.granted_by[1],
                address.granted_by[2],
                address.granted_by[3],
                address.lease_seconds,
                address.lease_named,
                address.held_after,
                address.polls
            );

            // Then send to that host by its protocol address alone, with no
            // hardware address named anywhere in the call.
            let addressed = arch::send_to_network_neighbour();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.addressed","level":"info","unknown_refusal":"{}","sent":{},"sent_bytes":{},"sent_refusal":"{}","asked_after_refusal":"{}.{}.{}.{}","answered":{},"answered_fiction":{}}}"#,
                addressed.unknown_refusal,
                addressed.sent,
                addressed.sent_bytes,
                addressed.sent_refusal,
                addressed.asked_after_refusal[0],
                addressed.asked_after_refusal[1],
                addressed.asked_after_refusal[2],
                addressed.asked_after_refusal[3],
                addressed.answered,
                addressed.answered_fiction
            );

            // And ask how it could be made to interrupt, if anything listened.
            let how = arch::ask_how_the_device_interrupts();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.interrupts","level":"info","found":{},"pin":{},"line":{},"pin_disabled":{},"pin_asserted":{},"message_signalled":{},"message_signalled_extended":{},"wired":{},"possible":{}}}"#,
                how.found,
                how.pin,
                how.line,
                how.pin_disabled,
                how.pin_asserted,
                how.message_signalled,
                how.message_signalled_extended,
                how.wired,
                how.possible
            );

            // And ask whether the device has been signalling all along.
            let signals = arch::ask_what_the_device_signals();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.signals","level":"info","described":{},"before":{},"before_read":{},"after":{},"after_read":{},"again":{},"frames":{},"pin_asserted_afterwards":{},"pin_checked_afterwards":{}}}"#,
                signals.described,
                signals.before,
                signals.before_read,
                signals.after,
                signals.after_read,
                signals.again,
                signals.frames,
                signals.pin_asserted_afterwards,
                signals.pin_checked_afterwards
            );

            // And finally, the first receive that does not know what it is
            // waiting for: whatever arrives goes to whoever registered for it.
            // The rules first. An empty policy refuses everything, which is
            // the right default and the wrong behaviour: with no rules this
            // host answers nothing and cannot renew its own lease.
            let policy = arch::set_the_opening_policy();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.policy","level":"info","readable":{},"rules_asked_for":{},"rules_held":{},"default_refuses":{}}}"#,
                policy.readable, policy.rules_asked_for, policy.rules_held, policy.default_refuses
            );
            // And the rules themselves, not only how many. A count says a
            // policy was set; it does not say WHICH, and the opening policy is
            // the one thing here nobody chose at a prompt.
            {
                let mut held = [arch::firewall_rule {
                    allows: false,
                    protocol: None,
                    to_port: None,
                    from: None,
                }; arch::firewall_room()];
                let counted = arch::firewall_rules(&mut held);
                shell::report_the_rules(&mut serial, "opening", &held[..counted]);
            }

            let delivered = arch::deliver_what_arrives();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.delivery","level":"info","registered":{},"duplicate_refusal":"{}","read":{},"delivered":{},"unclaimed":{},"not_for_us":{},"unreadable":{},"resolution_seen":{},"questions_asked":{},"questions_unasked":{},"why_unasked":"{}","resolution_questions":{},"question_put_to_us":{},"resolution_answers":{},"resolution_answers_refused":{},"resolution_answers_declined":{},"echo_questions":{},"ping_put_to_us":{},"echo_answers":{},"echo_answers_refused":{},"echo_answers_declined":{},"held_for_a_stranger":{},"waiting_now":{},"answer_put_to_us":{},"waited_for_an_address":{},"sent_after_waiting":{},"unsent_after_waiting":{},"internet_seen":{},"handler_reached_device":{}}}"#,
                delivered.registered,
                delivered.duplicate_refusal,
                delivered.read,
                delivered.delivered,
                delivered.unclaimed,
                delivered.not_for_us,
                delivered.unreadable,
                delivered.resolution_seen,
                delivered.questions_asked,
                delivered.questions_unasked,
                delivered.why_unasked,
                delivered.resolution_questions,
                delivered.question_put_to_us,
                delivered.resolution_answers,
                delivered.resolution_answers_refused,
                delivered.resolution_answers_declined,
                delivered.echo_questions,
                delivered.ping_put_to_us,
                delivered.echo_answers,
                delivered.echo_answers_refused,
                delivered.echo_answers_declined,
                delivered.held_for_a_stranger,
                delivered.waiting_now,
                delivered.answer_put_to_us,
                delivered.waited_for_an_address,
                delivered.sent_after_waiting,
                delivered.unsent_after_waiting,
                delivered.internet_seen,
                delivered.handler_reached_device
            );

            // And then, with the speech finished and nothing borrowed, ask
            // the kernel what it still knows. No device, no frame: an address
            // that comes back here is one the kernel kept.
            let recalled = arch::recall_network_neighbour([10, 0, 2, 2]);
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.network_device.recall","level":"info","borrowed":{},"refusal":"{}","known":{},"recalled":"{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}","found":{},"unsolicited_refusal":"{}"}}"#,
                recalled.borrowed,
                recalled.refusal,
                recalled.known,
                recalled.recalled[0],
                recalled.recalled[1],
                recalled.recalled[2],
                recalled.recalled[3],
                recalled.recalled[4],
                recalled.recalled[5],
                recalled.found,
                recalled.unsolicited_refusal
            );
        }
    }

    // The probe, in its own build, brings the device up itself and reports
    // every step of it.
    #[cfg(all(feature = "virtio_network_probe", not(test)))]
    {
        let report = arch::probe_virtio_network();
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.function","level":"info","found":{},"refusal":"{}","refused_structure":"{}","address":{},"common_base":{},"common_length":{},"notify_base":{},"notify_length":{},"notify_multiplier":{},"decode_enabled_here":{},"handshake_refusal":"{}","agreed_features":{},"status":{},"bus_master_on":{},"queue_size":{},"queue_total_length":{}}}"#,
            report.found,
            report.refusal,
            report.refused_structure,
            report.address,
            report.common_base,
            report.common_length,
            report.notify_base,
            report.notify_length,
            report.notify_multiplier,
            report.decode_enabled_here,
            report.handshake_refusal,
            report.agreed_features,
            report.status,
            report.bus_master_on,
            report.queue_size,
            report.queue_total_length
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.queue","level":"info","install_refusal":"{}","queue_frames":{},"descriptor_address":{},"available_address":{},"used_address":{},"queue_enabled":{},"bus_master_granted":{},"bus_master_on":{}}}"#,
            report.install_refusal,
            report.queue_frames,
            report.descriptor_address,
            report.available_address,
            report.used_address,
            report.queue_enabled,
            report.bus_master_granted,
            report.bus_master_on
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.buffers","level":"info","offer_refusal":"{}","buffers_offered":{},"buffer_frames":{},"first_buffer_address":{},"buffer_length":{},"available_index":{},"driver_ok":false}}"#,
            report.offer_refusal,
            report.buffers_offered,
            report.buffer_frames,
            report.first_buffer_address,
            report.buffer_length,
            report.available_index
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.ready","level":"info","ready_refusal":"{}","driver_ok":{},"status":{},"notify_offset":{},"notify_written_at":{},"queue_announced":{},"used_index":{},"first_buffer_clear":{},"status_after_notify":{},"device_rejected_queue":{}}}"#,
            report.ready_refusal,
            report.driver_ok,
            report.ready_status,
            report.notify_offset,
            report.notify_written_at,
            report.queue_announced,
            report.used_index,
            report.first_buffer_clear,
            report.status_after_notify,
            report.device_rejected_queue
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.transmit","level":"info","transmit_refusal":"{}","mac_known":{},"mac":"{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}","transmit_queue_size":{},"transmit_queue_enabled":{},"transmit_descriptor_address":{},"transmit_used_address":{},"frame_address":{},"frame_length":{},"transmit_notify_offset":{},"transmit_notify_written_at":{},"transmit_used_index":{},"transmit_completed":{},"transmit_descriptor_returned":{},"transmit_bytes_written":{},"transmit_used_refusal":"{}","transmit_polls":{},"receive_completed":{},"receive_descriptor":{},"receive_written":{},"receive_used_refusal":"{}","receive_addressed_to_us":{},"receive_ethertype":{},"receive_arp_operation":{},"exchanges_wanted":{},"exchanges_completed":{},"replies_received":{},"buffers_in_use":{},"descriptors_reused":{}}}"#,
            report.transmit_refusal,
            report.mac_known,
            report.mac[0],
            report.mac[1],
            report.mac[2],
            report.mac[3],
            report.mac[4],
            report.mac[5],
            report.transmit_queue_size,
            report.transmit_queue_enabled,
            report.transmit_descriptor_address,
            report.transmit_used_address,
            report.frame_address,
            report.frame_length,
            report.transmit_notify_offset,
            report.transmit_notify_written_at,
            report.transmit_used_index,
            report.transmit_completed,
            report.transmit_descriptor_returned,
            report.transmit_bytes_written,
            report.transmit_used_refusal,
            report.transmit_polls,
            report.receive_completed,
            report.receive_descriptor,
            report.receive_written,
            report.receive_used_refusal,
            report.receive_addressed_to_us,
            report.receive_ethertype,
            report.receive_arp_operation,
            report.exchanges_wanted,
            report.exchanges_completed,
            report.replies_received,
            report.buffers_in_use,
            report.descriptors_reused
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.echo","level":"info","echo_refusal":"{}","gateway_known":{},"gateway":"{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}","echo_sent":{},"echo_answered":{},"echo_identifier":{},"echo_sequence":{},"echo_payload_intact":{},"echo_bytes_returned":{},"echo_polls":{}}}"#,
            report.echo_refusal,
            report.gateway_known,
            report.gateway[0],
            report.gateway[1],
            report.gateway[2],
            report.gateway[3],
            report.gateway[4],
            report.gateway[5],
            report.echo_sent,
            report.echo_answered,
            report.echo_identifier,
            report.echo_sequence,
            report.echo_payload_intact,
            report.echo_bytes_returned,
            report.echo_polls
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.address","level":"info","address_refusal":"{}","address_asked":{},"address_offered":{},"address":"{}.{}.{}.{}","address_transaction":{},"address_polls":{},"address_server":"{}.{}.{}.{}","address_server_named":{},"address_claimed":{},"address_acknowledged":{},"echo_from_granted":{}}}"#,
            report.address_refusal,
            report.address_asked,
            report.address_offered,
            report.internet_address[0],
            report.internet_address[1],
            report.internet_address[2],
            report.internet_address[3],
            report.address_transaction,
            report.address_polls,
            report.address_server[0],
            report.address_server[1],
            report.address_server[2],
            report.address_server[3],
            report.address_server_named,
            report.address_claimed,
            report.address_acknowledged,
            report.echo_from_granted
        );
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.virtio_network_probe.file","level":"info","file_refusal":"{}","file_asked":{},"file_complete":{},"file_bytes":{},"file_blocks":{},"file_sum":{},"file_port":{},"file_polls":{}}}"#,
            report.file_refusal,
            report.file_asked,
            report.file_complete,
            report.file_bytes,
            report.file_blocks,
            report.file_sum,
            report.file_port,
            report.file_polls
        );
    }

    // SAFETY: Memory initialization accepted the optional diagnostic aperture,
    // IF remains clear, NMI remains masked, and this is the only BSP. The
    // retained value is inert metadata until a terminal interrupt failure.
    unsafe { console::register_interrupt_failure_surface(diagnostic_framebuffer) };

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

    #[cfg(all(
        feature = "display_vessel_test",
        not(feature = "supervised_renderer_test"),
        not(feature = "semantic_surface_transport_test"),
        not(test)
    ))]
    match framebuffer {
        Some(framebuffer) => arch::run_display_vessel_test(framebuffer),
        None => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.display_vessel_test.failed","level":"fatal","reason":"framebuffer_unavailable"}}"#
            );
            arch::qemu_exit_failure();
            arch::halt_forever();
        }
    }

    #[cfg(any(
        all(
            feature = "supervised_renderer_test",
            not(feature = "semantic_surface_transport_test")
        ),
        feature = "semantic_surface_transport_test",
        not(feature = "display_vessel_test"),
        test
    ))]
    {
        #[cfg(all(
            feature = "fault_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test")
        ))]
        arch::run_fault_test();
        #[cfg(all(
            feature = "circle_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test")
        ))]
        arch::run_circle_test();
        #[cfg(all(
            feature = "control_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        arch::run_control_test();
        #[cfg(all(
            feature = "rite_test",
            not(feature = "ny_vessel_test"),
            not(feature = "shell_vessel_test"),
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        {
            let screen = if let Some(framebuffer) = framebuffer {
                // SAFETY: Boot drawing released its temporary canvas, and this
                // terminal feature takes the only live screen ownership.
                unsafe { console::screen_console::with_framebuffer(framebuffer) }
            } else {
                console::screen_console::with_vga_text()
            };
            arch::run_rite_test(screen);
        }
        #[cfg(all(feature = "ny_vessel_test", not(test)))]
        {
            let screen = if let Some(framebuffer) = framebuffer {
                // SAFETY: Boot drawing released its temporary canvas, and this
                // terminal feature takes the only live screen ownership.
                unsafe { console::screen_console::with_framebuffer(framebuffer) }
            } else {
                console::screen_console::with_vga_text()
            };
            arch::run_ny_vessel_test(screen);
        }
        #[cfg(all(
            feature = "memory_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        arch::run_memory_test();

        #[cfg(all(feature = "desktop_dev", not(test)))]
        let desktop = if desktop_dev::selected() {
            let framebuffer = framebuffer
                .unwrap_or_else(|| desktop_dev::fail(&mut serial, "framebuffer_unavailable"));
            arch::run_bootstrap_presentation(framebuffer);
            // SAFETY: The returning native path has destroyed every task and
            // framebuffer writer; ordinary IRQ initialization has not begun.
            Some(
                unsafe { desktop_dev::desktop_frame::capture(framebuffer) }
                    .unwrap_or_else(|reason| desktop_dev::fail(&mut serial, reason)),
            )
        } else {
            None
        };

        let interrupts = match arch::initialize_external_interrupts() {
            Ok(interrupts) => interrupts,
            Err(error) => reject_interrupts(&mut serial, error.reason(), diagnostic_framebuffer),
        };
        if !arch::enable_external_interrupts() || !arch::external_interrupts_enabled() {
            reject_interrupts(&mut serial, "enablement_failed", diagnostic_framebuffer);
        }
        // Interrupts are live. Only now can the network line be unmasked: the
        // device's pin is already asserted, so it arrives at once, and an
        // unhandled vector is a triple fault rather than a wrong number. The
        // device itself was brought up hundreds of lines earlier, so nothing
        // about the order above had to change to make room for this.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let armed = arch::arm_the_device_interrupt();
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device.armed","level":"info","published":{},"line":{},"unmasked":{},"serviced":{},"unreadable":{},"last_signal":{},"pin_asserted":{},"still_unmasked":{}}}"#,
            armed.published,
            armed.line,
            armed.unmasked,
            armed.serviced,
            armed.unreadable,
            armed.last_signal,
            armed.pin_asserted,
            armed.still_unmasked
        );

        // Ask the segment a question it will answer. The question sent for a
        // held packet goes to an address nothing here holds, so it proves a
        // frame left and nothing about whether it is a question anybody can
        // read. An answer coming back is the only evidence of that.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let question = arch::ask_the_segment_and_listen();
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device.question","level":"info","asked":{},"why_unasked":"{}","frames":{},"answered":{},"holder_matches_what_we_knew":{},"polls":{}}}"#,
            question.asked,
            question.why_unasked,
            question.frames,
            question.answered,
            question.holder_matches_what_we_knew,
            question.polls
        );

        // And whether a clock is running out here, with interrupts on. Two
        // things are owed one: a lease never renewed and a held packet that
        // never expires.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let clock = arch::ask_whether_a_clock_is_running();
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":{},"refused_before_arming":{},"refusals":{},"grants":{},"before":{},"after":{},"advanced":{},"reads":{},"ticks_a_second":{}}}"#,
            clock.reading_available,
            clock.refused_before_arming,
            clock.refusals,
            clock.grants,
            clock.before,
            clock.after,
            clock.advanced,
            clock.reads,
            clock.ticks_a_second
        );

        // And the first use of that clock: give up on packets that waited past
        // answering. The stranger run above leaves some waiting, and until now
        // nothing ever took them back.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let expiry = arch::give_up_on_what_waited_too_long();
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":{},"held_with_a_time":{},"waiting_before":{},"unknown_time_before":{},"longest_wait_before":{},"swept_early":{},"waited_ticks":{},"reads":{},"swept":{},"waiting_after":{},"longest_wait_after":{},"waits_for":{}}}"#,
            expiry.reading_available,
            expiry.held_with_a_time,
            expiry.waiting_before,
            expiry.unknown_time_before,
            expiry.longest_wait_before,
            expiry.swept_early,
            expiry.waited_ticks,
            expiry.reads,
            expiry.swept,
            expiry.waiting_after,
            expiry.longest_wait_after,
            expiry.waits_for
        );

        // And the last thing the clock was built for: ask the server to let
        // this host keep its address. The moment itself is hours away and no
        // run here reaches it -- what this shows is that the message sent at
        // that moment is one the server accepts, which is the half that could
        // silently be wrong.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let renewal = arch::ask_to_keep_the_address();
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":{},"lease_named":{},"moment_is_known":{},"moment":{},"asked":{},"to_a_known_server":{},"refusal":"{}","acknowledged":{},"granted_again_for":{},"polls":{},"renewals":{}}}"#,
            renewal.lease_seconds,
            renewal.lease_named,
            renewal.moment_is_known,
            renewal.moment,
            renewal.asked,
            renewal.to_a_known_server,
            renewal.refusal,
            renewal.acknowledged,
            renewal.granted_again_for,
            renewal.polls,
            renewal.renewals
        );

        let input_available = interrupts.input_status.available();
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":{},"vector_count":{},"pit_input_hz":{},"pit_divisor":{},"timebase_generation":{},"initial_master_mask":{},"initial_slave_mask":{},"master_mask":{},"slave_mask":{},"input_available":{input_available},"input_source_generation":{},"input_queue_capacity":{},"nmi_masked":{},"if_enabled":true}}"#,
            interrupts.vector_base,
            interrupts.vector_count,
            interrupts.pit_input_hz,
            interrupts.pit_divisor,
            time::boot_timebase_generation,
            interrupts.initial_master_mask,
            interrupts.initial_slave_mask,
            interrupts.master_mask,
            interrupts.slave_mask,
            input::ps2_source_generation,
            interrupts.input_queue_capacity,
            interrupts.nmi_masked
        );
        if !input_available {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.input.unavailable","level":"warn","source":"physical_keyboard","reason":"{}","timer_available":true}}"#,
                interrupts.input_status.reason()
            );
        }

        #[cfg(all(
            feature = "workspace_dev",
            not(feature = "dispatcher_test"),
            not(test),
            not(any(
                feature = "fault_test",
                feature = "circle_test",
                feature = "control_test",
                feature = "rite_test",
                feature = "memory_test",
                feature = "interrupt_test",
                feature = "supervision_test",
                feature = "shell_vessel_test",
                feature = "input_wait_test",
                feature = "display_vessel_test",
                feature = "supervised_renderer_test",
                feature = "semantic_surface_transport_test",
                feature = "semantic_surface_presentation_test",
                feature = "desktop_dev"
            ))
        ))]
        {
            // Keep this development branch terminal even when its required
            // hardware is unavailable; scheduler_test supplies entry helpers
            // and must not accidentally become the fallback environment.
            fn enter_workspace_or_shell(
                framebuffer: Option<boot_omen::framebuffer_info>,
                input_available: bool,
                serial: &mut console::serial_port,
                timing: [u64; 2],
            ) {
                if let Some(framebuffer) = framebuffer.filter(|_| input_available) {
                    arch::run_workspace(framebuffer, timing);
                }
                let screen = if let Some(framebuffer) = framebuffer {
                    // SAFETY: No workspace presenter was constructed, and boot
                    // drawing released the aperture before this console.
                    unsafe { console::screen_console::with_framebuffer(framebuffer) }
                } else {
                    console::screen_console::with_vga_text()
                };
                shell::run(screen, serial, input_available)
            }
            // The opt-in Threshold supplies two redacted scalars. A different
            // boot path or an unsuccessful DDC read carries no timing.
            #[cfg(feature = "workspace_display_probe")]
            let timing = if _timing_tag == 0x3143_4444 {
                [_timing_low, _timing_high]
            } else {
                [0; 2]
            };
            #[cfg(not(feature = "workspace_display_probe"))]
            let timing = [0; 2];
            enter_workspace_or_shell(framebuffer, input_available, &mut serial, timing);
        }

        #[cfg(all(feature = "desktop_dev", not(test)))]
        if let Some(desktop) = desktop {
            desktop.run(&mut serial, input_available);
        }

        #[cfg(all(
            feature = "semantic_surface_transport_test",
            not(feature = "semantic_surface_presentation_test"),
            not(test)
        ))]
        arch::run_semantic_surface_transport_test();

        #[cfg(all(feature = "semantic_surface_presentation_test", not(test)))]
        match framebuffer {
            Some(framebuffer) => arch::run_semantic_surface_presentation_test(framebuffer),
            None => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.semantic_surface_presentation_test.failed","level":"fatal","reason":"framebuffer_unavailable"}}"#
                );
                arch::disable_external_interrupts();
                arch::qemu_exit_failure();
                arch::halt_forever();
            }
        }

        #[cfg(all(
            feature = "supervised_renderer_test",
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        match framebuffer {
            Some(framebuffer) => arch::run_supervised_renderer_test(framebuffer),
            None => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.supervised_renderer_test.failed","level":"fatal","reason":"framebuffer_unavailable"}}"#
                );
                arch::disable_external_interrupts();
                arch::qemu_exit_failure();
                arch::halt_forever();
            }
        }

        #[cfg(all(
            feature = "dispatcher_test",
            not(test),
            not(any(
                feature = "fault_test",
                feature = "circle_test",
                feature = "control_test",
                feature = "rite_test",
                feature = "memory_test",
                feature = "interrupt_test",
                feature = "supervision_test",
                feature = "shell_vessel_test",
                feature = "input_wait_test",
                feature = "display_vessel_test",
                feature = "supervised_renderer_test",
                feature = "semantic_surface_transport_test",
                feature = "semantic_surface_presentation_test",
                feature = "desktop_dev"
            ))
        ))]
        arch::run_dispatcher_test();

        #[cfg(all(
            feature = "scheduler_test",
            not(feature = "dispatcher_test"),
            not(feature = "supervision_test"),
            not(feature = "shell_vessel_test"),
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        arch::run_scheduler_test();
        #[cfg(all(
            feature = "supervision_test",
            not(feature = "shell_vessel_test"),
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        arch::run_supervision_test();
        #[cfg(all(
            feature = "shell_vessel_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            not(test)
        ))]
        {
            let screen = if let Some(framebuffer) = framebuffer {
                // SAFETY: Boot drawing released its temporary canvas, and this
                // terminal feature takes the only live screen ownership.
                unsafe { console::screen_console::with_framebuffer(framebuffer) }
            } else {
                console::screen_console::with_vga_text()
            };
            arch::run_shell_vessel_test(screen);
        }

        #[cfg(all(
            feature = "interrupt_test",
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test")
        ))]
        interrupt_test::run(&mut serial);

        // QEMU terminates here for smoke images. In normal images this is a no-op,
        // and the same built kernel enters the interactive environment.
        //
        // Only the live idle probe runs into the shell. A standalone
        // virtio probe owns the device when both probes are selected,
        // so no idle reporter is present to exit on its behalf.
        #[cfg(all(
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test"),
            any(
                not(feature = "network_idle_probe"),
                feature = "virtio_network_probe",
                test
            )
        ))]
        arch::qemu_exit_success();
        #[cfg(all(
            not(feature = "input_wait_test"),
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test")
        ))]
        let screen = if let Some(framebuffer) = framebuffer {
            // SAFETY: Boot drawing released its temporary canvas, leaving the
            // validated framebuffer uniquely owned by this console.
            unsafe { console::screen_console::with_framebuffer(framebuffer) }
        } else {
            console::screen_console::with_vga_text()
        };
        #[cfg(all(
            not(feature = "supervised_renderer_test"),
            not(feature = "semantic_surface_transport_test")
        ))]
        match () {
            #[cfg(not(feature = "input_wait_test"))]
            () => shell::run(screen, &mut serial, input_available),
            #[cfg(all(feature = "input_wait_test", not(test)))]
            () => arch::run_input_wait_test(),
            #[cfg(all(feature = "input_wait_test", test))]
            () => arch::halt_forever(),
        }
        #[cfg(all(
            any(
                feature = "supervised_renderer_test",
                feature = "semantic_surface_transport_test"
            ),
            test
        ))]
        arch::halt_forever()
    }
}

fn reject_interrupts(
    serial: &mut console::serial_port,
    reason: &str,
    framebuffer: Option<boot_omen::framebuffer_info>,
) -> ! {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.interrupts.invalid","level":"fatal","reason":"{reason}"}}"#
    );
    arch::disable_external_interrupts();
    if let Some(framebuffer) = framebuffer {
        // SAFETY: Memory initialization accepted this complete framebuffer
        // aperture, and no interactive screen owner has been constructed yet.
        unsafe { console::draw_interrupt_failure_surface(framebuffer) };
    } else {
        console::draw_interrupt_failure();
    }
    arch::qemu_exit_failure();
    arch::halt_forever()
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
    let surface = if let Some(framebuffer) = framebuffer {
        // SAFETY: The handoff parser validated the complete pixel layout, and
        // the diagnostic layout check excluded low memory, the kernel and
        // conflicting firmware descriptors before allocator publication.
        unsafe { console::draw_memory_failure_surface(framebuffer) };
        "framebuffer"
    } else {
        console::draw_memory_failure();
        "vga_text"
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"boot.memory.diagnostic","level":"info","surface":"{surface}"}}"#
    );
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

#[cfg(all(test, feature = "native_renderer_baseline_test"))]
#[path = "arch/x86_64/native_renderer_window.rs"]
mod renderer_window_test;
