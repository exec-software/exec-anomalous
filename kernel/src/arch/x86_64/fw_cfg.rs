//! QEMU boot file directory shared by the source and Darwin controllers.
//! Only the sole BSP may use the ports before task publication, with
//! interrupts excluded. No writes to the data port or DMA.
use core::arch::asm;

pub(super) const directory_capacity: u32 = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum file_error {
    signature,
    revision,
    directory_count,
    directory_entry,
    duplicate_entry,
    missing_entry,
    size,
}

pub(super) trait firmware_ports {
    fn select(&mut self, selector: u16);
    fn read_byte(&mut self) -> u8;
    fn read_bytes(&mut self, output: &mut [u8]) {
        for byte in output {
            *byte = self.read_byte();
        }
    }
}

pub(super) struct hardware_ports;
impl firmware_ports for hardware_ports {
    fn select(&mut self, selector: u16) {
        // SAFETY: Private adapter exists only inside the privileged import's
        // exclusive fw_cfg contract. No write-mode selectors are admitted.
        unsafe {
            asm!("out dx, ax", in("dx") 0x510u16, in("ax") selector,
            options(nomem, nostack, preserves_flags));
        }
    }
    fn read_byte(&mut self) -> u8 {
        let byte: u8;
        // SAFETY: Same exclusive read-only interface; no data OUT or DMA.
        unsafe {
            asm!("in al, dx", in("dx") 0x511u16, out("al") byte,
            options(nomem, nostack, preserves_flags));
        }
        byte
    }
    #[cfg(feature = "native_renderer_preferences_test")]
    fn read_bytes(&mut self, output: &mut [u8]) {
        // SAFETY: The exclusive firmware stream has already checked the full
        // transfer length. Read exactly that many consecutive bytes from the
        // data port into this writable kernel buffer. DF is clear on return.
        unsafe {
            asm!(
                "cld",
                "rep insb",
                in("dx") 0x511u16,
                inout("rdi") output.as_mut_ptr() => _,
                inout("rcx") output.len() => _,
                options(nostack),
            );
        }
    }
}

fn read_array<const N: usize>(ports: &mut impl firmware_ports) -> [u8; N] {
    let mut bytes = [0; N];
    for byte in &mut bytes {
        *byte = ports.read_byte();
    }
    bytes
}

pub(super) struct directory_scan {
    remaining: u32,
    expected_length: u64,
    selected: Option<u16>,
    name: &'static [u8],
}

impl directory_scan {
    pub(super) fn new(
        count: u32,
        expected_length: u64,
        name: &'static [u8],
    ) -> Result<Self, file_error> {
        if count > directory_capacity {
            return Err(file_error::directory_count);
        }
        Ok(Self {
            remaining: count,
            expected_length,
            selected: None,
            name,
        })
    }

    pub(super) fn observe(&mut self, entry: &[u8; 64]) -> Result<(), file_error> {
        if self.remaining == 0 {
            return Err(file_error::directory_count);
        }
        let name = &entry[8..];
        let end = name
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(file_error::directory_entry)?;
        if end == 0 || entry[6..8] != [0; 2] {
            return Err(file_error::directory_entry);
        }
        if &name[..end] == self.name {
            if self.selected.is_some() {
                return Err(file_error::duplicate_entry);
            }
            let length = u64::from(u32::from_be_bytes(entry[..4].try_into().unwrap()));
            let selector = u16::from_be_bytes(entry[4..6].try_into().unwrap());
            if length != self.expected_length {
                return Err(file_error::size);
            }
            if !(0x20..0x4000).contains(&selector) || name[end..].iter().any(|byte| *byte != 0) {
                return Err(file_error::directory_entry);
            }
            self.selected = Some(selector);
        }
        self.remaining -= 1;
        Ok(())
    }

    pub(super) fn finish(self) -> Result<u16, file_error> {
        if self.remaining != 0 {
            return Err(file_error::directory_count);
        }
        self.selected.ok_or(file_error::missing_entry)
    }
}

pub(super) fn select_file(
    ports: &mut impl firmware_ports,
    expected_length: u64,
    name: &'static [u8],
) -> Result<(), file_error> {
    ports.select(0);
    if read_array::<4>(ports) != *b"QEMU" {
        return Err(file_error::signature);
    }
    ports.select(1);
    if u32::from_le_bytes(read_array(ports)) & 1 == 0 {
        return Err(file_error::revision);
    }
    ports.select(0x19);
    let count = u32::from_be_bytes(read_array(ports));
    let mut scan = directory_scan::new(count, expected_length, name)?;
    for _ in 0..count {
        scan.observe(&read_array(ports))?;
    }
    ports.select(scan.finish()?);
    Ok(())
}
