.PHONY: check circle-smoke clean control-smoke display-demo display-vessel-smoke fault-smoke image input-wait-smoke interrupt-smoke memory-smoke normal-exclusion rite-smoke run scheduler-smoke semantic-presentation-all-features-link semantic-presentation-inspect semantic-presentation-smoke semantic-surface-transport-all-features-link semantic-surface-transport-inspect semantic-surface-transport-smoke shell-smoke shell-vessel-smoke smoke supervised-renderer-all-features-link supervised-renderer-demo supervised-renderer-inspect supervised-renderer-smoke supervision-smoke virtualbox

image:
	cargo xtask image

run:
	cargo xtask qemu

smoke:
	cargo xtask smoke

fault-smoke:
	cargo xtask fault-smoke

circle-smoke:
	cargo xtask circle-smoke

control-smoke:
	cargo xtask control-smoke

rite-smoke:
	cargo xtask rite-smoke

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

check:
	cargo fmt --all -- --check
	cargo test --package anomalous-abi
	cargo test --package anomalous-desktop-renderer
	cargo test --package anomalous-desktop-renderer --features scene_conformance
	cargo test --package anomalous-desktop-renderer --features transport
	cargo test --package anomalous-desktop-scene
	cargo test --package anomalous-desktop-service
	cargo test --package anomalous-desktop-transport
	cargo test --package anomalous-desktop-transport --features service_adapter
	cargo test --package anomalous-session
	cargo test --package anomalous-session-router
	cargo test --package kernel --lib
	cargo test --package kernel --lib --features circle_test
	cargo test --package kernel --lib --features control_test
	cargo test --package kernel --lib --features rite_test
	cargo test --package kernel --lib --features scheduler_test
	cargo test --package kernel --lib --features supervision_test
	cargo test --package kernel --lib --features shell_vessel_test
	cargo test --package kernel --lib --features memory_test
	cargo test --package kernel --lib --features interrupt_test
	cargo test --package kernel --lib --features input_wait_test
	cargo test --package kernel --lib --features display_vessel_test
	cargo test --package kernel --lib --features supervised_renderer_test
	cargo test --package kernel --lib --features semantic_surface_transport_test
	cargo test --package kernel --lib --features semantic_surface_presentation_test
	cargo test --package xtask
	cargo xtask supervised-renderer-inspect
	cargo xtask supervised-renderer-all-features-link
	cargo xtask semantic-surface-transport-inspect
	cargo xtask semantic-surface-transport-all-features-link
	cargo xtask semantic-presentation-inspect
	cargo xtask semantic-presentation-all-features-link
	cargo xtask normal-exclusion
	cargo clippy --package anomalous-abi --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-renderer --all-targets --all-features -- -D warnings
	cargo clippy --package anomalous-desktop-scene --all-targets -- -D warnings
	cargo clippy --package anomalous-desktop-service --all-targets -- -D warnings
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
	bash -n scripts/run-virtualbox.sh

clean:
	cargo clean
	rm -f build/*.bin build/*.debug build/*.elf build/*.img build/*.log
	rm -f build/*.o build/*.png build/*.ppm
