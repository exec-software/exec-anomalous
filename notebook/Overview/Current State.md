# Anomalous OS — Workspace Notes

## Project at a glance
- **Anomalous**: pre-alpha operating-system research (capability-oriented hybrid microkernel).
- **Primary language**: Rust; minimal assembly and unsafe Rust (K&R braces, 4-space indent, snake_case everywhere).
- **Bootloader**: Threshold (Anomalous-owned modular bootloader). Never use GRUB.
- **Build tooling**: `cargo xtask` for building images, smoke tests, inspections. `make` targets wrap xtask commands.
- **Testing**: `make check` runs the full validation suite (fmt, unit tests, clippy, and ~80+ per-feature kernel tests). Smoke tests boot QEMU images at 96 MiB and 320 MiB RAM. VirtualBox used when AMD-V is free.
- **Key constraint**: Never commit generated files from `build/` or `target/`.

## Repository layout
- `kernel/` — the kernel (`cargo test -p kernel`); `src/arch/x86_64/` holds feature-gated profile modules.
- `crates/` — shared library crates: `anomalous-abi`, `anomalous-editor-contract`, `anomalous-native-runtime`, `anomalous-document-protocol`, `anomalous-elf-adapter`, `anomalous-veil-protocol`, `anomalous-desktop-*` (compositor, workspace, scene, theme, transport, service, recovery), `anomalous-window-surface`, `anomalous-session`, `anomalous-session-router`, `anomalous-workspace-service`.
- `vessels/` — supervised user-space vessels: `anomalous-native-program-client`, `anomalous-native-runtime-client`, `anomalous-native-document-client`, `anomalous-native-durable-client`, `anomalous-native-relaunch-client`, `anomalous-native-editor`, `anomalous-linux-client`, `anomalous-linux-veil`, `anomalous-elf-loader`, `anomalous-semantic-surface-*`, `anomalous-supervised-renderer`, `anomalous-workspace-service`, `anomalous-ny-probe`.
- `boot/` — Threshold bootloader; `boot/threshold/` is the firmware and boot stages.
- `tools/xtask/` — build orchestration: `src/` has per-feature smoke oracles (e.g., `native_program_smoke.rs`, `native_application_smoke.rs`, etc.).
- `docs/` — `nomenclature.md`, `architecture/`, `adr/`, `roadmap.md`, `threat-model.md`.
- `notebook/` — working observations, experiments, open questions, development logs.
- `targets/` — custom JSON target specs (e.g., `x86_64-anomalous-workspace.json`, `x86_64-anomalous-semantic-surface.json`, `x86_64-anomalous-renderer.json`).

## Nomenclature (occult terms, from `docs/nomenclature.md`)
- **Threshold**: the Anomalous-owned modular boot loader and its firmware frontends.
- **boot_omen**: versioned data handed from Threshold to the kernel.
- **vessel**: a supervised, restartable user-space service or daemon.
- **familiar**: a vessel that mediates a device or driver protocol.
- **circle**: an isolated protection domain containing memory and authority.
- **rite**: a discoverable, versioned operation schema.
- **invocation**: a request to perform a rite, carrying identity and trace context.
- **sigil**: an unforgeable, delegable reference to specific authority.
- **oracle**: observability vessel for structured events, traces, and crash artifacts.
- **Reliquary**: the native signed executable and package artifact format.
- **covenant_manifest**: declarative document describing desired environment state.
- **Covenant**: the package and environment transaction system.
- **veil**: an isolated foreign-platform compatibility subsystem.
- **Canticle** *(proposed)*: typed, capability-explicit command language and AST.
- **Eidolon** *(proposed)*: lossless framebuffer-trace codec and container.

## Architecture highlights (from `docs/architecture/overview.md`)
- Capability-oriented hybrid microkernel: kernel keeps only mechanisms requiring supervisor privilege (address spaces, threads/scheduling/interrupts/time, sigil validation, bounded IPC, hardware bootstrap, diagnostics). Policy lives in user-space vessels.
- Shared semantic control plane: discoverable objects and typed rites; clients submit invocations with identity/trace/rite/args/sigil. Desired sequence: discover → preview → evaluate policy → expose effects → commit → stream progress → return result → audit.
- Native filesystem (ADR 0062): userspace, stable object identity, immutable content versions, copy-on-write project transactions, checksum validation, snapshots. No runtime implemented yet.
- Native artifacts: Reliquary (versioned chunked executable/package format with provenance, signatures, sigils, resource intent).
- Compatibility tiers: source/SDK → binary ABI/syscall → API translation → isolated VM → remote execution. Linux is the initial TRI-ABI target.

## Current focus area: NIL-on-Anomalous program launch (ADRs 0092–0094)

### Context
- **ADR 0092**: Selects the NIL interpreter as the execution route for NIL/Matrix programs on Anomalous. Builds the interpreter as a native Anomalous task targeting the Anomalous ABI. Per-program AOT compilation deferred. Interpreter must be bounded (no hosted dynamic linker, no hosted allocator, no TLS, no unwinder, inspected instruction profile, fixed low-address geometry, only admitted services).
- **ADR 0093**: Defines a **semantic manifest** as a required section of an Anomalous program image: authority surface (derived from artifact, not author-declared), intent (`@ai_context`), and artifact identity. Loader enforces it. Authority is a ceiling; intersection of interpreter ceiling and edition manifest determines what runs. Over-approx acceptable, under-approx is not.
- **ADR 0094**: Maps a program arena against a named profile. Replaces the two-literal-address check (`0x804000`/`0x814000`) with a named-profile geometry validator. A program-bearing task is a **separate profile** (one task, single RX page, 64 KiB arena bounded by `minimum_arena_bytes`–`maximum_arena_bytes`), gated by `native_program_test`.

### The ANPG launch contract (current state)
- `anomalous-native-runtime` crate (`crates/anomalous-native-runtime/src/program_startup.rs`): defines `program_descriptor` — a 256-byte (`program_startup_size`) descriptor with magic `ANPG`, version `[1,0,0,1]`, arena base/length (page-aligned, 64 KiB–64 MiB range), edition handle/length, console handle, `granted_services` bitmask (`console_write`, `file_read`, `clock_read`), and 191-byte argument block (printable ASCII, NUL-separated).
- Key invariant: a handle and the grant that justifies it travel together. Console handle without grant (or vice versa) is refused. `granted_handle` is a non-constructible wrapper — holding one *is* the proof of grant; `.raw()` is the only way to extract the value.
- `encode()`/`decode()` form the wire format; decode re-checks all bounds via `try_new`. Reserved bytes must be zero.
- No interpreter exists yet: `edition_mapped: false`, `editions_executed: 0` in the proof. The descriptor's edition fields are carried end-to-end and restated, but no edition bytes are mapped.
- Console grant has no transport behind it yet: every gate operation except startup and exit is refused; a scenario granting `console_write` mints a handle with no transport.

### Feature gate wiring
- `kernel/Cargo.toml`: `native_program_test = ["native_runtime_test"]` (which pulls in `native_application_test` → `application_profile_test` → `owned_dispatcher_test` → `dispatcher_test` → `scheduler_test` → `smoke_test`).
- `native_application_runtime.rs`: profile selection uses `cfg_attr(feature = "native_program_test", path = "native_program_profile.rs")` — a wholesale profile replacement, not a widening.
- `native_program_profile.rs`: the kernel-side proof — single task, 1 code page, 64 KiB arena, two scenarios (one with console grant + args, one bare). Frame accounting: 25 data frames + 9 table frames = 34 frames, 6 leases.
- `kernel/src/arch/x86_64/owned_execution.rs`: feature gates `task_count == 1` under `native_program_test`; `application_cpu.rs` and `physical_access.rs` also have single-task under this feature.

### Vessel + xtask
- `vessels/anomalous-native-program-client/`: freestanding `no_std` task. Receives ANPG descriptor at address `0x801000`, decodes it, verifies grants, reads every arena byte (must all be zero), copies a 6-word proof record to arena offset 0 (proof_offset, proof_words=6), then exits. Uses `ud2` panic handler — an unarmed fault is a proof failure.
- `tools/xtask/src/native_program_artifact.rs`: host-side packaging and inspection of the program client. Checks exact symbols, instruction bytes, code page bounds.
- `tools/xtask/src/native_program_smoke.rs`: strict oracle — verifies the serial transcript has exactly 12 ordered JSON records, checks frame counts (25 data, 9 table, 6 leases, 1 code page), verifies `edition_mapped: false` and `console_transport: false`, and that both scenarios restate grants correctly. Also has `verify_transcript()` with 6 embedded unit tests (tested with `cargo test -p xtask`).
- `arena_profile.rs`: `program_arena_bases` and `program_profile` functions gated under `native_program_test` or `test`.

### Validation commands
- Unit tests: `cargo test -p kernel --lib --features native_program_test`
- Full check: `make check` (includes all feature combinations)
- Native program smoke: `cargo xtask smoke-native-program` (or `make native-program-smoke`)
- Native program image: `cargo xtask build-native-program`
- Native program inspect: `cargo xtask native-program-inspect`
