# ADR 0362 — Qualify a task-bound native request and reply

Status — Proposed

Qualification — Passed in QEMU at 96 MiB and 320 MiB. Each boot
verified the binary round trip and the retired-requester scenario.

## Context

[ADR 0050](0050-prove-a-bounded-native-application-contract.md) qualifies
copied packets between independently mapped native tasks. Its two
channels advance independently. A database request needs a fixed reply
route, a way to match the reply with the request, and refusal of delivery
after either bound task retires.

## Decision

A trusted controller creates one exchange over two distinct,
oppositely directed `application_channel` owners. The endpoints bind
the exact task and circle generations. The architecture gate validates
the current frame and holds serialized dispatch across authorization
and checked copy. The exchange derives the caller from the scheduler,
checks its role, and checks the peer's retained context before invoking
a copy. A suspended scheduled peer can still receive a request or reply
when it is selected.

Allow one outstanding request per pair. The kernel issues its sequence
and returns it with the delivered request. The service supplies that
sequence separately from the reply bytes. The exchange checks that it
matches the pending request and sends to the prebound requester.
Successful receive consumes the corresponding packet in the same
operation. Refusal before copy leaves the destination and pending state
unchanged. Checked-copy implementations preflight the complete range
before writing any bytes. Close both directions and clear the pending
sequence before retiring either task.

## Tradeoffs

Each direction has one bounded 4 KiB packet. A requester gets
backpressure until it consumes the reply or the controller closes the
exchange. A delivered packet certifies transport progress. The database
adapter still resolves live policy when it dispatches an operation.
Application effects and retry policy require their own receipts.

The opt-in QEMU fixture extends the existing native application test
vessel and its Rust checked-copy harness. It uses the retained startup
layout and retirement path. Its private gate operations leave the public
Rite and the existing application packet protocol available under their
current contracts.

## Verification

- Run `cargo test --locked -p kernel --lib application_rpc::tests`
  for correlation, stale task generations, denied copies, retries,
  size bounds, and closure.
- Run `cargo test --locked -p xtask native_rpc_smoke` for the
  independent serial oracle.
- Run `./djinn run -- native-rpc-smoke` for the two-task QEMU proof.
  Check exact binary request and reply bytes, wrong roles and sequence,
  backpressure, copy errors, and retained destination sentinels. In a
  separate scenario the requester exits with its request queued. The
  service then observes closure and an unchanged buffer.
