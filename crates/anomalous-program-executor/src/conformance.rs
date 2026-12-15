//! Opt-in host-only semantic experiments over complete, unchanged raw editions.
//! This entry cannot produce or substitute for production manifest admission.

use crate::{console_sink, execution, flow};
#[cfg(not(target_os = "none"))]
use crate::{entropy_provider, monotonic_clock, time_provider};
use anomalous_program_flow::conformance::checked_edition;

/// Execute a raw validation witness using bounded dispatch and the supplied
/// console sink. This route allows raw editions without authored intent.
/// This API grants no native task authority and is unavailable for freestanding
/// targets. A raw witness cannot be passed to the production entry:
///
/// ```compile_fail
/// use anomalous_program_executor::{console_sink, flow};
/// use anomalous_program_flow::conformance::checked_edition;
/// fn cannot_admit<'a>(checked: &checked_edition<'a, '_>,
///     workspace: &mut flow::execution_workspace<'a>, sink: &mut impl console_sink) {
///     flow::execute(checked, flow::limits::default(), workspace, sink);
/// }
/// ```
pub fn execute<'a>(
    checked: &checked_edition<'a, '_>,
    budget: flow::limits,
    workspace: &mut flow::execution_workspace<'a>,
    sink: &mut impl console_sink,
) -> execution {
    flow::execute_checked(
        checked.program(),
        checked.identity(),
        checked.granted_services(),
        budget,
        workspace,
        flow::services::console(sink),
    )
}

/// Execute a raw host validation witness with a supplied monotonic clock.
/// The witness must grant clock access before any provider request is issued.
#[cfg(not(target_os = "none"))]
pub fn execute_with_clock<'a>(
    checked: &checked_edition<'a, '_>,
    budget: flow::limits,
    workspace: &mut flow::execution_workspace<'a>,
    sink: &mut impl console_sink,
    clock: &mut impl monotonic_clock,
) -> execution {
    flow::execute_checked(
        checked.program(),
        checked.identity(),
        checked.granted_services(),
        budget,
        workspace,
        flow::services::clock(sink, clock),
    )
}

/// Execute a raw host witness with an explicit wall-clock and sleep provider.
#[cfg(not(target_os = "none"))]
pub fn execute_with_time<'a>(
    checked: &checked_edition<'a, '_>,
    budget: flow::limits,
    workspace: &mut flow::execution_workspace<'a>,
    sink: &mut impl console_sink,
    time: &mut impl time_provider,
) -> execution {
    flow::execute_checked(
        checked.program(),
        checked.identity(),
        checked.granted_services(),
        budget,
        workspace,
        flow::services::time(sink, time),
    )
}

/// Execute a raw host witness with an explicit source of entropy.
#[cfg(not(target_os = "none"))]
pub fn execute_with_entropy<'a>(
    checked: &checked_edition<'a, '_>,
    budget: flow::limits,
    workspace: &mut flow::execution_workspace<'a>,
    sink: &mut impl console_sink,
    entropy: &mut impl entropy_provider,
) -> execution {
    flow::execute_checked(
        checked.program(),
        checked.identity(),
        checked.granted_services(),
        budget,
        workspace,
        flow::services::entropy(sink, entropy),
    )
}

/// Execute a raw host witness with an explicit provider for one file leaf.
#[cfg(not(target_os = "none"))]
pub fn execute_with_file<'a>(
    checked: &checked_edition<'a, '_>,
    budget: flow::limits,
    workspace: &mut flow::execution_workspace<'a>,
    sink: &mut impl console_sink,
    scope: crate::file_scope<'_>,
    file: &mut impl crate::file_provider,
) -> execution {
    flow::execute_checked(
        checked.program(),
        checked.identity(),
        checked.granted_services(),
        budget,
        workspace,
        flow::services::file(sink, scope, file),
    )
}
