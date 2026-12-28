# Guest drawer and shortcut lookup

The [drawer decision](../../docs/adr/0248-project-one-drawer-into-the-guest.md)
describes the placement rule. Use the [guest controls](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous)
to try it interactively. The default is the right edge at 75%.

## Observations

The strict NIL VM exercised every anchor from 0 through 1000 on all four
edges. Moving a side anchor from 500 to 499 removed the independent handle
and placed a single tray beside Activity. Changing the edge preserved
the anchor. Disabling the slide opened the panel in one frame.

All 28 drawer scanouts matched byte for byte on QEMU KVM and TCG.
The [guest test](../../scripts/uniscreen-smoke.py) exercised both a drag on
the preview and a separate slider drag. It moved the pointer from a menu
row to the UNIBAR copy of Reactor while holding the button. Releasing it
left the original menu open. A click on the old edge did nothing after
folding. A drag outside the panel dismissed it without moving a card.

The drawer uses the first letter slot of the second shortcut bank. The
guest rejected M because particle motion already used it. After assigning
J, the palette found the drawer under `key j` and no action under `key d`.
The VM also checked Y alongside Ctrl+Y, then reset both banks.

Against the previous still Lambda fixture, the opening desk changed in
exactly 112 pixels, all in the 4 × 28 handle. The plain light and dark
surfaces and the drag fixture had the same difference. These comparisons
cover the guest at 1024 × 768.

## Build

Run `make uniscreen-drawer-smoke` using the host SDK. Run
`make uniscreen-smoke` with `ANOMALOUS_QEMU_ACCEL=kvm` and `tcg`.
The [development guide](../../docs/development-guide.md) covers capturing
the PPM files. The workspace service was 206,048 bytes and the staged
kernel was 339,968 bytes of the 393,216-byte budget. A separate source
tree using the pinned Vesper packages produced the same image as the
interactive build. Its SHA-256 was
`429a5e40735a844b4678871efbbad71097dc070de5ba0adb099c2aaea5e77cb8`.

Settings and key overrides remain session-local. The QEMU image uses
Oculus CPU composition and the Threshold framebuffer. This change adds
no firmware dependency or device operation.
