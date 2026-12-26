use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=native-manifest-loader.ld");
    let script =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("native-manifest-loader.ld");
    println!(
        "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=-T{}",
        script.display()
    );
    // The freestanding target invokes rust-lld directly, without a cc driver.
    println!("cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--build-id=none");
    println!("cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=-z");
    println!("cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=max-page-size=0x1000");
    if env::var_os("CARGO_FEATURE_NATIVE_EXECUTION").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_execution=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_RENDERER_PERSISTENCE").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_renderer_persistence=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_RENDERER_SIDEBAR").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_renderer_sidebar=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_RENDERER_DESKTOP").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_renderer_desktop=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_RENDERER_PREFERENCES").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_renderer_preferences=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_SETUP_BRIDGE").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_setup_bridge=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_SETUP_COMPLETION").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_setup_completion=1"
        );
    }
    if env::var_os("CARGO_FEATURE_NATIVE_SETUP").is_some() {
        println!(
            "cargo:rustc-link-arg-bin=anomalous-native-manifest-loader=--defsym=anomalous_native_manifest_loader_setup=1"
        );
    }
}
