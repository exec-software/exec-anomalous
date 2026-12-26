# ADR 0185 — Compose the Uniscreen from desks

- Status: Accepted
- Date: 2026-12-25
- Scope: Desktop model and vocabulary. No stable ABI or rendering backend is selected.
- Related: [ADR 0177](0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md), [ADR 0178](0178-make-the-lattice-the-windowing-model-and-keep-the-compositor.md) and [ADR 0184](0184-one-root-and-tagged-files.md).

## Context

A task can use the importer from one package, a transformation from another
and a report prepared by Agnes. Making each application own a window leaves
the arrangement, its data and the connections between programs implicit.
Antimatter's Lambda already describes these things as a composition.

## Decision

The **Uniscreen** is the single root desktop surface. One host window can
carry it. A tab selects a **desk**. Lambda composes the active desk, its
canvas and the system controls on that surface. Oculus resolves geometry,
input and presentation. Apps contribute capabilities through Dimension.

The **UNIBAR** stays at the top. It follows the active application and
retains system entries. Activity, Settings and Terminal open as **inlays**
in the Uniscreen. Settings controls where the **drawer** opens. An upper
placement integrates its entry and contents into the UNIBAR menu.

The **Reactor** offers packaged views and personal workbench profiles under
each application. A profile can combine atoms from several packages and wire
their ports together. People and agents inspect and operate on the same
shapes. The identity, rights and effects of each request remain explicit.

The [glossary](../nomenclature.md#lambda-desktop) fixes the terms. The
[desktop specification](../../specs/system/lambda-desktop.md) defines
transitions, examples, failure handling and the current implementation boundary.

## Consequences

A desk switch changes the active composition and its commands together.
Opening a system tool preserves the workbench. A layout may be shared without
transferring credentials. A control with many rendering dependencies, such as
server-backed HTML, can occupy one place in the composition.

Earlier workspace and stacking experiments remain reproducible. Their window
slots and task buttons do not define the application interface. A compatibility
adapter can translate a foreign window into content within a desk.

## Alternatives

Separate windows obscure which desk owns a command. A fixed full-screen app
per tab prevents people from combining modules. A second desktop reserved
for agents would require reconciling two models of the same work.
