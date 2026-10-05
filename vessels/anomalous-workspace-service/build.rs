use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=workspace.ld");
    println!("cargo:rerun-if-changed=owned-workspace.ld");
    println!("cargo:rerun-if-changed=src/entry.S");
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let owned = env::var_os("CARGO_FEATURE_OWNED_ADMISSION").is_some();
    let script = manifest.join(if owned {
        "owned-workspace.ld"
    } else {
        "workspace.ld"
    });
    let mailbox = if owned {
        "0x0000000000800000"
    } else {
        "0x0000600000080000"
    };
    // Generate only the selected address. The legacy assembly and Rust source
    // locations stay unchanged; opt-in admission does not perturb its payload.
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let entry = fs::read_to_string(manifest.join("src/entry.S")).unwrap();
    assert_eq!(entry.matches("@workspace_mailbox@").count(), 1);
    let entry_path = output.join("workspace-entry.S");
    fs::write(
        &entry_path,
        entry
            .replace("@workspace_mailbox@", mailbox)
            .replace("@owned_admission@", if owned { "1" } else { "0" }),
    )
    .unwrap();
    fs::write(output.join("mailbox.rs"), mailbox).unwrap();
    println!("cargo:rustc-env=WORKSPACE_ENTRY={}", entry_path.display());
    println!(
        "cargo:rustc-link-arg-bin=anomalous-workspace-service=-T{}",
        script.display()
    );
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=--build-id=none");
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=-z");
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=max-page-size=0x1000");
}
