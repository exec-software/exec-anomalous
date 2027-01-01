//! ADR 0406. The owner proof links an exact Ny object and runtime into
//! a dedicated image. No regular firmware profile needs the hosted SDK.
use super::*;

const legacy_policy: &str = "96b2f402deed1b05603c43ad4589413be2b28e02e8c475b751537fce2911f8ac";
const legacy_runtime: &str = "e9cfa0dfab9009bf23ec76369be2dc43af43dd1cbf0cbc76aac37bbea4a34a51";

const scalar_policy: &str = "68944033146e705311578f4d73d81467c0399d8f26e81557aa092178d7fb4f11";
const scalar_runtime: &str = "e85c3a3a6d2855828c1623ab3a0b57b332e81a311ccf79cb0d4d61e4eb8c473c";

// An object and its runtime qualify together. Accepting the two digests
// independently would also admit two builds that never booted together.
fn qualified_pair(object: &str, archive: &str) -> bool {
    matches!(
        (object, archive),
        (legacy_policy, legacy_runtime) | (scalar_policy, scalar_runtime)
    )
}

#[test]
fn only_matched_radeon_builds_qualify() {
    assert!(qualified_pair(legacy_policy, legacy_runtime));
    assert!(qualified_pair(scalar_policy, scalar_runtime));
    assert!(!qualified_pair(legacy_policy, scalar_runtime));
    assert!(!qualified_pair(scalar_policy, legacy_runtime));
    assert!(!qualified_pair("", scalar_runtime));
    assert!(!qualified_pair(legacy_policy, ""));
}

pub(super) fn package(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let sdk = std::env::var_os("NIL_SDK")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".runtime/oculus-host"));
    let script = root.join("vesper/radeon/scripts/resize-policy.sh");
    let object = build.join("radeon-resize.o");
    let archive = build.join("radeon-runtime.a");
    let payload = build.join("radeon-owner.o");
    let status = Command::new(script)
        .current_dir(root)
        .env("NIL_SDK", &sdk)
        .arg("build")
        .arg(&object)
        .status()
        .map_err(|e| format!("build Radeon policy: {e}"))?;
    if !status.success() {
        return Err("Radeon policy build failed".into());
    }
    fs::copy(
        sdk.join("nillib/native/libnilruntime_freestanding.a"),
        &archive,
    )
    .map_err(|e| format!("copy freestanding runtime: {e}"))?;
    if !qualified_pair(
        &ny_vessel_artifact::sha256(root, &object)?,
        &ny_vessel_artifact::sha256(root, &archive)?,
    ) {
        return Err("Unqualified Radeon policy and freestanding runtime pair (ADR 0406)".into());
    }
    run_checked(
        root,
        "ld",
        [
            "-r".into(),
            "-o".into(),
            payload.clone().into_os_string(),
            object.into_os_string(),
            archive.into_os_string(),
        ],
    )?;
    // The large code model emits .ltext and .lbss. Give these two
    // sections normal kernel input names without changing their flags.
    // Keep the kernel's global orphan rejection intact.
    run_checked(
        root,
        "objcopy",
        [
            "--rename-section".into(),
            ".ltext=.text.vesper_resize".into(),
            "--rename-section".into(),
            ".lbss=.bss.vesper_resize".into(),
            payload.clone().into_os_string(),
        ],
    )?;
    Ok(payload)
}

fn inspect_linked(root: &Path, kernel: &Path) -> Result<(), String> {
    let listing = run_output_checked(
        root,
        "nm",
        ["--defined-only".into(), kernel.as_os_str().to_owned()],
    )?;
    let text = String::from_utf8(listing).map_err(|_| "invalid kernel symbol listing")?;
    for name in ["entry", "word", "step"] {
        let symbol = format!("exec_anomalous_vesper_radeon_resize_{name}");
        if text
            .lines()
            .filter(|l| l.split_whitespace().last() == Some(symbol.as_str()))
            .count()
            != 1
        {
            return Err(format!("unexpected Radeon linkage for {symbol}"));
        }
    }
    run_checked(
        root,
        "bash",
        [
            "-euo".into(),
            "pipefail".into(),
            "-c".into(),
            r#"source vesper/radeon/scripts/radeon-scalar.sh
               radeon_scalar_check "$1""#
                .into(),
            "verify-radeon".into(),
            kernel.as_os_str().to_owned(),
        ],
    )
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in ["exec_anomalous_vesper_radeon_resize_", "platform.radeon."] {
        if symbols.contains(marker)
            || bytes
                .windows(marker.len())
                .any(|part| part == marker.as_bytes())
        {
            return Err("normal image retains the Radeon owner fixture".into());
        }
    }
    Ok(())
}

#[test]
fn normal_image_excludes_driver_hooks_and_simulated_results() {
    verify_absent("kernel_main", b"normal boot").unwrap();
    for name in ["entry", "word", "step"] {
        let hook = format!("exec_anomalous_vesper_radeon_resize_{name}");
        assert!(verify_absent(&hook, b"").is_err());
        assert!(verify_absent("", hook.as_bytes()).is_err());
    }
    assert!(verify_absent("", b"platform.radeon.owner").is_err());
}

fn verify(log: &str) -> Result<(), String> {
    let expected = r#"{"schema":1,"event":"platform.radeon.owner","level":"info","simulated":true,"verified":true,"cases":10,"hardware_access":false}"#;
    if !log
        .lines()
        .filter(|l| l.contains("platform.radeon."))
        .eq([expected])
        || [
            "platform.dma.",
            "platform.routing.",
            "platform.rtc.",
            "platform.tsc.",
        ]
        .iter()
        .any(|name| log.contains(name))
    {
        return Err("Radeon simulated owner proof missing, repeated or inconsistent".into());
    }
    Ok(())
}

pub(super) fn run() -> Result<(), String> {
    let root = repository_root()?;
    let kernel = root.join("build/kernel.elf");
    build_and_inspect_normal_image()?;
    let image = build_image(&["radeon_owner_test"])?;
    inspect_linked(&root, &kernel)?;
    let mut cmd = qemu_command(&image)?;
    cmd.args([
        "-accel",
        "tcg",
        "-display",
        "none",
        "-monitor",
        "none",
        "-nic",
        "none",
        "-smp",
        "2",
        "-snapshot",
        "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04",
    ]);
    run_qemu_with_transcript(cmd, smoke_timeout, |status, log| {
        verify_smoke_output(status, log, platform_required_events)?;
        verify_architecture(log, false)?;
        verify(log)
    })
}

#[test]
fn only_a_complete_simulated_transaction_matrix_qualifies() {
    let row = r#"{"schema":1,"event":"platform.radeon.owner","level":"info","simulated":true,"verified":true,"cases":10,"hardware_access":false}"#;
    verify(row).unwrap();
    for invalid in [
        row.replace("true", "false"),
        row.replace("false", "true"),
        row.replace("10", "9"),
        format!("{row}\n{row}"),
        format!("{row}\nplatform.dma.begin"),
        String::new(),
    ] {
        assert!(verify(&invalid).is_err());
    }
}
