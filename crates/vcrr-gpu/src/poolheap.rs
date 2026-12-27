//! The title's alias pool on the host: its resources' host copies share
//! memory where the title has them share physical pages.
//!
//! The title's render targets, the other textures its passes write and its
//! pass-lifetime buffers lie in one reservation, the alias pool, whose
//! address pages show few physical pages: resources whose passes do not
//! overlap are given the same pages.
//! A drive as a Series S had 1,739 MiB of addresses over 360 MiB of pages.
//! A host copy of memory of its own for each resource holds what the
//! addresses come to, not what the pages do: 1,072 MiB for the 530
//! resources used in one run, 1,645 for all 644.
//!
//! Here the pool's resources are placed in one heap, and two of them
//! overlap in it only if the title has them share a physical page. That
//! restriction is what makes the title's own records enough: the title
//! takes a resource into use by a barrier from the undefined layout, with
//! the discard flag or a clear behind it for a texture, and at that barrier
//! puts every resource that shares a page with it back to undefined
//! (`crate::barriers` passes them unchanged), which is what D3D12 asks of
//! resources that share memory. Two resources the title does not have
//! share get no such barriers between them, however far apart their passes
//! are, so they never overlap here. The title's pages cannot be followed
//! page by page: it gives a resource pages that are not next to each
//! other, and a placed resource is one range of its heap. So the layer
//! packs them itself under the restriction, which came to 387 MiB for
//! those 530 resources and 476 for the 644.
//!
//! **The members** are the title's objects at addresses in the pool
//! ([`member`], at `crate::resource` `create_at_address`; [`gone`] at their
//! end). The title places the pool and creates every object of it before
//! any is used, at start-up and again at a frame reset, where it frees the
//! reservation and takes a new one.
//!
//! **The layout** of a reservation is made at the first host copy asked
//! for in it ([`texture`], [`buffer`]): each member's size and alignment
//! from the device, the physical pages under it from `vcrr_hle`
//! (`crate::regions::pool_pages`), the members packed largest first at the
//! lowest offset where everything they would overlap shares a page with
//! them, and a heap of what that comes to. A host whose heaps hold one kind
//! of resource gets a heap for targets, one for other textures and one for
//! buffers. A member made after the layout, or whose description is not
//! the one laid out, gets memory of its own as before (counted).
//!
//! Where textures may lie in tiles that are not next to each other, the heap
//! of the layout is only what its buffers and whole textures come to, and the
//! other textures' tiles are given memory as they are made ([`Slots`]): what
//! the title makes and does not use takes none.
//!
//! A placed resource holds its heap (private data), so the heap of a layout
//! the title has replaced goes with the last resource in it. The title
//! releases its members before it places the pool again, but a view slot
//! keeps what it shows until something looks at the slot, and the title need
//! not write it again: so a replaced layout is kept here ([`Replaced`]) while
//! a submission has the slots that still show a resource in its heaps made
//! again from their records (`crate::host` `let_replaced_pools_go`), and
//! until nothing is placed in them.
//!
//! Sharing is for a card that has no room for a host copy each
//! (`crate::cardmem::share_pool`); with room, nothing here is used.
//!
//! The memory of a texture taken into use holds what the member before it
//! left: `crate::barriers` gives it zeros where the title's shaders may read
//! it unwritten.
//!
//! Lock order: [`STATE`] is taken under a texture's own lock
//! (`crate::resource` `hosted`); a buffer's copy asks for its place with no
//! lock of `crate::shadow`'s held. Under it only the reservations' lock
//! (`crate::regions`) is taken, and `vcrr_hle`'s table of pages is
//! asked without waiting for it. A place is fixed per member and nothing
//! is reserved by asking: a copy made and let go unused (another thread's
//! was stored first) leaves nothing behind.
//! A submission takes it for its look at the replaced layouts with only its
//! own lock held, and never while it looks at or makes slots.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};
use std::sync::{Arc, Mutex};

use windows::Win32::Graphics::Direct3D12::{
    ID3D12Fence, ID3D12GraphicsCommandList, ID3D12CommandAllocator, D3D12_RESOURCE_STATE_COMMON, D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_FENCE_FLAG_NONE,
    D3D12_FEATURE_D3D12_OPTIONS, D3D12_FEATURE_DATA_D3D12_OPTIONS, D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES, D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES, D3D12_HEAP_FLAG_NONE,
    D3D12_HEAP_FLAGS, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_DIMENSION_TEXTURE3D, D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
    D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_HEAP_TIER_2,
    D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE, D3D12_TILE_MAPPING_FLAG_NONE, D3D12_TILE_RANGE_FLAG_NONE, D3D12_TILE_RANGE_FLAG_SKIP, D3D12_TILE_RANGE_FLAGS, D3D12_TILE_REGION_SIZE,
    D3D12_TILED_RESOURCE_COORDINATE, D3D12_TILED_RESOURCES_TIER_2, D3D12_TILED_RESOURCES_TIER_3, ID3D12Heap, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R11G11B10_FLOAT,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_D32_FLOAT, DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R16G16_TYPELESS,
    DXGI_FORMAT_R32G32_TYPELESS, DXGI_FORMAT_R32G32_UINT, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R8_UINT, DXGI_FORMAT_R16_UINT,
};

const PAGE: usize = 64 << 10;

/// A title object at an address of the pool.
struct Member {
    /// The object (several may be made at one address; the last is the
    /// member).
    object: usize,
    /// The end of its title memory.
    end: usize,
    /// Its host copy's description (a buffer's: its bytes on 64 KiB), and
    /// the formats a texture's host copy is made castable to
    /// (`crate::formatviews::casts_for`).
    desc: D3D12_RESOURCE_DESC,
    casts: Box<[u32]>,
}

/// Where a member's host copy lies.
struct Place {
    heap: usize,
    offset: u64,
    desc: D3D12_RESOURCE_DESC,
    tiles: Option<TileMap>,
    /// No other member shares its memory ([`alone`]).
    alone: bool,
}

#[derive(Clone)]
pub(crate) struct TileMap {
    tiles: Arc<[u32]>,
    exact: bool,
    /// What the tiles past the layout's heap lie in ([`Slots`]).
    chunks: Chunks,
}

/// The heaps a tiled layout has beside its first, whose `tiles` tiles come before theirs: tile `t`
/// past them is tile `(t - tiles) % CHUNK_TILES` of `heaps[(t - tiles) / CHUNK_TILES]`. The first
/// heap holds them ([`chunk`]), so they live as long as what is mapped into them.
#[derive(Clone, Default)]
struct Chunks {
    tiles: u32,
    heaps: Vec<ID3D12Heap>,
}

/// The tiles of a heap made for a tiled layout as its textures are made: 16 MB.
const CHUNK_TILES: u32 = 256;

/// Where the tiles of a tiled layout lie that no buffer or whole texture takes: each is given
/// memory when a texture that has it is first made. The title makes more objects in the pool than
/// a run uses: of a layout of 1152 MB, 212 were never given to a host copy in the city, and on a
/// card of 8 GB with ray reconstruction and frame generation they were what it was over its budget.
#[derive(Default)]
struct Slots {
    /// The layout's tiles before this one are the first heap's own (the buffers' and whole textures').
    fixed: u32,
    /// The memory's tile of each layout tile after them ([`Chunks`]), `u32::MAX` while it has none.
    of: Vec<u32>,
    /// The next tile of the memory to give: what the first heap has over, then the chunks'.
    next: u32,
}

impl Slots {
    fn new(fixed: u32, all: u32) -> Slots {
        Slots { fixed, of: vec![u32::MAX; all.saturating_sub(fixed) as usize], next: fixed }
    }

    /// Where the layout's `tiles` lie, each given memory that has none.
    fn take(&mut self, tiles: &[u32]) -> Vec<u32> {
        let lies = |t: &u32| {
            let Some(slot) = t.checked_sub(self.fixed).and_then(|t| self.of.get_mut(t as usize)) else { return *t };
            if *slot == u32::MAX {
                *slot = self.next;
                self.next += 1;
            }
            *slot
        };
        tiles.iter().map(lies).collect()
    }

    /// How many chunks the memory given so far takes, past a first heap of `tiles`.
    fn chunks(&self, tiles: u32) -> usize {
        self.next.saturating_sub(tiles).div_ceil(CHUNK_TILES) as usize
    }
}

impl TileMap {
    fn takes(&self, count: u32) -> bool {
        let laid = self.tiles.len();
        count != 0 && if self.exact { count as usize == laid } else { count as usize <= laid }
    }
}

pub(crate) enum Where {
    Placed(ID3D12Heap, u64),
    Tiled(ID3D12Heap, TileMap),
}

/// A reservation's layout.
struct Layout {
    range: (usize, usize),
    /// Which placement of the pool it is of
    /// (`crate::regions::pool_placements`).
    placement: u64,
    heaps: Vec<ID3D12Heap>,
    /// Its textures have tiles of the heap ([`Where::Tiled`]).
    tiled: bool,
    slots: Slots,
    chunks: Chunks,
    places: HashMap<usize, Place>,
}

/// A layout the title replaced: it placed the pool again, or freed the
/// reservation. Nothing is placed in its heaps any more.
struct Replaced {
    placement: u64,
    tiled: bool,
    /// Held here so that a resource placed in one is known by it
    /// ([`heap_of`]): no other heap has its address meanwhile.
    heaps: Vec<ID3D12Heap>,
    chunks: Vec<ID3D12Heap>,
    /// The view slots that let go of a resource in them, the looks made
    /// for such slots, and when the next is due (`crate::host::now_ms`).
    slots: usize,
    looks: u64,
    due: u64,
}

/// A replaced layout's end here ([`State::ended`], [`State::looked`]).
struct Ended {
    layout: Replaced,
    /// How many resources are still placed in its heaps.
    left: usize,
}

/// The looks made for the slots of a replaced layout, the second this long
/// after the first and each later one that much longer after the one before:
/// the last is 42 seconds after the first.
const LOOKS: u64 = 21;
const LOOK_AGAIN_MS: u64 = 200;

#[derive(Default)]
struct State {
    /// By address.
    members: BTreeMap<usize, Member>,
    layouts: Vec<Layout>,
    replaced: Vec<Replaced>,
    /// Reservations (with their placement) no heap could be made for: not
    /// tried again.
    refused: Vec<(usize, usize, u64)>,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for State {}

impl State {
    /// The layouts of placements before `placement`, and of reservations
    /// not in `live`, are replaced.
    fn replace(&mut self, placement: u64, live: &[(usize, usize)]) {
        for l in self.layouts.extract_if(.., |l| l.placement < placement || !live.contains(&l.range)) {
            self.replaced.push(Replaced { placement: l.placement, tiled: l.tiled, heaps: l.heaps, chunks: l.chunks.heaps, slots: 0, looks: 0, due: 0 });
        }
    }

    /// Takes the replaced layouts with nothing placed in their heaps
    /// (`left`: how many resources are).
    fn ended(&mut self, left: impl Fn(&Replaced) -> usize) -> Vec<Ended> {
        self.replaced.extract_if(.., |r| left(r) == 0).map(|layout| Ended { layout, left: 0 }).collect()
    }

    /// The slots of replaced layouts were looked for at time `now`, and
    /// `slots` of them let go of resources in a layout's heaps (`None`: that
    /// layout was not looked for). Takes the ones with nothing placed in
    /// their heaps now, and those looked for [`LOOKS`] times.
    fn looked(
        &mut self,
        now: u64,
        slots: impl Fn(&Replaced) -> Option<usize>,
        left: impl Fn(&Replaced) -> usize,
    ) -> Vec<Ended> {
        for r in &mut self.replaced {
            if let Some(slots) = slots(r) {
                r.slots += slots;
                r.looks += 1;
                r.due = now + LOOK_AGAIN_MS * r.looks;
            }
        }
        let mut ended = self.ended(&left);
        ended.extend(self.replaced.extract_if(.., |r| r.looks >= LOOKS).map(|layout| Ended { left: left(&layout), layout }));
        ended
    }

    /// Tells [`replaced_due`] what there is to look at.
    fn publish(&self) {
        OLDEST.store(self.layouts.iter().map(|l| l.placement).min().unwrap_or(u64::MAX), Relaxed);
        DUE.store(self.replaced.iter().map(|r| r.due).min().unwrap_or(u64::MAX), Relaxed);
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The earliest placement a layout stands for, and when the next look for
/// the slots of a replaced one is due (`u64::MAX`: none): what
/// [`replaced_due`] goes by without the lock.
static OLDEST: AtomicU64 = AtomicU64::new(u64::MAX);
static DUE: AtomicU64 = AtomicU64::new(u64::MAX);

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// Since the start.
const LAID_OUT: usize = 0;
const PLACED_TEXTURES: usize = 1;
const PLACED_BUFFERS: usize = 2;
/// A host copy asked for at a pool address that the layout does not have
/// (made after it), and one whose description is not the one laid out.
const LATE: usize = 3;
const UNLIKE: usize = 4;
/// The pages could not be asked without waiting; a heap was refused; a
/// placement was refused (the caller then makes the copy on its own).
const BUSY: usize = 5;
const NO_HEAP: usize = 6;
const REFUSED: usize = 7;
const MORE_TILES: usize = 8;
const COUNTS: usize = 9;
static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];
/// Of the layout made last: members, the bytes of a host copy each, the
/// heaps' bytes.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The title made `object`, of host description `desc`, at `[address,
/// end)` (a buffer's: its bytes on 64 KiB): a member, if the address is in
/// the pool.
/// `casts`: the formats a texture's host copy is made castable to.
pub(crate) fn member(object: usize, address: usize, end: usize, desc: D3D12_RESOURCE_DESC, casts: Box<[u32]>) {
    if crate::regions::pool_range_of(address).is_none() {
        return;
    }
    state().get_or_insert_with(State::default).members.insert(address, Member { object, end, desc, casts });
}

/// `object` at `address` ended.
pub(crate) fn gone(object: usize, address: usize) {
    let mut g = state();
    let Some(s) = g.as_mut() else { return };
    if s.members.get(&address).is_some_and(|m| m.object == object) {
        s.members.remove(&address);
    }
}

/// Where the host copy of the texture at `address`, of host description
/// `desc`, is placed: the heap and the offset. `None`: it is made with
/// memory of its own.
pub(crate) fn texture(address: usize, desc: &D3D12_RESOURCE_DESC) -> Option<Where> {
    let found = place(address, desc);
    if found.is_some() {
        COUNT[PLACED_TEXTURES].fetch_add(1, Relaxed);
    }
    found
}

/// As [`texture`], for the host copy of the buffer at `address` of `size`
/// bytes (on 64 KiB).
pub(crate) fn buffer(address: usize, size: u64) -> Option<(ID3D12Heap, u64)> {
    let found = match place(address, &buffer_desc(size))? {
        Where::Placed(heap, offset) => Some((heap, offset)),
        Where::Tiled(..) => None,
    };
    if found.is_some() {
        COUNT[PLACED_BUFFERS].fetch_add(1, Relaxed);
    }
    found
}

/// A placement the host refused: the caller made the copy on its own.
pub(crate) fn refused() {
    COUNT[REFUSED].fetch_add(1, Relaxed);
}

/// The private data under which a placed resource holds its heap ([`hold`]).
// {8E0B2F64-6C1D-4E57-9A33-51D0C7A4E2B9}
const KEY: windows::core::GUID = windows::core::GUID::from_u128(0x8e0b2f64_6c1d_4e57_9a33_51d0c7a4e2b9);

/// Whether host resource `resource` was placed in a pool's heap ([`hold`]):
/// its memory is other members' too, so what it held before the title took
/// it into use again is not what it was left with.
pub(crate) fn pooled(resource: &ID3D12Resource) -> bool {
    let mut size = 0u32;
    // SAFETY: a plain query on a live object; no data is asked for, only its size.
    let asked = unsafe { resource.GetPrivateData(&KEY, &mut size, None) };
    held(&asked, size)
}

// {5B1C8D20-3E77-4C0A-8F46-9D2B6A71C3E5}
const ALONE: windows::core::GUID = windows::core::GUID::from_u128(0x5b1c8d20_3e77_4c0a_8f46_9d2b6a71c3e5);

/// Marks `resource`, just made in the pool's heap for the texture at `address`, where the layout
/// gave it memory no other member shares ([`alone`]).
pub(crate) fn mark_alone(resource: &ID3D12Resource, address: usize) {
    let Some(range) = crate::regions::pool_range_of(address) else { return };
    let placement = crate::regions::pool_placements();
    let found = state().as_ref().is_some_and(|s| {
        let layout = s.layouts.iter().find(|l| l.range == range && l.placement == placement);
        layout.and_then(|l| l.places.get(&address)).is_some_and(|p| p.alone)
    });
    if found {
        let mark = 1u8;
        // SAFETY: a plain call on a live object, which copies the one byte. Refused, the texture
        // is taken for one that shares its memory.
        let _ = unsafe { resource.SetPrivateData(&ALONE, 1, Some((&raw const mark).cast())) };
    }
}

/// Whether `resource` lies in the pool's heap in memory of its own: what it holds stays until the
/// title writes it, as in a committed texture.
pub(crate) fn alone(resource: &ID3D12Resource) -> bool {
    let mut size = 0u32;
    // SAFETY: a plain query on a live object; no data is asked for, only its size.
    let asked = unsafe { resource.GetPrivateData(&ALONE, &mut size, None) };
    held(&asked, size)
}

/// Which members share memory with no other.
fn sharing_with_none(shares: &[Vec<bool>]) -> Vec<bool> {
    shares.iter().map(|with| !with.contains(&true)).collect()
}

/// The address of the heap `resource` was made to hold ([`hold`]), if any:
/// to compare with heaps held meanwhile ([`replaced_due`]).
pub(crate) fn heap_of(resource: &ID3D12Resource) -> Option<usize> {
    let mut raw: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut size = size_of_val(&raw) as u32;
    // SAFETY: a plain query on a live object, into a place of the size given
    // for the one pointer `hold` keeps there.
    unsafe { resource.GetPrivateData(&KEY, &mut size, Some((&raw mut raw).cast())) }.ok()?;
    if raw.is_null() {
        return None;
    }
    // SAFETY: the host took a reference for the caller with the pointer it
    // gave; it ends here.
    drop(unsafe { <ID3D12Heap as windows::core::Interface>::from_raw(raw) });
    Some(raw as usize)
}

/// The heaps, by address, of the layouts the title has replaced whose slots
/// are to be looked for at time `now` ([`Replaced`]); `None`, at the cost of
/// three loads, while there are none. They stay until [`replaced_looked`]:
/// both are called under the submission lock alone.
pub(crate) fn replaced_due(now: u64) -> Option<Vec<usize>> {
    // A placement of the pool is seen here before anything is placed in it:
    // the old heaps can go before the new ones are made.
    let placement = crate::regions::pool_placements();
    if OLDEST.load(Relaxed) >= placement && DUE.load(Relaxed) > now {
        return None;
    }
    let (ended, heaps) = {
        let mut g = state();
        let s = g.as_mut()?;
        s.replace(placement, &crate::regions::pool_ranges());
        let ended = s.ended(left);
        s.publish();
        (ended, s.replaced.iter().filter(|r| r.due <= now).flat_map(|r| r.heaps.iter().map(raw)).collect::<Vec<_>>())
    };
    ended.into_iter().for_each(Ended::say);
    (!heaps.is_empty()).then_some(heaps)
}

/// Whether any alias-pool layout is active or waiting in `replaced`.
pub(crate) fn has_layouts_or_replaced() -> bool {
    OLDEST.load(Relaxed) != u64::MAX || DUE.load(Relaxed) != u64::MAX
}

/// Drops any replaced layouts whose heaps no resource holds any longer.
/// Called right after settling and sweeping descriptor slots on a pool
/// replacement so the old alias pool's VRAM is freed before the next layout
/// allocates.
pub(crate) fn reclaim_replaced_now() {
    let ended = {
        let mut g = state();
        let Some(s) = g.as_mut() else { return };
        let ended = s.ended(left);
        s.publish();
        ended
    };
    ended.into_iter().for_each(Ended::say);
}

/// The slots that showed resources in `heaps` ([`replaced_due`]'s at `now`)
/// were looked for, and as many as `slots` has for each let go of them. A
/// layout's heaps are let go here with the last resource in them, or after
/// [`LOOKS`] looks: what is placed in them then holds them, as before.
pub(crate) fn replaced_looked(now: u64, heaps: &[usize], slots: &[usize]) {
    let of = |r: &Replaced| {
        let theirs = |heap: usize| r.heaps.iter().any(|own| raw(own) == heap);
        heaps.iter().zip(slots).filter(|&(&heap, _)| theirs(heap)).map(|(_, &n)| n).reduce(|a, b| a + b)
    };
    let ended = {
        let mut g = state();
        let Some(s) = g.as_mut() else { return };
        let ended = s.looked(now, of, left);
        s.publish();
        ended
    };
    ended.into_iter().for_each(Ended::say);
}

fn raw(heap: &ID3D12Heap) -> usize {
    windows::core::Interface::as_raw(heap) as usize
}

/// How many resources are placed in the heaps of `layout`: each holds its
/// heap once ([`hold`]), beside the reference the layout has. (A heap
/// [`place`] gave for a resource not made yet counts as one too.)
fn left(layout: &Replaced) -> usize {
    layout.heaps.iter().map(|heap| crate::host::references(heap).saturating_sub(1) as usize).sum()
}

impl Ended {
    /// Lets the layout's heaps go and says so: the line that tells whether
    /// view slots were what kept them.
    fn say(self) {
        let Replaced { placement, heaps, chunks, slots, looks, .. } = self.layout;
        // SAFETY: plain queries of live heaps.
        let bytes: u64 = heaps.iter().chain(&chunks).map(|heap| unsafe { heap.GetDesc() }.SizeInBytes).sum();
        drop((heaps, chunks));
        tracing::info!(
            "alias pool: the title replaced its placement {placement}, {} MB shared: {slots} view slots let go of what they \
             showed there in {looks} look(s), {} resources are still placed in it: {}",
            bytes >> 20,
            self.left,
            if self.left == 0 { "freed" } else { "not freed, they hold it; not looked at again" },
        );
    }
}

/// Whether a size query of private data ([`pooled`]) found some: the runtime
/// answers it with S_OK and the size; an answer of DXGI_ERROR_MORE_DATA (the
/// contract of a buffer too small) with a size is taken as found too, so the
/// answer does not hang on which of the two a runtime gives.
fn held(asked: &windows::core::Result<()>, size: u32) -> bool {
    use windows::Win32::Graphics::Dxgi::DXGI_ERROR_MORE_DATA;
    size != 0 && asked.as_ref().map_or_else(|e| e.code() == DXGI_ERROR_MORE_DATA, |()| true)
}

#[cfg(test)]
mod held_tests {
    use super::held;
    use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_MORE_DATA, DXGI_ERROR_NOT_FOUND};

    /// A size query that found data says so by either answer, with a size; none
    /// found (DXGI_ERROR_NOT_FOUND, or no size) is not held.
    #[test]
    fn found_by_either_answer_with_a_size() {
        assert!(held(&Ok(()), 8));
        assert!(held(&Err(DXGI_ERROR_MORE_DATA.into()), 8));
        assert!(!held(&Ok(()), 0));
        assert!(!held(&Err(DXGI_ERROR_MORE_DATA.into()), 0));
        assert!(!held(&Err(DXGI_ERROR_NOT_FOUND.into()), 0));
        assert!(!held(&Err(DXGI_ERROR_NOT_FOUND.into()), 8));
    }
}

#[cfg(test)]
mod replaced_tests {
    use super::*;

    const POOL: (usize, usize) = (0x1000_0000, 0x2000_0000);
    const ELSEWHERE: (usize, usize) = (0x5000_0000, 0x6000_0000);

    /// A state with a layout per (range, placement); no heaps.
    fn laid_out(layouts: &[((usize, usize), u64)]) -> State {
        let layout = |&(range, placement): &_| Layout { range, placement, heaps: Vec::new(), tiled: false, slots: Slots::default(), chunks: Chunks::default(), places: HashMap::new() };
        State { layouts: layouts.iter().map(layout).collect(), ..Default::default() }
    }

    fn placements(s: &State) -> (Vec<u64>, Vec<u64>) {
        (s.layouts.iter().map(|l| l.placement).collect(), s.replaced.iter().map(|r| r.placement).collect())
    }

    /// The same range placed again replaces the layout it had; a thread
    /// that comes late with the placement before does not replace the new one.
    #[test]
    fn a_placement_of_the_same_range_replaces_the_layout_before_it() {
        let mut s = laid_out(&[(POOL, 1)]);
        s.replace(1, &[POOL]);
        assert_eq!(placements(&s), (vec![1], vec![]));
        s.replace(2, &[POOL]);
        assert_eq!(placements(&s), (vec![], vec![1]));

        let mut s = laid_out(&[(POOL, 2)]);
        s.replace(1, &[POOL]);
        assert_eq!(placements(&s), (vec![2], vec![]));
        // A reservation the title freed.
        s.replace(2, &[ELSEWHERE]);
        assert_eq!(placements(&s), (vec![], vec![2]));
    }

    /// A replaced layout stays until nothing is placed in its heaps,
    /// whatever becomes of another.
    #[test]
    fn a_replaced_layout_stays_until_nothing_is_placed_in_it() {
        let mut s = laid_out(&[(POOL, 1), (POOL, 2)]);
        s.replace(3, &[POOL]);
        let held = |r: &Replaced| if r.placement == 1 { 3 } else { 0 };
        let ended = s.ended(held);
        assert_eq!(ended.iter().map(|e| (e.layout.placement, e.left)).collect::<Vec<_>>(), [(2, 0)]);
        assert_eq!(placements(&s).1, [1]);

        // Its slots let go of two resources; the third is still there.
        assert!(s.looked(500, |_| Some(2), |_| 1).is_empty());
        assert_eq!((s.replaced[0].slots, s.replaced[0].looks, s.replaced[0].due), (2, 1, 500 + LOOK_AGAIN_MS));
        let ended = s.looked(500 + LOOK_AGAIN_MS, |_| Some(1), |_| 0);
        assert_eq!(ended.iter().map(|e| (e.left, e.layout.slots, e.layout.looks)).collect::<Vec<_>>(), [(0, 3, 2)]);
        assert_eq!(placements(&s).1, []);
    }

    /// The pool placed again for the same settings takes the heap it had
    /// (a second one beside it was more than an 8 GB card holds): the
    /// newest that has room, not one far too large, not placed ones'.
    #[test]
    fn a_new_layout_takes_over_the_heap_of_the_one_before() {
        const MB: u64 = 1 << 20;
        let had = [(true, 1, 1216 * MB), (true, 1, 1152 * MB), (false, 1, 1216 * MB), (true, 3, 1216 * MB)];
        let pick = |needed: u64| pick_spare(had.iter().copied(), needed);
        assert_eq!(pick(1136 * MB), Some(1));
        assert_eq!(pick(1185 * MB), Some(0));
        assert_eq!(pick(1217 * MB), None);
        assert_eq!(pick(500 * MB), None);
        assert_eq!(pick_spare(std::iter::empty::<(bool, usize, u64)>().collect::<Vec<_>>().into_iter(), 1), None);
    }

    #[test]
    fn spare_chunk_count_matches_remaining_layout_tiles() {
        assert_eq!(needed_chunks(100, 100), 0);
        assert_eq!(needed_chunks(80, 100), 0);
        assert_eq!(needed_chunks(101, 100), 1);
        assert_eq!(needed_chunks(100 + CHUNK_TILES, 100), 1);
        assert_eq!(needed_chunks(100 + CHUNK_TILES + 1, 100), 2);
    }

    /// What goes on holding a heap is looked for a number of times, ever
    /// further apart, and the layout is then let go with it; a look for
    /// another layout's slots does not count.
    #[test]
    fn looks_for_a_layout_still_in_use_end() {
        let mut s = laid_out(&[(POOL, 1), (POOL, 2)]);
        s.replace(3, &[POOL]);
        let of_first = |r: &Replaced| (r.placement == 1).then_some(0);
        let mut now = 0;
        for look in 1..LOOKS {
            assert!(s.looked(now, of_first, |_| 1).is_empty(), "look {look}");
            assert_eq!(s.replaced[0].due, now + look * LOOK_AGAIN_MS);
            now = s.replaced[0].due;
        }
        assert_eq!(now, 42_000);
        let ended = s.looked(now, of_first, |_| 1);
        assert_eq!(ended.iter().map(|e| (e.layout.placement, e.layout.looks, e.left)).collect::<Vec<_>>(), [(1, LOOKS, 1)]);
        assert_eq!(placements(&s).1, [2]);
        assert_eq!((s.replaced[0].looks, s.replaced[0].due), (0, 0));
    }
}

/// `resource`, placed in `heap`, holds it until the host destroys it.
/// `false` where it cannot be made to (said once): the caller lets the
/// resource go and makes the copy on its own.
pub(crate) fn hold(resource: &ID3D12Resource, heap: &ID3D12Heap) -> bool {
    // SAFETY: a plain call on a live object; the host takes a reference of
    // its own to the heap and releases it when it destroys the resource.
    match unsafe { resource.SetPrivateDataInterface(&KEY, heap) } {
        Ok(()) => true,
        Err(e) => {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| tracing::warn!(error = %e, "alias pool: a resource placed in its heap could not be made to hold the heap: made on its own (said once)"));
            false
        }
    }
}

/// The description of a host buffer of `size` bytes, as
/// `Host::uav_buffer_from` makes it.
pub(crate) fn buffer_desc(size: u64) -> D3D12_RESOURCE_DESC {
    use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_TEXTURE_LAYOUT_ROW_MAJOR};
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    }
}

fn same(a: &D3D12_RESOURCE_DESC, b: &D3D12_RESOURCE_DESC) -> bool {
    (a.Dimension, a.Width, a.Height, a.DepthOrArraySize, a.MipLevels, a.Format, a.SampleDesc.Count, a.SampleDesc.Quality, a.Flags)
        == (b.Dimension, b.Width, b.Height, b.DepthOrArraySize, b.MipLevels, b.Format, b.SampleDesc.Count, b.SampleDesc.Quality, b.Flags)
}

fn place(address: usize, desc: &D3D12_RESOURCE_DESC) -> Option<Where> {
    let range = crate::regions::pool_range_of(address)?;
    if !crate::cardmem::share_pool() && !crate::cardmem::may_share_by_need() {
        return None;
    }
    let placement = crate::regions::pool_placements();
    let mut g = state();
    let s = g.as_mut()?;
    if !s.layouts.iter().any(|l| l.range == range && l.placement == placement) {
        // The layouts of placements before this one, and of reservations the
        // title freed, are replaced: a submission has their heaps let go.
        let live = crate::regions::pool_ranges();
        s.replace(placement, &live);
        let ended = s.ended(left);
        s.publish();
        ended.into_iter().for_each(Ended::say);
        s.refused.retain(|r| r.2 == placement && live.contains(&(r.0, r.1)));
        if s.refused.contains(&(range.0, range.1, placement)) {
            return None;
        }
        let (members, replaced) = (&s.members, &mut s.replaced);
        match lay_out(members, range, placement, |bytes, all_tiles| take_spare(replaced, bytes, all_tiles)) {
            Ok(layout) => {
                s.layouts.push(layout);
                s.publish();
            }
            Err(Why::Busy) => {
                COUNT[BUSY].fetch_add(1, Relaxed);
                return None;
            }
            Err(why @ (Why::NoHeap | Why::Room)) => {
                COUNT[NO_HEAP].fetch_add(u64::from(matches!(why, Why::NoHeap)), Relaxed);
                s.refused.push((range.0, range.1, placement));
                return None;
            }
        }
    }
    let layout = s.layouts.iter_mut().find(|l| l.range == range && l.placement == placement)?;
    let Some(place) = layout.places.get(&address) else {
        COUNT[LATE].fetch_add(1, Relaxed);
        return None;
    };
    if !same(&place.desc, desc) {
        COUNT[UNLIKE].fetch_add(1, Relaxed);
        return None;
    }
    let heap = layout.heaps[place.heap].clone();
    let Some(map) = &place.tiles else { return Some(Where::Placed(heap, place.offset)) };
    let tiles = layout.slots.take(&map.tiles).into();
    while layout.chunks.heaps.len() < layout.slots.chunks(layout.chunks.tiles) {
        let Some(more) = chunk(&heap, layout.chunks.heaps.len()) else {
            COUNT[NO_HEAP].fetch_add(1, Relaxed);
            return None;
        };
        layout.chunks.heaps.push(more);
    }
    Some(Where::Tiled(heap, TileMap { tiles, exact: map.exact, chunks: layout.chunks.clone() }))
}

/// The `n`th heap of [`CHUNK_TILES`] tiles beside a layout's `first`, which holds it from here on.
fn chunk(first: &ID3D12Heap, n: usize) -> Option<ID3D12Heap> {
    let host = crate::host::host()?;
    // SAFETY: a plain query of a live heap.
    let desc = D3D12_HEAP_DESC { SizeInBytes: u64::from(CHUNK_TILES) * PAGE as u64, ..unsafe { first.GetDesc() } };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { host.device.CreateHeap(&desc, &mut heap) };
    let key = chunk_key(n);
    // SAFETY: a plain call on live objects; the first heap takes a reference of its own.
    let held = made.and_then(|()| heap.as_ref().map_or(Ok(()), |heap| unsafe { first.SetPrivateDataInterface(&key, heap) }));
    if let Err(e) = held {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::warn!(error = %e, "alias pool: no further heap for its textures: made on their own (said once)"));
        return None;
    }
    let heap = heap?;
    crate::hostmem::heap(crate::hostmem::Pool::AliasPool, &heap);
    crate::residency::set_heap(&host.device, &heap, crate::residency::Priority::Critical);
    crate::host::name(&heap, || format!("the alias pool's textures, heap {n}"));
    Some(heap)
}

/// The private data under which a layout's first heap holds the first of its chunks; the `n`th after
/// it has the first number `n` higher.
// {2F6A91C0-7D35-4B8E-A1D4-60C9E85B3F17}
const CHUNK: windows::core::GUID = windows::core::GUID::from_u128(0x2f6a91c0_7d35_4b8e_a1d4_60c9e85b3f17);

fn chunk_key(n: usize) -> windows::core::GUID {
    windows::core::GUID { data1: CHUNK.data1 + n as u32, ..CHUNK }
}

/// How many chunk heaps of [`CHUNK_TILES`] tiles a tiled layout with `all_tiles`
/// total tiles can use past a first heap holding `first_tiles` tiles.
fn needed_chunks(all_tiles: u32, first_tiles: u32) -> usize {
    all_tiles.saturating_sub(first_tiles).div_ceil(CHUNK_TILES) as usize
}

/// Releases the private-data reference `first` holds on excess chunks beyond
/// `keep` and retires those chunks once the GPU is done with them, so stepping
/// down from a heavier upscaler preset does not keep unused chunk heaps pinned.
fn trim_chunks(first: &ID3D12Heap, chunks: &mut Vec<ID3D12Heap>, keep: usize) {
    if chunks.len() <= keep {
        return;
    }
    let dropped: Vec<ID3D12Heap> = chunks.drain(keep..).collect();
    for n in keep..(keep + dropped.len()) {
        let key = chunk_key(n);
        // SAFETY: clears the private-data interface reference attached by `chunk()`.
        let _ = unsafe { first.SetPrivateDataInterface(&key, None) };
    }
    crate::host::retire(dropped);
}

fn tiled_size(host: &crate::host::Host, desc: &D3D12_RESOURCE_DESC) -> Option<u64> {
    let desc = reserved_desc(desc);
    let info = unsafe { host.device.GetResourceAllocationInfo(0, &[desc]) };
    (info.SizeInBytes != u64::MAX && info.Alignment != 0).then_some(info.SizeInBytes)
}

pub(crate) fn reserved_desc(desc: &D3D12_RESOURCE_DESC) -> D3D12_RESOURCE_DESC {
    let mut desc = *desc;
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_BUFFER {
        desc.Layout = D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE;
    }
    desc.Alignment = 0;
    desc
}

struct Mapping {
    resource: ID3D12Resource,
    heap: ID3D12Heap,
    tiles: Arc<[u32]>,
    chunks: Chunks,
    count: u32,
}
unsafe impl Send for Mapping {}

static MAPPINGS: Mutex<Vec<Mapping>> = Mutex::new(Vec::new());
static MAPPINGS_DUE: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct TileRanges {
    flags: Vec<D3D12_TILE_RANGE_FLAGS>,
    starts: Vec<u32>,
    counts: Vec<u32>,
}

impl TileRanges {
    /// The runs of `tiles` that lie in the heap of tiles `[from, to)`, by its own numbers, and the
    /// ones between them, skipped: a call maps tiles of one heap. `false`: none lie there.
    fn fill(&mut self, tiles: &[u32], from: u32, to: u32) -> bool {
        self.flags.clear();
        self.starts.clear();
        self.counts.clear();
        let here = |t: u32| (from..to).contains(&t);
        let mut any = false;
        for run in tiles.chunk_by(|&a, &b| if here(a) { here(b) && a + 1 == b } else { !here(b) }) {
            let lies = here(run[0]);
            any |= lies;
            self.flags.push(if lies { D3D12_TILE_RANGE_FLAG_NONE } else { D3D12_TILE_RANGE_FLAG_SKIP });
            self.starts.push(if lies { run[0] - from } else { 0 });
            self.counts.push(run.len() as u32);
        }
        any
    }
}

#[cfg(test)]
fn ranges(tiles: &[u32]) -> TileRanges {
    let mut out = TileRanges::default();
    out.fill(tiles, 0, u32::MAX);
    out
}

pub(crate) fn map(resource: &ID3D12Resource, heap: &ID3D12Heap, tiles: &TileMap) -> bool {
    let Some(host) = crate::host::host() else { return false };
    let mut count = 0u32;
    unsafe { host.device.GetResourceTiling(resource, Some(&mut count), None, None, None, 0, std::ptr::null_mut()) };
    if !tiles.takes(count) || !hold(resource, heap) {
        COUNT[MORE_TILES].fetch_add(1, Relaxed);
        return false;
    }
    let mapping = Mapping { resource: resource.clone(), heap: heap.clone(), tiles: tiles.tiles.clone(), chunks: tiles.chunks.clone(), count };
    MAPPINGS.lock().unwrap_or_else(|e| e.into_inner()).push(mapping);
    MAPPINGS_DUE.store(true, Release);
    true
}

/// A heap a layout took over ([`take_spare`]), to be filled with zeros as a
/// new one is: its textures are read as such before the title writes them.
struct Wipe(Vec<ID3D12Heap>);
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Wipe {}
static WIPES: Mutex<Vec<Wipe>> = Mutex::new(Vec::new());

/// What a wipe's list uses, until its fence is reached.
struct Wiping {
    fence: ID3D12Fence,
    _list: (ID3D12GraphicsCommandList, ID3D12CommandAllocator),
    _buffers: Vec<ID3D12Resource>,
}
// SAFETY: as above.
unsafe impl Send for Wiping {}
static WIPING: Mutex<Vec<Wiping>> = Mutex::new(Vec::new());
static WIPING_ANY: AtomicBool = AtomicBool::new(false);

/// The zeros copied from: made anew by the runtime, so zero.
const ZEROS: u64 = 16 << 20;

/// Fills `heaps` with zeros on the graphics queue, ahead of what is sent next.
fn wipe(host: &crate::host::Host, heaps: &[ID3D12Heap]) -> windows::core::Result<Wiping> {
    // SAFETY: plain calls on live objects; what the list uses is kept until its fence is reached.
    unsafe {
        let mut zeros: Option<ID3D12Resource> = None;
        host.device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &buffer_desc(ZEROS),
            D3D12_RESOURCE_STATE_COMMON,
            None,
            &mut zeros,
        )?;
        let gone = || windows::core::Error::from(windows::Win32::Foundation::E_POINTER);
        let zeros = zeros.ok_or_else(gone)?;
        let allocator: ID3D12CommandAllocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList = host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
        let mut buffers = Vec::with_capacity(heaps.len() + 1);
        for heap in heaps {
            let bytes = heap.GetDesc().SizeInBytes;
            let mut whole: Option<ID3D12Resource> = None;
            host.device.CreatePlacedResource(heap, 0, &buffer_desc(bytes), D3D12_RESOURCE_STATE_COMMON, None, &mut whole)?;
            let whole = whole.ok_or_else(gone)?;
            for at in (0..bytes).step_by(ZEROS as usize) {
                list.CopyBufferRegion(&whole, at, &zeros, 0, ZEROS.min(bytes - at));
            }
            buffers.push(whole);
        }
        buffers.push(zeros);
        list.Close()?;
        let fence: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let mut signalled = Ok(());
        host.tiles_send(false, |queue| {
            queue.ExecuteCommandLists(&[Some(windows::core::Interface::cast(&list).expect("a list is a list"))]);
            signalled = queue.Signal(&fence, 1);
        });
        signalled?;
        Ok(Wiping { fence, _list: (list, allocator), _buffers: buffers })
    }
}

pub(crate) fn send(host: &crate::host::Host) {
    if WIPING_ANY.load(Relaxed) {
        let mut wiping = WIPING.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: plain queries of fences of ours.
        wiping.retain(|w| unsafe { w.fence.GetCompletedValue() } == 0);
        WIPING_ANY.store(!wiping.is_empty(), Relaxed);
    }
    if !MAPPINGS_DUE.swap(false, Acquire) {
        return;
    }
    let wipes = std::mem::take(&mut *WIPES.lock().unwrap_or_else(|e| e.into_inner()));
    for Wipe(heaps) in wipes {
        match wipe(host, &heaps) {
            Ok(w) => {
                WIPING.lock().unwrap_or_else(|e| e.into_inner()).push(w);
                WIPING_ANY.store(true, Relaxed);
            }
            Err(e) => tracing::warn!(error = %e, "alias pool: the heap taken over could not be filled with zeros"),
        }
    }
    let mappings = std::mem::take(&mut *MAPPINGS.lock().unwrap_or_else(|e| e.into_inner()));
    if mappings.is_empty() {
        return;
    }
    host.tiles_send(false, |queue| {
        let mut batch = TileRanges::default();
        for (m, heap, from, to) in mappings.iter().flat_map(|m| {
            let own = std::iter::once((m, &m.heap, 0, m.chunks.tiles));
            own.chain(m.chunks.heaps.iter().zip(0u32..).map(move |(heap, n)| {
                let from = m.chunks.tiles + n * CHUNK_TILES;
                (m, heap, from, from + CHUNK_TILES)
            }))
        }) {
            if !batch.fill(&m.tiles[..m.count as usize], from, to) {
                continue;
            }
            let first = [D3D12_TILED_RESOURCE_COORDINATE::default()];
            let size = [D3D12_TILE_REGION_SIZE { NumTiles: m.count, UseBox: false.into(), ..Default::default() }];
            unsafe {
                queue.UpdateTileMappings(
                    &m.resource,
                    1,
                    Some(first.as_ptr()),
                    Some(size.as_ptr()),
                    heap,
                    batch.starts.len() as u32,
                    Some(batch.flags.as_ptr()),
                    Some(batch.starts.as_ptr()),
                    Some(batch.counts.as_ptr()),
                    D3D12_TILE_MAPPING_FLAG_NONE,
                );
            }
        }
    });
    host.geometry_tiles_sent();
    crate::host::retire(mappings);
}


fn tiled_gate_with(one_heap: bool, share_pool: bool, tier: i32, amd: bool, wine: bool, forced: Option<bool>) -> bool {
    if !one_heap || !share_pool || tier < D3D12_TILED_RESOURCES_TIER_2.0 {
        return false;
    }
    match forced {
        Some(on) => on,
        None => !amd && !wine,
    }
}

fn tiled_gate(one_heap: bool, share_pool: bool, tier: i32, amd: bool, wine: bool) -> bool {
    let forced = vcrr_core::switch::told("VCRR_ALIAS_TILED");
    tiled_gate_with(one_heap, share_pool, tier, amd, wine, forced)
}

fn whole_in_tiles(desc: &D3D12_RESOURCE_DESC, tier: i32) -> bool {
    desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER
        || (desc.Flags & D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL).0 != 0
        || (desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE3D && tier < D3D12_TILED_RESOURCES_TIER_3.0)
}

fn isolate(
    descs: &[D3D12_RESOURCE_DESC],
    sizes: &[u64],
    pages_of: &[Vec<[usize; 2]>],
    covered: &[Vec<bool>],
    shares: &mut [Vec<bool>],
) -> usize {
    let cover = |i: usize| Cover { pages: &pages_of[i], covered: &covered[i], host: sizes[i] };
    keep_apart(descs, sizes, shares, |i, j| !fully_overlapping(&cover(i), &cover(j)))
}

/// The textures of one page. Each is given memory of its own: sharing saves next to nothing, and
/// costs a clear at every discard. The title takes two of these, the lighting's tiles (14x8 at
/// 1712x960), into use by a discard into the layout shaders read and reads what it wrote before:
/// given zeros there, every tile was lit wrong, a blue haze over the scene with the leaves gone.
fn small_textures(descs: &[D3D12_RESOURCE_DESC], sizes: &[u64]) -> Vec<bool> {
    descs.iter().zip(sizes).map(|(d, &size)| d.Dimension != D3D12_RESOURCE_DIMENSION_BUFFER && size <= PAGE as u64).collect()
}

/// Gives a member of each pair of HDR textures of different formats that overlap in part memory of
/// its own: the smaller, largest pairs first. A pair one of which is apart already is settled, so
/// that a texture is not taken out for the sake of one that no longer shares with it; each taken
/// out costs the card its whole size.
fn keep_apart(
    descs: &[D3D12_RESOURCE_DESC],
    sizes: &[u64],
    shares: &mut [Vec<bool>],
    partial: impl Fn(usize, usize) -> bool,
) -> usize {
    let n = descs.len();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if shares[i][j] && cross_format_hdr(&descs[i], &descs[j]) && partial(i, j) {
                pairs.push((i, j));
            }
        }
    }
    pairs.sort_by_key(|&(i, j)| (std::cmp::Reverse(sizes[i].min(sizes[j])), i, j));
    let mut apart = 0;
    for (i, j) in pairs {
        if !shares[i][j] {
            continue;
        }
        let out = if sizes[i] <= sizes[j] { i } else { j };
        for k in 0..n {
            shares[out][k] = false;
            shares[k][out] = false;
        }
        apart += 1;
    }
    apart
}

/// The RGBA8 colour targets of the title's G-buffer (`crate::gbuffer`): it binds five of one size
/// at once, so the RGBA8 render targets of every size there are five of, down to half the area of
/// the largest: the pool holds a second set a few columns wider than the one the scene is drawn
/// into (1728 beside 1712), and kept apart alone it left the real one shared. Where the pool has
/// such a set of the very size the layer gave the title to draw the scene at (`drawn`), it is that
/// one alone: the other is another 120 MB at 1280x720. The title has no
/// more use for them once the scene is lit and takes their memory for other textures; Ray
/// Reconstruction reads its guides from them at the upscale, after that. With the reflections
/// traced at full resolution those textures cover the guides, and every surface turned into a
/// mirror. The same goes for what the water and glass guides read then (`crate::rrwater`,
/// `crate::rrglass`), the water's depth, the rays' distances and words and the glass layer: every
/// writable texture of the scene's size in their formats. Overwritten, they put a water surface
/// over the whole picture. And for the small integers the scene's passes keep for each pixel
/// (R8_UINT, R16_UINT), which the raw reflections still need: with the layout a 960x608 render size
/// gets, no opaque surface had reflections, chrome was black and paint was dull.
fn guide_targets(descs: &[D3D12_RESOURCE_DESC], drawn: Option<(u64, u32)>) -> Vec<bool> {
    let target = |d: &D3D12_RESOURCE_DESC| {
        d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && (d.Flags & D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET).0 != 0
            && matches!(d.Format, DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB)
            && (d.DepthOrArraySize, d.MipLevels, d.SampleDesc.Count) == (1, 1, 1)
    };
    let mut sizes: HashMap<(u64, u32), usize> = HashMap::new();
    for d in descs.iter().filter(|d| target(d)) {
        *sizes.entry((d.Width, d.Height)).or_default() += 1;
    }
    let area = |w: u64, h: u32| w * u64::from(h);
    let largest = sizes.iter().filter(|&(_, &n)| n >= 5).map(|(&(w, h), _)| area(w, h)).max().unwrap_or(0);
    let drawn = drawn.filter(|size| sizes.get(size).is_some_and(|&n| n >= 5));
    let scene = |d: &D3D12_RESOURCE_DESC| match drawn {
        Some(size) => (d.Width, d.Height) == size,
        None => sizes.get(&(d.Width, d.Height)).is_some_and(|&n| n >= 5) && area(d.Width, d.Height) * 2 >= largest,
    };
    let writable = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL;
    let of_a_surface = |d: &D3D12_RESOURCE_DESC| {
        d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && (d.Flags & writable).0 != 0
            && matches!(
                d.Format,
                DXGI_FORMAT_R32_TYPELESS
                    | DXGI_FORMAT_R32_FLOAT
                    | DXGI_FORMAT_R32_UINT
                    | DXGI_FORMAT_D32_FLOAT
                    | DXGI_FORMAT_R16G16_FLOAT
                    | DXGI_FORMAT_R16G16_TYPELESS
                    | DXGI_FORMAT_R32G32_UINT
                    | DXGI_FORMAT_R32G32_TYPELESS
                    | DXGI_FORMAT_R8_UINT
                    | DXGI_FORMAT_R16_UINT
            )
    };
    descs.iter().map(|d| scene(d) && (target(d) || of_a_surface(d))).collect()
}

fn cross_format_hdr(a: &D3D12_RESOURCE_DESC, b: &D3D12_RESOURCE_DESC) -> bool {
    let rw = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    let hdr_rw = |d: &D3D12_RESOURCE_DESC| {
        d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
            && (d.Flags & rw).0 != 0
            && matches!(d.Format, DXGI_FORMAT_R11G11B10_FLOAT | DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R32G32B32A32_FLOAT)
    };
    a.Format != b.Format && hdr_rw(a) && hdr_rw(b)
}

struct Cover<'a> {
    pages: &'a [[usize; 2]],
    covered: &'a [bool],
    host: u64,
}

fn fully_overlapping(a: &Cover, b: &Cover) -> bool {
    let whole = |c: &Cover| {
        c.covered.len() == c.pages.len() && c.covered.iter().all(|&on| on) && c.host == c.pages.len() as u64 * PAGE as u64
    };
    a.pages == b.pages && whole(a) && whole(b)
}

fn partly_shared(a: &[u32], b: &[u32]) -> bool {
    a != b && a.iter().any(|t| b.contains(t))
}

fn partly_placed((heap_a, at_a, size_a): (usize, u64, u64), (heap_b, at_b, size_b): (usize, u64, u64)) -> bool {
    heap_a == heap_b && (at_a, size_a) != (at_b, size_b) && at_a < at_b + size_b && at_b < at_a + size_a
}

type Span = ([usize; 2], usize, usize);

fn covered_pages(pages: &[[usize; 2]], spans: &[Span]) -> Vec<bool> {
    pages.iter().map(|&page| spans.iter().any(|&(p, lo, hi)| p == page && lo == 0 && hi == PAGE)).collect()
}

fn common_bytes(spans: &[&[Span]]) -> Vec<Vec<u64>> {
    let n = spans.len();
    let mut on_page: HashMap<[usize; 2], Vec<(usize, usize, usize)>> = HashMap::new();
    for (i, its) in spans.iter().enumerate() {
        for &(page, lo, hi) in its.iter() {
            on_page.entry(page).or_default().push((i, lo, hi));
        }
    }
    let mut common = vec![vec![0u64; n]; n];
    for there in on_page.values() {
        for &(i, a0, a1) in there {
            for &(j, b0, b1) in there {
                if i != j && a1.min(b1) > a0.max(b0) {
                    common[i][j] += (a1.min(b1) - a0.max(b0)) as u64;
                }
            }
        }
    }
    common
}

struct Tiles<'a> {
    whole: &'a [bool],
    pages_of: &'a [Vec<[usize; 2]>],
    covered: &'a [Vec<bool>],
    shares: &'a [Vec<bool>],
    budget: &'a [Vec<u32>],
}

struct TileHeap {
    on: Vec<Vec<usize>>,
    keyed: HashMap<[usize; 2], Vec<usize>>,
    used: Vec<Vec<u32>>,
}

impl TileHeap {
    fn joins(&self, t: usize, i: usize, rules: &Tiles, more: &HashMap<usize, u32>) -> bool {
        self.on[t].iter().all(|&j| {
            j != i && rules.shares[i][j] && self.used[i][j] + more.get(&j).copied().unwrap_or(0) < rules.budget[i][j]
        })
    }

    fn join(&mut self, t: usize, i: usize) {
        for k in 0..self.on[t].len() {
            let j = self.on[t][k];
            self.used[i][j] += 1;
            self.used[j][i] += 1;
        }
        self.on[t].push(i);
    }

    fn fresh(&mut self, i: usize, page: Option<[usize; 2]>) -> usize {
        self.on.push(vec![i]);
        let t = self.on.len() - 1;
        if let Some(page) = page {
            self.keyed.entry(page).or_default().push(t);
        }
        t
    }
}

fn tile_layout(sizes: &[(u64, u64)], rules: &Tiles) -> (Vec<u64>, Vec<Option<Vec<u32>>>, u64) {
    let tile = PAGE as u64;
    let n = sizes.len();
    let tiles_of = |i: usize| sizes[i].0.div_ceil(tile) as usize;
    let shared_page = |i: usize, k: usize| rules.pages_of[i].get(k).copied().filter(|_| rules.covered[i].get(k) == Some(&true));
    let mut heap = TileHeap { on: Vec::new(), keyed: HashMap::new(), used: vec![vec![0; n]; n] };
    let mut offsets = vec![0u64; n];
    let mut wholes: Vec<usize> = (0..n).filter(|&i| rules.whole[i]).collect();
    wholes.sort_by_key(|&i| (std::cmp::Reverse(sizes[i].0), i));
    for i in wholes {
        let (count, step) = (tiles_of(i), (sizes[i].1 / tile).max(1) as usize);
        let takes = |heap: &TileHeap, at: usize| {
            let mut more: HashMap<usize, u32> = HashMap::new();
            (0..count).all(|k| {
                let t = at + k;
                if heap.on.get(t).is_none_or(Vec::is_empty) {
                    return true;
                }
                let joins = shared_page(i, k).is_some_and(|p| heap.keyed.get(&p).is_some_and(|ts| ts.contains(&t)))
                    && heap.joins(t, i, rules, &more);
                if joins {
                    for &j in &heap.on[t] {
                        *more.entry(j).or_default() += 1;
                    }
                }
                joins
            })
        };
        let mut at = 0;
        while !takes(&heap, at) {
            at += step;
        }
        if heap.on.len() < at + count {
            heap.on.resize(at + count, Vec::new());
        }
        for k in 0..count {
            let t = at + k;
            if heap.on[t].is_empty() {
                heap.on[t].push(i);
                if let Some(page) = shared_page(i, k) {
                    heap.keyed.entry(page).or_default().push(t);
                }
            } else {
                heap.join(t, i);
            }
        }
        offsets[i] = at as u64 * tile;
    }
    let mut maps: Vec<Option<Vec<u32>>> = vec![None; n];
    let none = HashMap::new();
    for i in (0..n).filter(|&i| !rules.whole[i]) {
        let mut map = Vec::with_capacity(tiles_of(i));
        for k in 0..tiles_of(i) {
            let page = shared_page(i, k);
            let found = page.and_then(|p| heap.keyed.get(&p)?.iter().copied().find(|&t| heap.joins(t, i, rules, &none)));
            let t = match found {
                Some(t) => {
                    heap.join(t, i);
                    t
                }
                None => heap.fresh(i, page),
            };
            map.push(t as u32);
        }
        maps[i] = Some(map);
    }
    (offsets, maps, heap.on.len() as u64)
}

enum Why {
    Busy,
    NoHeap,
    /// The card has room for a host copy each.
    Room,
}

/// Which heap a resource of `desc` goes in on a host whose heaps hold one
/// kind: targets, other textures, buffers.
fn kind(desc: &D3D12_RESOURCE_DESC) -> usize {
    if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
        2
    } else if (desc.Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)).0 != 0 {
        0
    } else {
        1
    }
}

/// The layout of reservation `range`, the pool's `placement`th, for
/// `members` (module comment).
/// A tiled layout's heap is a multiple of this, so that the next layout,
/// a few megabytes more or less for the same settings, fits into it.
const TILED_HEAP_STEP: u64 = 64 << 20;

/// Which of the replaced layouts' heaps (tiled, heaps, bytes of the first)
/// a tiled layout of `needed` bytes takes over: the newest with room and
/// not a quarter of it left over.
fn pick_spare(replaced: impl DoubleEndedIterator<Item = (bool, usize, u64)> + ExactSizeIterator, needed: u64) -> Option<usize> {
    replaced
        .enumerate()
        .rev()
        .find(|&(_, (tiled, heaps, bytes))| tiled && heaps == 1 && bytes >= needed && bytes - needed <= bytes / 4)
        .map(|(i, _)| i)
}

/// The heap of a layout the title replaced, for the layout made now, and
/// zeros put into it before the first tiles of it are mapped ([`send`]).
///
/// The heap goes on being held by views of the layout before for a while.
/// A second one beside it is 1.2 GB more than an 8 GB card has: Windows
/// moves what the card works with into the PC's memory and does not bring
/// it back, and three frames a second stayed long after the old heap was
/// freed. The title is done with the old layout (it freed the reservation),
/// so its memory can be the new one's; what still shows an old texture
/// keeps an object with tiles, not memory.
fn take_spare(replaced: &mut Vec<Replaced>, needed: u64, all_tiles: u32) -> Option<(ID3D12Heap, Vec<ID3D12Heap>)> {
    // SAFETY: plain queries of live heaps.
    let bytes = |r: &Replaced| r.heaps.first().map_or(0, |heap| unsafe { heap.GetDesc() }.SizeInBytes);
    let at = pick_spare(replaced.iter().map(|r| (r.tiled, r.heaps.len(), bytes(r))).collect::<Vec<_>>().into_iter(), needed)?;
    let Replaced { mut heaps, mut chunks, .. } = replaced.remove(at);
    let heap = heaps.pop()?;
    // SAFETY: plain query of a live heap.
    let first_tiles = u32::try_from(unsafe { heap.GetDesc() }.SizeInBytes / PAGE as u64).unwrap_or(u32::MAX);
    trim_chunks(&heap, &mut chunks, needed_chunks(all_tiles, first_tiles));
    let all = std::iter::once(&heap).chain(&chunks).cloned().collect();
    WIPES.lock().unwrap_or_else(|e| e.into_inner()).push(Wipe(all));
    MAPPINGS_DUE.store(true, Release);
    Some((heap, chunks))
}

fn lay_out(
    members: &BTreeMap<usize, Member>,
    range: (usize, usize),
    placement: u64,
    spare: impl FnOnce(u64, u32) -> Option<(ID3D12Heap, Vec<ID3D12Heap>)>,
) -> Result<Layout, Why> {
    let host = crate::host::host().ok_or(Why::NoHeap)?;
    let pages = crate::regions::pool_pages(range.0, range.1).ok_or(Why::Busy)?;
    // (The pages come in address order.)
    let under = |from: usize, to: usize| {
        let first = pages.partition_point(|p| p.0 < from & !(PAGE - 1));
        pages[first..].iter().take_while(move |p| p.0 < to).map(|p| p.1)
    };
    struct One {
        address: usize,
        desc: D3D12_RESOURCE_DESC,
        size: u64,
        alignment: u64,
        heap: usize,
        /// Console byte span and per-page sub-ranges.
        bytes: u64,
        spans: Vec<Span>,
    }
    let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS::default();
    // SAFETY: a plain query into a structure of the size given.
    let one_heap = unsafe {
        host.device.CheckFeatureSupport(
            D3D12_FEATURE_D3D12_OPTIONS,
            (&raw mut options).cast(),
            size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS>() as u32,
        )
    }
    .is_ok()
        && options.ResourceHeapTier.0 >= D3D12_RESOURCE_HEAP_TIER_2.0;
    let tier = options.TiledResourcesTier.0;
    let tiled = tiled_gate(one_heap, crate::cardmem::share_pool(), tier, host.is_amd(), crate::host::on_wine());
    let mut ones: Vec<One> = Vec::new();
    let mut by_page: HashMap<[usize; 2], Vec<usize>> = HashMap::new();
    let mut pages_of: Vec<Vec<[usize; 2]>> = Vec::new();
    for (&address, m) in members.range(range.0..range.1) {
        // One the title gave no pages has no memory of the pool's.
        let mut its: Vec<[usize; 2]> = Vec::new();
        for page in under(address, m.end) {
            if !its.contains(&page) {
                its.push(page);
            }
        }
        if its.is_empty() {
            continue;
        }
        let (size, alignment) = if m.desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
            (m.desc.Width.next_multiple_of(PAGE as u64), PAGE as u64)
        } else {
            // SAFETY: a plain query on a live device.
            let info = unsafe { host.device.GetResourceAllocationInfo(0, &[m.desc]) };
            if info.SizeInBytes == u64::MAX || info.Alignment == 0 {
                continue;
            }
            // What it takes made castable, where the host says: no less
            // than that.
            let castable = castable_info(host, &m.desc, &m.casts);
            let in_tiles = if tiled && !whole_in_tiles(&m.desc, tier) { tiled_size(host, &m.desc) } else { None };
            (
                info.SizeInBytes.max(castable.map_or(0, |c| c.0)).max(in_tiles.unwrap_or(0)),
                info.Alignment.max(castable.map_or(0, |c| c.1)).max(PAGE as u64),
            )
        };
        for &page in &its {
            by_page.entry(page).or_default().push(ones.len());
        }
        pages_of.push(its);
        let first = pages.partition_point(|p| p.0 < address & !(PAGE - 1));
        let spans = pages[first..]
            .iter()
            .take_while(|p| p.0 < m.end)
            .map(|p| (p.1, address.max(p.0) - p.0, m.end.min(p.0 + PAGE) - p.0))
            .collect();
        ones.push(One {
            address,
            desc: m.desc,
            size,
            alignment,
            heap: if one_heap { 0 } else { kind(&m.desc) },
            bytes: (m.end - address) as u64,
            spans,
        });
    }
    let own: u64 = ones.iter().map(|o| o.size).sum();
    let budget = crate::cardmem::figures().map(|f| f.budget);
    let said = format!(
        "alias pool: {} members, {} MB with memory of their own each ({}% of the card's budget of {} MB)",
        ones.len(),
        own >> 20,
        (u128::from(own) * 100).checked_div(u128::from(budget.unwrap_or(0))).unwrap_or(0),
        budget.unwrap_or(0) >> 20,
    );
    let Some(why) = crate::cardmem::share_pool_of(own, budget) else {
        tracing::info!("{said}: not shared, the card has room for it");
        return Err(Why::Room);
    };
    let mut shares: Vec<Vec<bool>> = vec![vec![false; ones.len()]; ones.len()];
    for there in by_page.values() {
        for &i in there {
            for &j in there {
                shares[i][j] = i != j;
            }
        }
    }
    let descs: Vec<D3D12_RESOURCE_DESC> = ones.iter().map(|o| o.desc).collect();
    let sizes: Vec<u64> = ones.iter().map(|o| o.size).collect();
    let covered: Vec<Vec<bool>> = ones.iter().zip(&pages_of).map(|(o, pages)| covered_pages(pages, &o.spans)).collect();
    if crate::rrraw::on() {
        let guides = guide_targets(&descs, crate::dlss::scene_size());
        let (mut count, mut bytes) = (0usize, 0u64);
        for i in (0..ones.len()).filter(|&i| guides[i]) {
            (count, bytes) = (count + 1, bytes + sizes[i]);
            for j in 0..ones.len() {
                shares[i][j] = false;
                shares[j][i] = false;
            }
        }
        tracing::info!(count, mb = bytes >> 20, "alias pool: what Ray Reconstruction's guides are read from kept apart");
    }
    let small = small_textures(&descs, &sizes);
    let mut count = 0usize;
    for i in (0..ones.len()).filter(|&i| small[i]) {
        count += 1;
        for j in 0..ones.len() {
            shares[i][j] = false;
            shares[j][i] = false;
        }
    }
    tracing::info!(count, kb = (count * PAGE) >> 10, "alias pool: textures of one page kept apart");
    let mut isolated = isolate(&descs, &sizes, &pages_of, &covered, &mut shares);
    // Alias-pool overlap guard: two alias-pool members
    // that share a console physical page usually overlap on only part of their bytes,
    // and the title reads retained bytes from the non-overlapping part even across an
    // UNDEFINED barrier. Allowing arbitrary host overlap overwrote those bytes and
    // produced bright red/blue/purple outlines along water edges and silhouettes over
    // water. Limit host overlap to each pair's common console bytes scaled to host size.
    let max_overlap: Option<Vec<Vec<u64>>> = alias_overlap_limit().then(|| {
        let spans: Vec<&[Span]> = ones.iter().map(|o| o.spans.as_slice()).collect();
        let common = common_bytes(&spans);
        let mut allowed = vec![vec![0u64; ones.len()]; ones.len()];
        for i in 0..ones.len() {
            for j in 0..ones.len() {
                if shares[i][j] {
                    allowed[i][j] = allowed_overlap(common[i][j], ones[i].bytes, ones[i].size, ones[j].bytes, ones[j].size);
                }
            }
        }
        allowed
    });
    let heaps_n = if one_heap { 1 } else { 3 };
    let (offsets, placed, baseline_held, maps, all_tiles) = loop {
        let laid = if tiled {
            let whole: Vec<bool> = ones.iter().map(|o| whole_in_tiles(&o.desc, tier)).collect();
            let sized: Vec<(u64, u64)> = ones.iter().map(|o| (o.size, o.alignment)).collect();
            let budget: Vec<Vec<u32>> = match &max_overlap {
                Some(allowed) => allowed
                    .iter()
                    .map(|row| row.iter().map(|&b| u32::try_from(b / PAGE as u64).unwrap_or(u32::MAX)).collect())
                    .collect(),
                None => vec![vec![u32::MAX; ones.len()]; ones.len()],
            };
            let rules = Tiles { whole: &whole, pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
            let (offsets, maps, top) = tile_layout(&sized, &rules);
            let mut placed: Vec<(u64, u64, usize)> =
                (0..ones.len()).filter(|&i| whole[i]).map(|i| (offsets[i], offsets[i] + ones[i].size, i)).collect();
            // At least a tile, for a heap to hold the others.
            placed.push((0, PAGE as u64, usize::MAX));
            (offsets, vec![placed], own, maps, top as u32)
        } else {
            let items: Vec<(u64, u64, usize, usize)> = ones.iter().map(|o| (o.size, o.alignment, o.heap, o.address)).collect();
            let (offsets, placed, held) = pack_alias_heaps(&items, &shares, max_overlap.as_deref(), heaps_n);
            (offsets, placed, held, vec![None; ones.len()], 0)
        };
        let (offsets, maps) = (&laid.0, &laid.3);
        let more = keep_apart(&descs, &sizes, &mut shares, |i, j| match (&maps[i], &maps[j]) {
            (Some(a), Some(b)) => partly_shared(a, b),
            (None, None) => partly_placed((ones[i].heap, offsets[i], sizes[i]), (ones[j].heap, offsets[j], sizes[j])),
            _ => false,
        });
        if more == 0 {
            break laid;
        }
        isolated += more;
    };
    if isolated != 0 {
        tracing::info!(isolated, tiled, "alias pool: kept partially overlapping cross-format HDR textures apart");
    }
    let tile_maps: Vec<Option<TileMap>> = maps
        .into_iter()
        .enumerate()
        .map(|(i, map)| {
            let exact = (0..ones.len()).any(|j| shares[i][j] && cross_format_hdr(&descs[i], &descs[j]));
            map.map(|tiles| TileMap { tiles: tiles.into(), exact, chunks: Chunks::default() })
        })
        .collect();
    let flags: [D3D12_HEAP_FLAGS; 3] = if one_heap {
        [D3D12_HEAP_FLAG_NONE; 3]
    } else {
        [D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES, D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS]
    };
    let mut heaps: Vec<ID3D12Heap> = Vec::new();
    let mut held = 0u64;
    let mut spare = Some(spare).filter(|_| tiled && one_heap);
    let mut again = false;
    let (mut slots, mut chunks) = (Slots::default(), Chunks::default());
    for (n, there) in placed.iter().enumerate() {
        let top = there.iter().map(|p| p.1).max().unwrap_or(0).max(PAGE as u64).next_multiple_of(PAGE as u64);
        let alignment = there.iter().map(|p| ones.get(p.2).map_or(PAGE as u64, |o| o.alignment)).max().unwrap_or(PAGE as u64);
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: top.next_multiple_of(if tiled { alignment.max(TILED_HEAP_STEP) } else { alignment }),
            Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            Alignment: alignment,
            Flags: flags[n],
        };
        if tiled {
            slots = Slots::new((top / PAGE as u64) as u32, all_tiles);
        }
        if let Some((heap, more)) = spare.take().and_then(|spare| spare(top, all_tiles)) {
            again = true;
            chunks.heaps = more;
            // SAFETY: a plain query of a live heap.
            held += unsafe { heap.GetDesc() }.SizeInBytes;
            heaps.push(heap);
            continue;
        }
        let mut heap: Option<ID3D12Heap> = None;
        // SAFETY: plain creation.
        let made = unsafe { host.device.CreateHeap(&desc, &mut heap) };
        let Some(heap) = made.as_ref().ok().and(heap) else {
            tracing::warn!(
                error = ?made.err(),
                bytes = desc.SizeInBytes,
                "alias pool: no heap for its host copies: each gets memory of its own"
            );
            return Err(Why::NoHeap);
        };
        crate::hostmem::heap(crate::hostmem::Pool::AliasPool, &heap);
        crate::residency::set_heap(&host.device, &heap, crate::residency::Priority::Critical);
        crate::host::name(&heap, || format!("the alias pool {:#x}+{:#x}, heap {n}", range.0, range.1 - range.0));
        held += desc.SizeInBytes;
        heaps.push(heap);
    }
    if tiled {
        chunks.tiles = u32::try_from(held / PAGE as u64).unwrap_or(u32::MAX);
        let past = u64::from(all_tiles.saturating_sub(chunks.tiles)) * PAGE as u64;
        tracing::info!("alias pool: up to {} MB more for its textures, as they are made", past >> 20);
    }
    COUNT[LAID_OUT].fetch_add(1, Relaxed);
    LAST[0].store(ones.len() as u64, Relaxed);
    LAST[1].store(own, Relaxed);
    LAST[2].store(held, Relaxed);
    let saved_mb = baseline_held.saturating_sub(held) >> 20;
    tracing::info!(
        "{said}: shared in {} MB of {} heap(s) of {}{} (baseline {} MB, saved {} MB), {why}",
        held >> 20,
        heaps.len(),
        if tiled { "tiles" } else { "placed resources" },
        if again { ", the placement's before" } else { "" },
        baseline_held >> 20,
        saved_mb,
    );
    let alone = sharing_with_none(&shares);
    let places = ones
        .iter()
        .zip(tile_maps)
        .enumerate()
        .map(|(i, (o, tiles))| (o.address, Place { heap: o.heap, offset: offsets[i], desc: o.desc, tiles, alone: alone[i] }))
        .collect();
    Ok(Layout { range, placement, heaps, tiled, slots, chunks, places })
}

/// Evaluates one deterministic placement `(order, max_overlap_fit)` for
/// `items = [(size, alignment, heap, tie_key)]` under the strict overlap rule
/// (`i` and `j` may overlap iff `shares[i][j]` and the overlap does not exceed
/// `max_overlap[i][j]` when bounded), returning `(offsets, placed, total_heap_bytes)`.
fn pack_one_order(
    items: &[(u64, u64, usize, usize)],
    shares: &[Vec<bool>],
    max_overlap: Option<&[Vec<u64>]>,
    heaps_n: usize,
    order: &[usize],
    max_overlap_fit: bool,
) -> (Vec<u64>, Vec<Vec<(u64, u64, usize)>>, u64) {
    let mut placed: Vec<Vec<(u64, u64, usize)>> = vec![Vec::new(); heaps_n];
    let mut ends: Vec<Vec<u64>> = vec![vec![0]; heaps_n];
    let mut heap_top: Vec<u64> = vec![0; heaps_n];
    let mut offsets = vec![0u64; items.len()];
    for &i in order {
        let (size, alignment, heap, _) = items[i];
        let there = &mut placed[heap];
        let cur_top = heap_top[heap];
        let at = if !max_overlap_fit {
            ends[heap]
                .iter()
                .map(|&end| end.next_multiple_of(alignment))
                .find(|&at| {
                    there.iter().all(|&(from, to, j)| {
                        if to <= at || from >= at + size {
                            return true;
                        }
                        if !shares[i][j] {
                            return false;
                        }
                        match max_overlap {
                            Some(lim) => to.min(at + size) - from.max(at) <= lim[i][j],
                            None => true,
                        }
                    })
                })
                .unwrap_or(0)
        } else {
            let mut best: Option<(u64, u64, u64)> = None;
            let mut last_at = u64::MAX;
            for &end in &ends[heap] {
                let at = end.next_multiple_of(alignment);
                if at == last_at {
                    continue;
                }
                last_at = at;
                let end_at = at + size;
                let mut valid = true;
                let mut overlap = 0u64;
                for &(from, to, j) in there.iter() {
                    if to <= at || from >= end_at {
                        continue;
                    }
                    if !shares[i][j] {
                        valid = false;
                        break;
                    }
                    let ov = to.min(end_at) - from.max(at);
                    if let Some(lim) = max_overlap
                        && ov > lim[i][j]
                    {
                        valid = false;
                        break;
                    }
                    overlap += ov;
                }
                if !valid {
                    continue;
                }
                let new_top = cur_top.max(end_at);
                let better = match best {
                    None => true,
                    Some((b_top, b_ov, b_at)) => {
                        new_top < b_top
                            || (new_top == b_top && (overlap > b_ov || (overlap == b_ov && at < b_at)))
                    }
                };
                if better {
                    best = Some((new_top, overlap, at));
                }
            }
            best.map_or(0, |(_, _, at)| at)
        };
        offsets[i] = at;
        let end = at + size;
        there.push((at, end, i));
        heap_top[heap] = heap_top[heap].max(end);
        let ends = &mut ends[heap];
        if let Err(spot) = ends.binary_search(&end) {
            ends.insert(spot, end);
        }
    }
    let total_bytes: u64 = placed
        .iter()
        .map(|there| {
            let top = there
                .iter()
                .map(|p| p.1)
                .max()
                .unwrap_or(0)
                .max(PAGE as u64)
                .next_multiple_of(PAGE as u64);
            let align = there
                .iter()
                .map(|p| items[p.2].1)
                .max()
                .unwrap_or(PAGE as u64);
            top.next_multiple_of(align)
        })
        .sum();
    (offsets, placed, total_bytes)
}

/// Packs alias-pool members across several fast deterministic orderings and
/// overlap-fit heuristics, returning the smallest valid layout alongside the
/// original greedy baseline's total byte size.
fn pack_alias_heaps(
    items: &[(u64, u64, usize, usize)],
    shares: &[Vec<bool>],
    max_overlap: Option<&[Vec<u64>]>,
    heaps_n: usize,
) -> (Vec<u64>, Vec<Vec<(u64, u64, usize)>>, u64) {
    let n = items.len();
    let mut size_order: Vec<usize> = (0..n).collect();
    size_order.sort_by_key(|&i| (std::cmp::Reverse(items[i].0), items[i].3));

    let baseline = pack_one_order(items, shares, max_overlap, heaps_n, &size_order, false);
    let baseline_bytes = baseline.2;
    if n <= 2 {
        return (baseline.0, baseline.1, baseline_bytes);
    }

    let mut conflict_weight = vec![0u64; n];
    let mut conflict_degree = vec![0u64; n];
    let mut sharing_degree = vec![0usize; n];
    for i in 0..n {
        let mut cw = 0u64;
        let mut cd = 0u64;
        let mut sd = 0usize;
        for j in 0..n {
            if i == j || items[i].2 != items[j].2 {
                continue;
            }
            let can_overlap = shares[i][j] && max_overlap.is_none_or(|lim| lim[i][j] > 0);
            if can_overlap {
                sd += 1;
            } else {
                cw = cw.saturating_add(items[j].0);
                cd += 1;
            }
        }
        conflict_weight[i] = cw;
        conflict_degree[i] = cd;
        sharing_degree[i] = sd;
    }

    let mut cw_order: Vec<usize> = (0..n).collect();
    cw_order.sort_by_key(|&i| (std::cmp::Reverse(conflict_weight[i]), std::cmp::Reverse(items[i].0), items[i].3));

    let mut pinned_order: Vec<usize> = (0..n).collect();
    pinned_order.sort_by_key(|&i| (sharing_degree[i], std::cmp::Reverse(items[i].0), items[i].3));

    let mut prod_order: Vec<usize> = (0..n).collect();
    prod_order.sort_by_key(|&i| (std::cmp::Reverse(items[i].0.saturating_mul(conflict_degree[i] + 1)), items[i].3));

    let mut best = baseline;
    for (order, max_ov) in [
        (&size_order, true),
        (&cw_order, false),
        (&cw_order, true),
        (&pinned_order, false),
        (&pinned_order, true),
        (&prod_order, true),
    ] {
        let cand = pack_one_order(items, shares, max_overlap, heaps_n, order, max_ov);
        if cand.2 < best.2 {
            best = cand;
        }
    }
    (best.0, best.1, baseline_bytes)
}

/// Whether alias-pool host overlaps are bounded to each pair's common console bytes
/// (`VCRR_ALIAS_OVERLAP_LIMIT`: unset or anything but `0` is on).
fn alias_overlap_limit() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VCRR_ALIAS_OVERLAP_LIMIT")
            .is_none_or(|v| v.to_str().map(str::trim) != Some("0"));
        tracing::info!(on, "alias pool: common-byte overlap limit (VCRR_ALIAS_OVERLAP_LIMIT)");
        on
    })
}

/// Maximum host byte overlap allowed between two alias-pool members that share `common`
/// console bytes, scaled to the smaller of each member's host size fraction.
fn allowed_overlap(common: u64, bytes_a: u64, size_a: u64, bytes_b: u64, size_b: u64) -> u64 {
    let scaled = |bytes: u64, size: u64| {
        (common.min(bytes) as u128 * size as u128 / bytes.max(1) as u128) as u64
    };
    scaled(bytes_a, size_a).min(scaled(bytes_b, size_b))
}

/// The size and alignment of a texture of `desc` made castable to `casts`,
/// where there are any and the host has the call that says.
fn castable_info(host: &crate::host::Host, desc: &D3D12_RESOURCE_DESC, casts: &[u32]) -> Option<(u64, u64)> {
    use windows::Win32::Graphics::Direct3D12::{D3D12_MIP_REGION, D3D12_RESOURCE_DESC1, ID3D12Device12};
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
    use windows::core::Interface;
    if casts.is_empty() {
        return None;
    }
    let device: ID3D12Device12 = host.device.cast().ok()?;
    let desc1 = D3D12_RESOURCE_DESC1 {
        Dimension: desc.Dimension,
        Alignment: desc.Alignment,
        Width: desc.Width,
        Height: desc.Height,
        DepthOrArraySize: desc.DepthOrArraySize,
        MipLevels: desc.MipLevels,
        Format: desc.Format,
        SampleDesc: desc.SampleDesc,
        Layout: desc.Layout,
        Flags: desc.Flags,
        SamplerFeedbackMipRegion: D3D12_MIP_REGION::default(),
    };
    let formats: Vec<DXGI_FORMAT> = casts.iter().map(|&f| DXGI_FORMAT(f as i32)).collect();
    let (count, list) = (formats.len() as u32, formats.as_ptr());
    // SAFETY: one description, its one list of `count` formats.
    let info = unsafe { device.GetResourceAllocationInfo3(0, 1, &desc1, Some(&count), Some(&list), None) };
    (info.SizeInBytes != u64::MAX && info.Alignment != 0).then_some((info.SizeInBytes, info.Alignment))
}

/// The diagnostics report's line.
#[cfg(feature = "diagnostics")]
pub(crate) fn report() {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].load(Relaxed));
    let members = state().as_ref().map_or(0, |s| s.members.len());
    tracing::debug!(
        "memory of the alias pool, shared on the host (on: {}): {members} title objects in it now; layouts made {}, the last \
         of {} members, {} MB with memory of its own each, {} MB in its heaps; host copies placed in a heap since the start: \
         {} textures, {} buffers; made with memory of their own: {} not in the layout (made after it), {} of another \
         description than laid out, {} whose placement the host refused (each expected 0); layouts put off because the \
         pages' table was busy {}, heaps refused {}, reserved copies with more tiles than laid out {}",
        u8::from(crate::cardmem::share_pool()),
        c[LAID_OUT],
        LAST[0].load(Relaxed),
        LAST[1].load(Relaxed) >> 20,
        LAST[2].load(Relaxed) >> 20,
        c[PLACED_TEXTURES],
        c[PLACED_BUFFERS],
        c[LATE],
        c[UNLIKE],
        c[REFUSED],
        c[BUSY],
        c[NO_HEAP],
        c[MORE_TILES],
    );
}

#[cfg(test)]
mod tests {
    use super::{PAGE, allowed_overlap, pack_alias_heaps};

    #[test]
    fn textures_of_one_page_get_memory_of_their_own() {
        use super::*;
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8_UINT, DXGI_FORMAT_UNKNOWN};
        let of = |dimension, format| D3D12_RESOURCE_DESC { Dimension: dimension, Format: format, ..Default::default() };
        let page = PAGE as u64;
        // The lighting's tiles in both formats, a texture of two pages, and a buffer of one.
        let descs = [
            of(D3D12_RESOURCE_DIMENSION_TEXTURE2D, DXGI_FORMAT_R32_UINT),
            of(D3D12_RESOURCE_DIMENSION_TEXTURE2D, DXGI_FORMAT_R8_UINT),
            of(D3D12_RESOURCE_DIMENSION_TEXTURE2D, DXGI_FORMAT_R32_UINT),
            of(D3D12_RESOURCE_DIMENSION_BUFFER, DXGI_FORMAT_UNKNOWN),
        ];
        assert_eq!(small_textures(&descs, &[page, page, 2 * page, page]), [true, true, false, false]);
    }

    #[test]
    fn a_pair_settled_by_an_earlier_one_takes_no_second_texture_out() {
        use super::*;
        let of = |format| D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Format: format,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        // The middle one conflicts with both others, which are of one format. Taken out for the
        // larger pair, it settles the smaller, and the smallest stays shared.
        let descs = [of(DXGI_FORMAT_R16G16B16A16_FLOAT), of(DXGI_FORMAT_R11G11B10_FLOAT), of(DXGI_FORMAT_R16G16B16A16_FLOAT)];
        let mut shares: Vec<Vec<bool>> = (0..3).map(|i| (0..3).map(|j| i != j).collect()).collect();
        assert_eq!(keep_apart(&descs, &[8, 4, 2], &mut shares, |_, _| true), 1);
        assert_eq!(sharing_with_none(&shares), [false, true, false]);
        assert!(shares[0][2] && shares[2][0]);
        assert_eq!(keep_apart(&descs, &[8, 4, 2], &mut shares, |_, _| true), 0);
    }

    #[test]
    fn a_member_kept_apart_is_alone_and_the_ones_it_shared_with_are_not() {
        // 0 and 1 share, 2 was kept apart from both.
        let shares = [vec![false, true, false], vec![true, false, false], vec![false; 3]];
        assert_eq!(super::sharing_with_none(&shares), [false, false, true]);
    }

    #[test]
    fn allowed_overlap_scales_common_console_bytes_to_host_size() {
        assert_eq!(allowed_overlap(1 << 20, 4 << 20, 4 << 20, 2 << 20, 3 << 20), 1 << 20);
        assert_eq!(allowed_overlap(0, 4 << 20, 4 << 20, 2 << 20, 2 << 20), 0);
        assert_eq!(allowed_overlap(2 << 20, 4 << 20, 4 << 20, 2 << 20, 2 << 20), 2 << 20);
    }

    #[test]
    fn multi_order_packer_respects_sharing_alignment_and_beats_or_matches_greedy() {
        let m = PAGE as u64;
        let items = vec![
            (4 * m, m, 0, 0x1000),
            (3 * m, m, 0, 0x2000),
            (3 * m, m, 0, 0x3000),
            (3 * m, m, 0, 0x4000),
            (3 * m, m, 0, 0x5000),
        ];
        let mut shares = vec![vec![false; 5]; 5];
        for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 4), (3, 4)] {
            shares[a][b] = true;
            shares[b][a] = true;
        }
        let (offsets, placed, baseline) = pack_alias_heaps(&items, &shares, None, 1);
        let packed_top = placed[0].iter().map(|p| p.1).max().unwrap_or(0);
        assert!(packed_top <= baseline, "packed {packed_top} exceeded baseline {baseline}");
        for &(a_from, a_to, i) in &placed[0] {
            assert_eq!(offsets[i], a_from);
            assert_eq!(a_from % items[i].1, 0);
            for &(b_from, b_to, j) in &placed[0] {
                if i != j && a_from < b_to && b_from < a_to {
                    assert!(shares[i][j], "non-sharing items {i} and {j} overlapped");
                }
            }
        }
    }
}

#[cfg(test)]
mod tiled_tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_FLAG_NONE, D3D12_TILED_RESOURCES_TIER_1};
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT};

    const T: u64 = PAGE as u64;

    /// A tile no texture made has takes no memory; one that two of them share is the same memory
    /// for both, and what the first heap has over is given before a chunk is.
    #[test]
    fn tiles_are_given_memory_as_their_textures_are_made() {
        let (heap, whole) = (12, 10);
        let mut slots = Slots::new(whole, 2000);
        assert_eq!((slots.take(&[3, 9]), slots.chunks(heap)), (vec![3, 9], 0));
        assert_eq!((slots.take(&[4, 700, 701]), slots.chunks(heap)), (vec![4, 10, 11], 0));
        assert_eq!((slots.take(&[1999, 701, 40]), slots.chunks(heap)), (vec![12, 11, 13], 1));
        assert_eq!(slots.take(&[700, 40, 1999]), [10, 13, 12]);
        let more: Vec<u32> = (100..100 + CHUNK_TILES - 2).collect();
        assert_eq!((slots.take(&more).last(), slots.chunks(heap)), (Some(&(heap + CHUNK_TILES - 1)), 1));
        assert_eq!((slots.take(&[1000]), slots.chunks(heap)), (vec![heap + CHUNK_TILES], 2));
    }

    /// Tiles in several heaps are mapped by a call for each heap, which skips the others' tiles.
    #[test]
    fn each_heap_maps_its_own_tiles_and_skips_the_others() {
        let tiles = [6, 7, 270, 271, 8, 5, 12];
        let mut own = TileRanges::default();
        let flags = |r: &TileRanges| r.flags.iter().map(|f| f.0).collect::<Vec<_>>();
        let (none, skip) = (D3D12_TILE_RANGE_FLAG_NONE.0, D3D12_TILE_RANGE_FLAG_SKIP.0);
        assert!(own.fill(&tiles, 0, 12));
        assert_eq!((flags(&own), &own.starts[..], &own.counts[..]), (vec![none, skip, none, none, skip], &[6, 0, 8, 5, 0][..], &[2, 2, 1, 1, 1][..]));
        assert!(own.fill(&tiles, 12, 268));
        assert_eq!((flags(&own), &own.starts[..], &own.counts[..]), (vec![skip, none], &[0, 0][..], &[6, 1][..]));
        assert!(own.fill(&tiles, 268, 524));
        assert_eq!((flags(&own), &own.starts[..], &own.counts[..]), (vec![skip, none, skip], &[0, 2, 0][..], &[2, 2, 3][..]));
        assert!(!own.fill(&tiles, 524, 780));
    }

    fn xorshift(seed: u64) -> impl FnMut(u64) -> u64 {
        let mut seed = seed;
        move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        }
    }

    fn tiles_of_layout(sizes: &[(u64, u64)], whole: &[bool], offsets: &[u64], maps: &[Option<Vec<u32>>], top: u64) -> Vec<Vec<usize>> {
        let mut on: Vec<Vec<usize>> = vec![Vec::new(); top as usize];
        for i in 0..sizes.len() {
            if whole[i] {
                for t in offsets[i] / T..(offsets[i] + sizes[i].0).div_ceil(T) {
                    on[t as usize].push(i);
                }
            } else {
                for &t in maps[i].as_ref().expect("a tiled member's map") {
                    on[t as usize].push(i);
                }
            }
        }
        on
    }

    fn assert_tiles_shared_only_by_sharers(on: &[Vec<usize>], shares: &[Vec<bool>]) {
        for there in on {
            for &i in there {
                for &j in there {
                    assert!(i == j || shares[i][j], "members {i} and {j} share nothing yet lie on one tile");
                }
            }
        }
    }

    fn shares_of(pages_of: &[Vec<[usize; 2]>]) -> Vec<Vec<bool>> {
        let n = pages_of.len();
        (0..n).map(|i| (0..n).map(|j| i != j && pages_of[i].iter().any(|p| pages_of[j].contains(p))).collect()).collect()
    }

    fn covered_all(pages_of: &[Vec<[usize; 2]>]) -> Vec<Vec<bool>> {
        pages_of.iter().map(|pages| vec![true; pages.len()]).collect()
    }

    fn unbounded(n: usize) -> Vec<Vec<u32>> {
        vec![vec![u32::MAX; n]; n]
    }

    fn layout(
        sizes: &[(u64, u64)],
        whole: &[bool],
        pages_of: &[Vec<[usize; 2]>],
        shares: &[Vec<bool>],
    ) -> (Vec<u64>, Vec<Option<Vec<u32>>>, u64) {
        let (covered, budget) = (covered_all(pages_of), unbounded(sizes.len()));
        tile_layout(sizes, &Tiles { whole, pages_of, covered: &covered, shares, budget: &budget })
    }

    fn assert_shared_tiles_hold_a_page_all_cover(
        on: &[Vec<usize>],
        pages_of: &[Vec<[usize; 2]>],
        covered: &[Vec<bool>],
    ) {
        let covers = |m: usize, p: &[usize; 2]| pages_of[m].iter().zip(&covered[m]).any(|(q, &full)| full && q == p);
        for there in on.iter().filter(|there| there.len() > 1) {
            assert!(
                pages_of[there[0]].iter().any(|p| there.iter().all(|&m| covers(m, p))),
                "a shared tile holds members with no fully covered common page: {there:?}"
            );
        }
    }

    fn pair_tiles(on: &[Vec<usize>], i: usize, j: usize) -> u32 {
        on.iter().filter(|there| there.contains(&i) && there.contains(&j)).count() as u32
    }

    #[test]
    fn tiled_gate_needs_a_shared_pool_one_heap_tier_two_and_neither_amd_nor_wine() {
        let tier2 = D3D12_TILED_RESOURCES_TIER_2.0;
        let tier3 = D3D12_TILED_RESOURCES_TIER_3.0;
        let tier1 = D3D12_TILED_RESOURCES_TIER_1.0;
        assert!(tiled_gate(true, true, tier2, false, false));
        assert!(tiled_gate(true, true, tier3, false, false));
        for (one_heap, share, tier, amd, wine) in [
            (false, true, tier2, false, false),
            (true, false, tier2, false, false),
            (true, false, tier3, false, false),
            (true, true, tier1, false, false),
            (true, true, tier2, true, false),
            (true, true, tier2, false, true),
            (false, false, tier1, true, true),
        ] {
            assert!(!tiled_gate(one_heap, share, tier, amd, wine), "{one_heap} {share} {tier} {amd} {wine}");
        }
    }

    #[test]
    fn a_resources_tiles_go_to_the_heap_in_runs() {
        let short = ranges(&[4, 5, 6, 0, 1, 9]);
        assert_eq!(short.starts, [4, 0, 9]);
        assert_eq!(short.counts, [3, 2, 1]);
        for tiles in [&[][..], &[7, 7], &[9, 3, 4, 3, 0, 6, 8, 9, 10], &[u32::MAX - 1, 0]] {
            let runs = ranges(tiles);
            assert_eq!(runs.starts.len(), runs.counts.len());
            let mapped: Vec<u32> =
                runs.starts.iter().zip(&runs.counts).flat_map(|(&start, &count)| (0..count).map(move |k| start + k)).collect();
            assert_eq!(mapped, tiles);
        }
    }

    #[test]
    fn tile_batch_reuses_storage_without_carrying_mapped_ranges_into_unmaps() {
        let mut batch = TileRanges::default();
        batch.fill(&[0, 1, 2, 7, 8, 20, 30, 31, 40, 41, 42, 43], 0, u32::MAX);
        assert_eq!(batch.starts, [0, 7, 20, 30, 40]);
        assert_eq!(batch.counts, [3, 2, 1, 2, 4]);
        let (starts, counts) = (batch.starts.as_ptr(), batch.counts.as_ptr());
        batch.fill(&[17, 18], 0, u32::MAX);
        assert_eq!((batch.starts.as_ptr(), batch.counts.as_ptr()), (starts, counts));
        assert_eq!(batch.starts, [17]);
        assert_eq!(batch.counts, [2]);
        batch.fill(&[], 0, u32::MAX);
        assert!(batch.starts.is_empty() && batch.counts.is_empty());
    }

    #[test]
    fn a_reserved_texture_is_made_in_tiles_and_a_buffer_as_it_is() {
        let texture = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Alignment: 65536, ..Default::default() };
        assert_eq!(reserved_desc(&texture).Layout, D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE);
        assert_eq!(reserved_desc(&texture).Alignment, 0);
        let buffer = buffer_desc(1 << 16);
        assert_eq!(reserved_desc(&buffer).Layout, buffer.Layout);
    }

    #[test]
    fn buffers_depth_and_low_tier_volumes_are_placed_whole_in_the_tile_heap() {
        let tier2 = D3D12_TILED_RESOURCES_TIER_2.0;
        let tier3 = D3D12_TILED_RESOURCES_TIER_3.0;
        let color = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let depth = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, ..color };
        let volume = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D, ..color };
        assert!(!whole_in_tiles(&color, tier2));
        assert!(whole_in_tiles(&buffer_desc(1 << 20), tier3));
        assert!(whole_in_tiles(&depth, tier3));
        assert!(whole_in_tiles(&volume, tier2));
        assert!(!whole_in_tiles(&volume, tier3));
    }

    #[test]
    fn a_heap_tile_holds_only_members_that_share_a_page() {
        let page = |n: usize| [1, n];
        let sizes = [(2 * T, T), (3 * T, T), (T, T)];
        let whole = [true, false, false];
        let pages_of = vec![vec![page(1), page(2)], vec![page(1)], vec![page(3)]];
        let mut shares = vec![vec![false; 3]; 3];
        shares[0][1] = true;
        shares[1][0] = true;
        let (offsets, maps, top) = layout(&sizes, &whole, &pages_of, &shares);
        assert_eq!(offsets[0], 0);
        assert!(maps[0].is_none());
        assert_eq!(maps[1].as_deref(), Some(&[0, 2, 3][..]));
        assert_eq!(maps[2].as_deref(), Some(&[4][..]));
        assert_eq!(top, 5);
        assert_tiles_shared_only_by_sharers(&tiles_of_layout(&sizes, &whole, &offsets, &maps, top), &shares);
    }

    #[test]
    fn random_pools_never_put_members_that_share_nothing_on_one_tile() {
        let mut rnd = xorshift(0x2545_f491_4f6c_dd1d);
        for _ in 0..200 {
            let n = 2 + rnd(30) as usize;
            let pool = 4 + rnd(60) as usize;
            let mut sizes = Vec::new();
            let mut whole = Vec::new();
            let mut pages_of: Vec<Vec<[usize; 2]>> = Vec::new();
            for _ in 0..n {
                let mut its: Vec<[usize; 2]> = Vec::new();
                for _ in 0..1 + rnd(8) {
                    let page = [0, rnd(pool as u64) as usize];
                    if !its.contains(&page) {
                        its.push(page);
                    }
                }
                let tiles = (its.len() as u64 + rnd(4)).saturating_sub(1).max(1);
                sizes.push((tiles * T, T << rnd(2)));
                whole.push(rnd(4) == 0);
                pages_of.push(its);
            }
            let shares = shares_of(&pages_of);
            let covered: Vec<Vec<bool>> = pages_of.iter().map(|pages| pages.iter().map(|_| rnd(3) != 0).collect()).collect();
            let budget: Vec<Vec<u32>> = (0..n).map(|_| (0..n).map(|_| rnd(4) as u32).collect()).collect();
            let budget: Vec<Vec<u32>> = (0..n).map(|i| (0..n).map(|j| budget[i.min(j)][i.max(j)]).collect()).collect();
            let rules = Tiles { whole: &whole, pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
            let (offsets, maps, top) = tile_layout(&sizes, &rules);
            for i in 0..n {
                if whole[i] {
                    assert!(maps[i].is_none());
                    assert_eq!(offsets[i] % sizes[i].1, 0);
                } else {
                    let map = maps[i].as_ref().expect("a tiled member's map");
                    assert_eq!(map.len() as u64, sizes[i].0 / T);
                    let mut seen = map.clone();
                    seen.sort_unstable();
                    seen.dedup();
                    assert_eq!(seen.len(), map.len());
                }
            }
            let on = tiles_of_layout(&sizes, &whole, &offsets, &maps, top);
            assert_tiles_shared_only_by_sharers(&on, &shares);
            assert_shared_tiles_hold_a_page_all_cover(&on, &pages_of, &covered);
            for i in 0..n {
                for j in (i + 1)..n {
                    assert!(pair_tiles(&on, i, j) <= budget[i][j], "members {i} and {j} share more tiles than their bytes allow");
                }
            }
        }
    }

    #[test]
    fn overflow_tiles_never_alias_and_a_whole_member_joins_only_its_own_page() {
        let page = |n: usize| [1, n];
        let sizes = [(2 * T, T), (3 * T, T), (T, T), (2 * T, T)];
        let whole = [true, false, false, true];
        let pages_of = vec![vec![page(1), page(2)], vec![page(1)], vec![page(3)], vec![page(2), page(1)]];
        let shares = shares_of(&pages_of);
        let (offsets, maps, top) = layout(&sizes, &whole, &pages_of, &shares);
        assert_eq!(offsets[0], 0);
        assert_eq!(offsets[3], T, "a whole member lands only where its own pages are");
        let m1 = maps[1].as_ref().expect("member 1's map");
        assert_eq!(m1[0], 0);
        assert!(m1[1..].iter().all(|&t| t >= 3), "overflow tiles are fresh: {m1:?}");
        let on = tiles_of_layout(&sizes, &whole, &offsets, &maps, top);
        assert_eq!(on[1], [0, 3]);
        assert_eq!(on[2], [3]);
        assert_shared_tiles_hold_a_page_all_cover(&on, &pages_of, &covered_all(&pages_of));
        assert_eq!(top, 6);
    }

    #[test]
    fn members_on_disjoint_bytes_of_one_page_never_share_its_tile() {
        let p = [4, 9];
        let half = PAGE / 2;
        let spans: [Vec<Span>; 2] = [vec![(p, 0, half)], vec![(p, half, PAGE)]];
        let pages_of = vec![vec![p], vec![p]];
        let shares = shares_of(&pages_of);
        assert!(shares[0][1], "both lie on one page");
        let covered: Vec<Vec<bool>> = pages_of.iter().zip(&spans).map(|(pages, its)| covered_pages(pages, its)).collect();
        assert_eq!(covered, [[false], [false]]);
        let common = common_bytes(&[&spans[0], &spans[1]]);
        assert_eq!(common[0][1], 0);
        let allowed = allowed_overlap(common[0][1], half as u64, T, half as u64, T);
        let budget = vec![vec![0, (allowed / T) as u32], vec![(allowed / T) as u32, 0]];
        let sizes = [(T, T), (T, T)];
        for (covered, budget) in [(covered.clone(), budget.clone()), (covered_all(&pages_of), budget), (covered, unbounded(2))] {
            let rules = Tiles { whole: &[false, false], pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
            let (_, maps, top) = tile_layout(&sizes, &rules);
            assert_ne!(maps[0], maps[1], "disjoint bytes of one page got one host tile");
            assert_eq!(top, 2);
        }
        let full: [Vec<Span>; 2] = [vec![(p, 0, PAGE)], vec![(p, 0, PAGE)]];
        let covered: Vec<Vec<bool>> = pages_of.iter().zip(&full).map(|(pages, its)| covered_pages(pages, its)).collect();
        let common = common_bytes(&[&full[0], &full[1]]);
        let both = (allowed_overlap(common[0][1], T, T, T, T) / T) as u32;
        let budget = vec![vec![0, both], vec![both, 0]];
        let rules = Tiles { whole: &[false, false], pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
        let (_, maps, top) = tile_layout(&sizes, &rules);
        assert_eq!((maps[0].as_deref(), maps[1].as_deref(), top), (Some(&[0][..]), Some(&[0][..]), 1));
    }

    #[test]
    fn detached_tiled_partner_gets_disjoint_tiles_when_shares_cleared() {
        let sizes = [(4 * T, T), (2 * T, T)];
        let whole = [false, false];
        let pages_of = vec![vec![[0, 0], [0, 1], [0, 2], [0, 3]], Vec::new()];
        let shares = vec![vec![false; 2]; 2];
        let (_, maps, top) = layout(&sizes, &whole, &pages_of, &shares);
        let a = maps[0].as_ref().expect("a's map");
        let b = maps[1].as_ref().expect("b's map");
        assert_eq!((a.len(), b.len()), (4, 2));
        assert!(b.iter().all(|t| !a.contains(t)), "incompatible pair must not share tiles: {a:?} vs {b:?}");
        assert_eq!(top, 6);
    }

    fn texture(format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT, flags: windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Format: format, Flags: flags, ..Default::default() }
    }

    #[test]
    fn the_guide_targets_are_the_scene_sized_sets_of_five_rgba8_render_targets() {
        let of = |format, flags, width, height| {
            let mut d = texture(format, flags);
            (d.Width, d.Height) = (width, height);
            d.DepthOrArraySize = 1;
            d.MipLevels = 1;
            d.SampleDesc.Count = 1;
            d
        };
        let rt = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
        let mut descs = vec![of(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, rt, 1712, 960)];
        descs.extend((0..4).map(|_| of(DXGI_FORMAT_R8G8B8A8_UNORM, rt, 1712, 960)));
        // Not the scene's: a smaller set, a lone larger target, an HDR target, a storage texture.
        descs.extend((0..6).map(|_| of(DXGI_FORMAT_R8G8B8A8_UNORM, rt, 856, 480)));
        descs.push(of(DXGI_FORMAT_R8G8B8A8_UNORM, rt, 2560, 1440));
        descs.push(of(DXGI_FORMAT_R11G11B10_FLOAT, rt, 1712, 960));
        descs.push(of(DXGI_FORMAT_R8G8B8A8_UNORM, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, 1712, 960));
        let guides = guide_targets(&descs, None);
        assert!(guides[..5].iter().all(|&g| g) && guides[5..].iter().all(|&g| !g));
        assert!(guide_targets(&descs[1..5], None).iter().all(|&g| !g), "four are not the G-buffer");
        // What the water and glass guides read: of the scene's size only, and only what is written.
        let uav = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        let late = [
            (DXGI_FORMAT_R32_TYPELESS, D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL),
            (DXGI_FORMAT_R16G16_FLOAT, uav),
            (DXGI_FORMAT_R32_UINT, uav),
            (DXGI_FORMAT_R32G32_UINT, uav),
            // What the reflections of opaque surfaces need.
            (DXGI_FORMAT_R8_UINT, rt),
            (DXGI_FORMAT_R16_UINT, rt),
        ];
        let mut with = descs.clone();
        with.extend(late.map(|(format, flags)| of(format, flags, 1712, 960)));
        assert!(guide_targets(&with, None)[descs.len()..].iter().all(|&g| g));
        let mut other = descs.clone();
        other.extend(late.map(|(format, flags)| of(format, flags, 856, 480)));
        other.push(of(DXGI_FORMAT_R32_UINT, D3D12_RESOURCE_FLAG_NONE, 1712, 960));
        assert!(guide_targets(&other, None)[descs.len()..].iter().all(|&g| !g));
        // A set a few columns wider beside it: the scene is drawn into the narrower one.
        let n = descs.len();
        descs.extend((0..6).map(|_| of(DXGI_FORMAT_R8G8B8A8_UNORM, rt, 1728, 960)));
        let guides = guide_targets(&descs, None);
        assert!(guides[..5].iter().chain(&guides[n..]).all(|&g| g) && guides[5..n].iter().all(|&g| !g));
        // The size the scene is drawn at is known: that set alone, and none given up for a size no set has.
        let known = guide_targets(&descs, Some((1712, 960)));
        assert!(known[..5].iter().all(|&g| g) && known[5..].iter().all(|&g| !g));
        assert_eq!(guide_targets(&descs, Some((1280, 720))), guides);
    }

    #[test]
    fn only_cross_format_writable_hdr_2d_pairs_are_kept_from_partial_overlap() {
        let storage = texture(DXGI_FORMAT_R32G32B32A32_FLOAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        let target = texture(DXGI_FORMAT_R11G11B10_FLOAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS | D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        let hdr16 = texture(DXGI_FORMAT_R16G16B16A16_FLOAT, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET);
        assert!(cross_format_hdr(&storage, &target) && cross_format_hdr(&target, &storage));
        assert!(cross_format_hdr(&hdr16, &target));
        assert!(!cross_format_hdr(&hdr16, &hdr16));
        let volume = D3D12_RESOURCE_DESC { Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D, ..target };
        let r8 = D3D12_RESOURCE_DESC { Format: DXGI_FORMAT_R8_UNORM, ..target };
        let sampled = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_NONE, ..target };
        for other in [r8, sampled, volume] {
            assert!(!cross_format_hdr(&hdr16, &other) && !cross_format_hdr(&other, &hdr16));
        }
    }

    #[test]
    fn a_full_overlap_is_the_same_whole_pages_in_the_same_order_over_as_many_host_tiles() {
        let cover = |pages: &'static [[usize; 2]], covered: &'static [bool], host: u64| Cover { pages, covered, host };
        let both = cover(&[[0, 0], [0, 1]], &[true, true], 2 * T);
        assert!(fully_overlapping(&both, &cover(&[[0, 0], [0, 1]], &[true, true], 2 * T)));
        assert!(!fully_overlapping(&both, &cover(&[[0, 1], [0, 0]], &[true, true], 2 * T)), "another page order");
        assert!(!fully_overlapping(&both, &cover(&[[0, 0], [0, 1]], &[true, false], 2 * T)), "a half page");
        assert!(!fully_overlapping(&cover(&[[0, 0], [0, 1]], &[true, false], 2 * T), &both));
        assert!(!fully_overlapping(&both, &cover(&[[0, 0], [0, 1]], &[true, true], 3 * T)), "a host tile past the pages");
        assert!(!fully_overlapping(&cover(&[[0, 0], [0, 1]], &[true, true], 3 * T), &cover(&[[0, 0], [0, 1]], &[true, true], 3 * T)));
        assert!(!fully_overlapping(&both, &cover(&[[0, 0]], &[true], T)));
    }

    #[test]
    fn a_half_page_each_way_keeps_cross_format_hdr_members_from_every_tile() {
        let descs = vec![rw_texture(DXGI_FORMAT_R16G16B16A16_FLOAT), rw_texture(DXGI_FORMAT_R11G11B10_FLOAT)];
        let half = PAGE / 2;
        let (p0, p1) = ([5, 0], [5, 1]);
        let spans: [Vec<Span>; 2] = [vec![(p0, 0, PAGE), (p1, 0, half)], vec![(p1, half, PAGE), (p0, 0, PAGE)]];
        let pages_of = vec![vec![p0, p1], vec![p1, p0]];
        let covered: Vec<Vec<bool>> = pages_of.iter().zip(&spans).map(|(pages, its)| covered_pages(pages, its)).collect();
        assert_eq!(covered, vec![vec![true, false], vec![false, true]]);
        let sizes = vec![2 * T, 2 * T];
        let mut shares = shares_of(&pages_of);
        assert!(shares[0][1]);
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered, &mut shares), 1);
        assert!(!shares[0][1] && !shares[1][0]);
        let sized: Vec<(u64, u64)> = sizes.iter().map(|&s| (s, T)).collect();
        let rules = Tiles { whole: &[false, false], pages_of: &pages_of, covered: &covered, shares: &shares, budget: &unbounded(2) };
        let (_, maps, top) = tile_layout(&sized, &rules);
        let (a, b) = (maps[0].clone().expect("map"), maps[1].clone().expect("map"));
        assert_eq!(a.iter().filter(|t| b.contains(t)).count(), 0, "shared tiles: {a:?} {b:?}");
        assert_eq!(top, 4);
    }

    #[test]
    fn a_layout_that_splits_an_exact_hdr_pair_keeps_it_apart() {
        let descs = vec![
            texture(DXGI_FORMAT_R8_UNORM, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET),
            rw_texture(DXGI_FORMAT_R16G16B16A16_FLOAT),
            rw_texture(DXGI_FORMAT_R11G11B10_FLOAT),
        ];
        let (r8, a, b) = (0, 1, 2);
        let pages_of = vec![vec![[6, 0]], vec![[6, 0], [6, 1]], vec![[6, 0], [6, 1]]];
        let sizes = vec![T, 2 * T, 2 * T];
        let covered = covered_all(&pages_of);
        let mut shares = shares_of(&pages_of);
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered, &mut shares), 0, "the same whole pages over as many tiles");
        shares[r8][a] = false;
        shares[a][r8] = false;
        let sized: Vec<(u64, u64)> = sizes.iter().map(|&s| (s, T)).collect();
        let budget = unbounded(3);
        let rules = Tiles { whole: &[false; 3], pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
        let (_, maps, _) = tile_layout(&sized, &rules);
        let map = |i: usize| maps[i].clone().expect("map");
        assert!(partly_shared(&map(a), &map(b)), "B takes R8's tile for the first page: {:?} {:?}", map(a), map(b));
        let partial = |i: usize, j: usize| partly_shared(&map(i), &map(j));
        assert_eq!(keep_apart(&descs, &sizes, &mut shares, partial), 1);
        assert!(!shares[a][b] && !shares[b][a]);
        let rules = Tiles { whole: &[false; 3], pages_of: &pages_of, covered: &covered, shares: &shares, budget: &budget };
        let (_, maps, _) = tile_layout(&sized, &rules);
        let (ma, mb) = (maps[a].clone().expect("map"), maps[b].clone().expect("map"));
        assert!(ma.iter().all(|t| !mb.contains(t)), "{ma:?} {mb:?}");
        assert_eq!(keep_apart(&descs, &sizes, &mut shares, |i, j| partly_shared(maps[i].as_ref().unwrap(), maps[j].as_ref().unwrap())), 0);
        assert!(partly_placed((0, 0, 2 * T), (0, T, 2 * T)));
        assert!(!partly_placed((0, 0, 2 * T), (0, 0, 2 * T)), "the same bytes alias whole");
        assert!(!partly_placed((0, 0, 2 * T), (0, 2 * T, 2 * T)));
        assert!(!partly_placed((0, 0, 2 * T), (1, T, 2 * T)), "another heap");
    }

    #[test]
    fn an_exact_tile_map_takes_only_its_own_count() {
        let tiles: Arc<[u32]> = vec![4, 5, 6].into();
        let loose = TileMap { tiles: tiles.clone(), exact: false, chunks: Chunks::default() };
        let exact = TileMap { tiles, exact: true, chunks: Chunks::default() };
        assert!(!loose.takes(0) && loose.takes(2) && loose.takes(3) && !loose.takes(4));
        assert!(!exact.takes(0) && !exact.takes(2) && exact.takes(3) && !exact.takes(4));
    }

    struct Pool {
        descs: Vec<D3D12_RESOURCE_DESC>,
        sizes: Vec<u64>,
        pages_of: Vec<Vec<[usize; 2]>>,
    }

    const HDR16: usize = 0;
    const HDR11: usize = 1;
    const SAME16: usize = 2;
    const MASK: usize = 3;

    fn hdr_pool() -> Pool {
        let rw = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        let pages = |from: usize, to: usize| (from..to).map(|p| [0, p]).collect::<Vec<_>>();
        Pool {
            descs: vec![
                texture(DXGI_FORMAT_R16G16B16A16_FLOAT, rw),
                texture(DXGI_FORMAT_R11G11B10_FLOAT, rw),
                texture(DXGI_FORMAT_R16G16B16A16_FLOAT, rw),
                texture(DXGI_FORMAT_R8_UNORM, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET),
            ],
            sizes: vec![4 * T, 2 * T, 4 * T, 2 * T],
            pages_of: vec![pages(0, 4), pages(2, 4), pages(0, 4), pages(0, 2)],
        }
    }

    fn overlap(a: (u64, u64), b: (u64, u64)) -> bool {
        a.0 < b.1 && b.0 < a.1
    }

    #[test]
    fn hdr_cross_format_rw_pairs_never_partly_overlap_in_the_placed_packer() {
        let Pool { descs, sizes, pages_of } = hdr_pool();
        let mut shares = shares_of(&pages_of);
        assert!(shares[HDR16][HDR11] && shares[SAME16][HDR11]);
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered_all(&pages_of), &mut shares), 1);
        assert!(!shares[HDR16][HDR11] && !shares[HDR11][HDR16] && !shares[SAME16][HDR11]);
        assert!(shares[HDR16][SAME16] && shares[HDR16][MASK]);
        assert_eq!(pages_of[HDR11].len(), 2);
        let items: Vec<(u64, u64, usize, usize)> = sizes.iter().enumerate().map(|(i, &s)| (s, T, 0, i)).collect();
        for limit in [None, Some(vec![vec![u64::MAX; 4]; 4])] {
            let (offsets, _, _) = pack_alias_heaps(&items, &shares, limit.as_deref(), 1);
            let span = |i: usize| (offsets[i], offsets[i] + sizes[i]);
            assert!(!overlap(span(HDR16), span(HDR11)));
            assert!(!overlap(span(SAME16), span(HDR11)));
            assert!(overlap(span(HDR16), span(SAME16)), "an exact-match pair still aliases");
            assert!(overlap(span(HDR16), span(MASK)), "a non-HDR pair still aliases");
        }
    }

    #[test]
    fn hdr_cross_format_rw_pairs_never_partly_overlap_in_the_tiled_packer() {
        let Pool { descs, sizes, pages_of } = hdr_pool();
        let mut shares = shares_of(&pages_of);
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered_all(&pages_of), &mut shares), 1);
        assert_eq!(pages_of[HDR11].len(), 2);
        let sized: Vec<(u64, u64)> = sizes.iter().map(|&s| (s, T)).collect();
        let whole = [false; 4];
        let (offsets, maps, top) = layout(&sized, &whole, &pages_of, &shares);
        let map = |i: usize| maps[i].clone().expect("a tiled member's map");
        assert!(map(HDR11).iter().all(|t| !map(HDR16).contains(t) && !map(SAME16).contains(t)));
        assert_eq!(map(HDR16), map(SAME16), "an exact-match pair still aliases");
        assert!(map(MASK).iter().all(|t| map(HDR16).contains(t)), "a non-HDR pair still aliases");
        assert_eq!(top, 6);
        assert_tiles_shared_only_by_sharers(&tiles_of_layout(&sized, &whole, &offsets, &maps, top), &shares);
    }

    fn rw_texture(format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT) -> D3D12_RESOURCE_DESC {
        texture(format, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
    }

    #[test]
    fn two_hdr_members_kept_from_a_third_never_share_tiles_with_each_other() {
        let (a, b, c) = (0, 1, 2);
        let descs = vec![
            rw_texture(DXGI_FORMAT_R32G32B32A32_FLOAT),
            rw_texture(DXGI_FORMAT_R16G16B16A16_FLOAT),
            rw_texture(DXGI_FORMAT_R11G11B10_FLOAT),
        ];
        let page = |n: usize| [2, n];
        let pages_of = vec![vec![page(0), page(1), page(2), page(3)], vec![page(1), page(2)], vec![page(1), page(2)]];
        let sizes = vec![4 * T, 2 * T, 2 * T];
        let mut shares = shares_of(&pages_of);
        assert!(shares[b][c]);
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered_all(&pages_of), &mut shares), 2);
        assert_eq!(pages_of[b].len(), 2, "the console pages stay as the title gave them");
        assert!(!shares[a][b] && !shares[a][c] && !shares[b][c]);
        let sized: Vec<(u64, u64)> = sizes.iter().map(|&s| (s, T)).collect();
        let whole = [false; 3];
        let (offsets, maps, top) = layout(&sized, &whole, &pages_of, &shares);
        let map = |i: usize| maps[i].clone().expect("a tiled member's map");
        assert!(map(b).iter().all(|t| !map(c).contains(t)), "B and C share tiles: {:?} {:?}", map(b), map(c));
        assert!(map(b).iter().chain(&map(c)).all(|t| !map(a).contains(t)));
        assert_eq!(top, 8);
        assert_tiles_shared_only_by_sharers(&tiles_of_layout(&sized, &whole, &offsets, &maps, top), &shares);
    }

    #[test]
    fn equal_console_pages_over_unequal_host_tiles_keep_hdr_members_apart() {
        let descs = vec![rw_texture(DXGI_FORMAT_R16G16B16A16_FLOAT), rw_texture(DXGI_FORMAT_R11G11B10_FLOAT)];
        let pages_of = vec![vec![[3, 0], [3, 1]], vec![[3, 0], [3, 1]]];
        let mut shares = shares_of(&pages_of);
        assert_eq!(isolate(&descs, &[2 * T, 2 * T], &pages_of, &covered_all(&pages_of), &mut shares), 0, "equal pages and tiles alias");
        assert!(shares[0][1]);
        let sizes = vec![2 * T, 3 * T];
        assert_eq!(isolate(&descs, &sizes, &pages_of, &covered_all(&pages_of), &mut shares), 1);
        assert!(!shares[0][1] && !shares[1][0]);
        let sized: Vec<(u64, u64)> = sizes.iter().map(|&s| (s, T)).collect();
        let (_, maps, top) = layout(&sized, &[false, false], &pages_of, &shares);
        let (m0, m1) = (maps[0].clone().expect("map"), maps[1].clone().expect("map"));
        assert!(m0.iter().all(|t| !m1.contains(t)), "{m0:?} {m1:?}");
        assert_eq!(top, 5);
    }

    fn series_s_manifest() -> (Vec<(u64, u64)>, Vec<bool>, Vec<Vec<[usize; 2]>>) {
        const REGIONS: usize = 28;
        const REGION_PAGES: usize = 205;
        let mut rnd = xorshift(0x5e71_e5_0644);
        let mut sizes = Vec::new();
        let mut whole = Vec::new();
        let mut pages_of = Vec::new();
        for k in 0..644usize {
            let len = 8 + rnd(48) as usize;
            let start = (k % REGIONS) * REGION_PAGES + rnd((REGION_PAGES - len) as u64) as usize;
            let mut its: Vec<[usize; 2]> = (start..start + len).map(|p| [7, p]).collect();
            let cut = rnd(len as u64) as usize;
            its.rotate_left(cut);
            let extra = u64::from(k % 8 == 0);
            sizes.push(((len as u64 + extra) * T, T));
            whole.push(k % 16 == 0);
            pages_of.push(its);
        }
        (sizes, whole, pages_of)
    }

    #[test]
    fn a_644_member_series_s_manifest_packs_under_400_mb_in_tiles() {
        let (sizes, whole, pages_of) = series_s_manifest();
        let own: u64 = sizes.iter().map(|s| s.0).sum();
        assert!(own >= 1_057 << 20, "the manifest holds {} MB with memory of its own each", own >> 20);
        let shares = shares_of(&pages_of);
        let (offsets, maps, top) = layout(&sizes, &whole, &pages_of, &shares);
        let held = top * T;
        assert!(held < 400 << 20, "644 members took {} MB of tiles", held >> 20);
        assert_tiles_shared_only_by_sharers(&tiles_of_layout(&sizes, &whole, &offsets, &maps, top), &shares);
        for (i, map) in maps.iter().enumerate() {
            if let Some(map) = map {
                assert_eq!(map.len() as u64, sizes[i].0 / T);
            }
        }
    }
}

#[cfg(test)]
mod tiled_hardware_tests {
    use super::*;
    use std::mem::ManuallyDrop;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::core::Interface;

    const CHILD: &str = "VCRR_TEST_POOLHEAP_TILED_CHILD";
    const SIDE: u32 = 256;

    fn run_in_child(test: &str, debug: bool) -> bool {
        if std::env::var(CHILD).as_deref() == Ok(test) {
            return false;
        }
        let name = format!("poolheap::tiled_hardware_tests::{test}");
        let status = std::process::Command::new(std::env::current_exe().expect("test executable"))
            .args(["--exact", &name, "--ignored", "--test-threads=1", "--nocapture"])
            .env(CHILD, test)
            .env("VCRR_D3D12_DEBUG", if debug { "1" } else { "0" })
            .status()
            .expect("tiled alias pool test child");
        assert!(status.success(), "tiled alias pool test child: {test}: {status}");
        true
    }

    fn graphics_queue(host: &crate::host::Host) -> ID3D12CommandQueue {
        let mut queue = None;
        host.tiles_send(false, |q| queue = Some(q.clone()));
        queue.expect("the host's graphics queue")
    }

    fn finish(host: &crate::host::Host, queue: &ID3D12CommandQueue) {
        unsafe {
            let done: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).expect("CreateFence");
            queue.Signal(&done, 1).expect("Signal");
            let event = CreateEventW(None, false, false, None).expect("CreateEventW");
            done.SetEventOnCompletion(1, event).expect("SetEventOnCompletion");
            let waited = WaitForSingleObject(event, 10_000);
            let _ = CloseHandle(event);
            assert_eq!(waited, windows::Win32::Foundation::WAIT_OBJECT_0, "the queue never finished");
        }
    }

    fn transition(resource: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    pResource: unsafe { std::mem::transmute_copy(resource) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
        }
    }

    fn aliasing(before: &ID3D12Resource, after: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Aliasing: ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                    pResourceBefore: unsafe { std::mem::transmute_copy(before) },
                    pResourceAfter: unsafe { std::mem::transmute_copy(after) },
                }),
            },
        }
    }

    #[test]
    #[ignore = "requires D3D12 with tiled resources tier 2 and the debug layer"]
    fn d3d12_tiled_alias_pool_maps_discards_and_reads_zero_under_debug_layer() {
        check_tiled_alias_pool("d3d12_tiled_alias_pool_maps_discards_and_reads_zero_under_debug_layer", true);
    }

    #[test]
    #[ignore = "requires D3D12 hardware with tiled resources tier 2"]
    fn d3d12_tiled_alias_pool_maps_discards_and_reads_zero_on_hardware() {
        check_tiled_alias_pool("d3d12_tiled_alias_pool_maps_discards_and_reads_zero_on_hardware", false);
    }

    fn check_tiled_alias_pool(test: &str, debug: bool) {
        if run_in_child(test, debug) {
            return;
        }
        vcrr_core::logging::init();
        let host = crate::host::host().expect("D3D12 device");
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS::default();
        unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS,
                (&raw mut options).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS>() as u32,
            )
        }
        .expect("D3D12 options");
        assert!(
            options.TiledResourcesTier.0 >= D3D12_TILED_RESOURCES_TIER_2.0,
            "the tiled lane needs tiled resources tier 2, the adapter has {}",
            options.TiledResourcesTier.0
        );
        if debug {
            assert!(host.debug_layer(), "the tiled lane needs the D3D12 debug layer's info queue (VCRR_D3D12_DEBUG=1)");
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(SIDE),
            Height: SIDE,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let heap: ID3D12Heap = unsafe {
            let mut heap = None;
            host.device
                .CreateHeap(
                    &D3D12_HEAP_DESC {
                        SizeInBytes: 8 * PAGE as u64,
                        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                        Alignment: PAGE as u64,
                        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES,
                    },
                    &mut heap,
                )
                .expect("CreateHeap");
            heap.expect("heap")
        };
        let device: ID3D12Device10 = host.device.cast().expect("ID3D12Device10 for reserved textures");
        let reserved = || -> ID3D12Resource {
            let mut made = None;
            unsafe {
                device.CreateReservedResource2(
                    &reserved_desc(&desc),
                    D3D12_BARRIER_LAYOUT_COMMON,
                    None,
                    None::<&ID3D12ProtectedResourceSession>,
                    None,
                    &mut made,
                ).expect("CreateReservedResource2");
            }
            made.expect("reserved texture")
        };
        let (first, second) = (reserved(), reserved());
        // Half of them in the heap, half in a chunk beside it.
        let chunks = Chunks { tiles: 8, heaps: vec![chunk(&heap, 0).expect("a chunk"), chunk(&heap, 1).expect("another")] };
        let tiles = TileMap { tiles: vec![6, 7, 8 + CHUNK_TILES + 2, 8 + CHUNK_TILES + 3].into(), exact: false, chunks };
        assert!(map(&first, &heap, &tiles));
        assert!(map(&second, &heap, &tiles));
        assert!(pooled(&first) && pooled(&second));
        assert_eq!(heap_of(&first), heap_of(&second));
        send(host);
        assert!(MAPPINGS.lock().unwrap_or_else(|e| e.into_inner()).is_empty());
        let queue = graphics_queue(host);
        let rtvs: ID3D12DescriptorHeap = unsafe {
            host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: 2,
                ..Default::default()
            })
        }
        .expect("CreateDescriptorHeap");
        let stride = unsafe { host.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) } as usize;
        let start = unsafe { rtvs.GetCPUDescriptorHandleForHeapStart() };
        let rtv = |k: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start.ptr + k * stride };
        unsafe {
            host.device.CreateRenderTargetView(&first, None, rtv(0));
            host.device.CreateRenderTargetView(&second, None, rtv(1));
        }
        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut total = 0u64;
        unsafe { host.device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut footprint), None, None, Some(&mut total)) };
        let readback = || -> ID3D12Resource { unsafe {
            let mut made = None;
            host.device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: total,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Layout: windows::Win32::Graphics::Direct3D12::D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        ..Default::default()
                    },
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    None,
                    &mut made,
                )
                .expect("readback buffer");
            made.expect("readback")
        } };
        let (painted, zeroed) = (readback(), readback());
        // Kept until the queue is done with it.
        let _allocator = unsafe {
            let allocator: ID3D12CommandAllocator =
                host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).expect("CreateCommandAllocator");
            let list: ID3D12GraphicsCommandList = host
                .device
                .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)
                .expect("CreateCommandList");
            let to = |buffer: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(buffer),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
            };
            let from = |texture: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            list.ResourceBarrier(&[transition(&first, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            list.ClearRenderTargetView(rtv(0), &[1.0, 0.5, 0.25, 1.0], None);
            list.ResourceBarrier(&[transition(&first, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&to(&painted), 0, 0, 0, &from(&first), None);
            list.ResourceBarrier(&[aliasing(&first, &second)]);
            list.ResourceBarrier(&[transition(&second, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
            list.DiscardResource(&second, None);
            list.ClearRenderTargetView(rtv(1), &[0.0; 4], None);
            list.ResourceBarrier(&[transition(&second, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            list.CopyTextureRegion(&to(&zeroed), 0, 0, 0, &from(&second), None);
            list.Close().expect("Close");
            queue.ExecuteCommandLists(&[Some(list.cast().expect("command list"))]);
            allocator
        };
        finish(host, &queue);
        unsafe { host.device.GetDeviceRemovedReason() }.expect("device removed");
        let read = |readback: &ID3D12Resource| unsafe {
            let mut at = std::ptr::null_mut();
            readback.Map(0, None, Some(&mut at)).expect("Map");
            let rows = footprint.Footprint.RowPitch as usize;
            let row_bytes = SIDE as usize * 4;
            let base = at.cast::<u8>();
            let bytes: Vec<u8> = (0..SIDE as usize)
                .flat_map(|y| std::slice::from_raw_parts(base.add(y * rows), row_bytes).to_vec())
                .collect();
            readback.Unmap(0, None);
            bytes
        };
        let first_bytes = read(&painted);
        let texel = [first_bytes[0], first_bytes[1], first_bytes[2], first_bytes[3]];
        assert_eq!((texel[0], texel[3]), (255, 255), "the painted alias reads back its clear through the mapped tiles: {texel:?}");
        assert!((127..=128).contains(&texel[1]) && (63..=64).contains(&texel[2]), "{texel:?}");
        assert!(first_bytes.chunks_exact(4).all(|t| t == texel), "every texel of the mapped alias holds the clear");
        assert!(read(&zeroed).iter().all(|&b| b == 0), "the discarded and zero-filled alias read back non-zero");
        assert_eq!(host.log_messages(), None, "the D3D12 debug layer reported an error");
    }
}
