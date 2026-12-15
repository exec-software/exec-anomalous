//! Decode the single console-and-zero-return form in the native smoke fixture.

pub(super) const offset: usize = 512;
pub(super) const fixture: &[u8] = include_bytes!("../fixtures/hello.nil");
pub(super) const maximum_line_bytes: usize = 64;

pub(super) fn run(edition: &[u8]) -> Option<&[u8]> {
    let line = edition
        .strip_prefix(b"# NIL Textual Module\nmodule root\n\nconst S1 = \"")?
        .strip_suffix(b"\"\n\nfunction main -> i32:\n    PUSH_CONST_STR S1\n    INTEROP_CALL intrinsic console.writeln 1 void\n    PUSH_CONST 0\n    CAST i32\n    RET\nend function\n")?;
    (line.len() < maximum_line_bytes).then_some(line)
}
