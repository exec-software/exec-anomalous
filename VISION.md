# Vision

## The last operating system is a direction, not a slogan

AI has changed how software is created, operated, and understood. Retrofitting
agents onto interfaces designed only for humans produces brittle automation;
designing only for agents produces systems people cannot trust or enjoy.
Anomalous begins with both participants in the system model.

The “last operating system” is the north star: a durable, open substrate that
can absorb new interaction models, execution forms, hardware, and foreign
software without requiring users to abandon the system underneath their work.
It is not a present compatibility claim.

## One world model, multiple projections

A person may press a control. A shell may issue a command. An AI may submit a
structured request through a model or agent service. All three should resolve
to the same versioned rite and authorization path, producing the same preview,
audit event, result, and recovery options.

No important state should exist only in pixels. No machine interface should
silently possess authority unavailable for inspection by the user.

## The human experience

Anomalous should feel calm, coherent, fast, and intentional. Its visual language
is accessible neumorphism: restrained depth, clear material relationships, and
polished motion without sacrificing contrast or state legibility. The semantic
accessibility tree is a first-class system surface, not metadata reconstructed
after rendering.

## The Lambda desktop

The Uniscreen hosts tabbed desks on one root canvas. The UNIBAR at the
top follows the active application. Activity, Settings and Terminal open
as inlays. Settings positions the drawer on any edge. An upper placement
folds it into the UNIBAR menu. A package contributes modules and preset views through
Dimension. The Reactor lets a person start with a shipped arrangement or
assemble a personal workbench from atoms across packages. A desk can also
host reports and data that Atoma presents through the same operations.

Programs, data and their connections have inspectable shapes. The
[desktop contract](specs/system/lambda-desktop.md) describes how a visual
gesture and an agent request act on the same arrangement.

## The machine experience

Objects, operations, schemas, costs, side effects, authorization requirements,
progress, cancellation, and results should be discoverable in typed form.
Machine clients must be able to ask what will happen before it happens.
Irreversible or high-impact work must have explicit policy gates independent of
model confidence.

HAG is the compute runtime intended to replace Vulkan. Model and agent services
carry the higher-level semantics above HAG and use the same governed control
plane as human clients. HAG remains above stable kernel mechanisms and cannot
mint authority.

Atoma is the default agent. Its conversation host owns the assistant profile,
chat history and model routing. Anomalous owns the description, preview,
authorization and audit of native operations. The Anomalous integration lives
in an independently versioned vessel package. Antimatter remains the official
editor and presents the same assistant through its normal chat experience.
[ADR 0250](docs/adr/0250-select-atoma-as-the-default-agent.md) records the
boundary and the first native milestone.

## Native development experience

Antimatter is the official editor, and Ny is the official language direction
for Anomalous and HAG. Native ABI proofs establish execution, ownership and
task-bound services. The first application target is Antimatter Next running
on the native Anomalous ABI through NIL. Reuse its Matrix application and
existing renderer. Adapt the runtime services and desktop host to Anomalous,
and compare the application with its Linux build on the host.
[ADR 0131](docs/adr/0131-prioritize-native-antimatter-next.md) records the
milestone and preserves the Linux loader checkpoint. Use the native application
as the reference when qualifying its Linux ELF bundle. The next targets
after the pinned Linux commands are Android, macOS, iOS and Windows,
in that order. [ADR 0212](docs/adr/0212-start-android-with-the-native-ndk.md)
starts with native Android code. The [Windows console experiment](docs/adr/0255-run-a-released-windows-utility-as-a-serial-peer.md)
runs a released command-line utility independently of that application
sequence. Software rendering can precede HAG acceleration.

[ADR 0045](docs/adr/0045-select-native-antimatter-ny-and-hag-direction.md)
accepts the product direction. Existing verified Rust remains authoritative
until independently qualified replacements meet each component's requirements.
Native NIL execution and HAG acceleration have separate qualification gates. The
[Native Antimatter Direction Log](notebook/Development/2026-10-03%20Native%20Antimatter%20Direction%20Log.md)
records the current source evidence and planned progression.

## Native execution and governed context

The Reliquary format will treat code, metadata, context, provenance, signatures,
debug information, and requested sigils as parts of one governed artifact.
Context is data with ownership, lifecycle, and disclosure rules—not an
unbounded prompt attachment.

The format begins as an evolvable container around well-understood payloads.
Novel executable semantics will be adopted only when they demonstrate measured
value and can be tooled, secured, and debugged.

## Storage that keeps identity and history

All native files live at one logical root and have no extensions. A name
is a label. Identity survives renaming, retagging and changes in visibility.
The file manager can nest and sort virtual folders over tags. A file can
appear in several views, and hiding one changes what browsing shows.
The same authority rules apply in every view, including when showing hidden
files. People and agents act on the same object identities and versions.
[ADR 0184](docs/adr/0184-one-root-and-tagged-files.md) records the decision.

The selected [filesystem direction](specs/system/filesystem.md) combines
copy-on-write transactions, verified integrity, snapshots, separately qualified
redundancy and independently restorable backups. Recovery must explain which
state survived without reviving old authority or hiding lost work. This is an
architecture, not an implemented filesystem; the next Antimatter storage gate
is an exact durable save recovered through a fresh service and cold VM boot.

## Package management is part of the operating model

Covenant will compose immutable, content-addressed artifacts into declarative
system and user environments. Installation is an inspectable transaction with
an atomic commit or no visible change. Rollback is ordinary, capability requests
are reviewed before activation, and arbitrary lifecycle scripts receive no
ambient root authority.

Foreign ecosystems can be imported through isolated adapters, but their
provenance and effects must become visible in the Anomalous model.

## Modularity and recovery

The kernel should own only mechanisms that require its privilege: memory
protection, scheduling, interrupts, capabilities, IPC, time, and the minimum
telemetry needed to diagnose failure. Drivers, filesystems, networking, policy,
package management, UI, and compatibility live in supervised vessels that can
be isolated, inspected, replaced, and restarted.

Recovery is a feature. A component should fail with enough structured evidence
to explain what happened, restore service, and improve the system.

## Compatibility without kernel capture

Explore Linux, Android, macOS, iOS and Windows behind separate compatibility
profiles. Share validated mechanisms where the platforms agree and isolate
their service policies in veils. Each veil may use ABI translation, API
reimplementation, containers, virtual machines or remote execution.

The native ABI supplies the first behavioral baseline for eventual Windows
PE/COFF, macOS Mach-O, and ELF profiles. Each executable container needs an
explicit execution and service personality; ELF alone does not imply Linux,
and a native Ny ELF build input does not prove Linux compatibility. Antimatter
is the intended first real multi-ABI application test, comparing behavior,
ownership, surface/input and workspace services, and cleanup while documenting
each profile's limits. Reading a format alone cannot establish that result.

Legal feasibility is a gate equal to technical feasibility, particularly for
macOS.

## What success looks like

Anomalous succeeds by demonstrating measurable properties:

- boot and recovery are reproducible;
- authority is narrow, visible, and revocable;
- human and machine actions share policy and audit semantics;
- failures produce useful postmortem artifacts;
- package transactions are atomic and explainable;
- the interface remains accessible while visually distinctive;
- foreign applications run with known compatibility and isolation tiers; and
- AI workloads reach hardware efficiently without bypassing safety boundaries.

## Early non-goals

The pre-alpha project does not claim production security, broad hardware
support, full POSIX behavior, complete foreign ABI compatibility, or universal
AI safety. It will earn those claims through isolated milestones and evidence.
