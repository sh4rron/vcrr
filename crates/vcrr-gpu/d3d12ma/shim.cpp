// The layer's use of D3D12 Memory Allocator (D3D12MemAlloc.h, D3D12MemAlloc.cpp: AMD's, v3.3.0, as
// released; LICENSE.txt, NOTICES.txt), as C functions for `vcrr_gpu::texheap`.
//
// A texture is placed in a piece of a heap of one of three pools of the allocator's: by what the heap
// may hold (textures that are targets, and those that are not: as the lowest heap tier wants them),
// and the textures placed on 4 KiB apart from the others (below).
// The pools have a fixed heap size. That is what keeps the allocator's own budget rule out: in its
// default pools, and in a pool that sizes its heaps itself, an allocation made while the process is
// over the system's budget gets a heap of its own before the heaps there are looked at
// (`CalcAllocationParams`, `AllocateMemory`), so their free space is never taken again and every
// texture is a heap. A pool with a fixed heap size has no such path. Whether a pool may make a heap
// is reported against the caller's budget only after existing heaps have been tried.
//
// A small texture is placed on 4 KiB where the host allows it (`on_4k`): at the default alignment
// every texture takes a multiple of 64 KiB, and most streamed textures are smaller than that. The
// allocator asks for it only on its own `CreateResource` path, which would own the texture; here
// the caller's `AllocateMemory` is given the sizes the device answers. These textures have heaps of
// their own: tens of thousands of pieces of a few KiB, taken and given back among pieces of
// megabytes, leave free space in which no large texture fits, and a heap is then made for one with
// hundreds of megabytes free (a drive as a Series S: 12 heaps made so with 600 to 870 MB free).
//
// The piece is the texture's private data, so it goes back to the allocator when the host destroys
// the texture, whoever held it last.
#include "D3D12MemAlloc.h"
#include <algorithm>
#include <atomic>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <new>
#include <unordered_map>
#include <vector>

static const UINT64 LARGE_CARD_VRAM = UINT64(19968) << 20;
static std::atomic<bool> large_card{false};

static D3D12MA::ALLOCATION_FLAGS texheap_fit() {
    static const D3D12MA::ALLOCATION_FLAGS flags = [] {
        const char* v = std::getenv("VCRR_TEXHEAP_FIT");
        const bool fit = (v && *v) ? std::strcmp(v, "0") != 0 : !large_card.load();
        return fit ? D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY : D3D12MA::ALLOCATION_FLAG_NONE;
    }();
    return flags;
}

extern "C" BOOL vcrr_d3d12ma_best_fit() {
    return texheap_fit() == D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY;
}

// {5C2E8E1B-93F4-4B0C-A6D1-3E7F0B2A9C44}
static const GUID PIECE = { 0x5c2e8e1b, 0x93f4, 0x4b0c, { 0xa6, 0xd1, 0x3e, 0x7f, 0x0b, 0x2a, 0x9c, 0x44 } };

namespace D3D12MA {
// D3D12MemAlloc.cpp: the TLSF worst-case search narrowed to the lists that can hold the allocation.
extern std::atomic<bool> g_VcrrTlsfNarrowSearch;
}

extern "C" void vcrr_d3d12ma_set_narrow_search(BOOL enabled) {
    D3D12MA::g_VcrrTlsfNarrowSearch.store(enabled != 0, std::memory_order_relaxed);
}

struct Heaps {
    D3D12MA::Allocator* allocator;
    // Size-segregated pools to bound external fragmentation:
    // [0] medium non-RT (<= 1 MiB, 64 KiB aligned)       -> block / 2
    // [1] RT / DS targets (<= block)                      -> block
    // [2] tiny 4 KiB-aligned non-RT (<= 128 KiB)          -> block / 4
    // [3] large non-RT (1 MiB < size <= 4 MiB)            -> block / 2
    // [4] xlarge non-RT (4 MiB < size <= 16 MiB)          -> block
    static constexpr int POOL_COUNT = 5;
    D3D12MA::Pool* pools[POOL_COUNT] = {};
    UINT64 sizes[POOL_COUNT] = {};
    UINT64 block = 0;
    bool track = false;
    std::mutex lock;
    struct Held {
        UINT64 taken;
        int pool;
    };
    std::unordered_map<ID3D12Heap*, Held> taken;
};

static const UINT64 MEDIUM_MOST = 1ULL << 20;   // 1 MiB
static const UINT64 LARGE_MOST  = 4ULL << 20;   // 4 MiB
static const UINT64 XLARGE_MOST = 16ULL << 20;  // 16 MiB

static int pool_for(bool target, bool on_small, UINT64 size) {
    if (target) return 1;
    if (on_small) return 2;
    if (size <= MEDIUM_MOST) return 0;
    if (size <= LARGE_MOST) return 3;
    return 4;
}

static UINT64 block_for_pool(UINT64 block, int pool) {
    const UINT64 tiny_block = block >= (16ULL << 20) ? (block / 4) : block;
    const UINT64 med_block  = block >= (16ULL << 20) ? (block / 2) : block;
    const UINT64 sizes[Heaps::POOL_COUNT] = { med_block, block, tiny_block, med_block, block };
    return sizes[pool];
}

struct Piece final : IUnknown {
    std::atomic<ULONG> refs{1};
    Heaps* heaps;
    D3D12MA::Allocation* allocation;
    ID3D12Heap* heap;
    UINT64 size;
    int pool;
    bool tracked;

    Piece(Heaps* h, D3D12MA::Allocation* a, int p)
        : heaps(h), allocation(a), heap(a->GetHeap()), size(a->GetSize()), pool(p), tracked(p >= 0 && h->track) {
        if (tracked) {
            std::lock_guard<std::mutex> g(heaps->lock);
            Heaps::Held& held = heaps->taken[heap];
            held.taken += size;
            held.pool = pool;
        }
    }
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** out) override {
        if (IsEqualIID(riid, IID_IUnknown)) {
            *out = static_cast<IUnknown*>(this);
            AddRef();
            return S_OK;
        }
        *out = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++refs; }
    ULONG STDMETHODCALLTYPE Release() override {
        const ULONG left = --refs;
        if (left == 0) {
            if (tracked) {
                std::lock_guard<std::mutex> g(heaps->lock);
                auto it = heaps->taken.find(heap);
                if (it != heaps->taken.end()) {
                    it->second.taken -= (std::min)(it->second.taken, size);
                    if (it->second.taken == 0) heaps->taken.erase(it);
                }
            }
            allocation->Release();
            delete this;
        }
        return left;
    }
};

static Piece* piece_of(ID3D12Resource* texture) {
    IUnknown* held = nullptr;
    UINT size = sizeof(held);
    if (FAILED(texture->GetPrivateData(PIECE, &size, &held)) || size != sizeof(held) || !held) return nullptr;
    return static_cast<Piece*>(held);
}

static D3D12_HEAP_FLAGS holds(int target) {
    return target ? D3D12_HEAP_FLAG_ALLOW_ONLY_RT_DS_TEXTURES : D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES;
}

// The allocator and its pools of heaps of `block` bytes.
extern "C" HRESULT vcrr_d3d12ma_create(ID3D12Device* device, IDXGIAdapter* adapter, UINT64 block, BOOL track,
                                        Heaps** heaps) {
    *heaps = nullptr;
    D3D12MA::ALLOCATOR_DESC desc = {};
    desc.pDevice = device;
    desc.pAdapter = adapter;
    // A heap is not zeroed at its making: a piece holds what the texture before it held anyway.
    desc.Flags = D3D12MA::ALLOCATOR_FLAG_DEFAULT_POOLS_NOT_ZEROED;
    Heaps* made = nullptr;
    try {
        made = new Heaps();
    } catch (const std::bad_alloc&) {
        return E_OUTOFMEMORY;
    }
    made->block = block;
    made->track = track != FALSE;
    DXGI_ADAPTER_DESC adapter_desc = {};
    if (adapter && SUCCEEDED(adapter->GetDesc(&adapter_desc)))
        large_card.store(adapter_desc.DedicatedVideoMemory >= LARGE_CARD_VRAM);
    made->allocator = nullptr;
    for (int i = 0; i < Heaps::POOL_COUNT; ++i) made->sizes[i] = block_for_pool(block, i);
    HRESULT hr = D3D12MA::CreateAllocator(&desc, &made->allocator);
    for (int i = 0; SUCCEEDED(hr) && i < Heaps::POOL_COUNT; ++i) {
        D3D12MA::POOL_DESC pool = {};
        pool.HeapProperties.Type = D3D12_HEAP_TYPE_DEFAULT;
        pool.HeapFlags = holds(i == 1) | D3D12MA_RECOMMENDED_HEAP_FLAGS;
        pool.BlockSize = made->sizes[i];
        hr = made->allocator->CreatePool(&pool, &made->pools[i]);
    }
    if (FAILED(hr)) {
        for (D3D12MA::Pool* pool : made->pools)
            if (pool) pool->Release();
        if (made->allocator) made->allocator->Release();
        delete made;
        return hr;
    }
    *heaps = made;
    return S_OK;
}

// The most a texture takes at the default alignment for the small alignment to be asked for it.
// The host allows 4 KiB for a texture whose most detailed level is 64 KiB at most, and such a
// texture with all its levels takes under 128 KiB; the device says whether one asked is allowed.
static const UINT64 SMALL_MOST = 128 << 10;

// What `desc` takes placed on 4 KiB, where that is allowed and is less than `whole` (what it takes
// at the default alignment): `desc` then names that alignment, as the placed texture's description
// must. Not for a target (the host allows those only the default) nor a texture of several samples.
// A host that cannot place on 4 KiB answers with the default alignment, with a size made larger so
// that it can align the texture itself (vkd3d-proton, where the driver wants more), or with no
// size: each leaves `desc` as it was.
static bool on_4k(ID3D12Device* device, D3D12_RESOURCE_DESC* desc, D3D12_RESOURCE_ALLOCATION_INFO* whole) {
    if (whole->SizeInBytes > SMALL_MOST || desc->Alignment != 0 || desc->SampleDesc.Count != 1 ||
        desc->Layout != D3D12_TEXTURE_LAYOUT_UNKNOWN || desc->Dimension == D3D12_RESOURCE_DIMENSION_BUFFER ||
        (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)))
        return false;
    desc->Alignment = D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT;
    const D3D12_RESOURCE_ALLOCATION_INFO on = device->GetResourceAllocationInfo(0, 1, desc);
    if (on.SizeInBytes != UINT64_MAX && on.Alignment == D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT &&
        on.SizeInBytes < whole->SizeInBytes) {
        *whole = on;
        return true;
    }
    desc->Alignment = 0;
    return false;
}

// The device's allocation requirements depend on the full description, not
// on a texture's contents or initial state. Cache both alignments together;
// each recording thread has a small, bounded table and takes no shared lock.
struct TextureRequirements {
    const Heaps* owner;
    D3D12_RESOURCE_DESC desc;
    D3D12_RESOURCE_ALLOCATION_INFO whole;
    D3D12_RESOURCE_ALLOCATION_INFO small_info;
    bool has_small;
};

static constexpr UINT32 REQUIREMENT_SLOTS = 512;
static thread_local TextureRequirements requirements[REQUIREMENT_SLOTS] = {};

static bool same_description(const D3D12_RESOURCE_DESC& a, const D3D12_RESOURCE_DESC& b) {
    return a.Dimension == b.Dimension && a.Alignment == b.Alignment && a.Width == b.Width &&
           a.Height == b.Height && a.DepthOrArraySize == b.DepthOrArraySize && a.MipLevels == b.MipLevels &&
           a.Format == b.Format && a.SampleDesc.Count == b.SampleDesc.Count &&
           a.SampleDesc.Quality == b.SampleDesc.Quality && a.Layout == b.Layout && a.Flags == b.Flags;
}

static TextureRequirements texture_requirements(Heaps* heaps, ID3D12Device* device,
                                                const D3D12_RESOURCE_DESC& desc, bool* hit) {
    const UINT64 fields[] = { static_cast<UINT64>(desc.Dimension), desc.Alignment, desc.Width, desc.Height,
        desc.DepthOrArraySize, desc.MipLevels, static_cast<UINT64>(desc.Format), desc.SampleDesc.Count,
        desc.SampleDesc.Quality, static_cast<UINT64>(desc.Layout), static_cast<UINT64>(desc.Flags) };
    UINT64 hash = 14695981039346656037ull;
    for (UINT64 value : fields) hash = (hash ^ value) * 1099511628211ull;
    auto& entry = requirements[(hash ^ (hash >> 32)) & (REQUIREMENT_SLOTS - 1)];
    *hit = entry.owner == heaps && same_description(entry.desc, desc);
    if (*hit) return entry;

    TextureRequirements next = {};
    next.owner = heaps;
    next.desc = desc;
    next.whole = device->GetResourceAllocationInfo(0, 1, &desc);
    if (next.whole.SizeInBytes != UINT64_MAX) {
        auto small_desc = desc;
        next.small_info = next.whole;
        next.has_small = on_4k(device, &small_desc, &next.small_info);
        entry = next;
    }
    return next;
}

// A texture of `desc` in `state`, placed in a piece of `info`'s size and alignment (what the device
// answered for `desc`) of a heap, of the pool of the textures on 4 KiB with `on_small`; `how` as
// `vcrr_d3d12ma_texture`'s, without the 4.
using CheckGrowth = BOOL (*)(UINT64 bytes);

static HRESULT made_at(ID3D12Device* device, Piece* piece, const D3D12_RESOURCE_DESC* desc,
                       D3D12_RESOURCE_STATES state, ID3D12Resource** texture) {
    *texture = nullptr;
    HRESULT hr = device->CreatePlacedResource(piece->heap, piece->allocation->GetOffset(), desc, state, nullptr,
                                              IID_PPV_ARGS(texture));
    if (SUCCEEDED(hr)) hr = (*texture)->SetPrivateDataInterface(PIECE, piece);
    if (FAILED(hr) && *texture) {
        (*texture)->Release();
        *texture = nullptr;
    }
    // The texture holds the piece now; where it does not, this gives the piece back.
    piece->Release();
    return hr;
}

static HRESULT made_in(Heaps* heaps, ID3D12Device* device, D3D12MA::Allocation* allocation, int pool,
                       const D3D12_RESOURCE_DESC* desc, D3D12_RESOURCE_STATES state, ID3D12Resource** texture) {
    *texture = nullptr;
    Piece* piece = nullptr;
    try {
        piece = new Piece(heaps, allocation, pool);
    } catch (const std::bad_alloc&) {
        allocation->Release();
        return E_OUTOFMEMORY;
    }
    return made_at(device, piece, desc, state, texture);
}

static HRESULT place(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* desc,
                     const D3D12_RESOURCE_ALLOCATION_INFO* info, bool on_small, D3D12_RESOURCE_STATES state, CheckGrowth check_growth,
                     ID3D12Resource** texture, UINT32* how) {
    *texture = nullptr;
    *how = 0;
    const bool target = (desc->Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)) != 0;
    D3D12MA::Allocation* piece = nullptr;
    HRESULT hr;
    int pool = -1;
    const UINT64 pool_cap = target ? heaps->block : (std::min)(heaps->block, XLARGE_MOST);
    if (info->SizeInBytes > pool_cap) {
        D3D12MA::ALLOCATION_DESC own = {};
        own.HeapType = D3D12_HEAP_TYPE_DEFAULT;
        own.ExtraHeapFlags = holds(target);
        own.Flags = D3D12MA::ALLOCATION_FLAG_COMMITTED;
        hr = heaps->allocator->AllocateMemory(&own, info, &piece);
        *how = 2;
    } else {
        pool = pool_for(target, on_small, info->SizeInBytes);
        const UINT64 pool_block = heaps->sizes[pool];
        if (info->SizeInBytes > pool_block) {
            D3D12MA::ALLOCATION_DESC own = {};
            own.HeapType = D3D12_HEAP_TYPE_DEFAULT;
            own.ExtraHeapFlags = holds(target);
            own.Flags = D3D12MA::ALLOCATION_FLAG_COMMITTED;
            hr = heaps->allocator->AllocateMemory(&own, info, &piece);
            pool = -1;
            *how = 2;
        } else {
            D3D12MA::ALLOCATION_DESC in = {};
            in.CustomPool = heaps->pools[pool];
            in.Flags = texheap_fit() | D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE;
            hr = heaps->allocator->AllocateMemory(&in, info, &piece);
            if (SUCCEEDED(hr)) {
                *how = 8;
            } else {
                // AllocateMemory has returned and holds no allocator lock here.
                // Keep required textures even when the budget is already tight.
                const BOOL within_budget = check_growth(pool_block);
                in.Flags = texheap_fit();
                hr = heaps->allocator->AllocateMemory(&in, info, &piece);
                *how = within_budget ? 0 : 1;
            }
        }
    }
    if (FAILED(hr)) return hr;
    return made_in(heaps, device, piece, pool, desc, state, texture);
}

// A texture of `asked` in `state`, placed in a piece of a heap; `bytes` is the piece's size.
// Existing space is used first (`how` 8), then growth is checked against the current budget
// (`how` 1 if above target). A texture larger than a heap gets a heap of its own (`how` 2).
// `how` has 16 added when allocation requirements were reused, 4 for a texture placed on
// 4 KiB, and `saved` is what that took less than the default alignment would have. A texture the
// device said it places on 4 KiB and then does not is placed at the default alignment.
extern "C" HRESULT vcrr_d3d12ma_texture(Heaps* heaps, ID3D12Device* device, const D3D12_RESOURCE_DESC* asked,
                                           D3D12_RESOURCE_STATES state, CheckGrowth check_growth, ID3D12Resource** texture,
                                           UINT64* bytes, UINT32* how, UINT64* saved) {
    *texture = nullptr;
    *how = 0;
    *saved = 0;
    D3D12_RESOURCE_DESC desc = *asked;
    bool hit = false;
    const auto info = texture_requirements(heaps, device, desc, &hit);
    const UINT32 cached = hit ? 16 : 0;
    if (info.whole.SizeInBytes == UINT64_MAX) return E_INVALIDARG;
    if (info.has_small) {
        desc.Alignment = D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT;
        *bytes = info.small_info.SizeInBytes;
        if (SUCCEEDED(place(heaps, device, &desc, &info.small_info, true, state, check_growth, texture, how))) {
            *how |= 4 | cached;
            *saved = info.whole.SizeInBytes - info.small_info.SizeInBytes;
            return S_OK;
        }
        desc.Alignment = asked->Alignment;
    }
    *bytes = info.whole.SizeInBytes;
    const HRESULT result = place(heaps, device, &desc, &info.whole, false, state, check_growth, texture, how);
    *how |= cached;
    return result;
}

// The bytes of the allocator's heaps of the card's own memory, and those of them in pieces taken (the
// allocator's own counts; no pass over its heaps).
extern "C" void vcrr_d3d12ma_bytes(Heaps* heaps, UINT64* all, UINT64* taken) {
    D3D12MA::Budget own = {};
    heaps->allocator->GetBudget(&own, nullptr);
    *all = own.Stats.BlockBytes;
    *taken = own.Stats.AllocationBytes;
}

extern "C" void vcrr_d3d12ma_where(Heaps* heaps, ID3D12Resource* texture, UINT64* heap, UINT64* taken, UINT64* size) {
    *heap = 0;
    *taken = 0;
    *size = 0;
    Piece* piece = piece_of(texture);
    if (!piece) return;
    if (piece->tracked) {
        std::lock_guard<std::mutex> g(heaps->lock);
        auto it = heaps->taken.find(piece->heap);
        *heap = reinterpret_cast<UINT64>(piece->heap);
        *taken = it == heaps->taken.end() ? 0 : it->second.taken;
        *size = (piece->pool >= 0 && piece->pool < Heaps::POOL_COUNT) ? heaps->sizes[piece->pool] : heaps->block;
    }
    piece->Release();
}

extern "C" void vcrr_d3d12ma_sparse(Heaps* heaps, UINT64 most, UINT64* sparse, UINT64 cap, UINT64* count, UINT64* free) {
    *count = 0;
    *free = 0;
    struct Candidate {
        UINT64 taken;
        ID3D12Heap* heap;
        int pool;
    };
    std::vector<Candidate> found;
    UINT64 elsewhere[Heaps::POOL_COUNT] = {};
    try {
        std::lock_guard<std::mutex> g(heaps->lock);
        found.reserve(heaps->taken.size());
        for (const auto& [heap, held] : heaps->taken) {
            if (held.pool < 0 || held.pool >= Heaps::POOL_COUNT || held.pool == 1) continue;
            const UINT64 pool_size = heaps->sizes[held.pool];
            const UINT64 taken = held.taken;
            if (taken * 1000 <= pool_size * most)
                found.push_back(Candidate{taken, heap, held.pool});
            else
                elsewhere[held.pool] += pool_size - (std::min)(taken, pool_size);
        }
    } catch (const std::bad_alloc&) {
        return;
    }
    std::sort(found.begin(), found.end(), [](const Candidate& a, const Candidate& b) { return a.taken < b.taken; });
    UINT64 usable_free = 0;
    bool pool_counted[Heaps::POOL_COUNT] = {};
    for (const auto& c : found) {
        if (elsewhere[c.pool] == 0) continue;
        if (!pool_counted[c.pool]) {
            pool_counted[c.pool] = true;
            usable_free += elsewhere[c.pool];
        }
        if (*count == cap) break;
        sparse[(*count)++] = reinterpret_cast<UINT64>(c.heap);
    }
    *free = usable_free;
}

extern "C" HRESULT vcrr_d3d12ma_relocate(Heaps* heaps, ID3D12Device* device, ID3D12Resource* old,
                                         D3D12_RESOURCE_STATES state, ID3D12Resource** texture, UINT64* bytes) {
    *texture = nullptr;
    *bytes = 0;
    Piece* from = piece_of(old);
    if (!from) return E_FAIL;
    struct Held {
        Piece* piece;
        ~Held() { piece->Release(); }
    } held{from};
    const int pool = from->pool;
    ID3D12Heap* const old_heap = from->heap;
    if (pool < 0 || pool == 1 || !from->tracked) return E_FAIL;
#if defined(_MSC_VER) || !defined(_WIN32)
    const D3D12_RESOURCE_DESC desc = old->GetDesc();
#else
    D3D12_RESOURCE_DESC desc;
    old->GetDesc(&desc);
#endif
    bool hit = false;
    const D3D12_RESOURCE_ALLOCATION_INFO info = texture_requirements(heaps, device, desc, &hit).whole;
    if (info.SizeInBytes == UINT64_MAX || info.SizeInBytes == 0) return E_FAIL;
    UINT64 here = 0;
    {
        std::lock_guard<std::mutex> g(heaps->lock);
        auto was = heaps->taken.find(old_heap);
        here = was == heaps->taken.end() ? 0 : was->second.taken;
    }
    D3D12MA::ALLOCATION_DESC in = {};
    in.CustomPool = heaps->pools[pool];
    in.Flags = D3D12MA::ALLOCATION_FLAG_NEVER_ALLOCATE | D3D12MA::ALLOCATION_FLAG_STRATEGY_MIN_MEMORY;
    D3D12MA::Allocation* allocation = nullptr;
    const HRESULT hr = heaps->pools[pool]->AllocateDenser(&in, &info, old_heap, here, &allocation);
    if (FAILED(hr)) return hr;
    *bytes = allocation->GetSize();
    return made_in(heaps, device, allocation, pool, &desc, state, texture);
}

// The pools' heaps: their count and bytes (a pass over them, for a line said now and then), and how
// many of them are empty and kept. What `vcrr_d3d12ma_bytes` counts beyond these bytes is in heaps
// of one texture.
extern "C" void vcrr_d3d12ma_blocks(Heaps* heaps, UINT64* count, UINT64* bytes, UINT64* spare) {
    *count = 0;
    *bytes = 0;
    *spare = 0;
    for (D3D12MA::Pool* pool : heaps->pools) {
        D3D12MA::Statistics s = {};
        pool->GetStatistics(&s);
        *count += s.BlockCount;
        *bytes += s.BlockBytes;
        *spare += pool->GetEmptyBlockCount();
    }
}

// The bytes of the pools' empty heaps together, weighted by each pool's block size.
extern "C" UINT64 vcrr_d3d12ma_empty_bytes(Heaps* heaps) {
    UINT64 empty = 0;
    for (int i = 0; i < Heaps::POOL_COUNT; ++i) {
        empty += static_cast<UINT64>(heaps->pools[i]->GetEmptyBlockCount()) * heaps->sizes[i];
    }
    return empty;
}

// The pool holding the heap that has been empty the longest, and when it emptied (`GetTickCount64`,
// ms); null with no empty heap. A pass over the heaps.
static int oldest_empty_pool(Heaps* heaps, UINT64* since) {
    int oldest = -1;
    *since = UINT64_MAX;
    for (int i = 0; i < Heaps::POOL_COUNT; ++i) {
        UINT64 at = 0;
        if (heaps->pools[i]->GetOldestEmptySince(&at) && at < *since) {
            oldest = i;
            *since = at;
        }
    }
    return oldest;
}

// How long, in ms, the heap that has been empty the longest has been empty, whichever pool holds
// it; 0 with none. A pass over the heaps: for a line, not a frame.
extern "C" UINT64 vcrr_d3d12ma_oldest_empty_ms(Heaps* heaps) {
    UINT64 since = 0;
    return oldest_empty_pool(heaps, &since) >= 0 ? GetTickCount64() - since : 0;
}

// Gives empty heaps back to the driver until the pools together hold `max_bytes` of them or fewer,
// the heap that has been empty the longest first, whichever pool holds it (the ceiling is
// `crate::cardmem`'s word, by the card's room). A pool gives no heap back when it empties: a heap
// given back the moment it emptied had a late read of the title's land in its range, so the heaps
// emptied last are the ones kept. Cheap while the pools hold no more than `max_bytes`.
extern "C" void vcrr_d3d12ma_keep_empty(Heaps* heaps, UINT64 max_bytes) {
    UINT64 empty = vcrr_d3d12ma_empty_bytes(heaps);
    while (empty > max_bytes) {
        UINT64 since = 0;
        const int idx = oldest_empty_pool(heaps, &since);
        if (idx < 0 || !heaps->pools[idx]->ReleaseOldestEmptyBlock()) break;
        const UINT64 block_bytes = heaps->sizes[idx];
        empty = empty > block_bytes ? (empty - block_bytes) : 0;
    }
}
