//! The pipelines the game creates. What it describes one with is there only for the call, so it is written down then ([`of_stream`], [`of_compute`]),
//! and read again when the game draws with it ([`pipeline`], [`super::programs`]). Lists of all it was ever seen to create ([`pipelines`]) are for
//! the step that compiles them before play ([`super::ahead`]), and for tests.
//!
//! The file, all numbers little endian: `VICPSOS1`, then each pipeline behind its length (u32): the number of its programs (u8), for each
//! the stage (u8, [`STAGES`]) and the hash (u64); one byte that says how the engine passed it; then the parts of its description, each a
//! type (u32, the numbers of a pipeline state stream of D3D12), a length (u32) and its bytes as the engine passed them, without the
//! type in front and with the padding behind. Only the vertex layout is written out, because the engine's has pointers: the number of
//! elements (u32), for each the name behind its length and six words.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::desc::{Graphics, Input, Pipeline, Stage};

/// The list of this PC (another one: `VCRR_TEST_LIST=<file>`).
#[cfg(test)]
pub(crate) fn real() -> std::path::PathBuf {
    std::env::var_os("VCRR_TEST_LIST").map_or_else(|| r"WORK\VCRR\cache-native\pipelines\created-pipelines.bin".into(), Into::into)
}

pub(super) const TAG: &[u8; 8] = b"VICPSOS1";
/// Compressed list of pipelines: `VICPSOZ1` + raw length (u64 LE) + CRC32 (u32 LE) + raw deflate payload.
const ZTAG: &[u8; 8] = b"VICPSOZ1";
const ZMAX: usize = 512 << 20;
/// The stages by their number in the file. The engine has no pipeline with one of the four between.
const STAGES: [&str; 8] = ["vertex", "pixel", "domain", "hull", "geometry", "compute", "amplification", "mesh"];
const COMPUTE: u8 = 5;

/// The program a stage's number and the pack's name for it.
pub(super) fn stage(number: u8) -> Option<Stage> {
    Some(match *STAGES.get(usize::from(number))? {
        "vertex" => Stage::Vertex,
        "pixel" => Stage::Pixel,
        "compute" => Stage::Compute,
        "mesh" => Stage::Mesh,
        _ => return None,
    })
}

/// Is shown each program of a pipeline that is written down: its stage's number, its hash and its code as the engine has it.
pub(super) type See<'a> = &'a mut dyn FnMut(u8, u64, &[u8]);

/// What a program is called: a sum of all its bytes as the engine has them.
pub(super) fn hash(code: &[u8]) -> u64 {
    u64::from_be_bytes(*blake3::hash(code).as_bytes().first_chunk().expect("thirty-two are more"))
}

/// Writes down the program that `at` names by its address and length, if there is one.
///
/// # Safety
/// `at` can be read for 16 bytes, and what they name as well.
unsafe fn program(words: &mut Vec<u8>, stage: u8, at: *const u8, see: See<'_>) {
    // SAFETY: the caller's.
    let code = unsafe {
        let [address, bytes] = at.cast::<[usize; 2]>().read_unaligned();
        if address == 0 || bytes == 0 {
            return;
        }
        std::slice::from_raw_parts(address as *const u8, bytes)
    };
    let hash = hash(code);
    see(stage, hash, code);
    words[0] += 1;
    words.push(stage);
    words.extend(hash.to_le_bytes());
}

/// `D3D12_COMPUTE_PIPELINE_STATE_DESC`, written down.
///
/// # Safety
/// `desc` is one, and what it names can be read.
pub(super) unsafe fn of_compute(desc: *const u8, see: See<'_>) -> Vec<u8> {
    let mut words = vec![0];
    // SAFETY: the caller's; the program stands behind the root signature.
    unsafe { program(&mut words, COMPUTE, desc.add(8), see) };
    words.push(0);
    words
}

/// The length of a part of a stream with its type, and the number of the stage if it is a program. (Two stages have other numbers than on the PC.
/// Parts of the console's own do not come.)
fn part_of(kind: u32) -> Option<(usize, Option<u8>)> {
    let stage = |number| Some((24, Some(number)));
    match kind {
        1 => stage(0),
        2 => stage(1),
        3 => stage(2),
        4 => stage(3),
        5 => stage(4),
        6 => stage(COMPUTE),
        23 => stage(6),
        24 => stage(7),
        9 | 13 | 14 | 16 | 18 | 20 => Some((8, None)),
        0 | 17 => Some((16, None)),
        12 | 19 => Some((24, None)),
        22 => Some((32, None)),
        7 | 15 => Some((40, None)),
        10 => Some((48, None)),
        11 => Some((56, None)),
        21 => Some((64, None)),
        8 => Some((336, None)),
        _ => None,
    }
}

/// A pipeline that is described part by part, `bytes` of them from `stream` on, written down: its programs and what its fixed functions do.
///
/// # Safety
/// They can be read, and what they name as well.
pub(super) unsafe fn of_stream(stream: *const u8, bytes: usize, see: See<'_>) -> Vec<u8> {
    const VERTICES: u32 = D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_INPUT_LAYOUT.0 as u32;
    const TWO_SIDED: u32 = D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_DEPTH_STENCIL1.0 as u32;
    let (mut words, mut state) = (vec![0], Vec::new());
    let mut at = 0;
    while at + 8 <= bytes {
        // SAFETY: the caller's: whole parts, one behind the other.
        unsafe {
            let part = stream.add(at);
            let kind = part.cast::<u32>().read_unaligned();
            let Some((size, stage)) = part_of(kind).filter(|p| at + p.0 <= bytes) else {
                static SAID: std::sync::Once = std::sync::Once::new();
                SAID.call_once(|| tracing::warn!("PC renderer: a pipeline is described with a part of type {kind}, from which on nobody can read it (said once)"));
                break;
            };
            at += size;
            if let Some(stage) = stage {
                program(&mut words, stage, part.add(8), see);
                continue;
            }
            let mut data = Vec::new();
            match kind {
                VERTICES => {
                    let layout = part.add(8).cast::<D3D12_INPUT_LAYOUT_DESC>().read_unaligned();
                    if layout.pInputElementDescs.is_null() {
                        continue;
                    }
                    data.extend(layout.NumElements.to_le_bytes());
                    for e in std::slice::from_raw_parts(layout.pInputElementDescs, layout.NumElements as usize) {
                        let name = e.SemanticName.as_bytes();
                        data.extend((name.len() as u32).to_le_bytes());
                        data.extend(name);
                        let fields = [e.SemanticIndex, e.Format.0 as u32, e.InputSlot, e.AlignedByteOffset, e.InputSlotClass.0 as u32, e.InstanceDataStepRate];
                        fields.iter().for_each(|f| data.extend(f.to_le_bytes()));
                    }
                }
                8..=17 | TWO_SIDED => data.extend(std::slice::from_raw_parts(part.add(4), size - 4)),
                // (The root signature, which is ours, and what has no bearing on what is drawn.)
                _ => continue,
            }
            state.extend(kind.to_le_bytes());
            state.extend((data.len() as u32).to_le_bytes());
            state.extend(data);
        }
    }
    words.push(1);
    words.extend(state);
    words
}

/// D3D12's state where the engine says nothing: what a part left out of a stream stands for.
pub(crate) fn plain() -> Graphics {
    let target = D3D12_RENDER_TARGET_BLEND_DESC {
        SrcBlend: D3D12_BLEND_ONE,
        DestBlend: D3D12_BLEND_ZERO,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ONE,
        DestBlendAlpha: D3D12_BLEND_ZERO,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        LogicOp: D3D12_LOGIC_OP_NOOP,
        RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
        ..Default::default()
    };
    let keep = D3D12_DEPTH_STENCILOP_DESC { StencilFailOp: D3D12_STENCIL_OP_KEEP, StencilDepthFailOp: D3D12_STENCIL_OP_KEEP, StencilPassOp: D3D12_STENCIL_OP_KEEP, StencilFunc: D3D12_COMPARISON_FUNC_ALWAYS };
    Graphics {
        blend: D3D12_BLEND_DESC { RenderTarget: [target; 8], ..Default::default() },
        sample_mask: u32::MAX,
        rasterizer: D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_BACK, DepthClipEnable: true.into(), ..Default::default() },
        depth: D3D12_DEPTH_STENCIL_DESC1 {
            DepthEnable: true.into(),
            DepthWriteMask: D3D12_DEPTH_WRITE_MASK_ALL,
            DepthFunc: D3D12_COMPARISON_FUNC_LESS,
            StencilReadMask: 0xff,
            StencilWriteMask: 0xff,
            FrontFace: keep,
            BackFace: keep,
            ..Default::default()
        },
        inputs: Vec::new(),
        strip_cut: D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_DISABLED,
        topology: D3D12_PRIMITIVE_TOPOLOGY_TYPE_UNDEFINED.0,
        targets: D3D12_RT_FORMAT_ARRAY::default(),
        depth_format: DXGI_FORMAT_UNKNOWN,
        samples: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
    }
}

/// Every pipeline of the list at `path`. Supports both plain (`VICPSOS1`) and deflate-compressed (`VICPSOZ1`) catalogs.
/// (The last one of a plain list may have been cut short by the end of the run that wrote it: then it is left out.)
pub(crate) fn pipelines(path: &Path) -> Result<Vec<Pipeline>, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(rest) = data.strip_prefix(ZTAG) {
        let raw = decompress_catalog(rest).map_err(|e| format!("{}: {e}", path.display()))?;
        return list(&raw).map(|l| l.0);
    }
    list(&data).map(|l| l.0)
}

fn decompress_catalog(rest: &[u8]) -> Result<Vec<u8>, String> {
    let (head, packed) = rest.split_at_checked(12).ok_or("compressed pipeline catalog ends too early")?;
    let raw_len = u64::from_le_bytes(head[..8].try_into().expect("eight bytes")) as usize;
    let want_crc = u32::from_le_bytes(head[8..12].try_into().expect("four bytes"));
    if raw_len == 0 || raw_len > ZMAX {
        return Err(format!("compressed pipeline catalog length {raw_len} is out of range"));
    }
    let mut out = vec![0u8; raw_len];
    let (got, rc) = zlib_rs::decompress_slice(&mut out, packed, zlib_rs::InflateConfig { window_bits: -15 });
    if rc != zlib_rs::ReturnCode::Ok || got.len() != raw_len {
        return Err(format!("compressed pipeline catalog failed to decompress ({rc:?}, {} of {raw_len} bytes)", got.len()));
    }
    let got_crc = zlib_rs::crc32::crc32(0, &out);
    if got_crc != want_crc {
        return Err(format!("compressed pipeline catalog CRC mismatch (got {got_crc:#010x}, expected {want_crc:#010x})"));
    }
    Ok(out)
}

/// What the engine created on VCRR's own drives and the list beside the pack does not have: mostly programs that list knows, with another state
/// (depth test, blending, targets), which the engine creates in the middle of play and draws with at once. Each takes the driver 80 to 500 ms there. In
/// the form of the list. (Written by the test `what_was_created_is_written_down_for_others`.)
pub(super) const MET: &[u8] = include_bytes!("../met.bin");

pub(super) fn met() -> &'static [Pipeline] {
    static ALL: OnceLock<Vec<Pipeline>> = OnceLock::new();
    ALL.get_or_init(|| match list(MET) {
        Ok((all, _)) => all,
        Err(why) => {
            tracing::warn!(why, "PC renderer: the pipelines met on other drives");
            Vec::new()
        }
    })
}

/// One startup snapshot for pc-met and pc-ahead. The writer still checks and repairs its own growing file separately.
pub(super) struct List {
    pub path: PathBuf,
    read: OnceLock<Result<Vec<Pipeline>, String>>,
}

impl List {
    pub(super) fn new(path: PathBuf) -> Self {
        Self { path, read: OnceLock::new() }
    }

    pub(super) fn get(&self) -> Result<&[Pipeline], String> {
        self.read.get_or_init(|| pipelines(&self.path)).as_deref().map_err(Clone::clone)
    }
}

/// The pipelines of a list, and how many of its bytes are whole.
pub(super) fn list(data: &[u8]) -> Result<(Vec<Pipeline>, usize), String> {
    let mut r = Reader(data.strip_prefix(TAG).ok_or("not a list of pipelines")?);
    let (mut out, mut whole) = (Vec::new(), TAG.len());
    while !r.0.is_empty() {
        let Ok(record) = r.word().and_then(|len| r.take(len as usize)) else { break };
        out.push(pipeline(record).map_err(|e| format!("pipeline {}: {e}", out.len()))?);
        whole += 4 + record.len();
    }
    Ok((out, whole))
}

/// The pipeline one of the list's records describes (what stands behind its length).
pub(crate) fn pipeline(record: &[u8]) -> Result<Pipeline, String> {
    let mut r = Reader(record);
    let mut p = Pipeline { compute: None, mesh: None, vertex: None, pixel: None, graphics: None, form: 0 };
    for _ in 0..r.take(1)?[0] {
        let stage = usize::from(r.take(1)?[0]);
        let hash = u64::from_le_bytes(r.take(8)?.try_into().expect("eight bytes"));
        let place = match STAGES.get(stage) {
            Some(&"vertex") => &mut p.vertex,
            Some(&"pixel") => &mut p.pixel,
            Some(&"compute") => &mut p.compute,
            Some(&"mesh") => &mut p.mesh,
            other => return Err(format!("a program of stage {stage} ({other:?})")),
        };
        if place.replace(hash).is_some() {
            return Err(format!("two programs of stage {stage}"));
        }
    }
    let _passed_as = r.take(1)?;
    let mut g = plain();
    while !r.0.is_empty() {
        let (kind, len) = (r.word()? as i32, r.word()? as usize);
        let part = r.take(len)?;
        match D3D12_PIPELINE_STATE_SUBOBJECT_TYPE(kind) {
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_BLEND => g.blend = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_SAMPLE_MASK => g.sample_mask = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_RASTERIZER => g.rasterizer = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_DEPTH_STENCIL => {
                let d: D3D12_DEPTH_STENCIL_DESC = value(part)?;
                g.depth = D3D12_DEPTH_STENCIL_DESC1 {
                    DepthEnable: d.DepthEnable,
                    DepthWriteMask: d.DepthWriteMask,
                    DepthFunc: d.DepthFunc,
                    StencilEnable: d.StencilEnable,
                    StencilReadMask: d.StencilReadMask,
                    StencilWriteMask: d.StencilWriteMask,
                    FrontFace: d.FrontFace,
                    BackFace: d.BackFace,
                    DepthBoundsTestEnable: false.into(),
                };
            }
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_DEPTH_STENCIL1 => g.depth = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_INPUT_LAYOUT => g.inputs = inputs(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_IB_STRIP_CUT_VALUE => g.strip_cut = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_PRIMITIVE_TOPOLOGY => g.topology = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_RENDER_TARGET_FORMATS => g.targets = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_DEPTH_STENCIL_FORMAT => g.depth_format = value(part)?,
            D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_SAMPLE_DESC => g.samples = value(part)?,
            other => return Err(format!("a part of type {}", other.0)),
        }
    }
    p.graphics = p.compute.is_none().then_some(g);
    Ok(p)
}

fn inputs(part: &[u8]) -> Result<Vec<Input>, String> {
    let mut r = Reader(part);
    let n = r.word()?;
    (0..n)
        .map(|_| {
            let len = r.word()? as usize;
            let mut name = r.take(len)?.to_vec();
            name.retain(|&c| c != 0);
            name.push(0);
            Ok(Input { name, index: r.word()?, format: DXGI_FORMAT(r.word()? as i32), slot: r.word()?, offset: r.word()?, per_instance: r.word()? != 0, step: r.word()? })
        })
        .collect()
}

/// One of D3D12's plain descriptions from its bytes.
///
/// (Only called for descriptions of whole numbers, for which every byte pattern is a value.)
fn value<T: Copy>(part: &[u8]) -> Result<T, String> {
    if part.len() < size_of::<T>() || part.len() > size_of::<T>().next_multiple_of(8) + 4 {
        return Err(format!("{} bytes for a part of {}", part.len(), size_of::<T>()));
    }
    // SAFETY: enough bytes; whole numbers (and floats) all the way down.
    Ok(unsafe { part.as_ptr().cast::<T>().read_unaligned() })
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("it ends too early")?;
        self.0 = rest;
        Ok(head)
    }

    fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }
}

#[test]
fn a_list_cut_short_is_read_as_far_as_it_is_whole() {
    let mut file = TAG.to_vec();
    for hash in [7u64, 8] {
        let mut record = vec![1, 5];
        record.extend(hash.to_le_bytes());
        record.push(0);
        file.extend((record.len() as u32).to_le_bytes());
        file.extend(record);
    }
    let folder = super::compiled::tests::folder("list");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("list.bin");
    for (cut, whole) in [(0, vec![7, 8]), (1, vec![7]), (11, vec![7]), (14, vec![7]), (15, vec![7]), (30, vec![])] {
        std::fs::write(&path, &file[..file.len() - cut]).unwrap();
        let read: Vec<u64> = pipelines(&path).unwrap().iter().filter_map(|p| p.compute).collect();
        assert_eq!(read, whole, "{cut} bytes short");
    }
    std::fs::write(&path, b"something else").unwrap();
    assert!(pipelines(&path).is_err());
}

#[test]
fn a_compressed_list_round_trips() {
    let mut raw = TAG.to_vec();
    for hash in [0x1111u64, 0x2222u64] {
        let mut record = vec![1, 5];
        record.extend(hash.to_le_bytes());
        record.push(0);
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    let mut buf = vec![0u8; zlib_rs::compress_bound(raw.len())];
    let config = zlib_rs::DeflateConfig { window_bits: -15, ..zlib_rs::DeflateConfig::new(6) };
    let (packed, rc) = zlib_rs::compress_slice(&mut buf, &raw, config);
    assert_eq!(rc, zlib_rs::ReturnCode::Ok);
    let mut file = ZTAG.to_vec();
    file.extend((raw.len() as u64).to_le_bytes());
    file.extend(zlib_rs::crc32::crc32(0, &raw).to_le_bytes());
    file.extend_from_slice(packed);
    let folder = super::compiled::tests::folder("list-z");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("render.pipelines.zlib");
    std::fs::write(&path, &file).unwrap();
    let read: Vec<u64> = pipelines(&path).unwrap().iter().filter_map(|p| p.compute).collect();
    assert_eq!(read, vec![0x1111, 0x2222]);
    // Corrupt one byte -> CRC mismatch must fail cleanly.
    file[12] ^= 0xff;
    std::fs::write(&path, &file).unwrap();
    assert!(pipelines(&path).is_err());
}

#[test]
fn a_listed_pipeline_is_read_as_the_engine_described_it() {
    let part = |out: &mut Vec<u8>, kind: i32, bytes: &[u8]| {
        out.extend(kind.to_le_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    };
    let words = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let mut record = vec![2, 0];
    record.extend(0x1234u64.to_le_bytes());
    record.push(1);
    record.extend(0x99u64.to_le_bytes());
    record.push(1);
    part(&mut record, 14, &words(&[19]));
    part(&mut record, 15, &words(&[28, 24, 0, 0, 0, 0, 0, 0, 2]));
    part(&mut record, 21, &words(&[1, 0, 7, 0, 0xffff, 1, 1, 1, 8, 1, 1, 1, 8, 1, 0]));
    let mut layout = words(&[1, 9]);
    layout.extend(b"TEXCOORD\0");
    layout.extend(words(&[3, 16, 2, 12, 0, 0]));
    part(&mut record, 12, &layout);
    let p = pipeline(&record).unwrap();
    let g = p.graphics.as_ref().unwrap();
    assert_eq!((p.vertex, p.pixel, p.mesh, p.compute), (Some(0x1234), Some(0x99), None, None));
    assert_eq!((g.topology, g.targets.NumRenderTargets, g.targets.RTFormats[1]), (super::desc::TOPOLOGY_RECTANGLES, 2, DXGI_FORMAT_R10G10B10A2_UNORM));
    assert_eq!((g.depth.DepthFunc, g.depth.DepthBoundsTestEnable.as_bool(), g.depth.StencilReadMask), (D3D12_COMPARISON_FUNC_GREATER_EQUAL, true, 0xff));
    assert_eq!(g.inputs, [Input { name: b"TEXCOORD\0".to_vec(), index: 3, format: DXGI_FORMAT_R32G32_FLOAT, slot: 2, offset: 12, per_instance: false, step: 0 }]);
    for n in 0..record.len() {
        // (Cut between two parts it is a shorter description; cut anywhere else it is refused. Never a panic.)
        let _ = pipeline(&record[..n]);
    }
    part(&mut record, 77, &[]);
    assert!(pipeline(&record).err().unwrap().contains("type 77"));
}

/// Whether two lists come to the same pipelines for the renderer, by the names under which it keeps what the driver made of them: `VCRR_TEST_LISTS=<all>;<some>`,
/// where the first has to have every pipeline of the second.
#[test]
#[ignore = "needs two lists"]
fn one_list_has_all_of_another() {
    let lists = std::env::var("VCRR_TEST_LISTS").expect("VCRR_TEST_LISTS");
    let (all, some) = lists.split_once(';').expect("two files");
    let names = |path: &str| pipelines(Path::new(path)).unwrap().iter().map(|p| super::ahead::name_of(p, false)).collect::<std::collections::HashSet<_>>();
    let (all, some) = (names(all), names(some));
    let without = some.difference(&all).count();
    println!("{} and {}: {without} of the second are not in the first", all.len(), some.len());
    assert_eq!(without, 0);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::ahead::name_of;
    use super::super::pack::Pack;
    use super::*;

    #[test]
    fn what_other_drives_met_is_whole_and_there_once() {
        let (all, whole) = list(MET).unwrap();
        assert_eq!(whole, MET.len());
        let names: HashSet<_> = all.iter().map(|p| name_of(p, false)).collect();
        assert_eq!((names.len(), met().len()), (all.len(), all.len()));
        assert!(all.len() > 80 && all.iter().all(|p| p.form == 0));
    }

    /// `VCRR_TEST_KEPT`: folders of runs with `;` between, `VCRR_TEST_PACK`: the pack with its list. What they created, the list does not have and the
    /// pack has the programs of goes into the file, with what stands there already.
    #[test]
    #[ignore = "writes a file of the source, from the lists runs of the game kept"]
    fn what_was_created_is_written_down_for_others() {
        let real = super::super::pack::tests::real();
        let pack = Pack::open(&real).unwrap();
        let known: HashSet<_> = pipelines(&real.with_extension("pipelines")).unwrap().iter().map(|p| name_of(p, false)).collect();
        let (mut out, mut seen) = (TAG.to_vec(), HashSet::new());
        let folders = std::env::var("VCRR_TEST_KEPT").expect("folders of runs");
        let files = folders.split(';').map(|f| std::fs::read(Path::new(f).join(super::super::met::PIPELINES)).unwrap_or_default());
        for have in std::iter::once(MET.to_vec()).chain(files) {
            let mut r = Reader(have.strip_prefix(TAG).unwrap_or_default());
            let (mut met, mut new) = (0, 0);
            while !r.0.is_empty() {
                let Ok(record) = r.word().and_then(|len| r.take(len as usize)) else { break };
                let Ok(of) = pipeline(record) else { continue };
                met += 1;
                let programs = [(of.compute, Stage::Compute), (of.mesh, Stage::Mesh), (of.vertex, Stage::Vertex), (of.pixel, Stage::Pixel)];
                let there = programs.into_iter().all(|(hash, stage)| hash.is_none_or(|hash| pack.has(hash, stage)));
                if there && !known.contains(&name_of(&of, false)) && seen.insert(name_of(&of, false)) {
                    new += 1;
                    out.extend((record.len() as u32).to_le_bytes());
                    out.extend(record);
                }
            }
            println!("{met} in a list, {new} of them new");
        }
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/met.bin"), &out).unwrap();
        println!("{} pipelines, {} bytes", seen.len(), out.len());
    }
}
