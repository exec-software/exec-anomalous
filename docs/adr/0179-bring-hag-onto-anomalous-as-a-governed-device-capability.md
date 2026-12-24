# 0179: Bring HAG onto Anomalous as a governed device capability

- Status: Proposed
- Date: 2026-12-23
- Supersedes: none
- Superseded by: none
- Related: ADR 0045 (select Ny and HAG), ADR 0178 (the lattice), ADR 0175/0176
  (authority at every link, and the rites)

## Context

ADR 0045 named HAG the compute runtime for this stack, intended to replace
Vulkan, owning compute execution and resource lifetimes. The windowing layer
has now reached the point where it needs it: the lattice resolves an
arrangement to rectangles and damage says which must be redrawn, and then
nothing draws.

**The port has not happened.** Checked before writing this:

- `exec-anomalous` does not reference `exec-hag` in any manifest or source
  file. Not as a dependency, not as a submodule, not by name.
- `exec-hag` has no Anomalous backend. Its only transport is
  `#[cfg(all(target_os = "linux", feature = "linux-drm"))]`, reached directly
  rather than through a trait, so there is no seam another backend could
  implement.
- Every module in `exec-hag` uses `std`, including `budget`, the part
  documented as having no dependencies. Nothing in it can be compiled into a
  `no_std` kernel or a freestanding vessel today.
- `require_native_compute()` returns `Err` unconditionally and
  `implementation_status().native_compute` is a hardcoded `false`. HAG is
  explicit that the fixed probe and the prototype queue are not a compute
  backend.

So HAG is real, and what is real in it is memory budgeting plus Linux AMDGPU
discovery and allocation, with a historically qualified fixed-shader probe. The
compute path and the Anomalous port are both ahead of it.

### What the kernel is missing

Counted in `kernel/src`:

| primitive | state |
| --- | --- |
| PCI enumeration | absent entirely, no file mentions it |
| IOMMU | absent entirely |
| MMIO mapping as a facility | absent; `mmio` appears only inside specific fixtures (the framebuffer, the physical window, the workspace mailbox) |
| DMA | absent **by stated intent** |
| device interrupts to a program | absent; interrupts exist, routing one to a task does not |
| GPU fences | absent; every `fence` in the kernel is a `compiler_fence` |

The DMA row is the important one. It is not an oversight. The kernel's device
fixtures carry SAFETY comments that say so outright -- "No data-port writes,
DMA, firmware mutation, or device grants are exposed" -- and that posture is
load-bearing: a device that can write anywhere in physical memory defeats every
boundary above it, including the five links.

## Decision

**Bring HAG on, and treat device access as a capability the permission model
governs rather than a hole punched under it.**

Five decisions, in the order the work has to happen.

1. **HAG's portable core becomes `no_std` before anything else.** `budget` is
   memory accounting over atomics and needs `core` plus `alloc` at most. It is
   the only part of HAG that can cross onto Anomalous today, and it is the
   right first piece because accounting is what the kernel most needs from HAG
   -- the kernel already owns physical memory and has no way to lend it to a
   device under a budget.

2. **The Linux transport goes behind a trait, and becomes one implementation
   of it.** Not for portability as an abstract virtue: without a seam there is
   nowhere for an Anomalous backend to attach, and the choice would be to fork
   HAG or to carry a second library. The trait is defined by what a backend
   must answer -- discover, allocate, map for host access, submit, await -- and
   nothing more.

3. **Device access is a sixth link, not an exception to the five.** A program
   asking for device memory is asking for something stronger than anything
   `expose`, `emit`, `connect`, `use` or `act` covers, because the grant is to
   hardware that does not itself respect the grant. It is classified
   `destructive` by consequence, never allowed unattended, and it is refused by
   default. The existing SAFETY comments stop being a promise the code makes to
   itself and become a rule the permission model enforces.

4. **No DMA without translation.** Until there is an IOMMU path, a device grant
   is to a *bounded physical window the kernel already owns* and to nothing
   else -- the same mechanism `physical_window.rs` uses, with the same proof
   obligations. A grant that hands a device an address it chose is not a grant
   this kernel will make.

5. **Drawing does not wait for compute.** The windowing layer needs pixels on a
   framebuffer, and the kernel can already do it -- further than first assumed.
   The `display_update` rite exists, is exercised by a vessel proof, and takes a
   `rite_display_patch_v1`: `x`, `y`, `width`, `height`, `row_bytes`,
   `pixel_format` and a tightly packed RGB8 body. That is a damage region with
   its pixels, which is exactly what the lattice's damage model produces. The
   seam is therefore not missing; it is simply not connected, and connecting it
   is the next piece of work rather than a new mechanism.

   HAG accelerates that path later. Coupling the desktop's first pixel to a
   validated GPU compute backend would stall the layer behind the hardest
   problem in the stack, and HAG itself says that backend does not exist yet.

### What the display rite costs, measured

The header is 40 bytes and the payload cap is 4,056, leaving 4,016 bytes of
pixels: **1,338 RGB8 pixels per call**. Measured against the real constants in
`anomalous-abi`, not estimated.

Dividing a 786,432-pixel frame by that gives 588, and **588 is unreachable**.
A patch is a rectangle, so at 1024 wide exactly one row fits and 314 pixels of
every payload go unused; cutting the other way does not help, because a two-row
band needs a width of 669 or less and 1024 takes two of them, and a three-row
band needs 446 and 1024 takes three. Every rectangular tiling of that frame
costs 768 pieces.

So the cost is **one call per row of damage**, for any width between 670 and
1,338 pixels, and a full 1024 by 768 redraw is **768 calls** moving 2.3 MB
through a 4 KiB mailbox. The packing figure was a lower bound mistaken for a
cost. Both numbers are now asserted by `oculus-painting-smoke`, which is also
what will notice first if the capacity mirrored into Matrix ever drifts from
the kernel's.

That looks disqualifying and mostly is not, and the reason is the damage model.
A full redraw happens on the first frame and on a mode change. Everything after
is a region: a clock atom repainting is perhaps 100 by 40 pixels, which is three
calls, and collapsing a pane damages that pane and nothing else -- the lattice
proof requires exactly that. The cap bites on the rare case and is close to
free on the common one, so it is not a reason to delay the first visible
desktop.

It is still the right thing to fix, and it is the same mechanism as a device
grant: a bounded region the kernel already owns, accounted against a budget,
written into directly by the program, with a present call that names a
rectangle and moves no pixel bytes through the mailbox. Sequenced after the
seam is connected, so that it is an optimisation against something working
rather than a prerequisite for anything.

## Consequences

The order is deliberate and the early steps are cheap. A `no_std` budget core
and a transport trait are both small, both testable without hardware, and both
unblock everything after them. The kernel work -- discovery, a governed grant,
submission, completion -- is real kernel development, and is expected: the
layers are being built while the kernel is.

The honest near-term outcome is that **Anomalous will draw its desktop in
software before HAG draws anything.** That is the right trade. Decision 5 is
what keeps the windowing layer moving, and it means the first visible desktop
proves the lattice, the damage model and the present path, with acceleration as
a later substitution behind a seam that already exists.

What this costs is that HAG grows a second backend before its first one can
execute compute, which looks like building breadth on an unfinished base. The
alternative is worse: an Anomalous port designed after the Linux one has
hardened around Linux assumptions is a port that fights them, and the trait in
decision 2 is cheapest to introduce while there is exactly one implementation
to put behind it.

The security posture changes in a way that must be stated plainly. Today the
kernel exposes no device grants at all, and that is a strong, simple property.
After this it exposes a governed one, which is weaker and more useful. The
proof obligation moves with it: refusing by default, requiring attendance, and
bounding every grant to a window the kernel already owns are not
implementation details here -- they are the reason the change is acceptable.

## What drawing from Ny still owes

A Ny vessel can now paint: `anomalous_rite_display_fill` takes a rectangle and
a colour, and `ny-vessel-smoke`'s drawing run proves it end to end, every pixel
compared rather than the leading bytes.

It takes a colour and not a buffer of pixels, and that is a limit with a cause
rather than a shortcut. **No array has ever crossed `@interop` in this tree** --
every declared host symbol takes `i64` or `text` and nothing else -- so a pixel
buffer means deciding an array interop ABI, and deciding it in assembly as a
side effect of wanting to draw is how a layout gets guessed and silently
corrupts. Ny also has no idiomatic way to build arbitrary bytes as a `text`:
`eidolon` carries pixels as `array<i32>`, which is the answer to what the
language does, and it is not `text`. An entry taking pixels as text would have
been unreachable from Ny while looking perfectly reachable, which is this
project's recurring failure and not a thing to add another instance of.

So the general path is owed, and it is owed in this order:

1. **An array interop ABI**, stated rather than inferred: the layout Ny gives a
   `array<i32>` at a host boundary, whether the callee may hold it past the
   call, and who owns the storage. This is its own decision and deserves its
   own record.
2. **A packing step**, because the kernel wants tightly packed RGB8 and an
   `array<i32>` is four bytes an element. Whether Ny narrows or the binding
   packs is part of (1).
3. **A presentation surface**, after both: a bounded, accounted, kernel-owned
   region written into directly, with a present call that moves no pixels
   through the mailbox at all. At one call per row of damage the mailbox path
   is survivable for the flat chrome most repaints are, and it is the wrong
   shape for a photograph.

Until (1) exists, a flat fill is the honest capability, and it is the shape of
most repaints anyway: a cleared pane, a window background, flat chrome.
