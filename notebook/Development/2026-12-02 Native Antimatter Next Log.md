# Native Antimatter Next checkpoint

[ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md)
records the native-first direction. The
[Linux pause](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
records the branch and commit to resume.

## Linux application reference

The existing Antimatter Next terminal release passed its relocated package
test with a disposable state directory. The test served the bundled renderer,
saved setup and workspace files, and recovered the workspace on restart.
It exercised the Linux browser service. The desktop WebView was outside
that run.

The pinned NIL SDK parser read both unchanged v3 editions. The server is
2,944,609 bytes with 1,165 functions and 156 distinct interop targets. The
desktop is 640,949 bytes with 502 functions and 127 distinct interop targets.
Both contain zero authored context annotations. The server references
files, sockets, processes, entropy and keyring operations. The desktop
references 12 WebView operations, including navigation, event polling,
script evaluation and folder selection. These counts describe call sites
in the artifacts.

The tested server SHA-256 is
`8970f2dfe1cf907dbce108fb310f79a3fe361c807867d1fbe6b7735045d7eb95`.
The desktop SHA-256 is
`57d6de76c0b4f6324aee8ed028e81ef98a9d58da39a8d53087567baef8d38175`.
The exact static inventories and their reproduction commands are in
`work/native-antimatter-next-2026-12-02/nil-inventory` in the test workspace.

## Native SDK and ABI

`make ny-vessel-smoke` compiles the existing Ny vessel alongside a Matrix
book. The pinned SDK assembles the edition for `__ny_entry` and links its
freestanding runtime archive. The build checks that the Matrix paragraph
concatenates text and that Ny calls it between its yield and final console
call. The relocatable object imports the same 12 symbols as the earlier
Ny-only vessel. The mixed payload uses 4,576 bytes of its two RX pages.
Independent disassembly confirms the input pointer is retained across the
yield and handed to Matrix. The resulting text goes directly to the next
console call.

The guest delivers 11 input bytes to Ny. Ny retains them across a yield,
passes them to Matrix, and submits the exact 21-byte answer through the
native console rite. The kernel checks the copied reply and its presence
in the runtime arena. The speaking run exits 42. The deliberate allocator
failure takes the existing failure and exit path with code 70. Both runs
restore every owned frame, mapping, task and channel. The serial oracle
requires Matrix attribution for the third write and rejects the earlier
Ny-only record.

The final image passed QEMU under TCG with Nehalem and under KVM with the
host CPU at 96 and 320 MiB. Its SHA-256 is
`bb359fd8dee44659490b78e2dbcb6bfdc057e28ce35a974bfb1620a1f635b4a8`.
The final build reproduced the earlier guest object and serial transcripts
byte for byte. The smoke and all four final boot transcripts are in the
`final-mixed-vessel` directory of the test workspace.

All 18 repository checks passed, including `make check`, normal-image
exclusion, native manifest admission and the mixed-language smoke. The
native manifest loader admitted four packages and refused six at both
memory sizes, then restored all resources. Opening the VirtualBox driver
returned permission denied.

## Next interpreter checkpoint

The mixed vessel exercises the SDK's freestanding native object route.
The userspace interpreter remains the application route. The current host
candidate matches 21 of 45 invocations from 15 of 38 roots. The next retained
edition is `cross-book-extension.matrix`. It needs text record fields,
validation of an empty concrete class declaration against its record layout,
and boolean output through the existing console builtin. The reference
returns zero and writes `40\n1\n0\ntitlebar at 2\n14\n49\n`.

All 90 retained candidate receipts reproduced byte for byte across raw
validation and production admission. Production admission refused all
45 inputs. The Antimatter release's hosted SDK at `9b06495` passed its
39-fixture Matrix suite, which includes the newer `guide-queries-patterns`
case. Keep both corpus versions identified in subsequent qualification.

After the corpus passes, the first application-facing run can use the shared
Antimatter Next first-run setup response and compare its bytes against the
Linux `setup:get` result. The complete bundle also needs v3 edition
admission at application size, native capability bindings and a desktop
provider for the existing renderer.
