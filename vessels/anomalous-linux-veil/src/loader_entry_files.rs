//! A native adapter for the portable file service. The trusted deployment
//! supplies the immutable libc source; this build declares a complete library
//! subtree. This remains a removable proof with explicit per-request budgets.

use super::*;
use anomalous_veil_protocol::anonymous_mapping::{
    anonymous_mapping_call, anonymous_mapping_operation,
};
use anomalous_veil_protocol::exit_word_stage::caller_exit_word_stage_operation;
use anomalous_veil_protocol::file_service::{
    client_identity, descriptor_handle, file_error, file_metadata, file_service, file_snapshot,
    immutable_file_source, namespace, namespace_entry, publication, publication_result,
    source_error,
};
use anomalous_veil_protocol::readonly_stage::{
    caller_executable_readonly_stage_operation, caller_interpreter_readonly_stage_operation,
    caller_readonly_stage_operation,
};
use anomalous_veil_protocol::robust_list_stage::caller_robust_list_stage_operation;
use anomalous_veil_protocol::{caller_fs_stage_operation, stage_operation};
#[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
use anomalous_veil_protocol::{
    caller_monotonic_operation, loader_clock_policy, loader_getrandom_policy,
};
use anomalous_veil_protocol::{
    linux_tls_policy, loader_anonymous_policy, loader_execute_policy, loader_mapping_policy,
    loader_readonly_policy, loader_relro_policy, loader_robust_list_policy, loader_rseq_policy,
    loader_tid_policy, loader_writable_policy, loader_zero_policy, source_mapping,
    source_mapping_execute, source_mapping_lifetime, source_mapping_write, source_mapping_zero,
};
#[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
use anomalous_veil_protocol::{
    loader_cat_policy::{self, input_file},
    loader_clock_policy::cat_monotonic_destination as monotonic_destination,
    loader_exit_policy::cat_exit_group as exit_group,
    loader_policy::{
        cat_break_query as break_query, refuse_cat_break_growth as refuse_break_growth,
    },
    loader_prlimit_policy::stack_limit,
    loader_relro_policy::protect_cat_executable as protect_executable,
    loader_stdout_policy::cat_stdout_stat as stdout_stat,
};
#[cfg(feature = "loader-echo")]
use anomalous_veil_protocol::{
    loader_clock_policy::monotonic_destination,
    loader_exit_policy::echo_exit_group as exit_group,
    loader_policy::{
        echo_break_query as break_query, refuse_echo_break_growth as refuse_break_growth,
    },
    loader_prlimit_policy::echo_stack_limit as stack_limit,
    loader_relro_policy::protect_echo_executable as protect_executable,
    loader_stdout_policy::{self, stdout_stat},
};
#[cfg(not(any(feature = "loader-echo", feature = "loader-cat")))]
use anomalous_veil_protocol::{
    loader_exit_policy::exit_group, loader_prlimit_policy::stack_limit,
    loader_relro_policy::protect_executable,
};

// The cat launch opens exactly one library. Standard streams are
// independent of this file service, including the regular file on fd 0.
const library_slots: usize = if cfg!(all(feature = "loader-cat", not(feature = "loader-echo"))) {
    1
} else {
    2
};

const context_operation: u64 = 24;
const context_size: usize = 80;
const request_budget: usize = 32;
const library_prefix: &[u8] = b"/lib/x86_64-linux-gnu";
const library_name: &[u8] = b"/lib/x86_64-linux-gnu/libc.so.6";
// This proof namespace's logical file identity is independent of the native
// source grant. These values and foreign ownership fields do not grant access.
const library_object: u64 = 1;
const library_version: u64 = 1;
const stat_size: usize = 144;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".bss.file_service_report")]
static mut anomalous_linux_veil_file_service_report: [u8; 80] = [0; 80];

core::arch::global_asm!(
    ".section .text.linux_file_fault,\"ax\",@progbits",
    ".global anomalous_linux_file_stage_fault",
    ".type anomalous_linux_file_stage_fault,@function",
    "anomalous_linux_file_stage_fault:",
    "ud2",
    ".size anomalous_linux_file_stage_fault,.-anomalous_linux_file_stage_fault",
    ".global anomalous_linux_file_unknown_fault",
    ".type anomalous_linux_file_unknown_fault,@function",
    "anomalous_linux_file_unknown_fault:",
    "ud2",
    ".size anomalous_linux_file_unknown_fault,.-anomalous_linux_file_unknown_fault",
    options(att_syntax)
);

unsafe extern "C" {
    fn anomalous_linux_file_stage_fault() -> !;
    fn anomalous_linux_file_unknown_fault() -> !;
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct caller_context {
    words: [u64; 10],
}

impl caller_context {
    fn query(sequence: u64) -> Self {
        // The native packet is exactly ten little-endian words. Receive it
        // in the final storage so no second 80-byte buffer is needed.
        let mut words = [0u64; context_size / 8];
        expect_native_reply(
            context_operation,
            [
                sequence,
                words.as_mut_ptr() as u64,
                context_size as u64,
                0,
                0,
                0,
            ],
            (0, sequence, context_size as u64),
        );
        let words = words.map(u64::from_le);
        assert_eq!(words[0].to_le_bytes(), *b"ANFCTX01");
        assert_eq!(words[1], sequence);
        assert!(words[2..9].iter().all(|word| *word != 0));
        assert!(words[9] < sequence);
        Self { words }
    }

    fn owner(self) -> client_identity {
        client_identity::new(self.words[2], self.words[3]).expect("invalid authenticated owner")
    }

    fn identity(self) -> [u64; 7] {
        self.words[2..9].try_into().unwrap()
    }

    fn sequence(self) -> u64 {
        self.words[1]
    }
}

#[derive(Eq, PartialEq)]
struct native_source {
    binding: source_binding,
    identity: [u64; 7],
}

impl immutable_file_source for native_source {
    type read_context = caller_context;

    fn byte_length(&self) -> u64 {
        self.binding.length()
    }

    fn read_at(
        &self,
        context: &mut caller_context,
        offset: u64,
        destination: &mut [u8],
    ) -> Result<usize, source_error> {
        // The copied context is an authenticated observation, never authority
        // by itself. The source gate checks the sealed live caller again.
        let observed = caller_context::query(context.sequence());
        if observed != *context || observed.identity() != self.identity {
            return Err(source_error::unavailable);
        }
        let reply = call(
            source_read::source_read_operation,
            [
                context.sequence(),
                self.binding.grant(),
                offset,
                destination.as_mut_ptr() as u64,
                destination.len() as u64,
                0,
            ],
        );
        if (reply.status, reply.value, reply.auxiliary) == (0, destination.len() as u64, 0) {
            Ok(destination.len())
        } else {
            Err(source_error::failed)
        }
    }
}

fn write_report(words: [u64; 10]) {
    assert_eq!(
        ptr::addr_of!(anomalous_linux_veil_file_service_report) as u64,
        0x8010d0
    );
    for (index, word) in words.iter().enumerate() {
        for (byte, value) in word.to_le_bytes().iter().enumerate() {
            // SAFETY: Linker-bounded private BSS diagnostic. The kernel reads
            // this only after this task has entered a gate or fault handler.
            unsafe {
                ptr::write_volatile(
                    ptr::addr_of_mut!(anomalous_linux_veil_file_service_report)
                        .cast::<u8>()
                        .add(index * 8 + byte),
                    *value,
                )
            };
        }
    }
}

fn report(
    service: &file_service<'_, library_slots, native_source>,
    owner: client_identity,
    handle: Option<descriptor_handle>,
    mode: u64,
    active: u64,
    acknowledged: u64,
) -> [u64; 10] {
    [
        u64::from_le_bytes(*b"ANFSPR01"),
        mode,
        active,
        acknowledged,
        service.last_sequence(),
        service.open_count() as u64,
        handle.map_or(0, descriptor_handle::fd) as u64,
        handle.map_or(0, descriptor_handle::generation),
        handle
            .and_then(|handle| service.offset(owner, handle).ok())
            .unwrap_or(u64::MAX),
        u64::from(service.is_fenced()),
    ]
}

fn expected_fault(words: [u64; 10]) -> ! {
    write_report(words);
    // SAFETY: Distinct expected UD2 is accepted only in a matching kernel
    // scenario with independently retained stage, pending and cleanup state.
    assert!(
        (1..=7).contains(&words[1]),
        "invalid expected fault scenario"
    );
    // Scenarios1/3/5 stop after staging;2/4/6 fence an unknown file publication.
    // Scenario7 uses the second fault after an acknowledged mapping return.
    // A binary branch retains direct emitted fault transfers.
    if words[1] & 1 != 0 && words[1] != 7 {
        unsafe { anomalous_linux_file_stage_fault() }
    } else {
        unsafe { anomalous_linux_file_unknown_fault() }
    }
}

fn complete(sequence: u64, result: u64, token: u64, length: u64) -> publication_result {
    let reply = call(
        complete_operation,
        [
            sequence,
            result,
            completion_action::return_to_caller as u64,
            token,
            0,
            0,
        ],
    );
    // This exact gate is resumed only by a later sealed invocation. The local
    // file effect remains uncommitted for the entire scheduling interval.
    if (reply.status, reply.value, reply.auxiliary) == (0, sequence, length) {
        publication_result::committed
    } else if matches!(reply.status, 2..=4) && reply.value == 0 && reply.auxiliary == 0 {
        publication_result::rejected
    } else {
        publication_result::unknown
    }
}

#[inline(never)]
fn commit_scalar_reply(sequence: u64, result: u64, token: u64) {
    assert!(complete(sequence, result, token, 0) == publication_result::committed);
}

fn capture_path(
    sequence: u64,
    pointer: u64,
    path: &mut [u8; loader_policy::pathname_read_budget],
) -> Result<usize, read_error> {
    for (index, output) in path.iter_mut().enumerate() {
        let address = pointer
            .checked_add(index as u64)
            .ok_or(read_error::inaccessible)?;
        *output = caller_byte(sequence, address)?;
        if *output == 0 {
            return Ok(index);
        }
    }
    Err(read_error::unsupported)
}

// Change exactly one field per refusal and keep the valid call intact.
#[inline(never)]
fn gate_refusals(operation: u64, valid: [u64; 6], probes: &[(usize, u64, native_status)]) {
    for &(field, value, status) in probes {
        let mut arguments = valid;
        arguments[field] = value;
        expect_native_reply(operation, arguments, (status as u64, 0, 0));
    }
}

fn stage_probes(arguments: [u64; 6]) {
    gate_refusals(
        stage_operation,
        arguments,
        &[
            (0, 0, native_status::invalid),
            (0, arguments[0] - 1, native_status::invalid),
            (1, 0, native_status::invalid),
            (3, 0, native_status::invalid),
            (3, 4097, native_status::invalid),
            (5, 1, native_status::invalid),
            (4, u64::MAX, native_status::bad_copy),
            (2, u64::MAX, native_status::bad_copy),
        ],
    );
}

fn completion_probes(sequence: u64, result: u64) {
    gate_refusals(
        complete_operation,
        [sequence, result, 0, sequence, 0, 0],
        &[
            (0, sequence - 1, native_status::invalid),
            (3, 0, native_status::invalid),
            (4, 1, native_status::invalid),
            (2, 2, native_status::invalid),
        ],
    );
}

// Every delivery has its own journal. Qualify its rejected stages and
// completions independently, including the query after descriptor close.
#[inline(never)]
fn stage_copyout(sequence: u64, destination: u64, bytes: &[u8], result: u64) -> bool {
    let source = bytes.as_ptr() as u64;
    let length = bytes.len() as u64;
    let arguments = [sequence, 3, destination, length, source, 0];
    stage_probes(arguments);
    let staged = call(stage_operation, arguments);
    if (staged.status, staged.value, staged.auxiliary) != (0, sequence, length) {
        return false;
    }
    completion_probes(sequence, result);
    true
}

fn metadata_admission_probes(sequence: u64, source: u64) {
    // No delivery for this metadata request has been selected yet. An
    // inaccessible first destination and a completion without a stage must
    // remain inert, including the prior delivery's retained observations.
    expect_native_reply(
        stage_operation,
        [sequence, 3, u64::MAX, stat_size as u64, source, 0],
        (3, 0, 0),
    );
    expect_native_reply(
        complete_operation,
        [sequence, 0, 0, sequence, 0, 0],
        (4, 0, 0),
    );
}

struct file_delivery<'a> {
    sequence: u64,
    destination: u64,
    result: u64,
    stage_fault: bool,
    unknown_fault: bool,
    before: &'a [u64; 10],
    acknowledged: &'a mut u64,
}

impl file_delivery<'_> {
    fn publish(self, bytes: &[u8]) -> publication_result {
        if bytes.is_empty() {
            let reply = complete(self.sequence, self.result, 0, 0);
            if reply == publication_result::committed {
                *self.acknowledged = self.sequence;
            }
            return reply;
        }
        if !stage_copyout(self.sequence, self.destination, bytes, self.result) {
            return publication_result::unknown;
        }
        if self.stage_fault {
            expected_fault(*self.before);
        }
        let reply = complete(
            self.sequence,
            self.result,
            self.sequence,
            bytes.len() as u64,
        );
        if reply == publication_result::committed {
            *self.acknowledged = self.sequence;
            if self.unknown_fault {
                return publication_result::unknown;
            }
        }
        reply
    }
}

fn encode_stat(metadata: file_metadata, bytes: &mut [u8]) -> bool {
    if bytes.len() != stat_size || metadata.byte_length() > i64::MAX as u64 {
        return false;
    }
    // x86-64 Linux UAPI stat: explicit little-endian fields, including zero
    // timestamps, padding and reserved words. This is userspace proof policy,
    // not host metadata, a credential mapping or physical storage accounting.
    bytes.fill(0);
    bytes[0..8].copy_from_slice(&1u64.to_le_bytes()); // logical library volume
    bytes[8..16].copy_from_slice(&metadata.object().to_le_bytes());
    bytes[16..24].copy_from_slice(&1u64.to_le_bytes()); // one configured name
    bytes[24..28].copy_from_slice(&0o100444u32.to_le_bytes());
    bytes[48..56].copy_from_slice(&metadata.byte_length().to_le_bytes());
    bytes[56..64].copy_from_slice(&4096u64.to_le_bytes()); // preferred I/O size
    bytes[64..72].copy_from_slice(&metadata.byte_length().div_ceil(512).to_le_bytes());
    // uid/gid/rdev are the namespace's synthetic zero values. Linux stat has
    // no version field; the service still retains and publishes that identity.
    true
}

fn mapping_preparation_probes(request: source_mapping::source_mapping_request) {
    let arguments = request.arguments();
    gate_refusals(
        source_mapping::source_mapping_operation,
        arguments,
        &[
            (0, request.sequence() - 1, native_status::invalid),
            (1, request.grant() ^ 1, native_status::denied),
            (5, request.permissions() | 2, native_status::invalid),
            (2, request.base() + 1, native_status::invalid),
            (3, u64::MAX, native_status::invalid),
            (
                3,
                source_mapping::page_limit * source_mapping::page_size + 1,
                native_status::invalid,
            ),
            (
                4,
                request.populated_byte_length() ^ 1,
                native_status::invalid,
            ),
            (2, 0x6000_0000, native_status::invalid),
        ],
    );
    expect_native_reply(
        source_mapping::source_mapping_operation,
        arguments,
        (
            native_status::ok as u64,
            request.data_pages(),
            request.virtual_pages(),
        ),
    );
    // The controller consumes this proof once, even though it cancels and
    // publishes nothing. A duplicate must preserve the first observation and
    // must not acquire another allocation. This remains a native result only.
    expect_native_reply(
        source_mapping::source_mapping_operation,
        arguments,
        (native_status::invalid as u64, 0, 0),
    );
}

#[inline(never)]
pub(super) fn expect_native_reply(operation: u64, arguments: [u64; 6], expected: (u64, u64, u64)) {
    let reply = call(operation, arguments);
    assert_eq!((reply.status, reply.value, reply.auxiliary), expected);
}

#[inline(never)]
fn mapping_completion_refusal(sequence: u64, result: u64) {
    expect_native_reply(
        complete_operation,
        [
            sequence,
            result,
            completion_action::return_to_caller as u64,
            0,
            0,
            0,
        ],
        (native_status::invalid as u64, 0, 0),
    );
}

fn mapping_lifetime_probes(
    request: source_mapping::source_mapping_request,
    context: &caller_context,
    binding: source_binding,
) -> source_mapping_lifetime::source_mapping_handle {
    use source_mapping_lifetime::{
        source_mapping_handle, source_mapping_inspect_operation, source_mapping_publish_operation,
        source_mapping_release_operation, source_mapping_retain_operation,
    };

    let sequence = request.sequence();
    assert_eq!(context.sequence(), sequence);
    assert_eq!(request.populated_byte_length(), binding.length());
    let invalid = (native_status::invalid as u64, 0, 0);
    let page_counts = (0, request.data_pages(), request.virtual_pages());
    // The exact Linux result is still premature while no retained owner,
    // publication or complete readback proof exists. Each refusal is inert.
    mapping_completion_refusal(sequence, request.base());
    let unallocated = source_mapping_handle::new(1, context.words[8])
        .expect("invalid mapping service incarnation");
    expect_native_reply(
        source_mapping_publish_operation,
        unallocated.arguments(sequence),
        invalid,
    );
    let mut stale = request.arguments();
    stale[0] = sequence - 1;
    expect_native_reply(source_mapping_retain_operation, stale, invalid);

    // These native replies leave the same foreign invocation suspended. The
    // real owner stays in the kernel across both intervening context queries.
    let retained = call(source_mapping_retain_operation, request.arguments());
    assert_eq!(retained.status, native_status::ok as u64);
    let handle = source_mapping_handle::new(retained.value, retained.auxiliary)
        .expect("invalid retained mapping handle");
    assert_eq!(handle.incarnation(), context.words[8]);
    assert!(caller_context::query(sequence) == *context);
    expect_native_reply(
        source_mapping_retain_operation,
        request.arguments(),
        invalid,
    );
    mapping_completion_refusal(sequence, request.base());

    let control = handle.arguments(sequence);
    let mut wrong_generation = control;
    wrong_generation[1] ^= 1;
    expect_native_reply(source_mapping_publish_operation, wrong_generation, invalid);
    expect_native_reply(source_mapping_publish_operation, control, page_counts);
    assert!(caller_context::query(sequence) == *context);
    mapping_completion_refusal(sequence, request.base());
    // A retirement request must not tear down a published owner before the
    // required inspection. Refuse it before any destructive terminal work.
    expect_native_reply(
        complete_operation,
        [
            sequence,
            (-38i64) as u64,
            completion_action::retire_caller as u64,
            0,
            0,
            0,
        ],
        invalid,
    );
    expect_native_reply(source_mapping_publish_operation, control, invalid);

    let mut wrong_incarnation = control;
    wrong_incarnation[2] ^= 1;
    expect_native_reply(source_mapping_inspect_operation, wrong_incarnation, invalid);
    expect_native_reply(
        source_mapping_inspect_operation,
        control,
        (0, binding.length(), binding.fnv64()),
    );
    expect_native_reply(source_mapping_release_operation, wrong_generation, invalid);
    mapping_completion_refusal(sequence, request.base() + source_mapping::page_size);
    mapping_completion_refusal(sequence - 1, request.base());
    // Leave the owner and published edge retained across the actual caller
    // activation. Terminal cleanup must withdraw and invalidate after use.
    handle
}

fn resumed_mapping_refusal_probes(
    mapping: source_mapping::source_mapping_request,
    handle: source_mapping_lifetime::source_mapping_handle,
    current_sequence: u64,
) {
    use source_mapping_lifetime::{
        source_mapping_inspect_operation, source_mapping_release_operation,
    };

    assert_eq!(current_sequence, mapping.sequence() + 1);
    // Reusing either the old sequence or the newly captured sequence cannot
    // grant control of an owner that has crossed a hardware execution interval.
    // The handle remains correlation data; no userspace call releases it here.
    for sequence in [mapping.sequence(), current_sequence] {
        for operation in [
            source_mapping_inspect_operation,
            source_mapping_release_operation,
        ] {
            expect_native_reply(
                operation,
                handle.arguments(sequence),
                (native_status::invalid as u64, 0, 0),
            );
        }
    }
    mapping_completion_refusal(mapping.sequence(), mapping.base());
}

fn readonly_completion_probes(sequence: u64, creation: u64, execute: u64, result: u64) {
    // Old creation and execute completions cannot stand in for the current
    // pending invocation. This no-change reply carries no copyout stage and
    // keeps the ordinary completion's reserved words clear.
    mapping_completion_refusal(creation, result);
    mapping_completion_refusal(execute, result);
    gate_refusals(
        complete_operation,
        [sequence, result, 0, 0, 0, 0],
        &[
            (3, sequence, native_status::invalid),
            (4, 1, native_status::invalid),
        ],
    );
}

fn mapping_call(
    operation: u64,
    words: &[u64; source_mapping_write::write_word_count],
    arguments: [u64; 6],
) -> call_record {
    // All file callbacks and source reads have ended. Stage only the inert
    // twelve-word request in the exclusively owned BSS scratch; this operation
    // cannot complete the foreign call or make a destination writable.
    fill_source_buffer(0);
    for (index, word) in words.iter().enumerate() {
        for (byte, value) in word.to_le_bytes().iter().enumerate() {
            // SAFETY: The complete 96-byte request fits in the linker-bounded
            // private buffer, with no surviving Rust borrow or publication.
            unsafe { ptr::write_volatile(source_buffer().add(index * 8 + byte), *value) };
        }
    }
    let reply = call(operation, arguments);
    let mut preserved = true;
    for (index, word) in words.iter().enumerate() {
        for (byte, value) in word.to_le_bytes().iter().enumerate() {
            // SAFETY: Native staging only reads this complete request. Check
            // every submitted byte, including after either copy refusal.
            preserved &=
                unsafe { ptr::read_volatile(source_buffer().add(index * 8 + byte)) } == *value;
        }
    }
    for index in source_mapping_write::write_byte_count..source_read::source_chunk_limit {
        // SAFETY: This is the remaining exclusively owned BSS scratch. Defer
        // any assertion until the submitted request has been cleared.
        preserved &= unsafe { ptr::read_volatile(source_buffer().add(index)) } == 0;
    }
    fill_source_buffer(0);
    check_mapping_scratch();
    assert!(preserved, "mapping request buffer changed");
    reply
}

#[inline(never)]
fn check_mapping_scratch() {
    check_source_buffer(0, 0);
    check_source_canaries(0);
}

struct staged_mapping {
    operation: u64,
    words: [u64; source_mapping_write::write_word_count],
    base: u64,
    pages: u64,
    bytes: u64,
}

struct mapping_boundary {
    request: invocation,
    context: caller_context,
    report: [u64; 10],
}

struct mapping_file<'a, 'source> {
    service: &'a file_service<'source, library_slots, native_source>,
    owner: client_identity,
    handle: descriptor_handle,
    snapshot: file_snapshot<'source, native_source>,
    mode: u64,
}

impl mapping_file<'_, '_> {
    #[inline(never)]
    fn report(&self, sequence: u64, acknowledged: u64) -> [u64; 10] {
        report(
            self.service,
            self.owner,
            Some(self.handle),
            self.mode,
            sequence,
            acknowledged,
        )
    }

    #[inline(never)]
    fn preserved_file(&self) {
        assert!(self.service.file(self.owner, self.handle).ok() == Some(self.snapshot));
    }

    #[inline(never)]
    fn preserved_report(&self, sequence: u64, acknowledged: u64, expected: &[u64; 10]) {
        self.preserved_file();
        assert!(self.report(sequence, acknowledged) == *expected);
    }

    #[inline(never)]
    fn next_report(&self, sequence: u64, acknowledged: u64, previous: &[u64; 10]) -> [u64; 10] {
        self.preserved_file();
        let next = self.report(sequence, acknowledged);
        assert!(next[4..] == previous[4..]);
        next
    }
}

#[inline(never)]
fn stage_mapping(mapping: &staged_mapping, sequence: u64) {
    let address = source_buffer() as u64;
    let length = source_mapping_write::write_byte_count as u64;
    let arguments = [sequence, address, length, 0, 0, 0];
    let words = &mapping.words;
    // Each probe changes one gate word, except the zero mapping's
    // reserved packet word. Start each from the exact admitted arguments.
    let mut malformed = *words;
    let (packet, reserved) =
        if mapping.operation == source_mapping_zero::source_mapping_zero_operation {
            malformed[9] = 1;
            (&malformed, 0)
        } else {
            (words, 1)
        };
    for (packet, field, value, status) in [
        (words, 0, sequence - 1, native_status::invalid),
        (words, 2, length - 1, native_status::invalid),
        (packet, 3, reserved, native_status::invalid),
        (words, 1, 0x802000, native_status::bad_copy),
        (words, 1, source_boundary_witness, native_status::bad_copy),
    ] {
        let mut probe = arguments;
        probe[field] = value;
        let reply = mapping_call(mapping.operation, packet, probe);
        assert_eq!(
            (reply.status, reply.value, reply.auxiliary),
            (status as u64, 0, 0)
        );
    }
    let ready = mapping_call(mapping.operation, words, arguments);
    assert_eq!(
        (ready.status, ready.value, ready.auxiliary),
        (native_status::ok as u64, mapping.pages, mapping.bytes)
    );
    let duplicate = mapping_call(mapping.operation, words, arguments);
    assert_eq!(
        (duplicate.status, duplicate.value, duplicate.auxiliary),
        (native_status::invalid as u64, 0, 0)
    );
}

#[inline(never)]
fn next_mapping_invocation(
    acknowledged: u64,
    previous: &caller_context,
) -> (invocation, caller_context) {
    let next = request();
    assert!(next.sequence() == acknowledged + 1);
    let context = caller_context::query(next.sequence());
    assert!(context.words[2..9] == previous.words[2..9] && context.words[9] == acknowledged);
    (next, context)
}

#[inline(never)]
fn complete_staged_mapping(
    file: &mapping_file<'_, '_>,
    before: &mapping_boundary,
    mapping: &staged_mapping,
) -> mapping_boundary {
    let sequence = before.request.sequence();

    // Staging validates inert metadata. The real reply still belongs to the
    // pending invocation and requires the exact selected scalar.
    write_report(before.report);
    mapping_completion_refusal(sequence, mapping.base);
    stage_mapping(mapping, sequence);
    mapping_completion_refusal(sequence, mapping.base + source_mapping::page_size);
    assert!(caller_context::query(sequence) == before.context);
    file.preserved_report(sequence, before.context.words[9], &before.report);
    check_mapping_scratch();
    commit_scalar_reply(sequence, mapping.base, 0);

    let (next, context) = next_mapping_invocation(sequence, &before.context);
    mapping_completion_refusal(sequence, mapping.base);
    let pending_report = file.next_report(next.sequence(), sequence, &before.report);
    check_mapping_scratch();
    mapping_boundary {
        request: next,
        context,
        report: pending_report,
    }
}

#[inline(never)]
fn acknowledge_closed_reply(
    sequence: u64,
    result: u64,
    token: u64,
    length: u64,
    context: &caller_context,
) -> (invocation, caller_context) {
    assert!(caller_context::query(sequence) == *context);
    assert!(complete(sequence, result, token, length) == publication_result::committed);
    next_mapping_invocation(sequence, context)
}

#[inline(never)]
fn complete_anonymous_mapping(
    current: invocation,
    context: &caller_context,
) -> (invocation, caller_context) {
    let intent = loader_anonymous_policy::anonymous_mapping(current, context.words[9]).unwrap();
    let sequence = intent.sequence();
    let length = intent.byte_length();
    let arguments = anonymous_mapping_call::arguments_for(sequence, length);
    mapping_completion_refusal(sequence, 0);
    let reply = call(anonymous_mapping_operation, arguments);
    let base = reply.value;
    assert!(
        reply.status == native_status::ok as u64
            && reply.auxiliary == length
            && base != 0
            && base.is_multiple_of(source_mapping::page_size)
            && base <= source_mapping::user_address_limit - length
    );
    expect_native_reply(
        anonymous_mapping_operation,
        arguments,
        (native_status::invalid as u64, 0, 0),
    );
    mapping_completion_refusal(sequence, base + source_mapping::page_size);
    acknowledge_closed_reply(sequence, base, 0, 0, context)
}

#[inline(never)]
fn stage_address_probe(operation: u64, sequence: u64, address: u64, expected: (u64, u64, u64)) {
    expect_native_reply(operation, [sequence, address, 0, 0, 0, 0], expected);
}

#[inline(never)]
fn complete_address_stage(
    operation: u64,
    sequence: u64,
    address: u64,
    result: u64,
    context: &caller_context,
) -> (invocation, caller_context) {
    let invalid = (native_status::invalid as u64, 0, 0);
    expect_native_reply(
        complete_operation,
        [sequence, result, 0, sequence, 0, 0],
        invalid,
    );
    stage_address_probe(operation, sequence, address + 8192, invalid);
    stage_address_probe(operation, sequence, address, (0, sequence, 0));
    stage_address_probe(operation, sequence, address, invalid);
    mapping_completion_refusal(sequence, result);
    acknowledge_closed_reply(sequence, result, sequence, 0, context)
}

#[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
#[inline(never)]
fn read_monotonic(sequence: u64) -> [u8; 16] {
    let invalid = (native_status::invalid as u64, 0, 0);
    let arguments = [sequence, 0, 0, 0, 0, 0];
    expect_native_reply(
        caller_monotonic_operation,
        [sequence - 1, 0, 0, 0, 0, 0],
        invalid,
    );
    expect_native_reply(
        caller_monotonic_operation,
        [sequence, 1, 0, 0, 0, 0],
        invalid,
    );
    let sample = call(caller_monotonic_operation, arguments);
    let bytes =
        loader_clock_policy::timespec(sequence, sample.status, sample.value, sample.auxiliary)
            .unwrap();
    expect_native_reply(caller_monotonic_operation, arguments, invalid);
    bytes
}

#[inline(never)]
fn complete_stack_output(
    sequence: u64,
    context: &caller_context,
    destination: u64,
    bytes: &[u8],
) -> (invocation, caller_context) {
    mapping_completion_refusal(sequence, 0);
    assert!(stage_copyout(sequence, destination, bytes, 0));
    acknowledge_closed_reply(sequence, 0, sequence, bytes.len() as u64, context)
}

#[inline(never)]
fn complete_after_close(
    current: invocation,
    context: &caller_context,
    _policy: startup_policy,
    _mode: u64,
) -> (invocation, caller_context) {
    #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
    let input = if _mode == last_scenario {
        input_file::short
    } else {
        input_file::binary
    };
    let sequence = current.sequence();
    let acknowledged = context.words[9];
    let (operation, address, result) = match sequence {
        17 => return complete_anonymous_mapping(current, context),
        18 => {
            let base = 0x1_4000_1180;
            assert!(acknowledged == 17 && linux_tls_policy::set_fs_base(current) == Some(base));
            (caller_fs_stage_operation, base, 0)
        }
        19 => (
            caller_exit_word_stage_operation,
            loader_tid_policy::set_tid_address(current, acknowledged).unwrap(),
            loader_tid_policy::initial_task_id,
        ),
        20 => (
            caller_robust_list_stage_operation,
            loader_robust_list_policy::set_robust_list(current, acknowledged).unwrap(),
            0,
        ),
        21 => {
            // No registration or writes. Let the loader select its fallback.
            let result = loader_rseq_policy::unsupported_rseq(current, acknowledged).unwrap();
            return acknowledge_closed_reply(sequence, result, 0, 0, context);
        }
        22 => (
            caller_readonly_stage_operation,
            loader_relro_policy::protect_readonly(current, acknowledged).unwrap(),
            0,
        ),
        23 => (
            caller_executable_readonly_stage_operation,
            protect_executable(current, acknowledged).unwrap(),
            0,
        ),
        24 => (
            caller_interpreter_readonly_stage_operation,
            loader_relro_policy::protect_interpreter(current, acknowledged).unwrap(),
            0,
        ),
        25 => {
            let (destination, bytes) = stack_limit(current, acknowledged).unwrap();
            return complete_stack_output(sequence, context, destination, bytes);
        }
        #[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
        26 => {
            let result =
                loader_getrandom_policy::unsupported_getrandom(current, acknowledged).unwrap();
            return acknowledge_closed_reply(sequence, result, 0, 0, context);
        }
        #[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
        27 | 28 => {
            let destination = monotonic_destination(current, acknowledged).unwrap();
            let bytes = read_monotonic(sequence);
            return complete_stack_output(sequence, context, destination, &bytes);
        }
        #[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
        29 | 30 => {
            let result = if sequence == 29 {
                break_query(_policy, current, acknowledged)
            } else {
                refuse_break_growth(_policy, current, acknowledged)
            };
            return acknowledge_closed_reply(sequence, result.unwrap(), 0, 0, context);
        }
        #[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
        31 => {
            let base =
                loader_anonymous_policy::fallback_heap_mapping(current, acknowledged).unwrap();
            return acknowledge_closed_reply(sequence, base, 0, 0, context);
        }
        #[cfg(any(feature = "loader-echo", feature = "loader-cat"))]
        32 => {
            let (destination, bytes) = stdout_stat(current, acknowledged).unwrap();
            return complete_stack_output(sequence, context, destination, bytes);
        }
        #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
        33 => {
            let (destination, bytes) = input.stat(current, acknowledged).unwrap();
            return complete_stack_output(sequence, context, destination, bytes);
        }
        #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
        34 => {
            let result = loader_cat_policy::sequential_advice(current, acknowledged).unwrap();
            return acknowledge_closed_reply(sequence, result, 0, 0, context);
        }
        #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
        35 | 37 => {
            let (destination, bytes) = input.read(current, acknowledged).unwrap();
            if bytes.is_empty() {
                return acknowledge_closed_reply(sequence, 0, 0, 0, context);
            }
            let count = bytes.len() as u64;
            mapping_completion_refusal(sequence, count);
            assert!(stage_copyout(sequence, destination, bytes, count));
            return acknowledge_closed_reply(sequence, count, sequence, count, context);
        }
        #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
        36 => {
            let (source, length) = input.write(current, acknowledged).unwrap();
            let count = length as u64;
            mapping_completion_refusal(sequence, count);
            let mut captured = [0; loader_cat_policy::capacity];
            for (index, byte) in captured[..length].iter_mut().enumerate() {
                *byte = caller_byte(sequence, source + index as u64).unwrap();
            }
            let before = captured;
            mapping_completion_refusal(sequence, count - 1);
            for (actual, expected) in captured[..length].iter().zip(before) {
                // SAFETY: The private initialized copy stays live and
                // exclusively held across the rejected completion.
                assert_eq!(unsafe { ptr::read_volatile(actual) }, expected);
            }
            return acknowledge_closed_reply(sequence, count, 0, 0, context);
        }
        #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
        38..=40 => {
            assert!(loader_cat_policy::close_stream(current, acknowledged));
            return acknowledge_closed_reply(sequence, 0, 0, 0, context);
        }
        #[cfg(feature = "loader-echo")]
        33 => {
            let source = loader_stdout_policy::stdout_write(current, acknowledged).unwrap();
            mapping_completion_refusal(sequence, loader_stdout_policy::write_bytes as u64);
            let captured = loader_stdout_policy::capture_stdout(source, |address| {
                caller_byte(sequence, address)
            })
            .unwrap();
            let count = captured.len() as u64;
            let before = captured;
            mapping_completion_refusal(sequence, count - 1);
            for (actual, expected) in captured.iter().zip(before) {
                // SAFETY: This initialized private buffer remains live and
                // exclusively owned across the rejected completion.
                assert_eq!(unsafe { ptr::read_volatile(actual) }, expected);
            }
            return acknowledge_closed_reply(sequence, count, 0, 0, context);
        }
        #[cfg(feature = "loader-echo")]
        34 | 35 => {
            assert!(loader_stdout_policy::close_stream(current, acknowledged));
            return acknowledge_closed_reply(sequence, 0, 0, 0, context);
        }
        _ => unreachable!(),
    };
    complete_address_stage(operation, sequence, address, result, context)
}

#[inline(never)]
fn publish_closed_report(
    service: &file_service<'_, library_slots, native_source>,
    owner: client_identity,
    mode: u64,
    sequence: u64,
    acknowledged: u64,
) {
    let pending = report(service, owner, None, mode, sequence, acknowledged);
    assert!(pending[4..] == [16, 0, 0, 0, u64::MAX, 0]);
    check_mapping_scratch();
    write_report(pending);
}

#[inline(never)]
fn close_mapping_file(
    service: &mut file_service<'_, library_slots, native_source>,
    owner: client_identity,
    handle: descriptor_handle,
    snapshot: file_snapshot<'_, native_source>,
    before: &mapping_boundary,
    policy: startup_policy,
) -> ! {
    let sequence = before.request.sequence();
    let fd = before.request.arguments()[0] as u32;
    let mode = before.report[1];
    assert!(
        matches!(mode, 12..=last_scenario)
            && sequence == 16
            && before.request.number() == 3
            && fd == 3
            && handle.fd() == fd
            && handle.generation() == 1
            && before.context.sequence() == sequence
            && before.context.words[9] == 15
            && before.report[2..] == [16, 15, 10, 1, 3, 1, 832, 0]
    );
    let verify_open = |service: &file_service<'_, library_slots, native_source>| {
        mapping_file {
            service,
            owner,
            handle,
            snapshot,
            mode,
        }
        .preserved_report(sequence, 15, &before.report);
    };
    verify_open(service);
    write_report(before.report);
    // A rejected native publication leaves the exact descriptor and file
    // watermark retained. The next callback commits the real close result.
    for result in [1, 0] {
        let attempt = service.close(owner, sequence, handle, |effect| {
            assert!(effect == publication::closed { descriptor: fd });
            complete(sequence, result, 0, 0)
        });
        if result == 1 {
            assert!(attempt == Err(file_error::publication_rejected));
            verify_open(service);
        } else {
            assert!(attempt.is_ok());
        }
    }
    assert!(service.handle_for_fd(owner, fd) == Err(file_error::bad_descriptor));
    assert!(matches!(
        service.file(owner, handle),
        Err(file_error::stale_handle)
    ));
    let (mut next, mut context) = next_mapping_invocation(sequence, &before.context);
    publish_closed_report(service, owner, mode, next.sequence(), sequence);
    // Each later scenario acknowledges one more actual invocation after
    // descriptor close. Preserve the closed report at every boundary.
    // The final cat lifetime replays the same calls with a shorter input.
    let stop = mode.min(first_exit_scenario);
    for _ in 13..=stop {
        let acknowledged = next.sequence();
        (next, context) = complete_after_close(next, &context, policy, mode);
        publish_closed_report(service, owner, mode, next.sequence(), acknowledged);
    }
    // Earlier scenarios retire with the successor still pending.
    if mode >= first_exit_scenario {
        let exit = exit_group(next, context.words[9]).expect("unexpected loader exit");
        retire_with(next.sequence(), exit);
    }
    retire(next.sequence());
}

pub(super) fn run(
    mut current: invocation,
    path: &mut [u8; loader_policy::pathname_read_budget],
    first_path_length: usize,
    mode: u64,
    policy: startup_policy,
) -> ! {
    let initial = caller_context::query(current.sequence());
    assert_eq!(initial.words[9], 3);
    let owner = initial.owner();
    let source = native_source {
        binding: file_binding(),
        identity: initial.identity(),
    };
    let snapshot = file_snapshot::from_source(library_object, library_version, &source)
        .expect("invalid held file");
    let entries = [namespace_entry::new(library_name, snapshot).expect("invalid library entry")];
    let namespace =
        namespace::new(library_prefix, &entries).expect("invalid complete library scope");
    // The library service reserves 0..=2. Standard streams are separate.
    let mut service = file_service::<library_slots, native_source>::new(owner, initial.words[8], 3)
        .expect("invalid service identity");
    let mut handle = None;
    let mut acknowledged = initial.words[9];
    let mut context = initial;
    let mut first = true;
    for _ in 0..request_budget {
        assert_eq!(context.identity(), initial.identity());
        assert_eq!(context.words[9], acknowledged);
        let sequence = current.sequence();
        assert_eq!(context.sequence(), sequence);
        if sequence >= request_budget as u64 {
            write_report(report(
                &service,
                owner,
                handle,
                mode,
                sequence,
                acknowledged,
            ));
            retire(sequence);
        }
        let arguments = current.arguments();
        match current.number() {
            257 | 262
                if arguments[0] as u32 as i32 == -100
                    && if current.number() == 257 {
                        matches!(arguments[2] as u32, 0 | 0x80000)
                    } else {
                        arguments[3] as u32 == 0
                    } =>
            {
                let length = if first {
                    first_path_length
                } else {
                    match capture_path(sequence, arguments[1], path) {
                        Ok(length) => length,
                        Err(read_error::inaccessible) => {
                            return_result(sequence, (-14i64) as u64);
                            acknowledged = sequence;
                            current = request();
                            context = caller_context::query(current.sequence());
                            first = false;
                            continue;
                        }
                        Err(read_error::unsupported) => {
                            write_report(report(
                                &service,
                                owner,
                                handle,
                                mode,
                                sequence,
                                acknowledged,
                            ));
                            retire(sequence);
                        }
                    }
                };
                if current.number() == 262 {
                    if !loader_policy::metadata_path_is_absent(&namespace, &path[..length]) {
                        write_report(report(
                            &service,
                            owner,
                            handle,
                            mode,
                            sequence,
                            acknowledged,
                        ));
                        retire(sequence);
                    }
                    return_result(sequence, (-2i64) as u64);
                    acknowledged = sequence;
                } else {
                    let opened = service.open(
                        owner,
                        sequence,
                        &namespace,
                        &path[..length],
                        arguments[2] as u32 & 0x80000 != 0,
                        |event| {
                            if let publication::opened { descriptor } = event {
                                let outcome = complete(sequence, u64::from(descriptor), 0, 0);
                                if outcome == publication_result::committed {
                                    acknowledged = sequence;
                                }
                                outcome
                            } else {
                                publication_result::unknown
                            }
                        },
                    );
                    match opened {
                        Ok(opened) => handle = Some(opened),
                        Err(file_error::not_found) => {
                            return_result(sequence, (-2i64) as u64);
                            acknowledged = sequence;
                        }
                        Err(file_error::unsupported_path | file_error::out_of_scope) => {
                            write_report(report(
                                &service,
                                owner,
                                handle,
                                mode,
                                sequence,
                                acknowledged,
                            ));
                            retire(sequence);
                        }
                        Err(_) => panic!("file open publication failed"),
                    }
                }
            }
            0 | 17 if current.number() == 0 || arguments[3] <= i64::MAX as u64 => {
                let positional = current.number() == 17;
                let stage_fault = mode == if positional { 3 } else { 1 };
                let unknown_fault = mode == if positional { 4 } else { 2 };
                let selected = service
                    .handle_for_fd(owner, arguments[0] as u32)
                    .expect("read descriptor not opened");
                let before = report(
                    &service,
                    owner,
                    Some(selected),
                    mode,
                    sequence,
                    acknowledged,
                );
                let source_offset = if positional { arguments[3] } else { before[8] };
                fill_source_buffer(0);
                let outcome = {
                    // SAFETY: One native thread exclusively owns this BSS
                    // buffer. No other Rust reference exists; the provider's
                    // mutable borrow is passed to op23, then the callback only
                    // borrows immutable bytes until delayed acknowledgement.
                    let scratch = unsafe {
                        core::slice::from_raw_parts_mut(
                            source_buffer(),
                            source_read::source_chunk_limit,
                        )
                    };
                    let publish = |event: publication<'_>| {
                        let publication::read {
                            descriptor,
                            offset,
                            bytes,
                        } = event
                        else {
                            return publication_result::unknown;
                        };
                        if descriptor != selected.fd() || offset != source_offset {
                            return publication_result::unknown;
                        }
                        file_delivery {
                            sequence,
                            destination: arguments[1],
                            result: bytes.len() as u64,
                            stage_fault,
                            unknown_fault,
                            before: &before,
                            acknowledged: &mut acknowledged,
                        }
                        .publish(bytes)
                    };
                    if positional {
                        service.read_at_into(
                            owner,
                            sequence,
                            selected,
                            source_offset,
                            arguments[2],
                            source_read::source_chunk_limit,
                            &mut context,
                            scratch,
                            publish,
                        )
                    } else {
                        service.read_into(
                            owner,
                            sequence,
                            selected,
                            arguments[2],
                            source_read::source_chunk_limit,
                            &mut context,
                            scratch,
                            publish,
                        )
                    }
                };
                // The callback and scratch borrows have ended. Physical
                // zeroing here cannot alias a still-live publication slice.
                fill_source_buffer(0);
                check_source_buffer(0, 0);
                if unknown_fault && outcome == Err(file_error::publication_unknown) {
                    assert!(service.is_fenced() && service.open_count() == 0);
                    assert_eq!(service.last_sequence(), before[4]);
                    assert_eq!(acknowledged, sequence);
                    expected_fault(report(
                        &service,
                        owner,
                        Some(selected),
                        mode,
                        sequence,
                        acknowledged,
                    ));
                }
                outcome.expect("file read publication failed");
                if positional {
                    assert_eq!(service.offset(owner, selected), Ok(before[8]));
                    assert_eq!(service.last_sequence(), sequence);
                }
                handle = Some(selected);
            }
            5 => {
                let selected = service
                    .handle_for_fd(owner, arguments[0] as u32)
                    .expect("metadata descriptor not opened");
                let before = report(
                    &service,
                    owner,
                    Some(selected),
                    mode,
                    sequence,
                    acknowledged,
                );
                fill_source_buffer(0);
                let outcome = {
                    // SAFETY: The same exclusively owned 4 KiB BSS scratch is
                    // available after earlier callbacks end. This callback
                    // encodes only its first 144 bytes and retains that borrow
                    // through delayed completion; no source provider runs.
                    let scratch =
                        unsafe { core::slice::from_raw_parts_mut(source_buffer(), stat_size) };
                    service.metadata(owner, sequence, selected, |metadata| {
                        if metadata.object() != snapshot.object()
                            || metadata.version() != snapshot.version()
                            || metadata.byte_length() != snapshot.byte_length()
                        {
                            return publication_result::unknown;
                        }
                        if !encode_stat(metadata, scratch) {
                            return publication_result::rejected;
                        }
                        metadata_admission_probes(sequence, scratch.as_ptr() as u64);
                        file_delivery {
                            sequence,
                            destination: arguments[1],
                            result: 0,
                            stage_fault: mode == 5,
                            unknown_fault: mode == 6,
                            before: &before,
                            acknowledged: &mut acknowledged,
                        }
                        .publish(scratch)
                    })
                };
                // The callback no longer borrows encoded bytes, so volatile
                // clearing cannot alias a suspended publication slice.
                fill_source_buffer(0);
                check_source_buffer(0, 0);
                if mode == 6 && outcome == Err(file_error::publication_unknown) {
                    assert!(service.is_fenced() && service.open_count() == 0);
                    assert_eq!(service.last_sequence(), before[4]);
                    assert_eq!(acknowledged, sequence);
                    expected_fault(report(
                        &service,
                        owner,
                        Some(selected),
                        mode,
                        sequence,
                        acknowledged,
                    ));
                }
                outcome.expect("file metadata publication failed");
                assert_eq!(service.offset(owner, selected), Ok(before[8]));
                assert_eq!(service.last_sequence(), sequence);
                handle = Some(selected);
            }
            _ => {
                let before = report(&service, owner, handle, mode, sequence, acknowledged);
                write_report(before);
                if matches!(mode, 0 | 7..=last_scenario)
                    && let Some(mapping) = handle.and_then(|selected| {
                        loader_mapping_policy::first_file_mapping(
                            current,
                            source.binding,
                            &service,
                            owner,
                            selected,
                            snapshot,
                        )
                    })
                {
                    let file = mapping_file {
                        service: &service,
                        owner,
                        handle: handle.unwrap(),
                        snapshot,
                        mode,
                    };
                    mapping_preparation_probes(mapping);
                    assert!(caller_context::query(sequence) == context);
                    let mapping_handle = mapping_lifetime_probes(mapping, &context, source.binding);
                    file.preserved_report(sequence, acknowledged, &before);
                    commit_scalar_reply(sequence, mapping.base(), 0);
                    acknowledged = sequence;
                    (current, _) = next_mapping_invocation(acknowledged, &initial);
                    resumed_mapping_refusal_probes(mapping, mapping_handle, current.sequence());
                    // The original scenarios stop at this new boundary.
                    // Scenarios from 8 onward select the observed Linux RX request.
                    let after = file.next_report(current.sequence(), acknowledged, &before);
                    if matches!(mode, 8..=last_scenario) {
                        let retained =
                            source_mapping_execute::source_mapping_retained_context::new(
                                mapping,
                                source.binding,
                                mapping_handle,
                            )
                            .expect("invalid retained mapping observations");
                        let execute = loader_execute_policy::executable_file_mapping(
                            current,
                            source.binding,
                            retained,
                            &service,
                            owner,
                            handle.unwrap(),
                            snapshot,
                        )
                        .expect("unrecognized executable Linux mapping");
                        stage_mapping(
                            &staged_mapping {
                                operation: source_mapping_execute::source_mapping_execute_operation,
                                words: execute.words(),
                                base: execute.base(),
                                pages: execute.page_count(),
                                bytes: execute.byte_length(),
                            },
                            current.sequence(),
                        );
                        mapping_completion_refusal(
                            current.sequence(),
                            execute.base() + source_mapping::page_size,
                        );
                        assert!(file.report(current.sequence(), acknowledged) == after);
                        commit_scalar_reply(current.sequence(), execute.base(), 0);
                        acknowledged = current.sequence();
                        (current, context) = next_mapping_invocation(acknowledged, &initial);
                        let next = file.next_report(current.sequence(), acknowledged, &before);
                        if matches!(mode, 9..=last_scenario) {
                            assert_eq!(acknowledged, execute.sequence());
                            // Retain the actual RO invocation across its delayed
                            // acknowledgement, before request() replaces current.
                            let readonly = current;
                            let result = loader_readonly_policy::readonly_file_mapping(
                                readonly,
                                retained,
                                execute,
                                &service,
                                owner,
                                handle.unwrap(),
                                snapshot,
                            )
                            .expect("unrecognized retained read-only Linux mapping");
                            write_report(next);
                            readonly_completion_probes(
                                current.sequence(),
                                mapping.sequence(),
                                execute.sequence(),
                                result,
                            );
                            assert!(caller_context::query(current.sequence()) == context);
                            assert!(file.report(current.sequence(), acknowledged) == next);
                            check_mapping_scratch();
                            // Userspace selects the exact Linux result. The
                            // ordinary native completion independently binds
                            // fresh authority and revalidates the whole retained
                            // composition; no range or new opcode is submitted.
                            commit_scalar_reply(current.sequence(), result, 0);
                            acknowledged = current.sequence();
                            (current, context) = next_mapping_invocation(acknowledged, &initial);
                            // This is an actual stale replay under the next
                            // pending invocation, not a second completion of
                            // the already consumed scheduler capability.
                            mapping_completion_refusal(acknowledged, result);
                            let terminal =
                                file.next_report(current.sequence(), acknowledged, &before);
                            check_mapping_scratch();
                            if matches!(mode, 10..=last_scenario) {
                                let writable_invocation = current;
                                let writable_history =
                                    loader_writable_policy::writable_mapping_history::new(
                                        execute,
                                        readonly,
                                        result,
                                        acknowledged,
                                    );
                                let writable = loader_writable_policy::writable_file_mapping(
                                    writable_invocation,
                                    retained,
                                    writable_history,
                                    &service,
                                    owner,
                                    handle.unwrap(),
                                    snapshot,
                                )
                                .expect("unrecognized retained writable Linux mapping");
                                // The file interval is one page before the
                                // destination interval; staging must retain both.
                                assert_eq!(writable.source_offset(), 0x1ff000);
                                assert_eq!(writable.destination_offset(), 0x200000);
                                assert_eq!(writable.page_count(), 6);
                                let after_write = complete_staged_mapping(
                                    &file,
                                    &mapping_boundary {
                                        request: writable_invocation,
                                        context,
                                        report: terminal,
                                    },
                                    &staged_mapping {
                                        operation:
                                            source_mapping_write::source_mapping_write_operation,
                                        words: writable.words(),
                                        base: writable.base(),
                                        pages: writable.page_count(),
                                        bytes: writable.byte_length(),
                                    },
                                );
                                if matches!(mode, 11..=last_scenario) {
                                    let zero = loader_zero_policy::zero_backed_mapping(
                                        after_write.request,
                                        retained,
                                        loader_zero_policy::zero_mapping_history::new(
                                            writable_history,
                                            writable_invocation,
                                            writable,
                                            writable.base(),
                                            after_write.context.words[9],
                                        ),
                                        &service,
                                        owner,
                                        file.handle,
                                        snapshot,
                                    )
                                    .expect("unrecognized retained anonymous Linux mapping");
                                    assert_eq!(
                                        (
                                            zero.first_page(),
                                            zero.page_count(),
                                            zero.replaced_page_count(),
                                            zero.newly_populated_page_count(),
                                        ),
                                        (518, 13, 2, 11)
                                    );
                                    let after_zero = complete_staged_mapping(
                                        &file,
                                        &after_write,
                                        &staged_mapping {
                                            operation:
                                                source_mapping_zero::source_mapping_zero_operation,
                                            words: zero.words(),
                                            base: zero.base(),
                                            pages: zero.page_count(),
                                            bytes: zero.rounded_byte_length(),
                                        },
                                    );
                                    if matches!(mode, 12..=last_scenario) {
                                        let selected = file.handle;
                                        close_mapping_file(
                                            &mut service,
                                            owner,
                                            selected,
                                            snapshot,
                                            &after_zero,
                                            policy,
                                        );
                                    }
                                    // The next actual invocation remains pending.
                                    write_report(after_zero.report);
                                    retire(after_zero.request.sequence());
                                }
                                // Scenario 10 still retires the raw pending boundary.
                                write_report(after_write.report);
                                retire(after_write.request.sequence());
                            }
                            // Capture the real boundary14 without interpreting
                            // its syscall number, arguments or instruction source.
                            write_report(terminal);
                            retire(current.sequence());
                        }
                        // Scenario8 still captures boundary13 and retires it
                        // without examining its syscall, arguments or pathname.
                        write_report(next);
                        retire(current.sequence());
                    }
                    if mode == 7 {
                        expected_fault(after);
                    }
                    write_report(after);
                    retire(current.sequence());
                }
                retire(sequence);
            }
        }
        first = false;
        current = request();
        assert!(current.sequence() > sequence);
        context = caller_context::query(current.sequence());
    }
    write_report(report(
        &service,
        owner,
        handle,
        mode,
        current.sequence(),
        acknowledged,
    ));
    retire(current.sequence())
}
