//! Status for the pinned echo launch's captured output stream. Descriptor
//! one is separate from the immutable library file service and its handles.

use crate::invocation;

const destination: u64 = 0x7fff_0000_faf0;

// Linux x86-64 stat for a synthetic pipe. Use the launch UID and GID.
// Device, length, timestamps, block count, padding and reserved fields stay zero.
const status: [u8; 144] = {
    let mut bytes = [0; 144];
    let (_, rest) = bytes.split_at_mut(8);
    let (inode, rest) = rest.split_at_mut(8);
    let (links, rest) = rest.split_at_mut(8);
    let (mode, rest) = rest.split_at_mut(4);
    let (uid, rest) = rest.split_at_mut(4);
    let (gid, rest) = rest.split_at_mut(4);
    let (_, rest) = rest.split_at_mut(20);
    let (block_size, _) = rest.split_at_mut(8);
    inode.copy_from_slice(&1u64.to_le_bytes());
    links.copy_from_slice(&1u64.to_le_bytes());
    mode.copy_from_slice(&0o010600u32.to_le_bytes());
    uid.copy_from_slice(&1000u32.to_le_bytes());
    gid.copy_from_slice(&1000u32.to_le_bytes());
    block_size.copy_from_slice(&4096u64.to_le_bytes());
    bytes
};

/// Match the observed fstat after the successful private allocation.
/// The native stack copy gate still validates the live caller and extent.
pub fn stdout_stat(request: invocation, acknowledged: u64) -> Option<(u64, &'static [u8; 144])> {
    let [descriptor, output, ..] = request.arguments();
    (request.sequence() == 32
        && acknowledged == 31
        && request.number() == 5
        && descriptor == 1
        && output == destination)
        .then_some((output, &status))
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [
        1,
        0x7fff_0000_faf0,
        0x1_0020_2ee0,
        0,
        0x8002,
        0x201_0000_0001,
    ];

    #[test]
    fn encodes_the_complete_pipe_status_and_ignores_unused_registers() {
        let mut expected = [0u8; 144];
        expected[8..16].copy_from_slice(&1u64.to_le_bytes());
        expected[16..24].copy_from_slice(&1u64.to_le_bytes());
        expected[24..28].copy_from_slice(&(0o010000u32 | 0o600).to_le_bytes());
        expected[28..32].copy_from_slice(&1000u32.to_le_bytes());
        expected[32..36].copy_from_slice(&1000u32.to_le_bytes());
        expected[56..64].copy_from_slice(&4096u64.to_le_bytes());
        for args in [pinned, [1, pinned[1], 0, u64::MAX, 2, 3]] {
            let request = invocation::new(32, 5, args).unwrap();
            assert_eq!(stdout_stat(request, 31), Some((pinned[1], &expected)));
        }
    }

    #[test]
    fn rejects_other_descriptors_addresses_and_unacknowledged_calls() {
        for index in 0..2 {
            for bit in 0..64 {
                let mut args = pinned;
                args[index] ^= 1 << bit;
                assert_eq!(stdout_stat(invocation::new(32, 5, args).unwrap(), 31), None);
            }
        }
        for (sequence, number, ack) in [
            (31, 5, 30),
            (33, 5, 32),
            ((1 << 32) | 32, 5, 31),
            (32, 262, 31),
            (32, (1 << 32) | 5, 31),
            (32, 5, 30),
            (32, 5, 32),
            (32, 5, (1 << 32) | 31),
        ] {
            let request = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(stdout_stat(request, ack), None);
        }
    }
}
