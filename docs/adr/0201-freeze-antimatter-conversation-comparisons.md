# ADR 0201 — Freeze the Antimatter conversation comparisons

- Status — Accepted for native and Linux service comparisons
- Date — 2026-12-21
- Extends — [ADR 0191](0191-qualify-the-native-antimatter-elf-baseline.md) and [ADR 0198](0198-continue-native-antimatter-threads.md)

## Context

The original reader comparison exercises four requests. A regression in
keyboard edits, streaming, continuation or rejection can preserve all four
responses. Live inference also introduces variation between runs. We need
a fixed workload for those paths before extending the Linux loader.

## Decision

Freeze two independent native references. Keep the version-1 conversation
receipt for navigation and the original save and reopen sequence. Add
`anomalous.antimatter.conversations.v2` for an editable three-page replay.
Both use the existing version-5 guest protocol, encrypted disposable
media, and the same profile-60 reader and profile-61 writer. The new
receipt changes no on-disk or guest ABI format.

The replay runs only as an explicit headless self-test. It accepts neither
a persistent profile nor a runtime or model. Exercise the ordinary guest
keyboard and streaming paths. Require exactly the expected prompt before
sending each fixed answer in two guest-acknowledged text updates. A cold
guest must recover the pages without another answer or a state seed.
Check both an incomplete JSON update and a future revision on that cold
boot. Require both to fail with no reply body and no publication. Check
the complete logical disk before and after the cold boot.

A guest reply must have one unambiguous success envelope. Reject duplicate
keys, nonfinite numbers and type substitutions in a predicted document
before accepting it as a post or dispatching a model turn. Verify guest
request IDs, methods, wire statuses and reply sizes against the ordered
terminal records. Every accepted write requires the independent candidate
readback and a verified commit. Check task retirement and authority
revocation on refusals too.

## Receipt boundaries

The native recorder emits the target, accelerator, boot image digest and
the two package digests. The version-2 `application` object contains the
fixture source revisions, fixed provider label, two prompt and answer
digest pairs, and 27 exchanges in order. Each exchange records the
action, one-based destination page, outcome and lengths and SHA-256
digests for the argument and reply.

- Hash the exact seed or rejected proposal for direct saves.
- For a draft, rename, post or answer, hash the committed UTF-8 text.
  Other actions have an empty argument. The action and page identify
  the operation even when no text is sent.
- Hash the complete reply envelope as received. The prompt digest covers
  the ordered role and content pairs, serialized as compact, key-sorted
  JSON. The fixed answers contain only ASCII.
- The `native` object contains the boot summaries, RGB24 frame digests
  and the final logical disk digest. Capture each page while navigating
  after a cold start. Also compare the final home frame on both boots.

Pin each version-2 section independently using SHA-256 of compact,
key-sorted JSON with ASCII escapes. The reference verifier accepts
different well-formed boot identities and accelerators. It checks the
package identities and the workload against independent constants.
Matching two equally damaged references is insufficient. Keep receipts
and private fixtures outside the public checkout.

### Exact comparison

Check the entire native reference first, including display, disk and
shutdown evidence. A native candidate must meet the same conditions.
With `--application-only`, check the candidate's exact exchanges and, for
version 2, its source revisions, provider and turns. This comparison
establishes application behavior only. Prove the execution path, resource
ownership, display and cleanup separately. A target label cannot establish
execution in a guest.

### Linux service comparison

Use `--linux-bridge` only for the separately identified
`linux-host-bridge` receipt. Require the pinned server and interpreter,
six fresh server starts, all 27 HTTP statuses and one file publication
observation per request. Three creates and seven replacements belong to
the first pass. All other steps must leave the files unchanged.

Require the same 25 successes and both actual Linux error bodies. Step
25 fails at the HTTP bridge with status 400 because the incomplete JSON
cannot be an argument in a valid envelope. It provides no evidence of
handler execution. Step 26 reaches the save handler and returns status
422 for a future revision. Neither response can satisfy the bodyless
native refusal in exact comparison mode.

## Scope

Use these results as the conversation baseline for resuming Linux ELF
work at [ADR 0130](0130-return-the-pinned-linux-loader-tid.md). The
complete guest application milestone in
[ADR 0131](0131-prioritize-native-antimatter-next.md) remains open.
The Linux host still runs the stock WebView, workspace integration and
live model. A replay cannot qualify those services or general ELF
compatibility.

[Reproduction and measured results](../../notebook/Development/2026-12-21%20Antimatter%20Comparison%20Baseline%20Log.md)
