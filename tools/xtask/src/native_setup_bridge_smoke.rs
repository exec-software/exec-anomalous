//! Exact renderer setup and preference exchanges over COM2 on a disposable guest disk.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use super::*;
use anomalous_native_runtime::renderer_bridge::{self as wire, reply, request, status};
use native_durable_smoke as durable;
use native_setup_completion_smoke::{provision_readonly_fixture, write_artifact};
use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "native_renderer_baseline_smoke.rs"]
pub(super) mod baseline;
#[path = "native_renderer_conversation_smoke.rs"]
pub(super) mod conversation;
#[path = "native_renderer_desktop_smoke.rs"]
pub(super) mod desktop;
#[path = "native_renderer_persistence_smoke.rs"]
pub(super) mod persistence;
#[path = "native_renderer_preferences_smoke.rs"]
pub(super) mod preferences;
#[path = "native_renderer_sidebar_smoke.rs"]
pub(super) mod sidebar;

pub(super) const feature: &str = "native_setup_bridge_test";
const edition_fwcfg: &str = "opt/anomalous-renderer-setup";
const setup_envelope: &[u8] = br#"{"channel":"setup:get","args":[]}"#;
const ready_event: &str = "kernel.native_setup_bridge_test.ready";
const scenario_event: &str = "kernel.native_setup_bridge_test.scenario";
const passed_event: &str = "kernel.native_setup_bridge_test.passed";
const opened_event: &str = "kernel.native_setup_bridge_test.session_opened";
const grants_event: &str = "kernel.native_setup_bridge_test.session_grants";
const end_event: &str = "kernel.native_setup_bridge_test.session_end";

struct task_profile {
    image_bytes: u32,
    edition_bytes: u32,
    reads: u64,
    edition_sha: &'static str,
    fuel: u32,
    bootstrap: [u64; 2],
    ceiling: [u64; 2],
}

const setup: task_profile = task_profile {
    image_bytes: 42471,
    edition_bytes: 42272,
    reads: 11,
    edition_sha: "d616de941b2a8e519c0f9fd54830230c7590d5c3f6cd5da0be13b89206d35621",
    fuel: 2048,
    bootstrap: [10, 74],
    ceiling: [128, 129],
};
const media_bytes: usize = 1024 * 1024;

// Setup and renderer tasks use nine user tables. Derive the additional
// supervisor leaves from the built kernel, independently of COM1 evidence.
fn bridge_table_frames(image: &built_image) -> Result<u64, String> {
    Ok(9 + native_resident_table_frames(image)?)
}

fn ensure(condition: bool, detail: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(detail.into())
    }
}

fn setup_request(envelope: &[u8], id: u64) -> Result<request, String> {
    ensure(
        envelope == setup_envelope,
        "expected the canonical renderer setup:get envelope",
    )?;
    request::try_new(id, wire::setup_get)
        .map_err(|error| format!("create setup request: {error:?}"))
}

#[cfg(unix)]
fn new_directory(base: &Path, prefix: &str) -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("name setup bridge evidence: {error}"))?
        .as_nanos();
    let path = base.join(format!("{prefix}-{nonce}-{}", std::process::id()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .map_err(|error| format!("create private setup bridge directory: {error}"))?;
    Ok(path)
}

#[cfg(unix)]
struct socket_directory(PathBuf);
#[cfg(unix)]
impl Drop for socket_directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer setup bridge image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in [
        feature,
        conversation::feature,
        baseline::feature,
        "x86_64_native_renderer_baseline",
        "ANMCVOL2",
        "ANMCSLT2",
        "opt/anomalous-renderer-save",
        persistence::feature,
        "x86_64_native_renderer_persistence",
        "ANMCVOL1",
        "ANMCSLT1",
        conversation::edition_fwcfg,
        conversation::state_fwcfg,
        "x86_64_native_renderer_conversation",
        sidebar::feature,
        sidebar::edition_fwcfg,
        sidebar::state_fwcfg,
        "x86_64_native_renderer_sidebar",
        desktop::feature,
        desktop::edition_fwcfg,
        desktop::state_fwcfg,
        "x86_64_native_renderer_desktop",
        preferences::feature,
        preferences::edition_fwcfg,
        preferences::state_fwcfg,
        "x86_64_native_renderer_preferences",
        "native_setup_bridge_profile",
        "x86_64_native_setup_bridge",
        edition_fwcfg,
        "ANMRDY01",
        "ANMRQ001",
        "ANMRS001",
    ] {
        ensure(
            !symbols.contains(marker)
                && !bytes
                    .windows(marker.len())
                    .any(|part| part == marker.as_bytes()),
            format!("normal image contains renderer setup bridge marker {marker:?}"),
        )?;
    }
    Ok(())
}

// A service failure may be a normal NIL return with an application
// error or a refused execution. Their reports have different encodings.
#[derive(Clone, Copy)]
enum failure {
    malformed,
    unsupported_version,
    invalid_project,
    output,
    fuel,
}

impl failure {
    fn line(self) -> u32 {
        match self {
            Self::malformed => 14,
            Self::unsupported_version | Self::output => 15,
            Self::invalid_project => 17,
            Self::fuel => 47,
        }
    }

    fn result(self) -> Option<u64> {
        match self {
            Self::malformed => Some(42),
            Self::unsupported_version => Some(43),
            Self::invalid_project => Some(44),
            Self::output | Self::fuel => None,
        }
    }

    fn code(self) -> u32 {
        match self {
            Self::output => 0x102,
            Self::fuel => 0x101,
            _ => 0,
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Self::output => "output_limit",
            Self::fuel => "instruction_limit",
            _ => "none",
        }
    }
}

#[derive(Clone, Copy)]
struct exchange<'a> {
    label: &'static str,
    outgoing: [u8; wire::request_bytes],
    id: u64,
    method: u32,
    status: status,
    body: &'a [u8],
    snapshot: Option<&'a [u8]>,
    instructions: u32,
    failure: Option<failure>,
}

impl exchange<'_> {
    fn runs(self) -> bool {
        matches!(self.status, status::ok | status::service_failure)
    }

    fn profile(self) -> &'static task_profile {
        match self.method {
            wire::conversation_load => &conversation::profile,
            wire::sidebar_load => &sidebar::profile,
            wire::desktop_get => &desktop::profile,
            wire::appearance_get => &preferences::profile,
            _ => &setup,
        }
    }

    fn line(self) -> u32 {
        self.failure.map_or(12, failure::line)
    }

    fn result(self) -> Option<u64> {
        self.failure.map_or(Some(0), failure::result)
    }
}

#[cfg(unix)]
pub(super) fn smoke() -> Result<(), String> {
    build_and_inspect_normal_image()?;
    let image = build()?;
    let table_frames = bridge_table_frames(&image)?;
    let (package, absent) = native_setup_state_smoke::read_bridge_fixtures()?;
    let completed = setup_completion_proof::fixtures::read()?.first_run;
    let base = repository_root()?.join("build/native-setup-bridge");
    fs::create_dir_all(&base)
        .map_err(|error| format!("create setup bridge evidence parent: {error}"))?;
    let evidence = new_directory(&base, "bridge-proof")?;
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-bridge")?);
    let package_path = evidence.join("edition.re");
    write_artifact(&package_path, &package)?;
    write_artifact(
        &evidence.join("renderer-setup.request.json"),
        setup_envelope,
    )?;
    let boot_hash = durable::sha256(&image.path)?;
    let boot = evidence.join("boot.img");
    write_artifact(
        &boot,
        &fs::read(&image.path)
            .map_err(|error| format!("copy renderer setup boot image: {error}"))?,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "private setup bridge boot copy changed bytes",
    )?;

    let unknown = request::try_new(0x1438, 2)
        .map_err(|error| format!("create unknown method fixture: {error:?}"))?;
    let mut malformed = setup_request(setup_envelope, 0x1359)?.encode();
    malformed[0] ^= 1;
    let exchanges = [
        exchange {
            label: "absent",
            outgoing: setup_request(setup_envelope, 0x2673)?.encode(),
            id: 0x2673,
            method: wire::setup_get,
            status: status::ok,
            body: &absent,
            snapshot: None,
            instructions: 1686,
            failure: None,
        },
        exchange {
            label: "completed",
            outgoing: setup_request(setup_envelope, 0x2875)?.encode(),
            id: 0x2875,
            method: wire::setup_get,
            status: status::ok,
            body: &completed.response,
            snapshot: Some(&completed.committed),
            instructions: 1690,
            failure: None,
        },
        exchange {
            label: "unsupported",
            outgoing: unknown.encode(),
            id: unknown.id(),
            method: unknown.method(),
            status: status::unsupported,
            body: b"",
            snapshot: None,
            instructions: 0,
            failure: None,
        },
        exchange {
            label: "malformed",
            outgoing: malformed,
            id: 0,
            method: 0,
            status: status::bad_request,
            body: b"",
            snapshot: None,
            instructions: 0,
            failure: None,
        },
    ];
    let mut ram = Vec::new();
    for memory in ["96M", "320M"] {
        let mut current = None;
        let guest = bridge_boot {
            boot: &boot,
            package: &package_path,
            evidence: &evidence,
            sockets: &sockets.0,
            table_frames,
            memory,
        };
        for exchange in exchanges {
            let transcript = guest.run(exchange.label, exchange.snapshot, &[exchange])?;
            let result = verify_transcript_for(&transcript, exchange, 37, guest.table_frames)?;
            ensure(
                current.is_none_or(|previous| previous == result),
                "same-size setup bridge boots changed memory evidence",
            )?;
            current = Some(result);
        }
        let expected_memory = current.expect("four setup bridge cases");
        run_sessions(&guest, &exchanges[..2], expected_memory)?;
        ram.push(current.expect("four setup bridge cases"));
    }
    ensure(
        ram[0].total == memory_total_frames
            && ram[1].total == memory_total_frames
            && ram[1].free.checked_sub(ram[0].free) == Some(57344)
            && ram[0].unavailable.checked_sub(ram[1].unavailable) == Some(57344),
        "setup bridge RAM receipts differ from the 224-MiB frame delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash,
        "setup bridge altered the inspected boot image",
    )?;
    println!(
        "native renderer setup bridge matched absent and completed Linux replies and refused unknown and malformed requests; private evidence retained at {}",
        evidence.display()
    );
    Ok(())
}

#[cfg(not(unix))]
pub(super) fn smoke() -> Result<(), String> {
    Err("native renderer setup bridge smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
fn connect(path: &Path, child: &mut Child, deadline: Instant) -> Result<bridge_socket, String> {
    loop {
        match UnixStream::connect(path) {
            Ok(stream) => return Ok(bridge_socket { stream, deadline }),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                ) =>
            {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    return Err(format!(
                        "setup bridge QEMU exited before socket connection: {status}"
                    ));
                }
                if Instant::now() >= deadline {
                    return Err(format!(
                        "setup bridge socket did not become ready: {}",
                        path.display()
                    ));
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("connect setup bridge socket: {error}")),
        }
    }
}

#[cfg(unix)]
struct bridge_socket {
    stream: UnixStream,
    deadline: Instant,
}

#[cfg(unix)]
impl bridge_socket {
    // read_exact, write_all and BufReader may each perform multiple system
    // calls. A short transfer must never restart the boot timeout.
    fn remaining(&self) -> std::io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::TimedOut))
    }
}

#[cfg(unix)]
impl Read for bridge_socket {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        self.stream.read(bytes)
    }
}

#[cfg(unix)]
impl Write for bridge_socket {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.stream.set_write_timeout(Some(self.remaining()?))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(unix)]
fn resume(qmp: bridge_socket) -> Result<(), String> {
    let mut qmp = BufReader::new(qmp);
    read_qmp(&mut qmp, "\"QMP\"")?;
    for command in [
        b"{\"execute\":\"qmp_capabilities\"}\n".as_slice(),
        b"{\"execute\":\"cont\"}\n",
    ] {
        qmp.get_mut()
            .write_all(command)
            .map_err(|error| format!("resume setup bridge QEMU: {error}"))?;
        read_qmp(&mut qmp, "\"return\"")?;
    }
    Ok(())
}

#[cfg(unix)]
fn read_qmp(qmp: &mut BufReader<bridge_socket>, key: &str) -> Result<(), String> {
    for _ in 0..16 {
        let mut line = String::new();
        let count = qmp
            .by_ref()
            .take(4097)
            .read_line(&mut line)
            .map_err(|error| format!("read setup bridge QMP: {error}"))?;
        ensure(
            count != 0 && count <= 4096 && line.ends_with('\n'),
            "invalid QMP reply boundary",
        )?;
        ensure(
            !line.contains("\"error\""),
            "QMP rejected setup bridge resume",
        )?;
        if line.contains(key) {
            return Ok(());
        }
    }
    Err("did not receive the expected setup bridge QMP reply".into())
}

#[cfg(unix)]
struct bridge_boot<'a> {
    boot: &'a Path,
    package: &'a Path,
    evidence: &'a Path,
    sockets: &'a Path,
    table_frames: u64,
    memory: &'a str,
}

#[cfg(unix)]
impl bridge_boot<'_> {
    fn run(
        &self,
        label: &str,
        snapshot: Option<&[u8]>,
        exchanges: &[exchange<'_>],
    ) -> Result<String, String> {
        self.run_configured(label, snapshot, exchanges, None)
    }

    fn run_configured(
        &self,
        label: &str,
        snapshot: Option<&[u8]>,
        exchanges: &[exchange<'_>],
        preferences: Option<preferences::firmware<'_>>,
    ) -> Result<String, String> {
        self.run_until_exit(label, snapshot, exchanges, preferences, None)
    }

    // Negative provisioning tests send one additional request. The guest
    // must then exit with a recorded failure and no byte of another reply.
    fn run_until_exit(
        &self,
        label: &str,
        snapshot: Option<&[u8]>,
        exchanges: &[exchange<'_>],
        preferences: Option<preferences::firmware<'_>>,
        rejected: Option<request>,
    ) -> Result<String, String> {
        let stem = format!("{label}-{}", self.memory);
        let bridge_path = self.sockets.join(format!("{stem}.sock"));
        let qmp_path = self.sockets.join(format!("{stem}.qmp"));
        let log = self.evidence.join(format!("{stem}.log"));
        let disk = self.evidence.join(format!("{stem}.raw"));
        let initial = provision_readonly_fixture(snapshot)?;
        write_artifact(&disk, &initial)?;

        let mut command = durable::command_with_disks(self.boot, &disk, self.memory)?;
        durable::firmware_file(&mut command, edition_fwcfg, self.package)?;
        if let Some(firmware) = preferences {
            firmware.configure(&mut command)?;
        }
        command
            .args(["-S", "-nic", "none", "-qmp"])
            .arg(format!("unix:{},server=on,wait=off", qmp_path.display()))
            .arg("-chardev")
            .arg(format!(
                "socket,id=setup_bridge,path={},server=on,wait=off",
                bridge_path.display()
            ))
            .args(["-device", "isa-serial,chardev=setup_bridge,index=1"]);
        let (exit, transcript, mut bridge) =
            durable::run_configured_boot_with(self.boot, command, &log, |child, deadline| {
                let mut bridge = connect(&bridge_path, child, deadline)?;
                let monitor = connect(&qmp_path, child, deadline)?;
                resume(monitor)?;
                let mut ready = [0; wire::ready.len()];
                bridge
                    .read_exact(&mut ready)
                    .map_err(|error| format!("read COM2 setup readiness: {error}"))?;
                ensure(
                    ready == wire::ready && ready == *b"ANMRDY01",
                    "unexpected COM2 setup readiness marker",
                )?;
                let protocol =
                    reply_format::negotiated(exchanges.first().ok_or("missing bridge request")?);
                for (index, &expected) in exchanges.iter().enumerate() {
                    let exchange_stem = if exchanges.len() == 1 {
                        stem.clone()
                    } else {
                        format!("{stem}-{index:02}-{}", expected.label)
                    };
                    self.transfer(&mut bridge, &exchange_stem, expected, protocol)?;
                }
                if let Some(request) = rejected {
                    let bytes = match protocol {
                        reply_format::legacy => request.encode(),
                        reply_format::wide => request.encode_v2(),
                        reply_format::extended => request.encode_v3(),
                    };
                    write_artifact(
                        &self.evidence.join(format!("{stem}-rejected.request.bin")),
                        &bytes,
                    )?;
                    bridge
                        .write_all(&bytes)
                        .map_err(|error| format!("send provisioning control: {error}"))?;
                }
                ensure(
                    Instant::now() < deadline,
                    "setup bridge exchange exceeded the boot deadline",
                )?;
                Ok(bridge)
            })
            .map_err(|error| format!("setup bridge {stem}: {error}; see {}", log.display()))?;
        ensure(
            exit.code()
                == Some(if rejected.is_some() {
                    35
                } else {
                    qemu_success_status
                }),
            format!(
                "setup bridge {stem} QEMU failed: {exit}; see {}",
                log.display()
            ),
        )?;
        bridge.deadline = Instant::now() + Duration::from_secs(1);
        let mut byte = [0; 1];
        ensure(
            bridge
                .read(&mut byte)
                .map_err(|error| format!("retire COM2 setup socket: {error}"))?
                == 0,
            "setup bridge published extra bytes after its final reply",
        )?;
        ensure(
            durable::bounded_file(&disk, media_bytes)? == initial,
            format!("read-only renderer setup bridge modified the dedicated disk in {stem}"),
        )?;
        Ok(transcript)
    }

    fn transfer(
        &self,
        bridge: &mut bridge_socket,
        stem: &str,
        expected: exchange<'_>,
        protocol: reply_format,
    ) -> Result<(), String> {
        write_artifact(
            &self.evidence.join(format!("{stem}.request.bin")),
            &expected.outgoing,
        )?;
        bridge
            .write_all(&expected.outgoing)
            .map_err(|error| format!("send COM2 setup request: {error}"))?;
        let raw = protocol.read_reply(bridge)?;
        write_artifact(&self.evidence.join(format!("{stem}.reply.bin")), &raw)?;
        protocol
            .verify_reply(&raw, expected)
            .map_err(|error| format!("{stem}: {error}"))
    }
}

#[cfg(unix)]
fn run_sessions(
    guest: &bridge_boot<'_>,
    fixtures: &[exchange<'_>],
    expected_memory: boot_memory,
) -> Result<(), String> {
    for (label, fixture) in [
        ("session-close-absent", fixtures[0]),
        ("session-close-completed", fixtures[1]),
    ] {
        let frames = [
            control("open", 100, wire::open_session, status::session_opened)?,
            query(fixture, 101)?,
            control("unsupported", 102, 2, status::unsupported)?,
            control("malformed", 0x7f20, wire::setup_get, status::bad_request)?,
            control("reused", 102, wire::setup_get, status::stale_request)?,
            control(
                "stale-close",
                101,
                wire::close_session,
                status::stale_request,
            )?,
            query(fixture, 103)?,
            control("close", 104, wire::close_session, status::session_closed)?,
        ];
        let transcript = guest.run(label, fixture.snapshot, &frames)?;
        verify_session(&transcript, &frames, expected_memory, session_image::setup)?;
    }

    let fixture = fixtures[0];
    let budget = [
        control("open", 200, wire::open_session, status::session_opened)?,
        query(fixture, 201)?,
        control("unsupported", 202, 2, status::unsupported)?,
        control("malformed", 0x7f20, wire::setup_get, status::bad_request)?,
        control("reused", 202, wire::setup_get, status::stale_request)?,
        query(fixture, 203)?,
        control("unsupported", 204, 2, status::unsupported)?,
        control(
            "stale-close",
            203,
            wire::close_session,
            status::stale_request,
        )?,
        control("malformed", 0x7f21, wire::setup_get, status::bad_request)?,
    ];
    let transcript = guest.run("session-budget-absent", fixture.snapshot, &budget)?;
    verify_session(&transcript, &budget, expected_memory, session_image::setup)
}

fn query(mut fixture: exchange<'_>, id: u64) -> Result<exchange<'_>, String> {
    fixture.outgoing = setup_request(setup_envelope, id)?.encode();
    fixture.id = id;
    fixture.label = "setup";
    Ok(fixture)
}

fn control(
    label: &'static str,
    id: u64,
    method: u32,
    outcome: status,
) -> Result<exchange<'static>, String> {
    let mut outgoing = request::try_new(id, method)
        .map_err(|error| format!("construct setup session control: {error:?}"))?
        .encode();
    let (id, method) = if outcome == status::bad_request {
        outgoing[0] ^= 1;
        (0, 0)
    } else {
        (id, method)
    };
    Ok(exchange {
        label,
        outgoing,
        id,
        method,
        status: outcome,
        body: b"",
        snapshot: None,
        instructions: 0,
        failure: None,
    })
}

fn extended(mut frame: exchange<'_>) -> Result<exchange<'_>, String> {
    frame.outgoing = request::try_new(frame.id, frame.method)
        .map_err(|error| format!("construct v3 frame: {error:?}"))?
        .encode_v3();
    Ok(frame)
}

// Bind the response format to the opening request. A v3 frame may have
// exactly the same length as a legacy frame, and malformed requests do
// not change the format of an already negotiated session.
#[derive(Clone, Copy, Eq, PartialEq)]
enum reply_format {
    legacy,
    wide,
    extended,
}

impl reply_format {
    fn negotiated(first: &exchange<'_>) -> Self {
        if request::decode_v3(&first.outgoing).is_ok_and(|rq| rq.method() == wire::open_session) {
            Self::extended
        } else if request::decode_v2(&first.outgoing)
            .is_ok_and(|rq| rq.method() == wire::open_session)
        {
            Self::wide
        } else {
            Self::legacy
        }
    }

    fn read_reply(self, input: &mut impl Read) -> Result<Vec<u8>, String> {
        let initial = match self {
            Self::legacy => wire::reply_bytes,
            Self::wide => wire::wide_reply_bytes,
            Self::extended => wire::extended_reply_header_bytes,
        };
        let mut raw = vec![0; initial];
        input
            .read_exact(&mut raw)
            .map_err(|error| format!("read COM2 reply: {error}"))?;
        if self == Self::extended {
            let length = wire::extended_reply::frame_length(&raw)
                .map_err(|error| format!("decode COM2 v3 header: {error:?}"))?;
            raw.resize(length, 0);
            input
                .read_exact(&mut raw[initial..])
                .map_err(|error| format!("read COM2 v3 body: {error}"))?;
        }
        Ok(raw)
    }

    fn verify_reply(self, raw: &[u8], expected: exchange<'_>) -> Result<(), String> {
        let (id, outcome, body, version, length) = match self {
            Self::legacy => {
                let decoded =
                    reply::decode(raw).map_err(|error| format!("decode COM2 reply: {error:?}"))?;
                (decoded.id(), decoded.status(), decoded.body(), 1u16, 280u16)
            }
            Self::wide => {
                let decoded = wire::wide_reply::decode(raw)
                    .map_err(|error| format!("decode COM2 v2 reply: {error:?}"))?;
                (decoded.id(), decoded.status(), decoded.body(), 2, 536)
            }
            Self::extended => {
                let decoded = wire::extended_reply::decode(raw)
                    .map_err(|error| format!("decode COM2 v3 reply: {error:?}"))?;
                (
                    decoded.id(),
                    decoded.status(),
                    decoded.body(),
                    3,
                    24 + expected.body.len() as u16,
                )
            }
        };
        ensure(
            id == expected.id && outcome == expected.status && body == expected.body,
            "COM2 reply differs from the independently pinned request, status, or Linux bytes",
        )?;
        let mut independent = vec![0; usize::from(length)];
        independent[..8].copy_from_slice(b"ANMRS001");
        independent[8..10].copy_from_slice(&version.to_le_bytes());
        independent[10..12].copy_from_slice(&length.to_le_bytes());
        independent[12..14].copy_from_slice(&(expected.status as u16).to_le_bytes());
        independent[14..16].copy_from_slice(&(expected.body.len() as u16).to_le_bytes());
        independent[16..24].copy_from_slice(&expected.id.to_le_bytes());
        independent[24..24 + expected.body.len()].copy_from_slice(expected.body);
        ensure(
            raw == independent,
            "COM2 reply header or reserved padding differs from the independent wire",
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct boot_memory {
    // Expected page-table ownership comes from the image, never the guest.
    table_frames: u64,
    free: u64,
    unavailable: u64,
    total: u64,
}

fn parse_transcript(
    transcript: &str,
    table_frames: u64,
) -> Result<(Vec<structured_record>, boot_memory), String> {
    let first = transcript
        .split_once('\n')
        .ok_or("renderer bridge transcript has no records")?
        .0;
    let delimiter = if first.ends_with('\r') { "\r\n" } else { "\n" };
    let records = transcript
        .strip_suffix(delimiter)
        .ok_or("renderer bridge transcript ended before its final record")?
        .split(delimiter)
        .map(|line| {
            ensure(
                line.trim() == line && !line.contains(['\r', '\n']),
                "renderer bridge COM1 has unexpected framing or payload",
            )?;
            json_parser::new(line).parse_record()
        })
        .collect::<Result<Vec<_>, _>>()?;
    ensure(
        records.len() >= 8,
        "renderer bridge has incomplete boot receipts",
    )?;
    native_manifest_smoke::verify_boot(&records[..8])?;
    let memory = &records[4];
    let memory = boot_memory {
        table_frames,
        free: required_number(memory, "kernel.memory.ready", "free_frames")?,
        unavailable: required_number(memory, "kernel.memory.ready", "unavailable_frames")?,
        total: required_number(memory, "kernel.memory.ready", "total_frames")?,
    };
    Ok((records, memory))
}

fn verify_transcript_for(
    transcript: &str,
    expected: exchange<'_>,
    pages: u64,
    table_frames: u64,
) -> Result<boot_memory, String> {
    let (records, memory) = parse_transcript(transcript, table_frames)?;
    let scenarios = if expected.status == status::ok { 2 } else { 0 };
    ensure(
        records.len() == 8 + scenarios + 2,
        "renderer bridge has unexpected COM1 lifecycle count",
    )?;
    verify_transaction(
        &records[8],
        &records[9..9 + scenarios],
        &records[9 + scenarios],
        memory,
        pages,
        expected,
    )?;
    Ok(memory)
}

fn verify_ready(
    ready: &structured_record,
    memory: boot_memory,
    pages: u64,
    expected: exchange<'_>,
) -> Result<(), String> {
    let accepted = expected.runs();
    let count = if accepted { 2 } else { 0 };
    native_document_smoke::verify_numbers(
        ready,
        ready_event,
        &[
            ("method", u64::from(expected.method)),
            ("request_id", expected.id),
            (
                "request_status",
                if accepted { 0 } else { expected.status as u64 },
            ),
            ("scenarios", count as u64),
            ("code_pages", pages),
            ("program_pages", pages),
            ("descriptor_bytes", 256),
            ("arena_bytes", 1_310_720),
            ("stack_bytes", 1_048_576),
            ("mappings", 4),
            ("arena_pages", 320),
            ("stack_pages", 256),
            ("data_frames", pages + 582),
            ("table_frames", memory.table_frames),
            ("leases", 6),
            ("free_frames", memory.free),
        ],
        &["edition_mapped"],
    )?;
    require_bool(ready, ready_event, "edition_mapped", false)
}

fn verify_rejection(
    log: &str,
    baseline: boot_memory,
    pages: u64,
    method: u32,
    reason: &str,
) -> Result<(), String> {
    let (records, memory) = parse_transcript(log, baseline.table_frames)?;
    ensure(
        memory == baseline,
        "provisioning control changed boot memory",
    )?;
    let [opened, ready, tail @ .., failed] = &records[8..] else {
        return Err("missing renderer provisioning failure".into());
    };
    native_document_smoke::verify_numbers(
        opened,
        opened_event,
        &[
            ("request_id", 100),
            ("reply_status", status::session_opened as u64),
            ("frame_limit", wire::session_frame_limit as u64),
        ],
        &[],
    )?;
    verify_ready(
        ready,
        memory,
        pages,
        control("rejected", 101, method, status::ok)?,
    )?;
    if reason == "program_source_hash" {
        let [released] = tail else {
            return Err("missing edition rejection cleanup".into());
        };
        let event = "kernel.native_setup_bridge_test.source_rejected";
        require_control_header(
            released,
            event,
            &["reason", "source_released", "resources_restored"],
        )?;
        require_string(released, event, "reason", reason)?;
        require_bool(released, event, "source_released", true)?;
        require_bool(released, event, "resources_restored", true)?;
    } else {
        ensure(
            tail.is_empty(),
            "unexpected transaction after invalid state",
        )?;
    }
    let event = "kernel.native_application_test.failed";
    ensure(failed.len() == 4, "unexpected provisioning failure fields")?;
    require_number(failed, event, "schema", 1)?;
    require_string(failed, event, "event", event)?;
    require_string(failed, event, "level", "fatal")?;
    require_string(failed, event, "reason", reason)
}

fn verify_transaction(
    ready: &structured_record,
    scenarios: &[structured_record],
    passed: &structured_record,
    memory: boot_memory,
    pages: u64,
    expected: exchange<'_>,
) -> Result<(), String> {
    let accepted = expected.runs();
    let preference = accepted && expected.method != wire::setup_get;
    let count = if accepted { 2 } else { 0 };
    ensure(
        scenarios.len() == if preference { 4 } else { count },
        "unexpected setup task count",
    )?;
    verify_ready(ready, memory, pages, expected)?;
    for (index, task) in scenarios
        .chunks_exact(if preference { 2 } else { 1 })
        .enumerate()
    {
        verify_task(&task[0], index, expected)?;
        if preference {
            preferences::verify_state(&task[1], index, expected)?;
        }
    }
    let passes = u64::from(accepted);
    let publications = u64::from(expected.status == status::ok);
    native_document_smoke::verify_numbers(
        passed,
        passed_event,
        &[
            ("method", u64::from(expected.method)),
            ("request_id", expected.id),
            ("reply_status", expected.status as u64),
            ("reply_bytes", expected.body.len() as u64),
            ("program_tasks", count as u64),
            ("editions_executed", passes),
            ("admission_refused", passes),
            ("edition_reads", passes * 2 * expected.profile().reads),
            ("sector_reads", if preference { 0 } else { passes * 5 }),
            ("sector_writes", 0),
            ("sector_flushes", 0),
            ("reply_attempts", publications),
            ("replies_staged", publications),
            ("reply_publications", publications),
        ],
        &["resources_restored", "authority_revoked"],
    )?;
    require_bool(passed, passed_event, "resources_restored", true)?;
    require_bool(passed, passed_event, "authority_revoked", true)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum session_image {
    setup,
    preferences,
    desktop,
    sidebar,
    conversation,
}

fn verify_session(
    transcript: &str,
    frames: &[exchange<'_>],
    expected_memory: boot_memory,
    image: session_image,
) -> Result<(), String> {
    let (records, memory) = parse_transcript(transcript, expected_memory.table_frames)?;
    ensure(
        memory == expected_memory,
        "setup session changed boot memory evidence",
    )?;
    let [opened, transactions @ .., end] = &records[8..] else {
        return Err("setup session is missing its open or end receipt".into());
    };
    let (open, frames) = frames
        .split_first()
        .ok_or("setup session has no opening frame")?;
    native_document_smoke::verify_numbers(
        opened,
        opened_event,
        &[
            ("request_id", open.id),
            ("reply_status", u64::from(status::session_opened as u16)),
            ("frame_limit", wire::session_frame_limit as u64),
        ],
        &[],
    )?;

    let protocol = reply_format::negotiated(open);
    let wide = protocol != reply_format::legacy;
    let pages = match image {
        session_image::setup => 37,
        session_image::preferences => preferences::code_pages,
        session_image::desktop => desktop::code_pages,
        session_image::sidebar => sidebar::code_pages,
        session_image::conversation => conversation::code_pages,
    };
    let mut launches = 0u64;
    let has_conversation =
        image == session_image::conversation && protocol == reply_format::extended;
    let has_sidebar = matches!(image, session_image::sidebar | session_image::conversation);
    let has_desktop = image == session_image::desktop || has_sidebar;
    let mut conversation_requests = 0u64;
    let mut sidebar_requests = 0u64;
    let mut desktop_requests = 0u64;
    let mut setup_requests = 0u64;
    let mut appearance_requests = 0u64;
    let mut publications = 0u64;
    let mut ordinary = transactions;
    for (index, &expected) in frames.iter().enumerate() {
        if expected.status == status::session_closed {
            ensure(
                index + 1 == frames.len(),
                "setup session has a frame after close",
            )?;
            continue;
        }
        let accepted = expected.runs();
        let preference = accepted && expected.method != wire::setup_get;
        let task_records = if preference {
            4
        } else {
            usize::from(accepted) * 2
        };
        let (block, remaining) = ordinary
            .split_at_checked(task_records + usize::from(accepted) + 2)
            .ok_or("renderer session has incomplete transaction receipts")?;
        ordinary = remaining;
        verify_transaction(
            &block[0],
            &block[1..1 + task_records],
            &block[block.len() - 1],
            memory,
            pages,
            expected,
        )?;
        if accepted {
            let launch = launches;
            launches += 2;
            native_document_smoke::verify_numbers(
                &block[1 + task_records],
                grants_event,
                &[
                    ("request_id", expected.id),
                    ("first_launch", launch),
                    ("denied_edition_handle", 0x41 + launch),
                    ("denied_state_handle", 0x83 + launch),
                    ("accepted_edition_handle", 0x42 + launch),
                    ("accepted_state_handle", 0x84 + launch),
                ],
                &[],
            )?;
            match expected.method {
                wire::setup_get => setup_requests += 1,
                wire::appearance_get if wide => appearance_requests += 1,
                wire::desktop_get if wide && has_desktop => desktop_requests += 1,
                wire::sidebar_load if wide && has_sidebar => sidebar_requests += 1,
                wire::conversation_load if has_conversation => conversation_requests += 1,
                _ => return Err("unexpected renderer task for session".into()),
            }
            publications += u64::from(expected.status == status::ok);
        } else if wide && expected.status == status::unsupported {
            // A recognized request with no provisioned edition consumes no task.
            match expected.method {
                wire::desktop_get if has_desktop => desktop_requests += 1,
                wire::sidebar_load if has_sidebar => sidebar_requests += 1,
                wire::conversation_load if has_conversation => conversation_requests += 1,
                _ => {}
            }
        }
    }
    ensure(
        ordinary.is_empty(),
        "setup session reported unexpected transactions",
    )?;
    let last = frames.last().ok_or("setup session has no terminal frame")?;
    let closed = last.status == status::session_closed;
    let mut totals = vec![
        ("request_id", last.id),
        ("frames", frames.len() as u64),
        ("setup_requests", setup_requests),
        ("program_tasks", launches),
        ("device_identifications", u64::from(setup_requests != 0)),
        ("sector_reads", setup_requests * 5),
        ("sector_writes", 0),
        ("sector_flushes", 0),
        ("reply_publications", publications),
    ];
    if wide {
        totals.push(("appearance_requests", appearance_requests));
        if has_desktop {
            totals.push(("desktop_requests", desktop_requests));
        }
        if has_sidebar {
            totals.push(("sidebar_requests", sidebar_requests));
        }
        if has_conversation {
            totals.push(("conversation_requests", conversation_requests));
        }
    }
    native_document_smoke::verify_numbers(
        end,
        end_event,
        &totals,
        &["termination", "resources_restored", "authority_revoked"],
    )?;
    require_string(
        end,
        end_event,
        "termination",
        if closed { "closed" } else { "frame_limit" },
    )?;
    require_bool(end, end_event, "resources_restored", true)?;
    require_bool(end, end_event, "authority_revoked", true)
}

fn verify_task(
    record: &structured_record,
    index: usize,
    expected: exchange<'_>,
) -> Result<(), String> {
    let admitted = index == 1;
    let profile = expected.profile();
    let preference = expected.method != wire::setup_get;
    let edition_reads = profile.reads;
    let staged = u64::from(admitted && expected.status == status::ok);
    let reads = if preference { 0 } else { staged * 5 };
    let snapshot_reads = u64::from(admitted && preference);
    let length = staged * expected.body.len() as u64;
    let instructions = if admitted {
        u64::from(expected.instructions)
    } else {
        0
    };
    let (read_mask, trace) = if reads != 0 { (31, 0x12345) } else { (0, 0) };
    native_document_smoke::verify_numbers(
        record,
        scenario_event,
        &[
            ("method", u64::from(expected.method)),
            ("request_id", expected.id),
            ("scenario", index as u64),
            ("arena_base", [0xa04000, 0xc04000][index]),
            ("zeroed_bytes", 1_310_720),
            ("calls", edition_reads + reads + snapshot_reads + staged + 2),
            ("invalid", 0),
            ("exits", 1),
            ("bootstrap_services", profile.bootstrap[index]),
            ("console_attempts", 0),
            ("console_writes", 0),
            ("console_rejected", 0),
            ("console_bytes", 0),
            ("edition_attempts", edition_reads),
            ("edition_reads", edition_reads),
            ("edition_rejected", 0),
            ("edition_read_bytes", u64::from(profile.image_bytes)),
            ("edition_source_reads", edition_reads),
            ("allocator_service_borrows", 2),
            ("allocator_nested_denials", 1),
            ("sector_attempts", reads),
            ("sector_read_mask", read_mask),
            ("sector_reads", reads),
            ("sector_writes", 0),
            ("sector_flushes", 0),
            ("sector_trace", trace),
            ("reply_attempts", staged),
            ("replies_staged", staged),
            ("reply_bytes", length),
            ("rejected", 0),
            (
                "reason_code",
                if admitted {
                    u64::from(expected.failure.map_or(0, failure::code))
                } else {
                    13
                },
            ),
            ("instructions", instructions),
            ("line", u64::from(expected.line()) * u64::from(admitted)),
        ],
        &[
            "timer_ticks",
            "stack_touched_bytes",
            "status",
            "reason",
            "result",
            "report_hex",
            "resources_restored",
            "authority_revoked",
            "source_released",
        ],
    )?;
    required_number(record, scenario_event, "timer_ticks")?;
    let touched = required_number(record, scenario_event, "stack_touched_bytes")?;
    ensure(
        touched != 0 && touched <= 1_048_576 && touched.is_multiple_of(8),
        "renderer bridge stack receipt lies outside the guarded stack",
    )?;
    if let Some(limit) = expected
        .failure
        .filter(|f| admitted && f.result().is_none())
    {
        require_string(record, scenario_event, "status", "execution_refused")?;
        require_string(record, scenario_event, "reason", limit.reason())?;
        ensure(
            matches!(record.get("result"), Some(json_scalar::null)),
            "refused renderer execution reported a result",
        )?;
    } else if let Some(result) = expected.result().filter(|_| admitted) {
        require_string(record, scenario_event, "status", "returned")?;
        require_string(record, scenario_event, "reason", "none")?;
        require_number(record, scenario_event, "result", result)?;
    } else {
        require_string(record, scenario_event, "status", "admission_refused")?;
        require_string(record, scenario_event, "reason", "manifest_ceiling")?;
        ensure(
            matches!(record.get("result"), Some(json_scalar::null)),
            "denied renderer bridge task reported a result",
        )?;
    }
    for field in ["resources_restored", "authority_revoked", "source_released"] {
        require_bool(record, scenario_event, field, true)?;
    }
    require_string(
        record,
        scenario_event,
        "report_hex",
        &expected_report(expected, admitted),
    )
}

fn expected_report(expected: exchange<'_>, admitted: bool) -> String {
    let profile = expected.profile();
    let mut report = [0; 128];
    report[..8].copy_from_slice(b"ANXRPT01");
    report[8..10].copy_from_slice(&1u16.to_le_bytes());
    report[10..12].copy_from_slice(&128u16.to_le_bytes());
    let (status, reason, edition, instructions, size, writes, line) = if admitted {
        (
            if expected.result().is_none() {
                2u32
            } else {
                1u32
            },
            expected.failure.map_or(0, failure::code),
            profile.edition_bytes,
            expected.instructions,
            expected.body.len() as u32,
            u32::from(expected.status == status::ok),
            expected.line(),
        )
    } else {
        (3, 13, 0, 0, 0, 0, 0)
    };
    for (offset, value) in [
        (12, status),
        (16, reason),
        (20, instructions),
        (48, profile.image_bytes),
        (52, edition),
        (56, profile.reads as u32),
        (60, profile.image_bytes),
        (72, writes),
        (76, size),
        (80, line),
        (84, profile.fuel),
    ] {
        report[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let ceiling = profile.ceiling[usize::from(admitted)];
    let granted = if admitted { ceiling } else { 0 };
    for (offset, value) in [(24, ceiling), (32, granted), (40, granted)] {
        report[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    if admitted {
        if let Some(result) = expected.result() {
            report[64..72].copy_from_slice(&result.to_le_bytes());
        }
        for (octet, pair) in report[96..]
            .iter_mut()
            .zip(profile.edition_sha.as_bytes().chunks_exact(2))
        {
            *octet = u8::from_str_radix(str::from_utf8(pair).expect("ASCII identity"), 16)
                .expect("hex identity");
        }
    }
    report.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_requires_the_table_count_for_the_built_image() {
        let request = control("setup", 101, wire::setup_get, status::ok).unwrap();
        for reported in [10, 11] {
            let line = format!(
                r#"{{"schema":1,"event":"{ready_event}","level":"info","method":1,"request_id":101,"request_status":0,"scenarios":2,"code_pages":37,"program_pages":37,"descriptor_bytes":256,"arena_bytes":1310720,"stack_bytes":1048576,"mappings":4,"arena_pages":320,"stack_pages":256,"data_frames":619,"table_frames":{reported},"leases":6,"free_frames":20000,"edition_mapped":false}}"#
            );
            let ready = json_parser::new(&line).parse_record().unwrap();
            for table_frames in [10, 11] {
                let memory = boot_memory {
                    table_frames,
                    free: 20000,
                    unavailable: 1028576,
                    total: 1048576,
                };
                assert_eq!(
                    verify_ready(&ready, memory, 37, request).is_ok(),
                    table_frames == reported,
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn partial_io_does_not_renew_the_boot_deadline() {
        let (stream, mut peer) = UnixStream::pair().unwrap();
        let mut socket = bridge_socket {
            stream,
            deadline: Instant::now() + Duration::from_secs(5),
        };
        peer.write_all(b"ab").unwrap();
        let mut first = [0; 1];
        socket.read_exact(&mut first).unwrap();
        assert_eq!(first, [b'a']);
        socket.deadline = Instant::now();
        assert_eq!(
            socket.read_exact(&mut first).unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        assert_eq!(
            socket.write_all(b"x").unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn only_the_observed_setup_envelope_maps_to_method_one() {
        assert_eq!(
            anomalous_program_manifest::sha256(setup_envelope),
            [
                0xf7, 0x92, 0x7c, 0xb3, 0x8d, 0xaf, 0x63, 0x2e, 0x24, 0x14, 0x1b, 0x43, 0xe1, 0x8b,
                0x43, 0xdf, 0xce, 0x08, 0x99, 0xe5, 0xd1, 0xe7, 0xd0, 0x72, 0x34, 0xe5, 0x44, 0x08,
                0x02, 0x9d, 0xdb, 0x0b
            ]
        );
        let request = setup_request(setup_envelope, 0x1234).unwrap();
        assert_eq!(
            &request.encode()[..],
            b"ANMRQ001\x01\0\x18\0\x01\0\0\0\x34\x12\0\0\0\0\0\0"
        );
        for different in [
            br#"{"channel":"setup:get","args":[1]}"#.as_slice(),
            br#"{"channel":"setup:complete","args":[]}"#.as_slice(),
            br#"{"channel":"setup:get","args":null}"#.as_slice(),
        ] {
            assert!(setup_request(different, 0x1234).is_err());
        }
        assert!(setup_request(setup_envelope, 0).is_err());
    }

    #[test]
    fn reply_requires_exact_correlation_payload_and_padding() {
        let expected = exchange {
            label: "test",
            outgoing: setup_request(setup_envelope, 17).unwrap().encode(),
            id: 17,
            method: wire::setup_get,
            status: status::ok,
            body: b"result",
            snapshot: None,
            instructions: 1686,
            failure: None,
        };
        let good = reply::try_new(expected.id, expected.status, expected.body)
            .unwrap()
            .encode();
        reply_format::legacy.verify_reply(&good, expected).unwrap();
        for index in [0, 8, 10, 12, 14, 16, 24, 279] {
            let mut changed = good;
            changed[index] ^= 1;
            assert!(
                reply_format::legacy
                    .verify_reply(&changed, expected)
                    .is_err()
            );
        }
        let denied = exchange {
            status: status::unsupported,
            body: b"",
            ..expected
        };
        let denied_wire = reply::try_new(17, status::unsupported, b"")
            .unwrap()
            .encode();
        reply_format::legacy
            .verify_reply(&denied_wire, denied)
            .unwrap();
        assert!(
            reply_format::legacy
                .verify_reply(&denied_wire, expected)
                .is_err()
        );
    }
}
