# Inspect the one-section LLD proof image. The build separately pins the
# executable's identity. This tool never loads code or resolves host symbols.
module anomalous.windows_x64.inspect

import nil.std.core
import nil.std.io
import nil.std.system
import nil.std.text

const block: i64 = 512
const text_rva: i64 = 4096

struct pe_layout
    raw: i64
    size: i64
    entry: i64
    handles: i64
    writes: i64
end struct

# Each caller proves its containing extent before reading any fields.
# The checked readers also reject a truncated input independently.
fn word(data: array<u8>, at: i64) -> i64
    return read_u16_le(data, at, data.len() as i64).unwrap_or(-1) as i64
end fn

fn dword(data: array<u8>, at: i64) -> i64
    return read_u32_le(data, at, data.len() as i64).unwrap_or(-1)
end fn

fn qword(data: array<u8>, at: i64) -> i64
    return read_i64_le(data, at, data.len() as i64).unwrap_or(-1)
end fn

fn ascii_z(data: array<u8>, at: i64, expected: text) -> bool
    let mut i: i64 = 0
    while i < expected.len()
        if (data[at + i] as i64) != byte_at(expected, i) then return false end if
        i = i + 1
    end while
    return data[at + i] == (0 as u8)
end fn

fn inspect_imports(data: array<u8>, dirs: i64, size: i64, entry: i64) -> Result<pe_layout, text>
    # Only the import directory (1) and import address table (12) exist.
    let mut index: i64 = 0
    while index < 16
        if index != 1 and index != 12 and qword(data, dirs + index * 8) != 0 then
            return Result.Error("unsupported_directory")
        end if
        index = index + 1
    end while
    let imports = dword(data, dirs + 8)
    let iat = dword(data, dirs + 96)
    if dword(data, dirs + 12) != 40 or dword(data, dirs + 100) != 24 then
        return Result.Error("directory_size")
    end if

    # LLD places one descriptor and a zero descriptor before the aligned
    # lookup table, IAT, two hint/name records, then the DLL string. Derive
    # each expected RVA here so no untrusted pointer can alias another field.
    let lookup = ((imports + 40 + 7) / 8) * 8
    let first = lookup + 24 + 24
    let second = first + 16
    let dll = second + 12
    if imports <= text_rva + entry or dll + 13 > text_rva + size then
        return Result.Error("import_extent")
    end if
    if iat != lookup + 24 then return Result.Error("iat_rva") end if

    let delta = block - text_rva
    let desc = delta + imports
    if dword(data, desc) != lookup or qword(data, desc + 4) != 0 or
        dword(data, desc + 12) != dll or dword(data, desc + 16) != iat then
        return Result.Error("import_descriptor")
    end if
    if qword(data, desc + 20) != 0 or qword(data, desc + 28) != 0 or dword(data, desc + 36) != 0 then
        return Result.Error("extra_dll")
    end if
    # Comparing all 64 bits also excludes ordinals, bound imports and
    # reserved high bits. Each table must have exactly two named entries.
    let mut table = delta + lookup
    while table <= delta + iat
        if qword(data, table) != first or qword(data, table + 8) != second or qword(data, table + 16) != 0 then
            return Result.Error("import_thunks")
        end if
        table = table + 24
    end while
    if not ascii_z(data, delta + dll, "KERNEL32.dll") then return Result.Error("dll_name") end if
    if word(data, delta + first) != 0 or word(data, delta + second) != 0 or
        not ascii_z(data, delta + first + 2, "GetStdHandle") or
        not ascii_z(data, delta + second + 2, "WriteFile") then
        return Result.Error("import_name")
    end if
    return Result.Ok(pe_layout {
        raw: block, size: size, entry: entry, handles: iat - text_rva, writes: iat - text_rva + 8
    })
end fn

fn inspect(data: array<u8>) -> Result<pe_layout, text>
    if data.len() != 2 * block then return Result.Error("file_extent") end if
    if word(data, 0) != 0x5a4d then return Result.Error("dos_magic") end if
    let pe = dword(data, 60)
    if pe < 64 or pe + 24 + 240 + 40 > block or dword(data, pe) != 0x4550 then
        return Result.Error("pe_header")
    end if
    # AMD64, one section, no COFF symbols, fixed executable with the
    # large-address-aware flag. No DLLs, PE32 or alternate architectures.
    if word(data, pe + 4) != 0x8664 or word(data, pe + 6) != 1 or qword(data, pe + 12) != 0 or
        word(data, pe + 20) != 240 or word(data, pe + 22) != 0x23 then
        return Result.Error("coff_profile")
    end if
    let opt = pe + 24
    if word(data, opt) != 0x20b or word(data, opt + 68) != 3 or word(data, opt + 70) != 0x8120 or
        qword(data, opt + 24) != 0x140000000 or dword(data, opt + 52) != 0 or
        dword(data, opt + 104) != 0 or dword(data, opt + 108) != 16 then
        return Result.Error("pe32_plus_profile")
    end if
    if dword(data, opt + 4) != block or qword(data, opt + 8) != 0 or dword(data, opt + 20) != text_rva or
        dword(data, opt + 32) != text_rva or dword(data, opt + 36) != block or
        dword(data, opt + 56) != 2 * text_rva or dword(data, opt + 60) != block then
        return Result.Error("image_layout")
    end if
    let section = opt + 240
    let size = dword(data, section + 8)
    if not ascii_z(data, section, ".text") or word(data, section + 6) != 0 or
        size == 0 or size > block or dword(data, section + 12) != text_rva or
        dword(data, section + 16) != block or dword(data, section + 20) != block or
        qword(data, section + 24) != 0 or dword(data, section + 32) != 0 or
        dword(data, section + 36) != 0x60000020 then
        return Result.Error("rx_section")
    end if
    let entry = dword(data, opt + 16) - text_rva
    if entry < 0 or entry >= size then return Result.Error("entry_rva") end if
    return inspect_imports(data, opt + 112, size, entry)
end fn

fn rejection(data: array<u8>) -> text
    match inspect(data)
        Result.Ok(_) -> return "accepted"
        Result.Error(reason) -> return reason
    end match
end fn

fn changed(data: array<u8>, at: i64, bits: i64, expected: text)
    let original = data[at]
    data[at] = ((original as i64) ^ bits) as u8
    let reason = rejection(data)
    data[at] = original
    if reason != expected then
        panic("windows_x64: byte " + Convert.i64_to_text(at) + " expected " + expected + " got " + reason)
    end if
end fn

fn self_test(data: array<u8>, layout: pe_layout)
    let empty: array<u8> = []
    if rejection(empty) != "file_extent" then panic("windows_x64: empty input") end if
    let pe = dword(data, 60)
    let opt = pe + 24
    let section = opt + 240
    let desc = block + dword(data, opt + 120) - text_rva
    let lookup = block + dword(data, desc) - text_rva
    let iat = block + layout.handles
    let first = block + qword(data, lookup) - text_rva
    let second = block + qword(data, lookup + 8) - text_rva
    let dll = block + dword(data, desc + 12) - text_rva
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
    changed(data, opt + 104, 1, "pe32_plus_profile")
    changed(data, opt + 70, 64, "pe32_plus_profile")
    changed(data, opt + 108, 1, "pe32_plus_profile")
    changed(data, opt + 36, 1, "image_layout")
    changed(data, opt + 56, 1, "image_layout")
    changed(data, section + 9, 4, "rx_section")
    changed(data, section + 20, 1, "rx_section")
    changed(data, section + 39, 128, "rx_section")
    changed(data, opt + 17, 16, "entry_rva")
    changed(data, opt + 112 + 9 * 8, 1, "unsupported_directory")
    changed(data, opt + 124, 1, "directory_size")
    changed(data, opt + 123, 128, "import_extent")
    changed(data, opt + 208, 8, "iat_rva")
    # Keep the DLL name in the raw block, but move its terminating NUL
    # one byte beyond the virtual extent that the guest will actually see.
    let length = data.len() as i64
    write_u32_le(data, section + 8, length, dll + 12 - block).unwrap()
    if rejection(data) != "import_extent" then panic("windows_x64: raw padding") end if
    write_u32_le(data, section + 8, length, layout.size).unwrap()
    changed(data, desc, 8, "import_descriptor")
    changed(data, desc + 12, 1, "import_descriptor")
    changed(data, desc + 16, 8, "import_descriptor")
    changed(data, desc + 39, 1, "extra_dll")
    changed(data, lookup + 7, 128, "import_thunks")
    changed(data, lookup + 16, 1, "import_thunks")
    changed(data, iat + 8, 1, "import_thunks")
    changed(data, iat + 16, 1, "import_thunks")
    changed(data, first + 2, 1, "import_name")
    changed(data, second + 11, 1, "import_name")
    changed(data, dll, 1, "dll_name")
    changed(data, dll + 12, 1, "dll_name")
    if rejection(data) != "accepted" then panic("windows_x64: fixture changed") end if
    println("windows_x64: PE inspection rejection tests passed")
end fn

fn run(data: array<u8>, run_tests: bool) -> i32
    match inspect(data)
        Result.Error(reason) ->
            write_error("windows_x64: rejected " + reason + "\n")
            return 1
        Result.Ok(layout) ->
            if run_tests then
                self_test(data, layout)
            else
                println(Convert.i64_to_text(layout.raw) + " " + Convert.i64_to_text(layout.size) + " " +
                    Convert.i64_to_text(layout.entry) + " " + Convert.i64_to_text(layout.handles) + " " +
                    Convert.i64_to_text(layout.writes))
            end if
            return 0
    end match
end fn

fn main() -> i32
    let run_tests = arg_count() == 2 and try_arg(0).unwrap_or("") == "--self-test"
    if not run_tests and arg_count() != 1 then
        write_error("Usage: inspect [--self-test] image.exe\n")
        return 2
    end if
    match read_regular_bytes(arg(arg_count() - 1), 2 * block)
        Result.Error(_) ->
            write_error("windows_x64: rejected unreadable_or_oversized_file\n")
            return 1
        Result.Ok(data) -> return run(data, run_tests)
    end match
end fn
