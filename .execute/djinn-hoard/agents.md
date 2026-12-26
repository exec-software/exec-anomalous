# Agent rules

**Binding on every agent that touches a Djinn-managed project, human or
machine.** Djinn checks what it can mechanically; the rest is on you. If you
are an agent and you have read nothing else, read this.

These are not advice. They were each paid for with a wasted day.

## 1. Verify the artifact

> "Supported in code" is not "present in the running system."

The dominant failure across the whole Execute stack. Fourteen instances were
found in a single session once, every one of them by *calling the thing* and
measuring independently.

- Do not report a command as working because its source looks right. **Run
  it.**
- Do not report a feature as present in a build because the build supports it.
  **Call it in the artifact.**
- Audit a command surface against its **dispatch**, not its help text. Three
  commands were once advertised in the help *and in the tool's own error
  messages* while having no case arm, one of them with a complete
  implementation sitting unreachable.
- Check a build's exit code directly. Piping it through `tail` reports the
  pipe's status and has hidden a failing build more than once.

## 2. Fix the support projects — do not ask

Standing grant, owner, 2026-12-23:

> If you find issues in any one of the support projects — NIL STL missing
> something that is generic that should be there, something wrong with Enigma,
> something needs to be extended — go ahead and just do it, no need to ask.
> Just document it.

**Why**, in the owner's framing: all projects at Execute play off each other
and are developed together. They serve as live tests of each other, they give
us creative ideas for problems we did not know we had, and they find weaknesses
we normally would not spot.

So: fix it in the support repo, document the change there *and* in the
consuming project's roadmap, and commit it. Do not open a question. Do not
write a work-around in the consumer and leave the real gap in place — that is
how two sources of truth start.

## 3. Commit often, push often, always review

Standing rule, owner, 2026-12-23:

> We always commit and push often, and we always do a pull request / code
> review. If we find a merge issue, just handle it. No surprises when it comes
> time to review.

- Commit at each coherent step. Push it.
- Open the pull request **early**, not at the end.
- Resolve conflicts as part of the work. Do not stop to ask.
- A reviewer should never meet a surprise: if the branch changed shape, say so
  in the pull request before they find it.

## 4. Nothing is fully retired

Never rule anything out as fully "bad" or "done". Retired means *this
implementation was falsified at this scale*, never *the idea is dead forever*.

- Preserve retired documents and trees. Do not delete them.
- Frame a null result as **how it failed**, never as "impossible".
- A recycled name does not erase what held it. Record what it was.

## 5. Report honestly

- A stub says it is a stub. A tool that names a stage it cannot perform exits
  non-zero saying what it needs. It never prints a description of work it did
  not do.
- A refusal can be handled; a half-finished destructive operation cannot.
  **Refuse rather than half-do.** `void clean` in the prior tool refuses and
  exits 1 naming what it needs, and that is the correct behaviour.
- If a gate is open, say which gate and what closes it.
- Numbers come from measurement. If you did not measure it, do not quote it.

## 6. Write it down where it will be found

- A decision that changes a name, a format, a keyword or a layout gets an
  **ADR** in `docs/adr/`. No exceptions for "small" ones.
- A fact learned the hard way goes in `seed.md`, not in a commit message.
- Keep `docs/roadmap.md` current *as you work*, not at the end.
- A platform-level term gets a row in the nomenclature table before it is used
  in code.
- **Claim an ADR number against the remote, never against a local checkout.**
  Numbers have collided twice this way, both times because the number was taken
  on a branch cut before the other work landed.

## 7. Secrets

- A key, token, certificate or credential **never** enters a repository, not
  even in a test fixture, not even commented out, not even "temporarily".
- Any credential found while working is **copied** to `exec-corp-vault`. The
  original stays where it is. No asking.
- Material that must stay hidden but is not high-risk, not IP and not PII
  belongs in the project's sealed vault — that is what it is for. See
  `docs/secrets.md` for the boundary, which is drawn deliberately tightly.
- If you are unsure whether something is a secret, treat it as one.

## 8. Standards are inherited, not invented

- Do not start a competing convention in a project. If the standard is wrong,
  change the standard in `standards/` and let it propagate.
- **If a language you are using has no profile in `standards/languages/`,
  write one.** That is the rule, not an invitation. A stub that records the
  three decisions you actually made beats no document.
- Every source file carries the copyright. One definition, in
  `standards/profiles/copyright.nildata`.

## 9. Scope

- Do the work asked. Do not quietly widen it, and do not quietly narrow it.
- If part of the scope is blocked, finish every other part and say plainly what
  you left out and why. Scaling the work down is the owner's call.
- Bring introspection and phenomenology alongside the papers when designing
  anything that models a mind. AGI has no benchmark, so the specification has
  to come from the only interrogable general intelligence available.

## 10. Tripwires before time

Catch the problem before the day is spent: write the tripwire, instrument the
self-check, pre-register the gate, chat before you tweak. A pre-registered
gate that fails is a result. A gate invented after the numbers are in is not.
