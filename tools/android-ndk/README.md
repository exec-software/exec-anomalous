# Android x86-64 checks

Use a Linux x86-64 host with the [Anomalous build prerequisites](../../readme.md),
Python 3.11 or newer, GNU binutils and an [Android NDK](https://developer.android.com/ndk/guides/other_build_systems)
that ships the x86-64 API 35 compiler. Run from the repository root.
The recorded build used NDK `30.0.16248370`. An ordinary Anomalous build
needs no Android SDK.

```sh
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/30.0.16248370"
./djinn run -- android-ndk-guest-smoke
./djinn run -- android-ndk-inspect
```

## What runs in Anomalous

The first command builds a private copy under `build/android-ndk-guest/`.
It uses NDK Clang for the entry assembly and
[startup C code](../../vessels/anomalous-linux-client/src/android_startup.c).
A successful boot requires the startup checks, a real syscall, handoff
to the Rust editor and a match with the native application baseline.
It boots QEMU at 96 and 320 MiB and separately verifies the displayed
editor strip. Each run leaves a new evidence directory with its compiler
identity, hashes, ELF files, disassembly, serial logs and framebuffer.
The temporary build tree is removed on exit.

This is a freestanding, statically linked test using the existing Linux
record devices. The dynamic program below does not run in this guest.

## Inspect a real Android program

The second command builds [hello.c](hello.c) as a normal PIE and checks
its identity, interpreter, dependencies and layout. It also builds or
edits invalid examples that must be rejected. With no runtime directory
it prints an explicit skip for the four-image process test.

To run both host checks, provide matching x86-64 files named `linker64`,
`libc.so` and `libdl.so` from one trusted Android runtime. The NDK's
link-time stubs cannot substitute for these runtime files. For example,
use a disposable Android 16 API 36 x86-64 emulator you control and select
its serial explicitly. Adjust the serial to match that emulator.

```sh
serial=emulator-5554
export ANOMALOUS_ANDROID_RUNTIME="$(mktemp -d)"
runtime=/apex/com.android.runtime
adb -s "$serial" pull "$runtime/bin/linker64" "$ANOMALOUS_ANDROID_RUNTIME/"
adb -s "$serial" pull "$runtime/lib64/bionic/libc.so" "$ANOMALOUS_ANDROID_RUNTIME/"
adb -s "$serial" pull "$runtime/lib64/bionic/libdl.so" "$ANOMALOUS_ANDROID_RUNTIME/"
./djinn run -- android-ndk-inspect
```

The four ELF files share one 512 MiB input budget. The test independently
reconstructs all LOAD ranges, checks the copied
and zeroed bytes, checks the initial stack and rejects swapped or modified
inputs. It reads no device automatically. Keep runtime binaries and
reports outside version control.

## Save a plan for review

```sh
work="$(mktemp -d)"
cc="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android35-clang"
"$cc" -Os -fPIE -pie tools/android-ndk/hello.c -o "$work/anomalous-hello"
cargo xtask android-image-inspect "$work/anomalous-hello"
printf '0123456789abcdef' > "$work/fixture-16"
cargo xtask android-process-inspect "$work/anomalous-hello" \
    "$ANOMALOUS_ANDROID_RUNTIME/linker64" "$ANOMALOUS_ANDROID_RUNTIME/libc.so" \
    "$ANOMALOUS_ANDROID_RUNTIME/libdl.so" "$work/fixture-16" "$work/plan"
python3 -m json.tool "$work/plan/report.json"
```

The 16 bytes are deterministic test data. Never use them as real entropy.
The process command also writes `stack.bin`. It refuses an existing
output directory. Each nested ELF report uses the shared Linux layout
schema. At the top level `executed` and `admitted` are both false.
The Android identity, ordered dependencies and input hashes are review
evidence only. See [ADR 0212](../../docs/adr/0212-start-android-with-the-native-ndk.md)
for the accepted profile and [the reference run](../../notebook/Development/2026-12-25%20Android%20NDK%20Log.md)
for the comparison with the stock emulator.

## Boot the Android 16 linker in Anomalous

The optional guest test uses the API 35 command built above and only
`linker64` from the runtime directory. It requires the two exact
[measured inputs](../../notebook/Development/2026-12-25%20Android%20NDK%20Log.md)
from NDK `30.0.16248370` and Android 16 Google APIs x86-64 revision 7.
Other SDK revisions may produce different bytes. A digest mismatch stops
the build. The test never searches the host for a replacement.

```sh
export ANOMALOUS_ANDROID_PROGRAM="$work/anomalous-hello"
./djinn run -- android-linker-smoke
cargo xtask verify-android-linker-transcript build/qemu_android_linker_96M.log
cargo xtask verify-android-linker-transcript build/qemu_android_linker_320M.log
```

The smoke target inspects the normal image, builds the dedicated image
and supplies `build/android-linker/source.bin` through QEMU's `fw_cfg`.
Use `./djinn run -- android-linker-image` to build just the image and its inputs.
The disk image alone lacks the program and interpreter. Keep the local
`build/android-linker/` directory for the verification commands. They
reconstruct the launch from retained files without access to the SDK.

Each boot runs four launches of the same interpreter.

| Launch | Successful returns | Unanswered request |
| --- | --- | --- |
| First | None | `arch_prctl(ARCH_SET_FS)` |
| Second | Thread pointer installed | `getpid` |
| Third | Thread pointer installed, `getpid` and `gettid` both return 1 | `mmap` for 12 KiB |
| Fourth | Same first three returns, then `mmap` returns `0x100000000` | `set_tid_address(0x6019d098)` |

All three tasks retire in each launch. The last two launches check that
a spent FS token cannot complete `getpid`. The fourth also refuses a
short mapping, a duplicate proposal and a return address one page above
the proposal. Look for `kernel.android_linker_test.mapping_reply` with
both observed pointers equal to 4294967296. The final `held` record
preserves the pending frame. The last `passed` record reports five raw
calls, four returns and 22 native operations.

Regenerate older logs before verification. The verifier needs all four
launches and their matching retained files. Its input limit is 32 KiB per
boot and 4 KiB per record.

The dynamic program's `hello.c` output remains a result from the stock
emulator. See [ADR 0233](../../docs/adr/0233-map-the-android-linker-thread-storage.md)
and the [guest measurements](../../notebook/Development/2026-12-27%20Android%20Linker%20Mapping.md).
