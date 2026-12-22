//! DXIL emission (decision 0003, step 3): a console vertex, pixel, compute
//! or mesh shader as a PC DXIL container (SM 6.6) that host D3D12 accepts.
//! Compute shaders keep the console's thread-group size; one that depends
//! on the lane layout (cross-lane operations) declares the console's wave
//! size (`WaveSize`), so the host device must support it.
//!
//! What the host binds for a translated shader ([`HostShader`]):
//!
//! * **User data** at `b0, space 0` (32-bit root constants or a constant
//!   buffer, per stage): dword `index` holds a root parameter's value, as
//!   [`UserData`] lists. A root-constant dword is the constant. A view
//!   table (CBV/SRV/UAV) is the byte offset of its list in
//!   `t<`[`SLOT_TABLES`]`>` times 8 (below); a sampler table is the byte
//!   offset of its first descriptor in its heap, the descriptor index times
//!   16 (the console's descriptor size). The code adds offsets in the
//!   console's units (32 bytes a view descriptor, 16 a sampler). The heap
//!   bases of dynamic resources are 0 and not listed.
//! * **Descriptors** through SM 6.6 `ResourceDescriptorHeap[]` and
//!   `SamplerDescriptorHeap[]`. The root signature needs
//!   `CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED` and `SAMPLER_HEAP_DIRECTLY_INDEXED`.
//!   - A view descriptor loaded through a root parameter of type `Table` is
//!     the view at the heap slot the host wrote in dword (address / 32) of
//!     the raw buffer `t<`[`SLOT_TABLES`]`>` in [`ROOT_CBV_SPACE`] (listed
//!     in [`HostShader::root_srvs`]): the stage's lists of host view slots,
//!     one per view table.
//!   - A table's constant view is no descriptor of its own: the dword of
//!     its list says where its constants lie, in the raw view of the title
//!     memory the card reads in place ([`heap_view_slot`], by offset:
//!     [`CONSTANTS_IN_HEAP`]) or at the start of a raw view the host made
//!     for them, and the scalar loads of the console code read raw bytes
//!     there.
//!   - A sampler descriptor through a table, and any descriptor through the
//!     heap itself (root types `ResourceHeap`, `SamplerHeap`: an index the
//!     program computes), is at the index the console address gives: the
//!     host heaps keep the title's order for the title's own slots. A
//!     computed view index is clamped to [`view_title_limit`], the null
//!     slot that ends the title's slots in the host heap.
//! * **Immediate samplers** as static samplers `s<n>, space 0`, `n` the
//!   position in [`HostShader::samplers`] (the console sampler words) and
//!   [`HostShader::static_samplers`] (the same decoded into a D3D12 static
//!   sampler description). Comparison sampling: an
//!   immediate sampler it uses has a comparison filter there (bit 0x80);
//!   a heap sampler it uses must be a comparison sampler on the host.
//! * **Root CBVs and root SRVs** (raw buffers) as root descriptors
//!   `b<i>` / `t<i>` in [`ROOT_CBV_SPACE`], `i` the title's root parameter
//!   index ([`HostShader::root_cbvs`], [`HostShader::root_srvs`]); the
//!   address the title sets is the buffer's.
//! * **Vertex fetch**. The title's mesh and
//!   vertex programs fetch vertices themselves with typed-format loads
//!   (`tbuffer_load_format_*`): the format (8_8_8_8 unorm, 16_16 snorm,
//!   2_10_10_10 unorm, 8_8_8_8 and 16_16_16_16 uint...) is in the
//!   instruction, so the translation reads raw bytes and converts them
//!   itself. Their descriptors are built around a root SRV (stride 1, no
//!   record limit): the host binds the root SRV `t<slot>` above with the
//!   address the title sets, nothing more. The vertex index, the stride
//!   and the attribute offset are the shader's own arithmetic on data in
//!   that buffer (per-stream headers), not descriptor fields.
//! * **Buffer views in the heap** are declared by how the shader reads
//!   them: raw (ByteAddressBuffer) for dword loads and stores, atomics and
//!   typed-format loads without an index; structured with the used-resource
//!   entry's stride when indexed; typed with four 32-bit float channels for
//!   `buffer_load_format_*` and `buffer_store_format_*`. The host's view at
//!   that index must be of that kind and start at the console descriptor's
//!   base address (raw: `R32_TYPELESS` with the raw flag), whatever kind the
//!   title's view description says. Typed-format loads from heap
//!   descriptors (1,024 world compute programs, ray-tracing material
//!   resolves) read raw views this way.
//!
//! * **Texture atomics** use a scalar integer UAV. The host binds R32_UINT
//!   for 32-bit operations and R32G32_UINT for 64-bit operations. The latter
//!   require SM 6.6 atomic support on typed and descriptor-heap resources.
//!
//! Entry points: [`translate`] (container bytes as the title passes them
//! at pipeline creation → [`HostShader`]), [`emit`] (the same with the
//! earlier stages already run). The root constants of each stage must
//! cover [`HostShader::user_data_dwords`]. Stability: these types and the
//! binding scheme are what pipeline creation builds on; changes are
//! announced.
//! * **Signatures** as the console container has them (same semantics,
//!   registers and masks), so the input layout and stage linking are the
//!   title's; pixel outputs are plain 32-bit values.
//! * **Mesh shaders** ([`HwStage::Ms`], `ms_6_6`): user data and
//!   descriptors as above (the root constants visible to the mesh stage);
//!   the pipeline is a mesh pipeline (pipeline-state stream, no input
//!   layout) with the title's pixel shader. The thread group is the
//!   console's in lanes (`[numthreads]` in the DXIL), the vertex and
//!   primitive maxima its own, triangles only, no wave size required. The
//!   console numbers groups in x only: the draw path passes the title's
//!   count as `DispatchMesh(x, 1, 1)`. Per-primitive outputs (`PSG1`) are
//!   the console's, without `SV_PrimitiveID` and `SV_CullPrimitive` (the
//!   console never exports them).
//! * **Rectangle lists** ([`rect_list_gs`], `gs_6_6`): the console draws a
//!   rectangle from three vertices; the host has no such topology. A
//!   pipeline the title makes for rectangles (topology type 19) gets a
//!   geometry shader of ours between the translated vertex and pixel
//!   shaders and draws triangle lists with the title's own vertex counts.
//!   It binds nothing.

mod alike;
mod bitcode;
/// Typed buffer accesses run on the host GPU (normalized codes, d16 data).
#[cfg(test)]
mod buffer_tests;
#[cfg(test)]
mod execz_tests;
pub(crate) mod by_hash;
pub use by_hash::{code_key, latch_rr_shader_gate, parse_rr_rt_blend, rr_rt_blend_excluded_hashes, rr_rt_blend_excluded_hashes_for, rr_rt_blend_for, rr_shader_gate, rules_for, set_host_nvidia_windows, shadow_atlas_layout_hashes, submerged_volume_columns_hash};
pub mod sites;
mod const_fold;
pub use const_fold::{ConstAssumption, ConstAssumptions, ConstKind, translate_with_const_assumptions};
mod container;
mod counted;
mod f16native;
#[cfg(any(feature = "host", all(test, windows)))]
pub mod host;
mod interphigh;
pub mod hdr_join;
mod join;
mod lower;
mod made;
mod meshexact;
mod own_bits;
mod rect;
mod sampler;
mod shader;
mod threading;
pub(crate) mod tile_balance;
pub mod validator;
mod wave;

use crate::dxbc::{Container, FourCC};
use crate::native::{HwStage, NativeProgram, RootType};
use crate::{ShaderError, io, ir, resource, structure};

pub use sampler::{SamplerWords, StaticSampler, TITLE_SAMPLERS};
pub use interphigh::{
    InterpHigh, interp_high_half, interp_high_half_setting, summary as interp_high_half_summary,
};
pub use meshexact::{MeshExact, mesh_exact, mesh_exact_setting, summary as mesh_exact_summary};
pub use lower::{
    amd_strict_fp, host_float_bits,
    bvh_fences_enabled, coherent_views_enabled, heap_first_lane, host_is_amd, host_is_rdna2, host_is_rdna4, host_nvidia, host_uses_wave32,
    rdna2_device, rdna4_device, set_host_amd, set_host_max_wave, set_host_nvidia, set_host_rdna2, set_host_rdna4,
};
pub use rect::rect_list_gs;
pub use shader::{
    FLAT_TABLE_MAX_ENTRIES, FLAT_TABLE_SPACE, MAX_FLAT_TABLES_COMPUTE, MAX_FLAT_TABLES_GRAPHICS,
    PROMO_CBV_MAX_BYTES, PROMO_CBV_SPACE, PromoCbv, TABLE_SLOT_MASK, USER_PROMO_DELTAS,
    USER_PROMO_DELTAS_WIDE, USER_WINDOW_NIGHT, USER_REFLECTION_FRAME, USER_REFLECTION_RESOLVE, USER_GLASS_SMUDGE, GLASS_SMUDGE_SLOT_MASK, GLASS_SMUDGE_FULL_BIT, stage_max_promo,
    BYTES_IN_HEAP, CONSTANTS_IN_HEAP, CONSTANTS_REACH, MEMORY_FAULTS, MEMORY_PAGES, ROOT_CBV_SPACE, SAMPLER_SPACE, SLOT_FAULTS, SLOT_MEMORY, SHIFT_STRUCTURE, SLOT_SHIFTS, SLOT_STRIDES,
    SLOT_STRIDES_COUNT, SLOT_TABLES, USER_DATA_SPACE, USER_GROUP_BASE, USER_MEMORY_BASE, USER_QUAD_MASK, USER_ZERO,
    USER_VIEW_ADDRESS, USER_VIEW_BIAS, VIEW_CONSTANT, VIEW_INTEGER, VIEW_SIGNED, VIEW_STRIDE_BITS, heap_view_slot, set_view_heap_limit, set_view_title_limit, view_heap_limit, view_title_limit,
};
pub use shader::{LOOP_REPORT_ENTRIES, loop_report_read, loop_report_slot};

/// Reflection ray budget cull pass (`03e3e26783a5799b`), dispatched once per layer with the
/// layer in s6: 0 opaque, 1 glass, 2 water. With the raw reflections, the host supplies per-layer
/// 2x2 block sub-sampling counts (`1..=4`, 0 = stock title budget) via `USER_REFLECTION_FRAME`
/// dword [`REFLECTION_KEEP_MASK`].
pub(crate) const RAY_BUDGET_CULL: [u8; 16] = [
    0x46, 0x5a, 0x92, 0x75, 0xaf, 0x3b, 0xb2, 0xb2, 0xd1, 0x75, 0x0b, 0xf4, 0x5f, 0x96, 0x21, 0xa6,
];

/// `USER_REFLECTION_FRAME` dword holding per-layer full-grid sub-sampling codes (`0` stock,
/// `1..=4` fixed 2x2 S_4, `5` adaptive 1/16..1/4, `6` adaptive 1/8..1/2, `7` adaptive 1/4..1.00):
/// bits 0..=2 opaque (`layer == 0`), bits 4..=6 glass (`layer == 1`), bits 8..=10 water (`layer == 2`).
pub const REFLECTION_KEEP_MASK: u32 = 1;

/// Where the opaque ray pre-pass and its screen-space variant form the sample-table texel and read
/// the title's frame counter (constant byte 0x180).
#[derive(Clone, Copy)]
pub(crate) struct SampleCycle {
    pub table: usize,
    pub frame_read: usize,
    pub frame_sgpr: u8,
}

/// 0: as `VCRR_RR_RAW` says; 1: off; 2: on ([`set_rr_raw`]).
static RR_RAW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// What `VCRR_RR_RAW` asks: 0 nothing, 1 the raw reflections, 2 the probe as well.
fn rr_raw_env() -> u8 {
    static ASKED: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| match std::env::var("VCRR_RR_RAW").as_deref().map(str::trim) {
        Ok("1") => 1,
        Ok("probe") => 2,
        _ => 0,
    })
}

/// The host's word on the raw reflections, given before the first translation: they are on
/// only where Ray Reconstruction runs from the start, whatever `VCRR_RR_RAW` asks.
pub fn set_rr_raw(on: bool) {
    RR_RAW.store(if on { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
}

/// Raw reflections for Ray Reconstruction (`VCRR_RR_RAW=1`, or the host's word,
/// [`set_rr_raw`]): the title's reflection filters are off, its reflection programs trace on
/// the full grid with their own ray numbers and store each pixel's own sample, and Ray
/// Reconstruction denoises them. Only those programs ([`raw_program`]) are translated otherwise.
pub fn rr_raw() -> bool {
    match RR_RAW.load(std::sync::atomic::Ordering::Relaxed) {
        0 => rr_raw_env() != 0,
        word => word == 2,
    }
}

static RR_SMUDGE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// What `VCRR_RR_SMUDGE` asks: 0 nothing, 1 the glass smudge layer, 2 the probe.
fn rr_smudge_env() -> u8 {
    static ASKED: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| match std::env::var("VCRR_RR_SMUDGE").as_deref().map(str::trim) {
        Ok("1") => 1,
        Ok("probe") => 2,
        _ => 0,
    })
}

/// The host's word on the glass smudge layer, given before the first translation
/// (the Ray Reconstruction guides with their smudge part, where the raw reflections run).
pub fn set_rr_smudge(on: bool) {
    RR_SMUDGE.store(if on { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
}

/// The glass smudge layer for Ray Reconstruction (`VCRR_RR_SMUDGE=1`, or the host's word,
/// [`set_rr_smudge`]): the forward glass pixel programs ([`smudge_program`]) can leave the
/// smudges on a pane out of the colour and write them to a texture of the host's
/// (`lower/glass_smudge.rs`). Only those programs are translated otherwise.
pub fn rr_smudge() -> bool {
    match RR_SMUDGE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => rr_smudge_env() != 0,
        word => word == 2,
    }
}

/// `VCRR_RR_SMUDGE=probe`: every pixel program is matched as a glass program is, each match
/// is translated with its smudges taken out and says so with its digest (how
/// [`GLASS_SMUDGE_PROGRAMS`] is found). For the offline batch, not for a run of the title.
pub fn rr_smudge_probe() -> bool {
    rr_smudge_env() == 2
}

/// What the probe found, by container digest ([`smudge_probe_note_of`]).
static SMUDGE_PROBE_NOTES: std::sync::Mutex<Vec<([u8; 16], String)>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn smudge_probe_note(digest: [u8; 16], note: String) {
    SMUDGE_PROBE_NOTES.lock().unwrap_or_else(|e| e.into_inner()).push((digest, note));
}

/// The probe's word on a container translated just before on this thread
/// (`VCRR_RR_SMUDGE=probe`): its digest as [`GLASS_SMUDGE_PROGRAMS`] lists it, the family of
/// its match and whether it translated with its smudges taken out. None for a container the
/// probe did not match.
pub fn smudge_probe_note_of(container: &[u8]) -> Option<String> {
    if !rr_smudge_probe() {
        return None;
    }
    let digest = <[u8; 16]>::try_from(container.get(4..20)?).ok()?;
    let mut notes = SMUDGE_PROBE_NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let at = notes.iter().position(|(of, _)| *of == digest)?;
    let (_, note) = notes.swap_remove(at);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("{hex} {note}"))
}

/// The forward glass pixel programs of title build 1.0.2.1 whose smudges the layer takes out:
/// the digests of their containers, sorted.
/// (Found with `VCRR_RR_SMUDGE=probe` over the whole title: every pixel program
/// `lower/glass_smudge.rs` matches and translates with its plan, 150 of 25,985 containers:
/// 126 of plain panes, 8 of them without a transmittance to take the cover out of, and 24 of
/// panes that break.)
pub(crate) const GLASS_SMUDGE_PROGRAMS: &[[u8; 16]] = &[
    hex16(0x01464acea62d146fd9dff23f32aa5058),
    hex16(0x040a541cf6b85ac6a24fba7098c84321),
    hex16(0x0800feb4d0dcb4cd16026e160f58345c),
    hex16(0x0bdb19a6df9549927a9eb02259a8a024),
    hex16(0x0e7e3a06b808c04fcdbc6ab2b0744f8c),
    hex16(0x0f4ba1e4ef3233b7822d48526f09f390),
    hex16(0x13f8bf04e2b0c04c85190df18ca09b4d),
    hex16(0x1519c176dafb4ac02d01ca5047eb6489),
    hex16(0x157409b179e8effad639c04e8d075170),
    hex16(0x17cb668efd9f2c1e72181dec01cbb5a9),
    hex16(0x18ca58ddda4c2b49361a5f0047598ae4),
    hex16(0x191e742f0fff82d733d1ea7ca5f53e51),
    hex16(0x19b890aeaf3a01f3a2602c61d988c7a0),
    hex16(0x1c120f1c07bdaca55994cc20e9e6320d),
    hex16(0x1cd2c61fc0aa934d7f8bb03daa78cc48),
    hex16(0x211e7f0cf4b3b9c32fb8499eade83004),
    hex16(0x22d95e3951c50da001851db85855365f),
    hex16(0x250e3cdb5f918d525f62c75099fa74be),
    hex16(0x28982f9523d33bd9388a4b28db89c742),
    hex16(0x28c10503496f507b42abbff8f4f0bf5c),
    hex16(0x296b57fdbe5cf9af39b73d353dd23027),
    hex16(0x29caae7aec79fa86850644571086c0f9),
    hex16(0x2a8b80b65ea9d844202a7b004d567b73),
    hex16(0x2b7668a898b8be81a34e33d8511168a3),
    hex16(0x2f2e9c347dee9f2fd5f941b33e626b76),
    hex16(0x2f91189ace1f3bb4daa0bcc872ea92b4),
    hex16(0x30f6451886ecf05604f2596eeaacf2bb),
    hex16(0x32a186c6900ddf46633365728988172b),
    hex16(0x33c5e0b8842122bcc592aeb4d86f62f8),
    hex16(0x36f6f7d90e563f4ad17abfb60e630eeb),
    hex16(0x3735b9550d97d16df6f8eadca019e6bd),
    hex16(0x37d85d51ce5b2361dd6919f2eb81a9ab),
    hex16(0x394d1d7f9c03191080fd2d5f1049c937),
    hex16(0x3a08914473c410c2c4a99e69f8482ff3),
    hex16(0x3a8f319a0696413dff6082ed4a8cf836),
    hex16(0x3e677be8da97d677ba26c94e79c43430),
    hex16(0x3ff09e0190d82b40aca46ae5d4e3af05),
    hex16(0x405b0ac36a857c942270cb0d5926fb3e),
    hex16(0x40887dc04cbbed43ff4badd32a993761),
    hex16(0x4260f62b56fd2e0bbdac782298dc974c),
    hex16(0x4426dd8413b3214726ac37c15d3d0e2e),
    hex16(0x4acded9c287a601cd53772e98e6c2c20),
    hex16(0x4ad7aee691cb78b6fc5386f35768bdbc),
    hex16(0x4b4c237429d07c8051fe947b37953863),
    hex16(0x4f160ad1331c52c2a4223ce9462ad6f2),
    hex16(0x512d2bac52821ca97a01bfb3fb1cc0c0),
    hex16(0x52c7e596f562e3e69bfdad643ece7da4),
    hex16(0x53d3cec0ed9899734797e158debb52d0),
    hex16(0x5494fed4dd0c6b2bc9f23e9cacfc4346),
    hex16(0x5523c3ae6814f3d751286be75fe975fd),
    hex16(0x55405138ae93e99727e1d82d02eaa3f6),
    hex16(0x57a65f116061cd0a4e9a9382fa5b68da),
    hex16(0x57c1f03493e113fe6f808fc98f2537c4),
    hex16(0x57d96be695c9420a078194fc50d3d6a9),
    hex16(0x610e486afd88f10ff313ebddab058b36),
    hex16(0x62305e60cbeb251f029b1745fe46613a),
    hex16(0x63277e87f3d1c108a3f98c6fd23465a6),
    hex16(0x63b8c86bd8fc24198fcc236ba396c9b2),
    hex16(0x667b30b4e838885a92635dece6d95435),
    hex16(0x66e283e849f4c2845bb0930e9b123ca4),
    hex16(0x68b5c935f65c1e262b98d21421748b59),
    hex16(0x69ea9bc84ec6af425b4e822c24a707a5),
    hex16(0x6a4c1cca36c66183356be4893559c292),
    hex16(0x6ce09d95cc2a5781b3a8ca2c7b404f01),
    hex16(0x71ddb91ed4d5dc762074e847402c85ff),
    hex16(0x7264be7d3ea16c5cb603b6896e13da65),
    hex16(0x7373247818e1987676e6288c0ec8840b),
    hex16(0x76ce4158f4dd91170d2be8e420478db0),
    hex16(0x795c707f1f99d1656a03c2396ac59852),
    hex16(0x7a51fb82a77182957c2cf3f4e4bad1b7),
    hex16(0x7b409022bbe7da616161662ffcf5c891),
    hex16(0x7b7ec233e78b0b715d0a2358c78531a6),
    hex16(0x7bb7c9cd9d0a186a358a133548ebfc0b),
    hex16(0x7bde7df4fbecc5f52f7a68db3e6b1255),
    hex16(0x7c30a359f14f2d7f0c52c8915be74422),
    hex16(0x80cca80acb0b40bddb2d0c80795a0dd8),
    hex16(0x815292d73642085100828107a3e2e825),
    hex16(0x818e93cc78a7df274cd44dd8230ae404),
    hex16(0x837b603883f99c546d0eca80d33a2fc1),
    hex16(0x83d9323a763ffbdc356466c28199a142),
    hex16(0x83faeef8d9bca0931b9942020e708b9b),
    hex16(0x883abdbc4887a7234e3a8fc9debcd0cd),
    hex16(0x8b4543a351ce860157c3a7740085ff04),
    hex16(0x91fbc960d62f62c713263414fd2f6664),
    hex16(0x91fce8a74293c6bf87d52a2217f82623),
    hex16(0x93f47244ed68408e4ee6b290f97c9b66),
    hex16(0x9507cd57030540371fc8abe39d3d3f02),
    hex16(0x9535fa651d126985b59158bba99edcf6),
    hex16(0x98601af207efed9bc1327a25769db4d6),
    hex16(0x98b9e7c6bc4a4ffbe70486f29db868ef),
    hex16(0x98e59f6d8030d629a4f36decce815183),
    hex16(0x9a021ea563f9103ff5147c01b5aa05b9),
    hex16(0x9a9ac49f9562f146f80cf94b98ed0276),
    hex16(0x9e2c47f3e70b9194d45d651e219b1f81),
    hex16(0x9ee528e9dd7f7cd43ab8f13384a93d25),
    hex16(0x9fabb28787bbabfdd5025f689dbceb2b),
    hex16(0xa538e820a4cd03339378e8fb599d15a1),
    hex16(0xa56520f984ca342c9def287723462884),
    hex16(0xa5a4ab44c43402b7ede1b8c4d30faa34),
    hex16(0xa5f6a71094f04574605e246448f3c7e4),
    hex16(0xa6f362fe8cf608a5279b708882055d9c),
    hex16(0xa70cd76e195d057138f17630bb6cc698),
    hex16(0xa8aa45327b64309b8eec9001d9e602a2),
    hex16(0xa9cc1effe0cd72e52b680088cf1f1187),
    hex16(0xaf1476ff1a24c319788604d36bfcb47e),
    hex16(0xafea122563324d5d7f862d5240dd74a7),
    hex16(0xb083d2533c221c27f5fa1aabceea505a),
    hex16(0xb102741a864afe2f94469086885b19da),
    hex16(0xb302f71a5cbbca9177e5f47fff01b6f2),
    hex16(0xb371e133053eee5ff6eb70c65debcbd1),
    hex16(0xb4015de5b3efd2dc1d15b80d6542ee27),
    hex16(0xb574ac1065441e52d74a0f53ac8ff0d1),
    hex16(0xb727f771d65f4e1a63d9548b16147023),
    hex16(0xbd887c0ed138dc27246635d359da7594),
    hex16(0xc390f86661aea68c0a78bdb70abf692b),
    hex16(0xc557f86a1bd621108d15c63c1f0074df),
    hex16(0xc5993bcaa25349c92e3a8a9f035c49d9),
    hex16(0xc7b40c112499bb6c76a70f02df92fbfd),
    hex16(0xcaac825620ad609c3cdf0fd02b341c2b),
    hex16(0xcefb0c12cf773f85195b2096d67e66f4),
    hex16(0xd01bc318ef63f6d362bc7a25052fc933),
    hex16(0xd0bb82ae669c9b17e14bc1eb811ec7a1),
    hex16(0xd18b9b8bad49ef4dadfd993ee82bae1f),
    hex16(0xd398d90fa44a549ad68ccdb1ff1e08c6),
    hex16(0xd735ccfa6a66598cc063ffe94d4e60ea),
    hex16(0xd88b9d76572183cfb451242488e44c90),
    hex16(0xd91b88dfa3f6e07de37c887d01d2ea2d),
    hex16(0xda82f22cb3856a975454fe9f0023c895),
    hex16(0xde4f5d695cc8fa327eb8d2a2505f4239),
    hex16(0xdf6ab558e167a583c7e44240cdf54469),
    hex16(0xe045468545bb5a6037249c13e4c5ac4e),
    hex16(0xe1f22d18c46783ba9df643fe6ec865ea),
    hex16(0xe445f55416c8127c087f27af8c039287),
    hex16(0xe6b939dff32b26bab9e165cf8906f9b7),
    hex16(0xe890642859ce1617ad2eef4f1678687c),
    hex16(0xe8d424aafbcc2dae5754f7025657427e),
    hex16(0xe940eb01747040ad6f056131577f2e17),
    hex16(0xea7db76a1471bffe71e761065883bb0c),
    hex16(0xeae3a30fe9188f90ced44f810c60dd76),
    hex16(0xeb43fb5b1d0efc6986ae0acc4a16cf2b),
    hex16(0xeb6d92638f93740de3be0678fce35a25),
    hex16(0xef8de6794e04d7f82ae23119f3ac4dda),
    hex16(0xf025ff1cf4e26cd24fda81905ff85937),
    hex16(0xf0411f14a880c11bc74819ffd576cb9a),
    hex16(0xf1c3e7acac554f962075322321356eec),
    hex16(0xf248706eef9e75afe82d6aad18863ed3),
    hex16(0xf2c9d6e51c13ffb6427b238fd9522726),
    hex16(0xf4542f8c7d7c4b2818fc47eb3cc109bf),
    hex16(0xf91c28ea36d4fbe7b110772d88609f3f),
    hex16(0xfee687f34cd0fb7c8f50a88d185e1baf),
];

/// Whether the glass smudge layer changes the program of a container with this digest.
pub(crate) fn smudge_program(digest: [u8; 16]) -> bool {
    rr_smudge() && GLASS_SMUDGE_PROGRAMS.binary_search(&digest).is_ok()
}

/// Whether the glass smudge layer changes the translation of this container: its entry in a
/// cache of translations is then one of its own, and every other program keeps its entry.
pub fn glass_smudge_for(container: &[u8]) -> bool {
    rr_smudge()
        && container.starts_with(b"DXBC")
        && container.get(4..20).and_then(|d| <[u8; 16]>::try_from(d).ok()).is_some_and(smudge_program)
}

/// `VCRR_RR_RAW=probe`: every program is translated as a reflection program is, and each one
/// that stores a packed word says so (how [`PACKED_WORDS`] is found).
pub(crate) fn rr_raw_probe() -> bool {
    rr_raw_env() == 2 && rr_raw()
}

/// The containers, besides the reflection programs named here, whose stores of a packed word
/// the raw reflections change (`lower.rs` `packed_word`).
/// (Found with `VCRR_RR_RAW=probe` over the whole title: every program whose translation stores
/// a packed word, as the raw reflections translate it.)
const PACKED_WORDS: &[[u8; 16]] = &[
    hex16(0x01a7dd0721ee98e92a28c0d4ecd7a334),
    hex16(0x037ffeb9296433624e15789cfc028de2),
    hex16(0x0668887ebb04410aef917ef3ba33fc04),
    hex16(0x07e97136926db61762e33a7fc7800394),
    hex16(0x08f974769efe44e20c990338d09fb2a7),
    hex16(0x096aadd75ed19e5e73a86c059ae920b3),
    hex16(0x0bd2422c36a7f49aeb5431e75809be59),
    hex16(0x0d9811418ea66c88af8729d1041504f8),
    hex16(0x0ec392cd8a83f758a25a3c1470b14506),
    hex16(0x0f0bb9cc69b35582130d54977364aab4),
    hex16(0x0f42d8e0b8e9dbaab6b0aa7c332dc992),
    hex16(0x11bc9eb74dd9e72cba91a4701fd2de91),
    hex16(0x1226dd445b5f52ddc2ad8769278c3184),
    hex16(0x17936e0ee07505682d9fada7787d0b0b),
    hex16(0x189706aae8c113b8613c5ee20c427420),
    hex16(0x18aa94dfcc5910a481cd99cecdb8094b),
    hex16(0x18dd106f62d3d78296028eb2ed0d2446),
    hex16(0x193e6b5be3bb0bc01ab8bb2e72ec7bb0),
    hex16(0x1b0e5892c8b40bba0617e86616145f09),
    hex16(0x1b4372577768fb5aad901a36d176352e),
    hex16(0x1f4597795b568350fd473b584420a5d9),
    hex16(0x1fee305a1eeb41d1bc529eb59600492b),
    hex16(0x2691f27cd31ffee867f450dcd9d12b1e),
    hex16(0x26c904b32c575fb45ca78956b04ed9ca),
    hex16(0x2ad7470b13cdd9d426de18e44f44b268),
    hex16(0x2adc72bc50cdfc044ce7da4b0cf22c30),
    hex16(0x2b0e7e48c95b73f6783a261cb172ba92),
    hex16(0x2b53ca687fa9a5e868fc6003627bc60e),
    hex16(0x2ca7bbf74a8add1832f772f882e39571),
    hex16(0x2e059cb34e54d20a8c48789c986fc024),
    hex16(0x307c85a98da880f25de6f5210506df05),
    hex16(0x35c625366c3797cadaf38fcb34a64f96),
    hex16(0x35f0b9f020915f2e0f8003cc0bbbc68d),
    hex16(0x379a902750ac796bfb0ff6d4c8ce4db5),
    hex16(0x37ee84034848086400e6ff606b256048),
    hex16(0x39f4c2a21a3053fd81148d27c1d3e95d),
    hex16(0x3b78b49629866cbd3f648be8c6bc104e),
    hex16(0x3d3cf5bfbddc0a2ee3817734755cd0be),
    hex16(0x3f56d00b68f025479703629ad9eb4f1e),
    hex16(0x43b8fad2fa1951de4c9f17833cabb8ab),
    hex16(0x44d0765de209d0767fe483b2948bcddd),
    hex16(0x4760171541e027a3741102a478b9ca3e),
    hex16(0x4791687e3a14d4cfaa7fa167cfcf4213),
    hex16(0x49939faa2899e322ce94a9941c9dd822),
    hex16(0x4a5bbe53b486269f22069712ad5299d8),
    hex16(0x4c8e6b60bd8af9efed3a63f27855cfc4),
    hex16(0x4ea38322328b3470cb43fe6ee4adb9df),
    hex16(0x581dab2cd8bcf22e5c964b98e90348d1),
    hex16(0x5983aac11d17f66e1fcd30207c52f522),
    hex16(0x5a1d0c0069d702692326084fc5937a54),
    hex16(0x60f65a0739c06c35e7c51c8855d32c22),
    hex16(0x61817dce4fa7f8fa8e16633c4f3b605c),
    hex16(0x6216180a747fc1ee5a78725f1c100df9),
    hex16(0x634c4178fcf1f612650cc813e049ccec),
    hex16(0x63a4059ada9366a3f238a7c793483e56),
    hex16(0x6497e1581ce50123b860aae7c8ba3afd),
    hex16(0x68876cd9fcd569848024da3126a3625c),
    hex16(0x6c8523d5767852e0cf856d3a859772b8),
    hex16(0x6d23364622418869dac8dae919206fde),
    hex16(0x6d393f01c84304589f80d9016b0818a1),
    hex16(0x6d42a9d8be32337386daafd0695563f1),
    hex16(0x6e87de15f83da7f6922abad0bb32f98c),
    hex16(0x6f6e175b0cb2b9e68813fdb1f25e393d),
    hex16(0x7238682add311c58616778846e9c9330),
    hex16(0x72620bc81caddeb38df9319cddcbd29d),
    hex16(0x751492cab00e6ba087d7370906edf20a),
    hex16(0x77214f3b48003ff71cd87e1db9834e97),
    hex16(0x778382c7ea6d0871435ffae588954d71),
    hex16(0x79c4fc6d8f0b7fb42720aa4ae9dc5948),
    hex16(0x7b523821b80616110b9c4fb87f30359e),
    hex16(0x7ccbdae06eb26d2d9c8e6f64318dcde0),
    hex16(0x7dfe470d5930cf3d0155d46d71d57ca0),
    hex16(0x7e4f66c8ed69701c0abbe497e7430a24),
    hex16(0x7e9f4d75149c5673624656daa620e24b),
    hex16(0x7fbe6e1dfe06a3a5f555fe8fc09ac543),
    hex16(0x81ae77762ee0aa3b042a57baa82471cb),
    hex16(0x823bfb65ac82ba8fb08d3e565ff3f57e),
    hex16(0x832ada816e750b0c42651c6ca58ee53c),
    hex16(0x846fb6fb5fa1e2c9d3093c70d1b87b38),
    hex16(0x84a3d658f538209c88927b78f669bddb),
    hex16(0x84c0303ab45edb5d7b6e1a1f0f7eb723),
    hex16(0x8775a41c70b50c9dced67073598fdaa5),
    hex16(0x87e6a65cc86e8ed892deadb5389ad6c4),
    hex16(0x89db99696fc99a870da2b1c2491463d5),
    hex16(0x8a0993d9633a79cd8a3ad9d6f814418a),
    hex16(0x8ae3bd4c8b38bb7bb6dd1b927bbdc150),
    hex16(0x8f62b5d5ce6bdc23820c428396d2fd61),
    hex16(0x902673c2efa2292c045ccf3e384cbf06),
    hex16(0x92328756091f4dd762494dc07e8d80ac),
    hex16(0x943c7921e7e9b657eb4d5496dc439b2f),
    hex16(0x9b253fec8c43d13f858ccfcfe39351b5),
    hex16(0x9b9acf7b2737c2b347a89481367697e0),
    hex16(0x9be72d980711156c55eb36b985c65800),
    hex16(0x9dd5b69273710bd8f0f65c96d3b9e886),
    hex16(0x9ee0d6f8fd87f7de5b7823ff4eac8989),
    hex16(0xa0794f7fe808a42411457980fb3d1549),
    hex16(0xa2219fa058136675393acfad5f5b6626),
    hex16(0xa343a5c784676b516ac5719862b090fc),
    hex16(0xa3a16507cea80f59e09a7e594d4cbdcb),
    hex16(0xa3ab37da548ffa811c937735c8fe8058),
    hex16(0xa3d7a44a0e12b4cbeeb416038dd88011),
    hex16(0xa3f69c7754192c888a7498b97285f0a8),
    hex16(0xa62d11a6bef57571a1ab8e73e10c470b),
    hex16(0xabdf35fa81019d378f0e1e7474b11abb),
    hex16(0xb0e8dc468c126be7fb590f9351e1eeea),
    hex16(0xb27da87db232496b9d9465529562a1c8),
    hex16(0xb510f3a238594f7d006ffe785f3dcd5d),
    hex16(0xb59a6090a677e23d9bad0c4eb89e56a7),
    hex16(0xb869670766fae914b3f6dc75388a9da9),
    hex16(0xba0115a0af29fb53c2b85a7c0492230e),
    hex16(0xbb4e91dcd9a2b6b5c30351e426965a55),
    hex16(0xbb600289cbf42b0a5e98cd9cbeb14044),
    hex16(0xbbb12270190f4bdefebd9347e44a10b8),
    hex16(0xbe8c509ecfd5cd57916dafb77f36b61d),
    hex16(0xbfdc6b30b7e4d725d286f9d71a69da02),
    hex16(0xc03eff8906e3e545fb894f4be45491c2),
    hex16(0xc0ee8bb4d668e7fe4c549cde30e36fcc),
    hex16(0xc35d636fe3b6724f3a527917e348ddd9),
    hex16(0xc7857b08181f12876a820b87ca7e07a0),
    hex16(0xc9ba3fca4be44945f4e11152311c0059),
    hex16(0xca02720296c106585ffa2469738171ac),
    hex16(0xcba79ed7e1b4e5273fa4895a502cef0a),
    hex16(0xcc687e79d4295b6b4c268cbf354c1a01),
    hex16(0xcdbeec94723fcd7ae005918501ad65db),
    hex16(0xcf641f468ce0ff7611bd01aac2c2c1ef),
    hex16(0xd244f10156865f956c257fca26245953),
    hex16(0xd849fef74da11cee5c49a2c93df69a87),
    hex16(0xddbf5bcdd3270c060378eca4464ee920),
    hex16(0xde0fbc9e7a07872a9e2124249694a66c),
    hex16(0xe0de242a972d053939a34f1326e651b6),
    hex16(0xe250dbbd6bffde8971cd431a1dce7e61),
    hex16(0xe31db7cdb04110ddc674fd0ced8e18ae),
    hex16(0xe62c742141f08a759eb5602bca558f9c),
    hex16(0xe64945548af684d9bbc819472271d5f7),
    hex16(0xe7611b7d9e89f746039e20b4153337a8),
    hex16(0xea50229b101aef68063beb09a306795b),
    hex16(0xead53d2b9c04a91a11bed4b81d8aa447),
    hex16(0xeda26e7bfc1b045a8b54a833e249988a),
    hex16(0xedc0687eb5bed2f582c7901828521c44),
    hex16(0xee48bcb1aac85b7a51a61c237a4e104b),
    hex16(0xee4b3370e5d2bc1956a1eeb15421ebbf),
    hex16(0xf3dcf7e91e7616fd97061c4e3d111b34),
    hex16(0xf45c301e3959f7fd5dbc259d94563846),
    hex16(0xf4a86cadf07ef78eabcce857df1029c2),
    hex16(0xf745b356c2fb67429159a44475f975f5),
    hex16(0xf75c3d454a44e1f94debb9a70ca62527),
    hex16(0xf859d239ed43aacaae0042af3a1ef52b),
    hex16(0xf9c069718748f8a59a7e29dd18baa88e),
    hex16(0xf9c325e86dd8192d38be48c87b098062),
    hex16(0xfbfc443138db0469e72313cfde077f7b),
    hex16(0xfcb9d30613f070d7a1301080d46c54f7),
    hex16(0xfcd232007a61d757b052632edd2bdebd),
    hex16(0xff325958a4135c8645dedc534e1c2f3c),
    hex16(0xff9aae55aa673097eb8c23a0dc145fe8),
];

/// A digest written as one number, its first byte the highest.
const fn hex16(v: u128) -> [u8; 16] {
    v.to_be_bytes()
}

/// Whether the raw reflections change the program of a container with this digest.
pub(crate) fn raw_program(digest: [u8; 16]) -> bool {
    rr_raw()
        && (digest == RAY_BUDGET_CULL
            || sample_cycle(digest).is_some()
            || ray_numbers(digest).is_some()
            || reflection_dither(digest)
            || lower::reflection_color::resolve(digest).is_some()
            || PACKED_WORDS.contains(&digest))
}

/// Whether the raw reflections change the translation of this container: its entry in a
/// cache of translations is then one of its own, and every other program keeps its entry.
pub fn raw_reflections_for(container: &[u8]) -> bool {
    rr_raw()
        && container.starts_with(b"DXBC")
        && container
            .get(4..20)
            .and_then(|d| <[u8; 16]>::try_from(d).ok())
            .is_some_and(|d| rr_raw_probe() || raw_program(d))
}

/// Ray Reconstruction accumulates longer than the title's 8-frame reflection history, so with
/// the raw reflections each pixel's ray sample sequence has the 64-frame period of the frame counter.
pub(crate) fn sample_cycle(digest: [u8; 16]) -> Option<SampleCycle> {
    const OPAQUE: [u8; 16] = [0x33, 0xf4, 0xd8, 0x6f, 0x45, 0xf9, 0x18, 0x6a, 0xbc, 0x1f, 0xce, 0x2d, 0x84, 0x3c, 0x01, 0x8b];
    const OPAQUE_SSR: [u8; 16] = [0xad, 0x9b, 0x96, 0x01, 0xbb, 0x2b, 0x2a, 0x5e, 0x7a, 0x77, 0xfb, 0xdc, 0x6a, 0x44, 0x12, 0x60];
    if !rr_raw() {
        return None;
    }
    match digest {
        OPAQUE => Some(SampleCycle { table: 0x1930, frame_read: 0x19dc, frame_sgpr: 56 }),
        OPAQUE_SSR => Some(SampleCycle { table: 0x1980, frame_read: 0x1a3c, frame_sgpr: 64 }),
        _ => None,
    }
}

/// Offsets in the opaque ray pre-pass (`fd8393c7f4e0e3da`): `v_cvt_f32_ubyte1` of the table read
/// (phi; `ubyte0`, u1, follows at +4), the image load that reads the pixel in v[10:11], and the
/// try counter s15 of the GGX loop.
pub(crate) const RAY_NUMBERS_CVT: usize = 0x1ab8;
pub(crate) const RAY_NUMBERS_PIXEL: usize = 0x0328;
pub(crate) const RAY_NUMBERS_TRY: usize = 0x1a90;

/// `USER_REFLECTION_RESOLVE` dword of the extent of the water or alpha resolve (0: the opaque resolve's).
pub const WATER_RESOLVE_EXTENT: u32 = 16;

/// The prepass whose sample-table numbers are replaced by a per-pixel, per-frame hash.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RayPass {
    /// Opaque ray pre-pass (`fd8393c7f4e0e3da`), at [`RAY_NUMBERS_CVT`].
    Opaque,
    /// Water ray pre-pass (`049459e0c78e0d50`) and its screen-space variant (`11276d0c8bbe180a`):
    /// every `v_cvt_f32_ubyte0`/`ubyte1` of a `buffer_load_format_x` result, which only the GGX
    /// loop's table read is.
    Water,
}

pub(crate) fn ray_numbers(digest: [u8; 16]) -> Option<RayPass> {
    const WATER_SSR: [u8; 16] = [0x05, 0x88, 0xa5, 0x45, 0x32, 0x26, 0xb3, 0xbd, 0x8a, 0x99, 0xd2, 0x58, 0x65, 0x1f, 0xe7, 0x7f];
    const WATER: [u8; 16] = [0x73, 0x68, 0x2c, 0x7e, 0x5b, 0xb2, 0x57, 0x4b, 0x4e, 0xf8, 0xf1, 0xa0, 0x91, 0xcc, 0x47, 0x32];
    if !rr_raw() {
        return None;
    }
    match digest {
        WATER_SSR | WATER => Some(RayPass::Water),
        _ => {
            sample_cycle(digest).filter(|cycle| cycle.table == 0x1930)?;
            Some(RayPass::Opaque)
        }
    }
}

/// Material mask generation pass (`f0c91b4d2578f5bf`).
const MATERIAL_MASKS: [u8; 16] = [0xe0, 0x06, 0xfc, 0x6e, 0x5e, 0x9c, 0xd5, 0xed, 0x60, 0x11, 0x32, 0xd8, 0x1d, 0x76, 0xbf, 0xc2];

/// Offsets in the material mask pass of `v_cmp_gt_f32 vcc, term, noise`, one per material
/// branch: a pixel whose term is above the interleaved gradient noise gets stencil bit 2, and
/// the opaque ray pre-pass gives it no ray (the tiled reflection upscale fills it from neighbours).
pub(crate) const REFLECTION_DITHER_TESTS: [usize; 8] = [0x334c, 0x3408, 0x34b8, 0x3730, 0x37dc, 0x3a68, 0x3b14, 0x3bc4];

pub(crate) fn reflection_dither(digest: [u8; 16]) -> bool {
    digest == MATERIAL_MASKS && rr_raw()
}



/// The loop limit without an override: 2^20.
pub const DEFAULT_LOOP_LIMIT: u32 = lower::LOOP_LIMIT;

/// The iteration count after which a translated loop is left, per lane and
/// per entry into the loop: [`DEFAULT_LOOP_LIMIT`].
///
/// With the `diagnostics` feature, `VCRR_SHADER_LOOP_LIMIT` (decimal or
/// `0x` hex, at least 1) sets it instead. A loop that hits the limit in
/// every lane of a full-screen pass still runs for seconds (2^20 times a
/// 4K screen is about 10^13 iterations); a much lower limit shows whether
/// such loops are what makes a frame slow. The value is part of the
/// translation, so the shader cache must key on it (`vcrr-gpu`'s does).
pub fn loop_limit() -> u32 {
    static LIMIT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *LIMIT.get_or_init(|| {
        if cfg!(feature = "diagnostics") {
            parse_loop_limit(std::env::var("VCRR_SHADER_LOOP_LIMIT").ok().as_deref())
        } else {
            lower::LOOP_LIMIT
        }
    })
}

/// Whether a lane stopped by the iteration limit ([`loop_limit`]) says so:
/// with the `diagnostics` feature and `VCRR_LOOP_REPORT` set (not `0`),
/// the back edge that stops it stores the program's hash and the loop
/// header's console offset into the host's report buffer
/// ([`loop_report_slot`], `shader::Shader::report_loop`), and the host says
/// each loop once (`vcrr-gpu`'s `loopreport`). So one run names every
/// program whose loop ends at the limit and not by its own test: a
/// translation that does not end (a value two host waves do not share), or
/// a count read from data the host has not got. The store changes the
/// translation, so the switch is part of the shader cache's key
/// ([`crate::SWITCHES`]); a pixel program with it writes a view, which the
/// card may run without early depth tests.
pub fn loop_report() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(feature = "diagnostics") && std::env::var_os("VCRR_LOOP_REPORT").is_some_and(|v| v != "0")
    })
}

/// The clean-up passes that run over a translated program before it is
/// written (`bitcode::opt`): a set of that module's pass bits. Every pass
/// is exact, so the switch is for telling a translator fault from a
/// clean-up fault, and for measuring what the clean-up is worth.
/// `VCRR_SHADER_OPT`:
/// - unset: every pass.
/// - `0`: none (the module as the lowering made it).
/// - a number (decimal or `0x` hex): those passes; 1 dead code, 2 constants
///   and identities, 4 one instruction for one value, 8 what a branch taken
///   says about its condition, 16 one read for one place within a block,
///   32 a first-lane read of two host waves without the round that asks
///   which half has a lane (where every lane has one).
///   64 one read for one place of a buffer the program cannot change,
///   over the blocks above it.
///
/// Part of the translation: the shader cache keys on it (`vcrr-gpu`'s
/// does).
/// Whether the host device supports SM 6.2 native 16-bit shader ops
/// (`D3D12_OPTIONS4::Native16BitShaderOpsSupported`).
/// 0 = unknown (offline translator: assumed off unless set), 1 = yes, 2 = no.
static HOST_NATIVE_16BIT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Records whether the host device supports native 16-bit shader operations.
pub fn set_host_native_16bit(on: bool) {
    HOST_NATIVE_16BIT.store(if on { 1 } else { 2 }, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the host device reported native 16-bit shader ops support.
pub fn host_native_16bit() -> bool {
    HOST_NATIVE_16BIT.load(std::sync::atomic::Ordering::Relaxed) == 1
}

/// Whether exact native SM 6.2 `half` ALU lowering (`v_add_f16`, `v_sub_f16`,
/// `v_subrev_f16`, `v_mul_f16`, `v_pk_add_f16`, `v_pk_mul_f16`) is active.
/// Default ON when the host device supports `Native16BitShaderOpsSupported`;
/// set `VCRR_NATIVE_F16=0` to disable.
pub(crate) fn native_f16() -> bool {
    static ALLOW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let allow = *ALLOW.get_or_init(|| {
        !std::env::var("VCRR_NATIVE_F16")
            .is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"))
    });
    if !allow {
        return false;
    }
    match by_hash::tune_table::current_tune().and_then(|tv| tv.native_f16) {
        Some(by_hash::tune_table::NativeF16Mode::Off) => false,
        Some(by_hash::tune_table::NativeF16Mode::Basic6 | by_hash::tune_table::NativeF16Mode::ExpandedFma) | None => {
            host_native_16bit()
        }
    }
}

pub(crate) fn native_f16_expanded_fma() -> bool {
    native_f16() && native_f16_ext_on()
}

pub(crate) fn native_f16_ext_on() -> bool {
    match by_hash::tune_table::current_tune().and_then(|tv| tv.native_f16) {
        Some(by_hash::tune_table::NativeF16Mode::ExpandedFma) => true,
        Some(by_hash::tune_table::NativeF16Mode::Off | by_hash::tune_table::NativeF16Mode::Basic6) => {
            false
        }
        None => e3_native_f16_ext_enabled(),
    }
}

pub(crate) fn mesh_fold_dyn() -> bool {
    match by_hash::tune_table::current_tune().and_then(|tv| tv.mesh_fold) {
        Some(
            by_hash::tune_table::MeshFoldMode::V1DynTrip | by_hash::tune_table::MeshFoldMode::V2UniformHoist,
        ) => true,
        Some(by_hash::tune_table::MeshFoldMode::Off | by_hash::tune_table::MeshFoldMode::V1) => false,
        None => e3_mesh_fold_dyn_enabled(),
    }
}

pub(crate) fn demand_sink_exit_loads_on() -> bool {
    match by_hash::tune_table::current_tune().and_then(|tv| tv.demand_sink) {
        Some(by_hash::tune_table::DemandSinkMode::ExitLoadsOnly) => true,
        Some(by_hash::tune_table::DemandSinkMode::Off) => false,
        None => e3_demand_sink_enabled(),
    }
}

/// Whether `FLM3` non-finite taint analysis and post-guard `FMad` fusion for
/// `v_mul_legacy_f32`/`v_mad_legacy_f32`/`v_mac_legacy_f32` are enabled.
/// Suppressed by default when `W14-FINITE-LEGACY-MUL` (Bitwuzla QF_BVFP 0-ULP) is active;
/// set `VCRR_FLM3=1` to force LC2's eager pass or `VCRR_FLM3=0` to disable.
pub(crate) fn flm3_enabled() -> bool {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    match *ENV.get_or_init(|| {
        std::env::var("VCRR_FLM3").ok().filter(|v| !v.trim().is_empty()).map(|v| {
            !matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "0" | "off" | "false" | "no"
            )
        })
    }) {
        Some(v) => v,
        None => !w14_finite_legacy_mul_enabled() && !amd_strict_fp(),
    }
}

thread_local! {
    static W14_MESH_FOLD_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W14_MESH_FOLD_V2_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W14_FINITE_LEGACY_MUL_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn w14_mesh_workgroup_fold_enabled() -> bool {
    if let Some(v) = W14_MESH_FOLD_OVR.get() {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| {
        parse_opt_active_flag_opt(
            &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
            "W14-MESH-WORKGROUP-FOLD",
        )
    }))
    .unwrap_or_else(|| !host_is_amd())
}

pub fn with_w14_mesh_workgroup_fold<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W14_MESH_FOLD_OVR, on, f)
}

pub fn w14_mesh_workgroup_fold_v2_enabled() -> bool {
    if let Some(v) = W14_MESH_FOLD_V2_OVR.get() {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| {
        parse_opt_active_flag_opt(
            &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
            "W14-MESH-WORKGROUP-FOLD-V2",
        )
    }))
    .unwrap_or_else(|| !host_is_amd())
}

pub fn with_w14_mesh_workgroup_fold_v2<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W14_MESH_FOLD_V2_OVR, on, f)
}

/// Whether `W14-FINITE-LEGACY-MUL` is enabled (Epoch 2 opt-in `=1`; default OFF
/// so LC2's proven `VCRR_FLM3=1` remains active by default and unprovable
/// load finiteness assumptions stay gated behind explicit opt-in).
pub fn w14_finite_legacy_mul_enabled() -> bool {
    if let Some(v) = W14_FINITE_LEGACY_MUL_OVR.get() {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        parse_opt_active_flag_default(
            &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
            "W14-FINITE-LEGACY-MUL",
            false,
        )
    })
}

pub fn with_w14_finite_legacy_mul<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W14_FINITE_LEGACY_MUL_OVR, on, f)
}

/// Whether provably bounded single-latch natural loop guard elimination is enabled.
/// Default ON; set `VCRR_BOUNDED_LOOPS=0` to disable.
pub(crate) fn bounded_loops_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("VCRR_BOUNDED_LOOPS")
            .is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"))
    })
}

pub fn shader_opt() -> u32 {
    static PASSES: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *PASSES.get_or_init(|| parse_shader_opt(std::env::var("VCRR_SHADER_OPT").ok().as_deref()))
}

/// Whether 2-pass dominator-tree LCA sinking runs in `Module::optimise`
/// (`VCRR_SHADER_SINK_LCA`, default ON; `0` disables).
pub fn sink_lca() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !matches!(
            std::env::var("VCRR_SHADER_SINK_LCA").ok().as_deref().map(str::trim),
            Some("0" | "false" | "off" | "no")
        )
    })
}

/// Whether exact D2 DXIL lifting passes (`BARRIER`, `LDSRANGE`, `WAVESPLIT`,
/// `DESCHOIST`, `MEMFENCE` in `bitcode::d2`) run (`VCRR_SHADER_D2`, default ON on
/// NVIDIA/Intel and OFF on AMD; `0`/`1` overrides).
pub fn shader_d2() -> bool {
    static OVERRIDE: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    let ov = *OVERRIDE.get_or_init(|| {
        let raw = std::env::var("VCRR_SHADER_D2").ok();
        match raw.as_deref().map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("1") || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes") => Some(true),
            Some(v) if v.eq_ignore_ascii_case("0") || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("no") => Some(false),
            _ => None,
        }
    });
    ov.unwrap_or_else(|| !lower::host_is_amd())
}

/// `VCRR_SHADER_OPT`'s value; every pass when it is unset or
/// unreadable.
fn parse_shader_opt(value: Option<&str>) -> u32 {
    let parsed = value
        .map(str::trim)
        .and_then(|v| match v.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => v.parse().ok(),
        });
    parsed.map_or(bitcode::opt::ALL, |n| n & bitcode::opt::ALL)
}

/// `VCRR_SHADER_LOOP_LIMIT`'s value; the default when it is unset,
/// unreadable or 0.
fn parse_loop_limit(value: Option<&str>) -> u32 {
    let parsed = value
        .map(str::trim)
        .and_then(|v| match v.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => v.parse().ok(),
        });
    match parsed {
        Some(n) if n > 0 => n,
        _ => lower::LOOP_LIMIT,
    }
}

/// The digest D3D12 checks in a DXBC container's header (bytes 4..20): the
/// hash of the container's bytes from 20 on, as translations carry it
/// (`container::hash`). For containers made elsewhere (shader replacement).
pub fn container_digest(container: &[u8]) -> [u8; 16] {
    container::hash(container.get(20..).unwrap_or_default())
}

pub use store_provenance::{StoreKind, StoreProvenance};

mod store_provenance;

/// A translated shader and what the host binds for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostShader {
    /// Possible GPU memory writes in the assembled shader.
    pub store_provenance: StoreProvenance,
    pub stage: HwStage,
    /// The DXIL container, hashed as D3D12 expects.
    pub dxil: Vec<u8>,
    /// The user-data dwords the shader reads.
    pub user_data: Vec<UserData>,
    /// Immediate samplers: the four sampler words of `s<n>`.
    pub samplers: Vec<[u32; 4]>,
    /// The same samplers decoded, `s<n>` at position n: the static sampler
    /// descriptions the host's root signature declares.
    pub static_samplers: Vec<StaticSampler>,
    /// When true, `static_samplers[n]` binds at its [`TITLE_SAMPLERS`] index instead of `n`.
    pub global_sampler_regs: bool,
    /// Root CBVs the shader reads: root parameter indices, each bound as
    /// `b<index>` in [`ROOT_CBV_SPACE`].
    pub root_cbvs: Vec<u8>,
    /// Root SRVs (raw buffers) the shader reads: `t<index>` in
    /// [`ROOT_CBV_SPACE`].
    pub root_srvs: Vec<u8>,
    /// Root UAVs (raw buffers) the shader reads or writes: `u<index>` in
    /// [`ROOT_CBV_SPACE`].
    pub root_uavs: Vec<u8>,
    /// Heap descriptors that can be selected from root state at bind time.
    pub root_indexed_views: Vec<crate::resource::RootIndexedView>,
    /// Table descriptors (root parameter, dword in the table), in order,
    /// whose buffer the shader moves sixteen bits a channel through as
    /// unsigned integers, through an unsigned handle: every access through
    /// the place is a d16
    /// typed access (`buffer_load_format_d16_*`, `buffer_store_format_d16_*`)
    /// or a format load whose result the code reads only as halves, and the
    /// program picks nothing from that table at run time. On the console
    /// those 16 bits move as they are through a 16-bit integer view (the
    /// title's `R16G16B16A16_UINT` and `R16_UINT` buffers) and a 16-bit
    /// float one alike; an unsigned view carries them unchanged, and the
    /// host shows a 16-bit float or signed buffer view at these places as
    /// the unsigned format of the same layout.
    pub half_views: Vec<(u8, u32)>,
    /// The accesses lowered so, for the log.
    pub half_accesses: u32,
    /// A console wave64 compute program run as two host waves of 32 that meet at a group
    /// barrier around its LDS accesses (`lower::Lower::split_lds`): the meetings made, and
    /// those left out where no LDS write can lie since the halves last met
    /// (`lower::lds_left_out`). Zero for every other program.
    pub lds_meetings: [u32; 2],
    /// The tables' constant views the program reads, each one it loads from
    /// a fixed place in a table ([`SLOT_TABLES`]): root parameter, dword of
    /// the view in its table, the end of the bytes it reads there at
    /// offsets fixed in its code, and the number of its reads at offsets
    /// the code computes. For the host's diagnostics: the reads past a
    /// view's size.
    pub constant_reads: Vec<(u8, u32, u32, u32)>,
    /// The table entries (root parameter, entry) whose dword the program
    /// takes as a view's heap slot alone: it reads the view's descriptor as
    /// numbers (its size), or reads or writes the view through a handle that
    /// is no raw shader view's. With
    /// [`EVERY_ENTRY`] for the entry: any entry of the table (it reaches
    /// the table for such a use at a place its code does not fix). At
    /// every other entry the host may name a buffer view's bytes where they
    /// lie in place of a view ([`BYTES_IN_HEAP`]): the program makes only
    /// raw handles of it, which take the dword either way, or none.
    pub slot_views: Vec<(u8, u32)>,
    /// Promoted flat descriptor-table Root CBVs (`W11-FLAT-TABLE-ULDC`):
    /// `(table_root_slot, max_entries_needed)` bound at `b<slot>, space3`.
    pub flat_tables: Vec<(u8, u32)>,
    /// Promoted constant-buffer Root CBVs (`W11-PROMO-CBV-ULDC`):
    /// bound at `b<reg>, space2`.
    pub promo_cbvs: Vec<PromoCbv>,
}

impl HostShader {
    pub fn sampler_register(&self, n: usize) -> u32 {
        if self.global_sampler_regs {
            self.static_samplers[n]
                .title_index()
                .expect("global_sampler_regs only set when every static sampler is in TITLE_SAMPLERS")
        } else {
            n as u32
        }
    }

    pub fn declared_samplers(&self) -> Vec<(u32, StaticSampler)> {
        if self.global_sampler_regs && !self.static_samplers.is_empty() {
            (0..).zip(StaticSampler::title()).collect()
        } else {
            self.static_samplers
                .iter()
                .enumerate()
                .map(|(n, &s)| (self.sampler_register(n), s))
                .collect()
        }
    }
}

/// The entry of [`HostShader::slot_views`] that stands for every entry of
/// its table.
pub const EVERY_ENTRY: u32 = u32::MAX;

impl HostShader {
    /// Size of the user-data buffer the shader declares, in dwords (a
    /// multiple of 4; 0 when it reads none). Root constants must cover it.
    pub fn user_data_dwords(&self) -> u32 {
        let n = self
            .user_data
            .iter()
            .map(|u| u.index + 1)
            .max()
            .unwrap_or(0);
        n.next_multiple_of(4)
    }

    /// Moves every user-data dword back to its [`UserData::sparse`] place, the
    /// layout a program compiled against the uncompacted buffer reads.
    pub fn sparse_user_data(&mut self) {
        for u in &mut self.user_data {
            u.index = u.sparse;
        }
        self.user_data.sort_by_key(|u| u.index);
    }
}

/// One dword of user data and the root parameter that fills it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserData {
    /// Dword in the user-data buffer.
    pub index: u32,
    /// Root parameter index in the title's root signature.
    pub slot: u8,
    /// `Constants` or `Table` (see the module notes for the value).
    pub root: RootType,
    /// Dword within the parameter.
    pub dword: u32,
    /// The dword's place in the user-data buffer before [`dense_user_data`]
    /// packing (`index` when unpacked): the place a replacement compiled
    /// against the unpacked layout reads it from.
    pub sparse: u32,
}

/// Whether graphics translations pack the user-data dwords they read from
/// dword 0 up in the order they first load them (`VCRR_SHADER_DENSE_USER_DATA`,
/// default ON; `0` keeps every dword at its [`UserData::sparse`] place).
pub fn dense_user_data() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| dense_user_data_in(std::env::var_os("VCRR_SHADER_DENSE_USER_DATA").as_deref()))
}

/// [`dense_user_data`] for a raw `VCRR_SHADER_DENSE_USER_DATA` value: on unless it is `0`, `false`, `off` or `no`.
pub fn dense_user_data_in(raw: Option<&std::ffi::OsStr>) -> bool {
    !raw.and_then(std::ffi::OsStr::to_str).is_some_and(|v| {
        let v = v.trim();
        v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("no")
    })
}

/// Translates the vertex, pixel, compute or mesh program of a console
/// shader container.
pub fn translate(container: &[u8]) -> Result<HostShader, ShaderError> {
    let _zone = vcrr_tracy::zone!("shader: translate");
    let c = Container::parse(container)?;
    let native = translated_program(&c)?;
    let p = crate::spill::build(&native)?;
    // Host ray queries in place of listed structure walks ([`sites`]); as before if that
    // form does not translate.
    if let Some(q) = sites::substituted(&c, &native, &p) {
        match translate_built(&c, &native, &q) {
            Ok(shader) => return Ok(shader),
            Err(e) => sites::note(by_hash::hash(&c), &format!("translated with its walks: {e}")),
        }
    }
    translate_built(&c, &native, &p)
}

/// [`translate`] of a pixel program's container, as the variant that takes the
/// quad sample mask: the program begins by killing every pixel whose bit of the
/// [`USER_QUAD_MASK`] dword is clear, and is depth-tested after it runs
/// (`lower::with_quad_mask`). Programs of other stages translate as by [`translate`].
pub fn translate_quad_masked(container: &[u8]) -> Result<HostShader, ShaderError> {
    lower::with_quad_mask(|| translate(container))
}

/// The pixel stage of the quad mask variant of a pipeline that has none (depth or
/// stencil only): it reads the position the first stage writes (`first`, its
/// translation's container, at the same row of its signature), kills the pixels
/// whose bit of the [`USER_QUAD_MASK`] dword is clear and writes no target.
pub fn quad_mask_ps(first: &[u8]) -> Result<HostShader, ShaderError> {
    let c = Container::parse(first)?;
    let outputs = match c.part(FourCC::OSG1) {
        Some(part) => host_signature(part.data)?,
        None => Vec::new(),
    };
    let mut position = outputs
        .into_iter()
        .find(|e| e.kind == 3)
        .ok_or(ShaderError::Malformed("a first stage that writes no position"))?;
    position.interp = 4;
    position.usage = 0;
    let mut s = shader::Shader::new(true);
    s.inputs = vec![position];
    let b = s.entry;
    let h = s.user_data_handle();
    s.user_data = 1;
    let row = s.m.i32(0);
    let r = s.op(b, "cbufferLoadLegacy.i32", bitcode::Attr::ReadOnly, s.t.cbuf_ret, 59, &[h, row]);
    let mask = s.m.extract(b, r, 0);
    s.kill_by_quad_mask(b, 0, mask);
    s.m.terminate(b, bitcode::Term::Ret);
    Ok(HostShader {
        stage: HwStage::Ps,
        dxil: s.finish(),
        user_data: vec![UserData { index: 0, slot: 0, root: RootType::Other(USER_QUAD_MASK), dword: 0, sparse: 0 }],
        samplers: Vec::new(),
        static_samplers: Vec::new(),
        global_sampler_regs: false,
        root_cbvs: Vec::new(),
        root_srvs: Vec::new(),
        root_uavs: Vec::new(),
        store_provenance: StoreProvenance::no_stores(),
        root_indexed_views: Vec::new(),
        half_views: Vec::new(),
        half_accesses: 0,
        constant_reads: Vec::new(),
        slot_views: Vec::new(),
        lds_meetings: [0; 2],
        flat_tables: Vec::new(),
        promo_cbvs: Vec::new(),
    })
}

/// The program of `c` that [`translate`] translates: its vertex, pixel, compute or mesh
/// program.
fn translated_program(c: &Container) -> Result<NativeProgram, ShaderError> {
    let dxil = c
        .part(FourCC::DXIL)
        .ok_or(ShaderError::Malformed("no DXIL part"))?;
    let mut native = crate::native_programs(dxil.data)?
        .into_iter()
        .find(|p| {
            matches!(
                p.stage,
                HwStage::Vs | HwStage::Ps | HwStage::Cs | HwStage::Ms
            )
        })
        .ok_or(ShaderError::Unsupported {
            offset: 0,
            what: "a container without a vertex, pixel, compute or mesh program",
        })?;
    tile_balance::apply(c.raw, &mut native);
    Ok(native)
}

/// Whether [`translate`] of `container` can differ between builds with and without the
/// `diagnostics` feature: in a diagnostics build, for a program with a site with a candidate body
/// in [`sites`]' table, which such a build counts ([`sites::counted`], for no other program).
/// The translation reads the feature nowhere else but in [`loop_limit`], whose value is a setting
/// of its own. The shader cache keys on it.
pub fn differs_by_diagnostics(container: &[u8]) -> bool {
    sites::counted() && Container::parse(container).is_ok_and(|c| sites::has_bodies(by_hash::hash(&c)))
}

/// Pixel programs translated with killed lanes leaving at the kill (`without_live_quads`)
/// on AMD GPUs when `VCRR_NO_LIVE_QUADS` is unset or `default`: these shaders trigger
/// world-entry `DXGI_ERROR_DEVICE_HUNG` (`0x887A0006`) on AMD RDNA drivers when killed lanes
/// stay live in the quad (kept sorted for binary search).
const DEFAULT_NO_LIVE_QUADS: [u64; 5] = [
    0x35df_f737_5942_8365,
    0x43fc_2af1_f709_20f1,
    0x59b1_ba49_4f18_c894,
    0xb375_6505_5f2f_7d3b,
    0xc10e_7d95_d826_6d2a,
];

/// Pixel programs recorded from prior AMD device removals (`no-live-quads-learned.txt`),
/// set once before shader translation via [`set_learned_no_live_quads`].
static LEARNED_NO_LIVE_QUADS: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();

/// Sets the learned pixel program hashes for AMD `no_live_quads` recovery; the first call wins.
pub fn set_learned_no_live_quads(mut programs: Vec<u64>) {
    programs.sort_unstable();
    programs.dedup();
    let _ = LEARNED_NO_LIVE_QUADS.set(programs);
}

fn learned_no_live_quad(hash: u64) -> bool {
    LEARNED_NO_LIVE_QUADS
        .get()
        .is_some_and(|list| list.binary_search(&hash).is_ok())
}

/// Whether `container` is covered only by [`LEARNED_NO_LIVE_QUADS`] (so the shader cache keys
/// learned entries per program without invalidating the rest of the cache).
pub fn learned_no_live_quads_takes(container: &[u8]) -> bool {
    *no_live_quads() == NoLiveQuads::ByHost
        && lower::host_is_amd()
        && Container::parse(container).is_ok_and(|c| {
            let h = by_hash::hash(&c);
            learned_no_live_quad(h) && DEFAULT_NO_LIVE_QUADS.binary_search(&h).is_err()
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NoLiveQuads {
    /// Unset / `default`: [`DEFAULT_NO_LIVE_QUADS`] on AMD, none on NVIDIA/Intel.
    ByHost,
    /// `0`, `off`, `none`.
    None,
    /// `1`, `on`, `all`.
    All,
    /// Explicit comma-separated 16-hex-digit program hashes (sorted, deduped).
    Named(Vec<u64>),
}

fn parse_no_live_quads(value: Option<&str>) -> NoLiveQuads {
    let v = value.map(str::trim).unwrap_or_default().to_ascii_lowercase();
    match v.as_str() {
        "" | "default" => NoLiveQuads::ByHost,
        "0" | "off" | "none" => NoLiveQuads::None,
        "1" | "on" | "all" => NoLiveQuads::All,
        list => {
            let parse_hash = |h: &str| {
                let h = h.strip_prefix("0x").unwrap_or(h);
                (h.len() == 16).then(|| u64::from_str_radix(h, 16).ok()).flatten()
            };
            let named: Option<Vec<u64>> = list
                .split(',')
                .map(str::trim)
                .filter(|h| !h.is_empty())
                .map(parse_hash)
                .collect();
            match named {
                Some(mut hashes) if !hashes.is_empty() => {
                    hashes.sort_unstable();
                    hashes.dedup();
                    NoLiveQuads::Named(hashes)
                }
                _ => NoLiveQuads::ByHost,
            }
        }
    }
}

impl NoLiveQuads {
    fn takes(&self, host_amd: bool, hash: u64) -> bool {
        match self {
            NoLiveQuads::ByHost => host_amd && DEFAULT_NO_LIVE_QUADS.binary_search(&hash).is_ok(),
            NoLiveQuads::None => false,
            NoLiveQuads::All => true,
            NoLiveQuads::Named(named) => named.binary_search(&hash).is_ok(),
        }
    }

    fn key(&self, host_amd: bool) -> Option<String> {
        match self {
            NoLiveQuads::ByHost => host_amd.then(|| {
                DEFAULT_NO_LIVE_QUADS
                    .iter()
                    .map(|h| format!("{h:016x}"))
                    .collect::<Vec<_>>()
                    .join(",")
            }),
            NoLiveQuads::None => None,
            NoLiveQuads::All => Some("all".to_owned()),
            NoLiveQuads::Named(named) => {
                Some(named.iter().map(|h| format!("{h:016x}")).collect::<Vec<_>>().join(","))
            }
        }
    }
}

fn no_live_quads() -> &'static NoLiveQuads {
    static ASKED: std::sync::OnceLock<NoLiveQuads> = std::sync::OnceLock::new();
    ASKED.get_or_init(|| parse_no_live_quads(std::env::var("VCRR_NO_LIVE_QUADS").ok().as_deref()))
}

/// Active `VCRR_NO_LIVE_QUADS` selection for this host (used for shader cache keying and logs).
/// Returns `None` on NVIDIA when unset/default so non-AMD cache keys stay untouched.
pub fn no_live_quads_key() -> Option<String> {
    no_live_quads().key(lower::host_is_amd())
}

/// [`translate`] with killed pixel lanes leaving immediately at the kill (`without_live_quads`),
/// regardless of `VCRR_NO_LIVE_QUADS` (for tools and unit tests).
pub fn translate_leaving_at_kills(container: &[u8]) -> Result<HostShader, ShaderError> {
    let c = Container::parse(container)?;
    let native = translated_program(&c)?;
    let p = crate::spill::build(&native)?;
    structure::without_live_quads(|| translate_structured(&c, &native, &p))
}

/// [`translate`] of the program built. A pixel program whose killed lanes go on with their
/// quad ([`structure::live_quad_sources`]) and does not translate so is translated with them
/// leaving at the kill ([`structure::without_live_quads`]), as before they went on; so is
/// one `VCRR_NO_LIVE_QUADS` takes ([`NoLiveQuads`]), without the first form being tried.
fn translate_built(c: &Container, native: &NativeProgram, p: &ir::Program) -> Result<HostShader, ShaderError> {
    FELL_BACK.with(|f| f.set(None));
    if native.stage != HwStage::Ps {
        // Whole-quad mode is a pixel program's: no other stage has a kill that goes on.
        return structure::without_live_quads(|| translate_structured(c, native, p));
    }
    let h = by_hash::hash(c);
    let takes = no_live_quads().takes(lower::host_is_amd(), h)
        || (*no_live_quads() == NoLiveQuads::ByHost && lower::host_is_amd() && learned_no_live_quad(h));
    if takes && !structure::live_quad_sources(p).is_empty() {
        return structure::without_live_quads(|| translate_structured(c, native, p));
    }
    match translate_structured(c, native, p) {
        Err(e) if !structure::live_quad_sources(p).is_empty() => {
            FELL_BACK.with(|f| f.set(Some(e)));
            structure::without_live_quads(|| translate_structured(c, native, p))
        }
        r => r,
    }
}

thread_local! {
    /// Why the last [`translate_built`] on this thread left its killed lanes leaving at the
    /// kill, if it did ([`live_quads_fell_back`]).
    static FELL_BACK: std::cell::Cell<Option<ShaderError>> = const { std::cell::Cell::new(None) };
}

/// Whether the last translation on this thread fell back to killed lanes leaving at the kill,
/// with the error of the attempt that had them go on; taken once.
pub fn live_quads_fell_back() -> Option<ShaderError> {
    FELL_BACK.take()
}

/// The kills of the last emission on this thread ([`emit`]) whose branch a lane takes by its
/// quad ([`structure::live_quad_sources`]): those where a quad with no live lane leaves, and
/// those where every lane goes on (the kill sits where a quad's lanes may be apart).
pub fn live_quads_lowered() -> [u32; 2] {
    lower::take_live_quads()
}

/// The kills of `container`'s pixel program whose killed lanes go on with their quad
/// ([`structure::live_quad_sources`]): mask operations whose result an `s_wqm` reads and whose
/// SCC a branch reads. Zero for any other program, and for one that does not build.
pub fn live_quad_kills(container: &[u8]) -> usize {
    let Ok(c) = Container::parse(container) else { return 0 };
    let Ok(native) = translated_program(&c) else { return 0 };
    if native.stage != HwStage::Ps {
        return 0;
    }
    let Ok(p) = crate::spill::build(&native) else { return 0 };
    let sources = structure::live_quad_sources(&p);
    let read: crate::det::HashSet<_> = p
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| i.name().starts_with("s_cbranch_scc"))
        .filter_map(|i| i.read(ir::Reg::Scc))
        .collect();
    p.blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter(|i| i.write(ir::Reg::Scc).is_some_and(|s| read.contains(&s)))
        .filter(|i| i.writes.iter().any(|&(r, v)| matches!(r, ir::Reg::S(_)) && sources.contains(&v)))
        .count()
}

/// The instructions of `container`'s program that read other lanes as the console's lanes:
/// [pixel reads within a quad, compute samples with implicit derivatives, `ds_bpermute_b32` in a
/// compute wave of 64] ([`lower::lane_reads`]). Zeros for a program that does not build.
pub fn lane_reads(container: &[u8]) -> [usize; 3] {
    let Ok(c) = Container::parse(container) else { return [0; 3] };
    let Ok(native) = translated_program(&c) else { return [0; 3] };
    let Ok(p) = crate::spill::build(&native) else { return [0; 3] };
    lower::lane_reads(&p, native.stage, native.wave64)
}

/// [`translate_built`] of one structurisation.
fn translate_structured(c: &Container, native: &NativeProgram, p: &ir::Program) -> Result<HostShader, ShaderError> {
    // Structurisation first: tracing per-lane descriptors needs it (its
    // failure is reported after the earlier stages').
    let st = structure::structure(p);
    let res = resource::track(p, &native.layout, native.stage, st.as_ref().ok())?;
    let io = io::raise(p, native)?;
    let st = st?;
    emit(c, native, p, &st, &io, &res)
}

/// Emits a program whose earlier stages already ran.
pub fn emit(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
    io: &io::Io,
    res: &resource::Resources,
) -> Result<HostShader, ShaderError> {
    let _zone = vcrr_tracy::zone!("shader: emit");
    if interphigh::interp_high_half() == interphigh::InterpHigh::Report {
        interphigh::scan(by_hash::hash(c), native.stage, p);
    }
    ir::with_gone(by_hash::stripped_gone(c), || {
        ir::with_loops_open(by_hash::loops_open(c), || {
            let met = (native.stage == HwStage::Cs)
                .then(|| met_at_entry_barrier(native, p, st))
                .flatten();
            let (p, st, io, res) = match &met {
                Some((p, st, io, res)) => (p, st, io, res),
                None => (p, st, io, res),
            };
            match emit_forms(c, native, p, st, io, res) {
                // A descriptor only measured: once more with eight-dword loads taken for 2D
                // images ([`lower::with_measured_descriptors`]).
                Err(ShaderError::Unsupported { what, .. }) if what == lower::ONLY_DATA => {
                    lower::with_measured_descriptors(|| emit_forms(c, native, p, st, io, res))
                }
                r => r,
            }
        })
    })
}

fn met_at_entry_barrier(
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
) -> Option<(
    ir::Program,
    structure::Structured,
    io::Io,
    resource::Resources,
)> {
    let met = ir::reconverge_entry_barrier(p)?;
    let structured = if lower::escaping_execz_branches(p, st).contains(&0) {
        let ir::Exit::Branch { taken: meeting, .. } = met.blocks[0].exit else {
            return None;
        };
        structure::structure_wide(&met, &[0, meeting].into_iter().collect()).ok()?
    } else {
        structure::structure(&met).ok()?
    };
    let res = resource::track(&met, &native.layout, native.stage, Some(&structured)).ok()?;
    let io = io::raise(&met, native).ok()?;
    Some((met, structured, io, res))
}

/// [`emit`]: the forms tried.
fn emit_forms(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
    io: &io::Io,
    res: &resource::Resources,
) -> Result<HostShader, ShaderError> {
    // (what an earlier program's lowering on this thread left behind)
    lower::take_needs();
    lower::take_live_quads();
    // the rules of this one program, for every form of it tried below
    let _rules = by_hash::enter(by_hash::rules(c));
    let hash = by_hash::hash(c);
    let _hash = by_hash::enter_hash(hash);
    // and its lowering details by its own hash ([`by_hash::Lowering`])
    let _lowering = by_hash::enter_lowering(by_hash::lowering(c));
    let chosen = choose_form(c, native, p, st, io, res)?;
    // Only the winning attempt matters. For instance, 2cc4c197ee29e291
    // discards an earlier attempt with a divergent barrier.
    let need_pairs = chosen.loop_barriers || chosen.split_lds_atomics;
    let paired = need_pairs.then(|| {
        if chosen.stall_guard_off {
            ir::without_stall_guard(|| lane_pairs(c, native, p)).0
        } else {
            lane_pairs(c, native, p)
        }
    });
    let hazard = if chosen.loop_barriers {
        "a group barrier in a loop each lane leaves on its own"
    } else {
        "multiple returning LDS counter atomics"
    };
    paired_or_refused_for(Ok(chosen.shader), paired, hash, lower::host_max_wave() == 32, hazard)
}

/// Keep the pairing decisions attached to their form through widening and retries.
/// They need not be serialized or carried across translations on a worker.
pub(super) struct Form {
    pub(super) shader: HostShader,
    pub(super) loop_barriers: bool,
    pub(super) split_lds_atomics: bool,
    pub(super) stall_guard_off: bool,
}

impl Form {
    fn resolved(shader: HostShader) -> Self {
        Self {
            shader,
            loop_barriers: false,
            split_lds_atomics: false,
            stall_guard_off: false,
        }
    }
}

fn one_console_wave(native: &NativeProgram) -> bool {
    native.wave64
        && matches!(native.io, crate::native::StageIo::Cs(cs) if cs.threads.iter().product::<u32>() == 64)
}

/// Returning LDS counter/exchange/CAS/append/consume operations whose ordering
/// across two 32-lane halves of one 64-lane console wave can interleave when
/// executed more than once.
pub(super) fn is_returning_lds_counter(name: &str) -> bool {
    matches!(
        name,
        "ds_add_rtn_u32"
            | "ds_sub_rtn_u32"
            | "ds_rsub_rtn_u32"
            | "ds_inc_rtn_u32"
            | "ds_dec_rtn_u32"
            | "ds_add_rtn_u64"
            | "ds_sub_rtn_u64"
            | "ds_rsub_rtn_u64"
            | "ds_inc_rtn_u64"
            | "ds_dec_rtn_u64"
            | "ds_wrxchg_rtn_b32"
            | "ds_wrxchg_rtn_b64"
            | "ds_wrxchg2_rtn_b32"
            | "ds_wrxchg2_rtn_b64"
            | "ds_wrxchg2st64_rtn_b32"
            | "ds_wrxchg2st64_rtn_b64"
            | "ds_cmpst_rtn_b32"
            | "ds_cmpst_rtn_b64"
            | "ds_cmpst_rtn_f32"
            | "ds_cmpst_rtn_f64"
            | "ds_condxchg32_rtn_b64"
            | "ds_append"
            | "ds_consume"
            | "ds_ordered_count"
    )
}

fn block_in_loop(p: &ir::Program, start: usize) -> bool {
    let mut seen = vec![false; p.blocks.len()];
    let mut stack = p.blocks[start].exit.successors().to_vec();
    while let Some(b) = stack.pop() {
        if b == start {
            return true;
        }
        if !seen[b] {
            seen[b] = true;
            stack.extend(p.blocks[b].exit.successors());
        }
    }
    false
}

/// Whether `p` can execute two or more returning LDS counter/exchange atomics
/// dynamically (either >= 2 static ops, or a single op in a loop block).
pub(super) fn has_multi_returning_lds_counters(p: &ir::Program) -> bool {
    let mut first_block = None;
    let mut count = 0usize;
    for (b, blk) in p.blocks.iter().enumerate() {
        for inst in &blk.insts {
            if is_returning_lds_counter(inst.name()) {
                count += 1;
                if count >= 2 {
                    return true;
                }
                first_block = Some(b);
            }
        }
    }
    first_block.is_some_and(|b| block_in_loop(p, b))
}

/// Adapted from upstream #6131 and #6509. Never use a known unsafe split form on a
/// 32-lane host. Preserve the existing fallback on a 64-lane host trying its 32-lane retry.
#[cfg(test)]
fn paired_or_refused(
    chosen: Result<HostShader, ShaderError>,
    paired: Option<Result<(HostShader, Option<u32>), ShaderError>>,
    hash: u64,
    host_wave32: bool,
) -> Result<HostShader, ShaderError> {
    paired_or_refused_for(
        chosen,
        paired,
        hash,
        host_wave32,
        "a group barrier in a loop each lane leaves on its own",
    )
}

fn paired_or_refused_for(
    chosen: Result<HostShader, ShaderError>,
    paired: Option<Result<(HostShader, Option<u32>), ShaderError>>,
    hash: u64,
    host_wave32: bool,
    hazard: &str,
) -> Result<HostShader, ShaderError> {
    let why = match paired {
        None => return chosen,
        Some(Ok((shader, wave))) if wave != Some(64) => return Ok(shader),
        Some(_) if !host_wave32 => return chosen,
        Some(Err(e @ ShaderError::Unsupported { what: lower::ONLY_DATA, .. })) => return Err(e),
        Some(Ok(_)) => "the paired form asks for 64-lane waves".to_owned(),
        Some(Err(ShaderError::Unsupported { what, .. })) => what.to_owned(),
        Some(Err(e)) => e.to_string(),
    };
    Err(ShaderError::Unsupported {
        offset: 0,
        what: kept_text(format!(
            "program {hash:016x}: {hazard}, in a console wave run as two 32-lane host waves; lane pairs refused: {why}"
        )),
    })
}

/// `text` as the `&'static str` a [`ShaderError`] holds: each distinct text is allocated once
/// and kept for the life of the process (one per program [`paired_or_refused_for`] refuses).
fn kept_text(text: String) -> &'static str {
    static KEPT: std::sync::Mutex<std::collections::BTreeSet<&'static str>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(&known) = kept.get(text.as_str()) {
        return known;
    }
    let new: &'static str = Box::leak(text.into_boxed_str());
    kept.insert(new);
    new
}

/// A descriptor used only as data is the one refusal that `emit` retries with
/// measured descriptors. Preserve its original location across unsuccessful forms.
fn lane_pair_data_refusal(
    paired: &Result<(HostShader, Option<u32>), ShaderError>,
) -> Option<(usize, &'static str)> {
    match paired {
        Err(ShaderError::Unsupported { offset, what }) if *what == lower::ONLY_DATA => Some((*offset, *what)),
        _ => None,
    }
}

fn settled<T>(r: Result<T, ShaderError>, paired_err: Option<(usize, &'static str)>) -> Result<T, ShaderError> {
    match (r, paired_err) {
        (Err(ShaderError::Unsupported { .. }), Some((offset, what))) => Err(ShaderError::Unsupported { offset, what }),
        (r, _) => r,
    }
}

fn choose_form(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
    io: &io::Io,
    res: &resource::Resources,
) -> Result<Form, ShaderError> {
    let rule = by_hash::rule(c);
    let done = |r: &Result<(Form, Option<u32>), ShaderError>| matches!(r, Ok((_, wave)) if *wave != Some(64));
    let mut paired_err = None;
    let tried_lane_pairs = pair_lds_counters(c, native, p, rule);
    if tried_lane_pairs {
        let paired = lane_pairs(c, native, p);
        if matches!(&paired, Ok((_, wave)) if *wave != Some(64)) {
            return paired.map(|(shader, _)| Form::resolved(shader));
        }
        paired_err = lane_pair_data_refusal(&paired);
    }
    if let crate::native::StageIo::Cs(compute) = native.io {
        let mut wide = lower::escaping_execz_branches(p, st);
        wide.extend(st.wide.iter().copied());
        if !wide.is_empty() {
            return settled(emit_execz_wide(c, native, compute, p, st, io, &wide), paired_err);
        }
    }
    // A program named in [`by_hash`]: each host wave as a wave of its own, where its wave-wide
    // values are the allocation idiom's ([`lower::wave_local`]), before the form that has the
    // two host waves exchange them.
    if rule == Some(by_hash::Rule::LocalWaves)
        && native.stage == HwStage::Cs
        && native.wave64
        && host_uses_wave32()
        && lower::wave_local(p, st).is_ok()
    {
        let local = lower::with_local_waves(|| emit_program(c, native, p, st, io, res));
        if matches!(&local, Ok((_, wave)) if *wave != Some(64)) {
            return local.map(|(form, _)| form);
        }
    }
    lower::take_needs();
    let original = emit_program(c, native, p, st, io, res);
    let original_needs = lower::take_needs();
    // A console wave64 compute program on a host of 32-lane waves that
    // still needs 64 lanes, or whose cross-lane code sits where not every
    // lane runs: once more with its early-outs left out
    // ([`ir::without_early_outs`]), which is what usually keeps the whole
    // body from being a block every lane runs.
    let stuck = match &original {
        Ok((_, wave)) => *wave == Some(64),
        Err(ShaderError::Unsupported { what, .. }) => lower::needs_every_lane(what),
        Err(_) => false,
    };
    // (a mask with lanes elsewhere is only helped by the exact forms: not by each half-wave
    // on its own)
    let exact_only = matches!(&original, Err(ShaderError::Unsupported { what, .. }) if *what == lower::MASK_ELSEWHERE);
    // The program in two other forms: without its early-outs, and
    // without any branch that only skips code no lane is left for.
    let form = |p: Option<ir::Program>| {
        p.and_then(|p| {
            let st = structure::structure(&p).ok()?;
            let io = io::raise(&p, native).ok()?;
            let res = resource::track(&p, &native.layout, native.stage, Some(&st)).ok()?;
            Some((p, st, io, res))
        })
    };
    if stuck && native.stage == HwStage::Cs && native.wave64 && host_uses_wave32() {
        // A program named in [`by_hash`]: as the console runs it, two console lanes to a
        // host thread ([`lane_pairs`]).
        if !tried_lane_pairs && rule == Some(by_hash::Rule::LanePairs) {
            let paired = lane_pairs(c, native, p);
            if matches!(&paired, Ok((_, wave)) if *wave != Some(64)) {
                return paired.map(|(shader, _)| Form::resolved(shader));
            }
            paired_err = lane_pair_data_refusal(&paired);
        }
        // Each host wave as a wave of its own (`lower::with_local_waves`),
        // for programs still stopped where not every lane runs. Where the
        // wave operations are the allocation idiom ([`lower::wave_local`])
        // that is exact. Other programs are taken the same way last of all,
        // each half-wave giving its own results (approximate: a tile-wide
        // result becomes two half-tile ones).
        let idiom = |p: &ir::Program, st: &structure::Structured| match lower::wave_local(p, st) {
            Ok(()) => true,
            Err(_) => false,
        };
        // A program named in [`by_hash`]: as the console runs it. No skip is left out (a
        // lane the console keeps out of a region stays out of it), the per-lane branches
        // around its cross-lane code are the whole wave's ([`widen`]), and the two host
        // waves exchange there.
        if rule == Some(by_hash::Rule::WaveWide) {
            let again = widen(c, native, p, false, Some((st, io, res)));
            if done(&again) {
                return again.map(|(form, _)| form);
            }
        }
        // A program named in [`by_hash`]: as the console runs it. No skip is left out (a
        // lane the console keeps out of a region stays out of it), the per-lane branches
        // around its cross-lane code are the whole wave's ([`widen`]), the two host waves
        // exchange there, and first-lane reads of values made of scalars need no exchange
        // ([`lower::with_made`]).
        if rule == Some(by_hash::Rule::WaveWideMade) {
            let again = lower::with_made(|| widen(c, native, p, false, Some((st, io, res))));
            if done(&again) {
                return again.map(|(form, _)| form);
            }
        }
        let mut forms = [None, None];
        for (n, f) in forms.iter_mut().enumerate() {
            *f = form(if n == 0 { ir::without_early_outs(p) } else { ir::without_skips(p, false) });
            if let Some((p, st, io, res)) = f {
                let again = emit_program(c, native, p, st, io, res);
                if done(&again) {
                    return again.map(|(form, _)| form);
                }
            }
        }
        let mut deep = None;
        // exact first: each host wave on its own where that is exact (the idiom, every
        // form; no barriers), then the other exact forms; then approximate
        for exact in [true, false] {
            if !exact {
                // Before anything approximate, the exact forms that cost group barriers.
                // Every skip left out that the code after it cannot see
                // ([`ir::without_skips`], `deep`): most of the body is then code every
                // lane runs, where the two host waves can exchange.
                let deep = deep.get_or_insert_with(|| form(ir::without_skips(p, true)));
                if let Some((p, st, io, res)) = &*deep {
                    let again = emit_program(c, native, p, st, io, res);
                    if done(&again) {
                        return again.map(|(form, _)| form);
                    }
                }
                // A program named in [`by_hash`]: as the console runs it. The branches around
                // its wave-wide values are taken by the whole console wave ([`widen`], on the
                // program as it is: no skip is left out, so a wave with no lane left for a
                // region stays out of it as on the console), and the two host waves exchange
                // those values there.
                if rule == Some(by_hash::Rule::ConsoleBranches) {
                    let again = lower::with_console_branches(|| widen(c, native, p, true, None));
                    if done(&again) {
                        return again.map(|(form, _)| form);
                    }
                }
            }
            if exact_only {
                continue;
            }
            // The program as it is before its other forms: a host wave on
            // its own may leave at an early-out as the console's wave does,
            // so nothing is gained by leaving the early-outs out, and
            // without them the lanes and groups the console drops after a
            // few loads walk every loop on whatever their records hold
            // (CS_Prop_BatchCull and CS_Tree_BatchCull: counts and offsets
            // read from the heap, in loops nested three deep).
            if idiom(p, st) == exact {
                let local = lower::with_local_waves(|| emit_program(c, native, p, st, io, res));
                if done(&local) {
                    return local.map(|(form, _)| form);
                }
            }
            for f in &forms {
                if let Some((p, st, io, res)) = f
                    && idiom(p, st) == exact
                {
                    let local = lower::with_local_waves(|| emit_program(c, native, p, st, io, res));
                    if done(&local) {
                        return local.map(|(form, _)| form);
                    }
                }
            }
        }
        if !exact_only {
            // Last: every mask and lane read per host wave.
            for f in &forms {
                if let Some((p, st, io, res)) = f {
                    let local = lower::with_local_waves_any(|| emit_program(c, native, p, st, io, res));
                    if done(&local) {
                        return local.map(|(form, _)| form);
                    }
                }
            }
            let local = lower::with_local_waves_any(|| emit_program(c, native, p, st, io, res));
            if done(&local) {
                return local.map(|(form, _)| form);
            }
        }
        // Last of all: the per-lane branches around the places still stopped taken as the
        // console takes them, by the whole wave at once ([`widen`]), at two group barriers per
        // such branch, for a program every other form left at 64 lanes. It comes after every
        // other form because it puts group barriers inside branches and loops, and four runs
        // lost the card in a submission of two programs that had just moved to it
        // (`ptfx_CS_lightAtlas_Sprite` and `_Trail`); those programs are taken by an earlier
        // form and never get here. A program left at 64 lanes is refused by a host of 32-lane
        // waves (its pipeline fails, E_INVALIDARG on an RTX 5070), so it never runs either
        // way. On an RTX 5070 this brings `CS_Tiling_Generate_Opaque` and `CS_Visibility` to
        // 32 lanes.
        let deep = deep.get_or_insert_with(|| form(ir::without_skips(p, true)));
        let bases = [
            deep.as_ref().map(|f| (&f.0, &f.1)),
            forms[1].as_ref().map(|f| (&f.0, &f.1)),
            forms[0].as_ref().map(|f| (&f.0, &f.1)),
            Some((p, st)),
        ];
        if let Some((base, base_st)) = bases.into_iter().flatten().next() {
            let first = std::ptr::eq(base, p).then_some((st, io, res));
            let again = widen_with(c, native, base, false, Vec::new(), Vec::new(), first, Some(base_st.joins()));
            if done(&again) {
                return again.map(|(form, _)| form);
            }
        }
        // Still at 64 lanes: the host refuses the pipeline (E_INVALIDARG) and the program
        // never runs. Once more without the cautious half of the stall guard of
        // `ir::without_skips` (a skip kept in front of any region that reads lanes and has a
        // loop; one in front of a loop that provably never ends for an empty wave stays): with
        // it CS_CalcRasterClassificationListCounts (eae3498e6553afa8) and its two variants
        // (67353810417f6c19, 4e9b58cc637d9272) keep the skip in front of the thread-0 prefix sum
        // over the group's waves (0xfb8 in eae3...), whose two loops are bounded by scalar
        // counters and end on any wave, and an RTX 4070 refused all three.
        if matches!(&original, Ok((_, Some(64)))) {
            if ir::stall_guard_off() {
                ir::note_still_wide();
            } else {
                // Decide on lane pairing once, after selecting the winning retry.
                // Otherwise a refused pairing here can be hidden by the original
                // wave64 form, even when the refusal would trigger a descriptor retry.
                let (again, wide) = ir::without_stall_guard(|| {
                    lower::take_needs();
                    lower::take_live_quads();
                    choose_form(c, native, p, st, io, res)
                });
                if again.is_ok() && !wide {
                    return again;
                }
            }
        }
    }
    if native.stage == HwStage::Cs
        && !host_uses_wave32()
        && matches!(&original, Err(ShaderError::Unsupported { what, .. }) if lower::needs_every_lane(what))
    {
        let kept = ir::with_gone(true, || {
            [ir::without_early_outs(p), ir::without_skips(p, false)].into_iter().find_map(|again| {
                let (p, st, io, res) = form(again)?;
                emit_program(c, native, &p, &st, &io, &res).ok()
            })
        });
        if let Some((form, _)) = kept {
            return Ok(form);
        }
    }
    // SCC of a mask operation joined with a scalar test behind a per-lane skip (the 32-lane
    // trace programs), or a scalar descriptor joined there (`lower::Lower::split_join`): right
    // once the wave takes that skip together ([`widen`]; the lowering has named the skipped
    // blocks).
    let mut deferred_split_joins = false;
    let original = match original {
        Err(ShaderError::Unsupported { what, .. })
            if native.stage == HwStage::Cs && what == lower::LANE_MASK =>
        {
            let (initial_wide, initial_latched) = if original_needs.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                lower::branches_and_latches(p, st, res, &original_needs).unwrap_or_default()
            };
            let again = widen_with(c, native, p, false, initial_wide, initial_latched, Some((st, io, res)), None);
            match again {
                Ok(_) => again,
                Err(ShaderError::Unsupported { what: w, .. })
                    if w != lower::LANE_MASK && !threading::constant_edges(p, st).is_empty() =>
                {
                    deferred_split_joins = true;
                    again
                }
                // (a descriptor joined after a per-lane skip: each lane's own, non-uniform,
                // rather than no translation)
                Err(_) => lower::with_split_joins(|| emit_program(c, native, p, st, io, res)),
            }
        }
        other => other,
    };
    let original = original.map(|(form, _)| form);
    // Retry unsupported programs only. Threading can separate an unknown
    // register value from its apparent use on a mutually exclusive path.
    if !matches!(original, Err(ShaderError::Unsupported { .. })) {
        return settled(original, paired_err);
    }
    let edges = threading::constant_edges(p, st);
    if edges.is_empty() {
        return settled(original, paired_err);
    }
    let threaded = (|| -> Result<Form, ShaderError> {
        let tp = ir::thread_edges(p, &edges)?;
        let tst = structure::structure(&tp)?;
        let tio = io::raise(&tp, native)?;
        let tres = resource::track(&tp, &native.layout, native.stage, Some(&tst))?;
        lower::take_needs();
        let attempt = emit_program(c, native, &tp, &tst, &tio, &tres);
        let tneeds = lower::take_needs();
        let out = match attempt {
            // (a descriptor joined after a per-lane skip, as above: widened where possible in a
            // compute program, else each lane's own rather than no translation)
            Err(ShaderError::Unsupported { what, .. }) if what == lower::LANE_MASK => {
                if native.stage == HwStage::Cs {
                    let (twide, tlatched) = if tneeds.is_empty() {
                        (Vec::new(), Vec::new())
                    } else {
                        lower::branches_and_latches(&tp, &tst, &tres, &tneeds).unwrap_or_default()
                    };
                    widen_with(c, native, &tp, false, twide, tlatched, Some((&tst, &tio, &tres)), None)
                        .or_else(|_| lower::with_split_joins(|| emit_program(c, native, &tp, &tst, &tio, &tres)))
                } else {
                    lower::with_split_joins(|| emit_program(c, native, &tp, &tst, &tio, &tres))
                }
            }
            r => r,
        };
        out.map(|(form, _)| form)
    })();
    if threaded.is_err() && deferred_split_joins {
        let split = lower::with_split_joins(|| emit_program(c, native, p, st, io, res));
        return settled(split.map(|(form, _)| form), paired_err);
    }
    settled(threaded, paired_err)
}

fn emit_execz_wide(
    c: &Container,
    native: &NativeProgram,
    compute: crate::native::ComputeIo,
    p: &ir::Program,
    st: &structure::Structured,
    io: &io::Io,
    wide: &crate::det::HashSet<usize>,
) -> Result<Form, ShaderError> {
    let threads = compute.threads.iter().product::<u32>();
    let console_wave = if native.wave64 { 64 } else { 32 };
    if threads > console_wave && lower::unsafe_scalar_widening(p, wide) {
        return Err(ShaderError::Unsupported {
            offset: 0,
            what: lower::EXECZ_BYPASSES_BARRIER,
        });
    }
    let inside_a_branch = || {
        lower::branch_regions(st, true).is_none_or(|regions| {
            regions
                .iter()
                .any(|(_, region)| wide.iter().any(|&b| region[b]))
        })
    };
    if native.wave64
        && host_uses_wave32()
        && threads > 64
        && wide.iter().any(|&b| b != 0)
        && inside_a_branch()
    {
        return Err(ShaderError::Unsupported {
            offset: 0,
            what: lower::SPLIT_WAVE_VOTE,
        });
    }
    let exact = structure::structure_wide_after(p, wide, st.joins())?;
    let tracked = resource::track(p, &native.layout, native.stage, Some(&exact))?;
    #[cfg(test)]
    WIDENED.set(wide.len());
    emit_program(c, native, p, &exact, io, &tracked).map(|(form, _)| form)
}

#[cfg(test)]
thread_local! {
    /// How many branches the last [`widen`] on this thread took wave-wide, for tests.
    pub(super) static WIDENED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What [`widen`] stops with for a group barrier in a widened branch's region in a thread group
/// of several console waves.
const BARRIER_IN_WIDE: ShaderError = ShaderError::Unsupported {
    offset: 0,
    what: "a group barrier in a wave-wide branch in a thread group of several console waves",
};

/// Whether a group barrier (`s_barrier`) of `p` stands in the region of one of the branches
/// `wide` names (closing those IR blocks); where the regions are not known (an indirect exit),
/// whether `p` has a group barrier at all.
fn barrier_in_wide(
    p: &ir::Program,
    st: &structure::Structured,
    wide: &crate::det::HashSet<usize>,
) -> bool {
    let barrier = |blk: &ir::Block| blk.insts.iter().any(|i| i.name() == "s_barrier");
    if wide.is_empty() || !p.blocks.iter().any(barrier) {
        return false;
    }
    let Some(regions) = lower::branch_regions(st, true) else {
        return true;
    };
    regions.iter().filter(|(b, _)| wide.contains(b)).any(|(_, region)| {
        region
            .iter()
            .enumerate()
            .any(|(blk, &inside)| inside && p.blocks.get(blk).is_some_and(barrier))
    })
}

/// `p` (a console wave64 compute program on a host of 32-lane waves) with the per-lane
/// branches around its cross-lane code taken wave-wide ([`structure::structure_wide`]): the
/// lowering names the blocks where the two host waves must meet and could not
/// (`lower::take_needs`), the branches whose regions hold them are widened, and so on until
/// it translates or a branch cannot be widened. Only where a thread group is one console
/// wave: with several, the waves of a group would decide differently and a barrier inside
/// such a branch would wait for threads that never come.
///
/// A program whose console waves are the host's (the first arm below) is taken wave-wide in
/// a group of several waves too: each wave then takes a widened branch on its own, as the
/// console's waves do, and nothing has the waves meet. That holds only while no group
/// barrier (`s_barrier`) of the program stands in a widened branch's region: a wave that does
/// not enter would leave the others waiting there. Such a program is not widened
/// ([`BARRIER_IN_WIDE`]); `choose_form` then goes on with the program's other forms.
///
/// `per_lane_resources`: the resources are tracked on the per-lane form of the program
/// instead of the widened one. A waterfall loop is proven on what a lane knows where it
/// enters the loop ([`resource::track`]); inside a widened branch a lane knows nothing of
/// its own EXEC bit, the proof fails, and the loop's first-lane read would be exchanged
/// between the host waves inside a loop each lane leaves on its own. The loop is the same
/// console code either way: a lane in EXEC is served on the pass that reads its own value,
/// and a lane outside EXEC (which the per-lane form does not bring there) has every
/// instruction of the loop masked off and leaves after one pass.
fn widen(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    per_lane_resources: bool,
    first: Option<(&structure::Structured, &io::Io, &resource::Resources)>,
) -> Result<(Form, Option<u32>), ShaderError> {
    widen_with(c, native, p, per_lane_resources, Vec::new(), Vec::new(), first, None)
}

#[allow(clippy::too_many_arguments)]
fn widen_with(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    per_lane_resources: bool,
    initial_wide: Vec<usize>,
    initial_latched: Vec<usize>,
    first: Option<(&structure::Structured, &io::Io, &resource::Resources)>,
    earlier: Option<&structure::Joins>,
) -> Result<(Form, Option<u32>), ShaderError> {
    const NOT: ShaderError = ShaderError::Unsupported {
        offset: 0,
        what: "wave-wide branches in a thread group of several console waves",
    };
    match native.io {
        // (a program whose waves are the host's meets no one: no barrier, any group)
        crate::native::StageIo::Cs(_) if !(native.wave64 && host_uses_wave32()) => {}
        crate::native::StageIo::Cs(cs) if cs.threads.iter().product::<u32>() == 64 => {}
        _ => return Err(NOT),
    }
    // (a thread group of several console waves: see above)
    let several_waves = match native.io {
        crate::native::StageIo::Cs(cs) => {
            cs.threads.iter().product::<u32>() > if native.wave64 { 64 } else { 32 }
        }
        _ => false,
    };
    let mut wide: crate::det::HashSet<usize> = initial_wide.into_iter().collect();
    let mut latched: crate::det::HashSet<usize> = initial_latched.into_iter().collect();
    let mut settled = earlier.or(first.map(|f| f.0.joins())).cloned();
    let per_lane = if per_lane_resources {
        let st = structure::structure(p)?;
        settled = Some(st.joins().clone());
        Some(resource::track(p, &native.layout, native.stage, Some(&st))?)
    } else {
        None
    };
    let mut first = first.filter(|_| !per_lane_resources && wide.is_empty());
    let mut raised: Option<io::Io> = None;
    loop {
        let (made_st, tracked);
        let (st, io, res) = match first.take() {
            Some(f) => f,
            None => {
                let mut st = match &settled {
                    Some(joins) => structure::structure_wide_after(p, &wide, joins)?,
                    None => structure::structure_wide(p, &wide)?,
                };
                if several_waves && barrier_in_wide(p, &st, &wide) {
                    return Err(BARRIER_IN_WIDE);
                }
                st.latched = wide.iter().any(|b| latched.contains(b));
                settled = Some(st.joins().clone());
                made_st = st;
                if raised.is_none() {
                    raised = Some(io::raise(p, native)?);
                }
                let made_io = raised.as_ref().expect("raised above");
                let res = match &per_lane {
                    Some(res) => res,
                    None => {
                        tracked = resource::track(p, &native.layout, native.stage, Some(&made_st))?;
                        &tracked
                    }
                };
                (&made_st, made_io, res)
            }
        };
        lower::take_needs();
        let r = emit_program(c, native, p, st, io, res);
        let needs = lower::take_needs();
        // (or translated for 64-lane waves still: shared memory read and written where not
        // every lane runs, whose blocks the lowering names too)
        let stuck = matches!(&r, Err(ShaderError::Unsupported { what, .. })
                if lower::needs_every_lane(what) || *what == lower::LANE_MASK && !needs.is_empty())
            || matches!(&r, Ok((_, Some(64)))) && !needs.is_empty();
        if !stuck {
            // The console-wave form ([`lower::with_made`]) gives every thread the console
            // wave's scalars only if none written where some lanes run is read where the
            // others run too (a thread that skipped the writer would hold another value):
            // refused otherwise.
            if lower::made_on() && r.is_ok() {
                let escapes = lower::scalar_escapes(p, st);
                if escapes.is_none_or(|e| !e.is_empty()) {
                    return Err(ShaderError::Unsupported {
                        offset: 0,
                        what: "a scalar written where some lanes run, read where the others run",
                    });
                }
            }
            #[cfg(test)]
            WIDENED.set(wide.len());
            return r;
        }
        let (more, added) = lower::branches_and_latches(p, st, res, &needs).unwrap_or_default();
        let more: Vec<usize> = more
            .into_iter()
            .filter(|b| !wide.contains(b))
            .collect();
        if more.is_empty() {
            #[cfg(test)]
            WIDENED.set(wide.len());
            return r;
        }
        latched.extend(added);
        wide.extend(more);
    }
}

/// The bits of a corner's vertex index in a mesh primitive export. The hardware's export
/// gives each corner ten bits: a 9-bit index and above it the corner's edge flag (bits 9,
/// 19 and 29), which is no part of the index. `VCRR_MESH_EDGE_FLAGS=1` reads it so;
/// without it all ten bits are taken as the index, and a primitive with an edge flag set
/// names a vertex past the declared count and is culled.
fn corner_index_mask() -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("VCRR_MESH_EDGE_FLAGS").is_some_and(|v| v == "1")) {
        0x1FF
    } else {
        0x3FF
    }
}

fn pair_lds_counters(c: &Container, native: &NativeProgram, p: &ir::Program, rule: Option<by_hash::Rule>) -> bool {
    by_hash::hash(c) == 0x369c_be90_6ea7_2764
        && rule == Some(by_hash::Rule::LanePairs)
        && host_uses_wave32()
        && native.wave64
        && matches!(native.io, crate::native::StageIo::Cs(cs)
            if cs.threads.iter().product::<u32>() == 64 && by_hash::lds_bytes(&native.code, &cs) > 0)
        && has_multi_returning_lds_counters(p)
}

#[cfg(test)]
mod particle_visibility_tests {
    use super::*;

    const PAIRED: Option<by_hash::Rule> = Some(by_hash::Rule::LanePairs);

    fn with_host_wave<R>(lanes: u32, f: impl FnOnce() -> R) -> R {
        struct Restore(Option<u32>);

        impl Drop for Restore {
            fn drop(&mut self) {
                lower::TEST_HOST_WAVE.set(self.0);
            }
        }

        let _restore = Restore(lower::TEST_HOST_WAVE.replace(Some(lanes)));
        f()
    }

    fn counter_program(code: &[u32]) -> NativeProgram {
        NativeProgram {
            stage: HwStage::Cs,
            wave64: true,
            vgprs: 12,
            layout: Vec::new(),
            used: Vec::new(),
            io: crate::native::StageIo::Cs(crate::native::ComputeIo {
                rsrc2: 1 << 15,
                threads: [64, 1, 1],
            }),
            code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        }
    }

    fn visibility_container() -> Vec<u8> {
        let path = std::env::var_os("VCRR_TEST_CS_VISIBILITY").expect("CS_Visibility container path");
        std::fs::read(path).unwrap()
    }

    fn compute_group_and_wave_size(shader: &HostShader) -> (u32, u32, u32) {
        let dxil = Container::parse(&shader.dxil).unwrap();
        let psv = dxil.part(FourCC::PSV0).unwrap();
        let at = |offset: usize| crate::dxbc::u32_at(psv.data, 4 + offset).unwrap();
        (at(36) * at(40) * at(44), at(16), at(20))
    }

    #[test]
    fn early_counter_pairing_excludes_other_lane_pairs_shaders() {
        let native = counter_program(&[
            0x7E0A_0280,
            0xD880_0008, 0x0700_0005,
            0xD880_000C, 0x0800_0005,
            0xBF81_0000,
        ]);
        let p = crate::spill::build(&native).unwrap();
        let c = Container { digest: [0; 16], version: (0, 0), size: 0, parts: Vec::new(), raw: &[] };
        with_host_wave(32, || {
            assert!(!pair_lds_counters(&c, &native, &p, PAIRED));
        });
    }

    #[test]
    #[ignore = "requires the title's CS_Visibility container"]
    fn cs_visibility_translates_with_paired_lds_counters() {
        let bytes = visibility_container();
        let c = Container::parse(&bytes).unwrap();
        assert_eq!(by_hash::hash(&c), 0x369c_be90_6ea7_2764);
        let native = translated_program(&c).unwrap();
        let p = crate::spill::build(&native).unwrap();
        let rule = by_hash::rule(&c);
        with_host_wave(64, || {
            assert!(!pair_lds_counters(&c, &native, &p, rule));
        });
        with_host_wave(32, || {
            assert!(pair_lds_counters(&c, &native, &p, rule));
            let shader = translate(&bytes).expect("paired CS_Visibility");
            assert_eq!(compute_group_and_wave_size(&shader), (32, 32, 32));
            assert_eq!(shader.lds_meetings, [0, 0]);
            if let Ok(mut validator) = validator::Validator::load(validator::Validator::default_path().as_deref()) {
                validator.validate(&mut shader.dxil.clone()).expect("validate paired visibility shader");
            }
        });
    }

    #[test]
    #[ignore = "requires the title's CS_Visibility container"]
    fn refused_early_counter_pairing_is_refused_on_wave32_and_keeps_wave64_retry() {
        let bytes = visibility_container();
        let c = Container::parse(&bytes).unwrap();
        let native = counter_program(&[
            0x7E0A_0280,
            0xD880_0008, 0x0700_0005,
            0xD880_000C, 0x0800_0705,
            0x7D8A_0080,
            0xBE94_246A,
            0xD84C_0010, 0x0000_0700,
            0x88FE_7E14,
            0xBF81_0000,
        ]);
        let p = crate::spill::build(&native).unwrap();
        with_host_wave(32, || {
            assert!(pair_lds_counters(&c, &native, &p, by_hash::rule(&c)));
            let err = lane_pairs(&c, &native, &p).expect_err("pairing must refuse a per-lane compare-exchange loop on LDS");
            assert!(matches!(err, ShaderError::Unsupported { what, .. } if what.starts_with("lane pairs:")), "{err:?}");
            let refused = translate_built(&c, &native, &p).expect_err("wave32 host must refuse unsafe split counters");
            assert!(
                matches!(refused, ShaderError::Unsupported { what, .. }
                    if what.contains("multiple returning LDS counter atomics") && what.contains("lane pairs refused")),
                "{refused:?}"
            );
        });
        with_host_wave(64, || {
            struct RestoreWave32(Option<bool>);
            impl Drop for RestoreWave32 {
                fn drop(&mut self) {
                    lower::TEST_HOST_WAVE32.set(self.0);
                }
            }
            let _guard = RestoreWave32(lower::TEST_HOST_WAVE32.replace(Some(true)));
            let shader = translate_built(&c, &native, &p).expect("wave64 host retry preserves fallback");
            assert_eq!(compute_group_and_wave_size(&shader), (64, 32, 32));
        });
    }
}

/// A console wave64 compute program for a host of 32-lane waves, exact and without a group
/// barrier in its body: the program as the console runs it, each host thread running two
/// console lanes.
///
/// Every branch on a lane mask is taken by the whole wave ([`structure::structure_wide`]
/// with all of them), so the lanes of a wave stay together from the first instruction to the
/// last as on the console, EXEC is a guard on each vector instruction, and a scalar register
/// holds the wave's one value. Lowered as for a host of 64-lane waves, that is the console's
/// program lane for lane. [`lower::with_lane_pairs`] then gives each host thread lanes `n` and
/// `n + 32` of a console wave: a host wave of 32 holds all 64, and a ballot, a reduction, a
/// first-lane read is the console wave's without anything crossing between host waves.
///
/// For a thread group of whole 64-lane console waves (`threads % 64 == 0`); multi-wave
/// groups allocate one counter dword in group memory to assign each host wave its console
/// wave index (`shader::Shader::pair_lanes`).
fn lane_pairs(c: &Container, native: &NativeProgram, p: &ir::Program) -> Result<(HostShader, Option<u32>), ShaderError> {
    let per_lane = structure::structure(p)?;
    let wide: crate::det::HashSet<usize> =
        (0..p.blocks.len()).filter(|&b| per_lane.wave_any.get(b).copied().flatten().is_some()).collect();
    let st = structure::structure_wide_after(p, &wide, per_lane.joins())?;
    let io = io::raise(p, native)?;
    let res = resource::track(p, &native.layout, native.stage, Some(&st))?;
    lower::take_needs();
    let r = lower::with_lane_pairs(|| emit_program(c, native, p, &st, &io, &res));
    lower::take_needs();
    r.map(|(form, wave)| (form.shader, wave))
}

/// The translated program, and the wave size it requires of the host.
fn emit_program(
    c: &Container,
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
    io: &io::Io,
    res: &resource::Resources,
) -> Result<(Form, Option<u32>), ShaderError> {
    let sig = |fourcc, native_16bit| -> Result<Vec<container::SigElement>, ShaderError> {
        match c.part(fourcc) {
            Some(part) => signature_with(part.data, native_16bit),
            None => Ok(Vec::new()),
        }
    };
    let pixel = native.stage == HwStage::Ps;
    let feeds_pixel = matches!(native.stage, HwStage::Vs | HwStage::Ms);
    let fp16_io = mesh_f16_intrinsic_sram_enabled() || mesh_fp16_io_enabled();
    let mut inputs = sig(FourCC::ISG1, pixel && fp16_io)?;
    let mut outputs = sig(FourCC::OSG1, feeds_pixel && fp16_io)?;
    // Interpolation as the console container's PSV0 declares it, falling back
    // to DXC's defaults when no PSV0 is present; pixel inputs that are read
    // also get the mode their barycentrics say.
    let psv_modes = c
        .part(FourCC::PSV0)
        .and_then(|p| psv_interps(p.data, pixel));
    let interpolated = if pixel { &mut inputs } else { &mut outputs };
    for e in interpolated {
        let from_psv = psv_modes.as_ref().and_then(|m| {
            let key = match e.row {
                Some(r) => (true, r, e.col, 0),
                None => (false, 0, 0, e.kind),
            };
            m.get(&key).copied().filter(|&mode| mode != 0)
        });
        e.interp = from_psv.unwrap_or(match (e.kind, e.comp) {
            (3, _) => 4,
            // Constant, as DXC declares it (the AMD compiler crashed on a
            // front face without a mode).
            (13, _) => 1,
            // Until a read says which mode (`lower`).
            (28, _) => 2,
            (0 | 6 | 7, 8 | 9) => 2,
            (0, _) => 1,
            _ => 0,
        });
    }
    // With a conservative depth output (SV_DepthLessEqual, GreaterEqual) DXIL
    // wants the position centroid (or per sample), as DXC declares it then.
    if pixel && outputs.iter().any(|e| matches!(e.kind, 18 | 19)) {
        for e in inputs.iter_mut().filter(|e| e.kind == 3) {
            if !matches!(e.interp, 5 | 7) {
                e.interp = 5;
            }
        }
    }
    // Per-primitive outputs are constant. The console never exports a
    // primitive id or cull flag a mesh shader writes (it culls with the
    // primitive export), so those rows are left out.
    let mut prims = sig(FourCC::PSG1, fp16_io)?;
    prims.retain(|e| !matches!(e.kind, 10 | 30));
    for e in &mut prims {
        e.interp = 1;
    }
    // A mesh group's id arrives multiplied by max(threads, vertices,
    // primitives) (the code divides by that); the thread count is in PSV0
    // from runtime info version 2 on.
    // shortcut: older containers fall back to the group's lane count, right
    // when the HLSL group fills its waves (the title's do).
    let mesh_stride = match &native.io {
        crate::native::StageIo::Ms(ms) => {
            let psv = c.part(FourCC::PSV0).map(|p| p.data);
            let threads = psv
                .filter(|d| crate::dxbc::u32_at(d, 0).is_ok_and(|n| n >= 48))
                .and_then(|d| crate::dxbc::u32_at(d, 4 + 36).ok());
            threads.map_or(ms.threads, |t| {
                t.max(ms.max_vertices).max(ms.max_primitives)
            })
        }
        _ => 0,
    };
    let parts = lower::Parts {
        native,
        p,
        st,
        io,
        res,
        inputs,
        outputs,
        prims,
        mesh_stride,
    };
    let l = shader::with_rt_temporal_cap(
        by_hash::rt_temporal_blend_cap(c),
        by_hash::rt_spatial_filter_bypass(c),
        || {
            lower::with_idle_lds_reads(by_hash::idle_lds_reads(c), || {
                lower::with_idle_raw_loads(by_hash::idle_raw_loads(c), || {
                    with_sound_legacy_muls(by_hash::sound_legacy_muls(c), || {
                        lower::lower_container(&parts, c.digest)
                    })
                })
            })
        },
    )?;
    let wave_size = l.wave_size;
    let static_samplers: Vec<StaticSampler> = l
        .samplers
        .iter()
        .enumerate()
        .map(|(n, &w)| StaticSampler::from_words_for(w, l.sampler_compares(n)))
        .collect();
    let global_sampler_regs = l.title_samplers;
    let shader = HostShader {
        stage: native.stage,
        dxil: l.dxil,
        user_data: l.user_data,
        static_samplers,
        global_sampler_regs,
        samplers: l.samplers,
        root_cbvs: l.root_cbvs,
        root_srvs: l.root_srvs,
        root_uavs: l.root_uavs,
        store_provenance: l.store_provenance,
        root_indexed_views: res.root_indexed_views.clone(),
        half_views: l.half_views,
        half_accesses: l.half_accesses,
        lds_meetings: l.lds_meetings,
        constant_reads: l.constant_reads,
        slot_views: l.slot_views,
        flat_tables: l.flat_tables,
        promo_cbvs: l.promo_cbvs,
    };
    Ok((
        Form {
            shader,
            loop_barriers: l.loop_barriers,
            split_lds_atomics: l.split_lds_atomics,
            stall_guard_off: ir::stall_guard_off(),
        },
        wave_size,
    ))
}

/// Per-element interpolation modes from a console container's `PSV0` part,
/// keyed by `(allocated, row, col, unallocated_kind)`.
fn psv_interps(
    d: &[u8],
    inputs: bool,
) -> Option<crate::det::HashMap<(bool, u32, u8, u8), u8>> {
    use crate::dxbc::u32_at;
    let info_sz = u32_at(d, 0).ok()? as usize;
    if info_sz < 36 || 4 + info_sz > d.len() {
        return None;
    }
    let in_el = usize::from(*d.get(4 + 28)?);
    let out_el = usize::from(*d.get(4 + 29)?);
    let mut pos = 4 + info_sz;
    let res_cnt = u32_at(d, pos).ok()? as usize;
    pos += 4;
    if res_cnt > 0 {
        let res_sz = u32_at(d, pos).ok()? as usize;
        pos = pos.checked_add(4)?.checked_add(res_cnt.checked_mul(res_sz)?)?;
    }
    let str_len = u32_at(d, pos).ok()? as usize;
    pos = pos.checked_add(4)?.checked_add(str_len)?;
    let idx_cnt = u32_at(d, pos).ok()? as usize;
    pos = pos.checked_add(4)?.checked_add(idx_cnt.checked_mul(4)?)?;
    if pos >= d.len() {
        return Some(crate::det::HashMap::default());
    }
    let el_sz = u32_at(d, pos).ok()? as usize;
    pos += 4;
    if el_sz < 14 {
        return None;
    }
    let (start, count) = if inputs { (0, in_el) } else { (in_el, out_el) };
    let end = start.checked_add(count)?;
    if pos.checked_add(end.checked_mul(el_sz)?)? > d.len() {
        return None;
    }
    let mut out = crate::det::HashMap::with_capacity_and_hasher(count, Default::default());
    for k in start..end {
        let e = &d[pos + k * el_sz..pos + (k + 1) * el_sz];
        let alloc = e[10] >> 6 & 1 != 0;
        let key = if alloc {
            (true, u32::from(e[9]), (e[10] >> 4) & 3, 0)
        } else {
            (false, 0, 0, e[11])
        };
        out.insert(key, e[13]);
    }
    Some(out)
}

std::thread_local! {
    static MESH_F16_INTRINSIC_SRAM_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static MESH_FP16_IO_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static LOAD_VECTORIZE_ALIGN_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W5_E2_LDS_PRELOAD_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static RAYQUERY_DEAD_LDS_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static INDIRECT_NOSPLIT_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn parse_opt_active_flag_opt(raw: &str, name: &str) -> Option<bool> {
    let mut out = None;
    for tok in raw.split(|c: char| c == ',' || c == ';' || c.is_ascii_whitespace()) {
        let tok = tok.trim();
        let Some((k, v)) = tok.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case(name) {
            let vl = v.trim().to_ascii_lowercase();
            if matches!(vl.as_str(), "0" | "off" | "false" | "no") {
                out = Some(false);
            } else if matches!(vl.as_str(), "1" | "on" | "true" | "yes") {
                out = Some(true);
            }
        }
    }
    out
}

pub(crate) fn parse_opt_active_flag_default(raw: &str, name: &str, default: bool) -> bool {
    parse_opt_active_flag_opt(raw, name).unwrap_or(default)
}

fn with_opt_override<R>(
    slot: &'static std::thread::LocalKey<std::cell::Cell<Option<bool>>>,
    on: bool,
    f: impl FnOnce() -> R,
) -> R {
    struct Guard(
        &'static std::thread::LocalKey<std::cell::Cell<Option<bool>>>,
        Option<bool>,
    );
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.with(|o| o.set(self.1));
        }
    }
    let prev = slot.with(|o| o.replace(Some(on)));
    let _guard = Guard(slot, prev);
    f()
}

/// Whether `W6-MESH-F16-INTRINSIC-SRAM` is enabled (Epoch 2 default ON when the
/// host GPU does not report missing native 16-bit shader ops; override via
/// `VCRR_OPT_ACTIVE=...W6-MESH-F16-INTRINSIC-SRAM=0...`). Replaces software
/// `f16_bits` pack loops with native SM 6.6 `fptrunc` (exact IEEE-754 RNE, plus
/// exact 1-ULP RTZ correction when `rtz`), eliminates redundant `f16 <-> f32`
/// pack/unpack round-trips, and enables native 16-bit inter-stage I/O (`ISG1`/
/// `OSG1`/`PSG1`) matching Pack C3 mesh and pixel replacements.
pub fn mesh_f16_intrinsic_sram_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    if let Some(v) = MESH_F16_INTRINSIC_SRAM_OVERRIDE.with(|o| o.get()) {
        return v;
    }
    if HOST_NATIVE_16BIT.load(std::sync::atomic::Ordering::Relaxed) == 2 {
        return false;
    }
    (*ENV_ENABLED.get_or_init(|| {
        parse_opt_active_flag_opt(
            &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
            "W6-MESH-F16-INTRINSIC-SRAM",
        )
    }))
    .unwrap_or_else(|| !host_is_amd())
}

/// Runs `f` with [`mesh_f16_intrinsic_sram_enabled`] temporarily set to `on` on this thread.
pub fn with_mesh_f16_intrinsic_sram<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&MESH_F16_INTRINSIC_SRAM_OVERRIDE, on, f)
}

/// Whether `W4-MESH-FP16-IO` is enabled (default OFF; opt-in via `VCRR_OPT_ACTIVE`):
/// native 16-bit inter-stage signature elements (`OSG1`, `PSG1`, `ISG1`) and direct
/// 16-bit attribute loads/stores without `W6-MESH-F16-INTRINSIC-SRAM` `fptrunc`.
pub fn mesh_fp16_io_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if let Some(v) = MESH_FP16_IO_OVERRIDE.with(|o| o.get()) {
        return v;
    }
    if HOST_NATIVE_16BIT.load(std::sync::atomic::Ordering::Relaxed) == 2 {
        return false;
    }
    *ENV_ENABLED.get_or_init(|| {
        parse_opt_active_flag_default(
            &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
            "W4-MESH-FP16-IO",
            false,
        )
    })
}

/// Temporarily overrides [`mesh_fp16_io_enabled`] on the current thread.
pub fn with_mesh_fp16_io<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&MESH_FP16_IO_OVERRIDE, on, f)
}

/// Whether `W4-LOAD-VECTORIZE-ALIGN` is enabled (Epoch 2 opt-in `=1`; default OFF
/// after Stage B2 caused `b1` replay failures with zero `b4` win).
pub fn load_vectorize_align_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    LOAD_VECTORIZE_ALIGN_OVERRIDE.with(|o| o.get()).unwrap_or_else(|| {
        *ENV_ENABLED.get_or_init(|| {
            parse_opt_active_flag_default(
                &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
                "W4-LOAD-VECTORIZE-ALIGN",
                false,
            )
        })
    })
}

pub fn with_load_vectorize_align<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&LOAD_VECTORIZE_ALIGN_OVERRIDE, on, f)
}

/// Whether `W5-E2-LDS-PRELOAD` is enabled (Epoch 2 opt-in `=1`; default OFF
/// after Stage B2 caused `b1` replay failures with zero `b4` win).
pub fn w5_e2_lds_preload_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    W5_E2_LDS_PRELOAD_OVERRIDE.with(|o| o.get()).unwrap_or_else(|| {
        *ENV_ENABLED.get_or_init(|| {
            parse_opt_active_flag_default(
                &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
                "W5-E2-LDS-PRELOAD",
                false,
            )
        })
    })
}

pub fn with_w5_e2_lds_preload<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W5_E2_LDS_PRELOAD_OVERRIDE, on, f)
}

/// Whether `W5-RAYQUERY-DEAD-LDS` is enabled (Epoch 2 opt-in `=1`; default OFF
/// after Stage B2 caused `b1` replay failures with zero `b4` win).
pub fn rayquery_dead_lds_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    RAYQUERY_DEAD_LDS_OVERRIDE.with(|o| o.get()).unwrap_or_else(|| {
        *ENV_ENABLED.get_or_init(|| {
            parse_opt_active_flag_default(
                &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
                "W5-RAYQUERY-DEAD-LDS",
                false,
            )
        })
    })
}

pub fn with_rayquery_dead_lds<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&RAYQUERY_DEAD_LDS_OVERRIDE, on, f)
}

/// Whether `W7-INDIRECT-NOSPLIT` is enabled (Epoch 2 default ON; `=0` disables).
pub fn indirect_nosplit_enabled() -> bool {
    static ENV_ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    INDIRECT_NOSPLIT_OVERRIDE.with(|o| o.get()).unwrap_or_else(|| {
        *ENV_ENABLED.get_or_init(|| {
            parse_opt_active_flag_default(
                &std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(),
                "W7-INDIRECT-NOSPLIT",
                true,
            )
        })
    })
}

pub fn with_indirect_nosplit<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&INDIRECT_NOSPLIT_OVERRIDE, on, f)
}

std::thread_local! {
    static E3_MESH_FOLD_DYN_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_FMAD_CONTRACT_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_LOAD_VEC_WIDE_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_NATIVE_F16_EXT_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_DEMAND_SINK_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_UNIFORM_VIEWID_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_GFX_ULDC_S3_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static E3_GFX_ULDC_PS_S2_CAP_OVR: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
    static W32_PRESSURE_HOIST_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static LEGACY_MUL_ZERO_SIGN_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W32_PRESSURE_V2_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static NV_UNIFORM_SIZE_VIEW_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static F16_SSA_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static FLM_FMAD_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W32_CBV_REMAT_OVR: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

fn parse_env_or_opt_flag_opt(env_var: &str, opt_name: &str) -> Option<bool> {
    if let Ok(v) = std::env::var(env_var) {
        let vl = v.trim().to_ascii_lowercase();
        if matches!(vl.as_str(), "0" | "off" | "false" | "no") {
            return Some(false);
        }
        if matches!(vl.as_str(), "1" | "on" | "true" | "yes") {
            return Some(true);
        }
    }
    parse_opt_active_flag_opt(&std::env::var("VCRR_OPT_ACTIVE").unwrap_or_default(), opt_name)
}

fn parse_env_or_opt_flag(env_var: &str, opt_name: &str, default: bool) -> bool {
    parse_env_or_opt_flag_opt(env_var, opt_name).unwrap_or(default)
}

/// Epoch-3 Lever #1: Dynamic-count uniform-prologue `mesh_fold` reconciliation with
/// `VCRR_MESH_EXACT=Live`, dynamic trip-count capping, and `UR*`-budgeted uniform hoisting.
pub fn e3_mesh_fold_dyn_enabled() -> bool {
    if let Some(v) = E3_MESH_FOLD_DYN_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_E3_MESH_FOLD_DYN", "E3-MESH-FOLD-DYN", true))
}

pub fn with_e3_mesh_fold_dyn<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_MESH_FOLD_DYN_OVR, on, f)
}

/// Epoch-3 Lever #2: Monotone exponent-interval lattice + Bitwuzla-verified `FMad` contraction.
pub fn e3_fmad_contract_enabled() -> bool {
    if let Some(v) = E3_FMAD_CONTRACT_OVR.with(|o| o.get()) {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| parse_env_or_opt_flag_opt("VCRR_E3_FMAD_CONTRACT", "E3-FMAD-CONTRACT")))
        .unwrap_or_else(|| !amd_strict_fp())
}

pub fn with_e3_fmad_contract<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_FMAD_CONTRACT_OVR, on, f)
}

/// Epoch-3 Lever #5: Direct `s_buffer_load` `Load2/4`, widened `shifted_raw` split (`<=4095`),
/// `i32` `load_vec`, uniform span 192, and `pass_guard_in_heap_shifts`.
pub fn e3_load_vec_wide_enabled() -> bool {
    if let Some(v) = E3_LOAD_VEC_WIDE_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_E3_LOAD_VEC_WIDE", "E3-LOAD-VEC-WIDE", false))
}

pub fn with_e3_load_vec_wide<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_LOAD_VEC_WIDE_OVR, on, f)
}

/// Epoch-3 Lever #3: Graphics-stage (`PS`/`MS`/`VS`) `space3` flat-table `ULDC`.
pub fn e3_gfx_uldc_s3_enabled() -> bool {
    if let Some(v) = E3_GFX_ULDC_S3_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_GFX_ULDC_S3", "E3-GFX-ULDC-S3", true))
}

pub fn with_e3_gfx_uldc_s3<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_GFX_ULDC_S3_OVR, on, f)
}

/// Epoch-3 Lever #3: Graphics `PS` `space2` promo-CBV cap (`0..=4`; default `0` unless set).
pub fn e3_gfx_uldc_ps_s2_cap() -> u8 {
    if let Some(v) = E3_GFX_ULDC_PS_S2_CAP_OVR.with(|o| o.get()) {
        return v;
    }
    static CAP: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| {
        std::env::var("VCRR_GFX_ULDC_PS_S2_CAP")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(0)
            .min(4)
    })
}

pub fn with_e3_gfx_uldc_ps_s2_cap<R>(cap: u8, f: impl FnOnce() -> R) -> R {
    let prev = E3_GFX_ULDC_PS_S2_CAP_OVR.with(|o| o.replace(Some(cap.min(4))));
    struct Reset(Option<u8>);
    impl Drop for Reset {
        fn drop(&mut self) {
            E3_GFX_ULDC_PS_S2_CAP_OVR.with(|o| o.set(self.0));
        }
    }
    let _g = Reset(prev);
    f()
}

/// Epoch-3 Lever #4: Expanded native SM 6.2 `half` / `f16x2` (`v_pk_fma_f16` + `retype_half_joins`).
pub fn e3_native_f16_ext_enabled() -> bool {
    if let Some(v) = E3_NATIVE_F16_EXT_OVR.with(|o| o.get()) {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| parse_env_or_opt_flag_opt("VCRR_E3_NATIVE_F16_EXT", "E3-NATIVE-F16-EXT")))
        .unwrap_or_else(|| !host_is_amd())
}

pub fn with_e3_native_f16_ext<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_NATIVE_F16_EXT_OVR, on, f)
}

/// Epoch-3 Lever #7: Pure load-only exit-path `DEMAND-SINK` + de-speculated `licm()`.
pub fn e3_demand_sink_enabled() -> bool {
    if let Some(v) = E3_DEMAND_SINK_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_E3_DEMAND_SINK", "E3-DEMAND-SINK", false))
}

pub fn with_e3_demand_sink<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_DEMAND_SINK_OVR, on, f)
}

/// Epoch-3 Lever #10: `UR*` uniformity expansion + `ReadLaneElimination` + exact `dx.viewIdState` + `u32_range`.
pub fn e3_uniform_viewid_enabled() -> bool {
    if let Some(v) = E3_UNIFORM_VIEWID_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_E3_UNIFORM_VIEWID", "E3-UNIFORM-VIEWID", false))
}

pub fn with_e3_uniform_viewid<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&E3_UNIFORM_VIEWID_OVR, on, f)
}

/// W32 M2 Lever 1: Pressure-budgeted LICM + orphan-offset-free D2 deschoist.
pub fn w32_pressure_hoist_enabled() -> bool {
    if let Some(v) = W32_PRESSURE_HOIST_OVR.with(|o| o.get()) {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| parse_env_or_opt_flag_opt("VCRR_W32_PRESSURE_HOIST", "W32-PRESSURE-HOIST")))
        .unwrap_or_else(|| !host_is_amd())
}

pub fn with_w32_pressure_hoist<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W32_PRESSURE_HOIST_OVR, on, f)
}

pub fn w32_pressure_v2_enabled() -> bool {
    if let Some(v) = W32_PRESSURE_V2_OVR.with(|o| o.get()) {
        return v;
    }
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    (*ENV.get_or_init(|| parse_env_or_opt_flag_opt("VCRR_W32_PRESSURE_V2", "W32-PRESSURE-V2")))
        .unwrap_or_else(|| !host_is_amd())
}

pub fn with_w32_pressure_v2<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W32_PRESSURE_V2_OVR, on, f)
}

pub fn nv_uniform_size_view_enabled() -> bool {
    if let Some(v) = NV_UNIFORM_SIZE_VIEW_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_NV_UNIFORM_SIZE_VIEW", "NV-UNIFORM-SIZE-VIEW", false))
}

pub fn with_nv_uniform_size_view<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&NV_UNIFORM_SIZE_VIEW_OVR, on, f)
}

pub fn f16_ssa_enabled() -> bool {
    if let Some(v) = F16_SSA_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_F16_SSA", "F16-SSA", false))
}

pub fn with_f16_ssa<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&F16_SSA_OVR, on, f)
}

pub fn flm_fmad_enabled() -> bool {
    if let Some(v) = FLM_FMAD_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_FLM_FMAD", "FLM-FMAD", false))
}

pub fn with_flm_fmad<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&FLM_FMAD_OVR, on, f)
}

/// Whether a legacy multiply keeps +0 for a zero factor of either sign: a plain product only
/// for two factors that are never zero, a compare for every factor that may be.
pub fn legacy_mul_zero_sign_enabled() -> bool {
    if let Some(v) = LEGACY_MUL_ZERO_SIGN_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_LEGACY_MUL_ZERO_SIGN", "LEGACY-MUL-ZERO-SIGN", false))
}

pub fn with_legacy_mul_zero_sign<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&LEGACY_MUL_ZERO_SIGN_OVR, on, f)
}

/// Runs `f` with legacy multiplies translated soundly when `on`: guards stripped only over
/// operands bounded away from overflow, and +0 kept for a zero factor of either sign.
pub fn with_sound_legacy_muls<R>(on: bool, f: impl FnOnce() -> R) -> R {
    if on {
        with_flm_fmad(true, || with_legacy_mul_zero_sign(true, f))
    } else {
        f()
    }
}

/// W32 M2 Lever 2: High-pressure (>=120r) constant-bank CBV & const-offset rematerialization.
pub fn w32_cbv_remat_enabled() -> bool {
    if let Some(v) = W32_CBV_REMAT_OVR.with(|o| o.get()) {
        return v;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_env_or_opt_flag("VCRR_W32_CBV_REMAT", "W32-CBV-REMAT", false))
}

pub fn with_w32_cbv_remat<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W32_CBV_REMAT_OVR, on, f)
}

/// The rows of an already-emitted host `ISG1`/`OSG1` part, preserving any
/// native 16-bit component types the producer/consumer stage declared.
pub(super) fn host_signature(part: &[u8]) -> Result<Vec<container::SigElement>, ShaderError> {
    signature_with(part, mesh_f16_intrinsic_sram_enabled() || mesh_fp16_io_enabled())
}

/// The rows of an `ISG1`/`OSG1` part.
fn signature_with(part: &[u8], native_16bit: bool) -> Result<Vec<container::SigElement>, ShaderError> {
    use crate::dxbc::u32_at;
    let count = u32_at(part, 0)? as usize;
    let base = u32_at(part, 4)? as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = base + 32 * i;
        let name_at = u32_at(part, at + 4)? as usize;
        let name = part
            .get(name_at..)
            .and_then(|s| s.split(|&b| b == 0).next())
            .ok_or(ShaderError::Malformed("signature name out of bounds"))?;
        let mask = *part
            .get(at + 24)
            .ok_or(ShaderError::Malformed("truncated"))?;
        if u32_at(part, at + 28)? != 0 {
            return Err(ShaderError::Unsupported {
                offset: 0,
                what: "a minimum-precision signature element",
            });
        }
        if u32_at(part, at)? != 0 {
            return Err(ShaderError::Unsupported {
                offset: 0,
                what: "a signature element of another stream",
            });
        }
        let kind = match u32_at(part, at + 12)? {
            0 => 0,
            1 => 3,
            2 => 6,
            3 => 7,
            4 => 4,
            5 => 5,
            6 => 1,
            7 => 10,
            8 => 2,
            9 => 13,
            10 => 12,
            64 => 16,
            65 => 17,
            66 => 14,
            67 => 19,
            68 => 18,
            69 => 20,
            70 => 15,
            23 => 28, // barycentrics
            25 => 30, // cull primitive
            _ => {
                return Err(ShaderError::Unsupported {
                    offset: 0,
                    what: "a system value in the signature",
                });
            }
        };
        // 16-bit elements are declared 32-bit; reading or writing one
        // converts (16-bit values travel packed on the console).
        let raw = u32_at(part, at + 16)?;
        let comp = match (kind, raw) {
            // DXIL declares the front face a uint (the validator insists).
            (13, _) => 5,
            (0, 4) if native_16bit => 3,
            (0, 5) if native_16bit => 2,
            (0, 6) if native_16bit => 8,
            (_, 1 | 4) => 5,
            (_, 2 | 5) => 4,
            (_, 3 | 6) => 9,
            (_, c) => {
                return Err(ShaderError::Unsupported {
                    offset: 0,
                    what: match c {
                        0 => "a signature element of unknown type",
                        _ => "a 64-bit signature element",
                    },
                });
            }
        };
        let register = u32_at(part, at + 20)?;
        out.push(container::SigElement {
            name: String::from_utf8_lossy(name).into_owned(),
            index: u32_at(part, at + 8)?,
            kind,
            comp,
            interp: 0,
            row: (register != u32::MAX).then_some(register),
            col: mask.trailing_zeros().min(3) as u8,
            cols: mask.count_ones().max(1) as u8,
            usage: 0,
            half: (4..=6).contains(&raw),
        });
    }
    Ok(out)
}


thread_local! {
    static W11_FLAT_TABLE_ULDC_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_PROMO_CBV_ULDC_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_ULDC_SKIP_MESH_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_ULDC_COMPUTE_ONLY_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_ULDC_NO_PROMO_GFX_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_ULDC_CS_S3_ONLY_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_ULDC_CS_S2_ONLY_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_PROMO_WINDOW_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static W11_CS_SINGLE_ROOT_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static CS_BANK0_OVERRIDE: std::cell::Cell<Option<CsBank0>> = const { std::cell::Cell::new(None) };
}

/// Scoped root and descriptor choices that can vary between translations in the
/// same process. An explicit false can override a stage default, so keep it
/// distinct from no override.
fn root_translation_overrides() -> [Option<bool>; 11] {
    let bank = CS_BANK0_OVERRIDE.get();
    [
        bank.map(CsBank0::s23),
        bank.map(CsBank0::single_root),
        W11_FLAT_TABLE_ULDC_OVERRIDE.get(),
        W11_PROMO_CBV_ULDC_OVERRIDE.get(),
        W11_ULDC_SKIP_MESH_OVERRIDE.get(),
        W11_ULDC_COMPUTE_ONLY_OVERRIDE.get(),
        W11_ULDC_NO_PROMO_GFX_OVERRIDE.get(),
        W11_ULDC_CS_S3_ONLY_OVERRIDE.get(),
        W11_ULDC_CS_S2_ONLY_OVERRIDE.get(),
        W11_PROMO_WINDOW_OVERRIDE.get(),
        W11_CS_SINGLE_ROOT_OVERRIDE.get(),
    ]
}

/// The compute-only `space3`/`space2` stack and the single compute root as bank 0 runs them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CsBank0 {
    s23: bool,
    single_root: bool,
}

impl CsBank0 {
    /// Bank 0 takes the single compute root only together with the rest of the stack.
    pub const fn resolve(single_bank: bool, single_root: bool) -> Self {
        Self { s23: single_bank, single_root: single_bank && single_root }
    }

    pub const fn s23(self) -> bool {
        self.s23
    }

    pub const fn single_root(self) -> bool {
        self.single_root
    }
}

static CS_BANK0: std::sync::OnceLock<CsBank0> = std::sync::OnceLock::new();

/// Settles what bank 0 runs, before the first translation; the first call stands.
pub fn set_cs_bank0(bank0: CsBank0) -> CsBank0 {
    *CS_BANK0.get_or_init(|| bank0)
}

/// What bank 0 runs ([`set_cs_bank0`]), nothing of it until that is settled.
pub fn cs_bank0() -> CsBank0 {
    CS_BANK0_OVERRIDE.get().or_else(|| CS_BANK0.get().copied()).unwrap_or_default()
}

/// Temporarily overrides [`cs_bank0`] on the current thread.
pub fn with_cs_bank0<R>(bank0: CsBank0, f: impl FnOnce() -> R) -> R {
    struct Guard(Option<CsBank0>);
    impl Drop for Guard {
        fn drop(&mut self) {
            CS_BANK0_OVERRIDE.set(self.0);
        }
    }
    let _guard = Guard(CS_BANK0_OVERRIDE.replace(Some(bank0)));
    f()
}

fn read_cs_s23_override(
    key: &'static std::thread::LocalKey<std::cell::Cell<Option<bool>>>,
    opt_name: &str,
) -> bool {
    if let Some(v) = key.get() {
        return v;
    }
    if let Some(v) = parse_opt_active_flag(opt_name) {
        return v;
    }
    cs_bank0().s23
}

fn parse_opt_active_flag(name: &str) -> Option<bool> {
    let raw = std::env::var("VCRR_OPT_ACTIVE").ok()?;
    let mut found = None;
    for entry in raw.split(|c: char| c == ',' || c == ';' || c.is_ascii_whitespace()) {
        let Some((k, v)) = entry.trim().split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case(name) {
            let vl = v.trim().to_ascii_lowercase();
            found = match vl.as_str() {
                "1" | "true" | "on" | "yes" => Some(true),
                "0" | "false" | "off" | "no" => Some(false),
                _ => found,
            };
        }
    }
    found
}

pub(crate) fn flat_table_uldc_override() -> Option<bool> {
    W11_FLAT_TABLE_ULDC_OVERRIDE.get()
}

pub fn flat_table_uldc_enabled() -> bool {
    read_cs_s23_override(&W11_FLAT_TABLE_ULDC_OVERRIDE, "W11-FLAT-TABLE-ULDC")
}
pub fn with_flat_table_uldc<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_FLAT_TABLE_ULDC_OVERRIDE, on, f)
}
pub(crate) fn promo_cbv_uldc_override() -> Option<bool> {
    W11_PROMO_CBV_ULDC_OVERRIDE.get()
}

pub fn promo_cbv_uldc_enabled() -> bool {
    read_cs_s23_override(&W11_PROMO_CBV_ULDC_OVERRIDE, "W11-PROMO-CBV-ULDC")
}
pub fn with_promo_cbv_uldc<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_PROMO_CBV_ULDC_OVERRIDE, on, f)
}
pub fn uldc_skip_mesh_enabled() -> bool {
    W11_ULDC_SKIP_MESH_OVERRIDE
        .get()
        .or_else(|| parse_opt_active_flag("W11-ULDC-SKIP-MESH"))
        .unwrap_or(false)
}
pub fn with_uldc_skip_mesh<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_ULDC_SKIP_MESH_OVERRIDE, on, f)
}
pub fn uldc_compute_only_enabled() -> bool {
    read_cs_s23_override(&W11_ULDC_COMPUTE_ONLY_OVERRIDE, "W11-ULDC-COMPUTE-ONLY")
}
pub fn with_uldc_compute_only<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_ULDC_COMPUTE_ONLY_OVERRIDE, on, f)
}
pub fn uldc_no_promo_gfx_enabled() -> bool {
    W11_ULDC_NO_PROMO_GFX_OVERRIDE
        .get()
        .or_else(|| parse_opt_active_flag("W11-ULDC-NO-PROMO-GFX"))
        .unwrap_or(false)
}
pub fn with_uldc_no_promo_gfx<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_ULDC_NO_PROMO_GFX_OVERRIDE, on, f)
}
pub fn uldc_cs_s3_only_enabled() -> bool {
    W11_ULDC_CS_S3_ONLY_OVERRIDE
        .get()
        .or_else(|| parse_opt_active_flag("W11-ULDC-COMPUTE-S3-ONLY"))
        .unwrap_or(false)
}
pub fn with_uldc_cs_s3_only<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_ULDC_CS_S3_ONLY_OVERRIDE, on, f)
}
pub fn uldc_cs_s2_only_enabled() -> bool {
    W11_ULDC_CS_S2_ONLY_OVERRIDE
        .get()
        .or_else(|| parse_opt_active_flag("W11-ULDC-COMPUTE-S2-ONLY"))
        .unwrap_or(false)
}
pub fn with_uldc_cs_s2_only<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_ULDC_CS_S2_ONLY_OVERRIDE, on, f)
}
pub fn promo_window_enabled() -> bool {
    read_cs_s23_override(&W11_PROMO_WINDOW_OVERRIDE, "W11-PROMO-WINDOW")
}
pub fn with_promo_window<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_PROMO_WINDOW_OVERRIDE, on, f)
}
/// Selects the dense title-sampler register ABI for graphics translations.
pub fn gfx_static_sampler_root_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| static_sampler_root_from(std::env::var("VCRR_GFX_STATIC_SAMPLER_ROOT").ok().as_deref()))
}

fn static_sampler_root_from(raw: Option<&str>) -> bool {
    !raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

pub fn cs_single_root_enabled() -> bool {
    W11_CS_SINGLE_ROOT_OVERRIDE
        .get()
        .or_else(|| parse_opt_active_flag("W11-CS-SINGLE-ROOT"))
        .unwrap_or_else(|| cs_bank0().single_root)
}
pub fn with_cs_single_root<R>(on: bool, f: impl FnOnce() -> R) -> R {
    with_opt_override(&W11_CS_SINGLE_ROOT_OVERRIDE, on, f)
}

#[cfg(test)]
mod static_sampler_root_tests {
    use super::static_sampler_root_from;

    #[test]
    fn static_sampler_root_is_on_unless_turned_off() {
        for on in [None, Some(""), Some("1"), Some("on"), Some("yes")] {
            assert!(static_sampler_root_from(on), "{on:?}");
        }
        for off in ["0", "off", "OFF", " false ", "No"] {
            assert!(!static_sampler_root_from(Some(off)), "{off:?}");
        }
    }

    #[test]
    fn amd_strict_fp_and_shader_pass_defaults_respect_host_vendor_and_arch() {
        use super::{
            amd_strict_fp, e3_fmad_contract_enabled, e3_native_f16_ext_enabled, flm3_enabled,
            mesh_f16_intrinsic_sram_enabled, rdna4_device, w14_mesh_workgroup_fold_enabled,
            w14_mesh_workgroup_fold_v2_enabled, w32_pressure_hoist_enabled,
            w32_pressure_v2_enabled,
        };
        assert!(rdna4_device(0x7550));
        assert!(rdna4_device(0x7590));
        assert!(!rdna4_device(0x73FF));

        assert!(super::lower::amd_strict_fp_for(None, true, false));
        assert!(!super::lower::amd_strict_fp_for(None, true, true));
        assert!(!super::lower::amd_strict_fp_for(None, false, false));
        assert!(!super::lower::amd_strict_fp_for(Some("1"), true, false));
        assert!(super::lower::amd_strict_fp_for(Some("0"), false, false));

        let check = |amd: bool, rdna4: bool, f: fn()| {
            crate::with_translation_setting(&super::lower::TEST_HOST_AMD, Some(amd), || {
                crate::with_translation_setting(&super::lower::TEST_HOST_RDNA4, Some(rdna4), f);
            });
        };

        // NVIDIA / non-AMD: all fast passes remain ON by default.
        check(false, false, || {
            assert!(!amd_strict_fp());
            assert!(flm3_enabled());
            assert!(e3_fmad_contract_enabled());
            assert!(mesh_f16_intrinsic_sram_enabled());
            assert!(e3_native_f16_ext_enabled());
            assert!(w14_mesh_workgroup_fold_enabled());
            assert!(w14_mesh_workgroup_fold_v2_enabled());
            assert!(w32_pressure_hoist_enabled());
            assert!(w32_pressure_v2_enabled());
        });

        // AMD RDNA 2/3: strict FP is ON; FLM3/FMad and NVIDIA wave32/FP16 passes default OFF.
        check(true, false, || {
            assert!(amd_strict_fp());
            assert!(!flm3_enabled());
            assert!(!e3_fmad_contract_enabled());
            assert!(!mesh_f16_intrinsic_sram_enabled());
            assert!(!e3_native_f16_ext_enabled());
            assert!(!w14_mesh_workgroup_fold_enabled());
            assert!(!w14_mesh_workgroup_fold_v2_enabled());
            assert!(!w32_pressure_hoist_enabled());
            assert!(!w32_pressure_v2_enabled());
        });

        // AMD RDNA 4: strict FP is OFF (FLM3/FMad ON), while NVIDIA wave32/FP16 passes stay OFF.
        check(true, true, || {
            assert!(!amd_strict_fp());
            assert!(flm3_enabled());
            assert!(e3_fmad_contract_enabled());
            assert!(!mesh_f16_intrinsic_sram_enabled());
            assert!(!e3_native_f16_ext_enabled());
            assert!(!w14_mesh_workgroup_fold_enabled());
            assert!(!w14_mesh_workgroup_fold_v2_enabled());
            assert!(!w32_pressure_hoist_enabled());
            assert!(!w32_pressure_v2_enabled());
        });
    }
}

// These experiments only apply to native NVIDIA wave32 translations. The host
// checks stay outside OnceLock because a process can translate for both widths.
macro_rules! w4_switch {
    ($name:ident, $key:literal) => {
        pub(crate) fn $name() -> bool {
            static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            host_nvidia() && host_uses_wave32() && *ON.get_or_init(|| {
                std::env::var($key).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
            })
        }
    };
}
w4_switch!(w4_byte_loop, "VCRR_W4_BYTE_LOOP");
w4_switch!(w4_early_counts, "VCRR_W4_EARLY_COUNTS");
w4_switch!(mesh_guard_merge, "VCRR_MESH_GUARD_MERGE");
w4_switch!(w4_table_span, "VCRR_W4_TABLE_SPAN");
w4_switch!(w4_cliff_requested, "VCRR_W4_CLIFF");

static HOST_BLACKWELL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An unknown adapter must not opt into architecture-specific scheduling.
pub fn set_host_blackwell(available: bool) {
    HOST_BLACKWELL.store(available, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn w4_cliff() -> bool {
    w4_cliff_requested() && HOST_BLACKWELL.load(std::sync::atomic::Ordering::Relaxed)
        && !w32_cbv_remat_enabled()
        && !std::env::var("VCRR_E3_DEMAND_SINK").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"))
}

#[cfg(test)]
mod dense_user_data_tests {
    use super::*;

    fn pixel_reading(places: &[(u32, u32)]) -> HostShader {
        HostShader {
            stage: HwStage::Ps,
            dxil: Vec::new(),
            user_data: places
                .iter()
                .enumerate()
                .map(|(n, &(index, sparse))| UserData { index, slot: n as u8, root: RootType::Table, dword: 0, sparse })
                .collect(),
            samplers: Vec::new(),
            static_samplers: Vec::new(),
            global_sampler_regs: false,
            root_cbvs: Vec::new(),
            root_srvs: Vec::new(),
            root_uavs: Vec::new(),
            store_provenance: Default::default(),
            root_indexed_views: Vec::new(),
            half_views: Vec::new(),
            half_accesses: 0,
            lds_meetings: [0; 2],
            constant_reads: Vec::new(),
            slot_views: Vec::new(),
            flat_tables: Vec::new(),
            promo_cbvs: Vec::new(),
        }
    }

    #[test]
    fn sparse_user_data_restores_every_uncompacted_place() {
        let mut shader = pixel_reading(&[(0, 17), (1, 9), (2, 12)]);
        assert_eq!(shader.user_data_dwords(), 4);
        let slots_by_sparse: Vec<(u32, u8)> = {
            let mut v: Vec<_> = shader.user_data.iter().map(|u| (u.sparse, u.slot)).collect();
            v.sort_unstable();
            v
        };
        shader.sparse_user_data();
        assert_eq!(shader.user_data.iter().map(|u| (u.index, u.slot)).collect::<Vec<_>>(), slots_by_sparse);
        assert!(shader.user_data.iter().all(|u| u.index == u.sparse));
        assert_eq!(shader.user_data_dwords(), 20);
    }

    #[test]
    fn dense_user_data_is_on_unless_switched_off() {
        let read = |v: &str| dense_user_data_in(Some(std::ffi::OsStr::new(v)));
        assert!(dense_user_data_in(None));
        for on in ["1", "", "on", "true", "yes", " 1 "] {
            assert!(read(on), "{on:?}");
        }
        for off in ["0", "false", "OFF", "no", " 0 "] {
            assert!(!read(off), "{off:?}");
        }
    }

    #[test]
    fn sparse_user_data_keeps_an_uncompacted_layout_unchanged() {
        let mut shader = pixel_reading(&[(9, 9), (12, 12), (17, 17)]);
        let before = shader.clone();
        shader.sparse_user_data();
        assert_eq!(shader, before);
    }
}

#[cfg(test)]
mod w4_tests {
    #[test]
    fn w4_switches_require_nvidia_and_a_wave32_translation() {
        // Tested in a separate process so neither the adapter nor the
        // OnceLock environment can leak into another translation test.
        if std::env::var_os("VCRR_W4_TEST_CHILD").is_some() {
            use super::*;
            set_host_max_wave(32);
            set_host_nvidia(true);
            assert!(!w4_cliff());
            set_host_blackwell(true);
            for (nvidia, wave, live) in [(true, 32, true), (false, 32, false), (true, 64, false)] {
                set_host_max_wave(wave);
                set_host_nvidia(nvidia);
                assert_eq!([w4_cliff(), w4_byte_loop(), w4_table_span(),
                    w4_early_counts()], [live; 4]);
            }
            return;
        }
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        for var in crate::SWITCHES.iter().filter(|key| key.starts_with("VCRR_W4_")) {
            cmd.env(var, "1");
        }
        let status = cmd.env("VCRR_W4_TEST_CHILD", "1").env("VCRR_W32_CBV_REMAT", "0")
            .env("VCRR_E3_DEMAND_SINK", "1")
            .arg("w4_switches_require_nvidia_and_a_wave32_translation").status().unwrap();
        assert!(status.success());
    }
}

#[cfg(test)]
mod no_live_quads_tests {
    use super::{DEFAULT_NO_LIVE_QUADS, NoLiveQuads, parse_no_live_quads};

    const A: u64 = 0x43fc_2af1_f709_20f1;
    const B: u64 = 0xc10e_7d95_d826_6d2a;

    #[test]
    fn default_list_is_sorted_and_amd_only() {
        assert!(
            DEFAULT_NO_LIVE_QUADS.windows(2).all(|w| w[0] < w[1]),
            "DEFAULT_NO_LIVE_QUADS must stay sorted for binary_search"
        );
        for val in [None, Some(""), Some("default"), Some(" DEFAULT ")] {
            let parsed = parse_no_live_quads(val);
            assert_eq!(parsed, NoLiveQuads::ByHost, "{val:?}");
            for h in DEFAULT_NO_LIVE_QUADS {
                assert!(parsed.takes(true, h), "AMD must take default hash {h:016x}");
                assert!(!parsed.takes(false, h), "NVIDIA must not take default hash {h:016x}");
            }
            assert!(!parsed.takes(true, 0x1111_2222_3333_4444));
            assert!(parsed.key(false).is_none());
            assert_eq!(
                parsed.key(true).as_deref(),
                Some("35dff73759428365,43fc2af1f70920f1,59b1ba494f18c894,b37565055f2f7d3b,c10e7d95d8266d2a")
            );
        }
    }

    #[test]
    fn off_all_named_and_invalid_parse_correctly() {
        for off in ["0", "off", "none", " OFF "] {
            let p = parse_no_live_quads(Some(off));
            assert_eq!(p, NoLiveQuads::None);
            assert!(!p.takes(true, A) && !p.takes(false, A));
            assert!(p.key(true).is_none());
        }
        for all in ["1", "on", "all", "ALL"] {
            let p = parse_no_live_quads(Some(all));
            assert_eq!(p, NoLiveQuads::All);
            assert!(p.takes(true, A) && p.takes(false, 0xdead_beef_cafe_babe));
            assert_eq!(p.key(false).as_deref(), Some("all"));
        }
        let named = parse_no_live_quads(Some(" C10E7D95D8266D2A , 0x43fc2af1f70920f1, c10e7d95d8266d2a,"));
        assert_eq!(named, NoLiveQuads::Named(vec![A, B]));
        for amd in [false, true] {
            assert!(named.takes(amd, A) && named.takes(amd, B));
            assert!(!named.takes(amd, A + 1));
        }
        for bad in ["yes", "c10e7d95", "c10e7d95d8266d2a,xyz", ","] {
            assert_eq!(parse_no_live_quads(Some(bad)), NoLiveQuads::ByHost, "{bad:?}");
        }
    }
}
