# Mapping publication work — 2026-10-15

Starting from accepted documentation commit `73f538a` and qualified code
`3e3239c`, on isolated branch `codex/runtime-mapping-publication`. Claude's
ADR 0094 work on main remains separate. The intended checkpoint is ADR 0096:
retain an actual source owner across native returns, publish one bounded caller
subtree, inspect through composed user-copy, then withdraw and release it while
the Linux caller remains suspended. This is not a Linux mapping reply.

Evidence belongs in
`/home/nathan/Documents/Codex/2026-10-03/let/work/runtime-mapping-publication`.
The memory guard and checkout adapter are unchanged: one build/test thread,
4 GiB soft limit, 6 GiB hard limit, 512 MiB swap and the existing host-memory/PSI
checks. Native operations 26–29 are new; operation 25 stays unchanged. No new
guest execution or qualification is established by this implementation note.

The native proof adds thirteen lifetime calls (four successes and nine
rejections) and two unchanged-context queries. Expected normal totals are 852
native gates and fourteen context queries, with ten Linux returns and sequence
11 still pending. These are expected values until measured evidence passes.

The first preflight attempt stopped at formatting because the feature-selected
dispatcher module needed an explicit child path. That failed attempt is retained.
The corrected `preflight-v2` completed all six jobs: formatting, 75 protocol
tests, 385 host tests, 646 kernel tests, and strict host/kernel lint. Peak guarded
memory was 1,136,336,896 bytes; the host OOM counter remained two and no scope
OOM or pressure event occurred. This establishes a tested source checkpoint,
not emitted-code or physical guest qualification.

Source review added exact original-tree verification before candidate release,
refusal of operation 25 while a retained owner exists, and an aggregate teardown
guard before any root unregistration. The 535-page composed-copy host test
crosses the 512-page leaf boundary, corrupts the later translation, rejects a
partial result, and verifies tail refusal and restored accounting. The actual
source moves by value; its readers and access borrows do not cross native gates.
