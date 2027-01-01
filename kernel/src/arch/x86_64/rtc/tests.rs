use super::*;

const leap_day: [u8; 7] = [0x59, 0x34, 0x12, 0x29, 2, 0x24, 0x20];

#[test]
fn decode_both_encodings_and_midnight_or_noon() {
    for mode in [0, 2, 4, 6] {
        let bcd = mode & 4 == 0;
        let mut raw = if bcd {
            leap_day
        } else {
            [59, 34, 12, 29, 2, 24, 20]
        };
        for h in 0..24 {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            let value = if mode & 2 != 0 { h } else { h12 };
            raw[2] = if bcd {
                (value / 10) << 4 | (value % 10)
            } else {
                value
            };
            if mode & 2 == 0 && h >= 12 {
                raw[2] |= 0x80;
            }
            let date = decode(mode, raw).unwrap();
            assert_eq!(
                (
                    date.year,
                    date.month,
                    date.day,
                    date.hour,
                    date.minute,
                    date.second
                ),
                (2024, 2, 29, h, 34, 59)
            );
            assert_eq!((date.binary, date.hour24), (!bcd, mode & 2 != 0));
        }
    }
}

#[test]
fn reject_bad_digits_impossible_dates_and_binary_overflow() {
    for (index, value) in [
        (0, 0x60),
        (1, 0x60),
        (2, 0x80),
        (2, 0x24),
        (3, 0),
        (3, 0x30),
        (4, 0),
        (4, 0x13),
        (5, 0x25),
        (6, 0xfa),
    ] {
        let mut raw = leap_day;
        raw[index] = value;
        assert!(decode(2, raw).is_err());
    }
    for index in 0..7 {
        let mut raw = leap_day;
        raw[index] = 0x1a;
        assert_eq!(decode(2, raw), Err("encoding"));
    }
    for h in [0, 13, 0x80, 0x8d] {
        assert!(decode(4, [0, 0, h, 1, 1, 1, 20]).is_err());
    }
    for (y, c) in [(0, 0), (0, 21), (0, 19), (100, 20), (24, 100)] {
        assert!(decode(6, [0, 0, 0, 29, 2, y, c]).is_err());
    }
    assert_eq!(decode(6, [0, 0, 0, 29, 2, 0, 20]).unwrap().year, 2000);
    assert_eq!(decode(6, [0, 0, 0, 1, 3, 0, 21]).unwrap().year, 2100);
    assert!(decode(6, [0, 0, 0, 31, 4, 0, 21]).is_err());
}

struct model {
    selected: u8,
    reads: usize,
    state: [u8; 128],
    tear: bool,
}

impl model {
    fn new() -> Self {
        let mut state = [0; 128];
        state[0xa] = 0x26;
        state[0xb] = 2;
        state[0xd] = 0x80;
        for (index, value) in [0, 2, 4, 7, 8, 9, 0x32].into_iter().zip(leap_day) {
            state[index] = value;
        }
        Self {
            selected: 0,
            reads: 0,
            state,
            tear: false,
        }
    }
}

impl ports for model {
    fn select(&mut self, index: u8) {
        assert_ne!(index & 0x80, 0);
        assert!(matches!(
            index & 0x7f,
            0 | 2 | 4 | 7 | 8 | 9 | 0xa | 0xb | 0xd | 0x32 | 0x7f
        ));
        self.selected = index;
    }

    fn data(&mut self) -> u8 {
        self.reads += 1;
        assert_ne!(self.selected, 0xff);
        if self.tear && self.selected == 0x84 {
            self.state[0] = 0;
            self.state[4] = 0x13;
            self.tear = false;
        }
        self.state[(self.selected & 0x7f) as usize]
    }
}

#[test]
fn retries_a_torn_second_then_parks_the_masked_selector() {
    let mut io = model::new();
    io.tear = true;
    let time = sample(&mut io).unwrap();
    assert_eq!((time.hour, time.second), (13, 0));
    assert!(io.reads > 28);
    assert_eq!(io.selected, 0xff);
}

#[test]
fn no_unbounded_polling_or_acknowledgements_on_failure() {
    for (reg, val, reason) in [
        (0xa, 0xa6, "unstable"),
        (0xa, 0x66, "rtc_stopped"),
        (0xb, 0x82, "rtc_stopped"),
        (0xd, 0, "battery"),
        (0xd, 0xff, "battery"),
        (0x32, 0xfa, "encoding"),
    ] {
        let mut io = model::new();
        io.state[reg] = val;
        assert_eq!(sample(&mut io), Err(reason));
        assert_eq!(io.selected, 0xff);
        if reason == "unstable" {
            assert_eq!(io.reads, attempts);
        }
    }
    let mut sample_n = 0;
    let valid = model::new().state;
    assert_eq!(
        stable(|index| {
            if index == 2 {
                sample_n += 1;
                return (sample_n % 2) as u8;
            }
            valid[index as usize]
        }),
        Err("unstable")
    );
    assert_eq!(sample_n, attempts);
}

#[test]
fn only_the_reviewed_century_index_with_a_present_rtc_is_admitted() {
    let q35 = [0x32, 2, 0, 0, 0xa5, 0x84, 0, 0];
    assert!(wired(q35));
    for index in [0, 0xc, 0x37, 0xb2, 0xff] {
        let mut other = q35;
        other[0] = index;
        assert!(!wired(other));
    }
    for (index, mask) in [(1, 0x20), (6, 0x10)] {
        let mut other = q35;
        other[index] |= mask;
        assert!(!wired(other));
    }
}
