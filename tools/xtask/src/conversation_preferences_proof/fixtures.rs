//! Independent Linux captures and the measured terminal position in the
//! release-derived query. The provider only receives the optional snapshot.
use super::pinned_input;

pub(super) const edition: pinned_input = pinned_input {
    file: "conversations-text.nil",
    bytes: 53_315,
    sha256: "0766d6e4bd5a10bd8cad454ec30543efdbee22fa48edb3610e21a6ac111a3ce2",
};
pub(super) const package: pinned_input = pinned_input {
    file: "conversations.re",
    bytes: 53_521,
    sha256: "981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89",
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum outcome {
    returned,
    malformed,
    invalid,
    oversized,
}

pub(super) struct capture {
    pub name: &'static str,
    pub snapshot: Option<pinned_input>,
    pub response: pinned_input,
    pub outcome: outcome,
    pub steps: usize,
}

// A zero-byte document is still present. Only the absent case omits a pin.
macro_rules! capture {
    ($name:literal, $outcome:ident, $steps:literal,
     $(snapshot: $input:literal, $input_hash:literal,)?
     reply: $output:literal, $output_hash:literal) => {
        capture {
            name: $name,
            snapshot: capture!(@snapshot $name $(, $input, $input_hash)?),
            response: pinned_input {
                file: concat!($name, ".response.body"),
                bytes: $output,
                sha256: $output_hash,
            },
            outcome: outcome::$outcome,
            steps: $steps,
        }
    };
    (@snapshot $name:literal) => { None };
    (@snapshot $name:literal, $bytes:literal, $hash:literal) => {
        Some(pinned_input {
            file: concat!($name, ".snapshot.json"),
            bytes: $bytes,
            sha256: $hash,
        })
    };
}

pub(super) const cases: [capture; 24] = [
    capture!("absent", returned, 2659,
        reply: 106, "f4c3403e97bfc331b0227f7ca01d0f163c6c5a6969ca6a48e7bbd7163b692201"),
    capture!("single", returned, 2656,
        snapshot: 181, "d25a069c22a9558da8ac46ef21c475f87425f98a3786c97d8388e7b39fa65fa2",
        reply: 202, "1f517e50b45b3be3139019d40f1bdfa21ba472bb2ae6d97ec13cb73ef4d14893"),
    capture!("pair", returned, 2656,
        snapshot: 419, "dcf5b5c71f992c1889e8ce654a48cdebe013749953c31c6d03d6495f296ab730",
        reply: 440, "3a2a506b4892a7575446229bf0ac3eea5cdf5ab89584f361c6775f3b074d0eb4"),
    capture!("four", returned, 2656,
        snapshot: 658, "973714a52ab0c278a47f346352677b939a76c39f4470f65b8cbfb3c48f8771de",
        reply: 679, "2b0d2875512eb5f81ce37878ee713b286f4fca5bf32c169e8e8ffaeeb3011801"),
    capture!("malformed", malformed, 231,
        snapshot: 1, "021fb596db81e6d02bf3d2586ee3981fe519f275c0ac9ca76bbcf2ebb4097d96",
        reply: 56, "c3ae0ab057b8b0d1473ea292e6405b7606f1f10652ef064f395e124f8281d020"),
    capture!("empty", malformed, 231,
        snapshot: 0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        reply: 56, "c3ae0ab057b8b0d1473ea292e6405b7606f1f10652ef064f395e124f8281d020"),
    capture!("unsupported", invalid, 818,
        snapshot: 419, "0d5d8474477b90aacba340ce45c9424c3e7168b3c0bb4a1386cc654d9055d522",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("without-revision", returned, 2538,
        snapshot: 406, "1a2a55fc7262b2245034922ce1c8cb65caca492dc5939743f082d460d7e0d062",
        reply: 427, "9a9f04735b2f494b6989cd39ef93c63b98205c7126878ecdaed8ed6cdb8b20fe"),
    capture!("revision-negative", invalid, 1383,
        snapshot: 420, "4e5a637bc77236a33af6472cd1c6b69ee4bb6d19b229fc9245416136e6c255a7",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("revision-upper", returned, 2656,
        snapshot: 434, "f0fc42cb8195cdadf26180962bb7f31777b35606a18093a7877c0e69ae2a4ade",
        reply: 455, "bbe9fad12ac67940126724671310232a4a38ba3f363b8c3c4bcb00fc3e4f83f6"),
    capture!("revision-over", invalid, 1385,
        snapshot: 434, "c4481c4d614d025fa7344a38009ca8008f6e3e57e3862801aecb66581775ab39",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("wrong-threads", invalid, 1789,
        snapshot: 89, "c891cbaff8cc399941c3b233dca4325421fdf456d2475a1a6c605a4e402f1133",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("wrong-pinned", invalid, 2193,
        snapshot: 419, "6d4b1eb3749f9434b843f4cca7fe1a625770d09ab287b91e38de9e20e98f8933",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("wrong-drafts", invalid, 2597,
        snapshot: 419, "9f330a291a7ef1021a6c64930e8c26c24d8d6e05079bae7050fd04e7fdd29b1b",
        reply: 68, "0d6b8dcbc71c2f082a4a82a9e12e14bd3c3044f96e3801af0c8a8582e9cd7056"),
    capture!("opaque-child", returned, 2656,
        snapshot: 105, "87b41217a87322ff58ca6b463f14778308232ac26260a0ab07d41df99773f7f7",
        reply: 126, "6e8cdd771e713b56524cef01e165986f5d4c9b77ab4239cdc69d4b8fc365b7f0"),
    capture!("duplicate-id", returned, 2656,
        snapshot: 750, "d91cacb1c0d2cfe337691eafec7f0b1892b13e5e7977c5e65eed21858b399d41",
        reply: 771, "a30ec8b0830312a025a74380634eaebf1f4944e13ab751970a69dcb967b24ad3"),
    capture!("unicode", returned, 2656,
        snapshot: 470, "8c12f21a79e63ac0d457dc61e9bf9cc878d2b93b9ca602ea8a1d2d1c0fa75aa2",
        reply: 495, "28eeb910ee9f6e8651bb78ba6c7cc8f176ad3b76c53f755715e795cb02875355"),
    capture!("whitespace", returned, 2656,
        snapshot: 637, "64b6ccd40ad7fc4071bad5584b8e23eae661ed27cc8ee5093d6a7ebc8b94f8f2",
        reply: 440, "3a2a506b4892a7575446229bf0ac3eea5cdf5ab89584f361c6775f3b074d0eb4"),
    capture!("messages", returned, 2656,
        snapshot: 1189, "4b6734686094f96bd63dd9eaaa1f24f1a01c487883e8a8bd97c01ed268dce53f",
        reply: 1210, "55196de5504848db894bceb87190ac0001e18d6485f5cd68a8caeb3bfd47bd52"),
    capture!("boundary-512", returned, 2656,
        snapshot: 491, "bfc47bbd0dd45be8c15829fa302c3c021bb6d917cc05a0410edfe8c6a8f5af8b",
        reply: 512, "1a6c7e94b493c73dc7ee1ea717020e67ed806a23b025d2e0a5120f54a82af06b"),
    capture!("boundary-513", returned, 2656,
        snapshot: 492, "734e6b995b44bcaf0dd9f99755209f0439fbbb4ad1c586791bb7aad54bb73eba",
        reply: 513, "3f04ca675da20096bfd5baa4c5ce825a07e2940c6e2c44fd6067e9db3f954055"),
    capture!("boundary-2048", returned, 2656,
        snapshot: 2027, "3812b6a4e23901d3836f978884b0e93f079aa608363fb0bb99e3a9520da060e0",
        reply: 2048, "d21707847707e8f2584813a1a76f08efda2ea3946072e003ecc011b1b811d68d"),
    capture!("boundary-2049", oversized, 2652,
        snapshot: 2028, "7405ae4a554a5ec68c0c5c93f8b3ad928a66be692fe2e9a19da6c21e217f5d63",
        reply: 2049, "fe52204036e5f7f6039386cae0d411e3a982849daeeda86a26988f28b76ae6aa"),
    capture!("boundary-4117", oversized, 2652,
        snapshot: 4096, "a9a47c2aecdde456eafef8cc441ea997be5e6a5035c5e3365d224533818bfaaa",
        reply: 4117, "f3772688a39eacec0cf3f454f7f9ad5b34ba7f1eea8c5f87aec07950e1e64ac9"),
];
