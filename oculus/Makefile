.PHONY: check clean hello smoke

python ?= python3

# The shared, project-wide Anomalous Ny runtime lives at the repository root.
# Refresh it with ../scripts/refresh-ny-runtime.sh (or `make -C ../eidolon sdk`).
NY_RUNTIME_DIR ?= ../runtime
NY_COMPILER ?= $(NY_RUNTIME_DIR)/nycompiler
NY_INTERPRETER ?= $(NY_RUNTIME_DIR)/nyinterpreter
NY_STDLIB ?= $(NY_RUNTIME_DIR)/nystd

hello_output := Oculus: hello from the shared Anomalous runtime

build/hello.nil: src/hello.mat
	@test -x "$(NY_COMPILER)" || { \
		printf 'shared Ny runtime missing at %s\n' "$(NY_RUNTIME_DIR)" >&2; \
		printf 'run scripts/refresh-ny-runtime.sh from the repository root\n' >&2; \
		exit 1; \
	}
	mkdir -p build
	"$(NY_COMPILER)" --no-bundle -I "$(NY_STDLIB)" --output $@ $<

hello: build/hello.nil
	"$(NY_INTERPRETER)" build/hello.nil

smoke: build/hello.nil
	@output="$$("$(NY_INTERPRETER)" build/hello.nil)"; \
	if [ "$$output" != "$(hello_output)" ]; then \
		printf 'unexpected oculus hello output: %s\n' "$$output" >&2; \
		exit 1; \
	fi; \
	printf 'oculus hello smoke passed\n'

check: smoke

clean:
	rm -rf build
