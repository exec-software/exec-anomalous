.PHONY: native-setup-inspect native-setup-image native-setup-smoke
.PHONY: native-setup-state-inspect native-setup-state-image native-setup-state-smoke
.PHONY: native-setup-completion-inspect native-setup-completion-image native-setup-completion-smoke
.PHONY: native-renderer-preferences-inspect native-renderer-preferences-image native-renderer-preferences-smoke
.PHONY: native-renderer-desktop-inspect native-renderer-desktop-image native-renderer-desktop-smoke
.PHONY: native-renderer-baseline-inspect native-renderer-baseline-image native-renderer-baseline-smoke
.PHONY: native-renderer-persistence-inspect native-renderer-persistence-image native-renderer-persistence-smoke
.PHONY: native-renderer-conversation-inspect native-renderer-conversation-image native-renderer-conversation-smoke
.PHONY: native-renderer-sidebar-inspect native-renderer-sidebar-image native-renderer-sidebar-smoke native-renderer-replies-smoke
.PHONY: native-setup-bridge-inspect native-setup-bridge-image native-setup-bridge-smoke
.PHONY: conversation-preferences-proof conversation-preferences-freestanding-proof
.PHONY: sidebar-preferences-proof sidebar-preferences-freestanding-proof
.PHONY: setup-completion-proof desktop-preferences-proof desktop-preferences-freestanding-proof
.PHONY: native-execution-inspect native-execution-image native-execution-smoke
.PHONY: native-manifest-inspect native-manifest-image native-manifest-smoke owned-workspace-cpu-image owned-workspace-cpu-inspect owned-workspace-cpu-smoke
.PHONY: owned-workspace-image owned-workspace-inspect owned-workspace-smoke
.PHONY: elf-relaunch-inspect elf-relaunch-image elf-relaunch-smoke native-relaunch-inspect native-relaunch-image native-relaunch-smoke elf-document-inspect elf-document-image elf-document-smoke native-runtime-inspect native-runtime-image native-runtime-smoke native-program-inspect native-program-image native-program-smoke native-document-inspect native-document-image native-document-smoke shared-veil-inspect shared-veil-image shared-veil-smoke veil-application-inspect veil-application-image veil-application-smoke linux-application-inspect linux-application-image linux-application-smoke elf-application-inspect elf-application-image elf-application-smoke native-application-inspect native-application-image native-application-smoke ny-object-inspect ny-object-image ny-object-smoke application-profile-image application-profile-smoke owned-dispatcher-image owned-dispatcher-smoke dispatcher-image dispatcher-smoke workspace-image workspace-run workspace-smoke workspace-editor-smoke workspace-virtualbox check circle-smoke clean control-smoke desktop-image desktop-run desktop-smoke desktop-virtualbox display-demo display-vessel-smoke fault-smoke image input-wait-smoke interrupt-smoke memory-smoke normal-exclusion rite-smoke run scheduler-smoke semantic-presentation-all-features-link semantic-presentation-inspect semantic-presentation-smoke semantic-surface-transport-all-features-link semantic-surface-transport-inspect semantic-surface-transport-smoke shell-smoke shell-vessel-smoke smoke supervised-renderer-all-features-link supervised-renderer-demo supervised-renderer-inspect supervised-renderer-smoke supervision-smoke virtualbox

image:
	cargo xtask image

run:
	cargo xtask qemu

smoke:
	cargo xtask smoke

.PHONY: threshold-stream-smoke
threshold-stream-smoke: image
	python3 -B scripts/test_threshold_stream.py build/anomalous.img

fault-smoke:
	cargo xtask fault-smoke

circle-smoke:
	cargo xtask circle-smoke

control-smoke:
	cargo xtask control-smoke

rite-smoke:
	cargo xtask rite-smoke

dispatcher-image:
	cargo xtask dispatcher-image

dispatcher-smoke:
	cargo xtask dispatcher-smoke

.PHONY: source-mapping-zero-image source-mapping-zero-smoke
source-mapping-zero-image:
	cargo xtask source-mapping-zero-image

source-mapping-zero-smoke:
	cargo xtask source-mapping-zero-smoke

.PHONY: source-mapping-write-inspect source-mapping-write-image source-mapping-write-smoke
source-mapping-write-inspect:
	cargo xtask source-mapping-write-inspect

source-mapping-write-image:
	cargo xtask source-mapping-write-image

source-mapping-write-smoke:
	cargo xtask source-mapping-write-smoke

.PHONY: source-mapping-execute-inspect source-mapping-execute-image source-mapping-execute-smoke
source-mapping-execute-inspect:
	cargo xtask source-mapping-execute-inspect

source-mapping-execute-image:
	cargo xtask source-mapping-execute-image

source-mapping-execute-smoke:
	cargo xtask source-mapping-execute-smoke

.PHONY: android-ndk-inspect android-ndk-guest-smoke
android-ndk-inspect:
	python3 -B tools/android-ndk/test_inspect.py

android-ndk-guest-smoke:
	tools/android-ndk/guest-smoke.sh

.PHONY: android-linker-image android-linker-smoke
android-linker-image:
	cargo xtask build-android-linker

android-linker-smoke:
	cargo xtask smoke-android-linker

.PHONY: linux-loader-entry-inspect linux-loader-entry-image linux-loader-entry-smoke
linux-loader-entry-inspect:
	cargo xtask linux-loader-entry-inspect

linux-loader-entry-image:
	cargo xtask build-linux-loader-entry

linux-loader-entry-smoke:
	cargo xtask smoke-linux-loader-entry

.PHONY: linux-loader-echo-image linux-loader-echo-smoke
linux-loader-echo-image:
	cargo xtask build-linux-loader-echo

linux-loader-echo-smoke:
	cargo xtask smoke-linux-loader-echo

.PHONY: linux-loader-cat-image linux-loader-cat-smoke
linux-loader-cat-image:
	cargo xtask build-linux-loader-cat

linux-loader-cat-smoke:
	cargo xtask smoke-linux-loader-cat

.PHONY: linux-tls-inspect linux-tls-image linux-tls-smoke
linux-tls-inspect:
	cargo xtask linux-tls-inspect

linux-tls-image:
	cargo xtask build-linux-tls

linux-tls-smoke:
	cargo xtask smoke-linux-tls

shared-veil-inspect:
	cargo xtask shared-veil-inspect

shared-veil-image:
	cargo xtask build-shared-veil

shared-veil-smoke:
	cargo xtask smoke-shared-veil

veil-application-inspect:
	cargo xtask veil-application-inspect

veil-application-image:
	cargo xtask build-veil-application

veil-application-smoke:
	cargo xtask smoke-veil-application

linux-application-inspect:
	cargo xtask linux-application-inspect

linux-application-image:
	cargo xtask build-linux-application

linux-application-smoke:
	cargo xtask smoke-linux-application

elf-application-inspect:
	cargo xtask elf-application-inspect

elf-application-image:
	cargo xtask elf-application-image

elf-application-smoke:
	cargo xtask elf-application-smoke

elf-relaunch-inspect:
	cargo xtask elf-relaunch-inspect

elf-relaunch-image:
	cargo xtask elf-relaunch-image

elf-relaunch-smoke:
	cargo xtask elf-relaunch-smoke

native-relaunch-inspect:
	cargo xtask native-relaunch-inspect

native-relaunch-image:
	cargo xtask native-relaunch-image

native-relaunch-smoke:
	cargo xtask native-relaunch-smoke

elf-document-inspect:
	cargo xtask elf-document-inspect

elf-document-image:
	cargo xtask elf-document-image

elf-document-smoke:
	cargo xtask elf-document-smoke

native-document-inspect:
	cargo xtask native-document-inspect

native-document-image:
	cargo xtask native-document-image

native-document-smoke:
	cargo xtask native-document-smoke

native-runtime-inspect:
	cargo xtask native-runtime-inspect

native-runtime-image:
	cargo xtask build-native-runtime

native-runtime-smoke:
	cargo xtask smoke-native-runtime

native-setup-inspect:
	cargo xtask native-setup-inspect

native-setup-image:
	cargo xtask build-native-setup

native-setup-smoke:
	cargo xtask smoke-native-setup

native-setup-state-inspect:
	cargo xtask native-setup-state-inspect

native-setup-state-image:
	cargo xtask build-native-setup-state

native-setup-state-smoke:
	cargo xtask smoke-native-setup-state

native-setup-completion-inspect:
	cargo xtask native-setup-completion-inspect

native-setup-completion-image:
	cargo xtask build-native-setup-completion

native-setup-completion-smoke:
	cargo xtask smoke-native-setup-completion

native-renderer-baseline-inspect:
	cargo xtask native-renderer-baseline-inspect

native-renderer-baseline-image:
	cargo xtask build-native-renderer-baseline

native-renderer-baseline-smoke:
	cargo xtask smoke-native-renderer-baseline

.PHONY: native-renderer-comparison-smoke
native-renderer-comparison-smoke: native-renderer-baseline-image
	@set -eu; umask 077; work=$$(mktemp -d); \
	trap 'rm -rf -- "$$work"' EXIT; \
	python3 -B scripts/preview_native_antimatter.py --self-test --receipt "$$work/reader.json"; \
	python3 -B scripts/compare_antimatter_receipts.py "$$work/reader.json"; \
	python3 -B scripts/preview_native_antimatter.py --self-test --replay --receipt "$$work/replay.json"; \
	python3 -B scripts/compare_antimatter_receipts.py "$$work/replay.json"

.PHONY: native-renderer-residency-smoke
native-renderer-residency-smoke:
	cargo xtask smoke-native-renderer-residency

native-renderer-persistence-inspect:
	cargo xtask native-renderer-persistence-inspect

native-renderer-persistence-image:
	cargo xtask build-native-renderer-persistence

native-renderer-persistence-smoke:
	cargo xtask smoke-native-renderer-persistence

native-renderer-conversation-inspect:
	cargo xtask native-renderer-conversation-inspect

native-renderer-conversation-image:
	cargo xtask build-native-renderer-conversation

native-renderer-conversation-smoke:
	cargo xtask smoke-native-renderer-conversation

native-renderer-sidebar-inspect:
	cargo xtask native-renderer-sidebar-inspect

native-renderer-sidebar-image:
	cargo xtask build-native-renderer-sidebar

native-renderer-sidebar-smoke:
	cargo xtask smoke-native-renderer-sidebar

native-renderer-replies-smoke:
	cargo xtask smoke-native-renderer-replies

native-renderer-desktop-inspect:
	cargo xtask native-renderer-desktop-inspect

native-renderer-desktop-image:
	cargo xtask build-native-renderer-desktop

native-renderer-desktop-smoke:
	cargo xtask smoke-native-renderer-desktop

native-renderer-preferences-inspect:
	cargo xtask native-renderer-preferences-inspect

native-renderer-preferences-image:
	cargo xtask build-native-renderer-preferences

native-renderer-preferences-smoke:
	cargo xtask smoke-native-renderer-preferences

native-setup-bridge-inspect:
	cargo xtask native-setup-bridge-inspect

native-setup-bridge-image:
	cargo xtask build-native-setup-bridge

native-setup-bridge-smoke:
	cargo xtask smoke-native-setup-bridge

conversation-preferences-proof:
	cargo xtask conversation-preferences-proof

conversation-preferences-freestanding-proof:
	cargo xtask conversation-preferences-freestanding-proof

sidebar-preferences-proof:
	cargo xtask sidebar-preferences-proof

sidebar-preferences-freestanding-proof:
	cargo xtask sidebar-preferences-freestanding-proof

desktop-preferences-proof:
	cargo xtask desktop-preferences-proof

desktop-preferences-freestanding-proof:
	cargo xtask desktop-preferences-freestanding-proof

setup-completion-proof:
	cargo xtask setup-completion-proof

native-execution-inspect:
	cargo xtask native-execution-inspect

native-execution-image:
	cargo xtask build-native-execution

native-execution-smoke:
	cargo xtask smoke-native-execution

native-manifest-inspect:
	cargo xtask native-manifest-inspect

native-manifest-image:
	cargo xtask build-native-manifest

native-manifest-smoke:
	cargo xtask smoke-native-manifest

native-program-inspect:
	cargo xtask native-program-inspect

native-program-image:
	cargo xtask build-native-program

native-program-smoke:
	cargo xtask smoke-native-program

.PHONY: program-manifest-proof
program-manifest-proof:
	cargo xtask program-manifest-proof

native-application-inspect:
	cargo xtask native-application-inspect

native-application-image:
	cargo xtask native-application-image

native-application-smoke:
	cargo xtask native-application-smoke

ny-object-inspect:
	cargo xtask ny-object-inspect

ny-object-image:
	cargo xtask ny-object-image

ny-object-smoke:
	cargo xtask ny-object-smoke

application-profile-image:
	cargo xtask application-profile-image

application-profile-smoke:
	cargo xtask application-profile-smoke

owned-dispatcher-image:
	cargo xtask owned-dispatcher-image

owned-dispatcher-smoke:
	cargo xtask owned-dispatcher-smoke

.PHONY: owned-multi-region-image owned-multi-region-smoke
owned-multi-region-image:
	cargo xtask owned-multi-region-image

owned-multi-region-smoke:
	cargo xtask owned-multi-region-smoke

.PHONY: owned-source-image owned-source-smoke
owned-source-image:
	cargo xtask build-owned-source

owned-source-smoke:
	cargo xtask smoke-owned-source

.PHONY: owned-tls-image owned-tls-smoke
owned-tls-image:
	cargo xtask build-owned-tls

owned-tls-smoke:
	cargo xtask smoke-owned-tls

scheduler-smoke:
	cargo xtask scheduler-smoke

supervision-smoke:
	cargo xtask supervision-smoke

shell-vessel-smoke:
	cargo xtask shell-vessel-smoke

memory-smoke:
	cargo xtask memory-smoke

interrupt-smoke:
	cargo xtask interrupt-smoke

input-wait-smoke:
	cargo xtask input-wait-smoke

display-vessel-smoke:
	cargo xtask display-vessel-smoke

display-demo:
	cargo xtask display-demo

supervised-renderer-inspect:
	cargo xtask supervised-renderer-inspect

supervised-renderer-all-features-link:
	cargo xtask supervised-renderer-all-features-link

supervised-renderer-smoke:
	cargo xtask supervised-renderer-smoke

supervised-renderer-demo:
	cargo xtask supervised-renderer-demo

semantic-surface-transport-inspect:
	cargo xtask semantic-surface-transport-inspect

semantic-surface-transport-all-features-link:
	cargo xtask semantic-surface-transport-all-features-link

semantic-surface-transport-smoke:
	cargo xtask semantic-surface-transport-smoke

semantic-presentation-inspect:
	cargo xtask semantic-presentation-inspect

semantic-presentation-all-features-link:
	cargo xtask semantic-presentation-all-features-link

semantic-presentation-smoke:
	cargo xtask semantic-presentation-smoke

normal-exclusion:
	cargo xtask normal-exclusion

shell-smoke:
	cargo xtask shell-smoke

virtualbox: image
	./scripts/run-virtualbox.sh

desktop-image:
	cargo xtask desktop-image

desktop-run:
	cargo xtask desktop-run

desktop-smoke:
	cargo xtask desktop-smoke

desktop-virtualbox: desktop-image
	ANOMALOUS_VM_MODE=desktop ./scripts/run-virtualbox.sh

workspace-image:
	cargo xtask workspace-image

owned-workspace-cpu-image:
	cargo xtask owned-workspace-cpu-image

owned-workspace-cpu-inspect:
	cargo xtask owned-workspace-cpu-inspect

owned-workspace-cpu-smoke:
	cargo xtask owned-workspace-cpu-smoke

owned-workspace-image:
	cargo xtask owned-workspace-image

owned-workspace-inspect:
	cargo xtask owned-workspace-inspect

owned-workspace-smoke:
	cargo xtask owned-workspace-smoke

workspace-run:
	cargo xtask workspace-run

workspace-smoke:
	cargo xtask workspace-smoke

workspace-editor-smoke:
	cargo xtask workspace-editor-smoke

workspace-virtualbox: workspace-image
	ANOMALOUS_VM_MODE=workspace ./scripts/run-virtualbox.sh

# Oculus, the windowing layer: written in Matrix, built and proved by its own
# Makefile, and reachable from here so that the root is the one place a
# contributor has to know about.
#
# Each of these was unreachable from the repository root until 2026-12-23. The
# layer had seven proofs, `oculus-smoke` exposed the hello-world one, and the
# other six could be run only by knowing to change directory -- while all seven
# were in fact failing, because the Ny toolchain rename left `oculus/Makefile`
# looking for binaries that no longer exist. A proof nothing runs is a proof
# that has stopped being one.
oculus_suites := smoke scene-smoke manager-smoke compositor-smoke input-smoke \
    appearance-smoke session-smoke lattice-smoke arrange-smoke present-smoke \
    stage-smoke pointing-smoke painting-smoke pane-smoke free-smoke move-smoke
oculus_targets := $(addprefix oculus-,$(oculus_suites))
oculus_host_targets := oculus-commands-smoke oculus-canvas oculus-canvas-smoke oculus-canvas-preview-smoke oculus-inspection-smoke \
    oculus-wiring oculus-wiring-smoke oculus-wiring-preview-smoke \
    oculus-layout-smoke oculus-profile-smoke oculus-lambda-stage-smoke \
    oculus-desks-smoke oculus-history-smoke oculus-uniscreen oculus-uniscreen-smoke \
    oculus-lambda-smoke oculus-lambda-web oculus-lambda-web-smoke
.PHONY: $(oculus_targets) oculus-all-smoke $(oculus_host_targets)
$(oculus_targets) $(oculus_host_targets):
	$(MAKE) -C oculus $(@:oculus-%=%)

# Lambda is an optional external source checkout. The standalone suite only
# requires this repository and its shared runtime.
oculus-all-smoke:
	$(MAKE) -C oculus check

.PHONY: archon-smoke archon-check
archon-smoke:
	$(MAKE) -C grimoire/matrix smoke

archon-check:
	$(MAKE) -C grimoire/matrix check

check:
	cargo fmt --all -- --check
	python3 scripts/native-interactive-proof-test.py
	python3 scripts/native-editor-workspace-proof-test.py
	python3 -B -m unittest discover -s tools -p test_verify_linux_process.py
	cargo test --package anomalous-abi
	cargo test --package anomalous-editor-contract
	cargo test --package anomalous-editor-contract --features remote_editor
	cargo test --package anomalous-native-runtime
	cargo test --package anomalous-native-runtime --features native_renderer_desktop
	cargo test --package anomalous-native-runtime --features native_renderer_sidebar
	cargo test --package anomalous-native-runtime --features native_renderer_conversation
	cargo test --package anomalous-native-runtime --features native_renderer_persistence
	cargo test --package anomalous-native-runtime --features native_renderer_baseline
	cargo test --package anomalous-program-manifest --all-features
	cargo test --package anomalous-program-executor
	cargo test --package anomalous-program-executor --features native_renderer_persistence
	cargo test --package anomalous-program-executor --features native_renderer_baseline
	cargo test --package anomalous-program-flow
	cargo test --package anomalous-program-flow --features host_conformance
	cargo test --package anomalous-program-executor --features host_conformance
	python3 scripts/program_execution_proof.py --self-test
	python3 scripts/program_flow_proof.py --self-test
	python3 scripts/program_scalar_flow_proof.py --self-test
	python3 scripts/program_conformance_proof.py --self-test
	python3 scripts/program_text_proof.py --self-test
	python3 scripts/program_array_proof.py --self-test
	python3 scripts/program_callable_proof.py --self-test
	python3 scripts/program_record_proof.py --self-test
	python3 scripts/program_global_proof.py --self-test
	python3 scripts/program_enum_proof.py --self-test
	python3 scripts/program_source_debug_proof.py --self-test
	python3 scripts/program_typed_scalars_proof.py --self-test
	python3 scripts/program_nested_records_proof.py --self-test
	python3 scripts/program_hygienic_locals_proof.py --self-test
	python3 scripts/program_indexed_storage_proof.py --self-test
	python3 scripts/program_boolean_control_proof.py --self-test
	python3 scripts/program_cross_book_proof.py --self-test
	python3 scripts/program_cross_language_proof.py --self-test
	python3 scripts/program_class_twins_proof.py --self-test
	python3 scripts/program_disjoint_classes_proof.py --self-test
	python3 scripts/program_choice_records_proof.py --self-test
	python3 scripts/program_binary_v5_proof.py --self-test
	python3 scripts/program_binary_v3_proof.py --self-test
	python3 scripts/program_binary_v3_execution_proof.py --self-test
	python3 scripts/program_binary_v3_integer_text_proof.py --self-test
	python3 scripts/program_binary_v3_text_bytes_proof.py --self-test
	python3 scripts/program_binary_v3_immutable_arrays_proof.py --self-test
	python3 scripts/program_binary_v3_text_array_append_proof.py --self-test
	python3 scripts/program_binary_v3_typed_record_fields_proof.py --self-test
	python3 scripts/program_binary_v3_byte_substring_proof.py --self-test
	python3 scripts/program_binary_v3_event_option_proof.py --self-test
	python3 scripts/program_binary_v3_text_from_byte_proof.py --self-test
	python3 scripts/program_binary_v3_sse_process_line_proof.py --self-test
	python3 scripts/program_binary_v3_sse_feed_proof.py --self-test
	python3 scripts/program_binary_v3_sse_batch_helpers_proof.py --self-test
	python3 scripts/program_binary_v3_accept_stream_conditions_proof.py --self-test
	python3 scripts/program_binary_v3_chat_event_arrays_proof.py --self-test
	python3 scripts/program_binary_v3_chat_packet_results_proof.py --self-test
	python3 scripts/program_binary_v3_nildata_request_proof.py --self-test
	python3 scripts/program_binary_v3_chat_json_decoder_proof.py --self-test
	python3 scripts/program_binary_v3_genuine_json_sse_proof.py --self-test
	python3 scripts/program_binary_v3_monotonic_clock_proof.py --self-test
	python3 scripts/program_typed_faults_proof.py --self-test
	python3 scripts/program_owned_memory_proof.py --self-test
	python3 scripts/program_parallel_time_proof.py --self-test
	python3 scripts/program_fault_ownership_proof.py --self-test
	python3 scripts/program_context_interop_proof.py --self-test
	python3 scripts/program_bundled_contracts_proof.py --self-test
	python3 scripts/program_bundled_stdlib_map_proof.py --self-test
	python3 scripts/program_bundled_byte_access_proof.py --self-test
	python3 scripts/program_bundled_extensions_proof.py --self-test
	python3 scripts/program_bundled_guide_constructs_proof.py --self-test
	python3 scripts/program_telemetry_relay_proof.py --self-test
	python3 scripts/program_bundled_file_time_proof.py --self-test
	python3 scripts/program_bundled_entropy_proof.py --self-test
	cargo test --package anomalous-document-protocol
	cargo test --package anomalous-document-protocol --features remote_workspace
	cargo test --package anomalous-elf-adapter
	cargo test --package anomalous-elf-adapter --features linux_image
	cargo test --package anomalous-elf-adapter --features android_image
	cargo test --package anomalous-veil-protocol
	cargo test --package anomalous-veil-protocol --features linux-policy
	cargo test --package anomalous-veil-protocol --features linux-tls-policy
	cargo test --package anomalous-veil-protocol --features linux-loader-policy
	cargo test --package anomalous-veil-protocol --features read-only-files
	cargo test --package anomalous-veil-protocol --features source-read
	cargo test --package anomalous-veil-protocol --features linux-loader-policy,read-only-files,source-mapping
	cargo test --package anomalous-desktop-renderer
	cargo test --package anomalous-desktop-renderer --features scene_conformance
	cargo test --package anomalous-desktop-renderer --features transport
	cargo test --package anomalous-desktop-scene
	cargo test --package anomalous-desktop-service
	cargo test --package anomalous-desktop-recovery
	cargo test --package anomalous-desktop-theme
	cargo run --package anomalous-desktop-theme --example export_assets --target x86_64-unknown-linux-gnu -- --check
	cargo test --package anomalous-desktop-workspace
	cargo test --package anomalous-desktop-workspace --features native_editor_bridge
	cargo test --package anomalous-desktop-workspace --features native_editor_remote
	cargo test --package anomalous-window-surface
	cargo test --package anomalous-desktop-compositor
	cargo test --package anomalous-desktop-compositor --features native_editor_bridge
	cargo test --package anomalous-desktop-compositor --features native_editor_remote
	cargo check --package anomalous-desktop-workspace --package anomalous-desktop-compositor --features anomalous-desktop-workspace/native_editor_bridge
	cargo test --package anomalous-workspace-service --lib
	cargo test --package anomalous-workspace-service --lib --features native_remote
	mkdir -p target
	rustc --edition 2024 --test -D warnings vessels/anomalous-workspace-service/src/mailbox_copy.rs -o target/workspace-mailbox-copy-tests
	target/workspace-mailbox-copy-tests
	cargo test --package anomalous-desktop-transport
	cargo test --package anomalous-desktop-transport --features service_adapter
	cargo test --package anomalous-session
	cargo test --package anomalous-session-router
	cargo test --package kernel --lib
	cargo test --package kernel --lib --features circle_test
	cargo test --package kernel --lib --features control_test
	cargo test --package kernel --lib --features rite_test
	cargo test --package kernel --lib --features scheduler_test
	cargo test --package kernel --lib --features dispatcher_test
	cargo test --package kernel --lib --features native_application_test
	cargo test --package kernel --lib --features native_runtime_test
	cargo test --package kernel --lib --features native_durable_test
	cargo test --package kernel --lib --features native_durable_failure_test
	cargo test --package kernel --lib --features native_repeated_editor_test
	cargo test --package kernel --lib --features native_interactive_editor_test
	cargo test --package kernel --lib --features native_document_test
	cargo test --package kernel --lib --features elf_document_test
	cargo test --package kernel --lib --features native_relaunch_test
	cargo test --package kernel --lib --features elf_relaunch_test
	cargo test --package kernel --lib --features elf_application_test
	cargo test --package kernel --lib --features linux_application_test
	cargo test --package kernel --lib --features linux_tls_test
	cargo test --package kernel --lib --features linux_loader_entry_test
	cargo test --package kernel --lib --features linux_loader_echo_test
	cargo test --package kernel --lib --features linux_loader_cat_test
	cargo test --package kernel --lib --features android_linker_test
	cargo test --package kernel --lib --features linux_loader_entry_test,workspace_dev
	cargo test --package kernel --lib --features linux_loader_entry_test,linux_tls_test,shared_veil_test
	cargo test --package kernel --lib --features linux_loader_entry_test,application_profile_test
	cargo test --package kernel --lib --features linux_loader_entry_test,native_editor_workspace_test
	cargo test --package kernel --lib --features source_mapping_execute_test
	cargo test --package kernel --lib --features source_mapping_write_test
	cargo test --package kernel --lib --features source_mapping_zero_test
	cargo test --package kernel --lib --features source_mapping_execute_test,workspace_dev,linux_tls_test,shared_veil_test,application_profile_test,native_editor_workspace_test
	cargo test --package kernel --lib --features source_mapping_execute_test,fault_test
	cargo test --package kernel --lib --features linux_tls_test,workspace_dev
	cargo test --package kernel --lib --features linux_tls_test,shared_veil_test
	cargo test --package kernel --lib --features linux_tls_test,application_profile_test
	cargo test --package kernel --lib --features linux_tls_test,native_editor_workspace_test
	cargo test --package kernel --lib --features shared_veil_test
	cargo test --package kernel --lib --features veil_application_test
	cargo test --package kernel --lib --features ny_object_test
	cargo test --package kernel --lib --features application_profile_test
	cargo test --package kernel --lib --features mixed_workspace_test
	cargo test --package kernel --lib --features native_editor_workspace_test
	cargo test --package kernel --lib --features owned_dispatcher_test
	cargo test --package kernel --lib --features owned_multi_region_test
	cargo test --package kernel --lib --features owned_source_test
	cargo test --package kernel --lib --features owned_source_test,workspace_dev
	cargo test --package kernel --lib --features owned_source_test,application_profile_test
	cargo test --package kernel --lib --features owned_tls_test
	cargo test --package kernel --lib --features owned_tls_test,workspace_dev
	cargo test --package kernel --lib --features owned_tls_test,application_profile_test
	cargo test --package kernel --lib --features owned_tls_test,owned_source_test
	cargo test --package kernel --lib --features supervision_test
	cargo test --package kernel --lib --features shell_vessel_test
	cargo test --package kernel --lib --features memory_test
	cargo test --package kernel --lib --features interrupt_test
	cargo test --package kernel --lib --features input_wait_test
	cargo test --package kernel --lib --features display_vessel_test
	cargo test --package kernel --lib --features supervised_renderer_test
	cargo test --package kernel --lib --features semantic_surface_transport_test
	cargo test --package kernel --lib --features semantic_surface_presentation_test
	cargo test --package kernel --lib --features desktop_dev
	cargo test --package kernel --lib --features workspace_dev
	cargo test --package kernel --lib --features owned_workspace_test
	cargo test --package kernel --lib --features owned_workspace_cpu_test
	cargo test --package kernel --lib --features native_setup_state_test program_setup_state::tests
	cargo test --package kernel --lib --features native_renderer_desktop_test
	cargo test --package kernel --lib --features native_renderer_sidebar_test
	cargo test --package kernel --lib --features native_renderer_conversation_test
	cargo test --package kernel --lib --features native_renderer_persistence_test
	cargo test --package kernel --lib --features native_renderer_baseline_test
	cargo test --package kernel --lib --all-features
	cargo test --package xtask
	cargo xtask supervised-renderer-inspect
	cargo xtask supervised-renderer-all-features-link
	cargo xtask semantic-surface-transport-inspect
	cargo xtask semantic-surface-transport-all-features-link
	cargo xtask semantic-presentation-inspect
	cargo xtask semantic-presentation-all-features-link
	cargo xtask normal-exclusion
	cargo xtask workspace-image
	cargo xtask owned-workspace-cpu-inspect
	cargo xtask dispatcher-image
	cargo xtask owned-dispatcher-image
	cargo xtask application-profile-image
	cargo xtask mixed-workspace-build
	cargo xtask native-editor-workspace-build
	cargo xtask native-application-image
	cargo xtask build-native-runtime
	cargo xtask native-durable-failure-build
	cargo xtask native-repeated-build
	cargo xtask native-interactive-build
	cargo xtask build-native-document
	cargo xtask build-elf-document
	cargo xtask build-native-relaunch
	cargo xtask build-elf-relaunch
	cargo xtask elf-application-image
	cargo xtask build-linux-application
	cargo xtask build-shared-veil
	cargo xtask build-linux-tls
	cargo xtask build-linux-loader-entry
	cargo xtask build-linux-loader-echo
	cargo xtask build-linux-loader-cat
	cargo xtask source-mapping-execute-image
	cargo xtask source-mapping-write-image
	cargo xtask source-mapping-zero-image
	cargo xtask build-veil-application
	cargo clippy --package anomalous-abi --all-targets -- -D warnings
	cargo clippy --package anomalous-editor-contract --all-targets -- -D warnings
	cargo clippy --package anomalous-editor-contract --all-targets --features remote_editor -- -D warnings
	cargo clippy --package anomalous-editor-contract --target x86_64-unknown-none --features remote_editor -- -D warnings
	cargo clippy --package anomalous-native-runtime --all-targets -- -D warnings
	cargo clippy --package anomalous-native-runtime --features native_renderer_desktop --all-targets -- -D warnings
	cargo clippy --package anomalous-native-runtime --features native_renderer_sidebar --all-targets -- -D warnings
	cargo clippy --package anomalous-native-runtime --features native_renderer_conversation --all-targets -- -D warnings
	cargo clippy --package anomalous-native-runtime --features native_renderer_persistence --all-targets -- -D warnings
	cargo clippy --package anomalous-native-runtime --features native_renderer_baseline --all-targets -- -D warnings
	cargo clippy --package anomalous-program-manifest --all-targets --all-features -- -D warnings
	cargo clippy --package anomalous-program-flow --all-targets -- -D warnings
	cargo clippy --package anomalous-program-flow --all-targets --features host_conformance -- -D warnings
	cargo clippy --package anomalous-program-flow --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-program-executor --all-targets -- -D warnings
	cargo clippy --package anomalous-program-executor --all-targets --features host_conformance -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_setup_completion -- -D warnings
	cargo clippy --package anomalous-program-manifest --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-document-protocol --all-targets -- -D warnings
	cargo clippy --package anomalous-document-protocol --all-targets --features remote_workspace -- -D warnings
	cargo clippy --package anomalous-elf-adapter --all-targets -- -D warnings
	cargo clippy --package anomalous-elf-adapter --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-elf-adapter --all-targets --features linux_image -- -D warnings
	cargo clippy --package anomalous-elf-adapter --target x86_64-unknown-none --features linux_image -- -D warnings
	cargo clippy --package anomalous-elf-adapter --all-targets --features android_image -- -D warnings
	cargo clippy --package anomalous-elf-adapter --target x86_64-unknown-none --features android_image -- -D warnings
	ANOMALOUS_ELF_DEPLOYMENT="$(CURDIR)/build/elf-application/deployment.elf" cargo clippy --package anomalous-elf-loader --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-runtime-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-program-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_execution -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_execution_test -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_setup -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_setup_test -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_setup_state -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_setup_state_test -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_setup_completion -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_setup_completion_test -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_setup_bridge -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_setup_bridge_test -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_preferences -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_desktop -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_sidebar -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_conversation -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_persistence -- -D warnings
	cargo clippy --package anomalous-native-manifest-loader --target x86_64-unknown-none --features native_renderer_baseline -- -D warnings
	cargo clippy --package anomalous-program-flow --target x86_64-unknown-none --features native_desktop_preferences -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_desktop_preferences -- -D warnings
	cargo clippy --package desktop-preferences-probe --target x86_64-unknown-none --features probe -- -D warnings
	cargo clippy --package anomalous-program-flow --target x86_64-unknown-none --features native_sidebar_preferences -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_sidebar_preferences -- -D warnings
	cargo clippy --package desktop-preferences-probe --target x86_64-unknown-none --features sidebar-probe -- -D warnings
	cargo clippy --package anomalous-program-flow --target x86_64-unknown-none --features native_conversation_preferences -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_conversation_preferences -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_renderer_persistence -- -D warnings
	cargo clippy --package anomalous-program-executor --target x86_64-unknown-none --features native_renderer_baseline -- -D warnings
	cargo clippy --package desktop-preferences-probe --target x86_64-unknown-none --features conversation-probe -- -D warnings
	cargo clippy --package desktop-preferences-probe --target x86_64-unknown-none --features conversation-shared-probe -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_preferences_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_desktop_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_sidebar_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_conversation_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_persistence_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_renderer_baseline_test -- -D warnings
	cargo clippy --package anomalous-native-document-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-relaunch-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none --features failure_proof -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none --features repeated_proof -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none --features interactive_proof -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none --features remote_workspace_proof -- -D warnings
	cargo clippy -Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem --package kernel --features native_interactive_editor_test --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-native-durable-client --target x86_64-unknown-none --all-features -- -D warnings
	cargo clippy --package anomalous-linux-client --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none --features tls -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none --features loader-entry -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none --features loader-echo -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none --features loader-cat -- -D warnings
	cargo clippy --package anomalous-linux-veil --target x86_64-unknown-none --features android-linker -- -D warnings
	cargo clippy --package anomalous-linux-client --target x86_64-unknown-none --features tls -- -D warnings
	cargo clippy --package anomalous-veil-protocol --all-targets --all-features -- -D warnings
	cargo clippy --package anomalous-veil-protocol --target x86_64-unknown-none --features linux-policy -- -D warnings
	cargo clippy --package anomalous-veil-protocol --target x86_64-unknown-none --features linux-tls-policy -- -D warnings
	cargo clippy --package anomalous-veil-protocol --target x86_64-unknown-none --features read-only-files -- -D warnings
	cargo clippy --package anomalous-veil-protocol --target x86_64-unknown-none --features source-read -- -D warnings
	cargo clippy --package anomalous-desktop-theme --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-theme --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --all-targets --features native_editor_bridge -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --target x86_64-unknown-none --features native_editor_bridge -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --all-targets --features native_editor_remote -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --target x86_64-unknown-none --features native_editor_remote -- -D warnings
	cargo clippy --package anomalous-window-surface --all-targets -- -D warnings
	cargo clippy --package anomalous-window-surface --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --all-targets --features native_editor_bridge -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --target x86_64-unknown-none --features native_editor_bridge -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --all-targets --features native_editor_remote -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --target x86_64-unknown-none --features native_editor_remote -- -D warnings
	cargo clippy --package anomalous-workspace-service --lib -- -D warnings
	cargo clippy --package anomalous-workspace-service --lib --features native_remote -- -D warnings
	cargo clippy --package anomalous-desktop-workspace --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-desktop-compositor --target x86_64-unknown-none -- -D warnings
	cargo clippy -Zjson-target-spec -Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem --release --package anomalous-workspace-service --target targets/x86_64-anomalous-workspace.json --locked --no-default-features -- -D warnings
	cargo clippy -Zjson-target-spec -Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem --release --package anomalous-workspace-service --target targets/x86_64-anomalous-workspace.json --locked --no-default-features --features owned_cpu_probe -- -D warnings
	cargo clippy -Zjson-target-spec -Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem --release --package anomalous-workspace-service --target targets/x86_64-anomalous-workspace.json --locked --no-default-features --features native_remote -- -D warnings
	cargo clippy --package anomalous-desktop-renderer --all-targets --all-features -- -D warnings
	cargo clippy --package anomalous-desktop-scene --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-service --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-recovery --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-recovery --target x86_64-unknown-none -- -D warnings
	cargo clippy --package anomalous-desktop-transport --all-targets --all-features -- -D warnings
	cargo clippy --package anomalous-session --all-targets -- -D warnings
	cargo clippy --package anomalous-session-router --all-targets -- -D warnings
	cargo clippy \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--package kernel \
		--all-features \
		--target x86_64-unknown-none \
		-- -D warnings
	cargo clippy \
		-Zjson-target-spec \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--release \
		--package anomalous-semantic-surface-source \
		--target targets/x86_64-anomalous-semantic-surface.json \
		--locked \
		--no-default-features \
		-- -D warnings
	cargo clippy \
		-Zjson-target-spec \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--release \
		--package anomalous-semantic-surface-consumer \
		--target targets/x86_64-anomalous-semantic-surface.json \
		--locked \
		--no-default-features \
		-- -D warnings
	cargo clippy \
		-Zjson-target-spec \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--release \
		--package anomalous-semantic-surface-renderer \
		--target targets/x86_64-anomalous-semantic-surface.json \
		--locked \
		--no-default-features \
		-- -D warnings
	cargo clippy \
		-Zjson-target-spec \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--release \
		--package anomalous-supervised-renderer \
		--target targets/x86_64-anomalous-renderer.json \
		--locked \
		--no-default-features \
		-- -D warnings
	cargo clippy --package xtask --all-targets -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features desktop_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_workspace_cpu_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_workspace_cpu_test,owned_dispatcher_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_workspace_test,owned_dispatcher_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features dispatcher_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features dispatcher_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_application_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_runtime_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_runtime_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_program_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_program_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_failure_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_repeated_editor_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_failure_test,native_repeated_editor_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_repeated_editor_test,native_relaunch_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_failure_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_failure_test,native_relaunch_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_failure_test,elf_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_test,native_relaunch_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_durable_test,elf_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_document_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_document_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_document_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_document_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_relaunch_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_relaunch_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_relaunch_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_relaunch_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features elf_application_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_application_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_tls_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_entry_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_echo_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_cat_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features android_linker_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_entry_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_entry_test,linux_tls_test,shared_veil_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_entry_test,application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_loader_entry_test,native_editor_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features source_mapping_execute_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features source_mapping_write_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features source_mapping_zero_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features source_mapping_execute_test,workspace_dev,linux_tls_test,shared_veil_test,application_profile_test,native_editor_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features source_mapping_execute_test,fault_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_tls_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_tls_test,shared_veil_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_tls_test,application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features linux_tls_test,native_editor_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features shared_veil_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features shared_veil_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features veil_application_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features veil_application_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features ny_object_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features ny_object_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features mixed_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features native_editor_workspace_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features mixed_workspace_test,ny_object_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features application_profile_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_dispatcher_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_multi_region_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_multi_region_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_multi_region_test,application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_source_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_source_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_source_test,application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_tls_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_tls_test,workspace_dev -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_tls_test,application_profile_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_tls_test,owned_source_test -- -D warnings
	cargo clippy --package kernel --target x86_64-unknown-none --features owned_dispatcher_test,workspace_dev -- -D warnings
	bash -n scripts/run-virtualbox.sh
	python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
	python3 -B -m unittest discover -s scripts -p test_virtualbox_proof.py
	$(MAKE) oculus-all-smoke

clean:
	cargo clean
	rm -f build/*.bin build/*.debug build/*.elf build/*.img build/*.log
	rm -f build/*.o build/*.png build/*.ppm

.PHONY: native-durable-build native-durable-smoke native-durable-failure-build native-durable-failure-smoke
native-durable-build:
	cargo xtask native-durable-build
native-durable-smoke:
	cargo xtask native-durable-smoke
native-durable-failure-build:
	cargo xtask native-durable-failure-build
native-durable-failure-smoke:
	cargo xtask native-durable-failure-smoke

.PHONY: native-repeated-build native-repeated-smoke
native-repeated-build:
	cargo xtask native-repeated-build
native-repeated-smoke:
	cargo xtask native-repeated-smoke

.PHONY: native-interactive-build native-interactive-smoke
native-interactive-build:
	cargo xtask native-interactive-build
native-interactive-smoke:
	cargo xtask native-interactive-smoke

.PHONY: mixed-workspace-build mixed-workspace-smoke
mixed-workspace-build:
	cargo xtask mixed-workspace-build
mixed-workspace-smoke:
	cargo xtask mixed-workspace-smoke

.PHONY: native-editor-workspace-build native-editor-workspace-smoke
native-editor-workspace-build:
	cargo xtask native-editor-workspace-build
native-editor-workspace-smoke:
	cargo xtask native-editor-workspace-smoke

.PHONY: ny-vessel-inspect
ny-vessel-inspect:
	cargo xtask ny-vessel-inspect

.PHONY: ny-vessel-image ny-vessel-smoke
ny-vessel-image:
	cargo xtask ny-vessel-image

ny-vessel-smoke:
	cargo xtask ny-vessel-smoke
