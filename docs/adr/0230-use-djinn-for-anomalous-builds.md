# ADR 0230 — Use Djinn for Anomalous builds

- Status — Accepted
- Date — 2026-12-26
- Related decisions — [0016](0016-adopt-ny-as-anomalous-implementation-language.md), [0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md) and [0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md)

## Context

Anomalous builds a boot loader, a freestanding kernel, separately linked
vessels and host tools. The root, Oculus and Eidolon Makefiles exposed
different commands for selecting those builds. The Rust `xtask` program
already controlled image layout, boot arguments, artifact checks and serial
transcripts. Moving those decisions into a new driver would create two
places to maintain the same boot contract.

Execute Software adopted a shared project layout and the Djinn command
line. The initial import uses [the public Execute Starter Kit at
610ead39ee131492a4c01c27546c0d43852876f5](https://github.com/exec-software/exec/tree/610ead39ee131492a4c01c27546c0d43852876f5).
A contributor must be able to build the Rust image and run its host tests
before installing a separate NIL SDK.

## Decision

Ship the Matrix sources, the Linux Djinn executable and a project-specific
[manifest](../../djinn.anomalous.nildata) together. Keep the existing
kernel, vessel, crate and component directories. The root `./djinn` launcher
runs the bundled tool from the repository root.

Matrix validates the project name, schema, version and the `rust` and
`freestanding` tags. For build commands it starts a Python standard-library
[host adapter](../../.execute/djinn/code/scripts/anomalous.py) with the
checkout path and individual arguments. The adapter coordinates Cargo,
the existing Python checks, native tools, the language SDK and test
processes. This keeps host process management outside the guest. The
operating system's language and privileged-code decisions remain in force.

Keep Cargo's lockfile, the pinned nightly and `xtask`. Djinn invokes
`cargo run --locked --package xtask --` for the image and boot commands.
The workspace keeps `target/` and `build/` at their established locations
so the inspectors and boot tests consume the same files. Treat a failing
prerequisite as a failure of the entire action.

Replace the in-tree Make entry points with named Djinn targets. Use
`./djinn run -- list` to discover them. Dependencies maintained outside
this tree retain their own build systems, including the Matrix submodule
and the optional Linux display provider.

## Alternatives

- Keeping both sets of project recipes would require updating each one
  whenever the other gained a feature combination or a test.
- A single workspace-wide Cargo build would select the host linker for
  freestanding vessels and bypass the artifact checks in `xtask`.
- Compiling Djinn on every fresh clone would require a language SDK
  even for contributors working only on the Rust kernel.

## Consequences

The bundled route requires x86-64 Linux and Python 3.11 or newer. Changing
the Matrix driver requires rebuilding its executable with a compatible
NIL compiler. The guest image, boot protocol and pinned fixture identities
are unchanged by the choice of driver.

Use the [Djinn guide](../djinn.md) to distinguish host tests, image checks
and actual guest boots. The migration compared the root recipes with
their recorded dry runs and retained the ordered feature and inspection
steps. The [provider tests](../../tools/test_djinn_targets.py) exercise
dispatch, failure handling and build paths. A passing dispatch test alone
does not qualify a guest or external SDK.
