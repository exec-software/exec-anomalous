# Uniscreen on the workspace development ABI

This entry records the first build. See [Vesper and Oculus](2026-12-27%20Vesper%20and%20Oculus.md)
for the later display observation, layers, outline renderer and measurements.

The [first guest profile](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous)
uses the existing workspace feature and a separately linked service.
`make uniscreen-run` boots a private copy. The normal disk, earlier
`workspace-run` entry and the Linux presenter remain separate.

## What lives where

* Ny owns both desk records, live controls, presentation, input capture,
  hit testing, the command filter and shortcut map. The Linux and guest
  presenters share [command metadata](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/lambda/desk_actions.ny)
  and the [Matrix edge calculation](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/lattice/stage-edges.mat).
  The guest compiles without a host standard library. It currently has
  four built-in instruments and two slots per desk.
* The Rust additions extend the existing workspace transport and xtask
  admission path. This service already owns the assembly gate, copied
  mailbox records, private memory layout, physical input decoder and
  ordered RGB8 submission. Reusing that owner keeps raw pointers and
  register conventions outside the desktop code. Its six private callbacks
  read bounded static text, stage rectangles, lines and font masks, present
  a complete frame and wait for input. The rasterizer replays at most 1,792
  primitives into one 3,072-byte row. The presenter gets no framebuffer
  address. No kernel changes, grants or public SDK extensions were needed.
* The boot profile does not qualify the hosted Dimension store, Lambda
  application runtime, media providers, or a graphics driver. The guest
  reads real input and layout values. It has no clock or monitor provider.
  Reduced idle work comes from waiting for input. The field moves on events.

## Observations

The first combined build reached the guest and withdrew before its first
frame. The pinned assembler used `movaps` to copy a long list of integer
arguments. The workspace development profile does not enable those
registers. Separate instrument calls now fit the integer argument registers.
The build checks final disassembly for vector register operands alongside
the normal ELF bounds, permissions, checked imports and strong failure hook.

On 2026-12-27 the successful build had 77,482 executable segment bytes and
22,593 bytes in its private writable segment. Both QEMU KVM and TCG runs
observed 62 whole-frame acknowledgements across two sessions. The headless
test checked scanout after a drag, cancellation on switch, query filtering,
split, Home, restore, staging, Reactor placement, a shortcut collision and
change, and theme selection. It returned to the shell with resources
restored, entered `desktop`, compared the entire first frame byte for byte,
then checked pointer cancellation, split activation and the Display page.
Rebuilding the guest left the previous workspace image checksum unchanged.

The standard check recipe ran in parallel groups in isolated source copies
with the pinned loader fixtures. The ELF loader lint group required a local
`elf-application-image` dependency and passed after rebuilding it in that
copy. All 15 baseline boot and exclusion targets passed. Separate checks
covered the guest build guard and both presenters. The hosted adapter now
handles both Peak signatures and initializes history through Lambda's
desktop constructor so transient Home state follows that checkout.
