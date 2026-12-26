# Specifications

Normative specifications for Anomalous formats, subsystems, frameworks, and
tooling. This tree is the home of byte-exact format drafts, interface contracts,
and subsystem design specifications. Decision records stay in
[docs/adr](../docs/adr), living policy documents stay in [docs](../docs), and
working observations stay in [notebook](../notebook).

## Categories

### Formats

| Specification | Status | Description |
| --- | --- | --- |
| [codecs/image/effigy](../grimoire/effigy/) | Draft | RGBA-native, HDR-capable, transfer-oriented still-image codec (submodule `exec-anomalous-grimoire-effigy`) |
| [codecs/framebuffer-trace/eidolon](formats/codecs/framebuffer-trace/eidolon/) | Draft | Lossless framebuffer-trace codec and container (ADR 0017) |

Future codec and container specifications (including any Reliquary payload
format) belong under `formats/codecs/` and `formats/containers/`.

### System

The [system](system/) category holds subsystem architecture specifications:

| Specification | Description |
| --- | --- |
| [overview](system/overview.md) | System and control-plane overview |
| [boot](system/boot.md) | Threshold boot chain and handoff |
| [kernel](system/kernel.md) | Kernel mechanisms and proofs |
| [filesystem](system/filesystem.md) | One native file root, tags, virtual folders and versioned storage |
| [identity-and-authority](system/identity-and-authority.md) | Identity, authentication, and authority separation |
| [transaction-authority](system/transaction-authority.md) | The five links at which a transaction is authorized |
| [execution-readiness](system/execution-readiness.md) | Native ABI, artifact, and launch readiness audit |
| [package-management](system/package-management.md) | Covenant package and environment transactions |
| [lambda-desktop](system/lambda-desktop.md) | One root canvas, UNIBAR, tabbed desks, Reactor and shared shapes |
| [desktop-launcher](system/desktop-launcher.md) | Bounded bootstrap workspace launcher |
| [native-editor](system/native-editor.md) | Native editor and document service contracts |
| [native-storage-device](system/native-storage-device.md) | Native storage device contract |

### Languages

| Specification | Status | Description |
| --- | --- | --- |
| [canticle](languages/canticle.md) | Proposed | Typed capability-explicit command language (ADR 0010) |

### Frameworks

| Specification | Status | Description |
| --- | --- | --- |
| [nil](frameworks/nil/) | External | NIL language and runtime documentation index (ADR 0016, ADR 0092) |

### Tooling

| Specification | Status | Description |
| --- | --- | --- |
| [antimatter](tooling/antimatter/) | External | Antimatter editor direction index (ADR 0045, ADR 0073) |
