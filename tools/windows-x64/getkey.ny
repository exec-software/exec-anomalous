# Inspect the existing x64 GetKey release. The separate whole-file hash
# pins the program. This reader does not run code or verify a signature.
module anomalous.windows_x64.getkey

import nil.std.core
import nil.std.io
import nil.std.system
import nil.std.text

const file_size: i64 = 9864
const text_raw: i64 = 1024
const rdata_raw: i64 = 1536
const pdata_raw: i64 = 2048
const certificate: i64 = 2560
const text_rva: i64 = 4096
const rdata_rva: i64 = 8192
const pdata_rva: i64 = 12288

fn word(data: array<u8>, at: i64) -> i64
    return read_u16_le(data, at, data.len() as i64).unwrap_or(-1) as i64
end fn

fn dword(data: array<u8>, at: i64) -> i64
    return read_u32_le(data, at, data.len() as i64).unwrap_or(-1)
end fn

fn qword(data: array<u8>, at: i64) -> i64
    return read_i64_le(data, at, data.len() as i64).unwrap_or(-1)
end fn

# Only fixed offsets in the checked header and .rdata extents reach here.
fn ascii_z(data: array<u8>, at: i64, name: text) -> bool
    let mut i: i64 = 0
    while i < name.len()
        if (data[at + i] as i64) != byte_at(name, i) then return false end if
        i = i + 1
    end while
    return data[at + i] == (0 as u8)
end fn

fn section(data: array<u8>, at: i64, name: text, raw: i64, size: i64, rva: i64, flags: i64) -> bool
    return ascii_z(data, at, name) and word(data, at + 6) == 0 and
        dword(data, at + 8) == size and dword(data, at + 12) == rva and
        dword(data, at + 16) == 512 and dword(data, at + 20) == raw and
        qword(data, at + 24) == 0 and dword(data, at + 32) == 0 and dword(data, at + 36) == flags
end fn

fn directory(data: array<u8>, dirs: i64, index: i64, start: i64, size: i64) -> bool
    let at = dirs + index * 8
    return dword(data, at) == start and dword(data, at + 4) == size
end fn

# The unbound IAT starts at .rdata, followed by unwind information,
# two import descriptors, the lookup table and the hint/name records.
# Check every bit of each thunk before using any file-provided address.
fn named_import(data: array<u8>, slot: i64, offset: i64, hint: i64, name: text) -> bool
    let at = rdata_raw + slot * 8
    return qword(data, at) == rdata_rva + offset and qword(data, at + 96) == rdata_rva + offset and
        word(data, rdata_raw + offset) == hint and ascii_z(data, rdata_raw + offset + 2, name)
end fn

# Return the first section header for reporting the three file ranges
# and their placement in the image. No RVA is treated as a file offset.
fn inspect(data: array<u8>) -> Result<i64, text>
    if data.len() != file_size then return Result.Error("file_extent") end if
    if word(data, 0) != 0x5a4d then return Result.Error("dos_magic") end if
    let pe = dword(data, 60)
    if pe != 208 or dword(data, pe) != 0x4550 then return Result.Error("pe_header") end if
    if word(data, pe + 4) != 0x8664 or word(data, pe + 6) != 3 or qword(data, pe + 12) != 0 or
        word(data, pe + 20) != 240 or word(data, pe + 22) != 0x23 then
        return Result.Error("coff_profile")
    end if
    let opt = pe + 24
    if word(data, opt) != 0x20b or qword(data, opt + 24) != 0x400000 or
        word(data, opt + 68) != 3 or word(data, opt + 70) != 0x8000 or
        dword(data, opt + 52) != 0 or dword(data, opt + 104) != 0 or dword(data, opt + 108) != 16 then
        return Result.Error("pe32_plus_profile")
    end if
    if dword(data, opt + 16) != text_rva then return Result.Error("entry_rva") end if
    if dword(data, opt + 4) != 512 or dword(data, opt + 8) != 1024 or dword(data, opt + 12) != 0 or
        dword(data, opt + 20) != text_rva or dword(data, opt + 32) != 4096 or dword(data, opt + 36) != 512 or
        dword(data, opt + 56) != 16384 or dword(data, opt + 60) != text_raw then
        return Result.Error("image_layout")
    end if
    let sections = opt + 240
    if not section(data, sections, ".text", text_raw, 154, text_rva, 0x60000020) or
        not section(data, sections + 40, ".rdata", rdata_raw, 230, rdata_rva, 0x40000040) or
        not section(data, sections + 80, ".pdata", pdata_raw, 12, pdata_rva, 0x40000040) then
        return Result.Error("section_layout")
    end if

    let dirs = opt + 112
    let mut i: i64 = 0
    while i < 16
        if i != 1 and i != 3 and i != 4 and i != 12 and qword(data, dirs + i * 8) != 0 then
            return Result.Error("unsupported_directory")
        end if
        i = i + 1
    end while
    if not directory(data, dirs, 1, rdata_rva + 56, 40) or not directory(data, dirs, 12, rdata_rva, 48) then
        return Result.Error("import_extent")
    end if
    # The certificate directory uses a file offset. Its one WIN_CERTIFICATE
    # consumes the remaining file bytes and stays outside the mapped image.
    let tail = file_size - certificate
    if not directory(data, dirs, 4, certificate, tail) or dword(data, certificate) != tail or
        word(data, certificate + 4) != 0x200 or word(data, certificate + 6) != 2 then
        return Result.Error("certificate_extent")
    end if
    # One RUNTIME_FUNCTION covers exactly .text. Its eight-byte unwind
    # record describes the push of RBX and the 48-byte stack allocation.
    if not directory(data, dirs, 3, pdata_rva, 12) or dword(data, pdata_raw) != text_rva or
        dword(data, pdata_raw + 4) != text_rva + 154 or dword(data, pdata_raw + 8) != rdata_rva + 48 or
        qword(data, rdata_raw + 48) != 0x3002520600020601 then
        return Result.Error("exception_table")
    end if
    let desc = rdata_raw + 56
    if dword(data, desc) != rdata_rva + 96 or qword(data, desc + 4) != 0 or
        dword(data, desc + 12) != rdata_rva + 216 or dword(data, desc + 16) != rdata_rva or
        not ascii_z(data, rdata_raw + 216, "KERNEL32.dll") then
        return Result.Error("import_descriptor")
    end if
    if qword(data, desc + 20) != 0 or qword(data, desc + 28) != 0 or dword(data, desc + 36) != 0 or
        qword(data, rdata_raw + 40) != 0 or qword(data, rdata_raw + 136) != 0 then
        return Result.Error("import_terminator")
    end if
    if not named_import(data, 0, 158, 938, "WriteFile") or not named_import(data, 1, 170, 689, "ReadFile") or
        not named_import(data, 2, 182, 772, "SetConsoleMode") or
        not named_import(data, 3, 200, 443, "GetStdHandle") or not named_import(data, 4, 144, 188, "ExitProcess") then
        return Result.Error("named_import")
    end if
    return Result.Ok(sections)
end fn

fn changed(data: array<u8>, at: i64, bits: i64, expected: text)
    let original = data[at]
    data[at] = ((original as i64) ^ bits) as u8
    let result = inspect(data)
    data[at] = original
    match result
        Result.Ok(_) -> panic("getkey: accepted mutation at " + Convert.i64_to_text(at))
        Result.Error(reason) ->
            if reason != expected then
                panic("getkey: byte " + Convert.i64_to_text(at) + " expected " + expected + " got " + reason)
            end if
    end match
end fn

fn self_test(data: array<u8>, sections: i64)
    let empty: array<u8> = []
    match inspect(empty)
        Result.Ok(_) -> panic("getkey: empty input accepted")
        Result.Error(reason) -> if reason != "file_extent" then panic("getkey: empty input") end if
    end match
    let pe = dword(data, 60)
    let opt = pe + 24
    let dirs = opt + 112
    changed(data, 0, 1, "dos_magic")
    changed(data, 63, 128, "pe_header")
    changed(data, pe, 1, "pe_header")
    changed(data, pe + 4, 1, "coff_profile")
    changed(data, pe + 6, 1, "coff_profile")
    changed(data, pe + 20, 1, "coff_profile")
    changed(data, pe + 23, 32, "coff_profile")
    changed(data, opt + 1, 3, "pe32_plus_profile")
    changed(data, opt + 24, 1, "pe32_plus_profile")
    changed(data, opt + 68, 1, "pe32_plus_profile")
    changed(data, opt + 108, 1, "pe32_plus_profile")
    changed(data, opt + 16, 1, "entry_rva")
    changed(data, opt + 32, 1, "image_layout")
    changed(data, opt + 36, 1, "image_layout")
    changed(data, opt + 56, 1, "image_layout")
    changed(data, opt + 60, 1, "image_layout")
    let mut at = sections
    while at < sections + 120
        changed(data, at, 1, "section_layout")
        changed(data, at + 8, 1, "section_layout")
        changed(data, at + 12, 1, "section_layout")
        changed(data, at + 16, 1, "section_layout")
        changed(data, at + 20, 1, "section_layout")
        changed(data, at + 39, 128, "section_layout")
        at = at + 40
    end while
    changed(data, dirs + 9 * 8, 1, "unsupported_directory")
    changed(data, dirs + 8, 1, "import_extent")
    changed(data, dirs + 96, 8, "import_extent")
    changed(data, dirs + 100, 8, "import_extent")
    changed(data, dirs + 32, 8, "certificate_extent")
    changed(data, dirs + 36, 8, "certificate_extent")
    changed(data, certificate, 8, "certificate_extent")
    changed(data, certificate + 6, 1, "certificate_extent")
    changed(data, dirs + 24, 1, "exception_table")
    changed(data, pdata_raw + 4, 1, "exception_table")
    changed(data, pdata_raw + 8, 1, "exception_table")
    changed(data, rdata_raw + 48, 1, "exception_table")
    changed(data, rdata_raw + 56, 8, "import_descriptor")
    changed(data, rdata_raw + 72, 8, "import_descriptor")
    changed(data, rdata_raw + 228, 1, "import_descriptor")
    changed(data, rdata_raw + 76, 1, "import_terminator")
    changed(data, rdata_raw + 40, 1, "import_terminator")
    changed(data, rdata_raw + 136, 1, "import_terminator")
    at = rdata_raw
    while at < rdata_raw + 40
        changed(data, at + 7, 128, "named_import")
        changed(data, at + 96, 1, "named_import")
        let name = rdata_raw + qword(data, at) - rdata_rva
        changed(data, name + 2, 1, "named_import")
        at = at + 8
    end while
    inspect(data).unwrap()
    println("getkey: PE inspection rejection tests passed")
end fn

fn field(data: array<u8>, at: i64) -> text
    return Convert.i64_to_text(dword(data, at))
end fn

fn run(data: array<u8>, run_tests: bool) -> i32
    match inspect(data)
        Result.Error(reason) ->
            write_error("getkey: rejected " + reason + "\n")
            return 1
        Result.Ok(s) ->
            if run_tests then
                self_test(data, s)
            else
                # Report raw offset and initialized length per section, then all RVAs.
                println(field(data, s + 20) + " " + field(data, s + 8) + " " +
                    field(data, s + 60) + " " + field(data, s + 48) + " " +
                    field(data, s + 100) + " " + field(data, s + 88) + " " +
                    field(data, s + 12) + " " + field(data, s + 52) + " " + field(data, s + 92))
            end if
            return 0
    end match
end fn

fn main() -> i32
    let run_tests = arg_count() == 2 and try_arg(0).unwrap_or("") == "--self-test"
    if not run_tests and arg_count() != 1 then
        write_error("Usage: getkey [--self-test] image.exe\n")
        return 2
    end if
    match read_regular_bytes(arg(arg_count() - 1), file_size)
        Result.Error(_) ->
            write_error("getkey: rejected unreadable_or_oversized_file\n")
            return 1
        Result.Ok(data) -> return run(data, run_tests)
    end match
end fn
