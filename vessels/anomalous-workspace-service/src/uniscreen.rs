//! Device edge for the opt-in freestanding Ny/Matrix workspace owner.
//! Ny owns the desktop. The only outward operations here are the existing
//! copied physical input, idle, full-width RGB8 rows and orderly exit rites.

use super::{frame_height, frame_width, rite_bridge, rite_physical_input_v1};
use anomalous_workspace_service::keyboard_state;
use core::arch::asm;
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};

#[path = "uniscreen_raster.rs"]
mod raster;
use raster::primitive;

const _: () =
    assert!(frame_width as usize == raster::width && frame_height as usize == raster::height);

unsafe extern "C" {
    fn nyrt_heap_init(base: *mut u8, size: u64);
    fn __ny_entry() -> i32;
    static anomalous_workspace_service_image_start: u8;
    static anomalous_workspace_service_image_payload_end: u8;
}

#[repr(align(16))]
struct arena([u8; 4096]);

struct transport {
    bridge: rite_bridge,
    keyboard: keyboard_state,
    pointer: pointer,
    pending: Option<rite_physical_input_v1>,
    display_words: [u64; 6],
    commands: &'static mut [primitive; raster::capacity],
    layers: raster::composition,
    count: usize,
}

// Only this task can reach its BSS. Keep the list out of Ny's call stack.
static mut display_list: [primitive; raster::capacity] = [primitive::empty; raster::capacity];
static active: AtomicPtr<transport> = AtomicPtr::new(ptr::null_mut());

fn withdraw() -> ! {
    // SAFETY: A broken transport must never continue, retry partial output
    // or let Ny assume a frame committed. The workspace contains user faults.
    unsafe { asm!("ud2", options(noreturn, nomem, nostack)) }
}

#[unsafe(no_mangle)]
extern "C" fn __ny_host_fail(_message: *const u8) -> ! {
    withdraw()
}

#[unsafe(no_mangle)]
extern "C" fn anomalous_workspace_service_run(
    word0: u64,
    word1: u64,
    word2: u64,
    word3: u64,
    word4: u64,
    word5: u64,
) -> ! {
    let mut region = arena([0; 4096]);
    let list = &raw mut display_list;
    let mut session = transport {
        bridge: rite_bridge { sequence: 0 },
        keyboard: keyboard_state::new(),
        pointer: pointer::new(),
        pending: None,
        // The entry stub passes through six scalar registers unchanged.
        // Their interpretation belongs to the Ny presenter.
        display_words: [word0, word1, word2, word3, word4, word5],
        // SAFETY: The workspace enters exactly once in a fresh address space.
        // Only this session borrows the list until the task is withdrawn.
        commands: unsafe { &mut *list },
        layers: raster::composition::new(),
        count: 0,
    };
    active.store(&raw mut session, Ordering::Release);
    // SAFETY: The pinned assembler emits i32 @__ny_entry(). The aligned
    // private region and transport both outlive this synchronous entry.
    // No Rust reference to either is used during it.
    let status = unsafe {
        nyrt_heap_init(region.0.as_mut_ptr(), region.0.len() as u64);
        __ny_entry()
    };
    active.store(ptr::null_mut(), Ordering::Release);
    if status == 0 {
        let _ = session.bridge.exit();
    }
    withdraw()
}

fn with_transport(call: impl FnOnce(&mut transport) -> i64) -> i64 {
    let owner = active.swap(ptr::null_mut(), Ordering::Acquire);
    // SAFETY: Only the entry above publishes a live transport. Removing the
    // pointer before borrowing also makes nested callbacks fail closed.
    let Some(session) = (unsafe { owner.as_mut() }) else {
        withdraw()
    };
    let result = call(session);
    active.store(owner, Ordering::Release);
    result
}

fn push(op: primitive) -> i64 {
    with_transport(|session| {
        let Some(slot) = session.commands.get_mut(session.count) else {
            withdraw()
        };
        *slot = op;
        session.count += 1;
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_advance(ascii: i64, size: i64) -> i64 {
    raster::advance(ascii, size)
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_radial(
    x: i64,
    y: i64,
    rx: i64,
    ry: i64,
    colour: i64,
    alpha: i64,
) -> i64 {
    push(primitive::gradient(x, y, rx, ry, colour, alpha))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_vignette(
    colour: i64,
    opacity: i64,
    start: i64,
) -> i64 {
    push(primitive::edge_wash(colour, opacity, start))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_display_word(index: i64) -> i64 {
    with_transport(|session| {
        // PCI occupies six low halves. The first four high halves carry
        // the optional DDC timing. Widen each dword without sign extension.
        match index {
            0..=5 => i64::from(session.display_words[index as usize] as u32),
            6..=9 => (session.display_words[index as usize - 6] >> 32) as i64,
            _ => 0,
        }
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_layer(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    opacity: i64,
) -> i64 {
    with_transport(|session| {
        if !session.layers.begin(session.count, x, y, w, h, opacity) {
            withdraw();
        }
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_rect(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    colour: i64,
) -> i64 {
    push(primitive::rectangle(x, y, w, h, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_round(
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    radius: i64,
    colour: i64,
) -> i64 {
    push(primitive::rounded(x, y, w, h, radius, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_line(
    x: i64,
    y: i64,
    x2: i64,
    y2: i64,
    colour: i64,
) -> i64 {
    push(primitive::stroke(x, y, x2, y2, colour))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_glyph(
    x: i64,
    y: i64,
    scale: i64,
    colour: i64,
    ascii: i64,
) -> i64 {
    push(primitive::character(x, y, scale, colour, ascii))
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_blur() -> i64 {
    with_transport(|session| {
        if !session.layers.blur_before_next_group() {
            withdraw();
        }
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_present() -> i64 {
    with_transport(|session| {
        session
            .layers
            .rows(&session.commands[..session.count], |row, pixels| {
                if session.bridge.row(row as u32, pixels).is_err() {
                    withdraw();
                }
            });
        // The last checked reply acknowledges the full frame and readback.
        session.count = 0;
        session.layers = raster::composition::new();
        0
    })
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_byte(text: *const u8, index: i64) -> i64 {
    let start = (&raw const anomalous_workspace_service_image_start).addr();
    let end = (&raw const anomalous_workspace_service_image_payload_end).addr();
    if !(0..96).contains(&index) || text.addr() < start || text.addr() >= end {
        return 0;
    }
    let mut result = 0;
    for offset in 0..(end - text.addr()).min(97) {
        // SAFETY: Each byte is in the immutable, fully backed image, including
        // the terminator. No heap object or mailbox is accepted.
        let value = unsafe { text.wrapping_add(offset).read_volatile() };
        if value == 0 {
            return result;
        }
        if offset == index as usize {
            result = i64::from(value);
        }
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vessel_workspace_input(wakes: i64) -> i64 {
    if !(0..=16).contains(&wakes) {
        withdraw();
    }
    with_transport(|session| session.input(wakes).unwrap_or_else(|_| withdraw()))
}

impl transport {
    fn input(&mut self, wakes: i64) -> Result<i64, ()> {
        let mut remaining = wakes;
        loop {
            let input = match self.pending.take() {
                Some(next) => next,
                None => match self.bridge.input()? {
                    Some(event) => event,
                    None => {
                        // Recheck input even after the final yield. Zero
                        // keeps the blocking input-only path. Each wake
                        // is an interrupt opportunity, not a clock.
                        if wakes != 0 {
                            if remaining == 0 {
                                return Ok(-2);
                            }
                            remaining -= 1;
                        }
                        self.bridge.idle()?;
                        continue;
                    }
                },
            };
            if input.is_pointer() || input.is_pointer_loss() {
                let steady = self.pointer.steady(&input);
                self.pointer.consume(&input)?;
                if input.is_pointer_loss() {
                    return Ok(-1);
                }
                // Coalesce at most sixteen ready motions, clamping each delta.
                // Never consume a key, loss record or button edge as motion.
                if steady {
                    for _ in 1..16 {
                        let Some(next) = self.bridge.input()? else {
                            break;
                        };
                        if !self.pointer.steady(&next) {
                            self.pending = Some(next);
                            break;
                        }
                        self.pointer.consume(&next)?;
                    }
                }
                return Ok(self.pointer.encoded());
            }
            let key = self.keyboard.consume(&input).map_err(|_| ())?;
            if input.is_loss() {
                self.pointer.await_release = self.pointer.buttons != 0;
                return Ok(-1);
            }
            if let Some((code, extended)) = key {
                return Ok(i64::from(code)
                    + 128 * i64::from(extended)
                    + 256 * i64::from(self.keyboard.shift())
                    + 512 * i64::from(self.keyboard.control())
                    + 1024 * i64::from(self.keyboard.alt()));
            }
        }
    }
}

struct pointer {
    generation: Option<u32>,
    sequence: Option<u64>,
    x: i64,
    y: i64,
    buttons: u8,
    await_release: bool,
}

impl pointer {
    fn new() -> Self {
        Self {
            generation: None,
            sequence: None,
            x: 512,
            y: 384,
            buttons: 0,
            await_release: true,
        }
    }

    fn steady(&self, event: &rite_physical_input_v1) -> bool {
        event.is_pointer()
            && self.sequence.is_some()
            && self.generation == Some(event.source_generation())
            && self.buttons == event.buttons()
    }

    fn consume(&mut self, event: &rite_physical_input_v1) -> Result<(), ()> {
        if self
            .generation
            .is_some_and(|old| old != event.source_generation())
            || self
                .sequence
                .is_some_and(|old| old.checked_add(1) != Some(event.sequence()))
            || (self.generation.is_some() && self.sequence.is_none() && event.sequence() != 0)
        {
            return Err(());
        }
        if event.is_pointer_loss() {
            self.generation = Some(event.new_generation());
            self.sequence = None;
            self.buttons = 0;
            self.await_release = true;
            return Ok(());
        }
        self.generation = Some(event.source_generation());
        self.sequence = Some(event.sequence());
        self.x = (self.x + i64::from(event.delta_x())).clamp(0, i64::from(frame_width) - 1);
        self.y = (self.y + i64::from(event.delta_y())).clamp(0, i64::from(frame_height) - 1);
        self.buttons = event.buttons();
        if self.buttons == 0 {
            self.await_release = false;
        }
        Ok(())
    }

    fn encoded(&self) -> i64 {
        let left = self.buttons & 1 != 0 && !self.await_release;
        1_000_000 + self.x + self.y * i64::from(frame_width) + 1_000_000 * i64::from(left)
    }
}
