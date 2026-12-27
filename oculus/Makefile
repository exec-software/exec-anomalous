.PHONY: check clean hello smoke scene-smoke manager-smoke compositor-smoke input-smoke appearance-smoke session-smoke lattice-smoke arrange-smoke present-smoke stage-smoke pointing-smoke painting-smoke pane-smoke free-smoke move-smoke

python ?= python3

# The shared, project-wide Anomalous Ny runtime lives at the repository root.
# Refresh it with ../scripts/refresh-ny-runtime.sh (or `make -C ../eidolon sdk`).
NY_RUNTIME_DIR ?= ../runtime
# Named nil* since the toolchain rename; the runtime directory itself is unchanged.
NY_COMPILER ?= $(NY_RUNTIME_DIR)/nilcompiler
NY_INTERPRETER ?= $(NY_RUNTIME_DIR)/nilinterpreter
NY_STDLIB ?= $(NY_RUNTIME_DIR)/nilstd
NY_SRC ?= src

# Every proof depends on every book.
#
# The rules used to name only their own smoke file, so changing a book did not
# rebuild the proofs that exercise it -- and make reported success from a stale
# artifact while the book no longer compiled at all. Found by removing a field
# from damage-tracker and watching the compositor proof pass, then deleting its
# .nil by hand and watching the same proof fail to build.
#
# Coarser than it needs to be, and deliberately: this is a small layer, the
# compiler is fast, and a proof that silently tests last week's code is a worse
# cost than rebuilding six files. A rule that is right by construction beats
# one that is precise and occasionally lying.
oculus_books := $(shell find src -name '*.mat')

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
#
# Three spellings, because the six original proofs report lowercase -- "frame
# width failed" -- while the newer ones shout FAILED. Matching only the shout
# meant the guard protected three files and left the other six exactly as they
# were, which is the same fault one level up. No passing message in any of them
# contains the word, so matching all three spellings costs nothing.
define run_proof
output=$$("$(NY_INTERPRETER)" "$(1)" 2>&1) || { printf '%s\n' "$$output" >&2; exit 1; }; \
printf '%s\n' "$$output"; \
case "$$output" in ''|*FAILED*|*failed*|*Failed*) printf 'oculus: %s did not pass\n' "$(1)" >&2; exit 1;; esac
endef

# --- Hello page (Unit 1) ---

build/hello.nil: src/hello.mat $(oculus_books)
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
	@output=$$("$(NY_INTERPRETER)" "$<" 2>&1) && test "$$output" = "$(hello_output)" || \
	    { printf 'unexpected Oculus greeting: %s\n' "$$output" >&2; exit 1; }
	@printf 'oculus hello smoke passed\n'

# --- Scene model (Unit 2) ---

build/scene-smoke.nil: src/oculus/scene/smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

scene-smoke: build/scene-smoke.nil
	@$(call run_proof,build/scene-smoke.nil)

# --- Window management (Unit 3) ---

build/manager-smoke.nil: src/oculus/scene/manager-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

manager-smoke: build/manager-smoke.nil
	@$(call run_proof,build/manager-smoke.nil)

# --- Compositor (Unit 4) ---

build/compositor-smoke.nil: src/oculus/compositor/smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

compositor-smoke: build/compositor-smoke.nil
	@$(call run_proof,build/compositor-smoke.nil)

# --- Input routing (Unit 5) ---

build/input-smoke.nil: src/oculus/input/smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

input-smoke: build/input-smoke.nil
	@$(call run_proof,build/input-smoke.nil)

# --- Appearance / theme (Unit 6) ---

build/appearance-smoke.nil: src/oculus/appearance/smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

appearance-smoke: build/appearance-smoke.nil
	@$(call run_proof,build/appearance-smoke.nil)

# --- Integration and session (Unit 7) ---

build/session-smoke.nil: src/oculus/session/smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

session-smoke: build/session-smoke.nil
	@$(call run_proof,build/session-smoke.nil)

check: smoke scene-smoke manager-smoke compositor-smoke input-smoke \
    appearance-smoke session-smoke lattice-smoke arrange-smoke present-smoke \
    stage-smoke pointing-smoke painting-smoke pane-smoke free-smoke move-smoke

clean:
	rm -rf build

# --- The lattice (ADR 0178) ---

build/lattice-smoke.nil: src/oculus/lattice/lattice-smoke.mat src/oculus/lattice/resolve.mat src/oculus/lattice/cell.mat src/oculus/lattice/fraction.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

lattice-smoke: build/lattice-smoke.nil
	@$(call run_proof,build/lattice-smoke.nil)

build/arrange-smoke.nil: src/oculus/lattice/arrange-smoke.mat src/oculus/lattice/arrange.mat src/oculus/lattice/resolve.mat src/oculus/lattice/cell.mat src/oculus/lattice/fraction.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

arrange-smoke: build/arrange-smoke.nil
	@$(call run_proof,build/arrange-smoke.nil)

build/present-smoke.nil: src/oculus/lattice/present-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

present-smoke: build/present-smoke.nil
	@$(call run_proof,build/present-smoke.nil)

build/stage-smoke.nil: src/oculus/lattice/stage-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

stage-smoke: build/stage-smoke.nil
	@$(call run_proof,build/stage-smoke.nil)

build/pointing-smoke.nil: src/oculus/lattice/pointing-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

pointing-smoke: build/pointing-smoke.nil
	@$(call run_proof,build/pointing-smoke.nil)

build/painting-smoke.nil: src/oculus/lattice/painting-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

painting-smoke: build/painting-smoke.nil
	@$(call run_proof,build/painting-smoke.nil)

build/pane-smoke.nil: src/oculus/lattice/pane-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

pane-smoke: build/pane-smoke.nil
	@$(call run_proof,build/pane-smoke.nil)

build/free-smoke.nil: src/oculus/lattice/free-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

free-smoke: build/free-smoke.nil
	@$(call run_proof,build/free-smoke.nil)

build/move-smoke.nil: src/oculus/lattice/move-smoke.mat $(oculus_books)
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle \
		-I "$(NY_STDLIB)" \
		-I "$(NY_SRC)" \
		--output $@ $<

move-smoke: build/move-smoke.nil
	@$(call run_proof,build/move-smoke.nil)

# Build the real Lambda controller and the Matrix compositor in one unit.
# The development host SDK is separate from the pinned guest toolchain.
LAMBDA_DIR ?= ../../exec-lambda
NIL_SDK ?= ../.runtime/oculus-host
# Match the storage declared by Lambda's Scene, independently of its presenter.
scene_storage := $(shell sed -nE '/^pub struct Scene$$/,/^end struct$$/s/^[[:space:]]*kind:[[:space:]]*(vec|array)<i32>.*/\1/p' \
    "$(LAMBDA_DIR)/src/surface/scene.ny" 2>/dev/null)
dock_adapter := $(if $(wildcard $(LAMBDA_DIR)/src/surface/unibar_actions.ny),catalogue,legacy)
lambda_sources := $(addprefix $(LAMBDA_DIR)/src/,lattice/document.ny lattice/operation.ny \
    host/permission.ny host/surface.ny host/catalogue.ny \
    surface/layout.ny surface/scene.ny surface/chrome.ny surface/desktop.ny \
    surface/calendar.ny surface/instruments.ny surface/reactor.ny surface/launcher.ny surface/reactor_view.ny) \
    $(wildcard $(addprefix $(LAMBDA_DIR)/src/,surface/monitor.ny host/wiring.ny surface/peak.ny)) \
    $(wildcard $(addprefix $(LAMBDA_DIR)/src/,surface/unibar_actions.ny surface/unibar_glyphs.ny surface/unibar.ny)) \
    src/oculus/lambda/scene_$(scene_storage).ny src/oculus/lambda/dock_$(dock_adapter).ny \
    src/oculus/lambda/core.ny src/oculus/lambda/instruments.ny src/oculus/lambda/smoke.ny

.PHONY: lambda-smoke
lambda-smoke:
	@test -f "$(LAMBDA_DIR)/src/surface/desktop.ny" || { \
	    echo "Set LAMBDA_DIR to an exec-lambda checkout with the desktop controller" >&2; exit 1; }
	@test -x "$(NIL_SDK)/nilcompiler" || { \
	    echo "Set NIL_SDK to a host SDK supporting record arrays. See oculus/README.md" >&2; exit 1; }
	@mkdir -p build/lambda
	"$(NIL_SDK)/nilcompiler" --quiet --no-bundle -I "$(NIL_SDK)/nilstd" -I src \
	    -o build/lambda/core.nil $(lambda_sources)
	"$(NIL_SDK)/nilassembler" -o build/lambda/core.o build/lambda/core.nil
	"$(NIL_SDK)/nillinker" -o build/lambda/core.native build/lambda/core.o
	@"$(NIL_SDK)/nilinterpreter" build/lambda/core.nil > build/lambda/vm.out || { cat build/lambda/vm.out; exit 1; }
	@build/lambda/core.native > build/lambda/native.out || { cat build/lambda/native.out; exit 1; }
	@cat build/lambda/vm.out
	@diff -u build/lambda/vm.out build/lambda/native.out
	@grep -Fxq 'oculus lambda smoke passed' build/lambda/vm.out && ! grep -Fq 'FAILED' build/lambda/vm.out

.PHONY: lambda-web lambda-web-smoke
lambda-web:
	./scripts/lambda-web.sh run
lambda-web-smoke:
	./scripts/lambda-web.sh smoke

DIMENSION_DIR ?= ../../exec-anomalous-dimension
peak_adapter := $(shell ./scripts/peak-adapter.sh "$(LAMBDA_DIR)")
desk_sources := $(filter-out src/oculus/lambda/smoke.ny,$(lambda_sources)) $(peak_adapter) \
    $(addprefix $(LAMBDA_DIR)/src/,host/metrics.ny surface/access.ny surface/wiring_view.ny) \
    $(DIMENSION_DIR)/code/anomalous.desk/open.ny \
    $(addprefix src/oculus/lambda/,glyphs.ny unibar.ny history.ny stage.ny connected.ny inspection.ny canvas.ny desk_actions.ny commands.ny tooltip.ny preferences.ny uniscreen.ny)
layout_sources := $(desk_sources) src/oculus/lambda/layout_record.ny
profile_sources := $(layout_sources) $(DIMENSION_DIR)/code/anomalous.settings/open.ny src/oculus/lambda/profile.ny

.PHONY: desks-smoke layout-smoke history-smoke lambda-stage-smoke wiring-smoke profile-smoke uniscreen uniscreen-smoke
wiring-smoke: sources = $(desk_sources) src/oculus/lambda/wiring_smoke.ny
.PHONY: inspection-smoke canvas-smoke commands-smoke
commands-smoke: sources = $(desk_sources) src/oculus/lambda/commands_smoke.ny
inspection-smoke: sources = $(desk_sources) src/oculus/lambda/inspection_smoke.ny
canvas-smoke: sources = $(desk_sources) src/oculus/lambda/canvas_smoke.ny
desks-smoke: sources = $(desk_sources) src/oculus/lambda/desks_smoke.ny
layout-smoke: sources = $(layout_sources) src/oculus/lambda/layout_record_smoke.ny
lambda-stage-smoke: sources = $(desk_sources) src/oculus/lambda/lambda_stage_smoke.ny
history-smoke: sources = $(desk_sources) src/oculus/lambda/history_smoke.ny
desks-smoke layout-smoke history-smoke lambda-stage-smoke wiring-smoke inspection-smoke canvas-smoke commands-smoke:
	@mkdir -p build/$@
	"$(NIL_SDK)/nilcompiler" --quiet --no-bundle -I "$(NIL_SDK)/nilstd" -I src \
	    -o build/$@/test.nil $(sources)
	"$(NIL_SDK)/nilassembler" -o build/$@/test.o build/$@/test.nil
	"$(NIL_SDK)/nillinker" -o build/$@/test.native build/$@/test.o
	@"$(NIL_SDK)/nilinterpreter" --strict-bounds build/$@/test.nil > build/$@/vm.out || { cat build/$@/vm.out; exit 1; }
	@build/$@/test.native > build/$@/native.out || { cat build/$@/native.out; exit 1; }
	@cat build/$@/vm.out
	@diff -u build/$@/vm.out build/$@/native.out
	@grep -Fxq 'oculus $(subst -, ,$@) passed' build/$@/vm.out && ! grep -Fq 'FAILED' build/$@/vm.out

# Persistent settings use the safe VM's binary text decoder.
profile-smoke:
	@mkdir -p build/$@
	"$(NIL_SDK)/nilcompiler" --quiet --no-bundle -I "$(NIL_SDK)/nilstd" -I src \
	    -o build/$@/profile.nil $(profile_sources) src/oculus/lambda/profile_smoke.ny
	./scripts/profile-smoke.sh "$(NIL_SDK)/nilinterpreter" build/$@/profile.nil

.PHONY: wiring wiring-preview-smoke canvas canvas-preview-smoke
canvas canvas-preview-smoke:
	$(MAKE) -C "$(or $(DISPLAY_ROOT),../../exec-nil-framework-display)" build/linux-canvas.so
	./scripts/uniscreen.sh $(if $(filter canvas,$@),run,smoke) --canvas
wiring:
	./scripts/uniscreen.sh run --wiring
wiring-preview-smoke:
	./scripts/uniscreen.sh smoke --wiring

uniscreen:
	./scripts/uniscreen.sh run
uniscreen-smoke:
	./scripts/uniscreen.sh smoke
