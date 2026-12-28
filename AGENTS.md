# Repository guidance for coding agents

Anomalous is pre-alpha operating-system research for people and machines. Read
`VISION.md`, `specs/`, accepted records in `docs/adr`, and
`notebook/Overview/Current State.md` before an architectural change.

## Non-negotiable project decisions

- Threshold is the Anomalous-owned modular boot loader. Do not introduce GRUB.
- Ny is the official language direction under ADR 0045. Existing verified Rust
  remains authoritative until qualified Ny replacements exist; ADR 0016's
  adoption gates and a separate privileged-migration ADR still apply. Assembly
  and unsafe Rust stay narrow and document invariants.
- **Above the kernel, write new code in Ny and Matrix.** The carve-out above is
  for *existing* verified Rust in privileged code, not a licence to add more.
  New services, userspace, tooling and the desktop layer start in Ny and
  Matrix; new Rust above the kernel needs a reason recorded in the change, not
  just momentum. If the language or its libraries are missing something the
  work needs, that gap is part of the work: fix it in the NIL framework or the
  Ny toolchain rather than falling back to Rust to route around it. Anything
  that could be a NIL standard-library improvement gets made as one, in the
  framework, rather than solved locally and left for the next caller to hit.
- **This repository is the kernel and the core.** The kernel, Threshold, the
  core specs and the decision records live here. **Everything that builds on
  top of the kernel gets its own repository**, pulled in as a submodule, so
  each unit is versioned and shipped on its own. When work grows a new system,
  the default is a new repository rather than a new directory here. This
  repository will itself be ported to the canon template; until then it is the
  one exception, not the pattern.
- **Use the [package and symbol hierarchy](docs/package-layout.md).** The
  microservice-inspired unit of delivery is an independently versioned
  Execute Starter Kit project with a Djinn manifest. Use
  `exec-anomalous-<area>-<project>` and pin it at `<area>/<project>`.
  All drivers use `exec-anomalous-vesper-*` and all rite packages use
  `exec-anomalous-rite-*`. Planned CI discovery and system updates depend
  on these prefixes and package versions.
- **Name from broad to specific in code too.** A prefix search should list
  related functions and symbols together, for example
  `exec_rendering_scene_actor_claude`, `exec_rendering_scene_actor_nathan`
  and the separate family `exec_rendering_audio_world_*`. The NIL
  framework carries **`exec-nilf`**, and
  splits the same way as it is pulled apart: `exec-nilf-compiler`,
  `exec-nilf-library`, `exec-nilf-assembler`. See ADR 0172 for the category
  scheme and ADR 0177 for the kit.
- **Every project has a root repository that pulls in its parts.** The root is
  what somebody clones; the parts are what get versioned and shipped. This is
  what the canon template exists for, and what the Execute toolchain — the
  Unreal-Build-style orchestrator — builds, deploys, monitors and scans. Do not
  flatten a project back into one tree to make a change easier.
- **Build the public development kit as the work happens.** A capability is not
  finished when the system can perform it; it is finished when somebody outside
  this organization can reach it. Any change to a developer-facing interface
  updates `exec-anomalous-dimension` in the same breath — the declaration, the
  record of why, and its *reach*, meaning whether it is performed with proofs
  behind it or merely declared. A change that leaves the kit behind is
  incomplete in the way a change that leaves its tests behind is incomplete.
  Done in spurts as it makes sense rather than as a gate on every commit. See
  ADR 0177.
- **A library is a dimension.** Program code *opens* a dimension to gain
  capability and *closes* it to release it; the word covers library, framework
  and SDK, static and dynamic. `grimoire` remains the repository category until
  that rename is done as its own mechanical change.
- **Anything public is a professional, enterprise-backed open-source project,
  and must read like one.** Much of this tree still reads as research notes, a
  proof of concept or something thrown together to see if it would work — which
  is what it honestly was. That is no longer what it is. When you touch a
  public repository, bring its `readme.md` and its front matter up to that
  standard: what it is, what it is for, what state it is genuinely in. Being
  professional means being accurate about pre-alpha status, never dressing it
  up — a readme that overstates readiness fails the same standard as one that
  reads like a lab notebook.
- Project-defined code identifiers use `snake_case`, including types, variants,
  constants, labels, and test names.
- Rust and C-family code use K&R brace placement and four-space indentation.
- Occult terms use exactly the meanings in `docs/nomenclature.md`.
- Human and machine clients use the same semantic control and policy model.
- Neumorphic visual work must also meet accessibility and nonvisual-state needs.
- Broad compatibility, security, and performance claims require measured proof.
- Keep working observations, experiments, and open questions in `notebook/`;
  keep normative specifications and architecture in `specs/`, and accepted
  decisions in `docs/adr`.

## Version control

Commit and push small, tested checkpoints regularly. Do not accumulate multiple
completed development slices in an uncommitted working tree. Preserve unrelated
work and keep each checkpoint reviewable.

Extracted codices follow the gigarepo layout (ADR 0172): they are git
submodules under category folders such as `grimoire/`. The existing `oculus/`
and `eidolon/` paths are the [two exceptions](docs/source-units.md).
Run `./setup.sh` to fetch the exact public workspace pins before building.
Use `./setup.sh --tools --components` for the scanner, formatter, drivers,
Atoma and Cleanup. Avoid a recursive clone because it also selects private
codices. Save local work in each repository before updating a pin.
In a separate checkout for Archon,
run `git submodule update --init grimoire/matrix`.
Both `./djinn run -- archon-smoke` and
`./djinn run -- archon-check` require GNU Make and an initialized
`grimoire/matrix`. Never edit a submodule's content from the Anomalous
repository. Commit and push in the submodule first, then update the pinned
gitlink here.

## Validation

Run these [Djinn commands](docs/djinn.md) from the repository root before
handing off a code change. The full check needs the [pinned Linux inputs](readme.md#pinned-linux-regression-inputs)
and a compatible [Oculus SDK](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies).

```sh
./djinn check
./djinn run -- smoke
./djinn run -- fault-smoke
./djinn run -- circle-smoke
./djinn run -- control-smoke
./djinn run -- rite-smoke
./djinn run -- scheduler-smoke
./djinn run -- supervision-smoke
./djinn run -- shell-vessel-smoke
./djinn run -- memory-smoke
./djinn run -- interrupt-smoke
./djinn run -- input-wait-smoke
./djinn run -- shell-smoke
./djinn run -- semantic-surface-transport-smoke
./djinn run -- semantic-presentation-smoke
./djinn run -- normal-exclusion
```

Boot changes should additionally be exercised in VirtualBox when the environment
supports it. Never commit generated files from `build/` or `target/`.

`cargo build --workspace` does not build the freestanding vessels and its
failure is not a defect to fix. It builds them for the host, where the linker
is `cc` and a bare `--build-id=none` is rejected because `cc` forwards linker
arguments only through `-Wl,`. A vessel's real target is `x86_64-unknown-none`,
where `rust-lld` is invoked directly and takes the bare spelling, so the build
script is correct as written. Adding the `-Wl,` prefix to satisfy the workspace
build breaks the vessel instead, which has already happened once. Build a
vessel through its `cargo xtask` target, or with
`cargo build -p <crate> --target x86_64-unknown-none`.

`kernel` sets `[lib] test = false`, so neither `cargo check --tests` nor
`cargo check --all-targets` builds its lib test target: a green run of either
has compiled none of the `#[cfg(test)]` modules, and all of them live in the
lib. Only naming the target forces it, with `cargo test -p kernel --lib`
(`--no-run` to stop at the compile). This has twice made new host fixtures
look verified when they had never been compiled, once hiding a four-argument
call passed three arguments. A check is not coverage on this crate.

New privilege boundaries, platform abstractions, stable formats, or reversals
of accepted direction require an ADR. Make failures structured, attributable,
and recoverable; do not hide important effects in either a GUI-only or an
agent-only path.
