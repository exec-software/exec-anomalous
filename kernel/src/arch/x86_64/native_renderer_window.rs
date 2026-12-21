//! Conversation window with a read-only default. An explicit v5 request
//! waits for a local keyboard update or history selection.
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
use anomalous_native_runtime::renderer_bridge;

#[path = "native_renderer_draft.rs"]
mod draft;
use crate::input::{bootstrap_keymap, key_state, physical_key_transition};
use draft::{action, editor, mode};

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
const field_x: usize = 305;
const field_y: usize = 596;
const field_width: usize = 670;
const field_height: usize = 99;

// Count only the durable JSON document inside the checked success envelope.
const envelope_bytes: usize = br#"{"ok":true,"result":}"#.len();
const page_capacity: usize = renderer_bridge::maximum_baseline_body_bytes - envelope_bytes;

#[derive(Default)]
struct history {
    enabled: bool,
    page: usize,
    used: usize,
    requested: Option<usize>,
    held: [bool; 3],
    threads: bool,
}

pub(super) struct window<'a> {
    aperture: framebuffer_presenter,
    #[cfg(test)]
    pixels: &'a mut [rgb],
    view: view::reader<'a>,
    verification: &'a mut view::storage,
    scroll: usize,
    end: usize,
    input_lost: bool,
    editor: editor,
    keys: bootstrap_keymap,
    n_down: bool,
    history: history,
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
        static mut candidate: view::storage = view::storage::empty;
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
        let verification = &raw mut candidate;
        Self {
            aperture,
            view,
            // SAFETY: The same sole BSP controller owns this disjoint scratch
            // throughout the session. It is cleared after every verification.
            verification: unsafe { &mut *verification },
            scroll: 0,
            end: 0,
            input_lost: !interrupts::renderer_keyboard_configured(),
            editor: editor::new(),
            keys: bootstrap_keymap::new(),
            n_down: false,
            history: history::default(),
        }
    }

    pub(super) fn keyboard_unavailable(&self) -> bool {
        self.input_lost
    }

    pub(super) fn poll(&mut self) {
        self.poll_key(false);
    }

    fn poll_key(&mut self, armed: bool) -> bool {
        use crate::input::physical_input_delivery;
        if self.input_lost {
            return false;
        }
        match interrupts::poll_renderer_keyboard() {
            Some(physical_input_delivery::transition(record)) => self.key(*record.payload(), armed),
            Some(physical_input_delivery::loss(_)) => {
                self.keys.reset_after_loss();
                self.after_input_loss(interrupts::rearm_renderer_keyboard());
                false
            }
            None => false,
        }
    }

    /// The bridge supplies a fresh correlation ID and an empty body. Only
    /// physical input during this wait can turn it into a proposal.
    pub(super) fn wait_for_draft(&mut self, output: &mut [u8], method: u32) -> Option<usize> {
        if !self.arm(method) {
            return None;
        }
        while !self.input_lost {
            if self.poll_key(true) {
                return self.proposal(output);
            }
            core::hint::spin_loop();
        }
        None
    }
}

impl window<'_> {
    fn arm(&mut self, method: u32) -> bool {
        let threads = method == renderer_bridge::thread_chat;
        let paging = threads || method == renderer_bridge::history_chat;
        let managing = paging || method == renderer_bridge::manage_chat;
        if self.input_lost || (!managing && self.view.titles().next().is_none()) {
            return false;
        }
        let chat = method != renderer_bridge::edit_draft;
        let streaming = managing || method == renderer_bridge::compose_stream;
        let inference = streaming || method == renderer_bridge::compose_turn;
        if inference && self.editor.mode == mode::reader {
            // A bounded session can reopen immediately after a long answer.
            self.scroll = self.end;
        }
        let switched = self.editor.chat != chat
            || self.editor.inference != inference
            || self.editor.streaming != streaming
            || self.editor.managing != managing
            || self.history.enabled != paging
            || self.history.threads != threads;
        self.history.threads = threads;
        self.history.enabled = paging;
        self.editor.managing = managing;
        self.editor.streaming = streaming;
        self.editor.inference = inference;
        self.editor.chat = chat;
        // A correction is bound to its operation. Never expose a refused
        // title as a draft or let an older request perform a rename.
        let retain = match self.editor.mode {
            mode::saved | mode::answered | mode::cancelled | mode::no_reply => true,
            mode::posted => !paging,
            mode::retry | mode::interrupted => !self.editor.renaming || managing,
            mode::refused => managing,
            mode::ready | mode::page_failed => paging,
            mode::continuation_failed => threads,
            _ => false,
        };
        if !retain {
            self.editor.reset(mode::ready);
            self.paint(false);
        } else if switched {
            self.editor.draft_only = chat && !self.view.can_post();
            self.paint(false);
        }
        true
    }

    pub(super) fn page(&self) -> usize {
        self.history.page
    }

    pub(super) fn page_request(&self) -> Option<usize> {
        self.history.requested
    }

    pub(super) fn continuing(&self) -> bool {
        self.editor.mode == mode::continuing
    }

    pub(super) fn can_visit(&mut self, body: &[u8]) -> bool {
        let mut candidate = self.verification.reader();
        let ok = candidate.load(body).is_ok();
        candidate.clear();
        ok
    }

    pub(super) fn continuation(&mut self, target: usize, output: &mut [u8]) -> Option<usize> {
        let length = self
            .view
            .continuation_patch(self.page(), target, output)
            .ok()?;
        self.history.requested = Some(target);
        Some(length)
    }

    /// Complete a synchronous page load. Only a verified reader projection
    /// can advance the visible page. A refused load retains the old view.
    pub(super) fn finish_page(&mut self, success: bool, saved: bool) {
        let Some(page) = self.history.requested.take() else {
            return;
        };
        if success && self.editor.mode == mode::reader {
            self.history.page = page;
            self.editor
                .reset(if saved { mode::saved } else { mode::ready });
            self.scroll = self.transcript_tail();
        } else {
            self.editor.reset(mode::page_failed);
        }
        self.paint(false);
    }

    fn proposal(&self, output: &mut [u8]) -> Option<usize> {
        match self.editor.mode {
            mode::creating => self.view.create_patch(output),
            mode::saving if self.editor.renaming => {
                self.view.rename_patch(self.editor.text(), output)
            }
            mode::saving => self.view.draft_patch(self.editor.text(), output),
            mode::posting => self.view.message_patch(self.editor.text(), output),
            _ => return None,
        }
        .ok()
    }

    fn after_input_loss(&mut self, rearmed: bool) {
        self.input_lost = !rearmed;
        if self.editor.streaming && self.waiting() {
            self.editor.reset(mode::stopping);
            return;
        }
        // An incomplete keystroke must never become a successful save.
        // Preserve the visible text, caret and any stricter overflow guard.
        if matches!(self.editor.mode, mode::editing | mode::retry) {
            self.editor.mode = mode::interrupted;
        }
        self.paint(false);
    }

    fn key(&mut self, edge: physical_key_transition, armed: bool) -> bool {
        let mapped = self.keys.map(edge);
        let pressed = edge.state() == key_state::pressed;
        let extended = edge.key().is_extended();
        let code = edge.key().make_code();
        // Typematic repeats may span many requests. Require a fresh N edge,
        // even when the original press arrived during an unarmed interval.
        let new_chat = !extended
            && code == 0x31
            && !core::mem::replace(&mut self.n_down, pressed)
            && self.keys.control_only();
        // Track both edges even when typing, streaming or disarmed. A
        // typematic repeat across a load must never skip a history page.
        let page_key = !extended
            && matches!(code, 0x41..=0x43)
            && !core::mem::replace(&mut self.history.held[usize::from(code - 0x41)], pressed);
        if self.input_lost || !pressed || self.history.requested.is_some() {
            return false;
        }
        if page_key && armed && self.history.enabled && self.editor.mode.chat_idle() {
            if code == 0x43 {
                if !self.history.threads {
                    return false;
                }
                self.editor.reset(mode::continuing);
                self.paint(false);
                return true;
            }
            let page = self.page();
            self.history.requested = if code == 0x41 {
                page.checked_sub(1)
            } else {
                (page + 1 < renderer_bridge::history_pages).then_some(page + 1)
            };
            return self.history.requested.is_some();
        }
        if self.editor.mode == mode::waiting && self.editor.streaming && !extended && code == 0x01 {
            // The polled UART may already be receiving the next record.
            // Scrub here and repaint only after the controller drains it.
            self.editor.reset(mode::stopping);
        }
        // Never change the local target while an unacknowledged edit is
        // on screen, even between the previous reply and the next request.
        if matches!(
            self.editor.mode,
            mode::exhausted | mode::waiting | mode::stopping | mode::replying
        ) || (!armed && self.editor.mode.typing())
        {
            return false;
        }
        if self.editor.mode.typing() {
            let retrying = matches!(self.editor.mode, mode::retry | mode::interrupted);
            // Ctrl+Enter can post even a previously saved, unchanged draft.
            // A held key cannot post twice: only an active editor can submit.
            if self.editor.chat
                && !self.editor.renaming
                && !extended
                && code == 0x1c
                && self.keys.control_only()
            {
                if self.editor.mode != mode::editing
                    || self.editor.draft_only
                    || self.editor.text().trim_matches(' ').is_empty()
                {
                    return false;
                }
                self.editor.mode = mode::posting;
                self.paint(false);
                return true;
            }
            let select_all = code == 0x1e && self.keys.control_only();
            match self.editor.press(extended, code, select_all, mapped) {
                action::ignore => return false,
                action::changed => {
                    if self.editor.mode == mode::editing && retrying {
                        self.paint(false);
                    } else {
                        self.paint_editor();
                    }
                    return false;
                }
                action::submit if self.editor.renaming => {
                    let title = self.editor.text().trim_matches(' ');
                    if title.is_empty() {
                        return false;
                    }
                    if self.view.selected_title() != Some(title) {
                        self.editor.mode = mode::saving;
                        self.paint(false);
                        return true;
                    }
                    self.editor.reset(mode::ready);
                }
                action::submit if self.view.editable_draft() != Ok(self.editor.text()) => {
                    self.editor.mode = mode::saving;
                    self.paint(false);
                    return true;
                }
                action::cancel | action::submit => self.editor.reset(mode::ready),
            }
            self.paint(false);
        } else if armed && self.editor.managing && new_chat {
            self.editor.reset(mode::creating);
            self.paint(false);
            return true;
        } else if armed
            && !extended
            && self.editor.managing
            && code == 0x3d
            && let Some(title) = self.view.selected_title()
        {
            self.editor.start(Some(title), true);
            self.paint(false);
        } else if armed
            && !extended
            && code == 0x3c
            && (!self.history.enabled || self.view.selection().is_some())
        {
            self.editor.start(self.view.editable_draft().ok(), false);
            self.editor.draft_only = self.editor.chat && !self.view.can_post();
            self.paint(false);
        } else if extended {
            self.navigate(code);
        }
        false
    }

    /// Only drafts can leave the persistent selection on a different row.
    fn load(&mut self, body: &[u8]) -> bool {
        if matches!(
            self.editor.mode,
            mode::posting | mode::replying | mode::creating
        ) || (self.editor.mode == mode::saving && self.editor.renaming)
        {
            // The verified reply selected the updated conversation.
            return self.view.load(body).is_ok();
        }
        if self.editor.mode != mode::saving {
            self.editor.reset(mode::reader);
            return self.view.load(body).is_ok();
        }
        let Some(row) = self.view.selection() else {
            return false;
        };
        let Some(id) = self.view.selected_id() else {
            return false;
        };
        let mut selected = [0; 256];
        let Some(selected) = selected.get_mut(..id.len()) else {
            return false;
        };
        selected.copy_from_slice(id.as_bytes());
        let accepted = self.view.load(body).is_ok() && {
            self.view.select(row);
            self.view.selection() == Some(row)
                && self.view.selected_id().map(str::as_bytes) == Some(&*selected)
                && self.view.editable_draft() == Ok(self.editor.text())
        };
        selected.fill(0);
        core::hint::black_box(selected);
        accepted
    }

    pub(super) fn edit_refused(&mut self, retry_available: bool) {
        if self.continuing() {
            self.history.requested = None;
            self.editor.reset(mode::continuation_failed);
        } else if matches!(self.editor.mode, mode::saving | mode::posting) {
            // No candidate replaced the view. Keep the user's local text for
            // correction without retrying it or forwarding it to the host.
            self.editor.mode = if retry_available {
                mode::retry
            } else {
                mode::exhausted
            };
        } else {
            // Creation has no local text to correct. Other failures can
            // leave no trusted projection to bind a correction to.
            self.editor.reset(mode::refused);
        }
        self.paint(false);
    }

    pub(super) fn waiting(&self) -> bool {
        matches!(self.editor.mode, mode::waiting | mode::stopping)
    }

    pub(super) fn stream_cancelled(&self) -> bool {
        self.editor.mode == mode::stopping
    }

    pub(super) fn preview_chunk(&mut self, chunk: &str) -> bool {
        if !self.editor.append_preview(chunk) {
            return false;
        }
        self.scroll = self.transcript_tail();
        self.paint(false);
        true
    }

    pub(super) fn finish_stream(&mut self, output: &mut [u8]) -> Option<usize> {
        // Promote only the exact prefix already shown. The reader still has
        // to verify this complete append before the controller can publish.
        let length = self
            .view
            .assistant_patch(self.editor.preview()?, output)
            .ok()?;
        self.editor.mode = mode::replying;
        Some(length)
    }

    pub(super) fn assistant_proposal(&mut self, length: usize, output: &mut [u8]) -> Option<usize> {
        if !self.editor.stage_reply(output.get(..length)?) {
            return None;
        }
        self.view.assistant_patch(self.editor.text(), output).ok()
    }

    pub(super) fn reply_failed(&mut self) {
        if self.waiting() || self.editor.mode == mode::replying {
            self.editor.reset(if self.stream_cancelled() {
                mode::cancelled
            } else {
                mode::no_reply
            });
            self.scroll = self.transcript_tail();
            self.paint(false);
        }
    }

    /// Build the projection before publication. Unrepresentable data must
    /// neither terminate the session nor replace a readable disk snapshot.
    pub(super) fn prepare(&mut self, body: &[u8]) -> bool {
        if body.len() > renderer_bridge::maximum_baseline_body_bytes {
            return false;
        }
        let text = self.editor.text();
        let verified = match self.editor.mode {
            mode::continuing => self.history.requested.is_some_and(|target| {
                self.view
                    .verify_continuation(self.history.page, target, body, self.verification)
            }),
            _ if self.page_request().is_some() => {
                // The active reader clears itself on invalid input. Decode
                // the candidate separately before handing it identical bytes.
                self.can_visit(body)
            }
            mode::posting => self.view.verify_message(text, body, self.verification),
            mode::replying => self.view.verify_assistant(text, body, self.verification),
            mode::creating => self.view.verify_create(body, self.verification),
            mode::saving if self.editor.renaming => {
                self.view.verify_rename(text, body, self.verification)
            }
            _ => true,
        };
        if !verified {
            // A mismatched candidate must not replace the view or reach disk.
            return false;
        }
        if !self.load(body) {
            self.clear();
            return false;
        }
        self.history.used = body.len() - envelope_bytes;
        self.scroll = if matches!(self.editor.mode, mode::posting | mode::replying) {
            self.transcript_tail()
        } else if self.editor.renaming {
            self.scroll
        } else {
            0
        };
        true
    }

    fn transcript_tail(&self) -> usize {
        transcript_end(
            self.view
                .messages()
                .map(|(_, content)| content)
                .chain(self.editor.preview())
                .map(|content| 2 + wrap(content, columns).count())
                .sum(),
        )
    }

    pub(super) fn present(&mut self) {
        if matches!(self.editor.mode, mode::saving | mode::creating) {
            self.editor.reset(mode::saved);
        } else if self.editor.mode == mode::posting {
            self.editor.reset(if self.editor.inference {
                mode::waiting
            } else {
                mode::posted
            });
        } else if self.editor.mode == mode::replying {
            self.editor.reset(mode::answered);
        }
        self.paint(false);
    }

    pub(super) fn clear(&mut self) {
        self.editor.reset(mode::reader);
        self.view.clear();
        self.history = history::default();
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
            if self.editor.mode != mode::reader {
                self.editor.reset(mode::ready);
            }
            self.scroll = offset;
            self.paint(false);
        }
    }

    // Repaint just the draft box. A full-width strip here would also
    // overwrite part of the last visible chat in a long sidebar.
    fn paint_editor(&mut self) {
        let render = |pixels: &mut [rgb]| {
            canvas(pixels, field_width).field(&self.editor, 0, 0);
            self.aperture
                .prepare_rgb8_region(
                    field_x,
                    field_y,
                    field_width,
                    field_height,
                    pixels.as_flattened(),
                )
                .is_ok_and(|patch| patch.commit_and_verify())
        };
        #[cfg(not(test))]
        let verified = with_frame(field_width * field_height, render);
        #[cfg(test)]
        let verified = {
            extern crate std;
            let mut pixels = std::vec![[0; 3]; field_width * field_height];
            let mut paint = render;
            let valid = paint(&mut pixels);
            for (row, line) in pixels.chunks_exact(field_width).enumerate() {
                let start = (field_y + row) * width + field_x;
                self.pixels[start..start + field_width].copy_from_slice(line);
            }
            valid
        };
        if !verified {
            fail("conversation_window_readback");
        }
    }

    fn paint(&mut self, clear: bool) {
        let render = |pixels: &mut [rgb]| {
            if clear {
                pixels.fill([0; 3]);
            } else {
                let mut frame = canvas(pixels, width);
                frame.shell(&self.view, self.input_lost, &self.editor, &self.history);
                self.end = frame.transcript(&self.view, self.scroll, self.editor.preview());
            }
            // Check the entire RGB8 frame before the first aperture write.
            // Readback verifies the packed-pixel conversion, not scanout.
            self.aperture
                .prepare_rgb8_region(0, 0, width, height, pixels.as_flattened())
                .is_ok_and(|patch| patch.commit_and_verify())
        };
        #[cfg(not(test))]
        let verified = with_frame(width * height, render);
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
fn with_frame(pixel_count: usize, render: impl FnOnce(&mut [rgb]) -> bool) -> bool {
    use crate::memory::{
        self,
        physical::{frame_purpose, frame_size},
    };
    assert!((1..=width * height).contains(&pixel_count));
    let pages = (pixel_count * size_of::<rgb>()).div_ceil(frame_size as usize);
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
            .filter(|r| r.length == pages as u64 * frame_size)
            .unwrap_or_else(|| fail("conversation_window_extent"));
        // SAFETY: The checked lease exclusively covers all requested pixels.
        // The borrow cannot escape the callback or outlive the lease.
        let verified =
            render(unsafe { core::slice::from_raw_parts_mut(range.base as *mut rgb, pixel_count) });
        // SAFETY: Rendering and readback are complete. No user mapping or
        // other reference exists. Clear and verify the entire extent.
        unsafe { allocator.release_with(&mut lease, |range| memory::clear_and_verify(range)) }
            .unwrap_or_else(|_| fail("conversation_window_release"));
        verified && allocator.accounting() == before
    })
    .unwrap_or_else(|_| fail("conversation_window_allocator"))
}

struct canvas<'a>(&'a mut [rgb], usize);

impl canvas<'_> {
    #[inline(never)]
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, color: rgb) {
        for row in self.0.chunks_exact_mut(self.1).skip(y).take(h) {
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
                        let pos = (y + 2 * row) * self.1 + x + 12 * col + 2 * i;
                        self.0[pos..pos + 2].fill(color);
                        self.0[pos + self.1..pos + self.1 + 2].fill(color);
                    }
                }
            }
        }
    }

    fn field(&mut self, edit: &editor, x: usize, y: usize) {
        self.fill(x, y, field_width, field_height, accent);
        self.fill(x + 2, y + 2, field_width - 4, field_height - 4, raised);
        let label = match edit.mode {
            mode::full if edit.renaming => "Title full  -  delete text or cancel",
            mode::full => "Draft full  -  delete text or cancel",
            mode::retry | mode::exhausted if edit.renaming => "Unsaved title",
            mode::retry | mode::exhausted => "Unsaved draft",
            mode::interrupted => "Input interrupted  -  check your text",
            mode::saving if edit.renaming => "Saving title...",
            mode::saving => "Saving draft...",
            mode::posting => "Saving local message...",
            mode::editing if edit.renaming => "Rename chat  -  1 to 64 characters",
            mode::editing if edit.draft_only => "Draft only  -  files or extra draft data",
            mode::editing if edit.inference => "Message for Qwen3 on the local host",
            mode::editing if edit.chat && edit.text().trim_matches(' ').is_empty() => {
                "Type a message to post locally"
            }
            _ => "Editing draft",
        };
        self.text(x + 17, y + 16, 52, label, accent);
        let start = (edit.cursor / 52).saturating_sub(1) * 52;
        let text = edit.text();
        for line in 0..2 {
            let first = start + line * 52;
            let top = y + 46 + line * 22;
            let Some(rest) = text.get(first..) else { break };
            let part = &rest[..rest.len().min(52)];
            if edit.selected {
                self.fill(x + 15, top - 3, part.len() * 12, 20, teal);
            }
            self.text(
                x + 17,
                top,
                52,
                part,
                if edit.selected { background } else { ink },
            );
            if !edit.selected && (first..first + 52).contains(&edit.cursor) {
                self.fill(x + 15 + (edit.cursor - first) * 12, top - 2, 2, 18, accent);
            }
        }
    }

    fn shell(
        &mut self,
        view: &view::reader<'_>,
        input_lost: bool,
        edit: &editor,
        history: &history,
    ) {
        let paging = history.enabled && edit.mode != mode::reader;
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
        if edit.managing && !input_lost && edit.mode.chat_idle() {
            self.text(121, 104, 11, "Ctrl+N  New", accent);
        }
        let selected = view.selection();
        // Leave a line below the final row for the parent page.
        let rows = visible_chats - usize::from(paging && history.threads);
        let first = selected.unwrap_or(0).saturating_sub(rows - 1);
        for (row, title) in view.titles().enumerate().skip(first).take(rows) {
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
            } else if paging {
                "Empty page. Press Ctrl+N to start a chat."
            } else {
                "No conversations yet"
            };
            self.text(306, 108, columns, hint, secondary);
        }
        let (badge, color) = match edit.mode {
            mode::reader => ("Read only", secondary),
            mode::page_failed => ("Page error", accent),
            mode::continuing => ("Continuing", accent),
            mode::continuation_failed => ("Unchanged", accent),
            mode::ready | mode::unavailable if edit.inference => ("Qwen3", teal),
            mode::waiting if edit.preview().is_some() => ("Streaming", accent),
            mode::waiting | mode::replying => ("Thinking", accent),
            mode::stopping | mode::cancelled => ("Cancelled", accent),
            mode::answered => ("Answered", teal),
            mode::no_reply => ("No reply", accent),
            mode::ready | mode::unavailable if edit.chat => ("Local", teal),
            mode::ready | mode::unavailable => ("Drafts", teal),
            mode::posted => ("Posted", teal),
            mode::posting => ("Posting", accent),
            mode::saved => ("Saved", teal),
            mode::refused | mode::retry | mode::interrupted | mode::exhausted => {
                ("Not saved", accent)
            }
            mode::creating | mode::saving => ("Saving", accent),
            mode::full | mode::editing => ("Editing", accent),
        };
        self.fill(850, 40, 7, 7, if color == secondary { teal } else { color });
        self.text(870, 36, 10, badge, color);
        if edit.mode.typing() || matches!(edit.mode, mode::saving | mode::posting | mode::exhausted)
        {
            self.field(edit, field_x, field_y);
        } else {
            self.fill(305, 596, 670, 99, border);
            self.fill(306, 597, 668, 97, panel);
            let compose = edit.chat
                && edit.mode != mode::reader
                && view.draft().is_none()
                && selected.is_some();
            self.text(
                322,
                612,
                18,
                if compose && edit.inference {
                    "Qwen3 on host"
                } else if compose {
                    "Local message"
                } else {
                    "Saved draft"
                },
                secondary,
            );
            let hint = if edit.preview().is_some() {
                "Message saved. The reply is still a preview."
            } else if matches!(edit.mode, mode::waiting | mode::replying) {
                "Message saved. Waiting for a reply..."
            } else if matches!(edit.mode, mode::no_reply | mode::stopping | mode::cancelled) {
                "Your message is saved. Press F2 to compose."
            } else if compose {
                "Press F2 to compose."
            } else {
                "No draft"
            };
            let mut lines = wrap(view.draft().unwrap_or(hint), 52);
            self.text(322, 642, 52, lines.next().unwrap_or(""), ink);
            if let Some(line) = lines.next() {
                self.text(322, 664, 52, line, ink);
                if lines.next().is_some() {
                    self.text(953, 664, 1, ">", accent);
                }
            }
        }
        self.fill(13, 710, 998, 1, border);
        if paging && history.threads && selected.is_some() {
            self.text(
                36,
                729,
                18,
                "F9  Continue",
                if edit.mode.chat_idle() && !input_lost {
                    accent
                } else {
                    secondary
                },
            );
            if let Some(source) = view.continued_from(history.page) {
                let mut digits = [0; 11];
                self.text(36, 600, 10, "From page", teal);
                self.text(
                    156,
                    600,
                    5,
                    ratio(source + 1, renderer_bridge::history_pages, &mut digits),
                    ink,
                );
            }
        } else {
            self.text(36, 729, 18, "Anomalous", teal);
        }
        if input_lost {
            self.text(
                306,
                729,
                52,
                "Keyboard unavailable. Close QEMU to exit.",
                secondary,
            );
        } else {
            let hint = match edit.mode {
                mode::reader => "Up/Down  Chats     PgUp/PgDn  Messages",
                mode::page_failed => "Page unavailable. Current history unchanged.",
                mode::continuing => "Looking for an unused history page...",
                mode::continuation_failed => "Cannot continue. Check chat and free pages.",
                mode::unavailable => "Can't edit this draft. Up/Down  Choose chat",
                mode::editing if edit.renaming => {
                    "Enter  Save     Esc  Cancel     Ctrl+A  Select all"
                }
                mode::editing if edit.inference && !edit.draft_only => {
                    "Ctrl+Enter  Ask Qwen3    Enter  Save    Esc  Back"
                }
                mode::waiting if edit.streaming => "Esc  Stop reply and discard partial text",
                mode::waiting | mode::replying => "Waiting for the local model...",
                mode::stopping | mode::cancelled => "Reply cancelled. No partial answer saved.",
                mode::no_reply => "No reply saved. No automatic retry.",
                mode::ready | mode::saved | mode::answered if edit.managing => {
                    if selected.is_some() {
                        "F2 Compose  F3 Rename  Up/Down Chats  PgUp/PgDn Read"
                    } else {
                        "Ctrl+N  New chat    Up/Down  Choose chat"
                    }
                }
                mode::answered => "Reply saved    F2  Compose    PgUp/PgDn  Read",
                mode::editing if edit.chat && !edit.draft_only => {
                    "Ctrl+Enter  Post locally    Enter  Save    Esc  Back"
                }
                mode::posting => "Verifying the local message...",
                mode::posted => "Saved locally    F2  Compose    Up/Down  Chats",
                mode::ready | mode::saved if edit.chat => {
                    "F2  Compose    Up/Down  Chats    PgUp/PgDn  Read"
                }
                mode::editing | mode::full => "Enter  Save     Esc  Cancel     Ctrl+A  Select all",
                mode::creating => "Creating a new chat...",
                mode::saving => "Verifying the saved text...",
                mode::interrupted => "Edit to continue, or Esc to discard",
                mode::retry if edit.chat => "Update refused. Edit and retry, or Esc to cancel.",
                mode::retry => "Shorten the draft and retry, or Esc to discard",
                mode::exhausted if edit.renaming => "Session full. Close QEMU to discard title.",
                mode::exhausted => "Session full. Close QEMU to discard draft.",
                mode::refused if edit.managing => "Change refused. Ctrl+N  New    Up/Down  Chats",
                mode::refused => "Draft refused. Previous state preserved.",
                _ => "F2  Edit draft    Up/Down  Chats    PgUp/PgDn  Read",
            };
            self.text(306, 729, 52, hint, secondary);
        }
        if paging {
            let mut digits = [0u8; 11];
            self.text(36, 626, 8, "History", secondary);
            self.text(
                132,
                626,
                10,
                ratio(
                    history.page + 1,
                    renderer_bridge::history_pages,
                    &mut digits,
                ),
                ink,
            );
            let usage = ratio(history.used, page_capacity, &mut digits);
            self.text(36, 648, 11, usage, ink);
            self.text(48 + 12 * usage.len(), 648, 5, "bytes", secondary);
            let filled = (216 * history.used).div_ceil(page_capacity);
            self.fill(36, 669, 216, 4, border);
            self.fill(
                36,
                669,
                filled,
                4,
                if filled >= 194 { accent } else { teal },
            );
            self.text(
                36,
                684,
                18,
                "F7 Prev   F8 Next",
                if !edit.mode.chat_idle() || input_lost {
                    secondary
                } else {
                    accent
                },
            );
        } else {
            self.text(36, 635, 16, "Revision", secondary);
            self.text(36, 663, 18, view.revision(), ink);
        }
    }

    fn transcript(
        &mut self,
        view: &view::reader<'_>,
        scroll: usize,
        preview: Option<&str>,
    ) -> usize {
        let mut row = 0usize;
        let y = |index: usize| {
            (scroll..scroll + visible_lines)
                .contains(&index)
                .then(|| 99 + (index - scroll) * 23)
        };
        for (role, content) in view
            .messages()
            .chain(preview.map(|text| ("Assistant  (preview)", text)))
        {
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
        let end = transcript_end(row);
        if end > 0 {
            let thumb = (470 * visible_lines / (visible_lines + end)).max(12);
            self.fill(989, 99, 4, 470, border);
            self.fill(989, 99 + (470 - thumb) * scroll / end, 4, thumb, secondary);
        }
        end
    }
}

// Page ordinals and byte counts fit in five decimal digits each.
fn ratio(current: usize, total: usize, digits: &mut [u8; 11]) -> &str {
    const _: () = assert!(page_capacity < 100_000 && renderer_bridge::history_pages < 100_000);
    let mut start = digits.len();
    for mut value in [total, current] {
        if start != digits.len() {
            start -= 1;
            digits[start] = b'/';
        }
        loop {
            start -= 1;
            digits[start] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
    }
    core::str::from_utf8(&digits[start..]).unwrap_or("?")
}

/// Borrow one line at a time. Break long words at scalar boundaries and honor
/// explicit line breaks, including blank lines. No per-line heap or stack copy.
fn transcript_end(rows: usize) -> usize {
    rows.saturating_sub(visible_lines + 1)
}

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

    fn exercise_editor(window: &mut window<'_>, reply: &str) {
        use crate::input::renderer_test_edge as edge;
        assert!(window.prepare(reply.as_bytes()));
        window.present();
        assert!(!window.key(edge(0x3c), false));
        assert!(window.editor.mode == mode::reader);
        window.editor.mode = mode::ready;
        window.navigate(0x50);
        let original = window.pixels.to_vec();
        assert!(!window.key(edge(0x3c), true));
        assert_eq!(window.editor.text(), "draft");
        let typing = window.pixels.to_vec();
        // Shift + X and a release exercise the actual bootstrap keymap.
        for code in [0x2a, 0x2d, 0xad, 0xaa] {
            assert!(!window.key(edge(code), true));
        }
        assert_eq!(window.editor.text(), "draftX");
        assert_ne!(window.pixels, typing);
        window.after_input_loss(true);
        assert!(!window.key(edge(0x1c), true));
        assert!(window.editor.mode == mode::interrupted);
        assert_eq!(window.editor.text(), "draftX");
        assert_eq!(window.editor.cursor, 6);
        assert!(!window.key(edge(0x0e), true));
        assert!(window.editor.mode == mode::editing);
        assert_eq!(window.editor.text(), "draft");
        let partial = window.pixels.to_vec();
        window.paint(false);
        assert_eq!(window.pixels, partial);
        assert!(!window.key(edge(1), true));
        assert_eq!(window.pixels, original);
        assert_eq!(window.editor.text(), "");
        for code in [0x3c, 0x1d, 0x1e, 0x9d, 0x2c] {
            assert!(!window.key(edge(code), true));
        }
        assert_eq!(window.editor.text(), "z");
        assert!(window.key(edge(0x1c), true));
        assert!(window.editor.mode == mode::saving);
        assert!(window.prepare(reply.replace(r#""draft""#, r#""z""#).as_bytes()));
        window.present();
        assert!(window.editor.mode == mode::saved);
        assert_eq!(window.editor.text(), "");
        assert_eq!(window.view.selected_id(), Some("y"));
        assert_eq!(window.view.draft(), Some("z"));
        assert!(!window.key(edge(0x3c), true));
        assert!(!window.key(edge(0x2c), true));
        assert!(window.key(edge(0x1c), true));
        window.edit_refused(true);
        assert!(window.editor.mode == mode::retry);
        assert_eq!(window.editor.text(), "zz");
        assert!(!window.key(edge(0x1c), true));
        assert!(!window.key(edge(0x2d), true));
        assert_eq!(window.editor.text(), "zzx");
        assert!(window.key(edge(0x1c), true));
        window.edit_refused(false);
        assert!(window.editor.mode == mode::exhausted);
        assert!(!window.key(edge(0x1c), true));
        assert_eq!(window.editor.text(), "zzx");
        window.editor.mode = mode::editing;
        window.after_input_loss(false);
        assert!(!window.key(edge(0x1c), true));
        assert!(!window.key(edge(0x0e), true));
        assert_eq!(window.editor.text(), "zzx");
        window.input_lost = false;
        // A successful reader that returned the wrong text is insufficient.
        window.editor.mode = mode::saving;
        assert!(!window.prepare(reply.as_bytes()));
        window.edit_refused(true);
        assert!(window.editor.mode == mode::refused);
        assert_eq!(window.editor.text(), "");
    }

    fn exercise_post(window: &mut window<'_>, before: &str) {
        use crate::input::renderer_test_edge as edge;
        assert!(window.prepare(before.as_bytes()));
        window.present();
        window.editor.reset(mode::ready);
        window.navigate(0x50);
        // Old draft-only sessions cannot turn Ctrl+Enter into a save or post.
        for code in [0x3c, 0x1d, 0x1c, 0x9d, 0x01] {
            assert!(!window.key(edge(code), true));
        }
        window.editor.chat = true;
        // Extra modifiers must not turn an unrelated shortcut into a post.
        for code in [
            0x3c, 0x1d, 0x2a, 0x1c, 0xaa, 0x36, 0x1c, 0xb6, 0x38, 0x1c, 0xb8,
        ] {
            assert!(!window.key(edge(code), true));
        }
        assert!(window.key(edge(0x1c), true));
        assert!(window.editor.mode == mode::posting);
        // Reject a readback which silently retained the previous transcript.
        assert!(!window.prepare(before.as_bytes()));
        window.edit_refused(true);
        assert_eq!(window.view.selected_id(), Some("y"));
        assert_eq!(window.editor.text(), "draft");
        assert!(!window.key(edge(0x1c), true));
        for code in [0x9d, 0x2d, 0x1d] {
            assert!(!window.key(edge(code), true));
        }
        assert!(window.key(edge(0x1c), true));
        let posted = before
            .replace(r#""activeThreadId":"x""#, r#""activeThreadId":"y""#)
            .replace(r#"{"y":{"text":"draft"}}"#, "{}")
            .replace(r#""revision":1,"threads""#, r#""revision":2,"threads""#)
            .replace(
                r#""revision":1,"createdAt":2"#,
                r#""revision":2,"createdAt":2"#,
            )
            .replace(
                r#"end"}]"#,
                r#"end"},{"role":"user","content":"draftx","id":"anomalous-local-2"}]"#,
            );
        assert!(window.prepare(posted.as_bytes()));
        assert!(window.editor.mode == mode::posting);
        window.present();
        assert!(window.editor.mode == mode::posted);
        assert!(window.scroll > 0);
        assert_eq!(window.scroll, window.end);
        assert_eq!(window.view.messages().last(), Some(("You", "draftx")));
        assert_eq!(window.view.draft(), None);
        // A held Enter cannot append a second message after acknowledgement.
        for code in [0x1c, 0x9d, 0x3c, 0x39, 0x1d, 0x1c, 0x9d] {
            assert!(!window.key(edge(code), true));
        }
        assert_eq!(window.editor.text(), " ");
        assert_eq!(window.view.messages().count(), 2);

        // Recreate the verified post in inference mode. The pending turn
        // blocks retargeting, cannot consume a second completion, and never
        // publishes an unverified assistant message.
        window.editor.inference = true;
        window.editor.reset(mode::posting);
        window.present();
        assert!(window.waiting());
        assert!(!window.key(edge(0x48), false));
        assert_eq!(window.view.selected_id(), Some("y"));
        let mut frame = [0; 4096];
        frame[..2].copy_from_slice(b"ok");
        assert!(window.assistant_proposal(2, &mut frame).is_some());
        assert!(!window.prepare(posted.as_bytes()));
        window.reply_failed();
        assert!(window.editor.mode == mode::no_reply);
        assert!(window.editor.text().is_empty());
        assert_eq!(window.view.messages().count(), 2);
        assert!(window.assistant_proposal(2, &mut frame).is_none());
        window.editor.reset(mode::waiting);
        frame[..2].copy_from_slice(b"ok");
        assert!(window.assistant_proposal(2, &mut frame).is_some());
        let answered = posted.replace(r#""revision":2"#, r#""revision":3"#).replace(
            r#""anomalous-local-2"}]"#,
            r#""anomalous-local-2"},{"id":"anomalous-local-3","role":"assistant","content":"ok"}]"#,
        );
        assert!(window.prepare(answered.as_bytes()));
        assert!(window.editor.mode == mode::replying);
        window.present();
        assert!(window.editor.mode == mode::answered);
        assert!(window.editor.text().is_empty());
        assert_eq!(window.view.messages().last(), Some(("Assistant", "ok")));
        assert_eq!(window.scroll, window.end);
        assert!(window.assistant_proposal(2, &mut frame).is_none());
        exercise_stream(window, &posted, &answered);
    }

    fn exercise_stream(window: &mut window<'_>, posted: &str, answered: &str) {
        use crate::input::renderer_test_edge as edge;
        let mut frame = [0; 4096];
        window.editor.streaming = true;
        assert!(window.prepare(posted.as_bytes()));
        window.editor.reset(mode::posting);
        window.scroll = window.transcript_tail();
        window.present();
        let original = window.pixels.to_vec();
        let transcript = 90 * width..580 * width;
        let end = window.end;
        assert!(window.finish_stream(&mut frame).is_none());
        assert!(!window.preview_chunk(""));
        assert!(window.preview_chunk("a\n"));
        assert!(window.preview_chunk(&"é\n".repeat(40)));
        assert!(window.end > end);
        assert_eq!(window.scroll, window.end);
        assert_ne!(
            window.pixels[transcript.clone()],
            original[transcript.clone()]
        );
        assert_eq!(window.view.revision(), "2");
        assert_eq!(window.view.messages().count(), 2);
        let preview = window.pixels.to_vec();
        for code in [0x3c, 0x1c, 0x01, 0x81, 0x48] {
            assert!(!window.key(edge(code), false));
        }
        assert!(window.pixels == preview); // no UART idle repaint
        assert!(window.waiting() && window.stream_cancelled());
        assert!(window.editor.text().is_empty());
        assert!(!window.preview_chunk("late"));
        assert!(window.finish_stream(&mut frame).is_none());
        window.reply_failed();
        assert!(window.editor.mode == mode::cancelled);
        assert!(window.pixels[transcript.clone()] == original[transcript]);
        assert_eq!(window.scroll, end);
        assert_eq!(window.view.selected_id(), Some("y"));

        // Loss before the first chunk cancels just like Esc. A subsequent
        // fresh turn can still present an independently verified append.
        window.editor.reset(mode::waiting);
        window.after_input_loss(true);
        assert!(window.stream_cancelled());
        window.reply_failed();
        window.editor.reset(mode::waiting);
        assert!(!window.stream_cancelled());
        assert!(window.preview_chunk("o"));
        assert!(window.preview_chunk("k"));
        assert!(window.assistant_proposal(2, &mut frame).is_none());
        assert!(window.finish_stream(&mut frame).is_some());
        assert_eq!(window.editor.text(), "ok");
        assert!(window.finish_stream(&mut frame).is_none());
        assert!(
            !window.prepare(
                answered
                    .replace(r#""content":"ok""#, r#""content":"altered""#)
                    .as_bytes()
            )
        );
        assert!(window.prepare(answered.as_bytes()));
        window.present();
        assert!(window.editor.mode == mode::answered);
        assert!(window.editor.text().is_empty());
        assert_eq!(window.view.messages().count(), 3);
        assert_eq!(window.view.messages().last(), Some(("Assistant", "ok")));
    }

    fn exercise_management(window: &mut window<'_>, before: &str) {
        use crate::input::renderer_test_edge as edge;
        use renderer_bridge::{compose_stream, manage_chat};
        let mut frame = [0; 4096];
        assert!(window.prepare(before.as_bytes()));
        window.present();
        assert!(window.arm(compose_stream));
        for code in [0x3d, 0x1d, 0x31, 0xb1, 0x9d] {
            assert!(!window.key(edge(code), true));
        }
        assert!(window.editor.mode == mode::ready);
        assert!(window.arm(manage_chat));
        window.navigate(0x50);
        window.navigate(0x4f);
        let previous = window.pixels.to_vec();
        let end = window.scroll;
        // No-op and cancelled changes preserve an inactive chat's draft,
        // transcript position and local selection.
        for code in [0x3d, 0x1c, 0x3d, 0x2c, 0x01] {
            assert!(!window.key(edge(code), true));
        }
        assert!(window.pixels == previous);
        assert!(!window.key(edge(0x3d), true));
        assert_eq!(window.editor.text(), "Two");
        // Neither Ctrl+N nor Ctrl+Enter may submit while editing a title.
        for code in [0x1d, 0x31, 0xb1, 0x1c, 0x1e, 0x9d, 0x39, 0x1c] {
            assert!(!window.key(edge(code), true));
        }
        assert_eq!(window.editor.text(), " ");
        assert!(!window.key(edge(0x2c), true));
        assert!(window.key(edge(0x1c), true));
        assert!(window.proposal(&mut frame).is_some());
        assert!(!window.prepare(before.as_bytes()));
        window.edit_refused(true);
        assert!(window.arm(manage_chat));
        assert!(window.editor.renaming && window.editor.mode == mode::retry);
        assert_eq!(window.editor.text(), " z");
        assert!(!window.key(edge(0x1c), true));
        assert!(!window.key(edge(0x2d), true));
        assert!(window.key(edge(0x1c), true));
        let renamed = before
            .replace(r#""activeThreadId":"x""#, r#""activeThreadId":"y""#)
            .replace(r#""revision":1,"threads""#, r#""revision":2,"threads""#)
            .replace(r#""Two","revision":1"#, r#""zx","revision":2"#);
        assert!(window.prepare(renamed.as_bytes()));
        window.present();
        assert!(window.editor.mode == mode::saved && !window.waiting());
        assert_eq!(window.view.selected_title(), Some("zx"));
        assert_eq!(window.view.draft(), Some("draft"));
        assert_eq!(window.scroll, end);
        assert!(window.editor.text().is_empty());

        // Changing routes after a refusal cannot reinterpret a title as a
        // draft, post it, or let an older opcode retry the rename.
        assert!(window.arm(manage_chat));
        assert!(!window.key(edge(0x3d), true));
        assert!(!window.key(edge(0x2c), true));
        assert!(window.key(edge(0x1c), true));
        window.edit_refused(true);
        assert!(window.arm(compose_stream));
        assert!(window.editor.text().is_empty() && !window.editor.renaming);
        assert!(!window.key(edge(0x1c), true));
        assert!(window.proposal(&mut frame).is_none());

        // An empty snapshot is a valid management target. A held Ctrl+N
        // cannot retry even after rejection or a successful publication.
        let empty = br#"{"ok":true,"result":{"version":1,"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[]}}"#;
        let created = br#"{"ok":true,"result":{"version":1,"activeThreadId":"anomalous-chat-1","drafts":{},"pinned":[],"revision":1,"threads":[{"id":"anomalous-chat-1","title":"New Conversation","revision":1,"createdAt":1,"messages":[]}]}}"#;
        assert!(window.prepare(empty));
        window.present();
        assert!(!window.arm(compose_stream));
        assert!(window.arm(manage_chat));
        for code in [0x1d, 0x31] {
            assert!(!window.key(edge(code), false));
        }
        assert!(!window.key(edge(0x31), true));
        assert!(!window.key(edge(0xb1), true));
        assert!(window.key(edge(0x31), true));
        assert!(window.proposal(&mut frame).is_some());
        assert!(!window.prepare(empty));
        window.edit_refused(true);
        assert!(window.arm(manage_chat));
        assert!(!window.key(edge(0x31), true));
        assert!(!window.key(edge(0xb1), true));
        assert!(window.key(edge(0x31), true));
        assert!(window.prepare(created));
        window.present();
        assert!(window.arm(manage_chat));
        assert!(!window.key(edge(0x31), true));
        assert_eq!(window.view.selected_id(), Some("anomalous-chat-1"));
        assert_eq!(window.view.messages().count(), 0);
        assert!(window.editor.mode == mode::saved && !window.waiting());
    }

    #[test]
    fn history_counts_fit_sidebar() {
        assert_eq!(envelope_bytes, 21);
        let mut digits = [0; 11];
        assert_eq!(
            ratio(1, renderer_bridge::history_pages, &mut digits),
            "1/25"
        );
        assert_eq!(ratio(0, page_capacity, &mut digits), "0/16363");
        assert_eq!(
            ratio(page_capacity, page_capacity, &mut digits),
            "16363/16363"
        );
    }

    fn exercise_history(window: &mut window<'_>, body: &str) {
        use crate::input::renderer_test_edge as edge;
        use renderer_bridge::{history_chat, history_pages, manage_chat};
        for code in [0xb1, 0x9d] {
            assert!(!window.key(edge(code), false));
        }
        assert!(window.prepare(body.as_bytes()));
        window.present();
        let reader = window.pixels.to_vec();
        assert!(window.arm(manage_chat));
        assert!(!window.key(edge(0x42), true));
        assert!(window.arm(history_chat));
        assert!(window.editor.managing && window.editor.streaming && window.editor.inference);
        assert_eq!(window.page(), 0);
        assert_eq!(window.history.used, body.len() - 21);
        assert_eq!(window.pixels[669 * width + 36], teal);
        assert_eq!(window.pixels[669 * width + 251], border);
        // No repeat across an arm, no wrap, no navigation from an editor.
        for code in [0x42, 0xc2, 0x41, 0xc1] {
            assert!(!window.key(edge(code), true));
        }
        window.navigate(0x50);
        window.navigate(0x4f);
        for (editor_key, expected) in [(0x3c, "draft"), (0x3d, "Two")] {
            for code in [editor_key, 0x42, 0x41] {
                assert!(!window.key(edge(code), true));
            }
            assert_eq!(window.editor.text(), expected);
            for code in [0x01, 0x42, 0xc2, 0xc1] {
                assert!(!window.key(edge(code), true));
            }
        }
        window.editor.reset(mode::waiting);
        assert!(!window.key(edge(0x42), false));
        window.reply_failed();
        assert!(!window.key(edge(0x42), true));
        assert!(!window.key(edge(0xc2), true));
        assert_eq!(window.page_request(), None);

        let scroll = window.scroll;
        assert!(scroll > 0);
        assert!(window.key(edge(0x42), true));
        assert_eq!(window.page_request(), Some(1));
        assert!(!window.key(edge(0x41), true));
        assert!(!window.key(edge(0xc1), true));
        assert_eq!(window.page_request(), Some(1));
        assert!(window.proposal(&mut [0; 128]).is_none());
        assert_eq!(window.page(), 0);
        assert!(!window.prepare(b"malformed"));
        window.finish_page(false, false);
        assert!(window.arm(history_chat));
        assert!(window.editor.mode == mode::page_failed);
        assert_eq!(window.view.selected_id(), Some("y"));
        assert_eq!(window.view.draft(), Some("draft"));
        assert_eq!(window.scroll, scroll);
        assert_eq!(window.history.used, body.len() - 21);
        assert_eq!(window.page_request(), None);
        assert!(!window.key(edge(0x42), true));
        assert!(!window.key(edge(0xc2), true));

        let empty = br#"{"ok":true,"result":{"version":1,"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[]}}"#;
        assert!(window.key(edge(0x42), true));
        // A refused read may never make it to prepare.
        window.finish_page(false, false);
        assert_eq!(window.page(), 0);
        assert_eq!(window.page_request(), None);
        assert_eq!(window.view.selected_id(), Some("y"));
        assert!(window.arm(history_chat));
        assert!(!window.key(edge(0xc2), true));
        assert!(window.key(edge(0x42), true));
        assert!(window.prepare(empty));
        assert_eq!(window.page(), 0);
        window.finish_page(true, false);
        assert_eq!(window.page(), 1);
        assert_eq!(window.page_request(), None);
        assert_eq!(window.view.selection(), None);
        assert_eq!(window.history.used, empty.len() - 21);
        assert!(window.arm(history_chat));
        assert!(!window.key(edge(0x42), true));
        assert!(!window.key(edge(0xc2), true));
        assert!(window.key(edge(0x41), true));
        assert_eq!(window.page_request(), Some(0));
        assert!(window.prepare(body.as_bytes()));
        window.finish_page(true, false);
        assert_eq!(window.page(), 0);
        assert_eq!(window.view.selected_id(), Some("x"));
        assert!(!window.key(edge(0xc1), true));
        window.history.page = history_pages - 1;
        assert!(!window.key(edge(0x42), true));
        assert_eq!(window.page_request(), None);
        assert_eq!(window.page(), history_pages - 1);
        assert!(window.prepare(body.as_bytes()));
        window.present();
        assert!(window.pixels == reader);
    }

    fn exercise_continuation(window: &mut window<'_>) {
        use crate::input::renderer_test_edge as edge;
        use anomalous_native_runtime::conversation_update::reconcile;
        use renderer_bridge::{history_chat, thread_chat};
        window.clear();
        let source = br#"{"ok":true,"result":{"activeThreadId":"a","drafts":{},"pinned":[],"revision":2,"threads":[{"id":"a","title":"Trip","revision":2,"createdAt":1,"messages":[{"id":"anomalous-local-2","role":"user","content":"Where?"}]}],"version":1}}"#;
        assert!(window.prepare(source));
        window.present();
        assert!(window.arm(history_chat));
        assert!(!window.key(edge(0x43), true));
        assert!(window.arm(thread_chat));
        assert!(!window.key(edge(0x43), true));
        assert!(!window.key(edge(0xc3), true));
        assert!(!window.key(edge(0x3c), true)); // F2
        assert!(!window.key(edge(0x43), true));
        assert!(!window.key(edge(0x01), true)); // Esc
        assert!(!window.key(edge(0x43), true));
        assert!(!window.key(edge(0xc3), true));

        let mut patch = [0; 1024];
        assert!(window.key(edge(0x43), true));
        assert!(window.continuing());
        assert!(window.continuation(2, &mut patch).is_some());
        assert!(!window.prepare(source)); // A valid load is not a verified continuation.
        window.edit_refused(true);
        assert_eq!(window.page(), 0);
        assert_eq!(window.page_request(), None);
        assert_eq!(window.view.selected_id(), Some("a"));
        assert!(window.arm(thread_chat));
        assert!(!window.key(edge(0x43), true));
        assert!(!window.key(edge(0xc3), true));

        assert!(window.key(edge(0x43), true));
        let n = window.continuation(2, &mut patch).unwrap();
        let mut document = [0; 4096];
        let length = reconcile(None, &patch[..n], &mut document).unwrap();
        let body = [
            br#"{"ok":true,"result":"#.as_slice(),
            &document[..length],
            b"}",
        ]
        .concat();
        assert!(window.prepare(&body));
        assert_eq!(window.page(), 0);
        window.finish_page(true, true);
        assert_eq!(window.page(), 2);
        assert_eq!(window.view.continued_from(window.page()), Some(0));
        assert!(window.editor.mode == mode::saved);
        assert!(!window.waiting());
        assert!(window.arm(thread_chat));
        assert!(!window.key(edge(0x43), true)); // Holding the key cannot copy twice.
        assert!(!window.key(edge(0xc3), false));
        assert!(!window.key(edge(0x43), false));
        assert!(!window.key(edge(0x43), true));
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
        let mut verification = view::storage::empty;
        let mut pixels = vec![[0; 3]; width * height];
        // SAFETY: Only the presenter touches the uniquely owned test buffer
        // until the window is dropped, and its pitch and extent are exact.
        let aperture = unsafe { framebuffer_presenter::try_new(info) }.unwrap();
        let mut window = window {
            aperture,
            pixels: &mut pixels,
            view: storage.reader(),
            verification: &mut verification,
            scroll: 0,
            end: 0,
            input_lost: false,
            editor: editor::new(),
            keys: bootstrap_keymap::new(),
            n_down: false,
            history: history::default(),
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
        let ready = reply.replace(r#""createdAt""#, r#""revision":1,"createdAt""#);
        exercise_editor(&mut window, &ready);
        exercise_post(&mut window, &ready);
        exercise_management(&mut window, &ready);
        exercise_history(&mut window, &ready);
        exercise_continuation(&mut window);
        window.clear();
        assert_eq!(window.page(), 0);
        assert_eq!(window.page_request(), None);
        assert!(window.pixels.iter().all(|pixel| *pixel == [0; 3]));
        assert_eq!(window.view.selection(), None);
        for row in output.chunks_exact(pitch) {
            assert!(row[..width * 4].iter().all(|byte| *byte == 0));
            assert!(row[width * 4..].iter().all(|byte| *byte == 0xa5));
        }
    }
}
