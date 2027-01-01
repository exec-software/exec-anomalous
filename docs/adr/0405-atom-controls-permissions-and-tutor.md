# ADR 0405 — Let cards own controls and keep decisions in Permissions

Accepted 2027-01-01 for the opt-in Uniscreen and its hosted reference.

## Context

A user can rearrange a workbench while a guide is running. The host needs
to tell a drag from a control activation, identify which card owns a
preference and avoid approving an operation when a user follows a guide.
Utilization instruments also need an honest source, scope and lifetime.

## Decision

Keep the layout rectangle separate from painted and interactive coverage.
Resolve foreground controls before dragging and resizing. The guest has
one instrument of a given kind per desk. Bind its options to that pair
through moves, swaps and layout changes. Support an inline replacement
face or a desktop inlay. In the general application model an overlay can
retain the underlying picture, with focus and hit testing restricted to
the presented controls. The guest currently exercises the first two routes.

A system app has one primary view. An unclaimed Alt launch may temporarily
park it and show one alternate. Closing that alternate restores the primary
page. Opening a review or following a guide never restores approval state.

Open **Permissions** from the shield, Settings or command palette.
Keep the hosted Monitor grant behind its existing explicit human review.
The guest can limit its own actions. Start with frame readings off and
ordinary workbench editing on. Gate both reads and all named view writes
at their points of use. Existing projects, live desk changes and Canvas
remain available when writes to the named library are blocked. Do not
persist these session choices in a layout. They are presenter preferences.
They confer no kernel authority and cannot identify the origin of input.

Workspace records usage only after a completed presentation. Display
words 42 and 43 carry the primitive and explicit layer counts, each with
its capacity in the high half of a 32-bit word. Zero means no observation.
Radeon uses the same calculation after a successful linked render. These
counts measure scene occupancy. Aggregate CPU and memory readings require
the separately authorized hosted Monitor. Guest CPU, RAM and graphics
processor utilization still need a trusted source.

A host may request one known guide after first presentation. Tutor opens
the associated view, resolves the next visible control by semantic action
and waits for the user. A guide cannot submit arbitrary input or count a
conflict, missing target or refused write as success. Escape stops guidance.

## Consequences

The inlay works without adding a kernel rite, permission ledger, guide
database or remote agent. It cannot yet approve an agent request in the
guest. Future authenticated hosts must recheck the requester, purpose,
resource, scope, lifetime and live instance immediately before a decision.
Revocation needs to stop subsequent delivery and clear stale readings.
Cards with multiple instances of one kind will need stable instance IDs.

## Verification

Run the card and palette VM checks and the Uniscreen CPU smoke. In the
queued guest, open the shield, allow and block readings, switch Session
between draw commands and layers and exercise a denied save before
allowing it again. Compare CPU and Radeon captures. Only renderer-specific
labels should differ in the Display guide. Launch with `--tutor display`,
check Escape, and try an unknown guide. Check the hosted command and
wiring suites separately for Monitor review, cancellation and revocation.
