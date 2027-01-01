# Native execution and compatibility readiness

## Darwin x86-64 boot evidence (2026-12-29)

All six Darwin profiles boot without a NIC. Require 14 boot records.
After `kernel.memory.ready`, the network probe must report an absent
device. Between `boot.ready` and `kernel.interrupts.ready`, require
the armed, question, clock, expiry and renewal reports in that order.
No line is published and no address or lease is acquired. The clock
must advance and the single timed packet must expire after its wait
budget. Check these records before verifying the eight shared boot
records and the profile-specific application events.

For profiles that predate the network reports, offline replay also
accepts archived logs with exactly the earlier eight-record boot
sequence. A partial network sequence is invalid. Returning C programs
always require all 14 boot records.

## Darwin C process inputs (2026-12-31)

[ADR 0399](../../docs/adr/0399-pass-explicit-inputs-to-darwin-main.md)
extends only the returning C entry convention. When present, the
single `opt/anomalous-darwin-process` firmware file is 552 bytes.
The first eight bytes give the input length in little-endian order.
The next 32 bytes hold the raw SHA-256 of exactly that many input
bytes. Require 1 to 512 input bytes and zero padding to the end.
Reject a malformed descriptor, including on a no-input launch.

Each record ends with one LF, including the last. All other bytes
must be printable ASCII (0x20 through 0x7e). Require one to eight
`arg=VALUE` records followed by zero to eight `env=NAME=VALUE`
records. Argument zero must be nonempty. Preserve every other value
literally, including empty strings, spaces and equals signs. Names
must match `[A-Za-z_][A-Za-z_0-9]*` and be unique by byte equality.
Do not inherit host values or derive a name from the program path.

Let B be the mapped stack base, 8,192 bytes below the initial RSP.
Reserve [B, B + 656) for launch data. Store eight-byte little-endian
guest pointers to each argument at B, followed by a null pointer.
Store the environment vector immediately after that terminator, with
its own null pointer even when empty. Pack NUL-terminated arguments
and then complete `NAME=VALUE` strings starting at B + 144. Zero all
unused bytes. Verify the copy before task commitment. At entry set
EDI to argc, RSI to B and RDX to B + 8 × (argc + 1). Require RSP at
or above B + 656 on every observed caller frame. Preserve all other
stack checks and the original mapping and lease counts.

With explicit input require one `process` event immediately after
`initialized`, with numeric `argc`, `envc`, `bytes` and lowercase hex
`sha256` for the launch file. Check all four against the specified
input independently of the executable digest. Require 23 + 2N
records for N writes. Without input keep the original register state,
stack and 22 + 2N record rule for returning clients. Reject a process
event in any earlier launch.

## Returning Darwin C main (2026-12-30)

[ADR 0368](../../docs/adr/0368-run-a-returning-darwin-c-main.md) adds
a second entry convention to image discovery. Select it from the
resolved initializer and call instructions before execution. Require
the shim to clear R12 and R13 after the initializers and before the
direct call into C. The compiler can use these registers inside main.
Require a transfer of EAX into EDI after main returns and a call via
the resolved `__exit` slot followed by a trap. Check the
constant section's declared byte or 16-byte alignment against the file
offset. Require 1 to 256 data bytes and a trailing NUL.

[ADR 0375](../../docs/adr/0375-resume-a-darwin-caller-after-each-write.md)
extends this convention to one through eight writes to descriptor 1.
Let `L` be the payload length excluding only the final NUL and `C` the
total number of bytes accepted so far. Start with `C = 0`. Require the
next buffer address to be the payload base plus `C % L`. Require
`1 <= count <= min(L - C % L, 256 - C)`. Compare the actual bytes with
that slice. Each successful reply must return the count with zero
secondary value and clear carry. Advance `C` only after validating
the reply and the resumed frame. At exit require `C > 0` and `C % L = 0`.

Check each call through the write stub, the live bindings, guard,
initializer marker and zero errno. The write stack pointer must lie
below the shim slot 40 bytes below the initial stack top. That slot
holds the address following the call to main. At exit the stack pointer
must equal the slot address and the slot must hold the address following
the exit call, seven bytes later. Require status zero.

After the 14 boot records require `ready`, `discovered`, `bound` and
`initialized`, then one `held` and `write` pair per call, followed by
`returned`, `exit`, `runtime` and `passed`. For N writes require
22 + 2N records, N + 1 traps, N replies, one exit and full resource
restoration. Resolve both return addresses from the supplied file for
replay. Require caller `c11-main`, zero errno before and after the
writes and no error sample. The two live runs must agree on the
sequence of write lengths as well as the complete byte stream.

## Darwin x86-64 image discovery (2026-12-28)

The opt-in profile from [ADR 0314](../../docs/adr/0314-discover-darwin-images-at-boot.md)
requires one copy of each startup dylib and no embedded client.
`opt/anomalous-darwin-info` is an eight-byte little-endian file length
and 32 raw SHA-256 bytes. `opt/anomalous-darwin-client` must contain
exactly the indicated 8,193 to 12,288 bytes. Require a matching digest
and complete structural admission before publishing the caller. Missing,
ambiguous, malformed or inconsistent inputs fail closed.

Match the two authenticated providers by exact catalog identity.
The executable uses two or three ordered import slots. Bindings must
resolve its Ny function in reply even when reply appears only as a
transitive dependency. Read the executable entry, code, stubs and
constant ranges from the image. For the client text section require
an alignment exponent of 0 or 4 and an offset that satisfies the
corresponding alignment. Resolve a separate RX page and
read-only NX page per image within one 2 MiB window above the 4 GiB
reservation. Leave the preferred base, gaps and link edits unmapped.
Preserve the startup profile's stack, guard pages and authority.

The seed equals eight times the free 4 KiB frame count rounded up in
groups of 2,048. In pages above 4 GiB the offsets are
`1 + seed % 167`, `171 + (3 * seed) % 163` and `341 + (5 * seed) % 157`.

| QEMU RAM | Client | Bindings | Reply |
| --- | --- | --- | --- |
| 96 MiB | `0x100061000` | `0x100128000` | `0x10015e000` |
| 320 MiB | `0x10009a000` | `0x10013c000` | `0x100173000` |

Run reply before bindings. For the original refusal and retry clients,
validate the live fixups, shim words, aligned stack and saved call
site through the expected stub and slot at all three traps.
The observed errno sequence
must be 0, 9, 9. Compare stdout to the ten bytes preceding the single
terminating NUL in the client constant. Require status zero and full
resource restoration. Log replay requires the original program and the
two providers. The 24 records include the client digest, placements,
dependency and import counts, exact bindings and initialized addresses.
Reject a swapped program, a stale placement or any missing or extra field.

## Darwin x86-64 library startup (2026-12-28)

The opt-in `darwin_startup_test` profile admits the complete 8,568-byte
executable, 8,632-byte bindings library and 8,584-byte reply library
from [ADR 0313](../../docs/adr/0313-initialize-darwin-library-dependencies.md).
The executable starts at `0x1000003f8`. Each image contributes one RX page
followed by one read-only NX page. The kernel copies the original pages
and applies the following fixups before activating the caller.

| Operation | User slot | Resolved address |
| --- | --- | --- |
| Client binds `__exit` | `0x100001000` | `0x1000033a7` |
| Client binds `___error` | `0x100001008` | `0x100006340` |
| Client binds `_write` | `0x100001010` | `0x100003378` |
| Bindings imports the Ny result function | `0x100004000` | `0x100006350` |
| Reply rebases its constant pointer | `0x100007000` | `0x1000063b0` |

The link-edit pages at `0x100002000`, `0x100005000` and `0x100008000`
stay unmapped. The five half-open return intervals are
`[0x1000003f8, 0x1000004de)`, `[0x100003378, 0x1000033e2)`,
`[0x1000033e4, 0x1000033ea)`, `[0x100006340, 0x10000634b)` and
`[0x100006350, 0x1000063ac)`. The caller owns seven mappings, including
its guarded two-page stack. Together the caller and veil account for
28 data frames, 18 table frames and 14 bound leases.

The shim calls reply at `0x100006386` through R12, then bindings at
`0x1000033bf` through R13. The stack word at `0x7ffeffeffff8` must
advance from zero to `0x7265706c79000001` and then to
`0x626f756e64000002`. C starts only after the final comparison.
Every trap must preserve the five resolved words and final marker
with R12 and R13 clear. The C frame continuations are `0x10000046b`,
`0x10000049b` and `0x1000004cc`. Both writes use the buffer at
`0x1000004de` and resume at `0x10000338d`. Exit saves `0x1000033bd`
and never returns.

Require 23 records. The `bound` event follows `ready`. The
`initialized` event reports the observed marker and checked library
addresses before the first write result. The `runtime` event identifies
`c11-startup` with the same signed results and errno sequence as the
static C client. Exit status must be zero and all resources restored.

## Darwin x86-64 dynamic linking (2026-12-28)

The opt-in `darwin_dynamic_test` profile admits one 8,568-byte
`MH_EXECUTE` and one 4,424-byte `MH_DYLIB`. The binding plan must
match the executable's `LC_MAIN` entry at `0x1000003c0`, one dependency
and three eager chained imports. The kernel places the dylib at
`0x100003000` and resolves targets from its export trie.

| Import | Read-only slot | Function address |
| --- | --- | --- |
| `__exit` | `0x100001000` | `0x10000323f` |
| `___error` | `0x100001008` | `0x100003257` |
| `_write` | `0x100001010` | `0x100003210` |

The caller owns two separate RX pages, one read-only NX page for the
GOT and two writable NX stack pages. Its return intervals are
`[0x1000003c0, 0x10000046f)`, `[0x100000470, 0x100000482)` and
`[0x100003210, 0x1000032a6)`. The client and veil together account for
25 data frames, 18 table frames and 11 bound leases while active.

The `bound` record follows `ready`. Each syscall must see the same
three live pointers. The message starts at `0x100000482`. Both writes
resume at `0x100003225` inside the dylib. The exit trap saves
`0x100003255`. The C frame records continuations at `0x10000040e`,
`0x10000043e` and `0x10000046f` with the same signed results and errno
sequence as the static C test. Exit never resumes the caller. The
`runtime` record identifies `c11-dynamic`. All leases must be released.
[ADR 0312](../../docs/adr/0312-bind-the-darwin-c-client-to-a-dylib.md)
limits admission to this pair and grants no further calls.

## Darwin x86-64 C consumer (2026-12-28)

The `darwin_c_test` profile admits one 1,025-byte static Mach-O. Clang
compiles the public Dimension C11 client against its own header. LLD
resolves the three Mach-O imports against the Anomalous archive. The
guest enters the startup routine at `0x1000002b0` with the same stack
and task isolation as the assembly runtime test. The shim reserves the
errno slot and calls the compiled consumer.

| Trap | Caller return PC | Previous signed result | errno |
| --- | --- | ---: | ---: |
| Invalid write | `0x1000002fe` | 0 | 0 |
| Stdout retry | `0x10000032e` | -1 | 9 |
| Exit | `0x10000035f` | 10 | 9 |

Both writes resume inside the binding at `0x100000374`. Both enter
with carry clear. The ten-byte buffer begins at `0x1000003f6`.
The kernel checks the original C frame, errno pointer in R14, result at
RBP minus 24 and guard. A return from the client traps. A successful
trace includes `"caller":"c11"` on the runtime record and reports one
non-returning exit with all resources restored. This proves one C
consumer with fixed compiler output. Dynamic loading and multi-threaded
errno storage remain open. See [ADR 0311](../../docs/adr/0311-run-the-darwin-dimension-c-consumer.md).

## Darwin x86-64 static runtime (2026-12-28)

The opt-in `darwin_runtime_test` profile selects the same supervision,
separate Ny veil and teardown as the raw test below. It admits one
768-byte project-built Mach-O. The application links the Darwin dimension
and calls `write`, `__error` and `_exit`. Trap replies retain the raw BSD
contract. Only the library converts the error to a signed -1 and stores
the positive error number in the caller's private stack.

| At entry to the trap | Saved caller return address | Previous result | errno |
| --- | --- | --- | --- |
| Invalid write | `0x10000019a` | 0 | 0 |
| Stdout retry | `0x1000001cc` | -1 | 9 |
| Exit | `0x1000001f8` | 10 | 9 |

Both writes resume in the library at `0x100000255`. Exit must never
resume at `0x100000286`. The guest and kernel check the errno pointer
at `0x7ffeffeffff0` and the adjacent guard. The runtime transcript must
report the observed results and errors between exit and successful
restoration. The raw transcript must omit that record. This proves one
thread with one fixed stack. The [public C declaration](https://github.com/exec-software/exec-anomalous-dimension/blob/99369ad68112ac3aaf28549eae61a2432e28a16b/code/interop/darwin/open.h)
is exercised separately above. This profile uses assembly. See
[ADR 0310](../../docs/adr/0310-link-an-independent-darwin-runtime.md).

## Static Darwin x86-64 guest (2026-12-28)

The standalone `darwin_application_test` profile admits the project's
446-byte Mach-O executable. A 4 GiB user reservation precedes its single
read-execute page. A separate user task runs the Ny service. The caller
uses SYSCALL, the service uses a native gate, and the scheduler binds
each request to the blocked caller and the selected service. The two
tasks share no user mappings.

The caller must observe a failed write to descriptor -1 followed by a
successful write to stdout using the same ten-byte buffer. On the first
return it checks carry set, RAX = 9 and RDX unchanged at 10. The caller
reuses RSI and RDX for the retry. On the second return it checks carry
clear, RAX = 10 and RDX = 0. An unexpected value traps before the next
call. Each write enters with the opposite carry. The kernel compares all
22 saved frame words before each return. Only RAX and carry may change
on failure. Success may also update RDX. The rejected call contributes
no bytes.

The exit call retires both tasks without returning to userspace. Successful
completion requires restoration of the bootstrap page tree, CPU state,
frame counts, leases, scheduler and task ownership. The normal kernel
excludes this test. [ADR 0308](../../docs/adr/0308-run-a-static-darwin-program-through-a-ny-veil.md)
defines the guest boundary and [ADR 0309](../../docs/adr/0309-check-darwin-bsd-replies-in-the-caller.md)
defines the two replies. General descriptor handling, external program
loading and dynamic linking remain open.

## Android 16 linker allocator name (2027-01-01)

The pinned x86-64 `linker64` runs 21 times per boot at 96 and 320 MiB
with the API 35 PIE mapped alongside it. The first four launches hold
`ARCH_SET_FS`, `getpid`, `mmap` and `set_tid_address` respectively.

The fifth launch registers the aligned four-byte word at `0x6019d098`
in the original writable interpreter region. The call returns the same
thread ID as the earlier `gettid`. The observer holds a second `gettid`.
The sixth launch returns 1 from that call as well and holds
`faccessat(AT_FDCWD, "/dev/urandom", R_OK)`.

The seventh launch reads all 13 bytes of the pathname, including its
terminating zero, from the original read-only interpreter image. The
observer returns 0 for the exact fixture. The linker requests 40 bytes
with `getrandom` and `GRND_NONBLOCK`. That launch ends at the request.

The eighth launch also returns 40 from that call. Operation 42 proposes
the exact stack destination. After the observer confirms the byte count,
the supervisor draws five words from guest RDRAND, checks the write
by reading it back and clears its temporary buffers. An unavailable
source stops this test before any write. The guest opens no device.
The next request, a private anonymous read/write `mmap` for 1,104 bytes,
stays pending. See [ADR 0237](../../docs/adr/0237-supply-the-android-linker-entropy-request.md)
for the source's trust limits.

The ninth launch returns `0x140000000` from that mapping request.
The new page is writable, non-executable and zeroed across all
4,096 bytes. The 12 KiB thread allocation remains at `0x100000000`.
Bionic next calls `prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME, ...)` with
the new address, length 1,104 and the name `arc4random data`. The
observer holds this call. The supervisor withdraws the new page before
releasing the thread allocation.

The tenth launch names the second allocation and returns zero after
rejecting a nonzero completion. Bionic initializes its stack guard.
The supervisor verifies that word against the original writable image
and checks all remaining TCB bytes. The next request is
`sched_getscheduler(0)`. The caller remains suspended until retirement.
Only the first argument is exposed. The complete private frame is
checked before the transcript omits unrelated registers.

The eleventh launch first refuses a result of 1, then returns
`SCHED_OTHER` (0) for the same request. This is a fixed policy for the
test thread. The live name follows the next call ticket and the
supervisor checks the stack guard again. Bionic requests a private
anonymous read/write mapping for 49,152 bytes. The observer holds this
third `mmap` with all six arguments visible. No stack pages are added.

The twelfth launch returns `0x180000000` for the third allocation.
The twelve pages start zeroed, writable and non-executable. Both
earlier mappings remain live. Bionic calls
`mprotect(0x180000000, 16384, PROT_NONE)`. The observer receives three
arguments. The supervisor leaves the protection request unanswered
and withdraws the allocations in reverse order.

The thirteenth launch rejects result 1 on that same protection request.
After the zero reply, the first four pages are absent from the caller's
page table. The remaining eight retain their original backing, write
permission and execution restriction. The supervisor rejects copies
into or out of the guard, including the seam, and validates the suffix.
The observer receives two inputs for `sigaltstack(0x7fff0000e930, NULL)`.
It holds that call without registering a signal stack. All twelve pages
remain owned through withdrawal.

The fourteenth launch delivers the 24-byte descriptor once. The
observer checks a base of `0x180004000`, zero flags and a size of
32,768 bytes. A proposed result of 1 leaves registration pending.
Under the prepared reply the supervisor rereads the descriptor and
validates the guard, writable suffix and exact thread. A zero reply
registers the stack for that thread.

Bionic requests `prctl` with five arguments to name the same range
`thread signal stack`. The supervisor rechecks the active binding and
the page permissions before retiring the thread. The name request
remains pending. Signal delivery, replacement and disabling remain open.

The fifteenth launch refuses result 1 on the naming request and then
returns zero. The supervisor reads all 20 bytes at `0x600089c6` under
the prepared reply, including the NUL. Only the registered suffix
receives the label. The guard and the original random-state label
remain in place. The next call revalidates the thread, both names and
the guarded allocation. Bionic requests
`mprotect(0x60180000, 40960, PROT_READ)` on its RELRO range. Three
inputs are visible. This call remains pending until retirement.

The sixteenth launch refuses result 1 on the protection request and
accepts zero for the same pending call. The supervisor verifies the
complete segment and compares the 40,960 relocated bytes before and
after removing write permission. All ten pages remain readable. Write
preflight fails on every page. The following writable load begins at
`0x6018c000` after a two-page gap. Its first and last pages still
accept write preflight.

Bionic calls `prctl` at sequence 17 to name the 114,688 bytes starting
at `0x6018d000` as `.bss`. This range excludes the initialized first
page. The observer holds all five arguments. The supervisor verifies
the protected contents, both earlier names, the registered stack and
the guard again. It restores the original write permissions after
retirement and before releasing any mapping.

The seventeenth launch refuses result 1 for the BSS name and then
returns zero on the same pending ticket. The supervisor derives the
28-page tail from the initialized source span and the writable load.
It verifies the five bytes at `0x6000d478`, including the terminating
zero. All 29 pages of that load must match the live snapshot taken
during refusal. Naming leaves the page permissions unchanged.

At sequence 18 Bionic requests `mprotect(0x60198000, 16384, PROT_READ)`
for `__dl___libc_globals`. The observer receives three inputs and holds
the request. The supervisor rechecks all three labels, the registered
word, alternate stack, guard and protected RELRO contents. All 29
data pages still accept write preflight. Retirement removes the BSS
name before restoring the earlier RELRO permissions.

The eighteenth launch applies three changes to the same four pages at
`0x60198000`. Sequences 18, 19 and 20 require `PROT_READ`, then
`PROT_READ | PROT_WRITE`, then `PROT_READ` again. Each time, the
supervisor refuses result 1 and commits zero on the same ticket. The
entire 29-page load must remain byte-identical while the caller is
suspended. After resumption only the protected ranges must retain the
saved contents. Initialization during the writable interval establishes
the new reference bytes for the final read-only interval.

The ten RELRO pages retain their separate protection. The twelve pages
below the globals and thirteen above them remain writable, including
the registered word at `0x6019d098`. The observer holds sequence 21,
`gettid()` (186), with all six argument slots zero in the request and
the projected frame. Retirement restores the globals before RELRO.

The nineteenth launch returns the registered ID at sequences 21 and 22.
Both calls enter at `0x600a39c6` with distinct stack pointers. Before
each reply, the supervisor refuses the observer's proposed ID of 2
without consuming the ticket. It rechecks the original registration
and live word on that ticket before returning 1. Each `thread_reply`
projects zero arguments and records the successor ticket.

Sequence 23 holds `mmap(NULL, 4096, 3, 0x22, -1, 0)` at `0x600bc678`.
The raw descriptor argument must be the zero-extended `0xffffffff`.
The guest retires this caller without publishing a fourth allocation.

The twentieth launch answers that request. The caller still owns its
thread storage, random state and guarded signal stack. The supervisor
refuses an 8 KiB proposal, a duplicate stage and a completion returning
the stack base. It then publishes one zeroed, writable, non-executable
page at `0x1c0000000`. This brings the caller to thirteen mappings.
The observer keeps three.

Sequence 24 holds `prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME, …)` at
`0x600bbe18`. The five arguments name the exact new page. The last
pointer selects `bionic_alloc_small_objects` and its terminating NUL
at `0x60009406`. The guest checks all 27 bytes. Replay checks the same
bytes against the retained interpreter and requires the unused argument
to be zero. No name is assigned. Teardown withdraws this page before
restoring the image permissions and releasing the three older mappings.

The [twenty-first launch](../../docs/adr/0409-name-bionics-first-allocator-page.md)
reaches the same naming request. The supervisor refuses result 1 and
preserves the ticket. Result 0 installs the label for the exact first
page and advances the three older name bindings. Bionic can now use
the page. The next request must see the original label bytes, the same
writable page with inaccessible neighbours and the guarded stack.

Sequence 25 repeats the six arguments of sequence 23 at the same
instruction and stack pointer. The new ticket is distinct. The guest
holds this request and withdraws the named page before restoring the
image permissions. No second page is staged. The 578 records must fit
within 576 KiB per boot and 4 KiB per record.

From the fifth launch onward the caller retains its thread pointer and
both links to the separate 12 KiB allocation. The registered word remains 1 until
the supervisor retires the registration. All three tasks retire and the
guest restores the original page tree and allocator counts. Shared
thread exit and futex wakeups remain untested.

The freestanding NDK entry and the four-image host plan remain separate
tests. Only the stock emulator has reached the dynamic program's entry
point and printed its 21 bytes. General process management, library
loading, APKs and framework services remain open.

[ADR 0212](../../docs/adr/0212-start-android-with-the-native-ndk.md) ·
[ADR 0213](../../docs/adr/0213-observe-the-android-linker-first-call.md) ·
[ADR 0231](../../docs/adr/0231-install-the-android-linker-thread-pointer.md) ·
[ADR 0232](../../docs/adr/0232-return-the-android-initial-thread-identity.md) ·
[ADR 0233](../../docs/adr/0233-map-the-android-linker-thread-storage.md) ·
[ADR 0234](../../docs/adr/0234-register-the-android-linker-exit-word.md) ·
[ADR 0236](../../docs/adr/0236-check-the-android-linker-device-path.md) ·
[ADR 0237](../../docs/adr/0237-supply-the-android-linker-entropy-request.md) ·
[ADR 0238](../../docs/adr/0238-map-the-android-linker-random-state.md) ·
[ADR 0261](../../docs/adr/0261-name-the-android-linker-random-state.md) ·
[ADR 0262](../../docs/adr/0262-return-the-android-linker-scheduling-policy.md) ·
[ADR 0263](../../docs/adr/0263-map-the-android-linker-additional-stacks.md) ·
[ADR 0267](../../docs/adr/0267-protect-the-android-linker-stack-prefix.md) ·
[ADR 0270](../../docs/adr/0270-register-the-android-linker-signal-stack.md) ·
[ADR 0272](../../docs/adr/0272-name-the-android-linker-signal-stack.md) ·
[ADR 0277](../../docs/adr/0277-protect-the-android-linker-relro-pages.md) ·
[ADR 0279](../../docs/adr/0279-name-the-android-linker-bss.md) ·
[ADR 0366](../../docs/adr/0366-protect-bionic-libc-globals.md) ·
[ADR 0367](../../docs/adr/0367-recheck-bionic-thread-identity.md) ·
[ADR 0411](../../docs/adr/0411-map-bionics-first-allocator-page.md) ·
[ADR 0409](../../docs/adr/0409-name-bionics-first-allocator-page.md) ·
[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/f7265c40ccaa48bd3a78aec7cb1586e76c68e266/README.md) ·
[Measurements](../../notebook/Development/2027-01-01%20Android%20Linker%20Allocator%20Name.md)

## Pinned Linux cat input and output (2026-12-25)

[ADR 0211](../../docs/adr/0211-copy-linux-standard-input-through-cat.md) adds
the third unchanged executable. The same `/usr/bin/cat` launch reads
13 bytes in one run and four in another. The veil supplies the file
status and contents. The supervisor validates the full 128 KiB request
inside the existing 1 MiB allocation and commits only the returned bytes.
It verifies that a new write request reads those bytes from the caller.
The next read returns zero. Both runs close all three standard streams
and exit at call 41 without resuming the caller.

The [guest log](../../notebook/Development/2026-12-25%20Linux%20Cat%20Input%20Log.md)
covers the two captures and the seven earlier stopping points. Each
completed launch has one nonempty read and one full write. Multiple
chunks, general file access and interactive input remain open.

## Pinned Linux echo output and exit (2026-12-21)

[ADR 0207](../../docs/adr/0207-sample-monotonic-time-for-linux-echo.md) gives
the second executable its own launch and verifier. The unchanged echo
program reaches entry at `0x40003010` and `main` at `0x400024d0`. After
the stack limits, libc receives `-ENOSYS` for its entropy probe. Two
independent monotonic clock replies update the same 16 bytes of the
caller stack. The second reply requires the first commit and a fresh
sample. The verifier checks the tick conversion, both byte sequences
and time order within the boot.

[ADR 0208](../../docs/adr/0208-preserve-the-linux-echo-break-on-refused-growth.md)
adds two clean launches. The query at call 29 and the refused 33-page
extension at call 30 both return the break delivered at call 1. These
scalar replies leave the memory map unchanged. Scenario 26 stops at
`mmap(0, 1048576, 3, 0x22, 0xffffffff, 0)` after 30 replies.

[ADR 0209](../../docs/adr/0209-back-the-linux-echo-allocation.md) adds scenario
27. The veil recognizes that exact request and the supervisor backs the
reply with 256 zeroed pages at `0x180000000`. The earlier thread pages
and libc mappings stay live. Libc writes to the new allocation and
reaches `fstat(1, 0x7fff0000faf0)`. The supervisor leaves that request
pending and retires the heap before the thread pages.
[Allocation log](../../notebook/Development/2026-12-21%20Linux%20Echo%20Mapping%20Log.md)

[ADR 0210](../../docs/adr/0210-capture-linux-echo-output-and-exit.md) adds
scenarios 28 through 31. The veil supplies the 144-byte status of a
captured output stream, then reads ten bytes from the caller's heap.
The supervisor checks a second read and commits the capture with the
write reply. The last launch closes descriptors 1 and 2 and requests
`exit_group(0)` at call 36. It receives 35 replies. The host prints
the captured line after both memory sizes agree. This establishes
observable output for one fixed argument. General stream I/O and the
Linux Antimatter bundle remain open.
[Output log](../../notebook/Development/2026-12-21%20Linux%20Echo%20Output%20Log.md)

## Pinned Linux program exit (2026-12-21)

[ADR 0206](../../docs/adr/0206-return-the-stack-limit-and-retire-the-linux-caller.md)
adds scenario 21. Libc receives both limits for the 64 KiB stack.
An independent QEMU execution trace shows the unchanged executable's
entry at `0x400019f0` and its `main` at `0x40001490`. The next observed
syscall is `exit_group(0)` in libc. The supervisor accepts that status
and retires the caller without a 26th return. The earlier stopping
points remain independently replayable.

The silent program remains an independent startup and exit regression.
[Guest log](../../notebook/Development/2026-12-21%20Linux%20True%20Exit%20Log.md)

## Pinned Linux launch protections (2026-12-21)

[ADR 0205](../../docs/adr/0205-protect-the-launched-linux-images.md)
adds scenarios 19 and 20. The loader now receives 24 replies. The three
successive `mprotect` calls leave four libc pages, one executable page and
two interpreter pages read-only on the same caller root. All seven
retain their physical frames. The last two interpreter pages stay
writable and the loader uses that permission after resuming.

The next observed syscall instruction is in libc at `0x10011d492`.
It asks for the current process's stack limit with
`prlimit64(0, RLIMIT_STACK, NULL, 0x7fff0000faa0)`. The supervisor retires
the tasks with that call pending. Entry into the main executable and a
Linux exit remain unobserved.
[Guest log](../../notebook/Development/2026-12-21%20Linux%20Loader%20Launch%20RELRO%20Log.md)

## Pinned Linux loader libc protection (2026-12-21)

[ADR 0204](../../docs/adr/0204-protect-the-relocated-libc-pages.md)
adds a nineteenth lifetime. Sequence 22 returns zero after the kernel
removes write access from four of six private libc pages. All six retain
their physical frames and relocated contents. The final two remain
writable. The loader then requests `mprotect(0x40005000, 4096, PROT_READ)`
on the executable. This request stays pending through supervised
retirement. The loader has yet to transfer control to the executable.
[Guest log](../../notebook/Development/2026-12-21%20Linux%20Loader%20Libc%20RELRO%20Log.md)

## Pinned Linux loader rseq fallback (2026-12-21)

[ADR 0203](../../docs/adr/0203-return-unavailable-for-the-loader-rseq-probe.md)
adds an eighteenth lifetime. The unchanged interpreter receives
`-ENOSYS` for `rseq` at sequence 21 and then asks to make four libc pages
read-only. The verifier distinguishes the committed error from the
identical result bits on the previous lifetime's unanswered call.
Scenario 17 retains that stop at sequence 22. Restartable sequences
remain unavailable.
[Guest log](../../notebook/Development/2026-12-21%20Linux%20Loader%20Rseq%20Log.md)

## Pinned Linux loader robust-list registration (2026-12-21)

[ADR 0202](../../docs/adr/0202-register-the-pinned-linux-loader-robust-list.md)
adds a seventeenth lifetime. The veil returns zero for
`set_robust_list(0x140001460, 24)` at sequence 20. The TID word and head
remain bound to separate spans on the caller's private page. The
interpreter issues `rseq(0x140001aa0, 32, 0, 0x53053053)` with FS still
at `0x140001180`. The supervisor retires both registrations under that
pending request before the page is released. No lock recovery or Linux
exit occurs. [Guest log](../../notebook/Development/2026-12-21%20Linux%20Loader%20Robust%20List%20Log.md)

## Frozen conversation baseline for Linux ELF (2026-12-21)

The original reader and the three-page keyboard replay are the native
comparison targets. Run `./djinn run -- native-renderer-comparison-smoke` with the
two provisioned Matrix packages. Exact comparison includes both refusal
bodies. A separate Linux host check requires the observed HTTP 400 and
422 responses. Twenty-five successful exchanges match the Linux service
byte for byte. The host supplies fixed answers during replay and runs
the model separately during live tests.

The stock guest WebView, full service and workspace remain open.
[ADR 0201](../../docs/adr/0201-freeze-antimatter-conversation-comparisons.md) ·
[Comparison log](../../notebook/Development/2026-12-21%20Antimatter%20Comparison%20Baseline%20Log.md)

## Native application target — Antimatter Next on Anomalous

[ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md) prioritizes the
NIL application on the native ABI and preserves the current Linux ELF
checkpoint. Native source delivery and semantic admission are qualified for
bounded editions. The host interpreter passes the unchanged Matrix
execution corpus. An opt-in native profile now executes admitted
profile-1 NIL editions in the guest and verifies task-bound console
output, the signed NIL result and resource cleanup.

The opt-in native vessel compiles Ny and Matrix together, receives session
input through the native rite ABI, yields and dispatches through Matrix before
publishing a checked console reply. The
[Native Antimatter Next Log](../../notebook/Development/2026-12-02%20Native%20Antimatter%20Next%20Log.md)
records the separate Linux application reference and guest proof.

## Continuing long Antimatter chats (2026-12-21)

Use `--threads` for all history controls and F9. With the editor closed,
F9 continues the selected local chat on the first unused higher page.
It copies the title, plain text draft and up to 15 recent messages
within a 3,072-byte content budget. The original page stays intact.
The new sidebar shows the source page. F7 and F8 revisit the saved
segments. Qwen3 receives context only after a new Ctrl+Enter post.

A single guest chat grew to 18,441 distinct message bytes across three
pages. Both engines recovered the chain. Linux matched all nine load
and autosave responses for the source and two snapshots of a continued
chat. The original ELF comparison still uses the read-only reader.
[ADR 0198](../../docs/adr/0198-continue-native-antimatter-threads.md) ·
[Continuation tests](../../notebook/Development/2026-12-21%20Native%20Antimatter%20Continuation%20Log.md)

## Paged Antimatter history (2026-12-21)

Use `--history` for the session controls and 25 independent pages on one
encrypted disk. At rest, press F7 or F8 to change pages and Ctrl+N to
create a chat. The sidebar shows the current page and its saved size.
Page 1 holds existing conversations and opens first on every boot.
After a save on any other page, use the history launcher for that
profile. Earlier modes reject the extended disk.

Each page fits a single 16,363-byte application document. Structural
limits may be reached earlier. Two guest histories with overlapping IDs
and revisions retained different titles, drafts and model exchanges.
Linux matched their load and autosave responses one page at a time.
The read-only ELF comparison remains unchanged.
[ADR 0197](../../docs/adr/0197-page-native-antimatter-history.md) ·
[History tests](../../notebook/Development/2026-12-21%20Native%20Antimatter%20History%20Log.md)

## Continuous Antimatter sessions (2026-12-21)

The interactive launcher keeps one QEMU window through repeated guest
requests. A version-5 renewal extends the eight-frame allowance while
preserving the current keyboard state, ID ordering, single device owner
and cumulative task accounting. Each task still retires before the guest
asks for the next action.

Use `--session` for streaming and conversation management. Ctrl+N adds a
chat. F3 edits the selected title. Creating or renaming a chat saves the
selection and preserves every draft. Only a Ctrl+Enter post can ask the
host model for a reply. The original reader remains available for ELF comparison.
The pinned Linux renderer drops unpinned empty chats on autosave if they
have no draft text. Anomalous keeps those chats.
[ADR 0196](../../docs/adr/0196-renew-native-antimatter-sessions.md) ·
[Session tests](../../notebook/Development/2026-12-21%20Native%20Antimatter%20Sessions%20Log.md)

## Streaming replies in the native Antimatter window (2026-12-21)

Use `--stream` to see an assistant answer as it arrives. Esc cancels
the preview and leaves the posted message on disk. The guest checks
each update against the active stream and only submits the accumulated
text to Matrix after an explicit finish. It verifies publication before
displaying **Answered**. A cold reopen cannot resume a cancelled reply.

The Linux launcher reuses its isolated CPU worker across successful
turns. The model modes supply the selected chat's
bounded context explicitly. The streamed two-turn snapshot matched
the whole-reply workload and stock Linux autosaves byte for byte.
Model execution remains on the host. The original ELF comparison
workload is unchanged.
[ADR 0195](../../docs/adr/0195-stream-native-assistant-previews.md) ·
[Streaming tests](../../notebook/Development/2026-12-21%20Native%20Antimatter%20Streaming%20Log.md)

## Native Antimatter conversations with local inference (2026-12-21)

In the opt-in `--inference` preview, Ctrl+Enter publishes a user message
and requests one reply. The Linux launcher passes recent messages from
that conversation to a local Qwen3-0.6B CPU worker. The guest checks
that the completion belongs to the pending turn, builds the assistant
update, runs the Matrix writer and an independent reader, and displays
the reply after durable publication. A failed call leaves the post intact.
Cold opening a profile cannot trigger another call.

The two-turn guest transcript survived encrypted cold boot, Linux
Antimatter Next load and two Linux autosaves byte for byte. The model,
full WebView and workspace remain on Linux. The original reader
comparison and Linux ELF checkpoint are unchanged.
[ADR 0194](../../docs/adr/0194-correlate-local-model-replies-with-native-posts.md) ·
[Reproduction and observations](../../notebook/Development/2026-12-21%20Native%20Antimatter%20Local%20Inference%20Log.md)

## Local Antimatter messages (2026-12-21)

The opt-in `--chat` guest accepts Ctrl+Enter for a local user message.
Method 8 carries no content. The guest appends the message and consumes
its draft in one Matrix update. It verifies the complete change against
the previous document before publication. A cold reopen recovers the
selected conversation, new transcript and unrelated drafts.

The reader and draft workloads remain independently selectable.
Local-only chat does not invoke a model. The Linux ELF checkpoint is unchanged.
[ADR 0193](../../docs/adr/0193-post-local-antimatter-messages.md) ·
[Reproduction and observations](../../notebook/Development/2026-12-21%20Native%20Antimatter%20Local%20Messages%20Log.md)

## Native Antimatter draft editing (2026-12-20)

The version-5 guest can edit a chat draft with its own keyboard and
framebuffer. A bodyless method 7 waits for local edits. The guest
reconciles a drafts-only proposal through Matrix and checks the thread
and text with the independent reader before durable publication.
A recoverable refusal keeps the text and cursor available for correction.

The optional `--edit` workload exercises cancellation, replacement,
editing a second chat and encrypted cold reopen on TCG and KVM. It
accepts a single line of up to 1,024 printable US ASCII bytes within
the shared document budget. The default reader comparison stays
unchanged. Sending messages and running the full application remain
separate milestones.
[ADR 0192](../../docs/adr/0192-edit-antimatter-drafts-from-the-guest-keyboard.md) ·
[Reproduction and observations](../../notebook/Development/2026-12-20%20Native%20Antimatter%20Draft%20Editing%20Log.md)

## Native Antimatter ELF comparison baseline (2026-12-20)

The version-5 guest executes the pinned Matrix conversation reconciler.
It retires the writer, checks the candidate through a separate NIL
reader and verifies the display projection before committing. The
canonical document can reach 16,363 bytes within the structural limits.
A standalone guest view displays the saved chats and handles keyboard
selection and scrolling without a WebView.

The reference self-test records an empty load, a save, an immediate
reload and a cold reopen, together with six frames and the logical
disk digest. KVM and TCG produced identical deterministic results.
Use an encrypted disposable volume for this comparison. The persistent
preview uses a separate Secret Service key for each volume.

In the interactive integration test, a Linux-hosted WebView sent a
message and the guest recovered the complete turn on a cold boot.
Local inference and the two-file example workspace run on Linux.
The full service, editable renderer and workspace still need guest
hosting to meet the application criterion in ADR 0131. ELF remains
paused at the registered task ID.
[ADR 0191](../../docs/adr/0191-qualify-the-native-antimatter-elf-baseline.md) ·
[Reproduction and observations](../../notebook/Development/2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md)

## Native Antimatter conversation persistence (2026-12-20)

The opt-in version-4 guest now serves five startup reads and saves
conversation changes from the unmodified Linux WebView. A native Rust
provider reconciles the update. The admitted profile-60 NIL reader
must return the result within 3,072 bytes before the controller writes
the private disk. Cold boots recovered the selected conversation and
draft with an empty Linux profile on both TCG and KVM.

The guest accepts up to 3,051 bytes of canonical state, subject to
reader limits. The Matrix save handler, the window host, workspaces
and inference remain separate work. The proof uses synthetic data
on an unencrypted disk with a single writer.
[ADR 0190](../../docs/adr/0190-qualify-native-antimatter-conversation-persistence.md) ·
[Qualification log](../../notebook/Development/2026-12-20%20Native%20Antimatter%20Conversation%20Persistence%20Log.md)

## Native Antimatter conversation loading (2026-12-20)

The opt-in five-method guest now supplies all five startup reads to the
stock WebView. In a version-3 session, method 5 runs profile 60 against
one immutable conversation snapshot. Replies up to 2,048 bytes matched
the Linux release on TCG and KVM. Refused reads publish no data.
In this earlier image Linux hosts the window and saves to a temporary
profile. Adding a second chat exposed the need for a larger reply
budget in version 4.
[ADR 0189](../../docs/adr/0189-qualify-native-antimatter-conversation-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-20%20Native%20Antimatter%20Conversation%20Loading%20Log.md)

## Freestanding Antimatter conversation loading (2026-12-20)

Profile 60 runs in a standalone freestanding process on Linux. The
compact layout leaves 157,536 bytes free in the 320-page arena. With
sidebar support and space for the largest desktop package, 26,464 bytes
remain. Both configurations delivered exact replies to the stock
WebView alongside four guest methods on TCG and KVM.
[ADR 0188](../../docs/adr/0188-qualify-freestanding-antimatter-conversation-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-20%20Freestanding%20Antimatter%20Conversation%20Loading%20Log.md)

## Antimatter conversation loading on the host (2026-12-20)

Profile 60 runs the release-derived `conversations:load` program with
one read-only snapshot. The stock Linux WebView received its replies
alongside the four guest methods on TCG and KVM. The host runtime
accepts up to 4,096 bytes of state and stages up to 2,048 bytes of
output. Linux still hosts the window and handles saves.
[ADR 0187](../../docs/adr/0187-qualify-host-antimatter-conversation-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-20%20Antimatter%20Conversation%20Loading%20Log.md)

## Bounded Antimatter renderer replies (2026-12-20)

The four-method test image can negotiate version 3. Desktop and sidebar
queries return up to 2,048 bytes in a single unpadded frame. The stock
Linux WebView received full-size replies under TCG and KVM. A 2,049-byte
result yielded an empty failure and the session stayed usable. Setup
and appearance retain their previous bounds. Versions 1 and 2 retain
their fixed frame sizes. The guest exposes four methods.
[ADR 0229](../../docs/adr/0229-qualify-bounded-antimatter-renderer-replies.md) ·
[Qualification log](../../notebook/Development/2026-12-20%20Antimatter%20Renderer%20Replies%20Log.md)

## Native Antimatter sidebar loading (2026-12-16)

The version-2 session serves `sidebar:load`, `desktop:get`,
`appearance:get` and `setup:get` in one guest session. The sidebar
task validates an immutable project tree and returns up to 512 bytes.
Document errors and oversized replies leave the body empty. The next
method can still run. The original Linux WebView displayed and selected
a nested project from a response at the limit. Linux still hosts the
window, relay and other application routes. Sidebar writes remain open.
[ADR 0228](../../docs/adr/0228-qualify-native-antimatter-sidebar-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Native%20Antimatter%20Sidebar%20Log.md)

## Freestanding Antimatter sidebar loading (2026-12-16)

The profile-59 `sidebar:load` program runs as a freestanding executable
in a Linux test process. Its workspaces, maximum package and transfer
pages use 294 of 320 arena pages. Six-project replies fit after the
sidebar gained access to the existing desktop array capacity. Exhausting
the instruction budget after a write publishes no bytes. The Linux
WebView consumed the result alongside three guest queries. ADR 0228
records the subsequent guest integration.
[ADR 0227](../../docs/adr/0227-qualify-freestanding-antimatter-sidebar-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Freestanding%20Antimatter%20Sidebar%20Log.md)

## Antimatter sidebar loading on the host (2026-12-16)

Profile 59 executes the release-derived `sidebar:load` query with one
scoped read. Default, saved and nested project replies match Linux.
Malformed documents and invalid projects produce distinct application
results. Valid replies can exceed the 512-byte session limit. The host
proof refuses them without a partial write. ADRs 0227 and 0228
cover standalone and guest execution.
[ADR 0226](../../docs/adr/0226-qualify-host-antimatter-sidebar-loading.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Antimatter%20Sidebar%20Log.md)

## Native Antimatter desktop preferences (2026-12-16)

The opt-in desktop renderer runs three scoped queries in one guest
session. Its profile-58 `desktop:get` task reproduces the Linux default,
saved and malformed-state responses. Output and instruction limits
leave the response empty and the next method can still run. The linked
vessel occupies 43 executable pages and two writable pages. The original
WebView consumes the three responses through a Linux relay. The WebView,
compositor, static assets and remaining routes still run on Linux.
[ADR 0225](../../docs/adr/0225-qualify-native-antimatter-desktop-queries.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Native%20Antimatter%20Desktop%20Log.md)

## Freestanding desktop preferences (2026-12-16)

The default-off profile-58 build for `x86_64-unknown-none` runs
`desktop:get` in a Linux test process. Its two workspaces, maximum
package and transfer pages fit the existing 320-page arena. The probe
uses 41 executable pages. ADR 0225 records the separate guest launch
policy and the renderer integration.
[ADR 0224](../../docs/adr/0224-qualify-freestanding-antimatter-desktop-preferences.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Freestanding%20Antimatter%20Desktop%20Log.md)

## Antimatter desktop preferences on the host (2026-12-16)

Profile 58 admits the release-derived textual `desktop:get` edition
with one scoped desktop read. Its default, saved and malformed-state
responses match Linux. The original host workspaces exceed the guest
arena. Some legitimate replies exceed the version-2 session body limit.
[ADR 0223](../../docs/adr/0223-qualify-host-antimatter-desktop-preferences.md) ·
[Qualification log](../../notebook/Development/2026-12-16%20Antimatter%20Desktop%20Preferences%20Log.md)

## Native Antimatter appearance queries (2026-12-15)

The version-2 renderer session serves `appearance:get` and `setup:get`
from separate guest tasks. The profile-57 Matrix code reads one immutable
snapshot or supplies its own default. The setup task alone can read the
durable setup disk. The Linux WebView receives both responses over one
connection. This earlier image leaves `desktop:get` on Linux.
[ADR 0222](../../docs/adr/0222-qualify-native-antimatter-appearance-queries.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Appearance%20Log.md)

## Native Antimatter renderer sessions (2026-12-15)

The renderer bridge accepts a bounded session of repeated setup queries
on one COM2 connection. Each accepted query uses fresh scoped handles,
one retained read-only drive owner and complete retirement before reply.
The proof connects two unmodified Linux WebView starts to each Anomalous
guest and verifies the first-run and previously saved setup bodies. The
Linux backend serves other startup routes.
[ADR 0221](../../docs/adr/0221-qualify-native-antimatter-renderer-sessions.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Renderer%20Session%20Log.md)

## Native Antimatter renderer setup query (2026-12-15)

An external client submits the renderer's `setup:get` query through the
default-off guest bridge. The native profile-55 loader reads the durable
setup object and stages the original application response. The controller
returns its bytes with the request ID after the task retires. The proof
matches the pinned Linux release for first-run and resumed setup. The real
Linux WebView startup trace confirms the request and the first-run response.
Malformed frames and unknown methods start no task. A launch without reply
authority reaches no storage. The guest bridge leaves the setup disk unchanged.
[ADR 0220](../../docs/adr/0220-qualify-native-antimatter-renderer-setup-query.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Renderer%20Setup%20Query%20Log.md)

## Durable native Antimatter setup (2026-12-15)

The default-off setup-completion vessel runs the same profile-56 Matrix
code used by the renderer. A userspace store reads and replaces one setup
object on the existing disposable IDE extent. The proof compares the
response and durable file bytes for first-run and saved-pending setup
against the pinned Linux release, then starts a fresh guest from the same
disk. Repeated completion takes its bytes from disk and makes no clock
request, write or flush. The profile uses an independent control that
withholds the write grant before dispatch.
[ADR 0219](../../docs/adr/0219-qualify-durable-native-antimatter-setup.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Setup%20Durable%20Log.md)

## Antimatter setup completion (2026-12-15)

Profile 56 admits the shared Matrix `setup:complete` code used by the
renderer. The host proof reads from a disposable setup object, injects the
observed Linux clock sample and commits the complete replacement before
emitting success. It compares both response and saved bytes with the Linux
release. Repeated completion reopens the saved object without requesting a
new timestamp or write. The interpreter builds for the freestanding target.
The earlier profile-55 guest still provides the read-only setup proof.
[ADR 0218](../../docs/adr/0218-qualify-scoped-antimatter-setup-completion.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Antimatter%20Setup%20Completion%20Log.md)

## Native Antimatter setup state (2026-12-15)

The default-off profile-55 guest gives the shared Matrix `setup:get` code
one read from its task-bound `setup.json` snapshot. One sealed edition
matches the exact 113-byte Linux first-run response and the exact 171-byte
saved-state response. Malformed and empty snapshots return the application's
error without output. Withholding either the snapshot grant or the console
grant stops admission before dispatch. Task retirement releases both
retained sources. Persistent application storage and renderer hosting
remain native integration work.
[ADR 0217](../../docs/adr/0217-qualify-scoped-native-antimatter-setup-state.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Setup%20State%20Log.md)

## Native Antimatter first-run setup response (2026-12-15)

The default-off profile-54 guest runs the shared Matrix setup
paragraphs with a scoped absent-state fixture and matches the exact
113-byte Linux response. It verifies typed JSON Boolean handling,
invalid-state results, console ceiling denial and task retirement.
The profile-55 proof carries the same setup path onto the native snapshot
service.
[ADR 0216](../../docs/adr/0216-qualify-the-first-native-antimatter-setup-response.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20Antimatter%20Setup%20Log.md)

## First admitted native NIL execution (2026-12-15)

The default-off interpreter vessel executes the sealed, authored
console and arithmetic fixtures in userspace. The proof verifies exact
greeting bytes, returns of zero and 42, preservation of output after
fuel exhaustion, refusal under a missing service grant, and complete
task retirement. The host's wider Matrix profiles remain separate
from this native profile-1 proof.
[ADR 0215](../../docs/adr/0215-run-an-admitted-nil-edition-in-a-native-task.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20Native%20NIL%20Execution%20Log.md)

## Bounded file time (2026-12-15)

Host profile 53 runs unchanged `file-time.matrix` through the pinned
SDK file wrappers. An injected provider accepts one caller-authorized
filename and preserves exact write bytes and signed Unix-millisecond
stamps. The complete raw Matrix execution corpus matches all 45
invocations across 38 roots. All 45 unchanged editions require
authored entry intent in packaged admission. A separate fixture with
entry intent runs through both host lanes.
[ADR 0214](../../docs/adr/0214-qualify-bounded-nil-file-time.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20File%20Time%20Log.md)

## Bounded entropy (2026-12-15)

Host profile 52 runs unchanged `entropy.matrix` through the verified
SDK random and text wrappers. The host grants an explicit bounded
entropy provider and reproduces SDK output with deterministic fills.
Raw conformance reaches 44 of 45 invocations across 37 of 38 roots.
All 45 unchanged editions refuse packaged admission.
[ADR 0170](../../docs/adr/0170-qualify-bounded-nil-entropy.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Entropy%20Log.md)

## Bounded telemetry relay (2026-12-15)

Host profile 51 runs unchanged `telemetry-relay.matrix` using the
existing console and time grants. Qualification matches the stable
SDK output and checks the clock-derived score against the injected
clock. Raw conformance reaches 43 of 45 invocations across 36 of 38
roots. All 45 unchanged editions refuse packaged admission.
[ADR 0169](../../docs/adr/0169-qualify-bounded-nil-telemetry-relay.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Telemetry%20Relay%20Log.md)

## Bounded guide constructs (2026-12-15)

Host profile 50 runs unchanged `guide-constructs.matrix` with checked
class dispatch, typed faults, owned bytes and ordered parallel results.
It uses the existing edition-bound console, clock and sleep grants.
Raw conformance reaches 42 of 45 invocations across 35 of 38 roots.
All 45 unchanged editions refuse packaged admission.
[ADR 0168](../../docs/adr/0168-qualify-bounded-nil-guide-constructs.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Guide%20Constructs%20Log.md)

## Bounded extensions (2026-12-15)

Host profile 49 runs unchanged `extensions.matrix` with the complete
compiler catalogue. Extensions use ordinary checked calls, including a
receiver with a concrete generic record type. Raw conformance reaches
41 of 45 invocations across 34 of 38 roots. All 45 unchanged editions
refuse packaged admission.
[ADR 0167](../../docs/adr/0167-qualify-bounded-nil-bundled-extensions.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Extensions%20Log.md)

## Bounded byte and character access (2026-12-15)

Host profile 48 runs unchanged `byte-access.matrix` through the pinned
core, collection and text catalogue. It admits five exact SDK wrappers
for byte indexing, byte construction, byte length and UTF-8 scalar
conversion. Raw conformance reaches 40 of 45 invocations across 33 of
38 roots. All 45 unchanged editions refuse packaged admission.
[ADR 0166](../../docs/adr/0166-qualify-bounded-nil-bundled-byte-access.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Byte%20Access%20Log.md)

## Bounded standard-library maps (2026-12-15)

Host profile 47 runs unchanged `stdlib-map-construction.matrix` with
the compiler's bundled map, vector and entry records. It verifies the
live Option layouts, checks nominal indexed replacement and preserves
the vector's signed `i32` length storage. Raw conformance reaches
39 of 45 invocations across 32 of 38 roots. All 45 unchanged editions
still refuse packaged admission.
[ADR 0165](../../docs/adr/0165-qualify-bounded-nil-bundled-stdlib-map.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Stdlib%20Map%20Log.md)

## Bounded bundled contracts (2026-12-15)

Host profile 46 runs unchanged `contracts.matrix` as a complete
222,875-byte edition. It verifies the pinned compiler core catalogue
and binds the specialized receiver to its concrete record layout.
Raw conformance reaches 38 of 45 invocations across 31 of 38 roots.
All 45 unchanged editions still refuse packaged admission.
[ADR 0164](../../docs/adr/0164-qualify-bounded-nil-bundled-contracts.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Bundled%20Contracts%20Log.md)

## Bounded context and console interop (2026-12-15)

Host profile 45 runs both unchanged context-and-interop editions with
the existing console grant. It validates the unused registration and
native-only declarations and keeps them outside the executable plan.
Raw conformance reaches 37 of 45 invocations across 30 of 38 roots.
All 45 unchanged editions still refuse packaged admission.
[ADR 0163](../../docs/adr/0163-qualify-bounded-nil-context-interop.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Context%20Interop%20Log.md)

## Bounded ownership during faults (2026-12-15)

Host profile 44 runs unchanged `faults-and-ownership.matrix` with owned
byte pointers, typed fault unwind, ordered maps and scoped time
services. Raw conformance reaches 35 of 45 invocations across 28 of 38
roots. All 45 unchanged editions still refuse packaged admission.
[ADR 0162](../../docs/adr/0162-qualify-bounded-nil-fault-ownership.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Fault%20Ownership%20Log.md)

## Bounded maps and time services (2026-12-15)

Host profile 43 runs the unchanged parallel-time editions with ordered
integer maps, an injected epoch clock and bounded sleep. Raw conformance
reaches 34 of 45 invocations across 27 of 38 roots. All 45 unchanged
editions still refuse packaged admission.
[ADR 0161](../../docs/adr/0161-qualify-bounded-nil-parallel-time.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Parallel%20Time%20Log.md)

## Bounded owned memory (2026-12-15)

Host profile 42 runs the unchanged `memory.matrix` edition with scoped
ownership, checked element offsets, explicit byte storage and nominal
record aliases. Raw conformance reaches 32 of 45 invocations across 25 of
38 roots. All 45 unchanged editions still refuse packaged admission.
[ADR 0160](../../docs/adr/0160-qualify-bounded-nil-owned-memory.md) ·
[Qualification log](../../notebook/Development/2026-12-15%20NIL%20Owned%20Memory%20Log.md)

## Bounded typed faults (2026-12-14)

Host profile 41 qualifies nominal fault payloads, guarded handlers
and bounded unwind for textual NIL and binary v5. Three unchanged
fault-handling editions now match the pinned SDK. The raw Matrix corpus
reaches 31 of 45 execution invocations and 24 of 38 roots. All 45
unchanged editions still refuse production admission.
[ADR 0159](../../docs/adr/0159-qualify-bounded-nil-typed-faults.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Typed%20Faults%20Log.md)

## Task-bound native monotonic clock (2026-12-14)

The opt-in native program delivery profile now serves a scalar monotonic
read from the kernel's PIT timebase. The supervisor binds the clock grant
to the live task, checks its request sequence and revokes it before
retirement. This qualifies the native clock transport for a future
admitted NIL task.
[ADR 0158](../../docs/adr/0158-qualify-task-bound-native-monotonic-clock.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20Native%20Program%20Clock%20Log.md)

## Bounded v3 monotonic clock (2026-12-14)

Host profile 40 derives an explicit read grant for Antimatter's
`std_time.monotonic_milliseconds` call. The host caller supplies the
clock provider. Both host paths match the release SDK on the retained
two-read fixture. The standalone retained settlement fixture handles
completion, failure and a repeated settlement call with a counted close
stand-in.
[ADR 0157](../../docs/adr/0157-qualify-bounded-nil-monotonic-clock.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Monotonic%20Clock%20Log.md)

## Bounded v3 JSON-over-SSE execution (2026-12-14)

Host profile 39 runs the retained Antimatter stream, SSE parser,
packet callback, chat JSON decoder and completion callback together.
Both host paths match the pinned VM with zero service grants, including
the no-answer outcome when a fresh turn receives only `[DONE]`.
The fixture uses alternate decoder and settlement stubs.
[ADR 0156](../../docs/adr/0156-qualify-bounded-v3-genuine-json-sse.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Genuine%20JSON%20SSE%20Log.md)

## Bounded v3 chat JSON decoding (2026-12-14)

Host profile 38 runs Antimatter's retained `decode-chat-packet`
and its genuine NILData helpers. The decoder and `accept-packet`
also run together inside the existing bounds with alternate
protocol decoders and settlement stubbed. Both host paths match
the pinned VM with zero service grants.
[ADR 0155](../../docs/adr/0155-qualify-bounded-v3-chat-json-decoding.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Chat%20JSON%20Decoder%20Log.md)

## Bounded v3 NILData requests (2026-12-14)

Host profile 37 qualifies the original NILData request wrapper and
eight JSON operations used by Antimatter's chat protocol decoder.
Both host paths match the pinned VM on exact reply values and
diagnostics at a zero service ceiling.
[ADR 0154](../../docs/adr/0154-qualify-bounded-v3-nildata-requests.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NILData%20Request%20Log.md)

## Bounded v3 chat packet Results (2026-12-14)

Host profile 36 qualifies Antimatter's nominal `Result<Chat_packet,text>`.
The original `accept-packet` callback matches the pinned VM on
packet and decoder-error paths with bounded decoder and settlement
stubs. Both host paths use a zero service ceiling.
[ADR 0153](../../docs/adr/0153-qualify-bounded-v3-chat-packet-results.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Chat%20Packet%20Results%20Log.md)

## Bounded v3 chat event arrays (2026-12-14)

Host profile 35 qualifies the nominal `Chat_turn.events` field. The original
`acknowledge-events` helper matches the pinned VM at a zero service
ceiling. Field replacement preserves existing array and record
aliases.
[ADR 0152](../../docs/adr/0152-qualify-bounded-v3-chat-event-arrays.md) ·
[Qualification log](../../notebook/Development/2026-12-14%20NIL%20Chat%20Event%20Arrays%20Log.md)

## Bounded v3 accept-stream conditions (2026-12-14)

[ADR 0151](../../docs/adr/0151-qualify-bounded-v3-accept-stream-conditions.md)
adds host profile 34 for the retained Antimatter SSE predicates.
The pinned VM and both host paths agree on bytewise text inequality
and the compiled short-circuit branch at a zero service ceiling. See
the [NIL SSE Stream Conditions Log](../../notebook/Development/2026-12-14%20NIL%20SSE%20Stream%20Conditions%20Log.md).

## Bounded v3 SSE batch Result helpers (2026-12-14)

[ADR 0150](../../docs/adr/0150-qualify-bounded-v3-sse-batch-helpers.md) adds
host profile 33 for the three Result helpers used by Antimatter's
`accept-stream`. Both host paths verify the event payload and exact
error text with zero grants. Opposite-variant extraction terminates
with a structured `program_panic` fault and zero console calls. See the
[NIL SSE Batch Helpers Log](../../notebook/Development/2026-12-14%20NIL%20SSE%20Batch%20Helpers%20Log.md).

## Bounded v3 SSE event batches (2026-12-14)

[ADR 0149](../../docs/adr/0149-qualify-bounded-v3-sse-event-batches.md) adds
host profile 32 for Antimatter's original `feed-sse` and
`reject-fragment` helpers. The fixture matches the pinned VM on
ordered event batches, fragmented input, and rollback with zero
grants. See the
[NIL SSE Feed Log](../../notebook/Development/2026-12-14%20NIL%20SSE%20Feed%20Log.md).

## Bounded v3 SSE process-line (2026-12-04)

[ADR 0148](../../docs/adr/0148-qualify-bounded-v3-sse-process-line.md) adds
host profile 31 for Antimatter's SSE line parser. Its nested Result
preserves the optional event record or error text. Both host paths
match the pinned VM at a zero service ceiling. See the
[NIL SSE Process Line Log](../../notebook/Development/2026-12-04%20NIL%20SSE%20Process%20Line%20Log.md).

## Bounded v3 text from byte (2026-12-04)

[ADR 0147](../../docs/adr/0147-qualify-bounded-v3-text-from-byte.md) adds host
profile 30 for NIL's `text.from_byte` and its compiler wrapper.
Both host paths match the pinned VM on all 256 byte values, UTF-8
BOM removal, and NUL detection under a zero service ceiling.
See the [NIL Text From Byte Log](../../notebook/Development/2026-12-04%20NIL%20Text%20From%20Byte%20Log.md).

## Bounded v3 SSE event Option (2026-12-04)

[ADR 0146](../../docs/adr/0146-qualify-bounded-v3-sse-event-option.md) adds host
profile 29 for the event Option returned by Antimatter's SSE
`dispatch-event` function. The original Matrix helper matches the
pinned VM with zero grants, including empty dispatch, typed event
data, and decoder reset. See the
[NIL SSE Event Option Log](../../notebook/Development/2026-12-04%20NIL%20SSE%20Event%20Option%20Log.md).

## Bounded v3 byte substring (2026-12-04)

[ADR 0145](../../docs/adr/0145-qualify-bounded-v3-byte-substring.md) adds host
profile 28 for the substring call used by Antimatter's SSE
`append-line-part` helper. The original Matrix and Ny helpers match
the pinned VM at a zero service ceiling, including byte fragments
inside UTF-8 code points and their reassembly. See the
[NIL Byte Substring Log](../../notebook/Development/2026-12-04%20NIL%20Byte%20Substring%20Log.md).

## Bounded v3 typed record fields (2026-12-03)

[ADR 0144](../../docs/adr/0144-qualify-bounded-v3-typed-record-fields.md) adds
host profile 27 for the text, boolean and text-array fields of
Antimatter's SSE decoder. The original Matrix constructor, UTF-8 byte
transition, fragment join and reset match the pinned VM in a bounded
fixture at zero grants. Both original array aliases and replacement
fields are observable through the expected handles. See the
[NIL Typed Record Fields Log](../../notebook/Development/2026-12-03%20NIL%20Typed%20Record%20Fields%20Log.md).

## Bounded v3 text-array append (2026-12-03)

[ADR 0143](../../docs/adr/0143-qualify-bounded-v3-text-array-append.md) adds host
profile 26 for the exact text-array append calls in the Antimatter
server's Matrix `join-parts` helper. The SDK-compiled helper and wire
fixtures match the pinned VM at a zero service ceiling. Shared handles
observe append across relocation, and capacity exhaustion returns a
structured fault. See the
[NIL Text Array Append Log](../../notebook/Development/2026-12-03%20NIL%20Text%20Array%20Append%20Log.md).

## Bounded v3 immutable arrays (2026-12-03)

[ADR 0142](../../docs/adr/0142-qualify-bounded-v3-immutable-arrays.md) adds host
profile 25 for immutable `i64` and `text` array literals, length and
index reads. The compiler and wire fixtures match the pinned VM's
default bounds behavior with zero service grants. The profile accepts
exact array helper signatures and verifies the calls with the existing
typed storage. See the
[NIL Immutable Arrays Log](../../notebook/Development/2026-12-03%20NIL%20Immutable%20Arrays%20Log.md).

## Bounded v3 text byte reads (2026-12-03)

[ADR 0141](../../docs/adr/0141-qualify-bounded-v3-text-byte-reads.md) adds host
profile 24 for `text.byte_at` and `STRLEN`. The compiler-authored Ny
fixture and the wire proof match the pinned VM on decoded byte lengths,
multibyte positions and out-of-range results under a zero service ceiling.
See the [NIL Text Byte Reads Log](../../notebook/Development/2026-12-03%20NIL%20Text%20Byte%20Reads%20Log.md).

## Bounded v3 integer-to-text interop (2026-12-03)

[ADR 0140](../../docs/adr/0140-qualify-bounded-v3-integer-text-interop.md) adds host
profile 23 for the four integer-to-text call shapes found in both
Antimatter Next binaries. The explicit runtime targets lower to the
existing bounded formatter. The authored Ny and wire fixtures match the
pinned VM with zero service grants, including full-width formatting and
explicit i32 narrowing. See the
[NIL Integer-to-Text Interop Log](../../notebook/Development/2026-12-03%20NIL%20Integer-to-Text%20Interop%20Log.md).

## Bounded binary NIL v3 execution (2026-12-03)

[ADR 0139](../../docs/adr/0139-qualify-bounded-binary-nil-v3-execution.md) adds
host profile 22. Authored Matrix and Ny v3 editions match their text
twins and the pinned VM on return values and all console bytes. Their
production envelopes bind the original binary, main intent and required
console service. Both retained Antimatter Next editions exceed the
64 KiB execution cap. See the
[Binary NIL v3 Execution Log](../../notebook/Development/2026-12-03%20Binary%20NIL%20v3%20Execution%20Log.md).

## Antimatter binary NIL v3 inventory (2026-12-03)

[ADR 0138](../../docs/adr/0138-inspect-antimatter-binary-nil-v3.md) qualifies a
bounded host inspection of the exact desktop and server editions. Both
reports match the pinned SDK byte for byte across declarations,
annotations, opcode counts, interop targets and full signatures. There are
140 desktop interop sites and 185 server sites. Those static records guide
native service binding. See the
[Antimatter NIL v3 Inventory Log](../../notebook/Development/2026-12-03%20Antimatter%20NIL%20v3%20Inventory%20Log.md).

## Bounded binary NIL v5 (2026-12-03)

[ADR 0137](../../docs/adr/0137-qualify-bounded-binary-nil-v5.md) adds host profile 21.
The retained 3,158-byte binary source-debug edition matches its text sibling
and the pinned VM. It returns zero, writes `14\n` and preserves 23 debug
locations and 17 bindings. Raw coverage reaches 28 of 45 invocations across
21 of 38 roots. All 45 unchanged editions still refuse production admission.
The desktop and server binaries in the Antimatter Next package pass the
shared v3 section checks in an inspection run. Both exceed the current
execution size limit. See the
[Binary NIL v5 Log](../../notebook/Development/2026-12-03%20Binary%20NIL%20v5%20Log.md).

## Bounded choice record fields (2026-12-02)

[ADR 0136](../../docs/adr/0136-qualify-bounded-choice-record-fields.md) adds host
profile 20. The unchanged `stdlib-choice-in-record.matrix` edition matches
the pinned VM on its signed result and all 69 console bytes. It stores
canonical `Option` and `Result` variants in records, including a shared
record payload, and compares decoded text. Raw host coverage reaches
27 of 45 invocations across 21 of 38 roots. See the
[Choice Record Fields Log](../../notebook/Development/2026-12-02%20Choice%20Record%20Fields%20Log.md).

## Bounded disjoint class inheritance (2026-12-02)

[ADR 0135](../../docs/adr/0135-qualify-bounded-disjoint-class-inheritance.md) adds
host profile 19. The unchanged `class-dispatch.matrix` edition returns zero
and matches all 18 console bytes from the pinned VM. The two-view proof
exercises shared state, field visibility and exact method ownership.
Raw host coverage reaches 26 of 45 invocations across 20 of 38 roots.
All 45 unmodified corpus inputs refuse production admission. See the
[Disjoint Class Inheritance Log](../../notebook/Development/2026-12-02%20Disjoint%20Class%20Inheritance%20Log.md).

## Bounded abstract class dispatch (2026-12-02)

[ADR 0134](../../docs/adr/0134-qualify-bounded-abstract-class-dispatch.md) adds host
profile 18. Both unchanged Matrix and Ny class twins match the pinned VM
on 34 console bytes and return zero. An inherited nonvirtual relay enters
with the declared abstract view, then dispatches through a signature-only
slot to the concrete override. Raw host coverage reaches 25 of 45
invocations and 19 of 38 roots. All 45 unmodified corpus inputs refuse
production admission. The
[Abstract Class Dispatch Log](../../notebook/Development/2026-12-02%20Abstract%20Class%20Dispatch%20Log.md)
records the exact cases and remaining gates.

## Bounded cross-language dispatch (2026-12-02)

[ADR 0133](../../docs/adr/0133-qualify-bounded-cross-language-dispatch.md) adds
host profile 17. The unchanged `cross-language.matrix` edition dispatches
through a Matrix base view to a Ny override with the same dynamic object.
The signed result and 33 console bytes match the pinned VM. Raw coverage
reaches 23 of 45 invocations and 17 of 38 roots. All 45 unmodified corpus
inputs still refuse production admission. The
[Cross-language Dispatch Log](../../notebook/Development/2026-12-02%20Cross-language%20Dispatch%20Log.md)
records the dispatch and authority checks.

## Bounded cross-book extension (2026-12-02)

[ADR 0132](../../docs/adr/0132-qualify-bounded-cross-book-extension.md) adds host
profile 16. The complete `cross-book-extension.matrix` edition matches
the pinned VM on its signed result and all 27 console bytes. It uses typed
text record fields, an empty concrete class marker bound to the same nominal
layout and boolean builtin console output. Raw corpus coverage reaches
22 of 45 invocations and 16 of 38 roots. Production admission still
refuses all 45 corpus inputs. The
[Cross-book Extension Log](../../notebook/Development/2026-12-02%20Cross-book%20Extension%20Log.md)
records the evidence and interpreter limits.

## Pinned Linux loader task ID registration (2026-12-02)

[ADR 0130](../../docs/adr/0130-return-the-pinned-linux-loader-tid.md)
returns namespace TID 1 for `set_tid_address(0x140001450)` at sequence
19. The sealed reply registers the word while preserving its zero value.
The unchanged interpreter stores 1 and reaches
`set_robust_list(0x140001460, 24)` with the same FS base. The proof
holds request 20 pending, then retires the registration and reclaims
the private mapping.

## Pinned Linux loader FS update (2026-12-02)

[ADR 0129](../../docs/adr/0129-return-the-pinned-linux-loader-set-fs.md)
returns zero for `arch_prctl(ARCH_SET_FS, 0x140001180)` at sequence 18.
The kernel admits the thread pointer against the live anonymous lease,
stages the existing TLS update, and publishes it with the sealed reply.
The interpreter enters its next syscall with the requested FS base.
`set_tid_address(0x140001450)` at sequence 19 remains pending through
TLS retirement and mapping cleanup.

## Pinned Linux loader unplaced mapping (2026-12-02)

[ADR 0128](../../docs/adr/0128-return-the-pinned-linux-loader-unplaced-mapping.md)
returns the 8 KiB anonymous mapping at sequence 17. A separate owner
publishes two zeroed user RW/NX pages at `0x140000000` alongside the
retained libc mapping. Both pages receive writes after the sealed reply.
The interpreter reaches `arch_prctl(ARCH_SET_FS, 0x140001180)` as its
pending request 18. Terminal inspection checks the new backing, a
copy spanning both pages, refusal at the mapping boundary and release of both
owners.

## Disjoint anonymous placement model (2026-12-02)

[ADR 0127](../../docs/adr/0127-plan-a-disjoint-anonymous-mapping.md) qualifies detached
placement and a two-owner page-table composition in the host model. The
geometry excludes both mapped and reserved addresses, and the new backing
has its own data and table leases. The Linux policy recognizes the exact 8 KiB
request after the descriptor close. Request 17 is still pending in the guest.

## Pinned Linux loader descriptor close (2026-11-27)

[ADR 0126](../../docs/adr/0126-return-the-pinned-linux-loader-close.md)
answers `close(3)` at sequence 16 through the existing scalar reply.
The userspace descriptor service confirms the exact old snapshot survives
a rejected publication and removes the descriptor after the successful
receipt. The kernel verifies the retained source and page-table ownership
before the reply and through retirement. The interpreter's pending
sequence 17 requests an 8 KiB anonymous mapping with no prescribed address.
The [Pinned Loader Close Log](../../notebook/Development/2026-11-26%20Pinned%20Loader%20Close%20Log.md)
records the observed request and qualification.

## Pinned Linux anonymous mapping return (2026-11-26)

[ADR 0125](../../docs/adr/0125-return-the-pinned-linux-anonymous-mapping.md)
answers the pinned loader's fifteenth invocation. The userspace veil
recognizes the exact request against its descriptor and mapping history.
The native owner verifies 53,248 zero bytes and retains an exact 24,576-byte
snapshot of the previous writable destination across publication. Two
fresh RW/NX pages replace file-backed leaves and eleven fill absent entries.
The owner checks the sealed source, saved frame, table composition, and
reclamation. The interpreter reaches `close(3)` at sequence 16, which the proof
records while the request is pending. The
[Pinned Anonymous Mapping Log](../../notebook/Development/2026-11-26%20Pinned%20Anonymous%20Mapping%20Log.md)
records the request, ownership checks, and boot evidence.

## Controlled zero-backed graft (2026-11-26)

[ADR 0124](../../docs/adr/0124-publish-and-withdraw-a-zero-backed-graft.md)
publishes thirteen fresh RW/NX pages under a sealed reply in a controlled
ring-3 proof. Two replace prior file-backed pages and eleven populate
absent entries. Checked copies use the retained original and fresh owners.
The caller verifies all zero bytes, writes both endpoints, and faults on
instruction fetch from the new range. Withdrawal and invalidation
precede candidate table scrubbing and release of the fresh storage.

The Linux regression at this checkpoint stopped at its pending anonymous request.
The [Zero-backed Graft Log](../../notebook/Development/2026-11-26%20Zero-backed%20Graft%20Log.md)
records the controlled proof and separate loader regression.

## Pinned Linux zero-backing preparation (2026-11-26)

[ADR 0123](../../docs/adr/0123-prepare-pinned-linux-zero-backing.md)
adds exact anonymous-request recognition and a host transaction model for
the current pinned loader. The existing reservation covers thirteen pages
for this request. Two still have file backing, and eleven are absent.
The model uses the earlier six writable destination pages when freezing
their contents, independently of their shifted file offset.

The opt-in memory proof prepares a real detached thirteen-page zero
allocation and a six-page snapshot through the owned physical window.
It verifies the full rounded allocation, preserves the old backing, and
checks resource recovery after injected failures. The Linux loader stopped
at sequence 15 at this checkpoint, before page-table publication.
The [Pinned Zero Backing Log](../../notebook/Development/2026-11-26%20Pinned%20Zero%20Backing%20Log.md)
records the detached proof and loader regression.

## Pinned Linux writable mapping return (2026-11-21)

[ADR 0122](../../docs/adr/0122-return-the-pinned-linux-writable-mapping.md)
answers the pinned interpreter's fourteenth invocation. While the caller's
mapping is detached and fenced, the native owner copies 24,576 bytes from the
sealed file offset `0x1ff000` into the private mapping at `0x100200000`.
It verifies the populated bytes before admitting six writable,
non-executable pages and returns their base in RAX. Full source and immutable
destination checks and owner retirement remain part of the proof.

The unchanged interpreter resumes and reaches
`mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)`. Sequence 15 remains
pending until retirement. The existing reservation covers the thirteen
rounded pages. The anonymous mapping needs to replace two backed file-tail
pages and populate eleven absent pages. The
[Pinned Writable Mapping Log](../../notebook/Development/2026-11-21%20Pinned%20Writable%20Mapping%20Log.md)
records the observed boundary and separate controlled permission proofs.

## Pinned Linux read-only mapping return (2026-11-21)

[ADR 0121](../../docs/adr/0121-return-the-pinned-linux-read-only-mapping.md)
reuses the retained owner for the 79 pages immediately after the
executable libc interval. A fresh sealed ticket returns `0x1001b1000`
on sequence 13 with only RAX changed. The mapping, source bytes, and
execute epoch are preserved. The reply makes no page-table writes or
invalidations.

The unchanged interpreter resumes to sequence 14,
`mmap(0x100200000, 0x6000, 3, 0x812, 3, 0x1ff000)`. The virtual
offset is one page ahead of the requested file offset. The six-page
writable mapping needs backing bytes from that shifted file range.
The proof records the request and retires the caller. The
[Pinned Read-only Mapping Log](../../notebook/Development/2026-11-21%20Pinned%20Read-only%20Mapping%20Log.md)
records the evidence. Both proof profiles pass TCG and KVM at 96 and
320 MiB, and all 21 repository qualification jobs pass.

## Pinned Linux executable mapping return (2026-11-21)

[ADR 0120](../../docs/adr/0120-return-the-pinned-linux-executable-mapping.md)
reintegrates the retained-source execute adapter and its controlled physical
proof. The userspace policy recognizes the current pinned libc's 393-page
execute request. A separate native ticket authorizes the exact RAX-only
reply after the kernel validates the complete composed mapping and its
retained source.

The unchanged loader receives its twelfth reply, `0x100028000`. It then
requests `mmap(0x1001b1000, 0x4f000, 1, 0x812, 3, 0x1b1000)` from the
same interpreter syscall site at `0x60025d2a`. The thirteenth request
is recorded and the guest caller is retired. The controlled proof
separately exercises RX instruction fetch, write protection, and both NX
neighbours. The [Pinned Executable Mapping Log](../../notebook/Development/2026-11-21%20Pinned%20Executable%20Mapping%20Log.md)
records the inputs and boundaries. Both profiles pass TCG and KVM at 96
and 320 MiB. Main `true` entry and exit still await later loader replies.

## Boolean control and floating-point console output (2026-11-21)

[ADR 0119](../../docs/adr/0119-add-boolean-control-and-float-console.md) adds
explicit host profile 15. Boolean values drive conditional jumps and
`NOT`. An initialized local can join integer and boolean paths when its
load feeds an immediately adjacent checked `CAST bool`. Built-in console
calls format finite binary64 values with six significant digits and use
the existing acknowledged console request.

The complete `bindings.matrix` edition matches the pinned VM, bringing
raw host coverage to 21 of 45 invocations and 15 of 38 roots. All 45
production admission attempts still refuse. The
[Boolean Control Log](../../notebook/Development/2026-11-21%20Boolean%20Control%20Log.md)
records the exact result and console bytes. All 52 qualification jobs pass,
including the earlier language suites, fresh native admission boots, and
the retained Linux-loader regression. Native NIL execution and full corpus
qualification remain gated.

## Bounded indexed storage (2026-11-21)

[ADR 0118](../../docs/adr/0118-add-bounded-indexed-storage.md) adds explicit host
profile 14. Integer arrays share indexed writes and growth through stable
handles. Explicit allocation creates an opaque zeroed buffer. Release
scrubs its cells and invalidates all its aliases. Arrays and buffers share
the existing descriptor and backing cell budgets.

The complete `aggregates.matrix` edition matches the pinned VM, bringing
raw host coverage to 20 of 45 invocations and 14 of 38 roots. All 45
production admission attempts still refuse. The
[Indexed Storage Log](../../notebook/Development/2026-11-21%20Indexed%20Storage%20Log.md)
records the compared results and the deliberate lifetime and capacity
policies. All 50 qualification jobs pass, including 15 language suites,
fresh native admission boots, and the retained Linux-loader regression.
Full corpus qualification and native NIL execution remain gated.

## Canonical compiler local identities (2026-11-21)

[ADR 0117](../../docs/adr/0117-admit-canonical-compiler-local-identities.md) adds
explicit host profile 13 for `$ny.local.<counter>.<name>` storage identities.
Each complete name resolves to a slot in its own function. Shadowed bindings
can hold independent values and kinds while local calls use exact callable
signatures and existing initialization checks.

The unchanged `records-and-choices.matrix` edition matches the pinned VM,
bringing raw host coverage to 19 of 45 invocations and 13 of 38 roots.
All 45 production admission attempts refuse. The
[Hygienic Locals Log](../../notebook/Development/2026-11-21%20Hygienic%20Locals%20Log.md)
records the complete edition proof and the fixtures that execute shadowed
storage. All 48 qualification jobs pass, including the 14 language suites,
fresh native admission boots, and the retained Linux-loader regression.
Native NIL execution and full corpus qualification remain gated.

## Bounded nested records (2026-11-20)

[ADR 0116](../../docs/adr/0116-add-bounded-nested-records.md) adds explicit profile 12
for shared nominal child records and concrete generic identities. Exact field
kinds survive locals, helper calls and control-flow joins. Fixed descriptor and
field arenas support forward, self and mutual references without recursive
allocation or cleanup. Uninitialized child reads report an attributable fault;
integer fields retain their zero default. Concrete generic names distinguish
fully declared layouts and enums; they do not instantiate templates.

The 161-case final proof passes with independent alias, cycle,
capacity and complete-artifact checks. Eighteen of 45 raw corpus invocations
match, including 12 of 38 roots. Complete `aggregates-twin.ny` is the new root.
The other 27 remain unmet coverage, and all 45 production attempts refuse.
The [Nested Records Log](../../notebook/Development/2026-11-20%20Nested%20Records%20Log.md)
records evidence. All 56 fresh jobs pass on 742 unchanged source files, with
1,377 boundary cases across thirteen language suites, 478 oracle checks and
native artifact continuity. Earlier profile contracts, binary NIL v5 and native
execution retain separate gates. This host profile changes no kernel, native
admission or Linux guest behavior.

## Bounded typed scalars (2026-11-20)

[ADR 0115](../../docs/adr/0115-add-bounded-typed-scalars.md) adds explicit profile 11
for boolean, byte and finite binary64 values. Validation keeps exact helper
signatures and distinct operand kinds. Casts explicitly bridge integral kinds;
booleans require zero or one, bytes retain the low eight bits, and float casts
are identity only. Literal admission checks complete decimal grammar and finite
representability. Execution preserves float bits through locals and helper
calls without adding float arithmetic, formatting or aggregate types.

The 200-case final proof passes with independent exact-bit checks and
whole-artifact audits. Seventeen of 45 raw corpus invocations match, including
11 of 38 roots. The additional root is complete `text-and-types.matrix`, with
all unused helper bodies retained. The other 28 remain unmet coverage, and
all 45 production attempts refuse under the unchanged intent/authority rules.
The [Typed Scalars Log](../../notebook/Development/2026-11-20%20Typed%20Scalars%20Log.md)
records evidence. All 53 fresh jobs pass on 735 unchanged source files, with
1,216 boundary cases, 356 oracle checks and native artifact continuity. Earlier
profiles, binary NIL v5, full-corpus and native-execution
gates retain their separate contracts. Kernel, native admission and Linux guest
behavior are unchanged by this host profile.

## Bounded textual source-debug metadata (2026-11-20)

[ADR 0114](../../docs/adr/0114-add-bounded-textual-source-debug-metadata.md) adds explicit
profile 10 for reserved textual source records. Validated per-function indices
attach metadata to actual instructions, including labels, unused helpers and
dead instructions. Bounded decoded paths and lexical bindings remain descriptive:
they neither open files nor affect runtime types, authority, intent or fuel.
The immutable plan exposes borrowed read-only records and decoded byte views.

A separate oracle checks metadata against both pinned parsers and the loaded VM.
The new 111-case final proof passes; its stricter spellings, escape policy
and capacities remain explicit finite-reference policy contrasts. Sixteen of
45 unchanged raw corpus invocations match, with 10 of 38 roots. The additional
match is one textual source-debug auxiliary invocation, not a new root program.
The other 29 remain unmet coverage; all 45 production attempts refuse. The
[Source Debug Metadata Log](../../notebook/Development/2026-11-20%20Source%20Debug%20Metadata%20Log.md)
records the evidence. All 50 fresh final jobs pass on 726 unchanged source
files, including all earlier proof suites, native artifact continuity and
Linux-loader regression. The initial host-input refusal remains separately
recorded; no evidence is transferred from that incomplete cohort. Binary NIL v5,
full corpus qualification and native execution retain
separate gates. Native and guest Linux-loader implementations are unchanged;
the host artifact tool adds explicit paths for the same pinned regression inputs.

## Bounded nominal enums (2026-11-13)

[ADR 0113](../../docs/adr/0113-add-bounded-nominal-unit-and-integer-enums.md) adds
explicit profile 9 for declared unit/integer enum variants, typed construction,
tag tests and payload extraction. Up to 64 layouts, 32 variants per layout and
256 total variants retain exact nominal identity. Helpers and indirect callable
signatures preserve that identity through arguments and returns. Enum context
cannot provide main-function intent or authority.

Private immutable values store a full signed-i64 payload inline without a
cumulative allocation quota. Same-enum branches may join different variants;
extraction checks exact actual payload shape before consuming the owner.
Missing or discarded payloads return `enum_shape`, an explicit stricter policy
than the general VM's prefix extraction. Existing caller-floor, fuel, stack,
output and complete cleanup rules remain in force. Generic/nested enums,
Option/Result alias families, forged tags and enum mutation remain outside
this bounded profile.

The new 149-case proof passes alongside all nine earlier suites. Fifteen of
45 unchanged raw corpus invocations match, including 10 of 38 roots; the
complete `names-and-case.matrix` and `value-position-then.matrix` editions are
newly supported. The other 30 remain unmet coverage; all 45 production attempts
independently refuse. The
[Nominal Enums Log](../../notebook/Development/2026-11-13%20Nominal%20Enums%20Log.md)
records evidence and limits. Full corpus qualification and native execution
remain closed gates. All 47 final jobs pass on 718 unchanged source files,
with independent proof and artifact audits. Native admission bytes and
Linux-loader behavior remain unchanged.

## Bounded module globals and integer text (2026-11-13)

[ADR 0112](../../docs/adr/0112-add-bounded-module-globals-and-integer-text.md) adds
explicit profile 8 for typed `LOAD_GLOBAL`/`STORE_GLOBAL` and integer-only
`CAST text`. Up to 128 global slots share state across frames within one run.
Each begins uninitialized; missing loads fail explicitly, and initializer
functions run only when called. Global names retain a separate namespace from
locals, functions, records and builtins. Every execution boundary clears the
global table and all existing storage.

Integer formatting preserves the complete signed value, including `i64::MIN`,
in at most 20 decimal ASCII bytes. Results share the existing 65,536-byte
computed-text arena with concatenation and remain valid through aliases, arrays
and helper returns. Allocation checks capacity before publishing bytes. Other
scalar coercions, implicit global fallback and persistent module state remain
outside the profile.

The new 105-case proof passes. Thirteen of 45 unchanged raw corpus invocations
match, including eight of 38 roots; the complete `two-books.matrix` edition is
newly supported. The other 32 remain unmet coverage; all 45 production attempts
independently refuse. The
[Module Globals Log](../../notebook/Development/2026-11-13%20Module%20Globals%20Log.md)
records evidence and limits. Full corpus qualification and native execution
remain closed gates. All 44 final jobs pass on 711 unchanged source files, with
independent proof and artifact audits. Native admission bytes and Linux-loader
behavior remain unchanged.

## Bounded nominal records (2026-11-13)

[ADR 0111](../../docs/adr/0111-add-bounded-nominal-integer-records.md) adds explicit
profile 7 for declared records with `i64` fields, `NEW_STRUCT`, `GET_FIELD` and
`SET_FIELD`. Copies, arguments and returns preserve shared mutable identity;
fields default to zero. Helpers and indirect callable signatures retain exact
nominal types even when layouts have the same fields. Record-scoped annotations
cannot satisfy main-function production intent.

Validation bounds layouts to 64, fields to 32 per layout and 256 total.
Execution retains 128 descriptors and 1,024 cumulative field cells per run.
Construction checks stack and storage capacity before allocation; exhaustion is
explicit, and every execution boundary clears all record storage. Whole-file
name checks include dead code, and reachable accesses additionally prove that
the receiver declares the field. Nested records, text fields, arrays of records,
classes and pointer-derived identity remain unsupported.

The new 115-case proof passes alongside all seven earlier suites. Twelve of 45
unchanged raw invocations match, including seven of 38 roots. The three newly
supported complete editions cover the debug-reading and geometry-point fixtures
and `record-context.matrix`. The remaining 33 are unmet coverage; all 45
production attempts independently refuse. The
[Nominal Records Log](../../notebook/Development/2026-11-13%20Nominal%20Records%20Log.md)
records evidence and limits. Full corpus qualification and native execution
remain closed gates. All 41 final jobs pass on 705 unchanged source files, with
independent proof and artifact audits. Native admission bytes and Linux-loader
behavior remain unchanged.

## Bounded internal callable values (2026-11-13)

[ADR 0110](../../docs/adr/0110-add-bounded-internal-callable-values.md) adds explicit
profile 6 for `PUSH_FN_PTR` to internal declarations and `CALL` through registered
locals. Private typed handles carry a target and exact signature identity;
ordinary text cannot forge one. Different targets with equal signatures can
merge at CFG joins. Local resolution precedes direct/builtin resolution, and
uninitialized or noncallable locals refuse without fallback.

Indirect dispatch uses the existing bounded iterative frames and verifies
argument order/kinds, caller floor, arity and target signature. Complete
whole-file console authority still applies, including unused target bodies;
a shadowed builtin spelling does not independently derive an effect. Existing
cleanup clears callable values at every execution boundary. Captures, callable
parameters/results, foreign targets and native execution remain outside this
profile.

The new 103-case proof passes. Nine of 45 unchanged raw corpus invocations match,
including six of 38 roots; the complete `paragraphs.matrix` edition is newly
supported. The other 36 remain unmet coverage; all 45 production attempts refuse.
The [Internal Callable Values Log](../../notebook/Development/2026-11-13%20Internal%20Callable%20Values%20Log.md)
records qualification evidence. Full corpus qualification and native execution
remain closed gates. All 38 final jobs pass on 698 unchanged source files, with
independent proof and artifact audits. Native admission bytes and Linux-loader
behavior remain unchanged.

## Bounded immutable typed arrays (2026-11-13)

[ADR 0109](../../docs/adr/0109-add-bounded-immutable-typed-arrays.md) adds explicit
profile 5 for homogeneous `i64`/`text` literals, `LEN` and `GET_INDEX`, with
canonical array helper signatures. Distinct kinds prevent scalar operations
and console formatting on handles. Production admission retains authored intent;
the separate raw validator shares complete syntax, authority and CFG checks.

The caller-owned machine retains 128 descriptors and 1,024 cumulative scalar
elements, at most 256 per literal, until execution ends. Aliases and returned
arrays remain valid alongside computed text; empty literals consume descriptors.
Preflight checks precede allocation, exhaustion is explicit and every exit
scrubs storage. Out-of-range reads return typed defaults under the pinned
reference's default bounds semantics. Mutation and raw pointers remain outside
this profile.

The new 87-case proof passes, and all five earlier proofs pass unchanged. Eight
of 45 raw corpus invocations match, including five of 38 root cases; 37 remain
unmet coverage. The complete `control-flow.matrix` edition now runs unchanged.
Production still refuses all 45 independently. The
[Typed Arrays Log](../../notebook/Development/2026-11-13%20Typed%20Arrays%20Log.md)
records qualification evidence and remaining limits. Full corpus qualification
and native execution remain closed gates. All 35 final jobs pass on 692
unchanged source files, with independent proof and artifact audits. Native
admission bytes and Linux-loader behavior remain unchanged.

## Bounded computed text and hexadecimal integers (2026-11-13)

[ADR 0108](../../docs/adr/0108-add-bounded-computed-text-and-hexadecimal-integers.md)
adds explicitly selected profile 4 for text/text `STR_CONCAT` and signed-i64
hexadecimal constants. Earlier profiles keep their grammars and refuse the new
package tags. Production admission still requires authored main intent; the
separate raw text validator keeps the same whole-file authority and CFG checks.

Computed text occupies a fixed 65,536-byte cumulative decoded arena. Immutable
handles survive calls and preserve aliases; no storage is reclaimed until the
execution boundary. Literal operands decode once, and computed results never
re-enter the literal decoder. Complete length/capacity checks precede writes,
resource exhaustion is explicit, and every exit clears all arena bytes. Console
publication preserves its existing authority, payload, output and failure rules.

The new proof compares 55 boundary cases and all unchanged corpus invocations.
Seven of 45 raw invocations match reference output and exit status, including
four of 38 root cases; 38 remain unmet coverage. Production admission independently
refuses all 45. The [Computed Text Log](../../notebook/Development/2026-11-13%20Computed%20Text%20Log.md)
records exact evidence and limits. Full corpus qualification and native execution
remain closed gates. All 32 final qualification jobs pass on 685 unchanged
source files, with independent proof/artifact audits. The four earlier proofs
pass unchanged; native admission bytes and Linux behavior remain identical.

## Host conformance separated from production admission (2026-11-13)

[ADR 0107](../../docs/adr/0107-separate-host-conformance-from-production-admission.md)
adds the opt-in `host_conformance` feature and a distinct raw `checked_edition`.
It uses the profile-3 grammar and the same whole-file authority, reference and
CFG checks, allowing only absence of authored-main intent. Present annotations
remain strict. Production encoding/admission always requires intent, and a raw
witness cannot enter production dispatch or become a production package.
The feature explicitly refuses freestanding builds.

The new proof records 27 boundary cases and independently attempts both paths
on every unchanged corpus edition. Four of 45 raw interpreter invocations match
reference output and exit status: one root case and three auxiliary selections
of the same second edition. The other 41 refuse (32 unsupported forms and nine
edition limits/formats). Production admission still refuses all 45, with its
previous refusal inventory. The original 126-, 77- and 61-case proofs pass
unchanged. Refusals receive no semantic coverage credit.

Raw host execution shares private bounded dispatch, storage clearing and
identity-bound console mediation with the admitted path. It adds no wire
profile, native loader operation or service family. The new proof keeps raw
semantics and production admission in separate ledgers over identical complete
upstream editions. Full interpreter qualification and native execution remain
closed gates.
All 29 final qualification jobs pass on 678 unchanged source files; independent
audits confirm the evidence and original checkout preservation. The [Host Conformance Boundary Log](../../notebook/Development/2026-11-13%20Host%20Conformance%20Boundary%20Log.md)
records measured coverage and qualification evidence.

## Qualified bounded compiler scalar control-flow prerequisite (2026-11-12)

Accepted [ADR 0106](../../docs/adr/0106-admit-bounded-compiler-scalar-control-flow.md)
adds explicitly selected profile 3 in both envelope headers. Profile-1 and
profile-2 entry points keep their accepted contracts and reject profile-3
packages; the new entry point rejects their packages. A shared private parser
policy retains the same immutable witness, identity/intent checks, authority
union and fixed validation storage. There is no parser autodetection.

Only local operands gain `$ny.temp.<ASCII_identifier>.<decimal>` names, bounded
to 128 bytes including the prefix and canonical decimal counter. These are
ordinary function-local slots sharing the existing local cap and definite
initialization rules. Other symbol positions and dotted temporary prefixes
remain outside the profile. Bare `ADD` normalizes to the existing `i64` binary
operation; reachable flow must prove two integer operands. Dead instructions
still receive syntax, reference and authority checks without invented operand
states. The extension does not admit array/floating addition or other untyped
arithmetic.

The same iterative executor and runtime storage/limits are reused. All 27 final
jobs passed on their first attempts, with an independent audit of 672 unchanged
source files. Host suites pass 648 default-kernel, 731 all-feature kernel, 425
xtask, 37 native-runtime, 18 manifest, 37 executor and 38 flow tests. Python
harnesses pass six profile-1, five profile-2 and four profile-3 tests.

The profile-3 proof passes 61 cases: 27 exact semantic matches, one fuel-policy
refusal against a completed finite reference run and 33 admission refusals.
Seven complete pinned-compiler outputs match exactly; the eighth supplies the
finite-reference fuel refusal. Another 28 checks preserve profile-2 raw-syntax
refusals. The existing 126-case
profile-1 and 77-case profile-2 proofs pass unchanged. Each profile's unchanged
corpus run still refuses all 45 candidate interpreter invocations.

Fresh TCG native admission, native delivery and Linux regressions pass at
96/320 MiB. Five retained native admission artifacts are byte-identical to the
prior KVM-qualified checkpoint, preserving its emitted review; historical KVM
evidence remains separate from this increment's fresh runs. Native NIL execution
remains zero, and Linux stops at unanswered sequence-12 `mmap` after eleven
returns. The
[Compiler Scalar Flow Log](../../notebook/Development/2026-11-12%20Compiler%20Scalar%20Flow%20Log.md)
records the final evidence. The accepted profile-2 evidence below remains
historical. No native integration or geometry change is added, and full corpus
qualification and native mediated execution remain gated. Missing authored
intent is not invented or waived to admit the unmodified corpus.

## Qualified bounded host function/control-flow prerequisite (2026-11-11)

Accepted [ADR 0105](../../docs/adr/0105-validate-bounded-function-control-flow-before-host-execution.md)
adds separate profile-2 admission and host execution. Both envelope headers
must select profile 2; each profile refuses the other's packages. The new
validator resolves the whole artifact, unions authority across dead code and
unused functions, and checks reachable flow independently from every function
entry. Stack joins require identical shapes and kinds; local loads require
initialization on every incoming path. Dead instructions receive syntax,
reference and authority checks without invented operand states.

The private witness holds the immutable edition and validated plan. Iterative
execution supports static integer/text calls, integer conditions, loops and
bounded recursion, with at most 16 frames, 256 operand values and 65,536 steps.
Validation has its own fixed storage and transfer bound. Console payloads are
fully checked before sink calls; earlier effects are not rolled back on a later
refusal. Caller-owned host workspaces establish no native stack geometry.
Profile-1 parsing and the native admission loader are unchanged; no native
feature or executable integration is added.

All 25 final jobs passed on their first attempts, with an independent audit of
651 unchanged source files. Host suites pass 648 default-kernel, 731 all-feature
kernel, 425 xtask, 37 native-runtime, 18 manifest, 31 executor and 22 flow tests;
the Python harnesses pass six profile-1 and five flow tests. The existing
126-case profile-1 proof passes unchanged.

The profile-2 proof passes 77 cases: 38 exact semantic comparisons, two exact
traps, four finite policy contrasts, four candidate bounded cases and 29
admission refusals, plus eighteen profile-1 raw-syntax refusals. The retained
reference run captures 97 compiler calls and 45 interpreter calls across 38 root
fixtures. All 45 candidate corpus attempts remain admission refusals. The full
unmodified corpus and native mediated-execution gates remain closed.

Fresh TCG native admission, native delivery and Linux regressions pass at
96/320 MiB. Five retained native admission artifacts are byte-identical to the
previous KVM-qualified checkpoint, preserving its emitted review; there is no
fresh KVM run in this increment. Native NIL execution remains zero, and Linux
still stops at unanswered sequence-12 `mmap` after eleven returns. The
[Program Flow Executor Log](../../notebook/Development/2026-11-11%20Program%20Flow%20Executor%20Log.md)
records the final evidence and retained development attempts. The prior
accepted profile-1 and native evidence below remains separate.

## Previous bounded host NIL execution prerequisite (2026-11-11)

Accepted [ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md) adds an experimental `no_std`, unsafe-free executor
for the admitted profile-1 NIL subset. It consumes the immutable admission
witness, runs `main`, preserves full-width integer results and mediates every
console request through explicit identity, authority and output limits. It is
host-only; no native vessel links the executor.

All 24 final qualification jobs pass on 631 unchanged source files. The rebuilt
native admission loader also passes TCG/KVM regressions, with 18,666 RX bytes
and a 13,440-byte conservative stack estimate inside its existing profile.
The bounded differential proof passes 126 cases: 100 exact semantic matches,
20 matching arithmetic refusals and six explicit output-policy refusals. The
three complete compiler fixtures return 42, 0 and 79, with exact console bytes.
The unchanged reference suite passes all 38 root fixtures and its auxiliary
checks. Every one of its 45 interpreter invocations is retained and attempted
by the candidate; all remain admission refusals, not compatibility passes.

This checkpoint did not qualify function or control-flow semantics. The newer
profile-2 work above addresses a bounded subset; full corpus qualification,
aggregates, faults and wider service families remain open. Native effect
mediation and execution are also unqualified. The
[Host Program Executor Log](../../notebook/Development/2026-11-11%20Host%20Program%20Executor%20Log.md) records the bounded evidence, reproduction
commands and remaining gates. Linux remains at its unanswered sequence-12
`mmap` boundary.

## Qualified native compiler-to-manifest admission (2026-11-11)

Accepted [ADR 0103](../../docs/adr/0103-admit-compiler-produced-manifests-in-a-native-loader.md)
connects complete compiler output to manifest admission in ring 3. An explicit
compiler option preserves authored context while omitting generated external
registration. The loader reads an immutable package, rederives identity, intent
and authority, and applies an explicit workload ceiling. Bootstrap delivery
grants and diagnostic reports do not become workload authority.

All 24 final qualification jobs passed on 624 unchanged source files. The same
image passed TCG and AMD KVM at 96/320 MiB: four admissions, six semantic refusals,
twelve reads and one witness-gated loader marker per boot, with complete cleanup.
Three provisioning refusals per backend also passed. The existing delivery
profile passed fresh TCG/KVM regressions, and Linux remains at its unanswered
sequence-12 mmap boundary. Eight focused compiler tests passed.

The measured 18,874-byte loader uses five RX pages, a 128 KiB arena and a guarded
32 KiB stack. The reviewed stack sum is 13,424 bytes for this exact artifact.
The kernel shares the qualified ownership/delivery lifecycle and does not parse
NIL. No NIL edition executes in that native loader; interpreter corpus qualification
and mediated execution remain separate. The
[Native Manifest Loader Log](../../notebook/Development/2026-11-11%20Native%20Manifest%20Loader%20Log.md)
records artifact identities, limitations and retained attempts.

Reproduce the retained proof with `./djinn run -- native-manifest-smoke`.
`./djinn run -- native-manifest-image` builds its inspected image and external packages;
`./djinn run -- native-manifest-inspect` inspects the loader artifact. The installed SDK
is unchanged; fixture provenance identifies the separately qualified compiler.

## Previous host program-manifest admission (2026-11-11)

Accepted [ADR 0102](../../docs/adr/0102-admit-bounded-program-semantic-manifests.md)
implements a shared `no_std` derivation and admission component with host
pack/inspect commands. The bounded textual NIL profile derives console
authority from every accepted function, retains one plain authored main intent
and binds both to the exact edition's SHA-256. The proof's unsigned `.re`
envelope must match independent rederivation and an explicit workload ceiling.
The suffix records a host fixture convention. Native objects have no extension
under [ADR 0184](../../docs/adr/0184-one-root-and-tagged-files.md). The borrowed
admission witness records a host policy result and confers no live native grant.

All 25 final jobs passed on their first attempts against 608 unchanged source
files. Host suites passed eighteen manifest, nine focused tooling, 644 default
kernel, 727 all-feature kernel, 411 xtask and 35 native runtime tests, together
with 1,659 mutation refusals and twenty CLI cases. Fresh TCG native and Linux
regressions passed at 96/320 MiB; the native image is byte-identical to qualified
edition-delivery baseline `914d942`, and Linux's sequence-12 boundary is
unchanged. This increment reran TCG only; the earlier TCG/KVM native evidence
remains separate below. The
[Program Manifest Admission Log](../../notebook/Development/2026-11-11%20Program%20Manifest%20Admission%20Log.md)
records the separate evidence.

Positive fixtures are hand-authored NIL checked by the SDK context inspector.
Complete compiler outputs remain negative fixtures because their external
`nilaix` registration helper is outside the admitted profile. That checkpoint left compiler integration, native admission and interpreter
qualification open. ADR 0103 above now supplies the bounded compiler bridge and
native admission; interpreter corpus qualification remains next. This increment executes no edition and changes no
Linux execution boundary or stable public ABI.

## Qualified native program edition reads (2026-11-11)

Accepted [ADR 0101](../../docs/adr/0101-deliver-bounded-native-program-edition-bytes.md)
adds bounded positional reads from one controller-bound immutable edition to
the experimental ANPG gate. Complete destination preflight precedes source
access, exact copied bytes precede receipt commitment, and EOF consumes a
sequence without copying. Live task/handle checks, unchanged destinations on
rejection, scratch clearing and explicit source release bound the service.

The measured client is 5,605 bytes, admitted as two RX pages only through the
named program profile. Its 64 KiB arena and the native application's eight RX
pages and 32 KiB arena retain their bounds. Preparation ends its allocator
borrow before guest entry; teardown validates the resumed continuation before
fresh allocator acquisition. The service probe checks reacquisition and nested
denial while preserving the complete saved frame.

All 30 final jobs passed on 598 unchanged source files. The same reviewed image
passed at 96 MiB and 320 MiB under TCG/Nehalem and AMD KVM/host: seven committed
edition reads, seventeen rejections, 8,203 delivered bytes including repeated
ranges, preserved caller frames and complete source/allocator restoration per
successful boot. Three provisioning refusals per backend also passed. Host
suites passed 644 default-kernel, 727 all-feature-kernel, 402 xtask and 35 native
runtime tests; focused program and tooling suites passed 24 and 12 respectively.
Evidence, artifact identities and preliminary attempts are recorded in the
[Edition Read Log](../../notebook/Development/2026-11-11%20Native%20Program%20Edition%20Read%20Log.md).
The source contains synthetic binary bytes. Native semantic-manifest integration
and the selected Rust interpreter's corpus qualification remain open; the host
admission increment is recorded above. Linux remains
at the unanswered sequence-12 boundary recorded below; no additional Linux
execution or stable public ABI is established.

## Qualified native program console baseline (2026-11-11)

Proposed [ADR 0100](../../docs/adr/0100-qualify-native-program-console-transport.md)
connects the ANPG console grant to a bounded `int 0xf4` service. The retained
live task/handle binding admits a complete owned-memory copy, validates UTF-8
and control characters, and commits sequence/length only after synchronous
publication. Rejections preserve output and sequence; exit revokes the binding.
The native fixture verifies two exact messages totaling 60 bytes, sixteen
rejected requests across two arena bases, checked application replies and full
cleanup. All 27 final jobs passed on 503 unchanged source files, including the
96 MiB and 320 MiB proofs under TCG/Nehalem and AMD KVM/host with an identical
image. Exact evidence and failed attempts are recorded in the
[Native Program Console Log](../../notebook/Development/2026-11-11%20Native%20Program%20Console%20Log.md).
The isolated change is based on upstream `main` at `87e365d`, retaining the
existing Ny input, visible-failure and address-space-yield work together with
the Linux loader-input re-pin. Qualification covers that combined baseline;
the earlier development-checkout proof remains separate preliminary evidence.

No edition is mapped or executed by this proof. The
[Runtime Owner Reply](../../notebook/Development/2026-10-15%20NIL%20Runtime%20into%20Anomalous%20%E2%80%94%20Runtime%20Owner%20Reply.md)
selects a bounded Rust interpreter with differential corpus qualification.
The qualified baseline above adds bounded edition delivery; ADR 0093's native
semantic-manifest integration remains open. The pre-existing handwritten
interpreter is preserved unlinked;
its permissive parsing does not establish application readiness. The service is
experimental and does not stabilize the native application ABI.

The Linux regression for this native console checkpoint preserves sequence-12
`mmap(0x100028000, 0x189000, 5, 0x812, 3, 0x28000)` at both RAM sizes, after
eleven returns. This is an unanswered interpreter request, before main entry;
the historical length was `0x198000` before the package re-pin.
[ADR 0098](../../docs/adr/0098-model-source-backed-executable-replacement.md) adds a
host-only permission model. [ADR 0120](../../docs/adr/0120-return-the-pinned-linux-executable-mapping.md)
records the subsequent live adapter and authenticated reply. The native ANEL
ELF route and Linux image planning are implemented subsets. Dynamic linking,
main executable entry and Linux
exit remain separate gates.

## Existing Linux execution evidence

Historical product direction (2026-10-07):
[ADR 0073](../../docs/adr/0073-run-linux-antimatter-through-the-linux-veil.md) selected the
existing Linux Antimatter build through the Linux veil. Its loader and
Linux personality prerequisites inform the Antimatter Next ELF comparison in
[ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md).

[ADR 0074](../../docs/adr/0074-plan-linux-images-and-initial-stacks.md) now supplies
opt-in, allocation-free Linux ELF64 multi-segment/PIE planning and initial-stack
construction. Host tools inspect unchanged `true`, interpreter, libc and
Electron bytes without executing them.
[ADR 0075](../../docs/adr/0075-prove-owned-multi-region-launch.md) supplies a separate
native nine-region proof with exact initialized executable intervals, high user
stacks, missing supervisor ancestry and retained source/permission ownership.
Its synthetic GPR-only tasks do not run the inspected Linux images.
[ADR 0076](../../docs/adr/0076-prove-owned-loader-sources.md) implements copied and sealed
native sources that survive producer retirement, qualified under TCG/KVM and
VirtualBox as recorded in the [Owned Loader Sources Log](../../notebook/Development/2026-10-07%20Owned%20Loader%20Sources%20Log.md).
[ADR 0077](../../docs/adr/0077-prove-task-owned-fs-bases.md) now qualifies native
per-task FS bases across entry, timers, fault-to-peer return and retirement,
with actual FS-relative memory checks under TCG/KVM and VirtualBox. All sixteen
required checks and ten affected regressions passed; the
[Task-owned FS Bases Log](../../notebook/Development/2026-10-07%20Task-owned%20FS%20Bases%20Log.md)
records the source/artifact and memory evidence. This isolated GPR proof retains
zero GS/KERNEL_GS bases and disables FSGSBASE. Existing application/Linux
profiles retain their zero-TLS requirements.
[ADR 0078](../../docs/adr/0078-compose-linux-fs-and-eager-cpu-ownership.md) separately
qualifies the opt-in three-task Linux FS/eager-CPU composition. Linux option
numbers and errors remain userspace policy; native staging binds an FS update
to the exact suspended caller and scheduler reply. Actual FS canaries, selected
caller FP witnesses, timer entry/return, cooperative switching and fault/exit
cleanup are covered. All three eager images start clean and peers retain zero
FS; this fixture does not seed distinct live FP patterns in both peers.

TCG/KVM 96/320 MiB boots, bounded captures and all 28 required/affected targets
passed. VirtualBox refused the existing `application_cpu_amd_error_pointers`
capability gate before userspace and was powered off. It is not a successful
Linux TLS guest proof. The
[Linux FS and Eager CPU Log](../../notebook/Development/2026-10-07%20Linux%20FS%20and%20Eager%20CPU%20Log.md)
retains the qualification receipts.

[ADR 0079](../../docs/adr/0079-reach-an-unchanged-linux-interpreter-service-boundary.md)
records the previous one-boundary checkpoint, connecting unchanged `true` and
its interpreter to owned mappings and a real
Linux initial stack. A separate privileged QEMU input supplies retained source
bytes; the host constructs the native plan and ELF interpretation stays outside
the kernel. That default-off proof ran the unchanged interpreter beside a
native peer and userspace veil.

TCG and KVM runs at 96/320 MiB reached the interpreter's genuine syscall 12,
`brk(0)`, at `0x600284c9`. The userspace veil selected unsupported retirement
with `-ENOSYS` result bits. The caller was never resumed and no Linux exit was
observed; the three tasks and their source, mapping, TLS and CPU owners were
retired with resource restoration. This establishes interpreter execution to a
service boundary, not execution of the main `true` entry or completion of
`true`. The TCG/Intel and KVM/AMD runs used identical retained kernel/image bytes.
Missing input, wrong length and wrong hash were rejected in the provisioning
tests. VirtualBox booted but refused `application_cpu_amd_error_pointers` and
was powered off; this is not a successful VirtualBox execution proof. The
29-target regression run, additional fresh CPU-workspace regression and final
evidence audit passed. Independent baseline reviews explain every changed image;
no OOM was observed. The
[Linux Loader Entry Log](../../notebook/Development/2026-10-08%20Linux%20Loader%20Entry%20Log.md)
retains the exact artifacts, failures, memory records and qualification limits.

[ADR 0080](../../docs/adr/0080-resume-an-unchanged-linux-interpreter-after-a-userspace-reply.md)
records the preceding increment of the same opt-in profile: one userspace reply and a
second genuine syscall. TCG and KVM at 96/320 MiB passed with identical image
bytes. The veil answered `brk(0)` with the plan-derived current break,
`0x40009000`; the complete saved-frame comparison shows only RAX changed.
The unchanged interpreter resumed and reached syscall 21, `access`, at
`0x60029489`, with mode 4 and pointer `0x60033720`. The retained read-only
interpreter bytes at that pointer contain `/etc/ld.so.preload`.

The second call was recorded and retired with userspace-selected `-ENOSYS`
bits; those bits were not returned to Linux. The thirteen-record proof requires
two raw calls, one caller return, seven native calls, three retired tasks and
complete source/mapping/TLS/CPU cleanup. Provisioning tests again rejected all
three malformed-input cases. VirtualBox booted but refused
`application_cpu_amd_error_pointers` before userspace and was powered off. The
29-target regression run and final evidence audit passed; all five development
baseline images remained byte-identical and no OOM was observed. The
[Linux Loader Reply Log](../../notebook/Development/2026-10-08%20Linux%20Loader%20Reply%20Log.md)
retains the final qualification evidence and the reviewed audit-label correction.

[ADR 0081](../../docs/adr/0081-answer-an-unchanged-loader-file-probe-in-userspace.md)
qualifies the preceding preload-file reply. Existing native operation 18 copies the
actual suspended caller pathname under sealed authority; the userspace veil
returns `-ENOENT` for that exact, explicitly declared absent name. Six rejected
native copy probes and nineteen successful byte reads precede the second
RAX-only reply. The unchanged interpreter resumes to a third real syscall,
`openat(AT_FDCWD, "/etc/ld.so.cache", O_RDONLY | O_CLOEXEC, 0)`, where it is
retired without another Linux return. The third pathname is reconstructed from
retained source, not copied by the guest in this proof.

TCG/KVM at 96/320 MiB, three negative provisioning boots, all 29 regression
targets and the final evidence audit passed. The fifteen-record proof covers
three raw calls, two returns, 34 native calls, 25 copy attempts (nineteen
successes, six rejections), cleared scratch and complete retirement of all
three owners. All five baseline images remained byte-identical, all 482 frozen
source files remained unchanged and no OOM was observed. VirtualBox's CPU
capability refusal and poweroff remain separate. The
[Linux Loader Access Log](../../notebook/Development/2026-10-08%20Linux%20Loader%20Access%20Log.md)
records final qualification and evidence limits.

[ADR 0082](../../docs/adr/0082-answer-the-loader-cache-probe-with-fresh-caller-authority.md)
advances to three actual Linux returns. The private v3 userspace policy explicitly
declares the cache absent too. Fresh sealed caller authority supplies seventeen
copied cache bytes, after six additional rejected copy probes. Separate reply
journals and verified clearing prevent the prior pathname from being reused as
evidence. The kernel still does not interpret either Linux name or result.

All four TCG/KVM 96/320 MiB runs reach a fourth `openat` at `0x60029743`,
with pathname pointer `0x7fff0000eec0` inside the writable stack. That pathname
was not copied and cannot be reconstructed from the original source. The fourth
request is retired without a Linux return. Seventeen ordered records prove
three RAX-only replies, four raw calls, 59 native calls, 48 copy attempts
(36 successes and twelve rejections), cleared scratch/journals and complete
three-task resource restoration. All 29 regression targets passed, including
the repaired presentation capture waiter. Negative source provisioning and the
final evidence audit passed; all five baseline images remained identical and
no OOM was observed. VirtualBox's CPU capability refusal and poweroff remain
separate. The
[Linux Loader Cache Log](../../notebook/Development/2026-10-08%20Linux%20Loader%20Cache%20Log.md)
records qualification and the retained first presentation failure.

[ADR 0083](../../docs/adr/0083-observe-the-loaders-live-pathname-before-file-service.md)
now qualifies authenticated observation of that live pathname. All four
TCG/KVM 96/320 MiB runs copied
`/lib/x86_64-linux-gnu/glibc-hwcaps/x86-64-v2/libc.so.6` from the owned stack:
55 bytes including NUL, with the complete terminal caller frame unchanged.
Each eighteen-record proof reports four raw calls, three returns, 120 native
calls and 109 copy attempts (91 successes, eighteen rejections), then complete
retirement. This measures the actual request without assigning namespace
meaning or returning a fourth result. The 256-byte pathname capture budget
applies only to this Linux compatibility proof.

All 29 required/affected targets, negative provisioning and the final evidence
audit passed. All five development images remained identical, all 482 frozen
source files remained unchanged and no OOM was observed. VirtualBox refused
the existing CPU capability gate and powered off. The
[Linux Loader Live Path Log](../../notebook/Development/2026-10-11%20Linux%20Loader%20Live%20Path%20Log.md)
records the independent reviews, exact captures, corrected lint failure and
memory/evidence limits.

Accepted [ADR 0084](../../docs/adr/0084-model-read-only-userspace-file-services.md)
qualifies the portable userspace file-service foundation on the host. The default-off `read-only-files` module declares a complete scoped
namespace of exact byte names, distinguishing absence from out-of-scope or
unsupported requests. Borrowed immutable object/version bytes remain pinned
through task-incarnation descriptor lifetimes, including replacement of the
same name in another view. Open, bounded sequential read and close update local
state only after a synchronous publication callback commits; rejection preserves
committed state, while an unknown outcome or callback unwind revokes the service.
Explicit per-instance budgets introduce no global path length or depth limit
for the Linux adapter. Its namespace is separate from the flat native file root.

The host qualification binds held libc bytes at the base library name
and declares the observed hwcaps candidate absent within its configured view.
That declaration does not change the running guest namespace. The existing v3
guest policy still declares only preload/cache absence, and the ADR 0083 guest
baseline still returns exactly three results before capturing and retiring the
fourth request. No fourth guest return or successful guest file open is added.

Both independent descriptor tables delivered all 2,190,608 libc bytes exactly;
the host verifier checked all 2,739 read publications. All 29 regression commands,
fresh TCG/KVM 96/320 MiB proofs and the final evidence audit passed; five baseline
images remained identical. The guard stopped an earlier host-pressure spike,
then a complete retry passed with unchanged limits. No OOM was observed.
VirtualBox's existing capability refusal remains separate. The
[Read-only File Service Log](../../notebook/Development/2026-10-11%20Read-only%20File%20Service%20Log.md)
records both host and guest evidence and their limits.

[ADR 0085](../../docs/adr/0085-native-retained-file-source-reads.md) adds a separate
retained file source to the default-off guest proof. The native veil reads the
complete pinned libc in bounded chunks while invocation 4 stays suspended.
The source adds 535 owned pages and one lease, without changing the launch plan,
its 512 KiB source budget, the 88 Linux user pages or the existing three replies.
A distinct native deployment binding leaves ANLPOL03 unchanged. The kernel
checks both its delivered stream and a report derived from bytes consumed by
userspace. Ten rejected reads preserve destination witnesses. The
[Native File Source Log](../../notebook/Development/2026-10-11%20Native%20File%20Source%20Log.md)
records qualification and exact remaining limits.

TCG/KVM at 96/320 MiB and all 29 required/affected commands passed. Six negative
provisioning cases refused before userspace entry. The final audit preserves an
earlier pressure abort and a narrowly reviewed diagnostic-only editor image
change; no OOM kill was observed. VirtualBox still refuses its existing CPU
capability gate and does not qualify this source-read path.

The portable file-service model now also borrows an immutable source provider
under [ADR 0086](../../docs/adr/0086-read-immutable-file-sources-in-bounded-chunks.md).
Bounded reads use caller-owned scratch and per-invocation context, with exact
delivery required before publication. The default slice API shares its offset
planning and commit path. Scratch clearing is logical, with no claim of volatile
erasure or abort-time cleanup. That portable checkpoint required a native
adapter for the retained source operation.
Independent host verification reconstructed the pinned libc for two clients
and checked 2,755 operations. All 29 required/affected commands passed; fresh
TCG/KVM 96/320 MiB runs preserved the earlier native proof and all five baseline
images remained identical. The
[Bounded File Backend Log](../../notebook/Development/2026-10-13%20Bounded%20File%20Backend%20Log.md)
retains exact source, transaction, artifact and memory evidence.
The native integration under
[ADR 0087](../../docs/adr/0087-return-native-file-service-replies-to-the-linux-loader.md)
now returns a successful libc open and read to the unchanged Linux interpreter.
The userspace veil derives missing candidate files/directories from its explicit
complete namespace, opens `libc.so.6` as fd 3, and returns 832 pinned source bytes.
Authenticated caller/service context, staged copyout, actual caller readback and
the delayed exact acknowledgement join portable descriptor/offset publication.
At that checkpoint the next actual unsupported request was
`pread64(fd=3, count=840, offset=64)`; the normal run had eight calls and seven
Linux returns, with offset 832.

TCG and KVM at 96/320 MiB pass the same image's three fresh lifetimes: normal
publication, a fault after staging before publication, and an injected unknown
local result after an accepted read. The dependent pair retires, private/staged
bytes are cleared and an independent peer finishes with restored ownership.
The unknown-result case fences the portable service without replaying the read.
Six negative provisioning cases pass. VirtualBox still refuses its CPU capability
gate before userspace; cleanup powers it off. All 29 required/affected checks and
the final CPU workspace image restoration passed. The baseline review admits
only the editor's diagnostic line-number
changes; other development images remain identical. No OOM was observed. The
[Native File Replies Log](../../notebook/Development/2026-10-13%20Native%20File%20Replies%20Log.md)
retains exact artifacts, failed attempts and claim boundaries.

The positional-read integration under
[ADR 0088](../../docs/adr/0088-read-linux-files-without-advancing-descriptor-offsets.md)
now returns the 840-byte ELF program-header range at libc offset 64. The shared
portable read plan keeps the explicit source offset separate from the retained
descriptor offset. An exact delayed acknowledgement advances the sequence
watermark to 8 while the sequential offset remains 832. The real interpreter
then requests `fstat(fd=3)`, syscall 5, after nine calls and eight Linux returns.

TCG and KVM at 96/320 MiB qualify identical reviewed image bytes across five
fresh lifetimes: normal delivery, both existing sequential-read fault cases,
and corresponding positional-read cases. Two retained delivery journals keep
earlier observations intact; independent host verification compares each actual
source range, caller bytes and saved frame. Six source-provisioning refusals
pass. VirtualBox still refuses its CPU capability gate before userspace and is
powered off. All 29 required/affected checks and final CPU workspace image
restoration pass; all five development baseline images remain byte-identical.
Peak guarded memory is 2.60 GiB, with no observed OOM or pressure abort.
The [Positional File Reads Log](../../notebook/Development/2026-10-13%20Positional%20File%20Reads%20Log.md)
records the implementation, exact evidence and retained failed attempts.

[ADR 0089](../../docs/adr/0089-publish-open-file-metadata-through-the-linux-veil.md)
now qualifies open-file metadata and the following repeated positional read.
The portable service publishes retained object/version/length without provider
I/O or offset changes; the Linux adapter explicitly encodes all 144 stat bytes,
returns zero and requires a distinct copied-length acknowledgement. The unchanged
interpreter then reaches syscall 9, `mmap(NULL, 2231696, PROT_READ,
MAP_PRIVATE | MAP_DENYWRITE, 3, 0)`, after eleven calls and ten Linux returns.
That mapping is unsupported and retired without a Linux return or exit.

TCG/KVM at 96/320 MiB pass identical reviewed artifacts across seven lifetimes,
with four normal delivery journals, per-delivery rejection probes and complete
fault cleanup. The first three-journal image failed at the repeated read; its
evidence remains distinct. Fresh review and independent physical verification
qualify the correction. All six provisioning refusals and 29 required/affected
checks pass, the CPU workspace image is restored, and all five development
baseline images are byte-identical. Peak guarded memory is 2.18 GiB with no
observed OOM or pressure abort. VirtualBox retains its CPU capability refusal
and verified poweroff. The
[Open File Metadata Log](../../notebook/Development/2026-10-13%20Open%20File%20Metadata%20Log.md)
records exact evidence and the runtime-mapping handoff.

[ADR 0090](../../docs/adr/0090-retain-runtime-mapping-transactions.md) introduces the
next kernel ownership prerequisite: an isolated runtime mapping transaction
that retains a complete virtual extent, its populated prefix and the backing
owner. Publication rejection permits retry; accepted or uncertain publication
requires explicit withdrawal before cleanup. Fifteen new transaction tests in
the 626-test kernel suite, strict lint and all 29 required/affected regressions
passed. Five development images remain identical; a deadline and a host-pressure
abort are preserved separately, with no observed OOM kill. It adds no live caller
mapping or Linux reply. The
[Runtime Mapping Transactions Log](../../notebook/Development/2026-10-13%20Runtime%20Mapping%20Transactions%20Log.md)
records this separate mechanism and its integration requirements.

[ADR 0091](../../docs/adr/0091-release-allocator-borrows-before-userspace.md) now
qualifies allocator access from the authenticated service path. Preparation's
allocator borrow ends before guest entry; every one of seven lifetimes records
two ordinary service borrows and one refused nested borrow. Fresh kernel emitted
reviews, the strict oracle and an independent crosscheck pass identical reviewed
artifacts under TCG/KVM at 96/320 MiB, preserving caller state and fault cleanup.
All thirty required/affected regressions and six provisioning refusals pass.
The final audit retains all failed attempts and records no new observed OOM
kills; soft-limit reclaim occurred without a hard-cap event. VirtualBox's CPU
capability refusal and verified poweroff remain separate. The qualified code
checkpoint is `6e30506`, excluding Claude's later ADR 0094 shared-core work.
The [Allocator Service Lifetime Log](../../notebook/Development/2026-10-13%20Allocator%20Service%20Lifetime%20Log.md)
records exact source, artifact and receipt identities for that checkpoint.

Accepted [ADR 0095](../../docs/adr/0095-prepare-and-cancel-authenticated-source-mappings.md)
connects authenticated service allocation to a real retained source and the
caller's actual mapping plan. Native operation 25 prepares, inspects and cancels
an isolated unpublished tree: 535 populated pages, 545 reserved virtual pages,
five table frames, 752 zero-padding bytes and ten absent tail pages. Source
readback, permissions, absent pages, accounting and caller preservation are
checked before cancellation returns the native page counts. One normal
preparation and nine refusals include the rejected replay; the six earlier
fault lifetimes perform no mapping work. The separate allocator 2/1 probe is
preserved and does not count all allocation callbacks.

Fresh kernel and native emitted reviews precede four passing TCG/KVM boots at
96/320 MiB; the strict oracle and independent physical crosscheck agree. All
thirty required/affected regression jobs and six provisioning refusals pass.
The first KVM attempt's guest timeout and the first regression attempt's outer
deadline during kernel lint remain failed attempts. VirtualBox separately refuses
its CPU capability gate and is verified powered off. The
[Live Mapping Preparation Log](../../notebook/Development/2026-10-15%20Live%20Mapping%20Preparation%20Log.md)
records exact identities, remaining evidence limits and the final memory audit.

Accepted [ADR 0096](../../docs/adr/0096-retain-publish-and-withdraw-blocked-caller-mappings.md)
qualifies retained source ownership, inactive caller-tree publication, composed
user-copy inspection, and withdrawal with invalidation before cleanup. The
published owner is retained across native gates; uncertain outcomes retain all
resources and bar caller continuation. The selected ten/three circle policy
comes from the actual retained owner, not a user handle or an observed count.

Fresh kernel and native emitted reviews, four TCG/KVM boots at 96/320 MiB,
independent physical verification, six provisioning refusals and all thirty
required/affected regression commands pass. The first formatting attempt remains
failed evidence. VirtualBox separately refuses `application_cpu_amd_error_pointers`
and is verified powered off; it has no loader-execution pass. The final audit
records fifteen guarded scopes and sixty attempted jobs, no overlapping guarded
job intervals and no observed OOM kill. Soft-limit reclaim occurred during
`make check`, without a hard-cap event.
The [Mapping Publication Log](../../notebook/Development/2026-10-15%20Mapping%20Publication%20Log.md)
records the source, emitted review, physical evidence and current baseline image
comparison, including its runtime coverage limits.

At that historical publication checkpoint, the caller remained suspended at
sequence 11 after ten Linux returns. ADR 0097 and the current checkpoint above
subsequently qualify the first mmap return and the next request. The
read-only, non-executable candidate is never selected as a running caller
mapping. This slice adds no post-publication guest fault injection and proves
no Linux mmap return, main `true` entry, dynamic linking, Linux exit or Antimatter
execution. Next qualify hardware-use ownership, safe caller activation and the
exact authenticated userspace Linux mmap reply, then observe the next interpreter
request. Foreign syscall and ELF policy remain in userspace.
Other file operations, dynamic mapping/protection, dependency loading and
TLS/libc startup remain needed for a real `true` exit and the larger
Antimatter/Electron environment. Proof-local work budgets introduce no global
path ceiling. The dated audit below records earlier scopes.

Date: 2026-10-04 (bounded native replacement and ELF comparison qualified)

This audit separates implemented mechanisms from proposed formats and the
remaining execution prerequisites. It does not stabilize an ABI or select wire
fields. The user has selected kernel foundations first, then native Antimatter
running and rendering in userspace under
[ADR 0045](../../docs/adr/0045-select-native-antimatter-ny-and-hag-direction.md).
Ny is the official language direction for Anomalous and HAG; HAG is the compute
runtime intended to replace Vulkan. Their native ports remain open. The latest
user decision selected a native ABI baseline followed by an explicitly scoped
ELF path. That bounded userspace loading comparison is now qualified under
proposed [ADR 0051](../../docs/adr/0051-prove-userspace-elf-loading-against-native.md).
The Linux copy of Antimatter on the host outside the VM
supplies the behavioral reference; guest Linux startup and a bounded syscall
personality are qualified within proposed ADR 0052's fixed record-device proof.
ADR 0053 implements a separate userspace policy vessel; its bounded three-task
qualification passed 39 matrix jobs and two restorations. ADR 0054 now qualifies
a fixed two-caller shared service through 41 qualification checks and two restorations.
ADR 0055 implements bounded native startup and private arenas; all 43 qualification checks and two image restorations passed. ADR 0056 qualifies the bounded native RAM document service. ADR 0057 qualifies its bounded ELF comparison; all 48 qualification checks and two development-image restorations passed.
ADR 0058 qualifies native editor replacement with the same service retained;
all 50 qualification checks and two development-image restorations passed.
ADR 0059 qualifies the matching bounded userspace ELF replacement comparison;
all 52 qualification checks and two development-image restorations passed.
Windows and macOS comparisons follow later. Antimatter is largely Electron today.
The first native contract proof uses a bounded Rust
client under proposed [ADR 0050](../../docs/adr/0050-prove-a-bounded-native-application-contract.md);
it does not attempt a full Electron, Antimatter, or Ny runtime port.

Executable framing, execution ABI, and application services are separate
contracts. PE/COFF plus a Windows personality, Mach-O plus a Darwin personality,
and ELF plus a named personality each need their own admission and runtime
evidence. ADR 0049's Ny ELF object is a native build input, not evidence of
Linux execution. Antimatter is the intended first real multi-ABI application
test: compare matching behavior, resource ownership, surface/input and workspace
service results, and fault/exit cleanup against the native baseline. State
unsupported behavior explicitly; neither readable bytes nor a visible frame
establishes foreign or Electron compatibility.

## What exists

| Boundary | Implemented evidence | Limit |
| --- | --- | --- |
| Native rites | `anomalous-abi` has fixed-width 40-byte call/reply prefixes, explicit rights declarations, bounded payload classifications, and little-endian helpers; accepted ADR 0019 proves task-bound admission. | Experimental operation numbers and schema; declaration is not authority, and this is not a stable application or syscall ABI. |
| Semantic invocation | `invocation_header` carries shared human/machine intent and identity fields. | Its documented milestone-0 representation is target-native; canonical serialization and version negotiation remain open. |
| Fixed native execution | Build tooling inspects linked vessel ELF files; feature/development runtimes copy known payloads into owned mappings and construct internal task bounds. | No versioned general launch descriptor or arbitrary application admission; ADR 0051 separately adds the bounded runtime ELF adapter below. |
| Scheduling and isolation | Accepted proofs cover private roots, generational identities, two PIT preemptions, exact known faults, restart, copied IPC, and bounded wake paths. | These are fixed experiments, not a production dispatcher or general process lifecycle. |
| Memory planning | Kernel-private, unsafe-free planners validate up to eight user regions, eight exclusions, exact executable membership, and a 32-frame user-tree budget; separate typed physical/high-half virtual geometry supports checked range translation. All 19 new tests and 23 regression targets passed. | Metadata only: no leases, pointers, page-table construction, activation, live low-address mapping, or allocation rollback. |
| Owned inactive construction | A retained stage owns the planned table arena and per-region data leases, populates and validates every entry, and supports cleanup retries after partial failure. A temporary supervisor RW+NX high alias supplies privileged access under the bootstrap root. All 24 regression targets passed, including two-size memory proofs under TCG and KVM. | User-only roots remain inactive and contain no resident kernel mappings. The alias is a temporary BSP proof; no permanent layout, low-root activation, global W^X, or general application launch. |
| Resident activation | Proposed ADR 0043 adds explicit supervisor kernel/stack mappings and a retained activation session for two low-user roots; native evidence covers root switching, physical-alias collisions, exact CPL0 permission faults and complete restoration. | Bounded BSP proof only. No permanent layout, ring-3 launch integration, safe arbitrary user-copy, general fault policy, or global W^X. |
| Owned low-address user execution | Proposed ADR 0044 enters two real GPR-only tasks with owned roots, declared initialized-code membership, guarded stacks, four exact resumed reports, B's contained supervisor-read fault, A's exit, and complete lifetime cleanup. All 24 validation targets passed, including 96-MiB/320-MiB memory proofs under TCG and KVM, on 240 unchanged frozen source/configuration files. | Removable nonscheduled fixture with a private handshake. No general native launcher, syscall ABI, arbitrary user-copy, extended CPU-state ownership, or permanent layout. |
| Retained prepared launch | Proposed ADR 0046 composes mapping population and circle attachments without publishing a task, then commits task creation explicitly. `cancel_unstarted` and retained cleanup cover thirteen native failure/cancellation cases before the original two users execute through the owner. All 24 regression targets passed on 254 unchanged non-documentation files, including 96-MiB/320-MiB TCG/KVM proofs. | At that checkpoint, the same three-region GPR-only unscheduled fixture with a trusted population callback; no general launcher, artifact ABI, scheduler integration, or Antimatter execution. |
| Retained-launch sustained dispatch | Proposed ADR 0047 composes two prepared owners, high-alias privilege stacks, unstarted admission rollback, and clear/release retries with 64 preemptions, one exact UD2 fault, and 16 survivor ticks. Focused tests, 96-MiB/320-MiB TCG/KVM proofs, and all 26 targets qualified across documented phases; 258 final frozen files remained unchanged. | Two-task GPR-only feature proof; faulted ownership lasts until both tasks are terminal. No stable ABI, general loader, FPU/TLS ownership, or selected application CPU/copy/fault profile. |
| Internal application profile | Proposed ADR 0048 implements eager x87/SSE2 ownership, current-task copies bounded to 4096 bytes, selected #DE/#UD/#GP/#PF containment, and last-current fault cleanup. All 28 targets passed on 265 unchanged frozen files, including two-size TCG and actual AMD-host KVM proofs. | Trusted removable fixture, not full untrusted-program admission. No TLS, AVX/XSAVE, #MF/#XM recovery, stable ABI, general loader, or Ny startup qualification. |
| Bounded Ny object | Proposed ADR 0049 compiles one scalar source with the pinned SDK and preserves its emitted object, linking an inspected startup shim for initialized data, generated integer/f64 work, timer returns and failure/peer contrast. All 30 targets passed on 272 unchanged frozen files, including two-size TCG/AMD-host KVM proofs. | One fixed object and four narrow runtime hooks; no hosted runtime, general Ny target, arbitrary executable admission, stable application ABI or Antimatter execution. |
| Bounded native application | Proposed ADR 0050 qualifies independent Rust editor/service tasks, canonical copied surface/input packets, seven real Antimatter reference states, terminal revocation and one deferred final presentation. All 33 matrix jobs passed on 291 unchanged frozen files, including two-size TCG/KVM and capture proofs. | Printable ASCII through 31 bytes, one undo entry, scripted commands and a 128×8 software surface. No full Electron editor, Ny frontend, physical input or stable application ABI; that checkpoint used host-extracted payloads. |
| Windows x64 console | [ADR 0258](../../docs/adr/0258-exercise-windows-x64-console-imports.md) checks a PE32+ section in a user-mode Ny vessel. [ADR 0302](../../docs/adr/0302-close-windows-console-handles-independently.md) verifies independent stdout and stderr closure and invalid-handle errors. Wine and the guest agree on the surviving stream's 23-byte write. | Four pinned, statically bound clients. One thread and one native console. No handle allocation, general PE loading, NT syscalls, DLL runtime, GUI or IA-32. |
| Windows x64 shared disk | [ADR 0304](../../docs/adr/0304-select-a-windows-program-after-boot.md) selects GetKey or ROT13 after boot. The driver supplies each release separately. [ADR 0305](../../docs/adr/0305-relaunch-windows-programs-in-one-boot.md) permits one more selection after retirement. [ADR 0306](../../docs/adr/0306-replace-a-refused-windows-image.md) allows one replacement after a clean image refusal. [ADR 0307](../../docs/adr/0307-relaunch-after-a-windows-read-failure.md) permits a second launch after ROT13 exits 1 on a simulated read failure. [ADR 0380](../../docs/adr/0380-interrupt-a-windows-write-before-commit.md) checks the same handoff after a second write commits zero bytes and returns false. [ADR 0381](../../docs/adr/0381-return-a-short-windows-write.md) verifies a positive partial write, the subsequent read capacity and the exit on EOF. [ADR 0382](../../docs/adr/0382-read-after-a-short-windows-write.md) delivers one more chunk within that capacity and checks the fourth read against the final write. [ADR 0383](../../docs/adr/0383-stream-windows-console-input.md) checks successive reads and writes in one ROT13 task through EOF, with a complete host transcript and fixed guest storage. | Either two sequential launches or up to two offers for one launch. Two pinned profiles. No arbitrary executable selection or DLL loading. |
| Windows x64 filter | [ADR 0299](../../docs/adr/0299-run-a-windows-text-filter.md) runs LTR Data ROT13 with separate code and import permissions, writable zero-fill and [one or two writes before EOF](../../docs/adr/0300-repeat-windows-console-input.md). | Buffered input takes 1–32 printable ASCII bytes. [Live input](../../docs/adr/0301-accept-windows-input-after-a-write.md) takes 1–16 bytes and one response up to the first count. Only zero-duration Sleep. |
| Windows x64 GetKey | [ADR 0257](../../docs/adr/0257-deliver-a-windows-image-after-boot.md) receives LTR Data GetKey over COM1 after boot. A separate Ny task resolves five imports. All 95 printable keys match Wine for echo and exit. GetKey and ROT13 [share placement checks](../../docs/adr/0303-share-windows-image-placement.md). | One pinned GetKey release, fixed placement policy, one input and one output byte. No general PE launcher. |
| Userspace ELF loading | Proposed ADR 0051 implements a ring-3 parser of one canonical two-segment ELF64 profile, copied 96-byte inert plans, exact trusted-manifest admission, loader reclamation, and native/ELF route comparison. All 35 matrix jobs passed on 302 unchanged frozen files, including two-size TCG/KVM proofs and captures. | Inspected fixture with native `int 0xf4` startup/services. No arbitrary ELF, Linux personality, dynamic linker, TLS, foreign authority or stable loader API. |
| Window content | Native immutable RGB8 frames, granted content owners, clipping, and complete-frame publication are implemented. | Producer and compositor share one trusted workspace vessel; no independent application or foreign graphics protocol. |
| Reliquary and Covenant | Proposed architecture describes native entry/segment records, versioned chunks, governed context, provenance, signatures, and immutable generations. | No implemented Reliquary encoding/parser, signature policy, package resolver, or transactional artifact store. The ELF fixture is a separate format. |
| Linux entry/device subset | Proposed ADR 0052 implements real SYSCALL entry, a minimal initial stack and read/write/poll/yield/exit over two fixed task-bound record devices. All 37 matrix jobs and two restoration jobs passed on 313 unchanged frozen files, including two-size TCG/KVM and captures. | Feature-private proof controller, not a production userspace veil, Linux pipes, libc, signals, TLS or general Linux compatibility. |
| Userspace syscall veil | Proposed ADR 0053 implements an independent policy task, sealed blocked-caller authority, inert staging and fault containment across three retained tasks. Qualification passed 39 matrix jobs and two restorations. | One fixed caller/veil relation; startup remains a controller fixture. No multi-caller production service, arbitrary Linux runtime, Mach-O execution or Darwin personality. |
| Shared userspace veil | Proposed ADR 0054 qualifies five retained tasks, sealed two-caller membership, independent routes, caller survival and shared service-loss containment. All 41 qualification checks and two restorations passed. | Fixed two-member serial service and controller startup; no concurrent request queue, restart, general runtime or full Antimatter/Electron. |
| Native startup and private arena | Proposed ADR 0055 implements a versioned 128-byte copied descriptor, task-bound handles, guarded 32 KiB private arenas, and heap-backed editor state/buffers. All 43 qualification checks and two image restorations passed. | Explicit four-region fixture; no live growth, general launch format, file service, threads/TLS or full Antimatter/Electron. |
| Native RAM document service | Proposed ADR 0056 implements independent editor/service tasks, copied open/read/save/close records, exact delayed-save acknowledgements, stale-handle rejection and uncertain service-loss outcomes. Bounded native qualification passed. | One bounded document; close/reopen retains bytes only in the same live service. No durable storage, owner-replacement recovery, general filesystem or full Antimatter/Electron. |
| ELF document comparison | Proposed ADR 0057 implements the same document trace through native and guest-parsed ELF spans, with verified zero-tail compaction, an independent document wire oracle and compared final pixels. Bounded qualification complete. | Same native personality and fixed inspected client; parser, 96-byte plan and 32 KiB loader bound unchanged. No arbitrary ELF or new persistence claim. |
| Native editor replacement | Proposed ADR 0058 adds destructive editor replacement while retaining the same RAM document service, with fresh authority and an independent 122-record oracle. Bounded qualification passed all 50 checks and two development-image restorations. | Three fixed cases, one replacement per service and unchanged native personality. No service restart, filesystem durability, general process manager or full Antimatter/Electron. |
| ELF editor replacement comparison | Proposed ADR 0059 implements adjacent native/ELF versions of all three retained-service replacement scenarios with an independent 222-record oracle. Bounded qualification passed all 52 checks and two development-image restorations. | Native personality, fixed inspected fixture and live RAM service only; no arbitrary ELF, service restart or filesystem durability. |

The implementation anchors are
[`anomalous-abi`](https://github.com/exec-software/exec-anomalous-crates-abi/blob/main/src/lib.rs),
[`rite` admission](../../kernel/src/rite.rs),
[`task_bounds`](../../kernel/src/task.rs),
[`workspace_runtime`](../../kernel/src/arch/x86_64/workspace_runtime.rs), and
[`xtask` ELF inspection](../../tools/xtask/src/main.rs). Reliquary's
[package architecture](package-management.md) explicitly labels its design
unimplemented. Accepted [ADR 0019](../../docs/adr/0019-define-first-supervised-vessel-rite-abi.md)
explicitly excludes a stable syscall ABI. Therefore a claim that the native
artifact/ABI format is already done would be incorrect.

The existing host ELF inspector requires section and section-name tables and
uses host allocations. Its workspace caller requires exact linked addresses,
two fixed load segments, and no dynamic imports, relocations, or TLS. It is
build validation, not a general runtime ELF loader; it should not become one
by moving the same parser into ring 0.
The separate [`anomalous-elf-adapter`](https://github.com/exec-software/exec-anomalous-crates-elf-adapter/blob/main/src/lib.rs)
is allocation-free and unsafe-free. The
[`loader vessel`](https://github.com/exec-software/exec-anomalous-vessels-elf-loader/blob/main/src/main.rs) invokes its ELF
parser in userspace; privileged admission decodes only the inert native plan.

## Kernel prerequisites still open

| Gap | Current restriction | Required later evidence |
| --- | --- | --- |
| Sustained dispatch | ADR 0039 proved 64 switches, one exact fault, and 16 sole-runnable ticks under TCG/KVM. Proposed ADR 0047 composes that behavior with retained prepared launches and owned low roots; focused tests, two-size TCG/KVM, and all 26 regression targets qualified across documented phases. | Bounded two-task GPR-only feature proof, not a production dispatcher or general execution profile; no new VirtualBox evidence. |
| User/kernel address separation | The legacy live mapper reserves all of PML4 slot zero (512 GiB) for a borrowed supervisor branch, although the bootstrap identity map covers only the first 4 GiB. The kernel is linked at physical/virtual 1 MiB, and allocator/table access uses physical addresses as pointers. | ADR 0043 demonstrates a bounded low supervisor island plus an independent high alias under two active low-user roots. Durable placement and migration of the live runtime remain open; raising capacities or clearing a reserved-slot check is insufficient. |
| User mapping geometry | The legacy live address-space manager still admits three extents in one leaf-table branch. ADRs 0042/0043 separately prove retained multi-branch ownership and CPL0 activation; ADRs 0044/0046 exercise two real ring-3 task/circle lifetimes and retained launch cancellation. | General failure-atomic launch and legacy-runtime migration remain open. The bounded three-region user fixture does not make arbitrary admitted plans runnable. |
| Executable return bounds | ADR 0075 adds an opt-in exact initialized interval set to `task_bounds` and entry/return admission, preserving holes between main/interpreter-shaped regions. Legacy profiles retain their single-interval constructors and fixed-runtime checks. | General loader admission and migration of legacy profiles remain open; the nine-region fixture does not make arbitrary application layouts runnable. |
| Execution state | Earlier fixtures are GPR-only with CR0.TS set. ADR 0048 qualifies an isolated eager x87/SSE2 owner and exact kernel-state restoration under TCG and AMD-host KVM; ADR 0049 qualifies one generated Ny scalar object with actual timer returns. Zero FS/GS/KERNEL_GS bases remain required. | Additional Ny code/runtime needs require explicit qualification; TLS, AVX/XSAVE and other extended state need separate ownership and evidence. |
| User memory access | ADR 0048 qualifies complete owner/identity/permission/page-path preflight for nonempty copies up to 4096 bytes through retained supervisor aliases, including 20 successful/40 rejected operations per native run. | This is tied to the retained three-region owner and sole-BSP exclusion. Arbitrary hardware-fault recovery, concurrent mutation and a general foreign pointer ABI remain unqualified. |
| Fault and lifecycle policy | ADR 0048 qualifies selected CPL3 #DE/#UD/#GP/#PF attribution separately from return admission, including invalid-RIP/RSP terminal fixtures and last-current fault cleanup. | #MF/#XM and other unsupported classes remain fatal, as do CPL0/nested or corrupt-owner failures. This is not a complete untrusted-application fault profile. |
| General launch | Native payloads and grants remain fixed by the feature runtime. ADRs 0046/0047 retain preparation, commit, cancellation, dispatch and rollback; ADR 0048 adds the internal CPU/copy/fault profile and ADR 0049 qualifies one Ny object/startup composition. Preparation still publishes no task. | ADR 0050 qualifies a bounded surface/input prototype; full editor/workspace services remain open. The fixed serialized ELF load plan grants no authority; a stable general launch descriptor and arbitrary executable admission remain open. |

The mapper restrictions are visible in
[`address_space`](../../kernel/src/arch/x86_64/address_space.rs), the kernel
placement in [Threshold's kernel linker script](../../boot/threshold/x86_64/kernel.ld),
and fixed return checks in
[`scheduler_test`](../../kernel/src/arch/x86_64/scheduler_test.rs). Current context
limits and generic-runtime exclusions are recorded in the
[kernel architecture](kernel.md). Removing one restriction does not remove the
others. The new legacy FP/SSE2 profile remains separate from earlier GPR-only
fixtures and from broader CPU-state support. No single proof can mark
the whole kernel ready for arbitrary Linux programs.

The low-address issue is an ownership hazard, not only an address-range
restriction. While a user root is active, remapping a low virtual page can
redirect a kernel access that casts the same physical address to a pointer.
The kernel, page-table walker, allocator clearing/copy paths, interrupt/fault
entry, and saved transition state must retain valid privileged access while
user virtual mappings vary. The bounded resident proof now separates user
geometry from privileged physical access and exercises two actual mixed roots.
The original proof retains explicit 4 KiB supervisor sections and stacks
below 2 MiB, plus a checked high alias of Threshold's physical hierarchy.
The [native manifest extension](../../docs/adr/0200-expand-native-kernel-residency.md)
can retain a second span up to the first user page at 4 MiB. The permanent
placement decision remains open. The legacy live mapper still reserves
PML4 slot zero. The supervisor RW+NX alias can still write executable
physical storage.

## Modular implementation order

1. **Preserve the qualified native application contract.** Build on retained launch and
   ADR 0048's internal CPU/copy/fault profile. Proposed ADR 0050 selects a bounded
   Rust client, explicit copied surface/input bytes, and task-bound channel
   authority. Test document/selection/undo/appearance behavior and lifecycle
   without treating the client as a full Antimatter or Ny port. Independent
   grants, checked extents, non-W+X mappings, and retained ownership remain
   prerequisites; requested rights never grant themselves.
2. **Extend the qualified userspace veil, then expand supervised runtime services.** Proposed ADR 0051 qualifies a bounded
   sectionless x86-64 profile and the existing native `int 0xf4` personality.
   Parsing produces an inert plan and grants no memory, task or execution
   authority. Kernel launch checks the copied plan against the trusted manifest
   and retains all ownership; it does not parse ELF. Proposed ADR 0052 now
   qualifies Linux initial process state, SYSCALL entry and a fixed record-device
   adapter inside the feature-private proof controller. ADR 0053 implements
   runtime policy in a separate veil. ADR 0054 qualifies fixed two-caller
   membership and service-loss containment. ADR 0055 implements copied native
   startup and private arenas, with bounded qualification complete. ADR 0056
   qualifies bounded RAM document open/save. ADR 0057 qualifies its bounded ELF
   comparison. ADR 0058 adds native editor replacement while retaining the RAM
   service; bounded qualification is complete. ADR 0059 qualifies that same
   bounded replacement through the userspace ELF loader against the native
   baseline. ADR 0063 subsequently qualifies bounded native disk persistence,
   fault cuts, lost-reply reconciliation and cold recovery; general filesystem
   services remain open. Signals, threads,
   dynamic linking and general runtime behavior remain exclusions.
3. **Compare matching behavior against the host reference.** Run the Linux copy
   of Antimatter outside the VM as a reference for document, selection, undo,
   appearance, and later workspace behavior. Compare only common supported
   operations and state, with ownership and cleanup evidence from each guest
   path. A host test is not an Anomalous Linux/Electron execution result.
4. **Extend comparisons to Windows and macOS later.** Qualify Windows PE/COFF
   with a selected Windows personality, and macOS Mach-O with a selected
   Darwin/Mach/BSD personality. Both translate through the same native ownership
   and service boundaries. Their independent ADR 0008 feasibility gates remain;
   success with one format or personality establishes no other compatibility.

Reliquary framing and Covenant packaging remain independent follow-ups. A
constrained loader can eventually produce the same native launch plan from a
versioned execution envelope; signatures, governed context, package activation,
and serialized launch fields require separate decisions and evidence. A fixed
build artifact can precede that envelope. HAG acceleration and its native device
transport remain separately gated. See the
[direction log](../../notebook/Development/2026-10-03%20Native%20Antimatter%20Direction%20Log.md)
for the audited gaps and progression.

“Final stop” describes the intended common native boundary for adapters here;
it is not the name of an implemented protocol. Linux-specific, Windows-specific,
and Darwin-specific structures must not leak into the common kernel contract.
The existing native rite and semantic invocation contracts must also state their
own serialization, versioning, authority, and compatibility policies before any
stable-ABI claim.

Proposed [ADR 0040](../../docs/adr/0040-separate-entity-identity-authentication-and-authority.md)
and the [identity design](identity-and-authority.md) add an authentication
constraint on that launch boundary: an entity name, credential assertion,
artifact signature, or foreign UID must not manufacture execution authority.
An authenticated user-space service must bind admitted authority to the exact
live native task/channel and retain its revocation semantics. Future biometrics
verify a human locally for key use; they add no biometric fields or special
administrator identity to the kernel ABI. This binding remains unimplemented.

## Completed bounded native document increment

Proposed [ADR 0056](../../docs/adr/0056-prove-task-bound-native-document-open-and-save.md) implements an independent
RAM document/render service and editor over four task-bound copied routes.
Only a matched semantic save reply changes the submitted snapshot's baseline;
transport acknowledgement alone proves no document effect. Newer edits survive
a late reply. Unknown outcomes force dirty/unsynchronized presentation even
when the current text equals the last acknowledged baseline.

Bounded native qualification passed, including model/protocol/tooling checks,
the host Antimatter save reference and native execution evidence. The
[Native Document Log](../../notebook/Development/2026-10-04%20Native%20Document%20Log.md) records the
current checkpoint and evidence. Use `./djinn run -- native-document-inspect`,
`./djinn run -- native-document-image` and `./djinn run -- native-document-smoke`.
Close/reopen preserves bytes only while the RAM service survives. Proposed
[ADR 0057](../../docs/adr/0057-prove-elf-loading-of-the-native-document-contract.md) implements
the same contract through the userspace ELF loader, with bounded qualification
complete. The [ELF Document Log](../../notebook/Development/2026-10-04%20ELF%20Document%20Log.md)
records the final evidence and unchanged native client bytes. Use
`./djinn run -- elf-document-inspect`, `./djinn run -- elf-document-image` and
`./djinn run -- elf-document-smoke`. Proposed
[ADR 0058](../../docs/adr/0058-prove-native-editor-replacement-with-a-retained-document-service.md)
qualifies bounded native editor replacement with the service retained. All
50 qualification checks and two development-image restorations passed; the
[Native Relaunch Log](../../notebook/Development/2026-10-04%20Native%20Relaunch%20Log.md)
records the completed evidence.
Its oracle distinguishes discarded queued saves from committed saves with lost
replies, checks fresh authority and verifies exact recovered bytes. Host tests
passed: 491 for the relaunch kernel, 531 with all kernel features, 207 for tooling,
and 18 each for the editor and document protocol. TCG/Intel and KVM/AMD passed at
96 MiB and 320 MiB with matching captures. Use `./djinn run -- native-relaunch-inspect`,
`./djinn run -- native-relaunch-image` and `./djinn run -- native-relaunch-smoke`.

Proposed [ADR 0059](../../docs/adr/0059-prove-elf-editor-replacement-against-the-native-baseline.md)
implements adjacent native/ELF replacement scenarios against the same known-byte
and semantic oracle. Loader ownership is reclaimed before any replacement run;
each initial and replacement owner uses the selected route image. All 52
qualification checks and two development-image restorations passed with 369
frozen source files unchanged. The strict 222-record proof passed TCG/Intel and
KVM/AMD at 96 MiB and 320 MiB with matching captures. Direct comparison also
matched all 99 lifecycle, surface and packet records per route to the qualified
native baseline in all six backend/size runs, excluding only the event prefix,
route label and individually bounded timer counts. The
[ELF Relaunch Log](../../notebook/Development/2026-10-04%20ELF%20Relaunch%20Log.md)
records the full evidence.
Use `./djinn run -- elf-relaunch-inspect`, `./djinn run -- elf-relaunch-image` and
`./djinn run -- elf-relaunch-smoke`. Scoped filesystem persistence with explicit durability
semantics follows that comparison.

## Completed native startup and private arena increment

Proposed [ADR 0055](../../docs/adr/0055-prove-native-startup-and-private-userspace-arenas.md) implements explicit native
startup data and owned userspace working memory. The opt-in four-region profile
adds one guarded RW/NX arena; default launch and circle policies remain strict
three-region profiles. Two retained tasks own 66 frames and twelve leases.
Descriptor fields describe the launch while live kernel bindings enforce
memory and channel authority. The same native client uses two documents and
layouts, with guard/NX fault cases followed by a fresh zeroed launch.

All 43 qualification checks and two image restorations passed; the
[Native Runtime Log](../../notebook/Development/2026-10-04%20Native%20Runtime%20Log.md) retains current receipts
and failures. Use `./djinn run -- native-runtime-inspect`, `./djinn run -- native-runtime-image`
and `./djinn run -- native-runtime-smoke`. ADR 0056 implements the bounded native document
follow-up above, now qualified; ADR 0057 also qualifies its bounded ELF
comparison. This remains
a Rust proof client, not full Antimatter/Electron.

## Completed shared two-caller userspace veil increment

The preceding proposed [ADR 0054](../../docs/adr/0054-prove-a-shared-multi-caller-userspace-veil.md) qualifies two independent Linux editor
producers and two native services sharing one supervised veil. Exact sealed
membership, per-caller routes and copied-memory isolation preserve the native
baseline. A caller fault leaves its peer progressing; a veil fault revokes both
dependents and discards its staged effect while both native services survive.
All 41 qualification checks and two image restorations passed, including TCG/Intel and
KVM/AMD at both guest sizes with capture comparison. All twelve preceding
embedded artifact blobs remain unchanged and no OOM occurred. The
[Shared Veil Log](../../notebook/Development/2026-10-04%20Shared%20Veil%20Log.md) records the frozen-source and compiled-code evidence.
This is a fixed two-member serial service, not full Antimatter/Electron or a
general process/runtime service.

## Preceding supervised userspace veil increment

Proposed [ADR 0053](../../docs/adr/0053-prove-a-supervised-userspace-syscall-veil.md) implements three retained
ring-3 tasks: the unchanged Linux producer, unchanged native service and a
native-entry veil. An 80-byte copied request carries raw registers and an opaque
request sequence. Linux syscall-number normalization, descriptor routing,
errno, readiness and return/yield/retire policy execute only in the veil.

The scheduler blocks the exact caller and selects its sealed veil while retaining
the service queue. Native mechanisms validate inactive caller-memory ownership,
stage one inert effect and preflight the reply before publishing it. Bad or stale
completion preserves the request and stage. A veil fault discards the stage,
revokes authority, contains the blocked caller and continues the native service.
The proof compares the seven editor states against the native reference and
adds queued-producer-fault and staged-veil-fault routes.

Qualification passed 39 matrix jobs and two restorations; the [Userspace Veil Log](../../notebook/Development/2026-10-04%20Userspace%20Veil%20Log.md)
records the exact image, stack, host-test and TCG/KVM evidence. This does not
rerun the userspace ELF loader: host-qualified artifacts and their manifest
supply the fixed tasks. Linux startup remains an explicit controller fixture.
ADR 0054 extends the fixed membership above. General runtime capabilities and
full Antimatter/Electron remain subsequent gates.

## Completed Linux startup and record-device checkpoint

Proposed [ADR 0052](../../docs/adr/0052-prove-linux-startup-and-record-device-syscalls.md)
adds an inspected Linux producer to the qualified native service comparison.
Its owned stack contains argc/argv/empty envp and only truthful AT_PAGESZ/AT_ENTRY
metadata. A separately owned entry session saves and restores EFER/STAR/LSTAR/
FMASK, selects supervisor storage before touching a stack and returns with
checked IRETQ. The native peer keeps SCE disabled.

Read/write/poll with timeout zero, sched_yield and exit operate over preopened
Anomalous record devices, not pipes. Input read copies and acknowledges atomically;
failed copies preserve queued data, and poll preflights its whole result array.
The controller authenticates exact task bindings; the packet payload remains
opaque. Normal and queued-UD2 routes match the native editor/service
semantics and final pixels while restoring every owner and entry control.

Qualification completed on 2026-10-04: all 37 matrix jobs and two restoration
jobs passed on 313 unchanged frozen source files. TCG and actual-host KVM passed
at 96/320 MiB, with identical kernel/image bytes and whole-frame captures.
The final matrix peaked at 2.310 GiB with all memory-event counters zero and no
host OOM kills. Evidence is in the
[Linux Application Log](../../notebook/Development/2026-10-04%20Linux%20Application%20Log.md).
The fixed personality adapter is feature-private proof-controller policy.
At that checkpoint, userspace policy placement was the next gate; ADR 0053
implements the bounded follow-up above. No stock libc, arbitrary Linux
executable, signals, TLS or Electron port is claimed.

## Completed userspace ELF loading increment

Proposed [ADR 0051](../../docs/adr/0051-prove-userspace-elf-loading-against-native.md)
keeps executable parsing in an independently executing loader vessel. The host
derives a compact deployment ELF while preserving the inspected client's exact
RX and initialized RW bytes. The safe `no_std` parser accepts only ELF64
little-endian ET_EXEC/EM_X86_64, entry `0x400000`, one RX load of at most 32 KiB
at that address, and one RW load of at most 8 KiB at `0x800000`. The file is at
most 64 KiB with two program headers, no section table, checked aligned spans,
zero gaps and no trailing bytes. This is an intentionally restricted subset.

Two loader roles exercise copied-plan admission, including wrong-role and
failed-copy requests, malformed plans, a geometrically valid plan that differs
from the trusted manifest, and duplicate offers. The 96-byte plan carries no
identity, grant or physical-address authority. Both loader tasks and their
resources retire before application allocation. The controller then runs the
same inspected client/service through flat and ELF-derived spans; initialized
RW readback, a user-read nonzero canary, BSS/page/stack zero-fill, service
counters, seven surface hashes, exact final pixels and cleanup must agree.
Timer counts may differ. Each route retains its own normal and queued-packet
fault scenarios and presentation; the native receipt describes the ELF route.

Qualification completed on 2026-10-04: all 35 matrix jobs and two image
restoration jobs passed with 302 frozen source files unchanged. TCG and
actual-host KVM passed at 96 MiB and 320 MiB plus separate captures, with
identical proof kernel/image bytes and exact matching editor pixels. Normal
and workspace images were restored unchanged from the preceding native
checkpoint. The
[ELF Application Log](../../notebook/Development/2026-10-03%20ELF%20Application%20Log.md)
records final evidence. ADR 0051 remains Proposed. This implementation supplies
bounded guest-side ELF loading with a native personality. It supplies neither
Linux startup/syscalls nor a full Antimatter/Electron runtime. ADR 0052 is the
separately qualified Linux comparison above.

## Preceding bounded native application increment

Proposed [ADR 0050](../../docs/adr/0050-prove-a-bounded-native-application-contract.md)
separates the Rust editor model, canonical wire codecs, opaque kernel channels
and independently executing surface/input service. Six scripted commands
produce seven surfaces matching real Antimatter selection replacement,
theme/selection preservation and undo. A producer may mutate its source buffer
after submission; the service owns the earlier copied snapshot. Failed copies,
wrong roles and closed channels must preserve the valid state and retry.

The service retains the final surface before acknowledgement, yields for the
producer's normal exit, then stages its independent copy. Both tasks retire
before the bootstrap-only framebuffer commit. A second scenario revokes a
queued surface on the producer's exact fault and preserves the earlier frame.
At this checkpoint the host inspected a fixed ELF build container and extracted
bytes. ADR 0051 adds runtime ELF admission separately; neither profile supplies
a foreign execution personality.

All 33 matrix jobs and two image-restoration jobs passed on 291 unchanged
frozen files. TCG/KVM passed both memory sizes and separate captures with
identical native images and public editor pixels. No OOM event occurred. The
[Native Application Log](../../notebook/Development/2026-10-03%20Native%20Application%20Log.md)
records the bounded scope and
[`native-application-reference.cjs`](../../scripts/native-application-reference.cjs)
checks the stored trace against the Linux checkout's actual CodeMirror and
production editor bridge. This host reference does not execute Antimatter
inside Anomalous. Physical input, files, full frontend parity, a broader Ny
runtime and stable application/executable contracts remain open.

## Preceding bounded Ny-object increment

Proposed
[ADR 0049](../../docs/adr/0049-qualify-a-bounded-freestanding-ny-object.md)
keeps the pinned compiler's scalar object intact and links only an inspected
startup shim. The host validates object imports/relocations, complete linked
extents, embedding metadata and final kernel bytes. The kernel receives an
immutable fixed payload, not an ELF parser or hosted runtime.

Two scenarios target the generated ABI-mismatch branch and an injected failure
after actual Ny computation, each followed by a successful peer. The source
checks integer/f64 globals and 50,000,000 iterations. Startup checks copied
initialized data, BSS zero-fill and System V stack alignment; actual timer
observations must land inside generated code. Checked copies bind messages and
results to the current owner before terminal cleanup and kernel CPU restoration.
All 30 targets passed in 1,293.38 seconds on 272 unchanged frozen files. The
full check passed 440 default, 449 Ny-feature and 483 all-feature kernel tests,
plus 119 xtask tests. Both RAM sizes passed under TCG and actual AMD-host KVM,
with identical proof images and exact restoration of 24,149/81,493 free frames.
Normal/workspace images were restored unchanged, and no OOM event occurred.
The [Ny Object Log](../../notebook/Development/2026-10-03%20Ny%20Object%20Log.md)
records final evidence and limits.
The task-bound surface/input prototype now follows under ADR 0050 above;
full frontend integration and workspace persistence remain open. General Ny
runtime/target support, allocation, TLS, external executable admission and a
stable service ABI remain open.

## Preceding internal application-profile increment

Proposed
[ADR 0048](../../docs/adr/0048-prove-bounded-application-cpu-copy-and-fault-profile.md)
adds a removable `application_profile_test` composition over the retained
execution owner. The [CPU session](../../kernel/src/arch/x86_64/application_cpu.rs)
uses eager FXSAVE64/FXRSTOR64 with clean handler state, admitted MXCSR bits,
exact original kernel-state/control restoration and verified image clearing.
AMD/Hygon admission requires `XSaveErPtr`; TLS, AVX/XSAVE and unowned fast syscall
entries are excluded. The [copy planner](../../kernel/src/arch/x86_64/user_copy.rs)
and retained mapping checks preflight the exact current owner and every byte's
permissions before any copy of up to 4096 bytes begins.

The [native runtime](../../kernel/src/arch/x86_64/application_profile_runtime.rs)
completed four task pairs, 256 preemptions and 320 timer ticks per VM, with
20 successful and 40 rejected copies. Selected #DE/#UD/#GP/#PF containment
accepts terminal user faults without requiring a returnable RIP/RSP, while
every surviving return still passes ordinary admission. The last current task
faults back to the retained bootstrap continuation before its storage is freed.
All 28 targets passed in 1,153.82 seconds of summed target time on 265 unchanged
frozen non-documentation files. The fresh full check passed 440 default,
483 all-feature and 449 application-feature kernel tests plus 106 xtask tests.
At 96 MiB and 320 MiB, TCG Nehalem (`GenuineIntel`) and actual-host KVM
(`AuthenticAMD`) each accepted 16 records and restored 24,146/81,490 free frames.
Only `cpu_vendor` differed among the eight feature events. Normal and workspace
images match the preceding checkpoint. The final matrix had no memory-limit
or OOM event; no new VirtualBox proof was run. The
[Application Profile Log](../../notebook/Development/2026-10-03%20Application%20Profile%20Log.md)
records final evidence, the corrected initial lint failure and resource measurements.
No complete untrusted-program profile, #MF/#XM recovery, stable ABI, native Ny
startup, or Antimatter execution follows from this fixture.

## Preceding owned sustained-dispatch increment

Proposed
[ADR 0047](../../docs/adr/0047-prove-sustained-dispatch-over-retained-launches.md) adds an
[aggregate execution owner](../../kernel/src/arch/x86_64/owned_execution.rs)
and [native runtime](../../kernel/src/arch/x86_64/owned_dispatcher_runtime.rs)
around two prepared launches. It retains 36 frames (18 data, 18 tables), ten
bound leases, two 16 KiB supervisor high-alias stacks, and activation/cleanup
progress. Source admission requires complete initialized linked-rodata bounds;
plans and trusted fixture identity remain separate from authority.

Narrow scheduler/task withdrawal handles only ready, queued initial contexts.
It rejects any global current task or reservation and inconsistent identity,
state, or attachment accounting before mutation, preserving survivor queue
order and sequence cursors. Native rollback uses a real one-slot scheduler to
reject the second admission, withdraw the first, and cancel both launches.
Two failed privilege-stack clears retain resources through cleanup retries.
Clear/release failure is retryable; failed mapping revalidation remains retained
fail-closed and is not recoverable merely by repeating `finish`.

The native users complete 64 real preemptions with independent progress and
intact canaries at nested RSP values of stack top minus 24 bytes. Task 0's
exact armed UD2 fault leaves task 1 running for 16 further ticks without
artificial redispatch, then task 1 exits. The faulted owner's mapping and stack
remain retained until both tasks are terminal. Bootstrap CR3, TSS.RSP0,
CR0.TS, and the kernel continuation are restored before full reclamation.

Six scheduler-withdrawal tests, four task-withdrawal tests, six strict verifier
groups, freestanding feature Clippy, and TCG/KVM runs at 96 MiB and 320 MiB
passed. Each native run accepted 15 records, including seven identical feature
records across backends, and restored 24,150/81,494 free frames. All 26 targets
qualified across documented phases in 1,491.42 seconds of selected target time.
The final host check passed 420 default, 463 all-feature, and 429 owned-feature
kernel tests plus 100 xtask tests. All 258 final frozen files remained unchanged
after a narrow display-capture harness correction. The
[Owned Sustained Dispatch Log](../../notebook/Development/2026-10-03%20Owned%20Sustained%20Dispatch%20Log.md)
records the interrupted attempt's diagnostic limit, final hashes and backend
comparison, and 4.002-GiB peak scope memory with no OOM under a 6-GiB cap.
`./djinn run -- owned-dispatcher-smoke` runs this separate proof at both RAM sizes.
That checkpoint selected the application CPU/copy/fault gate now qualified
within ADR 0048's stated limits above.
No general loader, stable ABI, FPU/TLS ownership, or native Antimatter execution
is supplied by the preceding ADR 0047 fixture.

## Preceding retained prepared-launch increment

Proposed
[ADR 0046](../../docs/adr/0046-prove-retained-prepared-launch-ownership.md) adds the
internal [prepared launch owner](../../kernel/src/arch/x86_64/prepared_launch.rs)
and [task cancellation transition](../../kernel/src/task.rs). Preparation
rechecks the admitted entry against the exact three-region GPR-only mapping
profile, builds and populates inactive mappings, verifies the payload and tree,
and retains circle/address-space/mapping attachments. It creates no task.
Explicit commit checks those attachments and publishes the ready task as its
final fallible operation; fixture identity metadata remains separate from the
inert load plan.

Cancellation accepts partial preparation, an unstarted ready task, or a terminal
task. `cancel_unstarted` makes a ready task with no attached context terminal
before mappings can be cleared. Running tasks and unexpected attachments are
rejected. Each completed release/detachment is retained before the next step,
so mapping-clear failures can be retried without a runnable task or lost lease.
Existing task/circle tombstone-clearing failures remain terminal and poison the
owner. Root restoration and continuation withdrawal remain the separate
activation session's obligation before cleanup.

The native fixture exercises thirteen failure/cancellation cases: four
allocation-clear failures, one table-write failure, one payload failure, one
circle-capacity failure, one prepared-owner cancellation, and five failed
cleanup/retry cases after committing unstarted tasks. It then prepares and
commits the original two real users through the same owner: B faults after its
reports, A continues and exits, and complete ownership is reclaimed. The strict
transcript adds `kernel.memory_test.launch.verified` while preserving preceding
evidence.

Four focused task-transition tests, eight owner tests, seven memory-verifier
tests, freestanding Clippy, and memory proofs at 96 MiB and 320 MiB under TCG/KVM
passed. All 24 regression targets passed in 1,059.31 seconds of combined target
time with 254 frozen non-documentation files unchanged. Both backends restore
24,148/81,492 free frames; normal and workspace images match recovery. The
[Prepared Launch Ownership Log](../../notebook/Development/2026-10-03%20Prepared%20Launch%20Ownership%20Log.md)
records the run evidence.

ADR 0047 subsequently integrated retained launch ownership with bounded sustained
dispatch, and ADR 0048 added the internal CPU/copy/fault profile. ADRs 0049 and
0050 then qualified the bounded Ny object/startup and Rust application/service
compositions above. Broader executable admission, language runtime and full
Antimatter integration remain open; this earlier trusted fixture establishes
none of them. Permanent layout, TLS, additional CPU-state ownership and global
W^X remain separately gated.

## Previous owned-user-execution increment

Proposed [ADR 0044](../../docs/adr/0044-prove-owned-low-address-user-execution.md) adds a
pure [entry plan](../../kernel/src/arch/x86_64/user_entry_plan.rs), exact
[user exception predicates](../../kernel/src/arch/x86_64/user_fault_gate.rs),
and a [native proof](../../kernel/src/arch/x86_64/user_mapping_test.rs).
Two real task/circle identities retain separate three-region mixed roots: RX
code at 4 MiB, two private RW+NX data pages, and two guarded RW+NX stack pages.
The complete fixture owns ten data frames, eighteen table frames, and eight
leases. Code admission ends at the declared initialized byte count; it does not
admit the rest of the mapped page. Initial and resumed stack alignment are
checked separately, with noninitial stack pointers admitted for normal calls.

The root sequence is bootstrap → B → A → bootstrap. B's two exact UD2 reports
resume at different noninitial stack pointers, the first inside a nested call;
its later read of supervisor kernel text faults with exact error 5. A then runs
two reports and exits, proving continued peer progress and private-data
separation. The private feature handshake has no syscall-ABI status. The retained
activation session outlives user execution, and bootstrap restoration/root
withdrawal precede owner cleanup, child detachment, and identity destruction.

The shared exception snapshot now reads actual hardware-saved RSP and SS from
the complete 176-byte long-mode frame, including ordinary CPL0 and IST entry.
Feature predicates additionally check frame residency, exact root, selectors,
flags, instruction, saved stack, and the appropriate error/CR2. The privilege
stack is wiped after each terminal return, its TSS selection preserved, TS
restored, and saved continuations cleared.

All 24 validation targets passed in 1,346.9 seconds of combined target time,
with 240 frozen source/configuration files unchanged. TCG and KVM memory proofs
at 96 MiB and 320 MiB each produced 23 structured records, 20 selected lifecycle
records, and exact restoration of 24,150/81,494 free frames. Focused checks passed
107 x86 tests, eight memory-transcript tests, and freestanding Clippy; full suites
passed 398 default kernel, 441 all-feature kernel, and 92 xtask tests. The
[Owned User Execution Log](../../notebook/Development/2026-09-27%20Owned%20User%20Execution%20Log.md)
records matching initial/TCG/KVM memory images. Normal, dispatcher, and workspace
image hashes changed with the shared diagnostic correction; direct feature
exclusion and all runtime regressions passed.

That checkpoint selected retained preparation, explicit commit, and retryable
cancellation as its follow-up. ADR 0046 implemented that bounded ownership
composition; ADR 0047 added sustained scheduling, followed by the internal
ADR 0048 application profile and its completed scoped validation recorded above.

## Previous resident-activation increment

Proposed [ADR 0043](../../docs/adr/0043-prove-resident-mapping-activation.md) adds
[checked resident geometry](../../kernel/src/arch/x86_64/resident_plan.rs),
[exact fault probes](../../kernel/src/arch/x86_64/resident_probe.rs), and a
[separate activation session/native proof](../../kernel/src/arch/x86_64/active_mapping_test.rs).
Each root owns ten table frames and seven data frames. Explicit supervisor
4 KiB leaves map kernel text RX, constants R+NX, and data/BSS plus the complete
Threshold stack RW+NX. All other pages in the reserved low island are absent.
Admission checks actual GDTR, IDTR, TR, TSS/IST state and resident stack bounds.

A retained session borrows both stages and the shared physical-access owner
through A → B → A → bootstrap. The low user code address and a separate physical
probe both equal 4 MiB; reading the physical marker through the high alias
proves it is independent of the active low virtual mapping. Six exact CPL0
faults test read-only stores, guard reads, and NX fetches. Their single-use
predicates check root, RIP, CR2, error, selectors, flags and the complete saved
stack frame before changing only the fixed continuation RIP. SMAP, SMEP and
other unsupported CPU controls are excluded. Post-hardware validation permits
only A and, on writable 4 KiB leaves, D. Bootstrap restoration and borrower
withdrawal precede clearing and releasing every owned frame.

See the [Resident Mapping Activation Log](../../notebook/Development/2026-09-26%20Resident%20Mapping%20Activation%20Log.md)
for validation evidence: 94 focused x86 tests, eight strict memory-transcript
tests, freestanding Clippy, and all 24 regression targets passed. Native memory
proofs at 96 MiB and 320 MiB under TCG and KVM each verified twenty exact records
and restored all resources. All 236 frozen source files remained unchanged;
normal, dispatcher, and workspace images match the preceding checkpoint.

The separate owned-user increment above now exercises bounded ring-3 entry,
resumed stacks, and terminal task ownership using this residency. The CPL0
probes remain distinct evidence and establish neither general fault recovery
nor production user-copy. At the resident checkpoint they read hardware SS:RSP
independently; ADR 0044 now corrects the shared snapshot contract as well.
Native launch and compatibility adapters remain later steps.

## Previous owned-construction increment

Proposed [ADR 0042](../../docs/adr/0042-prove-inactive-owned-user-mapping-construction.md)
implements [retained staged ownership](../../kernel/src/arch/x86_64/owned_mapping.rs),
[temporary privileged physical access](../../kernel/src/arch/x86_64/physical_access.rs),
and a [native construction proof](../../kernel/src/arch/x86_64/owned_mapping_test.rs).
Four regions use seven data frames, nine table frames, and five noncopyable leases.
The proof checks every mapping and guard, injects five allocation-clear failures,
one population-write failure, and six cleanup-clear failures, then verifies exact
resource restoration and high-alias removal. The original root remains selected.
Host tests additionally cover all population writes and every readback position
of a four-table fixture. Focused checks and all 24 regression targets passed,
including the 96-MiB/320-MiB memory proof under both TCG and KVM. Evidence is in the
[Owned Mapping Construction Log](../../notebook/Development/2026-09-26%20Owned%20Mapping%20Construction%20Log.md).

This closes a bounded inactive construction/cleanup proof. The resident increment
above adds a separate admission and activation boundary. Original user-only roots
remain ineligible for selection; their readiness flag confers no activation
authority. The retained physical alias still prevents a global W^X claim.

## Previous memory-planning increment

Proposed [ADR 0041](../../docs/adr/0041-plan-bounded-user-mappings-and-physical-access.md)
implements inert [user mapping plans](../../kernel/src/arch/x86_64/mapping_plan.rs)
and [physical-window geometry](../../kernel/src/arch/x86_64/physical_window.rs).
The four-region host example includes code at 4 MiB, read-only data crossing a
2-MiB table boundary, separate writable data, and a distant guarded stack. Its
seven data pages need nine user-tree table frames. Independent page enumeration
checks the branch counts. These are planned addresses, not active translations;
the existing bootstrap PML4-zero reservation still applies to the live mapper.
Focused checks and all 23 regression targets passed; the normal, dispatcher,
and workspace images remain byte-identical to the preceding checkpoint. See the
[User Mapping Plan Log](../../notebook/Development/2026-09-26%20User%20Mapping%20Plan%20Log.md).

ADR 0042 consumes these plans for owned inactive construction. Planning itself
remains side-effect-free and proves neither allocation cleanup nor activation.

## Previous sustained-dispatch checkpoint

Proposed [ADR 0039](../../docs/adr/0039-prove-bounded-sustained-native-dispatch.md) selects
the sustained-dispatch proof. It introduces no artifact format or foreign
personality and leaves the existing desktop available for development. See the
[Sustained Native Dispatch Log](../../notebook/Development/2026-09-26%20Sustained%20Native%20Dispatch%20Log.md)
for implementation and validation evidence. All 23 validation targets passed,
including final TCG/KVM proofs and retained desktop regressions. A separate
VirtualBox attempt was blocked by host KVM ownership of AMD-V and its isolated
VM was cleaned up. These results close this bounded proof, not the remaining
execution prerequisites above.
