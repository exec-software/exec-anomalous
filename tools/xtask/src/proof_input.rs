//! Host inputs used when checking captured guest evidence.
//! Profile-specific limits still take precedence over the general log budget.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read},
    path::Path,
};

const log_budget: usize = 16 * 1024 * 1024;

pub(super) fn open(path: &Path) -> io::Result<File> {
    // Follow regular-file symlinks, but don't attempt to open a device or pipe.
    // Validate the descriptor too, since the path can change during open.
    let regular = |metadata: fs::Metadata| {
        if metadata.is_file() {
            Ok(())
        } else {
            Err(io::Error::new(
                ErrorKind::InvalidInput,
                "expected a regular file",
            ))
        }
    };
    regular(fs::metadata(path)?)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK in the Linux x86-64 and AArch64 ABI. If a pipe replaced
        // the file, open must return before we can check the descriptor.
        options.custom_flags(0o4000);
    }
    let file = options.open(path)?;
    regular(file.metadata()?)?;
    Ok(file)
}

pub(super) fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let file = open(path)?;
    let length = file.metadata()?.len();
    if length > limit as u64 {
        return Err(over_budget());
    }
    // Always cap the actual read as well. The file can grow after stat.
    read_bytes(file, limit)
}

fn over_budget() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "input exceeds its byte limit")
}

fn read_bytes(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let bound = (limit as u64)
        .checked_add(1)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "invalid byte limit"))?;
    let mut bytes = Vec::new();
    reader.take(bound).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(over_budget());
    }
    Ok(bytes)
}

pub(super) fn text(path: &Path, limit: usize) -> io::Result<String> {
    String::from_utf8(read(path, limit)?)
        .map_err(|_| io::Error::new(ErrorKind::InvalidData, "input is not valid UTF-8"))
}

pub(super) fn transcript(path: impl AsRef<Path>) -> io::Result<String> {
    text(path.as_ref(), log_budget)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_one_extra_byte_even_if_the_source_keeps_growing() {
        let mut input = b"abcdef".as_slice();
        assert_eq!(
            read_bytes(&mut input, 3).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        assert_eq!(input, b"ef");
        assert_eq!(read_bytes(input, 2).unwrap(), b"ef");
        assert!(read_bytes(io::empty(), 0).unwrap().is_empty());
    }
}
