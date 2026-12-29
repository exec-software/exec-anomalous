# Delivering the network interrupt — sequencing

Written before the code, for review. Everything here is read off the running
kernel or its source, not assumed.

## The correction that makes this smaller

Three write-ups in [PR #48](https://github.com/exec-software/exec-anomalous/pull/48)
said the network work runs at `lib.rs:234` and interrupts are armed at
`lib.rs:564`, 330 lines later, and that the next brick would therefore have to
**move boot order**.

**`lib.rs:564` is `console::draw_text_fallback()`.** External interrupts are
armed at `lib.rs:681`:

```rust
let interrupts = match arch::initialize_external_interrupts() { ... };
if !arch::enable_external_interrupts() || !arch::external_interrupts_enabled() { ... }
```

So the gap is 234 → 681, and it runs the right way round: **the device is
brought up long before interrupts are armed.** Nothing has to move. The next
brick adds to boot order rather than reordering it, which makes it a far safer
change than advertised.

## What already exists

- `interrupts.rs` programs both PICs: `pic_master_vector 0x20`,
  `pic_slave_vector 0x28`, `pic_vector_count 16`.
- `interrupt_stubs: [unsafe extern "C" fn(); 16]` — **a stub for all sixteen
  PIC lines already exists.** No new assembly entry point is needed.
- `write_master_mask` / `write_slave_mask`, with the policy expressed as named
  masks (`pic_all_masked`, `pic_timer_mask`, `pic_keyboard_mask`) and
  `restrict_to_scheduler_timer` / `restrict_to_interactive_input` choosing
  between them.

## What the device said ([ADR 0338](../adr/0338-which-way-it-would-arrive.md))

Pin 1 (INTA#), **line 11**, pin not disabled, MSI-X also available, and the pin
**already asserted** before anything listens.

Line 11 is on the **slave** PIC: bit 3, delivered as **vector 0x2b**, and the
slave reaches the processor only through **master bit 2**, the cascade. The
slave is currently `pic_all_masked`.

## The plan

1. **Name the line, don't hardcode the mask.** The line comes from
   configuration space (11 here) and firmware may assign another. Derive
   master/slave bit and vector from the line read at run time; refuse a line
   outside 0–15 rather than shifting by it.
2. **A handler at the derived vector** that reads the virtio status byte and
   nothing else. ADR 0338 measured that **reading the byte is what lowers the
   pin**; on a level-triggered input a handler that skips it re-interrupts
   forever. It must then send EOI to **the slave and then the master** — a
   slave-line interrupt that EOIs only the master leaves the slave latched.
3. **Unmask last, after the handler is installed**, and only after
   `enable_external_interrupts` has succeeded. The pin is *already asserted*,
   so the interrupt fires on the very first instruction after unmasking. There
   is no quiet window to install a handler in afterwards.
4. **Extend the mask policy rather than bypassing it.** `restrict_to_*` own the
   masks; a network line written straight to the port would be undone the next
   time either runs.
5. **Count, don't trust.** The handler increments a static; the smoke requires
   it to have risen without the kernel polling for it. Reaching the handler is
   the only evidence that delivery works.

## What could go wrong, and the tripwire for each

| hazard | tripwire |
|---|---|
| handler doesn't read the status byte → re-interrupts forever | QEMU wedges; the smoke's deadline catches it, and a count far above the frames sent says it |
| EOI to master only | second interrupt never arrives; count stops at 1 |
| unmask before the handler is installed | triple fault on an unhandled vector — so the order in step 3 is the mitigation, not a check |
| line hardcoded as 11 | derive it, and refuse a line out of range |
| `restrict_to_*` undoing the unmask | assert the mask after each policy call |

## Explicitly not in this brick

MSI-X, though the device offers it and it is the better mechanism: no sharing
and no level-triggered acknowledge. It needs a table mapped and an address and
vector written into the function, and it should not be built in the same change
that first proves delivery works at all.

Also not: a receive path that *waits* on the interrupt. Something has to be
woken, and nothing in this kernel sleeps yet. The handler counts and
acknowledges; turning that into a wake-up is the brick after.
