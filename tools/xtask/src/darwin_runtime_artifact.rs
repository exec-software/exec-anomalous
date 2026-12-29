//! Build pinned Darwin executables and optional dylibs (ADRs 0274–0278).
//! Only the Ny leaf needs a second assembler. Leave the vessel SDK intact.

use super::{
    darwin_application_smoke::profile, darwin_process, ny_vessel_artifact, remove_optional_file,
};
use std::{env, fs, path::Path, process::Command};

const assembler_var: &str = "ANOMALOUS_DARWIN_NILASSEMBLER";
const payload_sha256: &str = "30682c437f0df18f7d120d3206ef4ebf8a838bf319e2b33c677f1847c316b33b";

fn wrap(code: &[u8]) -> Result<Vec<u8>, String> {
    if code.len() != 408 || darwin_process::sha256(code)? != payload_sha256 {
        return Err(
            "Darwin static link differs from the reviewed caller, bindings and Ny leaf".into(),
        );
    }
    Ok(darwin_process::image_with_code(code))
}

// Verify the entire private link before taking either resolved section.
const c_link_sha256: &str = "0300defa015894c694f1c64d1e62e0e0dbdab522d53edd581cb75876c0970413";
const dimension_var: &str = "ANOMALOUS_DARWIN_DIMENSION";

fn wrap_c(linked: &[u8]) -> Result<Vec<u8>, String> {
    if linked.len() != 4480 || darwin_process::sha256(linked)? != c_link_sha256 {
        return Err("Darwin C link differs from the reviewed Mach-O consumer and library".into());
    }
    // Keep __text and __const at LLD's addresses. The old header, LC_MAIN,
    // dylinker command and link-edit data never enter the guest.
    let mut code = vec![0xcc; 0x2b0 - 0x168];
    code.extend_from_slice(&linked[0x2b0..0x401]);
    Ok(darwin_process::image_with_entry(&code, 0x1_0000_02b0))
}

pub(super) fn fixture(root: &Path, build: &Path) -> Result<Vec<u8>, String> {
    wrap(&link(
        root,
        &build.join("darwin-runtime"),
        "all",
        "payload.bin",
        None,
    )?)
}

pub(super) fn c_fixture(root: &Path, build: &Path) -> Result<Vec<u8>, String> {
    let kit = env::var_os(dimension_var)
        .ok_or_else(|| format!("set {dimension_var} to the Dimension kit root (ADR 0275)"))?;
    let kit = fs::canonicalize(kit).map_err(|e| format!("resolve {dimension_var}: {e}"))?;
    wrap_c(&link(
        root,
        &build.join("darwin-c"),
        "check-c",
        "linked.macho",
        Some(&kit),
    )?)
}

pub(super) const dylib: &str = "libanomalous_darwin.dylib";
pub(super) const reply_dylib: &str = "libanomalous_reply.dylib";
pub(super) struct linked_files {
    pub client: Vec<u8>,
    pub library: Vec<u8>,
    pub reply: Option<Vec<u8>>,
}

pub(super) fn linked(root: &Path, build: &Path, kind: profile) -> Result<linked_files, String> {
    let kit = env::var_os(dimension_var)
        .ok_or_else(|| format!("set {dimension_var} to the Dimension kit root"))?;
    let kit = fs::canonicalize(kit).map_err(|e| format!("resolve {dimension_var}: {e}"))?;
    let (directory, target, client_pin, binding_pin) = match kind {
        profile::discovery => (
            "darwin-discovery",
            "check-discovery",
            discovery_executable_pin,
            startup_library_pin,
        ),
        profile::startup => (
            "darwin-startup",
            "check-startup",
            startup_executable_pin,
            startup_library_pin,
        ),
        profile::dynamic => (
            "darwin-dynamic",
            "check-dynamic",
            executable_pin,
            library_pin,
        ),
        _ => return Err("expected a linked Darwin profile".into()),
    };
    let startup = kind != profile::dynamic;
    let out = build.join(directory);
    remove_optional_file(&out.join(dylib))?;
    if startup {
        remove_optional_file(&out.join(reply_dylib))?;
    }
    let client = link(root, &out, target, "consumer.macho", Some(&kit))?;
    check_dynamic_file(&client, client_pin)?;
    Ok(linked_files {
        client,
        library: read_library(&out, binding_pin)?,
        reply: startup.then(|| read_library(&out, reply_pin)).transpose()?,
    })
}

fn read_library(directory: &Path, pin: file_pin) -> Result<Vec<u8>, String> {
    let bytes = super::linux_process::read_bounded(&directory.join(pin.0), pin.1 as u64)?;
    check_dynamic_file(&bytes, pin)?;
    Ok(bytes)
}

pub(super) fn catalog(directory: &Path) -> Result<[Vec<u8>; 2], String> {
    Ok([
        read_library(directory, startup_library_pin)?,
        read_library(directory, reply_pin)?,
    ])
}

type file_pin = (&'static str, usize, &'static str);
const executable_pin: file_pin = (
    "executable",
    8568,
    "c646455e3e36e84df81a4e7a3d81946018757e198a6f27454fc0c6f47a8e9fa3",
);
const library_pin: file_pin = (
    dylib,
    4424,
    "818ea0ea83e0ecf70d2eab4abe28a6626a61146fd90b88b192cb83efc07d22cf",
);

const discovery_executable_pin: file_pin = (
    "consumer.macho",
    8520,
    "66ee05ec0d0721a5598d31c6395e8a7cb069bf58acf6bd4b19e66b51ffecf082",
);
const startup_executable_pin: file_pin = (
    "consumer.macho",
    8568,
    "9d569ce0db62b7d09eb59dfe0e535dd62522ae73a36be497102166deb8745202",
);

const startup_library_pin: file_pin = (
    "libanomalous_darwin.dylib",
    8632,
    "288691ab88d038f5ae2f319d445d894874e63e4fe6a91311225bdd07b5c2fe2e",
);

const reply_pin: file_pin = (
    "libanomalous_reply.dylib",
    8584,
    "f8534e61563c52db10e1bd27bf3f594cde5484a8021a4ac82f0fe38dca19122c",
);

fn check_dynamic_file(bytes: &[u8], (name, size, digest): file_pin) -> Result<(), String> {
    if bytes.len() != size || darwin_process::sha256(bytes)? != digest {
        return Err(format!(
            "Darwin dynamic {name} differs from the reviewed file"
        ));
    }
    Ok(())
}

fn link(
    root: &Path,
    output: &Path,
    target: &str,
    name: &str,
    kit: Option<&Path>,
) -> Result<Vec<u8>, String> {
    let sdk = ny_vessel_artifact::checked_sdk(root)?;
    let assembler = env::var_os(assembler_var)
        .ok_or_else(|| format!("set {assembler_var} to nilassembler with --export (NIL-0236)"))?;
    let assembler =
        fs::canonicalize(assembler).map_err(|e| format!("resolve {assembler_var}: {e}"))?;
    fs::create_dir_all(output).map_err(|e| format!("create Darwin link directory: {e}"))?;
    let out =
        fs::canonicalize(output).map_err(|e| format!("resolve Darwin link directory: {e}"))?;
    let payload = out.join(name);
    remove_optional_file(&payload)?;
    let mut make = Command::new("make");
    if let Some(path) = kit {
        make.env(dimension_var, path);
    }
    let status = make
        .current_dir(root.join("grimoire/darwin"))
        .env("NILCOMPILER", sdk.join("nilcompiler"))
        .env("NILASSEMBLER", assembler)
        .env("OUT", &out)
        .arg(target)
        .status()
        .map_err(|e| format!("build grimoire/darwin (run ./setup.sh first): {e}"))?;
    if !status.success() {
        return Err(format!(
            "Darwin {target} failed ({status}), check {assembler_var} and the documented link tools"
        ));
    }
    fs::read(payload).map_err(|e| format!("read Darwin link output: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_files_reject_substitution_and_incomplete_inputs() {
        for pin in [
            executable_pin,
            library_pin,
            startup_executable_pin,
            startup_library_pin,
            reply_pin,
        ] {
            let (name, size, _) = pin;
            for length in [0, size - 1, size, size + 1] {
                let err = check_dynamic_file(&vec![0; length], pin).unwrap_err();
                assert!(err.contains(name));
            }
        }
    }

    #[test]
    fn darwin_c_rejects_truncation_extra_bytes_and_unreviewed_link_metadata() {
        for size in [0, 1025, 4479, 4480, 4481] {
            assert!(wrap_c(&vec![0xcc; size]).is_err());
        }
        assert!(wrap_c(&darwin_process::fixture()).is_err());
    }

    #[test]
    fn darwin_runtime_rejects_substituted_and_partial_links_before_packaging() {
        for size in [0, 407, 408, 409] {
            assert!(wrap(&vec![0xcc; size]).is_err());
        }
        assert!(wrap(&darwin_process::fixture()[0x168..]).is_err());
    }
}
