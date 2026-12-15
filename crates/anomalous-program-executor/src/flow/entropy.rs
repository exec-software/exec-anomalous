//! Bounded SDK-compatible entropy operations over an explicit host provider.

use super::{error, text_arena, text_span, value};
use crate::{entropy_provider, entropy_request};
use anomalous_program_flow::entropy_form;

/// Cumulative fill attempts per execution, including rejected samples.
pub const maximum_entropy_requests: usize = 2_048;
/// Cumulative requested source bytes per execution.
pub const maximum_entropy_bytes: usize = 65_536;

const maximum_draw_bytes: i64 = 1_024;
const maximum_below_attempts: usize = 32;
const source_unavailable: &str = "random: no entropy source is available on this system";
const short_source: &str = "random: the entropy source returned fewer bytes than requested";

// The inner Result is SDK-visible. An outer error stops the execution.
type draw_result<T> = Result<Result<T, &'static str>, error>;

pub(super) struct draws<'a> {
    provider: Option<&'a mut dyn entropy_provider>,
    identity: [u8; 32],
    requests: usize,
    bytes: usize,
}

impl<'a> draws<'a> {
    pub(super) const fn new(
        provider: Option<&'a mut dyn entropy_provider>,
        identity: [u8; 32],
    ) -> Self {
        Self {
            provider,
            identity,
            requests: 0,
            bytes: 0,
        }
    }

    pub(super) fn request<'edition>(
        &mut self,
        form: entropy_form,
        argument: i64,
        text: &mut text_arena,
    ) -> Result<(u8, value<'edition>), error> {
        let result = match form {
            entropy_form::below => self.below(argument)?.map(value::integer),
            entropy_form::bytes | entropy_form::hex => self
                .text(argument, form == entropy_form::hex, text)?
                .map(value::computed_text),
        };
        // Admission binds the ordered Ok and Error variants to this operation.
        Ok(match result {
            Ok(payload) => (0, payload),
            Err(message) => (1, value::text(message)),
        })
    }

    fn fill(&mut self, output: &mut [u8]) -> draw_result<()> {
        let Some(provider) = &mut self.provider else {
            return Ok(Err(source_unavailable));
        };
        if self.requests == maximum_entropy_requests
            || output.len() > maximum_entropy_bytes - self.bytes
        {
            return Err(error::entropy_limit);
        }
        self.requests += 1;
        self.bytes += output.len();
        let request = entropy_request {
            edition_identity: self.identity,
            sequence: self.requests,
            byte_count: output.len(),
        };
        let result = match provider.fill(request, output) {
            Ok(written) if written == output.len() => return Ok(Ok(())),
            Ok(written) if written < output.len() => Ok(Err(short_source)),
            Ok(_) => Err(error::service),
            Err(_) => Ok(Err(source_unavailable)),
        };
        output.fill(0);
        result
    }

    fn text(&mut self, count: i64, hex: bool, text: &mut text_arena) -> draw_result<text_span> {
        if count < 1 {
            return Ok(Err("random: ask for at least one byte"));
        }
        if count > maximum_draw_bytes {
            return Ok(Err("random: a single draw is limited to 1024 bytes"));
        }
        let count = count as usize;
        let length = count * if hex { 2 } else { 1 };
        let start = text.used;
        let end = start.checked_add(length).ok_or(error::text_limit)?;
        let output = text.storage.get_mut(start..end).ok_or(error::text_limit)?;
        if let Err(message) = self.fill(&mut output[..count])? {
            return Ok(Err(message));
        }
        if hex {
            let digits = b"0123456789abcdef";
            // Expand from the end so a single arena allocation holds both
            // the uncommitted source bytes and the completed hex string.
            for index in (0..count).rev() {
                let byte = output[index];
                output[index * 2] = digits[usize::from(byte >> 4)];
                output[index * 2 + 1] = digits[usize::from(byte & 0xf)];
            }
        }
        text.used = end;
        Ok(Ok(text_span::new(start, length)))
    }

    fn below(&mut self, bound: i64) -> draw_result<i64> {
        if bound < 1 {
            return Ok(Err("random: the bound must be at least one"));
        }
        let bound = bound as u64;
        // The pinned SDK accepts up to and including this multiple minus one.
        let cutoff = u64::MAX - u64::MAX % bound;
        for _ in 0..maximum_below_attempts {
            let mut bytes = [0; 8];
            if let Err(message) = self.fill(&mut bytes)? {
                return Ok(Err(message));
            }
            let draw = u64::from_be_bytes(bytes);
            if draw < cutoff {
                return Ok(Ok((draw % bound) as i64));
            }
        }
        Ok(Err(
            "random: the entropy source did not yield a usable draw",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service_error;

    struct source {
        reported: Result<usize, service_error>,
        sequence: usize,
    }

    impl entropy_provider for source {
        fn fill(
            &mut self,
            request: entropy_request,
            output: &mut [u8],
        ) -> Result<usize, service_error> {
            assert_eq!(request.edition_identity(), [7; 32]);
            assert_eq!(request.byte_count(), output.len());
            self.sequence = request.sequence();
            output.fill(0xa5);
            self.reported
        }
    }

    #[test]
    fn only_complete_fills_publish_text_and_failed_bytes_are_scrubbed() {
        for (reported, expected) in [
            (Ok(1), Ok(Err(short_source))),
            (Ok(5), Err(error::service)),
            (Err(service_error::refused), Ok(Err(source_unavailable))),
        ] {
            let mut source = source {
                reported,
                sequence: 0,
            };
            let mut draws = draws::new(Some(&mut source), [7; 32]);
            let mut text = text_arena::new();
            let prefix = text.byte(0xff).unwrap();
            let outcome = draws
                .text(4, true, &mut text)
                .map(|reply| reply.map(|_| ()));
            assert_eq!(outcome, expected);
            assert_eq!((draws.requests, draws.bytes), (1, 4));
            assert_eq!(text.used, 1);
            assert_eq!(text.bytes(prefix), Ok(&[0xff][..]));
            assert_eq!(text.storage[1..9], [0; 8]);
        }
    }

    #[test]
    fn cumulative_fill_limits_refuse_before_the_next_provider_call() {
        for (requests, bytes) in [
            (maximum_entropy_requests - 1, 0),
            (0, maximum_entropy_bytes - 8),
        ] {
            let mut source = source {
                reported: Ok(8),
                sequence: 0,
            };
            let mut draws = draws::new(Some(&mut source), [7; 32]);
            draws.requests = requests;
            draws.bytes = bytes;
            assert_eq!(draws.below(7), Ok(Ok(6)));
            assert_eq!(draws.below(7), Err(error::entropy_limit));
            assert_eq!((draws.requests, draws.bytes), (requests + 1, bytes + 8));
            assert_eq!(source.sequence, requests + 1);
        }
    }
}
