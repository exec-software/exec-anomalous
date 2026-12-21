#![no_std]
#![no_main]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Standalone qualification of one freestanding preference profile. Only
//! the test transport knows about the Linux host. No kernel launch or renderer
//! grant is created by this process.

use anomalous_program_executor::{
    console_request, console_sink, error,
    flow::{
        self, execution_workspace, limits, preference_state_provider, preference_state_request,
    },
    service_error,
};
use anomalous_program_flow::{error as admission_error, validation_workspace};
use core::{cell::Cell, mem::MaybeUninit};

mod transport;

// Select admission and the object scope together at build time. No request
// field can switch the profile or increase the package reservation.
#[cfg(all(
    feature = "sidebar-probe",
    feature = "conversation-probe",
    not(feature = "conversation-shared-probe")
))]
compile_error!("select one preference probe or use conversation-shared-probe");

#[cfg(feature = "conversation-probe")]
use anomalous_program_flow::{
    preference_kind::conversation as preference, preference_response::conversation as profile,
};
#[cfg(not(any(feature = "sidebar-probe", feature = "conversation-probe")))]
use anomalous_program_flow::{
    preference_kind::desktop as preference, preference_response::desktop as profile,
};
#[cfg(all(feature = "sidebar-probe", not(feature = "conversation-probe")))]
use anomalous_program_flow::{
    preference_kind::sidebar as preference, preference_response::sidebar as profile,
};

#[cfg(feature = "conversation-probe")]
use flow::{
    execute_with_extended_preference_state as execute_selected,
    maximum_conversation_output_bytes as output_ceiling,
};
#[cfg(not(feature = "conversation-probe"))]
use flow::{
    execute_with_preference_state as execute_selected,
    maximum_preference_output_bytes as output_ceiling,
};

// The shared build measures the largest existing reservation with sidebar
// support linked in. It still accepts only conversation-sized packages.
#[cfg(feature = "conversation-shared-probe")]
use anomalous_program_flow::preference_response::desktop::maximum_image_bytes as package_capacity;
#[cfg(not(feature = "conversation-shared-probe"))]
use profile::maximum_image_bytes as package_capacity;

const page: usize = 4096;
const report_bytes: usize = 40;
const absent: u32 = u32::MAX;
const refused: u32 = u32::MAX - 1;

// The two transfer pages and the maximum packaged image are reserved even
// for an absent snapshot. Keep typed constructors in separate stack frames.
#[repr(C)]
struct buffers<'a> {
    reply: [u8; page],
    snapshot: [u8; page],
    package: [u8; package_capacity],
    validation: MaybeUninit<validation_workspace<'a>>,
    execution: MaybeUninit<execution_workspace<'a>>,
}

const _: () = {
    assert!(size_of::<buffers<'_>>() <= 320 * page);
    assert!(align_of::<buffers<'_>>() <= page);
    assert!(flow::maximum_preference_state_bytes == page);
    assert!(profile::maximum_image_bytes <= package_capacity);
    assert!(report_bytes + output_ceiling <= page);
};

#[inline(never)]
fn initialize_validation<'a, 'w>(
    slot: &'w mut MaybeUninit<validation_workspace<'a>>,
) -> &'w mut validation_workspace<'a> {
    slot.write(validation_workspace::new())
}

#[inline(never)]
fn initialize_execution<'a, 'w>(
    slot: &'w mut MaybeUninit<execution_workspace<'a>>,
) -> &'w mut execution_workspace<'a> {
    slot.write(execution_workspace::new())
}

struct snapshot<'a> {
    contents: Result<Option<&'a [u8]>, service_error>,
    reads: &'a Cell<u32>,
    identity: [u8; 32],
}

impl preference_state_provider for snapshot<'_> {
    fn read(
        &mut self,
        request: preference_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        self.reads.set(self.reads.get() + 1);
        if self.reads.get() != 1
            || request.sequence() != 1
            || request.preference() != preference
            || request.edition_identity() != self.identity
            || destination.len() != page
        {
            return Err(service_error::refused);
        }
        let Some(bytes) = self.contents? else {
            return Ok(None);
        };
        destination[..bytes.len()].copy_from_slice(bytes);
        Ok(Some(bytes.len()))
    }
}

struct reply<'a> {
    body: &'a mut [u8],
    writes: u32,
    length: usize,
    reads: &'a Cell<u32>,
    identity: [u8; 32],
}

impl console_sink for reply<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        self.writes += 1;
        let bytes = request.bytes();
        if self.reads.get() != 1
            || self.writes != 1
            || request.sequence() != 1
            || request.edition_identity() != self.identity
            || bytes.is_empty()
            || bytes.len() > output_ceiling
        {
            return Err(service_error::refused);
        }
        self.body[..bytes.len()].copy_from_slice(bytes);
        self.length = bytes.len();
        Ok(())
    }
}

// SAFETY: The linker and entry stub provide one page-aligned, zero-filled
// region for this call only. The workspace slots begin uninitialized. All
// references they retain point into the same live, immutable package.
#[unsafe(no_mangle)]
extern "C" fn probe_run<'a>(storage: &'a mut buffers<'a>) {
    let mut request = [0; 24];
    transport::read_exact(&mut request);
    let field = |at| u32::from_le_bytes(request[at..at + 4].try_into().unwrap());
    let length = field(0) as usize;
    if length == 0 || length > profile::maximum_image_bytes {
        transport::exit(2);
    }
    let state = field(4);
    let budget = limits {
        instructions: field(8) as usize,
        output_bytes: field(12) as usize,
        ..limits::default()
    };
    let ceiling = u64::from_le_bytes(request[16..24].try_into().unwrap());
    let Some(image) = storage.package.get_mut(..length) else {
        transport::exit(2)
    };
    transport::read_exact(image);
    let contents = match state {
        absent => Ok(None),
        refused => Err(service_error::refused),
        length => {
            let Some(bytes) = storage.snapshot.get_mut(..length as usize) else {
                transport::exit(2)
            };
            transport::read_exact(bytes);
            Ok(Some(&*bytes))
        }
    };
    transport::require_end();
    let (header, body) = storage.reply.split_at_mut(report_bytes);
    let put = |output: &mut [u8], offset: usize, value: u32| {
        output[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    };
    put(header, 24, size_of::<validation_workspace<'_>>() as u32);
    put(header, 28, size_of::<execution_workspace<'_>>() as u32);
    put(header, 32, size_of::<buffers<'_>>() as u32);
    let validation = initialize_validation(&mut storage.validation);
    // Resolve the complete image before denying its grants. A second
    // admission must switch from block states back to clean parser tables.
    let denied = profile::admit(image, 0, validation).err();
    let admitted = match profile::admit(image, ceiling, validation) {
        Ok(program) => program,
        Err(failure) => {
            put(
                header,
                0,
                if failure == admission_error::ceiling {
                    5
                } else {
                    6
                },
            );
            return;
        }
    };
    if denied != Some(admission_error::ceiling) {
        transport::exit(3);
    }
    let reads = Cell::new(0);
    let identity = admitted.identity();
    let mut provider = snapshot {
        contents,
        reads: &reads,
        identity,
    };
    let mut sink = reply {
        body,
        writes: 0,
        length: 0,
        reads: &reads,
        identity,
    };
    let workspace = initialize_execution(&mut storage.execution);
    let result = execute_selected(&admitted, budget, workspace, &mut sink, &mut provider);
    let status = match result.outcome {
        Ok(0) => 0,
        // Both queries distinguish malformed and invalid documents.
        // Only the sidebar witness also rejects invalid projects.
        #[cfg(any(feature = "sidebar-probe", feature = "conversation-probe"))]
        Ok(code @ 42..=43) => code as u32,
        #[cfg(all(feature = "sidebar-probe", not(feature = "conversation-probe")))]
        Ok(44) => 44,
        Err(error::output_limit) => 1,
        Err(error::instruction_limit) => 2,
        Err(error::service) => 3,
        Err(error::invalid_limits) => 4,
        _ => 7,
    };
    if result.edition_identity != identity
        || result.statistics.console_calls != sink.writes as usize
        || result.statistics.output_bytes != sink.length
        || (status != 0 && status != 2 && sink.length != 0)
    {
        transport::exit(3);
    }
    put(header, 0, status);
    put(header, 4, result.statistics.instructions as u32);
    put(header, 8, result.line as u32);
    put(header, 12, reads.get());
    put(header, 16, sink.writes);
    // A write only stages the body. Fuel can run out between the console
    // operation and the final return. Report the call but withhold its bytes.
    if status == 0 {
        put(header, 20, sink.length as u32);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    transport::exit(4)
}
