//! Retail 1.0.2.1. Verify mutable globals through instructions that address them.
//! Adapted from upstream v0.9.0, GPL-3.0-or-later

pub(super) const RING_INDEX: usize = 0x4e6cf90;
pub(super) const SELECTOR_GETTER: usize = 0x5154180;
pub(super) const VALID_PARTITION: usize = 0x4fd8570;
pub(super) const EXPOSURE: usize = 0x50ccad0;
pub(super) const INDIRECT_VIEW: usize = 0x55beea0;
pub(super) const SUN_BIND: usize = 0x1d9830;
pub(super) const BIND_TEXTURE: usize = 0x4e2f6f0;
pub(super) const SUN_TARGET: usize = 0x3293020;
pub(super) const INIT_DESC: usize = 0x501f4a0;
pub(super) const CREATE_TARGET: usize = 0x1647940;
pub(super) const RELEASE_TARGET: usize = 0x529c130;
pub(super) const DISPATCH: usize = 0x56a20;
pub(super) const MASK_PASS: usize = 0x35d9a60;
pub(super) const FIRST_GATHER: usize = 0x356ec40;
pub(super) const SECOND_GATHER: usize = 0x356f2b0;
pub(super) const TEMPORAL: usize = 0x356fd10;
pub(super) const LIGHTING: usize = 0x35db660;
pub(super) const CREATE_GUIDES: usize = 0x5706610;
pub(super) const DESTROY_GUIDES: usize = 0x355cbe0;
pub(super) const TRANSITION: usize = 0x4dbce00;
pub(super) const FLUSH: usize = 0x4e34020;
pub(super) const TAKE_LIST: usize = 0x188430;
pub(super) const COLLECTOR: usize = 0x4f90330;
pub(super) const COLLECTOR_GATE: usize = 0x82c660;
pub(super) const WEATHER_RADIUS: usize = 0x4e507f0;
pub(super) const EXPAND: usize = 0x4e50940;
pub(super) const CLIP_INDEX: usize = 0x4e50630;
pub(super) const CLIP_PACK: usize = 0x4e506f0;
pub(super) const CLIP_JITTER: usize = 0x6e3250;

pub(super) const HIT_RING: usize = 0x8406368;
pub(super) const MATERIAL_TABLE: usize = 0x75df140;
pub(super) const MAIN_SCENE: usize = 0x8527dc8;
pub(super) const SELECTOR: usize = 0x8527e02;
pub(super) const DIRECTION: usize = 0x8617f90;
pub(super) const STRENGTH: usize = 0x8617fa0;
pub(super) const TINT: usize = 0x8617fb0;
pub(super) const SUN: usize = 0x8617e50;
pub(super) const GI_ENABLED: usize = 0x876a0d8;
pub(super) const PARITY: usize = 0x876a128;
pub(super) const GI_VALID: usize = 0x876a180;
pub(super) const DIFFUSE: usize = 0x876a1f0;
pub(super) const DIFFUSE_SRV: usize = 0x876a210;
pub(super) const SUN_TEXTURE: usize = 0x84dcc30;
pub(super) const SUN_KEY: usize = 0x8fcf874;
pub(super) const ALBEDO: usize = 0x9188b40;
pub(super) const NORMAL: usize = 0x9188b48;
pub(super) const GUIDE: usize = 0x9188b50;
pub(super) const DEPTH: usize = 0x7665bc0;
pub(super) const COAT: usize = 0x876e980;
pub(super) const FLAGS: usize = 0x8d41f58;
pub(super) const SPEC_PARITY: usize = 0x876e190;
pub(super) const COAT_VIEW: usize = 0x876e990;
pub(super) const FLAGS_VIEW: usize = 0x8d41f70;
pub(super) const FLAGS_SRV: usize = 0x8d41f78;
pub(super) const TRACKED: usize = 0xa943ab8;
pub(super) const VIEWPORTS: usize = 0xa94bbb0;
pub(super) const RECORDED: usize = 0xa210d10;
pub(super) const RENDERED: usize = 0xa210d14;
pub(super) const SOURCE_COUNT: usize = 0x898228c;
pub(super) const SOURCES: usize = 0x8982290;
pub(super) const TRANSLUCENT: usize = 0x876a240;
pub(super) const TRANSLUCENT_UAV: usize = 0x876a250;
pub(super) const SIGNED_DEPTH: usize = 0x876a270;
pub(super) const SIGNED_DEPTH_UAV: usize = 0x876a280;
pub(super) const OCT_NORMAL: usize = 0x876a290;
pub(super) const OCT_NORMAL_UAV: usize = 0x876a2a0;
pub(super) const META: usize = 0x876a2b0;
pub(super) const META_UAV: usize = 0x876a2c0;
pub(super) const HALF: usize = 0x876a310;
pub(super) const HALF_UAV: usize = 0x876a320;
pub(super) const SPEC_HISTORY: usize = 0x876e8f0;
pub(super) const SPEC_SPATIAL: usize = 0x876e330;
pub(super) const DIFFUSE_UAV: usize = 0x876a200;
pub(super) const HALF_ENABLED: usize = 0x876a300;
pub(super) const RETAINED_VIEW: usize = 0x876a3c0;
pub(super) const RETAINED_A: usize = 0x876a2d0;
pub(super) const RETAINED_B: usize = 0x876a2e0;
pub(super) const RETAINED_X: usize = 0x876a520;
pub(super) const RETAINED_Y: usize = 0x876a470;
pub(super) const RETAINED_Z: usize = 0x876a5c0;

pub(super) const VIEWPORT_STRIDE: usize = 0x730;
pub(super) const VIEWPORT_ORIGIN: usize = VIEWPORTS + 0xf0; // 0xa94bca0

type Guard = (usize, &'static [u8]);

// The RIP displacement ends just before any trailing immediate. Tie the offsets
// consumed by the hooks to the checked instructions, including indexed tables.
const fn reference(at: usize, code: &'static [u8], target: usize, trailing: usize) -> Guard {
    let i = code.len() - trailing - 4;
    let disp = i32::from_le_bytes([code[i], code[i + 1], code[i + 2], code[i + 3]]);
    assert!((at + code.len()).wrapping_add_signed(disp as isize) == target);
    (at, code)
}

#[rustfmt::skip]
pub(super) const GUARDS: &[Guard] = &[
    // Original entry points. Dispatch, flush and take are subsequently hooked by Native.
    (RING_INDEX, b"\x56\x57\x48\x83\xec\x28\x8b\x05\x90\xbb\xf9\x01"),
    (VALID_PARTITION, b"\x48\x8b\x41\x08\x89\xd2\x48\x83\x3c\xd0\x00\x0f\x85\x0f\x00\x00\x00"),
    (EXPOSURE, b"\x48\x63\x05\x4d\xac\x69\x03\x48\x8d\x0d\x12\xaa\x69\x03"),
    (BIND_TEXTURE, b"\x41\x57\x41\x56\x56\x57\x53\x48\x83\xec\x20\x48\x89\xd7"),
    (SUN_TARGET, b"\x48\x8b\x05\x09\x9c\x24\x05\xc3"),
    (INIT_DESC, b"\x56\x53\x44\x0f\xb7\x5c\x24\x50\x8a\x44\x24\x40"),
    (CREATE_TARGET, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53"),
    (RELEASE_TARGET, b"\x56\x48\x83\xec\x20\x66\xbe\xff\xff\x66\xf0\x0f\xc1\x71\x10"),
    (DISPATCH, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53"),
    (MASK_PASS, b"\x41\x57\x41\x56\x56\x57\x55\x53\x48\x83\xec\x38"),
    (FIRST_GATHER, b"\x56\x48\x83\xec\x30\x80\x3d\x8c\xb4\x1f\x05\x01"),
    (SECOND_GATHER, b"\x41\x57\x41\x56\x56\x57\x55\x53\x48\x83\xec\x28"),
    (TEMPORAL, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53"),
    (LIGHTING, b"\x41\x56\x56\x57\x53\x48\x83\xec\x48\x8b\x05\xbd\xd4\x82\x03"),
    (CREATE_GUIDES, b"\x41\x57\x41\x56\x41\x54\x56\x57\x55\x53\x48\x81\xec\xc0\x00\x00\x00"),
    (DESTROY_GUIDES, b"\x48\x83\xec\x28\x48\x8b\x0d\x75\xd1\x20\x05\xe8\x70\xbc\x61\xfe"),
    (TRANSITION, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53"),
    (FLUSH, b"\x83\xb9\xa0\xb1\x01\x00\x00\x0f\x85\xb3\xe0\x1f\xfb"),
    (TAKE_LIST, b"\x41\x56\x56\x57\x53\x48\x83\xec\x28\x4c\x8b\x71\x08"),
    (COLLECTOR, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53"),
    (COLLECTOR_GATE, b"\x48\x83\xec\x28\x8b\x05\xc2\xc4\x5d\x06"),
    (WEATHER_RADIUS, b"\x56\x57\x48\x83\xec\x58\xc5\x78\x29\x44\x24\x40"),
    (EXPAND, b"\x41\x57\x41\x56\x56\x57\x55\x53\x48\x81\xec\xc8\x00\x00\x00"),
    (CLIP_INDEX, b"\x0f\xb7\xc1\xc3"),
    (CLIP_PACK, b"\xc5\xf8\x28\x02\xc5\xf0\x57\xc9\xc5\xe2\x5f\xc9"),
    (CLIP_JITTER, b"\x56\x57\x53\x48\x83\xec\x20\x8b\x05\xcf\x58\x72\x06"),
    // The consumer calls the ring helper and indexes by the returned slot.
    (0x16f0426, b"\x48\x8b\x3d\x3b\x5f\xd1\x06\x48\x89\xf9"),
    reference(0x16f0430, b"\xe8\x5b\xcb\x77\x03", RING_INDEX, 0),
    (0x16f0435, b"\x89\xc0\x4c\x8b\x04\xc7"),
    // Selector, sun vector, indirect ping-pong and sun binding chain.
    (0x5154180, b"\x0f\xb6\x05\x7b\x3c\x3d\x03\xc3"),
    (0x5339370, b"\xc5\xf8\x28\x05\x18\xec\x2d\x03\xc5\xf8\x29\x01\xc3"),
    (0x55beea0, b"\x80\x3d\x31\xb2\x1a\x03\x01\x75\x34\x80\x3d\xd0\xb2\x1a\x03\x01\x75\x2b\x8b\x0d\x70\xb2\x1a\x03\xb8\x01\x00\x00\x00\x48\x8d\x15\x2c\xb3\x1a\x03\x48\x29\xc8\x48\x83\x3c\xc2\x00\x74\x1c\x48\x8d\x0d\x3b\xb3\x1a\x03\x48\x8d\x04\xc1\x48\x8b\x00\xc3"),
    (0x1d9830, b"\x48\x8b\x05\xf9\x33\x30\x08\x48\x8b\x48\x08\xe9\x00\x00\x00\x00\x48\x89\xca\x0f\xb7\x0d\x2a\x60\xdf\x08\xe9\xa1\x5e\xc5\x04"),
    // Viewport origin, source stride, spot filter and XMM3. Then the inverted-Z and pixel jitter fields.
    (0x4f904bb, b"\x48\x69\xc0\x30\x07\x00\x00\xc4\xa1\x78\x28\x84\x30\xf0\x00\x00\x00"),
    (0x4f90780, b"\x49\x83\xc6\x20"),
    (0x4f90792, b"\x41\xf6\x46\x1f\x02\x74\xe7\x4d\x8b\x6e\x08\x41\x0f\xb7\x6e\x1c\x49\x8b\x85\x90\x00\x00\x00\x80\x3c\x28\x02"),
    (0x4f9039d, b"\xc5\xf8\x28\xf3"),
    (0x28ef268, b"\x0f\xb6\x86\x47\x01\x00\x00"),
    (0x28ef638, b"\xc5\xfa\x11\x84\x99\x18\x01\x00\x00\xc5\xfa\x11\x8c\x99\x20\x01\x00\x00\xc5\xf2\x59\x0d\xb2\x01\x86\x03\xc5\xfa\x58\xc0\x48\x8d\x54\x24\x30\xc5\xfa\x11\x02\xc5\xfa\x11\x4a\x04"),
    // Direct calls within the collector and the stock GI/probe paths (never disable title GI).
    reference(0x4f903b6, b"\xe8\xa5\xc2\x89\xfb", COLLECTOR_GATE, 0),
    reference(0x4f90800, b"\xe8\x3b\x01\xec\xff", EXPAND, 0),
    reference(0x4f90826, b"\xe8\xc5\xff\xeb\xff", WEATHER_RADIUS, 0),
    reference(0x4f908ea, b"\xe8\x41\xfd\xeb\xff", CLIP_INDEX, 0),
    reference(0x4f90925, b"\xe8\xc6\xfd\xeb\xff", CLIP_PACK, 0),
    reference(0x22a3b5, b"\xe8\xa6\xf7\xff\xff", 0x229b60, 0),
    reference(0x15b4b7b, b"\xe8\x60\x20\xfb\x01", 0x3566be0, 0),
    reference(0x15b571c, b"\xe8\xcf\xc0\xfb\x01", 0x35717f0, 0),
    reference(0x15b5758, b"\xe8\xc3\xc0\xfb\x01", 0x3571820, 0),
    reference(0x15b62dc, b"\xe8\xbf\xb7\xfb\x01", 0x3571aa0, 0),
    reference(0x15b62f5, b"\xe8\x56\xc5\xfb\x01", 0x3572850, 0),
    // The live values themselves are not image signatures.
    reference(0x16f0426, b"\x48\x8b\x3d\x3b\x5f\xd1\x06", HIT_RING, 0),
    reference(0x2473100, b"\x48\x8b\x0d\x39\xc0\x16\x05", MATERIAL_TABLE, 0),
    reference(0x27fed6, b"\x48\x8b\x0d\xeb\x7e\x2a\x08", MAIN_SCENE, 0),
    reference(0x5154180, b"\x0f\xb6\x05\x7b\x3c\x3d\x03", SELECTOR, 0),
    reference(0x5339370, b"\xc5\xf8\x28\x05\x18\xec\x2d\x03", DIRECTION, 0),
    reference(0x5339350, b"\xc5\xfa\x10\x05\x48\xec\x2d\x03", STRENGTH, 0),
    reference(0xa956e0, b"\xc5\xf8\x28\x05\xc8\x28\xb8\x07", TINT, 0),
    reference(0x668bb0, b"\xc5\xf8\x28\x05\x98\xf2\xfa\x07", SUN, 0),
    reference(0x55beea0, b"\x80\x3d\x31\xb2\x1a\x03\x01", GI_ENABLED, 1),
    reference(0x55beeb2, b"\x8b\x0d\x70\xb2\x1a\x03", PARITY, 0),
    reference(0x55beea9, b"\x80\x3d\xd0\xb2\x1a\x03\x01", GI_VALID, 1),
    reference(0x55beebd, b"\x48\x8d\x15\x2c\xb3\x1a\x03", DIFFUSE, 0),
    reference(0x55beece, b"\x48\x8d\x0d\x3b\xb3\x1a\x03", DIFFUSE_SRV, 0),
    reference(0x1d9830, b"\x48\x8b\x05\xf9\x33\x30\x08", SUN_TEXTURE, 0),
    reference(0x1d9843, b"\x0f\xb7\x0d\x2a\x60\xdf\x08", SUN_KEY, 0),
    reference(0x1d9914, b"\x48\x8b\x15\x25\xf2\xfa\x08", ALBEDO, 0),
    reference(0x1d9925, b"\x48\x8b\x15\x1c\xf2\xfa\x08", NORMAL, 0),
    reference(0x1d9939, b"\x48\x8b\x15\x10\xf2\xfa\x08", GUIDE, 0),
    reference(0x1edbb9c, b"\x4c\x8b\x05\x1d\xa0\x78\x05", DEPTH, 0),
    reference(0x4d6ff6, b"\x4c\x8d\x3d\x83\x79\x29\x08", COAT, 0),
    reference(0xcd1791, b"\x4c\x8b\x05\xc0\x07\x07\x08", FLAGS, 0),
    reference(0x4d6fea, b"\x48\x63\x05\x9f\x71\x29\x08", SPEC_PARITY, 0),
    reference(0x1eec1c2, b"\x4c\x8b\x05\xc7\x27\x88\x06", COAT_VIEW, 0),
    reference(0xcd1875, b"\x4c\x8b\x05\xf4\x06\x07\x08", FLAGS_VIEW, 0),
    reference(0x356fd00, b"\x48\x8b\x05\x71\x22\x7d\x05", FLAGS_SRV, 0),
    reference(0x16f0447, b"\x66\x3b\x05\x6a\x36\x25\x09", TRACKED, 0),
    reference(0x4f9046c, b"\x4c\x8d\x35\x3d\xb7\x9b\x05", VIEWPORTS, 0),
    reference(0x28ef56d, b"\x48\x63\x1d\x9c\x17\x92\x07", RECORDED, 0),
    reference(0x38430, b"\x48\x63\x05\xdd\x88\x1d\x0a", RENDERED, 0),
    reference(0x4f903c3, b"\x8b\x35\xc3\x1e\x9f\x03", SOURCE_COUNT, 0),
    reference(0x4f9051b, b"\x4c\x8d\x35\x6e\x1d\x9f\x03", SOURCES, 0),
    reference(0x3566996, b"\x48\x8d\x05\xa3\x38\x20\x05", TRANSLUCENT, 0),
    reference(0x3566978, b"\x4c\x8d\x2d\xd1\x38\x20\x05", TRANSLUCENT_UAV, 0),
    reference(0x35669f1, b"\x48\x8d\x15\x78\x38\x20\x05", SIGNED_DEPTH, 0),
    reference(0x35669ea, b"\x48\x8d\x05\x8f\x38\x20\x05", SIGNED_DEPTH_UAV, 0),
    reference(0x3566a1e, b"\x48\x8d\x15\x6b\x38\x20\x05", OCT_NORMAL, 0),
    reference(0x3566a17, b"\x48\x8d\x05\x82\x38\x20\x05", OCT_NORMAL_UAV, 0),
    reference(0x35669c4, b"\x48\x8d\x15\xe5\x38\x20\x05", META, 0),
    reference(0x35669bd, b"\x48\x8d\x05\xfc\x38\x20\x05", META_UAV, 0),
    reference(0x3566ad2, b"\x48\x8d\x15\x37\x38\x20\x05", HALF, 0),
    reference(0x3566acb, b"\x48\x8d\x05\x4e\x38\x20\x05", HALF_UAV, 0),
    reference(0x4d5b4f, b"\x4c\x8d\x05\x9a\x8d\x29\x08", SPEC_HISTORY, 0),
    reference(0x356f2a0, b"\x48\x8b\x05\x89\xf0\x1f\x05", SPEC_SPATIAL, 0),
    reference(0x3566955, b"\x4c\x8d\x3d\xa4\x38\x20\x05", DIFFUSE_UAV, 0),
    reference(0x35664ea, b"\x48\x8b\x35\x0f\x3e\x20\x05", HALF_ENABLED, 0),
    reference(0x3566897, b"\x48\x8d\x35\x22\x3b\x20\x05", RETAINED_VIEW, 0),
    reference(0x356640c, b"\x48\x8b\x35\xbd\x3e\x20\x05", RETAINED_A, 0),
    reference(0x3566431, b"\x48\x8b\x35\xa8\x3e\x20\x05", RETAINED_B, 0),
    reference(0x35668f3, b"\x4c\x8d\x3d\x26\x3c\x20\x05", RETAINED_X, 0),
    reference(0x35668cb, b"\x48\x8d\x35\x9e\x3b\x20\x05", RETAINED_Y, 0),
    reference(0x3566903, b"\x4c\x8d\x25\xb6\x3c\x20\x05", RETAINED_Z, 0),
];
