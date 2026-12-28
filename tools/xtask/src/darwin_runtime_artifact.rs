//! Host-side static link for the opt-in Darwin C ABI proof (ADR 0274).
//! Only the Ny leaf needs a second assembler. Leave the vessel SDK intact.

use super::{darwin_process, ny_vessel_artifact, remove_optional_file};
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

pub(super) fn fixture(root: &Path, build: &Path) -> Result<Vec<u8>, String> {
    let sdk = ny_vessel_artifact::checked_sdk(root)?;
    let assembler = env::var_os(assembler_var)
        .ok_or_else(|| format!("set {assembler_var} to nilassembler with --export (NIL-0236)"))?;
    let assembler =
        fs::canonicalize(assembler).map_err(|e| format!("resolve {assembler_var}: {e}"))?;
    let out = build.join("darwin-runtime");
    fs::create_dir_all(&out).map_err(|e| format!("create Darwin link directory: {e}"))?;
    let out = fs::canonicalize(out).map_err(|e| format!("resolve Darwin link directory: {e}"))?;
    let payload = out.join("payload.bin");
    remove_optional_file(&payload)?;
    let status = Command::new("make")
        .current_dir(root.join("grimoire/darwin"))
        .env("NILCOMPILER", sdk.join("nilcompiler"))
        .env("NILASSEMBLER", assembler)
        .env("OUT", &out)
        .arg("all")
        .status()
        .map_err(|e| format!("build grimoire/darwin (run ./setup.sh first): {e}"))?;
    if !status.success() {
        return Err(format!(
            "Darwin runtime link failed ({status}), check {assembler_var} and binutils"
        ));
    }
    wrap(&fs::read(payload).map_err(|e| format!("read Darwin link output: {e}"))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darwin_runtime_rejects_substituted_and_partial_links_before_packaging() {
        for size in [0, 407, 408, 409] {
            assert!(wrap(&vec![0xcc; size]).is_err());
        }
        assert!(wrap(&darwin_process::fixture()[0x168..]).is_err());
    }
}
