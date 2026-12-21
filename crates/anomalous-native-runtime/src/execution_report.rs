//! Canonical diagnostics from the opt-in native execution vessels.
//! A decoded report carries observations without granting authority.

pub const report_bytes: usize = 128;
pub const magic: &[u8; 8] = b"ANXRPT01";
pub const version: u16 = 1;
pub const output_budget: u64 = 256;
pub const appearance_fuel: u64 = 4096;
pub const desktop_fuel: u64 = 65_536;
pub const desktop_output_budget: u64 = crate::renderer_bridge::maximum_wide_body_bytes as u64;
const desktop_authority: u64 = (1 << 10) | 1;
pub const sidebar_fuel: u64 = 65_536;
pub const sidebar_output_budget: u64 = crate::renderer_bridge::maximum_wide_body_bytes as u64;
pub const extended_output_budget: u64 = crate::renderer_bridge::maximum_extended_body_bytes as u64;
pub const conversation_fuel: u64 = 4096;
pub const conversation_output_budget: u64 = extended_output_budget;
pub const persistence_output_budget: u64 =
    crate::renderer_bridge::maximum_persistence_body_bytes as u64;
pub const baseline_output_budget: u64 = crate::renderer_bridge::maximum_baseline_body_bytes as u64;
pub const save_fuel: u64 = 524_288;
pub const save_output_budget: u64 = baseline_output_budget - 21;
const conversation_authority: u64 = (1 << 12) | 1;
const sidebar_authority: u64 = (1 << 11) | 1;
const sidebar_edition_limit: u64 = 112 * 1024;
const legacy_edition_limit: u64 = 65_536;
const desktop_edition_limit: u64 = 192 * 1024;
const image_overhead_limit: u64 = 64 + 96 + 512;
pub const appearance_output_budget: u64 = crate::renderer_bridge::maximum_wide_body_bytes as u64;
const appearance_authority: u64 = (1 << 9) | 1;
pub const setup_fuel: u64 = 2048;
pub const setup_completion_fuel: u64 = 4096;
const setup_state_authority: u64 = 1 << 7;
const setup_write_authority: u64 = 1 << 8;
const setup_completion_object_authority: u64 = setup_state_authority | setup_write_authority;
const setup_completion_authority: u64 = setup_completion_object_authority | (1 << 3);

pub mod offset {
    pub const version: usize = 8;
    pub const length: usize = 10;
    pub const status: usize = 12;
    pub const reason: usize = 16;
    pub const instructions: usize = 20;
    pub const ceiling: usize = 24;
    pub const required_services: usize = 32;
    pub const granted_services: usize = 40;
    pub const image_length: usize = 48;
    pub const edition_length: usize = 52;
    pub const read_calls: usize = 56;
    pub const read_bytes: usize = 60;
    pub const result: usize = 64;
    pub const console_calls: usize = 72;
    pub const console_bytes: usize = 76;
    pub const line: usize = 80;
    pub const fuel: usize = 84;
    pub const identity: usize = 96;
}

pub mod status {
    pub const returned: u32 = 1;
    pub const execution_refused: u32 = 2;
    pub const admission_refused: u32 = 3;
}

pub mod reason {
    pub use crate::manifest_report::reason::{
        ceiling, edition, encoding, identity, image, intent, layout, limit, mismatch, none, output,
        profile, syntax, unsupported, version,
    };

    pub const instruction_limit: u32 = 0x101;
    pub const output_limit: u32 = 0x102;
    pub const output_policy: u32 = 0x103;
    pub const division_by_zero: u32 = 0x104;
    pub const division_overflow: u32 = 0x105;
    pub const shift_count: u32 = 0x106;
    pub const service: u32 = 0x107;
    pub const authority: u32 = 0x108;
    pub const invalid_state: u32 = 0x109;
    pub const invalid_limits: u32 = 0x10a;
    pub const frame_limit: u32 = 0x10b;
    pub const stack_limit: u32 = 0x10c;
    pub const generated_fallthrough: u32 = 0x10d;
    pub const text_limit: u32 = 0x10e;
    pub const array_limit: u32 = 0x10f;
    pub const array_bounds: u32 = 0x110;
    pub const record_limit: u32 = 0x111;
    pub const global_uninitialized: u32 = 0x112;
    pub const enum_shape: u32 = 0x113;
    pub const scalar_conversion: u32 = 0x114;
    pub const record_uninitialized: u32 = 0x115;
    pub const buffer_released: u32 = 0x116;
    pub const program_panic: u32 = 0x117;
    pub const nildata_limit: u32 = 0x118;
    pub const nildata_operation: u32 = 0x119;
    pub const setup_commit_unknown: u32 = 0x11a;

    pub(super) const fn execution(value: u32) -> Option<&'static str> {
        Some(match value {
            instruction_limit => "instruction_limit",
            output_limit => "output_limit",
            output_policy => "output_policy",
            division_by_zero => "division_by_zero",
            division_overflow => "division_overflow",
            shift_count => "shift_count",
            service => "service",
            authority => "authority",
            invalid_state => "invalid_state",
            invalid_limits => "invalid_limits",
            _ => return None,
        })
    }

    pub(super) const fn setup_execution(value: u32) -> Option<&'static str> {
        Some(match value {
            frame_limit => "frame_limit",
            stack_limit => "stack_limit",
            generated_fallthrough => "generated_fallthrough",
            text_limit => "text_limit",
            array_limit => "array_limit",
            array_bounds => "array_bounds",
            record_limit => "record_limit",
            global_uninitialized => "global_uninitialized",
            enum_shape => "enum_shape",
            scalar_conversion => "scalar_conversion",
            record_uninitialized => "record_uninitialized",
            buffer_released => "buffer_released",
            program_panic => "program_panic",
            nildata_limit => "nildata_limit",
            nildata_operation => "nildata_operation",
            _ => return execution(value),
        })
    }

    pub(super) const fn setup_completion_execution(value: u32) -> Option<&'static str> {
        if value == setup_commit_unknown {
            Some("setup_commit_unknown")
        } else {
            setup_execution(value)
        }
    }

    pub const fn as_str(value: u32) -> Option<&'static str> {
        match setup_completion_execution(value) {
            Some(name) => Some(name),
            None => crate::manifest_report::reason::as_str(value),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct report_error;

#[derive(Debug)]
pub struct report<'a> {
    bytes: &'a [u8],
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum profile {
    scalar,
    setup,
    setup_state,
    setup_completion,
    appearance,
    desktop,
    sidebar,
    conversation,
    save,
}

impl<'a> report<'a> {
    pub fn decode(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::scalar)
    }

    /// Check a receipt from the separately selected typed setup vessel.
    pub fn decode_setup(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::setup)
    }

    /// Check a typed setup receipt under the explicit state-read ceiling.
    pub fn decode_setup_state(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::setup_state)
    }

    /// Check a receipt from the separately selected durable setup vessel.
    pub fn decode_setup_completion(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::setup_completion)
    }

    /// Check an appearance receipt with the independent read and reply ceiling.
    pub fn decode_appearance(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::appearance)
    }

    /// Check a desktop receipt under its separate edition, fuel and reply bounds.
    pub fn decode_desktop(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::desktop)
    }

    /// Check a sidebar receipt under its own edition and read grant.
    pub fn decode_sidebar(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::sidebar)
    }

    /// Check a version-3 conversation receipt under its own read and reply ceiling.
    pub fn decode_conversation(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_for(bytes, profile::conversation)
    }

    /// Check a profile-60 receipt only for a version-4 load or update.
    pub fn decode_save(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_with_budget(bytes, profile::save, save_output_budget)
    }

    pub fn decode_baseline(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_with_budget(bytes, profile::conversation, baseline_output_budget)
    }

    pub fn decode_persistence(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_with_budget(bytes, profile::conversation, persistence_output_budget)
    }

    /// Use only when the launcher selected extended desktop replies.
    pub fn decode_desktop_extended(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_with_budget(bytes, profile::desktop, extended_output_budget)
    }

    /// Use only when the launcher selected extended sidebar replies.
    pub fn decode_sidebar_extended(bytes: &'a [u8]) -> Result<Self, report_error> {
        Self::decode_with_budget(bytes, profile::sidebar, extended_output_budget)
    }

    fn decode_for(bytes: &'a [u8], selected: profile) -> Result<Self, report_error> {
        let maximum_output = match selected {
            profile::appearance => appearance_output_budget,
            profile::desktop => desktop_output_budget,
            profile::sidebar => sidebar_output_budget,
            profile::conversation => conversation_output_budget,
            _ => output_budget,
        };
        Self::decode_with_budget(bytes, selected, maximum_output)
    }

    fn decode_with_budget(
        bytes: &'a [u8],
        selected: profile,
        maximum_output: u64,
    ) -> Result<Self, report_error> {
        if bytes.len() != report_bytes
            || &bytes[..8] != magic
            || u16::from_le_bytes(bytes[8..10].try_into().unwrap()) != version
            || u16::from_le_bytes(bytes[10..12].try_into().unwrap()) != report_bytes as u16
            || bytes[88..96].iter().any(|byte| *byte != 0)
        {
            return Err(report_error);
        }
        let value = Self { bytes };
        let (valid_fuel, allowed_ceiling) = match selected {
            profile::scalar => (matches!(value.fuel(), 2 | 64), 1),
            profile::appearance => (value.fuel() == appearance_fuel, appearance_authority),
            profile::desktop => (value.fuel() == desktop_fuel, desktop_authority),
            profile::sidebar => (value.fuel() == sidebar_fuel, sidebar_authority),
            profile::save => (value.fuel() == save_fuel, 1),
            profile::conversation => (value.fuel() == conversation_fuel, conversation_authority),
            profile::setup => (value.fuel() == setup_fuel, 1),
            profile::setup_state => (value.fuel() == setup_fuel, 1 | setup_state_authority),
            profile::setup_completion => (
                value.fuel() == setup_completion_fuel,
                1 | setup_completion_authority,
            ),
        };
        let edition_limit = match selected {
            profile::desktop => desktop_edition_limit,
            profile::sidebar => sidebar_edition_limit,
            profile::save => 128 * 1024,
            _ => legacy_edition_limit,
        };
        if value.ceiling() & !allowed_ceiling != 0
            || !valid_fuel
            || !(1..=edition_limit + image_overhead_limit).contains(&value.image_length())
            || value.read_bytes() != value.image_length()
            || value.read_calls() != value.image_length().div_ceil(4096)
        {
            return Err(report_error);
        }
        match value.status() {
            status::admission_refused => {
                if value.reason() == reason::none
                    || crate::manifest_report::reason::as_str(value.reason()).is_none()
                    || value.edition_length() != 0
                    || value.required_services() != 0
                    || value.granted_services() != 0
                    || value.instructions() != 0
                    || value.console_calls() != 0
                    || value.console_bytes() != 0
                    || value.line() != 0
                    || value.word64(offset::result) != 0
                    || value.identity().iter().any(|byte| *byte != 0)
                {
                    return Err(report_error);
                }
            }
            status::returned | status::execution_refused => {
                if !(1..=edition_limit).contains(&value.edition_length())
                    || value.edition_length() >= value.image_length()
                    || value.required_services() & !value.ceiling() != 0
                    || value.required_services() != value.granted_services()
                    || (selected == profile::appearance
                        && value.required_services() != appearance_authority)
                    || (matches!(
                        selected,
                        profile::desktop | profile::sidebar | profile::conversation | profile::save
                    ) && (value.required_services() != allowed_ceiling
                        || value.console_calls() != u64::from(value.result() == Some(0))))
                    || (selected == profile::sidebar
                        && !matches!(value.result(), None | Some(0 | 42..=44)))
                    || (selected == profile::save && !matches!(value.result(), None | Some(0 | 42)))
                    || (selected == profile::conversation
                        && !matches!(value.result(), None | Some(0 | 42 | 43)))
                    || (selected == profile::setup_state
                        && value.required_services() & setup_state_authority == 0)
                    || (selected == profile::setup_completion
                        && value.required_services() & setup_completion_object_authority
                            != setup_completion_object_authority)
                    || value.instructions() > value.fuel()
                    || value.line() > value.edition_length()
                    || value.console_calls() > value.instructions()
                    || value.console_bytes() > maximum_output
                    || value.console_calls() > value.console_bytes()
                    || (value.console_calls() == 0 && value.console_bytes() != 0)
                    || (value.console_calls() != 0 && value.granted_services() & 1 == 0)
                {
                    return Err(report_error);
                }
                if value.status() == status::returned {
                    if value.reason() != reason::none
                        || value.line() == 0
                        || value.instructions() == 0
                    {
                        return Err(report_error);
                    }
                } else {
                    let execution = match selected {
                        profile::scalar => reason::execution(value.reason()),
                        profile::setup
                        | profile::setup_state
                        | profile::appearance
                        | profile::desktop
                        | profile::sidebar
                        | profile::conversation
                        | profile::save => reason::setup_execution(value.reason()),
                        profile::setup_completion => {
                            reason::setup_completion_execution(value.reason())
                        }
                    };
                    if execution.is_none()
                        || value.word64(offset::result) != 0
                        || (value.reason() == reason::instruction_limit
                            && (value.instructions() != value.fuel() || value.line() == 0))
                    {
                        return Err(report_error);
                    }
                }
            }
            _ => return Err(report_error),
        }
        Ok(value)
    }

    fn word32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap())
    }

    fn word64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.bytes[at..at + 8].try_into().unwrap())
    }

    pub fn status(&self) -> u32 {
        self.word32(offset::status)
    }

    pub fn reason(&self) -> u32 {
        self.word32(offset::reason)
    }

    pub fn ceiling(&self) -> u64 {
        self.word64(offset::ceiling)
    }

    pub fn required_services(&self) -> u64 {
        self.word64(offset::required_services)
    }

    pub fn granted_services(&self) -> u64 {
        self.word64(offset::granted_services)
    }

    pub fn image_length(&self) -> u64 {
        u64::from(self.word32(offset::image_length))
    }

    pub fn edition_length(&self) -> u64 {
        u64::from(self.word32(offset::edition_length))
    }

    pub fn read_calls(&self) -> u64 {
        u64::from(self.word32(offset::read_calls))
    }

    pub fn read_bytes(&self) -> u64 {
        u64::from(self.word32(offset::read_bytes))
    }

    pub fn instructions(&self) -> u64 {
        u64::from(self.word32(offset::instructions))
    }

    pub fn console_calls(&self) -> u64 {
        u64::from(self.word32(offset::console_calls))
    }

    pub fn console_bytes(&self) -> u64 {
        u64::from(self.word32(offset::console_bytes))
    }

    pub fn line(&self) -> u64 {
        u64::from(self.word32(offset::line))
    }

    pub fn fuel(&self) -> u64 {
        u64::from(self.word32(offset::fuel))
    }

    pub fn result(&self) -> Option<i64> {
        (self.status() == status::returned).then(|| self.word64(offset::result) as i64)
    }

    pub fn identity(&self) -> &[u8; 32] {
        self.bytes[offset::identity..].try_into().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn signed_results_and_fuel_refusals_have_distinct_canonical_words() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::returned),
            (offset::image_length, 384),
            (offset::edition_length, 224),
            (offset::read_calls, 1),
            (offset::read_bytes, 384),
            (offset::fuel, 2),
            (offset::instructions, 2),
            (offset::line, 14),
        ] {
            put32(&mut bytes, at, value);
        }
        bytes[offset::result..offset::result + 8].copy_from_slice(&(-42i64).to_le_bytes());
        assert_eq!(report::decode(&bytes).unwrap().result(), Some(-42));
        put32(&mut bytes, offset::status, status::execution_refused);
        put32(&mut bytes, offset::reason, reason::instruction_limit);
        assert!(report::decode(&bytes).is_err());
        bytes[offset::result..offset::result + 8].fill(0);
        assert_eq!(report::decode(&bytes).unwrap().result(), None);
        put32(&mut bytes, offset::instructions, 1);
        assert!(report::decode(&bytes).is_err());
    }

    #[test]
    fn uncertain_commit_receipt_is_only_valid_for_the_completion_profile() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::execution_refused),
            (offset::reason, reason::setup_commit_unknown),
            (offset::image_length, 53092),
            (offset::edition_length, 52889),
            (offset::read_calls, 13),
            (offset::read_bytes, 53092),
            (offset::fuel, setup_completion_fuel as u32),
            (offset::instructions, 1274),
            (offset::line, 586),
        ] {
            put32(&mut bytes, at, value);
        }
        for offset in [
            offset::ceiling,
            offset::required_services,
            offset::granted_services,
        ] {
            put32(&mut bytes, offset, setup_completion_authority as u32);
        }
        assert_eq!(
            report::decode_setup_completion(&bytes).unwrap().result(),
            None
        );
        assert!(report::decode_setup_state(&bytes).is_err());

        for offset in [
            offset::ceiling,
            offset::required_services,
            offset::granted_services,
        ] {
            put32(&mut bytes, offset, setup_state_authority as u32);
        }
        put32(&mut bytes, offset::fuel, setup_fuel as u32);
        assert!(report::decode_setup_state(&bytes).is_err());
        assert!(report::decode_setup_completion(&bytes).is_err());
    }

    #[test]
    fn appearance_reports_check_their_own_output_and_authority_limits() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::returned),
            (offset::image_length, 23459),
            (offset::edition_length, 23255),
            (offset::read_calls, 6),
            (offset::read_bytes, 23459),
            (offset::fuel, appearance_fuel as u32),
            (offset::instructions, 28),
            (offset::line, 19),
            (offset::ceiling, 513),
            (offset::required_services, 513),
            (offset::granted_services, 513),
            (offset::console_calls, 1),
            (offset::console_bytes, 512),
        ] {
            put32(&mut bytes, at, value);
        }
        assert!(report::decode_appearance(&bytes).is_ok());
        assert!(report::decode_setup_state(&bytes).is_err());
        assert!(report::decode_setup_completion(&bytes).is_err());
        for (at, value) in [
            (offset::console_bytes, 513),
            (offset::fuel, 2048),
            (offset::ceiling, 641),
        ] {
            let mut altered = bytes;
            put32(&mut altered, at, value);
            assert!(report::decode_appearance(&altered).is_err());
        }
        for mask in [1, 129, 512] {
            put32(&mut bytes, offset::required_services, mask);
            put32(&mut bytes, offset::granted_services, mask);
            assert!(report::decode_appearance(&bytes).is_err());
        }
    }

    #[test]
    fn desktop_receipts_check_profile_limits_and_no_partial_reply() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::returned),
            (offset::image_length, 176_577),
            (offset::edition_length, 176_376),
            (offset::read_calls, 44),
            (offset::read_bytes, 176_577),
            (offset::fuel, desktop_fuel as u32),
            (offset::instructions, 49_181),
            (offset::line, 12),
            (offset::ceiling, desktop_authority as u32),
            (offset::required_services, desktop_authority as u32),
            (offset::granted_services, desktop_authority as u32),
            (offset::console_calls, 1),
            (offset::console_bytes, 512),
        ] {
            put32(&mut bytes, at, value);
        }
        assert_eq!(report::decode_desktop(&bytes).unwrap().result(), Some(0));
        for size in [513, 2048, 2049] {
            let mut extended = bytes;
            put32(&mut extended, offset::console_bytes, size);
            assert_eq!(
                report::decode_desktop_extended(&extended).is_ok(),
                size <= 2048
            );
            assert!(report::decode_desktop(&extended).is_err());
            assert!(report::decode_sidebar_extended(&extended).is_err());
            put32(&mut extended, offset::console_calls, 2);
            assert!(report::decode_desktop_extended(&extended).is_err());
        }
        assert!(report::decode_appearance(&bytes).is_err());
        assert!(report::decode_setup_state(&bytes).is_err());
        for (at, value) in [
            (offset::read_calls, 43),
            (offset::fuel, appearance_fuel as u32),
            (offset::edition_length, desktop_edition_limit as u32 + 1),
            (
                offset::ceiling,
                (desktop_authority | appearance_authority) as u32,
            ),
            (offset::console_bytes, 513),
        ] {
            let mut altered = bytes;
            put32(&mut altered, at, value);
            assert!(report::decode_desktop(&altered).is_err());
            if at != offset::console_bytes {
                assert!(report::decode_desktop_extended(&altered).is_err());
            }
        }
        put32(&mut bytes, offset::status, status::execution_refused);
        put32(&mut bytes, offset::reason, reason::instruction_limit);
        put32(&mut bytes, offset::instructions, desktop_fuel as u32);
        assert!(report::decode_desktop(&bytes).is_err());
        put32(&mut bytes, offset::console_calls, 0);
        put32(&mut bytes, offset::console_bytes, 0);
        assert_eq!(report::decode_desktop(&bytes).unwrap().result(), None);
        assert_eq!(
            report::decode_desktop_extended(&bytes).unwrap().result(),
            None
        );
    }

    #[test]
    fn sidebar_receipts_bind_one_reply_to_success_and_preserve_rejections() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::returned),
            (offset::image_length, 111_616),
            (offset::edition_length, 111_415),
            (offset::read_calls, 28),
            (offset::read_bytes, 111_616),
            (offset::fuel, 65_536),
            (offset::instructions, 24_311),
            (offset::line, 12),
            (offset::ceiling, 2049),
            (offset::required_services, 2049),
            (offset::granted_services, 2049),
            (offset::console_calls, 1),
            (offset::console_bytes, 512),
        ] {
            put32(&mut bytes, at, value);
        }
        assert_eq!(report::decode_sidebar(&bytes).unwrap().result(), Some(0));
        for size in [513, 2048, 2049] {
            let mut extended = bytes;
            put32(&mut extended, offset::console_bytes, size);
            assert_eq!(
                report::decode_sidebar_extended(&extended).is_ok(),
                size <= 2048
            );
            assert!(report::decode_sidebar(&extended).is_err());
            assert!(report::decode_desktop_extended(&extended).is_err());
            put32(&mut extended, offset::console_calls, 2);
            assert!(report::decode_sidebar_extended(&extended).is_err());
        }
        assert!(report::decode_desktop(&bytes).is_err());
        assert!(report::decode_appearance(&bytes).is_err());
        for (at, value) in [
            (offset::read_calls, 27),
            (offset::fuel, 65_535),
            (offset::ceiling, 2049 | 1024),
            (offset::console_calls, 2),
            (offset::console_bytes, 513),
            (offset::result, 42),
        ] {
            let mut altered = bytes;
            put32(&mut altered, at, value);
            assert!(report::decode_sidebar(&altered).is_err());
            if at != offset::console_bytes {
                assert!(report::decode_sidebar_extended(&altered).is_err());
            }
        }
        let mut large = bytes;
        for (at, value) in [
            (offset::image_length, 115_360),
            (offset::edition_length, 114_688),
            (offset::read_bytes, 115_360),
            (offset::read_calls, 29),
        ] {
            put32(&mut large, at, value);
        }
        assert!(report::decode_sidebar(&large).is_ok());
        put32(&mut large, offset::edition_length, 114_689);
        assert!(report::decode_sidebar(&large).is_err());
        put32(&mut bytes, offset::console_calls, 0);
        put32(&mut bytes, offset::console_bytes, 0);
        assert!(report::decode_sidebar(&bytes).is_err());
        for code in 42..=44 {
            put32(&mut bytes, offset::result, code);
            assert_eq!(
                report::decode_sidebar(&bytes).unwrap().result(),
                Some(code as i64)
            );
        }
        put32(&mut bytes, offset::result, 45);
        assert!(report::decode_sidebar(&bytes).is_err());
        put32(&mut bytes, offset::result, 0);
        put32(&mut bytes, offset::status, status::execution_refused);
        put32(&mut bytes, offset::reason, reason::output_limit);
        assert_eq!(report::decode_sidebar(&bytes).unwrap().result(), None);
        assert_eq!(
            report::decode_sidebar_extended(&bytes).unwrap().result(),
            None
        );
        put32(&mut bytes, offset::console_calls, 1);
        put32(&mut bytes, offset::console_bytes, 1);
        assert!(report::decode_sidebar(&bytes).is_err());
    }

    #[test]
    fn conversation_receipts_require_the_scoped_profile_and_one_complete_reply() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::returned),
            (offset::image_length, 53_521),
            (offset::edition_length, 53_315),
            (offset::read_calls, 14),
            (offset::read_bytes, 53_521),
            (offset::fuel, 4096),
            (offset::instructions, 2656),
            (offset::line, 12),
            (offset::ceiling, 4097),
            (offset::required_services, 4097),
            (offset::granted_services, 4097),
            (offset::console_calls, 1),
            (offset::console_bytes, 2048),
        ] {
            put32(&mut bytes, at, value);
        }
        assert_eq!(
            report::decode_conversation(&bytes).unwrap().result(),
            Some(0)
        );
        assert!(report::decode_sidebar_extended(&bytes).is_err());
        assert!(report::decode_desktop_extended(&bytes).is_err());
        assert!(report::decode_appearance(&bytes).is_err());
        for (at, value) in [
            (offset::read_calls, 13),
            (offset::fuel, 65_536),
            (offset::instructions, 4097),
            (offset::ceiling, 4097 | 2048),
            (offset::console_calls, 2),
            (offset::console_bytes, 2049),
            (offset::result, 42),
        ] {
            let mut altered = bytes;
            put32(&mut altered, at, value);
            assert!(report::decode_conversation(&altered).is_err());
        }
        for size in [2049, 3072, 3073] {
            let mut v4 = bytes;
            put32(&mut v4, offset::console_bytes, size);
            assert_eq!(report::decode_persistence(&v4).is_ok(), size <= 3072);
            assert!(report::decode_conversation(&v4).is_err());
        }
        let mut large = bytes;
        for (at, value) in [
            (offset::image_length, 66_208),
            (offset::edition_length, 65_536),
            (offset::read_bytes, 66_208),
            (offset::read_calls, 17),
        ] {
            put32(&mut large, at, value);
        }
        assert!(report::decode_conversation(&large).is_ok());
        put32(&mut large, offset::edition_length, 65_537);
        assert!(report::decode_conversation(&large).is_err());
        put32(&mut bytes, offset::console_calls, 0);
        put32(&mut bytes, offset::console_bytes, 0);
        for code in [0, 42, 43, 44] {
            put32(&mut bytes, offset::result, code);
            assert_eq!(
                report::decode_conversation(&bytes).is_ok(),
                matches!(code, 42 | 43)
            );
        }
        put32(&mut bytes, offset::result, 0);
        put32(&mut bytes, offset::status, status::execution_refused);
        put32(&mut bytes, offset::reason, reason::service);
        assert_eq!(report::decode_persistence(&bytes).unwrap().result(), None);
        put32(&mut bytes, offset::reason, reason::output_limit);
        assert_eq!(report::decode_conversation(&bytes).unwrap().result(), None);
        put32(&mut bytes, offset::console_calls, 1);
        put32(&mut bytes, offset::console_bytes, 1);
        assert!(report::decode_conversation(&bytes).is_err());
        assert!(report::decode_persistence(&bytes).is_err());
    }

    #[test]
    fn setup_decoder_checks_the_distinct_fuel_and_typed_runtime_reasons() {
        let mut bytes = [0; report_bytes];
        bytes[..8].copy_from_slice(magic);
        bytes[8..10].copy_from_slice(&version.to_le_bytes());
        bytes[10..12].copy_from_slice(&(report_bytes as u16).to_le_bytes());
        for (at, value) in [
            (offset::status, status::execution_refused),
            (offset::reason, reason::nildata_limit),
            (offset::image_length, 384),
            (offset::edition_length, 224),
            (offset::read_calls, 1),
            (offset::read_bytes, 384),
            (offset::fuel, setup_fuel as u32),
            (offset::instructions, 28),
            (offset::line, 19),
        ] {
            put32(&mut bytes, at, value);
        }
        assert_eq!(report::decode_setup(&bytes).unwrap().result(), None);
        assert!(report::decode(&bytes).is_err());

        put32(&mut bytes, offset::fuel, 64);
        assert!(report::decode_setup(&bytes).is_err());
        assert!(report::decode(&bytes).is_err());
        put32(&mut bytes, offset::reason, reason::invalid_state);
        assert!(report::decode(&bytes).is_ok());

        put32(&mut bytes, offset::fuel, setup_fuel as u32);
        let state_mask = setup_state_authority as u32;
        for offset in [
            offset::ceiling,
            offset::required_services,
            offset::granted_services,
        ] {
            put32(&mut bytes, offset, state_mask);
        }
        assert!(report::decode_setup_state(&bytes).is_ok());
        assert!(report::decode_setup(&bytes).is_err());
        for offset in [offset::console_calls, offset::console_bytes] {
            put32(&mut bytes, offset, 1);
        }
        assert!(report::decode_setup_state(&bytes).is_err());
        for offset in [
            offset::ceiling,
            offset::required_services,
            offset::granted_services,
        ] {
            put32(&mut bytes, offset, state_mask | 1);
        }
        assert!(report::decode_setup_state(&bytes).is_ok());
    }
}
