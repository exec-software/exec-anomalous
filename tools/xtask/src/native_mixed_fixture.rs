//! Package the frozen service-free Matrix and Ny fixture for a native boot.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

use anomalous_program_flow::{encode, sha256, validation_workspace};

use super::{program_manifest::hex, proof_input};

const fixture_path: &str = "tools/xtask/fixtures/native-mixed/mixed.nil";
pub(super) const edition_bytes: usize = 682;
pub(super) const edition_sha256: &str =
    "2ff080cb50465b087b7de2cfa48ee288fa56e6dd1ab3fdc56b6d36fa208593ea";
pub(super) const package_bytes: usize = 884;
const package_sha256: &str = "715a3dc83098f522db96896b0da412bc36512a9bb1b49a6947e0d387e4914988";
const package_fnv: u64 = 0xd82917946e905823;

pub(super) fn verify_package(bytes: &[u8]) -> Result<(), String> {
    let fnv = bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    if bytes.len() != package_bytes || fnv != package_fnv || hex(&sha256(bytes)) != package_sha256 {
        return Err("native mixed fixture differs from its package pins".into());
    }
    Ok(())
}

fn encode_fixture(edition: &[u8]) -> Result<Vec<u8>, String> {
    if edition.len() != edition_bytes || hex(&sha256(edition)) != edition_sha256 {
        return Err("native mixed fixture differs from its compiler output pins".into());
    }
    let mut workspace = validation_workspace::new();
    let mut package = vec![0; package_bytes];
    let length = encode(edition, &mut package, &mut workspace)
        .map_err(|error| format!("encode native mixed fixture: {}", error.as_str()))?;
    verify_package(&package[..length])?;
    Ok(package)
}

pub(super) fn package_fixture(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let source = root.join(fixture_path);
    let edition = proof_input::read(&source, edition_bytes)
        .map_err(|error| format!("read {}: {error}", source.display()))?;
    // The host flow validator has a fixed workspace larger than a test stack.
    let package = thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || encode_fixture(&edition))
        .map_err(|error| format!("start native mixed fixture encoder: {error}"))?
        .join()
        .map_err(|_| "native mixed fixture encoder panicked")??;
    let directory = build.join("native-mixed");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("create {}: {error}", directory.display()))?;
    let path = directory.join("mixed.re");
    fs::write(&path, package).map_err(|error| format!("write {}: {error}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_program_executor::{console_request, console_sink, error, flow, service_error};
    use anomalous_program_flow::{admit, derivation_profile};

    struct no_console;

    impl console_sink for no_console {
        fn write(&mut self, _: console_request<'_>) -> Result<(), service_error> {
            panic!("the mixed fixture attempted a console write");
        }
    }

    #[test]
    fn mixed_fixture_executes_at_zero_service_ceiling_with_bounded_fuel() {
        thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let edition = include_bytes!("../fixtures/native-mixed/mixed.nil");
                let package = encode_fixture(edition).unwrap();
                let mut validation = validation_workspace::new();
                let admitted = admit(&package, 0, &mut validation).unwrap();
                assert_eq!(admitted.profile(), derivation_profile);
                assert_eq!(admitted.edition(), edition);
                assert_eq!(admitted.required_services(), 0);
                assert_eq!(admitted.granted_services(), 0);
                let mut workspace = flow::execution_workspace::new();
                for (fuel, expected, count, line) in [
                    (64, Ok(42), 14, 24),
                    (2, Err(error::instruction_limit), 2, 6),
                ] {
                    let execution = flow::execute(
                        &admitted,
                        flow::limits {
                            instructions: fuel,
                            output_bytes: 0,
                            ..flow::limits::default()
                        },
                        &mut workspace,
                        &mut no_console,
                    );
                    assert_eq!(execution.outcome, expected);
                    assert_eq!(execution.statistics.instructions, count);
                    assert_eq!(execution.statistics.console_calls, 0);
                    assert_eq!(execution.statistics.output_bytes, 0);
                    assert_eq!(execution.edition_identity, admitted.identity());
                    assert_eq!(execution.line, line);
                }
                assert!(verify_package(&package[..package_bytes - 1]).is_err());
                let mut changed = package;
                changed[package_bytes - 1] ^= 1;
                assert!(verify_package(&changed).is_err());
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
