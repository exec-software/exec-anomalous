use std::{env, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=workspace.ld");
    let script = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("workspace.ld");
    println!(
        "cargo:rustc-link-arg-bin=anomalous-workspace-service=-T{}",
        script.display()
    );
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=--build-id=none");
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=-z");
    println!("cargo:rustc-link-arg-bin=anomalous-workspace-service=max-page-size=0x1000");
}
