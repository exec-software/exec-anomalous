use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=probe.ld");
    let script = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("probe.ld");
    println!("cargo:rustc-link-arg=-T{}", script.display());
    println!("cargo:rustc-link-arg=--build-id=none");
    println!("cargo:rustc-link-arg=-z");
    println!("cargo:rustc-link-arg=max-page-size=0x1000");
}
