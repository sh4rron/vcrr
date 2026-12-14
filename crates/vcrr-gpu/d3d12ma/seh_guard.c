// AMD shader compiler guard. Ported from VODKA v0.7.2
// (skuza-oss/vodka, crates/larp-gpu/d3d12ma/seh_guard.c), itself adapted from
// iceboerg00/larp-amd fdfe2bd via VGLALALA/vodka-rdna bbd26617. All GPL-3.0.
//
// The whole SEH frame stays in C: an exception must never unwind through
// Rust. Only the D3D12 create call is protected; descriptors, the blob cache
// and error handling stay with the Rust caller (`src/pipeline/guard.rs`).
#define COBJMACROS
#include <windows.h>
#include <d3d12.h>
#include <stdint.h>

typedef struct VcrrCompilerFault {
    uintptr_t instruction;
    uintptr_t module_base;
    uintptr_t read_address;
} VcrrCompilerFault;

// Also exercised with synthetic records by the Rust tests. Only a near-null
// read (address below 64 KiB) inside the compiler's own image qualifies.
// Writes, execution faults, noncontinuable exceptions and faults anywhere
// else are left to Windows.
int vcrr_compiler_filter(const EXCEPTION_RECORD *record, HMODULE compiler, VcrrCompilerFault *fault) {
    MEMORY_BASIC_INFORMATION region;
    if (!compiler || !record || record->ExceptionCode != EXCEPTION_ACCESS_VIOLATION ||
        record->ExceptionFlags != 0 || record->NumberParameters < 2 ||
        record->ExceptionInformation[0] != 0 || record->ExceptionInformation[1] >= 0x10000 ||
        !VirtualQuery(record->ExceptionAddress, &region, sizeof(region)) ||
        region.Type != MEM_IMAGE || region.AllocationBase != (void *)compiler) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    fault->instruction = (uintptr_t)record->ExceptionAddress;
    fault->module_base = (uintptr_t)compiler;
    fault->read_address = record->ExceptionInformation[1];
    return EXCEPTION_EXECUTE_HANDLER;
}

// The DLL is looked up only on a fault: the driver may load it lazily inside
// the first creation. Never load it or change its reference count here.
static int filter(EXCEPTION_POINTERS *ep, VcrrCompilerFault *fault) {
    if (ep->ExceptionRecord->ExceptionCode != EXCEPTION_ACCESS_VIOLATION)
        return EXCEPTION_CONTINUE_SEARCH;
    return vcrr_compiler_filter(ep->ExceptionRecord, GetModuleHandleW(L"amdxc64.dll"), fault);
}

#define GUARDED_CREATE(name, device_type, desc_type, method)                     \
    HRESULT name(device_type *device, const desc_type *desc, REFIID iid,        \
                 void **out, VcrrCompilerFault *fault) {                        \
        __try {                                                                \
            return method(device, desc, iid, out);                             \
        } __except (filter(GetExceptionInformation(), fault)) {               \
            *out = NULL;                                                       \
            return E_FAIL;                                                     \
        }                                                                      \
    }

GUARDED_CREATE(vcrr_guard_compute, ID3D12Device, D3D12_COMPUTE_PIPELINE_STATE_DESC,
               ID3D12Device_CreateComputePipelineState)
GUARDED_CREATE(vcrr_guard_graphics, ID3D12Device, D3D12_GRAPHICS_PIPELINE_STATE_DESC,
               ID3D12Device_CreateGraphicsPipelineState)
GUARDED_CREATE(vcrr_guard_stream, ID3D12Device2, D3D12_PIPELINE_STATE_STREAM_DESC,
               ID3D12Device2_CreatePipelineState)
