# ADR 0180: Add unsigned integer types to Ny and Matrix

- Status: Accepted — Ny interpreter/bundle route implemented and verified; native LLVM lowering and the Matrix surface remain gated
- Date: 2026-12-24
- Builds on: ADR 0045 (Native, Antimatter, Ny and Hag direction), ADR 0112 (bounded module globals and integer text), ADR 0113 (bounded nominal unit and integer enums)
- Scope: The Ny scalar type system, its interpreter VM, the native LLVM lowering, and the Matrix surface that shares Ny semantics.

## Context

The scalar type system registers a full ladder of integer widths — `i8`,
`i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` — as type symbols, but only a
subset is actually usable. The cast contract accepts `bool`, `i32`, `i64`,
`u8` and `f64`; every other width is named in an explicit "unavailable scalar"
refusal. Numeric promotion joins only `i32`, `i64`, `u8` and `f64`. Owned
buffers admit only `i32`, `i64` and `u8` elements. The unsigned widths above
`u8` are therefore declared but unreachable: a program that names `u32` is met
with a cast refusal rather than a value.

This is not a cosmetic gap. Cryptographic constructions are specified over
fixed-width unsigned words. ChaCha20 and Poly1305 (RFC 8439), the SHA-2 family,
HMAC, and essentially every block cipher and hash operate on 32-bit or 64-bit
*unsigned* integers with defined wrap-around addition, XOR, and rotate. Ny
today can express none of this without emulating unsigned arithmetic on `i64`
with manual masking at every step — a pattern that is verbose, error-prone, and
impossible to audit cleanly. The Djinn tool, which encrypts files at rest and
dual-encrypts the warehouse shards, cannot build a real AEAD on the current
scalar surface.

The signed-only surface also forces a correctness hazard: `i32` overflow is
either a trap or wraps depending on context, and there is no type that
expresses "this value is a 32-bit unsigned word and arithmetic on it wraps at
2^32." Programmers fall back to `i64` masking, which silently changes the width
of every intermediate and makes rotate-left and carry propagation wrong by
construction.

Matrix shares Ny semantics through the same core, so any scalar type added to
Ny must be expressible and behave identically in Matrix. A type that exists in
one surface and not the other breaks the single-semantic-core promise.

## Decision

### Promote the declared unsigned widths to first-class scalars

Make `u16`, `u32`, and `u64` fully supported scalar types, matching the
contract already provided for `u8`, `i32`, and `i64`. This completes the
declared ladder rather than inventing new names; `i8`, `i16`, `f32`, `char`,
`isize`, and `usize` remain out of scope for this decision and keep their
existing refusal unless a later ADR admits them.

Each unsigned type is a fixed-width value with:

- **Wrap-around arithmetic.** Addition, subtraction, and multiplication wrap
  modulo 2^width. There is no overflow trap on the unsigned types; the defined
  behavior is the wrap, which is exactly what fixed-width cryptographic words
  require. Checked variants (`checked_add`, and so on) remain available for
  code that needs to observe overflow instead of wrapping.
- **Bitwise operators.** `&`, `|`, `^`, `<<`, `>>`, and unary complement are
  defined over the full width. Right shift is logical (zero-filling), not
  arithmetic, because the type is unsigned.
- **Rotate.** Rotate-left and rotate-right over the full width, as intrinsics
  or library functions over the primitive operators. ChaCha20's quarter round
  is expressed directly in terms of these.
- **Literal typing.** An integer literal that fits the type's range adopts it
  under an explicit `as u32` (and so on) cast; the existing rule that a bare
  hex literal is `i32` is unchanged, so widening to an unsigned type is always
  an explicit, visible cast.

### Keep the promotion ladder explicit and total

Extend numeric promotion so that mixing an unsigned width with a signed width
of the same or larger rank promotes to the wider signed type only when the
signed type can represent the full unsigned range (`u32` with `i64` promotes to
`i64`; `u64` has no wider signed type and promotes to `u64` or is rejected in
mixed signed arithmetic). Mixing different unsigned widths promotes to the
wider unsigned width. The promotion table is total over the admitted scalar
set; a combination that has no defined promotion is a compile error, never a
silent narrowing.

### Land the same surface in Matrix

Matrix gains the same three types with identical semantics, spelled through
Matrix's prose surface (a binding is written with `as`, an assignment with
`set ... to`, a return with `returns`). Because Matrix and Ny share the
semantic core, the implementation lands once in the core and is exposed through
each surface's syntax. A conformance artifact exercises each unsigned type in
both languages and asserts identical results, including wrap-around at the
width boundary, logical right shift, and rotate.

### Preserve the native lowering boundary

The interpreter VM gains full unsigned arithmetic. The native LLVM lowering
gains the corresponding unsigned operations (`uadd`, `usub`, `umul`,
`lshr`, and the rotate patterns). Where a lowering is not yet implemented for a
width, the compiler refuses with the existing "native route does not carry
this" diagnostic rather than silently miscompiling. The bundle (embedded VM)
route is unaffected and is the route Djinn ships.

## Consequences

Crypto becomes expressible in pure Ny and Matrix. A ChaCha20-Poly1305 AEAD,
SHA-256, and HMAC can be written as portable standard-library code with no
native dependency, no manual `i64` masking, and a readable correspondence to
the RFC text. This unblocks the Djinn crypto layer and removes the reason every
downstream project was forced to either ship a native cipher dependency or roll
its own.

The declared-but-unreachable types stop being a trap. `u32` and `u64` already
appear in the type registry and in error messages; promoting them removes the
inconsistency between what the language names and what it accepts.

There is a cost. The promotion table, the cast contract, the owned-buffer
element rules, the VM arithmetic, the LLVM lowering, and both language surfaces
all change, and each needs conformance coverage. The unsigned types widen the
scalar set that every downstream consumer must handle. The checked-overflow and
wrapping distinction must be documented clearly enough that a programmer never
reaches for a wrapping operation when they meant a checked one.

This decision does not admit `i8`, `i16`, `f32`, `char`, `isize`, or `usize`.
Those keep their existing refusal. Admitting them is a separate decision with
its own scope.


## Implementation status (2026-12-24)

The Ny interpreter and bundle (embedded VM) route is implemented and verified
on branch `nilstd-pure-nil-crypto` of `exec-nil-framework`:

- Cast, promotion, scalar arithmetic, text conversion, and the dynamic-type
  whitelist admit `u16`, `u32`, and `u64`.
- A cast retains the low N bits (wrap), and unsigned text conversion formats
  the true magnitude.
- Conformance: `ny_nil_loader_tests`, `nil_anything_vm_tests`, and
  `nil_binding_reference_contract_tests` pass; `u32` add/xor/shl/shr and
  `u16`/`u32`/`u64` wrap-around confirmed against hand computation.

Still gated, and deliberately so:

- **Native LLVM lowering.** The bundle route carries the unsigned types; the
  native route refuses them with the existing "native route does not carry
  this" diagnostic until the lowering is implemented. This matches the
  boundary this ADR set.
- **The Matrix surface.** Matrix and Ny share the semantic core, but the
  Matrix prose surface has not yet been exercised for the unsigned widths.
  The conformance artifact that asserts identical results in both languages
  is outstanding.
- **u64 literals at or above 2^63.** A decimal or hex literal that exceeds
  the signed i64 literal range is still rejected at parse time, so a u64
  constant near 2^64 must be composed (for example from two halves) rather
  than written directly. This does not affect ChaCha20, which is pure u32.
