# ADR 0240 — Implement restricted foreign ABIs ourselves

- Status — Accepted
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0045](0045-select-native-antimatter-ny-and-hag-direction.md), [0053](0053-prove-a-supervised-userspace-syscall-veil.md), [0212](0212-start-android-with-the-native-ndk.md) and [0213](0213-observe-the-android-linker-first-call.md)

## Context

ADR 0008 developed each compatibility veil independently and required every
one to publish its tier. It did not say where a veil's foreign components come
from. In practice the Linux and Android work settled into a habit: pin a vendor
runtime by digest, name it through an environment variable, keep it out of
version control, and measure against it. That habit works because Bionic is
Apache-2.0 and glibc is redistributable.

Scoping macOS showed the habit does not generalise. The components a Darwin
veil would want are closed in three different ways at once. `libSystem` and the
dyld shared cache are not redistributable under any license, because they are
covered by the macOS software licence agreement rather than an open one. The
Darwin core that is published — XNU, dyld, Libc — is under APSL 2.0, which is
GPL-incompatible and carries per-file source availability on external
deployment, notice retention and patent termination; placing those files in this
MIT tree would not make them MIT, and the obligations would travel with any
distribution. Darling, the most advanced prior art, is GPLv3 and cannot be
copied here at all. Apple's own publishing has also degraded: source releases
stop at 26.5 while 26.7.3 shipped, and Apple no longer names Darwin on its
open-source page.

Without a rule, each veil would settle its own provenance case by case, and a
qualified proof could come to depend on bytes that nobody outside this project
can lawfully obtain. That is the opposite of what ADR 0008's tier publication is
for.

Reimplementing an interface is settled ground. *Google v. Oracle* (2021) held
reimplementing an API to be fair use; *Sega v. Accolade* and *Sony v. Connectix*
protect reverse engineering aimed at interoperability; in the European Union the
Software Directive Article 6 permits decompilation for interoperability and
*SAS Institute v. World Programming* held that functionality, programming
languages and file formats are not protected by copyright at all. Wine, Samba,
ReactOS and PureDarwin all rest on that ground.

## Decision

Every compatibility veil ships Anomalous's own implementation of any foreign
component that is closed, restricted, or not redistributable under this
repository's MIT license. This is a standing rule across all foreign ABIs —
macOS, Android, and Windows when it is reached — and not a macOS exception.

A pinned vendor binary is an oracle, not a product. It exists to measure
against and to demonstrate that our implementation matches. It is never a
runtime dependency of the shipped system. ADR 0213 already treats the Android
`linker64` this way, as comparison evidence; this record makes that the general
case rather than an accident of how the Android proof was written.

During development a veil may consume vendor components obtained from install
media or a device the project lawfully owns, under the existing Android
provenance pattern: an environment variable names the operator's own copy, the
digest is pinned, a mismatch stops the build, the build never searches the host
for a replacement, and the bytes stay outside version control. Tooling to help
extract those components is planned and is not a prerequisite.

Derive foreign interfaces from published headers and SDK interface
declarations, and from measured behaviour of real binaries, which is already how
the Android stops were established. Do not derive them by transcribing
implementation source. Reading APSL-covered source is licensed and is not
infringement, but it weakens any later showing that our implementation is
independent, which is why ReactOS separates those who read from those who
write.

Do not place APSL, GPL, or non-redistributable source in this repository. This
holds even where the license is an open one, because APSL 2.0 and GPLv3
obligations are incompatible with distributing this tree under MIT alone. It
also follows ADR 0045 and the repository guidance: new code above the kernel
starts in Ny and Matrix, and importing foreign C is the opposite of that
direction.

Publish credit for the projects whose interfaces and documentation we rely on,
Apple's Darwin among them, in a third-party notices file alongside the operating
system credits. Credit is owed and will be given. It is not the compliance
mechanism for a copyleft obligation and must not be recorded as though it were;
`AUTHORS.md` states that it adds no conditions to the license, and that remains
true.

Record provenance and ADR 0008 tier per component, not per platform. A single
veil may legitimately hold an Anomalous trap layer, an Anomalous library
implementation, and a pinned vendor oracle used only by its tests.

## Alternatives

- Vendoring Darwin source would import APSL obligations into an MIT tree and
  leave the project distributing files under terms it does not control, for a
  target Apple no longer publishes completely.
- Depending on vendor runtimes at runtime would make every proof unreproducible
  by anyone without the same licensed media, and would make the shipped system
  redistributable only to people who already own the foreign platform.
- Restricting macOS to isolated virtualization is a legitimate ADR 0008 tier and
  remains available, but it answers a different question: it runs the foreign
  system rather than letting an Anomalous veil serve a foreign program.

## Consequences

The engineering is larger than consuming a vendor runtime, and visibly so for
macOS: `libSystem` spans several thousand exported symbols across libc,
libpthread, libdispatch, libmalloc, libplatform and libxpc, and dyld is a
substantial loader in its own right. Darling has worked at this for over a
decade with Apple's published source in hand and is still not a daily driver.
Claiming otherwise in any public material would fail the measured-proof
requirement in the repository guidance.

Android is reframed rather than changed. Nothing in Bionic is closed, so the
existing proofs stand as written; what changes is that the pinned emulator
`linker64` is named as the comparison reference it already is, and an Anomalous
linker and C library become the eventual deliverable rather than an implied
dependency on Google's.

The existing [notice](../../notice.md), which covered build-tool provenance
only, is widened by this record into the project's third-party notices file. It
now states the crates fetched for host tools, the interfaces Anomalous
implements rather than imports, the prior art deliberately not used, and the
trademarks involved. It says in terms that attribution does not discharge a
copyleft obligation, so the file cannot later be mistaken for compliance.

This rule does not satisfy ADR 0008's requirement of explicit legal review
before macOS compatibility proceeds. That gate is unchanged and the project
owner is handling it directly.

The Darwin trap layer additionally needs a wider caller return contract than
the current veil completion can express, because Darwin signals syscall failure
with the carry flag and a positive errno rather than a negative return value.
That is a kernel boundary change and is recorded separately.
