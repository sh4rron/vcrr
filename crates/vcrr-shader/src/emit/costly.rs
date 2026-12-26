//! The programs [`super::bitcode::Module::host_multiplies`] works on: those that take 0.02 ms or
//! more of a frame on the card at 1440p. The rest stay as they are, so that a card that has their
//! pipelines keeps them.

pub(super) fn costly(hash: u64) -> bool {
    COSTLY.binary_search(&hash).is_ok()
}

/// How program `hash` reads the rows of sixteen bytes its raw loads lie in, on an NVIDIA card: `None`
/// as it asks for them, else whether a row is shared by the loads of several blocks too
/// (`Module::join_field_rows`) and whether rows off sixteen bytes are turned
/// (`Module::turn_field_rows`). Each program was measured in every way in one run of the city, the
/// frames taking them in turn, and is here only where it took less of the card's time.
pub(super) fn rows(hash: u64) -> Option<Rows> {
    if super::host_multiplies() & 8 == 0 {
        return None;
    }
    let is = |list: &[u64]| list.binary_search(&hash).is_ok();
    let across = is(FAR_ROWS);
    (across || is(NEAR_ROWS)).then(|| Rows { across, turned: is(TURNED_ROWS) })
}

/// What [`rows`] says of a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Rows {
    pub(super) across: bool,
    pub(super) turned: bool,
}

/// Whether the program lowered now takes a structured view of elements of `stride` bytes as one that
/// begins on sixteen bytes, so that its loads can say so ([`rows`]). The host makes such a view begin
/// where the console's does: in the city none of 446,000 of them began elsewhere, where views of
/// single dwords often do. (`descriptor::host` warns if one ever does.)
pub(super) fn whole_rows(stride: u32) -> bool {
    is_rows(stride) && rows(super::by_hash::current_hash()).is_some()
}

/// Whether an element of `stride` bytes is made of whole rows.
fn is_rows(stride: u32) -> bool {
    stride >= 16 && stride.is_multiple_of(16)
}

/// The programs [`super::bitcode::Module::raw_views_from_table`] works on: those that take less of
/// the card's time with it, measured one by one. (Others gain nothing by it, or lose.)
pub(super) fn views_from_table(hash: u64) -> bool {
    VIEWS_FROM_TABLE.binary_search(&hash).is_ok()
}

/// Sorted.
#[rustfmt::skip]
const VIEWS_FROM_TABLE: &[u64] = &[
    0x0d95a0ceb34fc6f1, 0x2c21eabe9e9c0bd4, 0x2dc364df5d3278b8, 0x4a05640ec16718ad,
    0x577248728544d74b, 0x6118bc6caf96212f, 0x627936a28dc0045d, 0x6318f669e4f17d65,
    0x84fa3f0e36ec63f4, 0x87bf9e3f2bf2f052, 0x87e1b24c2ba5f304, 0x940c2635dc1312f4,
    0xea8689d4263d085e,
];

/// [`rows`]: a row is shared by the loads of one block. Sorted.
#[rustfmt::skip]
const NEAR_ROWS: &[u64] = &[
    0x0750cb2d975c7563, 0x085d374c5a795549, 0x0979c5189155cf3f, 0x0f4693d56bb63abc,
    0x19acd330dacc8f32, 0x1b76a3859a228436, 0x1c4b3c0547e3e6fa, 0x235e56869c1ea883,
    0x29f7805ffefc2e63, 0x34992f2b65a789a5, 0x3711fdad456538a1, 0x3e6992c064c72c10,
    0x41746154e1045330, 0x41b1fbed3ee9b8ff, 0x4ee6e34d8e008c63, 0x5cbcffe7dfa18da4,
    0x5cf00dc39042edaf, 0x5ee34f7a7bdae85b, 0x62f761fb777fc811, 0x63381c3250b287fa,
    0x65de113e23fa4fdd, 0x6aeaab055afc4bff, 0x71883e40620a567a, 0x73644c6a0b7b5b35,
    0x78024f1b6bbce527, 0x7ddd1b511732d145, 0x8080af82aaac33df, 0x8bbcbda6008eaa37,
    0x9716fb5c196992bd, 0x97175c2c1a214a2f, 0xa0f0a3c97bd2074d, 0xa6e15c9b7799fbf5,
    0xa73284b60aa303ed, 0xab56a3caa428829c, 0xaddd640519009bb3, 0xb36c288fccc767b0,
    0xb3d05023ed08e15e, 0xb68376181e9c8b2f, 0xba9865c71b8d1947, 0xbb8e58b3ddd93bfd,
    0xc0f0db84d228f441, 0xc7feccae4e01e454, 0xe4a9f58e3acfcf7b, 0xe4cb62d96e50bf06,
    0xe82463dae16a79ee, 0xea2eadde55090b27, 0xedd1598d58e33e4f, 0xee41ebc3eb3fbbdc,
    0xf186652ca89d233f, 0xfc5e66f8f873d3bb,
];

/// [`rows`]: a row is shared by the loads of every block its first one is on the way to. Sorted.
#[rustfmt::skip]
const FAR_ROWS: &[u64] = &[
    0x04b9be3756e8f41c, 0x098fc28e44347a00, 0x18bbb989c875c8fb, 0x1af4a50c7fb40c97,
    0x2af15279e972b948, 0x398971d1222d8f95, 0x5bd95fdec765c0d6, 0x915ed81ea580a276,
    0xb58eb3ca6ee46427, 0xbad01f53f53248e5, 0xfd08d25a8c755b78,
];

/// [`rows`]: of both, those whose rows off sixteen bytes are turned. Sorted.
#[rustfmt::skip]
const TURNED_ROWS: &[u64] = &[
    0x04b9be3756e8f41c, 0x098fc28e44347a00, 0x18bbb989c875c8fb, 0x1af4a50c7fb40c97,
    0x1b76a3859a228436, 0x2af15279e972b948, 0x3711fdad456538a1, 0x398971d1222d8f95,
    0x41746154e1045330, 0x5bd95fdec765c0d6, 0x5cf00dc39042edaf, 0x65de113e23fa4fdd,
    0x8080af82aaac33df, 0x8bbcbda6008eaa37, 0x915ed81ea580a276, 0xa73284b60aa303ed,
    0xb58eb3ca6ee46427, 0xbad01f53f53248e5, 0xc7feccae4e01e454, 0xea2eadde55090b27,
    0xfd08d25a8c755b78,
];

/// Sorted.
#[rustfmt::skip]
const COSTLY: &[u64] = &[
    0x00167d58cc5a78d7, 0x01999631eaafe981, 0x0260409b066ffdbe, 0x02ff12078399abd9,
    0x03c01507703d7449, 0x04b9be3756e8f41c, 0x06295fb1d1aefb78, 0x06bb6e728c7c99bf,
    0x06d8cea6aafd5613, 0x0750cb2d975c7563, 0x0753e7f1ebeb1681, 0x085d374c5a795549,
    0x0908c3a85098c08c, 0x0926a680fc26dcba, 0x093c64546c55554e, 0x0979c5189155cf3f,
    0x098fc28e44347a00, 0x0a2ea81ca59d6510, 0x0a5d4f9047b3dce4, 0x0aa7934094794dbf,
    0x0ae87df57872cddb, 0x0c028454b58543f0, 0x0d95a0ceb34fc6f1, 0x0f4693d56bb63abc,
    0x0fb6c60a7fb33330, 0x11276d0c8bbe180a, 0x117143a278e9a631, 0x11bbed94ee7a3243,
    0x11f05e25425baf60, 0x144249440a4b420e, 0x167501e87c356551, 0x1702071f810bed34,
    0x17af15c4015cb4b6, 0x17e736204a05a105, 0x18bbb989c875c8fb, 0x191ecaed66eea3b1,
    0x19acd330dacc8f32, 0x1af4a50c7fb40c97, 0x1b76a3859a228436, 0x1c4b3c0547e3e6fa,
    0x1c8165626a581de4, 0x1cd9bc634417a981, 0x1d2c970773ce2183, 0x1d4d2029c33ad76f,
    0x1d65098be346d062, 0x1d7b30217b395cd8, 0x1df91ec81a678fd0, 0x1ea7e2dbf731c8dc,
    0x21d27f785da6d2b1, 0x21e71a8255a23fba, 0x230256e20bfd61ab, 0x231d2daa66789312,
    0x235e56869c1ea883, 0x244ca58c13650317, 0x24abbd85477b8da6, 0x24da8a76ee9d2bda,
    0x24f989b98dcb03f0, 0x2561af9577c47289, 0x25ebc92075b62822, 0x26319e68357cef57,
    0x26b8bbb2e7ae4dc6, 0x27eda70a9b51b1b7, 0x2809db6c31de483d, 0x296d62427f26f69f,
    0x29f7805ffefc2e63, 0x2a0ff05e1e1fdf16, 0x2af15279e972b948, 0x2bf91065944bcff4,
    0x2c21eabe9e9c0bd4, 0x2d0cace65bc05bb2, 0x2dc364df5d3278b8, 0x2f03a2df10503cef,
    0x2fe078146e7045ff, 0x3084ebdc38f9b9ec, 0x34992f2b65a789a5, 0x34fb51b8a0312e82,
    0x3592426e3e9142d8, 0x3711fdad456538a1, 0x38ad582f523fd7cf, 0x398971d1222d8f95,
    0x39f0e9aeb156a61c, 0x3a087a87f2a2ad3c, 0x3a6594961b9247e7, 0x3b408d7e675fddc5,
    0x3b471c122be79b3e, 0x3b9d6c2ddaae83d8, 0x3c0e984537499224, 0x3c5c65da75c5a0ad,
    0x3e6992c064c72c10, 0x4031c6c05fa7ec48, 0x41746154e1045330, 0x41b1fbed3ee9b8ff,
    0x42683eebec081520, 0x43e24028d4a1faef, 0x43fc2af1f70920f1, 0x441c0b3940ddfa2d,
    0x456f02b52910aabc, 0x46539424133f9b74, 0x47ec43235084505f, 0x488b12f581b37bfc,
    0x488bc9fa457323b5, 0x48e74d16cbfa45e3, 0x49adec105943fef3, 0x4a05640ec16718ad,
    0x4a1a6cda9de2974b, 0x4b3d2c8f7a15e7a1, 0x4d13d75c51c8ffca, 0x4e65e4280be47b4b,
    0x4ee6e34d8e008c63, 0x4fb416369fc50b6e, 0x506b9f66f23c9c0a, 0x512416d975ace48b,
    0x51e19585b4753814, 0x53bf43a0abccda0e, 0x545138fdb1d94e1b, 0x5460ce5f3b925eee,
    0x5510a9fd27ceb4b1, 0x55679a0547649d0b, 0x56a84ca73fca9a9c, 0x573d1857e903fab5,
    0x577248728544d74b, 0x58c9487ae46facf1, 0x58d926085fca4999, 0x5964b734c70b91eb,
    0x59b1ba494f18c894, 0x5a51983c7d66607b, 0x5ad3a82b1c3cc63a, 0x5b6eed17c131f881,
    0x5bd95fdec765c0d6, 0x5c6224a6bc3a4066, 0x5cbcffe7dfa18da4, 0x5cf00dc39042edaf,
    0x5ee34f7a7bdae85b, 0x60422bd8ecd0ba6f, 0x6118bc6caf96212f, 0x62306a1922b106e8,
    0x627936a28dc0045d, 0x62f761fb777fc811, 0x6318f669e4f17d65, 0x631d7f5bc2692fd2,
    0x63381c3250b287fa, 0x643101624bd14159, 0x64ea0f3428db6a24, 0x6539386abadf88c7,
    0x659fd97066bea4fc, 0x65de113e23fa4fdd, 0x660814153af43185, 0x6695d7f5e3f6d351,
    0x6697dff15287e544, 0x66d484832187660b, 0x674e860f9713b8ce, 0x68029c67dca01425,
    0x6871d6e4b3ac9a10, 0x6aeaab055afc4bff, 0x6bb493a39685ddcc, 0x6d7fe7745ab9c6d8,
    0x71883e40620a567a, 0x72c739b61097456d, 0x731a39171b568298, 0x73644c6a0b7b5b35,
    0x764ca63daec9c616, 0x776d835da5ffa646, 0x78024f1b6bbce527, 0x78a7a69c077ecfdc,
    0x791a92afb55bdaf6, 0x7affbd5bbaa830f3, 0x7ddd1b511732d145, 0x7de0f9db96ddd295,
    0x7f99b1cc7ccb0f1b, 0x8080af82aaac33df, 0x811d22a5c9d794db, 0x818a9a0ec6a53abb,
    0x82a2ad6d07417d36, 0x82ba5eae46a856a4, 0x8321022826281144, 0x84cab312955c0693,
    0x84f26a52a0d16172, 0x84fa3f0e36ec63f4, 0x87bf9e3f2bf2f052, 0x87df99711607dd60,
    0x87e1b24c2ba5f304, 0x8883852463c3c70d, 0x89069e131eabee03, 0x89a622617919c92a,
    0x89f4093036398691, 0x8b2cc3b9953f7d3a, 0x8bbcbda6008eaa37, 0x8cb27ccf2d50c606,
    0x8d7bf99583310094, 0x8dd8d739047fe557, 0x8f9eb68d0c6dd5cf, 0x903776ba469c8bac,
    0x9146291b38ea9ce1, 0x915ed81ea580a276, 0x91980dc12cb0969a, 0x939cfeb940ab3530,
    0x93cbd0fbe56c13e3, 0x940c2635dc1312f4, 0x94d281151ca58b4f, 0x94f9e4c0e61267e1,
    0x9716fb5c196992bd, 0x97175c2c1a214a2f, 0x982f3cccd5c04294, 0x9938c251a313fe28,
    0x9a6eb0b35e956927, 0x9b330a4c15bc3e97, 0x9b75e0fbdd13c3aa, 0x9bfc2a16c35cb95b,
    0x9c21ed0b8e1a3435, 0x9d1d228b02e56a96, 0x9d4962b03185c07b, 0x9f017d9011377efa,
    0x9ff3db5ab8609686, 0xa0f0a3c97bd2074d, 0xa25ed0e3d4d521ba, 0xa2907e24f58f7484,
    0xa3d1a26ad0c8c2cd, 0xa53a7977fe762268, 0xa5dcdb5ab74beaeb, 0xa64f464c720ebaed,
    0xa6a6702e5c2a8ba9, 0xa6e15c9b7799fbf5, 0xa73284b60aa303ed, 0xa944b2f732760372,
    0xa9a0b814cd938ec0, 0xab5455fc6abb804f, 0xab56a3caa428829c, 0xadb3ace598f95ee2,
    0xadc5c689b0552cc2, 0xaddd640519009bb3, 0xb0e293b1b8fa5a77, 0xb1317a69b11072be,
    0xb22a16a178976e1b, 0xb30b0ce52e51bc0c, 0xb36c288fccc767b0, 0xb37565055f2f7d3b,
    0xb3d05023ed08e15e, 0xb58eb3ca6ee46427, 0xb68376181e9c8b2f, 0xb7a7fb5ba5934a89,
    0xb7a81f5b96f4ca93, 0xb80cd30e37e3fa05, 0xb8f3f7979d6bbc50, 0xb9ed861b05394e93,
    0xba8d52f4ea1a1bac, 0xba8d7e9186d13c60, 0xba9865c71b8d1947, 0xbad01f53f53248e5,
    0xbad29c92addfa881, 0xbb17060a3ca7b24d, 0xbb8e58b3ddd93bfd, 0xbbc8a9d9207f6dcf,
    0xbc6ca78d5425c179, 0xbe6ce5d849d51127, 0xc0f0db84d228f441, 0xc381deaed1adb29e,
    0xc3ba22ec6fc5dd4a, 0xc4183d3cbee28e8e, 0xc47e03e0e3946741, 0xc519f7a7946e3702,
    0xc5310733d58458c8, 0xc5d4ff74b695d1f2, 0xc7feccae4e01e454, 0xc89489afd89ee7f0,
    0xc89f7bd38af4f529, 0xcb6adcc6da2613ff, 0xcf7742ebb4352857, 0xcf7a9d328289d2a8,
    0xd0130073bb6f7a7d, 0xd141233c6ef29641, 0xd166c341988178de, 0xd27a28b2a81e6227,
    0xd2e683031b764939, 0xd3e5b737ea7cc150, 0xd42a2d8a9d2c954a, 0xd46dfa0a902264ca,
    0xd5131e7000dad14f, 0xd9fcb8a4425fc59b, 0xdb875f50a166bd91, 0xdd411d22d78b3625,
    0xddff4833d895caf0, 0xdea09b0bb4ee04b3, 0xdf4b2c7798c14c90, 0xdfa53500ff122e4e,
    0xdfafaf385b2f94e8, 0xe070816c3b889df0, 0xe370f602fa0db9b2, 0xe38865315b050ed9,
    0xe3bcc5316b65b7b0, 0xe4a9f58e3acfcf7b, 0xe4cb62d96e50bf06, 0xe5a6ec7657990b89,
    0xe732a8b4bea4c0dd, 0xe82463dae16a79ee, 0xea2eadde55090b27, 0xea8689d4263d085e,
    0xeae3498e6553afa8, 0xebe4e53f031f5249, 0xec04f2362b9755db, 0xedc1cad8ffb79bc9,
    0xedd1598d58e33e4f, 0xee41ebc3eb3fbbdc, 0xeea21ef295437d8e, 0xef05293f6107fc99,
    0xef5409053e14aa82, 0xf0c91b4d2578f5bf, 0xf186652ca89d233f, 0xf1eff11f31566a6e,
    0xf22a76fcb967ee59, 0xf23ac5187c49056a, 0xf3c75a8647f760c7, 0xf41afb810c1e29c6,
    0xf64bac83df2ea939, 0xf758c2f8e6b9b517, 0xf7e1d1eb6ccd3923, 0xf841ad74ec6e7367,
    0xf8425d3c03df62a0, 0xfb93cb23cbe58dc0, 0xfbf743aed16d2bcd, 0xfc5e66f8f873d3bb,
    0xfd08d25a8c755b78, 0xfd46520032208bed, 0xfd8393c7f4e0e3da, 0xfe660f2d6d57de76,
    0xff2afa5e9a460ff0,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_are_sorted_and_name_a_program_once() {
        for list in [COSTLY, VIEWS_FROM_TABLE, NEAR_ROWS, FAR_ROWS, TURNED_ROWS] {
            assert!(list.is_sorted_by(|a, b| a < b));
        }
    }

    /// The rows are worked on behind the costly programs' other passes, one way for each program.
    #[test]
    fn a_program_read_by_rows_is_costly_and_in_one_list() {
        for hash in NEAR_ROWS.iter().chain(FAR_ROWS) {
            assert!(costly(*hash), "{hash:016x}");
        }
        assert!(NEAR_ROWS.iter().all(|hash| FAR_ROWS.binary_search(hash).is_err()));
        assert!(TURNED_ROWS.iter().all(|hash| NEAR_ROWS.binary_search(hash).is_ok() || FAR_ROWS.binary_search(hash).is_ok()));
    }

    #[test]
    fn an_element_is_rows_only_by_sixteens() {
        assert_eq!([0, 4, 8, 16, 20, 32, 100, 112].map(is_rows), [false, false, false, true, false, true, false, true]);
    }
}
