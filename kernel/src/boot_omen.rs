use core::{mem, ptr};

pub const boot_omen_magic: u64 = 0x544f_4f42_4d4f_4e41;
pub const boot_omen_version: u32 = 1;

const framebuffer_present: u32 = 1 << 0;
const maximum_memory_entries: usize = 64;
const identity_map_limit: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct memory_summary {
    pub region_count: usize,
    pub usable_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct color_channel {
    pub position: u8,
    pub size: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct framebuffer_info {
    pub address: u64,
    pub pitch: usize,
    pub width: usize,
    pub height: usize,
    pub bits_per_pixel: u8,
    pub red: color_channel,
    pub green: color_channel,
    pub blue: color_channel,
}

/// Versioned contract passed from Threshold to the Rust kernel.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct boot_omen {
    pub magic: u64,
    pub version: u32,
    pub size: u32,
    pub boot_drive: u32,
    pub flags: u32,
    pub framebuffer_address: u64,
    pub framebuffer_pitch: u32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_bits_per_pixel: u32,
    pub red_position: u32,
    pub red_size: u32,
    pub green_position: u32,
    pub green_size: u32,
    pub blue_position: u32,
    pub blue_size: u32,
    pub memory_map_address: u64,
    pub memory_map_entry_count: u32,
    pub memory_map_entry_size: u32,
}

const _: [(); 88] = [(); mem::size_of::<boot_omen>()];

#[derive(Clone, Copy)]
#[repr(C)]
struct memory_entry {
    base: u64,
    length: u64,
    kind: u32,
    attributes: u32,
}

const _: [(); 24] = [(); mem::size_of::<memory_entry>()];

impl boot_omen {
    pub fn is_valid(&self) -> bool {
        self.magic == boot_omen_magic
            && self.version == boot_omen_version
            && self.size as usize >= mem::size_of::<Self>()
    }

    pub fn memory_summary(&self) -> memory_summary {
        if self.memory_map_entry_size as usize != mem::size_of::<memory_entry>()
            || self.memory_map_entry_count as usize > maximum_memory_entries
        {
            return memory_summary::default();
        }

        let Some(byte_len) =
            (self.memory_map_entry_count as usize).checked_mul(self.memory_map_entry_size as usize)
        else {
            return memory_summary::default();
        };
        let Some(end) = self.memory_map_address.checked_add(byte_len as u64) else {
            return memory_summary::default();
        };
        if self.memory_map_address == 0 || end > identity_map_limit {
            return memory_summary::default();
        }

        let mut result = memory_summary::default();
        for index in 0..self.memory_map_entry_count as usize {
            let address = self.memory_map_address as usize + index * mem::size_of::<memory_entry>();
            // SAFETY: Threshold bounds the count to its fixed table. Address and
            // total length were checked against the bootstrap identity map.
            let entry = unsafe { ptr::read_unaligned(address as *const memory_entry) };
            if entry.length == 0 || entry.attributes & 1 == 0 {
                continue;
            }
            result.region_count += 1;
            if entry.kind == 1 {
                result.usable_bytes = result.usable_bytes.saturating_add(entry.length);
            }
        }
        result
    }

    pub fn framebuffer(&self) -> Option<framebuffer_info> {
        if self.flags & framebuffer_present == 0 {
            return None;
        }

        let bits_per_pixel = u8::try_from(self.framebuffer_bits_per_pixel).ok()?;
        let bytes_per_pixel = usize::from(bits_per_pixel).div_ceil(8);
        let pitch = self.framebuffer_pitch as usize;
        let width = self.framebuffer_width as usize;
        let height = self.framebuffer_height as usize;
        let byte_len = pitch.checked_mul(height)?;
        let end = self.framebuffer_address.checked_add(byte_len as u64)?;

        if self.framebuffer_address == 0
            || width == 0
            || height == 0
            || !(24..=32).contains(&bits_per_pixel)
            || pitch < width.checked_mul(bytes_per_pixel)?
            || end > identity_map_limit
        {
            return None;
        }

        Some(framebuffer_info {
            address: self.framebuffer_address,
            pitch,
            width,
            height,
            bits_per_pixel,
            red: channel(self.red_position, self.red_size)?,
            green: channel(self.green_position, self.green_size)?,
            blue: channel(self.blue_position, self.blue_size)?,
        })
    }
}

fn channel(position: u32, size: u32) -> Option<color_channel> {
    let position = u8::try_from(position).ok()?;
    let size = u8::try_from(size).ok()?;
    if position >= 32 || size == 0 || size > 16 || u16::from(position) + u16::from(size) > 32 {
        return None;
    }
    Some(color_channel { position, size })
}
