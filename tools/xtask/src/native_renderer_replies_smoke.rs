//! Exercise variable-width COM2 replies on the four-method guest. Keep
//! Linux response bodies on the host even for the over-limit control.
use super::*;
use native_setup_state_smoke::pinned_input;

const desktop_reply: pinned_input = pinned_input {
    file: "output-limit.response.body",
    bytes: 519,
    sha256: "85e52046a6f9384cad06f047781abf7a4f3bcfa678dda8bb8b9946f4fc5d991f",
};
const sidebar_reply: pinned_input = pinned_input {
    file: "output-limit.response.body",
    bytes: 513,
    sha256: "01d0ce12c198ec4144eae22d57460ad3f33b7814e95924fb29851861038d84e8",
};
const showcase_snapshot: pinned_input = pinned_input {
    file: "showcase.snapshot.json",
    bytes: 694,
    sha256: "42463e6e8e3af57746a4881bd62d773e9632e08717cebb16c918400bdaa7697a",
};
const showcase_reply: pinned_input = pinned_input {
    file: "showcase.response.body",
    bytes: 714,
    sha256: "adeb07e3f603b6f1e54edde97d697c78ba5369d1983ca40405e92e2ae8469264",
};
const full_snapshot: pinned_input = pinned_input {
    file: "extended-2048.snapshot.json",
    bytes: 2028,
    sha256: "787b14a71a7ef22b81dabff426d53aa4b8f5ce28c72b128bc51c9cdf36aa3d8c",
};
const full_reply: pinned_input = pinned_input {
    file: "extended-2048.response.body",
    bytes: 2048,
    sha256: "4d77649d2aa30b03c005f5a4c43d158034207001215e66ee5640031c72fe434d",
};
const oversized_snapshot: pinned_input = pinned_input {
    file: "extended-2049.snapshot.json",
    bytes: 2029,
    sha256: "11dc2d6b6941df754ab42463ef6bf7344798b3d05e59beec669fb6adce0a86ba",
};
const oversized_reply: pinned_input = pinned_input {
    file: "extended-2049.response.body",
    bytes: 2049,
    sha256: "7237ae4a5f68966a7ce6c59658bd4298f6379f5803f6bc5c34af7150cf39cce7",
};

fn extended(mut frame: exchange<'_>) -> Result<exchange<'_>, String> {
    frame.outgoing = request::try_new(frame.id, frame.method)
        .map_err(|error| format!("construct v3 frame: {error:?}"))?
        .encode_v3();
    Ok(frame)
}

fn wrong_version(outgoing: [u8; wire::request_bytes]) -> Result<exchange<'static>, String> {
    Ok(exchange {
        outgoing,
        ..control("version", 1, wire::sidebar_load, status::bad_request)?
    })
}

#[cfg(unix)]
pub(super) fn run(
    guest: &bridge_boot<'_>,
    directory: &Path,
    program: &Path,
    configured: firmware<'_>,
    appearance: exchange<'_>,
    setup_query: exchange<'_>,
) -> Result<boot_memory, String> {
    let fixtures = directory.join("sidebar");
    let default = inputs::absent_reply.read(&fixtures)?;
    let stored = inputs::saved_reply.read(&fixtures)?;
    let saved = inputs::saved_snapshot.read(&fixtures)?;
    let narrow = inputs::oversized_reply_snapshot.read(&fixtures)?;
    let previous = sidebar_reply.read(&fixtures)?;
    let projects = showcase_snapshot.read(&fixtures)?;
    let showcase = showcase_reply.read(&fixtures)?;
    let boundary = full_snapshot.read(&fixtures)?;
    let full = full_reply.read(&fixtures)?;
    let oversized = oversized_snapshot.read(&fixtures)?;
    let over = oversized_reply.read(&fixtures)?;
    ensure(
        full.len() == wire::maximum_extended_body_bytes && over.len() == full.len() + 1,
        "renderer replies do not straddle the extended limit",
    )?;
    let desktop_state = desktop::output_snapshot.read(directory)?;
    let desktop_body = desktop_reply.read(directory)?;
    let costly = desktop::fuel_snapshot.read(directory)?;
    let desktop_path = guest
        .evidence
        .join(format!("large-desktop-{}.snapshot", guest.memory));
    let fuel_path = guest
        .evidence
        .join(format!("costly-desktop-{}.snapshot", guest.memory));
    write_artifact(&desktop_path, &desktop_state)?;
    write_artifact(&fuel_path, &costly)?;
    let desktop_program = configured.desktop.ok_or("missing desktop program")?.program;
    let open = control("open", 100, wire::open_session, status::session_opened)?;
    let close = control("close", 106, wire::close_session, status::session_closed)?;
    let mut baseline = None;

    for (label, state, body, instructions, failure) in [
        ("absent", None, default.as_slice(), 14_771, None),
        (
            "stored",
            Some(saved.as_slice()),
            stored.as_slice(),
            21_537,
            None,
        ),
        (
            "output-limit",
            Some(narrow.as_slice()),
            previous.as_slice(),
            24_384,
            None,
        ),
        (
            "showcase",
            Some(projects.as_slice()),
            showcase.as_slice(),
            35_243,
            None,
        ),
        (
            "extended-2048",
            Some(boundary.as_slice()),
            full.as_slice(),
            35_243,
            None,
        ),
        (
            "extended-2049",
            Some(oversized.as_slice()),
            &[][..],
            35_239,
            Some(failure::output),
        ),
        (
            "fuel-limit",
            Some(projects.as_slice()),
            showcase.as_slice(),
            35_243,
            None,
        ),
    ] {
        let staged = guest
            .evidence
            .join(format!("{label}-{}.snapshot", guest.memory));
        if let Some(bytes) = state {
            write_artifact(&staged, bytes)?;
        }
        let fuel = label == "fuel-limit";
        let options = firmware {
            sidebar: Some(files {
                program,
                state: state.map(|_| staged.as_path()),
            }),
            desktop: Some(files {
                program: desktop_program,
                state: Some(if fuel { &fuel_path } else { &desktop_path }),
            }),
            ..configured
        };
        let desktop_query = if fuel {
            desktop::query_desktop(102, Some(&costly), b"", 65_536, Some(failure::fuel))?
        } else {
            desktop::query_desktop(102, Some(&desktop_state), &desktop_body, 17_517, None)?
        };
        let sidebar_query = |id| {
            query_sidebar_for(
                reply_format::extended,
                id,
                state,
                body,
                instructions,
                failure,
            )
        };
        // The wrong-version frame must not consume ID 102. After either
        // service limit, the next route must still run and publish normally.
        let frames = [
            extended(open)?,
            sidebar_query(101)?,
            extended(control(
                "stale",
                101,
                wire::sidebar_load,
                status::stale_request,
            )?)?,
            wrong_version(sidebar_request(envelope, 102)?.encode_v2())?,
            extended(desktop_query)?,
            extended(appearance)?,
            extended(setup_query)?,
            sidebar_query(105)?,
            extended(close)?,
        ];
        let log = guest.run_configured(label, None, &frames, Some(options))?;
        let (_, current) = parse_transcript(&log)?;
        let memory = *baseline.get_or_insert(current);
        verify_session(&log, &frames, memory, session_image::sidebar)?;

        if label == "output-limit" {
            let unsolicited = wrong_version(sidebar_request(envelope, 101)?.encode_v3())?;
            let log = guest.run_configured("unopened", None, &[unsolicited], Some(options))?;
            ensure(
                verify_transcript_for(&log, unsolicited, code_pages)? == memory,
                "unopened v3 request changed memory evidence",
            )?;
            let legacy = [open, unsolicited, query(setup_query, 101)?, close];
            let v2 = [
                wide(open)?,
                unsolicited,
                query_sidebar(101, state, b"", 24_380, Some(failure::output))?,
                desktop::query_desktop(
                    102,
                    Some(&desktop_state),
                    b"",
                    17_513,
                    Some(failure::output),
                )?,
                wide(appearance)?,
                wide(close)?,
            ];
            for (name, controls) in [("legacy", legacy.as_slice()), ("wide", v2.as_slice())] {
                let log = guest.run_configured(name, None, controls, Some(options))?;
                verify_session(&log, controls, memory, session_image::sidebar)?;
            }
        }
        if let Some(bytes) = state {
            ensure(
                durable::bounded_file(&staged, bytes.len())? == bytes,
                "extended sidebar input changed",
            )?;
        }
    }
    for (path, input) in [(&desktop_path, &desktop_state), (&fuel_path, &costly)] {
        ensure(
            durable::bounded_file(path, input.len())? == *input,
            "extended desktop input changed",
        )?;
    }
    baseline.ok_or_else(|| "missing renderer reply sessions".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_native_runtime::execution_report::report;

    #[test]
    fn extended_reader_keeps_frame_boundaries_and_correlates_legacy_sized_replies() {
        let protocol = reply_format::extended;
        let open = control("open", 100, wire::open_session, status::session_opened).unwrap();
        assert!(reply_format::negotiated(&extended(open).unwrap()) == protocol);
        let close = wire::extended_reply::try_new(102, status::session_closed, b"")
            .unwrap()
            .encode_header();
        for length in [256, 512, 513, 2048] {
            let body = vec![b'x'; length];
            let expected = query_sidebar_for(protocol, 101, None, &body, 35_243, None).unwrap();
            assert!(reply_format::negotiated(&expected) == reply_format::legacy);
            let mut encoded = wire::extended_reply::try_new(101, status::ok, &body)
                .unwrap()
                .encode_header()
                .to_vec();
            encoded.extend_from_slice(&body);
            let combined = [encoded.as_slice(), &close].concat();
            let mut input = combined.as_slice();
            let raw = protocol.read_reply(&mut input).unwrap();
            assert_eq!(input, close);
            protocol.verify_reply(&raw, expected).unwrap();
            assert!(reply_format::wide.verify_reply(&raw, expected).is_err());
            assert!(reply_format::legacy.verify_reply(&raw, expected).is_err());
            assert!(protocol.verify_reply(&combined, expected).is_err());
            for byte in [16, 24, raw.len() - 1] {
                let mut corrupt = raw.clone();
                corrupt[byte] ^= 1;
                assert!(protocol.verify_reply(&corrupt, expected).is_err());
            }
            for cut in [0, 23, 24, raw.len() - 1] {
                assert!(protocol.read_reply(&mut &raw[..cut]).is_err());
            }
        }
    }

    #[test]
    fn invalid_extent_is_refused_before_reading_body_bytes() {
        let mut raw = wire::extended_reply::try_new(17, status::ok, &[b'x'; 2048])
            .unwrap()
            .encode_header()
            .to_vec();
        raw[10..12].copy_from_slice(&2073u16.to_le_bytes());
        raw[14..16].copy_from_slice(&2049u16.to_le_bytes());
        raw.extend_from_slice(b"unread");
        let mut input = raw.as_slice();
        assert!(reply_format::extended.read_reply(&mut input).is_err());
        assert_eq!(input, b"unread");
    }

    #[test]
    fn extended_task_reports_are_scoped_and_do_not_raise_legacy_budgets() {
        let full = [b'x'; 2048];
        let sidebar =
            query_sidebar_for(reply_format::extended, 101, None, &full, 35_243, None).unwrap();
        let desktop =
            extended(desktop::query_desktop(102, None, &full[..519], 17_517, None).unwrap())
                .unwrap();
        for frame in [sidebar, desktop] {
            let bytes: Vec<_> = expected_report(frame, true)
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect();
            assert_eq!(
                report::decode_sidebar_extended(&bytes).is_ok(),
                frame.method == wire::sidebar_load
            );
            assert_eq!(
                report::decode_desktop_extended(&bytes).is_ok(),
                frame.method == wire::desktop_get
            );
            assert!(report::decode_sidebar(&bytes).is_err());
            assert!(report::decode_desktop(&bytes).is_err());
            assert!(report::decode_appearance(&bytes).is_err());
            assert!(report::decode_setup_state(&bytes).is_err());
        }
        assert!(
            query_sidebar_for(reply_format::extended, 101, None, &[0; 2049], 35_243, None).is_err()
        );
        assert!(
            query_sidebar_for(
                reply_format::extended,
                101,
                None,
                b"partial",
                35_239,
                Some(failure::output)
            )
            .is_err()
        );
    }
}
