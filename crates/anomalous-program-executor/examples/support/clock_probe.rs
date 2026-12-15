use anomalous_program_executor::{clock_request, execution, monotonic_clock, service_error};
use anomalous_program_flow::program;
use anomalous_program_manifest::error;
use std::{env, fmt::Write};

use super::probe;

pub(super) struct provider {
    readings: Option<[Result<i64, service_error>; 2]>,
    requests: Vec<([u8; 32], usize)>,
}

impl provider {
    pub(super) fn from_environment() -> Result<Self, Box<dyn std::error::Error>> {
        let mode = match env::var("ANOMALOUS_PROBE_CLOCK_MODE") {
            Ok(mode) => mode,
            Err(env::VarError::NotPresent) => "increasing".to_owned(),
            Err(error) => return Err(error.into()),
        };
        let refused = Err(service_error::refused);
        let readings = match mode.as_str() {
            "increasing" => Some([Ok(-7), Ok(9)]),
            "equal" => Some([Ok(-7), Ok(-7)]),
            "backwards" => Some([Ok(-7), Ok(-8)]),
            "refuse-first" => Some([refused, Ok(9)]),
            "refuse-second" => Some([Ok(-7), refused]),
            "absent" => None,
            _ => return Err("unknown clock probe mode".into()),
        };
        Ok(Self {
            readings,
            requests: Vec::new(),
        })
    }

    pub(super) fn enabled(&self) -> bool {
        self.readings.is_some()
    }
}

impl monotonic_clock for provider {
    fn read(&mut self, request: clock_request) -> Result<i64, service_error> {
        let index = self.requests.len();
        self.requests
            .push((request.edition_identity(), request.sequence()));
        self.readings
            .as_ref()
            .and_then(|readings| readings.get(index))
            .copied()
            .unwrap_or(Err(service_error::refused))
    }
}

pub(super) fn refused(status: &str, error: error) {
    probe::refused_with_fields(
        status,
        error,
        format_args!(",\"required_services\":null,\"granted_services\":null,\"clock_requests\":[]"),
    );
}

pub(super) fn report(
    program: &program<'_>,
    result: execution,
    output: &probe::recorder,
    clock: &provider,
    required: u64,
    granted: u64,
) {
    let mut requests = String::new();
    for (index, (identity, sequence)) in clock.requests.iter().enumerate() {
        assert_eq!(*identity, result.edition_identity);
        assert_eq!(*sequence, index + 1);
        if index != 0 {
            requests.push(',');
        }
        write!(requests, "{{\"sequence\":{sequence},\"edition_sha256\":\"")
            .expect("write to String");
        for byte in identity {
            write!(requests, "{byte:02x}").expect("write to String");
        }
        requests.push_str("\"}");
    }
    probe::report_with_fields(
        program,
        result,
        output,
        format_args!(
            ",\"required_services\":{required},\"granted_services\":{granted},\"clock_requests\":[{requests}]"
        ),
    );
}
