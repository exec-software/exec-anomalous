# Initial threat model

## Status and scope

This is a living pre-alpha threat model, not a security claim. It covers the
planned boot, kernel, vessel, control-plane, package, device, compatibility, and
AI boundaries. The current pre-alpha system has no general process isolation,
verified boot, or persistent secrets and must not host sensitive workloads.

## Assets

- integrity of Threshold, the kernel, system policy, and active generation;
- confidentiality and integrity of user data, credentials, model context, and
  enterprise policy;
- availability and recoverability of system and device control;
- authenticity, provenance, and disclosure policy of Reliquary artifacts;
- narrowness and attribution of sigil-granted authority; and
- accuracy of previews, audit events, traces, and postmortem artifacts.

## Principals and trust boundaries

Principals include local people, local and remote agents, enterprise operators,
vessels, device familiars, package publishers, compatibility guests, and remote
services. Identity proves who initiated work; it does not itself grant power.

Important boundaries are firmware to Threshold, Threshold to kernel, kernel to
circle, vessel to vessel, familiar to device, client to semantic control plane,
Covenant to archive, loader to Reliquary, host to compatibility veil, and
exec-hag to untrusted model output or context.

Firmware, hardware, foreign binaries, package archives, network peers,
compatibility guests, embedded artifact context, AI output, and prompts are not
trusted merely because they are well formed or signed.

## Required invariants

- Every privileged operation requires an explicit, suitably narrow sigil.
- Delegation cannot increase authority, and revocation has defined semantics.
- Human and machine clients traverse the same authorization and audit path.
- A preview digest binds the effects that are later authorized and committed.
- Rich untrusted formats are parsed outside the kernel with strict bounds.
- Executable code and AI-facing context carry independent trust decisions.
- Device DMA is confined to explicitly mapped memory.
- Package activation is atomic; rollback never silently corrupts mutable data.
- Compatibility veils cannot mint host identity, sigils, or trusted provenance.
- Diagnostic data observes its own disclosure and retention policy.

## Threats and intended controls

### Boot and kernel

Threats include malicious disk contents, forged handoff fields, integer and
address overflow, unsupported CPU state, firmware compromise, rollback, and
memory corruption. Planned controls include a small versioned `boot_omen`,
bounded validation, signed and measured artifacts, anti-rollback policy,
minimal assembly, documented unsafe invariants, emulator tests, and eventually
hardware-rooted attestation where available.

The implemented version-2 handoff now fails before kernel entry when E820
enumeration cannot prove completion, and the kernel independently copies and
checks the bounded table. Its fixed ledger grants only whole frames from exact
enabled volatile type-1 records after unavailable overlap and low, kernel, and
framebuffer reservations win. This narrows accidental overlap, truncation, and
stale-data risk; it does not make a compromised firmware map truthful.
Threshold requires VBE 2.0 or newer, chooses the version-appropriate legacy or
linear pitch and RGB fields, requires supported graphics and linear-framebuffer
mode attributes, and validates geometry, extent, channel bounds and pairwise
separation, and occupied-memory separation before graphics activation or
framebuffer publication. The kernel independently requires every RGB mask to
fit the declared bit depth without overlap, parses the record fail-closed, and
uses a framebuffer for human-visible failure diagnostics only after it is
structurally safe; COM1 and VGA text remain attributable fallbacks.

### Sigils, IPC, and vessels

Threats include confused deputies, authority laundering, use-after-revocation,
message forgery, denial of service, covert sharing, and supervisor loops.
Controls include unforgeable references, attenuation, explicit transfer,
generation-aware revocation, bounded messages and queues, quotas, principal and
trace propagation, service-health policy, and inspectable authority graphs.

### Covenant and Reliquary

Threats include dependency confusion, compromised publishers or archives,
signature parser bugs, malicious lifecycle work, hidden prompts, provenance
loss, stale vulnerable generations, and storage exhaustion. Controls include
content addressing, threshold signatures and transparency evidence where
appropriate, constrained parsers, independent code/context trust, declared
rites rather than ambient-root scripts, complete plan disclosure, SBOMs,
pinning, quotas, atomic activation, and retained recovery generations.

### AI and semantic control

Threats include prompt injection, context poisoning or exfiltration, fabricated
state, excessive agency, model substitution, unsafe tool composition, and a UI
that conceals machine effects. Controls include treating model text as untrusted
input, schema validation, least-authority sigils, policy gates independent of
model confidence, plan digests, provenance, resource budgets, cancellation,
human confirmation for policy-selected effects, and one audit model for every
client.

### Devices and accelerators

Threats include malicious firmware, DMA outside assigned buffers, side channels,
resource starvation, stale shared memory, and unsafe remote device control.
Controls include IOMMU domains, bounded pinning and zero-copy leases, scheduler
accounting, memory clearing, familiar isolation, schema/version negotiation,
local policy enforcement, and authenticated encrypted transport when remote.

### Compatibility veils

Threats include hostile foreign binaries, syscall/API parser bugs, guest escape,
license violations, provenance confusion, and host integration that weakens
isolation. Controls include explicit compatibility tiers, separate circles or
virtual machines, narrow semantic bridges, immutable base images, origin labels,
fuzzing, and technical plus legal gates for each platform.

### Human interface and observability

Threats include deceptive depth or color cues, inaccessible consent,
clickjacking, sensitive logs, forged audit records, and telemetry denial of
service. Controls include redundant state cues, focus and
assistive-technology semantics, trusted confirmation surfaces, tamper-evident
event sequencing, disclosure labels, redaction, retention policy, backpressure,
and separate emergency diagnostics.

### Bootstrap command environment

The current bootstrap shell executes in ring 0 and therefore provides no
containment against an implementation defect. It is limited to five local,
read-only display commands, a fixed 128-byte printable-ASCII line buffer, and a
provisional US ASCII adapter over the private interrupt-fed physical-key
channel. It has no filesystem, network, process execution, scripts, variables,
dynamic evaluation, persistence, secrets, or authority operations. Raw scan
bytes, physical keys, command text, and `echo` arguments are excluded from
structured serial telemetry; only controller/source state, exact aggregate
loss, static command classes, bounded sequence values, and outcomes are emitted.

These constraints reduce exposure but do not make the loop a secure shell. The
eventual Canticle parser and session environment must execute in an
unprivileged vessel inside a circle, while the control plane independently
validates policy and sigils. The bootstrap loop must not accumulate privileged
convenience commands while that boundary is unavailable.

### Interrupt, time, and physical input

The accepted BSP-only `legacy_pc` proof owns the emulator's PIC, PIT, and 8042
behind a replaceable backend. It arms only timer and healthy keyboard IRQs after
returning gates, source state, bounded queues, acknowledgement routes, and fatal
fallbacks are installed. IRQ work is allocation-free and bounded. Impossible
state disables maskable interrupts and halts; its static fatal JSON begins on a
fresh serial record boundary so preemption cannot corrupt attribution. Empty
keyboard IRQ storms degrade the input source instead of spinning in interrupt
context, and successful setup or rearm clears the old streak before IRQ1 is
unmasked.

Physical input records have nonwrapping source identity, sequence, and
same-timebase monotonic observation time. A fixed loss latch makes overflow
exact, contains IRQ1, and forces derived keyboard and unfinished shell state to
reset. Rearm requires bounded 8042/device reinitialization before a fresh source
generation restarts at sequence zero. Fixed queues bound memory consumption but
do not prevent denial of service, timing leakage, or deliberate input loss.
Legacy emulated hardware provides neither cryptographic device identity, secure
attention, nor proof of a person.

Steady-state transport, response, and device-error bytes `00`, `ee`, `fa`,
`fc`, `fd`, `fe`, and `ff` invalidate partial decoder framing and force explicit
loss and rearm instead of being published as physical transitions. Byte `aa`
remains intentionally ambiguous with a legitimate left-Shift release; resolving
that ambiguity requires a future device-state protocol rather than inventing
certainty in the decoder.

Scan bytes, physical-key identities, derived text, and shell content remain out
of COM1. The serial port is output-only. Physical transitions are device
observations, not semantic invocations or authorization, and no AI path can
publish fabricated keyboard records. Future human, accessibility, remote, and
AI clients require distinct attributable origins above authenticated IPC and
policy; schema validity or model confidence cannot create authority.

The feature verifier treats every nonempty serial line as protocol: it rejects
unstructured content, malformed records, unexpected events, unknown fields,
failure levels, and private markers. This closes the diagnostic-channel gap in
which an otherwise valid lifecycle could conceal unattributed or newly shaped
content between accepted records.

### Diagnostic exception path

The kernel now replaces the loader GDT, loads a TSS, and installs gates for all
32 architectural CPU exception vectors before following rich `boot_omen`
references. Double fault and NMI receive separate fixed interrupt stacks. The
fatal dispatcher reports static exception identity and bounded processor state;
page faults additionally report CR2 and decoded access bits. It never resumes a
faulting context.

The fault smoke image accepts success only after an invalid-opcode frame matches
the exact vector, instruction address, and code selector armed immediately
before the test instruction. This establishes attribution, not recovery or
containment. Normal images do not contain the test exit behavior.

Instruction and fault addresses can disclose layout. They are acceptable on the
current local bring-up serial channel, which has no secrets or remote sink, but
must become disclosure-governed oracle data before sensitive workloads, address
randomization, persistence, or remote diagnostics exist.

### Fixed circle experiment

The `circle_test` image owns a separate CR3 whose kernel branch is
supervisor-only and whose fixed user branch exposes only distinct RX code and
RW+NX scratch and stack pages. Runtime table walks verify the live effective
permissions and absent guards, with pure permission helpers covered by host
tests. Ring-3 probes are contained only after the
complete lifecycle phase, instruction address, CR2, selectors, stack bounds,
error code, and scratch residue match the expected supervisor-read or NX-fetch
denial. The faulting user frame is discarded.

Every generation restores the original CR3, volatile-clears and verifies its
private mappings and backing pages, clears the TSS privilege stack, and then
constructs a replacement. QEMU and VirtualBox both pass the fixed
three-generation sequence. A normal-image scan rejects the diagnostic gate,
payloads, event namespace, and marker residues.

This is test evidence, not process isolation. It has static pages, fixed
addresses, no allocator, no task identity, no peer domain, no timer or
preemption, no production entry ABI, and no denial-of-service containment. Its
supervisor mappings remain present in the test CR3, and the experiment makes no
claim about speculative leakage, DMA, SMEP, SMAP, or multiprocessor teardown.

### Bootstrap memory ownership

The bounded manager represents every frame below four GiB with unavailable,
free, data-owned, or table-owned state and pairs each live extent with an opaque
allocator- and generation-checked lease. Foreign and bound leases cannot be
released. A virtual owner consumes the noncopyable data lease until unmapping
removes the leaf and binding. Both grant and release clear and verify the
physical extent through the identity map under an explicit unsafe ownership
contract; clearing failure quarantines ownership. The feature proof validates
two complete private table branches, supervisor RW+NX effective permissions,
A-to-B-to-A state separation, explicit rejection of virtual overlap, duplicate
binding, and active-root destruction, root withdrawal before reclamation, and
zeroed same-frame reuse.

The accepted runs cover two QEMU RAM sizes and the dedicated 512 MiB VirtualBox
VM. Their strict transcript gate requires ordered handoff and boot prerequisites,
the exact memory lifecycle, full free-count restoration, and no error or fatal
record. Direct BIOS E820 fault injection and repeated one-time global allocator
publication are not host-executed. Those transitions are reviewed in code;
QEMU and VirtualBox exercise the production initializer, while kernel tests and
emulator gates exercise its fail-closed handoff boundary.

This is ownership accounting, not a ring-0 security boundary. It is BSP-only,
fixed-capacity, and not a general allocator. The bootstrap identity mapping
remains writable and executable, creating a second supervisor alias to every
managed frame below four GiB. There is no IOMMU, DMA exclusion, multiprocessor
locking, TLB shootdown, PCID policy, high-memory support, heap, general process
isolation, or production user-address-space API. Firmware truthfulness remains
trusted after structural checks. Physical addresses appear only in the local
feature test channel and require oracle disclosure policy before sensitive
workloads.

## Current bring-up gaps

The image accepts unsigned code, trusts BIOS-provided platform data after
structural and ownership checks, identity-maps the first four GiB writable and
executable, runs the normal Rust path at ring 0, and has no heap or general
allocator API, scheduler, general process isolation, IOMMU, persistent audit
log, recovery image, or update mechanism. Its external-interrupt implementation
is a single-BSP legacy-emulator proof, not APIC/SMP production support. QEMU's
debug-exit port is test-only and is not an integrity signal. NMI remains masked
during the mode transition and after kernel entry; the installed NMI gate and
stack have not yet passed deterministic injection and nested-fault tests.
Threshold still has no exception path before the Rust entry point, and the
kernel's fixed exception stacks lack guard pages. These are explicit bring-up
limitations, not deferred documentation. The kernel-private PS/2 decoder,
provisional layout adapter, and ring-0 bootstrap shell are development aids
rather than a complete input stack or user-isolation boundary.

Security decisions that settle a boundary require an ADR and tests tied back to
the invariants in this document.
