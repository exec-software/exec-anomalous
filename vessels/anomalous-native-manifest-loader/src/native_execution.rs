//! Admitted execution for the separate opt-in native vessel.

#[cfg(not(feature = "native_setup_bridge"))]
use super::native_console;
#[cfg(feature = "native_renderer_preferences")]
use super::native_setup_bridge::route;
use super::{put_u32, put_u64};
#[cfg(not(feature = "native_setup_bridge"))]
use anomalous_native_runtime::console_writer;
use anomalous_native_runtime::{execution_report as wire, program_descriptor, service};
use anomalous_program_executor::error;
#[cfg(all(feature = "native_setup", not(feature = "native_setup_state")))]
use anomalous_program_executor::flow::execute;
#[cfg(all(
    feature = "native_setup_completion",
    not(feature = "native_setup_bridge")
))]
use anomalous_program_executor::flow::execute_with_setup_completion as execute;
#[cfg(any(
    feature = "native_setup_bridge",
    all(
        feature = "native_setup_state",
        not(feature = "native_setup_completion")
    )
))]
use anomalous_program_executor::flow::execute_with_setup_state as execute;
#[cfg(feature = "native_setup")]
use anomalous_program_executor::flow::{execution_workspace, limits};
#[cfg(not(feature = "native_setup_bridge"))]
use anomalous_program_executor::{console_request, console_sink, service_error};
#[cfg(not(feature = "native_setup"))]
use anomalous_program_executor::{execute, limits};
#[cfg(feature = "native_setup")]
use anomalous_program_flow::admitted_program;
#[cfg(all(feature = "native_setup", not(feature = "native_setup_state")))]
use anomalous_program_flow::setup_response;
#[cfg(all(
    feature = "native_setup_completion",
    not(feature = "native_setup_bridge")
))]
use anomalous_program_flow::setup_response::completion as setup_response;
#[cfg(any(
    feature = "native_setup_bridge",
    all(
        feature = "native_setup_state",
        not(feature = "native_setup_completion")
    )
))]
use anomalous_program_flow::setup_response::state as setup_response;
#[cfg(not(feature = "native_setup"))]
use anomalous_program_manifest::{admit, admitted_edition};
use anomalous_program_manifest::{authority, error as manifest_error};

pub(super) use wire::report_bytes;

pub(super) struct policy {
    ceiling: u64,
    fuel: usize,
    #[cfg(feature = "native_renderer_preferences")]
    route: route,
    #[cfg(feature = "native_renderer_sidebar")]
    extended_reply: bool,
}

impl policy {
    #[cfg(feature = "native_renderer_preferences")]
    pub(super) fn from_renderer(startup: &program_descriptor, grants: u64, route: route) -> Self {
        let (read_grant, read_authority, fuel, argument): (u64, u64, u64, &[u8]) = match route {
            route::setup => return Self::from_startup(startup, grants),
            #[cfg(feature = "native_renderer_baseline")]
            route::save => {
                assert_eq!(
                    startup.arguments(),
                    anomalous_native_runtime::renderer_bridge::save_arguments
                );
                assert_eq!(startup.granted_services(), service::file_read);
                // A reply-only descriptor cannot supply either input. Refuse
                // the edition before it can run even a single instruction.
                return Self {
                    ceiling: u64::from(
                        grants == service::file_read | service::conversation_update_bridge,
                    ),
                    fuel: wire::save_fuel as usize,
                    route,
                    extended_reply: true,
                };
            }
            route::appearance => (
                service::appearance_state_read,
                authority::appearance_state_read,
                wire::appearance_fuel,
                b"fuel=4096",
            ),
            #[cfg(feature = "native_renderer_desktop")]
            route::desktop => (
                service::desktop_state_read,
                authority::desktop_state_read,
                wire::desktop_fuel,
                b"fuel=65536",
            ),
            #[cfg(feature = "native_renderer_sidebar")]
            route::sidebar => (
                service::sidebar_state_read,
                authority::sidebar_state_read,
                wire::sidebar_fuel,
                b"fuel=65536",
            ),
            #[cfg(feature = "native_renderer_conversation")]
            route::conversation => (
                service::conversation_state_read,
                authority::conversation_state_read,
                wire::conversation_fuel,
                anomalous_native_runtime::renderer_bridge::conversation_arguments,
            ),
        };
        assert_eq!(startup.granted_services(), service::file_read);
        #[cfg(feature = "native_renderer_sidebar")]
        let extended_reply = matches!(route, route::desktop | route::sidebar)
            && startup.arguments() == anomalous_native_runtime::renderer_bridge::extended_arguments;
        #[cfg(feature = "native_renderer_persistence")]
        let extended_reply = extended_reply
            || (route == route::conversation
                && startup.arguments()
                    == anomalous_native_runtime::renderer_bridge::selected_arguments);
        #[cfg(not(feature = "native_renderer_sidebar"))]
        let extended_reply = false;
        if !extended_reply {
            assert_eq!(startup.arguments(), argument);
        }
        let mut ceiling = 0;
        if grants & read_grant != 0 {
            ceiling |= read_authority;
        }
        if grants & service::renderer_reply_write != 0 {
            ceiling |= authority::console_write;
        }
        Self {
            ceiling,
            fuel: fuel as usize,
            route,
            #[cfg(feature = "native_renderer_sidebar")]
            extended_reply,
        }
    }
    pub(super) fn from_startup(
        startup: &program_descriptor,
        #[cfg(all(
            feature = "native_setup_state",
            not(any(feature = "native_setup_completion", feature = "native_setup_bridge"))
        ))]
        state_granted: bool,
        #[cfg(any(feature = "native_setup_completion", feature = "native_setup_bridge"))]
        setup_grants: u64,
    ) -> Self {
        let grants = startup.granted_services();
        #[cfg(not(feature = "native_setup_bridge"))]
        assert_eq!(
            grants,
            service::file_read | (grants & service::console_write)
        );
        #[cfg(feature = "native_setup_bridge")]
        assert_eq!(grants, service::file_read);
        #[cfg(not(feature = "native_setup_bridge"))]
        let ceiling = if grants & service::console_write != 0 {
            authority::console_write
        } else {
            0
        };
        #[cfg(all(
            feature = "native_setup_state",
            not(any(feature = "native_setup_completion", feature = "native_setup_bridge"))
        ))]
        let ceiling = ceiling
            | if state_granted {
                authority::setup_state_read
            } else {
                0
            };
        #[cfg(feature = "native_setup_bridge")]
        let ceiling = if setup_grants & service::renderer_reply_write != 0 {
            authority::console_write
        } else {
            0
        } | if setup_grants & service::setup_state_read != 0 {
            authority::setup_state_read
        } else {
            0
        };
        #[cfg(all(
            feature = "native_setup_completion",
            not(feature = "native_setup_bridge")
        ))]
        let ceiling = ceiling
            | if setup_grants & service::setup_state_read != 0 {
                authority::setup_state_read
            } else {
                0
            }
            | if setup_grants & service::setup_state_write != 0 {
                authority::setup_state_write
            } else {
                0
            }
            | if setup_grants & service::setup_clock_read != 0 {
                authority::wall_clock_read
            } else {
                0
            };
        let fuel = match startup.arguments() {
            #[cfg(not(feature = "native_setup"))]
            b"fuel=64" => 64,
            #[cfg(not(feature = "native_setup"))]
            b"fuel=2" => 2,
            #[cfg(any(
                feature = "native_setup_bridge",
                all(feature = "native_setup", not(feature = "native_setup_completion"))
            ))]
            b"fuel=2048" => wire::setup_fuel as usize,
            #[cfg(all(
                feature = "native_setup_completion",
                not(feature = "native_setup_bridge")
            ))]
            b"fuel=4096" => wire::setup_completion_fuel as usize,
            _ => panic!("native execution fuel argument"),
        };
        Self {
            ceiling,
            fuel,
            #[cfg(feature = "native_renderer_preferences")]
            route: route::setup,
            #[cfg(feature = "native_renderer_sidebar")]
            extended_reply: false,
        }
    }
}

#[cfg(not(feature = "native_setup_bridge"))]
struct scoped_console<'a> {
    identity: [u8; 32],
    writer: Option<console_writer<native_console<'a>>>,
    bytes: usize,
}

#[cfg(not(feature = "native_setup_bridge"))]
impl console_sink for scoped_console<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        let writer = self.writer.as_mut().ok_or(service_error::refused)?;
        if request.edition_identity() != self.identity
            || request.sequence() as u64 != writer.written() + 1
        {
            return Err(service_error::refused);
        }
        writer
            .write(request.bytes())
            .map_err(|_| service_error::refused)?;
        self.bytes += request.bytes().len();
        Ok(())
    }
}

pub(super) fn run(
    image: &[u8],
    #[cfg(not(feature = "native_setup_bridge"))] startup: &program_descriptor,
    policy: policy,
    report: &mut [u8],
    scratch: &mut [u8],
    (read_calls, read_bytes): (u64, u64),
    #[cfg(feature = "native_setup")] arenas: super::setup_storage::arenas<'_>,
) {
    assert_eq!(report.len(), wire::report_bytes);
    assert!(scratch.len() >= wire::output_budget as usize);
    report.fill(0);
    report[..8].copy_from_slice(wire::magic);
    report[wire::offset::version..wire::offset::version + 2]
        .copy_from_slice(&wire::version.to_le_bytes());
    report[wire::offset::length..wire::offset::length + 2]
        .copy_from_slice(&(wire::report_bytes as u16).to_le_bytes());
    put_u64(report, wire::offset::ceiling, policy.ceiling);
    // Validated package and fuel bounds keep every narrow telemetry word in range.
    put_u32(report, wire::offset::image_length, image.len() as u32);
    put_u32(report, wire::offset::read_calls, read_calls as u32);
    put_u32(report, wire::offset::read_bytes, read_bytes as u32);
    put_u32(report, wire::offset::fuel, policy.fuel as u32);

    #[cfg(feature = "native_setup")]
    let (validation_storage, execution_storage) = super::setup_storage::split(arenas.workspaces);
    #[cfg(feature = "native_setup")]
    let validation = super::setup_storage::validation(validation_storage);
    #[cfg(all(feature = "native_setup", not(feature = "native_renderer_preferences")))]
    let admission = setup_response::admit(image, policy.ceiling, validation);
    #[cfg(feature = "native_renderer_preferences")]
    let admission = match policy.route {
        route::setup => setup_response::admit(image, policy.ceiling, validation),
        #[cfg(feature = "native_renderer_baseline")]
        route::save => anomalous_program_flow::preference_response::conversation_save::admit(
            image,
            policy.ceiling,
            validation,
        ),
        route::appearance => anomalous_program_flow::preference_response::appearance::admit(
            image,
            policy.ceiling,
            validation,
        ),
        #[cfg(feature = "native_renderer_desktop")]
        route::desktop => anomalous_program_flow::preference_response::desktop::admit(
            image,
            policy.ceiling,
            validation,
        ),
        #[cfg(feature = "native_renderer_sidebar")]
        route::sidebar => anomalous_program_flow::preference_response::sidebar::admit(
            image,
            policy.ceiling,
            validation,
        ),
        #[cfg(feature = "native_renderer_conversation")]
        route::conversation => anomalous_program_flow::preference_response::conversation::admit(
            image,
            policy.ceiling,
            validation,
        ),
    };
    #[cfg(not(feature = "native_setup"))]
    let admission = admit(image, policy.ceiling);
    let witness = match admission {
        Ok(witness) => witness,
        Err(failure) => {
            put_u32(
                report,
                wire::offset::status,
                wire::status::admission_refused,
            );
            put_u32(report, wire::offset::reason, admission_reason(failure));
            return;
        }
    };
    execute_admitted(
        &witness,
        #[cfg(not(feature = "native_setup_bridge"))]
        startup,
        policy,
        report,
        scratch,
        #[cfg(feature = "native_setup")]
        super::setup_storage::execution(execution_storage),
        #[cfg(feature = "native_setup_state")]
        arenas.state,
    );
}

// Keep the machine's storage below a distinct call boundary. Manifest
// derivation may use its own large stack frame before a witness is available.
#[inline(never)]
fn execute_admitted<'a>(
    #[cfg(not(feature = "native_setup"))] witness: &admitted_edition<'a>,
    #[cfg(feature = "native_setup")] witness: &admitted_program<'a, '_>,
    #[cfg(not(feature = "native_setup_bridge"))] startup: &program_descriptor,
    policy: policy,
    report: &mut [u8],
    scratch: &mut [u8],
    #[cfg(feature = "native_setup")] workspace: &mut execution_workspace<'a>,
    #[cfg(feature = "native_setup_bridge")] state: super::native_setup_bridge::transport<'_>,
    #[cfg(all(
        feature = "native_setup_completion",
        not(feature = "native_setup_bridge")
    ))]
    state: super::native_setup_completion::transport<'_>,
    #[cfg(all(
        feature = "native_setup_state",
        not(any(feature = "native_setup_completion", feature = "native_setup_bridge"))
    ))]
    state: super::native_setup_state::transport<'_>,
) {
    #[cfg(feature = "native_renderer_preferences")]
    let route = policy.route;
    #[cfg(not(feature = "native_renderer_preferences"))]
    let output_bytes = wire::output_budget as usize;
    #[cfg(feature = "native_renderer_preferences")]
    let output_bytes = match route {
        route::setup => wire::output_budget,
        route::appearance => wire::appearance_output_budget,
        #[cfg(feature = "native_renderer_sidebar")]
        route::desktop | route::sidebar if policy.extended_reply => wire::extended_output_budget,
        #[cfg(feature = "native_renderer_desktop")]
        route::desktop => wire::desktop_output_budget,
        #[cfg(feature = "native_renderer_sidebar")]
        route::sidebar => wire::sidebar_output_budget,
        #[cfg(feature = "native_renderer_persistence")]
        route::conversation if policy.extended_reply => {
            if cfg!(feature = "native_renderer_baseline") {
                wire::baseline_output_budget
            } else {
                wire::persistence_output_budget
            }
        }
        #[cfg(feature = "native_renderer_baseline")]
        route::save => wire::save_output_budget,
        #[cfg(feature = "native_renderer_conversation")]
        route::conversation => wire::conversation_output_budget,
    } as usize;
    #[cfg(feature = "native_setup_bridge")]
    let mut sink = super::native_setup_bridge::staged_reply::new(
        witness.identity(),
        state.reply_grant(),
        scratch,
        #[cfg(feature = "native_renderer_preferences")]
        output_bytes,
    );
    #[cfg(not(feature = "native_setup_bridge"))]
    let mut sink = scoped_console {
        identity: witness.identity(),
        writer: if witness.granted_services() & authority::console_write != 0 {
            Some(
                console_writer::new(startup.console().unwrap(), native_console { scratch })
                    .unwrap(),
            )
        } else {
            None
        },
        bytes: 0,
    };
    let limits = limits {
        instructions: policy.fuel,
        #[cfg(feature = "native_setup")]
        frames: anomalous_program_executor::flow::maximum_frames,
        output_bytes,
    };
    #[cfg(not(feature = "native_renderer_preferences"))]
    let execution = execute(
        witness,
        limits,
        #[cfg(feature = "native_setup")]
        workspace,
        &mut sink,
        #[cfg(feature = "native_setup_state")]
        &mut state.bind(witness.identity()),
    );
    #[cfg(feature = "native_renderer_preferences")]
    let execution = match route {
        #[cfg(feature = "native_renderer_baseline")]
        route::save => state.with_save_inputs(|current, patch| {
            anomalous_program_executor::flow::execute_conversation_save(
                witness, limits, workspace, &mut sink, current, patch,
            )
        }),
        route::setup => execute(
            witness,
            limits,
            workspace,
            &mut sink,
            &mut state.bind(witness.identity()),
        ),
        route::appearance => anomalous_program_executor::flow::execute_with_preference_state(
            witness,
            limits,
            workspace,
            &mut sink,
            &mut state.bind_appearance(witness.identity()),
        ),
        #[cfg(feature = "native_renderer_sidebar")]
        route::desktop | route::sidebar if policy.extended_reply => {
            let mut reader = if route == route::desktop {
                state.bind_desktop(witness.identity())
            } else {
                state.bind_sidebar(witness.identity())
            };
            anomalous_program_executor::flow::execute_with_extended_preference_state(
                witness,
                limits,
                workspace,
                &mut sink,
                &mut reader,
            )
        }
        #[cfg(feature = "native_renderer_desktop")]
        route::desktop => anomalous_program_executor::flow::execute_with_preference_state(
            witness,
            limits,
            workspace,
            &mut sink,
            &mut state.bind_desktop(witness.identity()),
        ),
        #[cfg(feature = "native_renderer_sidebar")]
        route::sidebar => anomalous_program_executor::flow::execute_with_preference_state(
            witness,
            limits,
            workspace,
            &mut sink,
            &mut state.bind_sidebar(witness.identity()),
        ),
        #[cfg(feature = "native_renderer_persistence")]
        route::conversation if policy.extended_reply => {
            anomalous_program_executor::flow::execute_with_persistence_state(
                witness,
                limits,
                workspace,
                &mut sink,
                &mut state.bind_conversation(witness.identity()),
            )
        }
        #[cfg(feature = "native_renderer_conversation")]
        route::conversation => {
            anomalous_program_executor::flow::execute_with_extended_preference_state(
                witness,
                limits,
                workspace,
                &mut sink,
                &mut state.bind_conversation(witness.identity()),
            )
        }
    };
    assert_eq!(execution.edition_identity, witness.identity());
    #[cfg(feature = "native_setup_bridge")]
    let (outcome, calls, bytes) = {
        assert_eq!(execution.statistics.output_bytes, sink.bytes());
        sink.finish(execution.outcome)
    };
    #[cfg(not(feature = "native_setup_bridge"))]
    let (outcome, calls, bytes) = {
        assert_eq!(execution.statistics.output_bytes, sink.bytes);
        (
            execution.outcome,
            sink.writer.as_ref().map_or(0, console_writer::written),
            sink.bytes,
        )
    };
    assert!(calls <= execution.statistics.console_calls as u64);
    let (status, reason) = match outcome {
        Ok(result) => {
            put_u64(report, wire::offset::result, result as u64);
            (wire::status::returned, wire::reason::none)
        }
        Err(failure) => (wire::status::execution_refused, execution_reason(failure)),
    };
    put_u32(report, wire::offset::status, status);
    put_u32(report, wire::offset::reason, reason);
    put_u32(
        report,
        wire::offset::instructions,
        execution.statistics.instructions as u32,
    );
    put_u64(
        report,
        wire::offset::required_services,
        witness.required_services(),
    );
    put_u64(
        report,
        wire::offset::granted_services,
        witness.granted_services(),
    );
    put_u32(
        report,
        wire::offset::edition_length,
        witness.edition().len() as u32,
    );
    put_u32(report, wire::offset::console_calls, calls as u32);
    put_u32(report, wire::offset::console_bytes, bytes as u32);
    put_u32(report, wire::offset::line, execution.line as u32);
    report[wire::offset::identity..].copy_from_slice(&execution.edition_identity);
}

fn admission_reason(failure: manifest_error) -> u32 {
    match failure {
        manifest_error::edition => wire::reason::edition,
        manifest_error::syntax => wire::reason::syntax,
        manifest_error::unsupported => wire::reason::unsupported,
        manifest_error::intent => wire::reason::intent,
        manifest_error::limit => wire::reason::limit,
        manifest_error::image => wire::reason::image,
        manifest_error::encoding => wire::reason::encoding,
        manifest_error::version => wire::reason::version,
        manifest_error::profile => wire::reason::profile,
        manifest_error::layout => wire::reason::layout,
        manifest_error::identity => wire::reason::identity,
        manifest_error::mismatch => wire::reason::mismatch,
        manifest_error::ceiling => wire::reason::ceiling,
        manifest_error::output => wire::reason::output,
    }
}

fn execution_reason(failure: error) -> u32 {
    match failure {
        error::instruction_limit => wire::reason::instruction_limit,
        error::output_limit => wire::reason::output_limit,
        error::output_policy => wire::reason::output_policy,
        error::division_by_zero => wire::reason::division_by_zero,
        error::division_overflow => wire::reason::division_overflow,
        error::shift_count => wire::reason::shift_count,
        error::service => wire::reason::service,
        error::authority => wire::reason::authority,
        error::invalid_state => wire::reason::invalid_state,
        error::invalid_limits => wire::reason::invalid_limits,
        #[cfg(feature = "native_setup")]
        error::frame_limit => wire::reason::frame_limit,
        #[cfg(feature = "native_setup")]
        error::stack_limit => wire::reason::stack_limit,
        #[cfg(feature = "native_setup")]
        error::generated_fallthrough => wire::reason::generated_fallthrough,
        #[cfg(feature = "native_setup")]
        error::text_limit => wire::reason::text_limit,
        #[cfg(feature = "native_setup")]
        error::array_limit => wire::reason::array_limit,
        #[cfg(feature = "native_setup")]
        error::array_bounds => wire::reason::array_bounds,
        #[cfg(feature = "native_setup")]
        error::record_limit => wire::reason::record_limit,
        #[cfg(feature = "native_setup")]
        error::global_uninitialized => wire::reason::global_uninitialized,
        #[cfg(feature = "native_setup")]
        error::enum_shape => wire::reason::enum_shape,
        #[cfg(feature = "native_setup")]
        error::scalar_conversion => wire::reason::scalar_conversion,
        #[cfg(feature = "native_setup")]
        error::record_uninitialized => wire::reason::record_uninitialized,
        #[cfg(feature = "native_setup")]
        error::buffer_released => wire::reason::buffer_released,
        #[cfg(feature = "native_setup")]
        error::program_panic => wire::reason::program_panic,
        #[cfg(feature = "native_setup")]
        error::nildata_limit => wire::reason::nildata_limit,
        #[cfg(feature = "native_setup")]
        error::nildata_operation => wire::reason::nildata_operation,
        #[cfg(feature = "native_setup_completion")]
        error::setup_commit_unknown => wire::reason::setup_commit_unknown,
        #[cfg(any(not(feature = "native_setup"), not(target_os = "none")))]
        _ => panic!("unavailable native execution outcome"),
    }
}
