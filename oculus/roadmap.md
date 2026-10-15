# Oculus roadmap

Oculus is the planned desktop system for Anomalous: the session shell, window
manager, compositor, workspace model, input routing and appearance layer. It
replaces the current bounded Rust desktop/compositor reference with a real
system written in **Matrix**, the second surface language over the NIL runtime
shipped by the Ny project (`exec-lang-ny/matrix`).

This file tracks the work as small, reviewable units. Each unit names its
deliverable, its evidence, and its status. Update the status line as units land.

Legend: `TODO` not started, `WIP` in progress, `DONE` landed with evidence,
`BLOCKED` waiting on another unit or an open decision.

---

## Unit 0 — Shared Matrix-capable Anomalous Ny runtime

**Goal.** Anomalous keeps one project-wide, Matrix-capable Ny SDK under
`runtime/` instead of per-sub-project symlinked SDKs. Every sub-project
(`eidolon`, `oculus`, and future ones) consumes `runtime/` directly.

**Why.** Matrix is a compiler front end inside `nycompiler`, selected by the
`.matrix`/`.mat` extension. The old `eidolon/sdk` generation predates the Matrix
front end and rejects `.matrix` sources. A single shared runtime removes the
per-project SDK pin and lets Oculus compile immediately.

**Design.**

- `scripts/refresh-ny-runtime.sh` builds and validates a complete Ny SDK from the
  sibling Ny checkout, then copies the resolved generation into a real
  `runtime/` directory (no symlink indirection for consumers).
- Private state lives under `.runtime/`: the immutable generation store and the
  builder's managed activation symlink. The Ny CMake build is reused
  incrementally from the sibling checkout's own `build/` directory.
- Both `runtime/` and `.runtime/` are generated and Git-ignored.
- `eidolon/` is repointed from `sdk/` to `../runtime/`; the `eidolon/sdk` symlink
  and `eidolon/tools/refresh_ny_sdk.sh` are retired.
- The opt-in Ny object proof (`tools/xtask/src/ny_object_artifact.rs`) is
  repointed to `runtime/` and re-pinned to the new generation.

**Tasks.**

- [x] T0.1 Add `scripts/refresh-ny-runtime.sh`.
- [x] T0.2 Build a development runtime from the current Ny source
      (`NY_ALLOW_DIRTY_SOURCE=ON`) and copy it into `runtime/`. Generation
      `c5416212…` from Ny revision `2a45b0bb…`; 380/380 Ny tests passed first.
- [x] T0.3 Verify Matrix through `runtime/`: `oculus/src/hello.mat` compiles with
      `runtime/nycompiler` and prints its banner under `runtime/nyinterpreter`.
- [x] T0.4 Repoint `eidolon` (Makefile, tests, docs) from `sdk/` to `../runtime/`;
      retire the old script/symlink. `make -C eidolon check-ny` passes 26/26.
- [x] T0.5 Update `.gitignore`, root `README.md`, and ADR 0016's project-wide
      SDK contract.
- [x] T0.6 Repoint and re-pin the Ny object proof against `runtime/`. The host
      object/link/inspection profile and the proof image reproduce, and the TCG
      Intel-baseline boot passes at 96 MiB and 320 MiB. The actual-host KVM run
      and full regression matrix are a separate, expensive re-qualification.
- [x] T0.7 Record the change in `notebook/Development/`.

**Evidence.** `make -C eidolon check-ny` passes against `runtime/` (26/26); a
Matrix "hello" compiles under `runtime/nycompiler` and runs under
`runtime/nyinterpreter`; `cargo xtask ny-object-inspect` and `ny-object-image`
reproduce the pinned scalar object profile.

**Open follow-ups.**
- The runtime is a **development** SDK (dirty Ny source, `development`
  qualification). A tested, clean, release-qualified runtime is still needed
  before any release claim.
- Re-qualifying the Ny object kernel matrix (TCG + KVM, 96 MiB and 320 MiB) is
  expensive; record its result and, if it diverges, treat the pin as
  provisional.

**Status.** DONE

---

## Unit 1 — Oculus hello and project skeleton

**Goal.** A first Matrix program under `oculus/` that establishes the project
shape: a book per concern, a Makefile that drives the shared runtime, and a
runnable smoke target.

**Tasks.**

- [x] T1.1 Scaffold `oculus/` layout (books, Makefile, README).
- [x] T1.2 `oculus.hello` — smallest runnable Oculus page (`src/hello.mat`).
- [x] T1.3 `make oculus-smoke` compiles + runs the hello page through `runtime/`.
- [x] T1.4 Document the build/run contract in `oculus/README.md`.

**Status.** DONE

---

## Unit 2 — Oculus semantic model (host-side, no kernel)

**Goal.** Model the desktop's semantic surface in Matrix before any privileged
integration: window identity, geometry, focus, workspaces, panels, and a
canonical scene representation that can be diffed and inspected.

**Status.** TODO

---

## Unit 3 — Session and window management

**Goal.** The window manager core: create/focus/raise/minimize/maximize/close,
workspace assignment, and an ordered, deterministic scene the compositor
consumes.

**Status.** TODO

---

## Unit 4 — Compositor

**Goal.** Compose the scene into a framebuffer: z-order, clipping, output
routing, and damage tracking. Reuse the existing desktop/renderer contracts as
the behavioral reference and the conformance oracle.

**Status.** TODO

---

## Unit 5 — Input routing

**Goal.** Keyboard, pointer and focus routing expressed in the same semantic
control model humans and machines use.

**Status.** TODO

---

## Unit 6 — Appearance / theme

**Goal.** Neumorphic appearance that also meets accessibility and nonvisual
state requirements, carried forward from the existing theme.

**Status.** TODO

---

## Unit 7 — Integration and drop-in

**Goal.** Run Oculus through the kernel/vessel path and replace the bounded Rust
desktop reference at the agreed integration point.

**Status.** TODO

---

## Open questions

- Which existing `anomalous-desktop-*` contracts become the Oculus conformance
  oracle, and which are retired?
- Does Oculus ship as a single Matrix book or many books with an orchestration
  book?
- What is the first observable surface: a semantic scene diff, a rendered
  frame, or a host-side session transcript?
- Does the shared `runtime/` need a committed record of its generation digest,
  or is the ignored generation store sufficient provenance?
