---
title: "Anomalous — Linux cat copies binary and text input"
date: 2026-12-25
tags: [linux, elf, veil, qemu, stdin, stdout, exit]
status: measured
---

# Linux cat copies binary and text input

The unchanged dynamically linked `/usr/bin/cat` copied a file containing
both NUL and `0xff`, then copied a shorter text file in a fresh launch.
Each time it reached EOF on the second read, closed all three standard
descriptors and called `exit_group(0)`. Both exits retired the caller and
the veil. The peer survived and the supervisor recovered its resources.

[ADR 0211](../../docs/adr/0211-copy-linux-standard-input-through-cat.md)
records the scope. Branch `codex/linux-cat-input` adds the Linux service
in `42ac09b`, the kernel supervision in `7fdeb51` and the host image
and transcript checks in `7daccae`.

## Reproduce the result

Use the [pinned Linux inputs](../../readme.md) and run
`make linux-loader-cat-smoke`. No arguments or host stdin are required.
The last two lines after verification at 96 and 320 MiB are

```text
Cat
Verified cat copied binary and text input at 96/320 MiB and exited successfully.
```

The visible line comes from the last guest capture. The host checks
the binary input without writing arbitrary binary bytes to the terminal.
Run `cargo xtask verify-linux-loader-cat-transcript <log>` with the
retained artifacts for an individual boot. The QEMU test reports
success with debug exit 33. Each application status comes from its
own guest process exit record.

## What ran

The host admitted the 39,384-byte Ubuntu coreutils 9.4-3ubuntu6.3
executable. Its 11 pages, the interpreter's 58 pages and the 16 stack
pages account for 85 caller pages. The initial stack image occupied 352
bytes at `0x7fff0000fea0`. We traced the text range
`0x40002000..0x40006fff` using QEMU TCG with `-d exec -dfilter`.
All nine launches entered at `0x40003ac0` and reached `main` at
`0x40002730` in order. We excluded a translation block from the count
only when QEMU explicitly stopped before executing that same block.

Every launch used the same binary, interpreter, library and stack.
Libc received the fixed stack limits, observed unavailable entropy,
sampled the monotonic clock twice, queried the break at `0x4000b000`
and received that same value when it asked for `0x4002c000`.
It then used the [1 MiB fallback](../../docs/adr/0209-back-the-linux-echo-allocation.md).

| Scenario | Calls | Replies | Native operations | Last request |
| --- | ---: | ---: | ---: | --- |
| 29 | 34 | 33 | 1,080 | Sequential access hint |
| 30 | 35 | 34 | 1,084 | Initial read |
| 31 | 36 | 35 | 1,102 | Write 13 bytes |
| 32 | 37 | 36 | 1,121 | Second read |
| 33 | 38 | 37 | 1,125 | Close stdin |
| 34 | 39 | 38 | 1,129 | Close stdout |
| 35 | 40 | 39 | 1,133 | Close stderr |
| 36 | 41 | 40 | 1,137 | Accepted exit after copying binary input |
| 37 | 41 | 40 | 1,128 | Accepted exit after copying text input |

The first seven launches leave their last request pending. The final
two each receive exactly 40 replies. Call 41 never returns to the caller.

## What was copied

Calls 32 and 33 wrote separate 144-byte status records to the same
stack address, `0x7fff0000fb30`. The second delivery started with the
pipe status left by the first. The read-only input status declared the
selected size. After the sequential hint the caller requested 131,072
bytes at `0x180001000`. The supervisor checked the full requested span
before delivering just the available bytes.

| Input | Size | Bytes read and written in order |
| --- | ---: | --- |
| Binary | 13 | `61 6c 70 68 61 00 ff 6f 6d 65 67 61 0a` |
| Text | 4 | `43 61 74 0a` |

The read stage rejected premature completion, eight invalid stage
attempts and four invalid completions. The next write requested exactly
the committed count at the same address. The veil read from the caller
and the supervisor checked that copy against a separate readback and
the prior delivery. Both premature and wrong-length write completions
failed. The successful binary and text launches made 200 and 191 copy
attempts respectively, with 18 rejections in each. The next read
returned zero with no new copy.

On Linux the same executable and empty environment gave exactly those
bytes, empty stderr and exit status zero with both the installed runtime
and the pinned interpreter and libc. The [echo comparison](2026-12-21%20Linux%20Echo%20Output%20Log.md)
continues to test a separate ten-byte write.

## Size and stack checks

The cat veil uses size optimization and LLVM machine outlining while
retaining frame pointers. Its executable segment occupies 32,352 bytes
of the existing 32,768-byte limit. The image target selects those flags
only for this profile. The largest staged loader delivery in the cat
profile is the 832-byte ELF header read. Limiting ten sets of three
journal buffers to this size saves 97,920 bytes. The separate caller
read gate retains its page capacity. The other profiles keep their
original staging capacity.

An early `true` build stopped at `owned_resident_geometry` at both memory
sizes. The disassembly showed `initialize` reserving `0x7428` bytes on
the bootstrap stack while preparing the address space. Moving owner
construction into a separate non-inlined function reduced that reservation
to `0x11e8` before entering mapping preparation. We retained the existing
16 KiB headroom check and the existing stack size.

## Verification

A complete cat boot contains 966 serial records including 341 syscall
observations, 332 replies, 18 clock samples, nine pairs of status
deliveries, seven input deliveries, six output captures and two accepted
exits. The transcript budget is 1 MiB. All 120 focused host loader tests
passed. We also changed status bytes, staged input, readback, output,
registers, syscall arguments, EOF results, descriptor order, exits and
whole launches. The verifier rejected all 715 altered transcripts.

The four boots used identical boot disks and firmware inputs. Increasing
memory from 96 to 320 MiB increased the free frame count from 24,053
to 81,397 on both engines. The last two columns show the guest timer
ticks for scenario 37. Each boot has its own clock origin.

| Engine | RAM in MiB | Serial bytes | First tick | Second tick |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 1,019,029 | 5,692 | 5,721 |
| TCG, Nehalem | 320 | 1,019,020 | 5,184 | 5,255 |
| KVM, host CPU | 96 | 1,019,048 | 115,134 | 115,281 |
| KVM, host CPU | 320 | 1,019,042 | 116,394 | 116,561 |

Two additional TCG boots traced the executable at both memory sizes.
Both showed all nine entry and main pairs and reproduced the captured
bytes and exit statuses. These measurements establish behavior for the
pinned inputs. They give no host performance guarantee.

## Regression checks

The three program verifiers accepted all 12 matching transcripts and
rejected all 24 attempts to verify a different program's transcript.
The 348 syscall observations and 326 replies for each `true` run
matched the previous checkpoint. The 341 syscall observations and
three ten-byte captures for each `echo` run also matched. Clock values
vary with each boot. The guest reports the same successful exits at
calls 26 for `true` and 36 for `echo`.

Clean builds reproduced the boot disks, native load segments, initial
stacks and firmware inputs for all three profiles. All three loader
smoke targets passed. The write and zero mapping tests passed. The
native Antimatter comparison covered keyboard selection, scrolling,
save and cold reopen for the reader. The editable session passed fixed
turns, continuation, two refused saves and an exact three-page cold
reopen.

The 15 standalone repository checks and 23 additional desktop and
application checks passed. The three loader profiles each passed 799
kernel tests. The all-feature kernel passed 887 tests and the host
tools passed 572.

The full `make check` passed. Its 458 printed recipe lines matched the
dry run in order, covering 416 commands after joining continuation
lines. All nine isolated checkouts matched the same 1,155-file source
manifest excluding Markdown. The images from this build again matched
all three tested disks. All 13 VirtualBox proof tests passed. The
session lacked access to the host VirtualBox driver, so we could not
verify a live VirtualBox boot.

## Limits and next comparison

Each input is fixed at launch and fits in a single successful read.
There is no terminal, pathname argument or general filesystem behind
descriptor 0. A next test should supply two nonempty chunks of different
lengths before EOF. Check the file position after each read and require
each write to use the current count and bytes, including a shorter last
chunk.
