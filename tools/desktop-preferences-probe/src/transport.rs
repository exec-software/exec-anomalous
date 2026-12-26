//! Test-only Linux x86-64 pipe adapter. The probe never opens a file and
//! the surrounding xtask holds the independent reference replies.
use core::arch::{asm, global_asm};

global_asm!(include_str!("entry.S"));

pub(super) fn exit(status: usize) -> ! {
    // SAFETY: Single-threaded Linux test process. exit does not return.
    unsafe { asm!("syscall", in("rax") 60usize, in("rdi") status, options(noreturn, nostack)) }
}

fn read(bytes: &mut [u8]) -> usize {
    loop {
        let result: isize;
        // SAFETY: stdin can fill at most the live, exclusively borrowed slice.
        unsafe {
            asm!("syscall", inlateout("rax") 0usize => result, in("rdi") 0usize,
                in("rsi") bytes.as_mut_ptr(), in("rdx") bytes.len(),
                out("rcx") _, out("r11") _, options(nostack));
        }
        match result {
            -4 => continue, // EINTR
            ..0 => exit(2),
            n => return n as usize,
        }
    }
}

pub(super) fn read_exact(mut bytes: &mut [u8]) {
    while !bytes.is_empty() {
        let n = read(bytes);
        if n == 0 {
            exit(2);
        }
        bytes = &mut bytes[n..];
    }
}

pub(super) fn require_end() {
    if read(&mut [0]) != 0 {
        exit(2);
    }
}

// SAFETY: The stub calls this after probe_run returns. Only the reply
// page is borrowed again, on the original process stack.
#[unsafe(no_mangle)]
extern "C" fn probe_finish(reply: &mut [u8; super::page], touched: usize) -> ! {
    reply[36..40].copy_from_slice(&(touched as u32).to_le_bytes());
    let length = u32::from_le_bytes(reply[20..24].try_into().unwrap()) as usize;
    let mut bytes = &reply[..super::report_bytes + length];
    while !bytes.is_empty() {
        let result: isize;
        // SAFETY: stdout reads only the checked header and the published body.
        unsafe {
            asm!("syscall", inlateout("rax") 1usize => result, in("rdi") 1usize,
                in("rsi") bytes.as_ptr(), in("rdx") bytes.len(),
                out("rcx") _, out("r11") _, options(nostack));
        }
        match result {
            -4 => continue,
            ..=0 => exit(2),
            n => bytes = &bytes[n as usize..],
        }
    }
    exit(0)
}
