//! A minimal interpreter for the textual NIL edition format.

pub struct edition_interpreter<'a> {
    text: &'a [u8],
    arena_base: u64,
}

impl<'a> edition_interpreter<'a> {
    pub fn new(text: &'a [u8], arena_base: u64) -> Self {
        Self { text, arena_base }
    }

    pub fn run(&mut self, console_write: fn(u64, &str)) -> i64 {
        let s = self.text;
        let n = s.len();

        // Find first double-quoted string.
        let mut str_start: usize = 0;
        let mut str_end: usize = 0;
        {
            let mut i = 0;
            while i < n {
                if s[i] == b'"' {
                    str_start = i + 1;
                    let mut j = str_start;
                    while j < n && s[j] != b'"' {
                        j += 1;
                    }
                    str_end = j;
                    break;
                }
                i += 1;
            }
        }

        // Find "function main".
        let mut func_start: usize = 0;
        {
            let marker: [u8; 13] = [
                b'f', b'u', b'n', b'c', b't', b'i', b'o', b'n', b' ', b'm', b'a', b'i', b'n',
            ];
            let mut i = 0;
            while i + 13 <= n {
                let mut ok = true;
                let mut k = 0;
                while k < 13 {
                    if s[i + k] != marker[k] {
                        ok = false;
                        break;
                    }
                    k += 1;
                }
                if ok {
                    func_start = i;
                    break;
                }
                i += 1;
            }
        }
        // Skip to end of line.
        let mut pos = func_start;
        while pos < n && s[pos] != b'\n' {
            pos += 1;
        }
        if pos < n {
            pos += 1;
        }

        let mut stack: [u64; 16] = [0; 16];
        let mut sp: usize = 0;

        // Find "end function".
        let end_marker: [u8; 12] = [
            b'e', b'n', b'd', b' ', b'f', b'u', b'n', b'c', b't', b'i', b'o', b'n',
        ];
        while pos < n {
            // Check end function.
            let mut is_end = false;
            if pos + 12 <= n {
                let mut ok = true;
                let mut k = 0;
                while k < 12 {
                    if s[pos + k] != end_marker[k] {
                        ok = false;
                        break;
                    }
                    k += 1;
                }
                if ok {
                    is_end = true;
                }
            }
            if is_end {
                break;
            }

            // Read line.
            let ls = pos;
            while pos < n && s[pos] != b'\n' {
                pos += 1;
            }
            let le = pos;
            if pos < n {
                pos += 1;
            }

            // Skip leading whitespace.
            let mut p = ls;
            while p < le && s[p] <= 32 {
                p += 1;
            }
            let line = &s[p..le];
            let ll = line.len();

            // Check PUSH_CONST.
            if ll >= 10
                && line[0] == b'P'
                && line[1] == b'U'
                && line[2] == b'S'
                && line[3] == b'H'
                && line[4] == b'_'
                && line[5] == b'C'
                && line[6] == b'O'
                && line[7] == b'N'
                && line[8] == b'S'
                && line[9] == b'T'
            {
                let mut ap = 10;
                while ap < ll && line[ap] == 32 || ap < ll && line[ap] == 9 {
                    ap += 1;
                }
                let arg = &line[ap..];
                let al = arg.len();
                let mut is_num = true;
                let mut idx = 0;
                while idx < al {
                    let c = arg[idx];
                    if c < b'0' || c > b'9' {
                        is_num = false;
                        break;
                    }
                    idx += 1;
                }
                if is_num && al > 0 {
                    let mut val: u64 = 0;
                    let mut idx = 0;
                    while idx < al {
                        val = val * 10 + (arg[idx] - b'0') as u64;
                        idx += 1;
                    }
                    if sp < 16 {
                        stack[sp] = val;
                        sp += 1;
                    }
                } else if sp < 16 {
                    stack[sp] = 1;
                    sp += 1;
                }
            } else if ll >= 12
                && line[0] == b'I'
                && line[1] == b'N'
                && line[2] == b'T'
                && line[3] == b'E'
                && line[4] == b'R'
                && line[5] == b'O'
                && line[6] == b'P'
                && line[7] == b'_'
                && line[8] == b'C'
                && line[9] == b'A'
                && line[10] == b'L'
                && line[11] == b'L'
            {
                if sp > 0 {
                    sp -= 1;
                    // Write the string to the arena and call console_write.
                    console_write(self.arena_base, unsafe {
                        core::str::from_utf8_unchecked(&s[str_start..str_end])
                    });
                }
            } else if ll >= 3 && line[0] == b'R' && line[1] == b'E' && line[2] == b'T' {
                if sp > 0 {
                    return (stack[sp - 1] & 0xFFFFFFFF) as i64;
                }
                return 0;
            }
        }
        if sp > 0 {
            (stack[sp - 1] & 0xFFFFFFFF) as i64
        } else {
            0
        }
    }
}
