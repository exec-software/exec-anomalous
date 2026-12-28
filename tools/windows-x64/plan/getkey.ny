# Ring-3 copy planner for the reviewed GetKey x64 release. Ny can read
# bounded file fields and emit spans. No callable address enters this task.
module anomalous.windows_x64.plan

@interop("host")
fn planner_dword(at: i64) -> i64
end fn

@interop("host")
fn planner_equal(at: i64, limit: i64, literal: text) -> i64
end fn

@interop("host")
fn planner_span(index: i64, source: i64, offset: i64, destination: i64, length: i64) -> i64
end fn

# The three 512-byte file blocks end at the certificate. Only initialized
# bytes within each block can contribute to the output. No section is RW.
fn check_section(at: i64, name: text, index: i64, length: i64, flags: i64) -> i64
    if planner_equal(at, at + 8, name) != 1 then return 0 end if
    if (planner_dword(at + 4) >> 16) != 0 then return 0 end if
    if planner_dword(at + 8) != length then return 0 end if
    if planner_dword(at + 12) != (index + 1) * 4096 then return 0 end if
    if planner_dword(at + 16) != 512 then return 0 end if
    if planner_dword(at + 20) != (index + 2) * 512 then return 0 end if
    if planner_dword(at + 24) != 0 then return 0 end if
    if planner_dword(at + 28) != 0 then return 0 end if
    if planner_dword(at + 32) != 0 then return 0 end if
    if planner_dword(at + 36) != flags then return 0 end if
    return 1
end fn

# The certificate table uses a file offset. It is never a mapped section.
fn check_directories(dirs: i64, rdata: i64, pdata: i64) -> i64
    let mut i: i64 = 0
    while i < 16
        let mut start: i64 = 0
        let mut length: i64 = 0
        if i == 1 then
            start = rdata + 56
            length = 40
        end if
        if i == 3 then
            start = pdata
            length = 12
        end if
        if i == 4 then
            start = 2560
            length = 7304
        end if
        if i == 12 then
            start = rdata
            length = 48
        end if
        if planner_dword(dirs + i * 8) != start then return 0 end if
        if planner_dword(dirs + i * 8 + 4) != length then return 0 end if
        i = i + 1
    end while
    if planner_dword(2560) != 7304 then return 0 end if
    if planner_dword(2564) != 0x20200 then return 0 end if
    return 1
end fn

# Binding indices are alphabetical. The PE's lookup order and its hints
# are independent of the binding table maintained by the receiver.
fn binding(at: i64, limit: i64) -> i64
    if planner_equal(at, limit, "ExitProcess") == 1 then return 0 end if
    if planner_equal(at, limit, "GetStdHandle") == 1 then return 1 end if
    if planner_equal(at, limit, "ReadFile") == 1 then return 2 end if
    if planner_equal(at, limit, "SetConsoleMode") == 1 then return 3 end if
    if planner_equal(at, limit, "WriteFile") == 1 then return 4 end if
    return -1
end fn

# Return five packed 3-bit binding indices. Keep the plan private until
# both full-width thunk tables and every name have passed validation.
fn imports(raw: i64, size: i64, rva: i64, desc: i64, iat: i64) -> i64
    let lookup = planner_dword(desc) - rva
    let dll = planner_dword(desc + 12) - rva
    if lookup != 96 then return -1 end if
    if dll != 216 then return -1 end if
    if planner_dword(desc + 4) != 0 then return -1 end if
    if planner_dword(desc + 8) != 0 then return -1 end if
    if planner_dword(desc + 16) != iat then return -1 end if
    if planner_equal(raw + dll, raw + size, "KERNEL32.dll") != 1 then return -1 end if
    let mut i: i64 = 0
    let mut seen: i64 = 0
    let mut slots: i64 = 0
    while i < 5
        # The descriptor following KERNEL32 must be entirely empty.
        if planner_dword(desc + 20 + i * 4) != 0 then return -1 end if
        let src = raw + lookup + i * 8
        let dst = raw + (iat - rva) + i * 8
        let name = planner_dword(src)
        if planner_dword(src + 4) != 0 then return -1 end if
        if planner_dword(dst) != name then return -1 end if
        if planner_dword(dst + 4) != 0 then return -1 end if
        # Skip the two-byte hint only within the .rdata name area. A
        # bound or ordinal import cannot pass the paired high-word checks.
        let offset = name - rva
        if (offset & 1) != 0 then return -1 end if
        if offset < lookup + 48 then return -1 end if
        if offset + 2 >= dll then return -1 end if
        let id = binding(raw + offset + 2, raw + dll)
        if id < 0 then return -1 end if
        let flag = (1 as i64) << id
        if (seen & flag) != 0 then return -1 end if
        seen = seen | flag
        slots = (slots << 3) | id
        i = i + 1
    end while
    if planner_dword(raw + lookup + 40) != 0 then return -1 end if
    if planner_dword(raw + lookup + 44) != 0 then return -1 end if
    if planner_dword(raw + 40) != 0 then return -1 end if
    if planner_dword(raw + 44) != 0 then return -1 end if
    return slots
end fn

fn main() -> i64
    # Only the admitted AMD64 PE32+ console profile fits the task.
    if (planner_dword(0) & 65535) != 0x5a4d then return 1 end if
    let pe = planner_dword(60)
    if pe != 208 then return 1 end if
    if planner_dword(pe) != 0x4550 then return 1 end if
    # Paired COFF words hold AMD64 and three sections, then the 240-byte
    # optional header size and fixed large-address-aware executable flags.
    if planner_dword(pe + 4) != 0x38664 then return 1 end if
    if planner_dword(pe + 12) != 0 then return 1 end if
    if planner_dword(pe + 16) != 0 then return 1 end if
    if planner_dword(pe + 20) != 0x2300f0 then return 1 end if
    let opt = pe + 24
    if (planner_dword(opt) & 65535) != 0x20b then return 2 end if
    if planner_dword(opt + 4) != 512 then return 2 end if
    if planner_dword(opt + 8) != 1024 then return 2 end if
    if planner_dword(opt + 12) != 0 then return 2 end if
    if planner_dword(opt + 20) != 4096 then return 2 end if
    if planner_dword(opt + 24) != 0x400000 then return 2 end if
    if planner_dword(opt + 28) != 0 then return 2 end if
    if planner_dword(opt + 32) != 4096 then return 2 end if
    if planner_dword(opt + 36) != 512 then return 2 end if
    if planner_dword(opt + 52) != 0 then return 2 end if
    if planner_dword(opt + 56) != 16384 then return 2 end if
    if planner_dword(opt + 60) != 1024 then return 2 end if
    if planner_dword(opt + 68) != 0x80000003 then return 2 end if
    if planner_dword(opt + 104) != 0 then return 2 end if
    if planner_dword(opt + 108) != 16 then return 2 end if

    let code = opt + 240
    let data = code + 40
    let pdata = data + 40
    if check_section(code, ".text", 0, 154, 0x60000020) != 1 then return 3 end if
    if check_section(data, ".rdata", 1, 230, 0x40000040) != 1 then return 3 end if
    if check_section(pdata, ".pdata", 2, 12, 0x40000040) != 1 then return 3 end if
    let entry = planner_dword(opt + 16)
    if entry != planner_dword(code + 12) then return 3 end if
    let raw = planner_dword(data + 20)
    let rva = planner_dword(data + 12)
    let size = planner_dword(data + 8)
    let dirs = opt + 112
    if check_directories(dirs, rva, planner_dword(pdata + 12)) != 1 then return 4 end if
    # The sole runtime-function record covers precisely the code bytes.
    # Validate this metadata but do not install an exception dispatcher.
    let runtime = planner_dword(pdata + 20)
    if planner_dword(runtime) != entry then return 4 end if
    if planner_dword(runtime + 4) != entry + 154 then return 4 end if
    if planner_dword(runtime + 8) != rva + 48 then return 4 end if
    if planner_dword(raw + 48) != 0x20601 then return 4 end if
    if planner_dword(raw + 52) != 0x30025206 then return 4 end if
    let desc = raw + (planner_dword(dirs + 8) - rva)
    let iat = planner_dword(dirs + 96)
    let mut slots = imports(raw, size, rva, desc, iat)
    if slots < 0 then return 5 end if

    # Source 0 is the file. Source 1 is an array of five binding words.
    # All offsets are in bytes and destinations are relative to the entry.
    if planner_span(0, 0, planner_dword(code + 20), 0, planner_dword(code + 8)) != 1 then return 6 end if
    let mut index: i64 = 5
    while index > 0
        let dst = iat - entry + (index - 1) * 8
        if planner_span(index, 1, (slots & 7) * 8, dst, 8) != 1 then return 6 end if
        slots = slots >> 3
        index = index - 1
    end while
    if planner_span(6, 0, raw + 40, rva - entry + 40, size - 40) != 1 then return 6 end if
    return 0
end fn
