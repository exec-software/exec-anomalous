#![cfg_attr(not(test), allow(dead_code))]

//! Bounded packed-pixel presentation beneath a future user-space compositor.
//!
//! This module owns the validated boot framebuffer aperture. It accepts only
//! complete RGB8 patches that have already been copied into kernel storage;
//! no user pointer, physical address, or caller-selected stride crosses this
//! boundary. Preparation performs every fallible check without writing. The
//! resulting single-use commit writes exactly the accepted rectangle.

use anomalous_abi::rite_display_patch_v1;
use core::ptr::{self, NonNull};

use crate::boot_omen::{color_channel, framebuffer_info};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum display_error {
    invalid_framebuffer,
    invalid_patch,
    out_of_bounds,
}

/// Unique kernel owner of one validated packed-pixel framebuffer aperture.
///
/// The owner deliberately implements neither `Copy` nor `Clone` and exposes no
/// framebuffer address, pitch, channel masks, or raw mutable storage.
pub(crate) struct framebuffer_presenter {
    aperture: NonNull<u8>,
    aperture_len: usize,
    pitch: usize,
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
    red: color_channel,
    green: color_channel,
    blue: color_channel,
}

impl framebuffer_presenter {
    /// Take unique ownership of a previously validated boot framebuffer.
    ///
    /// This repeats the geometry and channel checks so synthetic or stale
    /// metadata cannot turn a later patch commit into an out-of-aperture write.
    ///
    /// # Safety
    ///
    /// `info.address..info.address + info.pitch * info.height` must remain a
    /// live, initialized, uniquely writable framebuffer aperture for the
    /// returned presenter's lifetime. No other writer may retain ownership.
    pub(crate) unsafe fn try_new(info: framebuffer_info) -> Result<Self, display_error> {
        if !(24..=32).contains(&info.bits_per_pixel)
            || info.width == 0
            || info.height == 0
            || info.address == 0
            || !channel_is_valid(info.red, info.bits_per_pixel)
            || !channel_is_valid(info.green, info.bits_per_pixel)
            || !channel_is_valid(info.blue, info.bits_per_pixel)
            || channels_overlap(info.red, info.green)
            || channels_overlap(info.red, info.blue)
            || channels_overlap(info.green, info.blue)
        {
            return Err(display_error::invalid_framebuffer);
        }

        let bytes_per_pixel = usize::from(info.bits_per_pixel).div_ceil(8);
        let minimum_pitch = info
            .width
            .checked_mul(bytes_per_pixel)
            .ok_or(display_error::invalid_framebuffer)?;
        let aperture_len = info
            .pitch
            .checked_mul(info.height)
            .ok_or(display_error::invalid_framebuffer)?;
        let address =
            usize::try_from(info.address).map_err(|_| display_error::invalid_framebuffer)?;
        if info.pitch < minimum_pitch
            || aperture_len > isize::MAX as usize
            || address.checked_add(aperture_len).is_none()
            || info.address.checked_add(aperture_len as u64).is_none()
        {
            return Err(display_error::invalid_framebuffer);
        }
        let aperture =
            NonNull::new(address as *mut u8).ok_or(display_error::invalid_framebuffer)?;

        Ok(Self {
            aperture,
            aperture_len,
            pitch: info.pitch,
            width: info.width,
            height: info.height,
            bytes_per_pixel,
            red: info.red,
            green: info.green,
            blue: info.blue,
        })
    }

    #[must_use]
    pub(crate) const fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub(crate) const fn height(&self) -> usize {
        self.height
    }

    /// Seed the complete aperture with a deterministic proof-only canary.
    ///
    /// The display vessel uses this before entering ring 3 so it can inspect
    /// every byte after each rejected call, rather than inferring rejection
    /// atomicity from status and counters alone.
    #[cfg(all(feature = "display_vessel_test", not(test)))]
    pub(crate) fn initialize_proof_canary(&mut self) {
        for index in 0..self.aperture_len {
            // SAFETY: Construction validated the complete aperture, and the
            // unique presenter remains its only software writer.
            unsafe {
                ptr::write_volatile(self.aperture.as_ptr().add(index), proof_canary_byte(index))
            };
        }
    }

    /// Inspect every aperture byte against the deterministic proof canary.
    #[cfg(all(feature = "display_vessel_test", not(test)))]
    #[must_use]
    pub(crate) fn proof_canary_is_intact(&self) -> bool {
        (0..self.aperture_len).all(|index| {
            // SAFETY: The presenter's live unique aperture covers `index`.
            (unsafe { ptr::read_volatile(self.aperture.as_ptr().add(index)) })
                == proof_canary_byte(index)
        })
    }

    /// Validate one copied patch completely without touching the framebuffer.
    ///
    /// `pixels` must be the exact copied suffix following `patch` in the
    /// admitted Rite body. The returned owner keeps the unique presenter borrow
    /// and can only be consumed by one infallible commit.
    pub(crate) fn prepare_patch<'presenter, 'pixels>(
        &'presenter mut self,
        patch: &rite_display_patch_v1,
        pixels: &'pixels [u8],
    ) -> Result<prepared_framebuffer_patch<'presenter, 'pixels>, display_error> {
        if !patch.has_supported_body()
            || usize::try_from(patch.pixel_byte_length()).ok() != Some(pixels.len())
        {
            return Err(display_error::invalid_patch);
        }

        let x = usize::try_from(patch.x()).map_err(|_| display_error::invalid_patch)?;
        let y = usize::try_from(patch.y()).map_err(|_| display_error::invalid_patch)?;
        let width = usize::try_from(patch.width()).map_err(|_| display_error::invalid_patch)?;
        let height = usize::try_from(patch.height()).map_err(|_| display_error::invalid_patch)?;
        let row_bytes =
            usize::try_from(patch.row_bytes()).map_err(|_| display_error::invalid_patch)?;
        let end_x = x.checked_add(width).ok_or(display_error::out_of_bounds)?;
        let end_y = y.checked_add(height).ok_or(display_error::out_of_bounds)?;
        if end_x > self.width || end_y > self.height {
            return Err(display_error::out_of_bounds);
        }

        let source_len = row_bytes
            .checked_mul(height)
            .ok_or(display_error::invalid_patch)?;
        let destination_last_row = end_y
            .checked_sub(1)
            .and_then(|row| row.checked_mul(self.pitch))
            .ok_or(display_error::out_of_bounds)?;
        let destination_row_end = end_x
            .checked_mul(self.bytes_per_pixel)
            .and_then(|span| destination_last_row.checked_add(span))
            .ok_or(display_error::out_of_bounds)?;
        if source_len != pixels.len() || destination_row_end > self.aperture_len {
            return Err(display_error::out_of_bounds);
        }

        Ok(prepared_framebuffer_patch {
            presenter: self,
            pixels,
            x,
            y,
            width,
            height,
            row_bytes,
        })
    }

    fn write_pixel(&mut self, x: usize, y: usize, red: u8, green: u8, blue: u8) {
        let index = y * self.pitch + x * self.bytes_per_pixel;
        let packed = encode_channel(red, self.red)
            | encode_channel(green, self.green)
            | encode_channel(blue, self.blue);
        for offset in 0..self.bytes_per_pixel {
            let byte = (packed >> (offset * 8)) as u8;
            // SAFETY: Construction validated the full pitch-by-height aperture.
            // Patch preparation proved this exact pixel range lies inside that
            // aperture, and the single-use mutable owner excludes all aliases.
            unsafe { ptr::write_volatile(self.aperture.as_ptr().add(index + offset), byte) };
        }
    }
}

/// Fully checked single-use framebuffer mutation.
#[must_use = "a prepared framebuffer patch must be committed or discarded"]
pub(crate) struct prepared_framebuffer_patch<'presenter, 'pixels> {
    presenter: &'presenter mut framebuffer_presenter,
    pixels: &'pixels [u8],
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    row_bytes: usize,
}

impl prepared_framebuffer_patch<'_, '_> {
    /// Commit the already validated RGB8 rectangle.
    ///
    /// No checks that can reject caller data remain, so a successful Rite
    /// reply may be constructed immediately after this method returns.
    pub(crate) fn commit(self) {
        debug_assert_eq!(self.pixels.len(), self.row_bytes * self.height);
        for (row_index, row) in self.pixels.chunks_exact(self.row_bytes).enumerate() {
            for (column_index, rgb) in row.chunks_exact(3).enumerate() {
                debug_assert!(column_index < self.width);
                self.presenter.write_pixel(
                    self.x + column_index,
                    self.y + row_index,
                    rgb[0],
                    rgb[1],
                    rgb[2],
                );
            }
        }
    }
}

fn channel_is_valid(channel: color_channel, bits_per_pixel: u8) -> bool {
    channel.size != 0
        && channel.size <= 16
        && channel.position < bits_per_pixel
        && u16::from(channel.position) + u16::from(channel.size) <= u16::from(bits_per_pixel)
}

fn channels_overlap(left: color_channel, right: color_channel) -> bool {
    let left_end = u16::from(left.position) + u16::from(left.size);
    let right_end = u16::from(right.position) + u16::from(right.size);
    u16::from(left.position) < right_end && u16::from(right.position) < left_end
}

fn encode_channel(value: u8, channel: color_channel) -> u32 {
    let maximum = (1u32 << channel.size) - 1;
    let scaled = (u32::from(value) * maximum + 127) / 255;
    scaled << channel.position
}

#[cfg(all(feature = "display_vessel_test", not(test)))]
fn proof_canary_byte(index: usize) -> u8 {
    (index as u8).rotate_left(3) ^ 0xa5
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_abi::{rite_display_patch_v1, rite_display_pixel_format};

    const red_low: color_channel = color_channel {
        position: 0,
        size: 8,
    };
    const green_middle: color_channel = color_channel {
        position: 8,
        size: 8,
    };
    const blue_high: color_channel = color_channel {
        position: 16,
        size: 8,
    };

    fn info_for(
        bytes: &mut [u8],
        width: usize,
        height: usize,
        pitch: usize,
        red: color_channel,
        green: color_channel,
        blue: color_channel,
    ) -> framebuffer_info {
        framebuffer_info {
            address: bytes.as_mut_ptr() as u64,
            pitch,
            width,
            height,
            bits_per_pixel: 24,
            red,
            green,
            blue,
        }
    }

    unsafe fn presenter_for(info: framebuffer_info) -> framebuffer_presenter {
        // SAFETY: Each test passes one live uniquely borrowed byte slice whose
        // exact pitch-by-height extent outlives the returned local presenter.
        unsafe { framebuffer_presenter::try_new(info) }.expect("valid test framebuffer")
    }

    #[test]
    fn preparation_is_failure_atomic_and_commit_mutates_only_the_rectangle() {
        const prefix: usize = 7;
        const suffix: usize = 9;
        const width: usize = 4;
        const height: usize = 3;
        const pitch: usize = 16;
        let mut guarded = [0xa5_u8; prefix + pitch * height + suffix];
        let aperture = &mut guarded[prefix..prefix + pitch * height];
        let info = info_for(
            aperture,
            width,
            height,
            pitch,
            red_low,
            green_middle,
            blue_high,
        );
        // SAFETY: `aperture` is the unique live extent described by `info`.
        let mut presenter = unsafe { presenter_for(info) };
        assert_eq!(presenter.width(), width);
        assert_eq!(presenter.height(), height);

        let patch = rite_display_patch_v1::try_new(1, 1, 2, 2).expect("valid patch");
        let pixels = [
            0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xa0, 0xb0, 0xc0,
        ];
        let before_prepare = guarded;
        let prepared = presenter
            .prepare_patch(&patch, &pixels)
            .expect("bounded patch");
        assert_eq!(guarded, before_prepare);
        prepared.commit();

        assert_eq!(&guarded[..prefix], &[0xa5; prefix]);
        assert_eq!(&guarded[prefix + pitch * height..], &[0xa5; suffix]);
        for row in 0..height {
            let row_start = prefix + row * pitch;
            assert_eq!(
                &guarded[row_start + width * 3..row_start + pitch],
                &[0xa5; 4]
            );
        }
        assert_eq!(
            &guarded[prefix + pitch + 3..prefix + pitch + 9],
            &pixels[..6]
        );
        assert_eq!(
            &guarded[prefix + pitch * 2 + 3..prefix + pitch * 2 + 9],
            &pixels[6..]
        );
        assert_eq!(&guarded[prefix..prefix + 12], &[0xa5; 12]);
        assert_eq!(
            &guarded[prefix + pitch * 2..prefix + pitch * 2 + 3],
            &[0xa5; 3]
        );
        assert_eq!(
            &guarded[prefix + pitch * 2 + 9..prefix + pitch * 2 + 12],
            &[0xa5; 3]
        );
    }

    #[test]
    fn rgb8_is_converted_through_rgb_and_bgr_channel_masks() {
        let patch = rite_display_patch_v1::try_new(0, 0, 1, 1).expect("single pixel");
        let pixels = [0x12, 0x34, 0x56];

        let mut rgb = [0_u8; 3];
        let rgb_info = info_for(&mut rgb, 1, 1, 3, red_low, green_middle, blue_high);
        // SAFETY: `rgb` is the exact unique framebuffer extent.
        let mut rgb_presenter = unsafe { presenter_for(rgb_info) };
        rgb_presenter
            .prepare_patch(&patch, &pixels)
            .expect("RGB patch")
            .commit();
        assert_eq!(rgb, pixels);

        let mut bgr = [0_u8; 3];
        let bgr_info = info_for(&mut bgr, 1, 1, 3, blue_high, green_middle, red_low);
        // SAFETY: `bgr` is the exact unique framebuffer extent.
        let mut bgr_presenter = unsafe { presenter_for(bgr_info) };
        bgr_presenter
            .prepare_patch(&patch, &pixels)
            .expect("BGR patch")
            .commit();
        assert_eq!(bgr, [0x56, 0x34, 0x12]);
    }

    #[test]
    fn every_rejected_patch_leaves_the_complete_aperture_unchanged() {
        let mut aperture = [0x6d_u8; 4 * 3 * 3];
        let info = info_for(&mut aperture, 4, 3, 12, red_low, green_middle, blue_high);
        // SAFETY: `aperture` is the exact unique framebuffer extent.
        let mut presenter = unsafe { presenter_for(info) };
        let original = aperture;

        let valid = rite_display_patch_v1::try_new(0, 0, 1, 1).expect("valid patch");
        assert!(matches!(
            presenter.prepare_patch(&valid, &[1, 2]),
            Err(display_error::invalid_patch)
        ));
        assert_eq!(aperture, original);

        let right = rite_display_patch_v1::try_new(4, 0, 1, 1).expect("wire-valid patch");
        assert!(matches!(
            presenter.prepare_patch(&right, &[1, 2, 3]),
            Err(display_error::out_of_bounds)
        ));
        assert_eq!(aperture, original);

        let bottom = rite_display_patch_v1::try_new(0, 3, 1, 1).expect("wire-valid patch");
        assert!(matches!(
            presenter.prepare_patch(&bottom, &[1, 2, 3]),
            Err(display_error::out_of_bounds)
        ));
        assert_eq!(aperture, original);

        let across_right = rite_display_patch_v1::try_new(3, 0, 2, 1).expect("wire-valid patch");
        assert!(matches!(
            presenter.prepare_patch(&across_right, &[1, 2, 3, 4, 5, 6]),
            Err(display_error::out_of_bounds)
        ));
        assert_eq!(aperture, original);

        let across_bottom = rite_display_patch_v1::try_new(0, 2, 1, 2).expect("wire-valid patch");
        assert!(matches!(
            presenter.prepare_patch(&across_bottom, &[1, 2, 3, 4, 5, 6]),
            Err(display_error::out_of_bounds)
        ));
        assert_eq!(aperture, original);

        let crossed = rite_display_patch_v1::from_raw_parts(
            40,
            1,
            0,
            0,
            0,
            1,
            1,
            3,
            rite_display_pixel_format::from_raw(2),
            0,
            3,
            0,
        );
        assert!(matches!(
            presenter.prepare_patch(&crossed, &[1, 2, 3]),
            Err(display_error::invalid_patch)
        ));
        assert_eq!(aperture, original);

        presenter
            .prepare_patch(&valid, &[1, 2, 3])
            .expect("valid edge patch")
            .commit();
        assert_eq!(&aperture[..3], &[1, 2, 3]);
        assert!(aperture[3..].iter().all(|byte| *byte == 0x6d));

        let bottom_right =
            rite_display_patch_v1::try_new(3, 2, 1, 1).expect("exact bottom-right patch");
        presenter
            .prepare_patch(&bottom_right, &[4, 5, 6])
            .expect("bottom-right edge is in bounds")
            .commit();
        assert_eq!(&aperture[33..36], &[4, 5, 6]);
    }

    #[test]
    fn presenter_rejects_invalid_pitch_extent_and_channel_layouts() {
        let mut aperture = [0_u8; 24];
        let valid = info_for(&mut aperture, 2, 2, 6, red_low, green_middle, blue_high);

        let mut invalid = valid;
        invalid.pitch = 5;
        // SAFETY: Invalid metadata is rejected before an owner is constructed.
        assert!(unsafe { framebuffer_presenter::try_new(invalid) }.is_err());

        invalid = valid;
        invalid.height = usize::MAX;
        // SAFETY: Invalid metadata is rejected before an owner is constructed.
        assert!(unsafe { framebuffer_presenter::try_new(invalid) }.is_err());

        invalid = valid;
        invalid.red = green_middle;
        // SAFETY: Overlapping channels are rejected before construction.
        assert!(unsafe { framebuffer_presenter::try_new(invalid) }.is_err());

        invalid = valid;
        invalid.blue = color_channel {
            position: 23,
            size: 2,
        };
        // SAFETY: Out-of-format channels are rejected before construction.
        assert!(unsafe { framebuffer_presenter::try_new(invalid) }.is_err());

        invalid = valid;
        invalid.bits_per_pixel = 16;
        // SAFETY: Unsupported depths are rejected before construction.
        assert!(unsafe { framebuffer_presenter::try_new(invalid) }.is_err());
    }
}
