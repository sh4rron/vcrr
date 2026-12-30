//! Keeps all that some mesh programs are given in one frame, so that they can be run and timed outside the game (`docs/PC_RENDER.md`,
//! "Mesh programs outside the game").
//!
//! `VCRR_PC_RENDER_KEEP_DRAWS=<file>` names the programs and what they read: a line `<hash> <slot>.<entry> ...` with the entries of the title's
//! tables, and lines `follow <hash> <slot>.<entry> <stride> <first> <step> <count>` for a buffer in which numbers of views stand (in every `stride`
//! bytes `count` of them, `step` apart, from `first` on). In the frame a `shot` writes down every draw of those programs has its constants, its
//! tables' views, the numbers of its groups and the bytes and texels behind them copied out, each thing once. They go to `<file>.kept`:
//! `kept.txt` says what is what.
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use super::super::sheet;
use super::*;
use crate::render::desc::Stage;

/// The most bytes of one thing, and of all.
const ONE: u64 = 96 << 20;
const ALL: u64 = 3 << 30;
/// What is kept behind a root address, whose length nobody says.
const ROOT: u64 = 1 << 20;

struct Follow {
    slot: u8,
    entry: u32,
    stride: usize,
    first: usize,
    step: usize,
    count: usize,
}

#[derive(Default)]
struct Reads {
    entries: Vec<(u8, u32)>,
    follow: Vec<Follow>,
}

struct Asked {
    folder: PathBuf,
    of: HashMap<u64, Reads>,
}

/// What a frame gave so far.
struct Now {
    lines: String,
    copies: Vec<ID3D12Resource>,
    bytes: u64,
    known: HashMap<(u64, u64), usize>,
    followed: HashSet<(u64, u32)>,
    last: Instant,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Now {}

static NOW: Mutex<Option<Now>> = Mutex::new(None);

fn place(of: &str) -> Option<(u8, u32)> {
    let (slot, entry) = of.split_once('.')?;
    Some((slot.parse().ok()?, entry.parse().ok()?))
}

fn asked() -> Option<&'static Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    ASKED
        .get_or_init(|| {
            let file = std::env::var("VCRR_PC_RENDER_KEEP_DRAWS").ok()?;
            let text = std::fs::read_to_string(&file).inspect_err(|e| tracing::warn!("PC renderer: no draws are kept: {file}: {e}")).ok()?;
            let mut of: HashMap<u64, Reads> = HashMap::new();
            for line in text.lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                let hash = |h: &str| u64::from_str_radix(h, 16).ok();
                match words[..] {
                    ["follow", h, at, ref numbers @ ..] => {
                        let n: Vec<usize> = numbers.iter().filter_map(|n| n.parse().ok()).collect();
                        if let (Some(h), Some((slot, entry)), &[stride, first, step, count]) = (hash(h), place(at), n.as_slice()) {
                            of.entry(h).or_default().follow.push(Follow { slot, entry, stride, first, step, count });
                        }
                    }
                    [h, ref entries @ ..] => {
                        if let Some(h) = hash(h) {
                            of.entry(h).or_default().entries.extend(entries.iter().filter_map(|e| place(e)));
                        }
                    }
                    [] => {}
                }
            }
            tracing::info!("PC renderer: the draws of {} programs are kept at the next shot", of.len());
            Some(Asked { folder: PathBuf::from(format!("{file}.kept")), of })
        })
        .as_ref()
}

impl Now {
    /// Room to copy something into; its number.
    fn room(&mut self, device: &ID3D12Device, key: (u64, u64), bytes: u64) -> Result<usize, String> {
        if bytes == 0 || bytes > ONE || self.bytes + bytes > ALL {
            return Err(format!("{bytes} bytes are too many"));
        }
        self.copies.push(sheet::buffer(device, bytes, D3D12_HEAP_TYPE_READBACK)?);
        self.bytes += bytes;
        self.known.insert(key, self.copies.len() - 1);
        Ok(self.copies.len() - 1)
    }
}

impl Recorder {
    /// Everything the draw that is about to be made gives its mesh program, if that is wanted of this frame.
    ///
    /// # Safety
    /// See [`Self::begin`]; the draw's arguments are set.
    pub(super) unsafe fn keep_draw(&mut self, list: &ID3D12GraphicsCommandList7, made: &Made, work: Work) {
        let Some(asked) = asked() else { return };
        let Some(hash) = self.program.as_ref().and_then(|(_, p)| p.mesh()) else { return };
        let Some(reads) = asked.of.get(&hash) else { return };
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        let now = now.get_or_insert_with(|| {
            let lists = self.r.lists.clone();
            std::thread::spawn(move || ended(&asked.folder, &*lists));
            Now { lines: String::new(), copies: Vec::new(), bytes: 0, known: HashMap::new(), followed: HashSet::new(), last: Instant::now() }
        });
        // SAFETY: the caller's, all the way down.
        unsafe {
            let Some(roots) = Pipe::Graphics.roots(self.ctx) else { return };
            let (_, constants, shader, _) = Pipe::Graphics.values();
            let names = self.program.as_ref().map(|(_, p)| p.names()).unwrap_or_default();
            let viewport = ctx!(self, at::VIEWPORT, [u32; 6]).map(f32::from_bits);
            _ = writeln!(now.lines, "DRAW {hash:016x} list {} call {} {work:?} viewport {viewport:?} | {names}", self.number, self.calls);
            self.tracker.memory();
            self.tracker.emit(list);
            let plan = made.plan.clone();
            for stage in plan.stages.iter().filter(|s| s.stage == Stage::Mesh) {
                for (i, from) in stage.words.iter().flat_map(|w| &w.from) {
                    match from {
                        Source::Constant { dword, .. } => _ = writeln!(now.lines, " WORD {i} {:08x}", ctx!(self, constants + 4 * *dword as usize, u32)),
                        Source::Table { slot, .. } => _ = writeln!(now.lines, " TABLE {i} {slot}"),
                        _ => {}
                    }
                }
                for v in &stage.root_srvs {
                    let i = v.slot.wrapping_sub(roots.shader.0);
                    if i < roots.shader.1 {
                        let address = self.r.space.title_address(ctx!(self, shader + 8 * usize::from(i)));
                        self.keep_bytes(list, now, &format!("ROOT {}", v.slot), address, ROOT);
                    }
                }
            }
            if let Work::Indirect { address, .. } = work {
                let address = self.r.space.title_address(address);
                self.keep_bytes(list, now, "GROUPS", address, 16);
            }
            for &(slot, entry) in &reads.entries {
                let Some(i) = roots.table_at(slot) else { continue };
                let c = self.cell(0, i, entry);
                let name = format!("ENTRY {slot}.{entry}{}", if c.short != 0 || c.slot != NONE && self.r.views.is_short(c.slot) { " short" } else { "" });
                if let Some((address, len)) = if c.record == 0 { None } else { self.r.views.own_bytes_shown(c.record) } {
                    self.keep_bytes(list, now, &name, address, len);
                } else if c.record == 0 && c.slot == NONE {
                    _ = writeln!(now.lines, " LOST {name}: nothing is there");
                } else {
                    let view = self.slot_of(0, i, entry);
                    self.keep_texture(list, now, &name, view, c.record);
                }
            }
            for f in &reads.follow {
                let Some(i) = roots.table_at(f.slot) else { continue };
                let record = self.cell(0, i, f.entry).record;
                let Some((address, len)) = (if record == 0 { None } else { self.r.views.own_bytes_shown(record) }) else { continue };
                if !now.followed.insert((address, f.first as u32)) {
                    continue;
                }
                let mut words = vec![0u32; (len.min(ONE) / 4) as usize];
                if !self.r.space.read(address, words.as_mut_ptr().cast(), 4 * words.len() as u64) {
                    continue;
                }
                let all = (0..words.len() * 4 / f.stride).flat_map(|n| (0..f.count).map(move |k| (n * f.stride + f.first + k * f.step) / 4));
                let named: std::collections::BTreeSet<u32> = all.filter_map(|at| words.get(at)).map(|w| w & 0x07ff_ffff).filter(|&w| w != 0 && w < TITLE).collect();
                for place in named {
                    self.keep_texture(list, now, &format!("NUMBER {place}"), self.r.views.of(place), 0);
                }
            }
            now.last = Instant::now();
            self.tracker.memory();
            self.tracker.emit(list);
        }
    }

    unsafe fn keep_bytes(&mut self, list: &ID3D12GraphicsCommandList7, now: &mut Now, name: &str, address: u64, len: u64) {
        let (from, to) = (address & !15, (address + len).next_multiple_of(16));
        let n = match now.known.get(&(from, to)) {
            Some(&n) => n,
            None => match now.room(&self.r.device, (from, to), to - from) {
                Ok(n) => {
                    // SAFETY: the caller's list; the copy is as long as this.
                    unsafe {
                        let (mut at, whole) = (from, to);
                        while at < whole {
                            let Some((buffer, place)) = self.r.space.place_of_any(at) else { break };
                            let run = self.r.space.run(at, whole - at);
                            list.CopyBufferRegion(&now.copies[n], at - from, buffer, place, run);
                            at += run;
                        }
                    }
                    _ = writeln!(now.lines, " ITEM {n} BYTES {from:#x} {:#x}", to - from);
                    n
                }
                Err(why) => {
                    _ = writeln!(now.lines, " LOST {name} BYTES {address:#x} {len:#x}: {why}");
                    return;
                }
            },
        };
        _ = writeln!(now.lines, " {name} BYTES {n} {address:#x} {len:#x}");
    }

    unsafe fn keep_texture(&mut self, list: &ID3D12GraphicsCommandList7, now: &mut Now, name: &str, slot: u32, record: u64) {
        let r = self.shared();
        // SAFETY: the caller's.
        unsafe {
            let ours = |o: usize, words: Option<&[u32; 10]>| r.textures.get(o).and_then(|t| Some((t.resource.clone(), t.view(words, false)?.0, Some(t))));
            let shown = r.views.texture_shown(slot).or_else(|| match if record == 0 { None } else { r.views.read(record) }? {
                Says::Shader { resource, desc } => ours(resource.object, desc.as_ref()),
                Says::Placed { unordered: false, desc, .. } => {
                    let address = u64::from(desc[10]) | u64::from(desc[11]) << 32;
                    ours(r.textures.target_at(address).or_else(|| r.textures.copied_at(address))?, desc[..10].try_into().ok())
                }
                _ => None,
            });
            let Some((resource, mut words, tex)) = shown else {
                _ = writeln!(now.lines, " LOST {name} slot {slot} {}", r.of_record(record));
                return;
            };
            // (The slot's keeper of a texture of ours does not say how it is viewed, the record does.)
            if let (Some(t), true) = (&tex, record != 0) {
                let said = match r.views.read(record) {
                    Some(Says::Shader { desc, .. }) => t.view(desc.as_ref(), false),
                    Some(Says::Placed { desc, .. }) => t.view(desc[..10].try_into().ok(), false),
                    _ => None,
                };
                words = said.map_or(words, |s| s.0);
            }
            let key = (resource.as_raw() as u64, u64::MAX);
            let n = match now.known.get(&key) {
                Some(&n) => n,
                None => {
                    let desc = resource.GetDesc();
                    let slices = if desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D { 1 } else { u32::from(desc.DepthOrArraySize) };
                    let parts = u32::from(desc.MipLevels) * slices * tex.as_ref().map_or(1, |t| t.planes.max(1));
                    let (mut feet, mut bytes) = (vec![D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(); parts as usize], 0);
                    r.device.GetCopyableFootprints(&desc, 0, parts, 0, Some(feet.as_mut_ptr()), None, None, Some(&mut bytes));
                    if desc.SampleDesc.Count > 1 {
                        bytes = 0;
                    }
                    let n = match now.room(&r.device, key, bytes) {
                        Ok(n) => n,
                        Err(why) => {
                            _ = writeln!(now.lines, " LOST {name} TEXTURE {}x{} format {}: {why}", desc.Width, desc.Height, desc.Format.0);
                            return;
                        }
                    };
                    if let Some(t) = &tex {
                        self.tracker.visit(t, Range::whole(t));
                        self.tracker.memory();
                        self.tracker.emit(list);
                    }
                    for (part, foot) in feet.iter().enumerate() {
                        let place = |resource: &ID3D12Resource, kind, what| D3D12_TEXTURE_COPY_LOCATION { pResource: std::mem::transmute_copy(resource), Type: kind, Anonymous: what };
                        let from = place(&resource, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: part as u32 });
                        let to = place(&now.copies[n], D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *foot });
                        list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                    }
                    if let Some(t) = &tex {
                        self.tracker.after_visit(t, Range::whole(t));
                    }
                    _ = writeln!(
                        now.lines,
                        " ITEM {n} TEXTURE {} {} {} {} {} {} planes {}",
                        desc.Dimension.0, desc.Width, desc.Height, desc.DepthOrArraySize, desc.MipLevels, desc.Format.0, tex.as_ref().map_or(1, |t| t.planes.max(1)),
                    );
                    n
                }
            };
            let words: Vec<String> = words.iter().map(u32::to_string).collect();
            _ = writeln!(now.lines, " {name} TEXTURE {n} {}", words.join(" "));
        }
    }
}

/// Waits until nothing more comes and the card is through, and writes it all down.
fn ended(folder: &std::path::Path, lists: &dyn Lists) {
    let now = loop {
        std::thread::sleep(Duration::from_millis(500));
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        if now.as_ref().is_some_and(|n| n.last.elapsed() > Duration::from_secs(3) && lists.through(n.last)) {
            break now.take();
        }
    };
    let Some(now) = now else { return };
    let write = || -> Result<(), String> {
        let failed = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(folder).map_err(failed)?;
        for (n, copy) in now.copies.iter().enumerate() {
            let mut at = std::ptr::null_mut();
            // SAFETY: memory the processor reads, which the card is through with, mapped whole.
            let bytes = unsafe {
                copy.Map(0, None, Some(&mut at)).map_err(err("a copy"))?;
                std::slice::from_raw_parts(at.cast::<u8>().cast_const(), copy.GetDesc().Width as usize)
            };
            std::fs::write(folder.join(format!("{n}.bin")), bytes).map_err(failed)?;
        }
        std::fs::write(folder.join("kept.txt"), &now.lines).map_err(failed)
    };
    match write() {
        Ok(()) => tracing::info!("PC renderer: {} things of {} MiB that mesh programs read are in {}", now.copies.len(), now.bytes >> 20, folder.display()),
        Err(e) => tracing::warn!("PC renderer: what mesh programs read is not kept: {e}"),
    }
}
