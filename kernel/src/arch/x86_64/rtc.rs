//! ADR 0405. Read one stable civil date on the admitted q35 fixture.
//! No clock selection, interrupt acknowledgement or CMOS data write.

#[cfg(not(test))]
mod hardware;
#[cfg(not(test))]
pub(super) use hardware::report;
#[cfg(test)]
mod tests;

const century: u8 = 0x32;
const status_a: u8 = 0x0a;
const status_b: u8 = 0x0b;
const status_d: u8 = 0x0d;
const mask_nmi: u8 = 0x80;
const attempts: usize = 2048;

type result<T> = Result<T, &'static str>;

trait ports {
    fn select(&mut self, index: u8);
    fn data(&mut self) -> u8;
}

#[derive(Debug, Eq, PartialEq)]
struct calendar {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    binary: bool,
    hour24: bool,
}

fn decode(mode: u8, raw: [u8; 7]) -> result<calendar> {
    let binary = mode & 4 != 0;
    let hour24 = mode & 2 != 0;
    let number = |byte: u8| {
        if binary {
            Ok(byte)
        } else if byte >> 4 <= 9 && byte & 15 <= 9 {
            Ok((byte >> 4) * 10 + (byte & 15))
        } else {
            Err("encoding")
        }
    };
    let [second, minute, hour, day, month, year, hundreds] = raw;
    let (hundreds, year) = (number(hundreds)?, number(year)?);
    if hundreds > 99 || year > 99 {
        return Err("calendar");
    }
    let year = u16::from(hundreds) * 100 + u16::from(year);
    let hour = if hour24 {
        number(hour)?
    } else {
        let h = number(hour & 0x7f)?;
        if !(1..=12).contains(&h) {
            return Err("calendar");
        }
        h % 12 + if hour & 0x80 != 0 { 12 } else { 0 }
    };
    let (second, minute, day, month) = (
        number(second)?,
        number(minute)?,
        number(day)?,
        number(month)?,
    );
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        2 => 28 + u8::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return Err("calendar"),
    };
    if year == 0 || !(1..=days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return Err("calendar");
    }
    Ok(calendar {
        year,
        month,
        day,
        hour,
        minute,
        second,
        binary,
        hour24,
    })
}

fn stable(mut read: impl FnMut(u8) -> u8) -> result<calendar> {
    let mut previous = None;
    for _ in 0..attempts {
        let divider = read(status_a);
        if divider & 0x80 != 0 {
            previous = None;
            core::hint::spin_loop();
            continue;
        }
        let mode = read(status_b);
        if divider & 0x70 != 0x20 || mode & 0x80 != 0 {
            return Err("rtc_stopped");
        }
        if read(status_d) != 0x80 {
            return Err("battery");
        }
        let raw = [0, 2, 4, 7, 8, 9, century].map(&mut read);
        if read(status_d) != 0x80 {
            return Err("battery");
        }
        if read(0) != raw[0] || read(status_b) != mode || read(status_a) != divider {
            previous = None;
            continue;
        }
        if previous == Some((mode, raw)) {
            return decode(mode, raw);
        }
        previous = Some((mode, raw));
    }
    Err("unstable")
}

fn sample(io: &mut impl ports) -> result<calendar> {
    let outcome = stable(|index| {
        io.select(mask_nmi | index);
        io.data()
    });
    // QEMU returns 0xff from the write-only selector. Threshold read it,
    // set bit 7 and wrote it back. Reproduce that request on every exit.
    io.select(0xff);
    outcome
}

/// The checksummed FADT supplies CENTURY, IAPC_BOOT_ARCH and Flags at
/// offsets 108, 109 and 112. Never guess a century or follow another index.
fn wired(bytes: [u8; 8]) -> bool {
    bytes[0] == century && bytes[1] & (1 << 5) == 0 && bytes[6] & (1 << 4) == 0
}
