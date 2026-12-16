//! One correlated renderer setup exchange over the opt-in guest bridge.
//!
//! The host adapter names a request; the resulting frame confers no task,
//! storage or console authority. The guest can choose to launch the scoped
//! setup service only for the recognized method.

pub const ready: [u8; 8] = *b"ANMRDY01";
pub const request_bytes: usize = 24;
pub const maximum_body_bytes: usize = 256;
const reply_header: usize = 24;
pub const reply_bytes: usize = reply_header + maximum_body_bytes;
pub const setup_get: u32 = 1;

const request_magic: &[u8; 8] = b"ANMRQ001";
const reply_magic: &[u8; 8] = b"ANMRS001";
const version: [u8; 2] = 1u16.to_le_bytes();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    encoding,
    identity,
    method,
    status,
    body,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct request {
    id: u64,
    method: u32,
}

impl request {
    pub const fn try_new(id: u64, method: u32) -> Result<Self, error> {
        if id == 0 {
            return Err(error::identity);
        }
        if method == 0 {
            return Err(error::method);
        }
        Ok(Self { id, method })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, error> {
        if !valid_header(bytes, request_magic, request_bytes) {
            return Err(error::encoding);
        }
        let method = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let id = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        Self::try_new(id, method)
    }

    pub fn encode(self) -> [u8; request_bytes] {
        let mut bytes = [0; request_bytes];
        put_header(&mut bytes, request_magic);
        bytes[12..16].copy_from_slice(&self.method.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.id.to_le_bytes());
        bytes
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    /// Unknown nonzero methods have canonical frames and can receive a
    /// correlated unsupported reply without launching the setup service.
    pub const fn method(self) -> u32 {
        self.method
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum status {
    ok = 0,
    unsupported = 1,
    bad_request = 2,
    service_failure = 3,
}

impl status {
    fn decode(value: u16) -> Result<Self, error> {
        match value {
            0 => Ok(Self::ok),
            1 => Ok(Self::unsupported),
            2 => Ok(Self::bad_request),
            3 => Ok(Self::service_failure),
            _ => Err(error::status),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct reply<'a> {
    id: u64,
    status: status,
    body: &'a [u8],
}

impl<'a> reply<'a> {
    pub fn try_new(id: u64, status: status, body: &'a [u8]) -> Result<Self, error> {
        if (status == status::bad_request) != (id == 0) {
            return Err(error::identity);
        }
        if body.len() > maximum_body_bytes || (status == status::ok) == body.is_empty() {
            return Err(error::body);
        }
        Ok(Self { id, status, body })
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, error> {
        if !valid_header(bytes, reply_magic, reply_bytes) {
            return Err(error::encoding);
        }
        let status = status::decode(u16::from_le_bytes(bytes[12..14].try_into().unwrap()))?;
        let length = usize::from(u16::from_le_bytes(bytes[14..16].try_into().unwrap()));
        let id = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        if length > maximum_body_bytes || bytes[reply_header + length..].iter().any(|&b| b != 0) {
            return Err(error::encoding);
        }
        Self::try_new(id, status, &bytes[reply_header..reply_header + length])
    }

    pub fn encode(self) -> [u8; reply_bytes] {
        let mut bytes = [0; reply_bytes];
        put_header(&mut bytes, reply_magic);
        bytes[12..14].copy_from_slice(&(self.status as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&(self.body.len() as u16).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.id.to_le_bytes());
        bytes[reply_header..reply_header + self.body.len()].copy_from_slice(self.body);
        bytes
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    pub const fn status(self) -> status {
        self.status
    }

    pub const fn body(self) -> &'a [u8] {
        self.body
    }
}

fn valid_header(bytes: &[u8], magic: &[u8; 8], length: usize) -> bool {
    bytes.len() == length
        && &bytes[..8] == magic
        && bytes[8..10] == version
        && bytes[10..12] == (length as u16).to_le_bytes()
}

fn put_header(bytes: &mut [u8], magic: &[u8; 8]) {
    let length = bytes.len() as u16;
    bytes[..8].copy_from_slice(magic);
    bytes[8..10].copy_from_slice(&version);
    bytes[10..12].copy_from_slice(&length.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_requires_one_fixed_frame_and_preserves_unknown_method() {
        let valid = request::try_new(0x1234, setup_get).unwrap();
        assert_eq!(
            valid.encode(),
            *b"ANMRQ001\x01\x00\x18\x00\x01\x00\x00\x00\x34\x12\x00\x00\x00\x00\x00\x00"
        );
        assert_eq!(request::decode(&valid.encode()), Ok(valid));
        let unknown = request::try_new(7, 2).unwrap();
        assert_eq!(request::decode(&unknown.encode()), Ok(unknown));
        assert_eq!(request::try_new(0, setup_get), Err(error::identity));
        assert_eq!(request::try_new(1, 0), Err(error::method));
        assert_eq!(request::decode(&valid.encode()[..23]), Err(error::encoding));
        for position in 0..12 {
            let mut malformed = valid.encode();
            malformed[position] ^= 0x80;
            assert_eq!(request::decode(&malformed), Err(error::encoding));
        }
    }

    #[test]
    fn reply_preserves_exact_body_and_rejects_ambiguous_negative_results() {
        let body = [0x60; maximum_body_bytes];
        let valid = reply::try_new(17, status::ok, &body).unwrap();
        let encoded = valid.encode();
        assert_eq!(&encoded[..16], b"ANMRS001\x01\x00\x18\x01\x00\x00\x00\x01");
        assert_eq!(reply::decode(&encoded), Ok(valid));
        let unsupported = reply::try_new(17, status::unsupported, b"").unwrap();
        let mut encoded = unsupported.encode();
        assert_eq!(reply::decode(&encoded), Ok(unsupported));
        assert_eq!(
            reply::try_new(0, status::service_failure, b""),
            Err(error::identity)
        );
        assert_eq!(
            reply::try_new(17, status::bad_request, b""),
            Err(error::identity)
        );
        assert_eq!(
            reply::try_new(17, status::unsupported, b"x"),
            Err(error::body)
        );
        assert_eq!(reply::try_new(17, status::ok, b""), Err(error::body));
        let malformed = reply::try_new(0, status::bad_request, b"").unwrap();
        assert_eq!(reply::decode(&malformed.encode()), Ok(malformed));
        encoded[reply_header] = 1;
        assert_eq!(reply::decode(&encoded), Err(error::encoding));
        encoded[12] = 4;
        assert_eq!(reply::decode(&encoded), Err(error::status));
    }
}
