//! Scoped file requests over an explicit host provider.

use super::{error, text_arena, text_span, value};
use crate::{decode_text, file_error, file_provider, file_request, file_scope};
use anomalous_program_flow::file_time_form;

/// Maximum file operations attempted in one execution.
pub const maximum_file_requests: usize = 128;
/// Maximum bytes of content in one file write.
pub const maximum_file_write_bytes: usize = 4_096;
/// Maximum cumulative content bytes attempted in one execution.
pub const maximum_file_total_write_bytes: usize = 65_536;

const source_unavailable: &str = "file: no scoped provider is available";
const outside_scope: &str = "file: path is outside the authorized scope";
const write_too_large: &str = "file.write_text: content exceeds the 4096-byte scope limit";

pub(super) type scoped_provider<'a> = (file_scope<'a>, &'a mut dyn file_provider);

// Both NIL variants retain an ordinary operand. An execution error halts the run.
type reply<'a> = Result<value<'a>, value<'a>>;

pub(super) struct requests<'a> {
    file: Option<scoped_provider<'a>>,
    identity: [u8; 32],
    attempts: usize,
    write_bytes: usize,
}

impl<'a> requests<'a> {
    pub(super) const fn new(file: Option<scoped_provider<'a>>, identity: [u8; 32]) -> Self {
        Self {
            file,
            identity,
            attempts: 0,
            write_bytes: 0,
        }
    }

    pub(super) fn request<'edition>(
        &mut self,
        form: file_time_form,
        path: value<'edition>,
        contents: Option<value<'edition>>,
        text: &mut text_arena,
    ) -> Result<(u8, value<'edition>), error> {
        let Some((scope, _)) = self.file.as_ref() else {
            return Ok((1, value::text(source_unavailable)));
        };
        let scope = *scope;
        if !text.matches_bytes(path, scope.leaf().as_bytes())? {
            return Ok((1, value::text(outside_scope)));
        }
        let reply = match form {
            file_time_form::modified_at => self
                .call(0, |file, request| file.modified_at(request))?
                .map(value::integer)
                .map_err(|_| value::text("file.modified_at: the file has no readable timestamp")),
            file_time_form::size => self
                .call(0, |file, request| file.size(request))?
                .map_err(|failure| value::text(system_message(failure)))
                .and_then(|size| {
                    i64::try_from(size)
                        .map(value::integer)
                        .map_err(|_| value::text("file.size: size exceeds i64"))
                }),
            file_time_form::write_text => {
                self.write(scope, contents.ok_or(error::invalid_state)?, text)?
            }
            file_time_form::delete => match self.call(0, |file, request| file.delete(request))? {
                Ok(removed) => Ok(value::boolean(removed)),
                Err(file_error::not_found) => Ok(value::boolean(false)),
                Err(failure) => Err(value::text(system_message(failure))),
            },
        };
        // Admission binds the ordered Ok and Error tags to the exact type.
        Ok(match reply {
            Ok(payload) => (0, payload),
            Err(message) => (1, message),
        })
    }

    fn call<T>(
        &mut self,
        write_bytes: usize,
        perform: impl FnOnce(&mut dyn file_provider, file_request<'_>) -> Result<T, file_error>,
    ) -> Result<Result<T, file_error>, error> {
        let (scope, file) = self.file.as_mut().ok_or(error::invalid_state)?;
        if self.attempts == maximum_file_requests
            || write_bytes > maximum_file_total_write_bytes - self.write_bytes
        {
            return Err(error::file_limit);
        }
        self.attempts += 1;
        self.write_bytes += write_bytes;
        let request = file_request {
            edition_identity: self.identity,
            sequence: self.attempts,
            leaf: scope.leaf(),
        };
        Ok(perform(*file, request))
    }

    fn write<'edition>(
        &mut self,
        scope: file_scope<'_>,
        contents: value<'edition>,
        text: &mut text_arena,
    ) -> Result<reply<'edition>, error> {
        let length = text.length(contents)?;
        if length > maximum_file_write_bytes {
            return Ok(Err(value::text(write_too_large)));
        }
        let mut buffer = [0; maximum_file_write_bytes];
        let bytes = match contents {
            value::computed_text(span) => text.bytes(span)?,
            value::text(literal) => {
                let mut cursor = 0;
                decode_text(literal, |decoded| {
                    let end = cursor + decoded.len();
                    buffer
                        .get_mut(cursor..end)
                        .ok_or(error::invalid_state)?
                        .copy_from_slice(decoded);
                    cursor = end;
                    Ok(())
                })?;
                if cursor != length {
                    return Err(error::invalid_state);
                }
                &buffer[..length]
            }
            _ => return Err(error::invalid_state),
        };
        let failure = match self.call(length, |file, request| file.write_text(request, bytes))? {
            Ok(()) => return Ok(Ok(value::boolean(true))),
            Err(file_error::write_failed) => b"Write failed: ".as_slice(),
            Err(_) => b"Cannot write: ".as_slice(),
        };
        let leaf = scope.leaf().as_bytes();
        let length = failure.len() + leaf.len();
        let start = text.used;
        let end = start + length;
        let output = text.storage.get_mut(start..end).ok_or(error::text_limit)?;
        let (prefix, name) = output.split_at_mut(failure.len());
        prefix.copy_from_slice(failure);
        name.copy_from_slice(leaf);
        text.used = end;
        Ok(Err(value::computed_text(text_span::new(start, length))))
    }
}

fn system_message(failure: file_error) -> &'static str {
    match failure {
        file_error::not_found => "No such file or directory",
        file_error::refused => "Permission denied",
        file_error::write_failed => "Input/output error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct source {
        writes: usize,
    }

    impl file_provider for source {
        fn modified_at(&mut self, _: file_request<'_>) -> Result<i64, file_error> {
            unreachable!()
        }

        fn size(&mut self, _: file_request<'_>) -> Result<u64, file_error> {
            unreachable!()
        }

        fn write_text(
            &mut self,
            request: file_request<'_>,
            contents: &[u8],
        ) -> Result<(), file_error> {
            self.writes += 1;
            assert_eq!(request.edition_identity(), [7; 32]);
            assert_eq!(request.sequence(), self.writes);
            assert_eq!(request.leaf(), "bound\".txt");
            assert_eq!(contents, &[0]);
            Ok(())
        }

        fn delete(&mut self, _: file_request<'_>) -> Result<bool, file_error> {
            unreachable!()
        }
    }

    #[test]
    fn scope_matches_decoded_leaves_and_checks_budgets_before_dispatch() {
        for leaf in ["", ".", "..", "../bound.txt", "dir\\leaf", "C:leaf", "a\0b"] {
            assert!(file_scope::new(leaf).is_none());
        }
        let scope = file_scope::new("bound\".txt").unwrap();
        let path = value::text(r#"bound\".txt"#);
        let mut text = text_arena::new();
        let contents = Some(value::computed_text(text.byte(0).unwrap()));
        let mut source = source::default();
        let mut requests = requests::new(Some((scope, &mut source)), [7; 32]);
        let write = file_time_form::write_text;
        assert!(matches!(
            requests.request(write, value::text("other.txt"), contents, &mut text),
            Ok((1, value::text(outside_scope)))
        ));
        requests.write_bytes = maximum_file_total_write_bytes - 1;
        assert!(matches!(
            requests.request(write, path, contents, &mut text),
            Ok((0, value::boolean(true)))
        ));
        assert!(matches!(
            requests.request(write, path, contents, &mut text),
            Err(error::file_limit)
        ));
        requests.attempts = maximum_file_requests;
        assert!(matches!(
            requests.request(write, path, Some(value::text("")), &mut text),
            Err(error::file_limit)
        ));
        assert_eq!(source.writes, 1);
    }
}
