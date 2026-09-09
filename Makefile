.PHONY: check clean fault-smoke image run shell-smoke smoke virtualbox

image:
	cargo xtask image

run:
	cargo xtask qemu

smoke:
	cargo xtask smoke

fault-smoke:
	cargo xtask fault-smoke

shell-smoke:
	cargo xtask shell-smoke

virtualbox: image
	./scripts/run-virtualbox.sh

check:
	cargo fmt --all -- --check
	cargo test --package anomalous-abi
	cargo test --package kernel --lib
	cargo test --package xtask
	cargo clippy --package anomalous-abi --all-targets -- -D warnings
	cargo clippy \
		-Z build-std=core,compiler_builtins \
		-Z build-std-features=compiler-builtins-mem \
		--package kernel \
		--all-features \
		--target x86_64-unknown-none \
		-- -D warnings
	cargo clippy --package xtask --all-targets -- -D warnings
	bash -n scripts/run-virtualbox.sh

clean:
	cargo clean
	rm -f build/*.bin build/*.debug build/*.elf build/*.img build/*.log
	rm -f build/*.o build/*.png build/*.ppm
