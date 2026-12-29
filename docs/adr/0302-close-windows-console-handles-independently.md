# ADR 0302 — Close Windows console handles independently

- Status — Accepted for the opt-in Windows x64 console clients
- Date — 2026-12-28
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0258](0258-exercise-windows-x64-console-imports.md) and [0264](0298-separate-windows-code-and-imports.md)

## Context

The original console client uses a single fixed output token. A program
that closes one stream needs to keep using the other. Both standard
streams may ultimately write to the same console, so retiring the native
console grant on either close would invalidate too much authority.

The [standard handle table](https://learn.microsoft.com/en-us/windows/console/getstdhandle#handle-disposal)
stores values. Reading a slot again does not validate or reopen its
handle. [CloseHandle](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle)
invalidates the handle. Subsequent operations must detect stale values.
Neither of the two published utilities imports `CloseHandle`, so these
calls need independently compiled clients.

## Decision

Add two builds of the [Clang client](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/16f530d5a80cda8de6dad9c3bff6aaf1056e0bff/client.c)
to the supervised Ny vessel experiment. Each obtains stdout and stderr,
closes one, reads its slot again, tries a stale write and repeats the close.
It then writes the 23-byte confirmation through the survivor, closes that
handle and tries a final write. Swap the roles in the second build.

The single-threaded test task owns two zero-initialized close flags and
one DWORD of last-error state on its existing writable, non-executable
page. The [binding](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/16f530d5a80cda8de6dad9c3bff6aaf1056e0bff/bridge.S)
matches the low DWORD of a standard selector and all 64 bits of a handle.
Both `WriteFile` and `CloseHandle` consult the same open slots. A successful
close changes just one flag. Unknown or closed tokens return false and set
`ERROR_INVALID_HANDLE` (6). A synchronous [WriteFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-writefile)
clears the validated count before checking the handle. The client reads
[GetLastError](https://learn.microsoft.com/en-us/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror)
immediately after the first stale write and the repeated close.

Extend the existing Ny inspector with one ordered four-name import
profile. Derive both thunk tables and the hint/name extents from their
checked sizes, validate the zero terminators, and append the two new
offsets only for that profile. Keep the original two clients' five-field
output and binary pins. Require the reviewed PE digest as well as its
layout. Verify the linked targets, every byte outside the IAT and the
location of all three mutable fields before boot.

## Tradeoffs

The two streams have independent lifetimes and share one native sink.
The trace distinguishes which survived. The console bytes alone cannot
do so. The binding uses no new kernel operation or public Dimension API.
A process-wide handle table with reusable slots, duplication, redirection
or multiple threads would need a different design. In particular, a
multithreaded implementation must keep last-error state per thread.

The clients have one caller and no way to allocate a new handle after
closure. The released GetKey and ROT13 bindings retain their own fixed
import contracts. No change to the shared NIL compiler or SDK is needed.

## Verification

Run the following in an assembled workspace.

```sh
./djinn run -- windows-x64-inspect
./djinn run -- windows-x64-wine-reference
./djinn run -- windows-x64-guest-smoke
```

Compare the Wine output and exit status with the
[measurements](../../notebook/Development/2026-12-28%20Windows%20x64%20handle%20lifetimes.md).
At 96 and 320 MiB, require one PE entry, two successful closes, three
invalid-handle results, two error reads and exactly one native write
return per handle client. Verify Ny's subsequent Matrix reply, exit 42
and complete resource release. The guest-only refusal client must still
reject all five original attempts before its valid write.
