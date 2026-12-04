Notes about the Anomalous project (exec-anomalous):

## Project Overview
Anomalous is pre-alpha operating-system research. It builds a modular boot loader (Threshold), a kernel, and various crates for ELF parsing, semantic control/policy, and virtualization.

## Key Components

### 1. ELF Adapter (`crates/anomalous-elf-adapter`)
- **`lib.rs`**: ANEL v1 profile parser (`parse`/`parse_for`) — accepts simple 2-segment ELFs with fixed geometry (RX 8 pages, RW 2 pages, max 65536 bytes). Entry at 0x400000, RW at 0x800000.
- **`linux_image.rs`** (behind `linux_image` feature): Full Linux ELF64 parser — handles PT_LOAD, PT_INTERP, PT_DYNAMIC, PT_TLS, PT_GNU_STACK, PT_GNU_RELRO, PT_GNU_EH_FRAME, PT_GNU_PROPERTY, PT_PHDR, PT_NOTE, PT_TLS. Produces load plans with segment metadata.
- **`linux_startup.rs`** (behind `linux_image` feature): Initial stack builder — constructs argc/argv/envp/auxv/random stack layouts for loaded programs.
- Tests: 36 tests pass, including 4 new tests that parse real-world ELF binaries (/bin/echo PIE, /bin/true PIE with plan, /usr/bin/gh static, /usr/lib/7zip/7za).

### 2. Eidolon Codec (`eidolon/`)
- **`reference/codec.py`**: Python reference implementation of the Eidolon draft-1 video codec. Uses tile-based encoding with modes: pixel_rle, raw, solid, unchanged, xor_rle.
- **`reference/cli.py`**: CLI tool with encode/decode/inspect subcommands, atomic writes, PPM I/O.
- **`tests/ny/`**: Ny-language implementation of the codec (compiled to NIL).
- **`tests/test_ny_codec.py`**: Conformance tests — 61 tests verifying Ny-compiled codec matches Python reference oracle (text NIL, binary NIL, LLVM JIT, LLVM AOT).
- All tests pass: `cargo test -p anomalous-elf-adapter --features linux_image` (36/36), `check-ny` (61/61).

## Build Commands
- `cargo build` from repo root
- `cargo test -p anomalous-elf-adapter --features linux_image`
- `make check`, `make smoke`, and various `*-smoke` targets
- Eidolon: `cd eidolon && python3 -m reference.cli encode/decode/inspect`
- Eidolon Ny tests: `make check-ny` or `cd eidolon && NY_COMPILER=... NY_INTERPRETER=... python3 -m pytest tests/test_ny_codec.py`

## Key Decisions
- Threshold is the boot loader (no GRUB)
- Rust is primary; assembly/unsafe Rust stays narrow
- snake_case for all identifiers including types/constants
- K&R brace placement, 4-space indentation
- ANEL v1 profile is fixed and unchanged — widening it would re-measure all admitted images

## Test Results (as of latest)
- ELF Adapter: 36/36 tests pass (`cargo test -p anomalous-elf-adapter --features linux_image`)
  - 4 new tests parse real-world ELFs: /bin/echo (PIE), /bin/true (PIE+plan), /usr/bin/gh (static), /usr/lib/7zip/7za
- Eidolon Codec: All tests pass across 4 test files
  - test_ny_codec.py: 10 tests (Ny codec conformance vs Python oracle: text/binary NIL, JIT, AOT)
  - test_ny_native_cli.py: 4 tests (full CLI toolchain: encode/decode/inspect with resource contracts)
  - test_codec.py: 37 tests + 26 subtests (Python reference codec)
  - 10 skipped (require hardware-specific or additional tooling)
- make check: 395 passed, 1 flaky (desktop_dev concurrency test, passes on re-run)
- All 16 AGENTS.md smoke/exclusion targets: PASS
- Note: /usr/bin/gh is statically linked (no PT_INTERP); /bin/echo, /bin/true, 7za are dynamically-linked PIEs
