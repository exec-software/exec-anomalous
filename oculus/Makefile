.PHONY: check clean hello smoke scene-smoke manager-smoke compositor-smoke input-smoke appearance-smoke session-smoke lattice-smoke arrange-smoke

python ?= python3

# The shared, project-wide Anomalous Ny runtime lives at the repository root.
# Refresh it with ../scripts/refresh-ny-runtime.sh (or `make -C ../eidolon sdk`).
NY_RUNTIME_DIR ?= ../runtime
# Named nil* since the toolchain rename; the runtime directory itself is unchanged.
NY_COMPILER ?= $(NY_RUNTIME_DIR)/nilcompiler
NY_INTERPRETER ?= $(NY_RUNTIME_DIR)/nilinterpreter
NY_STDLIB ?= $(NY_RUNTIME_DIR)/nilstd
NY_SRC ?= src

hello_output := Oculus: hello from the shared Anomalous runtime

# Run one proof, and fail if it says it failed.
#
# The proofs report by printing: a check that does not hold says FAILED and the
# run carries on to report the rest, which is the right behaviour -- one
# arithmetic fault should not hide the five properties that still hold. What
# was missing is the other half. The interpreter exits zero whatever the
# program printed, so `make` saw success, and every proof here could report a
# failure while passing. That was true of all seven, and it was found by
# deliberately breaking the lattice resolver and watching the suite go green.
#
# A proof that cannot fail is not a proof. This is the only thing standing
# between these files and that.
run_proof = output=$$("$(NY_INTERPRETER)" $(1) 2>&1); printf '%s\n' "$$output"; case "$$output" in *FAILED*) printf 'oculus: %s reported a failed check\n' "$(1)" >&2; exit 1;; esac

# --- Hello page (Unit 1) ---

build/hello.nil: src/hello.mat
	@test -x "$(NY_COMPILER)" || { \
		printf 'Ny compiler not executable at %s\n' "$(NY_COMPILER)" >&2; \
		printf 'if %s exists, the tool names have drifted again; otherwise run\n' "$(NY_RUNTIME_DIR)" >&2; \
		printf 'scripts/refresh-ny-runtime.sh from the repository root\n' >&2; \
		exit 1; \
	}
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle -I "$(NY_STDLIB)" --output $@ $<

hello: build/hello.nil
	"$(NY_INTERPRETER)" build/hello.nil

smoke: build/hello.nil
	"$(NY_INTERPRETER)" build/hello.nil > /tmp/oculus-hello-out 2>&1
	@printf 'oculus hello smoke passed\n'

# --- Scene model (Unit 2) ---

build/scene-smoke.nil: src/oculus/scene/smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

scene-smoke: build/scene-smoke.nil
	@$(call run_proof,build/scene-smoke.nil)

# --- Window management (Unit 3) ---

build/manager-smoke.nil: src/oculus/scene/manager-smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

manager-smoke: build/manager-smoke.nil
	@$(call run_proof,build/manager-smoke.nil)

# --- Compositor (Unit 4) ---

build/compositor-smoke.nil: src/oculus/compositor/smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

compositor-smoke: build/compositor-smoke.nil
	@$(call run_proof,build/compositor-smoke.nil)

# --- Input routing (Unit 5) ---

build/input-smoke.nil: src/oculus/input/smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

input-smoke: build/input-smoke.nil
	@$(call run_proof,build/input-smoke.nil)

# --- Appearance / theme (Unit 6) ---

build/appearance-smoke.nil: src/oculus/appearance/smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

appearance-smoke: build/appearance-smoke.nil
	@$(call run_proof,build/appearance-smoke.nil)

# --- Integration and session (Unit 7) ---

build/session-smoke.nil: src/oculus/session/smoke.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

session-smoke: build/session-smoke.nil
	@$(call run_proof,build/session-smoke.nil)

check: smoke scene-smoke manager-smoke compositor-smoke input-smoke appearance-smoke session-smoke appearance-smoke input-smoke

clean:
	rm -rf build

# --- The lattice (ADR 0178) ---

build/lattice-smoke.nil: src/oculus/lattice/lattice-smoke.mat src/oculus/lattice/resolve.mat src/oculus/lattice/cell.mat src/oculus/lattice/fraction.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

lattice-smoke: build/lattice-smoke.nil
	@$(call run_proof,build/lattice-smoke.nil)

build/arrange-smoke.nil: src/oculus/lattice/arrange-smoke.mat src/oculus/lattice/arrange.mat src/oculus/lattice/resolve.mat src/oculus/lattice/cell.mat src/oculus/lattice/fraction.mat
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

arrange-smoke: build/arrange-smoke.nil
	@$(call run_proof,build/arrange-smoke.nil)
