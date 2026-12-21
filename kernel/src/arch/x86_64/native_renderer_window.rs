//! A single read-only conversation window in the opt-in renderer profile.
//! The controller owns this projection on the bootstrap root. Neither the
//! framebuffer nor its pixels, decoded text or input are mapped into a task.

#[cfg(not(test))]
use super::{fail, interrupts};
#[cfg(not(test))]
use crate::boot_omen::framebuffer_info;
use crate::console::glyph;
use crate::display::{
    framebuffer_presenter, rgb8_frame_height as height, rgb8_frame_width as width,
};
use anomalous_native_runtime::conversation_update::view;

type rgb = [u8; 3];
const background: rgb = [20, 20, 20];
const panel: rgb = [26, 26, 26];
const raised: rgb = [38, 38, 38];
const border: rgb = [54, 53, 52];
const ink: rgb = [236, 233, 229];
const secondary: rgb = [170, 166, 161];
const accent: rgb = [242, 102, 26];
const teal: rgb = [51, 183, 166];
const visible_chats: usize = 11;
const visible_lines: usize = 21;
const columns: usize = 54;

pub(super) struct window<'a> {
    aperture: framebuffer_presenter,
    #[cfg(test)]
    pixels: &'a mut [rgb],
    view: view::reader<'a>,
    scroll: usize,
    end: usize,
    input_lost: bool,
}

#[cfg(not(test))]
pub(super) type presenter = window<'static>;

#[cfg(not(test))]
impl presenter {
    /// # Safety
    /// Called once by the sole BSP after withdrawing the complete validated
    /// aperture. No other software writer may own the aperture or this BSS.
    pub(super) unsafe fn new(info: framebuffer_info) -> Self {
        static mut scene: view::storage = view::storage::empty;
        // SAFETY: The bootstrap controller owns the unique withdrawn aperture.
        let aperture = unsafe { framebuffer_presenter::try_new(info) }
            .unwrap_or_else(|_| fail("conversation_window_aperture"));
        if aperture.width() != width || aperture.height() != height {
            fail("conversation_window_geometry");
        }
        // SAFETY: The sole BSP initializes the reserved supervisor-only
        // storage once. No other caller or user root can access the reader.
        let storage = &raw mut scene;
        let view = unsafe { (&mut *storage).reader() };
        Self {
            aperture,
            view,
            scroll: 0,
            end: 0,
            input_lost: false,
        }
    }

    pub(super) fn poll(&mut self) {
        use crate::input::{key_state, physical_input_delivery};
        if self.input_lost {
            return;
        }
        match interrupts::poll_renderer_keyboard() {
            Some(physical_input_delivery::transition(record)) => {
                let key = *record.payload();
                if key.key().is_extended() && key.state() == key_state::pressed {
                    self.navigate(key.key().make_code());
                }
            }
            Some(physical_input_delivery::loss(_)) => {
                // IRQ1 remains masked. A discontinuity ends keyboard browsing
                // for this boot instead of interpreting a partial sequence.
                self.input_lost = true;
                self.paint(false);
            }
            None => {}
        }
    }
}

impl window<'_> {
    /// Build the projection before publication. Unrepresentable data must
    /// neither terminate the session nor replace a readable disk snapshot.
    pub(super) fn prepare(&mut self, body: &[u8]) -> bool {
        if self.view.load(body).is_err() {
            self.clear();
            return false;
        }
        self.scroll = 0;
        true
    }

    pub(super) fn present(&mut self) {
        self.paint(false);
    }

    pub(super) fn clear(&mut self) {
        self.view.clear();
        self.scroll = 0;
        self.end = 0;
        self.paint(true);
    }

    fn navigate(&mut self, code: u8) {
        let selection = self.view.selection();
        let page = visible_lines - 2;
        let offset = match code {
            0x48 | 0x50 => {
                let row = selection.map_or(0, |i| {
                    if code == 0x48 {
                        i.saturating_sub(1)
                    } else {
                        i + 1
                    }
                });
                if !self.view.select(row) {
                    return;
                }
                0
            }
            0x49 => self.scroll.saturating_sub(page),
            0x51 => (self.scroll + page).min(self.end),
            0x47 => 0,
            0x4f => self.end,
            _ => return,
        };
        if offset != self.scroll || selection != self.view.selection() {
            self.scroll = offset;
            self.paint(false);
        }
    }

    fn paint(&mut self, clear: bool) {
        let render = |pixels: &mut [rgb]| {
            if clear {
                pixels.fill([0; 3]);
            } else {
                let mut frame = canvas(pixels);
                frame.shell(&self.view, self.input_lost);
                self.end = frame.transcript(&self.view, self.scroll);
            }
            // Check the entire RGB8 frame before the first aperture write.
            // Readback verifies the packed-pixel conversion, not scanout.
            self.aperture
                .prepare_rgb8_region(0, 0, width, height, pixels.as_flattened())
                .is_ok_and(|patch| patch.commit_and_verify())
        };
        #[cfg(not(test))]
        let verified = with_frame(render);
        #[cfg(test)]
        let verified = {
            let mut paint = render;
            paint(self.pixels)
        };
        if !verified {
            fail("conversation_window_readback");
        }
    }
}

// The kernel and its writable BSS must fit in the first resident MiB.
// Borrow one private frame only on the restored bootstrap root. No allocator
// borrow or display lease survives a repaint, even if verification fails.
#[cfg(not(test))]
fn with_frame(render: impl FnOnce(&mut [rgb]) -> bool) -> bool {
    use crate::memory::{
        self,
        physical::{frame_purpose, frame_size},
    };
    const bytes: usize = width * height * size_of::<rgb>();
    const pages: usize = bytes / frame_size as usize;
    const _: () = assert!(bytes.is_multiple_of(frame_size as usize));
    memory::with_frame_allocator(|allocator| {
        let before = allocator.accounting();
        // SAFETY: The allocator grants the callback one exclusive extent
        // under the bootstrap identity map, with no live task or other owner.
        let mut lease = unsafe {
            allocator.allocate_with(pages, 1, frame_purpose::data, |range| {
                memory::clear_and_verify(range)
            })
        }
        .unwrap_or_else(|_| fail("conversation_window_allocate"));
        let range = lease
            .range()
            .filter(|r| r.length == bytes as u64)
            .unwrap_or_else(|| fail("conversation_window_extent"));
        // SAFETY: The lease exclusively owns exactly width * height RGBs.
        // The borrow cannot escape the callback or outlive the lease.
        let verified = render(unsafe {
            core::slice::from_raw_parts_mut(range.base as *mut rgb, width * height)
        });
        // SAFETY: Rendering and readback are complete. No user mapping or
        // other reference exists. Clear and verify the entire extent.
        unsafe { allocator.release_with(&mut lease, |range| memory::clear_and_verify(range)) }
            .unwrap_or_else(|_| fail("conversation_window_release"));
        verified && allocator.accounting() == before
    })
    .unwrap_or_else(|_| fail("conversation_window_allocator"))
}

struct canvas<'a>(&'a mut [rgb]);

impl canvas<'_> {
    #[inline(never)]
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, color: rgb) {
        for row in self.0.chunks_exact_mut(width).skip(y).take(h) {
            row[x..x + w].fill(color);
        }
    }

    // All geometry is fixed. Each printable scalar occupies a single cell.
    // Unsupported scalars receive a visible fallback, never an empty glyph.
    #[inline(never)]
    fn text(&mut self, x: usize, y: usize, max: usize, value: &str, color: rgb) {
        let mut chars = value.chars();
        for col in 0..max {
            let Some(mut ch) = chars.next() else { break };
            if col + 1 == max && !chars.as_str().is_empty() {
                ch = '>';
            }
            if ch.is_whitespace() {
                continue;
            }
            let rows = glyph(if ch.is_ascii_graphic() { ch } else { '?' });
            for (row, bits) in rows.into_iter().enumerate() {
                for i in 0..5 {
                    if bits & (16 >> i) != 0 {
                        let pos = (y + 2 * row) * width + x + 12 * col + 2 * i;
                        self.0[pos..pos + 2].fill(color);
                        self.0[pos + width..pos + width + 2].fill(color);
                    }
                }
            }
        }
    }

    fn shell(&mut self, view: &view::reader<'_>, input_lost: bool) {
        self.0.fill(background);
        self.fill(12, 12, 1000, 744, border);
        self.fill(13, 13, 998, 742, background);
        self.fill(13, 13, 262, 742, panel);
        self.fill(275, 13, 1, 742, border);
        self.fill(13, 74, 998, 1, border);
        // An orbital mark and the Antimatter dark palette.
        for (row, bits) in [
            0x18cu16, 0x252, 0x222, 0x114, 0x0a8, 0x054, 0x0a8, 0x114, 0x222, 0x252, 0x18c,
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..10 {
                if bits & (1 << i) != 0 {
                    self.fill(34 + 2 * i, 32 + 2 * row, 2, 2, accent);
                }
            }
        }
        self.text(70, 36, 14, "Antimatter", ink);
        self.text(36, 104, 14, "Chats", secondary);
        let selected = view.selection();
        let first = selected.unwrap_or(0).saturating_sub(visible_chats - 1);
        for (row, title) in view.titles().enumerate().skip(first).take(visible_chats) {
            let y = 138 + (row - first) * 44;
            let active = Some(row) == selected;
            if active {
                self.fill(23, y, 242, 39, raised);
                self.fill(23, y, 4, 39, accent);
                self.text(306, 36, 42, title, ink);
            }
            self.text(38, y + 12, 18, title, if active { ink } else { secondary });
        }
        if selected.is_none() {
            self.text(306, 36, 42, "Conversations", ink);
            let hint = if view.titles().next().is_some() {
                "Choose a chat with Up or Down"
            } else {
                "No conversations yet"
            };
            self.text(306, 108, columns, hint, secondary);
        }
        self.fill(850, 40, 7, 7, teal);
        self.text(870, 36, 10, "Read only", secondary);
        self.fill(305, 596, 670, 99, border);
        self.fill(306, 597, 668, 97, panel);
        self.text(322, 612, 18, "Saved draft", secondary);
        let mut lines = wrap(view.draft().unwrap_or("No draft"), 52);
        self.text(322, 642, 52, lines.next().unwrap_or(""), ink);
        if let Some(line) = lines.next() {
            self.text(322, 664, 52, line, ink);
            if lines.next().is_some() {
                self.text(953, 664, 1, ">", accent);
            }
        }
        self.fill(13, 710, 998, 1, border);
        self.text(36, 729, 18, "Anomalous", teal);
        if input_lost {
            self.text(306, 729, 52, "Keyboard unavailable", secondary);
        } else {
            self.text(
                306,
                729,
                52,
                "Up/Down  Chats     PgUp/PgDn  Messages",
                secondary,
            );
        }
        self.text(36, 635, 16, "Revision", secondary);
        self.text(36, 663, 18, view.revision(), ink);
    }

    fn transcript(&mut self, view: &view::reader<'_>, scroll: usize) -> usize {
        let mut row = 0usize;
        let y = |index: usize| {
            (scroll..scroll + visible_lines)
                .contains(&index)
                .then(|| 99 + (index - scroll) * 23)
        };
        for (role, content) in view.messages() {
            if let Some(top) = y(row) {
                let color = if role == "You" { teal } else { accent };
                self.text(306, top, columns, role, color);
            }
            row += 1;
            for line in wrap(content, columns) {
                if let Some(top) = y(row) {
                    self.text(306, top, columns, line, ink);
                }
                row += 1;
            }
            row += 1;
        }
        if row == 0 && view.selection().is_some() {
            self.text(306, 108, columns, "No messages yet", secondary);
        }
        let end = row.saturating_sub(visible_lines + 1);
        if end > 0 {
            let thumb = (470 * visible_lines / (visible_lines + end)).max(12);
            self.fill(989, 99, 4, 470, border);
            self.fill(989, 99 + (470 - thumb) * scroll / end, 4, thumb, secondary);
        }
        end
    }
}

/// Borrow one line at a time. Break long words at scalar boundaries and honor
/// explicit line breaks, including blank lines. No per-line heap or stack copy.
fn wrap(mut source: &str, cells: usize) -> impl Iterator<Item = &str> {
    core::iter::from_fn(move || {
        if source.is_empty() {
            return None;
        }
        let mut space = None;
        for (col, (byte, ch)) in source.char_indices().enumerate() {
            if ch == '\n' || col == cells {
                let split = if ch == '\n' || ch == ' ' {
                    byte
                } else {
                    space.unwrap_or(byte)
                };
                let (line, tail) = source.split_at(split);
                source = tail.strip_prefix([' ', '\n']).unwrap_or(tail);
                return Some(line);
            }
            if ch == ' ' && col != 0 {
                space = Some(byte);
            }
        }
        Some(core::mem::take(&mut source))
    })
}

#[cfg(test)]
fn fail(reason: &str) -> ! {
    panic!("{reason}")
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::boot_omen::{color_channel, framebuffer_info};
    use std::{format, vec};

    #[test]
    fn line_wrap_preserves_boundaries_and_blank_lines() {
        assert!(wrap("word two\n\nabcδεζ", 4).eq(["word", "two", "", "abcδ", "εζ"]));
        assert!(wrap("word\nnext", 4).eq(["word", "next"]));
        assert!(wrap("", 4).next().is_none());
    }

    #[test]
    fn complete_frames_show_local_selection_scroll_and_clear() {
        let pitch = width * 4 + 16;
        let mut output = vec![0xa5u8; pitch * height];
        let channel = |position| color_channel { position, size: 8 };
        let info = framebuffer_info {
            address: output.as_mut_ptr() as u64,
            pitch,
            width,
            height,
            bits_per_pixel: 32,
            red: channel(16),
            green: channel(8),
            blue: channel(0),
        };
        let mut storage = view::storage::empty;
        let mut pixels = vec![[0; 3]; width * height];
        // SAFETY: Only the presenter touches the uniquely owned test buffer
        // until the window is dropped, and its pitch and extent are exact.
        let aperture = unsafe { framebuffer_presenter::try_new(info) }.unwrap();
        let mut window = window {
            aperture,
            pixels: &mut pixels,
            view: storage.reader(),
            scroll: 0,
            end: 0,
            input_lost: false,
        };
        let reply = format!(
            r#"{{"ok":true,"result":{{"activeThreadId":"x","drafts":{{"y":{{"text":"draft"}}}},"pinned":[],"revision":1,"threads":[{{"id":"x","title":"One","createdAt":1,"messages":[]}},{{"id":"y","title":"Two","createdAt":2,"messages":[{{"role":"user","content":"{}end"}}]}}],"version":1}}}}"#,
            "line\\n".repeat(25)
        );
        assert!(!window.prepare(br#"{"ok":true,"result":{"version":1,"threads":[{}]}}"#));
        assert!(window.prepare(reply.as_bytes()));
        window.present();
        let first = window.pixels.to_vec();
        assert_eq!(first[138 * width + 23], accent);
        window.navigate(0x50);
        assert_eq!(window.view.selection(), Some(1));
        assert_eq!(window.pixels[182 * width + 23], accent);
        assert_ne!(window.pixels, first);
        assert!(window.end > 0);
        let top = window.pixels.to_vec();
        window.navigate(0x51);
        assert_ne!(window.pixels, top);
        window.navigate(0x47);
        assert_eq!(window.pixels, top);
        window.navigate(0x48);
        assert_eq!(window.pixels, first);
        window.clear();
        assert!(window.pixels.iter().all(|pixel| *pixel == [0; 3]));
        assert_eq!(window.view.selection(), None);
        for row in output.chunks_exact(pitch) {
            assert!(row[..width * 4].iter().all(|byte| *byte == 0));
            assert!(row[width * 4..].iter().all(|byte| *byte == 0xa5));
        }
    }
}
