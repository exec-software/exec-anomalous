# Anomalous nomenclature

The occult vocabulary is a technical namespace. Each term has one canonical
meaning so code remains searchable and documentation remains precise. On first
use in external-facing prose, include the familiar computing term in
parentheses.

| Anomalous term | Engineering meaning |
| --- | --- |
| **Threshold** | The Anomalous-owned boot loader and its firmware frontends |
| **boot_omen** | Versioned data handed from Threshold to the kernel |
| **vessel** | Supervised, restartable user-space service or daemon |
| **familiar** | A driver vessel that mediates a device protocol. Driver repositories use `exec-anomalous-vesper-<project>` and mount at `vesper/<project>`. |
| **circle** | Isolated protection domain containing memory and authority |
| **rite** | Discoverable, versioned operation schema. [Rite packages](package-layout.md) use `exec-anomalous-rite-<project>` and mount at `rite/<project>`. |
| **invocation** | A request to perform a rite, carrying identity and trace context |
| **sigil** | Unforgeable, delegable reference to specific authority |
| **oracle** | Observability vessel for structured events, traces, and crash artifacts |
| **augur** | Vessel that serves model inference: it executes a model under an explicit resource budget and returns a result or a refusal. Distinct from an oracle, which reports what the system did, and from an agent, which selects models rather than executing them. Recorded by [ADR 0282](adr/0282-name-the-inference-vessel-augur.md) |
| **Reliquary** | Native signed executable and package artifact format |
| **covenant_manifest** | Declarative document describing desired environment state |
| **Covenant** | [Package manager](../specs/system/package-management.md) that checks and selects complete sets of packages. |
| **Component package** | Independently released part of a program or system. A release identifies the version and exact content to install. |
| **Package generation** | Immutable selection of component releases for one environment. Rollback selects retained releases in a new generation. |
| **veil** | Isolated foreign-platform compatibility subsystem |
| **Canticle** *(proposed)* | Typed, capability-explicit Anomalous command language and its machine-equivalent AST |
| **Eidolon** *(proposed)* | Lossless framebuffer-trace codec and container |
| **Effigy** *(proposed)* | RGBA-native, HDR-capable still-image codec and container |
| **Grimoire** *(superseded by Dimension; still the repository category)* | Library (static or dynamic): linked code other artifacts bind against, carrying no execution authority of its own |
| **Dimension** | A collection of APIs and code a program **opens** to gain capability and **closes** to release it (library, framework, SDK — static and dynamic alike). Reflective by construction: what may be said after opening one is discoverable at run time |
| **Canon** | The declared form (schema) that admission validates to determine what an object is |
| **Goblin** *(proposed)* | The Anomalous shell (command language): the Matrix-inspired language for interactive and scripted commands, filling the PowerShell slot. Matrix-inspired, not Matrix — a Matrix book invoked as a command is still a Matrix program. Overlaps Canticle's slot directly; see [ADR 0181](adr/0181-name-the-anomalous-shell-goblin.md) |
| **Virtual folder** | A view of files selected by tags and ordered for display. A file can appear in several views while keeping one stable ID. |

Under [ADR 0184](adr/0184-one-root-and-tagged-files.md), all native files
share one flat root. Native names have no file extensions. A file's canon
describes its form, its ID identifies it, and tags help people and agents
find it. A file's hidden flag affects its default visibility. The same
permission checks apply when a view includes hidden files.

## Lambda desktop

[ADR 0185](adr/0185-compose-the-uniscreen-from-desks.md) selects these
terms. The [desktop specification](../specs/system/lambda-desktop.md)
defines the behavior. In particular, “open Settings” means “show the
Settings inlay on the Uniscreen.” It leaves the current desk in place.

| Term | Use it for |
| --- | --- |
| **Uniscreen** | The one root desktop surface. A host may supply one native window. |
| **Canvas** | The drawable area of the Uniscreen. Background sources include a plain fill, a particle field, an image, a muted looping movie or a shader. Live content sits above it. The booted guest offers Plain, Particle field and the built-in Ember tide shader. Its full-canvas preview has its own UNIBAR and leaves the desk unchanged until Apply. |
| **Lambda** | The desktop layer that composes applications, data and system controls. |
| **Oculus** | The desktop compositor. It resolves layout, routes input and combines visual layers into an output frame. |
| **Vesper** | The driver area. [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon) identifies adapters and targets the Radeon 8060S. Its [hosted compositor](adr/0269-render-the-uniscreen-guest-on-a-hosted-radeon.md) uses Linux for GPU submission. The [QEMU queue](adr/0271-queue-booted-uniscreen-scenes.md) lets a booted Uniscreen use that renderer while Threshold retains scanout. The optional [SDMA path](adr/0274-direct-radeon-readback-from-the-guest.md) lets the guest choose which of two host-owned slots receives the composed frame from the Radeon copy engine. [Vesper EDID](https://github.com/exec-software/exec-anomalous-vesper-edid) decodes the monitor's preferred timing independently of the adapter. [Threshold retains the boot display](adr/0246-observe-the-preferred-display-timing.md). |
| **Scanout** | The display engine reading a completed frame for an output. Threshold supplies the initial framebuffer until a display driver takes ownership. |
| **UNIBAR** | The top bar and its menu. It holds system entries and commands for the current application. |
| **Elevated tooltip** | A temporary panel above the desk that names a control and can offer a shortcut, current details and a related action. |
| **Home** | The four loose cards on the UNIBAR. Press once to set the stage aside, then again to return to the surviving cards. |
| **Split across** | Place two regions side by side. |
| **Split down** | Place one region above the other. |
| **Divider** | The shared edge of two staged regions. Drag it or use Shift+Arrow to give one region more space. |
| **Collapse** | Dismiss a staged arrangement and return to the desk. The underlying cards stay in place. |
| **Layer** | A way of working with the same desk. Desktop shows usable content. Wiring exposes the shapes and their ports. |
| **Arrangements** | The desk switcher. It shows the full names of open desks and provides naming and creation commands. |
| **Command** | A named action with a stable ID. The host checks availability and authority when asked to run it. |
| **Command palette** | The UNIBAR search for actions available now, including those that do not fit on the bar. |
| **Shortcut** | A key and optional modifiers assigned to a command. Clearing a shortcut leaves the command available by other means. |
| **Settings** | The system inlay for Appearance, Drawer, Shortcuts, Display and Permissions. |
| **Display path** | The [three stages shown in Settings → Display](adr/0373-show-the-live-uniscreen-display-path.md). The **renderer** draws a scene, **transfer** gets the resulting pixels to the presenter and **scanout** puts them on the display. |
| **Drawer** | A configurable slide-out collection. A placement in the upper half folds it into the UNIBAR menu. |
| **Permissions** | The shield inlay for reviewing agents, workflow actions, data access and related preferences. Opening it leaves every decision unchanged. |
| **Tutor** | The book in the UNIBAR and menus. It finds a guide for a task and indicates the next available control. |
| **Guide** | A named walkthrough with visible targets and completion conditions. The user performs the actions. |
| **Alternate view** | A temporary second system-app view requested with Alt. Closing it brings the primary view back. |
| **Inlay** | A system application presented within the Uniscreen. Activity, Settings and Terminal open this way. |
| **Desk** | A live workspace with its own arrangement, selection and edit history. A tab switches to that desk. |
| **Reactor** | The UNIBAR tree for browsing applications, placing views and tools, and switching desks. Opening an application branch reveals its contents. |
| **Desks** | The Reactor branch for switching between live tabs. The guest also uses this name for the record that restores the two desk arrangements. |
| **Surfaces** | The top-level Reactor links to Wiring, Activity and Canvas. They stay visible when Desks folds and hide while an application expands. |
| **Application** | A collection of functionality and context. One or more component packages can supply it. |
| **Module** | A capability from a package that can be used in a composition. |
| **Atom** | An individually placeable unit of functionality. |
| **Molecule** | A group of atoms that can be placed together. |
| **Lattice** | The arrangement of cells that host content on a desk. |
| **Stage** | A temporary presentation of selected content that preserves the underlying lattice. |
| **View** | A particular presentation of content. A developer can ship a default view and alternate views. |
| **Custom view** | A named arrangement a person saves under an application. It can combine atoms from several applications. |
| **Card settings** | Options owned by a particular instrument on a desk. The card can replace its face, overlay its controls or present an inlay on the Uniscreen. |
| **Frame usage** | The number of draw commands and explicit compositor layers consumed by the last successful presentation, shown against each limit. |
| **Card** | A place on a desk with its own position and size. |
| **Instrument** | A widget hosted by a card, such as Pointer or Geometry. |
| **Instrument frame** | The visible outline of an instrument within its card. Drawing, picking and drop previews respect any clipped corners. |
| **Workbench** | A working arrangement of modules, controls and connections for a task. The guest can save a project view and related child views for it. |
| **Project view** | A workbench's named starting arrangement, also called its root. Selecting it restores the composition on the active desk. |
| **Child view** | A named alternative within the same application, such as a debugging layout. It captures a complete arrangement and survives removal of the project view. |
| **Workbench strip** | The row below the UNIBAR for recalling a project and its child views on the current desk. The desk tabs above it switch workspaces. |
| **Views** | The [guest profile](adr/0403-remember-reactor-views.md) that stores one optional project and up to two child views per built-in application, independently of the live Desks profile. |
| **Profile** | A named, reusable personal workbench definition listed under an application in the Reactor. |
| **Shape** | An item of functionality or data with shared identity and semantics for people and agents. Its canon describes its form. |
| **Desk snapshot** | A read-only description of the active desk's shapes, their origins, current states, typed ports and connections. |
| **Shapes** | The inspector in Activity that lets a person browse a desk snapshot without changing the desk's selection. |
| **Port** | A typed input or output on a shape. |
| **Wire** | A directed connection from an output to an input. Permission to act on the data is checked separately. |
| **Saved connection** | A profile's record of the two endpoints. It stays inactive on reopen until the user reviews and reconnects it. |

Some host adapters still call a command contribution a *dock action*.
Map it to the active application's UNIBAR section. Earlier Antimatter
references also describe a Terminal card and a fixed right drawer. The
native desktop uses the Terminal inlay and the placement in Settings.

## Naming guidance

Names should be evocative without becoming vague. For example, a device
familiar is still documented as a driver vessel, and metrics emitted by the
oracle still use conventional units and schemas.

New terms require an ADR when they introduce a platform-level abstraction.
Words used only as decorative branding do not belong in code.
