//! Explicit arguments and environment for a returning Darwin main. Both
//! boots and offline replay use one bounded snapshot of the caller's file.
use super::*;

const limit: usize = 512;
const event: &str = "kernel.darwin_application_test.process";

pub(super) struct input {
    bytes: Vec<u8>,
    digest: String,
    argc: usize,
    envc: usize,
}

fn counts(bytes: &[u8]) -> Result<(usize, usize), String> {
    if bytes.len() > limit
        || !bytes.ends_with(b"\n")
        || !bytes.iter().all(|b| matches!(b, b'\n' | 0x20..=0x7e))
    {
        return Err(
            "Darwin process input requires printable ASCII lines ending in LF within 512 bytes"
                .into(),
        );
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "invalid Darwin process input")?;
    let mut argc = 0;
    let mut names = Vec::new();
    for line in text.lines() {
        if let Some(arg) = line.strip_prefix("arg=") {
            if !names.is_empty() || argc == 8 || (argc == 0 && arg.is_empty()) {
                return Err("expected 1 to 8 Darwin arguments before the environment, with argv[0] nonempty".into());
            }
            argc += 1;
            continue;
        }
        let (name, _) = line
            .strip_prefix("env=")
            .and_then(|entry| entry.split_once('='))
            .ok_or("expected arg=VALUE or env=NAME=VALUE in Darwin process input")?;
        if names.len() == 8
            || name.is_empty()
            || names.contains(&name)
            || !name
                .bytes()
                .enumerate()
                .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
        {
            return Err(
                "expected at most 8 distinct Darwin environment names using shell identifiers"
                    .into(),
            );
        }
        names.push(name);
    }
    if argc == 0 {
        return Err("Darwin process input requires argv[0]".into());
    }
    Ok((argc, names.len()))
}

impl input {
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        let bytes = linux_process::read_bounded(path, limit as u64)?;
        let (argc, envc) = counts(&bytes)?;
        let digest = darwin_process::sha256(&bytes)?;
        Ok(Self {
            bytes,
            digest,
            argc,
            envc,
        })
    }

    pub(super) fn snapshot(&self, directory: &Path) -> Result<snapshot, String> {
        let mut data = discovery::descriptor(self.bytes.len(), &self.digest)?;
        data.extend_from_slice(&self.bytes);
        data.resize(40 + limit, 0);
        let path = directory.join(format!("process-{}.bin", std::process::id()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|e| format!("create Darwin process snapshot: {e}"))?;
        // Own only a file we created. Remove it even on a short write or a
        // failed QEMU launch. The original input is never modified.
        let owned = snapshot(path);
        file.write_all(&data)
            .map_err(|e| format!("write Darwin process snapshot: {e}"))?;
        Ok(owned)
    }
}

pub(super) struct snapshot(pub(super) PathBuf);

impl Drop for snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(super) fn check(expected: Option<&input>, record: &structured_record) -> Result<(), String> {
    let Some(input) = expected else {
        return if record_string(record, "event") == Some(event) {
            Err("unexpected Darwin process evidence".into())
        } else {
            Ok(())
        };
    };
    require_control_header(record, event, &["argc", "envc", "bytes", "sha256"])?;
    if required_string(record, event, "sha256")? != input.digest {
        return Err("Darwin process input mismatch".into());
    }
    require_number(record, event, "argc", input.argc as u64)?;
    require_number(record, event, "envc", input.envc as u64)?;
    require_number(record, event, "bytes", input.bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darwin_process_preserves_empty_values_spaces_and_equals_within_the_limits() {
        assert_eq!(counts(b"arg=x\n").unwrap(), (1, 0));
        assert_eq!(
            counts(b"arg=a b\narg=\narg= = \nenv=_K9=\nenv=_k9=a=b\n").unwrap(),
            (3, 2)
        );
        let args = "arg=x\n".repeat(8);
        let mut both = args.clone();
        for i in 0..8 {
            both.push_str(&format!("env=K{i}=\n"));
        }
        assert_eq!(counts(both.as_bytes()).unwrap(), (8, 8));
        assert!(counts(format!("{args}arg=9\n").as_bytes()).is_err());
        assert!(counts(format!("{both}env=K8=\n").as_bytes()).is_err());
        let full = format!("arg={}\n", "x".repeat(507));
        assert_eq!(counts(full.as_bytes()).unwrap(), (1, 0));
        assert!(counts(full.replace("arg=", "arg=y").as_bytes()).is_err());
    }

    #[test]
    fn darwin_process_rejects_missing_misordered_and_ambiguous_fields() {
        for bad in [
            "",
            "\n",
            "arg=x",
            "arg=\n",
            "arg=x\n\n",
            "arg=x\r\n",
            "arg=\t\n",
            "arg=x\0\n",
            "arg=é\n",
            "arg=\x7f\n",
            "env=X=1\n",
            "env=X=1\narg=x\n",
            "arg=x\nenv=X=1\narg=\n",
            "arg=x\nX=1\n",
            "arg=x\nenv=X\n",
            "arg=x\nenv==\n",
            "arg=x\nenv=0A=\n",
            "arg=x\nenv=A-B=\n",
            "arg=x\nenv=X=\nenv=X=2\n",
        ] {
            assert!(counts(bad.as_bytes()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn darwin_process_snapshots_the_read_bytes_and_rejects_substitutions() {
        let dir = env::temp_dir().join(format!("darwin-process-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("input");
        let original = b"arg=x\narg=\nenv=K=v\n";
        fs::write(&path, original).unwrap();
        let first = input::read(&path).unwrap();
        fs::write(&path, b"arg=y\narg=\nenv=K=v\n").unwrap();
        let other = input::read(&path).unwrap();
        let file = first.snapshot(&dir).unwrap();
        assert!(other.snapshot(&dir).is_err());
        let data = fs::read(&file.0).unwrap();
        assert_eq!(data.len(), 552);
        assert_eq!(data[..8], 19_u64.to_le_bytes());
        assert_eq!(
            data[8..40],
            discovery::descriptor(19, &first.digest).unwrap()[8..]
        );
        assert_eq!(&data[40..59], original);
        assert!(data[59..].iter().all(|b| *b == 0));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&file.0).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        let snapshot_path = file.0.clone();
        drop(file);
        assert!(!snapshot_path.exists());
        fs::write(&path, [0; 513]).unwrap();
        assert!(input::read(&path).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();

        let line = format!(
            r#"{{"schema":1,"event":"{event}","level":"info","argc":2,"envc":1,"bytes":19,"sha256":"{}"}}"#,
            first.digest
        );
        let parse = |text: &str| json_parser::new(text).parse_record().unwrap();
        let record = parse(&line);
        check(Some(&first), &record).unwrap();
        assert!(check(None, &record).is_err());
        assert_eq!(
            check(Some(&other), &record).unwrap_err(),
            "Darwin process input mismatch"
        );
        for bad in [
            line.replace("\"argc\":2", "\"argc\":1"),
            line.replace("\"envc\":1", "\"envc\":0"),
            line.replace("\"bytes\":19", "\"bytes\":18"),
            line.replace("\"bytes\":19,", ""),
            line.replace("\"bytes\":19", "\"bytes\":19,\"extra\":1"),
            line.replace(".process", ".held"),
        ] {
            assert!(check(Some(&first), &parse(&bad)).is_err());
        }
    }
}
