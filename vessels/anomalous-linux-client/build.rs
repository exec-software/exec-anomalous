use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(android_ndk_guest)");
    println!("cargo:rerun-if-env-changed=ANOMALOUS_NDK_GUEST_ROOT");
    if let Some(root) = env::var_os("ANOMALOUS_NDK_GUEST_ROOT") {
        // Scope the opt-in to the exact private snapshot made by guest-smoke.sh.
        // Even an inherited variable must never replace another build's entry.
        let root = PathBuf::from(root);
        let package = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
        assert_eq!(root.join("vessels/anomalous-linux-client"), package);
        assert_eq!(env::var("TARGET").unwrap(), "x86_64-unknown-none");
        assert!(env::var_os("CARGO_FEATURE_TLS").is_none());
        for name in ["entry.o", "startup.o"] {
            let object = root.join("target/android-ndk").join(name);
            println!("cargo:rerun-if-changed={}", object.display());
            println!(
                "cargo:rustc-link-arg-bin=anomalous-linux-client={}",
                object.display()
            );
        }
        println!("cargo:rustc-cfg=android_ndk_guest");
    }
    println!("cargo:rerun-if-changed=linux-client.ld");
    let script = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("linux-client.ld");
    println!(
        "cargo:rustc-link-arg-bin=anomalous-linux-client=-T{}",
        script.display()
    );
    println!("cargo:rustc-link-arg-bin=anomalous-linux-client=--build-id=none");
    println!("cargo:rustc-link-arg-bin=anomalous-linux-client=-z");
    println!("cargo:rustc-link-arg-bin=anomalous-linux-client=max-page-size=0x1000");
}
