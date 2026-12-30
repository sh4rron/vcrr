use super::{config, gpu, lights, radiance_cache, reuse, switches};
use std::mem::ManuallyDrop;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering},
};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::{Direct3D12::*, Dxgi::Common::*};
use windows::core::Interface;

pub const LIGHT_CELLS: u32 = 65_536;
pub const LIGHTS_PER_CELL: u32 = 16;
pub const LIGHT_BYTES: u64 = LIGHT_CELLS as u64 * LIGHTS_PER_CELL as u64 * 16 * 2;
pub const SCENE_ROOT_PARAMETER_START: u32 = 17;
pub const REUSE_REGISTER_SPACE: u32 = 2;
pub const REUSE_ROOT_UAVS: usize = 7;
pub const OFFLINE_CONSTANTS: u32 = 7;
pub const OFFLINE_SRV_START: u32 = 8;
pub const OFFLINE_COUNTS: u32 = 12;
pub const OFFLINE_OUTPUT: u32 = 13;
pub const OFFLINE_COUNTERS: usize = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct LightReservoir {
    pub light: u32,
    pub stable_id: u32,
    pub weight: f32,
    pub count_flags: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct GiReservoir {
    pub position: [f32; 3],
    pub normal_oct: u32,
    pub radiance: u32,
    pub weight: f32,
    pub count_age_flags: u32,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct CellLight {
    pub position: [f32; 3],
    pub stable_id: u32,
    pub emission: [f32; 3],
    pub flags: u32,
}

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct GiSurface {
    pub position: [f32; 3],
    pub depth: f32,
    pub normal: [f32; 3],
    pub roughness: f32,
    pub previous_pixel: [i32; 2],
    pub valid: u32,
    pub padding: u32,
}

const _: () = {
    assert!(size_of::<LightReservoir>() == 16);
    assert!(size_of::<GiReservoir>() == 32);
    assert!(size_of::<CellLight>() == 32);
    assert!(size_of::<GiSurface>() == 48);
    assert!(std::mem::offset_of!(GiReservoir, normal_oct) == 12);
    assert!(std::mem::offset_of!(GiReservoir, count_age_flags) == 24);
    assert!(lights::MAX_PC_LIGHTS == 40_000);
};

pub(crate) struct Switch {
    var: &'static str,
    state: OnceLock<AtomicU64>,
}

impl Switch {
    pub(crate) const fn new(var: &'static str) -> Self {
        Self {
            var,
            state: OnceLock::new(),
        }
    }

    fn cell(&self) -> &AtomicU64 {
        self.state
            .get_or_init(|| AtomicU64::new(u64::from(config::opted_in(std::env::var_os(self.var).as_deref()))))
    }

    pub(crate) fn get(&self) -> u64 {
        self.cell().load(Ordering::Acquire)
    }

    pub(crate) fn set(&self, enabled: bool) {
        let enabled = u64::from(enabled);
        let _ = self.cell().try_update(Ordering::AcqRel, Ordering::Acquire, |old| {
            (old & 1 != enabled).then(|| old.wrapping_add(2) & !1 | enabled)
        });
    }
}

static RESERVOIRS: Switch = Switch::new("VCRR_PT_RESERVOIRS");

pub fn set_pt_reservoirs_enabled(enabled: bool) {
    switches::changing(|| RESERVOIRS.set(enabled));
    reuse::release_unasked();
}

pub(super) fn switch_state() -> u64 {
    RESERVOIRS.get()
}

pub fn pt_reservoirs_enabled() -> bool {
    switch_state() & 1 != 0
}

#[derive(Debug)]
pub struct LightUpload {
    pub records: Vec<CellLight>,
    pub truncated: u32,
}

impl LightUpload {
    pub fn prepare(mut records: Vec<CellLight>) -> Result<Self, &'static str> {
        records.sort_unstable_by_key(|record| record.stable_id);
        if records.windows(2).any(|pair| pair[0].stable_id == pair[1].stable_id) {
            return Err("light list contains duplicate stable IDs");
        }
        if records.iter().any(|light| {
            light.position.iter().any(|value| !value.is_finite())
                || light.emission.iter().any(|value| !value.is_finite() || *value < 0.0)
        }) {
            return Err("light list contains invalid positions or emission");
        }
        let truncated = u32::try_from(records.len().saturating_sub(lights::MAX_PC_LIGHTS))
            .map_err(|_| "light truncation count exceeds u32")?;
        records.truncate(lights::MAX_PC_LIGHTS);
        Ok(Self { records, truncated })
    }

    pub fn same_support(&self, previous: &Self) -> bool {
        let emitting = |light: &&CellLight| light.emission.iter().any(|value| *value > 0.0);
        self.records
            .iter()
            .filter(emitting)
            .map(|light| light.stable_id)
            .eq(previous.records.iter().filter(emitting).map(|light| light.stable_id))
    }
}

pub fn scene_root_uavs() -> [D3D12_ROOT_PARAMETER1; REUSE_ROOT_UAVS] {
    std::array::from_fn(|register| D3D12_ROOT_PARAMETER1 {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_UAV,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                ShaderRegister: register as u32,
                RegisterSpace: REUSE_REGISTER_SPACE,
                Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    })
}

#[derive(Clone, Copy)]
pub enum OfflineKernel {
    LightCells,
    GiReuse,
    Cache,
}

impl OfflineKernel {
    pub fn pipeline(self, device: &ID3D12Device) -> Result<OfflinePipeline, StorageError> {
        let code = match self {
            Self::LightCells => include_bytes!("../../../shaders/pt/pt_light_cells.dxil").as_slice(),
            Self::GiReuse => include_bytes!("../../../shaders/pt/pt_gi_reservoir_reuse.dxil").as_slice(),
            Self::Cache => include_bytes!("../../../shaders/pt/pt_radiance_cache_resolve.dxil").as_slice(),
        };
        self.check(device)?;
        let gpu::Pass { root, pso } = gpu::make_pass(device, code)?;
        Ok(OfflinePipeline { root, pso })
    }

    fn check(self, device: &ID3D12Device) -> Result<(), StorageError> {
        let mut model = D3D12_FEATURE_DATA_SHADER_MODEL {
            HighestShaderModel: D3D_SHADER_MODEL_6_6,
        };
        feature(device, D3D12_FEATURE_SHADER_MODEL, &mut model)?;
        if model.HighestShaderModel.0 < D3D_SHADER_MODEL_6_6.0 {
            return Err(StorageError::ShaderModel);
        }
        match self {
            Self::LightCells => Ok(()),
            Self::Cache => radiance_cache::check_int64(device),
            Self::GiReuse => {
                let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
                feature(device, D3D12_FEATURE_D3D12_OPTIONS5, &mut options)?;
                if options.RaytracingTier.0 < D3D12_RAYTRACING_TIER_1_1.0 {
                    return Err(StorageError::InlineRaytracing);
                }
                Ok(())
            }
        }
    }
}

pub struct OfflinePipeline {
    pub root: ID3D12RootSignature,
    pub pso: ID3D12PipelineState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Budget {
    Balanced,
    Quality,
}

impl Budget {
    pub const fn bytes(self) -> u64 {
        match self {
            Self::Balanced => 768 * 1024 * 1024,
            Self::Quality => 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum StorageError {
    InvalidFrame,
    WrongQueue,
    ShaderModel,
    InlineRaytracing,
    Int64ShaderOps,
    Budget { requested: u64, limit: u64 },
    Retiring { resident: u64, requested: u64, limit: u64 },
    QueueLost,
    D3d(windows::core::Error),
}

impl From<windows::core::Error> for StorageError {
    fn from(error: windows::core::Error) -> Self {
        Self::D3d(error)
    }
}

pub(crate) fn feature<T>(device: &ID3D12Device, feature: D3D12_FEATURE, data: &mut T) -> Result<(), StorageError> {
    unsafe {
        device.CheckFeatureSupport(feature, (data as *mut T).cast(), size_of::<T>() as u32)?;
    }
    Ok(())
}

pub(crate) fn buffer_desc(size: u64, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    }
}

pub(crate) fn allocate_buffer(
    device: &ID3D12Device,
    desc: &D3D12_RESOURCE_DESC,
    heap_type: D3D12_HEAP_TYPE,
    state: D3D12_RESOURCE_STATES,
) -> Result<ID3D12Resource, StorageError> {
    let heap = D3D12_HEAP_PROPERTIES {
        Type: heap_type,
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    };
    let mut resource = None;
    unsafe {
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut resource)?;
    }
    resource.ok_or(StorageError::QueueLost)
}

struct BufferSet<const N: usize> {
    resources: [ID3D12Resource; N],
    bytes: u64,
}

impl<const N: usize> BufferSet<N> {
    fn layout(sizes: [u64; N]) -> [D3D12_RESOURCE_DESC; N] {
        sizes.map(|size| buffer_desc(size, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS))
    }

    fn cost(device: &ID3D12Device, layout: &[D3D12_RESOURCE_DESC; N]) -> u64 {
        layout
            .iter()
            .map(|desc| unsafe {
                device
                    .GetResourceAllocationInfo(0, std::slice::from_ref(desc))
                    .SizeInBytes
            })
            .fold(0, u64::saturating_add)
    }

    fn allocate(device: &ID3D12Device, layout: [D3D12_RESOURCE_DESC; N], bytes: u64) -> Result<Self, StorageError> {
        let resources = layout
            .iter()
            .map(|desc| {
                allocate_buffer(
                    device,
                    desc,
                    D3D12_HEAP_TYPE_DEFAULT,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let resources = resources.try_into().map_err(|_| StorageError::InvalidFrame)?;
        Ok(Self { resources, bytes })
    }
}

enum Retired {
    Reservoirs(BufferSet<4>),
    Cache(BufferSet<3>),
}

impl Retired {
    fn bytes(&self) -> u64 {
        match self {
            Self::Reservoirs(set) => set.bytes,
            Self::Cache(set) => set.bytes,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FrameState {
    pub size: [u32; 2],
    pub origin: [f64; 3],
    pub resource_epoch: u64,
    pub lighting_epoch: u64,
    pub camera_cut: bool,
}

impl FrameState {
    pub fn anchored_position(self, world: [f64; 3]) -> Option<[f32; 3]> {
        let position = std::array::from_fn(|axis| (world[axis] - self.origin[axis]) as f32);
        position
            .iter()
            .all(|component| component.is_finite())
            .then_some(position)
    }
}

#[derive(Clone, Copy)]
struct History {
    frame: FrameState,
    switch: [u64; 2],
}

impl History {
    fn matches(self, next: Self, index: usize) -> bool {
        !next.frame.camera_cut
            && self.frame.resource_epoch == next.frame.resource_epoch
            && self.frame.origin == next.frame.origin
            && self.frame.size == next.frame.size
            && self.switch[index] == next.switch[index]
            && (index != 0 || self.frame.lighting_epoch == next.frame.lighting_epoch)
    }
}

pub struct Storage {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    fence_value: u64,
    budget: Budget,
    reservoirs: Option<(u64, BufferSet<4>)>,
    cache: Option<BufferSet<3>>,
    retired: Vec<(u64, Retired)>,
    history: Option<History>,
    parity: usize,
    queue_signal_failed: bool,
}

impl Storage {
    pub fn new(queue: ID3D12CommandQueue, budget: Budget) -> Result<Self, StorageError> {
        if unsafe { queue.GetDesc().Type } != D3D12_COMMAND_LIST_TYPE_DIRECT {
            return Err(StorageError::WrongQueue);
        }
        let mut device: Option<ID3D12Device> = None;
        unsafe { queue.GetDevice(&mut device)? };
        let device = device.ok_or(StorageError::QueueLost)?;
        let fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };
        Ok(Self {
            device,
            queue,
            fence,
            fence_value: 0,
            budget,
            reservoirs: None,
            cache: None,
            retired: Vec::new(),
            history: None,
            parity: 0,
            queue_signal_failed: false,
        })
    }

    pub fn resident_bytes(&self) -> u64 {
        self.reservoirs.as_ref().map_or(0, |(_, buffers)| buffers.bytes)
            + self.cache.as_ref().map_or(0, |buffers| buffers.bytes)
            + self.retired.iter().map(|(_, buffers)| buffers.bytes()).sum::<u64>()
    }

    pub fn prepare(&mut self, frame: FrameState) -> Result<PreparedFrame<'_>, StorageError> {
        if frame.size.iter().any(|&extent| extent == 0 || extent > 16_384)
            || frame.origin.iter().any(|coordinate| !coordinate.is_finite())
        {
            return Err(StorageError::InvalidFrame);
        }

        let completed = unsafe { self.fence.GetCompletedValue() };
        if completed == u64::MAX || self.queue_signal_failed {
            return Err(StorageError::QueueLost);
        }
        self.retired.retain(|(last_use, _)| *last_use > completed);

        let switch = [RESERVOIRS.get(), radiance_cache::switch_state()];
        let use_reservoirs = switch[0] & 1 != 0;
        let use_cache = switch[1] & 1 != 0;
        let pixels = u64::from(frame.size[0]) * u64::from(frame.size[1]);
        let reservoir_layout = BufferSet::layout([
            pixels * size_of::<GiReservoir>() as u64,
            pixels * size_of::<GiReservoir>() as u64,
            LIGHT_BYTES / 2,
            LIGHT_BYTES / 2,
        ]);
        let cache_layout = BufferSet::layout(radiance_cache::BUFFER_SIZES);

        if use_reservoirs && self.reservoirs.is_none() {
            OfflineKernel::GiReuse.check(&self.device)?;
        }
        if use_cache && self.cache.is_none() {
            OfflineKernel::Cache.check(&self.device)?;
        }

        let reuse_reservoirs = use_reservoirs
            && self
                .reservoirs
                .as_ref()
                .is_some_and(|(capacity, _)| *capacity == pixels);
        let reservoir_cost = if !use_reservoirs {
            0
        } else if let Some((_, buffers)) = self.reservoirs.as_ref().filter(|_| reuse_reservoirs) {
            buffers.bytes
        } else {
            BufferSet::cost(&self.device, &reservoir_layout)
        };
        let cache_cost = if !use_cache {
            0
        } else if let Some(buffers) = &self.cache {
            buffers.bytes
        } else {
            BufferSet::cost(&self.device, &cache_layout)
        };
        let requested = reservoir_cost.saturating_add(cache_cost);
        let limit = self.budget.bytes();
        if requested > limit {
            return Err(StorageError::Budget { requested, limit });
        }

        if !reuse_reservoirs && let Some((_, old)) = self.reservoirs.take() {
            if self.fence_value > completed {
                self.retired.push((self.fence_value, Retired::Reservoirs(old)));
            }
        }
        if !use_cache && let Some(old) = self.cache.take() {
            if self.fence_value > completed {
                self.retired.push((self.fence_value, Retired::Cache(old)));
            }
        }

        let new_reservoir_cost = if self.reservoirs.is_none() { reservoir_cost } else { 0 };
        let new_cache_cost = if self.cache.is_none() { cache_cost } else { 0 };
        let new_cost = new_reservoir_cost + new_cache_cost;
        let resident = self.resident_bytes();
        if resident + new_cost > limit {
            return Err(StorageError::Retiring {
                resident,
                requested: new_cost,
                limit,
            });
        }

        let new_reservoirs = (new_reservoir_cost != 0)
            .then(|| BufferSet::allocate(&self.device, reservoir_layout, new_reservoir_cost))
            .transpose()?;
        let new_cache = (new_cache_cost != 0)
            .then(|| BufferSet::allocate(&self.device, cache_layout, new_cache_cost))
            .transpose()?;
        if let Some(buffers) = new_reservoirs {
            self.reservoirs = Some((pixels, buffers));
        }
        if let Some(buffers) = new_cache {
            self.cache = Some(buffers);
        }

        let new_history = History { frame, switch };
        let reuse_history =
            use_reservoirs && reuse_reservoirs && self.history.is_some_and(|old| old.matches(new_history, 0));
        let clear_cache =
            use_cache && (new_cache_cost != 0 || !self.history.is_some_and(|old| old.matches(new_history, 1)));

        Ok(PreparedFrame {
            storage: self,
            new_history,
            reuse_history,
            clear_cache,
        })
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        if self.reservoirs.is_none() && self.cache.is_none() && self.retired.is_empty() {
            return;
        }
        let last = if self.queue_signal_failed {
            let retry = self.fence_value.saturating_add(1);
            if unsafe { self.queue.Signal(&self.fence, retry) }.is_err() {
                return;
            }
            retry
        } else {
            self.fence_value
        };
        if unsafe { self.fence.GetCompletedValue() } < last {
            let _ = unsafe { self.fence.SetEventOnCompletion(last, HANDLE::default()) };
        }
    }
}

pub struct PreparedFrame<'a> {
    storage: &'a mut Storage,
    new_history: History,
    pub reuse_history: bool,
    pub clear_cache: bool,
}

impl PreparedFrame<'_> {
    pub fn buffers(&self) -> [Option<&ID3D12Resource>; REUSE_ROOT_UAVS] {
        let parity = self.storage.parity;
        let reservoirs = self.storage.reservoirs.as_ref().map(|(_, buffers)| &buffers.resources);
        let cache = self.storage.cache.as_ref().map(|buffers| &buffers.resources);
        [
            reservoirs.map(|r| &r[parity]),
            reservoirs.map(|r| &r[1 - parity]),
            reservoirs.map(|r| &r[2 + parity]),
            reservoirs.map(|r| &r[3 - parity]),
            cache.map(|r| &r[0]),
            cache.map(|r| &r[1]),
            cache.map(|r| &r[2]),
        ]
    }

    pub unsafe fn bind_uavs(&self, list: &ID3D12GraphicsCommandList, root_start: u32) {
        for (offset, buffer) in self.buffers().into_iter().enumerate() {
            if let Some(buffer) = buffer {
                unsafe {
                    list.SetComputeRootUnorderedAccessView(root_start + offset as u32, buffer.GetGPUVirtualAddress())
                };
            }
        }
    }

    pub unsafe fn submit(self, list: &ID3D12GraphicsCommandList) -> Result<u64, StorageError> {
        let storage = self.storage;
        let signal = storage.fence_value.checked_add(1).ok_or(StorageError::QueueLost)?;
        let list: ID3D12CommandList = list.cast()?;
        unsafe {
            storage.queue.ExecuteCommandLists(&[Some(list)]);
            if let Err(error) = storage.queue.Signal(&storage.fence, signal) {
                storage.queue_signal_failed = true;
                return Err(error.into());
            }
        }
        storage.fence_value = signal;
        storage.history = Some(self.new_history);
        storage.parity ^= 1;
        Ok(signal)
    }
}

pub unsafe fn uav_barrier(list: &ID3D12GraphicsCommandList) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                pResource: ManuallyDrop::new(None),
            }),
        },
        ..Default::default()
    };
    unsafe { list.ResourceBarrier(&[barrier]) };
}
